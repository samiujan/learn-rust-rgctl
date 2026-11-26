//! KG stage 2 — schema: typed edges, stable codes, unknown-tolerant decoding.
//!
//! Read `knowledge-graphs/02-typed-edges-and-schema.md` first.
//! Real anchor: `rgctl/crates/rgctl-graph/src/csr.rs:14-101` — explicit codes, retired slots,
//! and a decode that never panics on a value it doesn't know.

use std::collections::HashMap;

/// A dependency kind with **explicit** codes. Note `Implements = 3` and `Contains = 4`:
/// slot 2 is deliberately unused, forever.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DepKind {
    Calls = 0,
    Extends = 1,
    // 2 was `Violates`; retired, reserved forever.
    Implements = 3,
    Contains = 4,
}

/// One stored edge, as it might come off disk: the code may be unknown to this build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub from: u32,
    pub to: u32,
    /// Raw code from the snapshot — do **not** assume it maps to a known `DepKind`.
    pub kind_code: u8,
    /// How many times this edge was observed (rgctl aggregates duplicates —
    /// `structured_query.rs:1033-1070`).
    pub occurrences: u32,
}

/// Decode a single code, `None` for unknown/retired.
pub fn dep_kind(code: u8) -> Option<DepKind> {
    todo!("match 0/1/3/4 → Some, everything else → None (no panic)")
}

/// Drill KG-2.1 — count known kinds while *reporting* unknown ones instead of dropping them silently.
///
/// Return `(counts, unknown_codes_sorted_deduped)`. This is the "degrade, don't fail" behaviour:
/// a newer snapshot with new edge types must still be queryable, but the caller is told what it
/// couldn't interpret.
pub fn drill_kg_2_1_count_kinds(links: &[Link]) -> (HashMap<DepKind, usize>, Vec<u8>) {
    todo!("fold links; unknown codes go to a BTreeSet/Vec that you sort + dedup")
}

/// Drill KG-2.2 — typed traversal that respects the *aggregated* weight.
///
/// Return, for `from`, the targets whose kind is allowed, each paired with summed `occurrences`,
/// sorted by target index. Duplicated links must be merged, not double-counted as lattice entries.
pub fn drill_kg_2_2_weighted_neighbors(
    links: &[Link],
    from: u32,
    allowed: &[DepKind],
) -> Vec<(u32, u32)> {
    todo!("filter from/kind, then merge occurrences per target, then sort by target")
}

/// Drill KG-2.3 — the schema question that keeps graphs honest.
///
/// `Calls`/`Extends`/`Implements` are **behavioural**: a change to the target can change behaviour.
/// `Contains` is **structural**: a class "contains" its own methods purely for navigation.
///
/// Return `true` only for behavioural kinds. Then write a comment answering: if `Contains` were
/// traversed, what would `blast-radius` report for a method whose class also contains it?
/// (Every sibling method, and the class itself — the impact zone explodes and the number becomes
/// meaningless. That is why `BlastRadiusEngine` restricts to `EdgeType::Calls`,
/// `blast_radius_scc.rs:107`.)
pub fn drill_kg_2_3_is_impact_edge(kind: DepKind) -> bool {
    todo!("Contains → false, everything else → true")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn links() -> Vec<Link> {
        vec![
            Link { from: 0, to: 1, kind_code: 0, occurrences: 1 }, // calls
            Link { from: 0, to: 1, kind_code: 0, occurrences: 2 }, // calls, aggregated
            Link { from: 0, to: 2, kind_code: 1, occurrences: 1 }, // extends
            Link { from: 0, to: 3, kind_code: 9, occurrences: 1 }, // unknown to this build
            Link { from: 1, to: 2, kind_code: 0, occurrences: 1 },
        ]
    }

    #[test]
    fn kg2_dep_kind_decode() {
        assert_eq!(dep_kind(0), Some(DepKind::Calls));
        assert_eq!(dep_kind(3), Some(DepKind::Implements));
        assert_eq!(dep_kind(4), Some(DepKind::Contains));
        assert_eq!(dep_kind(2), None, "retired slot must not decode");
        assert_eq!(dep_kind(255), None);
    }

    #[test]
    fn kg2_1_count_kinds() {
        let (counts, unknown) = drill_kg_2_1_count_kinds(&links());
        assert_eq!(counts[&DepKind::Calls], 3);
        assert_eq!(counts[&DepKind::Extends], 1);
        assert_eq!(counts.get(&DepKind::Implements), None);
        assert_eq!(unknown, vec![9u8], "unknown codes are reported, not swallowed");
    }

    #[test]
    fn kg2_2_weighted_neighbors() {
        let got = drill_kg_2_2_weighted_neighbors(&links(), 0, &[DepKind::Calls, DepKind::Extends]);
        assert_eq!(got, vec![(1, 3), (2, 1)]);
        let only_calls = drill_kg_2_2_weighted_neighbors(&links(), 0, &[DepKind::Calls]);
        assert_eq!(only_calls, vec![(1, 3)]);
        assert_eq!(
            drill_kg_2_2_weighted_neighbors(&links(), 7, &[DepKind::Calls]),
            Vec::<(u32, u32)>::new()
        );
    }

    #[test]
    fn kg2_3_impact_edges() {
        assert!(drill_kg_2_3_is_impact_edge(DepKind::Calls));
        assert!(drill_kg_2_3_is_impact_edge(DepKind::Extends));
        assert!(drill_kg_2_3_is_impact_edge(DepKind::Implements));
        assert!(
            !drill_kg_2_3_is_impact_edge(DepKind::Contains),
            "structural containment is not an impact edge"
        );
    }
}
