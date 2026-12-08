//! The town growing on its plots, month by month: a stand-in for the
//! tile game's sim until that is ported onto the free world (milestone D).
//! Zoned plots joined by road to the way in fill with buildings (homes
//! where there's work, shops and mills where there are homes), grow a
//! level now and then, and neighbouring full plots merge into one wider
//! building. Taxes come in and the ways cost upkeep.

use crate::game::Game;
use crate::geom::*;
use crate::net::Way;
use crate::plots::{hull, tidy, BKind, Building, Zone, MAX_SIDES};

/// What a month brought.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Month {
    pub built: usize,
    pub levelled: usize,
    pub merged: usize,
    pub income: f64,
    pub upkeep: f64,
}

impl Game {
    fn rand(&self, k: usize, salt: u64) -> f32 {
        let mut z = (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (self.month as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ salt.wrapping_mul(0x1656_67B1_9E37_79F9) ^ self.map.seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Which segments are joined by road to the way into the valley (the
    /// road from the map's edge).
    pub fn reachable(&self) -> Vec<bool> {
        let net = &self.net;
        let mut seen = vec![false; net.segs.len()];
        let Some((s0, _, _, _)) = net.nearest_on(self.map.road[0], 1.0, |g| g.way.is_road()) else { return seen };
        let mut stack = vec![s0];
        seen[s0] = true;
        while let Some(s) = stack.pop() {
            for n in [net.segs[s].a, net.segs[s].b] {
                for e in net.ends(n) {
                    if !seen[e.seg] && net.segs[e.seg].way.is_road() {
                        seen[e.seg] = true;
                        stack.push(e.seg);
                    }
                }
            }
        }
        seen
    }

    /// The road segment plot k fronts, if it's joined to the way in.
    fn access(&self, k: usize, reach: &[bool]) -> bool {
        let p = &self.plots[k];
        let fm = lerp(p.front[0], p.front[1], 0.5);
        self.net
            .nearest_on(fm, 1.6, |g| g.way.is_road())
            .is_some_and(|(s, _, _, d)| reach[s] && self.net.fronted(s) && d < self.net.segs[s].way.half() + 0.35)
    }

    /// Homes, and jobs (in shops, mills and farms), by building level.
    pub fn census(&self) -> (u32, u32) {
        let (mut homes, mut jobs) = (0, 0);
        for b in self.plots.iter().filter_map(|p| p.building) {
            let n = b.level as u32 * b.wide as u32;
            if b.kind.zone() == Zone::Res {
                homes += n;
            } else {
                jobs += n;
            }
        }
        (homes, jobs)
    }

    /// One month passes.
    pub fn month_tick(&mut self) -> Month {
        let mut m = Month::default();
        self.month += 1;
        let year = self.year();
        let reach = self.reachable();
        let (homes, jobs) = self.census();
        // How keen each zone is to grow: homes follow work (and a first few
        // settle anyway), shops and mills follow homes.
        let (shops, stores) = (self.count(BKind::Shop) as f32, self.count(BKind::Store) as f32);
        let (mills, factories) = (self.count(BKind::Mill) as f32, self.count(BKind::Factory) as f32);
        let want = |z: Zone| -> f32 {
            let (h, j) = (homes as f32, jobs as f32);
            let d = match z {
                Zone::Res => (j * 1.6 + 6.0 - h) / 8.0,
                Zone::Com => (h * 0.3 + 1.0 - shops - 2.0 * stores) / 3.0,
                Zone::Ind => (h * 0.4 + 2.0 - mills - factories * 1.5) / 3.0,
                Zone::Farm => 0.3,
            };
            (0.04 + 0.12 * d).clamp(0.01, 0.2)
        };
        let centres: Vec<P> = self.plots.iter().filter(|p| p.building.is_some()).map(|p| p.centre).collect();
        for k in 0..self.plots.len() {
            let p = &self.plots[k];
            if let Some(b) = p.building {
                // Older buildings rise a level now and then.
                let mut b = b;
                b.age_months += 1;
                // A level every few years, and the third only once the
                // town is into the new century.
                let ready = match b.level {
                    1 => b.age_months > 24,
                    2 => b.age_months > 60 && year >= 1900,
                    _ => false,
                };
                // ...as the town wants more of that kind of place.
                if ready && self.rand(k, 2) < want(b.kind.zone()) / 4.0 {
                    b.level += 1;
                    m.levelled += 1;
                }
                self.plots[k].building = Some(b);
                continue;
            }
            let Some(z) = p.zone else { continue };
            if !self.access(k, &reach) {
                continue;
            }
            let near = centres.iter().filter(|c| dist(**c, p.centre) < 3.0).count() as f32;
            let chance = want(z) * (1.0 + 0.15 * near.min(6.0));
            if self.rand(k, 1) >= chance {
                continue;
            }
            let kind = match z {
                Zone::Res if near < 3.0 && year < 1910 => BKind::Cottage,
                Zone::Res if near >= 5.0 && year >= 1890 => BKind::Rowhouse,
                Zone::Res => BKind::Detached,
                Zone::Com => BKind::Shop,
                Zone::Ind if year < 1905 => BKind::Mill,
                Zone::Ind => BKind::Factory,
                Zone::Farm => BKind::Farmstead,
            };
            let variant = (self.rand(k, 3) * 251.0) as u8;
            self.plots[k].building = Some(Building { kind, level: 1, age_months: 0, variant, wide: 1 });
            m.built += 1;
        }
        m.merged = self.merge_some();
        // Taxes in, upkeep out.
        for b in self.plots.iter().filter_map(|p| p.building) {
            let rate = match b.kind.zone() {
                Zone::Res => 3.0,
                Zone::Com => 5.0,
                Zone::Ind => 6.0,
                Zone::Farm => 2.0,
            };
            m.income += rate * b.level as f64 * b.wide as f64;
        }
        for s in 0..self.net.segs.len() {
            let l = length(&self.net.bez(s)) as f64;
            let rate = match self.net.segs[s].way {
                Way::Lane => 0.01,
                Way::Rail => 0.0,
                Way::Expressway => 0.12,
                _ => 0.03,
            };
            m.upkeep += l * rate * if self.net.raised(s) { 3.0 } else { 1.0 };
        }
        m.upkeep += self.services.iter().map(|s| s.kind.upkeep()).sum::<f64>();
        self.money += m.income - m.upkeep;
        m
    }

    fn count(&self, kind: BKind) -> usize {
        self.plots.iter().filter(|p| p.building.is_some_and(|b| b.kind == kind)).count()
    }

    /// Two full plots side by side on one street, the same kind of place
    /// at its top level, now and then become one wider building.
    fn merge_some(&mut self) -> usize {
        let mut merged = 0;
        let n = self.plots.len();
        let mut gone = vec![false; n];
        for a in 0..n {
            let Some(ba) = self.plots[a].building else { continue };
            // Rowhouses, shops and works only, from the new century: most
            // plots keep one small building.
            let merges = matches!(ba.kind, BKind::Rowhouse | BKind::Shop | BKind::Store | BKind::Mill | BKind::Factory);
            if gone[a] || !merges || self.year() < 1900 || ba.level < 3 || ba.wide > 1 || self.rand(a, 5) > 1.0 / 120.0 {
                continue;
            }
            let pa = self.plots[a].clone();
            let Some(b) = (0..n).find(|&b| {
                let pb = &self.plots[b];
                b != a
                    && !gone[b]
                    && pb.street == pa.street
                    && pb.left == pa.left
                    && dist(pa.front[1], pb.front[0]).min(dist(pa.front[0], pb.front[1])) < 0.08
                    && pb.building.is_some_and(|bb| bb.level == 3 && bb.wide == 1 && bb.kind == ba.kind)
            }) else {
                continue;
            };
            let pb = self.plots[b].clone();
            let mut pts = pa.poly.clone();
            pts.extend(pb.poly.iter().copied());
            let poly = tidy(&hull(&pts));
            let total = pa.area() + pb.area();
            if poly.len() < 3 || poly.len() > MAX_SIDES || crate::plots::area(&poly).abs() > total * 1.1 {
                continue;
            }
            // Front from the first's start to the second's end, whichever
            // order they run.
            let (first, second) = if dist(pa.front[1], pb.front[0]) < 0.08 { (&pa, &pb) } else { (&pb, &pa) };
            let front = [first.front[0], second.front[1]];
            let face = norm(add(pa.face, pb.face));
            let centre = lerp(pa.centre, pb.centre, 0.5);
            let foot = [first.foot[0], second.foot[1], second.foot[2], first.foot[3]];
            let kind = match ba.kind {
                BKind::Shop | BKind::Store => BKind::Store,
                BKind::Mill => BKind::Mill,
                BKind::Factory => BKind::Factory,
                _ => BKind::Tenement,
            };
            let building = Building { kind, level: 1, age_months: 0, variant: ba.variant, wide: 2 };
            let p = &mut self.plots[a];
            p.poly = poly;
            p.front = front;
            p.face = face;
            p.centre = centre;
            p.foot = foot;
            p.building = Some(building);
            gone[b] = true;
            merged += 1;
        }
        let mut k = 0;
        self.plots.retain(|_| {
            k += 1;
            !gone[k - 1]
        });
        merged
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plots::Zone;

    #[test]
    fn a_zoned_street_off_the_road_in_fills_and_grows() {
        let mut g = Game::new(9);
        g.money = 1e6;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 16.0, y]), Way::Street, false);
        // Homes one side, shops and mills the other.
        let a = g.plot_at([x + 5.5, y + 0.9]).or(g.plot_at([x + 5.5, y - 0.9])).unwrap();
        let side = g.plots[a].left;
        let st = g.plots[a].street;
        g.zone_side(a, Some(Zone::Res));
        let other: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].street == st && g.plots[k].left != side).collect();
        for (i, &k) in other.iter().enumerate() {
            g.zone_plot(k, Some(if i / 3 % 2 == 0 { Zone::Com } else { Zone::Ind }));
        }
        // A street not joined to anything stays empty.
        g.build_way(&straight([x + 4.0, y + 12.0], [x + 12.0, y + 12.0]), Way::Street, false);
        let lone = g.plot_at([x + 8.0, y + 12.9]).or(g.plot_at([x + 8.0, y + 11.1])).unwrap();
        g.zone_side(lone, Some(Zone::Res));
        let lone_street = g.plots[lone].street;
        let start = g.money;
        for _ in 0..12 * 25 {
            g.month_tick();
        }
        let built = g.plots.iter().filter(|p| p.building.is_some()).count();
        assert!(built > 20, "{built}");
        let (homes, jobs) = g.census();
        assert!(homes > 10 && jobs > 5, "{homes} {jobs}");
        assert!(g.plots.iter().any(|p| p.building.is_some_and(|b| b.level == 3)));
        assert!(g.plots.iter().filter(|p| p.street == lone_street).all(|p| p.building.is_none()), "nothing grows off the road network");
        assert!(g.money > start, "taxes outrun upkeep: {} -> {}", start, g.money);
        // Into the new century some neighbours merge.
        for _ in 0..12 * 20 {
            g.month_tick();
        }
        let wide = g.plots.iter().filter(|p| p.building.is_some_and(|b| b.wide > 1)).count();
        let small = g.plots.iter().filter(|p| p.building.is_some_and(|b| b.wide == 1)).count();
        assert!(wide >= 1 && small > wide * 3, "{wide} merged, {small} not");
        // Merged plots are still convex polygons of 3 to 6 sides.
        for p in &g.plots {
            assert!(p.poly.len() >= 3 && p.poly.len() <= MAX_SIDES);
        }
    }
}
