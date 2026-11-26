//! Stage 5 — threads, a bounded channel, atomics.
//!
//! Read `rust/05-concurrency-rayon-tokio.md` first.
//! Real anchors: `rgctl/crates/rgctl-pipeline/src/stream.rs:63` (`bounded(capacity)`),
//! `:16` (`DEFAULT_STREAM_CHANNEL_CAPACITY = 1024`), `:60` (`Arc<AtomicU64>` counters).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

/// Drill 5.1 — implement `crossbeam::channel::bounded` from scratch.
///
/// Capacity is fixed. `push` **blocks** while the queue is full; `pop` blocks while it is empty.
/// This is the single most important structure in rgctl's ingest: the bounded queue is the memory
/// ceiling between parallel extraction and sequential merge.
///
/// Implement with `Mutex<VecDeque<T>>` + two `Condvar`s. Do not use a channel from `std` —
/// the point is the locking discipline:
///
/// * hold the lock only while touching the deque
/// * `notify_one` after releasing (or at least after the state change)
/// * `wait` returns a guard — re-check the condition in a loop (`while` not `if`)
pub struct BoundedQueue<T> {
    cap: usize,
    inner: Mutex<VecDeque<T>>,
    not_full: Condvar,
    not_empty: Condvar,
}

impl<T> BoundedQueue<T> {
    pub fn new(cap: usize) -> Self {
        assert!(cap > 0, "capacity must be > 0");
        Self {
            cap,
            inner: Mutex::new(VecDeque::with_capacity(cap)),
            not_full: Condvar::new(),
            not_empty: Condvar::new(),
        }
    }

    pub fn cap(&self) -> usize {
        self.cap
    }

    pub fn len(&self) -> usize {
        self.inner.lock().map(|g| g.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Blocking push. Returns nothing; blocks until there is room.
    pub fn push(&self, item: T) {
        todo!("lock, wait while g.len() == cap on not_full (in a while loop), then push_back + notify not_empty")
    }

    /// Blocking pop. `None` only if you decide to support closing (you don't have to).
    pub fn pop(&self) -> Option<T> {
        todo!("lock, wait while empty on not_empty (while loop), pop_front, notify not_full")
    }

    /// Non-blocking push: `Err(item)` gives the item back when full. Same contract as
    /// `crossbeam::channel::Sender::try_send`.
    pub fn try_push(&self, item: T) -> Result<(), T> {
        todo!("if full return Err(item); else push_back + notify not_empty")
    }
}

/// Drill 5.2 — shared counter across threads.
///
/// Spawn `threads` OS threads; each adds `per_thread` to a shared `Arc<AtomicU64>`; join; return the
/// total. Use `Ordering::Relaxed` and be ready to justify why `Relaxed` is correct here (the counter's
/// value is not used to publish any other memory).
pub fn drill_5_2_parallel_sum(threads: usize, per_thread: u64) -> u64 {
    todo!("Arc::new(AtomicU64::new(0)), spawn threads with move closures, join, load")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn s05_1_queue_capacity_and_try_push() {
        let q = BoundedQueue::new(3);
        assert_eq!(q.cap(), 3);
        assert!(q.try_push(1).is_ok());
        assert!(q.try_push(2).is_ok());
        assert!(q.try_push(3).is_ok());
        // Full: the item comes back so nothing is lost silently.
        assert_eq!(q.try_push(4), Err(4));
        assert_eq!(q.len(), 3);
        assert_eq!(q.pop(), Some(1));
        assert!(q.try_push(4).is_ok());
        assert_eq!(q.len(), 3);
    }

    #[test]
    fn s05_1_fifo_order() {
        let q = BoundedQueue::new(4);
        for i in 0..4 {
            q.push(i);
        }
        assert_eq!(q.pop(), Some(0));
        assert_eq!(q.pop(), Some(1));
        q.push(4);
        assert_eq!(q.pop(), Some(2));
        assert_eq!(q.pop(), Some(3));
        assert_eq!(q.pop(), Some(4));
    }

    #[test]
    fn s05_1_push_blocks_when_full() {
        let q = Arc::new(BoundedQueue::new(2));
        for i in 0..2 {
            q.push(i);
        }
        let returned = Arc::new(AtomicBool::new(false));
        let (qv, rv) = (Arc::clone(&q), Arc::clone(&returned));
        let handle = thread::spawn(move || {
            qv.push(99); // must block: queue is full
            rv.store(true, Ordering::SeqCst);
        });

        thread::sleep(Duration::from_millis(100));
        assert!(
            !returned.load(Ordering::SeqCst),
            "push() returned while the queue was full — it must block"
        );
        assert_eq!(q.len(), 2, "queue must not exceed its capacity");

        // Make room: the blocked push should now complete.
        assert_eq!(q.pop(), Some(0));
        handle.join().unwrap();
        assert!(returned.load(Ordering::SeqCst));
        assert_eq!(q.len(), 2);
    }

    #[test]
    fn s05_1_pop_blocks_when_empty() {
        let q: Arc<BoundedQueue<u8>> = Arc::new(BoundedQueue::new(2));
        let qp = Arc::clone(&q);
        let handle = thread::spawn(move || qp.pop());
        thread::sleep(Duration::from_millis(50));
        q.push(7); // unblocks the popper
        assert_eq!(handle.join().unwrap(), Some(7));
    }

    #[test]
    fn s05_2_parallel_sum() {
        assert_eq!(drill_5_2_parallel_sum(4, 1000), 4000);
        assert_eq!(drill_5_2_parallel_sum(1, 5), 5);
        assert_eq!(drill_5_2_parallel_sum(8, 0), 0);
    }
}
