//! Stage 3 — traits, generics, `Cow`.
//!
//! Read `rust/03-traits-generics-cow.md` first.
//! Real anchors: `rgctl/crates/rgctl-graph/src/schema.rs:150` (`impl PartialEq<str> for SharedStr`),
//! `:162` (`pub fn arc_str(value: impl AsRef<str>)`), `rgctl-plugin-api/src/lib.rs:180`
//! (`language: Option<Cow<'static, str>>`).

use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::Hash;

/// A tiny stand-in for rgctl's `SharedStr` (which is `Arc<str>`, `schema.rs:57`).
/// Here we keep it owned `String` — the drill is about the *impls*, not the sharing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InternedStr(pub String);

impl InternedStr {
    pub fn new(s: impl AsRef<str>) -> Self {
        Self(s.as_ref().to_string())
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Drill 3.1 — implement `AsRef<str>` so `InternedStr` can be passed anywhere a `&str` is accepted.
impl AsRef<str> for InternedStr {
    fn as_ref(&self) -> &str {
        todo!("return &self.0")
    }
}

/// Drill 3.2 — implement `PartialEq<str>` so `interned == "literal"` compiles with no allocation.
///
/// This is the pattern at `schema.rs:150`. Note the parameter type: `&str`, not `&Self`.
impl PartialEq<str> for InternedStr {
    fn eq(&self, other: &str) -> bool {
        todo!("compare self.as_str() with other")
    }
}

/// Drill 3.3 — a generic function over any hashable, comparable item type.
///
/// Bounds will be forced on you by the compiler: you need `Eq` (to compare) and `Hash` (to use as a
/// `HashMap` key), and you need `Clone` if you store keys. This is the same reasoning as
/// `par_map`'s `T: Sync, R: Send, F: Fn(&T) -> R + Sync + Send` (`parallel.rs:115`).
pub fn count_by<T>(items: &[T]) -> HashMap<T, usize>
where
    T: Eq + Hash + Clone,
{
    todo!("fold over items, incrementing a HashMap entry")
}

/// Drill 3.4 — the `Cow` decision.
///
/// Return a `Cow<'static, str>` that is **borrowed** for the three languages rgctl knows statically
/// ("rust", "java", "python") and **owned** for anything else (because it must be computed).
///
/// Why `'static`? Because the borrowed literal outlives every caller. Why `Cow`? Because at ~1M
/// symbols, one `String` per symbol is 1M allocations for a handful of distinct values.
pub fn language_ident(name: &str) -> Cow<'static, str> {
    todo!("match on the lowercase-ish input: Borrowed for the three known ones, Owned(otherwise)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s03_1_as_ref() {
        let s = InternedStr::new("clearCart");
        fn takes_str(x: &str) -> usize {
            x.len()
        }
        assert_eq!(takes_str(s.as_ref()), 9);
        // And via a generic `impl AsRef<str>` parameter, like rgctl's `arc_str`:
        fn takes_asref(x: impl AsRef<str>) -> String {
            x.as_ref().to_string()
        }
        assert_eq!(takes_asref(&s), "clearCart");
    }

    #[test]
    fn s03_2_partial_eq_str() {
        let s = InternedStr::new("CartService");
        assert!(s == *"CartService"); // `s == *"..."` uses PartialEq<str>
        assert!(s != *"ClearCart");
        assert_eq!(s, InternedStr::new("CartService"));
    }

    #[test]
    fn s03_3_count_by() {
        let edges = [0u8, 0, 1, 2, 2, 2];
        let counts = count_by(&edges);
        assert_eq!(counts[&0], 2);
        assert_eq!(counts[&1], 1);
        assert_eq!(counts[&2], 3);
        assert_eq!(counts.len(), 3);

        let kinds = ["calls", "uses", "calls"];
        assert_eq!(count_by(&kinds)[&"calls"], 2);
    }

    #[test]
    fn s03_4_language_ident() {
        assert!(matches!(language_ident("rust"), Cow::Borrowed("rust")));
        assert!(matches!(language_ident("java"), Cow::Borrowed("java")));
        assert!(matches!(language_ident("python"), Cow::Borrowed("python")));
        assert!(matches!(language_ident("cobol"), Cow::Owned(_)));
        assert_eq!(language_ident("cobol"), "cobol");
    }
}
