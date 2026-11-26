//! Stage 1 — ownership and borrowing.
//!
//! Read `rust/01-ownership-borrowing.md` first.
//! Real anchors: `rgctl/crates/rgctl-pipeline/src/stream.rs:68` (a `Vec<u8>` moved, not copied),
//! `rgctl/crates/rgctl-pipeline/src/stream.rs:56` (`Arc` for shared immutability).

/// Drill 1.1 — borrow, don't clone.
///
/// Return the number of bytes in `s` **without taking ownership**. The signature is given: `&str`.
///
/// The lesson is the signature, not the body: taking `String` here would force every caller to either
/// clone or give up ownership. rgctl's `arc_str(value: impl AsRef<str>)` exists for the same reason.
pub fn drill_1_1_len_by_ref(s: &str) -> usize {
    todo!("return s.len()")
}

/// Drill 1.2 — count occurrences of `needle` in `haystack`, allowing overlap is NOT required.
///
/// Both are `&[u8]`: borrowed views into a buffer someone else owns. The buffer in rgctl's case is the
/// file contents read at `stream.rs:68`, moved into the extractor and never copied again.
///
/// Empty needle → return 0 (rather than infinite/panicking).
///
/// Careful: `haystack.windows(n)` yields **overlapping** windows, so `"aaaa"` would give 3 matches for
/// `"aa"` — the test wants 2 (non-overlapping, advance by `needle.len()` on a hit). A plain `while`
/// loop with a manual index is the clearest way to express that.
pub fn drill_1_2_count_needle(haystack: &[u8], needle: &[u8]) -> usize {
    todo!("advance by needle.len() on a hit, by 1 otherwise")
}

/// Drill 1.3 — the ownership decision.
///
/// Given `"CartService::clearCart"`, return the *class part* as a **borrow** plus its length.
/// The returned `&str` points into the caller's buffer — nothing is allocated, nothing is copied.
///
/// Then answer (in a comment above your implementation): why does rgctl's `Relation.to` use `String`
/// (`rgctl-plugin-api/src/lib.rs:507`) while its CSR uses `u32` (`csr.rs:109`)?
///
/// Hint: `raw.split_once("::")` returns `Option<(&str, &str)>`.
pub fn drill_1_3_borrow_name(raw: &str) -> (&str, usize) {
    todo!("split_once(\"::\") gives you the class part; return (class_slice, class_slice.len())")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s01_1_len_by_ref() {
        let owned = String::from("clearCart");
        assert_eq!(drill_1_1_len_by_ref(&owned), 9);
        // A `&str` literal works too — that's the point of taking a borrow.
        assert_eq!(drill_1_1_len_by_ref(""), 0);
        // The owner is still usable afterwards: no move happened.
        assert_eq!(owned.len(), 9);
    }

    #[test]
    fn s01_2_count_needle() {
        let src = b"a calls b; b calls c; c calls a";
        assert_eq!(drill_1_2_count_needle(src, b"calls"), 3);
        assert_eq!(drill_1_2_count_needle(src, b"a"), 5);
        assert_eq!(drill_1_2_count_needle(src, b""), 0);
        assert_eq!(drill_1_2_count_needle(b"", b"x"), 0);
        assert_eq!(drill_1_2_count_needle(b"aaaa", b"aa"), 2); // non-overlapping
    }

    #[test]
    fn s01_3_borrow_name() {
        let raw = "CartService::clearCart";
        let (name, len) = drill_1_3_borrow_name(raw);
        assert_eq!(name, "CartService");
        assert_eq!(len, "CartService".len());
        assert_eq!(raw.len(), 22); // "CartService" + "::" + "clearCart"; borrowed, not consumed
    }
}
