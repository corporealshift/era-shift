//! Land: the town owns parcels of the valley and buys adjoining ones to
//! grow. Each purchase costs more than the last; each era lets the town buy
//! a few more, and the last era has no cap.

use crate::*;

/// Parcel side in tiles, and parcels across the map.
pub const PARCEL: usize = 16;
pub const PW: usize = W / PARCEL;
pub const PH: usize = H / PARCEL;

/// The first purchase, and how much dearer each one after it is.
pub const LAND_BASE_COST: f64 = 1_500.0;
pub const LAND_COST_GROWTH: f64 = 1.3;

/// Parcels the town may have bought by the end of each era (None: no cap).
pub fn purchase_cap(era: Era) -> Option<u32> {
    match era {
        Era::Rail => Some(3),
        Era::Motor => Some(6),
        Era::Postwar => Some(9),
        Era::Modern => Some(12),
        Era::Edge => Some(15),
        Era::Return => None,
    }
}

/// The parcel a tile is in.
pub fn parcel_of(i: usize) -> usize {
    (i / W / PARCEL) * PW + (i % W) / PARCEL
}

/// The tiles of a parcel.
pub fn parcel_tiles(p: usize) -> impl Iterator<Item = usize> {
    let (px, py) = (p % PW, p / PW);
    (0..PARCEL).flat_map(move |dy| (0..PARCEL).map(move |dx| idx(px * PARCEL + dx, py * PARCEL + dy)))
}

/// Everything owned (old saves, the classic map).
pub fn all_owned() -> Vec<bool> {
    vec![true; PW * PH]
}

impl World {
    /// Does the town own this tile?
    pub fn owns(&self, i: usize) -> bool {
        self.owned.get(parcel_of(i)).copied().unwrap_or(true)
    }

    /// Own only the middle of the map (a new game).
    pub fn own_middle(&mut self) {
        self.owned = vec![false; PW * PH];
        for py in PH / 2 - 1..=PH / 2 {
            for px in PW / 2 - 1..=PW / 2 {
                self.owned[py * PW + px] = true;
            }
        }
    }

    /// Own the parcels with anything the town built on them, and the rest
    /// of the middle (the demo town).
    pub fn own_built(&mut self) {
        self.own_middle();
        for i in 0..N {
            let t = &self.tiles[i];
            if matches!(t.kind, Kind::Lot(_) | Kind::Service(_) | Kind::Annex(_) | Kind::Depot | Kind::Parking) || (t.kind.is_road() && t.paved > 0) {
                self.owned[parcel_of(i)] = true;
            }
        }
    }

    /// What the next parcel costs.
    pub fn land_cost(&self) -> f64 {
        LAND_BASE_COST * LAND_COST_GROWTH.powi(self.land_bought as i32)
    }

    /// Why parcel `p` can't be bought now, if it can't.
    pub fn land_refused(&self, p: usize) -> Option<String> {
        if self.owned.get(p).copied().unwrap_or(true) {
            return Some("The town already owns this land".into());
        }
        let (px, py) = (p % PW, p / PW);
        let next_to = [(0i32, -1i32), (0, 1), (-1, 0), (1, 0)].iter().any(|(dx, dy)| {
            let (x, y) = (px as i32 + dx, py as i32 + dy);
            x >= 0 && y >= 0 && (x as usize) < PW && (y as usize) < PH && self.owned[y as usize * PW + x as usize]
        });
        if !next_to {
            return Some("The town can only buy land next to its own".into());
        }
        if let Some(cap) = purchase_cap(self.era())
            && self.land_bought >= cap
        {
            let next = match self.era() {
                Era::Rail => SHIFT_YEAR,
                Era::Motor => POSTWAR_YEAR,
                Era::Postwar => MODERN_YEAR,
                Era::Modern => EDGE_YEAR,
                _ => RETURN_YEAR,
            };
            return Some(format!("The county allows no more annexations until {next}"));
        }
        None
    }

    /// How many more parcels this era allows (None: no cap).
    pub fn land_left(&self) -> Option<u32> {
        purchase_cap(self.era()).map(|c| c.saturating_sub(self.land_bought))
    }
}
