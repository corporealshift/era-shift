//! The main menu (at start, and Esc in play), the controls sheet (F2) and
//! the confirm box for starting over. The tutorial is in `tutorial.rs`.

use super::*;
use godot::classes::{CheckButton, HSlider, LineEdit};

/// The controls sheet (F2).
const HELP: &str = "\
CAMERA                                       TOOLS (1–7 open submenus; press again to cycle)
W A S D / Arrows: pan (Shift: faster)        1 Roads     Lane..Expressway, Widen, Pave, Parking
Q / E  or  , / .: rotate view                2 Zones     Homes, Shops, Mills, Farms, Unzone (U)
Right drag: orbit   Middle drag: pan         3 Transit   Rail, Loop, Shed, Depot, Tram, Bus, Port, Air
Mouse wheel / PgUp / PgDn: zoom              4 Utilities Power, Water, Sewage, Sewer Pipe, Levee
Home: reset camera   Minimap: click/drag     5 Services  Police, Fire, School, Hospital, Park, Trade
                                             6 Landmarks Civic landmarks & historic districts
QUICK ACTIONS                                7 Land      Buy land & level terrain
I: Inspect (default neutral cursor)
X: Bulldoze (town land only)                 TOOL OPTIONS
Right-click (tap): cancel / put tool down    R: Raised deck (roads/rail) or next Size / Plant / Parking
Esc: step back / close / main menu           V: Bridge style · T: Tunnel · G: Deep plots · M: Meters
Ctrl+Z: Undo last build (up to 6 months)     Shift-click: bend road, paint street side, park both sides

TIME, MONEY & OVERLAYS                       SYSTEM & DISPLAY
Space: pause / resume   [ 1x   ] 3x  (-/+)   F1: Reports   B: Budget   Tab: Alerts   H: Hide HUD
O / Shift+O: cycle overlays (Alt+key picks)  F5: Save   F9: Saves   F2: Controls   F12: Photo
F6 / F7: tax down / up                       F8: Sound   Shift+F8: Music
F3 / F4: department budgets down / up        Shift+N: Day & night   Shift+V: Weather
F10 / F11: issue / repay bond                Enter / Backspace / G: accept / decline / view offer";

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
        let cont = big("Continue (the latest save)", "menu_continue");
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
        col.add_child(&big("Saves…  (F9)", "menu_saves"));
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
        let mut al = label("  Ambience", 14);
        al.set_custom_minimum_size(Vector2::new(150.0, 0.0));
        al.set_vertical_alignment(godot::global::VerticalAlignment::CENTER);
        let mut av = HSlider::new_alloc();
        av.set_min(0.0);
        av.set_max(1.0);
        av.set_step(0.05);
        av.set_value_no_signal(st.amb_volume as f64);
        av.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
        av.set_v_size_flags(godot::classes::control::SizeFlags::SHRINK_CENTER);
        av.set_focus_mode(godot::classes::control::FocusMode::NONE);
        av.connect("value_changed", &Callable::from_object_method(&me, "menu_amb_volume"));
        grid.add_child(&al);
        grid.add_child(&av);
        col.add_child(&grid);
        self.sound_widgets = Some((sc, sv, mc, mv));
        self.amb_widget = Some(av);
        // Graphics quality toggles.
        let mut gfx = HBoxContainer::new_alloc();
        gfx.add_theme_constant_override("separation", 6);
        let gbtn = |text: &str, on: bool, method: &str| {
            let mut b = CheckButton::new_alloc();
            b.set_text(text);
            b.set_pressed_no_signal(on);
            b.set_focus_mode(godot::classes::control::FocusMode::NONE);
            b.connect("toggled", &Callable::from_object_method(&me, method));
            b
        };
        let b_ssr = gbtn("Reflections", st.ssr, "menu_ssr");
        let b_ssil = gbtn("Bounce light", st.ssil, "menu_ssil");
        let b_shad = gbtn("High shadows", st.high_shadows, "menu_high_shadows");
        gfx.add_child(&b_ssr);
        gfx.add_child(&b_ssil);
        gfx.add_child(&b_shad);
        col.add_child(&gfx);
        self.gfx_widgets = Some((b_ssr, b_ssil, b_shad));
        // World atmosphere toggles (day/night & weather).
        let mut world_row = HBoxContainer::new_alloc();
        world_row.add_theme_constant_override("separation", 6);
        let b_day = gbtn("Day & night (Shift+N)", self.day_cycle, "menu_day_cycle");
        let b_weather = gbtn("Weather (Shift+V)", st.weather, "menu_weather");
        world_row.add_child(&b_day);
        world_row.add_child(&b_weather);
        col.add_child(&world_row);
        self.world_widgets = Some((b_day, b_weather));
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
        let saved = era_world::saves::newest().is_some();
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
        if let Some(av) = self.amb_widget.as_mut() {
            av.set_value_no_signal(st.amb_volume as f64);
        }
        if let Some((b_ssr, b_ssil, b_shad)) = self.gfx_widgets.as_mut() {
            b_ssr.set_pressed_no_signal(st.ssr);
            b_ssil.set_pressed_no_signal(st.ssil);
            b_shad.set_pressed_no_signal(st.high_shadows);
        }
    }

    pub(crate) fn sync_world_widgets(&mut self) {
        let day = self.day_cycle;
        let weather = self.settings.weather;
        if let Some((b_day, b_weather)) = self.world_widgets.as_mut() {
            b_day.set_pressed_no_signal(day);
            b_weather.set_pressed_no_signal(weather);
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
        if self.town_at_stake() {
            self.ask(saves_ui::Pending::NewGame(seed));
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
        let Some(newest) = era_world::saves::newest() else { return };
        self.hide_menu();
        self.load_from(newest.slot);
    }

    #[func]
    pub fn menu_saves(&mut self) {
        self.hide_menu();
        self.show_saves(true);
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
    pub fn menu_amb_volume(&mut self, v: f64) {
        self.settings.amb_volume = v as f32;
        self.settings.save();
        self.sync_sound_widgets();
    }

    #[func]
    pub fn menu_ssr(&mut self, on: bool) {
        self.settings.ssr = on;
        self.settings.save();
        self.apply_graphics_settings();
    }

    #[func]
    pub fn menu_ssil(&mut self, on: bool) {
        self.settings.ssil = on;
        self.settings.save();
        self.apply_graphics_settings();
    }

    #[func]
    pub fn menu_high_shadows(&mut self, on: bool) {
        self.settings.high_shadows = on;
        self.settings.save();
        self.apply_graphics_settings();
    }

    #[func]
    pub fn menu_day_cycle(&mut self, on: bool) {
        self.day_cycle = on;
        if !on {
            self.tod = 12.0;
        }
    }

    #[func]
    pub fn menu_weather(&mut self, on: bool) {
        self.settings.weather = on;
        self.settings.save();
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
