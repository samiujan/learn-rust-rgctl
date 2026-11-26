# Stage 3 (Knowledge graphs) — Reachability, transitive closure, and SCC

> **Prereq:** KG stages 1–2, `rust/03`. **Pairs with:** `rgctl/03-trace-query.md`. **Drills:** `kg03`
> **Real files:** `crates/rgctl-analysis/src/blast_radius.rs`, `blast_radius_scc.rs`,
> `structural_topology.rs`, `blast_engine_snapshot.rs`

## The one idea

**Reachability** — "can I get from A to B following edges of type T?" — is the primitive behind blast
radius, dead-code detection, dependency analysis, and most impact questions. The naive answer is BFS per
query. The production answer is: **precompute a transitive closure**, but only after collapsing cycles
with **strongly connected components (SCC)** — otherwise the closure over a cyclic graph is either
infinite or subtly wrong.

## Level 1: BFS (and its limits)

Reverse BFS from a target node over `Calls` edges gives "everything that could be affected."

- Cost per query: `O(V + E)` worst case. On the fixture (1520 nodes) that's instant. On the Linux kernel
  (6.35M edges) it's a multi-millisecond-to-second scan — per query.
- Correctness pitfall: **cycles**. Mutual recursion means BFS revisits nodes; you must deduplicate with a
  visited set or it never terminates.

rgctl has exactly this implementation, for the small/depth-capped case:
`BlastRadiusAnalyzer::analyze` (`blast_radius.rs:104`, delegating at `:132`) is a **bounded reverse BFS
over `Calls` edges**, with a depth cap `DEFAULT_TRAVERSAL_DEPTH = 10` (`blast_radius.rs:7`, `:143`), and
cycle tolerance via `impact_ids.insert(...)` dedup (`:160`).

Depth cap 10 is an engineering admission: full closure over a huge graph is expensive, and "10 levels of
callers" answers ~all real review questions.

## Level 2: transitive closure (the real thing)

The transitive closure of a graph is the set of all reachable pairs. For impact analysis you want, for
each node, the set of nodes that reach it — a **reachability matrix** of `V²` bits.

`V²` bits sounds absurd: at 150k nodes that's 22.5 Gbit ≈ **2.8 GB**, and rgctl's own doc states
`O(V²/64)` ≈ **3.4 GB at 150K nodes** (`blast_radius_scc.rs:9-12`). So it does three things to make it
tractable:

### 2a. Collapse cycles with SCC

A **strongly connected component** is a maximal set of nodes all reachable from each other. Mutual
recursion, `a→b→a`, forms one SCC.

Collapse each SCC into a single supernode and you get the **condensation**, which is always a **DAG**
(directed acyclic graph). That is the key move: on a DAG, reachability is well-defined, terminating, and
computable in topological order — no visited-set hacks.

Three classic algorithms compute SCCs:

| Algorithm | Passes | Notes |
|---|---|---|
| **Kosaraju–Sharir** | 2 DFS (one on the reversed graph) | conceptually simplest; needs reverse adjacency |
| **Tarjan** | 1 DFS | one pass, but recursion depth risk on big graphs |
| **Nuutila** | 1 DFS, improved | faster variant of Tarjan |

rgctl uses **iterative Kosaraju–Sharir** for the blast-radius engine
(`structural_topology.rs:181`; pass 1 DFS finishing times on the reverse CSR at `:191`, pass 2 forward
DFS in reverse finishing order at `:216`), restricted to `Calls` edges (`blast_radius_scc.rs:107`), then
builds the condensation DAG (`:135`) deduplicating inter-SCC edges via `added_edges` (`:173`).

*Iterative*, not recursive, on purpose: recursive DFS overflows the stack on deep call chains — the same
reason `AGENTS.md` caps AST walks at 2048 and uses large worker stacks.

And note the inconsistency-in-the-repo worth knowing: `callgraph.rs:383` uses
`petgraph::algo::tarjan_scc` for its `recursive_functions()` helper. Two SCC implementations coexist.
That's normal in a large codebase, and a good thing to notice as a reader.

### 2b. Bitset union in topological order

With the DAG in hand, compute reachability bottom-up over a topological order:

```rust
reach[scc] |= reach[parent]     // for each DAG edge parent → scc
```

Each `reach[scc]` is a `BitSet` row. Union is 64 nodes per machine word, so cost is `O(V²/64)` operations
— 64× better than a naive boolean matrix, and vectorizable. rgctl does exactly this
(`blast_radius_scc.rs:217-232`, keyed by `petgraph::algo::toposort` at `:213`).

**Then a query is one bit read:** `reachability_store.row_bitset(scc_id)` (`blast_engine_snapshot.rs:324`)
+ expanding SCC members to UUIDs (`blast_radius_scc.rs:305-312`). That's the millisecond blast radius.

### 2c. Precompute at discover time, compress, and adapt

- **Discover time:** SCCs, condensation, member lists, node→SCC map and the reachability rows are computed
  during `discover` and serialized to `.rgctl/blast_engine.snapshot.bin`
  (`blast_engine_snapshot.rs:1-5`, written from `discover_impl.rs:1671`, validated by digest at `:1675`).
  Rows are zstd-compressed per SCC, with trivial self-only rows elided (`blast_engine_snapshot.rs:3-5`).
- **Query time:** mmap + decompress one row.
- **Adaptive regime:** if `scc_count / node_count >= FLAT_SCC_COMPRESSION_THRESHOLD = 0.90` — i.e. the
  graph is *flat* (almost no recursion, which is true of most real code) — eager closure is skipped and
  rows are computed on demand by DAG traversal (`ReachabilityStore::from_dag_on_demand`,
  `blast_engine_snapshot.rs:261`; branch at `blast_radius_scc.rs:202`). Trade memory for repeated work,
  chosen by a measured property of the graph.

That adaptive branch is the most instructive line of engineering in the stage: **the right algorithm
depends on a measured property of the input**, so the system measures it and switches.

## The fixture, honestly

```bash
cd learning/fixtures/ecommerce-java
rgctl -f json blast-radius 'CartService::clearCart'
```

```json
"metrics": { "score": 25.05, "direct_callers_count": 1, "impact_zone_size": 1 },
"topology": { "scc_component_id": 1496,
              "direct_callers": [ { "fqn": "…CoolstoreOrderService.checkout" } ],
              "impact_zone":    [ { "fqn": "…CoolstoreOrderService.checkout" } ] }
```

`scc_component_id: 1496` is the payoff of everything above: the query located the *component*, read one
bitset row, and expanded. And `discover` reported **22 circular dependencies** in this 66-file fixture —
cycles are not exotic, they're ordinary. Any algorithm that ignores SCC is wrong on this fixture, today.

## Dead code is the same primitive, inverted

`DeadCodeAnalyzer::analyze` (`dead_code.rs:210`) does a **forward BFS from entry points** over
`BFS_EDGE_TYPES` (`dead_code.rs:33`); anything unreached is a dead-code candidate (`:505`). It also
reports **isolated dead cycles** — a mutual-recursion island with no external caller — via
`isolated_dead_cycles` (`:514-518`), suppressing the callees inside it.

So: blast radius = reverse reachability; dead code = forward reachability from roots. One primitive, two
products.

## Complexity summary

| Approach | Precompute | Memory | Query |
|---|---|---|---|
| BFS per query | — | O(V) | O(V+E) |
| Depth-capped BFS (rgctl's `BlastRadiusAnalyzer`) | — | O(V) | O(bounded subgraph) |
| Bitset closure (rgctl's `BlastRadiusEngine`) | O(V+E) SCC + O(V²/64) | O(V²/64) rows, zstd'd | **O(1)** + decompress |
| On-demand DAG traversal (flat-graph branch) | O(V+E) | O(V+E) | O(V+E) |

## Drills

`exercises/rust-drills/src/kg03_reachability.rs` (`cargo test kg03`) — implement in order; each
builds on the last:

1. `drill_kg_3_1_bfs_reach` — reverse BFS with a visited set; return sorted node ids.
2. `drill_kg_3_2_find_sccs` — Kosaraju (iterative, explicit stack) returning components.
3. `drill_kg_3_3_ancestors_via_scc` — collapse to a condensation DAG and search ancestors over it.
   The test diffs your answer against a naive reverse BFS on several graphs, including cycles.

## Checkpoint

1. Why must you collapse SCCs *before* computing closure on a cyclic graph? What concretely goes wrong if
   you don't?
2. Kosaraju needs the reversed graph. rgctl already stores incoming adjacency (stage 5), so the reverse
   DFS is free. Would Tarjan have been cheaper given that storage? Argue both ways.
3. The flat-graph branch triggers at ≥90% SCCs. Explain in one sentence why a codebase with almost no
   recursion makes eager closure pure waste.
4. `blast-radius` on the fixture gives `impact_zone_size: 1`, but `discover` said 22 circular
   dependencies exist. Reconcile these two facts.

**Next:** `04-scale-csr-and-mmap.md` — how 6.35M edges fit in memory and open instantly.
