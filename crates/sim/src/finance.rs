//! The town's books: what comes in and goes out each month, by line.
//!
//! Era Shift's main tension is keeping up with the times without going
//! broke, so the player needs to see where the money goes, where it's
//! heading, and what they can do about it.

use crate::*;

/// One month's accounts, by line. `income()` and `expenses()` total them.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Ledger {
    /// Property tax on homes.
    pub homes: f64,
    /// Property tax on mills, shops and farms.
    pub business: f64,
    /// Produce sold in town and shipped by rail.
    pub produce: f64,
    /// Streetcar fares.
    pub fares: f64,
    /// Steel works, rail yard, asylum, fair.
    pub enterprise: f64,
    /// Federal relief.
    pub grants: f64,
    /// Streets, bridges, decks and levees.
    pub streets: f64,
    /// Rail track, crossings and depots.
    pub railway: f64,
    /// Streetcar lines.
    pub tramways: f64,
    /// Police, fire, schools, the waterworks and the rest.
    pub services: f64,
    /// Lighting, sanitation, the town hall: per resident.
    pub municipal: f64,
}

impl Ledger {
    pub fn income(&self) -> f64 {
        self.homes + self.business + self.produce + self.fares + self.enterprise + self.grants
    }
    pub fn expenses(&self) -> f64 {
        self.streets + self.railway + self.tramways + self.services + self.municipal
    }
    /// The lines with a name each, income positive and spending negative,
    /// leaving out the empty ones.
    pub fn lines(&self) -> Vec<(&'static str, f64)> {
        [
            ("Home taxes", self.homes),
            ("Business taxes", self.business),
            ("Produce", self.produce),
            ("Fares", self.fares),
            ("Enterprises", self.enterprise),
            ("Grants", self.grants),
            ("Streets", -self.streets),
            ("Railway", -self.railway),
            ("Tramways", -self.tramways),
            ("Services", -self.services),
            ("Town hall", -self.municipal),
        ]
        .into_iter()
        .filter(|(_, v)| v.abs() >= 0.5)
        .collect()
    }
}

/// Running the town: lighting, sanitation, the town hall, per resident.
pub const MUNICIPAL_PER_RESIDENT: f64 = 0.05;

impl World {
    /// This month's books (without paying them).
    pub fn ledger(&self) -> Ledger {
        let wages = 0.4 + 0.6 * self.economy() as f64;
        let rate = (self.tax_pct() / BASE_TAX_PCT) as f64;
        let mut l = Ledger { produce: self.food_income, ..Ledger::default() };
        l.streets += self.deck_upkeep();
        l.services += self.water_upkeep_extra();
        for t in &self.tiles {
            if let Some(b) = &t.building {
                match b.kind.zone() {
                    Zone::Res => l.homes += b.occ as f64 * 0.24 * (0.5 + t.desir as f64) * (0.9 + 0.1 * b.level as f64) * wages * rate,
                    _ => l.business += b.occ as f64 * 0.15 * (0.9 + 0.1 * b.level as f64) * rate,
                }
            }
            if !self.franchise {
                l.fares += t.riders as f64 * 0.01; // per rider per tile
            }
            if let Kind::Service(sk) = t.kind {
                l.enterprise += sk.income(t.staff, self.fair_until.is_some());
            }
            match t.kind {
                Kind::Road => {
                    l.streets += if t.wide { 1.5 } else { modern::ROAD_UPKEEP[t.paved.min(2) as usize] };
                }
                Kind::Rail => l.railway += 1.0,
                Kind::Crossing => l.railway += 1.2,
                Kind::Depot => l.railway += 20.0,
                Kind::Parking => l.streets += 0.5,
                Kind::Empty | Kind::Verge if t.levee => l.streets += 0.3,
                Kind::Service(s) => {
                    // Modern equipment costs more to run.
                    l.services += if modern::modernises(s) { s.upkeep() * modern::TECH_UPKEEP[t.tech.min(2) as usize] } else { s.upkeep() };
                }
                _ => {}
            }
            if t.streetcar && !self.franchise {
                l.tramways += 1.5;
            }
        }
        if self.relief_until.is_some_and(|m| self.month < m) {
            l.grants += RELIEF_GRANT;
        }
        l.municipal = MUNICIPAL_PER_RESIDENT * self.population() as f64;
        l
    }

    pub(crate) fn budget(&mut self, st: &mut Stats) {
        let l = self.ledger();
        let (inc, exp) = (l.income(), l.expenses());
        self.money += inc - exp;
        st.income = inc;
        st.expenses = exp;
        st.service_upkeep = l.services - self.water_upkeep_extra();
        self.ledger = l;
    }
}
