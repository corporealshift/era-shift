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

use crate::game::Game;
use crate::geom::*;
use crate::net::{price_index, Net, Way, MIN_SEG};
use crate::preview::Loss;

/// From the end of the line to the first switch: room for the engine.
pub const LOOP_STUB: f32 = 0.6;
/// Each crossover, along the line.
pub const LOOP_CROSS: f32 = 4.5;
/// The straight between them.
pub const LOOP_MIDDLE: f32 = 0.5;
/// The loop's track beside the line's, centre to centre.
pub const LOOP_OFFSET: f32 = 0.6;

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
            .filter(|&n| dist(net.nodes[n].p, p) < 3.0 && !crate::rail::on_edge(net.nodes[n].p))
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
            if c.iter().any(|q| q[0] < 0.0 || q[1] < 0.0 || q[0] > crate::SIZE[0] || q[1] > crate::SIZE[1]) {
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
        if plan.segs.len() < 3 || plan.segs.iter().any(|&s| length(&net.bez(s)) < MIN_SEG) {
            return fail(plan, "There's no room for a loop there");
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

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> Game {
        let mut g = Game::open(9);
        g.map.water = Default::default();
        g.map.ground = crate::ground::Ground::flat(crate::SIZE);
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
    fn no_loop_where_the_line_runs_off_the_map() {
        // The railway goes on past the map's edge: it doesn't end there.
        let mut g = flat();
        let w = crate::SIZE[0];
        assert!(g.build_way(&straight([w - 20.0, 40.0], [w, 40.0]), Way::Rail, false).problem.is_none());
        assert!(g.plan_loop([w - 1.0, 41.0]).problem.unwrap().contains("end of a railway"));
        assert!(g.plan_loop([w - 19.0, 41.0]).problem.is_none(), "its other end, in the map, takes one");
    }
}
