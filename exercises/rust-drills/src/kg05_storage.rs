//! KG stage 5 — storage: bidirectional CSR and fixed-width rows.
//!
//! Read `knowledge-graphs/04-scale-csr-and-mmap.md` first.
//! Real anchors: `rgctl/crates/rgctl-graph/src/csr.rs:105-117` (both directions),
//! `columnar_snapshot.rs:467` (`NodeRow`, 64 bytes, statically asserted), `:518` (`EdgeRow`, 40 bytes),
//! `:59` (`HEADER_SIZE` = 136).

use crate::s06_perf::{build_csr, Csr};

/// Forward + reverse adjacency. This is `CodeGraphCsr` in miniature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BiCsr {
    /// Outgoing edges: `fwd.neighbors(i)` = what i depends on.
    pub fwd: Csr,
    /// Incoming edges: `rev.neighbors(i)` = what depends on i.
    pub rev: Csr,
}

/// Drill KG-5.1 — build both directions.
///
/// Build `fwd` from `edges` as-is and `rev` from the **reversed** pairs, both with
/// `crate::s06_perf::build_csr`. Interval lookup on the reverse direction is what makes
/// `blast-radius` `O(degree)` instead of `O(E)` — rgctl pays double storage for exactly this
/// (`csr.rs:112-117`).
pub fn drill_kg_5_1_build_bidirectional(n: usize, edges: &[(u32, u32)]) -> BiCsr {
    todo!("build_csr(n, edges) and build_csr(n, reversed)")
}

/// Width of one fixed-width node row, in bytes.
///
/// rgctl's real `NodeRow` is 64 bytes — one cache line, with a `const` assertion that it stays that
/// size (`columnar_snapshot.rs:64`). Reading row `i` is `base + i * 64`: one multiply, no
/// deserialization. This 16-byte version keeps the same properties at a size you can eyeball.
pub const NODE_ROW_BYTES: usize = 16;

/// Drill KG-5.2 — encode a hot row.
///
/// Layout (little-endian):
/// * bytes 0..4   — `id: u32`
/// * byte 4       — `node_type: u8`
/// * bytes 5..9   — `file_id: u32`
/// * bytes 9..13  — `line: u32`
/// * bytes 13..16 — zero padding
///
/// Padding is not waste: it keeps the row at a round size so `i * 16` stays aligned and the
/// arithmetic is trivial. This is why real formats pad.
pub fn drill_kg_5_2_encode_node_row(id: u32, node_type: u8, file_id: u32, line: u32) -> [u8; NODE_ROW_BYTES] {
    todo!("u32::to_le_bytes / from_le_bytes into the documented offsets")
}

/// Drill KG-5.2b — decode a hot row. Must not allocate and must not panic on any input.
pub fn drill_kg_5_2_decode_node_row(row: &[u8; NODE_ROW_BYTES]) -> (u32, u8, u32, u32) {
    todo!("read the little-endian fields back out")
}

/// Drill KG-5.3 — `O(1)` random access into a fixed-width table.
///
/// Return row `idx`, or `None` if out of bounds. Then answer in a comment: what would this cost if
/// rows were variable-length JSON instead? (Answer: you'd have to scan, or maintain an offset table —
/// which is the same trick, discovered the hard way.)
pub fn drill_kg_5_3_row(table: &[[u8; NODE_ROW_BYTES]], idx: usize) -> Option<&[u8; NODE_ROW_BYTES]> {
    todo!("table.get(idx)")
}

#[cfg(test)]
mod tests {
    use super::*;

    // 0 → 1,2   1 → 2   2 → (none)   3 → 0   4 isolated
    fn edges() -> Vec<(u32, u32)> {
        vec![(0, 1), (0, 2), (1, 2), (3, 0)]
    }

    #[test]
    fn kg5_1_bidirectional() {
        let g = drill_kg_5_1_build_bidirectional(5, &edges());
        assert_eq!(g.fwd.neighbors(0), &[1, 2]);
        // reverse: who points at 2? nodes 0 and 1.
        assert_eq!(g.rev.neighbors(2), &[0, 1]);
        // reverse: who points at 0? node 3.
        assert_eq!(g.rev.neighbors(0), &[3]);
        // a sink in fwd is a source in rev
        assert_eq!(g.fwd.neighbors(2), &[]);
        assert_eq!(g.rev.neighbors(4), &[]);
        assert_eq!(g.fwd.edge_count(), g.rev.edge_count());
    }

    #[test]
    fn kg5_2_roundtrip() {
        let row = drill_kg_5_2_encode_node_row(0xDEAD_BEEF, 4, 1234, 5678);
        assert_eq!(row.len(), NODE_ROW_BYTES);
        assert_eq!(drill_kg_5_2_decode_node_row(&row), (0xDEAD_BEEF, 4, 1234, 5678));
        // documented padding
        assert_eq!(&row[13..16], &[0u8, 0u8, 0u8]);
    }

    #[test]
    fn kg5_2_extremes() {
        let row = drill_kg_5_2_encode_node_row(u32::MAX, u8::MAX, u32::MAX, u32::MAX);
        assert_eq!(drill_kg_5_2_decode_node_row(&row), (u32::MAX, u8::MAX, u32::MAX, u32::MAX));
        let zero = drill_kg_5_2_encode_node_row(0, 0, 0, 0);
        assert_eq!(drill_kg_5_2_decode_node_row(&zero), (0, 0, 0, 0));
    }

    #[test]
    fn kg5_3_row_addressing() {
        let mut table = vec![[0u8; NODE_ROW_BYTES]; 3];
        table[2] = drill_kg_5_2_encode_node_row(7, 1, 9, 11);
        let row = drill_kg_5_3_row(&table, 2).expect("row 2 exists");
        assert_eq!(drill_kg_5_2_decode_node_row(row), (7, 1, 9, 11));
        assert!(drill_kg_5_3_row(&table, 3).is_none());
        assert!(drill_kg_5_3_row(&[], 0).is_none());
    }
}
