# rgctl v0.4.27 fixture harvest — `ecommerce-java`

Binary: `rgctl v0.4.27 (https://github.com/rgctl/rgctl)`. Fixture copied to
`learning/fixtures/ecommerce-java` (66 `.java` files, package `com.example.ecommerce`); the source
checkout under `rgctl/rgctl-tests/` was left untouched (verified: no files modified there).


> **Version note:** every number here is from v0.4.27. Re-indexing the same 66 files with
> v0.4.30 yields 1524 nodes / 3920 edges, and each version refuses the other's snapshot
> (`unsupported graph snapshot version 4`). Delete `.rgctl/` before switching binaries.

`rgctl discover .` summary (stdout, ANSI stripped):

```
==> Analyzing: /Users/sami/code/rgctl-workspace/learning/fixtures/ecommerce-java
[✓] Indexed 72 files -> 1520 nodes, 3995 edges (0.1s)
[✓] Analyzed 369 functions (avg complexity: 1.2, 1 high, 2 medium)
[✓] Detected 1131 communities (modularity: 0.73)
[*] Top hotspot: findAll (PageRank: 0.0051)
[!] Found 22 circular dependencies
[✓] Saved to .rgctl/ (0.2 MB total)
```

## (a) Command → output → key counts

All commands run with `cwd = learning/fixtures/ecommerce-java`.

| Command (exact) | Output file | schema_version | Key counts |
|---|---|---|---|
| `rgctl discover .` | *(stdout → `logs/discover.stdout.txt`)* | n/a | 72 files, 1520 nodes, 3995 edges, 369 functions, 1131 communities |
| `rgctl -f json status` | `expected/status.json` | 3 | nodes 1520, edges **3942**, `index_current: true`, 0 dirty |
| `rgctl -f json inventory --by type` | `expected/inventory-by-type.json` | 2 | 37 type buckets, counts sum = 1520 |
| `rgctl -f json find --type class --limit 10` | `expected/find-classes.json` | 2 | `returned` 10 / `total` 125 |
| `rgctl -f json find --type function --scope com.example.ecommerce.service --limit 10` | `expected/find-service-functions.json` | 2 | `returned` 10 / `total` 53 |
| `rgctl -f json callers clearCart --class CartService --depth 1` | `expected/callers-clearCart.json` | 2 | 1 caller, `total` 1 |
| `rgctl -f json relations --edge calls --limit 20` | `expected/relations-calls.json` | 2 | `returned` 20 / `total` 290 |
| `rgctl -f json blast-radius 'CartService::clearCart'` | `expected/blast-radius-clearCart.json` | 2 | score 25.05, 1 direct caller, impact zone 1 |

Top inventory buckets: `configkey` 454, `function` 369, `import` 314, `class` 125, `file` 73,
`module` 72, `variable` 45, `annotation` 41, `interface` 9 (rest are zero-count buckets for
other ecosystems: `struct`, `enum`, `ansible*`, `chef*`, `puppet*`).

## (b) Representative shapes

`status.json` — keys `schema_version, command, status, repo, snapshot, digest, nodes, edges,
index_current, dirty_files, files_added, files_changed, files_deleted, watcher_alive,
update_queue_pending, capabilities`:

```json
{ "schema_version": 3, "command": "status", "status": "ok",
  "repo": ".../ecommerce-java",
  "snapshot": ".../ecommerce-java/.rgctl/graph.snapshot.bin",
  "digest": "5a4d389e…", "nodes": 1520, "edges": 3942, "index_current": true,
  "capabilities": { "structural_graph": { "ready": true, "unlock_command": "rgctl discover" },
                    "cfg_cpg": { "ready": false, "unlock_command": "rgctl discover --with-cfg" } } }
```

`inventory-by-type.json` — keys `schema_version, by, counts`; element is `{key, count}`:

```json
{ "schema_version": 2, "by": "type",
  "counts": [ { "key": "function", "count": 369 }, { "key": "class", "count": 125 } ] }
```

`find-classes.json` / `find-service-functions.json` — keys `schema_version, returned, total, entities`;
element is a node record with byte offsets:

```json
{ "name": "JwtTokenProvider",
  "qualified_name": "com.example.ecommerce.security.JwtTokenProvider",
  "type": "class", "file": ".../security/JwtTokenProvider.java",
  "line": 14, "start_byte": 411, "end_byte": 1794,
  "name_start_byte": 435, "name_end_byte": 451,
  "id": "00a7dff2-b434-5b79-b71b-8060a4d64796" }
```

`relations-calls.json` — keys `schema_version, edges, returned, total`; element:

```json
{ "source": { "name": "$lambda$0",
              "qualified_name": "com.example.ecommerce.service.CartService.addItem.$lambda$0",
              "type": "function", "file": ".../CartService.java", "line": 46, "id": "d125ab49…" },
  "edge": "calls", "direction": "out",
  "target": { "name": "getId", "qualified_name": "com.example.ecommerce.entity.Product.getId",
              "type": "function", "file": ".../Product.java", "line": 38, "id": "548d2c15…" },
  "hops": 1, "occurrences": 1 }
```

`callers-clearCart.json` — keys `schema_version, callers, total`; element is a node record
(`... OrderService.checkout`, line 49, `id` `902d7d6b…`), plus `"total": 1`.

`blast-radius-clearCart.json` — keys `schema_version, target, metrics, topology, gatekeeping`:

```json
{ "target": { "id": "ab8a7ecb…", "symbol": "CartService::clearCart",
              "class_context": "CartService", "language": "java",
              "signature": "@Transactional", "canonical_fqn": "CartService::clearCart" },
  "metrics": { "score": 25.05, "direct_callers_count": 1, "impact_zone_size": 1 },
  "topology": { "scc_component_id": 1496,
                "direct_callers": [ { "fqn": "...OrderService.checkout", "id": "902d7d6b…" } ],
                "impact_zone":    [ { "fqn": "...OrderService.checkout", "id": "902d7d6b…" } ] },
  "gatekeeping": { "policy_status": "SKIPPED", "violations": [], "handoffs": [] } }
```

## (c) Syntax surprises

1. **`find --package` does NOT filter by Java package.** In v0.4.27 `--package <COORDS>` means
   *package coordinates (PURL / GAV / crate) → import prefix filter*, i.e. third-party dependencies.
   `rgctl -f json find --type function --package com.example.ecommerce.service` exits **0** but returns
   `{"returned": 0, "total": 0}` plus a `package` block claiming `"ecosystem": "PyPI"` and an
   `"honesty"` note. That raw output is preserved verbatim as
   `expected/find-service-functions-package-flag.json` (silent empty result — a real trap for beginners).
   **Working syntax:** use `--scope` (qualified-name prefix):
   `rgctl -f json find --type function --scope com.example.ecommerce.service --limit 10` → 10 of 53.
2. **`schema_version` is not global.** `status` emits `3`; every other verb tested emits `2`. Fixture
   assertions must be per-verb.
3. **Node/edge counts drift between `discover` and `status`** (3995 vs 3942 edges): `discover` prints
   counts before the final resolution pass. Trust `status.json` / `inventory` (1520 nodes matches exactly).
4. **`discover` PATH is optional** (`[PATH]` defaults to `--repo` or cwd), so `rgctl discover` and
   `rgctl discover .` are equivalent here; both create/refresh `.rgctl/` next to the code. The task's
   `.` form was used. **No leading `./` or path argument was needed for any query** — every verb
   auto-discovers the project-local `.rgctl/` from cwd. Passing `-r/--repo` or `-d/--db` is only needed
   to target a graph from a different cwd.
5. `relations --edge calls` prints a **stderr note** (not an error):
   `note: seedless relations without --from-type/--to-type/--scope may return a large edge set`
   — hence `total: 290` edges, truncated to 20. `relations` also emits `direction: "out"`, so callers
   appear as inverse edges.
6. `blast-radius` takes `<SYMBOL>` positionally and needs `Class::method` quoting in shell; `--depth`
   is optional (default = full transitive closure). `--class` exists for disambiguation.
7. `callers` positional is the **method name only** (`clearCart`), disambiguated with `--class CartService`.
8. Inventory contains **zero-count foreign-ecosystem buckets** (`ansible*`, `chef*`, `puppet*`); filter
   `count > 0` when teaching.
9. Discover writes a real `.rgctl/` (2.7 MB on disk; tool self-reports 0.2 MB payload) — treat the
   fixture copy as containing generated state, and re-run `discover` after any edit.

## (d) Run these yourself

```bash
cd /Users/sami/code/rgctl-workspace/learning/fixtures/ecommerce-java
rgctl discover .                                    # build .rgctl/ (needed once)
rgctl -f json status | head -20                     # 1520 nodes / 3942 edges
rgctl -f json inventory --by type                   # 37 buckets
rgctl -f json find --type function --scope com.example.ecommerce.service --limit 10
rgctl -f json blast-radius 'CartService::clearCart'
```
