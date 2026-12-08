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
    // `steward`: a mayor who plays the whole game the way a careful player
    // would: keeps building as the town fills, keeps up selectively,
    // retires dead tram lines and never borrows through a deficit.
    let steward = args.iter().any(|a| a == "steward");
    let with_services = with_services || steward;
    // `lazy`: the steward without keeping up (no modernising or paving).
    let lazy = args.iter().any(|a| a == "lazy");
    let selective = (selective || steward) && !lazy;
    let retrofit = retrofit || steward;
    let mut stew = Steward::default();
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
    // STOP_YEAR=Y: stop at the start of year Y (screenshot towns).
    let end = std::env::var("STOP_YEAR").ok().and_then(|y| y.parse().ok()).unwrap_or(end);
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
        // `coast`: keeps up until 1960, then lets it go.
        let coasting = args.iter().any(|a| a == "coast") && w.year() >= 1960;
        if (keep_up || selective) && !coasting {
            modernise(&mut w, selective);
        }
        if prudent {
            prudent_mayor(&mut w);
        }
        if steward {
            steward_mayor(&mut w, &mut stew);
        }
        if grow && w.year() >= 1945 && w.month % 6 == 0 {
            grow_town(&mut w);
        }
        if with_services {
            add_services(&mut w);
            // A sensible council sets taxes once a year to balance the books.
            if !steward && w.month % 12 == 6 {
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
    let mut lv = [[0u32; 3]; 6];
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
    if let Ok(path) = std::env::var("SAVE_TO") {
        std::fs::write(&path, w.encode()).expect("write the town");
        let towers: Vec<String> = (0..N)
            .filter(|&i| w.tiles[i].building.as_ref().is_some_and(|b| matches!(b.kind, BKind::Tower | BKind::Office)))
            .map(|i| format!("({},{})", i % W, i / W))
            .collect();
        println!("  saved to {path}; towers and offices at {}", towers.join(" "));
        let fw: Vec<String> = (0..N).filter(|&i| w.tiles[i].freeway > 0).map(|i| format!("({},{})", i % W - OX, i / W - OY)).collect();
        println!("  expressway tiles (valley coords): {}", fw.join(" "));
        let shops: Vec<String> = (0..N).filter(|&i| w.tiles[i].building.as_ref().is_some_and(|b| b.kind.is_shop() && b.wide == 0 && !b.abandoned)).map(|i| format!("({},{})", i % W - OX, i / W - OY)).collect();
        println!("  shops (valley coords): {}", shops.join(" "));
    }
    if std::env::var("CENSUS").is_ok() {
        // What the town is made of at the end, and what room it has left.
        let mut kinds: std::collections::BTreeMap<String, (u32, u32, u32)> = Default::default();
        for t in &w.tiles {
            if let Some(b) = &t.building
                && !b.abandoned
            {
                let e = kinds.entry(format!("{:?}", b.kind)).or_default();
                e.0 += 1;
                e.1 += b.cap as u32;
                e.2 += b.occ as u32;
            }
        }
        for (k, (n, cap, occ)) in &kinds {
            println!("  census {k:10} {n:4} buildings, room for {cap:5}, living/working {occ:5}");
        }
        let mut jam = [[0u32; 2]; 3];
        for t in &w.tiles {
            if t.kind.is_road() && t.connected {
                let k = if t.freeway > 0 { 2 } else if t.wide { 1 } else { 0 };
                jam[k][0] += 1;
                if t.congestion_factor() > 2.0 {
                    jam[k][1] += 1;
                }
            }
        }
        println!("  census roads over x2: streets {}/{}, wide {}/{}, expressway {}/{}", jam[0][1], jam[0][0], jam[1][1], jam[1][0], jam[2][1], jam[2][0]);
        let mut lvh = [0u32; 6];
        for t in &w.tiles {
            if matches!(t.kind, Kind::Lot(_)) {
                lvh[((t.land_value / 0.2) as usize).min(5)] += 1;
            }
        }
        println!("  census land value of lots (0.2 steps): {lvh:?}");
        let owned = (0..N).filter(|&i| w.owns(i)).count();
        let flat_empty = (0..N).filter(|&i| w.owns(i) && w.tiles[i].kind == Kind::Empty && w.slope(i) <= 0.35).count();
        let lots = (0..N).filter(|&i| matches!(w.tiles[i].kind, Kind::Lot(_))).count();
        let roads = (0..N).filter(|&i| w.tiles[i].kind.is_road()).count();
        let water = (0..N).filter(|&i| w.owns(i) && w.tiles[i].kind == Kind::Water).count();
        println!("  census land: owned {owned} tiles ({} parcels bought), lots {lots}, roads {roads}, water {water}, flat empty owned {flat_empty}", w.land_bought);
        println!("  census people {} housing {} vacancy {:.1}% waiting for homes {:.0} jobs {} jobless {:.1}% demand {:?}",
            w.population(), w.stats.housing, w.stats.vacancy * 100.0, w.housing_demand, w.stats.jobs, w.stats.unemployment * 100.0, w.demand());
        let yrs: Vec<_> = w.history.iter().rev().take(120).collect();
        println!("  census last 10 years: arrivals {} departures {} (a year: {:.0} / {:.0})",
            yrs.iter().map(|h| h.arrivals).sum::<u32>(), yrs.iter().map(|h| h.departures).sum::<u32>(),
            yrs.iter().map(|h| h.arrivals).sum::<u32>() as f32 / 10.0, yrs.iter().map(|h| h.departures).sum::<u32>() as f32 / 10.0);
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

#[derive(Default)]
struct Steward {
    /// Months in a row the tram lines have cost more than twice their fares.
    trams_losing: u32,
    /// When the last expressway went up.
    expressway_at: Option<u32>,
    /// When land was last bought, and whether a street has reached into it since.
    bought: Option<u32>,
    street_since_buy: bool,
}

fn steward_mayor(w: &mut World, st: &mut Steward) {
    let l = w.ledger();
    let income = l.income().max(1.0);
    let trend = w.trend();
    // Taxes: up when the money will run out within four years, down when
    // there's a healthy surplus and a cushion.
    if w.month % 6 == 0 {
        let broke_soon = w.months_to_broke().is_some_and(|m| m < 48.0);
        if broke_soon && w.tax_pct() < 16.0 {
            w.adjust_tax(1.0);
        } else if trend > 0.08 * income && w.money > 15000.0 && w.tax_pct() > 9.0 {
            w.adjust_tax(-1.0);
        } else if w.year() >= 1950 && trend > 0.0 && w.money > 30000.0 && w.tax_pct() > MIN_TAX_PCT {
            // Money piling up: hand it back, which draws more people in.
            w.adjust_tax(-1.0);
        }
    }
    // A crisis: trim services first; borrow only while repayments stay
    // small next to income, never to paper over a deficit that won't close.
    if w.money < 1500.0 && trend < 0.0 {
        if w.service_budget > 0.76 {
            w.adjust_service_budget(-1);
        }
        if l.bonds < 0.08 * income && w.bond_refused().is_none() {
            w.issue_bond();
            println!("  {} borrowed $5,000", w.date_string());
        }
    }
    if w.money > 10000.0 && trend > 0.0 && w.service_budget < 1.0 {
        w.adjust_service_budget(1);
    }
    if w.money > 20000.0 && w.debt() > 0.0 {
        w.repay_bond();
    }
    // Tram lines: once cars have taken the riders and the lines cost more
    // than twice their fares for a year, take up the track that doesn't
    // pay its way (a tile pays at about 150 riders).
    if w.year() >= 1925 && l.tramways > 2.0 * l.fares + 10.0 {
        st.trams_losing += 1;
    } else {
        st.trams_losing = 0;
    }
    if st.trams_losing >= 12 {
        st.trams_losing = 0;
        let dead: Vec<usize> = (0..N).filter(|&i| w.tiles[i].streetcar && w.tiles[i].kind == Kind::Road && w.tiles[i].riders < 120.0).collect();
        if !dead.is_empty() {
            let p = w.apply(Tool::RemoveRail, &dead);
            println!("  {} took up {} tiles of tram track that didn't pay: ${:.0}", w.date_string(), p.ops.len(), p.cost);
        }
    }
    if w.month % 3 == 0 {
        steward_grow(w, st);
    }
    if w.month % 6 == 3 && w.era2() {
        steward_unjam(w);
        if std::env::var("NO_EXPRESSWAY").is_err() {
            steward_expressway(w, st);
        }
    }
}

/// In the motor age: widen the streets that jam, a run at a time, busiest
/// first, while the money lasts (keeping a reserve).
fn steward_unjam(w: &mut World) {
    const RESERVE: f64 = 6000.0;
    let jammed = |w: &World, i: usize| matches!(w.tiles[i].kind, Kind::Road | Kind::Crossing) && !w.tiles[i].wide && w.tiles[i].congestion_factor() > 3.0;
    let mut worst: Vec<usize> = (0..N).filter(|&i| jammed(w, i)).collect();
    worst.sort_by(|&a, &b| w.tiles[b].vol.total_cmp(&w.tiles[a].vol));
    let mut done = 0;
    for i in worst {
        if done >= 2 || w.money < RESERVE + 2000.0 {
            break;
        }
        if !jammed(w, i) {
            continue; // widened as part of an earlier run
        }
        // The run of narrow street through i, along whichever way the street goes.
        let (x, y) = (i % W, i / W);
        let horiz = (x > 0 && w.tiles[i - 1].kind.is_road()) || (x + 1 < W && w.tiles[i + 1].kind.is_road());
        let step = |k: i32| if horiz { (x as i32 + k, y as i32) } else { (x as i32, y as i32 + k) };
        let ok = |w: &World, (a, b): (i32, i32)| {
            a >= 0 && b >= 0 && (a as usize) < W && (b as usize) < H && {
                let j = at_raw(a, b);
                matches!(w.tiles[j].kind, Kind::Road | Kind::Crossing) && !w.tiles[j].wide && w.tiles[j].congestion_factor() > 1.3
            }
        };
        let mut run = vec![i];
        for dir in [-1i32, 1] {
            let mut k = dir;
            // Only the jammed tile itself: widening whole runs takes the
            // frontage of a street of homes (until Dec 2026 an offset bug
            // made every run one tile, and the strategy is tuned to that).
            while run.len() < 1 && ok(w, step(k)) {
                let (a, b) = step(k);
                run.push(at_raw(a, b));
                k += dir;
            }
        }
        let p = w.plan(Tool::Widen, &run);
        // Not through a neighbourhood: a few families at most per run.
        if p.ops.is_empty() || w.money - p.cost < RESERVE || p.displaced > 2 * run.len() as u32 {
            continue;
        }
        let p = w.apply(Tool::Widen, &run);
        println!("  {} widened {} jammed tiles: ${:.0}, displaced {}", w.date_string(), run.len(), p.cost, p.displaced);
        done += 1;
    }
}

/// From 1956: once in two years at most, carry the worst-jammed straight
/// road on an expressway (8 to 21 tiles), when the town can afford it.
fn steward_expressway(w: &mut World, st: &mut Steward) {
    const RESERVE: f64 = 10_000.0;
    if w.year() < FREEWAY_YEAR || st.expressway_at.is_some_and(|m| w.month < m + 24) || w.money < RESERVE + 5000.0 {
        return;
    }
    let mut worst: Vec<usize> = (0..N)
        .filter(|&i| matches!(w.tiles[i].kind, Kind::Road | Kind::Crossing) && w.tiles[i].freeway == 0 && w.tiles[i].congestion_factor() > 4.0)
        .collect();
    worst.sort_by(|&a, &b| w.tiles[b].vol.total_cmp(&w.tiles[a].vol));
    for i in worst.into_iter().take(10) {
        let (x, y) = ((i % W) as i32, (i / W) as i32);
        for horiz in [true, false] {
            let step = |k: i32| if horiz { (x + k, y) } else { (x, y + k) };
            let road = |(a, b): (i32, i32)| {
                a >= 0 && b >= 0 && (a as usize) < W && (b as usize) < H && {
                    let t = &w.tiles[at_raw(a, b)];
                    matches!(t.kind, Kind::Road | Kind::Crossing) && t.freeway == 0 && w.owns(at_raw(a, b))
                }
            };
            let (mut lo, mut hi) = (0i32, 0i32);
            while lo > -10 && road(step(lo - 1)) {
                lo -= 1;
            }
            while hi < 10 && road(step(hi + 1)) {
                hi += 1;
            }
            if hi - lo + 1 < 8 {
                continue;
            }
            let run: Vec<usize> = (lo..=hi).map(|k| {
                let (a, b) = step(k);
                at_raw(a, b)
            }).collect();
            let p = w.plan(Tool::Expressway, &run);
            if p.ops.is_empty() || w.money - p.cost < RESERVE {
                continue;
            }
            let p = w.apply(Tool::Expressway, &run);
            println!("  {} built an expressway of {} tiles: ${:.0}", w.date_string(), run.len(), p.cost);
            st.expressway_at = Some(w.month);
            return;
        }
    }
}

/// Keep a few empty zoned lots of each kind ready (homes when they fill,
/// mills when people want work, shops), laying streets into empty land
/// and buying land when the frontage runs out.
fn steward_grow(w: &mut World, st: &mut Steward) {
    if w.money < 3000.0 {
        return;
    }
    // Lots that can grow: zoned, empty and reached by the town's streets.
    let empty_lots = |w: &World, z: Zone| (0..N).filter(|&i| w.tiles[i].kind == Kind::Lot(z) && !w.built(i) && w.tiles[i].connected).count();
    let want = [
        (Zone::Res, if w.stats.vacancy < 0.08 { 8usize } else { 0 }),
        (Zone::Ind, if w.stats.unemployment > 0.06 || w.stats.jobs < w.stats.pop / 2 { 4 } else { 0 }),
        (Zone::Com, 2),
    ];
    // Middle of the built town: new lots go as close to it as they can.
    let built: Vec<usize> = (0..N).filter(|&i| w.tiles[i].building.is_some()).collect();
    if built.is_empty() {
        return;
    }
    let (cx, cy) = (built.iter().map(|i| i % W).sum::<usize>() / built.len(), built.iter().map(|i| i / W).sum::<usize>() / built.len());
    let dist = |i: usize| (i % W).abs_diff(cx) + (i / W).abs_diff(cy);
    // The tile straight on from a street's end is kept clear, so the
    // street can be carried on into new land later.
    let road_end = |w: &World, i: usize| {
        let (x, y) = ((i % W) as i32, (i / W) as i32);
        [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| {
            let (a, b) = (x + dx, y + dy);
            let (c, d) = (x + 2 * dx, y + 2 * dy);
            a >= 0 && b >= 0 && c >= 0 && d >= 0 && (c as usize) < W && (d as usize) < H
                && w.tiles[at_raw(a, b)].kind.is_road()
                && w.tiles[at_raw(c, d)].kind.is_road()
        })
    };
    let mut front: Vec<usize> = (0..N)
        .filter(|&i| w.tiles[i].kind == Kind::Empty && w.owns(i) && w.slope(i) <= 0.35 && !w.tiles[i].levee)
        .filter(|&i| era_shift::sim::traffic::neighbors(i).any(|j| w.tiles[j].kind == Kind::Road && w.tiles[j].connected))
        .filter(|&i| !road_end(w, i))
        .collect();
    front.sort_by_key(|&i| dist(i));
    let mut zoned = 0;
    for (z, n) in want {
        let short = n.saturating_sub(empty_lots(w, z));
        let mut k = 0;
        let mut used = Vec::new();
        for &i in &front {
            if k >= short || w.money < 2500.0 {
                break;
            }
            // Mills away from homes where there's a choice: the far half of the frontage.
            if !w.apply(Tool::Zone(z), &[i]).ops.is_empty() {
                k += 1;
                used.push(i);
            }
        }
        front.retain(|i| !used.contains(i));
        zoned += k;
    }
    if zoned > 0 && w.month % 24 == 0 {
        println!("  {} zoned {zoned} lots", w.date_string());
    }
    if front.len() >= 8 || w.money < 5000.0 {
        return;
    }
    // New streets: from a connected road, straight on into empty land,
    // with room for lots on both sides (not hugging another street).
    let free = |w: &World, j: usize| w.tiles[j].kind == Kind::Empty && w.owns(j) && w.slope(j) <= 0.35 && !w.tiles[j].levee;
    let mut starts: Vec<usize> = (0..N).filter(|&i| w.tiles[i].kind == Kind::Road && w.tiles[i].connected).collect();
    starts.sort_by_key(|&i| dist(i));
    for i in starts {
        for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let line: Vec<usize> = (1..=10)
                .map(|k| ((i % W) as i32 + dx * k, (i / W) as i32 + dy * k))
                .take_while(|&(x, y)| x >= 1 && y >= 1 && (x as usize) < W - 1 && (y as usize) < H - 1)
                .map(|(x, y)| at_raw(x, y))
                .enumerate()
                .take_while(|&(k, j)| {
                    let (x, y) = (j % W, j / W);
                    let side = if dx != 0 { [j - W, j + W] } else { [j - 1, j + 1] };
                    let _ = (x, y);
                    free(w, j) && (k == 0 || side.iter().all(|&s| !w.tiles[s].kind.is_road() && !w.tiles[s].kind.is_rail()))
                })
                .map(|(_, j)| j)
                .collect();
            if line.len() >= 6 {
                let p = w.apply(Tool::Road, &line);
                if !p.ops.is_empty() {
                    println!("  {} laid a street of {} tiles: ${:.0}", w.date_string(), line.len(), p.cost);
                    st.street_since_buy = true;
                    return;
                }
            }
        }
    }
    // No room left: buy the parcel the county will sell nearest the town,
    // at most once in five years and only once the last one has a street.
    use era_shift::sim::land;
    let waited = st.bought.is_none_or(|m| w.month >= m + 60 && st.street_since_buy);
    if waited && w.money > 9000.0 {
        let best = (0..land::PW * land::PH)
            .filter(|&p| w.land_refused(p).is_none())
            .map(|p| (p, land::parcel_tiles(p).nth(8 * land::PARCEL + 8).unwrap()))
            .min_by_key(|&(_, i)| dist(i));
        if let Some((_, i)) = best {
            let plan = w.plan(Tool::BuyLand, &[i]);
            if !plan.ops.is_empty() && w.money - plan.cost > 6000.0 {
                let c = w.apply(Tool::BuyLand, &[i]).cost;
                println!("  {} bought land: ${c:.0}", w.date_string());
                st.bought = Some(w.month);
                st.street_since_buy = false;
            }
        }
    }
}

fn at_raw(x: i32, y: i32) -> usize {
    y as usize * W + x as usize
}
