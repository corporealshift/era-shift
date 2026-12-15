//! What a shop sells and what its sign says, by era. Purely for looks: the
//! sim has one kind of shop, and this picks a trade and a name from the
//! lot's number and the building's era, so a shop keeps its name until it
//! is rebuilt. Every name is invented.
//!
//! Sign styles: 0 a painted board hanging from a wooden post (rail era),
//! 1 an enamel board on an iron post (1915-44), 2 neon on a tall pole
//! (1945-69), 3 a backlit plastic pylon (1970-99), 4 a low stone monument
//! sign (2000 on). Later eras lean on chains: the same few names repeat
//! across town where corner shops used to be.

use crate::mesh::Rgba;
use crate::models::Model;

pub const SIGN_STYLES: u8 = 5;
pub const SIGN_COLOURS: u8 = 6;

/// A shop's trade, name and sign.
#[derive(Clone, Debug, PartialEq)]
pub struct ShopSign {
    pub kind: &'static str,
    pub name: String,
    pub style: u8,
    pub colour: u8,
}

fn hash(i: usize, salt: u32) -> u32 {
    let mut h = (i as u32).wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^ (h >> 16)
}

const SURNAMES: [&str; 40] = [
    "Abbott", "Barlow", "Calder", "Dunmore", "Ellison", "Fenwick", "Garrity", "Hollis", "Ingram", "Jessup", "Kessler", "Lindqvist", "Mallory", "Novak", "Okafor", "Pruitt", "Quill", "Rasmussen", "Sorensen", "Thackery", "Ulrich", "Vasquez", "Whitcomb", "Yancey", "Zeller", "Brannigan", "Castellano", "DeWitt", "Esposito", "Fairbanks", "Grünwald", "Halloran", "Iverson", "Kowalski", "Lockhart", "Marchetti", "Nakamura", "Oberlin", "Petrakis", "Rourke",
];

/// (trade, name templates). `{S}` is a surname, `{A}` a word from `WORDS`.
type Trade = (&'static str, &'static [&'static str]);

const RAIL: [Trade; 10] = [
    ("Grocer", &["{S} & Sons Grocers", "{S}'s Grocery", "{S} Provisions"]),
    ("Dry goods", &["{S} Dry Goods", "{S} Mercantile"]),
    ("Butcher", &["{S} Meats", "{S} Butcher"]),
    ("Bakery", &["{S}'s Bakery", "{A} Bakery"]),
    ("Saloon", &["The {A} Saloon", "{S}'s Saloon"]),
    ("Hardware", &["{S} Hardware", "{S} Ironmongers"]),
    ("Druggist", &["{S} Drugs", "{S} Apothecary"]),
    ("Tailor", &["{S} Tailoring", "{S} Outfitters"]),
    ("Milliner", &["Mme {S} Millinery", "{S} Hats"]),
    ("Barber", &["{S}'s Barber Shop", "{S} Tonsorial"]),
];
const RAIL_WORDS: [&str; 6] = ["Golden Eagle", "Railroad", "Lucky Star", "Brass Rail", "Union", "Pioneer"];

const MOTOR: [Trade; 10] = [
    ("Grocery", &["{S}'s Market", "{S} Food Store"]),
    ("Diner", &["{S}'s Diner", "{A} Diner"]),
    ("Drugstore", &["{S} Drug Co.", "{S} Pharmacy"]),
    ("Five and dime", &["{S} 5 & 10", "{A} Variety"]),
    ("Clothier", &["{S} Clothiers", "{S} & Co."]),
    ("Shoes", &["{S} Shoes", "{A} Shoe Store"]),
    ("Hardware", &["{S} Hardware"]),
    ("Barber", &["{S}'s Barber Shop"]),
    ("Cafe", &["{A} Cafe", "{S}'s Lunch"]),
    ("Radio", &["{S} Radio Service", "{A} Radio"]),
];
const MOTOR_WORDS: [&str; 6] = ["Blue Plate", "Bluebird", "Main Street", "Liberty", "Elite", "Rex"];
/// Early chains (five-and-dimes, grocery chains).
const MOTOR_CHAINS: [(&str, &str); 2] = [("Five and dime", "Kemper's 5-10-25"), ("Grocery", "Thrift-Way Grocers")];

const POSTWAR: [Trade; 10] = [
    ("Supermarket", &["{A} Super Market", "{S}'s Supermarket"]),
    ("Diner", &["{A} Diner", "{S}'s Diner"]),
    ("Drive-in", &["{A} Drive-In", "{S}'s Burgers"]),
    ("Appliances", &["{S} TV & Appliance", "{A} Appliance"]),
    ("Records", &["{A} Records", "Spin City Records"]),
    ("Lounge", &["The {A} Lounge", "{A} Cocktails"]),
    ("Donuts", &["{A} Donuts", "{S}'s Donuts"]),
    ("Laundromat", &["{A} Laundromat", "{S}'s Wash-O-Mat"]),
    ("Pharmacy", &["{S} Drug Store", "{S} Pharmacy"]),
    ("Bowling", &["{A} Lanes", "{S} Bowl"]),
];
const POSTWAR_WORDS: [&str; 6] = ["Starlite", "Satellite", "Sunset", "Atomic", "Hilltop", "Tiki"];
const POSTWAR_CHAINS: [(&str, &str); 2] = [("Drive-in", "Top Hat Burgers"), ("Supermarket", "Valley Fair Foods")];

const LATE: [Trade; 8] = [
    ("Pizza", &["{S}'s Pizza", "{A} Pizza"]),
    ("Video rental", &["{A} Video", "Video {A}"]),
    ("Electronics", &["{A} Electronics", "{S} Hi-Fi"]),
    ("Arcade", &["{A} Arcade"]),
    ("Boutique", &["{S} Boutique", "{A} Boutique"]),
    ("Florist", &["{S} Florist", "{A} Flowers"]),
    ("Deli", &["{S}'s Deli"]),
    ("Sporting goods", &["{S} Sports", "{A} Sporting Goods"]),
];
const LATE_WORDS: [&str; 6] = ["Galaxy", "Laser", "Neon Nights", "Rad", "Vertex", "Spectrum"];
const LATE_CHAINS: [(&str, &str); 5] = [
    ("Fast food", "Zippy Burger"),
    ("Pharmacy", "Brightpath Drug"),
    ("Convenience", "Handi-Stop"),
    ("Video rental", "MegaVid"),
    ("Fried chicken", "Cluckers"),
];

const MODERN: [Trade; 8] = [
    ("Coffee", &["{S} Coffee", "{A} Coffee"]),
    ("Sushi", &["{A} Sushi"]),
    ("Taqueria", &["Taqueria {A}"]),
    ("Gym", &["{A} Fitness"]),
    ("Nail salon", &["{A} Nail Bar"]),
    ("Thrift", &["Second Look Thrift", "{A} Thrift"]),
    ("Taproom", &["{A} Taproom", "{S} Brewing"]),
    ("Pet supplies", &["Wag & Whisker", "{A} Pets"]),
];
const MODERN_WORDS: [&str; 6] = ["Harbor", "Juniper", "Copper", "Little Fox", "Ember", "Northside"];
const MODERN_CHAINS: [(&str, &str); 5] = [
    ("Coffee", "Bean Theory"),
    ("Phones", "Pixelton Mobile"),
    ("Pharmacy", "Brightpath Drug"),
    ("Discount store", "DollarDen"),
    ("Sandwiches", "Stacked Subs"),
];

/// The sign style a shop building's era calls for, if it is a shop.
pub fn sign_style(model: Model) -> Option<u8> {
    match model {
        Model::Shop(..) => Some(0),
        Model::Store(..) => Some(1),
        Model::Corner(era, ..) => Some(era.min(1)),
        Model::Diner(_) | Model::DriveIn(_) => Some(2),
        Model::Retail(0, ..) => Some(2),
        Model::Retail(1 | 2, ..) => Some(3),
        Model::Retail(..) => Some(4),
        Model::Proc(spec) if spec.class == crate::models::ProcClass::Shop => Some(match spec.style {
            0 => 0,
            1 => 1,
            2 => 2,
            3 | 4 => 3,
            _ => 4,
        }),
        _ => None,
    }
}

type Era = (&'static [Trade], &'static [&'static str; 6], &'static [(&'static str, &'static str)], u32);

fn era_trades(style: u8) -> Era {
    match style {
        0 => (&RAIL, &RAIL_WORDS, &[], 0),
        1 => (&MOTOR, &MOTOR_WORDS, &MOTOR_CHAINS, 15),
        2 => (&POSTWAR, &POSTWAR_WORDS, &POSTWAR_CHAINS, 25),
        3 => (&LATE, &LATE_WORDS, &LATE_CHAINS, 55),
        _ => (&MODERN, &MODERN_WORDS, &MODERN_CHAINS, 50),
    }
}

/// Just the trade the shop on tile `i` follows in sign style `style` (as
/// `shop_sign` has it), without making up its name.
pub fn trade(i: usize, style: u8) -> &'static str {
    let (trades, _, chains, chain_share) = era_trades(style);
    let salt = 700 + style as u32 * 10;
    if !chains.is_empty() && hash(i, salt) % 100 < chain_share {
        return chains[hash(i, salt + 1) as usize % chains.len()].0;
    }
    trades[hash(i, salt + 2) as usize % trades.len()].0
}

/// The trade, name and sign of the shop on tile `i` drawn as `model`.
pub fn shop_sign(i: usize, model: Model) -> Option<ShopSign> {
    let style = sign_style(model)?;
    let (trades, words, chains, chain_share) = era_trades(style);
    let salt = 700 + style as u32 * 10;
    let colour = (hash(i, salt + 5) % SIGN_COLOURS as u32) as u8;
    if !chains.is_empty() && hash(i, salt) % 100 < chain_share {
        let (kind, name) = chains[hash(i, salt + 1) as usize % chains.len()];
        // A chain's signs all look alike.
        let colour = (hash(name.len(), 9) % SIGN_COLOURS as u32) as u8;
        return Some(ShopSign { kind, name: name.to_string(), style, colour });
    }
    let (kind, templates) = trades[hash(i, salt + 2) as usize % trades.len()];
    let t = templates[hash(i, salt + 3) as usize % templates.len()];
    let name = t.replace("{S}", SURNAMES[hash(i, salt + 4) as usize % SURNAMES.len()]).replace("{A}", words[hash(i, salt + 6) as usize % words.len()]);
    Some(ShopSign { kind, name, style, colour })
}

/// Where the lettering goes on a sign model (facing +Z; its origin at the
/// post's foot, or for styles 0 and 1 where the bracket meets the wall):
/// centre of the face, width and height.
pub fn sign_face(style: u8) -> ([f32; 3], f32, f32) {
    match style {
        // Blade signs on a bracket off the shopfront: origin where the
        // bracket meets the wall, the board out along +X below it.
        0 => ([0.15, -0.095, 0.008], 0.20, 0.09),
        1 => ([0.15, -0.075, 0.010], 0.22, 0.09),
        2 => ([0.0, 0.46, 0.012], 0.36, 0.13),
        3 => ([0.0, 0.47, 0.024], 0.36, 0.14),
        _ => ([0.0, 0.11, 0.017], 0.38, 0.10),
    }
}

/// Board colours by style.
pub fn board_colour(style: u8, colour: u8) -> Rgba {
    const RAILB: [Rgba; 6] = [[0.13, 0.27, 0.18, 1.0], [0.42, 0.12, 0.10, 1.0], [0.08, 0.08, 0.09, 1.0], [0.12, 0.17, 0.32, 1.0], [0.33, 0.22, 0.13, 1.0], [0.82, 0.77, 0.62, 1.0]];
    const MOTORB: [Rgba; 6] = [[0.92, 0.89, 0.80, 1.0], [0.95, 0.95, 0.93, 1.0], [0.70, 0.13, 0.12, 1.0], [0.15, 0.40, 0.25, 1.0], [0.14, 0.25, 0.52, 1.0], [0.93, 0.78, 0.25, 1.0]];
    const NEONB: [Rgba; 6] = [[0.25, 0.70, 0.68, 1.0], [0.93, 0.55, 0.65, 1.0], [0.75, 0.14, 0.14, 1.0], [0.95, 0.94, 0.88, 1.0], [0.96, 0.82, 0.30, 1.0], [0.10, 0.10, 0.12, 1.0]];
    const PYLONB: [Rgba; 6] = [[0.80, 0.12, 0.12, 1.0], [0.12, 0.30, 0.65, 1.0], [0.95, 0.65, 0.10, 1.0], [0.15, 0.50, 0.25, 1.0], [0.45, 0.15, 0.50, 1.0], [0.10, 0.55, 0.60, 1.0]];
    const MONB: [Rgba; 6] = [[0.16, 0.17, 0.18, 1.0], [0.22, 0.30, 0.28, 1.0], [0.30, 0.20, 0.16, 1.0], [0.18, 0.22, 0.30, 1.0], [0.85, 0.84, 0.80, 1.0], [0.40, 0.18, 0.16, 1.0]];
    let c = colour as usize % 6;
    match style {
        0 => RAILB[c],
        1 => MOTORB[c],
        2 => NEONB[c],
        3 => PYLONB[c],
        _ => MONB[c],
    }
}

/// Lettering colour for a board: light on dark, dark on light.
/// Neon tube colours, one for each neon board colour, picked to stand out
/// from it: pink on teal, cyan on pink, amber on red, red on cream, cyan on
/// yellow, green on black.
const NEON_TUBES: [Rgba; 6] = [
    [1.0, 0.35, 0.6, 1.0],
    [0.3, 0.9, 1.0, 1.0],
    [1.0, 0.72, 0.25, 1.0],
    [1.0, 0.25, 0.2, 1.0],
    [0.25, 0.75, 1.0, 1.0],
    [0.4, 1.0, 0.45, 1.0],
];

pub fn ink(style: u8, colour: u8) -> Rgba {
    let b = board_colour(style, colour);
    let light = 0.3 * b[0] + 0.55 * b[1] + 0.15 * b[2] > 0.55;
    match (style, light) {
        (0, false) => [0.93, 0.80, 0.42, 1.0], // gilt
        (2, _) => NEON_TUBES[colour as usize % NEON_TUBES.len()],
        (_, true) => [0.10, 0.10, 0.12, 1.0],
        (_, false) => [0.98, 0.97, 0.94, 1.0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shops_get_names_that_fit_their_era() {
        let mut seen = std::collections::HashSet::new();
        for i in 0..400 {
            let s = shop_sign(i, Model::Shop(0, 1)).unwrap();
            assert_eq!(s.style, 0);
            assert!(!s.name.contains('{') && s.name.chars().count() <= 26, "{}", s.name);
            assert!(RAIL.iter().any(|t| t.0 == s.kind));
            seen.insert(s.kind);
        }
        assert!(seen.len() >= 8, "rail shops should vary: {seen:?}");
        // Chains take over later.
        let chains = (0..400).filter(|&i| LATE_CHAINS.iter().any(|c| c.1 == shop_sign(i, Model::Retail(2, 0, 1)).unwrap().name)).count();
        assert!(chains > 150 && chains < 300, "{chains}");
        assert!(shop_sign(3, Model::Detached(0, 1)).is_none());
        for st in 0..SIGN_STYLES {
            for i in 0..200 {
                let m = [Model::Shop(0, 1), Model::Store(0, 1), Model::Retail(0, 0, 1), Model::Retail(2, 0, 1), Model::Retail(3, 0, 1)][st as usize];
                let s = shop_sign(i, m).unwrap();
                assert!(s.name.chars().count() <= 26, "{}", s.name);
            }
        }
    }
}


/// Styles hung on a bracket off the shopfront (the rest stand on a post).
pub fn wall_mounted(style: u8) -> bool {
    style <= 1
}

/// Trade signs hung under the board, or (the barber's pole) on the wall,
/// for the early shops: which emblem a trade gets.
pub const EMBLEMS: u8 = 8;
pub fn emblem(kind: &str) -> Option<u8> {
    Some(match kind {
        "Barber" => 0,
        "Shoes" => 1,
        "Druggist" | "Drugstore" => 2,
        "Bakery" => 3,
        "Hardware" => 4,
        "Saloon" => 5,
        "Milliner" | "Tailor" | "Clothier" => 6,
        "Cafe" | "Diner" => 7,
        _ => return None,
    })
}

/// Where a shop's front wall stands at the sign's corner (x from 0.28 to
/// 0.46, above any awning), and how high the wall goes there: (z, top).
pub fn shopfront(model: Model) -> (f32, f32) {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<Model, (f32, f32)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(v) = cache.lock().unwrap().get(&model) {
        return *v;
    }
    let mesh = model.build();
    let side = |p: &[f32; 3]| p[0] > 0.28 && p[0] < 0.46;
    let top = mesh.positions.iter().filter(|p| side(p)).map(|p| p[1]).fold(0.0f32, f32::max);
    let band = |lo: f32| mesh.positions.iter().filter(|p| side(p) && p[1] >= lo && p[1] <= (top - 0.02).max(lo)).map(|p| p[2]).fold(f32::MIN, f32::max);
    let mut z = band(0.30);
    if z == f32::MIN {
        z = band(0.12);
    }
    let v = (if z == f32::MIN { 0.40 } else { z.min(0.47) }, top);
    cache.lock().unwrap().insert(model, v);
    v
}
