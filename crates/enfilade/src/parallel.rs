//! One result for each number, on several threads, in order.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// `work(state, i)` for each i below n, in the order of i. Each thread has its own state from `state`,
/// for memory that is used again. The result does not depend on the number of threads if `work` gives
/// the same answer whatever the state holds.
pub fn parallel_map<S, T: Send>(n: usize, state: impl Fn() -> S + Sync, work: impl Fn(&mut S, usize) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, |t| t.get()).min(n);
    if threads < 2 {
        let mut own = state();
        return (0..n).map(|i| work(&mut own, i)).collect();
    }
    // Threads take the next piece when they are ready, since pieces can need very different times.
    let piece = (n / (threads * 16)).max(1);
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, Vec<T>)>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let mut own = state();
                loop {
                    let start = next.fetch_add(piece, Ordering::Relaxed);
                    if start >= n {
                        break;
                    }
                    let results = (start..n.min(start + piece)).map(|i| work(&mut own, i)).collect();
                    done.lock().expect("no thread panicked").push((start, results));
                }
            });
        }
    });
    let mut pieces = done.into_inner().expect("no thread panicked");
    pieces.sort_unstable_by_key(|&(start, _)| start);
    pieces.into_iter().flat_map(|(_, results)| results).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn results_are_in_order() {
        for n in [0, 1, 2, 1000] {
            assert_eq!(super::parallel_map(n, || 0, |_, i| i * i), (0..n).map(|i| i * i).collect::<Vec<_>>());
        }
    }
}
