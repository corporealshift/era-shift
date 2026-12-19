//! Electric power, run by the town as it runs its water: a plant powers
//! the buildings it reaches along the roads (the lines run beside every
//! road; nothing to lay), as far as the era's lines carry. Plants that
//! reach the same buildings are one grid and share its load; when the
//! town draws more than its plants make, every building on that grid
//! browns out alike. Each era offers its own kinds of plant, a choice
//! rather than an upgrade: coal (1895), hydro by a river (1910), oil
//! (1950), nuclear (1970), gas turbines (1985), wind and solar (2000).
//! Nothing needs power before 1900; from then homes and shops without it
//! lose their appeal, and mills by the 1920s. The town sells the power:
//! a plant sized to its town pays its way, an oversized one doesn't. An
//! electric company may offer to build and run a coal plant itself (an
//! offer, like the streetcar franchise), keeping the rates.

use crate::game::Game;
use crate::geom::*;
use crate::plots::Zone;
use crate::route::{Graph, Search, Spot, WALK};
use crate::services::{Service, Site};

/// One kind of plant.
#[derive(Clone, Copy, Debug)]
pub struct PlantKind {
    pub name: &'static str,
    /// For the toolbar's hover and the news.
    pub short: &'static str,
    /// The year it can first be built.
    pub year: i32,
    /// To build, in 1885 dollars (the price index applies).
    pub cost: f64,
    /// A month's upkeep, whatever it makes, and its fuel for each unit of
    /// power it makes.
    pub fixed: f64,
    pub fuel: f64,
    /// Power it makes, fully staffed (in the units buildings draw:
    /// `load`).
    pub capacity: f32,
    pub staff: u16,
    /// Its smoke, as a mill's (0: none).
    pub smoke: f32,
}

pub const COAL: u8 = 0;
pub const HYDRO: u8 = 1;
pub const OIL: u8 = 2;
pub const NUCLEAR: u8 = 3;
pub const GAS: u8 = 4;
pub const WIND: u8 = 5;

pub const PLANTS: [PlantKind; 6] = [
    PlantKind { name: "Coal-fired power station", short: "Coal", year: 1895, cost: 1800.0, fixed: 14.0, fuel: 0.012, capacity: 2500.0, staff: 18, smoke: 0.45 },
    PlantKind { name: "Hydroelectric plant", short: "Hydro", year: 1910, cost: 3000.0, fixed: 18.0, fuel: 0.0, capacity: 3500.0, staff: 6, smoke: 0.0 },
    PlantKind { name: "Oil-fired power station", short: "Oil", year: 1950, cost: 3500.0, fixed: 28.0, fuel: 0.015, capacity: 7000.0, staff: 20, smoke: 0.35 },
    PlantKind { name: "Nuclear power station", short: "Nuclear", year: 1970, cost: 9000.0, fixed: 110.0, fuel: 0.004, capacity: 20000.0, staff: 45, smoke: 0.0 },
    PlantKind { name: "Gas turbine plant", short: "Gas", year: 1985, cost: 3500.0, fixed: 22.0, fuel: 0.012, capacity: 7000.0, staff: 8, smoke: 0.1 },
    PlantKind { name: "Wind and solar farm", short: "Wind and solar", year: 2000, cost: 4000.0, fixed: 18.0, fuel: 0.0, capacity: 3500.0, staff: 3, smoke: 0.0 },
];

/// What the town charges a month for each unit of power a building draws.
pub const POWER_RATE: f64 = 0.05;
/// The first plants.
pub const POWER_YEAR: i32 = 1895;
/// From when homes and shops want power, and over how many years it comes
/// to matter fully; mills five years behind them.
pub const POWER_MATTERS: f32 = 1900.0;
pub const POWER_RAMP: f32 = 15.0;
pub const MILLS_LATER: f32 = 5.0;
/// What going without costs a home or shop's appeal, and a mill's.
pub const UNPOWERED_DESIR: f32 = 0.35;
pub const UNPOWERED_DESIR_MILL: f32 = 0.40;
/// When the town's lines go underground (the art stops drawing poles).
pub const LINES_BURIED: i32 = 1970;
/// Buying the electric company's plant costs this share of a new one.
pub const BUYOUT_SHARE: f64 = 0.6;
/// How far a plant's smoke reaches.
pub const SMOKE_REACH: f32 = 5.0;

/// How much power a building draws for each person in it, as the
/// household's lights, then its wiring and appliances, then air
/// conditioning and electronics, come.
pub fn power_use(yf: f32) -> f32 {
    const AT: [(f32, f32); 7] = [(1895.0, 0.25), (1920.0, 0.6), (1940.0, 0.9), (1960.0, 1.4), (1980.0, 2.0), (2000.0, 2.4), (2020.0, 2.5)];
    piecewise(&AT, yf)
}

/// How far along the roads the era's lines carry power from a plant (world units).
/// Sized for regional towns so smoky plants can be built well clear of housing.
pub fn power_reach(yf: f32) -> f32 {
    const AT: [(f32, f32); 5] = [(1895.0, 90.0), (1910.0, 130.0), (1925.0, 190.0), (1945.0, 300.0), (1970.0, 480.0)];
    piecewise(&AT, yf)
}

/// How far a plant of kind `tech` carries power along roads in year `yf`.
pub fn plant_reach(yf: f32, tech: u8) -> f32 {
    let mult = match tech {
        HYDRO => 2.0,
        NUCLEAR => 1.5,
        _ => 1.0,
    };
    power_reach(yf) * mult
}

fn piecewise(at: &[(f32, f32)], x: f32) -> f32 {
    if x <= at[0].0 {
        return at[0].1;
    }
    for w in at.windows(2) {
        if x <= w[1].0 {
            return w[0].1 + (w[1].1 - w[0].1) * (x - w[0].0) / (w[1].0 - w[0].0);
        }
    }
    at[at.len() - 1].1
}

/// What a building draws for each person in it (before `power_use`).
pub fn draw_of(zone: Zone) -> f32 {
    match zone {
        Zone::Res => 1.0,
        Zone::Com => 0.8,
        Zone::Ind => 1.5,
        Zone::Farm => 0.0,
    }
}

/// The week's grid, kept with the save (for the reports and the plant's
/// panel): what was drawn, what the plants could make, what they did
/// make, each plant's output (by service index), the money, and the last
/// year brownouts were reported.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PowerBook {
    pub load: f32,
    pub capacity: f32,
    pub served: f32,
    pub out: Vec<f32>,
    pub sales: f64,
    pub costs: f64,
    pub warned: i32,
    /// The last year a town plant short of staff was reported.
    pub short_warned: i32,
}

/// Below this share of its staff a town plant is reported short.
pub const SHORT_STAFFED: f32 = 0.75;

/// Why a town plant makes little power: its jobs go unfilled.
fn short_of_staff(s: &Site) -> String {
    let kind = PLANTS[s.tech.min(WIND) as usize];
    format!(
        "Short of staff: the {} has {} of the {} workers it needs. No one out of work lives within a commute of it; build homes near it, or streets or a line that bring workers in.",
        kind.name.to_lowercase(),
        s.staff,
        s.staff_needed()
    )
}

impl Site {
    /// What it cost to build, in 1885 dollars (a power plant by its kind).
    pub fn cost(&self) -> f64 {
        if self.kind == Service::Power { PLANTS[self.tech.min(WIND) as usize].cost } else { self.kind.cost() * self.room() as f64 }
    }
    /// Staff it needs (a power plant by its kind).
    pub fn staff_needed(&self) -> u16 {
        match self.kind {
            Service::Power => PLANTS[self.tech.min(WIND) as usize].staff,
            Service::College => crate::services::COLLEGE_STAFF[self.tech.min(crate::modern::TOP_TECH) as usize],
            // (A park over an area has its keeper however small.)
            k if crate::parks::is_area(k) => (self.kind.staff() as f32 * self.room()).round().max(1.0) as u16,
            _ => (self.kind.staff() as f32 * self.room()) as u16,
        }
    }
    /// Who works it: its staff from the town, and for the electric
    /// company's plant the crew it brings in for the jobs no one in the
    /// town takes (Kyle: "the company plant should bring its own staff if
    /// no locals take the jobs"). The crew stays on if the town buys it.
    pub fn crew(&self) -> u16 {
        if self.kind == Service::Power && (self.private || self.crew_kept) { self.staff.max(self.staff_needed()) } else { self.staff }
    }
    /// How fully it's worked (0..1).
    pub fn staffing(&self) -> f32 {
        (self.crew() as f32 / self.staff_needed().max(1) as f32).min(1.0)
    }
}

impl Game {
    /// The kinds of plant the town can build this year.
    pub fn plant_kinds(&self) -> Vec<u8> {
        (0..PLANTS.len() as u8).filter(|&k| self.year() >= PLANTS[k as usize].year).collect()
    }

    /// The plant the Power tool offers first: the era's newest that burns
    /// fuel or catches the wind (hydro wants a river, nuclear a fortune).
    pub fn plant_now(&self) -> u8 {
        self.plant_kinds().into_iter().filter(|&k| k != HYDRO && k != NUCLEAR).max().unwrap_or(COAL)
    }

    /// How much going without power matters to a plot of this zone now
    /// (0..1).
    pub fn power_matters(&self, zone: Zone) -> f32 {
        let from = self.town.power_from.max(POWER_MATTERS) + if zone == Zone::Ind { MILLS_LATER } else { 0.0 };
        match zone {
            Zone::Farm => 0.0,
            _ => ((self.year_f() - from) / POWER_RAMP).clamp(0.0, 1.0),
        }
    }

    /// Build a power plant of the given kind fronting the road nearest p.
    pub fn build_plant(&mut self, kind: u8, p: P) -> Result<f64, String> {
        let (site, cost) = crate::services::place_as(self, Service::Power, kind, p)?;
        self.money -= cost;
        self.put_site(site);
        Ok(cost)
    }

    /// Put a site down: empty plots under it give way, a hydro plant (as a
    /// port) gets its flat ground out to the water, and an airport, a
    /// fairground, a stadium or a drive-in is levelled.
    pub(crate) fn put_site(&mut self, site: Site) {
        self.lay_site(&site);
        self.services.push(site);
        self.refresh_plots();
    }

    /// The ground and plots under a site as it's put down (`put_site`), or
    /// as it's expanded where it stands (`Game::expand`).
    pub(crate) fn lay_site(&mut self, site: &Site) {
        self.plots.retain(|pl| pl.building.is_some() || crate::plots::shared(&pl.poly, &site.corners) <= 0.05);
        // Built plots whose yards it takes are cut back clear of it.
        for pl in self.plots.iter_mut() {
            if crate::plots::shared(&pl.poly, &site.corners) > 0.05
                && let Some(cut) = crate::plots::cut_clear(pl, &site.corners)
            {
                pl.poly = cut;
            }
        }
        if matches!(site.kind, Service::Port | Service::Lighthouse) || (site.kind == Service::Power && site.tech == HYDRO) {
            self.lay_quay(site);
        }
        // Fields laid flat: runways, a fair's racetrack and midway, a
        // stadium's pitch, a drive-in's rows (Kyle: "the fair grounds need
        // to level the terrain when they get placed so that they make
        // sense").
        if matches!(site.kind, Service::Airport | Service::Airfield) {
            self.lay_field(site);
        }
        if crate::civic::graded(site.kind) {
            self.lay_pad(site);
        } else if !matches!(
            site.kind,
            Service::Port | Service::Lighthouse | Service::Airport | Service::Airfield | Service::Park | Service::HistoricDistrict
        ) && !(site.kind == Service::Power && site.tech == HYDRO)
            // (A park or playground lies over the land as it is.)
            && !(crate::parks::is_area(site.kind) && !crate::parks::levelled(site.kind))
        {
            self.lay_terrace(site);
        }
        if site.kind == Service::Airport {
            self.town.air_grant = false;
        }
    }

    /// Buying the electric company's plant k: what it costs, or why not.
    pub fn plan_buyout(&self, k: usize) -> Result<f64, String> {
        let s = self.services.get(k).ok_or("No plant there")?;
        if s.kind != Service::Power || !s.private {
            return Err("The town already owns it".into());
        }
        let cost = (s.cost() * BUYOUT_SHARE * crate::net::price_index(self.year())).round();
        if cost > self.money {
            return Err(format!("Not enough money (${cost:.0} needed)"));
        }
        Ok(cost)
    }

    pub fn buy_out(&mut self, k: usize) -> Result<f64, String> {
        let cost = self.plan_buyout(k)?;
        self.money -= cost;
        self.services[k].private = false;
        self.services[k].crew_kept = true;
        Ok(cost)
    }

    /// Which buildings each plant reaches, the grids they make, and how
    /// well each building is powered; the week's sales and costs.
    pub(crate) fn compute_power(&mut self, spots: &[Option<Spot>], site_spots: &[Option<Spot>]) {
        for p in self.plots.iter_mut() {
            p.st.power = 0.0;
        }
        let n = self.services.len();
        let mut book = PowerBook { out: vec![0.0; n], warned: self.power.warned, ..Default::default() };
        let plants: Vec<usize> = (0..n).filter(|&k| self.services[k].kind == Service::Power).collect();
        if plants.is_empty() {
            self.power = book;
            return;
        }
        let yf = self.year_f();
        let used = power_use(yf);
        let mut g = Graph::new(&self.net, 1.0, false);
        // Power lines follow every road by exact length (including expressways).
        for (s, seg) in self.net.segs.iter().enumerate() {
            if seg.way.is_road() {
                g.cost[s][WALK] = g.len[s];
            }
        }
        // Each plant's buildings; a building goes to the first plant that
        // reaches it, and plants that share one are one grid.
        let mut first = vec![usize::MAX; self.plots.len()];
        let mut parent: Vec<usize> = (0..plants.len()).collect();
        fn find(p: &mut [usize], i: usize) -> usize {
            let mut r = i;
            while p[r] != r {
                r = p[r];
            }
            p[i] = r;
            r
        }
        let made: Vec<f32> = plants
            .iter()
            .map(|&w| {
                let site = &self.services[w];
                PLANTS[site.tech.min(WIND) as usize].capacity * site.staffing() * (1.0 - crate::wear::WORN_SERVICE * site.wear)
            })
            .collect();
        let reached = crate::par::map(plants.len(), 2, |i| {
            let w = plants[i];
            let site = &self.services[w];
            let mut lots = Vec::new();
            let Some(sp) = site_spots[w] else { return lots };
            let reach = plant_reach(yf, site.tech);
            let mut seeds = Vec::new();
            crate::route::seeds_from(&g, sp, &[WALK], &mut seeds);
            let s = Search::run(&g, &seeds, reach);
            // Empty plots too: what goes up there will have power waiting.
            for (k, ps) in spots.iter().enumerate() {
                let Some(ps) = *ps else { continue };
                let mut d = s.to_spot(&g, ps, WALK).0;
                if ps.seg == sp.seg {
                    d = d.min((ps.f - sp.f).abs() * g.cost[sp.seg][WALK]);
                }
                if d <= reach {
                    lots.push(k);
                }
            }
            lots
        });
        for (i, lots) in reached.into_iter().enumerate() {
            for k in lots {
                if first[k] == usize::MAX {
                    first[k] = i;
                } else {
                    let (a, b) = (find(&mut parent, first[k]), find(&mut parent, i));
                    parent[a] = b;
                }
            }
        }
        let roots: Vec<usize> = (0..plants.len()).map(|i| find(&mut parent, i)).collect();
        for r in 0..plants.len() {
            let members: Vec<usize> = (0..plants.len()).filter(|&i| roots[i] == r).collect();
            if members.is_empty() {
                continue;
            }
            let lots: Vec<usize> = (0..self.plots.len()).filter(|&k| first[k] != usize::MAX && roots[first[k]] == r).collect();
            let cap: f32 = members.iter().map(|&i| made[i]).sum();
            let load: f32 = lots.iter().filter_map(|&k| self.plots[k].building).map(|b| b.occ as f32 * draw_of(b.zone()) * used).sum();
            let eff = if load <= 0.0 { (cap > 0.0) as u8 as f32 } else { (cap / load).min(1.0) };
            for &k in &lots {
                self.plots[k].st.power = eff;
            }
            // The town runs its own plants first and buys only the rest
            // from the electric company.
            let served = load.min(cap);
            let own: f32 = members.iter().filter(|&&i| !self.services[plants[i]].private).map(|&i| made[i]).sum();
            let (from_own, from_company) = (served.min(own), (served - own).max(0.0));
            for &i in &members {
                let (part, of) = if self.services[plants[i]].private { (from_company, cap - own) } else { (from_own, own) };
                if of > 0.0 {
                    book.out[plants[i]] = part * made[i] / of;
                }
            }
            book.load += load;
            book.capacity += cap;
            book.served += served;
        }
        // The town's own plants sell what they make and burn their fuel;
        // the company's keep their rates and pay their own way.
        let idx = crate::era::prosperity(self.year_f()) as f64;
        let works_scale = 0.5 + 0.5 * self.dept_budget(crate::finance::Dept::Works) as f64;
        for &w in &plants {
            let s = &self.services[w];
            if s.private {
                continue;
            }
            let kind = PLANTS[s.tech.min(WIND) as usize];
            let out = book.out[w] as f64;
            book.sales += POWER_RATE * idx * out;
            book.costs += kind.fixed * (0.65 + 0.35 * idx) * works_scale + kind.fuel * out;
        }
        self.power = book;
    }

    /// Work out the grid now, without a week passing (for a picture, or
    /// a test).
    pub fn refresh_power(&mut self) {
        let reach = self.reachable();
        let spots: Vec<Option<Spot>> = self.plots.iter().map(|p| crate::route::spot_near(&self.net, lerp(p.front[0], p.front[1], 0.5), 1.6).filter(|sp| reach[sp.seg])).collect();
        let site_spots: Vec<Option<Spot>> = self.services.iter().map(|s| crate::route::spot_near(&self.net, lerp(s.corners[0], s.corners[1], 0.5), 1.6).filter(|sp| reach[sp.seg])).collect();
        self.compute_power(&spots, &site_spots);
    }

    /// Plants' smoke: (where, how strong), for the pollution sums.
    pub fn plant_smoke(&self) -> Vec<(P, f32)> {
        self.services
            .iter()
            .filter(|s| s.kind == Service::Power && s.crew() > 0)
            .map(|s| (s.centre(), PLANTS[s.tech.min(WIND) as usize].smoke * (0.4 + 0.6 * s.staffing())))
            .filter(|s| s.1 > 0.0)
            .collect()
    }

    /// Weekly news: power coming, mattering, new kinds of plant, lines
    /// going underground, brownouts.
    pub(crate) fn power_week(&mut self) {
        let y = self.year();
        let have = self.services.iter().any(|s| s.kind == Service::Power);
        if self.new_year() {
            if y == POWER_YEAR {
                self.say("1895: Electric power. A coal-fired power station (E) lights the buildings its lines reach and pays its way in rates. Within a few years a house without electric light will seem old-fashioned.");
            }
            if y == POWER_MATTERS as i32 && !have {
                self.say("1900: Homes and shops without electric power start to lose their appeal, and mills will by the 1910s. Build a power plant (E).");
            }
            for (k, p) in PLANTS.iter().enumerate().skip(1) {
                if y == p.year {
                    let what = match k as u8 {
                        HYDRO => "beside a river: no fuel and no smoke, and its lines carry twice as far",
                        OIL => "three times a coal plant's power, with less smoke",
                        NUCLEAR => "ten times a coal plant's power and no smoke, at a great price",
                        GAS => "cheap to build and clean, with a small crew",
                        _ => "no fuel and no smoke",
                    };
                    self.say(&format!("{y}: {} can be built ({what}). Press E again with the Power tool to choose.", p.name));
                }
            }
            if y == LINES_BURIED && have {
                self.say("1970: The town's power lines go underground; the poles come down from the streets.");
            }
        }
        let b = &self.power;
        if b.capacity > 0.0 && b.load > 1.02 * b.capacity && b.warned != y {
            let msg = format!("Brownouts: the town draws {:.0} units of power and its plants make {:.0}. Build another power plant (E).", b.load, b.capacity);
            self.power.warned = y;
            self.say(&msg);
        }
        // A town plant short of staff, once a year: say why its power is low.
        if self.power.short_warned != y
            && let Some(s) = self.services.iter().find(|s| s.kind == Service::Power && !s.private && s.staffing() < SHORT_STAFFED)
        {
            let msg = format!("{} The plant makes only as much power as it has staff.", short_of_staff(s));
            self.power.short_warned = y;
            self.say(&msg);
        }
    }

    /// Share of buildings' people with power (0..1), weighted by what
    /// they draw.
    pub fn power_share(&self) -> f32 {
        let (mut on, mut all) = (0.0f32, 0.0f32);
        for p in &self.plots {
            if let Some(b) = p.building {
                let w = b.occ as f32 * draw_of(b.zone());
                all += w;
                on += w * p.st.power.min(1.0);
            }
        }
        if all > 0.0 { on / all } else { 0.0 }
    }

    /// What the town makes or loses on its power a week.
    pub fn power_net(&self) -> f64 {
        self.power.sales - self.power.costs
    }

    /// The plant's line for its panel.
    pub fn plant_info(&self, k: usize) -> String {
        let s = &self.services[k];
        let kind = PLANTS[s.tech.min(WIND) as usize];
        let out = self.power.out.get(k).copied().unwrap_or(0.0);
        let reach = plant_reach(self.year_f(), s.tech);
        let mut t = if (s.private || s.crew_kept) && s.staff < s.staff_needed() {
            let by = if s.private { "brought in by the company" } else { "the company's crew, kept on" };
            format!("{}: {} of its {} staff from the town and the rest {by}, making {:.0} of {:.0} (lines reach {:.0}u)", kind.name, s.staff, s.staff_needed(), out, kind.capacity, reach)
        } else {
            format!("{}: {}/{} staff, making {:.0} of {:.0} (lines reach {:.0}u)", kind.name, s.staff, s.staff_needed(), out, kind.capacity, reach)
        };
        if s.private {
            match self.plan_buyout(k) {
                Ok(c) => t += &format!("; the electric company's (it keeps the rates): click with the Power tool to buy it out for ${c:.0}"),
                Err(_) => t += &format!("; the electric company's (it keeps the rates): buying it out costs ${:.0}", (s.cost() * BUYOUT_SHARE * crate::net::price_index(self.year())).round()),
            }
        } else {
            let idx = crate::era::prosperity(self.year_f()) as f64;
            let net = crate::calendar::weekly(POWER_RATE * idx * out as f64 - kind.fixed * (0.65 + 0.35 * idx) - kind.fuel * out as f64);
            t += &format!("; ${:+.0} a month", crate::calendar::a_month(net));
        }
        if !s.private && s.staffing() < SHORT_STAFFED {
            t += &format!("\n{}", short_of_staff(s));
        }
        if self.power.load > 1.02 * self.power.capacity {
            t += &format!("\nThe town wants {:.0} and its plants make {:.0}: brownouts, until another plant is built", self.power.load, self.power.capacity);
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Way;
    use crate::plots::{BKind, Building};

    /// A town on one long street: homes all along it, staffed plants
    /// where asked.
    fn street(year: i32) -> (Game, P) {
        let mut g = Game::open(9);
        g.money = 1e7;
        g.year_set(year);
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 30.0, y]), Way::Street, false);
        for p in g.plots.iter_mut() {
            p.zone = Some(Zone::Res);
            let mut b = Building::new(BKind::Cottage, 0);
            b.occ = 10;
            p.building = Some(b);
        }
        (g, [x, y])
    }

    /// A plant of this kind beside the street at p, clearing the houses
    /// in its way.
    fn plant(g: &mut Game, kind: u8, p: P) -> Result<f64, String> {
        for pl in g.plots.iter_mut() {
            if dist(pl.centre, p) < 2.5 {
                pl.building = None;
            }
        }
        g.build_plant(kind, p)
    }

    fn staff_all(g: &mut Game) {
        for s in g.services.iter_mut() {
            s.staff = s.staff_needed();
        }
    }

    fn tick(g: &mut Game) {
        g.refresh_power();
    }

    /// A street along a river's bank, a site's depth from the water: where
    /// a hydro plant goes beside it (and the street's two ends).
    pub(crate) fn river_street(g: &mut Game) -> Option<(P, P, P)> {
        let rivers = g.map.water.rivers.clone();
        for rv in &rivers {
            let n = rv.line.len();
            for i in (n / 4..3 * n / 4).step_by(2) {
                let (a, b) = (rv.line[i], rv.line[i + 1]);
                let d = norm(sub(b, a));
                for side in [1.0f32, -1.0] {
                    let off = mul(left(d), side * (rv.width * 0.5 + 2.3));
                    let m = add(lerp(a, b, 0.5), off);
                    let (e0, e1) = (sub(m, mul(d, 3.5)), add(m, mul(d, 3.5)));
                    let dry = |p: P| g.map.ground.inside(p) && !crate::water::wet(&g.map.ground, p) && crate::utilities::body_near(g, p, rv.width).is_none();
                    if !(dry(e0) && dry(e1) && dry(m)) {
                        continue;
                    }
                    let mut t = g.clone();
                    if t.build_way(&straight(e0, e1), Way::Street, false).problem.is_some() {
                        continue;
                    }
                    let at = sub(m, mul(norm(off), 1.2));
                    if crate::services::place_as(&t, Service::Power, HYDRO, at).is_ok() {
                        *g = t;
                        return Some((at, e0, e1));
                    }
                }
            }
        }
        None
    }

    #[test]
    fn a_hydro_plant_goes_on_a_street_along_a_river() {
        let mut g = Game::open(1);
        g.money = 1e7;
        g.year_set(1912);
        let (at, e0, e1) = river_street(&mut g).expect("a riverbank street");
        eprintln!("hydro at {:?} on the street {:?}..{:?} (valley)", sub(at, g.map.valley().0), sub(e0, g.map.valley().0), sub(e1, g.map.valley().0));
        let money = g.money;
        let cost = g.build_plant(HYDRO, at).unwrap();
        let s = g.services.last().unwrap();
        assert_eq!((s.kind, s.tech), (Service::Power, HYDRO));
        assert!((money - g.money - cost).abs() < 1.0 && cost >= PLANTS[HYDRO as usize].cost, "{cost} {}", money - g.money);
        // No smoke from it, staffed or not.
        staff_all(&mut g);
        assert!(g.plant_smoke().is_empty());
    }

    #[test]
    fn a_plant_powers_what_its_lines_reach_and_browns_out_when_outgrown() {
        let mut map = crate::Map::flat(9, [256.0, 256.0]);
        map.road = vec![[0.0, 128.0], [20.0, 128.0]];
        let mut g = Game::on(map);
        g.own_all();
        g.money = 1e7;
        g.year_set(1896);
        let (x, y) = (20.0f32, 128.0f32);
        g.build_way(&straight([x, y], [x + 115.0, y]), Way::Street, false);
        for p in g.plots.iter_mut() {
            p.zone = Some(Zone::Res);
            let mut b = Building::new(BKind::Cottage, 0);
            b.occ = 10;
            p.building = Some(b);
        }
        assert_eq!(g.plant_kinds(), vec![COAL]);
        // Before 1895 there's nothing to build.
        let mut early = g.clone();
        early.week = 0;
        assert!(early.service_locked(Service::Power).is_some());
        let before = g.money;
        let cost = plant(&mut g, COAL, [x + 1.5, y + 1.0]).unwrap();
        assert!((cost - (PLANTS[0].cost * crate::net::price_index(1896)).round()).abs() < 1.0);
        assert_eq!(g.money, before - cost);
        // Nobody works there yet: no power.
        tick(&mut g);
        assert!(g.plots.iter().all(|p| p.st.power == 0.0));
        staff_all(&mut g);
        tick(&mut g);
        // Reaches well across a whole town (e.g. 60 units clear of housing),
        // but stops past the 1896 line reach (~93 units).
        let mid: Vec<f32> = g.plots.iter().filter(|p| p.building.is_some() && dist(p.centre, [x + 60.0, y]) < 4.0).map(|p| p.st.power).collect();
        assert!(!mid.is_empty() && mid.iter().all(|&v| v > 0.99), "should reach across town: {mid:?}");
        assert!(g.plots.iter().filter(|p| dist(p.centre, [x + 110.0, y]) < 2.0).all(|p| p.st.power == 0.0));
        // By 1940 the lines carry the entire 115-unit corridor, and dense
        // houses draw more than one coal plant makes: they brown out.
        g.year_set(1940);
        for b in g.plots.iter_mut().filter_map(|p| p.building.as_mut()) {
            b.occ = 20;
        }
        tick(&mut g);
        let lit: Vec<f32> = g.plots.iter().filter(|p| p.building.is_some()).map(|p| p.st.power).collect();
        assert!(lit.iter().all(|&v| v > 0.0 && v < 0.99), "{lit:?}");
        assert!(g.power.load > g.power.capacity);
        g.power_week();
        assert!(g.log.last().unwrap().starts_with("Brownouts"));
        // A second plant joins the grid: the two share the load.
        plant(&mut g, COAL, [x + 60.0, y + 1.0]).unwrap();
        staff_all(&mut g);
        tick(&mut g);
        let more: Vec<f32> = g.plots.iter().filter(|p| p.building.is_some()).map(|p| p.st.power).collect();
        assert!(more.iter().zip(&lit).all(|(a, b)| a > b), "{more:?}");
        assert!((g.power.capacity - 2.0 * PLANTS[0].capacity).abs() < 1.0);
    }

    #[test]
    fn going_without_power_matters_from_1900_and_to_mills_later() {
        let (mut g, _) = street(1899);
        assert_eq!(g.power_matters(Zone::Res), 0.0);
        let at = crate::calendar::week_at;
        g.week = at(POWER_MATTERS + POWER_RAMP / 2.0);
        assert!((g.power_matters(Zone::Res) - 0.5).abs() < 0.01);
        assert_eq!(g.power_matters(Zone::Farm), 0.0);
        g.week = at(POWER_MATTERS + MILLS_LATER - 1.0);
        assert_eq!(g.power_matters(Zone::Ind), 0.0);
        g.week = at(POWER_MATTERS + MILLS_LATER + POWER_RAMP / 2.0);
        assert!((g.power_matters(Zone::Ind) - 0.5).abs() < 0.01);
        g.year_set(1930);
        assert_eq!(g.power_matters(Zone::Com), 1.0);
        // A save from before power came gets its years to catch up.
        g.town.power_from = 1930.0;
        assert_eq!(g.power_matters(Zone::Res), 0.0);
    }

    #[test]
    fn each_era_has_its_own_plants_and_a_hydro_plant_wants_a_river() {
        let (mut g, [x, y]) = street(1955);
        assert_eq!(g.plant_kinds(), vec![COAL, HYDRO, OIL]);
        assert_eq!(g.plant_now(), OIL);
        g.year_set(2005);
        assert_eq!(g.plant_now(), WIND);
        let err = plant(&mut g, HYDRO, [x + 1.5, y + 1.0]).unwrap_err();
        assert!(err.contains("river"), "{err}");
        let out = plant(&mut g, OIL, [x + 1.5, y + 1.0]);
        assert!(out.is_ok(), "{out:?}");
        assert_eq!(g.services.last().unwrap().tech, OIL);
        assert_eq!(g.services.last().unwrap().staff_needed(), PLANTS[OIL as usize].staff);
        // Smoke from the oil plant once it's staffed.
        assert!(g.plant_smoke().is_empty());
        staff_all(&mut g);
        assert_eq!(g.plant_smoke().len(), 1);
    }

    #[test]
    fn an_electric_company_offers_to_build_the_first_plant() {
        use crate::events::OfferKind;
        let (mut g, [x, _]) = street(1896);
        // Open land at the street's far end, where the company builds.
        for p in g.plots.iter_mut().filter(|p| p.centre[0] > x + 20.0) {
            p.building = None;
        }
        g.town.stats.pop = 600;
        g.money = 0.0; // the company pays
        assert!(g.offer_site(OfferKind::PowerFranchise).is_some_and(|s| s.0.is_some()));
        g.offers.made = OfferKind::ALL.iter().copied().filter(|&k| k != OfferKind::PowerFranchise).collect();
        g.date_set(1896, 3);
        g.offers_week();
        assert_eq!(g.offers.open.as_ref().map(|o| o.kind), Some(OfferKind::PowerFranchise));
        g.accept_offer();
        let s = g.services.last().unwrap();
        assert!(s.kind == Service::Power && s.private && s.tech == COAL);
        assert!(s.centre()[0] > x + 18.0, "out of town: {:?}", s.centre());
        assert_eq!(g.money, 0.0);
        // Once there's a plant, no more offers; and none after 1915.
        assert!(g.offer_site(OfferKind::PowerFranchise).is_none());
    }

    #[test]
    fn the_company_brings_its_own_crew_and_a_short_town_plant_says_why() {
        let (mut g, [x, y]) = street(1900);
        plant(&mut g, COAL, [x + 1.5, y + 1.0]).unwrap();
        let k = g.services.len() - 1;
        // No one from the town works it: the company's plant still runs.
        g.services[k].staff = 0;
        g.services[k].private = true;
        tick(&mut g);
        assert!(g.power.out[k] > 0.0 && g.plots.iter().any(|p| p.st.power > 0.99));
        assert!(g.plant_info(k).contains("brought in by the company"), "{}", g.plant_info(k));
        assert_eq!(g.plant_smoke().len(), 1);
        assert_eq!(g.service_rows()[k].staff, PLANTS[COAL as usize].staff);
        // The town's own, unstaffed, makes nothing and says why: on its
        // panel, and in the news once a year.
        g.services[k].private = false;
        tick(&mut g);
        assert_eq!(g.power.out[k], 0.0);
        assert!(g.plant_info(k).contains("Short of staff"), "{}", g.plant_info(k));
        let n = g.log.len();
        g.power_week();
        g.power_week();
        assert_eq!(g.log.len(), n + 1);
        assert!(g.log[n].contains("Short of staff"), "{}", g.log[n]);
        // Staffed, it's quiet.
        staff_all(&mut g);
        assert!(!g.plant_info(k).contains("Short of staff"));
    }

    #[test]
    fn the_electric_company_keeps_its_rates_until_the_town_buys_it_out() {
        let (mut g, [x, y]) = street(1900);
        plant(&mut g, COAL, [x + 1.5, y + 1.0]).unwrap();
        let k = g.services.len() - 1;
        g.services[k].private = true;
        staff_all(&mut g);
        tick(&mut g);
        assert!(g.plots.iter().any(|p| p.st.power > 0.99));
        assert_eq!((g.power.sales, g.power.costs), (0.0, 0.0));
        let cost = g.plan_buyout(k).unwrap();
        assert!((cost - (PLANTS[0].cost * BUYOUT_SHARE * crate::net::price_index(1900)).round()).abs() < 1.0);
        // The bulldozer can't take it.
        let c = g.services[k].centre();
        g.bulldoze_at(c);
        assert_eq!(g.services.len(), k + 1);
        // Beside a plant of the town's own, the company sells only what
        // the town's can't make.
        let mut both = g.clone();
        let c = both.services[k].centre();
        plant(&mut both, COAL, [c[0] + 6.0, c[1]]).unwrap();
        staff_all(&mut both);
        tick(&mut both);
        let own = both.services.len() - 1;
        assert!(both.power.load < PLANTS[0].capacity);
        assert!((both.power.out[own] - both.power.load).abs() < 1.0 && both.power.out[k] == 0.0, "{:?}", both.power.out);
        // Bought out, it keeps the company's crew: the town needn't staff it.
        g.services[k].staff = 0;
        g.buy_out(k).unwrap();
        assert!(g.plan_buyout(k).is_err());
        tick(&mut g);
        assert!(g.power.sales > 0.0 && g.power.costs > 0.0);
        assert!(g.power.out[k] > 0.0 && g.plant_info(k).contains("kept on"), "{}", g.plant_info(k));
    }
}
