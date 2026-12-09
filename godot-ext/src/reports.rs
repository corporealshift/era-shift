//! The reports window (F1): the town's report card, its budget over time,
//! its people and its services. Rebuilt once a month while it is open.

use super::*;
use era_sim::reports::{Mark, Record};
use godot::classes::{Image, ImageTexture, RichTextLabel, ScrollContainer, TabContainer, TextureRect};

/// What the pages show, from the tile game or the free world.
struct Data {
    card: Vec<(Mark, String)>,
    year: i32,
    months_in: u32,
    last: finance::Ledger,
    this: finance::Ledger,
    tax_pct: f32,
    service_budget: f32,
    debt: f64,
    coverage: Vec<(&'static str, f32, f32)>,
    /// (name and place, runs on, eras behind, wear, staff, wanted)
    rows: Vec<(String, &'static str, u8, f32, u16, u16)>,
}

impl Data {
    fn of_world(w: &World) -> Data {
        let y = (w.year() - START_YEAR).max(0) as usize;
        let book = |k: Option<usize>| k.and_then(|k| w.books.get(k)).cloned().unwrap_or_default();
        Data {
            card: w.report_card(),
            year: w.year(),
            months_in: w.month % 12 + 1,
            last: book(y.checked_sub(1)),
            this: book(Some(y)),
            tax_pct: w.tax * 100.0,
            service_budget: w.service_budget,
            debt: w.debt(),
            coverage: w.coverage_shares(),
            rows: w
                .service_rows()
                .into_iter()
                .map(|r| {
                    let (x, y) = (r.anchor % W, r.anchor / W);
                    (format!("{} ({},{})", r.kind.name(), x as i64 - OX as i64, y as i64 - OY as i64), r.tech, r.behind, r.wear, r.staff, r.wanted)
                })
                .collect(),
        }
    }

    fn of_free(g: &era_world::game::Game) -> Data {
        let ledger = |l: &era_world::records::Ledger| finance::Ledger {
            homes: l.homes,
            business: l.business,
            produce: l.produce,
            fares: l.fares,
            enterprise: l.enterprise,
            grants: l.grants,
            streets: l.streets,
            railway: l.railway,
            tramways: l.tramways,
            services: l.services,
            repairs: l.repairs,
            municipal: l.municipal,
            bonds: l.bonds,
            overdraft: l.overdraft,
        };
        let y = (g.month / 12) as usize;
        let book = |k: Option<usize>| k.and_then(|k| g.history.books.get(k)).map(ledger).unwrap_or_default();
        let mark = |m: u8| match m {
            0 => Mark::Good,
            1 => Mark::Warn,
            _ => Mark::Bad,
        };
        Data {
            card: g.report_card().into_iter().map(|(m, t)| (mark(m), t)).collect(),
            year: g.year(),
            months_in: g.month % 12 + 1,
            last: book(y.checked_sub(1)),
            this: book(Some(y)),
            tax_pct: g.town.tax_pct,
            service_budget: g.town.service_budget,
            debt: g.debt(),
            coverage: g.coverage_shares(),
            rows: g.service_rows().into_iter().map(|r| (r.name, r.tech, r.behind, r.wear, r.staff, r.wanted)).collect(),
        }
    }
}

/// The free world's records as the tile game's.
fn free_records(g: &era_world::game::Game) -> Vec<Record> {
    g.history
        .records
        .iter()
        .map(|r| Record {
            month: r.month,
            pop: r.pop,
            jobs: r.jobs,
            housing: r.housing,
            money: r.money,
            income: r.income,
            expenses: r.expenses,
            unemployment: r.unemployment,
            vacancy: r.vacancy,
            crime: r.crime,
            commute: r.commute,
            walk: r.walk,
            transit: r.transit,
            car: r.car,
            worn: r.worn,
            backlog: r.backlog,
            behind: r.behind,
            debt: r.debt,
        })
        .collect()
}

const PAGES: [&str; 5] = ["Overview", "Budget", "People", "Services", "Timeline"];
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
    format!("{v:.0} min")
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
        if r.month % 120 == 0 {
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
    let year = |m: u32| format!("{}", START_YEAR + (m / 12) as i32);
    let (a, b) = (recs.first().map(|r| r.month).unwrap_or(0), recs.last().map(|r| r.month).unwrap_or(0));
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
        // Left of centre, clear of the side panel.
        panel.set_offset(godot::builtin::Side::LEFT, -640.0);
        panel.set_offset(godot::builtin::Side::RIGHT, 280.0);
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

    /// Each frame: rebuild the pages when a month has passed or the range changed.
    pub(crate) fn update_reports(&mut self) {
        if !self.reports_open() {
            return;
        }
        let all = self.report_range.get(1).is_some_and(|b| b.is_pressed());
        let key = match self.free.as_ref() {
            Some(g) => (g.month, all, g.history.records.len() + 1_000_000),
            None => (self.world.month, all, self.world.records.len()),
        };
        if self.report_key == Some(key) {
            return;
        }
        self.report_key = Some(key);
        let (records, data, title) = match self.free.as_ref() {
            Some(g) => (free_records(g), Data::of_free(g), format!("Town reports: {}, {}", era_world::finance::month_name(g.month), era_name_at(g.month))),
            None => {
                let w = &self.world;
                (w.records.clone(), Data::of_world(w), format!("Town reports: {}, {}", w.month_name(w.month), w.era_name()))
            }
        };
        let recs: &[Record] = &records[if all { 0 } else { records.len().saturating_sub(120) }..];
        let tl = match self.free.as_ref() {
            Some(_) => vec![heading("The town, decade by decade").upcast(), label("The decade pictures aren't kept in the free world yet.", 13).upcast()],
            None => timeline(&self.world),
        };
        let pages = [overview(&data, recs), budget(&data, recs), people(recs), services(&data, recs), tl];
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
fn timeline(w: &World) -> Vec<Gd<Control>> {
    let mut out: Vec<Gd<Control>> = vec![heading("The town, decade by decade").upcast()];
    if w.timeline.is_empty() {
        let next = (w.year() / 10 + 1) * 10;
        out.push(label(&format!("A picture of the valley is kept as each decade begins: the first in January {next}."), 13).upcast());
    }
    let mut grid = GridContainer::new_alloc();
    grid.set_columns(5);
    grid.add_theme_constant_override("h_separation", 14);
    grid.add_theme_constant_override("v_separation", 14);
    let mut prev: Option<u32> = None;
    for s in &w.timeline {
        let year = (START_YEAR + (s.month / 12) as i32).to_string();
        grid.add_child(&decade_card(&s.pixels(), s.size as usize, &year, era_name_at(s.month), s.pop, prev.map(|p| s.pop as i64 - p as i64)));
        prev = Some(s.pop);
    }
    let pop = w.population();
    let now = format!("Now ({} {})", w.month_name(w.month), w.year());
    grid.add_child(&decade_card(&era_sim::reports::valley_pixels(w), VW, &now, w.era_name(), pop, prev.map(|p| pop as i64 - p as i64)));
    out.push(grid.upcast());
    out
}

fn overview(w: &Data, recs: &[Record]) -> Vec<Gd<Control>> {
    let mut out = Vec::new();
    let mut card = String::new();
    for (mark, text) in w.card.iter().cloned() {
        let (c, sym) = match mark {
            Mark::Good => ("#2e7d32", "●"),
            Mark::Warn => ("#b26a00", "▲"),
            Mark::Bad => ("#c62828", "■"),
        };
        card += &format!("[color={c}]{sym}[/color]  {text}\n");
    }
    out.push(heading("How the town is doing").upcast());
    out.push(rich(card.trim_end(), 14).upcast());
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
    out.push(chart("Each month", &[line("income", GREEN, recs, |r| r.income), line("spending", RED, recs, |r| r.expenses)], recs, money, W_FULL, 150));
    out.push(chart("The town's money", &[line("in hand", GREEN, recs, |r| r.money), line("bonds owed", RED, recs, |r| r.debt)], recs, money, W_FULL, 120));
    // The books: last year in full, this year so far.
    let (this, last) = (&w.this, &w.last);
    let mut names: Vec<&'static str> = Vec::new();
    for (n, _) in last.lines().into_iter().chain(this.lines()) {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    let find = |l: &finance::Ledger, n: &str| l.lines().into_iter().find(|x| x.0 == n).map(|x| x.1).unwrap_or(0.0);
    let months_in = w.months_in;
    let mut cells = vec!["[b]The books[/b]".to_string(), format!("[b]{}[/b]", w.year - 1), format!("[b]{} so far ({months_in} mo)[/b]", w.year)];
    for n in names {
        cells.push(n.to_string());
        for l in [last, this] {
            let v = find(l, n);
            cells.push(if v < 0.0 { format!("[color=#c62828]{}[/color]", money(v as f32)) } else { money(v as f32) });
        }
    }
    cells.push("[b]Net[/b]".into());
    for l in [last, this] {
        let v = (l.income() - l.expenses()) as f32;
        let c = if v < 0.0 { "#c62828" } else { "#2e7d32" };
        cells.push(format!("[b][color={c}]{}[/color][/b]", money(v)));
    }
    out.push(table(3, &cells, 13));
    out.push(
        label(
            &format!(
                "Tax {:.0}%, services funded at {:.0}%, bonds owed {}.",
                w.tax_pct,
                w.service_budget * 100.0,
                money(w.debt as f32)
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

fn services(w: &Data, recs: &[Record]) -> Vec<Gd<Control>> {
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
    out.push(heading("Public buildings").upcast());
    let rows = &w.rows;
    if rows.is_empty() {
        out.push(label("None yet.", 13).upcast());
    } else {
        let mut cells: Vec<String> = ["[b]Building[/b]", "[b]Runs on[/b]", "[b]Up to date?[/b]", "[b]Wear[/b]", "[b]Staff[/b]"].iter().map(|s| s.to_string()).collect();
        for &(ref name, tech, behind, wear, staff, wanted) in rows {
            cells.push(name.clone());
            cells.push(if tech.is_empty() { "—".into() } else { tech.to_string() });
            cells.push(match behind {
                0 => "yes".into(),
                1 => "[color=#b26a00]one era behind[/color]".into(),
                n => format!("[color=#c62828]{n} eras behind[/color]"),
            });
            cells.push(if wear > 0.5 { format!("[color=#c62828]{:.0}%[/color]", wear * 100.0) } else { format!("{:.0}%", wear * 100.0) });
            cells.push(if wanted == 0 {
                "—".into()
            } else if staff < wanted / 2 {
                format!("[color=#c62828]{staff}/{wanted}[/color]")
            } else {
                format!("{staff}/{wanted}")
            });
        }
        out.push(table(5, &cells, 12));
    }
    out.push(pair(
        chart("Streets badly worn", &[line("", RED, recs, |r| r.worn)], recs, pct, W_HALF, 100),
        chart("Work waiting", &[line("repairs", RED, recs, |r| r.backlog), line("modernising", VIOLET, recs, |r| r.behind)], recs, money, W_HALF, 100),
    ));
    out
}
