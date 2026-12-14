//! Where a tick's time goes: the `prof` feature times each step of
//! `Game::week_tick` (`cargo test --features era-world/prof ...`). Without
//! the feature `prof!` is just the expression, at no cost.

#[cfg(feature = "prof")]
thread_local! {
    static TIMES: std::cell::RefCell<Vec<(&'static str, f64)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Add `secs` to step `name`'s running total.
#[cfg(feature = "prof")]
pub fn add(name: &'static str, secs: f64) {
    TIMES.with(|t| {
        let mut t = t.borrow_mut();
        match t.iter_mut().find(|(n, _)| *n == name) {
            Some(e) => e.1 += secs,
            None => t.push((name, secs)),
        }
    });
}

/// The totals so far (seconds), longest first, and start again.
pub fn take() -> Vec<(&'static str, f64)> {
    #[cfg(feature = "prof")]
    {
        let mut v = TIMES.with(|t| std::mem::take(&mut *t.borrow_mut()));
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v
    }
    #[cfg(not(feature = "prof"))]
    Vec::new()
}

/// Time an expression as step `name` (with the `prof` feature).
#[macro_export]
macro_rules! prof {
    ($name:expr, $e:expr) => {{
        #[cfg(feature = "prof")]
        let t0 = std::time::Instant::now();
        let r = $e;
        #[cfg(feature = "prof")]
        $crate::prof::add($name, t0.elapsed().as_secs_f64());
        r
    }};
}
