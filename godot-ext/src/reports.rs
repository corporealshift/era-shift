//! The reports window (F1): the town's report card, its budget over time,
//! its people and its services. Rebuilt once a week while it is open.

use super::*;
use era_world::era::era_name_at;
use era_world::game::{Game, START_YEAR};
use era_world::records::{Ledger, Milestone, Record, SNAP_PX};
use godot::classes::{Image, ImageTexture, RichTextLabel, ScrollContainer, TabContainer, TextureRect};

/// What the pages show.
struct Data {
    /// (0 good, 1 a worry, 2 bad; the line)
    card: Vec<(u8, String)>,
    year: i32,
    months_in: u32,
    last: Ledger,
    this: Ledger,
    capex_last: f64,
    capex_this: f64,
    res_tax: f32,
    biz_tax: f32,
    depts: [f32; 4],
    credit_grade: &'static str,
    bond_apr: f64,
    debt_service_ratio: f64,
    debt: f64,
    coverage: Vec<(&'static str, f32, f32)>,
    /// Buildings missing a needed service right now.
    needs: Vec<(era_world::inspect::Need, usize)>,
    /// The public buildings, those to bring up to date first.
    rows: Vec<Row>,
    /// What Upgrade all would do, and the money it leaves in hand.
    plan: era_world::modern::UpgradePlan,
    keep: f64,
    milestones: Vec<(Milestone, i32)>,
    /// The town's figures now (they were in the side panel).
    town_now: String,
    /// The news, latest first.
    news: Vec<String>,
}

/// A public building in the Services report.
struct Row {
    k: usize,
    name: String,
    tech: &'static str,
    behind: u8,
    /// Past its capacity (stations).
    crowded: bool,
    wear: f32,
    staff: u16,
    wanted: u16,
    /// The upgrade on offer (its label), and why it can't be had now.
    offer: Option<(String, Option<String>)>,
}

impl Data {
    fn of(g: &Game) -> Data {
        use era_world::finance::Dept;
        let y = (g.week / era_world::calendar::WEEKS) as usize;
        let book = |k: Option<usize>| k.and_then(|k| g.history.books.get(k)).cloned().unwrap_or_default();
        let (credit_grade, _) = g.credit_rating();
        Data {
            card: g.report_card(),
            year: g.year(),
            months_in: g.month_of_year() + 1,
            last: book(y.checked_sub(1)),
            this: book(Some(y)),
            capex_last: g.history.capex_last_year,
            capex_this: g.history.capex_year,
            res_tax: g.res_tax(),
            biz_tax: g.biz_tax(),
            depts: Dept::ALL.map(|d| g.dept_budget(d)),
            credit_grade,
            bond_apr: g.effective_bond_rate() * 100.0,
            debt_service_ratio: g.debt_service_ratio(),
            debt: g.debt(),
            coverage: g.coverage_shares(),
            needs: g.needs_summary(),
            rows: {
                let crowded = g.crowded_stations();
                let mut rows: Vec<Row> = g
                    .service_rows()
                    .into_iter()
                    .enumerate()
                    .map(|(k, r)| Row {
                        k,
                        name: r.name,
                        tech: r.tech,
                        behind: r.behind,
                        crowded: crowded.contains(&k),
                        wear: r.wear,
                        staff: r.staff,
                        wanted: r.wanted,
                        offer: g.upgrade_offer(k).filter(|_| g.modernise_cost(k) > 0.0).map(|u| (u.label, u.refused)),
                    })
                    .collect();
                // Worst first: crowded stations, then the furthest behind.
                rows.sort_by_key(|r| (std::cmp::Reverse(r.crowded), std::cmp::Reverse(r.behind)));
                rows
            },
            plan: g.upgrade_all_plan(),
            keep: g.upgrade_reserve(),
            milestones: g.history.milestones.clone(),
            town_now: town_now(g),
            news: g.log.iter().rev().cloned().collect(),
        }
    }
}

const PAGES: [&str; 6] = ["Overview", "Budget", "People", "Services", "Timeline", "News"];
const W_FULL: i32 = 860;
const W_HALF: i32 = 420;

/// A line on a chart.
struct Line {
    name: &'static str,
    color: [u8; 3],
    values: Vec<f32>,
}

fn line(name: &'static str, color: [u8; 3], recs: &[Record], f: impl Fn(&Record) -> f32) -> Line {
    Line { name, color, values: recs.iter().map(f).collect() }
}

/// A line averaged over the last six months, for numbers that swing from
/// month to month (who's jobless, how people travel).
fn smooth(name: &'static str, color: [u8; 3], recs: &[Record], f: impl Fn(&Record) -> f32) -> Line {
    let raw: Vec<f32> = recs.iter().map(f).collect();
    let values = (0..raw.len()).map(|k| {
        let a = k.saturating_sub(5);
        raw[a..=k].iter().sum::<f32>() / (k - a + 1) as f32
    });
    Line { name, color, values: values.collect() }
}

const BLUE: [u8; 3] = [90, 160, 240];
const GREEN: [u8; 3] = [110, 200, 110];
const RED: [u8; 3] = [235, 95, 85];
const AMBER: [u8; 3] = [240, 180, 60];
const VIOLET: [u8; 3] = [190, 140, 230];

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn money(v: f32) -> String {
    let a = v.abs();
    let s = if a >= 1e6 {
        format!("${:.1}M", a / 1e6)
    } else if a >= 1e4 {
        format!("${:.0}k", a / 1e3)
    } else {
        format!("${a:.0}")
    };
    if v < 0.0 { format!("−{s}") } else { s }
}

fn count(v: f32) -> String {
    format!("{v:.0}")
}

fn pct(v: f32) -> String {
    format!("{:.0}%", v * 100.0)
}

fn minutes(v: f32) -> String {
    format!("{} min", era_world::route::show_minutes(v))
}

fn rich(text: &str, size: i32) -> Gd<RichTextLabel> {
    let mut r = RichTextLabel::new_alloc();
    r.set_use_bbcode(true);
    r.set_fit_content(true);
    r.set_scroll_active(false);
    r.add_theme_font_size_override("normal_font_size", size);
    r.add_theme_font_size_override("bold_font_size", size);
    r.set_text(text);
    r.set_custom_minimum_size(Vector2::new(100.0, 0.0));
    r
}

/// A line chart with its title, legend and the years along the bottom.
fn chart(title: &str, lines: &[Line], recs: &[Record], fmt: fn(f32) -> String, w: i32, h: i32) -> Gd<Control> {
    let mut col = VBoxContainer::new_alloc();
    col.add_theme_constant_override("separation", 1);
    let all = lines.iter().flat_map(|l| l.values.iter().copied()).filter(|v| v.is_finite());
    let (mut lo, mut hi) = all.fold((0.0f32, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
    if hi <= lo {
        hi = lo + 1.0;
    }
    hi += (hi - lo) * 0.05;
    if lo < 0.0 {
        lo -= (hi - lo) * 0.03;
    }
    let mut legend = format!("[b]{title}[/b]");
    for l in lines {
        let now = l.values.last().copied().unwrap_or(0.0);
        legend += &format!("   [color={}]■[/color] {} {}", hex(l.color), l.name, fmt(now));
    }
    legend += &format!("   [color=#808080](top {})[/color]", fmt(hi));
    col.add_child(&rich(&legend, 13));
    // The picture.
    let (wu, hu) = (w as usize, h as usize);
    let mut px = vec![0u8; wu * hu * 4];
    let put = |px: &mut [u8], x: i64, y: i64, c: [u8; 4]| {
        if x >= 0 && y >= 0 && (x as usize) < wu && (y as usize) < hu {
            let o = (y as usize * wu + x as usize) * 4;
            px[o..o + 4].copy_from_slice(&c);
        }
    };
    for k in 0..wu * hu {
        px[k * 4..k * 4 + 4].copy_from_slice(&[28, 32, 40, 235]);
    }
    let yof = |v: f32| ((1.0 - (v - lo) / (hi - lo)) * (h - 1) as f32) as i64;
    for q in 1..4 {
        let y = (h as f32 * q as f32 / 4.0) as i64;
        for x in 0..w as i64 {
            put(&mut px, x, y, [70, 76, 88, 255]);
        }
    }
    if lo < 0.0 {
        let y = yof(0.0);
        for x in 0..w as i64 {
            put(&mut px, x, y, [160, 160, 170, 255]);
        }
    }
    let n = recs.len();
    let xof = |k: usize| if n > 1 { (k as f32 / (n - 1) as f32 * (w - 1) as f32) as i64 } else { 0 };
    for (k, r) in recs.iter().enumerate() {
        if r.week.is_multiple_of(10 * era_world::calendar::WEEKS) {
            for y in 0..h as i64 {
                put(&mut px, xof(k), y, [58, 64, 76, 255]);
            }
        }
    }
    for l in lines {
        let c = [l.color[0], l.color[1], l.color[2], 255];
        for k in 1..l.values.len() {
            let (x0, y0, x1, y1) = (xof(k - 1), yof(l.values[k - 1]), xof(k), yof(l.values[k]));
            let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
            for s in 0..=steps {
                let x = x0 + (x1 - x0) * s / steps;
                let y = y0 + (y1 - y0) * s / steps;
                put(&mut px, x, y, c);
                put(&mut px, x, y + 1, c);
            }
        }
    }
    let mut rect = TextureRect::new_alloc();
    rect.set_custom_minimum_size(Vector2::new(w as f32, h as f32));
    if let Some(img) = Image::create_from_data(w, h, false, godot::classes::image::Format::RGBA8, &PackedByteArray::from(px.as_slice())) {
        if let Some(t) = ImageTexture::create_from_image(&img) {
            rect.set_texture(&t);
        }
    }
    col.add_child(&rect);
    // The years.
    let mut years = HBoxContainer::new_alloc();
    let year = |w: u32| format!("{}", START_YEAR + (w / era_world::calendar::WEEKS) as i32);
    let (a, b) = (recs.first().map(|r| r.week).unwrap_or(0), recs.last().map(|r| r.week).unwrap_or(0));
    let mut spacer = Control::new_alloc();
    spacer.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
    years.add_child(&label(&year(a), 11));
    years.add_child(&spacer);
    years.add_child(&label(&year(b), 11));
    years.set_custom_minimum_size(Vector2::new(w as f32, 0.0));
    col.add_child(&years);
    col.upcast()
}

/// A table of label cells.
fn table(cols: i32, cells: &[String], size: i32) -> Gd<Control> {
    let mut g = GridContainer::new_alloc();
    g.set_columns(cols);
    g.add_theme_constant_override("h_separation", 18);
    g.add_theme_constant_override("v_separation", 2);
    for c in cells {
        if c.contains('[') {
            let mut r = rich(c, size);
            r.set_autowrap_mode(godot::classes::text_server::AutowrapMode::OFF);
            r.set_custom_minimum_size(Vector2::ZERO);
            g.add_child(&r);
        } else {
            g.add_child(&label(c, size));
        }
    }
    g.upcast()
}

fn heading(text: &str) -> Gd<Label> {
    label(text, 16)
}

fn pair(a: Gd<Control>, b: Gd<Control>) -> Gd<Control> {
    let mut h = HBoxContainer::new_alloc();
    h.add_theme_constant_override("separation", 20);
    h.add_child(&a);
    h.add_child(&b);
    h.upcast()
}

impl EraCity {
    pub(crate) fn build_reports(&mut self, root: &mut Gd<Control>) {
        let mut panel = PanelContainer::new_alloc();
        panel.set_anchors_preset(LayoutPreset::CENTER);
        panel.set_h_grow_direction(GrowDirection::BOTH);
        panel.set_v_grow_direction(GrowDirection::BOTH);
        panel.set_custom_minimum_size(Vector2::new(920.0, 700.0));
        panel.set_offset(godot::builtin::Side::LEFT, -460.0);
        panel.set_offset(godot::builtin::Side::RIGHT, 460.0);
        panel.set_offset(godot::builtin::Side::TOP, -360.0);
        panel.set_offset(godot::builtin::Side::BOTTOM, 340.0);
        let mut col = VBoxContainer::new_alloc();
        let mut head = HBoxContainer::new_alloc();
        let title = label("Town reports", 20);
        head.add_child(&title);
        let mut spacer = Control::new_alloc();
        spacer.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
        head.add_child(&spacer);
        let group = ButtonGroup::new_gd();
        for t in ["Last 10 years", "Since 1885"] {
            let mut b = toggle(t, Some(&group));
            b.set_focus_mode(godot::classes::control::FocusMode::NONE);
            head.add_child(&b);
            self.report_range.push(b);
        }
        self.report_range[0].set_pressed_no_signal(true);
        let mut close = Button::new_alloc();
        close.set_text("Close  F1");
        close.add_theme_font_size_override("font_size", 13);
        close.set_focus_mode(godot::classes::control::FocusMode::NONE);
        close.connect("pressed", &Callable::from_object_method(&self.to_gd(), "toggle_reports"));
        head.add_child(&close);
        col.add_child(&head);
        let mut tabs = TabContainer::new_alloc();
        tabs.set_v_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
        tabs.set_focus_mode(godot::classes::control::FocusMode::NONE);
        // Pages on the window's own paper, where the coloured text reads.
        let mut clear = godot::classes::StyleBoxFlat::new_gd();
        clear.set_bg_color(rgba(0.0, 0.0, 0.0, 0.0));
        clear.set_content_margin_all(6.0);
        tabs.add_theme_stylebox_override("panel", &clear);
        for (k, name) in PAGES.iter().enumerate() {
            let mut scroll = ScrollContainer::new_alloc();
            scroll.set_horizontal_scroll_mode(godot::classes::scroll_container::ScrollMode::DISABLED);
            let mut page = VBoxContainer::new_alloc();
            page.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
            page.add_theme_constant_override("separation", 10);
            scroll.add_child(&page);
            tabs.add_child(&scroll);
            tabs.set_tab_title(k as i32, *name);
            self.report_pages.push(page);
        }
        col.add_child(&tabs);
        panel.add_child(&col);
        panel.set_visible(false);
        root.add_child(&panel);
        self.report_title = Some(title);
        self.report_tabs = Some(tabs);
        self.reports = Some(panel);
    }

    pub(crate) fn reports_open(&self) -> bool {
        self.reports.as_ref().is_some_and(|p| p.is_visible())
    }

    pub(crate) fn show_reports(&mut self, on: bool) {
        if let Some(p) = self.reports.as_mut() {
            p.set_visible(on);
        }
        self.report_key = None;
    }

    pub(crate) fn show_report_page(&mut self, k: i32) {
        if let Some(t) = self.report_tabs.as_mut() {
            t.set_current_tab(k.clamp(0, PAGES.len() as i32 - 1));
        }
    }

    /// Each frame: rebuild the pages when a week has passed or the range changed.
    pub(crate) fn update_reports(&mut self) {
        if !self.reports_open() {
            return;
        }
        let all = self.report_range.get(1).is_some_and(|b| b.is_pressed());
        let Some(g) = self.free.as_ref() else { return };
        let key = (g.week, all, g.history.records.len());
        if self.report_key == Some(key) {
            return;
        }
        self.report_key = Some(key);
        let data = Data::of(g);
        let title = format!("Town reports: {}, {}", era_world::finance::month_name(g.week), era_name_at(g.week));
        let records = &g.history.records;
        let recs: &[Record] = &records[if all { 0 } else { records.len().saturating_sub(120) }..];
        let tl = timeline(g);
        let me = self.to_gd();
        let pages = [overview(&data, recs, &me), budget(&data, recs), people(recs), services(&data, recs, &me), tl, news(&data)];
        if let Some(t) = self.report_title.as_mut() {
            t.set_text(&title);
        }
        for (page, items) in self.report_pages.iter_mut().zip(pages) {
            for mut c in page.get_children().iter_shared() {
                page.remove_child(&c);
                c.queue_free();
            }
            for it in items {
                page.add_child(&it);
            }
        }
    }
}

/// The town's figures now (from the old side panel): how people get to
/// work, crime and fires, water, and what the services cost.
fn town_now(g: &Game) -> String {
    let st = &g.town.stats;
    let trips = (st.walk_trips + st.transit_trips + st.car_trips).max(1) as f32;
    let (water, sewers) = g.water_shares();
    let yf = g.year_f();
    format!(
        "Commutes: walk {:.0}%, streetcar {:.0}%, car {:.0}%; on average {} min. Car owners {:.0}%; freight by lorry {:.0}%\nCrime {:.0}%; fires {} ({} burned out). Piped water {:.0}%; sewers {:.0}%\nServices ${:.0} a month. Most people ever {}. Land: {} purchases",
        st.walk_trips as f32 / trips * 100.0,
        st.transit_trips as f32 / trips * 100.0,
        st.car_trips as f32 / trips * 100.0,
        era_world::route::show_minutes(st.avg_commute),
        era_world::era::car_share(yf) * 100.0,
        era_world::era::truck_share(yf) * 100.0,
        st.crime * 100.0,
        g.town.fires_total,
        g.town.burned_total,
        water * 100.0,
        sewers * 100.0,
        era_world::calendar::a_month(g.history.ledger.services),
        g.credit.peak_pop,
        g.land.bought,
    )
}

/// The news page: everything the town's log holds, latest first.
fn news(w: &Data) -> Vec<Gd<Control>> {
    let mut out: Vec<Gd<Control>> = vec![heading("The news, latest first").upcast()];
    if w.news.is_empty() {
        out.push(label("No news yet.", 13).upcast());
    }
    for n in &w.news {
        let mut l = label(n, 13);
        l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
        l.set_custom_minimum_size(Vector2::new(W_FULL as f32, 0.0));
        out.push(l.upcast());
    }
    out
}

/// "Rail era" from "RAIL ERA".
fn sentence_case(s: &str) -> String {
    let lower = s.to_lowercase();
    let mut c = lower.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// One decade on the timeline: the valley's picture, the year, the era
/// and how many lived there.
fn decade_card(px: &[u8], size: usize, year: &str, era: &str, pop: u32, change: Option<i64>) -> Gd<Control> {
    let mut col = VBoxContainer::new_alloc();
    col.add_theme_constant_override("separation", 1);
    let mut rect = TextureRect::new_alloc();
    rect.set_expand_mode(godot::classes::texture_rect::ExpandMode::IGNORE_SIZE);
    rect.set_stretch_mode(godot::classes::texture_rect::StretchMode::KEEP_ASPECT);
    rect.set_custom_minimum_size(Vector2::new(150.0, 150.0));
    rect.set_texture_filter(godot::classes::canvas_item::TextureFilter::NEAREST);
    if !px.is_empty()
        && let Some(img) = Image::create_from_data(size as i32, size as i32, false, godot::classes::image::Format::RGB8, &PackedByteArray::from(px))
        && let Some(t) = ImageTexture::create_from_image(&img)
    {
        rect.set_texture(&t);
    }
    col.add_child(&rect);
    col.add_child(&label(year, 15));
    col.add_child(&label(&sentence_case(era), 12));
    let change = match change {
        Some(d) if d > 0 => format!("  (+{d})"),
        Some(d) if d < 0 => format!("  (−{})", -d),
        _ => String::new(),
    };
    col.add_child(&label(&format!("{pop} people{change}"), 12));
    col.upcast()
}

/// The town decade by decade, from the pictures taken as each one began,
/// and the town now.
fn timeline(g: &Game) -> Vec<Gd<Control>> {
    let mut out: Vec<Gd<Control>> = vec![heading("The town, decade by decade").upcast()];
    let tl = &g.history.timeline;
    if tl.is_empty() {
        let next = (g.year() / 10 + 1) * 10;
        out.push(label(&format!("A picture of the valley is kept as each decade begins: the first in January {next}."), 13).upcast());
    }
    let mut grid = GridContainer::new_alloc();
    grid.set_columns(5);
    grid.add_theme_constant_override("h_separation", 14);
    grid.add_theme_constant_override("v_separation", 14);
    let mut prev: Option<u32> = None;
    for s in tl {
        let year = (START_YEAR + (s.week / era_world::calendar::WEEKS) as i32).to_string();
        grid.add_child(&decade_card(&s.rgb, SNAP_PX, &year, era_name_at(s.week), s.pop, prev.map(|p| s.pop as i64 - p as i64)));
        prev = Some(s.pop);
    }
    let pop = g.town.stats.pop;
    let now = format!("Now ({})", era_world::finance::month_name(g.week));
    grid.add_child(&decade_card(&g.valley_pixels(SNAP_PX), SNAP_PX, &now, era_name_at(g.week), pop, prev.map(|p| pop as i64 - p as i64)));
    out.push(grid.upcast());
    if !g.history.milestones.is_empty() {
        out.push(heading("Milestones reached").upcast());
        let mut list = String::new();
        for &(m, yr) in &g.history.milestones {
            list += &format!("[color=#2e7d32]★  {yr}[/color] — [b]{}[/b]: {}\n", m.name(), m.desc());
        }
        out.push(rich(list.trim_end(), 13).upcast());
    }
    out
}

fn overview(w: &Data, recs: &[Record], me: &Gd<EraCity>) -> Vec<Gd<Control>> {
    let mut out = Vec::new();
    let mut card = String::new();
    for (mark, text) in w.card.iter().cloned() {
        let (c, sym) = match mark {
            0 => ("#2e7d32", "●"),
            1 => ("#b26a00", "▲"),
            _ => ("#c62828", "■"),
        };
        // Behind the times: a click opens the public buildings.
        let text = if text.starts_with("Behind the times") { format!("[url=services]{text}[/url] [color=#5a6a90](see them)[/color]") } else { text };
        card += &format!("[color={c}]{sym}[/color]  {text}\n");
    }
    out.push(heading("How the town is doing").upcast());
    out.push(label(&w.town_now, 13).upcast());
    let mut lines = rich(card.trim_end(), 14);
    lines.connect("meta_clicked", &Callable::from_object_method(me, "report_link"));
    out.push(lines.upcast());
    if !w.needs.is_empty() {
        let total: usize = w.needs.iter().map(|&(_, n)| n).sum();
        let parts: Vec<String> = w.needs.iter().map(|&(k, n)| format!("{n} {}", k.label().to_lowercase())).collect();
        out.push(rich(&format!("[color=#b26a00]▲[/color]  [b]{total} buildings missing services:[/b] {}", parts.join(", ")), 13).upcast());
    }
    out.push(heading(&format!("Era milestones ({} of {})", w.milestones.len(), Milestone::ALL.len())).upcast());
    let mut ms = String::new();
    for m in Milestone::ALL {
        if let Some(&(_, yr)) = w.milestones.iter().find(|&&(k, _)| k == m) {
            ms += &format!("[color=#2e7d32]★[/color]  [b]{}[/b] ({yr}) — {}\n", m.name(), m.desc());
        } else {
            ms += &format!("[color=#888888]○  {} — {}[/color]\n", m.name(), m.desc());
        }
    }
    out.push(rich(ms.trim_end(), 13).upcast());
    out.push(pair(
        chart("People", &[line("residents", BLUE, recs, |r| r.pop as f32), line("jobs", AMBER, recs, |r| r.jobs as f32)], recs, count, W_HALF, 110),
        chart("Money", &[line("in hand", GREEN, recs, |r| r.money), line("bonds owed", RED, recs, |r| r.debt)], recs, money, W_HALF, 110),
    ));
    out.push(pair(
        chart("Trouble", &[smooth("jobless", RED, recs, |r| r.unemployment), line("vacant", AMBER, recs, |r| r.vacancy), line("crime", VIOLET, recs, |r| r.crime)], recs, pct, W_HALF, 110),
        chart("Upkeep", &[line("worn streets", RED, recs, |r| r.worn)], recs, pct, W_HALF, 110),
    ));
    out
}

fn budget(w: &Data, recs: &[Record]) -> Vec<Gd<Control>> {
    let mut out = Vec::new();
    let m = |x: f32| era_world::calendar::a_month(x as f64) as f32;
    out.push(chart("Each month", &[line("income", GREEN, recs, |r| m(r.income)), line("spending", RED, recs, |r| m(r.expenses))], recs, money, W_FULL, 150));
    out.push(chart("The town's money", &[line("in hand", GREEN, recs, |r| r.money), line("bonds owed", RED, recs, |r| r.debt)], recs, money, W_FULL, 120));
    // The books: last year in full, this year so far.
    let (this, last) = (&w.this, &w.last);
    let mut names: Vec<&'static str> = Vec::new();
    for (n, _) in last.lines().into_iter().chain(this.lines()) {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    let find = |l: &Ledger, n: &str| l.lines().into_iter().find(|x| x.0 == n).map(|x| x.1).unwrap_or(0.0);
    let months_in = w.months_in;
    let mut cells = vec!["[b]The books[/b]".to_string(), format!("[b]{}[/b]", w.year - 1), format!("[b]{} so far ({months_in} mo)[/b]", w.year)];
    for n in names {
        cells.push(n.to_string());
        for l in [last, this] {
            let v = find(l, n);
            cells.push(if v < 0.0 { format!("[color=#c62828]{}[/color]", money(v as f32)) } else { money(v as f32) });
        }
    }
    cells.push("[b]Operating net[/b]".into());
    for l in [last, this] {
        let v = (l.income() - l.expenses()) as f32;
        let c = if v < 0.0 { "#c62828" } else { "#2e7d32" };
        cells.push(format!("[b][color={c}]{}[/color][/b]", money(v)));
    }
    if w.capex_last >= 1.0 || w.capex_this >= 1.0 {
        cells.push("Capital spending".into());
        cells.push(money(-(w.capex_last as f32)));
        cells.push(money(-(w.capex_this as f32)));
    }
    out.push(table(3, &cells, 13));
    let tax_s = if (w.res_tax - w.biz_tax).abs() < 0.1 {
        format!("Tax {:.0}%", w.res_tax)
    } else {
        format!("Tax Homes {:.0}% / Biz {:.0}%", w.res_tax, w.biz_tax)
    };
    out.push(
        label(
            &format!(
                "{tax_s}  |  Safety {:.0}%  Civic {:.0}%  Works {:.0}%  Transit {:.0}%  |  Rating {} ({:.1}% APR), Debt {} ({:.0}% svc)",
                w.depts[0] * 100.0,
                w.depts[1] * 100.0,
                w.depts[2] * 100.0,
                w.depts[3] * 100.0,
                w.credit_grade,
                w.bond_apr,
                money(w.debt as f32),
                w.debt_service_ratio * 100.0,
            ),
            13,
        )
        .upcast(),
    );
    out
}

fn people(recs: &[Record]) -> Vec<Gd<Control>> {
    vec![
        chart("Homes and jobs", &[line("residents", BLUE, recs, |r| r.pop as f32), line("homes", GREEN, recs, |r| r.housing as f32), line("jobs", AMBER, recs, |r| r.jobs as f32)], recs, count, W_FULL, 140),
        chart("How people get to work", &[smooth("walk", GREEN, recs, |r| r.walk), smooth("streetcar", AMBER, recs, |r| r.transit), smooth("car", RED, recs, |r| r.car)], recs, pct, W_FULL, 110),
        pair(
            chart("Average commute", &[smooth("", BLUE, recs, |r| r.commute)], recs, minutes, W_HALF, 100),
            chart("Trouble", &[smooth("jobless", RED, recs, |r| r.unemployment), line("vacant", AMBER, recs, |r| r.vacancy), line("crime", VIOLET, recs, |r| r.crime)], recs, pct, W_HALF, 100),
        ),
    ]
}

fn services(w: &Data, recs: &[Record], me: &Gd<EraCity>) -> Vec<Gd<Control>> {
    let mut out = Vec::new();
    out.push(heading("Residents served").upcast());
    let bar = |v: f32| {
        let c = if v >= 0.75 { "#2e7d32" } else if v >= 0.4 { "#b26a00" } else { "#c62828" };
        let n = (v.clamp(0.0, 1.0) * 16.0).round() as usize;
        format!("[color={c}]{}[/color][color=#00000030]{}[/color]  {:.0}%", "█".repeat(n), "█".repeat(16 - n), v * 100.0)
    };
    let mut cells: Vec<String> = vec!["".into(), "[b]Reached[/b]".into(), "[b]Strength where reached[/b]".into()];
    for &(name, share, strength) in &w.coverage {
        cells.push(name.to_string());
        cells.push(bar(share));
        cells.push(if share > 0.0 { bar(strength) } else { "—".into() });
    }
    out.push(table(3, &cells, 13));
    out.push(heading("Buildings missing services").upcast());
    if w.needs.is_empty() {
        out.push(label("All buildings have the services they need.", 13).upcast());
    } else {
        let parts: Vec<String> = w.needs.iter().map(|&(k, n)| format!("[b]{n}[/b] {}", k.label().to_lowercase())).collect();
        out.push(rich(&parts.join("   •   "), 13).upcast());
    }
    out.push(heading("Public buildings").upcast());
    let rows = &w.rows;
    if rows.is_empty() {
        out.push(label("None yet.", 13).upcast());
    } else {
        // Upgrade all: as far as the money goes, a month of costs kept.
        let p = w.plan;
        if p.all == 0 {
            out.push(rich("[color=#2e7d32]●[/color]  Every public building is up to date.", 13).upcast());
        } else {
            let mut row = HBoxContainer::new_alloc();
            row.add_theme_constant_override("separation", 12);
            let mut b = Button::new_alloc();
            b.set_text(&if p.can == p.all {
                format!("Upgrade all {}: ${:.0}", p.all, p.cost)
            } else if p.can == 0 {
                format!("Upgrade all {}: ${:.0}", p.all, p.total)
            } else {
                format!("Upgrade {} of {}: ${:.0}", p.can, p.all, p.cost)
            });
            b.add_theme_font_size_override("font_size", 14);
            b.set_focus_mode(godot::classes::control::FocusMode::NONE);
            b.set_disabled(p.can == 0);
            b.set_tooltip_text("Brings public buildings up to date, crowded stations and the furthest behind first, as far as the money goes. It keeps about a month of the town's costs in hand and never borrows.");
            b.connect("pressed", &Callable::from_object_method(me, "upgrade_all_services"));
            row.add_child(&b);
            let note = if p.can == p.all {
                format!("Leaves at least ${:.0} in hand (about a month of costs).", w.keep)
            } else if p.can == 0 {
                format!("All {} would cost ${:.0}; there isn't enough to start and keep ${:.0} in hand (about a month of costs).", p.all, p.total, w.keep)
            } else {
                format!("All {} would cost ${:.0}; this much leaves ${:.0} in hand (about a month of costs).", p.all, p.total, w.keep)
            };
            let mut l = label(&note, 12);
            l.set_v_size_flags(godot::classes::control::SizeFlags::SHRINK_CENTER);
            row.add_child(&l);
            out.push(row.upcast());
        }
        let mut grid = GridContainer::new_alloc();
        grid.set_columns(6);
        grid.add_theme_constant_override("h_separation", 14);
        grid.add_theme_constant_override("v_separation", 2);
        for h in ["Building", "Runs on", "Up to date?", "", "Wear", "Staff"] {
            grid.add_child(&rich(&format!("[b]{h}[/b]"), 12));
        }
        for r in rows {
            // The name: a click looks at it and opens its card.
            let mut name = godot::classes::LinkButton::new_alloc();
            name.set_text(&r.name);
            name.add_theme_font_size_override("font_size", 12);
            name.set_focus_mode(godot::classes::control::FocusMode::NONE);
            name.set_tooltip_text("Look at it");
            name.add_theme_color_override("font_color", Color::from_rgba(0.17, 0.31, 0.56, 1.0));
            name.add_theme_color_override("font_hover_color", Color::from_rgba(0.08, 0.2, 0.45, 1.0));
            name.add_theme_color_override("font_pressed_color", Color::from_rgba(0.08, 0.2, 0.45, 1.0));
            name.connect("pressed", &Callable::from_object_method(me, "look_at_service").bind(&[Variant::from(r.k as i32)]));
            grid.add_child(&name);
            grid.add_child(&label(if r.tech.is_empty() { "—" } else { r.tech }, 12));
            let state = match (r.crowded, r.behind) {
                (true, 0) => "[color=#c62828]crowded: build another along the line[/color]".to_string(),
                (true, _) => "[color=#c62828]crowded: expand it[/color]".to_string(),
                (false, 0) => "yes".to_string(),
                (false, 1) => "[color=#b26a00]one era behind[/color]".to_string(),
                (false, n) => format!("[color=#c62828]{n} eras behind[/color]"),
            };
            let mut st = rich(&state, 12);
            st.set_autowrap_mode(godot::classes::text_server::AutowrapMode::OFF);
            st.set_custom_minimum_size(Vector2::ZERO);
            grid.add_child(&st);
            match &r.offer {
                Some((what, why)) => {
                    let mut b = Button::new_alloc();
                    let cost = what.rsplit(", ").next().filter(|c| c.starts_with('$')).unwrap_or("");
                    b.set_text(&format!("Upgrade {cost}"));
                    b.add_theme_font_size_override("font_size", 12);
                    b.set_focus_mode(godot::classes::control::FocusMode::NONE);
                    b.set_tooltip_text(&match why {
                        Some(why) => format!("{what}\n{why}"),
                        None => what.clone(),
                    });
                    b.set_disabled(why.is_some());
                    b.connect("pressed", &Callable::from_object_method(me, "upgrade_service").bind(&[Variant::from(r.k as i32)]));
                    grid.add_child(&b);
                }
                None => grid.add_child(&label("", 12)),
            }
            grid.add_child(&rich(&if r.wear > 0.5 { format!("[color=#c62828]{:.0}%[/color]", r.wear * 100.0) } else { format!("{:.0}%", r.wear * 100.0) }, 12));
            grid.add_child(&rich(
                &if r.wanted == 0 {
                    "—".into()
                } else if r.staff < r.wanted / 2 {
                    format!("[color=#c62828]{}/{}[/color]", r.staff, r.wanted)
                } else {
                    format!("{}/{}", r.staff, r.wanted)
                },
                12,
            ));
        }
        out.push(grid.upcast());
    }
    out.push(pair(
        chart("Streets badly worn", &[line("", RED, recs, |r| r.worn)], recs, pct, W_HALF, 100),
        chart("Work waiting", &[line("repairs", RED, recs, |r| r.backlog), line("modernising", VIOLET, recs, |r| r.behind)], recs, money, W_HALF, 100),
    ));
    out
}
