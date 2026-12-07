//! Sewers and where the town's water comes from.
//!
//! Sewers are laid under streets (the Sewer tool, dragged like a road).
//! A sewer network works once it drains somewhere: an outfall where a
//! sewered street meets water, or a sewage works (from 1915) beside it.
//! Lots along a working sewer lose their privies, so their wells and
//! their crowding breed less disease.
//!
//! The sewage has to go somewhere. Untreated sewage into a river fouls
//! the water downstream (rivers flow east, to higher x); into a lake it
//! fouls the lake; the sea takes it away. A waterworks draws from a river
//! or lake beside it (its intake) and drinks whatever is upstream of it.
//! One with no fresh water beside it sinks deep wells instead: less water,
//! but nothing from the sewers reaches it. Filters take out some of the
//! sewage, chlorine most; a sewage works treats what drains through it.

use std::collections::VecDeque;

use crate::traffic::neighbors;
use crate::*;

/// Laying a sewer under one street tile, and keeping it.
pub const SEWER_COST: f64 = 30.0;
pub const SEWER_UPKEEP: f64 = 0.15;
/// Sewage treatment arrives (activated sludge, 1914).
pub const SEWAGE_WORKS_YEAR: i32 = 1915;
/// People one fully staffed sewage works can treat.
pub const SEWAGE_CAPACITY: f32 = 5000.0;
/// Share of the sewage a works leaves untreated.
pub const TREATED_LEFT: f32 = 0.12;
/// Untreated sewage of this many people fouls an intake right beside the
/// outfall completely.
pub const SEWAGE_FOUL: f32 = 1500.0;
/// Tiles downstream over which a river carries sewage away (halving every
/// this many tiles).
pub const RIVER_HALF: f32 = 24.0;
/// A works on deep wells supplies this share of a river works' people.
pub const WELLS_CAPACITY: f32 = 0.65;
/// Share of the sewage in its intake water that each water technology
/// leaves in: settling, sand filters, chlorine.
pub const INTAKE_PASS: [f32; 3] = [1.0, 0.5, 0.12];
/// On a lot with sewers: how much of a well's risk and of crowding's
/// remains.
pub const SEWERED_WELL: f32 = 0.55;
pub const SEWERED_CROWD: f32 = 0.4;

/// Untreated sewage reaching the water at a tile, in people.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Discharge {
    pub at: usize,
    pub people: f32,
    /// Through a sewage works (most of it treated).
    pub treated: bool,
}

/// Where a waterworks draws from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Intake {
    /// The water tile it draws from (river or lake).
    Fresh(usize),
    DeepWells,
}

impl World {
    /// Water and the bridges over it: one body of water.
    fn wet(&self, i: usize) -> bool {
        let t = &self.tiles[i];
        t.kind == Kind::Water || t.bridge
    }

    /// Label each body of water: `bodies[i]` is its number (or u32::MAX on
    /// land), and `sea[k]` says whether body k is the sea (reaches the map
    /// edge and isn't a river).
    pub fn water_bodies(&self) -> (Vec<u32>, Vec<bool>) {
        let mut bodies = vec![u32::MAX; N];
        let mut sea = Vec::new();
        for s in 0..N {
            if bodies[s] != u32::MAX || !self.wet(s) {
                continue;
            }
            let k = sea.len() as u32;
            let (mut edge, mut river) = (false, false);
            let mut q = VecDeque::from([s]);
            bodies[s] = k;
            while let Some(i) = q.pop_front() {
                edge |= on_edge(i);
                river |= self.tiles[i].river;
                for j in neighbors(i) {
                    if bodies[j] == u32::MAX && self.wet(j) {
                        bodies[j] = k;
                        q.push_back(j);
                    }
                }
            }
            sea.push(edge && !river);
        }
        (bodies, sea)
    }

    /// Where the waterworks anchored at w draws its water.
    pub fn intake(&self, w: usize) -> Intake {
        let (bodies, sea) = &self.bodies;
        self.around(w)
            .into_iter()
            .filter(|&j| bodies.get(j).is_some_and(|&b| b != u32::MAX && !sea[b as usize]))
            .min_by_key(|&j| (j % W, j / W))
            .map(Intake::Fresh)
            .unwrap_or(Intake::DeepWells)
    }

    /// Monthly, before the water: which lots have working sewers and where
    /// the sewage goes.
    pub(crate) fn compute_sewers(&mut self) {
        self.bodies = self.water_bodies();
        for t in self.tiles.iter_mut() {
            t.sewered = false;
        }
        self.discharges.clear();
        let mut seen = vec![false; N];
        for s in 0..N {
            if seen[s] || !self.has_sewer(s) {
                continue;
            }
            // One network.
            let mut net = Vec::new();
            let mut q = VecDeque::from([s]);
            seen[s] = true;
            while let Some(i) = q.pop_front() {
                net.push(i);
                for j in neighbors(i) {
                    if !seen[j] && self.has_sewer(j) {
                        seen[j] = true;
                        q.push_back(j);
                    }
                }
            }
            // A staffed sewage works beside it, or else the lowest outfall.
            let works = net
                .iter()
                .flat_map(|&i| neighbors(i))
                .map(|j| self.anchor(j))
                .find(|&a| self.tiles[a].kind == Kind::Service(SKind::SewageWorks) && self.tiles[a].staff > 0);
            let outfall = net.iter().copied().filter(|&i| neighbors(i).any(|j| self.wet(j))).min_by(|&a, &b| self.ground(a).total_cmp(&self.ground(b)));
            if works.is_none() && outfall.is_none() {
                continue;
            }
            let mut people = 0.0;
            let mut lots = Vec::new();
            for &i in &net {
                for l in neighbors(i) {
                    if self.tiles[l].building.is_some() && !lots.contains(&l) {
                        lots.push(l);
                        let b = self.tiles[l].building.as_ref().unwrap();
                        people += if b.kind.zone() == Zone::Res { b.occ as f32 } else { b.occ as f32 * 0.4 };
                    }
                }
            }
            for &l in &lots {
                self.tiles[l].sewered = true;
            }
            match works {
                Some(a) => {
                    let t = &self.tiles[a];
                    let staffing = (t.staff as f32 / SKind::SewageWorks.staff() as f32).min(1.0);
                    let cap = SEWAGE_CAPACITY * staffing;
                    let left = people.min(cap) * TREATED_LEFT + (people - cap).max(0.0);
                    let at = self.around(a).into_iter().find(|&j| self.wet(j)).unwrap_or(a);
                    self.discharges.push(Discharge { at, people: left, treated: true });
                }
                None => {
                    let o = outfall.unwrap();
                    let at = neighbors(o).find(|&j| self.wet(j)).unwrap();
                    self.discharges.push(Discharge { at, people, treated: false });
                }
            }
        }
    }

    pub fn has_sewer(&self, i: usize) -> bool {
        let t = &self.tiles[i];
        t.sewer && t.kind.is_road()
    }

    /// Sewage (in people) reaching water drawn at tile `at`.
    pub fn sewage_at(&self, at: usize) -> f32 {
        let (bodies, sea) = &self.bodies;
        let Some(&b) = bodies.get(at) else { return 0.0 };
        if b == u32::MAX || sea[b as usize] {
            return 0.0;
        }
        let river = self.tiles[at].river;
        let (ax, ay) = ((at % W) as f32, (at / W) as f32);
        self.discharges
            .iter()
            .filter(|d| bodies[d.at] == b)
            .map(|d| {
                let (dx, dy) = ((d.at % W) as f32, (d.at / W) as f32);
                if river {
                    // Only what is upstream; it thins as it goes.
                    if dx > ax { 0.0 } else { d.people * 0.5f32.powf((ax - dx) / RIVER_HALF) }
                } else {
                    // A lake spreads it about.
                    d.people / (1.0 + ((ax - dx).abs() + (ay - dy).abs()) / 12.0)
                }
            })
            .sum()
    }

    /// How fouled by sewage the water a works draws is (0 clean .. 1).
    pub fn intake_sewage(&self, w: usize) -> f32 {
        match self.intake(w) {
            Intake::Fresh(at) => (self.sewage_at(at) / SEWAGE_FOUL).min(1.0),
            Intake::DeepWells => 0.0,
        }
    }

    /// Share of residents on a working sewer.
    pub fn sewered_share(&self) -> f32 {
        let (mut on, mut all) = (0.0f32, 0.0f32);
        for t in &self.tiles {
            if let Some(b) = &t.building
                && b.kind.zone() == Zone::Res
            {
                all += b.occ as f32;
                if t.sewered {
                    on += b.occ as f32;
                }
            }
        }
        if all > 0.0 { on / all } else { 0.0 }
    }

    /// Warn once when sewage first reaches a waterworks' intake.
    pub(crate) fn sewage_month(&mut self) {
        if self.sewage_warned {
            return;
        }
        let works: Vec<usize> = (0..N).filter(|&i| self.tiles[i].kind == Kind::Service(SKind::Waterworks)).collect();
        for w in works {
            let s = self.intake_sewage(w);
            if s > 0.15 {
                self.sewage_warned = true;
                let (x, y) = (w % W, w / W);
                let fix = if self.year() >= SEWAGE_WORKS_YEAR {
                    "Run the sewers out below the intake, or treat the sewage at a sewage works."
                } else {
                    "Run the sewers out downstream of the intake (rivers flow east), or sand filters and chlorine will help when they come."
                };
                self.say(&format!("The waterworks at ({x},{y}) is drinking the town's sewage from upstream. {fix}"));
                break;
            }
        }
    }
}

/// A camera set for screenshots (`--sewers`): on a map with a river, a
/// street of tenements with a sewer running out into the river, and a
/// waterworks drinking from it a little downstream. Returns the middle of
/// the scene.
pub fn sewer_showcase(w: &mut World) -> Option<usize> {
    w.owned = land::all_owned();
    w.money = w.money.max(1e6);
    let clear = |w: &World, x: usize, y: usize| w.tiles[idx(x, y)].kind == Kind::Empty && w.slope(idx(x, y)) < MAX_BUILD_SLOPE;
    for x0 in OX + 16..OX + VW - 16 {
        if !(OY..OY + VH).any(|y| w.tiles[idx(x0, y)].river) {
            continue;
        }
        for s in [-1i32, 1] {
            // The river's edge on this side, then the street four rows in.
            let mut e = (OY..OY + VH).find(|&y| w.tiles[idx(x0, y)].river).unwrap() as i32;
            while w.tiles[idx(x0, (e + s) as usize)].river {
                e += s;
            }
            let street = (e + 4 * s) as usize;
            let xs = x0 - 10..x0 + 12;
            let at = |x: usize, d: i32| (x, (e + d * s) as usize);
            let wet = |(x, y): (usize, usize)| neighbors(idx(x, y)).any(|j| w.tiles[j].kind == Kind::Water);
            let free = |(x, y): (usize, usize)| clear(w, x, y);
            let ok = xs.clone().all(|x| (2..=5).all(|d| free(at(x, d))))
                && (1..=3).all(|d| free(at(x0 - 6, d)) && free(at(x0 + 9, d)))
                && wet(at(x0 - 6, 1))
                && free(at(x0 + 7, 1))
                && free(at(x0 + 8, 1))
                && (wet(at(x0 + 7, 1)) || wet(at(x0 + 8, 1)));
            if !ok {
                continue;
            }
            let row = |x: usize, d: i32| idx(x, (e + d * s) as usize);
            w.apply(Tool::Road, &xs.clone().map(|x| idx(x, street)).collect::<Vec<_>>());
            // The lane down to the outfall, and the waterworks' lane.
            let lane: Vec<usize> = (1..4).map(|d| row(x0 - 6, d)).collect();
            w.apply(Tool::Road, &lane);
            let wlane: Vec<usize> = (1..4).map(|d| row(x0 + 9, d)).collect();
            w.apply(Tool::Road, &wlane);
            let works = row(x0 + 7, 1);
            w.apply(Tool::Service(SKind::Waterworks), &[works]);
            let works = w.anchor(works);
            // Tenements both sides of the street, upstream of the works.
            for x in x0 - 10..x0 + 4 {
                for d in [3, 5] {
                    let i = row(x, d);
                    if w.tiles[i].kind == Kind::Empty {
                        w.tiles[i].kind = Kind::Lot(Zone::Res);
                        let mut b = Building::new(BKind::Tenement);
                        b.occ = b.cap;
                        w.tiles[i].building = Some(b);
                    }
                }
            }
            let mut sewer: Vec<usize> = (x0 - 10..x0 + 4).map(|x| idx(x, street)).collect();
            sewer.extend(&lane);
            w.apply(Tool::Sewer, &sewer);
            // From 1915, a sewage works by the outfall treats it.
            if w.year() >= SEWAGE_WORKS_YEAR {
                for x in [x0 - 8, x0 - 5] {
                    let p = w.apply(Tool::Service(SKind::SewageWorks), &[row(x, 1)]);
                    if p.note.is_none() && !p.ops.is_empty() {
                        let a = w.anchor(row(x, 1));
                        w.tiles[a].staff = SKind::SewageWorks.staff();
                        break;
                    }
                }
            }
            w.refresh_network();
            if let Kind::Service(_) = w.tiles[works].kind {
                w.tiles[works].eff_jobs = SKind::Waterworks.staff();
                w.tiles[works].staff = SKind::Waterworks.staff();
            }
            w.compute_sewers();
            w.compute_water();
            return Some(idx(x0, street));
        }
    }
    None
}
