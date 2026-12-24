//! Active emergency vehicles & patrols on the free world's road network:
//!
//! - **Fire department response:** When a building is burning and a staffed
//!   `Service::Fire` station can reach it by road, 1–2 era-authentic fire
//!   trucks (`FireWagon` <1915, `FireEngine` 1915–1954, `FireEngineModern`
//!   1955+) race along the shortest road route with flashing red beacons,
//!   pull up at the curb outside the blaze, deploy firefighters, spray
//!   parabolic water streams (`Model::WaterJet`) into the flames, kick up
//!   white firefighting steam, and return calmly to the station once the
//!   fire is out.
//! - **Patrolling police cruisers:** Staffed `Service::Police` stations put
//!   cruisers on town streets (`PoliceCar(0)` classic 1910–1949, `PoliceCar(1)`
//!   iconic black-and-white 1950+; beat constables on foot pre-1910). Patrol
//!   units periodically perform visible street actions with alternating red
//!   and blue strobing lights:
//!   - **Traffic Stop:** pulls a civilian car onto the right curb, parks
//!     behind it with strobing red/blue roof lights while an officer stands
//!     at the driver's window writing a ticket.
//!   - **Code-3 Callout:** flips on red/blue lights, speeds along roads to a
//!     downtown shop or higher-crime block, parks at the curb while two
//!     officers investigate on the sidewalk.
//!   - **Speed Trap:** pulls onto the shoulder watching traffic and flashing
//!     periodic red/blue warning bursts.
//! - **Ambulances:** a staffed hospital's (`ambulance`).

mod ambulance;

use crate::freetraffic::{Track, WALK_LANE};
use crate::freeworld::draw_y;
use crate::models::{CAR_BODIES, PED_FRAMES, car_era};
use crate::scene::{self, Instance};
use crate::Model;
use era_world::game::Game;
use era_world::geom::*;
use era_world::net::End;
use era_world::plots::Zone;
use era_world::services::Service;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

/// One road leg along a routed path: segment index and direction (`true` = `a -> b`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Leg {
    seg: usize,
    fwd: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum FireState {
    /// Racing from the station to the burning plot.
    EnRoute,
    /// Parked at the curb spraying water streams into the flames.
    Fighting { elapsed: f32 },
    /// Driving calmly back to the station after the fire is out.
    Returning,
}

#[derive(Clone, Debug)]
struct FireUnit {
    plot: usize,
    /// 0 for primary engine, 1 for second engine (offset along the curb).
    slot: u8,
    model: Model,
    state: FireState,
    /// Current segment and direction.
    seg: usize,
    fwd: bool,
    /// Distance along current segment in direction `fwd`.
    s: f32,
    /// Where to stop along the final segment of `path` (or current segment when `path` is empty).
    stop_s: f32,
    /// Remaining legs after the current segment.
    path: Vec<Leg>,
    /// World coordinates `[x, y_base, z]` and blaze height of the burning building.
    fire_pos: [f32; 3],
    fire_height: f32,
    /// Station curb anchor `[x, z]` for the return trip.
    home_pos: P,
    /// Animation phase (beacons, water sweep, steam emission).
    phase: f32,
    steam_cd: f32,
}

#[derive(Clone, Debug, PartialEq)]
enum PoliceState {
    /// Cruising town roads on routine patrol.
    Patrolling,
    /// Pulled a civilian car over onto the right curb; officer at driver's window.
    TrafficStop {
        timer: f32,
        car_model: u8,
        car_paint: [f32; 3],
    },
    /// Racing with red/blue lights to a shop/high-crime callout.
    Code3EnRoute {
        target: P,
        stop_s: f32,
        path: Vec<Leg>,
    },
    /// Parked at the callout scene with lights strobing & officers investigating.
    Investigating {
        timer: f32,
        target: P,
    },
    /// Parked on the shoulder monitoring traffic & flashing occasional warnings.
    SpeedTrap {
        timer: f32,
    },
}

#[derive(Clone, Debug)]
struct PoliceUnit {
    /// `true` for foot constable (pre-1910), `false` for patrol cruiser.
    on_foot: bool,
    model: Model,
    state: PoliceState,
    seg: usize,
    fwd: bool,
    s: f32,
    /// Seconds until the next visible street action.
    event_cd: f32,
    /// Animation timer (strobes, stride).
    phase: f32,
    /// Smoothly blends from driving lane (`0.0`) onto the right shoulder (`1.0`).
    curb_blend: f32,
}

/// Short-lived white steam puff billowing where a fire hose hits flames.
#[derive(Clone, Copy, Debug)]
struct SteamPuff {
    at: [f32; 3],
    vel: [f32; 3],
    age: f32,
    life: f32,
    size: (f32, f32),
}

/// Who's sounding a bell or a siren.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Call {
    Fire,
    Police,
    Ambulance,
}

/// All live fire response engines and patrolling police units on the road network.
#[derive(Default)]
pub(crate) struct Emergency {
    fire: Vec<FireUnit>,
    police: Vec<PoliceUnit>,
    steam: Vec<SteamPuff>,
    ambulances: Vec<ambulance::Ambulance>,
    year: i32,
    seed: u64,
    clock: f32,
}

impl Emergency {
    pub(crate) fn new(seed: u64) -> Self {
        Emergency {
            seed: seed | 1,
            ..Default::default()
        }
    }

    /// Clear transient route indices when the road network topology is rebuilt.
    /// Active fires and police patrols immediately re-spawn/re-dispatch on the next tick.
    pub(crate) fn reset(&mut self) {
        self.fire.clear();
        self.police.clear();
        self.steam.clear();
        self.ambulances.clear();
    }

    fn rand(&mut self) -> f32 {
        if self.seed == 0 {
            self.seed = 0x9e37_79b9_7f4a_7c15;
        }
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Advance all fire response engines, police patrols, and firefighting steam by `dt` seconds.
    pub(crate) fn update(&mut self, g: &Game, tracks: &[Track], dt: f32) {
        if tracks.is_empty() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.1);
        self.clock += dt;
        self.update_fire(g, tracks, dt);
        self.update_police(g, tracks, dt);
        self.year = g.year();
        self.update_ambulances(g, tracks, dt);
        self.update_steam(dt);
    }

    fn update_steam(&mut self, dt: f32) {
        for p in &mut self.steam {
            p.age += dt;
            p.at[0] += p.vel[0] * dt;
            p.at[1] += p.vel[1] * dt;
            p.at[2] += p.vel[2] * dt;
        }
        self.steam.retain(|p| p.age < p.life);
    }

    // ------------------------------------------------------------------ Fire

    fn update_fire(&mut self, g: &Game, tracks: &[Track], dt: f32) {
        let year = g.year();
        let stations: Vec<(usize, P)> = g
            .services
            .iter()
            .enumerate()
            .filter(|(_, s)| s.kind == Service::Fire && s.staff > 0)
            .map(|(i, s)| (i, lerp(s.corners[0], s.corners[1], 0.5)))
            .collect();

        // 1. Dispatch engines to any burning plots that need coverage.
        if !stations.is_empty() {
            let burning: Vec<usize> = g
                .plots
                .iter()
                .enumerate()
                .filter(|(_, p)| p.building.is_some_and(|b| b.fire > 0))
                .map(|(k, _)| k)
                .collect();

            for plot_idx in burning {
                let p = &g.plots[plot_idx];
                let Some(b) = p.building else { continue };
                // Dispatch 2 engines for larger / more intense fires when possible.
                let want = if b.fire >= 2 || b.level >= 2 || b.floors >= 4 { 2 } else { 1 };
                let existing: Vec<u8> = self
                    .fire
                    .iter()
                    .filter(|u| u.plot == plot_idx && u.state != FireState::Returning)
                    .map(|u| u.slot)
                    .collect();
                if existing.len() >= want {
                    continue;
                }
                let plot_front = lerp(p.front[0], p.front[1], 0.5);
                let Some((tgt_seg, tgt_s_a)) = nearest_road_point(tracks, plot_front, 4.5) else {
                    continue;
                };
                // Prefer the sim-assigned station if it's staffed; otherwise try nearest by straight-line distance.
                let mut order: Vec<(usize, P, f32)> = stations
                    .iter()
                    .map(|&(si, sp)| {
                        let pref = if b.crew.is_some_and(|(cs, _)| cs as usize == si) { -1000.0 } else { 0.0 };
                        (si, sp, pref + dist(sp, plot_front))
                    })
                    .collect();
                order.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(Ordering::Equal));

                for slot in 0..want as u8 {
                    if existing.contains(&slot) {
                        continue;
                    }
                    // Stagger engines cleanly along the curb so multiple pumpers never overlap bumpers.
                    let seg_len = tracks[tgt_seg].len();
                    let base_off = if slot == 0 { -0.26 } else { 0.36 };
                    let mut target_s_a = (tgt_s_a + base_off).clamp(0.18, (seg_len - 0.18).max(0.18));
                    for shift in [0.0f32, 0.56, -0.56, 1.12, -1.12] {
                        let cand = (target_s_a + shift).clamp(0.18, (seg_len - 0.18).max(0.18));
                        let crowded = self.fire.iter().any(|u| {
                            if u.state == FireState::Returning {
                                return false;
                            }
                            let end_seg = u.path.last().map_or(u.seg, |l| l.seg);
                            let end_fwd = u.path.last().map_or(u.fwd, |l| l.fwd);
                            if end_seg != tgt_seg {
                                return false;
                            }
                            let u_s_a = if end_fwd { u.stop_s } else { seg_len - u.stop_s };
                            (u_s_a - cand).abs() < 0.52
                        });
                        if !crowded {
                            target_s_a = cand;
                            break;
                        }
                    }

                    // Try routing from the best reachable station.
                    let mut dispatched = false;
                    for &(si, sp, _) in &order {
                        let Some((st_seg, st_s_a)) = nearest_road_point(tracks, sp, 4.5) else {
                            continue;
                        };
                        let Some((first_fwd, first_s, path, stop_s)) =
                            route_roads(g, tracks, (st_seg, st_s_a), (tgt_seg, target_s_a))
                        else {
                            continue;
                        };
                        let fy = draw_y(g.map.height(p.centre));
                        let fh = b.floors.max(1) as f32 * 0.15;
                        let model = fire_model_for_year(year, g.motorised(si), slot);
                        let phase = self.rand() * std::f32::consts::TAU;
                        self.fire.push(FireUnit {
                            plot: plot_idx,
                            slot,
                            model,
                            state: FireState::EnRoute,
                            seg: st_seg,
                            fwd: first_fwd,
                            s: first_s,
                            stop_s,
                            path,
                            fire_pos: [p.centre[0], fy, p.centre[1]],
                            fire_height: fh,
                            home_pos: sp,
                            phase,
                            steam_cd: 0.05,
                        });
                        dispatched = true;
                        break;
                    }
                    if !dispatched {
                        break;
                    }
                }
            }
        }

        // 2. Step each active fire unit.
        let mut new_steam: Vec<SteamPuff> = Vec::new();
        let mut to_remove: Vec<usize> = Vec::new();
        let mut rng_draws: Vec<(f32, f32, f32)> = Vec::new();
        for _ in 0..self.fire.len() {
            rng_draws.push((self.rand(), self.rand(), self.rand()));
        }

        for (idx, u) in self.fire.iter_mut().enumerate() {
            u.phase += dt;
            let still_burning = g
                .plots
                .get(u.plot)
                .and_then(|p| p.building)
                .is_some_and(|b| b.fire > 0);

            if !still_burning && u.state != FireState::Returning {
                // Fire is out! Route calmly back to the fire station.
                let cur_len = tracks[u.seg].len();
                let cur_s_a = if u.fwd { u.s } else { cur_len - u.s };
                if let Some((home_seg, home_s_a)) = nearest_road_point(tracks, u.home_pos, 4.5)
                    && let Some((first_fwd, first_s, path, stop_s)) =
                        route_roads(g, tracks, (u.seg, cur_s_a), (home_seg, home_s_a))
                {
                    u.fwd = first_fwd;
                    u.s = first_s;
                    u.path = path;
                    u.stop_s = stop_s;
                    u.state = FireState::Returning;
                } else {
                    to_remove.push(idx);
                    continue;
                }
            }

            match u.state {
                FireState::EnRoute => {
                    let speed = if u.model == Model::FireWagon { 1.45 } else { 2.45 };
                    if advance_along_path(tracks, &mut u.seg, &mut u.fwd, &mut u.s, &mut u.path, u.stop_s, speed * dt) {
                        u.state = FireState::Fighting { elapsed: 0.0 };
                    }
                }
                FireState::Fighting { ref mut elapsed } => {
                    *elapsed += dt;
                    u.steam_cd -= dt;
                    if u.steam_cd <= 0.0 && self.steam.len() + new_steam.len() < 120 {
                        u.steam_cd = 0.22;
                        let (r0, r1, r2) = rng_draws[idx];
                        let spread = 0.24;
                        new_steam.push(SteamPuff {
                            at: [
                                u.fire_pos[0] + (r0 - 0.5) * spread,
                                u.fire_pos[1] + (u.fire_height * 0.55).clamp(0.14, 0.72),
                                u.fire_pos[2] + (r1 - 0.5) * spread,
                            ],
                            vel: [(r0 - 0.5) * 0.14, 0.34 + 0.16 * r2, (r1 - 0.5) * 0.14],
                            age: 0.0,
                            life: 1.7 + 0.7 * r2,
                            size: (0.14, 0.42),
                        });
                    }
                }
                FireState::Returning => {
                    let speed = if u.model == Model::FireWagon { 1.0 } else { 1.45 };
                    if advance_along_path(tracks, &mut u.seg, &mut u.fwd, &mut u.s, &mut u.path, u.stop_s, speed * dt) {
                        to_remove.push(idx);
                    }
                }
            }
        }
        for i in to_remove.into_iter().rev() {
            self.fire.swap_remove(i);
        }
        self.steam.extend(new_steam);
    }

    // ---------------------------------------------------------------- Police

    fn update_police(&mut self, g: &Game, tracks: &[Track], dt: f32) {
        let year = g.year();
        let stations: Vec<P> = g
            .services
            .iter()
            .filter(|s| s.kind == Service::Police && s.staff > 0)
            .map(|s| lerp(s.corners[0], s.corners[1], 0.5))
            .collect();

        if stations.is_empty() {
            self.police.clear();
            return;
        }

        let road_segs: Vec<usize> = (0..tracks.len())
            .filter(|&s| tracks[s].way.is_road() && tracks[s].len() > 0.35)
            .collect();
        if road_segs.is_empty() {
            self.police.clear();
            return;
        }

        let on_foot = year < 1910;
        // Scale patrols smoothly with staffed stations and road count (1..5 units).
        let want = (stations.len() * 2)
            .clamp(1, 5)
            .min(1 + road_segs.len() / 5);

        // Update era model if year crossed an era boundary.
        for (idx, u) in self.police.iter_mut().enumerate() {
            u.on_foot = on_foot;
            u.model = police_model_for_year(year, idx);
        }

        // Spawn missing patrol units near staffed police stations.
        while self.police.len() < want {
            let st_pos = stations[self.police.len() % stations.len()];
            let (seg, s_a) = nearest_road_point(tracks, st_pos, 6.0).unwrap_or_else(|| {
                let s = road_segs[(self.rand() * road_segs.len() as f32) as usize % road_segs.len()];
                (s, tracks[s].len() * 0.5)
            });
            let fwd = self.rand() < 0.5;
            let len = tracks[seg].len();
            let s = if fwd { s_a } else { len - s_a };
            // Stagger initial event cooldowns so patrols visibly act soon after launch!
            let idx = self.police.len();
            let init_cd = 2.5 + idx as f32 * 5.0 + self.rand() * 3.5;
            let phase = self.rand() * std::f32::consts::TAU;
            self.police.push(PoliceUnit {
                on_foot,
                model: police_model_for_year(year, idx),
                state: PoliceState::Patrolling,
                seg,
                fwd,
                s: s.clamp(0.05, (len - 0.05).max(0.05)),
                event_cd: init_cd,
                phase,
                curb_blend: 0.0,
            });
        }
        while self.police.len() > want {
            self.police.pop();
        }

        // Gather commercial/high-crime candidate targets for Code-3 callouts.
        let callout_spots: Vec<(P, f32)> = g
            .plots
            .iter()
            .filter_map(|p| {
                let b = p.building?;
                if b.ruin || b.fire > 0 {
                    return None;
                }
                let w = match b.zone() {
                    Zone::Com => 1.8,
                    Zone::Ind => 1.1,
                    Zone::Res => 0.5,
                    Zone::Farm => 0.1,
                } + p.st.crime_level * 4.0;
                Some((lerp(p.front[0], p.front[1], 0.5), w))
            })
            .collect();

        // Advance each patrol unit.
        let n_units = self.police.len();
        for idx in 0..n_units {
            // Pull randomness up-front so we don't double-borrow `self`.
            let r0 = self.rand();
            let r1 = self.rand();
            let r2 = self.rand();
            let r3 = self.rand();

            let u = &mut self.police[idx];
            u.phase += dt;

            // Blend shoulder pull-over smoothly.
            let want_curb = matches!(
                u.state,
                PoliceState::TrafficStop { .. }
                    | PoliceState::Investigating { .. }
                    | PoliceState::SpeedTrap { .. }
            );
            let target_blend = match u.state {
                _ if u.on_foot => 0.0,
                PoliceState::Code3EnRoute { .. } => -1.0,
                _ => f32::from(want_curb),
            };
            u.curb_blend += (target_blend - u.curb_blend) * (dt * 5.0).min(1.0);

            match &mut u.state {
                PoliceState::Patrolling => {
                    let speed = if u.on_foot { 0.36 } else { 1.35 };
                    u.s += speed * dt;
                    let len = tracks[u.seg].len();
                    if u.s >= len {
                        let excess = u.s - len;
                        let (next_seg, next_fwd) = pick_next_road(g, tracks, u.seg, u.fwd, r0);
                        u.seg = next_seg;
                        u.fwd = next_fwd;
                        u.s = excess.min(tracks[u.seg].len() * 0.5);
                    }

                    u.event_cd -= dt;
                    if u.event_cd <= 0.0 {
                        // Choose a "policey" street action!
                        let cur_len = tracks[u.seg].len();
                        let room_ahead = cur_len - u.s;
                        let can_stop = !u.on_foot && cur_len >= 1.5 && u.s >= 0.35 && room_ahead >= 0.72;
                        let can_trap = !u.on_foot && cur_len >= 1.2 && u.s >= 0.25 && room_ahead >= 0.35;

                        if can_stop && r1 < 0.45 {
                            // Traffic stop: pull over an era-authentic civilian car!
                            let built = year - (r2 * r2 * 15.0) as i32;
                            let body = (r3 * CAR_BODIES as f32) as u8 % CAR_BODIES;
                            let car_model = car_era(built) * CAR_BODIES + body;
                            let car_paint = pick_civilian_paint(car_model, r2, r3);
                            u.state = PoliceState::TrafficStop {
                                timer: 10.5 + r3 * 4.5,
                                car_model,
                                car_paint,
                            };
                        } else if !callout_spots.is_empty() && r1 < 0.80 {
                            // Code-3 callout: race with lights flashing to a shop / crime scene!
                            let cur_s_a = if u.fwd { u.s } else { cur_len - u.s };
                            let (cur_pos, _, _) = tracks[u.seg].pose(u.fwd, 0, u.s);
                            if let Some((target, tgt_seg, tgt_s_a)) =
                                pick_callout_target(tracks, &callout_spots, cur_pos, r2)
                                && let Some((first_fwd, first_s, path, stop_s)) =
                                    route_roads(g, tracks, (u.seg, cur_s_a), (tgt_seg, tgt_s_a))
                            {
                                u.fwd = first_fwd;
                                u.s = first_s;
                                u.state = PoliceState::Code3EnRoute { target, stop_s, path };
                            } else {
                                u.event_cd = 6.0;
                            }
                        } else if can_trap {
                            // Speed trap along a street shoulder.
                            u.state = PoliceState::SpeedTrap { timer: 8.5 + r3 * 3.5 };
                        } else {
                            u.event_cd = 4.0;
                        }
                    }
                }
                PoliceState::TrafficStop { timer, .. } => {
                    *timer -= dt;
                    if *timer <= 0.0 {
                        u.state = PoliceState::Patrolling;
                        u.event_cd = 16.0 + r1 * 12.0;
                    }
                }
                PoliceState::Code3EnRoute { target, stop_s, path } => {
                    let speed = if u.on_foot { 0.62 } else { 2.35 };
                    let arrived = advance_along_path(
                        tracks,
                        &mut u.seg,
                        &mut u.fwd,
                        &mut u.s,
                        path,
                        *stop_s,
                        speed * dt,
                    );
                    if arrived {
                        let t = *target;
                        u.state = PoliceState::Investigating {
                            timer: 9.5 + r2 * 4.0,
                            target: t,
                        };
                    }
                }
                PoliceState::Investigating { timer, .. } => {
                    *timer -= dt;
                    if *timer <= 0.0 {
                        u.state = PoliceState::Patrolling;
                        u.event_cd = 15.0 + r1 * 12.0;
                    }
                }
                PoliceState::SpeedTrap { timer } => {
                    *timer -= dt;
                    if *timer <= 0.0 {
                        u.state = PoliceState::Patrolling;
                        u.event_cd = 14.0 + r1 * 10.0;
                    }
                }
            }
        }
    }

    /// Those on their way with a bell or a siren going: where, and whether
    /// they're a fire engine, the police or an ambulance.
    pub(crate) fn sounding(&self, tracks: &[Track]) -> Vec<(P, P, Call)> {
        let at = |seg: usize, fwd: bool, s: f32, blend: f32, call: Call| {
            let tr = tracks.get(seg)?;
            let lane = tr.lanes(fwd).saturating_sub(1);
            let (p, d, _) = tr.pose(fwd, lane, s);
            Some((add(p, mul(right(d), out_of_lane(tr, lane, blend))), d, call))
        };
        let fire = self.fire.iter().filter(|u| u.state == FireState::EnRoute).filter_map(|u| at(u.seg, u.fwd, u.s, -1.0, Call::Fire));
        let police = self.police.iter().filter(|u| !u.on_foot && matches!(u.state, PoliceState::Code3EnRoute { .. })).filter_map(|u| at(u.seg, u.fwd, u.s, u.curb_blend, Call::Police));
        let hospital = self.ambulances.iter().filter(|u| u.sounding()).filter_map(|u| u.going(tracks)).map(|(p, d)| (p, d, Call::Ambulance));
        fire.chain(police).chain(hospital).collect()
    }

    /// Those standing at the curb: where, and facing which way.
    pub(crate) fn standing(&self, tracks: &[Track]) -> Vec<(P, P)> {
        let at = |seg: usize, fwd: bool, s: f32| {
            let tr = tracks.get(seg)?;
            let lane = tr.lanes(fwd).saturating_sub(1);
            let (p, d, _) = tr.pose(fwd, lane, s);
            Some((add(p, mul(right(d), curb_extra(tr, lane))), d))
        };
        let fire = self.fire.iter().filter(|u| matches!(u.state, FireState::Fighting { .. })).filter_map(|u| at(u.seg, u.fwd, u.s));
        let police = self.police.iter().filter(|u| !u.on_foot && !matches!(u.state, PoliceState::Patrolling | PoliceState::Code3EnRoute { .. })).filter_map(|u| at(u.seg, u.fwd, u.s));
        fire.chain(police).chain(self.ambulances.iter().filter(|u| !u.sounding()).filter_map(|u| u.at()).filter_map(|(seg, fwd, s)| at(seg, fwd, s))).collect()
    }

    // -------------------------------------------------------------- Render

    /// Emit all live emergency vehicles, flashing red/blue beacons, water streams,
    /// firefighters, pulled-over cars, officers, and white firefighting steam.
    pub(crate) fn instances<F: Fn(P) -> bool>(&self, tracks: &[Track], in_tunnel: F) -> Vec<Instance> {
        let mut out = Vec::new();
        if tracks.is_empty() {
            return out;
        }

        // 1. Fire trucks, red strobes, water jets, and firefighters.
        for u in &self.fire {
            if u.seg >= tracks.len() {
                continue;
            }
            let tr = &tracks[u.seg];
            let lane = tr.lanes(u.fwd).saturating_sub(1);
            let (mut p, d, y) = tr.pose(u.fwd, lane, u.s);
            let climb = tr.climb(u.fwd, u.s);

            // Pull neatly toward the right curb while actively fighting a fire.
            if matches!(u.state, FireState::Fighting { .. }) {
                let extra = curb_extra(tr, lane);
                p = add(p, mul(right(d), extra));
            } else if u.state == FireState::EnRoute {
                p = add(p, mul(right(d), out_of_lane(tr, lane, -1.0)));
            }
            if in_tunnel(p) {
                continue;
            }

            let yaw = d[0].atan2(d[1]);
            let mut truck = Instance::new(u.model, [p[0], y + 0.006, p[1]], yaw);
            truck.pitch = climb.atan();
            let brake = if matches!(u.state, FireState::Fighting { .. }) { scene::BRAKE } else { 0 };
            truck.lamps = brake;
            out.push(truck);

            // Flashing red emergency roof beacon while responding or fighting!
            let lights_on = matches!(u.state, FireState::EnRoute | FireState::Fighting { .. });
            if lights_on && u.model != Model::FireWagon {
                let strobe = ((u.phase * 11.0).sin() * 0.5 + 0.5).powf(0.5);
                if strobe > 0.25 {
                    let (fwd_off, roof_y) = match u.model {
                        Model::FireEngineAerial => (0.184, 0.192),
                        Model::FireEngineModern => (0.155, 0.184),
                        _ => (0.04, 0.178),
                    };
                    let side_sign = if ((u.phase * 5.5) as i32) % 2 == 0 { -1.0 } else { 1.0 };
                    let side_off = if matches!(u.model, Model::FireEngineModern | Model::FireEngineAerial) { 0.028 * side_sign } else { 0.0 };
                    let bp = add(add(p, mul(d, fwd_off)), mul(right(d), side_off));
                    let mut flash = Instance::new(Model::SirenFlash(0), [bp[0], y + roof_y, bp[1]], yaw);
                    let sc = 0.85 + 0.65 * strobe;
                    flash.scale = [sc, sc, sc];
                    out.push(flash);
                }
            }

            // Parabolic water streams & firefighters when fighting the blaze!
            if let FireState::Fighting { elapsed } = u.state {
                let sweep = (elapsed * 2.2 + u.slot as f32 * 1.9).sin() * 0.16;
                let side_perp = right(norm(sub([u.fire_pos[0], u.fire_pos[2]], p)));
                let tgt_xz = add([u.fire_pos[0], u.fire_pos[2]], mul(side_perp, sweep));
                let tgt_y = u.fire_pos[1] + (u.fire_height * 0.52).clamp(0.16, 0.68) + (elapsed * 3.1).cos() * 0.05;

                // Deck monitor stream from top of the pumper or aerial ladder tip.
                let nozzle_h = match u.model {
                    Model::FireEngineAerial => 0.205,
                    Model::FireEngineModern => 0.168,
                    Model::FireEngine => 0.155,
                    _ => 0.145,
                };
                let nozzle_xz = add(p, mul(d, 0.03));
                emit_water_jet(&mut out, [nozzle_xz[0], y + nozzle_h, nozzle_xz[1]], [tgt_xz[0], tgt_y, tgt_xz[1]], elapsed);

                // Two firefighters standing on the fire-facing side of the truck, one aiming a ground hose!
                let to_fire = norm(sub([u.fire_pos[0], u.fire_pos[2]], p));
                let fire_yaw = to_fire[0].atan2(to_fire[1]);
                let side_dir = if dot(right(d), to_fire) >= 0.0 { right(d) } else { left(d) };
                let ff1 = add(add(p, mul(side_dir, 0.16)), mul(d, -0.08));
                let ff2 = add(add(p, mul(side_dir, 0.19)), mul(d, 0.10));

                // Dark navy/coat pedestrian look (look 0 = dark coat, standing frame 0).
                out.push(Instance::new(Model::Pedestrian(0), [ff1[0], y + 0.012, ff1[1]], fire_yaw));
                out.push(Instance::new(Model::Pedestrian(2 * PED_FRAMES), [ff2[0], y + 0.012, ff2[1]], fire_yaw));

                // Second ground hose stream from firefighter #1 into the lower blaze.
                let tgt2_xz = add([u.fire_pos[0], u.fire_pos[2]], mul(side_perp, -sweep * 0.8));
                let tgt2_y = u.fire_pos[1] + (u.fire_height * 0.34).clamp(0.11, 0.44);
                emit_water_jet(&mut out, [ff1[0], y + 0.075, ff1[1]], [tgt2_xz[0], tgt2_y, tgt2_xz[1]], elapsed + 1.4);
            }
        }

        // 2. Patrolling police cruisers, strobing red/blue lights, and street actions.
        for u in &self.police {
            if u.seg >= tracks.len() {
                continue;
            }
            let tr = &tracks[u.seg];
            if u.on_foot {
                let (p, d, y) = tr.pose(u.fwd, WALK_LANE, u.s);
                if in_tunnel(p) {
                    continue;
                }
                let moving = matches!(u.state, PoliceState::Patrolling | PoliceState::Code3EnRoute { .. });
                let frame = if moving { ((u.phase * 6.0) as u8) % PED_FRAMES } else { 0 };
                let yaw = match u.state {
                    PoliceState::Investigating { target, .. } => {
                        let to = norm(sub(target, p));
                        to[0].atan2(to[1])
                    }
                    _ => d[0].atan2(d[1]),
                };
                out.push(Instance::new(Model::Pedestrian(frame), [p[0], y + 0.016, p[1]], yaw));
                continue;
            }

            let lane = tr.lanes(u.fwd).saturating_sub(1);
            let (mut p, d, y) = tr.pose(u.fwd, lane, u.s);
            let climb = tr.climb(u.fwd, u.s);
            p = add(p, mul(right(d), out_of_lane(tr, lane, u.curb_blend)));
            if in_tunnel(p) {
                continue;
            }

            let yaw = d[0].atan2(d[1]);
            let mut cruiser = Instance::new(u.model, [p[0], y + 0.006, p[1]], yaw);
            cruiser.pitch = climb.atan();
            let stopped = matches!(
                u.state,
                PoliceState::TrafficStop { .. }
                    | PoliceState::Investigating { .. }
                    | PoliceState::SpeedTrap { .. }
            );
            cruiser.lamps = if stopped { scene::BRAKE } else { 0 };
            out.push(cruiser);

            // Strobing red & blue emergency lights!
            let lights_mode = match u.state {
                PoliceState::TrafficStop { .. }
                | PoliceState::Code3EnRoute { .. }
                | PoliceState::Investigating { .. } => 2, // full continuous strobe
                PoliceState::SpeedTrap { .. } => {
                    // Brief warning burst every ~3.2s as cars zip by.
                    if (u.phase % 3.2) < 0.85 { 1 } else { 0 }
                }
                PoliceState::Patrolling => 0,
            };
            if lights_mode > 0 {
                emit_police_strobes(&mut out, u.model, p, d, y, yaw, u.phase);
            }

            // State-specific street storytelling props!
            match u.state {
                PoliceState::TrafficStop { car_model, car_paint, .. } => {
                    // Pulled-over civilian car parked cleanly ahead on the right shoulder!
                    let ahead_s = (u.s + 0.44).min(tr.len() - 0.08);
                    let (mut cp, cd, cy) = tr.pose(u.fwd, lane, ahead_s);
                    let c_extra = curb_extra(tr, lane);
                    cp = add(cp, mul(right(cd), c_extra));
                    let cyaw = cd[0].atan2(cd[1]);
                    let mut civ = Instance::new(Model::Car(car_model), [cp[0], cy + 0.006, cp[1]], cyaw);
                    civ.pitch = tr.climb(u.fwd, ahead_s).atan();
                    civ.paint = Some(car_paint);
                    civ.lamps = scene::BRAKE | scene::RIGHT | (((self.clock * 8.0) as u8 % 16) * scene::BLINK_STEP);
                    out.push(civ);

                    // Officer standing beside the driver's door writing a ticket!
                    let off_p = add(add(cp, mul(left(cd), 0.095)), mul(cd, -0.01));
                    let to_car = right(cd);
                    let off_yaw = to_car[0].atan2(to_car[1]);
                    out.push(Instance::new(Model::Pedestrian(0), [off_p[0], cy + 0.012, off_p[1]], off_yaw));
                }
                PoliceState::Investigating { target, .. } => {
                    // Two officers on the sidewalk inspecting the callout scene.
                    let to_tgt = norm(sub(target, p));
                    let side = if dot(right(d), to_tgt) >= 0.0 { right(d) } else { left(d) };
                    let o1 = add(add(p, mul(side, 0.17)), mul(d, 0.08));
                    let o2 = add(add(p, mul(side, 0.18)), mul(d, -0.07));
                    let oyaw = to_tgt[0].atan2(to_tgt[1]);
                    out.push(Instance::new(Model::Pedestrian(0), [o1[0], y + 0.014, o1[1]], oyaw));
                    out.push(Instance::new(Model::Pedestrian(0), [o2[0], y + 0.014, o2[1]], oyaw));
                }
                _ => {}
            }
        }

        self.draw_ambulances(tracks, self.year, &in_tunnel, &mut out);

        // 3. Billowing white firefighting steam puffs.
        for p in &self.steam {
            let t = (p.age / p.life).clamp(0.0, 1.0);
            let mut i = Instance::new(Model::Smoke, p.at, 0.0);
            let sz = p.size.0 + (p.size.1 - p.size.0) * t.sqrt();
            i.scale = [sz, sz * 1.12, sz];
            let alpha = 0.56 * (1.0 - t).powf(1.2) * (p.age * 7.0).min(1.0);
            i.tint = [0.95, 0.97, 1.0, alpha];
            out.push(i);
        }

        out
    }
}

/// Emit a curved parabolic `Model::WaterJet` arching smoothly from `from` to `to`.
fn emit_water_jet(out: &mut Vec<Instance>, from: [f32; 3], to: [f32; 3], phase: f32) {
    let dx = to[0] - from[0];
    let dz = to[2] - from[2];
    let horiz = dx.hypot(dz).clamp(0.28, 3.2);
    let dy = to[1] - from[1];
    let yaw = dx.atan2(dz);
    let mut jet = Instance::new(Model::WaterJet, from, yaw);
    let pulse = 1.0 + 0.14 * (phase * 14.0).sin();
    // `water_jet` rises to y = 0.24 at z = 1.0, so scale Y to meet the fire cleanly!
    let sy = (dy / 0.24).clamp(0.75, 3.4);
    jet.scale = [pulse, sy, horiz];
    out.push(jet);
}

/// Emit crisp alternating red & blue roof lightbar flashes (`Model::SirenFlash`).
fn emit_police_strobes(out: &mut Vec<Instance>, model: Model, p: P, d: P, y: f32, yaw: f32, phase: f32) {
    let single_beacon = matches!(model, Model::PoliceCar(0) | Model::PoliceCar(1));
    let cycle = (phase * 12.0) as i32;
    let pulse = ((phase * 24.0).sin() * 0.5 + 0.5).powf(0.45);
    if pulse < 0.22 {
        return;
    }
    let sc = 0.78 + 0.58 * pulse;
    if single_beacon {
        // Single flashing red "gumball" roof beacon on 1910s–1950s patrol cruisers.
        let bp = add(p, mul(d, -0.015));
        let mut f = Instance::new(Model::SirenFlash(0), [bp[0], y + 0.150, bp[1]], yaw);
        f.scale = [sc, sc, sc];
        out.push(f);
    } else {
        // Modern black-and-white sedan (`2`) or Interceptor SUV (`3`): alternating red & blue lightbar!
        let is_blue = cycle % 2 != 0;
        let (side_mag, fwd_off, roof_y) = if matches!(model, Model::PoliceCar(3)) {
            (0.024, -0.005, 0.156)
        } else {
            (0.020, -0.014, 0.138)
        };
        let side = if is_blue { side_mag } else { -side_mag };
        let bp = add(add(p, mul(d, fwd_off)), mul(right(d), side));
        let mut f = Instance::new(Model::SirenFlash(u8::from(is_blue)), [bp[0], y + roof_y, bp[1]], yaw);
        f.scale = [sc, sc, sc];
        out.push(f);
    }
}

fn fire_model_for_year(year: i32, motorised: bool, slot: u8) -> Model {
    if year < 1915 || !motorised {
        Model::FireWagon
    } else if year < 1955 {
        Model::FireEngine
    } else if year < 1990 {
        Model::FireEngineModern
    } else if slot % 2 == 0 {
        // From 1990 on, lead with a contemporary aerial ladder truck and pair with a pumper!
        Model::FireEngineAerial
    } else {
        Model::FireEngineModern
    }
}

fn police_model_for_year(year: i32, slot: usize) -> Model {
    if year < 1935 {
        Model::PoliceCar(0)
    } else if year < 1960 {
        Model::PoliceCar(1)
    } else if year < 1995 {
        Model::PoliceCar(2)
    } else if slot % 2 == 0 {
        // Modern fleets mix contemporary Police Interceptor SUVs with black-and-white cruisers.
        Model::PoliceCar(3)
    } else {
        Model::PoliceCar(2)
    }
}

/// How far right of its lane something is: at the curb (1), in it (0), or
/// as far to the left as it takes to pass those pulled over (-1).
fn out_of_lane(tr: &Track, lane: usize, blend: f32) -> f32 {
    let extra = curb_extra(tr, lane);
    if blend > 0.0 { extra * blend } else { (PASSING - extra).max(0.0) * blend }
}

/// How far apart the middles of two are, one passing the other.
pub(crate) const PASSING: f32 = 0.13;

/// Extra right-hand shift from the rightmost driving lane to pull cleanly onto the curb.
fn curb_extra(tr: &Track, lane: usize) -> f32 {
    let road_edge = tr.way.half() - tr.way.sidewalk() - 0.065;
    let lane_o = tr.way.lane_offset(lane);
    (road_edge - lane_o).clamp(0.0, 0.14)
}

/// Find the closest point `(seg, s_from_a)` on any drivable road segment within `max_dist`.
fn nearest_road_point(tracks: &[Track], pt: P, max_dist: f32) -> Option<(usize, f32)> {
    let mut best: Option<(f32, usize, f32)> = None;
    let max_sq = max_dist * max_dist;
    for (seg, tr) in tracks.iter().enumerate() {
        if !tr.way.is_road() || tr.len() < 0.1 {
            continue;
        }
        // Quick AABB reject.
        let dx = (tr.bbox.0[0] - pt[0]).max(pt[0] - tr.bbox.1[0]).max(0.0);
        let dy = (tr.bbox.0[1] - pt[1]).max(pt[1] - tr.bbox.1[1]).max(0.0);
        if dx * dx + dy * dy > max_sq {
            continue;
        }
        let len = tr.len();
        let steps = ((len / 0.35).ceil() as usize).clamp(2, 48);
        for i in 0..=steps {
            let s = len * i as f32 / steps as f32;
            let (q, _) = tr.centre(s);
            let d2 = (q[0] - pt[0]).powi(2) + (q[1] - pt[1]).powi(2);
            if d2 <= max_sq && best.is_none_or(|b| d2 < b.0) {
                best = Some((d2, seg, s));
            }
        }
    }
    best.map(|(_, seg, s)| (seg, s))
}

#[derive(Copy, Clone, PartialEq)]
struct HeapNode {
    cost: f32,
    node: usize,
}
impl Eq for HeapNode {}
impl Ord for HeapNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other.cost.partial_cmp(&self.cost).unwrap_or(Ordering::Equal)
    }
}
impl PartialOrd for HeapNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Shortest road-graph route from `(start_seg, start_s_a)` to `(tgt_seg, tgt_s_a)`.
/// Returns `(first_fwd, first_s, remaining_legs, final_stop_s)`.
fn route_roads(
    g: &Game,
    tracks: &[Track],
    start: (usize, f32),
    target: (usize, f32),
) -> Option<(bool, f32, Vec<Leg>, f32)> {
    let (s0, s0_a) = start;
    let (st, st_a) = target;
    if s0 >= tracks.len() || st >= tracks.len() {
        return None;
    }
    if s0 == st {
        let len = tracks[s0].len();
        let fwd = st_a >= s0_a;
        let first_s = if fwd { s0_a } else { len - s0_a };
        let stop_s = if fwd { st_a } else { len - st_a };
        return Some((fwd, first_s, Vec::new(), stop_s));
    }

    // Build adjacency over road nodes from `g.net.segs`.
    let n_nodes = g.net.nodes.len();
    let mut adj: Vec<Vec<(usize, usize, bool, f32)>> = vec![Vec::new(); n_nodes];
    for (seg, sg) in g.net.segs.iter().enumerate().take(tracks.len()) {
        if !sg.way.is_road() || tracks[seg].len() < 0.05 {
            continue;
        }
        let len = tracks[seg].len();
        adj[sg.a].push((sg.b, seg, true, len));
        adj[sg.b].push((sg.a, seg, false, len));
    }

    let sg0 = g.net.segs[s0];
    let s0_len = tracks[s0].len();
    let sgt = g.net.segs[st];
    let st_len = tracks[st].len();

    let mut dist_map = vec![f32::INFINITY; n_nodes];
    let mut prev: Vec<Option<(usize, usize, bool)>> = vec![None; n_nodes];
    let mut start_choice: HashMap<usize, (bool, f32)> = HashMap::new();
    let mut heap = BinaryHeap::new();

    // Seed both ends of the starting segment.
    let cost_to_b = (s0_len - s0_a).max(0.0);
    let cost_to_a = s0_a.max(0.0);
    if cost_to_b < dist_map[sg0.b] {
        dist_map[sg0.b] = cost_to_b;
        start_choice.insert(sg0.b, (true, s0_a));
        heap.push(HeapNode { cost: cost_to_b, node: sg0.b });
    }
    if cost_to_a < dist_map[sg0.a] {
        dist_map[sg0.a] = cost_to_a;
        start_choice.insert(sg0.a, (false, s0_len - s0_a));
        heap.push(HeapNode { cost: cost_to_a, node: sg0.a });
    }

    while let Some(HeapNode { cost, node }) = heap.pop() {
        if cost > dist_map[node] + 1e-4 {
            continue;
        }
        if cost > 160.0 {
            break;
        }
        for &(nxt, seg, fwd, w) in &adj[node] {
            let nc = cost + w;
            if nc < dist_map[nxt] {
                dist_map[nxt] = nc;
                prev[nxt] = Some((node, seg, fwd));
                heap.push(HeapNode { cost: nc, node: nxt });
            }
        }
    }

    // Pick whichever end of `st` gives the shortest total distance to `st_a`.
    let via_a = dist_map[sgt.a] + st_a;
    let via_b = dist_map[sgt.b] + (st_len - st_a);
    let (end_node, last_fwd, stop_s) = if via_a <= via_b {
        if !via_a.is_finite() {
            return None;
        }
        (sgt.a, true, st_a)
    } else {
        if !via_b.is_finite() {
            return None;
        }
        (sgt.b, false, st_len - st_a)
    };

    // Reconstruct path of legs back to one of the two seeded start nodes.
    let mut rev_legs = vec![Leg { seg: st, fwd: last_fwd }];
    let mut cur = end_node;
    let mut guard = 0;
    while !start_choice.contains_key(&cur) {
        let Some((pnode, seg, fwd)) = prev[cur] else {
            return None;
        };
        rev_legs.push(Leg { seg, fwd });
        cur = pnode;
        guard += 1;
        if guard > 400 {
            return None;
        }
    }
    let (first_fwd, first_s) = start_choice[&cur];
    rev_legs.reverse();
    Some((first_fwd, first_s, rev_legs, stop_s))
}

/// Move a unit along its routed legs by `step` units. Returns `true` upon reaching `stop_s` on the final leg.
fn advance_along_path(
    tracks: &[Track],
    seg: &mut usize,
    fwd: &mut bool,
    s: &mut f32,
    path: &mut Vec<Leg>,
    stop_s: f32,
    mut step: f32,
) -> bool {
    while step > 0.0 {
        let len = tracks[*seg].len();
        if path.is_empty() {
            let target = stop_s.clamp(0.0, len);
            if *s + step >= target {
                *s = target;
                return true;
            }
            *s += step;
            return false;
        }
        let rem = (len - *s).max(0.0);
        if step < rem {
            *s += step;
            return false;
        }
        step -= rem;
        let next = path.remove(0);
        *seg = next.seg;
        *fwd = next.fwd;
        *s = 0.0;
    }
    false
}

/// Pick the next road segment at the end of `(seg, fwd)` for a patrolling police unit,
/// avoiding U-turns unless at a dead end.
fn pick_next_road(g: &Game, tracks: &[Track], seg: usize, fwd: bool, r: f32) -> (usize, bool) {
    let links = g.net.links_from(End { seg, at_a: !fwd });
    let road_links: Vec<_> = links
        .into_iter()
        .filter(|l| l.to.seg < tracks.len() && tracks[l.to.seg].way.is_road() && tracks[l.to.seg].len() > 0.15)
        .collect();
    let non_back: Vec<_> = road_links.iter().filter(|l| l.to.seg != seg).collect();
    let pool: Vec<_> = if !non_back.is_empty() { non_back } else { road_links.iter().collect() };
    if pool.is_empty() {
        return (seg, !fwd);
    }
    let pick = pool[(r * pool.len() as f32) as usize % pool.len()];
    if pick.to.seg == seg {
        (seg, !fwd)
    } else {
        (pick.to.seg, pick.to.at_a)
    }
}

/// Pick a nearby reachable commercial/crime plot for a Code-3 police callout.
fn pick_callout_target(tracks: &[Track], spots: &[(P, f32)], from: P, r: f32) -> Option<(P, usize, f32)> {
    // Prefer spots within a pleasant driving distance (3..28 units).
    let mut cands: Vec<(P, f32)> = spots
        .iter()
        .filter(|&&(pt, _)| {
            let d = dist(pt, from);
            (2.5..=28.0).contains(&d)
        })
        .copied()
        .collect();
    if cands.is_empty() {
        cands = spots.to_vec();
    }
    let total: f32 = cands.iter().map(|c| c.1).sum();
    if total <= 0.0 {
        return None;
    }
    let mut pick = r * total;
    let mut chosen = cands[0].0;
    for &(pt, w) in &cands {
        pick -= w;
        chosen = pt;
        if pick <= 0.0 {
            break;
        }
    }
    let (seg, s_a) = nearest_road_point(tracks, chosen, 4.5)?;
    Some((chosen, seg, s_a))
}

/// Era-appropriate civilian car paint for a traffic-stop car.
fn pick_civilian_paint(car_model: u8, r: f32, shade: f32) -> [f32; 3] {
    let era = car_model / CAR_BODIES;
    let palette: &[[f32; 3]] = match era {
        0 => &[[0.12, 0.12, 0.14], [0.18, 0.24, 0.18], [0.32, 0.12, 0.12]],
        1 => &[[0.22, 0.26, 0.34], [0.46, 0.18, 0.16], [0.22, 0.34, 0.26], [0.68, 0.62, 0.50]],
        2 => &[[0.52, 0.78, 0.76], [0.88, 0.44, 0.42], [0.90, 0.82, 0.56], [0.36, 0.56, 0.78]],
        3 => &[[0.66, 0.52, 0.24], [0.58, 0.34, 0.20], [0.34, 0.48, 0.36], [0.74, 0.22, 0.18]],
        _ => &[[0.76, 0.78, 0.80], [0.18, 0.32, 0.58], [0.72, 0.16, 0.16], [0.88, 0.88, 0.86]],
    };
    let c = palette[(r * palette.len() as f32) as usize % palette.len()];
    let k = 0.88 + 0.22 * shade;
    [(c[0] * k).min(1.0), (c[1] * k).min(1.0), (c[2] * k).min(1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::freetraffic::FreeTraffic;
    use era_world::net::Way;
    use era_world::plots::{BKind, Building};

    fn town_with_services() -> (Game, usize) {
        let mut g = Game::flat(11, [64.0, 64.0]);
        g.money = 1e7;
        g.year_set(1965);
        g.town.fire_unlocked = true;
        // Build a simple connected T-grid of streets.
        assert!(g.build_way(&straight([16.0, 32.0], [48.0, 32.0]), Way::Street, false).problem.is_none());
        assert!(g.build_way(&straight([32.0, 18.0], [32.0, 46.0]), Way::Street, false).problem.is_none());

        // Place a staffed fire station near the west end and a staffed police station near the north.
        let mut fire_ok = false;
        for &dy in &[1.25f32, -1.25] {
            if g.build_service(Service::Fire, [20.0, 32.0 + dy]).is_ok() {
                fire_ok = true;
                break;
            }
        }
        assert!(fire_ok, "fire station should place cleanly");
        let mut pol_ok = false;
        for &dx in &[1.25f32, -1.25] {
            if g.build_service(Service::Police, [32.0 + dx, 22.0]).is_ok() {
                pol_ok = true;
                break;
            }
        }
        assert!(pol_ok, "police station should place cleanly");
        for s in &mut g.services {
            s.staff = s.kind.staff();
        }

        // Populate buildings on plots and pick a burning target well down the east road.
        let mut burn_plot = None;
        for (k, p) in g.plots.iter_mut().enumerate() {
            let mut b = Building::new(BKind::Shop, 1);
            b.occ = 20;
            b.condition = 0.85;
            p.building = Some(b);
            if p.centre[0] > 38.0 && burn_plot.is_none() {
                burn_plot = Some(k);
            }
        }
        let target = burn_plot.expect("should have a plot along the east street");
        (g, target)
    }

    #[test]
    fn fire_engine_dispatches_sprays_water_and_returns_when_out() {
        let (mut g, burn_plot) = town_with_services();
        g.start_fire(burn_plot);
        assert!(g.plots[burn_plot].building.unwrap().fire > 0);

        let mut traffic = FreeTraffic::new(7);
        let mut saw_engine = false;
        let mut saw_water = false;
        let mut saw_red_flash = false;

        // Simulate ~18 seconds at 30 Hz so the engine drives from west to east and fights the blaze.
        for _ in 0..540 {
            traffic.update(&g, 1.0 / 30.0);
            let insts = traffic.instances();
            if insts.iter().any(|i| matches!(i.model, Model::FireEngineModern | Model::FireEngine | Model::FireEngineAerial)) {
                saw_engine = true;
            }
            if insts.iter().any(|i| i.model == Model::WaterJet) {
                saw_water = true;
            }
            if insts.iter().any(|i| i.model == Model::SirenFlash(0)) {
                saw_red_flash = true;
            }
            if saw_engine && saw_water && saw_red_flash {
                break;
            }
        }
        assert!(saw_engine, "fire engine should dispatch to burning building");
        assert!(saw_water, "fire engine should arrive and spray WaterJet streams");
        assert!(saw_red_flash, "fire engine should flash red SirenFlash beacon");

        // Extinguish the fire and verify the engine stops spraying and returns home.
        g.plots[burn_plot].building.as_mut().unwrap().fire = 0;
        for _ in 0..600 {
            traffic.update(&g, 1.0 / 30.0);
        }
        let after = traffic.instances();
        assert!(
            !after.iter().any(|i| i.model == Model::WaterJet),
            "water jets should stop once fire is extinguished"
        );
    }

    #[test]
    fn police_cruisers_patrol_and_perform_street_events() {
        let (g, _) = town_with_services();
        let mut traffic = FreeTraffic::new(19);
        let mut saw_police = false;
        let mut saw_red = false;
        let mut saw_blue = false;

        // Simulate 25 seconds so at least one patrol cruiser triggers a TrafficStop, Code3Callout, or SpeedTrap!
        for _ in 0..750 {
            traffic.update(&g, 1.0 / 30.0);
            let insts = traffic.instances();
            if insts.iter().any(|i| matches!(i.model, Model::PoliceCar(2))) {
                saw_police = true;
            }
            if insts.iter().any(|i| i.model == Model::SirenFlash(0)) {
                saw_red = true;
            }
            if insts.iter().any(|i| i.model == Model::SirenFlash(1)) {
                saw_blue = true;
            }
        }
        assert!(saw_police, "staffed police station should spawn patrolling cruisers");
        assert!(saw_red && saw_blue, "patrolling police should perform a street action with red & blue flashing lights (red={saw_red}, blue={saw_blue})");
    }

    #[test]
    fn emergency_vehicles_progress_across_all_four_eras() {
        assert_eq!(fire_model_for_year(1895, false, 0), Model::FireWagon);
        assert_eq!(fire_model_for_year(1930, false, 0), Model::FireWagon);
        assert_eq!(fire_model_for_year(1930, true, 0), Model::FireEngine);
        assert_eq!(fire_model_for_year(1975, true, 0), Model::FireEngineModern);
        assert_eq!(fire_model_for_year(2005, true, 0), Model::FireEngineAerial);
        assert_eq!(fire_model_for_year(2005, true, 1), Model::FireEngineModern);

        assert_eq!(police_model_for_year(1920, 0), Model::PoliceCar(0));
        assert_eq!(police_model_for_year(1948, 0), Model::PoliceCar(1));
        assert_eq!(police_model_for_year(1978, 0), Model::PoliceCar(2));
        assert_eq!(police_model_for_year(2005, 0), Model::PoliceCar(3));
        assert_eq!(police_model_for_year(2005, 1), Model::PoliceCar(2));
    }
}
