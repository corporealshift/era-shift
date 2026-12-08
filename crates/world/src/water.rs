//! Water: the sea, rivers and lakes as shapes. Their beds are carved into
//! the ground below the water line (height 0), so "is this point wet" is
//! read off the ground; the shapes say what kind of water it is (a port
//! wants the sea, a mill a river) and give the shoreline its outline.

use crate::geom::*;
use crate::ground::{line_distance, poly_distance, Ground};

/// The water surface's height. Dry land stands above it.
pub const WATER_LEVEL: f32 = 0.0;
/// Height of the bed of open water.
pub const BED: f32 = -0.6;
/// Height of the land just back from a shore.
pub const SHORE: f32 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WaterKind {
    Sea,
    River,
    Lake,
}

/// A river: a line it follows and its width.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct River {
    pub line: Vec<P>,
    pub width: f32,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Water {
    /// The sea's shore as a polygon of the open water (empty: no sea).
    pub sea: Vec<P>,
    pub rivers: Vec<River>,
    pub lakes: Vec<Vec<P>>,
}

impl Water {
    /// Distance from p to the nearest water's edge, negative in the water.
    pub fn edge_distance(&self, p: P) -> f32 {
        let mut d = f32::MAX;
        if self.sea.len() >= 3 {
            d = d.min(poly_distance(&self.sea, p));
        }
        for r in &self.rivers {
            d = d.min(line_distance(&r.line, p) - r.width * 0.5);
        }
        for l in &self.lakes {
            d = d.min(poly_distance(l, p));
        }
        d
    }

    /// What water p is in, if any.
    pub fn kind_at(&self, p: P) -> Option<WaterKind> {
        if self.sea.len() >= 3 && poly_distance(&self.sea, p) < 0.0 {
            return Some(WaterKind::Sea);
        }
        if self.rivers.iter().any(|r| line_distance(&r.line, p) < r.width * 0.5) {
            return Some(WaterKind::River);
        }
        if self.lakes.iter().any(|l| poly_distance(l, p) < 0.0) {
            return Some(WaterKind::Lake);
        }
        None
    }

    /// Carve every bed into the ground: below the water line inside, rising
    /// to the shore over `bank` units outside.
    pub fn carve(&self, g: &mut Ground, bank: f32) {
        let size = g.size;
        g.height.each_near([0.0, 0.0], size, 0.0, |p, h| {
            let d = self.edge_distance(p);
            // The height crosses the water line exactly at the edge (so the
            // shore follows the shape, not the samples): shelving down to
            // the bed inside, rising to the natural ground over the bank.
            if d < 0.0 {
                *h = (WATER_LEVEL + d * SHELF).max(BED);
            } else if d < bank {
                let t = d / bank;
                let t = t * t * (3.0 - 2.0 * t);
                *h = WATER_LEVEL + d * SHELF + (*h - WATER_LEVEL - d * SHELF) * t;
            }
        });
    }
}

/// How steeply a shore shelves, height per unit from the edge.
const SHELF: f32 = 0.6;

/// Is the ground at p under water?
pub fn wet(g: &Ground, p: P) -> bool {
    g.height(p) < WATER_LEVEL
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_river_is_wet_and_its_banks_are_dry() {
        let mut g = Ground::flat([20.0, 20.0]);
        g.height.v.iter_mut().for_each(|h| *h = 1.0);
        let w = Water { rivers: vec![River { line: vec![[0.0, 10.0], [20.0, 10.0]], width: 2.0 }], ..Default::default() };
        w.carve(&mut g, 2.0);
        assert!(wet(&g, [5.0, 10.0]));
        assert!(wet(&g, [5.0, 10.8]));
        assert!(!wet(&g, [5.0, 11.3]));
        assert!(g.height([5.0, 12.0]) < 1.0, "the bank slopes down");
        assert!((g.height([5.0, 15.0]) - 1.0).abs() < 1e-4);
        assert_eq!(w.kind_at([5.0, 10.2]), Some(WaterKind::River));
        assert_eq!(w.kind_at([5.0, 14.0]), None);
    }
}
