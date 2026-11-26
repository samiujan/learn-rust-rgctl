# Trace: how a query becomes an answer

> The other half of the system. Read after `02-trace-discover.md`. Paths relative to `../rgctl/`.
> Real files: `crates/rgctl-graph/src/{structured_query.rs, snapshot.rs, query.rs}`,
> `crates/rgctl-analysis/src/blast_radius_scc.rs`, `src/cli/*.rs`

## The one-sentence model

> A query opens the mmap snapshot, **resolves your name to one node id**, builds the one typed adjacency
> it needs, does a bounded BFS over it, and formats rows. No `MemoryBackend`. No full graph load.

## There are two query engines (don't confuse them)

| Engine | File | What it is | Status |
|---|---|---|---|
| **Structured query** | `structured_query.rs` (2916 lines) | deterministic, mmap-native, versioned JSON; powers `find`/`callers`/`callees`/`relations`/`inventory` | **the real one** |
| **String DSL** | `query.rs` (372 lines) | `type:function name:*Cart*`, `\|` compounds, over a *hydrated* `MemoryBackend` | legacy/auxiliary |
| **GQL** | `crates/rgctl-gql` | the old Cypher-ish graph query language | **deprecated** — do not build on it |

`AGENTS.md` is explicit: never write new tests against `gql`. Test the structured verbs.

## The structured query path

`StructuredQuery<'a>` (`structured_query.rs:294`) is constructed from `&SnapshotNodeStore`
(`:300`) — i.e. **from an mmap store**, not a materialized graph. It documents this at `:1`.

Schema: `STRUCTURED_QUERY_SCHEMA_VERSION = 2` (`:20`). (Remember from the drift ledger: `status` reports 3;
each verb versions its own envelope.)

### The verbs

| Verb | Method | Line |
|---|---|---|
| resolve a seed name → one `Node` | `resolve_symbol(symbol, filters)` | `:526` |
| `find` | `find(pattern, filters)` | `:628` |
| `callers` / `callees` | `call_neighbors(symbol, incoming, depth, filters)` | `:915` |
| `relations` | `relations(symbol, edge, direction, from_type, to_type, depth, filters)` | `:1012` |
| `inventory --by type` | `inventory(by, filters)` | `:1218` |
| helper: member functions of a type | `collect_member_functions_of_type` | `:862` |

Result envelopes: `FindResult` (`:187`), `CallNeighborsResult` (`:201`), `RelationsResult` (`:222`),
`InventoryResult` (`:238`). Rows: `EntityRow` (`:130`), `EdgeRow` (`:169`).

Filters: `QueryFilters` (`:263`) — `node_type`, `file_glob`, `lang`, `scope`, `scope_mode`, `class`,
`line`, `limit`, `count_only`, `exact`, `annotation_names`, `show_attributes`, `annotation_arg_index`.
`ScopeMode` is `Inside` / `Outside` / `Crossing` (`:104`) — segment-boundary matching, which is why
`--scope com.example.ecommerce.service` doesn't also match `…servicehelpers`.

### Anatomy of `callers`

```bash
rgctl -f json callers clearCart --class CartService --depth 1
→ 1 caller: com.example.ecommerce.coolstore.service.CoolstoreOrderService.checkout
```

1. **Resolve** — `resolve_symbol` (`:526`) turns `clearCart` + `--class CartService` into exactly one
   node id, or an error listing `candidates` (the `rgctl-error` envelope). Ambiguity is a *first-class
   failure*, not a silent pick.
2. **Build typed adjacency** — `build_typed_adjacency(EdgeType::Calls)` (`:1466`): one sequential walk
   over the edge table (`store.for_each_edge`, `snapshot.rs:421`) producing
   `HashMap<Uuid, Vec<Uuid>>` in **both** directions.
3. **BFS** — from the seed with `depth.max(1)`, dedup via `HashSet` (`:921-950`).
4. **Container expansion** — if the seed is a class/interface, its member functions are added as hop-0
   seeds, and `Injects` edges are folded in as 1-hop callers (`:926`, `:948`). This is why asking about a
   *class* works like asking about all its methods.
5. **Filter + project** — `--scope` filters neighbours (not the seed, `:523-525`); rows → `EntityRow`;
   `truncate(limit)`.

### The honest complexity note (read it, it's a model of engineering honesty)

`structured_query.rs:5-9` states plainly that this is `O(E_type)` **per invocation** — the adjacency map is
rebuilt for every query, and `CodeGraphCsr` is not used. For a CLI invocation on a warm snapshot that's
fine (milliseconds on the fixture; sub-second on big repos). It would be wrong for a long-running server
answering thousands of queries — which is why the dashboard/service paths use other machinery.

**Lesson:** the same operation has different right answers at different call frequencies. Read the comment,
not just the code.

### `relations` builds an aggregated edge list

`relations` (`:1012`) branches seeded (`relations_seeded`) vs seedless (`relations_seedless`, `:1024`).
The seedless path walks **every** edge and **aggregates duplicate stored edges into distinct
`(source, target)` pairs with an `occurrences` count** (`:1033-1070`) — which is why the v2 envelope notes
aggregation, and why the CLI warns on seedless queries:

```
note: seedless relations without --from-type/--to-type/--scope may return a large edge set
```

Your fixture: `relations --edge calls` → `total: 290`, `returned: 20`.

## Where `blast-radius` goes instead

`blast-radius` does **not** go through `structured_query`. It uses the precomputed engine:

1. mmap `.rgctl/blast_engine.snapshot.bin`
2. `ReachabilityStore::row_bitset(scc_id)` (`blast_engine_snapshot.rs:324`) — one decompressed bitset
3. expand SCC members → UUIDs (`blast_radius_scc.rs:305-312`)

That's the discover-time/query-time split from KG stage 3, and it's why the answer is instant. The
`metrics`/`topology`/`gatekeeping` envelope you saw in `fixtures/expected/blast-radius-clearCart.json` is
produced from those bitsets.

Small-graph path: `BlastRadiusAnalyzer` (`blast_radius.rs:104`) does bounded reverse BFS with
`DEFAULT_TRAVERSAL_DEPTH = 10` instead. Two implementations, two cost profiles — pick by graph size and
whether the snapshot exists.

## The `GraphView` that doesn't exist

Several rgctl-adjacent docs mention "`GraphView`". There is no such type. The real abstractions:

- `GraphSource<'a>` enum (`graph_source.rs:70`) — `Memory(&MemoryBackend)` | `Mmap(&MmappedGraphSnapshot)`
- `DashboardGraphView` trait (`graph_source.rs:268`) — `node_count`, `edge_count`,
  `snapshot_content_digest`, `node_idx_by_id`, `for_each_hot_node`, `for_each_hot_edge`
- `PetGraphView` (`crates/rgctl-analysis/src/graph_utils.rs:58`) — a petgraph compatibility façade over
  typed CSR, for analysis code

If you're writing a consumer that must work on both a live backend and a snapshot, **`GraphSource` is the
type you want.**

## The full query path, hop by hop (for `callers`)

| Hop | Code | What |
|---|---|---|
| 1 | `src/main.rs:13` → `src/cli/mod.rs:1796` | same dispatch as discover |
| 2 | `src/cli/mod.rs` `Commands::Callers` arm | → `cli::callers`-style handler |
| 3 | `src/cli/args.rs:69` | `SymbolTargetArgs` — seeds (`--class`, `--file`, `--line`) + `--depth` |
| 4 | `MmappedGraphSnapshot::open` (`snapshot.rs:117`) | mmap + magic `b"RBGR"` + version |
| 5 | `SnapshotNodeStore` (`snapshot.rs:224`) | the read handle |
| 6 | `StructuredQuery::new(&store)` (`structured_query.rs:300`) | |
| 7 | `call_neighbors(...)` (`:915`) | resolve → adjacency → BFS → project |
| 8 | JSON envelope + `schema_version: 2` | stdout only; **never scrape stderr** |

## Exercises

1. **Predict then verify.** Before running, write down how many callers `clearCart` has and why. Then run
   `rgctl -f json callers clearCart --class CartService`. If you predicted 1, check you understand
   *container expansion* (point 4 above) and why `CoolstoreOrderService.checkout` counts as direct.
2. **Ambiguity practice.** Run `rgctl -f json callers save` (no `--class`). Read the structured error:
   `error_code`, `candidates`, `recovery_command`. This is the agent-ergonomics design — errors that teach
   the next command.
3. **The `--scope` trap.** Run `rgctl -f json find --type function --package com.example.ecommerce.service`
   (returns 0, ecosystem PyPI) vs `--scope com.example.ecommerce.service` (10 of 53). Explain the
   difference and why the first is dangerous for an LLM agent.
4. **Count edges yourself.** From `fixtures/expected/relations-calls.json`, count distinct
   `(source, target)` pairs in the 20 returned and compare with `occurrences` sums. Confirm the aggregation
   claim in the code.

**Next:** `04-where-to-contribute.md` — what to do once you can read this.
