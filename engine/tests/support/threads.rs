//! Work on many families at once, for the tests of both crates, those in the
//! engine's modules among them, and the examples, which take this file in by its path.

use std::sync::atomic::{AtomicUsize, Ordering};

/// Makes something of each item, on as many threads as there are cores, and
/// returns the results in the order of the items.
pub fn side_by_side<S: Sync, T: Send>(items: &[S], make: impl Fn(&S) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut out: Vec<(usize, T)> = std::thread::scope(|scope| {
        let work = || {
            let mut done = Vec::new();
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(i) else {
                    return done;
                };
                done.push((i, make(item)));
            }
        };
        let handles: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        let done = handles.into_iter().map(|h| h.join().expect("no panic"));
        done.flatten().collect()
    });
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, t)| t).collect()
}
