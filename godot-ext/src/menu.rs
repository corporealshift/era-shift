//! The main menu (at start, and Esc in play), the controls sheet (F2) and
//! the tutorial: a guided first town, one step at a time, with the tool for
//! each step lit up on the toolbar.

use super::*;
use era_sim::saves;
use godot::classes::{CheckButton, HSlider, LineEdit};

/// One step of the tutorial: what to do, and when it's done.
struct Step {
    title: &'static str,
    text: &'static str,
    /// The toolbar button to light up (an index into `Tool::ALL`).
    tool: Option<Tool>,
    done: fn(&EraCity) -> bool,
}

fn count(c: &EraCity, f: impl Fn(&Tile) -> bool) -> usize {
    c.world.tiles.iter().filter(|t| f(t)).count()
}

const STEPS: &[Step] = &[
    Step {
        title: "A way in",
        text: "Every town here starts with a way for people and goods to arrive. Press 3 for the Depot and click on clear land right beside the railway (the dark track), or, on a coast without a railway, press B and build a port on the water's edge. Drag with the right mouse button to look round; the wheel zooms.",
        tool: Some(Tool::Depot),
        done: |c| count(c, |t| t.kind == Kind::Depot || t.kind == Kind::Service(SKind::Port)) > 0,
    },
    Step {
        title: "Streets",
        text: "Press 1 for Road and drag out a few streets from the depot. A drag draws an L. Streets must join up with the depot: only lots on connected streets get built on. Leave a lot's width (one tile) between parallel streets.",
        tool: Some(Tool::Road),
        done: |c| count(c, |t| t.kind == Kind::Road && t.connected) >= c.tutorial_base + 10,
    },
    Step {
        title: "Homes",
        text: "Press 5 for Homes and drag a rectangle beside your streets. Zoning only marks the land: families build their own houses when they arrive. Zone at least ten lots.",
        tool: Some(Tool::Zone(Zone::Res)),
        done: |c| count(c, |t| t.kind == Kind::Lot(Zone::Res)) >= 10,
    },
    Step {
        title: "Work",
        text: "People come for jobs. Press 6 for Industry and zone a few lots close to the depot: mills need the railway within six tiles to ship their goods (until trucks, after 1915). Keep them a little away from the homes, which don't like the smoke.",
        tool: Some(Tool::Zone(Zone::Ind)),
        done: |c| count(c, |t| t.kind == Kind::Lot(Zone::Ind)) >= 4,
    },
    Step {
        title: "Shops",
        text: "Press 7 for Shops and zone two or three lots on a street between the homes and the mills. Shops want passing trade.",
        tool: Some(Tool::Zone(Zone::Com)),
        done: |c| count(c, |t| t.kind == Kind::Lot(Zone::Com)) >= 2,
    },
    Step {
        title: "Start the clock",
        text: "Press Space to start time ([ for 1x, ] for 3x). A month passes every four and a half seconds at 1x.",
        tool: None,
        done: |c| c.speed > 0,
    },
    Step {
        title: "The first families",
        text: "Watch the lots fill in. The top bar shows the date, people, money and what it's doing each month, and who is out of work. Wait until 40 people live in town; if nothing happens, check the lots are on streets joined to the depot.",
        tool: None,
        done: |c| c.world.population() >= 40,
    },
    Step {
        title: "Seeing the town",
        text: "The overlays show what the people feel. Press E for Desirability: green lots are where people want to live, red where they leave from. Q W E R and the rest of the letters (see F2) show access, condition, traffic, crime and more. Press a letter again to turn it off.",
        tool: None,
        done: |c| c.overlay != Overlay::None,
    },
    Step {
        title: "The books",
        text: "Money is the town's limit. Streets, rail and services cost upkeep every month; taxes bring it in. Press F1 for the town reports: what's going well, what needs seeing to, and the budget. F6 and F7 lower and raise the tax.",
        tool: None,
        done: |c| c.reports_open(),
    },
    Step {
        title: "Save it",
        text: "Press F5 to save this town to a slot. F9 lists your saves; the game also autosaves every five minutes of play.",
        tool: None,
        done: |c| c.saved_month.is_some() && c.slot.is_some(),
    },
    Step {
        title: "Your town",
        text: "That's the start. The rail era lasts until cars arrive around 1915, and each new era asks for different things: paved streets, wider roads and parking, new services, newer equipment. Keeping up costs money; falling behind costs people. Watch the report card (F1) and the advice in the top bar. Good luck!",
        tool: None,
        done: |_| false,
    },
];

/// The controls sheet (F2).
const HELP: &str = "\
BUILD                                   VIEW
1 Road   2 Rail   3 Depot   4 Streetcar     Right drag: orbit    Middle drag / arrows: pan
5 Homes  6 Industry  7 Shops  F Farms       Wheel: zoom    , . rotate    Home: reset
8 Bulldoze (again on an empty lot: unzone)  Tab: side panel    H: whole HUD
9 Widen  0 Parking  - Remove track (1915+)  Minimap: click to look there
L Levee   J Buy land   ; Sewer   / Elevator   = Expressway (1956+)
Page Up / Down: raised road (or rail)       TIME AND MONEY
                                            Space: pause    [ 1x    ] 3x
SERVICES                                    F6 / F7: tax down / up
Z Police  X Fire  C School  V College       F3 / F4: service budgets
M Hospital  N Park  B Port  G Waterworks    F10 / F11: borrow / repay a bond
' Sewage works  K Mall                      F1: reports  F8: sound  ⇧F8: music
R turns a building that isn't square        F5: save    F9: saves    Ctrl+Z: undo
                                            Enter / Backspace: accept / decline offers
                                            F12: photo
OVERLAYS
Q Access  W Condition  E Desirability  R Occupancy
T Traffic  Y Crime  U Pollution  I Police  O Fire danger
P Schools  A Water  S Land value  D Wear
                                            Esc: menu    F2: this sheet";

impl EraCity {
    pub(crate) fn build_menu_ui(&mut self, root: &mut Gd<Control>) {
        let me = self.to_gd();
        // Main menu
        let mut panel = PanelContainer::new_alloc();
        saves_ui::centre(&mut panel);
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 8);
        let mut title = label("Era Shift", 44);
        title.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        col.add_child(&title);
        let mut sub = label("Build a town in 1885 and keep it alive to today.", 15);
        sub.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        col.add_child(&sub);
        let big = |text: &str, method: &str| {
            let mut b = Button::new_alloc();
            b.set_text(text);
            b.add_theme_font_size_override("font_size", 18);
            b.set_custom_minimum_size(Vector2::new(380.0, 40.0));
            b.set_focus_mode(godot::classes::control::FocusMode::NONE);
            b.connect("pressed", &Callable::from_object_method(&me, method));
            b
        };
        let resume = big("Resume", "menu_resume");
        col.add_child(&resume);
        let cont = big("Continue", "menu_continue");
        col.add_child(&cont);
        col.add_child(&big("Tutorial: your first town", "menu_tutorial"));
        let mut row = HBoxContainer::new_alloc();
        let mut new = big("New town", "menu_new");
        new.set_custom_minimum_size(Vector2::new(230.0, 40.0));
        row.add_child(&new);
        let mut seed = LineEdit::new_alloc();
        seed.set_placeholder("valley no. (any)");
        seed.set_custom_minimum_size(Vector2::new(146.0, 40.0));
        seed.set_tooltip_text("The same number always gives the same valley. Leave empty for a new one.");
        row.add_child(&seed);
        col.add_child(&row);
        col.add_child(&big("Demo town (a working rail-era town)", "menu_demo"));
        col.add_child(&big("Saves…", "menu_saves"));
        col.add_child(&big("Controls  (F2)", "toggle_help"));
        // Sound and music: on or off, and how loud; kept between sessions.
        let st = self.settings;
        let mut grid = GridContainer::new_alloc();
        grid.set_columns(2);
        grid.add_theme_constant_override("h_separation", 12);
        let mut row = |text: &str, on: bool, vol: f32, toggled: &str, moved: &str| {
            let mut c = CheckButton::new_alloc();
            c.set_text(text);
            c.set_pressed_no_signal(on);
            c.set_focus_mode(godot::classes::control::FocusMode::NONE);
            c.set_custom_minimum_size(Vector2::new(150.0, 0.0));
            c.connect("toggled", &Callable::from_object_method(&me, toggled));
            let mut v = HSlider::new_alloc();
            v.set_min(0.0);
            v.set_max(1.0);
            v.set_step(0.05);
            v.set_value_no_signal(vol as f64);
            v.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
            v.set_v_size_flags(godot::classes::control::SizeFlags::SHRINK_CENTER);
            v.set_focus_mode(godot::classes::control::FocusMode::NONE);
            v.connect("value_changed", &Callable::from_object_method(&me, moved));
            grid.add_child(&c);
            grid.add_child(&v);
            (c, v)
        };
        let (sc, sv) = row("Sound  (F8)", st.sound_on, st.sound_volume, "menu_sound_on", "menu_sound_volume");
        let (mc, mv) = row("Music  (Shift F8)", st.music_on, st.music_volume, "menu_music_on", "menu_music_volume");
        col.add_child(&grid);
        self.sound_widgets = Some((sc, sv, mc, mv));
        col.add_child(&big("Quit", "menu_quit"));
        panel.add_child(&col);
        panel.set_visible(false);
        root.add_child(&panel);
        self.menu_panel = Some(panel);
        self.menu_resume_button = Some(resume);
        self.menu_continue_button = Some(cont);
        self.menu_seed = Some(seed);

        // Controls sheet
        let mut help = PanelContainer::new_alloc();
        saves_ui::centre(&mut help);
        let mut hcol = VBoxContainer::new_alloc();
        let mut top = HBoxContainer::new_alloc();
        let mut ht = label("Controls", 22);
        ht.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
        top.add_child(&ht);
        let mut close = Button::new_alloc();
        close.set_text("Close  (F2 / Esc)");
        close.set_focus_mode(godot::classes::control::FocusMode::NONE);
        close.connect("pressed", &Callable::from_object_method(&me, "toggle_help"));
        top.add_child(&close);
        hcol.add_child(&top);
        let mut text = label(HELP, 14);
        if let Some(f) = mono_font() {
            text.add_theme_font_override("font", &f);
        }
        hcol.add_child(&text);
        help.add_child(&hcol);
        help.set_visible(false);
        root.add_child(&help);
        self.help_panel = Some(help);

        // Tutorial card: top left, under the top bar.
        let mut tut = PanelContainer::new_alloc();
        tut.set_position(Vector2::new(8.0, 52.0));
        let mut tcol = VBoxContainer::new_alloc();
        let t1 = label("", 13);
        tcol.add_child(&t1);
        let t2 = label("", 19);
        tcol.add_child(&t2);
        let mut t3 = label("", 15);
        t3.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
        t3.set_custom_minimum_size(Vector2::new(400.0, 0.0));
        tcol.add_child(&t3);
        let mut skip = Button::new_alloc();
        skip.set_text("Skip the tutorial");
        skip.set_focus_mode(godot::classes::control::FocusMode::NONE);
        skip.connect("pressed", &Callable::from_object_method(&me, "end_tutorial"));
        tcol.add_child(&skip);
        tut.add_child(&tcol);
        tut.set_visible(false);
        root.add_child(&tut);
        self.tutorial_panel = Some(tut);
        self.tutorial_labels = vec![t1, t2, t3];
        self.tutorial_skip = Some(skip);
    }

    pub(crate) fn menu_open(&self) -> bool {
        self.menu_panel.as_ref().is_some_and(|p| p.is_visible())
    }

    pub(crate) fn help_open(&self) -> bool {
        self.help_panel.as_ref().is_some_and(|p| p.is_visible())
    }

    /// Show the main menu. `playing`: opened from a game in progress (Esc),
    /// so it offers Resume and pauses; at start it offers Continue.
    pub(crate) fn show_menu(&mut self, playing: bool) {
        if playing {
            self.menu_speed = self.speed;
            self.set_speed(0);
        }
        self.in_game = playing;
        let newest = saves::list_saves().into_iter().max_by_key(|i| i.meta.saved_at);
        if let Some(b) = self.menu_resume_button.as_mut() {
            b.set_visible(playing);
        }
        if let Some(b) = self.menu_continue_button.as_mut() {
            b.set_visible(!playing && newest.is_some());
            if let Some(i) = &newest {
                b.set_text(&format!("Continue: {} ({}, {} people)", i.slot.name(), i.meta.date, saves_ui::thousands(i.meta.population)));
            }
        }
        if let Some(p) = self.menu_panel.as_mut() {
            p.set_visible(true);
            p.reset_size();
        }
    }

    /// F8: sound on or off (the music has its own switch).
    pub(crate) fn toggle_sound(&mut self) {
        self.settings.sound_on = !self.settings.sound_on;
        self.settings.save();
        self.sync_sound_widgets();
        let msg = if self.settings.sound_on { "Sound on (F8)" } else { "Sound off (F8). Music: Shift+F8" };
        self.show_toast(msg);
    }

    /// Shift+F8: music on or off.
    pub(crate) fn toggle_music(&mut self) {
        self.settings.music_on = !self.settings.music_on;
        self.settings.save();
        self.sync_sound_widgets();
        let msg = if self.settings.music_on { "Music on (Shift+F8): a piece now and then, in the style of the era" } else { "Music off (Shift+F8)" };
        self.show_toast(msg);
    }

    fn sync_sound_widgets(&mut self) {
        let st = self.settings;
        if let Some((sc, sv, mc, mv)) = self.sound_widgets.as_mut() {
            sc.set_pressed_no_signal(st.sound_on);
            sv.set_value_no_signal(st.sound_volume as f64);
            mc.set_pressed_no_signal(st.music_on);
            mv.set_value_no_signal(st.music_volume as f64);
        }
    }

    pub(crate) fn hide_menu(&mut self) {
        if let Some(p) = self.menu_panel.as_mut() {
            p.set_visible(false);
        }
    }

    /// Start a game from the menu, asking first if a town in play would be lost.
    fn start_from_menu(&mut self, seed: i64, demo: bool, tutorial: bool) {
        self.pending_tutorial = tutorial;
        if self.in_game && self.world.population() > 0 {
            self.hide_menu();
            self.ask(saves_ui::Pending::NewGame { seed, demo });
        } else {
            self.hide_menu();
            self.start_game(seed, demo);
        }
    }

    /// A new game, with the tutorial if it was asked for.
    pub(crate) fn start_game(&mut self, seed: i64, demo: bool) {
        self.new_game(seed, demo);
        self.in_game = true;
        if std::mem::take(&mut self.pending_tutorial) {
            self.begin_tutorial();
        } else {
            self.end_tutorial();
        }
    }

    fn begin_tutorial(&mut self) {
        self.tutorial = Some(0);
        self.tutorial_base = count(self, |t| t.kind == Kind::Road && t.connected);
        self.show_tutorial_step();
        // The tutorial says it all: no opening toast over it.
        self.toast_left = 0.0;
    }

    fn show_tutorial_step(&mut self) {
        let Some(k) = self.tutorial else { return };
        let s = &STEPS[k];
        let texts = [format!("TUTORIAL  ·  step {} of {}", k + 1, STEPS.len()), s.title.to_string(), s.text.to_string()];
        for (l, t) in self.tutorial_labels.iter_mut().zip(texts) {
            l.set_text(&t);
        }
        let last = k + 1 == STEPS.len();
        if let Some(b) = self.tutorial_skip.as_mut() {
            b.set_text(if last { "Finish" } else { "Skip the tutorial" });
        }
        if let Some(p) = self.tutorial_panel.as_mut() {
            p.set_visible(true);
            p.reset_size();
        }
    }

    /// Advance when a step is done; pulse the step's tool on the toolbar.
    pub(crate) fn tutorial_step(&mut self) {
        let Some(k) = self.tutorial else { return };
        if (STEPS[k].done)(self) && k + 1 < STEPS.len() {
            self.tutorial = Some(k + 1);
            self.synth.play(sound::Sfx::Cash);
            self.show_tutorial_step();
        }
        let k = self.tutorial.unwrap_or(0);
        let lit = STEPS[k].tool.and_then(|t| Tool::ALL.iter().position(|x| *x == t));
        let pulse = 0.5 + 0.5 * (self.clock * 5.0).sin();
        for (i, b) in self.tool_buttons.iter_mut().enumerate() {
            // self_modulate: the toolbar's own lock dimming uses modulate.
            b.set_self_modulate(if Some(i) == lit { rgba(1.0, 0.45 + 0.35 * pulse, 0.1 + 0.3 * pulse, 1.0) } else { rgba(1.0, 1.0, 1.0, 1.0) });
        }
    }
}

#[godot_api(secondary)]
impl EraCity {
    #[func]
    pub fn menu_resume(&mut self) {
        self.hide_menu();
        let s = self.menu_speed;
        self.set_speed(s);
    }

    #[func]
    pub fn menu_continue(&mut self) {
        let Some(newest) = saves::list_saves().into_iter().max_by_key(|i| i.meta.saved_at) else { return };
        self.hide_menu();
        match World::load_slot(newest.slot) {
            Ok(w) => {
                self.adopt(w, newest.slot);
                self.in_game = true;
                self.end_tutorial();
            }
            Err(e) => self.show_toast(&e),
        }
    }

    #[func]
    pub fn menu_tutorial(&mut self) {
        // The tutorial always plays the same friendly valley.
        self.start_from_menu(TUTORIAL_SEED, false, true);
    }

    #[func]
    pub fn menu_new(&mut self) {
        let typed = self.menu_seed.as_ref().map(|s| s.get_text().to_string()).unwrap_or_default();
        let seed = typed.trim().parse::<i64>().ok().unwrap_or_else(|| {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64 % 1_000_000).unwrap_or(1885)
        });
        self.start_from_menu(seed, false, false);
    }

    #[func]
    pub fn menu_demo(&mut self) {
        self.start_from_menu(1885, true, false);
    }

    #[func]
    pub fn menu_saves(&mut self) {
        self.hide_menu();
        self.show_saves(true);
    }

    #[func]
    pub fn menu_sound_on(&mut self, on: bool) {
        self.settings.sound_on = on;
        self.settings.save();
    }

    #[func]
    pub fn menu_sound_volume(&mut self, v: f64) {
        self.settings.sound_volume = v as f32;
        self.settings.sound_on = true;
        self.settings.save();
        self.sync_sound_widgets();
        self.synth.play(sound::Sfx::Click);
    }

    #[func]
    pub fn menu_music_on(&mut self, on: bool) {
        self.settings.music_on = on;
        self.settings.save();
    }

    #[func]
    pub fn menu_music_volume(&mut self, v: f64) {
        self.settings.music_volume = v as f32;
        self.settings.music_on = true;
        self.settings.save();
        self.sync_sound_widgets();
    }

    #[func]
    pub fn menu_quit(&mut self) {
        self.base().get_tree().quit();
    }

    #[func]
    pub fn toggle_help(&mut self) {
        let on = !self.help_open();
        if let Some(p) = self.help_panel.as_mut() {
            p.set_visible(on);
            p.reset_size();
        }
        if on {
            self.hide_menu();
        }
    }

    #[func]
    pub fn end_tutorial(&mut self) {
        self.tutorial = None;
        if let Some(p) = self.tutorial_panel.as_mut() {
            p.set_visible(false);
        }
        for b in self.tool_buttons.iter_mut() {
            b.set_self_modulate(rgba(1.0, 1.0, 1.0, 1.0));
        }
    }
}

/// The valley the tutorial plays: a railway through flat land.
pub const TUTORIAL_SEED: i64 = 1885;

/// A monospaced system font for the controls sheet, if there is one.
fn mono_font() -> Option<Gd<godot::classes::Font>> {
    let mut f = godot::classes::SystemFont::new_gd();
    f.set_font_names(&PackedStringArray::from(&[GString::from("DejaVu Sans Mono"), GString::from("Liberation Mono"), GString::from("monospace")]));
    Some(f.upcast())
}

impl EraCity {
    /// `--tutorial-run`: plays the tutorial through by calling the tools
    /// directly (not clicks: the valley differs), printing each step.
    pub(crate) fn tutorial_run_step(&mut self) {
        let Some(f) = self.tutorial_run else { return };
        self.tutorial_run = Some(f + 1);
        let step = self.tutorial.map(|k| STEPS[k].title).unwrap_or("none");
        if f % 10 == 0 {
            godot_print!("[tutorial] frame {f}: step {:?} {step}, pop {}, {}", self.tutorial, self.world.population(), self.world.date_string());
        }
        let w = &mut self.world;
        match f {
            5 => {
                // A depot on the railway, where streets can reach it.
                let spot = (0..N).filter(|&i| w.owns(i) && w.tiles[i].kind == Kind::Empty && (i % W) > 12 && (i % W) < W - 12).filter(|&i| !w.plan(Tool::Depot, &[i]).ops.is_empty())
                    .min_by_key(|&i| (i % W).abs_diff(W / 2) + (i / W).abs_diff(H / 2));
                match spot {
                    Some(i) => {
                        w.apply(Tool::Depot, &[i]);
                        self.tutorial_spot = i;
                    }
                    None => {
                        godot_print!("[tutorial] no place for a depot");
                        self.tutorial_run = None;
                    }
                }
            }
            15 => {
                // A street grid off the depot: a spine and cross streets, on
                // whichever side of the railway has room.
                let d = self.tutorial_spot;
                let (x, y) = ((d % W) as i32, (d / W) as i32);
                for dir in [1i32, -1] {
                    let line = |a: i32, b: i32, c: i32, e: i32| -> Vec<usize> {
                        let mut v = Vec::new();
                        for yy in a.min(c)..=a.max(c) {
                            for xx in b.min(e)..=b.max(e) {
                                v.push(yy as usize * W + xx as usize);
                            }
                        }
                        v
                    };
                    let spine = line(y + dir, x, y + dir * 9, x);
                    if w.plan(Tool::Road, &spine).ops.len() < 6 {
                        continue;
                    }
                    w.apply(Tool::Road, &spine);
                    for k in [3, 6, 9] {
                        w.apply(Tool::Road, &line(y + dir * k, x - 6, y + dir * k, x + 6));
                    }
                    self.tutorial_side = dir;
                    break;
                }
            }
            25 | 35 | 45 => {
                let d = self.tutorial_spot;
                let (x, y) = ((d % W) as i32, (d / W) as i32);
                let dir = self.tutorial_side;
                let (zone, rows, cols) = match f {
                    25 => (Zone::Res, [4, 5, 7, 8], (x - 6, x - 1)),
                    35 => (Zone::Ind, [1, 2, 0, 0], (x + 1, x + 5)),
                    _ => (Zone::Com, [4, 5, 0, 0], (x + 1, x + 3)),
                };
                for r in rows.into_iter().filter(|&r| r > 0) {
                    let cells: Vec<usize> = (cols.0..=cols.1).map(|xx| (y + dir * r) as usize * W + xx as usize).collect();
                    let p = w.apply(Tool::Zone(zone), &cells);
                    godot_print!("[tutorial] zoning {zone:?} row {r}: {} lots, {:?}", p.ops.len(), p.note);
                }
            }
            55 => self.set_speed(3),
            _ => {}
        }
        if self.tutorial == Some(7) && f > 60 {
            self.set_overlay(2);
        }
        if self.tutorial == Some(8) {
            self.show_reports(true);
        }
        if self.tutorial == Some(9) {
            self.show_reports(false);
            self.quick_save();
        }
        if self.tutorial == Some(STEPS.len() - 1) || f > 3000 {
            godot_print!("[tutorial] ended at step {:?} ({}) after {f} frames, pop {}, {}", self.tutorial, step, self.world.population(), self.world.date_string());
            self.tutorial_run = None;
        }
    }
}
