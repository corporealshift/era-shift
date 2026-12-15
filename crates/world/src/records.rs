//! Records, as the tile game's reports.rs: every month adds a Record and
//! every year's accounts are summed into the books; the report card, the
//! services' reach and the public buildings, for the reports window (F1).

use crate::game::Game;
use crate::geom::*;
use crate::plots::Zone;
use crate::services::Service;

/// The week's accounts, by line (as the tile game's Ledger).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Ledger {
    pub homes: f64,
    pub business: f64,
    pub produce: f64,
    pub fares: f64,
    pub enterprise: f64,
    pub grants: f64,
    pub streets: f64,
    pub railway: f64,
    pub tramways: f64,
    pub services: f64,
    pub repairs: f64,
    pub municipal: f64,
    pub bonds: f64,
    pub overdraft: f64,
    /// Power sold, and the plants' upkeep and fuel.
    #[serde(default)]
    pub power: f64,
    #[serde(default)]
    pub plants: f64,
    /// Airport landing fees.
    #[serde(default)]
    pub fees: f64,
    /// Parking meters (`kerb.rs`).
    #[serde(default)]
    pub meters: f64,
}

impl Ledger {
    pub fn income(&self) -> f64 {
        self.homes + self.business + self.produce + self.fares + self.enterprise + self.grants + self.power + self.fees + self.meters
    }
    pub fn expenses(&self) -> f64 {
        self.streets + self.railway + self.tramways + self.services + self.repairs + self.municipal + self.bonds + self.overdraft + self.plants
    }
    /// The lines with a name each, income positive and spending negative,
    /// leaving out the empty ones.
    pub fn lines(&self) -> Vec<(&'static str, f64)> {
        [
            ("Home taxes", self.homes),
            ("Business taxes", self.business),
            ("Produce", self.produce),
            ("Fares", self.fares),
            ("Enterprises", self.enterprise),
            ("Grants", self.grants),
            ("Power sales", self.power),
            ("Landing fees", self.fees),
            ("Parking meters", self.meters),
            ("Streets", -self.streets),
            ("Railway", -self.railway),
            ("Tramways", -self.tramways),
            ("Services", -self.services),
            ("Power plants", -self.plants),
            ("Repairs", -self.repairs),
            ("Town hall", -self.municipal),
            ("Bond payments", -self.bonds),
            ("Overdraft interest", -self.overdraft),
        ]
        .into_iter()
        .filter(|(_, v)| v.abs() >= 0.5)
        .collect()
    }

    /// The lines reckoned a month as a week pays them (`calendar::WEEK_PAY`),
    /// all but the bond payments: those are set a week when bonds are sold.
    pub fn weekly(self) -> Ledger {
        let w = crate::calendar::weekly;
        Ledger {
            homes: w(self.homes),
            business: w(self.business),
            produce: w(self.produce),
            fares: w(self.fares),
            enterprise: w(self.enterprise),
            grants: w(self.grants),
            streets: w(self.streets),
            railway: w(self.railway),
            tramways: w(self.tramways),
            services: w(self.services),
            repairs: w(self.repairs),
            municipal: w(self.municipal),
            bonds: self.bonds,
            overdraft: self.overdraft,
            power: w(self.power),
            plants: w(self.plants),
            fees: w(self.fees),
            meters: w(self.meters),
        }
    }

    pub fn add(&mut self, o: &Ledger) {
        self.homes += o.homes;
        self.business += o.business;
        self.produce += o.produce;
        self.fares += o.fares;
        self.enterprise += o.enterprise;
        self.grants += o.grants;
        self.streets += o.streets;
        self.railway += o.railway;
        self.tramways += o.tramways;
        self.services += o.services;
        self.repairs += o.repairs;
        self.municipal += o.municipal;
        self.bonds += o.bonds;
        self.overdraft += o.overdraft;
        self.power += o.power;
        self.plants += o.plants;
        self.fees += o.fees;
        self.meters += o.meters;
    }
}

/// The town's numbers in a week, kept at the start of each month (as the
/// tile game's monthly Record): twelve to a year, as before weeks.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Record {
    #[serde(alias = "month")]
    pub week: u32,
    pub pop: u32,
    pub jobs: u32,
    pub housing: u32,
    pub money: f32,
    pub income: f32,
    pub expenses: f32,
    pub unemployment: f32,
    pub vacancy: f32,
    pub crime: f32,
    pub commute: f32,
    pub walk: f32,
    pub transit: f32,
    pub car: f32,
    pub worn: f32,
    pub backlog: f32,
    pub behind: f32,
    pub debt: f32,
    /// Capital spending during the month ending at this record.
    #[serde(default)]
    pub capex: f32,
}

/// Civic and historical milestones earned over a century of city building.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Milestone {
    FirstThousand,
    RailHub,
    MotorTransition,
    WeatheredCrash,
    PostwarBoom,
    CleanPower,
    AdaptiveCity,
    CenturySteward,
}

impl Milestone {
    pub const ALL: [Milestone; 8] = [
        Milestone::FirstThousand,
        Milestone::RailHub,
        Milestone::MotorTransition,
        Milestone::WeatheredCrash,
        Milestone::PostwarBoom,
        Milestone::CleanPower,
        Milestone::AdaptiveCity,
        Milestone::CenturySteward,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Milestone::FirstThousand => "Town of a Thousand",
            Milestone::RailHub => "Rail Hub",
            Milestone::MotorTransition => "Motor Transition",
            Milestone::WeatheredCrash => "Weathered the Crash",
            Milestone::PostwarBoom => "Postwar Boom",
            Milestone::CleanPower => "Clean Energy",
            Milestone::AdaptiveCity => "Adaptive City",
            Milestone::CenturySteward => "Century Steward",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Milestone::FirstThousand => "Reach 1,000 residents in the valley.",
            Milestone::RailHub => "Open a freight depot with active rail traffic.",
            Milestone::MotorTransition => "Pave over half the road network in the motor age (1925+).",
            Milestone::WeatheredCrash => "Stay solvent past the Depression (1938+) with 500+ residents.",
            Milestone::PostwarBoom => "Grow past 2,500 residents from 1946 onwards.",
            Milestone::CleanPower => "Operate a hydro, nuclear, or wind and solar power plant.",
            Milestone::AdaptiveCity => "Protect a historic district or convert a brick mill into lofts.",
            Milestone::CenturySteward => "Lead a solvent town of 1,000+ residents into 1985 and beyond.",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct History {
    pub records: Vec<Record>,
    /// The books, a year each from 1885.
    pub books: Vec<Ledger>,
    /// This month's accounts.
    pub ledger: Ledger,
    /// A picture of the valley as each decade began.
    #[serde(default)]
    pub timeline: Vec<Snapshot>,
    /// Milestones reached and the year each was unlocked.
    #[serde(default)]
    pub milestones: Vec<(Milestone, i32)>,
    /// Running sums for monthly-averaged weekly records.
    #[serde(default)]
    pub month_income_sum: f64,
    #[serde(default)]
    pub month_expense_sum: f64,
    #[serde(default)]
    pub month_weeks: u32,
    /// Non-operating capital & project spending tracked week-to-week.
    #[serde(default)]
    pub capex_month: f64,
    #[serde(default)]
    pub capex_year: f64,
    #[serde(default)]
    pub capex_last_year: f64,
    /// Cash balance after the previous week's operating + financing step.
    #[serde(default)]
    pub last_money: Option<f64>,
}

/// The valley's picture (SNAP_PX square, RGB) at the start of a decade.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    #[serde(alias = "month")]
    pub week: u32,
    pub pop: u32,
    pub rgb: Vec<u8>,
}

/// The timeline pictures' size in pixels.
pub const SNAP_PX: usize = 96;

/// Money for the player: "$12,345", "-$2,267".
pub fn dollars(v: f64) -> String {
    let n = v.abs().round() as u64;
    let digits = n.to_string();
    let mut out = String::new();
    for (k, c) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{}${out}", if v <= -0.5 { "-" } else { "" })
}

impl Game {
    /// The map as a picture n pixels square (RGB): the ground by height and
    /// woods, water, plots by zone, services and the ways; land the town
    /// doesn't own dimmer.
    pub fn map_pixels(&self, n: usize) -> Vec<u8> {
        self.area_pixels(n, [0.0, 0.0], self.map.size()[0])
    }

    /// The valley the town started in, as a picture (the timeline's).
    pub fn valley_pixels(&self, n: usize) -> Vec<u8> {
        let (o, e) = self.map.valley();
        self.area_pixels(n, o, e[0])
    }

    /// The square from `lo`, `side` units across, as a picture n pixels square.
    pub fn area_pixels(&self, n: usize, lo: P, side: f32) -> Vec<u8> {
        use crate::plots::Zone;
        let s = side / n as f32;
        let at = |i: usize, j: usize| [lo[0] + (i as f32 + 0.5) * s, lo[1] + (j as f32 + 0.5) * s];
        let cell = |p: P| (((p[0] - lo[0]) / s).floor(), ((p[1] - lo[1]) / s).floor());
        let mut c = vec![[0.0f32; 3]; n * n];
        for j in 0..n {
            for i in 0..n {
                let p = at(i, j);
                c[j * n + i] = if self.map.wet(p) {
                    [0.24, 0.45, 0.70]
                } else {
                    let h = ((self.map.height(p) - crate::water::SHORE) / 3.0).clamp(0.0, 1.0);
                    let f = self.map.ground.woods.sample(p).clamp(0.0, 1.0);
                    let gr = [0.46 + 0.2 * h, 0.62 + 0.12 * h, 0.36 + 0.15 * h];
                    [gr[0] * (1.0 - 0.45 * f), gr[1] * (1.0 - 0.3 * f), gr[2] * (1.0 - 0.45 * f)]
                };
            }
        }
        let fill = |c: &mut Vec<[f32; 3]>, poly: &[P], col: [f32; 3]| {
            let (mut lo, mut hi) = (poly[0], poly[0]);
            for q in poly {
                lo = [lo[0].min(q[0]), lo[1].min(q[1])];
                hi = [hi[0].max(q[0]), hi[1].max(q[1])];
            }
            let ((a0, b0), (a1, b1)) = (cell(lo), cell(hi));
            if a1 < 0.0 || b1 < 0.0 || a0 >= n as f32 || b0 >= n as f32 {
                return;
            }
            let (i0, i1) = (a0.max(0.0) as usize, ((a1 + 1.0) as usize).min(n - 1));
            let (j0, j1) = (b0.max(0.0) as usize, ((b1 + 1.0) as usize).min(n - 1));
            for j in j0..=j1 {
                for i in i0..=i1 {
                    if crate::plots::inside(poly, at(i, j)) {
                        c[j * n + i] = col;
                    }
                }
            }
        };
        for p in &self.plots {
            // Parking lots and parks have no zone of their own.
            let col = if p.parking {
                [0.42, 0.42, 0.44]
            } else if p.green {
                [0.36, 0.58, 0.30]
            } else {
                let Some(z) = p.zone.or(p.building.map(|b| b.zone())) else { continue };
                let base = match z {
                    Zone::Res => [0.86, 0.78, 0.56],
                    Zone::Ind => [0.58, 0.46, 0.40],
                    Zone::Com => [0.46, 0.62, 0.82],
                    Zone::Farm => [0.78, 0.72, 0.36],
                };
                if p.building.is_some() { base } else { base.map(|v| v * 0.75 + 0.1) }
            };
            fill(&mut c, &p.poly, col);
        }
        for sv in &self.services {
            fill(&mut c, &sv.corners, [0.80, 0.30, 0.28]);
        }
        for (k, sg) in self.net.segs.iter().enumerate() {
            let col = match sg.way {
                crate::net::Way::Rail => [0.30, 0.24, 0.20],
                _ if sg.tram => [0.78, 0.55, 0.45],
                w if w.lanes() >= 2 => [0.72, 0.72, 0.70],
                _ => [0.58, 0.56, 0.52],
            };
            let bz = self.net.bez(k);
            let steps = (length(&bz) / (0.5 * s)).ceil().max(1.0) as usize;
            for t in 0..=steps {
                let (x, z) = cell(eval(&bz, t as f32 / steps as f32));
                let (i, j) = (x as usize, z as usize);
                if x >= 0.0 && z >= 0.0 && i < n && j < n {
                    c[j * n + i] = col;
                }
            }
        }
        let mut px = Vec::with_capacity(n * n * 3);
        for j in 0..n {
            for i in 0..n {
                let dim = if self.owns(at(i, j)) { 1.0 } else { 0.55 };
                for q in 0..3 {
                    px.push((c[j * n + i][q].clamp(0.0, 1.0) * dim * 255.0) as u8);
                }
            }
        }
        px
    }
}

/// A line in the services report.
pub struct ServiceRow {
    pub name: String,
    pub tech: &'static str,
    pub behind: u8,
    pub wear: f32,
    pub staff: u16,
    pub wanted: u16,
}

/// How a line of the report card reads: 0 good, 1 a warning, 2 trouble.
pub type Mark = u8;

impl Game {
    pub fn unemployment(&self) -> f32 {
        self.jobless_share()
    }

    /// The share of places in the town's homes standing empty. Farm
    /// families live on their farms, not in the homes (it counted them in,
    /// so the town looked fuller than it was).
    pub fn vacancy(&self) -> f32 {
        let (mut cap, mut occ) = (0u32, 0u32);
        for b in self.plots.iter().filter_map(|p| p.building).filter(|b| b.zone() == Zone::Res && !b.abandoned) {
            cap += b.cap as u32;
            occ += b.occ.min(b.cap) as u32;
        }
        if cap == 0 { 0.0 } else { 1.0 - occ as f32 / cap as f32 }
    }

    /// What putting all the wear right would cost.
    pub fn wear_backlog(&self) -> f64 {
        let pi = crate::net::price_index(self.year());
        let streets: f64 = self
            .net
            .segs
            .iter()
            .enumerate()
            .filter(|(_, g)| g.way.is_road() && !g.county)
            .map(|(s, g)| g.wear as f64 * crate::wear::ROAD_REPAIR_COST[g.surface() as usize] * length(&self.net.bez(s)) as f64)
            .sum();
        let sites: f64 = self.services.iter().map(|s| s.wear as f64 * s.kind.cost() * crate::wear::SERVICE_REPAIR_SHARE).sum();
        (streets + sites) * pi
    }

    /// What bringing the services and streets up to date would cost.
    pub fn modernise_bill(&self) -> f64 {
        let svc: f64 = (0..self.services.len()).map(|k| self.modernise_cost(k)).sum();
        let (bad, _) = self.unpaved();
        let want = crate::modern::surface_in(self.year());
        svc + bad as f64 * crate::modern::PAVE_COST[want as usize] * crate::net::price_index(self.year())
    }

    /// The town's numbers this week, for the records.
    fn record(&self) -> Record {
        let st = &self.town.stats;
        let trips = (st.walk_trips + st.transit_trips + st.car_trips).max(1) as f32;
        let (avg_in, avg_out) = if self.history.month_weeks > 0 {
            let n = self.history.month_weeks as f64;
            (self.history.month_income_sum / n, self.history.month_expense_sum / n)
        } else {
            (st.income, st.expenses)
        };
        Record {
            week: self.week,
            pop: st.pop,
            jobs: st.jobs,
            housing: st.housing,
            money: self.money as f32,
            income: avg_in as f32,
            expenses: avg_out as f32,
            unemployment: self.unemployment(),
            vacancy: self.vacancy(),
            crime: st.crime,
            commute: st.avg_commute,
            walk: st.walk_trips as f32 / trips,
            transit: st.transit_trips as f32 / trips,
            car: st.car_trips as f32 / trips,
            worn: self.worn_share(),
            backlog: self.wear_backlog() as f32,
            behind: self.modernise_bill() as f32,
            debt: self.debt() as f32,
            capex: self.history.capex_month as f32,
        }
    }

    /// Each week, after the budget: the week's accounts into the year's
    /// books, and as each month begins the town's monthly-averaged numbers
    /// into the records (twelve a year).
    pub(crate) fn record_week(&mut self) {
        // As each decade begins, a picture of the valley for the timeline.
        if self.new_year() && self.year() % 10 == 0 && self.week > 0 {
            let snap = Snapshot { week: self.week, pop: self.town.stats.pop, rgb: self.valley_pixels(SNAP_PX) };
            self.history.timeline.push(snap);
        }
        // Time run back (a test, a reload into the same history): start again.
        if self.history.records.last().is_some_and(|l| l.week >= self.week) {
            self.history.records.clear();
            self.history.books.clear();
            self.history.month_income_sum = 0.0;
            self.history.month_expense_sum = 0.0;
            self.history.month_weeks = 0;
            self.history.capex_month = 0.0;
            self.history.capex_year = 0.0;
            self.history.capex_last_year = 0.0;
        }
        if self.month_begins().is_some() {
            let r = self.record();
            self.history.records.push(r);
            self.history.month_income_sum = 0.0;
            self.history.month_expense_sum = 0.0;
            self.history.month_weeks = 0;
            self.history.capex_month = 0.0;
        }
        let h = &mut self.history;
        let year = (self.week / crate::calendar::WEEKS) as usize;
        if h.books.len() <= year {
            h.books.resize(year + 1, Ledger::default());
        }
        let l = h.ledger.clone();
        h.books[year].add(&l);
    }

    /// Award any newly qualified civic milestones for the current month.
    pub(crate) fn check_milestones(&mut self) {
        let y = self.year();
        let pop = self.town.stats.pop;
        let (bad, all) = self.unpaved();
        let mut unlocked = Vec::new();
        for m in Milestone::ALL {
            if self.history.milestones.iter().any(|&(k, _)| k == m) {
                continue;
            }
            let hit = match m {
                Milestone::FirstThousand => pop >= 1000,
                Milestone::RailHub => self.services.iter().any(|s| s.kind == Service::Depot) && self.net.segs.iter().any(|s| s.way == crate::net::Way::Rail && s.vol >= 0.5),
                Milestone::MotorTransition => y >= 1925 && all > 0.0 && bad <= all * 0.5 && self.net.segs.iter().any(|s| s.way.is_road() && s.surface() >= 1),
                Milestone::WeatheredCrash => y >= 1938 && self.money >= 0.0 && pop >= 500,
                Milestone::PostwarBoom => y >= 1946 && pop >= 2500,
                Milestone::CleanPower => self.services.iter().any(|s| s.kind == Service::Power && matches!(s.tech, crate::power::HYDRO | crate::power::NUCLEAR | crate::power::WIND)),
                Milestone::AdaptiveCity => self.plots.iter().any(|p| p.historic || p.building.is_some_and(|b| b.loft)),
                Milestone::CenturySteward => y >= 1985 && self.money >= 0.0 && pop >= 1000,
            };
            if hit {
                unlocked.push(m);
            }
        }
        for m in unlocked {
            self.history.milestones.push((m, y));
            self.say(&format!("MILESTONE ({y}): {} — {}", m.name(), m.desc()));
        }
    }

    /// The public buildings.
    pub fn service_rows(&self) -> Vec<ServiceRow> {
        (0..self.services.len())
            .map(|k| {
                let s = &self.services[k];
                ServiceRow {
                    name: format!("{} {}", s.kind.name(), self.place_name(s.centre())),
                    tech: crate::modern::tech_name(s.kind, s.tech.max(crate::modern::tech_floor(s.kind))),
                    behind: self.behind(k),
                    wear: s.wear,
                    staff: s.crew(),
                    wanted: self.site_jobs(k),
                }
            })
            .collect()
    }

    /// For each service the town can have by now: the share of residents
    /// it reaches, and how strong the cover is where it reaches.
    pub fn coverage_shares(&self) -> Vec<(&'static str, f32, f32)> {
        let have = |s: Service| self.service_locked(s).is_none();
        let mut rows: Vec<(&'static str, fn(&crate::plots::PlotState) -> f32)> = vec![("Police", |t| t.police)];
        if have(Service::Fire) {
            rows.push(("Fire", |t| t.fire));
        }
        if have(Service::School) {
            rows.push(("Schools", |t| t.school));
        }
        if have(Service::Hospital) {
            rows.push(("Hospitals", |t| t.health));
        }
        rows.push(("Parks", |t| t.park));
        rows.push(("Piped water", |t| t.water));
        rows.push(("Sewers", |t| t.sewered as u8 as f32));
        let mut all = 0.0;
        let mut got = vec![0.0; rows.len()];
        let mut strength = vec![0.0; rows.len()];
        for p in &self.plots {
            let Some(b) = p.building else { continue };
            if b.zone() != Zone::Res || b.occ == 0 {
                continue;
            }
            all += b.occ as f32;
            for (k, (_, f)) in rows.iter().enumerate() {
                let v = f(&p.st);
                if v > 0.02 {
                    got[k] += b.occ as f32;
                    strength[k] += b.occ as f32 * v.min(1.0);
                }
            }
        }
        rows.iter().zip(got.into_iter().zip(strength)).map(|((n, _), (g, s))| (*n, if all > 0.0 { g / all } else { 0.0 }, if g > 0.0 { s / g } else { 0.0 })).collect()
    }

    /// The week's report card: what's going well and what needs seeing to.
    pub fn report_card(&self) -> Vec<(Mark, String)> {
        let st = &self.town.stats;
        let mut out = Vec::new();
        let trend = self.trend();
        out.push(if self.money < 0.0 {
            (2, format!("Overdrawn by ${:.0}, and the bank charges interest on it.", -self.money))
        } else if trend < 0.0 && self.money + trend * (crate::calendar::weeks_in(6) as f64) < 0.0 {
            (2, format!("Losing ${:.0} a month: the money runs out within six months.", crate::calendar::a_month(-trend)))
        } else if trend < 0.0 {
            (1, format!("Losing ${:.0} a month (${:.0} in hand).", crate::calendar::a_month(-trend), self.money))
        } else {
            (0, format!("The books balance: ${:+.0} a month.", crate::calendar::a_month(trend)))
        });
        if let Some(y) = self.history.records.iter().rev().nth(12) {
            let d = st.pop as i64 - y.pop as i64;
            let pct = d as f32 / y.pop.max(1) as f32 * 100.0;
            out.push(match pct {
                p if p <= -5.0 => (2, format!("Population down {:.0}% in a year ({d}).", -p)),
                p if p < 0.0 => (1, format!("Population slipping: {d} in a year.")),
                p => (0, format!("Population up {p:.0}% in a year (+{d}).")),
            });
        }
        out.push(match self.unemployment() {
            u if u > 0.15 => (2, format!("{:.0}% of residents have no job: zone mills or shops.", u * 100.0)),
            u if u > 0.08 => (1, format!("{:.0}% jobless.", u * 100.0)),
            u => (0, format!("Jobs for nearly everyone ({:.0}% jobless).", u * 100.0)),
        });
        out.push(match self.vacancy() {
            v if v > 0.3 => (2, format!("{:.0}% of homes stand empty.", v * 100.0)),
            v if v < 0.03 && st.housing > 0 => (1, "Hardly a home to be had: zone more housing.".into()),
            v => (0, format!("{:.0}% of homes vacant.", v * 100.0)),
        });
        out.push(match st.crime {
            c if c > 0.25 => (2, format!("Crime is high ({:.0}%): police stations, jobs.", c * 100.0)),
            c if c > 0.12 => (1, format!("Crime {:.0}%.", c * 100.0)),
            c => (0, format!("Crime low ({:.0}%).", c * 100.0)),
        });
        out.push(match st.avg_commute {
            c if c > 35.0 => (2, format!("Commutes average {c:.0} minutes: jobs are far from homes, or streets jammed.")),
            c if c > 25.0 => (1, format!("Commutes average {c:.0} minutes.")),
            c => (0, format!("Commutes average {} minutes.", crate::route::show_minutes(c))),
        });
        for (name, share, strength) in self.coverage_shares() {
            if share < 0.5 {
                let mark = if share < 0.2 && name != "Sewers" { 2 } else { 1 };
                out.push((mark, if share == 0.0 { format!("{name}: no residents served.") } else { format!("{name}: only {:.0}% of residents served.", share * 100.0) }));
            } else if strength < 0.4 {
                out.push((1, format!("{name}: stretched thin ({:.0}% strength where it reaches); build more, or modernise.", strength * 100.0)));
            }
        }
        let worn = self.worn_share();
        if worn > 0.1 {
            out.push((if worn > 0.25 { 2 } else { 1 }, format!("{:.0}% of streets badly worn (${:.0} of repairs waiting).", worn * 100.0, self.wear_backlog())));
        }
        let cost = self.modernise_bill();
        if cost > 0.0 {
            let behind = (0..self.services.len()).filter(|&k| self.behind(k) > 0).count();
            let (bad, all) = self.unpaved();
            let share = if all > 0.0 { bad / all } else { 0.0 };
            out.push((if behind > 2 || share > 0.5 { 2 } else { 1 }, format!("Behind the times: {behind} service(s), {:.0}% of streets; ${cost:.0} to bring up to date.", share * 100.0)));
        }
        let short = self.service_rows().iter().filter(|r| r.wanted > 0 && r.staff < r.wanted / 2).count();
        if short > 0 {
            out.push((1, format!("{short} public building(s) short of staff.")));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monthly_records_average_cashflow_and_track_capex() {
        let mut g = Game::open(9);
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        let before = g.money;
        let plan = g.build_way(&straight([x, y], [x + 12.0, y]), crate::net::Way::Street, false);
        assert!(plan.problem.is_none());
        let street_cost = before - g.money;
        assert!(street_cost > 100.0);
        // Issuing a bond adds cash without corrupting CapEx tracking.
        g.issue_bond();
        for _ in 0..=crate::calendar::week_of_month(1) {
            g.week_tick();
        }
        assert!(g.history.capex_year >= street_cost - 1.0, "capex_year={} vs street={street_cost}", g.history.capex_year);
        assert!(!g.history.records.is_empty());
        assert!(g.history.records[0].capex as f64 >= street_cost - 1.0);
    }

    #[test]
    fn vacancy_counts_homes_not_the_farm_families() {
        // Kyle: "I am currently at 1% vacancy" in a town with homes to
        // spare: the farm families were counted against the homes.
        use crate::plots::{BKind, Building};
        let mut g = Game::open(9);
        for p in g.plots.iter_mut() {
            p.building = None;
        }
        let mut home = Building::new(BKind::Detached, 0);
        (home.cap, home.occ) = (10, 6);
        let mut farm = Building::new(BKind::Farmstead, 0);
        (farm.cap, farm.occ) = (8, 8);
        let mut empty = Building::new(BKind::Detached, 0);
        (empty.cap, empty.occ, empty.abandoned) = (10, 0, true);
        g.plots[0].building = Some(home);
        g.plots[1].building = Some(farm);
        g.plots[2].building = Some(empty);
        assert!((g.vacancy() - 0.4).abs() < 1e-6, "4 of the 10 homes are empty: {}", g.vacancy());
    }
}
