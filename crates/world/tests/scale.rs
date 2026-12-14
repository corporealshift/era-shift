//! How a tick's cost grows with the town: a flat map `MAP` units across
//! (default 128) with a street grid over a square `SIDE` units across
//! (default 32) in its middle, every plot built on, and police, fire,
//! schools and clinics among them.
//!
//!   SIDE=96 cargo test --release -p era-world --features prof --test scale -- --ignored --nocapture
//!   MAP=512 SIDE=256 cargo test ...
//!
//! With the `prof` feature it also prints the steps that took longest.

use era_world::game::Game;
use era_world::geom::*;
use era_world::net::Way;
use era_world::plots::{BKind, Building};
use era_world::services::Service;

/// A built-up grid town `side` units across on a flat map `map` units
/// across, in 1990.
pub fn grid_town(map: f32, side: f32) -> Game {
    let mut g = Game::flat(9, [map, map]);
    g.money = 1e12;
    g.year_set(1990);
    let gap = 4.0;
    let c = [g.map.size()[0] / 2.0, g.map.size()[1] / 2.0];
    let lo = [c[0] - side / 2.0, c[1] - side / 2.0];
    let n = (side / gap).round() as i32;
    let hi = [lo[0] + n as f32 * gap, lo[1] + n as f32 * gap];
    // Block by block, as a player draws them.
    let at = |i: i32, j: i32| [lo[0] + i as f32 * gap, lo[1] + j as f32 * gap];
    for j in 0..=n {
        for i in 0..=n {
            for (di, dj) in [(1, 0), (0, 1)] {
                if i + di <= n && j + dj <= n {
                    let p = g.build_way(&straight(at(i, j), at(i + di, j + dj)), Way::Street, false);
                    assert!(p.problem.is_none(), "{i},{j}: {:?}", p.problem);
                }
            }
        }
    }
    // The road in from the map's edge (what joins the town to the world).
    g.map.road = vec![[0.0, c[1]], [lo[0], c[1]]];
    assert!(g.build_way(&straight([0.0, c[1]], [lo[0], c[1]]), Way::Avenue, false).problem.is_none());
    // A police station, school, clinic and park among every few blocks.
    let kinds = [Service::Police, Service::School, Service::Hospital, Service::Park];
    let mut k = 0;
    let mut errs = Vec::new();
    let mut y = lo[1] + 1.1;
    while y < hi[1] {
        let mut x = lo[0] + 0.5 * gap;
        while x < hi[0] {
            if let Err(e) = g.build_service(kinds[k % kinds.len()], [x, y]) {
                errs.push(e);
            }
            k += 1;
            x += 4.0 * gap;
        }
        y += 2.0 * gap;
    }
    if !errs.is_empty() {
        errs.sort();
        errs.dedup();
        println!("services refused: {errs:?}");
    }
    let mut h = 0u64;
    for p in g.plots.iter_mut() {
        h = h.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let r = (h >> 33) % 100;
        let kind = if r < 65 { BKind::Apartment } else if r < 85 { BKind::Store } else { BKind::Factory };
        let mut b = Building::new(kind, 0);
        b.occ = b.cap;
        p.building = Some(b);
    }
    g
}

#[test]
#[ignore]
fn tick_cost_by_size() {
    let side: f32 = std::env::var("SIDE").ok().and_then(|s| s.parse().ok()).unwrap_or(32.0);
    let map: f32 = std::env::var("MAP").ok().and_then(|s| s.parse().ok()).unwrap_or(128.0);
    let ticks: usize = std::env::var("TICKS").ok().and_then(|s| s.parse().ok()).unwrap_or(6);
    let t0 = std::time::Instant::now();
    let mut g = grid_town(map, side);
    let laid = t0.elapsed().as_secs_f32();
    let pop0 = g.population();
    let mut times = Vec::new();
    for i in 0..ticks {
        if i == 1 {
            era_world::prof::take();
        }
        let t = std::time::Instant::now();
        g.week_tick();
        times.push(t.elapsed().as_secs_f64() * 1e3);
    }
    let steady = &times[1..];
    let mean = steady.iter().sum::<f64>() / steady.len() as f64;
    // The game copies the town for each tick it runs on its own thread.
    let t = std::time::Instant::now();
    let copy = std::hint::black_box(g.clone());
    let copied = t.elapsed().as_secs_f64() * 1e3;
    drop(copy);
    println!(
        "SCALE map {map} side {side} plots {} roads {} services {} people {pop0} -> {} | laid in {laid:.1} s | first tick {:.0} ms, then mean {mean:.1} ms | copy {copied:.1} ms",
        g.plots.len(),
        g.net.segs.len(),
        g.services.len(),
        g.population(),
        times[0]
    );
    let parts = era_world::prof::take();
    if !parts.is_empty() {
        let n = steady.len() as f64;
        println!("STEPS {}", parts.iter().take(12).map(|(k, t)| format!("{k} {:.1}", t * 1e3 / n)).collect::<Vec<_>>().join(", "));
    }
}
