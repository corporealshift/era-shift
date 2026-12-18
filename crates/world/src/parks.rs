//! Parks dragged out over an area (Kyle: "Big cities need bigger parks,
//! one plot or two plot parks just aren't good enough"). The Park tool
//! drags one out from beside a road, over open ground or whole blocks:
//! its front lies along the road the drag starts by, and it reaches back
//! to where the drag ends, its sides drawn in to the kerbs of roads
//! running along them, so those roads stay. Streets inside are cut at its
//! edge and the buildings on it cleared. It is one park, as big as it was
//! dragged: the bigger, the further it lifts the plots around it
//! (measured from its edge) and the more it adds to their land's worth,
//! and the more it costs, takes to keep and needs in staff
//! (`Site::room`).
//!
//! The everyday parks are dragged out the same way, each with its own
//! sizes and its own pull (Kyle chose "Different effects"): a plaza, paved,
//! draws shoppers to the shops and offices round it; a playground lifts
//! the homes near it; ball fields lift homes further off. The Parks button
//! goes through the kinds (`PARK_KINDS`; Kyle: "one button that cycles
//! through them").

use crate::game::Game;
use crate::geom::*;
use crate::net::{Net, Way};
use crate::plots::{area, shared};
use crate::preview::Loss;
use crate::services::{Service, Site};

/// The kinds dragged out over an area.
pub fn is_area(kind: Service) -> bool {
    matches!(kind, Service::CityPark | Service::Plaza | Service::Playground | Service::BallFields)
}

/// The Parks button's kinds, in the order it goes through them: the park
/// on plots, then those dragged out.
pub const PARK_KINDS: [Service; 5] = [Service::Park, Service::CityPark, Service::Plaza, Service::Playground, Service::BallFields];

/// Whether the Parks button has this kind.
pub fn is_park(kind: Service) -> bool {
    PARK_KINDS.contains(&kind)
}

/// The shortest and the longest its sides may be (a unit is about 16 m:
/// a city park runs to a kilometre; ball fields' least is a diamond's).
pub fn sides(kind: Service) -> (f32, f32) {
    match kind {
        Service::Plaza => (1.5, 12.0),
        Service::Playground => (1.0, 5.0),
        Service::BallFields => (4.0, 20.0),
        _ => (3.0, 64.0),
    }
}

/// Whether it's levelled when laid out (as buildings are, from its
/// front): a paved square and playing fields are flat; a park and a
/// playground lie over the land as it is (eased, `Game::shape_park`).
pub fn levelled(kind: Service) -> bool {
    matches!(kind, Service::Plaza | Service::BallFields)
}

/// Its name with an article, for the news: "a plaza", "ball fields".
pub fn a_name(kind: Service) -> String {
    match kind {
        Service::BallFields => "ball fields".to_string(),
        k => format!("a {}", k.name().to_lowercase()),
    }
}

/// What it does, for the tool's hint.
pub fn about(kind: Service) -> &'static str {
    match kind {
        Service::CityPark => "lawns, paths and groves, a pond when big; it lifts the streets around it, further the bigger it is, and their land's worth",
        Service::Plaza => "a paved square, the era's fountain or monument in it; it draws shoppers to the shops and offices round it and adds to their land's worth, less to homes",
        Service::Playground => "swings, slides and a sandpit, fenced; it lifts the homes near it, little else",
        Service::BallFields => "ball diamonds, levelled, with bleachers (lit at night from 1950); it lifts the homes for some way round, less the shops",
        _ => "",
    }
}

/// How much it does for plots of each zone (homes, shops and offices,
/// mills, farms, unzoned).
pub fn weight(kind: Service, zone: Option<crate::plots::Zone>) -> f32 {
    use crate::plots::Zone;
    match (kind, zone) {
        (Service::Plaza, Some(Zone::Com)) => 1.0,
        (Service::Plaza, Some(Zone::Res)) => 0.5,
        (Service::Plaza, _) => 0.2,
        (Service::Playground, Some(Zone::Res)) => 1.0,
        (Service::Playground, Some(Zone::Com)) => 0.3,
        (Service::Playground, _) => 0.0,
        (Service::BallFields, Some(Zone::Res)) => 0.8,
        (Service::BallFields, Some(Zone::Com)) => 0.3,
        (Service::BallFields, _) => 0.0,
        (_, Some(Zone::Ind | Zone::Farm)) => 0.6,
        _ => 1.0,
    }
}

/// The area one unit of room is (`Site::room`): a park's price, upkeep
/// and staff go by it (a gardener or keeper to about 0.8 ha).
pub const AREA_ROOM: f32 = 32.0;

/// How far past its edge a park of this kind and area lifts the plots
/// around it: a city park 8 units (about 130 m) at 10 by 10, 20 at 30 by
/// 30; a plaza 6.5 at 10 by 10; a playground 4.5 at 3 by 3; ball fields
/// 5.5 at 8 by 6.
pub fn edge_reach(kind: Service, area: f32) -> f32 {
    match kind {
        Service::Plaza => 1.5 + 0.5 * area.sqrt(),
        Service::Playground => 3.0 + 0.5 * area.sqrt(),
        Service::BallFields => 3.0 + 0.35 * area.sqrt(),
        _ => 2.0 + 0.6 * area.sqrt(),
    }
}

/// What a park of this kind and area adds to the worth of the land at its
/// edge (for the zone `weight` takes most from it), tapering to nothing
/// at `edge_reach`.
pub fn edge_value(kind: Service, area: f32) -> f32 {
    let s = area.sqrt();
    match kind {
        Service::Plaza => (0.012 * s).min(0.08),
        Service::Playground => (0.005 * s).min(0.02),
        Service::BallFields => (0.004 * s).min(0.03),
        _ => (0.01 * s).min(0.1),
    }
}

/// A length as the hint has it: "2", "1.5".
fn short(x: f32) -> String {
    if (x - x.round()).abs() < 0.05 { format!("{x:.0}") } else { format!("{x:.1}") }
}

/// A road running along a side within this much of it (past its own
/// half width) draws the side in to its kerb.
const SNAP: f32 = 0.6;
/// How far apart a road is looked at, along it.
const STEP: f32 = 0.1;

impl Site {
    /// Its width along its front.
    pub fn wide(&self) -> f32 {
        dist(self.corners[0], self.corners[1])
    }
    /// How far it reaches back from its front.
    pub fn deep(&self) -> f32 {
        dist(self.corners[1], self.corners[2])
    }
    /// The ground it covers.
    pub fn area(&self) -> f32 {
        area(&self.corners).abs()
    }
}

/// A site's own frame: along its front from its first corner, and back
/// from its front, in units.
struct Frame {
    o: P,
    along: P,
    back: P,
    wide: f32,
    deep: f32,
}

impl Frame {
    fn of(site: &Site) -> Frame {
        let [c0, c1, _, c3] = site.corners;
        let (wide, deep) = (dist(c0, c1), dist(c0, c3));
        Frame { o: c0, along: mul(sub(c1, c0), 1.0 / wide.max(1e-6)), back: mul(sub(c3, c0), 1.0 / deep.max(1e-6)), wide, deep }
    }
    fn at(&self, p: P) -> (f32, f32) {
        let r = sub(p, self.o);
        (dot(r, self.along), dot(r, self.back))
    }
    /// Whether p lies inside, at least `m` in from every side.
    fn inside(&self, p: P, m: f32) -> bool {
        let (u, v) = self.at(p);
        u > m && u < self.wide - m && v > m && v < self.deep - m
    }
}

/// Points along segment s, `STEP` apart, with the way's direction there.
fn along(net: &Net, s: usize) -> Vec<(f32, P, P)> {
    let bz = net.bez(s);
    let n = ((length(&bz) / STEP).ceil() as usize).max(4);
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            (t, eval(&bz, t), norm(tangent(&bz, t)))
        })
        .collect()
}

/// Whether segment s could reach into a box around c of half-size r.
fn near_box(net: &Net, s: usize, c: P, r: f32) -> bool {
    let (lo, hi) = crate::net::bbox(&net.bez(s));
    lo[0] <= c[0] + r && hi[0] >= c[0] - r && lo[1] <= c[1] + r && hi[1] >= c[1] - r
}

/// The park dragged from a (beside a road: its front lies along that
/// road's edge, on the side toward b) to b: as wide along the road as the
/// drag, as deep as b lies back from it, its sides at least and at most
/// `sides` long, and drawn in to the kerbs of roads that run along them.
pub fn area_site(net: &Net, kind: Service, a: P, b: P) -> Result<Site, String> {
    let road = |sg: &crate::net::Seg| sg.way.is_road();
    let Some((s, t, q, _)) = net.nearest_on(a, 3.0, road) else { return Err("Start it beside a road: its front lies along it".into()) };
    if !net.fronted(s) {
        return Err("Not beside an expressway or a raised road".into());
    }
    let half = net.segs[s].way.half();
    let dir = norm(tangent(&net.bez(s), t));
    let mut n = left(dir);
    if dot(sub(b, q), n) < 0.0 {
        n = mul(n, -1.0);
    }
    let o = add(q, mul(n, half));
    let at = |p: P| {
        let r = sub(p, o);
        (dot(r, dir), dot(r, n))
    };
    let (lo, hi) = sides(kind);
    let (ub, vb) = at(b);
    let (mut u0, mut u1) = (ub.min(0.0), ub.max(0.0));
    if u1 - u0 < lo {
        let m = 0.5 * (u0 + u1);
        (u0, u1) = (m - 0.5 * lo, m + 0.5 * lo);
    }
    if u1 - u0 > hi {
        if ub < 0.0 {
            u0 = u1 - hi;
        } else {
            u1 = u0 + hi;
        }
    }
    let mut v1 = vb.clamp(lo, hi);
    // Roads running along its back and its sides stay: the side comes in
    // (or out) to the nearest one's kerb.
    let mid = add(o, add(mul(dir, 0.5 * (u0 + u1)), mul(n, 0.5 * v1)));
    let reach = 0.5 * ((u1 - u0).hypot(v1)) + 3.0;
    // (How far each side moves, and where to.)
    let (mut back, mut right, mut left_) = ((f32::MAX, v1), (f32::MAX, u1), (f32::MAX, u0));
    for k in 0..net.segs.len() {
        let sg = &net.segs[k];
        if k == s || !sg.way.is_road() || !near_box(net, k, mid, reach) {
            continue;
        }
        let h = sg.way.half();
        for (_, x, d) in along(net, k) {
            let (u, v) = at(x);
            if dot(d, dir).abs() > 0.94 && u > u0 && u < u1 && v > lo && (v - v1).abs() < h + SNAP && (v - v1).abs() < back.0 {
                back = ((v - v1).abs(), v - h - 0.02);
            }
            if dot(d, n).abs() > 0.94 && v > 0.0 && v < v1 {
                if (u - u1).abs() < h + SNAP && (u - u1).abs() < right.0 {
                    right = ((u - u1).abs(), u - h - 0.02);
                }
                if (u - u0).abs() < h + SNAP && (u - u0).abs() < left_.0 {
                    left_ = ((u - u0).abs(), u + h + 0.02);
                }
            }
        }
    }
    (v1, u1, u0) = (back.1, right.1, left_.1);
    // Brought in on one side only, it keeps its least width by the other.
    let (at_left, at_right) = (left_.0 < f32::MAX, right.0 < f32::MAX);
    if u1 - u0 < lo && at_left != at_right {
        if at_left {
            u1 = u0 + lo;
        } else {
            u0 = u1 - lo;
        }
    }
    // Taken out past its largest to a kerb, it keeps to its largest (the
    // kerb it reached on one side only kept).
    if u1 - u0 > hi {
        if at_right && !at_left {
            u0 = u1 - hi;
        } else {
            u1 = u0 + hi;
        }
    }
    v1 = v1.min(hi);
    if u1 - u0 < lo || v1 < lo {
        return Err(format!("Too small there: at least {} by {} between the roads", short(lo), short(lo)));
    }
    let f0 = add(o, mul(dir, u0));
    let f1 = add(o, mul(dir, u1));
    let mut corners = [f0, f1, add(f1, mul(n, v1)), add(f0, mul(n, v1))];
    if area(&corners) < 0.0 {
        corners = [f1, f0, add(f0, mul(n, v1)), add(f1, mul(n, v1))];
    }
    Ok(Site { kind, corners, face: mul(n, -1.0), staff: 0, tech: 0, size: 0, fouled: 0, wear: 0.0, private: false, crew_kept: false, sanatorium: false, access: 0.0 })
}

/// What laying out a park would do.
#[derive(Clone, Debug, PartialEq)]
pub struct AreaPlan {
    pub site: Site,
    pub cost: f64,
    /// Road stretches it closes, cut at its edge.
    pub closes: usize,
    /// The buildings on it, cleared.
    pub clears: Loss,
}

impl AreaPlan {
    /// "City park, 12 by 8: $9,600; closes 3 streets; clears 4 buildings:
    /// 12 people's homes".
    pub fn text(&self) -> String {
        let mut s = format!("{}, {:.0} by {:.0}: ${:.0}", self.site.kind.name(), self.site.wide(), self.site.deep(), self.cost);
        if self.closes > 0 {
            s += &format!("; closes {} road{} at its edge", self.closes, if self.closes == 1 { "" } else { "s" });
        }
        if let Some(t) = self.clears.text() {
            s += "; ";
            s += &t.to_lowercase();
        }
        s
    }
}

/// Whether a plot centred at c could share ground with the site (a city
/// has a hundred thousand plots).
fn near(site: &Site, c: P) -> bool {
    dist(site.centre(), c) < 0.5 * site.wide().hypot(site.deep()) + 3.0
}

/// The roads with any of their middle inside the site, and whether each
/// may be cut (or why not).
fn roads_inside(net: &Net, site: &Site) -> Result<Vec<usize>, String> {
    let fr = Frame::of(site);
    let c = site.centre();
    let r = 0.5 * fr.wide.hypot(fr.deep) + 1.5;
    let mut cut = Vec::new();
    for k in 0..net.segs.len() {
        if !near_box(net, k, c, r) {
            continue;
        }
        let sg = &net.segs[k];
        let h = sg.way.half();
        let pts = along(net, k);
        if pts.iter().any(|&(_, x, _)| fr.inside(x, 0.01)) {
            match sg.way {
                Way::Rail => return Err("A railway runs through it".into()),
                Way::Expressway => return Err("An expressway runs through it".into()),
                _ if sg.county => return Err("The county's road in runs through it".into()),
                _ if net.raised(k) => return Err("A bridge runs over it".into()),
                _ => cut.push(k),
            }
            continue;
        }
        // A way along a side, its middle outside but its width over the
        // park.
        let over = pts.iter().any(|&(_, x, d)| {
            let (u, v) = fr.at(x);
            let m = h - 0.03;
            let near_side = |e: f32, w: f32| e > -m && e < w + m;
            if !(near_side(u, fr.wide) && near_side(v, fr.deep)) {
                return false;
            }
            // Running along the side it's over, not ending at it.
            let along_front = dot(d, fr.along).abs() > 0.7;
            (along_front && (v < 0.0 || v > fr.deep)) || (!along_front && (u < 0.0 || u > fr.wide))
        });
        if over {
            return Err(if sg.way == Way::Rail { "A railway runs along its edge: drag it a little smaller".into() } else { "A road runs along its edge: drag it a little smaller, or over the road".into() });
        }
    }
    Ok(cut)
}

/// Cut the roads that run inside the site at its edge, and take away what
/// lies inside.
fn cut_inside(net: &mut Net, site: &Site) {
    let fr = Frame::of(site);
    for _ in 0..10_000 {
        let mut acted = false;
        for s in 0..net.segs.len() {
            if !net.segs[s].way.is_road() {
                continue;
            }
            let pts = along(net, s);
            let n = pts.len() - 1;
            let mut ins: Vec<bool> = pts.iter().map(|&(_, x, _)| fr.inside(x, 0.01)).collect();
            // An end on the edge goes with the way it leads.
            ins[0] = ins[1];
            ins[n] = ins[n - 1];
            if !ins.iter().any(|&x| x) {
                continue;
            }
            if ins.iter().all(|&x| x) {
                net.remove_seg(s);
                acted = true;
                break;
            }
            let i = (0..n).find(|&i| ins[i] != ins[i + 1]).unwrap();
            let bz = net.bez(s);
            let (mut lo, mut hi) = (pts[i].0, pts[i + 1].0);
            for _ in 0..24 {
                let m = 0.5 * (lo + hi);
                if fr.inside(eval(&bz, m), 0.0) == ins[i] {
                    lo = m;
                } else {
                    hi = m;
                }
            }
            net.split_seg(s, 0.5 * (lo + hi));
            acted = true;
            break;
        }
        if !acted {
            break;
        }
    }
}

impl Game {
    /// What dragging out a park of `kind` from a to b would do, or why it
    /// can't be.
    pub fn plan_area(&self, kind: Service, a: P, b: P) -> Result<AreaPlan, String> {
        if let Some(why) = self.service_locked(kind) {
            return Err(why);
        }
        let site = area_site(&self.net, kind, a, b)?;
        let fr = Frame::of(&site);
        // Over it, half a unit apart.
        let (nu, nv) = ((fr.wide / 0.5).ceil() as usize, (fr.deep / 0.5).ceil() as usize);
        let pts: Vec<P> = (0..=nv)
            .flat_map(|j| (0..=nu).map(move |i| (i, j)))
            .map(|(i, j)| {
                let (u, v) = (0.02 + 0.96 * i as f32 / nu as f32, 0.02 + 0.96 * j as f32 / nv as f32);
                lerp(lerp(site.corners[0], site.corners[1], u), lerp(site.corners[3], site.corners[2], u), v)
            })
            .collect();
        if pts.iter().any(|&x| !self.map.ground.inside(x)) {
            return Err("That runs off the map".into());
        }
        if !pts.iter().all(|&x| self.owns(x)) {
            return Err("The town doesn't own all that land (buy it with the Land tool)".into());
        }
        let wet = pts.iter().filter(|&&x| self.map.wet(x)).count();
        if 2 * wet > pts.len() {
            return Err("Mostly water: a park needs dry ground (it may take in a pond)".into());
        }
        if self.services.iter().any(|o| shared(&o.corners, &site.corners) > 0.02) {
            return Err("Another service stands there".into());
        }
        let cut = roads_inside(&self.net, &site)?;
        let mut clears = Loss::default();
        for p in self.plots.iter().filter(|p| near(&site, p.centre)) {
            if let Some(b) = p.building
                && shared(&p.poly, &site.corners) > 0.05
            {
                clears.add(p.zone, b.occ);
            }
        }
        let cost = (site.cost() * crate::net::price_index(self.year())).round();
        if cost > self.money {
            return Err(format!("Not enough money (${cost:.0} needed)"));
        }
        Ok(AreaPlan { site, cost, closes: cut.len(), clears })
    }

    /// Lay out a park of `kind` dragged from a to b: the roads inside cut
    /// at its edge, the buildings on it cleared.
    pub fn build_area(&mut self, kind: Service, a: P, b: P) -> Result<AreaPlan, String> {
        let plan = self.plan_area(kind, a, b)?;
        let site = plan.site.clone();
        for p in self.plots.iter_mut().filter(|p| near(&site, p.centre)) {
            if p.building.is_some() && shared(&p.poly, &site.corners) > 0.05 {
                p.building = None;
            }
        }
        if plan.closes > 0 {
            cut_inside(&mut self.net, &site);
            self.prune_sheds();
        }
        self.money -= plan.cost;
        if !levelled(kind) {
            self.shape_park(&site);
        }
        self.put_site(site.clone());
        let mut msg = format!("Laid out {} {} by {} at {}", a_name(kind), short(site.wide()), short(site.deep()), self.place_name(site.centre()));
        if plan.closes > 0 {
            msg += &format!(", closing {} road{} at its edge", plan.closes, if plan.closes == 1 { "" } else { "s" });
        }
        if let Some(t) = plan.clears.text() {
            msg += "; it ";
            msg += &t.to_lowercase();
        }
        self.say(&msg);
        Ok(plan)
    }

    /// How much the parks laid out over an area lift the plot at c (0..1,
    /// as a park's `PlotState::park`), and what they add to the worth of
    /// its land.
    pub(crate) fn area_parks_at(&self, c: P, zone: Option<crate::plots::Zone>) -> (f32, f32) {
        let (mut lift, mut value) = (0.0f32, 0.0f32);
        for s in self.services.iter().filter(|s| is_area(s.kind)) {
            let a = s.area();
            let r = edge_reach(s.kind, a);
            let d = crate::ground::poly_distance(&s.corners, c).max(0.0);
            if d < r {
                let w = s.staffing() * (1.0 - d / r) * weight(s.kind, zone);
                lift = lift.max(w);
                value += edge_value(s.kind, a) * w;
            }
        }
        (lift, value)
    }
}


/// A city park's paths: a main path's half width (about 3.5 m wide), the
/// loop's, and how far in from the edge the loop runs.
pub const MAIN: f32 = 0.11;
pub const LOOP: f32 = 0.075;
pub const LOOP_IN: f32 = 0.6;

impl Game {
    /// A city park's ground, as it's laid out: eased over (the steps the
    /// buildings on it were levelled into, and the roads' banks, smoothed
    /// away into the lie of the land around it), and its pond dug, its
    /// banks cut down to the water on the uphill side so the water lies
    /// level (Kyle wants the land to make sense where things are built).
    pub(crate) fn shape_park(&mut self, site: &Site) {
        let l = Layout::of(site);
        let (w, d) = (l.w, l.d);
        // Its edge, each side smoothed along itself (its ends kept), and
        // the ground within made from them (a Coons patch).
        let side = |from: P, to: P| -> Vec<f32> {
            let n = ((dist(from, to) / 0.25).ceil() as usize).max(2);
            let raw: Vec<f32> = (0..=n).map(|k| self.map.height(l.world(lerp(from, to, k as f32 / n as f32)))).collect();
            let r = 6isize;
            let mut sm: Vec<f32> = (0..=n as isize)
                .map(|k| {
                    let (a, b) = ((k - r).max(0) as usize, ((k + r) as usize).min(n));
                    raw[a..=b].iter().sum::<f32>() / (b - a + 1) as f32
                })
                .collect();
            let (e0, e1) = (raw[0] - sm[0], raw[n] - sm[n]);
            for (k, v) in sm.iter_mut().enumerate() {
                *v += e0 + (e1 - e0) * k as f32 / n as f32;
            }
            sm
        };
        let along = |c: &[f32], t: f32| {
            let x = t.clamp(0.0, 1.0) * (c.len() - 1) as f32;
            let i = (x.floor() as usize).min(c.len() - 2);
            c[i] + (c[i + 1] - c[i]) * (x - i as f32)
        };
        let (front, back) = (side([0.0, 0.0], [w, 0.0]), side([0.0, d], [w, d]));
        let (left, right) = (side([0.0, 0.0], [0.0, d]), side([w, 0.0], [w, d]));
        let (c00, c10, c01, c11) = (front[0], front[front.len() - 1], back[0], back[back.len() - 1]);
        let patch = |u: f32, v: f32| {
            let (s, t) = (u / w, v / d);
            (1.0 - t) * along(&front, s) + t * along(&back, s) + (1.0 - s) * along(&left, t) + s * along(&right, t)
                - ((1.0 - s) * (1.0 - t) * c00 + s * (1.0 - t) * c10 + (1.0 - s) * t * c01 + s * t * c11)
        };
        let ease = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let f = &self.map.ground.height;
        let (lo, hi) = site.corners.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(a, b), q| ([a[0].min(q[0]), a[1].min(q[1])], [b[0].max(q[0]), b[1].max(q[1])]));
        let cell = |x: f32, n: usize| ((x / f.step).floor().max(0.0) as usize).min(n - 1);
        let (i0, i1, j0, j1) = (cell(lo[0], f.nx), cell(hi[0] + f.step, f.nx), cell(lo[1], f.ny), cell(hi[1] + f.step, f.ny));
        let frame = |p: P| {
            let r = sub(p, l.o);
            [dot(r, l.along), dot(r, l.back)]
        };
        let wet = crate::water::WATER_LEVEL;
        // (Eased in from its edge; less far in a small one.)
        let band = (0.3 * w.min(d)).min(1.2);
        let mut set = Vec::new();
        for j in j0..=j1 {
            for i in i0..=i1 {
                let q = frame(f.pos(i, j));
                let edge = q[0].min(w - q[0]).min(q[1]).min(d - q[1]);
                if edge < 0.0 || f.at(i, j) < wet {
                    continue;
                }
                let h = f.at(i, j);
                set.push((j * f.nx + i, h + (patch(q[0], q[1]) - h) * ease(edge / band)));
            }
        }
        let f = &mut self.map.ground.height;
        for &(k, y) in &set {
            f.v[k] = y.max(wet + 0.01);
        }
        // The pond: dug out below the lowest of its edge.
        if let Some(pond) = &l.pond {
            let f = &self.map.ground.height;
            let low = pond.iter().map(|&q| f.sample(l.world(q))).fold(f32::MAX, f32::min);
            let high = pond.iter().map(|&q| f.sample(l.world(q))).fold(f32::MIN, f32::max);
            // The bank cut back gently: the steeper the hillside, the further.
            let bank = (4.0 * (high - low)).clamp(1.0, 4.0);
            let mut dig = Vec::new();
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let (q, h) = (frame(f.pos(i, j)), f.at(i, j));
                    let e = crate::ground::poly_distance(pond, q);
                    if e < 0.0 {
                        dig.push((j * f.nx + i, low - 0.05 - 0.15 * ease(-e / 0.6)));
                    } else if e < bank && h > low + 0.01 {
                        dig.push((j * f.nx + i, h + (low + 0.01 - h) * ease(1.0 - e / bank)));
                    } else if e < 0.6 && h < low + 0.01 {
                        // A low rim made up where the ground falls away.
                        dig.push((j * f.nx + i, h + (low + 0.01 - h) * ease(1.0 - e / 0.6)));
                    }
                }
            }
            let f = &mut self.map.ground.height;
            for (k, y) in dig {
                f.v[k] = y.max(wet + 0.005);
            }
        }
        self.map.ground.edits.0 += 1;
    }
}

/// A hash, 0..1, for the layout's turns.
fn hash01(i: usize, salt: u32) -> f32 {
    let mut h = (i as u32).wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65535.0
}

/// How a city park is laid out, in its own frame: along its front from
/// its first corner (u, 0..w) and back from its front (v, 0..d).
pub struct Layout {
    pub o: P,
    pub along: P,
    pub back: P,
    pub w: f32,
    pub d: f32,
    /// Paths: their ends and half width.
    pub paths: Vec<(P, P, f32)>,
    /// The plaza's middle and radius.
    pub plaza: (P, f32),
    /// The pond's edge, if it has one.
    pub pond: Option<Vec<P>>,
    pub seed: usize,
}

pub fn seg_dist(a: P, b: P, p: P) -> f32 {
    let ab = sub(b, a);
    let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-9)).clamp(0.0, 1.0);
    dist(p, add(a, mul(ab, t)))
}

impl Layout {
    pub fn of(s: &Site) -> Layout {
        let [c0, c1, _, c3] = s.corners;
        let (w, d) = (dist(c0, c1), dist(c0, c3));
        let along = mul(sub(c1, c0), 1.0 / w.max(1e-6));
        let back = mul(sub(c3, c0), 1.0 / d.max(1e-6));
        let seed = s.corners.iter().fold(0x9e37_79b9usize, |h, q| h.wrapping_mul(31) ^ q[0].to_bits() as usize ^ (q[1].to_bits() as usize).rotate_left(16));
        let m = w.min(d);
        let c = [0.5 * w, 0.5 * d];
        let plaza_r = (0.1 * m).clamp(0.4, 1.6);
        // In from the front's middle; from the back and the sides' middles
        // when it reaches that far; from the corners in a big one.
        let mut ends = vec![[0.5 * w, 0.0]];
        if d >= 7.0 {
            ends.push([0.5 * w, d]);
        }
        if w >= 7.0 && d >= 5.0 {
            ends.extend([[0.0, 0.5 * d], [w, 0.5 * d]]);
        }
        // (Bar the one whose quarter the pond lies in.)
        if m >= 14.0 {
            let pond_by = (hash01(seed, 11) * 4.0) as usize;
            ends.extend([[0.0, 0.0], [w, 0.0], [w, d], [0.0, d]].into_iter().enumerate().filter(|&(k, _)| k != pond_by).map(|(_, e)| e));
        }
        let mut paths = Vec::new();
        for (i, &e) in ends.iter().enumerate() {
            let len = dist(e, c);
            let side = left(norm(sub(c, e)));
            let bend = add(lerp(e, c, 0.5), mul(side, (hash01(seed.wrapping_add(i), 7) - 0.5) * 0.3 * len));
            let stop = add(c, mul(norm(sub(bend, c)), 0.9 * plaza_r));
            paths.push((e, bend, MAIN));
            paths.push((bend, stop, MAIN));
        }
        if m >= 6.0 {
            let (a, b) = (LOOP_IN, [w - LOOP_IN, d - LOOP_IN]);
            let k = [[a, a], [b[0], a], b, [a, b[1]]];
            for i in 0..4 {
                paths.push((k[i], k[(i + 1) % 4], LOOP));
            }
        }
        // A pond in a big one, where it's clearest of the paths (in its
        // back half, by a little, if the two are as clear).
        let pond = (w * d >= 100.0 && m >= 8.0)
            .then(|| {
                let clear = |q: P| paths.iter().map(|&(a, b, h)| seg_dist(a, b, q) - h).fold(f32::MAX, f32::min).min(dist(q, c) - plaza_r);
                let (q, room) = (0..=12)
                    .flat_map(|j| (0..=12).map(move |i| [w * (0.12 + 0.76 * i as f32 / 12.0), d * (0.12 + 0.76 * j as f32 / 12.0)]))
                    .map(|q| (q, clear(q) + 0.02 * q[1] / d))
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap();
                let r = (0.2 * m).min(6.0).min((room - 0.4) / 1.35);
                (r >= 0.8).then(|| {
                    let (rx, rz) = if w >= d { (1.15 * r, 0.85 * r) } else { (0.85 * r, 1.15 * r) };
                    let (p3, p5) = (hash01(seed, 13) * 6.3, hash01(seed, 14) * 6.3);
                    (0..28)
                        .map(|k| {
                            let a = std::f32::consts::TAU * k as f32 / 28.0;
                            let f = 1.0 + 0.1 * (3.0 * a + p3).sin() + 0.06 * (5.0 * a + p5).sin();
                            [q[0] + rx * f * a.cos(), q[1] + rz * f * a.sin()]
                        })
                        .collect::<Vec<P>>()
                })
            })
            .flatten();
        Layout { o: c0, along, back, w, d, paths, plaza: (c, plaza_r), pond, seed }
    }

    /// A point of the park's frame, in the world.
    pub fn world(&self, q: P) -> P {
        add(self.o, add(mul(self.along, q[0]), mul(self.back, q[1])))
    }

    /// How far q is from the nearest path's edge.
    pub fn off_path(&self, q: P) -> f32 {
        self.paths.iter().map(|&(a, b, h)| seg_dist(a, b, q) - h).fold(f32::MAX, f32::min)
    }

    /// Whether q is within m of the pond (or in it).
    pub fn by_pond(&self, q: P, m: f32) -> bool {
        self.pond.as_ref().is_some_and(|p| crate::ground::poly_distance(p, q) < m)
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plots::{BKind, Building, Zone};

    /// Flat open ground the town owns, with a grid of streets 10 apart
    /// (x and z from 20 to 80), its plots zoned for homes and built on.
    fn grid() -> Game {
        let mut g = Game::on(crate::Map::flat(9, [128.0, 128.0]));
        g.money = 1e7;
        g.own_all();
        g.year_set(1900);
        // The streets across, then the cross streets block by block.
        let zs: Vec<f32> = (0..=6).map(|k| 20.0 + 10.0 * k as f32).collect();
        for &z in &zs {
            assert!(g.build_way(&straight([20.0, z], [80.0, z]), Way::Street, false).problem.is_none());
        }
        for &x in &zs {
            for w in zs.windows(2) {
                let pl = g.build_way(&straight([x, w[0]], [x, w[1]]), Way::Street, false);
                assert!(pl.problem.is_none(), "{:?} at {x}, {}", pl.problem, w[0]);
            }
        }
        // A road in from the map's edge.
        g.map.road = vec![[0.5, 55.0], [20.0, 55.0]];
        assert!(g.build_way(&straight([0.5, 55.0], [20.0, 55.0]), Way::Street, false).problem.is_none());
        for p in g.plots.iter_mut() {
            p.zone = Some(Zone::Res);
            let mut b = Building::new(BKind::Cottage, 0);
            b.occ = 4;
            p.building = Some(b);
        }
        g
    }

    #[test]
    fn a_park_dragged_out_beside_a_road_fronts_it_and_comes_in_to_the_kerbs_around_it() {
        let g = grid();
        // From beside the street at z = 30, over the block, to the middle
        // of the street at z = 40 and the cross streets at x = 30 and 40:
        // the whole block, kerb to kerb.
        let site = area_site(&g.net, Service::CityPark, [31.0, 30.7], [40.2, 39.9]).unwrap();
        let h = Way::Street.half();
        let (lo, hi) = site.corners.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, u), q| ([l[0].min(q[0]), l[1].min(q[1])], [u[0].max(q[0]), u[1].max(q[1])]));
        for (got, want) in [(lo[0], 30.0 + h), (hi[0], 40.0 - h), (lo[1], 30.0 + h), (hi[1], 40.0 - h)] {
            assert!((got - want).abs() < 0.05, "{:?}: {got} against {want}", site.corners);
        }
        assert!(dot(site.face, [0.0, -1.0]) > 0.99, "it faces the street it was dragged from");
        let plan = g.plan_area(Service::CityPark, [31.0, 30.7], [40.2, 39.9]).unwrap();
        assert_eq!(plan.closes, 0, "no road inside");
        assert!(plan.clears.buildings > 0 && plan.clears.residents == 4 * plan.clears.buildings);
    }

    #[test]
    fn a_park_over_whole_blocks_closes_the_streets_inside_and_clears_the_buildings() {
        let mut g = grid();
        let homes = g.plots.iter().filter(|p| p.building.is_some()).count();
        // Two blocks by two, from the street at z = 30 to the one at 50,
        // between x = 30 and 50: the streets at x = 40 and z = 40 run
        // through it.
        let plan = g.build_area(Service::CityPark, [31.0, 30.7], [50.1, 50.2]).unwrap();
        let s = &plan.site;
        assert!((s.wide() - (20.0 - 2.0 * Way::Street.half())).abs() < 0.1 && (s.deep() - (20.0 - 2.0 * Way::Street.half())).abs() < 0.1, "{} by {}", s.wide(), s.deep());
        assert!(plan.closes >= 2, "{} closed", plan.closes);
        let fr = Frame::of(s);
        for k in 0..g.net.segs.len() {
            for (_, x, _) in along(&g.net, k) {
                assert!(!fr.inside(x, 0.05), "a road still runs through it at {x:?}");
            }
        }
        for p in &g.plots {
            assert!(shared(&p.poly, &s.corners) < 0.05, "a plot on the park at {:?}", p.centre);
        }
        let left = g.plots.iter().filter(|p| p.building.is_some()).count();
        assert_eq!(left + plan.clears.buildings as usize, homes, "the rest stand");
        assert!(g.log.last().unwrap().contains("closing") && g.log.last().unwrap().contains("clears"), "{:?}", g.log.last());
        assert_eq!(g.services.len(), 1);
        assert!((g.services[0].room() - s.area() / AREA_ROOM).abs() < 1e-3);
    }

    #[test]
    fn a_park_cannot_take_in_a_railway_or_lie_over_a_road_along_its_edge() {
        let mut g = grid();
        assert!(g.build_way(&straight([0.5, 64.0], [g.map.size()[0] - 0.5, 64.0]), Way::Rail, false).problem.is_none());
        assert_eq!(g.plan_area(Service::CityPark, [31.0, 60.7], [39.0, 69.0]).unwrap_err(), "A railway runs through it");
        // Dragged short, it is made the least size; squeezed between
        // roads under it, it can't be.
        let least = g.plan_area(Service::CityPark, [31.0, 30.7], [32.0, 32.0]);
        assert!(least.is_ok(), "made the least size: {least:?}");
        assert!(g.build_way(&straight([33.0, 20.0], [33.0, 30.0]), Way::Street, false).problem.is_none());
        assert!(g.plan_area(Service::CityPark, [31.0, 20.7], [32.0, 25.0]).unwrap_err().starts_with("Too small"));
    }

    #[test]
    fn the_week_lifts_the_plots_around_a_city_park() {
        let mut g = grid();
        g.build_area(Service::CityPark, [31.0, 30.7], [50.1, 50.2]).unwrap();
        for _ in 0..3 {
            g.week_tick();
        }
        let s = g.services[0].clone();
        assert!(s.staff > 0, "it hired its keepers");
        let r = edge_reach(s.kind, s.area());
        let lift = |near: bool| g.plots.iter().filter(|p| (crate::ground::poly_distance(&s.corners, p.centre) < 2.0) == near && (near || crate::ground::poly_distance(&s.corners, p.centre) > r + 1.0)).map(|p| p.st.park).fold(0.0f32, f32::max);
        assert!(lift(true) > 0.5 && lift(false) == 0.0, "{} by it, {} past its reach", lift(true), lift(false));
    }

    #[test]
    fn a_bigger_park_lifts_plots_further_and_its_land_more() {
        let mut g = grid();
        g.build_area(Service::CityPark, [31.0, 30.7], [39.5, 39.5]).unwrap();
        let small = g.services[0].clone();
        g.services[0].staff = g.services[0].staff_needed();
        let r1 = edge_reach(Service::CityPark, small.area());
        // East of it, from its edge (x = 39.5).
        let east = |g: &Game, x: f32, d: f32| g.area_parks_at([x + d, 35.0], Some(Zone::Res));
        assert!(east(&g, 39.5, 0.5).0 > 0.8 && east(&g, 39.5, r1 + 0.5) == (0.0, 0.0), "{:?}", east(&g, 39.5, 0.5));
        let mut big = grid();
        big.build_area(Service::CityPark, [31.0, 30.7], [60.0, 60.0]).unwrap();
        big.services[0].staff = big.services[0].staff_needed();
        assert!(edge_reach(Service::CityPark, big.services[0].area()) > r1 + 3.0);
        let (bl, bv) = east(&big, 59.5, 3.0);
        let (sl, sv) = east(&g, 39.5, 3.0);
        assert!(bl > sl && bv > sv, "{bl} {bv} against {sl} {sv}");
        // Its price, upkeep and staff go by its area.
        assert!(big.services[0].cost() > 3.0 * small.cost() && big.services[0].staff_needed() > 3 * small.staff_needed());
    }
    #[test]
    fn a_park_eases_the_ground_over_and_digs_its_pond_level() {
        let mut g = grid();
        // A bank 0.6 high across it, at x = 45, as terraces leave.
        let f = &mut g.map.ground.height;
        for j in 0..f.ny {
            for i in 0..f.nx {
                let x = f.pos(i, j)[0];
                f.set(i, j, 0.3 + if x > 45.0 { 0.6 } else { 0.0 });
            }
        }
        g.build_area(Service::CityPark, [31.0, 30.7], [60.0, 60.0]).unwrap();
        let site = g.services[0].clone();
        let l = Layout::of(&site);
        let f = &g.map.ground.height;
        let frame = |p: P| {
            let r = sub(p, l.o);
            [dot(r, l.along), dot(r, l.back)]
        };
        let mut steepest = 0.0f32;
        for j in 0..f.ny - 1 {
            for i in 0..f.nx - 1 {
                let q = frame(f.pos(i, j));
                if q[0].min(l.w - q[0]).min(q[1]).min(l.d - q[1]) >= 1.5 {
                    steepest = steepest.max((f.at(i + 1, j) - f.at(i, j)).abs()).max((f.at(i, j + 1) - f.at(i, j)).abs());
                }
            }
        }
        assert!(steepest < 0.15, "the bank's still there: {steepest} in a step");
        // Its rim holds water over its bed (drawn just over the bed's
        // highest, `bigparks`).
        let pond = l.pond.as_ref().expect("a big park has a pond");
        let (mut bed, mut rim, mut under) = (f32::MIN, f32::MAX, 0);
        for j in 0..f.ny {
            for i in 0..f.nx {
                let e = crate::ground::poly_distance(pond, frame(f.pos(i, j)));
                if e < -0.15 {
                    bed = bed.max(f.at(i, j));
                    under += 1;
                } else if (0.05..0.3).contains(&e) {
                    rim = rim.min(f.at(i, j));
                }
            }
        }
        assert!(under > 50 && bed + 0.03 < rim, "the bed's {bed} high, the rim {rim} ({under} under water)");
    }
    #[test]
    fn each_kind_keeps_to_its_sizes_and_has_a_keeper() {
        let g = grid();
        // A playground dragged too far comes in to its largest; ball
        // fields need room for a diamond.
        let pg = area_site(&g.net, Service::Playground, [31.0, 30.7], [39.0, 38.0]).unwrap();
        assert!(pg.wide() <= 5.01 && pg.deep() <= 5.01, "{} by {}", pg.wide(), pg.deep());
        assert!(area_site(&g.net, Service::BallFields, [31.0, 30.7], [33.0, 33.0]).is_ok_and(|s| s.wide() >= 3.99 && s.deep() >= 3.99));
        let mut g = grid();
        g.build_area(Service::Playground, [31.0, 30.7], [32.5, 32.5]).unwrap();
        assert_eq!(g.services[0].staff_needed(), 1, "a small one still has its keeper");
        assert!(g.log.last().is_some_and(|m| m.starts_with("Laid out a playground")), "{:?}", g.log.last());
    }

    #[test]
    fn a_plaza_does_most_for_shops_and_a_playground_for_homes() {
        let at = |kind: Service| {
            let mut g = grid();
            g.build_area(kind, [31.0, 30.7], [39.5, 39.5]).unwrap();
            g.services[0].staff = g.services[0].staff_needed();
            // A unit east of its edge.
            let c = [g.services[0].corners.iter().map(|q| q[0]).fold(f32::MIN, f32::max) + 1.0, 33.0];
            (g.area_parks_at(c, Some(Zone::Com)), g.area_parks_at(c, Some(Zone::Res)))
        };
        let ((pc, pcv), (pr, prv)) = at(Service::Plaza);
        assert!(pc > pr && pcv > prv, "a plaza: shops {pc} {pcv}, homes {pr} {prv}");
        let ((gc, _), (gr, grv)) = at(Service::Playground);
        assert!(gr > gc && gr > 0.5, "a playground: homes {gr}, shops {gc}");
        // A city park's worth to the land is more than a playground's.
        let ((_, _), (_, cv)) = at(Service::CityPark);
        assert!(cv > grv, "{cv} against {grv}");
    }

    #[test]
    fn a_plaza_and_ball_fields_are_levelled_and_a_playground_eased() {
        for (kind, flat) in [(Service::Plaza, true), (Service::BallFields, true), (Service::Playground, false)] {
            let mut g = grid();
            let f = &mut g.map.ground.height;
            for j in 0..f.ny {
                for i in 0..f.nx {
                    let p = f.pos(i, j);
                    f.set(i, j, 0.5 + 0.04 * (p[1] - 30.0).max(0.0));
                }
            }
            g.build_area(kind, [31.0, 30.7], [39.5, 39.5]).unwrap();
            let s = g.services[0].clone();
            // (A unit in from its front and back: its edges by the roads
            // keep the roads' verges.)
            let (f, b) = (lerp(s.corners[0], s.corners[1], 0.5), lerp(s.corners[3], s.corners[2], 0.5));
            let (front, back) = (g.map.height(add(f, mul(norm(sub(b, f)), 1.0))), g.map.height(add(b, mul(norm(sub(f, b)), 1.0))));
            assert_eq!((back - front).abs() < 0.05, flat, "{kind:?}: front {front}, back {back}");
        }
    }
}
