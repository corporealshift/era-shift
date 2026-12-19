//! Farming: the countryside that feeds the early town (the tile game's
//! farms.rs on the free world).
//!
//! Farm-zoned plots are settled by farm families: a farm plot is the
//! farmstead or one of its fields (by where it lies, for variety: wheat,
//! corn, pasture, the odd orchard). A field grows food for about
//! `FOOD_PER_FIELD` people by its soil and the day's methods, and needs
//! hands (fewer as machines come; the rest go to town). Before refrigerated
//! railcars and trucks the town eats what its farms grow, or homes pay dear
//! for food brought in. Surplus ships from a depot near, or better through
//! a grain elevator; the price swings with the Great War, the slump, the
//! crash and the New Deal, and when it falls far enough the bank takes
//! farms.

use crate::game::Game;
use crate::geom::*;
use crate::plots::BKind;
use crate::services::Service;

pub const FOOD_PER_FIELD: f32 = 9.0;
pub const FARM_HANDS: [(i32, u16); 3] = [(1885, 3), (1900, 2), (1915, 1)];
pub const FARM_FAMILY: u16 = 5;
pub const FARM_TECH: [(i32, f32); 4] = [(1885, 1.0), (1900, 1.3), (1915, 1.7), (1925, 2.1)];
pub const FOOD_PENALTY: f32 = 0.12;
pub const FOOD_MIN_POP: u32 = 60;
pub const FOOD_PRICE_LOCAL: f64 = 0.012;
pub const FOOD_PRICE_EXPORT: f64 = 0.007;
/// A farm ships its surplus from a depot this near.
pub const FARM_DEPOT_REACH: f32 = 10.0;
pub const ELEVATOR_REACH: f32 = 14.0;
pub const ELEVATOR_PREMIUM: f64 = 1.35;
pub const ELEVATOR_FLOOR: f32 = 0.65;
pub const AAA_YEARS: (i32, i32) = (1933, 1942);
pub const AAA_PER_FIELD: f64 = 0.6;
pub const DROUGHT_YEARS: [i32; 2] = [1934, 1936];
pub const FORECLOSE_BELOW: f32 = 0.6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Crop {
    Farmstead,
    Wheat,
    Corn,
    Pasture,
    Orchard,
}

/// What a farm plot at p is: now and then a farmstead, mostly wheat and
/// corn, some pasture and the odd orchard.
pub fn crop_at(p: P) -> Crop {
    let (x, y) = ((p[0] * 1.7).floor() as i64, (p[1] * 1.7).floor() as i64);
    let h = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)).rem_euclid(100);
    if (x + 2 * y).rem_euclid(5) == 0 {
        Crop::Farmstead
    } else if h < 40 {
        Crop::Wheat
    } else if h < 68 {
        Crop::Corn
    } else if h < 90 {
        Crop::Pasture
    } else {
        Crop::Orchard
    }
}

fn by_year<T: Copy>(table: &[(i32, T)], year: i32) -> T {
    table.iter().rev().find(|(y, _)| year >= *y).map(|(_, v)| *v).unwrap_or(table[0].1)
}

/// Farm prices against normal: high in the Great War, a slump from 1920,
/// the collapse after the crash, the New Deal and the next war.
pub fn farm_price(y: f32) -> f32 {
    let lerp = |a: f32, b: f32, y0: f32, y1: f32| a + (b - a) * ((y - y0) / (y1 - y0)).clamp(0.0, 1.0);
    match y {
        y if y < 1914.0 => 1.0,
        y if y < 1920.0 => lerp(1.0, 1.25, 1914.0, 1918.0),
        y if y < 1929.75 => lerp(1.25, 0.75, 1920.0, 1922.0),
        y if y < 1933.0 => lerp(0.75, 0.4, 1929.75, 1932.5),
        y if y < 1941.0 => lerp(0.4, 0.75, 1933.0, 1940.0),
        y if y < 1946.0 => lerp(0.75, 1.1, 1941.0, 1943.0),
        _ => 1.0,
    }
}

/// The farms' weekly numbers (not saved).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct FarmBook {
    pub food_income: f64,
    pub foreclosed: u32,
    pub released: u32,
}

impl Game {
    pub fn crop(&self, k: usize) -> Crop {
        crop_at(self.plots[k].centre)
    }

    pub fn farm_hands(&self) -> u16 {
        by_year(&FARM_HANDS, self.year())
    }

    pub fn farm_tech(&self) -> f32 {
        by_year(&FARM_TECH, self.year())
    }

    fn near_river(&self, p: P) -> bool {
        self.map.water.rivers.iter().any(|r| crate::ground::line_distance(&r.line, p) - r.width * 0.5 < 2.0)
    }

    /// How good the land is for farming (0.2..~1.2): flat bottom land is
    /// best, river silt better still, hills poor.
    pub fn soil(&self, p: P) -> f32 {
        let slope = self.map.ground.slope(p).min(1.0);
        let high = ((self.map.height(p) - crate::water::SHORE) / 3.0).clamp(0.0, 0.4);
        let silt = if self.near_river(p) { 0.15 } else { 0.0 };
        (1.0 - 0.6 * slope - high + silt).max(0.2)
    }

    pub fn drought(&self) -> bool {
        DROUGHT_YEARS.contains(&self.year()) && (4..=8).contains(&self.month_of_year())
    }

    pub fn farm_price(&self) -> f32 {
        farm_price(self.year_f())
    }

    /// People farm plot k feeds a week (0 idle or abandoned).
    pub fn farm_output(&self, k: usize) -> f32 {
        let p = &self.plots[k];
        let Some(b) = p.building else { return 0.0 };
        if b.kind != BKind::Farmstead || b.abandoned || !p.st.linked {
            return 0.0;
        }
        if self.crop(k) == Crop::Farmstead {
            return 0.3 * FOOD_PER_FIELD * self.farm_tech();
        }
        let hands = (b.occ as f32 / self.farm_hands().max(1) as f32).min(1.0);
        let flood = if p.st.crop_lost { 0.25 } else { 1.0 };
        let dry = if self.drought() { if self.near_river(p.centre) { 0.75 } else { 0.4 } } else { 1.0 };
        FOOD_PER_FIELD * self.soil(p.centre) * self.farm_tech() * hands * flood * dry * (0.6 + 0.4 * b.condition)
    }

    pub fn farm_cap(&self, k: usize) -> u16 {
        if self.crop(k) == Crop::Farmstead { FARM_FAMILY } else { self.farm_hands() }
    }

    /// Food grown a week, the share of the town it feeds, and how much
    /// food matters to homes this year.
    pub fn food(&self) -> (f32, f32, f32) {
        let grown: f32 = (0..self.plots.len()).map(|k| self.farm_output(k)).sum();
        let pop = self.census().0;
        let share = if pop == 0 { 1.0 } else { (grown / pop as f32).min(1.0) };
        let y = self.year_f();
        let matters = if pop < FOOD_MIN_POP {
            0.0
        } else if y < 1900.0 {
            1.0
        } else {
            (1.0 - 0.75 * (y - 1900.0) / 20.0).max(0.25)
        };
        (grown, share, matters)
    }

    /// Working grain elevators.
    pub fn elevators(&self) -> Vec<P> {
        self.services.iter().filter(|s| s.kind == Service::GrainElevator && s.staff > 0).map(|s| s.centre()).collect()
    }

    /// The price farm plot k gets, and whether it ships through an elevator.
    pub fn farm_price_at(&self, k: usize, elevators: &[P]) -> (f32, bool) {
        let p = self.farm_price();
        if elevators.iter().any(|&e| dist(e, self.plots[k].centre) <= ELEVATOR_REACH) { (p.max(ELEVATOR_FLOOR), true) } else { (p, false) }
    }

    fn farm_plots(&self, steads: Option<bool>) -> Vec<usize> {
        (0..self.plots.len())
            .filter(|&k| self.plots[k].building.is_some_and(|b| b.kind == BKind::Farmstead && !b.abandoned))
            .filter(|&k| steads.is_none_or(|s| (self.crop(k) == Crop::Farmstead) == s))
            .collect()
    }

    /// Federal farm payments this week (the AAA years).
    pub fn farm_aid(&self) -> f64 {
        let y = self.year();
        if y >= AAA_YEARS.0 && y < AAA_YEARS.1 { AAA_PER_FIELD * self.farm_plots(Some(false)).len() as f64 } else { 0.0 }
    }

    /// People farm families add to the shops near p.
    pub fn farm_shoppers(&self, p: P) -> f32 {
        self.plots
            .iter()
            .filter(|q| dist(q.centre, p) <= 12.0)
            .filter_map(|q| q.building)
            .filter(|b| b.kind == BKind::Farmstead && !b.abandoned)
            .map(|b| b.occ as f32 * 2.0)
            .sum()
    }

    /// Weekly: farms fill with families and hands and let go those
    /// machines replace; sell their produce; the harvest in September.
    pub(crate) fn farm_week(&mut self) {
        let mut released = 0u32;
        for k in 0..self.plots.len() {
            let cap = self.farm_cap(k);
            let p = &mut self.plots[k];
            if let Some(b) = p.building.as_mut()
                && b.kind == BKind::Farmstead
                && !b.abandoned
            {
                b.cap = cap;
                if b.occ > b.cap {
                    released += (b.occ - b.cap) as u32;
                    b.occ = b.cap;
                } else if b.occ < b.cap && p.st.linked {
                    b.occ += 1;
                }
                p.st.employed = b.occ;
            }
        }
        if released > 0 {
            self.town.housing_demand += released as f32;
            self.farm_book.released += released;
        }
        let (grown, share, matters) = self.food();
        let pop = self.census().0 as f32;
        let local = grown.min(pop);
        let rail = crate::rail::Rail::new(self);
        let depots: Vec<P> = rail.freight_depots(self).iter().map(|d| self.services[d.0].centre()).collect();
        let truck = crate::era::truck_share(self.year_f());
        let elevators = self.elevators();
        let (mut can_ship, mut value) = (0.0f32, 0.0f64);
        for k in self.farm_plots(None) {
            let (pr, via) = self.farm_price_at(k, &elevators);
            if !(via || truck > 0.5 || depots.iter().any(|&d| dist(d, self.plots[k].centre) <= FARM_DEPOT_REACH)) {
                continue;
            }
            let out = self.farm_output(k);
            can_ship += out;
            value += out as f64 * FOOD_PRICE_EXPORT * pr as f64 * if via { ELEVATOR_PREMIUM } else { 1.0 };
        }
        let surplus = (grown - local).max(0.0);
        let shipped = if can_ship > 0.0 { value * (surplus / can_ship).min(1.0) as f64 } else { 0.0 };
        self.farm_book.food_income = local as f64 * FOOD_PRICE_LOCAL * self.farm_price() as f64 + shipped;
        let m = self.month_begins();
        if m == Some(8) && grown > 0.0 {
            let farms = self.farm_plots(Some(true)).len();
            let fields = self.farm_plots(Some(false)).len();
            let lost = self.plots.iter().filter(|p| p.st.crop_lost).count();
            let mut msg = format!("Harvest {}: {farms} farm(s) and {fields} field(s) brought in enough to feed {grown:.0} people; the town grows {:.0}% of what it eats.", self.year(), share * 100.0);
            if lost > 0 {
                msg += &format!(" The flood ruined the crop on {lost} field(s).");
            }
            if share < 0.7 && matters > 0.5 {
                msg += " Food comes in dear by rail: zone more farmland.";
            }
            self.say(&msg);
        }
        if m == Some(10) {
            for p in self.plots.iter_mut() {
                p.st.crop_lost = false; // next year's sowing
            }
        }
        if m == Some(0) {
            match self.year() {
                1900 => self.say("1900: steel ploughs, reapers and better seed. Farms grow more and need fewer hands; the rest drift into town."),
                1915 => self.say("1915: tractors come to the farms. A field needs one hand; the farmhands move to town looking for work. Refrigerated railcars and trucks bring food from afar."),
                1925 => self.say("1925: fertiliser and combines: farms feed more people than ever with a couple of hands."),
                _ => {}
            }
        }
    }

    /// Each spring while prices are ruinous the bank forecloses on farms
    /// that can't pay (poor land, no elevator to hold the grain); when
    /// prices come back, families take up the empty farms.
    pub(crate) fn farm_crisis(&mut self, rand: &mut dyn FnMut() -> f32) {
        let (m, y) = (self.month_begins(), self.year());
        if m == Some(0) {
            match y {
                1921 => self.say("1921: the wartime boom in grain is over and farm prices fall by a third. Farms near a grain elevator can store the harvest and sell when prices are better."),
                1930 => self.say("1930: with the crash, farm prices are collapsing. Farmers who can't meet their mortgage will lose their farms to the bank."),
                1933 => self.say("1933: the Agricultural Adjustment Act. Washington pays farmers to plant less (a grant for every working field), and prices start to climb."),
                1934 | 1936 => self.say(&format!("{y}: the rains have failed. Drought and dust storms: fields away from the river will yield little this summer.")),
                1941 => self.say("1941: war in Europe, and the world wants American grain again. Farm prices are climbing."),
                _ => {}
            }
        }
        if m != Some(2) {
            return;
        }
        let price = self.farm_price();
        let elevators = self.elevators();
        if price < FORECLOSE_BELOW {
            let (mut lost, mut moved, mut left) = (0u32, 0u32, 0u32);
            for f in self.farm_plots(Some(true)) {
                let (p, _) = self.farm_price_at(f, &elevators);
                let risk = ((FORECLOSE_BELOW - p) / 0.2).clamp(0.0, 1.0) * 0.3 * (1.3 - self.soil(self.plots[f].centre)).clamp(0.3, 1.0);
                if risk <= 0.0 || rand() >= risk {
                    continue;
                }
                lost += 1;
                let c = self.plots[f].centre;
                for q in self.plots.iter_mut().filter(|q| dist(q.centre, c) <= 2.5) {
                    if let Some(b) = q.building.as_mut()
                        && b.kind == BKind::Farmstead
                        && !b.abandoned
                    {
                        b.abandoned = true;
                        let k = b.occ as u32;
                        b.occ = 0;
                        q.st.employed = 0;
                        moved += k / 2;
                        left += k - k / 2;
                    }
                }
            }
            if lost > 0 {
                self.farm_book.foreclosed += lost;
                self.town.housing_demand += moved as f32;
                let hint = if elevators.is_empty() { " A grain elevator by the railway would let farms hold their grain for better prices." } else { "" };
                self.say(&format!("Foreclosures: the bank has taken {lost} farm(s). {moved} of their people came to town looking for work; {left} took to the road west.{hint}"));
            }
        } else if price >= 0.85 {
            let mut back = 0;
            for p in self.plots.iter_mut() {
                if p.st.linked
                    && let Some(b) = p.building.as_mut()
                    && b.kind == BKind::Farmstead
                    && b.abandoned
                    && !b.ruin
                    && rand() < 0.3
                {
                    b.abandoned = false;
                    b.condition = 0.7;
                    back += 1;
                }
            }
            if back > 0 {
                self.say(&format!("Good prices bring families back to the land: {back} empty farm(s) taken up again."));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Way;
    use crate::plots::Zone;

    fn farm_town(seed: u64) -> (Game, Vec<usize>) {
        let mut g = Game::open(seed);
        g.money = 1e7;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 20.0, y]), Way::Street, false);
        let farms: Vec<usize> = (0..g.plots.len()).collect();
        for &k in &farms {
            g.zone_plot(k, Some(Zone::Farm));
        }
        (g, farms)
    }

    #[test]
    fn farms_feed_the_town_and_machines_send_hands_to_it() {
        let (mut g, _) = farm_town(9);
        for _ in 0..36 {
            g.week_tick();
        }
        let (grown, _, _) = g.food();
        assert!(grown > 0.0, "the farms grow food");
        let fields = g.farm_plots(Some(false));
        assert!(!fields.is_empty() && fields.iter().all(|&k| g.plots[k].building.unwrap().cap == 3), "three hands a field in the 1880s");
        g.year_set(1916);
        g.week_tick();
        assert!(fields.iter().all(|&k| g.plots[k].building.unwrap().occ <= 1), "one hand a field with tractors");
        assert!(g.farm_book.released > 0, "the rest went to town");
    }

    #[test]
    fn prices_swing_and_the_crash_costs_farms() {
        assert!(farm_price(1918.0) > 1.2 && farm_price(1932.6) < 0.45 && farm_price(1950.0) == 1.0);
        let (mut g, _) = farm_town(9);
        for _ in 0..24 {
            g.week_tick();
        }
        g.year_set(1932);
        g.date_set(g.year(), 2);
        let before = g.farm_plots(Some(true)).len();
        let mut r = 0.0f32;
        for _ in 0..5 {
            g.farm_crisis(&mut || {
                r = (r + 0.137) % 1.0;
                r * 0.2
            });
        }
        assert!(g.farm_plots(Some(true)).len() < before || before == 0, "foreclosures");
        assert!(g.farm_aid() == 0.0);
        g.year_set(1935);
        assert!(g.farm_aid() > 0.0 || g.farm_plots(Some(false)).is_empty());
    }
}
