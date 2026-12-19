//! The Info tool's card: click a building and a panel by it says what it
//! is, how it's doing and what's wrong with it (Kyle: "it was hard for me
//! to see at first why my power plant had no workers"). It's worked out
//! again each week while it's open, and its building is outlined on the
//! map. Click a road for its traffic, speed and what's queuing on it, the
//! last as it goes by on the screen.

use super::*;
use era_world::inspect::Inspect;

/// The card open now.
pub(crate) struct InspectCard {
    /// The point clicked (valley units): the card is of what stands
    /// there, whatever that is by then.
    pub at: [f32; 2],
    /// The month it was worked out in (`u32::MAX`: not yet), and the
    /// network then (a road's segment numbers change with it).
    pub week: u32,
    pub net: u64,
    pub card: Inspect,
    /// The money when its buttons were last worked out.
    pub money: f64,
}

/// The card's width on the screen.
const CARD_W: f32 = 430.0;

impl EraCity {
    pub(crate) fn build_inspect_ui(&mut self, root: &mut Gd<Control>) {
        let mut panel = PanelContainer::new_alloc();
        panel.set_custom_minimum_size(Vector2::new(CARD_W, 0.0));
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 6);
        let mut head = HBoxContainer::new_alloc();
        let mut title = label("", 19);
        title.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
        title.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
        head.add_child(&title);
        let mut close = Button::new_alloc();
        close.set_text("×");
        close.set_tooltip_text("Close (Esc)");
        close.set_focus_mode(godot::classes::control::FocusMode::NONE);
        close.set_custom_minimum_size(Vector2::new(30.0, 30.0));
        close.connect("pressed", &Callable::from_object_method(&self.to_gd(), "close_inspect"));
        head.add_child(&close);
        col.add_child(&head);
        for size in [15, 14] {
            let mut l = label("", size);
            l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
            l.set_custom_minimum_size(Vector2::new(CARD_W - 20.0, 0.0));
            col.add_child(&l);
            self.inspect_labels.push(l);
        }
        self.inspect_labels.insert(0, title);
        // A service's refit (Kyle: "you should be able to upgrade services
        // from the info screen").
        let mut up = Button::new_alloc();
        up.set_focus_mode(godot::classes::control::FocusMode::NONE);
        up.set_custom_minimum_size(Vector2::new(0.0, 32.0));
        up.connect("pressed", &Callable::from_object_method(&self.to_gd(), "inspect_upgrade"));
        up.set_visible(false);
        col.add_child(&up);
        self.inspect_upgrade = Some(up);
        // Expanding it in place to its next size (issue #10; Kyle:
        // "Existing services can be optionally upgraded in place to their
        // larger building"). Hovering it outlines where it would stand.
        let mut ex = Button::new_alloc();
        ex.set_focus_mode(godot::classes::control::FocusMode::NONE);
        ex.set_custom_minimum_size(Vector2::new(0.0, 32.0));
        ex.connect("pressed", &Callable::from_object_method(&self.to_gd(), "inspect_expand"));
        ex.set_visible(false);
        col.add_child(&ex);
        self.inspect_expand = Some(ex);
        panel.add_child(&col);
        panel.set_visible(false);
        root.add_child(&panel);
        self.inspect_panel = Some(panel);
    }

    /// Open the card for what stands at p (the Info tool's click), by
    /// the cursor; on nothing, close it.
    pub(crate) fn open_inspect(&mut self, p: [f32; 2]) {
        let Some(g) = self.free.as_ref() else { return };
        match g.inspect(p) {
            Some(card) => {
                self.free_inspect = Some(InspectCard { at: p, week: g.week, net: era_art::ways::key(g), card, money: g.money });
                self.synth.play(sound::Sfx::Click);
            }
            None => {
                self.free_inspect = None;
                self.synth.play(sound::Sfx::Denied);
            }
        }
    }

    /// Keep the card up to date (once a week: staff, jobs and the rest
    /// change then) and placed. Each frame.
    pub(crate) fn update_inspect(&mut self) {
        let hud = self.ui_root.as_ref().is_none_or(|r| r.is_visible());
        if let (Some(c), Some(g)) = (self.free_inspect.as_mut(), self.free.as_ref())
            && (c.week != g.week || c.card.road.is_some() && c.net != era_art::ways::key(g))
        {
            match g.inspect(c.at) {
                Some(card) => (c.card, c.week, c.net, c.money) = (card, g.week, era_art::ways::key(g), g.money),
                // Bulldozed, or burned and cleared: nothing to show.
                None => self.free_inspect = None,
            }
        }
        // The upgrade button follows the money as it changes (a bond sold
        // mid-month), not just the month's card.
        if let (Some(c), Some(g)) = (self.free_inspect.as_mut(), self.free.as_ref())
            && c.card.upgrade.is_some()
        {
            c.card.upgrade = g.service_at(c.at).and_then(|k| g.upgrade_offer(k));
        }
        // (Expanding looks over the land beside it: only when the money
        // has changed.)
        if let (Some(c), Some(g)) = (self.free_inspect.as_mut(), self.free.as_ref())
            && c.card.expand.is_some()
            && c.money != g.money
        {
            let k = g.service_at(c.at);
            c.card.expand = k.and_then(|k| g.expand_offer(k));
            c.card.expand_to = k.and_then(|k| g.plan_expand(k).ok()).map(|e| e.site.corners);
            c.money = g.money;
        }
        let Some(mut panel) = self.inspect_panel.clone() else { return };
        let Some(c) = self.free_inspect.as_ref() else {
            panel.set_visible(false);
            return;
        };
        let pal = palette(self.ui_era.min(5));
        let card = &c.card;
        let problems = card.problems.iter().map(|l| format!("• {l}")).collect::<Vec<_>>().join("\n");
        let mut lines = card.lines.join("\n");
        if let (Some(seg), Some(g)) = (card.road, self.free.as_ref()) {
            lines = format!("{}\n{lines}", on_road_now(g, seg, self.free_traffic.on_way(seg)));
        }
        let texts = [card.title.clone(), problems, if lines.is_empty() { "Nothing more to say".into() } else { lines }];
        for (k, (l, t)) in self.inspect_labels.iter_mut().zip(texts).enumerate() {
            l.set_visible(!t.is_empty());
            l.set_text(&t);
            if k == 1 {
                l.add_theme_color_override("font_color", pal.danger);
            }
        }
        if let Some(b) = self.inspect_upgrade.as_mut() {
            match &card.upgrade {
                Some(u) => {
                    b.set_text(&u.label);
                    b.set_disabled(u.refused.is_some());
                    b.set_tooltip_text(u.refused.as_deref().unwrap_or("Bring it up to date with the day's equipment (Ctrl+Z undoes it)"));
                    b.set_visible(true);
                }
                None => b.set_visible(false),
            }
        }
        if let Some(b) = self.inspect_expand.as_mut() {
            match &card.expand {
                Some(u) => {
                    b.set_text(&u.label);
                    b.set_disabled(u.refused.is_some());
                    b.set_tooltip_text(u.refused.as_deref().unwrap_or("Expand it where it stands to its next size: room for more, more staff and upkeep; it clears what stands where it grows, outlined in green (Ctrl+Z undoes it)"));
                    b.set_visible(true);
                }
                None => b.set_visible(false),
            }
        }
        panel.set_visible(hud);
        panel.reset_size();
        // Beside its building as it shows on the screen (to the right, or
        // the left if there's no room), in the view between the top bar,
        // the side panel and the toolbar.
        let screen = self.base().get_viewport().map(|v| v.get_visible_rect().size).unwrap_or(Vector2::new(1600.0, 960.0));
        let top = self.top_bar.as_ref().map_or(50.0, |t| t.get_size().y + 8.0);
        let right = self.side.as_ref().filter(|s| s.is_visible()).map_or(screen.x, |s| s.get_global_position().x) - 8.0;
        let bottom = self
            .free_drawer
            .as_ref()
            .filter(|d| d.is_visible())
            .or_else(|| self.free_bar.as_ref().filter(|b| b.is_visible()))
            .map_or(screen.y, |b| b.get_global_position().y)
            - 8.0;
        let behind = |p: [f32; 2]| {
            let y = era_art::freeworld::surface_y(&self.free.as_ref().unwrap().map, p[0], p[1]);
            self.camera.as_ref().is_none_or(|cam| cam.is_position_behind(Vector3::new(p[0], y, p[1])))
        };
        let pts: Vec<Vector2> = c.card.outline.iter().filter(|&&p| !behind(p)).map(|&p| self.free_screen(p)).collect();
        let size = panel.get_size();
        let (x, y) = if pts.is_empty() {
            (8.0, top)
        } else {
            let (x0, x1) = pts.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
            let (y0, y1) = pts.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
            let x = if x1 + 20.0 + size.x <= right { x1 + 20.0 } else { x0 - 20.0 - size.x };
            (x, (y0 + y1) * 0.5 - size.y * 0.4)
        };
        let x = x.clamp(8.0, (right - size.x).max(8.0));
        let y = y.clamp(top, (bottom - size.y).max(top));
        panel.set_position(Vector2::new(x, y));
    }

    /// The building (or road) the card is of, outlined on the map.
    pub(crate) fn inspect_outline(&self, hm: &mut ArtMesh, map: &era_world::Map) {
        let Some(c) = self.free_inspect.as_ref() else { return };
        let (fill, line) = ([0.2, 0.55, 1.0, 0.14], [0.05, 0.35, 1.0, 0.95]);
        if c.card.strip.len() >= 2 {
            shade_strip(hm, map, &c.card.strip, fill, line);
        } else if c.card.outline.len() >= 3 {
            shade(hm, map, &c.card.outline, fill, line);
        }
        // Where expanding it would take it, while the button's under the
        // pointer.
        if let Some(to) = c.card.expand_to
            && self.inspect_expand.as_ref().is_some_and(|b| b.is_visible() && (b.is_hovered() || self.expand_shown))
        {
            shade(hm, map, &to, [0.10, 0.85, 0.25, 0.22], [0.04, 0.72, 0.18, 1.0]);
        }
    }
}

/// A road outlined along its edges (`strip`: left and right points in
/// pairs): tinted between them, a line down each side and across each end.
fn shade_strip(hm: &mut ArtMesh, map: &era_world::Map, strip: &[[[f32; 2]; 2]], fill: [f32; 4], line: [f32; 4]) {
    use era_world::geom::{add, mul, norm, sub};
    let y = |p: [f32; 2]| era_art::freeworld::surface_y(map, p[0], p[1]) + 0.04;
    let v = |p: [f32; 2]| [p[0], y(p), p[1]];
    let down = |p: [f32; 2]| [p[0], y(p) - 1.0, p[1]];
    // A thin band from a to b, drawn toward `inside`.
    let band = |hm: &mut ArtMesh, a: [f32; 2], b: [f32; 2], ia: [f32; 2], ib: [f32; 2]| {
        let (a2, b2) = (add(a, mul(norm(sub(ia, a)), 0.035)), add(b, mul(norm(sub(ib, b)), 0.035)));
        hm.quad_out(v(a), v(b), v(b2), v(a2), line, down(a));
    };
    for w in strip.windows(2) {
        let ([l0, r0], [l1, r1]) = (w[0], w[1]);
        hm.quad_out(v(l0), v(l1), v(r1), v(r0), fill, down(l0));
        band(hm, l0, l1, r0, r1);
        band(hm, r0, r1, l0, l1);
    }
    let n = strip.len();
    for (e, f) in [(strip[0], strip[1]), (strip[n - 1], strip[n - 2])] {
        band(hm, e[0], e[1], f[0], f[1]);
    }
}

/// What's on a road now as drawn: "On it now: 3 cars and a lorry; 2
/// queuing for the junction with an avenue (waited up to 4 s)".
fn on_road_now(g: &era_world::game::Game, seg: usize, o: era_art::freetraffic::OnWay) -> String {
    let count = |n: u32, one: &str, many: &str| match n {
        0 => None,
        1 => Some(format!("a {one}")),
        n => Some(format!("{n} {many}")),
    };
    let what: Vec<String> = [count(o.cars, "car", "cars"), count(o.lorries, "lorry", "lorries"), count(o.carts, "cart", "carts"), count(o.trams, "streetcar", "streetcars"), count(o.afoot, "person on foot", "people on foot or bicycles")].into_iter().flatten().collect();
    let mut s = if what.is_empty() { "Nothing on it just now".to_string() } else { format!("On it now: {}", and_list(&what)) };
    let net = &g.net;
    let end = |k: usize| {
        let sg = net.segs[seg];
        let node = if k == 1 { sg.b } else { sg.a };
        let mut others: Vec<&str> = Vec::new();
        for e in net.ends(node) {
            if e.seg == seg || net.raised(e.seg) {
                continue;
            }
            let w = net.segs[e.seg].way;
            let name = match w {
                era_world::net::Way::Rail => "the railway",
                era_world::net::Way::Lane => "a lane",
                era_world::net::Way::Street => "a street",
                era_world::net::Way::Avenue => "an avenue",
                era_world::net::Way::Boulevard => "a boulevard",
                era_world::net::Way::Expressway => "the expressway",
            };
            if !others.contains(&name) {
                others.push(name);
            }
        }
        match others.as_slice() {
            [] => "its dead end".to_string(),
            ["the railway"] => "the level crossing".to_string(),
            [_] if net.ends(node).len() == 2 => "the bend".to_string(),
            _ => format!("the junction with {}", and_list(&others.iter().map(|x| x.to_string()).collect::<Vec<_>>())),
        }
    };
    let mut q = Vec::new();
    for k in [1, 0] {
        if o.queued[k] > 0 {
            q.push(format!("{} queuing for {}", o.queued[k], end(k)));
        }
    }
    if !q.is_empty() {
        s += &format!("; {}", q.join(", "));
        if o.longest >= 1.0 {
            s += &format!(" (waited up to {:.0} s)", o.longest);
        }
    }
    s
}

/// "a", "a and b", "a, b and c".
fn and_list(v: &[String]) -> String {
    match v {
        [] => String::new(),
        [a] => a.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

#[godot_api(secondary)]
impl EraCity {
    /// The card's × button (and Esc).
    #[func]
    pub fn close_inspect(&mut self) {
        self.free_inspect = None;
    }

    /// The card's upgrade button: refit the service it's of (undoable,
    /// as the build tool's refit is), and show the card again.
    #[func]
    pub fn inspect_upgrade(&mut self) {
        let Some(at) = self.free_inspect.as_ref().map(|c| c.at) else { return };
        let Some(g) = free_mut!(self) else { return };
        self.undo_mark = Some((g.undo_mark(), "upgrade".into()));
        match g.upgrade_at(at) {
            Ok((cost, what)) => {
                self.undo_commit();
                self.synth.play(sound::Sfx::Build);
                self.show_toast(&format!("Upgraded: {what}, ${cost:.0}"));
            }
            Err(why) => {
                self.undo_mark = None;
                self.synth.play(sound::Sfx::Denied);
                self.show_toast(&why);
            }
        }
        if let Some(c) = self.free_inspect.as_mut() {
            c.week = u32::MAX;
        }
    }

    /// The card's expand button: expand the service it's of to its next
    /// size where it stands (undoable), and show the card again.
    #[func]
    pub fn inspect_expand(&mut self) {
        let Some(at) = self.free_inspect.as_ref().map(|c| c.at) else { return };
        let Some(g) = free_mut!(self) else { return };
        self.undo_mark = Some((g.undo_mark(), "expanding".into()));
        match g.expand_at(at) {
            Ok(e) => {
                self.undo_commit();
                self.synth.play(sound::Sfx::Build);
                let clears = e.clears.text().map(|t| format!("; it {}", t.to_lowercase())).unwrap_or_default();
                self.show_toast(&format!("Expanded into {}, ${:.0}{clears}", e.site.name().to_lowercase(), e.cost));
            }
            Err(why) => {
                self.undo_mark = None;
                self.synth.play(sound::Sfx::Denied);
                self.show_toast(&why);
            }
        }
        if let Some(c) = self.free_inspect.as_mut() {
            c.week = u32::MAX;
        }
    }

    /// The Services report: look at public building k, and open its card.
    #[func]
    pub fn look_at_service(&mut self, k: i32) {
        let Some(g) = self.free.as_ref() else { return };
        let Some(s) = g.services.get(k as usize) else { return };
        let at = s.centre();
        self.target = Vector3::new(at[0], era_art::freeworld::surface_y(&g.map, at[0], at[1]), at[1]);
        self.dist = self.dist.min(16.0);
        self.show_reports(false);
        self.open_inspect(at);
    }

    /// The Services report's Upgrade button for public building k
    /// (undoable, as the card's is).
    #[func]
    pub fn upgrade_service(&mut self, k: i32) {
        let Some(g) = free_mut!(self) else { return };
        let Some(name) = g.services.get(k as usize).map(|s| s.name()) else { return };
        self.undo_mark = Some((g.undo_mark(), "upgrade".into()));
        match g.modernise(k as usize) {
            Ok((cost, what)) => {
                self.undo_commit();
                self.synth.play(sound::Sfx::Build);
                self.show_toast(&format!("Upgraded the {}: {what}, ${cost:.0}", name.to_lowercase()));
            }
            Err(why) => {
                self.undo_mark = None;
                self.synth.play(sound::Sfx::Denied);
                self.show_toast(&why);
            }
        }
        self.report_key = None;
    }

    /// Upgrade all: as many public buildings as the money allows, a month
    /// of costs kept in hand, in one undoable step.
    #[func]
    pub fn upgrade_all_services(&mut self) {
        let Some(g) = free_mut!(self) else { return };
        self.undo_mark = Some((g.undo_mark(), "upgrading all".into()));
        let (done, spent) = g.upgrade_all();
        let left = g.upgrade_list();
        let keep = g.upgrade_reserve();
        if done.is_empty() {
            self.undo_mark = None;
            self.synth.play(sound::Sfx::Denied);
            self.show_toast(&format!("Not enough money to upgrade any and keep ${keep:.0} in hand (about a month of costs)"));
        } else {
            self.undo_commit();
            self.synth.play(sound::Sfx::Build);
            let rest = if left.is_empty() {
                "; every public building is up to date".to_string()
            } else {
                format!("; {} still waiting (${:.0})", left.len(), left.iter().map(|i| i.cost).sum::<f64>())
            };
            self.show_toast(&format!("Upgraded {} public building{} for ${spent:.0}{rest}", done.len(), if done.len() == 1 { "" } else { "s" }));
        }
        self.report_key = None;
    }

    /// The public buildings, in the Services report.
    #[func]
    pub fn open_services_report(&mut self) {
        self.show_reports(true);
        self.show_report_page(3);
    }

    /// A link in the report card: "Behind the times" opens the public
    /// buildings.
    #[func]
    pub fn report_link(&mut self, meta: Variant) {
        if meta.to_string() == "services" {
            self.open_services_report();
        }
    }
}
