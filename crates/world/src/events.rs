//! Special offers, as the tile game's events.rs: a deal the town can take
//! or turn down. Each comes once, when the town meets its conditions, and
//! trades a gain now for a cost that often only shows in a later era. And
//! the news of the crash and the Depression.

use crate::era;
use crate::game::Game;
use crate::geom::*;
use crate::net::Way;
use crate::plots::Zone;
use crate::services::{self, Service, Site};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum OfferKind {
    SteelWorks,
    RailYard,
    StreetcarFranchise,
    WorldsFair,
    Asylum,
    Highway,
    PublicWorks,
    /// An electric company builds and runs a coal plant, keeping the rates.
    PowerFranchise,
    AirportGrant,
    UrbanRenewal,
    OfficePark,
    HistoricGrant,
    TransitRevival,
    /// Demand-driven facility expansion offers (`annex.rs`, issue #13).
    GrowDepot,
    GrowFreight,
    GrowPort,
    GrowAirport,
}

/// An offer on the table: what, where (a landmark's site, or the
/// highway's line), and the week it was made.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Offer {
    pub kind: OfferKind,
    pub site: Option<Site>,
    pub line: Option<[P; 2]>,
    #[serde(alias = "month")]
    pub week: u32,
    /// Town cost share on accept for dynamic facility-growth offers (format 13).
    #[serde(default, deserialize_with = "crate::save::since_13", serialize_with = "crate::save::write_since_13")]
    pub cost: f64,
    /// Dynamic offer summary for facility-growth offers (format 13).
    #[serde(default, deserialize_with = "crate::save::since_13", serialize_with = "crate::save::write_since_13")]
    pub detail: String,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Offers {
    /// A streetcar company runs the lines and keeps the fares.
    pub franchise: bool,
    pub open: Option<Offer>,
    pub made: Vec<OfferKind>,
    pub taken: Vec<OfferKind>,
    pub fair_until: Option<u32>,
    pub relief_until: Option<u32>,
    #[serde(default)]
    pub office_park_until: Option<u32>,
    #[serde(default)]
    pub transit_revival_until: Option<u32>,
    /// Earliest week each repeatable facility-growth offer kind may ask again (format 13).
    #[serde(default, deserialize_with = "crate::save::since_13", serialize_with = "crate::save::write_since_13")]
    pub growth_cooldown: Vec<(OfferKind, u32)>,
}

/// Weeks an unanswered offer stays open (ticks, as it was months); a
/// world's fair runs (eighteen months of the calendar); the fairground's
/// cleanup.
pub const OFFER_WEEKS: u32 = 6;
pub const FAIR_WEEKS: u32 = crate::calendar::weeks_in(18);
pub const FAIR_CLEANUP: f64 = 4000.0;
/// Federal relief: jobs for the jobless, the weeks it runs (three years:
/// it lasts its part of the Depression however long a tick is), the grant
/// a week and what the town puts up.
pub const RELIEF_JOBS: u32 = 150;
pub const RELIEF_WEEKS: u32 = crate::calendar::weeks_in(36);
pub const RELIEF_GRANT: f64 = 150.0;
pub const RELIEF_STAKE: f64 = 1500.0;
/// Streetcar track a franchise lays (units).
pub const FRANCHISE_TRACK: f32 = 40.0;
/// Mid/late-era special offers: ten years of the calendar each.
pub const OFFICE_PARK_WEEKS: u32 = crate::calendar::weeks_in(120);
pub const OFFICE_PARK_INCOME: f64 = 220.0;
pub const OFFICE_PARK_COST: f64 = 1800.0;
pub const TRANSIT_REVIVAL_WEEKS: u32 = crate::calendar::weeks_in(120);
pub const TRANSIT_REVIVAL_COST: f64 = 1200.0;
pub const URBAN_RENEWAL_GRANT: f64 = 2500.0;
pub const HISTORIC_GRANT_BONUS: f64 = 1500.0;

impl OfferKind {
    pub const ALL: [OfferKind; 13] = [OfferKind::RailYard, OfferKind::StreetcarFranchise, OfferKind::SteelWorks, OfferKind::Asylum, OfferKind::WorldsFair, OfferKind::Highway, OfferKind::PublicWorks, OfferKind::PowerFranchise, OfferKind::AirportGrant, OfferKind::UrbanRenewal, OfferKind::OfficePark, OfferKind::HistoricGrant, OfferKind::TransitRevival];

    pub fn landmark(self) -> Option<Service> {
        match self {
            OfferKind::RailYard => Some(Service::RailYard),
            OfferKind::SteelWorks => Some(Service::SteelWorks),
            OfferKind::Asylum => Some(Service::Asylum),
            OfferKind::WorldsFair => Some(Service::Fairground),
            _ => None,
        }
    }

    pub fn is_growth(self) -> bool {
        matches!(self, OfferKind::GrowDepot | OfferKind::GrowFreight | OfferKind::GrowPort | OfferKind::GrowAirport)
    }

    pub fn title(self) -> &'static str {
        match self {
            OfferKind::SteelWorks => "A steel company wants to build here",
            OfferKind::RailYard => "The railway proposes a freight yard",
            OfferKind::StreetcarFranchise => "A streetcar company seeks a franchise",
            OfferKind::WorldsFair => "The town could host a world's fair",
            OfferKind::Asylum => "The state is looking for an asylum site",
            OfferKind::Highway => "The state will build a highway through town",
            OfferKind::PublicWorks => "Washington offers public-works relief",
            OfferKind::PowerFranchise => "An electric company seeks a franchise",
            OfferKind::AirportGrant => "Washington offers to help build an airport",
            OfferKind::UrbanRenewal => "Washington offers urban renewal funds",
            OfferKind::OfficePark => "A regional office park wants to open here",
            OfferKind::HistoricGrant => "State preservationists offer a heritage grant",
            OfferKind::TransitRevival => "The state offers a transit modernisation match",
            OfferKind::GrowDepot => "The railway asks for land to expand the passenger station",
            OfferKind::GrowFreight => "The railway asks for land to add a freight siding",
            OfferKind::GrowPort => "The shipping line asks for land to expand the port",
            OfferKind::GrowAirport => "The airlines ask for land to expand the airport",
        }
    }

    /// (what you get now, what it may cost later)
    pub fn terms(self) -> (&'static str, &'static str) {
        match self {
            OfferKind::SteelWorks => (
                "A steel works by the railway: 160 jobs and good taxes, at no cost to the town.",
                "Heavy smoke for 7 units around, and a fire risk for its neighbours that grows with its workforce.",
            ),
            OfferKind::RailYard => (
                "A freight yard by the main line: 60 jobs, and mills nearby ship by rail as if by a depot.",
                "Once cars arrive (1915) the yard becomes a barrier: land within 2 units loses desirability.",
            ),
            OfferKind::StreetcarFranchise => (
                "The company lays about 40 units of streetcar track along your busiest streets, free, and runs it.",
                "The company keeps the fares. When cars come it goes bust, and from 1916 the town pays to keep the track.",
            ),
            OfferKind::WorldsFair => (
                "Eighteen months of visitors: $450 a month, new residents, and a lift in desirability for 6 units around.",
                "A $4,000 cleanup bill when it closes, and a derelict fairground that blights its block until you clear it.",
            ),
            OfferKind::Asylum => ("50 steady state jobs and $160 a month from the state, for ever.", "Nobody wants to live next to it: land within 4 units loses a lot of desirability."),
            OfferKind::Highway => (
                "A federal highway across the whole map: a wide, fast road, paid for by the state.",
                "It goes straight through: every building in its path is demolished and its people displaced.",
            ),
            OfferKind::PublicWorks => (
                "For three years federal money employs up to 150 of the town's jobless and pays the town $150 a month.",
                "The town must put up $1,500 now, and when the programme ends the jobs go with it.",
            ),
            OfferKind::PowerFranchise => (
                "The company builds a coal-fired power station and runs it: electric light for every building its lines reach, at no cost to the town.",
                "It keeps the rates and builds nothing more as the town grows; more power is up to the town. Buying it out costs 60% of a new plant.",
            ),
            OfferKind::AirportGrant => (
                "Under the Federal Airport Act the government pays half of the town's first airport, wherever the town builds it.",
                "The town pays the other half, and the airport's upkeep; the offer lapses in 1970.",
            ),
            OfferKind::UrbanRenewal => (
                "Federal grant clears up to six blighted old blocks, awards $2,500, and spurs new housing demand.",
                "Existing non-historic dilapidated buildings on those blocks are demolished right away.",
            ),
            OfferKind::OfficePark => (
                "Local development deal brings $220 a month in commercial revenue for ten years.",
                "Costs $1,800 up front for municipal infrastructure hookups.",
            ),
            OfferKind::HistoricGrant => (
                "A $1,500 state heritage grant restores the condition of buildings protected in your historic districts.",
                "Requires active historic districts; no recurring municipal obligations.",
            ),
            OfferKind::TransitRevival => (
                "Halves the upkeep of all streetcar and bus lines for ten years to coax commuters out of traffic.",
                "Requires $1,200 in matching municipal funds up front.",
            ),
            OfferKind::GrowDepot => (
                "Adds an extra covered platform beside the crowded passenger station, lifting capacity and reach.",
                "Takes town land beside the tracks and adds modest station upkeep; if declined, they will ask again later.",
            ),
            OfferKind::GrowFreight => (
                "Adds a freight siding and goods shed beside the busy depot, easing rail bottlenecks and adding rail jobs.",
                "Takes town land beside the tracks and adds modest upkeep; if declined, congestion stays until you expand.",
            ),
            OfferKind::GrowPort => (
                "Adds a new waterfront berth or port warehouse beside the busy dock, boosting trade reach and dock jobs.",
                "Takes waterfront or dockside land and adds modest upkeep; if declined, shipping stays crowded.",
            ),
            OfferKind::GrowAirport => (
                "Adds a terminal wing or second runway beside the busy airport, raising passenger capacity, landing fees, and airline routes.",
                "Takes adjacent land, adds upkeep, and extra runways carry aircraft noise nearby.",
            ),
        }
    }
}

impl Game {
    /// The middle of the town's homes.
    pub fn town_centre(&self) -> Option<P> {
        let homes: Vec<P> = self.plots.iter().filter(|p| p.building.is_some_and(|b| b.zone() == Zone::Res)).map(|p| p.centre).collect();
        (!homes.is_empty()).then(|| mul(homes.iter().fold([0.0, 0.0], |a, &q| add(a, q)), 1.0 / homes.len() as f32))
    }

    /// Sites a landmark could stand on: beside the town's roads, on open
    /// land the town owns.
    pub fn landmark_sites(&self, kind: Service) -> Vec<Site> {
        self.landmark_sites_in(kind, &crate::near::Tick::new(self))
    }

    /// `landmark_sites`, by an index of the town as it stands.
    fn landmark_sites_in(&self, kind: Service, idx: &crate::near::Tick) -> Vec<Site> {
        let mut out: Vec<Site> = Vec::new();
        let g = self;
        for (s, sg) in self.net.segs.iter().enumerate() {
            if !matches!(sg.way, Way::Street | Way::Avenue | Way::Boulevard | Way::Lane) {
                continue;
            }
            let bz = self.net.bez(s);
            let l = length(&bz);
            let n = (l / 1.5).floor() as usize;
            for i in 1..n.max(1) {
                let t = i as f32 / n.max(1) as f32;
                let q = eval(&bz, t);
                let nrm = left(norm(tangent(&bz, t)));
                for side in [1.0, -1.0] {
                    let p = add(q, mul(nrm, side * (sg.way.half() + 0.5 * kind.depth())));
                    // Most of a built town is spoken for: where a building
                    // stands, `place` says no (after its slower checks).
                    if services::site_at_in(&g.net, kind, p, Some(&idx.ways)).is_ok_and(|(st, _)| services::built_over(g, &st.corners, Some(idx))) {
                        continue;
                    }
                    if let Ok((site, _)) = services::place_in(g, kind, g.tech_for(kind), p, Some(idx))
                        && out.iter().all(|o| dist(o.centre(), site.centre()) > 1.0)
                    {
                        out.push(site);
                    }
                }
            }
        }
        out
    }

    /// The homes within r of c, by an index of the town as it stands.
    fn homes_near_in(&self, c: P, r: f32, idx: &crate::near::Tick) -> usize {
        let mut near = Vec::new();
        idx.built.around(c, r, &mut near);
        near.iter().map(|&j| &self.plots[j]).filter(|p| dist(p.centre, c) <= r && p.building.is_some_and(|b| b.zone() == Zone::Res)).count()
    }

    /// Where an offer would go, if its conditions are met now: a site, a
    /// line, or (for those that need neither) the town centre.
    pub fn offer_site(&self, k: OfferKind) -> Option<(Option<Site>, Option<[P; 2]>)> {
        let y = self.year();
        let pop = self.town.stats.pop;
        let rail = crate::rail::Rail::new(self);
        let has_depot = !rail.depots(self).is_empty();
        let centre = self.town_centre()?;
        let nearest = |sites: Vec<Site>, far: bool| {
            sites.into_iter().min_by(|a, b| {
                let (da, db) = (dist(a.centre(), centre), dist(b.centre(), centre));
                if far { db.total_cmp(&da) } else { da.total_cmp(&db) }
            })
        };
        // One index of the town for the searches below, made if one needs it.
        let idx = std::cell::OnceCell::new();
        let idx = || idx.get_or_init(|| crate::near::Tick::new(self));
        let near_rail = |c: P, r: f32| idx().ways.nearest_on(&self.net, c, r, |s| s.way == Way::Rail).is_some();
        let homes_near = |c: P, r: f32| self.homes_near_in(c, r, idx());
        let landmark_sites = |kind: Service| self.landmark_sites_in(kind, idx());
        let site = |s: Option<Site>| s.map(|s| (Some(s), None));
        match k {
            OfferKind::RailYard if y >= 1890 && pop >= 400 && has_depot => site(nearest(landmark_sites(Service::RailYard), false)),
            OfferKind::StreetcarFranchise if (1890..1913).contains(&y) && pop >= 500 && has_depot => {
                let track: f32 = self.net.segs.iter().enumerate().filter(|(_, g)| g.tram).map(|(s, _)| length(&self.net.bez(s))).sum();
                (track < 12.0).then_some((None, None))
            }
            OfferKind::SteelWorks if y >= 1895 && pop >= 600 && self.ind_jobs() >= 120 => {
                let big = |c: P| self.services.iter().any(|s| matches!(s.kind, Service::RailYard | Service::SteelWorks | Service::Port) && dist(s.centre(), c) < 4.0);
                let sites = landmark_sites(Service::SteelWorks).into_iter().filter(|s| near_rail(s.centre(), 3.5) && homes_near(s.centre(), 3.5) <= 2 && !big(s.centre())).collect();
                site(nearest(sites, false))
            }
            OfferKind::Asylum if y >= 1895 && pop >= 700 => site(nearest(landmark_sites(Service::Asylum).into_iter().filter(|s| dist(s.centre(), centre) <= 18.0).collect(), true)),
            OfferKind::WorldsFair if (1900..1914).contains(&y) && pop >= 900 => site(nearest(landmark_sites(Service::Fairground).into_iter().filter(|s| homes_near(s.centre(), 4.5) >= 2).collect(), false)),
            OfferKind::Highway if y >= 1922 && era::car_share(self.year_f()) >= 0.35 => self.highway_line(centre).map(|l| (None, Some(l))),
            OfferKind::PublicWorks if y >= 1933 && pop > 0 && self.jobless_share() >= 0.12 => Some((None, None)),
            OfferKind::AirportGrant if (crate::air::GRANT_YEAR..crate::air::GRANT_END).contains(&y) && pop >= 1500 && !self.services.iter().any(|s| s.kind == Service::Airport) => Some((None, None)),
            OfferKind::PowerFranchise if (crate::power::POWER_YEAR..1915).contains(&y) && pop >= 400 && !self.services.iter().any(|s| s.kind == Service::Power) => {
                // The company pays for it: any site the town could build on.
                let mut rich = self.clone();
                rich.money = 1e12;
                // Out of town, where its smoke troubles few.
                let sites = rich.landmark_sites(Service::Power).into_iter().filter(|s| homes_near(s.centre(), 4.0) <= 2).collect();
                site(nearest(sites, false))
            }
            OfferKind::UrbanRenewal if (1955..1972).contains(&y) && pop >= 800 => {
                let aged = self.plots.iter().enumerate().filter(|&(k, p)| !self.kept_as_built(k) && p.building.is_some_and(|b| !b.loft && b.age_weeks >= crate::calendar::weeks_in(300) && (b.abandoned || b.condition < 0.45))).count();
                (aged >= 3).then_some((None, None))
            }
            OfferKind::OfficePark if (1975..2000).contains(&y) && pop >= 1200 => Some((None, None)),
            OfferKind::HistoricGrant if (1980..2015).contains(&y) && self.plots.iter().any(|p| p.historic) => Some((None, None)),
            OfferKind::TransitRevival if (1995..2025).contains(&y) && self.net.segs.iter().any(|s| s.tram || s.bus) => Some((None, None)),
            _ => None,
        }
    }

    fn ind_jobs(&self) -> u32 {
        self.plots.iter().filter_map(|p| p.building).filter(|b| b.zone() == Zone::Ind).map(|b| b.occ as u32).sum()
    }

    pub fn jobless_share(&self) -> f32 {
        let s = &self.town.stats;
        if s.pop == 0 { 0.0 } else { 1.0 - s.employed.min(s.pop) as f32 / s.pop as f32 }
    }

    /// The state's highway: a straight east-west line across the map
    /// through the most town, along the existing streets where it can,
    /// clear of services and buildable.
    pub fn highway_line(&self, centre: P) -> Option<[P; 2]> {
        let (x0, x1) = (0.5, self.map.size()[0] - 0.5);
        let mut rows: Vec<(f32, [P; 2])> = Vec::new();
        for i in -24..=24 {
            let z = centre[1] + i as f32 * 0.5;
            let line = [[x0, z], [x1, z]];
            let near = |c: P, r: f32| (c[1] - z).abs() < r;
            if self.services.iter().any(|s| s.corners.iter().any(|&q| near(q, 0.8)) || near(s.centre(), 1.2)) {
                continue;
            }
            // Streets it crosses (the state follows the town's grid).
            let along = self.net.segs.iter().enumerate().filter(|(s, g)| g.way.is_road() && {
                let bz = self.net.bez(*s);
                (bz[0][1] - z) * (bz[3][1] - z) < 0.0
            }).count();
            let built = self.plots.iter().filter(|p| p.building.is_some() && near(p.centre, 1.5)).count();
            rows.push((3.0 * along as f32 + built as f32, line));
        }
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut g = self.clone();
        g.own_all();
        g.money = 1e12;
        rows.into_iter().take(8).map(|(_, l)| l).find(|l| g.plan_way(&straight(l[0], l[1]), Way::Boulevard, false).0.problem.is_none())
    }

    /// Weekly: the news of the crash, offers lapsing and coming, the fair
    /// closing, the franchise failing.
    pub(crate) fn offers_week(&mut self) {
        if self.week == crate::calendar::week_at(era::CRASH_YEAR) {
            self.say("October 1929: the stock market has crashed. Orders dry up, mills cut shifts and fewer families move to town. The Depression has begun.");
        }
        if self.new_year() && self.year() == 1933 {
            self.say("1933: the bottom of the Depression. Recovery will be slow; keep costs down and people employed.");
        }
        if self.offers.relief_until == Some(self.week) {
            self.say("The federal relief programme has ended; its jobs are gone.");
        }
        if self.offers.office_park_until == Some(self.week) {
            self.offers.office_park_until = None;
            self.say("The regional office park tax incentive period has ended.");
        }
        if self.offers.transit_revival_until == Some(self.week) {
            self.offers.transit_revival_until = None;
            self.say("The state transit modernisation grant has ended.");
        }
        if let Some(end) = self.offers.fair_until
            && self.week >= end
        {
            self.offers.fair_until = None;
            self.money -= FAIR_CLEANUP;
            self.say(&format!("The world's fair has closed. Cleanup costs ${FAIR_CLEANUP:.0}; the empty fairground blights its block until you bulldoze it."));
        }
        if self.offers.franchise && self.year() > era::SHIFT_YEAR {
            self.offers.franchise = false;
            self.say("The streetcar company has gone bankrupt. The town inherits its track: fares are yours again, and so is the upkeep.");
        }
        if let Some(o) = &self.offers.open {
            if self.week >= o.week + OFFER_WEEKS {
                let kind = o.kind;
                let t = kind.title();
                self.say(&format!("Offer lapsed: {t}."));
                self.offers.open = None;
                if kind.is_growth() {
                    self.set_growth_cooldown(kind, crate::annex::COOLDOWN_DECLINE);
                }
            }
            return;
        }
        if self.week % 3 != 0 {
            return;
        }
        for k in OfferKind::ALL {
            if self.offers.made.contains(&k) {
                continue;
            }
            if let Some((site, line)) = crate::prof!(k.title(), self.offer_site(k)) {
                self.offers.made.push(k);
                self.offers.open = Some(Offer { kind: k, site, line, week: self.week, cost: 0.0, detail: String::new() });
                self.say(&format!("OFFER: {}. Accept or decline.", k.title()));
                return;
            }
        }
        // Repeatable demand-driven facility expansion requests (issue #13).
        if let Some(offer) = crate::prof!("facility growth", self.growth_offer_now()) {
            let title = offer.kind.title();
            self.offers.open = Some(offer);
            self.say(&format!("REQUEST: {title}. Accept or decline."));
        }
    }

    /// Accept the open offer.
    pub fn accept_offer(&mut self) {
        let Some(o) = self.offers.open.take() else { return };
        self.offers.taken.push(o.kind);
        let place = |g: &mut Game, site: Option<Site>| {
            if let Some(mut s) = site {
                s.staff = 0;
                g.plots.retain(|pl| pl.building.is_some() || crate::plots::shared(&pl.poly, &s.corners) <= 0.05);
                // Built over since the offer: what stands there goes.
                for pl in g.plots.iter_mut() {
                    if crate::plots::shared(&pl.poly, &s.corners) > 0.05 {
                        pl.building = None;
                        pl.zone = None;
                    }
                }
                g.services.push(s);
                g.refresh_plots();
            }
        };
        match o.kind {
            OfferKind::SteelWorks => {
                place(self, o.site);
                self.town.housing_demand += Service::SteelWorks.staff() as f32; // the company brings its own workforce
            }
            OfferKind::RailYard => {
                place(self, o.site);
                self.town.housing_demand += Service::RailYard.staff() as f32;
            }
            OfferKind::Asylum => place(self, o.site),
            OfferKind::PowerFranchise => {
                let site = o.site.map(|mut s| {
                    (s.private, s.tech) = (true, crate::power::COAL);
                    s
                });
                place(self, site);
            }
            OfferKind::WorldsFair => {
                place(self, o.site);
                self.offers.fair_until = Some(self.week + FAIR_WEEKS);
                self.town.housing_demand += 120.0;
            }
            OfferKind::StreetcarFranchise => {
                let n = self.lay_franchise();
                self.offers.franchise = true;
                self.say(&format!("The streetcar company laid {n:.0} units of track."));
            }
            OfferKind::AirportGrant => self.town.air_grant = true,
            OfferKind::PublicWorks => {
                self.money -= RELIEF_STAKE;
                self.offers.relief_until = Some(self.week + RELIEF_WEEKS);
            }
            OfferKind::Highway => {
                let Some(l) = o.line else { return };
                let before: u32 = self.population();
                let built = self.plots.iter().filter(|p| p.building.is_some()).count();
                let (land, money) = (std::mem::replace(&mut self.land, crate::land::Land::everything()), self.money);
                let plan = self.build_way(&straight(l[0], l[1]), Way::Boulevard, false);
                (self.land, self.money) = (land, money);
                if let Some(why) = plan.problem {
                    self.say(&format!("The state couldn't build the highway: {why}."));
                    return;
                }
                let lost = built.saturating_sub(self.plots.iter().filter(|p| p.building.is_some()).count());
                let displaced = before.saturating_sub(self.population());
                self.town.housing_demand += displaced as f32;
                self.say(&format!("The highway is open across the map: {lost} buildings demolished, {displaced} residents displaced."));
            }
            OfferKind::UrbanRenewal => {
                let mut candidates: Vec<(f32, usize)> = self
                    .plots
                    .iter()
                    .enumerate()
                    .filter(|&(k, p)| !self.kept_as_built(k) && p.building.is_some_and(|b| !b.loft && b.age_weeks >= crate::calendar::weeks_in(300) && (b.abandoned || b.condition < 0.45)))
                    .map(|(k, p)| {
                        let b = p.building.unwrap();
                        let score = if b.abandoned { -1.0 } else { b.condition };
                        (score, k)
                    })
                    .collect();
                candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
                let cleared = candidates.len().min(6);
                for &(_, k) in candidates.iter().take(6) {
                    self.plots[k].building = None;
                }
                self.money += URBAN_RENEWAL_GRANT;
                self.town.housing_demand += 40.0;
                self.say(&format!("Urban renewal cleared {cleared} blighted lots and awarded ${URBAN_RENEWAL_GRANT:.0}."));
            }
            OfferKind::OfficePark => {
                self.money -= OFFICE_PARK_COST;
                self.offers.office_park_until = Some(self.week + OFFICE_PARK_WEEKS);
            }
            OfferKind::HistoricGrant => {
                self.money += HISTORIC_GRANT_BONUS;
                let mut restored = 0u32;
                for p in self.plots.iter_mut() {
                    if p.historic && let Some(b) = p.building.as_mut() {
                        b.condition = (b.condition + 0.35).min(1.0);
                        restored += 1;
                    }
                }
                self.say(&format!("The heritage grant funded repairs on {restored} historic building(s)."));
            }
            OfferKind::TransitRevival => {
                self.money -= TRANSIT_REVIVAL_COST;
                self.offers.transit_revival_until = Some(self.week + TRANSIT_REVIVAL_WEEKS);
            }
            OfferKind::GrowDepot | OfferKind::GrowFreight | OfferKind::GrowPort | OfferKind::GrowAirport => {
                if let Some(site) = o.site.clone() {
                    self.money -= o.cost;
                    let kind = site.kind;
                    match kind {
                        Service::DockBerth => self.lay_quay(&site),
                        Service::AirportWing | Service::AirportRunway => self.lay_field(&site),
                        _ => self.lay_site(&site),
                    }
                    place(self, Some(site));
                    self.set_growth_cooldown(o.kind, crate::annex::COOLDOWN_ACCEPT);
                    let at = o.site.as_ref().map(|s| self.place_name(s.centre())).unwrap_or_default();
                    self.say(&format!("Built {} at {at} (town share ${:.0}).", kind.name().to_lowercase(), o.cost));
                }
            }
        }
        self.say(&format!("Accepted: {}.", o.kind.title()));
    }

    pub fn decline_offer(&mut self) {
        if let Some(o) = self.offers.open.take() {
            if o.kind.is_growth() {
                self.set_growth_cooldown(o.kind, crate::annex::COOLDOWN_DECLINE);
            }
            self.say(&format!("Declined: {}.", o.kind.title()));
        }
    }

    /// The franchise's track: out from the depot along the busiest
    /// connected streets. Returns the units laid.
    fn lay_franchise(&mut self) -> f32 {
        let rail = crate::rail::Rail::new(self);
        let Some(&(k, _, _)) = rail.depots(self).first() else { return 0.0 };
        let c = self.services[k].centre();
        let Some((s0, ..)) = self.net.nearest_on(c, 3.0, |s| s.way.is_road() && s.way != Way::Expressway) else { return 0.0 };
        let mut heap: Vec<(f32, usize)> = vec![(1e9, s0)];
        let mut seen = vec![false; self.net.segs.len()];
        seen[s0] = true;
        let mut laid = 0.0;
        while laid < FRANCHISE_TRACK {
            heap.sort_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, s)) = heap.pop() else { break };
            if !self.net.segs[s].tram {
                self.net.segs[s].tram = true;
                laid += length(&self.net.bez(s));
            }
            let (a, b) = (self.net.segs[s].a, self.net.segs[s].b);
            for (t, g) in self.net.segs.iter().enumerate() {
                if !seen[t] && g.way.is_road() && g.way != Way::Expressway && (g.a == a || g.a == b || g.b == a || g.b == b) {
                    seen[t] = true;
                    heap.push((g.vol + 0.5, t));
                }
            }
        }
        laid
    }

    /// What the landmarks earn the town a week.
    pub fn relief_grant(&self) -> f64 {
        if self.offers.relief_until.is_some_and(|m| self.week < m) { RELIEF_GRANT } else { 0.0 }
    }

    pub fn landmark_income(&self) -> f64 {
        self.relief_grant()
            + if self.offers.office_park_until.is_some_and(|m| self.week < m) { OFFICE_PARK_INCOME } else { 0.0 }
            + self
                .services
                .iter()
                .map(|s| match s.kind {
                    Service::SteelWorks => s.staff as f64 * 0.3,
                    Service::RailYard => s.staff as f64 * 0.2,
                    Service::Asylum => 160.0,
                    Service::Fairground if self.offers.fair_until.is_some() => 450.0,
                    _ => 0.0,
                })
                .sum::<f64>()
    }

    /// Desirability landmarks add or take away around c.
    pub fn landmark_desir(&self, c: P) -> f32 {
        let era2 = self.year() >= era::SHIFT_YEAR;
        let fair = self.offers.fair_until.is_some();
        let mut d = 0.0;
        for s in &self.services {
            let (r, amount) = match s.kind {
                Service::RailYard if era2 => (2.0, -0.15),
                Service::Fairground if fair => (6.0, 0.12),
                Service::Fairground => (3.0, -0.12),
                Service::Asylum => (4.0, -0.25),
                _ => continue,
            };
            let dd = (dist(s.centre(), c) - 0.5 * s.kind.depth()).max(0.0);
            if dd <= r {
                d += amount * (1.0 - dd / (r + 1.0));
            }
        }
        d
    }

    /// Relief work: up to 150 of the jobless (most first) on public works
    /// while the programme runs. Returns how many.
    pub(crate) fn relief_jobs(&mut self) -> u32 {
        if !self.offers.relief_until.is_some_and(|m| self.week < m) {
            return 0;
        }
        let mut left = RELIEF_JOBS;
        for p in self.plots.iter_mut() {
            if left == 0 {
                break;
            }
            let Some(b) = p.building else { continue };
            if b.zone() != Zone::Res {
                continue;
            }
            let k = (b.occ.saturating_sub(p.st.employed) as u32).min(left);
            p.st.employed += k as u16;
            left -= k;
        }
        RELIEF_JOBS - left
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plots::{BKind, Building};

    #[test]
    fn offers_say_what_a_month_pays() {
        let says = |k: OfferKind, x: f64| {
            let (good, _) = k.terms();
            assert!(good.contains(&format!("${x:.0} a month")), "{k:?}: {good}");
        };
        says(OfferKind::WorldsFair, 450.0);
        says(OfferKind::Asylum, 160.0);
        says(OfferKind::PublicWorks, RELIEF_GRANT);
        says(OfferKind::OfficePark, OFFICE_PARK_INCOME);
    }

    #[test]
    fn an_asylum_offer_brings_state_money_and_blight() {
        let mut g = Game::open(9);
        g.money = 1e6;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.year_set(1900);
        g.build_way(&straight([x, y], [x + 20.0, y]), Way::Street, false);
        for k in 0..g.plots.len() / 2 {
            g.plots[k].zone = Some(Zone::Res);
            let mut b = Building::new(BKind::Cottage, 0);
            b.occ = 6;
            g.plots[k].building = Some(b);
        }
        g.town.stats.pop = 800;
        let (site, _) = g.offer_site(OfferKind::Asylum).expect("an asylum site");
        g.offers.open = Some(Offer { kind: OfferKind::Asylum, site, line: None, week: g.week, cost: 0.0, detail: String::new() });
        let before = g.landmark_income();
        g.accept_offer();
        assert!(g.services.iter().any(|s| s.kind == Service::Asylum));
        assert!(g.landmark_income() >= before + 160.0);
        let a = g.services.iter().find(|s| s.kind == Service::Asylum).unwrap().centre();
        assert!(g.landmark_desir(add(a, [1.5, 0.0])) < -0.1);
        assert!(g.offers.taken.contains(&OfferKind::Asylum));
    }

    #[test]
    fn the_state_highway_cuts_across_the_map() {
        let mut g = Game::open(9);
        g.money = 1e6;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 20.0, y]), Way::Street, false);
        for p in g.plots.iter_mut() {
            p.zone = Some(Zone::Res);
            p.building = Some(Building::new(BKind::Cottage, 0));
        }
        g.year_set(1925);
        let line = g.highway_line(g.town_centre().unwrap()).expect("a line");
        let money = g.money;
        g.offers.open = Some(Offer { kind: OfferKind::Highway, site: None, line: Some(line), week: g.week, cost: 0.0, detail: String::new() });
        g.accept_offer();
        assert_eq!(g.money, money, "the state pays");
        assert!(g.net.segs.iter().filter(|s| s.way == Way::Boulevard).map(|s| (g.net.nodes[s.a].p[0] - g.net.nodes[s.b].p[0]).abs()).sum::<f32>() > 100.0);
    }

    #[test]
    fn buses_need_paved_roads_and_carry_riders() {
        let mut g = Game::open(9);
        g.money = 1e6;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 24.0, y]), Way::Street, false);
        assert!(g.plan_bus([x + 12.0, y]).is_err(), "too early for buses in 1885");
        g.year_set(1930);
        // Unpaved street cannot run a bus until paved.
        if g.net.nearest_on([x + 12.0, y], 1.0, |s| s.surface() == 0).is_some() {
            assert!(g.plan_bus([x + 12.0, y]).is_err());
        }
        g.pave([x + 12.0, y]).unwrap();
        let (_, lay, _) = g.plan_bus([x + 12.0, y]).unwrap();
        assert!(lay);
        g.toggle_bus([x + 12.0, y]).unwrap();
        assert!(g.net.segs.iter().any(|s| s.bus));
    }

    #[test]
    fn adaptive_reuse_lofts_and_rooming_houses() {
        let mut g = Game::open(9);
        g.money = 1e6;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 16.0, y]), Way::Street, false);
        g.year_set(2005);
        let k = (0..g.plots.len()).find(|&k| g.owns(g.plots[k].centre)).unwrap();
        let mut mill = Building::new(BKind::Mill, 0);
        mill.occ = 0;
        mill.abandoned = true;
        g.plots[k].building = Some(mill);
        g.plots[k].st.linked = true;
        g.plots[k].st.desir = 0.7;
        let house_idx = (0..g.plots.len()).find(|&j| j != k && g.owns(g.plots[j].centre)).unwrap();
        let mut h = Building::new(BKind::Detached, 0);
        h.occ = 4;
        h.age_weeks = crate::calendar::weeks_in(150);
        g.plots[house_idx].building = Some(h);
        g.plots[house_idx].st.desir = 0.15;

        g.adaptive_reuse();

        let loft = g.plots[k].building.unwrap();
        assert!(loft.loft, "mill converted to brick lofts");
        assert_eq!(loft.zone(), Zone::Res);
        assert_eq!(loft.name(), "Brick Lofts");
        assert!(loft.occ > 0 && !loft.abandoned);
        let filtered = g.plots[house_idx].building.unwrap();
        assert!(filtered.rooming, "declining detached house filtered into rooming house");
        assert_eq!(filtered.name(), "Rooming house");
    }

    #[test]
    fn late_offers_and_milestones_unlock() {
        let mut g = Game::open(9);
        g.money = 50_000.0;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 16.0, y]), Way::Street, false);
        g.year_set(1990);
        g.town.stats.pop = 1400;
        let k = (0..g.plots.len()).find(|&k| g.owns(g.plots[k].centre)).unwrap();
        g.plots[k].historic = true;
        let mut old = Building::new(BKind::Cottage, 0);
        old.condition = 0.4;
        g.plots[k].building = Some(old);

        assert!(g.offer_site(OfferKind::HistoricGrant).is_some());
        g.offers.open = Some(Offer { kind: OfferKind::HistoricGrant, site: None, line: None, week: g.week, cost: 0.0, detail: String::new() });
        let before_money = g.money;
        g.accept_offer();
        assert!(g.money > before_money);
        assert!(g.plots[k].building.unwrap().condition > 0.7);

        g.check_milestones();
        assert!(g.history.milestones.iter().any(|&(m, _)| m == crate::records::Milestone::FirstThousand));
        assert!(g.history.milestones.iter().any(|&(m, _)| m == crate::records::Milestone::AdaptiveCity));
        assert!(g.history.milestones.iter().any(|&(m, _)| m == crate::records::Milestone::CenturySteward));
    }
}
