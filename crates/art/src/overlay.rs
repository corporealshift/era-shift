//! Overlay values shared by every front end.

use crate::mesh::{Rgba, mix};
use era_sim::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Overlay {
    None,
    Access,
    Condition,
    Desirability,
    Occupancy,
    Traffic,
    Crime,
    Pollution,
    Police,
    FireDanger,
    School,
    Water,
    /// What the land is worth to build on.
    LandValue,
    /// Roads and public buildings waiting for repairs.
    Wear,
    /// How well served each lot is, across the services the town can have.
    Coverage,
    FireCover,
    Health,
    Parks,
    /// Sewered lots, the sewers, and sewage in the water.
    Sewage,
}

impl Overlay {
    /// (overlay, key letter, label) in toolbar order.
    /// A blank key means the overlay has a button but no key.
    pub const LIST: [(Overlay, char, &'static str); 18] = [
        (Overlay::Access, 'Q', "Access"),
        (Overlay::Condition, 'W', "Condition"),
        (Overlay::Desirability, 'E', "Desirability"),
        (Overlay::Occupancy, 'R', "Occupancy"),
        (Overlay::Traffic, 'T', "Traffic"),
        (Overlay::Crime, 'Y', "Crime"),
        (Overlay::Pollution, 'U', "Pollution"),
        (Overlay::Police, 'I', "Police"),
        (Overlay::FireDanger, 'O', "Fire danger"),
        (Overlay::School, 'P', "Schools"),
        (Overlay::Water, 'A', "Water"),
        (Overlay::LandValue, 'S', "Land value"),
        (Overlay::Wear, 'D', "Wear"),
        (Overlay::Coverage, ' ', "All services"),
        (Overlay::FireCover, ' ', "Fire cover"),
        (Overlay::Health, ' ', "Hospitals"),
        (Overlay::Parks, ' ', "Parks"),
        (Overlay::Sewage, ' ', "Sewers"),
    ];

    pub fn from_index(i: i32) -> Overlay {
        if i < 0 {
            Overlay::None
        } else {
            Self::LIST
                .get(i as usize)
                .map(|o| o.0)
                .unwrap_or(Overlay::None)
        }
    }

    pub fn legend(self) -> &'static str {
        match self {
            Overlay::None => "",
            Overlay::Traffic => "red = jammed roads",
            Overlay::Crime | Overlay::Pollution => "red = high",
            Overlay::FireDanger => "red = likely to burn",
            Overlay::Police | Overlay::School | Overlay::FireCover | Overlay::Health | Overlay::Parks => "red = no coverage",
            Overlay::Sewage => "green = on the sewers; red = privies, or sewage in the water",
            Overlay::Coverage => "average cover from the services the town can build now; red = little",
            Overlay::LandValue => "green = valuable land (by the depot, the tram, a busy town)",
            Overlay::Wear => "red = worn out (slow, jammed, half the service), green = in good repair",
            Overlay::Water => "green = safe piped water, red = wells (worst if fouled)",
            _ => "red = low, green = high",
        }
    }
}

/// Value of an overlay on tile `i`, 0 = bad (red) .. 1 = good (green).
/// `None` means the overlay says nothing about this tile.
pub fn value(w: &World, i: usize, o: Overlay) -> Option<f32> {
    let t = &w.tiles[i];
    let b = t.building.as_ref();
    match o {
        Overlay::None => None,
        Overlay::Traffic => t
            .kind
            .is_road()
            .then(|| 1.0 - ((t.congestion_factor() - 1.0) / 2.0).clamp(0.0, 1.0)),
        Overlay::Access => t.zone().map(|_| t.access),
        Overlay::Desirability => t.zone().map(|_| t.desir),
        Overlay::Condition => b.map(|b| if b.abandoned { 0.0 } else { b.condition }),
        Overlay::Occupancy => b.map(|b| b.occ as f32 / b.cap.max(1) as f32),
        Overlay::Crime => t.zone().map(|_| 1.0 - (t.crime * 2.0).min(1.0)),
        Overlay::Pollution => Some(1.0 - (t.pollution * 1.5).min(1.0)),
        Overlay::Police => t.zone().map(|_| t.police),
        Overlay::School => t.zone().map(|_| t.school),
        Overlay::FireCover => t.zone().map(|_| t.fire_cov),
        Overlay::Health => t.zone().map(|_| t.health),
        Overlay::Parks => t.zone().map(|_| t.park.min(1.0)),
        Overlay::Sewage => {
            if t.building.is_some() {
                Some(if t.sewered { 1.0 } else { 0.0 })
            } else if t.kind.is_road() {
                t.sewer.then_some(0.8)
            } else if t.kind == Kind::Water && !w.bodies.1.is_empty() {
                let s = w.sewage_at(i);
                (s > 10.0).then(|| 1.0 - (s / sewers::SEWAGE_FOUL).min(1.0))
            } else {
                None
            }
        }
        Overlay::LandValue => t.zone().map(|_| (t.land_value / 1.0).clamp(0.0, 1.0)),
        Overlay::Wear => {
            if t.kind.is_road() || matches!(t.kind, Kind::Service(_) | Kind::Annex(_)) {
                Some(1.0 - w.tiles[w.anchor(i)].wear.clamp(0.0, 1.0))
            } else {
                None
            }
        }
        Overlay::Coverage => t.zone().map(|_| {
            let have = |s: SKind| w.tool_locked(Tool::Service(s)).is_none();
            let mut v = vec![t.police];
            if have(SKind::Fire) {
                v.push(t.fire_cov);
            }
            if have(SKind::School) {
                v.push(t.school);
            }
            if have(SKind::Hospital) {
                v.push(t.health);
            }
            v.iter().sum::<f32>() / v.len() as f32
        }),
        Overlay::Water => {
            if t.zone().is_some() {
                Some((1.0 - w.water_risk(i)).clamp(0.0, 1.0) * 0.8 + 0.2 * t.water.min(1.0) - if t.fouled > 0 { 0.2 } else { 0.0 })
            } else if t.kind.is_road() && t.water > 0.0 {
                Some(0.5 + 0.5 * t.water_q)
            } else {
                None
            }
        }
        Overlay::FireDanger => {
            b.map(|_| 1.0 - (w.fire_risk(i) * (1.0 - 0.9 * t.fire_cov) * 25.0).min(1.0))
        }
    }
}

/// Red (bad) -> yellow -> green (good).
pub fn heat(v: f32) -> Rgba {
    let v = v.clamp(0.0, 1.0);
    let red = [0.80, 0.15, 0.12, 1.0];
    let yellow = [0.95, 0.80, 0.20, 1.0];
    let green = [0.20, 0.70, 0.25, 1.0];
    if v < 0.5 {
        mix(red, yellow, v * 2.0)
    } else {
        mix(yellow, green, (v - 0.5) * 2.0)
    }
}
