//! The town's credit, as the tile game's finance.rs: municipal bonds (money
//! now, paid back with interest over ten years), interest on an
//! overdraft, running costs per resident, the treasurer's warnings, the
//! creditors' notice and the end of a town that can't pay or has emptied.

use crate::era;
use crate::game::Game;
use crate::geom::*;

/// Running the town (lighting, sanitation, the town hall), per resident.
pub const MUNICIPAL_PER_RESIDENT: f64 = 0.05;
/// One issue of bonds, and its term.
pub const BOND_SIZE: f64 = 5_000.0;
pub const BOND_MONTHS: u32 = 120;
/// The town can owe at most this many months of its income in bonds (but
/// always at least BOND_FLOOR).
pub const CREDIT_MONTHS: f64 = 30.0;
pub const BOND_FLOOR: f64 = 10_000.0;
/// Interest on an overdraft, a month.
pub const OVERDRAFT_RATE: f64 = 0.01;
/// Owing more than this starts the creditors' notice; it runs this long.
pub const INSOLVENT_AT: f64 = -5_000.0;
pub const GRACE_MONTHS: u32 = 12;
/// Owing this much ends the town at once.
pub const RUIN_AT: f64 = 3.0 * INSOLVENT_AT;
/// Service budget levels (share of full funding).
pub const SERVICE_BUDGETS: [f32; 3] = [0.5, 0.75, 1.0];
/// Streetcar fares, per rider per unit of line ridden.
pub const FARE: f64 = 0.01;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Bond {
    /// Principal still owed, the monthly payment and interest rate.
    pub owed: f64,
    pub payment: f64,
    pub rate: f64,
    pub months_left: u32,
}

/// The town's credit and standing.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Credit {
    pub bonds: Vec<Bond>,
    /// The last twelve months' net.
    pub net_history: Vec<f64>,
    pub notice_until: Option<u32>,
    /// The worst warning said (0 fine, 1 falling, 2 in the red, 3 notice).
    pub alarm_said: u8,
    pub peak_pop: u32,
    pub founded: Option<u32>,
    /// Why the town is finished, once it is.
    pub collapsed: Option<String>,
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

pub fn month_name(month: u32) -> String {
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{} {}", M[(month % 12) as usize], 1885 + (month / 12) as i32)
}

impl Game {
    pub fn debt(&self) -> f64 {
        self.credit.bonds.iter().map(|b| b.owed).sum()
    }

    pub fn credit_limit(&self) -> f64 {
        (self.town.stats.income * CREDIT_MONTHS).max(BOND_FLOOR)
    }

    pub fn bond_refused(&self) -> Option<String> {
        if self.credit.collapsed.is_some() {
            return Some("The town is in the creditors' hands".into());
        }
        if self.debt() + BOND_SIZE > self.credit_limit() + 1.0 {
            return Some(format!("No buyers: the town already owes ${:.0} on bonds against ${:.0} a month of income", self.debt(), self.town.stats.income));
        }
        None
    }

    pub fn bond_payment(&self) -> f64 {
        let r = bond_rate(self.year_f()) / 12.0;
        BOND_SIZE * r / (1.0 - (1.0 + r).powi(-(BOND_MONTHS as i32)))
    }

    /// Sell an issue of bonds; a message for the player.
    pub fn issue_bond(&mut self) -> String {
        if let Some(why) = self.bond_refused() {
            return why;
        }
        let r = bond_rate(self.year_f());
        let payment = self.bond_payment();
        self.credit.bonds.push(Bond { owed: BOND_SIZE, payment, rate: r / 12.0, months_left: BOND_MONTHS });
        self.money += BOND_SIZE;
        let msg = format!("The town sells ${BOND_SIZE:.0} of bonds at {:.1}%: ${payment:.0} a month for {} years. Owed on bonds: ${:.0}.", r * 100.0, BOND_MONTHS / 12, self.debt());
        self.say(&msg);
        msg
    }

    /// Pay off the bond with the most left on it, if the money is there.
    pub fn repay_bond(&mut self) -> String {
        let bonds = &self.credit.bonds;
        let Some(k) = (0..bonds.len()).max_by(|&a, &b| bonds[a].owed.total_cmp(&bonds[b].owed)) else {
            return "The town owes nothing on bonds".into();
        };
        let owed = self.credit.bonds[k].owed;
        if self.money < owed {
            return format!("Paying off a bond takes ${owed:.0}");
        }
        self.money -= owed;
        self.credit.bonds.remove(k);
        let msg = format!("Bond paid off early: ${owed:.0}. Owed on bonds: ${:.0}.", self.debt());
        self.say(&msg);
        msg
    }

    /// Step the services' budget down (-1) or up (+1).
    pub fn adjust_service_budget(&mut self, dir: i32) -> f32 {
        let now = SERVICE_BUDGETS.iter().position(|&b| (b - self.town.service_budget).abs() < 0.01).unwrap_or(2) as i32;
        let k = (now + dir).clamp(0, 2) as usize;
        self.town.service_budget = SERVICE_BUDGETS[k];
        self.town.service_budget
    }

    /// The month's fares, and the costs of running the town and of
    /// credit: (fares, town hall, bonds, overdraft).
    pub(crate) fn credit_lines(&self) -> (f64, f64, f64, f64) {
        let fares: f64 = if self.offers.franchise {
            0.0
        } else {
            self.net.segs.iter().enumerate().filter(|(_, g)| g.tram && g.riders > 0.0).map(|(s, g)| g.riders as f64 * length(&self.net.bez(s)) as f64 * FARE).sum()
        };
        let municipal = MUNICIPAL_PER_RESIDENT * self.population() as f64;
        let bonds: f64 = self.credit.bonds.iter().map(|b| b.payment).sum();
        let overdraft = (-self.money).max(0.0) * OVERDRAFT_RATE;
        (fares, municipal, bonds, overdraft)
    }

    /// The average monthly net over the last six months.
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
        self.credit.notice_until.map(|m| m.saturating_sub(self.month))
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
        if let Some(m) = self.notice_left() {
            format!(", CREDITORS in {m} mo")
        } else if self.money < 0.0 {
            ", overdrawn".into()
        } else if let Some(m) = self.months_to_broke().filter(|&m| m < 36.0) {
            format!(", broke in {:.0} mo", m.ceil())
        } else {
            String::new()
        }
    }

    /// Monthly, after the budget: bond payments, the outlook, the
    /// creditors, and whether the town is finished.
    pub(crate) fn finance_month(&mut self) {
        let c = &mut self.credit;
        for b in c.bonds.iter_mut() {
            let interest = b.owed * b.rate;
            b.owed = (b.owed - (b.payment - interest)).max(0.0);
            b.months_left = b.months_left.saturating_sub(1);
        }
        let paid = c.bonds.iter().filter(|b| b.months_left == 0).count();
        c.bonds.retain(|b| b.months_left > 0);
        if paid > 0 {
            self.say("A bond issue is paid off.");
        }
        let net = self.town.stats.income - self.town.stats.expenses;
        let h = &mut self.credit.net_history;
        h.push(net);
        if h.len() > 12 {
            h.remove(0);
        }
        if self.money < INSOLVENT_AT && self.credit.notice_until.is_none() {
            self.credit.notice_until = Some(self.month + GRACE_MONTHS);
            let msg = format!(
                "CREDITORS' NOTICE: the town owes ${:.0}. Get the balance back above -${:.0} by {} or the creditors take over the town. Raise taxes, cut the services' budget, sell bonds, bulldoze what costs more than it brings in.",
                -self.money,
                -INSOLVENT_AT,
                month_name(self.month + GRACE_MONTHS)
            );
            self.say(&msg);
        } else if self.money >= INSOLVENT_AT && self.credit.notice_until.is_some() {
            self.credit.notice_until = None;
            self.say("The creditors withdraw their notice. The town is still in the red: keep at it.");
        } else if self.notice_left() == Some(3) {
            self.say("Three months left on the creditors' notice.");
        }
        let alarm = self.alarm();
        if alarm > self.credit.alarm_said {
            match alarm {
                1 => {
                    let m = self.months_to_broke().unwrap_or(0.0);
                    self.say(&format!("The treasurer warns: the town is losing ${:.0} a month. At this rate the money runs out in about {:.0} months.", -self.trend(), m.ceil()));
                }
                2 => self.say(&format!("The town is overdrawn. The bank charges {:.0}% a month on what's owed; at -${:.0} the creditors step in.", OVERDRAFT_RATE * 100.0, -INSOLVENT_AT)),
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
        let founded = *self.credit.founded.get_or_insert(self.month);
        self.credit.peak_pop = self.credit.peak_pop.max(pop);
        let peak = self.credit.peak_pop;
        let reason = if self.money < RUIN_AT {
            Some(format!("Ruined: the town owes ${:.0}. The creditors take over at once.", -self.money))
        } else if self.credit.notice_until.is_some_and(|m| self.month >= m) && self.money < INSOLVENT_AT {
            Some(format!("Insolvent: the creditors' notice ran out with the town owing ${:.0}. They take over.", -self.money))
        } else if peak >= 400 && (pop as f32) < peak as f32 * 0.3 {
            Some(format!("Collapse: population fell to {pop} from a peak of {peak}."))
        } else if self.month >= founded + 120 && pop < 50 {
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
        for _ in 0..BOND_MONTHS {
            g.finance_month();
        }
        assert!(g.credit.bonds.is_empty(), "paid off in ten years");
        let mut g = Game::open(9);
        g.money = INSOLVENT_AT - 1.0;
        g.town.stats.pop = 500;
        g.finance_month();
        assert!(g.credit.notice_until.is_some());
        for _ in 0..GRACE_MONTHS {
            g.month += 1;
            g.finance_month();
        }
        assert!(g.credit.collapsed.as_deref().is_some_and(|r| r.starts_with("Insolvent")), "{:?}", g.credit.collapsed);
    }
}
