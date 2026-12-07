//! Farming: the countryside that feeds the early town.
//!
//! Farm-zoned land along country roads is settled by farm families. Each farm
//! field grows food for about `FOOD_PER_FIELD` people (more as ploughs, seed and
//! later tractors improve) and needs farmhands (fewer as machines arrive: the
//! hands it no longer needs move into town looking for work).
//!
//! Before refrigerated railcars and trucks, food came from the farms around
//! town: when they can't feed it, food is brought in dear and homes are less
//! desirable. Farm families shop in town, so a market town's stores do well.
//! Produce the town can't eat is shipped by rail from a depot nearby.
//! Floods ruin the season's crop on the land they cover.

use crate::*;

/// Zoning a tile of farmland: next to nothing, so a young town is ringed
/// with farms (they pay their way and feed the town).
pub const FARM_ZONE_COST: f64 = 1.0;
/// People one field feeds, before improvements.
pub const FOOD_PER_FIELD: f32 = 9.0;
/// Hands a field needs, by the years they're true from: a team and
/// ploughman and the harvest gangs, then reapers, then the tractor.
pub const FARM_HANDS: [(i32, u16); 3] = [(START_YEAR, 3), (1900, 2), (1915, 1)];
/// The farm family in the farmhouse.
pub const FARM_FAMILY: u16 = 5;
/// Yield multiplier from better ploughs and seed, fertiliser, tractors.
pub const FARM_TECH: [(i32, f32); 4] = [(START_YEAR, 1.0), (1900, 1.3), (1915, 1.7), (1925, 2.1)];
/// Desirability homes lose when the town grows none of its own food (while
/// food has to come in by rail at a premium).
pub const FOOD_PENALTY: f32 = 0.12;
/// Population before food matters (a hamlet gets by on gardens).
pub const FOOD_MIN_POP: u32 = 60;
/// Income per person fed: local sales, and surplus shipped by rail.
pub const FOOD_PRICE_LOCAL: f64 = 0.012;
pub const FOOD_PRICE_EXPORT: f64 = 0.007;
/// A farm ships its surplus from a depot this close (road tiles, as the crow flies).
pub const FARM_DEPOT_REACH: usize = 10;

/// What a farm tile grows (from where it is, for variety): see `crop_of`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Crop {
    /// The farmhouse, barn and yard.
    Farmstead,
    Wheat,
    Corn,
    Pasture,
    Orchard,
}

/// The crop on a farm tile. Every farm cluster has a farmstead now and then;
/// the rest is wheat and corn with some pasture and the odd orchard.
pub fn crop_of(i: usize) -> Crop {
    let (x, y) = (i % W, i / W);
    let h = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)) % 100;
    if (x + 2 * y) % 5 == 0 {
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

impl World {
    /// Hands a farm needs this year.
    pub fn farm_hands(&self) -> u16 {
        by_year(&FARM_HANDS, self.year())
    }

    /// Yield multiplier this year.
    pub fn farm_tech(&self) -> f32 {
        by_year(&FARM_TECH, self.year())
    }

    /// How good this land is for farming (0..~1.2): flat bottom land is best,
    /// river silt better still; steep hills poor.
    pub fn soil(&self, i: usize) -> f32 {
        let slope = self.slope(i).min(1.0);
        let high = (self.ground(i) / 3.0).min(0.4);
        let silt = if self.tiles.get(i).is_some_and(|_| self.near_river(i)) { 0.15 } else { 0.0 };
        (1.0 - 0.6 * slope - high + silt).max(0.2)
    }

    fn near_river(&self, i: usize) -> bool {
        within(i, 2).any(|(j, _)| self.tiles[j].river)
    }

    /// People this farm tile feeds (0 when idle or abandoned); the
    /// farmstead's kitchen garden and hens feed a few.
    pub fn farm_output(&self, i: usize) -> f32 {
        let t = &self.tiles[i];
        let Some(b) = &t.building else { return 0.0 };
        if b.kind != BKind::Farm || b.abandoned || !t.connected {
            return 0.0;
        }
        if crop_of(i) == Crop::Farmstead {
            return 0.3 * FOOD_PER_FIELD * self.farm_tech();
        }
        let hands = (b.occ as f32 / self.farm_hands().max(1) as f32).min(1.0);
        let flood = if t.crop_lost { 0.25 } else { 1.0 };
        FOOD_PER_FIELD * self.soil(i) * self.farm_tech() * hands * flood * (0.6 + 0.4 * b.condition)
    }

    /// People a farm tile holds: the family in the farmhouse, hands on a field.
    pub fn farm_cap(&self, i: usize) -> u16 {
        if crop_of(i) == Crop::Farmstead { FARM_FAMILY } else { self.farm_hands() }
    }

    /// Monthly food grown, the share of the town it feeds (capped at 1), and
    /// how much food matters to homes this year (it fades as refrigerated
    /// railcars and then trucks bring cheap food from afar).
    pub fn food(&self) -> (f32, f32, f32) {
        let grown: f32 = (0..N).map(|i| self.farm_output(i)).sum();
        let pop = self.population();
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

    /// Monthly farm work: farms fill with families and hands, release the
    /// hands machines replace (they go to town), sell their produce, and
    /// bring in the harvest in September.
    pub(crate) fn farm_month(&mut self, st: &mut Stats) {
        let mut released = 0u32;
        for i in 0..N {
            let cap = self.farm_cap(i);
            let t = &mut self.tiles[i];
            if let Some(b) = t.building.as_mut()
                && b.kind == BKind::Farm
                && !b.abandoned
            {
                b.cap = cap;
                if b.occ > b.cap {
                    released += (b.occ - b.cap) as u32;
                    b.occ = b.cap;
                } else if b.occ < b.cap && t.connected {
                    b.occ += 1; // a hand hired, a child grown
                }
                t.employed = b.occ;
            }
        }
        if released > 0 {
            self.housing_demand += released as f32;
            self.farm_released += released;
        }
        // Market: the town buys what it can eat; the rest goes by rail.
        let (grown, _, _) = self.food();
        let pop = self.population() as f32;
        let local = grown.min(pop);
        let rail = self.rail_reach();
        let depots: Vec<usize> = (0..N).filter(|&i| self.tiles[i].kind == Kind::Depot && rail[i].is_some()).collect();
        let truck = self.truck_share();
        let shipped: f32 = (0..N)
            .filter(|&i| self.tiles[i].building.as_ref().is_some_and(|b| b.kind == BKind::Farm))
            .filter(|&i| truck > 0.5 || depots.iter().any(|&d| manhattan(d, i) <= FARM_DEPOT_REACH))
            .map(|i| self.farm_output(i))
            .sum::<f32>()
            .min((grown - local).max(0.0));
        // (Paid into the town's accounts by `budget`.)
        self.food_income = local as f64 * FOOD_PRICE_LOCAL + shipped as f64 * FOOD_PRICE_EXPORT;
        let _ = st;
        // Harvest home.
        let m = self.month % 12;
        if m == 8 && grown > 0.0 {
            let farms = (0..N)
                .filter(|&i| crop_of(i) == Crop::Farmstead && self.tiles[i].building.as_ref().is_some_and(|b| b.kind == BKind::Farm && !b.abandoned))
                .count();
            let fields = (0..N)
                .filter(|&i| crop_of(i) != Crop::Farmstead && self.tiles[i].building.as_ref().is_some_and(|b| b.kind == BKind::Farm && !b.abandoned))
                .count();
            let (_, share, matters) = self.food();
            let lost = self.tiles.iter().filter(|t| t.crop_lost).count();
            let mut msg = format!(
                "Harvest {}: {farms} farm(s) and {fields} field(s) brought in enough to feed {:.0} people; the town grows {:.0}% of what it eats.",
                self.year(),
                grown,
                share * 100.0
            );
            if lost > 0 {
                msg += &format!(" The flood ruined the crop on {lost} field(s).");
            }
            if share < 0.7 && matters > 0.5 {
                msg += " Food comes in dear by rail: zone more farmland (F).";
            }
            self.say(&msg);
        }
        if m == 10 {
            for t in self.tiles.iter_mut() {
                t.crop_lost = false; // next year's sowing
            }
        }
        // Mechanisation news.
        if m == 0 {
            match self.year() {
                1900 => self.say("1900: steel ploughs, reapers and better seed. Farms grow more and need fewer hands; the rest drift into town."),
                1915 => self.say("1915: tractors come to the farms. A field needs one hand; the farmhands move to town looking for work. Refrigerated railcars and trucks bring food from afar."),
                1925 => self.say("1925: fertiliser and combines: farms feed more people than ever with a couple of hands."),
                _ => {}
            }
        }
    }

    /// A flood over a growing field ruins this season's crop.
    pub(crate) fn flood_crops(&mut self, plain: &[u8]) {
        for i in 0..N {
            if plain[i] > 0 && self.tiles[i].building.as_ref().is_some_and(|b| b.kind == BKind::Farm) {
                self.tiles[i].crop_lost = true;
            }
        }
    }

    /// People farm families add to the shops within reach of `i`.
    pub(crate) fn farm_shoppers(&self, i: usize) -> f32 {
        within(i, 12)
            .filter_map(|(j, _)| self.tiles[j].building.as_ref())
            .filter(|b| b.kind == BKind::Farm && !b.abandoned)
            .map(|b| b.occ as f32 * 2.0)
            .sum()
    }
}
