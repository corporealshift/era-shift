//! The town's books: what comes in and goes out each month, by line.
//!
//! Era Shift's main tension is keeping up with the times without going
//! broke, so the player needs to see where the money goes, where it's
//! heading, and what they can do about it.

use crate::*;

/// One month's accounts, by line. `income()` and `expenses()` total them.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Ledger {
    /// Property tax on homes.
    pub homes: f64,
    /// Property tax on mills, shops and farms.
    pub business: f64,
    /// Produce sold in town and shipped by rail.
    pub produce: f64,
    /// Streetcar fares.
    pub fares: f64,
    /// Steel works, rail yard, asylum, fair.
    pub enterprise: f64,
    /// Federal relief.
    pub grants: f64,
    /// Streets, bridges, decks and levees.
    pub streets: f64,
    /// Rail track, crossings and depots.
    pub railway: f64,
    /// Streetcar lines.
    pub tramways: f64,
    /// Police, fire, schools, the waterworks and the rest.
    pub services: f64,
    /// Lighting, sanitation, the town hall: per resident.
    pub municipal: f64,
    /// Bond repayments (interest and principal).
    #[serde(default)]
    pub bonds: f64,
    /// Interest the bank charges on an overdraft.
    #[serde(default)]
    pub overdraft: f64,
    /// Repair crews for streets and public buildings (see `wear`).
    #[serde(default)]
    pub repairs: f64,
}

impl Ledger {
    pub fn income(&self) -> f64 {
        self.homes + self.business + self.produce + self.fares + self.enterprise + self.grants
    }
    pub fn expenses(&self) -> f64 {
        self.streets + self.railway + self.tramways + self.services + self.repairs + self.municipal + self.bonds + self.overdraft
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
            ("Streets", -self.streets),
            ("Railway", -self.railway),
            ("Tramways", -self.tramways),
            ("Services", -self.services),
            ("Repairs", -self.repairs),
            ("Town hall", -self.municipal),
            ("Bond payments", -self.bonds),
            ("Overdraft interest", -self.overdraft),
        ]
        .into_iter()
        .filter(|(_, v)| v.abs() >= 0.5)
        .collect()
    }
}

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

/// Running the town: lighting, sanitation, the town hall, per resident.
pub const MUNICIPAL_PER_RESIDENT: f64 = 0.05;

/// A municipal bond: money now for the waterworks and the streets, paid
/// back with interest out of the rates over ten years. Towns of the day
/// built most of their public works this way.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Bond {
    /// Principal still owed.
    pub owed: f64,
    /// Monthly payment (interest and principal).
    pub payment: f64,
    /// Monthly interest rate.
    pub rate: f64,
    pub months_left: u32,
}

/// One issue of bonds.
pub const BOND_SIZE: f64 = 5_000.0;
pub const BOND_MONTHS: u32 = 120;
/// The town can owe at most this many months of its income in bonds
/// (but always at least `BOND_FLOOR`).
pub const CREDIT_MONTHS: f64 = 30.0;
pub const BOND_FLOOR: f64 = 10_000.0;
/// Interest on an overdraft, per month.
pub const OVERDRAFT_RATE: f64 = 0.01;
/// Months the creditors give a town that owes more than `INSOLVENT_AT`.
pub const GRACE_MONTHS: u32 = 12;
/// Owing this much ends the game at once.
pub const RUIN_AT: f64 = 3.0 * INSOLVENT_AT;
/// Service budget levels the council can set (share of full funding).
pub const SERVICE_BUDGETS: [f32; 3] = [0.5, 0.75, 1.0];
/// Share of the gap between the tax rate set and the rate felt that closes
/// each month: most of a change is felt within a year.
pub const TAX_FELT_RATE: f32 = 0.15;
/// Share of residents who move away each month for each point of felt tax
/// above the usual rate, and the share of newcomers lost (or won, below
/// it) per point.
pub const TAX_LEAVE_PER_PT: f32 = 0.0025;
pub const TAX_ARRIVALS_PER_PT: f32 = 0.05;

/// Yearly bond interest, by date: railway-age credit, cheaper money in the
/// 1910s and 1920s, dear money once the banks fail.
pub fn bond_rate(year_f: f32) -> f64 {
    if year_f >= CRASH_YEAR {
        0.065
    } else if year_f >= 1910.0 {
        0.045
    } else {
        0.05
    }
}

/// Services whose budget the council can cut.
pub fn budgeted(s: SKind) -> bool {
    matches!(s, SKind::Police | SKind::Fire | SKind::School | SKind::Hospital | SKind::College | SKind::Park)
}

/// How bad the books look, from all well to the creditors at the door.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Alarm {
    #[default]
    Fine,
    /// Losing money with less than two years left.
    Falling,
    /// Overdrawn.
    InTheRed,
    /// Owes more than `INSOLVENT_AT`: the creditors' notice is running.
    Notice,
}

impl World {
    /// What a tile costs to keep each month, by ledger line: streets,
    /// railway, tramways, services.
    pub fn tile_upkeep(&self, t: &Tile) -> [f64; 4] {
        let mut u = [0.0; 4];
        match t.kind {
            Kind::Road if t.freeway > 0 => u[0] += FREEWAY_UPKEEP,
            Kind::Road => u[0] += if t.wide { 1.5 } else { modern::ROAD_UPKEEP[t.paved.min(2) as usize] },
            Kind::Rail => u[1] += 1.0,
            Kind::Crossing => u[1] += 1.2,
            Kind::Depot => u[1] += 20.0,
            Kind::Parking => u[0] += 0.5,
            Kind::Empty | Kind::Verge if t.levee => u[0] += floods::LEVEE_UPKEEP,
            Kind::Service(s) => {
                // Modern equipment costs more to run.
                let full = if modern::modernises(s) { s.upkeep() * modern::TECH_UPKEEP[t.tech.min(modern::TOP_TECH) as usize] } else { s.upkeep() };
                u[3] += if budgeted(s) { full * self.service_budget as f64 } else { full };
                if s == SKind::Waterworks {
                    u[3] += water::WATER_UPKEEP_EXTRA[t.tech.min(2) as usize];
                }
            }
            _ => {}
        }
        if t.rail_deck.is_some() && t.kind.is_rail() {
            u[1] += floods::DECK_UPKEEP[t.deck_style.min(2) as usize];
        }
        if t.sewer && t.kind.is_road() {
            u[0] += sewers::SEWER_UPKEEP;
        }
        if t.deck.is_some() {
            u[0] += floods::DECK_UPKEEP[t.deck_style.min(2) as usize];
        }
        if t.streetcar && !self.franchise {
            u[2] += 1.5;
        }
        u
    }

    /// How much a plan would add to (or take off) the monthly upkeep.
    pub fn plan_upkeep(&self, ops: &[Op]) -> f64 {
        let mut changed: std::collections::BTreeMap<usize, Tile> = Default::default();
        for op in ops {
            if matches!(op, Op::Buy(_)) {
                continue;
            }
            let i = match *op {
                Op::Buy(_) => unreachable!(),
                Op::Demolish(i) | Op::Set(i, _) | Op::Streetcar(i) | Op::LiftTram(i) | Op::Widen(i) | Op::Bridge(i) | Op::Deck(i, _) | Op::Levee(i) | Op::Sewer(i) | Op::RailDeck(i, _) | Op::Modernise(i) | Op::Pave(i, _) | Op::Freeway(i, _) => i,
            };
            let t = changed.entry(i).or_insert_with(|| self.tiles[i].clone());
            match *op {
                Op::Demolish(_) => {}
                Op::Set(_, k) => {
                    t.kind = k;
                    if !k.is_road() {
                        (t.wide, t.streetcar, t.paved, t.deck, t.sewer) = (false, false, 0, None, false);
                    }
                    t.tech = if let Kind::Service(s) = k { self.tech_for(s) } else { 0 };
                }
                Op::Streetcar(_) => t.streetcar = true,
                Op::LiftTram(_) => t.streetcar = false,
                Op::Freeway(_, f) => t.freeway = f,
                Op::Widen(_) => {
                    t.wide = true;
                    t.paved = modern::ASPHALT;
                }
                Op::Bridge(_) => t.kind = Kind::Road,
                Op::Deck(_, h) => {
                    if !t.kind.is_road() {
                        t.kind = Kind::Road;
                    }
                    t.deck = Some(h);
                    t.deck_style = self.deck_style_now();
                }
                Op::Levee(_) => t.levee = true,
                Op::Sewer(_) => t.sewer = true,
                Op::RailDeck(_, h) => {
                    t.kind = match t.kind {
                        Kind::Road => Kind::Crossing,
                        Kind::Crossing => Kind::Crossing,
                        _ => Kind::Rail,
                    };
                    t.rail_deck = Some(h);
                }
                Op::Modernise(_) => {
                    if let Kind::Service(s) = t.kind {
                        t.tech = self.tech_for(s);
                    }
                }
                Op::Pave(_, to) => t.paved = to,
                Op::Buy(_) => {}
            }
        }
        changed
            .iter()
            .filter(|(i, _)| self.town_pays(**i))
            .map(|(&i, t)| self.tile_upkeep(t).iter().sum::<f64>() - self.tile_upkeep(&self.tiles[i]).iter().sum::<f64>())
            .sum()
    }

    /// This month's books (without paying them).
    pub fn ledger(&self) -> Ledger {
        let wages = 0.4 + 0.6 * self.economy() as f64;
        let rate = (self.tax_pct() / BASE_TAX_PCT) as f64 * self.prosperity() as f64;
        let mut l = Ledger { produce: self.food_income, ..Ledger::default() };
        for (i, t) in self.tiles.iter().enumerate() {
            if let Some(b) = &t.building {
                match b.kind.zone() {
                    Zone::Res => {
                        let class = if b.villa() {
                            merge::WEALTH_TAX
                        } else if b.suburb {
                            density::SUBURB_TAX
                        } else {
                            1.0
                        };
                        l.homes += b.occ as f64 * 0.24 * (0.5 + t.desir as f64) * (0.9 + 0.1 * b.level as f64) * wages * rate * class
                    }
                    _ => l.business += b.occ as f64 * 0.15 * (0.9 + 0.1 * b.level as f64) * rate,
                }
            }
            if !self.franchise {
                l.fares += t.riders as f64 * 0.01; // per rider per tile
            }
            if let Kind::Service(sk) = t.kind {
                l.enterprise += sk.income(t.staff, self.fair_until.is_some());
                l.enterprise += match sk {
                    SKind::Mall => t.staff as f64 * malls::MALL_LEASE * self.mall_pull() as f64,
                    SKind::TownCentre => t.staff as f64 * malls::CENTRE_LEASE,
                    _ => 0.0,
                };
            }
            // The county keeps up its roads and the railway beyond the town.
            if !self.town_pays(i) {
                continue;
            }
            l.repairs += self.tile_wear(t).2;
            let [streets, railway, tram, services] = self.tile_upkeep(t);
            l.streets += streets;
            l.railway += railway;
            l.tramways += tram;
            l.services += services;
        }
        if self.relief_until.is_some_and(|m| self.month < m) {
            l.grants += RELIEF_GRANT;
        }
        l.grants += self.farm_aid();
        l.municipal = MUNICIPAL_PER_RESIDENT * self.population() as f64;
        l.bonds = self.bonds.iter().map(|b| b.payment).sum();
        l.overdraft = (-self.money).max(0.0) * OVERDRAFT_RATE;
        l
    }

    // ---------------------------------------------------------------- levers

    /// Share of full effect the services get at the current budget.
    pub fn service_eff(&self) -> f32 {
        self.service_budget.clamp(0.0, 1.0).powf(0.7)
    }

    /// Cut (-1) or restore (+1) the service budget a step.
    pub fn adjust_service_budget(&mut self, dir: i32) {
        let k = SERVICE_BUDGETS.iter().position(|&b| b >= self.service_budget - 0.01).unwrap_or(SERVICE_BUDGETS.len() - 1);
        let k = (k as i32 + dir).clamp(0, SERVICE_BUDGETS.len() as i32 - 1) as usize;
        if SERVICE_BUDGETS[k] != self.service_budget {
            self.service_budget = SERVICE_BUDGETS[k];
            let msg = if self.service_budget < 1.0 {
                format!(
                    "Council cuts the police, fire, school, hospital and street repair budgets to {:.0}%: fewer patrols, shorter hours, bigger classes, and potholes left for later.",
                    self.service_budget * 100.0
                )
            } else {
                "Council restores full budgets for the town's services.".to_string()
            };
            self.say(&msg);
        }
    }

    /// How much richer people are than in the rail era: property values and
    /// incomes rise after the war (1.5 by 1970, 1.8 by 2000, about 2 by 2020),
    /// and with them the tax base. Running costs rise too (see
    /// `modern::TECH_UPKEEP`).
    pub fn prosperity(&self) -> f32 {
        let y = self.year_f();
        let p = POSTWAR_YEAR as f32;
        if y < p {
            1.0
        } else if y < 1970.0 {
            1.0 + 0.02 * (y - p)
        } else if y < 2000.0 {
            1.5 + 0.01 * (y - 1970.0)
        } else {
            (1.8 + 0.0075 * (y - 2000.0)).min(2.0)
        }
    }

    /// Share of residents who leave each month over the tax rate.
    pub fn tax_leave(&self) -> f32 {
        (self.tax_felt() - BASE_TAX_PCT).max(0.0) * TAX_LEAVE_PER_PT
    }

    /// Newcomers relative to a town at the usual rate (less above it, more below).
    pub fn tax_draw(&self) -> f32 {
        (1.0 - (self.tax_felt() - BASE_TAX_PCT) * TAX_ARRIVALS_PER_PT).clamp(0.5, 1.25)
    }

    /// The tax rate residents feel: it follows the rate set over about a year.
    pub fn tax_felt(&self) -> f32 {
        self.tax_felt.clamp(MIN_TAX_PCT, MAX_TAX_PCT)
    }

    /// Principal owed on bonds.
    pub fn debt(&self) -> f64 {
        self.bonds.iter().map(|b| b.owed).sum()
    }

    /// The most the town can owe on bonds: a few years of its income.
    pub fn credit_limit(&self) -> f64 {
        (self.ledger.income() * CREDIT_MONTHS).max(BOND_FLOOR)
    }

    /// Why bonds can't be issued now, if they can't.
    pub fn bond_refused(&self) -> Option<String> {
        if self.collapsed.is_some() {
            return Some("The town is in the creditors' hands".into());
        }
        if self.debt() + BOND_SIZE > self.credit_limit() + 1.0 {
            return Some(format!(
                "No buyers: the town already owes ${:.0} on bonds against ${:.0} a month of income",
                self.debt(),
                self.ledger.income()
            ));
        }
        None
    }

    /// The monthly payment on a new issue of bonds.
    pub fn bond_payment(&self) -> f64 {
        let r = bond_rate(self.year_f()) / 12.0;
        BOND_SIZE * r / (1.0 - (1.0 + r).powi(-(BOND_MONTHS as i32)))
    }

    /// Sell an issue of municipal bonds. Returns a message for the player.
    pub fn issue_bond(&mut self) -> String {
        if let Some(why) = self.bond_refused() {
            return why;
        }
        let r = bond_rate(self.year_f());
        let payment = self.bond_payment();
        self.bonds.push(Bond { owed: BOND_SIZE, payment, rate: r / 12.0, months_left: BOND_MONTHS });
        self.money += BOND_SIZE;
        let msg = format!(
            "The town sells ${BOND_SIZE:.0} of bonds at {:.1}%: ${payment:.0} a month for {} years. Owed on bonds: ${:.0}.",
            r * 100.0,
            BOND_MONTHS / 12,
            self.debt()
        );
        self.say(&msg);
        msg
    }

    /// Pay off the bond with the most left on it, if the money is there.
    pub fn repay_bond(&mut self) -> String {
        let Some(k) = (0..self.bonds.len()).max_by(|&a, &b| self.bonds[a].owed.total_cmp(&self.bonds[b].owed)) else {
            return "The town owes nothing on bonds".into();
        };
        let owed = self.bonds[k].owed;
        if self.money < owed {
            return format!("Paying off a bond takes ${owed:.0}");
        }
        self.money -= owed;
        self.bonds.remove(k);
        let msg = format!("Bond paid off early: ${owed:.0}. Owed on bonds: ${:.0}.", self.debt());
        self.say(&msg);
        msg
    }

    // ---------------------------------------------------------------- outlook

    /// The average monthly change in the town's money over recent months
    /// (up to six).
    pub fn trend(&self) -> f64 {
        let n = self.net_history.len().min(6);
        if n == 0 {
            return self.stats.income - self.stats.expenses;
        }
        self.net_history.iter().rev().take(n).sum::<f64>() / n as f64
    }

    /// Months until the money runs out at the current trend (None while
    /// it isn't falling, or is already gone).
    pub fn months_to_broke(&self) -> Option<f64> {
        let t = self.trend();
        (t < -0.5 && self.money > 0.0).then(|| self.money / -t)
    }

    /// Months until the town owes more than the creditors allow, at the
    /// current trend.
    pub fn months_to_notice(&self) -> Option<f64> {
        let t = self.trend();
        (t < -0.5 && self.money > INSOLVENT_AT).then(|| (self.money - INSOLVENT_AT) / -t)
    }

    /// Months left on the creditors' notice, while it runs.
    pub fn notice_left(&self) -> Option<u32> {
        self.notice_until.map(|m| m.saturating_sub(self.month))
    }

    /// How bad the books look.
    pub fn alarm(&self) -> Alarm {
        if self.notice_until.is_some() {
            Alarm::Notice
        } else if self.money < 0.0 {
            Alarm::InTheRed
        } else if self.months_to_broke().is_some_and(|m| m < 24.0) {
            Alarm::Falling
        } else {
            Alarm::Fine
        }
    }

    /// Monthly: tax mood, bond payments, the outlook, and warnings as it
    /// gets worse. Runs after `budget`.
    pub(crate) fn finance_month(&mut self) {
        // People get used to (or fed up with) a new rate over about a year.
        let gap = self.tax_pct() - self.tax_felt;
        self.tax_felt = if gap.abs() < 0.05 { self.tax_pct() } else { self.tax_felt + gap * TAX_FELT_RATE };
        // Bonds: each payment is interest on what's owed, the rest principal.
        for b in self.bonds.iter_mut() {
            let interest = b.owed * b.rate;
            b.owed = (b.owed - (b.payment - interest)).max(0.0);
            b.months_left = b.months_left.saturating_sub(1);
        }
        let paid = self.bonds.iter().filter(|b| b.months_left == 0).count();
        self.bonds.retain(|b| b.months_left > 0);
        if paid > 0 {
            self.say("A bond issue is paid off.");
        }
        self.net_history.push(self.stats.income - self.stats.expenses);
        if self.net_history.len() > 12 {
            self.net_history.remove(0);
        }
        // The creditors' notice: owe too much and the clock starts.
        if self.money < INSOLVENT_AT && self.notice_until.is_none() {
            self.notice_until = Some(self.month + GRACE_MONTHS);
            let msg = format!(
                "CREDITORS' NOTICE: the town owes ${:.0}. Get the balance back above -${:.0} by {} or the creditors take over the town. Raise taxes, cut service budgets, sell bonds, bulldoze what costs more than it brings in.",
                -self.money,
                -INSOLVENT_AT,
                self.month_name(self.month + GRACE_MONTHS)
            );
            self.say(&msg);
        } else if self.money >= INSOLVENT_AT && self.notice_until.is_some() {
            self.notice_until = None;
            self.say("The creditors withdraw their notice. The town is still in the red: keep at it.");
        } else if self.notice_left() == Some(3) {
            self.say("Three months left on the creditors' notice.");
        }
        let alarm = self.alarm();
        if alarm > self.alarm_said {
            match alarm {
                Alarm::Falling => {
                    let m = self.months_to_broke().unwrap_or(0.0);
                    let msg = format!(
                        "The treasurer warns: the town is losing ${:.0} a month. At this rate the money runs out in about {:.0} months.",
                        -self.trend(),
                        m.ceil()
                    );
                    self.say(&msg);
                }
                Alarm::InTheRed => self.say(&format!(
                    "The town is overdrawn. The bank charges {:.0}% a month on what's owed; at -${:.0} the creditors step in.",
                    OVERDRAFT_RATE * 100.0,
                    -INSOLVENT_AT
                )),
                _ => {}
            }
        }
        // Re-arm the warnings once things improve.
        if alarm < self.alarm_said && (alarm == Alarm::Fine || self.trend() > 0.0) {
            self.alarm_said = alarm;
        } else {
            self.alarm_said = self.alarm_said.max(alarm);
        }
    }

    /// Where the money is heading, for the top bar: ", broke in 14 mo".
    pub fn money_outlook(&self) -> String {
        if let Some(m) = self.notice_left() {
            format!(", CREDITORS TAKE OVER IN {m} MONTHS")
        } else if self.money < 0.0 {
            match self.months_to_notice() {
                Some(m) => format!(", overdrawn: creditors in {:.0} mo", m.ceil()),
                None => ", overdrawn".into(),
            }
        } else if let Some(m) = self.months_to_broke().filter(|&m| m < 60.0) {
            format!(", broke in {:.0} mo", m.ceil())
        } else {
            String::new()
        }
    }

    /// "March 1892" for a month count.
    pub fn month_name(&self, month: u32) -> String {
        const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        format!("{} {}", M[(month % 12) as usize], START_YEAR + (month / 12) as i32)
    }

    pub(crate) fn budget(&mut self, st: &mut Stats) {
        let l = self.ledger();
        let (inc, exp) = (l.income(), l.expenses());
        self.money += inc - exp;
        st.income = inc;
        st.expenses = exp;
        st.service_upkeep = l.services - self.water_upkeep_extra();
        self.ledger = l;
    }
}
