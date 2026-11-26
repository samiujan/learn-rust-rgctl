# Stage 6 (Knowledge graphs) — The CPG: control flow, data flow, and slicing

> **Prereq:** KG 1–5. **Pairs with:** `rust/06`. **Drills:** `kg06`
> **Enable it:** `rgctl discover . --with-cfg` (the fixture's `status` shows `cfg_cpg.ready: false` until you do)
> **Real files:** `crates/rgctl-analysis/src/{cfg_builder.rs, cfg.rs, def_use.rs, dominance.rs, dataflow.rs, pdg.rs, slicing.rs, interprocedural_slicing.rs}`

## The one idea

A call graph says **who** talks to whom. A **Code Property Graph (CPG)** says **what values flow where and
under which conditions**. That's the difference between "this function is reachable" and "this
user-controlled string reaches this SQL query" — i.e. between a nice diagram and an actual vulnerability
finding.

The CPG is not a new data structure. It is a **stack of derived graphs**, each a pure function of the one
below:

```
source code
   ↓  parse (tree-sitter)
AST
   ↓  build_cfg_for_function
CFG          control-flow graph: basic blocks + branches
   ↓                                       ↘
def/use sets                          dominators / post-dominators
   ↓                                       ↘
reaching definitions  ────────────────→  PDG   program dependence graph
                                            ↓
                                        slice (backward/forward, interprocedural)
```

Learn each layer's *question*, not its code:

| Layer | Question it answers | Algorithm (as implemented) |
|---|---|---|
| CFG | What can execute after what? | AST walk → basic blocks + edges (`cfg_builder.rs:320`) |
| Dominance | Is B guaranteed to have passed through A? | iterative Cooper–Harvey–Kennedy (`dominance.rs:29`) |
| Reaching defs | Which assignments can reach this use? | iterative bit-vector gen/kill to fixpoint (`dataflow.rs:128`) |
| PDG | What does this statement *depend on*? | control deps from dominance frontiers + data deps from reaching defs (`pdg.rs:184`) |
| Slice | What is the minimal code producing this value? | Weiser-style worklist closure over PDG edges (`slicing.rs:117`) |

## Layer 1 — CFG

`build_cfg_for_function` (`cfg_builder.rs:320`) walks the AST and emits
`ControlFlowGraph { blocks, edges }` with dense `BlockId(u32)` (`cfg.rs:36`).

Two engineering details that are the actual lesson:

- **Recursion caps, explicitly.** `AST_WALK_MAX_DEPTH = 2048`, `MAX_CFG_STATEMENT_DEPTH = 1024`
  (`cfg_builder.rs:20-23`). A 2,500-arm `elsif` ladder or a deep method chain will blow a worker stack;
  the caps convert a crash into a bounded, reported degradation. `AGENTS.md` pairs this with a
  large-stack Rayon pool (`parallel.rs`, 16 MiB stacks) — defence in depth.
- **Iterative, not recursive, lowering** for `if/elsif` chains. Recursive lowering on pathological input
  is a stack overflow waiting for a bug report.

Queries on a CFG: `reachable_blocks` (`cfg.rs:323`), `prune_unreachable_blocks` (`:355`),
`has_cycle` (`:440`). Note what `prune_unreachable_blocks` gives you: **dead code detection inside a
single function**, which no call graph can see.

## Layer 2 — Dominance

`DominatorTree::build` (`dominance.rs:29`) uses the **iterative Cooper–Harvey–Kennedy** algorithm:
number blocks in reverse post-order, then iterate `idom[b] = intersect(preds)` until stable. It's the
standard because it's simple, fast in practice, and needs no fancy data structures — a dense `Vec<u32>`
idom array.

Why dominance matters for slicing: *A dominates B* means every path to B goes through A. So if a
statement in A controls whether B runs (an `if`), B is **control-dependent** on A. Post-dominators
(`compute_post_dominators`, `dominance.rs:262`) give the same machinery on the reversed CFG.

## Layer 3 — Reaching definitions

`compute_reaching_definitions` (`dataflow.rs:128`) is **iterative bit-vector dataflow to a fixpoint**:
for each block, `gen` (definitions created) and `kill` (definitions overwritten) are bit sets; then
`in = ∪ out[pred]`, `out = gen ∪ (in − kill)` until nothing changes. Stated cost `O(b · d)`
(`dataflow.rs:4`).

This is the canonical framework example — the same shape solves available expressions, liveness, constant
propagation. **Learn this one and you can implement the other eight.** The bit-vector representation is
again a representation win: set union is a word-wise OR.

## Layer 4 — PDG

`ProgramDependenceGraph::build` (`pdg.rs:184`) composes the two previous layers — the classic
Ferrante–Ottenstein–Warren construction:

- **control dependence** from (post-)dominance frontiers
- **data dependence** from reaching definitions

Node identity is **content-hashed** (`deterministic_pdg_node_id`, `pdg.rs:14`) so the same PDG rebuilt
later is byte-identical — which is what makes caching and diffing possible.

This is the layer that answers "what could this value influence?" without tracing by hand.

## Layer 5 — Slicing (what an agent actually wants)

- **Backward slice** (`BackwardSlicer::slice(criterion)`, `slicing.rs:117`): all statements that could
  affect the criterion. This is the "show me the code that produces this value" query.
- **Forward slice** (`:182`): everything the criterion could affect.
- **Interprocedural** (`InterproceduralSlicer::slice`, `interprocedural_slicing.rs:85`): a worklist over
  PDG edges that **crosses call boundaries** on used variables, with a lazy per-function `PdgCache`
  (`:14-16`) so each function's PDG is built at most once.

The interprocedural cache is the design decision to study: slicing across files means building PDGs for
many functions; caching them per query keeps the cost proportional to the slice, not the repo.

## Why this matters more than the call graph for LLM agents

A 2,000-token context window can hold a slice. It cannot hold a repo.

| Question | Call graph alone | CPG |
|---|---|---|
| "Is this input sanitized before the query?" | no idea | backward slice through the sanitizer |
| "Which branches reach this `panic!`?" | reachability only | control dependencies + pruning |
| "What's the minimal code I must read?" | neighbourhood | minimal slice |
| "Unreachable code?" | only whole-function dead code | intra-function unreachable blocks |

rgctl exposes this as `rgctl -f json slice`, `rgctl -f json cpg flows`, and `rgctl -f json inspect`
(lazy CFG/PDG/dominance inspection). Note the word **lazy**: the CPG for a function is built when asked,
not for the whole repo up front — because the full CPG is enormous (`--with-cfg` doubles discover time on
the metasfresh corpus: 9.3 s → 26 s, per the README).

**That cost is the fundamental trade of CPGs:** call graphs scale to 72k files because they're one edge
per call site. Dataflow graphs scale to *one function at a time* because each needs dominators and a
fixpoint. Knowing which layer a question needs is the skill.

## Honest state of the art (say this out loud in review)

- Aliasing is not modelled precisely: `a.b.c = x` may or may not be the same store as a later `a.b.c`.
- Field sensitivity is partial (see `field_write.rs`, `field_write_locals.rs`).
- Reflection, dynamic dispatch, metaprogramming: invisible.
- Interprocedural slices are *may*-slices — they over-approximate, by design. A result is a
  "must read this" set, never "this is exactly the flow."

## Drills

`exercises/rust-drills/src/kg06_cfg.rs` (`cargo test kg06`):

1. `drill_kg_6_1_successors` — compute successors for a toy instruction list with conditional and
   unconditional jumps. This is the edge set of a CFG in ~15 lines.
2. `drill_kg_6_2_reachable + drill_kg_6_3_unreachable` — prune unreachable blocks; prove your dead-code detector works.

## Checkpoint

1. A statement is control-dependent on an `if` in block A. Which two algorithms do you need before you can
   say that?
2. Why is the CPG built lazily per function while the call graph is precomputed for the whole repo? Use the
   metasfresh 9.3 s → 26 s figure.
3. `--with-cfg` on the fixture: run it and check `rgctl -f json status` → `cfg_cpg.ready`. What changed in
   `.rgctl/`, and roughly how much bigger?
4. Give one question a reviewer asks that a *backward* slice answers better than a call graph, and one it
   answers worse.

**Next:** the rgctl track — `rgctl/01-mental-model.md`, where all twelve docs become one system.
