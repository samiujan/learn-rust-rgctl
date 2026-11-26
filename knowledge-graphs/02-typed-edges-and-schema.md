# Stage 2 (Knowledge graphs) — Typed edges, schema, and versioning

> **Prereq:** KG stage 1. **Pairs with:** `rust/02-enums-match-result.md`. **Drills:** `kg02`

## The one idea

A knowledge graph is only as good as its **schema**. Two design choices separate a real graph from a pile
of triples:

1. **Edge types are closed and typed** — an enum with N members, not a free-form string.
2. **The schema is versioned on disk** — because you will change it, and old snapshots must not silently
   misread.

An untyped graph (`("a", "calls", "b")` as three strings) works in a demo and collapses in production:
`"calls"` vs `"call"` vs `"CALLS"` fragments your graph, no query can be validated, and nothing tells you
when a producer starts emitting a relationship type your algorithms don't understand.

## Property graph vs RDF — which is rgctl?

Two families exist:

| | RDF (subject–predicate–object triples) | Property graph |
|---|---|---|
| Edge attributes | reification (extra nodes) | first-class on the edge |
| Types | IRIs, open by default | schema, closed by convention |
| Query | SPARQL | Cypher/Gremlin/SQL-ish |
| Good at | open-world data integration | application graphs with known schema |

**rgctl is a property graph.** Nodes carry fields (`name`, `location`, `visibility`); edges carry a typed
kind plus metadata (`call_site_start_byte`, `indirect_call`). See
`crates/rgctl-plugin-api/src/lib.rs:502` for `Relation` — the fields `to_qualified_hint`,
`call_site_start_byte`, `indirect_call` are edge *properties*, not reified nodes.

For code, property graph is the right choice: the schema is knowable (it's a language), and you want
tight, typed, queryable edges rather than open-world inference.

## rgctl's schema, concretely

### Node types — 37 variants

`crates/rgctl-graph/src/schema.rs:173`, e.g. `Function`, `Class`, `Struct`, `Enum`, `Interface`,
`Module`, `Variable`, `File`, `ConfigKey`, `Import`, `Table`, `Dependency`, `Job`, `AnsibleTask`…

### Edge types — 35 variants

`crates/rgctl-graph/src/schema.rs:252`. Grouped by purpose:

| Group | Edge types | Enables |
|---|---|---|
| Structural | `Contains`, `DefinedIn` | containment, file→symbol |
| Call / use | `Calls`, `Uses`, `References`, `Instantiates`, `Modifies` | reachability, call graph |
| Type hierarchy | `Implements`, `Extends`, `Overrides` | polymorphism, override resolution |
| Dependency | `Uses`, `DependsOn`, `CoChangesWith` | coupling, blast radius across files |
| Infra / config | `UsesConfig`, `ExposesRoute`, `Injects` | config impact, endpoint mapping |
| Ops ecosystems | `IncludesPlaybook`, `NotifiesHandler`, `UsesTemplate`, … | Ansible/Puppet/Chef graphs |

**Read that table as a product spec.** Each row exists because it enables a class of question. `Calls`
enables blast radius; `Implements` enables "if I change this interface, who breaks?"; `CoChangesWith`
(git churn overlay) enables "these two files always change together." The schema *is* the query surface.

### Why typed edges are load-bearing

Answering "what breaks if I change `clearCart`?" must follow `Calls` edges **only** — or follow `Calls`
plus `Implements` if you care about overrides. If edges were strings, `blast-radius` would have to
string-compare per edge (slow, and typo-fragile). Because `EdgeType` is a `Copy` enum
(`schema.rs:172`), filtering compiles to a `u8` comparison against a constant — and in the CSR the type
is stored as **one byte per edge** (`csr.rs:111`).

The chain from "typed enum" to "fast query" is direct: enum → `u8` code → parallel column → branch-free
filter. You saw `edge_type_to_u8` in `rust/02`; that function exists precisely so the type can live in a
column.

## Schema versioning — the part everyone skips

Two independent version numbers exist, for two different reasons:

1. **`GRAPH_SCHEMA_VERSION: u32 = 2`** (`crates/rgctl-graph/src/schema.rs:169`) — the node/edge model.
2. **`COLUMNAR_SNAPSHOT_VERSION`** (`crates/rgctl-graph/src/columnar_snapshot.rs`, exported in
   `lib.rs`) — the *binary layout* of `graph.snapshot.bin`.

And a third that surprises people, visible in real output:

3. **`schema_version` in JSON output is per-verb.** On the fixture, `status` reports
   `"schema_version": 3` while `find`/`callers`/`relations`/`blast-radius` report `2`. **Each CLI verb
   versions its own response shape**, so a consumer parses `schema_version` per command — not once
   globally. (This is documented ground truth: `../fixtures/REPORT.md`.)

### Three lessons from the retired edge slot

Recall `csr.rs:46` and `:88`:

```rust
// 30 was EdgeType::Violates (Kantra); reserved retired slot — do not reuse.
```

1. **Never renumber.** Codes are persisted in snapshots. Deleting a variant and compacting the numbering
   silently reinterprets every historical file — the worst class of data bug, because nothing errors.
   Instead: reserve the slot, return an error if encountered.
2. **Have an explicit unknown.** `EdgeType::Unknown => 255` lets a newer producer's data be read without
   crashing — degrade, don't fail.
3. **The cost is permanent.** The enum will accumulate holes forever. That is the price of stable
   identity, and it is worth paying (protobuf, Thrift and every wire format make the same trade).

**Rule for your own graphs:** assign ids explicitly (`= 30`), never rely on declaration order.

## The query surface that the schema enables

From the fixture, the verbs that exist *because* edges are typed:

```bash
rgctl -f json relations --edge calls --limit 20          # filter by edge type
rgctl -f json callers clearCart --class CartService      # reverse Calls
rgctl -f json blast-radius 'CartService::clearCart'      # transitive Calls closure
rgctl -f json inventory --by type                        # count by node type
```

Every one of these is a `WHERE edge_type = ?` in graph form. Notably `relations` filters **only** on
type and needs seed arguments (`--from-type`, `--to-type`, `--scope`) or it warns:

```
note: seedless relations without --from-type/--to-type/--scope may return a large edge set
```

That note is a schema-level truth: a fully untyped query over 3942 edges is fine, but over 6.35M it
isn't. **Typed queries are also bounded queries.**

## Anti-patterns to avoid (each one is a real failure mode)

| Anti-pattern | Consequence |
|---|---|
| Edge type as `String` | fragments on spelling; no exhaustive `match`; can't store as `u8` |
| Reusing one `References` type for everything | algorithms can't filter; blast radius becomes meaningless |
| Storing derived edges as if extracted (e.g. transitive `Calls`) | stale on every edit; 10× edge count; cycles reappear |
| Putting node properties in a JSON blob per node | no columnar projection; every query deserializes |
| No schema version | after one deploy, old and new snapshots are indistinguishable |

## Drills

`exercises/rust-drills/src/kg02_schema.rs` (`cargo test kg02`):

1. `dep_kind` + `drill_kg_2_1_count_kinds` — decode stored codes into a `DepKind`, counting known
   kinds while **reporting** unknown codes instead of dropping them (the "degrade, don't fail" rule).
2. `drill_kg_2_2_weighted_neighbors` — traverse neighbours respecting an allowed-type set, merging
   duplicate edges into summed `occurrences`.
3. `drill_kg_2_3_is_impact_edge` — encode the behavioural-vs-structural distinction.

## Checkpoint

1. `Contains` edges are structural; `Calls` are behavioural. Why does blast radius use only `Calls`, and
   what would break if it used both? (Hint: a class contains its own methods.)
2. Explain to a colleague why `EdgeType::Violates = 30` was *retired* rather than deleted-and-renumbered.
3. `status` says `schema_version: 3`, `find` says `2`. What does a correct client do?
4. Design: you want "which REST endpoints reach this DB table?" Which node types and edge types must
   exist? (`ExposesRoute`, `Calls`, `UsesConfig`, `Table` are all already in the schema — find the path.)

**Next:** `03-reachability-and-scc.md` — the algorithm that makes blast radius a millisecond lookup.
