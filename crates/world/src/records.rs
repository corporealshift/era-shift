//! Records, as the tile game's reports.rs: every month adds a Record and
//! every year's accounts are summed into the books; the report card, the
//! services' reach and the public buildings, for the reports window (F1).

use crate::game::Game;
use crate::geom::*;
use crate::plots::Zone;
use crate::services::Service;

/// The month's accounts, by line (as the tile game's Ledger).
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
}

impl Ledger {
    pub fn income(&self) -> f64 {
        self.homes + self.business + self.produce + self.fares + self.enterprise + self.grants
    }
    pub fn expenses(&self) -> f64 {
        self.streets + self.railway + self.tramways + self.services + self.repairs + self.municipal + self.bonds + self.overdraft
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
    }
}

/// One month of the town's numbers (as the tile game's Record).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Record {
    pub month: u32,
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
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct History {
    pub records: Vec<Record>,
    /// The books, a year each from 1885.
    pub books: Vec<Ledger>,
    /// This month's accounts.
    pub ledger: Ledger,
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

    pub fn vacancy(&self) -> f32 {
        let s = &self.town.stats;
        if s.housing == 0 { 0.0 } else { 1.0 - s.pop.min(s.housing) as f32 / s.housing as f32 }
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

    /// Monthly, after the budget: add the month to the records and books.
    pub(crate) fn record_month(&mut self) {
        let st = &self.town.stats;
        let trips = (st.walk_trips + st.transit_trips + st.car_trips).max(1) as f32;
        let r = Record {
            month: self.month,
            pop: st.pop,
            jobs: st.jobs,
            housing: st.housing,
            money: self.money as f32,
            income: st.income as f32,
            expenses: st.expenses as f32,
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
        };
        let h = &mut self.history;
        if h.records.last().is_some_and(|l| l.month >= r.month) {
            h.records.clear();
            h.books.clear();
        }
        h.records.push(r);
        let year = (self.month / 12) as usize;
        if h.books.len() <= year {
            h.books.resize(year + 1, Ledger::default());
        }
        let l = h.ledger.clone();
        h.books[year].add(&l);
    }

    /// The public buildings.
    pub fn service_rows(&self) -> Vec<ServiceRow> {
        (0..self.services.len())
            .map(|k| {
                let s = &self.services[k];
                ServiceRow {
                    name: format!("{} ({})", s.kind.name(), Game::place_name(s.centre())),
                    tech: crate::modern::tech_name(s.kind, s.tech.max(crate::modern::tech_floor(s.kind))),
                    behind: self.behind(k),
                    wear: s.wear,
                    staff: s.staff,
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
            if b.kind.zone() != Zone::Res || b.occ == 0 {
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

    /// The month's report card: what's going well and what needs seeing to.
    pub fn report_card(&self) -> Vec<(Mark, String)> {
        let st = &self.town.stats;
        let mut out = Vec::new();
        let trend = self.trend();
        out.push(if self.money < 0.0 {
            (2, format!("Overdrawn by ${:.0}, and the bank charges interest on it.", -self.money))
        } else if trend < 0.0 && self.money + trend * 24.0 < 0.0 {
            (2, format!("Losing ${:.0} a month: the money runs out within two years.", -trend))
        } else if trend < 0.0 {
            (1, format!("Losing ${:.0} a month (${:.0} in hand).", -trend, self.money))
        } else {
            (0, format!("The books balance: ${:+.0} a month.", trend))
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
            c => (0, format!("Commutes average {c:.0} minutes.")),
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
