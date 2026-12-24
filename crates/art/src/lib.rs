//! Era Shift art: procedural low-poly models, the free world's ground,
//! ways, town and traffic as meshes and model instances. Engine-agnostic:
//! the Godot extension draws them.

pub mod beyond;
mod bigparks;
mod bridges;
pub mod chunks;
pub mod dock;
mod emergency;
pub mod freeoverlay;
pub mod freetown;
pub mod freetraffic;
pub mod freeworld;
pub mod lamplight;
pub mod mesh;
pub mod models;
pub mod overlay;
pub mod scene;
pub mod shops;
mod site;
pub mod play;
pub mod terrain;
pub mod ways;

pub use emergency::Call;
pub use mesh::Mesh;
pub use models::Model;
pub use overlay::Overlay;
pub use scene::Instance;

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

/// The weather: how overcast (0 clear to 1 grey), and how hard it rains
/// or snows (0 to 1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Weather {
    pub cloud: f32,
    pub rain: f32,
    pub snow: f32,
}

impl Weather {
    /// From a word (screenshots): clear, overcast, rain, storm or snow.
    pub fn named(s: &str) -> Option<Weather> {
        Some(match s {
            "clear" => Weather::default(),
            "overcast" => Weather { cloud: 0.8, ..Default::default() },
            "rain" => Weather { cloud: 1.0, rain: 0.6, snow: 0.0 },
            "storm" => Weather { cloud: 1.0, rain: 1.0, snow: 0.0 },
            "snow" => Weather { cloud: 0.9, rain: 0.0, snow: 0.7 },
            _ => return None,
        })
    }
}

/// The weather at `t` seconds of play in month m (0 January, with the
/// fraction): spells that come and go over a minute or two, overcast
/// about two days in five and wet about one in six (more in spring and
/// late autumn, less in high summer), snow instead of rain while the
/// ground is snowy.
pub fn weather(month: f32, t: f32) -> Weather {
    let m = month.rem_euclid(12.0);
    // How wet a month is, January first.
    const WET: [f32; 12] = [0.5, 0.5, 0.6, 0.7, 0.6, 0.45, 0.35, 0.35, 0.45, 0.6, 0.7, 0.55];
    let (i, f) = (m.floor() as usize % 12, m.fract());
    let wet = WET[i] + (WET[(i + 1) % 12] - WET[i]) * f;
    // Two octaves of value noise: long spells, and showers within them.
    let hash = |k: i64| {
        let mut x = (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x2545_F491_4F6C_DD1D;
        x ^= x >> 29;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 32;
        (x % 10_000) as f32 / 10_000.0
    };
    let noise = |x: f32| {
        let (k, f) = (x.floor() as i64, x.fract());
        let s = f * f * (3.0 - 2.0 * f);
        hash(k) + (hash(k + 1) - hash(k)) * s
    };
    let n = 0.75 * noise(t / 80.0) + 0.25 * noise(t / 23.0 + 100.0);
    let cloud = smooth(0.62 - 0.22 * wet, 0.74 - 0.22 * wet, n);
    let fall = smooth(0.72 - 0.16 * wet, 0.84 - 0.16 * wet, n);
    let cold = smooth(0.15, 0.4, snow_cover(m));
    Weather { cloud, rain: fall * (1.0 - cold), snow: fall * cold }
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

#[cfg(test)]
mod weather_tests {
    use super::*;

    #[test]
    fn spells_of_weather_come_and_go() {
        // Over a long stretch of play: some rain in April, snow (not rain)
        // in January, fair more often than not.
        let share = |month: f32, f: fn(&Weather) -> bool| (0..20_000).filter(|&k| f(&weather(month, k as f32 * 0.5))).count() as f32 / 20_000.0;
        let wet_april = share(3.5, |w| w.rain > 0.3);
        let clear_july = share(6.5, |w| w.cloud < 0.2);
        let snow_jan = share(0.5, |w| w.snow > 0.3);
        let rain_jan = share(0.5, |w| w.rain > 0.05);
        assert!((0.08..0.35).contains(&wet_april), "{wet_april}");
        assert!(clear_july > 0.5, "{clear_july}");
        assert!(snow_jan > 0.05 && rain_jan == 0.0, "{snow_jan} {rain_jan}");
    }
}
