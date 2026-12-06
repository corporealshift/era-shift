//! Headless run of the demo town, printing yearly stats: `cargo run --release --example report`
use era_shift::sim::*;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed = args.iter().find_map(|s| s.parse().ok()).unwrap_or(7);
    let retrofit = args.iter().any(|a| a == "retrofit");
    let mut w = World::new(seed);
    if args.iter().any(|a| a == "scratch") {
        scratch_town(&mut w);
    } else {
        demo_town(&mut w);
    }
    let t0 = Instant::now();
    let mut worst_ms = 0.0f64;
    println!("year   pop  hous  jobs  vac%  unemp%   money    net  walk/tram/car  commute aband jam   inc   exp");
    while w.year() < 1931 && w.collapsed.is_none() {
        let t = Instant::now();
        w.tick();
        if retrofit && w.month == 12 * 31 {
            retrofit_town(&mut w);
        }
        worst_ms = worst_ms.max(t.elapsed().as_secs_f64() * 1000.0);
        if w.month % 12 == 0 {
            let s = &w.stats;
            let jam = w.tiles.iter().filter(|t| t.kind.is_road()).map(|t| t.congestion_factor()).fold(1.0, f32::max);
            println!(
                "{} {:5} {:5} {:5} {:5.1} {:6.1} {:8.0} {:6.0}  {:4}/{:4}/{:4}  {:6.1} {:5} x{:.1} {:5.0} {:5.0}",
                w.year(), s.pop, s.housing, s.jobs, s.vacancy * 100.0, s.unemployment * 100.0, w.money,
                s.income - s.expenses, s.walk_trips, s.transit_trips, s.car_trips, s.avg_commute, s.abandoned, jam, s.income, s.expenses
            );
        }
    }
    let mut roads: Vec<(usize, f32, f32)> = (0..N).filter(|&i| w.tiles[i].kind.is_road()).map(|i| (i, w.tiles[i].vol, w.tiles[i].congestion_factor())).collect();
    roads.sort_by(|a, b| b.1.total_cmp(&a.1));
    let jammed = roads.iter().filter(|r| r.2 > 2.0).count();
    println!("{} of {} road tiles over x2 travel time. busiest:", jammed, roads.len());
    for (i, v, f) in roads.iter().take(6) {
        println!("  ({:2},{:2}) vol {:6.1} x{:.1} wide={}", i % W, i / W, v, f, w.tiles[*i].wide);
    }
    if let Some(c) = &w.collapsed {
        println!("COLLAPSED: {c}");
    }
    println!("{} months in {:.2}s, worst tick {:.1} ms", w.month, t0.elapsed().as_secs_f64(), worst_ms);
    for l in w.log.iter().rev().take(8).rev() {
        println!("  {l}");
    }
}

/// A plausible player response to the motor age (applied Jan 1916).
fn retrofit_town(w: &mut World) {
    let line = |x0: usize, y0: usize, x1: usize, y1: usize| -> Vec<usize> {
        let mut v = Vec::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                v.push(idx(x, y));
            }
        }
        v
    };
    let m0 = w.money;
    let log = |w: &mut World, what: &str, p: Plan| {
        println!("  retrofit {what}: ${:.0}, displaced {}, {:?}", p.cost, p.displaced, p.note);
        let _ = w;
    };
    let p = w.apply(Tool::Widen, &line(0, 34, 50, 34));
    log(w, "widen country road", p);
    let p = w.apply(Tool::Widen, &line(30, 28, 30, 45));
    log(w, "widen main street", p);
    let p = w.apply(Tool::Parking, &line(28, 36, 28, 37));
    log(w, "parking west", p);
    let p = w.apply(Tool::Parking, &line(32, 39, 32, 40));
    log(w, "parking east", p);
    let p = w.apply(Tool::Road, &line(46, 28, 63, 28));
    log(w, "truck road east", p);
    println!("  retrofit total ${:.0}", m0 - w.money);
}

/// What a new player might build in 1885 with the starting $15,000 (paid for).
fn scratch_town(w: &mut World) {
    let r = |x0: usize, y0: usize, x1: usize, y1: usize| -> Vec<usize> {
        let mut v = Vec::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                v.push(idx(x, y));
            }
        }
        v
    };
    let m0 = w.money;
    w.apply(Tool::Depot, &[idx(20, 25)]);
    w.apply(Tool::Road, &r(14, 18, 14, 33)); // link down to the country road
    w.apply(Tool::Road, &r(20, 18, 20, 24));
    for y in [18, 21, 24] {
        w.apply(Tool::Road, &r(10, y, 28, y));
    }
    w.apply(Tool::Zone(Zone::Ind), &r(15, 25, 27, 25));
    w.apply(Tool::Zone(Zone::Res), &r(10, 19, 28, 20));
    w.apply(Tool::Zone(Zone::Res), &r(10, 22, 28, 23));
    w.apply(Tool::Zone(Zone::Com), &r(21, 19, 21, 23));
    println!("  scratch build cost ${:.0}, left ${:.0}", m0 - w.money, w.money);
}
