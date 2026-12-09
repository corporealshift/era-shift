//! Godot 4 front end for Era Shift.
//!
//! One node, `EraCity`, does everything: it owns the sim, builds the 3D scene
//! (terrain, instanced buildings and vehicles, sky, sun with shadows), the
//! orbit camera and the HUD, and handles input. Keeping it in Rust means the
//! compiler checks it; the Godot project only has to instance this node.

use std::collections::HashMap;

use era_art::mesh::Mesh as ArtMesh;
use era_art::{Model, Overlay, SceneState, Traffic, terrain};
use era_sim::*;
mod icons;
mod menu;
mod reports;
mod free_ui;
mod saves_ui;
mod dsp;
mod music;
mod settings;
mod sound;
use godot::classes::base_material_3d::{CullMode, Flags, Transparency};
use godot::classes::control::{GrowDirection, LayoutPreset, MouseFilter};
use godot::classes::environment::{AmbientSource, BgMode, ToneMapper};
use godot::classes::light_3d::Param;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    ArrayMesh, AudioStreamGenerator, AudioStreamGeneratorPlayback, AudioStreamPlayer, Button, ButtonGroup, Camera3D, CanvasLayer, Control, DirectionalLight3D, Environment, GridContainer,
    HBoxContainer, INode3D, InputEvent, InputEventKey, InputEventMouseButton, InputEventMouseMotion, Label,
    MeshInstance3D, MultiMesh, MultiMeshInstance3D, Os, PanelContainer, ProceduralSkyMaterial, Sky, StandardMaterial3D,
    VBoxContainer, WorldEnvironment,
};
use godot::global::{Key, MouseButton};
use godot::prelude::*;

struct EraShiftExtension;

#[gdextension]
unsafe impl ExtensionLibrary for EraShiftExtension {}

const WATER_SHADER: &str = r#"
shader_type spatial;
render_mode specular_schlick_ggx;

float wave(vec2 p, float t) {
    return sin(p.x * 1.3 + p.y * 0.4 + t * 1.1) * 0.45 + sin(p.y * 1.9 - p.x * 0.7 - t * 0.8) * 0.35
         + sin((p.x - p.y) * 4.3 + t * 1.9) * 0.12 + sin((p.x * 0.6 + p.y) * 7.1 - t * 2.3) * 0.08;
}

void fragment() {
    vec2 p = (INV_VIEW_MATRIX * vec4(VERTEX, 1.0)).xz;
    float t = TIME;
    float e = 0.05;
    float h = wave(p, t);
    vec3 n = normalize(vec3(h - wave(p + vec2(e, 0.0), t), e * 9.0, h - wave(p + vec2(0.0, e), t)));
    NORMAL = normalize((VIEW_MATRIX * vec4(n, 0.0)).xyz);
    float sparkle = smoothstep(0.75, 1.0, wave(p * 2.7, t * 1.3));
    ALBEDO = mix(vec3(0.03, 0.13, 0.24), vec3(0.08, 0.24, 0.36), 0.5 + 0.5 * h) + sparkle * 0.04;
    ROUGHNESS = 0.3;
    METALLIC = 0.0;
    SPECULAR = 0.35;
}
"#;

/// Keyboard shortcut for each tool, in `Tool::ALL` order.
/// Width of a demand meter bar.
const DEMAND_W: f32 = 44.0;

const TOOL_KEYS: [Key; 27] = [
    Key::KEY_1,
    Key::KEY_2,
    Key::KEY_3,
    Key::KEY_4,
    Key::KEY_5,
    Key::KEY_6,
    Key::KEY_7,
    Key::KEY_8,
    Key::KEY_9,
    Key::KEY_0,
    Key::MINUS,
    Key::Z,
    Key::X,
    Key::C,
    Key::V,
    Key::B,
    Key::N,
    Key::M,
    Key::L,
    Key::G,
    Key::F,
    Key::J,
    Key::K,
    Key::SEMICOLON,
    Key::APOSTROPHE,
    Key::SLASH,
    Key::EQUAL,
];
const TOOL_LABELS: [&str; 27] = [
    "1 Road", "2 Rail", "3 Depot", "4 Streetcar", "5 Homes", "6 Industry", "7 Shops", "8 Bulldoze", "9 Widen",
    "0 Parking", "- Unrail", "Z Police", "X Fire", "C School", "V College", "B Port", "N Park", "M Hospital", "L Levee", "G Water", "F Farms", "J Land", "K Mall", "; Sewer", "' Sewage", "/ Elevator", "= Expressway",
];
/// A shop's name as it goes on a board `aspect` times as wide as tall: on
/// two lines, broken at the space nearest the middle, when one line would
/// make the letters much smaller than two.
fn sign_lines(name: &str, aspect: f32) -> String {
    let n = name.chars().count();
    let one = (aspect / (0.68 * n as f32)).min(0.62);
    let best = name.char_indices().filter(|&(_, c)| c == ' ').min_by_key(|&(i, _)| (i as i32 - n as i32 / 2).abs());
    let Some((i, _)) = best else { return name.to_string() };
    let (a, b) = (&name[..i], &name[i + 1..]);
    let m = a.chars().count().max(b.chars().count());
    let two = (aspect / (0.68 * m as f32)).min(0.62 / 2.05);
    if two > one * 1.2 { format!("{a}\n{b}") } else { name.to_string() }
}

/// Minimap size in pixels.
const MINIMAP_PX: usize = 192;

/// The minimap's picture of the land and town (RGBA8, MINIMAP_PX square).
fn minimap_pixels(w: &World) -> Vec<u8> {
    let mut px = vec![0u8; MINIMAP_PX * MINIMAP_PX * 4];
    for j in 0..MINIMAP_PX {
        for i in 0..MINIMAP_PX {
            let (x, y) = (i * W / MINIMAP_PX, j * H / MINIMAP_PX);
            let o = (j * MINIMAP_PX + i) * 4;
            px[o..o + 3].copy_from_slice(&era_sim::reports::map_colour(w, x, y));
            px[o + 3] = 255;
        }
    }
    px
}


/// The free world's minimap: the ground by height and woods, water, the
/// plots by zone, services, and the ways over them; land the town doesn't
/// own dimmer.
fn free_minimap_pixels(g: &era_world::game::Game) -> Vec<u8> {
    use era_world::geom::*;
    let n = MINIMAP_PX;
    let s = era_world::SIZE[0] / n as f32;
    let at = |i: usize, j: usize| [(i as f32 + 0.5) * s, (j as f32 + 0.5) * s];
    let mut c = vec![[0.0f32; 3]; n * n];
    for j in 0..n {
        for i in 0..n {
            let p = at(i, j);
            c[j * n + i] = if g.map.wet(p) {
                [0.24, 0.45, 0.70]
            } else {
                let h = ((g.map.height(p) - era_world::water::SHORE) / 3.0).clamp(0.0, 1.0);
                let f = g.map.ground.woods.sample(p).clamp(0.0, 1.0);
                let gr = [0.46 + 0.2 * h, 0.62 + 0.12 * h, 0.36 + 0.15 * h];
                [gr[0] * (1.0 - 0.45 * f), gr[1] * (1.0 - 0.3 * f), gr[2] * (1.0 - 0.45 * f)]
            };
        }
    }
    // Fill a polygon's pixels.
    let fill = |c: &mut Vec<[f32; 3]>, poly: &[P], col: [f32; 3]| {
        let (mut lo, mut hi) = (poly[0], poly[0]);
        for q in poly {
            lo = [lo[0].min(q[0]), lo[1].min(q[1])];
            hi = [hi[0].max(q[0]), hi[1].max(q[1])];
        }
        let (i0, i1) = ((lo[0] / s).floor().max(0.0) as usize, ((hi[0] / s).ceil() as usize).min(n - 1));
        let (j0, j1) = ((lo[1] / s).floor().max(0.0) as usize, ((hi[1] / s).ceil() as usize).min(n - 1));
        for j in j0..=j1 {
            for i in i0..=i1 {
                if era_world::plots::inside(poly, at(i, j)) {
                    c[j * n + i] = col;
                }
            }
        }
    };
    use era_world::plots::Zone;
    for p in &g.plots {
        let Some(z) = p.zone.or(p.building.map(|b| b.kind.zone())) else { continue };
        let base = match z {
            Zone::Res => [0.86, 0.78, 0.56],
            Zone::Ind => [0.58, 0.46, 0.40],
            Zone::Com => [0.46, 0.62, 0.82],
            Zone::Farm => [0.78, 0.72, 0.36],
        };
        let col = if p.parking { [0.42, 0.42, 0.44] } else if p.building.is_some() { base } else { base.map(|v| v * 0.75 + 0.1) };
        fill(&mut c, &p.poly, col);
    }
    for sv in &g.services {
        fill(&mut c, &sv.corners, [0.80, 0.30, 0.28]);
    }
    for (k, sg) in g.net.segs.iter().enumerate() {
        let col = match sg.way {
            era_world::net::Way::Rail => [0.30, 0.24, 0.20],
            _ if sg.tram => [0.78, 0.55, 0.45],
            w if w.lanes() >= 2 => [0.72, 0.72, 0.70],
            _ => [0.58, 0.56, 0.52],
        };
        let bz = g.net.bez(k);
        let steps = (length(&bz) / (0.5 * s)).ceil().max(1.0) as usize;
        for t in 0..=steps {
            let p = eval(&bz, t as f32 / steps as f32);
            let (i, j) = ((p[0] / s) as usize, (p[1] / s) as usize);
            if i < n && j < n {
                c[j * n + i] = col;
            }
        }
    }
    let mut px = vec![0u8; n * n * 4];
    for j in 0..n {
        for i in 0..n {
            let dim = if g.owns(at(i, j)) { 1.0 } else { 0.55 };
            let o = (j * n + i) * 4;
            for q in 0..3 {
                px[o + q] = (c[j * n + i][q].clamp(0.0, 1.0) * dim * 255.0) as u8;
            }
            px[o + 3] = 255;
        }
    }
    px
}

/// A one-pixel line on the minimap, clipped to it.
fn draw_line(px: &mut [u8], a: (f32, f32), b: (f32, f32), c: [u8; 4]) {
    let n = ((b.0 - a.0).abs().max((b.1 - a.1).abs()).ceil() as usize).clamp(1, 4000);
    for k in 0..=n {
        let t = k as f32 / n as f32;
        let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        if x >= 0.0 && y >= 0.0 && (x as usize) < MINIMAP_PX && (y as usize) < MINIMAP_PX {
            let o = (y as usize * MINIMAP_PX + x as usize) * 4;
            px[o..o + 4].copy_from_slice(&c);
        }
    }
}

/// The toolbar's groups, by index into `Tool::ALL`.
const TOOL_GROUPS: [(&str, &[usize]); 4] = [
    ("Build", &[0, 1, 2, 3, 8, 26, 9, 18, 21]),
    ("Zone", &[4, 5, 6, 20, 25]),
    ("Services", &[11, 12, 13, 14, 17, 16, 15, 19, 23, 24, 22]),
    ("Clear", &[7, 10]),
];
const OVERLAY_KEYS: [Key; 13] = [Key::Q, Key::W, Key::E, Key::R, Key::T, Key::Y, Key::U, Key::I, Key::O, Key::P, Key::A, Key::S, Key::D];

/// `--water` (screenshots): build a waterworks near the middle of town once
/// it can be afforded, and bring it up to date as new technology arrives.
fn water_policy(w: &mut World) {
    let existing: Vec<usize> = (0..N).filter(|&i| w.tiles[i].kind == Kind::Service(SKind::Waterworks)).collect();
    if existing.is_empty() && w.money > 2500.0 {
        let spot = (0..N)
            .filter(|&i| w.plan(Tool::Service(SKind::Waterworks), &[i]).note.is_none())
            .min_by_key(|&i| ((i % W) as i32 - (OX + 32) as i32).pow(2) + ((i / W) as i32 - (OY + 32) as i32).pow(2));
        if let Some(i) = spot {
            w.apply(Tool::Service(SKind::Waterworks), &[i]);
            godot_print!("[water] waterworks at ({},{}) in {}", i % W, i / W, w.year());
        }
    }
    for i in existing {
        if w.tiles[i].tech < w.tech_for(SKind::Waterworks) && w.money > 3000.0 {
            w.apply(Tool::Service(SKind::Waterworks), &[i]);
            godot_print!("[water] upgraded to tech {} in {}", w.tiles[i].tech, w.year());
        }
    }
}

fn v3(p: [f32; 3]) -> Vector3 {
    Vector3::new(p[0], p[1], p[2])
}

/// Convert an art mesh into a Godot ArrayMesh. Godot treats clockwise
/// triangles as front faces, so the winding is reversed.
fn to_array_mesh(m: &ArtMesh) -> Gd<ArrayMesh> {
    let verts: PackedVector3Array = m.positions.iter().map(|p| v3(*p)).collect();
    let normals: PackedVector3Array = m.normals.iter().map(|n| v3(*n)).collect();
    let colors: PackedColorArray = m.colors.iter().map(|c| Color::from_rgba(c[0], c[1], c[2], c[3])).collect();
    // Each run of glass vertices (a window pane) gets its own random seed in
    // UV.x, so the shader can light windows one by one at night.
    let mut run = 0u32;
    let mut prev_glass = false;
    let uvs: PackedVector2Array = m
        .colors
        .iter()
        .map(|c| {
            let glass = era_art::mesh::code_of(*c) == era_art::mesh::mat::GLASS;
            if glass && !prev_glass {
                run += 1;
            }
            prev_glass = glass;
            let seed = if glass { ((run as f32) * 0.618_034).fract() } else { 0.0 };
            Vector2::new(seed, 0.0)
        })
        .collect();
    let mut idx: Vec<i32> = Vec::with_capacity(m.indices.len());
    for t in m.indices.chunks(3) {
        idx.extend_from_slice(&[t[0] as i32, t[2] as i32, t[1] as i32]);
    }
    let indices = PackedInt32Array::from(idx.as_slice());
    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
    arrays.set(ArrayType::NORMAL.ord() as usize, &normals.to_variant());
    arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
    arrays.set(ArrayType::TEX_UV.ord() as usize, &uvs.to_variant());
    arrays.set(ArrayType::INDEX.ord() as usize, &indices.to_variant());
    let mut mesh = ArrayMesh::new_gd();
    if !m.indices.is_empty() {
        mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays.upcast_any_array());
    }
    mesh
}

fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color::from_rgba(r, g, b, a)
}

fn style(bg: Color, border: Color, width: i32, radius: i32, margin: f32) -> Gd<godot::classes::StyleBoxFlat> {
    let mut sb = godot::classes::StyleBoxFlat::new_gd();
    sb.set_bg_color(bg);
    sb.set_border_color(border);
    sb.set_border_width_all(width);
    sb.set_corner_radius_all(radius);
    sb.set_content_margin_all(margin);
    sb
}

/// HUD theme in the style of the era: walnut and brass for the rail era,
/// charcoal, chrome and teal for the motor age. Serif type throughout.
/// The side panel's budget block: last month's books by line, the debt,
/// and the levers.
fn budget_text(w: &World) -> String {
    let l = &w.ledger;
    let mut s = format!("Budget: {} in, {} out a month (trend {:+.0})\n", finance::dollars(l.income()), finance::dollars(l.expenses()), w.trend());
    let lines = l.lines();
    let (inc, out): (Vec<_>, Vec<_>) = lines.iter().partition(|(_, v)| *v > 0.0);
    let fmt = |v: &[&(&str, f64)]| v.iter().map(|(n, v)| format!("{n} {:.0}", v.abs())).collect::<Vec<_>>().join(", ");
    if !inc.is_empty() {
        s += &format!("  In: {}\n", fmt(&inc));
    }
    if !out.is_empty() {
        s += &format!("  Out: {}\n", fmt(&out));
    }
    s += &format!("Tax {:.0}%", w.tax_pct());
    if (w.tax_felt() - w.tax_pct()).abs() >= 0.3 {
        s += &format!(" (felt as {:.1}%)", w.tax_felt());
    }
    s += &format!("   Services {:.0}%", w.service_budget * 100.0);
    s += &format!("\nBonds owed {} of {}", finance::dollars(w.debt()), finance::dollars(w.credit_limit()));
    if w.bond_refused().is_none() {
        s += &format!("  (next: ${:.0}/mo at {:.1}%)", w.bond_payment(), finance::bond_rate(w.year_f()) * 100.0);
    }
    match w.alarm() {
        finance::Alarm::Notice => {
            s += &format!(
                "\nCREDITORS' NOTICE: {} months to get back above -${:.0}",
                w.notice_left().unwrap_or(0),
                -INSOLVENT_AT
            )
        }
        finance::Alarm::InTheRed => s += &format!("\nOverdrawn: 1% a month interest; notice at -${:.0}", -INSOLVENT_AT),
        finance::Alarm::Falling => s += &format!("\nThe money runs out in about {:.0} months", w.months_to_broke().unwrap_or(0.0).ceil()),
        finance::Alarm::Fine => {}
    }
    s
}

/// The UI's colours for one era. Everything the theme draws comes from
/// here (icons are drawn white and tinted by `text` / `ink`), so a new
/// look is a new palette. The eras run from aged paper and brass to a
/// clean dark modern look.
#[derive(Clone)]
struct UiPalette {
    /// Panel background.
    panel: Color,
    /// Panel and button borders.
    edge: Color,
    /// Button face.
    button: Color,
    /// Pressed button face (the selected tool).
    accent: Color,
    /// Text and icons on the accent.
    ink: Color,
    /// Text and icons elsewhere.
    text: Color,
    /// Warnings (money running low) and alarms (overdrawn, creditors).
    warn: Color,
    danger: Color,
    /// Drop shadow under label text (transparent on light panels).
    shadow: Color,
    fonts: &'static [&'static str],
    weight: i32,
    /// Corner radius and border width.
    radius: i32,
    border: i32,
    /// The title card shown when the era begins: title and subtitle.
    card: (&'static str, &'static str),
}

const SERIF: &[&str] = &["Noto Serif", "DejaVu Serif", "Liberation Serif", "serif"];
const SANS: &[&str] = &["Noto Sans", "DejaVu Sans", "Liberation Sans", "sans-serif"];

/// The palette for era number `k` (see `ui_era`).
fn palette(k: usize) -> UiPalette {
    match k {
        // Rail era: cream paper, brass borders, serif type, dark brown ink.
        0 => UiPalette {
            panel: rgba(0.93, 0.88, 0.76, 0.96),
            edge: rgba(0.64, 0.48, 0.20, 1.0),
            button: rgba(0.88, 0.81, 0.66, 1.0),
            accent: rgba(0.70, 0.52, 0.22, 1.0),
            ink: rgba(0.13, 0.08, 0.03, 1.0),
            text: rgba(0.24, 0.15, 0.07, 1.0),
            warn: rgba(0.66, 0.38, 0.0, 1.0),
            danger: rgba(0.70, 0.10, 0.06, 1.0),
            shadow: rgba(0.0, 0.0, 0.0, 0.0),
            fonts: SERIF,
            weight: 400,
            radius: 3,
            border: 2,
            card: ("The Rail Era", "The railway has come to the valley"),
        },
        // Motor age: cleaner ivory and black, deco teal, sans-serif.
        1 => UiPalette {
            panel: rgba(0.95, 0.94, 0.90, 0.95),
            edge: rgba(0.18, 0.20, 0.20, 1.0),
            button: rgba(0.87, 0.87, 0.83, 1.0),
            accent: rgba(0.10, 0.42, 0.40, 1.0),
            ink: rgba(0.97, 0.97, 0.94, 1.0),
            text: rgba(0.11, 0.12, 0.12, 1.0),
            warn: rgba(0.70, 0.42, 0.0, 1.0),
            danger: rgba(0.74, 0.08, 0.06, 1.0),
            shadow: rgba(0.0, 0.0, 0.0, 0.0),
            fonts: SANS,
            weight: 500,
            radius: 2,
            border: 2,
            card: ("The Motor Age", "Cars crowd the streets; trucks take the freight"),
        },
        // Postwar: mid-century slate with an orange highlight.
        2 => UiPalette {
            panel: rgba(0.27, 0.31, 0.35, 0.94),
            edge: rgba(0.50, 0.56, 0.62, 1.0),
            button: rgba(0.35, 0.40, 0.45, 1.0),
            accent: rgba(0.90, 0.56, 0.22, 1.0),
            ink: rgba(0.10, 0.07, 0.04, 1.0),
            text: rgba(0.95, 0.95, 0.92, 1.0),
            warn: rgba(1.0, 0.78, 0.35, 1.0),
            danger: rgba(1.0, 0.45, 0.40, 1.0),
            shadow: rgba(0.0, 0.0, 0.0, 0.35),
            fonts: SANS,
            weight: 500,
            radius: 5,
            border: 1,
            card: ("The Postwar Boom", "Families want houses, cars and highways"),
        },
        // 1970s: chocolate brown, harvest gold and avocado, rounded.
        3 => UiPalette {
            panel: rgba(0.27, 0.19, 0.13, 0.95),
            edge: rgba(0.55, 0.52, 0.22, 1.0),
            button: rgba(0.36, 0.26, 0.17, 1.0),
            accent: rgba(0.86, 0.62, 0.16, 1.0),
            ink: rgba(0.16, 0.09, 0.04, 1.0),
            text: rgba(0.96, 0.90, 0.78, 1.0),
            warn: rgba(1.0, 0.72, 0.30, 1.0),
            danger: rgba(1.0, 0.45, 0.35, 1.0),
            shadow: rgba(0.0, 0.0, 0.0, 0.35),
            fonts: SANS,
            weight: 600,
            radius: 9,
            border: 2,
            card: ("The Modern City", "Renewal, freeways and the suburbs"),
        },
        // 1980s and 1990s: pale grey, teal edges, hot-pink highlight, square.
        4 => UiPalette {
            panel: rgba(0.92, 0.92, 0.94, 0.95),
            edge: rgba(0.05, 0.58, 0.60, 1.0),
            button: rgba(0.84, 0.85, 0.89, 1.0),
            accent: rgba(0.88, 0.22, 0.52, 1.0),
            ink: rgba(1.0, 1.0, 1.0, 1.0),
            text: rgba(0.13, 0.12, 0.24, 1.0),
            warn: rgba(0.78, 0.42, 0.0, 1.0),
            danger: rgba(0.80, 0.06, 0.10, 1.0),
            shadow: rgba(0.0, 0.0, 0.0, 0.0),
            fonts: SANS,
            weight: 700,
            radius: 0,
            border: 2,
            card: ("The Edge City", "Malls, office parks and the bypass"),
        },
        // 2000s and 2010s: clean dark slate with a blue highlight.
        _ => UiPalette {
            panel: rgba(0.10, 0.12, 0.15, 0.94),
            edge: rgba(0.22, 0.26, 0.31, 1.0),
            button: rgba(0.16, 0.19, 0.23, 1.0),
            accent: rgba(0.24, 0.52, 0.95, 1.0),
            ink: rgba(1.0, 1.0, 1.0, 1.0),
            text: rgba(0.88, 0.91, 0.95, 1.0),
            warn: rgba(1.0, 0.75, 0.30, 1.0),
            danger: rgba(1.0, 0.42, 0.40, 1.0),
            shadow: rgba(0.0, 0.0, 0.0, 0.4),
            fonts: SANS,
            weight: 400,
            radius: 6,
            border: 1,
            card: ("The Return to Town", "Online shopping, dead malls and walkable centres"),
        },
    }
}

/// Which UI palette the world is in.
fn ui_era(w: &World) -> usize {
    w.era() as usize
}

/// A tool's icon as a texture (white, tinted by the theme).
fn tool_icon(k: usize) -> Gd<godot::classes::ImageTexture> {
    let px = icons::draw(k, [1.0, 1.0, 1.0, 1.0], [1.0, 1.0, 1.0, 0.55]);
    let img = godot::classes::Image::create_from_data(
        icons::SIZE as i32,
        icons::SIZE as i32,
        false,
        godot::classes::image::Format::RGBA8,
        &PackedByteArray::from(px.as_slice()),
    )
    .expect("icon image");
    godot::classes::ImageTexture::create_from_image(&img).expect("icon texture")
}

fn era_theme(k: usize) -> Gd<godot::classes::Theme> {
    let p = palette(k);
    let mut theme = godot::classes::Theme::new_gd();
    let mut font = godot::classes::SystemFont::new_gd();
    let names: PackedStringArray = p.fonts.iter().map(|s| GString::from(*s)).collect();
    font.set_font_names(&names);
    font.set_font_weight(p.weight);
    theme.set_default_font(&font);
    theme.set_default_font_size(15);
    let UiPalette { panel, edge, button, accent, ink, text, shadow, radius, border, .. } = p;
    theme.set_stylebox("panel", "PanelContainer", &style(panel, edge, border, radius + 2, 8.0));
    theme.set_stylebox("normal", "Button", &style(button, edge.lerp(button, 0.45), 1, radius, 5.0));
    theme.set_stylebox("hover", "Button", &style(button.lerp(accent, 0.25), edge, 1, radius, 5.0));
    theme.set_stylebox("pressed", "Button", &style(accent, edge, 1, radius, 5.0));
    theme.set_stylebox("hover_pressed", "Button", &style(accent.lerp(button, 0.15), edge, 1, radius, 5.0));
    theme.set_stylebox("disabled", "Button", &style(button.lerp(panel, 0.6), edge.lerp(panel, 0.6), 1, radius, 5.0));
    theme.set_stylebox("focus", "Button", &godot::classes::StyleBoxEmpty::new_gd());
    for name in ["font_color", "font_hover_color", "font_focus_color"] {
        theme.set_color(name, "Button", text);
    }
    theme.set_color("font_pressed_color", "Button", ink);
    theme.set_color("font_hover_pressed_color", "Button", ink);
    theme.set_color("font_disabled_color", "Button", text.lerp(panel, 0.55));
    for name in ["icon_normal_color", "icon_hover_color", "icon_focus_color"] {
        theme.set_color(name, "Button", text);
    }
    theme.set_color("icon_pressed_color", "Button", ink);
    theme.set_color("icon_hover_pressed_color", "Button", ink);
    theme.set_color("icon_disabled_color", "Button", text.lerp(panel, 0.55));
    theme.set_color("font_color", "Label", text);
    theme.set_color("default_color", "RichTextLabel", text);
    theme.set_color("font_shadow_color", "Label", shadow);
    theme.set_constant("shadow_offset_x", "Label", 1);
    theme.set_constant("shadow_offset_y", "Label", 1);
    theme.set_constant("separation", "HBoxContainer", 4);
    theme.set_constant("separation", "VBoxContainer", 6);
    theme.set_stylebox("panel", "TooltipPanel", &style(panel, edge, 1, radius, 6.0));
    // Side panel section headers: flat, in the text colour open or shut.
    theme.set_type_variation("SectionHead", "Button");
    for name in ["font_color", "font_hover_color", "font_pressed_color", "font_hover_pressed_color", "font_focus_color"] {
        theme.set_color(name, "SectionHead", text);
    }
    theme.set_color("font_color", "TooltipLabel", text);
    theme
}

/// The textured surface shader shared by the ground and every model.
fn surface_material() -> Gd<godot::classes::ShaderMaterial> {
    let mut shader = godot::classes::Shader::new_gd();
    shader.set_code(include_str!("surface.gdshader"));
    let mut mat = godot::classes::ShaderMaterial::new_gd();
    mat.set_shader(&shader);
    mat
}

fn vertex_color_material() -> Gd<StandardMaterial3D> {
    let mut mat = StandardMaterial3D::new_gd();
    mat.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
    // The art palette is authored in sRGB.
    mat.set_flag(Flags::SRGB_VERTEX_COLOR, true);
    mat.set_cull_mode(CullMode::DISABLED);
    mat.set_roughness(0.9);
    mat
}

fn count_lots(w: &World) -> usize {
    w.tiles.iter().filter(|t| t.kind == Kind::Lot(Zone::Res)).count()
}

fn label(text: &str, size: i32) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.add_theme_font_size_override("font_size", size);
    l
}

fn toggle(text: &str, group: Option<&Gd<ButtonGroup>>) -> Gd<Button> {
    let mut b = Button::new_alloc();
    b.set_text(text);
    b.set_toggle_mode(true);
    // Keys belong to the game: Enter must not press a clicked button again.
    b.set_focus_mode(godot::classes::control::FocusMode::NONE);
    b.add_theme_font_size_override("font_size", 13);
    if let Some(g) = group {
        b.set_button_group(g);
    }
    b
}

#[derive(GodotClass)]
#[class(base = Node3D)]
pub struct EraCity {
    base: Base<Node3D>,
    world: World,
    scene: SceneState,
    traffic: Traffic,
    clock: f32,
    acc: f32,
    speed: u32,
    tool: Tool,
    overlay: Overlay,
    demo: bool,
    reached_1930: bool,
    // camera
    camera: Option<Gd<Camera3D>>,
    target: Vector3,
    yaw: f32,
    pitch: f32,
    dist: f32,
    /// When the last building-finished chime played (clock seconds).
    last_chime: f32,
    orbiting: bool,
    panning: bool,
    // scene nodes
    material: Option<Gd<godot::classes::ShaderMaterial>>,
    terrain_node: Option<Gd<MeshInstance3D>>,
    terrain_key: Option<(u32, Overlay, usize)>,
    highlight: Option<Gd<MeshInstance3D>>,
    multis: HashMap<Model, Gd<MultiMesh>>,
    // input
    drag: Option<(usize, usize)>,
    hover: Option<(usize, usize)>,
    // ui
    hud: Option<Gd<Label>>,
    info: Option<Gd<Label>>,
    hover_info: Option<Gd<Label>>,
    log: Option<Gd<Label>>,
    tip: Option<Gd<Label>>,
    toast: Option<Gd<Label>>,
    toast_panel: Option<Gd<PanelContainer>>,
    toast_left: f32,
    tool_buttons: Vec<Gd<Button>>,
    overlay_buttons: Vec<Gd<Button>>,
    speed_buttons: Vec<Gd<Button>>,
    // screenshots: (frames left, path)
    shot: Option<(u32, String)>,
    /// Photo mode (F12): frames to wait with the HUD hidden, then the file.
    photo: Option<(u32, String)>,
    /// `--orbit x,z,dist`: the tour slowly circles this valley point instead.
    orbit: Option<(f32, f32, f32)>,
    // --selftest: frame counter of the scripted input run
    selftest: Option<u32>,
    // a scripted run: saves go to a temporary folder
    scripted: bool,
    // the slot F5 writes to (the one this town was saved to or loaded from)
    slot: Option<era_sim::saves::Slot>,
    // the month the town was last saved, autosaves included
    saved_month: Option<u32>,
    autosave_t: f32,
    autosave_job: Option<std::thread::JoinHandle<Result<String, String>>>,
    saves_panel: Option<Gd<PanelContainer>>,
    saves_rows: Option<Gd<VBoxContainer>>,
    confirm: Option<saves_ui::Pending>,
    confirm_panel: Option<Gd<PanelContainer>>,
    confirm_label: Option<Gd<Label>>,
    confirm_yes_button: Option<Gd<Button>>,
    menu_panel: Option<Gd<PanelContainer>>,
    menu_resume_button: Option<Gd<Button>>,
    menu_continue_button: Option<Gd<Button>>,
    menu_seed: Option<Gd<godot::classes::LineEdit>>,
    // the speed before Esc opened the menu
    menu_speed: u32,
    // a game is under way (the menu offers Resume rather than Continue)
    in_game: bool,
    help_panel: Option<Gd<PanelContainer>>,
    tutorial_panel: Option<Gd<PanelContainer>>,
    tutorial_labels: Vec<Gd<Label>>,
    tutorial_skip: Option<Gd<Button>>,
    // the tutorial step on screen
    tutorial: Option<usize>,
    // connected streets when the tutorial began
    tutorial_base: usize,
    // the game being started (perhaps after a confirm) wants the tutorial
    pending_tutorial: bool,
    undo_button: Option<Gd<Button>>,
    // selftest: home lots before Ctrl+Z
    undo_lots: usize,
    // the demand meter's bars, and when it was last read
    demand_fills: Vec<Gd<godot::classes::ColorRect>>,
    demand_t: f32,
    // --tutorial-run: frame counter, and where it put the depot
    tutorial_run: Option<u32>,
    tutorial_spot: usize,
    tutorial_side: i32,
    gallery: bool,
    /// `--free`: the free world of stage 3 (no tiles), shown instead of the
    /// tile town while it is being built; the point under the cursor.
    free: Option<era_world::game::Game>,
    free_hover: Option<[f32; 2]>,
    free_trees: Vec<era_art::Instance>,
    free_drawn: Option<u64>,
    /// The free world's drawing tool: the way it lays, raised or not,
    /// bulldozing, and the points of the way being drawn (its start and,
    /// with shift, a bend).
    free_way: era_world::net::Way,
    free_raised: bool,
    free_dozer: bool,
    /// The streetcar tool: click a road to lay track (or take it up).
    free_tram: bool,
    /// The overlay shown over the free world (O cycles), and what it was drawn for.
    free_overlay: Overlay,
    free_overlay_key: Option<(Overlay, u32, u64)>,
    /// The sewer or levee tool.
    free_line: Option<free_ui::FreeAct>,
    /// The parking tool: click a plot to make it a lot.
    free_parking: bool,
    free_pts: Vec<[f32; 2]>,
    free_traffic: era_art::freetraffic::FreeTraffic,
    /// `--free-selftest`: the frame of the scripted free-world run, and
    /// what it has seen (segments, money) at each step.
    free_selftest: Option<u32>,
    /// The zoning tool: Some(zone) zones, Some(None) unzones; painting
    /// while the button is held.
    free_zone: Option<Option<era_world::plots::Zone>>,
    /// The service tool (B cycles through them).
    free_service: Option<era_world::services::Service>,
    free_bar: Option<Gd<PanelContainer>>,
    free_buttons: Vec<(Gd<Button>, free_ui::FreeAct)>,
    free_button_last: Option<usize>,
    free_raised_button: Option<Gd<Button>>,
    free_raised_last: bool,
    free_speed_buttons: Vec<Gd<Button>>,
    free_speed_last: Option<usize>,
    free_last_month: Option<era_world::sim::Stats>,
    free_painting: bool,
    free_plots_key: Option<u64>,
    free_trees_zoned: usize,
    free_seen: Vec<(usize, f64, usize, usize)>,
    /// `--later`: the later-decade building looks side by side.
    later_gallery: bool,
    /// `--dense`: the townhouses, garden apartments, towers and offices.
    dense_gallery: bool,
    /// Game speed during `--tour` (1 normally).
    tour_speed: u32,
    /// `--variants L`: every shape variant of every building type at level L.
    variants: Option<u8>,
    /// `--tour`: seconds into a scripted camera flight (for recording video).
    tour: Option<f32>,
    // The camera as drawn (target, yaw, pitch, distance), easing towards
    // the fields the controls set.
    cam_shown: Option<(Vector3, f32, f32, f32)>,
    /// Road tool draws raised roads (Page Up / Page Down).
    elevated: bool,
    ui_root: Option<Gd<Control>>,
    offer_panel: Option<Gd<PanelContainer>>,
    /// The reports window (F1) and its parts.
    reports: Option<Gd<PanelContainer>>,
    report_tabs: Option<Gd<godot::classes::TabContainer>>,
    report_title: Option<Gd<Label>>,
    report_pages: Vec<Gd<VBoxContainer>>,
    report_range: Vec<Gd<Button>>,
    report_key: Option<(u32, bool, usize)>,
    offer_labels: Vec<Gd<Label>>,
    synth: sound::Synth,
    audio: Option<Gd<AudioStreamGeneratorPlayback>>,
    settings: settings::Settings,
    sound_widgets: Option<(Gd<godot::classes::CheckButton>, Gd<godot::classes::HSlider>, Gd<godot::classes::CheckButton>, Gd<godot::classes::HSlider>)>,
    /// The money warning last shown (see `finance::Alarm`).
    alarm_seen: finance::Alarm,
    budget_label: Option<Gd<Label>>,
    /// `--preview`: hold the staged drag (the mouse doesn't move it).
    keep_preview: bool,
    burning_before: usize,
    side: Option<Gd<PanelContainer>>,
    /// The era whose palette the UI wears (see `ui_era`).
    ui_era: usize,
    /// The era title card: seconds into it (None when not showing).
    era_card_t: Option<f32>,
    era_card: Option<Gd<PanelContainer>>,
    era_card_labels: Vec<Gd<Label>>,
    era_fade: Option<Gd<godot::classes::ColorRect>>,
    /// Collapsible side panel sections: header button, content, title.
    sections: Vec<(Gd<Button>, Gd<Control>, &'static str)>,
    bottom_bar: Option<Gd<PanelContainer>>,
    tip_panel: Option<Gd<PanelContainer>>,
    /// The mouse has moved (edge scrolling waits for it, so scripted
    /// screenshots don't drift).
    mouse_seen: Option<Vector2>,
    mouse_moved: bool,
    minimap: Option<Gd<godot::classes::TextureRect>>,
    minimap_panel: Option<Gd<PanelContainer>>,
    minimap_tex: Option<Gd<godot::classes::ImageTexture>>,
    /// The minimap's land and town, before the view outline (RGBA8).
    minimap_base: Vec<u8>,
    minimap_key: Option<(u32, usize)>,
    /// Land the town doesn't own, shaded; and the ownership it was built for.
    unowned_node: Option<Gd<MeshInstance3D>>,
    owned_key: Option<Vec<bool>>,
    /// Time of day in hours, and whether it runs (K toggles).
    tod: f32,
    day_cycle: bool,
    sun: Option<Gd<DirectionalLight3D>>,
    env: Option<Gd<Environment>>,
    sky_mat: Option<Gd<ProceduralSkyMaterial>>,
    smoke_mat: Option<Gd<godot::classes::ShaderMaterial>>,
    /// Lettering on the shop signs nearest the camera, and a frame counter
    /// to refresh it now and then.
    sign_labels: Vec<Gd<godot::classes::Label3D>>,
    sign_tick: u32,
    lamps_on: f32,
}

#[godot_api]
impl INode3D for EraCity {
    fn init(base: Base<Node3D>) -> Self {
        EraCity {
            base,
            world: World::new(1885),
            scene: SceneState::new(),
            traffic: Traffic::new(7),
            clock: 0.0,
            acc: 0.0,
            speed: 0,
            tool: Tool::Road,
            overlay: Overlay::None,
            demo: false,
            reached_1930: false,
            camera: None,
            target: Vector3::new(OX as f32 + 32.0, 0.0, OY as f32 + 34.0),
            yaw: 0.6,
            pitch: 0.85,
            dist: 40.0,
            last_chime: 0.0,
            orbiting: false,
            panning: false,
            material: None,
            terrain_node: None,
            terrain_key: None,
            highlight: None,
            multis: HashMap::new(),
            drag: None,
            hover: None,
            hud: None,
            info: None,
            hover_info: None,
            log: None,
            tip: None,
            toast: None,
            toast_panel: None,
            toast_left: 0.0,
            tool_buttons: Vec::new(),
            overlay_buttons: Vec::new(),
            speed_buttons: Vec::new(),
            shot: None,
            photo: None,
            selftest: None,
            scripted: false,
            slot: None,
            saved_month: None,
            autosave_t: 0.0,
            autosave_job: None,
            saves_panel: None,
            saves_rows: None,
            confirm: None,
            confirm_panel: None,
            confirm_label: None,
            confirm_yes_button: None,
            menu_panel: None,
            menu_resume_button: None,
            menu_continue_button: None,
            menu_seed: None,
            menu_speed: 1,
            in_game: false,
            help_panel: None,
            tutorial_panel: None,
            tutorial_labels: Vec::new(),
            tutorial_skip: None,
            tutorial: None,
            tutorial_base: 0,
            pending_tutorial: false,
            undo_button: None,
            undo_lots: 0,
            demand_fills: Vec::new(),
            demand_t: 0.0,
            tutorial_run: None,
            tutorial_spot: 0,
            tutorial_side: 1,
            orbit: None,
            gallery: false,
            free: None,
            free_hover: None,
            free_trees: Vec::new(),
            free_drawn: None,
            free_way: era_world::net::Way::Street,
            free_raised: false,
            free_dozer: false,
            free_tram: false,
            free_overlay: Overlay::None,
            free_overlay_key: None,
            free_line: None,
            free_parking: false,
            free_pts: Vec::new(),
            free_traffic: era_art::freetraffic::FreeTraffic::new(7),
            free_selftest: None,
            free_zone: None,
            free_service: None,
            free_bar: None,
            free_buttons: Vec::new(),
            free_button_last: None,
            free_raised_button: None,
            free_raised_last: false,
            free_speed_buttons: Vec::new(),
            free_speed_last: None,
            free_last_month: None,
            free_painting: false,
            free_plots_key: None,
            free_trees_zoned: 0,
            free_seen: Vec::new(),
            later_gallery: false,
            dense_gallery: false,
            tour_speed: 1,
            variants: None,
            tour: None,
            cam_shown: None,
            elevated: false,
            ui_root: None,
            offer_panel: None,
            reports: None,
            report_tabs: None,
            report_title: None,
            report_pages: Vec::new(),
            report_range: Vec::new(),
            report_key: None,
            offer_labels: Vec::new(),
            synth: sound::Synth::new(),
            audio: None,
            settings: settings::Settings::load(),
            sound_widgets: None,
            alarm_seen: finance::Alarm::Fine,
            budget_label: None,
            keep_preview: false,
            burning_before: 0,
            side: None,
            ui_era: 0,
            era_card_t: None,
            era_card: None,
            era_card_labels: Vec::new(),
            era_fade: None,
            sections: Vec::new(),
            bottom_bar: None,
            tip_panel: None,
            mouse_seen: None,
            mouse_moved: false,
            minimap: None,
            minimap_panel: None,
            minimap_tex: None,
            minimap_base: Vec::new(),
            minimap_key: None,
            unowned_node: None,
            owned_key: None,
            tod: 11.0,
            day_cycle: true,
            sun: None,
            env: None,
            sky_mat: None,
            smoke_mat: None,
            sign_labels: Vec::new(),
            sign_tick: 0,
            lamps_on: 0.0,
        }
    }

    fn ready(&mut self) {
        self.build_environment();
        self.build_scene_nodes();
        self.build_ui();
        self.build_audio();
        // Command line after `--`: --demo, --seed N, --skip-to YEAR, --overlay N, --shot file.png, --view yaw,pitch,dist,x,z
        let args: Vec<String> = Os::singleton().get_cmdline_user_args().as_slice().iter().map(|s| s.to_string()).collect();
        let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
        // Scripted runs (selftest, screenshots, videos) save to a throwaway
        // folder, never over the player's towns, and don't autosave.
        const SCRIPTED: [&str; 11] = ["--load", "--selftest", "--shot", "--gallery", "--later-gallery", "--later", "--dense", "--variants", "--orbit", "--tour", "--tutorial-run"];
        if args.iter().any(|a| SCRIPTED.contains(&a.as_str())) {
            self.scripted = true;
            World::redirect_saves(std::env::temp_dir().join(format!("era-shift-scripted-{}", std::process::id())));
        }
        // A new valley every game unless a seed is given.
        let clock_seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64 % 1_000_000).unwrap_or(1885);
        let demo = args.iter().any(|a| a == "--demo");
        // The demo is the scripted classic town: same every time.
        let seed = arg("--seed").and_then(|s| s.parse().ok()).unwrap_or(if demo { 1885 } else { clock_seed });
        self.new_game(seed, args.iter().any(|a| a == "--demo"));
        // --free: a free-world valley for this seed (stage 3), or the one
        // in a free-world save given to --load; --save-free PATH saves it.
        // On this branch a plain launch (no flags) is the free world, the
        // last one saved if there is one; the tile game wants a flag
        // (--tiles, or any other).
        let plain = !args.iter().any(|a| a.starts_with("--"));
        let free_save = arg("--load")
            .and_then(|p| std::fs::read(p).ok())
            .or_else(|| plain.then(|| std::fs::read(free_ui::free_save_path()).ok()).flatten())
            .filter(|b| b.starts_with(b"ERA-SHIFT FREE"));
        if args.iter().any(|a| a == "--free-selftest") {
            self.free_selftest = Some(0);
            self.scripted = true;
        }
        if plain || args.iter().any(|a| a == "--free" || a == "--free-selftest") || free_save.is_some() {
            let mut map = match free_save.as_deref().map(era_world::game::Game::decode) {
                Some(Ok(m)) => m,
                Some(Err(e)) => {
                    godot_print!("[free] --load: {e}");
                    era_world::game::Game::new(seed as u64)
                }
                None => era_world::game::Game::new(seed as u64),
            };
            // --ways "way:x0,z0[,bx,bz],x1,z1[,r];...": build ways (valley
            // coordinates; r: raised), with money enough, for screenshots.
            // Shot towns are laid out over the whole map.
            if arg("--ways").is_some() || args.iter().any(|a| a == "--own-all") {
                map.own_all();
            }
            if let Some(spec) = arg("--ways") {
                map.money = map.money.max(1e6);
                if let Some(y) = arg("--year").and_then(|y| y.parse::<i32>().ok()) {
                    map.month = ((y - era_world::game::START_YEAR).max(0) * 12) as u32;
                }
                for part in spec.split(';') {
                    let Some((w, rest)) = part.split_once(':') else { continue };
                    let way = era_world::net::Way::ALL.into_iter().find(|x| x.name().to_lowercase().starts_with(&w.to_lowercase())).unwrap_or(era_world::net::Way::Street);
                    let mut v: Vec<&str> = rest.split(',').collect();
                    let raised = v.last() == Some(&"r");
                    if raised {
                        v.pop();
                    }
                    let n: Vec<f32> = v.iter().filter_map(|x| x.trim().parse().ok()).collect();
                    let pt = |k: usize| [n[k] + OX as f32, n[k + 1] + OY as f32];
                    let b = match n.len() {
                        4 => era_world::geom::straight(pt(0), pt(2)),
                        6 => era_world::geom::bent(pt(0), pt(2), pt(4)),
                        _ => continue,
                    };
                    let p = map.build_way(&b, way, raised);
                    godot_print!("[free] {} {:?}: ${:.0} {:?}", way.name(), n, p.cost, p.problem);
                }
            }
            // --zone "homes:x,z;shops:x,z": zone the whole street side of the
            // plot at each point; --grow N: then let N months pass.
            if let Some(spec) = arg("--zone") {
                for part in spec.split(';') {
                    let Some((z, rest)) = part.split_once(':') else { continue };
                    let zone = era_world::plots::Zone::ALL.into_iter().find(|x| x.name().to_lowercase().starts_with(&z.to_lowercase()));
                    let n: Vec<f32> = rest.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if n.len() != 2 {
                        continue;
                    }
                    let at = [n[0] + OX as f32, n[1] + OY as f32];
                    match map.plot_at(at) {
                        Some(k) => {
                            let (c, cost) = map.zone_side(k, zone);
                            godot_print!("[free] zoned {c} plots {:?} at {n:?}: ${cost:.0}", zone);
                        }
                        None => godot_print!("[free] no plot at {n:?}"),
                    }
                }
            }
            // --zone-area "homes:x0,z0,x1,z1;...": zone every plot whose
            // centre lies in the rectangle (valley coordinates).
            if let Some(spec) = arg("--zone-area") {
                for part in spec.split(';') {
                    let Some((z, rest)) = part.split_once(':') else { continue };
                    let zone = era_world::plots::Zone::ALL.into_iter().find(|x| x.name().to_lowercase().starts_with(&z.to_lowercase()));
                    let n: Vec<f32> = rest.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if n.len() != 4 {
                        continue;
                    }
                    let (x0, x1) = (n[0].min(n[2]) + OX as f32, n[0].max(n[2]) + OX as f32);
                    let (z0, z1) = (n[1].min(n[3]) + OY as f32, n[1].max(n[3]) + OY as f32);
                    let ks: Vec<usize> = (0..map.plots.len()).filter(|&k| {
                        let c = map.plots[k].centre;
                        c[0] >= x0 && c[0] <= x1 && c[1] >= z0 && c[1] <= z1
                    }).collect();
                    let done = ks.into_iter().filter(|&k| map.zone_plot(k, zone).is_some()).count();
                    godot_print!("[free] zoned {done} plots {:?} in {n:?}", zone);
                }
            }
            // --parking "x,z;x,z": parking lots on the plots at each point
            // (shots may lay them before the motor age).
            if let Some(spec) = arg("--parking") {
                let y = map.month;
                map.month = map.month.max(((era_world::era::SHIFT_YEAR - era_world::game::START_YEAR) * 12) as u32);
                let mut laid = 0;
                for part in spec.split(';') {
                    let n: Vec<f32> = part.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if n.len() == 2
                        && let Some(k) = map.plot_at([n[0] + OX as f32, n[1] + OY as f32])
                        && map.make_parking(k).is_ok()
                    {
                        laid += 1;
                    }
                }
                map.month = y;
                godot_print!("[free] laid {laid} parking lots");
            }
            // --lay-sewers "x,z;..": sewers under the road at each point;
            // --lay-levees "x0,z0,x1,z1;..": levees.
            if let Some(spec) = arg("--lay-sewers") {
                let n = spec.split(';').filter(|part| {
                    let n: Vec<f32> = part.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    n.len() == 2 && map.lay_sewer([n[0] + OX as f32, n[1] + OY as f32]).is_ok()
                }).count();
                godot_print!("[free] laid sewers under {n} stretches");
            }
            if let Some(spec) = arg("--lay-levees") {
                for part in spec.split(';') {
                    let n: Vec<f32> = part.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if n.len() == 4 {
                        let r = map.build_levee([n[0] + OX as f32, n[1] + OY as f32], [n[2] + OX as f32, n[3] + OY as f32]);
                        godot_print!("[free] levee {n:?}: {r:?}");
                    }
                }
            }
            // --trams "x,z;x,z": lay streetcar track on the road at each
            // point.
            if let Some(spec) = arg("--trams") {
                let mut laid = 0;
                for part in spec.split(';') {
                    let n: Vec<f32> = part.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if n.len() == 2 && map.toggle_tram([n[0] + OX as f32, n[1] + OY as f32]).is_ok() {
                        laid += 1;
                    }
                }
                godot_print!("[free] laid streetcar track on {laid} stretches");
            }
            // --services "school:x,z;park:x,z": build services beside the
            // road nearest each point.
            if let Some(spec) = arg("--services") {
                for part in spec.split(';') {
                    let Some((k, rest)) = part.split_once(':') else { continue };
                    let Some(kind) = era_world::services::Service::ALL.into_iter().find(|x| x.name().to_lowercase().split(' ').any(|w| w.starts_with(&k.to_lowercase()))) else { continue };
                    let n: Vec<f32> = rest.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if n.len() == 2 {
                        // (Shots may place what the date hasn't unlocked yet.)
                        let (y, fire) = (map.month, map.town.fire_unlocked);
                        map.month = map.month.max(15 * 12);
                        map.town.fire_unlocked = true;
                        let r = map.build_service(kind, [n[0] + OX as f32, n[1] + OY as f32]);
                        (map.month, map.town.fire_unlocked) = (y, fire);
                        godot_print!("[free] {} at {n:?}: {r:?}", kind.name());
                    }
                }
            }
            if let Some(months) = arg("--grow").and_then(|m| m.parse::<u32>().ok()) {
                // --keep-up Y: from year Y, pave every street with the best
                // surface and refit the services each January, as a careful
                // player would (paid for).
                let keep_up = arg("--keep-up").and_then(|y| y.parse::<i32>().ok());
                // --later "Y:kind:x,z;..": place a service once year Y comes.
                let mut later: Vec<(i32, era_world::services::Service, era_world::geom::P)> = arg("--later")
                    .map(|spec| {
                        spec.split(';')
                            .filter_map(|part| {
                                let mut it = part.splitn(3, ':');
                                let y: i32 = it.next()?.trim().parse().ok()?;
                                let k = it.next()?.to_lowercase();
                                let kind = era_world::services::Service::ALL.into_iter().find(|x| x.name().to_lowercase().split(' ').any(|w| w.starts_with(&k)))?;
                                let n: Vec<f32> = it.next()?.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                                (n.len() == 2).then(|| (y, kind, [n[0] + OX as f32, n[1] + OY as f32]))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let accept = std::env::args().any(|a| a == "--accept-offers");
                for _ in 0..months {
                    if accept && map.offers.open.is_some() {
                        map.accept_offer();
                        godot_print!("[free] {}", map.log.last().cloned().unwrap_or_default());
                    }
                    later.retain(|&(y, kind, p)| {
                        if map.year() < y {
                            return true;
                        }
                        let r = map.build_service(kind, p);
                        godot_print!("[free] {} in {}: {r:?}", kind.name(), map.year());
                        false
                    });
                    if let Some(ky) = keep_up
                        && map.year() >= ky
                        && map.month % 12 == 0
                    {
                        let want = era_world::modern::surface_in(map.year());
                        let fix: Vec<era_world::geom::P> = (0..map.net.segs.len())
                            .filter(|&s| map.net.segs[s].way.is_road() && !map.net.segs[s].county && map.net.segs[s].surface() < want)
                            .map(|s| era_world::geom::eval(&map.net.bez(s), 0.5))
                            .collect();
                        for p in fix {
                            let _ = map.pave(p);
                        }
                        for k in 0..map.services.len() {
                            let _ = map.modernise(k);
                        }
                    }
                    self.free_last_month = Some(map.month_tick());
                }
                let (h, j) = map.census();
                let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
                for b in map.plots.iter().filter_map(|p| p.building) {
                    *kinds.entry(format!("{} {}", b.name(), b.level)).or_default() += 1;
                }
                godot_print!("[free] grew to {}: {} buildings, {h} people, {j} jobs, ${:.0}; {:?}", map.year(), map.plots.iter().filter(|p| p.building.is_some()).count(), map.money, kinds);
                godot_print!("[free] trips: {} walk, {} streetcar, {} car", map.town.stats.walk_trips, map.town.stats.transit_trips, map.town.stats.car_trips);
                let (w, sw) = map.water_shares();
                godot_print!("[free] water {:.0}%, sewers {:.0}%; floods {}, epidemics {} ({} waterborne)", w * 100.0, sw * 100.0, map.utilities.floods_total, map.utilities.epidemics_total, map.utilities.epidemics_water);
                godot_print!("[free] fires {} (burned out {}), crime {:.1}%; news: {:?}", map.town.fires_total, map.town.burned_total, map.town.stats.crime * 100.0, map.log.iter().rev().take(4).collect::<Vec<_>>());
            }
            // --ignite "x,z;...": set the buildings there alight (shown in
            // their second month); --burnout "x,z;...": let a fire there
            // run its course.
            // --river-flood: a great flood now (after growing).
            if args.iter().any(|a| a == "--river-flood") {
                let mut r = 0.37f32;
                map.flood_now(true, &mut || {
                    r = (r * 9.7 + 0.13).fract();
                    r
                });
                godot_print!("[free] flood: {:?}", map.log.last());
            }
            for (flag, whole) in [("--ignite", false), ("--burnout", true)] {
                let Some(spec) = arg(flag) else { continue };
                for part in spec.split(';') {
                    let n: Vec<f32> = part.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    let Some(k) = (n.len() == 2).then(|| map.plot_at([n[0] + OX as f32, n[1] + OY as f32])).flatten() else { continue };
                    if whole {
                        let r = map.ignite(k, 7);
                        godot_print!("[free] burned out at {n:?}: {r:?}");
                    } else {
                        map.start_fire(k);
                        if let Some(b) = map.plots[k].building.as_mut() {
                            b.fire = 2;
                        }
                        godot_print!("[free] alight at {n:?}: {:?}", map.plots[k].building.map(|b| b.kind));
                    }
                }
            }
            if let Some(path) = arg("--save-free") {
                match std::fs::write(&path, map.encode()) {
                    Ok(()) => godot_print!("[free] saved to {path}"),
                    Err(e) => godot_print!("[free] --save-free {path}: {e}"),
                }
            }
            if let Some(m) = arg("--month").and_then(|s| s.parse::<u32>().ok()) {
                map.month = map.month / 12 * 12 + m.clamp(1, 12) - 1;
            }
            godot_print!("[free] seed {}: {:?}; rail at z {:.1}, road ends at {:.1},{:.1} (valley)", map.map.seed, map.map.summary, map.map.rail[0][1] - OY as f32, map.map.road[1][0] - OX as f32, map.map.road[1][1] - OY as f32);
            self.free = Some(map);
            self.free_ui_mode();
            if args.iter().any(|a| a == "--zone-tool") {
                self.free_zone = Some(Some(era_world::plots::Zone::Res));
            }
            self.toast_left = 0.0;
            self.speed = 0;
            if let Some(m) = arg("--month").and_then(|s| s.parse::<u32>().ok()) {
                self.world.month = m.clamp(1, 12) - 1;
            }
        }
        if let Some(y) = arg("--skip-to").and_then(|s| s.parse::<i32>().ok()) {
            let policy = arg("--offers").unwrap_or_else(|| "decline".into());
            // `--month M` (1-12) goes on into that month of the year.
            let month = arg("--month").and_then(|s| s.parse::<u32>().ok()).unwrap_or(1).clamp(1, 12) - 1;
            let water = args.iter().any(|a| a == "--water");
            while (self.world.year() < y || self.world.month % 12 < month) && self.world.collapsed.is_none() {
                if water {
                    water_policy(&mut self.world);
                }
                self.world.tick();
                if self.world.offer.is_some() {
                    match policy.as_str() {
                        "accept" => self.world.accept_offer(),
                        "ask" => break,
                        _ => self.world.decline_offer(),
                    }
                }
            }
            for _ in 0..300 {
                self.traffic.update(&self.world, 1.0 / 30.0);
            }
            self.clock = 10.0;
            // Where the merged buildings are (valley coordinates), for shots.
            for i in 0..N {
                if let Some(b) = self.world.tiles[i].building.as_ref().filter(|b| b.wide > 0) {
                    godot_print!("[merged] {} at {},{}", b.name(), (i % W) as i64 - OX as i64, (i / W) as i64 - OY as i64);
                }
            }
        }
        // Jump the calendar without simulating (to look at a later era): --set-year Y.
        if let Some(y) = arg("--set-year").and_then(|s| s.parse::<i32>().ok()) {
            let m = arg("--month").and_then(|s| s.parse::<u32>().ok()).unwrap_or(1).clamp(1, 12) - 1;
            self.world.month = ((y - START_YEAR).max(0) * 12) as u32 + m;
            self.world.founded = self.world.month;
        }
        // Show a tool drag for screenshots: --preview x0,z0,x1,z1 (with the current tool).
        if let Some(v) = arg("--preview") {
            let p: Vec<usize> = v.split(',').filter_map(|s| s.parse().ok()).collect();
            if p.len() == 4 {
                // --tool N picks the tool by its place in the toolbar.
                self.tool = arg("--tool").and_then(|s| s.parse::<usize>().ok()).and_then(|k| Tool::ALL.get(k).copied()).unwrap_or(Tool::Zone(Zone::Res));
                self.world.turn = args.iter().any(|a| a == "--turn");
                self.drag = Some((p[0] + OX, p[1] + OY));
                self.hover = Some((p[2] + OX, p[3] + OY));
                self.keep_preview = true;
            }
        }
        self.apply_theme(ui_era(&self.world));
        // --card: play the era's title card (for screenshots, with --shot-frames).
        if args.iter().any(|a| a == "--card") {
            self.ui_era = usize::MAX;
            self.era_card_t = Some(0.0);
        }
        // Stage the books for screenshots: --money N (then a month passes).
        if let Some(m) = arg("--money").and_then(|s| s.parse::<f64>().ok()) {
            self.world.money = m;
            self.world.tick();
            self.alarm_seen = self.world.alarm_said;
        }
        if let Some(c) = arg("--clock").and_then(|s| s.parse::<f32>().ok()) {
            self.clock = c;
        }
        // Stage a fire for screenshots: --fire x,y[,months]
        if let Some(spec) = arg("--station") {
            let v: Vec<usize> = spec.split(',').filter_map(|p| p.trim().parse().ok()).collect();
            if v.len() == 2 {
                self.world.fire_unlocked = true;
                self.world.money += 5000.0;
                self.world.apply(Tool::Service(SKind::Fire), &[at(v[0], v[1])]);
                for _ in 0..3 {
                    self.world.tick();
                }
            }
        }
        // --footprints: put up every big building near the middle of town,
        // for screenshots of footprints.
        if args.iter().any(|a| a == "--footprints") {
            let w = &mut self.world;
            w.fire_unlocked = true;
            w.college_unlocked = true;
            w.money += 1e5;
            w.own_middle();
            let md = |a: usize, b: usize| (a % W).abs_diff(b % W) + (a / W).abs_diff(b / W);
            let centre = at(32, 34);
            let mut kinds = vec![SKind::School, SKind::Hospital, SKind::Waterworks, SKind::College, SKind::Port];
            if w.year() >= 1956 {
                kinds.push(SKind::Mall);
            }
            for s in kinds {
                if w.tool_locked(Tool::Service(s)).is_some() {
                    continue;
                }
                let spot = (0..N).filter(|&i| w.plan(Tool::Service(s), &[i]).site.is_some()).min_by_key(|&i| md(i, centre));
                if let Some(i) = spot {
                    let p = w.apply(Tool::Service(s), &[i]);
                    godot_print!("[footprints] {} at {:?}", s.name(), p.site);
                }
            }
            for s in [SKind::SteelWorks, SKind::RailYard, SKind::Asylum, SKind::Fairground] {
                let spot = (0..N)
                    .filter(|&i| w.tiles[i].kind == Kind::Empty && w.owns(i))
                    .filter_map(|i| w.offer_fit(s, i))
                    .filter(|site| site.tiles().all(|j| w.owns(j)))
                    .min_by_key(|site| md(site.anchor, centre));
                if let Some(site) = spot {
                    w.put_service(s, site);
                    godot_print!("[footprints] {} at {:?}", s.name(), site);
                }
            }
            w.refresh_network();
            for _ in 0..3 {
                w.tick();
            }
            if w.offer.is_some() {
                w.decline_offer();
            }
        }
        if let Some(f) = arg("--frac").and_then(|s| s.parse::<f32>().ok()) {
            self.acc = f;
        }
        if let Some(spec) = arg("--fire") {
            let v: Vec<usize> = spec.split(',').filter_map(|p| p.trim().parse().ok()).collect();
            if v.len() >= 2 {
                let at = era_sim::at(v[0].min(VW - 1), v[1].min(VH - 1));
                if let Some(i) = (0..N).filter(|&i| self.world.tiles[i].building.as_ref().is_some_and(|b| !b.ruin)).min_by_key(|&i| (i % W).abs_diff(at % W) + (i / W).abs_diff(at / W)) {
                    self.world.start_fire(i);
                    godot_print!("[fire] lit ({},{}) crew {:?}", i % W, i / W, self.world.tiles[i].building.as_ref().and_then(|b| b.crew));
                    for _ in 0..v.get(2).copied().unwrap_or(1) {
                        self.world.tick();
                    }
                }
            }
        }
        // --reports N: open the reports window on page N (0 overview .. 3 services).
        if let Some(k) = arg("--reports").and_then(|s| s.parse::<i32>().ok()) {
            self.show_reports(true);
            self.show_report_page(k);
        }
        if let Some(o) = arg("--overlay").and_then(|s| s.parse::<i32>().ok()) {
            self.set_overlay(o);
        }
        if let Some(l) = arg("--variants").and_then(|s| s.parse::<u8>().ok()) {
            self.variants = Some(l.clamp(1, 3));
            self.world = World::new(1); // plain classic ground behind the models
            self.terrain_key = None;
            (self.target, self.yaw, self.pitch, self.dist) = (Vector3::new(20.0, 0.0, 43.0), 0.0, 0.7, 14.5);
        }
        // --later: the later-decade looks: rows house, flats, shops, works;
        // columns 1940s-50s, 60s-70s, 80s-90s, 2000s-10s at levels 1-3.
        if args.iter().any(|a| a == "--later") {
            self.later_gallery = true;
            self.world = World::new(1);
            self.world.month = arg("--month").and_then(|s| s.parse::<u32>().ok()).unwrap_or(7).clamp(1, 12) - 1;
            self.terrain_key = None;
            (self.target, self.yaw, self.pitch, self.dist) = (Vector3::new(20.5, 0.0, 41.5), 0.2, 0.62, 13.5);
        }
        // --load FILE: open a save file (a scripted town, for screenshots).
        if let Some(path) = arg("--load").filter(|_| self.free.is_none()) {
            match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| World::decode(&b)) {
                Ok(mut w) => {
                    // --month M: show the loaded town in that month (screenshots).
                    if let Some(m) = arg("--month").and_then(|s| s.parse::<u32>().ok()) {
                        w.month = w.month / 12 * 12 + m.clamp(1, 12) - 1;
                    }
                    self.world = w;
                    self.terrain_key = None;
                    self.toast_left = 0.0; // no "1885, build a depot" over a loaded town
                }
                Err(e) => godot_print!("--load {path}: {e}"),
            }
        }
        // --dense: the denser later homes and offices. Rows from the back:
        // offices, towers; in front townhouses by decade, garden apartments.
        if args.iter().any(|a| a == "--dense") {
            self.dense_gallery = true;
            self.world = World::new(1);
            self.world.month = 6; // July
            self.terrain_key = None;
            (self.target, self.yaw, self.pitch, self.dist) = (Vector3::new(19.0, 0.8, 40.5), 0.15, 0.42, 13.0);
        }
        if args.iter().any(|a| a == "--gallery") {
            // Every building at every level, on open land south of the railway
            // (in July unless --month says otherwise).
            self.gallery = true;
            self.world.month = arg("--month").and_then(|s| s.parse::<u32>().ok()).unwrap_or(7).clamp(1, 12) - 1;
            (self.target, self.yaw, self.pitch, self.dist) = (Vector3::new(23.0, 0.0, 44.0), 0.35, 0.55, 15.0);
        }
        if let Some(v) = arg("--view") {
            let p: Vec<f32> = v.split(',').filter_map(|s| s.parse().ok()).collect();
            if p.len() == 5 {
                (self.yaw, self.pitch, self.dist) = (p[0], p[1], p[2]);
                // --view yaw,pitch,dist,x,z: x and z in valley coordinates.
                self.target = Vector3::new(p[3] + OX as f32, 0.0, p[4] + OY as f32);
            }
        }
        // --build tool,x,y: use tool N (in toolbar order) at valley (x,y),
        // staff whatever it builds, and look at it.
        if let Some(spec) = arg("--build") {
            let v: Vec<usize> = spec.split(',').filter_map(|p| p.trim().parse().ok()).collect();
            if v.len() == 3 && v[0] < Tool::ALL.len() {
                let i = era_sim::at(v[1], v[2]);
                self.world.money = self.world.money.max(1e5);
                let p = self.world.apply(Tool::ALL[v[0]], &[i]);
                let a = self.world.anchor(i);
                if let Kind::Service(s) = self.world.tiles[a].kind {
                    self.world.tiles[a].staff = s.staff();
                }
                godot_print!("[build] {} at ({},{}): note {:?}", Tool::ALL[v[0]].name(), v[1], v[2], p.note);
                (self.target, self.yaw, self.pitch, self.dist) = (Vector3::new((i % W) as f32 + 0.5, 0.0, (i / W) as f32 + 0.5), 0.9, 0.5, 7.0);
            }
        }
        // --raise-rail x0,x1: raise the main line (valley row 26) between
        // two valley columns, and look at it.
        if let Some(spec) = arg("--raise-rail") {
            let v: Vec<usize> = spec.split(',').filter_map(|p| p.trim().parse().ok()).collect();
            if v.len() == 2 {
                let row = (0..H).find(|&y| self.world.tiles[era_sim::at(v[0], 0) % W + y * W].kind == Kind::Rail && y >= OY).unwrap_or(OY + 26);
                let line: Vec<usize> = (v[0]..=v[1]).map(|x| idx(x + OX, row)).collect();
                self.world.money = self.world.money.max(1e5);
                let p = self.world.apply(Tool::ElevatedRail, &line);
                godot_print!("[raise-rail] row {row}: {} ops, ${:.0}, note {:?}", p.ops.len(), p.cost, p.note);
                let mid = idx((v[0] + v[1]) / 2 + OX, row);
                (self.target, self.yaw, self.pitch, self.dist) = (Vector3::new((mid % W) as f32, 0.0, (mid / W) as f32), 0.7, 0.45, 12.0);
                self.terrain_key = None;
            }
        }
        // --look-suburb: point the camera at the first streetcar-suburb house.
        if args.iter().any(|a| a == "--look-suburb") {
            let w = &self.world;
            if let Some(i) = (0..N).filter(|&i| w.tiles[i].building.as_ref().is_some_and(|b| b.suburb)).max_by_key(|&i| (0..N).filter(|&j| manhattan(i, j) <= 3 && w.tiles[j].building.as_ref().is_some_and(|b| b.suburb)).count()) {
                godot_print!("[suburb] at ({},{})", i % W, i / W);
                (self.target, self.yaw, self.pitch, self.dist) = (Vector3::new((i % W) as f32 + 0.5, 0.0, (i / W) as f32 + 0.5), 0.5, 0.62, 9.0);
            }
        }
        // --sewers: a sewered street draining into the river above a waterworks.
        if args.iter().any(|a| a == "--sewers") {
            match era_sim::sewers::sewer_showcase(&mut self.world) {
                Some(c) => {
                    let w = &self.world;
                    godot_print!("[sewers] at ({},{}) discharges {:?}", c % W, c / W, w.discharges);
                    for i in 0..N {
                        if w.tiles[i].kind == Kind::Service(SKind::Waterworks) {
                            godot_print!("[sewers] works ({},{}) intake {:?} sewage {:.2}", i % W, i / W, w.intake(i), w.intake_sewage(i));
                        }
                    }
                    (self.target, self.yaw, self.pitch, self.dist) = (Vector3::new((c % W) as f32 + 2.0, 0.0, (c / W) as f32), 0.35, 0.8, 22.0);
                    self.terrain_key = None;
                }
                None => godot_print!("[sewers] no room by a river on this map"),
            }
        }
        if args.iter().any(|a| a == "--bridges") {
            let built = era_sim::mapgen::bridge_showcase(&mut self.world);
            godot_print!("[bridges] crossings {:?}", built);
            for (x, _) in &built {
                let ys: Vec<usize> = (0..H).filter(|&y| self.world.tiles[idx(*x, y)].deck.is_some()).collect();
                let top = ys.iter().map(|&y| self.world.tiles[idx(*x, y)].deck.unwrap()).fold(0.0f32, f32::max);
                godot_print!("[bridges] column {x}: deck rows {:?}..{:?}, top {top:.2}", ys.first(), ys.last());
            }
            let months = arg("--grow").and_then(|s| s.parse::<u32>().ok()).unwrap_or(48);
            let water = args.iter().any(|a| a == "--water");
            for _ in 0..months {
                if water {
                    water_policy(&mut self.world);
                }
                self.world.tick();
                if self.world.offer.is_some() {
                    self.world.decline_offer();
                }
            }
            self.terrain_key = None;
        }
        if let Some(spec) = arg("--orbit") {
            let v: Vec<f32> = spec.split(',').filter_map(|p| p.trim().parse().ok()).collect();
            if v.len() == 3 {
                self.orbit = Some((v[0] + OX as f32, v[1] + OY as f32, v[2]));
                self.tour = Some(0.0);
            }
        }
        if args.iter().any(|a| a == "--tour") {
            self.tour = Some(0.0);
            self.tour_speed = arg("--tour-speed").and_then(|s| s.parse().ok()).unwrap_or(1);
        }
        if args.iter().any(|a| a == "--flood") {
            self.world.flood_now(true);
            self.terrain_key = None;
        }
        // `--hour H`: a fixed time of day (screenshots); `--night`: 22:00.
        if let Some(h) = arg("--hour").and_then(|s| s.parse::<f32>().ok()) {
            self.tod = h.rem_euclid(24.0);
            self.day_cycle = false;
        } else if args.iter().any(|a| a == "--night") {
            self.tod = 22.0;
            self.day_cycle = false;
        } else if self.shot.is_some() || self.selftest.is_some() || self.gallery || self.later_gallery || self.dense_gallery || self.variants.is_some() {
            // Screenshots keep the old midday light unless asked otherwise.
            self.tod = 12.0;
            self.day_cycle = false;
        }
        // `--show-saves`: put this town in slot 2 and an autosave (in the
        // scripted run's own folder) and open the Saves window; with
        // `--ask-load` the confirm box for loading slot 2 is up too.
        if args.iter().any(|a| a == "--show-saves") {
            let _ = self.world.save_slot(era_sim::saves::Slot::Manual(2));
            let _ = self.world.save_slot(era_sim::saves::Slot::Auto(1));
            self.world.month += 7;
            self.saved_month = Some(self.world.month - 7);
            self.slot = Some(era_sim::saves::Slot::Manual(2));
            self.show_saves(true);
            if args.iter().any(|a| a == "--ask-load") {
                self.slot_load(2);
            }
        }
        if args.iter().any(|a| a == "--nohud") {
            if let Some(r) = self.ui_root.as_mut() {
                r.set_visible(false);
            }
        }
        // Look at the ground (or deck) under the view target, not below the hills.
        self.target.y = terrain::surface_y(&self.world, self.target.x, self.target.z);
        if args.iter().any(|a| a == "--selftest") {
            self.selftest = Some(0);
            self.new_game(42, args.iter().any(|a| a == "--demo"));
        }
        if let Some(path) = arg("--shot") {
            let frames = arg("--shot-frames").and_then(|s| s.parse().ok());
            self.shot = Some((frames.unwrap_or(if self.selftest.is_some() { 260 } else { 30 }), path));
        }
        // A plain start opens on the main menu, over a fresh valley. Any
        // flag that sets up a game goes straight in. `--menu`, `--tutorial`
        // and `--controls` show those (for screenshots).
        // (A plain launch on this branch is the free world: straight in.)
        let direct = args.iter().any(|a| a.starts_with("--")) || self.free.is_some();
        self.in_game = direct;
        if args.iter().any(|a| a == "--tutorial-run") {
            self.tutorial_run = Some(0);
        }
        if args.iter().any(|a| a == "--tutorial" || a == "--tutorial-run") {
            self.pending_tutorial = true;
            self.start_game(menu::TUTORIAL_SEED, false);
            if let Some(n) = arg("--tutorial-step").and_then(|s| s.parse::<usize>().ok()) {
                self.tutorial = Some(n);
            }
        }
        if !direct || args.iter().any(|a| a == "--menu") {
            self.show_menu(false);
            self.toast_left = 0.0;
        }
        if args.iter().any(|a| a == "--controls") {
            self.toggle_help();
        }
    }

    fn process(&mut self, delta: f64) {
        let dt = (delta as f32).min(0.1);
        self.clock += dt;
        self.selftest_step();
        self.autosave_step(dt);
        self.tutorial_step();
        self.tutorial_run_step();
        self.poll_ui();
        self.camera_keys(dt);
        self.tour_step(dt);
        self.place_camera(dt);
        self.step(dt);
        // (A --clip shot keeps the traffic moving while the town stands still.)
        let clip = self.shot.is_some() && std::env::args().any(|a| a == "--clip");
        if let Some(g) = &self.free {
            self.free_traffic.update(g, dt);
        }
        if self.free.is_none() && (self.speed > 0 && self.world.collapsed.is_none() || self.traffic.vehicles.is_empty() || clip) {
            self.traffic.update(&self.world, if self.speed > 0 || clip { dt } else { 0.0 });
        }
        self.update_hover();
        self.daylight(dt);
        self.render();
        self.update_ui(dt);
        self.update_audio();
        if let Some((n, path)) = self.photo.clone() {
            if n == 0 {
                let saved = self.base().get_viewport().and_then(|vp| vp.get_texture()).and_then(|t| t.get_image()).map(|img| img.save_png(path.as_str()) == godot::global::Error::OK).unwrap_or(false);
                if let Some(r) = self.ui_root.as_mut() {
                    r.set_visible(true);
                }
                self.photo = None;
                let msg = if saved { format!("Photo saved: {path}") } else { format!("Could not save the photo to {path}") };
                self.show_toast(&msg);
            } else {
                self.photo = Some((n - 1, path));
            }
        }
        if let Some((n, path)) = self.shot.clone() {
            if n == 0 {
                if let Some(vp) = self.base().get_viewport()
                    && let Some(tex) = vp.get_texture()
                    && let Some(img) = tex.get_image()
                {
                    img.save_png(path.as_str());
                }
                self.base().get_tree().quit();
                self.shot = None;
            } else {
                // --clip N with --shot: also save each of the last N frames
                // before the shot as PATH-000.png.. (for short clips).
                let clip = std::env::args().skip_while(|a| a != "--clip").nth(1).and_then(|v| v.parse::<u32>().ok());
                if let Some(c) = clip
                    && n <= c
                    && let Some(vp) = self.base().get_viewport()
                    && let Some(tex) = vp.get_texture()
                    && let Some(img) = tex.get_image()
                {
                    img.save_png(format!("{}-{:03}.png", path.trim_end_matches(".png"), c - n).as_str());
                }
                // --on-walker with --shot: from just before the clip (or
                // the shot), keep the view on the walker nearest it.
                if n <= clip.unwrap_or(1) + 1 && std::env::args().any(|a| a == "--on-walker") {
                    let (x, z) = (self.target.x, self.target.z);
                    let near = self
                        .traffic
                        .instances()
                        .into_iter()
                        .filter(|i| matches!(i.model, Model::Pedestrian(_)))
                        .min_by(|a, b| (a.pos[0] - x).hypot(a.pos[2] - z).total_cmp(&(b.pos[0] - x).hypot(b.pos[2] - z)));
                    if let Some(i) = near {
                        self.target = Vector3::new(i.pos[0], i.pos[1] + 0.05, i.pos[2]);
                        // Look along the pavement at them, a little to one side.
                        if n == clip.unwrap_or(1) + 1 {
                            self.yaw = i.yaw + 0.6;
                        }
                    }
                }
                // --photo with --shot: press F12 a few frames before the shot (a test).
                if n == 6 && std::env::args().any(|a| a == "--photo") {
                    self.take_photo();
                }
                // --dust [N] with --shot: the building nearest the view goes
                // up again N frames (default 140) before the shot, to catch
                // the dust.
                let args: Vec<String> = std::env::args().collect();
                let lead = args.iter().position(|a| a == "--dust").map(|k| args.get(k + 1).and_then(|v| v.parse::<u32>().ok()).unwrap_or(140));
                if lead == Some(n) {
                    let (x, z, t) = (self.target.x, self.target.z, self.clock);
                    if let Some(i) = self.scene.rebuild_near(&self.world, x, z, t) {
                        let c = era_art::scene::tile_centre(i);
                        self.target = Vector3::new(c[0], self.target.y, c[2]);
                    }
                }
                self.shot = Some((n - 1, path));
            }
        }
    }

    fn unhandled_input(&mut self, event: Gd<InputEvent>) {
        if self.free.is_some() && self.free_input(&event) {
            return;
        }
        if let Ok(k) = event.clone().try_cast::<InputEventKey>() {
            if k.is_pressed() && !k.is_echo() {
                if k.is_shift_pressed() && k.get_keycode() == Key::F8 {
                    self.toggle_music();
                } else if k.is_ctrl_pressed() && k.get_keycode() == Key::Z {
                    if !self.menu_open() && !self.confirm_open() {
                        self.undo_last();
                    }
                } else {
                    self.key(k.get_keycode());
                }
            }
            return;
        }
        if let Ok(mb) = event.clone().try_cast::<InputEventMouseButton>() {
            let pressed = mb.is_pressed();
            match mb.get_button_index() {
                MouseButton::LEFT => {
                    if pressed {
                        self.drag = self.pick(mb.get_position());
                    } else if let Some(a) = self.drag.take() {
                        let b = self.pick(mb.get_position()).unwrap_or(a);
                        let cells = drag_cells(self.tool, a, b);
                        let p = self.world.apply_undoable(self.build_tool(), &cells);
                        self.synth.play(match (self.tool, p.ops.is_empty()) {
                            (_, true) => sound::Sfx::Denied,
                            (Tool::Bulldoze, _) => sound::Sfx::Bulldoze,
                            _ => sound::Sfx::Build,
                        });
                        if let Some(n) = p.note {
                            self.show_toast(&n);
                        }
                    }
                }
                MouseButton::RIGHT => self.orbiting = pressed,
                MouseButton::MIDDLE => self.panning = pressed,
                MouseButton::WHEEL_UP if pressed => self.dist = (self.dist * 0.9).max(4.0),
                MouseButton::WHEEL_DOWN if pressed => self.dist = (self.dist / 0.9).min(150.0),
                _ => {}
            }
            return;
        }
        if let Ok(mm) = event.try_cast::<InputEventMouseMotion>() {
            let r = mm.get_relative();
            if self.orbiting {
                self.yaw -= r.x * 0.006;
                self.pitch = (self.pitch + r.y * 0.004).clamp(0.25, 1.45);
            }
            if self.panning {
                let (s, c) = self.yaw.sin_cos();
                let fwd = Vector3::new(-s, 0.0, -c);
                let right = Vector3::new(c, 0.0, -s);
                self.target += (right * -r.x + fwd * r.y) * self.dist * 0.0025;
            }
        }
    }
}

#[godot_api]
impl EraCity {
    /// Start a new game (or the demo town).
    #[func]
    pub fn new_game(&mut self, seed: i64, demo: bool) {
        // The selftest's scripted clicks are laid out for the classic map.
        let classic = demo || self.selftest.is_some() || self.gallery || self.later_gallery || self.dense_gallery || self.variants.is_some();
        self.world = if classic { World::new(seed as u64) } else { World::generated(seed as u64) };
        self.world.town_id = saves_ui::fresh_town_id(seed);
        self.slot = None;
        self.saved_month = None;
        self.autosave_t = 0.0;
        self.demo = demo;
        if let Some(mut n) = self.base().try_get_node_as::<MeshInstance3D>("Around") {
            n.set_mesh(&to_array_mesh(&terrain::surroundings(&self.world)));
        }
        if demo {
            demo_town(&mut self.world);
            self.world.say("Demo town loaded: a working rail-era town. Fast-forward to see 1915 arrive.");
        } else {
            self.show_toast("1885. Build a depot on the railway (3) or a port on the coast (B), streets to it (1), then zone homes (5), mills (6) and shops (7). Space starts time.");
        }
        self.scene = SceneState::new();
        self.traffic = Traffic::new(seed as u64 ^ 0x5eed);
        self.terrain_key = None;
        self.reached_1930 = false;
        self.alarm_seen = finance::Alarm::Fine;
        self.era_card_t = None;
        self.apply_theme(ui_era(&self.world));
        self.set_speed(0);
    }

    /// Ctrl+Z / the Undo button: take back the last build.
    #[func]
    pub fn undo_last(&mut self) {
        match self.world.undo() {
            Ok(msg) => {
                self.synth.play(sound::Sfx::Cash);
                self.terrain_key = None;
                self.demand_t = 0.0;
                self.show_toast(&msg);
            }
            Err(e) => {
                self.synth.play(sound::Sfx::Denied);
                self.show_toast(&e);
            }
        }
    }

    #[func]
    pub fn accept_offer(&mut self) {
        self.synth.play(sound::Sfx::Cash);
        if let Some(g) = self.free.as_mut() {
            g.accept_offer();
            return;
        }
        self.world.accept_offer();
        self.terrain_key = None;
    }

    #[func]
    pub fn decline_offer(&mut self) {
        if let Some(g) = self.free.as_mut() {
            g.decline_offer();
            return;
        }
        self.world.decline_offer();
    }

    /// Fly the camera along a scripted path while time runs at 3x: the demo
    /// town from overview to streets to harbour, or a lap of a new valley.
    fn tour_step(&mut self, dt: f32) {
        let Some(t) = self.tour.as_mut() else { return };
        *t += dt;
        let t = *t;
        if let Some((x, z, d)) = self.orbit {
            self.target = Vector3::new(x, 0.0, z);
            self.yaw = 0.4 + 0.1 * t;
            self.pitch = 0.42 + 0.06 * (t * 0.2).sin();
            self.dist = d;
            // Time runs at 1x so people and traffic move.
            if self.speed != 1 {
                self.set_speed(1);
            }
            return;
        }
        if self.later_gallery {
            // A slow orbit round the later-decade buildings.
            self.target = Vector3::new(20.0, 0.0, 41.0);
            self.yaw = 0.2 + 0.11 * t;
            self.pitch = 0.62 - 0.12 * (t * 0.12).sin();
            self.dist = 13.5 - 2.0 * (t * 0.09).sin();
            if let Some(side) = self.side.as_mut() {
                side.set_visible(false);
            }
            return;
        }
        // (seconds, target x, z, yaw, pitch, distance)
        let demo_path: [(f32, f32, f32, f32, f32, f32); 7] = [
            (0.0, 32.0, 32.0, 0.6, 0.95, 48.0),
            (7.0, 30.0, 27.0, 1.1, 0.62, 15.0),
            (14.0, 27.0, 34.0, 1.8, 0.5, 9.0),
            (21.0, 34.0, 31.0, 2.6, 0.55, 12.0),
            (28.0, 48.0, 42.0, 3.3, 0.5, 13.0),
            (35.0, 36.0, 30.0, 4.0, 0.7, 22.0),
            (42.0, 32.0, 32.0, 4.6, 0.95, 46.0),
        ];
        let valley_path: [(f32, f32, f32, f32, f32, f32); 7] = [
            // Seed 2 with --bridges: the timber trestle, the iron truss and
            // the flooded bank, the concrete viaduct, the railway overpass.
            (0.0, 32.0, 32.0, 0.0, 1.0, 60.0),
            (7.0, 14.5, 27.5, 0.8, 0.5, 13.0),
            (14.0, 30.5, 20.0, 1.3, 0.45, 12.0),
            (21.0, 46.5, 17.5, 1.9, 0.4, 13.0),
            (28.0, 22.5, 37.5, 2.8, 0.5, 10.0),
            (35.0, 32.0, 30.0, 3.8, 0.75, 35.0),
            (42.0, 32.0, 32.0, 5.0, 1.0, 60.0),
        ];
        let path = if self.demo { &demo_path } else { &valley_path };
        let k = path.iter().rposition(|p| p.0 <= t).unwrap_or(0).min(path.len() - 2);
        let (a, b) = (path[k], path[k + 1]);
        let u = ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
        let u = u * u * (3.0 - 2.0 * u);
        let l = |x: f32, y: f32| x + (y - x) * u;
        // (The paths are in valley coordinates.)
        let (tx, tz) = (l(a.1, b.1) + OX as f32, l(a.2, b.2) + OY as f32);
        self.target = Vector3::new(tx, terrain::surface_y(&self.world, tx, tz), tz);
        self.yaw = l(a.3, b.3);
        self.pitch = l(a.4, b.4);
        self.dist = l(a.5, b.5);
        // Keep time running through milestones and offers.
        if self.demo {
            if self.world.offer.is_some() {
                self.world.accept_offer();
                self.terrain_key = None;
            }
            // 1x: a year in eighteen seconds, so the seasons turn without
            // flicker (--tour-speed 3 to watch a town grow).
            if self.speed != self.tour_speed {
                self.set_speed(self.tour_speed);
            }
        }
        if let Some(side) = self.side.as_mut() {
            side.set_visible(false);
        }
    }

    /// The tool to build with: the road tool raised when elevation is on.
    fn build_tool(&self) -> Tool {
        match self.tool {
            Tool::Road if self.elevated => Tool::ElevatedRoad,
            Tool::Rail if self.elevated => Tool::ElevatedRail,
            t => t,
        }
    }

    #[func]
    pub fn tax_down(&mut self) {
        self.world.adjust_tax(-1.0);
        self.synth.play(sound::Sfx::Click);
    }

    #[func]
    pub fn tax_up(&mut self) {
        self.world.adjust_tax(1.0);
        self.synth.play(sound::Sfx::Click);
    }

    /// Clicks and drags on the minimap move the camera there.
    #[func]
    pub fn minimap_input(&mut self, event: Gd<InputEvent>) {
        let held = if let Ok(mb) = event.clone().try_cast::<InputEventMouseButton>() {
            mb.get_button_index() == godot::global::MouseButton::LEFT && mb.is_pressed()
        } else if let Ok(mm) = event.clone().try_cast::<InputEventMouseMotion>() {
            mm.get_button_mask().is_set(godot::global::MouseButtonMask::LEFT)
        } else {
            false
        };
        if !held {
            return;
        }
        let Some(r) = self.minimap.as_ref() else { return };
        let p = r.get_local_mouse_position();
        let size = r.get_size();
        let (x, z) = (p.x / size.x * W as f32, p.y / size.y * H as f32);
        self.target = Vector3::new(x.clamp(0.0, W as f32), 0.0, z.clamp(0.0, H as f32));
    }

    #[func]
    pub fn issue_bond(&mut self) {
        let msg = self.world.issue_bond();
        self.synth.play(if self.world.bonds.is_empty() { sound::Sfx::Click } else { sound::Sfx::Cash });
        self.show_toast(&msg);
    }

    #[func]
    pub fn repay_bond(&mut self) {
        let msg = self.world.repay_bond();
        self.synth.play(sound::Sfx::Click);
        self.show_toast(&msg);
    }

    #[func]
    pub fn services_down(&mut self) {
        self.world.adjust_service_budget(-1);
        self.synth.play(sound::Sfx::Click);
    }

    #[func]
    pub fn services_up(&mut self) {
        self.world.adjust_service_budget(1);
        self.synth.play(sound::Sfx::Click);
    }

    #[func]
    pub fn toggle_reports(&mut self) {
        let on = !self.reports_open();
        self.show_reports(on);
    }

    #[func]
    pub fn set_overlay(&mut self, index: i32) {
        self.overlay = Overlay::from_index(index);
        self.free_overlay = self.overlay;
        for (k, b) in self.overlay_buttons.iter_mut().enumerate() {
            b.set_pressed_no_signal(k as i32 == index);
        }
    }

    #[func]
    pub fn date(&self) -> GString {
        GString::from(self.world.date_string().as_str())
    }
}

impl EraCity {
    // ------------------------------------------------------------ sound

    fn build_audio(&mut self) {
        let mut stream = AudioStreamGenerator::new_gd();
        stream.set_mix_rate(sound::RATE);
        stream.set_buffer_length(0.2);
        let mut player = AudioStreamPlayer::new_alloc();
        player.set_stream(&stream);
        player.set_volume_db(0.0);
        self.base_mut().add_child(&player);
        player.play();
        // Different tunes each time the game is started.
        self.synth.music.reseed(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(7));
        self.audio = player.get_stream_playback().and_then(|p| p.try_cast::<AudioStreamGeneratorPlayback>().ok());
    }

    fn update_audio(&mut self) {
        let w = &self.world;
        let pop = w.stats.pop as f32;
        let era2 = w.era2();
        let trains = if w.tiles.iter().any(|t| t.kind == Kind::Depot) { if era2 { 0.4 } else { 1.0 } } else { 0.0 };
        self.synth.amb = sound::Ambience {
            town: (pop / 1500.0).min(1.0),
            cars: if era2 { w.car_share().min(1.0) } else { 0.0 },
            horses: if era2 { (0.6 - w.car_share()).max(0.0) } else { (pop / 600.0).min(1.0) },
            fires: w.burning().count() as f32,
            trains,
            height: ((self.dist - 8.0) / 50.0).clamp(0.0, 1.0),
            paused: self.speed == 0,
            night: self.lamps_on,
            winter: era_art::snow_cover((w.month % 12) as f32 + self.month_frac()),
            hour: self.tod,
            year: w.year(),
        };
        let st = self.settings;
        self.synth.master = if st.sound_on { st.sound_volume } else { 0.0 };
        self.synth.music.on = st.music_on && self.shot.is_none();
        self.synth.music.volume = st.music_volume;
        self.synth.music.year = w.year();
        let Some(pb) = self.audio.as_mut() else { return };
        let n = pb.get_frames_available();
        if n <= 0 {
            return;
        }
        let mut buf = PackedVector2Array::new();
        buf.resize(n as usize);
        {
            let frames = buf.as_mut_slice();
            for f in frames.iter_mut() {
                let (l, r) = self.synth.frame();
                *f = Vector2::new(l, r);
            }
        }
        pb.push_buffer(&buf);
    }

    // ------------------------------------------------------------ self test

    /// Queue an input event through the viewport, as if from the OS. Deferred,
    /// because the viewport calls straight back into this node.
    fn push(&mut self, ev: Gd<InputEvent>) {
        if let Some(mut vp) = self.base().get_viewport() {
            vp.call_deferred("push_input", &[ev.to_variant()]);
        }
    }

    fn push_key(&mut self, key: Key) {
        self.push_key_mod(key, false);
    }

    fn push_key_mod(&mut self, key: Key, ctrl: bool) {
        for pressed in [true, false] {
            let mut k = InputEventKey::new_gd();
            k.set_keycode(key);
            k.set_ctrl_pressed(ctrl);
            k.set_pressed(pressed);
            self.push(k.upcast());
        }
    }

    fn push_mouse(&mut self, at: Vector2, pressed: bool) {
        let mut m = InputEventMouseMotion::new_gd();
        m.set_position(at);
        m.set_global_position(at);
        self.push(m.upcast());
        let mut b = InputEventMouseButton::new_gd();
        b.set_button_index(MouseButton::LEFT);
        b.set_position(at);
        b.set_global_position(at);
        b.set_pressed(pressed);
        self.push(b.upcast());
    }

    fn tile_screen(&self, x: usize, y: usize) -> Vector2 {
        self.camera.as_ref().map(|c| c.unproject_position(Vector3::new(x as f32 + 0.5, 0.0, y as f32 + 0.5))).unwrap_or(Vector2::ZERO)
    }

    /// A mouse drag between two tiles, in valley coordinates.
    fn drag_tiles(&mut self, a: (usize, usize), b: (usize, usize)) {
        let (pa, pb) = (self.tile_screen(a.0 + OX, a.1 + OY), self.tile_screen(b.0 + OX, b.1 + OY));
        self.push_mouse(pa, true);
        self.push_mouse(pb, false);
    }

    fn count(&self, pred: impl Fn(&Tile) -> bool) -> usize {
        self.world.tiles.iter().filter(|t| pred(t)).count()
    }

    fn report(&self, what: &str) {
        godot_print!(
            "[selftest] {what}: money ${:.0}, roads {}, depots {}, home lots {}, tool {}, overlay {:?}, speed {}, month {}",
            self.world.money,
            self.count(|t| t.kind == Kind::Road),
            self.count(|t| t.kind == Kind::Depot),
            self.count(|t| t.kind == Kind::Lot(Zone::Res)),
            self.tool.name(),
            self.overlay,
            self.speed,
            self.world.month
        );
    }

    /// Scripted game start driven only by input events: depot, streets and
    /// homes placed by mouse drags, overlay by key, speed by clicking the HUD.
    /// The point on screen showing a point of the free world's ground.
    fn free_screen(&self, p: [f32; 2]) -> Vector2 {
        let y = self.free.as_ref().map(|g| era_art::freeworld::surface_y(&g.map, p[0], p[1])).unwrap_or(0.0);
        self.camera.as_ref().map(|c| c.unproject_position(Vector3::new(p[0], y, p[1]))).unwrap_or(Vector2::ZERO)
    }

    fn free_click(&mut self, p: [f32; 2], shift: bool) {
        let at = self.free_screen(p);
        let mut m = InputEventMouseMotion::new_gd();
        m.set_position(at);
        m.set_global_position(at);
        self.push(m.upcast());
        for pressed in [true, false] {
            let mut b = InputEventMouseButton::new_gd();
            b.set_button_index(MouseButton::LEFT);
            b.set_position(at);
            b.set_global_position(at);
            b.set_shift_pressed(shift);
            b.set_pressed(pressed);
            self.push(b.upcast());
        }
    }

    /// Scripted use of the free world's drawing tool, by input events
    /// only: a street on from the road's end, a bent one on from there,
    /// then bulldozing the first. Prints what happened and quits.
    fn free_selftest_step(&mut self) {
        let Some(f) = self.free_selftest else { return };
        self.free_selftest = Some(f + 1);
        let Some(g) = &self.free else { return };
        let end = g.map.road[1];
        let seen = (g.net.segs.len(), g.money, g.plots.iter().filter(|p| p.zone.is_some()).count(), g.services.len());
        self.target = Vector3::new(end[0] + 4.0, era_art::freeworld::surface_y(&g.map, end[0] + 4.0, end[1] - 3.0), end[1] - 3.0);
        (self.yaw, self.pitch, self.dist) = (0.3, 1.1, 22.0);
        let pt = |dx: f32, dz: f32| [end[0] + dx, end[1] + dz];
        match f {
            10 => self.free_seen.push(seen),
            12 => self.push_key(Key::KEY_2),
            14 => self.free_click(pt(0.0, 0.0), false),
            16 => self.free_click(pt(10.0, 0.0), false),
            20 => self.free_seen.push(seen),
            22 => self.free_click(pt(13.0, -4.0), true),
            24 => self.free_click(pt(10.0, -9.0), false),
            28 => self.free_seen.push(seen),
            29 => self.push_key(Key::KEY_7),
            30 => self.free_click(pt(5.5, 1.0), false),
            32 => self.free_seen.push(seen),
            33 => self.free_click(pt(5.5, 1.0), true),
            35 => self.free_seen.push(seen),
            36 => self.push_key(Key::B),
            38 => self.free_click(pt(2.0, -1.3), false),
            40 => self.free_seen.push(seen),
            42 => self.push_key(Key::X),
            44 => self.free_click(pt(5.0, 0.0), false),
            46 => self.free_seen.push(seen),
            48 => {
                let s = &self.free_seen;
                let ok = [
                    ("a street from the road's end", s[1].0 == s[0].0 + 1 && s[1].1 < s[0].1),
                    ("a bent street on from it (over the railway: a level crossing)", s[2].0 == s[1].0 + 3 && s[2].1 < s[1].1),
                    ("zoned a plot", s[3].2 == s[2].2 + 1 && s[3].1 < s[2].1),
                    ("shift-click zoned the rest of that side", s[4].2 > s[3].2 + 3),
                    ("a police station beside it", s[5].3 == 1 && s[5].1 < s[4].1),
                    ("bulldozed the first, and its zoned plots went", s[6].0 == s[5].0 - 1 && s[6].1 > s[5].1 && s[6].2 < s[5].2),
                ];
                for (what, pass) in ok {
                    godot_print!("[free-selftest] {what}: {}", if pass { "ok" } else { "FAILED" });
                }
                godot_print!("[free-selftest] seen {:?}", self.free_seen);
                self.base().get_tree().quit();
            }
            _ => {}
        }
    }

    fn selftest_step(&mut self) {
        self.free_selftest_step();
        let Some(f) = self.selftest else { return };
        self.selftest = Some(f + 1);
        self.target = Vector3::new(OX as f32 + 30.0, 0.0, OY as f32 + 28.0);
        self.dist = 26.0;
        match f {
            10 => self.report("start"),
            12 => self.push_key(Key::KEY_3),
            16 => self.drag_tiles((30, 25), (30, 25)),
            20 => self.report("after depot click"),
            22 => self.push_key(Key::KEY_1),
            26 => self.drag_tiles((30, 24), (30, 21)),
            30 => self.drag_tiles((30, 27), (30, 33)),
            32 => self.drag_tiles((26, 30), (34, 30)),
            36 => self.report("after road drags"),
            38 => self.push_key(Key::KEY_5),
            42 => self.drag_tiles((31, 27), (34, 29)),
            44 => self.drag_tiles((26, 31), (29, 33)),
            46 => self.drag_tiles((31, 31), (34, 33)),
            47 => {
                self.undo_lots = count_lots(&self.world);
                self.push_key_mod(Key::Z, true);
            }
            48 => {
                godot_print!("[selftest] Ctrl+Z took back the zoning: {} lots -> {}", self.undo_lots, count_lots(&self.world));
                self.drag_tiles((31, 31), (34, 33));
            }
            50 => self.report("after zoning"),
            52 => self.push_key(Key::KEY_7),
            56 => self.drag_tiles((26, 27), (29, 29)),
            58 => self.push_key(Key::KEY_6),
            60 => self.drag_tiles((31, 21), (33, 24)),
            64 => {
                let at = self.speed_buttons.get(2).map(|b| b.get_global_rect().center());
                if let Some(at) = at {
                    self.push_mouse(at, true);
                    self.push_mouse(at, false);
                }
            }
            70 => self.report("after clicking 3x"),
            72 => self.push_key(Key::T),
            76 => self.report("after T"),
            200 => self.push_key(Key::F5),
            205 => {
                self.report("after F5 save");
                godot_print!("[selftest] saves went to {}", World::save_dir().display());
            }
            206 => self.new_game(42, false),
            207 => self.report("after starting a fresh game"),
            210 => self.push_key(Key::F9),
            212 => {
                godot_print!("[selftest] saves window open: {}", self.saves_open());
                self.slot_load(1);
                godot_print!("[selftest] confirm asked: {}", self.confirm_open());
            }
            213 => self.push_key(Key::ENTER),
            215 => {
                self.report("after F9 load");
                godot_print!("[selftest] saves window open after load: {}, confirm open: {}", self.saves_open(), self.confirm_open());
                self.autosave_now();
            }
            230 => godot_print!("[selftest] autosave written: {}", era_sim::saves::Slot::Auto(1).path().exists()),
            252 => self.push_key(Key::ESCAPE),
            254 => {
                godot_print!("[selftest] Esc opened the menu: {}", self.menu_open());
                self.push_key(Key::F2);
            }
            256 => {
                godot_print!("[selftest] F2 controls open: {}", self.help_open());
                self.push_key(Key::ESCAPE);
            }
            258 => {
                self.push_key(Key::ESCAPE);
                godot_print!("[selftest] controls closed: {}", !self.help_open());
            }
            260 => {
                self.show_menu(true);
                self.push_key(Key::ESCAPE);
            }
            262 => godot_print!("[selftest] Esc resumed: menu open {}", self.menu_open()),
            250 => {
                self.report("end");
                godot_print!("[selftest] fps {:.0}", godot::classes::Engine::singleton().get_frames_per_second());
                let playing = self.audio.as_ref().map(|p| p.is_playing()).unwrap_or(false);
                godot_print!("[selftest] audio stream playing: {playing}, frames free {}", self.audio.as_ref().map(|p| p.get_frames_available()).unwrap_or(-1));
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ setup

    fn build_environment(&mut self) {
        let mut sky_mat = ProceduralSkyMaterial::new_gd();
        sky_mat.set_sky_top_color(Color::from_rgb(0.38, 0.55, 0.80));
        sky_mat.set_sky_horizon_color(Color::from_rgb(0.78, 0.84, 0.90));
        sky_mat.set_ground_bottom_color(Color::from_rgb(0.25, 0.30, 0.25));
        let mut sky = Sky::new_gd();
        sky.set_material(&sky_mat);
        let mut env = Environment::new_gd();
        env.set_background(BgMode::SKY);
        env.set_sky(&sky);
        env.set_ambient_source(AmbientSource::SKY);
        env.set_ambient_light_energy(0.55);
        env.set_tonemapper(ToneMapper::FILMIC);
        env.set_ssao_enabled(true);
        env.set_ssao_intensity(1.6);
        // Aerial perspective: distant hills and the sea's far edge fade into a
        // light haze.
        env.set_fog_enabled(true);
        env.set_fog_light_color(Color::from_rgb(0.74, 0.80, 0.88));
        env.set_fog_density(0.0016);
        env.set_fog_aerial_perspective(0.35);
        env.set_fog_sky_affect(0.0);
        // Lamps and lit windows bloom at night (only emission is that bright).
        env.set_glow_enabled(true);
        env.set_glow_intensity(0.9);
        env.set_glow_bloom(0.0);
        env.set_glow_hdr_bleed_threshold(1.0);
        env.set_glow_strength(1.1);
        let mut we = WorldEnvironment::new_alloc();
        we.set_environment(&env);
        self.base_mut().add_child(&we);
        self.env = Some(env);
        self.sky_mat = Some(sky_mat);

        let mut sun = DirectionalLight3D::new_alloc();
        sun.set_shadow(true);
        sun.set_param(Param::ENERGY, 1.05);
        sun.set_color(Color::from_rgb(1.0, 0.95, 0.86));
        sun.set_param(Param::SHADOW_MAX_DISTANCE, 120.0);
        sun.set_rotation(Vector3::new(-0.62, 0.7, 0.0));
        self.base_mut().add_child(&sun);
        self.sun = Some(sun);

        let mut cam = Camera3D::new_alloc();
        cam.set_fov(43.0);
        cam.set_far(400.0);
        self.base_mut().add_child(&cam);
        self.camera = Some(cam);
    }

    fn build_scene_nodes(&mut self) {
        let mat = surface_material();
        let mut terrain = MeshInstance3D::new_alloc();
        terrain.set_material_override(&mat);
        self.base_mut().add_child(&terrain);
        self.terrain_node = Some(terrain);
        // Animated sea: one plane just above the baked water. Land sits higher
        // and hides it, so it only shows over the sea and the harbour.
        let mut shader = godot::classes::Shader::new_gd();
        shader.set_code(WATER_SHADER);
        let mut wmat = godot::classes::ShaderMaterial::new_gd();
        wmat.set_shader(&shader);
        let mut plane = godot::classes::PlaneMesh::new_gd();
        plane.set_size(Vector2::new(600.0, 600.0));
        let mut water = MeshInstance3D::new_alloc();
        water.set_mesh(&plane);
        water.set_material_override(&wmat);
        water.set_cast_shadows_setting(godot::classes::geometry_instance_3d::ShadowCastingSetting::OFF);
        water.set_position(Vector3::new(W as f32 / 2.0, terrain::WATER_Y + 0.015, H as f32 / 2.0));
        self.base_mut().add_child(&water);
        let mut around = MeshInstance3D::new_alloc();
        around.set_mesh(&to_array_mesh(&terrain::surroundings(&self.world)));
        around.set_name("Around");
        around.set_material_override(&mat);
        self.base_mut().add_child(&around);

        for model in Model::all() {
            let mut mm = MultiMesh::new_gd();
            mm.set_transform_format(TransformFormat::TRANSFORM_3D);
            mm.set_use_colors(true);
            mm.set_mesh(&to_array_mesh(&model.build()));
            // A box over the whole map: the one Godot works out from the
            // instances can go stale as small ones move (fires and smoke
            // vanished from it).
            mm.set_custom_aabb(godot::builtin::Aabb::new(Vector3::new(-20.0, -10.0, -20.0), Vector3::new(170.0, 60.0, 170.0)));
            let mut node = MultiMeshInstance3D::new_alloc();
            node.set_multimesh(&mm);
            match model {
                Model::Smoke => {
                    let mut shader = godot::classes::Shader::new_gd();
                    shader.set_code(include_str!("smoke.gdshader"));
                    let mut sm = godot::classes::ShaderMaterial::new_gd();
                    sm.set_shader(&shader);
                    node.set_material_override(&sm);
                    self.smoke_mat = Some(sm);
                    node.set_cast_shadows_setting(godot::classes::geometry_instance_3d::ShadowCastingSetting::OFF);
                }
                Model::Flame => {
                    let mut fm = vertex_color_material();
                    fm.set_shading_mode(godot::classes::base_material_3d::ShadingMode::UNSHADED);
                    node.set_material_override(&fm);
                    node.set_cast_shadows_setting(godot::classes::geometry_instance_3d::ShadowCastingSetting::OFF);
                }
                _ => node.set_material_override(&mat),
            }
            self.base_mut().add_child(&node);
            self.multis.insert(model, mm);
        }

        let mut hl_mat = StandardMaterial3D::new_gd();
        hl_mat.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        hl_mat.set_transparency(Transparency::ALPHA);
        hl_mat.set_shading_mode(godot::classes::base_material_3d::ShadingMode::UNSHADED);
        hl_mat.set_flag(Flags::DISABLE_DEPTH_TEST, true);
        hl_mat.set_cull_mode(godot::classes::base_material_3d::CullMode::DISABLED);
        hl_mat.set_render_priority(10);
        let mut shade_mat = StandardMaterial3D::new_gd();
        shade_mat.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        shade_mat.set_transparency(Transparency::ALPHA);
        shade_mat.set_shading_mode(godot::classes::base_material_3d::ShadingMode::UNSHADED);
        shade_mat.set_cull_mode(godot::classes::base_material_3d::CullMode::DISABLED);
        let mut shade = MeshInstance3D::new_alloc();
        shade.set_material_override(&shade_mat);
        shade.set_cast_shadows_setting(godot::classes::geometry_instance_3d::ShadowCastingSetting::OFF);
        self.base_mut().add_child(&shade);
        self.unowned_node = Some(shade);
        let mut hl = MeshInstance3D::new_alloc();
        hl.set_material_override(&hl_mat);
        self.base_mut().add_child(&hl);
        self.highlight = Some(hl);
        self.material = Some(mat);
    }

    fn build_ui(&mut self) {
        let mut layer = CanvasLayer::new_alloc();
        let mut root = Control::new_alloc();
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);

        // Top bar
        let mut top = PanelContainer::new_alloc();
        top.set_anchors_preset(LayoutPreset::TOP_WIDE);
        let hud = label("", 18);
        top.add_child(&hud);
        root.add_child(&top);

        // Right panel: from under the top bar down to the toolbar, scrolling
        // when its sections don't fit; Tab hides it.
        let mut side = PanelContainer::new_alloc();
        side.set_anchor(godot::builtin::Side::LEFT, 1.0);
        side.set_anchor(godot::builtin::Side::RIGHT, 1.0);
        side.set_anchor(godot::builtin::Side::TOP, 0.0);
        side.set_anchor(godot::builtin::Side::BOTTOM, 1.0);
        side.set_offset(godot::builtin::Side::LEFT, -346.0);
        side.set_offset(godot::builtin::Side::RIGHT, -6.0);
        side.set_offset(godot::builtin::Side::TOP, 50.0);
        side.set_offset(godot::builtin::Side::BOTTOM, -100.0);
        let mut scroll = godot::classes::ScrollContainer::new_alloc();
        scroll.set_horizontal_scroll_mode(godot::classes::scroll_container::ScrollMode::DISABLED);
        let mut col = VBoxContainer::new_alloc();
        col.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
        let mut speeds = HBoxContainer::new_alloc();
        let speed_group = ButtonGroup::new_gd();
        for t in ["Pause (Space)", "1x  [", "3x  ]"] {
            let b = toggle(t, Some(&speed_group));
            speeds.add_child(&b);
            self.speed_buttons.push(b);
        }
        col.add_child(&speeds);
        col.add_child(&label("Tab hides this panel, H the whole HUD", 11));
        let mut files = HBoxContainer::new_alloc();
        let mut money_row = HBoxContainer::new_alloc();
        for (k, (text, method)) in [("Save  F5", "save_game"), ("Saves  F9", "load_game"), ("Undo  Ctrl+Z", "undo_last"), ("Tax −  F6", "tax_down"), ("Tax +  F7", "tax_up"), ("Reports  F1", "toggle_reports")].into_iter().enumerate() {
            let mut b = Button::new_alloc();
            b.set_text(text);
            b.add_theme_font_size_override("font_size", 13);
            b.set_focus_mode(godot::classes::control::FocusMode::NONE);
            b.connect("pressed", &Callable::from_object_method(&self.to_gd(), method));
            if method == "undo_last" {
                self.undo_button = Some(b.clone());
            }
            if k < 3 { files.add_child(&b) } else { money_row.add_child(&b) }
        }
        col.add_child(&files);
        col.add_child(&money_row);
        // The town's books and the levers to mend them.
        let mut budget_box = VBoxContainer::new_alloc();
        let mut budget = label("", 13);
        budget.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
        budget.set_custom_minimum_size(Vector2::new(300.0, 0.0));
        budget_box.add_child(&budget);
        self.budget_label = Some(budget);
        let mut levers = HBoxContainer::new_alloc();
        for (text, method, tip) in [
            ("Bonds  F10", "issue_bond", "Sell $5,000 of municipal bonds, repaid over ten years"),
            ("Repay  F11", "repay_bond", "Pay off the largest bond early"),
            ("Services −  F3", "services_down", "Cut the police, fire, school and hospital budgets"),
            ("+  F4", "services_up", "Restore service budgets"),
        ] {
            let mut b = Button::new_alloc();
            b.set_text(text);
            b.set_tooltip_text(tip);
            b.add_theme_font_size_override("font_size", 13);
            b.set_focus_mode(godot::classes::control::FocusMode::NONE);
            b.connect("pressed", &Callable::from_object_method(&self.to_gd(), method));
            levers.add_child(&b);
        }
        budget_box.add_child(&levers);
        self.add_section(&mut col, "Budget", budget_box.upcast());
        let mut grid = GridContainer::new_alloc();
        grid.set_columns(2);
        let mut ov_group = ButtonGroup::new_gd();
        ov_group.set_allow_unpress(true);
        for (k, (_, key, name)) in Overlay::LIST.iter().enumerate() {
            let b = toggle(&if *key == ' ' { name.to_string() } else { format!("{key} {name}") }, Some(&ov_group));
            grid.add_child(&b);
            self.overlay_buttons.push(b);
            let _ = k;
        }
        self.add_section(&mut col, "Overlays", grid.upcast());
        let mut info = label("", 14);
        info.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
        info.set_custom_minimum_size(Vector2::new(300.0, 0.0));
        self.add_section(&mut col, "Town", info.clone().upcast());
        let mut hover_info = label("", 14);
        hover_info.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
        hover_info.set_custom_minimum_size(Vector2::new(300.0, 0.0));
        self.add_section(&mut col, "Tile", hover_info.clone().upcast());
        let mut log = label("", 12);
        log.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
        log.set_custom_minimum_size(Vector2::new(300.0, 0.0));
        self.add_section(&mut col, "Log", log.clone().upcast());
        scroll.add_child(&col);
        side.add_child(&scroll);
        root.add_child(&side);
        self.side = Some(side);

        // Bottom toolbar
        let mut bottom = PanelContainer::new_alloc();
        bottom.set_anchors_preset(LayoutPreset::BOTTOM_WIDE);
        bottom.set_v_grow_direction(GrowDirection::BEGIN);
        let mut tools = HBoxContainer::new_alloc();
        let tool_group = ButtonGroup::new_gd();
        for (k, t) in TOOL_LABELS.iter().enumerate() {
            let mut b = toggle(t, Some(&tool_group));
            b.set_button_icon(&tool_icon(k));
            b.set_icon_alignment(godot::global::HorizontalAlignment::CENTER);
            b.set_vertical_icon_alignment(godot::global::VerticalAlignment::TOP);
            b.set_tooltip_text(Tool::ALL[k].name());
            self.tool_buttons.push(b);
        }
        // Grouped: building, zoning, services, clearing; a caption over each.
        for (g, (title, members)) in TOOL_GROUPS.iter().enumerate() {
            if g > 0 {
                tools.add_child(&godot::classes::VSeparator::new_alloc());
            }
            let mut gcol = VBoxContainer::new_alloc();
            gcol.add_theme_constant_override("separation", 1);
            let mut cap = label(title, 11);
            cap.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            if *title == "Zone" {
                // The demand meter: what the town wants zoned next.
                let mut head = HBoxContainer::new_alloc();
                head.set_alignment(godot::classes::box_container::AlignmentMode::CENTER);
                head.add_theme_constant_override("separation", 6);
                cap.set_text("Zone · wanted:");
                head.add_child(&cap);
                for name in ["Homes", "Shops", "Mills"] {
                    head.add_child(&label(name, 11));
                    let mut track = godot::classes::ColorRect::new_alloc();
                    track.set_custom_minimum_size(Vector2::new(DEMAND_W, 9.0));
                    track.set_color(rgba(0.0, 0.0, 0.0, 0.18));
                    track.set_v_size_flags(godot::classes::control::SizeFlags::SHRINK_CENTER);
                    track.set_tooltip_text(&format!("{name}: green, the town wants more lots zoned; red, enough are waiting"));
                    let mut fill = godot::classes::ColorRect::new_alloc();
                    fill.set_mouse_filter(MouseFilter::IGNORE);
                    track.add_child(&fill);
                    let mut mid = godot::classes::ColorRect::new_alloc();
                    mid.set_mouse_filter(MouseFilter::IGNORE);
                    mid.set_color(rgba(0.0, 0.0, 0.0, 0.5));
                    mid.set_position(Vector2::new(DEMAND_W / 2.0 - 0.5, 0.0));
                    mid.set_size(Vector2::new(1.0, 9.0));
                    track.add_child(&mid);
                    head.add_child(&track);
                    self.demand_fills.push(fill);
                }
                gcol.add_child(&head);
            } else {
                gcol.add_child(&cap);
            }
            let mut row = HBoxContainer::new_alloc();
            for &k in members.iter() {
                row.add_child(&self.tool_buttons[k]);
            }
            gcol.add_child(&row);
            tools.add_child(&gcol);
        }
        bottom.add_child(&tools);
        root.add_child(&bottom);
        self.bottom_bar = Some(bottom);

        // Tooltip (in its own panel, readable over any ground) and toast
        let mut tip_panel = PanelContainer::new_alloc();
        tip_panel.set_mouse_filter(MouseFilter::IGNORE);
        let tip = label("", 14);
        tip_panel.add_child(&tip);
        tip_panel.set_visible(false);
        root.add_child(&tip_panel);
        self.tip_panel = Some(tip_panel);
        let mut toast_panel = PanelContainer::new_alloc();
        toast_panel.set_custom_minimum_size(Vector2::new(640.0, 0.0));
        toast_panel.set_mouse_filter(MouseFilter::IGNORE);
        let mut toast = label("", 18);
        toast.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
        toast.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        toast.set_custom_minimum_size(Vector2::new(620.0, 0.0));
        toast_panel.add_child(&toast);
        root.add_child(&toast_panel);
        self.toast_panel = Some(toast_panel);

        // Special offer dialog
        let mut offer = PanelContainer::new_alloc();
        offer.set_custom_minimum_size(Vector2::new(560.0, 0.0));
        let mut ocol = VBoxContainer::new_alloc();
        for size in [21, 15, 15] {
            let mut l = label("", size);
            l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
            l.set_custom_minimum_size(Vector2::new(540.0, 0.0));
            ocol.add_child(&l);
            self.offer_labels.push(l);
        }
        let mut obuttons = HBoxContainer::new_alloc();
        obuttons.set_alignment(godot::classes::box_container::AlignmentMode::CENTER);
        for (text, method) in [("Accept  (Enter)", "accept_offer"), ("Decline  (Backspace)", "decline_offer")] {
            let mut b = Button::new_alloc();
            b.set_text(text);
            b.set_focus_mode(godot::classes::control::FocusMode::NONE);
            b.set_custom_minimum_size(Vector2::new(200.0, 34.0));
            b.connect("pressed", &Callable::from_object_method(&self.to_gd(), method));
            obuttons.add_child(&b);
        }
        ocol.add_child(&obuttons);
        offer.add_child(&ocol);
        offer.set_visible(false);
        root.add_child(&offer);
        self.offer_panel = Some(offer);
        // Minimap, bottom left above the toolbar: click or drag to look there.
        let mut mpanel = PanelContainer::new_alloc();
        mpanel.set_anchors_preset(LayoutPreset::BOTTOM_LEFT);
        mpanel.set_v_grow_direction(GrowDirection::BEGIN);
        mpanel.set_offset(godot::builtin::Side::LEFT, 6.0);
        let mut mrect = godot::classes::TextureRect::new_alloc();
        mrect.set_custom_minimum_size(Vector2::new(MINIMAP_PX as f32, MINIMAP_PX as f32));
        mrect.set_stretch_mode(godot::classes::texture_rect::StretchMode::SCALE);
        mrect.set_mouse_filter(MouseFilter::STOP);
        mrect.set_tooltip_text("Map: click or drag to look there");
        mrect.connect("gui_input", &Callable::from_object_method(&self.to_gd(), "minimap_input"));
        mpanel.add_child(&mrect);
        root.add_child(&mpanel);
        self.minimap = Some(mrect);
        self.minimap_panel = Some(mpanel);
        // The era title card, over a full-screen fade.
        let mut fade = godot::classes::ColorRect::new_alloc();
        fade.set_anchors_preset(LayoutPreset::FULL_RECT);
        fade.set_mouse_filter(MouseFilter::IGNORE);
        fade.set_color(rgba(0.0, 0.0, 0.0, 0.0));
        fade.set_visible(false);
        root.add_child(&fade);
        self.era_fade = Some(fade);
        let mut card = PanelContainer::new_alloc();
        card.set_mouse_filter(MouseFilter::IGNORE);
        card.set_custom_minimum_size(Vector2::new(620.0, 0.0));
        let mut ccol = VBoxContainer::new_alloc();
        for size in [20, 44, 18] {
            let mut l = label("", size);
            l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            l.set_custom_minimum_size(Vector2::new(600.0, 0.0));
            ccol.add_child(&l);
            self.era_card_labels.push(l);
        }
        card.add_child(&ccol);
        card.set_visible(false);
        root.add_child(&card);
        self.era_card = Some(card);
        self.build_reports(&mut root);
        self.build_saves_ui(&mut root);
        self.build_menu_ui(&mut root);
        self.build_free_ui(&mut root);
        root.set_theme(&era_theme(0));
        layer.add_child(&root);
        self.ui_root = Some(root.clone());
        self.base_mut().add_child(&layer);
        self.hud = Some(hud);
        self.info = Some(info);
        self.hover_info = Some(hover_info);
        self.log = Some(log);
        self.tip = Some(tip);
        self.toast = Some(toast);
        self.tool_buttons[0].set_pressed_no_signal(true);
        self.speed_buttons[0].set_pressed_no_signal(true);
    }

    // ------------------------------------------------------------ input

    /// Redraw the minimap: the town when it changes, the view outline always.
    fn update_minimap(&mut self) {
        if let Some(g) = self.free.as_ref() {
            // The free world: redrawn monthly and when the town changes.
            let key = (g.month + 1_000_000, g.plots.len() + 1000 * g.net.segs.len() + 100_000 * g.land.bought as usize + 7 * g.services.len());
            if self.minimap_key != Some(key) || self.minimap_base.is_empty() {
                self.minimap_key = Some(key);
                self.minimap_base = free_minimap_pixels(g);
            }
        } else {
            let key = (
                self.world.month * STEPS_PER_MONTH + self.world.substep,
                self.world.tiles.iter().filter(|t| t.kind != Kind::Empty || t.building.is_some()).count() + 10_000 * self.world.land_bought as usize,
            );
            if self.minimap_key != Some(key) || self.minimap_base.is_empty() {
                self.minimap_key = Some(key);
                self.minimap_base = minimap_pixels(&self.world);
            }
        }
        let mut px = self.minimap_base.clone();
        let s = MINIMAP_PX as f32 / W as f32;
        // Where the screen's corners meet the ground.
        if let (Some(cam), Some(vp)) = (self.camera.as_ref(), self.base().get_viewport()) {
            let size = vp.get_visible_rect().size;
            let corners: Vec<(f32, f32)> = [Vector2::ZERO, Vector2::new(size.x, 0.0), size, Vector2::new(0.0, size.y)]
                .iter()
                .map(|&c| {
                    let o = cam.project_ray_origin(c);
                    let d = cam.project_ray_normal(c);
                    let t = if d.y < -1e-3 { (o.y / -d.y).min(400.0) } else { 400.0 };
                    let g = o + d * t;
                    (g.x * s, g.z * s)
                })
                .collect();
            for k in 0..4 {
                draw_line(&mut px, corners[k], corners[(k + 1) % 4], [255, 255, 255, 255]);
            }
        }
        let img = godot::classes::Image::create_from_data(MINIMAP_PX as i32, MINIMAP_PX as i32, false, godot::classes::image::Format::RGBA8, &PackedByteArray::from(px.as_slice()));
        let Some(img) = img else { return };
        match self.minimap_tex.as_mut() {
            Some(t) => t.update(&img),
            None => {
                let t = godot::classes::ImageTexture::create_from_image(&img);
                if let (Some(r), Some(t)) = (self.minimap.as_mut(), t.as_ref()) {
                    r.set_texture(t);
                }
                self.minimap_tex = t;
            }
        }
    }

    /// Put on era `k`'s skin.
    fn apply_theme(&mut self, k: usize) {
        self.ui_era = k;
        if let Some(r) = self.ui_root.as_mut() {
            r.set_theme(&era_theme(k));
        }
        for (head, _, _) in self.sections.iter_mut() {
            head.set_theme_type_variation("SectionHead");
        }
    }

    /// The era title card: the screen dims, the card comes up with the
    /// era's name, the UI changes skin behind it, and it all fades away.
    fn era_card_step(&mut self, dt: f32) {
        const IN: f32 = 0.7;
        const HOLD: f32 = 2.6;
        const OUT: f32 = 1.0;
        let Some(t) = self.era_card_t else { return };
        let t = t + dt;
        let era = ui_era(&self.world);
        if t >= IN && self.ui_era != era {
            self.apply_theme(era);
            let p = palette(era);
            let texts = [self.world.year().to_string(), p.card.0.to_string(), p.card.1.to_string()];
            for (l, txt) in self.era_card_labels.iter_mut().zip(texts) {
                l.set_text(&txt);
            }
        }
        let a = if t < IN { t / IN } else if t < IN + HOLD { 1.0 } else { (1.0 - (t - IN - HOLD) / OUT).max(0.0) };
        let done = t >= IN + HOLD + OUT;
        let vp = self.base().get_viewport().map(|v| v.get_visible_rect().size).unwrap_or(Vector2::new(1600.0, 900.0));
        if let Some(f) = self.era_fade.as_mut() {
            f.set_visible(!done);
            f.set_color(rgba(0.0, 0.0, 0.0, 0.55 * a));
        }
        if let Some(c) = self.era_card.as_mut() {
            c.set_visible(!done && t >= IN);
            c.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
            c.reset_size();
            let sz = c.get_size();
            c.set_position(Vector2::new((vp.x - sz.x) / 2.0, (vp.y - sz.y) / 2.5));
        }
        self.era_card_t = if done { None } else { Some(t) };
    }

    /// A collapsible section of the side panel: a header button over its content.
    fn add_section(&mut self, col: &mut Gd<VBoxContainer>, title: &'static str, content: Gd<Control>) {
        let mut head = Button::new_alloc();
        head.set_toggle_mode(true);
        head.set_pressed_no_signal(true);
        head.set_flat(true);
        head.set_text_alignment(godot::global::HorizontalAlignment::LEFT);
        head.add_theme_font_size_override("font_size", 15);
        head.set_focus_mode(godot::classes::control::FocusMode::NONE);
        head.set_theme_type_variation("SectionHead");
        head.set_text(&format!("▾ {title}"));
        col.add_child(&head);
        col.add_child(&content);
        self.sections.push((head, content, title));
    }

    fn select_tool(&mut self, k: usize) {
        self.synth.play(sound::Sfx::Click);
        let t = Tool::ALL[k];
        if let Some(why) = self.world.tool_locked(t) {
            self.show_toast(&why);
        } else {
            self.tool = t;
        }
        let cur = Tool::ALL.iter().position(|x| *x == self.tool).unwrap_or(0);
        for (i, b) in self.tool_buttons.iter_mut().enumerate() {
            b.set_pressed_no_signal(i == cur);
        }
    }

    fn set_speed(&mut self, s: u32) {
        self.speed = s;
        let k = match s {
            0 => 0,
            1 => 1,
            _ => 2,
        };
        for (i, b) in self.speed_buttons.iter_mut().enumerate() {
            b.set_pressed_no_signal(i == k);
        }
    }

    fn key(&mut self, key: Key) {
        // The confirm box takes Enter and Esc, and holds every other key.
        if self.confirm_open() {
            if key == Key::ENTER || key == Key::KP_ENTER {
                self.confirm_yes();
            } else if key == Key::ESCAPE {
                self.confirm_no();
            }
            return;
        }
        if key == Key::ESCAPE && self.saves_open() {
            self.show_saves(false);
            if !self.in_game {
                self.show_menu(false);
            }
            return;
        }
        if key == Key::F2 || (key == Key::ESCAPE && self.help_open()) {
            self.toggle_help();
            if !self.help_open() && !self.in_game {
                self.show_menu(false);
            }
            return;
        }
        // The menu holds the keys; Esc goes back to the game.
        if self.menu_open() {
            if key == Key::ESCAPE && self.in_game {
                self.menu_resume();
            }
            return;
        }
        if let Some(k) = TOOL_KEYS.iter().position(|x| *x == key) {
            self.select_tool(k);
        } else if key == Key::R
            && let Tool::Service(s) = self.tool
            && s.footprint().0 != s.footprint().1
        {
            // R turns a big building while placing it (otherwise an overlay).
            self.world.turn = !self.world.turn;
            let (a, b) = s.footprint();
            let (a, b) = if self.world.turn { (b, a) } else { (a, b) };
            self.show_toast(&format!("{}: {}x{} (R turns it)", s.name(), a, b));
        } else if let Some(k) = OVERLAY_KEYS.iter().position(|x| *x == key) {
            let cur = Overlay::LIST.iter().position(|o| o.0 == self.overlay).map(|p| p as i32).unwrap_or(-1);
            self.set_overlay(if cur == k as i32 { -1 } else { k as i32 });
        } else if key == Key::SPACE {
            self.set_speed(if self.speed == 0 { 1 } else { 0 });
        } else if key == Key::BRACKETLEFT {
            self.set_speed(1);
        } else if key == Key::BRACKETRIGHT {
            self.set_speed(3);
        } else if key == Key::ENTER && self.world.offer.is_some() {
            self.accept_offer();
        } else if key == Key::BACKSPACE && self.world.offer.is_some() {
            self.decline_offer();
        } else if key == Key::TAB {
            if let Some(p) = self.side.as_mut() {
                let v = p.is_visible();
                p.set_visible(!v);
            }
        } else if key == Key::K {
            self.day_cycle = !self.day_cycle;
            if !self.day_cycle {
                self.tod = 12.0;
            }
            self.show_toast(if self.day_cycle { "Day and night: on (K)" } else { "Always day (K)" });
        } else if key == Key::H {
            if let Some(r) = self.ui_root.as_mut() {
                let v = r.is_visible();
                r.set_visible(!v);
            }
        } else if key == Key::PAGEUP || key == Key::PAGEDOWN {
            self.elevated = key == Key::PAGEUP;
            // Page Up raises whichever is being built: the railway when the
            // Rail tool is in hand, otherwise roads.
            let rail = self.tool == Tool::Rail;
            if !rail {
                self.select_tool(0);
            }
            self.synth.play(sound::Sfx::Click);
            self.show_toast(match (rail, self.elevated) {
                (true, true) => "Rail: RAISED. Drag along the line or across roads, a valley or water: the track climbs onto a viaduct and the roads pass beneath with no level crossing. Page Down for ground level.",
                (true, false) => "Rail: ground level (Page Up for a raised railway).",
                (false, true) => "Road: ELEVATED. Drag from bank to bank or across a valley or the railway; the deck ramps up from both ends. Page Down for ground level.",
                (false, false) => "Road: ground level (Page Up for elevated roads and bridges).",
            });
        } else if key == Key::F1 {
            self.toggle_reports();
        } else if key == Key::F6 {
            self.tax_down();
        } else if key == Key::F7 {
            self.tax_up();
        } else if key == Key::F8 {
            self.toggle_sound();
        } else if key == Key::F12 {
            self.take_photo();
        } else if key == Key::F10 {
            self.issue_bond();
        } else if key == Key::F11 {
            self.repay_bond();
        } else if key == Key::F3 {
            self.services_down();
        } else if key == Key::F4 {
            self.services_up();
        } else if key == Key::F5 {
            self.save_game();
        } else if key == Key::F9 {
            self.load_game();
        } else if key == Key::ESCAPE {
            // Esc backs out of a drag or the reports; with nothing to back
            // out of, it opens the menu.
            if self.drag.is_none() && !self.reports_open() {
                self.show_menu(true);
            }
            self.drag = None;
            self.show_reports(false);
        } else if key == Key::HOME {
            (self.target, self.yaw, self.pitch, self.dist) = (Vector3::new(OX as f32 + 32.0, 0.0, OY as f32 + 34.0), 0.6, 0.85, 40.0);
        } else if key == Key::ENTER && self.world.collapsed.is_some() {
            let demo = self.demo;
            self.new_game(self.world.month as i64 + 1, demo);
        }
    }

    /// Follow button presses (toggle groups) made with the mouse.
    fn poll_ui(&mut self) {
        if self.free.is_some() {
            self.poll_free_ui();
            return;
        }
        for (head, content, title) in self.sections.iter_mut() {
            let open = head.is_pressed();
            if content.is_visible() != open {
                content.set_visible(open);
                head.set_text(&format!("{} {title}", if open { "▾" } else { "▸" }));
            }
        }
        let tool_now = self.tool_buttons.iter().position(|b| b.is_pressed());
        let cur = Tool::ALL.iter().position(|x| *x == self.tool);
        if tool_now.is_some() && tool_now != cur {
            self.select_tool(tool_now.unwrap());
        }
        let ov_now = self.overlay_buttons.iter().position(|b| b.is_pressed()).map(|p| p as i32).unwrap_or(-1);
        if Overlay::from_index(ov_now) != self.overlay {
            self.overlay = Overlay::from_index(ov_now);
        }
        if let Some(k) = self.speed_buttons.iter().position(|b| b.is_pressed()) {
            let s = [0, 1, 3][k];
            if s != self.speed {
                self.speed = s;
            }
        }
    }

    fn camera_keys(&mut self, dt: f32) {
        let input = godot::classes::Input::singleton();
        let (s, c) = self.yaw.sin_cos();
        let fwd = Vector3::new(-s, 0.0, -c);
        let right = Vector3::new(c, 0.0, -s);
        let sp = self.dist * 0.9 * dt;
        if input.is_key_pressed(Key::UP) {
            self.target += fwd * sp;
        }
        if input.is_key_pressed(Key::DOWN) {
            self.target -= fwd * sp;
        }
        if input.is_key_pressed(Key::LEFT) {
            self.target -= right * sp;
        }
        if input.is_key_pressed(Key::RIGHT) {
            self.target += right * sp;
        }
        // Edge scrolling: the map moves when the mouse is near the window's
        // edge (once the mouse has moved, and while the window has focus).
        if let Some(vp) = self.base().get_viewport() {
            let m = vp.get_mouse_position();
            let size = vp.get_visible_rect().size;
            if self.mouse_seen.is_some_and(|p| p.distance_to(m) > 2.0) {
                self.mouse_moved = true;
            }
            self.mouse_seen = Some(m);
            let focused = self.base().get_window().is_some_and(|w| w.has_focus());
            let inside = m.x >= 0.0 && m.y >= 0.0 && m.x < size.x && m.y < size.y;
            if self.mouse_moved && focused && inside && !self.orbiting && !self.panning && self.tour.is_none() {
                const EDGE: f32 = 12.0;
                let push = |d: f32| ((EDGE - d) / EDGE).clamp(0.0, 1.0);
                let (l, r) = (push(m.x), push(size.x - 1.0 - m.x));
                let (t, b) = (push(m.y), push(size.y - 1.0 - m.y));
                self.target += (right * (r - l) + fwd * (t - b)) * sp * 1.2;
            }
        }
        if input.is_key_pressed(Key::COMMA) {
            self.yaw += 1.5 * dt;
        }
        if input.is_key_pressed(Key::PERIOD) {
            self.yaw -= 1.5 * dt;
        }
        self.target.x = self.target.x.clamp(0.0, W as f32);
        self.target.z = self.target.z.clamp(0.0, H as f32);
    }

    /// Move the camera towards where the controls put it: zoom, pan and
    /// turn ease in over about a tenth of a second instead of jumping.
    /// Scripted views (tours, shots, the selftest) snap.
    fn place_camera(&mut self, dt: f32) {
        let goal = (self.target, self.yaw, self.pitch, self.dist);
        let snap = self.tour.is_some() || self.shot.is_some() || self.selftest.is_some();
        let (target, yaw, pitch, dist) = match self.cam_shown {
            Some((t, y, p, d)) if !snap => {
                let k = 1.0 - (-dt * 14.0).exp();
                // Zoom eases in log space, so each wheel notch feels the same.
                let d = (d.ln() + (goal.3.ln() - d.ln()) * k).exp();
                (t + (goal.0 - t) * k, y + (goal.1 - y) * k, p + (goal.2 - p) * k, d)
            }
            _ => goal,
        };
        self.cam_shown = Some((target, yaw, pitch, dist));
        let off = Vector3::new(dist * pitch.cos() * yaw.sin(), dist * pitch.sin(), dist * pitch.cos() * yaw.cos());
        if let Some(cam) = self.camera.as_mut() {
            cam.look_at_from_position(target + off, target);
        }
    }

    /// Tile under a screen position (ray onto the ground plane).
    fn pick(&self, screen: Vector2) -> Option<(usize, usize)> {
        let cam = self.camera.as_ref()?;
        let o = cam.project_ray_origin(screen);
        let d = cam.project_ray_normal(screen);
        if d.y.abs() < 1e-6 {
            return None;
        }
        if d.y >= 0.0 {
            return None;
        }
        // March down the ray from above the highest hill until it passes
        // under the ground (or a deck), then refine.
        let above = |p: Vector3| -> bool {
            let inside = p.x >= 0.0 && p.z >= 0.0 && p.x < W as f32 && p.z < H as f32;
            !inside
                || p.y
                    > match &self.free {
                        Some(g) => era_art::freeworld::surface_y(&g.map, p.x, p.z),
                        None => terrain::surface_y(&self.world, p.x, p.z),
                    }
        };
        let t0 = ((o.y - 5.0) / -d.y).max(0.0);
        let t1 = o.y / -d.y + 0.5;
        let (mut lo, mut hi) = (t0, t1);
        let mut t = t0;
        while t < t1 {
            if !above(o + d * t) {
                hi = t;
                break;
            }
            lo = t;
            t += 0.25;
        }
        for _ in 0..12 {
            let mid = 0.5 * (lo + hi);
            if above(o + d * mid) { lo = mid } else { hi = mid }
        }
        let p = o + d * hi;
        (p.x >= 0.0 && p.z >= 0.0 && (p.x as usize) < W && (p.z as usize) < H).then(|| (p.x as usize, p.z as usize))
    }

    /// The point on the free world's ground (or water) under a screen
    /// position.
    fn pick_free(&self, screen: Vector2) -> Option<[f32; 2]> {
        let map = &self.free.as_ref()?.map;
        let cam = self.camera.as_ref()?;
        let o = cam.project_ray_origin(screen);
        let d = cam.project_ray_normal(screen);
        if d.y >= -1e-6 {
            return None;
        }
        let above = |p: Vector3| p.y > era_art::freeworld::surface_y(map, p.x, p.z);
        let (t0, t1) = (((o.y - 6.0) / -d.y).max(0.0), (o.y + 1.0) / -d.y);
        let (mut lo, mut hi, mut t) = (t0, t1, t0);
        while t < t1 {
            if !above(o + d * t) {
                hi = t;
                break;
            }
            lo = t;
            t += 0.2;
        }
        for _ in 0..16 {
            let mid = 0.5 * (lo + hi);
            if above(o + d * mid) { lo = mid } else { hi = mid }
        }
        let p = o + d * hi;
        map.ground.inside([p.x, p.z]).then_some([p.x, p.z])
    }

    fn update_hover(&mut self) {
        let Some(vp) = self.base().get_viewport() else { return };
        let over_ui = vp.gui_get_hovered_control().is_some();
        let m = vp.get_mouse_position();
        // No cursor highlight while the HUD is hidden (clean screenshots).
        let hud = self.ui_root.as_ref().is_none_or(|r| r.is_visible());
        if self.free.is_some() {
            self.free_hover = if over_ui || !hud { None } else { self.pick_free(m) };
            self.hover = None;
            return;
        }
        if !self.keep_preview {
            self.hover = if over_ui || !hud { None } else { self.pick(m) };
        }
    }

    // ------------------------------------------------------------ sim

    /// How far through the calendar month play is (0..1), for the seasons.
    fn month_frac(&self) -> f32 {
        (self.world.month_progress() + self.acc.clamp(0.0, 1.0) / STEPS_PER_MONTH as f32).min(0.999)
    }

    fn step(&mut self, dt: f32) {
        if let Some(g) = self.free.as_mut() {
            // The free world's months, at the tile game's pace (a month
            // every 4.5 s at 1x). Its money and date show in the HUD.
            if self.speed > 0 {
                self.acc += dt * match self.speed {
                    1 => 2.0 / 3.0,
                    3 => 2.0,
                    s => 2.0 * s as f32,
                };
                while self.acc >= 3.0 {
                    self.acc -= 3.0;
                    self.free_last_month = Some(g.month_tick());
                }
            }
            self.world.month = g.month;
            self.world.money = g.money;
            return;
        }
        if self.world.collapsed.is_some() || self.speed == 0 {
            return;
        }
        // 1x: two steps every three seconds (a month every 4.5 s), 3x: two
        // a second (Kyle: a third of the old pace, which turned the months
        // over too fast; traffic and people move on real time and keep
        // theirs). Faster only for recorded tours.
        self.acc += dt * match self.speed {
            1 => 2.0 / 3.0,
            3 => 2.0,
            s => 2.0 * s as f32,
        };
        let mut n = 0;
        while self.acc >= 1.0 && n < 4 {
            self.acc -= 1.0;
            n += 1;
            let era2_before = self.world.era2();
            let era_before = self.world.era();
            let fire_before = self.world.fire_unlocked;
            let college_before = self.world.college_unlocked;
            let had_offer = self.world.offer.is_some();
            let month_before = self.world.month;
            self.world.step();
            let new_month = self.world.month != month_before;
            if !had_offer && self.world.offer.is_some() {
                self.set_speed(0);
                self.synth.play(sound::Sfx::Offer);
            }
            let burning = self.world.burning().count();
            if burning > self.burning_before {
                self.synth.play(sound::Sfx::FireBell);
                // Ease off fast-forward so the crew's run can be seen.
                if self.speed == 3 {
                    self.set_speed(1);
                }
            }
            self.burning_before = burning;
            if !era2_before && self.world.era2() {
                self.synth.play(sound::Sfx::EraChime);
                self.set_speed(0);
                self.show_toast("1915: the motor age has arrived. Paused. New tools: 9 Widen, 0 Parking, - Unrail.");
            } else if era_before != self.world.era() {
                self.synth.play(sound::Sfx::EraChime);
                self.set_speed(0);
                let (title, line) = palette(ui_era(&self.world)).card;
                let msg = format!("{}: {title}. {line}. Paused. Services are a generation behind: see the side panel.", self.world.year());
                self.show_toast(&msg);
            }
            if !fire_before && self.world.fire_unlocked {
                self.show_toast("Industry brings fire risk. Fire stations unlocked (X).");
            }
            if !college_before && self.world.college_unlocked {
                self.show_toast("A benefactor offers to endow a college. College unlocked (V).");
            }
            if !new_month {
                continue;
            }
            // Money warnings: say each once, louder as they get worse.
            let alarm = self.world.alarm_said;
            if alarm > self.alarm_seen {
                let w = &self.world;
                let msg = match alarm {
                    finance::Alarm::Falling => format!(
                        "The treasurer warns: losing ${:.0} a month; the money runs out in about {:.0} months. See the budget in the side panel.",
                        -w.trend(),
                        w.months_to_broke().unwrap_or(0.0).ceil()
                    ),
                    finance::Alarm::InTheRed => format!(
                        "Overdrawn: the bank charges 1% a month, and at -${:.0} the creditors step in. Paused. Raise taxes (F7), cut services (F3) or sell bonds (F10).",
                        -INSOLVENT_AT
                    ),
                    _ => format!(
                        "CREDITORS' NOTICE: {} months to get the balance back above -${:.0}, or they take over the town. Paused.",
                        w.notice_left().unwrap_or(0),
                        -INSOLVENT_AT
                    ),
                };
                self.show_toast(&msg);
                self.synth.play(sound::Sfx::Offer);
                if alarm >= finance::Alarm::InTheRed {
                    self.set_speed(0);
                } else if self.speed == 3 {
                    self.set_speed(1);
                }
            }
            self.alarm_seen = alarm;
            if self.world.year() >= 1930 && !self.reached_1930 {
                self.reached_1930 = true;
                self.set_speed(0);
                let msg = format!("1930 reached with {} residents (peak {}). The Depression has begun: play on to 2020.", self.world.stats.pop, self.world.peak_pop);
                self.show_toast(&msg);
            }
            if self.world.month == (END_YEAR + 1 - START_YEAR) as u32 * 12 {
                self.set_speed(0);
                let msg = format!("2020: you saw the town through rails, cars, the Depression, the boom, the malls and the return to town. {} residents (peak {}), ${:.0} in the bank.", self.world.stats.pop, self.world.peak_pop, self.world.money);
                self.show_toast(&msg);
            }
        }
        self.acc = self.acc.min(1.0);
    }

    /// Photo mode: hide the HUD for a couple of frames and save the view
    /// to ~/Pictures/era-shift (or the save folder if there's no home).
    fn take_photo(&mut self) {
        if self.photo.is_some() {
            return;
        }
        let dir = std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join("Pictures").join("era-shift")).unwrap_or_else(|| World::save_dir().join("photos"));
        if std::fs::create_dir_all(&dir).is_err() {
            self.show_toast("Could not make a folder for photos");
            return;
        }
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let name = format!("{}-{stamp}.png", self.world.date_string().replace(' ', "-"));
        if let Some(r) = self.ui_root.as_mut() {
            r.set_visible(false);
        }
        self.photo = Some((2, dir.join(name).to_string_lossy().into_owned()));
    }

    // ------------------------------------------------------------ rendering

    /// Advance the time of day and light the scene for it: sun or moon,
    /// sky, ambient light, lit windows and street lamps.
    fn daylight(&mut self, dt: f32) {
        if self.day_cycle && self.speed > 0 && self.world.collapsed.is_none() {
            // A day takes about four minutes; the night passes quicker.
            let night = self.tod >= 20.5 || self.tod < 5.0;
            self.tod = (self.tod + dt * if night { 0.22 } else { 0.1 }).rem_euclid(24.0);
        }
        let d = era_art::daylight(self.tod);
        let c3 = |c: [f32; 3]| Color::from_rgb(c[0], c[1], c[2]);
        if let Some(sun) = self.sun.as_mut() {
            sun.set_rotation(Vector3::new(-d.elevation, d.azimuth, 0.0));
            sun.set_param(Param::ENERGY, d.energy);
            sun.set_color(c3(d.color));
        }
        if let Some(sky) = self.sky_mat.as_mut() {
            sky.set_sky_top_color(c3(d.sky_top));
            sky.set_sky_horizon_color(c3(d.sky_horizon));
            sky.set_ground_horizon_color(c3(d.sky_horizon));
            let g = 0.25 * (d.ambient / 0.55);
            sky.set_ground_bottom_color(Color::from_rgb(g, g * 1.2, g));
        }
        if let Some(env) = self.env.as_mut() {
            env.set_ambient_light_energy(d.ambient);
            env.set_fog_light_color(c3([
                d.sky_horizon[0] * 0.95,
                d.sky_horizon[1] * 0.95,
                d.sky_horizon[2] * 0.98,
            ]));
        }
        // Gas and oil light is warm and dim; electric light whiter.
        let electric = self.world.era2() || self.world.year() >= 1905;
        let (win, lamp) = if electric {
            ([1.0, 0.80, 0.48], [1.0, 0.88, 0.62])
        } else {
            ([1.0, 0.60, 0.26], [1.0, 0.72, 0.38])
        };
        self.lamps_on = d.lamps;
        if let Some(m) = self.smoke_mat.as_mut() {
            m.set_shader_parameter("day", &(d.ambient / 0.55).to_variant());
        }
        // The veil over land the town doesn't own yet is unshaded: dim it
        // with the daylight, or it glows at night.
        if let Some(mut m) = self.unowned_node.as_ref().and_then(|n| n.get_material_override()).and_then(|m| m.try_cast::<StandardMaterial3D>().ok()) {
            let k = (d.ambient / 0.55).clamp(0.08, 1.0);
            m.set_albedo(Color::from_rgba(k, k, k, 1.0));
        }
        if let Some(m) = self.material.as_mut() {
            m.set_shader_parameter("lights", &d.windows.to_variant());
            m.set_shader_parameter("lamps", &d.lamps.to_variant());
            m.set_shader_parameter("day", &(d.ambient / 0.55).min(1.0).to_variant());
            m.set_shader_parameter("window_tint", &Vector3::new(win[0], win[1], win[2]).to_variant());
            m.set_shader_parameter("lamp_tint", &Vector3::new(lamp[0], lamp[1], lamp[2]).to_variant());
        }
    }

    /// Street lamps and headlamps nearest the camera light pools of ground
    /// at night: up to `MAX_POOLS` of them go to the surface shader.
    fn light_pools(&mut self, list: &[era_art::scene::Instance]) {
        const MAX_POOLS: usize = 48;
        let mut pools: Vec<(f32, Vector4)> = Vec::new();
        if self.lamps_on > 0.0 {
            let (tx, tz) = (self.target.x, self.target.z);
            let reach = (self.dist * 1.2).max(6.0);
            for inst in list {
                let (s, c) = inst.yaw.sin_cos();
                let k = inst.scale[0];
                let at = |x: f32, y: f32, z: f32| [inst.pos[0] + (c * x + s * z) * k, inst.pos[1] + y * k, inst.pos[2] + (-s * x + c * z) * k];
                // (where the light falls, radius)
                let (p, r) = match inst.model {
                    Model::Prop(era_art::models::PROP_GAS_LAMP) => (at(0.0, 0.21, 0.0), 0.32),
                    Model::Prop(era_art::models::PROP_STREET_LIGHT) => (at(0.0, 0.29, 0.09), 0.45),
                    Model::Car(_) | Model::Truck | Model::FireEngine => (at(0.0, 0.08, 0.3), 0.16),
                    Model::Streetcar => (at(0.0, 0.08, 0.42), 0.18),
                    Model::Locomotive => (at(0.0, 0.2, 0.55), 0.25),
                    _ => continue,
                };
                let d2 = (p[0] - tx).powi(2) + (p[2] - tz).powi(2);
                if d2 < reach * reach {
                    pools.push((d2, Vector4::new(p[0], p[1], p[2], r)));
                }
            }
            pools.sort_by(|a, b| a.0.total_cmp(&b.0));
            pools.truncate(MAX_POOLS);
        }
        let n = pools.len() as i32;
        let mut arr: Vec<Vector4> = pools.into_iter().map(|p| p.1).collect();
        arr.resize(MAX_POOLS, Vector4::ZERO);
        if let Some(m) = self.material.as_mut() {
            m.set_shader_parameter("pool_count", &n.to_variant());
            m.set_shader_parameter("pools", &PackedVector4Array::from(arr.as_slice()).to_variant());
        }
    }

    /// Names on the shop signs near the camera (Label3D, at most
    /// `MAX_SIGNS`, refreshed every few frames; hidden when zoomed out).
    fn shop_lettering(&mut self) {
        use godot::classes::Label3D;
        use godot::classes::label_3d::DrawFlags;
        const MAX_SIGNS: usize = 120;
        self.sign_tick = self.sign_tick.wrapping_add(1);
        if self.sign_tick % 8 != 1 && !self.sign_labels.is_empty() {
            return;
        }
        while self.sign_labels.len() < MAX_SIGNS {
            let mut l = Label3D::new_alloc();
            l.set_font_size(48);
            l.set_outline_size(0);
            l.set_draw_flag(DrawFlags::DOUBLE_SIDED, false);
            l.set_draw_flag(DrawFlags::SHADED, false);
            l.set_visible(false);
            self.base_mut().add_child(&l);
            self.sign_labels.push(l);
        }
        let near = if self.dist < 14.0 && !self.scripted_no_signs() {
            era_art::scene::shop_labels(&self.world, self.target.x, self.target.z, (self.dist * 1.1).clamp(4.0, 12.0), MAX_SIGNS)
        } else {
            Vec::new()
        };
        let night = self.lamps_on;
        for (k, l) in self.sign_labels.iter_mut().enumerate() {
            let Some(s) = near.get(k) else {
                l.set_visible(false);
                continue;
            };
            // A long name on a small board goes on two lines, broken at the
            // space nearest the middle.
            let text = sign_lines(&s.name, s.width / s.height);
            let lines = text.lines().count() as f32;
            let n = text.lines().map(|t| t.chars().count()).max().unwrap_or(4).max(4) as f32;
            // Fit the name to the face: about 0.62 em per character, lines
            // 1.15 em apart.
            let px = (s.width * 0.86 / (0.68 * 48.0 * n)).min(s.height * 0.62 / (48.0 * (1.0 + 1.15 * (lines - 1.0))));
            l.set_pixel_size(px);
            l.set_text(text.as_str());
            l.set_position(Vector3::new(s.pos[0], s.pos[1], s.pos[2]));
            l.set_rotation(Vector3::new(0.0, s.yaw, 0.0));
            // Neon and backlit signs glow after dark.
            // Neon glows after dark; a backlit pylon's letters light up
            // (warm white); painted and enamel signs fade into the dark.
            let ink = match s.style {
                2 => s.ink.map(|c| c * (1.0 + 1.6 * night)),
                3 => {
                    let lit = [1.6, 1.5, 1.3, 1.0];
                    [0, 1, 2, 3].map(|k| s.ink[k] + (lit[k] - s.ink[k]) * night)
                }
                _ => s.ink.map(|c| c * (1.0 - 0.5 * night)),
            };
            l.set_modulate(Color::from_rgba(ink[0], ink[1], ink[2], 1.0));
            l.set_visible(true);
        }
    }

    /// Screenshots of the whole valley (`--nosigns`) skip the lettering.
    fn scripted_no_signs(&self) -> bool {
        std::env::args().any(|a| a == "--nosigns")
    }

    fn render(&mut self) {
        // Seasons: snow and autumn colour from the time of year.
        let month = (self.world.month % 12) as f32 + self.month_frac();
        if let Some(m) = self.material.as_mut() {
            m.set_shader_parameter("snow", &era_art::snow_cover(month).to_variant());
            m.set_shader_parameter("autumn", &era_art::autumn(month).to_variant());
            m.set_shader_parameter("bare", &era_art::bare_trees(month).to_variant());
            m.set_shader_parameter("season", &month.to_variant());
        }
        if self.free.is_some() {
            self.render_free();
            return;
        }
        let key = (self.world.month, self.overlay, self.world.tiles.iter().filter(|t| t.kind != Kind::Empty || t.levee).count());
        if self.terrain_key != Some(key) {
            let mesh = to_array_mesh(&terrain::terrain(&self.world, self.overlay));
            if let Some(t) = self.terrain_node.as_mut() {
                t.set_mesh(&mesh);
            }
            // The land and sea beyond the map follow the town's edges (a
            // loaded town's, not the valley that was there before).
            if let Some(mut n) = self.base().try_get_node_as::<MeshInstance3D>("Around") {
                n.set_mesh(&to_array_mesh(&terrain::surroundings(&self.world)));
            }
            self.terrain_key = Some(key);
        }
        self.scene.month_frac = self.month_frac();
        let mut list = self.scene.instances(&self.world, self.overlay, self.clock);
        // A soft chime when a building near the middle of the view finishes
        // going up, at most one a second, and only when zoomed in enough to
        // see it.
        if self.dist < 30.0 && self.clock - self.last_chime > 1.0 {
            let (x, z) = (self.target.x, self.target.z);
            let near = self.scene.finished.iter().any(|&i| {
                let c = era_art::scene::tile_centre(i);
                (c[0] - x).hypot(c[2] - z) < self.dist * 0.45
            });
            if near {
                self.synth.play(sound::Sfx::Done);
                self.last_chime = self.clock;
            }
        }
        if let Some(l) = self.variants {
            list.extend(variant_instances(l));
        }
        // --people: every look of pedestrian in a line, mid-stride in front
        // and passing (feet together) behind, three times life size.
        static PEOPLE: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::args().any(|a| a == "--people"));
        if *PEOPLE {
            use era_art::models::{PED_FRAMES, PED_LOOKS};
            for look in 0..PED_LOOKS {
                for (row, f) in [(0, 2u8), (1, 0)] {
                    let mut i = era_art::Instance::new(Model::Pedestrian(look * PED_FRAMES + f), [OX as f32 + 20.0 + 0.1 * look as f32, 0.02, OY as f32 + 20.0 - 0.25 * row as f32], 0.5);
                    i.scale = [3.0, 3.0, 3.0];
                    list.push(i);
                }
            }
        }
        if self.gallery {
            list.extend(gallery_instances());
        }
        if self.later_gallery {
            let rows: [fn(u8, u8, u8) -> Model; 4] = [Model::Works, Model::Block, Model::Retail, Model::House];
            for (r, f) in rows.iter().enumerate() {
                for st in 0..era_art::models::LATER_STYLES {
                    for l in 1..=3u8 {
                        let x = 13.0 + 4.4 * st as f32 + 1.25 * (l - 1) as f32;
                        list.push(era_art::Instance::new(f(st, (st + l) % era_art::models::LATER_VARIANTS, l), [x, 0.0, 38.0 + 1.4 * r as f32], 0.0));
                    }
                }
            }
            // Behind: the second house form of each decade, variants 3-5.
            for st in 0..era_art::models::LATER_STYLES {
                for k in 0..3u8 {
                    let l = if k == 2 { 3 } else { 2 };
                    list.push(era_art::Instance::new(Model::House(st, 3 + k, l), [13.0 + 4.4 * st as f32 + 1.25 * k as f32, 0.0, 36.6], 0.0));
                }
            }
            // In front: schools by generation, then the mall's life.
            let civic = [Model::School, Model::SchoolGen(0), Model::SchoolGen(1), Model::SchoolGen(2), Model::Mall(0), Model::Mall(1), Model::TownCentre];
            for (k, m) in civic.into_iter().enumerate() {
                list.push(era_art::Instance::new(m, [13.6 + 2.3 * k as f32, 0.0, 44.0], 0.0));
            }
        }
        if self.dense_gallery {
            use era_art::models::{HIGHRISE_STYLES, LATER_VARIANTS, TOWNHOUSE_STYLES};
            for st in 0..TOWNHOUSE_STYLES {
                list.push(era_art::Instance::new(Model::Townhouse(st, st % LATER_VARIANTS, 2), [13.0 + 1.3 * st as f32, 0.0, 43.5], 0.0));
            }
            for (k, st) in [0u8, 2].into_iter().enumerate() {
                for l in 1..=3u8 {
                    list.push(era_art::Instance::new(Model::Block(st, l % LATER_VARIANTS, l), [20.5 + 1.25 * (3 * k as u8 + l - 1) as f32, 0.0, 43.5], 0.0));
                }
            }
            let rows: [fn(u8, u8, u8) -> Model; 2] = [Model::Tower, Model::Office];
            for (r, f) in rows.iter().enumerate() {
                for st in 0..HIGHRISE_STYLES {
                    for l in 1..=3u8 {
                        let x = 13.0 + 4.2 * st as f32 + 1.3 * (l - 1) as f32;
                        list.push(era_art::Instance::new(f(st, (st + l) % LATER_VARIANTS, l), [x, 0.0, 40.5 - 3.0 * r as f32], 0.0));
                    }
                }
            }
        }
        list.extend(self.traffic.instances());
        era_art::scene::lift(&self.world, &mut list);
        self.light_pools(&list);
        self.shop_lettering();
        let mut by_model: HashMap<Model, Vec<f32>> = HashMap::new();
        for inst in &list {
            let (s, c) = inst.yaw.sin_cos();
            let [sx, sy, sz] = inst.scale;
            let [px, py, pz] = inst.pos;
            let t = inst.tint;
            // 3x4 row-major transform (rotation about Y times scale), then colour.
            by_model.entry(inst.model).or_default().extend_from_slice(&[
                c * sx, 0.0, s * sz, px, 0.0, sy, 0.0, py, -s * sx, 0.0, c * sz, pz, t[0], t[1], t[2], t[3],
            ]);
        }
        for (model, mm) in self.multis.iter_mut() {
            let buf = by_model.remove(model).unwrap_or_default();
            let n = (buf.len() / 16) as i32;
            if mm.get_instance_count() != n {
                mm.set_instance_count(n);
            }
            if n > 0 {
                mm.set_buffer(&PackedFloat32Array::from(buf.as_slice()));
            }
        }
        // Tool preview highlight
        let mut cells: Vec<usize> = match (self.drag, self.hover) {
            (Some(a), Some(b)) => drag_cells(self.tool, a, b),
            (Some(a), None) => drag_cells(self.tool, a, a),
            (None, Some(b)) => vec![idx(b.0, b.1)],
            _ => Vec::new(),
        };
        if self.tool == Tool::BuyLand
            && let Some(&i) = cells.first()
        {
            cells = era_sim::land::parcel_tiles(era_sim::land::parcel_of(i)).collect();
        }
        // A service shows its whole footprint where it would go; red where
        // it won't fit.
        let mut refused = false;
        if let Tool::Service(s) = self.tool
            && let Some(&i) = cells.first()
        {
            let w = &self.world;
            if w.service_at(i) == Some(s) {
                cells = w.site_of(w.anchor(i)).tiles().collect();
            } else {
                match w.service_site(s, i, w.turn) {
                    Ok(site) => cells = site.tiles().collect(),
                    Err(_) => {
                        refused = true;
                        let (a, b) = s.footprint();
                        let (a, b) = if w.turn { (b, a) } else { (a, b) };
                        let (x, z) = (i % W, i / W);
                        cells = (0..b).flat_map(|dz| (0..a).map(move |dx| (x + dx, z + dz))).filter(|&(x, z)| x < W && z < H).map(|(x, z)| idx(x, z)).collect();
                    }
                }
            }
        }
        // Bulldozing any part of a big building takes all of it.
        if self.tool == Tool::Bulldoze {
            let w = &self.world;
            let mut more = Vec::new();
            for &i in &cells {
                if matches!(w.tiles[i].kind, Kind::Service(_) | Kind::Annex(_)) {
                    for j in w.site_of(w.anchor(i)).tiles() {
                        if !cells.contains(&j) && !more.contains(&j) {
                            more.push(j);
                        }
                    }
                }
            }
            cells.extend(more);
        }
        // Shade the land the town doesn't own (rebuilt when that changes).
        if self.owned_key.as_deref() != Some(&self.world.owned[..]) {
            self.owned_key = Some(self.world.owned.clone());
            let mut sm = ArtMesh::new();
            for i in 0..N {
                if self.world.owns(i) {
                    continue;
                }
                let (x, z) = ((i % W) as f32, (i / W) as f32);
                let y = |px: f32, pz: f32| terrain::surface_y(&self.world, px, pz) + 0.06;
                let c = [x + 0.5, y(x + 0.5, z + 0.5) - 1.0, z + 0.5];
                sm.quad_out([x, y(x, z), z], [x + 1.0, y(x + 1.0, z), z], [x + 1.0, y(x + 1.0, z + 1.0), z + 1.0], [x, y(x, z + 1.0), z + 1.0], [0.08, 0.06, 0.05, 0.32], c);
            }
            if let Some(n) = self.unowned_node.as_mut() {
                n.set_mesh(&to_array_mesh(&sm));
            }
        }
        // Drape the highlight over hills and decks (a 4x4 grid per tile), and
        // draw it without depth testing so slopes and buildings can't hide it.
        let mut hm = ArtMesh::new();
        const SUB: usize = 4;
        for &i in &cells {
            let (x, z) = ((i % W) as f32 + 0.03, (i / W) as f32 + 0.03);
            let step = 0.94 / SUB as f32;
            let y = |px: f32, pz: f32| terrain::surface_y(&self.world, px, pz) + 0.05;
            for a in 0..SUB {
                for b in 0..SUB {
                    let (x0, z0) = (x + a as f32 * step, z + b as f32 * step);
                    let (x1, z1) = (x0 + step, z0 + step);
                    let c = [0.5 * (x0 + x1), y(0.5 * (x0 + x1), 0.5 * (z0 + z1)) - 1.0, 0.5 * (z0 + z1)];
                    let col = if refused { [0.95, 0.2, 0.15, 0.55] } else { [1.0, 0.7, 0.15, 0.55] };
                    hm.quad_out([x0, y(x0, z0), z0], [x1, y(x1, z0), z0], [x1, y(x1, z1), z1], [x0, y(x0, z1), z1], col, c);
                }
            }
        }
        if let Some(h) = self.highlight.as_mut() {
            h.set_mesh(&to_array_mesh(&hm));
        }
    }

    /// Draw the free world: its ground and water, the land around it, its
    /// woods, and a marker at the point under the cursor.
    fn render_free(&mut self) {
        // --fps: report the frame rate now and then (free-world timing).
        static FPS: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::args().any(|a| a == "--fps"));
        if *FPS && (self.clock % 2.0) < 0.02 && self.clock > 1.0 {
            godot_print!("[free] fps {:.0}", godot::classes::Engine::singleton().get_frames_per_second());
        }
        let Some(game) = self.free.as_ref() else { return };
        let key = era_art::ways::key(game);
        if self.free_drawn != Some(key) {
            let mut ground = era_art::freeworld::terrain(&game.map);
            ground.append(&era_art::ways::ways(game), 0.0, [0.0, 0.0, 0.0]);
            let ground = to_array_mesh(&ground);
            let around = to_array_mesh(&era_art::freeworld::surroundings(&game.map));
            let trees = era_art::freeworld::trees(&game.map, &era_art::freetown::clear_mask(game));
            if let Some(t) = self.terrain_node.as_mut() {
                t.set_mesh(&ground);
            }
            if let Some(mut n) = self.base().try_get_node_as::<MeshInstance3D>("Around") {
                n.set_mesh(&around);
            }
            self.free_trees = trees;
            self.free_drawn = Some(key);
        }
        let all = self.free_zone.is_some();
        let (pk, zoned) = {
            let game = self.free.as_ref().unwrap();
            (era_art::freetown::key(game, all), game.plots.iter().filter(|p| !p.bare()).count() + 1000 * game.services.len())
        };
        if self.free_plots_key != Some(pk) {
            let game = self.free.as_ref().unwrap();
            let mesh = to_array_mesh(&era_art::freetown::plots(game, all));
            // Woods give way to zoned and built plots.
            let trees = (self.free_plots_key.is_none() || zoned != self.free_trees_zoned).then(|| era_art::freeworld::trees(&game.map, &era_art::freetown::clear_mask(game)));
            let mat = self.terrain_node.as_ref().and_then(|t| t.get_material_override());
            if self.base().try_get_node_as::<MeshInstance3D>("FreePlots").is_none() {
                let mut n = MeshInstance3D::new_alloc();
                n.set_name("FreePlots");
                if let Some(m) = &mat {
                    n.set_material_override(m);
                }
                self.base_mut().add_child(&n);
            }
            if let Some(mut n) = self.base().try_get_node_as::<MeshInstance3D>("FreePlots") {
                n.set_mesh(&mesh);
            }
            if let Some(t) = trees {
                self.free_trees = t;
                self.free_trees_zoned = zoned;
            }
            self.free_plots_key = Some(pk);
        }
        // The overlay's layer, redrawn monthly and when it changes.
        let ok = (self.free_overlay, self.free.as_ref().unwrap().month, pk);
        if self.free_overlay_key != Some(ok) {
            self.free_overlay_key = Some(ok);
            let mesh = to_array_mesh(&era_art::freeoverlay::mesh(self.free.as_ref().unwrap(), self.free_overlay));
            if self.base().try_get_node_as::<MeshInstance3D>("FreeOverlay").is_none() {
                let mut n = MeshInstance3D::new_alloc();
                n.set_name("FreeOverlay");
                if let Some(m) = self.unowned_node.as_ref().and_then(|u| u.get_material_override()) {
                    n.set_material_override(&m);
                }
                n.set_cast_shadows_setting(godot::classes::geometry_instance_3d::ShadowCastingSetting::OFF);
                self.base_mut().add_child(&n);
            }
            if let Some(mut n) = self.base().try_get_node_as::<MeshInstance3D>("FreeOverlay") {
                n.set_mesh(&mesh);
            }
        }
        let Some(game) = self.free.as_ref() else { return };
        let map = &game.map;
        let mut by_model: HashMap<Model, Vec<f32>> = HashMap::new();
        let moving = self.free_traffic.instances();
        let mut town = era_art::freetown::buildings(game, self.clock, self.free_overlay);
        town.extend(era_art::freetown::services(game));
        for inst in self.free_trees.iter().chain(moving.iter()).chain(town.iter()) {
            let (s, c) = inst.yaw.sin_cos();
            let [sx, sy, sz] = inst.scale;
            let [px, py, pz] = inst.pos;
            let t = inst.tint;
            by_model.entry(inst.model).or_default().extend_from_slice(&[
                c * sx, 0.0, s * sz, px, 0.0, sy, 0.0, py, -s * sx, 0.0, c * sz, pz, t[0], t[1], t[2], t[3],
            ]);
        }
        for (model, mm) in self.multis.iter_mut() {
            let buf = by_model.remove(model).unwrap_or_default();
            let n = (buf.len() / 16) as i32;
            if mm.get_instance_count() != n {
                mm.set_instance_count(n);
            }
            if n > 0 {
                mm.set_buffer(&PackedFloat32Array::from(buf.as_slice()));
            }
        }
        // The way being drawn: its centre line (red where it can't be
        // built) and its points; else a small disc under the cursor.
        let mut hm = ArtMesh::new();
        if let Some(b) = self.free_curve() {
            let (plan, _, _) = game.plan_way(&b, self.free_way, self.free_raised);
            let col = if plan.problem.is_some() { [0.95, 0.2, 0.15, 0.7] } else { [1.0, 0.7, 0.15, 0.7] };
            let h = self.free_way.half();
            let sm = era_world::geom::samples(&b);
            let y = |p: [f32; 2], t: f32| {
                let e = plan.elev.0 + (plan.elev.1 - plan.elev.0) * t;
                era_art::freeworld::surface_y(map, p[0], p[1]) + 0.05 + e
            };
            for w in sm.windows(2) {
                let (a, c) = (w[0].1, w[1].1);
                let d = era_world::geom::norm(era_world::geom::sub(c, a));
                let n = era_world::geom::left(d);
                let q = |p: [f32; 2], o: f32| [p[0] + n[0] * o, p[1] + n[1] * o];
                let (ya, yc) = (y(a, w[0].0), y(c, w[1].0));
                let (p0, p1, p2, p3) = (q(a, -h), q(a, h), q(c, h), q(c, -h));
                hm.quad_out([p0[0], ya, p0[1]], [p1[0], ya, p1[1]], [p2[0], yc, p2[1]], [p3[0], yc, p3[1]], [col[0], col[1], col[2], 0.35], [a[0], ya - 1.0, a[1]]);
                let (r0, r1, r2, r3) = (q(a, -0.04), q(a, 0.04), q(c, 0.04), q(c, -0.04));
                hm.quad_out([r0[0], ya + 0.005, r0[1]], [r1[0], ya + 0.005, r1[1]], [r2[0], yc + 0.005, r2[1]], [r3[0], yc + 0.005, r3[1]], col, [a[0], ya - 1.0, a[1]]);
            }
        }
        if let (Some(kind), Some(p)) = (self.free_service, self.free_hover) {
            let y = |v: [f32; 2]| era_art::freeworld::surface_y(map, v[0], v[1]) + 0.05;
            let (site, col) = match era_world::services::place(game, kind, p) {
                Ok((site, _)) => (Some(site), [0.3, 0.9, 0.4, 0.45]),
                // Show where it would go anyway, in red.
                Err(_) => (era_world::services::site_at(&game.net, kind, p).ok().map(|x| x.0), [0.95, 0.3, 0.2, 0.45]),
            };
            if let Some(site) = site {
                let c = site.corners;
                hm.quad_out([c[0][0], y(c[0]), c[0][1]], [c[1][0], y(c[1]), c[1][1]], [c[2][0], y(c[2]), c[2][1]], [c[3][0], y(c[3]), c[3][1]], col, [c[0][0], y(c[0]) - 1.0, c[0][1]]);
            }
        } else if let (Some(zone), Some(p)) = (self.free_zone, self.free_hover) {
            let shift = godot::classes::Input::singleton().is_key_pressed(Key::SHIFT);
            let col = match zone {
                Some(z) => era_art::freetown::zone_colour(z),
                None => [0.9, 0.3, 0.2, 1.0],
            };
            let col = [col[0], col[1], col[2], 0.45];
            if let Some(k) = game.plot_at(p) {
                let pk = &game.plots[k];
                let (st, l) = (pk.street, pk.left);
                for q in game.plots.iter().filter(|q| if shift { q.street == st && q.left == l } else { std::ptr::eq(*q, pk) }) {
                    let c = era_world::plots::centroid(&q.poly);
                    let y = |v: [f32; 2]| era_art::freeworld::surface_y(map, v[0], v[1]) + 0.05;
                    for w in 0..q.poly.len() {
                        let (a, b) = (q.poly[w], q.poly[(w + 1) % q.poly.len()]);
                        hm.tri_out([c[0], y(c), c[1]], [a[0], y(a), a[1]], [b[0], y(b), b[1]], col, [c[0], y(c) - 1.0, c[1]]);
                    }
                }
            }
        } else if let Some(p) = self.free_hover.map(|p| self.free_snap(p)) {
            let y = |x: f32, z: f32| era_art::freeworld::surface_y(map, x, z) + 0.04;
            let (r, n) = (0.35, 20);
            let c = [p[0], y(p[0], p[1]), p[1]];
            for k in 0..n {
                let (a0, a1) = (k as f32 / n as f32 * std::f32::consts::TAU, (k + 1) as f32 / n as f32 * std::f32::consts::TAU);
                let (x0, z0) = (p[0] + r * a0.cos(), p[1] + r * a0.sin());
                let (x1, z1) = (p[0] + r * a1.cos(), p[1] + r * a1.sin());
                hm.tri_out(c, [x0, y(x0, z0), z0], [x1, y(x1, z1), z1], [1.0, 0.7, 0.15, 0.55], [c[0], c[1] - 1.0, c[2]]);
            }
        }
        if let Some(h) = self.highlight.as_mut() {
            h.set_mesh(&to_array_mesh(&hm));
        }
    }

    /// Snap a point to a node of the network (within 0.45) or onto a way
    /// (within 0.35) of the kind being drawn.
    fn free_snap(&self, p: [f32; 2]) -> [f32; 2] {
        let Some(g) = &self.free else { return p };
        let road = self.free_way.is_road();
        if let Some(n) = g.net.nearest_node(p, 0.45, |s| s.way.is_road() == road) {
            return g.net.nodes[n].p;
        }
        if let Some((_, _, q, _)) = g.net.nearest_on(p, 0.35, |s| s.way.is_road() == road) {
            return q;
        }
        p
    }

    /// The way being drawn, from its start (through a bend) to the point
    /// under the cursor.
    fn free_curve(&self) -> Option<era_world::geom::Bez> {
        self.free_curve_to(self.free_hover?)
    }

    /// The way being drawn, ending at p (snapped).
    fn free_curve_to(&self, p: [f32; 2]) -> Option<era_world::geom::Bez> {
        let end = self.free_snap(p);
        match self.free_pts.as_slice() {
            [a] => Some(era_world::geom::straight(*a, end)),
            [a, via] => Some(era_world::geom::bent(*a, *via, end)),
            _ => None,
        }
    }

    /// The free world's mouse and keys: lay ways, bend them, bulldoze.
    /// Returns whether the event was used.
    fn free_input(&mut self, event: &Gd<InputEvent>) -> bool {
        use era_world::net::Way;
        // Painting zones over plots while the button is held.
        if let Ok(mm) = event.clone().try_cast::<InputEventMouseMotion>() {
            if self.free_painting
                && let Some(zone) = self.free_zone
                && let Some(p) = self.pick_free(mm.get_position())
                && let Some(g) = self.free.as_mut()
                && let Some(k) = g.plot_at(p)
            {
                g.zone_plot(k, zone);
            }
            return false;
        }
        if let Ok(k) = event.clone().try_cast::<InputEventKey>() {
            if !k.is_pressed() || k.is_echo() {
                return false;
            }
            let pick = |w: Way| Some(w);
            let way = match k.get_keycode() {
                Key::KEY_1 => pick(Way::Lane),
                Key::KEY_2 => pick(Way::Street),
                Key::KEY_3 => pick(Way::Avenue),
                Key::KEY_4 => pick(Way::Boulevard),
                Key::KEY_5 => pick(Way::Expressway),
                Key::KEY_6 => pick(Way::Rail),
                _ => None,
            };
            if let Some(w) = way {
                self.free_way = w;
                self.free_dozer = false;
                self.free_tram = false;
                self.free_line = None;
                self.free_parking = false;
                self.free_zone = None;
                self.free_service = None;
                self.free_pts.clear();
                return true;
            }
            use era_world::plots::Zone;
            let zone = match k.get_keycode() {
                Key::KEY_7 => Some(Some(Zone::Res)),
                Key::KEY_8 => Some(Some(Zone::Com)),
                Key::KEY_9 => Some(Some(Zone::Ind)),
                Key::KEY_0 => Some(Some(Zone::Farm)),
                Key::U => Some(None),
                _ => None,
            };
            if zone.is_some() {
                self.free_zone = zone;
                self.free_service = None;
                self.free_dozer = false;
                self.free_tram = false;
                self.free_line = None;
                self.free_parking = false;
                self.free_pts.clear();
                return true;
            }
            match k.get_keycode() {
                Key::R => self.free_raised = !self.free_raised,
                Key::O => {
                    // Cycle the overlays (shift: back), off between.
                    let list = Overlay::LIST;
                    let now = list.iter().position(|o| o.0 == self.free_overlay);
                    let n = list.len() as i32 + 1;
                    let cur = now.map(|i| i as i32 + 1).unwrap_or(0);
                    let next = (cur + if k.is_shift_pressed() { n - 1 } else { 1 }) % n;
                    self.free_overlay = if next == 0 { Overlay::None } else { list[(next - 1) as usize].0 };
                    let msg = match list.iter().find(|o| o.0 == self.free_overlay) {
                        Some(o) => format!("Overlay: {} ({})", o.2, self.free_overlay.legend()),
                        None => "Overlay off".to_string(),
                    };
                    self.show_toast(&msg);
                }
                Key::B => {
                    use era_world::services::Service;
                    let all = Service::ALL;
                    self.free_service = Some(match self.free_service {
                        Some(s) => all[(all.iter().position(|&x| x == s).unwrap() + 1) % all.len()],
                        None => all[0],
                    });
                    self.free_zone = None;
                    self.free_dozer = false;
                self.free_tram = false;
                self.free_line = None;
                self.free_parking = false;
                    self.free_pts.clear();
                }
                Key::Y | Key::L | Key::K | Key::J => {
                    let act = match k.get_keycode() {
                        Key::Y => free_ui::FreeAct::Sewer,
                        Key::L => free_ui::FreeAct::Levee,
                        Key::J => free_ui::FreeAct::Pave,
                        _ => free_ui::FreeAct::Land,
                    };
                    self.free_line = if self.free_line == Some(act) { None } else { Some(act) };
                    self.free_tram = false;
                    self.free_parking = false;
                    self.free_dozer = false;
                    self.free_zone = None;
                    self.free_service = None;
                    self.free_pts.clear();
                }
                Key::P => {
                    self.free_line = None;
                    self.free_parking = !self.free_parking;
                    self.free_tram = false;
                self.free_line = None;
                    self.free_dozer = false;
                    self.free_zone = None;
                    self.free_service = None;
                    self.free_pts.clear();
                }
                Key::T => {
                    self.free_parking = false;
                    self.free_tram = !self.free_tram;
                    self.free_line = None;
                    self.free_dozer = false;
                    self.free_zone = None;
                    self.free_service = None;
                    self.free_pts.clear();
                }
                Key::X => {
                    self.free_tram = false;
                self.free_line = None;
                self.free_parking = false;
                    self.free_dozer = !self.free_dozer;
                    self.free_zone = None;
                    self.free_service = None;
                    self.free_pts.clear();
                }
                Key::ESCAPE if !self.free_pts.is_empty() || self.free_zone.is_some() || self.free_service.is_some() => {
                    self.free_pts.clear();
                    self.free_zone = None;
                    self.free_service = None;
                }
                _ => return self.free_swallow(&k),
            }
            return true;
        }
        if let Ok(mb) = event.clone().try_cast::<InputEventMouseButton>()
            && mb.get_button_index() == MouseButton::LEFT
        {
            if !mb.is_pressed() {
                self.free_painting = false;
                return true;
            }
            let Some(p) = self.pick_free(mb.get_position()) else { return true };
            if let Some(kind) = self.free_service {
                let g = self.free.as_mut().unwrap();
                // A service's tool on one of its own refits it.
                let on = g.service_at(p).filter(|&k| g.services[k].kind == kind);
                let r = match on {
                    Some(k) => g.modernise(k),
                    None => g.build_service(kind, p).map(|c| (c, kind.name())),
                };
                match r {
                    Ok((cost, what)) => {
                        self.synth.play(sound::Sfx::Build);
                        self.show_toast(&format!("{what}, ${cost:.0}"));
                    }
                    Err(why) => {
                        self.synth.play(sound::Sfx::Denied);
                        self.show_toast(&why);
                    }
                }
                return true;
            }
            if let Some(zone) = self.free_zone {
                let g = self.free.as_mut().unwrap();
                match g.plot_at(p) {
                    Some(k) if mb.is_shift_pressed() => {
                        let (n, cost) = g.zone_side(k, zone);
                        self.synth.play(if n > 0 { sound::Sfx::Build } else { sound::Sfx::Denied });
                        if n > 0 {
                            self.show_toast(&format!("{n} plots, ${cost:.0}"));
                        }
                    }
                    Some(k) => {
                        let done = g.zone_plot(k, zone).is_some();
                        self.synth.play(if done { sound::Sfx::Build } else { sound::Sfx::Denied });
                        self.free_painting = true;
                    }
                    None => self.synth.play(sound::Sfx::Denied),
                }
                return true;
            }
            match self.free_line {
                Some(free_ui::FreeAct::Sewer) => {
                    match self.free.as_mut().map(|g| g.lay_sewer(p)) {
                        Some(Ok(_)) => self.synth.play(sound::Sfx::Build),
                        Some(Err(why)) => {
                            self.synth.play(sound::Sfx::Denied);
                            self.show_toast(&why);
                        }
                        None => {}
                    }
                    return true;
                }
                Some(free_ui::FreeAct::Pave) => {
                    match self.free.as_mut().map(|g| g.pave(p)) {
                        Some(Ok((cost, what))) => {
                            self.synth.play(sound::Sfx::Build);
                            self.show_toast(&format!("Paved with {what}, ${cost:.0}"));
                        }
                        Some(Err(why)) => {
                            self.synth.play(sound::Sfx::Denied);
                            self.show_toast(&why);
                        }
                        None => {}
                    }
                    return true;
                }
                Some(free_ui::FreeAct::Land) => {
                    match self.free.as_mut().map(|g| g.buy_land(p)) {
                        Some(Ok(cost)) => {
                            self.synth.play(sound::Sfx::Build);
                            self.show_toast(&format!("Bought the land, ${cost:.0}"));
                        }
                        Some(Err(why)) => {
                            self.synth.play(sound::Sfx::Denied);
                            self.show_toast(&why);
                        }
                        None => {}
                    }
                    return true;
                }
                Some(free_ui::FreeAct::Levee) => {
                    if let Some(&a) = self.free_pts.first() {
                        match self.free.as_mut().map(|g| g.build_levee(a, p)) {
                            Some(Ok(_)) => {
                                self.synth.play(sound::Sfx::Build);
                                self.free_pts = vec![p];
                            }
                            Some(Err(why)) => {
                                self.synth.play(sound::Sfx::Denied);
                                self.show_toast(&why);
                            }
                            None => {}
                        }
                    } else {
                        self.free_pts = vec![p];
                    }
                    return true;
                }
                _ => {}
            }
            if self.free_parking {
                let r = self.free.as_mut().map(|g| match g.plot_at(p) {
                    Some(k) => g.make_parking(k),
                    None => Err("Parking lots go on plots".to_string()),
                });
                match r {
                    Some(Ok(_)) => self.synth.play(sound::Sfx::Build),
                    Some(Err(why)) => {
                        self.synth.play(sound::Sfx::Denied);
                        self.show_toast(&why);
                    }
                    None => {}
                }
                return true;
            }
            if self.free_tram {
                match self.free.as_mut().map(|g| g.toggle_tram(p)) {
                    Some(Ok(_)) => self.synth.play(sound::Sfx::Build),
                    Some(Err(why)) => {
                        self.synth.play(sound::Sfx::Denied);
                        self.show_toast(&why);
                    }
                    None => {}
                }
                return true;
            }
            if self.free_dozer {
                if self.free.as_ref().is_some_and(|g| !g.owns(p)) {
                    self.synth.play(sound::Sfx::Denied);
                    self.show_toast("The town doesn't own that land");
                    return true;
                }
                let gone = self.free.as_mut().and_then(|g| g.bulldoze_at(p));
                self.synth.play(if gone.is_some() { sound::Sfx::Bulldoze } else { sound::Sfx::Denied });
                return true;
            }
            let p = self.free_snap(p);
            if self.free_pts.is_empty() {
                self.free_pts.push(p);
            } else if mb.is_shift_pressed() && self.free_pts.len() == 1 {
                self.free_pts.push(p);
            } else if let Some(b) = self.free_curve_to(p) {
                let (way, raised) = (self.free_way, self.free_raised);
                let plan = self.free.as_mut().map(|g| g.build_way(&b, way, raised)).unwrap_or_default();
                match plan.problem {
                    None => {
                        self.synth.play(sound::Sfx::Build);
                        self.free_pts = vec![b[3]];
                    }
                    Some(why) => {
                        self.synth.play(sound::Sfx::Denied);
                        self.show_toast(&why);
                    }
                }
            }
            return true;
        }
        false
    }

    // ------------------------------------------------------------ hud

    fn show_toast(&mut self, msg: &str) {
        if let Some(t) = self.toast.as_mut() {
            t.set_text(msg);
        }
        if let Some(p) = self.toast_panel.as_mut() {
            p.set_visible(true);
            p.reset_size();
        }
        self.toast_left = 3.0 + msg.len() as f32 / 25.0;
    }

    fn update_ui(&mut self, dt: f32) {
        // The demand meter and the Undo button, a few times a second.
        self.demand_t -= dt;
        if self.demand_t <= 0.0 {
            self.demand_t = 0.4;
            let d = self.world.demand();
            for (fill, v) in self.demand_fills.iter_mut().zip(d) {
                let half = DEMAND_W / 2.0;
                let w = (v.abs() * half).max(1.0);
                fill.set_position(Vector2::new(if v >= 0.0 { half } else { half - w }, 0.0));
                fill.set_size(Vector2::new(w, 9.0));
                fill.set_color(if v >= 0.0 { rgba(0.25, 0.62, 0.3, 1.0) } else { rgba(0.78, 0.3, 0.25, 1.0) });
            }
            let ready = self.world.undo_ready().map(|s| s.to_string());
            if let Some(b) = self.undo_button.as_mut() {
                b.set_disabled(ready.is_none());
                b.set_tooltip_text(&match ready {
                    Some(w) => format!("Undo: {w}"),
                    None => "Nothing to undo (builds can be undone for six months)".to_string(),
                });
            }
        }
        // A new era: the title card comes up and the UI changes its skin.
        let era = ui_era(&self.world);
        // (Not over the free world yet: its eras come with milestone E.)
        if era != self.ui_era && self.era_card_t.is_none() && self.free.is_none() {
            self.era_card_t = Some(0.0);
        }
        let w = &self.world;
        let st = &w.stats;
        let era = w.era_name();
        let mut top = format!(
            "{} {:02}:{:02}  {}    Pop {}    {} ({:+.0}/mo{})    Tax {:.0}%    Vacant {:.0}%    Jobless {:.0}%    Jobs {}",
            w.date_string(),
            self.tod as u32,
            ((self.tod.fract()) * 60.0) as u32 / 10 * 10,
            era,
            st.pop,
            finance::dollars(w.money),
            w.trend(),
            w.money_outlook(),
            w.tax_pct(),
            st.vacancy * 100.0,
            st.unemployment * 100.0,
            st.jobs
        );
        // While the town lives on its own farms, show how well they feed it.
        let (_, food_share, food_matters) = w.food();
        if food_matters > 0.3 {
            top += &format!("    Food {:.0}% home-grown", food_share * 100.0);
        }
        let yf = w.year_f();
        if yf >= WARN_YEAR as f32 && yf < SHIFT_YEAR as f32 {
            top += &format!("    Motor age in {:.1} yrs", SHIFT_YEAR as f32 - yf);
        }
        if let Some(c) = &w.collapsed {
            top = format!("THE TOWN HAS COLLAPSED: {c}  (Enter to start over)");
        }
        let trips = (st.walk_trips + st.transit_trips + st.car_trips).max(1) as f32;
        let info = format!(
            "Commutes: walk {:.0}%  tram {:.0}%  car {:.0}%\nAvg commute {:.0} min   Car owners {:.0}%\nTruck freight {:.0}%   Abandoned {}\nCrime {:.0}%   Fires {} ({} lost)\nServices ${:.0}/mo   Peak pop {}{}\nTool: {}{}",
            st.walk_trips as f32 / trips * 100.0,
            st.transit_trips as f32 / trips * 100.0,
            st.car_trips as f32 / trips * 100.0,
            st.avg_commute,
            w.car_share() * 100.0,
            w.truck_share() * 100.0,
            st.abandoned,
            st.crime * 100.0,
            w.fires_total,
            w.burned_total,
            st.service_upkeep,
            w.peak_pop,
            {
                let (cost, svc, bad, roads) = w.modernise_bill();
                if cost > 0.0 {
                    format!(
                        "\nBehind the times: {svc} service(s), {}% of streets\n  ${cost:.0} to bring up to date",
                        if roads > 0 { bad * 100 / roads } else { 0 }
                    )
                } else {
                    String::new()
                }
            },
            if self.tool == Tool::Road {
                if self.elevated { "Road, ELEVATED (PgDn: ground)" } else { "Road (PgUp: elevated)" }
            } else if self.tool == Tool::Rail {
                if self.elevated { "Rail, RAISED (PgDn: ground)" } else { "Rail (PgUp: raised)" }
            } else {
                self.tool.name()
            },
            if self.overlay != Overlay::None { format!("\nOverlay: {}", self.overlay.legend()) } else { String::new() },
        );
        let hover = match (self.free.as_ref().map(|g| &g.map), self.free_hover) {
            (Some(m), Some(p)) => {
                let what = match m.water.kind_at(p) {
                    Some(era_world::water::WaterKind::Sea) => "the sea",
                    Some(era_world::water::WaterKind::River) => "the river",
                    Some(era_world::water::WaterKind::Lake) => "a lake",
                    None if m.wet(p) => "water",
                    None if m.ground.woods.sample(p) > 0.4 => "woods",
                    None => "open land",
                };
                let place = format!("{what} at {:.1}, {:.1}; height {:.2}, slope {:.0}%", p[0] - OX as f32, p[1] - OY as f32, m.height(p) - era_world::water::SHORE, m.ground.slope(p) * 100.0);
                let g = self.free.as_ref().unwrap();
                let tool = if self.free_dozer {
                    "Bulldoze (X)".to_string()
                } else if self.free_line == Some(free_ui::FreeAct::Land) {
                    let what = match era_world::land::parcel_of(p).map(|k| g.land_refused(k)) {
                        Some(None) => format!("${:.0} for this square", g.land_cost()),
                        Some(Some(why)) => why,
                        None => "off the map".into(),
                    };
                    let left = match g.land_left() {
                        Some(n) => format!("; {n} more allowed this era"),
                        None => String::new(),
                    };
                    format!("Buy land (K): {what}{left}")
                } else if self.free_line == Some(free_ui::FreeAct::Pave) {
                    let what = match g.plan_pave(p) {
                        Ok((_, surf, cost)) => format!("{} for ${cost:.0}", era_world::modern::SURFACE_NAMES[surf as usize]),
                        Err(why) => why,
                    };
                    let (bad, all) = g.unpaved();
                    format!("Pave (J): {what}; {:.0}% of streets behind", if all > 0.0 { bad * 100.0 / all } else { 0.0 })
                } else if self.free_line == Some(free_ui::FreeAct::Sewer) {
                    let what = match g.plan_sewer(p) {
                        Ok((_, cost)) => format!("${cost:.0}, ${:.2} a unit a month", era_world::utilities::SEWER_UPKEEP),
                        Err(why) => why,
                    };
                    format!("Sewer (Y): {what}")
                } else if self.free_line == Some(free_ui::FreeAct::Levee) {
                    let what = match self.free_pts.first() {
                        Some(&a) => match g.plan_levee(a, p) {
                            Ok(cost) => format!("{:.1} long, ${cost:.0}", era_world::geom::dist(a, p)),
                            Err(why) => why,
                        },
                        None => "click to start it on the bank".into(),
                    };
                    format!("Levee (L): {what}")
                } else if self.free_parking {
                    let what = match g.plot_at(p).ok_or("Parking lots go on plots".to_string()).and_then(|k| g.plan_parking(k)) {
                        Ok(cost) => format!("${cost:.0}, ${:.1} a month; serves workplaces within {:.0} units", era_world::plots::PARKING_UPKEEP, era_world::plots::PARKING_REACH),
                        Err(why) => why,
                    };
                    format!("Parking lot (P): {what}")
                } else if self.free_tram {
                    let what = match g.plan_tram(p) {
                        Ok((s, lay, cost)) => {
                            let r = g.net.segs[s].riders;
                            if lay { format!("lay track here, ${cost:.0}") } else { format!("{r:.0} ride here a month; take the track up, ${cost:.0}") }
                        }
                        Err(why) => why,
                    };
                    format!("Streetcar (T): {what}")
                } else if let Some(kind) = self.free_service {
                    let what = match era_world::services::place(g, kind, p) {
                        Ok((_, cost)) => format!("${cost:.0}, ${:.0} a month", kind.upkeep()),
                        Err(why) => why,
                    };
                    format!("{} (B for the next): {what}", kind.name())
                } else if let Some(z) = self.free_zone {
                    let what = z.map(|z| z.name()).unwrap_or("Unzone");
                    format!("{what}: click a plot, drag to paint, shift-click a whole side")
                } else {
                    let plan = self.free_curve().map(|b| g.plan_way(&b, self.free_way, self.free_raised).0);
                    let what = match plan {
                        Some(pl) => match pl.problem {
                            Some(why) => format!(": {why}"),
                            None => {
                                let mut x = format!(": {:.1} long, ${:.0}", pl.length, pl.cost);
                                if pl.bridge > 0.0 {
                                    x += &format!(", {:.1} bridge", pl.bridge);
                                }
                                if pl.deck > 0.0 {
                                    x += &format!(", {:.1} deck", pl.deck);
                                }
                                x
                            }
                        },
                        None => " (click to start, shift-click to bend)".into(),
                    };
                    format!("{}{}{what}", self.free_way.name(), if self.free_raised { ", raised" } else { "" })
                };
                // What stands here, if anything.
                let here = if let Some(k) = g.service_at(p) {
                    let s = &g.services[k];
                    if s.kind == era_world::services::Service::Depot {
                        let rail = era_world::rail::Rail::new(g);
                        let live = rail.depots(g).iter().any(|d| d.0 == k);
                        format!("{}: {}", s.kind.name(), if live { "goods ship from here, and it's a way into town" } else { "the track here doesn't reach the map's edge" })
                    } else {
                        use era_world::modern::*;
                        let mut t = format!("{}: {}/{} staff", s.kind.name(), s.staff, s.kind.staff());
                        if modernises(s.kind) || s.kind == era_world::services::Service::Waterworks {
                            t += &format!("; runs {}", tech_name(s.kind, s.tech.max(tech_floor(s.kind))));
                            let behind = g.behind(k);
                            if behind > 0 {
                                t += &format!("; OUT OF DATE, cover {:.0}%: its tool again refits it for ${:.0}", BEHIND_EFF[behind.min(2) as usize] * 100.0, g.modernise_cost(k));
                            }
                        }
                        t
                    }
                } else if let Some(k) = g.plot_at(p) {
                    g.plot_info(k)
                } else {
                    place
                };
                format!("{tool}\n{here}\nkeys 1-6 ways, 7-0 zones, U unzone, B services, R raised, X bulldoze, F6/F7 tax")
            }
            _ => self.hover.map(|(x, y)| tile_text(w, idx(x, y))).unwrap_or_default(),
        };
        let news = self.free.as_ref().map(|g| &g.log).unwrap_or(&w.log);
        let log: Vec<&str> = news.iter().rev().take(5).map(|s| s.as_str()).collect();
        let log = log.into_iter().rev().collect::<Vec<_>>().join("\n");
        // Tooltip: cost and displacement of the current drag
        let tip = match (self.drag, self.hover) {
            (Some(a), Some(b)) => {
                let p = w.plan(self.build_tool(), &drag_cells(self.tool, a, b));
                let mut s = format!("{}  ${:.0}", self.tool.name(), p.cost);
                if p.upkeep.abs() >= 0.5 {
                    s += &format!("   {:+.0}/mo upkeep", p.upkeep);
                }
                if p.cost > w.money.max(0.0) {
                    s += "\nCan't afford it";
                }
                if p.displaced > 0 {
                    s += &format!("\nDisplaces {} residents", p.displaced);
                }
                if p.jobs_lost > 0 {
                    s += &format!("\nDestroys {} jobs", p.jobs_lost);
                }
                if let Some(n) = p.note {
                    s += &format!("\n{n}");
                }
                s
            }
            _ => String::new(),
        };
        let mouse = self.base().get_viewport().map(|v| v.get_mouse_position()).unwrap_or(Vector2::ZERO);
        if let Some(t) = self.free_top_text() {
            top = t;
        }
        if let Some(l) = self.hud.as_mut() {
            l.set_text(&top);
        }
        if let Some(l) = self.info.as_mut() {
            l.set_text(&info);
        }
        let budget = budget_text(w);
        let alarm = w.alarm();
        let pal = palette(self.ui_era);
        if let Some(l) = self.budget_label.as_mut() {
            l.set_text(&budget);
            let c = match alarm {
                finance::Alarm::Fine => pal.text,
                finance::Alarm::Falling => pal.warn,
                _ => pal.danger,
            };
            l.add_theme_color_override("font_color", c);
        }
        if let Some(l) = self.hud.as_mut() {
            // Flash the top bar while the creditors' notice runs.
            let flash = alarm == finance::Alarm::Notice && (self.clock * 2.0).fract() < 0.5;
            let c = match alarm {
                finance::Alarm::Fine => pal.text,
                finance::Alarm::Falling => pal.warn,
                _ if flash => pal.text,
                _ => pal.danger,
            };
            l.add_theme_color_override("font_color", c);
        }
        if let Some(l) = self.hover_info.as_mut() {
            l.set_text(&hover);
        }
        if let Some(l) = self.log.as_mut() {
            l.set_text(&log);
        }
        if let Some(l) = self.tip.as_mut() {
            l.set_text(&tip);
        }
        if let Some(p) = self.tip_panel.as_mut() {
            p.set_visible(!tip.is_empty());
            p.reset_size();
            p.set_position(mouse + Vector2::new(18.0, 12.0));
        }
        self.toast_left -= dt;
        let vw = self.base().get_viewport().map(|v| v.get_visible_rect().size.x).unwrap_or(1600.0);
        // (The free world's offers use the same dialog.)
        let offer: Option<[String; 3]> = match self.free.as_ref() {
            Some(g) => g.offers.open.as_ref().map(|o| {
                let (now, later) = o.kind.terms();
                let at = o.site.as_ref().map(|s| era_world::game::Game::place_name(s.centre())).map(|n| format!("  (at {n})")).unwrap_or_default();
                [o.kind.title().to_string(), format!("Now: {now}{at}"), format!("Later: {later}")]
            }),
            None => self.world.offer.as_ref().map(|o| {
                let (now, later) = o.kind.terms();
                let (x, y) = (o.site % W, o.site / W);
                [o.kind.title().to_string(), format!("Now: {now}  (site {x},{y})"), format!("Later: {later}")]
            }),
        };
        if let Some(p) = self.offer_panel.as_mut() {
            p.set_visible(offer.is_some());
            if let Some(texts) = offer {
                for (l, t) in self.offer_labels.iter_mut().zip(texts) {
                    l.set_text(&t);
                }
                p.reset_size();
                p.set_position(Vector2::new(((vw - 300.0 - 560.0) / 2.0).max(0.0), 150.0));
            }
        }
        if let Some(p) = self.toast_panel.as_mut() {
            p.reset_size();
            p.set_position(Vector2::new(((vw - 300.0 - 640.0) / 2.0).max(0.0), 46.0));
            if self.toast_left <= 0.0 {
                p.set_visible(false);
            }
        }
        // Grey out locked tools; hovering one says why.
        let locked: Vec<Option<String>> = Tool::ALL.iter().map(|t| self.world.tool_locked(*t)).collect();
        for (k, (b, l)) in self.tool_buttons.iter_mut().zip(locked).enumerate() {
            b.set_modulate(if l.is_some() { Color::from_rgba(1.0, 1.0, 1.0, 0.4) } else { Color::WHITE });
            let tip = match &l {
                Some(why) => format!("{}: locked. {why}", Tool::ALL[k].name()),
                None => Tool::ALL[k].name().to_string(),
            };
            if b.get_tooltip_text().to_string() != tip {
                b.set_tooltip_text(&tip);
            }
        }
        // The side panel stops above the toolbar.
        let bar = self.bottom_bar.as_ref().map(|b| b.get_size().y).unwrap_or(90.0);
        if let Some(side) = self.side.as_mut() {
            side.set_offset(godot::builtin::Side::BOTTOM, -(bar + 6.0));
        }
        let bar = match self.free.is_some() {
            true => self.free_bar.as_ref().map(|b| b.get_size().y).unwrap_or(bar),
            false => bar,
        };
        if let Some(m) = self.minimap_panel.as_mut() {
            m.set_offset(godot::builtin::Side::BOTTOM, -(bar + 6.0));
            m.set_offset(godot::builtin::Side::TOP, -(bar + 6.0 + MINIMAP_PX as f32 + 16.0));
        }
        self.update_minimap();
        self.update_reports();
        self.era_card_step(dt);
    }
}

/// Rows of building models at levels 1, 2, 3: rail era on the left,
/// motor age on the right.
/// Rows of building types, columns of shape variants, at one level.
fn variant_instances(l: u8) -> Vec<era_art::Instance> {
    use era_art::models::{BUILDING_VARIANTS, WORKS_VARIANTS};
    let rows: [(fn(u8, u8) -> Model, u8); 8] = [
        (Model::Mill, WORKS_VARIANTS),
        (Model::Factory, WORKS_VARIANTS),
        (Model::Tenement, BUILDING_VARIANTS),
        (Model::Apartment, BUILDING_VARIANTS),
        (Model::Shop, BUILDING_VARIANTS),
        (Model::Store, BUILDING_VARIANTS),
        (Model::Rowhouse, BUILDING_VARIANTS),
        (Model::Detached, BUILDING_VARIANTS),
    ];
    let mut out = Vec::new();
    for (r, (f, n)) in rows.iter().enumerate() {
        for k in 0..*n {
            out.push(era_art::Instance::new(f(k, l), [15.5 + 1.3 * k as f32, 0.0, 38.5 + 1.3 * r as f32], 0.0));
        }
    }
    out
}

fn gallery_instances() -> Vec<era_art::Instance> {
    // Tallest at the back (low z) so nothing hides the small houses.
    let rail: [fn(u8) -> Model; 4] = [|l| Model::Tenement(1, l), |l| Model::Mill(0, l), |l| Model::Shop(2, l), |l| Model::Rowhouse(0, l)];
    let motor: [fn(u8) -> Model; 4] = [|l| Model::Apartment(1, l), |l| Model::Factory(0, l), |l| Model::Store(2, l), |l| Model::Detached(0, l)];
    let mut out = Vec::new();
    for (side, list) in [(0.0, rail), (6.0, motor)] {
        for (row, f) in list.iter().enumerate() {
            for l in 1..=3u8 {
                let pos = [15.5 + side + 1.6 * (l - 1) as f32, 0.0, 38.5 + 1.8 * row as f32];
                out.push(era_art::Instance::new(f(l), pos, 0.0));
            }
        }
    }
    let civic = [Model::Park, Model::Hospital, Model::SteelWorks, Model::RailYard, Model::Fairground, Model::Asylum, Model::Police, Model::FireStation, Model::School, Model::College];
    for (k, m) in civic.into_iter().enumerate() {
        out.push(era_art::Instance::new(m, [15.5 + 1.6 * k as f32, 0.0, 47.0], 0.0));
    }
    // Vehicles, side on, a row in front.
    let vehicles = [Model::Wagon, Model::FireWagon, Model::Car(0), Model::Car(1), Model::Car(2), Model::Car(3), Model::Truck, Model::FireEngine, Model::Streetcar, Model::Locomotive, Model::Boxcar(0), Model::Boxcar(2), Model::Boxcar(3)];
    for (k, m) in vehicles.into_iter().enumerate() {
        let mut inst = era_art::Instance::new(m, [15.5 + 0.8 * k as f32, 0.0, 49.5], std::f32::consts::FRAC_PI_2);
        inst.scale = [2.0, 2.0, 2.0];
        out.push(inst);
    }
    out
}

/// Multi-line description of a tile for the side panel.
fn neighbors_wet(w: &World, i: usize) -> bool {
    era_sim::traffic::neighbors(i).any(|j| w.tiles[j].kind == Kind::Water || w.tiles[j].bridge)
}

fn tile_text(w: &World, i: usize) -> String {
    // Part of a big building: show the building.
    if let Kind::Annex(a) = w.tiles[i].kind {
        return tile_text(w, a as usize);
    }
    if let Some(a) = w.tiles[i].joined {
        return tile_text(w, a as usize);
    }
    let t = &w.tiles[i];
    let (x, y) = (i % W, i / W);
    let head = match (&t.building, t.kind) {
        (Some(b), _) if b.abandoned => format!("Abandoned {}", b.name()),
        (Some(b), _) if b.wide > 0 => format!("{} (across {} lots)", b.name(), if b.lots() == 4 { "four" } else { "two" }),
        (Some(b), _) if b.suburb => "Streetcar-suburb house (deed-restricted: stays a house; its people ride the cars to work)".to_string(),
        (Some(b), _) => b.kind.name().to_string(),
        (None, Kind::Lot(z)) => format!("{z:?} zone (empty)"),
        (None, Kind::Service(s)) if w.site_of(i).w * w.site_of(i).h > 1 => format!("{} ({}x{})", s.name(), w.site_of(i).w, w.site_of(i).h),
        (None, Kind::Service(s)) => s.name().to_string(),
        (None, Kind::Road) if t.wide => "Wide road".into(),
        (None, k) => format!("{k:?}"),
    };
    let mut s = format!("({x},{y}) {head}\n");
    if t.kind.is_road() {
        s += &format!("Traffic {:.0}/{:.0}  x{:.1} travel time\n", t.vol, t.capacity(), t.congestion_factor());
        let surf = w.road_surface(i);
        s += &format!("Surface: {}", era_sim::modern::SURFACE_NAMES[surf as usize]);
        if surf < w.surface_now() {
            s += &format!("  (pave to {}: drag Road over it, ${:.0}/tile)", era_sim::modern::SURFACE_NAMES[w.surface_now() as usize], era_sim::modern::PAVE_COST[w.surface_now() as usize]);
        }
        s += "\n";
    }
    if (t.kind.is_road() && t.kind != Kind::Depot) || matches!(t.kind, Kind::Service(_)) {
        let (_, _, repair) = w.tile_wear(t);
        let state = match t.wear {
            x if x < 0.1 => "in good repair",
            x if x < 0.5 => "showing wear",
            _ => "badly worn",
        };
        s += &format!("Wear {:.0}%: {state} (repairs ${:.2}/mo at the current budget)\n", t.wear * 100.0, repair);
    }
    if let Some(d) = t.rail_deck {
        let style = ["brick and stone viaduct", "stone viaduct", "concrete viaduct"][t.deck_style.min(2) as usize];
        s += &format!("Railway raised {:.1} on a {style}{}\n", d - w.ground(i), if t.kind == Kind::Crossing { "; the road passes beneath, no level crossing" } else { "" });
    }
    if let Some(d) = t.deck {
        let style = ["timber trestle", "iron truss", "concrete"][t.deck_style.min(2) as usize];
        s += &format!("Raised {:.1} above ground, {style}, {:.0} years old\n", d - w.ground(i), w.bridge_age_years(i));
    } else if w.ground(i) > 0.05 {
        s += &format!("Height {:.1}, slope {:.1}\n", w.ground(i), w.slope(i));
    }
    if t.levee {
        s += "Levee: holds back the spring flood\n";
    }
    if t.flooded > 0 {
        s += "Under floodwater\n";
    } else if t.kind != Kind::Water && w.floodplain(era_sim::floods::FLOOD_REACH, 0.0)[i] > 0 {
        s += "On the floodplain (low ground by the river)\n";
    }
    if let Kind::Service(sk) = t.kind {
        s += &format!("Staff {} / {}   upkeep ${:.0}/mo\n", t.staff, sk.staff(), sk.upkeep());
        if era_sim::modern::modernises(sk) {
            let tech = t.tech.min(era_sim::modern::TOP_TECH);
            s += &format!("Runs {} ({} standard)\n", era_sim::modern::tech_name(sk, tech), era_sim::modern::TECH_YEARS[tech as usize]);
            let behind = w.behind(i);
            if behind > 0 {
                s += &format!(
                    "OUT OF DATE: coverage {:.0}%. Modernise to {} for ${:.0} ({} again)\n",
                    era_sim::modern::BEHIND_EFF[behind.min(era_sim::modern::TOP_TECH) as usize] * 100.0,
                    era_sim::modern::tech_name(sk, w.tech_now()),
                    w.modernise_cost(i),
                    tool_key_label(Tool::Service(sk))
                );
            }
        }
        if sk == SKind::Waterworks {
            use era_sim::water::*;
            let tech = t.tech.min(2) as usize;
            s += &format!("{} (built to {} standards)\n", WATER_TECH_NAMES[tech], WATER_TECH_YEARS[tech]);
            s += &format!("Mains reach {} tiles; pushes water {:.1} up\n", WATER_REACH[tech], WATER_HEAD[tech]);
            let now = w.tech_for(SKind::Waterworks) as usize;
            if now > tech {
                s += &format!("Upgrade available: {} (${:.0}, G)\n", WATER_TECH_NAMES[now], WATER_UPGRADE_COST[now]);
            }
            if t.fouled > 0 {
                s += "Flooded: the supply is fouled\n";
            }
            match w.intake(i) {
                era_sim::sewers::Intake::Fresh(at) => {
                    let what = if w.tiles[at].river { "the river" } else { "the lake" };
                    let foul = w.intake_sewage(i);
                    if foul > 0.02 {
                        s += &format!("Draws from {what}: SEWAGE in the intake ({:.0}% fouled; filters and chlorine take some out)\n", foul * 100.0);
                    } else {
                        s += &format!("Draws from {what}: clean\n");
                    }
                }
                era_sim::sewers::Intake::DeepWells => {
                    s += &format!("No river or lake beside it: deep wells, {:.0}% of the water a river works gives, safe from sewage\n", era_sim::sewers::WELLS_CAPACITY * 100.0);
                }
            }
        }
        if sk == SKind::SewageWorks {
            let d = w.discharges.iter().find(|d| d.treated && w.around(i).contains(&d.at));
            match d {
                Some(d) => s += &format!("Treats the sewage of its sewers ({:.0} people's worth still goes out untreated)\n", d.people),
                None => s += "No sewers drain to it yet: lay a sewer (;) along the street beside it\n",
            }
        }
    }
    if t.kind.is_road() && t.sewer {
        s += if neighbors_wet(w, i) { "Sewer under the street, with its outfall here\n" } else { "Sewer under the street\n" };
    }
    if t.kind == Kind::Water && !w.bodies.1.is_empty() {
        let foul = w.sewage_at(i);
        if foul > 30.0 {
            s += &format!("Sewage in the water (about {foul:.0} people's)\n");
        }
    }
    if t.building.is_some() {
        s += if t.sewered { "On the sewers\n" } else { "Privy in the yard (no sewer)\n" };
    }
    if t.building.as_ref().is_some_and(|b| b.kind.zone() == Zone::Res) {
        if t.water > 0.05 {
            let q = if t.water_q >= 0.9 { "treated" } else if t.water_q >= 0.75 { "filtered" } else if t.water_q >= 0.4 { "unfiltered" } else { "fouled" };
            s += &format!("Piped water: {:.0}% supplied, {q}\n", t.water.min(1.0) * 100.0);
        } else if t.fouled > 0 {
            s += "Drinks from a well fouled by the flood\n";
        } else {
            s += "Drinks from a yard well\n";
        }
    } else if t.kind.is_road() && t.water > 0.0 {
        s += "Water main under the street\n";
    }
    if let Some(b) = &t.building
        && b.kind == era_sim::BKind::Farm
    {
        use era_sim::farms::*;
        let crop = crop_of(i);
        let what = match crop {
            Crop::Farmstead => "Farmhouse and barn",
            Crop::Wheat => "Wheat",
            Crop::Corn => "Corn",
            Crop::Pasture => "Pasture (dairy)",
            Crop::Orchard => "Orchard",
        };
        s += &format!("{what}: feeds {:.0}   soil {:.0}%\n", w.farm_output(i), w.soil(i) * 100.0);
        if !t.connected {
            s += "Too far from a road to work (three fields deep at most)\n";
        }
        if t.crop_lost {
            s += "The flood ruined this year's crop\n";
        }
        let (grown, share, _) = w.food();
        s += &format!("Town's farms feed {grown:.0}: {:.0}% of the town\n", share * 100.0);
    }
    if let Some(b) = &t.building {
        let what = match b.kind.zone() {
            Zone::Res => "residents",
            Zone::Farm => "farm folk",
            _ => "workers",
        };
        s += &format!("{} / {} {what}   condition {:.0}%\n", b.occ, b.cap, b.condition * 100.0);
        s += &w.level_line(i).unwrap_or_default();
        s += "\n";
    }
    if matches!(t.kind, Kind::Lot(Zone::Res)) {
        use era_sim::density::*;
        let lv = t.land_value;
        let suits = w.home_for(i, w.era() != era_sim::Era::Rail);
        s += &format!("Land value {:.0}%: suits {}", lv * 100.0, suits.name().to_lowercase());
        if let Some(b) = &t.building
            && suits.capacity() > b.kind.capacity()
        {
            s += " (may be rebuilt denser)";
        }
        s += &format!("\n  (rowhouses from {:.0}%, tenements from {:.0}%)\n", LV_ROWHOUSE * 100.0, LV_TENEMENT * 100.0);
    }
    if t.zone().is_some() {
        s += &format!(
            "Access {:.0}%  Desirability {:.0}%\nCrime {:.0}%  Pollution {:.0}%\nPolice {:.0}%  Fire {:.0}%  School {:.0}%\n",
            t.access * 100.0,
            t.desir * 100.0,
            t.crime * 100.0,
            t.pollution * 100.0,
            t.police * 100.0,
            t.fire_cov * 100.0,
            t.school * 100.0
        );
        if !t.connected {
            s += "No road access\n";
        }
    }
    s
}

/// The key a tool is on, e.g. "X" for the fire station.
fn tool_key_label(t: Tool) -> String {
    Tool::ALL
        .iter()
        .position(|&u| u == t)
        .and_then(|k| TOOL_LABELS.get(k))
        .and_then(|l| l.split(' ').next())
        .map(|k| format!("key {k}"))
        .unwrap_or_else(|| "its tool".into())
}
