//! Stage 6 — CSR, dense indices, zero allocation.
//!
//! Read `rust/06-perf-and-zero-copy.md` first.
//! Real anchor: `rgctl/crates/rgctl-graph/src/csr.rs:105` (`CodeGraphCsr`), `:106-107`
//! (`row_ptr` of length `N + 1`), `:132` (`out_neighbors` slicing).

/// Compressed sparse row adjacency. Two flat vectors, no per-edge allocation.
///
/// Invariants you must uphold (the tests check them):
/// * `row_ptr.len() == node_count + 1`
/// * `row_ptr[0] == 0`
/// * `row_ptr[node_count] == targets.len()`
/// * `row_ptr` is non-decreasing
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Csr {
    pub row_ptr: Vec<u32>,
    pub targets: Vec<u32>,
}

impl Csr {
    pub fn node_count(&self) -> usize {
        self.row_ptr.len().saturating_sub(1)
    }
    pub fn edge_count(&self) -> usize {
        self.targets.len()
    }

    /// Neighbours of `node`, as a borrowed slice. **No allocation, no bounds panic** for a valid node.
    pub fn neighbors(&self, node: u32) -> &[u32] {
        todo!("slice self.targets[row_ptr[node] .. row_ptr[node + 1]]")
    }

    /// Out-degree read straight off `row_ptr` — never touches `targets`.
    /// This is the "struct of arrays" payoff: cheap metadata stays cheap.
    pub fn out_degree(&self, node: u32) -> u32 {
        todo!("row_ptr[node+1] - row_ptr[node]")
    }
}

/// Drill 6.1 — build a CSR from an edge list, in `O(V + E)` with **counting sort**.
///
/// Do NOT sort `edges` with comparisons, and do NOT build `Vec<Vec<u32>>` and then flatten
/// (that is the allocation-per-node design CSR exists to avoid). The algorithm:
///
/// 1. count out-degree per source   → `counts: Vec<u32>` of len `n`
/// 2. prefix-sum counts             → `row_ptr` of len `n + 1`
/// 3. place each target at a cursor copied from `row_ptr`, incrementing as you go
///
/// Ignore edges whose endpoint is `>= n` (don't panic — the graph may be dirty).
pub fn build_csr(n: usize, edges: &[(u32, u32)]) -> Csr {
    todo!("counting sort: counts → prefix sum → place")
}

/// Drill 6.2 — sum the neighbours of `node` by iterating the borrowed slice.
///
/// Then answer in a comment: how many allocations does this function make, and what would the
/// equivalent Python (`sum(g[node])`) cost per call?
pub fn sum_neighbors(csr: &Csr, node: u32) -> u64 {
    todo!("csr.neighbors(node).iter().map(|&t| t as u64).sum()")
}

/// Drill 6.3 — reuse a buffer instead of allocating.
///
/// Fill `out` (which may already contain garbage) with the deduplicated neighbours of `node`,
/// **clearing but not reallocating** it. Return the count.
///
/// This is the `SegmentedSpill` pattern (`segmented_spill.rs`): clear and re-fill the same `Vec`
/// instead of creating a new one per file.
pub fn dedup_neighbors_into(csr: &Csr, node: u32, out: &mut Vec<u32>) -> usize {
    todo!("out.clear(); push neighbours; sort_unstable; dedup; return out.len()")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Csr {
        // 0 → 1,2  1 → 2  2 → (none)  3 → 0
        build_csr(4, &[(0, 1), (0, 2), (1, 2), (3, 0)])
    }

    #[test]
    fn s06_1_build_invariants() {
        let g = sample();
        assert_eq!(g.row_ptr.len(), 5, "row_ptr must be N+1");
        assert_eq!(g.row_ptr[0], 0);
        assert_eq!(g.row_ptr[4] as usize, g.targets.len());
        assert!(g.row_ptr.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(g.node_count(), 4);
        assert_eq!(g.edge_count(), 4);
    }

    #[test]
    fn s06_1_neighbors_grouped() {
        let g = sample();
        assert_eq!(g.neighbors(0), &[1, 2]);
        assert_eq!(g.neighbors(1), &[2]);
        assert_eq!(g.neighbors(2), &[]);
        assert_eq!(g.neighbors(3), &[0]);
    }

    #[test]
    fn s06_1_ignores_out_of_range_edges() {
        let g = build_csr(2, &[(0, 1), (0, 99), (99, 0)]);
        assert_eq!(g.neighbors(0), &[1]);
        assert_eq!(g.edge_count(), 1);
    }

    #[test]
    fn s06_1_empty_graph() {
        let g = build_csr(0, &[]);
        assert_eq!(g.row_ptr, vec![0]);
        assert_eq!(g.node_count(), 0);
    }

    #[test]
    fn s06_2_sum_neighbors() {
        let g = sample();
        assert_eq!(sum_neighbors(&g, 0), 3);
        assert_eq!(sum_neighbors(&g, 2), 0);
        assert_eq!(sum_neighbors(&g, 3), 0);
    }

    #[test]
    fn s06_1_out_degree() {
        let g = sample();
        assert_eq!(g.out_degree(0), 2);
        assert_eq!(g.out_degree(1), 1);
        assert_eq!(g.out_degree(2), 0);
        assert_eq!(g.out_degree(3), 1);
    }

    #[test]
    fn s06_3_dedup_reuses_buffer() {
        let g = build_csr(2, &[(0, 1), (0, 1), (0, 0)]);
        let mut buf = vec![42, 43, 44];
        let capacity_before = buf.capacity();
        let n = dedup_neighbors_into(&g, 0, &mut buf);
        assert_eq!(buf, vec![0, 1]);
        assert_eq!(n, 2);
        assert_eq!(
            buf.capacity(),
            capacity_before.max(2),
            "buffer capacity must not be shrunk"
        );
    }
}
