//! Saving and loading: five slots, three rotating autosaves, the Saves
//! window (F9) and the confirm box that stands before anything that would
//! throw a town away (loading over it, saving over another town, starting
//! afresh).

use super::*;
use era_sim::saves::{self, Slot};

/// Seconds of unpaused play between autosaves.
pub const AUTOSAVE_SECS: f32 = 300.0;
const ROW_W: f32 = 430.0;

/// What the confirm box will do if the player says yes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pending {
    Load(Slot),
    SaveOver(Slot),
    NewGame { seed: i64, demo: bool },
}

impl EraCity {
    /// The slot F5 writes to: the one this town was last saved to or
    /// loaded from, else a slot already holding this town, else the first
    /// empty one. None when every slot holds some other town.
    fn quick_slot(&self) -> Option<Slot> {
        if self.slot.is_some() {
            return self.slot;
        }
        let list = saves::list_saves();
        let held = |s: Slot| list.iter().find(|i| i.slot == s);
        let manual = (1..=saves::SLOTS).map(Slot::Manual);
        manual.clone().find(|&s| self.world.town_id != 0 && held(s).is_some_and(|i| i.meta.town == self.world.town_id)).or_else(|| manual.clone().find(|&s| held(s).is_none()))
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
        match self.world.save_slot(slot) {
            Ok(msg) => {
                self.slot = Some(slot);
                self.saved_month = Some(self.world.month);
                self.synth.play(sound::Sfx::Click);
                self.show_toast(&format!("{msg}. F9 lists your saves."));
            }
            Err(e) => self.show_toast(&e),
        }
        if self.saves_open() {
            self.open_saves(false);
        }
    }

    /// Put a loaded town in play.
    pub(crate) fn adopt(&mut self, w: World, slot: Slot) {
        self.world = w;
        if self.world.town_id == 0 {
            // A save from before slots: give the town its own number now.
            self.world.town_id = fresh_town_id(self.world.month as i64);
        }
        self.scene = SceneState::new();
        self.traffic = Traffic::new(self.world.month as u64 ^ 0x5eed);
        self.terrain_key = None;
        self.reached_1930 = self.world.year() >= 1930;
        self.alarm_seen = self.world.alarm_said;
        self.era_card_t = None;
        self.apply_theme(ui_era(&self.world));
        self.set_speed(0);
        self.slot = matches!(slot, Slot::Manual(_)).then_some(slot);
        self.saved_month = Some(self.world.month);
        self.autosave_t = 0.0;
        self.show_saves(false);
        self.show_toast(&format!("Loaded {} from {}. Paused.", self.world.date_string(), slot.name()));
    }

    fn load_from(&mut self, slot: Slot) {
        match World::load_slot(slot) {
            Ok(w) => self.adopt(w, slot),
            Err(e) => self.show_toast(&e),
        }
    }

    /// How much of this town a load or a new game would lose.
    fn unsaved_text(&self) -> String {
        match self.saved_month {
            Some(m) if m == self.world.month => "Your town is saved as it stands.".into(),
            Some(m) => {
                let months = self.world.month.saturating_sub(m);
                format!("Your town ({}) was last saved {} months ago; those months will be lost.", self.world.date_string(), months)
            }
            None => format!("Your town ({}) has never been saved and will be lost.", self.world.date_string()),
        }
    }

    pub(crate) fn ask(&mut self, what: Pending) {
        let text = match what {
            Pending::Load(s) => {
                let m = saves::read_meta(s);
                let desc = m.map(|m| format!("{} ({}, {} people)", s.name(), m.date, thousands(m.population))).unwrap_or_else(|| s.name());
                format!("Load {desc}?\n{}", self.unsaved_text())
            }
            Pending::SaveOver(s) => {
                let m = saves::read_meta(s);
                let desc = m.map(|m| format!("{} ({}, {} people)", s.name(), m.date, thousands(m.population))).unwrap_or_else(|| s.name());
                format!("Save over {desc}?\nThe town in it now is a different one, and it will be gone.")
            }
            Pending::NewGame { demo, .. } => {
                format!("Start {}?\n{}", if demo { "the demo town" } else { "a new town in a new valley" }, self.unsaved_text())
            }
        };
        let yes = match what {
            Pending::Load(_) => "Load  (Enter)",
            Pending::SaveOver(_) => "Save over it  (Enter)",
            Pending::NewGame { .. } => "Start  (Enter)",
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
        let town = self.world.town_id;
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
        for slot in saves::Slot::all() {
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
                    let here = if Some(slot) == current { "  ◀ this town" } else if town != 0 && i.meta.town == town { "  (this town)" } else { "" };
                    format!(
                        "{}:  {} · {} people · {}\n      saved {}{here}",
                        slot.name(),
                        i.meta.date,
                        thousands(i.meta.population),
                        money_text(i.meta.money),
                        saves::age_text(i.meta.saved_at)
                    )
                }
                None => format!("{}:  empty", slot.name()),
            };
            let mut l = label(&text, 14);
            l.set_custom_minimum_size(Vector2::new(ROW_W, 0.0));
            row.add_child(&l);
            if let Slot::Manual(_) = slot {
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

    /// Unpaused play counts towards the next autosave; the town is written
    /// on a worker thread so play doesn't stall for the compression.
    pub(crate) fn autosave_step(&mut self, dt: f32) {
        // The free world saves to a file of its own, never these slots.
        if self.free.is_some() {
            self.free_autosave_step(dt);
            return;
        }
        if let Some(job) = self.autosave_job.take_if(|j| j.is_finished()) {
            match job.join() {
                Ok(Ok(name)) => godot_print!("[autosave] {name}"),
                Ok(Err(e)) => self.show_toast(&format!("Autosave failed: {e}")),
                Err(_) => self.show_toast("Autosave failed"),
            }
        }
        if self.scripted || self.speed == 0 || self.world.collapsed.is_some() {
            return;
        }
        self.autosave_t += dt;
        if self.autosave_t < AUTOSAVE_SECS || self.autosave_job.is_some() {
            return;
        }
        self.autosave_t = 0.0;
        self.autosave_now();
    }

    pub(crate) fn autosave_now(&mut self) {
        let slot = World::next_autosave();
        let (meta, json) = self.world.save_parts();
        let date = self.world.date_string();
        self.autosave_job = Some(std::thread::spawn(move || {
            saves::write_bytes(slot, &saves::pack(&meta, &json))?;
            Ok(format!("{date} to {}", slot.name()))
        }));
        self.saved_month = Some(self.world.month);
    }

    /// Build the Saves window and the confirm box (hidden).
    pub(crate) fn build_saves_ui(&mut self, root: &mut Gd<Control>) {
        let me = self.to_gd();
        let mut panel = PanelContainer::new_alloc();
        centre(&mut panel);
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
        centre(&mut confirm);
        let mut ccol = VBoxContainer::new_alloc();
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
    }
}

#[godot_api(secondary)]
impl EraCity {
    /// F5 / the Save button.
    #[func]
    pub fn save_game(&mut self) {
        self.quick_save();
    }

    /// F9 / the Load button: the Saves window.
    #[func]
    pub fn load_game(&mut self) {
        let on = !self.saves_open();
        self.show_saves(on);
        self.synth.play(sound::Sfx::Click);
    }

    #[func]
    pub fn close_saves(&mut self) {
        self.show_saves(false);
    }

    #[func]
    pub fn slot_save(&mut self, code: i32) {
        let Some(slot) = Slot::from_code(code) else { return };
        let held = saves::read_meta(slot);
        let other = held.is_some_and(|m| m.town != self.world.town_id || m.town == 0);
        if other { self.ask(Pending::SaveOver(slot)) } else { self.save_into(slot) }
    }

    #[func]
    pub fn slot_load(&mut self, code: i32) {
        if let Some(slot) = Slot::from_code(code) {
            self.ask(Pending::Load(slot));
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
            Pending::NewGame { seed, demo } => self.start_game(seed, demo),
        }
    }

    #[func]
    pub fn confirm_no(&mut self) {
        self.confirm = None;
        if let Some(p) = self.confirm_panel.as_mut() {
            p.set_visible(false);
        }
    }
}

/// Anchor a panel at the middle of the screen, growing both ways.
pub(crate) fn centre(p: &mut Gd<PanelContainer>) {
    p.set_anchors_preset(LayoutPreset::CENTER);
    p.set_h_grow_direction(GrowDirection::BOTH);
    p.set_v_grow_direction(GrowDirection::BOTH);
}

/// A town number for a new game.
pub(crate) fn fresh_town_id(salt: i64) -> u64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
    (t ^ (salt as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)) | 1
}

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
