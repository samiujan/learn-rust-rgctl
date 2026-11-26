# The rgctl Field Course

A six-stage course to learn **Rust** and **knowledge graphs** by taking apart the real thing:
`rgctl`, a 93-crate Rust code knowledge graph, sitting in `../rgctl/`.

You said you're comfortable in another language and new to Rust. That's the assumption everywhere:
nothing here explains what a variable or a loop is, and nothing asks you to accept "just trust the
borrow checker." Every Rust idea gets a one-line contrast with Python/TS/Java/Go, then points at the
line of rgctl that uses it.

## Why these two topics are one course

Rust and knowledge graphs are usually taught separately, which is a mistake for your goal. rgctl is
exactly where they fuse:

- A knowledge graph forces the interesting Rust questions. You want `O(1)` neighbour lookups over
  6.35M edges, shared immutable node records across a thread pool, and zero-copy reads off a
  memory-mapped file. In Python you'd reach for a database. In Rust you reach for `u32` indices, `&[u8]`,
  `Arc`, and `Cow` — and *that* is where Rust actually clicks.
- Rust's type system is what makes the graph trustworthy. `EdgeType` is an enum with 35 variants, not a
  string. The compiler refuses to let a `Contains` edge be consumed where a `Calls` edge is required.
  Schema enforcement at compile time is the single most important idea in production knowledge graphs.

## How to use this course

Read one stage's docs, do its drills, then run its rgctl commands. Stages are ordered so each one
only needs the ones before it. Expect ~3–5 hours per stage.

| Stage | Rust track | Knowledge-graph track | rgctl you'll understand after |
|---|---|---|---|
| **0. Orient** | — | — | What the graph contains; how to query it |
| **1. Structure** | `rust/01-ownership-borrowing.md` | `knowledge-graphs/01-graphs-as-data-models.md` | `Symbol` / `Relation`, why nodes are `Uuid`s |
| **2. Types** | `rust/02-enums-match-result.md` | `knowledge-graphs/02-typed-edges-and-schema.md` | `NodeType`, `EdgeType`, why no string edges |
| **3. Traversal** | `rust/03-traits-generics-cow.md` | `knowledge-graphs/03-reachability-and-scc.md` | `blast-radius`, `callers`, SCC precomputation |
| **4. Flow** | `rust/04-iterators-closures-errors.md` | `knowledge-graphs/05-from-source-code-to-graph.md` | `discover`: tree-sitter → symbols → edges |
| **5. Scale** | `rust/05-concurrency-rayon-tokio.md` | `knowledge-graphs/04-scale-csr-and-mmap.md` | Parallel ingest, `graph.snapshot.bin`, CSR |
| **6. Depth** | `rust/06-perf-and-zero-copy.md` | `knowledge-graphs/06-cpg-dataflow.md` | `--with-cfg`, `slice`, `cpg flows` |

Then `rgctl/01-mental-model.md` … `rgctl/04-where-to-contribute.md` consolidate the rgctl side, and
`exercises/mini-graph/` is the capstone: reimplement rgctl's blast radius yourself and diff your
answer against rgctl's.

## Directory map

```
learning/
├── README.md                  ← you are here
├── rust/                      ← Rust, taught against rgctl code (6 stages)
├── knowledge-graphs/          ← KG theory, taught against rgctl's design (6 stages)
├── rgctl/                     ← the system: crate map, pipeline traces, reading order (4 docs)
├── exercises/
│   ├── README.md              ← drill index, how to run things, rules
│   ├── rust-drills/           ← std-only Rust crate: 58 tests, 44 todo!()s you fill in
│   ├── mini-graph/            ← capstone: your own graph over rgctl's live JSON
│   ├── SOLUTIONS.md           ← verified answers, for after you've tried
│   └── verify_solutions.py    ← proves the answers pass the tests
├── check_citations.py         ← proves every `file:line` cited here is real
└── fixtures/
    ├── ecommerce-java/        ← a 66-file Java repo, already indexed (safe to trash)
    ├── expected/              ← real rgctl JSON output saved as ground truth
    ├── logs/                  ← raw stdout/stderr from those runs
    └── REPORT.md              ← what each fixture proves, and the surprises found
```

Two self-checks you can run at any time:

```bash
cd learning && python3 check_citations.py            # every citation, 0 problems
cd learning && python3 exercises/verify_solutions.py # 58 tests pass with reference solutions
```

Both are part of how this course was built: the citation checker caught drifted line numbers, and the
solution verifier caught two wrong assertions in my own tests. Running them is a good habit to steal.

## Ground rules

1. **Nothing here is committed to either checkout.** `learning/` lives at the workspace root, outside
   both `rgctl/` and `rgctl-plan/` git repos. Experiment freely; `rm -rf` is always safe.
2. **Never edit `../rgctl/` while learning.** You may read all of it. Your drills live in
   `learning/exercises/`. Keep the real tree clean so `git status` in `rgctl/` stays honest.
3. **Run the CLI before believing the docs.** Every rgctl claim in this course is checkable:
   `rgctl -f json ...` prints real JSON. If a doc and the CLI disagree, the CLI is right — and that's
   a good thing to write down.
4. **Read rgctl by query, not by file.** 93 crates is unreadable linearly. Pick a question
   ("who calls `clearCart`?"), then follow the code that answers it. `rgctl/03-trace-query.md` shows
   how.
5. **Don't outsource comprehension to the agent.** You can and should ask me to explain a line, review
   your code, or quiz you. But the whole point is that *you* can read `blast_radius_scc.rs` unaided
   by stage 6.

## Prerequisites (already satisfied on this machine)

- `rustc`/`cargo` 1.99 ✅
- `rgctl` v0.4.27 on `PATH` ✅ (also a debug build in `../rgctl/target/`)
- A 66-file Java fixture copied to `fixtures/ecommerce-java/` ✅ (its `.rgctl/` index is gitignored —
  on a fresh clone run `cd fixtures/ecommerce-java && rgctl discover .` once; expect 1520 nodes)

### Installing from scratch

The drills need only Rust; the capstone and every "run this for real" exercise also need `rgctl`.

```bash
# 1. Rust (any recent stable; building rgctl needs 1.85+)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh && source "$HOME/.cargo/env"

# 2. rgctl, to ${RGCTL_INSTALL_DIR:-$HOME/.local/bin}
curl -fsSL https://rgctl.io/install.sh | sh

# 3. verify
rustc --version && rgctl --version
```

Then build the fixture's index once (it is derived, so it is gitignored):

```bash
cd fixtures/ecommerce-java && rgctl discover . && rgctl -f json status
# → 1520 nodes / 3942 edges under rgctl v0.4.27
```

`../README.md` has the full version of this: alternatives (prebuilt archives, building from source,
`--no-default-features`), PATH setup, and why snapshot counts shift slightly between rgctl releases.

First command — this is the whole system in one line:

```bash
cd learning/fixtures/ecommerce-java && rgctl discover . && rgctl -f json status
```

You are looking at the output of: parse 66 Java files with tree-sitter → emit typed symbols and
relations → resolve endpoints → build a graph → write a memory-mapped snapshot to `.rgctl/`. By stage
6 you'll know every arrow in that sentence.
