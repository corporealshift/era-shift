//! Landmarks the town may choose to build (Kyle's list): the grand
//! station, the opera house, the museum, the movie palace, the courthouse
//! and the water tower. Every one is optional, and a town that builds none
//! plays as before. Their pull rises and falls with the times, but none of
//! them is ever behind the times: they don't modernise, and they never
//! count against the town as out of date (Kyle: "opera/play house could be
//! good always"; "maybe it slumps in value or goes up in cost then returns
//! and ends up even better later. we could do museums too same deal").

use crate::era;
use crate::game::Game;
use crate::geom::*;
use crate::plots::Zone;
use crate::services::Service;

/// The landmarks, in the order the picker lists them.
pub const LANDMARKS: [Service; 6] = [Service::GrandStation, Service::Courthouse, Service::WaterTower, Service::OperaHouse, Service::Museum, Service::MoviePalace];

/// The first year movie palaces are built.
pub const MOVIE_YEAR: i32 = 1915;
/// Newcomers a month-step a grand station brings while the railway is the
/// way to travel (the town's base is 3).
pub const STATION_ARRIVALS: f32 = 1.2;
/// How much more a water tower with the town's name on it makes the town
/// appeal to people looking for somewhere to live.
pub const TOWER_APPEAL: f32 = 0.03;
/// How far (units) the courthouse lifts land values, and by how much.
pub const HALL_REACH: f32 = 6.0;
pub const HALL_VALUE: f32 = 0.15;

impl Service {
    /// Whether it's one of the landmarks above.
    pub fn is_landmark(self) -> bool {
        LANDMARKS.contains(&self)
    }
}

/// How strongly a landmark draws people in year y (1: as it was built to),
/// with car_share of trips going by car.
pub fn draw(kind: Service, y: f32, car_share: f32) -> f32 {
    let ramp = |y0: f32, y1: f32, a: f32, b: f32| a + (b - a) * ((y - y0) / (y1 - y0)).clamp(0.0, 1.0);
    match kind {
        // The way into town, until the car takes over.
        Service::GrandStation => (1.0 - car_share / 0.8).clamp(0.15, 1.0),
        // The town's pride; out of fashion with television and the move to
        // the suburbs; then back with the arts revival, better than before.
        Service::OperaHouse => {
            if y < 1965.0 {
                ramp(1945.0, 1960.0, 1.0, 0.45)
            } else {
                ramp(1975.0, 1995.0, 0.45, 1.35)
            }
        }
        // A worthy civic museum; dusty after the war; then the age of the
        // blockbuster show and the destination museum.
        Service::Museum => {
            if y < 1970.0 {
                ramp(1950.0, 1965.0, 0.8, 0.5)
            } else {
                ramp(1980.0, 2005.0, 0.5, 1.5)
            }
        }
        // Packed until television; then empty; then restored as the town's
        // grand old theatre.
        Service::MoviePalace => {
            if y < 1970.0 {
                ramp(1948.0, 1962.0, 1.2, 0.25)
            } else {
                ramp(1985.0, 2000.0, 0.25, 0.9)
            }
        }
        _ => 1.0,
    }
}

/// What a landmark costs to keep up, against its price list's upkeep, in
/// year y: a station costs more as the trains empty; a theatre or museum
/// costs more while its audience is away, less once it's back.
pub fn upkeep_factor(kind: Service, d: f32) -> f64 {
    match kind {
        Service::GrandStation => 1.0 + 1.5 * (1.0 - d as f64),
        Service::OperaHouse | Service::Museum | Service::MoviePalace => (2.0 - d as f64).clamp(0.8, 1.6),
        _ => 1.0,
    }
}

/// Takings a month at full draw and fully staffed: at the door (the
/// courthouse's from the county, for the court). In its good years each
/// pays its keep and a little over; in a slump it costs the town.
fn takings(kind: Service) -> f64 {
    match kind {
        Service::GrandStation => 45.0,
        Service::Courthouse => 12.0,
        Service::OperaHouse => 35.0,
        Service::Museum => 26.0,
        Service::MoviePalace => 30.0,
        _ => 0.0,
    }
}

/// (reach in units, lift to homes, lift to shops) a landmark gives the
/// streets around it at full draw.
fn pull(kind: Service) -> (f32, f32, f32) {
    match kind {
        Service::GrandStation => (5.0, 0.04, 0.10),
        Service::Courthouse => (4.0, 0.04, 0.04),
        Service::WaterTower => (3.0, 0.02, 0.0),
        Service::OperaHouse => (6.0, 0.08, 0.08),
        Service::Museum => (5.0, 0.06, 0.06),
        Service::MoviePalace => (4.0, 0.03, 0.10),
        _ => (0.0, 0.0, 0.0),
    }
}

impl Game {
    /// A landmark's draw this year.
    pub fn draw_of(&self, kind: Service) -> f32 {
        let y = self.year_f();
        draw(kind, y, era::car_share(y))
    }

    /// Why a landmark can't be built (None: it can): its year, and only
    /// one courthouse.
    pub fn landmark_locked(&self, s: Service) -> Option<String> {
        match s {
            Service::MoviePalace if self.year() < MOVIE_YEAR => Some(format!("Movie palaces come with the feature film ({MOVIE_YEAR})")),
            Service::Courthouse if self.services.iter().any(|x| x.kind == Service::Courthouse) => Some("The town has its courthouse (one to a town)".into()),
            _ => None,
        }
    }

    /// What the landmarks add to how much people want to live or trade at
    /// c (a plot zoned z).
    pub fn civic_desir(&self, c: P, z: Zone) -> f32 {
        let mut d = 0.0;
        for s in self.services.iter().filter(|s| s.kind.is_landmark()) {
            let (r, homes, shops) = pull(s.kind);
            let amount = match z {
                Zone::Res => homes,
                Zone::Com => shops,
                _ => 0.0,
            };
            if amount == 0.0 {
                continue;
            }
            let dd = (dist(s.centre(), c) - 0.5 * s.kind.depth()).max(0.0);
            if dd <= r {
                let work = if s.kind.staff() == 0 { 1.0 } else { s.staffing() };
                d += amount * self.draw_of(s.kind) * work * (1.0 - dd / (r + 1.0));
            }
        }
        d
    }

    /// What the landmarks add to land values at c: the courthouse most.
    pub fn civic_value(&self, c: P) -> f32 {
        let mut v = 0.0;
        for s in &self.services {
            let (r, lift) = match s.kind {
                Service::Courthouse => (HALL_REACH, HALL_VALUE),
                Service::OperaHouse | Service::Museum => (5.0, 0.08 * self.draw_of(s.kind)),
                _ => continue,
            };
            let dd = (dist(s.centre(), c) - 0.5 * s.kind.depth()).max(0.0);
            if dd <= r {
                v += lift * (1.0 - dd / (r + 1.0));
            }
        }
        v
    }

    /// What the landmarks take at the door a month.
    pub fn civic_income(&self) -> f64 {
        self.services.iter().filter(|s| s.kind.is_landmark()).map(|s| takings(s.kind) * self.draw_of(s.kind) as f64 * s.staffing() as f64).sum()
    }

    /// The landmark's upkeep this year against its listed upkeep (1 for
    /// anything else).
    pub fn civic_upkeep(&self, kind: Service) -> f64 {
        if kind.is_landmark() { upkeep_factor(kind, self.draw_of(kind)) } else { 1.0 }
    }

    /// Newcomers a month-step the grand station brings.
    pub fn civic_arrivals(&self) -> f32 {
        let best = self.services.iter().filter(|s| s.kind == Service::GrandStation).map(|s| s.staffing()).fold(0.0f32, f32::max);
        STATION_ARRIVALS * best * self.draw_of(Service::GrandStation)
    }

    /// How much more the town appeals for its water tower.
    pub fn civic_appeal(&self) -> f32 {
        if self.services.iter().any(|s| s.kind == Service::WaterTower) { 1.0 + TOWER_APPEAL } else { 1.0 }
    }

    /// What a landmark's panel says: its staff, how it draws, what it
    /// costs and takes a month, and what it does.
    pub fn landmark_info(&self, k: usize) -> String {
        let s = &self.services[k];
        let d = self.draw_of(s.kind);
        let mood = match s.kind {
            Service::GrandStation if d >= 0.9 => "the way into town: trains full, newcomers arriving",
            Service::GrandStation if d >= 0.4 => "the trains are emptying as people take to their cars",
            Service::GrandStation => "few trains call now, and it costs more and more to keep up",
            Service::OperaHouse | Service::Museum | Service::MoviePalace if d >= 1.15 => "back in favour, better than ever",
            Service::MoviePalace if d >= 0.9 => "full every night",
            Service::OperaHouse | Service::Museum if d >= 0.75 => "the town's pride",
            Service::MoviePalace if self.year() >= 1970 => "dark for now; the town may yet want it back",
            Service::OperaHouse | Service::Museum | Service::MoviePalace if self.year() < 1975 => "out of fashion: television and the suburbs keep people away, and it costs more to keep up; it will come back",
            Service::OperaHouse | Service::Museum | Service::MoviePalace => "people are coming back",
            Service::Courthouse => "the court and the town's offices: land near it is worth more",
            Service::WaterTower => "the town's name on the skyline: a little more appeal to newcomers",
            _ => "",
        };
        let staff = if s.kind.staff() > 0 { format!(", {}/{} staff", s.staff, s.kind.staff()) } else { String::new() };
        let upkeep = s.kind.upkeep() * self.civic_upkeep(s.kind) * self.town.service_budget as f64;
        let take = takings(s.kind) * d as f64 * s.staffing() as f64;
        let from = if s.kind == Service::Courthouse { "from the county" } else { "at the door" };
        let money = if take > 0.0 { format!("; ${upkeep:.0} a month to keep, ${take:.0} {from}") } else { format!("; ${upkeep:.0} a month to keep") };
        let name = if s.kind == Service::WaterTower { format!("{} water tower", self.town_name()) } else { s.kind.name().to_string() };
        let pull = if matches!(s.kind, Service::Courthouse | Service::WaterTower) { String::new() } else { format!(" (draw {:.0}%)", d * 100.0) };
        format!("{name}{staff}: {mood}{pull}{money}")
    }

    /// The town's name, painted on its water tower: made up from the
    /// valley it stands in.
    pub fn town_name(&self) -> String {
        town_name(self.map.seed)
    }
}

/// What the landmarks' menu says about one.
pub fn blurb(s: Service) -> String {
    let what = match s {
        Service::GrandStation => "Backs onto the railway (put it on a street about two units from the tracks). A depot too, and the way into town while the trains run: newcomers, and trade for the shops near it. Once cars take over it empties and costs more and more to keep",
        Service::Courthouse => "One to a town. Land within six units of it is worth more, and the county pays most of its keep",
        Service::WaterTower => "Cheap, with the town's name on it: the town appeals a little more to newcomers",
        Service::OperaHouse => "Lifts the homes, shops and land around it. Out of fashion in the television years, when it costs more to keep; then back, better than before. It never needs bringing up to date",
        Service::Museum => "Like the opera house, a little later: dusty after the war, then the age of the blockbuster show (and a new glass wing)",
        Service::MoviePalace => "From 1915. Pays its way while the town goes to the pictures and lifts the shops by it; dark through the television years; restored in the end",
        _ => "",
    };
    format!("{} (${:.0} to build in 1885 money, ${:.0} a month): {what}", s.name(), s.cost(), s.upkeep())
}

/// A made-up town name for a valley's seed.
pub fn town_name(seed: u64) -> String {
    const FIRST: [&str; 16] = ["Cedar", "Mill", "Oak", "Elm", "Pine", "Maple", "Willow", "Birch", "Fair", "Clear", "Stone", "Ash", "Spring", "Red", "Green", "Lake"];
    const LAST: [&str; 12] = ["brook", "ford", "field", "dale", "ton", "ville", "wood", " Falls", " Springs", "port", "haven", " Hollow"];
    let h = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(17);
    format!("{}{}", FIRST[(h % 16) as usize], LAST[((h >> 8) % 12) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::straight;

    #[test]
    fn the_arts_slump_and_come_back_better() {
        for kind in [Service::OperaHouse, Service::Museum] {
            let at = |y: f32| draw(kind, y, era::car_share(y));
            let (early, low, late) = (at(1900.0), at(1968.0), at(2015.0));
            assert!(low < 0.7 * early && late > early, "{kind:?}: {early} {low} {late}");
            assert!(upkeep_factor(kind, low) > upkeep_factor(kind, early) && upkeep_factor(kind, late) < upkeep_factor(kind, early));
        }
        let at = |y: f32| draw(Service::MoviePalace, y, 0.0);
        assert!(at(1930.0) > 1.0 && at(1975.0) < 0.3 && at(2010.0) > 0.8);
        // The station empties as cars take over, and costs more to keep.
        let st = |y: f32| draw(Service::GrandStation, y, era::car_share(y));
        assert!(st(1900.0) > 0.95 && st(1990.0) < 0.3, "{} {}", st(1900.0), st(1990.0));
        assert!(upkeep_factor(Service::GrandStation, st(1990.0)) > 2.0);
    }

    fn flat_town() -> Game {
        let mut g = Game::open(9);
        g.map.water = Default::default();
        g.map.ground = crate::ground::Ground::flat(crate::SIZE);
        g.map.ground.height.v.iter_mut().for_each(|h| *h = crate::water::SHORE);
        g.net = Default::default();
        g.plots.clear();
        g.money = 1e6;
        g.build_way(&straight([20.0, 20.0], [36.0, 20.0]), crate::net::Way::Street, false);
        g.year_set(1900);
        g
    }

    #[test]
    fn one_courthouse_lifts_the_land_around_it() {
        let mut g = flat_town();
        assert_eq!(g.civic_value([27.0, 18.9]), 0.0);
        g.build_service(Service::Courthouse, [27.0, 21.2]).unwrap();
        let near = g.civic_value([27.0, 18.9]);
        assert!(near > 0.1, "{near}");
        assert_eq!(g.civic_value([27.0, 30.0]), 0.0);
        assert!(g.build_service(Service::Courthouse, [22.0, 18.8]).unwrap_err().contains("one to a town"));
        // Movie palaces wait for the feature film; the station for a railway.
        assert!(g.build_service(Service::MoviePalace, [33.0, 21.2]).is_err());
        g.year_set(1920);
        g.build_service(Service::MoviePalace, [33.0, 21.2]).unwrap();
        assert!(g.build_service(Service::GrandStation, [23.0, 18.8]).unwrap_err().contains("railway"));
        // Nothing here modernises, so none of it is ever behind the times.
        assert!(LANDMARKS.iter().all(|&s| !crate::modern::modernises(s)));
    }

    #[test]
    fn town_names_are_made_up_and_steady() {
        let names: std::collections::HashSet<String> = (0..40).map(town_name).collect();
        assert!(names.len() > 25, "{names:?}");
        assert_eq!(town_name(7), town_name(7));
        assert!(names.iter().all(|n| n.len() >= 6 && n.chars().next().unwrap().is_uppercase()));
    }
}
