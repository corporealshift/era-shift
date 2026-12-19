//! What took the side panel's place (Kyle: "theres too much in the
//! sidebar. that needs to be separated out"): the alerts down the right,
//! only what wants seeing to, each a button that goes to it; the budget
//! window from the top bar; the overlays in groups over the minimap; and
//! the news as it comes, top left, fading after a while. The town's
//! figures went to the reports, and what stands under the cursor to the
//! tooltip beside it.

use super::*;

/// The overlays by group, as the buttons over the minimap show them
/// (the names are `Overlay::LIST`'s).
pub(crate) const OVERLAY_GROUPS: [(&str, &[&str]); 5] = [
    ("Town", &["Access", "Condition", "Desirability", "Occupancy", "Land value"]),
    ("Traffic", &["Traffic", "Wear"]),
    ("Trouble", &["Crime", "Pollution", "Fire danger"]),
    ("Services", &["Police", "Fire cover", "Schools", "Hospitals", "Parks", "All services", "Needs", "Tall buildings"]),
    ("Utilities", &["Water", "Sewers", "Power"]),
];

/// How long a news item stays, and how long it takes to fade.
const NEWS_SECS: f32 = 10.0;
const NEWS_FADE: f32 = 1.5;
const NEWS_MAX: usize = 4;

/// One alert: its line, how bad (0 a note, 1 a worry, 2 trouble), and
/// what a click does (a method, and its argument).
struct Alert {
    text: String,
    tip: String,
    level: u8,
    method: &'static str,
    arg: Option<i32>,
    disabled: bool,
}

impl EraCity {
    /// Rebuild the alerts when what they say could have changed, and show
    /// them when there are any (not under the budget window, nor with Tab
    /// pressed, nor in a video).
    pub(crate) fn update_alerts(&mut self) {
        let Some(g) = self.free.as_ref() else { return };
        let abandoned = g.plots.iter().filter(|p| p.building.is_some_and(|b| b.abandoned && !b.ruin)).count();
        let key = (g.week, g.services.len(), (g.money / 50.0).floor() as i64, abandoned);
        let budget_open = self.budget_win.as_ref().is_some_and(|w| w.is_visible());
        let show = !self.alerts_hidden && !budget_open && self.video.is_none();
        if self.alerts_key != Some(key) {
            self.alerts_key = Some(key);
            let alerts = alerts_of(g, abandoned);
            let pal = palette(self.ui_era.min(5));
            let me = self.to_gd();
            let Some(col) = self.alerts.as_mut() else { return };
            for mut c in col.get_children().iter_shared() {
                col.remove_child(&c);
                c.queue_free();
            }
            for a in &alerts {
                let mut b = Button::new_alloc();
                b.set_text(&a.text);
                b.set_tooltip_text(&a.tip);
                b.set_text_alignment(godot::global::HorizontalAlignment::LEFT);
                b.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
                b.add_theme_font_size_override("font_size", 14);
                b.set_focus_mode(godot::classes::control::FocusMode::NONE);
                b.set_disabled(a.disabled);
                if a.level > 0 {
                    let c = if a.level == 1 { pal.warn } else { pal.danger };
                    b.add_theme_color_override("font_color", c);
                    b.add_theme_color_override("font_hover_color", c);
                }
                let call = Callable::from_object_method(&me, a.method);
                match a.arg {
                    Some(k) => b.connect("pressed", &call.bind(&[Variant::from(k)])),
                    None => b.connect("pressed", &call),
                };
                col.add_child(&b);
            }
            if let Some(side) = self.side.as_mut() {
                side.set_visible(show && !alerts.is_empty());
                side.reset_size();
            }
        } else if let Some(side) = self.side.as_mut() {
            let any = self.alerts.as_ref().is_some_and(|c| c.get_child_count() > 0);
            if side.is_visible() != (show && any) {
                side.set_visible(show && any);
            }
        }
    }

    /// The news as it comes into the town's log: an item each, top left,
    /// fading after a while (the whole log is in the reports).
    pub(crate) fn update_news(&mut self, dt: f32) {
        let Some(g) = self.free.as_ref() else { return };
        let fresh: Vec<String> = if g.log.last() == self.news_last.as_ref() {
            Vec::new()
        } else {
            let from = self.news_last.as_ref().and_then(|last| g.log.iter().rposition(|m| m == last)).map(|i| i + 1);
            let new = match from {
                Some(i) => g.log[i..].to_vec(),
                // A town just begun or loaded: its latest news.
                None => g.log.iter().rev().take(2).rev().cloned().collect(),
            };
            self.news_last = g.log.last().cloned();
            new
        };
        let Some(col) = self.news_box.as_mut() else { return };
        let mut col = col.clone();
        for msg in fresh {
            let mut panel = PanelContainer::new_alloc();
            panel.set_mouse_filter(MouseFilter::IGNORE);
            let mut l = label(&msg, 13);
            l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
            l.set_custom_minimum_size(Vector2::new(360.0, 0.0));
            panel.add_child(&l);
            col.add_child(&panel);
            self.news_items.push((panel, 0.0));
        }
        while self.news_items.len() > NEWS_MAX {
            let (mut p, _) = self.news_items.remove(0);
            col.remove_child(&p);
            p.queue_free();
        }
        for (p, age) in self.news_items.iter_mut() {
            *age += dt;
            let a = (1.0 - (*age - (NEWS_SECS - NEWS_FADE)) / NEWS_FADE).clamp(0.0, 1.0);
            p.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
        }
        while self.news_items.first().is_some_and(|(_, age)| *age > NEWS_SECS) {
            let (mut p, _) = self.news_items.remove(0);
            col.remove_child(&p);
            p.queue_free();
        }
        let reports = self.reports_open();
        if let Some(col) = self.news_box.as_mut() {
            col.set_visible(self.video.is_none() && !reports);
        }
    }

    /// The overlays over the minimap: the group of the one shown marked,
    /// and its legend.
    pub(crate) fn update_overlay_pane(&mut self) {
        let shown = Overlay::LIST.iter().find(|o| o.0 == self.free_overlay).map(|o| o.2);
        for ((b, _), (title, names)) in self.overlay_groups.iter_mut().zip(OVERLAY_GROUPS) {
            let text = if shown.is_some_and(|n| names.contains(&n)) { format!("{title} •") } else { title.to_string() };
            if b.get_text().to_string() != text {
                b.set_text(&text);
            }
        }
        let legend = if self.free_overlay != Overlay::None { format!("{}: {}", shown.unwrap_or(""), self.free_overlay.legend()) } else { String::new() };
        if let Some(l) = self.overlay_legend.as_mut() {
            if l.get_text().to_string() != legend {
                l.set_text(&legend);
            }
            l.set_visible(!legend.is_empty());
        }
        if let Some(b) = self.overlay_off_btn.as_mut() {
            let on = self.free_overlay != Overlay::None;
            if b.is_visible() != on {
                b.set_visible(on);
            }
        }
        if let Some(p) = self.overlay_pane.as_mut() {
            p.set_visible(self.video.is_none());
            p.reset_size();
        }
    }

    pub(crate) fn budget_open(&self) -> bool {
        self.budget_win.as_ref().is_some_and(|w| w.is_visible())
    }
}

#[godot_api(secondary)]
impl EraCity {
    /// The top bar's Budget button, and the books' alert.
    #[func]
    pub fn toggle_budget(&mut self) {
        let on = !self.budget_open();
        if let Some(w) = self.budget_win.as_mut() {
            w.set_visible(on);
        }
        self.alerts_key = None;
    }
}

/// What wants seeing to, worst first.
fn alerts_of(g: &Game, abandoned: usize) -> Vec<Alert> {
    let mut out = Vec::new();
    let a = |text: String, tip: &str, level: u8, method: &'static str, arg: Option<i32>| Alert { text, tip: tip.to_string(), level, method, arg, disabled: false };
    // The books.
    let net = g.town.stats.income - g.town.stats.expenses;
    if g.credit.receivership || g.credit.notice_until.is_some() {
        out.push(a("The creditors are at the door: see the budget".into(), "The books, taxes, bonds and departments' budgets", 2, "toggle_budget", None));
    } else if g.money < 0.0 {
        out.push(a(format!("Overdrawn: ${:.0}, {:+.0} a month", g.money, era_world::calendar::a_month(net)), "The books, taxes, bonds and departments' budgets", 2, "toggle_budget", None));
    } else if let Some(w) = g.months_to_broke().filter(|&w| w < 24.0) {
        // (It counts ticks, whatever its name.)
        out.push(a(format!("Losing ${:.0} a month: broke in about {}", era_world::calendar::a_month(-net), era_world::calendar::months_text(w.ceil() as u32)), "The books, taxes, bonds and departments' budgets", 1, "toggle_budget", None));
    }
    // Crowded stations.
    let crowded = g.crowded_stations();
    for &k in crowded.iter().take(2) {
        let at = g.place_name(g.services[k].centre());
        let name = g.services[k].name();
        let (text, tip) = if g.modernise_cost(k) > 0.0 {
            (format!("{name} crowded at {at}: expand it"), "Turns away newcomers and holds the mills' goods back. Look at it: its card's Upgrade button expands it")
        } else {
            (format!("{name} crowded at {at}: build another along the line"), "Turns away newcomers and holds the mills' goods back; it can't be expanded further yet. Look at it")
        };
        out.push(a(text, tip, 2, "look_at_service", Some(k as i32)));
    }
    if crowded.len() > 2 {
        out.push(a(format!("{} more stations crowded", crowded.len() - 2), "The public buildings, in the reports", 2, "open_services_report", None));
    }
    // Behind the times.
    let plan = g.upgrade_all_plan();
    if plan.all > 0 {
        out.push(a(
            format!("{} public building{} behind the times", plan.all, if plan.all == 1 { "" } else { "s" }),
            "Outdated buildings give less cover. See them in the reports",
            1,
            "open_services_report",
            None,
        ));
        let text = if plan.can == plan.all {
            format!("Upgrade all {}: ${:.0}", plan.all, plan.cost)
        } else if plan.can == 0 {
            format!("Upgrade all {}: ${:.0} (short of money)", plan.all, plan.total)
        } else {
            format!("Upgrade {} of {}: ${:.0}", plan.can, plan.all, plan.cost)
        };
        out.push(Alert {
            text,
            tip: format!(
                "Brings them up to date, crowded stations and the furthest behind first, as far as the money goes: it keeps about a month of costs (${:.0}) in hand and never borrows. All of them: ${:.0}",
                g.upgrade_reserve(),
                plan.total
            ),
            level: 0,
            method: "upgrade_all_services",
            arg: None,
            disabled: plan.can == 0,
        });
    }
    // Abandoned buildings.
    if abandoned > 0 {
        out.push(a(
            format!("{abandoned} building{} abandoned: show {}", if abandoned == 1 { "" } else { "s" }, if abandoned == 1 { "it" } else { "the next" }),
            "Look at the next abandoned building and open its card",
            1,
            "show_abandoned",
            None,
        ));
    }
    out
}
