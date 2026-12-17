//! Lots: neighbouring plots taken together for one building, from two
//! side by side up to a whole block. The road sets how far a lot may run
//! (`LOT_AVENUE`, `LOT_BOULEVARD`), and demand, desirability and land
//! value how much of that a builder goes for (`Game::push`). They take the
//! smallest lot that holds what the town wants there, so a building goes
//! up before it goes out (`Game::develop`). When a lot's building goes,
//! the lot is laid out as plots again (`Game::break_up`).

use crate::game::Game;
use crate::geom::*;
use crate::net::Way;
use crate::plots::{area, centroid, hull, inside, shared, tidy, BKind, Building, Plot, FOOT, MAX_SIDES};
use crate::sim::Wants;

/// How far a lot runs along the road and back from it, in plots, at most:
/// on a street or lane, an avenue and a boulevard.
pub const LOT_STREET: (u8, u8) = (2, 1);
pub const LOT_AVENUE: (u8, u8) = (4, 2);
pub const LOT_BOULEVARD: (u8, u8) = (8, 3);
/// How much of the way to the greatest demand (`Game::push`) takes the
/// plots backing onto a lot too, on an avenue or boulevard with transit.
const THROUGH_PUSH: f32 = 0.6;
/// The most of the block a lot takes back from its road, through to the
/// next.
const THROUGH_DEPTH: u8 = 7;
/// How much of its height on less ground a building keeps on more, at
/// least, for a builder to take it.
const STAY_TALL: f32 = 0.8;
/// The plots a whole block's building covers at least (the floors table's
/// last class, `plots::top_floors`).
pub const WHOLE_BLOCK: f32 = 10.0;

/// Plots to take together: `takes` go, and the plot they started from
/// becomes `plot`, its building `wide` plots across and `deep` back.
#[derive(Clone, Debug)]
pub struct Lot {
    pub takes: Vec<usize>,
    pub plot: Plot,
    pub wide: u8,
    pub deep: u8,
}

impl Lot {
    pub fn ground(&self) -> f32 {
        self.wide as f32 * self.deep as f32
    }
}

/// Two plots side by side as one (3 to 6 sides, the building across both
/// fronts): `pa`'s fields kept but its outline. None if the two don't make
/// one tidy plot.
pub fn joined(pa: &Plot, pb: &Plot) -> Option<Plot> {
    let mut pts = pa.poly.clone();
    pts.extend(pb.poly.iter().copied());
    let poly = tidy(&hull(&pts));
    if poly.len() < 3 || poly.len() > MAX_SIDES || area(&poly).abs() > (pa.area() + pb.area()) * 1.1 {
        return None;
    }
    let (first, second) = if dist(pa.front[1], pb.front[0]) < BESIDE { (pa, pb) } else { (pb, pa) };
    let mut p = pa.clone();
    p.front = [first.front[0], second.front[1]];
    p.foot = [first.foot[0], second.foot[1], second.foot[2], first.foot[3]];
    p.face = norm(add(mul(pa.face, pa.lots as f32), mul(pb.face, pb.lots as f32)));
    p.centre = centroid(&p.foot);
    p.poly = poly;
    p.lots = pa.lots + pb.lots;
    Some(p)
}

/// How close two plots' fronts meet to be side by side.
const BESIDE: f32 = 0.08;

/// Whether plot b is next to plot a on its street and side.
fn side_by_side(pa: &Plot, pb: &Plot) -> bool {
    pb.street == pa.street && pb.left == pa.left && dist(pa.front[1], pb.front[0]).min(dist(pa.front[0], pb.front[1])) < BESIDE
}

/// A round of joining plots: which have gone into others' lots, and all by
/// the ends of their fronts, to find the ones side by side.
pub(crate) struct Joins {
    pub(crate) gone: Vec<bool>,
    by_front: crate::near::Cells,
}

/// Cells of the plots by their fronts.
const FRONT_CELL: f32 = 2.0;
/// No plot's middle is farther than this from the ends of its front.
const FRONT_REACH: f32 = 12.0;

impl Joins {
    pub(crate) fn new(plots: &[Plot]) -> Joins {
        let ends = || plots.iter().flat_map(|p| p.front);
        let lo = ends().fold([f32::MAX; 2], |l, q| [l[0].min(q[0]), l[1].min(q[1])]);
        let hi = ends().fold([f32::MIN; 2], |h, q| [h[0].max(q[0]), h[1].max(q[1])]);
        let (lo, hi) = if plots.is_empty() { ([0.0; 2], [0.0; 2]) } else { (lo, hi) };
        let mut j = Joins { gone: vec![false; plots.len()], by_front: crate::near::Cells::new(lo, hi, FRONT_CELL) };
        plots.iter().enumerate().for_each(|(k, p)| j.put(k, p));
        j
    }

    /// Plot k's front is now this (where it was is looked at too, and
    /// passed over).
    pub(crate) fn put(&mut self, k: usize, p: &Plot) {
        p.front.iter().for_each(|&q| self.by_front.insert(q, q, k));
    }

    /// Every plot with a front ending within `r` of one of these, and some
    /// others, ascending.
    fn near(&self, at: &[P], r: f32) -> Vec<usize> {
        let (mut out, mut some) = (Vec::new(), Vec::new());
        for &q in at {
            self.by_front.touching([q[0] - r, q[1] - r], [q[0] + r, q[1] + r], &mut some);
            out.append(&mut some);
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// The plot with its building running `d` plots back from the road, if
/// its land does.
fn deepened(p: &Plot, d: u8) -> Option<Plot> {
    let back = mul(p.face, -FOOT * d as f32);
    let mut q = p.clone();
    q.foot = [p.foot[0], p.foot[1], add(p.foot[1], back), add(p.foot[0], back)];
    q.centre = centroid(&q.foot);
    q.foot.iter().all(|&c| inside(&q.poly, lerp(c, q.centre, 0.02))).then_some(q)
}

impl Game {
    /// How far a lot on plot k may run along its road and back from it.
    pub fn lot_limits(&self, k: usize) -> (u8, u8) {
        match self.front_way(k) {
            Some(Way::Boulevard) => LOT_BOULEVARD,
            Some(Way::Avenue) => LOT_AVENUE,
            _ => LOT_STREET,
        }
    }

    /// How many plots across a lot on plot k may run with the town pushing
    /// this hard for it (0 to 1): two, up to all its road takes.
    pub fn lot_across(&self, k: usize, push: f32) -> u8 {
        let most = self.lot_limits(k).0;
        2 + ((most - 2) as f32 * push).round() as u8
    }

    /// The plot beside plot k on its street and side, either way, for
    /// which `ok` holds.
    pub(crate) fn beside(&self, k: usize, joins: &Joins, ok: impl Fn(usize) -> bool) -> Option<usize> {
        let pa = &self.plots[k];
        joins.near(&pa.front, BESIDE).into_iter().find(|&b| b != k && side_by_side(pa, &self.plots[b]) && ok(b))
    }

    /// Whether a building on this plot would stand clear of every way (a
    /// long lot round the inside of a bend would reach over the road) and
    /// of the services.
    fn lot_clear(&self, p: &Plot) -> bool {
        let n = 2 * p.lots.clamp(2, 8) as usize;
        let [f0, f1, b1, b0] = p.foot.map(|q| lerp(q, p.centre, 0.04));
        let ways = (0..=n).all(|i| {
            let u = i as f32 / n as f32;
            (0..=n).all(|j| {
                let q = lerp(lerp(f0, f1, u), lerp(b0, b1, u), j as f32 / n as f32);
                self.net.nearest_on(q, 2.0, |_| true).is_none_or(|(s, _, _, d)| d >= self.net.segs[s].way.half() - 0.03)
            })
        });
        ways && self.clear_of_services(&p.poly)
    }

    /// The lots plot k could be the start of, taking in plots `ok` allows,
    /// with the town pushing this hard (0 to 1), least ground first. Its
    /// own ground first if it's a lot already.
    pub(crate) fn lots_at(&self, k: usize, push: f32, joins: &Joins, ok: impl Fn(usize) -> bool) -> Vec<Lot> {
        let across = self.lot_across(k, push).max(self.plots[k].lots);
        let deep = 1 + ((self.lot_limits(k).1 - 1) as f32 * (2.0 * push).min(1.0)).round() as u8;
        // Along the road, a neighbour at a time, from whichever end goes on.
        let mut runs: Vec<(Vec<usize>, Plot)> = Vec::new();
        let (mut takes, mut plot) = (Vec::new(), self.plots[k].clone());
        if plot.lots > 1 {
            runs.push((Vec::new(), plot.clone()));
        }
        while plot.lots < across {
            let next = joins.near(&plot.front, BESIDE).into_iter().find_map(|j| {
                let pj = &self.plots[j];
                if j == k || takes.contains(&j) || plot.lots + pj.lots > across || !side_by_side(&plot, pj) || !ok(j) {
                    return None;
                }
                joined(&plot, pj).filter(|p| self.lot_clear(p)).map(|p| (j, p))
            });
            let Some((j, p)) = next else { break };
            takes.push(j);
            plot = p;
            runs.push((takes.clone(), plot.clone()));
        }
        let mut out: Vec<Lot> = Vec::new();
        for (takes, plot) in &runs {
            for d in 1..=deep {
                let Some(p) = deepened(plot, d).filter(|p| d == 1 || self.lot_clear(p)) else { break };
                out.push(Lot { takes: takes.clone(), plot: p, wide: plot.lots, deep: d });
            }
        }
        // (Of two the same size, the squarer.)
        out.sort_by_key(|l| (l.wide as u32 * l.deep as u32, l.wide.abs_diff(l.deep)));
        out.dedup_by_key(|l| l.wide as u32 * l.deep as u32);
        // Through the block, at the greatest demand.
        if push >= THROUGH_PUSH
            && self.lot_limits(k) != LOT_STREET
            && let Some((takes, plot)) = runs.last()
            && self.on_transit(k, &self.depot_spots())
            && let Some(l) = self.through(k, takes, plot, joins, &ok)
            && out.last().is_none_or(|o| l.ground() > o.ground())
        {
            out.push(l);
        }
        out
    }

    /// A run of plots with those backing onto it, through to the next
    /// road: all `ok`, and together one tidy lot that leaves no piece of a
    /// neighbour's.
    fn through(&self, k: usize, run: &[usize], plot: &Plot, joins: &Joins, ok: &impl Fn(usize) -> bool) -> Option<Lot> {
        let right = norm(sub(plot.front[1], plot.front[0]));
        let half = 0.5 * dist(plot.front[0], plot.front[1]);
        let fm = lerp(plot.front[0], plot.front[1], 0.5);
        let reach = THROUGH_DEPTH as f32 + 1.0;
        let mut takes = run.to_vec();
        let mut poly = plot.poly.clone();
        let mut own = plot.area();
        // Those behind it, then any the lot's outline now runs into.
        let behind = |j: usize| {
            let p = &self.plots[j];
            let d = sub(centroid(&p.poly), fm);
            dot(p.face, plot.face) < -0.95 && dot(d, right).abs() < half - 0.3 && (0.0..reach).contains(&-dot(d, plot.face))
        };
        let about = joins.near(&[fm], half + 2.0 * reach + FRONT_REACH);
        let mut first = true;
        loop {
            let more: Vec<usize> = about
                .iter()
                .copied()
                .filter(|&j| j != k && !takes.contains(&j) && if first { behind(j) } else { dist(self.plots[j].centre, fm) < 2.0 * reach && shared(&poly, &self.plots[j].poly) > 0.05 })
                .collect();
            if more.is_empty() {
                if first {
                    return None;
                }
                break;
            }
            first = false;
            if takes.len() + more.len() > 24 || more.iter().any(|&j| !ok(j)) {
                return None;
            }
            let mut pts = poly;
            for &j in &more {
                pts.extend(self.plots[j].poly.iter().copied());
                own += self.plots[j].area();
            }
            takes.extend(more);
            poly = tidy(&hull(&pts));
        }
        if poly.len() < 3 || poly.len() > MAX_SIDES || area(&poly).abs() > own * 1.12 {
            return None;
        }
        let mut p = plot.clone();
        p.poly = poly;
        let (d, p) = (2..=THROUGH_DEPTH).rev().find_map(|d| deepened(&p, d).map(|p| (d, p)))?;
        self.lot_clear(&p).then_some(Lot { takes, plot: p, wide: plot.lots, deep: d })
    }

    /// What a builder would put up for `kind` starting from plot k, taking
    /// in plots `ok` allows, with room wanted for `room` more people or
    /// jobs: the smallest lot that holds them at the height the land takes
    /// (`Game::floors_for`), no taller than they fill. The smallest lot
    /// there is gets at least a usual building; more ground is only taken
    /// for one at least that high, and not much lower than on less
    /// (`STAY_TALL`). None without a lot of two plots or more.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn develop(&self, k: usize, kind: BKind, variant: u8, room: f32, want: &Wants, joins: &Joins, ok: impl Fn(usize) -> bool) -> Option<(Lot, Building)> {
        let mut b = Building::new(kind, variant);
        b.style = self.style_now();
        b.setting = self.plots[k].building.map_or(b.setting, |b| b.setting);
        b.wide = 2;
        let usual = b.usual_floors();
        let homes = kind.zone() == crate::plots::Zone::Res;
        let mut best: Option<(Lot, Building)> = None;
        for lot in self.lots_at(k, self.push_for(k, &b, want), joins, ok) {
            (b.wide, b.deep) = (lot.wide, lot.deep);
            // Those living there now move in.
            let there: f32 = if homes { lot.takes.iter().chain([&k]).filter_map(|&j| self.plots[j].building).map(|b| b.occ as f32).sum() } else { 0.0 };
            let floor = kind.per_floor() * lot.ground();
            let top = self.floors_for(k, &b, want);
            let fill = ((room + there) / floor).floor().clamp(0.0, 255.0) as u8;
            let floors = if best.is_none() { top.min(fill.max(usual)) } else { top.min(fill) };
            if best.as_ref().is_some_and(|(_, o)| floors < usual.max((o.floors as f32 * STAY_TALL).ceil() as u8) || floor * floors as f32 <= o.cap as f32) {
                continue;
            }
            b.floors = floors;
            b.cap = b.level_cap();
            b.occ = there.min(b.cap as f32) as u16;
            let holds = b.cap as f32 >= room + there;
            best = Some((lot, b));
            if holds {
                break;
            }
        }
        best
    }

    /// Put a lot's building up: plot k becomes the lot, and those it takes
    /// are marked `gone`, for `drop_gone` once the week's are all up.
    pub(crate) fn build_lot(&mut self, k: usize, lot: Lot, b: Building, joins: &mut Joins) {
        for &j in &lot.takes {
            joins.gone[j] = true;
        }
        self.plots[k] = lot.plot;
        joins.put(k, &self.plots[k]);
        self.plots[k].building = Some(b);
    }

    /// Drop the plots taken into others' lots.
    pub(crate) fn drop_gone(&mut self, gone: &[bool]) {
        if gone.contains(&true) {
            let mut k = 0;
            self.plots.retain(|_| {
                k += 1;
                !gone[k - 1]
            });
        }
    }

    /// Lots whose building has gone are laid out as plots again, zoned as
    /// the lot was.
    pub(crate) fn break_up(&mut self) {
        let bare = |p: &Plot| p.lots > 1 && p.building.is_none() && !p.parking && !p.green;
        if !self.plots.iter().any(bare) {
            return;
        }
        let (was, rest): (Vec<Plot>, Vec<Plot>) = std::mem::take(&mut self.plots).into_iter().partition(bare);
        self.plots = rest;
        self.refresh_plots();
        for p in self.plots.iter_mut().filter(|p| p.bare()) {
            if let Some(w) = was.iter().find(|w| inside(&w.poly, p.centre)) {
                (p.zone, p.st, p.historic) = (w.zone, w.st, w.historic);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plots::{Building, Zone};
    use crate::Map;

    /// A flat town with blocks between a boulevard, two avenues and two
    /// streets, on dear, desirable land, its plots zoned for `zone`, in
    /// `year`, with a tram or bus on the boulevard (and nothing built).
    fn blocks(year: i32, zone: Zone) -> Game {
        let mut g = Game::on(Map::flat(9, [128.0, 128.0]));
        g.own_all();
        g.money = 1e9;
        g.year_set(1915);
        let rows = [(36.0, Way::Street), (43.0, Way::Avenue), (51.0, Way::Boulevard), (59.0, Way::Avenue), (66.0, Way::Street)];
        for &(y, way) in &rows {
            g.build_way(&straight([44.0, y], [80.0, y]), way, false);
        }
        for x in [44.0, 56.0, 68.0, 80.0] {
            for w in rows.windows(2) {
                g.build_way(&straight([x, w[0].0], [x, w[1].0]), Way::Street, false);
            }
        }
        g.year_set(year);
        for s in g.net.segs.iter_mut().filter(|s| s.way == Way::Boulevard) {
            s.tram = true;
        }
        for p in g.plots.iter_mut() {
            p.zone = Some(zone);
            p.st.linked = true;
            (p.st.desir, p.st.land_value) = (1.0, 1.0);
        }
        g
    }

    /// A plot halfway along a block of the boulevard (the avenue, the
    /// street).
    fn on(g: &Game, way: Way) -> usize {
        (0..g.plots.len()).filter(|&k| g.front_way(k) == Some(way)).min_by(|&a, &b| dist(g.plots[a].centre, [62.0, g.plots[a].centre[1]]).total_cmp(&dist(g.plots[b].centre, [62.0, g.plots[b].centre[1]]))).unwrap()
    }

    /// No two plots overlap, and buildings stand on their own.
    fn sound(g: &Game) {
        for (i, a) in g.plots.iter().enumerate() {
            assert!(a.foot.iter().all(|&q| inside(&a.poly, lerp(q, a.centre, 0.03))), "{:?} off its plot", a.foot);
            for b in &g.plots[i + 1..] {
                assert!(shared(&a.poly, &b.poly) < 0.3, "{:?} and {:?} overlap by {}", a.centre, b.centre, shared(&a.poly, &b.poly));
            }
        }
    }

    const ALL: Wants = Wants { res: 2.0, com: 2.0, office: 2.0, vacancy: 0.0, lift: 0.0, town: 1.0, around: crate::needs::Around { parks: Vec::new(), depots: Vec::new() } };

    #[test]
    fn the_road_and_the_push_set_how_far_a_lot_runs() {
        let g = blocks(1975, Zone::Com);
        let most = |way: Way, push: f32| {
            let lots = g.lots_at(on(&g, way), push, &Joins::new(&g.plots), |_| true);
            for w in lots.windows(2) {
                assert!(w[0].ground() < w[1].ground(), "least first");
            }
            lots.last().map(|l| (l.wide, l.deep)).unwrap()
        };
        assert_eq!(most(Way::Street, 1.0), (2, 1));
        assert_eq!(most(Way::Avenue, 0.0), (2, 1));
        assert_eq!(most(Way::Boulevard, 0.0), (2, 1));
        assert_eq!(most(Way::Avenue, 0.5), (3, 2));
        let (w, d) = most(Way::Boulevard, 0.5);
        assert!(w == 5 && d == 3, "{w} by {d}");
        // Through to the next road with the most demand, on transit.
        let (w, d) = most(Way::Boulevard, 1.0);
        assert!(w == 8 && d >= 5, "{w} by {d}");
        let mut g2 = g.clone();
        for s in g2.net.segs.iter_mut() {
            s.tram = false;
        }
        let l = g2.lots_at(on(&g2, Way::Boulevard), 1.0, &Joins::new(&g2.plots), |_| true);
        assert_eq!(l.last().map(|l| (l.wide, l.deep)), Some((8, 3)), "only the road's own side without transit");
        // Only with the plots it's allowed.
        assert!(g.lots_at(on(&g, Way::Boulevard), 1.0, &Joins::new(&g.plots), |_| false).is_empty());
    }

    #[test]
    fn a_builder_takes_the_least_ground_that_holds_whats_wanted() {
        let g = blocks(1975, Zone::Com);
        let k = on(&g, Way::Boulevard);
        let build = |room: f32| g.develop(k, BKind::Office, 3, room, &ALL, &Joins::new(&g.plots), |_| true).unwrap().1;
        let small = build(150.0);
        assert_eq!((small.wide, small.deep), (2, 1));
        assert!(small.cap <= 150, "no taller than it fills: {small:?}");
        let mut last = small;
        for room in [400.0, 1000.0, 3000.0, 9000.0] {
            let b = build(room);
            assert!(b.cap > last.cap && b.plots() >= last.plots() && b.cap as f32 <= room, "{room}: {b:?} after {last:?}");
            assert!(b.floors <= crate::plots::top_floors(3, b.plots()));
            last = b;
        }
        assert!(last.floors >= 40 && last.plots() >= WHOLE_BLOCK, "{last:?}");
        // With hardly any call for it, the usual on two plots.
        let b = build(1.0);
        assert_eq!((b.wide, b.deep, b.floors), (2, 1, 9));
        // Off a big road with transit a whole block stays at half a block's
        // height.
        let mut g2 = g.clone();
        for s in g2.net.segs.iter_mut() {
            s.tram = false;
        }
        let b = g2.develop(k, BKind::Office, 3, 20_000.0, &ALL, &Joins::new(&g2.plots), |_| true).unwrap().1;
        assert!(b.plots() >= WHOLE_BLOCK && b.floors <= 40, "{b:?}");
    }

    #[test]
    fn a_lots_building_stays_when_roads_change_and_its_plots_come_back_when_it_goes() {
        let mut g = blocks(1975, Zone::Com);
        let k = on(&g, Way::Boulevard);
        let before = g.plots.len();
        let (lot, b) = g.develop(k, BKind::Office, 3, 30_000.0, &ALL, &Joins::new(&g.plots), |_| true).unwrap();
        assert!(lot.takes.len() >= 12, "{}", lot.takes.len());
        let mut joins = Joins::new(&g.plots);
        let wide = lot.wide;
        g.build_lot(k, lot, b, &mut joins);
        g.drop_gone(&joins.gone);
        sound(&g);
        let at = g.plots.iter().position(|p| p.building.is_some()).unwrap();
        let (foot, poly) = (g.plots[at].foot, g.plots[at].poly.clone());
        // A street elsewhere, and everything laid out again.
        g.build_way(&straight([80.0, 66.0], [92.0, 66.0]), Way::Street, false);
        g.refresh_plots();
        let p = g.plots.iter().find(|p| p.building.is_some()).unwrap();
        assert_eq!((p.foot, &p.poly), (foot, &poly));
        sound(&g);
        // Built over again, it's no wider than it stands along the road
        // (it was as many plots wide as it had taken: 20 and more).
        let at = g.plots.iter().position(|p| p.building.is_some()).unwrap();
        let again = g.lots_at(at, 1.0, &Joins::new(&g.plots), |_| false);
        assert!(!again.is_empty() && again.iter().all(|l| l.wide == wide), "{wide}: {:?}", again.iter().map(|l| (l.wide, l.deep)).collect::<Vec<_>>());
        // Knocked down, its land is plots again, zoned as it was.
        let n = g.plots.len();
        let at = g.plots.iter().position(|p| p.building.is_some()).unwrap();
        g.plots[at].building = None;
        g.break_up();
        sound(&g);
        assert!(g.plots.iter().all(|p| p.lots == 1));
        assert!(g.plots.len() >= n + 11, "{} plots, {n} with the block, {before} before it", g.plots.len());
        let back: Vec<_> = g.plots.iter().filter(|p| inside(&poly, p.centre)).collect();

        assert!(back.len() >= 12 && back.iter().all(|p| p.zone == Some(Zone::Com) && p.st.linked), "{}", back.len());
    }

    #[test]
    fn busy_neighbours_merge_along_the_block_as_far_as_the_road_takes() {
        let grown = |way: Way, want: f32| {
            let mut g = blocks(1905, Zone::Com);
            g.town.housing_demand = 1e4;
            for p in g.plots.iter_mut() {
                let mut b = Building::new(BKind::Shop, 0);
                (b.occ, b.age_weeks) = (b.cap, 500);
                p.building = Some(b);
            }
            // (The whole town's shops are few for it.)
            g.town.stats.pop = 1;
            let mut rng = crate::sim::Rng(7);
            for _ in 0..400 {
                for p in g.plots.iter_mut() {
                    (p.st.desir, p.st.land_value) = (1.0, if want > 0.0 { 1.0 } else { 0.5 });
                    if let Some(b) = p.building.as_mut() {
                        (b.occ, b.age_weeks, b.condition) = (b.cap, 500, 1.0);
                    }
                }
                g.merge_plots_wanting(&mut rng, &Wants { com: want, ..ALL });
            }
            sound(&g);
            (0..g.plots.len()).filter(|&k| g.front_way(k) == Some(way)).map(|k| g.plots[k].building.unwrap().wide).max().unwrap()
        };
        assert_eq!(grown(Way::Street, 2.0), 2);
        assert_eq!(grown(Way::Boulevard, 0.0), 2, "two, as ever, with no push");
        assert!((3..=4).contains(&grown(Way::Avenue, 2.0)));
        assert!(grown(Way::Boulevard, 2.0) >= 6);
    }
}
