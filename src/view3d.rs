//! 3D view for the macroquad build, drawing the `era-art` models.
//! macroquad has no lights, so sun and sky shading are computed per vertex
//! here; the Godot front end lights the same meshes properly.

use std::collections::HashMap;

use era_art::mesh::{Mesh as ArtMesh, V3, dot, normalize, rot_y};
use era_art::{Instance, Model, Overlay, SceneState, Traffic, terrain};
use era_shift::sim::*;
use macroquad::models::{Mesh as MqMesh, Vertex, draw_mesh};
use macroquad::prelude::*;

const SUN: V3 = [0.45, 0.8, 0.35];
const MAX_VERTS: usize = 60_000;

pub struct View3D {
    pub target: Vec2,
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    models: HashMap<Model, ArtMesh>,
    terrain: Vec<MqMesh>,
    terrain_key: Option<(u32, Overlay, usize)>,
    scene: SceneState,
    pub traffic: Traffic,
    pub clock: f32,
    rotate_from: Option<(Vec2, f32, f32)>,
}

fn shade(n: V3) -> f32 {
    let d = dot(n, normalize(SUN)).max(0.0);
    0.42 + 0.48 * d + 0.18 * (0.5 + 0.5 * n[1])
}

fn to_u8(c: f32) -> u8 {
    (c.clamp(0.0, 1.0) * 255.0) as u8
}

/// Split a big art mesh into u16-indexed macroquad meshes with baked light.
fn upload(m: &ArtMesh) -> Vec<MqMesh> {
    let mut out = Vec::new();
    let mut verts: Vec<Vertex> = Vec::new();
    let mut idx: Vec<u16> = Vec::new();
    let mut remap: HashMap<u32, u16> = HashMap::new();
    for tri in m.indices.chunks(3) {
        if verts.len() + 3 > MAX_VERTS {
            out.push(MqMesh { vertices: std::mem::take(&mut verts), indices: std::mem::take(&mut idx), texture: None });
            remap.clear();
        }
        for &i in tri {
            let k = *remap.entry(i).or_insert_with(|| {
                let p = m.positions[i as usize];
                let c = m.colors[i as usize];
                let s = shade(m.normals[i as usize]);
                verts.push(Vertex {
                    position: vec3(p[0], p[1], p[2]),
                    uv: vec2(0.0, 0.0),
                    color: [to_u8(c[0] * s), to_u8(c[1] * s), to_u8(c[2] * s), 255],
                    normal: vec4(0.0, 0.0, 0.0, 0.0),
                });
                (verts.len() - 1) as u16
            });
            idx.push(k);
        }
    }
    if !idx.is_empty() {
        out.push(MqMesh { vertices: verts, indices: idx, texture: None });
    }
    out
}

impl View3D {
    pub fn new() -> Self {
        let models = Model::all().into_iter().map(|m| (m, m.build())).collect();
        View3D {
            target: vec2(32.0, 32.0),
            yaw: 0.6,
            pitch: 0.85,
            dist: 38.0,
            models,
            terrain: Vec::new(),
            terrain_key: None,
            scene: SceneState::new(),
            traffic: Traffic::new(7),
            clock: 0.0,
            rotate_from: None,
        }
    }

    pub fn camera(&self) -> Camera3D {
        let t = vec3(self.target.x, 0.0, self.target.y);
        let off = vec3(
            self.dist * self.pitch.cos() * self.yaw.sin(),
            self.dist * self.pitch.sin(),
            self.dist * self.pitch.cos() * self.yaw.cos(),
        );
        Camera3D { position: t + off, target: t, up: vec3(0.0, 1.0, 0.0), fovy: 0.75, ..Default::default() }
    }

    /// Tile under a screen point (ray cast onto the ground).
    pub fn pick(&self, sp: Vec2) -> Option<(usize, usize)> {
        let inv = self.camera().matrix().inverse();
        let ndc = vec2(sp.x / screen_width() * 2.0 - 1.0, 1.0 - sp.y / screen_height() * 2.0);
        let a = inv.project_point3(vec3(ndc.x, ndc.y, -1.0));
        let b = inv.project_point3(vec3(ndc.x, ndc.y, 1.0));
        let d = b - a;
        if d.y.abs() < 1e-6 {
            return None;
        }
        let t = -a.y / d.y;
        if t < 0.0 {
            return None;
        }
        let p = a + d * t;
        (p.x >= 0.0 && p.z >= 0.0 && (p.x as usize) < W && (p.z as usize) < H).then(|| (p.x as usize, p.z as usize))
    }

    /// Camera controls. Returns true if the mouse was used for the camera.
    pub fn input(&mut self, mouse: Vec2, over_map: bool) {
        let dt = get_frame_time();
        let speed = self.dist * 0.9 * dt;
        let (s, c) = self.yaw.sin_cos();
        let fwd = vec2(-s, -c);
        let right = vec2(c, -s);
        if is_key_down(KeyCode::Up) {
            self.target += fwd * speed;
        }
        if is_key_down(KeyCode::Down) {
            self.target -= fwd * speed;
        }
        if is_key_down(KeyCode::Left) {
            self.target -= right * speed;
        }
        if is_key_down(KeyCode::Right) {
            self.target += right * speed;
        }
        if is_key_down(KeyCode::Comma) {
            self.yaw += 1.5 * dt;
        }
        if is_key_down(KeyCode::Period) {
            self.yaw -= 1.5 * dt;
        }
        let (_, wheel) = mouse_wheel();
        if wheel != 0.0 && over_map {
            self.dist = (self.dist * if wheel > 0.0 { 0.88 } else { 1.0 / 0.88 }).clamp(4.0, 90.0);
        }
        // Right-drag orbits, middle-drag pans.
        if is_mouse_button_pressed(MouseButton::Right) && over_map {
            self.rotate_from = Some((mouse, self.yaw, self.pitch));
        }
        if let Some((m0, y0, p0)) = self.rotate_from {
            if is_mouse_button_down(MouseButton::Right) {
                let d = mouse - m0;
                self.yaw = y0 - d.x * 0.006;
                self.pitch = (p0 + d.y * 0.004).clamp(0.25, 1.45);
            } else {
                self.rotate_from = None;
            }
        }
        if is_mouse_button_down(MouseButton::Middle) {
            let d = mouse_delta_position();
            self.target += (right * d.x - fwd * d.y) * self.dist * 0.6;
        }
        self.target = self.target.clamp(vec2(0.0, 0.0), vec2(W as f32, H as f32));
    }

    pub fn reset(&mut self) {
        *self = View3D { models: std::mem::take(&mut self.models), ..View3D::new() };
    }

    fn draw_instances(&self, list: &[Instance]) {
        let mut verts: Vec<Vertex> = Vec::with_capacity(MAX_VERTS);
        let mut idx: Vec<u16> = Vec::with_capacity(MAX_VERTS * 2);
        let flush = |verts: &mut Vec<Vertex>, idx: &mut Vec<u16>| {
            if !idx.is_empty() {
                draw_mesh(&MqMesh { vertices: std::mem::take(verts), indices: std::mem::take(idx), texture: None });
            }
        };
        for inst in list {
            let Some(m) = self.models.get(&inst.model) else { continue };
            if verts.len() + m.positions.len() > MAX_VERTS {
                flush(&mut verts, &mut idx);
            }
            let base = verts.len() as u16;
            for k in 0..m.positions.len() {
                let p = m.positions[k];
                let p = [p[0] * inst.scale[0], p[1] * inst.scale[1], p[2] * inst.scale[2]];
                let p = rot_y(p, inst.yaw);
                let n = rot_y(m.normals[k], inst.yaw);
                let l = shade(n);
                let c = m.colors[k];
                verts.push(Vertex {
                    position: vec3(p[0] + inst.pos[0], p[1] + inst.pos[1], p[2] + inst.pos[2]),
                    uv: vec2(0.0, 0.0),
                    color: [to_u8(c[0] * inst.tint[0] * l), to_u8(c[1] * inst.tint[1] * l), to_u8(c[2] * inst.tint[2] * l), 255],
                    normal: vec4(0.0, 0.0, 0.0, 0.0),
                });
            }
            idx.extend(m.indices.iter().map(|&i| base + i as u16));
        }
        flush(&mut verts, &mut idx);
    }

    /// Draw the city. `cells` are highlighted (tool preview / hover).
    pub fn draw(&mut self, w: &World, ov: Overlay, sim_running: bool, cells: &[usize], cell_color: Color) {
        let dt = get_frame_time().min(0.1);
        self.clock += dt;
        let key = (w.month, ov, w.tiles.iter().filter(|t| t.kind != Kind::Empty).count());
        if self.terrain_key != Some(key) {
            self.terrain = upload(&terrain::terrain(w, ov));
            self.terrain_key = Some(key);
        }
        if sim_running || self.traffic.vehicles.is_empty() {
            self.traffic.update(w, if sim_running { dt } else { 0.0 });
        }
        clear_background(Color::new(0.62, 0.74, 0.86, 1.0));
        set_camera(&self.camera());
        for m in &self.terrain {
            draw_mesh(m);
        }
        let mut list = self.scene.instances(w, ov, self.clock);
        list.extend(self.traffic.instances());
        era_art::scene::lift(w, &mut list);
        self.draw_instances(&list);
        // Highlights
        for &i in cells {
            let (x, z) = ((i % W) as f32, (i / W) as f32);
            draw_cube(vec3(x + 0.5, 0.03, z + 0.5), vec3(0.96, 0.05, 0.96), None, cell_color);
        }
        set_default_camera();
    }
}
