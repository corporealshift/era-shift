//! Undo for the player's builds (Ctrl+Z), brought over from the tile game.
//!
//! Before a click the front end takes a `Mark`; if the click changed the
//! town, `Game::undo_step` turns the mark into an `UndoStep`. A step holds
//! the ways as they were, the plots and services the build took away or
//! changed (as they were), where the ones it added stand, the land and
//! levees if it changed them, the woods it cleared, and what it cost.
//! `Game::undo` puts them back, refunding the cost, for up to `UNDO_WEEKS`
//! after the build. The town's growth since is left alone: plots and
//! services the build didn't touch keep what happened to them, and the ways
//! it didn't touch keep their wear and traffic. Undo isn't saved with the
//! town.

use crate::game::Game;
use crate::geom::P;
use crate::net::{Net, Seg};
use crate::plots::Plot;
use crate::services::Site;
use std::collections::HashSet;

/// How long after a build it can still be undone.
pub const UNDO_WEEKS: u32 = 6;
/// How many builds are kept.
pub const UNDO_DEPTH: usize = 20;

/// The town as a build found it.
#[derive(Clone)]
pub struct Mark {
    net: Net,
    plots: Vec<Plot>,
    services: Vec<Site>,
    land: crate::land::Land,
    levees: Vec<[P; 2]>,
    woods: Vec<f32>,
    height: Vec<f32>,
    money: f64,
    week: u32,
    roads_asked: Vec<crate::county::RoadAsked>,
}

#[derive(Clone, Debug)]
pub struct UndoStep {
    pub what: String,
    pub week: u32,
    /// What the build cost (less any salvage).
    pub cost: f64,
    net: Option<Net>,
    /// Ways the build changed (their places, as they were).
    touched: HashSet<SegKey>,
    plots_back: Vec<Plot>,
    plots_added: HashSet<PlotKey>,
    services_back: Vec<Site>,
    services_added: HashSet<SiteKey>,
    land: Option<crate::land::Land>,
    /// Roads in it asked the county for (still being laid: they take
    /// longer than undo lasts).
    roads_asked: Vec<crate::county::RoadAsked>,
    levees: Option<Vec<[P; 2]>>,
    woods: Vec<(usize, f32)>,
    /// The ground a way levelled, as it was.
    height: Vec<(usize, f32)>,
}

type PlotKey = [u32; 6];
type SiteKey = [u32; 8];
type SegKey = [u32; 12];

fn bits(v: &[f32]) -> impl Iterator<Item = u32> + '_ {
    v.iter().map(|x| x.to_bits())
}

fn plot_key(p: &Plot) -> PlotKey {
    let mut k = [0; 6];
    for (o, b) in k.iter_mut().zip(bits(&[p.front[0][0], p.front[0][1], p.front[1][0], p.front[1][1], p.centre[0], p.centre[1]])) {
        *o = b;
    }
    k
}

/// What the player made of a plot (its zone, building, parking), as
/// opposed to its street number, which a fresh layout renumbers.
fn plot_same(a: &Plot, b: &Plot) -> bool {
    plot_key(a) == plot_key(b) && a.zone == b.zone && a.building == b.building && a.parking == b.parking && a.green == b.green && a.historic == b.historic && a.poly == b.poly
}

fn site_key(s: &Site) -> SiteKey {
    let c = s.corners;
    let mut k = [0; 8];
    for (o, b) in k.iter_mut().zip(bits(&[c[0][0], c[0][1], c[1][0], c[1][1], c[2][0], c[2][1], c[3][0], c[3][1]])) {
        *o = b;
    }
    k
}

fn seg_key(net: &Net, s: &Seg) -> SegKey {
    let mut k = [0; 12];
    k[..10].copy_from_slice(&place_key(net, s));
    k[10] = s.way as u32;
    k[11] = s.built as u32;
    k
}

/// Where a way runs, whatever it is.
fn place_key(net: &Net, s: &Seg) -> [u32; 10] {
    let (a, b) = (&net.nodes[s.a], &net.nodes[s.b]);
    let mut k = [0; 10];
    for (o, v) in k.iter_mut().zip(bits(&[a.p[0], a.p[1], a.elev, b.p[0], b.p[1], b.elev, s.c[0][0], s.c[0][1], s.c[1][0], s.c[1][1]])) {
        *o = v;
    }
    k
}

impl Game {
    /// The town before a build (taken on every click, so it's what a build
    /// can change and no more).
    pub fn undo_mark(&self) -> Mark {
        Mark {
            net: self.net.clone(),
            plots: self.plots.iter().filter(|p| !p.bare()).cloned().collect(),
            services: self.services.clone(),
            land: self.land.clone(),
            levees: self.utilities.levees.clone(),
            woods: self.map.ground.woods.v.clone(),
            height: self.map.ground.height.v.clone(),
            money: self.money,
            week: self.week,
            roads_asked: self.roads_in.asked.clone(),
        }
    }

    /// What a click did since `m`, to undo; None if it changed nothing.
    pub fn undo_step(&self, m: Mark, what: &str) -> Option<UndoStep> {
        let net = (m.net != self.net).then_some(m.net);
        let touched = net
            .as_ref()
            .map(|before| {
                let after: HashSet<(SegKey, u64)> = self.net.segs.iter().map(|s| (seg_key(&self.net, s), seg_state(s))).collect();
                before.segs.iter().filter(|s| !after.contains(&(seg_key(before, s), seg_state(s)))).map(|s| seg_key(before, s)).collect()
            })
            .unwrap_or_default();
        let now: Vec<&Plot> = self.plots.iter().filter(|p| !p.bare()).collect();
        let plots_back: Vec<Plot> = m.plots.iter().filter(|b| !now.iter().any(|a| plot_same(a, b))).cloned().collect();
        let plots_added: HashSet<PlotKey> = now.iter().filter(|a| !m.plots.iter().any(|b| plot_same(a, b))).map(|a| plot_key(a)).collect();
        let services_back: Vec<Site> = m.services.iter().filter(|b| !self.services.contains(b)).cloned().collect();
        let services_added: HashSet<SiteKey> = self.services.iter().filter(|a| !m.services.contains(a)).map(site_key).collect();
        let land = (m.land != self.land).then_some(m.land);
        let levees = (m.levees != self.utilities.levees).then_some(m.levees);
        let diff = |before: &[f32], now: &[f32]| -> Vec<(usize, f32)> { before.iter().zip(now).enumerate().filter(|(_, (a, b))| a != b).map(|(i, (a, _))| (i, *a)).collect() };
        let woods = diff(&m.woods, &self.map.ground.woods.v);
        let height = diff(&m.height, &self.map.ground.height.v);
        let cost = m.money - self.money;
        let roads_asked: Vec<crate::county::RoadAsked> = self.roads_in.asked.iter().filter(|a| !m.roads_asked.contains(a)).copied().collect();
        let nothing = roads_asked.is_empty()
            && net.is_none() && plots_back.is_empty() && plots_added.is_empty() && services_back.is_empty() && services_added.is_empty() && land.is_none() && levees.is_none() && woods.is_empty() && height.is_empty() && cost == 0.0;
        (!nothing).then(|| UndoStep { what: what.to_string(), week: m.week, cost, net, touched, plots_back, plots_added, services_back, services_added, land, roads_asked, levees, woods, height })
    }

    /// Whether `step` can still be undone.
    pub fn undo_ready(&self, step: &UndoStep) -> bool {
        self.week <= step.week + UNDO_WEEKS
    }

    /// Take back a build: what it changed as it was, its cost refunded.
    pub fn undo(&mut self, step: UndoStep) -> Result<String, String> {
        if !self.undo_ready(&step) {
            return Err(format!("Too long ago to undo (builds can be undone for {})", crate::calendar::months_text(UNDO_WEEKS)));
        }
        if let Some(mut net) = step.net {
            // Ways the build didn't change keep their wear and traffic since.
            let now: std::collections::HashMap<SegKey, &Seg> = self.net.segs.iter().map(|s| (seg_key(&self.net, s), s)).collect();
            // And the county's road keeps what the county has done to it
            // since (it paves and widens it in January).
            let county: std::collections::HashMap<[u32; 10], &Seg> = self.net.segs.iter().filter(|s| s.county).map(|s| (place_key(&self.net, s), s)).collect();
            let keys: Vec<SegKey> = net.segs.iter().map(|s| seg_key(&net, s)).collect();
            let places: Vec<[u32; 10]> = net.segs.iter().map(|s| place_key(&net, s)).collect();
            for ((s, k), at) in net.segs.iter_mut().zip(keys).zip(places) {
                if s.county
                    && let Some(c) = county.get(&at)
                {
                    (s.way, s.built, s.paved) = (c.way, c.built, c.paved);
                    (s.vol, s.trucks, s.riders, s.wear) = (c.vol, c.trucks, c.riders, c.wear);
                } else if !step.touched.contains(&k)
                    && let Some(c) = now.get(&k)
                {
                    s.vol = c.vol;
                    s.trucks = c.trucks;
                    s.riders = c.riders;
                    s.wear = c.wear;
                    (s.kerb.spaces, s.kerb.want, s.kerb.fill) = (c.kerb.spaces, c.kerb.want, c.kerb.fill);
                }
            }
            self.net = net;
        }
        self.services.retain(|s| !step.services_added.contains(&site_key(s)));
        self.services.extend(step.services_back);
        self.plots.retain(|p| !p.bare() && !step.plots_added.contains(&plot_key(p)));
        let back: Vec<Plot> = step.plots_back.into_iter().filter(|b| !self.plots.iter().any(|p| plot_key(p) == plot_key(b))).collect();
        self.plots.extend(back);
        self.roads_in.asked.retain(|a| !step.roads_asked.contains(a));
        if let Some(l) = step.land {
            self.land = l;
        }
        if let Some(l) = step.levees {
            self.utilities.levees = l;
        }
        for (i, v) in step.woods {
            if let Some(w) = self.map.ground.woods.v.get_mut(i) {
                *w = v;
            }
        }
        if !step.height.is_empty() {
            self.map.ground.edits.0 += 1;
        }
        for (i, v) in step.height {
            if let Some(h) = self.map.ground.height.v.get_mut(i) {
                *h = v;
            }
        }
        self.money += step.cost;
        self.refresh_plots();
        let msg = if step.cost >= 0.5 {
            format!("Undid {}: ${:.0} back", step.what, step.cost)
        } else if step.cost <= -0.5 {
            format!("Undid {}: the ${:.0} salvage paid back", step.what, -step.cost)
        } else {
            format!("Undid {}", step.what)
        };
        self.say(&msg);
        Ok(msg)
    }
}

/// What the player sets on a way (paving, track, sewer), to tell a way the
/// build changed from one it only passed.
fn seg_state(s: &Seg) -> u64 {
    let k = &s.kerb;
    (s.paved as u64) | (s.tram as u64) << 8 | (s.sewer as u64) << 9 | (s.county as u64) << 10 | (s.bus as u64) << 11 | (k.style as u64) << 12 | (k.left as u64) << 14 | (k.right as u64) << 15 | (k.meters as u64) << 16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Way;
    use crate::plots::Zone;

    /// A street from the road's end, east, and its plots.
    fn street(g: &mut Game) -> UndoStep {
        let e = g.map.road[1];
        let m = g.undo_mark();
        let b = [e, [e[0] + 4.0, e[1]], [e[0] + 8.0, e[1]], [e[0] + 12.0, e[1]]];
        let plan = g.build_way(&b, Way::Street, false);
        assert!(plan.problem.is_none(), "{:?}", plan.problem);
        g.undo_step(m, "Street").expect("a street changes the town")
    }

    #[test]
    fn undo_takes_a_street_back_and_refunds_it() {
        let mut g = Game::classic(1);
        let before = (g.money, g.net.segs.len(), g.plots.len());
        let step = street(&mut g);
        assert!(g.money < before.0 && g.net.segs.len() > before.1);
        assert!(step.cost > 0.0);
        g.undo(step).unwrap();
        assert_eq!((g.money, g.net.segs.len()), (before.0, before.1));
        assert_eq!(g.plots.len(), before.2);
        let fresh = Game::classic(1);
        assert!(g.map.ground.height == fresh.map.ground.height, "the ground as it was");
        assert!(g.map.ground.woods == fresh.map.ground.woods, "the woods as they were");
        assert!(g.net == fresh.net && g.plots == fresh.plots && g.services == fresh.services && g.land == fresh.land);
    }

    #[test]
    fn undoing_zoning_leaves_other_growth_alone() {
        let mut g = Game::classic(1);
        let s = street(&mut g);
        drop(s);
        // Zone two plots, as two builds.
        let ks: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].bare() && g.owns(g.plots[k].centre)).take(2).collect();
        assert_eq!(ks.len(), 2);
        let m = g.undo_mark();
        assert!(g.zone_plot(ks[0], Some(Zone::Res)).is_some());
        let first = g.undo_step(m, "Homes").unwrap();
        let kept = plot_key(&g.plots[ks[0]]);
        let m = g.undo_mark();
        let k1 = g.plots.iter().position(|p| p.bare() && g.owns(p.centre) && plot_key(p) != kept).unwrap();
        let other = plot_key(&g.plots[k1]);
        assert!(g.zone_plot(k1, Some(Zone::Res)).is_some());
        let second = g.undo_step(m, "Homes").unwrap();
        let money = g.money;
        g.undo(second).unwrap();
        assert_eq!(g.money, money, "zoning is free, so there's nothing to refund");
        assert!(g.plots.iter().any(|p| plot_key(p) == kept && p.zone == Some(Zone::Res)), "the first zoning stays");
        assert!(!g.plots.iter().any(|p| plot_key(p) == other && p.zone.is_some()), "the second is gone");
        g.undo(first).unwrap();
        assert!(g.plots.iter().all(|p| p.zone.is_none()));
        // A town in the red may still zone, to grow its way out.
        g.money = -2000.0;
        assert_eq!(g.zone_plot(k1, Some(Zone::Res)), Some(0.0));
        assert_eq!(g.money, -2000.0);
    }

    #[test]
    fn a_click_that_changes_nothing_is_not_a_step_and_old_builds_expire() {
        let mut g = Game::classic(1);
        let m = g.undo_mark();
        assert!(g.undo_step(m, "nothing").is_none());
        let step = street(&mut g);
        g.week += UNDO_WEEKS + 1;
        assert!(!g.undo_ready(&step));
        assert!(g.undo(step).unwrap_err().contains("Too long ago"));
    }

    #[test]
    fn undoing_a_street_brings_back_what_it_cleared_and_keeps_growth_since() {
        use crate::geom::straight;
        let mut g = Game::open(9);
        g.money = 1e6;
        let [x, y] = g.map.road[1];
        assert!(g.build_way(&straight([x, y], [x + 16.0, y]), Way::Street, false).problem.is_none());
        let a = g.plot_at([x + 5.5, y + 0.9]).or(g.plot_at([x + 5.5, y - 0.9])).unwrap();
        let (st, side) = (g.plots[a].street, g.plots[a].left);
        g.zone_side(a, Some(Zone::Res));
        let other: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].street == st && g.plots[k].left != side).collect();
        for k in other {
            g.zone_plot(k, Some(Zone::Com));
        }
        for _ in 0..60 {
            g.week_tick();
        }
        let built = |g: &Game| g.plots.iter().filter(|p| p.building.is_some()).count();
        let homes = built(&g);
        assert!(homes > 4, "{homes}");
        // A street across the built-up one, then taken back three months on.
        let segs = g.net.segs.len();
        let m = g.undo_mark();
        assert!(g.build_way(&straight([x + 8.0, y - 7.0], [x + 8.0, y + 7.0]), Way::Street, false).problem.is_none());
        let step = g.undo_step(m, "Street").unwrap();
        assert!(built(&g) < homes, "the street cleared some");
        for _ in 0..3 {
            g.week_tick();
        }
        let (worn, k0) = (g.net.segs.iter().map(|s| s.wear).sum::<f32>(), g.money);
        g.undo(step).unwrap();
        assert_eq!(g.net.segs.len(), segs);
        assert!(built(&g) >= homes - 1, "{} of {homes} back", built(&g));
        assert!(g.money > k0);
        // Wear on the ways it didn't change stays as it is now.
        assert!(g.net.segs.iter().map(|s| s.wear).sum::<f32>() <= worn + 1e-3);
        assert!(g.net.segs.iter().any(|s| s.wear > 0.0) || worn == 0.0);
    }
}
