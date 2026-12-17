//! Work shared out across the cores: the same answers in the same order
//! as doing it one after another, so a town plays out the same on any
//! machine.

use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

thread_local! {
    static QUIET: Cell<bool> = const { Cell::new(false) };
}

/// How many threads to share work between: all the cores but one (half of
/// them `quietly`).
pub fn threads() -> usize {
    static N: std::sync::LazyLock<usize> = std::sync::LazyLock::new(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
    if QUIET.get() { (*N / 2).max(1) } else { N.saturating_sub(1).max(1) }
}

/// Do `f`, its `map`s sharing half the cores: for work the player isn't
/// waiting for, done while the game is drawn.
pub fn quietly<R>(f: impl FnOnce() -> R) -> R {
    let was = QUIET.replace(true);
    let r = f();
    QUIET.set(was);
    r
}

/// `f(0)..f(n - 1)`, in order, `grain` at a time across the cores (on this
/// thread alone if there's no more than `grain` of it).
pub fn map<R: Send>(n: usize, grain: usize, f: impl Fn(usize) -> R + Sync) -> Vec<R> {
    let grain = grain.max(1);
    let parts = n.div_ceil(grain);
    let threads = threads().min(parts);
    if threads <= 1 {
        return (0..n).map(f).collect();
    }
    let next = AtomicUsize::new(0);
    let mut done: Vec<(usize, Vec<R>)> = std::thread::scope(|sc| {
        let jobs: Vec<_> = (0..threads)
            .map(|_| {
                sc.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let k = next.fetch_add(1, Ordering::Relaxed);
                        if k >= parts {
                            return mine;
                        }
                        mine.push((k, (k * grain..((k + 1) * grain).min(n)).map(&f).collect::<Vec<R>>()));
                    }
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().expect("a worker panicked")).collect()
    });
    done.sort_unstable_by_key(|d| d.0);
    done.into_iter().flat_map(|d| d.1).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn shared_out_work_comes_back_in_order() {
        for n in [0, 1, 7, 1000, 4097] {
            assert_eq!(super::map(n, 13, |k| k * k), (0..n).map(|k| k * k).collect::<Vec<_>>());
        }
    }
}
