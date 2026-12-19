//! Drawing the free world's roads and railways from the network: each
//! segment a band along its curve at its profile's height (surfaced by
//! its type and the year it was built), junctions with rounded kerbs,
//! track on ballast, and bridges and decks on piers. Worn streets show it
//! (`wear`, a layer of its own): faded, rutted, potholed and patched.

use std::collections::{BTreeMap, HashMap};

use crate::chunks::{land_of, ChunkId};
use crate::freetown::Eat;
use crate::freeworld::draw_y;
use crate::mesh::{darken, mat, mix, with, Mesh, Rgba, V3};
use crate::terrain::{hash01, ASPHALT, BALLAST, BOARDWALK, COBBLE, DIRT, MACADAM, RUT, SETTS, SIDEWALK, STEEL, TIE};
use era_world::game::Game;
use era_world::geom::*;
use era_world::kerb::{KerbNode, Style};
use era_world::net::{closest_on, Bed, Junction, Net, Sample, Way};
use era_world::par;

const ROAD_Y: f32 = 0.006;
/// How far ways' edges and kerbs reach down into the ground (which is
/// drawn a little under them where they bend up, and falls away beside
/// them on banks), so no sliver shows under them.
const SKIRT: f32 = 0.12;
const TRAM_RAIL: Rgba = [0.30, 0.30, 0.33, 1.0];
const MANHOLE: Rgba = [0.22, 0.21, 0.2, 1.0];
const LEVEE: Rgba = [0.42, 0.5, 0.28, 1.0];
const MARK_Y: f32 = 0.0085;
const LINE: Rgba = with([0.92, 0.90, 0.84, 1.0], mat::ROADMARK);
const DASH: Rgba = with([0.95, 0.85, 0.35, 1.0], mat::ROADMARK);
const VERGE: Rgba = with([0.40, 0.55, 0.28, 1.0], mat::GRASS);
const BARRIER: Rgba = with([0.72, 0.71, 0.68, 1.0], mat::CONCRETE);
const TIMBER: Rgba = with([0.45, 0.34, 0.24, 1.0], mat::PLANKS);
const IRON: Rgba = with([0.30, 0.32, 0.34, 1.0], mat::METAL);
const CONCRETE: Rgba = with([0.66, 0.65, 0.62, 1.0], mat::CONCRETE);

/// How a way is surfaced.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    Dirt,
    Setts,
    Macadam,
    Asphalt,
}

/// What a segment is laid with now (built with, or paved since).
pub fn seg_surface(g: &era_world::net::Seg) -> Surface {
    match g.surface() {
        0 => Surface::Dirt,
        1 if g.way == Way::Lane || (g.paved == 0 && g.built >= 1915) => Surface::Macadam,
        1 => Surface::Setts,
        _ => Surface::Asphalt,
    }
}

fn road_colour(s: Surface, k: usize) -> Rgba {
    match s {
        Surface::Dirt => mix(DIRT, [0.50, 0.44, 0.30, 1.0], hash01(k, 5) * 0.4),
        Surface::Setts => SETTS,
        Surface::Macadam => mix(MACADAM, COBBLE, 0.2),
        Surface::Asphalt => ASPHALT,
    }
}

fn at(p: P, y: f32) -> V3 {
    [p[0], y, p[1]]
}

fn off(p: P, d: P, o: f32) -> P {
    add(p, mul(left(d), o))
}

/// A cross-section of a way: centre, direction, drawn height of its bed.
#[derive(Clone, Copy)]
pub(crate) struct Sec {
    pub(crate) p: P,
    pub(crate) d: P,
    pub(crate) y: f32,
    pub(crate) bed: Bed,
    pub(crate) ground: f32,
}

/// A strip between offsets o0 and o1, `dy` above the bed.
fn strip(m: &mut Mesh, a: Sec, b: Sec, o0: f32, o1: f32, dy: f32, col: Rgba) {
    strip2(m, a, b, (o0, o1), (o0, o1), dy, col);
}

/// A strip whose offsets change from one section to the next.
fn strip2(m: &mut Mesh, a: Sec, b: Sec, (a0, a1): (f32, f32), (b0, b1): (f32, f32), dy: f32, col: Rgba) {
    let (p0, p1, p2, p3) = (off(a.p, a.d, a0), off(a.p, a.d, a1), off(b.p, b.d, b1), off(b.p, b.d, b0));
    let (ya, yb) = (a.y + dy, b.y + dy);
    m.quad_out(at(p0, ya), at(p1, ya), at(p2, yb), at(p3, yb), col, [p0[0], ya.min(yb) - 1.0, p0[1]]);
}

/// How far from its end a street's sidewalk tapers away into a road that
/// has none.
const TAPER: f32 = 0.8;

/// The ends of streets that meet a road without sidewalks end to end (a
/// street running on into a country lane): (segment, at its a end) to the
/// other road's half-width, which the street narrows to there.
fn taper_ends(net: &Net, js: &[Junction]) -> HashMap<(usize, bool), f32> {
    let mut out = HashMap::new();
    for j in js.iter().filter(|j| j.mouths.len() == 2) {
        let (p, q) = (&j.mouths[0], &j.mouths[1]);
        if p.way == Way::Rail || q.way == Way::Rail {
            continue;
        }
        for (a, b) in [(p, q), (q, p)] {
            if a.way.sidewalk() > 0.0 && b.way.sidewalk() == 0.0 && net.segs[a.end.seg].way == a.way {
                out.insert((a.end.seg, a.end.at_a), b.half());
            }
        }
    }
    out
}

/// A street's kerb line and outer edge at each section (`hin`, `half`),
/// narrowing over its last `TAPER` toward each end in `ends` (the a end,
/// the b end) to that road's half-width.
fn shape(secs: &[Sec], hin: f32, half: f32, ends: (Option<f32>, Option<f32>)) -> Vec<(f32, f32)> {
    let mut cum = vec![0.0f32; secs.len()];
    for k in 1..secs.len() {
        cum[k] = cum[k - 1] + dist(secs[k - 1].p, secs[k].p);
    }
    let total = cum.last().copied().unwrap_or(0.0);
    cum.iter()
        .map(|&d| {
            let (mut hi, mut ha) = (hin, half);
            for (target, from_end) in [(ends.0, d), (ends.1, total - d)] {
                if let Some(t) = target {
                    let u = 1.0 - (from_end / TAPER.min(total * 0.45)).clamp(0.0, 1.0);
                    let u = u * u * (3.0 - 2.0 * u);
                    let (hi_end, ha_end) = (t.min(hin), t.max(t.min(hin)));
                    hi = hi.min(hin + (hi_end - hin) * u);
                    ha = ha.min(half + (ha_end - half) * u);
                }
            }
            (hi, ha)
        })
        .collect()
}

/// A vertical face at offset o from dy0 to dy1 above the bed, facing
/// `toward` (+1 left of the way, -1 right).
fn face(m: &mut Mesh, a: Sec, b: Sec, o: f32, dy0: f32, dy1: f32, col: Rgba, toward: f32) {
    face2(m, a, b, (o, o), dy0, dy1, col, toward);
}

/// A face whose offset changes from one section to the next.
#[allow(clippy::too_many_arguments)]
fn face2(m: &mut Mesh, a: Sec, b: Sec, (oa, ob): (f32, f32), dy0: f32, dy1: f32, col: Rgba, toward: f32) {
    let (p0, p1) = (off(a.p, a.d, oa), off(b.p, b.d, ob));
    let o = 0.5 * (oa + ob);
    let inside = off(lerp(a.p, b.p, 0.5), lerp(a.d, b.d, 0.5), o - toward * 0.5);
    let ym = 0.5 * (a.y + b.y) + 0.5 * (dy0 + dy1);
    m.quad_out(at(p0, a.y + dy0), at(p1, b.y + dy0), at(p1, b.y + dy1), at(p0, a.y + dy1), darken(col, 0.85), at(inside, ym));
}

/// Interpolate a profile at parameter t.
fn prof_at(pr: &[Sample], t: f32) -> (f32, f32, Bed) {
    let k = pr.partition_point(|q| q.t < t);
    if k == 0 {
        return (pr[0].y, pr[0].ground, pr[0].bed);
    }
    if k >= pr.len() {
        let q = pr[pr.len() - 1];
        return (q.y, q.ground, q.bed);
    }
    let (a, b) = (pr[k - 1], pr[k]);
    let f = if b.t > a.t { (t - a.t) / (b.t - a.t) } else { 0.0 };
    let bed = if a.bed == Bed::Ground { b.bed } else { a.bed };
    (a.y + (b.y - a.y) * f, a.ground + (b.ground - a.ground) * f, bed)
}

/// Every way in the game.
pub fn ways(g: &Game) -> Mesh {
    let mut m = Mesh::new();
    let w = WayBlocks::new(g);
    for b in &w.blocks {
        m.append(&w.mesh(g, b), 0.0, [0.0; 3]);
    }
    m
}

/// The ways (and the crossings where they meet) whose middles lie in a
/// block of the map (`crate::chunks::land_of`), drawn as one mesh; or
/// (`at` None) the levees and retaining walls.
pub struct WayBlock {
    pub at: Option<ChunkId>,
    /// Changes when what's drawn does.
    pub key: u64,
    /// Whether anything in it stands up enough to cast a shadow: bridges,
    /// decks, meters, walls.
    pub casts: bool,
    segs: Vec<usize>,
    nodes: Vec<usize>,
    /// The meeting places at `nodes` with mouths to draw (`WayBlocks::js`).
    js: Vec<usize>,
}

/// The ways by blocks, and what's worked out of the whole net to draw any
/// of them (good for as long as `key` is the same).
pub struct WayBlocks {
    pub blocks: Vec<WayBlock>,
    js: Vec<Junction>,
    spans: Vec<(f32, f32)>,
    profiles: Vec<Vec<Sample>>,
    tapers: HashMap<(usize, bool), f32>,
    kerb_nodes: Option<Vec<KerbNode>>,
    /// Each railway's ends of the line (`track::line_ends`), which leave a
    /// switch as its branch, the rail switches (turnouts) and rail-rail
    /// diamond crossings.
    line_ends: Vec<[(f32, f32); 2]>,
    branch: Vec<bool>,
    switches: Vec<SwitchInfo>,
    diamonds: Vec<DiamondInfo>,
}

/// A railway turnout (switch) at `node` where `branch_seg` diverges from
/// `main_seg` along `dir`, bending toward `side` (+1 left of `dir`, -1 right).
#[derive(Clone, Copy)]
struct SwitchInfo {
    node: usize,
    main_seg: usize,
    main_at_a: bool,
    branch_seg: usize,
    branch_at_a: bool,
    dir: P,
    side: f32,
    hg: f32,
}

/// A 4-way rail-rail diamond crossing where two lines cross at grade at `node`.
#[derive(Clone, Copy)]
struct DiamondInfo {
    node: usize,
    p: P,
    dir_a: P,
    dir_b: P,
    hg_a: f32,
    hg_b: f32,
}

impl WayBlocks {
    pub fn new(g: &Game) -> WayBlocks {
        use std::hash::{Hash, Hasher};
        let net = &g.net;
        let (js, spans) = if net.segs.is_empty() { Default::default() } else { drawn_spans(net) };
        let profiles: Vec<Vec<Sample>> = par::map(net.segs.len(), 32, |s| net.profile(&g.map, s));
        let tapers = taper_ends(net, &js);
        let kerb_nodes = net.segs.iter().any(|x| x.kerb.on()).then(|| net.kerb_nodes());
        let line_ends = era_world::track::line_ends(net, g.map.size());
        let (branch, switches, diamonds) = find_rail_junctions(net, &line_ends);
        // Each way as it lies, and each node with the ways that meet there.
        // A way's drawn by those at its two ends. (Which number it has
        // matters to dirt alone: no two dirt roads are quite one colour.)
        let dirt = |s: usize| seg_surface(&net.segs[s]) == Surface::Dirt;
        let one: Vec<u64> = par::map(net.segs.len(), 64, |s| {
            let x = &net.segs[s];
            let mut h = Eat::new(if dirt(s) { 1 + s as u64 } else { 0 });
            (x.way as u8, x.built, x.tram, x.bus, x.sewer, x.paved, x.bridge as u8, x.tunnel).hash(&mut h);
            (x.kerb.style as u8, x.kerb.left, x.kerb.right, x.kerb.meters).hash(&mut h);
            net.bez(s).iter().for_each(|&q| h.at(q));
            h.at([spans[s].0, spans[s].1]);
            for at_a in [true, false] {
                tapers.get(&(s, at_a)).map(|t| t.to_bits()).hash(&mut h);
            }
            for q in &profiles[s] {
                (q.t.to_bits(), q.y.to_bits(), q.ground.to_bits(), q.bed as u8).hash(&mut h);
            }
            // Its walls, and the land's height beyond them.
            if !net.raised(s) {
                let pr = &profiles[s];
                let hw = x.way.half() + era_world::game::VERGE;
                let drawn = g.map.ground.drawn();
                for (k, w) in era_world::game::walls(&g.map, net, s, pr, hw).iter().enumerate() {
                    if w[0] || w[1] {
                        let d = norm(sub(pr[(k + 1).min(pr.len() - 1)].p, pr[k.saturating_sub(1)].p));
                        (k, w[0], w[1], drawn.sample(off(pr[k].p, d, hw + 0.03)).to_bits(), drawn.sample(off(pr[k].p, d, -hw - 0.03)).to_bits()).hash(&mut h);
                    }
                }
            }
            h.finish()
        });
        let mut meet: Vec<Vec<usize>> = vec![Vec::new(); net.nodes.len()];
        for (s, x) in net.segs.iter().enumerate() {
            meet[x.a].push(s);
            meet[x.b].push(s);
        }
        let met: Vec<u64> = par::map(net.nodes.len(), 64, |n| {
            let mut h = Eat::new(if meet[n].iter().any(|&s| dirt(s)) { 1 + n as u64 } else { 0 });
            h.at(net.nodes[n].p);
            let t = net.tilt(n);
            (net.nodes[n].elev.to_bits(), net.node_y(&g.map, n).to_bits(), t[0].to_bits(), t[1].to_bits()).hash(&mut h);
            meet[n].iter().for_each(|&s| h.write_u64(one[s]));
            h.finish()
        });
        let mut at: BTreeMap<ChunkId, WayBlock> = BTreeMap::new();
        fn block<'a>(at: &'a mut BTreeMap<ChunkId, WayBlock>, p: P, key: &[u64]) -> &'a mut WayBlock {
            let id = land_of(p[0], p[1]);
            let b = at.entry(id).or_insert_with(|| WayBlock { at: Some(id), key: 1, casts: false, segs: Vec::new(), nodes: Vec::new(), js: Vec::new() });
            let mut h = Eat::new(b.key);
            key.iter().for_each(|&k| h.write_u64(k));
            b.key = h.finish();
            b
        }
        for (s, x) in net.segs.iter().enumerate() {
            let b = block(&mut at, eval(&net.bez(s), 0.5), &[one[s], met[x.a], met[x.b]]);
            b.segs.push(s);
            b.casts |= net.raised(s) || x.kerb.meters || profiles[s].iter().any(|q| q.bed != Bed::Ground);
        }
        for n in (0..net.nodes.len()).filter(|&n| !meet[n].is_empty()) {
            let b = block(&mut at, net.nodes[n].p, &[met[n]]);
            b.nodes.push(n);
            if switches.iter().any(|sw| sw.node == n) {
                b.casts = true;
            }
        }
        for (k, j) in js.iter().enumerate() {
            block(&mut at, net.nodes[j.node].p, &[]).js.push(k);
        }
        let mut blocks: Vec<WayBlock> = at.into_values().collect();
        blocks.push(WayBlock { at: None, key: key(g), casts: true, segs: Vec::new(), nodes: Vec::new(), js: Vec::new() });
        WayBlocks { blocks, js, spans, profiles, tapers, kerb_nodes, line_ends, branch, switches, diamonds }
    }

    /// Draw one of the blocks.
    pub fn mesh(&self, g: &Game, b: &WayBlock) -> Mesh {
        let mut m = Mesh::new();
        let net = &g.net;
        for &s in &b.segs {
            let pr = &self.profiles[s];
            if net.segs[s].way == Way::Rail {
                rail(&mut m, g, s, pr, &self.line_ends, &self.branch, &self.switches, &self.diamonds);
            } else {
                road(&mut m, net, s, self.spans[s], pr, (self.tapers.get(&(s, true)).copied(), self.tapers.get(&(s, false)).copied()));
                if let Some(kn) = self.kerb_nodes.as_ref().filter(|_| net.segs[s].kerb.on()) {
                    kerb_bays(&mut m, net, s, pr, kn);
                }
            }
            structures(&mut m, net, s, pr);
            bed_walls(&mut m, g, s, self.spans[s], pr);
        }
        if b.at.is_none() {
            for l in &g.utilities.levees {
                levee(&mut m, g, l[0], l[1]);
            }
            for k in 0..g.services.len() {
                if let Some(pf) = g.pad_front(k) {
                    retaining_wall(&mut m, &pf);
                }
            }
        }
        for &n in &b.nodes {
            if let Some(x) = Crossing::at(net, n) {
                // (The tracks as far apart as they are there.)
                let hg = net
                    .ends(n)
                    .into_iter()
                    .find(|e| net.segs[e.seg].way == Way::Rail)
                    .map(|e| {
                        let l = length(&net.bez(e.seg));
                        era_world::track::half_gap_on(&self.line_ends[e.seg], l, if e.at_a { 0.0 } else { l })
                    })
                    .unwrap_or(0.5 * era_world::track::GAP);
                level_crossing(&mut m, net, &self.profiles, n, &x, hg);
            }
            for sw in self.switches.iter().filter(|sw| sw.node == n) {
                rail_switch(&mut m, net, &self.profiles, &self.line_ends, sw);
            }
            for dm in self.diamonds.iter().filter(|dm| dm.node == n) {
                rail_diamond(&mut m, net, &self.profiles, dm);
            }
        }
        for j in b.js.iter().map(|&k| &self.js[k]) {
            let plane = net.plane(&g.map, j.node);
            match j.mouths.len() {
                0 => {}
                1 => dead_end(&mut m, net, j, draw_y(plane.y(j.mouths[0].at))),
                _ => junction(&mut m, net, j, &plane),
            }
        }
        m
    }
}

/// An earthen levee: a grassed bank, flat on top, from a to b.
fn levee(m: &mut Mesh, g: &Game, a: P, b: P) {
    let l = dist(a, b);
    let d = norm(sub(b, a));
    let n = ((l / 0.25).ceil() as usize).max(1);
    let secs: Vec<Sec> = (0..=n)
        .map(|k| {
            let p = lerp(a, b, k as f32 / n as f32);
            let y = draw_y(g.map.ground.drawn().sample(p));
            Sec { p, d, y, bed: Bed::Ground, ground: y }
        })
        .collect();
    let top = darken(LEVEE, 1.05);
    for w in secs.windows(2) {
        let (s0, s1) = (w[0], w[1]);
        strip(m, s0, s1, -0.08, 0.08, 0.14, top);
        // Sloping sides down to the ground.
        let side = |o0: f32, o1: f32, y0: f32, y1: f32| {
            let (p0, p1, p2, p3) = (off(s0.p, s0.d, o0), off(s0.p, s0.d, o1), off(s1.p, s1.d, o1), off(s1.p, s1.d, o0));
            [at(p0, s0.y + y0), at(p1, s0.y + y1), at(p2, s1.y + y1), at(p3, s1.y + y0)]
        };
        let q = side(0.08, 0.32, 0.14, -0.02);
        m.quad_out(q[0], q[1], q[2], q[3], LEVEE, at(s0.p, s0.y - 1.0));
        let q = side(-0.32, -0.08, -0.02, 0.14);
        m.quad_out(q[0], q[1], q[2], q[3], LEVEE, at(s0.p, s0.y - 1.0));
    }
}

/// A graded landmark's retaining wall along its front (see
/// `Game::pad_front`, `Game::grade_look`). Where its pad is below the
/// street, a thin wall from the pad up to the street, with a coping;
/// where above, a thicker one from the street up to the pad, grassed on
/// top over the ground held under it. Where they meet, only the coping.
fn retaining_wall(m: &mut Mesh, pf: &era_world::civic::PadFront) {
    const THIN: f32 = 0.05;
    const THICK: f32 = era_world::civic::PAD_HOLD + 0.38;
    const FOOT: f32 = 0.04;
    const COPE: f32 = 0.018;
    const LIP: f32 = 0.06;
    let face = with([0.58, 0.56, 0.51, 1.0], mat::STONE);
    let coping = with([0.70, 0.68, 0.63, 1.0], mat::STONE);
    // Each point: where it stands, its top, its foot, how thick it is,
    // and whether the pad is the higher side.
    let secs: Vec<(P, f32, f32, f32, bool)> = pf
        .pts
        .iter()
        .map(|&(p, hs)| {
            let up = pf.pad > hs;
            let (top, low) = if up { (pf.pad, hs) } else { (hs, pf.pad) };
            (p, draw_y(top), draw_y(low) - FOOT, if up { THICK } else { THIN }, up)
        })
        .collect();
    let i = pf.inward;
    let inn = |p: P, d: f32| add(p, mul(i, d));
    for w in secs.windows(2) {
        let ((p0, t0, f0, k0, u0), (p1, t1, f1, k1, u1)) = (w[0], w[1]);
        let mid = at(inn(lerp(p0, p1, 0.5), 0.5 * (k0 + k1) * 0.5), 0.25 * (t0 + t1 + f0 + f1));
        let (q0, q1) = (inn(p0, k0), inn(p1, k1));
        // The face to the street, and the one to the site (where the pad
        // and the street cross, there is next to nothing to hold: only
        // the coping, below).
        if u0 == u1 {
            m.quad_out(at(p0, f0), at(p1, f1), at(p1, t1), at(p0, t0), face, mid);
            m.quad_out(at(q0, f0), at(q1, f1), at(q1, t1), at(q0, t0), face, mid);
        }
        // A coping along the drop: at the street's edge where the pad is
        // the higher side, at the site's where the street is.
        let (c0, c1) = (if u0 { 0.0 } else { k0 - LIP }, if u1 { 0.0 } else { k1 - LIP });
        let (a0, a1, b0, b1) = (inn(p0, c0), inn(p1, c1), inn(p0, c0 + LIP), inn(p1, c1 + LIP));
        let (y0, y1) = (t0 + COPE, t1 + COPE);
        m.quad_out(at(a0, y0), at(a1, y1), at(b1, y1), at(b0, y0), coping, at(lerp(a0, b1, 0.5), y0 - 1.0));
        for (e0, e1) in [(a0, a1), (b0, b1)] {
            m.quad_out(at(e0, t0), at(e1, t1), at(e1, y1), at(e0, y0), coping, at(lerp(a0, b1, 0.5), 0.5 * (t0 + t1)));
        }
        // The rest of a thick wall's top, grassed over the pad's edge.
        if u0 && u1 {
            let (r0, r1) = (inn(p0, LIP), inn(p1, LIP));
            let grass = with([0.40, 0.55, 0.28, 1.0], mat::GRASS);
            m.quad_out(at(r0, t0 + 0.003), at(r1, t1 + 0.003), at(q1, t1 + 0.003), at(q0, t0 + 0.003), grass, at(lerp(r0, q1, 0.5), t0 - 1.0));
        }
    }
    // Its ends.
    for &(p, t, f, k, _) in [secs[0], secs[secs.len() - 1]].iter() {
        let q = inn(p, k);
        let side = if dist(p, secs[0].0) < 1e-4 { sub(secs[0].0, secs[1].0) } else { sub(secs[secs.len() - 1].0, secs[secs.len() - 2].0) };
        m.quad_out(at(p, f), at(q, f), at(q, t + COPE), at(p, t + COPE), face, at(sub(lerp(p, q, 0.5), side), 0.5 * (t + f)));
    }
}

/// The retaining walls along a way's bed where it's cut or banked deep
/// into the land beside it (`era_world::game::walls`), at its verge, over
/// its span (t0 to t1) as drawn: in a cutting, from the bed up to the
/// land, with a coping; on an embankment, from the land up to a low
/// parapet beside the way.
fn bed_walls(m: &mut Mesh, g: &Game, s: usize, (t0, t1): (f32, f32), pr: &[Sample]) {
    const THICK: f32 = 0.05;
    const FOOT: f32 = 0.04;
    const COPE: f32 = 0.018;
    const PARAPET: f32 = 0.035;
    // (Less than this to hold, as where a lot's pad lies level with the
    // way, and it's left out.)
    const LOW: f32 = 0.03;
    let net = &g.net;
    if net.raised(s) || pr.len() < 2 {
        return;
    }
    let h = net.segs[s].way.half() + era_world::game::VERGE;
    let walls = era_world::game::walls(&g.map, net, s, pr, h);
    if !walls.iter().any(|w| w[0] || w[1]) {
        return;
    }
    let face = with([0.58, 0.56, 0.51, 1.0], mat::STONE);
    let coping = with([0.70, 0.68, 0.63, 1.0], mat::STONE);
    let drawn = g.map.ground.drawn();
    let n = pr.len();
    let dir = |k: usize| norm(sub(pr[(k + 1).min(n - 1)].p, pr[k.saturating_sub(1)].p));
    for side in [0usize, 1] {
        let sign = if side == 1 { 1.0 } else { -1.0 };
        // Each sample's wall: where it stands, the bed's height, the
        // land's beyond it, and which way is out from the way.
        let at_k = |k: usize| {
            let o = left(dir(k));
            let out = mul(o, sign);
            let p = add(pr[k].p, mul(out, h));
            (p, draw_y(pr[k].y), draw_y(drawn.sample(add(p, mul(out, 0.03)))), out)
        };
        let wall = |k: usize| {
            let (q0, q1) = (pr[k], pr[k + 1]);
            let ((_, b0, l0, _), (_, b1, l1, _)) = (at_k(k), at_k(k + 1));
            walls[k][side] && walls[k + 1][side] && q0.bed == Bed::Ground && q1.bed == Bed::Ground && q1.t >= t0 && q0.t <= t1 && ((l0 - b0).abs() >= LOW || (l1 - b1).abs() >= LOW) && (l0 > b0) == (l1 > b1)
        };
        for k in 0..n - 1 {
            if !wall(k) {
                continue;
            }
            let ((p0, b0, l0, o0), (p1, b1, l1, o1)) = (at_k(k), at_k(k + 1));
            // Its ends closed off.
            let cap = |m: &mut Mesh, p: P, o: P, b: f32, l: f32, away: P| {
                let (lo, hi, q) = if l > b { (b - FOOT, l + COPE, add(p, mul(o, THICK))) } else { (l - FOOT, b + PARAPET, sub(p, mul(o, THICK))) };
                m.quad_out(at(p, lo), at(q, lo), at(q, hi), at(p, hi), face, at(add(lerp(p, q, 0.5), away), 0.5 * (lo + hi)));
            };
            if k == 0 || !wall(k - 1) {
                cap(m, p0, o0, b0, l0, sub(p1, p0));
            }
            if k + 2 >= n || !wall(k + 1) {
                cap(m, p1, o1, b1, l1, sub(p0, p1));
            }
            if l0 > b0 && l1 > b1 {
                // A cutting: the face toward the way, the coping on top.
                let (top0, top1) = (l0 + COPE, l1 + COPE);
                let behind = at(add(lerp(p0, p1, 0.5), lerp(o0, o1, 0.5)), 0.5 * (b0 + b1));
                m.quad_out(at(p0, b0 - FOOT), at(p1, b1 - FOOT), at(p1, top1), at(p0, top0), face, behind);
                let (r0, r1) = (add(p0, mul(o0, THICK)), add(p1, mul(o1, THICK)));
                m.quad_out(at(p0, top0), at(p1, top1), at(r1, top1), at(r0, top0), coping, at(lerp(p0, r1, 0.5), 0.5 * (top0 + top1) - 1.0));
                m.quad_out(at(r0, l0 - FOOT), at(r1, l1 - FOOT), at(r1, top1), at(r0, top0), coping, at(lerp(p0, p1, 0.5), 0.5 * (l0 + l1)));
            } else if l0 < b0 && l1 < b1 {
                // An embankment: the face out over the land, a parapet
                // along the top.
                let (top0, top1) = (b0 + PARAPET, b1 + PARAPET);
                let (r0, r1) = (sub(p0, mul(o0, THICK)), sub(p1, mul(o1, THICK)));
                m.quad_out(at(p0, l0 - FOOT), at(p1, l1 - FOOT), at(p1, top1), at(p0, top0), face, at(lerp(r0, r1, 0.5), 0.5 * (b0 + b1)));
                m.quad_out(at(r0, top0), at(r1, top1), at(p1, top1), at(p0, top0), coping, at(lerp(r0, p1, 0.5), 0.5 * (top0 + top1) - 1.0));
                m.quad_out(at(r0, b0 - FOOT), at(r1, b1 - FOOT), at(r1, top1), at(r0, top0), face, at(lerp(p0, p1, 0.5), 0.5 * (b0 + b1)));
            }
        }
    }
}

fn sections(net: &Net, s: usize, t0: f32, t1: f32, pr: &[Sample], step: f32) -> Vec<Sec> {
    let b = net.bez(s);
    let piece = piece(&b, t0, t1);
    let l = length(&piece);
    let n = ((l / step).ceil() as usize).max(1);
    (0..=n)
        .map(|k| {
            let u = k as f32 / n as f32;
            let t = t0 + (t1 - t0) * u;
            let (y, ground, bed) = prof_at(pr, t);
            Sec { p: eval(&piece, u), d: norm(tangent(&piece, u)), y: draw_y(y), bed, ground: draw_y(ground) }
        })
        .collect()
}

fn road(m: &mut Mesh, net: &Net, s: usize, (t0, t1): (f32, f32), pr: &[Sample], ends: (Option<f32>, Option<f32>)) {
    let g = net.segs[s];
    let way = g.way;
    // (None of it left outside the junctions: one reaches right through.)
    if t1 - t0 < 1e-4 {
        return;
    }
    let secs = sections(net, s, t0, t1, pr, 0.125);
    if secs.len() < 2 {
        return;
    }
    let surf = seg_surface(&g);
    let col = road_colour(surf, s);
    let half = way.half();
    let walk_w = way.sidewalk();
    let hin = half - walk_w;
    let walk = if surf == Surface::Dirt { BOARDWALK } else { SIDEWALK };
    let kh = if surf == Surface::Dirt { 0.012 } else { 0.02 };
    let med = way.median() * 0.5;
    let widths = shape(&secs, hin, half, if walk_w > 0.0 { ends } else { (None, None) });
    let mut along = 0.0f32;
    for k in 0..secs.len() - 1 {
        let (a, c) = (secs[k], secs[k + 1]);
        let step = dist(a.p, c.p);
        if a.bed == Bed::Tunnel && c.bed == Bed::Tunnel {
            along += step;
            continue;
        }
        let ((hia, haa), (hic, hac)) = (widths[k], widths[k + 1]);
        let raised = a.bed != Bed::Ground || c.bed != Bed::Ground;
        if med > 0.0 {
            strip2(m, a, c, (med, hia), (med, hic), ROAD_Y, col);
            strip2(m, a, c, (-hia, -med), (-hic, -med), ROAD_Y, col);
            if way == Way::Boulevard {
                strip(m, a, c, -med, med, kh, if raised { CONCRETE } else { VERGE });
                face(m, a, c, med, ROAD_Y, kh, CONCRETE, -1.0);
                face(m, a, c, -med, ROAD_Y, kh, CONCRETE, 1.0);
            } else {
                strip(m, a, c, -med, med, ROAD_Y, col);
                strip(m, a, c, -0.025, 0.025, 0.07, BARRIER);
                face(m, a, c, 0.025, ROAD_Y, 0.07, BARRIER, 1.0);
                face(m, a, c, -0.025, ROAD_Y, 0.07, BARRIER, -1.0);
            }
        } else {
            strip2(m, a, c, (-hia, hia), (-hic, hic), ROAD_Y, col);
        }
        if walk_w > 0.0 {
            // Subtle curb gutter shading on paved streets so sidewalks feel grounded.
            if surf != Surface::Dirt {
                let gutter = darken(col, 0.78);
                strip2(m, a, c, (hia - 0.032, hia), (hic - 0.032, hic), ROAD_Y + 0.0005, gutter);
                strip2(m, a, c, (-hia, -hia + 0.032), (-hic, -hic + 0.032), ROAD_Y + 0.0005, gutter);
            }
            strip2(m, a, c, (hia, haa), (hic, hac), kh, walk);
            strip2(m, a, c, (-haa, -hia), (-hac, -hic), kh, walk);
            face2(m, a, c, (hia, hic), ROAD_Y, kh, walk, -1.0);
            face2(m, a, c, (-hia, -hic), ROAD_Y, kh, walk, 1.0);
            // The outer kerbs reach into the ground (see `SKIRT`).
            face2(m, a, c, (haa, hac), -SKIRT, kh, walk, 1.0);
            face2(m, a, c, (-haa, -hac), -SKIRT, kh, walk, -1.0);
        } else {
            face(m, a, c, half, -SKIRT, ROAD_Y, col, 1.0);
            face(m, a, c, -half, -SKIRT, ROAD_Y, col, -1.0);
        }
        // Streetcar track: double, a track down each side's inner lane
        // (by the median on a divided way), so cars running each way pass
        // (one down the middle, they ran through each other).
        if g.tram {
            let o = way.lane_offset(0);
            for side in [-o, o] {
                for r in [-0.06, 0.06] {
                    strip(m, a, c, side + r - 0.011, side + r + 0.011, MARK_Y + 0.001, TRAM_RAIL);
                }
            }
        }
        // Sewers: a manhole cover every so often down the middle.
        if g.sewer && !raised {
            let mut x = (along / 1.6).ceil() * 1.6 + 0.8;
            while x < along + step {
                let f = (x - along) / step.max(1e-4);
                let q = Sec { p: lerp(a.p, c.p, f), d: a.d, y: a.y + (c.y - a.y) * f, ..a };
                let e = Sec { p: add(q.p, mul(q.d, 0.09)), ..q };
                strip(m, q, e, -0.045, 0.045, MARK_Y + 0.0015, MANHOLE);
                x += 1.6;
            }
        }
        // Markings.
        match surf {
            Surface::Dirt if !raised && !g.tram => {
                for o in [-0.11, 0.11] {
                    strip(m, a, c, o - 0.022, o + 0.022, ROAD_Y + 0.0015, RUT);
                }
            }
            Surface::Setts => {
                let c2 = darken(SETTS, 0.82);
                let mut x = (along / 0.17).ceil() * 0.17;
                while x < along + step {
                    let f = (x - along) / step.max(1e-4);
                    let q = Sec { p: lerp(a.p, c.p, f), d: a.d, y: a.y + (c.y - a.y) * f, ..a };
                    let e = Sec { p: add(q.p, mul(q.d, 0.012)), ..q };
                    let h = hia + (hic - hia) * f;
                    strip(m, q, e, -h, h, ROAD_Y + 0.0015, c2);
                    x += 0.17;
                }
            }
            _ => {}
        }
        if surf == Surface::Asphalt || surf == Surface::Macadam {
            let dashed = (along + 0.5 * step) / 0.5 % 1.0 < 0.5;
            if way.lanes() == 1 && dashed && surf == Surface::Asphalt {
                strip(m, a, c, -0.01, 0.01, MARK_Y, DASH);
            }
            if way.lanes() == 2 {
                // Between the lanes each way, and edge lines.
                let lane_gap = 0.5 * (way.lane_offset(0) + way.lane_offset(1));
                if dashed {
                    for o in [lane_gap, -lane_gap] {
                        strip(m, a, c, o - 0.008, o + 0.008, MARK_Y, LINE);
                    }
                }
                if way == Way::Avenue {
                    for o in [-0.014, 0.014] {
                        strip(m, a, c, o - 0.006, o + 0.006, MARK_Y, DASH);
                    }
                }
                if way == Way::Expressway {
                    for o in [hin - 0.04, -(hin - 0.04)] {
                        strip(m, a, c, o - 0.008, o + 0.008, MARK_Y, LINE);
                    }
                }
            }
        }
        along += step;
    }
}

/// A parking meter's post and head.
const METER: Rgba = with([0.24, 0.26, 0.28, 1.0], mat::METAL);

/// Where street parking's bays lie along segment s, as `kerb_run` gives
/// them and centred in it: (first bay's start, bays a side, the kerb a
/// bay takes).
pub fn kerb_bays_at(net: &Net, s: usize, nodes: &[KerbNode]) -> Option<(f32, usize, f32)> {
    let st = net.segs[s].kerb.style;
    let (from, to) = net.kerb_run(s, nodes, st)?;
    let n = ((to - from) / st.spacing()).floor() as usize;
    (n > 0).then(|| (from + ((to - from) - n as f32 * st.spacing()) * 0.5, n, st.spacing()))
}

/// A painted line flat on a way from a to b, w wide.
fn mark_line(m: &mut Mesh, a: V3, b: V3, w: f32, col: Rgba) {
    let d = norm([b[0] - a[0], b[2] - a[2]]);
    let n = mul(left(d), w * 0.5);
    let below = [a[0], a[1].min(b[1]) - 1.0, a[2]];
    m.quad_out([a[0] + n[0], a[1], a[2] + n[1]], [a[0] - n[0], a[1], a[2] - n[1]], [b[0] - n[0], b[1], b[2] - n[1]], [b[0] + n[0], b[1], b[2] + n[1]], col, below);
}

/// Street parking along segment s: its bays' lines painted on the road
/// (none on dirt), angled for diagonal parking, and where it's metered a
/// meter at the kerb by each bay.
fn kerb_bays(m: &mut Mesh, net: &Net, s: usize, pr: &[Sample], nodes: &[KerbNode]) {
    let g = net.segs[s];
    let k = g.kerb;
    let st = k.style;
    let Some((from, n, step)) = kerb_bays_at(net, s, nodes) else { return };
    let b = net.bez(s);
    let len = length(&b);
    let hin = g.way.half() - g.way.sidewalk();
    let depth = st.depth();
    let paint = seg_surface(&g) != Surface::Dirt;
    // How far a diagonal bay's line runs along the kerb as it comes out.
    let slant = if st == Style::Diagonal { depth / st.angle().tan() } else { 0.0 };
    for (side, on) in [(1.0f32, k.left), (-1.0, k.right)] {
        if !on {
            continue;
        }
        // Traffic on this side runs a to b on the right, b to a on the left.
        let ahead = -side;
        let pt = |x: f32, o: f32, dy: f32| -> V3 {
            let t = param_at(&b, x.clamp(0.0, len), false);
            let p = off(eval(&b, t), norm(tangent(&b, t)), side * o);
            at(p, draw_y(prof_at(pr, t).0) + dy)
        };
        if paint {
            for i in 0..=n {
                let x = from + i as f32 * step;
                mark_line(m, pt(x, hin - 0.01, MARK_Y), pt(x - ahead * slant, hin - depth, MARK_Y), 0.014, LINE);
            }
            if st == Style::Parallel {
                let end = from + n as f32 * step;
                let mut x = from;
                while x < end - 1e-3 {
                    let x1 = (x + 0.25).min(end);
                    mark_line(m, pt(x, hin - depth, MARK_Y), pt(x1, hin - depth, MARK_Y), 0.012, LINE);
                    x = x1;
                }
            }
        }
        if k.meters {
            let walk = g.way.sidewalk();
            for i in 0..n {
                let x = from + (i as f32 + 0.5) * step;
                let foot = pt(x, hin + walk * 0.3, if paint { 0.02 } else { 0.012 });
                m.block([foot[0] - 0.006, foot[1], foot[2] - 0.006], [foot[0] + 0.006, foot[1] + 0.07, foot[2] + 0.006], METER);
                m.block([foot[0] - 0.012, foot[1] + 0.07, foot[2] - 0.012], [foot[0] + 0.012, foot[1] + 0.095, foot[2] + 0.012], METER);
            }
        }
    }
}

/// A level crossing: a road at grade over the railway at a node (two road
/// ends or more there; the widest road): the node, the line's direction
/// there and the road's, the road's half-width, its sidewalks' width,
/// colour and height, and whether the road has motor-age painted markings.
pub(crate) struct Crossing {
    pub p: P,
    pub along: P,
    pub road: P,
    pub half: f32,
    pub walk_w: f32,
    pub walk: Rgba,
    pub kh: f32,
    pub marked: bool,
}

/// How far either side of the line's middle a level crossing's deck
/// reaches (the railway's bed).
pub(crate) const BED: f32 = Way::Rail.half();
/// The planks' height over the line, and the rails' over the planks.
const DECK: f32 = 0.014;

impl Crossing {
    pub(crate) fn at(n: &Net, node: usize) -> Option<Crossing> {
        let ends = n.ends(node);
        if ends.iter().filter(|e| n.segs[e.seg].way.is_road() && !n.raised(e.seg)).count() < 2 {
            return None;
        }
        let rail = ends.iter().find(|e| n.segs[e.seg].way == Way::Rail && !n.raised(e.seg))?;
        let e = ends.iter().filter(|e| n.segs[e.seg].way.is_road() && !n.raised(e.seg)).max_by(|x, y| n.segs[x.seg].way.half().total_cmp(&n.segs[y.seg].way.half()))?;
        let g = n.segs[e.seg];
        let surf = seg_surface(&g);
        let marked = matches!(surf, Surface::Macadam | Surface::Asphalt);
        let (walk, kh) = if surf == Surface::Dirt { (BOARDWALK, 0.012) } else { (SIDEWALK, 0.02) };
        let along = norm(n.dir_from(*rail));
        let road = norm(n.dir_from(*e));
        // (Too shallow a crossing to draw: none is built so.)
        if cross(along, road).abs() < 0.2 {
            return None;
        }
        Some(Crossing { p: n.nodes[node].p, along, road, half: g.way.half(), walk_w: g.way.sidewalk(), walk, kh, marked })
    }

    /// A point's place: along the line from the node, across it, and
    /// across the road from its middle.
    pub(crate) fn uvr(&self, q: P) -> (f32, f32, f32) {
        let d = sub(q, self.p);
        (dot(d, self.along), dot(d, left(self.along)), dot(d, left(self.road)))
    }

    /// The point v across the line and r across the road.
    pub(crate) fn point(&self, v: f32, r: f32) -> P {
        let (c1, c2) = (dot(self.along, left(self.road)), dot(left(self.along), left(self.road)));
        let u = (r - v * c2) / c1;
        add(self.p, add(mul(self.along, u), mul(left(self.along), v)))
    }

    /// The part of the line from a to b (0 to 1 along it) over the deck
    /// (inside the bed, across the road), if any.
    fn clip(&self, a: P, b: P) -> Option<(f32, f32)> {
        let ((_, va, ra), (_, vb, rb)) = (self.uvr(a), self.uvr(b));
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        for (x0, x1, lim) in [(va, vb, BED), (ra, rb, self.half)] {
            for (p, q) in [(x1 - x0, lim - x0), (x0 - x1, lim + x0)] {
                if p.abs() < 1e-9 {
                    if q < 0.0 {
                        return None;
                    }
                } else {
                    let t = q / p;
                    if p > 0.0 { t1 = t1.min(t) } else { t0 = t0.max(t) }
                }
            }
        }
        (t0 < t1).then_some((t0, t1))
    }

    fn covers(&self, q: P) -> bool {
        let (_, v, r) = self.uvr(q);
        v.abs() <= BED && r.abs() <= self.half
    }
}

/// The parts of a stretch from a to b off any deck: (from, to) along it.
fn off_decks(xs: &[Crossing], a: P, b: P) -> Vec<(f32, f32)> {
    let mut parts = vec![(0.0f32, 1.0f32)];
    for x in xs {
        let Some((c0, c1)) = x.clip(a, b) else { continue };
        parts = parts.into_iter().flat_map(|(p0, p1)| [(p0, p1.min(c0)), (p0.max(c1), p1)]).filter(|(p0, p1)| p1 - p0 > 1e-4).collect();
    }
    parts
}

/// Find all rail-rail junctions: diverging switch branches (`branch[s]`),
/// detailed turnout specs (`SwitchInfo`), and 4-way rail diamond crossings
/// (`DiamondInfo`).
fn find_rail_junctions(net: &Net, line_ends: &[[(f32, f32); 2]]) -> (Vec<bool>, Vec<SwitchInfo>, Vec<DiamondInfo>) {
    let mut is_branch = vec![false; net.segs.len()];
    let mut switches = Vec::new();
    let mut diamonds = Vec::new();
    let is_rail = |s: usize| net.segs[s].way == Way::Rail;
    // Signed lateral turn from the node's tangent, 1 unit along the segment (+ left, - right).
    let turn_signed = |e: era_world::net::End| -> f32 {
        let b = net.bez(e.seg);
        let l = length(&b).max(1e-3);
        let t = (1.2 / l).min(1.0);
        let q = eval(&b, if e.at_a { t } else { 1.0 - t });
        let d = norm(net.dir_from(e));
        dot(left(d), sub(q, net.nodes[net.node_of(e)].p))
    };
    let hg_at_end = |e: era_world::net::End| -> f32 {
        let l = length(&net.bez(e.seg));
        era_world::track::half_gap_on(&line_ends[e.seg], l, if e.at_a { 0.0 } else { l })
    };
    for n in 0..net.nodes.len() {
        let ends: Vec<_> = net.ends(n).into_iter().filter(|e| is_rail(e.seg)).collect();
        if ends.len() < 3 {
            continue;
        }
        let mut found_switch = false;
        for (i, &e) in ends.iter().enumerate() {
            for &f in &ends[i + 1..] {
                if dot(net.dir_from(e), net.dir_from(f)) < era_world::track::SWITCH_DOT {
                    continue;
                }
                found_switch = true;
                let (te, tf) = (turn_signed(e), turn_signed(f));
                let (ae, af) = (te.abs(), tf.abs());
                let (main_e, branch_e, b_turn) = if (ae - af).abs() > 1e-4 {
                    if ae > af { (f, e, te) } else { (e, f, tf) }
                } else if e.seg > f.seg {
                    (f, e, te)
                } else {
                    (e, f, tf)
                };
                is_branch[branch_e.seg] = true;
                let dir = norm(net.dir_from(main_e));
                let side = if b_turn >= 0.0 { 1.0 } else { -1.0 };
                switches.push(SwitchInfo {
                    node: n,
                    main_seg: main_e.seg,
                    main_at_a: main_e.at_a,
                    branch_seg: branch_e.seg,
                    branch_at_a: branch_e.at_a,
                    dir,
                    side,
                    hg: hg_at_end(main_e),
                });
            }
        }
        // 4-way rail diamond crossing: two lines crossing at an angle without a switch pair.
        if !found_switch && ends.len() >= 4 {
            let mut best: Option<(f32, era_world::net::End, era_world::net::End)> = None;
            for (i, &e) in ends.iter().enumerate() {
                let de = norm(net.dir_from(e));
                for &f in &ends[i + 1..] {
                    let df = norm(net.dir_from(f));
                    let s = cross(de, df).abs();
                    if s >= 0.2 && best.is_none_or(|b| s > b.0) {
                        best = Some((s, e, f));
                    }
                }
            }
            if let Some((_, ea, eb)) = best {
                diamonds.push(DiamondInfo {
                    node: n,
                    p: net.nodes[n].p,
                    dir_a: norm(net.dir_from(ea)),
                    dir_b: norm(net.dir_from(eb)),
                    hg_a: hg_at_end(ea),
                    hg_b: hg_at_end(eb),
                });
            }
        }
    }
    (is_branch, switches, diamonds)
}

/// Sample points `(p, d, hg)` along `seg` starting at `at_a` end up to `max_dist`.
fn sample_rail_near(net: &Net, line_ends: &[[(f32, f32); 2]], seg: usize, at_a: bool, max_dist: f32) -> Vec<(P, P, f32)> {
    let bz = net.bez(seg);
    let l = length(&bz).max(1e-3);
    let reach = max_dist.min(l);
    let n = ((reach / 0.14).ceil() as usize).max(2);
    let mut out = Vec::with_capacity(n + 1);
    for k in 0..=n {
        let d = reach * k as f32 / n as f32;
        let u = (d / l).clamp(0.0, 1.0);
        let t = if at_a { u } else { 1.0 - u };
        let along = if at_a { d } else { l - d };
        let p = eval(&bz, t);
        let mut dir = norm(tangent(&bz, t));
        if !at_a {
            dir = mul(dir, -1.0);
        }
        let hg = era_world::track::half_gap_on(&line_ends[seg], l, along);
        out.push((p, dir, hg));
    }
    out
}

/// Signed lateral distance from `q` to the nearest sampled point of `curve`
/// (and that nearest point's half-gap `hg`), if `q` is within longitudinal range.
fn nearest_on_rail(curve: &[(P, P, f32)], q: P) -> Option<(f32, f32)> {
    let mut best = (f32::MAX, 0.0f32, 0.0f32);
    for w in curve.windows(2) {
        let (c, f) = closest_on(w[0].0, w[1].0, q);
        let d = dist(c, q);
        if d < best.0 {
            let dir = norm(lerp(w[0].1, w[1].1, f));
            let lat = dot(left(dir), sub(q, c));
            let hg = w[0].2 + (w[1].2 - w[0].2) * f;
            best = (d, lat, hg);
        }
    }
    (best.0 < 1.2).then_some((best.1, best.2))
}

/// A trackside switch stand with cast-iron base, weighted throw lever,
/// red-and-white target vane, and warm night switch lantern.
fn switch_stand(m: &mut Mesh, p: P, along: P, side: f32, bed_o: f32, y: f32, hg: f32) {
    let out = mul(left(along), side);
    let stand_p = add(p, mul(out, bed_o + 0.13));
    let bar_end = add(p, mul(out, bed_o + 0.11));
    let bar_start = add(p, mul(out, -(hg + 0.09)));
    let red = with([0.78, 0.16, 0.12, 1.0], mat::PAINT);
    let white = with([0.94, 0.94, 0.90, 1.0], mat::PAINT);
    let lamp = with([1.0, 0.88, 0.55, 1.0], mat::LAMP);
    // Extended headblock timbers under the switch stand
    for du in [-0.045f32, 0.045] {
        let c0 = add(add(p, mul(along, du)), mul(out, bed_o - 0.08));
        let c1 = add(add(p, mul(along, du)), mul(out, bed_o + 0.22));
        m.beam(at(c0, y + 0.017), at(c1, y + 0.017), 0.016, TIE);
    }
    // Steel throw-bar / stretcher rod connecting the points to the switch stand
    m.beam(at(bar_start, y + 0.025), at(bar_end, y + 0.025), 0.0055, IRON);
    // Cast-iron harp base + weighted throw handle
    m.cylinder(stand_p[0], stand_p[1], y + 0.012, y + 0.048, 0.024, 6, IRON, IRON);
    let lever_tip = add(stand_p, add(mul(along, 0.055), mul(out, 0.028)));
    m.beam(at(stand_p, y + 0.042), at(lever_tip, y + 0.082), 0.006, IRON);
    m.cylinder(lever_tip[0], lever_tip[1], y + 0.075, y + 0.095, 0.012, 6, red, red);
    // Mast + red-and-white target vane facing along the track + top switch lantern
    m.beam(at(stand_p, y + 0.045), at(stand_p, y + 0.185), 0.0065, IRON);
    let tv_a = add(stand_p, mul(out, -0.040));
    let tv_b = add(stand_p, mul(out, 0.040));
    m.beam(at(tv_a, y + 0.140), at(tv_b, y + 0.140), 0.018, red);
    let tw_a = add(stand_p, mul(along, -0.036));
    let tw_b = add(stand_p, mul(along, 0.036));
    m.beam(at(tw_a, y + 0.140), at(tw_b, y + 0.140), 0.014, white);
    // Switch lantern housing & glowing amber lens at the mast top
    m.cylinder(stand_p[0], stand_p[1], y + 0.182, y + 0.210, 0.013, 6, lamp, IRON);
}

/// Cast-steel frog casting plate and opposing check (guard) rail at a rail crossing point.
fn frog_plate(m: &mut Mesh, p: P, along: P, y: f32, guard_o: Option<f32>) {
    let plate_col = with([0.24, 0.25, 0.27, 1.0], mat::METAL);
    let a = add(p, mul(along, -0.095));
    let b = add(p, mul(along, 0.095));
    let s = left(along);
    let (p0, p1, p2, p3) = (add(a, mul(s, -0.042)), add(a, mul(s, 0.042)), add(b, mul(s, 0.042)), add(b, mul(s, -0.042)));
    m.quad_out(at(p0, y + 0.023), at(p1, y + 0.023), at(p2, y + 0.023), at(p3, y + 0.023), plate_col, at(p, y - 0.5));
    if let Some(go) = guard_o {
        let ga = add(add(p, mul(along, -0.20)), mul(s, go));
        let gb = add(add(p, mul(along, 0.20)), mul(s, go));
        m.beam(at(ga, y + 0.030), at(gb, y + 0.030), 0.007, darken(STEEL, 0.90));
    }
}

/// Exact frog intersection points `(pos, dir)` between a switch's main and branch rails.
fn switch_frogs(net: &Net, line_ends: &[[(f32, f32); 2]], sw: &SwitchInfo) -> Vec<(P, P)> {
    let main_pts = sample_rail_near(net, line_ends, sw.main_seg, sw.main_at_a, 7.5);
    let branch_pts = sample_rail_near(net, line_ends, sw.branch_seg, sw.branch_at_a, 7.5);
    let track_rails = |hg: f32| -> Vec<f32> {
        if hg > 1e-3 { vec![-hg - 0.075, -hg + 0.075, hg - 0.075, hg + 0.075] } else { vec![-0.075, 0.075] }
    };
    let mut frogs: Vec<(P, P)> = Vec::new();
    for w in branch_pts.windows(2) {
        let b_mid = lerp(w[0].0, w[1].0, 0.5);
        if dist(b_mid, net.nodes[sw.node].p) < 0.35 {
            continue;
        }
        let b_dir = norm(lerp(w[0].1, w[1].1, 0.5));
        let b_hg = 0.5 * (w[0].2 + w[1].2);
        for &br in &track_rails(b_hg) {
            let p0 = off(w[0].0, w[0].1, br);
            let p1 = off(w[1].0, w[1].1, br);
            let (Some((lat0, mhg0)), Some((lat1, mhg1))) = (nearest_on_rail(&main_pts, p0), nearest_on_rail(&main_pts, p1)) else {
                continue;
            };
            let mhg = 0.5 * (mhg0 + mhg1);
            for &mr in &track_rails(mhg) {
                let (d0, d1) = (lat0 - mr, lat1 - mr);
                if d0 * d1 <= 0.0 && (d0.abs() + d1.abs()) > 1e-5 {
                    let f = d0.abs() / (d0.abs() + d1.abs());
                    let fp = lerp(p0, p1, f);
                    if !frogs.iter().any(|&(q, _)| dist(q, fp) < 0.14) {
                        frogs.push((fp, b_dir));
                    }
                }
            }
        }
    }
    frogs
}

/// 3D switch hardware at a rail-rail turnout: tapered switch point blades,
/// slide baseplates, cast-steel frogs where rails intersect, guard rails,
/// and a trackside switch stand with target vane & night lantern.
fn rail_switch(m: &mut Mesh, net: &Net, profiles: &[Vec<Sample>], line_ends: &[[(f32, f32); 2]], sw: &SwitchInfo) {
    let y = line_y(net, profiles, sw.node, net.nodes[sw.node].p);
    let bed = ONE_BED + (Way::Rail.half() - ONE_BED) * sw.hg / (0.5 * era_world::track::GAP);
    let p_points = add(net.nodes[sw.node].p, mul(sw.dir, 0.16));
    let s = left(sw.dir);
    let plate = with([0.26, 0.27, 0.29, 1.0], mat::METAL);
    // Steel slide baseplates & tapered switch point blades inside each track at the switch mouth
    let tracks: &[f32] = if sw.hg > 1e-3 { &[-sw.hg, sw.hg] } else { &[0.0] };
    for &tc in tracks {
        for d in [0.08f32, 0.24, 0.40, 0.56] {
            let c = add(add(net.nodes[sw.node].p, mul(sw.dir, d)), mul(s, tc));
            let a = add(c, mul(s, -0.105));
            let b = add(c, mul(s, 0.105));
            m.beam(at(a, y + 0.0215), at(b, y + 0.0215), 0.011, plate);
        }
        // Tapered inner switch blades converging toward the switch toe
        for r in [-0.056f32, 0.056] {
            let toe = add(add(net.nodes[sw.node].p, mul(sw.dir, 0.06)), mul(s, tc + r + sw.side * 0.010));
            let heel = add(add(net.nodes[sw.node].p, mul(sw.dir, 0.56)), mul(s, tc + r));
            m.beam(at(toe, y + 0.030), at(heel, y + 0.030), 0.006, STEEL);
        }
    }
    // Trackside switch stand on the diverging side
    switch_stand(m, p_points, sw.dir, sw.side, bed, y, sw.hg);
    for (fp, fd) in switch_frogs(net, line_ends, sw) {
        let fy = line_y(net, profiles, sw.node, fp);
        let guard = -sw.side * 0.125;
        frog_plate(m, fp, fd, fy, Some(guard));
    }
}

/// 4-way rail-rail diamond crossing: crushed dark ballast cribbing, four
/// cast-steel frog plates at the rail intersections, and steel flangeway check rails.
fn rail_diamond(m: &mut Mesh, net: &Net, profiles: &[Vec<Sample>], dm: &DiamondInfo) {
    let y = line_y(net, profiles, dm.node, dm.p);
    let bed = Way::Rail.half();
    let crib = darken(BALLAST, 0.80);
    let plate = with([0.24, 0.25, 0.27, 1.0], mat::METAL);
    let sa = left(dm.dir_a);
    let sb = left(dm.dir_b);
    let c1 = dot(dm.dir_a, sb);
    let c2 = dot(sa, sb);
    if c1.abs() < 0.15 {
        return;
    }
    let pt = |va: f32, vb: f32| -> P {
        let u = (vb - va * c2) / c1;
        add(dm.p, add(mul(dm.dir_a, u), mul(sa, va)))
    };
    // Subtle dark ballast cribbing across the diamond (replaces overlapping ties)
    let corners = [pt(-bed, -bed), pt(bed, -bed), pt(bed, bed), pt(-bed, bed)];
    m.quad_out(at(corners[0], y + 0.015), at(corners[1], y + 0.015), at(corners[2], y + 0.015), at(corners[3], y + 0.015), crib, at(dm.p, y - 1.0));
    // Individual cast-steel diamond frog plates where each track pair crosses
    let ta: &[f32] = if dm.hg_a > 1e-3 { &[-dm.hg_a, dm.hg_a] } else { &[0.0] };
    let tb: &[f32] = if dm.hg_b > 1e-3 { &[-dm.hg_b, dm.hg_b] } else { &[0.0] };
    for &va in ta {
        for &vb in tb {
            let p0 = pt(va - 0.105, vb - 0.105);
            let p1 = pt(va + 0.105, vb - 0.105);
            let p2 = pt(va + 0.105, vb + 0.105);
            let p3 = pt(va - 0.105, vb + 0.105);
            m.quad_out(at(p0, y + 0.022), at(p1, y + 0.022), at(p2, y + 0.022), at(p3, y + 0.022), plate, at(dm.p, y - 1.0));
        }
    }
    // Steel check/guard rails along both crossing track pairs inside the diamond
    for (dir, hg) in [(dm.dir_a, dm.hg_a), (dm.dir_b, dm.hg_b)] {
        let side = left(dir);
        let tracks: &[f32] = if hg > 1e-3 { &[-hg, hg] } else { &[0.0] };
        for &tc in tracks {
            for r in [-0.052f32, 0.052] {
                let a = add(add(dm.p, mul(dir, -bed * 0.72)), mul(side, tc + r));
                let b = add(add(dm.p, mul(dir, bed * 0.72)), mul(side, tc + r));
                m.beam(at(a, y + 0.029), at(b, y + 0.029), 0.006, darken(STEEL, 0.88));
            }
        }
    }
}

/// A railway: ballast under both its tracks (planks on a bridge or deck),
/// a sleeper across each track at every section and its two rails along,
/// up to a level crossing's edge. Conflicting ties are suppressed where
/// branch tracks diverge from a main line or cross at a diamond, main lines
/// extend into graduated long switch timbers through turnouts, and end-of-line
/// tapers get frog plates & a switch stand.
#[allow(clippy::too_many_arguments)]
fn rail(
    m: &mut Mesh,
    g: &Game,
    s: usize,
    pr: &[Sample],
    all_ends: &[[(f32, f32); 2]],
    all_branch: &[bool],
    switches: &[SwitchInfo],
    diamonds: &[DiamondInfo],
) {
    let net = &g.net;
    let ends = &all_ends[s];
    let branch = all_branch[s];
    let secs = sections(net, s, 0.0, 1.0, pr, 0.12);
    let xs: Vec<Crossing> = [net.segs[s].a, net.segs[s].b].into_iter().filter_map(|n| Crossing::at(net, n)).collect();
    let seg_nodes = [net.segs[s].a, net.segs[s].b];
    // Sample paired main lines (if this segment is a branch) so we suppress overlapping ties cleanly.
    let avoid_mains: Vec<Vec<(P, P, f32)>> = if branch {
        switches
            .iter()
            .filter(|sw| sw.branch_seg == s)
            .map(|sw| sample_rail_near(net, all_ends, sw.main_seg, sw.main_at_a, 7.5))
            .collect()
    } else {
        Vec::new()
    };
    // Sample diverging branches (if this segment is a main line) for graduated long switch timbers,
    // and collect frog points so wooden ties are omitted right under cast-steel frogs.
    let child_branches: Vec<(f32, Vec<(P, P, f32)>)> = switches
        .iter()
        .filter(|sw| sw.main_seg == s)
        .map(|sw| (sw.side, sample_rail_near(net, all_ends, sw.branch_seg, sw.branch_at_a, 7.0)))
        .collect();
    let near_frogs: Vec<P> = switches
        .iter()
        .filter(|sw| sw.main_seg == s || sw.branch_seg == s)
        .flat_map(|sw| switch_frogs(net, all_ends, sw).into_iter().map(|(fp, _)| fp))
        .collect();
    let near_diamonds: Vec<&DiamondInfo> = diamonds.iter().filter(|dm| seg_nodes.contains(&dm.node)).collect();
    let half = Way::Rail.half();
    // (A branch a hair under the line where they lie together.)
    let low = if branch { -0.002 } else { 0.0 };
    let mut cum = vec![0.0f32; secs.len()];
    for k in 1..secs.len() {
        cum[k] = cum[k - 1] + dist(secs[k - 1].p, secs[k].p);
    }
    let l = cum[cum.len() - 1];
    let hg: Vec<f32> = cum.iter().map(|&x| era_world::track::half_gap_on(ends, l, x)).collect();
    // The bed narrows with the tracks to one track's at the end of a line.
    let bed: Vec<f32> = hg.iter().map(|&h| ONE_BED + (half - ONE_BED) * h / (0.5 * era_world::track::GAP)).collect();
    let part = |a: Sec, c: Sec, f0: f32, f1: f32| (Sec { p: lerp(a.p, c.p, f0), y: a.y + (c.y - a.y) * f0, ..a }, Sec { p: lerp(a.p, c.p, f1), y: a.y + (c.y - a.y) * f1, ..a });
    let mut taper_frog_done = [false; 2];
    let mut taper_stand_done = [false; 2];
    for k in 0..secs.len() - 1 {
        let (a, c) = (secs[k], secs[k + 1]);
        if a.bed == Bed::Tunnel && c.bed == Bed::Tunnel {
            continue;
        }
        if a.bed == Bed::Ground {
            let (ba, bc) = (bed[k], bed[k + 1]);
            strip2(m, a, c, (-ba, ba), (-bc, bc), 0.012 + low, BALLAST);
            for toward in [1.0, -1.0] {
                let (oa, oc) = (toward * ba, toward * bc);
                for (f0, f1) in off_decks(&xs, off(a.p, a.d, oa), off(c.p, c.d, oc)) {
                    let (sa, sc) = part(a, c, f0, f1);
                    face2(m, sa, sc, (oa + (oc - oa) * f0, oa + (oc - oa) * f1), -SKIRT, 0.012 + low, BALLAST, toward);
                }
            }
        } else {
            strip(m, a, c, -half * 0.8, half * 0.8, 0.012 + low, TIE);
        }
        // Sleepers across each track:
        // - suppressed under level crossings and 4-way rail diamond crossings,
        // - suppressed on branch tracks wherever they would clash with the main line's bed,
        // - extended into continuous graduated switch timbers on the main line through a turnout,
        // - skipped right at an end-of-line taper V-frog (replaced by a steel frog plate).
        let e = Sec { p: add(a.p, mul(a.d, 0.035)), ..a };
        let h = hg[k];
        // Detect single-to-double end-of-line taper switch points & V-frog
        let near_end_idx = if cum[k] < l * 0.5 { 0usize } else { 1 };
        if !taper_stand_done[near_end_idx] && hg[k] <= 0.008 && hg[k + 1] > 0.008 {
            taper_stand_done[near_end_idx] = true;
            switch_stand(m, a.p, a.d, 1.0, bed[k], a.y, 0.0);
        } else if !taper_stand_done[near_end_idx] && hg[k] > 0.008 && hg[k + 1] <= 0.008 {
            taper_stand_done[near_end_idx] = true;
            switch_stand(m, c.p, mul(c.d, -1.0), 1.0, bed[k + 1], c.y, 0.0);
        }
        let at_taper_frog = (h - 0.075).abs() < 0.018 && (hg[k + 1] - hg[k]).abs() > 1e-4;
        if at_taper_frog && !taper_frog_done[near_end_idx] {
            taper_frog_done[near_end_idx] = true;
            frog_plate(m, a.p, a.d, a.y, Some(0.125));
            frog_plate(m, a.p, a.d, a.y, Some(-0.125));
        }
        let mut ties: Vec<(f32, f32)> = if h < 0.17 {
            vec![(-h - 0.17, h + 0.17)]
        } else {
            vec![(-h - 0.17, -h + 0.17), (h - 0.17, h + 0.17)]
        };
        // On a main line through a turnout, extend the outer tie smoothly under the diverging branch.
        if !branch && !child_branches.is_empty() {
            for &(_, ref bcurve) in &child_branches {
                if let Some((lat, bhg)) = nearest_on_rail(bcurve, a.p) {
                    // `lat` is how far the branch centerline is from `a.p` (signed along left(branch_dir));
                    // project branch centerline onto `a.d`'s left axis instead for exact sign!
                    let mut best_p = bcurve[0].0;
                    let mut best_d = f32::MAX;
                    for &(bp, _, _) in bcurve {
                        let d = dist(bp, a.p);
                        if d < best_d {
                            best_d = d;
                            best_p = bp;
                        }
                    }
                    let offset = dot(left(a.d), sub(best_p, a.p));
                    if best_d < 0.82 && offset.abs() > 0.015 && offset.abs() < 0.56 {
                        let reach_lo = (offset - bhg - 0.16).min(-h - 0.17);
                        let reach_hi = (offset + bhg + 0.16).max(h + 0.17);
                        if reach_hi - reach_lo <= 1.50 {
                            ties = vec![(reach_lo, reach_hi)];
                        }
                    }
                    let _ = lat;
                }
            }
        }
        if !at_taper_frog {
            for (t0, t1) in ties {
                let tie = [off(a.p, a.d, t0), off(a.p, a.d, t1), off(e.p, e.d, t0), off(e.p, e.d, t1), off(a.p, a.d, 0.5 * (t0 + t1)), off(e.p, e.d, 0.5 * (t0 + t1))];
                if xs.iter().any(|x| tie.iter().any(|&q| x.covers(q))) {
                    continue;
                }
                if near_diamonds.iter().any(|dm| tie.iter().any(|&q| dist(q, dm.p) < half + 0.16)) {
                    continue;
                }
                // Keep wooden ties clear of cast-steel frog plates.
                if near_frogs.iter().any(|&fp| {
                    let (c, _) = closest_on(tie[0], tie[1], fp);
                    dist(c, fp) < 0.075
                }) {
                    continue;
                }
                // Suppress branch ties wherever they would overlap or clash with the main line's
                // graduated switch timbers (extended out to 0.56 from main's centerline).
                if branch && avoid_mains.iter().any(|mc| {
                    nearest_on_rail(mc, a.p).is_some_and(|(clat, _)| clat.abs() < 0.58)
                        || tie.iter().any(|&q| nearest_on_rail(mc, q).is_some_and(|(lat, mhg)| lat.abs() < mhg + 0.23))
                }) {
                    continue;
                }
                strip(m, a, e, t0, t1, 0.02 + low, TIE);
            }
        }
        // Each track's rails, up to the crossing's edge (one track where
        // the two have come together).
        let tracks: &[f32] = if hg[k] < 1e-4 && hg[k + 1] < 1e-4 { &[0.0] } else { &[-1.0, 1.0] };
        for &side in tracks {
            let (ca, cc) = (side * hg[k], side * hg[k + 1]);
            for r in [-0.075, 0.075] {
                let (oa, oc) = (ca + r, cc + r);
                // (Clear of the deck along both its edges, so the square end of
                // a rail running into an angled crossing doesn't poke onto it.)
                let (pa, pb) = (off_decks(&xs, off(a.p, a.d, oa - 0.009), off(c.p, c.d, oc - 0.009)), off_decks(&xs, off(a.p, a.d, oa + 0.009), off(c.p, c.d, oc + 0.009)));
                let parts: Vec<(f32, f32)> = pa.iter().flat_map(|&(a0, a1)| pb.iter().map(move |&(b0, b1)| (a0.max(b0), a1.min(b1)))).filter(|(f0, f1)| f1 - f0 > 1e-4).collect();
                for &(f0, f1) in &parts {
                    let (sa, sc) = part(a, c, f0, f1);
                    let (o0, o1) = (oa + (oc - oa) * f0, oa + (oc - oa) * f1);
                    strip2(m, sa, sc, (o0 - 0.009, o0 + 0.009), (o1 - 0.009, o1 + 0.009), 0.034 + low, STEEL);
                    face2(m, sa, sc, (o0 + 0.009, o1 + 0.009), 0.02 + low, 0.034 + low, STEEL, 1.0);
                    face2(m, sa, sc, (o0 - 0.009, o1 - 0.009), 0.02 + low, 0.034 + low, STEEL, -1.0);
                    // Its end where it goes into the crossing.
                    for (f, end) in [(f0, f0 > 1e-4), (f1, f1 < 1.0 - 1e-4)] {
                        if end {
                            let (q, _) = part(a, c, f, f);
                            let o = oa + (oc - oa) * f;
                            let (p0, p1) = (off(q.p, q.d, o - 0.009), off(q.p, q.d, o + 0.009));
                            let inside = add(q.p, mul(q.d, if f == f0 { 0.02 } else { -0.02 }));
                            m.quad_out(at(p0, q.y + 0.012), at(p1, q.y + 0.012), at(p1, q.y + 0.034), at(p0, q.y + 0.034), darken(STEEL, 0.85), at(off(inside, q.d, o), q.y + 0.02));
                        }
                    }
                }
            }
        }
    }
    // A buffer stop at the end of the line.
    for (k, at_a) in [(0, true), (1, false)] {
        if ends[k].0 == 0.0 && secs.len() >= 2 {
            let (q, n) = if at_a { (secs[0], secs[1]) } else { (secs[secs.len() - 1], secs[secs.len() - 2]) };
            let into = norm(sub(n.p, q.p));
            buffer_stop(m, q.p, into, q.y);
        }
    }
}

/// One track's bed (where a line's two have come together).
const ONE_BED: f32 = 0.3;
const BUFFER: Rgba = with([0.62, 0.16, 0.12, 1.0], mat::PAINT);

/// A buffer stop at the end of a line at p, the line running on along
/// `into`: a beam across the rails on two posts, braced back.
fn buffer_stop(m: &mut Mesh, p: P, into: P, y: f32) {
    let c = add(p, mul(into, 0.06));
    let side = left(into);
    let top = y + 0.075;
    for o in [-0.075, 0.075] {
        let foot = add(c, mul(side, o));
        m.beam(at(foot, y + 0.03), at(foot, top), 0.012, TIMBER);
        let back = add(foot, mul(into, -0.09));
        m.beam(at(back, y + 0.03), at(foot, top - 0.01), 0.008, TIMBER);
    }
    m.beam(at(add(c, mul(side, -0.13)), top), at(add(c, mul(side, 0.13)), top), 0.018, BUFFER);
}

/// The height of the railway as drawn nearest a point (the line through
/// a level crossing).
fn line_y(net: &Net, profiles: &[Vec<Sample>], node: usize, q: P) -> f32 {
    let mut best = (f32::MAX, draw_y(0.0));
    for e in net.ends(node).into_iter().filter(|e| net.segs[e.seg].way == Way::Rail) {
        for w in profiles[e.seg].windows(2) {
            let (c, f) = closest_on(w[0].p, w[1].p, q);
            let d = dist(c, q);
            if d < best.0 {
                best = (d, draw_y(w[0].y + (w[1].y - w[0].y) * f));
            }
        }
    }
    best.1
}

/// A level crossing's deck: the road's own outline over the railway's
/// bed, planked over its roadway and boarded over its sidewalks (at any
/// angle; it stood square to the line before, over the ballast beside an
/// angled road and short of its corners), level with the line, the rails
/// running through it flush with a groove inside each for the wheels'
/// flanges.
fn level_crossing(m: &mut Mesh, net: &Net, profiles: &[Vec<Sample>], node: usize, x: &Crossing, hg: f32) {
    let groove = with([0.16, 0.14, 0.12, 1.0], mat::PLAIN);
    let h = x.half;
    // One plane, climbing straight along the line from the deck's one end
    // to the other (as the line does through it), so the rails set in it
    // never dip under its planks.
    let us: Vec<f32> = [(-BED, -h), (-BED, h), (BED, -h), (BED, h)].iter().map(|&(v, r)| x.uvr(x.point(v, r)).0).collect();
    let (u0, u1) = us.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &u| (lo.min(u), hi.max(u)));
    let on_line = |u: f32| add(x.p, mul(x.along, u));
    let (y0, y1) = (line_y(net, profiles, node, on_line(u0)), line_y(net, profiles, node, on_line(u1)));
    let y_at = |q: P| {
        let f = ((x.uvr(q).0 - u0) / (u1 - u0).max(1e-4)).clamp(0.0, 1.0);
        y0 + (y1 - y0) * f
    };
    let hin = h - x.walk_w;
    let board = (x.kh + 0.0015).max(DECK + 0.004);
    let mut bands: Vec<(f32, f32, f32, Rgba)> = vec![(-hin, hin, DECK, TIMBER)];
    if x.walk_w > 0.0 {
        bands.push((hin, h, board, x.walk));
        bands.push((-h, -hin, board, x.walk));
    }
    const K: usize = 4;
    for &(r0, r1, top, col) in &bands {
        for k in 0..K {
            let (v0, v1) = (-BED + 2.0 * BED * k as f32 / K as f32, -BED + 2.0 * BED * (k + 1) as f32 / K as f32);
            let q = [x.point(v0, r0), x.point(v0, r1), x.point(v1, r1), x.point(v1, r0)];
            let y: Vec<f32> = q.iter().map(|&p| y_at(p) + top).collect();
            m.quad_out(at(q[0], y[0]), at(q[1], y[1]), at(q[2], y[2]), at(q[3], y[3]), col, at(q[0], y[0] - 1.0));
        }
        // Its sides where the road comes onto it.
        for v in [-BED, BED] {
            let (a, b) = (x.point(v, r0), x.point(v, r1));
            let (ya, yb) = (y_at(a), y_at(b));
            m.quad_out(at(a, ya + ROAD_Y), at(b, yb + ROAD_Y), at(b, yb + top), at(a, ya + top), darken(col, 0.85), at(x.point(0.0, 0.5 * (r0 + r1)), ya));
        }
    }
    // The sidewalks' kerbs across it (a hair into the roadway, clear of the
    // street's own kerb under it).
    if x.walk_w > 0.0 {
        for r in [hin - 0.0015, -(hin - 0.0015)] {
            let (a, b) = (x.point(-BED, r), x.point(BED, r));
            let (ya, yb) = (y_at(a), y_at(b));
            m.quad_out(at(a, ya + DECK), at(b, yb + DECK), at(b, yb + board), at(a, ya + board), darken(x.walk, 0.85), at(x.point(0.0, r * 1.1), ya));
        }
    }
    // The rails through it, flush, each with its flangeway inside.
    let lane = |v0: f32, v1: f32, r0: f32, r1: f32, dy: f32, col: Rgba, m: &mut Mesh| {
        let q = [x.point(v0, r0), x.point(v1, r0), x.point(v1, r1), x.point(v0, r1)];
        let y: Vec<f32> = q.iter().map(|&p| y_at(p) + dy).collect();
        m.quad_out(at(q[0], y[0]), at(q[1], y[1]), at(q[2], y[2]), at(q[3], y[3]), col, at(q[0], y[0] - 1.0));
    };
    let tracks: &[f32] = if hg > 1e-3 { &[-hg, hg] } else { &[0.0] };
    for &c in tracks {
        for g in [-0.075f32, 0.075] {
            let (o, inward) = (c + g, -g.signum());
            for &(r0, r1, top, _) in &bands {
                lane(o - 0.009, o + 0.009, r0, r1, top + 0.0015, STEEL, m);
                let (g0, g1) = (o + inward * 0.009, o + inward * 0.03);
                lane(g0.min(g1), g0.max(g1), r0, r1, top + 0.0008, groove, m);
            }
        }
    }
    // Motor-age road crossing markings (macadam/asphalt only, not 1890s cobble/dirt):
    // white stop bars and advance R-X-R bands on each approaching right-hand lane.
    if x.marked && hin > 0.14 {
        for e in net.ends(node).into_iter().filter(|e| net.segs[e.seg].way.is_road() && !net.raised(e.seg)) {
            let bz = net.bez(e.seg);
            let seg_len = length(&bz);
            let dir_out = norm(net.dir_from(e));
            // Which side of the crossing (+BED or -BED along left(x.along)) this road leaves toward:
            let side_v = dot(dir_out, left(x.along)).signum();
            if side_v == 0.0 {
                continue;
            }
            let sin_ang = cross(x.along, dir_out).abs().max(0.25);
            let d_edge = BED / sin_ang;
            let sample_road = |d: f32| -> (P, P, f32) {
                let u = (d / seg_len.max(1e-3)).clamp(0.0, 1.0);
                let t = if e.at_a { u } else { 1.0 - u };
                let p = eval(&bz, t);
                let mut dir = norm(tangent(&bz, t));
                if !e.at_a {
                    dir = mul(dir, -1.0);
                }
                (p, dir, draw_y(prof_at(&profiles[e.seg], t).0))
            };
            // White stop bar across the approaching right-hand lane just before the planks
            let d_stop = d_edge + 0.12;
            if seg_len > d_stop + 0.18 {
                let (c, dir, ry0) = sample_road(d_stop);
                let lr = left(dir);
                let ry = ry0 + MARK_Y + 0.0012;
                let a = add(c, mul(lr, 0.025));
                let b = add(c, mul(lr, hin - 0.04));
                mark_line(m, at(a, ry), at(b, ry), 0.032, LINE);
            }
            // Advance crossing X + twin transverse warning bars following the road curve & slope
            let d_rxr = d_edge + 0.56;
            if seg_len > d_rxr + 0.34 {
                let lw = (hin * 0.36).min(0.16);
                let ll = 0.14;
                let (cf, df, yf) = sample_road(d_rxr - ll);
                let (cb, db, yb) = sample_road(d_rxr + ll);
                let lrf = left(df);
                let lrb = left(db);
                let y_f = yf + MARK_Y + 0.0012;
                let y_b = yb + MARK_Y + 0.0012;
                let mid_f = add(cf, mul(lrf, 0.5 * hin));
                let mid_b = add(cb, mul(lrb, 0.5 * hin));
                let p0 = add(mid_f, mul(lrf, -lw));
                let p1 = add(mid_b, mul(lrb, lw));
                let p2 = add(mid_f, mul(lrf, lw));
                let p3 = add(mid_b, mul(lrb, -lw));
                mark_line(m, at(p0, y_f), at(p1, y_b), 0.020, LINE);
                mark_line(m, at(p2, y_f), at(p3, y_b), 0.020, LINE);
                // Fore and aft white transverse bars framing the X
                for d_bar in [d_rxr - ll - 0.06, d_rxr + ll + 0.06] {
                    let (bc, bd, by) = sample_road(d_bar);
                    let lrb = left(bd);
                    let mid = add(bc, mul(lrb, 0.5 * hin));
                    let ry = by + MARK_Y + 0.0012;
                    mark_line(m, at(add(mid, mul(lrb, -lw)), ry), at(add(mid, mul(lrb, lw)), ry), 0.018, LINE);
                }
            }
        }
    }
}

/// The junctions and each segment's span between them, as drawn: a street
/// that ends on the railway stops at the edge of its bed, its dead end
/// there, rather than out on the rails.
pub fn drawn_spans(net: &Net) -> (Vec<Junction>, Vec<(f32, f32)>) {
    let (mut js, mut spans) = net.spans();
    for j in js.iter_mut() {
        if j.mouths.len() != 1 {
            continue;
        }
        let Some(r) = net.ends(j.node).into_iter().find(|e| net.segs[e.seg].way == Way::Rail && !net.raised(e.seg)) else { continue };
        let mo = &mut j.mouths[0];
        if net.raised(mo.end.seg) {
            continue;
        }
        let along = norm(net.dir_from(r));
        let (sin, cos) = (cross(along, mo.dir).abs().max(0.2), dot(along, mo.dir).abs());
        let b = net.bez(mo.end.seg);
        let d = ((BED + mo.half() * cos) / sin + 0.02).min(length(&b) * 0.45);
        let t = param_at(&b, d, !mo.end.at_a);
        let tan = tangent(&b, t);
        (mo.trim, mo.t, mo.at, mo.along) = (d, t, eval(&b, t), if mo.end.at_a { tan } else { mul(tan, -1.0) });
        if mo.end.at_a {
            spans[mo.end.seg].0 = t;
        } else {
            spans[mo.end.seg].1 = t;
        }
    }
    (js, spans)
}

/// Bridges, elevated decks (all 8 `BridgeKind` styles), and era-styled tunnel
/// portals.
fn structures(m: &mut Mesh, net: &Net, s: usize, pr: &[Sample]) {
    let g = net.segs[s];
    let secs = sections(net, s, 0.0, 1.0, pr, 0.125);
    let kind = net.resolved_bridge(s, pr);
    crate::bridges::draw_all(m, &secs, g.way.half(), g.way, g.built, kind);
}

/// A junction, on its plane (`Net::plane`): each street meets it at its
/// own height (as it's level across, where the plane tilts across it),
/// its corners easing from one street's height to the next, its middle at
/// its node's.
fn junction(m: &mut Mesh, net: &Net, j: &Junction, plane: &era_world::net::Plane) {
    // The surface and kerbs follow the oldest, widest street meeting here.
    let main = j.mouths.iter().max_by(|a, b| a.half().total_cmp(&b.half())).unwrap();
    let g = net.segs[main.end.seg];
    let surf = seg_surface(&g);
    let col = road_colour(surf, j.node);
    let walk = if surf == Surface::Dirt { BOARDWALK } else { SIDEWALK };
    let kh = if surf == Surface::Dirt { 0.012 } else { 0.02 };
    const N: usize = 7;
    let n = j.mouths.len();
    let walk_of = |k: usize| j.mouths[k % n].way.sidewalk();
    let has_walk = |k: usize| walk_of(k) > 0.0 && walk_of(k + 1) > 0.0;
    let inset_of = |k: usize| if has_walk(k) { walk_of(k).min(walk_of(k + 1)) } else { 0.0 };
    // Where a street with a sidewalk meets a road without (a country lane,
    // say), the sidewalk runs on round the corner and tapers away to the
    // other road's edge, instead of stopping short.
    let tapers = |k: usize| n >= 3 && (walk_of(k) > 0.0) != (walk_of(k + 1) > 0.0) && j.mouths[k % n].way != Way::Rail && j.mouths[(k + 1) % n].way != Way::Rail;
    // The kerb line round corner k (the sidewalk's inner edge).
    let kerb = |k: usize| -> Vec<P> {
        if !tapers(k) {
            return j.corner(k, inset_of(k), N);
        }
        let w = walk_of(k).max(walk_of(k + 1));
        let (inner, outer) = (j.corner(k, w, N), j.corner(k, 0.0, N));
        (0..N)
            .map(|q| {
                let t = q as f32 / (N - 1) as f32;
                let t = if walk_of(k) > 0.0 { t } else { 1.0 - t };
                lerp(inner[q], outer[q], t)
            })
            .collect()
    };
    // Each street's height where it meets it, and round corner k (from
    // street k to the next) at its q'th point.
    let ys: Vec<f32> = j.mouths.iter().map(|mo| draw_y(plane.y(mo.at))).collect();
    let corner_y = |k: usize, q: usize| ys[k] + (ys[(k + 1) % n] - ys[k]) * q as f32 / (N - 1) as f32;
    let y = draw_y(plane.y(j.p));
    // The surface: a fan from the node round the kerb line.
    let mut ring: Vec<(P, f32)> = Vec::new();
    for (k, (mo, &ym)) in j.mouths.iter().zip(&ys).enumerate() {
        ring.push((mo.edge(mo.half() - mo.way.sidewalk(), false), ym));
        ring.extend(kerb(k).into_iter().enumerate().map(|(q, p)| (p, corner_y(k, q))));
    }
    for k in 0..ring.len() {
        let ((a, ya), (b, yb)) = (ring[k], ring[(k + 1) % ring.len()]);
        if dist(a, b) < 1e-4 {
            continue;
        }
        m.tri_out(at(j.p, y + ROAD_Y), at(a, ya + ROAD_Y), at(b, yb + ROAD_Y), col, at(j.p, y - 1.0));
    }
    // Sidewalks round the corners between streets that have them (and
    // tapering away into a road that doesn't).
    for k in 0..n {
        if !has_walk(k) && !tapers(k) {
            // A plain edge reaching into the ground (see `SKIRT`), as
            // the roads' own edges do.
            let edge = j.corner(k, 0.0, N);
            for q in 0..N - 1 {
                let (a, b, ya, yb) = (edge[q], edge[q + 1], corner_y(k, q), corner_y(k, q + 1));
                m.quad_out(at(a, ya - SKIRT), at(b, yb - SKIRT), at(b, yb + ROAD_Y), at(a, ya + ROAD_Y), col, at(j.p, y));
            }
            continue;
        }
        let inner = kerb(k);
        let outer = j.corner(k, 0.0, N);
        for q in 0..N - 1 {
            let (a, b, c, d) = (inner[q], inner[q + 1], outer[q + 1], outer[q]);
            let (y0, y1) = (corner_y(k, q), corner_y(k, q + 1));
            m.quad_out(at(a, y0 + kh), at(b, y1 + kh), at(c, y1 + kh), at(d, y0 + kh), walk, at(a, y0 + kh - 1.0));
            m.quad_out(at(a, y0 + ROAD_Y), at(b, y1 + ROAD_Y), at(b, y1 + kh), at(a, y0 + kh), darken(walk, 0.85), at(lerp(c, d, 0.5), y0));
            m.quad_out(at(d, y0 - SKIRT), at(c, y1 - SKIRT), at(c, y1 + kh), at(d, y0 + kh), darken(walk, 0.85), at(lerp(a, b, 0.5), y0));
        }
    }
    // Zebra crossings over each paved street into a busy junction.
    if j.mouths.len() >= 3 && surf == Surface::Asphalt {
        for (mo, &y) in j.mouths.iter().zip(&ys).filter(|(mo, _)| mo.way.sidewalk() > 0.0) {
            let hin = mo.half() - mo.way.sidewalk();
            let base = add(mo.at, mul(mo.along, 0.03));
            let n = 6;
            for st in 0..n {
                let o = -hin + 0.05 + (2.0 * hin - 0.1) * (st as f32 + 0.25) / n as f32;
                let a = Sec { p: base, d: mo.along, y, bed: Bed::Ground, ground: y };
                let b = Sec { p: add(base, mul(mo.along, 0.12)), ..a };
                strip(m, a, b, o, o + 0.045, MARK_Y, LINE);
            }
        }
    }
}

/// A sidewalk across the end of a street that stops.
fn dead_end(m: &mut Mesh, net: &Net, j: &Junction, y: f32) {
    let mo = &j.mouths[0];
    let g = net.segs[mo.end.seg];
    if g.way.sidewalk() == 0.0 {
        return;
    }
    let surf = seg_surface(&g);
    let walk = if surf == Surface::Dirt { BOARDWALK } else { SIDEWALK };
    let kh = if surf == Surface::Dirt { 0.012 } else { 0.02 };
    let a = Sec { p: mo.at, d: mo.along, y, bed: Bed::Ground, ground: y };
    let b = Sec { p: add(mo.at, mul(mo.along, g.way.sidewalk())), ..a };
    let h = g.way.half();
    strip(m, a, b, -h, h, kh, walk);
    face(m, a, b, h, -SKIRT, kh, walk, 1.0);
    face(m, a, b, -h, -SKIRT, kh, walk, -1.0);
    let hin = h - g.way.sidewalk();
    let (p0, p1) = (off(b.p, b.d, -hin), off(b.p, b.d, hin));
    m.quad_out(at(p0, y + ROAD_Y), at(p1, y + ROAD_Y), at(p1, y + kh), at(p0, y + kh), darken(walk, 0.85), at(mo.at, y));
    let (q0, q1) = (off(a.p, a.d, -h), off(a.p, a.d, h));
    m.quad_out(at(q0, y - SKIRT), at(q1, y - SKIRT), at(q1, y + kh), at(q0, y + kh), darken(walk, 0.85), at(b.p, y));
}

/// How worn each street looks, in tenths, for redrawing `wear` (it
/// changes a little every month; the streets themselves by `key`).
pub fn wear_key(g: &Game) -> u64 {
    let mut h: u64 = key(g);
    for s in &g.net.segs {
        h ^= (s.wear.clamp(0.0, 1.0) * 10.0) as u64;
        h = h.wrapping_mul(1099511628211);
    }
    h
}

/// The look of wear on the streets, drawn over them: a street a fifth
/// worn starts to fade (asphalt greys, macadam pales, dirt churns up), and
/// from a quarter worn the damage comes, more the worse it is: hollows and
/// puddles in dirt, setts missing, and on macadam and asphalt potholes,
/// cracks and darker patches where it has been mended. Repairs take it
/// away again.
pub fn wear(g: &Game) -> Mesh {
    let mut m = Mesh::new();
    let net = &g.net;
    if net.segs.iter().all(|x| x.wear < 0.2) {
        return m;
    }
    let (js, spans) = drawn_spans(net);
    let tapers = taper_ends(net, &js);
    for s in 0..net.segs.len() {
        let g0 = net.segs[s];
        let w = g0.wear.clamp(0.0, 1.0);
        if !g0.way.is_road() || w < 0.2 {
            continue;
        }
        let pr = net.profile(&g.map, s);
        let (t0, t1) = spans[s];
        let secs = sections(net, s, t0, t1, &pr, 0.125);
        if secs.len() < 2 || t1 - t0 < 1e-4 {
            continue;
        }
        let way = g0.way;
        let surf = seg_surface(&g0);
        let hin = way.half() - way.sidewalk();
        let med = way.median() * 0.5;
        let base = road_colour(surf, s);
        let f = ((w - 0.2) / 0.8).clamp(0.0, 1.0);
        let faded = match surf {
            Surface::Dirt => mix(base, with([0.47, 0.39, 0.28, 1.0], mat::DIRT), 0.6 * f),
            Surface::Setts => mix(base, with([0.44, 0.40, 0.37, 1.0], mat::SETTS), 0.6 * f),
            Surface::Macadam => mix(base, with([0.55, 0.53, 0.49, 1.0], mat::MACADAM), 0.7 * f),
            Surface::Asphalt => mix(base, with([0.52, 0.51, 0.49, 1.0], mat::ASPHALT), 0.75 * f),
        };
        // Damage, by surface: (colour, length, width) of one mark.
        let hole = |r: f32| -> (Rgba, f32, f32) {
            match surf {
                // Puddles in the hollows.
                Surface::Dirt if r < 0.5 => (with([0.40, 0.43, 0.46, 1.0], mat::PLAIN), 0.08 + 0.10 * r, 0.05 + 0.05 * r),
                Surface::Dirt => (with([0.36, 0.29, 0.20, 1.0], mat::DIRT), 0.14 + 0.10 * r, 0.06 + 0.04 * r),
                Surface::Setts => (with([0.40, 0.33, 0.24, 1.0], mat::DIRT), 0.07 + 0.06 * r, 0.05 + 0.04 * r),
                _ if r < 0.45 => (with([0.12, 0.12, 0.13, 1.0], mat::ASPHALT), 0.05 + 0.06 * r, 0.045 + 0.04 * r),
                _ => (with([0.20, 0.20, 0.22, 1.0], mat::ASPHALT), 0.12 + 0.14 * r, 0.08 + 0.07 * r),
            }
        };
        let crack = with([0.12, 0.12, 0.13, 1.0], mat::ASPHALT);
        let rut = with([0.38, 0.30, 0.21, 1.0], mat::DIRT);
        // Lanes either side of any median.
        let band = |r: f32| -> f32 {
            let room = (hin - med - 0.06).max(0.02);
            let o = med + 0.03 + room * r;
            if r * 1000.0 % 2.0 < 1.0 { o } else { -o }
        };
        let ends = if way.sidewalk() > 0.0 { (tapers.get(&(s, true)).copied(), tapers.get(&(s, false)).copied()) } else { (None, None) };
        let widths = shape(&secs, hin, way.half(), ends);
        let mut along = 0.0f32;
        for k in 0..secs.len() - 1 {
            let (a, c) = (secs[k], secs[k + 1]);
            let step = dist(a.p, c.p);
            if a.bed == Bed::Tunnel && c.bed == Bed::Tunnel {
                along += step;
                continue;
            }
            let (hia, hic) = (widths[k].0, widths[k + 1].0);
            if med > 0.0 {
                strip2(&mut m, a, c, (med, hia), (med, hic), ROAD_Y + 0.0008, faded);
                strip2(&mut m, a, c, (-hia, -med), (-hic, -med), ROAD_Y + 0.0008, faded);
            } else {
                strip2(&mut m, a, c, (-hia, hia), (-hic, hic), ROAD_Y + 0.0008, faded);
            }
            let id = s * 7919 + k;
            // Deep ruts in a worn dirt road.
            if surf == Surface::Dirt && w > 0.4 {
                let wob = |x: f32| 0.13 + 0.012 * (x * 2.3 + s as f32).sin();
                let (oa, oc) = (wob(along), wob(along + step));
                for side in [-1.0f32, 1.0] {
                    let (p0, p1, p2, p3) = (off(a.p, a.d, side * oa - 0.028), off(a.p, a.d, side * oa + 0.028), off(c.p, c.d, side * oc + 0.028), off(c.p, c.d, side * oc - 0.028));
                    let (ya, yc) = (a.y + ROAD_Y + 0.0022, c.y + ROAD_Y + 0.0022);
                    m.quad_out(at(p0, ya), at(p1, ya), at(p2, yc), at(p3, yc), rut, [p0[0], ya.min(yc) - 1.0, p0[1]]);
                }
            }
            if hash01(id, 21) < (w - 0.25) * 1.4 {
                let (col, len, wid) = hole(hash01(id, 22));
                let o = band(hash01(id, 23));
                let fpos = hash01(id, 24) * 0.6;
                let q = Sec { p: lerp(a.p, c.p, fpos), d: a.d, y: a.y + (c.y - a.y) * fpos, ..a };
                let e = Sec { p: add(q.p, mul(q.d, len)), ..q };
                strip(&mut m, q, e, o - wid * 0.5, o + wid * 0.5, MARK_Y + 0.0006, col);
            }
            // Cracks down macadam and asphalt.
            if matches!(surf, Surface::Macadam | Surface::Asphalt) && hash01(id, 25) < (w - 0.25) * 1.3 {
                let o = band(hash01(id, 26));
                let q = Sec { p: a.p, d: a.d, y: a.y, ..a };
                let e = Sec { p: add(q.p, mul(q.d, (0.6 + 0.8 * hash01(id, 27)) * step)), ..q };
                strip(&mut m, q, e, o - 0.006, o + 0.006, MARK_Y + 0.0006, crack);
            }
            along += step;
        }
    }
    m
}

/// A key that changes whenever the network does (to know when to redraw).
pub fn key(g: &Game) -> u64 {
    let mut h: u64 = 1469598103934665603;
    let mut mixk = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(1099511628211);
    };
    mixk(g.net.segs.len() as u64);
    for n in &g.net.nodes {
        mixk(n.p[0].to_bits() as u64);
        mixk(n.p[1].to_bits() as u64);
        mixk(n.elev.to_bits() as u64);
    }
    for l in &g.utilities.levees {
        mixk(l[0][0].to_bits() as u64 ^ ((l[1][1].to_bits() as u64) << 32));
    }
    for s in &g.net.segs {
        mixk(s.a as u64 ^ ((s.b as u64) << 20) ^ ((s.way as u64) << 40) ^ ((s.tram as u64) << 48) ^ ((s.sewer as u64) << 49) ^ ((s.paved as u64) << 50) ^ ((s.bus as u64) << 52) ^ ((s.bridge as u64) << 54) ^ ((s.tunnel as u64) << 59));
        let k = &s.kerb;
        mixk((k.style as u64) | (k.left as u64) << 2 | (k.right as u64) << 3 | (k.meters as u64) << 4);
        mixk(s.c[0][0].to_bits() as u64 ^ ((s.c[1][1].to_bits() as u64) << 32));
    }
    // Services: building one can grade the ground (an airport's field, a
    // fairground's pad and its retaining wall), so the ground and ways
    // are looked at again.
    // The ground reshaped (levelled, or that undone).
    mixk(g.map.ground.edits.0 as u64);
    mixk(g.services.len() as u64);
    for s in &g.services {
        mixk(s.kind as u64 ^ ((s.corners[0][0].to_bits() as u64) << 16) ^ ((s.corners[0][1].to_bits() as u64) << 40));
    }
    h
}

#[cfg(test)]
mod crossing_tests {
    use super::*;

    #[test]
    fn a_level_crossing_is_the_roads_own_outline_with_the_rails_through_it() {
        // Kyle: "where roads cross train tracks doesn't render right". The
        // planks stood square to the line whatever the road's angle, out
        // over the ballast beside an angled road and short of its corners,
        // the rails stopped at the edge, and a street ending on the line
        // had its dead end out on the rails.
        let mut g = Game::open(9);
        g.money = 1e7;
        g.net = Default::default();
        g.plots.clear();
        let (x, z) = (g.map.valley().0[0] + 20.0, g.map.valley().0[1] + 20.0);
        // On level ground: a graded railway climbing across a crossing
        // runs over its deck on its grade (`Net::grade_bed`).
        let y = g.map.height([x, z]);
        g.map.ground.height.v.iter_mut().for_each(|h| *h = y);
        assert_eq!(g.build_way(&straight([x, z], [x + 12.0, z]), Way::Rail, false).problem, None);
        let (c, s) = (50f32.to_radians().cos(), 50f32.to_radians().sin());
        let p = [x + 4.0, z];
        assert_eq!(g.build_way(&straight([p[0] - 2.5 * c, z - 2.5 * s], [p[0] + 2.5 * c, z + 2.5 * s]), Way::Street, false).problem, None);
        assert_eq!(g.build_way(&straight([x + 9.0, z + 3.0], [x + 9.0, z]), Way::Street, false).problem, None);
        let node = g.net.nearest_node(p, 0.05, |_| true).expect("the crossing's node");
        let xing = Crossing::at(&g.net, node).expect("a level crossing");
        let m = ways(&g);
        let ly = draw_y(g.net.node_y(&g.map, node));
        let (mut planks, mut through) = (0, 0);
        for (q, col) in m.positions.iter().zip(&m.colors) {
            let flat = [q[0], q[2]];
            if dist(flat, p) > 1.5 {
                continue;
            }
            let (_, v, r) = xing.uvr(flat);
            if *col == TIMBER {
                planks += 1;
                assert!(v.abs() <= BED + 1e-3 && r.abs() <= xing.half - xing.walk_w + 1e-3, "a plank at {flat:?} off the roadway ({v}, {r})");
            }
            if *col == STEEL {
                let raised = q[1] > ly + 0.03;
                // No rail stands up out of the deck; rails run flush across it.
                if raised {
                    assert!(!(v.abs() < BED - 1e-3 && r.abs() < xing.half - 1e-3), "a raised rail at {flat:?} on the crossing (v {v}, r {r}, y {} over the line; p {p:?})", q[1] - ly);
                } else if r.abs() <= xing.half - xing.walk_w + 1e-3 && v.abs() < 0.1 {
                    through += 1;
                }
            }
        }
        assert!(planks >= 16 && through >= 4, "{planks} {through}");
        // The street ending on the line stops clear of its bed.
        let (js, _) = drawn_spans(&g.net);
        let end = js.iter().find(|j| j.mouths.len() == 1 && dist(g.net.nodes[j.node].p, [x + 9.0, z]) < 0.05).expect("the street's end on the line");
        let mo = &end.mouths[0];
        for side in [-mo.half(), mo.half()] {
            let corner = add(mo.at, mul(left(mo.along), side));
            assert!((corner[1] - z).abs() >= BED, "its end at {corner:?} is on the railway's bed");
        }
    }

    #[test]
    fn rail_switches_suppress_overlapping_ties_and_add_hardware() {
        let mut g = Game::open(9);
        g.money = 1e7;
        g.net = Default::default();
        g.plots.clear();
        let (x, z) = (g.map.valley().0[0] + 20.0, g.map.valley().0[1] + 20.0);
        // Main east-west line, a diverging branch turnout at x+10, and a 4-way diamond at x+4.
        assert_eq!(g.build_way(&straight([x, z], [x + 28.0, z]), Way::Rail, false).problem, None);
        assert_eq!(g.build_way(&bent([x + 10.0, z], [x + 16.0, z], [x + 24.0, z + 5.0]), Way::Rail, false).problem, None);
        assert_eq!(g.build_way(&straight([x + 4.0, z - 6.0], [x + 4.0, z + 6.0]), Way::Rail, false).problem, None);
        let wb = WayBlocks::new(&g);
        assert_eq!(wb.switches.len(), 1, "one turnout switch detected");
        assert_eq!(wb.diamonds.len(), 1, "one 4-way rail diamond detected");
        let m = ways(&g);
        let diamond_p = [x + 4.0, z];
        let switch_p = [x + 10.0, z];
        let mut diamond_ties = 0usize;
        let mut switch_stand_verts = 0usize;
        for (q, col) in m.positions.iter().zip(&m.colors) {
            let flat = [q[0], q[2]];
            if *col == TIE && dist(flat, diamond_p) < BED * 0.9 {
                diamond_ties += 1;
            }
            if dist(flat, switch_p) < 1.2 && q[1] > draw_y(g.net.node_y(&g.map, wb.switches[0].node)) + 0.14 {
                switch_stand_verts += 1;
            }
        }
        assert_eq!(diamond_ties, 0, "no wooden ties inside the 4-way rail diamond");
        assert!(switch_stand_verts >= 8, "switch stand mast & target vane present at turnout");
    }

    #[test]
    fn all_eight_bridge_styles_and_tunnel_portals_build_clean_geometry() {
        use era_world::game::WayOpts;
        use era_world::net::BridgeKind;
        // Build a canyon map for all 8 bridge types and a ridge map for tunnels.
        for &bk in &BridgeKind::CHOICES {
            let mut g = Game::flat(3, [64.0, 64.0]);
            g.money = 1e9;
            g.year_set(bk.from_year().max(1960));
            let h = &mut g.map.ground.height;
            for j in 0..h.ny {
                for i in 0..h.nx {
                    let x = i as f32 * h.step;
                    let drop = 2.0 * (-((x - 32.0) / 3.4).powi(2)).exp();
                    h.set(i, j, 3.0 - drop);
                }
            }
            let plan = g.build_way_opts(
                &straight([12.0, 32.0], [52.0, 32.0]),
                Way::Street,
                WayOpts { bridge: bk, ..Default::default() },
            );
            assert_eq!(plan.problem, None, "{bk:?}: {:?}", plan.problem);
            let m = ways(&g);
            assert!(!m.positions.is_empty(), "{bk:?} produced empty mesh");
            assert!(m.positions.iter().all(|p| p.iter().all(|v| v.is_finite())), "{bk:?} has non-finite vertex");
        }
        // Tunnel portals over a steep ridge.
        let mut g = Game::flat(4, [64.0, 64.0]);
        g.money = 1e9;
        g.year_set(1940);
        let h = &mut g.map.ground.height;
        for j in 0..h.ny {
            for i in 0..h.nx {
                let x = i as f32 * h.step;
                let rise = 3.2 * (-((x - 32.0) / 3.0).powi(2)).exp();
                h.set(i, j, 1.0 + rise);
            }
        }
        let plan = g.build_way(&straight([12.0, 32.0], [52.0, 32.0]), Way::Street, false);
        assert_eq!(plan.problem, None);
        assert!(plan.tunnel > 3.0);
        let m = ways(&g);
        assert!(m.positions.iter().all(|p| p.iter().all(|v| v.is_finite())));
        // Dark tunnel void interior quads present near the portal openings.
        let void_verts = m.colors.iter().filter(|&&c| c[0] < 0.05 && c[1] < 0.05 && c[2] < 0.06).count();
        assert!(void_verts >= 16, "expected dark tunnel bore quads at both portals, got {void_verts}");
    }
}
