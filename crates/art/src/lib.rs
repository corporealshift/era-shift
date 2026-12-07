//! Era Shift art: procedural low-poly models, the terrain mesh, model
//! placement and visual-only vehicle animation. Engine-agnostic: the Godot
//! extension and the macroquad preview both consume these meshes.

pub mod anim;
pub mod mesh;
pub mod models;
pub mod overlay;
pub mod scene;
pub mod terrain;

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
