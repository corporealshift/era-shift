//! Malls: the shopping centre arrives in 1956, draws the whole town by car
//! and empties main street; from the mid-1990s it fades, and by the 2000s
//! online shopping has killed it. A dead mall blights its neighbours until
//! the town redevelops it (the Mall tool again) into a walkable town
//! centre.

use crate::*;

/// Year the first shopping malls open.
pub const MALL_YEAR: i32 = 1956;
/// Below this pull a mall is dead: boarded-up anchors, an empty lot.
pub const DEAD_PULL: f32 = 0.4;
/// Lease income a month per member of staff at full pull.
pub const MALL_LEASE: f64 = 1.5;
/// Main-street shops within this many tiles lose trade to a live mall...
pub const MALL_DRAIN_RADIUS: i32 = 8;
pub const MALL_DRAIN: f32 = 0.15;
/// ...homes within this many like having it close...
pub const MALL_NEAR_RADIUS: i32 = 6;
pub const MALL_NEAR: f32 = 0.04;
/// ...and a dead one drags down everything this close.
pub const DEAD_RADIUS: i32 = 4;
pub const DEAD_BLIGHT: f32 = 0.08;
/// Redeveloping a dead mall into a town centre.
pub const REDEVELOP_COST: f64 = 5000.0;
/// A town centre lifts homes and shops within this many tiles.
pub const CENTRE_RADIUS: i32 = 5;
pub const CENTRE_LIFT: f32 = 0.10;
/// Lease income a month per member of staff at a town centre.
pub const CENTRE_LEASE: f64 = 1.0;

impl World {
    /// How strongly malls draw shoppers this year (0 before 1956): rising
    /// to 1975, peak to 1995, then online shopping takes it away.
    pub fn mall_pull(&self) -> f32 {
        let y = self.year_f();
        if y < MALL_YEAR as f32 {
            0.0
        } else if y < 1975.0 {
            0.6 + 0.4 * (y - MALL_YEAR as f32) / 19.0
        } else if y < 1995.0 {
            1.0
        } else {
            (1.0 - 0.85 * (y - 1995.0) / 17.0).max(0.15)
        }
    }

    /// Is the mall on tile `i` dead?
    pub fn mall_dead(&self) -> bool {
        self.year() >= MALL_YEAR && self.mall_pull() < DEAD_PULL
    }

    /// Desirability malls and town centres add to (or take from) lot `i`.
    pub(crate) fn mall_desir(&self, i: usize, malls: &[(usize, SKind)]) -> f32 {
        let Some(z) = self.tiles[i].zone() else { return 0.0 };
        let (x, y) = ((i % W) as i32, (i / W) as i32);
        let pull = self.mall_pull();
        let dead = self.mall_dead();
        let mut d = 0.0f32;
        for &(j, s) in malls {
            let (jx, jy) = ((j % W) as i32, (j / W) as i32);
            let r = (x - jx).abs().max((y - jy).abs());
            match s {
                SKind::Mall if dead => {
                    if r <= DEAD_RADIUS {
                        d -= DEAD_BLIGHT;
                    }
                }
                SKind::Mall => {
                    if z == Zone::Com && r <= MALL_DRAIN_RADIUS {
                        d -= MALL_DRAIN * pull;
                    } else if z == Zone::Res && r <= MALL_NEAR_RADIUS {
                        d += MALL_NEAR * pull;
                    }
                }
                SKind::TownCentre if r <= CENTRE_RADIUS && matches!(z, Zone::Res | Zone::Com) => d += CENTRE_LIFT,
                _ => {}
            }
        }
        d.clamp(-0.25, 0.2)
    }

    /// Malls and town centres, for `mall_desir`.
    pub(crate) fn malls(&self) -> Vec<(usize, SKind)> {
        (0..N)
            .filter_map(|i| match self.tiles[i].kind {
                Kind::Service(s @ (SKind::Mall | SKind::TownCentre)) if self.tiles[i].connected => Some((i, s)),
                _ => None,
            })
            .collect()
    }

    /// Staff a mall can use this year (it sheds jobs as it fades).
    pub fn mall_jobs(&self) -> u16 {
        (SKind::Mall.staff() as f32 * self.mall_pull()).round() as u16
    }
}
