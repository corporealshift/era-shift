//! Three sizes of each service the town can't do without, and how many
//! people each looks after. Kyle: "let's make it three size tiers for
//! each".
//!
//! The bigger ones cost, employ and take to run just what the small ones
//! would for the same people (Kyle wants the money left as it is until he
//! has played): what they save is sites, and they reach further.
//!
//! Those near each other share the people between them. Each used to count
//! everyone within reach as its own, so in a crowded district a second
//! station did nothing for the first.

use crate::services::{Service, Site};

/// The sizes there are: small, middle, large.
pub const SIZES: u8 = 3;
/// How many small ones each size does the work of.
const ROOM: [f32; 3] = [1.0, 4.0, 12.0];
/// The same for the railway's goods, which a city has far more of.
const FREIGHT_ROOM: [f32; 3] = [1.0, 5.0, 20.0];
/// How much further each size reaches.
const FURTHER: [f32; 3] = [1.0, 1.4, 2.0];

/// The people a small one looks after within its reach. (Fire stations and
/// hospitals used to answer for any number.)
const POLICE_PEOPLE: f32 = 1000.0;
const FIRE_PEOPLE: f32 = 4000.0;
const SCHOOL_PUPILS: f32 = 300.0;
const HOSPITAL_PEOPLE: f32 = 5000.0;
/// The share of the town at school.
pub const PUPILS: f32 = 0.2;

impl Service {
    /// Whether it comes in three sizes.
    pub fn sized(self) -> bool {
        matches!(self, Service::Police | Service::Fire | Service::School | Service::Hospital | Service::Waterworks | Service::SewageWorks | Service::Depot | Service::FreightDepot)
    }

    /// What it's called in `size`.
    pub fn name_of(self, size: u8) -> &'static str {
        let names = match self {
            Service::Police => ["Police station", "Precinct house", "Police headquarters"],
            Service::Fire => ["Fire station", "Engine company house", "Central fire station"],
            Service::School => ["School", "High school", "School campus"],
            Service::Hospital => ["Hospital", "General hospital", "Medical centre"],
            Service::Waterworks => ["Waterworks", "City waterworks", "Regional waterworks"],
            Service::SewageWorks => ["Sewage works", "City sewage works", "Regional sewage works"],
            Service::Depot => ["Passenger depot", "Passenger station", "Central station"],
            Service::FreightDepot => ["Freight depot", "Goods station", "Freight terminal"],
            _ => return self.name(),
        };
        if size == 0 { self.name() } else { names[size.min(SIZES - 1) as usize] }
    }

    /// Its footprint in `size`: units along the front, and back from it.
    pub fn footprint(self, size: u8) -> (f32, f32) {
        match (self, size) {
            (_, 0) => (self.width(), self.depth()),
            (Service::Police | Service::Fire, 1) => (2.0, 2.0),
            (Service::Police | Service::Fire, _) => (3.0, 2.0),
            (Service::School | Service::Hospital, 1) => (3.0, 2.0),
            (Service::School | Service::Hospital, _) => (4.0, 2.0),
            (Service::Waterworks | Service::SewageWorks, 1) => (2.0, 2.0),
            (Service::Waterworks | Service::SewageWorks, _) => (4.0, 2.0),
            (Service::Depot, 1) => (3.0, 1.0),
            (Service::Depot, _) => (4.0, 2.0),
            (Service::FreightDepot, 1) => (3.0, 1.0),
            (Service::FreightDepot, _) => (5.0, 2.0),
            _ => (self.width(), self.depth()),
        }
    }

    /// The people a small one looks after (None: any number).
    fn people(self) -> Option<f32> {
        match self {
            Service::Police => Some(POLICE_PEOPLE),
            Service::Fire => Some(FIRE_PEOPLE),
            Service::School => Some(SCHOOL_PUPILS),
            Service::Hospital => Some(HOSPITAL_PEOPLE),
            _ => None,
        }
    }
}

impl Site {
    fn size(&self) -> usize {
        if self.kind.sized() { self.size.min(SIZES - 1) as usize } else { 0 }
    }

    /// How many small ones it does the work of.
    pub fn room(&self) -> f32 {
        if crate::parks::is_area(self.kind) {
            return self.area() / crate::parks::AREA_ROOM;
        }
        if self.kind == Service::FreightDepot { FREIGHT_ROOM[self.size()] } else { ROOM[self.size()] }
    }

    /// How much further than a small one it reaches.
    pub fn further(&self) -> f32 {
        FURTHER[self.size()]
    }

    /// What it's called.
    pub fn name(&self) -> &'static str {
        self.kind.name_of(self.size() as u8)
    }

    /// Upkeep a month, in 1885 dollars, before its technology and budget.
    pub fn upkeep(&self) -> f64 {
        self.kind.upkeep() * self.room() as f64
    }

    /// Minutes its crews or pupils travel (`Service::reach`).
    pub fn reach(&self) -> f32 {
        self.kind.reach() * self.further()
    }

    /// What it can look after, to go after its name and price.
    pub fn serves_note(&self) -> String {
        let staff = if self.kind.staff() > 0 { format!(", {} staff", self.staff_needed()) } else { String::new() };
        let room = match (self.kind, self.people()) {
            (Service::School, Some(n)) => format!("; room for {n:.0} pupils"),
            (_, Some(n)) => format!("; looks after {n:.0} people"),
            (Service::Depot, _) => format!("; handles {:.0} passengers a week", crate::rail::station_capacity(self)),
            (Service::FreightDepot, _) => format!("; handles {:.0} freight a week (reach {:.0})", crate::rail::station_capacity(self), crate::rail::station_reach(self)),
            _ if self.kind.sized() && self.size > 0 => format!("; does the work of {:.0} small ones", self.room()),
            _ => String::new(),
        };
        if self.staff > 0 { room } else { staff + &room }
    }

    /// The people it looks after when fully staffed (pupils, for a
    /// school); None for any number.
    pub fn people(&self) -> Option<f32> {
        self.kind.people().map(|n| n * self.room())
    }
}

/// A service at work this week, for sharing out the people it reaches.
pub(crate) struct AtWork {
    /// The people it can look after, as staffed (None: any number).
    pub people: Option<f32>,
    /// The plots it reaches, with how well for their distance (0 to 1).
    pub reached: Vec<(usize, f32)>,
}

/// Rounds of sharing: each moves people from the crowded ones to those
/// with room.
const ROUNDS: usize = 4;

/// How much of what its people need each of `sites` can do (0 to 1), all
/// of one service, with `load` the people on each plot: those who could
/// go to several are shared by the room in each and how near it is.
pub(crate) fn share_out(sites: &[AtWork], load: &[f32]) -> Vec<f32> {
    let mut eff = vec![1.0f32; sites.len()];
    if sites.iter().all(|s| s.people.is_none()) {
        return eff;
    }
    let mut pull: Vec<f32> = sites.iter().map(|s| s.people.unwrap_or(0.0)).collect();
    let mut all = vec![0.0f32; load.len()];
    for _ in 0..ROUNDS {
        all.iter_mut().for_each(|a| *a = 0.0);
        for (s, w) in sites.iter().zip(&pull) {
            for &(j, near) in &s.reached {
                all[j] += w * near;
            }
        }
        for (i, s) in sites.iter().enumerate() {
            let Some(room) = s.people else { continue };
            let here: f32 = s.reached.iter().filter(|&&(j, _)| all[j] > 0.0).map(|&(j, near)| load[j] * pull[i] * near / all[j]).sum();
            eff[i] = room / here.max(1.0);
        }
        for (w, e) in pull.iter_mut().zip(&eff) {
            *w *= e.clamp(0.25, 4.0).sqrt();
        }
    }
    eff.iter_mut().for_each(|e| *e = e.min(1.0));
    eff
}

#[cfg(test)]
mod tests {
    use crate::game::Game;
    use crate::geom::*;
    use crate::net::Way;
    use crate::plots::{BKind, Building, PlotState, Zone};
    use crate::route::Spot;
    use crate::services::Service;

    /// A close-built district in 1950, `each` people to a plot, with `n` of a
    /// service in a size, fully staffed, and how well its homes are covered.
    fn covered(kind: Service, size: u8, n: usize, each: u16, what: fn(&PlotState) -> f32) -> f32 {
        let mut g = Game::flat(9, [96.0, 96.0]);
        g.money = 1e9;
        g.year_set(1950);
        g.town.fire_unlocked = true;
        for y in [42.0, 46.0, 50.0, 54.0] {
            assert!(g.build_way(&straight([30.0, y], [60.0, y]), Way::Street, false).problem.is_none());
        }
        for x in [30.0, 60.0] {
            for y in [42.0, 46.0, 50.0] {
                assert!(g.build_way(&straight([x, y], [x, y + 4.0]), Way::Street, false).problem.is_none());
            }
        }
        for i in 0..n {
            g.build_sized(kind, size, [33.0 + 6.0 * i as f32, 40.8]).unwrap();
        }
        for p in g.plots.iter_mut() {
            let mut b = Building::new(BKind::Apartment, 0);
            (b.cap, b.occ) = (each, each);
            (p.building, p.zone) = (Some(b), Some(Zone::Res));
        }
        for s in g.services.iter_mut() {
            s.staff = s.staff_needed();
        }
        let idx = crate::near::Tick::new(&g);
        let spots: Vec<Option<Spot>> = g.plot_fronts(&idx);
        let site: Vec<Option<Spot>> = g.services.iter().map(|s| idx.ways.spot_near(&g.net, lerp(s.corners[0], s.corners[1], 0.5), 1.6)).collect();
        assert!(site.iter().all(|s| s.is_some()));
        g.cover_from(&site, &spots);
        g.plots.iter().map(|p| what(&p.st)).sum::<f32>() / g.plots.len() as f32
    }

    #[test]
    fn stations_near_each_other_share_the_load() {
        for (kind, each, what) in [(Service::Police, 20, (|s| s.police) as fn(&PlotState) -> f32), (Service::School, 30, |s| s.school), (Service::Fire, 100, |s| s.fire), (Service::Hospital, 100, |s| s.health)] {
            let (one, two, four) = (covered(kind, 0, 1, each, what), covered(kind, 0, 2, each, what), covered(kind, 0, 4, each, what));
            println!("{kind:?}: one {one:.2}, two {two:.2}, four {four:.2}");
            assert!(one < 0.5, "{kind:?}: one is crowded: {one}");
            assert!(two > 1.5 * one && four > 1.2 * two, "{kind:?}: {one} {two} {four}");
            // One of the middle size does the work of four.
            let middle = covered(kind, 1, 1, each, what);
            println!("  middle {middle:.2}");
            assert!((middle / four - 1.0).abs() < 0.35, "{kind:?}: {middle} {four}");
        }
    }
}
