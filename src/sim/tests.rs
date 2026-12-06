use super::*;

fn rect(x0: usize, y0: usize, x1: usize, y1: usize) -> Vec<usize> {
    let mut v = Vec::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            v.push(idx(x, y));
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
    w.apply(Tool::Zone(Zone::Res), &[idx(5, 33), idx(5, 50)]);
    assert!(w.tiles[idx(5, 33)].connected, "lot beside the country road");
    assert!(!w.tiles[idx(5, 50)].connected, "lot in the fields");
}

#[test]
fn depot_must_touch_rail_and_connects_streets() {
    let mut w = World::new(1);
    assert!(w.apply(Tool::Depot, &[idx(30, 20)]).ops.is_empty());
    assert!(!w.apply(Tool::Depot, &[idx(30, 25)]).ops.is_empty());
    w.apply(Tool::Road, &rect(30, 18, 30, 24));
    w.apply(Tool::Zone(Zone::Res), &[idx(31, 20)]);
    assert!(w.tiles[idx(31, 20)].connected, "streets connect via the depot");
}

#[test]
fn road_over_rail_is_a_crossing() {
    let mut w = World::new(1);
    w.apply(Tool::Road, &rect(20, 25, 20, 27));
    assert_eq!(w.tiles[idx(20, 26)].kind, Kind::Crossing);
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
    w.apply(Tool::Zone(Zone::Res), &[idx(5, 33)]);
    let mut b = Building::new(BKind::Rowhouse);
    b.occ = 10;
    w.tiles[idx(5, 33)].building = Some(b);
    let money = w.money;
    let p = w.apply(Tool::Bulldoze, &[idx(5, 33)]);
    assert_eq!(p.displaced, 10);
    assert!(w.money < money - 200.0, "compensation is paid");
    assert!(w.tiles[idx(5, 33)].building.is_none());
    assert_eq!(w.tiles[idx(5, 33)].kind, Kind::Lot(Zone::Res), "zoning survives");
}

#[test]
fn displaced_residents_take_vacancies_first() {
    let mut w = World::new(5);
    w.apply(Tool::Zone(Zone::Res), &[idx(5, 33), idx(7, 33)]);
    let mut full = Building::new(BKind::Rowhouse);
    full.occ = 10;
    w.tiles[idx(5, 33)].building = Some(full);
    w.tiles[idx(7, 33)].building = Some(Building::new(BKind::Rowhouse));
    w.tiles[idx(7, 33)].desir = 0.5;
    w.apply(Tool::Bulldoze, &[idx(5, 33)]);
    assert_eq!(w.tiles[idx(7, 33)].building.as_ref().unwrap().occ, 10);
}

#[test]
fn era2_tools_are_locked_until_1915() {
    let mut w = World::new(1);
    assert!(w.plan(Tool::Widen, &[idx(5, 34)]).ops.is_empty());
    w.month = (SHIFT_YEAR - START_YEAR) as u32 * 12;
    assert!(!w.plan(Tool::Widen, &[idx(5, 34)]).ops.is_empty());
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
        w.tiles[idx(x, 33)].building = Some(b);
    }
    let p = w.apply(Tool::Widen, &rect(2, 34, 6, 34));
    assert_eq!(p.displaced, 0, "empty south side is taken");
    for x in 2..=6 {
        assert!(w.tiles[idx(x, 34)].wide);
        assert_eq!(w.tiles[idx(x, 35)].kind, Kind::Verge);
        assert!(w.tiles[idx(x, 33)].building.is_some());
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
    w.apply(Tool::Zone(Zone::Res), &[idx(10, 50)]); // unreachable: nobody moves in
    w.tiles[idx(10, 50)].building = Some(Building::new(BKind::Rowhouse));
    for _ in 0..12 * 20 {
        w.aging();
    }
    let b = w.tiles[idx(10, 50)].building.as_ref().unwrap();
    assert!(b.abandoned, "condition {}", b.condition);
}

#[test]
fn crime_comes_from_vacancy_not_from_density() {
    let mut w = World::new(2);
    w.apply(Tool::Zone(Zone::Res), &[idx(5, 33), idx(9, 33)]);
    let mut full = Building::new(BKind::Tenement);
    full.occ = 32;
    w.tiles[idx(5, 33)].building = Some(full);
    w.tiles[idx(5, 33)].employed = 32;
    let mut empty = Building::new(BKind::Tenement);
    empty.condition = 0.3;
    w.tiles[idx(9, 33)].building = Some(empty);
    w.build_net();
    w.lot_numbers();
    assert!(w.tiles[idx(5, 33)].crime_src < 0.05);
    assert!(w.tiles[idx(9, 33)].crime_src > 0.4);
}

#[test]
fn insolvency_collapses_the_town() {
    let mut w = World::new(1);
    w.money = INSOLVENT_AT - 1.0;
    w.tick();
    assert!(w.collapsed.as_deref().unwrap_or("").starts_with("Insolvent"));
}

#[test]
fn streetcar_beats_walking_on_long_trips() {
    let mut w = World::new(1);
    w.apply(Tool::Road, &rect(14, 34, 40, 34));
    w.build_net();
    let seeds = [(idx(14, 34), traffic::WALK, 0.0)];
    w.search.run(&w.net, &seeds, 1e6, |_, _, _| true);
    let walk = w.search.transit_dist(idx(40, 34));
    w.apply(Tool::Streetcar, &rect(14, 34, 40, 34));
    w.build_net();
    w.search.run(&w.net, &seeds, 1e6, |_, _, _| true);
    let tram = w.search.transit_dist(idx(40, 34));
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
    w.apply(Tool::Depot, &[idx(20, 25)]);
    w.apply(Tool::Road, &drag_cells(Tool::Road, (14, 33), (14, 18)));
    w.apply(Tool::Road, &drag_cells(Tool::Road, (20, 24), (20, 18)));
    for y in [18, 21, 24] {
        w.apply(Tool::Road, &drag_cells(Tool::Road, (10, y), (28, y)));
    }
    w.apply(Tool::Zone(Zone::Ind), &rect(15, 25, 27, 25));
    w.apply(Tool::Zone(Zone::Res), &rect(10, 19, 28, 23));
    assert!(w.money > 8000.0);
    while w.year() < 1930 {
        w.tick();
    }
    assert!(w.collapsed.is_none(), "{:?}", w.collapsed);
    assert!(w.peak_pop > 300);
    assert!(w.stats.pop < w.peak_pop, "a passive player loses people to the motor age");
}
