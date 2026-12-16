//! The overlays: their keys, names and legends, and the heat colours (the
//! values come from `freeoverlay`).

use crate::mesh::{Rgba, mix};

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
    /// Electric power: lit, browned out, dark.
    Power,
    /// Buildings missing a needed service (power, water, road, workers).
    Needs,
    /// How much of the height builders want the water, ladders, roads,
    /// lines and parking around can serve.
    Height,
}

impl Overlay {
    /// (overlay, key letter, label) in toolbar order.
    /// A blank key means the overlay has a button but no key.
    pub const LIST: [(Overlay, char, &'static str); 21] = [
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
        (Overlay::Power, ' ', "Power"),
        (Overlay::Needs, ' ', "Needs"),
        (Overlay::Height, ' ', "Tall buildings"),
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
            Overlay::Power => "green = powered, yellow = brownouts, red = no power",
            Overlay::Needs => "red = missing a needed service (power, water, road, workers), green = needs met",
            Overlay::Height => "where builders want to go past 6 floors: green = as high as they like, red = held to 6 by water pressure, fire ladders, roads and lines, or parking (Info on a plot says which)",
            _ => "red = low, green = high",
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
