//! A service expanded in place to its next size (issue #10): a fire station
//! into an engine company house where it stands, and that into the central
//! fire station, instead of a bigger one built elsewhere. Kyle: "Existing
//! services can be optionally upgraded in place to their larger building";
//! the next size, not smaller wings, and the buildings on the land it grows
//! onto cleared, as a park dragged over them clears them.
//!
//! It keeps its street front and grows along it and back from it, onto
//! the land beside and behind it: of the ways it could sit along the
//! front, the one that clears the fewest. The land must be the town's,
//! with no way and no other service on it. It costs what the bigger one
//! does more than it, as building the bigger one would (the money left as
//! it is until Kyle has played).
//!
//! Depots, docks and airports grow another way: across the map, piece by
//! piece, when trade asks for it (issue #13).

use crate::game::Game;
use crate::geom::*;
use crate::inspect::Upgrade;
use crate::plots::{centroid, inside, shared, MAX_SLOPE};
use crate::preview::Loss;
use crate::services::{Service, Site};
use crate::sizes::SIZES;
use crate::water::wet;

/// What expanding a service to its next size would take.
#[derive(Clone, Debug)]
pub struct Expansion {
    /// The site as it would be.
    pub site: Site,
    /// What it costs, at today's prices.
    pub cost: f64,
    /// The buildings it clears.
    pub clears: Loss,
}

/// Whether a kind expands in place: those in three sizes, but the railway
/// depot (which grows across the map, #13).
pub fn expands(kind: Service) -> bool {
    kind.sized() && !matches!(kind, Service::Depot | Service::FreightDepot)
}

/// How finely the ways it could sit along its front are tried.
const SLIDE: f32 = 0.25;

impl Game {
    /// Expanding service k to its next size: where it would stand, what it
    /// costs and what it clears; or why not.
    pub fn plan_expand(&self, k: usize) -> Result<Expansion, String> {
        let s = self.services.get(k).ok_or("Nothing there")?;
        if !expands(s.kind) {
            return Err(format!("A {} doesn't expand where it stands", s.name().to_lowercase()));
        }
        if s.size + 1 >= SIZES {
            return Err(format!("The {} is as big as they come", s.name().to_lowercase()));
        }
        if let Some(why) = self.service_locked(s.kind) {
            return Err(why);
        }
        let size = s.size + 1;
        let (wide, deep) = s.kind.footprint(size);
        let [c0, c1, _, c3] = s.corners;
        let (along, back) = (norm(sub(c1, c0)), norm(sub(c3, c0)));
        let now = dist(c0, c1);
        let more = (wide - now).max(0.0);
        let steps = (more / SLIDE).round() as usize;
        let mut best: Option<(Expansion, (u32, u32, f32))> = None;
        let mut why: Vec<String> = Vec::new();
        for i in 0..=steps {
            // From the front's left end back, up to all it grows by.
            let off = -more * i as f32 / steps.max(1) as f32;
            let f0 = add(c0, mul(along, off));
            let f1 = add(f0, mul(along, wide));
            let corners = [f0, f1, add(f1, mul(back, deep)), add(f0, mul(back, deep))];
            match self.expand_onto(k, &corners) {
                Ok(clears) => {
                    let rank = (clears.buildings, clears.residents + clears.jobs, (off + 0.5 * more).abs());
                    if best.as_ref().is_none_or(|(_, r)| rank < *r) {
                        let site = Site { corners, size, wear: s.wear * s.room() / room_in(s, size), sanatorium: false, ..s.clone() };
                        best = Some((Expansion { site, cost: 0.0, clears }, rank));
                    }
                }
                Err(w) => {
                    if !why.contains(&w) {
                        why.push(w);
                    }
                }
            }
        }
        // (Each reason once: a street on one side, another service on the
        // other.)
        let Some((mut plan, _)) = best else {
            let mut all = why.into_iter();
            let first = all.next().unwrap_or_default();
            return Err(all.fold(first, |a, w| format!("{a}; {}{}", w[..1].to_lowercase(), &w[1..])));
        };
        plan.cost = ((plan.site.cost() - s.cost()).max(0.0) * crate::net::price_index(self.year())).round();
        if plan.cost > self.money {
            return Err(format!("Not enough money (${:.0} needed)", plan.cost));
        }
        Ok(plan)
    }

    /// Whether service k could expand onto `corners`, and the buildings it
    /// would clear; or why not.
    fn expand_onto(&self, k: usize, corners: &[P; 4]) -> Result<Loss, String> {
        let pts: Vec<P> = (0..=8)
            .flat_map(|i| {
                (0..=8).map(move |j| {
                    let (u, v) = (0.06 + 0.88 * j as f32 / 8.0, 0.06 + 0.88 * i as f32 / 8.0);
                    lerp(lerp(corners[0], corners[1], u), lerp(corners[3], corners[2], u), v)
                })
            })
            .collect();
        if pts.iter().any(|&x| !self.map.ground.inside(x)) {
            return Err("It would run off the map".into());
        }
        if pts.iter().any(|&x| wet(&self.map.ground, x)) {
            return Err("It would reach into the water".into());
        }
        if self.map.ground.slope(centroid(corners)) > MAX_SLOPE {
            return Err("Too steep there to expand".into());
        }
        let on_way = |x: P| self.net.nearest_on(x, 1.5, |_| true).is_some_and(|(s, _, _, d)| d < self.net.segs[s].way.half() - 0.02);
        if pts.iter().any(|&x| on_way(x)) {
            return Err("A way runs where it would expand".into());
        }
        if !pts.iter().all(|&x| self.owns(x)) {
            return Err("The town doesn't own the land beside it (buy it with the Land tool)".into());
        }
        if self.services.iter().enumerate().any(|(j, o)| j != k && shared(&o.corners, corners) > 0.02) {
            return Err("Another service stands where it would expand".into());
        }
        let mut clears = Loss::default();
        for p in self.plots.iter().filter(|p| in_the_way(p, corners)) {
            if let Some(b) = p.building {
                clears.add(p.zone, b.occ);
            }
        }
        Ok(clears)
    }

    /// Expand service k to its next size where it stands: the buildings in
    /// the way cleared, the ground laid again, the cost paid.
    pub fn expand(&mut self, k: usize) -> Result<Expansion, String> {
        let plan = self.plan_expand(k)?;
        let was = self.services[k].name();
        let at = self.place_name(self.services[k].centre());
        let corners = plan.site.corners;
        for p in self.plots.iter_mut().filter(|p| in_the_way(p, &corners)) {
            p.building = None;
        }
        self.money -= plan.cost;
        self.lay_site(&plan.site);
        self.services[k] = plan.site.clone();
        self.refresh_plots();
        let mut msg = format!("Expanded the {} at {at} into {} {}, ${:.0}", was.to_lowercase(), a_or_an(plan.site.name()), plan.site.name().to_lowercase(), plan.cost);
        if let Some(t) = plan.clears.text() {
            msg += "; it ";
            msg += &t.to_lowercase();
        }
        self.say(&msg);
        Ok(plan)
    }

    /// The card's offer to expand service k: "Expand into an engine company
    /// house, $1,800", or why it can't; None for those that don't grow,
    /// or are already as big as they come.
    pub fn expand_offer(&self, k: usize) -> Option<Upgrade> {
        let s = self.services.get(k)?;
        if !expands(s.kind) || s.size + 1 >= SIZES {
            return None;
        }
        let next = s.kind.name_of(s.size + 1);
        let what = format!("Expand into {} {}", a_or_an(next), next.to_lowercase());
        Some(match self.plan_expand(k) {
            Ok(plan) => Upgrade { label: format!("{what}, ${:.0}", plan.cost), refused: None },
            Err(why) => Upgrade { label: what, refused: Some(why) },
        })
    }

    /// The card's expand button, for the service standing at p.
    pub fn expand_at(&mut self, p: P) -> Result<Expansion, String> {
        let k = self.service_at(p).ok_or("Nothing there to expand")?;
        self.expand(k)
    }
}

/// The room service s would have in `size`.
fn room_in(s: &Site, size: u8) -> f32 {
    Site { size, ..s.clone() }.room().max(1e-3)
}

/// Whether a plot's building is in the way of a site at `corners`: it
/// stands on the land, or its yard can't be cut back clear of it with its
/// building whole (as `services::built_over` asks).
fn in_the_way(p: &crate::plots::Plot, corners: &[P; 4]) -> bool {
    // (Only those near: a city has tens of thousands.)
    let c = centroid(corners);
    let r = corners.iter().map(|&q| dist(q, c)).fold(0.0f32, f32::max) + 4.0;
    if dist(p.centre, c) > r {
        return false;
    }
    p.building_land().is_some_and(|f| shared(&f, corners) > 0.05 || (shared(&p.poly, corners) > 0.05 && crate::plots::cut_clear(p, corners).is_none()))
        || (p.building.is_some() && inside(corners, p.centre))
}

/// "a" or "an" before a name.
fn a_or_an(name: &str) -> &'static str {
    if name.chars().next().is_some_and(|c| "AEIOUaeiou".contains(c)) { "an" } else { "a" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Way;
    use crate::plots::{BKind, Building, Zone};

    /// A street of homes on owned flat land in 1950, with a police station
    /// built in the middle of its north side.
    fn street() -> (Game, usize) {
        let mut g = Game::flat(9, [96.0, 96.0]);
        g.money = 1e9;
        g.year_set(1950);
        assert!(g.build_way(&straight([30.0, 48.0], [66.0, 48.0]), Way::Street, false).problem.is_none());
        g.build_sized(Service::Police, 0, [48.0, 46.8]).unwrap();
        for p in g.plots.iter_mut() {
            let mut b = Building::new(BKind::Detached, 0);
            (b.cap, b.occ) = (4, 4);
            (p.building, p.zone) = (Some(b), Some(Zone::Res));
        }
        let k = g.services.iter().position(|s| s.kind == Service::Police).unwrap();
        (g, k)
    }

    #[test]
    fn a_police_station_expands_in_place_to_each_size_in_turn() {
        let (mut g, k) = street();
        let was = g.services[k].clone();
        let n = g.services.len();
        let money = g.money;
        let plan = g.expand(k).expect("expands");
        let s = &g.services[k];
        assert_eq!((s.size, s.kind, g.services.len()), (1, Service::Police, n), "the same one, bigger, where it was");
        assert_eq!(s.face, was.face);
        assert!(shared(&s.corners, &was.corners) > 0.95 * crate::plots::area(&was.corners), "it takes in the old site");
        let (w, d) = Service::Police.footprint(1);
        assert!((s.wide() - w).abs() < 1e-3 && (s.deep() - d).abs() < 1e-3);
        assert!(plan.cost > 0.0 && (g.money - (money - plan.cost)).abs() < 1e-6);
        assert!(plan.clears.buildings > 0, "homes stood beside it: {:?}", plan.clears);
        assert!(g.plots.iter().all(|p| !in_the_way(p, &s.corners)), "nothing left in the way");
        assert!(s.room() > was.room() && s.staff_needed() > was.staff_needed());
        // And again, to the largest; then it's as big as they come.
        g.expand(k).expect("expands again");
        assert_eq!(g.services[k].size, 2);
        assert!(g.expand_offer(k).is_none());
        assert!(g.plan_expand(k).unwrap_err().contains("as big as"));
    }

    #[test]
    fn it_expands_the_way_that_clears_the_fewest() {
        let (mut g, k) = street();
        // Clear the homes to its west: it should expand that way.
        let c = g.services[k].centre();
        for p in g.plots.iter_mut().filter(|p| p.centre[0] < c[0] && p.centre[1] < 48.0) {
            p.building = None;
        }
        let plan = g.plan_expand(k).unwrap();
        assert!(plan.site.centre()[0] < c[0] - 0.2, "west, onto the empty plot: {:?} from {c:?}", plan.site.centre());
    }

    #[test]
    fn it_wont_expand_over_another_service() {
        let (mut g, k) = street();
        let c = g.services[k].centre();
        // A service on either side.
        g.town.fire_unlocked = true;
        for p in g.plots.iter_mut() {
            p.building = None;
        }
        let n = g.services.len();
        g.build_sized(Service::Fire, 0, [c[0] - 1.0, 46.8]).unwrap();
        g.build_sized(Service::School, 0, [c[0] + 1.5, 46.8]).unwrap();
        assert_eq!(g.services.len(), n + 2);
        assert!(g.plan_expand(k).unwrap_err().contains("Another service"));
        // A depot doesn't expand in place at all (it grows across the map,
        // #13); nor a park.
        assert!(!expands(Service::Depot) && !expands(Service::FreightDepot) && !expands(Service::Park) && expands(Service::Hospital));
    }
}
