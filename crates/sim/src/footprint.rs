//! Buildings bigger than one tile. A service or landmark sits on its anchor
//! tile (the corner with the smallest x and y), which keeps its kind, staff
//! and technology; the other tiles it covers are `Kind::Annex(anchor)`.
//! The anchor's `foot` holds the size it was built at, so a footprint can be
//! turned either way.

use crate::traffic::neighbors;
use crate::*;

/// Most a footprint's ground may fall across it (it stands on a plinth).
pub const MAX_FOOT_DROP: f32 = 1.2;

impl SKind {
    /// Width and depth in tiles, unturned.
    pub fn footprint(self) -> (usize, usize) {
        match self {
            SKind::Police | SKind::Fire | SKind::Park | SKind::GrainElevator => (1, 1),
            SKind::School | SKind::Hospital | SKind::Waterworks | SKind::Port | SKind::SewageWorks => (2, 1),
            SKind::College | SKind::Asylum => (2, 2),
            SKind::RailYard => (3, 1),
            SKind::SteelWorks | SKind::Fairground | SKind::Mall | SKind::TownCentre => (3, 2),
        }
    }
}

/// Where a service would go: its anchor and size (turned or not).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    pub anchor: usize,
    pub w: usize,
    pub h: usize,
}

impl Site {
    pub fn tiles(self) -> impl Iterator<Item = usize> {
        let (x0, y0) = (self.anchor % W, self.anchor / W);
        (0..self.h).flat_map(move |dy| (0..self.w).map(move |dx| idx(x0 + dx, y0 + dy)))
    }
}

impl World {
    /// The anchor of the building covering tile i (i itself unless an annex).
    pub fn anchor(&self, i: usize) -> usize {
        match self.tiles[i].kind {
            Kind::Annex(a) => a as usize,
            _ => i,
        }
    }

    /// The service standing on tile i, annexes included.
    pub fn service_at(&self, i: usize) -> Option<SKind> {
        match self.tiles[self.anchor(i)].kind {
            Kind::Service(s) => Some(s),
            _ => None,
        }
    }

    /// The footprint of the building anchored at a.
    pub fn site_of(&self, a: usize) -> Site {
        let f = self.tiles[a].foot;
        Site { anchor: a, w: (f[0] as usize).max(1), h: (f[1] as usize).max(1) }
    }

    /// Tiles round a footprint (its frontage), without the footprint.
    pub fn around(&self, a: usize) -> Vec<usize> {
        let site = self.site_of(a);
        if site.w * site.h == 1 {
            return neighbors(a).collect();
        }
        let inside: Vec<usize> = site.tiles().collect();
        let mut out = Vec::new();
        for &i in &inside {
            for j in neighbors(i) {
                if !inside.contains(&j) && !out.contains(&j) {
                    out.push(j);
                }
            }
        }
        out
    }

    /// Why a footprint can't go here, if it can't.
    pub fn site_refused(&self, s: SKind, site: Site) -> Option<String> {
        self.site_check(s, site, true)
    }

    fn site_check(&self, s: SKind, site: Site, owned: bool) -> Option<String> {
        let (x0, y0) = (site.anchor % W, site.anchor / W);
        if x0 + site.w > W || y0 + site.h > H {
            return Some("Off the edge of the map".into());
        }
        let tiles: Vec<usize> = site.tiles().collect();
        if owned && tiles.iter().any(|&i| !self.owns(i)) {
            return Some("The town doesn't own all this land: buy it first (J)".into());
        }
        if tiles.iter().any(|&i| !self.empty_land(i) || on_edge(i)) {
            return Some(format!("{} needs clear land ({}x{})", s.name(), site.w, site.h));
        }
        if tiles.iter().any(|&i| self.slope(i) > MAX_BUILD_SLOPE) {
            return Some("Too steep to build on".into());
        }
        let (lo, hi) = tiles.iter().map(|&i| self.ground(i)).fold((f32::MAX, f32::MIN), |(a, b), g| (a.min(g), b.max(g)));
        if hi - lo > MAX_FOOT_DROP {
            return Some("The ground falls too far across it".into());
        }
        let mut front = Vec::new();
        for &i in &tiles {
            for j in neighbors(i) {
                if !tiles.contains(&j) {
                    front.push(j);
                }
            }
        }
        if !front.iter().any(|&j| self.tiles[j].kind.is_road()) {
            return Some(format!("{} must face a road", s.name()));
        }
        if s == SKind::Port && !front.iter().any(|&j| self.tiles[j].kind == Kind::Water) {
            return Some("A port must be on the waterfront".into());
        }
        if s == SKind::SewageWorks && !front.iter().any(|&j| self.tiles[j].kind == Kind::Water || self.tiles[j].bridge) {
            return Some("A sewage works must be on the water, to let out what it has treated".into());
        }
        if s == SKind::GrainElevator && !front.iter().any(|&j| self.tiles[j].kind.is_rail()) {
            return Some("A grain elevator must stand beside the railway".into());
        }
        if s == SKind::RailYard && !front.iter().any(|&j| self.tiles[j].kind == Kind::Rail) {
            return Some("A rail yard must be beside the railway".into());
        }
        None
    }

    /// The footprint a service placed at cell c takes: turned the way the
    /// player asked first, with c at its corner, then shifted or turned to
    /// fit round c. Err holds why the first choice failed.
    pub fn service_site(&self, s: SKind, c: usize, turned: bool) -> Result<Site, String> {
        self.fit(s, c, turned, true)
    }

    /// A footprint for a landmark the state or a company offers at c (they
    /// buy their own land).
    pub fn offer_fit(&self, s: SKind, c: usize) -> Option<Site> {
        self.fit(s, c, false, false).ok()
    }

    fn fit(&self, s: SKind, c: usize, turned: bool, owned: bool) -> Result<Site, String> {
        let (w0, h0) = s.footprint();
        let mut sizes = vec![if turned { (h0, w0) } else { (w0, h0) }];
        if w0 != h0 {
            sizes.push(if turned { (w0, h0) } else { (h0, w0) });
        }
        let (cx, cy) = (c % W, c / W);
        let mut first = None;
        for (w, h) in sizes {
            for oy in 0..h {
                for ox in 0..w {
                    if ox > cx || oy > cy {
                        continue;
                    }
                    let site = Site { anchor: idx(cx - ox, cy - oy), w, h };
                    match self.site_check(s, site, owned) {
                        None => return Ok(site),
                        Some(why) => {
                            first.get_or_insert(why);
                        }
                    }
                }
            }
        }
        Err(first.unwrap_or_else(|| "Off the edge of the map".into()))
    }

    /// The ops that put service s on a site.
    pub fn place_ops(s: SKind, site: Site) -> Vec<Op> {
        let mut ops = vec![Op::Set(site.anchor, Kind::Service(s))];
        for i in site.tiles() {
            if i != site.anchor {
                ops.push(Op::Set(i, Kind::Annex(site.anchor as u16)));
            }
        }
        ops
    }

    /// The ops that clear the building covering tile i.
    pub fn clear_ops(&self, i: usize) -> Vec<Op> {
        let a = self.anchor(i);
        self.site_of(a).tiles().filter(|&j| j == a || self.tiles[j].kind == Kind::Annex(a as u16)).map(|j| Op::Set(j, Kind::Empty)).collect()
    }

    /// Put service s on a site directly (offers, the demo town).
    pub fn put_service(&mut self, s: SKind, site: Site) {
        for op in World::place_ops(s, site) {
            self.set_kind(op);
        }
    }

    pub(crate) fn set_kind(&mut self, op: Op) {
        let Op::Set(i, k) = op else { return };
        self.tiles[i] = Tile::new(k);
        self.grow_foot(i, k);
    }

    /// Keep an anchor's recorded size in step as its tiles are set.
    pub(crate) fn grow_foot(&mut self, i: usize, k: Kind) {
        match k {
            Kind::Annex(a) => {
                let a = a as usize;
                let (dx, dy) = ((i % W).saturating_sub(a % W) + 1, (i / W).saturating_sub(a / W) + 1);
                let f = &mut self.tiles[a].foot;
                f[0] = f[0].max(dx as u8).max(1);
                f[1] = f[1].max(dy as u8).max(1);
            }
            Kind::Service(_) => {
                let f = &mut self.tiles[i].foot;
                if f[0] == 0 {
                    *f = [1, 1];
                }
            }
            _ => self.tiles[i].foot = [0, 0],
        }
    }
}
