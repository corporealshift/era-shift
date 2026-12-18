//! Malls, as the tile game's malls.rs: the shopping centre arrives in
//! 1956, draws the whole town by car and empties main street; from the
//! mid-1990s it fades, and by the 2000s online shopping has killed it. A
//! dead mall blights its neighbours until the town redevelops it (the Mall
//! tool on it) into a walkable town centre.

use crate::game::Game;
use crate::geom::*;
use crate::net::price_index;
use crate::plots::Zone;
use crate::services::Service;

pub const MALL_YEAR: i32 = 1956;
/// Below this pull a mall is dead.
pub const DEAD_PULL: f32 = 0.4;
/// Lease income a month per member of staff at full pull.
pub const MALL_LEASE: f64 = 1.5;
/// Shops this close lose trade to a live mall; homes this close like it.
pub const MALL_DRAIN_RADIUS: f32 = 8.0;
pub const MALL_DRAIN: f32 = 0.15;
pub const MALL_NEAR_RADIUS: f32 = 6.0;
pub const MALL_NEAR: f32 = 0.04;
/// A dead mall drags down everything this close.
pub const DEAD_RADIUS: f32 = 4.0;
pub const DEAD_BLIGHT: f32 = 0.08;
/// Redeveloping a dead mall into a town centre.
pub const REDEVELOP_COST: f64 = 5000.0;
/// A town centre lifts homes and shops this close.
pub const CENTRE_RADIUS: f32 = 5.0;
pub const CENTRE_LIFT: f32 = 0.10;
pub const CENTRE_LEASE: f64 = 1.0;

/// How strongly malls draw shoppers in year y (0 before 1956).
pub fn mall_pull(y: f32) -> f32 {
    if y < MALL_YEAR as f32 {
        0.0
    } else if y < 1975.0 {
        0.6 + 0.4 * (y - MALL_YEAR as f32) / 19.0
    } else if y < 1995.0 {
        1.0
    } else {
        (1.0 - 0.85 * (y - 1995.0) / 17.0).max(0.15)
    }
}

impl Game {
    pub fn mall_pull(&self) -> f32 {
        mall_pull(self.year_f())
    }

    pub fn mall_dead(&self) -> bool {
        self.year() >= MALL_YEAR && self.mall_pull() < DEAD_PULL
    }

    /// Jobs at service k this year (a mall sheds them as it fades).
    pub fn site_jobs(&self, k: usize) -> u16 {
        let s = self.services[k].kind;
        if s == Service::Mall { (s.staff() as f32 * self.mall_pull()).round() as u16 } else { self.services[k].staff_needed() }
    }

    /// What the malls and town centres lease for a week.
    pub fn mall_income(&self) -> f64 {
        self.services
            .iter()
            .map(|s| match s.kind {
                Service::Mall => s.staff as f64 * MALL_LEASE * self.mall_pull() as f64,
                Service::TownCentre => s.staff as f64 * CENTRE_LEASE,
                _ => 0.0,
            })
            .sum()
    }

    /// Desirability malls and town centres add to (or take from) a plot
    /// at c zoned z.
    pub fn mall_desir(&self, c: P, z: Zone) -> f32 {
        let pull = self.mall_pull();
        let dead = self.mall_dead();
        let mut d = 0.0f32;
        for s in &self.services {
            let r = dist(s.centre(), c);
            match s.kind {
                Service::Mall if dead => {
                    if r <= DEAD_RADIUS {
                        d -= DEAD_BLIGHT;
                    }
                }
                Service::Mall => {
                    if z == Zone::Com && r <= MALL_DRAIN_RADIUS {
                        d -= MALL_DRAIN * pull;
                    } else if z == Zone::Res && r <= MALL_NEAR_RADIUS {
                        d += MALL_NEAR * pull;
                    }
                }
                Service::TownCentre if r <= CENTRE_RADIUS && matches!(z, Zone::Res | Zone::Com) => d += CENTRE_LIFT,
                _ => {}
            }
        }
        d.clamp(-0.25, 0.2)
    }

    /// Check redeveloping mall k: the cost, or why not.
    pub fn plan_redevelop(&self, k: usize) -> Result<f64, String> {
        if self.services[k].kind != Service::Mall {
            return Err("Only a mall can be redeveloped".into());
        }
        if !self.mall_dead() {
            return Err("The mall is still trading".into());
        }
        let cost = (REDEVELOP_COST * price_index(self.year())).round();
        if cost > self.money {
            return Err(format!("Not enough money (${cost:.0} needed)"));
        }
        Ok(cost)
    }

    /// Redevelop dead mall k into a walkable town centre.
    pub fn redevelop(&mut self, k: usize) -> Result<f64, String> {
        let cost = self.plan_redevelop(k)?;
        self.services[k].kind = Service::TownCentre;
        self.services[k].wear = 0.0;
        self.money -= cost;
        self.say("The dead mall is coming down: a town centre of shops, flats and a square goes up in its place.");
        Ok(cost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::straight;
    use crate::net::Way;

    #[test]
    fn the_mall_rises_fades_and_becomes_a_town_centre() {
        let mut g = Game::open(9);
        g.money = 1e7;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.year_set(1950);
        g.build_way(&straight([x, y], [x + 16.0, y]), Way::Avenue, false);
        // (Away from the railway, three units off the road: the mall's two
        // units deep don't fit between them.)
        let side = if g.map.rail[0][1] > y { -1.6 } else { 1.6 };
        assert!(g.build_service(Service::Mall, [x + 8.0, y + side]).is_err(), "not before 1956");
        g.year_set(1960);
        g.build_service(Service::Mall, [x + 8.0, y + side]).unwrap();
        let k = g.services.len() - 1;
        assert!(dist(g.services[k].corners[0], g.services[k].corners[3]) > 1.9, "two units deep");
        assert_eq!(g.site_jobs(k), (80.0 * g.mall_pull()).round() as u16);
        assert!(g.mall_desir(add(g.services[k].centre(), [3.0, 0.0]), Zone::Com) < 0.0, "drains main street");
        assert!(g.redevelop(k).is_err(), "still trading");
        g.year_set(2010);
        assert!(g.mall_dead() && g.site_jobs(k) < 40);
        assert!(g.mall_desir(add(g.services[k].centre(), [2.0, 0.0]), Zone::Res) < 0.0, "a dead mall blights");
        let (c, _) = g.modernise(k).unwrap();
        assert!(c > 0.0 && g.services[k].kind == Service::TownCentre);
        assert!(g.mall_desir(add(g.services[k].centre(), [2.0, 0.0]), Zone::Res) > 0.0);
    }
}
