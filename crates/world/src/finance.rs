//! The town's credit, as the tile game's finance.rs: municipal bonds (money
//! now, paid back with interest over ten years), interest on an
//! overdraft, running costs per resident, the treasurer's warnings, the
//! creditors' notice and the end of a town that can't pay or has emptied.
//!
//! Unlike the tile game, a town whose notice runs out isn't finished: the
//! creditors take over its books (receivership) and time runs on. The
//! services' budget is held at its lowest, the tax can't be cut and no
//! bonds are sold until the town is back above the notice line. Only
//! owing past the debt ceiling (RUIN_AT, rising with prices) ends it.

use crate::era;
use crate::game::Game;
use crate::geom::*;

/// Running the town (lighting, sanitation, the town hall), per resident.
pub const MUNICIPAL_PER_RESIDENT: f64 = 0.05;
/// Base issue of bonds (1885 dollars, scaled with price index), and a 10-year term.
pub const BOND_SIZE: f64 = 5_000.0;
pub const BOND_WEEKS: u32 = crate::calendar::weeks_in(120);
/// The town can owe at most this many weeks of its income in bonds (but
/// always at least BOND_FLOOR): as much money as 30 months' did.
pub const CREDIT_WEEKS: f64 = 60.0;
pub const BOND_FLOOR: f64 = 10_000.0;
/// Annual and weekly interest on an overdraft (12% APR, charged weekly).
pub const OVERDRAFT_ANNUAL_RATE: f64 = 0.12;
pub const OVERDRAFT_RATE: f64 = OVERDRAFT_ANNUAL_RATE / crate::calendar::WEEKS as f64;
/// Owing more than this starts the creditors' notice; it runs this long.
pub const INSOLVENT_AT: f64 = -5_000.0;
pub const GRACE_WEEKS: u32 = 12;
/// Owing this much ends the town at once: the debt ceiling.
pub const RUIN_AT: f64 = 3.0 * INSOLVENT_AT;
/// Service budget levels (share of full funding).
pub const SERVICE_BUDGETS: [f32; 3] = [0.5, 0.75, 1.0];
/// Streetcar fares, per rider per unit of line ridden (1885 dollars).
pub const FARE: f64 = 0.01;

/// Municipal budget departments that can be funded independently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dept {
    Safety = 0,
    Civic = 1,
    Works = 2,
    Transit = 3,
}

impl Dept {
    pub const ALL: [Dept; 4] = [Dept::Safety, Dept::Civic, Dept::Works, Dept::Transit];

    pub fn name(self) -> &'static str {
        match self {
            Dept::Safety => "Safety",
            Dept::Civic => "Civic",
            Dept::Works => "Works",
            Dept::Transit => "Transit",
        }
    }
}

/// Which budget department funds a given service site.
pub fn service_dept(s: crate::services::Service) -> Dept {
    use crate::services::Service;
    match s {
        Service::Police | Service::Fire => Dept::Safety,
        Service::School
        | Service::Hospital
        | Service::Sanatorium
        | Service::Park
        | Service::CityPark
        | Service::Plaza
        | Service::Playground
        | Service::BallFields
        | Service::College
        | Service::HistoricDistrict
        | Service::Courthouse
        | Service::OperaHouse
        | Service::Museum
        | Service::MoviePalace
        | Service::CountyFair
        | Service::DriveIn
        | Service::Stadium
        | Service::Mall
        | Service::TownCentre
        | Service::Fairground
        | Service::Asylum => Dept::Civic,
        Service::Depot
        | Service::FreightDepot
        | Service::RailPlatform
        | Service::FreightSiding
        | Service::DockBerth
        | Service::DockWarehouse
        | Service::AirportWing
        | Service::AirportRunway
        | Service::Waterworks
        | Service::SewageWorks
        | Service::GrainElevator
        | Service::SteelWorks
        | Service::RailYard
        | Service::Port
        | Service::Power
        | Service::Airport
        | Service::Airfield
        | Service::GrandStation
        | Service::WaterTower
        | Service::Lighthouse
        | Service::Garage => Dept::Works,
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Bond {
    /// Principal still owed, the payment and interest rate each week.
    pub owed: f64,
    pub payment: f64,
    pub rate: f64,
    #[serde(alias = "months_left")]
    pub weeks_left: u32,
}

/// The town's credit and standing.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Credit {
    pub bonds: Vec<Bond>,
    /// The last twelve weeks' net.
    pub net_history: Vec<f64>,
    pub notice_until: Option<u32>,
    /// The worst warning said (0 fine, 1 falling, 2 in the red, 3 notice).
    pub alarm_said: u8,
    pub peak_pop: u32,
    pub founded: Option<u32>,
    /// Why the town is finished, once it is.
    pub collapsed: Option<String>,
    /// The creditors run the books (the notice ran out).
    #[serde(default)]
    pub receivership: bool,
}

/// Yearly bond interest by date: railway-age credit, cheaper money in the
/// 1910s and 1920s, dear money once the banks fail.
pub fn bond_rate(year_f: f32) -> f64 {
    if year_f >= era::CRASH_YEAR {
        0.065
    } else if year_f >= 1910.0 {
        0.045
    } else {
        0.05
    }
}

/// The month and year week w falls in: "Jan 1885".
pub fn month_name(w: u32) -> String {
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{} {}", M[crate::calendar::month_of(w) as usize], crate::game::START_YEAR + (w / crate::calendar::WEEKS) as i32)
}

impl Game {
    pub fn debt(&self) -> f64 {
        self.credit.bonds.iter().map(|b| b.owed).sum()
    }

    /// Where the creditors' notice starts, and the debt ceiling (both rise
    /// with prices).
    pub fn insolvent_at(&self) -> f64 {
        INSOLVENT_AT * crate::net::price_index(self.year())
    }
    pub fn ruin_at(&self) -> f64 {
        RUIN_AT * crate::net::price_index(self.year())
    }

    pub fn credit_limit(&self) -> f64 {
        (self.town.stats.income * CREDIT_WEEKS).max(BOND_FLOOR)
    }

    /// Face amount of one bond issue, scaled cleanly with prices ($5k base, up to ~$13k by 2020).
    pub fn bond_size(&self) -> f64 {
        ((BOND_SIZE * crate::net::price_index(self.year())) / 1_000.0).round().max(5.0) * 1_000.0
    }

    /// Share of weekly operating income absorbed by scheduled bond payments.
    pub fn debt_service_ratio(&self) -> f64 {
        let pmt: f64 = self.credit.bonds.iter().map(|b| b.payment).sum();
        if pmt <= 0.0 { 0.0 } else { pmt / self.town.stats.income.max(1.0) }
    }

    /// Municipal credit rating `(grade, annual_rate_spread)` from leverage, cashflow, and receivership.
    pub fn credit_rating(&self) -> (&'static str, f64) {
        let limit = self.credit_limit().max(1.0);
        let util = self.debt() / limit;
        let dsr = self.debt_service_ratio();
        if self.credit.receivership || self.credit.notice_until.is_some() {
            ("Junk", 0.045)
        } else if self.money < 0.0 || util > 0.75 || dsr > 0.35 {
            ("BBB", 0.025)
        } else if util > 0.45 || dsr > 0.20 || self.trend() < -5.0 {
            ("A", 0.010)
        } else if util > 0.15 {
            ("AA", 0.0)
        } else {
            ("AAA", -0.005)
        }
    }

    /// Annualized coupon APR on a new bond issue after the town's credit spread.
    pub fn effective_bond_rate(&self) -> f64 {
        (bond_rate(self.year_f()) + self.credit_rating().1).max(0.025)
    }

    pub fn bond_refused(&self) -> Option<String> {
        if self.credit.collapsed.is_some() {
            return Some("The town is in the creditors' hands".into());
        }
        if self.credit.receivership {
            return Some("In receivership: the creditors sell no more bonds".into());
        }
        let amt = self.bond_size();
        if self.debt() + amt > self.credit_limit() + 1.0 {
            return Some(format!("No buyers: the town already owes ${:.0} on bonds against ${:.0} a month of income", self.debt(), crate::calendar::a_month(self.town.stats.income)));
        }
        None
    }

    pub fn bond_payment(&self) -> f64 {
        let amt = self.bond_size();
        let r = self.effective_bond_rate() / crate::calendar::WEEKS as f64;
        amt * r / (1.0 - (1.0 + r).powi(-(BOND_WEEKS as i32)))
    }

    /// Sell an issue of bonds; a message for the player.
    pub fn issue_bond(&mut self) -> String {
        if let Some(why) = self.bond_refused() {
            return why;
        }
        let amt = self.bond_size();
        let (grade, _) = self.credit_rating();
        let annual = self.effective_bond_rate();
        let r = annual / crate::calendar::WEEKS as f64;
        let payment = amt * r / (1.0 - (1.0 + r).powi(-(BOND_WEEKS as i32)));
        self.credit.bonds.push(Bond { owed: amt, payment, rate: r, weeks_left: BOND_WEEKS });
        self.money += amt;
        if let Some(m) = self.history.last_money.as_mut() {
            *m += amt;
        }
        let msg = format!(
            "The town sells ${amt:.0} of bonds ({grade}) at {:.1}% APR: ${:.0} a month for {} years. Owed on bonds: ${:.0}.",
            annual * 100.0,
            crate::calendar::a_month(payment),
            BOND_WEEKS / crate::calendar::WEEKS,
            self.debt()
        );
        self.say(&msg);
        msg
    }

    /// Pay off the highest-rate/largest bond early, or prepay in $1,000 increments.
    pub fn repay_bond(&mut self) -> String {
        let bonds = &self.credit.bonds;
        let Some(k) = (0..bonds.len()).max_by(|&a, &b| bonds[a].rate.total_cmp(&bonds[b].rate).then_with(|| bonds[a].owed.total_cmp(&bonds[b].owed))) else {
            return "The town owes nothing on bonds".into();
        };
        let owed = self.credit.bonds[k].owed;
        if self.money >= owed {
            self.money -= owed;
            if let Some(m) = self.history.last_money.as_mut() {
                *m -= owed;
            }
            self.credit.bonds.remove(k);
            let msg = format!("Bond paid off early: ${owed:.0}. Owed on bonds: ${:.0}.", self.debt());
            self.say(&msg);
            return msg;
        }
        if self.money >= 1_000.0 {
            let pay = ((self.money / 1_000.0).floor() * 1_000.0).min(owed);
            self.money -= pay;
            if let Some(m) = self.history.last_money.as_mut() {
                *m -= pay;
            }
            let b = &mut self.credit.bonds[k];
            b.owed = (b.owed - pay).max(0.0);
            b.payment *= b.owed / owed.max(1.0);
            let rem = b.owed;
            let msg = format!("Paid down ${pay:.0} on a municipal bond (${rem:.0} remaining on it, ${:.0} total debt).", self.debt());
            self.say(&msg);
            return msg;
        }
        format!("Paying off or paying down a bond takes at least $1,000 (${owed:.0} owed)")
    }

    /// Funding share for one department (falls back to unified service budget if unset).
    pub fn dept_budget(&self, d: Dept) -> f32 {
        self.town.depts.map_or(self.town.service_budget, |a| a[d as usize])
    }

    fn sync_service_budget_mean(&mut self) {
        if let Some(a) = self.town.depts {
            self.town.service_budget = (a.iter().sum::<f32>()) / 4.0;
        }
    }

    /// Step one department's funding down (-1) or up (+1).
    pub fn adjust_dept_budget(&mut self, d: Dept, dir: i32) -> f32 {
        if self.credit.receivership {
            self.town.depts = Some([SERVICE_BUDGETS[0]; 4]);
            self.town.service_budget = SERVICE_BUDGETS[0];
            return SERVICE_BUDGETS[0];
        }
        let cur = self.dept_budget(d);
        let mut a = self.town.depts.unwrap_or([self.town.service_budget; 4]);
        let now = SERVICE_BUDGETS.iter().position(|&b| (b - cur).abs() < 0.01).unwrap_or(2) as i32;
        let k = (now + dir).clamp(0, 2) as usize;
        a[d as usize] = SERVICE_BUDGETS[k];
        self.town.depts = Some(a);
        self.sync_service_budget_mean();
        SERVICE_BUDGETS[k]
    }

    /// Cycle one department's funding: 100% -> 75% -> 50% -> 100%.
    pub fn cycle_dept_budget(&mut self, d: Dept) -> f32 {
        if self.credit.receivership {
            return self.adjust_dept_budget(d, -1);
        }
        let cur = self.dept_budget(d);
        let mut a = self.town.depts.unwrap_or([self.town.service_budget; 4]);
        let now = SERVICE_BUDGETS.iter().position(|&b| (b - cur).abs() < 0.01).unwrap_or(2);
        let next = if now == 0 { 2 } else { now - 1 };
        a[d as usize] = SERVICE_BUDGETS[next];
        self.town.depts = Some(a);
        self.sync_service_budget_mean();
        SERVICE_BUDGETS[next]
    }

    /// Step all departments' service budgets down (-1) or up (+1).
    pub fn adjust_service_budget(&mut self, dir: i32) -> f32 {
        if self.credit.receivership {
            self.town.service_budget = SERVICE_BUDGETS[0];
            self.town.depts = Some([SERVICE_BUDGETS[0]; 4]);
            return self.town.service_budget;
        }
        let now = SERVICE_BUDGETS.iter().position(|&b| (b - self.town.service_budget).abs() < 0.12).unwrap_or(2) as i32;
        let k = (now + dir).clamp(0, 2) as usize;
        self.town.service_budget = SERVICE_BUDGETS[k];
        self.town.depts = Some([SERVICE_BUDGETS[k]; 4]);
        self.town.service_budget
    }

    /// The week's fares, and the costs of running the town and of
    /// credit: (fares, town hall, bonds, overdraft).
    pub(crate) fn credit_lines(&self) -> (f64, f64, f64, f64) {
        let idx = era::prosperity(self.year_f()) as f64;
        let fares: f64 = if self.offers.franchise {
            0.0
        } else {
            self.net.segs.iter().enumerate().filter(|(_, g)| (g.tram || g.bus) && g.riders > 0.0).map(|(s, g)| g.riders as f64 * length(&self.net.bez(s)) as f64 * FARE * idx).sum()
        };
        let municipal = MUNICIPAL_PER_RESIDENT * idx * self.population() as f64;
        let bonds: f64 = self.credit.bonds.iter().map(|b| b.payment).sum();
        let overdraft = (-self.money).max(0.0) * OVERDRAFT_RATE;
        (fares, municipal, bonds, overdraft)
    }

    /// The average weekly net over the last six weeks.
    pub fn trend(&self) -> f64 {
        let h = &self.credit.net_history;
        let n = h.len().min(6);
        if n == 0 {
            return self.town.stats.income - self.town.stats.expenses;
        }
        h.iter().rev().take(n).sum::<f64>() / n as f64
    }

    pub fn months_to_broke(&self) -> Option<f64> {
        let t = self.trend();
        (t < -0.5 && self.money > 0.0).then(|| self.money / -t)
    }

    pub fn notice_left(&self) -> Option<u32> {
        self.credit.notice_until.map(|m| m.saturating_sub(self.week))
    }

    fn alarm(&self) -> u8 {
        if self.credit.notice_until.is_some() {
            3
        } else if self.money < 0.0 {
            2
        } else if self.months_to_broke().is_some_and(|m| m < 24.0) {
            1
        } else {
            0
        }
    }

    /// Where the money is heading, for the top bar.
    pub fn money_outlook(&self) -> String {
        if self.credit.receivership {
            format!(", IN RECEIVERSHIP (ceiling -${:.0})", -self.ruin_at())
        } else if let Some(m) = self.notice_left() {
            format!(", CREDITORS in {}", crate::calendar::months_text(m))
        } else if self.money < 0.0 {
            ", overdrawn".into()
        } else if let Some(m) = self.months_to_broke().filter(|&m| m < 36.0) {
            format!(", broke in {}", crate::calendar::months_text(m.ceil() as u32))
        } else {
            String::new()
        }
    }

    /// Weekly, after the budget: bond payments, the outlook, the
    /// creditors, and whether the town is finished.
    pub(crate) fn finance_week(&mut self) {
        let c = &mut self.credit;
        for b in c.bonds.iter_mut() {
            let interest = b.owed * b.rate;
            b.owed = (b.owed - (b.payment - interest)).max(0.0);
            b.weeks_left = b.weeks_left.saturating_sub(1);
        }
        let paid = c.bonds.iter().filter(|b| b.weeks_left == 0).count();
        c.bonds.retain(|b| b.weeks_left > 0);
        if paid > 0 {
            self.say("A bond issue is paid off.");
        }
        let net = self.town.stats.income - self.town.stats.expenses;
        let h = &mut self.credit.net_history;
        h.push(net);
        if h.len() > 12 {
            h.remove(0);
        }
        let (insolvent, ruin) = (self.insolvent_at(), self.ruin_at());
        if self.money < insolvent && self.credit.notice_until.is_none() && !self.credit.receivership {
            self.credit.notice_until = Some(self.week + GRACE_WEEKS);
            let msg = format!(
                "CREDITORS' NOTICE: the town owes ${:.0}. Get the balance back above -${:.0} by {} or the creditors take over the books. Raise taxes, cut the services' budget, sell bonds, bulldoze what costs more than it brings in.",
                -self.money,
                -insolvent,
                month_name(self.week + GRACE_WEEKS)
            );
            self.say(&msg);
        } else if self.money >= insolvent && (self.credit.notice_until.is_some() || self.credit.receivership) {
            if self.credit.receivership {
                self.say("The creditors hand the books back. The town is still in the red: keep at it.");
            } else {
                self.say("The creditors withdraw their notice. The town is still in the red: keep at it.");
            }
            self.credit.notice_until = None;
            self.credit.receivership = false;
        } else if self.credit.notice_until.is_some_and(|m| self.week >= m) && !self.credit.receivership {
            // The notice ran out: the creditors take over the books.
            self.credit.notice_until = None;
            self.credit.receivership = true;
            self.town.service_budget = SERVICE_BUDGETS[0];
            self.town.depts = Some([SERVICE_BUDGETS[0]; 4]);
            let floor = crate::sim::BASE_TAX_PCT + 2.0;
            self.town.tax_pct = self.town.tax_pct.max(floor).min(crate::sim::MAX_TAX_PCT);
            if let Some(b) = self.town.biz_tax_pct.as_mut() {
                *b = (*b).max(floor).min(crate::sim::MAX_TAX_PCT);
            }
            self.say(&format!(
                "RECEIVERSHIP: the creditors take over the town's books. Services are cut to half, the tax is raised and can't be cut, and no bonds are sold until the town owes less than ${:.0}. Owing ${:.0} ends the town.",
                -insolvent, -ruin
            ));
        } else if self.notice_left() == Some(3) {
            self.say(&format!("{} left on the creditors' notice.", crate::calendar::months_text(3).replacen('a', "A", 1)));
        }
        let alarm = self.alarm();
        if alarm > self.credit.alarm_said {
            match alarm {
                1 => {
                    let m = self.months_to_broke().unwrap_or(0.0);
                    self.say(&format!(
                        "The treasurer warns: the town is losing ${:.0} a month. At this rate the money runs out in about {}.",
                        crate::calendar::a_month(-self.trend()),
                        crate::calendar::months_text(m.ceil() as u32)
                    ));
                }
                2 => self.say(&format!("The town is overdrawn. The bank charges {:.2}% a month ({:.0}% APR) on what's owed; at -${:.0} the creditors step in.", crate::calendar::a_month(OVERDRAFT_RATE * 100.0), OVERDRAFT_ANNUAL_RATE * 100.0, -self.insolvent_at())),
                _ => {}
            }
        }
        if alarm < self.credit.alarm_said && (alarm == 0 || self.trend() > 0.0) {
            self.credit.alarm_said = alarm;
        } else {
            self.credit.alarm_said = self.credit.alarm_said.max(alarm);
        }
        self.check_collapse();
    }

    fn check_collapse(&mut self) {
        let pop = self.town.stats.pop;
        let founded = *self.credit.founded.get_or_insert(self.week);
        self.credit.peak_pop = self.credit.peak_pop.max(pop);
        let peak = self.credit.peak_pop;
        let reason = if self.money < self.ruin_at() {
            Some(format!("Ruined: the town owes {}, past its debt ceiling of {}. The creditors take it over.", crate::records::dollars(-self.money), crate::records::dollars(-self.ruin_at())))
        } else if peak >= 400 && (pop as f32) < peak as f32 * 0.3 {
            Some(format!("Collapse: population fell to {pop} from a peak of {peak}."))
        } else if self.week >= founded + crate::calendar::weeks_in(120) && pop < 50 {
            Some(format!("Ghost town: only {pop} residents in {}.", self.year()))
        } else {
            None
        };
        if let Some(r) = reason {
            self.say(&r);
            self.credit.collapsed = Some(r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bonds_are_paid_back_and_a_bankrupt_town_falls_to_its_creditors() {
        let mut g = Game::open(9);
        g.money = 0.0;
        g.town.stats.income = 100.0;
        let m = g.issue_bond();
        assert!(m.contains("bonds") && g.money == BOND_SIZE, "{m}");
        assert!(g.debt() > 0.0);
        g.issue_bond();
        assert!(g.bond_refused().is_some(), "two issues is the floor's worth");
        for _ in 0..BOND_WEEKS {
            g.finance_week();
        }
        assert!(g.credit.bonds.is_empty(), "paid off in ten years");
        let mut g = Game::open(9);
        g.money = 1.5 * g.insolvent_at();
        g.town.stats.pop = 500;
        g.finance_week();
        assert!(g.credit.notice_until.is_some());
        for _ in 0..GRACE_WEEKS {
            g.week += 1;
            g.finance_week();
        }
        // The notice ran out: receivership, not the end.
        assert!(g.credit.collapsed.is_none() && g.credit.receivership);
        assert_eq!(g.town.service_budget, SERVICE_BUDGETS[0]);
        assert_eq!(g.adjust_service_budget(1), SERVICE_BUDGETS[0], "held at its lowest");
        let tax = g.town.tax_pct;
        g.adjust_tax(-3.0);
        assert_eq!(g.town.tax_pct, tax, "the tax can't be cut");
        assert!(g.bond_refused().is_some());
        // Back above the line: the books come back.
        g.money = 0.0;
        g.finance_week();
        assert!(!g.credit.receivership);
        g.adjust_tax(-1.0);
        assert!(g.town.tax_pct < tax);
        // Past the ceiling: the end.
        g.money = g.ruin_at() - 1.0;
        g.finance_week();
        assert!(g.credit.collapsed.as_deref().is_some_and(|r| r.starts_with("Ruined")), "{:?}", g.credit.collapsed);
    }

    #[test]
    fn bonds_apr_dynamic_size_credit_rating_prepay_and_overdraft() {
        assert_eq!(BOND_WEEKS, 10 * crate::calendar::WEEKS, "ten years");
        let mut g = Game::open(9);
        assert_eq!(g.bond_size(), 5_000.0);
        g.year_set(2020);
        assert!(g.bond_size() > 5_000.0, "late-era bond size scales up: {}", g.bond_size());

        g.year_set(1915);
        g.town.stats.income = 500.0;
        g.money = 2_000.0;
        assert_eq!(g.credit_rating().0, "AAA");
        let apr = g.effective_bond_rate();
        assert!((apr - 0.04).abs() < 1e-6, "AAA in 1915 = 4.5% - 0.5% = 4.0%, got {apr}");
        g.issue_bond();
        let b = &g.credit.bonds[0];
        let owed_before = b.owed;
        assert!((b.rate * crate::calendar::WEEKS as f64 - apr).abs() < 1e-6, "a tick's rate is the yearly APR over the ticks in a year");
        let pmt_before = b.payment;

        // Partial prepayment of $2,000 reduces owed and scheduled weekly payment proportionally.
        g.money = 2_400.0;
        let msg = g.repay_bond();
        assert!(msg.contains("Paid down $2000"), "{msg}");
        assert!((g.credit.bonds[0].owed - (owed_before - 2_000.0)).abs() < 1e-6);
        assert!(g.credit.bonds[0].payment < pmt_before * ((owed_before - 2_000.0) / owed_before + 0.05));

        // Overdrawn town gets BBB rating and 12% APR overdraft unscaled by WEEK_PAY.
        g.money = -10_000.0;
        assert_eq!(g.credit_rating().0, "BBB");
        let (_, _, _, od) = g.credit_lines();
        assert!((od - 10_000.0 * OVERDRAFT_RATE).abs() < 1e-6);
        let mut l = crate::records::Ledger::default();
        l.overdraft = od;
        let lw = l.weekly();
        assert!((lw.overdraft - od).abs() < 1e-6, "overdraft charge must not be halved by WEEK_PAY");
    }
}
