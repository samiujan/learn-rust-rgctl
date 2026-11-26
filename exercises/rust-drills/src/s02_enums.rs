//! Stage 2 — enums, `match`, `Option`, `Result`.
//!
//! Read `rust/02-enums-match-result.md` first.
//! Real anchor: `rgctl/crates/rgctl-graph/src/csr.rs:14` (`edge_type_to_u8`) and `:56`
//! (`edge_type_from_u8`) — this drill is that pair, shrunk, including the retired-slot rule.

use std::fmt;

/// A miniature relation-type enum. Note the **explicit discriminants** — rgctl assigns edge codes
/// explicitly (`csr.rs:14-52`) so they can never be renumbered by accident.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelType {
    Calls = 0,
    Contains = 1,
    Extends = 2,
    // Slot 3 was `Violates`; retired. Never reuse it.
    CoChangesWith = 7,
}

/// Drill 2.1 — encode. The `match` must be exhaustive (no `_` arm) so adding a variant breaks the build.
pub fn rel_code(t: RelType) -> u8 {
    todo!("match every variant explicitly; do NOT use a `_` arm")
}

/// Drill 2.2 — decode, with a `Result` for every way it can fail.
///
/// * `0` → `Ok(Calls)`, `1` → `Ok(Contains)`, `2` → `Ok(Extends)`, `7` → `Ok(CoChangesWith)`
/// * `3` → `Err(DecodeError::Retired(3))` — the retired slot
/// * anything else → `Err(DecodeError::Unknown(code))`
pub fn rel_from_code(code: u8) -> Result<RelType, DecodeError> {
    todo!("Ok(match code {{ ... }}) with a retired arm and a catch-all arm")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    Retired(u8),
    Unknown(u8),
}

/// Implementing `Display` is how Rust makes an error printable without a base class or a formatter
/// framework. rgctl uses `thiserror` for this (`rgctl-error/src/lib.rs:35`), which writes this impl
/// for you — but you should be able to write it by hand once.
impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!("write: retired edge type code {{code}} (former Violates) / unknown edge type code {{code}}")
    }
}

/// Drill 2.3 — `Option` as "may not exist".
///
/// Return the first element that appears twice, as a borrow of the input.
/// rgctl's `find` returns `Option`-shaped results all over, and its error type carries `candidates`
/// (`rgctl-error/src/lib.rs:12`) rather than picking one arbitrarily.
pub fn drill_2_3_first_duplicate<'a>(names: &[&'a str]) -> Option<&'a str> {
    todo!("nested loop or a HashSet<&str>; return the first repeated element")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s02_1_rel_code() {
        assert_eq!(rel_code(RelType::Calls), 0);
        assert_eq!(rel_code(RelType::Contains), 1);
        assert_eq!(rel_code(RelType::Extends), 2);
        assert_eq!(rel_code(RelType::CoChangesWith), 7); // NOT 3 — the hole is permanent
    }

    #[test]
    fn s02_2_rel_from_code() {
        assert_eq!(rel_from_code(0), Ok(RelType::Calls));
        assert_eq!(rel_from_code(7), Ok(RelType::CoChangesWith));
        assert_eq!(rel_from_code(3), Err(DecodeError::Retired(3)));
        assert_eq!(rel_from_code(200), Err(DecodeError::Unknown(200)));
    }

    #[test]
    fn s02_2_roundtrip_all_variants() {
        for t in [
            RelType::Calls,
            RelType::Contains,
            RelType::Extends,
            RelType::CoChangesWith,
        ] {
            assert_eq!(rel_from_code(rel_code(t)), Ok(t));
        }
    }

    #[test]
    fn s02_2_error_messages() {
        assert_eq!(
            DecodeError::Retired(3).to_string(),
            "retired edge type code 3 (former Violates)"
        );
        assert_eq!(
            DecodeError::Unknown(200).to_string(),
            "unknown edge type code 200"
        );
    }

    #[test]
    fn s02_3_first_duplicate() {
        assert_eq!(drill_2_3_first_duplicate(&["a", "b", "c", "b"]), Some("b"));
        assert_eq!(drill_2_3_first_duplicate(&["a", "b"]), None);
        assert_eq!(drill_2_3_first_duplicate(&[]), None);
        assert_eq!(drill_2_3_first_duplicate(&["x", "x", "x"]), Some("x"));
    }
}
