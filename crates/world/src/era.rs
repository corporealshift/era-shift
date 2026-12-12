//! The times, as the tile game has them: the economy, how fast a town
//! grows, cars and trucks, prosperity, by the (fractional) year.

pub const CRASH_YEAR: f32 = 1929.75;
pub const SHIFT_YEAR: i32 = 1915;
pub const POSTWAR_YEAR: i32 = 1945;
pub const MODERN_YEAR: i32 = 1970;
pub const EDGE_YEAR: i32 = 1985;
pub const RETURN_YEAR: i32 = 2000;

/// The era's name in week w (from January 1885).
pub fn era_name_at(w: u32) -> &'static str {
    let start = crate::game::START_YEAR;
    let year_f = start as f32 + w as f32 / crate::calendar::WEEKS as f32;
    let year = start + (w / crate::calendar::WEEKS) as i32;
    if year_f >= 2008.0 && year < 2011 {
        "GREAT RECESSION"
    } else if year >= RETURN_YEAR {
        "RETURN TO TOWN"
    } else if year >= EDGE_YEAR {
        "EDGE CITY"
    } else if year >= MODERN_YEAR {
        "MODERN CITY"
    } else if year >= POSTWAR_YEAR {
        "POSTWAR BOOM"
    } else if year >= 1940 {
        "WAR YEARS"
    } else if year_f >= CRASH_YEAR {
        "DEPRESSION"
    } else if year >= SHIFT_YEAR {
        "MOTOR AGE"
    } else {
        "RAIL ERA"
    }
}

pub fn economy(y: f32) -> f32 {
    if y < CRASH_YEAR {
        1.0
    } else if y < 1933.0 {
        1.0 - 0.38 * (y - CRASH_YEAR) / (1933.0 - CRASH_YEAR)
    } else if y < POSTWAR_YEAR as f32 {
        (0.62 + 0.3 * (y - 1933.0) / 7.0).min(0.92)
    } else if y < MODERN_YEAR as f32 {
        (0.92 + 0.2 * (y - POSTWAR_YEAR as f32) / 3.0).min(1.12)
    } else if y < EDGE_YEAR as f32 {
        (1.12 - 0.15 * (y - MODERN_YEAR as f32) / 5.0).max(0.97)
    } else if y < 2008.0 {
        (0.97 + 0.11 * (y - EDGE_YEAR as f32) / 8.0).min(1.08)
    } else if y < 2010.0 {
        1.08 - 0.16 * (y - 2008.0) / 2.0
    } else {
        (0.92 + 0.12 * (y - 2010.0) / 5.0).min(1.04)
    }
}

pub fn town_growth_rate(y: f32) -> f32 {
    if y < SHIFT_YEAR as f32 {
        0.02
    } else if y < CRASH_YEAR {
        0.018
    } else if y < POSTWAR_YEAR as f32 {
        0.006
    } else if y < 1965.0 {
        0.035
    } else if y < EDGE_YEAR as f32 {
        0.018
    } else if y < 2008.0 {
        0.022
    } else {
        0.014
    }
}

pub fn baby_boom(y: f32) -> f32 {
    let y = y - (POSTWAR_YEAR + 1) as f32;
    if y < 0.0 { 0.0 } else { 5.0 * (1.0 - y / 19.0).max(0.0) }
}

pub fn car_share(y: f32) -> f32 {
    let early = ((y - SHIFT_YEAR as f32) / 15.0).clamp(0.0, 1.0) * 0.7;
    early + ((y - POSTWAR_YEAR as f32) / 15.0).clamp(0.0, 1.0) * 0.22
}

pub fn truck_share(y: f32) -> f32 {
    ((y - SHIFT_YEAR as f32) / 14.0).clamp(0.0, 1.0) * 0.85
}

pub fn prosperity(y: f32) -> f32 {
    let p = POSTWAR_YEAR as f32;
    if y < p {
        1.0
    } else if y < 1970.0 {
        1.0 + 0.02 * (y - p)
    } else if y < 2000.0 {
        1.5 + 0.01 * (y - 1970.0)
    } else {
        (1.8 + 0.0075 * (y - 2000.0)).min(2.0)
    }
}
