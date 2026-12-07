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
        // The Dust Bowl: land by the river holds its water better.
        let dry = if self.drought() { if self.near_river(i) { 0.75 } else { 0.4 } } else { 1.0 };
        FOOD_PER_FIELD * self.soil(i) * self.farm_tech() * hands * flood * dry * (0.6 + 0.4 * b.condition)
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
        let elevators = self.elevators();
        // What each farm can ship and what it gets for it: through an
        // elevator if one is near, else to a dealer at the depot.
        let mut can_ship = 0.0f32;
        let mut value = 0.0f64;
        for i in 0..N {
            if !self.tiles[i].building.as_ref().is_some_and(|b| b.kind == BKind::Farm) {
                continue;
            }
            let (p, via) = self.farm_price_at(i, &elevators);
            if !(via || truck > 0.5 || depots.iter().any(|&d| manhattan(d, i) <= FARM_DEPOT_REACH)) {
                continue;
            }
            let out = self.farm_output(i);
            can_ship += out;
            value += out as f64 * FOOD_PRICE_EXPORT * p as f64 * if via { ELEVATOR_PREMIUM } else { 1.0 };
        }
        let surplus = (grown - local).max(0.0);
        let shipped_value = if can_ship > 0.0 { value * (surplus / can_ship).min(1.0) as f64 } else { 0.0 };
        // (Paid into the town's accounts by `budget`.)
        self.food_income = local as f64 * FOOD_PRICE_LOCAL * self.farm_price() as f64 + shipped_value;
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

// ---------------------------------------------------------------- the farm crisis

/// Farms within this distance of a staffed grain elevator ship through it.
pub const ELEVATOR_REACH: usize = 14;
/// What a farm gets for its grain through an elevator, against selling to
/// a dealer at the depot.
pub const ELEVATOR_PREMIUM: f64 = 1.35;
/// An elevator stores the harvest to sell when prices are better: its farms
/// never sell below this share of the normal price.
pub const ELEVATOR_FLOOR: f32 = 0.65;
/// The Agricultural Adjustment Act: the government pays farmers to plant
/// less, per working field, a month.
pub const AAA_YEARS: (i32, i32) = (1933, 1942);
pub const AAA_PER_FIELD: f64 = 0.6;
/// The Dust Bowl summers.
pub const DROUGHT_YEARS: [i32; 2] = [1934, 1936];
/// Below this price farms are foreclosed each spring.
pub const FORECLOSE_BELOW: f32 = 0.6;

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

impl World {
    pub fn farm_price(&self) -> f32 {
        farm_price(self.year_f())
    }

    /// A drought summer (the crop is short): the Dust Bowl years.
    pub fn drought(&self) -> bool {
        DROUGHT_YEARS.contains(&self.year()) && (4..=8).contains(&(self.month % 12))
    }

    /// Working grain elevators.
    pub fn elevators(&self) -> Vec<usize> {
        (0..N)
            .filter(|&i| self.tiles[i].kind == Kind::Service(SKind::GrainElevator) && self.tiles[i].connected && self.tiles[i].staff > 0)
            .collect()
    }

    /// The price farm i gets, and whether it ships through an elevator.
    pub fn farm_price_at(&self, i: usize, elevators: &[usize]) -> (f32, bool) {
        let p = self.farm_price();
        if elevators.iter().any(|&e| manhattan(e, i) <= ELEVATOR_REACH) { (p.max(ELEVATOR_FLOOR), true) } else { (p, false) }
    }

    /// Working fields (not farmsteads, not abandoned).
    pub fn working_fields(&self) -> usize {
        (0..N)
            .filter(|&i| crop_of(i) != Crop::Farmstead && self.tiles[i].building.as_ref().is_some_and(|b| b.kind == BKind::Farm && !b.abandoned))
            .count()
    }

    /// Federal farm payments this month.
    pub fn farm_aid(&self) -> f64 {
        let y = self.year();
        if y >= AAA_YEARS.0 && y < AAA_YEARS.1 { AAA_PER_FIELD * self.working_fields() as f64 } else { 0.0 }
    }

    /// Each spring while prices are ruinous, the bank forecloses on farms
    /// that can't pay (poor land, and no elevator to hold the grain); when
    /// prices come back, new families take up the empty farms.
    pub(crate) fn farm_crisis(&mut self) {
        let m = self.month % 12;
        let y = self.year();
        if m == 0 {
            match y {
                1921 => self.say("1921: the wartime boom in grain is over and farm prices fall by a third. Farms near a grain elevator (/) can store the harvest and sell when prices are better."),
                1930 => self.say("1930: with the crash, farm prices are collapsing. Farmers who can't meet their mortgage will lose their farms to the bank."),
                1933 => self.say("1933: the Agricultural Adjustment Act. Washington pays farmers to plant less (federal grants for every working field), and prices start to climb."),
                1934 | 1936 => self.say(&format!("{y}: the rains have failed. Drought and dust storms: fields away from the river will yield little this summer.")),
                1941 => self.say("1941: war in Europe, and the world wants American grain again. Farm prices are climbing."),
                _ => {}
            }
        }
        if m != 2 {
            return;
        }
        let price = self.farm_price();
        let elevators = self.elevators();
        if price < FORECLOSE_BELOW {
            let mut lost = 0u32;
            let (mut moved, mut left) = (0u32, 0u32);
            let homes: Vec<usize> = (0..N)
                .filter(|&i| crop_of(i) == Crop::Farmstead && self.tiles[i].building.as_ref().is_some_and(|b| b.kind == BKind::Farm && !b.abandoned))
                .collect();
            for f in homes {
                let (p, _) = self.farm_price_at(f, &elevators);
                let risk = ((FORECLOSE_BELOW - p) / 0.2).clamp(0.0, 1.0) * 0.3 * (1.3 - self.soil(f)).clamp(0.3, 1.0);
                if risk <= 0.0 || self.rand() >= risk {
                    continue;
                }
                lost += 1;
                // The farm and its fields.
                for (j, _) in within(f, 2) {
                    let t = &mut self.tiles[j];
                    if let Some(b) = t.building.as_mut()
                        && b.kind == BKind::Farm
                        && !b.abandoned
                    {
                        b.abandoned = true;
                        let k = b.occ as u32;
                        b.occ = 0;
                        t.employed = 0;
                        moved += k / 2;
                        left += k - k / 2;
                    }
                }
            }
            if lost > 0 {
                self.farms_foreclosed += lost;
                self.housing_demand += moved as f32;
                self.say(&format!(
                    "Foreclosures: the bank has taken {lost} farm(s). {moved} of their people came to town looking for work; {left} took to the road west.{}",
                    if elevators.is_empty() { " A grain elevator (/) by the railway would let farms hold their grain for better prices." } else { "" }
                ));
            }
        } else if price >= 0.85 {
            let mut back = 0;
            for i in 0..N {
                let resettle = self.tiles[i].building.as_ref().is_some_and(|b| b.kind == BKind::Farm && b.abandoned) && self.tiles[i].connected;
                if resettle && self.rand() < 0.3 {
                    let b = self.tiles[i].building.as_mut().unwrap();
                    b.abandoned = false;
                    b.condition = 0.7;
                    back += 1;
                }
            }
            if back > 0 {
                self.say(&format!("Good prices bring families back to the land: {back} empty farm tile(s) taken up again."));
            }
        }
    }
}
