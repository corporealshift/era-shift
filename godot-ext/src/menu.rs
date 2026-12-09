//! The main menu (at start, and Esc in play), the controls sheet (F2) and
//! the confirm box for starting over. The tutorial is in `tutorial.rs`.

use super::*;
use godot::classes::{CheckButton, HSlider, LineEdit};

/// The controls sheet (F2).
const HELP: &str = "\
BUILD (drag; shift: bend)                    VIEW
1 Lane  2 Street  3 Avenue  4 Boulevard      Right drag: orbit    Middle drag / arrows: pan
5 Expressway  6 Railway   R raised           Wheel: zoom    Home: reset
                                             H: the HUD    Minimap: click to look there
ZONE (click a plot; drag to paint;           O / Shift+O: next / last overlay
  shift-click: a whole side of the street)
7 Homes  8 Shops  9 Mills  0 Farms           TIME AND MONEY
U Unzone  P Parking (motor age)              Space: pause    [ 1x    ] 3x
                                             F6 / F7: tax down / up
SERVICES                                     F3 / F4: the services' budget
B: the next service; click beside a road     F10 / F11: sell / repay a bond
(again on one: bring it up to date)          F1: reports    F8: sound  Shift F8: music
                                             F5: save    F9: load    F12: photo
LINES AND LAND                               Enter / Backspace: accept / decline an offer
T Streetcar  Y Sewer  L Levee
K Buy land (a whole square)  J Pave a street
X Bulldoze (the town's own land only)        Shift+K: day and night (or always day)
                                             Esc: menu    F2: this sheet";

impl EraCity {
    pub(crate) fn build_menu_ui(&mut self, root: &mut Gd<Control>) {
        let me = self.to_gd();
        let mut panel = PanelContainer::new_alloc();
        centre(&mut panel);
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
        let cont = big("Continue the saved town", "menu_continue");
        col.add_child(&cont);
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
        col.add_child(&big("Tutorial: your first town", "menu_tutorial"));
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
        centre(&mut help);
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

        // "Start over?" box.
        let mut confirm = PanelContainer::new_alloc();
        centre(&mut confirm);
        let mut ccol = VBoxContainer::new_alloc();
        ccol.add_theme_constant_override("separation", 10);
        let mut msg = label("", 17);
        msg.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
        msg.set_custom_minimum_size(Vector2::new(420.0, 0.0));
        ccol.add_child(&msg);
        let mut crow = HBoxContainer::new_alloc();
        for (text, method) in [("Start the new town", "confirm_yes"), ("Keep playing", "confirm_no")] {
            let mut b = Button::new_alloc();
            b.set_text(text);
            b.set_focus_mode(godot::classes::control::FocusMode::NONE);
            b.connect("pressed", &Callable::from_object_method(&me, method));
            crow.add_child(&b);
        }
        ccol.add_child(&crow);
        confirm.add_child(&ccol);
        confirm.set_visible(false);
        root.add_child(&confirm);
        self.confirm_panel = Some(confirm);
        self.confirm_label = Some(msg);
    }

    pub(crate) fn menu_open(&self) -> bool {
        self.menu_panel.as_ref().is_some_and(|p| p.is_visible())
    }

    pub(crate) fn help_open(&self) -> bool {
        self.help_panel.as_ref().is_some_and(|p| p.is_visible())
    }

    pub(crate) fn confirm_open(&self) -> bool {
        self.confirm_panel.as_ref().is_some_and(|p| p.is_visible())
    }

    /// Show the main menu. `playing`: opened from a game in progress (Esc),
    /// so it offers Resume and pauses; at start it offers Continue.
    pub(crate) fn show_menu(&mut self, playing: bool) {
        if playing {
            self.menu_speed = self.speed;
            self.set_speed(0);
        }
        self.in_game = playing;
        let saved = free_ui::free_save_path().exists();
        if let Some(b) = self.menu_resume_button.as_mut() {
            b.set_visible(playing);
        }
        if let Some(b) = self.menu_continue_button.as_mut() {
            b.set_visible(!playing && saved);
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

    /// Start a new valley from the menu, asking first if a town in play
    /// would be lost.
    pub(crate) fn start_from_menu(&mut self, seed: i64) {
        self.hide_menu();
        if self.in_game && self.free.as_ref().is_some_and(|g| g.population() > 0) {
            self.confirm_seed = Some(seed);
            if let Some(l) = self.confirm_label.as_mut() {
                l.set_text("Start a new town? The one in play is lost unless it was saved (F5).");
            }
            if let Some(p) = self.confirm_panel.as_mut() {
                p.set_visible(true);
                p.reset_size();
            }
        } else {
            self.start_game(seed);
        }
    }

    pub(crate) fn start_game(&mut self, seed: i64) {
        self.new_game(seed);
        self.in_game = true;
        if std::mem::take(&mut self.tut.pending) {
            self.begin_tutorial(0);
        } else {
            self.end_tutorial();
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
        self.hide_menu();
        self.end_tutorial();
        self.free_load();
        self.in_game = true;
    }

    #[func]
    pub fn menu_new(&mut self) {
        let typed = self.menu_seed.as_ref().map(|s| s.get_text().to_string()).unwrap_or_default();
        let seed = typed.trim().parse::<i64>().ok().unwrap_or_else(|| {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64 % 1_000_000).unwrap_or(1885)
        });
        self.start_from_menu(seed);
    }

    #[func]
    pub fn confirm_yes(&mut self) {
        if let Some(p) = self.confirm_panel.as_mut() {
            p.set_visible(false);
        }
        if let Some(seed) = self.confirm_seed.take() {
            self.start_game(seed);
        }
    }

    #[func]
    pub fn confirm_no(&mut self) {
        if let Some(p) = self.confirm_panel.as_mut() {
            p.set_visible(false);
        }
        self.confirm_seed = None;
        self.tut.pending = false;
        self.show_menu(self.in_game);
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
}

/// Centre a panel on the screen.
pub(crate) fn centre(p: &mut Gd<PanelContainer>) {
    p.set_anchors_preset(LayoutPreset::CENTER);
    p.set_h_grow_direction(GrowDirection::BOTH);
    p.set_v_grow_direction(GrowDirection::BOTH);
}

/// A monospaced system font for the controls sheet, if there is one.
fn mono_font() -> Option<Gd<godot::classes::Font>> {
    let mut f = godot::classes::SystemFont::new_gd();
    f.set_font_names(&PackedStringArray::from(&[GString::from("DejaVu Sans Mono"), GString::from("Liberation Mono"), GString::from("monospace")]));
    Some(f.upcast())
}
