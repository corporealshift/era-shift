//! Reports: what the town's history and services look like, for the
//! reporting screens. Every month adds a `Record`; every year's accounts
//! are summed into `World::books`.

use crate::finance::Ledger;
use crate::*;

/// One month of the town's numbers.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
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
    /// Share of commutes on foot, by streetcar, by car.
    pub walk: f32,
    pub transit: f32,
    pub car: f32,
    /// Share of streets more than half worn.
    pub worn: f32,
    /// What the repair crews would need to put all wear right.
    pub backlog: f32,
    /// What bringing services and streets up to date would cost.
    pub behind: f32,
    /// Bonds still owed.
    pub debt: f32,
}

/// A line in the services report.
pub struct ServiceRow {
    pub anchor: usize,
    pub kind: SKind,
    pub tech: &'static str,
    /// Eras behind (0 = up to date).
    pub behind: u8,
    pub wear: f32,
    pub staff: u16,
    pub wanted: u16,
}

/// How a concern on the report card reads: good news, a warning, trouble.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Good,
    Warn,
    Bad,
}

impl Ledger {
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
        self.municipal += o.municipal;
        self.bonds += o.bonds;
        self.overdraft += o.overdraft;
        self.repairs += o.repairs;
    }
}

impl World {
    /// What putting all the wear right would cost.
    pub fn wear_backlog(&self) -> f64 {
        self.tiles.iter().map(|t| t.wear as f64 * self.repair_cost(t)).sum()
    }

    /// Monthly, after the stats: add this month to the records and books.
    pub(crate) fn record_month(&mut self) {
        let st = &self.stats;
        let trips = (st.walk_trips + st.transit_trips + st.car_trips).max(1) as f32;
        let r = Record {
            month: self.month,
            pop: st.pop,
            jobs: st.jobs,
            housing: st.housing,
            money: self.money as f32,
            income: st.income as f32,
            expenses: st.expenses as f32,
            unemployment: st.unemployment,
            vacancy: st.vacancy,
            crime: st.crime,
            commute: st.avg_commute,
            walk: st.walk_trips as f32 / trips,
            transit: st.transit_trips as f32 / trips,
            car: st.car_trips as f32 / trips,
            worn: self.worn_share(),
            backlog: self.wear_backlog() as f32,
            behind: self.modernise_bill().0 as f32,
            debt: self.debt() as f32,
        };
        // A loaded game or a skipped-to year starts its records afresh.
        if self.records.last().is_some_and(|l| l.month >= r.month) {
            self.records.clear();
            self.books.clear();
        }
        self.records.push(r);
        let year = (self.year() - START_YEAR).max(0) as usize;
        if self.books.len() <= year {
            self.books.resize(year + 1, Ledger::default());
        }
        let l = self.ledger.clone();
        self.books[year].add(&l);
    }

    /// The services the town runs, oldest first.
    pub fn service_rows(&self) -> Vec<ServiceRow> {
        (0..N)
            .filter_map(|i| match self.tiles[i].kind {
                Kind::Service(s) => Some(ServiceRow {
                    anchor: i,
                    kind: s,
                    tech: modern::tech_name(s, self.tiles[i].tech.max(modern::tech_floor(s))),
                    behind: self.behind(i),
                    wear: self.tiles[i].wear,
                    staff: self.tiles[i].staff,
                    wanted: s.staff(),
                }),
                _ => None,
            })
            .collect()
    }

    /// For each service the town can have by now: the share of residents
    /// it reaches at all, and how strong the cover is where it reaches
    /// (overloaded or short-staffed stations cover thinly).
    pub fn coverage_shares(&self) -> Vec<(&'static str, f32, f32)> {
        let have = |s: SKind| self.tool_locked(Tool::Service(s)).is_none();
        let mut rows: Vec<(&'static str, fn(&Tile) -> f32)> = vec![("Police", |t| t.police)];
        if have(SKind::Fire) {
            rows.push(("Fire", |t| t.fire_cov));
        }
        if have(SKind::School) {
            rows.push(("Schools", |t| t.school));
        }
        if have(SKind::Hospital) {
            rows.push(("Hospitals", |t| t.health));
        }
        if have(SKind::Park) {
            rows.push(("Parks", |t| t.park));
        }
        if have(SKind::Waterworks) {
            rows.push(("Piped water", |t| t.water));
        }
        rows.push(("Sewers", |t| t.sewered as u8 as f32));
        let mut all = 0.0;
        let mut got = vec![0.0; rows.len()];
        let mut strength = vec![0.0; rows.len()];
        for t in &self.tiles {
            let Some(b) = t.building.as_ref() else { continue };
            if b.kind.zone() != Zone::Res || b.occ == 0 {
                continue;
            }
            all += b.occ as f32;
            for (k, (_, f)) in rows.iter().enumerate() {
                let v = f(t);
                if v > 0.02 {
                    got[k] += b.occ as f32;
                    strength[k] += b.occ as f32 * v.min(1.0);
                }
            }
        }
        rows.iter()
            .zip(got.into_iter().zip(strength))
            .map(|((n, _), (g, s))| (*n, if all > 0.0 { g / all } else { 0.0 }, if g > 0.0 { s / g } else { 0.0 }))
            .collect()
    }

    /// The month's report card: what's going well and what needs seeing to.
    pub fn report_card(&self) -> Vec<(Mark, String)> {
        let st = &self.stats;
        let mut out = Vec::new();
        let trend = self.trend();
        out.push(if self.money < 0.0 {
            (Mark::Bad, format!("Overdrawn by ${:.0}, and the bank charges interest on it.", -self.money))
        } else if trend < 0.0 && self.money + trend * 24.0 < 0.0 {
            (Mark::Bad, format!("Losing ${:.0} a month: the money runs out within two years.", -trend))
        } else if trend < 0.0 {
            (Mark::Warn, format!("Losing ${:.0} a month (${:.0} in hand).", -trend, self.money))
        } else {
            (Mark::Good, format!("The books balance: ${:+.0} a month.", trend))
        });
        if let Some(y) = self.records.iter().rev().nth(12) {
            let d = st.pop as i64 - y.pop as i64;
            let pct = d as f32 / y.pop.max(1) as f32 * 100.0;
            out.push(match pct {
                p if p <= -5.0 => (Mark::Bad, format!("Population down {:.0}% in a year ({d}).", -p)),
                p if p < 0.0 => (Mark::Warn, format!("Population slipping: {d} in a year.")),
                p => (Mark::Good, format!("Population up {p:.0}% in a year (+{d}).")),
            });
        }
        out.push(match st.unemployment {
            u if u > 0.15 => (Mark::Bad, format!("{:.0}% of residents have no job: zone industry or shops.", u * 100.0)),
            u if u > 0.08 => (Mark::Warn, format!("{:.0}% jobless.", u * 100.0)),
            u => (Mark::Good, format!("Jobs for nearly everyone ({:.0}% jobless).", u * 100.0)),
        });
        out.push(match st.vacancy {
            v if v > 0.3 => (Mark::Bad, format!("{:.0}% of homes stand empty.", v * 100.0)),
            v if v < 0.03 && st.housing > 0 => (Mark::Warn, "Hardly a home to be had: zone more housing.".into()),
            v => (Mark::Good, format!("{:.0}% of homes vacant.", v * 100.0)),
        });
        out.push(match st.crime {
            c if c > 0.25 => (Mark::Bad, format!("Crime is high ({:.0}%): police stations, jobs.", c * 100.0)),
            c if c > 0.12 => (Mark::Warn, format!("Crime {:.0}%.", c * 100.0)),
            c => (Mark::Good, format!("Crime low ({:.0}%).", c * 100.0)),
        });
        out.push(match st.avg_commute {
            c if c > 35.0 => (Mark::Bad, format!("Commutes average {c:.0} minutes: jobs are far from homes, or streets jammed.")),
            c if c > 25.0 => (Mark::Warn, format!("Commutes average {c:.0} minutes.")),
            c => (Mark::Good, format!("Commutes average {c:.0} minutes.")),
        });
        for (name, share, strength) in self.coverage_shares() {
            if share < 0.5 {
                let mark = if share < 0.2 && name != "Sewers" { Mark::Bad } else { Mark::Warn };
                out.push((mark, if share == 0.0 { format!("{name}: no residents served.") } else { format!("{name}: only {:.0}% of residents served.", share * 100.0) }));
            } else if strength < 0.4 {
                out.push((Mark::Warn, format!("{name}: stretched thin ({:.0}% strength where it reaches); build more, or modernise.", strength * 100.0)));
            }
        }
        let worn = self.worn_share();
        if worn > 0.1 {
            out.push((if worn > 0.25 { Mark::Bad } else { Mark::Warn }, format!("{:.0}% of streets badly worn (${:.0} of repairs waiting).", worn * 100.0, self.wear_backlog())));
        }
        let (cost, svc, bad, roads) = self.modernise_bill();
        if cost > 0.0 {
            let share = if roads > 0 { bad as f32 / roads as f32 } else { 0.0 };
            let mark = if svc > 2 || share > 0.5 { Mark::Bad } else { Mark::Warn };
            out.push((mark, format!("Behind the times: {svc} service(s), {:.0}% of streets; ${cost:.0} to bring up to date.", share * 100.0)));
        }
        let short = self.service_rows().iter().filter(|r| r.wanted > 0 && r.staff < r.wanted / 2).count();
        if short > 0 {
            out.push((Mark::Warn, format!("{short} public building(s) short of staff.")));
        }
        out
    }
}
