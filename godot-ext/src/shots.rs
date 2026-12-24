//! Laying out a town from the command line, for screenshots and tests:
//! --ways, --zone, --zone-area, --parking, --parks, --plants, --lay-sewers, --lay-levees,
//! --trams, --services (--staff), --berths N, --grow (with --keep-up, --later, --accept-offers),
//! --river-flood, --ignite, --burnout, --save-free, --month, --own-all, --condition,
//! --year. Coordinates are in valley units (from the corner of the valley).

use super::*;

impl EraCity {
    pub(crate) fn setup_free(&mut self, mut map: Game, args: &[String]) -> Game {
        let [ox, oy] = map.map.valley().0;
        let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
        // --ways "way:x0,z0[,bx,bz],x1,z1[,r];...": build ways (valley
        // coordinates; r: raised), with money enough, for screenshots.
        // Shot towns are laid out over the whole map.
        if arg("--ways").is_some() || args.iter().any(|a| a == "--own-all") {
            map.own_all();
        }
        if let Some(spec) = arg("--ways") {
            map.money = map.money.max(1e6);
            if let Some(y) = arg("--year").and_then(|y| y.parse::<i32>().ok()) {
                map.year_set(y);
            }
            for part in spec.split(';') {
                let Some((w, rest)) = part.split_once(':') else { continue };
                let way = era_world::net::Way::ALL.into_iter().find(|x| x.name().to_lowercase().starts_with(&w.to_lowercase())).unwrap_or(era_world::net::Way::Street);
                let mut v: Vec<&str> = rest.split(',').collect();
                let raised = v.last() == Some(&"r");
                if raised {
                    v.pop();
                }
                let n: Vec<f32> = v.iter().filter_map(|x| x.trim().parse().ok()).collect();
                let pt = |k: usize| [n[k] + ox, n[k + 1] + oy];
                let b = match n.len() {
                    4 => era_world::geom::straight(pt(0), pt(2)),
                    6 => era_world::geom::bent(pt(0), pt(2), pt(4)),
                    _ => continue,
                };
                let p = map.build_way(&b, way, raised);
                godot_print!("[free] {} {:?}: ${:.0} {:?}", way.name(), n, p.cost, p.problem);
            }
        }
        // --zone "homes:x,z;shops:x,z": zone the whole street side of the
        // plot at each point; --grow N: then let N months pass.
        if let Some(spec) = arg("--zone") {
            for part in spec.split(';') {
                let Some((z, rest)) = part.split_once(':') else { continue };
                let zone = era_world::plots::Zone::ALL.into_iter().find(|x| x.name().to_lowercase().starts_with(&z.to_lowercase()));
                let n: Vec<f32> = rest.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if n.len() != 2 {
                    continue;
                }
                let at = [n[0] + ox, n[1] + oy];
                match map.plot_at(at) {
                    Some(k) => {
                        let (c, cost) = map.zone_side(k, zone);
                        godot_print!("[free] zoned {c} plots {:?} at {n:?}: ${cost:.0}", zone);
                    }
                    None => godot_print!("[free] no plot at {n:?}"),
                }
            }
        }
        // --zone-area "homes:x0,z0,x1,z1;...": zone every plot whose
        // centre lies in the rectangle (valley coordinates).
        if let Some(spec) = arg("--zone-area") {
            for part in spec.split(';') {
                let Some((z, rest)) = part.split_once(':') else { continue };
                let zone = era_world::plots::Zone::ALL.into_iter().find(|x| x.name().to_lowercase().starts_with(&z.to_lowercase()));
                let n: Vec<f32> = rest.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if n.len() != 4 {
                    continue;
                }
                let (x0, x1) = (n[0].min(n[2]) + ox, n[0].max(n[2]) + ox);
                let (z0, z1) = (n[1].min(n[3]) + oy, n[1].max(n[3]) + oy);
                let ks: Vec<usize> = (0..map.plots.len()).filter(|&k| {
                    let c = map.plots[k].centre;
                    c[0] >= x0 && c[0] <= x1 && c[1] >= z0 && c[1] <= z1
                }).collect();
                let done = ks.into_iter().filter(|&k| map.zone_plot(k, zone).is_some()).count();
                godot_print!("[free] zoned {done} plots {:?} in {n:?}", zone);
            }
        }
        // --parking "x,z;x,z": parking lots on the plots at each point
        // (shots may lay them before the motor age).
        if let Some(spec) = arg("--parking") {
            let y = map.week;
            map.week = map.week.max((era_world::era::SHIFT_YEAR - era_world::game::START_YEAR) as u32 * era_world::calendar::WEEKS);
            let mut laid = 0;
            for part in spec.split(';') {
                let n: Vec<f32> = part.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if n.len() == 2
                    && let Some(k) = map.plot_at([n[0] + ox, n[1] + oy])
                    && map.make_parking(k).is_ok()
                {
                    laid += 1;
                }
            }
            map.week = y;
            godot_print!("[free] laid {laid} parking lots");
        }
        // --condition "x,z,r,cond[,value]": every building within r of
        // (x, z) in that condition (and on land of that value, all let),
        // to show a street run down or spruced up.
        if let Some(spec) = arg("--condition") {
            for part in spec.split(';') {
                let n: Vec<f32> = part.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if n.len() < 4 {
                    continue;
                }
                let at = [n[0] + ox, n[1] + oy];
                let mut k = 0;
                for p in map.plots.iter_mut().filter(|p| era_world::geom::dist(p.centre, at) <= n[2]) {
                    if let Some(b) = p.building.as_mut() {
                        b.condition = n[3];
                        b.abandoned = n[3] <= 0.0;
                        if !b.abandoned {
                            b.occ = b.cap;
                        }
                        if let Some(&v) = n.get(4) {
                            p.st.land_value = v;
                        }
                        k += 1;
                    }
                }
                godot_print!("[free] {k} buildings in condition {}", n[3]);
            }
        }
        // --parks "x,z;x,z": parks on the plots at each point.
        if let Some(spec) = arg("--parks") {
            let mut laid = 0;
            for part in spec.split(';') {
                let n: Vec<f32> = part.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if n.len() == 2
                    && let Some(k) = map.plot_at([n[0] + ox, n[1] + oy])
                    && map.make_green(k).is_ok()
                {
                    laid += 1;
                }
            }
            godot_print!("[free] laid {laid} park plots");
        }
        // --plants "kind,x,z;...": power plants of each kind (0 coal ..
        // 5 wind and solar) beside the road at each point, staffed, the
        // grid worked out.
        if let Some(spec) = arg("--plants") {
            let mut laid = 0;
            for part in spec.split(';') {
                let n: Vec<f32> = part.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if n.len() == 3 {
                    let kind = n[0] as u8;
                    let (y, money) = (map.week, map.money);
                    map.week = map.week.max((era_world::power::PLANTS[kind as usize].year - 1885) as u32 * era_world::calendar::WEEKS);
                    map.money = 1e9;
                    // The nearest spot it can go to the point given.
                    let c = [n[1] + ox, n[2] + oy];
                    let near = (0..40).flat_map(|r| (0..(r * 3).max(1)).map(move |a| (r, a))).map(|(r, a)| {
                        let t = a as f32 / (r * 3).max(1) as f32 * std::f32::consts::TAU;
                        [c[0] + 0.4 * r as f32 * t.cos(), c[1] + 0.4 * r as f32 * t.sin()]
                    });
                    let at = near.into_iter().find(|&p| era_world::services::place_as(&map, era_world::services::Service::Power, kind, p).is_ok());
                    match at.map(|p| (p, map.build_plant(kind, p))) {
                        Some((p, Ok(_))) => {
                            laid += 1;
                            godot_print!("[free] plant {kind} at {:.1},{:.1}", p[0] - ox, p[1] - oy);
                        }
                        Some((_, Err(why))) => godot_print!("[free] plant {part}: {why}"),
                        None => godot_print!("[free] plant {part}: nowhere near"),
                    }
                    (map.week, map.money) = (y, money);
                }
            }
            godot_print!("[free] laid {laid} power plants");
        }
        // --lay-sewers "x,z;..": sewers under the road at each point;
        // --lay-levees "x0,z0,x1,z1;..": levees.
        if let Some(spec) = arg("--lay-sewers") {
            let n = spec.split(';').filter(|part| {
                let n: Vec<f32> = part.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                n.len() == 2 && map.lay_sewer([n[0] + ox, n[1] + oy]).is_ok()
            }).count();
            godot_print!("[free] laid sewers under {n} stretches");
        }
        if let Some(spec) = arg("--lay-levees") {
            for part in spec.split(';') {
                let n: Vec<f32> = part.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if n.len() == 4 {
                    let r = map.build_levee([n[0] + ox, n[1] + oy], [n[2] + ox, n[3] + oy]);
                    godot_print!("[free] levee {n:?}: {r:?}");
                }
            }
        }
        // --trams "x,z;x,z": lay streetcar track on the road at each
        // point.
        if let Some(spec) = arg("--trams") {
            let mut laid = 0;
            for part in spec.split(';') {
                let n: Vec<f32> = part.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if n.len() == 2 && map.toggle_tram([n[0] + ox, n[1] + oy]).is_ok() {
                    laid += 1;
                }
            }
            godot_print!("[free] laid streetcar track on {laid} stretches");
        }
        // --buses "x,z;x,z": start a bus line on the road at each point.
        if let Some(spec) = arg("--buses") {
            let mut laid = 0;
            for part in spec.split(';') {
                let n: Vec<f32> = part.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if n.len() == 2 {
                    let pt = [n[0] + ox, n[1] + oy];
                    let _ = map.pave(pt);
                    if map.toggle_bus(pt).is_ok() {
                        laid += 1;
                    }
                }
            }
            godot_print!("[free] started bus lines on {laid} stretches");
        }
        // --services "school:x,z;park:x,z": build services beside the
        // road nearest each point (police@2: in the large size).
        if let Some(spec) = arg("--services") {
            for part in spec.split(';') {
                let Some((k, rest)) = part.split_once(':') else { continue };
                let (k, size) = k.split_once('@').map_or((k, 0), |(k, s)| (k, s.parse().unwrap_or(0)));
                let Some(kind) = era_world::services::Service::ALL.into_iter().chain(era_world::civic::LANDMARKS).chain(era_world::parks::PARK_KINDS).find(|x| x.name().to_lowercase().replace(' ', "") == k.to_lowercase() || x.name().to_lowercase().split(' ').any(|w| w.starts_with(&k.to_lowercase()))) else { continue };
                let n: Vec<f32> = rest.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                // citypark:x0,z0,x1,z1: dragged out from beside a road.
                if era_world::parks::is_area(kind) && n.len() == 4 {
                    let r = map.build_area(kind, [n[0] + ox, n[1] + oy], [n[2] + ox, n[3] + oy]).map(|p| p.text());
                    godot_print!("[free] {} at {n:?}: {r:?}", kind.name());
                    continue;
                }
                if n.len() == 2 {
                    // (Shots may place what the date hasn't unlocked yet.)
                    let (y, fire, college) = (map.week, map.town.fire_unlocked, map.town.college_unlocked);
                    map.week = map.week.max(15 * era_world::calendar::WEEKS);
                    map.town.fire_unlocked = true;
                    map.town.college_unlocked = true;
                    let at = [n[0] + ox, n[1] + oy];
                    // A historic district: the plots within 4.5 units painted in.
                    if kind == era_world::services::Service::HistoricDistrict {
                        map.year_set(map.year().max(era_world::civic::HISTORIC_YEAR));
                        let ks: Vec<usize> = (0..map.plots.len()).filter(|&k| era_world::geom::dist(map.plots[k].centre, at) <= 4.5).collect();
                        let n = ks.into_iter().filter(|&k| map.paint_historic(k, true).is_ok()).count();
                        (map.week, map.town.fire_unlocked, map.town.college_unlocked) = (y, fire, college);
                        godot_print!("[free] historic district at {at:?}: {n} plots");
                        continue;
                    }
                    let mut r = map.build_sized(kind, size, at);
                    // A landmark of other years: built in one of its own.
                    for yr in [1920, 1950, 1960] {
                        if r.is_err() && kind.is_landmark() && map.landmark_locked(kind).is_some() {
                            map.year_set(yr);
                            r = map.build_service(kind, at);
                        }
                    }
                    (map.week, map.town.fire_unlocked, map.town.college_unlocked) = (y, fire, college);
                    godot_print!("[free] {} at {n:?}: {r:?}", kind.name());
                }
            }
            // What the date does to them (a sanatorium after 1950 is the
            // hospital; the fair and the drive-in are gone in their years).
            map.civic_week();
        }
        // --expand "x,z;x,z": the services standing there expanded to
        // their next size where they stand (a point twice: twice).
        if let Some(spec) = arg("--expand") {
            for part in spec.split(';') {
                let n: Vec<f32> = part.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if n.len() == 2 {
                    let r = map.expand_at([n[0] + ox, n[1] + oy]).map(|e| (e.site.name(), e.cost, e.clears.text()));
                    godot_print!("[free] expanding at {n:?}: {r:?}");
                }
            }
        }
        if let Some(months) = arg("--grow").and_then(|m| m.parse::<u32>().ok()) {
            // --keep-up Y: from year Y, pave every street with the best
            // surface and refit the services each January, as a careful
            // player would (paid for).
            let keep_up = arg("--keep-up").and_then(|y| y.parse::<i32>().ok());
            // --later "Y:kind:x,z;..": place a service once year Y comes.
            let mut later: Vec<(i32, era_world::services::Service, era_world::geom::P)> = arg("--later")
                .map(|spec| {
                    spec.split(';')
                        .filter_map(|part| {
                            let mut it = part.splitn(3, ':');
                            let y: i32 = it.next()?.trim().parse().ok()?;
                            let k = it.next()?.to_lowercase();
                            let kind = era_world::services::Service::ALL.into_iter().chain(era_world::civic::LANDMARKS).find(|x| x.name().to_lowercase().replace(' ', "") == k || x.name().to_lowercase().split(' ').any(|w| w.starts_with(&k)))?;
                            let n: Vec<f32> = it.next()?.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                            (n.len() == 2).then(|| (y, kind, [n[0] + ox, n[1] + oy]))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let accept = std::env::args().any(|a| a == "--accept-offers");
            for _ in 0..months {
                if accept && map.offers.open.is_some() {
                    map.accept_offer();
                    godot_print!("[free] {}", map.log.last().cloned().unwrap_or_default());
                }
                later.retain(|&(y, kind, p)| {
                    if map.year() < y {
                        return true;
                    }
                    if kind == era_world::services::Service::HistoricDistrict {
                        let ks: Vec<usize> = (0..map.plots.len()).filter(|&k| era_world::geom::dist(map.plots[k].centre, p) <= 3.0).collect();
                        let n = ks.into_iter().filter(|&k| map.paint_historic(k, true).is_ok()).count();
                        godot_print!("[free] historic district in {}: {n} plots", map.year());
                        return false;
                    }
                    let r = map.build_service(kind, p);
                    godot_print!("[free] {} in {}: {r:?}", kind.name(), map.year());
                    false
                });
                if let Some(ky) = keep_up
                    && map.year() >= ky
                    && map.new_year()
                {
                    let want = era_world::modern::surface_in(map.year());
                    let fix: Vec<era_world::geom::P> = (0..map.net.segs.len())
                        .filter(|&s| map.net.segs[s].way.is_road() && !map.net.segs[s].county && map.net.segs[s].surface() < want)
                        .map(|s| era_world::geom::eval(&map.net.bez(s), 0.5))
                        .collect();
                    for p in fix {
                        let _ = map.pave(p);
                    }
                    for k in 0..map.services.len() {
                        let _ = map.modernise(k);
                    }
                }
                self.free_last_month = Some(map.week_tick());
            }
            let (h, j) = map.census();
            let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
            for b in map.plots.iter().filter_map(|p| p.building) {
                *kinds.entry(format!("{} {}", b.name(), b.level)).or_default() += 1;
            }
            godot_print!("[free] grew to {}: {} buildings, {h} people, {j} jobs, ${:.0}; {:?}", map.year(), map.plots.iter().filter(|p| p.building.is_some()).count(), map.money, kinds);
            godot_print!("[free] trips: {} walk, {} streetcar, {} car", map.town.stats.walk_trips, map.town.stats.transit_trips, map.town.stats.car_trips);
            let (w, sw) = map.water_shares();
            godot_print!("[free] water {:.0}%, sewers {:.0}%; floods {}, epidemics {} ({} waterborne)", w * 100.0, sw * 100.0, map.utilities.floods_total, map.utilities.epidemics_total, map.utilities.epidemics_water);
            godot_print!("[free] fires {} (burned out {}), crime {:.1}%; news: {:?}", map.town.fires_total, map.town.burned_total, map.town.stats.crime * 100.0, map.log.iter().rev().take(4).collect::<Vec<_>>());
        }
        // --ignite "x,z;...": set the buildings there alight (shown in
        // their second month); --burnout "x,z;...": let a fire there
        // run its course.
        // --river-flood: a great flood now (after growing).
        if args.iter().any(|a| a == "--river-flood") {
            let mut r = 0.37f32;
            map.flood_now(true, &mut || {
                r = (r * 9.7 + 0.13).fract();
                r
            });
            godot_print!("[free] flood: {:?}", map.log.last());
        }
        // --berths N: the ports grown by N berths and warehouses (the plots
        // across from them made mills, and each offer taken).
        if let Some(n) = arg("--berths").and_then(|n| n.parse::<u32>().ok()) {
            use era_world::plots::{BKind, Building, Zone};
            // (Across the street, to leave the shore clear.)
            let ports: Vec<_> = map.services.iter().filter(|s| s.kind == era_world::services::Service::Port).map(|s| (s.centre(), s.face)).collect();
            for p in map.plots.iter_mut().filter(|p| ports.iter().any(|&(c, f)| era_world::geom::dist(p.centre, c) < 12.0 && era_world::geom::dot(p.face, f) < 0.0)).take(24) {
                let mut b = Building::new(BKind::Mill, 0);
                (b.cap, b.occ) = (80, 80);
                (p.building, p.zone) = (Some(b), Some(Zone::Ind));
            }
            for _ in 0..n {
                for s in map.services.iter_mut() {
                    s.staff = s.staff_needed();
                }
                map.week += 60;
                map.offers.open = map.growth_offer_now();
                map.accept_offer();
                godot_print!("[free] {}", map.log.last().cloned().unwrap_or_default());
            }
        }
        // Staff services before igniting so fire stations & police stations can
        // dispatch immediately in staged screenshots.
        let staff_all = args.iter().any(|a| a == "--staff");
        if arg("--plants").is_some() || staff_all {
            use era_world::services::Service;
            for s in map.services.iter_mut() {
                if staff_all || matches!(s.kind, Service::Power | Service::Airport | Service::Airfield) {
                    s.staff = s.staff_needed();
                }
            }
            map.refresh_power();
            map.air_week();
        }
        for (flag, whole) in [("--ignite", false), ("--burnout", true)] {
            let Some(spec) = arg(flag) else { continue };
            for part in spec.split(';') {
                let n: Vec<f32> = part.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                let Some(k) = (n.len() == 2).then(|| map.plot_at([n[0] + ox, n[1] + oy])).flatten() else { continue };
                if whole {
                    let r = map.ignite(k, 7);
                    godot_print!("[free] burned out at {n:?}: {r:?}");
                } else {
                    map.start_fire(k);
                    if let Some(b) = map.plots[k].building.as_mut() {
                        b.fire = 2;
                    }
                    godot_print!("[free] alight at {n:?}: {:?}", map.plots[k].building.map(|b| b.kind));
                }
            }
        }
        if let Some(path) = arg("--save-free") {
            match std::fs::write(&path, map.encode()) {
                Ok(()) => godot_print!("[free] saved to {path}"),
                Err(e) => godot_print!("[free] --save-free {path}: {e}"),
            }
        }
        // --set-year Y: move a loaded town's calendar to January of Y.
        if let Some(y) = arg("--set-year").and_then(|s| s.parse::<i32>().ok()) {
            map.year_set(y);
        }
        if let Some(m) = arg("--month").and_then(|s| s.parse::<u32>().ok()) {
            map.date_set(map.year(), m.clamp(1, 12) - 1);
        }
        if map.map.rail.len() >= 2 && map.map.road.len() >= 2 {
            let r_end = *map.map.road.last().unwrap();
            let rl_end = *map.map.rail.last().unwrap();
            godot_print!("[free] seed {} ({}): {:?}; rail {:?}..{:?}, road ends at {:.1},{:.1} (valley)", map.map.seed, map.map.summary.kind.name(), map.map.summary, map.map.rail[0], rl_end, r_end[0] - ox, r_end[1] - oy);
        }
        map
    }
}
