# Stage 4 (Knowledge graphs) — From source code to a graph

> **Prereq:** KG 1–2, `rust/04`. **Pairs with:** `rgctl/02-trace-discover.md`. **Drills:** `kg04`
> **Real files:** `crates/rgctl-pipeline/src/pipeline.rs:159`, `stream.rs:108`,
> `crates/rgctl-extraction/src/extractor.rs:166`, `graph_builder.rs:235`

## The one idea

Everyone learns graph *algorithms*. The hard part of a code knowledge graph is **extraction**: turning
`public void checkout(Cart c)` into
`Function(checkout) -[Calls]-> Function(clearCart)` — reliably, across 60 languages, 72,000 files, in
48 seconds.

Three sub-problems, and only the first is easy:

1. **Parse** — get a syntax tree. Solved: tree-sitter.
2. **Identify symbols** — decide what a "node" is. Medium: varies per language.
3. **Resolve edges** — `clearCart` is called by name, but the *node* has a fully-qualified identity, and
   the target may be in another file, another package, or not exist yet. **This is the real problem**, and
   it's why rgctl has a two-pass pipeline.

## The pipeline, stage by stage

Traced from the real code. Follow along in `crates/rgctl-pipeline/src/pipeline.rs:159`
(`process_files_to_snapshot` — the whole ingest in ~200 lines).

```
rgctl discover .
   │
   ├─ 1. WALK        FileDiscoverer::discover            extraction/src/discovery/mod.rs:86
   │                    ignore::WalkBuilder + .gitignore, then files.sort()
   │                    └─ sorting matters: deterministic artifact order
   │
   ├─ 2. EXTRACT     start_parallel_extraction           pipeline/src/stream.rs:54
   │      (parallel)   files.par_iter() → per-file tree-sitter parse
   │                    Extractor::extract_file_with_source   extraction/src/extractor.rs:166
   │                    → plugin.extract_all_in_repo          plugin-api/src/lib.rs:959
   │                    → FileExtraction { symbols, relations }  ── sent down a bounded channel (1024)
   │
   ├─ 3. PASS 1      populate_pass1 (SEQUENTIAL, on consumer)   stream.rs:151 → extractor.rs:341
   │      (serial)     - add every Symbol as a NODE, assign it an identity
   │                    - keep only the relation *tails* for pass 2
   │                    - append to spill files (nodes.seg / edges.seg)
   │
   ├─ 4. INDEX       build_resolution_indexes            graph_builder.rs:1263
   │                    name → candidate node ids, per file/scope
   │
   ├─ 5. PASS 2      populate_pass2 (PARALLEL)           extractor.rs:420
   │      (parallel)   - resolve each Relation's `to` name → a real node id
   │                    - inheritance (`Extends`/`Implements`) resolved FIRST (extractor.rs:443)
   │                    - then non-inheritance endpoints in parallel (:489), commit sequentially
   │
   ├─ 6. SPILL       finish_spill → external sort         graph_builder.rs:3524, segmented_spill.rs:241
   │                    sorted runs → columnar rows; big hash tables dropped on a background thread
   │
   └─ 7. SNAPSHOT    write_columnar_from_spill            segmented_spill.rs:241
                        → columnar_snapshot.rs:1946 → .rgctl/graph.snapshot.bin (+ mark_current)
```

Then, **after** the snapshot exists, post-index analytics run (`src/cli/discover_impl.rs:446+`):
communities, centrality, blast-engine SCC + reachability → `blast_engine.snapshot.bin`, CFG/PDG if
`--with-cfg`.

### Why two passes? (the central design insight)

Pass 1 sees file A that calls `clearCart`. It does **not** know whether `clearCart` exists, or which of
the 3 `clearCart`s in the repo is meant. It cannot. Files are parsed in parallel; nothing has a global
view.

So pass 1 emits a **relation with a name and a hint**:

```rust
// crates/rgctl-plugin-api/src/lib.rs:502
pub struct Relation {
    pub from: String,                    // "…CartService.addItem" (resolvable in-file)
    pub to: String,                       // "clearCart"  ← a bare name!
    pub relation_type: RelationType,
    pub to_qualified_hint: Option<String>,   // "CartService.clearCart" best-effort guess
    pub to_type_hint: Option<String>,        // "CartService"
    // ...
}
```

Pass 2 runs after *all* nodes exist, with a name→id index, and does the resolution. That's why the
schema has those `*_hint` fields at all: **they are the frozen state of pass 1's ignorance.** A doc
comment says exactly this (`lib.rs:518-524`: "best-effort guess … the graph builder will fall back to
fuzzy matching").

**Transferable lesson:** when extraction is parallel and resolution needs global knowledge, split into
(parallel emit raw facts with hints) → (sequential/parallel resolve against a global index). Every
production code graph does this. Doing it in one pass forces you to serialize all parsing, which is why
single-pass indexers are 10–50× slower.

### Why inheritance first?

`extractor.rs:443`: `Extends`/`Implements` edges are resolved **before** the parallel batch. Because
method resolution depends on the type hierarchy: to resolve a call to `save()` on a `CartService`, you
must know `CartService extends BaseService` and that `save` is inherited. **Edge resolution has an
ordering dependency**, so the pipeline sequences it explicitly.

This is a graph-of-dependencies *inside the pipeline itself* — you must topologically order your
resolution work, not just your graph.

## The three memory rules that make it scale

Every one is a *streaming* discipline. Violate any and 72k files won't fit in RAM.

| Rule | Code | Why |
|---|---|---|
| **Never hold all `Vec<Node>`** | `GraphBuilder::with_spill` (`graph_builder.rs:235`) | 1.76M nodes × struct = GBs; instead append to segmented spill files, sort, then compile columns |
| **Bounded in-flight buffer** | `bounded(1024)` (`stream.rs:16`) | without it, fast parsers outrun the sequential merge and the queue becomes a leak |
| **Resolve in chunks, not globally** | `ranges.par_iter()` (`extractor.rs:490`) | pass 2 partitions the tail list; each worker resolves a slice against a read-only index — no lock contention |

And one more that's easy to miss: `pipeline.rs:248` spawns a **background thread to drop multi-million-entry
hash maps** after the snapshot compiles. Freeing them synchronously cost 1.5–2 s of visible wall time —
so it's moved off the critical path. That's the level of care real perf work needs.

## What extraction actually produces (and what it can't)

`Extractor::extract_file_with_source` (`extractor.rs:166`) returns a `FileExtraction` containing:

- `symbols: Vec<Symbol>` — with byte offsets into the file (`start_byte`, `end_byte`,
  `name_rel_offset`) so nothing needs the source text afterwards
- `relations: Vec<Relation>` — with call-site offsets (`call_site_start_byte`)
- `file_hash` — BLAKE3, for incremental updates
- lossless sidecars (CST frames) for write-back

**The honest limits** (all real, all documented in rgctl's own "Known Limitations"):

- **Dynamic dispatch is inferred, not proven.** `obj.save()` — which `save`? rgctl uses type hints and
  resolves to implementations when possible, otherwise the declaration. This is a *may-call* graph, not a
  precise call graph. That's why the edge type says `Calls` and the schema carries `indirect_call: bool`.
- **Macros and code generation are invisible** unless a plugin handles them.
- **Reflection, DI containers, runtime registration** defeat static extraction.

Every use of blast radius inherits these limits. Knowing them is what separates someone who can use a
code graph from someone who trusts it too much.

## Drills

`exercises/rust-drills/src/kg04_resolution.rs` (`cargo test kg04`) — you'll write extraction-shaped
code, not a parser:

1. `drill_kg_4_1_resolve` — given a "file" producing raw facts (names, no ids) and a global
   symbol table, implement pass 1 (emit) and pass 2 (resolve to ids), including the "unresolved stays
   unresolved, don't invent an edge" rule.
2. `drill_kg_4_2_resolve_inherited` — show why resolving `Extends` before `Calls` changes the result for a
   tiny hierarchy.

## Checkpoint

1. Why can't pass 1 resolve `to` to a node id? Give the concrete scenario that breaks it.
2. `Relation.to_qualified_hint` exists. What would you lose by deleting it and resolving purely by bare
   name in pass 2?
3. The channel is `bounded(1024)`. Trace what happens to total memory if `capacity` were `usize::MAX`.
4. `discover` reports 3995 edges; `status` reports 3942. Which one is post-resolution, and what does the
   difference tell you about the pipeline?

<details><summary>Answer sketch for 4</summary>

`status`/`inventory` (3942) reflect the committed snapshot; `discover`'s printed count is taken earlier,
before all resolution/dedup completes. Ground truth for the graph on disk is `status`. This is exactly
the "verify the claim" habit from `rust/05`.
</details>

**Next:** `05-…` is `04-scale-csr-and-mmap.md` — storage.
