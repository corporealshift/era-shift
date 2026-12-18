//! Landmarks the town may choose to build (Kyle's list): the grand
//! station, the opera house, the museum, the movie palace, the courthouse,
//! the water tower, the county fairground, the sanatorium, the drive-in
//! theater, the stadium, the lighthouse and the historic district. Every
//! one is optional, and a
//! town that builds none plays as before. Some belong to their years: the
//! fair moves on in 1956 and the drive-in closes in 1988, each leaving its
//! land free to build on, and the sanatorium becomes the town's hospital
//! in 1950. Their pull rises and falls with the times, but none of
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
pub const LANDMARKS: [Service; 12] = [
    Service::GrandStation,
    Service::Courthouse,
    Service::WaterTower,
    Service::OperaHouse,
    Service::Museum,
    Service::MoviePalace,
    Service::CountyFair,
    Service::Sanatorium,
    Service::DriveIn,
    Service::Stadium,
    Service::Lighthouse,
    Service::HistoricDistrict,
];

/// Grading a landmark's open site (`Game::lay_pad`): flat this far past
/// its sides and back, then a bank no steeper than PAD_SLOPE, between
/// PAD_BANK's widths.
const PAD_MARGIN: f32 = 0.3;
const PAD_SLOPE: f32 = 0.3;
const PAD_BANK: (f32, f32) = (0.8, 3.0);
/// Its front (`Game::grade_look`): the street's height sampled this
/// often along it; the ground drawn down to the pad this far under the
/// road, or held at the street's height this far into the site (each a
/// lattice cell's diagonal and a little: as far as one of the ground's
/// triangles reaches); differences under PAD_EPS left alone.
const PAD_SAMPLE: f32 = 0.125;
const PAD_DIP: f32 = 0.36;
pub const PAD_HOLD: f32 = 0.36;
const PAD_EPS: f32 = 0.004;

/// Landmarks laid on a graded pad, with a retaining wall along their
/// front where the street climbs past them (`Game::lay_pad`).
pub fn graded(kind: Service) -> bool {
    matches!(kind, Service::CountyFair | Service::Stadium | Service::DriveIn)
}

/// A graded site's front (`Game::pad_front`).
pub struct PadFront {
    /// The pad's height.
    pub pad: f32,
    /// The way into the site from its front, and how deep it is.
    pub inward: P,
    pub depth: f32,
    /// Points along the front edge (on the street's edge), each with the
    /// street's height there.
    pub pts: Vec<(P, f32)>,
}

/// The first year movie palaces are built.
pub const MOVIE_YEAR: i32 = 1915;
/// Newcomers a week-step a grand station brings while the railway is the
/// way to travel (the town's base is 3).
pub const STATION_ARRIVALS: f32 = 1.2;
/// How much more a water tower with the town's name on it makes the town
/// appeal to people looking for somewhere to live.
pub const TOWER_APPEAL: f32 = 0.03;
/// How far (units) the courthouse lifts land values, and by how much.
pub const HALL_REACH: f32 = 6.0;
pub const HALL_VALUE: f32 = 0.15;
/// The county fair: built until 1950; it moves to the state fairgrounds
/// in 1956. Its gate money comes in the fair month (August), when the town
/// also appeals more to people passing through.
pub const FAIR_LAST: i32 = 1950;
pub const FAIR_CLOSES: i32 = 1956;
pub const FAIR_GATE: f64 = 360.0;
pub const FAIR_APPEAL: f32 = 0.10;
/// The sanatorium: built until 1945; with the new drugs its beds empty
/// and in 1950 it becomes the town's hospital. Until then it gives the
/// streets it reaches this much of a hospital's care.
pub const SANATORIUM_LAST: i32 = 1945;
pub const HOSPITAL_YEAR: i32 = 1950;
pub const SANATORIUM_CARE: f32 = 0.6;
/// The drive-in: built 1948 to 1980; it closes in 1988.
pub const DRIVE_IN_YEAR: i32 = 1948;
pub const DRIVE_IN_LAST: i32 = 1980;
pub const DRIVE_IN_CLOSES: i32 = 1988;
/// The stadium: from 1910. On game days the crowd drives in (as many car
/// trips as this, times the share of trips by car), and it comes only as
/// far as the roads within `STADIUM_ROADS` of it, and its parking lots,
/// have room.
pub const STADIUM_YEAR: i32 = 1910;
pub const STADIUM_CROWD: f32 = 7_200.0;
pub const STADIUM_ROADS: f32 = 3.0;
pub const STADIUM_LOT: f32 = 320.0;
/// A lighthouse draws visitors to the shore.
pub const LIGHTHOUSE_APPEAL: f32 = 0.02;
/// Historic districts come with the preservation law of 1966, painted
/// over plots (Kyle: "an area you paint"; they were a marker with a
/// reach once). On a painted plot a building at least HISTORIC_AGE months
/// old is kept as it was built: never rebuilt denser, merged with its
/// neighbour or put up again in a newer style, and (with grants for its
/// upkeep, HISTORIC_GRANT a month each) it wears half as fast. Its land is
/// worth HISTORIC_VALUE more, and visitors come: the town appeals up to
/// HISTORIC_APPEAL more, in full once HISTORIC_FULL buildings are kept.
/// Painting a plot in costs HISTORIC_COST (1885 dollars); taking it out
/// is free.
pub const HISTORIC_YEAR: i32 = 1966;
pub const HISTORIC_AGE: u32 = 50 * crate::calendar::WEEKS;
pub const HISTORIC_VALUE: f32 = 0.05;
pub const HISTORIC_APPEAL: f32 = 0.02;
pub const HISTORIC_FULL: usize = 20;
pub const HISTORIC_COST: f64 = 10.0;
pub const HISTORIC_GRANT: f64 = 0.25;
/// An old save's district marker becomes the plots this near it.
const HISTORIC_REACH: f32 = 5.0;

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
        // County fairs fade after the war, as the state fair takes over.
        Service::CountyFair => ramp(1940.0, 1955.0, 1.0, 0.4),
        // Full summer nights until the videotape and the land under it
        // dearer than the tickets.
        Service::DriveIn => ramp(1975.0, 1986.0, 1.0, 0.25),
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
        Service::Sanatorium => 25.0,
        Service::DriveIn => 30.0,
        Service::Stadium => 160.0,
        Service::Lighthouse => 6.0,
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
        Service::CountyFair => (4.0, 0.0, 0.06),
        Service::Stadium => (5.0, -0.02, 0.10),
        Service::Lighthouse => (4.0, 0.04, 0.02),
        Service::HistoricDistrict => (HISTORIC_REACH, 0.03, 0.05),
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
            Service::CountyFair if self.year() > FAIR_LAST => Some("County fairs are moving to the state fairgrounds: none are laid out after 1950".into()),
            Service::Sanatorium if self.year() > SANATORIUM_LAST => Some("The new drugs are emptying the sanatoriums: none are built after 1945".into()),
            Service::DriveIn if self.year() < DRIVE_IN_YEAR => Some(format!("Drive-in theaters come with the postwar car ({DRIVE_IN_YEAR})")),
            Service::DriveIn if self.year() > DRIVE_IN_LAST => Some("Nobody builds drive-ins now: there is videotape at home, and the land is worth more".into()),
            Service::Stadium if self.year() < STADIUM_YEAR => Some(format!("Concrete stadiums come in {STADIUM_YEAR}")),
            Service::HistoricDistrict if self.year() < HISTORIC_YEAR => Some(format!("Historic districts come with the preservation law of {HISTORIC_YEAR}")),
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
                d += amount * self.pull_of(s) * work * (1.0 - dd / (r + 1.0));
            }
        }
        d
    }

    /// What the landmarks add to land values at c: the courthouse most.
    pub fn civic_value(&self, c: P) -> f32 {
        // The parks laid out over an area, the bigger the more.
        let mut v = self.area_parks_at(c).1;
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

    /// How strongly landmark s draws this week: its draw, or for a
    /// stadium, how much of its crowd the roads bring.
    fn pull_of(&self, s: &crate::services::Site) -> f32 {
        if s.kind == Service::Stadium { s.access } else { self.draw_of(s.kind) }
    }

    /// Whether this is the fair month (August).
    pub fn fair_month(&self) -> bool {
        self.month_of_year() == 7
    }

    /// What landmark s takes this week.
    fn takings_of(&self, s: &crate::services::Site) -> f64 {
        let at = match s.kind {
            Service::CountyFair if self.fair_month() => FAIR_GATE,
            _ => takings(s.kind),
        };
        at * self.pull_of(s) as f64 * s.staffing() as f64
    }

    /// What the landmarks take at the door a week.
    pub fn civic_income(&self) -> f64 {
        self.services.iter().filter(|s| s.kind.is_landmark()).map(|s| self.takings_of(s)).sum()
    }

    /// How much of a game-day crowd could reach a stadium at c: the room
    /// left on the roads near it, and its parking lots, against the cars
    /// the crowd comes in (1: all of it).
    pub fn stadium_access(&self, c: P) -> f32 {
        let crowd = STADIUM_CROWD * era::car_share(self.year_f()).max(0.05);
        let mut room = 0.0;
        for (k, sg) in self.net.segs.iter().enumerate() {
            if !sg.way.is_road() {
                continue;
            }
            let bz = self.net.bez(k);
            if (0..=4).any(|i| dist(eval(&bz, i as f32 / 4.0), c) <= STADIUM_ROADS) {
                room += (crate::route::capacity_of(sg) - sg.vol).max(0.0);
            }
        }
        room += self.plots.iter().filter(|p| p.parking && dist(p.centre, c) <= STADIUM_ROADS + 1.0).count() as f32 * STADIUM_LOT;
        (room / crowd).min(1.0)
    }

    /// The landmarks' month: the stadiums' game-day access; the sanatorium
    /// becomes the hospital, and the fair and the drive-in close, in their
    /// years (the land is free again).
    pub fn civic_week(&mut self) {
        let y = self.year();
        for k in 0..self.services.len() {
            if self.services[k].kind == Service::Stadium {
                self.services[k].access = self.stadium_access(self.services[k].centre());
            }
        }
        if y >= HOSPITAL_YEAR {
            let tech = self.tech_for(Service::Hospital);
            let mut changed = false;
            for s in self.services.iter_mut().filter(|s| s.kind == Service::Sanatorium) {
                (s.kind, s.sanatorium, s.tech) = (Service::Hospital, true, tech);
                changed = true;
            }
            if changed {
                self.say("The new drugs have emptied the sanatorium's beds: it is the town's hospital now.");
            }
        }
        for (kind, year, why) in [
            (Service::CountyFair, FAIR_CLOSES, "The county fair has moved to the state fairgrounds. The old fairground's land is free to build on."),
            (Service::DriveIn, DRIVE_IN_CLOSES, "The drive-in has shown its last picture: with videotape at home and land dear, its lot is free to build on."),
        ] {
            if y >= year && self.services.iter().any(|s| s.kind == kind) {
                self.services.retain(|s| s.kind != kind);
                self.refresh_plots();
                self.say(why);
            }
        }
    }

    /// The landmark's upkeep this year against its listed upkeep (1 for
    /// anything else).
    pub fn civic_upkeep(&self, kind: Service) -> f64 {
        if kind.is_landmark() {
            upkeep_factor(kind, self.draw_of(kind))
        } else if crate::parks::is_area(kind) {
            // As parks on plots: dearer as they get pools and courts.
            crate::modern::TECH_UPKEEP[self.tech_for(Service::Park).min(crate::modern::TOP_TECH) as usize]
        } else {
            1.0
        }
    }

    /// Newcomers a week-step the grand station brings.
    pub fn civic_arrivals(&self) -> f32 {
        let best = self.services.iter().filter(|s| s.kind == Service::GrandStation).map(|s| s.staffing()).fold(0.0f32, f32::max);
        STATION_ARRIVALS * best * self.draw_of(Service::GrandStation)
    }

    /// How much more the town appeals for its water tower, its lighthouse,
    /// its historic districts and (in August) its county fair.
    pub fn civic_appeal(&self) -> f32 {
        let has = |k: Service| self.services.iter().any(|s| s.kind == k);
        let mut a = 1.0;
        if has(Service::WaterTower) {
            a += TOWER_APPEAL;
        }
        if has(Service::Lighthouse) {
            a += LIGHTHOUSE_APPEAL;
        }
        let kept = self.plots.iter().filter(|p| kept(p)).count();
        a += HISTORIC_APPEAL * (kept as f32 / HISTORIC_FULL as f32).min(1.0);
        if self.fair_month() && has(Service::CountyFair) {
            a += FAIR_APPEAL * self.draw_of(Service::CountyFair);
        }
        a
    }

    /// What a landmark's panel says: its staff, how it draws, what it
    /// costs and takes a week, and what it does.
    pub fn landmark_info(&self, k: usize) -> String {
        let s = &self.services[k];
        let d = self.draw_of(s.kind);
        let acc = if s.kind == Service::Stadium { self.stadium_access(s.centre()) } else { 0.0 };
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
            Service::CountyFair if self.fair_month() => "the fair is on: the grandstand full, the midway lit, prize cattle in the barns",
            Service::CountyFair if d >= 0.9 => "quiet until the fair in August",
            Service::CountyFair => "the crowds go to the state fair now; it will move there in 1956",
            Service::Sanatorium => "fresh air and rest for the consumptive, and care for the streets around it; it becomes the hospital in 1950",
            Service::DriveIn if d >= 0.9 => "a double feature every summer night",
            Service::DriveIn => "fewer cars every summer; it closes in 1988",
            Service::Stadium if acc >= 0.9 => "game days sell out: the roads bring the whole crowd",
            Service::Stadium if acc >= 0.4 => "on game days the roads jam and part of the crowd stays home: widen the roads near it or add parking",
            Service::Stadium => "on game days the crowd can't get in: it needs wide roads and parking near it",
            Service::Lighthouse => "the keeper's light on the shore, and visitors to see it",
            _ => "",
        };
        let staff = if s.kind.staff() > 0 { format!(", {}/{} staff", s.staff, s.kind.staff()) } else { String::new() };
        // The rates are reckoned a month, as the card shows them.
        let w = |x: f64| x;
        let upkeep = w(s.kind.upkeep() * self.civic_upkeep(s.kind) * self.town.service_budget as f64);
        let take = w(self.takings_of(s));
        let from = match s.kind {
            Service::Courthouse => "from the county",
            Service::Sanatorium => "from patients' fees",
            _ => "at the door",
        };
        let money = if s.kind == Service::CountyFair {
            format!("; ${upkeep:.0} a month to keep, ${:.0} a month at the gate each August", w(FAIR_GATE * d as f64 * s.staffing() as f64))
        } else if take > 0.0 {
            format!("; ${upkeep:.0} a month to keep, ${take:.0} {from}")
        } else {
            format!("; ${upkeep:.0} a month to keep")
        };
        let name = if s.kind == Service::WaterTower { format!("{} water tower", self.town_name()) } else { s.kind.name().to_string() };
        let pull = match s.kind {
            Service::Courthouse | Service::WaterTower | Service::Sanatorium | Service::Lighthouse | Service::HistoricDistrict => String::new(),
            Service::Stadium => format!(" (game-day crowd {:.0}%)", acc * 100.0),
            _ => format!(" (draw {:.0}%)", d * 100.0),
        };
        format!("{name}{staff}: {mood}{pull}{money}")
    }

    /// Whether plot k's building is kept as it was built (`HISTORIC_AGE`).
    /// Grade a landmark's open site (a fairground, a stadium, a drive-in;
    /// see `graded`): level at its street's height at the middle of its
    /// front, flat a little past its sides and back, then eased back into
    /// the ground over a bank as wide as the height it makes up needs.
    /// Where the street climbs past it, a retaining wall along its front
    /// takes up the difference (`pad_front`, `grade_look`). (Kyle: "the
    /// fair grounds need to level the terrain when they get placed so
    /// that they make sense"; retaining walls, his pick.)
    pub(crate) fn lay_pad(&mut self, site: &crate::services::Site) {
        let c = site.corners;
        let along = sub(c[1], c[0]);
        let wide = len(along).max(1e-3);
        let e = mul(along, 1.0 / wide);
        let y0 = self.map.height(lerp(c[0], c[1], 0.5));
        let target = |_: P| y0;
        // The poly pushed out at the sides and back (not into the street).
        let back = mul(site.face, -PAD_MARGIN);
        let (l, r) = (mul(e, -PAD_MARGIN), mul(e, PAD_MARGIN));
        let poly = [add(c[0], l), add(c[1], r), add(add(c[2], r), back), add(add(c[3], l), back)];
        let f = &self.map.ground.height;
        let (lo, hi) = poly.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), q| ([l[0].min(q[0]), l[1].min(q[1])], [h[0].max(q[0]), h[1].max(q[1])]));
        // The bank: no steeper than PAD_SLOPE for the most it makes up.
        let cell = |x: f32, n: usize| ((x / f.step).floor().max(0.0) as usize).min(n - 1);
        let mut most = 0.0f32;
        for j in cell(lo[1], f.ny)..=cell(hi[1] + f.step, f.ny) {
            for i in cell(lo[0], f.nx)..=cell(hi[0] + f.step, f.nx) {
                let p = f.pos(i, j);
                if crate::ground::poly_distance(&poly, p) <= 0.0 {
                    most = most.max((f.at(i, j) - target(p)).abs());
                }
            }
        }
        let bank = (most / PAD_SLOPE).clamp(PAD_BANK.0, PAD_BANK.1);
        let i0 = ((lo[0] - bank) / f.step).floor().max(0.0) as usize;
        let j0 = ((lo[1] - bank) / f.step).floor().max(0.0) as usize;
        let i1 = (((hi[0] + bank) / f.step).ceil() as usize).min(f.nx - 1);
        let j1 = (((hi[1] + bank) / f.step).ceil() as usize).min(f.ny - 1);
        let mut set = Vec::new();
        for j in j0..=j1 {
            for i in i0..=i1 {
                let p = f.pos(i, j);
                let d = crate::ground::poly_distance(&poly, p);
                if d >= bank || f.at(i, j) < crate::water::WATER_LEVEL || self.on_way(p, crate::game::VERGE) {
                    continue;
                }
                let t = if d <= 0.0 { 1.0 } else { 1.0 - d / bank };
                set.push((j * f.nx + i, target(p), t * t * (3.0 - 2.0 * t)));
            }
        }
        let f = &mut self.map.ground.height;
        for (k, y, t) in set {
            f.v[k] = (f.v[k] + (y - f.v[k]) * t).max(crate::water::WATER_LEVEL + 0.01);
        }
    }

    /// A graded site's front (see `lay_pad`): its pad's height, the way
    /// into it, and points along its front edge with the street's height
    /// at each. None for other services.
    pub fn pad_front(&self, k: usize) -> Option<PadFront> {
        let s = self.services.get(k)?;
        if !graded(s.kind) {
            return None;
        }
        let c = s.corners;
        let pad = self.map.height(lerp(lerp(c[0], c[1], 0.5), lerp(c[3], c[2], 0.5), 0.5));
        let n = ((dist(c[0], c[1]) / PAD_SAMPLE).ceil() as usize).max(1);
        let pts = (0..=n)
            .map(|i| {
                let p = lerp(c[0], c[1], i as f32 / n as f32);
                (p, self.street_y(p).unwrap_or(pad))
            })
            .collect();
        Some(PadFront { pad, inward: mul(s.face, -1.0), depth: s.kind.depth(), pts })
    }

    /// The height of the road nearest p (within a unit), as it is drawn.
    pub fn street_y(&self, p: P) -> Option<f32> {
        let (s, _, q, _) = self.net.nearest_on(p, 1.0, |sg| sg.way.is_road())?;
        let pr = self.net.profile(&self.map, s);
        let mut best = (f32::MAX, None);
        for w in pr.windows(2) {
            let ab = sub(w[1].p, w[0].p);
            let t = (dot(sub(q, w[0].p), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
            let d = dist(q, lerp(w[0].p, w[1].p, t));
            if d < best.0 {
                best = (d, Some(w[0].y + (w[1].y - w[0].y) * t));
            }
        }
        best.1
    }

    /// The ground as drawn at graded sites' fronts, so it steps where
    /// their retaining walls stand (the lattice can't step any sharper
    /// than a cell, so the wall is drawn over the step): where the pad is
    /// below the street, flat right up to the street, the step dropping
    /// away under the road; where it is above, held at the street's height
    /// for `PAD_HOLD` into the site, under the wall's top.
    /// What it writes over (each point and what it held), into `rec`.
    pub(crate) fn grade_look(&self, look: &mut crate::ground::Field, mut rec: Option<&mut Vec<(usize, f32)>>) {
        for k in 0..self.services.len() {
            let Some(pf) = self.pad_front(k) else { continue };
            let (a, b) = (pf.pts[0].0, pf.pts[pf.pts.len() - 1].0);
            let wide = dist(a, b).max(1e-3);
            let e = mul(sub(b, a), 1.0 / wide);
            let street = |u: f32| {
                let x = u.clamp(0.0, 1.0) * (pf.pts.len() - 1) as f32;
                let i = (x.floor() as usize).min(pf.pts.len() - 2);
                pf.pts[i].1 + (pf.pts[i + 1].1 - pf.pts[i].1) * (x - i as f32)
            };
            let out = mul(pf.inward, -PAD_DIP);
            let back = mul(pf.inward, pf.depth);
            let box_ = [add(a, out), add(b, out), add(b, back), add(a, back)];
            let (lo, hi) = box_.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), q| ([l[0].min(q[0]), l[1].min(q[1])], [h[0].max(q[0]), h[1].max(q[1])]));
            let (step, nx, ny) = (look.step, look.nx, look.ny);
            let cell = |x: f32, n: usize| ((x / step).floor().max(0.0) as usize).min(n - 1);
            for j in cell(lo[1], ny)..=cell(hi[1] + step, ny) {
                for i in cell(lo[0], nx)..=cell(hi[0] + step, nx) {
                    let p = look.pos(i, j);
                    let u = dot(sub(p, a), e) / wide;
                    let into = dot(sub(p, a), pf.inward);
                    if !(0.0..=1.0).contains(&u) || into < -PAD_DIP || into > pf.depth {
                        continue;
                    }
                    let hs = street(u);
                    let y = if into >= 0.0 {
                        if pf.pad > hs + PAD_EPS && into <= PAD_HOLD { hs } else { pf.pad }
                    } else if pf.pad < hs - PAD_EPS {
                        pf.pad.min(look.at(i, j))
                    } else {
                        continue;
                    };
                    if let Some(r) = rec.as_deref_mut() {
                        r.push((j * look.nx + i, look.at(i, j)));
                    }
                    look.set(i, j, y);
                }
            }
        }
    }

    pub fn kept_as_built(&self, k: usize) -> bool {
        self.plots.get(k).is_some_and(kept)
    }

    /// Paint plot k into the historic district (with `on` false, take it
    /// out): the cost, or why not.
    pub fn plan_historic(&self, k: usize, on: bool) -> Result<f64, String> {
        let p = self.plots.get(k).ok_or("Historic districts go on plots")?;
        if p.historic == on {
            return Err(if on { "Already in the historic district" } else { "Not in the historic district" }.into());
        }
        if !on {
            return Ok(0.0);
        }
        if let Some(why) = self.landmark_locked(Service::HistoricDistrict) {
            return Err(why);
        }
        if !self.owns(p.centre) {
            return Err("The town doesn't own that land".into());
        }
        let cost = (HISTORIC_COST * crate::net::price_index(self.year())).round();
        if cost > self.money {
            return Err(format!("Not enough money (${cost:.0} needed)"));
        }
        Ok(cost)
    }

    pub fn paint_historic(&mut self, k: usize, on: bool) -> Result<f64, String> {
        let cost = self.plan_historic(k, on)?;
        self.plots[k].historic = on;
        self.money -= cost;
        Ok(cost)
    }

    /// Paint every plot along the same side of the same street as plot k
    /// in (or out): how many, and the cost.
    pub fn historic_side(&mut self, k: usize, on: bool) -> (usize, f64) {
        let Some(p) = self.plots.get(k) else { return (0, 0.0) };
        let (st, l) = (p.street, p.left);
        let (mut n, mut cost) = (0, 0.0);
        for j in 0..self.plots.len() {
            if self.plots[j].street == st && self.plots[j].left == l && let Ok(c) = self.paint_historic(j, on) {
                n += 1;
                cost += c;
            }
        }
        (n, cost)
    }

    /// How many old buildings the historic districts keep.
    pub fn historic_kept(&self) -> usize {
        self.plots.iter().filter(|p| kept(p)).count()
    }

    /// An old save's district markers: the plots around each painted in,
    /// and the markers taken up.
    pub(crate) fn historic_from_markers(&mut self) {
        let marks: Vec<P> = self.services.iter().filter(|s| s.kind == Service::HistoricDistrict).map(|s| s.centre()).collect();
        if marks.is_empty() {
            return;
        }
        self.services.retain(|s| s.kind != Service::HistoricDistrict);
        self.refresh_plots();
        for p in self.plots.iter_mut() {
            if marks.iter().any(|&m| dist(m, p.centre) <= HISTORIC_REACH) {
                p.historic = true;
            }
        }
    }

    /// The town's name, painted on its water tower: made up from the
    /// valley it stands in.
    pub fn town_name(&self) -> String {
        town_name(self.map.seed)
    }
}

/// Whether a plot is in a historic district and its building is old
/// enough to keep.
pub fn kept(p: &crate::plots::Plot) -> bool {
    p.historic && p.building.is_some_and(|b| !b.ruin && b.age_weeks >= HISTORIC_AGE)
}

/// What the landmarks' menu says about one.
pub fn blurb(s: Service) -> String {
    let what = match s {
        Service::GrandStation => "Stands beside the railway, its train shed onto the line (a street to its front brings the people in). A depot too, and the way into town while the trains run: newcomers, and trade for the shops near it. Once cars take over it empties and costs more and more to keep",
        Service::Courthouse => "One to a town. Land within six units of it is worth more, and the county pays most of its keep",
        Service::WaterTower => "Cheap, with the town's name on it: the town appeals a little more to newcomers",
        Service::OperaHouse => "Lifts the homes, shops and land around it. Out of fashion in the television years, when it costs more to keep; then back, better than before. It never needs bringing up to date",
        Service::Museum => "Like the opera house, a little later: dusty after the war, then the age of the blockbuster show (and a new glass wing)",
        Service::MoviePalace => "From 1915. Pays its way while the town goes to the pictures and lifts the shops by it; dark through the television years; restored in the end",
        Service::CountyFair => "Until 1950; takes a lot of land. Gate money every August, when the town appeals more and the shops near it do well. The fair moves to the state grounds in 1956 and the land is free to build on",
        Service::Sanatorium => "Until 1945. Rest cures for the county's consumptives: patients' fees, and some of a hospital's care for the streets it reaches. In 1950 it becomes the town's hospital",
        Service::DriveIn => "From 1948 to 1980; takes a lot of land. Summer nights at the pictures pay its way until the videotape; it closes in 1988 and the land is free to build on",
        Service::Stadium => "From 1910. Big crowds on game days, and trade for the shops near it, but only as many as the roads and parking lots near it can bring in",
        Service::Lighthouse => "On the shore (put it on a street along the sea or a lake). Visitors come to see it: a little more appeal, and homes near it like the view",
        _ => "",
    };
    if s == Service::HistoricDistrict {
        return format!(
            "Historic district (${HISTORIC_COST:.0} a plot in 1885 money, ${:.2} a month for each old building it keeps): from 1966, paint it over the old streets. On its plots, buildings fifty years old or more are kept as they were built: never pulled down for something denser or rebuilt in a newer style, and grants help keep them up. Their land is worth more and visitors come, but the old streets get no denser. Drag to paint, shift-click a whole side of a street; start on a painted plot to take plots out",
            HISTORIC_GRANT
        );
    }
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
        g.map.ground = crate::ground::Ground::flat(g.map.size());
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

    /// Staff landmark kind fully, as a town with people would.
    fn staff(g: &mut Game, kind: Service) {
        for s in g.services.iter_mut().filter(|s| s.kind == kind) {
            s.staff = kind.staff();
        }
    }

    #[test]
    fn a_historic_district_keeps_its_old_buildings_as_built() {
        use crate::plots::{BKind, Building};
        let mut g = flat_town();
        let homes: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].centre[1] < 20.0).collect();
        assert!(homes.len() >= 4);
        for &k in &homes {
            let mut b = Building::new(BKind::Rowhouse, 0);
            b.age_weeks = 70 * crate::calendar::WEEKS;
            b.condition = 0.4;
            g.plots[k].building = Some(b);
        }
        let (near, far) = (homes.iter().copied().min_by_key(|&k| (dist(g.plots[k].centre, [28.0, 20.0]) * 100.0) as i32).unwrap(), homes.iter().copied().max_by_key(|&k| (dist(g.plots[k].centre, [28.0, 20.0]) * 100.0) as i32).unwrap());
        g.year_set(1960);
        assert!(g.plan_historic(near, true).is_err(), "not before 1966");
        g.year_set(1972);
        assert!(!g.kept_as_built(near));
        g.land_value();
        let (lv, appeal, money) = (g.plots[near].st.land_value, g.civic_appeal(), g.money);
        // Painted on: a small price, once.
        let cost = g.paint_historic(near, true).unwrap();
        assert!(cost > 0.0 && (g.money - (money - cost)).abs() < 1e-6);
        assert!(g.plan_historic(near, true).is_err(), "already painted");
        // Old buildings on painted plots are kept; those off them, or young, aren't.
        assert!(g.kept_as_built(near) && !g.kept_as_built(far));
        let kept = "kept as it was built: it's in a historic district";
        assert_eq!(g.renewal_blocker(near), Some(kept));
        assert_ne!(g.renewal_blocker(far), Some(kept));
        g.renewal(&mut || 0.0);
        assert_eq!(g.plots[near].building.unwrap().kind, BKind::Rowhouse);
        g.plots[near].building.as_mut().unwrap().age_weeks = crate::calendar::WEEKS;
        assert!(!g.kept_as_built(near), "a young building isn't historic");
        g.plots[near].building.as_mut().unwrap().age_weeks = 70 * crate::calendar::WEEKS;
        // Its land is worth more, and the town appeals a little more.
        g.land_value();
        // (Clamped at nothing in this bare test town, so only "more".)
        assert!(g.plots[near].st.land_value > lv, "{} {lv}", g.plots[near].st.land_value);
        assert!(g.civic_appeal() > appeal);
        assert_eq!(g.historic_kept(), 1);
        // A whole side of the street at once.
        let (n, _) = g.historic_side(far, true);
        assert!(n >= 2 && g.kept_as_built(far));
        let painted = g.plots.iter().filter(|p| p.historic).count();
        // Painted plots stay painted when the plots are laid out again.
        g.refresh_plots();
        assert_eq!(g.plots.iter().filter(|p| p.historic).count(), painted);
        // Taken out again for nothing.
        let (k, m) = (g.plots.iter().position(|p| p.historic).unwrap(), g.money);
        assert_eq!(g.paint_historic(k, false), Ok(0.0));
        assert!(!g.plots[k].historic && g.money == m);
    }

    #[test]
    fn an_old_saves_district_marker_becomes_painted_plots() {
        let mut g = flat_town();
        g.year_set(1972);
        assert!(g.build_service(Service::HistoricDistrict, [28.0, 21.2]).is_err(), "painted now, not placed");
        let (site, _) = crate::services::place(&g, Service::HistoricDistrict, [28.0, 21.2]).unwrap();
        let c = site.centre();
        g.put_site(site);
        let g = Game::decode(&g.encode()).unwrap();
        assert!(g.services.iter().all(|s| s.kind != Service::HistoricDistrict));
        let near = g.plots.iter().filter(|p| dist(p.centre, c) < 4.5).collect::<Vec<_>>();
        assert!(!near.is_empty() && near.iter().all(|p| p.historic));
        assert!(g.plots.iter().filter(|p| dist(p.centre, c) > 5.5).all(|p| !p.historic));
    }

    #[test]
    fn a_fairground_a_stadium_and_a_drive_in_level_their_ground() {
        for (kind, year) in [(Service::CountyFair, 1900), (Service::Stadium, 1920), (Service::DriveIn, 1950)] {
            let mut g = flat_town();
            g.year_set(year);
            // Ground that climbs away from the street and along it.
            let f = &mut g.map.ground.height;
            for j in 0..f.ny {
                for i in 0..f.nx {
                    let p = f.pos(i, j);
                    let h = f.at(i, j) + 0.12 * (p[1] - 20.0).max(0.0) + 0.05 * (p[0] - 20.0).max(0.0);
                    f.set(i, j, h);
                }
            }
            // (Clear of the street's own bed, which is left as it is.)
            let at = |s: &crate::services::Site, u: f32, v: f32| lerp(lerp(s.corners[0], s.corners[1], u), lerp(s.corners[3], s.corners[2], u), v);
            let spread = |g: &Game, s: &crate::services::Site| {
                let hs: Vec<f32> = [0.1f32, 0.5, 0.9].iter().flat_map(|&u| [0.2f32, 0.5, 0.9].map(|v| g.map.height(at(s, u, v)))).collect();
                hs.iter().fold(f32::MIN, |a, &b| a.max(b)) - hs.iter().fold(f32::MAX, |a, &b| a.min(b))
            };
            let k = g.services.len();
            g.build_service(kind, [28.0, 21.5]).unwrap();
            let s = g.services[k].clone();
            assert!(spread(&g, &s) < 0.02, "{kind:?}: {}", spread(&g, &s));
            // Level with its street, and the drawn ground with it.
            let (front, mid) = (at(&s, 0.5, 0.0), at(&s, 0.5, 0.5));
            assert!((g.map.height(mid) - g.map.height(front)).abs() < 0.02, "{kind:?}");
            assert!((g.map.ground.drawn().sample(mid) - g.map.height(mid)).abs() < 0.02, "{kind:?}");
        }
    }

    #[test]
    fn a_fairground_by_a_climbing_street_steps_at_its_retaining_wall() {
        let mut g = Game::open(9);
        g.map.water = Default::default();
        g.map.ground = crate::ground::Ground::flat(g.map.size());
        // The street climbs along x.
        let f = &mut g.map.ground.height;
        for j in 0..f.ny {
            for i in 0..f.nx {
                let x = f.pos(i, j)[0];
                f.set(i, j, crate::water::SHORE + 0.08 * (x - 20.0).max(0.0));
            }
        }
        g.net = Default::default();
        g.plots.clear();
        g.money = 1e6;
        g.build_way(&straight([20.0, 20.0], [36.0, 20.0]), crate::net::Way::Street, false);
        g.year_set(1900);
        let k = g.services.len();
        g.build_service(Service::CountyFair, [28.0, 21.5]).unwrap();
        let pf = g.pad_front(k).unwrap();
        let (first, last) = (pf.pts[0].1, pf.pts[pf.pts.len() - 1].1);
        // The street is below the pad at one end and above it at the other.
        assert!(first.min(last) < pf.pad - 0.08 && first.max(last) > pf.pad + 0.08, "{first} {} {last}", pf.pad);
        let look = g.map.ground.drawn();
        let (a, b) = (pf.pts[0].0, pf.pts[pf.pts.len() - 1].0);
        let e = norm(sub(b, a));
        let wide = dist(a, b);
        let (mut back, mut by_high, mut by_low) = (Vec::new(), Vec::new(), Vec::new());
        for j in 0..look.ny {
            for i in 0..look.nx {
                let p = look.pos(i, j);
                let (u, into) = (dot(sub(p, a), e) / wide, dot(sub(p, a), pf.inward));
                if !(0.1..=0.9).contains(&u) || !(0.0..=pf.depth).contains(&into) {
                    continue;
                }
                let h = look.at(i, j);
                let street = first + (last - first) * u;
                if into >= 0.8 {
                    back.push(h);
                } else if into <= 0.3 && street > pf.pad + 0.04 {
                    by_high.push(h);
                } else if into <= 0.3 && street < pf.pad - 0.04 {
                    by_low.push((h, street));
                }
            }
        }
        assert!(!back.is_empty() && !by_high.is_empty() && !by_low.is_empty());
        // Past its wall the site is drawn flat at the pad; where the street
        // is the higher, flat right up to it (no ramp down from the
        // street); where the pad is, held at the street's height under the
        // wall's top.
        assert!(back.iter().all(|h| (h - pf.pad).abs() < 0.005), "{back:?}");
        assert!(by_high.iter().all(|h| (h - pf.pad).abs() < 0.005), "{by_high:?}");
        assert!(by_low.iter().all(|(h, s)| (h - s).abs() < 0.02), "{by_low:?}");
    }

    #[test]
    fn the_fair_and_the_drive_in_close_and_leave_their_land() {
        let mut g = flat_town();
        assert!(g.landmark_locked(Service::DriveIn).is_some());
        let plots = g.plots.len();
        g.build_service(Service::CountyFair, [28.0, 21.5]).unwrap();
        staff(&mut g, Service::CountyFair);
        assert!(g.plots.len() < plots);
        // Gate money comes in August, and the town appeals more then.
        g.date_set(1900, 7);
        g.week -= 1;
        let (july, calm) = (g.civic_income(), g.civic_appeal());
        g.week += 1;
        assert!(g.fair_month() && g.civic_income() > july + 300.0 && g.civic_appeal() > calm + 0.05);
        g.year_set(1955);
        g.civic_week();
        assert!(g.services.iter().any(|s| s.kind == Service::CountyFair));
        assert!(g.landmark_locked(Service::CountyFair).is_some());
        g.year_set(FAIR_CLOSES);
        g.civic_week();
        assert!(g.services.is_empty() && g.plots.len() == plots, "{} plots, {plots} before", g.plots.len());
        assert!(g.log.last().unwrap().contains("free to build on"));
        // The drive-in, in its years, on the same land.
        g.year_set(1950);
        g.build_service(Service::DriveIn, [28.0, 21.5]).unwrap();
        staff(&mut g, Service::DriveIn);
        assert!(g.civic_income() > 25.0);
        g.year_set(1981);
        assert!(g.landmark_locked(Service::DriveIn).is_some());
        g.year_set(DRIVE_IN_CLOSES);
        g.civic_week();
        assert!(g.services.is_empty() && g.plots.len() == plots);
    }

    #[test]
    fn the_sanatorium_becomes_the_hospital() {
        let mut g = flat_town();
        g.year_set(1890);
        assert!(g.build_service(Service::Hospital, [28.0, 21.2]).is_err());
        g.build_service(Service::Sanatorium, [28.0, 21.2]).unwrap();
        g.year_set(1946);
        assert!(g.landmark_locked(Service::Sanatorium).is_some());
        g.year_set(HOSPITAL_YEAR - 1);
        g.civic_week();
        assert_eq!(g.services[0].kind, Service::Sanatorium);
        g.year_set(HOSPITAL_YEAR);
        g.civic_week();
        let s = &g.services[0];
        assert!(s.kind == Service::Hospital && s.sanatorium && g.behind(0) == 0);
        assert!(g.log.last().unwrap().contains("hospital"));
    }

    #[test]
    fn a_stadium_fills_as_far_as_the_roads_bring_its_crowd() {
        let mut g = flat_town();
        g.year_set(1905);
        assert!(g.landmark_locked(Service::Stadium).is_some());
        g.year_set(1960);
        g.build_service(Service::Stadium, [28.0, 21.5]).unwrap();
        staff(&mut g, Service::Stadium);
        let c = g.services[0].centre();
        let one_street = g.stadium_access(c);
        g.civic_week();
        let thin = g.civic_income();
        assert!(one_street < 0.3, "{one_street}");
        // A boulevard behind it brings the crowd, and the gate money.
        g.build_way(&straight([20.0, c[1] + 2.6], [36.0, c[1] + 2.6]), crate::net::Way::Boulevard, false);
        let wide = g.stadium_access(c);
        g.civic_week();
        assert!(wide > 2.0 * one_street && g.civic_income() > 2.0 * thin, "{one_street} {wide}");
        // Before the motor age the crowd walks or takes the streetcar.
        g.year_set(1912);
        assert!(g.stadium_access(c) > 0.9);
    }

    #[test]
    fn a_lighthouse_wants_the_shore() {
        let mut g = flat_town();
        assert!(g.build_service(Service::Lighthouse, [28.0, 21.2]).unwrap_err().contains("shore"));
    }

    #[test]
    fn town_names_are_made_up_and_steady() {
        let names: std::collections::HashSet<String> = (0..40).map(town_name).collect();
        assert!(names.len() > 25, "{names:?}");
        assert_eq!(town_name(7), town_name(7));
        assert!(names.iter().all(|n| n.len() >= 6 && n.chars().next().unwrap().is_uppercase()));
    }
}
