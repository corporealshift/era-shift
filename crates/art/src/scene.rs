//! A model placed in the world.

use crate::mesh::*;
use crate::models::Model;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub model: Model,
    pub pos: V3,
    pub yaw: f32,
    pub scale: V3,
    pub tint: Rgba,
    /// The ground under it, for the surface shader: its rise along x and
    /// z, its drawn height at `pos`, and how high above its base a point
    /// follows that slope down to meet it (`freetown::HUG` for a
    /// building's foot; `freetown::LAY` for lawns and lots, which lie on
    /// it whole). Zero: drawn as placed.
    pub ground: [f32; 4],
    /// Nose-up tilt about its own sideways axis, in radians: a vehicle on
    /// a road that climbs (Kyle: "cars don't change based on the slope,
    /// so they look weird on a hill"). Zero: level.
    pub pitch: f32,
    /// A vehicle's own body colour (its `mat::BODY` parts), where the
    /// traffic gives it one.
    pub paint: Option<[f32; 3]>,
    /// A vehicle's lamps: `BRAKE`, and `LEFT` or `RIGHT` for the turn
    /// signals, with when they blink (0..16) in the bits above
    /// (`BLINK_STEP` each).
    pub lamps: u8,
    /// How far it has rolled, the way it faces: its wheels turn by it
    /// (`mesh::Motion`). Only for what stands on nothing and has no paint
    /// or lamps of its own: trains, streetcars and carts.
    pub rolled: f32,
}

/// `Instance::lamps`: the brake lights on, a turn signal blinking.
pub const BRAKE: u8 = 1;
pub const LEFT: u8 = 2;
pub const RIGHT: u8 = 4;
pub const BLINK_STEP: u8 = 8;

impl Instance {
    pub fn new(model: Model, pos: V3, yaw: f32) -> Self {
        Instance {
            model,
            pos,
            yaw,
            scale: [1.0; 3],
            tint: [1.0; 4],
            ground: [0.0; 4],
            pitch: 0.0,
            paint: None,
            lamps: 0,
            rolled: 0.0,
        }
    }

    /// What goes to the surface shader with each instance: the ground
    /// under it (`ground`), or for a vehicle with a paint or lamps of its
    /// own, its paint (red below 0: the model's) and, negative, 1 more
    /// than its lamps. For one that has rolled along, how far, where the
    /// ground's height would be.
    pub fn custom(&self) -> [f32; 4] {
        if self.paint.is_none() && self.lamps == 0 {
            if self.rolled != 0.0 && self.ground == [0.0; 4] {
                return [0.0, 0.0, self.rolled, 0.0];
            }
            return self.ground;
        }
        let p = self.paint.unwrap_or([-1.0; 3]);
        [p[0], p[1], p[2], -1.0 - self.lamps as f32]
    }
}

/// Which farmstead buildings a farm has this year (see `Model::Farmstead`).
pub fn farm_era(year: i32) -> u8 {
    if year < 1900 {
        0
    } else if year < 1915 {
        1
    } else {
        2
    }
}
