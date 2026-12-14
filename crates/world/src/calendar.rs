//! The calendar. A tick is half a month, 24 to a year. It was a month,
//! then a week (Kyle, issue #3: "the eras progress too fast ... switching
//! it so each tick is a week instead of a month"); weeks proved too slow
//! and paid too much (Kyle: "I think I was starting to see "infinite
//! money" start to happen too ... maybe it just needs to be a bimonthly
//! instead of weekly? that way it is slower but not soooo much slower"),
//! so it is twice a month. The code still calls a tick a week (`week`,
//! `WEEKS`, `weeks_in`, `age_weeks`): those names are the save format's.
//!
//! What was paid, grown, worn or waited each month is the same each
//! tick: a building's growth, the odds of a fire, the six ticks an offer
//! stays open. Money is paid at half a month a tick (`WEEK_PAY`), so a
//! year pays twelve months' worth, as it did when a tick was a month.
//! What keeps to the calendar takes 24 ticks a year instead of 12: the
//! eras and their news, the seasons, the year's books, a building's
//! fifty years to be historic, and the events that last part of an era
//! (the relief programme's three years).

use crate::game::START_YEAR;

/// Ticks in a year: two a month.
pub const WEEKS: u32 = 24;

/// Ticks in a month.
pub const TICKS_A_MONTH: u32 = WEEKS / 12;

/// A tick's money, as a share of a month's: half a month's taxes, upkeep,
/// sales, grants and interest, so a year pays what it did when a tick was
/// a month. (When a tick was a week it paid this too, 26 months' worth a
/// year.) The rates are still reckoned a month; the books pay them at
/// this share, and the cards show them a month.
pub const WEEK_PAY: f64 = 0.5;

/// A rate reckoned a month, as a tick pays it.
pub fn weekly(x: f64) -> f64 {
    x * WEEK_PAY
}

/// What a tick's money, or anything else counted a tick, comes to in a
/// month (for what the player reads).
pub fn a_month(x: f64) -> f64 {
    x * TICKS_A_MONTH as f64
}

/// So many ticks, for the player: "half a month", "a month", "6 months",
/// "2½ months".
pub fn months_text(ticks: u32) -> String {
    let (m, half) = (ticks / TICKS_A_MONTH, !ticks.is_multiple_of(TICKS_A_MONTH));
    match (m, half) {
        (0, false) => "no time".into(),
        (0, true) => "half a month".into(),
        (1, false) => "a month".into(),
        (1, true) => "a month and a half".into(),
        (m, false) => format!("{m} months"),
        (m, true) => format!("{m}½ months"),
    }
}

/// A change reckoned a month, as a tick makes it: a building's wear
/// keeps to the calendar, so an empty house takes years to fall in.
pub fn per_week(x: f32) -> f32 {
    x * 12.0 / WEEKS as f32
}

/// Weeks in so many months of the calendar.
pub const fn weeks_in(months: u32) -> u32 {
    months * WEEKS / 12
}

/// The month of the year (0 = January) that week w falls in.
pub fn month_of(w: u32) -> u32 {
    (w % WEEKS) * 12 / WEEKS
}

/// Calendar months since January of `START_YEAR` at week w.
pub fn months(w: u32) -> u32 {
    w / WEEKS * 12 + month_of(w)
}

/// The tick month m (counted from January of `START_YEAR`) begins,
/// January's the first of the year.
pub const fn week_of_month(m: u32) -> u32 {
    m / 12 * WEEKS + ((m % 12) * WEEKS).div_ceil(12)
}

/// Whether week w is the first of its month.
pub fn month_begins(w: u32) -> bool {
    w == week_of_month(months(w))
}

/// The day of the month tick w begins on: the 1st or the 16th.
pub fn day_of(w: u32) -> u32 {
    1 + 15 * (w - week_of_month(months(w)))
}

/// The week a (fractional) year falls in: the tick a dated event happens.
pub fn week_at(year: f32) -> u32 {
    ((year - START_YEAR as f32) * WEEKS as f32).round().max(0.0) as u32
}

/// The season: the month of the year with its fraction (0..12).
pub fn season(w: u32) -> f32 {
    (w % WEEKS) as f32 * 12.0 / WEEKS as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ticks_make_months_and_years() {
        // Every month begins once a year, in order, with two ticks.
        let starts: Vec<u32> = (0..WEEKS).filter(|&w| month_begins(w)).collect();
        assert_eq!(starts.len(), 12);
        for (k, &w) in starts.iter().enumerate() {
            assert_eq!(month_of(w), k as u32);
            let next = starts.get(k + 1).copied().unwrap_or(WEEKS);
            assert_eq!(next - w, 2, "month {k}");
        }
        assert_eq!(starts.iter().map(|&w| day_of(w)).max(), Some(1));
        assert_eq!((day_of(1), month_of(1)), (16, 0), "the 16th of January");
        // A year pays twelve months' worth.
        assert!((weekly(1.0) * WEEKS as f64 - 12.0).abs() < 1e-9);
        assert_eq!((months_text(1), months_text(2), months_text(12), months_text(5)), ("half a month".into(), "a month".into(), "6 months".into(), "2½ months".into()));
        // Months (as old saves count them) land on the week their month begins.
        for m in 0..400 {
            assert_eq!(months(week_of_month(m)), m);
            assert!(month_begins(week_of_month(m)));
        }
        assert_eq!(week_at(1929.75), 44 * WEEKS + 18);
        assert_eq!(month_of(week_at(1929.75)), 9, "the crash falls in October");
        assert!(season(WEEKS - 1) < 12.0 && season(WEEKS) == 0.0);
    }
}
