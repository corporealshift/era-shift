//! The railway as the town uses it, as in the tile game (rail_reach,
//! depots, freight): track joined to the map's edge is live; a depot on
//! live track is a way into town and ships the mills' goods; freight runs
//! from depots out along the track to the edge.

use crate::era;
use crate::game::Game;
use crate::geom::*;
use crate::net::Way;
use crate::plots::Zone;
use crate::route;
use crate::services::{Service, Site};

/// Base distance within which mills ship by a wayside depot (expanded depots
/// and grand stations reach further).
pub const DEPOT_REACH: f32 = 6.0;
/// A depot stands with the track this near its middle (its goods yard
/// runs back to the line).
pub const DEPOT_TRACK: f32 = 2.5;

/// Weekly rail traffic capacity of a station: passengers for passenger
/// stations (`Depot`, `GrandStation`) and freight for freight stations
/// (`FreightDepot`, `RailYard`).
pub fn station_capacity(s: &Site) -> f32 {
    match s.kind {
        Service::Depot => [90.0, 160.0, 220.0, 280.0, 340.0, 400.0, 460.0][s.tech.min(6) as usize] * s.room(),
        Service::GrandStation => 600.0,
        Service::FreightDepot => [120.0, 220.0, 300.0, 380.0, 460.0, 540.0, 620.0][s.tech.min(6) as usize] * s.room(),
        Service::RailYard => 480.0,
        _ => 0.0,
    }
}

/// Service collection radius around a station: freight draw radius for freight
/// stations, or catchment radius for passenger stations.
pub fn station_reach(s: &Site) -> f32 {
    match s.kind {
        Service::FreightDepot => [6.0, 6.8, 7.2, 7.6, 8.0, 8.3, 8.6][s.tech.min(6) as usize] * s.further(),
        Service::RailYard => 7.5,
        Service::Depot => [6.0, 6.5, 7.0, 7.4, 7.8, 8.2, 8.6][s.tech.min(6) as usize] * s.further(),
        Service::GrandStation => 8.0,
        _ => DEPOT_REACH,
    }
}

/// Live traffic load on one railway station this week.
#[derive(Clone, Copy, Debug, Default)]
pub struct StationLoad {
    pub freight: f32,
    pub passengers: f32,
    pub capacity: f32,
    pub reach: f32,
    pub has_street: bool,
    pub is_passenger: bool,
    pub is_freight: bool,
}

impl StationLoad {
    pub fn total(&self) -> f32 {
        self.freight + self.passengers
    }

    pub fn ratio(&self) -> f32 {
        self.total() / self.capacity.max(1.0)
    }

    /// Share of freight a mill ships cleanly through this station (1.0 until
    /// capacity is exceeded, tapering gently when overcrowded).
    pub fn freight_eff(&self) -> f32 {
        let r = self.ratio();
        if r <= 1.0 { 1.0 } else { (1.0 / r).clamp(0.45, 1.0) }
    }
}

/// The live railway: for each node joined by track to the map's edge,
/// the segment toward the edge (u32::MAX at the edge itself).
pub struct Rail {
    pub toward: Vec<Option<u32>>,
}

/// Is p within a unit of the edge of a map of the size given (where a
/// line runs off the map and goes on)?
pub fn on_edge(size: P, p: P) -> bool {
    p[0] < 1.0 || p[1] < 1.0 || p[0] > size[0] - 1.0 || p[1] > size[1] - 1.0
}

impl Rail {
    pub fn new(g: &Game) -> Rail {
        let net = &g.net;
        let mut toward = vec![None; net.nodes.len()];
        let mut at: Vec<Vec<usize>> = vec![Vec::new(); net.nodes.len()];
        for (s, sg) in net.segs.iter().enumerate() {
            if sg.way == Way::Rail {
                at[sg.a].push(s);
                at[sg.b].push(s);
            }
        }
        let mut q = std::collections::VecDeque::new();
        for n in 0..net.nodes.len() {
            if !at[n].is_empty() && on_edge(g.map.size(), net.nodes[n].p) {
                toward[n] = Some(u32::MAX);
                q.push_back(n);
            }
        }
        while let Some(n) = q.pop_front() {
            for &s in &at[n] {
                let m = net.other_node(s, n);
                if toward[m].is_none() {
                    toward[m] = Some(s as u32);
                    q.push_back(m);
                }
            }
        }
        Rail { toward }
    }

    /// Whether track segment s is live.
    pub fn live(&self, g: &Game, s: usize) -> bool {
        let sg = &g.net.segs[s];
        sg.way == Way::Rail && (self.toward[sg.a].is_some() || self.toward[sg.b].is_some())
    }

    /// The segments from node n out to the map's edge.
    pub fn path_out(&self, g: &Game, mut n: usize, mut f: impl FnMut(usize)) {
        let mut guard = 0;
        while let Some(Some(s)) = self.toward.get(n).copied() {
            if s == u32::MAX || guard > g.net.nodes.len() {
                break;
            }
            f(s as usize);
            n = g.net.other_node(s as usize, n);
            guard += 1;
        }
    }

    /// All railway stations (passenger and freight) on live track:
    /// (site index, the track node trains leave by, the segment it stands on).
    pub fn depots(&self, g: &Game) -> Vec<(usize, usize, usize)> {
        g.services
            .iter()
            .enumerate()
            .filter(|(_, s)| s.kind.is_rail_station())
            .filter_map(|(k, s)| {
                let (seg, t, _, _) = g.net.nearest_on(s.centre(), DEPOT_TRACK, |x| x.way == Way::Rail)?;
                if !self.live(g, seg) {
                    return None;
                }
                let sg = &g.net.segs[seg];
                // Leave by whichever end is live (the nearer if both).
                let n = match (self.toward[sg.a].is_some(), self.toward[sg.b].is_some()) {
                    (true, true) => {
                        if t < 0.5 {
                            sg.a
                        } else {
                            sg.b
                        }
                    }
                    (true, false) => sg.a,
                    _ => sg.b,
                };
                Some((k, n, seg))
            })
            .collect()
    }

    /// Passenger railway stations (`Depot`, `GrandStation`) on live track.
    pub fn passenger_depots(&self, g: &Game) -> Vec<(usize, usize, usize)> {
        self.depots(g).into_iter().filter(|&(k, _, _)| g.services[k].kind.is_passenger_station()).collect()
    }

    /// Freight railway stations (`FreightDepot`, `RailYard`) on live track.
    pub fn freight_depots(&self, g: &Game) -> Vec<(usize, usize, usize)> {
        self.depots(g).into_iter().filter(|&(k, _, _)| g.services[k].kind.is_freight_station()).collect()
    }

    /// Current freight and passenger load on every live railway station:
    /// passengers are counted only at passenger stations, freight only at
    /// freight stations.
    pub fn station_loads(&self, g: &Game) -> Vec<(usize, StationLoad)> {
        let live = self.depots(g);
        if live.is_empty() {
            return Vec::new();
        }
        let yf = g.year_f();
        let ts = era::truck_share(yf);
        let cs = era::car_share(yf);
        let ports = g.ports();
        let mut out: Vec<(usize, StationLoad)> = live
            .iter()
            .map(|&(k, _, _)| {
                let s = &g.services[k];
                let is_passenger = s.kind.is_passenger_station();
                let is_freight = s.kind.is_freight_station();
                let has_street = is_passenger && route::spot_near(&g.net, lerp(s.corners[0], s.corners[1], 0.5), 1.6).is_some();
                let annexes = g.rail_annexes_of(k);
                let extra_cap: f32 = annexes.iter().map(|&a| crate::annex::rail_annex_capacity(&g.services[a])).sum();
                let extra_reach: f32 = annexes.iter().map(|&a| crate::annex::rail_annex_reach(g.services[a].kind)).sum();
                (
                    k,
                    StationLoad {
                        freight: 0.0,
                        passengers: 0.0,
                        capacity: station_capacity(s) + extra_cap,
                        reach: (station_reach(s) + extra_reach).min(station_reach(s) + 3.5),
                        has_street,
                        is_passenger,
                        is_freight,
                    },
                )
            })
            .collect();

        // Assign each active mill's rail freight to its nearest live FREIGHT station within reach.
        for p in &g.plots {
            let Some(b) = p.building else { continue };
            if b.zone() != Zone::Ind || b.abandoned || b.occ == 0 {
                continue;
            }
            if ports.iter().any(|&d| dist(d, p.centre) <= DEPOT_REACH) {
                continue;
            }
            let tons = b.occ as f32 * (1.0 - ts);
            if let Some((_, load)) = out
                .iter_mut()
                .filter(|(k, l)| l.is_freight && dist(g.services[*k].centre(), p.centre) <= l.reach)
                .min_by(|(ka, la), (kb, lb)| {
                    let sa = la.ratio() + dist(g.services[*ka].centre(), p.centre) * 0.03;
                    let sb = lb.ratio() + dist(g.services[*kb].centre(), p.centre) * 0.03;
                    sa.total_cmp(&sb)
                })
            {
                load.freight += tons;
            }
        }

        // Split the town's passenger rail demand across road-connected PASSENGER
        // stations in proportion to their capacity.
        let pop = g.population() as f32;
        let pass_demand = pop * (1.0 - cs * 0.65) * 0.14;
        let pass_cap: f32 = out.iter().filter(|(_, l)| l.is_passenger && l.has_street).map(|(_, l)| l.capacity).sum();
        if pass_cap > 0.0 {
            for (_, l) in &mut out {
                if l.is_passenger && l.has_street {
                    l.passengers = pass_demand * (l.capacity / pass_cap);
                }
            }
        }
        out
    }

    /// Load on a specific service site `k`, if it is a live railway station.
    pub fn station_load(&self, g: &Game, k: usize) -> Option<StationLoad> {
        self.station_loads(g).into_iter().find(|&(i, _)| i == k).map(|(_, l)| l)
    }

    /// Passenger arrival efficiency (1.0 normally; eases down when the town's
    /// passenger stations are overcrowded, encouraging expansion or extra stations).
    pub fn rail_passenger_eff(&self, g: &Game) -> f32 {
        let loads = self.station_loads(g);
        let pass: Vec<&StationLoad> = loads.iter().map(|(_, l)| l).filter(|l| l.is_passenger && l.has_street).collect();
        if pass.is_empty() {
            return 1.0;
        }
        let total_load: f32 = pass.iter().map(|l| l.passengers).sum();
        let total_cap: f32 = pass.iter().map(|l| l.capacity).sum();
        let r = total_load / total_cap.max(1.0);
        if r <= 1.0 { 1.0 } else { (1.0 / r).clamp(0.65, 1.0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plots::Zone;

    #[test]
    fn a_station_stands_beside_the_railway_not_a_road() {
        // Kyle: "the train station should be placed on the train tracks or
        // connect to them in some way, not by roads". With no road near,
        // a station goes up along the track where you point, its back (the
        // platform) on the line and its front away from it.
        let mut g = Game::open(9);
        g.money = 1e6;
        g.net = Default::default();
        g.plots.clear();
        g.services.clear();
        g.own_all();
        let z = g.map.size()[1] * 0.5;
        g.map.water = Default::default();
        g.map.ground = crate::ground::Ground::flat(g.map.size());
        g.map.ground.height.v.iter_mut().for_each(|h| *h = crate::water::SHORE);
        assert!(g.build_way(&straight([0.5, z], [g.map.size()[0] - 0.5, z]), Way::Rail, false).problem.is_none());
        let x = g.map.size()[0] * 0.5;
        for (kind, at) in [(Service::Depot, [x, z + 1.0]), (Service::FreightDepot, [x - 4.0, z + 1.0]), (Service::GrandStation, [x + 6.0, z - 1.5])] {
            assert!(g.build_service(kind, at).is_ok(), "{kind:?}: {:?}", crate::services::place(&g, kind, at).err());
            let s = g.services.last().unwrap();
            let side = (at[1] - z).signum();
            // Its back along the track, just clear of it; its front away.
            let back = lerp(s.corners[2], s.corners[3], 0.5);
            assert!(((back[1] - z).abs() - crate::services::STATION_OFF).abs() < 0.01, "{kind:?}: {back:?}");
            assert!(s.face[1] * side > 0.99, "{kind:?} faces away from the track: {:?}", s.face);
            assert!(((s.corners[0][1] - z).abs() - crate::services::STATION_OFF - kind.depth()).abs() < 0.01);
        }
        // All three are live on track that reaches the map's edge: 2 passenger, 1 freight.
        let rail = Rail::new(&g);
        assert_eq!(rail.depots(&g).len(), 3);
        assert_eq!(rail.passenger_depots(&g).len(), 2);
        assert_eq!(rail.freight_depots(&g).len(), 1);
        // On the track, or away from it: not there.
        assert!(crate::services::place(&g, Service::Depot, [x - 6.0, z + 0.1]).is_err());
        assert!(crate::services::place(&g, Service::Depot, [x - 6.0, z + DEPOT_TRACK + 0.5]).is_err());
    }

    /// A street from the way in along the railway, zoned for mills on the
    /// rail side; with `depot`, a depot beside it on the track.
    fn mill_street(depot: bool) -> Game {
        let mut g = Game::open(9);
        g.money = 1e6;
        let r = g.map.rail.clone();
        // A street parallel to the track, 2.2 units off it.
        let (a, b) = (r[0], r[r.len() - 1]);
        let d = norm(sub(b, a));
        let n = left(d);
        let mid = lerp(a, b, 0.5);
        let off = if dist(add(mid, mul(n, 2.2)), g.map.road[1]) < dist(add(mid, mul(n, -2.2)), g.map.road[1]) { 2.2 } else { -2.2 };
        let p0 = add(add(mid, mul(n, off)), mul(d, -6.0));
        let p1 = add(add(mid, mul(n, off)), mul(d, 6.0));
        g.build_way(&straight(g.map.road[1], p0), Way::Street, false);
        g.build_way(&straight(p0, p1), Way::Street, false);
        let side = add(lerp(p0, p1, 0.5), mul(n, -off.signum() * 0.9));
        if depot {
            g.build_service(Service::FreightDepot, add(lerp(p0, p1, 0.2), mul(n, -off.signum() * 1.2))).unwrap();
        }
        let k = g.plot_at(side).unwrap();
        g.zone_side(k, Some(Zone::Ind));
        g
    }

    #[test]
    fn mills_come_by_a_depot_and_ship_by_rail() {
        for depot in [false, true] {
            let mut g = mill_street(depot);
            // Homes for the hands, across the street.
            let other = (0..g.plots.len()).find(|&k| g.plots[k].zone.is_none() && g.plots[k].st.linked || g.plots[k].zone.is_none()).unwrap();
            let _ = other;
            for k in 0..g.plots.len() {
                if g.plots[k].zone.is_none() {
                    g.zone_plot(k, Some(Zone::Res));
                }
            }
            for _ in 0..48 {
                g.week_tick();
            }
            let mills = g.plots.iter().filter(|p| p.building.is_some_and(|b| b.kind.zone() == Zone::Ind)).count();
            let rail_vol: f32 = g.net.segs.iter().filter(|s| s.way == Way::Rail).map(|s| s.vol).fold(0.0, f32::max);
            if depot {
                assert!(mills > 0, "mills come by a depot");
                let occ: Vec<_> = g.plots.iter().filter_map(|p| p.building).filter(|b| b.kind.zone() == Zone::Ind).map(|b| (b.occ, b.cap)).collect();
                assert!(rail_vol > 0.5, "and ship by rail: {rail_vol} {occ:?} {:?} depots {:?}", g.town.stats, Rail::new(&g).depots(&g));
            } else {
                assert_eq!(mills, 0, "no mills without a depot before the lorries");
            }
        }
    }

    #[test]
    fn a_depot_needs_the_track_behind_it() {
        let mut g = Game::open(9);
        g.money = 1e6;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 8.0, y]), Way::Street, false);
        let far = g.net.nearest_on([x + 4.0, y + 1.0], DEPOT_TRACK + 0.2, |s| s.way == Way::Rail).is_none();
        if far {
            assert!(g.build_service(Service::Depot, [x + 4.0, y + 1.2]).is_err());
        }
        assert!(Rail::new(&g).toward.iter().any(|t| t.is_some()), "the map's railway is live");
    }

    #[test]
    fn overcrowded_depot_relieved_by_expansion_or_second_station() {
        let mut g = Game::open(9);
        g.money = 1e6;
        g.own_all();
        g.net = Default::default();
        g.plots.clear();
        g.services.clear();
        g.map.water = Default::default();
        g.map.ground = crate::ground::Ground::flat(g.map.size());
        g.map.ground.height.v.iter_mut().for_each(|h| *h = crate::water::SHORE);
        let z = g.map.size()[1] * 0.5;
        assert!(g.build_way(&straight([0.5, z], [g.map.size()[0] - 0.5, z]), Way::Rail, false).problem.is_none());
        let x = g.map.size()[0] * 0.5;
        assert!(g.build_way(&straight([x - 6.0, z + 2.2], [x + 8.0, z + 2.2]), Way::Street, false).problem.is_none());
        assert!(g.build_service(Service::FreightDepot, [x, z + 1.0]).is_ok());
        let d0 = g.services.len() - 1;
        // Pack mills near the freight depot so freight exceeds its 120 capacity.
        for p in g.plots.iter_mut().take(8) {
            p.zone = Some(Zone::Ind);
            let mut b = crate::plots::Building::new(crate::plots::BKind::Mill, 0);
            b.occ = 30;
            p.building = Some(b);
        }
        let rail = Rail::new(&g);
        let l0 = rail.station_load(&g, d0).expect("live freight depot");
        assert!(l0.ratio() > 1.0, "single freight depot should be crowded: {l0:?}");
        assert!(l0.freight_eff() < 1.0, "crowded freight depot should throttle freight");

        // Expanding the depot via modernise increases capacity and reach and relieves crowding.
        g.year_set(1915);
        assert!(g.upgrade_offer(d0).and_then(|u| u.refused).is_none(), "freight depot should offer upgrade");
        g.modernise(d0).unwrap();
        let l1 = Rail::new(&g).station_load(&g, d0).unwrap();
        assert!(l1.capacity > l0.capacity && l1.reach > l0.reach, "expanded depot should have higher capacity & reach");
        assert!(l1.ratio() < l0.ratio(), "expansion should ease station crowding: {l0:?} -> {l1:?}");

        // Adding a second freight station along the line shares the load further.
        assert!(g.build_service(Service::FreightDepot, [x + 4.5, z + 1.0]).is_ok());
        let l2 = Rail::new(&g).station_load(&g, d0).unwrap();
        assert!(l2.ratio() < l1.ratio(), "second freight depot should further share traffic load: {l1:?} -> {l2:?}");
    }

    #[test]
    fn passenger_and_freight_depots_are_separate() {
        let mut g = Game::flat(9, [64.0, 64.0]);
        g.money = 1e6;
        g.own_all();
        let z = 32.0;
        assert!(g.build_way(&straight([0.5, z], [63.5, z]), Way::Rail, false).problem.is_none());
        // Street along the railway (south side) for both stations, shops, mills, and homes.
        assert!(g.build_way(&straight([10.0, z + 2.2], [54.0, z + 2.2]), Way::Street, false).problem.is_none());
        assert!(g.build_service(Service::Depot, [18.0, z + 1.0]).is_ok());
        let pass_k = g.services.len() - 1;
        assert!(g.build_service(Service::FreightDepot, [44.0, z + 1.0]).is_ok());
        let freight_k = g.services.len() - 1;

        // Place mills near both stations; only the ones near FreightDepot should load freight.
        // Place homes near FreightDepot vs far away, and shops near Passenger Depot vs far away.
        let mut near_pass_shop = None;
        let mut far_shop = None;
        let mut near_freight_home = None;
        let mut far_home = None;
        for (k, p) in g.plots.iter_mut().enumerate() {
            let x = p.centre[0];
            if (15.0..=21.0).contains(&x) && p.centre[1] > z + 2.2 && near_pass_shop.is_none() {
                p.zone = Some(Zone::Com);
                let mut b = crate::plots::Building::new(crate::plots::BKind::Shop, 0);
                b.occ = 10;
                p.building = Some(b);
                near_pass_shop = Some(k);
            } else if (30.0..=33.0).contains(&x) && p.centre[1] > z + 2.2 && far_shop.is_none() {
                p.zone = Some(Zone::Com);
                let mut b = crate::plots::Building::new(crate::plots::BKind::Shop, 0);
                b.occ = 10;
                p.building = Some(b);
                far_shop = Some(k);
            } else if (42.5..=45.5).contains(&x) && p.centre[1] > z + 2.2 && near_freight_home.is_none() {
                p.zone = Some(Zone::Res);
                let mut b = crate::plots::Building::new(crate::plots::BKind::Cottage, 0);
                b.occ = 20;
                p.building = Some(b);
                near_freight_home = Some(k);
            } else if (28.0..=31.0).contains(&x) && p.centre[1] < z + 2.2 && far_home.is_none() {
                p.zone = Some(Zone::Res);
                let mut b = crate::plots::Building::new(crate::plots::BKind::Cottage, 0);
                b.occ = 20;
                p.building = Some(b);
                far_home = Some(k);
            } else if (41.0..=48.0).contains(&x) && p.centre[1] > z + 2.2 {
                p.zone = Some(Zone::Ind);
                let mut b = crate::plots::Building::new(crate::plots::BKind::Mill, 0);
                b.occ = 30;
                p.building = Some(b);
            }
        }
        // Seed town population so passenger station has non-zero load.
        let rail = Rail::new(&g);
        let lp = rail.station_load(&g, pass_k).expect("passenger station");
        let lf = rail.station_load(&g, freight_k).expect("freight depot");
        assert!(lp.is_passenger && !lp.is_freight);
        assert!(lf.is_freight && !lf.is_passenger);
        assert_eq!(lp.freight, 0.0, "passenger station carries no freight: {lp:?}");
        assert!(lp.passengers > 0.0, "passenger station carries passengers: {lp:?}");
        assert_eq!(lf.passengers, 0.0, "freight depot carries no passengers: {lf:?}");
        assert!(lf.freight > 0.0, "freight depot carries mill freight: {lf:?}");

        g.week_tick();
        let (ns, fs) = (near_pass_shop.unwrap(), far_shop.unwrap());
        assert!(
            g.plots[ns].st.desir > g.plots[fs].st.desir,
            "shops near passenger station should have higher desirability ({:.3} vs {:.3})",
            g.plots[ns].st.desir,
            g.plots[fs].st.desir
        );
        let (nh, fh) = (near_freight_home.unwrap(), far_home.unwrap());
        assert!(
            g.plots[nh].st.desir < g.plots[fh].st.desir,
            "homes beside freight depot should lose appeal ({:.3} vs {:.3})",
            g.plots[nh].st.desir,
            g.plots[fh].st.desir
        );
    }
}
