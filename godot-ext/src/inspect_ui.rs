//! The Info tool's card: click a building and a panel by it says what it
//! is, how it's doing and what's wrong with it (Kyle: "it was hard for me
//! to see at first why my power plant had no workers"). It's worked out
//! again each month while it's open, and its building is outlined on the
//! map.

use super::*;
use era_world::inspect::Inspect;

/// The card open now.
pub(crate) struct InspectCard {
    /// The point clicked (valley units): the card is of what stands
    /// there, whatever that is by then.
    pub at: [f32; 2],
    /// The month it was worked out in (`u32::MAX`: not yet).
    pub month: u32,
    pub card: Inspect,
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
                self.free_inspect = Some(InspectCard { at: p, month: g.month, card });
                self.synth.play(sound::Sfx::Click);
            }
            None => {
                self.free_inspect = None;
                self.synth.play(sound::Sfx::Denied);
            }
        }
    }

    /// Keep the card up to date (once a month: staff, jobs and the rest
    /// change then) and placed. Each frame.
    pub(crate) fn update_inspect(&mut self) {
        let hud = self.ui_root.as_ref().is_none_or(|r| r.is_visible());
        if let (Some(c), Some(g)) = (self.free_inspect.as_mut(), self.free.as_ref())
            && c.month != g.month
        {
            match g.inspect(c.at) {
                Some(card) => (c.card, c.month) = (card, g.month),
                // Bulldozed, or burned and cleared: nothing to show.
                None => self.free_inspect = None,
            }
        }
        let Some(mut panel) = self.inspect_panel.clone() else { return };
        let Some(c) = self.free_inspect.as_ref() else {
            panel.set_visible(false);
            return;
        };
        let pal = palette(self.ui_era.min(5));
        let card = &c.card;
        let problems = card.problems.iter().map(|l| format!("• {l}")).collect::<Vec<_>>().join("\n");
        let lines = card.lines.join("\n");
        let texts = [card.title.clone(), problems, if lines.is_empty() { "Nothing more to say".into() } else { lines }];
        for (k, (l, t)) in self.inspect_labels.iter_mut().zip(texts).enumerate() {
            l.set_visible(!t.is_empty());
            l.set_text(&t);
            if k == 1 {
                l.add_theme_color_override("font_color", pal.danger);
            }
        }
        panel.set_visible(hud);
        panel.reset_size();
        // Beside its building as it shows on the screen (to the right, or
        // the left if there's no room), in the view between the top bar,
        // the side panel and the toolbar.
        let screen = self.base().get_viewport().map(|v| v.get_visible_rect().size).unwrap_or(Vector2::new(1600.0, 960.0));
        let top = self.hud.as_ref().and_then(|l| l.get_parent()).and_then(|p| p.try_cast::<Control>().ok()).map_or(50.0, |t| t.get_size().y + 8.0);
        let right = self.side.as_ref().filter(|s| s.is_visible()).map_or(screen.x, |s| s.get_global_position().x) - 8.0;
        let bottom = self.free_bar.as_ref().filter(|b| b.is_visible()).map_or(screen.y, |b| b.get_global_position().y) - 8.0;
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

    /// The building the card is of, outlined on the map.
    pub(crate) fn inspect_outline(&self, hm: &mut ArtMesh, map: &era_world::Map) {
        let Some(c) = self.free_inspect.as_ref() else { return };
        if c.card.outline.len() >= 3 {
            shade(hm, map, &c.card.outline, [0.2, 0.55, 1.0, 0.14], [0.05, 0.35, 1.0, 0.95]);
        }
    }
}

#[godot_api(secondary)]
impl EraCity {
    /// The card's × button (and Esc).
    #[func]
    pub fn close_inspect(&mut self) {
        self.free_inspect = None;
    }
}
