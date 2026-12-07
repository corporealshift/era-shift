//! Special offers: a deal the town can take or turn down. Each one comes
//! once, when the town meets its conditions, and trades a gain now for a cost
//! that often only shows up in a later era.

use super::traffic::neighbors;
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum OfferKind {
    SteelWorks,
    RailYard,
    StreetcarFranchise,
    WorldsFair,
    Asylum,
    Highway,
    PublicWorks,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Offer {
    pub kind: OfferKind,
    /// Tile the landmark would stand on (its footprint's corner), or the
    /// highway's row.
    pub site: usize,
    /// The landmark's footprint (0 = one tile, as offers made before
    /// footprints).
    #[serde(default)]
    pub foot: [u8; 2],
    /// Month the offer was made; it lapses after `OFFER_MONTHS`.
    pub month: u32,
}

/// Months an unanswered offer stays open.
pub const OFFER_MONTHS: u32 = 6;
/// How long a world's fair runs.
pub const FAIR_MONTHS: u32 = 18;
/// What clearing the fairground costs when the fair closes.
pub const FAIR_CLEANUP: f64 = 4000.0;

impl OfferKind {
    /// The landmark this offer builds, if it builds one.
    pub fn landmark(self) -> Option<SKind> {
        match self {
            OfferKind::RailYard => Some(SKind::RailYard),
            OfferKind::SteelWorks => Some(SKind::SteelWorks),
            OfferKind::Asylum => Some(SKind::Asylum),
            OfferKind::WorldsFair => Some(SKind::Fairground),
            _ => None,
        }
    }
    pub const ALL: [OfferKind; 7] = [
        OfferKind::RailYard,
        OfferKind::StreetcarFranchise,
        OfferKind::SteelWorks,
        OfferKind::Asylum,
        OfferKind::WorldsFair,
        OfferKind::Highway,
        OfferKind::PublicWorks,
    ];

    pub fn title(self) -> &'static str {
        match self {
            OfferKind::SteelWorks => "A steel company wants to build here",
            OfferKind::RailYard => "The railway proposes a freight yard",
            OfferKind::StreetcarFranchise => "A streetcar company seeks a franchise",
            OfferKind::WorldsFair => "The town could host a world's fair",
            OfferKind::Asylum => "The state is looking for an asylum site",
            OfferKind::Highway => "The state will build a highway through town",
            OfferKind::PublicWorks => "Washington offers public-works relief",
        }
    }

    /// (what you get now, what it may cost later)
    pub fn terms(self) -> (&'static str, &'static str) {
        match self {
            OfferKind::SteelWorks => (
                "A steel works by the railway: 160 jobs and good taxes, at no cost to the town.",
                "Heavy smoke for 7 tiles around, and a fire risk for its neighbours that grows with its workforce.",
            ),
            OfferKind::RailYard => (
                "A freight yard by the main line: 60 jobs, and mills within 6 tiles get rail freight as if by a depot.",
                "Once cars arrive (1915) the yard becomes a barrier: land within 2 tiles loses desirability.",
            ),
            OfferKind::StreetcarFranchise => (
                "The company lays about 40 tiles of streetcar track along your busiest streets, free, and runs it.",
                "The company keeps the fares. When cars come it goes bust, and from 1916 the town pays to keep the track.",
            ),
            OfferKind::WorldsFair => (
                "18 months of visitors: $450 a month, new residents, and a lift in desirability for 6 tiles around.",
                "A $4,000 cleanup bill when it closes, and a derelict fairground that blights its block until you clear it.",
            ),
            OfferKind::Asylum => (
                "50 steady state jobs and $160 a month from the state, for ever.",
                "Nobody wants to live next to it: land within 4 tiles loses a lot of desirability.",
            ),
            OfferKind::Highway => (
                "A federal highway across the whole map: a wide, fast road, paid for by the state.",
                "It goes straight through: every building in its path is demolished and its people displaced.",
            ),
            OfferKind::PublicWorks => (
                "For three years federal money employs up to 150 of the town's jobless and pays the town $150 a month.",
                "The town must put up $1,500 now, and when the programme ends the jobs go with it.",
            ),
        }
    }
}

impl World {
    /// Tiles on empty dry land next to a road.
    fn open_sites(&self) -> Vec<usize> {
        (0..N)
            .filter(|&i| self.tiles[i].kind == Kind::Empty && !on_edge(i) && neighbors(i).any(|j| self.tiles[j].kind.is_road()))
            .collect()
    }

    fn town_centre(&self) -> Option<usize> {
        let (mut sx, mut sy, mut n) = (0usize, 0usize, 0usize);
        for i in 0..N {
            if let Some(b) = &self.tiles[i].building
                && b.kind.zone() == Zone::Res
            {
                sx += i % W;
                sy += i / W;
                n += 1;
            }
        }
        (n > 0).then(|| idx(sx / n, sy / n))
    }

    fn ind_jobs(&self) -> u32 {
        self.tiles.iter().filter_map(|t| t.building.as_ref()).filter(|b| b.kind.zone() == Zone::Ind).map(|b| b.occ as u32).sum()
    }

    /// Where an offer would go, if its conditions are met now.
    pub fn offer_site(&self, k: OfferKind) -> Option<usize> {
        let y = self.year();
        let pop = self.stats.pop;
        let has_depot = self.tiles.iter().any(|t| t.kind == Kind::Depot);
        let near_rail = |i: usize, r: i32| within(i, r).any(|(j, _)| self.tiles[j].kind == Kind::Rail);
        let res_near = |i: usize, r: i32| {
            within(i, r).filter(|(j, _)| self.tiles[*j].building.as_ref().is_some_and(|b| b.kind.zone() == Zone::Res)).count()
        };
        let centre = self.town_centre()?;
        let by_dist = |sites: Vec<usize>, far: bool| {
            sites.into_iter().min_by_key(|&i| {
                let d = manhattan(i, centre) as i64;
                if far { -d } else { d }
            })
        };
        match k {
            OfferKind::RailYard if y >= 1890 && pop >= 400 && has_depot => {
                let sites = self.open_sites().into_iter().filter(|&i| neighbors(i).any(|j| self.tiles[j].kind == Kind::Rail)).filter_map(|i| self.offer_fit(SKind::RailYard, i).map(|s| s.anchor)).collect();
                by_dist(sites, false)
            }
            OfferKind::StreetcarFranchise if (1890..1913).contains(&y) && pop >= 500 && has_depot => {
                let track = self.tiles.iter().filter(|t| t.streetcar).count();
                (track < 12).then(|| (0..N).find(|&i| self.tiles[i].kind == Kind::Depot)).flatten()
            }
            OfferKind::SteelWorks if y >= 1895 && pop >= 600 && self.ind_jobs() >= 120 => {
                // Not crowded onto the same street as another big employer.
                let crowded = |i: usize| {
                    within(i, 3).any(|(j, _)| matches!(self.service_at(j), Some(SKind::RailYard | SKind::Port | SKind::SteelWorks)))
                };
                let sites = self.open_sites().into_iter().filter(|&i| near_rail(i, 2) && res_near(i, 3) <= 2 && !crowded(i)).filter_map(|i| self.offer_fit(SKind::SteelWorks, i).map(|s| s.anchor)).collect();
                by_dist(sites, false)
            }
            OfferKind::Asylum if y >= 1895 && pop >= 700 => {
                let sites: Vec<usize> = self.open_sites().into_iter().filter(|&i| manhattan(i, centre) <= 18).filter_map(|i| self.offer_fit(SKind::Asylum, i).map(|s| s.anchor)).collect();
                by_dist(sites, true)
            }
            OfferKind::WorldsFair if (1900..1914).contains(&y) && pop >= 900 => {
                let sites = self.open_sites().into_iter().filter(|&i| res_near(i, 4) >= 2).filter_map(|i| self.offer_fit(SKind::Fairground, i).map(|s| s.anchor)).collect();
                by_dist(sites, false)
            }
            OfferKind::Highway if y >= 1922 && self.car_share() >= 0.35 => {
                // The row through the most town that has no water, depots or services on it.
                (8..H - 12)
                    .filter(|&r| {
                        (0..W).all(|x| !matches!(self.tiles[idx(x, r)].kind, Kind::Water | Kind::Depot | Kind::Service(_) | Kind::Annex(_)))
                            && (0..W).filter(|&x| matches!(self.tiles[idx(x, r)].kind, Kind::Rail | Kind::Crossing)).count() <= 2
                    })
                    .max_by_key(|&r| {
                        let mut score = 0i32;
                        for x in 0..W {
                            let t = &self.tiles[idx(x, r)];
                            score += if t.kind.is_road() { 3 } else { 0 } + if t.building.is_some() { 1 } else { 0 };
                        }
                        // Prefer rows with roads (the state follows existing routes).
                        score
                    })
                    .map(|r| idx(0, r))
            }
            OfferKind::PublicWorks if y >= 1933 && self.stats.unemployment >= 0.12 => Some(centre),
            _ => None,
        }
    }

    /// Make a new offer if one is due. Called monthly.
    pub(crate) fn offers(&mut self) {
        // Black Tuesday.
        if self.month == ((CRASH_YEAR - 1885.0) * 12.0).round() as u32 {
            self.say("October 1929: the stock market has crashed. Orders dry up, mills cut shifts and fewer families move to town. The Depression has begun.");
        }
        if self.month == (1933 - 1885) * 12 {
            self.say("1933: the bottom of the Depression. Recovery will be slow; keep costs down and people employed.");
        }
        if let Some(end) = self.relief_until
            && self.month == end
        {
            self.say("The federal relief programme has ended; its jobs are gone.");
        }
        if let Some(o) = &self.offer {
            if self.month >= o.month + events::OFFER_MONTHS {
                let t = o.kind.title();
                self.say(&format!("Offer lapsed: {t}."));
                self.offer = None;
            }
            return;
        }
        // The fair closes.
        if let Some(end) = self.fair_until
            && self.month >= end
        {
            self.fair_until = None;
            self.money -= FAIR_CLEANUP;
            self.say(&format!("The world's fair has closed. Cleanup costs ${FAIR_CLEANUP:.0}; the empty fairground blights its block until you bulldoze it."));
        }
        // The streetcar company folds once cars take its riders.
        if self.franchise && self.year() >= SHIFT_YEAR + 1 {
            self.franchise = false;
            self.say("The streetcar company has gone bankrupt. The town inherits its track: fares are yours again, and so is the upkeep.");
        }
        if self.month % 3 != 0 {
            return;
        }
        for k in OfferKind::ALL {
            if self.offers_made.contains(&k) {
                continue;
            }
            if let Some(site) = self.offer_site(k) {
                self.offers_made.push(k);
                let foot = k.landmark().and_then(|s| self.offer_fit(s, site)).map(|st| [st.w as u8, st.h as u8]).unwrap_or([0, 0]);
                self.offer = Some(Offer { kind: k, site, foot, month: self.month });
                self.say(&format!("OFFER: {}. Accept or decline.", k.title()));
                return;
            }
        }
    }

    /// Accept the open offer.
    pub fn accept_offer(&mut self) {
        let Some(o) = self.offer.take() else { return };
        self.offers_taken.push(o.kind);
        let place = |w: &mut World, s: SKind| {
            let f = o.foot;
            let site = footprint::Site { anchor: o.site, w: (f[0] as usize).max(1), h: (f[1] as usize).max(1) };
            // Land may have been built on since the offer: fit it again.
            let site = if w.offer_fit(s, o.site) == Some(site) { site } else { w.offer_fit(s, o.site).unwrap_or(footprint::Site { anchor: o.site, w: 1, h: 1 }) };
            w.put_service(s, site);
            w.refresh_network();
        };
        match o.kind {
            // The company brings its own workforce to town.
            OfferKind::SteelWorks => {
                place(self, SKind::SteelWorks);
                self.housing_demand += SKind::SteelWorks.staff() as f32;
            }
            OfferKind::RailYard => {
                place(self, SKind::RailYard);
                self.housing_demand += SKind::RailYard.staff() as f32;
            }
            OfferKind::Asylum => place(self, SKind::Asylum),
            OfferKind::WorldsFair => {
                place(self, SKind::Fairground);
                self.fair_until = Some(self.month + FAIR_MONTHS);
                self.housing_demand += 120.0;
            }
            OfferKind::StreetcarFranchise => {
                let n = self.lay_franchise(o.site, 40);
                self.franchise = true;
                self.say(&format!("The streetcar company laid {n} tiles of track."));
            }
            OfferKind::PublicWorks => {
                self.money -= 1500.0;
                self.relief_until = Some(self.month + RELIEF_MONTHS);
            }
            OfferKind::Highway => {
                let row = o.site / W;
                let mut displaced = 0u32;
                let mut lost = 0u32;
                for x in 0..W {
                    let i = idx(x, row);
                    if let Some(b) = &self.tiles[i].building {
                        if b.kind.zone() == Zone::Res {
                            displaced += b.occ as u32;
                        }
                        lost += 1;
                    }
                    let t = &mut self.tiles[i];
                    t.building = None;
                    t.kind = match t.kind {
                        Kind::Rail | Kind::Crossing => Kind::Crossing,
                        _ => Kind::Road,
                    };
                    t.wide = true;
                    t.streetcar = false;
                }
                self.housing_demand += displaced as f32;
                self.refresh_network();
                self.say(&format!("The highway is open along row {row}: {lost} buildings demolished, {displaced} residents displaced."));
            }
        }
        self.say(&format!("Accepted: {}.", o.kind.title()));
    }

    pub fn decline_offer(&mut self) {
        if let Some(o) = self.offer.take() {
            self.say(&format!("Declined: {}.", o.kind.title()));
        }
    }

    /// Lay streetcar track from the depot along the busiest connected roads.
    fn lay_franchise(&mut self, depot: usize, n: usize) -> usize {
        let mut heap = std::collections::BinaryHeap::new();
        let mut seen = vec![false; N];
        for j in neighbors(depot) {
            if self.tiles[j].kind.is_road() {
                heap.push(((self.tiles[j].vol * 100.0) as i64, j));
                seen[j] = true;
            }
        }
        let mut laid = 0;
        while let Some((_, i)) = heap.pop() {
            if laid >= n {
                break;
            }
            if !self.tiles[i].streetcar {
                self.tiles[i].streetcar = true;
                laid += 1;
            }
            for j in neighbors(i) {
                if !seen[j] && self.tiles[j].kind.is_road() {
                    seen[j] = true;
                    heap.push(((self.tiles[j].vol * 100.0) as i64 + 50, j));
                }
            }
        }
        self.refresh_network();
        laid
    }
}
