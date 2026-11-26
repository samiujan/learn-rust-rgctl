# Stage 3 (Rust) — Traits, generics, and `Cow`

> **Prereq:** stages 1–2. **Drills:** `s03`
> **Contrast language:** Java interfaces (traits are similar but with key differences), Go interfaces
> (implicit, which is closer), TypeScript structural typing (closest of all)

## The one idea

A **trait** is a set of capabilities a type can promise. Two things distinguish Rust's version:

1. **Implementation is explicit** (`impl Display for Symbol`), not implicit duck typing.
2. **Traits can be implemented for types you don't own**, including `str`, `u8`, and other crates' types.
   This is how rgctl makes its types behave natively without wrapper classes.

Generics + traits = "static dispatch": `fn f<T: Display>(x: T)` is monomorphized, so calling it costs
the same as a hand-written version. `dyn Trait` gives you the Java-style vtable at runtime instead.

## Where rgctl shows this

### 1. Derives: the traits you get for free

`crates/rgctl-graph/src/schema.rs:172`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NodeType { Function, Class, Struct, /* ... 34 more ... */ }
```

Every one of those is a trait implementation that Rust wrote for you:

| Derive | Gives you | Why the graph needs it |
|---|---|---|
| `Debug` | `{:?}` printing | Any debugging / test failure message |
| `Clone` | `.clone()` | Graph snapshots are copied per query |
| `Copy` | implicit copy, no move | `NodeType` is a small fieldless enum — copying is free |
| `PartialEq`/`Eq` | `==` and total equality | `node.symbol_type == SymbolType::Function` |
| `Hash` | usable as a `HashMap` key | Counting nodes by type |
| `Serialize`/`Deserialize` | JSON/bincode round-trip | The whole `-f json` output and on-disk snapshot |

`Copy` is load-bearing: without it, `match symbol.symbol_type { ... }` would move the field out of a
borrowed struct — a classic beginner error (`cannot move out of borrowed content`). With `Copy` on a
fieldless enum there is nothing to move.

### 2. Implementing a std trait for your own type

`crates/rgctl-graph/src/schema.rs:151`:

```rust
impl PartialEq<str> for SharedStr {
    fn eq(&self, other: &str) -> bool {
        self.0.as_ref() == other
    }
}

impl PartialEq<String> for SharedStr { /* ... */ }
```

This is the "implement foreign-looking comparisons without copying" pattern. `SharedStr` is an interned
string handle (an `Arc<str>`-ish type). Implementing `PartialEq<str>` means you can write
`if node.qualified_name == "CartService::clearCart"` with **no allocation** — the comparison reads both
sides as `&str`.

In Java you'd write `equals(Object)` and accept an untyped parameter, then `instanceof`-check. Rust makes
the accepted type part of the trait instantiation, so `SharedStr == 42` is a compile error.

Also note `crates/rgctl-graph/src/schema.rs:164`:

```rust
pub fn arc_str(value: impl AsRef<str>) -> SharedStr { ... }
```

`impl AsRef<str>` in argument position is "accept anything string-like" — `&str`, `String`, `Box<str>`,
`Cow<str>`. This is how you avoid the beginner trap of taking `String` and forcing every caller to
allocate.

### 3. `Cow<'static, str>` — the field that avoids a string per symbol

`crates/rgctl-plugin-api/src/lib.rs:178-180`:

```rust
/// Source language identifier (borrowed `'static` in hot paths; avoids `metadata["language"]` `BTreeMap`).
#[serde(default, skip_serializing_if = "Option::is_none")]
pub language: Option<std::borrow::Cow<'static, str>>,
```

`Cow` = "Clone on Write". It is either a borrow (`&'static str`) or an owned `String`. For symbol #1
through #950,000 the language is the same `"java"` — a `&'static str` literal, zero allocation. Only if
a value is computed at runtime does it become owned.

Why this matters at rgctl's scale: the doc comment above it says the alternative was
`metadata["language"]` in a `BTreeMap`, which would allocate a map entry per symbol. With ~950k symbols
in the Linux kernel, that's ~950k allocations of pure overhead. `Cow` collapses it to one.

The lesson generalizes: **when 99% of values are borrowed constants, `Cow` is the right type**, and the
`'static` bound is what makes it free.

### 4. Traits as extension points: the plugin boundary

The architecture lynchpin is that each of ~80 languages is a *plugin* implementing a shared trait
(see `crates/rgctl-plugin-api`), registered in `languages.toml`. The core never knows Java from COBOL;
it knows "something that can extract symbols from a source file." That's why adding a language doesn't
touch the pipeline, and why rgctl supports 60+ languages with one ingest implementation.

**This is the design lesson of the stage:** a knowledge graph's real extensibility problem is
*extraction*, not storage. Traits solve it.

## `dyn` vs generic — how to choose

```rust
fn process<E: Extractor>(e: &E) { ... }        // generic: monomorphized, fastest, code bloat
fn process_dyn(e: &dyn Extractor) { ... }       // vtable: one copy, slight indirection
```

rgctl uses generics for the hot path (per-file parse, millions of calls) and `dyn`/`Arc<dyn>` where
plugins are stored heterogeneously. Rule of thumb: **generic in hot loops, `dyn` at the boundary**.

## Drills

`exercises/rust-drills/src/s03_traits.rs` (`cargo test s03`) — implement `AsRef<str>` and
`PartialEq<str>` for a tiny interned-string type, a generic `count_by<T: Eq + Hash>`, and a
`Cow<'static, str>` helper that only allocates for unknown languages.

## Checkpoint

1. `NodeType` derives `Copy`. What breaks at the `match` in `csr.rs:15` if you remove it?
2. Why is `impl AsRef<str>` better than `&str` for `arc_str`'s parameter? Which callers does it unblock?
3. `Cow<'static, str>` vs `Option<String>`: name the exact allocation you save per symbol, and the one
   case where `Cow` is *worse*.

<details><summary>Answer sketch for 3</summary>

Saves one `String` heap allocation (+ its free) per symbol for the ~99.9% of symbols sharing a language.
Worse when the value is always owned anyway: `Cow` adds a small discriminant tag, and if it's *always*
`Owned` you've gained nothing.
</details>

**Next:** `04-iterators-closures-errors.md` — how the pipeline is actually written.
