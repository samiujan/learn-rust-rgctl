# Trace: what `rgctl discover .` actually does

> Every hop below was read out of the code. Paths relative to `../rgctl/`. Read with the source open —
> this document is a map, not a substitute.

## Hop 0 — the command

```bash
cd learning/fixtures/ecommerce-java
rgctl discover .
```

Output:

```
[✓] Indexed 72 files -> 1520 nodes, 3995 edges (0.1s)
[✓] Analyzed 369 functions (avg complexity: 1.2, 1 high, 2 medium)
[✓] Detected 1131 communities (modularity: 0.73)
[*] Top hotspot: findAll (PageRank: 0.0051)
[!] Found 22 circular dependencies
[✓] Saved to .rgctl/ (0.2 MB total)
```

Note what that output already tells you: ingest, then **four** analytics passes (complexity, communities,
centrality, SCC), then write. And the edge count (3995) is not the committed count (3942) — see the drift
ledger.

## The chain, hop by hop

### argv → subcommand dispatch

| Hop | Code |
|---|---|
| 1 | `src/main.rs:8` — `rgctl::init()` → `src/lib.rs:28` → `languages::ensure_registry_initialized()` |
| 2 | `src/main.rs:10` — `cli::root_command::<Cli>()` (grouped help; impl `src/cli/help_ia.rs:58`) |
| 3 | `src/main.rs:12` — `Cli::from_arg_matches(&matches)` |
| 4 | `src/main.rs:13` → `src/cli/mod.rs:1796` — `impl Cli { pub fn run(self) -> anyhow::Result<()> }` |
| 5 | `src/cli/mod.rs:1843-1844` — `match self.command { Commands::Discover { .. } => … }` |
| 6 | `src/cli/mod.rs:1892` — `discover::run(&ctx, discover::DiscoverArgs { .. })` |
| 7 | `src/cli/discover.rs:151` — `pub fn run(ctx, args) -> Result<()>` |
| 8 | `src/cli/discover.rs:153` — `resolve_session_root(...)` (`:79`): `"."` joined onto `--repo`/cwd, canonicalized |

`src/cli/mod.rs` is 3032 lines — it is a dispatch table, not logic. Skim it, never read it.

### Into the pipeline

| Hop | Code | What |
|---|---|---|
| 9 | `src/cli/discover.rs:203` | `run_full_analysis(...)` — the default path |
| 10 | `src/cli/discover_impl.rs:84` | `run_full_analysis` (1686 lines — the orchestration, including all post-ingest analytics) |
| 11 | `src/cli/discover_impl.rs:129-141` | `--with-limits` applied: `set_sort_run_bytes_override`, `RAYON_NUM_THREADS` |
| 12 | `src/cli/discover_impl.rs:197` | `ProcessingPipeline::with_config(registry, PipelineConfig { .. })` |
| 13 | `src/cli/discover_impl.rs:288` | **`pipeline.process_files_to_snapshot(root, &files, &snapshot_path, Some(store))`** |

Shortcut worth knowing: if the extraction semantics + content digest match the existing snapshot, the whole
index stage is skipped (`src/cli/discover_impl.rs:237-284`). That's why a second `discover` is
instant — and why a "warm" run invalidates any timing claim.

### The 7 stages inside `process_files_to_snapshot`

Localized in `crates/rgctl-pipeline/src/pipeline.rs:159`.

**Stage 1 — walk.** `FileDiscoverer::discover` (`crates/rgctl-extraction/src/discovery/mod.rs:86`) uses
`ignore::WalkBuilder` with gitignore support (`:102-111`), then **`files.sort()`** (`:145`).
The sort is the determinism guarantee: same repo → same file order → same snapshot bytes.

**Stage 2 — parallel extract.**
`stream_into_graph` (`crates/rgctl-pipeline/src/stream.rs:108`) → `start_parallel_extraction`
(`stream.rs:54`):

```rust
let (tx, rx) = bounded(capacity);              // stream.rs:63  (DEFAULT = 1024, :16)
std::thread::spawn(move || {                    // stream.rs:64
    with_pool(thread_count, || {                // run on the Rayon pool
        files.par_iter().for_each(|path| {       // stream.rs:66
            let read_result = std::fs::read(path);
            // ... timing atomics ...
            let extracted = extractor.extract_file_with_source(path, source);
            let _ = tx.send(Ok(extraction));
```

Per file: `extractor.extract_file_with_source` (`crates/rgctl-extraction/src/extractor.rs:166`) →
`plugin.extract_all_in_repo` (`:223`, trait default at `crates/rgctl-plugin-api/src/lib.rs:959`) →
parser reuse via `rgctl_plugin_helpers::parse_source`
(`crates/rgctl-plugin-helpers/src/tree_sitter.rs:290` → `parser_pool.rs:72`, thread-local parser).

**Stage 3 — pass 1 (sequential).** The consumer loop (`stream.rs:136-159`) calls
`extractor.populate_pass1(&mut extraction, builder)` (`stream.rs:151`, impl `extractor.rs:341`):

- `begin_file_batch` (`:358`) — one hash-map borrow for the whole file
- `add_symbol_with_prep` (`:374`) — push every symbol as a node, **no `String::from` per symbol**
- `end_file_batch` (`:404`) — flush tracker ids / line spans once

Node write: `commit_node` (`graph_builder.rs:499-509`) → `SegmentedSpill::append_node`
(`segmented_spill.rs:103`). **Nothing is kept in a `Vec<Node>`.**

**Stage 4 — resolution index.** `GraphBuilder::build_resolution_indexes`
(`graph_builder.rs:1263`), called at `pipeline.rs:239`. This is what pass 2 needs: name → candidate ids.

**Stage 5 — pass 2 (parallel).** `extractor.populate_pass2` (`extractor.rs:420`) under `with_pool`
(`pipeline.rs:242-244`):

1. **Inheritance first** (`extractor.rs:443-454`) — `Extends`/`Implements` must resolve before calls,
   because method lookup depends on the hierarchy.
2. **Then non-inheritance, in parallel** (`:489-507`) — `ranges.par_iter()` over path-sorted tail chunks.
3. **Then sequential commit** (`:509-514`) — deterministic edge order, guarding against threads reordering
   stub/edge creation.

Edge write: `add_relation` (`graph_builder.rs:1858`) → `commit_edge` (`:532-543`) →
`append_edge` (`segmented_spill.rs:119`).

**Stage 6 — spill close + external sort.** `builder.finish_spill()` (`pipeline.rs:264`,
`graph_builder.rs:3524`), which also **drops the giant hash maps on a background thread**
(`graph_builder.rs:3533`) — freeing them synchronously cost 1.5–2 s of visible wall time.

**Stage 7 — columnar compile + snapshot.** `write_columnar_from_spill(finished, snapshot_path)`
(`pipeline.rs:265` → `segmented_spill.rs:241`): per-stream `external_sort_records` (`:360`) → assemble
(`columnar_snapshot.rs:1946`) → write `graph.snapshot.bin` → `spill.cleanup()` (`:356`) →
`mark_current` (`pipeline.rs:268`).

### After the snapshot: analytics

`src/cli/discover_impl.rs:446` onward, in order: `analysis_results.bin` (communities/centrality),
CFG/PDG if `--with-cfg` (`:828`), blast engine (`:1235`) + macro index (`:1257`), save all (`:1407`),
file tracker (`:1448`). Your fixture's `[✓] Detected 1131 communities` line comes from here.

## Where parallelism lives (one table)

| Mechanism | Code |
|---|---|
| Process-wide pool registry, keyed by threads+stack | `parallel.rs:28`, `get_pool:34` |
| Large-stack pool (16 MiB) for deep ASTs | `parallel.rs:69`, `:14` |
| Bounded channel (1024) between extract and merge | `stream.rs:16`, `:63` |
| `files.par_iter()` extract fan-out | `stream.rs:65-66` |
| Pass-2 `ranges.par_iter()` | `extractor.rs:490` |
| Two-thread external sort (nodes / edges) | `segmented_spill.rs:251-269` |
| Background drop of big tables | `pipeline.rs:248`, `graph_builder.rs:3534` |

## Read these five functions, in this order

1. `pipeline.rs:159` — `process_files_to_snapshot`: the whole ingest in ~200 lines.
2. `stream.rs:108` — `stream_into_graph`: parallel extract ↔ sequential pass 1 ↔ bounded channel.
3. `graph_builder.rs:235` + `:3524` — `with_spill` / `finish_spill`: the memory contract.
4. `extractor.rs:166` — `extract_file_with_source`: one file's journey bytes → `FileExtraction`.
5. `segmented_spill.rs:241` — `write_columnar_from_spill`: sort → columns → digest → file.

## Exercises

1. **Trace a symbol.** Pick `CartService.clearCart` in the fixture. Follow it: which file/byte offset does
   the Java plugin emit it with? Prove it with `rgctl -f json find --type class --scope com.example` (or a
   direct read of the Java source) and match the `line` against the JSON's `start_byte`.
2. **Instrument.** Add a `println!` (in a scratch copy!) at `stream.rs:83` printing `path`. Confirm ordering
   is nondeterministic there while the *snapshot* stays deterministic. Explain why.
3. **Break it deliberately.** Set `DEFAULT_STREAM_CHANNEL_CAPACITY` to 1 vs 10000 in a scratch copy and
   describe what changes (throughput vs peak memory) *without* running the Linux corpus.
4. **Prove the shortcut.** Run `discover` twice on the fixture; time both. Explain the difference using
   `discover_impl.rs:237-284`.

**Next:** `03-trace-query.md` — the other half: how a question becomes an answer.
