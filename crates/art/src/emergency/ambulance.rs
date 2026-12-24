//! The hospitals' ambulances (Kyle: "Ambulances when there's a hospital").
//! A staffed hospital keeps one or two by its door. Every little while one
//! goes out, its bell or siren going, to somebody taken ill (where there's
//! sickness about, first of all, or a fire); its attendants carry a
//! stretcher to the door and bring them out on it, and it races back,
//! where they're carried in. Horse-drawn to begin with, then motor vans, a
//! long low car after the war, and today's boxes.

use super::*;
use crate::models::{horse_frame, ped_cycle, HORSE_AMBULANCE};

/// How fast the attendants walk, and how long they're indoors.
const WALK: f32 = 0.10;
const INDOORS: f32 = 2.4;
/// How far behind an ambulance's middle its doors open, for the stretcher.
const BEHIND: f32 = 0.27;

#[derive(Clone, Debug, PartialEq)]
enum Doing {
    /// By the hospital's door, till the next call.
    Waiting { left: f32 },
    ToPatient,
    /// The stretcher's out to the door, and back with the patient.
    Fetching { t: f32 },
    ToHospital,
    /// Carrying them in, and back with the stretcher.
    Unloading { t: f32 },
}

/// The way the stretcher goes: from the ambulance to a door.
#[derive(Clone, Copy, Debug)]
struct Door {
    at: P,
    y: f32,
}

#[derive(Clone, Debug)]
pub(super) struct Ambulance {
    /// Which hospital it's from: the middle of its front, and which of its
    /// ambulances it is.
    home: P,
    slot: u8,
    /// The hospital's door, and the patient's.
    ward: Door,
    call: Door,
    doing: Doing,
    seg: usize,
    fwd: bool,
    s: f32,
    stop_s: f32,
    path: Vec<Leg>,
    /// How far it's gone (the horse's legs), and since it was made.
    gone: f32,
    phase: f32,
    curb: f32,
    /// Turning about in the street: from where, heading which way, and
    /// how far through it is.
    turn: Option<(P, P, f32)>,
}

/// Which ambulance a year has: 0..3 a motor one (`Model::Ambulance`), none
/// a horse-drawn one.
fn motor(year: i32) -> Option<u8> {
    match year {
        ..1912 => None,
        1912..1948 => Some(0),
        1948..1978 => Some(1),
        _ => Some(2),
    }
}

/// How long the stretcher takes to a door `far` away and back again.
fn errand(far: f32) -> f32 {
    2.0 * far / WALK + INDOORS + 1.6
}

impl Ambulance {
    fn busy(&self) -> bool {
        !matches!(self.doing, Doing::Waiting { .. })
    }
    /// Its bell or siren going.
    pub(super) fn sounding(&self) -> bool {
        matches!(self.doing, Doing::ToPatient | Doing::ToHospital)
    }
    /// Where it is on the road (drawn in to the curb as it stops), heading
    /// which way, and how high.
    fn stands(&self, tracks: &[Track]) -> (P, P, f32) {
        let tr = &tracks[self.seg];
        let lane = tr.lanes(self.fwd).saturating_sub(1);
        let (p, d, y) = tr.pose(self.fwd, lane, self.s);
        let p = add(p, mul(right(d), out_of_lane(tr, lane, self.curb)));
        let Some((q, e, t)) = self.turn else { return (p, d, y) };
        // Out ahead, round, and back past where it was.
        let t = t * t * (3.0 - 2.0 * t);
        let (a, b) = (add(q, mul(e, 0.42)), sub(p, mul(d, 0.42)));
        let u = 1.0 - t;
        let at = add(add(mul(q, u * u * u), mul(a, 3.0 * u * u * t)), add(mul(b, 3.0 * u * t * t), mul(p, t * t * t)));
        let to = add(add(mul(sub(a, q), u * u), mul(sub(b, a), 2.0 * u * t)), mul(sub(p, b), t * t));
        (at, if dot(to, to) > 1e-9 { norm(to) } else { d }, y)
    }
    /// Off along a route, turning about first if that's the other way.
    fn set_off(&mut self, tracks: &[Track], (fwd, s, path, stop_s): (bool, f32, Vec<Leg>, f32), doing: Doing) {
        let (p, d, _) = self.stands(tracks);
        self.turn = (fwd != self.fwd).then_some((p, d, 0.0));
        (self.fwd, self.s, self.path, self.stop_s) = (fwd, s, path, stop_s);
        self.doing = doing;
    }
    /// Where it's stopped (none while it's turning about).
    pub(super) fn at(&self) -> Option<(usize, bool, f32)> {
        self.turn.is_none().then_some((self.seg, self.fwd, self.s))
    }
    /// Where it is, heading which way.
    pub(super) fn going(&self, tracks: &[Track]) -> Option<(P, P)> {
        (self.seg < tracks.len()).then(|| self.stands(tracks)).map(|(p, d, _)| (p, d))
    }
    /// The stretcher's way from its doors to a door.
    fn way(&self, tracks: &[Track], door: P) -> [P; 3] {
        let (p, d, _) = self.stands(tracks);
        let side = if dot(right(d), sub(door, p)) >= 0.0 { right(d) } else { left(d) };
        let back = add(p, mul(d, -BEHIND));
        [back, add(back, mul(side, 0.12)), door]
    }
}

fn long(way: &[P; 3]) -> f32 {
    dist(way[0], way[1]) + dist(way[1], way[2])
}

impl Emergency {
    pub(super) fn update_ambulances(&mut self, g: &Game, tracks: &[Track], dt: f32) {
        // Those there should be: one a hospital, two from the larger.
        let mut want: Vec<(P, u8, Door)> = Vec::new();
        for s in g.services.iter().filter(|s| s.kind == Service::Hospital && s.staff > 0) {
            let front = lerp(s.corners[0], s.corners[1], 0.5);
            let square = s.squares();
            let c = square.first().copied().unwrap_or(s.centre());
            let at = add(c, mul(s.face, 0.42 * s.kind.depth().min(1.0)));
            let door = Door { at, y: draw_y(g.map.height(at)) };
            for slot in 0..if s.size > 0 { 2 } else { 1 } {
                want.push((front, slot, door));
            }
        }
        self.ambulances.retain(|u| want.iter().any(|w| w.1 == u.slot && dist(w.0, u.home) < 0.05));
        for (home, slot, ward) in want {
            if self.ambulances.iter().any(|u| u.slot == slot && dist(u.home, home) < 0.05) {
                continue;
            }
            let Some((seg, s_a)) = home_curb(tracks, home, slot) else { continue };
            let (left, phase) = (3.0 + 9.0 * self.rand() + 12.0 * slot as f32, 9.0 * self.rand());
            // (On the hospital's side of the street.)
            let (c, d) = tracks[seg].centre(s_a);
            let fwd = dot(right(d), sub(ward.at, c)) >= 0.0;
            let len = tracks[seg].len();
            let s = if fwd { s_a } else { len - s_a };
            self.ambulances.push(Ambulance { home, slot, ward, call: ward, doing: Doing::Waiting { left }, seg, fwd, s, stop_s: s, path: Vec::new(), gone: 0.0, phase, curb: 1.0, turn: None });
        }

        let horse = motor(g.year()).is_none();
        for i in 0..self.ambulances.len() {
            let (r0, r1) = (self.rand(), self.rand());
            // Somebody ill: found only when one's due out.
            let mut u = self.ambulances[i].clone();
            u.phase += dt;
            let stopped = !u.sounding();
            // (In to the curb as it stops.)
            let near = u.path.is_empty() && (u.stop_s - u.s) < 0.35;
            u.curb += (if stopped || near { 1.0 } else { -1.0 } - u.curb) * (dt * 4.0).min(1.0);
            match &mut u.doing {
                Doing::Waiting { left } => {
                    *left -= dt;
                    if *left <= 0.0 {
                        *left = 6.0;
                        if let Some((call, to)) = self.patient(g, tracks, u.home, r0) {
                            let len = tracks[u.seg].len();
                            let from = (u.seg, if u.fwd { u.s } else { len - u.s });
                            if let Some(route) = route_roads(g, tracks, from, to) {
                                u.call = call;
                                u.set_off(tracks, route, Doing::ToPatient);
                            }
                        }
                    }
                }
                Doing::ToPatient | Doing::ToHospital => {
                    let to_patient = u.doing == Doing::ToPatient;
                    if let Some((_, _, t)) = &mut u.turn {
                        *t += dt / 2.0;
                        u.gone += 0.5 * dt;
                        if *t >= 1.0 {
                            u.turn = None;
                        }
                        self.ambulances[i] = u;
                        continue;
                    }
                    // (Slowing as it pulls in.)
                    let left = if u.path.is_empty() { u.stop_s - u.s } else { 1.0 };
                    let pace = if horse { 1.25 } else { 2.2 } * (0.25 + 1.5 * left).min(1.0);
                    u.gone += pace * dt;
                    if advance_along_path(tracks, &mut u.seg, &mut u.fwd, &mut u.s, &mut u.path, u.stop_s, pace * dt) {
                        // Turning about to stop on the door's side of the
                        // street, not to carry anybody across it.
                        let (p, d, _) = u.stands(tracks);
                        let door = if to_patient { u.call.at } else { u.ward.at };
                        if dot(right(d), sub(door, p)) < 0.0 && tracks[u.seg].lanes(!u.fwd) > 0 {
                            let s = tracks[u.seg].len() - u.s;
                            let doing = u.doing.clone();
                            u.set_off(tracks, (!u.fwd, s, Vec::new(), s), doing);
                        } else {
                            u.doing = if to_patient { Doing::Fetching { t: 0.0 } } else { Doing::Unloading { t: 0.0 } };
                        }
                    }
                }
                Doing::Fetching { t } => {
                    *t += dt;
                    if *t > errand(long(&u.way(tracks, u.call.at))) {
                        let len = tracks[u.seg].len();
                        let from = (u.seg, if u.fwd { u.s } else { len - u.s });
                        match home_curb(tracks, u.home, u.slot).and_then(|to| route_roads(g, tracks, from, to)) {
                            Some(route) => u.set_off(tracks, route, Doing::ToHospital),
                            // (The way back's gone: it'll be sent out anew.)
                            None => {
                                u.home = [f32::MAX, 0.0];
                            }
                        }
                    }
                }
                Doing::Unloading { t } => {
                    *t += dt;
                    if *t > errand(long(&u.way(tracks, u.ward.at))) {
                        let sick = g.plots.iter().filter(|p| p.st.sick > 0).take(6).count() as f32;
                        u.doing = Doing::Waiting { left: (10.0 + 22.0 * r1) / (1.0 + 0.5 * sick) };
                    }
                }
            }
            self.ambulances[i] = u;
        }
        self.ambulances.retain(|u| u.home[0] < f32::MAX);
    }

    /// Someone to fetch, within reach of a hospital: their door, and where
    /// on the road to stop for it.
    fn patient(&self, g: &Game, tracks: &[Track], from: P, r: f32) -> Option<(Door, (usize, f32))> {
        let spots: Vec<(usize, f32)> = g
            .plots
            .iter()
            .enumerate()
            .filter_map(|(k, p)| {
                let b = p.building.filter(|b| !b.ruin && !b.abandoned && b.occ > 0)?;
                let far = dist(p.centre, from);
                if !(1.6..28.0).contains(&far) {
                    return None;
                }
                let ill = if p.st.sick > 0 { 12.0 } else { 0.0 } + if b.fire > 0 { 6.0 } else { 0.0 };
                Some((k, (1.0 + ill) / (4.0 + far)))
            })
            .collect();
        let mut pick = r * spots.iter().map(|s| s.1).sum::<f32>();
        let &(k, _) = spots.iter().find(|s| {
            pick -= s.1;
            pick <= 0.0
        })?;
        let p = &g.plots[k];
        let front = lerp(p.front[0], p.front[1], 0.5);
        let at = lerp(front, p.centre, 0.3);
        if self.ambulances.iter().any(|u| u.busy() && dist(u.call.at, at) < 0.8) {
            return None;
        }
        // (Stopping short of the door, to open its own doors by it.)
        let (seg, s) = nearest_road_point(tracks, front, 3.0)?;
        let len = tracks[seg].len();
        Some((Door { at, y: draw_y(g.map.height(at)) }, (seg, s.clamp(0.3_f32.min(0.5 * len), (len - 0.3).max(0.5 * len)))))
    }

    pub(crate) fn ambulance_at(&self, tracks: &[Track]) -> Option<P> {
        Some(self.ambulances.iter().find(|u| u.busy())?.going(tracks)?.0)
    }

    /// Every ambulance, its lights, and its crew with the stretcher.
    pub(super) fn draw_ambulances(&self, tracks: &[Track], year: i32, in_tunnel: impl Fn(P) -> bool, out: &mut Vec<Instance>) {
        let era = motor(year);
        for u in self.ambulances.iter().filter(|u| u.seg < tracks.len()) {
            let (p, d, y) = u.stands(tracks);
            if in_tunnel(p) {
                continue;
            }
            let yaw = d[0].atan2(d[1]);
            let going = u.sounding();
            let model = match era {
                Some(k) => Model::Ambulance(k),
                None => Model::Ambulance(HORSE_AMBULANCE + horse_frame(u.gone / 0.20, going)),
            };
            let mut van = Instance::new(model, [p[0], y + 0.006, p[1]], yaw);
            van.pitch = tracks[u.seg].climb(u.fwd, u.s).atan();
            van.lamps = if going { 0 } else { scene::BRAKE };
            out.push(van);
            if going && let Some(k @ 1..) = era {
                let on = ((u.phase * 22.0).sin() * 0.5 + 0.5).powf(0.5);
                if on > 0.25 {
                    let turn = if ((u.phase * 7.0) as i32) % 2 == 0 { -1.0 } else { 1.0 };
                    let (ahead, side, up) = if k == 1 { (0.020, 0.0, 0.150) } else { (0.034, 0.028 * turn, 0.168) };
                    let q = add(add(p, mul(d, ahead)), mul(right(d), side));
                    let mut flash = Instance::new(Model::SirenFlash(0), [q[0], y + up, q[1]], yaw);
                    flash.scale = [0.8 + 0.5 * on; 3];
                    out.push(flash);
                }
            }
            // The stretcher: empty one way, someone on it the other.
            let (t, door, brings) = match u.doing {
                Doing::Fetching { t } => (t, u.call, true),
                Doing::Unloading { t } => (t, u.ward, false),
                _ => continue,
            };
            let way = u.way(tracks, door.at);
            let far = long(&way);
            let walk = far / WALK;
            let (s, back) = match t - 0.8 {
                t if t < 0.0 => (0.0, false),
                t if t < walk => (t * WALK, false),
                t if t < walk + INDOORS => continue,
                t => ((far - (t - walk - INDOORS) * WALK).max(0.0), true),
            };
            let at = |s: f32| {
                let first = dist(way[0], way[1]);
                if s < first { lerp(way[0], way[1], s / first) } else { lerp(way[1], way[2], ((s - first) / dist(way[1], way[2]).max(1e-4)).min(1.0)) }
            };
            let (a, b) = (at((s - 0.05).max(0.0)), at((s + 0.05).min(far)));
            let q = lerp(a, b, 0.5);
            let h = if back { sub(a, b) } else { sub(b, a) };
            let dress = match year {
                ..1946 => 0,
                1946..1978 => 1,
                _ => 2,
            };
            let step = (s / ped_cycle(0)).rem_euclid(1.0);
            let step = if back { 1.0 - step } else { step };
            let frame = (step * PED_FRAMES as f32) as u8 % PED_FRAMES;
            let laden = back == brings;
            let lift = y + 0.012 + (door.y + 0.004 - y - 0.012) * (s / far.max(1e-4));
            out.push(Instance::new(Model::Bearers((dress * 2 + u8::from(laden)) * PED_FRAMES + frame), [q[0], lift, q[1]], h[0].atan2(h[1])));
        }
    }
}

/// Where by the hospital one waits: by its door, the second behind the
/// first.
fn home_curb(tracks: &[Track], home: P, slot: u8) -> Option<(usize, f32)> {
    let (seg, s) = nearest_road_point(tracks, home, 4.5)?;
    let len = tracks[seg].len();
    Some((seg, (s + 0.12 - 0.46 * slot as f32).clamp(0.2_f32.min(0.5 * len), (len - 0.2).max(0.5 * len))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::freetraffic::FreeTraffic;
    use era_world::net::Way;
    use era_world::plots::{BKind, Building};

    fn town(year: i32) -> Game {
        let mut g = Game::flat(11, [64.0, 64.0]);
        g.money = 1e7;
        g.year_set(1965);
        assert!(g.build_way(&straight([16.0, 32.0], [48.0, 32.0]), Way::Street, false).problem.is_none());
        g.build_service(Service::Hospital, [20.0, 33.25]).expect("a hospital");
        g.year_set(year);
        for p in &mut g.plots {
            let mut b = Building::new(BKind::Shop, 1);
            b.occ = 4;
            p.building = Some(b);
        }
        for s in &mut g.services {
            s.staff = s.staff_needed();
        }
        g
    }

    #[test]
    fn a_hospitals_ambulance_fetches_the_sick_and_brings_them_in() {
        for (year, model) in [(1895, 3), (1925, 0), (1960, 1), (2000, 2)] {
            let mut g = town(year);
            let mut traffic = FreeTraffic::new(7);
            let van = |v: &[Instance]| v.iter().find(|i| matches!(i.model, Model::Ambulance(_))).copied();
            let (mut out_full, mut in_full, mut went, mut was) = (false, false, 0.0f32, None::<Instance>);
            let mut start = None;
            for _ in 0..3600 {
                traffic.update(&g, 1.0 / 30.0);
                let v = traffic.instances();
                let now = van(&v).expect("an ambulance by the hospital");
                let kind = match now.model {
                    Model::Ambulance(k) => k.min(3),
                    _ => 9,
                };
                assert_eq!(kind, model, "{year}");
                let at = [now.pos[0], now.pos[2]];
                let start = *start.get_or_insert(at);
                went = went.max(dist(at, start));
                if let Some(w) = was {
                    let step = dist([w.pos[0], w.pos[2]], at);
                    assert!(step < 0.25, "{year}: it jumps {step}");
                }
                was = Some(now);
                // (The street's along z = 32: nobody's carried over it.)
                assert!(v.iter().filter(|i| matches!(i.model, Model::Bearers(_))).all(|i| (i.pos[2] - 32.0) * (now.pos[2] - 32.0) > 0.0), "{year}: over the street");
                // Somebody on the stretcher, out by the patient's and in
                // at the hospital.
                for i in v.iter() {
                    if let Model::Bearers(k) = i.model
                        && k / PED_FRAMES % 2 == 1
                    {
                        if dist([i.pos[0], i.pos[2]], start) > 1.2 { out_full = true } else { in_full = true }
                    }
                }
            }
            assert!(went > 1.2 && out_full && in_full, "{year}: went {went}, fetched {out_full}, brought in {in_full}");
            // No staff, no ambulance.
            for s in &mut g.services {
                s.staff = 0;
            }
            traffic.update(&g, 1.0 / 30.0);
            assert!(van(&traffic.instances()).is_none());
        }
    }

    /// On an avenue, where the outer lane runs close by the curb, nothing
    /// drives through an ambulance standing there.
    #[test]
    fn traffic_goes_round_an_ambulance_at_the_curb() {
        let mut g = Game::flat(11, [64.0, 64.0]);
        g.money = 1e7;
        g.year_set(1965);
        assert!(g.build_way(&straight([12.0, 32.0], [52.0, 32.0]), Way::Avenue, false).problem.is_none());
        g.build_service(Service::Hospital, [32.0, 33.5]).expect("a hospital");
        for p in &mut g.plots {
            let mut b = Building::new(BKind::Shop, 2);
            b.occ = 30;
            p.building = Some(b);
        }
        for s in &mut g.services {
            s.staff = s.staff_needed();
        }
        let mut traffic = FreeTraffic::new(5);
        let mut passed = 0;
        for _ in 0..3600 {
            traffic.update(&g, 1.0 / 30.0);
            let v = traffic.instances();
            let Some(van) = v.iter().find(|i| matches!(i.model, Model::Ambulance(_)) && i.lamps == scene::BRAKE) else { continue };
            for c in v.iter().filter(|i| matches!(i.model, Model::Car(_)) && (i.yaw - van.yaw).cos() > 0.95) {
                let (dx, dz) = ((c.pos[0] - van.pos[0]).abs(), (c.pos[2] - van.pos[2]).abs());
                if dx < 0.25 {
                    passed += 1;
                    assert!(dz > 0.108, "a car {dz} from it");
                }
            }
        }
        assert!(passed > 20, "{passed} passed it");
    }

    /// Those in front pull over to let one by.
    #[test]
    fn traffic_makes_way_for_an_ambulance() {
        for way in [Way::Street, Way::Avenue] {
            let mut g = Game::flat(11, [64.0, 64.0]);
            g.money = 1e7;
            g.year_set(1965);
            assert!(g.build_way(&straight([8.0, 32.0], [56.0, 32.0]), way, false).problem.is_none());
            g.build_service(Service::Hospital, [32.0, 33.5]).or_else(|_| g.build_service(Service::Hospital, [32.0, 33.25])).expect("a hospital");
            for p in &mut g.plots {
                let mut b = Building::new(BKind::Shop, 2);
                b.occ = 30;
                p.building = Some(b);
            }
            for s in &mut g.services {
                s.staff = s.staff_needed();
            }
            let mut traffic = FreeTraffic::new(5);
            // (A busy road.)
            for sg in &mut g.net.segs {
                sg.vol = 9.0;
            }
            let (mut passed, mut close) = (0, 0);
            for _ in 0..5400 {
                traffic.update(&g, 1.0 / 30.0);
                let v = traffic.instances();
                let Some(van) = v.iter().find(|i| matches!(i.model, Model::Ambulance(_)) && i.lamps == 0) else { continue };
                for c in v.iter().filter(|i| matches!(i.model, Model::Car(_)) && (i.yaw - van.yaw).cos() > 0.99) {
                    let (dx, dz) = ((c.pos[0] - van.pos[0]).abs(), (c.pos[2] - van.pos[2]).abs());
                    if dx < 0.25 {
                        passed += 1;
                        close += usize::from(dz < 0.108);
                    }
                }
            }
            // (All but those met as it turns about or pulls out or in.)
            assert!(passed > 20 && close * 20 < passed, "{way:?}: {close} of {passed} driven through");
        }
    }
}
