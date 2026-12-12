//! The railway as the town uses it, as in the tile game (rail_reach,
//! depots, freight): track joined to the map's edge is live; a depot on
//! live track is a way into town and ships the mills' goods; freight runs
//! from depots out along the track to the edge.

use crate::game::Game;
use crate::geom::*;
use crate::net::Way;
use crate::services::Service;
use crate::SIZE;

/// Mills within this of a depot ship by rail (the tile game's six tiles).
pub const DEPOT_REACH: f32 = 6.0;
/// A depot stands with the track this near its middle (its goods yard
/// runs back to the line).
pub const DEPOT_TRACK: f32 = 2.5;

/// The live railway: for each node joined by track to the map's edge,
/// the segment toward the edge (u32::MAX at the edge itself).
pub struct Rail {
    pub toward: Vec<Option<u32>>,
}

pub(crate) fn on_edge(p: P) -> bool {
    p[0] < 1.0 || p[1] < 1.0 || p[0] > SIZE[0] - 1.0 || p[1] > SIZE[1] - 1.0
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
            if !at[n].is_empty() && on_edge(net.nodes[n].p) {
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

    /// Depots on live track: (site index, the track node goods leave by,
    /// the segment the depot stands on).
    pub fn depots(&self, g: &Game) -> Vec<(usize, usize, usize)> {
        g.services
            .iter()
            .enumerate()
            .filter(|(_, s)| matches!(s.kind, Service::Depot | Service::RailYard | Service::GrandStation))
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
        let z = SIZE[1] * 0.5;
        g.map.water = Default::default();
        g.map.ground = crate::ground::Ground::flat(SIZE);
        g.map.ground.height.v.iter_mut().for_each(|h| *h = crate::water::SHORE);
        assert!(g.build_way(&straight([0.5, z], [SIZE[0] - 0.5, z]), Way::Rail, false).problem.is_none());
        let x = SIZE[0] * 0.5;
        for (kind, at) in [(Service::Depot, [x, z + 1.0]), (Service::GrandStation, [x + 6.0, z - 1.5])] {
            assert!(g.build_service(kind, at).is_ok(), "{kind:?}: {:?}", crate::services::place(&g, kind, at).err());
            let s = g.services.last().unwrap();
            let side = (at[1] - z).signum();
            // Its back along the track, just clear of it; its front away.
            let back = lerp(s.corners[2], s.corners[3], 0.5);
            assert!(((back[1] - z).abs() - crate::services::STATION_OFF).abs() < 0.01, "{kind:?}: {back:?}");
            assert!(s.face[1] * side > 0.99, "{kind:?} faces away from the track: {:?}", s.face);
            assert!(((s.corners[0][1] - z).abs() - crate::services::STATION_OFF - kind.depth()).abs() < 0.01);
        }
        // It's live: on track that reaches the map's edge.
        assert_eq!(Rail::new(&g).depots(&g).len(), 2);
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
            g.build_service(Service::Depot, add(lerp(p0, p1, 0.2), mul(n, -off.signum() * 1.2))).unwrap();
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
                g.month_tick();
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
}
