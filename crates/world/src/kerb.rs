//! Street parking along the kerb (Kyle: "for tonight, I'd like to add
//! street parking, maybe it's optionally allowed? there should be
//! diagonal, parallel, or perpendicular ways to do it. one side or
//! both"; he chose all of these with it: "Do all of those").
//!
//! - It comes with the motor age (`KERB_YEAR`), and its spaces fill as the
//!   cars come: each week the buildings along a street want so many
//!   spaces, by their people or trade and how many own cars, and the
//!   spaces taken ease toward that.
//! - It takes road space: on a street, parked cars narrow its one lane
//!   each way; on an avenue or wider, a side parked takes its kerb lane.
//!   Either way the road carries fewer car trips before it slows
//!   (`Kerb::capacity_factor`). Parallel parking fits a street; diagonal
//!   and perpendicular, which hold more cars to the length, need an
//!   avenue or wider.
//! - It eases "no room for cars" for the homes and shops along it, and
//!   brings trade to shops (`sim.rs`, desirability).
//! - Parking meters, from `METER_YEAR`, bring the town a little for each
//!   space taken; people living along a metered street like it less.
//! - No spaces near a junction, a bus stop or a level crossing
//!   (`Net::kerb_run`).

use crate::game::Game;
use crate::geom::*;
use crate::net::{price_index, Bed, Net, Way};
use crate::plots::Zone;
use crate::route::Spot;

/// When street parking can be laid: the motor age.
pub const KERB_YEAR: i32 = crate::era::SHIFT_YEAR;
/// When parking meters come in (the first went up in 1935).
pub const METER_YEAR: i32 = 1935;
/// A meter, per space, in 1885 dollars.
pub const METER_COST: f64 = 2.5;
/// What a metered space brings in a month while it's taken, before the
/// era's prosperity.
pub const METER_FEE: f64 = 0.5;
/// How fast the spaces taken follow the cars wanting them, a week.
const FILL_RATE: f32 = 0.15;
/// Of the cars wanting to park along a metered street, those that still
/// do (the rest go round the corner or leave the car at home).
const METERED_WANT: f32 = 0.8;
/// How much of its ease kerb parking gives homes on a metered street.
pub const METERED_HOMES: f32 = 0.6;
/// What a shop gains from parking along its street, at the motor age's
/// full strength.
pub const KERB_SHOP: f32 = 0.04;

/// How cars park along a kerb.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Style {
    #[default]
    None,
    /// Nose to tail along the kerb.
    Parallel,
    /// Nosed in at an angle.
    Diagonal,
    /// Nosed straight in.
    Perpendicular,
}

impl Style {
    pub const ALL: [Style; 3] = [Style::Parallel, Style::Diagonal, Style::Perpendicular];

    pub fn name(self) -> &'static str {
        match self {
            Style::None => "No",
            Style::Parallel => "Parallel",
            Style::Diagonal => "Diagonal",
            Style::Perpendicular => "Perpendicular",
        }
    }

    /// The next style, for the tool.
    pub fn next(self) -> Style {
        match self {
            Style::Parallel => Style::Diagonal,
            Style::Diagonal => Style::Perpendicular,
            _ => Style::Parallel,
        }
    }

    /// How far out from the kerb its bays reach.
    pub fn depth(self) -> f32 {
        match self {
            Style::None => 0.0,
            Style::Parallel => 0.15,
            Style::Diagonal => 0.26,
            Style::Perpendicular => 0.3,
        }
    }

    /// The kerb a space takes.
    pub fn spacing(self) -> f32 {
        match self {
            Style::None => f32::INFINITY,
            Style::Parallel => 0.34,
            Style::Diagonal => 0.2,
            Style::Perpendicular => 0.16,
        }
    }

    /// A parked car's angle to the kerb, in radians.
    pub fn angle(self) -> f32 {
        match self {
            Style::Diagonal => std::f32::consts::FRAC_PI_4,
            Style::Perpendicular => std::f32::consts::FRAC_PI_2,
            _ => 0.0,
        }
    }

    /// Whether a way has room for it: parallel on a street or wider; the
    /// others, which need room to back out across, on an avenue or wider.
    pub fn fits(self, way: Way) -> bool {
        match way {
            Way::Street => self == Style::Parallel,
            Way::Avenue | Way::Boulevard => self != Style::None,
            _ => false,
        }
    }

    /// Laying it, per unit of kerb, in 1885 dollars: paint and signs.
    pub fn cost(self) -> f64 {
        match self {
            Style::None => 0.0,
            Style::Parallel => 3.0,
            Style::Diagonal | Style::Perpendicular => 4.0,
        }
    }
}

/// A road's street parking: how, on which sides, and how it's used.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Kerb {
    pub style: Style,
    /// Parked along its left and its right (as it runs from node a to b).
    pub left: bool,
    pub right: bool,
    pub meters: bool,
    /// Its spaces, both sides, as last counted.
    pub spaces: u16,
    /// The cars that wanted to park along it last week.
    pub want: f32,
    /// The share of its spaces taken (eased week to week).
    pub fill: f32,
}

impl Kerb {
    /// Is any of it parked?
    pub fn on(&self) -> bool {
        self.style != Style::None && (self.left || self.right)
    }

    pub fn sides(&self) -> u8 {
        if !self.on() {
            return 0;
        }
        self.left as u8 + self.right as u8
    }

    /// The same parking laid out (style, sides and meters), whatever its
    /// use.
    pub fn same_layout(&self, o: &Kerb) -> bool {
        (self.style, self.left, self.right, self.meters) == (o.style, o.left, o.right, o.meters)
    }

    /// What it leaves of the road's capacity: on a street parked cars
    /// narrow its lane each way; on an avenue or wider each side parked
    /// takes its kerb lane, and cars backing out of angled bays hold the
    /// next one up too. 1 with none.
    pub fn capacity_factor(&self, way: Way) -> f32 {
        if !self.on() {
            return 1.0;
        }
        let side: f32 = if way.lanes() >= 2 {
            match self.style {
                Style::Diagonal => 0.72,
                Style::Perpendicular => 0.7,
                _ => 0.75,
            }
        } else {
            0.85
        };
        side.powi(self.sides() as i32)
    }

    /// How much of the cars wanting to park along it find a space (0 with
    /// no parking).
    pub fn room(&self) -> f32 {
        if !self.on() || self.spaces == 0 {
            return 0.0;
        }
        if self.want <= 0.0 { 1.0 } else { (self.spaces as f32 / self.want).min(1.0) }
    }

    /// `room` as the homes or the trade along it feel it.
    pub fn room_for(&self, zone: Zone) -> f32 {
        let r = self.room();
        if zone == Zone::Res && self.meters { r * METERED_HOMES } else { r }
    }

    /// The spaces taken.
    pub fn taken(&self) -> f32 {
        self.spaces as f32 * self.fill
    }

    /// How it's laid, in words: "diagonal parking on both sides".
    pub fn describe(&self) -> String {
        let sides = if self.left && self.right { "both sides" } else { "one side" };
        format!("{} parking on {sides}{}", self.style.name().to_lowercase(), if self.meters { ", metered" } else { "" })
    }
}

/// What a node means for the kerbs that meet it.
#[derive(Clone, Copy, Debug, Default)]
pub struct KerbNode {
    /// Road ends at it.
    pub roads: u8,
    /// The railway crosses there.
    pub rail: bool,
    /// The widest road there (half its width).
    pub widest: f32,
}

/// Room left clear of parking from a junction's centre, past the widest
/// road crossing there (for the crossing on foot and the turn).
const JUNCTION_CLEAR: f32 = 0.4;
/// From the middle of a level crossing.
const CROSSING_CLEAR: f32 = 1.3;
/// Room left at a bus stop (a bus line's every node).
const STOP_CLEAR: f32 = 0.9;
/// At a dead end, room to turn.
const DEAD_END_CLEAR: f32 = 0.35;
/// Where one piece of a street runs on into the next: none, unless it
/// bends there.
const THROUGH_CLEAR: f32 = 0.1;
const BEND_CLEAR: f32 = 0.6;

impl Net {
    /// What each node means for the kerbs meeting it.
    pub fn kerb_nodes(&self) -> Vec<KerbNode> {
        let mut out = vec![KerbNode::default(); self.nodes.len()];
        for g in &self.segs {
            for n in [g.a, g.b] {
                if g.way.is_road() {
                    out[n].roads += 1;
                    out[n].widest = out[n].widest.max(g.way.half());
                } else if self.nodes[n].elev == 0.0 {
                    out[n].rail = true;
                }
            }
        }
        out
    }

    /// The stretch of segment s its kerbs may be parked along: from and
    /// to, as distances along it from node a, clear of junctions, bus
    /// stops and level crossings. None where there's no room for a space.
    pub fn kerb_run(&self, s: usize, nodes: &[KerbNode], style: Style) -> Option<(f32, f32)> {
        let g = &self.segs[s];
        let b = self.bez(s);
        let len = length(&b);
        let clear = |n: usize, at_a: bool| -> f32 {
            let k = nodes[n];
            let mut c = match k.roads {
                0 | 1 => DEAD_END_CLEAR,
                2 => {
                    // Running on, or round a corner?
                    let here = self.dir_from(crate::net::End { seg: s, at_a });
                    let other = self.ends(n).into_iter().find(|e| e.seg != s || e.at_a != at_a).map(|e| self.dir_from(e));
                    match other {
                        Some(o) if dot(norm(here), norm(o)) > -0.87 => BEND_CLEAR,
                        _ => THROUGH_CLEAR,
                    }
                }
                _ => k.widest + JUNCTION_CLEAR,
            };
            if k.rail {
                c = c.max(CROSSING_CLEAR);
            }
            if g.bus {
                c = c.max(STOP_CLEAR);
            }
            c
        };
        let (from, to) = (clear(g.a, true), len - clear(g.b, false));
        (to - from >= style.spacing()).then_some((from, to))
    }

    /// The spaces a side of segment s holds parked in `style`.
    pub fn kerb_spaces_a_side(&self, s: usize, nodes: &[KerbNode], style: Style) -> u16 {
        match self.kerb_run(s, nodes, style) {
            Some((a, b)) => ((b - a) / style.spacing()).floor() as u16,
            None => 0,
        }
    }

    /// The spaces along segment s as it's parked.
    pub fn kerb_spaces(&self, s: usize, nodes: &[KerbNode]) -> u16 {
        let k = self.segs[s].kerb;
        k.sides() as u16 * self.kerb_spaces_a_side(s, nodes, k.style)
    }
}

/// Parking a street: what it would do.
#[derive(Clone, Debug)]
pub struct KerbPlan {
    pub seg: usize,
    pub way: Way,
    /// The parking as it is, and as it would be.
    pub was: Kerb,
    pub kerb: Kerb,
    /// Taking parking up rather than laying it.
    pub take_up: bool,
    pub cost: f64,
    /// The road's car trips a week before it slows, now and after.
    pub carries: (f32, f32),
}

impl KerbPlan {
    /// The preview, in words.
    pub fn text(&self) -> String {
        let way = self.way.name().to_lowercase();
        let (now, then) = (crate::calendar::a_month(self.carries.0 as f64), crate::calendar::a_month(self.carries.1 as f64));
        if self.take_up {
            if self.kerb.on() {
                return format!("take up the parking on this side ({} spaces left)\nThe {way} then carries {then:.0} car trips a month before it slows ({now:.0} now)", self.kerb.spaces);
            }
            return format!("take up its parking ({} spaces)\nThe {way} then carries {then:.0} car trips a month before it slows ({now:.0} now)", self.was.spaces);
        }
        let mut t = format!("{}: {} spaces, ${:.0}", self.kerb.describe(), self.kerb.spaces, self.cost);
        if self.was.want >= 0.5 {
            t += &format!(", for the {:.0} cars that want to park along it", self.was.want);
        } else {
            t += ", though hardly a car wants to park along it yet";
        }
        t += &format!("\nThe {way} then carries {then:.0} car trips a month before it slows ({now:.0} now)");
        t
    }
}

impl Game {
    /// The road a click at p would park: (segment, the click on its left).
    fn kerb_seg_at(&self, p: P) -> Option<(usize, bool)> {
        let (s, t, q, d) = self.net.nearest_on(p, 1.2, |g| g.way.is_road())?;
        if d > self.net.segs[s].way.half() + 0.1 {
            return None;
        }
        let tan = tangent(&self.net.bez(s), t);
        // (`cross` is positive turning right.)
        Some((s, cross(tan, sub(p, q)) < 0.0))
    }

    /// Parking the street at p in `style`, on the side clicked or `both`,
    /// metered or not: what it would do, or why not. Clicking parking
    /// laid as the tool would lay it takes it up again.
    pub fn plan_kerb(&self, p: P, style: Style, both: bool, meters: bool) -> Result<KerbPlan, String> {
        let year = self.year();
        if year < KERB_YEAR {
            return Err(format!("Street parking comes with the motor age, in {KERB_YEAR}"));
        }
        let (s, on_left) = self.kerb_seg_at(p).ok_or("Click a side of a street to park it (shift-click: both sides)")?;
        let g = self.net.segs[s];
        match g.way {
            Way::Lane => return Err("A country lane has no kerb to park along (widen it to a street first)".into()),
            Way::Expressway => return Err("No parking on an expressway".into()),
            _ => {}
        }
        if g.county {
            return Err("The county keeps that road".into());
        }
        let bz = self.net.bez(s);
        if !self.owns_line(&bz) {
            return Err("The town doesn't own that land (buy it with the Land tool)".into());
        }
        if self.net.raised(s) || self.net.profile(&self.map, s).iter().any(|x| x.bed != Bed::Ground) {
            return Err("No parking on a bridge or a raised road".into());
        }
        let meters = meters && year >= METER_YEAR;
        let was = g.kerb;
        let (want_l, want_r) = if both { (true, true) } else { (on_left, !on_left) };
        let nodes = self.net.kerb_nodes();
        let cap = crate::route::capacity(g.way);
        let now = cap * was.capacity_factor(g.way);
        // The same parking under the tool: take it up.
        if was.on() && was.style == style && was.meters == meters && (!want_l || was.left) && (!want_r || was.right) {
            let mut k = was;
            k.left &= !want_l;
            k.right &= !want_r;
            if !k.on() {
                k = Kerb::default();
            }
            k.spaces = k.sides() as u16 * self.net.kerb_spaces_a_side(s, &nodes, k.style);
            return Ok(KerbPlan { seg: s, way: g.way, was, kerb: k, take_up: true, cost: 0.0, carries: (now, cap * k.capacity_factor(g.way)) });
        }
        if !style.fits(g.way) {
            return Err(format!("{} parking needs an avenue or wider: a street is too narrow to back out across (parallel fits)", style.name()));
        }
        let a_side = self.net.kerb_spaces_a_side(s, &nodes, style);
        if a_side == 0 {
            return Err("No room to park between the junctions, stops and crossings at its ends".into());
        }
        let restyle = was.on() && was.style != style;
        let mut k = Kerb { style, left: (was.on() && was.left) || want_l, right: (was.on() && was.right) || want_r, meters, ..was };
        k.spaces = k.sides() as u16 * a_side;
        if !was.on() {
            k.want = was.want;
            k.fill = 0.0;
        }
        // Paint for the sides newly parked (all of them, restyled), and
        // meters for the spaces that haven't any.
        let painted = if restyle || !was.on() { k.sides() } else { (k.left && !was.left) as u8 + (k.right && !was.right) as u8 };
        let (run_a, run_b) = self.net.kerb_run(s, &nodes, style).unwrap_or((0.0, 0.0));
        let pi = price_index(year);
        let mut cost = painted as f64 * (run_b - run_a) as f64 * style.cost() * pi;
        if meters {
            let metered = if was.on() && was.meters && !restyle { painted as u16 * a_side } else { k.spaces };
            cost += metered as f64 * METER_COST * pi;
        }
        let cost = cost.round();
        if cost > self.money {
            return Err(format!("Not enough money (${cost:.0} needed)"));
        }
        Ok(KerbPlan { seg: s, way: g.way, was, kerb: k, take_up: false, cost, carries: (now, cap * k.capacity_factor(g.way)) })
    }

    /// Park the street at p (or take its parking up): see `plan_kerb`.
    pub fn lay_kerb(&mut self, p: P, style: Style, both: bool, meters: bool) -> Result<KerbPlan, String> {
        let plan = self.plan_kerb(p, style, both, meters)?;
        self.net.segs[plan.seg].kerb = plan.kerb;
        self.money -= plan.cost;
        Ok(plan)
    }

    /// The cars building k wants to leave on the street out front a week.
    fn kerb_need(&self, k: usize, lots: &[(P, f32)], cs: f32) -> f32 {
        let p = &self.plots[k];
        let Some(b) = p.building.filter(|b| !b.abandoned && b.occ > 0) else { return 0.0 };
        let per = match b.zone() {
            // Houses with a yard, and homes with room behind, keep their cars off the street.
            Zone::Res if b.kind.wealthy() || self.home_garage(k) => 0.0,
            z => crate::needs::car_rate(z),
        };
        let lot = lots.iter().any(|&(c, r)| dist(c, p.centre) <= r);
        b.occ as f32 * cs * per * if lot { 0.4 } else { 1.0 }
    }

    /// The week's parking, in the motor age: the cars wanting to park
    /// along each road (for the tool's preview too), and on each parked
    /// one its spaces counted again and those taken easing toward that.
    pub(crate) fn kerb_week(&mut self, spots: &[Option<Spot>]) {
        if self.year() < KERB_YEAR {
            return;
        }
        let cs = crate::era::car_share(self.year_f());
        let mut lots: Vec<(P, f32)> = self.plots.iter().filter(|p| p.parking).map(|p| (p.centre, crate::plots::PARKING_REACH)).collect();
        lots.extend(self.services.iter().filter(|s| s.kind == crate::services::Service::Garage).map(|s| (s.centre(), crate::needs::GARAGE_REACH)));
        let mut want = vec![0.0f32; self.net.segs.len()];
        for k in 0..self.plots.len() {
            if let Some(sp) = spots.get(k).copied().flatten() {
                want[sp.seg] += self.kerb_need(k, &lots, cs);
            }
        }
        let nodes = self.net.kerb_nodes();
        for (s, &w) in want.iter().enumerate() {
            if !self.net.segs[s].kerb.on() {
                self.net.segs[s].kerb.want = w;
                continue;
            }
            let spaces = self.net.kerb_spaces(s, &nodes);
            let k = &mut self.net.segs[s].kerb;
            k.spaces = spaces;
            k.want = w * if k.meters { METERED_WANT } else { 1.0 };
            let target = if spaces > 0 { (k.want / spaces as f32).min(1.0) } else { 0.0 };
            k.fill += (target - k.fill) * FILL_RATE;
        }
    }

    /// What the meters bring in a month.
    pub fn meter_income(&self) -> f64 {
        let taken: f32 = self.net.segs.iter().filter(|g| g.kerb.on() && g.kerb.meters).map(|g| g.kerb.taken()).sum();
        taken as f64 * METER_FEE * crate::era::prosperity(self.year_f()) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Way;
    use crate::plots::{BKind, Building};

    /// A flat town in the motor age with a straight road down the middle,
    /// side streets crossing it 12 units apart.
    fn town(way: Way) -> Game {
        let mut g = Game::open(9);
        g.map.water = Default::default();
        g.map.ground = crate::ground::Ground::flat(g.map.size());
        g.map.ground.height.v.iter_mut().for_each(|h| *h = crate::water::SHORE);
        g.net = Default::default();
        g.plots.clear();
        g.money = 1e6;
        g.week = crate::calendar::week_at(1930.0);
        g.build_way(&straight([20.0, 30.0], [44.0, 30.0]), way, false);
        g.build_way(&straight([26.0, 24.0], [26.0, 36.0]), Way::Street, false);
        g.build_way(&straight([38.0, 24.0], [38.0, 36.0]), Way::Street, false);
        g
    }

    /// The segment of the main road between the side streets, and a point
    /// on one side of it.
    fn middle(g: &Game) -> (usize, P) {
        let s = g.net.nearest_on([32.0, 30.0], 0.5, |x| x.way.is_road()).unwrap().0;
        let tan = tangent(&g.net.bez(s), 0.5);
        let side = if cross(tan, [0.0, 0.3]) > 0.0 { [32.0, 30.3] } else { [32.0, 29.7] };
        (s, side)
    }

    #[test]
    fn parking_comes_with_the_motor_age_and_fits_the_road() {
        let mut g = town(Way::Street);
        let (_, p) = middle(&g);
        g.week = crate::calendar::week_at(1910.0);
        assert!(g.plan_kerb(p, Style::Parallel, false, false).unwrap_err().contains("1915"));
        g.week = crate::calendar::week_at(1930.0);
        assert!(g.plan_kerb(p, Style::Parallel, false, false).is_ok());
        assert!(g.plan_kerb(p, Style::Diagonal, false, false).unwrap_err().contains("avenue"));
        let mut a = town(Way::Avenue);
        let (_, p) = middle(&a);
        for st in Style::ALL {
            assert!(a.plan_kerb(p, st, true, false).is_ok(), "{st:?}");
        }
        // Meters wait for 1935.
        let plan = a.plan_kerb(p, Style::Diagonal, true, true).unwrap();
        assert!(!plan.kerb.meters);
        a.week = crate::calendar::week_at(1936.0);
        assert!(a.plan_kerb(p, Style::Diagonal, true, true).unwrap().kerb.meters);
    }

    #[test]
    fn a_side_parked_is_one_side_and_clicking_it_again_takes_it_up() {
        let mut g = town(Way::Avenue);
        let (s, p) = middle(&g);
        let money = g.money;
        let one = g.lay_kerb(p, Style::Parallel, false, false).unwrap();
        assert!(one.cost > 0.0 && (g.money - (money - one.cost)).abs() < 1e-6);
        let k = g.net.segs[s].kerb;
        assert!(k.on() && k.sides() == 1 && k.spaces > 0);
        // The other side too, then both up again.
        let both = g.lay_kerb(p, Style::Parallel, true, false).unwrap();
        assert_eq!(both.kerb.sides(), 2);
        assert_eq!(both.kerb.spaces, 2 * k.spaces);
        let up = g.lay_kerb(p, Style::Parallel, true, false).unwrap();
        assert!(up.take_up && up.cost == 0.0 && !g.net.segs[s].kerb.on());
    }

    #[test]
    fn angled_bays_hold_more_cars_and_cost_the_road_more() {
        let g = town(Way::Avenue);
        let (_, p) = middle(&g);
        let plans: Vec<KerbPlan> = Style::ALL.iter().map(|&st| g.plan_kerb(p, st, true, false).unwrap()).collect();
        assert!(plans[0].kerb.spaces < plans[1].kerb.spaces && plans[1].kerb.spaces < plans[2].kerb.spaces, "{:?}", plans.iter().map(|x| x.kerb.spaces).collect::<Vec<_>>());
        assert!(plans[0].carries.1 > plans[1].carries.1 && plans[1].carries.1 > plans[2].carries.1);
        assert!(plans.iter().all(|x| x.carries.1 < x.carries.0));
        // A side parked takes a lane of the avenue's two each way.
        let one = g.plan_kerb(p, Style::Parallel, false, false).unwrap();
        assert!((one.carries.1 / one.carries.0 - 0.75).abs() < 1e-4);
    }

    #[test]
    fn no_spaces_near_junctions_stops_or_crossings() {
        let mut g = town(Way::Street);
        let (s, p) = middle(&g);
        let nodes = g.net.kerb_nodes();
        let len = length(&g.net.bez(s));
        let (a, b) = g.net.kerb_run(s, &nodes, Style::Parallel).unwrap();
        assert!(a >= 0.5 + JUNCTION_CLEAR - 1e-4 && len - b >= 0.5 + JUNCTION_CLEAR - 1e-4, "{a} {b} {len}");
        // A bus line along it keeps its stops clear (a little more).
        let plain = g.net.kerb_spaces_a_side(s, &nodes, Style::Parallel);
        g.net.segs[s].bus = true;
        let (a2, _) = g.net.kerb_run(s, &nodes, Style::Parallel).unwrap();
        assert!(a2 >= STOP_CLEAR && g.net.kerb_spaces_a_side(s, &nodes, Style::Parallel) <= plain);
        g.net.segs[s].bus = false;
        // A railway crossing the street clears more round the crossing.
        g.build_way(&straight([32.0, 24.0], [32.0, 36.0]), Way::Rail, false);
        let s2 = g.net.nearest_on([30.0, 30.0], 0.5, |x| x.way.is_road()).unwrap().0;
        let nodes = g.net.kerb_nodes();
        let run = g.net.kerb_run(s2, &nodes, Style::Parallel).unwrap();
        let l2 = length(&g.net.bez(s2));
        let near_rail = if dist(g.net.nodes[g.net.segs[s2].a].p, [32.0, 30.0]) < 0.1 { run.0 } else { l2 - run.1 };
        assert!(near_rail >= CROSSING_CLEAR - 1e-4, "{near_rail}");
        let _ = p;
    }

    #[test]
    fn spaces_fill_as_the_cars_come_and_meters_pay() {
        let mut g = town(Way::Street);
        let (s, p) = middle(&g);
        // Shops along it.
        for k in 0..g.plots.len() {
            if g.plots[k].street == g.plots.iter().find(|q| dist(q.centre, [32.0, 30.0]) < 1.6).map(|q| q.street).unwrap() {
                let mut b = Building::new(BKind::Shop, 0);
                b.occ = 10;
                g.plots[k].zone = Some(Zone::Com);
                g.plots[k].building = Some(b);
            }
        }
        g.week = crate::calendar::week_at(1940.0);
        g.lay_kerb(p, Style::Parallel, true, true).unwrap();
        assert!(g.net.segs[s].kerb.meters);
        let spots: Vec<Option<Spot>> = g.plots.iter().map(|q| crate::route::spot_near(&g.net, lerp(q.front[0], q.front[1], 0.5), 1.6)).collect();
        g.kerb_week(&spots);
        let first = g.net.segs[s].kerb.fill;
        assert!(first > 0.0 && first < 0.5, "{first}");
        for _ in 0..40 {
            g.kerb_week(&spots);
        }
        let k = g.net.segs[s].kerb;
        assert!(k.fill > first && k.want > 0.0, "{k:?}");
        assert!(g.meter_income() > 0.0);
        assert!(k.room() > 0.0);
    }

    #[test]
    fn parking_eases_no_room_for_cars_for_the_homes_along_it() {
        // A street from the road in, rowhouses along it, in 1940.
        let mut g = Game::open(9);
        g.money = 1e7;
        g.week = crate::calendar::week_at(1940.0);
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&straight([x, y], [x + 24.0, y]), Way::Street, false);
        let s = g.net.nearest_on([x + 12.0, y], 0.5, |w| w.way == Way::Street).unwrap().0;
        let on = |q: &crate::plots::Plot| crate::route::spot_near(&g.net, lerp(q.front[0], q.front[1], 0.5), 1.6).is_some_and(|sp| sp.seg == s);
        let rows: Vec<usize> = (0..g.plots.len()).filter(|&k| on(&g.plots[k]) && g.plots[k].centre[0] > x + 3.0).collect();
        assert!(rows.len() >= 10);
        for &k in &rows {
            let mut b = Building::new(BKind::Rowhouse, 0);
            b.occ = 16;
            b.age_weeks = 100;
            g.plots[k].zone = Some(Zone::Res);
            g.plots[k].building = Some(b);
        }
        let mut parked = g.clone();
        parked.lay_kerb([x + 12.0, y + 0.3], Style::Parallel, true, false).unwrap();
        g.week_tick();
        parked.week_tick();
        // What holds them down: no room for cars, much less with the
        // street parked.
        let cars = |g: &Game, k: usize| g.plots[k].st.drags.iter().find(|d| crate::sim::Drag::from_u8(d.0) == crate::sim::Drag::Cars).map_or(0.0, |d| d.1);
        let k = parked.net.segs.iter().find(|w| w.kerb.on()).unwrap().kerb;
        assert!(k.want > 0.0 && k.fill > 0.0, "{k:?}");
        for &k in &rows {
            assert!(cars(&g, k) > 0.2, "{:?}", g.plots[k].st.drags);
            assert!(cars(&parked, k) < 0.1, "{:?}", parked.plots[k].st.drags);
        }
    }

    #[test]
    fn a_click_parks_the_side_clicked() {
        let mut g = town(Way::Street);
        let (s, _) = middle(&g);
        let b = g.net.bez(s);
        let (c, d) = (eval(&b, 0.5), norm(tangent(&b, 0.5)));
        g.lay_kerb(add(c, mul(left(d), 0.3)), Style::Parallel, false, false).unwrap();
        let k = g.net.segs[s].kerb;
        assert!(k.left && !k.right, "{k:?}");
        g.lay_kerb(add(c, mul(right(d), 0.3)), Style::Parallel, false, false).unwrap();
        assert!(g.net.segs[s].kerb.right);
    }

    #[test]
    fn old_saves_load_with_no_parking() {
        let k: Kerb = serde_json::from_str("{}").unwrap();
        assert!(!k.on() && k.capacity_factor(Way::Street) == 1.0 && k.room() == 0.0);
    }
}
