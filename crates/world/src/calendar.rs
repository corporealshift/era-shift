//! The calendar. A tick is a week (Kyle, issue #3: "the "tick" pacing of
//! the game is good but the eras progress too fast. to resolve that I was
//! thinking of switching it so each tick is a week instead of a month. the
//! $ you earn should stay the same but be per week instead of per month,
//! etc. that should make it so the eras last longer").
//!
//! So what was paid, grown, worn or waited each month is the same each
//! week: taxes and upkeep, a building's growth and age, the odds of a fire,
//! the six ticks an offer stays open. What keeps to the calendar takes 52
//! ticks a year instead of 12: the eras and their news, the seasons, the
//! year's books, a building's fifty years to be historic, and the events
//! that last part of an era (the relief programme's three years).

use crate::game::START_YEAR;

/// Ticks in a year.
pub const WEEKS: u32 = 52;

/// A week's money, as a share of what a month's was: a week pays half a
/// month's taxes, upkeep, sales, grants and interest (issue #3, option 3),
/// so each era, 4.3 times as many ticks, earns about twice what it did,
/// and saving up takes about twice as long. Prices to build and buy are as
/// they were. The rates are still reckoned a month; the books, and what
/// the cards say, pay them at this share.
pub const WEEK_PAY: f64 = 0.5;

/// A rate reckoned a month, as a week pays it.
pub fn weekly(x: f64) -> f64 {
    x * WEEK_PAY
}

/// A change reckoned a month, as a week makes it: a building's wear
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

/// The week month m (counted from January of `START_YEAR`) begins: four
/// or five weeks to a month, January's the first of the year.
pub fn week_of_month(m: u32) -> u32 {
    m / 12 * WEEKS + ((m % 12) * WEEKS).div_ceil(12)
}

/// Whether week w is the first of its month.
pub fn month_begins(w: u32) -> bool {
    w == week_of_month(months(w))
}

/// The day of the month week w begins on: 1, 8, 15, 22 or 29.
pub fn day_of(w: u32) -> u32 {
    1 + 7 * (w - week_of_month(months(w)))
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
    fn the_weeks_make_months_and_years() {
        // Every month begins once a year, in order, with four or five weeks.
        let starts: Vec<u32> = (0..WEEKS).filter(|&w| month_begins(w)).collect();
        assert_eq!(starts.len(), 12);
        for (k, &w) in starts.iter().enumerate() {
            assert_eq!(month_of(w), k as u32);
            let next = starts.get(k + 1).copied().unwrap_or(WEEKS);
            assert!((4..=5).contains(&(next - w)), "month {k} has {} weeks", next - w);
        }
        assert_eq!(starts.iter().map(|&w| day_of(w)).max(), Some(1));
        assert_eq!(day_of(4), 29);
        // Months (as old saves count them) land on the week their month begins.
        for m in 0..400 {
            assert_eq!(months(week_of_month(m)), m);
            assert!(month_begins(week_of_month(m)));
        }
        assert_eq!(week_at(1929.75), 44 * WEEKS + 39);
        assert_eq!(month_of(week_at(1929.75)), 9, "the crash falls in October");
        assert!(season(WEEKS - 1) < 12.0 && season(WEEKS) == 0.0);
    }
}
