# Stage 4 (Knowledge graphs) — Storage at scale: CSR, columnar rows, mmap

> **Prereq:** KG 1–3, `rust/06`. **Drills:** `kg05`
> **Real files:** `crates/rgctl-graph/src/{csr.rs, columnar_snapshot.rs, snapshot.rs, lazy_collections.rs, stable_key.rs}`

## The one idea

A graph has exactly three storage shapes in play at rgctl's scale, and confusing them is the most common
source of "why is this slow?":

| Shape | Type | Resident? | Cost model |
|---|---|---|---|
| **Materialized objects** | `MemoryBackend`, `Vec<Node>`, `Vec<Edge>` | fully in RAM, heap-allocated | build = O(V+E) allocs; query = pointer chasing |
| **In-memory CSR** | `CodeGraphCsr` | fully in RAM, flat arrays | build = O(V+E) copy; traversal = O(degree), cache-friendly |
| **Columnar mmap** | `ColumnarGraphMmap` (`graph.snapshot.bin`) | **paged in on demand** | open = O(1); read = page faults + `O(1)` index |

The design rule: **the file on disk is the columnar/mmap shape; CSR is built when an algorithm needs
topology; materialized objects are used only when a human needs to read a node.** Each step down that
list costs real money, so rgctl avoids descending it on a query path.

## Part 1 — CSR: compressed sparse row

### The structure

To answer "who does node 7 call?" you need node 7's adjacency, and you want it contiguous in memory.
CSR gives you exactly that with two arrays:

```
row_ptr:  [0, 2, 3, 3, 6, ...]        // N + 1 entries
targets:  [4, 5, 2, 0, 1, 3, ...]     // all targets, grouped by source

neighbours(7) = targets[row_ptr[7] .. row_ptr[7+1]]
```

Three details that matter:

1. **`N + 1` entries, not `N`.** The last row's end is `row_ptr[N]`; without the sentinel the final node
   needs a special case and `neighbours(i)` becomes a two-branch function. rgctl documents this at
   `csr.rs:106` ("length `N + 1`").
2. **No per-edge allocation.** `targets` is one `Vec<u32>`; adding an edge is one `push`.
3. **A parallel `edge_types: Vec<u8>`** (`csr.rs:111`) — struct-of-arrays, so filtering by edge type is a
   byte compare in the same cache line as the target.

rgctl stores **both directions** (`row_ptr`/`targets` + `in_row_ptr`/`in_targets`, `csr.rs:107-117`).
That doubles edge storage (~10 bytes/edge total instead of 5) and buys O(degree) reverse traversal.
For blast radius, which is *reverse* BFS, the alternative is scanning all 6.35M edges per query. The
comment at `csr.rs:3-5` states this trade explicitly — that's what a good design note looks like.

### The honest caveat

CSR is **in-memory only** here; it is not the on-disk format. And rgctl's `structured_query.rs` does not
use `CodeGraphCsr` at all: `callers` builds a typed adjacency map per invocation
(`build_typed_adjacency`, `structured_query.rs:1466`) with its own honest complexity note at
`structured_query.rs:5-9`. So the codebase has *two* topology representations for different consumers:
`CodeGraphCsr` for analysis (communities, centrality), a per-query adjacency map for CLI queries.

**Read that as a real engineering artifact, not a flaw:** query latency on a warm 1520-node graph doesn't
justify maintaining an incremental CSR, while community detection over 1.76M nodes does. Optimization is
per-consumer.

## Part 2 — Columnar snapshot with lazy cold data

### The layout, as actually implemented

`columnar_snapshot.rs` — header is **136 bytes**, and the important contents are:

| Region | Bytes | What |
|---|---|---|
| magic | 0–4 | `b"RBGR"` |
| version | 4–8 | format version, currently **4** |
| `schema_version` | 8–12 | semantic schema (2) |
| node/edge counts | 12–28 | `u64` each |
| content digest | 28–92 | BLAKE3, 64 bytes |
| node table ptr | 92–100 | offset of `NodeRow[]` |
| edge table ptr | 100–108 | offset of `EdgeRow[]` |
| string pool ptr + len | 108–124 | flat `Vec<u8>` + len |

Then **fixed-width rows**: `NodeRow` is **64 bytes** (one cache line, statically asserted) and `EdgeRow`
is **40 bytes**. Fixed-width is the whole trick: row `i` lives at `node_table + i * 64`, so direct indexing
is one multiply, with no length prefix, no pointer, and no deserialization.

### Hot vs cold: the two-tier node

A `Node` has ~20 fields, but a query usually needs four (`id`, `type`, `name`, `file`). So:

- **Hot columns** are in the fixed 64-byte `NodeRow` — mmap-resident, read in place.
- **Cold fields** (`qualified_name`, `return_type`, `code_hash`, `parameters`, `properties`, `token_bloom`)
  live in a separate bincode `NodeExtension` blob, deserialized **only when a caller asks**
  (`materialize_node_at`, `columnar_snapshot.rs:772`). There is even a process-wide counter,
  `COLD_EXT_DESERIALIZATIONS`, because "how many cold blobs did this query touch?" is the metric that
  matters.

This is the single most transferable storage idea in the whole course:

> **Split your record into the fields every query needs and the fields one query needs.** Put the first
> set in a fixed-width column; put the second behind a lazy pointer.

`AGENTS.md`'s ban on `serde_json::Map` on hot fields is the same principle at the ingest layer, and
`LazyStringMap` (`lazy_collections.rs:22`) — `Option<Box<HashMap>>` so an empty map is one null pointer —
is the same principle for properties.

### Opening is O(1)

`MmappedGraphSnapshot::open` (`snapshot.rs:117`) mmaps, checks `b"RBGR"` at `:123`, reads the version at
`:127`, and dispatches legacy-v1 vs columnar. It parses **no nodes or edges**. That's why a query on a
1.76M-node graph starts in milliseconds: the OS is now your data structure, and pages fault in as you
touch them.

Constraints this imposes, which you must respect as a reader:

- The file must not be mutated while mapped. rgctl writes a new snapshot and `mark_current`s it.
- Struct layout must match the on-disk bytes exactly (hence the static 64-byte assertion). Changing
  `NodeRow` bumps the format version.
- Reading structured data out of `&[u8]` requires alignment/bounds care — `unsafe` confined to a small
  audited loader that returns safe types.

### Identity that survives re-indexing

`stable_key.rs:119` computes a node's identity as BLAKE3 over
`path ‖ name ‖ node_type ‖ qualified_name` (plus a discriminator for overloads), truncated to `u64` → a v5
UUID (`stable_key.rs:64`). Two deliberate choices:

- **`start_line` is not hashed** (`stable_key.rs:99-104`) — inserting a line above a function must not
  change its identity.
- **The key can be recomputed straight from mmap bytes** (`stable_key_from_row`, `:163`) without
  allocating.

Without stable identity you cannot diff two snapshots, cannot do incremental updates, and cannot say
"this finding is about the same function as last week."

## Part 3 — The doc drift you should know about

This course teaches from code, and here is why that matters. rgctl's own `README.md:13` and
`docs/graph-storage-architecture.md` describe a format that **does not exist**:

| Doc says | Code says |
|---|---|
| magic `b"RGCL"` | `b"RBGR"` (`snapshot.rs:20`) |
| "RGCL v2" | `COLUMNAR_SNAPSHOT_VERSION = 4`, opens 2/3/4 (`columnar_snapshot.rs:43`, `:562`) |
| CSR `out_offsets_offset` / `in_offsets_offset` in the header | no such fields; CSR is in-memory only (`csr.rs:105`) |
| "Zstd dictionary-compressed 64 KiB string blocks" | `StringPool` is a flat uncompressed `Vec<u8>` + hash map (`columnar_snapshot.rs:1428`); zstd appears only in `lossless_content.rs` |

Even `AGENTS.md` says "mmap snapshots (RGCL v2)". **The code is v4 and the magic is `RBGR`.**

Two lessons, both worth more than the format details:

1. **A design doc describes intent at a moment in time; the format moved on.** When you need to know the
   actual bytes, read the reader/writer pair.
2. **This is normal and it is not a scandal.** The repo has 93 crates and a doc that lagged a refactor.
   The skill to build is the reflex: *check the constant, not the prose.*

## Drills

`exercises/rust-drills/src/kg05_storage.rs` (`cargo test kg05`):

1. `drill_kg_5_1_build_bidirectional` — build `row_ptr`/`targets` from an edge list (with the `N+1` sentinel),
   implement `neighbors()`, and add the reverse direction.
2. `drill_kg_5_2_encode_node_row + drill_kg_5_3_row` — given a record type, produce (a) a fixed-width "hot row" struct and
   (b) a separate "cold" struct; measure nothing, just feel the API friction. The friction *is* the
   lesson: calls now have to know which tier they need.

## Checkpoint

1. Why is `row_ptr` `u32` rather than `usize`? What does that cap, and is the cap acceptable?
2. A query touches 40 nodes out of 1.76M. Roughly how much of the snapshot does the OS read? Why is the
   answer "less than 40 × 64 bytes might suggest"?
3. `NodeRow` is 64 bytes with a static assertion. What breaks if a field is added and the assertion is
   simply updated, without bumping the format version?
4. Same graph: CSR says ~5 bytes/edge/direction; `NodeRow`+`EdgeRow` mmap says 40 bytes/edge. Reconcile —
   why is the on-disk row bigger, and why is that still fine?

<details><summary>Answer sketch for 4</summary>

CSR stores *only* topology (index + type byte). `EdgeRow` also stores UUIDs, edge properties, call/access
type, weight — enough to answer a query without a side lookup. On disk you optimize for "answer a query
without scanning"; in a hot closure loop you optimize for "touch the fewest bytes per edge".
</details>

**Next:** `06-cpg-dataflow.md` — the layer above calls: control and data dependencies.
