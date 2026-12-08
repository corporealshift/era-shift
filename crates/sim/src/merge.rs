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
//! - Towers and office buildings stand on a block of two by two lots
//!   (`wide == BLOCK`), or where the town is zoned one lot deep, on two
//!   lots side by side along the street: a tall building on one lot beside
//!   a house looked like a chimney. They go up only where the land can be
//!   had, buying out what stands there, and towers left on one lot from
//!   older towns spread as they can. Each holds what a one-lot tower did
//!   per lot, so the town's homes and jobs stay about where they were.
//!
//! The building stands on its anchor lot (the west or north one, the
//! north-west one of a block), whose `Building::wide` says where the other
//! lots are; their `Tile::joined` names the anchor. `fix_joins` keeps the two in step whatever happens to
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

/// `Building::wide` for a block of two by two lots.
pub const BLOCK: u8 = 3;
/// Lots in an office building's footprint, on average, for the town's
/// sums of how many offices it needs.
pub const BIG_CAP: f32 = 2.5;
/// Kinds that stand on a block of lots.
pub fn big(k: BKind) -> bool {
    matches!(k, BKind::Tower | BKind::Office)
}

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
    /// The other lots a building anchored at i covers.
    pub fn partners(&self, i: usize) -> Vec<usize> {
        let (x, y) = (i % W, i / W);
        match self.wide {
            1 if x + 1 < W => vec![i + 1],
            2 if y + 1 < H => vec![i + W],
            BLOCK if x + 1 < W && y + 1 < H => vec![i + 1, i + W, i + W + 1],
            _ => Vec::new(),
        }
    }

    /// The other lot of a building merged across two lots.
    pub fn partner(&self, i: usize) -> Option<usize> {
        if self.wide == BLOCK { None } else { self.partners(i).first().copied() }
    }

    /// Whether it stands on a block of four lots.
    pub fn block(&self) -> bool {
        self.wide == BLOCK
    }

    /// How many lots it stands on.
    pub fn lots(&self) -> u16 {
        match self.wide {
            0 => 1,
            BLOCK => 4,
            _ => 2,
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
                    && self.tiles[a].building.as_ref().is_some_and(|b| b.partners(a).contains(&i));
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
            let ps = b.partners(i);
            let linked = !ps.is_empty() && ps.iter().all(|&p| self.tiles[p].joined == Some(i as u16));
            if linked && matches!(self.tiles[i].kind, Kind::Lot(_)) {
                continue;
            }
            // Part of its land is gone: it's a one-lot building again.
            for p in ps {
                if self.tiles[p].joined == Some(i as u16) {
                    self.tiles[p].joined = None;
                }
            }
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

impl World {
    /// Land for a tower or office at lot i: the anchor and `wide` of the
    /// cheapest block of two by two lots that holds i, else of two lots
    /// side by side on the same street. Every lot zoned `zone`, none part
    /// of another merged building, nothing on them that's tall or burning
    /// (what stands there is bought out), and on a street.
    pub fn big_site(&self, i: usize, zone: Zone) -> Option<(usize, u8)> {
        let (x, y) = (i % W, i / W);
        let lot_ok = |j: usize, cost: &mut u32| -> bool {
            let t = &self.tiles[j];
            if t.kind != Kind::Lot(zone) || t.joined.is_some() || t.burn > 0 || !t.connected {
                return false;
            }
            match &t.building {
                None => true,
                Some(_) if j == i => true,
                Some(b) => {
                    *cost += 10 + b.occ as u32;
                    b.wide == 0 && !big(b.kind) && b.fire == 0
                }
            }
        };
        let mut best: Option<(u32, usize, u8)> = None;
        let consider = |cost: u32, a: usize, wide: u8, best: &mut Option<(u32, usize, u8)>| {
            if best.is_none_or(|(c, _, _)| cost < c) {
                *best = Some((cost, a, wide));
            }
        };
        for (ax, ay) in [(x.wrapping_sub(1), y.wrapping_sub(1)), (x, y.wrapping_sub(1)), (x.wrapping_sub(1), y), (x, y)] {
            if ax + 1 >= W || ay + 1 >= H {
                continue;
            }
            let a = idx(ax, ay);
            let lots = [a, a + 1, a + W, a + W + 1];
            let mut cost = 0u32;
            if lots.iter().all(|&j| lot_ok(j, &mut cost)) && lots.iter().any(|&j| self.frontage(j).next().is_some()) {
                consider(cost, a, BLOCK, &mut best);
            }
        }
        if let Some((_, a, w)) = best {
            return Some((a, w));
        }
        for (a, b, wide) in [(i.wrapping_sub(1), i, 1u8), (i, i + 1, 1), (i.wrapping_sub(W), i, 2), (i, i + W, 2)] {
            if a >= N || b >= N || (wide == 1 && (a % W + 1 >= W || a / W != b / W)) {
                continue;
            }
            let mut cost = 0u32;
            if lot_ok(a, &mut cost) && lot_ok(b, &mut cost) && self.shared_front(a, b).is_some() {
                consider(cost, a, wide, &mut best);
            }
        }
        best.map(|(_, a, w)| (a, w))
    }

    /// Put up a tower or office on land holding lot i (see `big_site`),
    /// buying out what stands there; false (and nothing changed) if there's
    /// none to be had. Residents of homes it replaces move in if there's room, else go
    /// looking; a building of the same kind on lot i keeps its level.
    pub fn build_block(&mut self, i: usize, kind: BKind) -> bool {
        let Some(zone) = self.tiles[i].zone() else { return false };
        let Some((a, wide)) = self.big_site(i, zone) else { return false };
        let mut nb = Building::new(kind);
        nb.style = self.style_now();
        nb.wide = wide;
        let mut residents = 0u16;
        let mut lots = vec![a];
        lots.extend(nb.partners(a));
        for j in lots {
            if let Some(old) = self.tiles[j].building.take() {
                if old.kind == kind {
                    nb.level = nb.level.max(old.level);
                    nb.age_months = old.age_months;
                    nb.style = old.style;
                }
                if old.kind.zone() == Zone::Res && !old.abandoned {
                    residents += old.occ;
                }
                if old.kind.zone() != Zone::Res && old.kind == kind {
                    nb.occ = nb.occ.saturating_add(old.occ);
                }
            }
            let t = &mut self.tiles[j];
            t.employed = 0;
            t.eff_jobs = 0;
            t.car_commuters = 0;
            if j != a {
                t.joined = Some(a as u16);
            }
        }
        nb.cap = nb.level_cap();
        if kind.zone() == Zone::Res {
            nb.occ = residents.min(nb.cap);
            // Room it has beyond who moved in is taken off the waiting list;
            // anyone it hadn't room for goes looking.
            self.housing_demand = (self.housing_demand - (nb.cap - nb.occ) as f32 + residents.saturating_sub(nb.occ) as f32).max(0.0);
        } else {
            nb.occ = nb.occ.min(nb.cap);
        }
        self.tiles[a].building = Some(nb);
        true
    }

    /// Monthly: towers and offices still on one lot (from older towns)
    /// spread onto a block when they can.
    pub(crate) fn spread_blocks(&mut self) {
        let mut n = 0;
        for i in 0..N {
            if n >= MERGE_MAX {
                break;
            }
            let Some(b) = &self.tiles[i].building else { continue };
            if !big(b.kind) || b.wide != 0 || b.abandoned || b.fire > 0 || b.ruin {
                continue;
            }
            let kind = b.kind;
            if self.rand() > MERGE_P * 2.0 {
                continue;
            }
            if self.build_block(i, kind) {
                n += 1;
            }
        }
        if n > 0 {
            self.merged_total += n;
            self.say(&format!(
                "{} on one lot {} bought out the lots beside {} and rebuilt across a block of four.",
                if n == 1 { "A tower" } else { "Towers" },
                if n == 1 { "has" } else { "have" },
                if n == 1 { "it" } else { "them" }
            ));
        }
    }
}
