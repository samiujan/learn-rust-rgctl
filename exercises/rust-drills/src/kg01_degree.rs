//! KG stage 1 — graphs as data models: degree, typed neighbours, hubs.
//!
//! Read `knowledge-graphs/01-graphs-as-data-models.md` first.
//! Run the outputs against the real fixture when you can:
//! `learning/fixtures/expected/relations-calls.json` and `inventory-by-type.json`.

use std::collections::HashMap;

/// Drill KG-1.1 — in- and out-degree for every node.
///
/// Returns `(out_degree, in_degree)`, each of length `n`.
/// `edges` are `(from, to)` index pairs. Ignore endpoints `>= n`.
///
/// rgctl cares about this distinction concretely: forward degree = "what do I depend on",
/// reverse degree = "what depends on me". Refactoring questions are reverse questions.
pub fn drill_kg_1_1_degrees(n: usize, edges: &[(u32, u32)]) -> (Vec<u32>, Vec<u32>) {
    todo!("two counters per valid edge")
}

/// Drill KG-1.2 — typed neighbours: the first real graph query.
///
/// Return the neighbours of `node` reachable by an edge of one of `allowed` types, **deduplicated
/// and sorted**. `edges` are `(from, to, type_code)`.
///
/// This is what `blast_radius` does when it follows only `Calls` and ignores `Contains`
/// (`blast_radius_scc.rs:107`).
pub fn drill_kg_1_2_neighbors_of_type(
    edges: &[(u32, u32, u8)],
    node: u32,
    allowed: &[u8],
) -> Vec<u32> {
    todo!("filter by from == node && allowed.contains(&ty), collect, sort, dedup")
}

/// Drill KG-1.3 — top-k hubs by in-degree.
///
/// Return `(node, in_degree)` for the `k` highest in-degrees, descending, ties broken by ascending
/// node index (determinism matters — rgctl's artifacts must be byte-identical across runs).
/// Nodes with in-degree 0 are excluded.
pub fn drill_kg_1_3_hubs(in_degree: &[u32], k: usize) -> Vec<(u32, u32)> {
    todo!("build (idx, deg) pairs, filter deg>0, sort by (-deg, idx), take k")
}

/// Drill KG-1.4 — graph shape summary, the kind of thing `rgctl inventory` reports.
///
/// Return `(node_count, edge_count, max_out_degree, isolated_count)` where `isolated` means
/// in-degree == 0 **and** out-degree == 0 (a node with no edges at all — likely an extraction miss).
pub fn drill_kg_1_4_summary(n: usize, edges: &[(u32, u32)]) -> (usize, usize, u32, usize) {
    todo!("reuse drill_kg_1_1_degrees, then fold")
}

/// Convenience for the tests: build an adjacency `HashMap` (the non-CSR way — compare with stage 6).
pub fn adjacency(edges: &[(u32, u32)]) -> HashMap<u32, Vec<u32>> {
    let mut m: HashMap<u32, Vec<u32>> = HashMap::new();
    for &(f, t) in edges {
        m.entry(f).or_default().push(t);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    // 0 → 1, 0 → 2, 1 → 2, 3 → 0, 4 isolated
    fn edges() -> Vec<(u32, u32)> {
        vec![(0, 1), (0, 2), (1, 2), (3, 0)]
    }

    #[test]
    fn kg1_1_degrees() {
        let (out, inc) = drill_kg_1_1_degrees(5, &edges());
        assert_eq!(out, vec![2, 1, 0, 1, 0]);
        assert_eq!(inc, vec![1, 1, 2, 0, 0]);
    }

    #[test]
    fn kg1_2_neighbors_of_type() {
        let typed = vec![(0, 1, 0u8), (0, 2, 1), (0, 3, 0), (1, 3, 0), (0, 1, 0)];
        // only "calls" (0)
        assert_eq!(drill_kg_1_2_neighbors_of_type(&typed, 0, &[0]), vec![1, 3]);
        // calls or "contains" (1), and duplicates collapse
        assert_eq!(drill_kg_1_2_neighbors_of_type(&typed, 0, &[0, 1]), vec![1, 2, 3]);
        // no allowed types
        assert_eq!(drill_kg_1_2_neighbors_of_type(&typed, 0, &[]), Vec::<u32>::new());
        // unknown node
        assert_eq!(drill_kg_1_2_neighbors_of_type(&typed, 99, &[0]), Vec::<u32>::new());
    }

    #[test]
    fn kg1_3_hubs() {
        let (_, inc) = drill_kg_1_1_degrees(5, &edges());
        assert_eq!(drill_kg_1_3_hubs(&inc, 2), vec![(2, 2), (0, 1)]);
        assert_eq!(drill_kg_1_3_hubs(&inc, 10).len(), 3, "isolated nodes are excluded");
        assert_eq!(drill_kg_1_3_hubs(&inc, 0), Vec::<(u32, u32)>::new());
    }

    #[test]
    fn kg1_4_summary() {
        let (nodes, edges_n, max_out, isolated) = drill_kg_1_4_summary(5, &edges());
        assert_eq!(nodes, 5);
        assert_eq!(edges_n, 4);
        assert_eq!(max_out, 2);
        assert_eq!(isolated, 1); // node 4
    }

    #[test]
    fn kg1_adjacency_helper_works() {
        // Sanity check for the helper you'll use everywhere (already implemented).
        let m = adjacency(&edges());
        assert_eq!(m[&0], vec![1, 2]);
        assert_eq!(m.get(&4), None);
    }
}
