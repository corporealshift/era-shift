//! Saving the free world: a header line naming the format and its version,
//! then the game (land, ways, money, date) as gzipped JSON. Tile-game saves don't load (Kyle: old
//! saves may break), and these say so if the tile game is handed one.

use crate::game::Game;
use std::io::{Read, Write};

const MAGIC: &str = "ERA-SHIFT FREE WORLD";
/// 3: a second header line describes the save (date, people, money) so the
/// Saves window can list it without opening the town.
/// 4: a tick is a week, not a month (`calendar`); older saves are
/// converted as they load (`Game::months_to_weeks`).
/// 5: a tick is half a month; week saves convert as they load
/// (`Game::weeks_to_halves`), month saves straight to half-months.
pub const VERSION: u32 = 5;

impl Game {
    /// The town as save-file bytes.
    pub fn encode(&self) -> Vec<u8> {
        let (meta, json) = self.save_parts();
        pack(&meta, &json)
    }

    /// The header and the town's JSON: the part of saving that needs the
    /// town. `pack` (the compression, the slow part) can then run on
    /// another thread.
    pub fn save_parts(&self) -> (SaveMeta, Vec<u8>) {
        (self.save_meta(), serde_json::to_vec(self).expect("the game serialises"))
    }

    pub fn save_meta(&self) -> SaveMeta {
        SaveMeta {
            version: VERSION,
            date: crate::finance::month_name(self.week),
            year: self.year(),
            population: self.population(),
            money: self.money,
            town: self.town_id,
            saved_at: now_secs(),
        }
    }

    pub fn decode(bytes: &[u8]) -> Result<Game, String> {
        let (version, meta, body) = split(bytes)?;
        if version > VERSION {
            return Err(format!("this save is from a newer version of the game (format {version})"));
        }
        let _ = meta;
        let mut json = Vec::new();
        flate2::read::GzDecoder::new(body).read_to_end(&mut json).map_err(|e| format!("the save is damaged: {e}"))?;
        let mut g: Game = serde_json::from_slice(&json).map_err(|e| e.to_string())?;
        if version < 4 {
            g.months_to_weeks();
        } else if version == 4 {
            g.weeks_to_halves();
        }
        if g.ground_laid < crate::game::GROUND_LAID {
            g.lay_ground_again();
        }
        if g.town.power_from == 0.0 {
            g.town.power_from = g.year_f().max(crate::power::POWER_MATTERS);
        }
        // Historic districts were markers once; now they're painted on.
        g.historic_from_markers();
        g.redraw_ground();
        g.settle_looks();
        g.mark_corners();
        Ok(g)
    }
}

/// Ticks in a year when a tick was a week (save format 4).
const OLD_WEEKS: u32 = 52;

impl Game {
    /// A town saved when a tick was a week, in half-months: the date and
    /// the dates kept fall on the same days of the calendar (to the half
    /// month); what was counting down in ticks (an offer, the creditors'
    /// notice, a county road's works) has as many ticks left as it had;
    /// what lasts on the calendar (a building's age, how long it has stood
    /// abandoned, floodwater, foul wells) is as long as it was. A bond
    /// runs out when it would have, at the same yearly rate, its payment
    /// spread over the half-months left. The books need nothing: a tick
    /// paid half a month then as now.
    pub(crate) fn weeks_to_halves(&mut self) {
        // The half-month an old week falls in.
        let date = |w: u32| {
            let (year, wk) = (w / OLD_WEEKS, w % OLD_WEEKS);
            let month = wk * 12 / OLD_WEEKS;
            let day = 1 + 7 * (wk - (month * OLD_WEEKS).div_ceil(12));
            year * crate::calendar::WEEKS + month * crate::calendar::TICKS_A_MONTH + u32::from(day >= 15)
        };
        let then = self.week;
        let now = date(then);
        self.week = now;
        let ticks = |t: u32| if t >= then { now + (t - then) } else { now.saturating_sub(then - t) };
        let span = |n: u32| (n as u64 * crate::calendar::WEEKS as u64 / OLD_WEEKS as u64) as u32;
        let short = |n: u8| if n == 0 { 0 } else { span(n as u32).max(1).min(u8::MAX as u32) as u8 };
        let o = &mut self.offers;
        for until in [&mut o.fair_until, &mut o.relief_until, &mut o.office_park_until, &mut o.transit_revival_until].into_iter().flatten() {
            *until = date(*until);
        }
        if let Some(open) = o.open.as_mut() {
            open.week = ticks(open.week);
        }
        let c = &mut self.credit;
        c.notice_until = c.notice_until.map(ticks);
        c.founded = c.founded.map(date);
        for a in self.roads_in.asked.iter_mut() {
            a.opens = ticks(a.opens);
        }
        for r in self.history.records.iter_mut() {
            r.week = date(r.week);
        }
        for s in self.history.timeline.iter_mut() {
            s.week = date(s.week);
        }
        for p in self.plots.iter_mut() {
            if let Some(b) = p.building.as_mut() {
                b.age_weeks = span(b.age_weeks);
                b.idle = span(b.idle as u32) as u16;
            }
            p.st.flooded = short(p.st.flooded);
            p.st.fouled = short(p.st.fouled);
        }
        for s in self.services.iter_mut() {
            s.fouled = short(s.fouled);
        }
        if let Some(f) = self.utilities.flood.as_mut() {
            f.weeks = short(f.weeks);
        }
        for b in self.credit.bonds.iter_mut() {
            let n = (b.weeks_left * crate::calendar::WEEKS).div_ceil(OLD_WEEKS).max(1);
            let r = (1.0 + b.rate).powf(OLD_WEEKS as f64 / crate::calendar::WEEKS as f64) - 1.0;
            b.payment = if r > 0.0 { b.owed * r / (1.0 - (1.0 + r).powi(-(n as i32))) } else { b.owed / n as f64 };
            (b.rate, b.weeks_left) = (r, n);
        }
    }

    /// A town saved when a tick was a month, in half-months: the date and the
    /// dates kept fall on the same days of the calendar (a relief
    /// programme still ends when it would have); what was counting down
    /// in ticks (an offer, the creditors' notice, a county road's works)
    /// has as many ticks left as it had; what lasts on the calendar (a
    /// building's age, floodwater, foul wells) is in ticks.
    pub(crate) fn months_to_weeks(&mut self) {
        use crate::calendar::{week_of_month, weeks_in};
        let then = self.week;
        let now = week_of_month(then);
        self.week = now;
        let date = |m: u32| week_of_month(m);
        let ticks = |m: u32| if m >= then { now + (m - then) } else { now.saturating_sub(then - m) };
        let short = |n: u8| weeks_in(n as u32).min(u8::MAX as u32) as u8;
        let o = &mut self.offers;
        for until in [&mut o.fair_until, &mut o.relief_until, &mut o.office_park_until, &mut o.transit_revival_until].into_iter().flatten() {
            *until = date(*until);
        }
        if let Some(open) = o.open.as_mut() {
            open.week = ticks(open.week);
        }
        let c = &mut self.credit;
        c.notice_until = c.notice_until.map(ticks);
        c.founded = c.founded.map(ticks);
        for a in self.roads_in.asked.iter_mut() {
            a.opens = ticks(a.opens);
        }
        for r in self.history.records.iter_mut() {
            r.week = date(r.week);
        }
        for s in self.history.timeline.iter_mut() {
            s.week = date(s.week);
        }
        for p in self.plots.iter_mut() {
            if let Some(b) = p.building.as_mut() {
                b.age_weeks = weeks_in(b.age_weeks);
            }
            p.st.flooded = short(p.st.flooded);
            p.st.fouled = short(p.st.fouled);
        }
        for s in self.services.iter_mut() {
            s.fouled = short(s.fouled);
        }
        if let Some(f) = self.utilities.flood.as_mut() {
            f.weeks = short(f.weeks);
        }
        // A month's money becomes a week's: bonds pay half as much for
        // twice as many weeks, and the last books read as a week's.
        let w = crate::calendar::WEEK_PAY;
        for b in self.credit.bonds.iter_mut() {
            (b.payment, b.rate, b.weeks_left) = (b.payment * w, b.rate * w, (b.weeks_left as f64 / w).round() as u32);
        }
        for n in self.credit.net_history.iter_mut() {
            *n *= w;
        }
        let st = &mut self.town.stats;
        (st.income, st.expenses) = (st.income * w, st.expenses * w);
        self.history.ledger = std::mem::take(&mut self.history.ledger).weekly();
    }
}

/// What the Saves window shows about a save, read from its header.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SaveMeta {
    pub version: u32,
    pub date: String,
    pub year: i32,
    pub population: u32,
    pub money: f64,
    pub town: u64,
    /// Seconds since 1970 when it was written.
    pub saved_at: u64,
}

pub(crate) fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The header lines and the gzipped JSON.
pub fn pack(meta: &SaveMeta, json: &[u8]) -> Vec<u8> {
    let m = serde_json::to_string(meta).expect("the header serialises");
    let mut out = format!("{MAGIC} {VERSION}\n{m}\n").into_bytes();
    let mut z = flate2::write::GzEncoder::new(&mut out, flate2::Compression::new(6));
    z.write_all(json).expect("writing to memory");
    z.finish().expect("writing to memory");
    out
}

/// The format version, the description (from version 3) and the body.
fn split(bytes: &[u8]) -> Result<(u32, Option<SaveMeta>, &[u8]), String> {
    let nl = bytes.iter().position(|&b| b == b'\n').ok_or("not a free-world save")?;
    let head = std::str::from_utf8(&bytes[..nl]).map_err(|_| "not a free-world save")?;
    let version: u32 = head
        .strip_prefix(MAGIC)
        .and_then(|v| v.trim().parse().ok())
        .ok_or_else(|| if head.starts_with("ERA-SHIFT SAVE") { "a tile-game save: it can't be opened in the free world".to_string() } else { "not a free-world save".to_string() })?;
    let rest = &bytes[nl + 1..];
    if version < 3 {
        return Ok((version, None, rest));
    }
    let nl2 = rest.iter().position(|&b| b == b'\n').ok_or("the save is damaged")?;
    let meta = serde_json::from_slice(&rest[..nl2]).map_err(|e| format!("the save is damaged: {e}"))?;
    Ok((version, Some(meta), &rest[nl2 + 1..]))
}

/// A save's description, from as little of the file as can be read. A save
/// from before version 3 is opened to describe it.
pub fn read_meta(path: &std::path::Path) -> Option<SaveMeta> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = vec![0u8; 2048];
    let n = f.read(&mut head).ok()?;
    head.truncate(n);
    match split(&head) {
        Ok((_, Some(m), _)) => Some(m),
        Ok((v, None, _)) if v < 3 => {
            let g = Game::decode(&std::fs::read(path).ok()?).ok()?;
            let at = std::fs::metadata(path).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
            Some(SaveMeta { saved_at: at, version: v, ..g.save_meta() })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::game::Game;

    #[test]
    fn a_game_saves_and_loads() {
        let m = Game::new(7);
        let b = m.encode();
        assert!(b.len() < 3_000_000, "{} bytes", b.len());
        assert_eq!(Game::decode(&b).unwrap(), m);
        assert!(Game::decode(b"ERA-SHIFT SAVE\n{}").unwrap_err().contains("tile-game"));
    }

    #[test]
    fn a_save_describes_itself_and_older_saves_still_load() {
        use std::io::Write;
        let mut m = Game::new(3);
        m.town_id = 42;
        let dir = std::env::temp_dir().join(format!("era-free-meta-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.sav");
        std::fs::write(&p, m.encode()).unwrap();
        let meta = super::read_meta(&p).unwrap();
        assert_eq!((meta.version, meta.town, meta.date.as_str(), meta.money), (super::VERSION, 42, "Jan 1885", m.money));
        // A version-2 save: one header line, then the gzipped game.
        let mut old = b"ERA-SHIFT FREE WORLD 2\n".to_vec();
        let mut z = flate2::write::GzEncoder::new(&mut old, flate2::Compression::fast());
        z.write_all(&serde_json::to_vec(&m).unwrap()).unwrap();
        z.finish().unwrap();
        assert_eq!(Game::decode(&old).unwrap(), m);
        std::fs::write(dir.join("b.sav"), &old).unwrap();
        assert_eq!(super::read_meta(&dir.join("b.sav")).unwrap().town, 42);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_town_saved_when_a_tick_was_a_month_loads_on_the_same_day() {
        use crate::calendar::WEEKS;
        use std::io::Write;
        let mut g = Game::open(9);
        g.money = 1e7;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&crate::geom::straight([x, y], [x + 20.0, y]), crate::net::Way::Street, false);
        for p in g.plots.iter_mut() {
            p.building = Some(crate::plots::Building::new(crate::plots::BKind::Cottage, 0));
        }
        assert!(!g.plots.is_empty(), "a town to age");
        // As saved then: March 1912 was month 326, the relief programme
        // ran ten months more, the creditors' notice five, a county road
        // opened in four; buildings were 10 years old.
        let then = (1912 - 1885) * 12 + 2;
        g.week = then;
        g.offers.relief_until = Some(then + 10);
        g.credit.notice_until = Some(then + 5);
        g.roads_in.asked.push(crate::county::RoadAsked { from: [0.0, 0.0], to: [1.0, 1.0], opens: then + 4, paid: 0.0 });
        g.history.records = vec![crate::records::Record { week: then - 12, ..Default::default() }];
        g.credit.bonds.push(crate::finance::Bond { owed: 4000.0, payment: 300.0, rate: 0.004, weeks_left: 100 });
        for p in g.plots.iter_mut() {
            if let Some(b) = p.building.as_mut() {
                b.age_weeks = 120;
            }
        }
        let json = String::from_utf8(serde_json::to_vec(&g).unwrap()).unwrap().replace("\"week\":", "\"month\":").replace("\"age_weeks\":", "\"age_months\":").replace("\"weeks_left\":", "\"months_left\":");
        let mut old = format!("ERA-SHIFT FREE WORLD 3\n{}\n", serde_json::to_string(&g.save_meta()).unwrap()).into_bytes();
        let mut z = flate2::write::GzEncoder::new(&mut old, flate2::Compression::fast());
        z.write_all(json.as_bytes()).unwrap();
        z.finish().unwrap();
        let l = Game::decode(&old).unwrap();
        assert_eq!((l.year(), l.month_of_year(), crate::calendar::day_of(l.week)), (1912, 2, 1), "the first of March 1912");
        assert_eq!(crate::finance::month_name(l.week), "Mar 1912");
        // The relief ends in January 1913 still; the notice and the road
        // have as many ticks left as they had.
        assert_eq!(l.offers.relief_until.map(crate::finance::month_name).as_deref(), Some("Jan 1913"));
        assert_eq!(l.notice_left(), Some(5));
        assert_eq!(l.roads_in.asked.last().map(|a| a.opens - l.week), Some(4));
        assert_eq!(l.history.records[0].week, l.week - WEEKS, "a year before");
        assert!(l.plots.iter().filter_map(|p| p.building).all(|b| b.age_weeks == 10 * WEEKS));
        // A bond pays half a month's payment a week, for twice as long.
        let b = l.credit.bonds.last().unwrap();
        assert_eq!((b.owed, b.payment, b.rate, b.weeks_left), (4000.0, 150.0, 0.002, 200));
        // Saved again, it's a week-counting save and loads as it is.
        assert_eq!(Game::decode(&l.encode()).unwrap().week, l.week);
    }

    #[test]
    fn a_town_saved_when_a_tick_was_a_week_loads_on_the_same_day() {
        use crate::calendar::WEEKS;
        use std::io::Write;
        let mut g = Game::open(9);
        g.money = 1e7;
        let (x, y) = (g.map.road[1][0], g.map.road[1][1]);
        g.build_way(&crate::geom::straight([x, y], [x + 20.0, y]), crate::net::Way::Street, false);
        for p in g.plots.iter_mut() {
            p.building = Some(crate::plots::Building::new(crate::plots::BKind::Cottage, 0));
        }
        assert!(!g.plots.is_empty(), "a town to age");
        // As saved then (52 weeks a year): the week of 15 March 1912; the
        // relief programme ran to the first week of January 1913, the
        // creditors' notice five weeks more, a county road opened in four;
        // buildings were 10 years old, one abandoned a year, floodwater
        // nine weeks more; a bond.
        let then = (1912 - 1885) * 52 + 11;
        g.week = then;
        g.offers.relief_until = Some((1913 - 1885) * 52);
        g.credit.notice_until = Some(then + 5);
        g.roads_in.asked.push(crate::county::RoadAsked { from: [0.0, 0.0], to: [1.0, 1.0], opens: then + 4, paid: 0.0 });
        g.history.records = vec![crate::records::Record { week: then - 52, ..Default::default() }];
        g.credit.bonds.push(crate::finance::Bond { owed: 4000.0, payment: 41.0, rate: 0.001, weeks_left: 104 });
        for p in g.plots.iter_mut() {
            if let Some(b) = p.building.as_mut() {
                (b.age_weeks, b.idle) = (520, 52);
            }
            p.st.flooded = 9;
        }
        let money = g.money;
        let json = serde_json::to_vec(&g).unwrap();
        let mut old = format!("ERA-SHIFT FREE WORLD 4\n{}\n", serde_json::to_string(&g.save_meta()).unwrap()).into_bytes();
        let mut z = flate2::write::GzEncoder::new(&mut old, flate2::Compression::fast());
        z.write_all(&json).unwrap();
        z.finish().unwrap();
        let l = Game::decode(&old).unwrap();
        assert_eq!((l.year(), l.month_of_year(), crate::calendar::day_of(l.week)), (1912, 2, 16), "the 16th of March 1912");
        assert_eq!(l.offers.relief_until.map(crate::finance::month_name).as_deref(), Some("Jan 1913"));
        assert_eq!(l.notice_left(), Some(5));
        assert_eq!(l.roads_in.asked.last().map(|a| a.opens - l.week), Some(4));
        assert_eq!(l.history.records[0].week, l.week - WEEKS, "a year before");
        assert!(l.plots.iter().filter_map(|p| p.building).all(|b| b.age_weeks == 10 * WEEKS && b.idle as u32 == WEEKS));
        assert!(l.plots.iter().all(|p| p.st.flooded == 4), "nine weeks is four half-months");
        // The bond's two years left are 48 half-months, at the same yearly
        // rate; it pays off in them.
        let b = l.credit.bonds.last().unwrap();
        assert_eq!((b.owed, b.weeks_left), (4000.0, 48));
        assert!(((1.0 + b.rate).powi(24) - 1.001f64.powi(52)).abs() < 1e-9, "rate {}", b.rate);
        let mut owed = b.owed;
        for _ in 0..b.weeks_left {
            owed = owed * (1.0 + b.rate) - b.payment;
        }
        assert!(owed.abs() < 1e-6, "{owed} left");
        // The money as it was: a tick paid half a month then too.
        assert_eq!(l.money, money);
        // Saved again, it loads as it is.
        assert_eq!(Game::decode(&l.encode()).unwrap().week, l.week);
    }
}
