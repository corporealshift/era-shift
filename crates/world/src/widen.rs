//! Widening a way in place (the tile game's Widen road): a lane, street or
//! avenue rebuilt as the next wider way that has come (lane, street,
//! avenue, boulevard). It's paid for as the new way, less a quarter of the
//! old one's price back, and it clears what the wider bed runs over; the
//! plots along it are laid out again to its new edges.

use crate::game::{too_close, Game};
use crate::geom::*;
use crate::net::{price_index, Bed, Net, Way, BRIDGE_EXTRA, DECK_EXTRA, TUNNEL_EXTRA};
use crate::preview::Loss;

/// The ways, narrowest first, that widen into one another.
const WIDER: [Way; 4] = [Way::Lane, Way::Street, Way::Avenue, Way::Boulevard];

/// What widening would do.
#[derive(Clone, Debug)]
pub struct Widen {
    pub seg: usize,
    pub from: Way,
    pub to: Way,
    pub cost: f64,
    /// Upkeep a month, more than before.
    pub upkeep: f64,
    pub loss: Loss,
    net: Net,
}

impl Game {
    /// Widening the way under p: what it would become and cost, or why not.
    pub fn plan_widen(&self, p: P) -> Result<Widen, String> {
        let (s, _, _, d) = self.net.nearest_on(p, 1.2, |g| g.way.is_road()).ok_or("Click on a road to widen it")?;
        let seg = self.net.segs[s];
        if d > seg.way.half() + 0.1 {
            return Err("Click on a road to widen it".into());
        }
        // The county's ways too, where they cross the town's own land (as
        // the tile game): once widened, the town keeps them up.
        let bz = self.net.bez(s);
        if !self.owns_line(&bz) {
            return Err("The town doesn't own that land (buy it with the Land tool)".into());
        }
        let k = WIDER.iter().position(|&w| w == seg.way).ok_or_else(|| format!("{}s aren't widened", seg.way.name()))?;
        let to = *WIDER.get(k + 1).ok_or("A boulevard is as wide as a street gets")?;
        let year = self.year();
        if to.from_year() > year {
            let n = to.name().to_lowercase();
            return Err(format!("It would widen to {} {n}, and {n}s arrive in {}", if n.starts_with('a') { "an" } else { "a" }, to.from_year()));
        }
        let mut net = self.net.clone();
        {
            let g = &mut net.segs[s];
            g.way = to;
            g.county = false;
            g.built = year;
            g.wear = 0.0;
            g.paved = 0;
        }
        if let Some(why) = too_close(&net, s) {
            return Err(why);
        }
        // A wider way keeps to a gentler grade (`Way::grade`).
        if let Some(st) = net.too_steep(&self.map, s) {
            return Err(st.why);
        }
        let earth = (net.earthwork(&self.map, s) - self.net.earthwork(&self.map, s)).max(0.0) as f64 * crate::earth::EARTH_COST;
        let pr = net.profile(&self.map, s);
        if !net.raised(s) {
            let h = to.half();
            let hit = pr.iter().any(|x| {
                let dir = norm(tangent(&bz, x.t));
                [h, -h].iter().any(|&o| self.service_at(add(x.p, mul(left(dir), o))).is_some())
            });
            if hit {
                return Err("A service stands in the way (bulldoze it first)".into());
            }
        }
        let (mut ground, mut bridge, mut deck, mut tunnel) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for w in pr.windows(2) {
            let ds = (w[1].s - w[0].s) as f64;
            match w[0].bed {
                Bed::Bridge => bridge += ds,
                Bed::Deck => deck += ds,
                Bed::Tunnel => tunnel += ds,
                Bed::Ground => ground += ds,
            }
        }
        let len = ground + bridge + deck + tunnel;
        // The town has the narrower way already: widening pays the
        // difference between the two. It was the new way's whole price
        // less a quarter of the old's, nearly twice a new street's (Kyle:
        // "it's _incredibly_ expensive to upgrade roads"; "widening is
        // probably a problem too"). A bridge, deck or tunnel pays its extra
        // for the width added.
        let wider = (1.0 - seg.way.half() as f64 / to.half() as f64).max(0.0);
        let cost = ((len * (to.cost() - seg.way.cost()) + wider * (bridge * BRIDGE_EXTRA + deck * DECK_EXTRA + tunnel * TUNNEL_EXTRA) + earth) * price_index(year)).max(0.0).round();
        if cost > self.money {
            return Err(format!("Not enough money (${cost:.0} needed)"));
        }
        let upkeep = self.seg_upkeep(&net, s) - if seg.county { 0.0 } else { self.seg_upkeep(&self.net, s) };
        let loss = self.way_loss(&net, &[s]);
        Ok(Widen { seg: s, from: seg.way, to, cost, upkeep, loss, net })
    }

    /// Widen the way under p: what it became and what it cost.
    pub fn widen(&mut self, p: P) -> Result<(Way, f64), String> {
        let w = self.plan_widen(p)?;
        self.net = w.net;
        self.money -= w.cost;
        self.settle(&[w.seg]);
        self.refresh_plots();
        Ok((w.to, w.cost))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::straight;
    use crate::plots::Zone;

    #[test]
    fn the_county_lane_widens_on_the_towns_land_and_becomes_the_towns() {
        let mut g = Game::classic(1);
        g.money = 1e6;
        g.own_classic_middle();
        let n = g.map.road.len();
        let (end, back) = (g.map.road[n - 1], g.map.road[n - 2]);
        // Off the town's land the county keeps it as it is.
        assert!(g.plan_widen(g.map.road[0]).unwrap_err().contains("own"));
        // A street meeting the lane near its end makes a piece of its own.
        let p = crate::geom::lerp(end, back, 4.0 / crate::geom::dist(end, back));
        let side = crate::geom::left(crate::geom::norm(crate::geom::sub(end, back)));
        assert!(g.build_way(&straight(p, crate::geom::add(p, crate::geom::mul(side, 6.0))), Way::Street, false).problem.is_none());
        let mid = crate::geom::lerp(p, end, 0.5);
        let s = g.net.nearest_on(mid, 0.5, |_| true).unwrap().0;
        assert!(g.net.segs[s].county && g.owns_line(&g.net.bez(s)));
        let plan = g.plan_widen(mid).unwrap();
        assert_eq!((plan.from, plan.to), (Way::Lane, Way::Street));
        assert!(plan.upkeep > 0.0, "the town keeps it up now");
        g.widen(mid).unwrap();
        let s = g.net.nearest_on(mid, 0.5, |_| true).unwrap().0;
        assert_eq!(g.net.segs[s].way, Way::Street);
        assert!(!g.net.segs[s].county);
    }

    #[test]
    fn a_street_widens_to_an_avenue_once_avenues_have_come() {
        let mut g = Game::open(9);
        g.money = 1e6;
        let [x, y] = g.map.road[1];
        assert!(g.build_way(&straight([x, y], [x + 16.0, y]), Way::Street, false).problem.is_none());
        let a = g.plot_at([x + 5.5, y + 0.9]).or(g.plot_at([x + 5.5, y - 0.9])).unwrap();
        g.zone_side(a, Some(Zone::Res));
        for _ in 0..36 {
            g.week_tick();
        }
        let mid = [x + 8.0, y];
        // 1888: no avenues yet.
        assert!(g.plan_widen(mid).unwrap_err().contains("1900"));
        g.year_set(1901);
        let plan = g.plan_widen(mid).unwrap();
        assert_eq!((plan.from, plan.to), (Way::Street, Way::Avenue));
        assert!(plan.cost > 0.0 && plan.upkeep > 0.0);
        // On the ground it costs the difference between the two ways.
        let s = g.net.nearest_on(mid, 0.5, |_| true).unwrap().0;
        let want = length(&g.net.bez(s)) as f64 * (Way::Avenue.cost() - Way::Street.cost()) * crate::net::price_index(1901);
        assert!((plan.cost - want).abs() <= 1.0, "{} {want}", plan.cost);
        let before = g.plots.iter().filter(|p| p.building.is_some()).count() as u32;
        let money = g.money;
        let (to, cost) = g.widen(mid).unwrap();
        assert_eq!(to, Way::Avenue);
        assert_eq!(g.money, money - cost);
        let s = g.net.nearest_on(mid, 0.5, |_| true).unwrap().0;
        assert_eq!(g.net.segs[s].way, Way::Avenue);
        let after = g.plots.iter().filter(|p| p.building.is_some()).count() as u32;
        assert_eq!(before - after, plan.loss.buildings, "the preview said what it would clear");
        // An avenue widens to a boulevard from 1910; a boulevard no further.
        g.year_set(1911);
        assert_eq!(g.widen(mid).unwrap().0, Way::Boulevard);
        assert!(g.plan_widen(mid).unwrap_err().contains("as wide"));
    }
}
