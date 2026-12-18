//! The county's road in from the edge of the map. The town can't pave or
//! widen it except where it owns the land (and then it becomes the
//! town's), so on its own it stayed the dirt lane of 1885 and every lorry
//! in and out queued along it. Kyle: "county should upgrade the road
//! automatically". Each January the county paves it as the eras come
//! (macadam once motor traffic starts, asphalt ten years on), and widens
//! each stretch of it that carries more than it should, a step a year, up
//! to the widest of the era: a street from 1915, an avenue from 1925, a
//! boulevard from 1950. What stands along a widened stretch moves back by
//! the extra width, where there's room behind it; a building that can't is
//! cleared, and a stretch with a service that can't stays as it is.
//!
//! The town may also ask the county for more roads in (Kyle: "Build it as
//! written"): a second from 1915 once it has 1,500 people, a third from
//! 1950 at 4,000. The player picks a point on the edge of the town's land,
//! 15 units or more from any other road in; the county lays a lane to it
//! straight from the map's edge across its own land (bridged over water,
//! which costs more and takes longer), the town pays a quarter, and it
//! opens a year on. Then the county keeps it up and widens it like the
//! first, and lorries leave by whichever road in is quicker.

use crate::game::{too_close, Game};
use crate::geom::*;
use crate::modern::{ASPHALT, SETTS, SURFACE_CAPACITY, SURFACE_NAMES};
use crate::net::{closest_on, Way};
use crate::plots::{shared, Plot, MAX_SLOPE};
use crate::preview::Loss;
use crate::rail::DEPOT_TRACK;
use crate::services::Service;

/// The surface the county lays the road in with, from each year.
pub const PAVE: [(i32, u8); 2] = [(1915, SETTS), (1925, ASPHALT)];
/// The widest the county makes it, from each year.
pub const WIDEST: [(i32, Way); 3] = [(1915, Way::Street), (1925, Way::Avenue), (1950, Way::Boulevard)];
/// A stretch whose traffic is more than this share of what it carries
/// before it slows is widened.
pub const BUSY: f32 = 0.9;
/// More roads in the town may ask for: from each year, once it has this
/// many people (a second, then a third).
pub const MORE_ROADS: [(i32, u32); 2] = [(1915, 1_500), (1950, 4_000)];
/// How far a new road in must reach the town from any other.
pub const ROAD_APART: f32 = 15.0;
/// The town's share of what a new road in costs.
pub const TOWN_SHARE: f64 = 0.25;
/// Weeks the county takes to lay a new road in (1 year), and more for a bridge (+6 months).
pub const ROAD_WEEKS: u32 = crate::calendar::weeks_in(12);
pub const BRIDGE_WEEKS: u32 = crate::calendar::weeks_in(6);
/// How far inside the town's land a new road in ends, for a street to
/// join it.
const INSIDE: f32 = 0.5;

/// The roads in the town has asked the county for (saved; empty in games
/// from before them).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct RoadsIn {
    /// Where each one opened leaves the map's edge (the first road in,
    /// `map.road`, isn't here).
    pub open: Vec<P>,
    /// Those the county is still laying.
    pub asked: Vec<RoadAsked>,
}

/// A road in the county is laying.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct RoadAsked {
    /// From the map's edge to the town's land.
    pub from: P,
    pub to: P,
    /// The week it opens.
    pub opens: u32,
    /// What the town paid toward it.
    pub paid: f64,
}

/// A road in the county would lay: from the map's edge to `to`, the
/// town's share, the whole cost, how long it takes, and how much bridge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadInPlan {
    pub from: P,
    pub to: P,
    pub share: f64,
    pub cost: f64,
    pub weeks: u32,
    pub bridge: f32,
}

/// The ways, narrowest first, it widens through.
const WIDER: [Way; 4] = [Way::Lane, Way::Street, Way::Avenue, Way::Boulevard];

/// What widening a stretch of the road in did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Widened {
    pub seg: usize,
    pub from: Option<Way>,
    pub to: Option<Way>,
    /// Buildings moved back by the extra width.
    pub moved: u32,
    /// And those with no room behind them, cleared.
    pub lost: Loss,
}

/// The widest the county makes the road in, in `year` (None before the
/// motor age).
pub fn widest_in(year: i32) -> Option<Way> {
    WIDEST.iter().rev().find(|w| year >= w.0).map(|w| w.1)
}

/// The next widening the county has in store for a stretch that's `way`
/// now: the way and the year it may come.
pub fn next_widening(way: Way) -> Option<(Way, i32)> {
    let k = WIDER.iter().position(|&w| w == way)?;
    let to = *WIDER.get(k + 1)?;
    WIDEST.iter().find(|w| WIDER.iter().position(|&x| x == w.1) >= Some(k + 1)).map(|w| (to, w.0))
}

impl Game {
    /// A road's traffic over what it carries before it slows (less on
    /// dirt or setts, in the motor age).
    pub fn load_of(&self, s: usize) -> f32 {
        let g = &self.net.segs[s];
        let motor = self.year() >= crate::era::SHIFT_YEAR;
        g.vol / (crate::route::capacity_of(g) * if motor { SURFACE_CAPACITY[g.surface() as usize] } else { 1.0 })
    }

    /// The county's work on the road in, each January (see the module).
    pub(crate) fn county_week(&mut self) {
        if !self.new_year() {
            return;
        }
        let year = self.year();
        if let Some(want) = PAVE.iter().rev().find(|p| year >= p.0).map(|p| p.1) {
            let mut paved = false;
            for g in self.net.segs.iter_mut().filter(|g| g.county && g.way.is_road() && g.surface() < want) {
                g.paved = want;
                paved = true;
            }
            if paved {
                self.say(&format!("The county has paved the road in with {}", SURFACE_NAMES[want as usize]));
            }
        }
        let Some(widest) = widest_in(year) else { return };
        let busy: Vec<usize> = (0..self.net.segs.len()).filter(|&s| self.net.segs[s].county && self.net.segs[s].way.is_road() && self.load_of(s) > BUSY).collect();
        let mut done: Vec<Widened> = Vec::new();
        for s in busy {
            let from = self.net.segs[s].way;
            let Some(k) = WIDER.iter().position(|&w| w == from) else { continue };
            let Some(&to) = WIDER.get(k + 1) else { continue };
            if WIDER.iter().position(|&w| w == widest) < Some(k + 1) {
                continue;
            }
            if let Some(w) = self.widen_county(s, to) {
                done.push(w);
            }
        }
        if done.is_empty() {
            return;
        }
        self.refresh_plots();
        let to = done.iter().filter_map(|w| w.to).max_by_key(|w| WIDER.iter().position(|x| x == w)).unwrap_or(Way::Street);
        let n = to.name().to_lowercase();
        let moved: u32 = done.iter().map(|w| w.moved).sum();
        let mut lost = Loss::default();
        for w in &done {
            (lost.buildings, lost.residents, lost.jobs) = (lost.buildings + w.lost.buildings, lost.residents + w.lost.residents, lost.jobs + w.lost.jobs);
        }
        let mut msg = format!("The county has widened the road in to {} {n}, for the traffic", if n.starts_with('a') { "an" } else { "a" });
        if moved > 0 {
            msg += &format!("; {moved} building{} along it moved back", if moved == 1 { "" } else { "s" });
        }
        if let Some(t) = lost.text() {
            msg += &format!("; with no room behind them, it {}", t.to_lowercase());
        }
        self.say(&msg);
    }

    /// Where each road in leaves the map: the first, then those the county
    /// laid when asked.
    pub fn ways_out(&self) -> Vec<P> {
        self.map.road.first().copied().into_iter().chain(self.roads_in.open.iter().copied()).collect()
    }

    /// How many roads in the town may have now (`MORE_ROADS`).
    pub fn roads_in_allowed(&self) -> usize {
        let (year, people) = (self.year(), self.population());
        1 + MORE_ROADS.iter().filter(|&&(y, n)| year >= y && people >= n).count()
    }

    /// Why the town can't ask the county for another road in now, if it
    /// can't.
    pub fn road_in_locked(&self) -> Option<String> {
        let have = 1 + self.roads_in.open.len() + self.roads_in.asked.len();
        if have > MORE_ROADS.len() {
            return Some("The county has laid all the roads in it will".into());
        }
        if have < self.roads_in_allowed() {
            return None;
        }
        let (y, n) = MORE_ROADS[have - 1];
        let which = if have == 1 { "a second" } else { "a third" };
        if self.year() < y {
            Some(format!("The county lays {which} road in from {y}, once the town has {n} people"))
        } else {
            Some(format!("The county lays {which} road in once the town has {n} people"))
        }
    }

    /// The road in the county would lay to the edge of the town's land
    /// nearest p: straight in from the map's edge, square to the town's
    /// edge, over the county's land; or why not.
    pub fn plan_road_in(&self, p: P) -> Result<RoadInPlan, String> {
        if let Some(why) = self.road_in_locked() {
            return Err(why);
        }
        // The town's edge nearest p, where its land meets the county's,
        // and the way out from it.
        let s = self.map.size();
        let on = |q: P| q[0] >= 0.0 && q[1] >= 0.0 && q[0] < s[0] && q[1] < s[1];
        let mut best: Option<(f32, P, P)> = None;
        for d in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
            let mut t = -4.0f32;
            while t < 4.0 {
                let (a, b) = (add(p, mul(d, t)), add(p, mul(d, t + 0.05)));
                if self.owns(a) && !self.owns(b) && on(b) && best.is_none_or(|x| t.abs() < x.0) {
                    best = Some((t.abs(), add(a, mul(d, -INSIDE)), d));
                }
                t += 0.05;
            }
        }
        let Some((_, to, d)) = best else { return Err("Click near the edge of the town's land, where it meets the county's".into()) };
        let from = [
            if d[0] > 0.5 { self.map.size()[0] } else if d[0] < -0.5 { 0.0 } else { to[0] },
            if d[1] > 0.5 { self.map.size()[1] } else if d[1] < -0.5 { 0.0 } else { to[1] },
        ];
        // Over the county's land all the way (off the map, which `owns`
        // counts as the town's, doesn't count).
        let n = (dist(from, to) / 0.5).ceil() as usize;
        let town = |q: P| on(q) && self.land.holds(q);
        if (0..n.saturating_sub(2)).any(|k| town(lerp(from, to, k as f32 / n as f32))) {
            return Err("It would cross the town's land on its way in: try another side".into());
        }
        if self.map.wet(to) {
            return Err("Not in the water".into());
        }
        // Apart from the other roads in, and not running into them.
        let county = |s: &crate::net::Seg| s.county && s.way.is_road();
        if self.net.nearest_on(to, ROAD_APART, county).is_some() || self.roads_in.asked.iter().any(|a| dist(closest_on(a.from, a.to, to).0, to) < ROAD_APART) {
            return Err(format!("At least {ROAD_APART:.0} units from the other roads in"));
        }
        if (0..=n).any(|k| {
            let q = lerp(from, to, k as f32 / n as f32);
            self.net.nearest_on(q, 3.0, county).is_some() || self.roads_in.asked.iter().any(|a| dist(closest_on(a.from, a.to, q).0, q) < 3.0)
        }) {
            return Err("It would run into another road in".into());
        }
        let (plan, _, _) = self.plan_way_by(&straight(from, to), Way::Lane, false, false, true);
        if let Some(why) = plan.problem {
            return Err(why);
        }
        let share = (plan.cost * TOWN_SHARE).round();
        let weeks = ROAD_WEEKS + if plan.bridge > 0.0 { BRIDGE_WEEKS } else { 0 };
        if share > self.money {
            return Err(format!("Not enough money (${share:.0} needed, the town's quarter)"));
        }
        Ok(RoadInPlan { from, to, share, cost: plan.cost, weeks, bridge: plan.bridge })
    }

    /// Ask the county for the road in `plan_road_in(p)` would lay: the town
    /// pays its share now, and the road opens when it's laid. The share.
    pub fn ask_road_in(&mut self, p: P) -> Result<f64, String> {
        let pl = self.plan_road_in(p)?;
        self.money -= pl.share;
        let opens = self.week + pl.weeks;
        self.roads_in.asked.push(RoadAsked { from: pl.from, to: pl.to, opens, paid: pl.share });
        self.say(&format!(
            "The county will lay a new road in to {}{}, open by {}: the town pays ${:.0}, a quarter of it",
            self.place_name(pl.to),
            if pl.bridge > 0.0 { ", with a bridge" } else { "" },
            crate::finance::month_name(opens),
            pl.share
        ));
        Ok(pl.share)
    }

    /// Open the roads in the county has finished laying (weekly).
    pub(crate) fn roads_in_week(&mut self) {
        let due: Vec<RoadAsked> = self.roads_in.asked.iter().copied().filter(|a| a.opens <= self.week).collect();
        if due.is_empty() {
            return;
        }
        self.roads_in.asked.retain(|a| a.opens > self.week);
        let surface = PAVE.iter().rev().find(|p| self.year() >= p.0).map(|p| p.1);
        for a in due {
            let (plan, net, segs) = self.plan_way_by(&straight(a.from, a.to), Way::Lane, false, false, true);
            if let Some(why) = plan.problem {
                self.money += a.paid;
                self.say(&format!("The county gave up the road in to {}: {why}. The town's ${:.0} is paid back", self.place_name(a.to), a.paid));
                continue;
            }
            self.net = net;
            for &s in &segs {
                self.net.segs[s].county = true;
                if let Some(want) = surface {
                    self.net.segs[s].paved = want;
                }
            }
            self.settle(&segs);
            self.roads_in.open.push(a.from);
            self.say(&format!("The county has opened the new road in at {}: join your streets to it", self.place_name(a.to)));
        }
        self.refresh_plots();
    }

    /// Widen stretch s of the road in to `to`, moving what stands along it
    /// back by the extra width where there's room; None where another way
    /// or a service is too close for it.
    pub fn widen_county(&mut self, s: usize, to: Way) -> Option<Widened> {
        let year = self.year();
        let from = self.net.segs[s].way;
        let mut net = self.net.clone();
        {
            let g = &mut net.segs[s];
            g.way = to;
            g.built = year;
            g.wear = 0.0;
            g.paved = 0;
        }
        if too_close(&net, s).is_some() {
            return None;
        }
        let bz = net.bez(s);
        let ways = self.net.ways();
        let stood: Vec<bool> = self.plots.iter().map(|p| !p.bare() && self.stays_by(p, &ways)).collect();
        // Straight back from the road, by the extra width.
        let dh = to.half() - from.half() + 0.01;
        let pts: Vec<P> = samples(&bz).into_iter().map(|x| x.1).collect();
        let back = |c: P| {
            let q = pts.windows(2).map(|w| closest_on(w[0], w[1], c).0).min_by(|a, b| dist(*a, c).total_cmp(&dist(*b, c))).unwrap_or(c);
            mul(norm(sub(c, q)), dh)
        };
        // A service the wider road runs over moves back too; where it
        // can't (and keep to its road, and a depot to its railway), the
        // county leaves the stretch as it is.
        let mut sites = self.services.clone();
        if !net.raised(s) {
            let h = to.half();
            let mut hit: Vec<usize> = net
                .profile(&self.map, s)
                .iter()
                .flat_map(|x| {
                    let dir = norm(tangent(&bz, x.t));
                    [h, -h].into_iter().filter_map(|o| self.service_at(add(x.p, mul(left(dir), o)))).collect::<Vec<_>>()
                })
                .collect();
            hit.sort_unstable();
            hit.dedup();
            for &k in &hit {
                let d = back(sites[k].centre());
                for c in sites[k].corners.iter_mut() {
                    *c = add(*c, d);
                }
            }
            for &k in &hit {
                let site = &sites[k];
                let c = site.centre();
                let front = lerp(site.corners[0], site.corners[1], 0.5);
                let ok = site.corners.iter().map(|&q| lerp(q, c, 0.25)).chain([c]).all(|q| !net.over_way(q, 0.05))
                    && (crate::services::by_rail(site.kind) || net.nearest_on(front, 1.6, |g| g.way.is_road()).is_some_and(|(o, _, _, d)| d < net.segs[o].way.half() + 0.35))
                    && site.corners.iter().all(|&q| self.map.ground.inside(q) && !self.map.wet(q))
                    && sites.iter().enumerate().all(|(j, o)| j == k || shared(&o.corners, &site.corners) <= 0.05)
                    && self.plots.iter().enumerate().all(|(j, p)| !stood[j] || dist(p.centre, c) > 8.0 || shared(&p.poly, &site.corners) < 0.02)
                    && (!matches!(site.kind, Service::Depot | Service::RailYard | Service::GrandStation) || net.nearest_on(c, DEPOT_TRACK, |x| x.way == Way::Rail).is_some());
                if !ok {
                    return None;
                }
            }
        }
        self.net = net;
        self.services = sites;
        self.settle(&[s]);
        // The plots the wider road runs over, moved back.
        let mut moved: Vec<(usize, Plot)> = Vec::new();
        let ways = self.net.ways();
        for (k, p) in self.plots.iter().enumerate() {
            if !stood[k] || self.stays_by(p, &ways) {
                continue;
            }
            let d = back(p.centre);
            let mut np = p.clone();
            for x in np.poly.iter_mut().chain(np.front.iter_mut()).chain(np.foot.iter_mut()) {
                *x = add(*x, d);
            }
            np.centre = add(np.centre, d);
            moved.push((k, np));
        }
        // Where there's room: still on the road, clear of the ways and the
        // services, on dry ground, and over nothing else that stays.
        let ground = &self.map.ground;
        let ok: Vec<bool> = moved
            .iter()
            .map(|(k, np)| {
                let others = self.plots.iter().enumerate().filter(|&(j, _)| j != *k && stood[j] && !moved.iter().any(|m| m.0 == j)).map(|(_, p)| p).chain(moved.iter().filter(|m| m.0 != *k).map(|m| &m.1));
                self.stays_by(np, &ways)
                    && np.poly.iter().chain(np.foot.iter()).all(|&q| ground.inside(q) && !self.map.wet(q))
                    && ground.slope(np.centre) <= MAX_SLOPE
                    && others.into_iter().all(|o| dist(o.centre, np.centre) > 6.0 || shared(&o.poly, &np.poly) < 0.02)
            })
            .collect();
        let mut out = Widened { seg: s, from: Some(from), to: Some(to), ..Default::default() };
        for ((k, np), ok) in moved.into_iter().zip(ok) {
            if ok {
                out.moved += np.building.is_some() as u32;
                self.plots[k] = np;
            } else if let Some(b) = self.plots[k].building {
                out.lost.add(self.plots[k].zone, b.occ);
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plots::{BKind, Building, Zone};

    /// A town of `people`, in `year`, owning the middle of the classic map.
    fn town_of(seed: u64, year: i32, people: u16) -> Game {
        let mut g = Game::classic(seed);
        g.own_classic_middle();
        g.year_set(year);
        g.money = 1e6;
        let k = (0..g.plots.len()).find(|&k| g.owns(g.plots[k].centre)).unwrap();
        let mut b = Building::new(BKind::Cottage, 0);
        b.occ = people;
        g.plots[k].zone = Some(Zone::Res);
        g.plots[k].building = Some(b);
        g
    }

    #[test]
    fn the_town_asks_the_county_for_another_road_in() {
        // Kyle: "Build it as written". A second road in from 1915 at 1,500
        // people, a third from 1950 at 4,000; on the edge of the town's
        // land, apart from the road in; the town pays a quarter and it
        // opens a year on, the county's to keep up.
        assert!(town_of(9, 1910, 2000).road_in_locked().unwrap().contains("1915"));
        assert!(town_of(9, 1920, 1000).road_in_locked().unwrap().contains("1500 people"));
        let mut g = town_of(9, 1920, 1600);
        assert_eq!(g.road_in_locked(), None);
        // Not near the road in; not in the middle of the town.
        let end = *g.map.road.last().unwrap();
        assert!(g.plan_road_in(end).is_err());
        assert!(g.plan_road_in([64.0, 64.0]).unwrap_err().contains("edge"));
        // North, south or east: whichever side the county can come in by.
        let (at, pl) = [[64.0, 48.6], [64.0, 79.4], [79.4, 64.0]].into_iter().find_map(|p| g.plan_road_in(p).ok().map(|pl| (p, pl))).expect("a side for a road in");
        assert!(g.owns(pl.to) && dist(pl.to, at) < 1.0, "{pl:?}");
        assert!(pl.from[0] == 0.0 || pl.from[1] == 0.0 || pl.from[0] == g.map.size()[0] || pl.from[1] == g.map.size()[1], "from the map's edge: {pl:?}");
        assert!((pl.share - (pl.cost * TOWN_SHARE).round()).abs() < 1.0 && pl.share > 0.0);
        assert_eq!(pl.weeks, ROAD_WEEKS + if pl.bridge > 0.0 { BRIDGE_WEEKS } else { 0 });
        let money = g.money;
        assert_eq!(g.ask_road_in(at), Ok(pl.share));
        assert_eq!(g.money, money - pl.share);
        // Only the one for now (a third waits for 1950 and 4,000 people).
        assert!(g.road_in_locked().unwrap().contains("third"));
        // A street in from where it will end reaches nowhere yet...
        let inward = sub([64.0, 64.0], pl.to);
        let street = g.build_way(&straight(pl.to, add(pl.to, mul(norm(inward), 4.0))), Way::Street, false);
        assert!(street.problem.is_none(), "{:?}", street.problem);
        let st = g.net.nearest_on(add(pl.to, mul(norm(inward), 2.0)), 0.5, |s| s.way == Way::Street).unwrap().0;
        assert!(!g.reach_from(false)[st]);
        // ...until the county opens the road, when it's due.
        g.week = g.roads_in.asked[0].opens - 1;
        g.roads_in_week();
        assert_eq!((g.roads_in.asked.len(), g.roads_in.open.len()), (1, 0));
        g.week += 1;
        g.roads_in_week();
        assert_eq!((g.roads_in.asked.len(), g.roads_in.open.len()), (0, 1));
        assert_eq!(g.ways_out().len(), 2);
        let lane = g.net.nearest_on(lerp(pl.from, pl.to, 0.5), 0.5, |s| s.way.is_road()).unwrap().0;
        assert!(g.net.segs[lane].county && g.net.segs[lane].surface() >= SETTS);
        assert!(g.reach_from(false)[st], "the street now reaches the edge by the new road");
        // The east and south edges are the county's too (they lie just past
        // the last squares of land).
        let g2 = town_of(9, 1920, 1600);
        for p in [[64.0, 79.4], [79.4, 64.0]] {
            if let Err(e) = g2.plan_road_in(p) {
                assert!(!e.contains("town's land"), "{p:?}: {e}");
            }
        }
        // An older save has none, and one with them keeps them.
        let back = Game::decode(&g.encode()).unwrap();
        assert_eq!(back.roads_in, g.roads_in);
    }

    /// The county's road stretches, and the plots fronting the first.
    fn fronting(g: &Game, s: usize) -> Vec<usize> {
        let bz = g.net.bez(s);
        let pts: Vec<P> = samples(&bz).into_iter().map(|x| x.1).collect();
        let h = g.net.segs[s].way.half();
        (0..g.plots.len())
            .filter(|&k| {
                let p = &g.plots[k];
                p.front.iter().all(|&f| {
                    let d = pts.windows(2).map(|w| dist(closest_on(w[0], w[1], f).0, f)).fold(f32::MAX, f32::min);
                    (d - h).abs() < 0.05
                })
            })
            .collect()
    }

    #[test]
    fn the_county_paves_its_road_in_and_widens_it_when_busy() {
        // Kyle: "county should upgrade the road automatically". A busy
        // road in is paved and widened a step a year, the houses along it
        // moved back, and it stays the county's.
        let mut g = Game::open(9);
        let s = (0..g.net.segs.len()).filter(|&s| g.net.segs[s].county && g.net.segs[s].way.is_road()).max_by(|&a, &b| length(&g.net.bez(a)).total_cmp(&length(&g.net.bez(b)))).unwrap();
        let along = fronting(&g, s);
        assert!(along.len() >= 10, "{} plots along the road in", along.len());
        for &k in &along {
            g.plots[k].zone = Some(Zone::Res);
            let mut b = Building::new(BKind::Cottage, 0);
            b.occ = 4;
            g.plots[k].building = Some(b);
        }
        let houses = g.plots.iter().filter(|p| p.building.is_some()).count();
        // Before the motor age the county leaves it be.
        g.year_set(1910);
        g.net.segs[s].vol = 2.0 * crate::route::capacity(Way::Lane);
        g.county_week();
        assert_eq!((g.net.segs[s].way, g.net.segs[s].surface()), (Way::Lane, crate::modern::DIRT));
        g.year_set(1926);
        g.county_week();
        let sg = g.net.segs[s];
        assert_eq!((sg.way, sg.surface(), sg.county), (Way::Street, ASPHALT, true));
        assert_eq!(g.plots.iter().filter(|p| p.building.is_some()).count(), houses, "the houses moved back");
        assert_eq!(fronting(&g, s).iter().filter(|&&k| g.plots[k].building.is_some()).count(), along.len(), "and front the wider road");
        assert!(g.log.last().unwrap().contains("widened the road in to a street"), "{:?}", g.log.last());
        // Still busy a year on: an avenue (from 1925).
        g.net.segs[s].vol = 2.0 * crate::route::capacity(Way::Street);
        g.year_set(1927);
        g.county_week();
        assert_eq!(g.net.segs[s].way, Way::Avenue);
        // Moved back again to front it, but for those with no room
        // behind them (the hillside), cleared and told.
        let standing = g.plots.iter().filter(|p| p.building.is_some()).count();
        let cleared = houses - standing;
        assert_eq!(fronting(&g, s).iter().filter(|&&k| g.plots[k].building.is_some()).count(), along.len() - cleared);
        assert!(cleared < along.len() / 3, "{cleared} of {} cleared", along.len());
        assert!(cleared == 0 || g.log.last().unwrap().contains(&format!("clears {cleared} buildings")), "{:?}", g.log.last());
        // Not a boulevard until 1950.
        g.net.segs[s].vol = 2.0 * crate::route::capacity(Way::Avenue);
        g.year_set(1940);
        g.county_week();
        assert_eq!(g.net.segs[s].way, Way::Avenue);
        g.year_set(1950);
        g.county_week();
        assert_eq!(g.net.segs[s].way, Way::Boulevard);
        // A quiet road in is paved but stays a lane.
        let mut q = Game::open(9);
        q.year_set(1916);
        q.county_week();
        assert_eq!((q.net.segs[s].way, q.net.segs[s].surface()), (Way::Lane, SETTS));
        q.year_set(1925);
        q.county_week();
        assert_eq!((q.net.segs[s].way, q.net.segs[s].surface()), (Way::Lane, ASPHALT));
    }

    #[test]
    fn the_next_widening_follows_the_eras() {
        assert_eq!(next_widening(Way::Lane), Some((Way::Street, 1915)));
        assert_eq!(next_widening(Way::Street), Some((Way::Avenue, 1925)));
        assert_eq!(next_widening(Way::Avenue), Some((Way::Boulevard, 1950)));
        assert_eq!(next_widening(Way::Boulevard), None);
        assert_eq!(widest_in(1914), None);
        assert_eq!(widest_in(1930), Some(Way::Avenue));
    }
}
