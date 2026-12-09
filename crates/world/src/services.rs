//! Services the town builds: police and fire stations, schools, parks and
//! hospitals, each on a footprint of its own (a rectangle a unit deep and
//! one or two wide) fronting a road, placed anywhere along it. What they
//! do for the town comes with the sim (milestone D); here they're placed,
//! paid for and kept up.

use crate::game::Game;
use crate::geom::*;
use crate::net::{price_index, Net};
use crate::plots::{centroid, inside, shared, MAX_SLOPE};
use crate::water::wet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Service {
    Police,
    Fire,
    School,
    Park,
    Hospital,
    /// A railway depot: goods leave by it, and it is a way into town.
    Depot,
    Waterworks,
    SewageWorks,
    /// Stores farms' grain by the railway to sell when prices are better.
    GrainElevator,
    /// The shopping mall (1956), and the town centre a dead one becomes.
    Mall,
    TownCentre,
    /// Landmarks that come only by offer.
    SteelWorks,
    RailYard,
    Asylum,
    Fairground,
}

impl Service {
    pub const ALL: [Service; 10] = [Service::Police, Service::Fire, Service::School, Service::Park, Service::Hospital, Service::Depot, Service::Waterworks, Service::SewageWorks, Service::GrainElevator, Service::Mall];
    pub fn name(self) -> &'static str {
        match self {
            Service::Police => "Police station",
            Service::Fire => "Fire station",
            Service::School => "School",
            Service::Park => "Park",
            Service::Hospital => "Hospital",
            Service::Depot => "Railway depot",
            Service::Waterworks => "Waterworks",
            Service::SewageWorks => "Sewage works",
            Service::GrainElevator => "Grain elevator",
            Service::Mall => "Shopping mall",
            Service::TownCentre => "Town centre",
            Service::SteelWorks => "Steel works",
            Service::RailYard => "Rail yard",
            Service::Asylum => "State asylum",
            Service::Fairground => "Fairground",
        }
    }
    /// Price in 1885 dollars (as in the tile game).
    pub fn cost(self) -> f64 {
        match self {
            Service::Police => 600.0,
            Service::Fire => 900.0,
            Service::School => 700.0,
            Service::Park => 250.0,
            Service::Hospital => 2200.0,
            Service::Depot => 800.0,
            Service::Waterworks => 1600.0,
            Service::SewageWorks => 1800.0,
            Service::GrainElevator => 1100.0,
            Service::Mall => 6000.0,
            Service::TownCentre => crate::malls::REDEVELOP_COST,
            Service::SteelWorks | Service::RailYard | Service::Asylum | Service::Fairground => 0.0,
        }
    }
    pub fn upkeep(self) -> f64 {
        match self {
            Service::Police => 18.0,
            Service::Fire => 22.0,
            Service::School => 16.0,
            Service::Park => 4.0,
            Service::Hospital => 35.0,
            Service::Depot => 20.0,
            Service::Waterworks => 20.0,
            Service::SewageWorks => 18.0,
            Service::GrainElevator => 6.0,
            Service::Mall => 30.0,
            Service::TownCentre => 20.0,
            Service::SteelWorks | Service::RailYard | Service::Asylum | Service::Fairground => 0.0,
        }
    }
    /// Units along the front.
    pub fn width(self) -> f32 {
        match self {
            Service::School | Service::Hospital => 2.0,
            Service::Mall | Service::TownCentre | Service::SteelWorks | Service::RailYard | Service::Fairground => 3.0,
            Service::Asylum => 2.0,
            _ => 1.0,
        }
    }
    /// Units back from the front.
    pub fn depth(self) -> f32 {
        match self {
            Service::Mall | Service::TownCentre | Service::SteelWorks | Service::Fairground | Service::Asylum => 2.0,
            _ => 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Site {
    pub kind: Service,
    /// Front left, front right, back right, back left; the front lies on
    /// the road's edge.
    pub corners: [P; 4],
    /// Toward the road (unit).
    pub face: P,
    /// Staff who came to work last month.
    #[serde(default)]
    pub staff: u16,
    /// A waterworks' technology (0..2), and months it stays foul after a
    /// flood.
    #[serde(default)]
    pub tech: u8,
    #[serde(default)]
    pub fouled: u8,
    /// Wear, 0 (sound) to 1.
    #[serde(default)]
    pub wear: f32,
}

impl Service {
    /// Staff it needs (as in the tile game); it works as well as it's
    /// staffed.
    pub fn staff(self) -> u16 {
        match self {
            Service::Police => 8,
            Service::Fire => 12,
            Service::School => 10,
            Service::Park => 2,
            Service::Hospital => 25,
            Service::Depot => 0,
            Service::Waterworks => 10,
            Service::SewageWorks => 8,
            Service::GrainElevator => 4,
            Service::Mall => 80,
            Service::TownCentre => 40,
            Service::SteelWorks => 160,
            Service::RailYard => 60,
            Service::Fairground => 30,
            Service::Asylum => 50,
        }
    }
    /// Minutes its crews or pupils travel (0: it serves by distance).
    pub fn reach(self) -> f32 {
        match self {
            Service::Police => 8.0,
            Service::Fire => 6.0,
            Service::School => 10.0,
            Service::Hospital => 12.0,
            _ => 0.0,
        }
    }
}

impl Site {
    pub fn centre(&self) -> P {
        centroid(&self.corners)
    }
    pub fn yaw(&self) -> f32 {
        self.face[0].atan2(self.face[1])
    }
    /// Where the main building's unit square stands, and (two wide) the
    /// grounds' square beside it.
    pub fn squares(&self) -> Vec<P> {
        let [f0, f1, b1, b0] = self.corners;
        let n = self.kind.width().round().max(1.0) as usize;
        (0..n)
            .map(|k| {
                let (t0, t1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
                centroid(&[lerp(f0, f1, t0), lerp(f0, f1, t1), lerp(b0, b1, t1), lerp(b0, b1, t0)])
            })
            .collect()
    }
}

/// The footprint a service would have fronting the road nearest p, and
/// the way into it (from the road), whether or not it can be built there.
pub fn site_at(net: &Net, kind: Service, p: P) -> Result<(Site, P), String> {
    let Some((s, t, q, d)) = net.nearest_on(p, 3.0, |sg| sg.way.is_road()) else { return Err("Put it beside a road".into()) };
    if !net.fronted(s) {
        return Err("Not beside an expressway or a raised road".into());
    }
    let half = net.segs[s].way.half();
    if d < half {
        return Err("Beside the road, not on it".into());
    }
    let bz = net.bez(s);
    let dir = norm(tangent(&bz, t));
    let mut n = left(dir);
    if dot(sub(p, q), n) < 0.0 {
        n = mul(n, -1.0);
    }
    let w = kind.width();
    let front = add(q, mul(n, half));
    let f0 = add(front, mul(dir, -0.5 * w));
    let f1 = add(front, mul(dir, 0.5 * w));
    let dp = kind.depth();
    let mut corners = [f0, f1, add(f1, mul(n, dp)), add(f0, mul(n, dp))];
    if crate::plots::area(&corners) < 0.0 {
        corners = [f1, f0, add(f0, mul(n, dp)), add(f1, mul(n, dp))];
    }
    Ok((Site { kind, corners, face: mul(n, -1.0), staff: 0, tech: 0, fouled: 0, wear: 0.0 }, n))
}

/// Where a service would stand, fronting the road nearest p: (site,
/// cost) or why not.
pub fn place(g: &Game, kind: Service, p: P) -> Result<(Site, f64), String> {
    if let Some(why) = g.service_locked(kind) {
        return Err(why);
    }
    let (site, _) = site_at(&g.net, kind, p)?;
    let (corners, w) = (site.corners, kind.width());
    let c = site.centre();
    // Points over the footprint, a little in from its edges.
    let mut pts = Vec::new();
    for i in 0..=4 {
        for j in 0..=(4.0 * w) as usize {
            let (u, v) = (0.06 + 0.88 * j as f32 / (4.0 * w), 0.06 + 0.88 * i as f32 / 4.0);
            pts.push(lerp(lerp(corners[0], corners[1], u), lerp(corners[3], corners[2], u), v));
        }
    }
    if pts.iter().any(|&x| !g.map.ground.inside(x)) {
        return Err("That runs off the map".into());
    }
    if pts.iter().any(|&x| wet(&g.map.ground, x)) {
        return Err("Not in the water".into());
    }
    if g.map.ground.slope(c) > MAX_SLOPE {
        return Err("Too steep there".into());
    }
    let on_way = |x: P| g.net.nearest_on(x, 1.5, |_| true).is_some_and(|(s, _, _, d)| d < g.net.segs[s].way.half() - 0.02);
    if pts.iter().any(|&x| on_way(x)) {
        return Err("A way runs there".into());
    }
    if !g.owns(c) || !pts.iter().all(|&x| g.owns(x)) {
        return Err("The town doesn't own all that land (buy it with the Land tool)".into());
    }
    if kind == Service::GrainElevator && g.net.nearest_on(c, crate::rail::DEPOT_TRACK, |s| s.way == crate::net::Way::Rail).is_none() {
        return Err("A grain elevator backs onto the railway".into());
    }
    if kind == Service::RailYard && g.net.nearest_on(c, crate::rail::DEPOT_TRACK, |s| s.way == crate::net::Way::Rail).is_none() {
        return Err("A rail yard lies along the railway".into());
    }
    if kind == Service::Depot && g.net.nearest_on(c, crate::rail::DEPOT_TRACK, |s| s.way == crate::net::Way::Rail).is_none() {
        return Err("A depot backs onto the railway".into());
    }
    if g.services.iter().any(|o| shared(&o.corners, &corners) > 0.02) {
        return Err("Another service stands there".into());
    }
    if g.plots.iter().any(|pl| pl.building.is_some() && shared(&pl.poly, &corners) > 0.05) {
        return Err("A building stands there (bulldoze it first)".into());
    }
    let cost = (kind.cost() * price_index(g.year())).round();
    if cost > g.money {
        return Err(format!("Not enough money (${cost:.0} needed)"));
    }
    Ok((site, cost))
}

impl Game {
    /// Build a service fronting the road nearest p; empty plots under it
    /// give way.
    pub fn build_service(&mut self, kind: Service, p: P) -> Result<f64, String> {
        let (mut site, cost) = place(self, kind, p)?;
        site.tech = self.tech_for(kind);
        self.money -= cost;
        self.plots.retain(|pl| pl.building.is_some() || shared(&pl.poly, &site.corners) <= 0.05);
        self.services.push(site);
        self.refresh_plots();
        Ok(cost)
    }

    /// The service standing at p.
    pub fn service_at(&self, p: P) -> Option<usize> {
        self.services.iter().position(|s| inside(&s.corners, p))
    }

    /// Whether a footprint polygon is clear of every service.
    pub fn clear_of_services(&self, poly: &[P]) -> bool {
        self.services.iter().all(|s| shared(&s.corners, poly) <= 0.05)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Way;

    #[test]
    fn a_school_fronts_its_road_and_plots_give_way() {
        let mut g = Game::open(9);
        g.map.water = Default::default();
        g.map.ground = crate::ground::Ground::flat(crate::SIZE);
        g.map.ground.height.v.iter_mut().for_each(|h| *h = crate::water::SHORE);
        g.net = Default::default();
        g.plots.clear();
        g.money = 1e6;
        g.build_way(&straight([20.0, 20.0], [30.0, 20.0]), Way::Street, false);
        let before = g.plots.len();
        g.year_set(1900);
        g.build_service(Service::School, [25.0, 21.2]).unwrap();
        let s = g.services[0].clone();
        assert!((s.centre()[1] - 21.0).abs() < 0.01 && (s.centre()[0] - 25.0).abs() < 0.01, "{:?}", s.centre());
        assert!((s.face[1] + 1.0).abs() < 1e-4, "faces the road: {:?}", s.face);
        // It took two plots (or parts of three) and nothing overlaps it.
        assert!(g.plots.len() <= before - 2 && g.plots.len() >= before - 3, "{before} -> {}", g.plots.len());
        assert!(g.plots.iter().all(|p| shared(&p.poly, &s.corners) < 0.05));
        // Not on the road, not on another service, not on a building.
        assert!(g.build_service(Service::Police, [25.0, 20.1]).is_err());
        assert!(g.build_service(Service::Police, [25.6, 21.2]).is_err());
        let k = g.plot_at([22.5, 18.9]).unwrap();
        g.plots[k].building = Some(crate::plots::Building::new(crate::plots::BKind::Cottage, 0));
        assert!(g.build_service(Service::Park, [22.5, 18.9]).is_err());
        // A road can't be built through it; it can be bulldozed.
        assert!(g.plan_way(&straight([25.0, 20.0], [25.0, 26.0]), Way::Street, false).0.problem.is_some());
        g.bulldoze_at(s.centre());
        assert!(g.services.is_empty());
        assert!(g.plots.len() >= before - 1);
    }
}
