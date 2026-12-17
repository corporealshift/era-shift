//! What a tall building needs: water pressure to its top floors, fire
//! ladders that reach them, roads and lines that bring its people in, and
//! (from 1918) somewhere for them to park. Short of any of them, builders
//! stop lower (`Game::height_limits`, in `floors_for`); what stands is
//! never touched (Kyle, 16 Dec: "Limit only"). Nothing up to
//! `EXEMPT_FLOORS` needs any of it.
//!
//! Pressure and ladders come from the waterworks and fire stations, and go
//! by how many eras behind they run; the roads, the streetcar and bus
//! lines and the depots around a plot each bring in so many people; and
//! parking garages (a service) and lots hold so many cars, shared out
//! among the tall buildings near them.

use crate::game::Game;
use crate::geom::*;
use crate::net::Way;
use crate::plots::{Building, Zone};
use crate::services::Service;
use crate::sim::Wants;

/// Buildings up to this high need nothing special.
pub const EXEMPT_FLOORS: u8 = 6;
/// How much of the height past `EXEMPT_FLOORS` pumps and ladders serve, by
/// how many eras behind they are.
pub const BEHIND_HEIGHT: [f32; 4] = [1.0, 0.5, 0.2, 0.0];
/// Roads, lines and depots this near a plot bring its people in (a depot
/// counts as transit as far: `Game::on_transit`).
pub const ACCESS_REACH: f32 = 8.0;
/// People a week a streetcar or bus line brings in along a street, and a
/// depot, before builders count it full.
pub const LINE_ROOM: f32 = 6000.0;
pub const DEPOT_ROOM: f32 = 6000.0;
/// Parking garages come, and tall buildings start to need parking.
pub const GARAGE_YEAR: i32 = 1918;
/// Cars a garage holds, and a parking lot for each unit of its area.
pub const GARAGE_CARS: f32 = 400.0;
pub const LOT_CARS: f32 = 30.0;
/// How far from a garage its cars' people walk (a lot:
/// `plots::PARKING_REACH`).
pub const GARAGE_REACH: f32 = 6.0;
/// The part of its upkeep a full garage's fees pay.
pub const GARAGE_FEES: f64 = 0.9;
/// How many of a tall building's people still drive with a line or a
/// depot at the door.
const BY_TRANSIT: f32 = 0.5;

/// What can hold a tall building down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tall {
    Water,
    Ladders,
    Access,
    Parking,
}

impl Tall {
    pub const ALL: [Tall; 4] = [Tall::Water, Tall::Ladders, Tall::Access, Tall::Parking];
}

/// What the waterworks and fire stations can do for a tall building on a
/// plot: the share of the height past `EXEMPT_FLOORS` each serves (0..1),
/// worked out each week (not saved: until then nothing is held down).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Served {
    pub known: bool,
    pub pressure: f32,
    pub ladders: f32,
    /// How much of the height past `EXEMPT_FLOORS` builders want here it
    /// can have (None: they want nothing tall), brought up to date every
    /// other month (`Game::tall_weeks`).
    pub height: Option<f32>,
}

/// Somewhere to park: a garage or a lot, how far it serves, how many cars
/// it holds, and how many of those the tall buildings near it take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Park {
    pub at: P,
    pub reach: f32,
    pub cars: f32,
    pub taken: f32,
    /// The garage's service (None: a lot).
    pub site: Option<usize>,
}

/// What's around the town for its tall buildings, worked out once for all
/// the plots looked at (`Game::around`): where their people can park, and
/// where the depots stand.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Around {
    pub parks: Vec<Park>,
    pub depots: Vec<P>,
}

impl Park {
    pub fn left(&self) -> f32 {
        (self.cars - self.taken).max(0.0)
    }
}

/// The part of service i's upkeep the town pays, if it's a garage: the
/// fuller, the less, its fees paying the rest.
pub fn garage_keep(parks: &[Park], i: usize) -> f64 {
    parks.iter().find(|p| p.site == Some(i)).map_or(1.0, |p| 1.0 - GARAGE_FEES * (p.taken / p.cars) as f64)
}

/// How much of the height past `EXEMPT_FLOORS` something this many eras
/// behind serves.
pub fn behind_height(behind: u8) -> f32 {
    BEHIND_HEIGHT[(behind as usize).min(BEHIND_HEIGHT.len() - 1)]
}

/// Cars each person living or working in a building of this zone leaves
/// near it, once everyone who'll ever drive does.
pub fn car_rate(zone: Zone) -> f32 {
    match zone {
        Zone::Res => 0.12,
        Zone::Com => 0.25,
        Zone::Ind => 0.08,
        Zone::Farm => 0.0,
    }
}

/// The length of a way within `r` of `c`.
fn length_near(bz: &Bez, c: P, r: f32) -> f32 {
    let len = length(bz);
    let n = (len / 0.5).ceil().max(1.0) as usize;
    let hit = (0..n).filter(|&i| dist(eval(bz, (i as f32 + 0.5) / n as f32), c) <= r).count();
    len * hit as f32 / n as f32
}

impl Game {
    /// Whether a parking garage stands within reach.
    pub fn garage_near(&self, at: P) -> bool {
        self.services.iter().any(|s| s.kind == Service::Garage && dist(s.centre(), at) <= GARAGE_REACH)
    }

    /// Cars the floors of `b` past `EXEMPT_FLOORS` bring, one of them
    /// (`floors` 1) or all; the first few floors' park on the street and
    /// in small lots.
    fn cars_of(&self, b: &Building, floors: f32, transit: bool) -> f32 {
        let a_floor = b.cap as f32 / b.floors.max(1) as f32;
        a_floor * floors * crate::era::car_share(self.year_f()) * car_rate(b.zone()) * if transit { BY_TRANSIT } else { 1.0 }
    }

    pub fn around(&self) -> Around {
        let depots = self.depot_spots();
        Around { parks: self.parks_by(&depots), depots }
    }

    /// Where the tall buildings' people can park, with those standing
    /// parked: each takes the room nearest it first.
    pub fn parks(&self) -> Vec<Park> {
        self.parks_by(&self.depot_spots())
    }

    fn parks_by(&self, depots: &[P]) -> Vec<Park> {
        if self.year() < GARAGE_YEAR {
            return Vec::new();
        }
        let garages = self.services.iter().enumerate().filter(|(_, s)| s.kind == Service::Garage);
        let mut out: Vec<Park> = garages.map(|(i, s)| Park { at: s.centre(), reach: GARAGE_REACH, cars: GARAGE_CARS, taken: 0.0, site: Some(i) }).collect();
        out.extend(self.plots.iter().filter(|p| p.parking).map(|p| Park { at: p.centre, reach: crate::plots::PARKING_REACH, cars: LOT_CARS * p.area(), taken: 0.0, site: None }));
        if out.is_empty() {
            return out;
        }
        for (k, p) in self.plots.iter().enumerate() {
            let Some(b) = p.building.filter(|b| b.floors > EXEMPT_FLOORS && !b.abandoned) else { continue };
            let mut cars = self.cars_of(&b, (b.floors - EXEMPT_FLOORS) as f32, self.on_transit(k, depots));
            let mut near: Vec<(f32, usize)> = out.iter().enumerate().map(|(i, q)| (dist(q.at, p.centre), i)).filter(|&(d, i)| d <= out[i].reach).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, i) in near {
                let n = cars.min(out[i].left());
                out[i].taken += n;
                cars -= n;
            }
        }
        out
    }

    /// How many more people a week the roads, lines and depots around `c`
    /// could bring in: what they carry, less those driving and riding on
    /// them now. Two lines side by side carry twice what one does; one
    /// that only comes part of the way past counts for that part.
    pub fn access_left(&self, c: P, depots: &[P]) -> f32 {
        let cs = crate::era::car_share(self.year_f());
        let mut left = 0.0;
        let mut near = Vec::new();
        self.net.ways().around(c, ACCESS_REACH, &mut near);
        for s in near {
            let g = &self.net.segs[s];
            if g.way == Way::Rail {
                continue;
            }
            let bz = self.net.bez(s);
            // (A way runs inside the box round its four points.)
            let far = |i: usize| bz.iter().all(|q| q[i] < c[i] - ACCESS_REACH) || bz.iter().all(|q| q[i] > c[i] + ACCESS_REACH);
            if far(0) || far(1) {
                continue;
            }
            let share = length_near(&bz, c, ACCESS_REACH) / (2.0 * ACCESS_REACH);
            let line = if g.tram || g.bus { LINE_ROOM } else { 0.0 };
            left += share * (cs * crate::route::capacity_of(g) + line - g.vol - g.riders);
        }
        left + depots.iter().filter(|&&d| dist(d, c) < ACCESS_REACH).count() as f32 * DEPOT_ROOM
    }

    /// How high builders can go with `b` on plot k for each thing a tall
    /// building needs (`Tall::ALL`), as things stand. Nothing holds it down until the town's services have
    /// been worked out.
    pub fn height_limits(&self, k: usize, b: &Building, around: &Around) -> [u8; 4] {
        let p = &self.plots[k];
        let top = self.most_here(k, b).1;
        if !p.st.served.known || top <= EXEMPT_FLOORS {
            return [u8::MAX; 4];
        }
        let up = |floors: f32| EXEMPT_FLOORS.saturating_add(floors.clamp(0.0, 200.0) as u8);
        let share = |s: f32| up(((top - EXEMPT_FLOORS) as f32 * s).round());
        let ladders = if self.town.fire_unlocked { share(p.st.served.ladders) } else { u8::MAX };
        let a_floor = b.kind.per_floor() * b.plots();
        let access = up(self.access_left(p.centre, &around.depots) / a_floor);
        let parking = if self.year() >= GARAGE_YEAR {
            let one = Building { floors: 1, cap: a_floor.round() as u16, ..*b };
            let cars = self.cars_of(&one, 1.0, self.on_transit(k, &around.depots));
            let left: f32 = around.parks.iter().filter(|q| dist(q.at, p.centre) <= q.reach).map(Park::left).sum();
            up(left / cars.max(0.01))
        } else {
            u8::MAX
        };
        [share(p.st.served.pressure), ladders, access, parking]
    }

    /// The least of the limits, and what sets it.
    pub fn height_limit(&self, k: usize, b: &Building, around: &Around) -> (u8, Tall) {
        let l = self.height_limits(k, b, around);
        (0..4).map(|i| (l[i], Tall::ALL[i])).min_by_key(|x| x.0).unwrap()
    }

    /// What would get plot k more of what it's short of, for its card and
    /// the news.
    pub fn tall_fix(&self, k: usize, need: Tall) -> String {
        let p = &self.plots[k];
        let have = |s: Service| self.services.iter().any(|x| x.kind == s);
        match need {
            Tall::Water if p.st.water <= 0.0 => if have(Service::Waterworks) { "no waterworks' mains reach here: build one nearer" } else { "there's no water pressure: build a waterworks" }.into(),
            Tall::Water if p.st.water < 0.95 => format!("the waterworks can only keep up {:.0}% of the water wanted: build another, or bring them up to date", p.st.water * 100.0),
            Tall::Water => "the waterworks' pumps are behind the times: bring them up to date".into(),
            Tall::Ladders if !have(Service::Fire) => "there's no fire station: build one".into(),
            Tall::Ladders if p.st.served.ladders <= 0.0 && p.st.fire <= 0.0 => "no fire station's ladders reach here: build one nearer".into(),
            Tall::Ladders => "the fire station's ladders are behind the times: bring it up to date".into(),
            Tall::Access if self.year() < crate::era::SHIFT_YEAR => "only a streetcar line or a depot brings that many people in: run a line here, or another beside it".into(),
            Tall::Access => "the roads and lines around can't bring in more people: run a streetcar or bus line, or widen the roads".into(),
            Tall::Parking => format!("there's nowhere near for its people to park: build a parking garage within {GARAGE_REACH:.0} units"),
        }
    }

    /// What builders would put up big on plot k, and how high the town
    /// wants it: offices on a shop plot from 1890, blocks of homes on a
    /// homes plot.
    pub fn tall_wanted(&self, k: usize, want: &Wants) -> Option<(Building, u8)> {
        self.tall_on(k, want, || self.front_way(k))
    }

    /// `tall_wanted`, on the kind of road `way` finds.
    fn tall_on(&self, k: usize, want: &Wants, way: impl FnOnce() -> Option<Way>) -> Option<(Building, u8)> {
        let p = &self.plots[k];
        // Nothing that could go past `EXEMPT_FLOORS` goes up on land this
        // cheap (and finding a plot's road takes time).
        if p.st.land_value + want.lift < crate::sim::LV_TALL {
            return None;
        }
        // (What already stands tall stays as it is.)
        if p.historic || p.parking || p.green || p.building.is_some_and(|b| b.kind.big() && !b.held_low()) || !matches!(way(), Some(Way::Avenue | Way::Boulevard)) {
            return None;
        }
        let b = self.tall_kind(k, want)?;
        let floors = self.floors_wanted(k, &b, want);
        (floors > EXEMPT_FLOORS).then_some((b, floors))
    }

    /// How much of the height wanted on plot k (`tall_wanted`) it can have
    /// (1: all of it), for the overlay.
    fn tall_share(&self, k: usize, (b, floors): (Building, u8), want: &Wants) -> f32 {
        let limit = self.height_limit(k, &b, &want.around).0.min(floors);
        (limit - EXEMPT_FLOORS) as f32 / (floors - EXEMPT_FLOORS) as f32
    }

    /// For plot k's card: how high builders would go and what holds them
    /// lower.
    pub fn tall_lines(&self, k: usize) -> Vec<String> {
        let want = self.wants();
        let Some((b, floors)) = self.tall_wanted(k, &want) else { return Vec::new() };
        let limits = self.height_limits(k, &b, &want.around);
        let mut held: Vec<(u8, Tall)> = limits.into_iter().zip(Tall::ALL).filter(|l| l.0 < floors).collect();
        held.sort_by_key(|l| l.0);
        let Some(&(least, _)) = held.first() else { return Vec::new() };
        let mut out = vec![format!("Builders would go to {floors} floors here, but stop at {least}:")];
        out.extend(held.iter().map(|&(l, need)| format!("\u{2013} at {l}, as {}", self.tall_fix(k, need))));
        out
    }

    /// Every other month: how much of the height builders want each plot
    /// can have, for the overlay. `fronts`: where each meets the roads.
    pub(crate) fn tall_weeks(&mut self, fronts: &[Option<crate::route::Spot>]) {
        if !self.week.is_multiple_of(4) {
            return;
        }
        let want = self.wants();
        let shares = crate::par::map(self.plots.len(), 256, |k| self.tall_on(k, &want, || fronts[k].map(|s| self.net.segs[s.seg].way)).map(|w| self.tall_share(k, w, &want)));
        for (p, s) in self.plots.iter_mut().zip(shares) {
            p.st.served.height = s;
        }
    }

    /// January, every other year: what keeps the town's builders lowest,
    /// if it holds down three plots or more.
    pub(crate) fn tall_news(&mut self) {
        if !self.new_year() || self.year() % 2 != 0 {
            return;
        }
        let want = self.wants();
        if want.town <= 0.0 {
            return;
        }
        // By what holds them: how many, and the plot that loses most.
        let mut held = [(0usize, 0u8, 0usize, 0u8); 4];
        for k in 0..self.plots.len() {
            if self.plots[k].st.land_value < 0.5 {
                continue;
            }
            let Some((b, floors)) = self.tall_wanted(k, &want) else { continue };
            let (l, need) = self.height_limit(k, &b, &want.around);
            if l < floors {
                let h = &mut held[need as usize];
                h.0 += 1;
                if floors - l > h.1 {
                    (h.1, h.2, h.3) = (floors - l, k, floors);
                }
            }
        }
        let Some((i, &(n, lost, k, floors))) = held.iter().enumerate().max_by_key(|(_, h)| h.0) else { return };
        if n < 3 {
            return;
        }
        let fix = self.tall_fix(k, Tall::ALL[i]);
        let at = self.place_name(self.plots[k].centre);
        self.say(&format!("Builders at {at} would go up to {floors} floors but stop at {}: {fix}.", floors - lost));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plots::BKind;
    use crate::Map;

    /// A flat town in `year`, a boulevard with a bus or tram between two
    /// avenues, on dear, desirable land zoned for shops, its services as
    /// good as can be (nothing built), and the plot in the middle.
    fn town(year: i32) -> (Game, usize) {
        let mut g = Game::on(Map::flat(9, [128.0, 128.0]));
        g.own_all();
        g.money = 1e9;
        g.year_set(1915);
        for (y, way) in [(43.0, Way::Avenue), (51.0, Way::Boulevard), (59.0, Way::Avenue)] {
            assert!(g.build_way(&straight([44.0, y], [80.0, y]), way, false).problem.is_none());
        }
        for x in [44.0, 62.0, 80.0] {
            for (a, b) in [(43.0, 51.0), (51.0, 59.0)] {
                g.build_way(&straight([x, a], [x, b]), Way::Street, false);
            }
        }
        g.year_set(year);
        g.town.fire_unlocked = true;
        for s in g.net.segs.iter_mut().filter(|s| s.way == Way::Boulevard) {
            s.tram = true;
        }
        for p in g.plots.iter_mut() {
            p.zone = Some(Zone::Com);
            p.st.linked = true;
            (p.st.desir, p.st.land_value) = (1.0, 1.0);
            p.st.water = 1.0;
            p.st.served = Served { known: true, pressure: 1.0, ladders: 1.0, height: None };
        }
        let k = (0..g.plots.len()).filter(|&k| g.front_way(k) == Some(Way::Boulevard)).min_by(|&a, &b| dist(g.plots[a].centre, [56.0, 50.0]).total_cmp(&dist(g.plots[b].centre, [56.0, 50.0]))).unwrap();
        (g, k)
    }

    fn office(g: &Game, wide: u8, deep: u8) -> Building {
        let mut b = Building::new(BKind::Office, 3);
        (b.style, b.wide, b.deep) = (g.style_now(), wide, deep);
        b
    }

    fn all(g: &Game) -> Wants {
        Wants { res: 2.0, com: 2.0, office: 2.0, town: 1.0, around: g.around(), ..Default::default() }
    }

    fn garage(g: &mut Game, at: P) {
        let y = g.year();
        g.build_service(Service::Garage, at).unwrap_or_else(|e| panic!("{y} at {at:?}: {e}"));
        // (Laying it out again drops what the plots were given.)
        for p in g.plots.iter_mut() {
            p.st.served = Served { known: true, pressure: 1.0, ladders: 1.0, height: None };
        }
    }

    #[test]
    fn each_thing_a_tower_needs_holds_it_down_when_its_missing() {
        let (mut g, k) = town(1910);
        let b = office(&g, 4, 3);
        let wanted = g.floors_wanted(k, &b, &all(&g));
        assert!(wanted > 15, "{wanted}");
        assert_eq!(g.floors_for(k, &b, &all(&g)), wanted, "well served, as high as they like (no parking needed yet)");
        // An era behind, half the height past six; three, none of it.
        for (share, behind) in BEHIND_HEIGHT.into_iter().zip(0..) {
            g.plots[k].st.served.ladders = behind_height(behind);
            let top = b.top_floors();
            assert_eq!(g.height_limit(k, &b, &g.around()).0, 6 + ((top - 6) as f32 * share).round() as u8);
        }
        assert_eq!((g.height_limit(k, &b, &g.around()), g.floors_for(k, &b, &all(&g))), ((6, Tall::Ladders), 6));
        // Before there can be a fire station, no one misses it.
        g.town.fire_unlocked = false;
        assert_eq!(g.floors_for(k, &b, &all(&g)), wanted);
        g.plots[k].st.served.pressure = 0.0;
        assert_eq!(g.height_limit(k, &b, &g.around()), (6, Tall::Water));
        g.plots[k].st.served.pressure = 1.0;
        // No line: in the horse age nothing else brings them in.
        for s in g.net.segs.iter_mut() {
            s.tram = false;
        }
        assert_eq!(g.height_limit(k, &b, &g.around()), (6, Tall::Access));
        // What isn't tall never needs any of it.
        g.plots[k].st.served = Served { known: true, ..Default::default() };
        let low = Building::new(BKind::Shop, 0);
        assert_eq!(g.floors_for(k, &low, &all(&g)), g.floors_wanted(k, &low, &all(&g)));
    }

    #[test]
    fn a_standing_tower_is_left_alone_when_its_services_fall_behind() {
        let (mut g, k) = town(1930);
        let mut b = office(&g, 2, 3);
        b.floors = 25;
        b.cap = b.level_cap();
        b.occ = b.cap;
        g.plots[k].building = Some(b);
        for p in g.plots.iter_mut() {
            p.st.served = Served { known: true, ..Default::default() };
        }
        let mut rng = crate::sim::Rng(5);
        for _ in 0..40 {
            g.densify(&mut || 0.01);
            g.merge_plots_wanting(&mut rng, &all(&g.clone()));
        }
        let now = g.plots.iter().filter_map(|p| p.building).find(|b| b.floors == 25).expect("it stands");
        assert_eq!((now.cap, now.occ), (b.cap, b.occ));
    }

    #[test]
    fn offices_held_low_are_rebuilt_higher_once_they_can_be_served() {
        let (mut g, k) = town(1975);
        let at = g.plots[k].centre;
        garage(&mut g, [at[0] + 4.0, at[1] - 1.0]);
        let k = (0..g.plots.len()).filter(|&k| g.beside(k, &crate::lots::Joins::new(&g.plots), |_| true).is_some()).min_by(|&a, &b| dist(g.plots[a].centre, at).total_cmp(&dist(g.plots[b].centre, at))).unwrap();
        let mut low = office(&g, 2, 1);
        low.floors = EXEMPT_FLOORS;
        low.cap = low.level_cap();
        low.occ = low.cap;
        low.age_weeks = 2000;
        assert!(low.held_low());
        for p in g.plots.iter_mut() {
            p.st.served.ladders = 0.0;
        }
        let (a, b) = (k, g.beside(k, &crate::lots::Joins::new(&g.plots), |_| true).unwrap());
        g.plots[a] = crate::lots::joined(&g.plots[a], &g.plots[b]).unwrap();
        g.plots[a].building = Some(low);
        g.plots.remove(b);
        g.town.stats.pop = 60_000;
        g.town.stats.jobs = 40_000;
        g.town.stats.employed = 40_000;
        let tall = |g: &Game| g.plots.iter().filter_map(|p| p.building).filter(|b| b.kind == BKind::Office).map(|b| (b.floors, b.cap)).max().unwrap();
        // (Its ladders reach no higher: there's nothing to gain.)
        let mut g2 = g.clone();
        for p in g.plots.iter_mut() {
            p.st.served.ladders = 1.0;
        }
        for _ in 0..200 {
            g.densify(&mut || 0.001);
            g2.densify(&mut || 0.001);
        }
        assert_eq!(tall(&g2), (low.floors, low.cap));
        assert!(tall(&g).0 >= low.usual_floors() && tall(&g).1 > low.cap, "{:?}", tall(&g));
    }

    #[test]
    fn garages_hold_so_many_cars_and_towers_share_them() {
        let (mut g, k) = town(1965);
        let b = office(&g, 2, 3);
        assert_eq!(g.height_limit(k, &b, &g.around()), (6, Tall::Parking));
        assert!(g.tall_fix(k, Tall::Parking).contains("garage"));
        let at = g.plots[k].centre;
        garage(&mut g, [at[0] + 4.0, at[1] - 1.0]);
        let k = (0..g.plots.len()).min_by(|&a, &b| dist(g.plots[a].centre, at).total_cmp(&dist(g.plots[b].centre, at))).unwrap();
        let parks = g.parks();
        assert_eq!((parks.len(), parks[0].taken), (1, 0.0));
        assert_eq!(g.height_limit(k, &b, &g.around()).0, b.top_floors(), "a garage is enough for one good tower");
        let one = g.height_limits(k, &b, &g.around())[3];
        // One goes up, and leaves less for the next.
        let mut up = b;
        up.floors = 30;
        up.cap = up.level_cap();
        g.plots[k].building = Some(up);
        let parks = g.parks();
        assert!(parks[0].taken > 100.0 && parks[0].taken <= GARAGE_CARS, "{parks:?}");
        let next = g.height_limits(k, &b, &g.around())[3];
        assert!(next < one, "{next} {one}");
        // The fuller, the less it costs to keep.
        let i = parks[0].site.unwrap();
        assert!(garage_keep(&parks, i) < 1.0 && garage_keep(&parks, 99) == 1.0);
        assert!(g.site_upkeep(i) < crate::calendar::weekly(Service::Garage.upkeep()));
        // Its neighbours can park too, whatever road they're on.
        assert!(g.car_ready_at(g.plots[k].centre, None));
    }

    #[test]
    fn a_full_line_holds_towers_down_until_another_runs_beside_it() {
        let (mut g, k) = town(1910);
        let at = g.plots[k].centre;
        let empty = g.access_left(at, &[]);
        assert!((0.8 * LINE_ROOM..1.5 * LINE_ROOM).contains(&empty), "{empty}");
        for s in g.net.segs.iter_mut().filter(|s| s.tram) {
            s.riders = LINE_ROOM;
        }
        let b = office(&g, 4, 3);
        assert!(g.access_left(at, &[]) < 1.0);
        assert_eq!(g.height_limit(k, &b, &g.around()), (6, Tall::Access));
        for s in g.net.segs.iter_mut().filter(|s| s.way == Way::Street) {
            s.tram = true;
        }
        assert_eq!(g.height_limit(k, &b, &g.around()).0, b.top_floors());
        // In the motor age jammed roads use up what the lines could bring.
        let (mut g, k) = town(1965);
        let before = g.access_left(g.plots[k].centre, &[]);
        for s in g.net.segs.iter_mut().filter(|s| s.way == Way::Boulevard) {
            s.vol = 3000.0;
        }
        assert!(g.access_left(g.plots[k].centre, &[]) < before - 2500.0);
    }

    #[test]
    fn the_card_says_what_to_do() {
        let (mut g, k) = town(1965);
        g.town.stats.pop = 50_000;
        g.plots[k].st.served.ladders = 0.5;
        let w = Wants { office: 2.0, ..all(&g) };
        let (b, floors) = g.tall_wanted(k, &w).expect("offices wanted");
        assert!(floors > 20);
        assert_eq!(g.tall_share(k, (b, floors), &w), 0.0, "nowhere to park");
        for need in Tall::ALL {
            assert!(!g.tall_fix(k, need).is_empty());
        }
        // One line for how high, then one for each thing that's short.
        g.town.stats.jobs = 20_000;
        g.town.stats.employed = 20_000;
        for k in (0..g.plots.len()).step_by(9) {
            let mut b = Building::new(BKind::Tenement, 0);
            (b.cap, b.occ) = (60_000, 60_000);
            g.plots[k].building = Some(b);
        }
        g.plots[k].building = None;
        let lines = g.tall_lines(k);
        assert!(lines.len() >= 3 && lines[0].ends_with("but stop at 6:"), "{lines:?}");
        assert!(lines[1].contains("garage") && lines.iter().filter(|l| l.contains("Builders")).count() == 1, "{lines:?}");
    }
}
