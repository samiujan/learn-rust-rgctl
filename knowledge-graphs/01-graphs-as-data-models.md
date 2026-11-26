# Stage 1 (Knowledge graphs) — What a graph actually buys you

> **Prereq:** none. **Pairs with:** `rust/01-ownership-borrowing.md`. **Drills:** `kg01`
> **Fixture:** `../fixtures/ecommerce-java` (1520 nodes, 3942 edges)

## The one idea

A **graph** is the right data model when your questions are about *relationships*, not records. A table
answers "what are the fields of row 42?" A graph answers "what depends on row 42?"

Formally, rgctl's graph is a **directed, labelled multigraph**:

- **Nodes** (vertices): symbols — functions, classes, files, imports.
- **Edges** (arcs): typed relations — `calls`, `contains`, `extends`, `implements`.
- **Directed**: `a calls b` does not imply `b calls a`. Direction is the whole point.
- **Multigraph**: two functions in different files may both call the same target; parallel edges with
  different call sites are allowed and meaningful.
- **Labelled**: every edge carries a type, and algorithms filter on it.

That's the entire data model. Everything else in this course is consequences.

## Why not just grep / IDE / a relational DB?

You *can* answer these questions other ways. The question is what it costs as the codebase grows.

| Question | grep / files | relational DB | graph |
|---|---|---|---|
| Who calls `clearCart`? | regex, then manually filter false positives | `JOIN` on an edges table — fine | 1 reverse-adjacency lookup |
| Who *transitively* calls it (depth N)? | N greps + manual stitching | recursive CTE (fine, but slow at depth) | BFS/DFS, or a precomputed closure |
| What breaks if I change it (blast radius)? | guesswork | recursive CTE over millions of rows | one bitset read (rgctl precomputes) |
| Shortest path between two symbols? | — | recursive CTE, expensive | BFS |
| Are there cycles (mutual recursion)? | — | hard to express | SCC decomposition |
| Which functions cluster into modules? | — | very hard | community detection |
| 3 hops through mixed edge types? | impractical | write it | natural |

`grep` answers *"does this string appear?"* A graph answers *"how are these things connected?"* Those are
different questions, and code review, refactoring safety, and LLM context windows are all *connection*
questions.

**The scale argument is decisive.** rgctl indexes the Linux kernel as 1.76M nodes and 6.35M edges in
~48 s. Answering "transitive callers of this function" by repeated grep is not "slower" — it's
infeasible, because each grep re-reads the tree and you stitch results by hand with no cycle detection.

## What the fixture graph contains

Real output, from `rgctl -f json inventory --by type`:

| Node type | Count | What it is |
|---|---|---|
| `configkey` | 454 | config keys (`pom.xml`, properties) |
| `function` | 369 | methods |
| `import` | 314 | import statements (as nodes! — see below) |
| `class` | 125 | classes |
| `file` | 73 | files |
| `module` | 72 | Java packages |
| `variable` | 45 | fields/locals |
| `annotation` | 41 | `@Transactional`, `@Service` |
| `interface` | 9 | interfaces |
| *(26 more types, all zero)* | 0 | COBOL/Ansible/Chef/Puppet tables, structs, enums — foreign ecosystems |

Two things to notice, both are design lessons:

1. **A third of the nodes are not symbols.** `configkey` and `import` outnumber classes. A code graph is
   not "the AST" — it's whatever participates in a relationship you care about. Config keys matter
   because `uses_config` edges let you answer "which code breaks if I change this property?"
2. **The type list is a schema with 37 variants, most empty for Java.** That's deliberate. One graph
   model serves 60+ languages and infrastructure formats. Have a `Table` node type even if your Java repo
   has none — the alternative is per-language graph models and no cross-language queries.

## Direction matters more than you think

Take `CartService::clearCart`. The fixture says:

```
rgctl -f json callers clearCart --class CartService --depth 1
→ 1 caller: CoolstoreOrderService.checkout
rgctl -f json blast-radius 'CartService::clearCart'
→ score 25.05, direct_callers_count 1, impact_zone_size 1
```

- **Forward** (`callees`, following outgoing `calls`): what does this depend on? Useful for understanding
  a function's behaviour.
- **Reverse** (`callers`, following incoming `calls`): what depends on this? Useful for *changing* it
  safely.

Refactoring safety is a reverse-reachability question. That's why rgctl materializes *incoming*
adjacency in its CSR (`crates/rgctl-graph/src/csr.rs:112-117`) — the reverse direction is the one you
need at query time, and scanning all 6.35M edges to find incoming ones would be catastrophic.

**Lesson:** the direction you need is the direction to optimize storage for. Most graph libraries make
you choose; production systems store both.

## Degrees: the first cheap analytics

For a node v:

- **out-degree** = number of outgoing edges (how many things it uses)
- **in-degree** = number of incoming edges (how many things use it)

High in-degree = a hub, a utility, a bottleneck. High out-degree = a god-function. `rgctl`'s
`analysis-architecture.md` and centrality report build on exactly this, and `findAll` in the fixture is
the top PageRank hotspot — a classic repository method.

Before reaching for fancy algorithms, remember: **degree counts answer a surprising number of real
questions** ("what are the 10 most depended-on functions?"). rgctl's dead-code, clones, and blast-radius
all start from a cheap structural property.

## Contract with the rest of the course

Every stage adds one layer:

1. **Now:** nodes + typed edges (a multigraph).
2. Stage 2: a *schema* that makes edge types and node types compile-checked and versioned.
3. Stage 3: reachability — traversal, closure, SCC.
4. Stage 4: how the graph is *produced* from source (the hard part).
5. Stage 5: how it's *stored* at 6M edges (CSR, mmap).
6. Stage 6: how to enrich the graph with *program-semantic* edges (CFG/PDG).

## Drills

`exercises/rust-drills/src/kg01_degree.rs` (`cargo test kg01`) — plain Rust over small in-memory
graphs, no rgctl dependency:

1. `drill_kg_1_1_degrees` — compute in/out degree from an edge list.
2. `drill_kg_1_2_neighbors_of_type` — return neighbours filtered by edge type (your first
   "typed traversal").
3. `drill_kg_1_3_hubs` — return the top-k nodes by in-degree. Run it on the fixture's
   `relations-calls.json` interpretation later in the capstone.

## Checkpoint

1. `grep -r "clearCart" .` finds 4 hits; rgctl reports 1 caller. Name two reasons the counts differ, and
   say which is correct for "what breaks if I change the signature."
2. Why does the graph contain `import` nodes? What edge types would connect an import to the symbol it
   brings in?
3. Design decision: if you were modelling a Python monorepo, which three node types would you add beyond
   rgctl's 37? Justify each by the *question* it enables.

**Next:** `02-typed-edges-and-schema.md` — why "calls" must be a type, not a string.
