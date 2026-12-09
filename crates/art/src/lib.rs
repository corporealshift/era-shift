//! Era Shift art: procedural low-poly models, the terrain mesh, model
//! placement and visual-only vehicle animation. Engine-agnostic: the Godot
//! extension and the macroquad preview both consume these meshes.

pub mod anim;
pub mod freeoverlay;
pub mod freetown;
pub mod freetraffic;
pub mod freeworld;
pub mod mesh;
pub mod models;
pub mod overlay;
pub mod scene;
pub mod shops;
pub mod terrain;
pub mod ways;

pub use anim::Traffic;
pub use mesh::Mesh;
pub use models::Model;
pub use overlay::Overlay;
pub use scene::{Instance, SceneState};

/// How much snow lies on the ground at this point in the year (month counted
/// from January, with a fraction): deep in January, gone by April.
pub fn snow_cover(month: f32) -> f32 {
    let m = month.rem_euclid(12.0);
    // Key points (month, cover), wrapping round the new year.
    const K: [(f32, f32); 8] = [(0.0, 1.0), (1.0, 0.95), (2.0, 0.6), (3.0, 0.0), (10.0, 0.0), (10.7, 0.25), (11.3, 0.8), (12.0, 1.0)];
    for w in K.windows(2) {
        let ((a, ca), (b, cb)) = (w[0], w[1]);
        if m >= a && m <= b {
            let t = (m - a) / (b - a);
            return ca + (cb - ca) * t;
        }
    }
    0.0
}

/// Autumn colour in the broadleaf trees: from late September to November.
pub fn autumn(month: f32) -> f32 {
    let m = month.rem_euclid(12.0);
    if (8.5..10.0).contains(&m) {
        (m - 8.5) / 1.5
    } else if (10.0..11.3).contains(&m) {
        1.0 - (m - 10.0) / 1.3 * 0.6
    } else {
        0.0
    }
}

/// Light at one hour of the day (0..24), for the renderer's day and night.
#[derive(Clone, Copy, Debug)]
pub struct Daylight {
    /// Sun (or, at night, moon) elevation and azimuth in radians.
    pub elevation: f32,
    pub azimuth: f32,
    pub energy: f32,
    pub color: [f32; 3],
    pub ambient: f32,
    pub sky_top: [f32; 3],
    pub sky_horizon: [f32; 3],
    /// Fraction of windows with a light on.
    pub windows: f32,
    /// Street lamps and headlamps, 0 off to 1 fully lit.
    pub lamps: f32,
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The sun rises at 6 and sets at 19; lamps are lit from dusk, windows come
/// on through the evening and go out after midnight.
pub fn daylight(hour: f32) -> Daylight {
    let h = hour.rem_euclid(24.0);
    let (rise, set) = (6.0, 19.0);
    let day_t = (h - rise) / (set - rise);
    let sun = (day_t * std::f32::consts::PI).sin(); // >0 by day
    let elevation_sun = sun * 1.05;
    // 1 in full day, 0 at night; the twilight band is about an hour wide.
    let day = smooth(-0.12, 0.18, sun);
    let golden = smooth(0.45, 0.05, sun) * day; // warm low sun
    let azimuth = 0.7 + (day_t - 0.5) * 2.4;
    let night_sky_top = [0.015, 0.025, 0.06];
    let night_sky_hor = [0.05, 0.065, 0.12];
    let dusk_hor = [0.85, 0.52, 0.32];
    let day_top = [0.38, 0.55, 0.80];
    let day_hor = [0.78, 0.84, 0.90];
    let twilight = smooth(0.25, 0.0, sun.abs()); // near sunrise or sunset
    let sky_horizon = lerp3(lerp3(night_sky_hor, day_hor, day), dusk_hor, twilight * 0.7);
    let sky_top = lerp3(night_sky_top, day_top, day);
    let (elevation, energy, color) = if day > 0.02 {
        (elevation_sun.max(0.08), 1.05 * day, lerp3([1.0, 0.95, 0.86], [1.0, 0.62, 0.36], golden))
    } else {
        // Moonlight.
        (0.9, 0.16, [0.55, 0.65, 0.95])
    };
    // Windows: none by day, most of the town by 21:00, few after 1:00.
    let evening = if h >= 12.0 { smooth(17.5, 21.0, h) } else { 0.0 };
    let late = if h < 12.0 { 0.15 + 0.55 * smooth(3.0, 0.5, h) + 0.3 * smooth(5.0, 6.5, h) * smooth(8.0, 6.5, h) } else { 1.0 };
    let windows = (1.0 - day * 0.95) * if h >= 12.0 { 0.75 * evening } else { 0.75 * late };
    Daylight {
        elevation,
        azimuth,
        energy,
        color,
        ambient: 0.16 + 0.39 * day,
        sky_top,
        sky_horizon,
        windows,
        lamps: smooth(0.2, 0.02, sun.max(-1.0)) * if sun < 0.2 { 1.0 } else { 0.0 },
    }
}

#[cfg(test)]
mod daylight_tests {
    use super::*;
    #[test]
    fn noon_is_bright_and_unlit_midnight_is_dark_and_lamplit() {
        let noon = daylight(12.5);
        assert!(noon.energy > 1.0 && noon.lamps == 0.0 && noon.windows < 0.05);
        let night = daylight(22.0);
        assert!(night.energy < 0.2 && night.lamps > 0.99 && night.windows > 0.6);
        let late = daylight(3.0);
        assert!(late.windows < 0.35 && late.lamps > 0.99);
        let dusk = daylight(19.0);
        assert!(dusk.lamps > 0.5 && dusk.sky_horizon[0] > dusk.sky_horizon[2]);
    }
}

/// How bare the broadleaf trees are (0 in full leaf, 1 all bare): leaves
/// fall through November and come back in late April.
pub fn bare_trees(month: f32) -> f32 {
    let m = month.rem_euclid(12.0);
    if (10.0..11.0).contains(&m) {
        m - 10.0
    } else if m >= 11.0 || m < 3.3 {
        1.0
    } else if m < 4.3 {
        1.0 - (m - 3.3)
    } else {
        0.0
    }
}
