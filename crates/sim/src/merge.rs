//! Lot merging: every kind of building can grow onto the lot next door.
//!
//! - Shops and works: where two busy ones stand side by side on dear land,
//!   one builder buys both out and puts up a department store or a mill
//!   complex. It holds more than the two did (one stair, one boiler, one
//!   loading dock).
//! - Homes grow one of two ways. By density: where people are short of
//!   homes and land is worth something, two rowhouses or tenements become
//!   one big block of flats. By wealth: on the town's most desirable
//!   streets two houses become one villa (an estate house in the motor
//!   age): a bigger house for fewer people, who pay well in taxes.
//!
//! Dense housing lowers what land near it is worth (see
//! `density::compute_land_value`), so the rich keep their distance and
//! villas and tenements end up in different parts of town.
//!
//! The building stands on its anchor lot (the west or north one), whose
//! `Building::wide` says where the other lot is; that lot's `Tile::joined`
//! names the anchor. `fix_joins` keeps the two in step whatever happens to
//! either (bulldozing, fire, a freeway), so a merged building that loses
//! half its land becomes a one-lot building again.

use crate::*;

/// Chance a month that a qualifying pair merges, and the most per month.
pub const MERGE_P: f32 = 0.04;
pub const MERGE_MAX: u32 = 2;
/// Land value shops and works must stand on.
pub const MERGE_LV: f32 = 0.5;
/// Land value dense homes must stand on (with people short of homes).
pub const DENSE_LV: f32 = 0.4;
/// A villa: desirability and land value its street must have.
pub const WEALTH_DESIR: f32 = 0.6;
pub const WEALTH_LV: f32 = 0.45;
/// A merged building holds this much more than the two lots did.
pub const MERGE_BONUS: f32 = 1.25;
/// A villa holds this many times one house's people (fewer than the two).
pub const VILLA_CAP: f32 = 1.3;
/// Tax a villa's residents pay against ordinary householders.
pub const WEALTH_TAX: f64 = 2.0;
/// Months both buildings must have stood.
pub const MERGE_AGE: u32 = 48;

/// Kinds that merge: the town's dense, busy buildings.
pub fn mergeable(k: BKind) -> bool {
    !matches!(k, BKind::Farm | BKind::Tower | BKind::Office)
}

/// Houses that grow by wealth into villas rather than by density.
pub fn wealthy(k: BKind) -> bool {
    matches!(k, BKind::Cottage | BKind::Detached)
}

/// What a merged building of this kind is called.
pub fn wide_name(k: BKind) -> &'static str {
    match k {
        BKind::Shop => "Emporium",
        BKind::Store => "Department store",
        BKind::Mill => "Mill complex",
        BKind::Factory => "Factory works",
        BKind::Rowhouse => "Tenement block",
        BKind::Tenement => "Mansion block",
        BKind::Apartment => "Apartment court",
        BKind::Cottage => "Villa",
        BKind::Detached => "Estate house",
        BKind::Townhouse => "Townhouse terrace",
        BKind::Garden => "Garden court",
        BKind::Farm | BKind::Tower | BKind::Office => k.name(),
    }
}

impl Building {
    /// The other lot a merged building covers, if it's merged.
    pub fn partner(&self, i: usize) -> Option<usize> {
        match self.wide {
            1 if i % W + 1 < W => Some(i + 1),
            2 if i + W < N => Some(i + W),
            _ => None,
        }
    }

    /// A villa or estate house: a merged house.
    pub fn villa(&self) -> bool {
        self.wide > 0 && wealthy(self.kind)
    }

    /// How much this building crowds its neighbourhood (dense housing
    /// lowers land values near it; villas, shops and works don't).
    pub fn crowding(&self) -> f32 {
        if self.abandoned || self.ruin {
            return 0.0;
        }
        let k = match self.kind {
            BKind::Tenement | BKind::Apartment | BKind::Garden => 1.0,
            // Towers stand in their own plazas; crowding, but less than
            // their numbers suggest.
            BKind::Tower => 1.5,
            BKind::Townhouse => 0.3,
            BKind::Rowhouse => 0.4,
            _ => 0.0,
        };
        if self.wide > 0 { k * 1.6 } else { k }
    }

    /// Its name, merged or not.
    pub fn name(&self) -> &'static str {
        if self.wide > 0 { wide_name(self.kind) } else { self.kind.name() }
    }
}

impl World {
    /// The lot whose building covers tile i (i unless it's the far half of
    /// a merged building).
    pub fn lot_anchor(&self, i: usize) -> usize {
        self.tiles[i].joined.map_or(i, |a| a as usize)
    }

    /// The building on tile i, the far half of a merged one included.
    pub fn building_at(&self, i: usize) -> Option<&Building> {
        self.tiles[self.lot_anchor(i)].building.as_ref()
    }

    /// Something stands on tile i (a building, or half of a merged one).
    pub fn built(&self, i: usize) -> bool {
        self.tiles[i].building.is_some() || self.tiles[i].joined.is_some()
    }

    /// The side of the street a pair of lots both front: the unit step from
    /// the lots to the road, perpendicular to the pair.
    pub fn shared_front(&self, a: usize, b: usize) -> Option<(i32, i32)> {
        let across: [(i32, i32); 2] = if b == a + 1 { [(0, 1), (0, -1)] } else { [(1, 0), (-1, 0)] };
        across.into_iter().find(|&(dx, dy)| {
            [a, b].iter().all(|&i| {
                let (x, y) = ((i % W) as i32 + dx, (i / W) as i32 + dy);
                x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H && self.tiles[idx(x as usize, y as usize)].kind.is_road()
            })
        })
    }

    /// Keep merged buildings and their far lots in step.
    pub(crate) fn fix_joins(&mut self) {
        for i in 0..N {
            if let Some(a) = self.tiles[i].joined {
                let a = a as usize;
                let ok = matches!(self.tiles[i].kind, Kind::Lot(_))
                    && self.tiles[i].building.is_none()
                    && self.tiles[a].building.as_ref().is_some_and(|b| b.partner(a) == Some(i));
                if !ok {
                    self.tiles[i].joined = None;
                }
            }
        }
        for i in 0..N {
            let Some(b) = self.tiles[i].building.as_ref() else { continue };
            if b.wide == 0 {
                continue;
            }
            let p = b.partner(i);
            let linked = p.is_some_and(|p| self.tiles[p].joined == Some(i as u16));
            if linked && matches!(self.tiles[i].kind, Kind::Lot(_)) {
                continue;
            }
            // Half its land is gone: it's a one-lot building again.
            let b = self.tiles[i].building.as_mut().unwrap();
            b.wide = 0;
            b.cap = b.level_cap();
            let lost = b.occ.saturating_sub(b.cap);
            b.occ = b.occ.min(b.cap);
            if b.kind.zone() == Zone::Res {
                self.housing_demand += lost as f32;
            }
        }
    }

    /// Whether lot i holds a building ready to merge.
    fn ready_to_merge(&self, i: usize) -> Option<BKind> {
        let t = &self.tiles[i];
        let b = t.building.as_ref()?;
        let sound = mergeable(b.kind)
            && b.wide == 0
            && t.joined.is_none()
            && !b.abandoned
            && b.fire == 0
            && !b.ruin
            && b.age_months >= MERGE_AGE
            && b.condition >= 0.6
            && t.connected;
        if !sound {
            return None;
        }
        let ok = if wealthy(b.kind) {
            // The well-to-do buy out the neighbours on the best streets.
            t.desir >= WEALTH_DESIR && t.land_value >= WEALTH_LV && b.occupancy() >= 0.5
        } else if b.kind.zone() == Zone::Res {
            t.land_value >= DENSE_LV && b.occupancy() >= 0.9
        } else {
            t.land_value >= MERGE_LV && b.occupancy() >= 0.9
        };
        ok.then_some(b.kind)
    }

    /// Monthly: busy neighbouring lots on valuable land merge.
    pub(crate) fn merge_lots(&mut self) {
        let mut done: Vec<BKind> = Vec::new();
        for a in 0..N {
            if done.len() as u32 >= MERGE_MAX {
                break;
            }
            let Some(kind) = self.ready_to_merge(a) else { continue };
            // Flats go up while people are short of homes; villas, shops
            // and works when they're ready (the readiness test).
            if kind.zone() == Zone::Res && !wealthy(kind) && self.housing_demand < 10.0 && self.stats.vacancy > 0.03 {
                continue;
            }
            let mut pick = None;
            for (wide, b) in [(1u8, a + 1), (2u8, a + W)] {
                if b >= N || (wide == 1 && a % W + 1 >= W) {
                    continue;
                }
                if self.tiles[b].kind != self.tiles[a].kind || self.ready_to_merge(b) != Some(kind) {
                    continue;
                }
                if self.shared_front(a, b).is_some() {
                    pick = Some((wide, b));
                    break;
                }
            }
            let Some((wide, b)) = pick else { continue };
            if self.rand() > MERGE_P {
                continue;
            }
            let old_a = self.tiles[a].building.take().unwrap();
            let old_b = self.tiles[b].building.take().unwrap();
            let mut nb = Building::new(kind);
            nb.level = old_a.level.max(old_b.level);
            nb.style = self.style_now();
            nb.wide = wide;
            nb.cap = nb.level_cap();
            nb.suburb = old_a.suburb && old_b.suburb;
            nb.cap = nb.level_cap();
            let all = old_a.occ + old_b.occ;
            nb.occ = all.min(nb.cap);
            if kind.zone() == Zone::Res {
                // A villa's buyers send the households it hasn't room for
                // looking for homes elsewhere.
                self.housing_demand = (self.housing_demand - (nb.cap - nb.occ) as f32 + all.saturating_sub(nb.occ) as f32).max(0.0);
            }
            self.tiles[a].building = Some(nb);
            let tb = &mut self.tiles[b];
            tb.joined = Some(a as u16);
            tb.employed = 0;
            tb.eff_jobs = 0;
            tb.car_commuters = 0;
            done.push(kind);
        }
        if done.is_empty() {
            return;
        }
        self.merged_total += done.len() as u32;
        let names: Vec<String> = done.iter().map(|&k| format!("a{} {}", if wide_name(k).starts_with(['A', 'E']) { "n" } else { "" }, wide_name(k).to_lowercase())).collect();
        let why = if done.iter().all(|&k| wealthy(k)) {
            "Money is moving onto the best streets: one house where two stood, for fewer people paying more in taxes."
        } else {
            "One building holds more than the two did."
        };
        self.say(&format!("Two lots become one: neighbours have been bought out for {} across both lots. {why}", names.join(" and ")));
    }
}
