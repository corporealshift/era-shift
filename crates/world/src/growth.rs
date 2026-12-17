//! How fast the town grows: one yearly rate, from the services its people
//! have, how happy they are and its landmarks, and the times. Newcomers
//! and employers both come at that rate.
//!
//! Kyle: "it definitely needs to walk the line. a city that has all its
//! services covered should grow but only kind of slowly, and a happier
//! city (higher land value?) should grow even faster. it could be
//! interesting to incorporate special buildings into growth rate too, to
//! make them more relevant". Happiness is the residents' average
//! desirability (his call).
//!
//! Employers used to come only for people already out of work, and
//! newcomers only for jobs already open, so each waited for the other and
//! even a city with everything stopped at a few thousand people. Now
//! employers come looking for a site as the town draws them, and wait for
//! one (`Growth::waiting`).

use crate::game::Game;
use crate::hazards::SCHOOL_YEAR;
use crate::plots::{BKind, Zone};
use crate::services::Service;
use crate::sim::Stats;

/// What services add to the yearly rate in ordinary times: this with
/// every home covered, nothing at `COVER_LEVEL`, and a loss below it.
const COVER_RATE: f32 = 0.011;
const COVER_LEVEL: f32 = 0.6;
/// The most that missing services cost, as a share of `COVER_RATE`.
const COVER_LOSS: f32 = 0.75;
/// What happiness adds: nothing at the first level, all of it at the
/// second.
const HAPPY_RATE: f32 = 0.009;
const HAPPY_FROM: f32 = 0.5;
const HAPPY_FULL: f32 = 0.95;
/// What each kind of landmark adds at its full draw, and the most they
/// add together.
const LANDMARK_RATE: f32 = 0.00105;
const LANDMARK_MOST: f32 = 0.006;
/// What colleges (two at most) and a working airport add, for the
/// employers they bring.
const COLLEGE_RATE: f32 = 0.0015;
const AIRPORT_RATE: f32 = 0.0019;
/// A hamlet gets by without services: they count for nothing up to the
/// first size, and in full from the second.
const HAMLET: f32 = 300.0;
const TOWN: f32 = 1500.0;
/// The cover that counts as served.
const SERVED: f32 = 0.5;
/// The times, against ordinary ones: the boom years, the Depression, the
/// postwar boom, the 1970s.
const PACE: [(f32, f32); 13] = [
    (1885.0, 1.3),
    (1915.0, 1.3),
    (1929.0, 1.2),
    (1931.0, 0.2),
    (1940.0, 0.5),
    (1946.0, 1.6),
    (1965.0, 1.5),
    (1975.0, 0.7),
    (1985.0, 0.9),
    (1995.0, 1.1),
    (2007.0, 1.0),
    (2010.0, 0.5),
    (2020.0, 0.8),
];
/// The share of newly come employers who want offices, not mills.
const OFFICE_PART: [(f32, f32); 4] = [(1890.0, 0.05), (1930.0, 0.25), (1970.0, 0.5), (2000.0, 0.85)];
/// Jobs that come from outside for each newcomer: the rest of the work is
/// in the shops and services that follow them.
const JOBS_EACH: f32 = 0.85;
/// With more than this share of the town's people wanted in jobs nobody
/// takes, no more employers come.
const HANDS_SHORT: f32 = 0.12;
/// The employers waiting for a site give up in time: this share stay on
/// each tick.
const PATIENCE: f32 = 0.98;

/// The services homes are asked to have, as `Growth::short` counts them.
pub const WANTED: [&str; 6] = ["police", "fire stations", "schools", "hospitals", "piped water", "electric power"];

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Growth {
    /// What the town draws a year, as a share of its people (below 0: it
    /// loses them).
    pub rate: f32,
    /// What services, happiness and landmarks (with the colleges and the
    /// airport) each put in.
    pub parts: [f32; 3],
    /// How well homes are served (0 to 1), and how happy their people are.
    pub covered: f32,
    pub happy: f32,
    /// The service homes are shortest of (`WANTED`), if any is short.
    pub short: Option<u8>,
    /// Jobs in mills and in offices waiting for a site.
    pub waiting: [f32; 2],
    /// The jobs there were in each when they were last counted.
    pub stood: [f32; 2],
}

fn along(t: &[(f32, f32)], y: f32) -> f32 {
    if y <= t[0].0 {
        return t[0].1;
    }
    t.windows(2).find(|w| y < w[1].0).map_or(t[t.len() - 1].1, |w| w[0].1 + (w[1].1 - w[0].1) * (y - w[0].0) / (w[1].0 - w[0].0))
}

/// The yearly rate's parts in year y, for homes covered and happy so far.
fn parts(y: f32, covered: f32, happy: f32, draws: f32) -> [f32; 3] {
    let c = ((covered - COVER_LEVEL) / (1.0 - COVER_LEVEL)).clamp(-COVER_LOSS, 1.0);
    let h = ((happy - HAPPY_FROM) / (HAPPY_FULL - HAPPY_FROM)).clamp(0.0, 1.0);
    let pace = along(&PACE, y);
    // Hard times slow the coming, not the leaving.
    [COVER_RATE * c * if c > 0.0 { pace } else { 1.0 }, HAPPY_RATE * h * pace, draws * pace]
}

impl Growth {
    /// Newcomers in one of the year's `steps`, before work and taxes.
    pub fn newcomers(&self, pop: f32, steps: f32) -> f32 {
        pop * self.rate.max(0.0) / steps
    }
}

impl Game {
    /// How much a town this size is asked to look after its people: 0 in a
    /// hamlet, 1 in a town.
    pub fn grown(pop: f32) -> f32 {
        ((pop - HAMLET) / (TOWN - HAMLET)).clamp(0.0, 1.0)
    }

    /// The jobs the mills and the offices hold.
    fn export_jobs(&self) -> [f32; 2] {
        let mut out = [0.0f32; 2];
        for b in self.plots.iter().filter_map(|p| p.building).filter(|b| !b.abandoned) {
            match b.zone() {
                Zone::Ind => out[0] += b.cap as f32,
                Zone::Com if b.kind == BKind::Office => out[1] += b.cap as f32,
                _ => {}
            }
        }
        out
    }

    /// The jobs waiting for a site now, less those built since the count.
    pub fn employers_waiting(&self) -> [f32; 2] {
        let (g, now) = (&self.town.growth, self.export_jobs());
        std::array::from_fn(|i| (g.waiting[i] - (now[i] - g.stood[i]).max(0.0)).max(0.0))
    }

    /// The week's growth rate, and the employers it brings.
    pub(crate) fn growth_week(&mut self, st: &Stats) {
        let y = self.year_f();
        let ramp = |from: f32, years: f32| ((y - from) / years).clamp(0.0, 1.0);
        // What the times expect of a town.
        let asked = [
            1.0,
            if self.town.fire_unlocked { 1.0 } else { 0.0 },
            ramp(SCHOOL_YEAR, 10.0),
            ramp(1900.0, 10.0),
            ramp(1890.0, 20.0),
            ramp(crate::power::POWER_YEAR as f32, 25.0),
        ];
        let (mut had, mut people, mut happy) = ([0.0f32; 6], 0.0f32, 0.0f32);
        for p in &self.plots {
            let Some(b) = p.building.filter(|b| b.zone() == Zone::Res && b.occ > 0) else { continue };
            let (n, s) = (b.occ as f32, &p.st);
            people += n;
            happy += n * s.desir;
            for (h, v) in had.iter_mut().zip([s.police, s.fire, s.school, s.health, s.water, s.power]) {
                *h += n * (v / SERVED).min(1.0);
            }
        }
        let all: f32 = asked.iter().sum();
        let share = |i: usize| if people > 0.0 { had[i] / people } else { 1.0 };
        let covered = (0..6).map(|i| asked[i] * share(i)).sum::<f32>() / all;
        let happy = if people > 0.0 { happy / people } else { HAPPY_FROM };
        let short = (0..6).filter(|&i| asked[i] > 0.5 && share(i) < 0.8).min_by(|&a, &b| share(a).total_cmp(&share(b))).map(|i| i as u8);

        let mut kinds: Vec<Service> = self.services.iter().map(|s| s.kind).filter(|k| k.is_landmark()).collect();
        kinds.sort_unstable_by_key(|k| *k as u8);
        kinds.dedup();
        let marks = (LANDMARK_RATE * kinds.iter().map(|&k| self.draw_of(k)).sum::<f32>()).min(LANDMARK_MOST);
        let airport = self.services.iter().any(|s| s.kind == Service::Airport && s.staff > 0);
        let draws = marks + COLLEGE_RATE * self.colleges().min(2) as f32 + if airport { AIRPORT_RATE } else { 0.0 };

        let pop = self.population() as f32;
        let eased = 1.0 - Game::grown(pop) * (1.0 - covered);
        let parts = parts(y, eased, happy, draws);
        let rate = parts.iter().sum::<f32>();

        let mut waiting = self.employers_waiting();
        let come = if (st.open_jobs as f32) < HANDS_SHORT * pop { pop * rate.max(0.0) * JOBS_EACH / crate::calendar::WEEKS as f32 } else { 0.0 };
        let offices = if y < crate::sim::OFFICE_YEAR { 0.0 } else { along(&OFFICE_PART, y) };
        waiting[0] = waiting[0] * PATIENCE + come * (1.0 - offices);
        waiting[1] = waiting[1] * PATIENCE + come * offices;
        self.town.growth = Growth { rate, parts, covered, happy, short, waiting, stood: self.export_jobs() };
    }

    /// What the town draws a year and what that comes from, for the homes
    /// bar's tooltip.
    pub fn growth_note(&self) -> String {
        let g = &self.town.growth;
        let pc = |x: f32| format!("{}{:.1}", if x < -0.0005 { "\u{2212}" } else { "+" }, (x * 100.0).abs());
        let mut s = format!("The town draws {}% a year: {} for services, {} for happiness, {} for landmarks, colleges and the airport.", pc(g.rate), pc(g.parts[0]), pc(g.parts[1]), pc(g.parts[2]));
        if let Some(k) = g.short {
            s += &format!("\nServices fall shortest on {}.", WANTED[k as usize]);
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rate(y: f32, covered: f32, happy: f32, draws: f32) -> f32 {
        parts(y, covered, happy, draws).iter().sum()
    }

    #[test]
    fn the_rate_walks_the_line() {
        // Missing services: the town loses people, however happy the times.
        assert!(rate(1950.0, 0.3, 0.45, 0.0) < 0.0);
        // Everything covered: slow growth. Happier: faster. Landmarks: more.
        let slow = rate(1900.0, 1.0, 0.45, 0.0);
        let happy = rate(1900.0, 1.0, 0.85, 0.0);
        assert!(slow > 0.01 && happy > 1.5 * slow && rate(1900.0, 1.0, 0.85, LANDMARK_MOST) > happy);
        // The Depression slows it.
        assert!(rate(1932.0, 1.0, 0.85, 0.0) < 0.3 * happy);
    }

    /// The sizes Kyle picked for 2020, about 50,000 for a plain town and
    /// 500,000 for a great one, against what the rate alone gives from what
    /// the city-building test player (tests/city.rs) has in 1890, at the
    /// cover, happiness and draws its cities have on average: about 47,000
    /// and 200,000. Played out, its cities come to 57,000 and 64,000, and
    /// to 463,000 and 477,000. A great one outgrows the paper before 1930,
    /// when its open jobs draw people on top of the rate and newcomers
    /// still come in to a small town whatever it draws; after 1970 it grows
    /// about as fast as homes go up, under its rate.
    #[test]
    fn the_rate_adds_up_to_the_sizes_aimed_for() {
        const START: f32 = 4000.0;
        let grow = |covered: f32, happy: f32, draws: f32| (1890..2020).fold(START, |p, y| p * (1.0 + rate(y as f32 + 0.5, covered, happy, draws)));
        let (plain, great) = (grow(0.97, 0.88, 0.0), grow(0.99, 0.90, 0.0097));
        println!("plain {plain:.0} great {great:.0}");
        assert!((35_000.0..70_000.0).contains(&plain), "{plain}");
        assert!((150_000.0..260_000.0).contains(&great), "{great}");
    }
}
