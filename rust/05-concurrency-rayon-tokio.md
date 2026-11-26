# Stage 5 (Rust) — Two runtimes in one binary: Rayon and Tokio

> **Prereq:** stages 1–4. **Drills:** `s05`
> **Contrast language:** Go's `go` keyword + goroutines (one model for everything)

## The one idea

Rust has no built-in concurrency runtime. You choose libraries, and rgctl deliberately uses **two**:

| | Rayon | Tokio |
|---|---|---|
| Model | data parallelism: `par_iter` over a collection | async tasks on an event loop |
| Best for | CPU-bound work (parsing, graph analytics) | I/O-bound work (HTTP server, file watching) |
| Threads | fixed pool, one task per worker | few threads, many interleaved tasks |
| Blocking allowed? | yes — that *is* the point | **no** — blocks the whole loop |

The rule from `rgctl/AGENTS.md` that you'll see violated in a hundred beginner Rust projects:

> Do **not** run heavy CPU (parse, graph analytics, CFG) on the async executor — use `spawn_blocking` /
> Rayon where the pipeline already does.

In Go you'd just `go parseFile()` and let the scheduler sort it out. In Rust, if you put a 200 ms parse
inside a Tokio task, you stall every other task on that worker thread.

### Correction worth knowing (a real lesson)

`AGENTS.md` writes that rule as "Discover/serve use `tokio`." Reading the code for this course found
otherwise: **`rgctl discover` is entirely synchronous.** There is no `tokio` reference anywhere in
`src/cli/discover.rs`, `src/cli/discover_impl.rs`, `src/cli/pipeline_session.rs`,
`crates/rgctl-pipeline/src/*`, or `crates/rgctl-extraction/src/extractor.rs`. Tokio appears only in the
server paths — `src/cli/http_serve.rs:226` (runtime build), `:338`, `:668`, `:789`
(`spawn_blocking`), and `src/cli/file_watch.rs:48`.

So the two runtimes are divided by *subcommand*, not interleaved inside one pipeline:

| Subcommand | Runtime |
|---|---|
| `discover`, `update`, queries | plain sync + Rayon |
| `serve` (HTTP API) | Tokio, delegating CPU work via `spawn_blocking` + Rayon |
| `watch` | Tokio (for fs events `block_on`) + Rayon for re-index |

This is the single most valuable meta-lesson in the course: **the prose and the code disagree, and the
code wins.** Not because the doc is bad — it documents the *invariant to preserve* ("don't block the
async executor") rather than a perfect description of today's call graph. Whenever a doc in this course
states a mechanism, verify it with `rg` before you rely on it. That habit is worth more than any single
fact in stage 5.

## Where rgctl shows this

### 1. A process-wide, keyed Rayon pool

`crates/rgctl-pipeline/src/parallel.rs:30-59` — `get_pool`:

```rust
fn registry() -> &'static Mutex<HashMap<PoolKey, Arc<ThreadPool>>> {
    POOL_REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

fn get_pool(key: PoolKey) -> Arc<ThreadPool> {
    let mut lock = registry().lock().expect("rayon pool registry lock poisoned");
    if let Some(pool) = lock.get(&key) {
        return Arc::clone(pool);       // already built → hand out a cheap refcount clone
    }
    let mut builder =
        rayon::ThreadPoolBuilder::new().thread_name(|idx| format!("rgctl-worker-{idx}"));
    match key.stack {
        PoolStack::Default => {}                                  // rayon default stack
        PoolStack::Large => { builder = builder.stack_size(LARGE_WORKER_STACK_SIZE); }
    }
    if let Some(n) = key.threads { builder = builder.num_threads(n); }
    let pool = Arc::new(builder.build().expect("failed to build rayon thread pool"));
    lock.insert(key, Arc::clone(&pool));
    pool
}
```

Five Rust patterns in one function:

1. **`OnceLock`-style global** (`POOL_REGISTRY.get_or_init`) — the safe replacement for a lazy singleton.
2. **`Mutex<HashMap<...>>` + `Arc::clone`** — lock only for the map; hand out the `Arc` and release. The
   classic "don't hold the lock while working" shape.
3. **`Arc::clone(&pool)` not `pool.clone()`** — same thing, but the explicit form documents that you are
   bumping a refcount, not deep-copying a thread pool.
4. **A keyed cache** — pools are per-configuration (`PoolKey { threads, stack }`), so a
   `--with-limits threads=1` run doesn't poison the default pool.
5. **`stack_size`** — why? Because deep recursion overflowed worker stacks on pathological input. This is
   real engineering: `AGENTS.md` caps AST walks at `MAX_AST_WALK_DEPTH = 2048` *and* offers a large-stack
   pool as belt and braces.

Note `expect(...)` here rather than `unwrap()`: `expect` forces you to state the invariant that makes
failure impossible, and a poisoned lock is a genuine programming error. In a *library* path, `AGENTS.md`
says no `unwrap()` at all — here it's pool setup at process start, so a panic is the honest response.

### 2. The bounded channel is the memory ceiling

`stream.rs:16`:

```rust
/// Default in-flight extraction cap (~1024 file buffers max between extract and merge).
pub const DEFAULT_STREAM_CHANNEL_CAPACITY: usize = 1024;
```

`bounded(capacity)` (crossbeam) means producers **block** when 1024 extractions are queued. That single
constant is the difference between "index the Linux kernel in 7.4 GB" and OOM. Unbounded channels are
the most common way a Rust pipeline dies at scale: fast parsers outrun a slow merge and the queue becomes
a heap leak.

**Design lesson for knowledge graphs:** extraction is embarrassingly parallel, but *graph commit* is
inherently sequential (deterministic edge order). So you get a producer/consumer with a bounded buffer,
and the buffer size is a memory decision, not a performance one.

### 3. Async at the edge, blocking in the core

`src/cli/http_serve.rs:226` builds a runtime and blocks; `:338`, `:668`, `:789` call
`tokio::task::spawn_blocking(...)` to run graph queries without stalling the event loop:

```rust
let loaded = tokio::task::spawn_blocking(move || { /* mmap + query: CPU + page faults */ });
```

`spawn_blocking` moves the closure onto a dedicated blocking-thread pool. It's the explicit admission
"this is not async work; don't pretend." Notice the `move` again: the data must be owned by the task.

`src/cli/file_watch.rs:48` has `rt.block_on(async { ... })` — the inverse: a synchronous CLI command
that temporarily needs an async API for `rgctl watch`. Both directions appear because a single binary
serves both modes.

## Atomics — the lock-free counters

`stream.rs:60-61` passes `Arc<AtomicU64>` for `read_ns` / `parse_ns`, incremented at `:69` and `:77`:

```rust
read_ns.fetch_add(duration_as_nanos_u64(read_start.elapsed()), Ordering::Relaxed);
```

`Relaxed` is correct because these counters only need to be *eventually roughly right* for a timing
report — no other memory depends on their ordering. Choosing the weakest sufficient `Ordering` is the
whole skill of atomics; `SeqCst` everywhere is a performance tax paid for nothing.

This is how `ExtractPhaseTimings` (`stream.rs:26`) can report "CPU sum can exceed wall time" — it sums
per-thread work rather than measuring the slower of the two.

## Drills

`exercises/rust-drills/src/s05_concurrency.rs` (`cargo test s05`) — std-only, no `rayon` dependency,
so it compiles offline:

1. `BoundedQueue` — implement a bounded queue with `Mutex<VecDeque>` + `Condvar`, capacity 3,
   and a test proving a producer blocks when full. This is `bounded()` from first principles.
2. `drill_5_2_parallel_sum` — sum work across 4 threads with `Arc<AtomicU64>`; verify the total.

## Checkpoint

1. Why a *bounded* channel in `start_parallel_extraction`? What would change in memory behaviour with
   `unbounded()`?
2. `get_pool` uses `Arc<ThreadPool>` and returns a clone. Why not return `&'static ThreadPool`?
3. Where would you reach for `spawn_blocking` in a web handler, and what's the symptom if you forget?

<details><summary>Answer sketch for 2</summary>

A `&'static` would require the registry to never drop its pool and to leak the `Mutex` lock guard or
hand out references from behind a lock — not expressible safely. `Arc` gives shared ownership with a
cheap clone, so the caller holds a valid pool regardless of what the registry does later.
</details>

**Next:** `06-perf-and-zero-copy.md` — where the last 10× lives, and how to measure it honestly.
