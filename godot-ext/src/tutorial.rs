//! The tutorial: a guided first town on a friendly valley, one step at a
//! time, with the step's tool pulsing on the toolbar. It moves on by
//! itself when a step is done and can be left at any time.
//!
//! `--tutorial` starts it (with `--tutorial-step N` for screenshots);
//! `--tutorial-run` plays it through from a script, printing each step, and
//! with `--tutorial-shots DIR` saves a picture as each step comes up.

use super::*;
use era_world::plots::Zone;
use era_world::rail::Rail;
use era_world::services::Service;
use free_ui::FreeAct;

/// The valley the tutorial always plays: the road in ends by the railway,
/// with room either side.
pub(crate) const TUTORIAL_SEED: i64 = 1;

/// One step: what to do, the toolbar button to light, and when it's done.
struct Step {
    title: &'static str,
    text: &'static str,
    tool: Option<FreeAct>,
    done: fn(&EraCity, &State) -> bool,
}

/// The tutorial's state and its card.
#[derive(Default)]
pub(crate) struct State {
    /// The step on screen; `STEPS.len()` when all are done.
    pub step: Option<usize>,
    /// The next game started wants the tutorial.
    pub pending: bool,
    /// Saves made this session (the last step waits for one).
    pub saves: u32,
    base_roads: usize,
    base_saves: u32,
    panel: Option<Gd<PanelContainer>>,
    labels: Vec<Gd<Label>>,
    leave: Option<Gd<Button>>,
    /// --tutorial-run: the frame, what each step's check found, where
    /// pictures go.
    pub run: Option<u32>,
    run_log: Vec<(usize, bool)>,
    pub shots: Option<std::path::PathBuf>,
    shot_step: Option<usize>,
    depot_at: Option<[f32; 2]>,
}

/// Streets joined to the road in, not counting the county's own.
fn roads(c: &EraCity) -> usize {
    let Some(g) = c.free.as_ref() else { return 0 };
    let reach = g.reachable();
    g.net.segs.iter().zip(reach).filter(|(s, r)| *r && !s.county && s.way.is_road()).count()
}

fn zoned(c: &EraCity, z: Zone) -> usize {
    c.free.as_ref().map(|g| g.plots.iter().filter(|p| p.zone == Some(z)).count()).unwrap_or(0)
}

const STEPS: &[Step] = &[
    Step {
        title: "Streets",
        text: "The county road ends in the middle of the valley, on the town's own land (inside the red-brown line; 7 Land buys more). Press 1 (or click Roads) and pick Street, click at the road's end, then click again to finish. Shift-click bends a road; right-click puts the tool down. Use WASD to move the map, Q/E or right-drag to rotate, and the wheel to zoom. Lay three or four streets joined to the road.",
        tool: Some(FreeAct::Way(era_world::net::Way::Street)),
        done: |c, s| roads(c) >= s.base_roads + 3,
    },
    Step {
        title: "A freight depot",
        text: "Goods leave by rail. Open 3 Transit on the dock, pick Freight, and click right beside the railway on the town's land near your streets. (Later, drop a Passenger depot by Main Street to bring commuters and boost nearby shops.)",
        tool: Some(FreeAct::Service(Service::FreightDepot)),
        done: |c, _| c.free.as_ref().is_some_and(|g| !Rail::new(g).freight_depots(g).is_empty()),
    },
    Step {
        title: "Homes",
        text: "Along each side of a street the land is cut into plots. Open 2 Zones and pick Homes, then click plots to zone them (or drag to paint, Shift-click for a whole side). Families build their own houses once they arrive. Zone at least eight.",
        tool: Some(FreeAct::Zone(Some(Zone::Res))),
        done: |c, _| zoned(c, Zone::Res) >= 8,
    },
    Step {
        title: "Work",
        text: "People come for jobs. In 2 Zones, pick Mills and zone three plots near the depot: mills ship by rail, so they need a depot within six units (until trucks arrive in 1915). Keep them a little apart from homes because of smoke.",
        tool: Some(FreeAct::Zone(Some(Zone::Ind))),
        done: |c, _| zoned(c, Zone::Ind) >= 3,
    },
    Step {
        title: "Shops",
        text: "In 2 Zones, pick Shops and zone two plots on a street between the homes and the mills, where people pass.",
        tool: Some(FreeAct::Zone(Some(Zone::Com))),
        done: |c, _| zoned(c, Zone::Com) >= 2,
    },
    Step {
        title: "Start the clock",
        text: "Press Space to start time (or click 1x / 3x at the top left, or press [ / ]). Half a month passes every four and a half seconds at 1x.",
        tool: None,
        done: |c, _| c.speed > 0,
    },
    Step {
        title: "The first families",
        text: "Watch the plots fill in. The top bar shows the date, treasury, population and jobs; the Demand bars on the dock show what the town wants zoned next. Wait until 40 people live in town.",
        tool: None,
        done: |c, _| c.free.as_ref().is_some_and(|g| g.population() >= 40),
    },
    Step {
        title: "Seeing the town",
        text: "Overlays show how the town is doing. Press O for the next one (Shift+O for the last), or pick one from the buttons above the minimap: desirability, traffic, crime, water and more. Click Off above the minimap to return to the plain view.",
        tool: None,
        done: |c, _| c.free_overlay != Overlay::None,
    },
    Step {
        title: "The books",
        text: "Money is the town's limit. Streets, rail and services cost upkeep every month; taxes bring it in. Press F1 (or click Reports) for town reports and history, or press B (or click Budget / the treasury) for taxes and bonds.",
        tool: None,
        done: |c, _| c.reports_open(),
    },
    Step {
        title: "Save it",
        text: "Press F5 (or click Save) to save your town. F9 lists your saves, and Continue on the menu brings back the latest. The game also autosaves every five minutes of play.",
        tool: None,
        done: |_, s| s.saves > s.base_saves,
    },
];

const FINISHED: &str = "That's the town started. From here: buy land (7 Land) as it fills, add police, fire, schools (5 Services) and water (4 Utilities) as it grows, and keep an eye on the budget (B). The motor age comes in 1915. Press F2 (or ?) anytime for controls.";

impl EraCity {
    pub(crate) fn build_tutorial_ui(&mut self, root: &mut Gd<Control>) {
        let me = self.to_gd();
        // The card sits top left, under the top bar.
        let mut card = PanelContainer::new_alloc();
        card.set_position(Vector2::new(8.0, 52.0));
        let mut col = VBoxContainer::new_alloc();
        let t1 = label("", 13);
        col.add_child(&t1);
        let t2 = label("", 21);
        col.add_child(&t2);
        let mut t3 = label("", 15);
        t3.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
        t3.set_custom_minimum_size(Vector2::new(420.0, 0.0));
        col.add_child(&t3);
        let mut leave = Button::new_alloc();
        leave.set_text("Leave the tutorial");
        leave.set_focus_mode(godot::classes::control::FocusMode::NONE);
        leave.connect("pressed", &Callable::from_object_method(&me, "end_tutorial"));
        col.add_child(&leave);
        card.add_child(&col);
        card.set_visible(false);
        root.add_child(&card);
        self.tut.panel = Some(card);
        self.tut.labels = vec![t1, t2, t3];
        self.tut.leave = Some(leave);
    }

    pub(crate) fn begin_tutorial(&mut self, step: usize) {
        self.tut.step = Some(step.min(STEPS.len()));
        self.tut.base_roads = roads(self);
        self.tut.base_saves = self.tut.saves;
        // Look at where the road in ends, where the town begins.
        if let Some(g) = self.free.as_ref() {
            let end = g.map.road[1];
            let (x, z) = (end[0] + 6.0, end[1] - 4.0);
            self.target = Vector3::new(x, era_art::freeworld::surface_y(&g.map, x, z), z);
            (self.yaw, self.pitch, self.dist) = (0.3, 1.0, 30.0);
        }
        self.show_tutorial_step();
        // The card says it all: no opening toast over it.
        self.toast_left = 0.0;
    }

    fn show_tutorial_step(&mut self) {
        let Some(k) = self.tut.step else { return };
        let texts = match STEPS.get(k) {
            Some(s) => [format!("TUTORIAL  ·  step {} of {}", k + 1, STEPS.len()), s.title.to_string(), s.text.to_string()],
            None => ["TUTORIAL  ·  done".to_string(), "Your town".to_string(), FINISHED.to_string()],
        };
        for (l, t) in self.tut.labels.iter_mut().zip(texts) {
            l.set_text(&t);
        }
        if let Some(b) = self.tut.leave.as_mut() {
            b.set_text(if k >= STEPS.len() { "Finish" } else { "Leave the tutorial" });
        }
        if let Some(p) = self.tut.panel.as_mut() {
            p.set_visible(true);
            p.reset_size();
        }
    }

    /// Every frame: move on when a step is done, and pulse its tool.
    pub(crate) fn tutorial_step(&mut self) {
        self.tutorial_run_step();
        let Some(k) = self.tut.step else { return };
        if k < STEPS.len() && (STEPS[k].done)(self, &self.tut) {
            self.tut.step = Some(k + 1);
            self.synth.play(sound::Sfx::Cash);
            self.show_tutorial_step();
        }
        let k = self.tut.step.unwrap_or(0);
        let lit = STEPS.get(k).and_then(|s| s.tool);
        let lit_cat = lit.and_then(|a| a.category());
        let pulse = 0.5 + 0.5 * (self.clock * 5.0).sin();
        let glow = rgba(1.0, 0.45 + 0.35 * pulse, 0.1 + 0.3 * pulse, 1.0);
        let plain = rgba(1.0, 1.0, 1.0, 1.0);
        for (b, cat) in self.dock_cats.iter_mut() {
            b.set_self_modulate(if Some(*cat) == lit_cat { glow } else { plain });
        }
        for (b, act) in self.free_buttons.iter_mut() {
            b.set_self_modulate(if Some(*act) == lit { glow } else { plain });
        }
    }

    fn depot_spot(&self, near: [f32; 2]) -> Option<[f32; 2]> {
        depot_spot(self.free.as_ref()?, near)
    }

    /// Zone up to `n` plots of zone `z`, nearest `near` first (or farthest).
    fn run_zone(&mut self, z: Zone, n: usize, near: [f32; 2], farthest: bool) {
        let Some(g) = free_mut!(self) else { return };
        let d = |p: [f32; 2]| (p[0] - near[0]).powi(2) + (p[1] - near[1]).powi(2);
        let mut ks: Vec<usize> = (0..g.plots.len()).filter(|&k| g.plots[k].zone.is_none()).collect();
        ks.sort_by(|&a, &b| d(g.plots[a].centre).total_cmp(&d(g.plots[b].centre)));
        if farthest {
            ks.reverse();
        }
        let mut done = 0;
        for k in ks {
            if done == n {
                break;
            }
            if g.zone_plot(k, Some(z)).is_some() {
                done += 1;
            }
        }
    }

    /// --tutorial-run: play it through, checking each step comes up.
    fn tutorial_run_step(&mut self) {
        let Some(f) = self.tut.run else { return };
        self.tut.run = Some(f + 1);
        // A picture as each step comes up.
        if let (Some(dir), Some(k)) = (self.tut.shots.clone(), self.tut.step) {
            if self.tut.shot_step != Some(k) && f > 4 {
                self.tut.shot_step = Some(k);
                if let Some(img) = self.base().get_viewport().and_then(|v| v.get_texture()).and_then(|t| t.get_image()) {
                    let _ = std::fs::create_dir_all(&dir);
                    img.save_png(dir.join(format!("tut-{:02}.png", k + 1)).to_string_lossy().as_ref());
                }
            }
        }
        let Some(g) = self.free.as_ref() else { return };
        let end = g.map.road[1];
        let pt = |dx: f32, dz: f32| [end[0] + dx, end[1] + dz];
        let at = |c: &mut EraCity, want: usize| {
            let ok = c.tut.step == Some(want);
            c.tut.run_log.push((want, ok));
        };
        match f {
            10 => at(self, 0),
            12 => self.push_key(Key::KEY_1),
            14 => self.free_click(pt(0.0, 0.0), false),
            16 => self.free_click(pt(10.0, 0.0), false),
            20 => self.free_click(pt(13.0, -4.0), true),
            22 => self.free_click(pt(10.0, -9.0), false),
            30 => at(self, 1),
            32 => match self.depot_spot(pt(10.0, -5.0)) {
                Some(p) => {
                    self.free_zone = None;
                    self.free_service = Some(Service::FreightDepot);
                    self.free_click(p, false);
                }
                None => godot_print!("[tutorial-run] no spot for a depot"),
            },
            40 => at(self, 2),
            42 => {
                let d = self.free.as_ref().and_then(|g| g.services.iter().find(|s| s.kind == Service::FreightDepot).map(|s| s.centre())).unwrap_or(pt(10.0, -5.0));
                self.tut.depot_at = Some(d);
                self.run_zone(Zone::Res, 9, d, true);
            }
            46 => at(self, 3),
            48 => {
                let d = self.tut.depot_at.unwrap_or(pt(10.0, -5.0));
                self.run_zone(Zone::Ind, 3, d, false);
            }
            52 => at(self, 4),
            54 => {
                let d = self.tut.depot_at.unwrap_or(pt(10.0, -5.0));
                self.run_zone(Zone::Com, 2, d, false);
            }
            58 => at(self, 5),
            60 => self.push_key(Key::SPACE),
            64 => at(self, 6),
            66 => {
                self.push_key(Key::SPACE);
                let g = free_mut!(self).unwrap();
                let mut weeks = 0;
                while g.population() < 40 && weeks < 240 {
                    g.week_tick();
                    weeks += 1;
                }
                godot_print!("[tutorial-run] {} people after {weeks} ticks ({})", g.population(), era_world::finance::month_name(g.week));
            }
            72 => at(self, 7),
            74 => self.push_key(Key::O),
            78 => at(self, 8),
            80 => self.push_key(Key::F1),
            84 => at(self, 9),
            86 => self.push_key(Key::ESCAPE),
            88 => self.push_key(Key::F5),
            94 => at(self, STEPS.len()),
            100 => {
                for &(k, ok) in &self.tut.run_log {
                    let what = STEPS.get(k).map(|s| s.title).unwrap_or("finished");
                    godot_print!("[tutorial-run] step {}: {what}: {}", k + 1, if ok { "ok" } else { "FAILED" });
                }
                self.base().get_tree().quit();
            }
            _ => {}
        }
    }
}

#[godot_api(secondary)]
impl EraCity {
    #[func]
    pub fn end_tutorial(&mut self) {
        self.tut.step = None;
        if let Some(p) = self.tut.panel.as_mut() {
            p.set_visible(false);
        }
        for (b, _) in self.dock_cats.iter_mut() {
            b.set_self_modulate(rgba(1.0, 1.0, 1.0, 1.0));
        }
        for (b, _) in self.free_buttons.iter_mut() {
            b.set_self_modulate(rgba(1.0, 1.0, 1.0, 1.0));
        }
    }

    #[func]
    pub fn menu_tutorial(&mut self) {
        self.tut.pending = true;
        self.start_from_menu(TUTORIAL_SEED);
    }
}

/// A spot beside the railway, on the town's land, where a depot would stand
/// on live track: the nearest such to `near`.
pub(crate) fn depot_spot(g: &Game, near: [f32; 2]) -> Option<[f32; 2]> {
    let r = &g.map.rail;
    let mut spots = Vec::new();
    for w in r.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt().max(1e-3);
        let n = [-(b[1] - a[1]) / len, (b[0] - a[0]) / len];
        for t in 0..(len as usize * 2) {
            let f = t as f32 / (len * 2.0);
            let p = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
            for side in [-1.0, 1.0] {
                for off in [1.3, 1.8, 2.4] {
                    let q = [p[0] + n[0] * side * off, p[1] + n[1] * side * off];
                    if g.owns(q) {
                        spots.push(q);
                    }
                }
            }
        }
    }
    let d = |p: &[f32; 2]| (p[0] - near[0]).powi(2) + (p[1] - near[1]).powi(2);
    spots.sort_by(|x, y| d(x).total_cmp(&d(y)));
    spots.into_iter().take(400).find(|&q| {
        let mut c = g.clone();
        c.build_service(Service::FreightDepot, q).is_ok() && !Rail::new(&c).freight_depots(&c).is_empty()
    })
}
