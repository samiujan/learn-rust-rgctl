# Where to go next: contribution paths and the practice loop

> Read after stages 1–6 and the two traces. This is the "you can now read this codebase" doc.

## The practice loop (use it every week)

```
pick a question → run rgctl to get the answer → read the code that produced it → write 20 lines → verify
```

Concretely, the loop that will teach you the most:

```bash
cd ../rgctl
rgctl discover .                     # index rgctl with rgctl (93 crates, ~1M+ lines of Rust)
rgctl -f json inventory --by type
rgctl -f json find --type struct --scope rgctl_graph::schema --limit 10
rgctl -f json callers neighbors --class CodeGraphCsr --depth 1
rgctl -f json blast-radius 'CodeGraphCsr::out_neighbors'
```

You now have a graph **of the code you are reading**. Every question about the codebase is a query, and
every query is a chance to check the graph against reality. That feedback loop — query, then verify in
source — is how you build real intuition about both Rust and knowledge graphs.

Two rules: `.rgctl/` is gitignored (safe), and never leave a query answer unverified — read the source line.

## Path A — "I want to understand it deeply" (reading plan)

Two weeks, ~1 hour/day, in this order:

| Day | Read | Goal |
|---|---|---|
| 1–2 | `schema.rs`, `plugin-api/src/lib.rs:92,502` | Know every node/edge type and both data models |
| 3 | `pipeline.rs:159-270` | The ingest as one function |
| 4 | `stream.rs` (all 229 lines) | Concurrency model |
| 5 | `segmented_spill.rs:241-360` | External sort → columnar |
| 6 | `columnar_snapshot.rs:1-70, 467-580, 772` | On-disk format, hot/cold split |
| 7 | `structured_query.rs:294-330, 915-1010, 1466` | Query engine |
| 8 | `blast_radius_scc.rs` + `structural_topology.rs:181-240` | SCC + bitset closure |
| 9 | `community.rs:198-215, 585-760` | Fast-Leiden |
| 10 | `centrality.rs:405-460` + `centrality_approx.rs:11-50` | PageRank + sampling |
| 11 | `cfg_builder.rs:320` + `dominance.rs:29` | CFG + CHK |
| 12 | `dataflow.rs:128` + `pdg.rs:184` + `slicing.rs:117` | The CPG stack |
| 13 | `docs/internal/pr-review-checklist.md` | How the project reviews code |
| 14 | One `rgctl-lang-*` plugin end to end | The plugin contract |

## Path B — "I want to contribute code"

### Good first areas (in ascending difficulty)

1. **Docs drift fixes.** You already have a list: `docs/internal/01-mental-model.md`'s drift ledger.
   Fixing `RGCL` → `RBGR`, v2 → v4, the stale file paths in `analysis-architecture.md`, and the
   `discover`/`tokio` claim is genuinely useful, small, and requires exactly the verification skill this
   course taught. Note: user-facing guides live in the **rgctl-website** repo, not this one.
2. **JSON contract tests.** `structured_query.rs` result envelopes vs `docs/json-api.md`. Add a test
   asserting the field names in the doc match the struct — that's how you stop drift recurring.
3. **A new language plugin.** The most self-contained real work: implement the plugin trait for a Tier-2
   language, register in `languages.toml`, follow `docs/language-testing-guide.md`. You'll learn the
   `Symbol`/`Relation` model by producing them.
4. **Analysis features.** Small graph queries (a new `inventory --by` dimension, a new centrality measure
   over `FlatGraphIndex`). Well-trodden path, clear test locations.
5. **CPG depth.** The hardest: new language CFG/def-use support. Requires everything from stage 6.

### The rules that will actually bite you

From `rgctl/AGENTS.md` — read it in full before your first PR, but these are the ones a newcomer trips on:

| Rule | Why |
|---|---|
| No `unwrap()` in library paths | A corrupt snapshot must be an error, not a crash |
| No `serde_json::Map` on hot `Symbol`/`Relation` fields | ~1M allocations per discover; use typed fields |
| No `O(files) × O(symbols)` scans | That's the difference between 48 s and an hour |
| Don't block the async executor | `spawn_blocking` / Rayon |
| Never add tests against `rgctl gql` | Deprecated; use structured verbs |
| **`./scripts/preflight-pr.sh --quick` before concluding any change** | fmt + clippy gates + test-target compilation |
| No AI `Co-Authored-By` trailers | CI enforces DCO `Signed-off-by` only |
| Nothing plan-shaped in `rgctl` commits | Proposals live in `rgctl-plan` (OpenSpec) |

### The workflow (from the workspace `AGENTS.md`)

1. **Propose** in `rgctl-plan`: `openspec/changes/<change-id>/` — proposal → `specs/` → `tasks.md`.
2. `openspec validate <change-id> --strict`.
3. **Implement** in `rgctl`, ticking `tasks.md` as tasks land.
4. **Two commits, one per repo.** Never merge them.
5. `openspec archive <change-id>` when merged.

So even a small fix that changes behaviour should have a proposal. A pure docs fix usually doesn't — check
`openspec list` first to see whether a change already covers it.

## Path C — "I want to build something on top"

Things rgctl's design makes possible, roughly easiest first:

1. **A CI guard.** `rgctl -f json blast-radius '<symbol>'` on changed symbols; fail the build above a
   threshold. Deterministic JSON makes this a 20-line script.
2. **A custom report.** Read `relations-calls.json`, compute per-package fan-in/fan-out, emit a markdown
   table. You'll be doing exactly what `inventory` does, but for your team's question.
3. **An agent tool.** Wrap `rgctl -f json callers` as a function an LLM can call. The structured error
   envelope (`error_code`, `candidates`, `recovery_command`) is designed for this — study
   `rgctl-error/src/lib.rs:12`.
4. **A new consumer of the snapshot.** Everything you need is in `graph_source.rs`'s `GraphSource` /
   `DashboardGraphView`. Reading `graph.snapshot.bin` directly means respecting `b"RBGR"` + v4 + the
   136-byte header + 64/40-byte rows.
5. **Your own graph, informed by rgctl.** The capstone in `../exercises/mini-graph/` is the on-ramp.

## Mastery checklist

You understand rgctl properly when you can answer these **without looking**:

- [ ] Name the 7 ingest stages and say which are parallel.
- [ ] Explain why pass 1 cannot resolve edge endpoints, and what hint fields exist because of that.
- [ ] Sketch the CSR layout including the `N+1` sentinel, and say why reverse adjacency is stored.
- [ ] Explain the hot/cold node split and `COLD_EXT_DESERIALIZATIONS`.
- [ ] Recite: SCC → condensation → bitset closure in topological order → `O(1)` query.
- [ ] Say what magic bytes are in `graph.snapshot.bin` and which format version (**`RBGR`, v4** — not what
      the docs say).
- [ ] Explain why `blast-radius` doesn't use `CodeGraphCsr` but `community` does.
- [ ] Name the CPG stack bottom-up and the algorithm at each layer.
- [ ] Predict which of `find`/`callers`/`blast-radius`/`slice` touches cold extensions.
- [ ] Find a doc/code disagreement in under five minutes.

If you can do 8 of 10, you can review PRs in this repo. That's the real finish line.

## Final note on how to keep learning Rust

Don't read more Rust books. **Write Rust that has to be correct under load.** The three exercises that
teach the most, in order:

1. Implement your own bounded channel + thread pool (`exercises/rust-drills`, drill 05).
2. Implement CSR + BFS + SCC + bitset closure yourself (`drills 03, 06` and the capstone).
3. Make a 1M-edge graph query run in under a millisecond — then profile it and find out you were wrong
   about where the time went.

That third one is why rgctl looks the way it does.
