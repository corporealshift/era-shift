//! Era Shift: desktop front end (macroquad). All game rules live in `sim`.

use era_shift::sim::traffic::CAP_NARROW;
use era_shift::sim::*;
use macroquad::prelude::*;

mod view3d;

const TS: f32 = 16.0; // tile size in world pixels
const TOP: f32 = 34.0;
const BOTTOM: f32 = 58.0;
const PANEL: f32 = 290.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Overlay {
    None,
    Access,
    Condition,
    Desirability,
    Occupancy,
    Traffic,
    Crime,
    Pollution,
    Police,
    FireDanger,
    School,
}

impl Overlay {
    const LIST: [(Overlay, KeyCode, &'static str); 10] = [
        (Overlay::Access, KeyCode::Q, "Q Access"),
        (Overlay::Condition, KeyCode::W, "W Condition"),
        (Overlay::Desirability, KeyCode::E, "E Desirability"),
        (Overlay::Occupancy, KeyCode::R, "R Occupancy"),
        (Overlay::Traffic, KeyCode::T, "T Traffic"),
        (Overlay::Crime, KeyCode::Y, "Y Crime"),
        (Overlay::Pollution, KeyCode::U, "U Pollution"),
        (Overlay::Police, KeyCode::I, "I Police"),
        (Overlay::FireDanger, KeyCode::O, "O Fire danger"),
        (Overlay::School, KeyCode::P, "P Schools"),
    ];
    fn label(self) -> &'static str {
        Self::LIST.iter().find(|o| o.0 == self).map(|o| o.2).unwrap_or("")
    }
}

const TOOL_KEYS: [KeyCode; 27] = [
    KeyCode::Key1,
    KeyCode::Key2,
    KeyCode::Key3,
    KeyCode::Key4,
    KeyCode::Key5,
    KeyCode::Key6,
    KeyCode::Key7,
    KeyCode::Key8,
    KeyCode::Key9,
    KeyCode::Key0,
    KeyCode::Minus,
    KeyCode::Z,
    KeyCode::X,
    KeyCode::C,
    KeyCode::V,
    KeyCode::B,
    KeyCode::N,
    KeyCode::M,
    KeyCode::L,
    KeyCode::G,
    KeyCode::F,
    KeyCode::J,
    KeyCode::K,
    KeyCode::Semicolon,
    KeyCode::Apostrophe,
    KeyCode::Slash,
    KeyCode::Equal,
];
const TOOL_KEY_LABELS: [&str; 27] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "Z", "X", "C", "V", "B", "N", "M", "L", "G", "F", "J", "K", ";", "'", "/", "="];
const TOOL_SHORT: [&str; 27] = [
    "Road", "Rail", "Depot", "Streetcar", "Homes", "Industry", "Shops", "Bulldoze", "Widen", "Parking", "Unrail",
    "Police", "Fire", "School", "College", "Port", "Park", "Hospital", "Levee", "Water", "Farms", "Land", "Mall", "Sewer", "Sewage", "Elevator", "Expressway",
];

fn service_color(s: SKind) -> Color {
    match s {
        SKind::Police => Color::new(0.20, 0.30, 0.75, 1.0),
        SKind::Fire => Color::new(0.80, 0.18, 0.12, 1.0),
        SKind::School => Color::new(0.90, 0.60, 0.15, 1.0),
        SKind::College => Color::new(0.45, 0.20, 0.50, 1.0),
        SKind::Port => Color::new(0.10, 0.50, 0.55, 1.0),
        SKind::Park => Color::new(0.25, 0.60, 0.25, 1.0),
        SKind::Hospital => Color::new(0.92, 0.92, 0.92, 1.0),
        SKind::Waterworks => Color::new(0.30, 0.55, 0.85, 1.0),
        SKind::SewageWorks => Color::new(0.45, 0.42, 0.25, 1.0),
        SKind::GrainElevator => Color::new(0.70, 0.55, 0.25, 1.0),
        SKind::SteelWorks => Color::new(0.35, 0.25, 0.22, 1.0),
        SKind::RailYard => Color::new(0.45, 0.40, 0.35, 1.0),
        SKind::Fairground => Color::new(0.95, 0.80, 0.40, 1.0),
        SKind::Asylum => Color::new(0.50, 0.48, 0.45, 1.0),
        SKind::Mall => Color::new(0.85, 0.45, 0.60, 1.0),
        SKind::TownCentre => Color::new(0.55, 0.70, 0.45, 1.0),
    }
}

fn service_letter(s: SKind) -> &'static str {
    match s {
        SKind::Police => "P",
        SKind::Fire => "F",
        SKind::School => "S",
        SKind::College => "U",
        SKind::Port => "H",
        SKind::Park => "*",
        SKind::Hospital => "+",
        SKind::Waterworks => "~",
        SKind::SewageWorks => "s",
        SKind::GrainElevator => "g",
        SKind::SteelWorks => "W",
        SKind::RailYard => "Y",
        SKind::Fairground => "E",
        SKind::Asylum => "A",
        SKind::Mall => "$",
        SKind::TownCentre => "T",
    }
}

struct Game {
    world: World,
    demo: bool,
    seed: u64,
    cam: Vec2, // world-pixel position at the screen origin of the map view
    zoom: f32,
    tool: Tool,
    overlay: Overlay,
    speed: u32, // 0 paused, 1, 3
    acc: f32,
    drag: Option<(usize, usize)>,
    pan_from: Option<(Vec2, Vec2)>,
    toast: Option<(String, f32)>,
    pop_series: Vec<u32>,
    reached_1930: bool,
    /// The money warning last shown.
    alarm_seen: finance::Alarm,
    three_d: bool,
    v3d: view3d::View3D,
    /// When F9 was first pressed (a second press loads).
    load_armed: Option<f64>,
}

fn window_conf() -> macroquad::conf::Conf {
    macroquad::conf::Conf {
        miniquad_conf: Conf {
            window_title: "Era Shift".to_owned(),
            window_width: 1440,
            window_height: 920,
            high_dpi: false,
            sample_count: 4,
            ..Default::default()
        },
        // The 3D view draws big batched meshes.
        draw_call_vertex_capacity: 65_536,
        draw_call_index_capacity: 200_000,
        ..Default::default()
    }
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
}

/// Red (bad) -> yellow -> green (good).
fn heat(v: f32) -> Color {
    let v = v.clamp(0.0, 1.0);
    if v < 0.5 {
        lerp_color(Color::new(0.80, 0.15, 0.12, 1.0), Color::new(0.95, 0.80, 0.20, 1.0), v * 2.0)
    } else {
        lerp_color(Color::new(0.95, 0.80, 0.20, 1.0), Color::new(0.20, 0.70, 0.25, 1.0), (v - 0.5) * 2.0)
    }
}

fn shade(c: Color, k: f32) -> Color {
    Color::new(c.r * k, c.g * k, c.b * k, c.a)
}

fn building_color(k: BKind) -> Color {
    match k {
        BKind::Rowhouse => Color::new(0.72, 0.36, 0.30, 1.0),
        BKind::Tenement => Color::new(0.56, 0.25, 0.22, 1.0),
        BKind::Detached => Color::new(0.93, 0.87, 0.72, 1.0),
        BKind::Apartment => Color::new(0.86, 0.80, 0.66, 1.0),
        BKind::Mill => Color::new(0.42, 0.38, 0.34, 1.0),
        BKind::Factory => Color::new(0.58, 0.54, 0.48, 1.0),
        BKind::Shop => Color::new(0.33, 0.43, 0.70, 1.0),
        BKind::Store => Color::new(0.48, 0.64, 0.88, 1.0),
        BKind::Farm => Color::new(0.82, 0.68, 0.36, 1.0),
        BKind::Cottage => Color::new(0.90, 0.80, 0.62, 1.0),
        BKind::Townhouse => Color::new(0.78, 0.55, 0.42, 1.0),
        BKind::Garden => Color::new(0.80, 0.74, 0.60, 1.0),
        BKind::Tower => Color::new(0.70, 0.72, 0.74, 1.0),
        BKind::Office => Color::new(0.40, 0.55, 0.70, 1.0),
    }
}

fn zone_color(z: Zone) -> Color {
    match z {
        Zone::Res => Color::new(0.45, 0.72, 0.42, 1.0),
        Zone::Ind => Color::new(0.80, 0.70, 0.35, 1.0),
        Zone::Com => Color::new(0.45, 0.60, 0.85, 1.0),
        Zone::Farm => Color::new(0.85, 0.70, 0.38, 1.0),
    }
}

fn tool_color(t: Tool) -> Color {
    match t {
        Tool::Road | Tool::Widen | Tool::ElevatedRoad => Color::new(0.45, 0.45, 0.45, 1.0),
        Tool::Expressway => Color::new(0.30, 0.30, 0.34, 1.0),
        Tool::Levee => Color::new(0.40, 0.55, 0.30, 1.0),
        Tool::Sewer => Color::new(0.45, 0.42, 0.25, 1.0),
        Tool::Rail | Tool::RemoveRail | Tool::ElevatedRail => Color::new(0.45, 0.32, 0.22, 1.0),
        Tool::Depot => Color::new(0.50, 0.30, 0.55, 1.0),
        Tool::Streetcar => Color::new(0.85, 0.68, 0.15, 1.0),
        Tool::Zone(z) => zone_color(z),
        Tool::Bulldoze => Color::new(0.70, 0.25, 0.20, 1.0),
        Tool::Parking => Color::new(0.70, 0.70, 0.68, 1.0),
        Tool::Service(s) => service_color(s),
        Tool::BuyLand => Color::new(0.85, 0.75, 0.30, 1.0),
    }
}

impl Game {
    fn new(seed: u64, demo: bool) -> Self {
        let mut world = if demo { World::new(seed) } else { World::generated(seed) };
        if demo {
            demo_town(&mut world);
            world.say("Demo town loaded: a working rail-era town. Fast-forward to see 1915 arrive.");
        }
        let mut g = Game {
            world,
            demo,
            seed,
            cam: vec2(0.0, 0.0),
            zoom: 1.0,
            tool: Tool::Road,
            overlay: Overlay::None,
            speed: 0,
            acc: 0.0,
            drag: None,
            pan_from: None,
            toast: None,
            pop_series: Vec::new(),
            reached_1930: false,
            alarm_seen: finance::Alarm::Fine,
            three_d: true,
            v3d: view3d::View3D::new(),
            load_armed: None,
        };
        g.fit_view();
        g
    }

    fn view_rect(&self) -> Rect {
        Rect::new(0.0, TOP, screen_width() - PANEL, screen_height() - TOP - BOTTOM)
    }

    fn fit_view(&mut self) {
        let v = self.view_rect();
        self.zoom = (v.w.min(v.h) / (W as f32 * TS)).max(0.3);
        let map = W as f32 * TS * self.zoom;
        self.cam = vec2(-(v.w - map) / 2.0 / self.zoom, -(v.h - map) / 2.0 / self.zoom);
    }

    fn to_screen(&self, wp: Vec2) -> Vec2 {
        let v = self.view_rect();
        (wp - self.cam) * self.zoom + vec2(v.x, v.y)
    }

    fn to_world(&self, sp: Vec2) -> Vec2 {
        let v = self.view_rect();
        (sp - vec2(v.x, v.y)) / self.zoom + self.cam
    }

    fn tile_at(&self, sp: Vec2) -> Option<(usize, usize)> {
        if !self.view_rect().contains(sp) {
            return None;
        }
        if self.three_d {
            return self.v3d.pick(sp);
        }
        let w = self.to_world(sp) / TS;
        (w.x >= 0.0 && w.y >= 0.0 && (w.x as usize) < W && (w.y as usize) < H).then(|| (w.x as usize, w.y as usize))
    }

    fn toast(&mut self, s: impl Into<String>) {
        let s = s.into();
        let secs = 3.0 + s.len() as f32 / 25.0;
        self.toast = Some((s, secs));
    }

    fn drag_cells(&self, a: (usize, usize), b: (usize, usize)) -> Vec<usize> {
        drag_cells(self.tool, a, b)
    }

    fn select_tool(&mut self, t: Tool) {
        if let Some(why) = self.world.tool_locked(t) {
            self.toast(why);
            return;
        }
        self.tool = t;
    }

    fn input(&mut self) {
        let mouse = Vec2::from(mouse_position());
        // Keyboard
        let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
        for (i, k) in TOOL_KEYS.iter().enumerate() {
            if is_key_pressed(*k) && !ctrl {
                self.select_tool(Tool::ALL[i]);
            }
        }
        for (o, k, _) in Overlay::LIST {
            if is_key_pressed(k) {
                self.overlay = if self.overlay == o { Overlay::None } else { o };
            }
        }
        if is_key_pressed(KeyCode::Space) {
            self.speed = if self.speed == 0 { 1 } else { 0 };
        }
        if is_key_pressed(KeyCode::LeftBracket) {
            self.speed = 1;
        }
        if is_key_pressed(KeyCode::RightBracket) {
            self.speed = 3;
        }
        if is_key_pressed(KeyCode::Tab) {
            self.speed = if self.speed == 3 { 1 } else { 3 };
        }
        if is_key_pressed(KeyCode::Escape) {
            self.drag = None;
        }
        if is_key_pressed(KeyCode::Home) {
            self.fit_view();
            self.v3d.reset();
        }
        if self.world.offer.is_some() {
            if is_key_pressed(KeyCode::Enter) {
                self.world.accept_offer();
                return;
            }
            if is_key_pressed(KeyCode::Backspace) {
                self.world.decline_offer();
                return;
            }
        }
        if is_key_pressed(KeyCode::F6) {
            self.world.adjust_tax(-1.0);
        }
        if is_key_pressed(KeyCode::F7) {
            self.world.adjust_tax(1.0);
        }
        if is_key_pressed(KeyCode::F10) {
            let msg = self.world.issue_bond();
            self.toast(msg);
        }
        if is_key_pressed(KeyCode::F11) {
            let msg = self.world.repay_bond();
            self.toast(msg);
        }
        if is_key_pressed(KeyCode::F3) {
            self.world.adjust_service_budget(-1);
        }
        if is_key_pressed(KeyCode::F4) {
            self.world.adjust_service_budget(1);
        }
        if is_key_pressed(KeyCode::Z) && (is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl)) {
            let msg = self.world.undo().unwrap_or_else(|e| e);
            self.toast(msg);
        }
        if is_key_pressed(KeyCode::F5) {
            let msg = self.world.save();
            self.toast(msg);
        }
        if is_key_pressed(KeyCode::F9) && self.load_armed.is_none_or(|t| get_time() - t > 3.0) {
            // The first F9 asks; a second within three seconds loads.
            self.load_armed = Some(get_time());
            self.toast("Load your latest save? Press F9 again to load: this town's unsaved progress will be lost.".to_string());
        } else if is_key_pressed(KeyCode::F9) {
            self.load_armed = None;
            match World::load() {
                Ok(w) => {
                    self.world = w;
                    self.speed = 0;
                    self.v3d.reset();
                    let msg = format!("Loaded {}. Paused.", self.world.date_string());
                    self.toast(msg);
                }
                Err(e) => self.toast(e),
            }
        }
        if is_key_pressed(KeyCode::G) {
            self.three_d = !self.three_d;
        }
        if self.world.collapsed.is_some() && is_key_pressed(KeyCode::Enter) {
            *self = Game::new(self.seed.wrapping_add(1), self.demo);
            return;
        }
        if self.three_d {
            let over = self.view_rect().contains(mouse);
            self.v3d.input(mouse, over);
        } else {
            self.camera_2d(mouse);
        }
        // UI clicks
        if is_mouse_button_pressed(MouseButton::Left) && self.ui_click(mouse) {
            return;
        }
        self.build_input(mouse);
    }

    fn camera_2d(&mut self, mouse: Vec2) {
        let dt = get_frame_time();
        let pan = 600.0 * dt / self.zoom;
        if is_key_down(KeyCode::Left) {
            self.cam.x -= pan;
        }
        if is_key_down(KeyCode::Right) {
            self.cam.x += pan;
        }
        if is_key_down(KeyCode::Up) {
            self.cam.y -= pan;
        }
        if is_key_down(KeyCode::Down) {
            self.cam.y += pan;
        }
        // Zoom about the cursor
        let (_, wheel) = mouse_wheel();
        if wheel != 0.0 && self.view_rect().contains(mouse) {
            let before = self.to_world(mouse);
            let f = if wheel > 0.0 { 1.15 } else { 1.0 / 1.15 };
            self.zoom = (self.zoom * f).clamp(0.35, 5.0);
            let after = self.to_world(mouse);
            self.cam += before - after;
        }
        // Pan with right or middle drag
        if is_mouse_button_pressed(MouseButton::Right) || is_mouse_button_pressed(MouseButton::Middle) {
            self.pan_from = Some((mouse, self.cam));
        }
        if let Some((m0, c0)) = self.pan_from {
            if is_mouse_button_down(MouseButton::Right) || is_mouse_button_down(MouseButton::Middle) {
                self.cam = c0 - (mouse - m0) / self.zoom;
            } else {
                self.pan_from = None;
            }
        }
    }

    fn build_input(&mut self, mouse: Vec2) {
        // Build drag
        if self.world.collapsed.is_some() {
            return;
        }
        if is_mouse_button_pressed(MouseButton::Left)
            && let Some(t) = self.tile_at(mouse)
        {
            self.drag = Some(t);
        }
        if is_mouse_button_released(MouseButton::Left)
            && let Some(a) = self.drag.take()
        {
            let b = self.tile_at(mouse).unwrap_or(a);
            let cells = self.drag_cells(a, b);
            let p = self.world.apply_undoable(self.tool, &cells);
            if let Some(n) = p.note {
                self.toast(n);
            }
        }
    }

    /// Toolbar / speed buttons. Returns true if the click was consumed.
    fn ui_click(&mut self, m: Vec2) -> bool {
        for (i, r) in self.tool_rects().into_iter().enumerate() {
            if r.contains(m) {
                self.select_tool(Tool::ALL[i]);
                return true;
            }
        }
        for (s, r) in self.speed_rects() {
            if r.contains(m) {
                self.speed = s;
                return true;
            }
        }
        for (i, r) in self.overlay_rects().into_iter().enumerate() {
            if r.contains(m) {
                let o = Overlay::LIST[i].0;
                self.overlay = if self.overlay == o { Overlay::None } else { o };
                return true;
            }
        }
        !self.view_rect().contains(m)
    }

    fn tool_rects(&self) -> Vec<Rect> {
        let y = screen_height() - BOTTOM + 6.0;
        let w = ((screen_width() - PANEL - 12.0) / Tool::ALL.len() as f32).min(112.0);
        (0..Tool::ALL.len()).map(|i| Rect::new(6.0 + i as f32 * w, y, w - 4.0, BOTTOM - 12.0)).collect()
    }

    fn speed_rects(&self) -> Vec<(u32, Rect)> {
        let x = screen_width() - PANEL + 10.0;
        vec![
            (0, Rect::new(x, 6.0, 86.0, 24.0)),
            (1, Rect::new(x + 90.0, 6.0, 86.0, 24.0)),
            (3, Rect::new(x + 180.0, 6.0, 90.0, 24.0)),
        ]
    }

    fn overlay_rects(&self) -> Vec<Rect> {
        let x = screen_width() - PANEL + 10.0;
        (0..Overlay::LIST.len())
            .map(|i| Rect::new(x + (i % 2) as f32 * 136.0, 62.0 + (i / 2) as f32 * 23.0, 132.0, 20.0))
            .collect()
    }

    fn step(&mut self) {
        if self.world.collapsed.is_some() || self.speed == 0 {
            return;
        }
        // Steps of play a second; a month is `STEPS_PER_MONTH` steps.
        let steps_per_sec = if self.speed == 3 { 6.0 } else { 2.0 };
        self.acc += get_frame_time() * steps_per_sec;
        let mut n = 0;
        while self.acc >= 1.0 && n < 4 {
            self.acc -= 1.0;
            n += 1;
            let era2_before = self.world.era2();
            let fire_before = self.world.fire_unlocked;
            let had_offer = self.world.offer.is_some();
            let month_before = self.world.month;
            self.world.step();
            if !had_offer && self.world.offer.is_some() {
                self.speed = 0; // let the player read the offer
            }
            if self.world.month == month_before {
                continue;
            }
            // Money warnings, louder as they get worse.
            if self.world.alarm_said > self.alarm_seen {
                let said = self.world.log.iter().rev().take(8).find(|l| l.contains("treasurer") || l.contains("overdrawn") || l.contains("CREDITORS")).cloned();
                if let Some(l) = said {
                    self.toast(l);
                }
                if self.world.alarm_said >= finance::Alarm::InTheRed {
                    self.speed = 0;
                }
            }
            self.alarm_seen = self.world.alarm_said;
            if !fire_before && self.world.fire_unlocked {
                self.toast("Industry brings fire risk. Fire stations unlocked (X). Check O for fire danger.");
            }
            self.pop_series.push(self.world.stats.pop);
            if !era2_before && self.world.era2() {
                self.speed = 0;
                self.toast("1915: the motor age has arrived. Paused. New tools unlocked: 9 Widen, 0 Parking, - Remove track (railway or streetcar).");
            }
            if self.world.year() >= 1930 && !self.reached_1930 {
                self.reached_1930 = true;
                self.speed = 0;
                self.toast(format!(
                    "1930 reached with {} residents (peak {}). The Depression has begun: play on to 2020.",
                    self.world.stats.pop, self.world.peak_pop
                ));
            }
            if self.world.month == (END_YEAR + 1 - START_YEAR) as u32 * 12 {
                self.speed = 0;
                self.toast(format!(
                    "2020: you saw the town through rails, cars, the Depression, the boom, the malls and the return to town. {} residents (peak {}), ${:.0} in the bank.",
                    self.world.stats.pop, self.world.peak_pop, self.world.money
                ));
            }
        }
        if self.acc > 1.0 {
            self.acc = 1.0;
        }
    }

    // ------------------------------------------------------------------
    // Drawing
    // ------------------------------------------------------------------

    fn overlay_value(&self, i: usize) -> Option<f32> {
        let t = &self.world.tiles[i];
        let b = t.building.as_ref();
        match self.overlay {
            Overlay::None | Overlay::Traffic => None,
            Overlay::Access => t.zone().map(|_| t.access),
            Overlay::Desirability => t.zone().map(|_| t.desir),
            Overlay::Condition => b.map(|b| if b.abandoned { 0.0 } else { b.condition }),
            Overlay::Occupancy => b.map(|b| match b.kind.zone() {
                Zone::Res => b.occupancy(),
                _ => b.occ as f32 / b.cap.max(1) as f32,
            }),
            Overlay::Crime => t.zone().map(|_| 1.0 - (t.crime * 2.0).min(1.0)),
            Overlay::Pollution => Some(1.0 - (t.pollution * 1.5).min(1.0)),
            Overlay::Police => t.zone().map(|_| t.police),
            Overlay::School => t.zone().map(|_| t.school),
            Overlay::FireDanger => b.map(|_| {
                let danger = self.world.fire_risk(i) * (1.0 - 0.9 * t.fire_cov);
                1.0 - (danger * 25.0).min(1.0)
            }),
        }
    }

    fn draw_map(&self) {
        let v = self.view_rect();
        let s = TS * self.zoom;
        let w0 = self.to_world(vec2(v.x, v.y)) / TS;
        let w1 = self.to_world(vec2(v.x + v.w, v.y + v.h)) / TS;
        let (x0, y0) = (w0.x.floor().max(0.0) as usize, w0.y.floor().max(0.0) as usize);
        let (x1, y1) = ((w1.x.ceil() as usize).min(W), (w1.y.ceil() as usize).min(H));
        let tiles = &self.world.tiles;
        let era2 = self.world.era2();
        for y in y0..y1 {
            for x in x0..x1 {
                let i = idx(x, y);
                let t = &tiles[i];
                let p = self.to_screen(vec2(x as f32 * TS, y as f32 * TS));
                let c = vec2(p.x + s / 2.0, p.y + s / 2.0);
                let grass = if (x + y) % 2 == 0 {
                    Color::new(0.42, 0.56, 0.33, 1.0)
                } else {
                    Color::new(0.40, 0.54, 0.31, 1.0)
                };
                match t.kind {
                    Kind::Empty => draw_rectangle(p.x, p.y, s, s, grass),
                    Kind::Verge => draw_rectangle(p.x, p.y, s, s, Color::new(0.50, 0.56, 0.44, 1.0)),
                    Kind::Water => {
                        let shade_k = if (x * 7 + y * 3) % 5 == 0 { 0.95 } else { 1.0 };
                        draw_rectangle(p.x, p.y, s, s, shade(Color::new(0.22, 0.42, 0.62, 1.0), shade_k));
                    }
                    Kind::Service(sk) => {
                        draw_rectangle(p.x, p.y, s, s, grass);
                        let col = if t.connected && t.staff > 0 { service_color(sk) } else { shade(service_color(sk), 0.5) };
                        draw_rectangle(p.x + s * 0.06, p.y + s * 0.06, s * 0.88, s * 0.88, col);
                        if s > 10.0 {
                            draw_text(service_letter(sk), c.x - s * 0.22, c.y + s * 0.28, s * 0.85, WHITE);
                        }
                    }
                    Kind::Annex(a) => {
                        // Part of a big building: its colour, no inset.
                        let at = &tiles[a as usize];
                        if let Kind::Service(sk) = at.kind {
                            let col = if at.connected && at.staff > 0 { service_color(sk) } else { shade(service_color(sk), 0.5) };
                            draw_rectangle(p.x, p.y, s, s, shade(col, 0.9));
                        }
                    }
                    Kind::Lot(z) => {
                        draw_rectangle(p.x, p.y, s, s, lerp_color(grass, zone_color(z), 0.45));
                        if t.building.is_none() && t.burn > 0 {
                            draw_rectangle(p.x + s * 0.1, p.y + s * 0.1, s * 0.8, s * 0.8, Color::new(0.12, 0.10, 0.09, 1.0));
                            if t.burn > 12 {
                                draw_circle(c.x, c.y, s * 0.18, Color::new(1.0, 0.45, 0.1, 0.9));
                            }
                        }
                        if let Some(b) = &t.building {
                            let inset = if matches!(b.kind, BKind::Detached | BKind::Cottage) { s * 0.22 } else { s * 0.08 };
                            let col = if b.abandoned {
                                Color::new(0.22, 0.19, 0.17, 1.0)
                            } else {
                                shade(building_color(b.kind), 0.55 + 0.45 * b.condition)
                            };
                            draw_rectangle(p.x + inset, p.y + inset, s - 2.0 * inset, s - 2.0 * inset, col);
                            if t.crime_level > 0.35 && !b.abandoned && s > 10.0 {
                                draw_circle(p.x + s * 0.8, p.y + s * 0.2, s * 0.1, Color::new(0.9, 0.1, 0.1, 0.9));
                            }
                            if b.abandoned {
                                let k = Color::new(0.5, 0.4, 0.3, 1.0);
                                draw_line(p.x + inset, p.y + inset, p.x + s - inset, p.y + s - inset, 1.5, k);
                                draw_line(p.x + s - inset, p.y + inset, p.x + inset, p.y + s - inset, 1.5, k);
                            } else if matches!(b.kind, BKind::Mill | BKind::Factory) && b.occ > 0 {
                                draw_rectangle(p.x + s * 0.65, p.y + s * 0.05, s * 0.15, s * 0.35, DARKGRAY);
                            } else if b.occ == 0 && s > 10.0 {
                                // Empty: dark windows
                                draw_rectangle(c.x - s * 0.12, c.y - s * 0.12, s * 0.24, s * 0.24, Color::new(0.1, 0.1, 0.1, 0.7));
                            }
                        }
                    }
                    Kind::Parking => {
                        draw_rectangle(p.x, p.y, s, s, Color::new(0.68, 0.68, 0.66, 1.0));
                        for k in 1..4 {
                            let xx = p.x + s * k as f32 / 4.0;
                            draw_line(xx, p.y + s * 0.15, xx, p.y + s * 0.45, 1.0, WHITE);
                        }
                    }
                    Kind::Road | Kind::Crossing | Kind::Depot | Kind::Rail => {
                        if t.kind == Kind::Rail {
                            draw_rectangle(p.x, p.y, s, s, Color::new(0.52, 0.47, 0.40, 1.0));
                        } else if t.kind == Kind::Depot {
                            draw_rectangle(p.x, p.y, s, s, Color::new(0.50, 0.30, 0.55, 1.0));
                        } else {
                            let col = if t.wide { Color::new(0.30, 0.30, 0.32, 1.0) } else { Color::new(0.47, 0.47, 0.47, 1.0) };
                            let col = if t.connected { col } else { lerp_color(col, RED, 0.25) };
                            draw_rectangle(p.x, p.y, s, s, col);
                            if t.wide && s > 8.0 {
                                draw_line(p.x + s * 0.3, c.y, p.x + s * 0.7, c.y, 1.0, Color::new(0.9, 0.85, 0.5, 0.8));
                            }
                        }
                        // Rails to rail neighbours
                        if t.kind.is_rail() {
                            for j in traffic::neighbors(i) {
                                if tiles[j].kind.is_rail() {
                                    let q = self.to_screen(vec2(
                                        (j % W) as f32 * TS + TS / 2.0,
                                        (j / W) as f32 * TS + TS / 2.0,
                                    ));
                                    let mid = (c + q) / 2.0;
                                    draw_line(c.x, c.y, mid.x, mid.y, (s * 0.25).max(1.5), Color::new(0.25, 0.18, 0.12, 1.0));
                                }
                            }
                        }
                        if t.kind == Kind::Depot && s > 10.0 {
                            draw_text("D", c.x - s * 0.2, c.y + s * 0.25, s * 0.8, WHITE);
                        }
                        if t.streetcar {
                            let mut any = false;
                            for j in traffic::neighbors(i) {
                                if tiles[j].streetcar {
                                    any = true;
                                    let q = self.to_screen(vec2(
                                        (j % W) as f32 * TS + TS / 2.0,
                                        (j / W) as f32 * TS + TS / 2.0,
                                    ));
                                    let mid = (c + q) / 2.0;
                                    draw_line(c.x, c.y, mid.x, mid.y, (s * 0.12).max(1.0), Color::new(0.95, 0.75, 0.15, 1.0));
                                }
                            }
                            if !any {
                                draw_circle(c.x, c.y, s * 0.12, Color::new(0.95, 0.75, 0.15, 1.0));
                            }
                        }
                        if t.kind == Kind::Crossing && era2 && s > 8.0 {
                            draw_rectangle_lines(p.x + 1.0, p.y + 1.0, s - 2.0, s - 2.0, 1.0, Color::new(0.9, 0.2, 0.2, 0.6));
                        }
                    }
                }
                // Overlays
                if self.overlay == Overlay::Traffic {
                    if t.kind.is_road() && t.connected {
                        let f = t.congestion_factor();
                        let load = ((f - 1.0) / 2.0).min(1.0);
                        let busy = (t.vol / CAP_NARROW).min(1.0);
                        let col = heat(1.0 - load);
                        draw_rectangle(p.x, p.y, s, s, Color::new(col.r, col.g, col.b, 0.25 + 0.6 * busy.max(load)));
                        if t.riders > 0.0 {
                            draw_circle(c.x, c.y, (s * 0.08 * (1.0 + t.riders / 20.0)).min(s * 0.4), Color::new(1.0, 0.85, 0.2, 0.9));
                        }
                    } else if t.kind == Kind::Rail && t.vol > 0.1 {
                        let a = (t.vol / 40.0).clamp(0.2, 0.9);
                        draw_rectangle(p.x, p.y, s, s, Color::new(0.4, 0.5, 1.0, a));
                    } else {
                        draw_rectangle(p.x, p.y, s, s, Color::new(0.0, 0.0, 0.0, 0.45));
                    }
                } else if self.overlay != Overlay::None {
                    match self.overlay_value(i) {
                        Some(val) => {
                            let col = heat(val);
                            draw_rectangle(p.x, p.y, s, s, Color::new(col.r, col.g, col.b, 0.8));
                        }
                        None => draw_rectangle(p.x, p.y, s, s, Color::new(0.0, 0.0, 0.0, 0.4)),
                    }
                }
            }
        }
        // Grid border
        let a = self.to_screen(vec2(0.0, 0.0));
        draw_rectangle_lines(a.x, a.y, W as f32 * s, H as f32 * s, 2.0, Color::new(0.1, 0.1, 0.1, 1.0));
    }

    /// Tiles under the current drag or hover, and whether a drag is active.
    fn preview_cells(&self) -> Option<(Vec<usize>, bool)> {
        let hover = self.tile_at(Vec2::from(mouse_position()));
        match (self.drag, hover) {
            (Some(a), Some(b)) => Some((self.drag_cells(a, b), true)),
            (Some(a), None) => Some((self.drag_cells(a, a), true)),
            (None, Some(b)) => Some((vec![idx(b.0, b.1)], false)),
            _ => None,
        }
    }

    fn draw_3d(&mut self) {
        let cells = self.preview_cells().map(|c| c.0).unwrap_or_default();
        let col = tool_color(self.tool);
        let ov = art_overlay(self.overlay);
        let running = self.speed > 0 && self.world.collapsed.is_none();
        self.v3d.draw(&self.world, ov, running, &cells, Color::new(col.r, col.g, col.b, 0.5));
    }

    fn draw_preview(&self) {
        let mouse = Vec2::from(mouse_position());
        let s = TS * self.zoom;
        let Some((cells, start)) = self.preview_cells() else { return };
        let col = tool_color(self.tool);
        if !self.three_d {
            for &i in &cells {
                let p = self.to_screen(vec2((i % W) as f32 * TS, (i / W) as f32 * TS));
                draw_rectangle(p.x, p.y, s, s, Color::new(col.r, col.g, col.b, 0.45));
                draw_rectangle_lines(p.x, p.y, s, s, 1.0, Color::new(1.0, 1.0, 1.0, 0.6));
            }
        }
        if start || self.tool.is_single() || matches!(self.tool, Tool::Bulldoze | Tool::Widen | Tool::Parking) {
            let plan = self.world.plan(self.tool, &cells);
            let mut lines = vec![(format!("{}  ${:.0}", self.tool.name(), plan.cost), WHITE)];
            if let Tool::Service(sk) = self.tool {
                lines.push((format!("Upkeep ${:.0}/mo, {} staff", sk.upkeep(), sk.staff()), WHITE));
            }
            if plan.upkeep.abs() >= 0.5 {
                lines.push((format!("{:+.0}/mo upkeep", plan.upkeep), WHITE));
            }
            if plan.cost > self.world.money {
                lines.push(("Not enough money".into(), Color::new(1.0, 0.4, 0.4, 1.0)));
            }
            if plan.displaced > 0 {
                lines.push((format!("Displaces {} residents", plan.displaced), Color::new(1.0, 0.55, 0.3, 1.0)));
            }
            if plan.jobs_lost > 0 {
                lines.push((format!("Destroys {} jobs", plan.jobs_lost), Color::new(1.0, 0.55, 0.3, 1.0)));
            }
            if let Some(n) = &plan.note {
                lines.push((n.clone(), Color::new(1.0, 0.85, 0.5, 1.0)));
            }
            let (x, y) = (mouse.x + 18.0, mouse.y + 10.0);
            draw_rectangle(x - 4.0, y - 2.0, 250.0, lines.len() as f32 * 18.0 + 6.0, Color::new(0.0, 0.0, 0.0, 0.75));
            for (k, (l, c)) in lines.iter().enumerate() {
                draw_text(l, x, y + 14.0 + k as f32 * 18.0, 18.0, *c);
            }
        }
    }

    fn button(&self, r: Rect, label: &str, active: bool, enabled: bool, accent: Color) {
        let bg = if active {
            Color::new(0.95, 0.9, 0.75, 1.0)
        } else if enabled {
            Color::new(0.20, 0.20, 0.22, 1.0)
        } else {
            Color::new(0.14, 0.14, 0.15, 1.0)
        };
        draw_rectangle(r.x, r.y, r.w, r.h, bg);
        draw_rectangle(r.x, r.y, 5.0, r.h, accent);
        let fg = if active {
            BLACK
        } else if enabled {
            WHITE
        } else {
            Color::new(0.45, 0.45, 0.45, 1.0)
        };
        let mut fs = 17.0;
        let mut dim = measure_text(label, None, fs as u16, 1.0);
        while dim.width > r.w - 12.0 && fs > 11.0 {
            fs -= 1.0;
            dim = measure_text(label, None, fs as u16, 1.0);
        }
        draw_text(label, r.x + 8.0 + (r.w - 8.0 - dim.width).max(0.0) / 2.0, r.y + r.h / 2.0 + 5.0, fs, fg);
    }

    fn draw_offer(&self) {
        let Some(o) = &self.world.offer else { return };
        let v = self.view_rect();
        let (w, x) = (620.0f32.min(v.w - 40.0), v.x + v.w / 2.0);
        let (now, later) = o.kind.terms();
        let mut lines: Vec<(String, Color)> = vec![(o.kind.title().to_string(), Color::new(1.0, 0.85, 0.45, 1.0))];
        for l in wrap(&format!("Now: {now}"), w - 30.0, 18) {
            lines.push((l, WHITE));
        }
        for l in wrap(&format!("Later: {later}"), w - 30.0, 18) {
            lines.push((l, Color::new(1.0, 0.7, 0.55, 1.0)));
        }
        lines.push(("[Enter] Accept      [Backspace] Decline".into(), Color::new(0.7, 1.0, 0.7, 1.0)));
        let h = lines.len() as f32 * 24.0 + 24.0;
        let y = v.y + 70.0;
        draw_rectangle(x - w / 2.0, y, w, h, Color::new(0.12, 0.08, 0.05, 0.95));
        draw_rectangle_lines(x - w / 2.0, y, w, h, 2.0, Color::new(0.75, 0.6, 0.3, 1.0));
        for (k, (l, c)) in lines.iter().enumerate() {
            draw_text(l, x - w / 2.0 + 15.0, y + 30.0 + 24.0 * k as f32, 20.0, *c);
        }
    }

    fn draw_ui(&self) {
        let w = &self.world;
        let st = &w.stats;
        let sw = screen_width();
        let sh = screen_height();
        // Top bar
        draw_rectangle(0.0, 0.0, sw, TOP, Color::new(0.08, 0.08, 0.09, 1.0));
        let era = w.era_name();
        let money_col = match w.alarm() {
            finance::Alarm::Fine => WHITE,
            finance::Alarm::Falling => Color::new(1.0, 0.8, 0.4, 1.0),
            _ => Color::new(1.0, 0.4, 0.4, 1.0),
        };
        let mut x = 10.0;
        for (txt, col) in [
            (format!("{}  {}", w.date_string(), era), Color::new(0.95, 0.85, 0.55, 1.0)),
            (format!("Pop {}", st.pop), WHITE),
            (format!("{} ({:+.0}/mo{})", finance::dollars(w.money), w.trend(), w.money_outlook()), money_col),
            (format!("Tax {:.0}%", w.tax_pct()), WHITE),
            (format!("Vacant {:.0}%", st.vacancy * 100.0), heat(1.0 - st.vacancy * 3.0)),
            (format!("Jobless {:.0}%", st.unemployment * 100.0), heat(1.0 - st.unemployment * 4.0)),
            (format!("Jobs {}", st.jobs), WHITE),
        ] {
            draw_text(&txt, x, 23.0, 18.0, col);
            x += measure_text(&txt, None, 18, 1.0).width + 18.0;
        }
        // Era warning banner
        let yf = w.year_f();
        if yf >= WARN_YEAR as f32 && yf < SHIFT_YEAR as f32 {
            let msg = format!(
                "Motor age in {:.1} yrs: streets will jam, freight goes to trucks, people want parking + houses",
                SHIFT_YEAR as f32 - yf
            );
            draw_rectangle(0.0, TOP, sw - PANEL, 24.0, Color::new(0.55, 0.35, 0.05, 0.9));
            for (k, part) in wrap(&msg, sw - PANEL - 20.0, 16).iter().take(1).enumerate() {
                draw_text(part, 10.0, TOP + 17.0 + k as f32 * 16.0, 16.0, WHITE);
            }
        }
        // Toolbar
        draw_rectangle(0.0, sh - BOTTOM, sw - PANEL, BOTTOM, Color::new(0.08, 0.08, 0.09, 1.0));
        for (i, r) in self.tool_rects().into_iter().enumerate() {
            let t = Tool::ALL[i];
            let enabled = w.tool_locked(t).is_none();
            self.button(r, TOOL_SHORT[i], self.tool == t, enabled, tool_color(t));
            draw_text(TOOL_KEY_LABELS[i], r.x + 9.0, r.y + 13.0, 14.0, Color::new(0.6, 0.6, 0.6, 1.0));
        }
        // Side panel
        let px = sw - PANEL;
        draw_rectangle(px, 0.0, PANEL, sh, Color::new(0.11, 0.11, 0.12, 1.0));
        for (s, r) in self.speed_rects() {
            let l = match s {
                0 => "Pause (Spc)",
                1 => "1x  [",
                _ => "3x  ]",
            };
            self.button(r, l, self.speed == s, true, Color::new(0.6, 0.6, 0.6, 1.0));
        }
        draw_text("Overlays (key toggles)", px + 10.0, 52.0, 17.0, Color::new(0.8, 0.8, 0.8, 1.0));
        for (i, r) in self.overlay_rects().into_iter().enumerate() {
            let (o, _, l) = Overlay::LIST[i];
            self.button(r, l, self.overlay == o, true, Color::new(0.3, 0.6, 0.3, 1.0));
        }
        let mut y = 62.0 + 5.0 * 23.0 + 14.0;
        let line = |y: &mut f32, s: &str, c: Color| {
            draw_text(s, px + 10.0, *y, 18.0, c);
            *y += 19.0;
        };
        let grey = Color::new(0.75, 0.75, 0.75, 1.0);
        if self.overlay != Overlay::None {
            let txt = match self.overlay {
                Overlay::Traffic => "red = jammed, dots = streetcar riders, blue = rail freight",
                Overlay::Crime | Overlay::Pollution => "red = high, green = none",
                Overlay::FireDanger => "chance of losing it to fire: red = high",
                Overlay::Police | Overlay::School => "coverage: red = none, green = full",
                _ => "red = low, green = high",
            };
            for part in wrap(&format!("{}: {}", &self.overlay.label()[2..], txt), PANEL - 20.0, 18) {
                line(&mut y, &part, grey);
            }
            y += 4.0;
        }
        // Commute modes / car share
        let trips = (st.walk_trips + st.transit_trips + st.car_trips).max(1) as f32;
        line(
            &mut y,
            &format!(
                "Commutes: walk {:.0}% tram {:.0}% car {:.0}%",
                st.walk_trips as f32 / trips * 100.0,
                st.transit_trips as f32 / trips * 100.0,
                st.car_trips as f32 / trips * 100.0
            ),
            WHITE,
        );
        line(
            &mut y,
            &format!("Avg commute {:.0} min   Car owners {:.0}%", st.avg_commute, w.car_share() * 100.0),
            WHITE,
        );
        line(&mut y, &format!("Truck freight {:.0}%   Abandoned {}", w.truck_share() * 100.0, st.abandoned), WHITE);
        line(&mut y, &format!("Income ${:.0}  Upkeep ${:.0} /mo", st.income, st.expenses), WHITE);
        for (name, v) in w.ledger.lines().into_iter().filter(|(_, v)| *v < -5.0) {
            line(&mut y, &format!("  {name} {:.0}", -v), grey);
        }
        line(
            &mut y,
            &format!("Services {:.0}% (F3/F4)  Bonds {} (F10/F11)", w.service_budget * 100.0, finance::dollars(w.debt())),
            WHITE,
        );
        line(
            &mut y,
            &format!("Crime {:.0}%   Fires {} ({} lost)", st.crime * 100.0, w.fires_total, w.burned_total),
            if st.crime > 0.2 { Color::new(1.0, 0.5, 0.4, 1.0) } else { WHITE },
        );
        line(&mut y, &format!("Services ${:.0}/mo   Peak pop {}", st.service_upkeep, w.peak_pop), WHITE);
        // Population sparkline
        y += 4.0;
        let (gw, gh) = (PANEL - 20.0, 54.0);
        draw_rectangle(px + 10.0, y, gw, gh, Color::new(0.06, 0.06, 0.07, 1.0));
        let maxp = self.pop_series.iter().copied().max().unwrap_or(1).max(1) as f32;
        let n = self.pop_series.len();
        if n > 1 {
            let step = (n as f32 / gw).max(1.0);
            let mut prev: Option<Vec2> = None;
            let mut k = 0.0;
            while (k as usize) < n {
                let v = self.pop_series[k as usize] as f32 / maxp;
                let p = vec2(px + 10.0 + k / n as f32 * gw, y + gh - v * (gh - 4.0) - 2.0);
                if let Some(q) = prev {
                    draw_line(q.x, q.y, p.x, p.y, 1.5, Color::new(0.4, 0.8, 0.5, 1.0));
                }
                prev = Some(p);
                k += step;
            }
        }
        draw_text("population", px + 14.0, y + 14.0, 15.0, grey);
        y += gh + 18.0;

        // Hover info
        if let Some((tx, ty)) = self.tile_at(Vec2::from(mouse_position())) {
            let i = idx(tx, ty);
            let t = &w.tiles[i];
            let head = match (&t.building, t.kind) {
                (Some(b), _) if b.abandoned => format!("Abandoned {}", b.kind.name()),
                (Some(b), _) => b.kind.name().to_string(),
                (None, Kind::Lot(z)) => format!("{z:?} zone (empty)"),
                (None, Kind::Road) if t.wide => "Wide road".into(),
                (None, k) => format!("{k:?}"),
            };
            line(&mut y, &format!("({tx},{ty}) {head}"), Color::new(0.95, 0.85, 0.55, 1.0));
            if t.kind.is_road() {
                line(
                    &mut y,
                    &format!(
                        "Traffic {:.0}/{:.0}  x{:.1} travel time",
                        t.vol,
                        t.capacity(),
                        t.congestion_factor()
                    ),
                    WHITE,
                );
                if t.streetcar {
                    line(&mut y, &format!("Streetcar riders {:.0}", t.riders), WHITE);
                }
                if !t.connected {
                    line(&mut y, "Not connected to the outside", Color::new(1.0, 0.5, 0.5, 1.0));
                }
            }
            if t.kind == Kind::Rail {
                line(&mut y, &format!("Freight {:.0}", t.vol), WHITE);
            }
            if let Kind::Service(sk) = t.kind {
                line(&mut y, &format!("Staff {} / {}   upkeep ${:.0}/mo", t.staff, sk.staff(), sk.upkeep()), WHITE);
                if !t.connected {
                    line(&mut y, "No road access", Color::new(1.0, 0.5, 0.5, 1.0));
                } else if t.staff == 0 {
                    line(&mut y, "Nobody can get here to work", Color::new(1.0, 0.5, 0.5, 1.0));
                }
            }
            if t.zone().is_some() {
                if let Some(b) = &t.building {
                    let what = if b.kind.zone() == Zone::Res { "residents" } else { "workers" };
                    line(&mut y, &format!("{} / {} {what}", b.occ, b.cap), WHITE);
                    line(&mut y, &format!("Condition {:.0}%  age {} yrs", b.condition * 100.0, b.age_months / 12), WHITE);
                    for l in self.world.level_line(i).unwrap_or_default().lines() {
                        line(&mut y, l, Color::new(0.95, 0.85, 0.55, 1.0));
                    }
                    if b.kind.zone() == Zone::Res {
                        line(
                            &mut y,
                            &format!("Employed {}  by car {}  {:.0} min", t.employed, t.car_commuters, t.commute),
                            WHITE,
                        );
                    } else {
                        line(&mut y, &format!("Jobs offered {}", t.eff_jobs), WHITE);
                    }
                    if b.kind.zone() == Zone::Ind {
                        line(&mut y, &format!("Freight access {:.0}%", t.freight * 100.0), WHITE);
                    }
                }
                if !t.connected {
                    line(&mut y, "No road access", Color::new(1.0, 0.5, 0.5, 1.0));
                }
                let danger = w.fire_risk(i) * (1.0 - 0.9 * t.fire_cov);
                for (name, v, good) in [
                    ("Access", t.access, true),
                    ("Desirability", t.desir, true),
                    ("Crime here", t.crime_level, false),
                    ("Crime around", t.crime, false),
                    ("Pollution", t.pollution, false),
                    ("Congestion", t.congestion / 0.3, false),
                    ("Police", t.police, true),
                    ("Fire cover", t.fire_cov, true),
                    ("Fire danger", (danger * 25.0).min(1.0), false),
                    ("School", t.school, true),
                    ("College", t.college, true),
                ] {
                    let shown = if good { v } else { 1.0 - v };
                    draw_text(name, px + 10.0, y, 18.0, grey);
                    draw_rectangle(px + 120.0, y - 11.0, 150.0, 12.0, Color::new(0.2, 0.2, 0.2, 1.0));
                    draw_rectangle(px + 120.0, y - 11.0, 150.0 * v.clamp(0.0, 1.0), 12.0, heat(shown));
                    y += 18.0;
                }
            }
        }

        // Log
        let mut ly = sh - 10.0;
        let max_w = PANEL - 20.0;
        for l in w.log.iter().rev().take(14) {
            let wrapped = wrap(l, max_w, 15);
            for part in wrapped.iter().rev() {
                if ly < y + 20.0 {
                    break;
                }
                draw_text(part, px + 10.0, ly, 15.0, grey);
                ly -= 15.0;
            }
            ly -= 4.0;
        }

        // Toast
        if let Some((msg, _)) = &self.toast {
            let v = self.view_rect();
            let parts = wrap(msg, v.w * 0.6, 22);
            let h = parts.len() as f32 * 24.0 + 12.0;
            let bx = v.x + v.w * 0.2;
            let by = v.y + 40.0;
            draw_rectangle(bx - 10.0, by, v.w * 0.6 + 20.0, h, Color::new(0.0, 0.0, 0.0, 0.8));
            for (k, p) in parts.iter().enumerate() {
                draw_text(p, bx, by + 24.0 + k as f32 * 24.0, 22.0, Color::new(1.0, 0.9, 0.6, 1.0));
            }
        }

        // Game over
        if let Some(r) = &w.collapsed {
            let v = self.view_rect();
            draw_rectangle(v.x, v.y, v.w, v.h, Color::new(0.0, 0.0, 0.0, 0.6));
            let cx = v.x + v.w / 2.0 - 300.0;
            let cy = v.y + v.h / 2.0 - 60.0;
            draw_rectangle(cx - 20.0, cy - 40.0, 640.0, 150.0, Color::new(0.15, 0.05, 0.05, 0.95));
            draw_text("THE TOWN HAS COLLAPSED", cx, cy, 34.0, Color::new(1.0, 0.5, 0.4, 1.0));
            for (k, p) in wrap(r, 600.0, 20).iter().enumerate() {
                draw_text(p, cx, cy + 32.0 + k as f32 * 22.0, 20.0, WHITE);
            }
            draw_text("Press Enter to start over", cx, cy + 92.0, 20.0, Color::new(0.8, 0.8, 0.8, 1.0));
        }
    }
}

fn art_overlay(o: Overlay) -> era_art::Overlay {
    use era_art::Overlay as A;
    match o {
        Overlay::None => A::None,
        Overlay::Access => A::Access,
        Overlay::Condition => A::Condition,
        Overlay::Desirability => A::Desirability,
        Overlay::Occupancy => A::Occupancy,
        Overlay::Traffic => A::Traffic,
        Overlay::Crime => A::Crime,
        Overlay::Pollution => A::Pollution,
        Overlay::Police => A::Police,
        Overlay::FireDanger => A::FireDanger,
        Overlay::School => A::School,
    }
}

fn wrap(s: &str, max_w: f32, fs: u16) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let trial = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if measure_text(&trial, None, fs, 1.0).width > max_w && !cur.is_empty() {
            out.push(std::mem::replace(&mut cur, word.to_string()));
        } else {
            cur = trial;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[macroquad::main(window_conf)]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let demo = args.iter().any(|a| a == "--demo");
    let seed = args
        .iter()
        .position(|a| a == "--seed")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| if demo { 1885 } else { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() % 1_000_000).unwrap_or(1885) });
    let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let mut g = Game::new(seed, demo);
    // Debug/testing helpers: fast-forward, pick an overlay, screenshot and quit.
    if let Some(y) = arg("--skip-to").and_then(|s| s.parse::<i32>().ok()) {
        while g.world.year() < y && g.world.collapsed.is_none() {
            g.world.tick();
            g.pop_series.push(g.world.stats.pop);
        }
    }
    if let Some(o) = arg("--overlay") {
        if let Some(l) = Overlay::LIST.iter().find(|l| l.2[2..].to_lowercase().starts_with(&o.to_lowercase())) {
            g.overlay = l.0;
        }
    }
    if args.iter().any(|a| a == "--2d") {
        g.three_d = false;
    }
    if let Some(v) = arg("--view") {
        // yaw,pitch,dist,x,z for screenshots
        let p: Vec<f32> = v.split(',').filter_map(|s| s.parse().ok()).collect();
        if p.len() == 5 {
            (g.v3d.yaw, g.v3d.pitch, g.v3d.dist) = (p[0], p[1], p[2]);
            g.v3d.target = vec2(p[3], p[4]);
        }
    }
    if let Some(n) = arg("--animate").and_then(|s| s.parse::<u32>().ok()) {
        // Let traffic settle before a screenshot.
        for _ in 0..n {
            g.v3d.traffic.update(&g.world, 1.0 / 30.0);
        }
        g.v3d.clock = 10.0;
    }
    let shot = arg("--shot");
    if shot.is_some() {
        // Screenshot runs never touch the player's saves.
        World::redirect_saves(std::env::temp_dir().join(format!("era-shift-scripted-{}", std::process::id())));
    }
    let mut frames = 0;
    if !demo {
        g.toast("1885. Build a depot on the railway (3) or a port on the harbour (B), streets to it (1), then zone homes (5), mills near it (6) and shops (7). Space to start time.");
    }
    loop {
        clear_background(Color::new(0.16, 0.2, 0.14, 1.0));
        g.input();
        g.step();
        if let Some((_, t)) = &mut g.toast {
            *t -= get_frame_time();
            if *t <= 0.0 {
                g.toast = None;
            }
        }
        if g.three_d {
            g.draw_3d();
        } else {
            g.draw_map();
        }
        g.draw_preview();
        g.draw_ui();
        g.draw_offer();
        frames += 1;
        if let Some(path) = &shot
            && frames == 20
        {
            get_screen_data().export_png(path);
            break;
        }
        next_frame().await;
    }
}
