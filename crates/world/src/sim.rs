//! The town's month on the free world: the tile game's sim (commuting,
//! services, desirability and land value, people coming and going,
//! building, levels, merging, the budget) on plots and the way graph.
//! Formulas and constants follow the tile game's.

use crate::calendar::weeks_in;
use crate::era;
use crate::game::Game;
use crate::geom::*;
use crate::net::Way;
use crate::plots::{BKind, Building, Zone};
use crate::route::{self, Graph, Search, Spot, CAR, COMMUTE_BUDGET, RIDE, WALK};
use crate::services::Service;
use crate::rail::{Rail, DEPOT_REACH};
use crate::water::wet;

pub const BASE_TAX_PCT: f32 = 10.0;
pub const MIN_TAX_PCT: f32 = 5.0;
pub const MAX_TAX_PCT: f32 = 16.0;
/// Desirability lost per point of tax over the base. It was twice this,
/// and each point also sent 0.25% of a town's people away a week, so a
/// small rise emptied homes (Kyle: "if I raise taxes the population
/// tanks"); now a high tax works through fewer newcomers and homes a
/// little less wanted.
const TAX_DESIRABILITY: f32 = 0.015;
const TAX_ARRIVALS_PER_PT: f32 = 0.05;
const TAX_FELT_RATE: f32 = 0.15;

/// Nonlinear desirability penalty from felt tax: gentle through 12%, steeper above.
pub fn tax_drag(felt: f32) -> f32 {
    (felt - BASE_TAX_PCT) * TAX_DESIRABILITY + 0.025 * (felt - 12.0).max(0.0).powi(2)
}
/// A working mill's smoke: where it rises and how thick.
fn mill_smoke(p: &crate::plots::Plot) -> Option<(P, f32)> {
    p.building.filter(|b| b.zone() == Zone::Ind && b.occ > 0).map(|b| (p.centre, b.occ as f32 / 40.0 * 0.35))
}

/// The yearly growth rate at which a town draws in full.
const FULL_DRAW: f32 = 0.02;
/// The hands employers hope for past those out of work: in a hamlet, more
/// than there are yet; a town's come for those out of work, and past that
/// as it draws them (`growth`).
fn hands_hoped(pop: f32) -> f32 {
    (20.0 + pop * 0.05) * (1.0 - Game::grown(pop))
}
/// How fast open jobs draw people to a town, against its yearly rate.
const OPEN_JOBS_DRAW: f32 = 0.5;
/// Newcomers come for work: a town where many are already out of work
/// draws fewer (Kyle: "people should'nt want to move in if there are
/// already a bunch of unemployed people in the town"). With up to
/// JOBLESS_CALM of its people out of work they come as ever; at
/// JOBLESS_NONE none come for the town alone (open jobs still draw them).
/// A hamlet's few out of work count against JOBLESS_TOWN people, so a new
/// town still fills before its mills are built.
/// What holds a plot's desirability down, for its card (Kyle:
/// "buildings with 0.00 desirability should say why their desirability
/// is low"). Desirability is a sum held between 0 and 1: a 0.00 can hide
/// a great deal below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Drag {
    None,
    /// Far from work (homes), customers (shops), or hands and freight (mills).
    Reach,
    /// Its people out of work.
    Work,
    /// Run down, or abandoned and falling in.
    Repair,
    Smoke,
    Traffic,
    Crime,
    Tax,
    School,
    Cars,
    Street,
    Potholes,
    Mall,
    Nearby,
    Behind,
    Food,
    Water,
    Power,
    Runway,
    Sickness,
    Floodplain,
}

impl Drag {
    pub const COUNT: usize = Drag::Floodplain as usize + 1;
    const ALL: [Drag; Drag::COUNT] = [
        Drag::None,
        Drag::Reach,
        Drag::Work,
        Drag::Repair,
        Drag::Smoke,
        Drag::Traffic,
        Drag::Crime,
        Drag::Tax,
        Drag::School,
        Drag::Cars,
        Drag::Street,
        Drag::Potholes,
        Drag::Mall,
        Drag::Nearby,
        Drag::Behind,
        Drag::Food,
        Drag::Water,
        Drag::Power,
        Drag::Runway,
        Drag::Sickness,
        Drag::Floodplain,
    ];

    pub fn from_u8(n: u8) -> Drag {
        Drag::ALL.get(n as usize).copied().unwrap_or(Drag::None)
    }

    /// The three biggest, biggest first (none under 0.01).
    fn biggest(why: &[f32; Drag::COUNT]) -> [(u8, f32); 3] {
        let mut all: Vec<(u8, f32)> = why.iter().enumerate().skip(1).filter(|&(_, &x)| x >= 0.01).map(|(k, &x)| (k as u8, x)).collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut out = [(0u8, 0.0f32); 3];
        for (o, a) in out.iter_mut().zip(all) {
            *o = a;
        }
        out
    }

    /// In a few words, for a plot in `zone` (with `abandoned` for one
    /// that has been).
    pub fn says(self, zone: Zone, abandoned: bool) -> &'static str {
        match self {
            Drag::None => "",
            Drag::Reach => match zone {
                Zone::Res => "a long way to work",
                Zone::Com => "few customers within reach",
                Zone::Ind => "few hands or little freight within reach",
                Zone::Farm => "a long way from town",
            },
            Drag::Work => "its people out of work",
            Drag::Repair if abandoned => "standing abandoned and falling in",
            Drag::Repair => "the building run down",
            Drag::Smoke => "smoke and soot",
            Drag::Traffic => "traffic jams out front",
            Drag::Crime => "crime",
            Drag::Tax => "high taxes",
            Drag::School => "no school near",
            Drag::Cars => "no room for cars (street parking or a parking lot near it would help)",
            Drag::Street => "an unpaved street",
            Drag::Potholes => "potholes out front",
            Drag::Mall => "a mall drawing trade away",
            Drag::Nearby => "what stands nearby",
            Drag::Behind => "a town behind the times",
            Drag::Food => "dear food brought in by rail",
            Drag::Water => "no piped water",
            Drag::Power => "no electric power",
            Drag::Runway => "runway noise",
            Drag::Sickness => "sickness",
            Drag::Floodplain => "lying on the floodplain",
        }
    }
}

const JOBLESS_CALM: f32 = 0.10;
const JOBLESS_NONE: f32 = 0.35;
const JOBLESS_TOWN: f32 = 200.0;

/// The share of the usual newcomers who come, with `jobless` of the town
/// out of work.
fn jobless_draw(jobless: f32) -> f32 {
    (1.0 - (jobless - JOBLESS_CALM) / (JOBLESS_NONE - JOBLESS_CALM)).clamp(0.0, 1.0)
}

/// Rounds of newcomers and building a week (the tile game's steps).
const STEPS_PER_WEEK: u32 = 3;
pub(crate) const LEVEL_WEEKS: [u32; 2] = [8, 14];
use crate::hazards::SCHOOL_YEAR;
const VIEW_HILL: f32 = 0.08;
const VIEW_WATER: f32 = 0.05;
const LV_ROWHOUSE: f32 = 0.35;
const LV_APARTMENT: f32 = 0.6;
const LV_TOWNHOUSE: f32 = 0.6;
const LV_GARDEN: f32 = 0.65;
const LV_TOWER: f32 = 0.8;
const LV_OFFICE: f32 = 0.7;
/// Nothing past six floors goes up on land worth less.
pub(crate) const LV_TALL: f32 = LV_APARTMENT;
/// The most stores bought out for offices, homes rebuilt denser and plots
/// merged in a week in a town of up to 2,500 with its demand about met
/// (`Game::density_cap`: more as the town grows and as demand goes
/// unmet).
const OFFICE_INFILL_MAX: u32 = 2;
/// Density pressure (`Game::pressure`) at which infill and merging go at
/// their base pace: the town's demand about matched on a plot of middling
/// desirability and land value. They go at half that pace with less, and
/// up to three times with more.
const PRESSURE_REF: f32 = 0.3;
/// Pressure at which a newly zoned avenue or boulevard plot and the one
/// beside it build a tower block or an office building outright.
const DIRECT_PRESSURE: f32 = 0.6;
/// Pressure at which a building goes up as tall as its era builds on its
/// ground (`Game::floors_for`): from `PRESSURE_REF` up to this, between
/// its usual floors and the most.
const TOP_PRESSURE: f32 = 1.2;
/// From when downtown offices go up (the first skyscrapers), and the
/// share of the town that works in them: these figures up to 1970, and
/// then as many as the town is short of jobs.
pub const OFFICE_YEAR: f32 = 1890.0;
const OFFICE_SHARE: [(f32, f32); 3] = [(OFFICE_YEAR, 0.02), (1930.0, 0.05), (era::MODERN_YEAR as f32, 0.10)];
/// How much of an office building the town must be able to fill for
/// stores to be pulled down for it.
const OFFICE_FILL: f32 = 0.75;
/// The share of the town's offices a new one comes to at least
/// (`Game::office_project`).
const OFFICE_PROJECT: f32 = 0.1;
/// The jobs that's worth a tall building of their own in any city, however
/// many its offices hold. (At a tenth of them, a city with 200,000 office
/// jobs waited for 20,000 more to go into one building, where the biggest
/// holds 4,000, and the employers gave up waiting.)
const OFFICE_PROJECT_MOST: f32 = 2000.0;
/// The share of the town's offices, with those it wants, that one
/// building comes to at most, and a little more for some
/// (`Game::office_room`).
const OFFICE_MOST: f32 = 0.15;
/// How much of the demand for homes one building goes up for.
const HOMES_MOST: f32 = 0.5;
/// How far strong demand on a desirable plot lifts the land value a new
/// home is chosen by (`Game::home_kind`): at twice the usual demand on a
/// plot of desirability 1, by this much (less in a small town:
/// `Wants::lift`).
const DEMAND_LIFT: f32 = 0.15;
/// Town size each density cap is set for (`Game::density_cap`), and from
/// which demand lifts homes in full (`Wants::lift`).
const CAP_POP: f32 = 2500.0;
/// Streetcar suburbs (as the tile game's density.rs).
pub const SUBURB_YEAR: i32 = 1888;
pub const SUBURB_CAP: u16 = 8;
pub const SUBURB_FROM_DEPOT: f32 = 10.0;
pub const SUBURB_TAX: f64 = 1.35;
/// Infill: chance a week a qualifying home is replaced, the most a
/// month, and the months a home stands first.
const INFILL_P: f32 = 0.06;
const INFILL_MAX: u32 = 4;
const INFILL_AGE: u32 = 36;
/// How much more room a home's replacement must have for it to be pulled
/// down.
const INFILL_GAIN: f32 = 1.2;
const LV_TENEMENT: f32 = 0.65;
const CROWD_LV: f32 = 0.04;
const CROWD_LV_MAX: f32 = 0.2;
const MERGE_P: f32 = 0.04;
/// Streetcar track: to lay, to take up, and to keep a unit a month.
pub const TRAM_COST: f64 = 60.0;
/// Minutes a driver loses finding a place to park in the motor age, where
/// the workplace has no lot near and no wide road out front (real
/// minutes: at real speeds a car is worth it only from about 50 units off).
pub const PARKING_PENALTY: f32 = 8.0;
/// How near jobs (for homes) or homes (for workplaces) lift a plot: fully
/// where they're on its street, not at all this many minutes off (the
/// 40-minute commute before real speeds, to reach as far as it did).
pub const ACCESS_MINUTES: f32 = COMMUTE_BUDGET / route::SPEEDUP;
pub const TRAM_LIFT_COST: f64 = 10.0;
pub const TRAM_UPKEEP: f64 = 1.5;
/// Bus routes along paved roads (from 1925): to set up, end, and keep a month.
pub const BUS_YEAR: i32 = 1925;
pub const BUS_COST: f64 = 40.0;
pub const BUS_LIFT_COST: f64 = 10.0;
pub const BUS_UPKEEP: f64 = 0.6;
const MERGE_MAX: u32 = 2;
const MERGE_AGE: u32 = 48;
const MERGE_LV: f32 = 0.5;
const DENSE_LV: f32 = 0.4;
const WEALTH_DESIR: f32 = 0.6;
const WEALTH_LV: f32 = 0.45;
const WEALTH_TAX: f64 = 2.0;

/// The town's books and numbers.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Town {
    pub tax_pct: f32,
    pub tax_felt: f32,
    pub housing_demand: f32,
    /// Share of the services' full budget paid (1: all).
    pub service_budget: f32,
    #[serde(default)]
    pub stats: Stats,
    /// The town has a fire department (fire stations can be built).
    #[serde(default)]
    pub fire_unlocked: bool,
    #[serde(default)]
    pub fires_total: u32,
    #[serde(default)]
    pub burned_total: u32,
    /// What the repair crews cost last week.
    #[serde(default)]
    pub repairs: f64,
    /// A benefactor has endowed a college (it can be built), and the
    /// months running the town has met the terms.
    #[serde(default)]
    pub college_unlocked: bool,
    #[serde(default)]
    pub college_streak: u32,
    /// From when going without power counts (1900; a save from before
    /// power came gets it from the year it loads in).
    #[serde(default)]
    pub power_from: f32,
    /// The federal airport grant, taken and not yet spent.
    #[serde(default)]
    pub air_grant: bool,
    /// Per-department funding shares: Safety, Civic, Works, Transit (defaults to `service_budget`).
    #[serde(default)]
    pub depts: Option<[f32; 4]>,
    /// Separate business tax rate (falls back to `tax_pct` when `None`).
    #[serde(default)]
    pub biz_tax_pct: Option<f32>,
    #[serde(default)]
    pub biz_tax_felt: Option<f32>,
    /// Newcomers less leavers a week, smoothed: how fast the town is
    /// filling its homes (for the homes demand bar).
    #[serde(default)]
    pub growth_avg: f32,
    /// How fast it grows, and the employers waiting for a site.
    #[serde(default)]
    pub growth: crate::growth::Growth,
}

impl Default for Town {
    fn default() -> Self {
        Town {
            tax_pct: BASE_TAX_PCT,
            tax_felt: BASE_TAX_PCT,
            housing_demand: 0.0,
            service_budget: 1.0,
            stats: Stats::default(),
            fire_unlocked: false,
            fires_total: 0,
            burned_total: 0,
            repairs: 0.0,
            college_unlocked: false,
            college_streak: 0,
            power_from: crate::power::POWER_MATTERS,
            air_grant: false,
            depts: None,
            biz_tax_pct: None,
            biz_tax_felt: None,
            growth_avg: 0.0,
            growth: Default::default(),
        }
    }
}

/// What last week came to.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Stats {
    pub pop: u32,
    pub housing: u32,
    pub jobs: u32,
    pub employed: u32,
    pub avg_commute: f32,
    pub car_trips: u32,
    pub walk_trips: u32,
    pub transit_trips: u32,
    #[serde(default)]
    pub epidemics: u32,
    #[serde(default)]
    pub floods: u32,
    pub arrivals: u32,
    pub departures: u32,
    pub built: u32,
    pub levelled: u32,
    pub merged: u32,
    pub income: f64,
    pub expenses: f64,
    /// What the town wants zoned next, -1 to 1: homes, shops, mills.
    pub demand: [f32; 3],
    pub fires: u32,
    pub burned: u32,
    /// Crime as residents feel it, on average (0..1).
    pub crime: f32,
    /// Jobs that were on offer and nobody took (with those in buildings
    /// new since).
    #[serde(default)]
    pub open_jobs: u32,
    /// The mills' jobs on offer this week, and all they could hold: short
    /// of it when their goods can't get away.
    #[serde(default)]
    pub mill_jobs: [u32; 2],
    /// Room for newcomers: places in homes they'd take, places in homes
    /// too undesirable to take, and what the zoned empty plots would hold.
    #[serde(default)]
    pub room: [u32; 3],
    /// Shares of newcomers turned away last week by crowded stations, by
    /// joblessness, and by taxes (0 none).
    #[serde(default)]
    pub held_back: [f32; 3],
    /// Mills are wanted but no zoned plot can take one (none near a
    /// depot with room for their goods).
    #[serde(default)]
    pub mills_blocked: bool,
}

/// A place people work: a building on a plot or a service.
#[derive(Clone, Copy)]
struct Work {
    spot: Spot,
    open: u16,
    jobs: u16,
    plot: Option<usize>,
    site: Option<usize>,
    /// Car drivers park near it (else they lose `PARKING_PENALTY`).
    parking: bool,
}

/// What the town's trade this week is set by, for `Game::offer`: the
/// live stations (centre, reach, freight efficiency) and ports, the segments
/// joined by road to the way in, the times, and how much freight goes by lorry.
pub(crate) struct Trade<'a> {
    pub depots: &'a [(P, f32, f32)],
    pub pass_stations: &'a [(P, f32)],
    pub ports: &'a [P],
    pub by_road: &'a [bool],
    pub econ: f32,
    pub ts: f32,
}

/// What a shop's or mill's jobs this week come from (`Game::offer`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Offer {
    pub jobs: f32,
    /// The times: how much trade there is.
    pub econ: f32,
    /// A mill: a depot or a port near it, a road out, and how well its
    /// goods get away (0..1).
    pub rail: bool,
    pub port: bool,
    pub road: bool,
    pub freight: f32,
    /// A shop: people near it, the counters they share (its own and its
    /// neighbours'), and how much the street draws them (0..1; an office's
    /// employers too).
    pub people: f32,
    pub shops: f32,
    pub appeal: f32,
}

/// The smallest a commuting district is across (about two plots), and
/// about the most districts a town has (bigger towns, bigger districts).
pub const DISTRICT_MIN: f32 = 2.0;
pub const DISTRICTS_MAX: f32 = 1000.0;

/// Households that commute as one: those in a square of the town
/// (`DISTRICT_MIN` across, or bigger in a town too big for
/// `DISTRICTS_MAX` of them), searching the roads from the one nearest
/// their middle.
pub(crate) struct District {
    /// In the order given.
    pub homes: Vec<usize>,
    pub rep: usize,
}

/// The districts of `homes` (plots), in the order their first household
/// comes in `homes`.
pub(crate) fn districts(plots: &[crate::plots::Plot], homes: &[usize]) -> Vec<District> {
    let Some(&first) = homes.first() else { return Vec::new() };
    let (mut lo, mut hi) = (plots[first].centre, plots[first].centre);
    for &h in homes {
        let c = plots[h].centre;
        lo = [lo[0].min(c[0]), lo[1].min(c[1])];
        hi = [hi[0].max(c[0]), hi[1].max(c[1])];
    }
    let cell = DISTRICT_MIN.max(((hi[0] - lo[0]) * (hi[1] - lo[1]) / DISTRICTS_MAX).sqrt());
    let mut at: std::collections::HashMap<(i32, i32), usize> = std::collections::HashMap::new();
    let mut out: Vec<District> = Vec::new();
    for &h in homes {
        let c = plots[h].centre;
        let key = (((c[0] - lo[0]) / cell) as i32, ((c[1] - lo[1]) / cell) as i32);
        let k = *at.entry(key).or_insert_with(|| {
            out.push(District { homes: Vec::new(), rep: h });
            out.len() - 1
        });
        out[k].homes.push(h);
    }
    for d in out.iter_mut().filter(|d| d.homes.len() > 1) {
        let n = d.homes.len() as f32;
        let mid = d.homes.iter().fold([0.0, 0.0], |m, &h| add(m, mul(plots[h].centre, 1.0 / n)));
        d.rep = *d.homes.iter().min_by(|&&a, &&b| dist(plots[a].centre, mid).total_cmp(&dist(plots[b].centre, mid))).unwrap();
    }
    out
}

/// k places shared among households in turn (`seek`: each one's
/// household and how many it still seeks), each taking what it can;
/// `got(household, how many)` for each that takes some.
fn share(seek: &mut [(usize, u32)], k: u32, mut got: impl FnMut(usize, u32)) {
    let mut left = k;
    for (h, n) in seek.iter_mut() {
        if left == 0 {
            break;
        }
        let t = (*n).min(left);
        if t == 0 {
            continue;
        }
        *n -= t;
        left -= t;
        got(*h, t);
    }
}

/// The `need` nearest of `cand` by `key` (then by its second figure),
/// nearest first: as a stable sort of them all would put them, ties in the
/// order they came, without sorting the rest. (At real speeds a commute
/// reaches the whole town, so every household is a candidate for every
/// service's jobs, and every workplace for every district.)
fn nearest_first<T>(cand: &[T], need: usize, key: impl Fn(&T) -> [f32; 2]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..cand.len()).collect();
    let cmp = |a: &usize, b: &usize| {
        let (ka, kb) = (key(&cand[*a]), key(&cand[*b]));
        ka[0].total_cmp(&kb[0]).then(ka[1].total_cmp(&kb[1])).then(a.cmp(b))
    };
    if need == 0 {
        return Vec::new();
    }
    if need < order.len() {
        order.select_nth_unstable_by(need - 1, cmp);
        order.truncate(need);
    }
    order.sort_unstable_by(cmp);
    order
}

/// The things with these keys (0 or more) one at a time, the least first,
/// ties in the order they came: as a stable sort would put them, but only
/// as many as are asked for are put in order.
fn least_first(keys: impl Iterator<Item = f32>) -> impl Iterator<Item = usize> {
    // (The bits of numbers of 0 and more come in the numbers' order.)
    let mut heap: std::collections::BinaryHeap<std::cmp::Reverse<u64>> =
        keys.enumerate().map(|(i, k)| std::cmp::Reverse((((k + 0.0).to_bits() as u64) << 32) | i as u64)).collect::<Vec<_>>().into();
    std::iter::from_fn(move || heap.pop().map(|std::cmp::Reverse(x)| x as u32 as usize))
}

/// The homes nearest a workplace.
struct Nearest {
    /// Their places among the homes asked about, ascending.
    homes: Vec<u32>,
    /// Every other home is at least this many minutes off (infinite if
    /// there's no other within a commute).
    below: f32,
}

impl Nearest {
    /// `n` of the homes these minutes off (without a car, and by car), if
    /// so many are within a commute.
    fn new(times: &[(f32, f32)], n: usize) -> Nearest {
        let mut by: Vec<(f32, u32)> = times.iter().enumerate().map(|(i, t)| (t.0.min(t.1), i as u32)).filter(|x| x.0 <= COMMUTE_BUDGET).collect();
        let mut below = f32::INFINITY;
        if n < by.len() {
            below = by.select_nth_unstable_by(n, |a, b| a.0.total_cmp(&b.0)).1.0;
            by.truncate(n);
        }
        let mut homes: Vec<u32> = by.into_iter().map(|x| x.1).collect();
        homes.sort_unstable();
        Nearest { homes, below }
    }
}

/// A trip between where a search set out (`from`) and a spot (`to`):
/// minutes without a car and how it comes in, and by car.
#[derive(Clone, Copy)]
struct Way2 {
    tt: f32,
    tmode: usize,
    t_at: bool,
    tc: f32,
    c_at: bool,
    /// On foot along the one segment both are on.
    direct: bool,
    /// The car's minutes looking for parking (in `tc`).
    pen: f32,
}

impl Way2 {
    /// The way from `from` (search `s`'s start) to `to`; by car only if
    /// `car`, a car's minutes with `pen` for parking.
    fn find(g: &Graph, s: &Search, from: Spot, to: Spot, car: bool, pen: f32) -> Way2 {
        let (mut tt, tmode, t_at) = s.transit_to_spot(g, to);
        let (mut tc, c_at) = if car { s.to_spot(g, to, CAR) } else { (f32::INFINITY, true) };
        let mut direct = false;
        if to.seg == from.seg {
            let d = (to.f - from.f).abs();
            if d * g.cost[from.seg][WALK] < tt {
                tt = d * g.cost[from.seg][WALK];
                direct = true;
            }
            if car {
                tc = tc.min(d * g.cost[from.seg][CAR]);
            }
        }
        if car {
            tc += pen;
        }
        Way2 { tt, tmode, t_at, tc, c_at, direct, pen }
    }

    /// k cars along it load the roads (volume is the average along a
    /// segment: a trip loads the share of it that it drives).
    fn load_car(&self, g: &Graph, s: &Search, from: Spot, to: Spot, k: u32, mut load: impl FnMut(usize, f32)) {
        let direct = (to.seg == from.seg).then(|| (to.f - from.f).abs());
        if let Some(d) = direct.filter(|&d| d * g.cost[from.seg][CAR] + self.pen <= self.tc + 1e-4) {
            load(from.seg, k as f32 * d);
        } else {
            let (a, b) = g.ends[to.seg];
            load(to.seg, k as f32 * if self.c_at { to.f } else { 1.0 - to.f });
            let (n, _) = s.trace(g, if self.c_at { a } else { b }, CAR, |x, _| load(x, k as f32));
            load(from.seg, k as f32 * if n == g.ends[from.seg].0 { from.f } else { 1.0 - from.f });
        }
    }

    /// k people along it without a car: riders load the lines they ride.
    /// Whether they rode.
    fn load_transit(&self, g: &Graph, s: &Search, from: Spot, to: Spot, k: u32, mut load: impl FnMut(usize, f32)) -> bool {
        let mut rode = false;
        if !self.direct {
            let (a, b) = g.ends[to.seg];
            if self.tmode == RIDE {
                load(to.seg, k as f32 * if self.t_at { to.f } else { 1.0 - to.f });
                rode = true;
            }
            let (n, m0) = s.trace(g, if self.t_at { a } else { b }, self.tmode, |x, m| {
                if m == RIDE {
                    load(x, k as f32);
                    rode = true;
                }
            });
            if m0 == RIDE {
                load(from.seg, k as f32 * if n == g.ends[from.seg].0 { from.f } else { 1.0 - from.f });
                rode = true;
            }
        }
        rode
    }
}

pub(crate) struct Rng(pub(crate) u64);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
    fn round(&mut self, x: f32) -> u32 {
        let f = x.max(0.0).floor();
        f as u32 + (self.next() < x - f) as u32
    }
    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = ((self.next() * (i + 1) as f32) as usize).min(i);
            v.swap(i, j);
        }
    }
}


impl Game {
    /// Which segments are joined by road to the way into the valley, to
    /// a depot on the live railway or to a port.
    pub fn reachable(&self) -> Vec<bool> {
        self.reach_from(true)
    }

    /// Which segments are joined by road to the way in (and with
    /// `depots`, to a live depot).
    pub(crate) fn reach_from(&self, depots: bool) -> Vec<bool> {
        let net = &self.net;
        let mut seen = vec![false; net.segs.len()];
        let mut starts: Vec<usize> = self.ways_out().into_iter().filter_map(|p| net.nearest_on(p, 1.0, |g| g.way.is_road()).map(|x| x.0)).collect();
        if depots {
            let rail = Rail::new(self);
            for (k, _, _) in rail.passenger_depots(self) {
                let s = &self.services[k];
                if let Some(sp) = route::spot_near(net, lerp(s.corners[0], s.corners[1], 0.5), 1.6) {
                    starts.push(sp.seg);
                }
            }
            // Ships call at a port; planes land at a working airport.
            for s in self.services.iter().filter(|s| s.kind == crate::services::Service::Port || (s.kind == crate::services::Service::Airport && s.staff > 0)) {
                if let Some(sp) = route::spot_near(net, lerp(s.corners[0], s.corners[1], 0.5), 1.6) {
                    starts.push(sp.seg);
                }
            }
        }
        let Some(&s0) = starts.first() else { return seen };
        let mut at: Vec<Vec<usize>> = vec![Vec::new(); net.nodes.len()];
        for (s, g) in net.segs.iter().enumerate() {
            if g.way.is_road() {
                at[g.a].push(s);
                at[g.b].push(s);
            }
        }
        let _ = s0;
        let mut stack = starts.clone();
        for &s in &starts {
            seen[s] = true;
        }
        while let Some(s) = stack.pop() {
            for n in [net.segs[s].a, net.segs[s].b] {
                for &e in &at[n] {
                    if !seen[e] {
                        seen[e] = true;
                        stack.push(e);
                    }
                }
            }
        }
        seen
    }

    /// The road segment streetcar track would go along at p (an ordinary
    /// road, not an expressway).
    pub fn tram_seg_at(&self, p: P) -> Option<usize> {
        self.net.nearest_on(p, 1.0, |s| s.way.is_road() && s.way != Way::Expressway).map(|x| x.0)
    }

    /// Lay streetcar track along the road at p, or (where there is track)
    /// take it up: (the cost, or why not).
    pub fn plan_tram(&self, p: P) -> Result<(usize, bool, f64), String> {
        let s = self.tram_seg_at(p).ok_or("Streetcar track goes on a road")?;
        if !self.owns(eval(&self.net.bez(s), 0.5)) {
            return Err("The town doesn't own that land".into());
        }
        let l = length(&self.net.bez(s)) as f64;
        let lay = !self.net.segs[s].tram;
        let cost = (l * if lay { TRAM_COST } else { TRAM_LIFT_COST } * crate::net::price_index(self.year())).round();
        if cost > self.money {
            return Err(format!("Not enough money (${cost:.0} needed)"));
        }
        Ok((s, lay, cost))
    }

    pub fn toggle_tram(&mut self, p: P) -> Result<f64, String> {
        let (s, lay, cost) = self.plan_tram(p)?;
        self.net.segs[s].tram = lay;
        self.money -= cost;
        Ok(cost)
    }

    /// The road segment a bus route would run along at p (paved, not an
    /// expressway).
    pub fn bus_seg_at(&self, p: P) -> Option<usize> {
        self.net.nearest_on(p, 1.0, |s| s.way.is_road() && s.way != Way::Expressway).map(|x| x.0)
    }

    /// Start a bus route along the paved road at p, or end an existing one:
    /// `(segment, run_it, cost)`, or why not.
    pub fn plan_bus(&self, p: P) -> Result<(usize, bool, f64), String> {
        if self.year() < BUS_YEAR {
            return Err(format!("Buses come with motor streets in {BUS_YEAR}"));
        }
        let s = self.bus_seg_at(p).ok_or("Bus lines run along ordinary roads")?;
        if !self.owns(eval(&self.net.bez(s), 0.5)) {
            return Err("The town doesn't own that land".into());
        }
        if self.net.segs[s].surface() < 1 {
            return Err("Bus lines need a paved road".into());
        }
        let l = length(&self.net.bez(s)) as f64;
        let lay = !self.net.segs[s].bus;
        let cost = (l * if lay { BUS_COST } else { BUS_LIFT_COST } * crate::net::price_index(self.year())).round();
        if cost > self.money {
            return Err(format!("Not enough money (${cost:.0} needed)"));
        }
        Ok((s, lay, cost))
    }

    pub fn toggle_bus(&mut self, p: P) -> Result<f64, String> {
        let (s, lay, cost) = self.plan_bus(p)?;
        self.net.segs[s].bus = lay;
        self.money -= cost;
        Ok(cost)
    }

    /// People living in the town, and jobs in it.
    pub fn census(&self) -> (u32, u32) {
        (self.town.stats.pop, self.town.stats.jobs)
    }

    pub fn res_tax(&self) -> f32 {
        self.town.tax_pct
    }

    pub fn biz_tax(&self) -> f32 {
        self.town.biz_tax_pct.unwrap_or(self.town.tax_pct)
    }

    pub fn res_tax_felt(&self) -> f32 {
        self.town.tax_felt
    }

    pub fn biz_tax_felt(&self) -> f32 {
        self.town.biz_tax_felt.unwrap_or(self.town.tax_felt)
    }

    pub fn adjust_res_tax(&mut self, d: f32) -> f32 {
        if self.credit.receivership && d < 0.0 {
            return self.town.tax_pct;
        }
        if self.town.biz_tax_pct.is_none() {
            self.town.biz_tax_pct = Some(self.town.tax_pct);
            self.town.biz_tax_felt = Some(self.town.tax_felt);
        }
        self.town.tax_pct = (self.town.tax_pct + d).clamp(MIN_TAX_PCT, MAX_TAX_PCT);
        self.town.tax_pct
    }

    pub fn adjust_biz_tax(&mut self, d: f32) -> f32 {
        if self.credit.receivership && d < 0.0 {
            return self.biz_tax();
        }
        let next = (self.biz_tax() + d).clamp(MIN_TAX_PCT, MAX_TAX_PCT);
        if self.town.biz_tax_felt.is_none() {
            self.town.biz_tax_felt = Some(self.town.tax_felt);
        }
        self.town.biz_tax_pct = Some(next);
        next
    }

    pub fn adjust_tax(&mut self, d: f32) {
        if self.credit.receivership && d < 0.0 {
            return;
        }
        self.town.tax_pct = (self.town.tax_pct + d).clamp(MIN_TAX_PCT, MAX_TAX_PCT);
        if let Some(b) = self.town.biz_tax_pct.as_mut() {
            *b = (*b + d).clamp(MIN_TAX_PCT, MAX_TAX_PCT);
        }
    }

    /// One week passes.
    pub fn week_tick(&mut self) -> Stats {
        // A town in its creditors' hands, or emptied, is finished.
        if self.credit.collapsed.is_some() {
            return self.town.stats.clone();
        }
        self.week += 1;
        crate::prof!("break_up", self.break_up());
        if self.new_year() {
            self.history.capex_last_year = self.history.capex_year;
            self.history.capex_year = 0.0;
        }
        let capex_wk = self.history.last_money.map_or(0.0, |prev| (prev - self.money).max(0.0));
        self.history.capex_month += capex_wk;
        self.history.capex_year += capex_wk;
        let mut rng = Rng(self.map.seed ^ (self.week as u64).wrapping_mul(0x2545_F491_4F6C_DD1D));
        let mut st = Stats::default();
        let reach = crate::prof!("reachable", self.reachable());
        // (Cleared when a flood takes a bridge or a road is laid: made again
        // after those.)
        self.net.index();
        // What's near what, until the town grows this tick (see near::Tick).
        let idx = crate::prof!("index", crate::near::Tick::new(self));
        // Where everything meets the roads.
        let fronts: Vec<Option<Spot>> = crate::prof!("spots", self.plot_fronts(&idx));
        let spots: Vec<Option<Spot>> = fronts.iter().map(|sp| sp.filter(|sp| reach[sp.seg])).collect();
        let site_spots: Vec<Option<Spot>> = self
            .services
            .iter()
            .map(|s| idx.ways.spot_near(&self.net, lerp(s.corners[0], s.corners[1], 0.5), 1.6).filter(|sp| reach[sp.seg]))
            .collect();
        for (p, sp) in self.plots.iter_mut().zip(&spots) {
            p.st.linked = sp.is_some();
        }
        let works = crate::prof!("workplaces", self.workplaces(&spots, &site_spots, &idx));
        crate::prof!("commute", self.commute(&spots, works, &mut st, &mut rng));
        crate::prof!("freight", self.freight());
        let linked: Vec<Option<Spot>> = self.plots.iter().zip(&fronts).map(|(p, sp)| if p.st.linked { *sp } else { None }).collect();
        crate::prof!("cover", self.cover_from(&site_spots, &linked));
        crate::prof!("compute_sewers", self.compute_sewers(&spots, &site_spots));
        crate::prof!("compute_water", self.compute_water(&spots, &site_spots));
        crate::prof!("compute_power", self.compute_power(&spots, &site_spots));
        crate::prof!("kerb_week", self.kerb_week(&spots));
        crate::prof!("desirability", self.desirability(&spots, &idx));
        crate::prof!("land_value", self.land_value_from(&fronts, &idx));
        crate::prof!("tall_weeks", self.tall_weeks(&fronts));
        crate::prof!("growth_week", self.growth_week(&st));
        crate::prof!("migration", self.migration(&mut st, &mut rng));
        crate::prof!("growth", self.growth(&mut st, &mut rng));
        crate::prof!("aging", self.aging());
        crate::prof!("abandoned_week", self.abandoned_week(&mut rng));
        st.levelled = crate::prof!("levels", self.levels());
        st.merged = crate::prof!("merge_plots", self.merge_plots(&mut rng));
        crate::prof!("densify", self.densify(&mut || rng.next()));
        crate::prof!("renewal", self.renewal(&mut || rng.next()));
        crate::prof!("adaptive_reuse", self.adaptive_reuse());
        crate::prof!("farm_week", self.farm_week());
        crate::prof!("farm_crisis", self.farm_crisis(&mut || rng.next()));
        crate::prof!("fires", self.fires(&mut st, &mut || rng.next()));
        st.epidemics = crate::prof!("epidemics", self.epidemics(&mut || rng.next()));
        let floods = self.utilities.floods_total;
        crate::prof!("floods", self.floods(&mut || rng.next()));
        st.floods = self.utilities.floods_total - floods;
        self.net.index();
        crate::prof!("bridges_age", self.bridges_age(&mut || rng.next()));
        crate::prof!("water_week", self.water_week());
        crate::prof!("power_week", self.power_week());
        crate::prof!("air_week", self.air_week());
        crate::prof!("modern_week", self.modern_week());
        crate::prof!("tall_news", self.tall_news());
        crate::prof!("county_week", self.county_week());
        crate::prof!("roads_in_week", self.roads_in_week());
        self.net.index();
        crate::prof!("civic_week", self.civic_week());
        self.net.index();
        self.town.repairs = crate::prof!("wear_week", self.wear_week());
        for _ in 1..STEPS_PER_WEEK {
            crate::prof!("arrivals", self.arrivals(&mut st, &mut rng));
            crate::prof!("growth", self.growth(&mut st, &mut rng));
        }
        crate::prof!("budget", self.budget(&mut st));
        crate::prof!("finish", self.finish(&mut st));
        self.town.stats = st.clone();
        crate::prof!("college_progress", self.college_progress());
        crate::prof!("finance_week", self.finance_week());
        self.history.month_income_sum += st.income;
        self.history.month_expense_sum += st.expenses;
        self.history.month_weeks += 1;
        crate::prof!("record_week", self.record_week());
        crate::prof!("check_milestones", self.check_milestones());
        crate::prof!("offers_week", self.offers_week());
        self.history.last_money = Some(self.money);
        st
    }

    /// Places to work and how many they can employ this week, as the
    /// tile game: mills as their goods can be shipped (rail from a depot
    /// within reach, lorries out by road once trucks come), shops as they
    /// have customers near.
    fn workplaces(&mut self, spots: &[Option<Spot>], site_spots: &[Option<Spot>], idx: &crate::near::Tick) -> Vec<Work> {
        let yf = self.year_f();
        let econ = era::economy(yf);
        let ts = era::truck_share(yf);
        let rail = Rail::new(self);
        let loads = rail.station_loads(self);
        let depots: Vec<(P, f32, f32)> = loads
            .iter()
            .filter(|(_, l)| l.is_freight)
            .map(|&(k, l)| (self.services[k].centre(), l.reach, l.freight_eff()))
            .collect();
        let pass_stations: Vec<(P, f32)> = loads
            .iter()
            .filter(|(_, l)| l.is_passenger && l.has_street)
            .map(|&(k, _)| {
                let s = &self.services[k];
                let scale = if s.kind == Service::GrandStation { 2.0 } else { s.further() };
                (s.centre(), scale)
            })
            .collect();
        let ports = self.ports();
        let by_road = self.reach_from(false);
        let near8 = crate::hazards::Near::new(self, 8.0);
        let trade = Trade { depots: &depots, pass_stations: &pass_stations, ports: &ports, by_road: &by_road, econ, ts };
        let offers = crate::par::map(self.plots.len(), 256, |k| {
            let b = self.plots[k].building?;
            if matches!(b.zone(), Zone::Res | Zone::Farm) || b.abandoned {
                return None;
            }
            // (Only shops look at who's near.)
            let near = if b.zone() == Zone::Ind || b.kind == BKind::Office { Vec::new() } else { near8.of(self, k) };
            Some(self.offer(k, spots[k]?, &trade, &near))
        });
        let mut works = Vec::new();
        for (k, o) in offers.into_iter().enumerate() {
            let Some(b) = self.plots[k].building else { continue };
            let (Some(o), Some(spot)) = (o, spots[k]) else {
                self.plots[k].st.freight = 0.0;
                continue;
            };
            self.plots[k].st.freight = o.freight;
            let jobs = (o.jobs.round() as u16).min(b.cap);
            let parking = self.car_ready_in(self.plots[k].centre, Some(spot.seg), idx);
            works.push(Work { spot, open: jobs, jobs, plot: Some(k), site: None, parking });
        }
        for (k, s) in self.services.iter().enumerate() {
            if let Some(spot) = site_spots[k]
                && self.site_jobs(k) > 0
            {
                let parking = self.car_ready_in(s.centre(), Some(spot.seg), idx);
                let n = self.site_jobs(k);
                works.push(Work { spot, open: n, jobs: n, plot: None, site: Some(k), parking });
            }
        }
        works
    }

    /// The jobs a shop, office or mill (plot k, on `spot`) has this week,
    /// and what sets them: for a mill how its goods get away, for a shop its
    /// customers near it (within 8, `near`) against the shops they share,
    /// for an office how good an address it is.
    pub(crate) fn offer(&self, k: usize, spot: Spot, t: &Trade, near: &[(usize, f32)]) -> Offer {
        let p = &self.plots[k];
        let Some(b) = p.building else { return Offer::default() };
        let (econ, ts) = (t.econ, t.ts);
        let mut o = Offer { econ, ..Default::default() };
        if b.zone() == Zone::Ind {
            let rail_eff = t
                .depots
                .iter()
                .filter(|&&(d, reach, _)| dist(d, p.centre) <= reach)
                .map(|&(_, _, eff)| eff)
                .fold(0.0f32, f32::max);
            o.rail = rail_eff > 0.0;
            o.port = t.ports.iter().any(|&d| dist(d, p.centre) <= DEPOT_REACH);
            o.road = t.by_road[spot.seg];
            // The railway carries less as trucks come, ships hold up better,
            // and an overcrowded station trims freight until expanded or
            // relieved. Lorries take what the better of the two leaves, as
            // far as they can: with either near it and a road out, a mill
            // ships everything all through the change (going by the best
            // one alone, every mill in the country slumped to two thirds
            // around 1926, whatever the player had built).
            let line = (if o.rail { (1.0 - 0.5 * ts) * rail_eff } else { 0.0 }).max(if o.port { 1.0 - 0.2 * ts } else { 0.0 });
            o.freight = (line + if o.road { ts } else { 0.0 }).min(1.0);
            o.jobs = b.cap as f32 * o.freight * (0.5 + 0.5 * b.condition) * econ;
        } else if b.kind == BKind::Office {
            // Its firms deal with the whole country, not with who lives
            // near. (Counted as a shop, a tower of 3,900 desks among a few
            // hundred homes took on about 100, and its neighbours' trade
            // with them: a city of 515,000 had 203,000 places in offices,
            // 29,000 at work in them and 77,000 out of work.)
            o.appeal = (0.4 + p.st.desir).clamp(0.0, 1.0);
            o.jobs = b.cap as f32 * o.appeal * econ;
        } else {
            o.shops = b.cap as f32;
            o.people += self.farm_shoppers(p.centre);
            // Commuters & visitors stepping out of a nearby passenger station lift shop trade.
            for &(sc, scale) in t.pass_stations {
                let d = dist(sc, p.centre);
                if d < 6.0 {
                    o.people += 28.0 * scale * (1.0 - d / 6.0);
                }
            }
            for &(j, _) in near {
                if let Some(bj) = self.plots[j].building {
                    match bj.zone() {
                        Zone::Res => o.people += bj.occ as f32,
                        Zone::Com if !bj.abandoned && bj.kind != BKind::Office => o.shops += bj.cap as f32,
                        _ => {}
                    }
                }
            }
            let demand = (o.people / (o.shops * 5.0).max(1.0)).min(1.0) * econ;
            o.appeal = (0.4 + p.st.desir).clamp(0.0, 1.0);
            o.jobs = b.cap as f32 * demand * o.appeal;
        }
        o
    }

    /// Goods by rail: each mill's tonnage from its depot out along the
    /// track to the edge (for the trains and the soot beside the line).
    fn freight(&mut self) {
        let ts = era::truck_share(self.year_f());
        for sg in self.net.segs.iter_mut().filter(|s| s.way == Way::Rail) {
            sg.vol *= 0.5;
        }
        let rail = Rail::new(self);
        let depots = rail.depots(self);
        let freight_depots = rail.freight_depots(self);
        let loads = rail.station_loads(self);
        let ports = self.ports();
        let mut add = vec![0.0f32; self.net.segs.len()];
        for p in &self.plots {
            let Some(b) = p.building else { continue };
            if b.zone() != Zone::Ind || b.occ == 0 {
                continue;
            }
            // Mills by a working port ship by water.
            if ports.iter().any(|&d| dist(d, p.centre) <= DEPOT_REACH) {
                continue;
            }
            let tons = b.occ as f32 * (1.0 - ts) * 0.5;
            let Some(&(_, n, on)) = freight_depots
                .iter()
                .filter(|(k, _, _)| dist(self.services[*k].centre(), p.centre) <= crate::rail::station_reach(&self.services[*k]))
                .min_by(|a, b| {
                    dist(self.services[a.0].centre(), p.centre).total_cmp(&dist(self.services[b.0].centre(), p.centre))
                })
            else {
                continue;
            };
            add[on] += tons * 0.5;
            rail.path_out(self, n, |s| add[s] += tons * 0.5);
        }
        // Passenger rail traffic along the track to road-connected passenger stations.
        for &(k, n, on) in &depots {
            if let Some((_, load)) = loads.iter().find(|&&(i, _)| i == k)
                && load.is_passenger
                && load.passengers > 0.0
            {
                let vol = load.passengers * 0.35;
                add[on] += vol * 0.5;
                rail.path_out(self, n, |s| add[s] += vol * 0.5);
            }
        }
        for (sg, a) in self.net.segs.iter_mut().zip(add) {
            sg.vol += a;
        }
    }

    /// Every household looks for work within the commuting time, nearest
    /// first, on foot or (car owners) by car; car trips load the roads.
    fn commute(&mut self, spots: &[Option<Spot>], mut works: Vec<Work>, st: &mut Stats, rng: &mut Rng) {
        let yf = self.year_f();
        let cs = era::car_share(yf);
        let era2 = self.year() >= era::SHIFT_YEAR;
        let g = crate::prof!("commute: graph", Graph::new_with_transit(&self.net, route::CAR_MIN, true, self.dept_budget(crate::finance::Dept::Transit)));
        let mut new_vol = vec![0.0f32; self.net.segs.len()];
        let mut new_trucks = vec![0.0f32; self.net.segs.len()];
        let mut riders = vec![0.0f32; self.net.segs.len()];
        let mut homes: Vec<usize> = (0..self.plots.len())
            .filter(|&k| spots[k].is_some() && self.plots[k].building.is_some_and(|b| b.zone() == Zone::Res && b.occ > 0 && !b.abandoned))
            .collect();
        rng.shuffle(&mut homes);
        let mut minutes_all = 0.0f32;
        for p in self.plots.iter_mut() {
            p.st.employed = 0;
            p.st.cars = 0;
            p.st.commute = 0.0;
            p.st.jobs = 0;
        }
        // Each household's workers: those with a car, and the rest.
        let mut pool = vec![(0u32, 0u32); self.plots.len()];
        for &h in &homes {
            let workers = self.plots[h].building.unwrap().occ as u32;
            let owners = rng.round(workers as f32 * cs).min(workers);
            pool[h] = (owners, workers - owners);
        }
        // What each household has found: (employed, by car, minutes).
        let mut found = vec![(0u32, 0u32, 0.0f32); self.plots.len()];
        // The town's services hire first, each from the nearest homes
        // within a commute of it (the oldest first).
        let hiring: Vec<usize> = (0..works.len()).filter(|&w| works[w].open > 0 && works[w].site.is_some_and(|k| self.services[k].kind.hires_first())).collect();
        for chunk in hiring.chunks(4 * crate::par::threads()) {
            // Each one's way to every home with anyone still looking, a
            // batch of them at a time across the cores: minutes on foot or
            // by streetcar, and by car. (Who is left to take is settled in
            // turn, below.)
            let seeking: Vec<(usize, Spot, bool)> = homes.iter().filter(|&&h| pool[h].0 + pool[h].1 > 0).map(|&h| (h, spots[h].unwrap(), pool[h].0 > 0)).collect();
            let penalty = |wk: &Work| if era2 && !wk.parking { PARKING_PENALTY } else { 0.0 };
            let ways = crate::prof!(
                "commute: service ways",
                crate::par::map(chunk.len(), 1, |i| {
                    let wk = &works[chunk[i]];
                    let (ws, pen) = (wk.spot, penalty(wk));
                    let mut seeds = Vec::new();
                    route::seeds_from(&g, ws, if cs > 0.0 { &[WALK, CAR, RIDE] } else { &[WALK, RIDE] }, &mut seeds);
                    let s = Search::run(&g, &seeds, COMMUTE_BUDGET);
                    let times: Vec<(f32, f32)> = seeking
                        .iter()
                        .map(|&(_, hs, own)| {
                            let wy = Way2::find(&g, &s, ws, hs, own, pen);
                            (wy.tt, wy.tc)
                        })
                        .collect();
                    let near = Nearest::new(&times, 2 * wk.open as usize + 64);
                    (s, times, near)
                })
            );
            // (Who is left in each of those homes, side by side.)
            let mut left: Vec<(u32, u32)> = seeking.iter().map(|&(h, _, _)| pool[h]).collect();
            // Who each takes on: the home, how many, with cars or without.
            let mut taken: Vec<Vec<(u32, u32, bool)>> = Vec::with_capacity(chunk.len());
            for (&w, (_, times, near)) in chunk.iter().zip(&ways) {
                let wk = &mut works[w];
                let mut takes = Vec::new();
                // Among its nearest homes first; if they haven't enough,
                // among them all (by how they stood before).
                let stood: Vec<(u32, (u32, u32))> = near.homes.iter().map(|&i| (i, left[i as usize])).collect();
                for all in [false, true] {
                    let below = if all { f32::INFINITY } else { near.below };
                    // (minutes, place in `seeking`, with a car)
                    let mut cand: Vec<(f32, u32, bool)> = Vec::new();
                    let mut put = |i: u32, (own, rest): (u32, u32)| {
                        let (tt, tc) = times[i as usize];
                        // Those without a car go first if they can get there
                        // (the others have more choice of work).
                        let walk = rest > 0 && tt <= COMMUTE_BUDGET;
                        if walk {
                            cand.push((tt, i, false));
                        }
                        if own > 0 && tt.min(tc) <= COMMUTE_BUDGET {
                            cand.push((if walk { tt + 1e-3 } else { tt.min(tc) }, i, true));
                        }
                    };
                    if all {
                        let mut first = stood.iter().peekable();
                        for (i, &l) in left.iter().enumerate() {
                            let l = first.next_if(|f| f.0 == i as u32).map_or(l, |f| f.1);
                            put(i as u32, l);
                        }
                    } else {
                        stood.iter().for_each(|&(i, l)| put(i, l));
                    }
                    for i in least_first(cand.iter().map(|c| c.0)) {
                        let (at, i, car) = cand[i];
                        if wk.open == 0 || at >= below {
                            break;
                        }
                        let left = &mut left[i as usize];
                        let have = if car { &mut left.0 } else { &mut left.1 };
                        let k = (*have).min(wk.open as u32);
                        if k == 0 {
                            continue;
                        }
                        *have -= k;
                        wk.open -= k as u16;
                        let (tt, tc) = times[i as usize];
                        let f = &mut found[seeking[i as usize].0];
                        f.0 += k;
                        if car && tc < tt {
                            f.1 += k;
                            f.2 += tc * k as f32;
                        } else {
                            f.2 += tt * k as f32;
                        }
                        takes.push((i, k, car));
                    }
                    if wk.open == 0 || near.below == f32::INFINITY {
                        break;
                    }
                }
                taken.push(takes);
            }
            // Their ways there load the roads and lines: worked out across
            // the cores, then put on in turn.
            let loads = crate::par::map(chunk.len(), 1, |i| {
                let wk = &works[chunk[i]];
                let (s, ws, pen) = (&ways[i].0, wk.spot, penalty(wk));
                let (mut cars, mut riding) = (Vec::new(), Vec::new());
                let (mut rode, mut walked) = (0, 0);
                for &(i, k, car) in &taken[i] {
                    let hs = seeking[i as usize].1;
                    let wy = Way2::find(&g, s, ws, hs, car, pen);
                    if car && wy.tc < wy.tt {
                        wy.load_car(&g, s, ws, hs, k, |x, n| cars.push((x as u32, n)));
                    } else if wy.load_transit(&g, s, ws, hs, k, |x, n| riding.push((x as u32, n))) {
                        rode += k;
                    } else {
                        walked += k;
                    }
                }
                (cars, riding, rode, walked)
            });
            for (cars, riding, rode, walked) in loads {
                cars.into_iter().for_each(|(x, n)| new_vol[x as usize] += n);
                riding.into_iter().for_each(|(x, n)| riders[x as usize] += n);
                st.transit_trips += rode;
                st.walk_trips += walked;
            }
            for (&(h, _, _), l) in seeking.iter().zip(left) {
                pool[h] = l;
            }
        }
        // Jobs still open (once there are none, the rest find nothing).
        let mut open: u32 = works.iter().map(|w| w.open as u32).sum();
        // Households by district (`districts`), the districts in the order
        // their first household came up. Each searches the roads once, from
        // the home nearest its middle (`rep`); its households take work
        // nearest first in turn, as each did on its own, each a little
        // further by the way it is from there. A district of one household
        // is that household on its own.
        let ds = crate::prof!("commute: districts", districts(&self.plots, &homes));
        let modes = |own: u32| if own > 0 { &[WALK, CAR, RIDE][..] } else { &[WALK, RIDE][..] };
        // Each district's search, a batch at a time across the cores (a
        // batch's searches held at once, so a big town's batch is small).
        let batch = (8_000_000 / (g.nodes * 3).max(1)).clamp(16, 256);
        for chunk in ds.chunks(batch) {
            let seeds: Vec<Option<route::Seeds>> = chunk
                .iter()
                .map(|d| {
                    let (own, rest) = d.homes.iter().fold((0, 0), |(o, r), &h| (o + pool[h].0, r + pool[h].1));
                    (own + rest > 0 && open > 0).then(|| {
                        let mut seeds = Vec::new();
                        route::seeds_from(&g, spots[d.rep].unwrap(), modes(own), &mut seeds);
                        seeds
                    })
                })
                .collect();
            let searches = crate::prof!("commute: home search", route::search_all(&g, &seeds, COMMUTE_BUDGET));
            for (d, s) in chunk.iter().zip(searches) {
                let sp = spots[d.rep].unwrap();
                let owners: u32 = d.homes.iter().map(|&h| pool[h].0).sum();
                // Each household's way to the district's home, on foot and
                // by car.
                let far = |h: usize| {
                    let x = dist(self.plots[h].centre, self.plots[d.rep].centre);
                    (x * route::WALK_MIN, x * route::CAR_MIN)
                };
                if let Some(s) = s.filter(|_| open > 0) {
                    #[cfg(feature = "prof")]
                    let t0 = std::time::Instant::now();
                    // Times to each workplace with jobs open: without a car
                    // (on foot or by streetcar) and by car, and how each
                    // comes in.
                    let mut cand: Vec<(usize, Way2)> = Vec::new();
                    for (w, wk) in works.iter().enumerate() {
                        if wk.open == 0 {
                            continue;
                        }
                        // Hunting for a place to leave the car.
                        let pen = if era2 && !wk.parking { PARKING_PENALTY } else { 0.0 };
                        let wy = Way2::find(&g, &s, sp, wk.spot, owners > 0, pen);
                        if wy.tt.min(wy.tc) <= COMMUTE_BUDGET {
                            cand.push((w, wy));
                        }
                    }
                    #[cfg(feature = "prof")]
                    crate::prof::add("commute: home finds", t0.elapsed().as_secs_f64());
                    // Car owners take the quickest way; the rest go on foot
                    // or by streetcar. (The district's households in turn:
                    // what each still seeks.)
                    let mut seek: Vec<(usize, u32)> = d.homes.iter().map(|&h| (h, pool[h].0)).collect();
                    let mut rem = owners;
                    // (Each workplace takes at least one: only the nearest as
                    // many as there are owners can be taken.)
                    let firsts = nearest_first(&cand, owners as usize, |c| [c.1.tt.min(c.1.tc), 0.0]);
                    let mut taken = 0;
                    for (w, c) in firsts.iter().map(|&i| &cand[i]) {
                        if rem == 0 {
                            break;
                        }
                        taken += 1;
                        let k = rem.min(works[*w].open as u32);
                        if k == 0 {
                            continue;
                        }
                        rem -= k;
                        works[*w].open -= k as u16;
                        open -= k;
                        let car = c.tc < c.tt;
                        share(&mut seek, k, |h, n| {
                            let (walk, drive) = far(h);
                            let f = &mut found[h];
                            f.0 += n;
                            if car {
                                f.1 += n;
                                f.2 += (c.tc + drive) * n as f32;
                            } else {
                                f.2 += (c.tt + walk) * n as f32;
                            }
                        });
                        if car {
                            c.load_car(&g, &s, sp, works[*w].spot, k, |x, n| new_vol[x] += n);
                        } else if c.load_transit(&g, &s, sp, works[*w].spot, k, |x, n| riders[x] += n) {
                            st.transit_trips += k;
                        } else {
                            st.walk_trips += k;
                        }
                    }
                    // Owners left over go on foot too.
                    for (h, n) in seek.iter_mut() {
                        *n += pool[*h].1;
                    }
                    let mut rem: u32 = seek.iter().map(|x| x.1).sum();
                    // (Those the car owners filled take no one now: past
                    // them, each takes at least one. Ties go as the car
                    // owners had them.)
                    for (w, c) in nearest_first(&cand, rem as usize + taken, |c| [c.1.tt, c.1.tt.min(c.1.tc)]).into_iter().map(|i| &cand[i]) {
                        if rem == 0 || c.tt > COMMUTE_BUDGET {
                            break;
                        }
                        let k = rem.min(works[*w].open as u32);
                        if k == 0 {
                            continue;
                        }
                        rem -= k;
                        works[*w].open -= k as u16;
                        open -= k;
                        share(&mut seek, k, |h, n| {
                            let f = &mut found[h];
                            f.0 += n;
                            f.2 += (c.tt + far(h).0) * n as f32;
                        });
                        if c.load_transit(&g, &s, sp, works[*w].spot, k, |x, n| riders[x] += n) {
                            st.transit_trips += k;
                        } else {
                            st.walk_trips += k;
                        }
                    }
                }
                for &h in &d.homes {
                    let (employed, cars, minutes) = found[h];
                    st.car_trips += cars;
                    minutes_all += minutes;
                    let p = &mut self.plots[h].st;
                    p.employed = employed as u16;
                    p.cars = cars as u16;
                    p.commute = if employed > 0 { minutes / employed as f32 } else { 0.0 };
                    st.employed += employed;
                }
            }
        }
        st.avg_commute = if st.employed > 0 { minutes_all / st.employed as f32 } else { 0.0 };
        st.employed += self.relief_jobs();
        // Who came to work.
        for wk in &works {
            let filled = wk.jobs - wk.open;
            if let Some(k) = wk.plot
                && let Some(b) = self.plots[k].building.as_mut()
            {
                b.occ = filled;
                self.plots[k].st.jobs = wk.jobs;
            }
            if let Some(k) = wk.site {
                self.services[k].staff = filled;
            }
        }
        // The jobs nobody took, and the mills' jobs against what they hold.
        st.open_jobs = works.iter().map(|w| w.open as u32).sum();
        for wk in &works {
            if let Some(b) = wk.plot.and_then(|k| self.plots[k].building)
                && b.zone() == Zone::Ind
            {
                st.mill_jobs[0] += wk.jobs as u32;
                st.mill_jobs[1] += b.cap as u32;
            }
        }
        // Trucks: works ship by road to the map's edge, by whichever road
        // in is quickest.
        let ts = era::truck_share(yf);
        let outs: Vec<Spot> = self.ways_out().into_iter().filter_map(|p| route::spot_near(&self.net, p, 1.0)).collect();
        if ts > 0.0 && !outs.is_empty() {
            let mut seeds = Vec::new();
            for &sp in &outs {
                route::seeds_from(&g, sp, &[CAR], &mut seeds);
            }
            let s = Search::run(&g, &seeds, 1e6);
            for wk in &works {
                let Some(k) = wk.plot else { continue };
                let Some(b) = self.plots[k].building else { continue };
                let trucks = b.occ as f32 * if b.zone() == Zone::Ind { 0.2 } else { 0.06 } * ts;
                let (t, at_a) = s.to_spot(&g, wk.spot, CAR);
                if t.is_finite() && trucks > 0.0 {
                    let (a, bn) = g.ends[wk.spot.seg];
                    let mut load = |x: usize, f: f32| {
                        new_vol[x] += trucks * 1.5 * f;
                        new_trucks[x] += trucks * 1.5 * f;
                    };
                    load(wk.spot.seg, if at_a { wk.spot.f } else { 1.0 - wk.spot.f });
                    let (from, _) = s.trace(&g, if at_a { a } else { bn }, CAR, |x, _| load(x, 1.0));
                    // The stretch to the edge it left by.
                    if let Some(sp0) = outs.iter().find(|o| g.ends[o.seg].0 == from || g.ends[o.seg].1 == from) {
                        let e = sp0.seg;
                        load(e, if from == g.ends[e].0 { sp0.f } else { 1.0 - sp0.f });
                    }
                }
            }
        }
        for ((sg, v), t) in self.net.segs.iter_mut().zip(new_vol).zip(new_trucks) {
            if sg.way.is_road() {
                sg.vol = 0.5 * sg.vol + 0.5 * v;
                sg.trucks = 0.5 * sg.trucks + 0.5 * t;
            }
        }
        for (sg, r) in self.net.segs.iter_mut().zip(riders) {
            sg.riders = 0.5 * sg.riders + 0.5 * r;
        }
    }

    /// Services cover the plots their crews reach in time (parks: those
    /// near), less as they're stretched or short of staff.
    #[cfg(test)]
    fn cover(&mut self, site_spots: &[Option<Spot>]) {
        let plot_spots: Vec<Option<Spot>> =
            self.plots.iter().map(|p| if p.st.linked { route::spot_near(&self.net, lerp(p.front[0], p.front[1], 0.5), 1.6) } else { None }).collect();
        self.cover_from(site_spots, &plot_spots);
    }

    /// `cover`, with where each linked plot meets the roads (`None` for the
    /// rest).
    pub(crate) fn cover_from(&mut self, site_spots: &[Option<Spot>], plot_spots: &[Option<Spot>]) {
        for p in self.plots.iter_mut() {
            let s = &mut p.st;
            (s.police, s.fire, s.school, s.health, s.park, s.college) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            s.served.ladders = 0.0;
        }
        let car_min = if self.year() < era::SHIFT_YEAR { route::HORSE_MIN } else { route::CAR_MIN };
        let g = Graph::new_with_transit(&self.net, car_min, false, self.dept_budget(crate::finance::Dept::Transit));
        // Plots by where they stand, and by the way they front: a service
        // looks only at those it could reach (in the same order).
        let centres: Vec<Option<P>> = self.plots.iter().map(|p| Some(p.centre)).collect();
        let near = crate::near::Points::new(&centres, 4.0);
        let mut by_seg: Vec<Vec<usize>> = vec![Vec::new(); self.net.segs.len()];
        for (j, ps) in plot_spots.iter().enumerate() {
            if let Some(ps) = ps {
                by_seg[ps.seg].push(j);
            }
        }
        let mut cand = Vec::new();
        // The services that go out by road, where they set out and how well
        // they're kept up.
        let mut out: Vec<(usize, Spot, f32)> = Vec::new();
        for (k, site) in self.services.iter().enumerate() {
            let Some(sp) = site_spots[k] else { continue };
            if site.kind.staff() == 0 {
                continue;
            }
            let staffing = site.staff as f32 / site.staff_needed() as f32
                * self.dept_budget(crate::finance::service_dept(site.kind))
                * crate::modern::BEHIND_EFF[self.behind(k).min(2) as usize]
                * (1.0 - crate::wear::WORN_SERVICE * site.wear);
            if staffing <= 0.0 {
                continue;
            }
            // A park laid out over an area lifts the plots around it, the
            // further the bigger it is, from its edge (`parks`).
            // (Each kind does most for its own: `parks::weight`.)
            if crate::parks::is_area(site.kind) {
                let r = crate::parks::edge_reach(site.kind, site.area());
                near.around(site.centre(), r + 0.5 * site.wide().hypot(site.deep()), &mut cand);
                for &j in &cand {
                    let p = &mut self.plots[j];
                    let d = crate::ground::poly_distance(&site.corners, p.centre).max(0.0);
                    if d < r {
                        p.st.park = p.st.park.max(staffing * (1.0 - d / r) * crate::parks::weight(site.kind, p.zone));
                    }
                }
                continue;
            }
            if site.kind == Service::Park {
                let c = site.centre();
                near.around(c, 4.0, &mut cand);
                for &j in &cand {
                    let p = &mut self.plots[j];
                    let d = dist(p.centre, c);
                    if d < 4.0 {
                        p.st.park = p.st.park.max(staffing * (1.0 - d / 4.0));
                    }
                }
                continue;
            }
            if site.kind == Service::College {
                let (c, r) = (site.centre(), crate::services::COLLEGE_RADIUS);
                near.around(c, r, &mut cand);
                for &j in &cand {
                    let p = &mut self.plots[j];
                    let d = dist(p.centre, c);
                    if d <= r {
                        p.st.college = p.st.college.max(staffing * (1.0 - d / (r + 1.0)));
                    }
                }
                continue;
            }
            if site.kind.reach() <= 0.0 {
                continue;
            }
            out.push((k, sp, staffing));
        }
        let mut at_work: Vec<(Service, f32, f32, crate::sizes::AtWork)> = crate::par::map(out.len(), 4, |i| {
            let (k, sp, staffing) = out[i];
            let site = &self.services[k];
            let mut cand = Vec::new();
            let limit = site.reach();
            let ladders = crate::needs::behind_height(self.behind(k));
            let mut seeds = Vec::new();
            route::seeds_from(&g, sp, &[CAR], &mut seeds);
            let s = Search::run(&g, &seeds, limit);
            // Plots on a way with an end the crews reach, or on theirs
            // (the rest are out of reach).
            for (w, on) in by_seg.iter().enumerate() {
                let (a, b) = g.ends[w];
                if w == sp.seg || s.at(a, CAR) <= limit || s.at(b, CAR) <= limit {
                    cand.extend_from_slice(on);
                }
            }
            cand.sort_unstable();
            let mut reached: Vec<(usize, f32)> = Vec::new();
            for &j in &cand {
                let Some(ps) = &plot_spots[j] else { continue };
                let (mut t, _) = s.to_spot(&g, *ps, CAR);
                if ps.seg == sp.seg {
                    t = t.min((ps.f - sp.f).abs() * g.cost[sp.seg][CAR]);
                }
                if t <= limit {
                    reached.push((j, t));
                }
            }
            let reached = reached.into_iter().map(|(j, t)| (j, 1.0 - 0.5 * t / limit)).collect();
            // (A sanatorium's beds don't run short.)
            let people = if site.kind == Service::Sanatorium { None } else { site.people() };
            (site.kind, staffing, ladders, crate::sizes::AtWork { people, reached })
        });
        // Those of a kind share the people they reach between them.
        for kind in [Service::Police, Service::Fire, Service::School, Service::Hospital, Service::Sanatorium] {
            let load: Vec<f32> = self
                .plots
                .iter()
                .map(|p| {
                    p.building.map_or(0.0, |b| match (kind, b.zone()) {
                        (Service::School, Zone::Res) => b.occ as f32 * crate::sizes::PUPILS,
                        (Service::School, _) => 0.0,
                        // The sick are looked after from home.
                        (Service::Hospital, z) if z != Zone::Res => 0.0,
                        _ => b.occ as f32,
                    })
                })
                .collect();
            let (mine, rest): (Vec<_>, Vec<_>) = at_work.into_iter().partition(|w| w.0 == kind);
            at_work = rest;
            let (info, sites): (Vec<_>, Vec<_>) = mine.into_iter().map(|(_, s, l, w)| ((s, l), w)).unzip();
            let eff = crate::sizes::share_out(&sites, &load);
            for (((staffing, ladders), w), e) in info.into_iter().zip(sites).zip(eff) {
                let e = staffing * e * if kind == Service::Sanatorium { crate::civic::SANATORIUM_CARE } else { 1.0 };
                for (j, near) in w.reached {
                    let st = &mut self.plots[j].st;
                    let slot = match kind {
                        Service::Police => &mut st.police,
                        Service::Fire => {
                            st.served.ladders = st.served.ladders.max(ladders);
                            &mut st.fire
                        }
                        Service::School => &mut st.school,
                        _ => &mut st.health,
                    };
                    *slot = slot.max(e * near);
                }
            }
        }
        // Parks on plots: neighbouring ones are one park, reaching the
        // further the bigger it is; always up to date, kept as the
        // civic budget allows.
        let strength = self.dept_budget(crate::finance::Dept::Civic);
        for park in self.green_parks() {
            let r = crate::plots::green_reach(park.iter().map(|&k| self.plots[k].area()).sum());
            let at: Vec<P> = park.iter().map(|&k| self.plots[k].centre).collect();
            let mut all = Vec::new();
            for &q in &at {
                near.around(q, r, &mut cand);
                all.extend_from_slice(&cand);
            }
            all.sort_unstable();
            all.dedup();
            for &j in &all {
                let p = &mut self.plots[j];
                let d = at.iter().map(|&q| dist(p.centre, q)).fold(f32::MAX, f32::min);
                if d < r {
                    p.st.park = p.st.park.max(strength * (1.0 - d / r));
                }
            }
        }
    }

    /// Access (to work, or to customers and hands), pollution, congestion
    /// and how much people want to be on each plot.
    /// Work out each plot's desirability for the week, and what held it
    /// down most (`PlotState::drags`).
    fn desirability(&mut self, spots: &[Option<Spot>], idx: &crate::near::Tick) {
        let yf = self.year_f();
        let cs = era::car_share(yf);
        let era2 = self.year() >= era::SHIFT_YEAR;
        let food = self.food();
        let plain = if self.utilities.floods_total > 0 { self.floodplain(crate::utilities::FLOOD_REACH, 0.0) } else { vec![false; self.plots.len()] };
        let g = Graph::new_with_transit(&self.net, route::CAR_MIN, true, self.dept_budget(crate::finance::Dept::Transit));
        let seeds_of = |want_res: bool| {
            let mut seeds = Vec::new();
            for (k, p) in self.plots.iter().enumerate() {
                let Some(sp) = spots[k] else { continue };
                let Some(b) = p.building else { continue };
                let is_res = b.zone() == Zone::Res;
                if is_res == want_res && b.occ > 0 {
                    route::seeds_from(&g, sp, &[WALK, CAR, RIDE], &mut seeds);
                }
            }
            seeds
        };
        let mut job_seeds = seeds_of(false);
        for (k, s) in self.services.iter().enumerate() {
            if s.staff > 0
                && let Some(sp) = idx.ways.spot_near(&self.net, lerp(s.corners[0], s.corners[1], 0.5), 1.6)
            {
                let _ = k;
                route::seeds_from(&g, sp, &[WALK, CAR, RIDE], &mut job_seeds);
            }
        }
        let home_seeds = seeds_of(true);
        let to_jobs = (!job_seeds.is_empty()).then(|| Search::run(&g, &job_seeds, ACCESS_MINUTES));
        let to_homes = (!home_seeds.is_empty()).then(|| Search::run(&g, &home_seeds, ACCESS_MINUTES));
        let time = |s: &Option<Search>, sp: Spot| -> f32 {
            let Some(s) = s else { return f32::INFINITY };
            let tw = s.transit_to_spot(&g, sp).0.min(1e3);
            let tc = s.to_spot(&g, sp, CAR).0.min(1e3);
            (1.0 - cs) * tw + cs * tw.min(tc)
        };
        // Pollution from mills (`mill_smoke`; and, in the motor age, busy
        // roads).
        // A steel works' smoke reaches further (its furnaces run regardless).
        let steel: Vec<(P, f32)> =
            self.services.iter().filter(|s| s.kind == Service::SteelWorks && s.staff > 0).map(|s| (s.centre(), 1.1 * (0.4 + 0.6 * s.staff as f32 / Service::SteelWorks.staff() as f32))).collect();
        let plants = self.plant_smoke();
        let power_matters = [Zone::Res, Zone::Com, Zone::Ind, Zone::Farm].map(|z| self.power_matters(z));
        let school_matters = ((yf - SCHOOL_YEAR) / 15.0).clamp(0.0, 1.0) * (1.0 + 0.6 * ((yf - era::POSTWAR_YEAR as f32) / 40.0).clamp(0.0, 1.0));
        let res_tax_pen = tax_drag(self.res_tax_felt());
        let biz_tax_pen = tax_drag(self.biz_tax_felt());
        let backward = self.backwardness();
        let rail_desir = Rail::new(self);
        let pass_near: Vec<P> = rail_desir
            .passenger_depots(self)
            .into_iter()
            .filter_map(|(k, _, _)| {
                let s = &self.services[k];
                route::spot_near(&self.net, lerp(s.corners[0], s.corners[1], 0.5), 1.6).map(|_| s.centre())
            })
            .collect();
        let freight_noise: Vec<(P, f32)> = self
            .services
            .iter()
            .filter(|s| s.kind.is_freight_station())
            .map(|s| (s.centre(), (4.0 * s.further()).min(6.0)))
            .collect();
        self.update_crime();
        let fresh = crate::par::map(self.plots.len(), 128, |k| {
            let mut near = Vec::new();
            let p = &self.plots[k];
            let zone = p.zone.or(p.building.map(|b| b.zone()))?;
            // The mills within 5 (by the index: the same ones, in the same
            // order, as going through them all).
            idx.built.around(p.centre, 5.0, &mut near);
            let mut poll: f32 = near
                .iter()
                .filter_map(|&j| mill_smoke(&self.plots[j]))
                .map(|(c, s)| {
                    let d = dist(c, p.centre);
                    if d <= 5.0 { s * (1.0 - d / 6.0) } else { 0.0 }
                })
                .sum();
            poll += steel.iter().map(|&(c, s)| {
                let d = dist(c, p.centre);
                if d <= 7.0 { s * (1.0 - d / 8.0) } else { 0.0 }
            }).sum::<f32>();
            let r = crate::power::SMOKE_REACH;
            poll += plants.iter().map(|&(c, s)| {
                let d = dist(c, p.centre);
                if d <= r { s * (1.0 - d / (r + 1.0)) } else { 0.0 }
            }).sum::<f32>();
            let (access, congestion) = match spots[k] {
                Some(sp) => {
                    let t = time(if zone == Zone::Res { &to_jobs } else { &to_homes }, sp);
                    let sg = &self.net.segs[sp.seg];
                    let jam = route::congestion_factor(sg.vol, route::capacity_of(sg));
                    if era2 && sg.vol > 1.0 {
                        poll += 0.12 * (sg.vol / route::capacity_of(sg)).min(2.0);
                    }
                    ((1.0 - t / ACCESS_MINUTES).clamp(0.0, 1.0), ((jam - 1.0) / 3.0).clamp(0.0, 1.0) * 0.3)
                }
                None => (0.0, 0.0),
            };
            if idx.ways.nearest_on(&self.net, p.centre, 1.5, |s| s.way == Way::Rail && s.vol > 0.5).is_some() {
                poll += 0.05; // soot from the freight trains
            }
            let pollution = poll.min(1.0);
            let st = p.st;
            let (cond, emp) = match p.building {
                Some(b) if zone == Zone::Res && b.occ > 0 => (b.condition, st.employed as f32 / b.occ as f32),
                Some(b) => (b.condition, 1.0),
                None => (1.0, 1.0),
            };
            let mut access = access;
            // What holds it down (alongside the sum, which is as it was):
            // what it lacks of the reach and repair that make up most of
            // it, and each thing taken off.
            let mut why = [0.0f32; Drag::COUNT];
            if zone == Zone::Res && p.building.is_some_and(|b| b.occ > 0) {
                why[Drag::Reach as usize] += 0.175 * (1.0 - access);
                why[Drag::Work as usize] += 0.175 * (1.0 - emp * spots[k].is_some() as u8 as f32);
                access = 0.5 * access + 0.5 * emp * spots[k].is_some() as u8 as f32;
            }
            if zone == Zone::Ind {
                access *= 0.3 + 0.7 * st.freight;
            }
            if !(zone == Zone::Res && p.building.is_some_and(|b| b.occ > 0)) {
                why[Drag::Reach as usize] += 0.35 * (1.0 - access);
            }
            let mut d = 0.2 + 0.35 * access + 0.25 * cond - 0.6 * pollution - congestion - 0.6 * st.crime;
            why[Drag::Repair as usize] += 0.25 * (1.0 - cond);
            why[Drag::Smoke as usize] += if zone == Zone::Ind { 0.1 } else { 0.6 } * pollution; // a mill minds it less (below)
            why[Drag::Traffic as usize] += congestion;
            why[Drag::Crime as usize] += 0.6 * st.crime;
            d += 0.05 * st.police + 0.03 * st.fire + 0.12 * st.park + 0.03 * st.health + 0.08 * st.college;
            let tdrag = if zone == Zone::Res { res_tax_pen } else { biz_tax_pen };
            d -= tdrag;
            why[Drag::Tax as usize] += tdrag.max(0.0);
            if zone == Zone::Res {
                d += 0.10 * school_matters * st.school;
                if p.building.is_some_and(|b| b.kind == BKind::Detached) && st.school < 0.3 {
                    d -= 0.06 * school_matters;
                    why[Drag::School as usize] += 0.06 * school_matters;
                }
                let h = self.map.height(p.centre) - crate::water::SHORE;
                d += VIEW_HILL * (h / 2.0).clamp(0.0, 1.0);
                let near_water = (0..8).any(|i| {
                    let a = i as f32 * std::f32::consts::FRAC_PI_4;
                    [1.0f32, 2.0].iter().any(|r| wet(&self.map.ground, add(p.centre, [a.cos() * r, a.sin() * r])))
                });
                if near_water {
                    d += VIEW_WATER;
                }
            }
            if era2 {
                let strength = cs / 0.7;
                let parking = self.home_garage(k) || self.car_ready_in(p.centre, spots[k].map(|s| s.seg), idx);
                // Street parking out front: room for some of the cars (all,
                // where there are spaces enough).
                let kerb = spots[k].map_or(0.0, |sp| self.net.segs[sp.seg].kerb.room_for(zone));
                let cars = match p.building.map(|b| b.kind) {
                    Some(k) if k.car_obsolete() => strength * if parking { 0.04 } else { 0.22 - 0.18 * kerb },
                    Some(BKind::Detached) => -0.05,
                    Some(BKind::Cottage) => -0.03, // a yard with room for the car
                    Some(BKind::Store) if !parking => 0.1 * strength * (1.0 - kerb),
                    _ => 0.0,
                };
                d -= cars;
                why[Drag::Cars as usize] += cars.max(0.0);
                // Drivers stop at the shops they can park outside.
                if zone == Zone::Com && p.building.is_some() {
                    d += crate::kerb::KERB_SHOP * strength * kerb;
                }
            }
            if zone == Zone::Ind {
                d += 0.5 * pollution;
            }
            // The street out front: paved streets are cleaner in the horse
            // age; in the motor age dirt and setts are a nuisance.
            if let Some(sp) = spots[k] {
                let surf = self.net.segs[sp.seg].surface();
                if era2 {
                    let x = crate::modern::SURFACE_DESIR[surf as usize] * (cs / 0.7).min(1.0);
                    d -= x;
                    why[Drag::Street as usize] += x;
                } else if surf >= crate::modern::SETTS {
                    d += 0.02;
                }
            }
            // Potholes out front; malls drain main street, dead ones
            // blight, town centres lift.
            if let Some(sp) = spots[k] {
                let x = crate::wear::WORN_DESIR * self.net.segs[sp.seg].wear;
                d -= x;
                why[Drag::Potholes as usize] += x;
            }
            let mall = self.mall_desir(p.centre, zone);
            d += mall;
            why[Drag::Mall as usize] += (-mall).max(0.0);
            let (landmark, civic) = (self.landmark_desir(p.centre), self.civic_desir(p.centre, zone));
            // Passenger stations lift nearby shops; freight depots are noisy for homes right beside them.
            let mut rail_adj = 0.0f32;
            if zone == Zone::Com
                && let Some(near_d) = pass_near.iter().map(|&c| dist(c, p.centre)).min_by(f32::total_cmp)
                && near_d < 6.0
            {
                rail_adj += 0.10 * (1.0 - near_d / 6.0);
            }
            if zone == Zone::Res {
                for &(fc, r) in &freight_noise {
                    let df = dist(fc, p.centre);
                    if df < r {
                        rail_adj -= 0.14 * (1.0 - df / r);
                    }
                }
            }
            d += landmark;
            d += civic;
            d += rail_adj;
            why[Drag::Nearby as usize] += (-(landmark + civic + rail_adj)).max(0.0);
            // A town that has fallen behind the times loses families and trade.
            if matches!(zone, Zone::Res | Zone::Com) {
                d -= crate::modern::BACKWARD_DESIR * backward;
                why[Drag::Behind as usize] += crate::modern::BACKWARD_DESIR * backward;
            }
            // A streetcar out front in the horse age, or a bus line out front later.
            if !era2 && spots[k].is_some_and(|sp| self.net.segs[sp.seg].tram) {
                d += 0.08;
            } else if spots[k].is_some_and(|sp| self.net.segs[sp.seg].bus) {
                d += 0.05;
            }
            // Food brought in dear by rail while the farms can't feed the town.
            if zone == Zone::Res {
                d -= crate::farms::FOOD_PENALTY * (1.0 - food.1) * food.2;
                why[Drag::Food as usize] += crate::farms::FOOD_PENALTY * (1.0 - food.1) * food.2;
            }
            // Piped water sells a house; by the motor age people expect it.
            let pst = &self.plots[k].st;
            d += 0.05 * pst.water;
            if era2 && zone == Zone::Res {
                d -= 0.05 * (1.0 - pst.water);
                why[Drag::Water as usize] += 0.05 * (1.0 - pst.water);
            }
            // From 1900 a building wants electric power (mills later).
            let want = power_matters[match zone { Zone::Res => 0, Zone::Com => 1, Zone::Ind => 2, Zone::Farm => 3 }];
            if want > 0.0 {
                let cost = if zone == Zone::Ind { crate::power::UNPOWERED_DESIR_MILL } else { crate::power::UNPOWERED_DESIR };
                d -= want * cost * (1.0 - pst.power.min(1.0));
                why[Drag::Power as usize] += want * cost * (1.0 - pst.power.min(1.0));
            }
            // Runway noise; fly-in living by an airfield.
            let air = self.air_desir(self.plots[k].centre, zone);
            d += air;
            why[Drag::Runway as usize] += (-air).max(0.0);
            if pst.sick > 0 {
                d -= 0.15;
                why[Drag::Sickness as usize] += 0.15;
            }
            if plain[k] {
                // Once the river has risen, people remember where it went.
                d -= crate::utilities::FLOODPLAIN_PENALTY;
                why[Drag::Floodplain as usize] += crate::utilities::FLOODPLAIN_PENALTY;
            }
            Some((access, pollution, congestion, d.clamp(0.0, 1.0), Drag::biggest(&why)))
        });
        for (p, f) in self.plots.iter_mut().zip(fresh) {
            if let Some(f) = f {
                (p.st.access, p.st.pollution, p.st.congestion, p.st.desir, p.st.drags) = f;
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn land_value(&mut self) {
        let idx = crate::near::Tick::new(self);
        let fronts: Vec<Option<Spot>> = self.plots.iter().map(|p| idx.ways.spot_near(&self.net, lerp(p.front[0], p.front[1], 0.5), 1.6)).collect();
        self.land_value_from(&fronts, &idx);
    }

    /// `land_value`, with where each plot meets the roads and the tick's
    /// index.
    fn land_value_from(&mut self, spots: &[Option<Spot>], idx: &crate::near::Tick) {
        let s = &self.town.stats;
        let pop = s.pop as f32;
        let town = 0.2 * (pop / 2500.0).min(1.0) + 0.15 * ((pop - 2500.0) / 10000.0).clamp(0.0, 1.0);
        let shortage = (((s.jobs as f32 - s.employed as f32) - (pop - s.employed as f32)) / 150.0).clamp(0.0, 1.0);
        let pressure = 0.25 * (self.town.housing_demand / (0.1 * pop).max(20.0)).clamp(0.0, 1.0);
        let rail = Rail::new(self);
        let depots: Vec<P> = rail.passenger_depots(self).iter().map(|d| self.services[d.0].centre()).collect();
        let values = crate::par::map(self.plots.len(), 256, |k| {
            let mut near = Vec::new();
            let p = &self.plots[k];
            if p.zone.is_none() && p.building.is_none() {
                return None;
            }
            let mut v = town + pressure + 0.2 * (p.st.desir - 0.5);
            // By the depot, and on (or near) a streetcar line.
            if let Some(d) = depots.iter().map(|&d| dist(d, p.centre)).min_by(f32::total_cmp)
                && d < 8.0
            {
                v += (0.35 + 0.15 * shortage) * (1.0 - d / 8.0);
            }
            if spots[k].is_some_and(|sp| self.net.segs[sp.seg].tram) {
                v += 0.25;
            } else if spots[k].is_some_and(|sp| self.net.segs[sp.seg].bus) {
                v += 0.16;
            } else if idx.ways.nearest_on(&self.net, p.centre, 2.5, |s| s.tram || s.bus).is_some() {
                v += 0.12;
            }
            let (mut shops, mut mills, mut homes, mut crowd) = (0.0f32, false, 0.0f32, 0.0f32);
            // The standing buildings within 3.5, in plot order (by the
            // index: the same ones, in the same order, as going through all).
            idx.built.around(p.centre, 3.5, &mut near);
            for &j in &near {
                let Some(b) = self.plots[j].building.filter(|b| !b.abandoned) else { continue };
                let (c, kind) = (self.plots[j].centre, b.kind);
                let d = dist(c, p.centre);
                if d < 0.3 || d > 3.5 {
                    continue;
                }
                match kind.zone() {
                    Zone::Com => shops += 1.0,
                    Zone::Ind => mills = true,
                    Zone::Res if d <= 2.5 => homes += 1.0,
                    _ => {}
                }
                if d <= 2.5 {
                    crowd += kind.crowding() * if d <= 1.5 { 1.0 } else { 0.6 };
                }
            }
            v += (0.05 * shops).min(0.2);
            if mills {
                v += 0.1 + 0.3 * shortage;
            }
            v += (0.025 * homes).min(0.3);
            v -= (CROWD_LV * crowd).min(CROWD_LV_MAX);
            v += self.civic_value(p.centre);
            // Parks over an area, by what the plot is (`parks::weight`).
            v += self.area_parks_at(p.centre, p.zone).1;
            if self.kept_as_built(k) {
                v += crate::civic::HISTORIC_VALUE;
            }
            Some(v.max(0.0))
        });
        for (p, v) in self.plots.iter_mut().zip(values) {
            if let Some(v) = v {
                p.st.land_value = v;
            }
        }
    }

    /// Homes with room, best first.
    fn vacancies(&self, min: f32) -> Vec<(usize, f32)> {
        let mut v: Vec<(usize, f32)> = (0..self.plots.len())
            .filter(|&k| {
                let p = &self.plots[k];
                p.st.desir >= min && p.st.linked && p.building.is_some_and(|b| b.zone() == Zone::Res && !b.abandoned && b.occ < b.cap)
            })
            .map(|k| (k, self.plots[k].st.desir))
            .collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v
    }

    pub fn population(&self) -> u32 {
        self.plots.iter().filter_map(|p| p.building).filter(|b| matches!(b.zone(), Zone::Res | Zone::Farm) && !b.abandoned).map(|b| b.occ as u32).sum()
    }

    /// Where a new mill can send its goods away: near a live station or a
    /// working port, until the lorries carry enough; `None` when they do,
    /// and a mill can go anywhere on the roads. (A crowded station still
    /// takes a new mill's goods, if fewer of them: keeping mills away from
    /// one too left the jobless nothing to wait for but more stations.)
    pub(crate) fn mill_sites(&self) -> Option<Vec<(P, f32)>> {
        if era::truck_share(self.year_f()) >= 0.3 {
            return None;
        }
        let rail = Rail::new(self);
        let mut out: Vec<(P, f32)> = rail.freight_depots(self).iter().map(|&(k, _, _)| (self.services[k].centre(), crate::rail::station_reach(&self.services[k]))).collect();
        out.extend(self.ports().into_iter().map(|p| (p, DEPOT_REACH)));
        Some(out)
    }

    /// People leave (out of work, unhappy homes) and move up within
    /// town; then newcomers.
    fn migration(&mut self, st: &mut Stats, rng: &mut Rng) {
        for k in 0..self.plots.len() {
            let p = &self.plots[k];
            let Some(b) = p.building else { continue };
            if b.zone() != Zone::Res || b.occ == 0 {
                continue;
            }
            let unemployed = (b.occ - p.st.employed.min(b.occ)) as f32;
            let tax_leave = (self.res_tax_felt() - 13.0).max(0.0).powi(2) * 0.004;
            let leave = if p.st.desir < 0.3 { (0.3 - p.st.desir) * 0.5 } else { 0.0 } + tax_leave;
            let x = unemployed * 0.06 + b.occ as f32 * (leave + (-self.town.growth.rate).max(0.0) / crate::calendar::WEEKS as f32);
            let n = rng.round(x).min(b.occ as u32) as u16;
            self.plots[k].building.as_mut().unwrap().occ -= n;
            st.departures += n as u32;
        }
        let mut vac = self.vacancies(0.3);
        if let Some(&(_, top)) = vac.first() {
            for k in 0..self.plots.len() {
                let d = self.plots[k].st.desir;
                let Some(b) = self.plots[k].building else { continue };
                if b.zone() != Zone::Res || b.occ == 0 || d > top - 0.2 {
                    continue;
                }
                let mut n = rng.round(b.occ as f32 * 0.05) as u16;
                for (j, dj) in vac.iter_mut() {
                    if n == 0 || *dj < d + 0.2 {
                        break;
                    }
                    if *j == k {
                        continue;
                    }
                    let bj = self.plots[*j].building.as_mut().unwrap();
                    let m = (bj.cap - bj.occ).min(n);
                    bj.occ += m;
                    n -= m;
                    self.plots[k].building.as_mut().unwrap().occ -= m;
                }
            }
        }
        self.arrivals(st, rng);
    }

    fn arrivals(&mut self, st: &mut Stats, rng: &mut Rng) {
        let yf = self.year_f();
        let econ = era::economy(yf);
        let vac = self.vacancies(0.3);
        let pop = self.population() as f32;
        let jobs: f32 = self
            .plots
            .iter()
            .filter_map(|p| {
                let b = p.building?;
                match b.zone() {
                    Zone::Ind if !b.abandoned => {
                        Some((b.cap as f32 * p.st.freight.max(0.15) * (0.5 + 0.5 * b.condition) * (0.7 + 0.3 * econ)).min(b.cap as f32))
                    }
                    Zone::Com if !b.abandoned => Some(b.cap as f32),
                    _ => None,
                }
            })
            .sum::<f32>()
            + (0..self.services.len()).map(|k| self.site_jobs(k) as f32).sum::<f32>();
        let employed = self.plots.iter().map(|p| p.st.employed as f32).sum::<f32>();
        let open = jobs - employed;
        let unemployed = pop - employed;
        // Open jobs draw people to a hamlet as fast as they can come; to a
        // town, no faster than `OPEN_JOBS_DRAW` times its yearly rate (or
        // mills and newcomers, each following the other, would double it
        // in a year or two).
        let yearly = self.town.growth.newcomers(pop, (crate::calendar::WEEKS * STEPS_PER_WEEK) as f32);
        let pull = ((open - unemployed) * 0.15).max(0.0);
        let pull = pull + (pull.min(OPEN_JOBS_DRAW * yearly) - pull) * Game::grown(pop);
        let base = (if self.year() < 1895 { 8.0 } else { 3.0 } + era::baby_boom(yf) + 3.0 * self.colleges() as f32 + self.civic_arrivals()) * econ;
        // The frontier fills a hamlet whatever it offers; a town has to
        // draw its people (`growth`), and in good times makes up for those
        // who leave.
        let grow = &self.town.growth;
        let drawn = (grow.rate / FULL_DRAW).clamp(0.0, 1.0);
        let base = base * (1.0 - Game::grown(pop) * (1.0 - drawn));
        let scaled = (yearly + st.departures as f32 * drawn / STEPS_PER_WEEK as f32) * self.civic_appeal();
        let res_felt = self.res_tax_felt();
        let draw = (1.0 - (res_felt - BASE_TAX_PCT) * TAX_ARRIVALS_PER_PT - 0.015 * (res_felt - 12.0).max(0.0).powi(2)).clamp(0.25, 1.25);
        let work = jobless_draw(unemployed.max(0.0) / pop.max(JOBLESS_TOWN));
        let rail_eff = Rail::new(self).rail_passenger_eff(self);
        st.held_back = [1.0 - rail_eff, 1.0 - work, (1.0 - draw).max(0.0)];
        let mut n = rng.round(((base + scaled) * work + pull) * draw * rail_eff);
        st.arrivals += n;
        for (j, _) in vac {
            if n == 0 {
                break;
            }
            let b = self.plots[j].building.as_mut().unwrap();
            let m = (b.cap - b.occ).min(n as u16);
            b.occ += m;
            n -= m as u32;
        }
        self.town.housing_demand = self.town.housing_demand * 0.7 + n as f32;
    }

    /// Empty zoned plots joined to the roads sprout what the town needs.
    fn growth(&mut self, st: &mut Stats, rng: &mut Rng) {
        let yf = self.year_f();
        let motor_p = ((yf - 1913.0) / 7.0).clamp(0.0, 1.0);
        let mut lots: Vec<usize> = (0..self.plots.len()).filter(|&k| self.plots[k].zone.is_some() && self.plots[k].building.is_none() && self.plots[k].st.linked).collect();
        if lots.is_empty() {
            return;
        }
        rng.shuffle(&mut lots);
        let pop = self.population() as f32;
        let employed = self.plots.iter().map(|p| p.st.employed as f32).sum::<f32>();
        let mut jobs = 0.0f32;
        let (mut ind_jobs, mut com_cap) = (0.0f32, 0.0f32);
        for b in self.plots.iter().filter_map(|p| p.building) {
            match b.zone() {
                Zone::Ind => {
                    ind_jobs += b.cap as f32;
                    jobs += b.cap as f32;
                }
                Zone::Com => {
                    // Offices don't serve shoppers.
                    if b.kind != BKind::Office {
                        com_cap += b.cap as f32;
                    }
                    jobs += b.cap as f32;
                }
                _ => {}
            }
        }
        jobs += (0..self.services.len()).map(|k| self.site_jobs(k) as f32).sum::<f32>();
        // Every place the mills could hold counts, idle or not: while
        // mills stand idle for want of freight, more of them won't put
        // anyone to work (the mills bar's tooltip says what will). Going
        // by the jobs really open built mill after mill for jobless who
        // couldn't reach the work there was.
        let open = jobs - employed;
        let mill_sites = self.mill_sites();
        let mut res_n = (self.town.housing_demand / 5.0).ceil() as i32;
        let bf = self.biz_tax_felt();
        let biz_mul = (1.0 - (bf - BASE_TAX_PCT) * 0.08 - (bf - 12.0).max(0.0).powi(2) * 0.06).clamp(0.2, 1.3);
        let mut ind_n = (((pop - employed) + hands_hoped(pop) - open) / 40.0).ceil() as i32;
        if ind_n > 0 {
            ind_n = (ind_n as f32 * biz_mul).round() as i32;
        }
        if ind_jobs > pop * 1.3 + 40.0 {
            ind_n = 0;
        }
        // And the employers the town draws, waiting for a site.
        ind_n = ind_n.max(rng.round(self.employers_waiting()[0] / BKind::Mill.capacity() as f32) as i32);
        let mut com_n = ((pop * 0.12 + self.air_shops() - com_cap) / 10.0).ceil() as i32;
        if com_n > 0 {
            com_n = (com_n as f32 * biz_mul).round() as i32;
        }
        // From 1970, with the pressure up, an avenue or boulevard plot and
        // the empty one beside it build a tower block outright (offices:
        // `offices_week`).
        let want = self.wants();
        let modern = self.year() >= era::MODERN_YEAR;
        let mut joins = crate::lots::Joins::new(&self.plots);
        for k in lots {
            if rng.next() > 0.35 || joins.gone[k] {
                continue;
            }
            let zone = self.plots[k].zone.unwrap();
            let motor = rng.next() < motor_p;
            let big = if motor && modern && zone == Zone::Res { self.direct_tower(k, &want, &joins) } else { None };
            let kind = match zone {
                Zone::Res if res_n > 0 => {
                    res_n -= 1;
                    match &big {
                        Some((_, b)) => b.kind,
                        None => self.home_kind(k, motor, false, self.demand_lift(k, &want)),
                    }
                }
                Zone::Ind if ind_n > 0 => {
                    // Mills need the railway until the lorries come.
                    let c = self.plots[k].centre;
                    if mill_sites.as_ref().is_some_and(|ms| !ms.iter().any(|&(d, r)| dist(d, c) <= r)) {
                        continue;
                    }
                    ind_n -= 1;
                    if motor { BKind::Factory } else { BKind::Mill }
                }
                Zone::Com if com_n > 0 => {
                    com_n -= 1;
                    if motor { BKind::Store } else { BKind::Shop }
                }
                Zone::Farm => {
                    if rng.next() > if self.year() < 1915 { 0.6 } else { 0.3 } {
                        continue;
                    }
                    BKind::Farmstead
                }
                _ => continue,
            };
            let big = big.filter(|(_, b)| b.kind == kind);
            let style = self.style_now();
            let variant = if zone == Zone::Res { self.home_variant(k, style, rng.next()) } else { (rng.next() * 251.0) as u8 };
            let mut b = Building::new(kind, variant);
            b.style = style;
            b.setting = self.setting_for(k, kind);
            // A home on a deep plot builds on back into its yard.
            b.roomy = zone == Zone::Res && self.plots[k].builds_back();
            b.floors = self.floors_for(k, &b, &want);
            b.cap = b.level_cap();
            if let Some((lot, nb)) = big {
                self.build_lot(k, lot, nb, &mut joins);
                b = nb;
            }
            if kind == BKind::Cottage && self.suburb_site(k) {
                b.suburb = true;
                b.cap = SUBURB_CAP;
                if self.plots.iter().all(|p| !p.building.is_some_and(|b| b.suburb)) {
                    let at = self.place_name(self.plots[k].centre);
                    self.say(&format!("A streetcar suburb is starting at {at}: clerks and their families build roomy houses on quiet plots out along the line and ride the cars in to work."));
                }
            }
            if zone == Zone::Res {
                self.town.housing_demand = (self.town.housing_demand - b.cap as f32).max(0.0);
            }
            if kind == BKind::Farmstead {
                b.occ = 1;
            }
            if matches!(zone, Zone::Ind | Zone::Com) {
                st.open_jobs += b.cap as u32;
            }
            self.plots[k].building = Some(b);
            st.built += 1;
        }
        self.drop_gone(&joins.gone);
    }

    /// The tower block plot k (empty, zoned for homes) builds outright with
    /// the empty plots beside it, if any: on an avenue or boulevard with the
    /// pressure at `DIRECT_PRESSURE`, from 1970, where one suits the land
    /// and at least half of one is looking for homes (`Game::develop`).
    fn direct_tower(&self, k: usize, want: &Wants, joins: &crate::lots::Joins) -> Option<(crate::lots::Lot, Building)> {
        if self.pressure(k, want.res) < DIRECT_PRESSURE
            || self.town.housing_demand < 0.5 * BKind::Tower.capacity() as f32
            || !matches!(self.front_way(k), Some(Way::Avenue | Way::Boulevard))
            || self.home_kind(k, true, true, self.demand_lift(k, want)) != BKind::Tower
        {
            return None;
        }
        self.develop(k, BKind::Tower, self.site_variant(k), HOMES_MOST * self.town.housing_demand, want, joins, |j| !joins.gone[j] && self.empty_for(j, Zone::Res))
    }

    /// Whether plot j stands empty, ready to build on in `zone`.
    fn empty_for(&self, j: usize, zone: Zone) -> bool {
        let p = &self.plots[j];
        p.zone == Some(zone) && p.building.is_none() && p.st.linked && !p.parking && !p.green && !p.historic
    }

    /// The look of what goes up on empty plot k, by where it lies.
    fn site_variant(&self, k: usize) -> u8 {
        let c = self.plots[k].centre;
        (c[0].to_bits() ^ c[1].to_bits().rotate_left(7)).wrapping_mul(0x9E37_79B9).to_be_bytes()[0]
    }

    /// Age wears buildings, rents keep them up, empty ones rot: reckoned
    /// a month and kept to the calendar (it was a month's wear each week,
    /// and an empty house fell in within two and a half years). The news
    /// says where one is abandoned (Kyle: "it's not obvious when
    /// buildings are abandoned").
    fn aging(&mut self) {
        let era2 = self.year() >= era::SHIFT_YEAR;
        let mut fell = Vec::new();
        for (k, p) in self.plots.iter_mut().enumerate() {
            let kept = crate::civic::kept(p);
            let (desir, crime) = (p.st.desir, p.st.crime_level);
            let Some(b) = p.building.as_mut() else { continue };
            if b.abandoned {
                continue;
            }
            b.age_weeks += 1;
            let mut dc = -0.0012 + 0.0016 * b.occupancy() * (0.4 + desir) - 0.003 * crime; // vandalism
            if era2 && !b.loft && matches!(b.kind, BKind::Cottage | BKind::Rowhouse | BKind::Tenement | BKind::Shop | BKind::Mill) {
                dc -= 0.0006;
            }
            if b.rooming {
                dc -= 0.0005;
            }
            if b.occ == 0 && b.age_weeks > weeks_in(6) {
                dc -= 0.006;
            }
            if kept && dc < 0.0 {
                dc *= 0.5; // grants keep the old buildings up
            }
            b.condition = (b.condition + crate::calendar::per_week(dc)).clamp(0.0, 1.0);
            if b.condition < 0.08 && b.occ == 0 {
                b.abandoned = true;
                b.idle = 0;
                fell.push(k);
            }
        }
        if let Some(&k) = fell.first() {
            let b = self.plots[k].building.unwrap();
            let at = self.place_name(self.plots[k].centre);
            let what = b.name().to_lowercase();
            self.say(&if fell.len() == 1 {
                format!("The empty {what} at {at} has been abandoned: no one has lived or worked in it for years. It stands boarded up and draws crime until someone takes it on, or it is pulled down.")
            } else {
                format!("{} empty buildings have been abandoned, one a {what} at {at}: they stand boarded up and draw crime until someone takes them on, or they are pulled down.", fell.len())
            });
        }
    }

    /// Weeks an abandoned building stands with no one to take it on
    /// before its owner pulls it down and the lot is free to build on.
    pub const ABANDONED_WEEKS: u16 = weeks_in(36) as u16;

    /// The week of standing abandoned that plot k's building is pulled
    /// down in: three years, and up to a year more, plot by plot (so a
    /// town's, all counted from when an older save was loaded, don't come
    /// down together).
    pub fn pulled_down_at(k: usize) -> u16 {
        Self::ABANDONED_WEEKS + (k * 37 % crate::calendar::WEEKS as usize) as u16
    }

    /// The abandoned buildings each week (Kyle: "they just sit that way
    /// forever"). One is taken on again, at about one chance in forty a
    /// week, where it can be reached, its street is lived in and fair (the
    /// lived-in buildings within three units: its own plot is blighted by
    /// standing empty), and the town wants what it is: homes for people
    /// waiting for them, shops for a town short of them, a mill's room for
    /// hands when people are out of work. It comes back run down, with a
    /// few people in it. One no one takes on in three or four years is
    /// pulled down, its lot left zoned and empty.
    fn abandoned_week(&mut self, rng: &mut Rng) {
        let pop = self.population() as f32;
        let employed = self.plots.iter().map(|p| p.st.employed as f32).sum::<f32>();
        let (mut com_cap, mut jobs) = (0.0f32, 0.0f32);
        for b in self.plots.iter().filter_map(|p| p.building).filter(|b| !b.abandoned) {
            match b.zone() {
                Zone::Com => {
                    com_cap += b.cap as f32;
                    jobs += b.cap as f32;
                }
                Zone::Ind => jobs += b.cap as f32,
                _ => {}
            }
        }
        let mut shops = pop * 0.12 + self.air_shops() - com_cap;
        let mut hands = pop - employed - (jobs - employed).max(0.0);
        let lived: Vec<(P, f32)> = self.plots.iter().filter(|p| p.building.is_some_and(|b| !b.abandoned && b.occ > 0 && b.kind != BKind::Farmstead)).map(|p| (p.centre, p.st.desir)).collect();
        let street = |c: P| {
            let near: Vec<f32> = lived.iter().filter(|&&(q, _)| dist(q, c) <= 3.0).map(|&(_, d)| d).collect();
            if near.len() < 2 { 0.0 } else { near.iter().sum::<f32>() / near.len() as f32 }
        };
        let (mut taken, mut pulled) = (Vec::new(), 0u32);
        for k in 0..self.plots.len() {
            let p = &self.plots[k];
            let Some(b) = p.building else { continue };
            if !b.abandoned || b.ruin || b.fire > 0 || b.kind == BKind::Farmstead {
                continue;
            }
            let roll = rng.next();
            let wanted = p.st.linked
                && street(p.centre) >= 0.35
                && match b.zone() {
                    Zone::Res => self.town.housing_demand >= 1.0,
                    Zone::Com => shops > 0.0,
                    Zone::Ind => hands > 0.0,
                    _ => false,
                };
            let b = self.plots[k].building.as_mut().unwrap();
            if wanted && roll < 0.025 {
                b.abandoned = false;
                b.idle = 0;
                b.streak = 0;
                b.condition = 0.3;
                b.age_weeks = b.age_weeks.max(weeks_in(6) + 1);
                match b.zone() {
                    Zone::Res => {
                        b.occ = (self.town.housing_demand.ceil() as u16).clamp(1, (b.cap / 3).max(1));
                        self.town.housing_demand = (self.town.housing_demand - b.occ as f32).max(0.0);
                    }
                    Zone::Com => shops -= b.cap as f32,
                    _ => hands -= b.cap as f32,
                }
                taken.push(k);
                continue;
            }
            b.idle = b.idle.saturating_add(1);
            if b.idle >= Self::pulled_down_at(k) {
                self.plots[k].building = None;
                pulled += 1;
            }
        }
        if let Some(&k) = taken.first() {
            let b = self.plots[k].building.unwrap();
            let at = self.place_name(self.plots[k].centre);
            let what = b.name().to_lowercase();
            self.say(&if taken.len() == 1 {
                format!("Someone has taken on the abandoned {what} at {at}: patched up and in use again, though run down.")
            } else {
                format!("{} abandoned buildings have been taken on again, one a {what} at {at}: patched up and in use, though run down.", taken.len())
            });
        }
        if pulled > 0 {
            self.say(&format!("{pulled} abandoned building(s) no one would take on have been pulled down: the lots are free to build on again."));
        }
    }

    /// Why plot k's building can't reach its next level (None: it can).
    pub fn level_blocker(&self, k: usize) -> Option<&'static str> {
        let p = &self.plots[k];
        let b = p.building?;
        let st = p.st;
        if b.fire > 0 {
            return Some("on fire");
        }
        if b.ruin {
            return Some("burned out");
        }
        if b.abandoned {
            return Some("abandoned");
        }
        if b.kind == BKind::Farmstead {
            return Some("farms grow by machinery, not levels");
        }
        if b.level >= 3 {
            return Some("top level");
        }
        let next = b.level + 1;
        let zone = b.zone();
        if b.occupancy() < if next == 2 { 0.8 } else { 0.9 } {
            return Some(if zone == Zone::Res { "needs more residents" } else { "needs more workers" });
        }
        if b.condition < if next == 2 { 0.6 } else { 0.75 } {
            return Some("needs better upkeep (condition)");
        }
        if st.crime_level > if next == 2 { 0.12 } else { 0.09 } {
            return Some("too much crime");
        }
        if st.police < 0.2 {
            return Some("needs police coverage");
        }
        let fire_dept = self.town.fire_unlocked;
        match (zone, next) {
            (Zone::Res, 2) if st.desir < 0.45 => Some("needs higher desirability"),
            (Zone::Com, 2) if st.desir < 0.4 => Some("needs higher desirability"),
            (Zone::Ind, 2) if st.access < 0.5 => Some("needs better access"),
            (Zone::Res, 3) if st.desir < 0.6 => Some("needs higher desirability"),
            (Zone::Res, 3) if st.school < 0.3 => Some("needs a school nearby"),
            (Zone::Res, 3) if st.pollution > 0.35 => Some("too polluted"),
            (Zone::Com, 3) if st.desir < 0.55 || st.access < 0.6 => Some("needs more desirability and access"),
            (Zone::Ind, 3) if st.school < 0.25 => Some("needs schooled workers (school coverage)"),
            (_, 3) if fire_dept && st.fire < 0.2 => Some("needs fire coverage"),
            _ => None,
        }
    }

    /// Buildings rise a level after months of meeting the next level's
    /// needs, and slip back when they run down.
    fn levels(&mut self) -> u32 {
        let mut ups = 0;
        for k in 0..self.plots.len() {
            let ok = self.level_blocker(k).is_none();
            let room = self.plots[k].builds_back();
            let Some(b) = self.plots[k].building.as_mut() else { continue };
            // A home on a deep plot is roomy (and one from a save from
            // before roomy homes becomes so here).
            let roomy = room && b.zone() == Zone::Res && !b.loft;
            if b.roomy != roomy {
                b.roomy = roomy;
                b.cap = b.level_cap();
                b.occ = b.occ.min(b.cap);
            }
            if b.abandoned || b.kind == BKind::Farmstead {
                continue;
            }
            if b.level > 1 && b.condition < 0.3 {
                b.level -= 1;
                b.streak = 0;
                b.cap = b.level_cap();
                let lost = b.occ.saturating_sub(b.cap);
                b.occ = b.occ.min(b.cap);
                if b.zone() == Zone::Res {
                    self.town.housing_demand += lost as f32 * 0.5;
                }
                continue;
            }
            if !ok {
                b.streak = 0;
                continue;
            }
            b.streak += 1;
            if b.streak >= LEVEL_WEEKS[(b.level - 1) as usize] {
                b.level += 1;
                b.streak = 0;
                // A low building gains a storey, if its era and ground
                // take one.
                b.floors = b.floors.max(b.usual_floors());
                b.cap = b.level_cap();
                b.condition = (b.condition + 0.1).min(1.0);
                ups += 1;
            }
        }
        ups
    }

    /// Whether plot k's building is ready to merge with a neighbour of its
    /// kind: the tile game's test.
    fn ready_to_merge(&self, k: usize) -> Option<BKind> {
        let p = &self.plots[k];
        let b = p.building?;
        let sound = b.kind != BKind::Farmstead && !b.kind.later() && !b.suburb && !b.loft && b.deep == 1 && !b.abandoned && b.age_weeks >= MERGE_AGE && b.condition >= 0.6 && p.st.linked && !self.kept_as_built(k);
        if !sound {
            return None;
        }
        let ok = if b.kind.wealthy() {
            p.st.desir >= WEALTH_DESIR && p.st.land_value >= WEALTH_LV && b.occupancy() >= 0.5
        } else if b.zone() == Zone::Res {
            p.st.land_value >= DENSE_LV && b.occupancy() >= 0.9
        } else {
            p.st.land_value >= MERGE_LV && b.occupancy() >= 0.9
        };
        ok.then_some(b.kind)
    }

    /// Busy neighbouring plots on valuable land, side by side on one
    /// street, now and then become one wider building (a plot of 3 to 6
    /// sides): two, and on avenues and boulevards more as the town pushes
    /// for homes and shops there (`Game::lot_across`).
    fn merge_plots(&mut self, rng: &mut Rng) -> u32 {
        let want = self.wants();
        self.merge_plots_wanting(rng, &want)
    }

    /// `merge_plots` in a town wanting this.
    pub(crate) fn merge_plots_wanting(&mut self, rng: &mut Rng, want: &Wants) -> u32 {
        let n = self.plots.len();
        let mut joins = crate::lots::Joins::new(&self.plots);
        let mut done = 0;
        let cap = self.density_cap(MERGE_MAX, want.res.max(want.com));
        for a in 0..n {
            if done >= cap {
                break;
            }
            if joins.gone[a] {
                continue;
            }
            let Some(kind) = self.ready_to_merge(a) else { continue };
            if kind.zone() == Zone::Res && !kind.wealthy() && self.town.housing_demand < 10.0 && want.vacancy > 0.03 {
                continue;
            }
            let most = match self.plots[a].building {
                Some(b) if !kind.wealthy() && kind.zone() != Zone::Ind => self.lot_across(a, self.push_for(a, &b, want)),
                _ => 2,
            };
            let lots = self.plots[a].lots;
            let Some(b) = self.beside(a, &joins, |b| !joins.gone[b] && lots + self.plots[b].lots <= most && self.ready_to_merge(b) == Some(kind)) else { continue };
            // Homes and shops merge as the town wants more of them on
            // desirable, dear land; wealthy homes and works as they did.
            let pace = match kind.zone() {
                Zone::Res if !kind.wealthy() => self.pace(a, want.res),
                Zone::Com => self.pace(a, want.com),
                _ => 1.0,
            };
            if rng.next() > MERGE_P * pace {
                continue;
            }
            let Some(joined) = crate::lots::joined(&self.plots[a], &self.plots[b]) else { continue };
            let (ba, bb) = (self.plots[a].building.unwrap(), self.plots[b].building.unwrap());
            let mut nb = Building::new(kind, ba.variant);
            nb.setting = ba.setting;
            nb.level = ba.level.max(bb.level);
            nb.wide = joined.lots;
            nb.roomy = ba.roomy && bb.roomy;
            nb.floors = self.floors_for(a, &nb, want).max(ba.floors).max(bb.floors);
            nb.cap = nb.level_cap();
            let all = ba.occ + bb.occ;
            nb.occ = all.min(nb.cap);
            if kind.zone() == Zone::Res {
                self.town.housing_demand = (self.town.housing_demand - (nb.cap - nb.occ) as f32 + all.saturating_sub(nb.occ) as f32).max(0.0);
            }
            self.plots[a] = joined;
            joins.put(a, &self.plots[a]);
            self.plots[a].building = Some(nb);
            joins.gone[b] = true;
            done += 1;
        }
        self.drop_gone(&joins.gone);
        done
    }

    /// What wages run at this year, 1 in good times (less in a slump):
    /// what homes pay in tax, and the street crews' pay, go by it.
    pub fn wages(&self) -> f64 {
        0.4 + 0.6 * era::economy(self.year_f()) as f64
    }

    /// Taxes in; streets, the railway and services out.
    fn budget(&mut self, st: &mut Stats) {
        let yf = self.year_f();
        let wages = self.wages();
        let prosp = era::prosperity(yf) as f64;
        let econ = era::economy(yf) as f64;
        let res_rate = (self.res_tax() / BASE_TAX_PCT) as f64 * prosp;
        let biz_rate = (self.biz_tax() / BASE_TAX_PCT) as f64 * prosp * (0.65 + 0.35 * econ);
        let mut l = crate::records::Ledger::default();
        for p in &self.plots {
            let Some(b) = p.building else { continue };
            let lv = 0.9 + 0.1 * b.level as f64;
            match b.zone() {
                Zone::Res => {
                    let class = if b.rooming { 0.8 } else if b.loft { 1.35 } else if b.suburb { SUBURB_TAX } else if b.wide > 1 && b.kind.wealthy() { WEALTH_TAX } else { 1.0 };
                    l.homes += b.occ as f64 * 0.24 * (0.5 + p.st.desir as f64) * lv * wages * res_rate * class
                }
                _ => l.business += b.occ as f64 * 0.15 * lv * biz_rate,
            };
        }
        l.produce = self.farm_book.food_income;
        l.enterprise = crate::prof!("budget: malls", self.mall_income()) + crate::prof!("budget: landmarks", self.landmark_income()) + crate::prof!("budget: civic", self.civic_income())
            - crate::prof!("budget: relief", self.relief_grant());
        l.grants = crate::prof!("budget: farm aid", self.farm_aid()) + self.relief_grant();
        for s in 0..self.net.segs.len() {
            let g = self.net.segs[s];
            let bz = self.net.bez(s);
            // The county keeps up the ways the map came with, and what lies
            // beyond the valley on land the town doesn't own.
            if g.county || !self.town_pays(eval(&bz, 0.5)) {
                continue;
            }
            let line = if g.way == Way::Rail { &mut l.railway } else { &mut l.streets };
            *line += crate::prof!("budget: ways", self.seg_upkeep(&self.net, s));
        }
        l.streets += self.plots.iter().filter(|p| p.parking).count() as f64 * crate::plots::PARKING_UPKEEP;
        l.railway += self.sheds.len() as f64 * crate::loops::SHED_UPKEEP;
        let payroll = 0.85 + 0.15 * econ;
        l.services = crate::prof!("budget: utilities", self.utilities_upkeep()) * self.dept_budget(crate::finance::Dept::Works) as f64 * payroll;
        (l.power, l.plants) = (self.power.sales, self.power.costs);
        l.fees = self.air.fees;
        l.meters = self.meter_income();
        l.repairs = self.town.repairs;
        (l.fares, l.municipal, l.bonds, l.overdraft) = crate::prof!("budget: credit", self.credit_lines());
        // Streetcar track and bus lines, wherever they run.
        let tram_cost = self.net.segs.iter().enumerate().filter(|(_, g)| g.tram).map(|(s, _)| length(&self.net.bez(s)) as f64 * TRAM_UPKEEP).sum::<f64>();
        let bus_cost = self.net.segs.iter().enumerate().filter(|(_, g)| g.bus).map(|(s, _)| length(&self.net.bez(s)) as f64 * BUS_UPKEEP).sum::<f64>();
        let transit_scale = (if self.offers.transit_revival_until.is_some_and(|m| self.week < m) { 0.5 } else { 1.0 }) * self.dept_budget(crate::finance::Dept::Transit) as f64;
        l.tramways = (tram_cost + bus_cost) * transit_scale;
        let parks = self.parks();
        l.services += self
            .services
            .iter()
            .enumerate()
            .map(|(i, s)| {
                s.upkeep()
                    * crate::needs::garage_keep(&parks, i)
                    * if crate::modern::modernises(s.kind) { crate::modern::TECH_UPKEEP[s.tech.min(crate::modern::TOP_TECH) as usize] } else { self.civic_upkeep(s.kind) }
                    * self.dept_budget(crate::finance::service_dept(s.kind)) as f64
            })
            .sum::<f64>()
            * payroll;
        let civic_b = self.dept_budget(crate::finance::Dept::Civic) as f64 * payroll;
        // Grants for the historic districts' old buildings.
        l.services += self.plots.iter().filter(|p| crate::civic::kept(p)).count() as f64 * crate::civic::HISTORIC_GRANT * civic_b;
        let green: f32 = self.plots.iter().filter(|p| p.green).map(|p| p.area()).sum();
        l.services += green as f64 * crate::plots::GREEN_UPKEEP * crate::modern::TECH_UPKEEP[self.tech_for(Service::Park).min(crate::modern::TOP_TECH) as usize] * civic_b;
        let l = l.weekly();
        let (income, out) = (l.income(), l.expenses());
        self.money += income - out;
        st.income = income;
        st.expenses = out;
        self.history.ledger = l;
        let gap = self.town.tax_pct - self.town.tax_felt;
        self.town.tax_felt = if gap.abs() < 0.05 { self.town.tax_pct } else { self.town.tax_felt + gap * TAX_FELT_RATE };
        if let Some(bt) = self.town.biz_tax_pct {
            let cur = self.town.biz_tax_felt.unwrap_or(self.town.tax_felt);
            let bgap = bt - cur;
            self.town.biz_tax_felt = Some(if bgap.abs() < 0.05 { bt } else { cur + bgap * TAX_FELT_RATE });
        }
    }

    fn finish(&mut self, st: &mut Stats) {
        st.pop = self.population();
        st.housing = self.plots.iter().filter_map(|p| p.building).filter(|b| b.zone() == Zone::Res && !b.abandoned).map(|b| b.cap as u32).sum();
        st.jobs = self.plots.iter().filter_map(|p| p.building).filter(|b| matches!(b.zone(), Zone::Com | Zone::Ind) && !b.abandoned).map(|b| b.cap as u32).sum::<u32>()
            + (0..self.services.len()).map(|k| self.site_jobs(k) as u32).sum::<u32>();
        st.employed += self.plots.iter().filter_map(|p| p.building).filter(|b| b.kind == BKind::Farmstead).map(|b| b.occ as u32).sum::<u32>();
        let (mut cs, mut cw) = (0.0f32, 0.0f32);
        for p in &self.plots {
            if let Some(b) = p.building
                && b.zone() == Zone::Res
            {
                cs += b.occ as f32 * p.st.crime;
                cw += b.occ as f32;
            }
        }
        st.crime = if cw > 0.0 { cs / cw } else { 0.0 };
        // Demand: homes by the room there is for the newcomers to come,
        // shops by the trade, mills by the work wanted.
        let pop = st.pop as f32;
        let (room, per_plot, plots) = self.home_room();
        st.room = room;
        let good = room[0];
        // Homes: the newcomers the next two months should bring (more
        // than leave, smoothed) and those waiting, against the room in
        // homes they'd take and on the zoned plots: green when it runs
        // short, red when there's room for twice as many. (It showed only
        // those waiting, so it read empty whenever building kept up, even
        // with every home full.)
        let net = st.arrivals as f32 - st.departures as f32;
        self.town.growth_avg = if self.town.growth_avg == 0.0 { net } else { self.town.growth_avg * 0.85 + net * 0.15 };
        let coming = 8.0 * self.town.growth_avg.max(0.0);
        let need = coming + self.town.housing_demand - (good as f32 + plots * per_plot);
        // (Offices don't serve shoppers.)
        let com_cap: f32 = self.plots.iter().filter_map(|p| p.building).filter(|b| b.zone() == Zone::Com && b.kind != BKind::Office).map(|b| b.cap as f32).sum();
        let mills_waiting = self.employers_waiting()[0];
        st.demand = [
            (need / coming.max(10.0)).clamp(-1.0, 1.0),
            ((pop * 0.12 + self.air_shops() - com_cap) / 30.0).clamp(-1.0, 1.0),
            // (Employers waiting for a site want one, whatever stands open.)
            ((((pop - st.employed as f32) + hands_hoped(pop) - (st.jobs as f32 - st.employed as f32)).max(if mills_waiting > 20.0 { 0.0 } else { f32::MIN }) + mills_waiting) / 80.0).clamp(-1.0, 1.0),
        ];
        // Mills wanted with no zoned plot that can take one.
        st.mills_blocked = st.demand[2] > 0.0 && {
            let sites = self.mill_sites();
            !self
                .plots
                .iter()
                .any(|p| p.zone == Some(Zone::Ind) && p.building.is_none() && p.st.linked && sites.as_ref().is_none_or(|ms| ms.iter().any(|&(d, r)| dist(d, p.centre) <= r)))
        };
    }

    /// The room for newcomers: places empty in homes worth taking (by
    /// desirability), in homes too poor to take, and on the empty plots
    /// zoned for homes; with what a plot holds and the plots.
    fn home_room(&self) -> ([u32; 3], f32, f32) {
        let (mut good, mut poor, mut caps, mut homes) = (0u32, 0u32, 0.0f32, 0.0f32);
        for p in &self.plots {
            let Some(b) = p.building else { continue };
            if b.zone() != Zone::Res || b.abandoned {
                continue;
            }
            caps += b.kind.capacity() as f32;
            homes += 1.0;
            if p.st.linked {
                let room = b.cap.saturating_sub(b.occ) as u32;
                if p.st.desir >= 0.3 { good += room } else { poor += room }
            }
        }
        let per_plot = if homes > 0.0 { caps / homes } else { 6.0 };
        let plots = self.plots.iter().filter(|p| p.zone == Some(Zone::Res) && p.building.is_none() && p.st.linked).count() as f32;
        ([good, poor, (plots * per_plot).round() as u32], per_plot, plots)
    }

    /// What each demand bar comes from and what holds it back, for its
    /// tooltip: homes, shops, mills.
    pub fn demand_notes(&self) -> [String; 3] {
        let st = &self.town.stats;
        let pop = st.pop as f32;
        let pct = |x: f32| (x * 100.0).round();
        // Counted now (a town just loaded hasn't had its week yet).
        let room = self.home_room().0;
        let mut homes = format!("Homes: room for about {} newcomers ({} in empty homes, {} on zoned plots)", room[0] + room[2], room[0], room[2]);
        let g = self.town.growth_avg;
        homes += &if g >= 0.25 { format!("; about {:.0} more a month are coming than leaving", crate::calendar::a_month(g as f64)) } else { "; the town isn't growing just now".into() };
        if self.town.housing_demand >= 1.0 {
            homes += &format!("; {:.0} waiting for a home", self.town.housing_demand);
        }
        homes += ".\n";
        homes += &self.growth_note();
        homes += "\nGreen: zone more homes. Red: there's room enough for now.";
        let [rail, jobless, tax] = st.held_back;
        if rail > 0.02 {
            homes += &format!("\nCrowded stations turn away {:.0}% of newcomers: expand a depot or build another.", pct(rail));
        }
        if jobless > 0.02 {
            homes += &format!("\n{:.0}% out of work keeps {:.0}% of newcomers away.", pct(((pop - st.employed as f32) / pop.max(1.0)).max(0.0)), pct(jobless));
        }
        if tax > 0.02 {
            homes += &format!("\nTaxes keep {:.0}% of newcomers away.", pct(tax));
        }
        if room[1] >= 10 {
            homes += &format!("\n{} places stand empty in homes too undesirable to take.", room[1]);
        }
        let com_cap: f32 = self.plots.iter().filter_map(|p| p.building).filter(|b| b.zone() == Zone::Com && b.kind != BKind::Office && !b.abandoned).map(|b| b.cap as f32).sum();
        let shops = format!(
            "Shops: {com_cap:.0} places in shops for {} people (about {:.0} wanted).\nGreen: zone more shops. Red: enough are waiting.",
            st.pop,
            pop * 0.12 + self.air_shops()
        );
        let mut mills = format!("Mills: {:.0} out of work, {} jobs open.\nGreen: zone more mills. Red: enough are waiting.", (pop - st.employed as f32).max(0.0), st.open_jobs);
        let waiting = self.employers_waiting();
        if waiting[0] + waiting[1] >= 20.0 {
            mills += &format!("\nEmployers are waiting for a site: {:.0} jobs in mills, {:.0} in offices.", waiting[0], waiting[1]);
            if waiting[1] >= 20.0 {
                mills += "\nOffices go up on shop plots along an avenue or boulevard, by a streetcar or bus line or a depot, where land is dear.";
            }
        }
        let [on, all] = st.mill_jobs;
        if all > 0 && (on as f32) < 0.9 * all as f32 {
            // What holds them back: the times, wear, and how their goods
            // get away (what's left once the other two are counted).
            let econ = crate::era::economy(self.year_f());
            let (mut cw, mut caps) = (0.0f32, 0.0f32);
            for b in self.plots.iter().filter_map(|p| p.building).filter(|b| b.zone() == Zone::Ind && !b.abandoned) {
                cw += b.cap as f32 * (0.5 + 0.5 * b.condition);
                caps += b.cap as f32;
            }
            let wear = if caps > 0.0 { cw / caps } else { 1.0 };
            let freight = on as f32 / (all as f32 * wear * econ).max(1.0);
            let mut why = Vec::new();
            if freight < 0.9 {
                why.push(if self.crowded_stations().is_empty() {
                    format!("their goods get away at {:.0}% (mills by a depot do best, and once lorries come, with a road out as well)", pct(freight.min(1.0)))
                } else {
                    format!("their goods get away at {:.0}%: crowded depots hold them up, so expand one or build another", pct(freight.min(1.0)))
                });
            }
            if econ < 0.95 {
                why.push(format!("trade is slack ({:.0}% of good times)", pct(econ)));
            }
            if wear < 0.9 {
                why.push("worn mills hire fewer".into());
            }
            mills += &format!("\nThe mills offer {on} of the {all} jobs they could");
            mills += &if why.is_empty() { ".".into() } else { format!(":\n{}.", why.join("; ")) };
        }
        if st.mills_blocked {
            let zoned = self.plots.iter().any(|p| p.zone == Some(Zone::Ind) && p.building.is_none() && p.st.linked);
            mills += if !zoned {
                "\nMills are wanted, but no plots on the streets are zoned for them."
            } else if self.mill_sites().is_some_and(|s| s.is_empty()) {
                "\nMills are wanted, but they need the railway: build a depot."
            } else {
                "\nMills are wanted, but no plot zoned for them is near a depot to take their goods."
            };
        }
        [homes, shops, mills]
    }

    /// A few lines about plot k for the hover readout.
    pub fn plot_info(&self, k: usize) -> String {
        let p = &self.plots[k];
        let s = p.st;
        let mut out = match p.building {
            Some(b) => {
                let what = if b.zone() == Zone::Res || b.kind == BKind::Farmstead { "people" } else { "jobs" };
                let mut l = format!("{} level {}: {}/{} {what}", b.name(), b.level, b.occ, b.cap);
                if b.zone() == Zone::Res && b.occ > 0 {
                    l += &format!(", {} working ({} drive, {:.0} min)", s.employed, s.cars, s.commute);
                }
                if b.fire > 0 {
                    l += ", ON FIRE";
                } else if b.ruin {
                    l += ", burned out";
                } else if b.abandoned {
                    l += ", abandoned";
                }
                match self.level_blocker(k) {
                    None if b.level < 3 => l += &format!("\nImproving: {} of {}", crate::calendar::months_text(b.streak), crate::calendar::months_text(LEVEL_WEEKS[(b.level - 1) as usize])),
                    Some(why) if why != "top level" => l += &format!("\nNext level: {why}"),
                    _ => {}
                }
                l
            }
            None if p.green => {
                let park = self.green_parks().into_iter().find(|ks| ks.contains(&k)).unwrap_or_default();
                let area: f32 = park.iter().map(|&j| self.plots[j].area()).sum();
                let what = crate::modern::tech_name(Service::Park, self.tech_for(Service::Park));
                format!("A park ({what}): {} plot{}, lifting the plots within {:.1} units", park.len(), if park.len() == 1 { "" } else { "s" }, crate::plots::green_reach(area))
            }
            None if p.parking => "A parking lot".into(),
            None => match p.zone {
                Some(z) => format!("Zoned for {}{}", z.name().to_lowercase(), if s.linked { "" } else { " (no road to the way in)" }),
                None => "An empty plot".into(),
            },
        };
        if p.building.is_some_and(|b| b.kind == BKind::Farmstead) {
            let crop = format!("{:?}", self.crop(k)).to_lowercase();
            out += &format!("\nA {crop} plot: feeds {:.0} people (soil {:.2}){}", self.farm_output(k), self.soil(p.centre), if s.crop_lost { "; the flood ruined this year's crop" } else { "" });
        }
        if p.zone.is_some() || p.building.is_some() {
            out += &format!(
                "\nDesirability {:.2}, land value {:.2}, access {:.2}\nPolice {:.1} fire {:.1} school {:.1} health {:.1} park {:.1}{}",
                s.desir,
                s.land_value,
                s.access,
                s.police,
                s.fire,
                s.school,
                s.health,
                s.park,
                {
                    let mut x = String::new();
                    if s.pollution > 0.05 {
                        x += &format!(", pollution {:.2}", s.pollution);
                    }
                    if s.crime > 0.02 {
                        x += &format!(", crime {:.0}%", s.crime * 100.0);
                    }
                    if p.building.is_some() {
                        x += &format!(", fire risk {:.1}% a year", self.fire_risk(k) * 100.0);
                    }
                    x += &if s.water > 0.0 { format!("\nPiped water {:.0}% ({:.0}% safe)", s.water * 100.0, s.water_q * 100.0) } else { "\nA yard well".to_string() };
                    if s.sewered {
                        x += ", on the sewer";
                    }
                    let fm = lerp(p.front[0], p.front[1], 0.5);
                    if let Some(sp) = route::spot_near(&self.net, fm, 1.6) {
                        let sg = &self.net.segs[sp.seg];
                        x += &format!("; the street is {}", crate::modern::SURFACE_NAMES[sg.surface() as usize]);
                        if sg.wear > 0.3 {
                            x += &format!(", {:.0}% worn", sg.wear * 100.0);
                        }
                    }
                    if s.fouled > 0 {
                        x += ", the well is foul";
                    }
                    if s.sick > 0 {
                        x += ", sickness here";
                    }
                    if s.flooded > 0 {
                        x += ", flooded";
                    }
                    x
                }
            );
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::Service;

    fn town(seed: u64) -> (Game, P) {
        let mut g = Game::open(seed);
        g.money = 1e6;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 16.0, y]), Way::Street, false);
        (g, [x, y])
    }

    #[test]
    fn newcomers_stay_away_from_a_town_out_of_work() {
        // As ever up to a tenth out of work, fewer past it, none for the
        // town alone once a third and more are.
        assert_eq!(jobless_draw(0.0), 1.0);
        assert_eq!(jobless_draw(JOBLESS_CALM), 1.0);
        assert!((jobless_draw(0.2) - 0.6).abs() < 1e-4);
        assert_eq!(jobless_draw(JOBLESS_NONE), 0.0);
        assert_eq!(jobless_draw(0.5), 0.0);
    }

    /// Two houses on a street, for the abandoned-building tests, and
    /// (`lived`) the rest of the street's houses lived in.
    fn two_houses() -> (Game, usize, usize) {
        let mut g = Game::open(9);
        g.money = 1e7;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 24.0, y]), Way::Street, false);
        let ks: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].centre[0] > x + 2.0 && (g.plots[k].centre[1] - y).abs() < 2.0).collect();
        for &k in &ks {
            let p = &mut g.plots[k];
            p.zone = Some(Zone::Res);
            p.st.linked = true;
            p.st.desir = 0.5;
            p.st.crime_level = 0.0;
            let mut b = Building::new(BKind::Cottage, 0);
            b.age_weeks = 100;
            p.building = Some(b);
        }
        (g, ks[0], ks[1])
    }

    /// The street's other houses lived in, on land worth `desir`.
    fn lived(g: &mut Game, desir: f32, but: &[usize]) {
        for (k, p) in g.plots.iter_mut().enumerate() {
            if but.contains(&k) {
                continue;
            }
            if let Some(b) = p.building.as_mut() {
                b.occ = 4;
                p.st.desir = desir;
            }
        }
    }

    #[test]
    fn a_card_says_what_holds_desirability_down() {
        // The week's sums keep what held each plot down: an abandoned
        // house is held down by its state. A card at 0.00 names the
        // biggest drags, biggest first.
        let (mut g, a, b) = two_houses();
        lived(&mut g, 0.5, &[a]);
        let h = g.plots[a].building.as_mut().unwrap();
        (h.abandoned, h.condition, h.occ) = (true, 0.02, 0);
        g.week_tick();
        let drags = g.plots[a].st.drags;
        assert!(drags.iter().any(|&(w, x)| Drag::from_u8(w) == Drag::Repair && x > 0.2), "{drags:?}");
        assert!(drags[0].1 >= drags[1].1 && drags[1].1 >= drags[2].1);
        g.plots[b].st.desir = 0.0;
        g.plots[b].st.drags = [(Drag::Smoke as u8, 0.4), (Drag::Crime as u8, 0.14), (0, 0.0)];
        let card = g.inspect_plot(b);
        assert!(card.lines.iter().any(|l| l == "Held down most by smoke and soot (\u{2212}0.40) and crime (\u{2212}0.14)"), "{:?}", card.lines);
        g.plots[b].st.desir = 0.6;
        assert!(g.held_down(b).is_none(), "said only under a half");
    }

    #[test]
    fn an_empty_house_takes_years_to_fall_in() {
        // Wear keeps to the calendar: an empty house falls in after about
        // ten years, as on the monthly clock, not two and a half; and the
        // news says where.
        let (mut g, a, b) = two_houses();
        for (k, p) in g.plots.iter_mut().enumerate() {
            if k != a && k != b {
                p.building = None;
            }
        }
        let mut weeks = 0;
        while !g.plots[a].building.unwrap().abandoned {
            g.plots[a].st.desir = 0.0;
            g.aging();
            weeks += 1;
            assert!(weeks < 20 * crate::calendar::WEEKS, "never fell in");
        }
        let years = weeks as f32 / crate::calendar::WEEKS as f32;
        assert!((8.0..13.0).contains(&years), "{years}");
        assert!(g.log.last().unwrap().contains("abandoned") && g.log.last().unwrap().contains("cottage at"), "{:?}", g.log.last());
    }

    #[test]
    fn abandoned_buildings_are_taken_on_or_pulled_down() {
        // People are waiting for homes: an abandoned house on a lived-in
        // street of fair land is taken on again, though its own plot,
        // blighted, is worth nothing; on a poor street no one takes it on,
        // and it is pulled down after three or four years, its lot zoned
        // and empty.
        for (desir, wanted) in [(0.5, true), (0.2, false)] {
            let (mut g, a, _) = two_houses();
            lived(&mut g, desir, &[a]);
            let h = g.plots[a].building.as_mut().unwrap();
            (h.abandoned, h.condition, h.occ) = (true, 0.05, 0);
            g.plots[a].st.desir = 0.0;
            g.town.housing_demand = 40.0;
            let mut rng = Rng(7);
            for _ in 0..=Game::pulled_down_at(a) {
                g.abandoned_week(&mut rng);
            }
            if wanted {
                let h = g.plots[a].building.unwrap();
                assert!(!h.abandoned && h.occ >= 1 && h.condition >= 0.3, "{h:?}");
                assert!(g.town.housing_demand < 40.0);
                assert!(g.log.iter().any(|l| l.contains("taken on")));
            } else {
                assert!(g.plots[a].building.is_none(), "pulled down");
                assert_eq!(g.plots[a].zone, Some(Zone::Res));
                assert!(g.log.iter().any(|l| l.contains("pulled down")));
            }
        }
    }

    #[test]
    fn the_towns_services_hire_before_nearer_work() {
        // Two houses of ten at the start of a street; an opera house (it
        // hires as other work does) beside them and a police station
        // down the street, both within a walk. The police station takes
        // its eight first (Kyle: "Services hire first"); the opera house
        // gets the rest, nearer though it is.
        let mut g = Game::open(9);
        g.money = 1e7;
        g.year_set(1905);
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 24.0, y]), Way::Street, false);
        let mut homes = 0;
        for p in g.plots.iter_mut() {
            if homes < 2 && p.centre[0] > x && p.centre[0] < x + 4.0 && (p.centre[1] - y).abs() < 2.0 {
                p.zone = Some(Zone::Res);
                let mut b = Building::new(BKind::Cottage, 0);
                b.occ = 10;
                p.building = Some(b);
                homes += 1;
            }
        }
        assert_eq!(homes, 2);
        let open_side = |g: &Game, at: f32| [1.5f32, -1.5].into_iter().map(|o| [x + at, y + o]).find(|&p| g.plot_at(p).is_none_or(|k| g.plots[k].building.is_none())).unwrap();
        let near = open_side(&g, 7.0);
        g.build_service(Service::Police, near).unwrap();
        let far = open_side(&g, 16.0);
        g.build_service(Service::Police, far).unwrap();
        let (kn, kf) = (g.service_at(near).unwrap(), g.service_at(far).unwrap());
        g.services[kn].kind = Service::OperaHouse;
        g.week_tick();
        assert_eq!((g.services[kf].staff, g.services[kn].staff), (8, 12), "police, opera house");
        // The police station's card says so.
        let card = g.inspect_site(kf);
        assert!(card.lines.iter().any(|l| l.contains("hires before")), "{card:?}");
        assert!(card.problems.is_empty(), "{card:?}");
        let opera = g.inspect_site(kn);
        assert!(opera.problems.iter().any(|l| l.contains("services hire first")), "{opera:?}");
    }

    #[test]
    fn a_zoned_town_grows_by_the_tile_rules() {
        let (mut g, [x, y]) = town(9);
        let a = g.plot_at([x + 5.5, y + 0.9]).or(g.plot_at([x + 5.5, y - 0.9])).unwrap();
        let (st, side) = (g.plots[a].street, g.plots[a].left);
        g.zone_side(a, Some(Zone::Res));
        let other: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].street == st && g.plots[k].left != side).collect();
        for (i, &k) in other.iter().enumerate() {
            g.zone_plot(k, Some(if i / 4 % 2 == 0 { Zone::Com } else { Zone::Ind }));
        }
        // A street not joined to anything stays empty.
        g.build_way(&straight([x + 4.0, y + 12.0], [x + 12.0, y + 12.0]), Way::Street, false);
        let lone = g.plot_at([x + 8.0, y + 12.9]).or(g.plot_at([x + 8.0, y + 11.1])).unwrap();
        g.zone_side(lone, Some(Zone::Res));
        let lone_street = g.plots[lone].street;
        g.build_service(Service::Police, [x + 15.0, y - 1.2]).ok();
        let start = g.money;
        let mut last = Stats::default();
        for _ in 0..12 * 10 {
            last = g.week_tick();
        }
        assert!(last.pop > 60, "{last:?}");
        // (The mills across the street need a depot since step 2: the work
        // here is the shops and the police station.)
        assert!(last.employed > 12 && last.employed <= last.pop, "{last:?}");
        assert!(last.avg_commute > 0.0 && last.avg_commute < COMMUTE_BUDGET);
        assert!(g.plots.iter().filter(|p| p.street == lone_street).all(|p| p.building.is_none()));
        assert!(g.plots.iter().any(|p| p.building.is_some_and(|b| b.level >= 2)), "some rise a level");
        assert!(g.money > start - 2000.0, "{} -> {}", start, g.money);
        assert!(last.income > 0.0 && last.expenses > 0.0);
        for p in g.plots.iter().filter(|p| p.building.is_some()) {
            assert!(p.st.desir >= 0.0 && p.st.desir <= 1.0);
            let b = p.building.unwrap();
            assert!(b.occ <= b.cap, "{b:?}");
        }
        // Police cover the town round the station (a wagon goes about 37
        // units in its time), more strongly the nearer it.
        let station = g.services[0].centre();
        let built = || g.plots.iter().filter(|p| p.building.is_some());
        assert!(built().filter(|p| dist(p.centre, station) < 10.0).all(|p| p.st.police > 0.2));
        let by_dist = |p: &&crate::plots::Plot| dist(p.centre, station);
        let (near, far) = (built().min_by(|a, b| by_dist(a).total_cmp(&by_dist(b))).unwrap(), built().max_by(|a, b| by_dist(a).total_cmp(&by_dist(b))).unwrap());
        assert!(far.st.police > 0.0 && far.st.police < near.st.police, "{} {}", far.st.police, near.st.police);
    }

    #[test]
    fn a_town_grows_on_a_small_map() {
        // The map's size is the map's: a town on one 48 units across
        // owns, builds and grows within it, and nothing runs off it.
        let mut g = Game::flat(9, [48.0, 48.0]);
        g.money = 1e6;
        assert_eq!((g.map.size(), g.land.all), ([48.0, 48.0], true));
        assert!(g.map.in_valley([24.0, 24.0]) && !g.map.in_valley([6.0, 24.0]));
        g.map.road = vec![[0.0, 24.0], [12.0, 24.0]];
        let p = g.build_way(&straight([0.0, 24.0], [12.0, 24.0]), Way::Street, false).problem;
        assert!(p.is_none(), "{p:?}");
        assert!(g.build_way(&straight([12.0, 24.0], [36.0, 24.0]), Way::Street, false).problem.is_none());
        assert!(g.plan_way(&straight([36.0, 24.0], [60.0, 24.0]), Way::Street, false).0.problem.is_some_and(|e| e.contains("off the map")));
        let east: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].centre[0] > 12.0).collect();
        for (i, k) in east.into_iter().enumerate() {
            let z = if g.plots[k].centre[1] < 24.0 { Zone::Res } else if i % 2 == 0 { Zone::Com } else { Zone::Ind };
            g.zone_plot(k, Some(z));
        }
        g.build_service(Service::Police, [30.0, 22.8]).ok();
        let mut last = Stats::default();
        for _ in 0..12 * 10 {
            last = g.week_tick();
        }
        assert!(last.pop > 30 && last.employed > 0, "{last:?}");
        assert!(g.plots.iter().all(|p| g.map.on_map(p.centre)));
    }

    #[test]
    fn households_commute_by_district_in_turn() {
        let (g, [_, y]) = town(9);
        // Every plot along the street, in its order along it.
        let mut homes: Vec<usize> = (0..g.plots.len()).filter(|&k| (g.plots[k].centre[1] - y).abs() < 2.0).collect();
        homes.sort_by(|&a, &b| g.plots[a].centre[0].total_cmp(&g.plots[b].centre[0]));
        assert!(homes.len() >= 8, "{}", homes.len());
        let ds = districts(&g.plots, &homes);
        // Squares DISTRICT_MIN across (a small town): a few households
        // each, every one in one district, the districts in the order
        // their first household came, each searching from one of its own.
        assert!(ds.len() > 1 && ds.len() < homes.len(), "{} of {}", ds.len(), homes.len());
        let mut all: Vec<usize> = ds.iter().flat_map(|d| d.homes.iter().copied()).collect();
        all.sort();
        let mut want = homes.clone();
        want.sort();
        assert_eq!(all, want);
        let firsts: Vec<usize> = ds.iter().map(|d| homes.iter().position(|&h| h == d.homes[0]).unwrap()).collect();
        assert!(firsts.windows(2).all(|w| w[0] < w[1]));
        for d in &ds {
            assert!(d.homes.contains(&d.rep));
            for &h in &d.homes {
                let (a, b) = (g.plots[h].centre, g.plots[d.rep].centre);
                assert!((a[0] - b[0]).abs() <= DISTRICT_MIN && (a[1] - b[1]).abs() <= DISTRICT_MIN);
            }
        }
        // One household alone is its own district.
        let one = districts(&g.plots, &homes[..1]);
        assert_eq!((one.len(), one[0].rep, one[0].homes.clone()), (1, homes[0], vec![homes[0]]));
        // Places go to the households in turn, each taking what it seeks.
        let mut seek = vec![(7, 2), (8, 0), (9, 3)];
        let mut got = Vec::new();
        share(&mut seek, 4, |h, n| got.push((h, n)));
        assert_eq!(got, vec![(7, 2), (9, 2)]);
        assert_eq!(seek, vec![(7, 0), (8, 0), (9, 1)]);
    }

    #[test]
    fn commuters_load_the_road_and_cars_come_with_the_motor_age() {
        // Homes and works across an avenue (whose works have room to park
        // out front: at real speeds no one drives across the street to
        // hunt for a space).
        let mut g = Game::open(9);
        g.money = 1e6;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.year_set(1935);
        let built = g.build_way(&straight([x, y], [x + 16.0, y]), Way::Avenue, false);
        assert!(built.problem.is_none(), "{:?}", built.problem);
        // (Power is another test's business.)
        g.town.power_from = 3000.0;
        // A motor-age town paves its streets (dirt puts people off).
        for sg in g.net.segs.iter_mut() {
            sg.paved = crate::modern::ASPHALT;
        }
        let a = (0..g.plots.len()).find(|&k| g.plots[k].centre[0] > x + 1.0 && (g.plots[k].centre[1] - y).abs() < 4.0).unwrap();
        g.zone_side(a, Some(Zone::Res));
        let b = (0..g.plots.len()).find(|&k| g.plots[k].street == g.plots[a].street && g.plots[k].left != g.plots[a].left).unwrap();
        g.zone_side(b, Some(Zone::Ind));
        let mut last = Stats::default();
        for _ in 0..60 {
            last = g.week_tick();
        }
        assert!(last.car_trips > 0, "{last:?}");
        assert!(g.net.segs.iter().any(|s| s.vol > 1.0));
    }

    #[test]
    fn people_ride_the_streetcar_along_a_long_street() {
        // Homes at one end of a long street, a police station at the
        // other: by streetcar, more get to work and quicker. (At real
        // speeds, past the wait for a car, riding beats walking only from
        // about 60 units: the street runs 78.)
        let run = |tram: bool| {
            let mut g = Game::open(9);
            g.money = 1e6;
            let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
            g.build_way(&straight([x, y], [x + 78.0, y]), Way::Street, false);
            for k in 0..g.plots.len() {
                let c = g.plots[k].centre;
                if (c[1] - y).abs() < 2.0 && c[0] > x && c[0] < x + 8.0 {
                    g.zone_plot(k, Some(Zone::Res));
                }
            }
            let side = if g.plot_at([x + 74.0, y + 1.2]).is_some() { 1.2 } else { -1.2 };
            g.build_service(crate::services::Service::Police, [x + 74.0, y + side]).unwrap();
            if tram {
                // Track the whole way (the street may be in pieces).
                let mut t = 1.0;
                while t < 78.0 {
                    if g.plan_tram([x + t, y]).is_ok_and(|(_, lay, _)| lay) {
                        g.toggle_tram([x + t, y]).unwrap();
                    }
                    t += 2.0;
                }
            }
            let mut last = Stats::default();
            for _ in 0..60 {
                last = g.week_tick();
            }
            (last, g.net.segs.iter().map(|s| s.riders).fold(0.0, f32::max))
        };
        let (walk, _) = run(false);
        let (ride, riders) = run(true);
        assert_eq!(walk.transit_trips, 0);
        assert!(ride.transit_trips > 0 && riders > 0.0, "{ride:?}");
        assert!(ride.avg_commute < walk.avg_commute || ride.employed > walk.employed, "{ride:?} vs {walk:?}");
    }

    #[test]
    fn homes_on_deep_plots_are_roomier() {
        // Kyle: "and also do roomier homes", beside the garages ("let's
        // keep home garages for variety"). Half the deep plots' homes build
        // on back into the yard, with a third more room; the rest keep the
        // yard (a garage once cars come). A home on a shallow plot is as it
        // was, and so is a shop.
        let mut g = deep_and_shallow(1905);
        let (back, yard, shallow) = deep_plots(&g);
        for p in g.plots.iter_mut() {
            p.zone = Some(Zone::Res);
            p.st.linked = true;
        }
        let shop = back[0];
        g.plots[shop].zone = Some(Zone::Com);
        // Growth builds them.
        let mut rng = Rng(7);
        for _ in 0..40 {
            g.town.housing_demand = 1e4;
            g.growth(&mut Stats::default(), &mut rng);
        }
        // (No call for shops in a town of no one: one put up by hand.)
        g.plots[shop].building = Some(Building::new(BKind::Shop, 0));
        g.levels();
        for &k in back.iter().chain(&yard).chain(&shallow) {
            let b = g.plots[k].building.unwrap_or_else(|| panic!("plot {k} unbuilt"));
            if k == shop {
                assert!(!b.roomy_now() && b.cap == b.kind.capacity(), "{b:?}");
            } else if back.contains(&k) {
                assert!(b.roomy && b.cap == (b.kind.capacity() as f32 * crate::plots::ROOMY).round() as u16, "{b:?}");
            } else {
                assert!(!b.roomy && b.cap == b.kind.capacity(), "{b:?}");
            }
        }
        assert!(back.iter().any(|&k| g.plots[k].building.unwrap().cap == 8), "a roomy cottage holds 8");
        // A home from a save from before roomy homes becomes roomy at its
        // next month, and rising a level keeps the extra room.
        let k = back[1];
        let mut b = Building::new(BKind::Cottage, 0);
        b.occ = 6;
        g.plots[k].building = Some(b);
        g.levels();
        let b = g.plots[k].building.unwrap();
        assert!(b.roomy && b.cap == 8 && b.occ == 6, "{b:?}");
        let mut b = b;
        b.level = 2;
        assert_eq!(b.level_cap(), (6.0 * 1.3 * crate::plots::ROOMY).round() as u16);
    }

    #[test]
    fn homes_on_deep_plots_have_room_for_their_cars() {
        // Kyle: deep-plot homes get "a garage?" once cars come (and "let's
        // keep home garages for variety"): a home on a deep plot that keeps
        // its yard suits cars as a wide road or a car park near does, so it
        // isn't marked down for want of parking and can go up as flats
        // (with a car park behind). One built on back (roomy) has no room
        // for that.
        let mut g = deep_and_shallow(1930);
        for p in g.plots.iter_mut() {
            p.zone = Some(Zone::Res);
            (p.st.land_value, p.st.desir) = (LV_APARTMENT + 0.01, 0.6);
        }
        let (back, yard, shallow) = deep_plots(&g);
        for &k in &yard {
            assert!(g.home_garage(k) && g.car_ready_plot(k, None));
            assert_eq!(g.home_for(k, true, false), BKind::Apartment);
        }
        for &k in back.iter().chain(&shallow) {
            assert!(!g.home_garage(k) && !g.car_ready_plot(k, None));
            assert_ne!(g.home_for(k, true, false), BKind::Apartment);
        }
        // Not a shop's: it's homes that get the garage.
        g.plots[yard[0]].zone = Some(Zone::Com);
        assert!(!g.home_garage(yard[0]));
    }

    /// A deep street and a shallow one on flat ground in the year given.
    fn deep_and_shallow(year: i32) -> Game {
        let mut g = Game::open(9);
        g.map.water = Default::default();
        g.map.ground = crate::ground::Ground::flat(g.map.size());
        g.map.ground.height.v.iter_mut().for_each(|h| *h = crate::water::SHORE);
        g.net = Default::default();
        g.plots.clear();
        g.services.clear();
        g.money = 1e6;
        g.year_set(year);
        assert!(g.build_way_deep(&straight([40.0, 40.0], [52.0, 40.0]), Way::Street, false, true).problem.is_none());
        assert!(g.build_way_deep(&straight([40.0, 46.0], [52.0, 46.0]), Way::Street, false, false).problem.is_none());
        g
    }

    /// The deep street's plots that build back and those that keep their
    /// yards (some of each), and the shallow street's.
    fn deep_plots(g: &Game) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
        let pick = |f: &dyn Fn(&crate::plots::Plot) -> bool| (0..g.plots.len()).filter(|&k| f(&g.plots[k])).collect::<Vec<usize>>();
        let (back, yard, shallow) = (pick(&|p| p.builds_back()), pick(&|p| p.keeps_yard()), pick(&|p| !p.room_behind()));
        assert!(back.len() >= 5 && yard.len() >= 5 && back.len() + yard.len() >= 16 && shallow.len() >= 16, "{} built back, {} yards, {} shallow", back.len(), yard.len(), shallow.len());
        assert!(back.iter().chain(&yard).all(|&k| g.plots[k].centre[1] < 43.0), "only the deep street's");
        (back, yard, shallow)
    }

    #[test]
    fn parking_lots_come_with_the_motor_age_and_spare_drivers_the_hunt() {
        let (mut g, [x, y]) = town(9);
        let k = g.plot_at([x + 2.5, y + 0.9]).or(g.plot_at([x + 2.5, y - 0.9])).unwrap();
        assert!(g.plan_parking(k).is_err(), "not before the motor age");
        g.year_set(1930);
        let c = g.plots[k].centre;
        assert!(!g.car_ready_at(c, None));
        g.make_parking(k).unwrap();
        assert!(g.plots[k].parking && g.plots[k].zone.is_none());
        assert!(g.car_ready_at(add(c, [2.0, 0.0]), None));
        assert!(!g.car_ready_at(add(c, [4.0, 0.0]), None));
        // Zoning it again makes it a plot like any other.
        g.zone_plot(k, Some(Zone::Res)).unwrap();
        assert!(!g.plots[k].parking);
    }

    #[test]
    fn a_park_on_plots_is_one_park_and_reaches_the_further_the_bigger_it_is() {
        // Kyle: "park any empty plot", its reach growing with its size.
        let (mut g, [x, y]) = town(9);
        let at = |g: &Game, dx: f32| g.plot_at([x + dx, y + 0.9]).or(g.plot_at([x + dx, y - 0.9])).unwrap();
        // Plots a unit wide, centred on whole units along the street.
        let k = at(&g, 8.0);
        let covered = |g: &mut Game| {
            g.cover(&vec![None; g.services.len()]);
            let c = g.plots[k].centre;
            g.plots.iter().filter(|p| p.st.park > 0.0).map(|p| dist(p.centre, c)).fold(0.0f32, f32::max)
        };
        assert_eq!(covered(&mut g), 0.0);
        let money = g.money;
        let cost = g.make_green(k).unwrap();
        assert!(cost > 0.0 && (g.money - (money - cost)).abs() < 1e-6);
        assert!(g.plots[k].green && g.plots[k].zone.is_none() && !g.plots[k].bare());
        assert_eq!(g.make_green(k), Err("Already a park".into()));
        let one = covered(&mut g);
        // About as far as a park service's square: a plot 4 along is
        // right at its edge.
        assert!(one > 3.0 && one < 4.01, "{one}");
        // Its neighbours on the street make it one bigger park.
        for dx in [6.0, 7.0, 9.0, 10.0] {
            g.make_green(at(&g, dx)).unwrap();
        }
        assert_eq!(g.green_parks().len(), 1);
        let five = covered(&mut g);
        assert!(five > one + 1.5, "{five} vs {one}");
        // Across the street is another park.
        let across = (0..g.plots.len()).find(|&j| g.plots[j].street == g.plots[k].street && g.plots[j].left != g.plots[k].left).unwrap();
        g.make_green(across).unwrap();
        assert_eq!(g.green_parks().len(), 2);
        // Not over a building; zoning or the bulldozer turn it back.
        let b = at(&g, 2.0);
        g.zone_plot(b, Some(Zone::Res)).unwrap();
        g.plots[b].building = Some(crate::plots::Building::new(crate::plots::BKind::Detached, 0));
        assert!(g.make_green(b).is_err());
        // Zoning the whole side leaves a park on it; zoning it alone
        // turns it back.
        g.zone_side(across, Some(Zone::Res));
        assert!(g.plots[across].green);
        g.zone_plot(across, Some(Zone::Res)).unwrap();
        assert!(!g.plots[across].green);
        let c = g.plots[k].centre;
        g.bulldoze_at(c);
        assert!(!g.plots[k].green && g.plots[k].bare());
        // They cost upkeep, as the services' budget allows.
        let before = g.history.ledger.services;
        g.week_tick();
        assert!(g.history.ledger.services > before, "{} vs {before}", g.history.ledger.services);
    }

    #[test]
    fn high_taxes_cost_people_low_ones_draw_them() {
        let grow = |tax: f32| {
            let (mut g, [x, y]) = town(9);
            g.town.tax_pct = tax;
            g.town.tax_felt = tax;
            let a = g.plot_at([x + 2.5, y + 0.9]).or(g.plot_at([x + 2.5, y - 0.9])).unwrap();
            g.zone_side(a, Some(Zone::Res));
            // Shops across the street, so there's work.
            let b = (0..g.plots.len()).find(|&k| g.plots[k].street == g.plots[a].street && g.plots[k].left != g.plots[a].left).unwrap();
            g.zone_side(b, Some(Zone::Com));
            for _ in 0..12 * 6 {
                g.week_tick();
            }
            g.town.stats.pop
        };
        let (hi, lo) = (grow(16.0), grow(5.0));
        assert!(hi < lo, "{hi} vs {lo}");
    }

    /// Where plots and services meet the roads joined to the way in, as
    /// the month works them out.
    fn spots(g: &Game) -> (Vec<Option<Spot>>, Vec<Option<Spot>>) {
        let reach = g.reachable();
        let at = |a: P, b: P| route::spot_near(&g.net, lerp(a, b, 0.5), 1.6).filter(|sp| reach[sp.seg]);
        (g.plots.iter().map(|p| at(p.front[0], p.front[1])).collect(), g.services.iter().map(|s| at(s.corners[0], s.corners[1])).collect())
    }

    /// A flat shore: a street along z = 20, open water from z = 23 on.
    fn harbour() -> Game {
        let mut g = Game::open(9);
        g.map.water = Default::default();
        g.map.ground = crate::ground::Ground::flat(g.map.size());
        let h = &mut g.map.ground.height;
        for j in 0..h.ny {
            for i in 0..h.nx {
                let wet = h.pos(i, j)[1] >= 23.0;
                h.set(i, j, if wet { crate::water::BED } else { crate::water::SHORE });
            }
        }
        g.net = Default::default();
        g.plots.clear();
        g.money = 1e6;
        g.build_way(&straight([18.0, 20.0], [32.0, 20.0]), Way::Street, false);
        g
    }

    #[test]
    fn a_port_cuts_its_quay_flat_at_the_street_out_to_the_water() {
        // Kyle: "the docks should have more of a flat place (it should
        // carve the ground if it has to)". A bank rising behind the street
        // and falling to the water at 23.
        let mut g = harbour();
        let h = &mut g.map.ground.height;
        for j in 0..h.ny {
            for i in 0..h.nx {
                let y = h.pos(i, j)[1];
                if (21.0..23.0).contains(&y) {
                    h.set(i, j, crate::water::SHORE + 0.2 * (1.0 - (y - 22.0).abs()));
                }
            }
        }
        let before = g.map.ground.height.clone();
        g.build_service(Service::Port, [22.0, 21.2]).unwrap();
        let site = g.services[0].clone();
        let street = g.map.height(lerp(site.corners[0], site.corners[1], 0.5));
        let f = &g.map.ground.height;
        let (mut quay, mut cut) = (0, 0);
        for j in 0..f.ny {
            for i in 0..f.nx {
                let p = f.pos(i, j);
                let inside = crate::ground::poly_distance(&site.corners, p) < -0.05;
                let beyond = p[1] > site.corners[2][1] && p[1] < site.corners[2][1] + crate::services::PORT_WATER && p[0] > site.corners[1][0].min(site.corners[0][0]) + 0.05 && p[0] < site.corners[1][0].max(site.corners[0][0]) - 0.05;
                if before.at(i, j) < crate::water::WATER_LEVEL {
                    assert_eq!(f.at(i, j), before.at(i, j), "the water is left alone at {p:?}");
                } else if inside || beyond {
                    assert!((f.at(i, j) - street).abs() < 1e-3, "the quay at {p:?} is {} not the street's {street}", f.at(i, j));
                    quay += 1;
                    cut += (before.at(i, j) > street + 0.05) as usize;
                }
            }
        }
        assert!(quay > 40 && cut > 10, "{quay} {cut}");
        assert!(crate::services::backs_on_water(&g, &site));
    }

    #[test]
    fn a_port_backs_onto_the_water_joins_the_town_to_the_world_and_ships_its_goods() {
        let mut g = harbour();
        let roads = |g: &Game| (0..g.net.segs.len()).filter(|&s| g.net.segs[s].way.is_road()).collect::<Vec<_>>();
        assert!(g.build_service(Service::Port, [25.0, 18.8]).is_err(), "inland");
        let reach = g.reachable();
        assert!(roads(&g).iter().all(|&s| !reach[s]), "the street reaches nowhere yet");
        g.build_service(Service::Port, [22.0, 21.2]).unwrap();
        let reach = g.reachable();
        assert!(roads(&g).iter().all(|&s| reach[s]), "ships join it to the world");
        // A mill across the street from it.
        let k = g.plot_at([26.5, 18.9]).unwrap();
        g.zone_plot(k, Some(Zone::Ind));
        g.plots[k].building = Some(Building::new(BKind::Mill, 0));
        let (ps, ss) = spots(&g);
        g.workplaces(&ps, &ss, &crate::near::Tick::new(&g));
        assert_eq!(g.plots[k].st.freight, 0.0, "no dockworkers, no ships");
        let mill_here = |g: &Game, c: P| g.mill_sites().is_none_or(|ms| ms.iter().any(|&(d, r)| dist(d, c) <= r));
        assert!(!mill_here(&g, g.plots[k].centre));
        g.services[0].staff = Service::Port.staff();
        g.workplaces(&ps, &ss, &crate::near::Tick::new(&g));
        assert!(g.plots[k].st.freight > 0.99, "{}", g.plots[k].st.freight);
        assert!(mill_here(&g, g.plots[k].centre), "mills may come by a working port");
        // Shipping holds up better than rail once the lorries come.
        g.year_set(1930);
        g.workplaces(&ps, &ss, &crate::near::Tick::new(&g));
        let ts = era::truck_share(g.year_f());
        assert!(g.plots[k].st.freight > 1.0 - 0.5 * ts + 0.2, "{} vs rail {}", g.plots[k].st.freight, 1.0 - 0.5 * ts);
        // And it modernises.
        assert!(crate::modern::modernises(Service::Port));
    }

    #[test]
    fn a_mill_ships_by_rail_and_lorry_together() {
        let (mut g, _) = town(9);
        let k = 0;
        g.plots[k].building = Some(Building::new(BKind::Mill, 0));
        let spot = spots(&g).0[k].unwrap();
        let near = [(g.plots[k].centre, 6.0, 1.0)];
        let ships = |year: f32, rail: bool, road: bool| {
            let by_road = vec![road; g.net.segs.len()];
            let t = Trade { depots: if rail { &near } else { &[] }, pass_stations: &[], ports: &[], by_road: &by_road, econ: 1.0, ts: era::truck_share(year) };
            g.offer(k, spot, &t, &[]).freight
        };
        // With both, no slump as the lorries take over.
        for year in 1900..1960 {
            assert_eq!(ships(year as f32, true, true), 1.0, "{year}");
        }
        // By one alone: the railway fades, the lorries come to most of it.
        assert_eq!(ships(1900.0, true, false), 1.0);
        assert!((ships(1940.0, true, false) - 0.575).abs() < 1e-3);
        assert_eq!(ships(1900.0, false, true), 0.0);
        assert!((ships(1940.0, false, true) - 0.85).abs() < 1e-3);
    }

    #[test]
    fn a_college_is_earned_by_a_large_orderly_town_and_lifts_the_streets_around_it() {
        use crate::services::{COLLEGE_WEEKS, COLLEGE_RADIUS};
        let (mut g, [x, y]) = town(9);
        assert!(g.service_locked(Service::College).is_some(), "a college must be earned");
        assert!(g.build_service(Service::College, [x + 8.0, y + 1.6]).is_err());
        (g.town.stats.pop, g.town.stats.crime) = (600, 0.02);
        for _ in 0..COLLEGE_WEEKS - 1 {
            g.college_progress();
        }
        assert!(!g.town.college_unlocked);
        g.town.stats.crime = 0.1;
        g.college_progress();
        assert_eq!(g.town.college_streak, 0, "a bad month starts the count again");
        g.town.stats.crime = 0.02;
        for _ in 0..COLLEGE_WEEKS {
            g.college_progress();
        }
        assert!(g.town.college_unlocked && g.service_locked(Service::College).is_none());
        assert!(g.log.iter().any(|m| m.contains("endow a college")), "the town hears of it");
        let built = [y + 1.6, y - 1.6].iter().any(|&z| g.build_service(Service::College, [x + 8.0, z]).is_ok());
        assert!(built, "a college goes up beside the street");
        let c = g.services[0].centre();
        assert_eq!(g.services[0].kind.width() * g.services[0].kind.depth(), 4.0, "two by two");
        // Staffed, it lifts the plots near it, and draws newcomers.
        assert_eq!(g.colleges(), 0);
        g.services[0].staff = Service::College.staff();
        let (_, ss) = spots(&g);
        g.cover(&ss);
        assert_eq!(g.colleges(), 1);
        let near: Vec<f32> = g.plots.iter().filter(|p| dist(p.centre, c) < 3.0).map(|p| p.st.college).collect();
        assert!(!near.is_empty() && near.iter().all(|&v| v > 0.5), "{near:?}");
        assert!(g.plots.iter().filter(|p| dist(p.centre, c) > COLLEGE_RADIUS).all(|p| p.st.college == 0.0));
        // Refitted after the war, the campus grows, and so do its jobs.
        let before = g.site_jobs(0);
        g.services[0].tech = 5;
        assert_eq!(g.site_jobs(0), crate::services::COLLEGE_STAFF[5]);
        assert!(g.site_jobs(0) > before && g.services[0].staffing() < 1.0, "it has places to fill");
    }

    #[test]
    fn split_taxes_nonlinear_drag_and_loft_customers() {
        let mut g = Game::open(9);
        assert_eq!(g.res_tax(), BASE_TAX_PCT);
        assert_eq!(g.biz_tax(), BASE_TAX_PCT);
        g.adjust_res_tax(-2.0);
        g.adjust_biz_tax(3.0);
        assert_eq!((g.res_tax(), g.biz_tax()), (8.0, 13.0));
        // Gentle through 12%, steep at 16%.
        assert!((tax_drag(12.0) - 0.03).abs() < 1e-5);
        assert!(tax_drag(16.0) > 0.45);

        // High residential tax (>13%) triggers emigration in migration().
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.money = 1e6;
        g.build_way(&straight([x, y], [x + 12.0, y]), Way::Street, false);
        let k = (0..g.plots.len()).find(|&k| g.owns(g.plots[k].centre)).unwrap();
        g.plots[k].zone = Some(Zone::Res);
        let mut b = Building::new(BKind::Apartment, 0);
        b.occ = 100;
        b.cap = 100;
        g.plots[k].building = Some(b);
        g.plots[k].st.employed = 100;
        g.plots[k].st.desir = 0.8;
        g.town.tax_felt = 16.0;
        let mut st = Stats::default();
        let mut rng = Rng(42);
        g.migration(&mut st, &mut rng);
        assert!(st.departures > 0, "punitive 16% tax pushes residents to leave even when employed");

        // Shop Offer counts adaptively-reused brick loft residents as nearby customers.
        let (loft_i, shop_i) = (k, (0..g.plots.len()).find(|&j| j != k && g.owns(g.plots[j].centre) && dist(g.plots[j].centre, g.plots[k].centre) < 7.0).unwrap());
        let mut mill = Building::new(BKind::Mill, 0);
        mill.loft = true;
        mill.occ = 18;
        g.plots[loft_i].building = Some(mill);
        g.plots[shop_i].building = Some(Building::new(BKind::Shop, 0));
        let sp = route::spot_near(&g.net, lerp(g.plots[shop_i].front[0], g.plots[shop_i].front[1], 0.5), 2.0).unwrap();
        let near = vec![(loft_i, 2.0)];
        let tr = Trade { depots: &[], pass_stations: &[], ports: &[], by_road: &[], econ: 1.0, ts: 0.0 };
        let o = g.offer(shop_i, sp, &tr, &near);
        assert!(o.people >= 18.0, "brick loft residents should count as customers: {}", o.people);
    }
}

/// What could take a home's place (`Game::infill`).
enum Infill {
    /// Something bigger of this kind, with its neighbours.
    Gathers(BKind),
    /// This, on the same ground.
    Alone(Building),
}

/// What the town is short of, for density pressure (`Game::pressure`):
/// each 0 to 2, 1 about the usual shortfall.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wants {
    /// Homes: unmet housing demand against a hundredth of the town, and
    /// up to 1 more as the empty homes fall from 5% to none.
    pub res: f32,
    /// Shops: the shop jobs the town lacks against 3% of it.
    pub com: f32,
    /// Offices (`Game::office_need`): office buildings' worth of them it's
    /// short of, against two.
    pub office: f32,
    /// The share of the town's homes standing empty.
    pub vacancy: f32,
    /// How far housing demand lifts the land value new homes are chosen
    /// by (`Game::demand_lift`): none at the usual demand or less, up to
    /// `DEMAND_LIFT` at twice it, and less in a town under `CAP_POP`. A
    /// village has land beside it to spread onto: built dense from the
    /// start, map 47's test towns stood still at 340 people for 35 years.
    pub lift: f32,
    /// How much of a town it is: 1 from `CAP_POP` people, less in a
    /// smaller one. Demand builds no higher than usual in a village.
    pub town: f32,
    /// What the tall buildings can count on around them.
    pub around: crate::needs::Around,
}

impl Game {
    /// The decade-style buildings go up in now.
    pub fn style_now(&self) -> u8 {
        match self.year() {
            y if y >= 2000 => 5,
            y if y >= 1980 => 4,
            y if y >= 1960 => 3,
            y if y >= era::POSTWAR_YEAR => 2,
            y if y >= era::SHIFT_YEAR => 1,
            _ => 0,
        }
    }

    /// Whether a rail-era home on plot k would be a streetcar-suburb house:
    /// on or beside a line, well away from the depots and the mills.
    pub fn suburb_site(&self, k: usize) -> bool {
        if self.year() < SUBURB_YEAR || self.year() >= era::SHIFT_YEAR {
            return false;
        }
        let c = self.plots[k].centre;
        if self.net.nearest_on(c, 2.0, |s| s.tram).is_none() {
            return false;
        }
        let rail = Rail::new(self);
        let far = rail.depots(self).iter().all(|d| dist(self.services[d.0].centre(), c) >= SUBURB_FROM_DEPOT);
        let mills = self.plots.iter().any(|q| dist(q.centre, c) <= 4.0 && q.building.is_some_and(|b| b.zone() == Zone::Ind));
        far && !mills
    }

    /// The home that suits plot k today (`wide`: on two plots merged).
    pub fn home_for(&self, k: usize, motor: bool, wide: bool) -> BKind {
        self.home_kind(k, motor, wide, 0.0)
    }

    /// `home_for`, with the land value it goes by lifted by `lift`
    /// (`Game::demand_lift`).
    pub fn home_kind(&self, k: usize, motor: bool, wide: bool, lift: f32) -> BKind {
        let st = &self.plots[k].st;
        if !motor && self.suburb_site(k) {
            return BKind::Cottage;
        }
        let lv = if st.desir < 0.35 { st.land_value.min(LV_ROWHOUSE - 0.01) } else { st.land_value + lift };
        if motor {
            let y = self.year();
            let fm = lerp(self.plots[k].front[0], self.plots[k].front[1], 0.5);
            let car = self.car_ready_plot(k, route::spot_near(&self.net, fm, 1.6).map(|sp| sp.seg));
            if wide && y >= era::MODERN_YEAR && lv >= LV_TOWER && car {
                BKind::Tower
            } else if y >= era::POSTWAR_YEAR && lv >= LV_GARDEN && car {
                BKind::Garden
            } else if lv >= LV_APARTMENT && car {
                BKind::Apartment
            } else if lv >= LV_TOWNHOUSE {
                BKind::Townhouse
            } else {
                BKind::Detached
            }
        } else if lv >= LV_TENEMENT {
            BKind::Tenement
        } else if lv >= LV_ROWHOUSE {
            BKind::Rowhouse
        } else {
            BKind::Cottage
        }
    }

    /// What the town is short of (`Wants`), for density pressure.
    pub fn wants(&self) -> Wants {
        let pop = self.population() as f32;
        let (mut cap, mut occ, mut com_cap) = (0u32, 0u32, 0.0f32);
        for b in self.plots.iter().filter_map(|p| p.building) {
            match b.zone() {
                Zone::Res => {
                    cap += b.cap as u32;
                    occ += b.occ as u32;
                }
                Zone::Com if b.kind != BKind::Office => com_cap += b.cap as f32,
                _ => {}
            }
        }
        let vacancy = if cap > 0 { 1.0 - occ as f32 / cap as f32 } else { 0.0 };
        let res = (self.town.housing_demand / (0.01 * pop).max(10.0)).min(2.0) + ((0.05 - vacancy) * 20.0).clamp(0.0, 1.0);
        let com = (pop * 0.12 + self.air_shops() - com_cap) / (0.03 * pop).max(20.0);
        let office = self.office_need() / 2.0;
        let res = res.min(2.0);
        let town = (pop / CAP_POP).min(1.0);
        let lift = DEMAND_LIFT * (res - 1.0).clamp(0.0, 1.0) * town;
        Wants { res, com: com.clamp(0.0, 2.0), office: office.clamp(0.0, 2.0), vacancy, lift, town, around: self.around() }
    }

    /// How many floors `b` goes up with on plot k: as many as the town
    /// wants there (`floors_wanted`), or as the water, the ladders, the
    /// roads and lines and the parking around can serve (`needs`). Decided
    /// once, so a standing building never changes height as land values
    /// move or the town's services fall behind.
    pub fn floors_for(&self, k: usize, b: &Building, want: &Wants) -> u8 {
        let floors = self.floors_wanted(k, b, want);
        if floors <= crate::needs::EXEMPT_FLOORS { floors } else { floors.min(self.height_limit(k, b, &want.around).0) }
    }

    /// The usual floors and the most for `b` on plot k.
    pub(crate) fn most_here(&self, k: usize, b: &Building) -> (u8, u8) {
        // A whole block goes up that high only on a big road with transit.
        if b.plots() >= crate::lots::WHOLE_BLOCK && !(matches!(self.front_way(k), Some(Way::Avenue | Way::Boulevard)) && self.on_transit(k, &self.depot_spots())) {
            let mut half = *b;
            (half.wide, half.deep) = (2, 2);
            return (half.usual_floors(), half.top_floors());
        }
        (b.usual_floors(), b.top_floors())
    }

    /// How many floors the town wants `b` to have on plot k: its usual
    /// ones, and the more the town wants such room there
    /// (`Game::pressure`) the more, up to the most its era builds on its
    /// ground. A village builds only the usual (`Wants::town`), and
    /// neighbours go up to different heights.
    pub fn floors_wanted(&self, k: usize, b: &Building, want: &Wants) -> u8 {
        let (usual, top) = self.most_here(k, b);
        let own = 0.7 + 0.1 * (b.variant % 4) as f32;
        usual + (top.saturating_sub(usual) as f32 * self.push_for(k, b, want) * own).round() as u8
    }

    /// The big building plot k suits, on two plots: offices where shops
    /// are, if the town wants them, or the homes its land takes.
    pub(crate) fn tall_kind(&self, k: usize, want: &Wants) -> Option<Building> {
        let p = &self.plots[k];
        let zone = p.zone.or(p.building.map(|b| b.zone()))?;
        let kind = match zone {
            Zone::Com if want.office > 0.0 && p.st.land_value >= LV_OFFICE => BKind::Office,
            Zone::Res => self.home_kind(k, self.year() >= era::SHIFT_YEAR, true, self.demand_lift(k, want)),
            _ => return None,
        };
        let mut b = Building::new(kind, p.building.map_or(0, |b| b.variant));
        b.style = self.style_now();
        b.wide = 2.max(p.lots);
        if kind == BKind::Office && self.lot_limits(k).1 > 1 {
            b.deep = 2;
        }
        Some(b)
    }

    /// How hard the town pushes to build `b` big on plot k, 0 to 1: from
    /// the base pressure for room of its kind (`PRESSURE_REF`) up to
    /// `TOP_PRESSURE`, and less in a village (`Wants::town`). Houses and
    /// works aren't pushed.
    pub fn push_for(&self, k: usize, b: &Building, want: &Wants) -> f32 {
        let short = match (b.kind, b.zone()) {
            (BKind::Office, _) => want.office,
            (kind, Zone::Res) if !kind.wealthy() => want.res,
            (_, Zone::Com) => want.com,
            _ => return 0.0,
        };
        ((self.pressure(k, short) - PRESSURE_REF) / (TOP_PRESSURE - PRESSURE_REF)).clamp(0.0, 1.0) * want.town
    }

    /// Density pressure on plot k: the town's want for what would go up
    /// there (`Wants`, 0 to 2) times the plot's desirability and land
    /// value, so neither demand nor dear land alone builds it up.
    pub fn pressure(&self, k: usize, want: f32) -> f32 {
        let st = &self.plots[k].st;
        want * st.desir * st.land_value
    }

    /// How fast plot k builds up against the base pace: half with little
    /// pressure, up to three times with a lot.
    fn pace(&self, k: usize, want: f32) -> f32 {
        (self.pressure(k, want) / PRESSURE_REF).clamp(0.5, 3.0)
    }

    /// The most of one kind of rebuilding a week: `base` in a town of up
    /// to `CAP_POP`, in step with its size beyond, and with its demand
    /// past the usual.
    fn density_cap(&self, base: u32, want: f32) -> u32 {
        let pop = self.population() as f32;
        (base as f32 * (pop / CAP_POP).max(1.0) * want.max(1.0)).round() as u32
    }

    /// How much strong housing demand lifts the land value plot k's new
    /// home is chosen by: `Wants::lift` on the most desirable land, none
    /// on the least.
    fn demand_lift(&self, k: usize, want: &Wants) -> f32 {
        want.lift * self.plots[k].st.desir.clamp(0.0, 1.0)
    }

    /// Whether plot k is on transit: a streetcar or bus line near, or a
    /// depot (`depots`) within its land-value reach.
    pub(crate) fn on_transit(&self, k: usize, depots: &[P]) -> bool {
        let c = self.plots[k].centre;
        depots.iter().any(|&d| dist(d, c) < 8.0) || self.net.nearest_on(c, 2.5, |s| s.tram || s.bus).is_some()
    }

    /// Where the railway's passenger stations stand (for transit & downtown access).
    pub(crate) fn depot_spots(&self) -> Vec<P> {
        let rail = Rail::new(self);
        rail.passenger_depots(self).iter().map(|d| self.services[d.0].centre()).collect()
    }

    /// The kind of way plot k fronts.
    pub(crate) fn front_way(&self, k: usize) -> Option<Way> {
        let p = &self.plots[k];
        route::spot_near(&self.net, lerp(p.front[0], p.front[1], 0.5), 1.6).map(|sp| self.net.segs[sp.seg].way)
    }

    /// The office jobs the town would take, in office buildings
    /// (`BKind::capacity`): from 1970, all the jobs it's short of. From
    /// 1890 until then, its banks, insurers and head offices' share of the
    /// town (`OFFICE_SHARE`) less the offices it has, while it isn't awash
    /// with open jobs.
    pub fn office_need(&self) -> f32 {
        let y = self.year_f();
        if y < OFFICE_YEAR {
            return 0.0;
        }
        let s = &self.town.stats;
        let (pop, jobs, employed) = (s.pop as f32, s.jobs as f32, s.employed as f32);
        let short = (pop - employed) + pop * 0.05 - (jobs - employed);
        let need = if self.year() >= era::MODERN_YEAR {
            short - pop * 0.05 * Game::grown(pop)
        } else {
            let share = OFFICE_SHARE.windows(2).find(|w| y < w[1].0).map_or(OFFICE_SHARE[2].1, |w| w[0].1 + (w[1].1 - w[0].1) * (y - w[0].0) / (w[1].0 - w[0].0));
            (share * pop - self.office_jobs()).min(short + pop * 0.05)
        };
        (need.max(0.0) + self.employers_waiting()[1]) / BKind::Office.capacity() as f32
    }

    /// The jobs its office buildings hold.
    fn office_jobs(&self) -> f32 {
        self.plots.iter().filter_map(|p| p.building).filter(|b| b.kind == BKind::Office && !b.abandoned).map(|b| b.cap as f32).sum()
    }

    /// The least office building worth putting up, in the units of
    /// `office_need`: a share of those standing, so the bigger a city's
    /// downtown, the bigger what's added to it.
    fn office_project(&self) -> f32 {
        (OFFICE_PROJECT * self.office_jobs()).min(OFFICE_PROJECT_MOST) / BKind::Office.capacity() as f32
    }

    /// The jobs an office building going up may hold with `need` of them
    /// wanted (`office_need`) and `stand` jobs in the offices there are:
    /// no more than the town would fill, nor than `OFFICE_MOST` of its
    /// offices in one (more or less, by `variant`).
    fn office_room(&self, need: f32, stand: f32, variant: u8) -> f32 {
        let wanted = need * BKind::Office.capacity() as f32;
        let most = (OFFICE_MOST + 0.05 * (variant % 4) as f32) * (stand + wanted);
        wanted.min(most.max(2.0 * BKind::Office.capacity() as f32)) / OFFICE_FILL
    }

    /// Whether plot k's store would sell to a developer for offices: on
    /// dear land, and half empty, or else on transit with the town
    /// wanting offices enough (`want`). Before 1970 offices stand only
    /// where there's transit.
    fn store_for_sale(&self, k: usize, want: f32, depots: &[P]) -> bool {
        let p = &self.plots[k];
        p.building.is_some_and(|b| {
            (matches!(b.kind, BKind::Shop | BKind::Store) || (b.kind == BKind::Office && b.held_low() && b.age_weeks >= INFILL_AGE))
                && b.fire == 0
                && !b.ruin
                && p.st.land_value >= LV_OFFICE
                && !self.kept_as_built(k)
                && (!b.thriving() || self.pressure(k, want) >= PRESSURE_REF)
                && ((!b.thriving() && self.year() >= era::MODERN_YEAR) || self.on_transit(k, depots))
        })
    }

    /// Whether a developer could buy plot j for a bigger block of homes:
    /// lower homes past `INFILL_AGE` on land the town wants to build up,
    /// or an empty plot zoned for homes.
    fn home_for_sale(&self, j: usize, want: &Wants) -> bool {
        let p = &self.plots[j];
        p.zone == Some(Zone::Res)
            && p.st.linked
            && !p.parking
            && !p.green
            && !self.kept_as_built(j)
            && p.building.is_none_or(|b| b.fire == 0 && !b.ruin && !b.suburb && !b.loft && (!b.kind.big() || b.held_low()) && b.kind != BKind::Farmstead && b.age_weeks >= INFILL_AGE && self.pressure(j, want.res) >= PRESSURE_REF)
    }

    /// What could take the place of the home on plot k, if it's one to
    /// rebuild: full, well kept and no longer new.
    fn infill(&self, k: usize, motor: bool, want: &Wants) -> Option<Infill> {
        let p = &self.plots[k];
        let b = p.building?;
        if b.zone() != Zone::Res || b.abandoned || b.fire > 0 || b.ruin || b.suburb || b.loft || (b.kind.big() && !b.held_low()) {
            return None;
        }
        if b.age_weeks < INFILL_AGE || b.occupancy() < 0.9 || b.condition < 0.5 || p.st.desir < 0.4 || self.kept_as_built(k) {
            return None;
        }
        // Homes merged already, and with the pressure up any on a big
        // road, go for something bigger with their neighbours.
        let gathers = b.wide > 1 || (motor && self.pressure(k, want.res) >= DIRECT_PRESSURE && self.lot_limits(k) != crate::lots::LOT_STREET);
        let kind = self.home_kind(k, motor, gathers, self.demand_lift(k, want));
        if gathers && matches!(kind, BKind::Apartment | BKind::Garden | BKind::Tower) && kind.era_rank() >= b.kind.era_rank() {
            return Some(Infill::Gathers(kind));
        }
        self.infill_alone(k, kind, want)
    }

    /// A home of this kind in place of the one on plot k, on the same
    /// ground, if it's no older a kind and has a good deal more room.
    fn infill_alone(&self, k: usize, kind: BKind, want: &Wants) -> Option<Infill> {
        let b = self.plots[k].building?;
        if kind.era_rank() < b.kind.era_rank() || kind.wealthy() || kind.big() {
            return None;
        }
        let mut nb = Building::new(kind, b.variant);
        nb.wide = b.wide;
        nb.style = self.style_now();
        nb.setting = b.setting;
        nb.roomy = b.roomy;
        nb.floors = self.floors_for(k, &nb, want);
        nb.cap = nb.level_cap();
        (nb.cap as f32 >= b.cap as f32 * INFILL_GAIN).then_some(Infill::Alone(nb))
    }

    /// Whether offices could go up on plot k, if it has others beside it
    /// to take in: a store or low offices for sale (`store_for_sale`), or
    /// an empty shop plot on an avenue or boulevard with transit and the
    /// pressure up.
    fn office_site(&self, k: usize, want: f32, depots: &[P]) -> bool {
        if self.plots[k].building.is_some() {
            return self.store_for_sale(k, want, depots);
        }
        self.empty_for(k, Zone::Com)
            && self.plots[k].st.land_value >= LV_OFFICE
            && self.pressure(k, want) >= DIRECT_PRESSURE
            && matches!(self.front_way(k), Some(Way::Avenue | Way::Boulevard))
            && self.on_transit(k, depots)
    }

    /// While the town wants offices (from 1890), they go up on the best of
    /// the sites on offer this week (`office_site`): stores on dear blocks
    /// bought out, thriving ones where there's transit and the pressure's
    /// up and half-empty ones (from 1970 without transit too), low offices
    /// pulled down, and empty plots, those beside each other taken
    /// together. Builders go first for the site that holds most, so the
    /// tallest stand where the land is dearest and there's water, ladders,
    /// a way in and parking for them. They pass over one that holds less
    /// than half a project (`office_project`), unless employers for two are
    /// waiting already.
    fn offices_week(&mut self, want: &Wants, rand: &mut dyn FnMut() -> f32) {
        let mut need = self.office_need();
        let project = self.office_project();
        if need < 0.5_f32.max(project) {
            return;
        }
        let a_building = BKind::Office.capacity() as f32;
        let depots = self.depot_spots();
        let mut stand = self.office_jobs();
        let mut joins = crate::lots::Joins::new(&self.plots);
        let mut sites: Vec<bool> = crate::par::map(self.plots.len(), 256, |k| self.office_site(k, want.office, &depots));
        let open: Vec<usize> = (0..sites.len())
            .filter(|&k| sites[k])
            .filter(|&k| {
                let chance = match self.plots[k].building {
                    Some(b) => INFILL_P * if b.thriving() { self.pace(k, want.office) } else { 1.0 },
                    None => 0.35,
                };
                rand() <= chance
            })
            .collect();
        let looks: Vec<u8> = open.iter().map(|&k| self.plots[k].building.map_or_else(|| self.site_variant(k), |b| b.variant)).collect();
        // What each would hold, if it were the first.
        let held = crate::par::map(open.len(), 4, |i| {
            let (k, v) = (open[i], looks[i]);
            self.develop(k, BKind::Office, v, self.office_room(need, stand, v), want, &joins, |j| sites[j]).map_or(0, |(_, b)| b.cap)
        });
        let mut order: Vec<usize> = (0..open.len()).filter(|&i| held[i] > 0).collect();
        order.sort_by_key(|&i| (std::cmp::Reverse(held[i]), i));
        let most = self.density_cap(OFFICE_INFILL_MAX, want.office);
        let (mut offices, mut tallest) = (0, 0);
        for i in order {
            if need < 0.5 || offices >= most {
                break;
            }
            let (k, v) = (open[i], looks[i]);
            if joins.gone[k] {
                continue;
            }
            let room = self.office_room(need, stand, v);
            // (With what's gone up since, and those waiting fewer.)
            let Some((lot, nb)) = self.develop(k, BKind::Office, v, room, want, &joins, |j| !joins.gone[j] && sites[j]) else { continue };
            // Only where the town would fill most of it, and for a good
            // deal more than any offices that stand there.
            let stood: f32 = lot.takes.iter().chain([&k]).filter_map(|&j| self.plots[j].building).filter(|b| b.kind == BKind::Office).map(|b| b.cap as f32).sum();
            let cap = nb.cap as f32;
            if cap > room || cap < stood * INFILL_GAIN || (need < 2.0 * project && cap / a_building < 0.5 * project) {
                continue;
            }
            self.build_lot(k, lot, nb, &mut joins);
            sites[k] = false;
            need -= (cap - stood) / a_building;
            stand += cap - stood;
            offices += 1;
            tallest = tallest.max(nb.floors);
        }
        self.drop_gone(&joins.gone);
        if offices > 0 {
            self.say(&format!("Offices are going up: {offices} new office building(s), up to {tallest} floors."));
        }
    }

    /// Infill: full, well-kept homes on land grown valuable are replaced by
    /// denser ones while people are looking for homes, faster and denser
    /// the more the town wants homes and the more desirable and dear the
    /// land (`Game::pressure`). And offices go up (`offices_week`).
    pub(crate) fn densify(&mut self, rand: &mut dyn FnMut() -> f32) {
        let mut done: Vec<(&'static str, BKind)> = Vec::new();
        let want = self.wants();
        self.offices_week(&want, rand);
        if self.town.housing_demand < 5.0 && want.vacancy > 0.05 {
            return;
        }
        let motor = self.year() >= era::SHIFT_YEAR;
        let infill_cap = self.density_cap(INFILL_MAX, want.res);
        let mut joins = crate::lots::Joins::new(&self.plots);
        // What could take each home's place (none of it changes as others
        // are rebuilt, so every home is looked at across the cores).
        let looked = crate::par::map(self.plots.len(), 128, |k| self.infill(k, motor, &want));
        for (k, infill) in looked.into_iter().enumerate() {
            if done.len() as u32 >= infill_cap {
                break;
            }
            let Some(mut infill) = infill.filter(|_| !joins.gone[k]) else { continue };
            let b = self.plots[k].building.unwrap();
            if let Infill::Gathers(kind) = infill {
                if rand() > INFILL_P * self.pace(k, want.res) {
                    continue;
                }
                if let Some((lot, mut nb)) = self.develop(k, kind, b.variant, HOMES_MOST * self.town.housing_demand, &want, &joins, |j| !joins.gone[j] && self.home_for_sale(j, &want)) {
                    if lot.takes.is_empty() && lot.deep == 1 {
                        nb.roomy = b.roomy;
                        nb.cap = nb.level_cap();
                    }
                    let stood: f32 = lot.takes.iter().chain([&k]).filter_map(|&j| self.plots[j].building).map(|b| b.cap as f32).sum();
                    if nb.cap as f32 >= stood * INFILL_GAIN {
                        self.town.housing_demand = (self.town.housing_demand - (nb.cap - nb.occ) as f32).max(0.0);
                        done.push((b.name(), kind));
                        self.build_lot(k, lot, nb, &mut joins);
                    }
                    continue;
                }
                let Some(i) = self.infill_alone(k, self.home_kind(k, motor, false, self.demand_lift(k, &want)), &want) else { continue };
                infill = i;
            }
            let Infill::Alone(mut nb) = infill else { continue };
            if rand() > INFILL_P * self.pace(k, want.res) {
                continue;
            }
            nb.occ = b.occ.min(nb.cap);
            self.town.housing_demand = (self.town.housing_demand - (nb.cap - nb.occ) as f32).max(0.0);
            self.plots[k].building = Some(nb);
            done.push((b.name(), nb.kind));
        }
        self.drop_gone(&joins.gone);
        if !done.is_empty() {
            let mut groups: Vec<((&str, BKind), usize)> = Vec::new();
            for d in done {
                match groups.iter_mut().find(|(g, _)| *g == d) {
                    Some((_, n)) => *n += 1,
                    None => groups.push((d, 1)),
                }
            }
            let parts: Vec<String> = groups.iter().map(|((a, b), n)| format!("{n} {} replaced by {}", a.to_lowercase(), b.name().to_lowercase())).collect();
            self.say(&format!("Land values are climbing: {}.", parts.join("; ")));
        }
    }
}

#[cfg(test)]
mod density_tests {
    use super::*;

    /// A game in `year` with an avenue off the road's end, its plots
    /// zoned `zone`, linked, at desirability `desir` and land value `lv`.
    fn avenue(year: i32, zone: Zone, desir: f32, lv: f32) -> (Game, Vec<usize>) {
        let mut g = Game::open(9);
        g.money = 1e7;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.year_set(year);
        g.build_way(&straight([x, y], [x + 16.0, y]), Way::Avenue, false);
        let ks: Vec<usize> = (0..g.plots.len()).filter(|&k| g.front_way(k) == Some(Way::Avenue)).collect();
        assert!(ks.len() > 8);
        for &k in &ks {
            let p = &mut g.plots[k];
            p.zone = Some(zone);
            p.st.desir = desir;
            p.st.land_value = lv;
            p.st.linked = true;
        }
        (g, ks)
    }

    /// The town's figures for the jobs it's short of: `office_need` from 1970.
    fn short_of_jobs(g: &mut Game, offices: f32) {
        let s = &mut g.town.stats;
        s.pop = 10_000;
        s.employed = 8_000;
        s.jobs = 8_000;
        let need = (2_000.0 + 500.0) / BKind::Office.capacity() as f32;
        assert!(need >= offices);
    }

    #[test]
    fn density_pressure_is_demand_desirability_and_land_value_together() {
        let (mut g, ks) = avenue(1950, Zone::Res, 0.6, 0.5);
        let k = ks[0];
        for &j in &ks {
            let mut b = Building::new(BKind::Detached, 0);
            b.occ = b.cap / 2;
            g.plots[j].building = Some(b);
        }
        // Half the homes empty and no one looking: no want, no pressure.
        g.town.housing_demand = 0.0;
        let w = g.wants();
        assert!(w.vacancy > 0.4 && w.res == 0.0, "{w:?}");
        assert_eq!(g.pressure(k, w.res), 0.0);
        // Demand of a hundredth of the town is the usual want; twice that
        // the most.
        g.town.housing_demand = 0.01 * g.population() as f32 + 10.0;
        let w1 = g.wants().res;
        g.town.housing_demand = 1000.0;
        let w2 = g.wants().res;
        assert!((1.0..2.0).contains(&w1) && w2 == 2.0, "{w1} {w2}");
        // The same want builds up desirable, dear land harder.
        let p = g.pressure(k, 1.0);
        assert!((p - 0.3).abs() < 1e-5, "{p}");
        g.plots[k].st.land_value = 0.0;
        assert_eq!(g.pressure(k, 2.0), 0.0, "demand alone doesn't build up land no one values");
        g.plots[k].st.land_value = 1.0;
        g.plots[k].st.desir = 0.0;
        assert_eq!(g.pressure(k, 2.0), 0.0, "nor on land no one wants to live on");
        // Pace from half to three times; the caps grow with the town and
        // its demand.
        g.plots[k].st.desir = 0.9;
        assert_eq!(g.pace(k, 0.0), 0.5);
        assert_eq!(g.pace(k, 2.0), 3.0);
        let small = g.density_cap(INFILL_MAX, 1.0);
        assert_eq!(small, INFILL_MAX, "a small town keeps the base cap");
        for &j in &ks {
            g.plots[j].building.as_mut().unwrap().occ = 600;
        }
        let pop = g.population() as f32;
        assert!(pop > 4.0 * CAP_POP);
        assert_eq!(g.density_cap(INFILL_MAX, 2.0), (INFILL_MAX as f32 * pop / CAP_POP * 2.0).round() as u32);
    }

    #[test]
    fn strong_demand_on_desirable_land_rebuilds_homes_sooner_and_denser() {
        // Full cottages on an avenue in 1950: rebuilt as their land and
        // the demand allow, a few rolls of the dice a week.
        // In a town of `town` besides them.
        let run = |town: u16, demand: f32, desir: f32, lv: f32| {
            let (mut g, ks) = avenue(1950, Zone::Res, desir, lv);
            let far = (0..g.plots.len()).find(|k| !ks.contains(k)).unwrap();
            let mut rest = Building::new(BKind::Tower, 0);
            (rest.wide, rest.cap, rest.occ) = (2, town + town / 10, town);
            g.plots[far].building = Some(rest);
            // Two standing empty: a few percent of the homes, so only
            // the demand counts.
            for (i, &k) in ks.iter().enumerate() {
                let mut b = Building::new(BKind::Cottage, 0);
                b.occ = if i < 2 { 0 } else { b.cap };
                b.age_weeks = 60;
                g.plots[k].building = Some(b);
            }
            assert!(g.wants().vacancy > 0.05);
            let mut r = 0.0f32;
            let mut weeks = 0;
            while weeks < 40 && g.plots.iter().any(|p| p.building.is_some_and(|b| b.kind == BKind::Cottage && b.occ > 0)) {
                g.town.housing_demand = demand;
                g.densify(&mut || {
                    r = (r + 0.037) % 0.2;
                    r
                });
                weeks += 1;
            }
            let kinds: Vec<BKind> = g.plots.iter().filter_map(|p| p.building).map(|b| b.kind).collect();
            (weeks, kinds)
        };
        let (slow, _) = run(2500, 6.0, 0.6, 0.7);
        let (fast, kinds) = run(2500, 1000.0, 0.6, 0.7);
        assert!(fast * 2 < slow, "a town crying out for homes rebuilds faster: {fast} weeks against {slow}");
        assert!(kinds.contains(&BKind::Garden), "{kinds:?}");
        // Land just short of garden apartments gets them only while the
        // town is crying out for homes, and only where it's desirable.
        let (_, usual) = run(2500, 6.0, 0.9, 0.58);
        let (_, crying) = run(2500, 1000.0, 0.9, 0.58);
        let (_, drab) = run(2500, 1000.0, 0.4, 0.58);
        assert!(!usual.contains(&BKind::Garden), "{usual:?}");
        assert!(crying.contains(&BKind::Garden), "{crying:?}");
        assert!(!drab.contains(&BKind::Garden), "{drab:?}");
        // Nor in a village, with land beside it to spread onto.
        let (_, village) = run(200, 1000.0, 0.9, 0.58);
        assert!(!village.contains(&BKind::Garden), "{village:?}");
    }

    #[test]
    fn thriving_stores_on_a_transit_avenue_are_bought_out_for_offices() {
        let shops = |transit: bool| {
            let (mut g, ks) = avenue(1975, Zone::Com, 0.8, 0.85);
            for &k in &ks {
                let mut b = Building::new(BKind::Store, 0);
                b.occ = b.cap;
                g.plots[k].building = Some(b);
            }
            if transit {
                let c = g.plots[ks[0]].centre;
                let fm = lerp(g.plots[ks[0]].front[0], g.plots[ks[0]].front[1], 0.5);
                let s = route::spot_near(&g.net, fm, 1.6).unwrap().seg;
                g.net.segs[s].bus = true;
                assert!(g.on_transit(ks[0], &[]), "{c:?}");
            }
            short_of_jobs(&mut g, 4.0);
            let n = g.plots.len();
            for _ in 0..10 {
                g.densify(&mut || 0.0);
            }
            let offices: Vec<Building> = g.plots.iter().filter_map(|p| p.building).filter(|b| b.kind == BKind::Office).collect();
            (offices, n - g.plots.len())
        };
        let (none, _) = shops(false);
        assert!(none.is_empty(), "no transit, no buyout of a thriving store");
        // Nor does a half-empty store between two thriving ones take one
        // of them with it.
        let (mut g, ks) = avenue(1975, Zone::Com, 0.8, 0.85);
        for (i, &k) in ks.iter().enumerate() {
            let mut b = Building::new(BKind::Store, 0);
            b.occ = if i == 4 { 0 } else { b.cap };
            g.plots[k].building = Some(b);
        }
        short_of_jobs(&mut g, 4.0);
        g.densify(&mut || 0.0);
        assert!(!g.plots.iter().any(|p| p.building.is_some_and(|b| b.kind == BKind::Office)));
        let (offices, joined) = shops(true);
        assert!(offices.len() >= 2, "{}", offices.len());
        assert!(offices.iter().all(|b| b.wide == 2));
        assert_eq!(joined, offices.len(), "each office on two stores' plots");
    }

    #[test]
    fn a_crowded_avenue_builds_tower_blocks_and_offices_outright_from_1970() {
        let build = |year: i32, zone: Zone, demand: f32| {
            let (mut g, _) = avenue(year, zone, 0.85, 0.95);
            short_of_jobs(&mut g, 4.0);
            let mut rng = Rng(7);
            for _ in 0..12 {
                g.town.housing_demand = demand;
                g.growth(&mut Stats::default(), &mut rng);
            }
            g.plots.iter().filter_map(|p| p.building).map(|b| (b.kind, b.wide)).collect::<Vec<_>>()
        };
        let towers = build(1975, Zone::Res, 5000.0);
        assert!(towers.iter().any(|&(k, w)| k == BKind::Tower && w == 2), "{towers:?}");
        // Not with fewer looking than half a tower block holds.
        let quiet = build(1975, Zone::Res, 70.0);
        assert!(!quiet.iter().any(|&(k, _)| k.big()), "{quiet:?}");
        let early = build(1960, Zone::Res, 5000.0);
        assert!(!early.iter().any(|&(k, _)| k.big()), "{early:?}");
        // Offices need transit.
        let (mut g, ks) = avenue(1975, Zone::Com, 0.85, 0.95);
        short_of_jobs(&mut g, 4.0);
        for _ in 0..12 {
            g.densify(&mut || 0.0);
        }
        assert!(!g.plots.iter().any(|p| p.building.is_some_and(|b| b.kind == BKind::Office)));
        let fm = lerp(g.plots[ks[0]].front[0], g.plots[ks[0]].front[1], 0.5);
        let s = route::spot_near(&g.net, fm, 1.6).unwrap().seg;
        g.net.segs[s].bus = true;
        for _ in 0..12 {
            g.densify(&mut || 0.0);
        }
        assert!(g.plots.iter().any(|p| p.building.is_some_and(|b| b.kind == BKind::Office && b.wide == 2)));
    }

    /// An avenue of thriving shops with buses in 1975, its plots `ks`.
    fn bus_avenue() -> (Game, Vec<usize>) {
        let (mut g, ks) = avenue(1975, Zone::Com, 0.85, 0.95);
        for &k in &ks {
            let mut b = Building::new(BKind::Store, 0);
            b.occ = b.cap;
            g.plots[k].building = Some(b);
            let fm = lerp(g.plots[k].front[0], g.plots[k].front[1], 0.5);
            let s = route::spot_near(&g.net, fm, 1.6).unwrap().seg;
            g.net.segs[s].bus = true;
        }
        (g, ks)
    }

    #[test]
    fn an_office_takes_on_as_many_as_it_holds_whoever_lives_near() {
        let (mut g, ks) = bus_avenue();
        let (o, s) = (ks[0], ks[1]);
        let mut b = Building::new(BKind::Office, 0);
        (b.style, b.wide, b.floors) = (3, 2, 20);
        b.cap = b.level_cap();
        g.plots[o].building = Some(b);
        let t = Trade { depots: &[], pass_stations: &[], ports: &[], by_road: &[], econ: 1.0, ts: 1.0 };
        let sp = route::spot_near(&g.net, lerp(g.plots[o].front[0], g.plots[o].front[1], 0.5), 1.6).unwrap();
        assert_eq!(g.offer(o, sp, &t, &[]).jobs, b.cap as f32, "no one near, and every desk taken");
        // Hard times and a poor address leave some empty.
        assert!(g.offer(o, sp, &Trade { econ: 0.6, ..t }, &[]).jobs < 0.7 * b.cap as f32);
        g.plots[o].st.desir = 0.2;
        assert!(g.offer(o, sp, &t, &[]).jobs < 0.7 * b.cap as f32);
        // Nor does it take trade from the shop beside it.
        assert_eq!(g.offer(s, sp, &t, &[(o, 1.0)]).shops, g.plots[s].building.unwrap().cap as f32);
    }

    #[test]
    fn a_city_of_offices_still_builds_more_and_the_tallest_go_up_first() {
        let (mut g, ks) = bus_avenue();
        // A great many offices standing somewhere else, all full.
        let far = (0..g.plots.len()).find(|k| !ks.contains(k)).unwrap();
        let mut rest = Building::new(BKind::Office, 0);
        (rest.wide, rest.floors, rest.cap, rest.occ) = (2, 100, 60_000, 60_000);
        rest.age_weeks = 100;
        g.plots[far].building = Some(rest);
        let project = g.office_project() * BKind::Office.capacity() as f32;
        assert!((project - OFFICE_PROJECT_MOST).abs() < 1.0, "{project}: not a tenth of what stands");
        // One end of the avenue is dearer than the other: it's built up
        // first, and higher.
        let (dear, cheap) = ks.split_at(ks.len() / 2);
        dear.iter().for_each(|&k| g.plots[k].st.land_value = 1.3);
        cheap.iter().for_each(|&k| g.plots[k].st.land_value = 0.72);
        let s = &mut g.town.stats;
        (s.pop, s.employed, s.jobs) = (100_000, 90_000, 90_000);
        g.densify(&mut || 0.0);
        let new: Vec<&crate::plots::Plot> = g.plots.iter().filter(|p| p.building.is_some_and(|b| b.kind == BKind::Office && b.age_weeks == 0)).collect();
        assert!(!new.is_empty());
        let top = new.iter().max_by_key(|p| p.building.unwrap().floors).unwrap();
        assert!(top.st.land_value > 1.0, "{} floors on land worth {}", top.building.unwrap().floors, top.st.land_value);
    }

    #[test]
    fn a_building_holds_what_its_floors_do() {
        use BKind::*;
        // A usual new one holds what the town reckons on.
        for kind in [Cottage, Detached, Rowhouse, Tenement, Shop, Store, Mill, Factory, Apartment, Townhouse, Garden] {
            assert_eq!(Building::new(kind, 0).cap, kind.capacity(), "{kind:?}");
        }
        // Twice the floors or twice the plots, twice the room.
        let mut b = Building::new(Office, 0);
        (b.style, b.wide, b.floors) = (3, 2, 6);
        let six = b.level_cap();
        b.floors = 12;
        assert_eq!(b.level_cap(), 2 * six);
        b.wide = 4;
        assert_eq!(b.level_cap(), 4 * six);
        // Its level is its upkeep, not its size.
        b.level = 3;
        assert_eq!(b.level_cap(), 4 * six);
        // The eras' tops, by the ground covered.
        for (style, one, two) in [(0, 5, 8), (1, 5, 12), (2, 4, 12), (3, 5, 15), (4, 5, 15), (5, 6, 20)] {
            let mut b = Building::new(Tower, 0);
            b.style = style;
            assert_eq!(b.top_floors(), one);
            b.wide = 2;
            assert_eq!(b.top_floors(), two);
            assert!(b.usual_floors() < two);
        }
    }

    #[test]
    fn demand_on_desirable_dear_land_builds_higher_up_to_the_eras_top() {
        let (g, ks) = avenue(1975, Zone::Res, 0.9, 1.0);
        let mut b = Building::new(BKind::Tower, 3);
        (b.style, b.wide) = (3, 2);
        let at = |res: f32, town: f32| g.floors_for(ks[0], &b, &Wants { res, town, ..Default::default() });
        let usual = b.usual_floors();
        assert_eq!(at(0.0, 1.0), usual, "no call for it");
        assert_eq!(at(2.0, 1.0), 15, "all the call there is, up to the era's top");
        let some = at(1.0, 1.0);
        assert!(usual < some && some < 15, "{some}");
        assert_eq!(at(2.0, 0.0), usual, "nor any higher in a village");
        // Neighbours aren't all one height.
        let mut low = b;
        low.variant = 0;
        assert!(g.floors_for(ks[0], &low, &Wants { res: 2.0, town: 1.0, ..Default::default() }) < 15);
        // A house is a house, and a mill goes by its level.
        for kind in [BKind::Detached, BKind::Factory] {
            let b = Building::new(kind, 3);
            assert_eq!(g.floors_for(ks[0], &b, &Wants { res: 2.0, com: 2.0, office: 2.0, town: 1.0, ..Default::default() }), b.usual_floors());
        }
    }

    #[test]
    fn a_low_building_gains_a_storey_with_its_level_and_a_tower_never_does() {
        let (mut g, ks) = avenue(1975, Zone::Res, 0.9, 0.9);
        g.town.fire_unlocked = false;
        let put = |g: &mut Game, k: usize, kind: BKind, wide: u8| {
            let mut b = Building::new(kind, 0);
            (b.style, b.wide) = (3, wide);
            b.floors = b.usual_floors();
            b.cap = b.level_cap();
            b.occ = b.cap;
            b.streak = LEVEL_WEEKS[0];
            g.plots[k].building = Some(b);
            g.plots[k].st.police = 1.0;
            b
        };
        let flats = put(&mut g, ks[0], BKind::Apartment, 1);
        let tower = put(&mut g, ks[2], BKind::Tower, 2);
        assert!(g.levels() >= 2);
        let (f, t) = (g.plots[ks[0]].building.unwrap(), g.plots[ks[2]].building.unwrap());
        assert_eq!((f.level, f.floors), (2, flats.floors + 1));
        assert!(f.cap > flats.cap);
        assert_eq!((t.level, t.floors, t.cap), (2, tower.floors, tower.cap));
        // Run down again, it keeps its floors.
        let b = g.plots[ks[0]].building.as_mut().unwrap();
        b.condition = 0.1;
        g.levels();
        let f2 = g.plots[ks[0]].building.unwrap();
        assert_eq!((f2.level, f2.floors, f2.cap), (1, f.floors, f.cap));
    }

    #[test]
    fn downtown_offices_go_up_from_1890_for_a_share_of_the_town() {
        let shops = |year: i32, pop: u32, transit: bool| {
            let (mut g, ks) = avenue(1905, Zone::Com, 0.9, 1.0);
            g.year_set(year);
            for &k in &ks {
                let mut b = Building::new(BKind::Shop, 0);
                b.occ = b.cap;
                g.plots[k].building = Some(b);
            }
            let fm = lerp(g.plots[ks[0]].front[0], g.plots[ks[0]].front[1], 0.5);
            let s = route::spot_near(&g.net, fm, 1.6).unwrap().seg;
            g.net.segs[s].tram = transit;
            let st = &mut g.town.stats;
            (st.pop, st.employed, st.jobs) = (pop as _, (pop * 45 / 100) as _, (pop * 45 / 100) as _);
            for _ in 0..20 {
                g.densify(&mut || 0.0);
            }
            g.plots.iter().filter_map(|p| p.building).filter(|b| b.kind == BKind::Office).collect::<Vec<_>>()
        };
        assert!(shops(1889, 20_000, true).is_empty());
        assert!(shops(1895, 20_000, false).is_empty(), "only on transit");
        assert!(shops(1895, 1_000, true).is_empty(), "not in a small town");
        let offices = shops(1895, 10_000, true);
        assert!(!offices.is_empty());
        assert!(offices.iter().all(|b| b.wide == 2 && (5..=8).contains(&b.floors)), "{offices:?}");
        // As many as its share of the town fills, and no more.
        let jobs: f32 = offices.iter().map(|b| b.cap as f32).sum();
        assert!(jobs <= 0.03 * 10_000.0 + 128.0, "{jobs}");
    }

    #[test]
    fn dear_land_is_built_up_denser_by_the_era() {
        let mut g = Game::open(9);
        g.money = 1e7;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.year_set(1950);
        g.build_way(&straight([x, y], [x + 16.0, y]), Way::Avenue, false);
        let ks: Vec<usize> = (0..g.plots.len())
            .filter(|&k| {
                let fm = lerp(g.plots[k].front[0], g.plots[k].front[1], 0.5);
                route::spot_near(&g.net, fm, 1.6).is_some_and(|sp| g.net.segs[sp.seg].way == Way::Avenue)
            })
            .collect();
        assert!(ks.len() > 4);
        for &k in &ks {
            let p = &mut g.plots[k];
            p.zone = Some(Zone::Res);
            let mut b = Building::new(BKind::Cottage, 0);
            b.occ = b.cap;
            b.age_weeks = 60;
            p.building = Some(b);
            p.st.land_value = 0.7;
            p.st.desir = 0.6;
            p.st.linked = true;
        }
        let mut r = 0.0f32;
        for _ in 0..30 {
            g.town.housing_demand = 100.0;
            g.densify(&mut || {
                r = (r + 0.013) % 0.05;
                r
            });
        }
        let kinds: Vec<BKind> = g.plots.iter().filter_map(|p| p.building).map(|b| b.kind).collect();
        assert!(kinds.contains(&BKind::Garden), "garden apartments on an avenue in 1950: {kinds:?}");
        assert!(g.log.iter().any(|l| l.contains("Land values are climbing")));
    }

    #[test]
    fn run_down_rail_era_shops_on_an_avenue_are_rebuilt_as_stores() {
        let mut g = Game::open(9);
        g.money = 1e7;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.year_set(1925);
        g.build_way(&straight([x, y], [x + 16.0, y]), Way::Avenue, false);
        for p in g.plots.iter_mut() {
            p.zone = Some(Zone::Com);
            let mut b = Building::new(BKind::Shop, 0);
            b.condition = 0.4;
            p.building = Some(b);
            p.st.desir = 0.5;
        }
        let k = (0..g.plots.len()).find(|&k| g.renewal_blocker(k).is_none()).expect("a shop on the avenue can be renewed");
        g.renewal(&mut || 0.0);
        assert_eq!(g.plots[k].building.unwrap().kind, BKind::Store);
        assert!(g.log.iter().any(|l| l.contains("motor-age style")));
    }

    #[test]
    fn a_streetcar_line_far_from_the_mills_grows_a_suburb() {
        let mut g = Game::open(9);
        g.money = 1e7;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.year_set(1890);
        g.build_way(&straight([x, y], [x + 16.0, y]), Way::Street, false);
        g.toggle_tram([x + 8.0, y]).unwrap();
        let k = g.plot_at([x + 8.0, y + 0.9]).or(g.plot_at([x + 8.0, y - 0.9])).unwrap();
        assert!(g.suburb_site(k));
        assert_eq!(g.home_for(k, false, false), BKind::Cottage);
    }
}

impl BKind {
    /// What a rail-era kind is rebuilt as in the motor age.
    pub fn successor(self) -> Option<BKind> {
        match self {
            BKind::Rowhouse => Some(BKind::Townhouse),
            BKind::Cottage => Some(BKind::Detached),
            BKind::Tenement => Some(BKind::Apartment),
            BKind::Mill => Some(BKind::Factory),
            BKind::Shop => Some(BKind::Store),
            _ => None,
        }
    }
}

impl Game {
    /// Why plot k's building isn't rebuilt in the motor-age style (None:
    /// it may be), as the tile game's renewal_blocker.
    pub fn renewal_blocker(&self, k: usize) -> Option<&'static str> {
        let p = &self.plots[k];
        let Some(b) = p.building else { return Some("nothing to rebuild") };
        if b.fire > 0 || b.ruin {
            return Some("fire damage");
        }
        if b.loft {
            return Some("converted to lofts");
        }
        if b.kind.successor().is_none() || b.suburb {
            return Some("current style");
        }
        if self.kept_as_built(k) {
            return Some("kept as it was built: it's in a historic district");
        }
        if self.year_f() < era::SHIFT_YEAR as f32 + 2.0 {
            return Some("builders are still learning the new style");
        }
        let fm = lerp(p.front[0], p.front[1], 0.5);
        let front = route::spot_near(&self.net, fm, 1.6).map(|sp| sp.seg);
        let suits = match b.kind.zone() {
            Zone::Ind => self.net.nearest_on(p.centre, 2.5, |s| s.way.lanes() >= 2).is_some() || self.ports().iter().any(|&d| dist(d, p.centre) <= DEPOT_REACH),
            _ => self.car_ready_plot(k, front),
        };
        if !suits {
            return Some(match b.kind.zone() {
                Zone::Ind => "doesn't suit trucks: needs a wide road close by (or a port)",
                _ => "doesn't suit cars: needs a wide road in front or parking close by",
            });
        }
        if !b.abandoned && b.condition >= 0.55 && b.occupancy() >= 0.6 {
            return Some("still in good use");
        }
        if p.st.desir < 0.35 {
            return Some("land isn't valuable enough to rebuild");
        }
        None
    }

    /// Run-down or emptying rail-era buildings on land that suits cars are
    /// rebuilt as their motor-age kind; from the sixties, motor-age ones
    /// two decade-styles behind that are tired are rebuilt in the current
    /// look.
    pub(crate) fn renewal(&mut self, rand: &mut dyn FnMut() -> f32) {
        let now = self.style_now();
        let mut restyled = 0;
        let want = self.wants();
        if now >= 3 {
            for k in 0..self.plots.len() {
                let p = &self.plots[k];
                let Some(b) = p.building else { continue };
                if b.kind.successor().is_some() || b.kind == BKind::Farmstead || b.fire > 0 || b.ruin || b.loft {
                    continue;
                }
                let tired = b.abandoned || b.condition < 0.45 || b.occupancy() < 0.5;
                if b.style.max(1) + 2 > now || !tired || p.st.desir < 0.35 || self.kept_as_built(k) || rand() > 0.04 {
                    continue;
                }
                let mut nb = Building::new(b.kind, b.variant);
                nb.style = now;
                nb.setting = b.setting;
                (nb.wide, nb.deep) = (b.wide, b.deep);
                nb.roomy = b.roomy;
                // (A big one is refitted: the same floors behind new walls.)
                nb.floors = if b.plots() > 2.0 { b.floors } else { self.floors_for(k, &nb, &want) };
                nb.cap = nb.level_cap();
                nb.occ = b.occ.min(nb.cap);
                self.plots[k].building = Some(nb);
                restyled += 1;
            }
        }
        if restyled > 0 {
            let look = ["", "", "postwar", "sixties", "eighties", "twenty-first-century"][now as usize];
            self.say(&format!("{restyled} tired building(s) torn down and rebuilt in the {look} style."));
        }
        let mut n = 0;
        for k in 0..self.plots.len() {
            if self.renewal_blocker(k).is_some() || rand() > 0.06 {
                continue;
            }
            let b = self.plots[k].building.unwrap();
            let kind = b.kind.successor().unwrap();
            let mut nb = Building::new(kind, b.variant);
            nb.style = now;
            nb.setting = b.setting;
            nb.wide = b.wide;
            nb.roomy = b.roomy;
            nb.floors = self.floors_for(k, &nb, &want);
            nb.cap = nb.level_cap();
            nb.occ = b.occ.min(nb.cap);
            if kind.zone() == Zone::Res {
                self.town.housing_demand += b.occ.saturating_sub(nb.occ) as f32;
            }
            self.plots[k].building = Some(nb);
            n += 1;
        }
        if n > 0 {
            self.say(&format!("{n} old building(s) rebuilt in the motor-age style."));
        }
    }

    /// Adaptive reuse of post-industrial mills and factories into brick lofts,
    /// plus downward filtering of older houses on low-desirability blocks into
    /// multi-tenant rooming houses (and recovery when values rebound).
    pub(crate) fn adaptive_reuse(&mut self) {
        let mut loft_made = false;
        let had_loft = self.plots.iter().any(|p| p.building.is_some_and(|b| b.loft));
        if self.year() >= 2000 {
            let mut convert: Option<(usize, P)> = None;
            for (k, p) in self.plots.iter().enumerate() {
                let Some(b) = p.building else { continue };
                if matches!(b.kind, BKind::Mill | BKind::Factory) && !b.loft && !b.ruin && b.fire == 0 && (b.occ == 0 || b.abandoned) && (b.style == 0 || b.age_weeks >= weeks_in(480)) && p.st.linked && p.st.desir >= 0.52 {
                    convert = Some((k, p.centre));
                    break;
                }
            }
            if let Some((k, at)) = convert {
                if let Some(b) = self.plots[k].building.as_mut() {
                    b.loft = true;
                    b.abandoned = false;
                    b.condition = 0.90;
                    b.streak = 0;
                    b.cap = b.level_cap();
                    b.occ = (b.cap / 3).max(4).min(b.cap);
                    self.town.housing_demand = (self.town.housing_demand - b.occ as f32).max(0.0);
                    loft_made = true;
                }
                if loft_made && !had_loft {
                    self.say(&format!("Adaptive reuse near {}: an old brick mill has been fitted out as brick lofts.", self.place_name(at)));
                }
            }
        }
        // Downward filtering and recovery for ageing houses.
        for p in self.plots.iter_mut() {
            let desir = p.st.desir;
            let Some(b) = p.building.as_mut() else { continue };
            if !matches!(b.kind, BKind::Detached | BKind::Cottage) || b.suburb || b.loft || b.abandoned || b.ruin || b.fire > 0 {
                continue;
            }
            if !b.rooming && desir < 0.25 && b.occ > 0 && b.age_weeks >= weeks_in(120) {
                b.rooming = true;
                b.cap = b.level_cap();
            } else if b.rooming && desir >= 0.45 && b.condition >= 0.65 {
                b.rooming = false;
                b.cap = b.level_cap();
                b.occ = b.occ.min(b.cap);
            }
        }
    }
}
