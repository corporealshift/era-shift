//! Run-round loops: a second track beside the end of a railway line,
//! joined to it by a switch at each end, so an engine can leave its train
//! standing, run round it on the loop and couple on at the other end
//! (Kyle, on a loop or siding for that: "4 yes sure why not"). Laid with
//! the rail tool's Loop: click near the end of a line, on the side the
//! loop should go. A railway's curves are gentle, so each crossover runs
//! `LOOP_CROSS` along the line, and the loop needs `loop_length()` of
//! plain, straight line at the end (no junction or crossing on it); it
//! leaves `LOOP_STUB` of line past the far switch for the engine.
//!
//! The usual checks for laying a way would refuse a crossover, which
//! runs alongside the line it leaves; the loop is laid as it is here.
//!
//! Engine sheds: the other way to end a line (Kyle: "oh I meant garages
//! for trains"). Built with the rail tool's Shed over the end of a line,
//! on `SHED_LEN` of plain, straight line: a train runs in and the doors
//! close behind it; inside, its engine is turned and put on the other end
//! of the train; the doors open and it comes out engine first.

use crate::game::Game;
use crate::geom::*;
use crate::net::{price_index, Net, Way, MIN_SEG};
use crate::preview::Loss;

/// From the end of the line to the first switch: room for the engine.
pub const LOOP_STUB: f32 = 0.6;
/// Each crossover, along the line.
pub const LOOP_CROSS: f32 = 5.5;
/// The straight between them.
pub const LOOP_MIDDLE: f32 = 0.5;
/// The loop's track beside the line's, centre to centre: a double-track
/// bed's width (`Way::Rail.half()` each side), so the two beds lie side by
/// side; at the line's end both have narrowed to one track.
pub const LOOP_OFFSET: f32 = 1.1;

/// An engine shed: from the end of the line out to its doors (a train
/// and room to spare), how far it runs on past the end (the engine's
/// nose and the buffers), and across.
pub const SHED_LEN: f32 = 3.0;
pub const SHED_PAST: f32 = 0.45;
pub const SHED_WIDE: f32 = 0.78;
/// An engine shed's price (in 1885 dollars, as the services') and its
/// upkeep a month.
pub const SHED_COST: f64 = 600.0;
pub const SHED_UPKEEP: f64 = 6.0;

/// An engine shed over the end of a line (see the module).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Shed {
    /// The end of the line, inside it.
    pub end: P,
    /// From the end back along the line, out through its doors (unit).
    pub dir: P,
    /// The year it went up (its look).
    pub built: i32,
}

impl Shed {
    /// Its doors' middle.
    pub fn door(&self) -> P {
        add(self.end, mul(self.dir, SHED_LEN))
    }
    /// Its outline: door left, door right, back right, back left.
    pub fn outline(&self) -> [P; 4] {
        let side = mul(left(self.dir), 0.5 * SHED_WIDE);
        let (d, b) = (self.door(), sub(self.end, mul(self.dir, SHED_PAST)));
        [add(d, side), sub(d, side), sub(b, side), add(b, side)]
    }
    pub fn contains(&self, p: P) -> bool {
        let q = sub(p, self.end);
        let along = dot(q, self.dir);
        (-SHED_PAST..=SHED_LEN).contains(&along) && cross(self.dir, q).abs() <= 0.5 * SHED_WIDE
    }
}

/// What building an engine shed at a place would do.
#[derive(Clone, Debug, Default)]
pub struct ShedPlan {
    pub shed: Option<Shed>,
    pub cost: f64,
    pub problem: Option<String>,
}

/// The plain line a loop needs at the end of a line.
pub fn loop_length() -> f32 {
    LOOP_STUB + 2.0 * LOOP_CROSS + LOOP_MIDDLE
}

/// What laying a loop at a place would do.
#[derive(Clone, Debug, Default)]
pub struct LoopPlan {
    /// The loop's track: out over one crossover, the straight, back over
    /// the other.
    pub curves: Vec<Bez>,
    pub cost: f64,
    pub loss: Loss,
    pub problem: Option<String>,
    /// The network with it laid, and its stretches there.
    pub net: Net,
    pub segs: Vec<usize>,
}

impl Game {
    /// The end of a railway line within 3 of p (a node with one way, a
    /// railway), nearest first. (Not where the line runs off the map: it
    /// goes on there.)
    pub fn line_end_near(&self, p: P) -> Option<usize> {
        let net = &self.net;
        (0..net.nodes.len())
            .filter(|&n| dist(net.nodes[n].p, p) < 3.0 && !crate::rail::on_edge(self.map.size(), net.nodes[n].p))
            .filter(|&n| {
                let e = net.ends(n);
                e.len() == 1 && net.segs[e[0].seg].way == Way::Rail && !net.raised(e[0].seg)
            })
            .min_by(|&a, &b| dist(net.nodes[a].p, p).total_cmp(&dist(net.nodes[b].p, p)))
    }

    /// The line from its end at node n, as points (each with its distance
    /// from the end), as far as it runs plain: through nodes where it
    /// only goes on, up to a junction, a crossing or the other end. And
    /// the stretches it runs along.
    fn plain_line(&self, n: usize) -> (Vec<(f32, P)>, Vec<usize>) {
        let net = &self.net;
        let (mut pts, mut segs) = (vec![(0.0, net.nodes[n].p)], Vec::new());
        let (mut at, mut d) = (n, 0.0);
        let mut seg = net.ends(n)[0].seg;
        loop {
            let bz = net.bez(seg);
            let fwd = net.segs[seg].a == at;
            let sm = samples(&bz);
            let mut prev = net.nodes[at].p;
            for i in 1..sm.len() {
                let q = sm[if fwd { i } else { sm.len() - 1 - i }].1;
                d += dist(prev, q);
                pts.push((d, q));
                prev = q;
            }
            segs.push(seg);
            at = net.other_node(seg, at);
            let e = net.ends(at);
            if e.len() != 2 || e.iter().any(|x| net.segs[x.seg].way != Way::Rail || net.raised(x.seg)) {
                break;
            }
            seg = e.iter().map(|x| x.seg).find(|&s| s != seg).unwrap_or(seg);
            if segs.contains(&seg) {
                break;
            }
        }
        (pts, segs)
    }

    /// What laying a loop near p would do (see the module).
    pub fn plan_loop(&self, p: P) -> LoopPlan {
        let mut plan = LoopPlan::default();
        let fail = |mut plan: LoopPlan, why: &str| {
            plan.problem = Some(why.to_string());
            plan
        };
        let Some(n) = self.line_end_near(p) else {
            return fail(plan, "Click near the end of a railway line, on the side the loop should go");
        };
        if self.shed_on(self.net.nodes[n].p).is_some() {
            return fail(plan, "An engine shed stands at the end of that line");
        }
        let need = loop_length();
        let (pts, line) = self.plain_line(n);
        let at = |d: f32| -> P {
            let k = pts.iter().position(|q| q.0 >= d).unwrap_or(pts.len() - 1).max(1);
            let (a, b) = (pts[k - 1], pts[k]);
            lerp(a.1, b.1, ((d - a.0) / (b.0 - a.0).max(1e-6)).clamp(0.0, 1.0))
        };
        if pts.last().unwrap().0 < need {
            return fail(plan, &format!("A loop needs {need:.1} units of plain line from the end (no junction or crossing on it)"));
        }
        let e = pts[0].1;
        let dir = norm(sub(at(need), e));
        if pts.iter().take_while(|q| q.0 <= need).any(|q| cross(dir, sub(q.1, e)).abs() > 0.1) {
            return fail(plan, &format!("A loop needs the line's last {need:.1} units straight"));
        }
        let side = if dot(left(dir), sub(p, e)) >= 0.0 { 1.0 } else { -1.0 };
        let off = mul(left(dir), side * LOOP_OFFSET);
        let b = at(LOOP_STUB);
        let a = at(need);
        let b1 = add(add(b, mul(dir, LOOP_CROSS)), off);
        let a1 = add(b1, mul(dir, LOOP_MIDDLE));
        let k = 0.4 * LOOP_CROSS;
        plan.curves = vec![[b, add(b, mul(dir, k)), sub(b1, mul(dir, k)), b1], straight(b1, a1), [a1, add(a1, mul(dir, k)), sub(a, mul(dir, k)), a]];
        for c in &plan.curves {
            if c.iter().any(|&q| !self.map.on_map(q)) {
                return fail(plan, "That runs off the map");
            }
            if !self.owns_line(c) {
                return fail(plan, "The town doesn't own that land (buy it with the Land tool)");
            }
            let h = Way::Rail.half();
            for (t, q) in samples(c) {
                let d = left(norm(tangent(c, t)));
                if [0.0, h, -h].iter().any(|&o| self.map.wet(add(q, mul(d, o)))) {
                    return fail(plan, "A loop can't run over water");
                }
                if [0.0, h, -h].iter().any(|&o| self.service_at(add(q, mul(d, o))).is_some()) {
                    return fail(plan, "A service stands in the way (bulldoze it first)");
                }
                // Clear of every other way (the line it leaves aside).
                if let Some((s, _, _, dd)) = self.net.nearest_on(q, 2.0, |_| true).filter(|x| !line.contains(&x.0))
                    && dd < (h + self.net.segs[s].way.half()) * 0.9
                {
                    return fail(plan, &format!("Too close to a {}", self.net.segs[s].way.name().to_lowercase()));
                }
            }
        }
        let mut net = self.net.clone();
        let year = self.year();
        for c in &plan.curves {
            plan.segs.extend(net.add_way(*c, Way::Rail, (0.0, 0.0), year));
        }
        net.lay_nodes(&self.map, &plan.segs, &self.net);
        if plan.segs.len() < 3 || plan.segs.iter().any(|&s| length(&net.bez(s)) < MIN_SEG) {
            return fail(plan, "There's no room for a loop there");
        }
        if let Some(st) = plan.segs.iter().find_map(|&s| net.too_steep(&self.map, s)) {
            return fail(plan, &st.why);
        }
        let len: f32 = plan.curves.iter().map(length).sum();
        plan.cost = (len as f64 * Way::Rail.cost() * price_index(year)).round();
        plan.loss = self.way_loss(&net, &plan.segs);
        plan.net = net;
        if plan.cost > self.money {
            let c = plan.cost;
            return fail(plan, &format!("Not enough money (${c:.0} needed)"));
        }
        plan
    }

    /// Lay a loop near p: what it cost, or why it can't be laid.
    pub fn build_loop(&mut self, p: P) -> Result<f64, String> {
        let plan = self.plan_loop(p);
        if let Some(why) = plan.problem {
            return Err(why);
        }
        self.net = plan.net;
        self.money -= plan.cost;
        self.settle(&plan.segs);
        self.refresh_plots();
        Ok(plan.cost)
    }
}

impl Game {
    /// The engine shed over the end of a line at p, if any.
    pub fn shed_on(&self, p: P) -> Option<usize> {
        self.sheds.iter().position(|s| dist(s.end, p) < 0.05)
    }

    /// The engine shed standing at p, if any.
    pub fn shed_at(&self, p: P) -> Option<usize> {
        self.sheds.iter().position(|s| s.contains(p))
    }

    /// What building an engine shed near p would do (see the module).
    pub fn plan_shed(&self, p: P) -> ShedPlan {
        let mut plan = ShedPlan::default();
        let fail = |mut plan: ShedPlan, why: &str| {
            plan.problem = Some(why.to_string());
            plan
        };
        let Some(n) = self.line_end_near(p) else {
            return fail(plan, "Click near the end of a railway line");
        };
        let e = self.net.nodes[n].p;
        if self.shed_on(e).is_some() {
            return fail(plan, "There's an engine shed there already");
        }
        let need = SHED_LEN + 0.3;
        let (pts, line) = self.plain_line(n);
        if pts.last().unwrap().0 < need {
            return fail(plan, &format!("An engine shed needs {need:.1} units of plain line from the end (no junction, crossing or loop on it)"));
        }
        let k = pts.iter().position(|q| q.0 >= need).unwrap_or(pts.len() - 1);
        let dir = norm(sub(pts[k].1, e));
        if pts.iter().take(k + 1).any(|q| cross(dir, sub(q.1, e)).abs() > 0.1) {
            return fail(plan, &format!("An engine shed needs the line's last {need:.1} units straight"));
        }
        let shed = Shed { end: e, dir, built: self.year() };
        let o = shed.outline();
        if o.iter().any(|&q| !self.map.on_map(q)) {
            return fail(plan, "That runs off the map");
        }
        // Over the shed's ground, a grid of points.
        let side = left(dir);
        let mut ground = Vec::new();
        for i in 0..=14 {
            let along = -SHED_PAST + (SHED_LEN + SHED_PAST) * i as f32 / 14.0;
            for j in 0..=4 {
                let across = SHED_WIDE * (j as f32 / 4.0 - 0.5);
                ground.push(add(add(e, mul(dir, along)), mul(side, across)));
            }
        }
        for &q in &ground {
            if !self.owns(q) {
                return fail(plan, "The town doesn't own that land (buy it with the Land tool)");
            }
            if self.map.wet(q) {
                return fail(plan, "An engine shed can't stand in water");
            }
            if self.service_at(q).is_some() {
                return fail(plan, "A service stands in the way (bulldoze it first)");
            }
            if self.shed_at(q).is_some() {
                return fail(plan, "Another engine shed stands in the way");
            }
            if let Some(k) = self.plot_at(q).filter(|&k| self.plots[k].building.is_some()) {
                let what = self.plots[k].building.unwrap().kind.name().to_lowercase();
                return fail(plan, &format!("A {what} stands in the way (bulldoze it first)"));
            }
            // Clear of every other way (raised ones pass over).
            if let Some((s, _, _, dd)) = self.net.nearest_on(q, 2.0, |_| true).filter(|x| !line.contains(&x.0) && !self.net.raised(x.0))
                && dd < self.net.segs[s].way.half() * 0.9
            {
                return fail(plan, &format!("A {} runs through there", self.net.segs[s].way.name().to_lowercase()));
            }
        }
        plan.cost = (SHED_COST * price_index(self.year())).round();
        plan.shed = Some(shed);
        if plan.cost > self.money {
            let c = plan.cost;
            return fail(plan, &format!("Not enough money (${c:.0} needed)"));
        }
        plan
    }

    /// Build an engine shed near p: what it cost, or why it can't go up.
    pub fn build_shed(&mut self, p: P) -> Result<f64, String> {
        let plan = self.plan_shed(p);
        if let Some(why) = plan.problem {
            return Err(why);
        }
        self.sheds.push(plan.shed.unwrap());
        self.money -= plan.cost;
        self.refresh_plots();
        Ok(plan.cost)
    }

    /// What pulling down shed k gives back: a quarter of its price.
    pub fn shed_salvage(&self, k: usize) -> f64 {
        0.25 * SHED_COST * price_index(self.sheds[k].built)
    }

    /// Engine sheds whose line has gone from under them come down.
    pub fn prune_sheds(&mut self) {
        let ends: Vec<P> = (0..self.net.nodes.len())
            .filter(|&n| {
                let e = self.net.ends(n);
                e.len() == 1 && self.net.segs[e[0].seg].way == Way::Rail
            })
            .map(|n| self.net.nodes[n].p)
            .collect();
        self.sheds.retain(|s| ends.iter().any(|&q| dist(q, s.end) < 0.05));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> Game {
        let mut g = Game::open(9);
        g.map.water = Default::default();
        g.map.ground = crate::ground::Ground::flat(g.map.size());
        g.map.ground.height.v.iter_mut().for_each(|h| *h = crate::water::SHORE);
        g.net = Default::default();
        g.plots.clear();
        g.services.clear();
        g.money = 1e6;
        g
    }

    #[test]
    fn a_loop_lays_beside_the_end_of_a_line() {
        let mut g = flat();
        assert!(g.build_way(&straight([38.0, 40.0], [62.0, 40.0]), Way::Rail, false).problem.is_none());
        // Not away from the end, and not along too short a line.
        assert!(g.plan_loop([50.0, 41.0]).problem.unwrap().contains("end of a railway"));
        let mut short = flat();
        short.build_way(&straight([40.0, 40.0], [48.0, 40.0]), Way::Rail, false);
        assert!(short.plan_loop([48.0, 41.0]).problem.unwrap().contains("plain line"));
        // Beside the east end, on the side clicked (north).
        let money = g.money;
        let cost = g.build_loop([61.0, 41.0]).unwrap();
        assert!(cost > 0.0 && (g.money - (money - cost)).abs() < 1e-6);
        assert_eq!(g.net.segs.len(), 6, "the line split at both switches, and three of loop");
        let end = g.net.nodes.iter().position(|n| dist(n.p, [62.0, 40.0]) < 1e-3).unwrap();
        let e = g.net.ends(end);
        assert_eq!(e.len(), 1);
        assert!((length(&g.net.bez(e[0].seg)) - LOOP_STUB).abs() < 0.02, "room for the engine past the switch");
        let switches: Vec<usize> = (0..g.net.nodes.len()).filter(|&n| g.net.ends(n).len() == 3).collect();
        assert_eq!(switches.len(), 2);
        let mid = [62.0 - LOOP_STUB - LOOP_CROSS - 0.5 * LOOP_MIDDLE, 40.0 + LOOP_OFFSET];
        assert!(g.net.nearest_on(mid, 0.05, |s| s.way == Way::Rail).is_some(), "the loop to the north");
        // A second loop there: the line is no longer plain.
        assert!(g.plan_loop([61.0, 39.0]).problem.is_some());
    }

    #[test]
    fn a_loop_needs_a_straight_end() {
        let mut g = flat();
        let bend = [[38.0, 40.0], [50.0, 40.0], [58.0, 44.0], [62.0, 50.0]];
        assert!(g.build_way(&bend, Way::Rail, false).problem.is_none(), "{:?}", g.build_way(&bend, Way::Rail, false).problem);
        assert!(g.plan_loop([62.0, 49.0]).problem.unwrap().contains("straight"));
    }

    #[test]
    fn an_engine_shed_stands_over_the_end_of_a_line() {
        // Kyle: "oh I meant garages for trains".
        let mut g = flat();
        assert!(g.build_way(&straight([38.0, 40.0], [62.0, 40.0]), Way::Rail, false).problem.is_none());
        let rails = g.net.segs.len();
        assert!(g.plan_shed([50.0, 40.0]).problem.unwrap().contains("end of a railway"));
        let money = g.money;
        let cost = g.build_shed([61.0, 40.2]).unwrap();
        assert!(cost > 0.0 && (g.money - (money - cost)).abs() < 1e-6);
        let s = g.sheds[0];
        assert!(dist(s.end, [62.0, 40.0]) < 1e-3 && dist(s.dir, [-1.0, 0.0]) < 1e-3, "{s:?}");
        assert!(dist(s.door(), [62.0 - SHED_LEN, 40.0]) < 1e-3);
        assert!(g.shed_at([61.0, 40.3]).is_some() && g.shed_at([61.0, 40.5]).is_none() && g.shed_at([58.0, 40.0]).is_none());
        // No second one there, nor a loop; the line's other end takes one.
        assert!(g.plan_shed([61.0, 40.0]).problem.unwrap().contains("already"));
        assert!(g.plan_loop([61.0, 41.0]).problem.unwrap().contains("engine shed"));
        assert!(g.plan_shed([39.0, 40.0]).problem.is_none());
        // A road can't run through it.
        let road = g.build_way(&straight([60.5, 36.0], [60.5, 44.0]), Way::Street, false);
        assert!(road.problem.as_deref().is_some_and(|w| w.contains("engine shed")), "{:?}", road.problem);
        // Bulldozed, a quarter back, and the line stays.
        let m = g.money;
        assert_eq!(g.bulldoze_preview([60.0, 40.0]).map(|x| x.0), Some("the engine shed".to_string()));
        g.bulldoze_at([60.0, 40.0]);
        assert!(g.sheds.is_empty() && (g.money - m - 0.25 * cost).abs() < 1.0);
        assert_eq!(g.net.segs.len(), rails);
        // Built again, then the line taken from under it: it comes down.
        g.build_shed([61.0, 40.0]).unwrap();
        g.bulldoze_at([45.0, 40.0]);
        assert!(g.net.segs.is_empty() && g.sheds.is_empty());
        // A short line has no room for one.
        let mut short = flat();
        short.build_way(&straight([40.0, 40.0], [42.5, 40.0]), Way::Rail, false);
        assert!(short.plan_shed([42.0, 40.0]).problem.unwrap().contains("plain line"));
    }

    #[test]
    fn no_loop_where_the_line_runs_off_the_map() {
        // The railway goes on past the map's edge: it doesn't end there.
        let mut g = flat();
        let w = g.map.size()[0];
        assert!(g.build_way(&straight([w - 20.0, 40.0], [w, 40.0]), Way::Rail, false).problem.is_none());
        assert!(g.plan_loop([w - 1.0, 41.0]).problem.unwrap().contains("end of a railway"));
        assert!(g.plan_loop([w - 19.0, 41.0]).problem.is_none(), "its other end, in the map, takes one");
    }
}
