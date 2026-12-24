//! Meshes put together as Godot's arrays take them, on whatever thread
//! made them: the game's own has only to hand them over.

use era_art::chunks::BakedMesh;
use era_art::mesh::{Mesh, code_of, mat};
use godot::builtin::{Color, PackedColorArray, PackedInt32Array, PackedVector2Array, PackedVector3Array, VarArray, Vector2, Vector3};
use godot::classes::ArrayMesh;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::prelude::*;

#[derive(Default)]
pub struct ReadyMesh {
    verts: Vec<Vector3>,
    normals: Vec<Vector3>,
    colors: Vec<Color>,
    uvs: Vec<Vector2>,
    /// A building block's, and things' with wheels.
    uv2s: Vec<Vector2>,
    indices: Vec<i32>,
}

fn v3s(v: &[[f32; 3]]) -> Vec<Vector3> {
    v.iter().map(|p| Vector3::new(p[0], p[1], p[2])).collect()
}

fn v2s(v: &[[f32; 2]]) -> Vec<Vector2> {
    v.iter().map(|p| Vector2::new(p[0], p[1])).collect()
}

fn colours(v: &[[f32; 4]]) -> Vec<Color> {
    v.iter().map(|c| Color::from_rgba(c[0], c[1], c[2], c[3])).collect()
}

/// (Godot winds its triangles the other way.)
fn wound(v: &[u32]) -> Vec<i32> {
    let mut out = Vec::with_capacity(v.len());
    for t in v.chunks(3) {
        out.extend_from_slice(&[t[0] as i32, t[2] as i32, t[1] as i32]);
    }
    out
}

impl ReadyMesh {
    pub fn of(m: &Mesh) -> ReadyMesh {
        // Each run of glass vertices (a window pane) gets its own random
        // seed in UV.x, so the shader can light windows one by one at night.
        // UV.y is how wooded the ground is; or, with UV2, how a wheel or a
        // rod moves (`mesh::Motion::code`).
        let mut run = 0u32;
        let mut prev_glass = false;
        let uvs = m
            .colors
            .iter()
            .enumerate()
            .map(|(k, c)| {
                let glass = code_of(*c) == mat::GLASS;
                if glass && !prev_glass {
                    run += 1;
                }
                prev_glass = glass;
                let v = m.motion.get(k).map_or(0.0, |w| w.code()[0]) + m.woods.get(k).copied().unwrap_or(0.0);
                Vector2::new(if glass { ((run as f32) * 0.618_034).fract() } else { 0.0 }, v)
            })
            .collect();
        let uv2s = if m.motion.is_empty() {
            Vec::new()
        } else {
            (0..m.positions.len())
                .map(|k| {
                    let [_, y, kind] = m.motion.get(k).copied().unwrap_or_default().code();
                    Vector2::new(y, kind)
                })
                .collect()
        };
        ReadyMesh { verts: v3s(&m.positions), normals: v3s(&m.normals), colors: colours(&m.colors), uvs, uv2s, indices: wound(&m.indices) }
    }

    /// A baked block, with `TEX_UV = [seed, base_y]` and `TEX_UV2 = [look,
    /// baked_flag]`.
    pub fn baked(m: &BakedMesh) -> ReadyMesh {
        ReadyMesh { verts: v3s(&m.positions), normals: v3s(&m.normals), colors: colours(&m.colors), uvs: v2s(&m.uv), uv2s: v2s(&m.uv2), indices: wound(&m.indices) }
    }

    pub fn verts(&self) -> usize {
        self.verts.len()
    }

    pub fn give(&self) -> Gd<ArrayMesh> {
        let mut mesh = ArrayMesh::new_gd();
        if self.indices.is_empty() {
            return mesh;
        }
        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        arrays.set(ArrayType::VERTEX.ord() as usize, &PackedVector3Array::from(self.verts.as_slice()).to_variant());
        arrays.set(ArrayType::NORMAL.ord() as usize, &PackedVector3Array::from(self.normals.as_slice()).to_variant());
        arrays.set(ArrayType::COLOR.ord() as usize, &PackedColorArray::from(self.colors.as_slice()).to_variant());
        arrays.set(ArrayType::TEX_UV.ord() as usize, &PackedVector2Array::from(self.uvs.as_slice()).to_variant());
        if !self.uv2s.is_empty() {
            arrays.set(ArrayType::TEX_UV2.ord() as usize, &PackedVector2Array::from(self.uv2s.as_slice()).to_variant());
        }
        arrays.set(ArrayType::INDEX.ord() as usize, &PackedInt32Array::from(self.indices.as_slice()).to_variant());
        mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays.upcast_any_array());
        mesh
    }
}
