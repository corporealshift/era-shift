//! Saving and loading: five slots, three rotating autosaves, the Saves
//! window (F9), and the confirm box that stands before anything that would
//! throw a town away (loading over it, saving over another town, starting
//! afresh). Brought over from the tile game (UI-COMPARISON.md, item 1).
//! `--saves-run` checks it all from a script (`--saves-shots DIR` for
//! pictures of the window and the boxes).

use super::*;
use era_world::saves::{self, Slot};

/// Seconds of unpaused play between autosaves.
const AUTOSAVE_SECS: f32 = 300.0;
const ROW_W: f32 = 430.0;

/// What the confirm box will do if the player says yes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Pending {
    Load(Slot),
    SaveOver(Slot),
    NewGame(i64),
}

impl EraCity {
    /// The slot F5 writes to: the one this town was last saved to or
    /// loaded from, else a slot already holding this town, else the first
    /// empty one. None when every slot holds some other town.
    fn quick_slot(&self) -> Option<Slot> {
        if self.slot.is_some() {
            return self.slot;
        }
        let town = self.free.as_ref().map(|g| g.town_id).unwrap_or(0);
        let list = saves::list_saves();
        let held = |s: Slot| list.iter().find(|i| i.slot == s);
        let manual = (1..=saves::SLOTS).map(Slot::Manual);
        manual.clone().find(|&s| town != 0 && held(s).is_some_and(|i| i.meta.town == town)).or_else(|| manual.clone().find(|&s| held(s).is_none()))
    }

    pub(crate) fn quick_save(&mut self) {
        match self.quick_slot() {
            Some(s) => self.save_into(s),
            None => {
                self.open_saves(true);
                self.show_toast("Every slot holds a town: pick one to save over.");
            }
        }
    }

    fn save_into(&mut self, slot: Slot) {
        let Some(g) = self.free.as_ref() else { return };
        let (date, month) = (era_world::finance::month_name(g.week), g.week);
        match g.save_slot(slot) {
            Ok(()) => {
                self.slot = Some(slot);
                self.saved_month = Some(month);
                self.tut.saves += 1;
                self.synth.play(sound::Sfx::Click);
                self.show_toast(&format!("Saved {date} to {}. F9 lists your saves.", slot.name()));
            }
            Err(e) => self.show_toast(&e),
        }
        if self.saves_open() {
            self.open_saves(false);
        }
    }

    /// Put a loaded town in play.
    fn adopt(&mut self, g: Game, slot: Slot) {
        let date = era_world::finance::month_name(g.week);
        self.start_with(g);
        self.set_speed(0);
        self.end_tutorial();
        self.in_game = true;
        self.slot = matches!(slot, Slot::Manual(_)).then_some(slot);
        self.saved_month = self.free.as_ref().map(|g| g.week);
        self.show_saves(false);
        self.show_toast(&format!("Loaded {date} from {}. Paused.", slot.name()));
    }

    pub(crate) fn load_from(&mut self, slot: Slot) {
        match Game::load_slot(slot) {
            Ok(g) => self.adopt(g, slot),
            Err(e) => self.show_toast(&e),
        }
    }

    /// Whether loading or starting afresh would lose anything.
    pub(crate) fn town_at_stake(&self) -> bool {
        self.in_game
            && self.free.as_ref().is_some_and(|g| (g.week > 0 || !g.net.segs.iter().all(|s| s.county)) && g.credit.collapsed.is_none())
            && self.saved_month != self.free.as_ref().map(|g| g.week)
    }

    /// The game over card, once a town is finished (Kyle: "there should be
    /// a "game over" screen too"): what happened, how the town did, and a
    /// save to load or a new valley. Shown once for each town; checked
    /// every frame, so a finished town loaded from a save shows it too.
    pub(crate) fn show_game_over(&mut self) {
        let Some(g) = self.free.as_ref() else { return };
        let Some(why) = g.credit.collapsed.clone() else {
            // Going on (or back to a save from before the end): if it
            // fails again, the card comes up again.
            self.gameover_town = None;
            if let Some(p) = self.gameover_panel.as_mut().filter(|p| p.is_visible()) {
                p.set_visible(false);
            }
            return;
        };
        if self.gameover_town == Some(g.town_id) || !self.in_game {
            return;
        }
        self.gameover_town = Some(g.town_id);
        let text = game_over_text(g, &why);
        if let Some(l) = self.gameover_label.as_mut() {
            l.set_text(&text);
        }
        if let Some(p) = self.gameover_panel.as_mut() {
            p.set_visible(true);
        }
        self.synth.play(sound::Sfx::Denied);
    }

    pub(crate) fn game_over_open(&self) -> bool {
        self.gameover_panel.as_ref().is_some_and(|p| p.is_visible())
    }

    /// How much of this town a load or a new game would lose.
    fn unsaved_text(&self) -> String {
        let Some(g) = self.free.as_ref() else { return String::new() };
        let date = era_world::finance::month_name(g.week);
        match self.saved_month {
            Some(m) if m == g.week => "Your town is saved as it stands.".into(),
            Some(m) => {
                let n = g.week.saturating_sub(m);
                let weeks = if n == 1 { "a week ago; that week".to_string() } else { format!("{n} weeks ago; those weeks") };
                format!("Your town ({date}) was last saved {weeks} will be lost.")
            }
            None => format!("Your town ({date}) has never been saved and will be lost."),
        }
    }

    pub(crate) fn ask(&mut self, what: Pending) {
        let describe = |s: Slot| saves::slot_meta(s).map(|m| format!("{} ({}, {} people)", s.name(), m.date, thousands(m.population))).unwrap_or_else(|| s.name());
        let text = match what {
            Pending::Load(s) => format!("Load {}?\n{}", describe(s), self.unsaved_text()),
            Pending::SaveOver(s) => format!("Save over {}?\nThe town in it now is a different one, and it will be gone.", describe(s)),
            Pending::NewGame(_) => format!("Start a new town{}?\n{}", if self.tut.pending { " (the tutorial)" } else { " in a new valley" }, self.unsaved_text()),
        };
        let yes = match what {
            Pending::Load(_) => "Load  (Enter)",
            Pending::SaveOver(_) => "Save over it  (Enter)",
            Pending::NewGame(_) => "Start  (Enter)",
        };
        self.confirm = Some(what);
        if let Some(l) = self.confirm_label.as_mut() {
            l.set_text(&text);
        }
        if let Some(b) = self.confirm_yes_button.as_mut() {
            b.set_text(yes);
        }
        if let Some(p) = self.confirm_panel.as_mut() {
            p.set_visible(true);
            p.reset_size();
        }
        self.synth.play(sound::Sfx::Click);
    }

    pub(crate) fn confirm_open(&self) -> bool {
        self.confirm.is_some()
    }

    pub(crate) fn saves_open(&self) -> bool {
        self.saves_panel.as_ref().is_some_and(|p| p.is_visible())
    }

    pub(crate) fn show_saves(&mut self, on: bool) {
        if on {
            self.open_saves(false);
        } else if let Some(p) = self.saves_panel.as_mut() {
            p.set_visible(false);
        }
    }

    /// Fill the Saves window from the disk and show it.
    fn open_saves(&mut self, saving: bool) {
        let me = self.to_gd();
        let list = saves::list_saves();
        let current = self.slot;
        let playing = self.in_game;
        let town = self.free.as_ref().map(|g| g.town_id).unwrap_or(0);
        let Some(rows) = self.saves_rows.as_mut() else { return };
        for mut c in rows.get_children().iter_shared() {
            rows.remove_child(&c);
            c.queue_free();
        }
        let heading = |rows: &mut Gd<VBoxContainer>, text: &str| {
            let mut l = label(text, 15);
            l.set_self_modulate(rgba(1.0, 1.0, 1.0, 0.7));
            l.set_uppercase(true);
            rows.add_child(&l);
        };
        heading(rows, if saving { "Pick a slot to save into" } else { "Your towns" });
        for slot in Slot::all() {
            let info = list.iter().find(|i| i.slot == slot);
            if slot == Slot::Auto(1) {
                heading(rows, "Autosaves (every 5 minutes of play)");
            }
            if slot == Slot::Old && info.is_none() {
                continue;
            }
            if slot == Slot::Old {
                heading(rows, "From before save slots");
            }
            let mut row = HBoxContainer::new_alloc();
            let text = match info {
                Some(i) => {
                    let here = if playing && Some(slot) == current { "  ◀ this town" } else if playing && town != 0 && i.meta.town == town { "  (this town)" } else { "" };
                    format!("{}:  {} · {} people · {}\n      saved {}{here}", slot.name(), i.meta.date, thousands(i.meta.population), money_text(i.meta.money), saves::age_text(i.meta.saved_at))
                }
                None => format!("{}:  empty", slot.name()),
            };
            let mut l = label(&text, 14);
            l.set_custom_minimum_size(Vector2::new(ROW_W, 0.0));
            row.add_child(&l);
            if matches!(slot, Slot::Manual(_)) && playing {
                let mut b = Button::new_alloc();
                b.set_text("Save here");
                b.set_focus_mode(godot::classes::control::FocusMode::NONE);
                b.connect("pressed", &Callable::from_object_method(&me, "slot_save").bindv(&varray![slot.code()]));
                row.add_child(&b);
            }
            if info.is_some() {
                let mut b = Button::new_alloc();
                b.set_text("Load");
                b.set_focus_mode(godot::classes::control::FocusMode::NONE);
                b.connect("pressed", &Callable::from_object_method(&me, "slot_load").bindv(&varray![slot.code()]));
                row.add_child(&b);
            }
            rows.add_child(&row);
        }
        if let Some(p) = self.saves_panel.as_mut() {
            p.set_visible(true);
            p.reset_size();
        }
    }

    /// Unpaused play counts towards the next autosave, which takes turns
    /// over three files of its own (never the player's slots). The town is
    /// compressed and written on a worker thread so play doesn't stall.
    pub(crate) fn autosave_step(&mut self, dt: f32) {
        if let Some(job) = self.autosave_job.take_if(|j| j.is_finished()) {
            match job.join() {
                Ok(Ok(name)) => godot_print!("[autosave] {name}"),
                Ok(Err(e)) => self.show_toast(&format!("Autosave failed: {e}")),
                Err(_) => self.show_toast("Autosave failed"),
            }
        }
        if self.scripted || self.speed == 0 || !self.in_game || self.free.as_ref().is_none_or(|g| g.credit.collapsed.is_some()) {
            return;
        }
        self.autosave_t += dt;
        if self.autosave_t < AUTOSAVE_SECS || self.autosave_job.is_some() {
            return;
        }
        self.autosave_t = 0.0;
        self.autosave_now();
    }

    fn autosave_now(&mut self) {
        if self.autosave_job.is_some() {
            return;
        }
        let Some(g) = self.free.as_ref() else { return };
        let slot = saves::next_autosave();
        let (meta, json) = g.save_parts();
        let date = meta.date.clone();
        self.saved_month = Some(g.week);
        self.autosave_job = Some(std::thread::spawn(move || {
            saves::write_bytes(slot, &era_world::save::pack(&meta, &json))?;
            Ok(format!("{date} to {}", slot.name()))
        }));
    }

    /// `--saves-run`: save, save again, refuse to save over another town
    /// without asking, autosave in turn, list, and load (asking first).
    pub(crate) fn saves_run_step(&mut self) {
        // Wait out an autosave being written.
        if self.autosave_job.is_some() {
            return;
        }
        let Some((f, ref mut fails)) = self.saves_run else { return };
        let f = f + 1;
        let mut fails = std::mem::take(fails);
        let mut check = |what: &str, ok: bool| {
            godot_print!("[saves-run] {what}: {}", if ok { "ok" } else { "FAILED" });
            if !ok {
                fails += 1;
            }
        };
        let tick = |me: &mut Self, n: u32| {
            if let Some(g) = me.free.as_mut() {
                for _ in 0..n {
                    g.week_tick();
                }
            }
        };
        let shot = |me: &Self, name: &str| {
            let Some(dir) = me.saves_shots.clone() else { return };
            if let Some(img) = me.base().get_viewport().and_then(|v| v.get_texture()).and_then(|t| t.get_image()) {
                let _ = std::fs::create_dir_all(&dir);
                img.save_png(dir.join(name).to_string_lossy().as_ref());
            }
        };
        let town = self.free.as_ref().map(|g| g.town_id).unwrap_or(0);
        match f {
            5 => {
                self.in_game = true;
                tick(self, 3);
                self.push_key(Key::F5);
            }
            8 => {
                let m = saves::slot_meta(Slot::Manual(1));
                check("F5 saved into slot 1", self.slot == Some(Slot::Manual(1)) && m.as_ref().is_some_and(|m| m.town == town && m.date == "Apr 1885"));
                tick(self, 2);
                self.push_key(Key::F5);
            }
            11 => {
                let m = saves::slot_meta(Slot::Manual(1));
                check("F5 again saved over its own slot", m.is_some_and(|m| m.date == "Jun 1885") && saves::slot_meta(Slot::Manual(2)).is_none());
                // Another town in slot 2.
                let mut other = Game::new(99);
                other.town_id = 77;
                for _ in 0..7 {
                    other.week_tick();
                }
                let _ = other.save_slot(Slot::Manual(2));
                self.slot_save(2);
            }
            14 => {
                check("saving over another town asks first", self.confirm == Some(Pending::SaveOver(Slot::Manual(2))));
                shot(self, "saves-over.png");
                self.push_key(Key::ESCAPE);
            }
            17 => {
                check("Esc keeps the other town", !self.confirm_open() && saves::slot_meta(Slot::Manual(2)).is_some_and(|m| m.town == 77));
                self.autosave_now();
            }
            20 => {
                self.autosave_now();
            }
            23 => {
                self.autosave_now();
            }
            26 => {
                let autos: Vec<bool> = (1..=3).map(|n| saves::slot_meta(Slot::Auto(n)).is_some_and(|m| m.town == town)).collect();
                check("autosaves fill their own three files", autos == [true, true, true] && saves::slot_meta(Slot::Manual(1)).is_some_and(|m| m.date == "Jun 1885"));
                tick(self, 1);
                self.push_key(Key::F9);
            }
            30 => {
                check("F9 opens the Saves window", self.saves_open());
                shot(self, "saves-window.png");
                self.slot_load(2);
            }
            33 => {
                check("loading over this town asks first", self.confirm == Some(Pending::Load(Slot::Manual(2))));
                shot(self, "saves-load.png");
                self.push_key(Key::ENTER);
            }
            37 => {
                let g = self.free.as_ref();
                check("Enter loads the other town, paused", g.is_some_and(|g| g.town_id == 77 && g.week == 7) && self.speed == 0 && !self.saves_open() && self.slot == Some(Slot::Manual(2)));
                self.push_key(Key::F9);
            }
            40 => {
                self.push_key(Key::ESCAPE);
            }
            43 => {
                check("Esc closes the Saves window", !self.saves_open() && !self.menu_open());
                godot_print!("[saves-run] {}", if fails == 0 { "all ok".to_string() } else { format!("{fails} FAILED") });
                self.base().get_tree().quit();
            }
            _ => {}
        }
        self.saves_run = Some((f, fails));
    }

    /// Build the Saves window and the confirm box (hidden).
    pub(crate) fn build_saves_ui(&mut self, root: &mut Gd<Control>) {
        let me = self.to_gd();
        let mut panel = PanelContainer::new_alloc();
        menu::centre(&mut panel);
        let mut col = VBoxContainer::new_alloc();
        let mut top = HBoxContainer::new_alloc();
        let mut title = label("Saves", 22);
        title.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
        top.add_child(&title);
        let mut close = Button::new_alloc();
        close.set_text("Close  (F9 / Esc)");
        close.set_focus_mode(godot::classes::control::FocusMode::NONE);
        close.connect("pressed", &Callable::from_object_method(&me, "close_saves"));
        top.add_child(&close);
        col.add_child(&top);
        col.add_child(&label("F5 saves this town to its slot.", 12));
        let rows = VBoxContainer::new_alloc();
        col.add_child(&rows);
        panel.add_child(&col);
        panel.set_visible(false);
        root.add_child(&panel);
        self.saves_panel = Some(panel);
        self.saves_rows = Some(rows);

        let mut confirm = PanelContainer::new_alloc();
        menu::centre(&mut confirm);
        let mut ccol = VBoxContainer::new_alloc();
        ccol.add_theme_constant_override("separation", 10);
        let mut l = label("", 17);
        l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
        l.set_custom_minimum_size(Vector2::new(480.0, 0.0));
        ccol.add_child(&l);
        let mut buttons = HBoxContainer::new_alloc();
        buttons.set_alignment(godot::classes::box_container::AlignmentMode::CENTER);
        let mut yes = Button::new_alloc();
        yes.set_custom_minimum_size(Vector2::new(200.0, 34.0));
        yes.set_focus_mode(godot::classes::control::FocusMode::NONE);
        yes.connect("pressed", &Callable::from_object_method(&me, "confirm_yes"));
        buttons.add_child(&yes);
        let mut no = Button::new_alloc();
        no.set_text("Cancel  (Esc)");
        no.set_custom_minimum_size(Vector2::new(160.0, 34.0));
        no.set_focus_mode(godot::classes::control::FocusMode::NONE);
        no.connect("pressed", &Callable::from_object_method(&me, "confirm_no"));
        buttons.add_child(&no);
        ccol.add_child(&buttons);
        confirm.add_child(&ccol);
        confirm.set_visible(false);
        root.add_child(&confirm);
        self.confirm_panel = Some(confirm);
        self.confirm_label = Some(l);
        self.confirm_yes_button = Some(yes);

        let mut over = PanelContainer::new_alloc();
        menu::centre(&mut over);
        let mut ocol = VBoxContainer::new_alloc();
        ocol.add_theme_constant_override("separation", 12);
        let mut t = label("The town is finished", 28);
        t.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        ocol.add_child(&t);
        let mut ol = label("", 16);
        ol.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
        ol.set_custom_minimum_size(Vector2::new(540.0, 0.0));
        ocol.add_child(&ol);
        let mut buttons = HBoxContainer::new_alloc();
        buttons.set_alignment(godot::classes::box_container::AlignmentMode::CENTER);
        buttons.add_theme_constant_override("separation", 8);
        for (text, call) in [("Load a save  (F9)", "gameover_load"), ("New valley  (Enter)", "gameover_new"), ("Look around  (Esc)", "gameover_close")] {
            let mut b = Button::new_alloc();
            b.set_text(text);
            b.set_custom_minimum_size(Vector2::new(170.0, 36.0));
            b.set_focus_mode(godot::classes::control::FocusMode::NONE);
            b.connect("pressed", &Callable::from_object_method(&me, call));
            buttons.add_child(&b);
        }
        ocol.add_child(&buttons);
        over.add_child(&ocol);
        over.set_visible(false);
        root.add_child(&over);
        self.gameover_panel = Some(over);
        self.gameover_label = Some(ol);
    }
}

#[godot_api(secondary)]
impl EraCity {
    /// F5 / the Save button.
    #[func]
    pub fn save_game(&mut self) {
        self.quick_save();
    }

    /// F9 / the Saves button: the Saves window.
    #[func]
    pub fn load_game(&mut self) {
        let on = !self.saves_open();
        self.show_saves(on);
        self.synth.play(sound::Sfx::Click);
    }

    #[func]
    pub fn close_saves(&mut self) {
        self.show_saves(false);
        if !self.in_game {
            self.show_menu(false);
        }
    }

    #[func]
    pub fn slot_save(&mut self, code: i32) {
        let Some(slot) = Slot::from_code(code) else { return };
        let town = self.free.as_ref().map(|g| g.town_id).unwrap_or(0);
        let other = saves::slot_meta(slot).is_some_and(|m| m.town != town || m.town == 0);
        if other {
            self.ask(Pending::SaveOver(slot))
        } else {
            self.save_into(slot)
        }
    }

    #[func]
    pub fn slot_load(&mut self, code: i32) {
        let Some(slot) = Slot::from_code(code) else { return };
        if self.town_at_stake() {
            self.ask(Pending::Load(slot));
        } else {
            self.load_from(slot);
        }
    }

    /// The game over card's buttons.
    #[func]
    pub fn gameover_load(&mut self) {
        if let Some(p) = self.gameover_panel.as_mut() {
            p.set_visible(false);
        }
        self.show_saves(true);
    }

    #[func]
    pub fn gameover_new(&mut self) {
        if let Some(p) = self.gameover_panel.as_mut() {
            p.set_visible(false);
        }
        let seed = self.free.as_ref().map(|g| g.map.seed as i64 + 1).unwrap_or(1);
        self.new_game(seed);
    }

    #[func]
    pub fn gameover_close(&mut self) {
        if let Some(p) = self.gameover_panel.as_mut() {
            p.set_visible(false);
        }
    }

    #[func]
    pub fn confirm_yes(&mut self) {
        let Some(what) = self.confirm.take() else { return };
        if let Some(p) = self.confirm_panel.as_mut() {
            p.set_visible(false);
        }
        match what {
            Pending::Load(s) => self.load_from(s),
            Pending::SaveOver(s) => self.save_into(s),
            Pending::NewGame(seed) => self.start_game(seed),
        }
    }

    #[func]
    pub fn confirm_no(&mut self) {
        let what = self.confirm.take();
        if let Some(p) = self.confirm_panel.as_mut() {
            p.set_visible(false);
        }
        if let Some(Pending::NewGame(_)) = what {
            self.tut.pending = false;
            self.show_menu(self.in_game);
        }
    }
}

/// A town number for a new game, or for a loaded one from before town
/// numbers.
pub(crate) fn fresh_town_id(salt: u64) -> u64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
    (t ^ salt.wrapping_mul(0x9e37_79b9_7f4a_7c15)) | 1
}

/// 12,345.
pub(crate) fn thousands(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (k, c) in s.chars().enumerate() {
        if k > 0 && (s.len() - k) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn money_text(v: f64) -> String {
    let a = v.abs();
    let s = if a >= 1e6 { format!("${:.1}M", a / 1e6) } else if a >= 1e4 { format!("${:.0}k", a / 1e3) } else { format!("${a:.0}") };
    if v < 0.0 { format!("−{s}") } else { s }
}

/// What the game over card says: why, and how the town did.
fn game_over_text(g: &Game, why: &str) -> String {
    use era_world::records::dollars;
    // People, with thousands marked: "2,871".
    let people = |n: u32| dollars(n as f64).trim_start_matches('$').to_string();
    let founded = g.credit.founded.unwrap_or(0);
    let start = 1885 + (founded / 12) as i32;
    let years = g.year() - start;
    let peak = g.history.records.iter().max_by_key(|r| r.pop);
    let mut t = format!("{why}\n\n{} lasted {years} year{}, {start} to {}.", g.town_name(), if years == 1 { "" } else { "s" }, g.year());
    match peak.filter(|r| r.pop > g.population()) {
        Some(r) => t += &format!(" At its height, in {}, it was home to {} people; at the end, {}.", 1885 + (r.week / era_world::calendar::WEEKS) as i32, people(r.pop), people(g.population())),
        None => t += &format!(" At the end it was home to {} people.", people(g.population())),
    }
    let (debt, over) = (g.debt(), -g.money);
    match (debt >= 0.5, over >= 0.5) {
        (true, true) => t += &format!(" It owed {} on bonds and was {} overdrawn.", dollars(debt), dollars(over)),
        (true, false) => t += &format!(" It owed {} on bonds.", dollars(debt)),
        (false, true) => t += &format!(" It was {} overdrawn.", dollars(over)),
        (false, false) => {}
    }
    t += "\n\nLoad a save to go back to before it went wrong, start a new valley, or look around the town as it was left.";
    t
}
