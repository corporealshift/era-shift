//! What a build would do before it's made, for the cursor's preview: a
//! way's upkeep, and the homes and jobs a way or the bulldozer would take
//! (the tile game showed these as it was dragged).

use crate::game::Game;
use crate::geom::*;
use crate::net::{closest_on, Net, Way};
use crate::plots::Zone;

/// What a build would take away.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Loss {
    /// Buildings cleared.
    pub buildings: u32,
    /// People living in them.
    pub residents: u32,
    /// Jobs in them, taken.
    pub jobs: u32,
}

impl Loss {
    /// "Clears 3 buildings: 12 people's homes and 8 jobs", or None.
    pub fn text(&self) -> Option<String> {
        if self.buildings == 0 {
            return None;
        }
        let mut what = Vec::new();
        if self.residents > 0 {
            what.push(format!("{} people's homes", self.residents));
        }
        if self.jobs > 0 {
            what.push(format!("{} jobs", self.jobs));
        }
        let n = if self.buildings == 1 { "a building".to_string() } else { format!("{} buildings", self.buildings) };
        Some(if what.is_empty() { format!("Clears {n} (empty)") } else { format!("Clears {n}: {}", what.join(" and ")) })
    }

    pub(crate) fn add(&mut self, zone: Option<Zone>, occ: u16) {
        self.buildings += 1;
        if zone == Some(Zone::Res) {
            self.residents += occ as u32;
        } else {
            self.jobs += occ as u32;
        }
    }
}

fn dist_to(net: &Net, s: usize, p: P) -> f32 {
    samples(&net.bez(s)).windows(2).map(|w| dist(closest_on(w[0].1, w[1].1, p).0, p)).fold(f32::MAX, f32::min)
}

impl Game {
    /// A month's upkeep of segment s of `net` (the sim's rates: the
    /// surface for lanes and streets, a deck or bridge by its age), paid
    /// at the year's wages: a slump that cuts what homes pay in tax cuts
    /// what the street crews cost too (Kyle's 1932 town: streets flat
    /// while home taxes fell 22%).
    pub fn seg_upkeep(&self, net: &Net, s: usize) -> f64 {
        let g = net.segs[s];
        let len = length(&net.bez(s)) as f64;
        let mut c = len
            * match g.way {
                Way::Lane | Way::Street => crate::modern::ROAD_UPKEEP[g.surface() as usize],
                Way::Avenue => 1.0,
                Way::Boulevard => 1.5,
                Way::Expressway => 4.0,
                Way::Rail => 1.0,
            };
        let deck = [2.0, 1.2, 0.8][if g.built < 1900 { 0 } else if g.built < 1930 { 1 } else { 2 }];
        if net.raised(s) {
            c += len * deck;
        } else {
            let pr = net.profile(&self.map, s);
            let br: f64 = pr.windows(2).filter(|w| w[0].bed == crate::net::Bed::Bridge).map(|w| (w[1].s - w[0].s) as f64).sum();
            let tun: f64 = pr.windows(2).filter(|w| w[0].bed == crate::net::Bed::Tunnel).map(|w| (w[1].s - w[0].s) as f64).sum();
            c += br * deck * net.resolved_bridge(s, &pr).cost_mult() + tun * 2.2;
        }
        c * self.wages()
    }

    /// The upkeep a week a planned way's new segments would add (none for
    /// what the county keeps).
    pub fn plan_upkeep(&self, net: &Net, segs: &[usize]) -> f64 {
        crate::calendar::weekly(segs.iter().filter(|&&s| s < net.segs.len() && self.town_pays(eval(&net.bez(s), 0.5))).map(|&s| self.seg_upkeep(net, s)).sum())
    }

    /// The buildings a planned way's new segments would run over (as
    /// `refresh_plots` would clear them: a way across the footprint;
    /// raised ways pass over).
    pub fn way_loss(&self, net: &Net, segs: &[usize]) -> Loss {
        let mut loss = Loss::default();
        let ground: Vec<usize> = segs.iter().copied().filter(|&s| s < net.segs.len() && !net.raised(s)).collect();
        if ground.is_empty() {
            return loss;
        }
        // Only plots near the new segments are looked at.
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for &s in &ground {
            for q in net.bez(s) {
                lo = [lo[0].min(q[0]), lo[1].min(q[1])];
                hi = [hi[0].max(q[0]), hi[1].max(q[1])];
            }
        }
        for p in &self.plots {
            let Some(b) = p.building else { continue };
            let c = p.centre;
            if c[0] < lo[0] - 3.0 || c[1] < lo[1] - 3.0 || c[0] > hi[0] + 3.0 || c[1] > hi[1] + 3.0 {
                continue;
            }
            let pts: Vec<P> = p.foot.iter().map(|&q| lerp(q, c, 0.25)).chain([c]).collect();
            let hit = ground.iter().any(|&s| {
                let h = net.segs[s].way.half();
                pts.iter().any(|&q| dist_to(net, s, q) < h)
            });
            if hit {
                loss.add(p.zone, b.occ);
            }
        }
        loss
    }

    /// What the bulldozer at p would take, as `bulldoze_at` would: what it
    /// is, the salvage, and the buildings that go with it (those that
    /// stand there, or lose the only road they front).
    pub fn bulldoze_preview(&self, p: P) -> Option<(String, f64, Loss)> {
        if !self.owns(p) {
            return None;
        }
        if let Some(k) = self.shed_at(p) {
            return Some(("the engine shed".into(), self.shed_salvage(k), Loss::default()));
        }
        let on_way = self.net.nearest_on(p, 1.2, |_| true).is_some_and(|(s, _, _, d)| d <= self.net.segs[s].way.half() + 0.1);
        if !on_way {
            if let Some(k) = self.service_at(p) {
                let s = &self.services[k];
                return Some((format!("the {}", s.name().to_lowercase()), 0.25 * s.cost(), Loss::default()));
            }
            if let Some(k) = self.plot_at(p) {
                let pl = &self.plots[k];
                let b = pl.building?;
                let mut loss = Loss::default();
                loss.add(pl.zone, b.occ);
                return Some((format!("the {} (the plot keeps its zone)", b.kind.name().to_lowercase()), 0.0, loss));
            }
            return None;
        }
        let (s, _, _, d) = self.net.nearest_on(p, 1.2, |_| true)?;
        let way = self.net.segs[s].way;
        if d > way.half() + 0.1 || self.net.segs[s].county {
            return None;
        }
        let bz = self.net.bez(s);
        let salvage = 0.25 * length(&bz) as f64 * way.cost();
        let mut loss = Loss::default();
        if way.is_road() {
            // Plots fronting it keep their road only if another fronted
            // road runs along their front.
            let mut net = self.net.clone();
            net.remove_seg(s);
            let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
            for q in bz {
                lo = [lo[0].min(q[0]), lo[1].min(q[1])];
                hi = [hi[0].max(q[0]), hi[1].max(q[1])];
            }
            for pl in &self.plots {
                let Some(b) = pl.building else { continue };
                let c = pl.centre;
                if c[0] < lo[0] - 3.0 || c[1] < lo[1] - 3.0 || c[0] > hi[0] + 3.0 || c[1] > hi[1] + 3.0 {
                    continue;
                }
                let fm = lerp(pl.front[0], pl.front[1], 0.5);
                let had = self.net.nearest_on(fm, 1.6, |g| g.way.is_road()).is_some_and(|(t, _, _, d)| t == s && d < way.half() + 0.35);
                let still = net.nearest_on(fm, 1.6, |g| g.way.is_road()).is_some_and(|(t, _, _, d)| net.fronted(t) && d < net.segs[t].way.half() + 0.35);
                if had && !still {
                    loss.add(pl.zone, b.occ);
                }
            }
        }
        Some((format!("the {}", way.name().to_lowercase()), salvage, loss))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::straight;

    #[test]
    fn the_preview_counts_what_a_street_or_the_bulldozer_would_clear() {
        let mut g = Game::open(9);
        g.money = 1e6;
        let [x, y] = g.map.road[1];
        assert!(g.build_way(&straight([x, y], [x + 16.0, y]), Way::Street, false).problem.is_none());
        let a = g.plot_at([x + 5.5, y + 0.9]).or(g.plot_at([x + 5.5, y - 0.9])).unwrap();
        g.zone_side(a, Some(Zone::Res));
        let st = g.plots[a].street;
        let other: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].street == st && g.plots[k].zone.is_none()).collect();
        for k in other {
            g.zone_plot(k, Some(Zone::Com));
        }
        for _ in 0..60 {
            g.week_tick();
        }
        let people: u32 = g.plots.iter().filter_map(|p| p.building.filter(|_| p.zone == Some(Zone::Res)).map(|b| b.occ as u32)).sum();
        assert!(people > 0);
        // A street across it: the preview says what building it clears.
        let b = straight([x + 8.0, y - 7.0], [x + 8.0, y + 7.0]);
        let (plan, net, segs) = g.plan_way(&b, Way::Street, false);
        assert!(plan.problem.is_none());
        let loss = g.way_loss(&net, &segs);
        let before = g.plots.iter().filter(|p| p.building.is_some()).count() as u32;
        assert!(g.plan_upkeep(&net, &segs) > 0.0);
        let mut built = g.clone();
        built.build_way(&b, Way::Street, false);
        let after = built.plots.iter().filter(|p| p.building.is_some()).count() as u32;
        assert_eq!(loss.buildings, before - after, "{loss:?}");
        // Raised, it clears nothing.
        let (_, net, segs) = g.plan_way(&b, Way::Street, true);
        assert_eq!(g.way_loss(&net, &segs).buildings, 0);
        // The bulldozer on the first street: every building along it goes.
        let (what, salvage, loss) = g.bulldoze_preview([x + 2.0, y]).unwrap();
        assert!(what.contains("street") && salvage > 0.0);
        let mut dozed = g.clone();
        dozed.bulldoze_at([x + 2.0, y]);
        let left = dozed.plots.iter().filter(|p| p.building.is_some()).count() as u32;
        assert_eq!(loss.buildings, before - left, "{loss:?}");
        assert!(loss.residents > 0 && loss.text().unwrap().contains("people"));
    }
}
