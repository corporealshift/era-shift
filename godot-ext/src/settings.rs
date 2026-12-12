//! Player settings kept between sessions: sound and music on or off and
//! their volumes, and the weather on or off. A small `key = value` file in the config folder
//! (~/.config/era-shift/settings.txt), apart from the saves.

use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub sound_on: bool,
    pub sound_volume: f32,
    pub music_on: bool,
    pub music_volume: f32,
    pub amb_volume: f32,
    /// Rain, snow and grey skies (Shift+W), or always fair.
    pub weather: bool,
    /// Visual quality toggles (Menu).
    pub ssr: bool,
    pub ssil: bool,
    pub high_shadows: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            sound_on: true,
            sound_volume: 0.8,
            music_on: true,
            music_volume: 0.6,
            amb_volume: 0.85,
            weather: true,
            ssr: true,
            ssil: true,
            high_shadows: true,
        }
    }
}

fn path() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("ERA_SHIFT_CONFIG_DIR") {
        return Some(PathBuf::from(d).join("settings.txt"));
    }
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("era-shift").join("settings.txt"))
}

impl Settings {
    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let b = v == "on" || v == "true";
            let f = v.parse::<f32>().ok().map(|x| x.clamp(0.0, 1.0));
            match k {
                "sound" => s.sound_on = b,
                "sound_volume" => s.sound_volume = f.unwrap_or(s.sound_volume),
                "music" => s.music_on = b,
                "music_volume" => s.music_volume = f.unwrap_or(s.music_volume),
                "amb_volume" => s.amb_volume = f.unwrap_or(s.amb_volume),
                "weather" => s.weather = b,
                "ssr" => s.ssr = b,
                "ssil" => s.ssil = b,
                "high_shadows" => s.high_shadows = b,
                _ => {}
            }
        }
        s
    }

    pub fn text(&self) -> String {
        let on = |b: bool| if b { "on" } else { "off" };
        format!(
            "# Era Shift settings\nsound = {}\nsound_volume = {:.2}\nmusic = {}\nmusic_volume = {:.2}\namb_volume = {:.2}\nweather = {}\nssr = {}\nssil = {}\nhigh_shadows = {}\n",
            on(self.sound_on),
            self.sound_volume,
            on(self.music_on),
            self.music_volume,
            self.amb_volume,
            on(self.weather),
            on(self.ssr),
            on(self.ssil),
            on(self.high_shadows),
        )
    }

    pub fn load() -> Settings {
        path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| Settings::parse(&t)).unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(p) = path() else { return };
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(p, self.text());
    }
}

#[cfg(test)]
#[test]
fn settings_round_trip_and_ignore_rubbish() {
    let s = Settings { sound_on: false, sound_volume: 0.3, music_on: true, music_volume: 0.45, amb_volume: 0.65, weather: false, ssr: false, ssil: true, high_shadows: false };
    assert_eq!(Settings::parse(&s.text()), s);
    let t = Settings::parse("music = off\nmusic_volume = 7\nnonsense\n");
    assert!(!t.music_on && t.music_volume == 1.0 && t.sound_on && t.weather && t.ssr && t.ssil && t.high_shadows);
}
