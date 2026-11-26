# Exercises

Two Rust crates and a set of real fixtures. Everything here builds and runs offline.

```
exercises/
├── rust-drills/            58 failing tests. 44 todo!()s. Make them pass.
│   ├── src/s01..s06_*.rs   Rust track stages
│   ├── src/kg01..kg06_*.rs Knowledge-graph track stages
│   └── Cargo.toml          zero dependencies
├── mini-graph/             Capstone: your own graph over rgctl's live JSON
├── SOLUTIONS.md            Verified answers — read after trying
├── verify_solutions.py     Proves the answers pass the tests
└── ../check_citations.py   Proves every path:line in the course is real
```

## Start here

```bash
cd rust-drills
cargo test                 # 58 tests, 57 fail with "not yet implemented". Correct.
```

Work in stage order. Each stage's doc in `../rust/` and `../knowledge-graphs/` ends with a **Drills**
section naming the functions; the header of each doc names the module.

```bash
cargo test s01             # just stage 1 (Rust: ownership)
cargo test kg03            # just KG stage 3 (reachability/SCC)
cargo test kg3_3           # a single drill
```

## Drill index

| Doc | Module | Filter | Drills |
|---|---|---|---|
| `rust/01-ownership-borrowing.md` | `s01_ownership` | `cargo test s01` | `drill_1_1_len_by_ref`, `drill_1_2_count_needle`, `drill_1_3_borrow_name` |
| `rust/02-enums-match-result.md` | `s02_enums` | `cargo test s02` | `rel_code`, `rel_from_code`, `Display for DecodeError`, `drill_2_3_first_duplicate` |
| `rust/03-traits-generics-cow.md` | `s03_traits` | `cargo test s03` | `AsRef<str>`, `PartialEq<str>`, `count_by`, `language_ident` |
| `rust/04-iterators-closures-errors.md` | `s04_iterators` | `cargo test s04` | `drill_4_1_count_edges_by_type`, `map_seq`, `drill_4_3_collect_partial`, `drill_4_4_for_each` |
| `rust/05-concurrency-rayon-tokio.md` | `s05_concurrency` | `cargo test s05` | `BoundedQueue` (push/pop/try_push), `drill_5_2_parallel_sum` |
| `rust/06-perf-and-zero-copy.md` | `s06_perf` | `cargo test s06` | `build_csr`, `Csr::neighbors`, `Csr::out_degree`, `sum_neighbors`, `dedup_neighbors_into` |
| `knowledge-graphs/01-…` | `kg01_degree` | `cargo test kg01` | `drill_kg_1_1_degrees`, `drill_kg_1_2_neighbors_of_type`, `drill_kg_1_3_hubs`, `drill_kg_1_4_summary` |
| `knowledge-graphs/02-…` | `kg02_schema` | `cargo test kg02` | `dep_kind`, `drill_kg_2_1_count_kinds`, `drill_kg_2_2_weighted_neighbors`, `drill_kg_2_3_is_impact_edge` |
| `knowledge-graphs/03-…` | `kg03_reachability` | `cargo test kg03` | `drill_kg_3_1_bfs_reach`, `drill_kg_3_2_find_sccs`, `drill_kg_3_3_ancestors_via_scc` |
| `knowledge-graphs/04-…` | `kg05_storage` | `cargo test kg05` | `drill_kg_5_1_build_bidirectional`, `drill_kg_5_2_encode_node_row`, `drill_kg_5_3_row` |
| `knowledge-graphs/05-…` | `kg04_resolution` | `cargo test kg04` | `drill_kg_4_1_resolve`, `drill_kg_4_2_resolve_inherited` |
| `knowledge-graphs/06-…` | `kg06_cfg` | `cargo test kg06` | `drill_kg_6_1_successors`, `drill_kg_6_2_reachable`, `drill_kg_6_3_unreachable` |

(The `kg05` module belongs to the *scale/storage* doc; the numbering follows the module, not the
reading order. Nothing depends on the order beyond "earlier stages first".)

## Rules

1. **Don't edit tests.** They're the contract, and every one is satisfiable — `verify_solutions.py`
   proves it.
2. **No new dependencies** in `rust-drills`. That's why it compiles offline forever.
3. **20-minute rule.** Stuck that long → read the relevant doc's Checkpoint, then `SOLUTIONS.md`.
   After reading a solution, close the file and retype it from memory.
4. **If a test looks wrong, investigate before overriding.** Two assertions in this course were
   wrong while it was being built (a character count and a string length) and were caught by running
   the reference solutions. That is the workflow you should use on your own code too.

## The fixture

`../fixtures/ecommerce-java/` is a copy of rgctl's own 66-file Java test corpus, already indexed.
The `.rgctl/` snapshot is gitignored, so after a fresh clone run `rgctl discover .` inside it once
(expect 1520 nodes / 3942 edges from `rgctl -f json status`).
Use it for every "run this for real" exercise:

```bash
cd ../fixtures/ecommerce-java
rgctl discover .                            # re-index after any edit
rgctl -f json status                        # ground truth: 1520 nodes / 3942 edges
rgctl -f json inventory --by type
rgctl -f json callers clearCart --class CartService --depth 1
rgctl -f json blast-radius 'CartService::clearCart'
```

`../fixtures/expected/` holds the real JSON these produced (schema versions, edge counts and all), and
`../fixtures/logs/` the raw stdout/stderr — including one silently-empty result, kept deliberately so
you can see what a "successful" useless query looks like. `../fixtures/REPORT.md` explains every file.

Nothing in `../fixtures/` is precious: delete and re-copy from
`../../../rgctl/rgctl-tests/ecommerce-java` at any time.

## Capstone

```bash
cd mini-graph
cargo run --offline
cargo run --offline -- ../fixtures/ecommerce-java 'OrderService::checkout'
cargo run --offline -- /path/to/any/indexed/repo 'SomeClass::someMethod'
```

It builds a CSR graph from live `rgctl -f json relations` output, computes blast radius itself, then
asks rgctl for the same answer and diffs them. When it prints `MATCH`, you have independently
reimplemented the core query. Then do the four `TODO(you)` items in `src/main.rs`.

## Self-checks

```bash
cd ..
python3 exercises/verify_solutions.py      # reference solutions pass all 58 tests
python3 check_citations.py                 # every file:line cited in the course is real
```

`check_citations.py` is worth reading — it's a small script that resolves every `path:line` reference
in the markdown against the checkout and fails on blank or out-of-range lines. It's the same
"verify the claim, don't trust the prose" habit the course teaches, applied to the course itself.
