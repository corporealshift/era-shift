//! Shared surface colours and hashes for the ways and the ground.

use crate::mesh::*;

pub const WATER_Y: f32 = -0.12;
pub const SEABED_Y: f32 = -0.35;

/// Cheap integer hash for per-tile variation.
pub fn hash(i: usize, salt: u32) -> u32 {
    let mut h = (i as u32).wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h
}

pub fn hash01(i: usize, salt: u32) -> f32 {
    (hash(i, salt) & 0xFFFF) as f32 / 65535.0
}

pub(crate) const COBBLE: Rgba = with([0.50, 0.47, 0.43, 1.0], mat::SETTS);
pub(crate) const SETTS: Rgba = with([0.52, 0.36, 0.30, 1.0], mat::SETTS);
pub(crate) const DIRT: Rgba = with([0.56, 0.47, 0.34, 1.0], mat::DIRT);
pub(crate) const RUT: Rgba = with([0.44, 0.36, 0.26, 1.0], mat::DIRT);
pub(crate) const MACADAM: Rgba = with([0.38, 0.37, 0.36, 1.0], mat::MACADAM);
pub(crate) const BOARDWALK: Rgba = with([0.52, 0.42, 0.32, 1.0], mat::PLANKS);

pub(crate) const ASPHALT: Rgba = with([0.26, 0.26, 0.28, 1.0], mat::ASPHALT);
pub(crate) const SIDEWALK: Rgba = with([0.70, 0.68, 0.64, 1.0], mat::PAVING);
pub(crate) const BALLAST: Rgba = with([0.46, 0.42, 0.38, 1.0], mat::BALLAST);
pub(crate) const TIE: Rgba = with([0.30, 0.22, 0.16, 1.0], mat::PLANKS);
pub(crate) const STEEL: Rgba = with([0.55, 0.55, 0.58, 1.0], mat::METAL);
