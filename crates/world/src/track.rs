//! Laying track as a railway is laid (Kyle: "junctions are bad, they
//! behave too much like roads"): a line leaves another, or joins it, only
//! along it, at a switch, and bends away from there no tighter than a
//! railway may; a line laid on from the end of another runs on from it.
//! Where two lines cross at grade (a diamond) trains go straight over; at
//! a switch they take either way on, but never a corner.
//!
//! A line is double track (Kyle picked it over trains waiting for each
//! other on one): trains keep to the right-hand track, so they never meet
//! head on. At the end of a line the two come together into one, so a
//! train standing at the end goes back out on the other.

use crate::geom::*;
use crate::net::{End, Net, Seg, Way, EPS};

/// At a switch or a crossing (three or more tracks at a node), a train
/// goes on only along a track leaving within this of straight ahead (the
/// cosine: 10 degrees). A switch's two ways both leave along the line.
pub const SWITCH_DOT: f32 = 0.985;
/// Where just two pieces of track meet, the sharpest kink a train runs
/// through (the map's railway is laid in straight pieces).
pub const KINK_DOT: f32 = 0.7;
/// The longest a new line may run beside the one it leaves before they
/// are clear of each other (a switch's gentle bend away).
pub const SWITCH_MAX: f32 = 16.0;

/// A line's two tracks, centre to centre.
pub const GAP: f32 = 0.44;
/// The end of a line: the last `STUB` of it one track (room for a train
/// to stand), the two coming together over `MERGE` before that.
pub const STUB: f32 = 2.8;
pub const MERGE: f32 = 2.0;

/// How far either track is from the line's middle at distance x from
/// the end of the line (infinite where there is none): none on the stub,
/// coming apart smoothly to half the gap.
pub fn half_gap(x: f32) -> f32 {
    let u = ((x - STUB) / MERGE).clamp(0.0, 1.0);
    0.5 * GAP * u * u * (3.0 - 2.0 * u)
}

/// Whether node n is the end of a line: one track there (not where it
/// runs off the map: it goes on there).
pub fn line_end(net: &Net, size: P, n: usize) -> bool {
    rail_ends(net, n).len() == 1 && !crate::rail::on_edge(size, net.nodes[n].p)
}

/// For each segment, and each end of it (a, then b): how far along the
/// plain line (on through nodes where just two pieces of track meet) the
/// end of the line is that way, and how long that plain line is from it;
/// infinite where it doesn't end that way (and for roads).
pub fn line_ends(net: &Net, size: P) -> Vec<[(f32, f32); 2]> {
    let none = (f32::INFINITY, f32::INFINITY);
    let mut at: Vec<Vec<End>> = vec![Vec::new(); net.nodes.len()];
    let mut len = vec![0.0f32; net.segs.len()];
    for (s, g) in net.segs.iter().enumerate() {
        if g.way == Way::Rail {
            at[g.a].push(End { seg: s, at_a: true });
            at[g.b].push(End { seg: s, at_a: false });
            len[s] = length(&net.bez(s));
        }
    }
    let end_here = |n: usize| at[n].len() == 1 && !crate::rail::on_edge(size, net.nodes[n].p);
    // Out from node `n` along the plain line, away from segment `from`:
    // the length to where it stops, and whether it's the end of a line.
    let walk = |mut n: usize, mut from: usize| -> (f32, bool) {
        let mut d = 0.0;
        for _ in 0..256 {
            if at[n].len() != 2 {
                return (d, end_here(n));
            }
            let Some(e) = at[n].iter().find(|e| e.seg != from) else { return (d, false) };
            d += len[e.seg];
            from = e.seg;
            n = net.other(*e);
        }
        (d, false)
    };
    (0..net.segs.len())
        .map(|s| {
            let g = net.segs[s];
            if g.way != Way::Rail {
                return [none, none];
            }
            let (da, ea) = walk(g.a, s);
            let (db, eb) = walk(g.b, s);
            let run = da + len[s] + db;
            [if ea { (da, run) } else { none }, if eb { (db, run) } else { none }]
        })
        .collect()
}

/// Half the gap between a segment's two tracks at distance `along` from
/// its a end (of `l`), given its `line_ends`. A plain line too short for
/// the stub and the coming together has them both, shortened to fit.
pub fn half_gap_on(ends: &[(f32, f32); 2], l: f32, along: f32) -> f32 {
    let full = STUB + MERGE;
    let at = |(d, run): (f32, f32), x: f32| if run < full { (d + x) * full / run.max(1e-3) } else { d + x };
    half_gap(at(ends[0], along).min(at(ends[1], l - along)))
}

fn rail(s: &Seg) -> bool {
    s.way == Way::Rail
}

/// The railway's ends at node n.
fn rail_ends(net: &Net, n: usize) -> Vec<End> {
    net.ends(n).into_iter().filter(|e| net.segs[e.seg].way == Way::Rail).collect()
}

/// Where p is on the railway, the way along the line a track laid from
/// there leaves, toward `toward`: on from the end of a line; elsewhere
/// whichever way along the line turns least toward it. None off the
/// railway.
pub fn heading_at(net: &Net, p: P, toward: P) -> Option<P> {
    let want = norm(sub(toward, p));
    if let Some(n) = net.nearest_node(p, EPS, rail) {
        let ends = rail_ends(net, n);
        if ends.len() == 1 {
            return Some(mul(net.dir_from(ends[0]), -1.0));
        }
        return ends.iter().flat_map(|&e| [net.dir_from(e), mul(net.dir_from(e), -1.0)]).max_by(|a, b| dot(*a, want).total_cmp(&dot(*b, want)));
    }
    let (s, t, _, _) = net.nearest_on(p, EPS, rail)?;
    let d = norm(tangent(&net.bez(s), t));
    Some(if dot(d, want) >= 0.0 { d } else { mul(d, -1.0) })
}

/// A circular arc from a, leaving along `da`, to e (as a cubic): the
/// gentlest bend that gets there.
pub fn arc(a: P, da: P, e: P) -> Bez {
    let c = sub(e, a);
    let l = len(c);
    if l < 1e-4 {
        return straight(a, e);
    }
    let (fwd, side) = (dot(da, c), cross(da, c));
    if side.abs() < 1e-4 * l && fwd > 0.0 {
        return straight(a, e);
    }
    // The chord stands at half the arc's angle from the way it leaves.
    let phi = side.abs().atan2(fwd);
    if phi > std::f32::consts::FRAC_PI_2 {
        // More than half a turn: no gentle way there (the bend is refused).
        return bent(a, add(a, mul(da, l * 0.5)), e);
    }
    let r = l / (2.0 * phi.sin());
    let h = 4.0 / 3.0 * (phi / 2.0).tan() * r;
    let cn = mul(c, 1.0 / l);
    let de = sub(mul(cn, 2.0 * dot(da, cn)), da);
    [a, add(a, mul(da, h)), sub(e, mul(de, h)), e]
}

/// A curve from a leaving along `da` to e arriving along `de`: through
/// where the two lines meet, or an S where they run side by side.
fn join(a: P, da: P, e: P, de: P) -> Bez {
    let c = sub(e, a);
    let det = cross(da, de);
    if det.abs() > 0.05 {
        let (s, t) = (cross(c, de) / det, cross(da, c) / det);
        if s > 0.05 && t > 0.05 {
            return bent(a, add(a, mul(da, s)), e);
        }
    }
    let h = len(c) * 0.4;
    [a, add(a, mul(da, h)), sub(e, mul(de, h)), e]
}

fn len(p: P) -> f32 {
    dot(p, p).sqrt()
}

/// The track the rail tool lays through the points clicked (start, a
/// bend if one was set, end): from a point on the railway it leaves
/// along the line, and to one it arrives along it (on into a line's end,
/// or at a switch); elsewhere as a road would go.
pub fn lay_curve(net: &Net, pts: &[P]) -> Bez {
    let (a, e) = (pts[0], pts[pts.len() - 1]);
    let via = (pts.len() >= 3).then(|| pts[1]);
    let da = heading_at(net, a, via.unwrap_or(e));
    let de = heading_at(net, e, via.unwrap_or(a)).map(|d| mul(d, -1.0));
    let towards = |from: P, d: P, v: P| add(from, mul(d, dot(sub(v, from), d).max(0.05)));
    match (da, de) {
        (None, None) => via.map_or(straight(a, e), |v| bent(a, v, e)),
        (Some(da), None) => match via {
            Some(v) => bent(a, towards(a, da, v), e),
            None => arc(a, da, e),
        },
        (None, Some(de)) => match via {
            Some(v) => bent(a, towards(e, mul(de, -1.0), v), e),
            None => {
                let r = arc(e, mul(de, -1.0), a);
                [r[3], r[2], r[1], r[0]]
            }
        },
        (Some(da), Some(de)) => join(a, da, e, de),
    }
}

/// Whether an end of track at p heading `d` (either way) meets the
/// railway there as a railway may: along it (at a switch, or on from a
/// line's end). True where p is not on the railway.
pub fn joins_along(net: &Net, p: P, d: P) -> bool {
    if let Some(n) = net.nearest_node(p, EPS, rail) {
        return rail_ends(net, n).iter().any(|&e| dot(net.dir_from(e), d).abs() >= SWITCH_DOT);
    }
    match net.nearest_on(p, EPS, rail) {
        Some((s, t, _, _)) => dot(norm(tangent(&net.bez(s), t)), d).abs() >= SWITCH_DOT,
        None => true,
    }
}

/// How far from each end of a railway along `b` it runs beside the line
/// it leaves (or joins) at a switch there, before the two are `clear`
/// apart: the checks for laying a way along or close beside another pass
/// over it. (0 at an end that is no switch, or that never parts.)
pub fn switch_reach(net: &Net, b: &Bez, clear: f32) -> (f32, f32) {
    let sm = samples(b);
    let mut cum = vec![0.0f32; sm.len()];
    for k in 1..sm.len() {
        cum[k] = cum[k - 1] + dist(sm[k - 1].1, sm[k].1);
    }
    let total = cum[cum.len() - 1];
    let reach = |at_a: bool| -> f32 {
        let (p, d) = if at_a { (b[0], norm(tangent(b, 0.0))) } else { (b[3], norm(tangent(b, 1.0))) };
        if net.nearest_on(p, EPS, rail).is_none() || !joins_along(net, p, d) {
            return 0.0;
        }
        let order: Vec<usize> = if at_a { (0..sm.len()).collect() } else { (0..sm.len()).rev().collect() };
        for k in order {
            let gone = if at_a { cum[k] } else { total - cum[k] };
            if gone > SWITCH_MAX {
                break;
            }
            let near = net.nearest_on(sm[k].1, clear, rail).is_some();
            if !near && gone > 0.0 {
                return gone;
            }
        }
        0.0
    };
    (reach(true), reach(false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use crate::net::Turn;

    /// Flat dry ground with one straight line across it.
    fn line() -> (Game, P, P) {
        let mut g = Game::flat(3, [120.0, 120.0]);
        g.year_set(1930);
        g.money = 1e9;
        let (a, b) = ([10.0, 60.0], [100.0, 60.0]);
        assert_eq!(g.build_way(&straight(a, b), Way::Rail, false).problem, None);
        (g, a, b)
    }

    fn lay(g: &mut Game, pts: &[P]) -> Option<String> {
        let b = lay_curve(&g.net, pts);
        g.build_way(&b, Way::Rail, false).problem
    }

    /// The ways on from arriving at node n along segment s.
    fn on_from(g: &Game, n: usize, heading: P) -> Vec<P> {
        let e = rail_ends(&g.net, n).into_iter().find(|&e| dot(g.net.dir_from(e), heading) < -0.9).expect("a way in heading so");
        g.net.links_from(e).iter().filter(|l| l.turn != Turn::Back).map(|l| g.net.dir_from(l.to)).collect()
    }

    #[test]
    fn a_branch_leaves_the_line_at_a_switch_and_trains_take_it_only_ahead() {
        // Kyle: "junctions are bad, they behave too much like roads". A
        // branch laid from the middle of the line used to leave square,
        // as a side street (one leaving along it was refused as running
        // along the line); trains could not take it, and those coming up
        // it turned back at the main line.
        let (mut g, _, _) = line();
        let (s, e) = ([40.0, 60.0], [60.0, 70.0]);
        assert_eq!(lay(&mut g, &[s, e]), None);
        let n = g.net.nearest_node(s, EPS, rail).expect("a switch where it leaves");
        let ends = rail_ends(&g.net, n);
        assert_eq!(ends.len(), 3);
        // It leaves along the line, toward where it goes.
        let out: Vec<P> = ends.iter().map(|&e| g.net.dir_from(e)).collect();
        assert_eq!(out.iter().filter(|d| d[0] > 0.999).count(), 2, "both ways on leave along the line: {out:?}");
        // Running toward it (east), a train takes either way on; running
        // back off the branch, only the line west; from the east, only
        // on west (it can't turn back up the branch).
        assert_eq!(on_from(&g, n, [1.0, 0.0]).len(), 2);
        assert_eq!(on_from(&g, n, [-1.0, 0.0]).len(), 1);
        assert!(on_from(&g, n, [-1.0, 0.0])[0][0] < -0.999);
        // The branch bends no tighter than a railway may, and gets where
        // it was going.
        let b = (0..g.net.segs.len()).find(|&k| ends.iter().any(|e| e.seg == k) && g.net.nodes[g.net.other_node(k, n)].p[1] > 61.0).unwrap();
        assert!(dist(g.net.nodes[g.net.other_node(b, n)].p, e) < EPS);
        // A square join is refused: a railway meets another only along it.
        let q = lay_curve(&g.net, &[[80.0, 60.0], [80.0, 70.0]]);
        assert!(dot(norm(tangent(&q, 0.0)), [1.0, 0.0]).abs() > 0.999, "the tool lays it along the line");
        let square = straight([80.0, 70.0], [80.0, 60.0]);
        assert!(g.build_way(&square, Way::Rail, false).problem.is_some(), "a square join");
    }

    #[test]
    fn a_track_laid_on_from_the_end_of_a_line_runs_on_from_it() {
        let (mut g, _, b) = line();
        let f = [b[0] + 4.0, 75.0];
        let c = lay_curve(&g.net, &[b, f]);
        // On from the east end: east first, then round to the north.
        assert!(dot(norm(tangent(&c, 0.0)), [1.0, 0.0]) > 0.999);
        assert_eq!(lay(&mut g, &[b, f]), None);
        let n = g.net.nearest_node(b, EPS, rail).unwrap();
        assert_eq!(on_from(&g, n, [1.0, 0.0]).len(), 1, "on round the bend");
    }

    #[test]
    fn trains_go_straight_over_a_crossing() {
        let (mut g, _, _) = line();
        // Across at 30 degrees: no switch, a diamond.
        let d = [0.866, 0.5];
        let c = [60.0, 60.0];
        assert_eq!(g.build_way(&straight(sub(c, mul(d, 15.0)), add(c, mul(d, 15.0))), Way::Rail, false).problem, None);
        let n = g.net.nearest_node(c, 0.2, rail).unwrap();
        assert_eq!(rail_ends(&g.net, n).len(), 4);
        for h in [[1.0, 0.0], d, [-1.0, 0.0], mul(d, -1.0)] {
            let on = on_from(&g, n, h);
            assert_eq!(on.len(), 1, "straight over only, heading {h:?}: {on:?}");
            assert!(dot(on[0], h) > 0.999);
        }
    }

    #[test]
    fn a_crossover_joins_two_lines_side_by_side() {
        let (mut g, _, _) = line();
        assert_eq!(g.build_way(&straight([10.0, 62.0], [110.0, 62.0]), Way::Rail, false).problem, None);
        // From the south line to the north one, leaving and arriving along them.
        assert_eq!(lay(&mut g, &[[40.0, 60.0], [52.0, 62.0]]), None);
        let a = g.net.nearest_node([40.0, 60.0], EPS, rail).unwrap();
        let b = g.net.nearest_node([52.0, 62.0], EPS, rail).unwrap();
        assert_eq!(on_from(&g, a, [1.0, 0.0]).len(), 2);
        assert_eq!(on_from(&g, b, [1.0, 0.0]).len(), 1, "joining the north line, on east");
    }
}
