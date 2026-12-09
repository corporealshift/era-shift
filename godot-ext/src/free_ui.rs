//! The toolbar (ways, raised, zones, services, lines, land, bulldoze,
//! speed) and the top bar's line. Saving is in `saves_ui.rs`.

use super::*;
use era_world::net::Way;
use era_world::plots::Zone;
use era_world::services::Service;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum FreeAct {
    Way(Way),
    Zone(Option<Zone>),
    Service(Service),
    Tram,
    Sewer,
    Levee,
    Parking,
    Land,
    Pave,
    Dozer,
}

/// The toolbar, in groups: (caption, [(label, act)]).
fn groups() -> Vec<(&'static str, Vec<(String, FreeAct)>)> {
    let ways = Way::ALL.iter().enumerate().map(|(k, &w)| (format!("{} {}", k + 1, w.name()), FreeAct::Way(w))).collect();
    let zones = vec![
        ("7 Homes".to_string(), FreeAct::Zone(Some(Zone::Res))),
        ("8 Shops".to_string(), FreeAct::Zone(Some(Zone::Com))),
        ("9 Mills".to_string(), FreeAct::Zone(Some(Zone::Ind))),
        ("0 Farms".to_string(), FreeAct::Zone(Some(Zone::Farm))),
        ("U Unzone".to_string(), FreeAct::Zone(None)),
        ("P Parking".to_string(), FreeAct::Parking),
    ];
    let services = Service::ALL.iter().map(|&s| (s.name().replace(" station", "").replace("Railway depot", "Depot").to_string(), FreeAct::Service(s))).collect();
    vec![("Build (R: raised)", ways), ("Zone (shift-click: a whole side)", zones), ("Services (B)", services), ("Lines", vec![("T Streetcar".to_string(), FreeAct::Tram), ("Y Sewer".to_string(), FreeAct::Sewer), ("L Levee".to_string(), FreeAct::Levee)]), ("Land", vec![("K Buy land".to_string(), FreeAct::Land), ("J Pave".to_string(), FreeAct::Pave)]), ("Clear", vec![("X Bulldoze".to_string(), FreeAct::Dozer)])]
}

impl EraCity {
    pub(crate) fn build_free_ui(&mut self, root: &mut Gd<Control>) {
        let mut bar = PanelContainer::new_alloc();
        bar.set_anchors_preset(LayoutPreset::BOTTOM_WIDE);
        bar.set_v_grow_direction(GrowDirection::BEGIN);
        let mut row = HBoxContainer::new_alloc();
        let group = ButtonGroup::new_gd();
        for (g, (title, members)) in groups().into_iter().enumerate() {
            if g > 0 {
                row.add_child(&godot::classes::VSeparator::new_alloc());
            }
            let mut col = VBoxContainer::new_alloc();
            col.add_theme_constant_override("separation", 1);
            let mut cap = label(title, 11);
            cap.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            col.add_child(&cap);
            let mut r = HBoxContainer::new_alloc();
            for (text, act) in members {
                let b = toggle(&text, Some(&group));
                r.add_child(&b);
                self.free_buttons.push((b, act));
            }
            if g == 0 {
                let b = toggle("R Raised", None);
                r.add_child(&b);
                self.free_raised_button = Some(b);
            }
            col.add_child(&r);
            row.add_child(&col);
        }
        row.add_child(&godot::classes::VSeparator::new_alloc());
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 1);
        let mut cap = label("Time (Space, [ ])", 11);
        cap.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        col.add_child(&cap);
        let mut r = HBoxContainer::new_alloc();
        let sg = ButtonGroup::new_gd();
        for t in ["Pause", "1x", "3x"] {
            let b = toggle(t, Some(&sg));
            r.add_child(&b);
            self.free_speed_buttons.push(b);
        }
        col.add_child(&r);
        row.add_child(&col);
        bar.add_child(&row);
        root.add_child(&bar);
        self.free_bar = Some(bar);
    }

    fn free_act_now(&self) -> Option<FreeAct> {
        if self.free_dozer {
            Some(FreeAct::Dozer)
        } else if self.free_tram {
            Some(FreeAct::Tram)
        } else if self.free_line == Some(FreeAct::Sewer) || self.free_line == Some(FreeAct::Levee) {
            self.free_line
        } else if self.free_parking {
            Some(FreeAct::Parking)
        } else if matches!(self.free_line, Some(FreeAct::Land | FreeAct::Pave)) {
            self.free_line
        } else if let Some(s) = self.free_service {
            Some(FreeAct::Service(s))
        } else if let Some(z) = self.free_zone {
            Some(FreeAct::Zone(z))
        } else {
            Some(FreeAct::Way(self.free_way))
        }
    }

    /// Follow the free toolbar (clicked) and keep it showing the tool and
    /// speed chosen by keys.
    /// What the tool in hand builds, for the Undo button and its message.
    pub(crate) fn tool_label(&self) -> String {
        if let Some(s) = self.free_service {
            return s.name().to_string();
        }
        if let Some(z) = self.free_zone {
            return match z {
                Some(z) => format!("{} zoning", z.name()),
                None => "unzoning".into(),
            };
        }
        match self.free_line {
            Some(FreeAct::Sewer) => return "the sewer".into(),
            Some(FreeAct::Levee) => return "the levee".into(),
            Some(FreeAct::Land) => return "buying land".into(),
            Some(FreeAct::Pave) => return "paving".into(),
            _ => {}
        }
        if self.free_parking {
            "the parking lot".into()
        } else if self.free_tram {
            "the streetcar track".into()
        } else if self.free_dozer {
            "bulldozing".into()
        } else {
            format!("the {}{}", if self.free_raised { "raised " } else { "" }, self.free_way.name().to_lowercase())
        }
    }

    /// Keep the click (or drag) that just ended, if it built anything.
    pub(crate) fn undo_commit(&mut self) {
        let Some((m, what)) = self.undo_mark.take() else { return };
        let Some(step) = self.free.as_ref().and_then(|g| g.undo_step(m, &what)) else { return };
        self.undo.push(step);
        if self.undo.len() > era_world::undo::UNDO_DEPTH {
            self.undo.remove(0);
        }
        self.undo_t = 0.0;
    }

    /// The Undo button: what it would take back, a few times a second.
    pub(crate) fn poll_undo_button(&mut self) {
        self.undo_t -= 0.016;
        if self.undo_t > 0.0 {
            return;
        }
        self.undo_t = 0.4;
        let ready = match (self.free.as_ref(), self.undo.last()) {
            (Some(g), Some(s)) if g.undo_ready(s) => Some(s.what.clone()),
            _ => None,
        };
        if let Some(b) = self.undo_button.as_mut() {
            b.set_disabled(ready.is_none());
            b.set_tooltip_text(&match ready {
                Some(w) => format!("Undo {w}"),
                None => format!("Nothing to undo (builds can be undone for {} months)", era_world::undo::UNDO_MONTHS),
            });
        }
    }

    pub(crate) fn poll_free_ui(&mut self) {
        let pressed = self.free_buttons.iter().position(|(b, _)| b.is_pressed());
        if pressed.is_some() && pressed != self.free_button_last {
            let act = self.free_buttons[pressed.unwrap()].1;
            self.free_dozer = act == FreeAct::Dozer;
            self.free_tram = act == FreeAct::Tram;
            self.free_line = matches!(act, FreeAct::Sewer | FreeAct::Levee | FreeAct::Land | FreeAct::Pave).then_some(act);
            self.free_parking = act == FreeAct::Parking;
            self.free_zone = if let FreeAct::Zone(z) = act { Some(z) } else { None };
            self.free_service = if let FreeAct::Service(s) = act { Some(s) } else { None };
            if let FreeAct::Way(w) = act {
                self.free_way = w;
            }
            self.free_pts.clear();
        }
        let now = self.free_act_now();
        let want = self.free_buttons.iter().position(|(_, a)| Some(*a) == now);
        if want != pressed {
            for (i, (b, _)) in self.free_buttons.iter_mut().enumerate() {
                b.set_pressed_no_signal(Some(i) == want);
            }
        }
        self.free_button_last = want;
        if let Some(b) = self.free_raised_button.as_mut() {
            if b.is_pressed() != self.free_raised_last {
                self.free_raised = b.is_pressed();
            } else if b.is_pressed() != self.free_raised {
                b.set_pressed_no_signal(self.free_raised);
            }
            self.free_raised_last = self.free_raised;
        }
        let sp = self.free_speed_buttons.iter().position(|b| b.is_pressed());
        let cur = [0, 1, 3].iter().position(|&s| s == self.speed);
        if sp.is_some() && sp != self.free_speed_last {
            self.speed = [0, 1, 3][sp.unwrap()];
        } else if sp != cur {
            for (i, b) in self.free_speed_buttons.iter_mut().enumerate() {
                b.set_pressed_no_signal(Some(i) == cur);
            }
        }
        self.free_speed_last = [0, 1, 3].iter().position(|&s| s == self.speed);
    }

    /// The top bar's line in the free world.
    pub(crate) fn free_top_text(&self) -> Option<String> {
        let g = self.free.as_ref()?;
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let st = &g.town.stats;
        let net = st.income - st.expenses;
        let jobless = if st.pop > 0 { 100.0 * (1.0 - st.employed as f32 / st.pop as f32).max(0.0) } else { 0.0 };
        let vacant = if st.housing > 0 { 100.0 * (1.0 - st.pop.min(st.housing) as f32 / st.housing as f32) } else { 0.0 };
        let arrow = |d: f32| if d > 0.25 { "▲" } else if d < -0.25 { "▼" } else { "·" };
        if let Some(why) = &g.credit.collapsed {
            return Some(format!("{} {}    THE TOWN IS FINISHED: {why}", MONTHS[(g.month % 12) as usize], g.year()));
        }
        let debt = if g.debt() > 0.0 { format!(", bonds ${:.0}", g.debt()) } else { String::new() };
        let budget = if g.town.service_budget < 0.99 { format!("    Services {:.0}%", g.town.service_budget * 100.0) } else { String::new() };
        Some(format!(
            "{} {}    Pop {}    ${:.0} ({:+.0}/mo{}{debt})    Tax {:.0}%{budget}    Jobs {}    Jobless {jobless:.0}%    Vacant {vacant:.0}%    Commute {:.0} min    Wanted: homes {} shops {} mills {}",
            MONTHS[(g.month % 12) as usize],
            g.year(),
            st.pop,
            g.money,
            net,
            g.money_outlook(),
            g.town.tax_pct,
            st.jobs,
            st.avg_commute,
            arrow(st.demand[0]),
            arrow(st.demand[1]),
            arrow(st.demand[2]),
        ))
    }

    /// The money and file keys; the rest go on to `key`.
    pub(crate) fn free_swallow(&mut self, k: &Gd<InputEventKey>) -> bool {
        let key = k.get_keycode();
        if key == Key::Z && k.is_ctrl_pressed() {
            self.undo_last();
            return true;
        }
        if key == Key::F5 {
            self.quick_save();
            return true;
        }
        if key == Key::F9 {
            self.load_game();
            return true;
        }
        if (key == Key::ENTER || key == Key::KP_ENTER || key == Key::BACKSPACE) && self.free.as_ref().is_some_and(|g| g.offers.open.is_some()) {
            if key == Key::BACKSPACE {
                self.decline_offer();
            } else {
                self.accept_offer();
            }
            return true;
        }
        if key == Key::F3 || key == Key::F4 {
            if let Some(g) = self.free.as_mut() {
                let b = g.adjust_service_budget(if key == Key::F3 { -1 } else { 1 });
                self.show_toast(&format!("Services' budget {:.0}%", b * 100.0));
            }
            return true;
        }
        if key == Key::F10 || key == Key::F11 {
            if let Some(g) = self.free.as_mut() {
                let m = if key == Key::F10 { g.issue_bond() } else { g.repay_bond() };
                self.show_toast(&m);
            }
            return true;
        }
        if key == Key::F6 || key == Key::F7 {
            if let Some(g) = self.free.as_mut() {
                g.adjust_tax(if key == Key::F6 { -1.0 } else { 1.0 });
                let t = g.town.tax_pct;
                self.show_toast(&format!("Tax {t:.0}%"));
            }
            return true;
        }
        false
    }
}

#[godot_api(secondary)]
impl EraCity {
    /// Ctrl+Z / the Undo button: take back the last build.
    #[func]
    pub fn undo_last(&mut self) {
        let Some(step) = self.undo.pop() else {
            self.synth.play(sound::Sfx::Denied);
            self.show_toast(&format!("Nothing to undo (builds can be undone for {} months)", era_world::undo::UNDO_MONTHS));
            return;
        };
        let Some(g) = self.free.as_mut() else { return };
        match g.undo(step) {
            Ok(msg) => {
                self.synth.play(sound::Sfx::Cash);
                self.free_drawn = None;
                self.free_plots_key = None;
                self.free_overlay_key = None;
                self.minimap_key = None;
                self.free_pts.clear();
                self.show_toast(&msg);
            }
            Err(e) => {
                // Older builds are older still.
                self.undo.clear();
                self.synth.play(sound::Sfx::Denied);
                self.show_toast(&e);
            }
        }
        self.undo_t = 0.0;
    }
}
