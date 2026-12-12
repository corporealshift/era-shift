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

use crate::game::{too_close, Game};
use crate::geom::*;
use crate::modern::{ASPHALT, SETTS, SURFACE_CAPACITY, SURFACE_NAMES};
use crate::net::{closest_on, Way};
use crate::plots::{shared, Plot, MAX_SLOPE};
use crate::preview::Loss;
use crate::rail::DEPOT_TRACK;
use crate::route::capacity;
use crate::services::Service;

/// The surface the county lays the road in with, from each year.
pub const PAVE: [(i32, u8); 2] = [(1915, SETTS), (1925, ASPHALT)];
/// The widest the county makes it, from each year.
pub const WIDEST: [(i32, Way); 3] = [(1915, Way::Street), (1925, Way::Avenue), (1950, Way::Boulevard)];
/// A stretch whose traffic is more than this share of what it carries
/// before it slows is widened.
pub const BUSY: f32 = 0.9;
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
        g.vol / (capacity(g.way) * if motor { SURFACE_CAPACITY[g.surface() as usize] } else { 1.0 })
    }

    /// The county's work on the road in, each January (see the module).
    pub(crate) fn county_month(&mut self) {
        if !self.month.is_multiple_of(12) {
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
        let stood: Vec<bool> = self.plots.iter().map(|p| !p.bare() && self.stays(p)).collect();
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
        for (k, p) in self.plots.iter().enumerate() {
            if !stood[k] || self.stays(p) {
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
                self.stays(np)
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
        g.net.segs[s].vol = 200.0;
        g.county_month();
        assert_eq!((g.net.segs[s].way, g.net.segs[s].surface()), (Way::Lane, crate::modern::DIRT));
        g.year_set(1926);
        g.county_month();
        let sg = g.net.segs[s];
        assert_eq!((sg.way, sg.surface(), sg.county), (Way::Street, ASPHALT, true));
        assert_eq!(g.plots.iter().filter(|p| p.building.is_some()).count(), houses, "the houses moved back");
        assert_eq!(fronting(&g, s).iter().filter(|&&k| g.plots[k].building.is_some()).count(), along.len(), "and front the wider road");
        assert!(g.log.last().unwrap().contains("widened the road in to a street"), "{:?}", g.log.last());
        // Still busy a year on: an avenue (from 1925).
        g.net.segs[s].vol = 200.0;
        g.year_set(1927);
        g.county_month();
        assert_eq!(g.net.segs[s].way, Way::Avenue);
        assert_eq!(fronting(&g, s).iter().filter(|&&k| g.plots[k].building.is_some()).count(), along.len());
        // Not a boulevard until 1950.
        g.net.segs[s].vol = 400.0;
        g.year_set(1940);
        g.county_month();
        assert_eq!(g.net.segs[s].way, Way::Avenue);
        g.year_set(1950);
        g.county_month();
        assert_eq!(g.net.segs[s].way, Way::Boulevard);
        // A quiet road in is paved but stays a lane.
        let mut q = Game::open(9);
        q.year_set(1916);
        q.county_month();
        assert_eq!((q.net.segs[s].way, q.net.segs[s].surface()), (Way::Lane, SETTS));
        q.year_set(1925);
        q.county_month();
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
