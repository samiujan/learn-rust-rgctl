# Stage 1 (Rust) — Ownership, borrowing, and why the graph holds `Uuid`s

> **Prereq:** none. **Drills:** `exercises/rust-drills/src/lib.rs` → `s01`
> **Contrast language:** Python/Java (GC) and Go (GC, but with value semantics)

## The one idea

Rust has no garbage collector. Instead, every value has exactly one **owner**, and when the owner goes
out of scope the value is freed deterministically. Everything else follows from that:

- You can *borrow* a value without owning it: `&T` (shared, read-only) or `&mut T` (exclusive, writable).
- At any moment you may have **either** many `&T` **or** one `&mut T`, never both.
- A borrow may not outlive the owner. The compiler proves this statically, so there is no runtime cost.

In Python you'd say "everything is a reference, and refcounting handles it." In Rust the *shape* of a
reference is visible in the type, and those two rules replace the GC.

### The mental model that makes it click

Think of ownership as **who is responsible for cleanup**, not "who can access it." When you pass a
`String` by value you are handing over the cleanup duty; when you pass `&String` you are lending it out
and the borrower must return it before you can destroy it.

## Where rgctl shows this

### 1. Borrowing beats copying on the hot path

`crates/rgctl-pipeline/src/stream.rs:68` reads a file, then hands a borrow to the extractor:

```rust
let read_result = std::fs::read(path);          // reads to a fresh Vec<u8> — this thread owns it
match read_result {
    Ok(source) => {
        let extracted = extractor.extract_file_with_source(path, source);  // moves `source`
```

`source` is a `Vec<u8>` (the file bytes). It is **moved** into `extract_file_with_source`, not copied.
In Python that call would pass a reference and the bytes would stay alive until the function returned.
Here the ownership transfer is the lifetime of the buffer, and the compiler guarantees nothing
dangles. For a 3 MB source file this is the difference between one allocation and two.

### 2. Shared immutability across threads = `Arc`

`stream.rs:56-57`:

```rust
extractor: Arc<Extractor>,
files: Arc<Vec<PathBuf>>,
```

`Arc<T>` is a reference-counted handle to an immutable value — the closest Rust has to a Python object
shared across threads. It appears because many Rayon workers need the *same* `Extractor` (parser
registry, config) at once. `Arc` gives you many `&T` (rule: many shared borrows allowed), which is
exactly the safe case. You cannot hand out `Arc<Vec<...>>` and mutate it — the compiler, and the API,
prevent it.

Compare with Go: Go would pass a `*Extractor` and rely on you not racing. Rust makes the safe thing the
only thing that compiles, which is why rgctl's parallel ingest is trustworthy at 72k files.

### 3. Why graph nodes are identified by `Uuid`, not by `&Symbol`

The single most important ownership decision in rgctl: **the graph does not store references into
extraction data.** After extraction, symbols are turned into edges between node IDs.

```rust
// crates/rgctl-graph/src/csr.rs:107-117
pub struct CodeGraphCsr {
    pub row_ptr: Vec<u32>,          // length N + 1
    pub targets: Vec<u32>,          // node INDICES, not pointers
    pub edge_types: Vec<u8>,
    pub in_row_ptr: Vec<u32>,
    pub in_targets: Vec<u32>,
    pub in_edge_types: Vec<u8>,
}
```

Why? Because a graph that held `&Symbol` references would be unbuildable — the symbols come from
per-file work that is streamed, spilled to disk, and dropped (`stream.rs:107` — "retain only relation
tails"). You cannot borrow data that no longer exists. So rgctl copies the *minimum* identifying
information (a dense index) and looks up the rest by index. This is the same reason databases use row
IDs rather than in-memory pointers.

Takeaway for your own design work: **ownership design decides your data model.** The moment you decide
extraction results are streamed and dropped, you have decided nodes are indexed, not referenced.

## The three errors you will hit, and what they mean

| Compiler says | Translation |
|---|---|
| `value borrowed here after move` | You handed ownership away, then tried to use it. Either borrow (`&x`), clone deliberately, or don't use it after. |
| `cannot borrow X as mutable more than once` | Two `&mut` at once. Restructure so the mutations are sequential, or split the struct. |
| `X does not live long enough` | A borrow outlived its owner. Usually: you tried to return a reference to a local. Return the owned value instead. |

None of these are "Rust being strict." Each one is a real bug in another language — a use-after-free,
a data race, or a dangling pointer. Rust just tells you at compile time.

## Drills

Open `exercises/rust-drills/src/s01_ownership.rs` and implement these (`cargo test s01`):

```bash
cd learning/exercises/rust-drills && cargo test drill_01
```

1. `drill_1_1_len_by_ref` — write a function that takes `&str` and returns the length. It must not
   take `String` — prove to yourself the signature is the API decision.
2. `drill_1_2_count_needle` — count occurrences of a needle in a `&[u8]` without allocating.

## Checkpoint — can you answer these?

1. Why does `files: Arc<Vec<PathBuf>>` need the `Arc` and the `Vec`, in that order of reasoning?
2. `extract_file_with_source(path, source)` takes `source` by value. Name one reason taking `&[u8]`
   instead would be worse here, and one reason it might be better.
3. rgctl stores `to: String` in `Relation` (`crates/rgctl-plugin-api/src/lib.rs:507`) but `u32` in CSR
   `targets`. Explain the journey between those two representations.

<details><summary>Answer sketch for 3</summary>

`Relation.to` is written by language plugins that only know a *name* ("clearCart"); the target node may
not exist yet. Later, resolution (pass 2) maps names → node IDs. By the time the graph is a CSR, all
names are resolved into dense `u32` indices, which is compact and cache-friendly — and the strings can
be freed.
</details>

**Next:** `02-enums-match-result.md` — how that name→node resolution is expressed *safely*.
