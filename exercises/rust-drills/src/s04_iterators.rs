//! Stage 4 — iterators, closures, error plumbing.
//!
//! Read `rust/04-iterators-closures-errors.md` first.
//! Real anchors: `rgctl/crates/rgctl-pipeline/src/stream.rs:59`
//! (`on_file_done: impl Fn() + Send + Sync + 'static`), `:62` (channel of `Result<_, _>`),
//! `crates/rgctl-pipeline/src/parallel.rs:115` (`par_map`).

use std::collections::HashMap;

/// Drill 4.1 — count edges by type using an iterator chain (`.fold`, not a `for` loop).
///
/// Input is `(edge_type_u8, ..)` pairs, like the dense encoding at `csr.rs:14`.
/// This is the *sequential* twin of what a parallel count would do per chunk.
pub fn drill_4_1_count_edges_by_type(edges: &[(u8, u64)]) -> HashMap<u8, usize> {
    todo!("edges.iter().fold(HashMap::new(), |mut acc, (t, _)| {{ ... }})")
}

/// Drill 4.2 — the sequential twin of `par_map`.
///
/// Implement a generic map over a slice with the same bounds rgctl's `par_map` declares
/// (`parallel.rs:115`), minus the thread-safety ones (you don't need `Send`/`Sync` here).
///
/// Then answer in a comment: which two bounds would you have to add to make this `par_iter()`?
pub fn map_seq<T, R, F>(items: &[T], f: F) -> Vec<R>
where
    F: Fn(&T) -> R,
{
    todo!("items.iter().map(f).collect()")
}

/// Drill 4.3 — partial failure as data, not panic.
///
/// rgctl's extract channel carries `Result<FileExtraction, ExtractionFailure>` (`stream.rs:62`) so one
/// unparseable file cannot abort a 72k-file run. Reproduce that shape: return
/// `(successes, failures)` where a "file" whose content is empty counts as a failure.
///
/// Content is `(path, body)`; success = body is non-empty.
pub fn drill_4_3_collect_partial(files: &[(&str, &str)]) -> (Vec<String>, Vec<String>) {
    todo!("partition / fold into two Vecs; failures hold the path")
}

/// Drill 4.4 — a callback that can be called from several threads at once.
///
/// Call `on_item` once per item, and return the number of items processed.
/// The bound is the interesting part — write it out in full and be ready to explain each piece:
/// `F: Fn(&T) + Send + Sync`, where `T` is your item type.
pub fn drill_4_4_for_each<T, F>(items: &[T], on_item: F) -> usize
where
    F: Fn(&T) + Send + Sync,
{
    todo!("loop, call on_item(item), count")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[test]
    fn s04_1_count_edges_by_type() {
        let edges = [(0u8, 1u64), (0, 2), (1, 3), (0, 4)];
        let counts = drill_4_1_count_edges_by_type(&edges);
        assert_eq!(counts[&0], 3);
        assert_eq!(counts[&1], 1);
        assert_eq!(counts.get(&9), None);
    }

    #[test]
    fn s04_2_map_seq() {
        let v = vec![1, 2, 3];
        assert_eq!(map_seq(&v, |x| x * 2), vec![2, 4, 6]);
        assert_eq!(map_seq(&v, |x| x.to_string()), vec!["1", "2", "3"]);
    }

    #[test]
    fn s04_3_collect_partial() {
        let files = [("a.java", "class A {}"), ("b.java", ""), ("c.java", "class C {}")];
        let (ok, failed) = drill_4_3_collect_partial(&files);
        assert_eq!(ok, vec!["a.java", "c.java"]);
        assert_eq!(failed, vec!["b.java"]);
    }

    #[test]
    fn s04_4_for_each() {
        let items = vec![1, 2, 3, 4];
        let counter = Arc::new(AtomicUsize::new(0));
        let c = Arc::clone(&counter);
        let n = drill_4_4_for_each(&items, move |_x| {
            c.fetch_add(1, Ordering::Relaxed);
        });
        assert_eq!(n, 4);
        assert_eq!(counter.load(Ordering::Relaxed), 4);
    }
}
