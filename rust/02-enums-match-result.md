# Stage 2 (Rust) — Enums, `match`, `Option`, `Result`

> **Prereq:** stage 1. **Drills:** `s02`
> **Contrast language:** Java/Go (no real sum types) and TypeScript (unions exist but are erased)

## The one idea

Rust enums are **sum types**: a value is exactly one variant, and each variant can carry its own data.
Combined with exhaustive `match`, this means the compiler proves you handled every case. This is the
single most useful feature in Rust for knowledge graphs, because "every case" is exactly what a schema
is.

| Concept | Rust | What you'd do instead in... |
|---|---|---|
| Sum type | `enum EdgeType { Calls, Contains, ... }` | Java: class hierarchy or `int` constants. Go: `iota` consts. TS: erased union. |
| Nullable | `Option<T>` | Java: `null`. Go: zero value. TS: `T \| undefined`. |
| Fallible | `Result<T, E>` | Java: exceptions. Go: `(T, error)`. |
| No match → compile error | exhaustive `match` | Java: default branch you forgot to add |

`Option<T>` and `Result<T, E>` are *not special language features* — they're just enums in the standard
library:

```rust
enum Option<T> { Some(T), None }
enum Result<T, E> { Ok(T), Err(E) }
```

That's the whole trick. Once you see them as enums, `?`, `if let`, and `.unwrap_or()` stop being magic.

## Where rgctl shows this

### 1. `EdgeType` — the schema is a type, not a string

`crates/rgctl-graph/src/schema.rs:252` defines 35 edge types. A function that takes `EdgeType` cannot
be passed a typo. Contrast with a string-based design where `"call"` vs `"calls"` silently loses edges.

### 2. The best teaching function in the repo

`crates/rgctl-graph/src/csr.rs:14` and `:56` are a matched pair — write-to-`u8` and read-from-`u8`:

```rust
pub fn edge_type_from_u8(v: u8) -> Result<EdgeType> {
    Ok(match v {
        0 => EdgeType::Calls,
        1 => EdgeType::Contains,
        // ... 31 arms ...
        30 => {
            return Err(Error::SerdeError(format!(
                "retired edge type code {v} (former Violates)"
            )));
        }
        47 => EdgeType::CoChangesWith,
        255 => EdgeType::Unknown,
        _ => return Err(Error::SerdeError(format!("unknown edge type code {v}"))),
    })
}
```

Read that slowly; it contains five lessons at once:

1. **`match` on integers still works**, and the final `_` arm is a catch-all. Without `_` the compiler
   would demand every one of the 256 `u8` values — which is why `_ =>` returning an error is the
   honest choice: unknown bytes mean a corrupt or newer file.
2. **A retired variant is an error, not a renumbering.** Slot 30 used to be `Violates`; deleting it and
   shifting the numbers would silently reinterpret every old snapshot. So it stays reserved and
   returns an error. This is schema versioning discipline, and it's why `EdgeType::Unknown => 255`
   exists as an explicit escape hatch.
3. **`Result` is in the signature**, so a caller cannot forget the decode can fail. `unwrap()` here
   would be a crash on a corrupt file — `AGENTS.md` bans `unwrap()` in library paths for exactly this.
4. **`?` and `return Err(...)` compose**: `Ok(match ...)` wraps the success path; the error arm escapes.
5. **The two functions must stay in sync** and nothing enforces that automatically — which is why a
   test exists. Note this as a real design tension, not a solved problem.

### 3. `Option` for "not known", deliberately

`crates/rgctl-plugin-api/src/lib.rs:130-148` — `start_byte`, `end_byte`, `name_rel_offset`:

```rust
/// Exact 0-indexed start byte of the symbol declaration (`None` = unknown).
#[serde(default, skip_serializing_if = "Option::is_none")]
pub start_byte: Option<u32>,
```

`Option` is not "nullable for convenience" here — it encodes a *three-state* semantic: known offset /
not recorded by this language plugin / not applicable. Using `0` as a sentinel would be indistinguishable
from "starts at byte 0", which is a real position. `skip_serializing_if` keeps that absent from JSON
rather than emitting `null`, because a missing key and an explicit `null` mean different things to
downstream consumers.

### 4. Errors are one enum with context

`crates/rgctl-error/src/lib.rs:35` uses `thiserror`:

```rust
#[derive(Error, Debug)]
pub enum Error {
    #[error("Parse error in {file}:{line}: {message}")]
    ParseError { file: PathBuf, line: usize, message: String },
    #[error("Graph error: {0}")]
    GraphError(String),
    // ...
}
```

Compare Java: one `IOException` with a message, caught and rethrown. Here the *variant* carries
structured fields (`file`, `line`) so a caller can match on `Error::ParseError { .. }` and recover
programmatically. And `#![warn(missing_docs)]`-style discipline means every variant is documented.

The `SymbolCandidate` struct at `rgctl-error/src/lib.rs:12` shows the payoff: rgctl's error envelope can
carry **`candidates`** — the ambiguous matches — so an agent can recover instead of retrying blindly.

## `?` in one paragraph

`?` on a `Result` means "if `Err`, return it from *this* function now; if `Ok`, unwrap the value and
continue." It only works when the function returns a compatible `Result` (or `Option`). It is Go's
`if err != nil { return err }` compressed to one character, without letting you forget it. It does not
hide errors — the return type still declares that failure is possible.

## Drills

`exercises/rust-drills/src/s02_enums.rs` (`cargo test s02`):

1. `drill_2_1_rel_code` + `drill_2_2_rel_from_code` — implement encode/decode for a miniature 4-variant
   enum, including the retired-slot-returns-Err rule and a `Display` impl. This is `csr.rs:14-101`, shrunk.
2. `drill_2_3_first_duplicate` — return `Option<&str>`; experience `?`-free but exhaustive matching.

## Checkpoint

1. Why does `edge_type_from_u8` return `Result` rather than `Option`? What information would `Option`
   lose?
2. `Symbol.start_byte: Option<u32>` — give a concrete case where `None` and `Some(0)` differ.
3. What breaks if you add `EdgeType::CallsAsync` to the enum: which function fails to compile, and is
   that a feature?

<details><summary>Answer sketch for 3</summary>

`edge_type_to_u8` fails to compile (non-exhaustive match) — that's the feature: the compiler forces you
to assign the new variant a stable numeric code. `edge_type_from_u8` does *not* fail, because its `_`
arm swallows it, so a roundtrip test is what catches the omission.
</details>

**Next:** `03-traits-generics-cow.md` — how `EdgeType` gets compared, serialized, and hashed without
rgctl writing that code by hand.
