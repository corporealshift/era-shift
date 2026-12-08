use super::*;

fn rect(x0: usize, y0: usize, x1: usize, y1: usize) -> Vec<usize> {
    let mut v = Vec::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            v.push(at(x, y));
        }
    }
    v
}

#[test]
fn bpr_rises_with_volume() {
    let a = traffic::congestion_factor(0.0, 25.0);
    let b = traffic::congestion_factor(25.0, 25.0);
    let c = traffic::congestion_factor(50.0, 25.0);
    assert_eq!(a, 1.0);
    assert!(b > a && c > b, "{a} {b} {c}");
    assert!(traffic::congestion_factor(50.0, CAP_WIDE) < c);
}

#[test]
fn lots_need_a_connected_road() {
    let mut w = World::new(1);
    w.apply(Tool::Zone(Zone::Res), &[at(5, 33), at(5, 50)]);
    assert!(w.tiles[at(5, 33)].connected, "lot beside the country road");
    assert!(!w.tiles[at(5, 50)].connected, "lot in the fields");
}

#[test]
fn depot_must_touch_rail_and_connects_streets() {
    let mut w = World::new(1);
    assert!(w.apply(Tool::Depot, &[at(30, 20)]).ops.is_empty());
    assert!(!w.apply(Tool::Depot, &[at(30, 25)]).ops.is_empty());
    w.apply(Tool::Road, &rect(30, 18, 30, 24));
    w.apply(Tool::Zone(Zone::Res), &[at(31, 20)]);
    assert!(w.tiles[at(31, 20)].connected, "streets connect via the depot");
}

#[test]
fn road_over_rail_is_a_crossing() {
    let mut w = World::new(1);
    w.apply(Tool::Road, &rect(20, 25, 20, 27));
    assert_eq!(w.tiles[at(20, 26)].kind, Kind::Crossing);
}

#[test]
fn rail_era_town_grows_and_works() {
    let mut w = World::new(7);
    demo_town(&mut w);
    for _ in 0..12 * 15 {
        w.tick();
    }
    assert!(w.collapsed.is_none(), "{:?}", w.collapsed);
    let s = &w.stats;
    assert!(s.pop > 300, "pop {}", s.pop);
    assert!(s.employed as f32 > s.pop as f32 * 0.6, "employed {} of {}", s.employed, s.pop);
    assert_eq!(s.car_trips, 0, "no cars before 1915");
    let mills = w.tiles.iter().filter(|t| t.building.as_ref().is_some_and(|b| b.kind == BKind::Mill)).count();
    assert!(mills > 0);
}

#[test]
fn mills_need_rail_before_trucks() {
    let mut w = World::new(3);
    // A street far from any depot, connected only by the country road.
    w.apply(Tool::Road, &rect(14, 34, 30, 34));
    w.apply(Tool::Zone(Zone::Ind), &rect(14, 35, 30, 35));
    w.apply(Tool::Zone(Zone::Res), &rect(14, 33, 30, 33));
    for _ in 0..36 {
        w.tick();
    }
    let mills = w.tiles.iter().filter(|t| t.building.as_ref().is_some_and(|b| b.kind.zone() == Zone::Ind)).count();
    assert_eq!(mills, 0);
}

#[test]
fn bulldozing_homes_displaces_and_costs() {
    let mut w = World::new(5);
    w.apply(Tool::Zone(Zone::Res), &[at(5, 33)]);
    let mut b = Building::new(BKind::Rowhouse);
    b.occ = 10;
    w.tiles[at(5, 33)].building = Some(b);
    let money = w.money;
    let p = w.apply(Tool::Bulldoze, &[at(5, 33)]);
    assert_eq!(p.displaced, 10);
    assert!(w.money < money - 200.0, "compensation is paid");
    assert!(w.tiles[at(5, 33)].building.is_none());
    assert_eq!(w.tiles[at(5, 33)].kind, Kind::Lot(Zone::Res), "zoning survives");
}

#[test]
fn displaced_residents_take_vacancies_first() {
    let mut w = World::new(5);
    w.apply(Tool::Zone(Zone::Res), &[at(5, 33), at(7, 33)]);
    let mut full = Building::new(BKind::Rowhouse);
    full.occ = 10;
    w.tiles[at(5, 33)].building = Some(full);
    w.tiles[at(7, 33)].building = Some(Building::new(BKind::Rowhouse));
    w.tiles[at(7, 33)].desir = 0.5;
    w.apply(Tool::Bulldoze, &[at(5, 33)]);
    assert_eq!(w.tiles[at(7, 33)].building.as_ref().unwrap().occ, 10);
}

#[test]
fn era2_tools_are_locked_until_1915() {
    let mut w = World::new(1);
    assert!(w.plan(Tool::Widen, &[at(5, 34)]).ops.is_empty());
    w.month = (SHIFT_YEAR - START_YEAR) as u32 * 12;
    assert!(!w.plan(Tool::Widen, &[at(5, 34)]).ops.is_empty());
}

#[test]
fn widening_takes_the_cheaper_frontage() {
    let mut w = World::new(1);
    w.month = (SHIFT_YEAR - START_YEAR) as u32 * 12;
    w.apply(Tool::Zone(Zone::Res), &rect(2, 33, 6, 33));
    w.apply(Tool::Zone(Zone::Res), &rect(2, 35, 6, 35));
    for x in 2..=6 {
        let mut b = Building::new(BKind::Tenement);
        b.occ = 30;
        w.tiles[at(x, 33)].building = Some(b);
    }
    let p = w.apply(Tool::Widen, &rect(2, 34, 6, 34));
    assert_eq!(p.displaced, 0, "empty south side is taken");
    for x in 2..=6 {
        assert!(w.tiles[at(x, 34)].wide);
        assert_eq!(w.tiles[at(x, 35)].kind, Kind::Verge);
        assert!(w.tiles[at(x, 33)].building.is_some());
    }
}

#[test]
fn cars_appear_after_the_shift_and_jam_narrow_streets() {
    let mut w = World::new(11);
    demo_town(&mut w);
    w.money = 1e6;
    for _ in 0..12 * 45 {
        w.tick();
        if w.collapsed.is_some() {
            break;
        }
    }
    let worst = w.tiles.iter().filter(|t| t.kind.is_road()).map(|t| t.congestion_factor()).fold(1.0, f32::max);
    let h1910 = w.history.iter().find(|s| s.month == 12 * 25).unwrap();
    let h1925 = w.history.iter().find(|s| s.month == 12 * 40).unwrap();
    assert_eq!(h1910.car_trips, 0);
    assert!(h1925.car_trips > 0, "cars by 1925");
    assert!(worst > 1.2, "some narrow street jams by 1930 (worst x{worst})");
}

#[test]
fn empty_buildings_decay_and_are_abandoned() {
    let mut w = World::new(2);
    w.apply(Tool::Zone(Zone::Res), &[at(10, 50)]); // unreachable: nobody moves in
    w.tiles[at(10, 50)].building = Some(Building::new(BKind::Rowhouse));
    for _ in 0..12 * 20 {
        w.aging();
    }
    let b = w.tiles[at(10, 50)].building.as_ref().unwrap();
    assert!(b.abandoned, "condition {}", b.condition);
}

#[test]
fn crime_grows_in_empty_neglected_buildings_not_full_ones() {
    let mut w = World::new(2);
    w.apply(Tool::Zone(Zone::Res), &[at(2, 33), at(12, 33)]);
    let mut full = Building::new(BKind::Tenement);
    full.occ = 32;
    w.tiles[at(2, 33)].building = Some(full);
    w.tiles[at(2, 33)].employed = 32;
    let mut empty = Building::new(BKind::Tenement);
    empty.condition = 0.3;
    w.tiles[at(12, 33)].building = Some(empty);
    for _ in 0..60 {
        w.update_crime();
    }
    assert!(w.tiles[at(2, 33)].crime_level < 0.05, "{}", w.tiles[at(2, 33)].crime_level);
    assert!(w.tiles[at(12, 33)].crime_level > 0.3, "{}", w.tiles[at(12, 33)].crime_level);
}

/// A street of rowhouses along the country road, all occupied.
fn street(w: &mut World, x0: usize, x1: usize, employed: bool) {
    w.apply(Tool::Zone(Zone::Res), &rect(x0, 33, x1, 33));
    for x in x0..=x1 {
        let mut b = Building::new(BKind::Tenement);
        b.occ = 30;
        w.tiles[at(x, 33)].building = Some(b);
        w.tiles[at(x, 33)].employed = if employed { 30 } else { 0 };
    }
}

/// Run the service + crime part of the month with services fully staffed.
fn services_month(w: &mut World) {
    w.refresh_network();
    w.build_net();
    w.update_workplaces();
    for t in w.tiles.iter_mut() {
        if matches!(t.kind, Kind::Service(_)) {
            t.staff = t.eff_jobs;
        }
    }
    w.compute_services();
    w.update_crime();
}

fn avg_crime(w: &World, x0: usize, x1: usize) -> f32 {
    (x0..=x1).map(|x| w.tiles[at(x, 33)].crime_level).sum::<f32>() / (x1 - x0 + 1) as f32
}

#[test]
fn ports_from_the_start_fire_with_industry_schools_later() {
    let mut w = World::new(1);
    assert!(w.tool_locked(Tool::Service(SKind::Police)).is_none());
    assert!(w.tool_locked(Tool::Service(SKind::Port)).is_none());
    assert!(w.tool_locked(Tool::Service(SKind::College)).is_some(), "college must be earned");
    assert!(w.tool_locked(Tool::Service(SKind::Fire)).is_some());
    assert!(w.tool_locked(Tool::Service(SKind::School)).is_some());
    w.month = (services::SCHOOL_YEAR - START_YEAR) as u32 * 12;
    assert!(w.tool_locked(Tool::Service(SKind::School)).is_none());
    // A fire department forms once the mills employ enough people.
    w.apply(Tool::Zone(Zone::Ind), &rect(2, 35, 5, 35));
    for x in 2..=5 {
        let mut b = Building::new(BKind::Mill);
        b.occ = 40;
        w.tiles[at(x, 35)].building = Some(b);
    }
    let mut st = Stats::default();
    w.fires(&mut st);
    assert!(w.fire_unlocked);
    assert!(w.tool_locked(Tool::Service(SKind::Fire)).is_none());
}

#[test]
fn services_need_a_road_and_cost_upkeep() {
    let mut w = World::new(1);
    assert!(w.apply(Tool::Service(SKind::Police), &[at(5, 40)]).ops.is_empty(), "no road");
    let m = w.money;
    assert!(!w.apply(Tool::Service(SKind::Police), &[at(5, 35)]).ops.is_empty());
    assert_eq!(w.money, m - SKind::Police.build_cost());
    let mut st = Stats::default();
    w.budget(&mut st);
    assert_eq!(st.service_upkeep, SKind::Police.upkeep());
    // Unstaffed: no coverage.
    street(&mut w, 2, 8, true);
    w.refresh_network();
    w.build_net();
    w.update_workplaces();
    w.compute_services();
    assert_eq!(w.tiles[at(5, 33)].police, 0.0);
    services_month(&mut w);
    assert!(w.tiles[at(5, 33)].police > 0.5);
}

#[test]
fn police_hold_crime_down_where_they_reach() {
    let mut w = World::new(3);
    w.apply(Tool::Road, &rect(14, 34, 60, 34));
    street(&mut w, 2, 8, false); // unemployed: crime pressure
    street(&mut w, 50, 56, false);
    w.apply(Tool::Service(SKind::Police), &[at(5, 35)]);
    for _ in 0..48 {
        services_month(&mut w);
    }
    assert_eq!(w.tiles[at(53, 33)].police, 0.0, "too far for the station");
    let (near, far) = (avg_crime(&w, 2, 8), avg_crime(&w, 50, 56));
    assert!(near < far * 0.6, "policed {near} vs unpoliced {far}");
}

#[test]
fn overloaded_police_and_schools_are_diluted() {
    let mut w = World::new(3);
    w.month = 12 * 20;
    street(&mut w, 2, 8, true);
    w.apply(Tool::Service(SKind::Police), &[at(5, 35)]);
    w.apply(Tool::Service(SKind::School), &[at(6, 35)]);
    services_month(&mut w);
    let (p0, s0) = (w.tiles[at(5, 33)].police, w.tiles[at(5, 33)].school);
    for x in 2..=8 {
        w.tiles[at(x, 33)].building.as_mut().unwrap().occ = 1000; // crowd it
    }
    services_month(&mut w);
    assert!(w.tiles[at(5, 33)].police < p0 * 0.6);
    assert!(w.tiles[at(5, 33)].school < s0 * 0.6);
}

#[test]
fn crime_spreads_from_abandoned_buildings() {
    let mut w = World::new(4);
    street(&mut w, 2, 12, true);
    w.tiles[at(2, 33)].building.as_mut().unwrap().abandoned = true;
    for _ in 0..60 {
        w.update_crime();
    }
    let next_door = w.tiles[at(3, 33)].crime_level;
    let far = w.tiles[at(12, 33)].crime_level;
    assert!(next_door > far + 0.05, "next door {next_door} far {far}");
}

#[test]
fn motorised_response_covers_more_until_streets_jam() {
    let mut w = World::new(1);
    w.money = 1e9;
    w.apply(Tool::Road, &rect(14, 34, 60, 34));
    w.apply(Tool::Zone(Zone::Res), &rect(2, 33, 60, 33));
    w.apply(Tool::Service(SKind::Police), &[at(5, 35)]);
    let covered = |w: &mut World| {
        services_month(w);
        (0..VW).filter(|&x| w.tiles[at(x, 33)].police > 0.0).count()
    };
    let horses = covered(&mut w);
    w.month = 12 * 45;
    let stuck = covered(&mut w);
    assert!(stuck <= horses, "an unmodernised station still sends horses: {horses} -> {stuck}");
    let p = w.apply(Tool::Service(SKind::Police), &[at(5, 35)]);
    assert_eq!(p.ops, vec![Op::Modernise(at(5, 35))]);
    assert!(w.motorised(at(5, 35)));
    let motors = covered(&mut w);
    for t in w.tiles.iter_mut().filter(|t| t.kind.is_road()) {
        t.vol = 60.0;
    }
    let jammed = covered(&mut w);
    assert!(motors > horses, "{horses} -> {motors}");
    assert!(jammed < motors, "jams shrink coverage: {jammed}");
}

/// Two blocks of rowhouses either side of a street at y=34.
fn blocks(w: &mut World) {
    for y in [32, 33, 35, 36] {
        w.apply(Tool::Zone(Zone::Res), &rect(2, y, 10, y));
        for x in 2..=10 {
            let mut b = Building::new(BKind::Rowhouse);
            b.occ = 10;
            w.tiles[at(x, y)].building = Some(b);
        }
    }
}

#[test]
fn fire_stations_contain_fires() {
    let mut lost = [0u32; 2];
    for (k, cov) in [0.0f32, 1.0].into_iter().enumerate() {
        for seed in 0..200 {
            let mut w = World::new(seed + 1);
            blocks(&mut w);
            for t in w.tiles.iter_mut() {
                t.fire_cov = cov;
            }
            let crew = (cov > 0.0).then_some((0, 1));
            lost[k] += w.ignite_with(at(6, 33), crew).0;
        }
    }
    assert!(lost[1] * 2 < lost[0], "uncovered {} vs covered {}", lost[0], lost[1]);
}

#[test]
fn wide_roads_are_firebreaks() {
    let south = |wide: bool| -> u32 {
        let mut total = 0;
        for seed in 0..300 {
            let mut w = World::new(seed + 1);
            blocks(&mut w);
            if wide {
                for x in 0..W {
                    w.tiles[idx(x, OY + 34)].wide = true;
                }
            }
            w.ignite(at(6, 33));
            total += (2..=10).filter(|&x| w.tiles[at(x, 35)].building.as_ref().is_none_or(|b| b.ruin)).count() as u32;
        }
        total
    };
    assert!(south(false) > 0, "fire jumps a narrow street sometimes");
    assert_eq!(south(true), 0, "never a wide one");
}

#[test]
fn industry_raises_fire_risk() {
    let mut w = World::new(1);
    w.apply(Tool::Zone(Zone::Res), &[at(5, 33), at(40, 33)]);
    w.tiles[at(5, 33)].building = Some(Building::new(BKind::Tenement));
    w.tiles[at(40, 33)].building = Some(Building::new(BKind::Tenement));
    w.apply(Tool::Zone(Zone::Ind), &rect(2, 35, 8, 35));
    for x in 2..=8 {
        let mut b = Building::new(BKind::Mill);
        b.occ = 40;
        w.tiles[at(x, 35)].building = Some(b);
    }
    assert!(w.fire_risk(at(5, 33)) > 2.0 * w.fire_risk(at(40, 33)));
}

#[test]
fn insolvency_collapses_the_town_after_a_grace_period() {
    let mut w = World::new(1);
    w.money = INSOLVENT_AT - 1.0;
    w.tick();
    assert!(w.collapsed.is_none(), "the creditors give notice first");
    assert_eq!(w.alarm(), finance::Alarm::Notice);
    assert!(w.log.iter().any(|l| l.contains("CREDITORS' NOTICE")));
    for _ in 0..finance::GRACE_MONTHS {
        w.tick();
    }
    assert!(w.collapsed.as_deref().unwrap_or("").starts_with("Insolvent"), "{:?}", w.collapsed);
}

#[test]
fn getting_back_above_the_line_lifts_the_notice() {
    let mut w = World::new(1);
    w.money = INSOLVENT_AT - 1.0;
    w.tick();
    assert!(w.notice_until.is_some());
    w.money = 0.0;
    w.tick();
    assert!(w.notice_until.is_none() && w.collapsed.is_none());
    // Owing far too much ends it at once.
    w.money = finance::RUIN_AT - 1.0;
    w.tick();
    assert!(w.collapsed.as_deref().unwrap_or("").starts_with("Ruined"));
}

#[test]
fn bonds_pay_now_and_cost_later() {
    let mut w = World::new(1);
    let m0 = w.money;
    let msg = w.issue_bond();
    assert!(msg.contains("bonds"), "{msg}");
    assert_eq!(w.money, m0 + finance::BOND_SIZE);
    assert!(w.debt() > 0.0);
    w.issue_bond();
    assert!(w.bond_refused().is_some(), "a town with no income can only borrow the floor");
    let pay = w.bonds[0].payment;
    assert!(pay > finance::BOND_SIZE / finance::BOND_MONTHS as f64, "with interest");
    let owed = w.debt();
    w.tick();
    assert!((w.ledger.bonds - 2.0 * pay).abs() < 1e-6);
    assert!(w.debt() < owed);
    let total: f64 = (0..finance::BOND_MONTHS).map(|_| pay).sum();
    assert!(total < finance::BOND_SIZE * 1.4, "ten years at about 5%: {total}");
    let m = w.money;
    w.repay_bond();
    assert!(w.money < m && w.bonds.len() == 1);
}

#[test]
fn service_cuts_save_money_and_weaken_coverage() {
    let mut w = World::new(1);
    demo_town(&mut w);
    for _ in 0..24 {
        w.tick();
    }
    let i = (0..N).find(|&i| w.tiles[i].kind == Kind::Service(SKind::Police)).unwrap();
    let full_cost = w.ledger.services;
    let near = (0..N).filter(|&j| w.tiles[j].police > 0.0).max_by(|&a, &b| w.tiles[a].police.total_cmp(&w.tiles[b].police)).unwrap();
    let full_cov = w.tiles[near].police;
    w.adjust_service_budget(-1);
    w.adjust_service_budget(-1);
    assert_eq!(w.service_budget, 0.5);
    w.tick();
    assert!(w.ledger.services < full_cost - SKind::Police.upkeep() * 0.4, "{} vs {full_cost}", w.ledger.services);
    assert!(w.tiles[near].police < full_cov * 0.8);
    let _ = i;
    w.adjust_service_budget(1);
    w.adjust_service_budget(1);
    w.adjust_service_budget(1);
    assert_eq!(w.service_budget, 1.0);
}

#[test]
fn taxes_are_felt_gradually() {
    let mut w = World::new(1);
    w.adjust_tax(4.0);
    w.tick();
    let felt = w.tax_felt();
    assert!(felt > BASE_TAX_PCT && felt < BASE_TAX_PCT + 1.5, "{felt}");
    for _ in 0..18 {
        w.tick();
    }
    assert!(w.tax_felt() > BASE_TAX_PCT + 3.8);
}

#[test]
fn the_treasurer_warns_before_the_money_runs_out() {
    let mut w = World::new(1);
    // A depot and a road with no town to pay for them.
    w.money = 2000.0;
    w.apply(Tool::Depot, &[at(20, 25)]);
    w.apply(Tool::Road, &rect(14, 26, 14, 33));
    for _ in 0..3 {
        w.tick();
    }
    assert!(w.trend() < 0.0);
    assert!(w.months_to_broke().is_some());
    assert!(w.log.iter().any(|l| l.contains("treasurer warns")), "{:?}", &w.log[w.log.len().saturating_sub(5)..]);
}

#[test]
fn streetcar_beats_walking_on_long_trips() {
    let mut w = World::new(1);
    w.apply(Tool::Road, &rect(14, 34, 40, 34));
    w.build_net();
    let seeds = [(at(14, 34), traffic::WALK, 0.0)];
    w.search.run(&w.net, &seeds, 1e6, |_, _, _| true);
    let walk = w.search.transit_dist(at(40, 34));
    w.apply(Tool::Streetcar, &rect(14, 34, 40, 34));
    w.build_net();
    w.search.run(&w.net, &seeds, 1e6, |_, _, _| true);
    let tram = w.search.transit_dist(at(40, 34));
    assert!(tram < walk * 0.6, "walk {walk} tram {tram}");
}

#[test]
fn drag_shapes() {
    let l = drag_cells(Tool::Road, (2, 2), (6, 4));
    assert_eq!(l.len(), 5 + 2, "L: 5 along x then 2 more down");
    assert!(l.contains(&idx(6, 2)) && l.contains(&idx(6, 4)) && !l.contains(&idx(2, 4)));
    let r = drag_cells(Tool::Zone(Zone::Res), (6, 4), (2, 2));
    assert_eq!(r.len(), 15);
    assert_eq!(drag_cells(Tool::Depot, (1, 1), (9, 9)), vec![idx(9, 9)]);
}

#[test]
fn full_game_from_scratch_runs_to_1930() {
    let mut w = World::new(42);
    w.apply(Tool::Depot, &[at(20, 25)]);
    w.apply(Tool::Road, &drag_cells(Tool::Road, (OX + 14, OY + 33), (OX + 14, OY + 18)));
    w.apply(Tool::Road, &drag_cells(Tool::Road, (OX + 20, OY + 24), (OX + 20, OY + 18)));
    for y in [18, 21, 24] {
        w.apply(Tool::Road, &drag_cells(Tool::Road, (OX + 10, OY + y), (OX + 28, OY + y)));
    }
    w.apply(Tool::Zone(Zone::Ind), &rect(15, 25, 27, 25));
    w.apply(Tool::Zone(Zone::Res), &rect(10, 19, 28, 23));
    assert!(w.money > 8000.0);
    while w.year() < 1930 && w.collapsed.is_none() {
        w.tick();
    }
    // A passive player loses people to the motor age; the town may empty
    // out by the late 1920s, but it never goes broke and never fails early.
    if let Some(c) = &w.collapsed {
        assert!(c.starts_with("Collapse") && w.year() >= 1925, "{c} in {}", w.year());
    }
    assert!(w.peak_pop > 300);
    assert!(w.stats.pop < w.peak_pop, "a passive player loses people to the motor age");
}

#[test]
fn a_college_is_earned_by_a_large_orderly_town() {
    let mut w = World::new(1);
    let good = Stats { pop: 600, crime: 0.02, ..Stats::default() };
    let rough = Stats { pop: 600, crime: 0.2, ..Stats::default() };
    for _ in 0..20 {
        w.college_progress(&good);
    }
    w.college_progress(&rough); // a bad month resets the clock
    assert_eq!(w.college_streak, 0);
    for _ in 0..services::COLLEGE_MONTHS - 1 {
        w.college_progress(&good);
    }
    assert!(!w.college_unlocked);
    w.college_progress(&good);
    assert!(w.college_unlocked);
    assert!(w.tool_locked(Tool::Service(SKind::College)).is_none());
    let small = Stats { pop: 100, crime: 0.0, ..Stats::default() };
    let mut w2 = World::new(1);
    for _ in 0..100 {
        w2.college_progress(&small);
    }
    assert!(!w2.college_unlocked, "too small a town");
}

/// A street running down to the harbour inlet (water from y=47 at x 49..55).
fn harbour_street(w: &mut World) {
    w.money = 1e6;
    w.apply(Tool::Road, &rect(48, 30, 48, 46));
}

#[test]
fn ports_need_water() {
    let mut w = World::new(1);
    harbour_street(&mut w);
    assert_eq!(w.tiles[at(52, 50)].kind, Kind::Water);
    assert!(w.apply(Tool::Service(SKind::Port), &[at(47, 35)]).ops.is_empty(), "inland");
    assert!(!w.apply(Tool::Service(SKind::Port), &[at(49, 46)]).ops.is_empty(), "waterfront");
    assert!(w.apply(Tool::Zone(Zone::Res), &[at(52, 50)]).ops.is_empty(), "no building on water");
    assert!(w.apply(Tool::Rail, &[at(52, 50)]).ops.is_empty(), "no rail bridges");
}

#[test]
fn roads_bridge_water_and_bulldozing_restores_it() {
    let mut w = World::new(1);
    harbour_street(&mut w);
    // Across the inlet mouth at y=48: x 48 is land, 49..55 water, 56 land.
    w.apply(Tool::Service(SKind::Port), &[at(49, 46)]);
    w.apply(Tool::Road, &[at(48, 47)]);
    let row: Vec<usize> = (48..=56).map(|x| at(x, 48)).collect();
    let money = w.money;
    let p = w.apply(Tool::Road, &row);
    let bridges = p.ops.iter().filter(|o| matches!(o, Op::Bridge(_))).count();
    assert_eq!(bridges, 7, "{:?}", p.ops);
    assert!(money - w.money >= 7.0 * BRIDGE_COST);
    assert!((49..=55).all(|x| w.tiles[at(x, 48)].kind == Kind::Road && w.tiles[at(x, 48)].bridge));
    assert!(w.tiles[at(56, 48)].connected, "the far bank is reached");
    w.apply(Tool::Bulldoze, &[at(52, 48)]);
    assert_eq!(w.tiles[at(52, 48)].kind, Kind::Water);
    assert!(!w.tiles[at(52, 48)].bridge);
    // Bulldozing open water does nothing.
    assert!(w.apply(Tool::Bulldoze, &[at(52, 52)]).ops.is_empty());
    assert_eq!(w.tiles[at(52, 52)].kind, Kind::Water);
}

#[test]
fn a_port_connects_the_town_and_serves_mills() {
    let mut w = World::new(1);
    harbour_street(&mut w);
    w.apply(Tool::Zone(Zone::Ind), &rect(47, 42, 47, 45));
    w.refresh_network();
    assert!(!w.tiles[at(47, 44)].connected, "street reaches nowhere yet");
    w.apply(Tool::Service(SKind::Port), &[at(49, 46)]);
    assert!(w.tiles[at(47, 44)].connected, "ships connect it to the world");
    w.tiles[at(47, 44)].building = Some(Building::new(BKind::Mill));
    w.refresh_network();
    w.build_net();
    w.update_workplaces();
    assert_eq!(w.tiles[at(47, 44)].eff_jobs, 0, "no dockworkers, no ships");
    w.tiles[at(49, 46)].staff = 20;
    w.update_workplaces();
    assert!(w.tiles[at(47, 44)].eff_jobs > 30, "port freight keeps the mill working");
    assert_eq!(w.tiles[at(49, 46)].eff_jobs, SKind::Port.staff(), "dockworkers");
}

#[test]
fn port_freight_outlasts_rail_freight() {
    let mut w = World::new(1);
    harbour_street(&mut w);
    w.apply(Tool::Service(SKind::Port), &[at(49, 46)]);
    w.apply(Tool::Zone(Zone::Ind), &[at(47, 44)]);
    w.tiles[at(47, 44)].building = Some(Building::new(BKind::Mill));
    w.month = 12 * 45;
    w.tiles[at(49, 46)].staff = 20;
    w.refresh_network();
    w.build_net();
    w.update_workplaces();
    // Rail-only mills fall to ~57% freight by 1930; the port keeps ~83%.
    assert!(w.tiles[at(47, 44)].freight > 0.8);
}

/// A building on tile i with tile numbers set so it meets every requirement.
fn ideal(w: &mut World, i: usize, kind: BKind) {
    let t = &mut w.tiles[i];
    t.kind = Kind::Lot(kind.zone());
    let mut b = Building::new(kind);
    b.occ = b.cap;
    t.building = Some(b);
    (t.desir, t.access, t.police, t.school, t.fire_cov, t.crime_level, t.pollution) = (0.9, 0.9, 0.9, 0.9, 0.9, 0.0, 0.0);
}

#[test]
fn buildings_level_up_within_their_era() {
    let mut w = World::new(3);
    let i = at(20, 30);
    ideal(&mut w, i, BKind::Rowhouse);
    for m in 0..LEVEL_MONTHS[0] {
        assert_eq!(w.tiles[i].building.as_ref().unwrap().level, 1, "month {m}");
        w.levels();
        let b = w.tiles[i].building.as_mut().unwrap();
        b.occ = b.cap;
    }
    let b = w.tiles[i].building.as_ref().unwrap();
    assert_eq!(b.level, 2);
    assert_eq!(b.cap, level_capacity(BKind::Rowhouse, 2));
    assert!(b.cap > BKind::Rowhouse.capacity());
    // Requirements stop being met: the streak resets.
    w.tiles[i].police = 0.0;
    w.levels();
    assert_eq!(w.tiles[i].building.as_ref().unwrap().streak, 0);
    assert_eq!(w.level_blocker(i), Some("needs police coverage"));
}

#[test]
fn old_style_buildings_stop_levelling_in_the_new_era() {
    let mut w = World::new(3);
    w.month = ((SHIFT_YEAR - 1885) * 12 + 6) as u32;
    let (old, new) = (at(20, 30), at(22, 30));
    ideal(&mut w, old, BKind::Rowhouse);
    ideal(&mut w, new, BKind::Detached);
    assert!(w.level_blocker(old).unwrap().contains("old style"));
    assert_eq!(w.level_blocker(new), None);
}

#[test]
fn run_down_buildings_lose_a_level() {
    let mut w = World::new(3);
    let i = at(20, 30);
    ideal(&mut w, i, BKind::Tenement);
    let b = w.tiles[i].building.as_mut().unwrap();
    (b.level, b.cap, b.occ, b.condition) = (3, level_capacity(BKind::Tenement, 3), level_capacity(BKind::Tenement, 3), 0.2);
    w.levels();
    let b = w.tiles[i].building.as_ref().unwrap();
    assert_eq!(b.level, 2);
    assert_eq!(b.occ, b.cap);
}

#[test]
fn rail_era_buildings_are_rebuilt_only_on_car_ready_lots() {
    let mut w = World::new(5);
    w.month = ((SHIFT_YEAR + 3 - 1885) * 12) as u32;
    // Two worn rowhouses fronting the country road (row 34).
    let (a, b) = (at(4, 33), at(8, 33));
    for i in [a, b] {
        ideal(&mut w, i, BKind::Rowhouse);
        w.tiles[i].building.as_mut().unwrap().condition = 0.4;
    }
    assert!(w.renewal_blocker(a).unwrap().contains("suit cars"));
    // Give one a parking lot nearby.
    w.tiles[at(8, 31)].kind = Kind::Parking;
    assert_eq!(w.renewal_blocker(b), None);
    for _ in 0..200 {
        w.renewal();
    }
    assert_eq!(w.tiles[a].building.as_ref().unwrap().kind, BKind::Rowhouse, "narrow-street lot stays");
    assert_eq!(w.tiles[b].building.as_ref().unwrap().kind, BKind::Townhouse, "car-ready lot renews into townhouses");
    assert_eq!(w.renewed_total, 1);
}

#[test]
fn new_styles_arrive_gradually() {
    let mut w = World::new(9);
    demo_town(&mut w);
    while w.year() < 1920 && w.collapsed.is_none() {
        w.tick();
    }
    let kinds: Vec<BKind> = w.tiles.iter().filter_map(|t| t.building.as_ref()).filter(|b| !b.abandoned).map(|b| b.kind).collect();
    let rail = kinds.iter().filter(|k| k.era() == Era::Rail).count();
    let motor = kinds.iter().filter(|k| k.era() == Era::Motor).count();
    assert!(rail > 0 && motor > 0, "mixed town in 1920: rail {rail}, motor {motor}");
}

#[test]
fn save_and_load_round_trip_is_exact() {
    let mut a = World::new(11);
    demo_town(&mut a);
    for _ in 0..12 * 32 {
        a.tick();
    }
    let json = a.to_json();
    let mut b = World::from_json(&json).expect("loads");
    assert_eq!(b.to_json(), json);
    for _ in 0..24 {
        a.tick();
        b.tick();
    }
    assert_eq!(a.month, b.month);
    assert_eq!(a.money, b.money);
    assert_eq!(a.population(), b.population());
    assert_eq!(a.to_json(), b.to_json(), "same future after loading");
}

#[test]
fn redirected_saves_stay_out_of_the_players_folder() {
    let dir = std::env::temp_dir().join(format!("era-shift-test-{}", std::process::id()));
    World::redirect_saves(dir.clone());
    assert_eq!(World::save_dir(), dir);
    let mut w = World::new(3);
    demo_town(&mut w);
    for _ in 0..30 {
        w.tick();
    }
    w.town_id = 77;
    let msg = w.save();
    assert!(msg.starts_with("Saved"), "{msg}");
    assert!(saves::Slot::Manual(1).path().starts_with(&dir));

    // Slots: the header describes the town without loading it, and the
    // town comes back exactly.
    w.save_slot(saves::Slot::Manual(3)).unwrap();
    let list = saves::list_saves();
    let s3 = list.iter().find(|i| i.slot == saves::Slot::Manual(3)).expect("slot 3 listed");
    assert_eq!(s3.meta.date, w.date_string());
    assert_eq!(s3.meta.population, w.population());
    assert_eq!(s3.meta.town, 77);
    assert_eq!(s3.meta.version, saves::SAVE_VERSION);
    let back = World::load_slot(saves::Slot::Manual(3)).unwrap();
    assert_eq!(back.to_json(), w.to_json());
    let size = std::fs::metadata(saves::Slot::Manual(3).path()).unwrap().len() as usize;
    assert!(size * 5 < w.to_json().len(), "compressed: {size} bytes vs {} of JSON", w.to_json().len());

    // A plain-JSON save from before slots still lists and loads.
    std::fs::write(saves::Slot::Old.path(), w.to_json()).unwrap();
    assert!(saves::list_saves().iter().any(|i| i.slot == saves::Slot::Old && i.meta.population == w.population()));
    assert_eq!(World::load_slot(saves::Slot::Old).unwrap().to_json(), w.to_json());

    // Autosaves take turns: empty ones first, then the oldest.
    assert_eq!(World::next_autosave(), saves::Slot::Auto(1));
    w.save_slot(saves::Slot::Auto(1)).unwrap();
    assert_eq!(World::next_autosave(), saves::Slot::Auto(2));

    // A damaged save says so instead of panicking.
    std::fs::write(saves::Slot::Manual(5).path(), b"ERA-SHIFT SAVE\n{\"version\":2}\n").unwrap();
    assert!(World::load_slot(saves::Slot::Manual(5)).is_err());
    assert!(World::load_slot(saves::Slot::Manual(4)).is_err(), "empty slot");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn remove_track_lifts_tram_lines_off_streets() {
    let mut w = World::new(5);
    demo_town(&mut w);
    w.month = ((1930 - START_YEAR) * 12) as u32;
    let tram: Vec<usize> = (0..N).filter(|&i| w.tiles[i].streetcar && w.tiles[i].kind == Kind::Road).collect();
    assert!(tram.len() > 10, "the demo town has tram lines");
    let before = w.ledger().tramways;
    let money = w.money;
    let p = w.apply(Tool::RemoveRail, &tram);
    assert_eq!(p.ops.len(), tram.len());
    assert!((money - w.money - TRAM_LIFT_COST * tram.len() as f64).abs() < 1.0);
    for &i in &tram {
        assert!(!w.tiles[i].streetcar && w.tiles[i].kind == Kind::Road, "the street stays, the track goes");
    }
    assert!(w.ledger().tramways < before * 0.1, "tram upkeep {before} -> {}", w.ledger().tramways);
}

#[test]
fn undo_takes_back_a_bulldozed_street_of_homes() {
    let mut w = World::new(9);
    demo_town(&mut w);
    for _ in 0..12 * 3 * STEPS_PER_MONTH {
        w.tick();
    }
    let homes: Vec<usize> = (0..N).filter(|&i| w.tiles[i].building.as_ref().is_some_and(|b| b.kind.zone() == Zone::Res && b.occ > 0)).take(6).collect();
    assert_eq!(homes.len(), 6);
    let (pop, money) = (w.population(), w.money);
    let before: Vec<Tile> = w.tiles.clone();
    let p = w.apply_undoable(Tool::Bulldoze, &homes);
    assert!(!p.ops.is_empty() && w.population() <= pop && w.money < money);
    assert!(w.undo_ready().is_some());
    let msg = w.undo().expect("undoes");
    assert!(msg.starts_with("Undid Bulldoze"), "{msg}");
    assert_eq!(w.population(), pop, "the families are back");
    assert!((w.money - money).abs() < 0.01, "money back: {} vs {money}", w.money);
    for &i in &homes {
        assert_eq!(w.tiles[i].building, before[i].building);
    }
    assert!(w.undo().is_err(), "nothing left to undo");

    // Too long ago: refused.
    let road: Vec<usize> = (0..N).filter(|&i| w.tiles[i].kind == Kind::Empty && w.owns(i)).take(1).collect();
    w.apply_undoable(Tool::Road, &road);
    for _ in 0..(undo::UNDO_MONTHS + 1) * STEPS_PER_MONTH {
        w.tick();
    }
    assert!(w.undo_ready().is_none());
    assert!(w.undo().is_err());
}

#[test]
fn undo_returns_bought_land() {
    let mut w = World::generated(4);
    let p = (0..land::PW * land::PH).find(|&p| w.land_refused(p).is_none()).expect("a parcel for sale");
    let i = land::parcel_tiles(p).next().unwrap();
    let money = w.money;
    assert!(!w.apply_undoable(Tool::BuyLand, &[i]).ops.is_empty());
    assert!(w.owns(i) && w.land_bought == 1);
    w.undo().unwrap();
    assert!(!w.owns(i) && w.land_bought == 0 && (w.money - money).abs() < 0.01);
}

#[test]
fn the_demand_meter_follows_what_the_town_needs() {
    let mut w = World::new(2);
    demo_town(&mut w);
    for _ in 0..12 * STEPS_PER_MONTH {
        w.tick();
    }
    let d = w.demand();
    assert!(d.iter().all(|v| (-1.0..=1.0).contains(v)), "{d:?}");
    // Families waiting, every home full and no empty lots: homes wanted.
    w.housing_demand = 200.0;
    for t in w.tiles.iter_mut() {
        if let Some(b) = t.building.as_mut()
            && b.kind.zone() == Zone::Res
        {
            b.occ = b.cap;
        }
    }
    w.stats.housing = w.population();
    for t in w.tiles.iter_mut() {
        if t.kind == Kind::Lot(Zone::Res) && t.building.is_none() {
            t.kind = Kind::Empty;
        }
    }
    assert!(w.demand()[0] > 0.5, "{:?}", w.demand());
    // Nobody waiting and plenty of empty home lots: no more homes wanted.
    w.housing_demand = 0.0;
    let spare: Vec<usize> = (0..N).filter(|&i| w.tiles[i].kind == Kind::Empty && w.owns(i)).filter(|&i| traffic::neighbors(i).any(|j| w.tiles[j].kind == Kind::Road && w.tiles[j].connected)).collect();
    for &i in spare.iter().take(40) {
        w.tiles[i].kind = Kind::Lot(Zone::Res);
        w.tiles[i].connected = true;
    }
    assert!(w.demand()[0] < -0.3, "{:?}", w.demand());
}

fn grown_demo(seed: u64, until: i32) -> World {
    let mut w = World::new(seed);
    demo_town(&mut w);
    while w.year() < until && w.collapsed.is_none() {
        w.tick();
        if w.offer.is_some() {
            w.decline_offer();
        }
    }
    w
}

#[test]
fn offers_come_once_and_landmarks_work() {
    let mut w = World::new(4);
    demo_town(&mut w);
    let mut seen = Vec::new();
    let mut staffed = false;
    while w.year() < 1912 && w.collapsed.is_none() {
        w.tick();
        if let Some(o) = w.offer.clone() {
            seen.push(o.kind);
            w.accept_offer();
        }
        staffed |= w.tiles.iter().any(|t| t.kind == Kind::Service(SKind::SteelWorks) && t.staff > 0);
    }
    for k in [events::OfferKind::RailYard, events::OfferKind::SteelWorks] {
        assert!(seen.contains(&k), "{k:?} offered by 1912: {seen:?}");
    }
    let mut dedup = seen.clone();
    dedup.dedup();
    assert_eq!(dedup.len(), seen.len(), "each offer comes once");
    let steel = (0..N).find(|&i| w.tiles[i].kind == Kind::Service(SKind::SteelWorks)).expect("steel works built");
    assert!(staffed, "the steel works took on workers");
    // (Whether it's staffed this month depends on how far the jobless
    // live from where it was built.)
    if w.tiles[steel].staff > 0 {
        let smoky = within(steel, 3).map(|(j, _)| w.tiles[j].pollution).fold(0.0f32, f32::max);
        assert!(smoky > 0.5, "smoke around the works: {smoky}");
    }
    assert!(!seen.contains(&events::OfferKind::StreetcarFranchise), "the demo already has streetcars");
    // A town without trams gets the franchise and its track.
    let mut v = grown_demo(4, 1895);
    for t in v.tiles.iter_mut() {
        t.streetcar = false;
    }
    let depot = v.offer_site(events::OfferKind::StreetcarFranchise).expect("franchise offered");
    v.offer = Some(events::Offer { kind: events::OfferKind::StreetcarFranchise, site: depot, foot: [0, 0], month: v.month });
    v.accept_offer();
    assert!(v.tiles.iter().filter(|t| t.streetcar).count() >= 30, "franchise laid track");
    assert!(v.franchise);
}

#[test]
fn franchise_folds_after_cars_arrive() {
    let mut w = grown_demo(4, 1890);
    w.franchise = true;
    while w.year() < SHIFT_YEAR + 2 && w.collapsed.is_none() {
        w.tick();
        if w.offer.is_some() {
            w.decline_offer();
        }
    }
    assert!(!w.franchise);
}

#[test]
fn worlds_fair_booms_then_costs() {
    let mut w = grown_demo(6, 1905);
    w.stats.pop = w.stats.pop.max(900);
    let site = w.offer_site(events::OfferKind::WorldsFair).expect("fair site");
    w.offer = Some(events::Offer { kind: events::OfferKind::WorldsFair, site, foot: [0, 0], month: w.month });
    w.accept_offer();
    w.tick();
    let near = within(site, 3).map(|(j, _)| w.tiles[j].landmark).fold(f32::MIN, f32::max);
    assert!(near > 0.0, "fair lifts the area: {near}");
    let money_before_close = {
        for _ in 0..events::FAIR_MONTHS - 2 {
            w.tick();
        }
        w.money
    };
    for _ in 0..3 {
        w.tick();
    }
    assert!(w.fair_until.is_none(), "fair closed");
    assert!(w.money < money_before_close + 1500.0, "cleanup bill paid");
    w.tick();
    let near = within(site, 2).map(|(j, _)| w.tiles[j].landmark).fold(f32::MAX, f32::min);
    assert!(near < 0.0, "derelict fairground blights: {near}");
}

#[test]
fn highway_cuts_through_a_row() {
    let mut w = grown_demo(8, 1925);
    let site = w.offer_site(events::OfferKind::Highway).expect("highway row");
    let row = site / W;
    let before = (0..W).filter(|&x| w.tiles[idx(x, row)].building.is_some()).count();
    w.offer = Some(events::Offer { kind: events::OfferKind::Highway, site, foot: [0, 0], month: w.month });
    w.accept_offer();
    assert!((0..W).all(|x| w.tiles[idx(x, row)].kind.is_road() && w.tiles[idx(x, row)].wide), "row {row} is wide road");
    assert!((0..W).all(|x| w.tiles[idx(x, row)].building.is_none()), "{before} buildings cleared");
    assert!((0..W).filter(|&x| w.tiles[idx(x, OY + 26)].kind == Kind::Rail).count() > 40, "main line intact");
}

#[test]
fn hospitals_cut_epidemic_risk_and_parks_lift_desirability() {
    let mut w = grown_demo(12, 1905);
    let i = (0..N)
        .filter(|&i| w.epidemic_risk(i) > 0.0)
        .max_by(|&a, &b| w.epidemic_risk(a).total_cmp(&w.epidemic_risk(b)))
        .expect("a crowded home");
    let r0 = w.epidemic_risk(i);
    w.tiles[i].health = 1.0;
    assert!(w.epidemic_risk(i) < r0 * 0.2);
    // Park next to a home: desirability goes up next month.
    // (By jobless residents, who staff the park.)
    let home = jobless_home(&w);
    let spot = within(home, 2).map(|(j, _)| j).find(|&j| w.tiles[j].kind == Kind::Empty && neighbors(j).any(|k| w.tiles[k].kind.is_road()));
    if let Some(spot) = spot {
        let d0 = w.tiles[home].desir;
        w.money = 1e6;
        w.apply(Tool::Service(SKind::Park), &[spot]);
        assert_eq!(w.tiles[spot].kind, Kind::Service(SKind::Park));
        let m = w.month;
        while w.month == m {
            w.tick();
        }
        assert!(w.tiles[home].park > 0.0);
        assert!(w.tiles[home].desir > d0 - 0.05, "{d0} -> {}", w.tiles[home].desir);
    }
}

#[test]
fn buildings_burn_in_place_and_leave_shells() {
    let mut ruins_seen = 0;
    let mut saved_seen = 0;
    let mut multi_month = 0;
    for seed in 0..60 {
        let mut w = World::new(seed + 1);
        blocks(&mut w);
        let i = at(6, 33);
        w.start_fire(i);
        let mut months = 0;
        while w.burning().next().is_some() && months < 40 {
            // While it burns the building is still there, on fire, and empty.
            for j in w.burning().collect::<Vec<_>>() {
                let b = w.tiles[j].building.as_ref().unwrap();
                assert!(b.fire > 0 && !b.ruin);
            }
            w.tick();
            months += 1;
            if let Some(b) = &w.tiles[i].building {
                assert_eq!(b.occ, 0, "people flee a burning building");
            }
        }
        if months >= 2 {
            multi_month += 1;
        }
        let b = w.tiles[i].building.as_ref().expect("still standing or a shell");
        if b.ruin {
            ruins_seen += 1;
            assert!(w.tiles[i].burn > 0);
            for _ in 0..25 {
                w.tick();
            }
            assert!(w.tiles[i].building.as_ref().is_none_or(|b| !b.ruin), "shell cleared after two years");
        } else {
            saved_seen += 1;
            assert!(b.condition < 1.0, "saved but damaged");
        }
    }
    assert!(ruins_seen > 0 && saved_seen > 0, "ruins {ruins_seen}, saved {saved_seen}");
    assert!(multi_month > 10, "fires last more than a month: {multi_month}");
}


#[test]
fn the_depression_cuts_jobs_and_relief_helps() {
    let mut w = World::new(9);
    demo_town(&mut w);
    w.money = 1e7;
    while w.year_f() < 1929.5 && w.collapsed.is_none() {
        w.peak_pop = w.population();
        w.tick();
        if w.offer.is_some() {
            w.decline_offer();
        }
    }
    let jobs = |w: &World| w.tiles.iter().filter(|t| t.building.as_ref().is_some_and(|b| b.kind.zone() == Zone::Ind)).map(|t| t.eff_jobs as u32).sum::<u32>();
    let before = jobs(&w);
    assert_eq!(w.era_name(), "MOTOR AGE");
    while w.year() < 1933 && w.collapsed.is_none() {
        // This is about jobs and relief, not whether a neglected town
        // empties: keep the ghost-town rule out of it.
        w.peak_pop = w.population();
        w.tick();
        if w.offer.is_some() {
            w.decline_offer();
        }
    }
    assert_eq!(w.era_name(), "DEPRESSION");
    assert!(w.log.iter().any(|l| l.contains("stock market has crashed")));
    let after = jobs(&w);
    assert!((after as f32) < before as f32 * 0.85, "industrial jobs {before} -> {after}");
    // Relief employs the jobless.
    let mut a = World::from_json(&w.to_json()).unwrap();
    let mut b = World::from_json(&w.to_json()).unwrap();
    a.relief_until = Some(a.month + RELIEF_MONTHS);
    a.tick();
    b.tick();
    // (Unless this run left hardly anyone jobless to employ.)
    assert!(a.stats.unemployment < b.stats.unemployment || b.stats.unemployment < 0.02, "{} vs {}", a.stats.unemployment, b.stats.unemployment);
    // And the economy recovers toward 1940.
    let mut c = World::from_json(&w.to_json()).unwrap();
    c.month = (1933 - 1885) * 12;
    let low = c.economy();
    c.month = (1939 - 1885) * 12;
    assert!(c.economy() > low, "{low} vs {}", c.economy());
}

#[test]
fn taxes_raise_money_but_drive_people_off() {
    let mut lo = World::new(5);
    demo_town(&mut lo);
    let mut hi = World::from_json(&lo.to_json()).unwrap();
    lo.adjust_tax(-5.0);
    hi.adjust_tax(6.0);
    assert_eq!(lo.tax_pct(), MIN_TAX_PCT);
    assert_eq!(hi.tax_pct(), MAX_TAX_PCT);
    for _ in 0..24 {
        lo.tick();
        hi.tick();
    }
    assert!(hi.stats.income > lo.stats.income, "{} vs {}", hi.stats.income, lo.stats.income);
    let d = |w: &World| w.tiles.iter().filter(|t| t.building.is_some()).map(|t| t.desir).sum::<f32>();
    assert!(d(&hi) < d(&lo));
}

#[test]
fn the_nearest_station_answers_and_distance_costs_time() {
    let mut w = World::new(3);
    demo_town(&mut w);
    w.fire_unlocked = true;
    w.money = 1e6;
    w.apply(Tool::Service(SKind::Fire), &[at(31, 29)]);
    for _ in 0..36 {
        w.tick();
    }
    let st = at(31, 29);
    assert!(w.tiles[st].staff > 0, "station unstaffed");
    // Built lots by their dispatch, if any.
    let mut near = None;
    let mut far = None;
    for i in 0..N {
        if w.tiles[i].building.is_none() {
            continue;
        }
        if let Some((s, eta)) = w.dispatch(i) {
            assert_eq!(s as usize, st);
            if eta == 1 && near.is_none() {
                near = Some(i);
            }
            if eta >= 3 {
                far = Some(i);
            }
        }
    }
    let (near, far) = (near.expect("a lot next to the station"), far.expect("a lot further off"));
    assert!(manhattan(near, st) < manhattan(far, st));
    // Until the crew arrives, a fire burns unopposed.
    let b = w.tiles[far].building.as_mut().unwrap();
    b.condition = 1.0;
    w.start_fire(far);
    let eta = w.tiles[far].building.as_ref().unwrap().crew.unwrap().1;
    assert!(eta >= 3);
}

fn manhattan(a: usize, b: usize) -> usize {
    (a % W).abs_diff(b % W) + (a / W).abs_diff(b / W)
}

#[test]
fn generated_maps_differ_and_are_playable() {
    let mut shapes = std::collections::HashSet::new();
    for seed in 0..40u64 {
        let w = World::generated(seed);
        let key: Vec<u8> = w.tiles.iter().map(|t| (t.kind == Kind::Water) as u8 + 2 * (t.elev > 0.5) as u8).collect();
        shapes.insert(key);
        // The railway crosses the whole map and reaches both edges.
        let rails = w.tiles.iter().filter(|t| t.kind == Kind::Rail).count();
        assert_eq!(rails, W, "seed {seed}");
        // The road is connected to the outside.
        assert!(w.tiles.iter().any(|t| t.kind == Kind::Road && t.connected), "seed {seed}");
        // Water, hills and woods appear.
        assert!(w.tiles.iter().any(|t| t.kind == Kind::Water), "seed {seed}");
        assert!(w.tiles.iter().any(|t| t.forest > 0.5), "seed {seed}");
        assert!(w.log[0].contains("new valley"));
        if seed < 3 {
            let back = World::from_json(&w.to_json()).unwrap();
            assert!(back.tiles.iter().zip(&w.tiles).all(|(a, b)| a.elev == b.elev && a.forest == b.forest && a.kind == b.kind));
        }
    }
    assert!(shapes.len() >= 38, "only {} distinct maps", shapes.len());
}

#[test]
fn a_town_grows_on_a_generated_map_and_building_clears_woods() {
    for seed in [3u64, 11, 29] {
        let mut w = World::generated(seed);
        let rail_y = (0..H).find(|&y| w.tiles[at(5, y)].kind == Kind::Rail).unwrap() as i32;
        let road_y = (0..H).find(|&y| w.tiles[at(0, y)].kind == Kind::Road).unwrap() as i32;
        let sg = (road_y - rail_y).signum();
        let row = |dy: i32, x0: usize, x1: usize| -> Vec<usize> { (x0..=x1).map(|x| at(x, (rail_y + sg * dy) as usize)).collect() };
        w.apply(Tool::Road, &row(3, 13, 14));
        w.apply(Tool::Road, &[at(14, (rail_y + 2 * sg) as usize)]);
        w.apply(Tool::Road, &row(2, 14, 30));
        w.apply(Tool::Depot, &[at(16, (rail_y + sg) as usize)]);
        w.apply(Tool::Road, &[at(16, (rail_y + 2 * sg) as usize)]);
        w.apply(Tool::Zone(Zone::Ind), &row(1, 17, 30));
        w.apply(Tool::Zone(Zone::Res), &row(3, 15, 30));
        for i in row(3, 15, 30) {
            if matches!(w.tiles[i].kind, Kind::Lot(_)) {
                assert_eq!(w.tiles[i].forest, 0.0);
            }
        }
        for _ in 0..48 {
            w.tick();
        }
        assert!(w.stats.pop > 30, "seed {seed}: pop {}", w.stats.pop);
    }
}

#[test]
fn elevated_roads_climb_cross_over_and_ramp_down() {
    let mut w = World::new(5);
    w.money = 1e6;
    // An overpass from (20,22) south over the railway (row 26) to (20,30).
    let line: Vec<usize> = (22..=30).map(|y| at(20, y)).collect();
    let p = w.apply(Tool::ElevatedRoad, &line);
    assert!(p.note.is_none(), "{:?}", p.note);
    let rail = at(20, 26);
    assert_eq!(w.tiles[rail].kind, Kind::Crossing);
    let top = w.tiles[rail].deck.expect("the crossing is raised");
    assert!(top >= DECK_CLEARANCE - 0.01, "deck {top}");
    // Ramps: the ends stay on the ground, heights rise toward the middle.
    assert!(w.tiles[at(20, 22)].deck.is_none());
    assert!(w.tiles[at(20, 30)].deck.is_none());
    let h = |y: usize| w.surface(at(20, y));
    assert!(h(23) < h(24) && h(24) <= h(26));
    // Lots don't front the raised part; a raised crossing has no delay.
    assert!(w.raised(rail));
    w.tiles[at(21, 26)].kind = Kind::Lot(Zone::Res);
    assert!(w.frontage(at(21, 26)).all(|j| j != rail));
    // Bulldozing the deck over the rail leaves the railway.
    let b = w.apply(Tool::Bulldoze, &[rail]);
    assert!(b.note.is_none() || w.tiles[rail].kind.is_rail(), "{:?}", b.note);
}

#[test]
fn viaducts_span_valleys_and_take_the_era_style() {
    let mut w = World::new(6);
    w.money = 1e6;
    // A valley: high ground at both ends, a dip with a stream between.
    for x in 10..=20 {
        let d = (x as f32 - 15.0).abs();
        w.tiles[at(x, 40)].elev = (d * 0.3).min(1.5);
    }
    w.tiles[at(15, 40)].kind = Kind::Water;
    let line: Vec<usize> = (10..=20).map(|x| at(x, 40)).collect();
    w.apply(Tool::ElevatedRoad, &line);
    let mid = at(15, 40);
    assert!(w.tiles[mid].bridge);
    let deck = w.tiles[mid].deck.unwrap();
    assert!(deck > 1.4, "the deck stays high across the valley: {deck}");
    assert_eq!(w.tiles[mid].deck_style, DeckStyle::TIMBER);
    // Later bridges are iron, then concrete.
    w.month = (1905 - START_YEAR) as u32 * 12;
    assert_eq!(w.deck_style_now(), DeckStyle::IRON);
    w.month = (1920 - START_YEAR) as u32 * 12;
    assert_eq!(w.deck_style_now(), DeckStyle::CONCRETE);
    // Steep ground can't be zoned.
    w.tiles[at(30, 50)].elev = 2.0;
    let z = w.apply(Tool::Zone(Zone::Res), &[at(30, 50)]);
    assert_eq!(z.note.as_deref(), Some("Too steep to build on"));
}

#[test]
fn bridge_showcase_builds_raised_roads_on_generated_maps() {
    let mut any = 0;
    for seed in [1u64, 2, 5, 8] {
        let mut w = World::generated(seed);
        let built = mapgen::bridge_showcase(&mut w);
        let decks = w.tiles.iter().filter(|t| t.deck.is_some()).count();
        assert!(decks >= 3, "seed {seed}: {decks} decks");
        any += built.len();
        for _ in 0..24 {
            w.tick();
        }
        assert!(w.collapsed.is_none(), "{:?}", w.collapsed);
    }
    assert!(any >= 3, "river crossings built: {any}");
}

/// A small river valley on the classic map: a river along row 50 with low
/// land beside it and a hill to the south.
fn river_world() -> World {
    let mut w = World::new(9);
    w.money = 1e6;
    w.owned = land::all_owned();
    for x in 0..W {
        let i = idx(x, OY + 50);
        w.tiles[i].kind = Kind::Water;
        w.tiles[i].river = true;
        for y in 51..58 {
            w.tiles[idx(x, OY + y)].elev = match y { 55 => 0.8, 56.. => 1.2, _ => 0.0 };
        }
    }
    w
}

#[test]
fn floods_spread_over_low_ground_and_levees_stop_them() {
    let mut w = river_world();
    let plain = w.floodplain(floods::FLOOD_REACH, 0.0);
    assert!(plain[at(10, 51)] == 1 && plain[at(10, 53)] == 3);
    assert_eq!(plain[at(10, 55)], 0, "the hill stays dry");
    // A levee along the bank keeps the land behind it dry.
    let bank: Vec<usize> = (5..=15).map(|x| at(x, 51)).collect();
    let p = w.apply(Tool::Levee, &bank);
    assert!(p.note.is_none() && w.tiles[at(10, 51)].levee);
    let plain = w.floodplain(floods::FLOOD_REACH, 0.0);
    assert_eq!(plain[at(10, 52)], 0, "behind the levee");
    assert!(plain[at(20, 52)] > 0, "past the end of the levee it still floods");
    // Zoning over a levee removes it.
    w.apply(Tool::Zone(Zone::Res), &[at(5, 51)]);
    assert!(!w.tiles[at(5, 51)].levee);
}

#[test]
fn a_spring_flood_damages_low_buildings_and_is_remembered() {
    let mut w = river_world();
    let low = at(30, 52);
    let high = at(30, 56);
    for i in [low, high] {
        w.tiles[i].kind = Kind::Lot(Zone::Res);
        w.tiles[i].building = Some(Building::new(BKind::Rowhouse));
        w.tiles[i].building.as_mut().unwrap().occ = 12;
    }
    // Spring after spring until the river rises.
    let mut flooded = false;
    for _ in 0..30 * 12 {
        w.month += 1;
        w.floods();
        if w.floods_total > 0 {
            flooded = true;
            break;
        }
    }
    assert!(flooded, "a flood within thirty springs");
    assert_eq!(w.month % 12, 3, "floods come in April");
    assert!(w.tiles[low].flooded > 0);
    assert!(w.tiles[low].building.as_ref().unwrap().condition < 1.0);
    assert!(w.tiles[low].building.as_ref().unwrap().occ < 12);
    assert_eq!(w.tiles[high].building.as_ref().unwrap().occ, 12, "the hill stayed dry");
    assert!(w.log.iter().any(|m| m.contains("flood")));
}

#[test]
fn homes_with_a_view_are_more_desirable() {
    let mut w = river_world();
    let road: Vec<usize> = (20..=40).map(|x| at(x, 54)).collect();
    w.apply(Tool::Road, &road);
    w.apply(Tool::Road, &drag_cells(Tool::Road, (OX + 20, OY + 54), (OX + 20, OY + 26)));
    let (low, high) = (at(30, 53), at(30, 55));
    w.apply(Tool::Zone(Zone::Res), &[low, high]);
    w.tiles[low].elev = 0.6; // above the floodplain, no view of note
    for _ in 0..2 {
        w.tick();
    }
    assert!(w.tiles[high].desir > w.tiles[low].desir, "{} vs {}", w.tiles[high].desir, w.tiles[low].desir);
}

#[test]
fn timber_trestles_wear_out_and_cost_upkeep() {
    let mut w = river_world();
    let line: Vec<usize> = (48..=53).map(|y| at(12, y)).collect();
    w.apply(Tool::ElevatedRoad, &line);
    let span = at(12, 50);
    assert_eq!(w.tiles[span].deck_style, DeckStyle::TIMBER);
    assert!(w.deck_upkeep() > 0.0);
    // Forty years on, the old trestle has come down.
    let mut down = false;
    for _ in 0..45 * 12 {
        w.month += 1;
        w.bridges_age();
        if w.tiles[span].deck.is_none() {
            down = true;
            break;
        }
    }
    assert!(down, "the trestle fell");
    assert!(w.bridge_age_years(span) > floods::TIMBER_LIFE_YEARS || w.tiles[span].kind == Kind::Water);
    assert!(w.log.iter().any(|m| m.contains("trestle")));
}

/// A street along the foot of the hill in `river_world`, joined to the
/// rest of the map, with a staffed waterworks at (22,53).
fn water_town() -> (World, usize) {
    let mut w = river_world();
    // Out to the map edge (the town's entrance).
    let road: Vec<usize> = (0..=OX + 45).map(|x| idx(x, OY + 54)).collect();
    w.apply(Tool::Road, &road);
    let works = at(22, 53);
    let p = w.apply(Tool::Service(SKind::Waterworks), &[works]);
    assert!(p.note.is_none(), "{:?}", p.note);
    for x in [28, 34] {
        for y in [53, 55] {
            let i = at(x, y);
            w.tiles[i].kind = Kind::Lot(Zone::Res);
            w.tiles[i].building = Some(Building::new(BKind::Tenement));
            w.tiles[i].building.as_mut().unwrap().occ = 40;
        }
    }
    w.tick();
    w.tiles[works].eff_jobs = 10;
    w.tiles[works].staff = 10;
    w.compute_water();
    (w, works)
}

#[test]
fn waterworks_pipe_water_along_the_mains_up_to_their_head() {
    let (mut w, works) = water_town();
    assert_eq!(w.tiles[works].tech, 0, "1885: a pumping station and reservoir");
    let (near_low, near_high, far_low) = (at(28, 53), at(28, 55), at(34, 53));
    assert!(w.tiles[near_low].water > 0.9, "piped along the street");
    assert!((w.tiles[near_low].water_q - water::WATER_QUALITY[0]).abs() < 1e-6);
    assert_eq!(w.tiles[near_high].water, 0.0, "up the hill, past the pumps' head");
    assert_eq!(w.tiles[far_low].water, 0.0, "beyond the mains' reach");
    assert!(w.tiles[at(25, 54)].water > 0.0, "the main runs under the street");
    // Upgrading too early does nothing.
    let p = w.plan(Tool::Service(SKind::Waterworks), &[works]);
    assert!(p.ops.is_empty() && p.note.is_some());
    // In 1900 the filters and tower come; the upgrade reaches higher and further.
    w.month = ((1900 - START_YEAR) * 12) as u32;
    let p = w.apply(Tool::Service(SKind::Waterworks), &[works]);
    assert_eq!(p.ops, vec![Op::Modernise(works)]);
    assert_eq!(p.cost, water::WATER_UPGRADE_COST[1]);
    assert_eq!(w.tiles[works].tech, 1);
    w.compute_water();
    assert!(w.tiles[near_high].water > 0.9, "the tower pushes water up the hill");
    assert!(w.tiles[far_low].water > 0.9, "longer mains");
    assert!((w.tiles[near_low].water_q - water::WATER_QUALITY[1]).abs() < 1e-6);
    assert!(w.water_upkeep_extra() > 0.0);
}

#[test]
fn clean_water_cuts_typhoid_and_floods_foul_wells_and_reservoirs() {
    let (mut w, works) = water_town();
    let piped = at(28, 53);
    let well = at(34, 53);
    // Same building, same crowding: the piped one is safer.
    let (rp, rw) = (w.epidemic_risk(piped), w.epidemic_risk(well));
    assert!(rp < rw * 0.8, "{rp} vs {rw}");
    // Treated water leaves only the diseases water doesn't carry.
    w.tiles[piped].water_q = water::WATER_QUALITY[2];
    assert!(w.epidemic_risk(piped) < rw * 0.45);
    // A great flood reaches the low street: wells go foul, the open reservoir too.
    w.flood_now(true);
    assert!(w.tiles[well].fouled > 0 && w.tiles[works].fouled > 0);
    // Floodwater in the well triples its danger; the flood also drove
    // residents out of the street, so the crowding is less.
    assert!(w.water_risk(well) >= 3.0, "floodwater in the well");
    assert!(w.epidemic_risk(well) > rw * 1.15);
    w.compute_water();
    assert!(w.tiles[piped].water_q < 0.2, "a fouled reservoir pipes foul water");
    // It clears after some months.
    for _ in 0..water::FOUL_MONTHS {
        w.water_month();
    }
    assert_eq!(w.tiles[well].fouled, 0);
}

/// Fields three deep on the river flats north of a country road (row 54),
/// and a fourth row too far back to work.
fn farm_town() -> World {
    let mut w = river_world();
    let road: Vec<usize> = (0..=OX + 20).map(|x| idx(x, OY + 54)).collect();
    w.apply(Tool::Road, &road);
    for x in 4..12 {
        for y in 50..54 {
            if y == 50 && x != 6 {
                continue;
            }
            let i = at(x, y);
            w.tiles[i].kind = Kind::Lot(Zone::Farm);
            w.tiles[i].river = false;
            w.tiles[i].building = Some(Building::new(BKind::Farm));
            w.tiles[i].building.as_mut().unwrap().occ = 1;
        }
    }
    w.tick();
    w
}

#[test]
fn farms_take_on_hands_feed_the_town_and_lose_them_to_machines() {
    let mut w = farm_town();
    assert!(w.tiles[at(6, 51)].connected, "back fields are worked from the front");
    assert!(!w.tiles[at(6, 50)].connected, "but not four fields deep");
    let mut st = Stats::default();
    for _ in 0..6 {
        w.farm_month(&mut st);
    }
    let field = (4..12).map(|x| at(x, 52)).find(|&i| farms::crop_of(i) != farms::Crop::Farmstead).unwrap();
    assert_eq!(w.tiles[field].building.as_ref().unwrap().occ, 3, "1885: three hands a field");
    let (grown, _, _) = w.food();
    assert!(grown > 100.0, "{grown}");
    // River silt beats the hill farm.
    assert!(w.soil(at(5, 51)) > w.soil(at(5, 56)));
    // Tractors: a field needs one hand; the rest go to town.
    let before = w.housing_demand;
    w.month = (1915 - START_YEAR) as u32 * 12 + 2;
    w.farm_month(&mut st);
    assert_eq!(w.tiles[field].building.as_ref().unwrap().occ, 1);
    assert!(w.farm_released >= 30, "{}", w.farm_released);
    assert!(w.housing_demand > before + 30.0);
    let (grown2, _, _) = w.food();
    assert!(grown2 > grown, "machines grow more with fewer hands: {grown} -> {grown2}");
}

#[test]
fn floods_ruin_the_crop_and_a_town_without_farms_pays_for_food() {
    let mut w = farm_town();
    let mut st = Stats::default();
    for _ in 0..6 {
        w.farm_month(&mut st);
    }
    let field = (4..12).map(|x| at(x, 53)).find(|&i| farms::crop_of(i) != farms::Crop::Farmstead).unwrap();
    let good = w.farm_output(field);
    let mut plain = vec![0u8; N];
    plain[field] = 1;
    w.flood_crops(&plain);
    assert!(w.farm_output(field) < 0.3 * good);
    // A town of 160 with no farms: food comes in dear in 1890, hardly matters by 1930.
    let mut w = river_world();
    for x in [28, 34] {
        let i = at(x, 53);
        w.tiles[i].kind = Kind::Lot(Zone::Res);
        w.tiles[i].building = Some(Building::new(BKind::Tenement));
        w.tiles[i].building.as_mut().unwrap().occ = 80;
    }
    w.month = 5 * 12;
    let (_, share, matters) = w.food();
    assert_eq!(share, 0.0);
    assert_eq!(matters, 1.0);
    w.month = 45 * 12;
    assert!(w.food().2 <= 0.25 + 1e-6);
}

#[test]
fn young_towns_build_cottages_and_land_value_decides_density() {
    let mut w = World::new(9);
    let cheap = at(30, 30);
    let dear = at(31, 30);
    for i in [cheap, dear] {
        w.tiles[i].kind = Kind::Lot(Zone::Res);
        w.tiles[i].desir = 0.6;
    }
    w.tiles[cheap].land_value = 0.1;
    w.tiles[dear].land_value = 0.5;
    assert_eq!(w.home_for(cheap, false), BKind::Cottage);
    assert_eq!(w.home_for(dear, false), BKind::Rowhouse);
    w.tiles[dear].land_value = 0.8;
    assert_eq!(w.home_for(dear, false), BKind::Tenement);
    assert_eq!(w.home_for(cheap, true), BKind::Detached, "motor-age sprawl");
    // Nobody builds dense where nobody wants to live.
    w.tiles[dear].desir = 0.2;
    assert_eq!(w.home_for(dear, false), BKind::Cottage);
}

#[test]
fn full_cottages_on_rising_land_give_way_to_rowhouses_while_the_edges_stay_loose() {
    let mut w = World::new(9);
    let (core, edge) = (at(30, 30), at(40, 30));
    for (i, lv) in [(core, 0.5), (edge, 0.1)] {
        w.tiles[i].kind = Kind::Lot(Zone::Res);
        w.tiles[i].desir = 0.6;
        w.tiles[i].land_value = lv;
        let mut b = Building::new(BKind::Cottage);
        b.occ = b.cap;
        b.age_months = 60;
        w.tiles[i].building = Some(b);
    }
    for _ in 0..200 {
        w.housing_demand = 30.0;
        w.densify();
    }
    assert_eq!(w.tiles[core].building.as_ref().unwrap().kind, BKind::Rowhouse);
    assert_eq!(w.tiles[core].building.as_ref().unwrap().occ, 6, "the cottagers stay");
    assert_eq!(w.tiles[edge].building.as_ref().unwrap().kind, BKind::Cottage);
    assert!(w.infill_total >= 1);
    // A young house isn't torn down, however dear the land.
    let young = at(30, 32);
    w.tiles[young].kind = Kind::Lot(Zone::Res);
    w.tiles[young].desir = 0.6;
    w.tiles[young].land_value = 0.9;
    let mut b = Building::new(BKind::Cottage);
    b.occ = b.cap;
    w.tiles[young].building = Some(b);
    for _ in 0..100 {
        w.housing_demand = 30.0;
        w.densify();
    }
    assert_eq!(w.tiles[young].building.as_ref().unwrap().kind, BKind::Cottage);
}

#[test]
fn land_is_worth_more_by_the_depot_and_the_tram() {
    let mut w = World::new(9);
    w.apply(Tool::Depot, &[at(20, 25)]);
    let near = at(21, 24);
    let far = at(40, 24);
    for i in [near, far] {
        w.tiles[i].kind = Kind::Lot(Zone::Res);
        w.tiles[i].desir = 0.5;
    }
    w.compute_land_value();
    assert!(w.tiles[near].land_value > w.tiles[far].land_value + 0.2, "{} vs {}", w.tiles[near].land_value, w.tiles[far].land_value);
}

#[test]
fn services_fall_behind_and_modernising_costs_twice() {
    let mut w = World::new(1);
    w.money = 1e9;
    w.apply(Tool::Road, &rect(14, 34, 60, 34));
    w.apply(Tool::Zone(Zone::Res), &rect(2, 33, 60, 33));
    w.fire_unlocked = true;
    let fire = at(20, 35);
    w.apply(Tool::Service(SKind::Fire), &[fire]);
    assert_eq!(w.tiles[fire].kind, Kind::Service(SKind::Fire));
    assert_eq!(w.tiles[fire].tech, 0);
    let cover = |w: &mut World| {
        services_month(w);
        w.tiles[at(20, 33)].fire_cov
    };
    let new = cover(&mut w);
    w.month = (1916 - START_YEAR) as u32 * 12;
    assert_eq!(w.behind(fire), 2);
    let old = cover(&mut w);
    assert!(old < new * 0.6, "two eras behind: {new} -> {old}");
    assert!(!w.motorised(fire), "still horse-drawn");
    assert!(w.backwardness() > 0.3, "the town has a backward reputation: {}", w.backwardness());
    let cost = w.modernise_cost(fire);
    assert_eq!(cost, modern::MODERNISE_SHARE * SKind::Fire.build_cost() * 2.0);
    let before = w.money;
    let p = w.apply(Tool::Service(SKind::Fire), &[fire]);
    assert_eq!(p.ops, vec![Op::Modernise(fire)]);
    assert!((before - w.money - cost).abs() < 1e-6);
    assert!(w.motorised(fire));
    assert!(cover(&mut w) > old);
    let (_, svc, _, _) = w.modernise_bill();
    assert_eq!(svc, 0);
    // ... and modern engines cost more to run.
    assert!(modern::TECH_UPKEEP[2] > modern::TECH_UPKEEP[0]);
    let note = w.apply(Tool::Service(SKind::Fire), &[fire]).note.unwrap();
    assert!(note.contains("up to date"), "{note}");
}

#[test]
fn dirt_streets_drag_down_the_motor_age_until_paved() {
    let mut w = World::new(1);
    w.money = 1e9;
    w.apply(Tool::Road, &rect(14, 34, 60, 34));
    let lot = at(30, 33);
    w.tiles[lot].kind = Kind::Lot(Zone::Res);
    assert_eq!(w.frontage_surface(lot), Some(modern::DIRT));
    // Before 1915 the best paving is setts.
    let p = w.apply(Tool::Road, &[at(30, 34)]);
    assert_eq!(p.ops, vec![Op::Pave(at(30, 34), modern::SETTS)]);
    assert_eq!(w.frontage_surface(lot), Some(modern::SETTS));
    w.month = (1925 - START_YEAR) as u32 * 12;
    let p = w.apply(Tool::Road, &[at(30, 34), at(31, 34)]);
    assert_eq!(p.ops.len(), 2, "both repaved to asphalt");
    assert_eq!(w.road_surface(at(30, 34)), modern::ASPHALT);
    assert!(w.apply(Tool::Road, &[at(30, 34)]).ops.is_empty(), "already asphalt");
    // The bill counts what's left.
    let (cost, _, bad, roads) = w.modernise_bill();
    assert!(bad > 0 && bad < roads && cost > 0.0);
}

#[test]
fn a_month_takes_several_steps_and_homes_go_up_between() {
    let mut w = World::new(1);
    demo_town(&mut w);
    w.tick();
    w.step(); // a new month begins
    let m = w.month;
    let homes = |w: &World| w.tiles.iter().filter(|t| t.building.as_ref().is_some_and(|b| b.kind.zone() == Zone::Res)).count();
    let before = homes(&w);
    let money = w.money;
    for _ in 0..STEPS_PER_MONTH - 1 {
        w.step();
        assert_eq!(w.month, m, "the calendar waits for the month's steps");
    }
    assert!(homes(&w) > before, "builders keep working between months");
    assert_eq!(w.money, money, "the books are kept monthly");
    w.step();
    assert_eq!(w.month, m + 1);
    assert!(w.month_progress().abs() < 1e-6);
}

#[test]
fn ledger_lines_add_up_to_the_books() {
    let mut w = World::new(1);
    demo_town(&mut w);
    for _ in 0..24 {
        w.tick();
    }
    let l = &w.ledger;
    assert!((l.income() - w.stats.income).abs() < 1e-6 && (l.expenses() - w.stats.expenses).abs() < 1e-6);
    let sum: f64 = l.lines().iter().map(|(_, v)| v).sum();
    assert!((sum - (w.stats.income - w.stats.expenses)).abs() < 6.0, "only lines under $0.50 are left out");
}

#[test]
fn dollars_read_well() {
    use finance::dollars;
    assert_eq!(dollars(-2267.4), "-$2,267");
    assert_eq!(dollars(-0.2), "$0");
    assert_eq!(dollars(1_234_567.0), "$1,234,567");
    assert_eq!(dollars(999.0), "$999");
}

#[test]
fn a_new_town_owns_the_middle_and_buys_land_next_to_it() {
    let mut w = World::generated(3);
    w.money = 1e6;
    assert!(w.owns(at(32, 32)) && !w.owns(at(2, 2)));
    // Can't zone land the town doesn't own.
    let p = w.apply(Tool::Zone(Zone::Farm), &[at(2, 2)]);
    assert!(p.ops.is_empty() && p.note.unwrap().contains("buy it first"));
    // A corner parcel isn't next to the middle; the one west of it is.
    assert!(w.land_refused(land::parcel_of(at(2, 2))).is_some());
    let west = at(8, 20);
    let c0 = w.land_cost();
    let m0 = w.money;
    let p = w.apply(Tool::BuyLand, &[west]);
    assert!(!p.ops.is_empty(), "{:?}", p.note);
    assert!(w.owns(west) && w.money == m0 - c0);
    assert!(w.land_cost() > c0, "each parcel costs more");
    // Now the corner above it is next to town land.
    assert!(w.land_refused(land::parcel_of(at(2, 2))).is_none());
}

#[test]
fn each_era_allows_more_land_and_the_last_has_no_cap() {
    let mut w = World::generated(3);
    w.money = 1e9;
    let buy_all = |w: &mut World| {
        for _ in 0..land::PW + land::PH {
            for p in 0..land::PW * land::PH {
                let i = land::parcel_tiles(p).next().unwrap();
                if w.land_refused(p).is_none() {
                    w.apply(Tool::BuyLand, &[i]);
                }
            }
        }
    };
    for era in [Era::Rail, Era::Motor, Era::Postwar, Era::Modern, Era::Edge] {
        while w.era() != era {
            w.month += 12;
        }
        buy_all(&mut w);
        assert_eq!(w.land_bought, land::purchase_cap(era).unwrap().min((land::PW * land::PH - 4) as u32), "{era:?}");
    }
    while w.era() != Era::Return {
        w.month += 12;
    }
    assert!(land::purchase_cap(Era::Return).is_none());
    buy_all(&mut w);
    assert!(w.owned.iter().all(|&o| o));
}

#[test]
fn each_new_era_puts_services_a_generation_behind() {
    let mut w = World::new(1);
    w.money = 1e6;
    w.apply(Tool::Road, &rect(4, 34, 12, 34));
    w.month = ((1944 - START_YEAR) * 12) as u32;
    w.fire_unlocked = true;
    w.apply(Tool::Service(SKind::Fire), &[at(6, 35)]);
    assert_eq!(w.tiles[at(6, 35)].kind, Kind::Service(SKind::Fire));
    w.apply(Tool::Service(SKind::Waterworks), &[at(9, 35)]);
    let fire = at(6, 35);
    let water = at(9, 35);
    assert_eq!(w.behind(fire), 0);
    w.month = ((POSTWAR_YEAR - START_YEAR) * 12) as u32;
    assert_eq!(w.era(), Era::Postwar);
    assert_eq!(w.behind(fire), 1, "radio dispatch makes 1915 engines old");
    assert_eq!(w.behind(water), 0, "the treatment plant is still the best there is");
    assert!(w.modernise_cost(fire) > 0.0);
    w.month = ((MODERN_YEAR - START_YEAR) * 12) as u32;
    assert_eq!(w.behind(fire), 2);
    w.apply(Tool::Service(SKind::Fire), &[fire]);
    assert_eq!(w.behind(fire), 0);
    assert!(w.car_share() > 0.85);
    assert!(modern::tech_name(SKind::Police, w.tiles[fire].tech).len() > 0);
}

#[test]
fn streets_wear_unless_the_repair_crews_are_paid() {
    let mut full = World::new(1);
    demo_town(&mut full);
    let mut cut = World::from_json(&full.to_json()).unwrap();
    cut.adjust_service_budget(-1);
    cut.adjust_service_budget(-1);
    assert_eq!(cut.service_budget, 0.5);
    for _ in 0..60 {
        full.tick();
        cut.tick();
    }
    assert!(full.ledger().repairs > 0.0, "repairs are paid for");
    assert!(cut.ledger().repairs < full.ledger().repairs);
    assert!(full.worn_share() < 0.01, "full budget holds the streets: {}", full.worn_share());
    let avg = |w: &World| {
        let r: Vec<f32> = w.tiles.iter().filter(|t| t.kind == Kind::Road).map(|t| t.wear).collect();
        r.iter().sum::<f32>() / r.len() as f32
    };
    assert!(avg(&cut) > 0.1 && avg(&cut) > 5.0 * avg(&full), "cut {} full {}", avg(&cut), avg(&full));
    // Repaving puts a street back as new.
    let i = (0..N).find(|&i| cut.tiles[i].kind == Kind::Road && cut.tiles[i].wear > 0.1 && cut.tiles[i].paved == 0).unwrap();
    cut.money = 1e6;
    cut.apply(Tool::Road, &[i]);
    assert_eq!(cut.tiles[i].wear, 0.0);
}

#[test]
fn high_taxes_drive_people_off_even_in_a_healthy_town() {
    let mut base = World::new(1);
    demo_town(&mut base);
    for _ in 0..84 {
        base.tick();
    }
    let mut high = World::from_json(&base.to_json()).unwrap();
    for _ in 0..6 {
        high.adjust_tax(1.0);
    }
    let mut low = World::from_json(&base.to_json()).unwrap();
    for _ in 0..3 {
        low.adjust_tax(-1.0);
    }
    for _ in 0..36 {
        base.tick();
        high.tick();
        low.tick();
    }
    let (b, h, l) = (base.population(), high.population(), low.population());
    assert!((h as f32) < b as f32 * 0.93, "16% should cost people: {h} vs {b}");
    assert!(l >= b, "8% draws people: {l} vs {b}");
}

#[test]
fn malls_rise_drain_main_street_die_and_are_redeveloped() {
    let mut w = World::new(1);
    demo_town(&mut w);
    w.money = 1e6;
    // Too early for a mall.
    let spot = (0..N).find(|&i| w.plan(Tool::Service(SKind::Police), &[i]).note.is_none() && !w.plan(Tool::Service(SKind::Police), &[i]).ops.is_empty()).unwrap();
    assert!(w.tool_locked(Tool::Service(SKind::Mall)).is_some());
    w.month = ((1962 - START_YEAR) * 12) as u32;
    assert!(w.tool_locked(Tool::Service(SKind::Mall)).is_none());
    let p = w.apply(Tool::Service(SKind::Mall), &[spot]);
    assert!(!p.ops.is_empty(), "{:?}", p.note);
    // Shops near it lose trade while it thrives.
    let shop = (0..N).find(|&i| w.tiles[i].zone() == Some(Zone::Com) && {
        let (x, y) = ((i % W) as i32, (i / W) as i32);
        (x - (spot % W) as i32).abs().max((y - (spot / W) as i32).abs()) <= 8
    });
    let malls = w.malls();
    if let Some(s) = shop {
        assert!(w.mall_desir(s, &malls) < 0.0, "main street drained");
    }
    w.month = ((1985 - START_YEAR) * 12) as u32;
    assert!(w.mall_jobs() == SKind::Mall.staff() && !w.mall_dead());
    // Still trading: the tool won't redevelop it.
    assert!(w.plan(Tool::Service(SKind::Mall), &[spot]).ops.is_empty());
    w.month = ((2010 - START_YEAR) * 12) as u32;
    assert!(w.mall_dead() && w.mall_jobs() < SKind::Mall.staff() / 2);
    let p = w.apply(Tool::Service(SKind::Mall), &[spot]);
    assert!(!p.ops.is_empty(), "{:?}", p.note);
    assert_eq!(w.service_at(spot), Some(SKind::TownCentre));
    // The town centre keeps the mall's footprint.
    let a = w.anchor(spot);
    assert_eq!((w.site_of(a).w * w.site_of(a).h), 6);
}

#[test]
fn big_services_cover_several_tiles_and_go_as_one() {
    let mut w = grown_demo(1, 1905);
    w.money = 1e6;
    w.college_unlocked = true;
    // A college takes two by two, facing a road from any side.
    // Near the most jobless, who take its jobs.
    let jobless = jobless_home(&w);
    let spot = (0..N)
        .filter(|&i| manhattan(i, jobless) < 12)
        .filter(|&i| w.plan(Tool::Service(SKind::College), &[i]).note.is_none() && !w.plan(Tool::Service(SKind::College), &[i]).ops.is_empty())
        .min_by_key(|&i| manhattan(i, jobless))
        .unwrap();
    let p = w.apply(Tool::Service(SKind::College), &[spot]);
    let site = p.site.unwrap();
    assert_eq!((site.w, site.h), (2, 2));
    let tiles: Vec<usize> = site.tiles().collect();
    assert!(tiles.contains(&spot));
    assert_eq!(tiles.iter().filter(|&&i| w.tiles[i].kind == Kind::Service(SKind::College)).count(), 1);
    assert!(tiles.iter().all(|&i| w.service_at(i) == Some(SKind::College) && w.anchor(i) == site.anchor));
    for _ in 0..3 * STEPS_PER_MONTH {
        w.tick();
        if w.tiles[site.anchor].staff > 0 {
            break;
        }
    }
    let t = &w.tiles[site.anchor];
    assert!(t.connected && t.staff > 0, "staffed from its frontage: {} {} {} {:?} emp {}/{}", t.connected, t.eff_jobs, t.staff, site, w.stats.employed, w.stats.pop);
    // Bulldozing any tile of it clears the lot.
    let last = *tiles.last().unwrap();
    let p = w.apply(Tool::Bulldoze, &[last]);
    assert_eq!(p.ops.len(), 4);
    assert!(tiles.iter().all(|&i| w.tiles[i].kind == Kind::Empty && w.tiles[i].foot == [0, 0]));
    // Turned, a school runs the other way.
    w.month = ((1925 - START_YEAR) * 12) as u32;
    w.fire_unlocked = true;
    w.turn = true;
    if let Some(c) = (0..N).find(|&i| w.plan(Tool::Service(SKind::School), &[i]).site.is_some_and(|s| s.anchor == i && s.w == 1)) {
        assert_eq!(w.plan(Tool::Service(SKind::School), &[c]).site.unwrap().h, 2);
    }
    // A footprint never takes part of a built lot.
    w.turn = false;
    for i in 0..N {
        if let Some(s) = w.plan(Tool::Service(SKind::Hospital), &[i]).site {
            assert!(s.tiles().all(|j| w.tiles[j].building.is_none() && !w.tiles[j].kind.is_road()));
        }
    }
}




#[test]
fn an_old_64x64_save_loads_into_the_middle_of_the_bigger_map() {
    // A town saved by the 64x64 game: a few tiles of it, as JSON.
    let mut small = World::new(5);
    demo_town(&mut small);
    for _ in 0..24 {
        small.tick();
    }
    let pop = small.population();
    let mut v: serde_json::Value = serde_json::from_str(&small.to_json()).unwrap();
    let tiles = v["tiles"].as_array().unwrap().clone();
    let old_index = |i: u64| -> u64 { (i % W as u64 - OX as u64) + (i / W as u64 - OY as u64) * VW as u64 };
    let cut: Vec<serde_json::Value> = (0..VH)
        .flat_map(|y| (0..VW).map(move |x| (x, y)))
        .map(|(x, y)| {
            // In the old save, tile numbers counted on the 64-wide map.
            let mut t = tiles[at(x, y)].clone();
            if let Some(a) = t["kind"].get("Annex").and_then(|a| a.as_u64()) {
                t["kind"]["Annex"] = old_index(a).into();
            }
            if let Some(c) = t["building"].get_mut("crew").filter(|c| !c.is_null()) {
                let st = c[0].as_u64().unwrap();
                c[0] = old_index(st).into();
            }
            t
        })
        .collect();
    v["tiles"] = serde_json::Value::Array(cut);
    v["owned"] = serde_json::json!(vec![true; 16]);
    v["offer"] = serde_json::Value::Null;
    let w = World::from_json(&v.to_string()).unwrap();
    assert_eq!(w.tiles.len(), N);
    assert_eq!(w.population(), pop, "every home where it was");
    assert_eq!(w.tiles[at(30, 25)].kind, Kind::Depot);
    // The railway and the sea run on to the new edges; the valley is owned.
    assert!(w.tiles[idx(0, OY + 26)].kind.is_rail() && w.tiles[idx(W - 1, OY + 26)].kind.is_rail());
    assert_eq!(w.tiles[idx(OX + 10, H - 1)].kind, Kind::Water);
    assert!(w.owns(at(0, 0)) && !w.owns(idx(0, 0)));
}

#[test]
fn reports_keep_a_record_every_month_and_sum_the_years_books() {
    let mut w = World::new(42);
    demo_town(&mut w);
    let start = w.month;
    while w.month < start + 30 {
        w.tick();
    }
    let r = &w.records;
    assert_eq!(r.len(), 30, "a record a month");
    assert!(r.windows(2).all(|p| p[1].month == p[0].month + 1));
    // A whole year's books are twelve months of ledgers.
    let y = (START_YEAR + (start / 12) as i32 + 1 - START_YEAR) as usize;
    let year: f32 = r.iter().filter(|x| x.month / 12 == y as u32).map(|x| x.income).sum();
    assert!((w.books[y].income() as f32 - year).abs() < 1.0, "{} vs {year}", w.books[y].income());
    assert!(!w.report_card().is_empty());
    // They survive a save.
    let b = World::from_json(&w.to_json()).expect("loads");
    assert_eq!(b.records.len(), 30);
    assert_eq!(b.books.len(), w.books.len());
}

#[test]
fn sewers_drain_into_the_river_and_foul_the_intakes_downstream() {
    let (mut w, deep) = water_town();
    // A second waterworks on the riverbank downstream (east) of the street.
    w.apply(Tool::Road, &[at(42, 51), at(42, 52), at(42, 53)]);
    let river_works = at(40, 51);
    let p = w.apply(Tool::Service(SKind::Waterworks), &[river_works]);
    assert!(p.note.is_none(), "{:?}", p.note);
    w.tiles[river_works].eff_jobs = 10;
    w.tiles[river_works].staff = 10;
    let tap = at(44, 53);
    w.tiles[tap].kind = Kind::Lot(Zone::Res);
    w.tiles[tap].building = Some(Building::new(BKind::Cottage));
    for x in [28, 34] {
        for y in [53, 55] {
            w.tiles[at(x, y)].building.as_mut().unwrap().occ = 400;
        }
    }
    w.compute_sewers();
    w.compute_water();
    assert_eq!(w.intake(deep), sewers::Intake::DeepWells, "no river beside it");
    assert!(matches!(w.intake(river_works), sewers::Intake::Fresh(_)));
    let (q0, deep_q) = (w.tiles[tap].water_q, w.tiles[at(28, 53)].water_q);
    assert!(q0 > 0.4);
    let home = at(28, 53);
    let risk0 = w.water_risk(at(34, 55));
    // A sewer that reaches no water drains nothing.
    let street: Vec<usize> = (24..=36).map(|x| at(x, 54)).collect();
    let p = w.apply(Tool::Sewer, &street);
    assert!(p.note.as_deref().is_some_and(|n| n.contains("nowhere")), "{:?}", p.note);
    w.compute_sewers();
    assert!(!w.tiles[home].sewered && w.discharges.is_empty());
    // Run it out to the river upstream of the intake.
    let lane = [at(30, 51), at(30, 52), at(30, 53)];
    w.apply(Tool::Road, &lane);
    w.apply(Tool::Sewer, &lane);
    w.compute_sewers();
    w.compute_water();
    assert!(w.tiles[home].sewered && w.tiles[at(34, 55)].sewered);
    assert_eq!(w.discharges.len(), 1);
    assert!(!w.discharges[0].treated);
    assert!(w.water_risk(at(34, 55)) < risk0 * 0.7, "no privies by the well");
    let q1 = w.tiles[tap].water_q;
    assert!(q1 < q0 * 0.6, "sewage in the intake: {q0} -> {q1}");
    assert!((w.tiles[home].water_q - deep_q).abs() < 1e-6, "deep wells don't drink the river");
    // Sewage works come in 1915, on the water, and treat it.
    let site = at(31, 51);
    assert!(w.plan(Tool::Service(SKind::SewageWorks), &[site]).ops.is_empty());
    w.month = ((sewers::SEWAGE_WORKS_YEAR - START_YEAR) * 12) as u32;
    let p = w.apply(Tool::Service(SKind::SewageWorks), &[site]);
    assert!(p.note.is_none(), "{:?}", p.note);
    w.tiles[site].staff = SKind::SewageWorks.staff();
    w.compute_sewers();
    w.compute_water();
    assert!(w.discharges[0].treated);
    assert!(w.tiles[tap].water_q > q1 + (q0 - q1) * 0.7, "treated: {q1} -> {}", w.tiles[tap].water_q);
    // Upstream of an outfall the river is clean.
    assert_eq!(w.sewage_at(at(20, 50)), 0.0);
}

/// The home with the most residents out of work.
fn jobless_home(w: &World) -> usize {
    (0..N)
        .filter(|&i| w.tiles[i].building.as_ref().is_some_and(|b| b.kind.zone() == Zone::Res && !b.abandoned))
        .max_by_key(|&i| w.tiles[i].building.as_ref().unwrap().occ.saturating_sub(w.tiles[i].employed))
        .unwrap()
}

#[test]
fn streetcar_suburbs_grow_out_along_the_lines() {
    let w = grown_demo(1, 1912);
    let subs: Vec<usize> = (0..N).filter(|&i| w.tiles[i].building.as_ref().is_some_and(|b| b.suburb)).collect();
    assert!(!subs.is_empty(), "the demo town's tram lines grow suburbs");
    let depots: Vec<usize> = (0..N).filter(|&i| w.tiles[i].kind == Kind::Depot).collect();
    for &i in &subs {
        let b = w.tiles[i].building.as_ref().unwrap();
        assert_eq!(b.kind, BKind::Cottage);
        assert!(b.cap >= density::SUBURB_CAP, "roomier than a cottage");
        assert!(within(i, 1).any(|(j, _)| w.tiles[j].streetcar), "on the line");
        assert!(depots.iter().all(|&d| manhattan(d, i) >= density::SUBURB_FROM_DEPOT), "out of walking reach of the depot");
    }
    // Near the depot, homes are the ordinary kind.
    assert!((0..N).any(|i| w.tiles[i].building.as_ref().is_some_and(|b| b.kind.zone() == Zone::Res && !b.suburb)));
    assert!(w.log.iter().any(|m| m.contains("streetcar suburb")));
}

#[test]
fn raised_rail_lifts_the_line_over_roads_and_water() {
    let mut w = World::new(1);
    w.money = 1e6;
    w.apply(Tool::Road, &rect(20, 20, 20, 32));
    let x = at(20, 26);
    assert_eq!(w.tiles[x].kind, Kind::Crossing);
    w.month = ((SHIFT_YEAR + 5 - START_YEAR) * 12) as u32;
    w.refresh_network();
    w.build_net();
    let level = w.net.car_cost[x];
    // Raise the main line from x=12 to x=28.
    let line: Vec<usize> = (12..=28).map(|x| at(x, 26)).collect();
    let p = w.apply(Tool::ElevatedRail, &line);
    assert!(p.note.is_none(), "{:?}", p.note);
    assert!(w.tiles[x].rail_deck.is_some_and(|d| d >= DECK_CLEARANCE - 0.01), "high over the road");
    assert_eq!(w.tiles[x].kind, Kind::Crossing, "the road still passes");
    assert!(w.tiles[at(12, 26)].rail_deck.is_none() && w.tiles[at(28, 26)].rail_deck.is_none(), "ramps meet the ground");
    w.build_net();
    assert!(w.net.car_cost[x] < level, "no level crossing: {level} -> {}", w.net.car_cost[x]);
    // The line still runs end to end.
    let reach = w.rail_reach();
    assert!(line.iter().all(|&i| reach[i].is_some()));
    // Bulldozing a viaduct tile takes the viaduct with it.
    w.apply(Tool::Bulldoze, &[at(16, 26)]);
    assert!(w.tiles[at(16, 26)].rail_deck.is_none());
    // Across a river: a railway bridge.
    let mut r = river_world();
    let span: Vec<usize> = (44..=56).map(|y| at(30, y)).collect();
    let p = r.apply(Tool::ElevatedRail, &span);
    assert!(p.note.is_none(), "{:?}", p.note);
    let b = &r.tiles[at(30, 50)];
    assert!(b.kind == Kind::Rail && b.bridge && b.rail_deck.is_some());
    assert!(r.plan_upkeep(&[Op::RailDeck(at(31, 47), 0.5)]) > 0.0);
}

/// `farm_town` with a branch line and a country lane north of the river,
/// and (if asked) a staffed grain elevator between them by the fields.
fn elevator_town(elevator: bool) -> World {
    let mut w = farm_town();
    for x in 0..=OX + 14 {
        w.tiles[idx(x, OY + 48)].kind = Kind::Rail;
    }
    let lane: Vec<usize> = (0..=OX + 14).map(|x| idx(x, OY + 46)).collect();
    w.apply(Tool::Road, &lane);
    if elevator {
        let p = w.apply(Tool::Service(SKind::GrainElevator), &[at(10, 47)]);
        assert!(p.note.is_none(), "{:?}", p.note);
    }
    w.refresh_network();
    if elevator {
        w.tiles[at(10, 47)].staff = SKind::GrainElevator.staff();
    }
    w
}

#[test]
fn the_farm_crisis_forecloses_farms_an_elevator_carries_them() {
    use farms::*;
    assert!((farm_price(1925.0) - 0.75).abs() < 0.01 && farm_price(1932.6) < 0.45 && farm_price(1943.5) > 1.0);
    // An elevator must stand by the railway.
    let mut w = elevator_town(false);
    assert!(w.plan(Tool::Service(SKind::GrainElevator), &[at(10, 45)]).note.is_some_and(|n| n.contains("railway")));
    let mut e = elevator_town(true);
    assert_eq!(e.elevators(), vec![at(10, 47)]);
    let mut st = Stats::default();
    for k in [&mut w, &mut e] {
        k.month = (1932 - START_YEAR) as u32 * 12 + 1;
        for _ in 0..3 {
            k.farm_month(&mut st);
        }
    }
    assert!(e.food_income > w.food_income * 1.3, "the elevator pays better and holds for a better price: {} vs {}", e.food_income, w.food_income);
    // Spring 1932: the bank comes for the farms without an elevator.
    for k in [&mut w, &mut e] {
        k.month = (1932 - START_YEAR) as u32 * 12 + 2;
        for _ in 0..12 {
            k.farm_crisis();
        }
    }
    assert!(w.farms_foreclosed > 0, "foreclosures");
    assert!(w.tiles.iter().any(|t| t.building.as_ref().is_some_and(|b| b.kind == BKind::Farm && b.abandoned)));
    assert_eq!(e.farms_foreclosed, 0, "the elevator's farms hold on");
    // Federal payments while the AAA runs.
    e.month = (1935 - START_YEAR) as u32 * 12;
    assert!(e.farm_aid() > 0.0);
    e.month = (1925 - START_YEAR) as u32 * 12;
    assert_eq!(e.farm_aid(), 0.0);
    // The Dust Bowl: a dry summer away from the river.
    let field = (4..12).flat_map(|x| (51..54).map(move |y| at(x, y))).find(|&i| crop_of(i) != Crop::Farmstead && e.tiles[i].connected).unwrap();
    e.month = (1933 - START_YEAR) as u32 * 12 + 6;
    let wet = e.farm_output(field);
    e.month = (1934 - START_YEAR) as u32 * 12 + 6;
    assert!(e.drought() && e.farm_output(field) < wet * 0.8);
    // Good prices bring the families back.
    w.month = (1944 - START_YEAR) as u32 * 12 + 2;
    for _ in 0..10 {
        w.farm_crisis();
    }
    assert!(!w.tiles.iter().any(|t| t.connected && t.building.as_ref().is_some_and(|b| b.kind == BKind::Farm && b.abandoned)));
}

#[test]
fn busy_neighbouring_lots_merge_into_one_building() {
    let mut w = World::new(1);
    w.money = 1e6;
    w.apply(Tool::Road, &rect(30, 40, 40, 40));
    w.apply(Tool::Zone(Zone::Com), &rect(31, 41, 34, 41));
    let (a, b) = (at(32, 41), at(33, 41));
    for i in [at(31, 41), a, b, at(34, 41)] {
        let mut s = Building::new(BKind::Store);
        s.age_months = 60;
        s.occ = s.cap;
        w.tiles[i].building = Some(s);
        w.tiles[i].land_value = 0.4;
    }
    for i in [a, b] {
        w.tiles[i].land_value = 0.8;
    }
    for i in [a, b] {
        w.tiles[i].connected = true;
    }
    assert_eq!(w.shared_front(a, b), Some((0, -1)));
    for _ in 0..400 {
        w.merge_lots();
        if w.merged_total > 0 {
            break;
        }
    }
    assert_eq!(w.merged_total, 1, "the pair on dear land merges, and only it");
    let m = w.tiles[a].building.as_ref().unwrap();
    assert_eq!((m.wide, m.partner(a)), (1, Some(b)));
    assert_eq!(m.name(), "Department store");
    assert_eq!(m.cap, (BKind::Store.capacity() as f32 * 2.0 * merge::MERGE_BONUS).round() as u16);
    assert!(m.occ >= 2 * BKind::Store.capacity() - 1, "everyone kept on");
    assert!(w.tiles[b].building.is_none() && w.tiles[b].joined == Some(a as u16));
    assert!(w.building_at(b).is_some() && w.built(b) && !w.empty_land(b));
    // Nothing else grows on the far lot, and it survives save and load.
    let mut w = World::from_json(&w.to_json()).unwrap();
    w.fix_joins();
    assert_eq!(w.tiles[b].joined, Some(a as u16));
    assert_eq!(w.tiles[a].building.as_ref().unwrap().wide, 1);
    // Levels keep the bonus.
    let mut l = w.tiles[a].building.clone().unwrap();
    l.level = 2;
    assert!(l.level_cap() > level_capacity(BKind::Store, 2) * 2);
    // Bulldozing either half takes the whole building down.
    let p = w.plan(Tool::Bulldoze, &[b]);
    assert!(p.jobs_lost > 0);
    w.apply(Tool::Bulldoze, &[b]);
    assert!(w.tiles[a].building.is_none() && w.tiles[b].joined.is_none());
    assert!(matches!(w.tiles[b].kind, Kind::Lot(Zone::Com)), "zoning kept");
}

#[test]
fn a_merged_building_that_loses_half_its_land_shrinks() {
    let mut w = World::new(1);
    let (a, b) = (at(32, 41), at(33, 41));
    for i in [a, b] {
        w.tiles[i].kind = Kind::Lot(Zone::Res);
    }
    let mut m = Building::new(BKind::Tenement);
    m.wide = 1;
    m.cap = m.level_cap();
    m.occ = m.cap;
    w.tiles[a].building = Some(m);
    w.tiles[b].joined = Some(a as u16);
    // A freeway takes the far lot.
    w.tiles[b].kind = Kind::Road;
    w.fix_joins();
    let m = w.tiles[a].building.as_ref().unwrap();
    assert_eq!((m.wide, m.cap), (0, level_capacity(BKind::Tenement, 1)));
    assert!(w.tiles[b].joined.is_none());
}

/// Two houses of `kind` side by side on a street, settled and full.
fn pair_on_street(kind: BKind, lv: f32, desir: f32) -> (World, usize, usize) {
    let mut w = World::new(1);
    w.money = 1e6;
    w.apply(Tool::Road, &rect(30, 40, 40, 40));
    w.apply(Tool::Zone(Zone::Res), &rect(32, 41, 33, 41));
    let (a, b) = (at(32, 41), at(33, 41));
    for i in [a, b] {
        let mut h = Building::new(kind);
        h.age_months = 60;
        h.occ = h.cap;
        w.tiles[i].building = Some(h);
        w.tiles[i].land_value = lv;
        w.tiles[i].desir = desir;
        w.tiles[i].connected = true;
    }
    (w, a, b)
}

fn merge_soon(w: &mut World) {
    for _ in 0..400 {
        w.merge_lots();
        if w.merged_total > 0 {
            break;
        }
    }
}

#[test]
fn homes_grow_by_wealth_into_villas_or_by_density_into_blocks() {
    // The best street: two cottages become one villa for fewer people.
    let (mut w, a, _) = pair_on_street(BKind::Cottage, 0.6, 0.8);
    let before = w.housing_demand;
    merge_soon(&mut w);
    let v = w.tiles[a].building.clone().unwrap();
    assert!(v.villa() && v.name() == "Villa");
    assert!(v.cap < 2 * BKind::Cottage.capacity() && v.cap > BKind::Cottage.capacity(), "bigger house, lower density: {}", v.cap);
    assert!(w.housing_demand > before, "the households it has no room for look elsewhere");
    let tax = |w: &World| w.ledger().homes;
    let (mut plain, _, _) = pair_on_street(BKind::Cottage, 0.6, 0.8);
    plain.stats = w.stats.clone();
    assert!(tax(&w) > tax(&plain), "the villa pays more than the two cottages: {} vs {}", tax(&w), tax(&plain));
    // A plain street doesn't turn into villas...
    let (mut w, a, _) = pair_on_street(BKind::Cottage, 0.6, 0.4);
    for _ in 0..200 {
        w.merge_lots();
    }
    assert_eq!(w.merged_total, 0);
    // ...and rowhouses merge into a block only when people need homes.
    let (mut w, _, _) = pair_on_street(BKind::Rowhouse, 0.42, 0.5);
    w.housing_demand = 0.0;
    w.stats.vacancy = 0.2;
    for _ in 0..200 {
        w.merge_lots();
    }
    assert_eq!(w.merged_total, 0, "no demand, no block");
    w.housing_demand = 40.0;
    merge_soon(&mut w);
    let blk = w.tiles[a].building.as_ref().unwrap();
    assert_eq!(blk.name(), "Tenement block");
    assert!(blk.cap > 2 * BKind::Rowhouse.capacity());
}

#[test]
fn dense_housing_lowers_neighbouring_land_value_but_shops_do_not() {
    let lv_beside = |k: BKind| {
        let mut w = World::new(1);
        w.apply(Tool::Road, &rect(30, 40, 40, 40));
        w.apply(Tool::Zone(Zone::Res), &rect(32, 41, 34, 41));
        let mut b = Building::new(k);
        b.occ = b.cap;
        w.tiles[at(33, 41)].building = Some(b);
        w.tiles[at(32, 41)].desir = 1.0;
        w.housing_demand = 100.0;
        w.compute_land_value();
        w.tiles[at(32, 41)].land_value
    };
    let cottage = lv_beside(BKind::Cottage);
    let tenement = lv_beside(BKind::Tenement);
    let shop = lv_beside(BKind::Shop);
    assert!(tenement < cottage - 0.02, "a tenement next door: {cottage} -> {tenement}");
    assert!(shop >= cottage, "a shop next door doesn't hurt: {cottage} vs {shop}");
}

#[test]
fn later_eras_build_denser_homes_and_offices_on_dear_land() {
    let mut w = World::new(5);
    let i = at(8, 33);
    w.tiles[at(8, 31)].kind = Kind::Parking; // car-ready
    let pick = |w: &mut World, year: i32, lv: f32| {
        w.month = ((year - 1885) * 12) as u32;
        w.tiles[i].land_value = lv;
        w.tiles[i].desir = 0.6;
        w.home_for(i, true)
    };
    assert_eq!(pick(&mut w, 1930, 0.3), BKind::Detached);
    assert_eq!(pick(&mut w, 1930, 0.62), BKind::Apartment);
    assert_eq!(pick(&mut w, 1950, 0.7), BKind::Garden);
    assert_eq!(pick(&mut w, 1960, 0.9), BKind::Garden, "no towers before 1970");
    assert_eq!(pick(&mut w, 1975, 0.9), BKind::Tower);
    w.tiles[at(8, 31)].kind = Kind::Empty; // not car-ready: townhouses
    assert_eq!(pick(&mut w, 1975, 0.9), BKind::Townhouse);
    // Offices: dense jobs that don't hang on shoppers.
    assert!(BKind::Office.capacity() > 5 * BKind::Store.capacity());
    assert!(!BKind::Office.is_shop() && BKind::Store.is_shop());
    assert_eq!(BKind::Office.zone(), Zone::Com);
}

#[test]
fn expressways_carry_ten_times_a_wide_road_and_cars_join_only_at_interchanges() {
    use crate::traffic::{freeway_ok, FW_LIMITED, FW_NONE, FW_RAMP};
    let mut w = World::new(5);
    w.money = 1e6;
    let line: Vec<usize> = (10..=20).map(|x| at(x, 20)).collect();
    for y in 16..=24 {
        for x in 8..=22 {
            let t = &mut w.tiles[at(x, y)];
            (t.kind, t.building, t.wide) = (Kind::Empty, None, false);
        }
    }
    // A narrow street crosses at x 15, a wide one at x 18.
    for y in (16..=24).filter(|&y| y != 20) {
        for x in [15, 18] {
            w.tiles[at(x, y)].kind = Kind::Road;
            w.tiles[at(x, y)].wide = x == 18;
        }
    }
    w.month = ((1950 - 1885) * 12) as u32;
    assert!(w.tool_locked(Tool::Expressway).is_some(), "not before 1956");
    w.month = ((1960 - 1885) * 12) as u32;
    assert!(w.tool_locked(Tool::Expressway).is_none());
    let m0 = w.money;
    let p = w.apply(Tool::Expressway, &line);
    assert!(!p.ops.is_empty(), "{:?}", p.note);
    assert!(m0 - w.money >= line.len() as f64 * FREEWAY_COST, "dear to build");
    assert_eq!(w.tiles[line[0]].freeway, FW_RAMP);
    assert_eq!(w.tiles[line[10]].freeway, FW_RAMP);
    assert_eq!(w.tiles[at(15, 20)].freeway, FW_LIMITED, "a narrow street is cut");
    assert_eq!(w.tiles[at(18, 20)].freeway, FW_RAMP, "an interchange at the wide road");
    assert!(w.tiles[at(13, 20)].capacity() >= 10.0 * CAP_WIDE);
    assert!(w.tile_upkeep(&w.tiles[at(13, 20)])[0] >= FREEWAY_UPKEEP);
    assert!(!freeway_ok(FW_NONE, FW_LIMITED) && !freeway_ok(FW_LIMITED, FW_NONE));
    assert!(freeway_ok(FW_RAMP, FW_NONE) && freeway_ok(FW_LIMITED, FW_RAMP) && freeway_ok(FW_NONE, FW_NONE));
    // Bulldozed, it's gone.
    w.apply(Tool::Bulldoze, &[at(13, 20)]);
    assert_eq!(w.tiles[at(13, 20)].freeway, 0);
}

#[test]
fn timeline_keeps_a_picture_each_decade_through_a_save() {
    let mut w = World::new(1);
    // Into January 1890 and January 1900 (jumping the calendar between).
    for dec in [1890, 1900] {
        w.month = ((dec - START_YEAR) * 12 - 1) as u32;
        w.tick();
    }
    let years: Vec<i32> = w.timeline.iter().map(|s| START_YEAR + (s.month / 12) as i32).collect();
    assert_eq!(years, vec![1890, 1900]);
    assert_eq!(w.timeline[0].pixels().len(), VW * VH * 3);
    let back = World::decode(&w.encode()).unwrap();
    assert_eq!(back.timeline.len(), 2);
    assert_eq!(back.timeline[1].pixels(), w.timeline[1].pixels());
    // January 1900 has its picture: no second one.
    assert!(!w.wants_snapshot());
}

