//! The main menu (at start, and Esc in play), the controls sheet (F2) and
//! the confirm box for starting over. The tutorial is in `tutorial.rs`.

use super::*;
use godot::classes::{CheckButton, HSlider, Image, ImageTexture, LineEdit, OptionButton, TextureRect};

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
        let new = big("New town…", "menu_new");
        col.add_child(&new);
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

        // New Town Setup modal: landform kind picker, terrain/water/woods sliders,
        // seed + reroll, and live top-down hillshaded region preview.
        let mut nt = PanelContainer::new_alloc();
        centre(&mut nt);
        let mut nt_root = VBoxContainer::new_alloc();
        nt_root.add_theme_constant_override("separation", 10);
        let mut nt_title = label("New town — shape your region", 24);
        nt_title.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        nt_root.add_child(&nt_title);

        let mut body = HBoxContainer::new_alloc();
        body.add_theme_constant_override("separation", 18);

        // Left column: controls.
        let mut left = VBoxContainer::new_alloc();
        left.add_theme_constant_override("separation", 8);
        left.set_custom_minimum_size(Vector2::new(290.0, 0.0));

        left.add_child(&label("Landform", 14));
        let mut kind_dd = OptionButton::new_alloc();
        kind_dd.set_focus_mode(godot::classes::control::FocusMode::NONE);
        kind_dd.set_custom_minimum_size(Vector2::new(290.0, 34.0));
        kind_dd.add_item("Random (from seed)");
        for k in era_world::ValleyKind::ALL {
            kind_dd.add_item(k.name());
        }
        kind_dd.select(0);
        kind_dd.connect("item_selected", &Callable::from_object_method(&me, "newtown_kind_changed"));
        left.add_child(&kind_dd);

        let mut make_slider = |name: &str, init_val: &str, method: &str| {
            let mut hdr = HBoxContainer::new_alloc();
            let mut ln = label(name, 14);
            ln.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
            let lv = label(init_val, 13);
            hdr.add_child(&ln);
            hdr.add_child(&lv);
            left.add_child(&hdr);
            let mut sl = HSlider::new_alloc();
            sl.set_min(0.0);
            sl.set_max(1.0);
            sl.set_step(0.05);
            sl.set_value_no_signal(0.5);
            sl.set_focus_mode(godot::classes::control::FocusMode::NONE);
            sl.connect("value_changed", &Callable::from_object_method(&me, method));
            left.add_child(&sl);
            (sl, lv)
        };
        let (sl_t, lb_t) = make_slider("Terrain", "Balanced", "newtown_terrain_changed");
        let (sl_w, lb_w) = make_slider("Water", "Balanced", "newtown_water_changed");
        let (sl_f, lb_f) = make_slider("Woods", "Balanced", "newtown_woods_changed");

        left.add_child(&label("Region seed", 14));
        let mut seed_row = HBoxContainer::new_alloc();
        seed_row.add_theme_constant_override("separation", 6);
        let mut seed_edit = LineEdit::new_alloc();
        seed_edit.set_placeholder("seed number");
        seed_edit.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
        seed_edit.set_custom_minimum_size(Vector2::new(150.0, 34.0));
        seed_edit.set_tooltip_text("Same seed + settings always generate the same region.");
        seed_edit.connect("text_changed", &Callable::from_object_method(&me, "newtown_seed_changed"));
        seed_edit.connect("text_submitted", &Callable::from_object_method(&me, "newtown_seed_submitted"));
        seed_row.add_child(&seed_edit);
        let mut reroll = Button::new_alloc();
        reroll.set_text("Reroll");
        reroll.set_focus_mode(godot::classes::control::FocusMode::NONE);
        reroll.set_custom_minimum_size(Vector2::new(84.0, 34.0));
        reroll.connect("pressed", &Callable::from_object_method(&me, "newtown_reroll"));
        seed_row.add_child(&reroll);
        left.add_child(&seed_row);

        let mut act_row = HBoxContainer::new_alloc();
        act_row.add_theme_constant_override("separation", 8);
        let mut start_btn = Button::new_alloc();
        start_btn.set_text("Start town");
        start_btn.add_theme_font_size_override("font_size", 17);
        start_btn.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
        start_btn.set_custom_minimum_size(Vector2::new(0.0, 40.0));
        start_btn.set_focus_mode(godot::classes::control::FocusMode::NONE);
        start_btn.connect("pressed", &Callable::from_object_method(&me, "newtown_start"));
        act_row.add_child(&start_btn);
        let mut back_btn = Button::new_alloc();
        back_btn.set_text("Back");
        back_btn.add_theme_font_size_override("font_size", 16);
        back_btn.set_custom_minimum_size(Vector2::new(92.0, 40.0));
        back_btn.set_focus_mode(godot::classes::control::FocusMode::NONE);
        back_btn.connect("pressed", &Callable::from_object_method(&me, "newtown_back"));
        act_row.add_child(&back_btn);
        left.add_child(&act_row);
        body.add_child(&left);

        // Right column: live 256×256 top-down region preview + caption.
        let mut right = VBoxContainer::new_alloc();
        right.add_theme_constant_override("separation", 6);
        right.set_custom_minimum_size(Vector2::new(264.0, 0.0));
        let mut preview_rect = TextureRect::new_alloc();
        preview_rect.set_custom_minimum_size(Vector2::new(256.0, 256.0));
        preview_rect.set_expand_mode(godot::classes::texture_rect::ExpandMode::IGNORE_SIZE);
        preview_rect.set_stretch_mode(godot::classes::texture_rect::StretchMode::KEEP_ASPECT_CENTERED);
        right.add_child(&preview_rect);
        let mut cap = label("", 13);
        cap.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        cap.set_custom_minimum_size(Vector2::new(256.0, 44.0));
        right.add_child(&cap);
        body.add_child(&right);

        nt_root.add_child(&body);
        nt.add_child(&nt_root);
        nt.set_visible(false);
        root.add_child(&nt);

        self.menu_seed = Some(seed_edit);
        self.newtown_panel = Some(nt);
        self.newtown_kind = Some(kind_dd);
        self.newtown_sliders = Some((sl_t, sl_w, sl_f));
        self.newtown_labels = Some((lb_t, lb_w, lb_f));
        self.newtown_preview = Some(preview_rect);
        self.newtown_caption = Some(cap);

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

    pub(crate) fn newtown_open(&self) -> bool {
        self.newtown_panel.as_ref().is_some_and(|p| p.is_visible())
    }

    pub(crate) fn help_open(&self) -> bool {
        self.help_panel.as_ref().is_some_and(|p| p.is_visible())
    }

    /// Open the New Town setup screen with explicit seed & options, refreshing the live preview.
    pub(crate) fn open_new_town_with(&mut self, seed: i64, opts: era_world::mapgen::MapGenOptions) {
        self.hide_menu();
        self.newtown_seed_val = seed;
        self.newtown_opts = opts;
        if let Some(dd) = self.newtown_kind.as_mut() {
            let idx = opts
                .kind
                .and_then(|k| era_world::ValleyKind::ALL.iter().position(|&v| v == k).map(|i| i as i32 + 1))
                .unwrap_or(0);
            dd.select(idx);
        }
        if let Some((st, sw, sf)) = self.newtown_sliders.as_mut() {
            st.set_value_no_signal(opts.terrain as f64);
            sw.set_value_no_signal(opts.water as f64);
            sf.set_value_no_signal(opts.woods as f64);
        }
        if let Some(ed) = self.menu_seed.as_mut() {
            ed.set_text(&seed.to_string());
        }
        self.refresh_newtown_preview();
        if let Some(p) = self.newtown_panel.as_mut() {
            p.set_visible(true);
            p.reset_size();
        }
    }

    fn hide_newtown(&mut self) {
        if let Some(p) = self.newtown_panel.as_mut() {
            p.set_visible(false);
        }
    }

    /// Re-render the live top-down hillshaded region preview (~5–10ms) and update slider labels.
    fn refresh_newtown_preview(&mut self) {
        let opts = self.newtown_opts;
        let seed = self.newtown_seed_val;
        if let Some((lt, lw, lf)) = self.newtown_labels.as_mut() {
            lt.set_text(slider_word(opts.terrain, ["Flatlands", "Gentle", "Balanced", "Hilly", "Mountainous"]));
            lw.set_text(slider_word(opts.water, ["Dry", "Light", "Balanced", "Abundant", "Flooded"]));
            lf.set_text(slider_word(opts.woods, ["Open", "Scattered", "Balanced", "Wooded", "Dense"]));
        }
        const PX: usize = 128;
        let (rgba, info) = era_world::mapgen::preview_rgba(seed as u64, opts, PX);
        let packed = PackedByteArray::from(rgba.as_slice());
        if let Some(img) = Image::create_from_data(PX as i32, PX as i32, false, godot::classes::image::Format::RGBA8, &packed)
            && let Some(tex) = ImageTexture::create_from_image(&img)
            && let Some(rect) = self.newtown_preview.as_mut()
        {
            rect.set_texture(&tex);
        }
        if let Some(cap) = self.newtown_caption.as_mut() {
            let relief = if info.max_height < 2.8 {
                "Flatlands"
            } else if info.max_height < 6.0 {
                "Rolling hills"
            } else if info.max_height < 10.5 {
                "High ridges"
            } else {
                "Alpine peaks"
            };
            let shore = if info.islands > 0 {
                format!("Sea + {} islands", info.islands)
            } else if info.has_sea {
                "Coastal sea".to_string()
            } else {
                "Inland".to_string()
            };
            cap.set_text(&format!(
                "{} · {} (peak {:.0}m)\n{} · {} river reaches, {} lakes · Gold = start",
                info.kind.name(),
                relief,
                info.max_height * 16.0,
                shore,
                info.rivers,
                info.lakes
            ));
        }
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
        self.start_from_menu_with(seed, era_world::mapgen::MapGenOptions::default());
    }

    pub(crate) fn start_from_menu_with(&mut self, seed: i64, opts: era_world::mapgen::MapGenOptions) {
        self.hide_menu();
        self.hide_newtown();
        if self.town_at_stake() {
            self.ask(saves_ui::Pending::NewGame(seed, opts));
        } else {
            self.start_game_with(seed, opts);
        }
    }

    pub(crate) fn start_game(&mut self, seed: i64) {
        self.start_game_with(seed, era_world::mapgen::MapGenOptions::default());
    }

    pub(crate) fn start_game_with(&mut self, seed: i64, opts: era_world::mapgen::MapGenOptions) {
        self.new_game_with(seed, opts);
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
        let fresh = random_seed(self.newtown_seed_val);
        self.open_new_town_with(fresh, self.newtown_opts);
    }

    #[func]
    pub fn newtown_kind_changed(&mut self, idx: i64) {
        self.newtown_opts.kind = if idx <= 0 {
            None
        } else {
            era_world::ValleyKind::ALL.get((idx - 1) as usize).copied()
        };
        self.refresh_newtown_preview();
    }

    #[func]
    pub fn newtown_terrain_changed(&mut self, v: f64) {
        self.newtown_opts.terrain = v as f32;
        self.refresh_newtown_preview();
    }

    #[func]
    pub fn newtown_water_changed(&mut self, v: f64) {
        self.newtown_opts.water = v as f32;
        self.refresh_newtown_preview();
    }

    #[func]
    pub fn newtown_woods_changed(&mut self, v: f64) {
        self.newtown_opts.woods = v as f32;
        self.refresh_newtown_preview();
    }

    #[func]
    pub fn newtown_seed_changed(&mut self, text: GString) {
        if let Ok(n) = text.to_string().trim().parse::<i64>() {
            self.newtown_seed_val = n;
            self.refresh_newtown_preview();
        }
    }

    #[func]
    pub fn newtown_seed_submitted(&mut self, _text: GString) {
        self.newtown_start();
    }

    #[func]
    pub fn newtown_reroll(&mut self) {
        let fresh = random_seed(self.newtown_seed_val);
        self.newtown_seed_val = fresh;
        if let Some(ed) = self.menu_seed.as_mut() {
            ed.set_text(&fresh.to_string());
        }
        self.refresh_newtown_preview();
    }

    #[func]
    pub fn newtown_start(&mut self) {
        let typed = self.menu_seed.as_ref().map(|s| s.get_text().to_string()).unwrap_or_default();
        let seed = typed.trim().parse::<i64>().ok().unwrap_or(self.newtown_seed_val);
        self.start_from_menu_with(seed, self.newtown_opts);
    }

    #[func]
    pub fn newtown_back(&mut self) {
        self.hide_newtown();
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

/// Human-friendly label for a 0..1 map-generator slider.
fn slider_word(v: f32, words: [&'static str; 5]) -> &'static str {
    let idx = ((v.clamp(0.0, 1.0) * 4.99) as usize).min(4);
    words[idx]
}

/// Fresh pseudo-random seed (avoiding classic tutorial/test seeds 1 & 9).
fn random_seed(prev: i64) -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1885);
    let mut x = now ^ (prev as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    let s = ((x % 999_980) + 10) as i64;
    if s == prev { s + 1 } else { s }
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
