//! How towns densify. There is no density zoning: the player zones homes,
//! and what gets built there follows the land's value.
//!
//! A young town is cottages on big lots strung along the roads. Land gains
//! value near a working depot, along the streetcar lines, near shops and
//! mills, among built-up neighbours and as the whole town grows. New homes
//! are built to suit the land: a cottage where it's cheap, rowhouses where
//! it's worth more, tenements only where it's dear (in the motor age:
//! detached houses, and apartment blocks on dear, car-ready land). As land
//! values climb, full and well-kept older homes are replaced by denser ones
//! (infill), a few at a time, so density spreads out from the depot and the
//! tram lines while the edges stay loose.

use crate::*;

/// Land value above which rowhouses (rail era) are built and cottages give
/// way to them.
pub const LV_ROWHOUSE: f32 = 0.35;
/// ... tenements (rail era) or apartment blocks (motor age).
pub const LV_TENEMENT: f32 = 0.65;
pub const LV_APARTMENT: f32 = 0.6;
/// Townhouses (motor age on): where detached houses would waste dear land.
pub const LV_TOWNHOUSE: f32 = 0.6;
/// Garden apartments (from 1945), on car-ready land.
pub const LV_GARDEN: f32 = 0.65;
/// Apartment towers (from 1970), on the dearest car-ready land.
pub const LV_TOWER: f32 = 0.8;
/// Office buildings (from 1970) on commercial land this dear.
pub const LV_OFFICE: f32 = 0.7;
/// Stores rebuilt as offices a month, at most.
pub const OFFICE_INFILL_MAX: u32 = 2;
/// Streetcar suburbs: houses built along a tram line out of walking reach
/// of the depot and the mills (from 1888, the electric streetcar) hold more
/// people than a cottage, pay more in tax, and keep their low density (deed
/// restrictions: they are never replaced by rowhouses).
pub const SUBURB_YEAR: i32 = 1888;
pub const SUBURB_CAP: u16 = 8;
pub const SUBURB_FROM_DEPOT: usize = 10;
pub const SUBURB_TAX: f64 = 1.35;

/// Land value lost for each dense home next door (half as much two lots
/// away), and the most it can lose.
pub const CROWD_LV: f32 = 0.04;
pub const CROWD_LV_MAX: f32 = 0.2;

/// Chance a month that a qualifying home is replaced, and the most per month.
pub const INFILL_P: f32 = 0.06;
pub const INFILL_MAX: u32 = 4;
/// Months a home stands before it can be replaced.
pub const INFILL_AGE: u32 = 36;

impl World {
    /// Recompute every lot's land value (0..~1.2). Monthly.
    pub(crate) fn compute_land_value(&mut self) {
        let rail = self.rail_reach();
        let depots: Vec<usize> = (0..N)
            .filter(|&i| (self.tiles[i].kind == Kind::Depot && rail[i].is_some()) || self.tiles[i].kind == Kind::Service(SKind::RailYard))
            .collect();
        let pop = self.population() as f32;
        // A bigger town makes all its land dearer; past 2,500 people more
        // slowly, up to 0.15 more by 12,500.
        let town = 0.2 * (pop / 2500.0).min(1.0) + 0.15 * ((pop - 2500.0) / 10000.0).clamp(0.0, 1.0);
        // Jobs going begging: builders put up workers' housing by the mills.
        let jobs: f32 = self.tiles.iter().map(|t| t.eff_jobs as f32).sum();
        let employed: f32 = self
            .tiles
            .iter()
            .filter(|t| t.building.as_ref().is_some_and(|b| b.kind.zone() == Zone::Res))
            .map(|t| t.employed as f32)
            .sum();
        let shortage = (((jobs - employed) - (pop - employed)) / 150.0).clamp(0.0, 1.0);
        // People looking for homes the town doesn't have: land prices rise.
        let pressure = 0.25 * (self.housing_demand / (0.1 * pop).max(20.0)).clamp(0.0, 1.0);
        let mut lv = vec![0.0f32; N];
        for (i, out) in lv.iter_mut().enumerate() {
            let t = &self.tiles[i];
            if !matches!(t.kind, Kind::Lot(_)) {
                continue;
            }
            let mut v = town + pressure + 0.2 * (t.desir - 0.5);
            if let Some(d) = depots.iter().map(|&d| manhattan(d, i)).min()
                && d < 8
            {
                v += (0.35 + 0.15 * shortage) * (1.0 - d as f32 / 8.0);
            }
            if self.frontage(i).any(|j| self.tiles[j].streetcar) {
                v += 0.25;
            } else if within(i, 2).any(|(j, _)| self.tiles[j].streetcar) {
                v += 0.12;
            }
            let (mut shops, mut mills, mut built, mut crowd) = (0.0f32, false, 0.0f32, 0.0f32);
            for (j, d) in within(i, 3) {
                if j == i {
                    continue;
                }
                if let Some(b) = &self.tiles[j].building
                    && !b.abandoned
                {
                    match b.kind.zone() {
                        Zone::Com => shops += 1.0,
                        Zone::Ind => mills |= d <= 3,
                        Zone::Res if d <= 2 => built += 1.0,
                        _ => {}
                    }
                    // Dense housing next door brings land values down
                    // (shops and works don't, beyond their own effects).
                    if d <= 2 {
                        crowd += b.crowding() * if d <= 1 { 1.0 } else { 0.6 };
                    }
                }
            }
            v += (0.05 * shops).min(0.2);
            if mills {
                v += 0.1 + 0.3 * shortage; // workers want to live near the mill gate
            }
            v += (0.025 * built).min(0.3); // a built-up street draws more building
            v -= (CROWD_LV * crowd).min(CROWD_LV_MAX);
            *out = v.max(0.0);
        }
        for (t, v) in self.tiles.iter_mut().zip(lv) {
            t.land_value = v;
        }
    }

    /// Whether a rail-era home on lot i would be a streetcar-suburb house:
    /// on or beside a streetcar line, well away from the depot and the
    /// mills.
    pub fn suburb_site(&self, i: usize) -> bool {
        if self.year() < SUBURB_YEAR || self.era() != Era::Rail {
            return false;
        }
        if !within(i, 1).any(|(j, _)| self.tiles[j].streetcar) {
            return false;
        }
        let far = (0..N).filter(|&d| self.tiles[d].kind == Kind::Depot).all(|d| manhattan(d, i) >= SUBURB_FROM_DEPOT);
        let mills = within(i, 4).any(|(j, _)| self.tiles[j].building.as_ref().is_some_and(|b| b.kind.zone() == Zone::Ind));
        far && !mills
    }

    /// The home that suits lot `i` today.
    pub fn home_for(&self, i: usize, motor: bool) -> BKind {
        let t = &self.tiles[i];
        if !motor && self.suburb_site(i) {
            return BKind::Cottage;
        }
        // Nobody builds denser where nobody wants to live.
        let lv = if t.desir < 0.35 { t.land_value.min(LV_ROWHOUSE - 0.01) } else { t.land_value };
        if motor {
            let era = self.era();
            let car = self.car_ready(i);
            if era >= Era::Modern && lv >= LV_TOWER && car {
                BKind::Tower
            } else if era >= Era::Postwar && lv >= LV_GARDEN && car {
                BKind::Garden
            } else if lv >= LV_APARTMENT && car {
                BKind::Apartment
            } else if lv >= LV_TOWNHOUSE {
                BKind::Townhouse
            } else {
                BKind::Detached
            }
        } else if lv >= LV_TENEMENT {
            BKind::Tenement
        } else if lv >= LV_ROWHOUSE {
            BKind::Rowhouse
        } else {
            BKind::Cottage
        }
    }

    /// Infill: full, well-kept homes on land that has grown valuable are
    /// replaced by denser ones while people are looking for homes.
    /// Jobs the town is short of, in office-building terms: people out of
    /// work (and some slack for growth) less the jobs going begging.
    pub fn office_need(&self) -> f32 {
        if self.era() < Era::Modern {
            return 0.0;
        }
        let pop = self.population() as f32;
        let jobs: f32 = self.tiles.iter().map(|t| t.eff_jobs as f32).sum();
        let employed: f32 = self.tiles.iter().map(|t| t.employed as f32).sum();
        ((pop - employed) + pop * 0.05 - (jobs - employed)) / BKind::Office.capacity() as f32
    }

    /// From 1970, half-empty stores on dear land are rebuilt as offices
    /// while the town is short of jobs.
    fn office_infill(&mut self) {
        let mut need = self.office_need();
        let mut n = 0;
        for i in 0..N {
            if need < 0.5 || n >= OFFICE_INFILL_MAX {
                break;
            }
            let t = &self.tiles[i];
            let Some(b) = &t.building else { continue };
            if !b.kind.is_shop() || b.wide > 0 || b.fire > 0 || b.ruin || t.land_value < LV_OFFICE || (!b.abandoned && b.occupancy() >= 0.6) {
                continue;
            }
            if self.rand() > INFILL_P {
                continue;
            }
            if !self.build_block(i, BKind::Office) {
                continue;
            }
            need -= merge::BIG_CAP;
            n += 1;
        }
        if n > 0 {
            self.infill_total += n;
            self.say(&format!("Offices are going up: {n} half-empty {} rebuilt as office buildings.", plural("store", n as usize)));
        }
    }

    pub(crate) fn densify(&mut self) {
        self.office_infill();
        // People are looking for homes: unmet demand, or a town almost full.
        if self.housing_demand < 5.0 && self.stats.vacancy > 0.05 {
            return;
        }
        let motor = self.era() != Era::Rail;
        let mut done: Vec<(BKind, BKind)> = Vec::new();
        for i in 0..N {
            if done.len() as u32 >= INFILL_MAX {
                break;
            }
            let t = &self.tiles[i];
            let Some(b) = &t.building else { continue };
            if b.kind.zone() != Zone::Res || b.abandoned || b.fire > 0 || b.ruin {
                continue;
            }
            if b.suburb || b.wide > 0 || b.age_months < INFILL_AGE || b.occupancy() < 0.9 || b.condition < 0.5 || t.desir < 0.4 {
                continue;
            }
            let want = self.home_for(i, motor);
            if want.capacity() <= b.kind.capacity() || want.era() < b.kind.era() {
                continue;
            }
            let old_kind = b.kind;
            if self.rand() > INFILL_P {
                continue;
            }
            if merge::big(want) {
                // A tower takes a block: it buys out the neighbours too.
                let old = old_kind;
                if self.build_block(i, want) {
                    done.push((old, want));
                }
                continue;
            }
            let old = self.tiles[i].building.take().unwrap();
            let mut nb = Building::new(want);
            nb.style = self.style_now();
            nb.occ = old.occ.min(nb.cap);
            self.housing_demand = (self.housing_demand - (nb.cap - nb.occ) as f32).max(0.0);
            self.tiles[i].building = Some(nb);
            done.push((old.kind, want));
        }
        if done.is_empty() {
            return;
        }
        self.infill_total += done.len() as u32;
        let mut groups: Vec<((BKind, BKind), usize)> = Vec::new();
        for d in done {
            match groups.iter_mut().find(|(k, _)| *k == d) {
                Some((_, n)) => *n += 1,
                None => groups.push((d, 1)),
            }
        }
        let parts: Vec<String> = groups
            .iter()
            .map(|((a, b), n)| format!("{n} {} replaced by {}", plural(a.name(), *n), plural(&b.name().to_lowercase(), 2)))
            .collect();
        self.say(&format!("Land values are climbing: {}.", parts.join("; ")));
    }
}

fn plural(s: &str, n: usize) -> String {
    let s = if n == 1 { s.to_lowercase() } else { format!("{}s", s.to_lowercase()) };
    s.replace("apartment blocks", "apartment blocks")
}
