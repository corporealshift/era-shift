//! Godot 4 front end for Era Shift: the free world.
//!
//! One node, `EraCity`, does everything: it owns the game, builds the 3D
//! scene (the ground, instanced buildings and vehicles, sky, sun with
//! shadows), the orbit camera and the HUD, and handles input. Keeping it in
//! Rust means the compiler checks it; the Godot project only has to
//! instance this node.

use std::collections::HashMap;

use era_art::mesh::Mesh as ArtMesh;
use era_art::{Model, Overlay, terrain};
use era_world::game::Game;
/// The town, to change: any tick under way on its own thread lands first
/// (`EraCity::land_tick`), so the change is made to the town it leaves and
/// nothing done meanwhile is lost. What's kept of it for drawing is worked
/// out again (`EraCity::town_ver`).
macro_rules! free_mut {
    ($s:expr) => {{
        $s.land_tick();
        $s.town_ver += 1;
        $s.free.as_mut()
    }};
}

mod chunks;
mod dsp;
mod effects;
mod free_ui;
mod fresh;
mod ground;
mod icons;
mod inspect_ui;
mod lots;
mod menu;
mod music;
mod panels;
mod ready;
mod reports;
mod saves_ui;
mod settings;
mod shots;
mod sound;
mod tutorial;
mod video;
use godot::classes::base_material_3d::{CullMode, Flags, Transparency};
use godot::classes::control::{GrowDirection, LayoutPreset, MouseFilter};
use godot::classes::environment::{AmbientSource, BgMode, ToneMapper};
use godot::classes::light_3d::Param;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    ArrayMesh, AudioStreamGenerator, AudioStreamGeneratorPlayback, AudioStreamPlayer, Button, ButtonGroup, Camera3D, CanvasLayer, Control, DirectionalLight3D, Environment, GridContainer,
    HBoxContainer, INode3D, InputEvent, InputEventKey, InputEventMouseButton, InputEventMouseMotion, Label,
    GpuParticles3D, MeshInstance3D, MultiMesh, MultiMeshInstance3D, Os, PanelContainer, ParticleProcessMaterial, ProceduralSkyMaterial, QuadMesh, Sky, StandardMaterial3D,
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

uniform sampler2D heights : filter_nearest, repeat_disable;
uniform float height_step = 0.25;
uniform float day = 1.0;
uniform float snow = 0.0;
uniform float wet = 0.0;
uniform vec3 sky_tint = vec3(0.55, 0.70, 0.88);

float hash2(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

vec3 noise2g(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    vec2 du = 6.0 * f * (1.0 - f);
    float a = hash2(i);
    float b = hash2(i + vec2(1.0, 0.0));
    float c = hash2(i + vec2(0.0, 1.0));
    float d = hash2(i + vec2(1.0, 1.0));
    float k0 = a;
    float k1 = b - a;
    float k2 = c - a;
    float k3 = a - b - c + d;
    return vec3(k0 + k1 * u.x + k2 * u.y + k3 * u.x * u.y,
                du.x * (k1 + k3 * u.y),
                du.y * (k2 + k3 * u.x));
}

float ground_at(vec2 p, out bool inside) {
    ivec2 n = textureSize(heights, 0);
    if (n.x <= 2) {
        inside = false;
        return -1.5;
    }
    vec2 f = p / height_step;
    vec2 lim = vec2(n - ivec2(1)) - 0.001;
    inside = (f.x >= 0.0 && f.y >= 0.0 && f.x <= lim.x && f.y <= lim.y);
    f = clamp(f, vec2(0.0), lim);
    ivec2 i = ivec2(floor(f));
    vec2 uv = f - vec2(i);
    float a = texelFetch(heights, i, 0).r;
    float b = texelFetch(heights, i + ivec2(1, 0), 0).r;
    float d = texelFetch(heights, i + ivec2(0, 1), 0).r;
    float c = texelFetch(heights, i + ivec2(1, 1), 0).r;
    if (uv.x + uv.y <= 1.0) {
        return a + (b - a) * uv.x + (d - a) * uv.y;
    }
    return c + (d - c) * (1.0 - uv.x) + (b - c) * (1.0 - uv.y);
}

vec2 rain_ripples(vec2 p, float t) {
    vec2 q = p * 8.0;
    vec2 ci = floor(q);
    vec2 cf = fract(q) - 0.5;
    float h = hash2(ci + 13.7);
    vec2 off = (vec2(hash2(ci + 1.1), hash2(ci + 5.9)) - 0.5) * 0.45;
    vec2 d = cf - off;
    float dist = length(d) + 1e-4;
    float phase = fract(t * (1.0 + 0.35 * h) + h * 6.0);
    float radius = phase * 0.44;
    float ring = exp(-pow((dist - radius) * 24.0, 2.0)) * sin((dist - radius) * 52.0);
    float fade = (1.0 - phase) * (1.0 - phase) * smoothstep(0.0, 0.08, phase);
    return (d / dist) * ring * fade * 0.35;
}

void fragment() {
    vec3 wp = (INV_VIEW_MATRIX * vec4(VERTEX, 1.0)).xyz;
    vec2 p = wp.xz;
    float t = TIME;

    bool inside = false;
    float g = ground_at(p, inside);
    float depth = inside ? max(wp.y - g, 0.0) : 1.5;

    // Multi-layered wind & current ripples with analytical gradients.
    vec3 w1 = noise2g(p * 1.45 + vec2(t * 0.22, -t * 0.16));
    vec3 w2 = noise2g(p * 3.6 + vec2(-t * 0.31, t * 0.26) + w1.x * 0.5);
    vec3 w3 = noise2g(p * 9.5 + vec2(t * 0.42, t * 0.34));
    vec3 w4 = noise2g(p * 21.0 + vec2(-t * 0.55, -t * 0.38));

    float fw = length(fwidth(wp));
    float d3 = 1.0 - smoothstep(0.03, 0.14, fw);
    float d4 = 1.0 - smoothstep(0.015, 0.07, fw);

    vec2 ng = w1.yz * 0.14 + w2.yz * 0.16 + w3.yz * (0.14 * d3) + w4.yz * (0.09 * d4);
    if (wet > 0.05 && snow < 0.7) {
        ng += rain_ripples(p, t) * wet * d3;
    }

    float ice = smoothstep(0.72, 0.94, snow);
    ng *= mix(1.0, 0.18, ice);
    vec3 n_world = normalize(vec3(-ng.x, 1.0, -ng.y));
    NORMAL = normalize((VIEW_MATRIX * vec4(n_world, 0.0)).xyz);

    // Depth-based water absorption: sandy sunlit shallows -> clear teal -> deep lake navy.
    // Let Godot's real PBR sky IBL + SSR handle reflections rather than mixing pale sky into ALBEDO.
    float absorb = 1.0 - exp(-depth * 4.2);
    float shallow = exp(-depth * 6.5);
    float caustic = pow(clamp(0.5 + 0.5 * sin((w2.x + w3.x) * 9.0), 0.0, 1.0), 3.0) * shallow * clamp(day, 0.0, 1.0);
    vec3 bed_col = vec3(0.24, 0.22, 0.14) * (0.9 + 0.2 * w3.x) + vec3(0.10, 0.13, 0.09) * caustic;
    vec3 shallow_col = vec3(0.035, 0.17, 0.22);
    vec3 deep_col = vec3(0.010, 0.055, 0.125);
    vec3 water_col = mix(shallow_col, deep_col, smoothstep(0.0, 1.0, absorb));
    water_col = mix(bed_col, water_col, smoothstep(0.004, 0.15, depth));

    // Subtle deep-water Fresnel darkening/tint (PBR handles specular sky bounce).
    vec3 view_w = normalize((INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz);
    float ndv = clamp(dot(n_world, view_w), 0.0, 1.0);
    float fres = pow(1.0 - ndv, 4.0);
    vec3 col = mix(water_col, mix(water_col, sky_tint * 0.28, 0.5) * clamp(day, 0.12, 1.0), fres * 0.45);

    // Delicate animated shoreline lapping foam where water meets the bank.
    float shore_band = smoothstep(0.055, 0.003, depth) * float(inside);
    float wave_lap = 0.5 + 0.5 * sin(depth * 85.0 - t * 2.2 + w2.x * 4.0);
    float foam_noise = 0.6 * w3.x + 0.4 * w4.x;
    float foam = shore_band * smoothstep(0.40, 0.72, foam_noise + shore_band * 0.38 + wave_lap * 0.16) * (1.0 - ice);
    vec3 foam_col = vec3(0.68, 0.76, 0.82) * clamp(day, 0.15, 1.0);
    col = mix(col, foam_col, clamp(foam * 0.78, 0.0, 0.85));

    // Winter frozen ice sheet with organic wind-swept snow drifts & subtle cracks.
    if (ice > 0.01) {
        float drift = 0.45 * w1.x + 0.35 * w2.x + 0.20 * w3.x;
        float crack = smoothstep(0.025, 0.0, abs(w2.x - 0.5)) * d3;
        vec3 ice_col = mix(vec3(0.36, 0.46, 0.55), vec3(0.64, 0.71, 0.78), smoothstep(0.36, 0.68, drift));
        ice_col *= 1.0 + 0.18 * crack;
        col = mix(col, ice_col * clamp(day, 0.18, 1.0), ice);
    }

    ALBEDO = col;
    ROUGHNESS = mix(mix(0.11, 0.55, foam * 0.8), 0.26, ice);
    METALLIC = 0.0;
    SPECULAR = mix(0.52, 0.45, ice);
}
"#;

const SERIF: &[&str] = &["Noto Serif", "DejaVu Serif", "Liberation Serif", "serif"];
const SANS: &[&str] = &["Noto Sans", "DejaVu Sans", "Liberation Sans", "sans-serif"];

/// Minimap size in pixels.
const MINIMAP_PX: usize = 192;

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

fn v3(p: [f32; 3]) -> Vector3 {
    Vector3::new(p[0], p[1], p[2])
}

/// Draw the plots a road being drawn would make (see `RoadPlots`): each
/// tinted, with an outline a little in from its edges, in the colour of
/// the road's preview.
fn road_plots(hm: &mut ArtMesh, map: &era_world::Map, plots: &[era_world::plots::Plot]) {
    // (The highlight takes its colours as linear: this outline shows a
    // deep orange, to read on snow as on grass.)
    for pl in plots {
        shade(hm, map, &pl.poly, [1.0, 0.72, 0.2, 0.16], [0.8, 0.17, 0.0, 0.9]);
    }
}

/// A convex outline on the ground in the highlight: tinted, and edged
/// just inside.
fn shade(hm: &mut ArtMesh, map: &era_world::Map, poly: &[[f32; 2]], fill: [f32; 4], line: [f32; 4]) {
    use era_world::geom::{add, dot, left, lerp, mul, norm, sub};
    let y = |p: [f32; 2]| era_art::freeworld::surface_y(map, p[0], p[1]) + 0.03;
    let n = poly.len();
    let c = mul(poly.iter().fold([0.0, 0.0], |s, &p| add(s, p)), 1.0 / n.max(1) as f32);
    for k in 0..n {
        let (a, b) = (poly[k], poly[(k + 1) % n]);
        hm.tri_out([c[0], y(c), c[1]], [a[0], y(a), a[1]], [b[0], y(b), b[1]], fill, [c[0], y(c) - 1.0, c[1]]);
        let (a, b) = (lerp(a, c, 0.04), lerp(b, c, 0.04));
        let mut inward = left(norm(sub(b, a)));
        if dot(sub(c, a), inward) < 0.0 {
            inward = mul(inward, -1.0);
        }
        let (a2, b2) = (add(a, mul(inward, 0.035)), add(b, mul(inward, 0.035)));
        hm.quad_out([a[0], y(a), a[1]], [b[0], y(b), b[1]], [b2[0], y(b2), b2[1]], [a2[0], y(a2), a2[1]], line, [a[0], y(a) - 1.0, a[1]]);
    }
}

/// The plots a road being drawn would lay out, worked out off the frame
/// (laying out a town's plots takes several milliseconds): the latest
/// shown while the next is worked out.
#[derive(Default)]
struct RoadPlots {
    /// What the plots shown were worked out for (see `road_plots_key`).
    key: Option<u64>,
    plots: Vec<era_world::plots::Plot>,
    /// One being worked out: for what, and where it comes back.
    job: Option<(u64, std::sync::mpsc::Receiver<Vec<era_world::plots::Plot>>)>,
}


/// Convert an art mesh into a Godot ArrayMesh. Godot treats clockwise
/// triangles as front faces, so the winding is reversed.
/// A levelling drag under way: the height it flattens to, the points
/// it has levelled around, what it has cost so far, and whether it ran
/// out of money.
struct LevelDrag {
    y: f32,
    pts: Vec<[f32; 2]>,
    spent: f64,
    broke: bool,
}

/// How far apart a levelling drag's steps are.
const LEVEL_STEP: f32 = 0.2;

/// A key for the free world's ground as drawn: its heights (as drawn)
/// and woods.
fn ground_key(map: &era_world::Map) -> u64 {
    let mut h: u64 = 1469598103934665603 ^ map.seed;
    for v in map.ground.drawn().v.iter().chain(map.ground.woods.v.iter()) {
        h ^= v.to_bits() as u64;
        h = h.wrapping_mul(1099511628211);
    }
    h
}

fn to_array_mesh(m: &ArtMesh) -> Gd<ArrayMesh> {
    ready::ReadyMesh::of(m).give()
}

/// The minimap's pixels: the town from above.
pub(crate) fn minimap_pixels(g: &Game) -> Vec<u8> {
    g.map_pixels(MINIMAP_PX).chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect()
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

/// Which era's UI palette goes with the year.
fn ui_era(year: i32) -> usize {
    use era_world::era::*;
    match year {
        y if y >= RETURN_YEAR => 5,
        y if y >= EDGE_YEAR => 4,
        y if y >= MODERN_YEAR => 3,
        y if y >= POSTWAR_YEAR => 2,
        y if y >= SHIFT_YEAR => 1,
        _ => 0,
    }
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

fn label(text: &str, size: i32) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.add_theme_font_size_override("font_size", size);
    l
}

/// A tool's icon as a texture (white, tinted by the theme).
fn tool_icon(k: usize) -> Gd<godot::classes::ImageTexture> {
    let px = icons::draw(k, [1.0, 1.0, 1.0, 1.0], [1.0, 1.0, 1.0, 0.55]);
    let img = godot::classes::Image::create_from_data(icons::SIZE as i32, icons::SIZE as i32, false, godot::classes::image::Format::RGBA8, &PackedByteArray::from(px.as_slice())).expect("icon image");
    godot::classes::ImageTexture::create_from_image(&img).expect("icon texture")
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


/// A shop's name for its sign: on two lines, broken at the space nearest
/// the middle, when that lets the letters be a fifth bigger.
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

/// `--threaded-ticks`: scripted runs tick on their own thread too (as
/// play does); `--slow-ticks`: each takes 0.4 s longer (to test it).
static THREADED_TICKS: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::args().any(|a| a == "--threaded-ticks"));
static TICK_PHASE: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::args().any(|a| a == "--tick-phase"));
static SLOW_TICKS: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::args().any(|a| a == "--slow-ticks"));

/// A tick running on its own thread, and what the town was before it
/// (for the era card and milestones when it lands).
struct Ticking {
    job: std::thread::JoinHandle<(Game, era_world::sim::Stats, fresh::Fresh)>,
    era_before: usize,
    milestones_before: usize,
}

#[derive(GodotClass)]
#[class(base = Node3D)]
pub struct EraCity {
    base: Base<Node3D>,
    /// The town (always Some once the node is ready).
    free: Option<Game>,
    clock: f32,
    acc: f32,
    speed: u32,
    last_speed: u32,
    // camera
    camera: Option<Gd<Camera3D>>,
    target: Vector3,
    yaw: f32,
    pitch: f32,
    dist: f32,
    orbiting: bool,
    orbit_press_pos: Option<Vector2>,
    panning: bool,
    // The camera as drawn (target, yaw, pitch, distance), easing towards
    // the fields the controls set.
    cam_shown: Option<(Vector3, f32, f32, f32)>,
    /// The mouse has moved (edge scrolling waits for it, so scripted
    /// screenshots don't drift).
    mouse_seen: Option<Vector2>,
    mouse_moved: bool,
    // scene nodes
    material: Option<Gd<godot::classes::ShaderMaterial>>,
    water_mat: Option<Gd<godot::classes::ShaderMaterial>>,
    /// The animated sea's plane, fitted to each game's map (`fit_sea`).
    sea_plane: Option<Gd<MeshInstance3D>>,
    terrain_node: Option<Gd<MeshInstance3D>>,
    highlight: Option<Gd<MeshInstance3D>>,
    unowned_node: Option<Gd<MeshInstance3D>>,
    multis: HashMap<Model, Gd<MultiMesh>>,
    /// Their nodes, hidden while a model has nothing to draw (an empty
    /// one still costs a draw call in every pass: shadows and all).
    multi_nodes: HashMap<Model, Gd<MultiMeshInstance3D>>,
    // ui
    ui_root: Option<Gd<Control>>,
    top_bar: Option<Gd<PanelContainer>>,
    top_date: Option<Gd<Label>>,
    top_money_btn: Option<Gd<Button>>,
    hud: Option<Gd<Label>>,
    /// The top bar's buttons (undo, budget, reports, save, help, menu).
    top_buttons: Option<Gd<HBoxContainer>>,
    /// The alerts down the right: only what wants seeing to, each a
    /// button that goes to it; Tab hides them. (Kyle: "theres too much in
    /// the sidebar. that needs to be separated out"; it was the files,
    /// the budget and its levers, twenty overlays, the town's figures,
    /// the cursor's readout and the news, one under another.) Rebuilt
    /// when what they say could have changed.
    alerts: Option<Gd<VBoxContainer>>,
    alerts_key: Option<(u32, usize, i64, usize)>,
    alerts_hidden: bool,
    /// Where the abandoned-buildings alert looks next (Kyle: "it's not
    /// obvious when buildings are abandoned").
    abandoned_next: usize,
    /// The budget window: the books and the levers to mend them.
    budget_win: Option<Gd<PanelContainer>>,
    /// The overlays over the minimap: a button for each group over that
    /// group's overlays, and the legend of the one shown.
    overlay_pane: Option<Gd<PanelContainer>>,
    overlay_groups: Vec<(Gd<Button>, Gd<GridContainer>)>,
    overlay_legend: Option<Gd<Label>>,
    overlay_off_btn: Option<Gd<Button>>,
    /// The news as it comes, top left, each item fading after a while,
    /// and the last item of the town's log seen.
    news_box: Option<Gd<VBoxContainer>>,
    news_items: Vec<(Gd<PanelContainer>, f32)>,
    news_last: Option<String>,
    budget_label: Option<Gd<Label>>,
    dept_buttons: Vec<Gd<Button>>,
    toast: Option<Gd<Label>>,
    toast_panel: Option<Gd<PanelContainer>>,
    /// The cursor's preview of a build: cost, upkeep, what it clears.
    tip: Option<Gd<Label>>,
    tip_panel: Option<Gd<PanelContainer>>,
    /// --hover x,z (screenshots): the cursor's point, fixed.
    hover_force: Option<[f32; 2]>,
    toast_left: f32,
    overlay_buttons: Vec<Gd<Button>>,
    /// The alerts' panel.
    side: Option<Gd<PanelContainer>>,
    offer_panel: Option<Gd<PanelContainer>>,
    offer_labels: Vec<Gd<Label>>,
    offer_show_btn: Option<Gd<Button>>,
    offer_ghost_root: Option<Gd<Node3D>>,
    offer_ghost_mat: Option<Gd<StandardMaterial3D>>,
    offer_ghost_key: Option<(era_world::events::OfferKind, u32)>,
    offer_overlay: Option<ArtMesh>,
    offer_focus: Option<([f32; 2], f32)>,
    offer_saved_view: Option<(Vector3, f32, f32, f32)>,
    /// The reports window (F1) and its parts.
    reports: Option<Gd<PanelContainer>>,
    report_tabs: Option<Gd<godot::classes::TabContainer>>,
    report_title: Option<Gd<Label>>,
    report_pages: Vec<Gd<VBoxContainer>>,
    report_range: Vec<Gd<Button>>,
    report_key: Option<(u32, bool, usize)>,
    minimap: Option<Gd<godot::classes::TextureRect>>,
    minimap_panel: Option<Gd<PanelContainer>>,
    minimap_tex: Option<Gd<godot::classes::ImageTexture>>,
    /// The minimap's land and town, before the view outline (RGBA8).
    minimap_base: Vec<u8>,
    minimap_key: Option<(u32, usize)>,
    /// The era whose palette the UI wears (see `ui_era`).
    ui_era: usize,
    /// The era title card: seconds into it (None when not showing).
    era_card_t: Option<f32>,
    era_card: Option<Gd<PanelContainer>>,
    era_card_labels: Vec<Gd<Label>>,
    era_fade: Option<Gd<godot::classes::ColorRect>>,
    // menu, new-town setup modal, controls sheet and the start-over box
    menu_panel: Option<Gd<PanelContainer>>,
    menu_resume_button: Option<Gd<Button>>,
    menu_continue_button: Option<Gd<Button>>,
    menu_seed: Option<Gd<godot::classes::LineEdit>>,
    newtown_panel: Option<Gd<PanelContainer>>,
    newtown_kind: Option<Gd<godot::classes::OptionButton>>,
    newtown_sliders: Option<(Gd<godot::classes::HSlider>, Gd<godot::classes::HSlider>, Gd<godot::classes::HSlider>)>,
    newtown_labels: Option<(Gd<Label>, Gd<Label>, Gd<Label>)>,
    newtown_preview: Option<Gd<godot::classes::TextureRect>>,
    newtown_caption: Option<Gd<Label>>,
    newtown_opts: era_world::mapgen::MapGenOptions,
    newtown_seed_val: i64,
    /// The speed before Esc opened the menu.
    menu_speed: u32,
    /// The tutorial.
    tut: tutorial::State,
    /// --play-video: the scripted game being played.
    video: Option<video::Video>,
    /// A game is under way (the menu offers Resume rather than Continue).
    in_game: bool,
    help_panel: Option<Gd<PanelContainer>>,
    confirm_panel: Option<Gd<PanelContainer>>,
    confirm_label: Option<Gd<Label>>,
    confirm_yes_button: Option<Gd<Button>>,
    /// The game over card, its text, and the town it was last shown for.
    gameover_panel: Option<Gd<PanelContainer>>,
    gameover_label: Option<Gd<Label>>,
    gameover_town: Option<u64>,
    /// What the confirm box will do on yes.
    confirm: Option<saves_ui::Pending>,
    /// The Saves window (F9) and its rows.
    saves_panel: Option<Gd<PanelContainer>>,
    saves_rows: Option<Gd<VBoxContainer>>,
    /// The slot F5 writes to (the one this town was saved to or loaded
    /// from), and the month it was last saved, autosaves included.
    slot: Option<era_world::saves::Slot>,
    saved_month: Option<u32>,
    autosave_job: Option<std::thread::JoinHandle<Result<String, String>>>,
    /// Builds that Ctrl+Z can take back, newest last; the town as a click
    /// (or a drag of zoning) found it, and what the tool was; the Undo
    /// button, and when it was last brought up to date.
    undo: Vec<era_world::undo::UndoStep>,
    undo_mark: Option<(era_world::undo::Mark, String)>,
    undo_button: Option<Gd<Button>>,
    undo_t: f32,
    /// --saves-run: the frame and the failures so far; --saves-shots DIR.
    saves_run: Option<(u32, u32)>,
    saves_shots: Option<std::path::PathBuf>,
    // screenshots: (frames left, path)
    shot: Option<(u32, String)>,
    /// Photo mode (F12): frames to wait with the HUD hidden, then the file.
    photo: Option<(u32, String)>,
    /// `--orbit x,z,dist`: the camera slowly circles this valley point, and
    /// seconds into it.
    orbit: Option<(f32, f32, f32)>,
    tour: Option<f32>,
    /// A scripted run: saves go to a temporary folder, no autosaves.
    scripted: bool,
    autosave_t: f32,
    // sound
    synth: sound::Synth,
    audio: Option<Gd<AudioStreamGeneratorPlayback>>,
    settings: settings::Settings,
    sound_widgets: Option<(Gd<godot::classes::CheckButton>, Gd<godot::classes::HSlider>, Gd<godot::classes::CheckButton>, Gd<godot::classes::HSlider>)>,
    amb_widget: Option<Gd<godot::classes::HSlider>>,
    gfx_widgets: Option<(Gd<godot::classes::CheckButton>, Gd<godot::classes::CheckButton>, Gd<godot::classes::CheckButton>)>,
    world_widgets: Option<(Gd<godot::classes::CheckButton>, Gd<godot::classes::CheckButton>)>,
    /// Time of day in hours, and whether it runs (Shift+N or menu toggles).
    tod: f32,
    day_cycle: bool,
    sun: Option<Gd<DirectionalLight3D>>,
    env: Option<Gd<Environment>>,
    sky_mat: Option<Gd<ProceduralSkyMaterial>>,
    smoke_mat: Option<Gd<godot::classes::ShaderMaterial>>,
    lamps_on: f32,
    /// The weather as `--weather` sets it (screenshots, which are fair
    /// unless asked), how wet the streets are (0 dry to 1), and the rain
    /// and snow falling round the view (`build_weather`).
    weather_force: Option<era_art::Weather>,
    /// Where this session's weather starts (seconds into the spells), so
    /// each opens differently.
    weather_seed: f32,
    wet: f32,
    rain_fx: Option<(Gd<GpuParticles3D>, Gd<ParticleProcessMaterial>)>,
    snow_fx: Option<(Gd<GpuParticles3D>, Gd<ParticleProcessMaterial>)>,
    /// What the step last saw: buildings alight, an offer open, the money
    /// warning said (for the bell, the pause and the toasts).
    burning_before: usize,
    offer_before: bool,
    alarm_before: u8,
    // The free world: the point under the cursor, the drawing tools.
    free_hover: Option<[f32; 2]>,
    free_trees: ground::Trees,
    /// The trees by chunk as last made, to make again only where they've
    /// changed.
    /// (A tick's are brought up to date on its own thread.)
    trees_kept: std::sync::Arc<std::sync::Mutex<era_art::freeworld::TreesKept>>,
    free_drawn: Option<u64>,
    /// The ground drawn: its heights' and woods' key.
    free_ground: Option<u64>,
    /// What the land beyond the region was drawn for
    /// (`era_art::beyond::key`).
    free_beyond: Option<u64>,
    /// The drawing tool: the way it lays, raised or not, bulldozing, and
    /// the points of the way being drawn (its start and, with shift, a bend).
    free_way: era_world::net::Way,
    free_raised: bool,
    /// The road tool lays deep plots (G).
    free_deep: bool,
    /// Chosen bridge architecture (`V` cycles; `Auto` picks by era/span/height).
    free_bridge: era_world::net::BridgeKind,
    /// Prefer boring tunnels through hills (`T` toggles; deep cuts tunnel automatically once unlocked).
    free_tunnel: bool,
    /// The street parking tool's style (Shift+P again) and meters (M).
    free_kerb_style: era_world::kerb::Style,
    free_kerb_meters: bool,
    /// The rail tool lays run-round loops at the ends of lines (Shift+L).
    free_loop: bool,
    /// The rail tool builds engine sheds over the ends of lines (`free_ui`'s Shed).
    free_shed: bool,
    free_dozer: bool,
    /// The streetcar tool: click a road to lay track (or take it up).
    free_tram: bool,
    /// The overlay shown (O cycles), and what it was drawn for.
    free_overlay: Overlay,
    /// --gallery: models stood in a row for screenshots (model, where, yaw).
    gallery: Vec<(Model, [f32; 2], f32)>,
    free_overlay_key: Option<(Overlay, u64, u64)>,
    /// The sewer, levee, land or paving tool.
    free_line: Option<free_ui::FreeAct>,
    /// The parking tool: click a plot to make it a lot.
    free_parking: bool,
    free_pts: Vec<[f32; 2]>,
    /// The plots the road being drawn would make.
    free_road_plots: RoadPlots,
    free_traffic: era_art::freetraffic::FreeTraffic,
    /// New buildings going up, and when the last chime for one rang.
    free_rise: era_art::freetown::Rise,
    /// The people in the parks, and how long they've been at it (not while
    /// the game is paused).
    play: era_art::play::Play,
    /// Where the train was, and when (`update_audio`).
    train_was: (Option<[f32; 2]>, f32),
    /// The cranes and carts of the docks, by the same clock.
    docks: era_art::dock::Docks,
    play_clock: f32,
    /// The services that aren't going up now, to draw, and which town and
    /// sites that's for (None: they all stand).
    services_but: Option<((u64, u64), std::sync::Arc<lots::Layer>)>,
    /// Per-chunk baked static building renderer (worker-thread baking + atomic handoff).
    building_chunks: chunks::ChunkRenderer,
    /// The ground, drawn in chunks.
    ground_chunks: ground::GroundChunks,
    last_chime: f32,
    /// Names on the shop signs near the camera, refreshed every few frames.
    sign_labels: Vec<Gd<godot::classes::Label3D>>,
    sign_tick: u32,
    /// Floating service-need badges over buildings missing power/water/road/workers.
    need_textures: Vec<Gd<godot::classes::ImageTexture>>,
    need_sprites: Vec<Gd<godot::classes::Sprite3D>>,
    need_shown: Vec<(Vector3, [f32; 2])>,
    /// `--free-selftest`: the frame of the scripted run, and what it has
    /// seen (segments, money, zoned plots, services) at each step.
    free_selftest: Option<u32>,
    /// The self-test's police station before and after expanding, and
    /// after Ctrl+Z.
    free_seen_expand: Vec<Option<(u8, [f32; 2])>>,
    free_seen: Vec<(usize, f64, usize, usize)>,
    /// With `--threaded-ticks`, the selftest's second part: (ways, tick)
    /// as it goes.
    free_seen_ticks: Vec<(usize, u32)>,
    /// The self-test: the service in hand and its size, as Z is pressed.
    free_seen_sizes: Vec<(Option<era_world::services::Service>, u8)>,
    /// The zoning tool: Some(zone) zones, Some(None) unzones; painting
    /// while the button is held.
    free_zone: Option<Option<era_world::plots::Zone>>,
    free_painting: bool,
    /// The historic district's tool paints plots in (or, begun on a
    /// painted plot, out) for the rest of a drag.
    free_hist_on: bool,
    /// A levelling drag under way (see `LevelDrag`).
    free_level: Option<LevelDrag>,
    /// Where a purchase of land being dragged out began.
    free_land_from: Option<[f32; 2]>,
    /// Where a city park is being dragged out from (`era_world::parks`).
    free_park_from: Option<[f32; 2]>,
    /// The Info tool's card, while it's open.
    free_inspect: Option<inspect_ui::InspectCard>,
    inspect_panel: Option<Gd<PanelContainer>>,
    /// Its title, what's wrong, and the rest.
    inspect_labels: Vec<Gd<Label>>,
    /// The card's button that brings a service up to date.
    inspect_upgrade: Option<Gd<Button>>,
    inspect_expand: Option<Gd<Button>>,
    /// The card's Expand outline shown without the pointer on its button
    /// (screenshots).
    expand_shown: bool,
    /// The service tool (B cycles through them).
    free_service: Option<era_world::services::Service>,
    /// The kind of power plant the Power tool builds (None: the era's
    /// usual, `Game::plant_now`); E again goes to the next.
    free_plant: Option<u8>,
    /// The size of service being placed (`era_world::sizes`).
    free_size: u8,
    free_bar: Option<Gd<PanelContainer>>,
    dock_cats: Vec<(Gd<Button>, free_ui::DockCat)>,
    free_drawer: Option<Gd<PanelContainer>>,
    free_drawer_title: Option<Gd<Label>>,
    free_drawer_pages: Vec<(free_ui::DockCat, Gd<Control>)>,
    free_open_cat: Option<free_ui::DockCat>,
    free_last_in_cat: [free_ui::FreeAct; 7],
    free_buttons: Vec<(Gd<Button>, free_ui::FreeAct)>,
    /// The landmark last chosen, and frames until `--landmarks` opens its drawer.
    free_landmark: era_world::services::Service,
    landmarks_pending: u8,
    free_opt_sep: Option<Gd<godot::classes::HSeparator>>,
    free_opt_row: Option<Gd<HBoxContainer>>,
    free_opt_label: Option<Gd<Label>>,
    free_raised_button: Option<Gd<Button>>,
    free_deep_button: Option<Gd<Button>>,
    free_tunnel_button: Option<Gd<Button>>,
    free_bridge_row: Option<Gd<HBoxContainer>>,
    free_bridge_buttons: Vec<Gd<Button>>,
    free_size_buttons: Vec<Gd<Button>>,
    free_plant_buttons: Vec<Gd<Button>>,
    free_park_buttons: Vec<Gd<Button>>,
    free_kerb_buttons: Vec<Gd<Button>>,
    free_meters_button: Option<Gd<Button>>,
    free_button_tips: Vec<String>,
    /// The tool last in hand (picking another clicks).
    free_act_last: Option<free_ui::FreeAct>,
    /// The demand meter's bars: homes, shops, mills.
    demand_fills: Vec<Gd<godot::classes::ColorRect>>,
    /// The bars' tracks, whose tooltips say what each comes from, and the
    /// week they were last written for.
    demand_tracks: Vec<Gd<godot::classes::ColorRect>>,
    demand_week: Option<u32>,
    free_speed_buttons: Vec<Gd<Button>>,
    free_speed_last: Option<usize>,
    free_last_month: Option<era_world::sim::Stats>,
    /// The tick under way on its own thread, if one is. It works on a copy
    /// of the town taken when the tick fell due; the town drawn meanwhile
    /// is as it was then. Done, its town takes over (`land_tick`).
    ticking: Option<Ticking>,
    /// Goes up whenever the town changes (a tick, an edit, a load): what's
    /// worked out from it alone is kept until then.
    town_ver: u64,
    snapshot: lots::Snapshot,
    /// What's asked of the whole town to draw it, as of `town_ver`.
    fresh: Option<fresh::Fresh>,
    /// What the lots are drawn for: the town, bare lots or not, the ground.
    lots_for: Option<(u64, bool, u64)>,
    /// A map of night light made again, until the lamps are lit.
    glow_due: Option<lots::Glow>,
    lots: lots::Blocks<era_art::freetown::LotBlock>,
    /// The roads and railways, and what draws a block of them.
    ways: lots::Blocks<era_art::ways::WayBlock>,
    ways_drawn: Option<era_art::ways::WayBlocks>,
    street: lots::Street,
    still: lots::Still,
    /// The wear drawn on the streets, as of this key.
    free_wear_key: Option<u64>,
    /// The floodwater drawn, as of this key (and the ground's).
    free_flood_key: Option<(u64, Option<u64>)>,
    free_trees_zoned: usize,
}

#[godot_api]
impl INode3D for EraCity {
    fn init(base: Base<Node3D>) -> Self {
        EraCity {
            base,
            free: None,
            clock: 0.0,
            acc: 0.0,
            speed: 0,
            last_speed: 1,
            camera: None,
            target: Vector3::new(64.0, 0.0, 66.0),
            yaw: 0.6,
            pitch: 0.85,
            dist: 40.0,
            orbiting: false,
            orbit_press_pos: None,
            panning: false,
            cam_shown: None,
            mouse_seen: None,
            mouse_moved: false,
            material: None,
            water_mat: None,
            sea_plane: None,
            terrain_node: None,
            highlight: None,
            unowned_node: None,
            multis: HashMap::new(),
            multi_nodes: HashMap::new(),
            ui_root: None,
            top_bar: None,
            top_date: None,
            top_money_btn: None,
            hud: None,
            top_buttons: None,
            alerts: None,
            alerts_key: None,
            alerts_hidden: false,
            abandoned_next: 0,
            budget_win: None,
            overlay_pane: None,
            overlay_groups: Vec::new(),
            overlay_legend: None,
            overlay_off_btn: None,
            news_box: None,
            news_items: Vec::new(),
            news_last: None,
            budget_label: None,
            dept_buttons: Vec::new(),
            toast: None,
            tip: None,
            tip_panel: None,
            hover_force: None,
            toast_panel: None,
            toast_left: 0.0,
            overlay_buttons: Vec::new(),
            side: None,
            offer_panel: None,
            offer_labels: Vec::new(),
            offer_show_btn: None,
            offer_ghost_root: None,
            offer_ghost_mat: None,
            offer_ghost_key: None,
            offer_overlay: None,
            offer_focus: None,
            offer_saved_view: None,
            reports: None,
            report_tabs: None,
            report_title: None,
            report_pages: Vec::new(),
            report_range: Vec::new(),
            report_key: None,
            minimap: None,
            minimap_panel: None,
            minimap_tex: None,
            minimap_base: Vec::new(),
            minimap_key: None,
            ui_era: 0,
            era_card_t: None,
            era_card: None,
            era_card_labels: Vec::new(),
            era_fade: None,
            menu_panel: None,
            menu_resume_button: None,
            menu_continue_button: None,
            menu_seed: None,
            newtown_panel: None,
            newtown_kind: None,
            newtown_sliders: None,
            newtown_labels: None,
            newtown_preview: None,
            newtown_caption: None,
            newtown_opts: era_world::mapgen::MapGenOptions::default(),
            newtown_seed_val: 1885,
            menu_speed: 1,
            in_game: false,
            tut: tutorial::State::default(),
            video: None,
            help_panel: None,
            confirm_panel: None,
            confirm_label: None,
            confirm_yes_button: None,
            gameover_panel: None,
            gameover_label: None,
            gameover_town: None,
            confirm: None,
            saves_panel: None,
            saves_rows: None,
            slot: None,
            saved_month: None,
            autosave_job: None,
            undo: Vec::new(),
            undo_mark: None,
            undo_button: None,
            undo_t: 0.0,
            saves_run: None,
            saves_shots: None,
            shot: None,
            photo: None,
            orbit: None,
            tour: None,
            scripted: false,
            autosave_t: 0.0,
            synth: sound::Synth::new(),
            audio: None,
            settings: settings::Settings::load(),
            sound_widgets: None,
            amb_widget: None,
            gfx_widgets: None,
            world_widgets: None,
            tod: 11.0,
            day_cycle: true,
            sun: None,
            env: None,
            sky_mat: None,
            smoke_mat: None,
            weather_force: None,
            weather_seed: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| (d.as_secs() % 100_000) as f32 * 0.37).unwrap_or(0.0),
            wet: 0.0,
            rain_fx: None,
            snow_fx: None,
            lamps_on: 0.0,
            burning_before: 0,
            offer_before: false,
            alarm_before: 0,
            free_hover: None,
            free_trees: Default::default(),
            trees_kept: Default::default(),
            free_drawn: None,
            free_ground: None,
            free_beyond: None,
            free_way: era_world::net::Way::Street,
            free_raised: false,
            free_deep: false,
            free_bridge: era_world::net::BridgeKind::Auto,
            free_tunnel: false,
            free_kerb_style: era_world::kerb::Style::Parallel,
            free_kerb_meters: false,
            free_loop: false,
            free_shed: false,
            free_dozer: false,
            free_tram: false,
            free_overlay: Overlay::None,
            gallery: Vec::new(),
            free_overlay_key: None,
            free_line: Some(free_ui::FreeAct::Info),
            free_parking: false,
            free_pts: Vec::new(),
            free_road_plots: RoadPlots::default(),
            free_traffic: era_art::freetraffic::FreeTraffic::new(7),
            free_rise: Default::default(),
            play: Default::default(),
            train_was: (None, 0.0),
            docks: Default::default(),
            play_clock: 0.0,
            services_but: None,
            building_chunks: chunks::ChunkRenderer::new(),
            ground_chunks: ground::GroundChunks::new(),
            last_chime: 0.0,
            sign_labels: Vec::new(),
            sign_tick: 0,
            need_textures: Vec::new(),
            need_sprites: Vec::new(),
            need_shown: Vec::new(),
            free_selftest: None,
            free_seen_expand: Vec::new(),
            free_seen: Vec::new(),
            free_seen_ticks: Vec::new(),
            free_seen_sizes: Vec::new(),
            free_zone: None,
            free_painting: false,
            free_hist_on: true,
            free_level: None,
            free_land_from: None,
            free_park_from: None,
            free_inspect: None,
            inspect_panel: None,
            inspect_labels: Vec::new(),
            inspect_upgrade: None,
            inspect_expand: None,
            expand_shown: false,
            free_service: None,
            free_plant: None,
            free_size: 0,
            free_bar: None,
            dock_cats: Vec::new(),
            free_drawer: None,
            free_drawer_title: None,
            free_drawer_pages: Vec::new(),
            free_open_cat: None,
            free_last_in_cat: free_ui::DockCat::ALL.map(|c| c.default_act()),
            free_buttons: Vec::new(),
            free_landmark: era_world::services::Service::GrandStation,
            landmarks_pending: 0,
            free_opt_sep: None,
            free_opt_row: None,
            free_opt_label: None,
            free_raised_button: None,
            free_deep_button: None,
            free_tunnel_button: None,
            free_bridge_row: None,
            free_bridge_buttons: Vec::new(),
            free_size_buttons: Vec::new(),
            free_plant_buttons: Vec::new(),
            free_park_buttons: Vec::new(),
            free_kerb_buttons: Vec::new(),
            free_meters_button: None,
            free_button_tips: Vec::new(),
            free_act_last: None,
            demand_fills: Vec::new(),
            demand_tracks: Vec::new(),
            demand_week: None,
            free_speed_buttons: Vec::new(),
            free_speed_last: None,
            free_last_month: None,
            ticking: None,
            town_ver: 1,
            snapshot: Default::default(),
            fresh: None,
            lots_for: None,
            glow_due: None,
            lots: Default::default(),
            ways: Default::default(),
            ways_drawn: None,
            street: Default::default(),
            still: Default::default(),
            free_wear_key: None,
            free_flood_key: None,
            free_trees_zoned: 0,
        }
    }

    fn ready(&mut self) {
        self.build_environment();
        self.build_scene_nodes();
        self.build_ui();
        self.build_audio();
        // Command line after `--` (see shots.rs for the ones that lay out a
        // town): --seed N, --load FILE, --view yaw,pitch,dist,x,z, --overlay
        // N, --reports N, --hour H, --night, --nohud, --shot FILE, --menu,
        // --controls, --card, --orbit x,z,dist, --free-selftest.
        let args: Vec<String> = Os::singleton().get_cmdline_user_args().as_slice().iter().map(|s| s.to_string()).collect();
        let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
        // Scripted runs (the selftest, screenshots, videos) save to a
        // throwaway folder, never over the player's town, and don't autosave.
        const SCRIPTED: [&str; 9] = ["--load", "--shot", "--free-selftest", "--orbit", "--ways", "--grow", "--tutorial-run", "--play-video", "--saves-run"];
        if args.iter().any(|a| SCRIPTED.contains(&a.as_str())) {
            self.scripted = true;
            era_world::saves::redirect(std::env::temp_dir().join(format!("era-shift-scripted-{}", std::process::id())));
        }
        if args.iter().any(|a| a == "--free-selftest") {
            self.free_selftest = Some(0);
        }
        // A new valley every game unless a seed is given; --load a save.
        let clock_seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64 % 1_000_000).unwrap_or(1885);
        // (The self-test's streets are laid by hand on the tutorial's valley;
        // on most others some land in water or on ground too steep.)
        let any_seed = if self.free_selftest.is_some() { tutorial::TUTORIAL_SEED } else { clock_seed };
        let seed = arg("--seed").and_then(|s| s.parse::<i64>().ok()).unwrap_or(any_seed);
        // The tutorial always plays the same valley.
        let tutorial = args.iter().any(|a| a == "--tutorial" || a == "--tutorial-run");
        let seed = if tutorial { tutorial::TUTORIAL_SEED } else { seed };
        let cli_opts = era_world::mapgen::MapGenOptions {
            kind: arg("--kind").and_then(|k| {
                era_world::ValleyKind::ALL
                    .into_iter()
                    .find(|v| format!("{v:?}").eq_ignore_ascii_case(&k) || v.name().eq_ignore_ascii_case(&k))
            }),
            terrain: arg("--terrain").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.5),
            water: arg("--water").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.5),
            woods: arg("--woods").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.5),
        };
        let game = match arg("--load").map(|p| std::fs::read(&p).map_err(|e| e.to_string()).and_then(|b| Game::decode(&b).map_err(|e| e.to_string()))) {
            Some(Ok(g)) => g,
            Some(Err(e)) => {
                godot_print!("[free] --load: {e}");
                Game::new_with(seed as u64, cli_opts)
            }
            None => Game::new_with(seed as u64, cli_opts),
        };
        let game = self.setup_free(game, &args);
        self.start_with(game);
        self.toast_left = 0.0;
        if args.iter().any(|a| a == "--zone-tool") {
            self.free_zone = Some(Some(era_world::plots::Zone::Res));
        }
        // Screenshots of the cursor's preview: --hover x,z puts the cursor
        // there (valley units); --dozer picks the bulldozer; --draw-from
        // x,z starts a way there; --tool-way N picks way N (1-6).
        let [ox, oy] = self.valley();
        let point = |name: &str| arg(name).and_then(|v| {
            let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            (n.len() == 2).then(|| [n[0] + ox, n[1] + oy])
        });
        self.hover_force = point("--hover");
        if let Some(p) = point("--draw-from") {
            self.free_pts = vec![p];
        }
        // --land-from x,z: the land tool, a purchase dragged out from there.
        if let Some(p) = point("--land-from") {
            self.free_line = Some(free_ui::FreeAct::Land);
            self.free_land_from = Some(p);
        }
        if args.iter().any(|a| a == "--dozer") {
            self.free_dozer = true;
        }
        // --deep: the road tool lays deep plots.
        if args.iter().any(|a| a == "--deep") {
            self.free_deep = true;
        }
        // --loop: the rail tool lays run-round loops (with --hover, a
        // shot of one about to be laid).
        if args.iter().any(|a| a == "--loop") {
            self.select_act(free_ui::FreeAct::Loop);
        }
        // --road-in: the Road in tool (with --hover, the road the county
        // would lay to there).
        if args.iter().any(|a| a == "--road-in") {
            self.select_act(free_ui::FreeAct::RoadIn);
        }
        // --shed: the rail tool builds engine sheds.
        if args.iter().any(|a| a == "--shed") {
            self.select_act(free_ui::FreeAct::Shed);
        }
        // --inspect x,z: the Info tool's card open on what stands there.
        if let Some(at) = point("--inspect") {
            self.free_inspect = Some(inspect_ui::InspectCard { at, week: u32::MAX, net: 0, card: Default::default(), money: 0.0 });
        }
        // --expand-shown: the card's Expand outline shown as if its button
        // were under the pointer.
        self.expand_shown = args.iter().any(|a| a == "--expand-shown");
        // --speed N: start the clock (screenshots of a town at work).
        if let Some(n) = arg("--speed").and_then(|s| s.parse::<u32>().ok()) {
            self.set_speed(n);
        }
        // --key K: open a tool or category at startup (screenshots).
        if let Some(k) = arg("--key") {
            match k.to_uppercase().as_str() {
                "1" => self.press_category_key(free_ui::DockCat::Roads, false),
                "2" => self.press_category_key(free_ui::DockCat::Zones, false),
                "3" => self.press_category_key(free_ui::DockCat::Transit, false),
                "4" => self.press_category_key(free_ui::DockCat::Utilities, false),
                "5" => self.press_category_key(free_ui::DockCat::Services, false),
                "6" => self.press_category_key(free_ui::DockCat::Landmarks, false),
                "7" => self.press_category_key(free_ui::DockCat::Land, false),
                "I" | "-" => self.select_inspect(),
                "X" => self.select_act(free_ui::FreeAct::Dozer),
                "W" => self.select_act(free_ui::FreeAct::Widen),
                "J" => self.select_act(free_ui::FreeAct::Pave),
                "K" => self.select_act(free_ui::FreeAct::Land),
                "Y" => self.select_act(free_ui::FreeAct::Sewer),
                "L" => self.select_act(free_ui::FreeAct::Levee),
                "T" => self.select_act(free_ui::FreeAct::Tram),
                "P" => self.select_act(free_ui::FreeAct::Parking),
                "^P" => self.take_kerb_tool(),
                "E" => self.select_act(free_ui::FreeAct::Service(era_world::services::Service::Power)),
                "=" => self.select_act(free_ui::FreeAct::Level),
                _ => {}
            }
        }
        // --level x0,z0,x1,z1[,x2,z2...][,open]: a levelling drag along
        // those points, done (or, with an odd number left over, still
        // under way: its plate shows) at the start, for screenshots.
        if let Some(v) = arg("--level") {
            let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if n.len() >= 4
                && let Some(g) = free_mut!(self)
            {
                let pts: Vec<[f32; 2]> = n.chunks_exact(2).map(|c| [c[0] + ox, c[1] + oy]).collect();
                let y = g.map.height(pts[0]);
                let mut d = LevelDrag { y, pts: Vec::new(), spent: 0.0, broke: false };
                for w in pts.windows(2) {
                    let (a, b) = (w[0], w[1]);
                    let steps = (era_world::geom::dist(a, b) / LEVEL_STEP).ceil().max(1.0) as usize;
                    for k in 0..=steps {
                        let q = era_world::geom::lerp(a, b, k as f32 / steps as f32);
                        if let Ok(c) = g.level_ground(q, y) {
                            d.spent += c;
                        }
                        d.pts.push(q);
                    }
                }
                godot_print!("[free] --level: ${:.0}", d.spent);
                if n.len() % 2 == 1 {
                    self.free_level = Some(d);
                } else {
                    g.levelled();
                }
            }
        }
        // --landmarks: the landmarks' menu open (for a screenshot).
        if args.iter().any(|a| a == "--landmarks") {
            self.landmarks_pending = 8;
        }
        if let Some(w) = arg("--tool-way").and_then(|n| n.parse::<usize>().ok()).and_then(|n| era_world::net::Way::ALL.get(n.wrapping_sub(1)).copied()) {
            self.select_act(free_ui::FreeAct::Way(w));
            // (Picking the tool starts afresh: the way being drawn again.)
            if let Some(p) = point("--draw-from") {
                self.free_pts = vec![p];
            }
        }
        if args.iter().any(|a| a == "--card") {
            self.ui_era = usize::MAX;
            self.era_card_t = Some(0.0);
        }
        // --reports N: open the reports window on page N (0 overview .. 5 news).
        if let Some(k) = arg("--reports").and_then(|s| s.parse::<i32>().ok()) {
            self.show_reports(true);
            self.show_report_page(k);
        }
        // --budget: open the budget window.
        if args.iter().any(|a| a == "--budget") {
            self.toggle_budget();
        }
        if let Some(o) = arg("--overlay").and_then(|s| s.parse::<i32>().ok()) {
            self.set_overlay(o);
        }
        if let Some(v) = arg("--view") {
            let p: Vec<f32> = v.split(',').filter_map(|s| s.parse().ok()).collect();
            if p.len() == 5 {
                (self.yaw, self.pitch, self.dist) = (p[0], p[1], p[2]);
                // --view yaw,pitch,dist,x,z: x and z in valley coordinates.
                self.target = Vector3::new(p[3] + ox, 0.0, p[4] + oy);
            }
        }
        // --view-at hospital: over the first of that service, whatever
        // place --view gave.
        if let Some(name) = arg("--view-at") {
            if let Some(s) = self.free.as_ref().and_then(|g| g.services.iter().find(|s| s.kind.name().to_lowercase().starts_with(&name))) {
                let c = s.centre();
                self.target = Vector3::new(c[0], 0.0, c[1]);
            }
        }
        // --pick police@2 (with --view): that service in hand, in that size,
        // over the middle of the view.
        if let Some(spec) = arg("--pick") {
            let (name, size) = spec.split_once('@').unwrap_or((&spec, "0"));
            // A park over an area (--pick plaza), dragged out from
            // --park-from x,z to the view's middle.
            if let Some(s) = era_world::parks::PARK_KINDS.into_iter().filter(|&k| era_world::parks::is_area(k)).find(|s| s.name().to_lowercase().replace(' ', "").starts_with(&name.to_lowercase())) {
                let act = free_ui::FreeAct::Service(s);
                self.select_act(act);
                self.free_open_cat = act.category();
                self.hover_force = Some([self.target.x, self.target.z]);
                let p: Vec<f32> = arg("--park-from").unwrap_or_default().split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if p.len() == 2 {
                    self.free_park_from = Some([p[0] + ox, p[1] + oy]);
                }
            } else if let Some(s) = era_world::services::Service::ALL.into_iter().find(|s| s.name().to_lowercase().starts_with(&name.to_lowercase())) {
                let act = free_ui::FreeAct::Service(s);
                self.select_act(act);
                self.free_open_cat = act.category();
                if s.sized() {
                    self.free_size = size.parse::<u8>().unwrap_or(0).min(era_world::sizes::SIZES - 1);
                }
                self.hover_force = Some([self.target.x, self.target.z]);
            }
        }
        if let Some(spec) = arg("--orbit") {
            let v: Vec<f32> = spec.split(',').filter_map(|p| p.trim().parse().ok()).collect();
            if v.len() == 3 {
                self.orbit = Some((v[0] + ox, v[1] + oy, v[2]));
                self.tour = Some(0.0);
            }
        }
        // `--hour H`: a fixed time of day (screenshots); `--night`: 22:00.
        if let Some(h) = arg("--hour").and_then(|s| s.parse::<f32>().ok()) {
            self.tod = h.rem_euclid(24.0);
            self.day_cycle = false;
        } else if args.iter().any(|a| a == "--night") {
            self.tod = 22.0;
            self.day_cycle = false;
        } else if args.iter().any(|a| a == "--shot") || self.free_selftest.is_some() {
            // Screenshots keep the midday light unless asked otherwise.
            self.tod = 12.0;
            self.day_cycle = false;
        }
        if args.iter().any(|a| a == "--nohud") {
            if let Some(r) = self.ui_root.as_mut() {
                r.set_visible(false);
            }
        }
        // Look at the ground under the view target, not below the hills.
        if let Some(g) = &self.free {
            self.target.y = era_art::freeworld::surface_y(&g.map, self.target.x, self.target.z);
        }
        // --weather clear|overcast|rain|storm|snow: that weather and no
        // other (streets wet in the rain). Screenshots are fair unless
        // they ask.
        if let Some(w) = arg("--weather").and_then(|s| era_art::Weather::named(&s)) {
            self.weather_force = Some(w);
            self.wet = if w.rain > 0.0 { 1.0 } else { 0.0 };
        } else if args.iter().any(|a| a == "--shot") || self.free_selftest.is_some() {
            self.weather_force = Some(era_art::Weather::default());
        }
        // --clock T: start the animation clock at T seconds (planes in
        // flight, smoke, rotors where a shot wants them).
        if let Some(t) = arg("--clock").and_then(|s| s.parse::<f32>().ok()) {
            self.clock = t;
        }
        // --gallery "Model;Model;..." (as Debug prints them, e.g.
        // "House(0,1,2)" or "Skyscraper(1,8,8,40,false,0)" or "Proc(Home,1,4,4,2,7)")
        // --gallery-at x,z,step[,yaw[,per_row]]: stand those models in rows on the ground.
        if let Some(spec) = arg("--gallery") {
            let names: HashMap<String, Model> = Model::all().into_iter().map(|m| (format!("{m:?}").replace(' ', ""), m)).collect();
            let at: Vec<f32> = arg("--gallery-at").unwrap_or_default().split(',').filter_map(|x| x.trim().parse().ok()).collect();
            let (x0, z0, step) = (at.first().copied().unwrap_or(30.0) + ox, at.get(1).copied().unwrap_or(30.0) + oy, at.get(2).copied().unwrap_or(1.6));
            let yaw = at.get(3).copied().unwrap_or(0.0);
            let per = at.get(4).copied().unwrap_or(8.0).max(1.0) as usize;
            for (i, name) in spec.split(';').map(|n| n.replace(' ', "")).filter(|n| !n.is_empty()).enumerate() {
                match Model::parse_gallery(&name).or_else(|| names.get(&name).copied()) {
                    Some(m) => self.gallery.push((m, [x0 + (i % per) as f32 * step, z0 + (i / per) as f32 * step], yaw)),
                    None => godot_print!("[free] gallery: no model {name}"),
                }
            }
        }
        // --offer <KindName>: open a specific special offer (for dev-log screenshots
        // and visual verification of the translucent ghost & camera framing).
        if let Some(name) = arg("--offer")
            && let Some(g) = free_mut!(self)
        {
            if let Some(&kind) = era_world::events::OfferKind::ALL.iter().find(|k| format!("{k:?}").eq_ignore_ascii_case(&name)) {
                let mut site_line = g.offer_site(kind);
                if site_line.is_none() {
                    if let Some(svc) = kind.landmark() {
                        site_line = g.landmark_sites(svc).into_iter().next().map(|s| (Some(s), None));
                    } else if kind == era_world::events::OfferKind::PowerFranchise {
                        let mut rich = g.clone();
                        rich.money = 1e12;
                        site_line = rich.landmark_sites(era_world::services::Service::Power).into_iter().next().map(|s| (Some(s), None));
                    } else if kind == era_world::events::OfferKind::Highway {
                        let c = g.town_centre().unwrap_or_else(|| { let (o, e) = g.map.valley(); era_world::geom::add(o, era_world::geom::mul(e, 0.5)) });
                        site_line = g.highway_line(c).map(|l| (None, Some(l)));
                    } else {
                        site_line = Some((None, None));
                    }
                }
                if let Some((site, line)) = site_line {
                    let week = g.week;
                    g.offers.open = Some(era_world::events::Offer { kind, site, line, week, cost: 0.0, detail: String::new() });
                    let preview = era_art::freetown::offer_preview(g, g.offers.open.as_ref().unwrap());
                    if arg("--view").is_none()
                        && let Some((xz, dist)) = preview.focus
                    {
                        self.target = Vector3::new(xz[0], 0.0, xz[1]);
                        self.dist = dist;
                    }
                }
            }
        }
        if let Some(path) = arg("--shot") {
            let frames = arg("--shot-frames").and_then(|s| s.parse().ok());
            self.shot = Some((frames.unwrap_or(30), path));
        }
        // A plain start opens on the main menu over a fresh valley (with
        // Continue if there is a saved town). Any flag goes straight in;
        // `--menu` and `--controls` show those (for screenshots).
        let direct = args.iter().any(|a| a.starts_with("--"));
        self.in_game = direct;
        if args.iter().any(|a| a == "--play-video") {
            self.video = Some(video::Video::new());
        }
        if !direct || args.iter().any(|a| a == "--menu" || a == "--play-video") {
            self.show_menu(false);
            self.toast_left = 0.0;
        }
        if args.iter().any(|a| a == "--new-town") {
            let s = arg("--seed").and_then(|s| s.parse::<i64>().ok()).unwrap_or(4242);
            let kind = arg("--kind").and_then(|k| {
                era_world::ValleyKind::ALL
                    .into_iter()
                    .find(|v| format!("{v:?}").eq_ignore_ascii_case(&k) || v.name().eq_ignore_ascii_case(&k))
            });
            self.newtown_opts = era_world::mapgen::MapGenOptions {
                kind,
                terrain: arg("--terrain").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.5),
                water: arg("--water").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.5),
                woods: arg("--woods").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.5),
            };
            self.newtown_seed_val = s;
            self.open_new_town_with(s, self.newtown_opts);
            self.toast_left = 0.0;
        }
        if args.iter().any(|a| a == "--controls") {
            self.toggle_help();
        }
        if args.iter().any(|a| a == "--saves-run") {
            self.saves_run = Some((0, 0));
            self.saves_shots = arg("--saves-shots").map(std::path::PathBuf::from);
        }
        if tutorial {
            self.begin_tutorial(arg("--tutorial-step").and_then(|s| s.parse::<usize>().ok()).map(|n| n.saturating_sub(1)).unwrap_or(0));
            if args.iter().any(|a| a == "--tutorial-run") {
                self.tut.run = Some(0);
                self.tut.shots = arg("--tutorial-shots").map(std::path::PathBuf::from);
            }
        }
    }

    fn process(&mut self, delta: f64) {
        let dt = (delta as f32).min(0.1);
        self.clock += dt;
        self.free_selftest_step();
        self.autosave_step(dt);
        self.poll_ui();
        self.tutorial_step();
        self.saves_run_step();
        self.video_step();
        self.camera_keys(dt);
        self.tour_step(dt);
        self.place_camera(dt);
        self.step(dt);
        if let Some(g) = &self.free {
            // Paused, the traffic stands still too (Kyle: "pause doesn't
            // appear to pause the simulation"); it still follows changes
            // to the ways. Screenshots, taken paused, keep it moving.
            let still = self.speed == 0 && self.shot.is_none();
            // Cars and people about where the camera looks, as busy there
            // as the town's rules make those streets, wherever that is.
            self.free_traffic.set_view(Some(([self.target.x, self.target.z], (self.dist * TRAFFIC_REACH).clamp(TRAFFIC_NEAR, TRAFFIC_FAR))));
            self.free_traffic.update(g, if still { 0.0 } else { dt });
            // (Wrapped now and then, to stay exact.)
            self.play_clock = if still { self.play_clock } else { (self.play_clock + dt) % 36_000.0 };
            // --follow-ambulance: with the first ambulance on a call.
            static AMBULANCE: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::args().any(|a| a == "--follow-ambulance"));
            if *AMBULANCE && let Some(p) = self.free_traffic.ambulance_at() {
                self.target = Vector3::new(p[0], self.target.y, p[1]);
            }
            // --follow-train: keep the first train in view (screenshots).
            static FOLLOW: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::args().any(|a| a == "--follow-train"));
            if *FOLLOW && let Some(p) = self.free_traffic.train_at() {
                self.target = Vector3::new(p[0], p[1], p[2]);
            }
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
                // --photo with --shot: press F12 a few frames before the shot (a test).
                if n == 6 && std::env::args().any(|a| a == "--photo") {
                    self.take_photo();
                }
                // --demand-tip N with --shot: the mouse over demand bar N
                // (0 homes, 1 shops, 2 mills), for a shot of its tooltip.
                if n == 50
                    && let Some(i) = std::env::args().skip_while(|a| a != "--demand-tip").nth(1).and_then(|v| v.parse::<usize>().ok())
                    && let Some(t) = self.demand_tracks.get(i)
                {
                    let r = t.get_global_rect();
                    let at = r.position + r.size * 0.5;
                    let mut m = InputEventMouseMotion::new_gd();
                    m.set_position(at);
                    m.set_global_position(at);
                    if let Some(mut vp) = self.base().get_viewport() {
                        vp.warp_mouse(at);
                    }
                    self.push(m.upcast());
                }
                self.shot = Some((n - 1, path));
            }
        }
    }

    fn unhandled_input(&mut self, event: Gd<InputEvent>) {
        // The menu, the controls sheet and the start-over box hold the keys.
        let boxed = self.menu_open() || self.newtown_open() || self.help_open() || self.confirm_open() || self.saves_open() || self.game_over_open();
        if !boxed {
            // A click that builds can be undone: the town as it found it.
            let press = event.clone().try_cast::<InputEventMouseButton>().is_ok_and(|mb| mb.is_pressed() && mb.get_button_index() == MouseButton::LEFT);
            // (A tick under way lands first: the mark is of the town the
            // click will change.)
            if press {
                self.land_tick();
            }
            if press && self.undo_mark.is_none() {
                let what = self.tool_label();
                self.undo_mark = self.free.as_ref().map(|g| (g.undo_mark(), what));
            }
            let used = self.free_input(&event);
            if self.undo_mark.is_some() && !self.free_painting {
                self.undo_commit();
            }
            if used {
                return;
            }
        }
        if let Ok(k) = event.clone().try_cast::<InputEventKey>() {
            if k.is_pressed() && !k.is_echo() {
                if k.is_shift_pressed() && k.get_keycode() == Key::F8 {
                    self.toggle_music();
                } else if k.is_shift_pressed() && !k.is_ctrl_pressed() && !k.is_alt_pressed() && k.get_keycode() == Key::V {
                    self.settings.weather = !self.settings.weather;
                    self.settings.save();
                    self.sync_world_widgets();
                    self.show_toast(if self.settings.weather { "Weather: on (Shift+V)" } else { "Always fair weather (Shift+V)" });
                } else if k.is_shift_pressed() && !k.is_ctrl_pressed() && !k.is_alt_pressed() && k.get_keycode() == Key::N {
                    self.day_cycle = !self.day_cycle;
                    if !self.day_cycle {
                        self.tod = 12.0;
                    }
                    self.sync_world_widgets();
                    self.show_toast(if self.day_cycle { "Day and night: on (Shift+N)" } else { "Always day (Shift+N)" });
                } else {
                    self.key(k.get_keycode());
                }
            }
            return;
        }
        if boxed {
            return;
        }
        if let Ok(mb) = event.clone().try_cast::<InputEventMouseButton>() {
            let pressed = mb.is_pressed();
            match mb.get_button_index() {
                MouseButton::RIGHT => {
                    if pressed {
                        self.orbiting = true;
                        self.orbit_press_pos = Some(mb.get_position());
                    } else {
                        self.orbiting = false;
                        if self.orbit_press_pos.take().is_some_and(|p| p.distance_to(mb.get_position()) < 6.0) {
                            self.right_click_cancel();
                        }
                    }
                }
                MouseButton::MIDDLE => self.panning = pressed,
                MouseButton::WHEEL_UP if pressed => self.dist = (self.dist * 0.9).max(4.0),
                MouseButton::WHEEL_DOWN if pressed => self.dist = (self.dist / 0.9).min(self.max_dist()),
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

impl EraCity {
    /// The map's extent (the classic map's before a game is loaded).
    pub(crate) fn map_size(&self) -> [f32; 2] {
        self.free.as_ref().map_or(era_world::mapgen::CLASSIC, |g| g.map.size())
    }

    /// The corner of the valley the town started in, where scripted
    /// coordinates are measured from.
    pub(crate) fn valley(&self) -> [f32; 2] {
        self.free.as_ref().map_or([era_world::mapgen::CLASSIC[0] / 4.0, era_world::mapgen::CLASSIC[1] / 4.0], |g| g.map.valley().0)
    }

    /// The camera's home: over the middle of the valley.
    pub(crate) fn home_target(&self) -> Vector3 {
        let o = self.valley();
        let e = self.free.as_ref().map_or([era_world::mapgen::CLASSIC[0] / 2.0, era_world::mapgen::CLASSIC[1] / 2.0], |g| g.map.valley().1);
        Vector3::new(o[0] + e[0] / 2.0, 0.0, o[1] + e[1] / 2.0 + 2.0)
    }

    /// The farthest the camera draws back: enough to see most of the map.
    pub(crate) fn max_dist(&self) -> f32 {
        let ms = self.map_size();
        150.0f32.max(0.62 * ms[0].max(ms[1]))
    }

    /// How far past the map's edges the land beyond it goes (0 for the
    /// classic map, which has none).
    fn beyond_past(&self) -> f32 {
        self.free.as_ref().and_then(|g| g.map.beyond.as_ref()).map_or(0.0, |b| b.past)
    }

    /// Lazily create and register a `MultiMesh` + `MultiMeshInstance3D` for
    /// `model` on first use so combinatorial procedural buildings cost zero
    /// startup time and zero unused GPU meshes.
    fn ensure_multi(&mut self, model: Model) {
        if self.multis.contains_key(&model) {
            return;
        }
        let ms = self.map_size();
        let mut mm = MultiMesh::new_gd();
        mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        mm.set_use_colors(true);
        mm.set_use_custom_data(true);
        mm.set_mesh(&to_array_mesh(&model.build()));
        mm.set_custom_aabb(godot::builtin::Aabb::new(
            Vector3::new(-20.0, -10.0, -20.0),
            Vector3::new(ms[0] + 40.0, 70.0, ms[1] + 40.0),
        ));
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
                let mut shader = godot::classes::Shader::new_gd();
                shader.set_code(include_str!("flame.gdshader"));
                let mut fm = godot::classes::ShaderMaterial::new_gd();
                fm.set_shader(&shader);
                node.set_material_override(&fm);
                node.set_cast_shadows_setting(godot::classes::geometry_instance_3d::ShadowCastingSetting::OFF);
            }
            Model::WaterJet => {
                let mut shader = godot::classes::Shader::new_gd();
                shader.set_code(include_str!("water_jet.gdshader"));
                let mut wm = godot::classes::ShaderMaterial::new_gd();
                wm.set_shader(&shader);
                node.set_material_override(&wm);
                node.set_cast_shadows_setting(godot::classes::geometry_instance_3d::ShadowCastingSetting::OFF);
            }
            Model::SirenFlash(_) => {
                let mut sm = vertex_color_material();
                sm.set_shading_mode(godot::classes::base_material_3d::ShadingMode::UNSHADED);
                sm.set_albedo(godot::builtin::Color::from_rgba(2.4, 2.4, 2.4, 1.0));
                node.set_material_override(&sm);
                node.set_cast_shadows_setting(godot::classes::geometry_instance_3d::ShadowCastingSetting::OFF);
            }
            _ => {
                if let Some(mat) = self.material.as_ref() {
                    node.set_material_override(mat);
                }
            }
        }
        node.set_visible(false);
        self.base_mut().add_child(&node);
        self.multis.insert(model, mm);
        self.multi_nodes.insert(model, node);
    }

    /// The animated sea's plane over the map and 300 units beyond it (out
    /// to the horizon round a region); and the box Godot culls each
    /// model's instances by, over the map.
    fn fit_sea(&mut self) {
        let ms = self.map_size();
        let past = self.beyond_past().max(300.0);
        for mm in self.multis.values_mut() {
            mm.set_custom_aabb(godot::builtin::Aabb::new(Vector3::new(-20.0, -10.0, -20.0), Vector3::new(ms[0] + 40.0, 70.0, ms[1] + 40.0)));
        }
        let Some(water) = self.sea_plane.as_mut() else { return };
        let mut plane = godot::classes::PlaneMesh::new_gd();
        plane.set_size(Vector2::new(ms[0] + 2.0 * past, ms[1] + 2.0 * past));
        water.set_mesh(&plane);
        water.set_position(Vector3::new(ms[0] / 2.0, terrain::WATER_Y + 0.015, ms[1] / 2.0));
    }

    pub(crate) fn apply_graphics_settings(&mut self) {
        let st = self.settings;
        if let Some(env) = self.env.as_mut() {
            env.set_ssr_enabled(st.ssr);
            env.set_ssil_enabled(st.ssil);
        }
        if let Some(sun) = self.sun.as_mut() {
            use godot::classes::directional_light_3d::ShadowMode;
            use godot::classes::light_3d::Param;
            sun.set_shadow_mode(if st.high_shadows { ShadowMode::PARALLEL_4_SPLITS } else { ShadowMode::PARALLEL_2_SPLITS });
            sun.set_param(Param::SHADOW_MAX_DISTANCE, if st.high_shadows { 95.0 } else { 65.0 });
        }
    }
}

/// An instance as MultiMesh buffer data: its transform (3 x 4), its tint
/// and its custom data (see `Instance::custom`).
pub(crate) fn instance_floats(inst: &era_art::Instance) -> [f32; 20] {
    let (s, c) = inst.yaw.sin_cos();
    let [sx, sy, sz] = inst.scale;
    let [px, py, pz] = inst.pos;
    let (t, gd) = (inst.tint, inst.custom());
    // Its axes in the world: sideways, up and forward (the nose raised by
    // its pitch).
    let (sp, cp) = inst.pitch.sin_cos();
    let (x, y, z) = ([c, 0.0, -s], [-s * sp, cp, -c * sp], [s * cp, sp, c * cp]);
    [x[0] * sx, y[0] * sy, z[0] * sz, px, x[1] * sx, y[1] * sy, z[1] * sz, py, x[2] * sx, y[2] * sy, z[2] * sz, pz, t[0], t[1], t[2], t[3], gd[0], gd[1], gd[2], gd[3]]
}

#[godot_api]
impl EraCity {
    /// Start a new game in valley `seed`.
    #[func]
    pub fn new_game(&mut self, seed: i64) {
        self.new_game_with(seed, era_world::mapgen::MapGenOptions::default());
    }

    /// Start a new game in region `seed` with explicit map generation options.
    pub fn new_game_with(&mut self, seed: i64, opts: era_world::mapgen::MapGenOptions) {
        let g = Game::new_with(seed as u64, opts);
        let valley = g.map.summary.kind.name();
        self.start_with(g);
        self.show_toast(&format!("1885 — {valley} (seed {seed}). Lay streets on from the road in (1) and zone homes, shops and mills (2). Space starts time; F2 lists keys."));
        self.set_speed(0);
    }

    /// Look at the next abandoned building, and open its card.
    #[func]
    pub fn show_abandoned(&mut self) {
        let Some(g) = self.free.as_ref() else { return };
        let all: Vec<[f32; 2]> = g.plots.iter().filter(|p| p.building.is_some_and(|b| b.abandoned && !b.ruin)).map(|p| p.centre).collect();
        if all.is_empty() {
            return;
        }
        let at = all[self.abandoned_next % all.len()];
        self.abandoned_next = (self.abandoned_next + 1) % all.len();
        self.target = Vector3::new(at[0], era_art::freeworld::surface_y(&g.map, at[0], at[1]), at[1]);
        self.dist = self.dist.min(16.0);
        self.open_inspect(at);
    }

    #[func]
    pub fn show_offer_site(&mut self) {
        if let Some((xz, dist)) = self.offer_focus {
            self.target = Vector3::new(xz[0], 0.0, xz[1]);
            self.dist = dist;
        }
    }

    /// Clear offer ghost nodes and preview state; when `restore` is true, smoothly
    /// return the camera to where the player was looking before the offer opened.
    fn clear_offer_ghost(&mut self, restore: bool) {
        if let Some(root) = self.offer_ghost_root.as_mut() {
            for i in (0..root.get_child_count()).rev() {
                if let Some(mut ch) = root.get_child(i) {
                    root.remove_child(&ch);
                    ch.queue_free();
                }
            }
        }
        self.offer_ghost_key = None;
        self.offer_overlay = None;
        self.offer_focus = None;
        if restore
            && let Some((t, y, p, d)) = self.offer_saved_view.take()
        {
            self.target = t;
            self.yaw = y;
            self.pitch = p;
            self.dist = d;
        } else {
            self.offer_saved_view = None;
        }
    }

    /// Sync translucent ghost models and ground highlights with `game.offers.open`.
    fn sync_offer_ghost(&mut self) {
        let Some(open_offer) = self.free.as_ref().and_then(|g| g.offers.open.clone()) else {
            if self.offer_ghost_key.is_some() {
                self.clear_offer_ghost(true);
            }
            return;
        };
        let wanted_key = Some((open_offer.kind, open_offer.week));
        if wanted_key != self.offer_ghost_key {
            if self.offer_saved_view.is_none() {
                self.offer_saved_view = Some((self.target, self.yaw, self.pitch, self.dist));
            }
            let preview = {
                let g = self.free.as_ref().unwrap();
                era_art::freetown::offer_preview(g, &open_offer)
            };
            for inst in &preview.instances {
                self.ensure_multi(inst.model);
            }
            if let Some(root) = self.offer_ghost_root.as_mut() {
                for i in (0..root.get_child_count()).rev() {
                    if let Some(mut ch) = root.get_child(i) {
                        root.remove_child(&ch);
                        ch.queue_free();
                    }
                }
                if let Some(gmat) = self.offer_ghost_mat.as_ref() {
                    for inst in &preview.instances {
                        if let Some(mesh) = self.multis.get(&inst.model).and_then(|mm| mm.get_mesh()) {
                            let mut mi = MeshInstance3D::new_alloc();
                            mi.set_mesh(&mesh);
                            mi.set_material_override(gmat);
                            mi.set_cast_shadows_setting(godot::classes::geometry_instance_3d::ShadowCastingSetting::OFF);
                            let (s, c) = inst.yaw.sin_cos();
                            let [sx, sy, sz] = inst.scale;
                            let [px, py, pz] = inst.pos;
                            let (sp, cp) = inst.pitch.sin_cos();
                            let bx = Vector3::new(c * sx, 0.0, -s * sx);
                            let by = Vector3::new(-s * sp * sy, cp * sy, -c * sp * sy);
                            let bz = Vector3::new(s * cp * sz, sp * sz, c * cp * sz);
                            mi.set_transform(Transform3D::new(Basis::from_cols(bx, by, bz), Vector3::new(px, py, pz)));
                            root.add_child(&mi);
                        }
                    }
                }
            }
            if self.shot.is_none()
                && let Some((xz, dist)) = preview.focus
            {
                self.target = Vector3::new(xz[0], 0.0, xz[1]);
                self.dist = dist;
            }
            self.offer_overlay = Some(preview.overlay);
            self.offer_focus = preview.focus;
            self.offer_ghost_key = wanted_key;
        }
        if let Some(gmat) = self.offer_ghost_mat.as_mut() {
            let pulse = 0.62 + 0.12 * (self.clock * 3.0).sin();
            gmat.set_albedo(rgba(0.55, 0.88, 1.0, pulse));
            gmat.set_emission_energy_multiplier(0.42 + 0.24 * (0.5 + 0.5 * (self.clock * 3.0).sin()));
        }
    }

    #[func]
    pub fn accept_offer(&mut self) {
        self.synth.play(sound::Sfx::Cash);
        if let Some(g) = free_mut!(self) {
            g.accept_offer();
        }
        self.clear_offer_ghost(false);
        // An offer can lay ways; builds before it can't be taken back
        // around them.
        self.undo.clear();
    }

    #[func]
    pub fn decline_offer(&mut self) {
        if let Some(g) = free_mut!(self) {
            g.decline_offer();
        }
        self.clear_offer_ghost(true);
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
        let ms = self.map_size();
        let (x, z) = (p.x / size.x * ms[0], p.y / size.y * ms[1]);
        self.target = Vector3::new(x.clamp(0.0, ms[0]), 0.0, z.clamp(0.0, ms[1]));
    }

    #[func]
    pub fn issue_bond(&mut self) {
        let Some(g) = free_mut!(self) else { return };
        let msg = g.issue_bond();
        self.synth.play(sound::Sfx::Click);
        self.show_toast(&msg);
    }

    #[func]
    pub fn repay_bond(&mut self) {
        let Some(g) = free_mut!(self) else { return };
        let msg = g.repay_bond();
        self.synth.play(sound::Sfx::Click);
        self.show_toast(&msg);
    }

    #[func]
    pub fn services_down(&mut self) {
        self.services_by(-1);
    }

    #[func]
    pub fn services_up(&mut self) {
        self.services_by(1);
    }

    #[func]
    pub fn tax_down(&mut self) {
        self.tax_by(-1.0);
    }

    #[func]
    pub fn tax_up(&mut self) {
        self.tax_by(1.0);
    }

    #[func]
    pub fn res_tax_down(&mut self) {
        self.res_tax_by(-1.0);
    }

    #[func]
    pub fn res_tax_up(&mut self) {
        self.res_tax_by(1.0);
    }

    #[func]
    pub fn biz_tax_down(&mut self) {
        self.biz_tax_by(-1.0);
    }

    #[func]
    pub fn biz_tax_up(&mut self) {
        self.biz_tax_by(1.0);
    }

    #[func]
    pub fn cycle_dept(&mut self, index: i32) {
        let Some(d) = era_world::finance::Dept::ALL.get(index.max(0) as usize).copied() else { return };
        let Some(g) = free_mut!(self) else { return };
        let pct = g.cycle_dept_budget(d);
        let msg = if g.credit.receivership {
            "In receivership: creditors hold all departments at 50%".to_string()
        } else {
            format!("{} funding: {:.0}%", d.name(), pct * 100.0)
        };
        self.synth.play(sound::Sfx::Click);
        self.show_toast(&msg);
    }

    #[func]
    pub fn toggle_reports(&mut self) {
        let on = !self.reports_open();
        self.show_reports(on);
    }

    #[func]
    pub fn set_overlay(&mut self, index: i32) {
        self.free_overlay = Overlay::from_index(index);
        for (k, b) in self.overlay_buttons.iter_mut().enumerate() {
            b.set_pressed_no_signal(k as i32 == index);
        }
    }

    #[func]
    pub fn date(&self) -> GString {
        GString::from(self.free.as_ref().map(|g| era_world::finance::month_name(g.week)).unwrap_or_default().as_str())
    }
}

impl EraCity {
    /// Play `g`: forget what was drawn for the last town.
    pub(crate) fn start_with(&mut self, mut g: Game) {
        if g.town_id == 0 {
            g.town_id = saves_ui::fresh_town_id(g.map.seed ^ g.week as u64);
        }
        self.slot = None;
        self.saved_month = None;
        self.undo.clear();
        self.undo_mark = None;
        self.free_traffic = era_art::freetraffic::FreeTraffic::new(g.map.seed ^ 0x5eed);
        self.free_rise = Default::default();
        self.building_chunks.clear();
        self.ground_chunks.clear();
        self.free_trees.clear();
        self.trees_kept = Default::default();
        self.ui_era = ui_era(g.year());
        // A tick of the town before is let go (its thread ends on its own).
        self.ticking = None;
        // (Its roads indexed before anything asks after them.)
        g.net.index();
        self.free = Some(g);
        self.town_ver += 1;
        self.lots.clear();
        self.ways.clear();
        self.ways_drawn = None;
        self.street = Default::default();
        self.still = Default::default();
        self.fresh = None;
        self.fit_sea();
        // Over the valley, at once.
        self.target = self.home_target();
        self.cam_shown = None;
        self.free_drawn = None;
        self.free_ground = None;
        self.free_beyond = None;
        self.free_wear_key = None;
        self.free_flood_key = None;
        self.lots_for = None;
        self.free_overlay_key = None;
        self.free_pts.clear();
        self.free_last_month = None;
        self.report_key = None;
        self.minimap_key = None;
        self.era_card_t = None;
        self.burning_before = 0;
        self.offer_before = false;
        self.clear_offer_ghost(false);
        self.alarm_before = 0;
        self.acc = 0.0;
        self.autosave_t = 0.0;
        let k = self.ui_era;
        self.apply_theme(k);
    }

    fn services_by(&mut self, d: i32) {
        let Some(g) = free_mut!(self) else { return };
        let b = g.adjust_service_budget(d);
        let msg = if g.credit.receivership { "In receivership: the creditors hold the services' budget at half".to_string() } else { format!("Services' budget {:.0}%", b * 100.0) };
        self.synth.play(sound::Sfx::Click);
        self.show_toast(&msg);
    }

    fn tax_by(&mut self, d: f32) {
        let Some(g) = free_mut!(self) else { return };
        g.adjust_tax(d);
        let msg = if g.credit.receivership && d < 0.0 {
            "In receivership: the creditors won't let the tax be cut".to_string()
        } else if (g.res_tax() - g.biz_tax()).abs() < 0.1 {
            format!("Tax {:.0}%", g.res_tax())
        } else {
            format!("Tax Homes {:.0}% / Biz {:.0}%", g.res_tax(), g.biz_tax())
        };
        self.synth.play(sound::Sfx::Click);
        self.show_toast(&msg);
    }

    fn res_tax_by(&mut self, d: f32) {
        let Some(g) = free_mut!(self) else { return };
        let t = g.adjust_res_tax(d);
        let msg = if g.credit.receivership && d < 0.0 {
            "In receivership: the creditors won't let residential tax be cut".to_string()
        } else {
            format!("Homes tax {:.0}%", t)
        };
        self.synth.play(sound::Sfx::Click);
        self.show_toast(&msg);
    }

    fn biz_tax_by(&mut self, d: f32) {
        let Some(g) = free_mut!(self) else { return };
        let t = g.adjust_biz_tax(d);
        let msg = if g.credit.receivership && d < 0.0 {
            "In receivership: the creditors won't let business tax be cut".to_string()
        } else {
            format!("Business tax {:.0}%", t)
        };
        self.synth.play(sound::Sfx::Click);
        self.show_toast(&msg);
    }

    /// `--orbit`: circle the point slowly while time runs at 1x.
    fn tour_step(&mut self, dt: f32) {
        let Some(t) = self.tour.as_mut() else { return };
        *t += dt;
        let t = *t;
        if let Some((x, z, d)) = self.orbit {
            self.target = Vector3::new(x, self.target.y, z);
            self.yaw = 0.4 + 0.1 * t;
            self.pitch = 0.42 + 0.06 * (t * 0.2).sin();
            self.dist = d;
            if self.speed != 1 {
                self.set_speed(1);
            }
        }
    }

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
        self.hear_town();
        let weather = self.weather_now();
        let Some(g) = self.free.as_ref() else { return };
        let year = g.year();
        let pop = g.town.stats.pop as f32;
        let motor = year >= era_world::era::SHIFT_YEAR;
        let cars = if motor { era_world::era::car_share(g.year_f()).min(1.0) } else { 0.0 };
        let depot = g.services.iter().any(|s| s.kind.is_rail_station());
        let trains = if depot { if motor { 0.4 } else { 1.0 } } else { 0.0 };
        let fires = self.fresh.as_ref().map_or(0, |f| f.fires) as f32;
        let cam_xz = [self.target.x, self.target.z];
        let water_dist = g.map.water.edge_distance(cam_xz);
        let water = (1.0 - (water_dist - 1.5) / 7.5).clamp(0.0, 1.0);
        let mut crossing = 0.0f32;
        if let Some(tp) = self.free_traffic.train_at() {
            let train_xz = [tp[0], tp[2]];
            for (ni, node) in g.net.nodes.iter().enumerate() {
                let td = era_world::geom::dist(node.p, train_xz);
                let cd = era_world::geom::dist(node.p, cam_xz);
                if td >= 3.0 || cd >= 14.0 {
                    continue;
                }
                let ends = g.net.ends(ni);
                let has_road = ends.iter().any(|e| g.net.segs[e.seg].way.is_road());
                let has_rail = ends.iter().any(|e| g.net.segs[e.seg].way == era_world::net::Way::Rail);
                if has_road && has_rail {
                    crossing = crossing.max((1.0 - td / 3.0) * (1.0 - cd / 14.0));
                }
            }
        }
        let storm = (weather.rain * weather.cloud).clamp(0.0, 1.0);
        // What's going on near the camera. (All stands still, and quiet,
        // while the game's paused.)
        let still = self.speed == 0 && self.shot.is_none();
        let nearest = |it: &mut dyn Iterator<Item = [f32; 2]>| it.map(|p| self.near(p)).fold(sound::Near::default(), |a, b| if b.gain > a.gain { b } else { a });
        let site = nearest(&mut self.free_rise.sites.iter().copied().filter(|_| !still));
        let dock = nearest(&mut self.docks.at_work().filter(|_| !still));
        let mut calls = [sound::Near::default(); 3];
        for (p, c) in self.free_traffic.calls() {
            let k = c as usize;
            let n = self.near(p);
            if !still && n.gain > calls[k].gain {
                calls[k] = n;
            }
        }
        let at = self.free_traffic.train_at().map(|p| [p[0], p[2]]);
        let train = at.filter(|_| !still).map_or(sound::Near::default(), |p| self.near(p));
        // How fast it's going, from where it was. (One come in anew
        // hasn't moved.)
        let dt = self.clock - self.train_was.1;
        let mut train_pace = self.synth.amb.train_pace;
        if dt > 0.03 {
            let went = match (at, self.train_was.0) {
                (Some(a), Some(b)) => era_world::geom::dist(a, b) / dt,
                _ => 0.0,
            };
            train_pace = if went < 8.0 { went } else { train_pace };
            self.train_was = (at, self.clock);
        }
        self.synth.amb = sound::Ambience {
            town: (pop / 1500.0).min(1.0),
            cars,
            horses: if motor { (0.6 - cars).max(0.0) } else { (pop / 600.0).min(1.0) },
            fires,
            trains,
            height: ((self.dist - 8.0) / 50.0).clamp(0.0, 1.0),
            paused: still,
            night: self.lamps_on,
            winter: era_art::snow_cover(g.season() + self.season_frac()),
            hour: self.tod,
            year,
            rain: weather.rain,
            storm: if weather.rain > 0.55 { storm } else { 0.0 },
            water,
            crossing,
            train,
            train_pace,
            site,
            dock,
            calls,
        };
        let st = self.settings;
        self.synth.master = if st.sound_on { st.sound_volume } else { 0.0 };
        self.synth.amb_volume = st.amb_volume;
        self.synth.music.on = st.music_on && self.shot.is_none();
        self.synth.music.volume = st.music_volume;
        self.synth.music.year = year;
        self.synth.music.night = self.lamps_on;
        let econ = era_world::era::economy(g.year_f());
        self.synth.music.hard_times = ((1.0 - econ) / 0.35).clamp(0.0, 1.0);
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


    /// How something at `p` is heard from where the camera is.
    fn near(&self, p: [f32; 2]) -> sound::Near {
        let by = [p[0] - self.target.x, p[1] - self.target.z];
        let d = by[0].hypot(by[1]);
        let reach = 7.0 + 0.7 * self.dist;
        let up = (12.0 / (4.0 + self.dist)).min(1.0);
        let side = by[0] * self.yaw.cos() - by[1] * self.yaw.sin();
        sound::Near { gain: (1.0 - d / reach).max(0.0).powf(1.5) * up, pan: (side / (0.35 * self.dist + 3.0)).clamp(-0.9, 0.9) }
    }

    /// The games and the cranes, at the moments they're seen.
    fn hear_town(&mut self) {
        use era_art::play::Heard;
        use sound::Sfx;
        let games = std::mem::take(&mut self.play.heard).into_iter().map(|(p, h)| {
            (p, match h {
                Heard::Bat => Sfx::Bat,
                Heard::Mitt => Sfx::Mitt,
                Heard::Racket => Sfx::Racket,
                Heard::Kick => Sfx::Kick,
                Heard::Bounce => Sfx::Bounce,
                Heard::Splash => Sfx::Splash,
            })
        });
        let loads = std::mem::take(&mut self.docks.heard).into_iter().map(|(p, steel)| (p, if steel { Sfx::Container } else { Sfx::Crate }));
        let all: Vec<_> = games.chain(loads).map(|(p, sfx)| (sfx, self.near(p))).collect();
        for (sfx, from) in all {
            self.synth.emit(sfx, from);
        }
    }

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

    fn push_key_alt(&mut self, key: Key) {
        for pressed in [true, false] {
            let mut k = InputEventKey::new_gd();
            k.set_keycode(key);
            k.set_alt_pressed(true);
            k.set_pressed(pressed);
            self.push(k.upcast());
        }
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

    /// The newest police station's size and where it stands (the
    /// self-test's expanding).
    fn police_size(&self) -> Option<(u8, [f32; 2])> {
        let g = self.free.as_ref()?;
        g.services.iter().rev().find(|s| s.kind == era_world::services::Service::Police).map(|s| (s.size, s.centre()))
    }

    /// A drag with the mouse from a to b on the free world, by input events.
    fn free_drag(&mut self, a: [f32; 2], b: [f32; 2]) {
        let (sa, sb) = (self.free_screen(a), self.free_screen(b));
        let motion = |at: Vector2| {
            let mut m = InputEventMouseMotion::new_gd();
            m.set_position(at);
            m.set_global_position(at);
            m.upcast::<InputEvent>()
        };
        let button = |at: Vector2, pressed: bool| {
            let mut e = InputEventMouseButton::new_gd();
            e.set_button_index(MouseButton::LEFT);
            e.set_position(at);
            e.set_global_position(at);
            e.set_pressed(pressed);
            e.upcast::<InputEvent>()
        };
        self.push(motion(sa));
        self.push(button(sa, true));
        self.push(motion(sb));
        self.push(button(sb, false));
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
        let ticks = (g.net.segs.len(), g.week);
        self.target = Vector3::new(end[0] + 5.0, era_art::freeworld::surface_y(&g.map, end[0] + 5.0, end[1] - 0.5), end[1] - 0.5);
        (self.yaw, self.pitch, self.dist) = (0.3, 1.1, 26.0);
        let pt = |dx: f32, dz: f32| [end[0] + dx, end[1] + dz];
        // Buying land: from just inside the start square's east side, out.
        let (sq0, sq1) = g.map.start_square();
        let (from, to) = ([sq1[0] - 2.0, (sq0[1] + sq1[1]) / 2.0], [sq1[0] + 40.0, (sq0[1] + sq1[1]) / 2.0 + 30.0]);
        let land = (g.land.bought, g.land.rects.len());
        if (56..=57).contains(&f) {
            self.target = Vector3::new(sq1[0], 0.0, (sq0[1] + sq1[1]) / 2.0);
            (self.yaw, self.pitch, self.dist) = (0.3, 1.2, 140.0);
        }
        match f {
            // 5 opens Services (Police small), R cycles Medium -> Large -> Small
            3 => self.push_key(Key::KEY_5),
            4 => self.free_seen_sizes.push((self.free_service, self.free_size)),
            5 | 7 | 9 => self.push_key(Key::R),
            6 | 8 => self.free_seen_sizes.push((self.free_service, self.free_size)),
            10 => {
                self.free_seen_sizes.push((self.free_service, self.free_size));
                self.free_seen.push(seen);
            }
            // 1 opens Roads (defaults to Street)
            12 => self.push_key(Key::KEY_1),
            14 => self.free_click(pt(0.0, 0.0), false),
            16 => self.free_click(pt(10.0, 0.0), false),
            20 => self.free_seen.push(seen),
            22 => self.free_click(pt(13.0, -4.0), true),
            24 => self.free_click(pt(10.0, -9.0), false),
            28 => self.free_seen.push(seen),
            // 2 opens Zones (defaults to Homes)
            29 => self.push_key(Key::KEY_2),
            30 => self.free_click(pt(5.5, 1.0), false),
            32 => self.free_seen.push(seen),
            33 => self.free_click(pt(5.5, 1.0), true),
            35 => self.free_seen.push(seen),
            // 5 opens Services (Police)
            36 => self.push_key(Key::KEY_5),
            38 => self.free_click(pt(2.0, -1.3), false),
            40 => self.free_seen.push(seen),
            42 => self.push_key(Key::X),
            44 => self.free_click(pt(5.0, 0.0), false),
            46 => self.free_seen.push(seen),
            48 => self.push_key_mod(Key::Z, true),
            50 => self.free_seen.push(seen),
            52 => self.push_key_mod(Key::Z, true),
            54 => self.free_seen.push(seen),
            55 => self.push_key_alt(Key::T),
            56 => {
                if let Some(g) = free_mut!(self) {
                    g.money = g.money.max(1e6);
                }
                // 7 opens Land (defaults to Buy Land)
                self.push_key(Key::KEY_7);
            }
            57 => self.free_drag(from, to),
            // A city park dragged out over the zoned plots south of the first street.
            58 => {
                self.select_act(free_ui::FreeAct::Service(era_world::services::Service::Park));
                self.push_key(Key::R);
            }
            59 => self.free_drag(pt(2.0, 0.7), pt(9.0, 6.0)),
            // A police station expanded from its card (issue #10), and
            // Ctrl+Z taking it back.
            60 => {
                if let Some(g) = free_mut!(self) {
                    let _ = g.build_sized(era_world::services::Service::Police, 0, pt(2.0, -1.3));
                }
                if let Some(c) = self.free.as_ref().and_then(|g| g.services.iter().rev().find(|s| s.kind == era_world::services::Service::Police)).map(|s| s.centre()) {
                    self.open_inspect(c);
                }
            }
            61 => self.free_seen_expand.push(self.police_size()),
            62 => self.inspect_expand(),
            63 => self.free_seen_expand.push(self.police_size()),
            64 => self.push_key_mod(Key::Z, true),
            65 => {
                self.free_seen_expand.push(self.police_size());
                // (The card shut, so the clicks after reach the map.)
                self.close_inspect();
            }
            66 => {
                let s = &self.free_seen;
                let ok = [
                    ("a street from the road's end", s[1].0 == s[0].0 + 1 && s[1].1 < s[0].1),
                    ("a bent street on from it (over the railway: a level crossing)", s[2].0 == s[1].0 + 3 && s[2].1 < s[1].1),
                    ("zoned a plot (free)", s[3].2 == s[2].2 + 1 && s[3].1 == s[2].1),
                    ("shift-click zoned the rest of that side", s[4].2 > s[3].2 + 3),
                    ("a police station beside it (5)", s[5].3 == 1 && s[5].1 < s[4].1),
                    ("bulldozed the first, and its zoned plots went", s[6].0 == s[5].0 - 1 && s[6].1 > s[5].1 && s[6].2 < s[5].2),
                    ("Ctrl+Z took the bulldozing back (the street, its zoning, the salvage)", s[7].0 == s[5].0 && s[7].2 == s[5].2 && (s[7].1 - s[5].1).abs() < 0.5),
                    ("Ctrl+Z again took the police station back, refunded", s[8].3 == 0 && (s[8].1 - s[4].1).abs() < 0.5),
                    ("R stepped through the police station's sizes (0 -> 1 -> 2 -> 0)", {
                        let z = Some(era_world::services::Service::Police);
                        self.free_seen_sizes == [(z, 0), (z, 1), (z, 2), (z, 0)]
                    }),
                    ("Alt+T showed the traffic overlay", self.free_overlay == Overlay::Traffic),
                    ("dragging out land (7) bought it", land == (1, 2)),
                    ("dragging out a city park (Parks + R) laid it out", g.services.iter().any(|s| s.kind == era_world::services::Service::CityPark)),
                    ("the card's Expand made the police station a precinct house where it stood, and Ctrl+Z took it back", {
                        let e = &self.free_seen_expand;
                        e.len() == 3 && e[0].is_some_and(|(z, _)| z == 0) && e[1].is_some_and(|(z, at)| z == 1 && era_world::geom::dist(at, e[0].unwrap().1) < 1.5) && e[2] == e[0]
                    }),
                ];
                for (what, pass) in ok {
                    godot_print!("[free-selftest] {what}: {}", if pass { "ok" } else { "FAILED" });
                }
                godot_print!("[free-selftest] seen {:?}", self.free_seen);
                if !*THREADED_TICKS && !*TICK_PHASE {
                    self.base().get_tree().quit();
                }
            }
            // With --threaded-ticks (and --slow-ticks, so each tick is
            // still under way a while): streets built while a tick runs on
            // its own thread stay built as ticks land, and undo as before.
            // (--tick-phase: the same with ticks in the frame, to compare.)
            69 => {
                self.set_speed(3);
                self.free_seen_ticks.push(ticks);
            }
            71 => self.push_key(Key::KEY_1),
            73 | 81 if *THREADED_TICKS && self.ticking.is_none() => self.free_selftest = Some(f),
            73 => self.free_click(pt(0.0, -4.0), false),
            74 => self.free_click(pt(6.0, -4.0), false),
            79 | 89 | 209 | 219 => self.free_seen_ticks.push(ticks),
            81 => self.free_click(pt(0.0, -8.0), false),
            82 => self.free_click(pt(6.0, -8.0), false),
            // (Within UNDO_WEEKS of the build.)
            211 => self.push_key_mod(Key::Z, true),
            221 => {
                let s = &self.free_seen_ticks;
                let ok = [
                    ("a street built while a tick ran", s[1].0 > s[0].0),
                    ("another", s[2].0 > s[1].0),
                    ("both still there after more ticks", s[3].0 == s[2].0),
                    ("the clock kept going (2 ticks or more)", s[3].1 >= s[0].1 + 2),
                    // (It starts on the road in, splitting it; undo leaves
                    // the road split there, as it does without the thread.)
                    ("Ctrl+Z took the last street back", s[4].0 < s[3].0),
                ];
                for (what, pass) in ok {
                    godot_print!("[free-selftest] threaded ticks: {what}: {}", if pass { "ok" } else { "FAILED" });
                }
                godot_print!("[free-selftest] threaded ticks: seen {:?}", self.free_seen_ticks);
                self.base().get_tree().quit();
            }
            _ => {}
        }
    }

    fn build_environment(&mut self) {
        let mut sky_mat = ProceduralSkyMaterial::new_gd();
        sky_mat.set_sky_top_color(Color::from_rgb(0.38, 0.55, 0.80));
        sky_mat.set_sky_horizon_color(Color::from_rgb(0.78, 0.84, 0.90));
        // Below the horizon, past the land beyond the region, the haze.
        sky_mat.set_ground_bottom_color(Color::from_rgb(0.78, 0.84, 0.90));
        let mut sky = Sky::new_gd();
        sky.set_material(&sky_mat);
        let mut env = Environment::new_gd();
        env.set_background(BgMode::SKY);
        env.set_sky(&sky);
        env.set_ambient_source(AmbientSource::SKY);
        env.set_ambient_light_energy(0.45);
        env.set_tonemapper(ToneMapper::ACES);
        env.set_tonemap_exposure(0.96);
        env.set_adjustment_enabled(true);
        env.set_adjustment_contrast(1.02);
        env.set_adjustment_saturation(1.05);
        env.set_ssao_enabled(true);
        env.set_ssao_radius(0.45);
        env.set_ssao_intensity(2.0);
        env.set_ssao_power(1.5);
        env.set_ssao_detail(0.65);
        env.set_ssil_enabled(true);
        env.set_ssil_radius(2.5);
        env.set_ssil_intensity(0.65);
        env.set_ssr_enabled(true);
        env.set_ssr_max_steps(48);
        env.set_ssr_fade_in(0.15);
        env.set_ssr_fade_out(2.0);
        env.set_ssr_depth_tolerance(0.15);
        // Aerial perspective: distant hills and the sea's far edge fade into a
        // light sun-scattered haze.
        env.set_fog_enabled(true);
        env.set_fog_light_color(Color::from_rgb(0.74, 0.80, 0.88));
        env.set_fog_density(0.0014);
        env.set_fog_aerial_perspective(0.35);
        env.set_fog_sun_scatter(0.25);
        env.set_fog_sky_affect(0.0);
        // Lamps and lit windows bloom at night (only emission is that bright).
        env.set_glow_enabled(true);
        env.set_glow_intensity(0.85);
        env.set_glow_bloom(0.04);
        env.set_glow_hdr_bleed_threshold(1.05);
        env.set_glow_strength(1.05);
        let mut we = WorldEnvironment::new_alloc();
        we.set_environment(&env);
        self.base_mut().add_child(&we);
        self.env = Some(env);
        self.sky_mat = Some(sky_mat);

        let mut sun = DirectionalLight3D::new_alloc();
        sun.set_shadow(true);
        sun.set_shadow_mode(godot::classes::directional_light_3d::ShadowMode::PARALLEL_4_SPLITS);
        sun.set_blend_splits(true);
        sun.set_param(Param::ENERGY, 1.32);
        sun.set_color(Color::from_rgb(1.0, 0.94, 0.84));
        sun.set_param(Param::SHADOW_MAX_DISTANCE, 95.0);
        sun.set_param(Param::SHADOW_BIAS, 0.025);
        sun.set_param(Param::SHADOW_NORMAL_BIAS, 0.45);
        sun.set_param(Param::SHADOW_BLUR, 1.35);
        sun.set_rotation(Vector3::new(-0.62, 0.7, 0.0));
        self.base_mut().add_child(&sun);
        self.sun = Some(sun);
        self.apply_graphics_settings();

        self.build_weather();

        let mut cam = Camera3D::new_alloc();
        cam.set_fov(43.0);
        cam.set_far(400.0);
        self.base_mut().add_child(&cam);
        self.camera = Some(cam);
    }

    /// Rain and snow: particles falling through a box round the view,
    /// as many as the weather calls for (`weather_step`).
    fn build_weather(&mut self) {
        let make = |amount: i32, life: f64, size: Vector2, colour: Color, billboard: Option<godot::classes::base_material_3d::BillboardMode>| {
            let mut pm = ParticleProcessMaterial::new_gd();
            pm.set_emission_shape(godot::classes::particle_process_material::EmissionShape::BOX);
            pm.set_emission_box_extents(Vector3::new(8.0, 3.0, 8.0));
            let mut look = StandardMaterial3D::new_gd();
            look.set_shading_mode(godot::classes::base_material_3d::ShadingMode::UNSHADED);
            look.set_transparency(godot::classes::base_material_3d::Transparency::ALPHA);
            look.set_albedo(colour);
            look.set_cull_mode(godot::classes::base_material_3d::CullMode::DISABLED);
            // A streak (a quad turned to the view, upright), or a flake (a
            // small ball, round from any side).
            let mesh: Gd<godot::classes::PrimitiveMesh> = match billboard {
                Some(b) => {
                    look.set_billboard_mode(b);
                    let mut quad = QuadMesh::new_gd();
                    quad.set_size(size);
                    quad.upcast()
                }
                None => {
                    let mut ball = godot::classes::SphereMesh::new_gd();
                    ball.set_radius(size.x * 0.5);
                    ball.set_height(size.y);
                    ball.set_radial_segments(6);
                    ball.set_rings(3);
                    ball.upcast()
                }
            };
            let mut mesh = mesh;
            mesh.set_material(&look);
            let mut p = GpuParticles3D::new_alloc();
            p.set_amount(amount);
            p.set_lifetime(life);
            p.set_use_local_coordinates(false);
            p.set_visibility_aabb(Aabb::new(Vector3::new(-60.0, -60.0, -60.0), Vector3::new(120.0, 120.0, 120.0)));
            p.set_process_material(&pm);
            p.set_draw_pass_mesh(0, &mesh);
            p.set_emitting(false);
            (p, pm)
        };
        use godot::classes::base_material_3d::BillboardMode;
        use godot::classes::particle_process_material::Parameter;
        // Rain: fine translucent streaks falling fast, slanted by the wind.
        let (mut rain, mut pm) = make(16000, 0.72, Vector2::new(0.0014, 0.095), Color::from_rgba(0.76, 0.82, 0.92, 0.21), Some(BillboardMode::FIXED_Y));
        pm.set_direction(Vector3::new(0.16, -1.0, 0.05));
        pm.set_spread(2.5);
        pm.set_gravity(Vector3::new(0.0, -2.5, 0.0));
        pm.set_param_min(Parameter::INITIAL_LINEAR_VELOCITY, 5.0);
        pm.set_param_max(Parameter::INITIAL_LINEAR_VELOCITY, 6.2);
        rain.set_process_material(&pm);
        // Snow: flakes drifting down and about.
        let (mut snow, mut sm) = make(8000, 7.0, Vector2::new(0.011, 0.011), Color::from_rgba(0.97, 0.98, 1.0, 0.92), None);
        sm.set_direction(Vector3::new(0.1, -1.0, 0.0));
        sm.set_spread(12.0);
        sm.set_gravity(Vector3::new(0.0, -0.05, 0.0));
        sm.set_param_min(Parameter::INITIAL_LINEAR_VELOCITY, 0.35);
        sm.set_param_max(Parameter::INITIAL_LINEAR_VELOCITY, 0.5);
        sm.set_turbulence_enabled(true);
        sm.set_turbulence_noise_strength(1.2);
        sm.set_turbulence_noise_scale(1.5);
        sm.set_param_min(Parameter::TURB_VEL_INFLUENCE, 0.04);
        sm.set_param_max(Parameter::TURB_VEL_INFLUENCE, 0.09);
        snow.set_process_material(&sm);
        self.base_mut().add_child(&rain);
        self.base_mut().add_child(&snow);
        self.rain_fx = Some((rain, pm));
        self.snow_fx = Some((snow, sm));
    }

    /// The weather now: as forced, fair if it's turned off, else the
    /// season's spells (`era_art::weather`).
    fn weather_now(&self) -> era_art::Weather {
        if let Some(w) = self.weather_force {
            return w;
        }
        if !self.settings.weather || self.free.is_none() {
            return era_art::Weather::default();
        }
        let month = self.free.as_ref().map(|g| g.season()).unwrap_or(6.0) + self.season_frac();
        era_art::weather(month, self.clock + self.weather_seed)
    }

    /// Rain and snow fall round the view, as hard as the weather has it;
    /// the streets get wet in the rain and dry after.
    fn weather_step(&mut self, w: era_art::Weather, dt: f32) {
        if self.weather_force.is_none() {
            let k = if w.rain > 0.15 { 0.12 } else { -0.018 };
            self.wet = (self.wet + k * dt).clamp(0.0, 1.0);
        }
        if let Some(m) = self.material.as_mut() {
            m.set_shader_parameter("wet", &self.wet.to_variant());
        }
        if let Some(wm) = self.water_mat.as_mut() {
            wm.set_shader_parameter("wet", &self.wet.to_variant());
        }
        // A box round the view, as wide as it shows and standing from the
        // ground to well above it; flakes and drops larger when far off,
        // so they still show.
        let (t, d) = (self.target, self.dist);
        let r = (d * 1.1).clamp(2.5, 40.0);
        // Up to a little under the camera, so none falls past the lens.
        let h = (d * self.pitch.sin() * 0.8).clamp(0.3, 30.0);
        let scale = (d / 4.0).clamp(0.6, 5.0);
        for (fx, amount) in [(self.rain_fx.as_mut(), w.rain), (self.snow_fx.as_mut(), w.snow)] {
            let Some((p, pm)) = fx else { continue };
            let on = amount > 0.02;
            if p.is_emitting() != on {
                p.set_emitting(on);
            }
            if on {
                p.set_amount_ratio(amount.clamp(0.0, 1.0));
                p.set_position(Vector3::new(t.x, t.y + h * 0.5, t.z));
                pm.set_emission_box_extents(Vector3::new(r, h * 0.5, r));
                pm.set_param_min(godot::classes::particle_process_material::Parameter::SCALE, scale);
                pm.set_param_max(godot::classes::particle_process_material::Parameter::SCALE, scale);
            }
        }
    }

    fn build_scene_nodes(&mut self) {
        let mat = surface_material();
        self.material = Some(mat.clone());
        let mut terrain = MeshInstance3D::new_alloc();
        terrain.set_material_override(&mat);
        self.base_mut().add_child(&terrain);
        self.terrain_node = Some(terrain);
        let ground_root = self.ground_chunks.make_root();
        self.base_mut().add_child(&ground_root);
        let lots_root = self.lots.make_root("FreePlots");
        self.base_mut().add_child(&lots_root);
        let ways_root = self.ways.make_root("FreeWays");
        self.base_mut().add_child(&ways_root);
        let tree_root = self.free_trees.make_root();
        self.base_mut().add_child(&tree_root);
        // Animated sea: one plane just above the baked water. Land sits higher
        // and hides it, so it only shows over the sea and the harbour.
        let mut shader = godot::classes::Shader::new_gd();
        shader.set_code(WATER_SHADER);
        let mut wmat = godot::classes::ShaderMaterial::new_gd();
        wmat.set_shader(&shader);
        let mut water = MeshInstance3D::new_alloc();
        water.set_material_override(&wmat);
        self.water_mat = Some(wmat);
        water.set_cast_shadows_setting(godot::classes::geometry_instance_3d::ShadowCastingSetting::OFF);
        self.base_mut().add_child(&water);
        self.sea_plane = Some(water);
        self.fit_sea();
        let mut around = MeshInstance3D::new_alloc();
        around.set_name("Around");
        around.set_material_override(&mat);
        self.base_mut().add_child(&around);

        // Lazily create MultiMeshes on demand instead of eagerly building all
        // 1,850+ static building models at startup. Pre-seed only Smoke/Flame
        // (for their special shaders) and nature scatter used by `free_trees`.
        let mut preload = vec![Model::Smoke, Model::Flame];
        preload.extend((0..era_art::models::TREE_VARIANTS).map(Model::TreeFar));
        preload.extend((0..era_art::models::TREE_VARIANTS).map(Model::TreeSpeck));
        preload.extend((0..3).map(Model::Boulder));
        preload.extend((0..2).map(Model::Reeds));
        preload.extend((0..era_art::models::PROPS).map(Model::Prop));
        for model in preload {
            self.ensure_multi(model);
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
        let mut ghost_mat = StandardMaterial3D::new_gd();
        ghost_mat.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        ghost_mat.set_transparency(Transparency::ALPHA);
        ghost_mat.set_depth_draw_mode(godot::classes::base_material_3d::DepthDrawMode::ALWAYS);
        ghost_mat.set_albedo(rgba(0.55, 0.88, 1.0, 0.68));
        ghost_mat.set_feature(godot::classes::base_material_3d::Feature::EMISSION, true);
        ghost_mat.set_emission(rgba(0.18, 0.60, 0.88, 1.0));
        ghost_mat.set_emission_energy_multiplier(0.55);
        ghost_mat.set_render_priority(14);
        let ghost_root = Node3D::new_alloc();
        self.base_mut().add_child(&ghost_root);
        let chunk_root = self.building_chunks.make_root();
        self.base_mut().add_child(&chunk_root);
        self.offer_ghost_root = Some(ghost_root);
        self.offer_ghost_mat = Some(ghost_mat);
        self.material = Some(mat);
    }

    fn build_ui(&mut self) {
        let mut layer = CanvasLayer::new_alloc();
        let mut root = Control::new_alloc();
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);

        // Top bar: speed controls, date & era, clickable treasury, town
        // metrics, and quick action buttons.
        let mut top = PanelContainer::new_alloc();
        top.set_anchors_preset(LayoutPreset::TOP_WIDE);
        let mut top_row = HBoxContainer::new_alloc();
        top_row.add_theme_constant_override("separation", 8);

        // Speed buttons right beside the date & clock.
        let mut speed_row = HBoxContainer::new_alloc();
        speed_row.add_theme_constant_override("separation", 2);
        speed_row.set_v_size_flags(godot::classes::control::SizeFlags::SHRINK_CENTER);
        let sg = ButtonGroup::new_gd();
        for (t, tip) in [("||", "Pause / Resume (Space)"), ("1x", "Normal speed ([)"), ("3x", "Fast speed (])")] {
            let mut b = toggle(t, Some(&sg));
            b.add_theme_font_size_override("font_size", 13);
            b.set_custom_minimum_size(Vector2::new(30.0, 26.0));
            b.set_tooltip_text(tip);
            speed_row.add_child(&b);
            self.free_speed_buttons.push(b);
        }
        top_row.add_child(&speed_row);

        let mut top_date = label("", 15);
        top_date.set_vertical_alignment(godot::global::VerticalAlignment::CENTER);
        top_row.add_child(&top_date);
        self.top_date = Some(top_date);

        top_row.add_child(&godot::classes::VSeparator::new_alloc());

        let mut money_btn = Button::new_alloc();
        money_btn.set_flat(true);
        money_btn.add_theme_font_size_override("font_size", 15);
        money_btn.set_focus_mode(godot::classes::control::FocusMode::NONE);
        money_btn.set_tooltip_text("Treasury, cashflow & tax rate — click to open Budget (B)");
        money_btn.connect("pressed", &Callable::from_object_method(&self.to_gd(), "toggle_budget"));
        top_row.add_child(&money_btn);
        self.top_money_btn = Some(money_btn);

        top_row.add_child(&godot::classes::VSeparator::new_alloc());

        let mut hud = label("", 15);
        hud.set_vertical_alignment(godot::global::VerticalAlignment::CENTER);
        hud.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
        top_row.add_child(&hud);

        let mut top_buttons = HBoxContainer::new_alloc();
        top_buttons.add_theme_constant_override("separation", 3);
        top_buttons.set_v_size_flags(godot::classes::control::SizeFlags::SHRINK_CENTER);
        for (text, method, tip) in [
            ("Undo", "undo_last", "Undo the last build (Ctrl+Z)"),
            ("Budget", "toggle_budget", "Budget, taxes, bonds & departments (B)"),
            ("Reports", "toggle_reports", "Town reports & history (F1)"),
            ("Save", "save_game", "Quick save (F5) · F9 opens all saves"),
            ("?", "toggle_help", "Controls & hotkeys (F2)"),
            ("Menu", "open_pause_menu", "Main menu, saves & settings (Esc)"),
        ] {
            let mut b = Button::new_alloc();
            b.set_text(text);
            b.set_tooltip_text(tip);
            b.add_theme_font_size_override("font_size", 13);
            b.set_focus_mode(godot::classes::control::FocusMode::NONE);
            b.connect("pressed", &Callable::from_object_method(&self.to_gd(), method));
            if method == "undo_last" {
                b.set_disabled(true);
                self.undo_button = Some(b.clone());
            }
            top_buttons.add_child(&b);
        }
        top_row.add_child(&top_buttons);
        top.add_child(&top_row);
        root.add_child(&top);
        self.top_bar = Some(top);
        self.top_buttons = Some(top_buttons);

        // The alerts, down the right under the top bar: only what wants
        // seeing to, each a button that goes to it (`update_alerts`).
        let mut side = PanelContainer::new_alloc();
        side.set_anchors_preset(LayoutPreset::TOP_RIGHT);
        side.set_h_grow_direction(GrowDirection::BEGIN);
        side.set_offset(godot::builtin::Side::LEFT, -346.0);
        side.set_offset(godot::builtin::Side::RIGHT, -6.0);
        side.set_offset(godot::builtin::Side::TOP, 50.0);
        let mut alerts = VBoxContainer::new_alloc();
        alerts.add_theme_constant_override("separation", 4);
        alerts.set_custom_minimum_size(Vector2::new(320.0, 0.0));
        side.add_child(&alerts);
        side.set_visible(false);
        root.add_child(&side);
        self.alerts = Some(alerts);
        self.side = Some(side);

        // The budget window, where the alerts stand, from the top bar's
        // Budget button: the books and the levers to mend them.
        let mut bwin = PanelContainer::new_alloc();
        bwin.set_anchors_preset(LayoutPreset::TOP_RIGHT);
        bwin.set_h_grow_direction(GrowDirection::BEGIN);
        bwin.set_offset(godot::builtin::Side::LEFT, -346.0);
        bwin.set_offset(godot::builtin::Side::RIGHT, -6.0);
        bwin.set_offset(godot::builtin::Side::TOP, 50.0);
        let mut col = VBoxContainer::new_alloc();
        let mut head = HBoxContainer::new_alloc();
        head.add_child(&label("Budget", 17));
        let mut spacer = Control::new_alloc();
        spacer.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
        head.add_child(&spacer);
        let mut close = Button::new_alloc();
        close.set_text("Close");
        close.add_theme_font_size_override("font_size", 13);
        close.set_focus_mode(godot::classes::control::FocusMode::NONE);
        close.connect("pressed", &Callable::from_object_method(&self.to_gd(), "toggle_budget"));
        head.add_child(&close);
        col.add_child(&head);
        // The town's books and the levers to mend them.
        let mut budget_box = VBoxContainer::new_alloc();
        let mut budget = label("", 13);
        budget.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
        budget.set_custom_minimum_size(Vector2::new(320.0, 0.0));
        budget_box.add_child(&budget);
        self.budget_label = Some(budget);
        let mut levers = HBoxContainer::new_alloc();
        for (text, method, tip) in [
            ("Bonds F10", "issue_bond", "Sell municipal bonds (10-year term, rate based on credit rating)"),
            ("Repay F11", "repay_bond", "Pay off the costliest bond or pay down $1,000 principal"),
            ("Svc − F3", "services_down", "Cut all department budgets"),
            ("+ F4", "services_up", "Restore all department budgets"),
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
        let mut tax_row = HBoxContainer::new_alloc();
        for (text, method, tip) in [
            ("Homes −", "res_tax_down", "Lower residential property tax rate"),
            ("+", "res_tax_up", "Raise residential property tax rate"),
            ("Biz −", "biz_tax_down", "Lower commercial & industrial tax rate"),
            ("+", "biz_tax_up", "Raise commercial & industrial tax rate"),
        ] {
            let mut b = Button::new_alloc();
            b.set_text(text);
            b.set_tooltip_text(&format!("{tip} (F6 and F7 lower and raise both)"));
            b.add_theme_font_size_override("font_size", 13);
            b.set_focus_mode(godot::classes::control::FocusMode::NONE);
            b.connect("pressed", &Callable::from_object_method(&self.to_gd(), method));
            tax_row.add_child(&b);
        }
        budget_box.add_child(&tax_row);
        let mut dept_grid = GridContainer::new_alloc();
        dept_grid.set_columns(2);
        for (idx, d) in era_world::finance::Dept::ALL.into_iter().enumerate() {
            let mut b = Button::new_alloc();
            b.set_text(&format!("{}: 100%", d.name()));
            b.set_tooltip_text(&format!("Cycle {} budget (100% -> 75% -> 50%)", d.name()));
            b.add_theme_font_size_override("font_size", 12);
            b.set_focus_mode(godot::classes::control::FocusMode::NONE);
            b.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
            let call = Callable::from_object_method(&self.to_gd(), "cycle_dept").bind(&[Variant::from(idx as i32)]);
            b.connect("pressed", &call);
            dept_grid.add_child(&b);
            self.dept_buttons.push(b);
        }
        budget_box.add_child(&dept_grid);
        col.add_child(&budget_box);
        bwin.add_child(&col);
        bwin.set_visible(false);
        root.add_child(&bwin);
        self.budget_win = Some(bwin);

        // The overlays, over the minimap: a button for each group, which
        // opens that group's overlays above it, and the legend of the one
        // shown. O and Alt+letter still step through and pick them.
        let mut opane = PanelContainer::new_alloc();
        opane.set_anchors_preset(LayoutPreset::BOTTOM_LEFT);
        opane.set_v_grow_direction(GrowDirection::BEGIN);
        opane.set_offset(godot::builtin::Side::LEFT, 6.0);
        let mut ocol = VBoxContainer::new_alloc();
        ocol.add_theme_constant_override("separation", 3);
        let mut legend = label("", 12);
        legend.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
        legend.set_custom_minimum_size(Vector2::new(MINIMAP_PX as f32, 0.0));
        legend.set_visible(false);
        ocol.add_child(&legend);
        let mut ov_group = ButtonGroup::new_gd();
        ov_group.set_allow_unpress(true);
        for &(_, key, name) in Overlay::LIST.iter() {
            let mut b = toggle(name, Some(&ov_group));
            b.add_theme_font_size_override("font_size", 13);
            if key != ' ' {
                b.set_tooltip_text(&format!("{name} (Alt+{key})"));
            }
            b.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
            self.overlay_buttons.push(b);
        }
        let mut groups_row = HBoxContainer::new_alloc();
        groups_row.add_theme_constant_override("separation", 2);
        let mut group_group = ButtonGroup::new_gd();
        group_group.set_allow_unpress(true);
        let mut grids = Vec::new();
        for (title, names) in panels::OVERLAY_GROUPS {
            let mut grid = GridContainer::new_alloc();
            grid.set_columns(2);
            grid.set_visible(false);
            for n in names.iter() {
                if let Some(k) = Overlay::LIST.iter().position(|o| o.2 == *n) {
                    grid.add_child(&self.overlay_buttons[k]);
                }
            }
            ocol.add_child(&grid);
            let mut b = toggle(title, Some(&group_group));
            b.add_theme_font_size_override("font_size", 12);
            b.set_tooltip_text(&format!("{title} overlays (O steps through them all)"));
            groups_row.add_child(&b);
            grids.push((b, grid));
        }
        let mut ov_off = Button::new_alloc();
        ov_off.set_text("Off");
        ov_off.add_theme_font_size_override("font_size", 12);
        ov_off.set_tooltip_text("Turn off the active overlay");
        ov_off.set_focus_mode(godot::classes::control::FocusMode::NONE);
        ov_off.set_visible(false);
        ov_off.connect("pressed", &Callable::from_object_method(&self.to_gd(), "clear_overlay"));
        groups_row.add_child(&ov_off);
        self.overlay_off_btn = Some(ov_off);
        ocol.add_child(&groups_row);
        opane.add_child(&ocol);
        root.add_child(&opane);
        self.overlay_groups = grids;
        self.overlay_legend = Some(legend);
        self.overlay_pane = Some(opane);

        // The news as it comes, top left under the top bar.
        let mut news = VBoxContainer::new_alloc();
        news.set_anchors_preset(LayoutPreset::TOP_LEFT);
        news.set_offset(godot::builtin::Side::LEFT, 8.0);
        news.set_offset(godot::builtin::Side::TOP, 50.0);
        news.add_theme_constant_override("separation", 4);
        news.set_mouse_filter(MouseFilter::IGNORE);
        root.add_child(&news);
        self.news_box = Some(news);

        // Bottom dock & submenu drawer sit below tooltips, toasts, and modal dialogs.
        self.build_free_ui(&mut root);
        self.build_inspect_ui(&mut root);

        // The cursor's preview
        let mut tip_panel = PanelContainer::new_alloc();
        tip_panel.set_mouse_filter(MouseFilter::IGNORE);
        let tip = label("", 14);
        tip_panel.add_child(&tip);
        tip_panel.set_visible(false);
        root.add_child(&tip_panel);
        self.tip_panel = Some(tip_panel);
        self.tip = Some(tip);

        // Toast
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
        for (text, method, w) in [("Show me  (G)", "show_offer_site", 136.0), ("Accept  (Enter)", "accept_offer", 172.0), ("Decline  (Backspace)", "decline_offer", 196.0)] {
            let mut b = Button::new_alloc();
            b.set_text(text);
            b.set_focus_mode(godot::classes::control::FocusMode::NONE);
            b.set_custom_minimum_size(Vector2::new(w, 34.0));
            b.connect("pressed", &Callable::from_object_method(&self.to_gd(), method));
            if method == "show_offer_site" {
                self.offer_show_btn = Some(b.clone());
            }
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
        self.build_menu_ui(&mut root);
        self.build_tutorial_ui(&mut root);
        self.build_saves_ui(&mut root);
        root.set_theme(&era_theme(0));
        layer.add_child(&root);
        self.ui_root = Some(root.clone());
        self.base_mut().add_child(&layer);
        self.hud = Some(hud);
        self.toast = Some(toast);
    }

    // ------------------------------------------------------------ input

    /// Redraw the minimap: the town when it changes, the view outline always.
    fn update_minimap(&mut self) {
        let Some(g) = self.free.as_ref() else { return };
        let key = (g.week, g.plots.len() + 1000 * g.net.segs.len() + 100_000 * g.land.bought as usize + 7 * g.services.len());
        if self.minimap_key != Some(key) || self.minimap_base.is_empty() {
            self.minimap_key = Some(key);
            let ver = self.town_ver;
            self.minimap_base = self.fresh.as_mut().filter(|f| f.ver == ver).and_then(|f| f.minimap.take()).unwrap_or_else(|| minimap_pixels(g));
        }
        let mut px = self.minimap_base.clone();
        let s = MINIMAP_PX as f32 / self.map_size()[0];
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
    }

    /// The era title card: the screen dims, the card comes up with the
    /// era's name, the UI changes skin behind it, and it all fades away.
    fn era_card_step(&mut self, dt: f32) {
        const IN: f32 = 0.7;
        const HOLD: f32 = 2.6;
        const OUT: f32 = 1.0;
        let Some(t) = self.era_card_t else { return };
        let t = t + dt;
        let year = self.free.as_ref().map(|g| g.year()).unwrap_or(1885);
        let era = ui_era(year);
        if t >= IN && self.ui_era != era {
            self.apply_theme(era);
            let p = palette(era);
            let texts = [year.to_string(), p.card.0.to_string(), p.card.1.to_string()];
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

    fn set_speed(&mut self, s: u32) {
        if s > 0 {
            self.last_speed = s;
        }
        self.speed = s;
    }

    /// Short right-click (not an orbit drag): cancel current build stroke or
    /// put down the active tool and return to neutral Inspect mode.
    fn right_click_cancel(&mut self) {
        if !self.free_pts.is_empty() || self.free_land_from.is_some() || self.free_park_from.is_some() {
            self.free_pts.clear();
            self.free_land_from = None;
            self.free_park_from = None;
        } else if self.free_act_now() != free_ui::FreeAct::Info || self.free_open_cat.is_some() {
            self.select_inspect();
        } else if self.free_inspect.is_some() {
            self.free_inspect = None;
        }
    }

    fn key(&mut self, key: Key) {
        // The start-over box takes Enter and Esc, and holds every other key.
        if self.confirm_open() {
            if key == Key::ENTER || key == Key::KP_ENTER {
                self.confirm_yes();
            } else if key == Key::ESCAPE {
                self.confirm_no();
            }
            return;
        }
        // The Saves window: F9 or Esc closes it; it holds the other keys.
        if self.saves_open() {
            if key == Key::ESCAPE || key == Key::F9 {
                self.close_saves();
            }
            return;
        }
        // The game over card: Enter a new valley, F9 the saves, Esc a
        // look around; it holds the other keys.
        if self.game_over_open() {
            match key {
                Key::ENTER | Key::KP_ENTER => self.gameover_new(),
                Key::F9 => self.gameover_load(),
                Key::ESCAPE => self.gameover_close(),
                _ => {}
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
        // The New Town setup modal: Esc returns to the main menu.
        if self.newtown_open() {
            if key == Key::ESCAPE {
                self.newtown_back();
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
        match key {
            Key::SPACE => {
                let resume = self.last_speed.max(1);
                self.set_speed(if self.speed == 0 { resume } else { 0 });
            }
            Key::BRACKETLEFT => self.set_speed(1),
            Key::BRACKETRIGHT => self.set_speed(3),
            Key::MINUS | Key::KP_SUBTRACT => {
                let next = match self.speed {
                    3 => 1,
                    _ => 0,
                };
                self.set_speed(next);
            }
            Key::EQUAL | Key::KP_ADD => {
                let next = match self.speed {
                    0 => 1,
                    _ => 3,
                };
                self.set_speed(next);
            }
            Key::B => self.toggle_budget(),
            Key::TAB => {
                self.alerts_hidden = !self.alerts_hidden;
                self.alerts_key = None;
            }
            Key::H => {
                if let Some(r) = self.ui_root.as_mut() {
                    let v = r.is_visible();
                    r.set_visible(!v);
                }
            }
            Key::F1 => self.toggle_reports(),
            Key::F8 => self.toggle_sound(),
            Key::F12 => self.take_photo(),
            Key::ESCAPE => {
                // Step back cleanly: open panels -> active drag -> inspect card -> active tool/drawer -> main menu.
                if self.reports_open() {
                    self.show_reports(false);
                } else if self.budget_open() {
                    self.toggle_budget();
                } else if !self.free_pts.is_empty() || self.free_land_from.is_some() || self.free_park_from.is_some() {
                    self.free_pts.clear();
                    self.free_land_from = None;
                    self.free_park_from = None;
                } else if self.free_inspect.is_some() {
                    self.free_inspect = None;
                } else if self.free_act_now() != free_ui::FreeAct::Info || self.free_open_cat.is_some() {
                    self.select_inspect();
                } else {
                    self.show_menu(true);
                }
            }
            Key::HOME => (self.target, self.yaw, self.pitch, self.dist) = (self.home_target(), 0.6, 0.85, 40.0),
            Key::ENTER if self.free.as_ref().is_some_and(|g| g.credit.collapsed.is_some()) => {
                let seed = self.free.as_ref().map(|g| g.map.seed as i64 + 1).unwrap_or(1);
                self.new_game(seed);
            }
            _ => {}
        }
    }

    /// Follow button presses made with the mouse.
    fn poll_ui(&mut self) {
        self.poll_free_ui();
        self.poll_undo_button();
        // Each overlay group's button shows its overlays above it.
        for (head, grid) in self.overlay_groups.iter_mut() {
            let open = head.is_pressed();
            if grid.is_visible() != open {
                grid.set_visible(open);
            }
        }
        let ov_now = self.overlay_buttons.iter().position(|b| b.is_pressed()).map(|p| p as i32).unwrap_or(-1);
        let shown = Overlay::LIST.iter().position(|o| o.0 == self.free_overlay).map(|p| p as i32).unwrap_or(-1);
        if ov_now != shown {
            // A click on the panel, or O: whichever changed last wins.
            if Overlay::from_index(ov_now) != self.free_overlay && self.overlay_buttons.iter().any(|b| b.is_hovered()) {
                self.free_overlay = Overlay::from_index(ov_now);
            } else {
                for (k, b) in self.overlay_buttons.iter_mut().enumerate() {
                    b.set_pressed_no_signal(k as i32 == shown);
                }
            }
        }
    }


    fn camera_keys(&mut self, dt: f32) {
        let modal = self.menu_open() || self.newtown_open() || self.help_open() || self.confirm_open() || self.saves_open() || self.game_over_open() || self.reports_open();
        let typing = self.base().get_viewport().and_then(|v| v.gui_get_focus_owner()).is_some_and(|c| c.try_cast::<godot::classes::LineEdit>().is_ok());
        let input = godot::classes::Input::singleton();
        let (s, c) = self.yaw.sin_cos();
        let fwd = Vector3::new(-s, 0.0, -c);
        let right = Vector3::new(c, 0.0, -s);
        let sp = self.dist * 0.9 * dt;
        let mods = input.is_key_pressed(Key::CTRL) || input.is_key_pressed(Key::ALT);
        if !modal && !typing && !mods {
            let boost = if input.is_key_pressed(Key::SHIFT) { 2.2 } else { 1.0 };
            let pan = sp * boost;
            if input.is_key_pressed(Key::W) || input.is_key_pressed(Key::UP) {
                self.target += fwd * pan;
            }
            if input.is_key_pressed(Key::S) || input.is_key_pressed(Key::DOWN) {
                self.target -= fwd * pan;
            }
            if input.is_key_pressed(Key::A) || input.is_key_pressed(Key::LEFT) {
                self.target -= right * pan;
            }
            if input.is_key_pressed(Key::D) || input.is_key_pressed(Key::RIGHT) {
                self.target += right * pan;
            }
            if input.is_key_pressed(Key::Q) || input.is_key_pressed(Key::COMMA) {
                self.yaw += 1.6 * dt;
            }
            if input.is_key_pressed(Key::E) || input.is_key_pressed(Key::PERIOD) {
                self.yaw -= 1.6 * dt;
            }
            if input.is_key_pressed(Key::PAGEUP) {
                self.dist = (self.dist * (1.0 - 1.4 * dt)).max(4.0);
            }
            if input.is_key_pressed(Key::PAGEDOWN) {
                self.dist = (self.dist * (1.0 + 1.4 * dt)).min(self.max_dist());
            }
        }
        // Edge scrolling: the map moves when the mouse is near the window's
        // edge (once the mouse has moved, and while the window has focus).
        if !modal && let Some(vp) = self.base().get_viewport() {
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
        let ms = self.map_size();
        self.target.x = self.target.x.clamp(0.0, ms[0]);
        self.target.z = self.target.z.clamp(0.0, ms[1]);
    }

    /// Move the camera towards where the controls put it: zoom, pan and
    /// turn ease in over about a tenth of a second instead of jumping.
    /// Scripted views (tours, shots, the selftest) snap.
    fn place_camera(&mut self, dt: f32) {
        let goal = (self.target, self.yaw, self.pitch, self.dist);
        let snap = self.tour.is_some() || self.shot.is_some() || self.free_selftest.is_some();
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
        // Out to the horizon round a region (the land beyond its edges).
        let ms = self.map_size();
        let far = 400.0f32.max(2.6 * dist).max(self.beyond_past() + ms[0].max(ms[1]));
        if let Some(cam) = self.camera.as_mut() {
            cam.look_at_from_position(target + off, target);
            cam.set_far(far);
        }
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
        self.free_hover = if over_ui || !hud { None } else { self.pick_free(m) };
        if self.hover_force.is_some() {
            self.free_hover = self.hover_force;
        }
    }

    // ------------------------------------------------------------ sim

    /// How far through the calendar month play is (0..1), for the seasons.
    /// How far through this week the clock is, as a share of a week (the
    /// seasons ease from one week to the next).
    fn season_frac(&self) -> f32 {
        (self.acc / 3.0).clamp(0.0, 0.999) * 12.0 / era_world::calendar::WEEKS as f32
    }

    /// Time passes: a tick every 4.5 s at 1x (1.5 s at 3x), worked out on
    /// its own thread while the town is drawn as it was. A new era brings
    /// its card, an offer or a money warning pauses, a fire rings the bell
    /// (`after_tick`, when it lands).
    fn step(&mut self, dt: f32) {
        // A tick done on its own thread: its town takes over.
        if self.ticking.as_ref().is_some_and(|t| t.job.is_finished()) {
            self.land_tick();
        }
        let Some(g) = self.free.as_ref() else { return };
        if self.speed == 0 || g.credit.collapsed.is_some() {
            return;
        }
        self.acc += dt * match self.speed {
            1 => 2.0 / 3.0,
            3 => 2.0,
            s => 2.0 * s as f32,
        };
        if self.acc < 3.0 {
            return;
        }
        // The last tick still under way (a big city, fast): the clock
        // waits for it.
        if self.ticking.is_some() {
            self.acc = 3.0;
            return;
        }
        self.acc -= 3.0;
        let g = self.free.as_ref().unwrap();
        let (era_before, milestones_before) = (ui_era(g.year()), g.history.milestones.len());
        // Scripted runs (screenshots, the selftest, the tutorial run) tick
        // in step, as they always did, unless asked to test the thread.
        if self.scripted && !*THREADED_TICKS {
            let drag = self.drag_break();
            let stats = free_mut!(self).unwrap().week_tick();
            self.drag_resume(drag);
            self.after_tick(stats, era_before, milestones_before);
            return;
        }
        let mut g = g.clone();
        let (all, ground, shown) = (self.bare_lots(), self.free_ground.unwrap_or(0), self.lots.keys());
        let (trees, cleared) = (std::sync::Arc::clone(&self.trees_kept), self.free_trees_zoned);
        let job = std::thread::spawn(move || {
            // (Leaving cores free to draw with; and what's drawn from the
            // town it leaves is worked out here too.)
            let (stats, fresh) = era_world::par::quietly(|| {
                let stats = g.week_tick();
                g.net.index();
                let mut fresh = fresh::Fresh::ahead(&g, all, ground, &shown);
                if fresh.cleared != cleared {
                    fresh.trees = Some(fresh::trees(&trees, &g));
                }
                (stats, fresh)
            });
            if *SLOW_TICKS {
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
            (g, stats, fresh)
        });
        self.ticking = Some(Ticking { job, era_before, milestones_before });
    }

    /// Whether bare lots are outlined: while zoning, or painting a
    /// historic district.
    fn bare_lots(&self) -> bool {
        self.free_zone.is_some() || self.free_service == Some(era_world::services::Service::HistoricDistrict)
    }

    /// The tick under way, if there is one, done (waiting for it if it
    /// isn't): its town takes over. Nothing changed the town meanwhile
    /// (`free_mut!` lands it first), so none of the player's work is lost.
    pub(crate) fn land_tick(&mut self) {
        let Some(t) = self.ticking.take() else { return };
        let (g, stats, fresh) = match t.job.join() {
            Ok(r) => r,
            Err(e) => std::panic::resume_unwind(e),
        };
        let drag = self.drag_break();
        self.town_ver += 1;
        let was = (self.free.replace(g), self.fresh.replace(fresh::Fresh { ver: self.town_ver, ..fresh }));
        // (A big city takes a while to let go of.)
        std::thread::spawn(move || drop(was));
        self.drag_resume(drag);
        self.after_tick(stats, t.era_before, t.milestones_before);
    }

    /// A zoning drag still under way when a tick comes is ended there, so
    /// the month's growth isn't counted as part of it (an undo of the drag
    /// would take it back too): whether there was one.
    fn drag_break(&mut self) -> bool {
        let drag = self.undo_mark.is_some();
        self.undo_commit();
        drag
    }

    /// The drag goes on from the town as the tick left it.
    fn drag_resume(&mut self, drag: bool) {
        if drag
            && self.free_painting
            && let Some(g) = self.free.as_ref()
        {
            self.undo_mark = Some((g.undo_mark(), self.tool_label()));
        }
    }

    /// What a tick brought: its figures, and the era card, a milestone,
    /// the fire bell, an offer or a money warning.
    fn after_tick(&mut self, stats: era_world::sim::Stats, era_before: usize, ms_before: usize) {
        self.free_last_month = Some(stats);
        let (era_now, milestone) = {
            let g = self.free.as_ref().unwrap();
            (ui_era(g.year()), g.history.milestones.get(ms_before).copied())
        };
        if era_now != era_before && self.era_card_t.is_none() && self.shot.is_none() {
            self.synth.play(sound::Sfx::EraChime);
            self.era_card_t = Some(0.0);
        } else if let Some((m, _)) = milestone
            && self.shot.is_none()
        {
            self.synth.play(sound::Sfx::Milestone);
            self.show_toast(&format!("Milestone: {} — {}", m.name(), m.desc()));
        }
        let g = self.free.as_ref().unwrap();
        let burning = g.burning().count();
        let offer = g.offers.open.is_some();
        let alarm = if g.credit.receivership || g.credit.notice_until.is_some() { 3 } else if g.money < 0.0 { 2 } else { 0 };
        let collapsed = g.credit.collapsed.clone();
        if burning > self.burning_before {
            self.synth.play(sound::Sfx::FireBell);
            // Ease off fast-forward so the crew's run can be seen.
            if self.speed == 3 {
                self.set_speed(1);
            }
        }
        self.burning_before = burning;
        if offer && !self.offer_before && self.shot.is_none() {
            self.synth.play(sound::Sfx::Offer);
            self.set_speed(0);
        }
        self.offer_before = offer;
        if alarm > self.alarm_before && self.shot.is_none() {
            self.synth.play(sound::Sfx::Offer);
            self.set_speed(0);
            let msg = if alarm == 2 { "Overdrawn: the bank charges interest twice a month. Paused. Raise taxes (F7), cut services (F3) or sell bonds (F10)." } else { "The creditors are at the door: see the News. Paused." };
            self.show_toast(msg);
        }
        self.alarm_before = alarm;
        if collapsed.is_some() {
            self.set_speed(0);
            self.show_game_over();
        }
    }


    /// Photo mode: hide the HUD for a couple of frames and save the view
    /// to ~/Pictures/era-shift (or the save folder if there's no home).
    fn take_photo(&mut self) {
        if self.photo.is_some() {
            return;
        }
        let dir = std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join("Pictures").join("era-shift")).unwrap_or_else(|| era_world::saves::dir().join("photos"));
        if std::fs::create_dir_all(&dir).is_err() {
            self.show_toast("Could not make a folder for photos");
            return;
        }
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let name = format!("{}-{stamp}.png", self.free.as_ref().map(|g| era_world::finance::month_name(g.week)).unwrap_or_default().replace(' ', "-"));
        if let Some(r) = self.ui_root.as_mut() {
            r.set_visible(false);
        }
        self.photo = Some((2, dir.join(name).to_string_lossy().into_owned()));
    }

    // ------------------------------------------------------------ rendering

    /// Advance the time of day and light the scene for it: sun or moon,
    /// sky, ambient light, lit windows and street lamps.
    fn daylight(&mut self, dt: f32) {
        if self.day_cycle && self.speed > 0 {
            // A day takes about four minutes; the night passes quicker.
            let night = self.tod >= 20.5 || self.tod < 5.0;
            self.tod = (self.tod + dt * if night { 0.22 } else { 0.1 }).rem_euclid(24.0);
        }
        let mut d = era_art::daylight(self.tod);
        // Grey skies: the sun dimmed and whitened, the sky greyed (as dark
        // as it was), a haze in the rain or snow.
        let w = self.weather_now();
        self.weather_step(w, dt);
        let fall = w.rain.max(w.snow);
        let grey = |c: [f32; 3], k: f32| {
            let l = (c[0] + c[1] + c[2]) / 3.0 * 0.85;
            let g = [l * 0.97, l, l * 1.06];
            [c[0] + (g[0] - c[0]) * k, c[1] + (g[1] - c[1]) * k, c[2] + (g[2] - c[2]) * k]
        };
        d.energy *= 1.0 - 0.72 * w.cloud;
        d.color = grey(d.color, 0.6 * w.cloud);
        d.sky_top = grey(d.sky_top, 0.9 * w.cloud);
        d.sky_horizon = grey(d.sky_horizon, 0.8 * w.cloud);
        d.ambient *= 1.0 + 0.12 * w.cloud;
        // Thinner as the camera draws back past 150 units (where the
        // haze was set), so the whole region still shows.
        let far = (150.0 / self.dist).min(1.0);
        if let Some(env) = self.env.as_mut() {
            env.set_fog_density((0.0014 + 0.013 * fall) * far);
        }
        let c3 = |c: [f32; 3]| Color::from_rgb(c[0], c[1], c[2]);
        let day_k = (d.ambient / 0.55).min(1.0);
        if let Some(sun) = self.sun.as_mut() {
            sun.set_rotation(Vector3::new(-d.elevation, d.azimuth, 0.0));
            sun.set_param(Param::ENERGY, d.energy * 1.15);
            sun.set_color(c3(d.color));
        }
        if let Some(sky) = self.sky_mat.as_mut() {
            sky.set_sky_top_color(c3(d.sky_top));
            sky.set_sky_horizon_color(c3(d.sky_horizon));
            sky.set_ground_horizon_color(c3(d.sky_horizon));
            sky.set_ground_bottom_color(c3(d.sky_horizon));
        }
        if let Some(env) = self.env.as_mut() {
            // Crisp contrast in daylight, richer readable moonlight blue at night.
            let amb_scale = 0.85 + 0.80 * (1.0 - day_k);
            env.set_ambient_light_energy(d.ambient * amb_scale);
            env.set_fog_light_color(c3([
                d.sky_horizon[0] * 0.95,
                d.sky_horizon[1] * 0.95,
                d.sky_horizon[2] * 0.98,
            ]));
        }
        // Streetlamp & window colour shifts across eras: gas -> tungsten -> sodium -> LED.
        let year = self.free.as_ref().map(|g| g.year()).unwrap_or(1920);
        let (win, lamp) = if year < 1905 {
            ([1.0, 0.60, 0.26], [1.0, 0.72, 0.36])
        } else if year < 1965 {
            ([1.0, 0.80, 0.48], [1.0, 0.88, 0.62])
        } else if year < 2005 {
            ([1.0, 0.82, 0.52], [1.0, 0.74, 0.38])
        } else {
            ([1.0, 0.85, 0.58], [0.90, 0.95, 1.0])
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
            m.set_shader_parameter("day", &day_k.to_variant());
            m.set_shader_parameter("window_tint", &Vector3::new(win[0], win[1], win[2]).to_variant());
            m.set_shader_parameter("lamp_tint", &Vector3::new(lamp[0], lamp[1], lamp[2]).to_variant());
        }
        if let Some(wm) = self.water_mat.as_mut() {
            wm.set_shader_parameter("day", &day_k.to_variant());
            wm.set_shader_parameter("sky_tint", &Vector3::new(d.sky_horizon[0], d.sky_horizon[1], d.sky_horizon[2]).to_variant());
        }
    }

    /// The moving lights nearest the camera, at night: each vehicle's
    /// headlamps cast a pool ahead of it and its tail lamps a red glow
    /// behind; up to `MAX_POOLS` go to the surface shader. (Street lamps
    /// and windows are in the map of light, `lamplight::glow`.)
    fn light_pools(&mut self, list: &[era_art::scene::Instance]) {
        const MAX_POOLS: usize = 64;
        const HEAD: [f32; 4] = [1.0, 0.92, 0.72, 0.0];
        const TAIL: [f32; 4] = [0.65, 0.05, 0.03, 0.0];
        let mut pools: Vec<(f32, Vector4, [f32; 4])> = Vec::new();
        if self.lamps_on > 0.0 {
            let (tx, tz) = (self.target.x, self.target.z);
            let reach = (self.dist * 1.2).max(6.0);
            for inst in list {
                let (s, c) = inst.yaw.sin_cos();
                let k = inst.scale[0];
                let at = |x: f32, y: f32, z: f32| [inst.pos[0] + (c * x + s * z) * k, inst.pos[1] + y * k, inst.pos[2] + (-s * x + c * z) * k];
                // (where the light falls, radius, colour), ahead and behind.
                let lights: [Option<([f32; 3], f32, [f32; 4])>; 2] = match inst.model {
                    Model::Car(_) => [Some((at(0.0, 0.06, 0.34), 0.24, HEAD)), Some((at(0.0, 0.05, -0.16), 0.1, TAIL))],
                    Model::Truck(_) | Model::FireEngine | Model::FireEngineModern | Model::FireEngineAerial => [Some((at(0.0, 0.07, 0.42), 0.26, HEAD)), Some((at(0.0, 0.05, -0.25), 0.1, TAIL))],
                    Model::PoliceCar(_) | Model::Ambulance(0..=2) => [Some((at(0.0, 0.06, 0.34), 0.22, HEAD)), Some((at(0.0, 0.05, -0.22), 0.08, TAIL))],
                    Model::Streetcar => [Some((at(0.0, 0.07, 0.56), 0.26, HEAD)), None],
                    Model::Locomotive(_) => [Some((at(0.0, 0.2, 0.66), 0.32, HEAD)), None],
                    _ => continue,
                };
                for (p, r, col) in lights.into_iter().flatten() {
                    let d2 = (p[0] - tx).powi(2) + (p[2] - tz).powi(2);
                    if d2 < reach * reach {
                        pools.push((d2, Vector4::new(p[0], p[1], p[2], r), col));
                    }
                }
            }
            pools.sort_by(|a, b| a.0.total_cmp(&b.0));
            pools.truncate(MAX_POOLS);
        }
        let n = pools.len() as i32;
        let mut arr: Vec<Vector4> = pools.iter().map(|p| p.1).collect();
        let mut tint: Vec<Vector4> = pools.iter().map(|p| Vector4::new(p.2[0], p.2[1], p.2[2], 0.0)).collect();
        arr.resize(MAX_POOLS, Vector4::ZERO);
        tint.resize(MAX_POOLS, Vector4::ZERO);
        if let Some(m) = self.material.as_mut() {
            m.set_shader_parameter("pool_count", &n.to_variant());
            m.set_shader_parameter("pools", &PackedVector4Array::from(arr.as_slice()).to_variant());
            m.set_shader_parameter("pool_tint", &PackedVector4Array::from(tint.as_slice()).to_variant());
        }
    }

    /// Names on the shop signs near the camera (Label3D, at most
    /// `MAX_SIGNS`, refreshed every few frames; none when zoomed out, or
    /// with `--nosigns`). Neon glows after dark, a backlit pylon's letters
    /// light up, and painted and enamel signs fade into the dark.
    fn shop_lettering(&mut self) {
        use godot::classes::label_3d::DrawFlags;
        use godot::classes::Label3D;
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
        let no_signs = std::env::args().any(|a| a == "--nosigns");
        let near = match &self.free {
            Some(g) if self.dist < 14.0 && !no_signs && self.in_game => era_art::freetown::shop_labels(g, self.target.x, self.target.z, (self.dist * 1.1).clamp(4.0, 12.0), MAX_SIGNS),
            _ => Vec::new(),
        };
        let night = self.lamps_on;
        for (k, l) in self.sign_labels.iter_mut().enumerate() {
            let Some(s) = near.get(k) else {
                l.set_visible(false);
                continue;
            };
            // A long name on a small board goes on two lines, broken at the
            // space nearest the middle.
            // A blade sign's letters run down it, one to a line.
            let text = if s.vertical { s.name.chars().filter(|c| *c != ' ').map(String::from).collect::<Vec<_>>().join("\n") } else { sign_lines(&s.name, s.width / s.height) };
            let lines = text.lines().count() as f32;
            let n = text.lines().map(|t| t.chars().count()).max().unwrap_or(4).max(if s.vertical { 1 } else { 4 }) as f32;
            // Fit the name to the face: about 0.62 em a character, lines
            // 1.15 em apart.
            let px = (s.width * 0.86 / (0.68 * 48.0 * n)).min(s.height * 0.62 / (48.0 * (1.0 + 1.15 * (lines - 1.0))));
            l.set_pixel_size(px);
            l.set_text(text.as_str());
            l.set_position(Vector3::new(s.pos[0], s.pos[1], s.pos[2]));
            l.set_rotation(Vector3::new(0.0, s.yaw, 0.0));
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

    /// Floating, gently bobbing/blinking icons over buildings missing a needed service.
    fn update_need_icons(&mut self) {
        use godot::classes::base_material_3d::BillboardMode;
        use godot::classes::sprite_base_3d::DrawFlags;
        use godot::classes::{Image, ImageTexture, Sprite3D};
        const MAX_NEEDS: usize = 80;
        if self.need_textures.is_empty() {
            let sz = icons::SIZE as i32;
            for n in era_world::inspect::Need::ALL {
                let px = icons::need_rgba(n);
                if let Some(img) = Image::create_from_data(sz, sz, false, godot::classes::image::Format::RGBA8, &PackedByteArray::from(px.as_slice()))
                    && let Some(t) = ImageTexture::create_from_image(&img)
                {
                    self.need_textures.push(t);
                }
            }
        }
        while self.need_sprites.len() < MAX_NEEDS {
            let mut s = Sprite3D::new_alloc();
            s.set_billboard_mode(BillboardMode::ENABLED);
            s.set_draw_flag(DrawFlags::SHADED, false);
            s.set_draw_flag(DrawFlags::TRANSPARENT, true);
            s.set_visible(false);
            self.base_mut().add_child(&s);
            self.need_sprites.push(s);
        }
        self.need_shown.clear();
        let hud = self.ui_root.as_ref().is_none_or(|r| r.is_visible());
        let (Some(game), true, true) = (self.free.as_ref(), self.in_game, hud) else {
            for s in self.need_sprites.iter_mut() {
                s.set_visible(false);
            }
            return;
        };
        let reach = (self.dist * 2.3).max(24.0);
        let reach2 = reach * reach;
        let (tx, tz) = (self.target.x, self.target.z);
        let mut items: Vec<(f32, era_world::inspect::BuildingNeed)> = self
            .fresh
            .iter()
            .flat_map(|f| &f.needs)
            .copied()
            .filter_map(|bn| {
                let d2 = (bn.pos[0] - tx).powi(2) + (bn.pos[1] - tz).powi(2);
                (d2 <= reach2).then_some((d2, bn))
            })
            .collect();
        items.sort_by(|a, b| a.0.total_cmp(&b.0));
        items.truncate(MAX_NEEDS);
        let px_size = (0.010 + self.dist * 0.00042).clamp(0.011, 0.032);
        for (k, sp) in self.need_sprites.iter_mut().enumerate() {
            let Some((_, bn)) = items.get(k) else {
                sp.set_visible(false);
                continue;
            };
            let Some(tex) = self.need_textures.get(bn.need as usize) else {
                sp.set_visible(false);
                continue;
            };
            let phase = (bn.pos[0] * 0.7 + bn.pos[1] * 1.1) % std::f32::consts::TAU;
            let bob = 0.08 * (self.clock * 3.0 + phase).sin();
            let pulse = match bn.need {
                era_world::inspect::Need::Fire | era_world::inspect::Need::Flooded => 0.45 + 0.55 * (0.5 + 0.5 * (self.clock * 7.5 + phase).sin()),
                _ => 0.60 + 0.40 * (0.5 + 0.5 * (self.clock * 4.0 + phase).sin()),
            };
            let y = era_art::freeworld::surface_y(&game.map, bn.pos[0], bn.pos[1]) + bn.height + 0.55 + bob;
            let pos = Vector3::new(bn.pos[0], y, bn.pos[1]);
            sp.set_texture(tex);
            sp.set_pixel_size(px_size);
            sp.set_position(pos);
            sp.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, pulse));
            sp.set_visible(true);
            self.need_shown.push((pos, bn.pos));
        }
    }

    fn render(&mut self) {
        // Seasons: snow and autumn colour from the time of year.
        let month = self.free.as_ref().map(|g| g.season()).unwrap_or(6.0) + self.season_frac();
        let snow = era_art::snow_cover(month);
        if let Some(m) = self.material.as_mut() {
            m.set_shader_parameter("snow", &snow.to_variant());
            m.set_shader_parameter("autumn", &era_art::autumn(month).to_variant());
            m.set_shader_parameter("bare", &era_art::bare_trees(month).to_variant());
            m.set_shader_parameter("season", &month.to_variant());
        }
        if let Some(wm) = self.water_mat.as_mut() {
            wm.set_shader_parameter("snow", &snow.to_variant());
        }
        self.update_road_plots();
        self.render_free();
    }

    /// What the plots a road being drawn would make depend on: the road,
    /// and the ways and plots there now. None when no road is being drawn.
    fn road_plots_key(&self) -> Option<u64> {
        let (g, b) = (self.free.as_ref()?, self.free_curve()?);
        let mut h: u64 = era_art::ways::key(g) ^ era_art::freetown::key(g, false).rotate_left(17);
        for q in b {
            for v in q {
                h = (h ^ v.to_bits() as u64).wrapping_mul(0x100_0000_01b3);
            }
        }
        Some((h ^ self.free_way as u64 ^ (self.free_raised as u64) << 8 ^ (self.free_deep as u64) << 9 ^ (self.free_bridge as u64) << 10 ^ (self.free_tunnel as u64) << 14).wrapping_mul(0x100_0000_01b3))
    }

    /// Keep the plots the road being drawn would make up to date: take in
    /// those worked out, and when the road has changed since, start on
    /// them again (one at a time, on a thread of its own: the frame
    /// doesn't wait).
    fn update_road_plots(&mut self) {
        let rp = &mut self.free_road_plots;
        if let Some((k, rx)) = &rp.job {
            match rx.try_recv() {
                Ok(plots) => {
                    rp.key = Some(*k);
                    rp.plots = plots;
                    rp.job = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => rp.job = None,
            }
        }
        let Some(key) = self.road_plots_key() else {
            self.free_road_plots.key = None;
            self.free_road_plots.plots.clear();
            return;
        };
        if self.free_road_plots.key == Some(key) {
            return;
        }
        let (Some(g), Some(b)) = (self.free.as_ref(), self.free_curve()) else { return };
        let (plan, net, segs) = g.plan_way_opts(&b, self.free_way, self.free_way_opts());
        if plan.problem.is_some() {
            self.free_road_plots.key = Some(key);
            self.free_road_plots.plots.clear();
            return;
        }
        let game = g.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(game.plots_with(&net, &segs));
        });
        self.free_road_plots.job = Some((key, rx));
    }


    /// Draw the free world: its ground and water, the land around it, its
    /// woods, and a marker at the point under the cursor.
    fn render_free(&mut self) {
        // --fps: report the frame rate now and then (free-world timing).
        static FPS: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::args().any(|a| a == "--fps"));
        if *FPS && (self.clock % 2.0) < 0.02 && self.clock > 1.0 {
            use godot::classes::performance::Monitor;
            let pf = godot::classes::Performance::singleton();
            let (full, far, verts) = self.building_chunks.stats();
            godot_print!(
                "[free] fps {:.0}, {:.0} draw calls, {:.2} M triangles, video memory {:.0} MB, memory {:.0} MB; building chunks {} full, {} far, {:.2} M vertices",
                godot::classes::Engine::singleton().get_frames_per_second(),
                pf.get_monitor(Monitor::RENDER_TOTAL_DRAW_CALLS_IN_FRAME),
                pf.get_monitor(Monitor::RENDER_TOTAL_PRIMITIVES_IN_FRAME) / 1e6,
                pf.get_monitor(Monitor::RENDER_VIDEO_MEM_USED) / 1048576.0,
                pf.get_monitor(Monitor::MEMORY_STATIC) / 1048576.0,
                full,
                far,
                verts as f64 / 1e6
            );
        }
        let Some(game) = self.free.as_ref() else { return };
        let key = era_art::ways::key(game);
        if self.free_drawn != Some(key) {
            let t0 = std::time::Instant::now();
            // The ground only when its heights or woods have changed (a
            // road laid levels its bed; paving, track or a sewer don't):
            // it is by far the biggest mesh.
            let gk = ground_key(&game.map);
            // (The ground itself is drawn in chunks: see `ground_chunks`.)
            // A region's land beyond is drawn on its own (below); the
            // classic map's flat surroundings with the ground.
            let fresh = (self.free_ground != Some(gk)).then(|| {
                let mut around = if game.map.beyond.is_some() { era_art::mesh::Mesh::new() } else { era_art::freeworld::surroundings(&game.map) };
                around.append(&era_art::freeworld::water_sheet(&game.map), 0.0, [0.0, 0.0, 0.0]);
                to_array_mesh(&around)
            });
            // The land beyond a region's edges, out to the horizon: again
            // only when the region's heights along its edges change.
            let bk = era_art::beyond::key(&game.map);
            let far = (bk != self.free_beyond).then(|| era_art::beyond::beyond(&game.map).map(|(land, rivers)| (to_array_mesh(&land), to_array_mesh(&rivers))));
            let mut ways = era_art::ways::WayBlocks::new(game);
            self.ways.changed(std::mem::take(&mut ways.blocks), HashMap::new(), [self.target.x, self.target.z]);
            self.ways_drawn = Some(ways);
            let trees = fresh::trees(&self.trees_kept, game);
            let what = if fresh.is_some() { "ground and ways" } else { "ways" };

            if let Some(around) = fresh {
                if let Some(mut n) = self.base().try_get_node_as::<MeshInstance3D>("Around") {
                    n.set_mesh(&around);
                }
                // The heights for car parks draped over the ground.
                let f = game.map.ground.drawn();
                let bytes: Vec<u8> = f.v.iter().flat_map(|h| era_art::freeworld::draw_y(*h).to_le_bytes()).collect();
                if let (Some(m), Some(img)) = (self.material.as_mut(), godot::classes::Image::create_from_data(f.nx as i32, f.ny as i32, false, godot::classes::image::Format::RF, &PackedByteArray::from(bytes.as_slice())))
                    && let Some(t) = godot::classes::ImageTexture::create_from_image(&img)
                {
                    m.set_shader_parameter("heights", &t.to_variant());
                    m.set_shader_parameter("height_step", &f.step.to_variant());
                    if let Some(wm) = self.water_mat.as_mut() {
                        wm.set_shader_parameter("heights", &t.to_variant());
                        wm.set_shader_parameter("height_step", &f.step.to_variant());
                    }
                }
                self.free_ground = Some(gk);
            }
            self.free_trees.set(trees);
            if let Some(far) = far {
                let mats = (self.terrain_node.as_ref().and_then(|t| t.get_material_override()), self.water_mat.clone());
                for (name, water) in [("Beyond", false), ("BeyondWater", true)] {
                    if self.base().try_get_node_as::<MeshInstance3D>(name).is_none() {
                        let mut n = MeshInstance3D::new_alloc();
                        n.set_name(name);
                        if water {
                            if let Some(m) = mats.1.as_ref() {
                                n.set_material_override(m);
                            }
                        } else if let Some(m) = mats.0.as_ref() {
                            n.set_material_override(m);
                        }
                        n.set_cast_shadows_setting(godot::classes::geometry_instance_3d::ShadowCastingSetting::OFF);
                        self.base_mut().add_child(&n);
                    }
                    if let Some(mut n) = self.base().try_get_node_as::<MeshInstance3D>(name) {
                        match &far {
                            Some((land, rivers)) => {
                                n.set_mesh(if water { rivers } else { land });
                                n.set_visible(true);
                            }
                            None => n.set_visible(false),
                        }
                    }
                }
                self.free_beyond = bk;
                self.fit_sea();
                let map = self.free.as_ref().filter(|g| g.map.beyond.is_some()).map(|g| std::sync::Arc::new(g.map.clone()));
                self.free_trees.set_beyond(map);
            }
            if *FPS {
                godot_print!("[free] {what} redrawn in {:.0} ms", t0.elapsed().as_secs_f32() * 1e3);
            }
            self.free_drawn = Some(key);
        }
        // The ground's chunks: as the ground changes, and the camera moves.
        if let (Some(game), Some(mat)) = (self.free.as_ref(), self.terrain_node.as_ref().and_then(|t| t.get_material_override())) {
            let now = self.shot.is_some() || self.free_selftest.is_some();
            self.ground_chunks.update(&game.map, self.free_ground.unwrap_or(0), [self.target.x, self.target.z], self.dist, &mat, now);
        }
        self.sync_offer_ghost();
        // Wear on the streets: its own layer, redrawn as it changes.
        let game = self.free.as_ref().unwrap();
        let wk = era_art::ways::wear_key(game);
        if self.free_wear_key != Some(wk) {
            let mesh = to_array_mesh(&era_art::ways::wear(game));
            if self.base().try_get_node_as::<MeshInstance3D>("FreeWear").is_none() {
                let mut n = MeshInstance3D::new_alloc();
                n.set_name("FreeWear");
                if let Some(m) = self.terrain_node.as_ref().and_then(|t| t.get_material_override()) {
                    n.set_material_override(&m);
                }
                n.set_cast_shadows_setting(godot::classes::geometry_instance_3d::ShadowCastingSetting::OFF);
                self.base_mut().add_child(&n);
            }
            if let Some(mut n) = self.base().try_get_node_as::<MeshInstance3D>("FreeWear") {
                n.set_mesh(&mesh);
            }
            self.free_wear_key = Some(wk);
        }
        // Floodwater while the river is up: its own layer, redrawn as the
        // flood or the ground under it changes.
        let fk_raw = era_art::freeworld::flood_key(self.free.as_ref().unwrap());
        let fk = (fk_raw, if fk_raw == 0 { None } else { self.free_ground });
        if self.free_flood_key != Some(fk) {
            let mesh = to_array_mesh(&era_art::freeworld::flood(self.free.as_ref().unwrap()));
            if self.base().try_get_node_as::<MeshInstance3D>("FreeFlood").is_none() {
                let mut n = MeshInstance3D::new_alloc();
                n.set_name("FreeFlood");
                if let Some(m) = self.terrain_node.as_ref().and_then(|t| t.get_material_override()) {
                    n.set_material_override(&m);
                }
                n.set_cast_shadows_setting(godot::classes::geometry_instance_3d::ShadowCastingSetting::OFF);
                self.base_mut().add_child(&n);
            }
            if let Some(mut n) = self.base().try_get_node_as::<MeshInstance3D>("FreeFlood") {
                n.set_mesh(&mesh);
            }
            self.free_flood_key = Some(fk);
        }
        let (all, ground, ver) = (self.bare_lots(), self.free_ground.unwrap_or(0), self.town_ver);
        if self.fresh.as_ref().is_none_or(|f| f.ver != ver) {
            // (An edit to the roads lets go of their index.)
            self.free.as_mut().unwrap().net.index();
            self.fresh = Some(fresh::Fresh::new(self.free.as_ref().unwrap(), ver, all, ground));
        }
        if self.lots_for != Some((ver, all, ground))
            && let (Some(game), Some(fresh)) = (self.free.as_ref(), self.fresh.as_mut())
        {
            self.snapshot.drop_old(ver);
            // Woods give way to zoned and built plots.
            if self.lots_for.is_none() || fresh.cleared != self.free_trees_zoned {
                self.free_trees.set(fresh.trees.take().unwrap_or_else(|| fresh::trees(&self.trees_kept, game)));
                self.free_trees_zoned = fresh.cleared;
            }
            let lots = fresh.lots.take().filter(|l| l.all == all && l.ground == ground).unwrap_or_else(|| fresh::FreshLots::new(game, all, ground));
            self.lots.changed(lots.blocks, lots.made, [self.target.x, self.target.z]);
            self.lots_for = Some((ver, all, ground));
        }
        let sync_bake = self.shot.is_some() || self.free_selftest.is_some();
        {
            let mat = self.terrain_node.as_ref().and_then(|t| t.get_material_override());
            let game = self.free.as_ref().unwrap();
            self.lots.update(|b| b.mesh(game, all), mat.as_ref(), sync_bake);
            if let Some(w) = self.ways_drawn.as_ref() {
                self.ways.update(|b| w.mesh(game, b), mat.as_ref(), sync_bake);
            }
        }
        // The overlay's layer, redrawn monthly and when it changes.
        let ok = if self.free_overlay == era_art::overlay::Overlay::None { (self.free_overlay, 0, 0) } else { (self.free_overlay, ver, ground) };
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
        self.shop_lettering();
        self.update_need_icons();
        // Where the camera is (as `place_camera` puts it), for the
        // buildings' detail.
        let eye = era_art::chunks::camera_eye([self.target.x, self.target.z], self.yaw, self.pitch, self.dist);
        // What's going up goes on as fast as the game does, and stops when
        // it's paused (a screenshot's is not).
        static RAISE: std::sync::LazyLock<Option<f32>> = std::sync::LazyLock::new(|| std::env::args().skip_while(|a| a != "--raise").nth(1).and_then(|v| v.parse().ok()));
        self.free_rise.pace = match self.speed {
            0 if self.shot.is_none() => 0.0,
            0 | 1 => 1.0,
            3 => 1.7,
            _ => 2.4,
        };
        self.free_rise.near = Some(([self.target.x, self.target.z], (self.dist * 1.5).clamp(24.0, 70.0)));
        self.free_rise.pretend = *RAISE;
        let mut town = if let (Some(game), Some(mat), Some(fresh)) = (self.free.as_ref(), self.material.as_mut(), self.fresh.as_ref()) {
            self.building_chunks
                .update(game, self.clock, self.free_overlay, &mut self.free_rise, ground, eye, mat, sync_bake, ver, &fresh.baking, &mut || self.snapshot.get(ver, game))
                .instances
        } else {
            return;
        };
        let Some(game) = self.free.as_ref() else { return };
        let moving = self.free_traffic.instances();
        // Markers over abandoned buildings stay big enough to see as the
        // view draws back.
        let grow = (self.dist / 16.0).clamp(1.0, 5.0);
        for i in town.iter_mut().filter(|i| i.model == Model::Alert) {
            i.scale = [grow; 3];
        }
        // A soft chime when a building near the middle of the view finishes
        // going up, at most one a second, and only when zoomed in enough to
        // see it (the tile game's).
        if self.dist < 30.0 && self.clock - self.last_chime > 1.0 {
            let (x, z) = (self.target.x, self.target.z);
            if self.free_rise.finished.iter().any(|c| (c[0] - x).hypot(c[1] - z) < self.dist * 0.45) {
                self.synth.play(sound::Sfx::Done);
                self.last_chime = self.clock;
            }
        }
        // --gallery-lamps N: the gallery's vehicles with those lamps on
        // (`Instance::lamps`), each blinking at its own time.
        static LAMPS: std::sync::LazyLock<Option<u8>> = std::sync::LazyLock::new(|| {
            let a: Vec<String> = std::env::args().collect();
            a.iter().position(|x| x == "--gallery-lamps").and_then(|i| a.get(i + 1)).and_then(|n| n.parse().ok())
        });
        static GALLERY_PAINT: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::args().any(|x| x == "--gallery-paint"));
        for (i, &(m, at, yaw)) in self.gallery.iter().enumerate() {
            let mut inst = era_art::Instance::new(m, [at[0], 0.0, at[1]], yaw);
            if matches!(m, Model::RailYard(_)) {
                inst.scale = [3.0, 1.0, 1.0];
            }
            let foot = [[at[0] - 0.5, at[1] - 0.5], [at[0] + 0.5, at[1] - 0.5], [at[0] + 0.5, at[1] + 0.5], [at[0] - 0.5, at[1] + 0.5]];
            era_art::freetown::stand(&mut inst, game, &foot);
            if !m.is_structure() {
                inst.ground = [0.0; 4];
                // --gallery-roll: their wheels turning.
                static ROLL: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::args().any(|x| x == "--gallery-roll"));
                if *ROLL {
                    inst.rolled = 0.6 * self.clock;
                }
            }
            if *GALLERY_PAINT
                && let era_art::Model::Car(c) = m
            {
                let h = (i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (c as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
                let r = ((h >> 16) as u32 % 10_000) as f32 / 10_000.0;
                let shade = ((h >> 32) as u32 % 10_000) as f32 / 10_000.0;
                inst.paint = era_art::freetraffic::car_paint(c, r, shade);
            }
            if let Some(n) = *LAMPS {
                inst.lamps = (n & 7) | ((i as u8 * 5) % 16) * era_art::scene::BLINK_STEP;
            }
            town.push(inst);
        }
        // What the camera sees, as placed this frame.
        let view = ground::View {
            planes: self.camera.as_ref().map_or(Vec::new(), |c| c.get_frustum().iter_shared().map(|p| ([p.normal.x, p.normal.y, p.normal.z], p.d)).collect()),
        };
        let rise = &self.free_rise;
        town.extend(era_art::freetown::plant_motion(game, self.clock, |p| !rise.is_raising(p) && view.sees([p[0], 0.0, p[1]], [p[0], 12.0, p[1]], 8.0)));
        town.extend(era_art::freetown::air_motion(game, self.clock, |p| !rise.is_raising(p)));
        self.docks.draw(game, ver, self.play_clock, |p| rise.is_raising(p), |p| view.sees([p[0], 0.0, p[1]], [p[0], 1.5, p[1]], 5.0), &mut town);
        // The people in the parks.
        let weather = self.weather_now();
        let day = era_art::play::Day {
            hour: self.tod,
            month: game.season() + self.season_frac(),
            snow: era_art::snow_cover(game.season() + self.season_frac()),
            falling: weather.rain.max(weather.snow),
        };
        self.play.draw(game, ver, self.play_clock, &day, ([self.target.x, self.target.z], (self.dist * 1.5).clamp(14.0, 45.0)), &mut town);
        // The street furniture, and the map of night light.
        let Some(fresh) = self.fresh.as_ref() else { return };
        let key = (fresh.key, game.year() as u32, game.net.segs.len());
        if let Some(glow) = self.street.update(key, game.week / 6, sync_bake, || self.snapshot.get(ver, game)) {
            self.glow_due = Some(glow);
        }
        if (sync_bake || self.lamps_on > 0.0)
            && let Some((nx, ny, data)) = self.glow_due.take()
        {
            if let (Some(m), Some(img)) = (self.material.as_mut(), godot::classes::Image::create_from_data(nx as i32, ny as i32, false, godot::classes::image::Format::RG8, &PackedByteArray::from(data.as_slice())))
                && let Some(t) = godot::classes::ImageTexture::create_from_image(&img)
            {
                m.set_shader_parameter("glow", &t.to_variant());
                m.set_shader_parameter("glow_step", &era_art::lamplight::GLOW_STEP.to_variant());
            }
        }
        // What stands still: services, shop signs and street furniture.
        // (Those still going up are drawn with what moves.)
        let services = if self.free_rise.raising.is_empty() {
            self.services_but = None;
            &fresh.services
        } else {
            let key = (ver, self.free_rise.raising_key);
            if self.services_but.as_ref().is_none_or(|s| s.0 != key) {
                self.services_but = Some((key, std::sync::Arc::new(lots::Layer::new(&era_art::freetown::services_but(game, &self.free_rise.raising)))));
            }
            &self.services_but.as_ref().unwrap().1
        };
        self.still.set(services, &self.street.layer, self.free_rise.signs(), ver, sync_bake);
        // Headlamps light pools of ground at night.
        let lit: Vec<era_art::Instance> = moving.iter().chain(town.iter()).filter(|i| lots::has_headlamps(i.model)).chain(self.still.lit()).copied().collect();
        let (at, fov) = self.camera.as_ref().map_or((Vector3::ZERO, 43.0), |c| (c.get_global_position(), c.get_fov()));
        let height = self.base().get_viewport().map_or(1080.0, |v| v.get_visible_rect().size.y);
        let px = height / (2.0 * (0.5 * fov).to_radians().tan());
        // Trees only on screen, thinning out far off.
        let (from, to) = ground::tree_fade(self.dist);
        if let Some(m) = self.material.as_mut() {
            m.set_shader_parameter("tree_fade", &Vector4::new(self.target.x, self.target.z, from, to).to_variant());
        }
        if let Some(mat) = self.multi_nodes.get(&Model::TreeFar(0)).and_then(|n| n.get_material_override()) {
            let now = self.shot.is_some() || self.free_selftest.is_some();
            self.free_trees.update([self.target.x, self.target.z], self.dist, ([at.x, at.y, at.z], px), &view, &self.multis, &mat, now);
        }
        // Likewise everything else.
        let eye = lots::Eye { at: [at.x, at.y, at.z], view, px };
        let target = [self.target.x, self.target.z];
        let woods = self.free_trees.near(target, self.dist, &eye.view);
        self.still.choose(&eye, target, ground::tree_detail(self.dist), woods.chain(moving.iter().copied()).chain(town.iter().copied()));
        let missing: Vec<Model> = self.still.models().filter(|m| !self.multis.contains_key(m)).collect();
        for m in missing {
            self.ensure_multi(m);
        }
        for (model, mm) in self.multis.iter_mut() {
            let Some(h) = self.still.holds(*model) else { continue };
            let n = (h.floats.len() / 20) as i32;
            if mm.get_instance_count() != n {
                mm.set_instance_count(n);
                if let Some(node) = self.multi_nodes.get_mut(model) {
                    node.set_visible(n > 0);
                }
            }
            if n > 0 {
                mm.set_buffer(&PackedFloat32Array::from(h.floats.as_slice()));
                // (Only the shadows that fall in view are worked out.)
                let (lo, hi) = (v3(h.around.0), v3(h.around.1));
                mm.set_custom_aabb(godot::builtin::Aabb::new(lo, hi - lo));
            }
        }
        // The way being drawn: its centre line (red where it can't be
        // built) and its points; else a small disc under the cursor.
        let Some(game) = self.free.as_ref() else { return };
        let map = &game.map;
        let mut hm = ArtMesh::new();
        if let Some(ov) = self.offer_overlay.as_ref() {
            hm.append(ov, 0.0, [0.0, 0.0, 0.0]);
        }
        if let Some(b) = self.free_curve() {
            let (plan, pnet, psegs) = game.plan_way_opts(&b, self.free_way, self.free_way_opts());
            let (red, amber, sky, teal) = ([0.95, 0.2, 0.15, 0.7], [1.0, 0.7, 0.15, 0.7], [0.28, 0.78, 1.0, 0.78], [0.22, 0.90, 0.72, 0.72]);
            // Too steep: red only where it is (`Plan::steep`).
            let steep = |a: [f32; 2], c: [f32; 2]| {
                let m = era_world::geom::lerp(a, c, 0.5);
                plan.steep.iter().any(|&q| era_world::geom::dist(q, m) < 0.2)
            };
            let h = self.free_way.half();
            if plan.problem.is_none() && !psegs.is_empty() && (plan.bridge > 0.0 || plan.tunnel > 0.0 || plan.deck > 0.0) {
                for &s in &psegs {
                    let pr = pnet.profile(map, s);
                    for w in pr.windows(2) {
                        let (a, c) = (w[0].p, w[1].p);
                        let col = match w[0].bed {
                            era_world::net::Bed::Bridge | era_world::net::Bed::Deck => sky,
                            era_world::net::Bed::Tunnel => teal,
                            era_world::net::Bed::Ground => amber,
                        };
                        let d = era_world::geom::norm(era_world::geom::sub(c, a));
                        let n = era_world::geom::left(d);
                        let q = |p: [f32; 2], o: f32| [p[0] + n[0] * o, p[1] + n[1] * o];
                        let (ya, yc) = match w[0].bed {
                            era_world::net::Bed::Tunnel => (era_art::freeworld::surface_y(map, a[0], a[1]) + 0.06, era_art::freeworld::surface_y(map, c[0], c[1]) + 0.06),
                            _ => (era_art::freeworld::draw_y(w[0].y) + 0.05, era_art::freeworld::draw_y(w[1].y) + 0.05),
                        };
                        let (p0, p1, p2, p3) = (q(a, -h), q(a, h), q(c, h), q(c, -h));
                        hm.quad_out([p0[0], ya, p0[1]], [p1[0], ya, p1[1]], [p2[0], yc, p2[1]], [p3[0], yc, p3[1]], [col[0], col[1], col[2], 0.35], [a[0], ya - 1.0, a[1]]);
                        let (r0, r1, r2, r3) = (q(a, -0.045), q(a, 0.045), q(c, 0.045), q(c, -0.045));
                        hm.quad_out([r0[0], ya + 0.005, r0[1]], [r1[0], ya + 0.005, r1[1]], [r2[0], yc + 0.005, r2[1]], [r3[0], yc + 0.005, r3[1]], col, [a[0], ya - 1.0, a[1]]);
                    }
                }
            } else {
                let sm = era_world::geom::samples(&b);
                let y = |p: [f32; 2], t: f32| {
                    let e = plan.elev.0 + (plan.elev.1 - plan.elev.0) * t;
                    era_art::freeworld::surface_y(map, p[0], p[1]) + 0.05 + e
                };
                for w in sm.windows(2) {
                    let (a, c) = (w[0].1, w[1].1);
                    let col = if plan.problem.is_none() || (!plan.steep.is_empty() && !steep(a, c)) { amber } else { red };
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
            // The plots it would make, to shape blocks by: each one tinted
            // and outlined.
            if plan.problem.is_none() {
                road_plots(&mut hm, map, &self.free_road_plots.plots);
            }
        }
        // A run-round loop being laid: its track, as the way being drawn.
        if self.laying_loop()
            && let Some(p) = self.free_hover
        {
            let pl = game.plan_loop(p);
            let col = if pl.problem.is_some() { [0.95, 0.2, 0.15, 0.7] } else { [1.0, 0.7, 0.15, 0.7] };
            let h = era_world::net::Way::Rail.half();
            for b in &pl.curves {
                let sm = era_world::geom::samples(b);
                for w in sm.windows(2) {
                    let (a, c) = (w[0].1, w[1].1);
                    let n = era_world::geom::left(era_world::geom::norm(era_world::geom::sub(c, a)));
                    let q = |p: [f32; 2], o: f32| [p[0] + n[0] * o, p[1] + n[1] * o];
                    let (ya, yc) = (era_art::freeworld::surface_y(map, a[0], a[1]) + 0.05, era_art::freeworld::surface_y(map, c[0], c[1]) + 0.05);
                    let (p0, p1, p2, p3) = (q(a, -h), q(a, h), q(c, h), q(c, -h));
                    hm.quad_out([p0[0], ya, p0[1]], [p1[0], ya, p1[1]], [p2[0], yc, p2[1]], [p3[0], yc, p3[1]], [col[0], col[1], col[2], 0.35], [a[0], ya - 1.0, a[1]]);
                    let (r0, r1, r2, r3) = (q(a, -0.04), q(a, 0.04), q(c, 0.04), q(c, -0.04));
                    hm.quad_out([r0[0], ya + 0.005, r0[1]], [r1[0], ya + 0.005, r1[1]], [r2[0], yc + 0.005, r2[1]], [r3[0], yc + 0.005, r3[1]], col, [a[0], ya - 1.0, a[1]]);
                }
            }
        }
        // A road in to ask the county for, and those it's laying: a lane's
        // width from the map's edge to the town's land.
        if self.free_line == Some(free_ui::FreeAct::RoadIn) {
            let mut lanes: Vec<([f32; 2], [f32; 2], [f32; 4])> = game.roads_in.asked.iter().map(|a| (a.from, a.to, [0.45, 0.75, 1.0, 0.6])).collect();
            if let Some(Ok(pl)) = self.free_hover.map(|p| game.plan_road_in(p)) {
                lanes.push((pl.from, pl.to, [1.0, 0.7, 0.15, 0.7]));
            }
            let h = era_world::net::Way::Lane.half();
            for (from, to, col) in lanes {
                let n = era_world::geom::left(era_world::geom::norm(era_world::geom::sub(to, from)));
                let steps = (era_world::geom::dist(from, to) / 0.5).ceil().max(1.0) as usize;
                for k in 0..steps {
                    let (a, c) = (era_world::geom::lerp(from, to, k as f32 / steps as f32), era_world::geom::lerp(from, to, (k + 1) as f32 / steps as f32));
                    let q = |p: [f32; 2], o: f32| [p[0] + n[0] * o, p[1] + n[1] * o];
                    let (ya, yc) = (era_art::freeworld::surface_y(map, a[0], a[1]) + 0.05, era_art::freeworld::surface_y(map, c[0], c[1]) + 0.05);
                    let (p0, p1, p2, p3) = (q(a, -h), q(a, h), q(c, h), q(c, -h));
                    hm.quad_out([p0[0], ya, p0[1]], [p1[0], ya, p1[1]], [p2[0], yc, p2[1]], [p3[0], yc, p3[1]], [col[0], col[1], col[2], 0.35], [a[0], ya - 1.0, a[1]]);
                    let (r0, r1, r2, r3) = (q(a, -0.04), q(a, 0.04), q(c, 0.04), q(c, -0.04));
                    hm.quad_out([r0[0], ya + 0.005, r0[1]], [r1[0], ya + 0.005, r1[1]], [r2[0], yc + 0.005, r2[1]], [r3[0], yc + 0.005, r3[1]], col, [a[0], ya - 1.0, a[1]]);
                }
            }
        }
        // Buy land (K): the town line drawn boldly (its posts and rope
        // are lost from as far off as land is bought), and the rectangle
        // being dragged out, green if it can be bought, red if not.
        let bw = (0.004 * self.dist).clamp(0.2, 1.2);
        if self.free_line == Some(free_ui::FreeAct::Land) {
            for [a, b] in game.town_line() {
                draw_band(&mut hm, map, a, b, [0.98, 0.80, 0.22, 0.95], bw);
            }
        }
        if self.free_line == Some(free_ui::FreeAct::Land)
            && let (Some(a), Some(b)) = (self.free_land_from, self.free_hover)
        {
            let plan = game.plan_land(a, b);
            if plan.problem.is_none() {
                draw_rect(&mut hm, map, plan.rect, [0.10, 0.85, 0.25, 0.30], [0.04, 0.72, 0.18, 1.0], bw);
            } else {
                draw_rect(&mut hm, map, plan.rect, [0.92, 0.18, 0.14, 0.26], [0.85, 0.10, 0.10, 1.0], bw);
            }
        }
        // A city park being dragged out: its outline, green if it can be
        // laid out, red if not.
        if let (Some(a), Some(b), Some(kind)) = (self.free_park_from, self.free_hover, self.free_service.filter(|&s| era_world::parks::is_area(s))) {
            match game.plan_area(kind, a, b) {
                Ok(plan) => draw_quad(&mut hm, map, plan.site.corners, [0.10, 0.85, 0.25, 0.30], [0.04, 0.72, 0.18, 1.0], bw),
                Err(_) => {
                    if let Ok(site) = era_world::parks::area_site(&game.net, kind, a, b) {
                        draw_quad(&mut hm, map, site.corners, [0.92, 0.18, 0.14, 0.26], [0.85, 0.10, 0.10, 1.0], bw);
                    }
                }
            }
        }
        // An engine shed about to go up: its outline, and the doorway.
        if self.laying_shed()
            && let Some(p) = self.free_hover
        {
            let pl = game.plan_shed(p);
            if let Some(sh) = pl.shed {
                let col = if pl.problem.is_some() { [0.95, 0.2, 0.15, 0.7] } else { [1.0, 0.7, 0.15, 0.7] };
                let o = sh.outline();
                let y = |q: [f32; 2]| era_art::freeworld::surface_y(map, q[0], q[1]) + 0.06;
                hm.quad_out([o[0][0], y(o[0]), o[0][1]], [o[1][0], y(o[1]), o[1][1]], [o[2][0], y(o[2]), o[2][1]], [o[3][0], y(o[3]), o[3][1]], [col[0], col[1], col[2], 0.35], [sh.end[0], y(sh.end) - 1.0, sh.end[1]]);
                for i in 0..4 {
                    let (a, c) = (o[i], o[(i + 1) % 4]);
                    let n = era_world::geom::left(era_world::geom::norm(era_world::geom::sub(c, a)));
                    let q = |p: [f32; 2], d: f32| [p[0] + n[0] * d, p[1] + n[1] * d];
                    let (r0, r1, r2, r3) = (q(a, -0.04), q(a, 0.04), q(c, 0.04), q(c, -0.04));
                    hm.quad_out([r0[0], y(a) + 0.005, r0[1]], [r1[0], y(a) + 0.005, r1[1]], [r2[0], y(c) + 0.005, r2[1]], [r3[0], y(c) + 0.005, r3[1]], col, [a[0], y(a) - 1.0, a[1]]);
                }
            }
        }
        // The building the Info card is of.
        self.inspect_outline(&mut hm, map);
        // Levelling: the ground flattened so far, as a plate at its
        // height (the ground is drawn again when the drag ends), and the
        // tool's reach around the cursor at the height it flattens to
        // (red where it can't start or reach).
        if self.free_line == Some(free_ui::FreeAct::Level)
            && let Some(p) = self.free_hover
        {
            let y = self.free_level.as_ref().map_or(map.height(p), |d| d.y);
            let dy = era_art::freeworld::draw_y(y) + 0.02;
            let f = &map.ground.height;
            let plate = [0.55, 0.38, 0.18, 0.5];
            let s = f.step * 0.5;
            for (&k, &(_, t)) in game.drag.0.iter() {
                if t >= 0.999 {
                    let c = f.pos(k % f.nx, k / f.nx);
                    hm.quad_out([c[0] - s, dy, c[1] - s], [c[0] + s, dy, c[1] - s], [c[0] + s, dy, c[1] + s], [c[0] - s, dy, c[1] + s], plate, [c[0], dy - 1.0, c[1]]);
                }
            }
            let ok = game.level_refused(p).is_none();
            let col = if ok { [1.0, 0.85, 0.45, 0.8] } else { [0.95, 0.2, 0.15, 0.8] };
            let r = era_world::earth::LEVEL_R;
            const N: usize = 40;
            let at = |a: f32, r: f32| [p[0] + r * a.cos(), p[1] + r * a.sin()];
            for i in 0..N {
                let (a0, a1) = (i as f32 / N as f32 * std::f32::consts::TAU, (i + 1) as f32 / N as f32 * std::f32::consts::TAU);
                let (o0, o1, i0, i1) = (at(a0, r), at(a1, r), at(a0, r - 0.05), at(a1, r - 0.05));
                hm.quad_out([o0[0], dy, o0[1]], [o1[0], dy, o1[1]], [i1[0], dy, i1[1]], [i0[0], dy, i0[1]], col, [p[0], dy - 1.0, p[1]]);
                if self.free_level.is_none() {
                    hm.tri_out([p[0], dy, p[1]], [i0[0], dy, i0[1]], [i1[0], dy, i1[1]], [col[0], col[1], col[2], 0.3], [p[0], dy - 1.0, p[1]]);
                }
            }
        }
        let hist_tool = self.free_service == Some(era_world::services::Service::HistoricDistrict);
        if hist_tool {
            // The district as painted so far, lightly.
            for q in game.plots.iter().filter(|q| q.historic) {
                let c = era_world::plots::centroid(&q.poly);
                let y = |v: [f32; 2]| era_art::freeworld::surface_y(map, v[0], v[1]) + 0.04;
                for w in 0..q.poly.len() {
                    let (a, b) = (q.poly[w], q.poly[(w + 1) % q.poly.len()]);
                    hm.tri_out([c[0], y(c), c[1]], [a[0], y(a), a[1]], [b[0], y(b), b[1]], [0.62, 0.26, 0.58, 0.25], [c[0], y(c) - 1.0, c[1]]);
                }
            }
        }
        let park_plot = (self.free_service == Some(era_world::services::Service::Park) || hist_tool)
            .then_some(self.free_hover)
            .flatten()
            .filter(|&p| hist_tool || game.service_at(p).is_none())
            .and_then(|p| game.plot_at(p));
        if let Some(k) = park_plot {
            let shift = godot::classes::Input::singleton().is_key_pressed(Key::SHIFT);
            let pk = &game.plots[k];
            let (st, l) = (pk.street, pk.left);
            for (j, q) in game.plots.iter().enumerate().filter(|(j, q)| if shift { q.street == st && q.left == l } else { *j == k }) {
                let col = if hist_tool {
                    // Painting in, plum; taking out, grey; can't, red.
                    let on = !pk.historic;
                    match game.plan_historic(j, on) {
                        Ok(_) if on => [0.78, 0.36, 0.74, 0.5],
                        Ok(_) => [0.55, 0.55, 0.55, 0.5],
                        Err(_) => [0.95, 0.3, 0.2, 0.45],
                    }
                } else if game.plan_green(j).is_ok() {
                    [0.3, 0.9, 0.4, 0.45]
                } else {
                    [0.95, 0.3, 0.2, 0.45]
                };
                let c = era_world::plots::centroid(&q.poly);
                let y = |v: [f32; 2]| era_art::freeworld::surface_y(map, v[0], v[1]) + 0.05;
                for w in 0..q.poly.len() {
                    let (a, b) = (q.poly[w], q.poly[(w + 1) % q.poly.len()]);
                    hm.tri_out([c[0], y(c), c[1]], [a[0], y(a), a[1]], [b[0], y(b), b[1]], col, [c[0], y(c) - 1.0, c[1]]);
                }
            }
        } else if let (Some(kind), Some(p)) = (self.free_service, self.free_hover) {
            let y = |v: [f32; 2]| era_art::freeworld::surface_y(map, v[0], v[1]) + 0.05;
            let (site, col) = match era_world::services::place_sized(game, kind, if kind == era_world::services::Service::Power { self.plant_kind() } else { game.tech_for(kind) }, self.free_size, p, None) {
                Ok((site, _)) => (Some(site), [0.3, 0.9, 0.4, 0.45]),
                // Show where it would go anyway, in red.
                Err(_) => (era_world::services::site_sized(&game.net, kind, if kind.sized() { self.free_size } else { 0 }, p, None).ok().map(|x| x.0), [0.95, 0.3, 0.2, 0.45]),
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
        } else if !matches!(self.free_line, Some(free_ui::FreeAct::Level | free_ui::FreeAct::Info))
            && let Some(p) = self.free_hover.map(|p| self.free_snap(p))
        {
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
        self.light_pools(&lit);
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

    /// The way being drawn, ending at p (snapped). A railway leaves the
    /// line it starts on along it, and joins one along it (`track`).
    fn free_curve_to(&self, p: [f32; 2]) -> Option<era_world::geom::Bez> {
        let end = self.free_snap(p);
        if self.free_way == era_world::net::Way::Rail
            && !self.free_pts.is_empty()
            && let Some(g) = &self.free
        {
            let mut pts = self.free_pts.clone();
            pts.push(end);
            return Some(era_world::track::lay_curve(&g.net, &pts));
        }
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
            // Levelling: a step every `LEVEL_STEP` along the way the
            // cursor went (a quick drag leaves no gaps). Ground it may not
            // touch is passed over; it stops when the money runs out.
            if self.free_painting
                && let Some(p) = self.pick_free(mm.get_position())
                && let (Some(g), Some(d)) = (free_mut!(self), self.free_level.as_mut())
                && !d.broke
            {
                let last = *d.pts.last().unwrap();
                let gap = era_world::geom::dist(p, last);
                let mut broke = None;
                if gap >= LEVEL_STEP {
                    let n = (gap / LEVEL_STEP).ceil() as usize;
                    for k in 1..=n {
                        let q = era_world::geom::lerp(last, p, k as f32 / n as f32);
                        match g.level_ground(q, d.y) {
                            Ok(c) => d.spent += c,
                            Err(why) if why.starts_with("Not enough money") => {
                                d.broke = true;
                                broke = Some(why);
                                break;
                            }
                            Err(_) => {}
                        }
                        d.pts.push(q);
                    }
                }
                if let Some(why) = broke {
                    self.synth.play(sound::Sfx::Denied);
                    self.show_toast(&why);
                }
            }
            // And parks.
            if self.free_painting
                && self.free_service == Some(era_world::services::Service::Park)
                && let Some(p) = self.pick_free(mm.get_position())
                && let Some(g) = free_mut!(self)
                && let Some(k) = g.plot_at(p)
            {
                let _ = g.make_green(k);
            }
            if self.free_painting
                && let Some(zone) = self.free_zone
                && let Some(p) = self.pick_free(mm.get_position())
                && let Some(g) = free_mut!(self)
                && let Some(k) = g.plot_at(p)
            {
                g.zone_plot(k, zone);
            }
            if self.free_painting
                && self.free_service == Some(era_world::services::Service::HistoricDistrict)
                && let Some(p) = self.pick_free(mm.get_position())
                && let Some(g) = free_mut!(self)
                && let Some(k) = g.plot_at(p)
            {
                let _ = g.paint_historic(k, self.free_hist_on);
            }
            return false;
        }
        if let Ok(k) = event.clone().try_cast::<InputEventKey>() {
            if !k.is_pressed() || k.is_echo() {
                return false;
            }
            // Alt + overlay letter: toggle that overlay directly.
            if k.is_alt_pressed()
                && let Some(&(o, _, _)) = Overlay::LIST.iter().find(|o| o.1 != ' ' && o.1 as i32 == k.get_keycode().ord())
            {
                self.free_overlay = if self.free_overlay == o { Overlay::None } else { o };
                self.say_overlay();
                return true;
            }
            // Category hotkeys 1–7: open submenu drawer (or cycle unlocked tools within it).
            if !k.is_ctrl_pressed() && !k.is_alt_pressed() {
                let cat = match k.get_keycode() {
                    Key::KEY_1 => Some(free_ui::DockCat::Roads),
                    Key::KEY_2 => Some(free_ui::DockCat::Zones),
                    Key::KEY_3 => Some(free_ui::DockCat::Transit),
                    Key::KEY_4 => Some(free_ui::DockCat::Utilities),
                    Key::KEY_5 => Some(free_ui::DockCat::Services),
                    Key::KEY_6 => Some(free_ui::DockCat::Landmarks),
                    Key::KEY_7 => Some(free_ui::DockCat::Land),
                    _ => None,
                };
                if let Some(cat) = cat {
                    self.press_category_key(cat, k.is_shift_pressed());
                    return true;
                }
            }
            let plain = !k.is_ctrl_pressed() && !k.is_alt_pressed();
            match k.get_keycode() {
                Key::I if plain => self.select_inspect(),
                Key::X if plain => {
                    self.free_open_cat = None;
                    if self.free_dozer {
                        self.select_act(free_ui::FreeAct::Info);
                    } else {
                        self.select_act(free_ui::FreeAct::Dozer);
                    }
                }
                Key::U if plain => {
                    self.free_open_cat = Some(free_ui::DockCat::Zones);
                    self.select_act(free_ui::FreeAct::Zone(None));
                }
                Key::R if plain => self.press_variant_key(),
                Key::V if plain && !k.is_shift_pressed() && matches!(self.free_act_now(), free_ui::FreeAct::Way(_)) => {
                    self.cycle_bridge_kind(false);
                }
                Key::T if plain && matches!(self.free_act_now(), free_ui::FreeAct::Way(_)) => {
                    self.on_toggle_tunnel();
                }
                Key::G if plain && self.free.as_ref().is_none_or(|g| g.offers.open.is_none()) => {
                    if matches!(self.free_act_now(), free_ui::FreeAct::Way(w) if w.is_road() && w != Way::Expressway) {
                        self.free_deep = !self.free_deep;
                        self.show_toast(if self.free_deep {
                            "Deep plots on (G): new lanes & streets get deeper back yards"
                        } else {
                            "Deep plots off (G): standard shallow plots"
                        });
                    }
                }
                Key::M if plain && self.free_line == Some(free_ui::FreeAct::Kerb) => {
                    if self.free.as_ref().is_some_and(|g| g.year() < era_world::kerb::METER_YEAR) {
                        self.show_toast(&format!("Parking meters arrive in {}", era_world::kerb::METER_YEAR));
                    } else {
                        self.free_kerb_meters = !self.free_kerb_meters;
                        self.show_toast(if self.free_kerb_meters {
                            "Meters on (M): street parking collects meter revenue"
                        } else {
                            "Meters off (M): free street parking"
                        });
                    }
                }
                Key::O if plain => {
                    let list = Overlay::LIST;
                    let now = list.iter().position(|o| o.0 == self.free_overlay);
                    let n = list.len() as i32 + 1;
                    let cur = now.map(|i| i as i32 + 1).unwrap_or(0);
                    let next = (cur + if k.is_shift_pressed() { n - 1 } else { 1 }) % n;
                    self.free_overlay = if next == 0 { Overlay::None } else { list[(next - 1) as usize].0 };
                    self.say_overlay();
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
                // A purchase of land dragged out: bought on letting go.
                if let Some(a) = self.free_land_from.take()
                    && self.free_line == Some(free_ui::FreeAct::Land)
                {
                    let b = self.pick_free(mb.get_position()).or(self.free_hover).unwrap_or(a);
                    match free_mut!(self).map(|g| g.buy_land(a, b)) {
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
                // A city park dragged out: laid out on letting go.
                if let Some(a) = self.free_park_from.take()
                    && let Some(kind) = self.free_service.filter(|&s| era_world::parks::is_area(s))
                {
                    let b = self.pick_free(mb.get_position()).or(self.free_hover).unwrap_or(a);
                    match free_mut!(self).map(|g| g.build_area(kind, a, b)) {
                        Some(Ok(plan)) => {
                            self.synth.play(sound::Sfx::Plant);
                            self.show_toast(&plan.text());
                        }
                        Some(Err(why)) => {
                            self.synth.play(sound::Sfx::Denied);
                            self.show_toast(&why);
                        }
                        None => {}
                    }
                    return true;
                }
                // A levelling drag ends: the ground drawn again, the plots
                // laid out on it again.
                if let Some(d) = self.free_level.take() {
                    if let Some(g) = free_mut!(self) {
                        g.levelled();
                    }
                    if d.spent >= 0.5 {
                        self.show_toast(&format!("Levelled, ${:.0}", d.spent));
                    }
                }
                return true;
            }
            // Clicking directly on a floating need badge opens that building's Info card.
            if self.free_pts.is_empty()
                && !self.free_painting
                && !self.free_dozer
                && !matches!(self.free_line, Some(free_ui::FreeAct::Land | free_ui::FreeAct::Level | free_ui::FreeAct::RoadIn))
                && let Some(cam) = self.camera.as_ref()
            {
                let click_pos = mb.get_position();
                let mut best: Option<(f32, [f32; 2])> = None;
                for &(pos3, target_2d) in &self.need_shown {
                    if cam.is_position_behind(pos3) {
                        continue;
                    }
                    let d = cam.unproject_position(pos3).distance_to(click_pos);
                    if d <= 18.0 && best.is_none_or(|b| d < b.0) {
                        best = Some((d, target_2d));
                    }
                }
                if let Some((_, target_2d)) = best {
                    self.open_inspect(target_2d);
                    return true;
                }
            }
            let Some(p) = self.pick_free(mb.get_position()) else { return true };
            if self.free_service == Some(era_world::services::Service::HistoricDistrict)
                && let Some(g) = free_mut!(self)
            {
                // A historic district is painted over plots: one, a drag,
                // or a whole side of the street; begun on a painted plot,
                // they come out again.
                match g.plot_at(p) {
                    Some(k) => {
                        let on = !g.plots[k].historic;
                        self.free_hist_on = on;
                        self.free_painting = true;
                        let r = if mb.is_shift_pressed() {
                            let (n, cost) = g.historic_side(k, on);
                            if n > 0 { Ok(format!("{n} plots {}, ${cost:.0}", if on { "painted in" } else { "taken out" })) } else { g.plan_historic(k, on).map(|_| String::new()) }
                        } else {
                            g.paint_historic(k, on).map(|_| String::new())
                        };
                        match r {
                            Ok(t) => {
                                self.synth.play(sound::Sfx::Build);
                                if !t.is_empty() {
                                    self.show_toast(&t);
                                }
                            }
                            Err(why) => {
                                self.synth.play(sound::Sfx::Denied);
                                self.show_toast(&why);
                            }
                        }
                    }
                    None => {
                        self.synth.play(sound::Sfx::Denied);
                        self.show_toast("Historic districts are painted over plots");
                    }
                }
                return true;
            }
            if self.free_service.is_some_and(era_world::parks::is_area) {
                // Dragged out from here; laid out on letting go.
                self.free_park_from = Some(p);
                return true;
            }
            if self.free_service == Some(era_world::services::Service::Park)
                && let Some(g) = free_mut!(self)
                && g.service_at(p).is_none()
            {
                // Parks go on plots: one, a drag over several, or a whole
                // side of the street.
                match g.plot_at(p) {
                    Some(k) if mb.is_shift_pressed() => {
                        let (n, cost) = g.green_side(k);
                        self.synth.play(if n > 0 { sound::Sfx::Plant } else { sound::Sfx::Denied });
                        if n > 0 {
                            self.show_toast(&format!("{n} plots of park, ${cost:.0}"));
                        }
                    }
                    Some(k) => match g.make_green(k) {
                        Ok(_) => {
                            self.synth.play(sound::Sfx::Plant);
                            self.free_painting = true;
                        }
                        Err(why) => {
                            self.synth.play(sound::Sfx::Denied);
                            self.show_toast(&why);
                            self.free_painting = true;
                        }
                    },
                    None => {
                        self.synth.play(sound::Sfx::Denied);
                        self.show_toast("Parks go on plots");
                    }
                }
                return true;
            }
            if self.free_service == Some(era_world::services::Service::Power) {
                let kind = self.plant_kind();
                let g = free_mut!(self).unwrap();
                // On the electric company's plant: buy it out. On one of the
                // town's: what it's doing. Elsewhere: build.
                let r = match g.service_at(p).filter(|&k| g.services[k].kind == era_world::services::Service::Power) {
                    Some(k) if g.services[k].private => g.buy_out(k).map(|c| (c, "Bought out the electric company".to_string())),
                    Some(k) => Err(g.plant_info(k)),
                    None => g.build_plant(kind, p).map(|c| (c, era_world::power::PLANTS[kind as usize].name.to_string())),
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
            if let Some(kind) = self.free_service {
                let size = if kind.sized() { self.free_size } else { 0 };
                let g = free_mut!(self).unwrap();
                // A service's tool on one of its own refits it.
                let on = g.service_at(p).filter(|&k| g.services[k].kind == kind);
                let r = match on {
                    Some(k) => g.modernise(k),
                    None => g.build_sized(kind, size, p).map(|c| (c, kind.name_of(size))),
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
                let g = free_mut!(self).unwrap();
                match g.plot_at(p) {
                    Some(k) if mb.is_shift_pressed() => {
                        let (n, cost) = g.zone_side(k, zone);
                        let sfx = if zone == Some(era_world::plots::Zone::Farm) { sound::Sfx::Plant } else { sound::Sfx::Build };
                        self.synth.play(if n > 0 { sfx } else { sound::Sfx::Denied });
                        if n > 0 {
                            self.show_toast(&if cost > 0.0 { format!("{n} plots, ${cost:.0}") } else { format!("{n} plots") });
                        }
                    }
                    Some(k) => {
                        let done = g.zone_plot(k, zone).is_some();
                        let sfx = if zone == Some(era_world::plots::Zone::Farm) { sound::Sfx::Plant } else { sound::Sfx::Build };
                        self.synth.play(if done { sfx } else { sound::Sfx::Denied });
                        self.free_painting = true;
                    }
                    None => self.synth.play(sound::Sfx::Denied),
                }
                return true;
            }
            match self.free_line {
                Some(free_ui::FreeAct::Bus) => {
                    match free_mut!(self).map(|g| g.toggle_bus(p)) {
                        Some(Ok(_)) => self.synth.play(sound::Sfx::BusBell),
                        Some(Err(why)) => {
                            self.synth.play(sound::Sfx::Denied);
                            self.show_toast(&why);
                        }
                        None => {}
                    }
                    return true;
                }
                Some(free_ui::FreeAct::Sewer) => {
                    // On a stretch with a sewer under it, the tool digs it
                    // up again.
                    let dig = self.free.as_ref().is_some_and(|g| g.sewer_at(p).is_some());
                    if dig {
                        match free_mut!(self).map(|g| g.dig_sewer(p)) {
                            Some(Ok(saved)) => {
                                self.synth.play(sound::Sfx::Bulldoze);
                                self.show_toast(&format!("Sewer dug up: ${saved:.0} a month less upkeep"));
                            }
                            Some(Err(why)) => {
                                self.synth.play(sound::Sfx::Denied);
                                self.show_toast(&why);
                            }
                            None => {}
                        }
                        return true;
                    }
                    match free_mut!(self).map(|g| g.lay_sewer(p)) {
                        Some(Ok(_)) => self.synth.play(sound::Sfx::Build),
                        Some(Err(why)) => {
                            self.synth.play(sound::Sfx::Denied);
                            self.show_toast(&why);
                        }
                        None => {}
                    }
                    return true;
                }
                Some(free_ui::FreeAct::Widen) => {
                    match free_mut!(self).map(|g| g.widen(p)) {
                        Some(Ok((to, cost))) => {
                            self.synth.play(sound::Sfx::Build);
                            self.show_toast(&format!("Widened to {} {}, ${cost:.0}", if to == era_world::net::Way::Avenue { "an" } else { "a" }, to.name().to_lowercase()));
                        }
                        Some(Err(why)) => {
                            self.synth.play(sound::Sfx::Denied);
                            self.show_toast(&why);
                        }
                        None => {}
                    }
                    return true;
                }
                Some(free_ui::FreeAct::Kerb) => {
                    let (style, meters) = (self.free_kerb_style, self.free_kerb_meters);
                    match free_mut!(self).map(|g| g.lay_kerb(p, style, mb.is_shift_pressed(), meters)) {
                        Some(Ok(plan)) => {
                            self.synth.play(if plan.take_up { sound::Sfx::Bulldoze } else { sound::Sfx::Pave });
                            let what = if plan.take_up {
                                if plan.kerb.on() { "Parking taken up on that side".to_string() } else { "Parking taken up".to_string() }
                            } else {
                                let d = plan.kerb.describe();
                                format!("{}{}: {} spaces, ${:.0}", d[..1].to_uppercase(), &d[1..], plan.kerb.spaces, plan.cost)
                            };
                            self.show_toast(&what);
                        }
                        Some(Err(why)) => {
                            self.synth.play(sound::Sfx::Denied);
                            self.show_toast(&why);
                        }
                        None => {}
                    }
                    return true;
                }
                Some(free_ui::FreeAct::Pave) => {
                    match free_mut!(self).map(|g| g.pave(p)) {
                        Some(Ok((cost, what))) => {
                            self.synth.play(sound::Sfx::Pave);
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
                Some(free_ui::FreeAct::Info) => {
                    self.open_inspect(p);
                    return true;
                }
                Some(free_ui::FreeAct::Level) => {
                    let Some(g) = free_mut!(self) else { return true };
                    // (Finishing a drag whose button came up unseen.)
                    g.levelled();
                    let y = g.map.height(p);
                    match g.level_ground(p, y) {
                        Ok(cost) => {
                            self.synth.play(sound::Sfx::Bulldoze);
                            self.free_level = Some(LevelDrag { y, pts: vec![p], spent: cost, broke: false });
                            self.free_painting = true;
                        }
                        Err(why) => {
                            self.synth.play(sound::Sfx::Denied);
                            self.show_toast(&why);
                        }
                    }
                    return true;
                }
                Some(free_ui::FreeAct::RoadIn) => {
                    match free_mut!(self).map(|g| g.ask_road_in(p)) {
                        Some(Ok(share)) => {
                            self.synth.play(sound::Sfx::Build);
                            let msg = self.free.as_ref().and_then(|g| g.log.last().cloned()).unwrap_or_else(|| format!("Asked the county for a road in, ${share:.0}"));
                            self.show_toast(&msg);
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
                    // Dragged out from here; bought on letting go.
                    self.free_land_from = Some(p);
                    return true;
                }
                Some(free_ui::FreeAct::Levee) => {
                    if let Some(&a) = self.free_pts.first() {
                        match free_mut!(self).map(|g| g.build_levee(a, p)) {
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
            if self.laying_shed() {
                match free_mut!(self).map(|g| g.build_shed(p)) {
                    Some(Ok(_)) => self.synth.play(sound::Sfx::Rail),
                    Some(Err(why)) => {
                        self.synth.play(sound::Sfx::Denied);
                        self.show_toast(&why);
                    }
                    None => {}
                }
                return true;
            }
            if self.laying_loop() {
                match free_mut!(self).map(|g| g.build_loop(p)) {
                    Some(Ok(_)) => self.synth.play(sound::Sfx::Rail),
                    Some(Err(why)) => {
                        self.synth.play(sound::Sfx::Denied);
                        self.show_toast(&why);
                    }
                    None => {}
                }
                return true;
            }
            if self.free_parking {
                let r = free_mut!(self).map(|g| match g.plot_at(p) {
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
                match free_mut!(self).map(|g| g.toggle_tram(p)) {
                    Some(Ok(_)) => self.synth.play(sound::Sfx::Rail),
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
                let gone = free_mut!(self).and_then(|g| g.bulldoze_at(p));
                self.synth.play(if gone.is_some() { sound::Sfx::Bulldoze } else { sound::Sfx::Denied });
                return true;
            }
            let p = self.free_snap(p);
            if self.free_pts.is_empty() {
                self.free_pts.push(p);
            } else if mb.is_shift_pressed() && self.free_pts.len() == 1 {
                self.free_pts.push(p);
            } else if let Some(b) = self.free_curve_to(p) {
                let (way, opts) = (self.free_way, self.free_way_opts());
                let plan = free_mut!(self).map(|g| g.build_way_opts(&b, way, opts)).unwrap_or_default();
                match plan.problem {
                    None => {
                        self.synth.play(if way == era_world::net::Way::Rail { sound::Sfx::Rail } else { sound::Sfx::Pave });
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
        self.show_game_over();
        let Some(g) = self.free.as_ref() else { return };
        // A new era: the title card comes up and the UI changes its skin.
        if ui_era(g.year()) != self.ui_era && self.era_card_t.is_none() {
            self.era_card_t = Some(0.0);
        }
        // The cursor's preview, beside it: what a click here would do, and
        // what stands here.
        let mut tip = String::new();
        if let (Some(m), Some(p)) = (self.free.as_ref().map(|g| &g.map), self.free_hover) {
            {
                let what = match m.water.kind_at(p) {
                    Some(era_world::water::WaterKind::Sea) => "the sea",
                    Some(era_world::water::WaterKind::River) => "the river",
                    Some(era_world::water::WaterKind::Lake) => "a lake",
                    None if m.wet(p) => "water",
                    None if m.ground.woods.sample(p) > 0.4 => "woods",
                    None => "open land",
                };
                let place = format!("{what} at {:.1}, {:.1}; height {:.2}, slope {:.0}%", p[0] - m.valley().0[0], p[1] - m.valley().0[1], m.height(p) - era_world::water::SHORE, m.ground.slope(p) * 100.0);
                let g = self.free.as_ref().unwrap();
                let tool = if self.free_dozer {
                    match g.bulldoze_preview(p) {
                        Some((what, salvage, loss)) => {
                            let mut t = format!("Bulldoze (X): {what}");
                            if salvage >= 0.5 {
                                t += &format!(", ${salvage:.0} back");
                            }
                            if let Some(l) = loss.text() {
                                t += &format!("\n{l}");
                            }
                            t
                        }
                        None if !g.owns(p) => "Bulldoze (X): the town doesn't own this land".to_string(),
                        None => "Bulldoze (X)".to_string(),
                    }
                } else if self.free_line == Some(free_ui::FreeAct::Info) {
                    let what = g.service_at(p).map(|k| g.services[k].name()).or_else(|| g.plot_at(p).map(|k| g.plots[k].building.map_or("Empty plot", |b| b.name())));
                    match (what, g.road_at(p)) {
                        (Some(what), _) => format!("{what} — click to inspect"),
                        (None, Some(s)) => format!("{} — click to inspect traffic", g.net.segs[s].way.name()),
                        (None, None) => String::new(),
                    }
                } else if self.free_line == Some(free_ui::FreeAct::Level) {
                    let y = self.free_level.as_ref().map_or(m.height(p), |d| d.y);
                    let what = match g.plan_level(p, y) {
                        Ok(l) if l.cost >= 0.5 => format!("flat at height {:.2} here, ${:.0}", y - era_world::water::SHORE, l.cost),
                        Ok(_) => format!("level at height {:.2} here", y - era_world::water::SHORE),
                        Err(why) => why,
                    };
                    let how = if self.free_level.is_some() { "" } else { "; drag to flatten the ground to this height" };
                    format!("Level ground: {what}{how}")
                } else if self.free_line == Some(free_ui::FreeAct::RoadIn) {
                    let what = match g.plan_road_in(p) {
                        Ok(pl) => format!(
                            "a lane in from the map's edge{}, ${:.0} (the town's quarter of ${:.0}), open in {}",
                            if pl.bridge > 0.0 { " with a bridge" } else { "" },
                            pl.share,
                            pl.cost,
                            era_world::calendar::months_text(pl.weeks)
                        ),
                        Err(why) => why,
                    };
                    let asked: Vec<String> = g.roads_in.asked.iter().map(|a| format!("one to {} opens {}", g.place_name(a.to), era_world::finance::month_name(a.opens))).collect();
                    let asked = if asked.is_empty() { String::new() } else { format!("\nBeing laid: {}", asked.join("; ")) };
                    format!("Road in: {what}{asked}")
                } else if self.free_line == Some(free_ui::FreeAct::Land) {
                    let most = g.land_allowance();
                    let what = match self.free_land_from {
                        Some(a) => {
                            let plan = g.plan_land(a, p);
                            let w = plan.rect[1][0] - plan.rect[0][0];
                            let h = plan.rect[1][1] - plan.rect[0][1];
                            let size = format!("{:.0} by {:.0}, {:.0}% of a whole purchase", w, h, 100.0 * plan.new_area / most);
                            match plan.problem {
                                None => format!("{size}: ${:.0}; let go to buy", plan.cost),
                                Some(why) => format!("{size}: {why}"),
                            }
                        }
                        None => format!("drag from the town's land out over the land to buy (up to {:.0} square units new; ${:.0} for all of it)", most, g.land_cost()),
                    };
                    let left = match g.land_left() {
                        Some(n) => format!("; {n} more allowed this era"),
                        None => String::new(),
                    };
                    format!("Buy land: {what}{left}")
                } else if self.free_line == Some(free_ui::FreeAct::Widen) {
                    let what = match g.plan_widen(p) {
                        Ok(w) => {
                            let mut t = format!("{} to {}, ${:.0}, ${:.0} a month more", w.from.name(), w.to.name().to_lowercase(), w.cost, w.upkeep);
                            if let Some(l) = w.loss.text() {
                                t += &format!("\n{l}");
                            }
                            t
                        }
                        Err(why) => why,
                    };
                    format!("Widen road: {what}")
                } else if self.free_line == Some(free_ui::FreeAct::Kerb) {
                    let shift = godot::classes::Input::singleton().is_key_pressed(Key::SHIFT);
                    let what = match g.plan_kerb(p, self.free_kerb_style, shift, self.free_kerb_meters) {
                        Ok(plan) => plan.text(),
                        Err(why) => why,
                    };
                    let meters = if g.year() < era_world::kerb::METER_YEAR {
                        String::new()
                    } else if self.free_kerb_meters {
                        ", metered (M: off)".into()
                    } else {
                        ", free (M: metered)".into()
                    };
                    format!("Street parking (R: {}{meters}; Shift-click both sides):\n{what}", self.free_kerb_style.name().to_lowercase())
                } else if self.free_line == Some(free_ui::FreeAct::Pave) {
                    let what = match g.plan_pave(p) {
                        Ok((_, surf, cost)) => format!("{} for ${cost:.0}", era_world::modern::SURFACE_NAMES[surf as usize]),
                        Err(why) => why,
                    };
                    let (bad, all) = g.unpaved();
                    format!("Pave road: {what}; {:.0}% of streets behind", if all > 0.0 { bad * 100.0 / all } else { 0.0 })
                } else if self.free_line == Some(free_ui::FreeAct::Bus) {
                    let what = match g.plan_bus(p) {
                        Ok((s, lay, cost)) => {
                            let r = g.net.segs[s].riders;
                            if lay { format!("start bus route here, ${cost:.0}") } else { format!("{:.0} ride here a month; end bus route, ${cost:.0}", era_world::calendar::a_month(r as f64)) }
                        }
                        Err(why) => why,
                    };
                    format!("Bus line: {what}")
                } else if self.free_line == Some(free_ui::FreeAct::Sewer) {
                    let what = if g.sewer_at(p).is_some() {
                        match g.plan_dig_sewer(p) {
                            Ok((_, saved)) => format!("click to dig up the sewer here (${saved:.0} a month less upkeep)"),
                            Err(why) => why,
                        }
                    } else {
                        match g.plan_sewer(p) {
                            Ok((_, cost)) => format!("${cost:.0}, ${:.2} a unit a month", era_world::utilities::SEWER_UPKEEP),
                            Err(why) => why,
                        }
                    };
                    format!("Sewer pipe: {what}")
                } else if self.free_line == Some(free_ui::FreeAct::Levee) {
                    let what = match self.free_pts.first() {
                        Some(&a) => match g.plan_levee(a, p) {
                            Ok(cost) => format!("{:.1} long, ${cost:.0}", era_world::geom::dist(a, p)),
                            Err(why) => why,
                        },
                        None => "click to start it on the bank".into(),
                    };
                    format!("Levee: {what}")
                } else if self.laying_loop() {
                    let pl = g.plan_loop(p);
                    let what = match pl.problem {
                        Some(why) => why,
                        None => {
                            let mut x = format!("${:.0}, ${:.0} a month: a train stops short of it, and its engine runs round", pl.cost, era_world::calendar::a_month(g.plan_upkeep(&pl.net, &pl.segs)));
                            if let Some(l) = pl.loss.text() {
                                x += &format!("\n{l}");
                            }
                            x
                        }
                    };
                    format!("Run-round loop: {what}")
                } else if self.laying_shed() {
                    let pl = g.plan_shed(p);
                    let what = match pl.problem {
                        Some(why) => why,
                        None => format!("${:.0}, ${:.0} a month: a train runs in, is turned while the doors are shut, and comes out engine first", pl.cost, era_world::loops::SHED_UPKEEP),
                    };
                    format!("Engine shed: {what}")
                } else if self.free_parking {
                    let what = match g.plot_at(p).ok_or("Parking lots go on plots".to_string()).and_then(|k| g.plan_parking(k)) {
                        Ok(cost) => format!("${cost:.0}, ${:.1} a month; serves workplaces within {:.0} units", era_world::plots::PARKING_UPKEEP, era_world::plots::PARKING_REACH),
                        Err(why) => why,
                    };
                    format!("Parking lot: {what}")
                } else if self.free_tram {
                    let what = match g.plan_tram(p) {
                        Ok((s, lay, cost)) => {
                            let r = g.net.segs[s].riders;
                            if lay { format!("lay track here, ${cost:.0}") } else { format!("{:.0} ride here a month; take the track up, ${cost:.0}", era_world::calendar::a_month(r as f64)) }
                        }
                        Err(why) => why,
                    };
                    format!("Streetcar: {what}")
                } else if self.free_service == Some(era_world::services::Service::HistoricDistrict) {
                    let what = match g.plot_at(p) {
                        Some(k) => {
                            let pk = &g.plots[k];
                            let on = !pk.historic;
                            let age = match pk.building {
                                Some(b) if b.ruin => "a ruin".to_string(),
                                Some(b) if b.age_weeks >= era_world::civic::HISTORIC_AGE => format!("built {} years ago: it would be kept", b.age_weeks / era_world::calendar::WEEKS),
                                Some(b) => format!("built {} years ago: kept once it's {}", b.age_weeks / era_world::calendar::WEEKS, era_world::civic::HISTORIC_AGE / era_world::calendar::WEEKS),
                                None => "nothing built".to_string(),
                            };
                            match g.plan_historic(k, on) {
                                Ok(cost) if on => format!("${cost:.0} to paint in ({age}). Drag to paint, shift-click a whole side"),
                                Ok(_) => format!("in the district ({age}); click to take it out, drag for more"),
                                Err(why) => why,
                            }
                        }
                        None => "Historic districts are painted over plots".into(),
                    };
                    format!("Historic district: {what}; {} old buildings kept, ${:.0} a month in grants", g.historic_kept(), g.historic_kept() as f64 * era_world::civic::HISTORIC_GRANT)
                } else if let Some(kind) = self.free_service.filter(|&s| era_world::parks::is_area(s)) {
                    let what = match self.free_park_from {
                        Some(a) => match g.plan_area(kind, a, p) {
                            Ok(plan) => {
                                let up = era_world::calendar::weekly(plan.site.upkeep() * g.civic_upkeep(kind));
                                format!("{}; ${:.0} a month; reaches {:.0} units round it. Let go to lay it out", plan.text(), era_world::calendar::a_month(up), era_world::parks::edge_reach(kind, plan.site.area()))
                            }
                            Err(why) => why,
                        },
                        None => {
                            let (lo, hi) = era_world::parks::sides(kind);
                            format!("drag from beside a road out over open ground or whole blocks ({lo:.0} to {hi:.0} units a side): its front lies along that road, and roads inside it close at its edge. {}", era_world::parks::about(kind))
                        }
                    };
                    format!("{} (R: next kind): {what}", kind.name())
                } else if self.free_service == Some(era_world::services::Service::Park) && g.service_at(p).is_none() {
                    let what = match g.plot_at(p).ok_or("Parks go on plots".to_string()).and_then(|k| g.plan_green(k).map(|c| (k, c))) {
                        Ok((k, cost)) => {
                            let a = g.plots[k].area() as f64;
                            let up = era_world::calendar::weekly(a * era_world::plots::GREEN_UPKEEP * era_world::modern::TECH_UPKEEP[g.tech_for(era_world::services::Service::Park).min(era_world::modern::TOP_TECH) as usize]);
                            format!("${cost:.0}, ${:.1} a month; lifts the plots within {:.0} units, and further with parks beside it. Drag to paint, shift-click a whole side", era_world::calendar::a_month(up), era_world::plots::green_reach(a as f32))
                        }
                        Err(why) => why,
                    };
                    format!("Park (R: next kind): {what}")
                } else if self.free_service == Some(era_world::services::Service::Power) {
                    let kind = self.plant_kind();
                    let pk = era_world::power::PLANTS[kind as usize];
                    let on = g.service_at(p).filter(|&k| g.services[k].kind == era_world::services::Service::Power);
                    let what = match on {
                        Some(k) if g.services[k].private => match g.plan_buyout(k) {
                            Ok(c) => format!("click to buy out the electric company, ${c:.0}"),
                            Err(why) => why,
                        },
                        Some(_) => "the town's own plant".to_string(),
                        None => match era_world::services::place_as(g, era_world::services::Service::Power, kind, p) {
                            Ok((_, cost)) => {
                                let smoke = if pk.smoke > 0.3 { "; smoky" } else if pk.smoke > 0.0 { "; a little smoke" } else { "" };
                                let reach = era_world::power::plant_reach(g.year_f(), kind);
                                format!("${cost:.0}; makes {:.0} units (the town draws {:.0} now), reaches {:.0}u along roads; ${:.0} a month and fuel, paid back in power sold{smoke}", pk.capacity, g.power.load, reach, pk.fixed)
                            }
                            Err(why) => why,
                        },
                    };
                    let more = if g.plant_kinds().len() > 1 { " (R: next type)" } else { "" };
                    format!("{}{more}: {what}", pk.name)
                } else if let Some(kind) = self.free_service {
                    let what = match era_world::services::place_sized(g, kind, g.tech_for(kind), self.free_size, p, None) {
                        Ok((site, cost)) => format!("${cost:.0}, ${:.0} a month{}", site.upkeep(), site.serves_note()),
                        Err(why) => why,
                    };
                    let more = if kind.sized() { " (R: change size)" } else { "" };
                    format!("{}{more}: {what}", kind.name_of(self.free_size))
                } else if let Some(z) = self.free_zone {
                    let what = z.map(|z| z.name()).unwrap_or("Unzone");
                    format!("{what}: click a plot, drag to paint, shift-click a whole side")
                } else {
                    let plan = self.free_curve().map(|b| g.plan_way_opts(&b, self.free_way, self.free_way_opts()));
                    let what = match plan {
                        Some((pl, net, segs)) => match pl.problem {
                            Some(why) => format!(": {why}"),
                            None => {
                                let mut x = format!(": {:.1} long, ${:.0}, ${:.0} a month", pl.length, pl.cost, era_world::calendar::a_month(g.plan_upkeep(&net, &segs)));
                                // The plots it would make (shown on the map).
                                match self.free_road_plots.plots.len() {
                                    0 => {}
                                    1 => x += ", 1 new plot",
                                    n => x += &format!(", {n} new plots"),
                                }
                                if pl.bridge > 0.0 {
                                    x += &format!(", {:.1} {} bridge ({:.1} high)", pl.bridge, pl.bridge_kind.name().to_lowercase(), pl.bridge_height);
                                }
                                if pl.deck > 0.0 {
                                    x += &format!(", {:.1} {} deck", pl.deck, pl.bridge_kind.name().to_lowercase());
                                }
                                if pl.tunnel > 0.0 {
                                    x += &format!(", {:.1} tunnel", pl.tunnel);
                                }
                                // Its cuttings and embankments (in the price).
                                let earth = pl.earth as f64 * era_world::earth::EARTH_COST * era_world::net::price_index(g.year());
                                if earth >= 1.0 {
                                    x += &format!(", ${earth:.0} of it earthwork");
                                }
                                if let Some(l) = g.way_loss(&net, &segs).text() {
                                    x += &format!("\n{l}");
                                }
                                x
                            }
                        },
                        None => " (click to start, shift-click to bend)".into(),
                    };
                    let deep = self.free_deep && self.free_way.is_road() && self.free_way != era_world::net::Way::Expressway;
                    let br_tag = if self.free_bridge != era_world::net::BridgeKind::Auto { format!(", {}", self.free_bridge.name().to_lowercase()) } else { String::new() };
                    let tun_tag = if self.free_tunnel { ", tunnel" } else { "" };
                    format!("{}{}{}{br_tag}{tun_tag}{what}", self.free_way.name(), if self.free_raised { ", raised" } else { "" }, if deep { ", deep plots" } else { "" })
                };
                // What stands here, if anything.
                let here = if let Some(k) = g.service_at(p) {
                    g.site_summary(k)
                } else if let Some(k) = g.plot_at(p) {
                    g.plot_info(k)
                } else {
                    place
                };
                let drawing = !self.free_pts.is_empty();
                let way_tool = self.free_service.is_none() && self.free_zone.is_none() && self.free_line.is_none() && !self.free_parking && !self.free_tram && !self.free_dozer && !self.laying_loop() && !self.laying_shed();
                if self.free_zone.is_none() && (drawing || !way_tool) && tool != "Bulldoze (X)" {
                    tip = tool.clone();
                }
                // Over a building, its first line (the Look tool's card
                // has the rest).
                let over = g.service_at(p).is_some() || g.plot_at(p).is_some_and(|k| g.plots[k].building.is_some());
                if over
                    && !drawing
                    && let Some(first) = here.lines().next()
                {
                    if !tip.is_empty() {
                        tip.push('\n');
                    }
                    tip += first;
                }
            }
        }

        let g = self.free.as_ref().unwrap();
        let budget = budget_text(g);
        let (date_txt, money_txt, metrics_txt) = self.free_top_parts().unwrap_or_default();
        let net = g.town.stats.income - g.town.stats.expenses;
        let alarm = if g.credit.collapsed.is_some() || g.credit.receivership || g.credit.notice_until.is_some() { 3 } else if g.money < 0.0 { 2 } else if g.months_to_broke().is_some_and(|m| m < 24.0) { 1 } else { 0 };
        let pal = palette(self.ui_era.min(5));
        let vw = self.base().get_viewport().map(|v| v.get_visible_rect().size.x).unwrap_or(1600.0);
        if let Some(d) = self.top_date.as_mut() {
            if d.get_text().to_string() != date_txt {
                d.set_text(&date_txt);
            }
        }
        if let Some(m) = self.top_money_btn.as_mut() {
            if m.get_text().to_string() != money_txt {
                m.set_text(&money_txt);
            }
            let flash = alarm == 3 && (self.clock * 2.0).fract() < 0.5;
            let c = match alarm {
                0 if net < -0.5 => pal.warn,
                0 => pal.text,
                1 => pal.warn,
                _ if flash => pal.text,
                _ => pal.danger,
            };
            m.add_theme_color_override("font_color", c);
            m.add_theme_color_override("font_hover_color", c);
        }
        if let Some(l) = self.hud.as_mut() {
            let reserved = self.top_buttons.as_ref().map(|b| b.get_size().x).unwrap_or(320.0)
                + self.top_date.as_ref().map(|d| d.get_size().x).unwrap_or(200.0)
                + self.top_money_btn.as_ref().map(|m| m.get_size().x).unwrap_or(220.0)
                + 150.0;
            let text = fit_lines(l, &metrics_txt, (vw - reserved).max(160.0));
            l.set_text(&text);
            let flash = alarm == 3 && (self.clock * 2.0).fract() < 0.5;
            let c = match alarm {
                0 => pal.text,
                1 => pal.warn,
                _ if flash => pal.text,
                _ => pal.danger,
            };
            l.add_theme_color_override("font_color", c);
        }
        let dept_labels: [String; 4] = {
            let g = self.free.as_ref().unwrap();
            era_world::finance::Dept::ALL.map(|d| format!("{}: {:.0}%", d.name(), g.dept_budget(d) * 100.0))
        };
        for (b, txt) in self.dept_buttons.iter_mut().zip(dept_labels.iter()) {
            b.set_text(txt);
        }
        if let Some(l) = self.budget_label.as_mut() {
            l.set_text(&budget);
            l.add_theme_color_override("font_color", match alarm {
                0 => pal.text,
                1 => pal.warn,
                _ => pal.danger,
            });
        }
        let mouse = match self.hover_force {
            Some(p) => self.free_screen(p),
            None => self.base().get_viewport().map(|v| v.get_mouse_position()).unwrap_or(Vector2::ZERO),
        };
        let screen = self.base().get_viewport().map(|v| v.get_visible_rect().size).unwrap_or(Vector2::new(1600.0, 960.0));
        let hud = self.ui_root.as_ref().is_none_or(|r| r.is_visible());
        if let Some(l) = self.tip.as_mut() {
            l.set_text(&tip);
        }
        if let Some(p) = self.tip_panel.as_mut() {
            p.set_visible(!tip.is_empty() && hud);
            p.reset_size();
            // Beside the cursor, kept on the screen.
            let size = p.get_size();
            let at = mouse + Vector2::new(18.0, 14.0);
            p.set_position(Vector2::new(at.x.min(screen.x - size.x - 4.0).max(0.0), if at.y + size.y > screen.y - 4.0 { mouse.y - size.y - 8.0 } else { at.y }));
        }
        self.update_inspect();
        self.toast_left -= dt;
        let vw = self.base().get_viewport().map(|v| v.get_visible_rect().size.x).unwrap_or(1600.0);
        let g = self.free.as_ref().unwrap();
        let offer: Option<[String; 3]> = g.offers.open.as_ref().map(|o| {
            let (now, later) = o.kind.terms();
            let at = o.site.as_ref().map(|s| g.place_name(s.centre())).map(|n| format!("  (at {n})")).unwrap_or_default();
            let now_line = if !o.detail.is_empty() {
                format!("Now: {}{at}", o.detail)
            } else {
                format!("Now: {now}{at}")
            };
            [o.kind.title().to_string(), now_line, format!("Later: {later}")]
        });
        if let Some(p) = self.offer_panel.as_mut() {
            p.set_visible(offer.is_some());
            if let Some(btn) = self.offer_show_btn.as_mut() {
                btn.set_visible(self.offer_focus.is_some());
            }
            if let Some(texts) = offer {
                for (l, t) in self.offer_labels.iter_mut().zip(texts) {
                    l.set_text(&t);
                }
                p.reset_size();
                p.set_position(Vector2::new(((vw - 560.0) / 2.0).max(0.0), 150.0));
            }
        }
        // The top bar height, and everything anchored below it.
        let top_h = match self.top_bar.as_mut() {
            Some(t) => {
                t.set_offset(godot::builtin::Side::BOTTOM, 0.0);
                t.get_size().y
            }
            None => 42.0,
        };
        if let Some(side) = self.side.as_mut() {
            side.set_offset(godot::builtin::Side::TOP, top_h + 8.0);
        }
        if let Some(w) = self.budget_win.as_mut() {
            w.set_offset(godot::builtin::Side::TOP, top_h + 8.0);
        }
        if let Some(n) = self.news_box.as_mut() {
            n.set_offset(godot::builtin::Side::TOP, top_h + 8.0);
        }
        if let Some(p) = self.toast_panel.as_mut() {
            p.reset_size();
            p.set_position(Vector2::new(((vw - 640.0) / 2.0).max(0.0), top_h + 4.0));
            if self.toast_left <= 0.0 {
                p.set_visible(false);
            }
        }
        // Bottom-left minimap & overlay bar: sit cleanly in the corner when
        // the centered dock leaves room beside them, or stack above the dock
        // in narrow windows.
        let (bar_h, dock_left) = self.free_bar.as_ref().map(|b| (b.get_size().y, b.get_position().x)).unwrap_or((72.0, 260.0));
        let mini_bottom = if dock_left >= MINIMAP_PX as f32 + 28.0 { 6.0 } else { bar_h + 12.0 };
        if let Some(m) = self.minimap_panel.as_mut() {
            m.set_offset(godot::builtin::Side::BOTTOM, -mini_bottom);
            m.set_offset(godot::builtin::Side::TOP, -(mini_bottom + MINIMAP_PX as f32 + 16.0));
        }
        if let Some(o) = self.overlay_pane.as_mut() {
            let b = -(mini_bottom + MINIMAP_PX as f32 + 16.0 + 4.0);
            o.set_offset(godot::builtin::Side::BOTTOM, b);
            o.set_offset(godot::builtin::Side::TOP, b);
        }
        self.update_alerts();
        self.update_news(dt);
        self.update_overlay_pane();
        self.update_minimap();
        self.update_reports();
        self.era_card_step(dt);
    }
}

/// How far about the camera's target cars and people are kept on the
/// roads: this many times the camera's distance, within these bounds.
const TRAFFIC_REACH: f32 = 1.6;
const TRAFFIC_NEAR: f32 = 28.0;
const TRAFFIC_FAR: f32 = 240.0;

/// Draw a terrain-following parcel overlay and border for parcel index `k`.
/// A band `bw` wide along a to b (a side of the town's land), draped on
/// the ground.
fn draw_band(hm: &mut ArtMesh, map: &era_world::Map, a: [f32; 2], b: [f32; 2], colour: [f32; 4], bw: f32) {
    let water_y = era_art::freeworld::draw_y(era_world::water::WATER_LEVEL);
    let py = |x: f32, z: f32| era_art::freeworld::surface_y(map, x, z).max(water_y) + 0.09;
    let d = era_world::geom::norm(era_world::geom::sub(b, a));
    let n = [-d[1] * bw / 2.0, d[0] * bw / 2.0];
    // Out past each end by half the width, to close the corners.
    let (a, b) = ([a[0] - d[0] * bw / 2.0, a[1] - d[1] * bw / 2.0], [b[0] + d[0] * bw / 2.0, b[1] + d[1] * bw / 2.0]);
    let segs = (era_world::geom::dist(a, b) / 1.0).ceil().clamp(1.0, 1024.0) as usize;
    for i in 0..segs {
        let p0 = era_world::geom::lerp(a, b, i as f32 / segs as f32);
        let p1 = era_world::geom::lerp(a, b, (i + 1) as f32 / segs as f32);
        let (y0, y1) = (py(p0[0], p0[1]), py(p1[0], p1[1]));
        hm.quad_out(
            [p0[0] - n[0], y0, p0[1] - n[1]],
            [p1[0] - n[0], y1, p1[1] - n[1]],
            [p1[0] + n[0], y1, p1[1] + n[1]],
            [p0[0] + n[0], y0, p0[1] + n[1]],
            colour,
            [p0[0], y0 - 1.0, p0[1]],
        );
    }
}

/// A four-cornered piece of ground shaded over it (draped, a quad every 4
/// units or so), with a border `bw` wide along its edge.
fn draw_quad(hm: &mut ArtMesh, map: &era_world::Map, c: [[f32; 2]; 4], fill: [f32; 4], border: [f32; 4], bw: f32) {
    use era_world::geom::{dist, lerp};
    let water_y = era_art::freeworld::draw_y(era_world::water::WATER_LEVEL);
    let py = |q: [f32; 2]| era_art::freeworld::surface_y(map, q[0], q[1]).max(water_y) + 0.06;
    let (sx, sz) = ((dist(c[0], c[1]) / 4.0).ceil().clamp(1.0, 64.0) as usize, (dist(c[0], c[3]) / 4.0).ceil().clamp(1.0, 64.0) as usize);
    let at = |i: usize, j: usize| lerp(lerp(c[0], c[1], i as f32 / sx as f32), lerp(c[3], c[2], i as f32 / sx as f32), j as f32 / sz as f32);
    for j in 0..sz {
        for i in 0..sx {
            let q = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            let y = q.map(py);
            hm.quad_out([q[0][0], y[0], q[0][1]], [q[1][0], y[1], q[1][1]], [q[2][0], y[2], q[2][1]], [q[3][0], y[3], q[3][1]], fill, [q[0][0], y[0] - 1.0, q[0][1]]);
        }
    }
    for k in 0..4 {
        draw_band(hm, map, c[k], c[(k + 1) % 4], border, bw);
    }
}

/// A rectangle of land shaded over the ground (draped on it, a quad every
/// 4 units or so), with a border `bw` wide inside its edge.
fn draw_rect(hm: &mut ArtMesh, map: &era_world::Map, [lo, hi]: era_world::land::Rect, fill: [f32; 4], border: [f32; 4], bw: f32) {
    let water_y = era_art::freeworld::draw_y(era_world::water::WATER_LEVEL);
    let py = |x: f32, z: f32| era_art::freeworld::surface_y(map, x, z).max(water_y) + 0.06;
    let (sx, sz) = (((hi[0] - lo[0]) / 4.0).ceil().clamp(1.0, 64.0) as usize, ((hi[1] - lo[1]) / 4.0).ceil().clamp(1.0, 64.0) as usize);
    for j in 0..sz {
        let z0 = lo[1] + (hi[1] - lo[1]) * (j as f32 / sz as f32);
        let z1 = lo[1] + (hi[1] - lo[1]) * ((j + 1) as f32 / sz as f32);
        for i in 0..sx {
            let x0 = lo[0] + (hi[0] - lo[0]) * (i as f32 / sx as f32);
            let x1 = lo[0] + (hi[0] - lo[0]) * ((i + 1) as f32 / sx as f32);
            let (y00, y10, y11, y01) = (py(x0, z0), py(x1, z0), py(x1, z1), py(x0, z1));
            hm.quad_out([x0, y00, z0], [x1, y10, z0], [x1, y11, z1], [x0, y01, z1], fill, [x0, y00 - 1.0, z0]);
        }
    }
    let edges = [
        ([lo[0], lo[1]], [hi[0], lo[1]], [0.0f32, 1.0]),
        ([hi[0], lo[1]], [hi[0], hi[1]], [-1.0, 0.0]),
        ([hi[0], hi[1]], [lo[0], hi[1]], [0.0, -1.0]),
        ([lo[0], hi[1]], [lo[0], lo[1]], [1.0, 0.0]),
    ];
    for (a, b, n) in edges {
        let eseg = (era_world::geom::dist(a, b) / 1.0).ceil().clamp(1.0, 256.0) as usize;
        for i in 0..eseg {
            let t0 = i as f32 / eseg as f32;
            let t1 = (i + 1) as f32 / eseg as f32;
            let p0 = [a[0] + (b[0] - a[0]) * t0, a[1] + (b[1] - a[1]) * t0];
            let p1 = [a[0] + (b[0] - a[0]) * t1, a[1] + (b[1] - a[1]) * t1];
            let q0 = [p0[0] + n[0] * bw, p0[1] + n[1] * bw];
            let q1 = [p1[0] + n[0] * bw, p1[1] + n[1] * bw];
            let (ya, yb) = (py(p0[0], p0[1]) + 0.03, py(p1[0], p1[1]) + 0.03);
            hm.quad_out([p0[0], ya, p0[1]], [p1[0], yb, p1[1]], [q1[0], yb, q1[1]], [q0[0], ya, q0[1]], border, [p0[0], ya - 1.0, p0[1]]);
        }
    }
}

/// The top bar's figures (set apart by four spaces) on as many lines as
/// it takes to fit `width` in the label's font, breaking only between
/// figures: it ran off the screen in a narrow window.
fn fit_lines(l: &Gd<Label>, text: &str, width: f32) -> String {
    let Some(font) = l.get_theme_font("font") else { return text.to_string() };
    let size = l.get_theme_font_size("font_size");
    let mut lines: Vec<String> = vec![String::new()];
    for fig in text.split("    ") {
        let cur = lines.last_mut().unwrap();
        let both = if cur.is_empty() { fig.to_string() } else { format!("{cur}    {fig}") };
        if !cur.is_empty() && font.get_string_size_ex(&both).font_size(size).done().x > width {
            lines.push(fig.to_string());
        } else {
            *cur = both;
        }
    }
    lines.join("\n")
}

/// "Rail era" from "RAIL ERA".
fn sentence(s: &str) -> String {
    let lower = s.to_lowercase();
    let mut c = lower.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The side panel's budget: last week's books by line, the debt, and
/// where the town stands with its creditors.
fn budget_text(g: &Game) -> String {
    use era_world::finance::{OVERDRAFT_ANNUAL_RATE, OVERDRAFT_RATE};
    use era_world::records::dollars;
    let l = &g.history.ledger;
    // The books are kept a tick; shown a month.
    let m = era_world::calendar::a_month;
    let inc = m(l.income());
    let exp = m(l.expenses());
    let mut s = format!("{} in, {} out a month (net {:+.0}, trend {:+.0})\n", dollars(inc), dollars(exp), inc - exp, m(g.trend()));
    if g.history.capex_year >= 1.0 || g.history.capex_last_year >= 1.0 {
        s += &format!("CapEx YTD: {} (last yr: {})\n", dollars(g.history.capex_year), dollars(g.history.capex_last_year));
    }
    for (name, v) in l.lines() {
        let v = m(v);
        let base = if v >= 0.0 { inc } else { exp };
        let pct = if base >= 1.0 { (v.abs() / base * 100.0).round() } else { 0.0 };
        s += &format!("  {name}: {} ({pct:.0}%)\n", dollars(v));
    }
    s += &format!("Tax: Homes {:.0}%  Biz {:.0}%  (Avg svc {:.0}%)\n", g.res_tax(), g.biz_tax(), g.town.service_budget * 100.0);
    let (grade, _) = g.credit_rating();
    s += &format!(
        "Rating: {grade} ({:.1}% APR)  Next bond {}\nBonds owed {} of {} (Debt svc {:.0}%)",
        g.effective_bond_rate() * 100.0,
        dollars(g.bond_size()),
        dollars(g.debt()),
        dollars(g.credit_limit()),
        g.debt_service_ratio() * 100.0,
    );
    if g.credit.receivership {
        s += &format!("\nIN RECEIVERSHIP: the creditors hold the books until the town owes less than {}; owing {} ends it.", dollars(-g.insolvent_at()), dollars(-g.ruin_at()));
    } else if let Some(m) = g.notice_left() {
        s += &format!("\nCREDITORS' NOTICE: {} to get above {}", era_world::calendar::months_text(m), dollars(g.insolvent_at()));
    } else if g.money < 0.0 {
        s += &format!("\nOverdrawn: {:.2}% a month ({:.0}% APR); notice at {}", m(OVERDRAFT_RATE * 100.0), OVERDRAFT_ANNUAL_RATE * 100.0, dollars(g.insolvent_at()));
    }
    s
}

