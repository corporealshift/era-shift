//! `--play-video`: a scripted game from scratch, paced to be watched and
//! recorded (run under Godot's movie maker: `--resolution 1280x768
//! --write-movie out.avi --fixed-fps 30`; at 960x576 its clicks miss the
//! streets). The menu, a new town on valley 1, streets drawn one by
//! one, a depot, a few services, zoning, then thirty-five years of growth
//! (a power plant by the mills once plants come, a park among the homes,
//! streets as the plots run out) while the camera circles, and quit.

use super::*;
use era_world::geom::{add, straight};
use era_world::net::Way;
use era_world::plots::Zone;
use era_world::services::Service;

/// The streets, in valley coordinates (from the corner of the valley), in the order drawn:
/// the first five at the start, then new blocks south of the main street,
/// then east and north (any the ground won't take are passed over).
const STREETS: &[[f32; 4]] = &[
    [14.5, 40.4, 46.0, 40.4],
    [22.0, 28.0, 22.0, 40.4],
    [34.0, 28.0, 34.0, 40.4],
    [46.0, 28.0, 46.0, 40.4],
    [17.0, 34.0, 46.0, 34.0],
    [22.0, 40.4, 22.0, 46.0],
    [34.0, 40.4, 34.0, 46.0],
    [46.0, 40.4, 46.0, 46.0],
    [22.0, 46.0, 46.0, 46.0],
    [22.0, 28.0, 46.0, 28.0],
    [46.0, 34.0, 58.0, 34.0],
    [46.0, 40.4, 58.0, 40.4],
    [58.0, 28.0, 58.0, 46.0],
    [46.0, 46.0, 58.0, 46.0],
    [22.0, 22.0, 46.0, 22.0],
    [22.0, 22.0, 22.0, 28.0],
    [34.0, 22.0, 34.0, 28.0],
    [46.0, 22.0, 46.0, 28.0],
    [22.0, 46.0, 22.0, 52.0],
    [34.0, 46.0, 34.0, 52.0],
    [22.0, 52.0, 46.0, 52.0],
];
const FIRST_STREETS: usize = 5;

/// Services as the town grows: (kind, people first needed, money in hand).
/// The power plant waits for plants to come (1895) and goes by the mills;
/// the park goes among the homes.
const SERVICES: [(Service, u32, f64); 6] = [
    (Service::Police, 250, 4000.0),
    (Service::Power, 300, 5000.0),
    (Service::School, 400, 5000.0),
    (Service::Park, 500, 3000.0),
    (Service::Fire, 600, 6000.0),
    (Service::Power, 1400, 7000.0),
];

/// The middle of the town, and where the shops go (valley coordinates).
const MID: P = [30.0, 34.0];
const MAIN: P = [30.0, 40.4];

enum Act {
    Wait(u32),
    Key(Key),
    /// Draw a street: click, sweep the cursor along, click.
    Street(P, P),
    /// Choose a service and click it in.
    Service(Service, P),
    Zone(Zone, Vec<usize>),
    /// Let the years go by until this week, playing as they pass.
    Grow(u32),
    Quit,
}

type P = [f32; 2];

pub(crate) struct Video {
    acts: Vec<Act>,
    /// Frames into the current act.
    t: u32,
    pub frame: u32,
    planned: bool,
    /// The next street of STREETS to draw, and services built.
    next_street: usize,
    services: usize,
    last_street: u32,
    /// A service clicked in: what, where, and how many stood before.
    pending: Option<(Service, P, usize)>,
    /// The network's size when a street began.
    segs_before: usize,
}

impl Video {
    pub fn new() -> Video {
        Video { acts: Vec::new(), t: 0, frame: 0, planned: false, next_street: FIRST_STREETS, services: 0, last_street: 0, pending: None, segs_before: 0 }
    }
}

/// A point in valley coordinates on the map.
fn v(g: &Game, p: P) -> P {
    add(p, g.map.valley().0)
}

/// Unzoned plots joined to the roads, nearest `p` first.
fn open_plots(g: &Game, p: P) -> Vec<usize> {
    let mut ks: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].zone.is_none() && g.plots[k].building.is_none()).collect();
    ks.sort_by(|&a, &b| d2(g.plots[a].centre, p).total_cmp(&d2(g.plots[b].centre, p)));
    ks
}

/// Where a service of this kind can go: the empty plot (zoned or not)
/// nearest `p` that takes it.
fn service_spot(g: &Game, s: Service, p: P) -> Option<P> {
    let mut ks: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].building.is_none()).collect();
    ks.sort_by(|&a, &b| d2(g.plots[a].centre, p).total_cmp(&d2(g.plots[b].centre, p)));
    ks.into_iter().take(60).map(|k| g.plots[k].centre).find(|&q| g.clone().build_service(s, q).is_ok())
}

fn depot_of(g: &Game) -> P {
    g.services.iter().find(|s| s.kind == Service::FreightDepot).map(|s| s.centre()).unwrap_or(v(&g, MID))
}

impl EraCity {
    /// The start: the first streets, a depot and the first zoning, each
    /// tried first on a copy of the game so that every click works.
    fn video_plan(&mut self) {
        let Some(g0) = self.free.as_ref() else { return };
        let mut g = g0.clone();
        let mut acts = vec![Act::Wait(20), Act::Key(Key::KEY_2)];
        for s in &STREETS[..FIRST_STREETS] {
            let (a, b) = (v(&g, [s[0], s[1]]), v(&g, [s[2], s[3]]));
            if g.build_way(&straight(a, b), Way::Street, false).problem.is_none() {
                acts.push(Act::Street(a, b));
            }
        }
        acts.push(Act::Wait(15));
        let spot = tutorial::depot_spot(&g, v(&g, MID));
        godot_print!("[play-video] depot spot {spot:?}");
        if let Some(d) = spot {
            g.build_service(Service::FreightDepot, d).ok();
            acts.push(Act::Service(Service::FreightDepot, d));
        }
        let depot = depot_of(&g);
        let mills: Vec<usize> = open_plots(&g, depot).into_iter().take(6).collect();
        let shops: Vec<usize> = open_plots(&g, v(&g, MAIN)).into_iter().filter(|k| !mills.contains(k)).take(3).collect();
        let homes: Vec<usize> = open_plots(&g, v(&g, [24.0, 30.0])).into_iter().filter(|k| !mills.contains(k) && !shops.contains(k)).take(14).collect();
        acts.extend([Act::Key(Key::KEY_9), Act::Zone(Zone::Ind, mills), Act::Key(Key::KEY_8), Act::Zone(Zone::Com, shops), Act::Key(Key::KEY_7), Act::Zone(Zone::Res, homes)]);
        acts.extend([Act::Wait(30), Act::Key(Key::SPACE), Act::Grow(12 * 35 + 6), Act::Wait(90), Act::Quit]);
        godot_print!("[play-video] start: {} streets, money left ${:.0}", acts.iter().filter(|a| matches!(a, Act::Street(..))).count(), g.money);
        if let Some(vd) = self.video.as_mut() {
            vd.acts = acts;
        }
    }

    /// Every four months of growth, play as a careful player would: zone
    /// what the town wants, draw the next street when the plots run out,
    /// add a service once there are people for it and money to pay.
    fn video_adapt(&mut self, vd: &mut Video) -> Vec<Act> {
        let Some(g) = free_mut!(self) else { return Vec::new() };
        let st = g.town.stats.clone();
        let mut out = Vec::new();
        if let Some(&(s, pop, cash)) = SERVICES.get(vd.services) {
            let near = match s {
                Service::Power => depot_of(g),
                Service::Park => v(&g, [24.0, 30.0]),
                _ => v(&g, MID),
            };
            if st.pop >= pop && g.money >= cash {
                if let Some(p) = service_spot(g, s, near) {
                    vd.services += 1;
                    out.push(Act::Service(s, p));
                    out.push(Act::Key(Key::KEY_7));
                    return out;
                }
            }
        }
        let depot = depot_of(g);
        let mut zoned = 0;
        let mut order = [(0, st.demand[0], Zone::Res), (1, st.demand[1], Zone::Com), (2, st.demand[2], Zone::Ind)];
        order.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (i, d, z) in order {
            if d <= 0.25 {
                continue;
            }
            let near = [v(&g, [24.0, 30.0]), v(&g, MAIN), depot][i];
            let ks: Vec<usize> = open_plots(g, near).into_iter().take(if z == Zone::Res { 4 } else { 2 }).collect();
            for k in ks {
                if g.zone_plot(k, Some(z)).is_some() {
                    zoned += 1;
                }
            }
        }
        let _ = zoned;
        // Room to grow: the next street every fifteen months or so, if it
        // can be paid for.
        if g.week >= 60 && g.week >= vd.last_street + 15 && g.money > 3000.0 {
            vd.last_street = g.week;
            while let Some(s) = STREETS.get(vd.next_street) {
                vd.next_street += 1;
                let (a, b) = (v(&g, [s[0], s[1]]), v(&g, [s[2], s[3]]));
                if g.clone().build_way(&straight(a, b), Way::Street, false).problem.is_none() {
                    out.extend([Act::Key(Key::KEY_2), Act::Street(a, b), Act::Key(Key::KEY_7)]);
                    break;
                }
            }
        }
        out
    }

/// Every frame of --play-video.
    pub(crate) fn video_step(&mut self) {
        let Some(mut v) = self.video.take() else { return };
        v.frame += 1;
        let f = v.frame;
        // The first two seconds on the menu, then a new town.
        if f == 60 {
            self.hide_menu();
            self.start_game(tutorial::TUTORIAL_SEED);
            self.tod = 14.0;
            self.day_cycle = false;
            if let Some(p) = self.side.as_mut() {
                p.set_visible(false);
            }
        }
        if f <= 60 {
            self.video = Some(v);
            return;
        }
        if !v.planned {
            v.planned = true;
            self.video = Some(v);
            self.video_plan();
            v = self.video.take().unwrap();
        }
        // The camera: over the town, circling slowly once time runs.
        let growing = self.free.as_ref().is_some_and(|g| g.week > 0);
        let centre = add([34.0, 37.0], self.valley());
        let y = self.free.as_ref().map(|g| era_art::freeworld::surface_y(&g.map, centre[0], centre[1])).unwrap_or(0.0);
        self.target = Vector3::new(centre[0], y, centre[1]);
        if growing {
            self.yaw += 0.0025;
            self.dist = (self.dist - 0.01).max(46.0);
            self.pitch = (self.pitch - 0.0005).max(0.75);
        } else {
            (self.yaw, self.pitch, self.dist) = (0.25, 0.95, 50.0);
        }
        let Some(act) = v.acts.first() else {
            self.video = Some(v);
            return;
        };
        let t = v.t;
        let next = match act {
            Act::Wait(n) => t >= *n,
            Act::Key(k) => {
                self.push_key(*k);
                true
            }
            Act::Street(a, b) => {
                const N: u32 = 22;
                if t == 0 {
                    v.segs_before = self.free.as_ref().map(|g| g.net.segs.len()).unwrap_or(0);
                    self.free_click(*a, false);
                } else if t <= N {
                    let f = t as f32 / N as f32;
                    let at = self.free_screen([a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]);
                    let mut m = InputEventMouseMotion::new_gd();
                    m.set_position(at);
                    m.set_global_position(at);
                    self.push(m.upcast());
                } else if t == N + 4 {
                    self.free_click(*b, false);
                } else if t == N + 8 && !self.free_pts.is_empty() {
                    // Done with this street: Esc ends the run, as a player
                    // would, so the next starts afresh (unless it ended by
                    // itself on a road: then Esc would open the menu).
                    self.push_key(Key::ESCAPE);
                } else if t == N + 12 {
                    // The circling camera can put an end under the
                    // toolbar or off the screen, and the clicks miss: then
                    // lay it as the clicks meant.
                    if let Some(g) = free_mut!(self)
                        && g.net.segs.len() == v.segs_before
                    {
                        let r = g.build_way(&straight(*a, *b), Way::Street, false);
                        godot_print!("[play-video] street {a:?} to {b:?} laid directly: {:?}", r.problem);
                    }
                }
                t >= N + 14
            }
            Act::Service(s, p) => {
                if t == 0 {
                    self.free_zone = None;
                    self.free_way = Way::Street;
                    self.free_service = Some(*s);
                } else if t == 12 {
                    // Find the spot again on the town as it now stands (the
                    // streets were snapped as they were drawn).
                    let g = self.free.as_ref().unwrap();
                    let q = if matches!(*s, Service::Depot | Service::FreightDepot) { tutorial::depot_spot(g, *p) } else { service_spot(g, *s, *p) };
                    let n = g.services.len();
                    self.free_click(q.unwrap_or(*p), false);
                    if let Some(q) = q {
                        v.pending = Some((*s, q, n));
                    }
                } else if t == 20 {
                    // Picking the ground by the embankment can land a hair
                    // off: then build where the click was meant.
                    if let (Some((s, q, n)), Some(g)) = (v.pending.take(), free_mut!(self)) {
                        if g.services.len() == n {
                            let _ = g.build_service(s, q);
                        }
                    }
                } else if t == 30 {
                    let said = self.toast.as_ref().map(|l| l.get_text().to_string()).unwrap_or_default();
                    godot_print!("[play-video] {} at {:?}: {} services; {said}", s.name(), p, self.free.as_ref().map(|g| g.services.len()).unwrap_or(0));
                }
                t >= 40
            }
            Act::Zone(z, ks) => {
                // A plot every other frame, as if painted.
                if t % 2 == 0 {
                    if let (Some(&k), Some(g)) = (ks.get((t / 2) as usize), free_mut!(self)) {
                        g.zone_plot(k, Some(*z));
                    }
                }
                t / 2 >= ks.len() as u32 + 10
            }
            Act::Grow(m) => {
                let m = *m;
                if t > 0 && t % 36 == 0 {
                    let more = self.video_adapt(&mut v);
                    if !more.is_empty() {
                        // Do them first; the growing goes on after.
                        v.t = 0;
                        for (k, a) in more.into_iter().enumerate() {
                            v.acts.insert(k, a);
                        }
                        self.video = Some(v);
                        return;
                    }
                }
                if let Some(g) = self.free.as_ref() {
                    if g.offers.open.is_some() {
                        self.decline_offer();
                    }
                }
                let g = self.free.as_ref().unwrap();
                if t % 108 == 0 {
                    let l = &g.history.ledger;
                    godot_print!("[play-video] {}: {} people, {} jobs, ${:.0} (in {:.0} out {:.0}), {} segs, {} services, {} zoned, {} built", era_world::finance::month_name(g.week), g.population(), g.town.stats.jobs, g.money, l.income(), l.expenses(), g.net.segs.len(), g.services.len(), g.plots.iter().filter(|p| p.zone.is_some()).count(), g.plots.iter().filter(|p| p.building.is_some()).count());
                }
                // A month every 9 frames (0.3 s at 30 fps), on through
                // the pauses an offer or a warning brings.
                self.speed = 5;
                if g.week >= m || g.credit.collapsed.is_some() {
                    self.speed = 0;
                    true
                } else {
                    false
                }
            }
            Act::Quit => {
                if let Some(g) = self.free.as_ref() {
                    godot_print!("[play-video] {} at {}: {} people, ${:.0}", era_world::finance::month_name(g.week), f, g.population(), g.money);
                    // --video-save FILE: the town it ends with, for screenshots.
                    let args: Vec<String> = std::env::args().collect();
                    if let Some(path) = args.iter().position(|a| a == "--video-save").and_then(|i| args.get(i + 1)) {
                        match std::fs::write(path, g.encode()) {
                            Ok(()) => godot_print!("[play-video] saved to {path}"),
                            Err(e) => godot_print!("[play-video] --video-save {path}: {e}"),
                        }
                    }
                }
                self.base().get_tree().quit();
                false
            }
        };
        if next {
            v.acts.remove(0);
            v.t = 0;
        } else {
            v.t += 1;
        }
        self.video = Some(v);
    }
}

fn d2(a: P, b: P) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}
