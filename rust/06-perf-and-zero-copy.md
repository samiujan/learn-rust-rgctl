# Stage 6 (Rust) — Zero-copy, mmap, and measuring honestly

> **Prereq:** stages 1–5. **Drills:** `s06`
> **Contrast language:** Python/C# — where "load it into objects" is the only option

## The one idea

The biggest Rust performance wins are not micro-optimizations; they are **representation changes**:

1. **Dense indices instead of pointers** — `u32` offsets, not `Box<Node>`.
2. **Slices instead of copies** — `&[u8]`, `&str` borrowed from a buffer you already hold.
3. **Immutable files read via `mmap`** — the OS page cache becomes your data structure; you never parse
   the whole file.
4. **Struct-of-arrays instead of array-of-structs** — six parallel `Vec`s beat `Vec<Struct>` when you
   usually touch one column.

All four keep *ownership* honest, which is why Rust can do them safely where C++ needs discipline and
Python can't do them at all.

## Where rgctl shows this

### 1. Five bytes per edge

`crates/rgctl-graph/src/csr.rs:1-5` (module doc):

> Each directed edge stores a dense `u32` target plus a 1-byte `EdgeType` code (~5 bytes/edge per
> direction). Incoming adjacency is materialized so reverse traversal (blast radius, community) stays
> O(degree) without scanning all edges.

Compare representations for one edge:

| Design | Bytes/edge | Reverse lookup |
|---|---|---|
| `struct Edge { from: String, to: String, kind: String }` | ~100+ (3 heap allocs) | O(E) scan |
| `struct Edge { from: Uuid, to: Uuid, kind: EdgeType }` | 33 + 4 | O(E) scan |
| CSR row + `u32` target + `u8` kind, both directions | 10 (5 out + 5 in) | O(degree) |

rgctl's kernel run has 6.35M edges. At 100 bytes/edge that's 635 MB of strings; at 5 bytes/edge per
direction it's ~64 MB. **The data structure choice is the optimization.** No profiler needed to find it.

### 2. Struct-of-arrays: `CodeGraphCsr`

`crates/rgctl-graph/src/csr.rs:105`:

```rust
pub struct CodeGraphCsr {
    pub row_ptr: Vec<u32>,        // length N + 1
    pub targets: Vec<u32>,
    pub edge_types: Vec<u8>,
    pub in_row_ptr: Vec<u32>,
    pub in_targets: Vec<u32>,
    pub in_edge_types: Vec<u8>,
}
```

Six flat vectors, not one vector of structs. Why it's faster:

- Iterating neighbours of node `i` touches only `targets[row_ptr[i]..row_ptr[i+1]]` — contiguous, one
  cache line most of the time.
- If an algorithm only needs topology (community detection), it never touches `edge_types`, so that
  column never enters cache at all.
- `row_ptr` has `N+1` entries so the *last* node's slice is expressible as `[n..n+1]` without a special
  case — the classic CSR sentinel trick. (You'll implement it in `drill_06`.)

The `+1` is why `row_ptr` is `Vec<u32>` and not a `Vec<(u32, u32)>`: pairs would double the bytes and
duplicate every boundary.

### 3. Memory mapping: the graph is a file, and a data structure

The snapshot lives at `{repo}/.rgctl/graph.snapshot.bin` (see `crates/rgctl-graph/src/columnar_snapshot.rs`,
`snapshot.rs`; versioned via `COLUMNAR_SNAPSHOT_VERSION`). Querying maps it rather than deserializing it:

- **Opening is O(1).** No parse, no allocation proportional to graph size — just an `mmap` call.
- **Pages are faulted on demand.** A query touching 40 nodes touches a few pages, not 1.76M nodes.
- **Multiple processes share the same physical pages** via the OS page cache.

This is the "zero cold touch" claim in rgctl's README: a query process never pays the deserialize cost.

The Rust detail that makes it safe: an `mmap` is a `&[u8]` borrowed from the OS, and reading structured
data out of it requires **alignment and bounds discipline** (`unsafe` in a small, audited surface — see
`columnar_snapshot.rs` / `backend/`). The rest of the codebase then works with safe accessors on top.
The pattern to internalize: **confine `unsafe` to a narrow loader that returns safe types**, then never
think about it again.

### 4. Borrowed bytes all the way down

`AGENTS.md`'s hot-path table is essentially a list of "don't allocate per item":

| Rule | Rust mechanism |
|---|---|
| No heap strings per symbol | `&str` / slices passed into pass 1 |
| Intern `file_id: u32` | store the id, not the path `String` |
| Reuse tree-sitter parsers | thread-local `Parser` per Rayon worker |
| Reuse spill buffers | clear and re-`serialize_into` the same `Vec<u8>` |

Each is one of the four representation changes above, applied per-item. At 1.76M nodes, one avoided
`String::from` per node is 1.76M allocations saved per discover.

## Measuring honestly

`AGENTS.md` mandates a specific measurement protocol, and it exists because every informal benchmark
lies:

1. **Release binary only** — `cargo build --release --bin rgctl`. Debug Rust is 10–50× slower; a debug
   number is meaningless.
2. **Delete artifacts first** — `rm -rf <corpus>/.rgctl/`. A warm cache turns a 48 s cold discover into a
   sub-second "measurement."
3. **Run from inside the corpus** — `cd example/linux && rgctl discover . -v`.
4. **Report wall *and* RSS.** rgctl's linux baseline is "48 s wall, ~7.4 GB peak footprint." Optimizing
   one by sacrificing the other is not a win.
5. **Account for 100% of wall time** — `DiscoverStageReport` must reconcile stages to within 0.5 s
   (`tests/profile_stage_accounting.rs`). Unaccounted time is where bugs hide.

That last rule is the transferable one: **a profiler tells you where time went; stage accounting proves
you didn't miss any.**

## The Rust perf checklist, in the order to apply it

1. Choose the right representation (indices, slices, SoA). 10–100×.
2. Don't allocate in loops (reuse buffers, borrow). 2–10×.
3. Parallelize embarrassingly parallel work (Rayon). ~min(cores, known) ×.
4. Only then: bounds-check elision, `unsafe`, SIMD. Rarely worth it.

Most engineers reach for step 4 first. rgctl's own docs make clear the wins were steps 1–3.

## Drills

`exercises/rust-drills/src/s06_perf.rs` (`cargo test s06`):

1. `build_csr` + `Csr::neighbors` + `Csr::out_degree` — counting sort into `row_ptr`/`targets`,
   with the `N+1` sentinel. No `Vec<Vec<u32>>`, no comparison sort.
2. `sum_neighbors` and `dedup_neighbors_into` — traverse a borrowed slice without allocating, then
   reuse one buffer across calls (the test asserts the buffer is never shrunk).

## Checkpoint

1. Why does `row_ptr` need `N + 1` entries? What breaks with `N`?
2. Give the concrete byte math: 6.35M edges, `String`-based edges vs CSR, both directions.
3. rgctl stores both outgoing *and* incoming adjacency (doubling edge storage). Why is that a good trade
   for `blast-radius`? Name the alternative and its cost.
4. Why does `discover --with-limits max-mem-mb=4096` exist if mmap already avoids loading the graph?

<details><summary>Answer sketch for 4</summary>

Building the graph is different from reading it. Construction holds the full `GraphBuilder` (hash maps,
spill buffers, tail maps) in memory *before* the snapshot is compiled — `--with-limits` bounds that
construction phase, not the query phase.
</details>

**Next:** the knowledge-graph track begins — `knowledge-graphs/01-graphs-as-data-models.md`.
