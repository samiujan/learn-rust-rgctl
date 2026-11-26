# rgctl — the mental model, and the 23 crates that matter

> Read this after KG stages 1–4 and Rust stages 1–5. This is where the pieces become one system.

## The one-sentence model

> **`discover` parses files in parallel into typed facts, resolves the facts into a graph sequentially,
> compiles that graph into a memory-mapped columnar file, and then answers every query as an `O(1)`-ish
> lookup over that file.**

Everything else in rgctl is either (a) a language plugin producing facts, (b) an algorithm reading the
graph, or (c) a CLI surface that formats JSON.

## 93 crates, but only 23 that matter

The workspace has **93 crates: 70 `rgctl-lang-*` plugins and 23 everything-else.** The 70 are
interchangeable by design — once you understand one plugin, you understand the contract, and the rest are
grammar-specific details. Do not read them.

### The 23, in five layers

| Layer | Crates | One line |
|---|---|---|
| **Entry / CLI** | `rgctl` (root `src/`), `rgctl-core`, `rgctl-error` | argv → subcommand → pipeline; error enum; `Result` alias |
| **Ingest** | `rgctl-pipeline`, `rgctl-extraction`, `rgctl-registry`, `rgctl-plugin-api`, `rgctl-plugin-helpers`, `rgctl-config-formats`, `rgctl-languages` | walk → parse → facts → resolve → spill |
| **Graph** | `rgctl-graph` | schema, CSR, columnar snapshot, mmap, structured query |
| **Analysis** | `rgctl-analysis` | SCC/reachability, communities, centrality, CFG/PDG, clones, dead code |
| **Surface** | `rgctl-service`, `rgctl-dashboard`, `rgctl-export`, `rgctl-wasm`, `rgctl-semantic`, `rgctl-security`, `rgctl-rules`, `rgctl-incremental`, `rgctl-project-config`, `rgctl-agent-pack-codegen`, `rgctl-ast-coverage`, `rgctl-gql` | HTTP/JSON API, web UI, exports, WASM, embeddings, policy, change detection, project config, agent-pack generation, coverage specs, **deprecated** query DSL |

### The 6 crates to actually understand, in order

| # | Crate / file | Lines | Why it's the right thing to read |
|---|---|---|---|
| 1 | `crates/rgctl-graph/src/schema.rs` | 897 | The vocabulary: `NodeType`, `EdgeType`, `Node`, `Edge`. Everything else speaks these types. |
| 2 | `crates/rgctl-plugin-api/src/lib.rs` | 1369 | The plugin contract + `Symbol`/`Relation`. This is the *ingest-side* model, deliberately different from the graph-side `Node`/`Edge`. |
| 3 | `crates/rgctl-pipeline/src/pipeline.rs` | 532 | `process_files_to_snapshot` — the entire ingest in ~200 lines, one stage per block. |
| 4 | `crates/rgctl-pipeline/src/stream.rs` | 229 | The parallel-extract → sequential-merge bridge. Teaches the concurrency model. |
| 5 | `crates/rgctl-graph/src/structured_query.rs` | 2916 | How `find`/`callers`/`relations`/`inventory` are answered over mmap. Skim 3 functions. |
| 6 | `crates/rgctl-analysis/src/blast_radius_scc.rs` | — | Kosaraju + bitset closure. The mathematical heart. |

Everything else is optional until you need it. `graph_builder.rs` is 6994 lines — treat it as a reference
manual, not a read.

### Why there are two data models (a common confusion)

`Symbol`/`Relation` (in `rgctl-plugin-api`) are **ingest facts**: names, hints, source spans, whatever a
parser can produce — including things that may never resolve to an edge. `Node`/`Edge` (in
`rgctl-graph`) are **graph records**: resolved UUIDs, dense types, on-disk layout. The pipeline converts
the first into the second. If you don't hold those apart, `Relation.to_qualified_hint` makes no sense
(hints die at the boundary) and neither does `NodeRow` being 64 bytes.

## The artifact layout

`.rgctl/` after a default `discover` (traced from code, not from docs):

| Artifact | Written by | Why you care |
|---|---|---|
| `graph.snapshot.bin` | `segmented_spill.rs:241` → `columnar_snapshot.rs:1946` | **The graph.** Magic `b"RBGR"`, format v4 |
| `analysis_results.bin` | `rgctl-analysis/src/results.rs:549` | communities, centrality, hotspots |
| `blast_engine.snapshot.bin` | `discover_impl.rs:1245` | SCC + bitset reachability (stage KG 3) |
| `file_hashes.json` | `rgctl-incremental/src/file_tracker.rs:277` | incremental update ("what changed") |
| `callable_resolution.json` | `pipeline.rs:253` | overload/identity resolution stats |
| `content_store.bin` | `content_store.rs:85` | truncated bodies for snippets |
| `cache/facts.bin` | `facts_cache.rs:149` | content-addressed per-file facts (`FORMAT_VERSION = 16`) |
| `parked_relations.bin` | `parked_relations.rs:17` | unresolved edges kept for incrementality |
| `spill/{nodes,edges}.seg` | `segmented_spill.rs:75` | **transient** — external sort input, deleted at `:356` |

`--with-cfg` additionally writes CFG/PDG archives; `--with-git` writes git churn; `serve --open
--with-universe` writes dashboard data.

## The doc-drift ledger (read this before trusting any rgctl doc)

I verified each of these against the code while building this course. Each disagreement is a lesson in
its own right.

| Claim in a doc | Reality in code | Consequence for you |
|---|---|---|
| magic `b"RGCL"`, "RGCL v2" (`README.md:13`, `AGENTS.md`, `docs/graph-storage-architecture.md`) | `b"RBGR"`, `COLUMNAR_SNAPSHOT_VERSION = 4` (`snapshot.rs:20`, `columnar_snapshot.rs:43`) | Any tool you write that inspects the snapshot must use `RBGR` / v4 |
| Header contains CSR fields (`out_offsets_offset`, `in_offsets_offset`) | No such fields; CSR is in-memory only (`csr.rs:105`) | Don't look for on-disk CSR |
| "Zstd-compressed 64 KiB string blocks" | Flat uncompressed `StringPool` + hash map (`columnar_snapshot.rs:1428`); zstd only in `lossless_content.rs` | Size expectations |
| `AGENTS.md`: "Discover/serve use `tokio`" | `discover` is fully synchronous; tokio only in `http_serve.rs` / `file_watch.rs` | Your concurrency mental model |
| `analysis-architecture.md` cites `csr.rs`/`flat_index.rs`/`reachability.rs` in `rgctl-analysis` | Those files don't exist there (real: `structural_topology.rs`, `blast_engine_snapshot.rs`, `FlatGraphIndex` inside `centrality.rs`) | Paths in that doc are stale |
| `analysis-architecture.md` names `CfgAnalyzer`, `DominanceAnalyzer`, `PdgBuilder` | Real entry points are `build_cfg_for_function`, `DominatorTree::build`, `ProgramDependenceGraph::build` | `grep` by function name |
| "`GraphView`" | No such type; see `DashboardGraphView` trait (`graph_source.rs:268`), `GraphSource` enum (`:70`), `PetGraphView` (`graph_utils.rs:58`) | Use the real names |
| `discover` reports 3995 edges (fixture) | `status` reports 3942 | Use `status` as ground truth |
| `find --package` looks like a Java package filter | It means third-party package coordinates (PURL/GAV) and silently returns 0 rows on a Java repo; use `--scope` | Verified on the fixture |
| "6 files in rgctl-graph/src" (an early assumption of mine) | 26 files, 15k lines | — |

**The habit:** `grep -n "CONST_NAME" --include=*.rs` before you believe a constant, and read the reader
and writer pair before you believe a byte layout.

## How to read this codebase (the method)

1. **Start from a query, not a file.** "How does `callers` work?" → `rgctl/03-trace-query.md`.
2. **Follow one value end to end.** Pick a single `Relation` and follow it: plugin → pass 1 → spill →
   pass 2 → columnar row. You'll touch 6 crates and understand the spine.
3. **Read the module doc comment first.** rgctl's modules have unusually good `//!` docs that state
   invariants and costs (e.g. `csr.rs:1-5`, `structured_query.rs:3-9`, `blast_radius_scc.rs:9-12`).
4. **Trust types over prose.** `Option<u32>` vs `u32` tells you more than any design doc.
5. **Verify with the CLI.** `rgctl -f json status` is the ground truth for the graph you're reading about.

## Checkpoint

1. Name the two data models and the file that converts one to the other.
2. Which artifact would you read to answer "what changed since last discover?" — and which crate wrote it?
3. Why is `spill/` deleted, and what would break if it were kept?
4. Find one *additional* doc/code disagreement not in the ledger above. (Good exercise: check
   `docs/json-api.md` against `structured_query.rs` result structs.)

**Next:** `02-trace-discover.md` — one command, eleven hops, exact line numbers.
