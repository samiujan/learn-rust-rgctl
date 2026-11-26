# Stage 4 (Rust) — Iterators, closures, and error plumbing

> **Prereq:** stages 1–3. **Drills:** `s04`
> **Contrast language:** Python generators / Java streams — but with no iterator invalidation and no
> boxing unless you ask for it

## The one idea

Rust iterators are **lazy, zero-cost, and a trait**. `iter().filter().map().sum()` compiles to the same
machine code as a hand-written loop, because each combinator is a generic adapter struct the optimizer
inlines. Unlike Python generators there's no per-item interpreter overhead; unlike Java streams there's
no boxing and no hidden parallelization.

And closures are how behaviour is passed around without a class. Their signature is spelled with traits:

| Trait | Can be called | Meaning |
|---|---|---|
| `Fn` | many times | borrows captured state |
| `FnMut` | many times | mutably borrows captured state |
| `FnOnce` | once | consumes captured state (moved out) |

## Where rgctl shows this

### 1. A callback that gets called from many threads

`crates/rgctl-pipeline/src/stream.rs:59`:

```rust
on_file_done: impl Fn() + Send + Sync + 'static,
```

Four annotations, four distinct guarantees — this one line is the densest Rust lesson in the repo:

- `impl Fn()` — "any callable taking no args" — accept a closure or a fn item, no boxing needed.
- `Send` — the closure can be **moved** to another thread.
- `Sync` — the closure can be **shared** (`&closure`) across threads.
- `'static` — it owns everything it captures; no borrowed locals can leak into the thread.

The pipeline spawns a thread at `stream.rs:64` and hands this closure into it. Without `'static`, the
compiler would have to assume the closure might reference a local from `start_parallel_extraction` that
dies when that function returns — a use-after-free. `'static` is the cost of escaping the stack.

This is the answer to "why do Rust thread APIs demand `Send + 'static`": because the OS thread can
outlive the caller.

### 2. `move` closures and ownership transfer into a thread

Same function:

```rust
let (tx, rx) = bounded(capacity);
std::thread::spawn(move || {          // `move` takes ownership of tx, extractor, files, ...
    with_pool(thread_count, || {
        files.par_iter().for_each(|path| {
            ...
            let _ = tx.send(Ok(extraction));
```

`move` is essential: without it the closure would *borrow* `tx`, the sender would drop when the function
returned, and the channel would close immediately. `move` makes the thread own both ends' lifetime.

Note `let _ = tx.send(...)` — sending on a closed channel is an error (the consumer went away), and here
it's deliberately ignored because there's nothing useful to do: the work is already done. Contrast with
`unwrap()`, which would panic the worker for a non-problem.

### 3. Fallible extraction as a *value*, sent down a channel

`stream.rs:62` — the channel's item type:

```rust
Receiver<std::result::Result<FileExtraction, ExtractionFailure>>
```

Failures travel alongside successes as plain data, not as exceptions or a side channel. That's what makes
`rgctl discover` able to index 72k files where 40 are unparseable: it reports them
(`StreamStats.extraction_failures: Vec<ExtractionFailure>`, line 38) and continues. Design lesson: **a
bulk pipeline must model partial failure in its item type**, or one bad file aborts the repo.

### 4. The two-branch match that avoids a nested pyramid

`stream.rs:73-99` nests two `match`es (read, then parse) but stays readable because each arm is
short and does exactly one thing. Notice there is **no `?`** — `?` would need a compatible return type, and
this closure returns `()`. When you can't use `?`, the explicit `match` arms *are* the error handling, and
the compiler still forces you to handle both sides.

### 5. Generic parallel map — the shape of the whole ingest

`crates/rgctl-pipeline/src/parallel.rs:114`:

```rust
pub fn par_map<T, R, F>(thread_count: Option<usize>, items: &[T], f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync + Send,
{
    with_pool(thread_count, || items.par_iter().map(f).collect())
}
```

Read the bounds as a sentence: *items must be shareable across threads (`T: Sync`); results must be
transportable between them (`R: Send`); the function must be callable from several threads at once
(`Fn + Sync + Send`)*. If you can parse that sentence, you can write any Rayon code in the repo.

`par_iter()` is the sequential `iter()` with the trait swapped — the closure body is identical. This is
why the parallel-ingest rule in `AGENTS.md` is enforceable: serial and parallel versions differ by one
method name.

## `Iterator` chains you'll actually write

```rust
// Count nodes by type — the drill you'll do
let mut counts: HashMap<&str, usize> = HashMap::new();
for n in &nodes { *counts.entry(n.node_type.as_str()).or_insert(0) += 1; }

// Same thing, iterator style
let counts: HashMap<&str, usize> =
    nodes.iter().fold(HashMap::new(), |mut acc, n| {
        *acc.entry(n.node_type.as_str()).or_insert(0) += 1;
        acc
    });
```

Prefer the loop when it mutates an accumulator; prefer the chain when it transforms. rgctl does both, and
so should you — `.iter().map().collect()` is not more "Rust" than a `for` loop.

## Drills

`exercises/rust-drills/src/s04_iterators.rs` (`cargo test s04`):

1. `drill_4_1_count_edges_by_type` — given `&[(u8, u64)]` edges, return counts per edge type with
   `fold` (no `for` loop). Then rewrite it as a `for` loop and compare readability.
2. `map_seq` — write `par_map`'s *sequential* twin, then say which two bounds you must add to make
   it `par_iter()`.
3. `drill_4_3_collect_partial` + `drill_4_4_for_each` — model partial failure and a `Send + Sync`
   callback, the two shapes `stream.rs` is built from.

## Checkpoint

1. Explain each of `impl Fn() + Send + Sync + 'static` to someone who knows Java. What happens if you
   drop `'static` — does it compile, and if not, why is that *good*?
2. Why does the channel carry `Result<FileExtraction, ExtractionFailure>` instead of panicking on a bad
   file? Check the real `discover` output on the fixture: were there failures? (`.rgctl/` state or
   `rgctl -f json status`; the answer for `ecommerce-java` is in `../fixtures/REPORT.md`.)
3. `par_map` requires `T: Sync`. Would `T: Send` be enough? Construct the counterexample.

**Next:** `05-concurrency-rayon-tokio.md` — the two runtimes in one binary, and why that's correct.
