//! Headless run of the demo town, printing yearly stats: `cargo run --release --example report`
use era_shift::sim::*;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed = args.iter().find_map(|s| s.parse().ok()).unwrap_or(7);
    let retrofit = args.iter().any(|a| a == "retrofit");
    let with_services = args.iter().any(|a| a == "services");
    let keep_up = args.iter().any(|a| a == "modern");
    let selective = args.iter().any(|a| a == "selective");
    // Watches the outlook and uses taxes, service cuts and bonds.
    let prudent = args.iter().any(|a| a == "prudent");
    let mut w = World::new(seed);
    if args.iter().any(|a| a == "scratch") {
        scratch_town(&mut w);
    } else {
        demo_town(&mut w);
    }
    let t0 = Instant::now();
    let mut worst_ms = 0.0f64;
    let (mut fires, mut burned) = (0u32, 0u32);
    println!("year   pop  hous  jobs  vac%  unemp%   money    net  walk/tram/car  commute aband jam   inc   exp crime fires burned tax");
    let end = if args.iter().any(|a| a == "long") { END_YEAR + 1 } else { 1941 };
    while w.year() < end && w.collapsed.is_none() {
        let t = Instant::now();
        w.tick();
        // The scripted mayor takes only federal relief.
        if let Some(o) = &w.offer {
            if with_services && o.kind == era_shift::sim::events::OfferKind::PublicWorks {
                w.accept_offer();
            } else {
                w.decline_offer();
            }
        }
        if retrofit && w.month == 12 * 31 {
            retrofit_town(&mut w);
        }
        if keep_up || selective {
            modernise(&mut w, selective);
        }
        if prudent {
            prudent_mayor(&mut w);
        }
        if with_services {
            add_services(&mut w);
            // A sensible council sets taxes once a year to balance the books.
            if w.month % 12 == 6 {
                let net = w.stats.income - w.stats.expenses;
                if net < -20.0 && w.money < 40000.0 {
                    w.adjust_tax(1.0);
                } else if net > 60.0 && w.money > 30000.0 {
                    w.adjust_tax(-1.0);
                }
            }
        }
        fires += w.stats.fires;
        burned += w.stats.burned;
        if w.month % 12 == 0 {
            // reset yearly counters after printing below
        }
        worst_ms = worst_ms.max(t.elapsed().as_secs_f64() * 1000.0);
        if w.month % 60 == 0 && std::env::var("LEDGER").is_ok() {
            let l: Vec<String> = w.ledger().lines().iter().map(|(n, v)| format!("{n} {v:.0}")).collect();
            println!("  ledger {}: {}", w.year(), l.join(", "));
        }
        if w.month % 12 == 0 {
            let s = &w.stats;
            let jam = w.tiles.iter().filter(|t| t.kind.is_road()).map(|t| t.congestion_factor()).fold(1.0, f32::max);
            println!(
                "{} {:5} {:5} {:5} {:5.1} {:6.1} {:8.0} {:6.0}  {:4}/{:4}/{:4}  {:6.1} {:5} x{:.1} {:5.0} {:5.0} {:5.2} {:5} {:5} {:4.0}",
                w.year(), s.pop, s.housing, s.jobs, s.vacancy * 100.0, s.unemployment * 100.0, w.money,
                s.income - s.expenses, s.walk_trips, s.transit_trips, s.car_trips, s.avg_commute, s.abandoned, jam, s.income, s.expenses, s.crime, fires, burned, w.tax_pct()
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
    let mut lv = [[0u32; 3]; 2];
    for t in &w.tiles {
        if let Some(b) = &t.building
            && !b.abandoned
        {
            lv[b.kind.era() as usize][(b.level - 1) as usize] += 1;
        }
    }
    let mut why: std::collections::BTreeMap<&str, u32> = Default::default();
    let mut lwhy: std::collections::BTreeMap<&str, u32> = Default::default();
    for i in 0..N {
        if let Some(b) = &w.tiles[i].building {
            if b.kind.era() == Era::Rail {
                *why.entry(w.renewal_blocker(i).unwrap_or("READY")).or_default() += 1;
            }
            *lwhy.entry(w.level_blocker(i).unwrap_or("LEVELLING")).or_default() += 1;
        }
    }
    println!("renewal blockers (rail-era buildings): {why:?}");
    println!("level blockers: {lwhy:?}");
    println!(
        "buildings by era/level: rail L1-3 {:?}, motor L1-3 {:?}; level-ups {}, rebuilt in new style {}",
        lv[0], lv[1], w.levelups_total, w.renewed_total
    );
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

/// Police and a college early, a fire station once allowed, schools from 1900.
fn add_services(w: &mut World) {
    let mut try_build = |w: &mut World, s: SKind, at: (usize, usize)| {
        if w.tiles[idx(at.0, at.1)].kind != Kind::Service(s) && w.tool_locked(Tool::Service(s)).is_none() {
            let p = w.apply(Tool::Service(s), &[idx(at.0, at.1)]);
            if !p.ops.is_empty() {
                println!("  {} built {}: ${:.0}", w.date_string(), s.name(), p.cost);
            }
        }
    };
    if w.month == 1 {
        w.money += 0.0;
    }
    try_build(w, SKind::Police, (31, 23));
    try_build(w, SKind::Police, (29, 39));
    try_build(w, SKind::Fire, (31, 29));
    try_build(w, SKind::School, (35, 40));
    try_build(w, SKind::School, (25, 21));
    // A waterworks on clear land by a road near the middle of town, brought
    // up to date as filtration and chlorination arrive.
    let existing: Vec<usize> = (0..N).filter(|&i| w.tiles[i].kind == Kind::Service(SKind::Waterworks)).collect();
    if existing.is_empty() && w.money > 2500.0 {
        let spot = (0..N)
            .filter(|&i| w.plan(Tool::Service(SKind::Waterworks), &[i]).note.is_none())
            .min_by_key(|&i| ((i % W) as i32 - 32).pow(2) + ((i / W) as i32 - 32).pow(2));
        if let Some(i) = spot {
            let p = w.apply(Tool::Service(SKind::Waterworks), &[i]);
            println!("  {} built Waterworks at ({},{}): ${:.0}", w.date_string(), i % W, i / W, p.cost);
        }
    }
    for i in existing {
        if w.tiles[i].tech < w.tech_for(SKind::Waterworks) && w.money > 3000.0 {
            let p = w.apply(Tool::Service(SKind::Waterworks), &[i]);
            println!("  {} upgraded the waterworks: ${:.0}", w.date_string(), p.cost);
        }
    }
    if w.money > 8000.0 {
        try_build(w, SKind::College, (47, 38));
    }
}

/// A mayor who keeps up: modernises each service as soon as the money is
/// there (keeping a reserve), then paves streets, tram and main streets
/// first, a block at a time.
fn modernise(w: &mut World, selective: bool) {
    const RESERVE: f64 = 5000.0;
    for i in 0..N {
        if let Kind::Service(s) = w.tiles[i].kind {
            let c = w.modernise_cost(i);
            if c > 0.0 && w.money - c > RESERVE {
                w.apply(Tool::Service(s), &[i]);
                println!("  {} modernised {} at ({},{}): ${:.0}", w.date_string(), s.name(), i % W, i / W, c);
            }
        }
    }
    if w.stats.income - w.stats.expenses <= 0.0 {
        return; // pave only while the books are in the black
    }
    let want = w.surface_now();
    let mut streets: Vec<usize> = (0..N)
        .filter(|&i| w.tiles[i].kind.is_road() && w.tiles[i].kind != Kind::Depot && w.tiles[i].connected && w.road_surface(i) < want)
        // A selective mayor paves only the tram lines and the busy streets.
        .filter(|&i| !selective || w.tiles[i].streetcar || w.tiles[i].vol > 20.0)
        .collect();
    streets.sort_by_key(|&i| (!w.tiles[i].streetcar, i));
    let mut paved = 0;
    for i in streets.into_iter().take(20) {
        let c = era_shift::sim::modern::PAVE_COST[want as usize];
        if w.money - c <= RESERVE {
            break;
        }
        w.apply(Tool::Road, &[i]);
        paved += 1;
    }
    if paved > 0 && w.month % 12 == 0 {
        let (cost, _, bad, roads) = w.modernise_bill();
        println!("  {} paving: {bad}/{roads} streets behind, bill ${cost:.0}", w.date_string());
    }
}

/// A mayor who reads the treasurer's outlook: raises taxes when money is
/// draining, cuts services and borrows in a crisis, and undoes it when the
/// books recover.
fn prudent_mayor(w: &mut World) {
    let trend = w.trend();
    let broke_soon = w.months_to_broke().is_some_and(|m| m < 36.0);
    if w.month % 6 == 0 {
        if broke_soon && w.tax_pct() < 16.0 {
            w.adjust_tax(1.0);
        } else if trend > 80.0 && w.money > 20000.0 && w.tax_pct() > 8.0 {
            w.adjust_tax(-1.0);
        }
    }
    if w.money < 1000.0 && trend < 0.0 {
        if w.service_budget > 0.76 {
            w.adjust_service_budget(-1);
        }
        if w.bond_refused().is_none() {
            w.issue_bond();
        }
    }
    if w.money > 12000.0 && trend > 0.0 {
        if w.service_budget < 1.0 {
            w.adjust_service_budget(1);
        }
        if w.debt() > 0.0 && w.money > 20000.0 {
            w.repay_bond();
        }
    }
}
