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
    // Grows the town after the war: zones along streets, buys land.
    let grow = args.iter().any(|a| a == "grow");
    let mut w = World::new(seed);
    if args.iter().any(|a| a == "scratch") {
        scratch_town(&mut w);
    } else {
        demo_town(&mut w);
    }
    // `late`: the demo town founded in 1945, to play the later eras.
    if args.iter().any(|a| a == "late") {
        w.month = ((1945 - START_YEAR) * 12) as u32;
        w.founded = w.month;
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
        if grow && w.year() >= 1945 && w.month % 6 == 0 {
            grow_town(&mut w);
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
        println!("  ({:2},{:2}) vol {:6.1} x{:.1} wide={}", (i % W) as i32 - OX as i32, (i / W) as i32 - OY as i32, v, f, w.tiles[*i].wide);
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
                v.push(at(x, y));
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
                v.push(at(x, y));
            }
        }
        v
    };
    let m0 = w.money;
    w.apply(Tool::Depot, &[at(20, 25)]);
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
    let try_build = |w: &mut World, s: SKind, spot0: (usize, usize)| {
        let md = |a: usize, b: usize| (a % W).abs_diff(b % W) + (a / W).abs_diff(b / W);
        let round = |c: usize| {
            let mut v: Vec<usize> = (0..N).filter(|&j| md(j, c) <= 3).collect();
            v.sort_by_key(|&j| md(j, c));
            v
        };
        let near = |w: &World| round(at(spot0.0, spot0.1)).into_iter().any(|j| w.service_at(j) == Some(s));
        if w.service_at(at(spot0.0, spot0.1)) != Some(s) && !near(w) && w.tool_locked(Tool::Service(s)).is_none() {
            // The spot planned for it, or the nearest place a few tiles off
            // that it fits (a big building needs room in a built-up town).
            let c = at(spot0.0, spot0.1);
            let spot = round(c).into_iter().find(|&j| w.plan(Tool::Service(s), &[j]).site.is_some());
            let Some(spot) = spot else { return };
            let p = w.apply(Tool::Service(s), &[spot]);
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
            .min_by_key(|&i| ((i % W) as i32 - (OX + 32) as i32).pow(2) + ((i / W) as i32 - (OY + 32) as i32).pow(2));
        if let Some(i) = spot {
            let p = w.apply(Tool::Service(SKind::Waterworks), &[i]);
            println!("  {} built Waterworks at ({},{}): ${:.0}", w.date_string(), (i % W) as i32 - OX as i32, (i / W) as i32 - OY as i32, p.cost);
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
    // A mall on the edge of town once they arrive; redeveloped when it dies.
    let mall = (0..N).find(|&i| w.tiles[i].kind == Kind::Service(SKind::Mall));
    if mall.is_none() && w.tool_locked(Tool::Service(SKind::Mall)).is_none() && w.money > 9000.0 && !(0..N).any(|i| w.tiles[i].kind == Kind::Service(SKind::TownCentre)) {
        let spot = (0..N)
            .filter(|&i| w.owns(i) && !w.plan(Tool::Service(SKind::Mall), &[i]).ops.is_empty())
            .min_by_key(|&i| ((i % W) as i32 - (OX + 40) as i32).pow(2) + ((i / W) as i32 - (OY + 30) as i32).pow(2));
        if let Some(i) = spot {
            let p = w.apply(Tool::Service(SKind::Mall), &[i]);
            println!("  {} built a mall at ({},{}): ${:.0}", w.date_string(), (i % W) as i32 - OX as i32, (i / W) as i32 - OY as i32, p.cost);
        }
    }
    if let Some(i) = mall
        && w.mall_dead()
        && w.money > 7000.0
    {
        let p = w.apply(Tool::Service(SKind::Mall), &[i]);
        if !p.ops.is_empty() {
            println!("  {} redeveloped the dead mall into a town centre: ${:.0}", w.date_string(), p.cost);
        }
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
                println!("  {} modernised {} at ({},{}): ${:.0}", w.date_string(), s.name(), (i % W) as i32 - OX as i32, (i / W) as i32 - OY as i32, c);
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

/// After the war: when homes fill up, zone empty land along existing
/// streets (homes, with some industry and shops), and lay a street into
/// newly bought land when there's no frontage left.
fn grow_town(w: &mut World) {
    if w.stats.vacancy > 0.12 || w.money < 4000.0 {
        return;
    }
    let front: Vec<usize> = (0..N)
        .filter(|&i| w.tiles[i].kind == Kind::Empty && w.owns(i) && w.slope(i) <= 0.35)
        .filter(|&i| era_shift::sim::traffic::neighbors(i).any(|j| w.tiles[j].kind == Kind::Road && w.tiles[j].connected))
        .collect();
    if front.len() < 10 {
        // New streets: extend a connected road straight on into empty land.
        let mut built = 0;
        for i in 0..N {
            if built >= 2 || w.money < 6000.0 {
                break;
            }
            if w.tiles[i].kind != Kind::Road || !w.tiles[i].connected {
                continue;
            }
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let line: Vec<usize> = (1..=12)
                    .map(|k| ((i % W) as i32 + dx * k, (i / W) as i32 + dy * k))
                    .take_while(|&(x, y)| x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H)
                    .map(|(x, y)| at(x as usize, y as usize))
                    .take_while(|&j| w.tiles[j].kind == Kind::Empty && w.owns(j))
                    .collect();
                if line.len() >= 10 {
                    w.apply(Tool::Road, &line);
                    built += 1;
                    break;
                }
            }
        }
        if built == 0 && w.money > 8000.0 {
            for p in 0..era_shift::sim::land::PW * era_shift::sim::land::PH {
                if w.land_refused(p).is_none() {
                    let i = era_shift::sim::land::parcel_tiles(p).nth(8 * era_shift::sim::land::PARCEL + 8).unwrap();
                    let c = w.apply(Tool::BuyLand, &[i]).cost;
                    println!("  {} bought land: ${c:.0}", w.date_string());
                    break;
                }
            }
        }
        return;
    }
    let mut n = 0;
    for (k, &i) in front.iter().enumerate().take(30) {
        let z = match k % 10 {
            0 | 1 => Zone::Ind,
            2 => Zone::Com,
            _ => Zone::Res,
        };
        if !w.apply(Tool::Zone(z), &[i]).ops.is_empty() {
            n += 1;
        }
    }
    if n > 0 && w.month % 60 == 0 {
        println!("  {} zoned {n} lots", w.date_string());
    }
}
