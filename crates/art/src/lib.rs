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
