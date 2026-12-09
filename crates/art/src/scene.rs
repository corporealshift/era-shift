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
}

impl Instance {
    pub fn new(model: Model, pos: V3, yaw: f32) -> Self {
        Instance {
            model,
            pos,
            yaw,
            scale: [1.0; 3],
            tint: [1.0; 4],
        }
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
