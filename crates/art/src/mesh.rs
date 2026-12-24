//! A tiny flat-shaded mesh builder. Y is up; one map tile is 1.0 x 1.0.
//! Faces are emitted counter-clockwise as seen from outside, with explicit
//! per-face normals, so any renderer can light them.

pub type V3 = [f32; 3];
pub type Rgba = [f32; 4];

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub positions: Vec<V3>,
    pub normals: Vec<V3>,
    pub colors: Vec<Rgba>,
    pub indices: Vec<u32>,
    /// How wooded the ground is at each vertex (0..1), for ground that
    /// takes on the look of its woods where no trees are drawn. Empty, or
    /// short of the vertices: none on the rest.
    pub woods: Vec<f32>,
    /// How each vertex moves as the thing rolls along (`Motion`), for
    /// wheels and the rods between them. Empty, or short of the vertices:
    /// the rest don't.
    pub motion: Vec<Motion>,
    /// Paint for fascia boards (None: cream).
    pub trim: Option<Rgba>,
    /// Shutter colour beside windows of small buildings (None: no shutters).
    pub shutters: Option<Rgba>,
    /// A mesh that will be stretched this many times along X once built
    /// (0 or 1: not stretched) puts that many more window columns along
    /// X, so the panes come out their usual width.
    pub stretch_x: f32,
    /// The doors drawn so far, and the windows with the indices each was
    /// drawn with: a window never covers a door (whichever comes first,
    /// the door takes the window's place).
    pub doors: Vec<Opening>,
    pub panes: Vec<(Opening, std::ops::Range<usize>)>,
    /// Windows left out (or taken out) for doors.
    pub panes_dropped: usize,
    /// The tops of its chimneys and stacks, where smoke comes out, each
    /// with the vertex count when it was drawn (so a part moved after
    /// drawing takes its smoke with it: `move_smoke`).
    pub smoke: Vec<(usize, V3)>,
    /// Ground kept clear, [x0, x1, z0, z1]: the drive down the side of a
    /// house to its garage out back (see `models::drive_side`). Whatever
    /// would stand on it is left out, and a fence, path or bed that runs
    /// across it is cut back to either side of it.
    pub keep_clear: Option<[f32; 4]>,
    /// What was left out or cut back for it: each piece's box, and whether
    /// it was a whole box or roof (a wall, a shed) rather than a bush, a
    /// tree, a post or what was cut off a fence or bed.
    pub cleared: Vec<(V3, V3, bool)>,
    /// Whether it's a house with its own place for a car: a garage, a
    /// carport, or a drive with the car on it (so no garage out back).
    pub own_parking: bool,
    /// How deep in drawing one thing's parts (asked about the ground kept
    /// clear only for the whole thing).
    nest: u32,
}

/// How a vertex moves as what it's part of rolls along (`Instance::rolled`):
/// worked out by the surface shader, so a train's wheels cost nothing to
/// turn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Motion {
    #[default]
    None,
    /// A wheel's: round the axle at (y, z), once for every circumference
    /// of a circle of radius `r` rolled.
    Wheel { y: f32, z: f32, r: f32 },
    /// A coupling rod's: round with the crank pins, `crank` from the axle,
    /// staying level. The two sides are a quarter turn apart.
    Rod { crank: f32, r: f32 },
    /// The far end of a connecting rod, and the crosshead it's pinned to:
    /// to and fro.
    Slide { crank: f32, r: f32 },
}

impl Motion {
    /// As the shader has it: UV.y, UV2.x and UV2.y (0: still; over 0.25 a
    /// wheel's, 0.5 a rod's, 0.75 a slide's, each plus its radius).
    pub fn code(self) -> [f32; 3] {
        match self {
            Motion::None => [0.0; 3],
            Motion::Wheel { y, z, r } => [z, y, 0.25 + r],
            Motion::Rod { crank, r } => [0.0, crank, 0.5 + r],
            Motion::Slide { crank, r } => [0.0, crank, 0.75 + r],
        }
    }
}

/// A door or window on a wall: the wall (along X, in a plane of z; or
/// along Z, in a plane of x), its span along the wall and from its foot
/// (or sill) to its top, frames, shutters and lintels included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    pub along_x: bool,
    pub plane: f32,
    pub u: [f32; 2],
    pub y: [f32; 2],
}

impl Opening {
    /// Whether two openings cover each other: on the same wall (or one
    /// just in front of the other), overlapping along it and in height.
    pub fn meets(&self, o: &Opening) -> bool {
        self.along_x == o.along_x && (self.plane - o.plane).abs() < 0.06 && self.u[0] < o.u[1] && o.u[0] < self.u[1] && self.y[0] < o.y[1] && o.y[0] < self.y[1]
    }
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn scale(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn normalize(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l > 1e-9 {
        scale(a, 1.0 / l)
    } else {
        [0.0, 1.0, 0.0]
    }
}

/// Rotate around +Y: (0,0,1) turns toward +X for positive angles
/// (matches Godot's `Basis::from_axis_angle(Vector3::UP, yaw)`).
pub fn rot_y(v: V3, yaw: f32) -> V3 {
    let (s, c) = yaw.sin_cos();
    [v[0] * c + v[2] * s, v[1], -v[0] * s + v[2] * c]
}

pub fn rgb(r: f32, g: f32, b: f32) -> Rgba {
    [r, g, b, 1.0]
}

/// Blend two colours. The alpha channel carries a material code (see
/// `mat`): a plain colour takes the other's material, otherwise the
/// dominant colour's material wins.
pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        if a[3] == 1.0 {
            b[3]
        } else if b[3] == 1.0 || t < 0.5 {
            a[3]
        } else {
            b[3]
        },
    ]
}

/// Surface materials, carried in a colour's alpha as `1 - code / 64` and
/// turned into procedural texture by the Godot surface shader (the
/// macroquad build ignores them). Plain colour is alpha 1.
pub mod mat {
    pub const PLAIN: u8 = 0;
    pub const GRASS: u8 = 1;
    pub const DIRT: u8 = 2;
    pub const SAND: u8 = 3;
    pub const ROCK: u8 = 4;
    pub const SETTS: u8 = 5;
    pub const MACADAM: u8 = 6;
    pub const ASPHALT: u8 = 7;
    pub const PAVING: u8 = 8;
    pub const PLANKS: u8 = 9;
    pub const BRICK: u8 = 10;
    pub const SIDING: u8 = 11;
    pub const STONE: u8 = 12;
    pub const STUCCO: u8 = 13;
    pub const SHINGLE: u8 = 14;
    pub const SLATE: u8 = 15;
    pub const TILE: u8 = 16;
    pub const GLASS: u8 = 17;
    pub const METAL: u8 = 18;
    pub const PAINT: u8 = 19;
    pub const CONCRETE: u8 = 20;
    pub const BALLAST: u8 = 21;
    pub const TARROOF: u8 = 22;
    pub const FOLIAGE: u8 = 23;
    pub const BARK: u8 = 24;
    pub const FLOOD: u8 = 25;
    /// Lamp glass: glows when the lamps are lit.
    pub const LAMP: u8 = 26;
    /// Open clear water in basins and reservoirs.
    pub const WATER: u8 = 27;
    /// Broadleaf crowns: turn in autumn, fall bare in winter.
    pub const LEAVES: u8 = 28;
    /// Fields: grain (wheat, oats) and row crops (corn, potatoes); the
    /// shader colours them by the season.
    pub const CROP_GRAIN: u8 = 29;
    pub const CROP_ROW: u8 = 30;
    /// Surf where water meets the shore: red runs from 1 at the bank to 0 at
    /// the strip's outer edge; the shader breaks it into moving foam.
    pub const FOAM: u8 = 31;
    /// Neon tube: glows in its own colour, faintly by day, brightly at night.
    pub const NEON: u8 = 32;
    /// A backlit plastic sign face: lit from inside at night.
    pub const BACKLIT: u8 = 33;
    /// A tail lamp: its own colour by day, glowing at night.
    pub const TAIL: u8 = 34;
    /// A vehicle's body paint: as `PAINT`, in the colour the traffic gives
    /// that car (`Instance::paint`) where it gives one.
    pub const BODY: u8 = 35;
    /// A turn signal: amber, blinking on the side the vehicle is turning
    /// to (`Instance::signal`).
    pub const SIGNAL: u8 = 36;
    /// Road markings (crosswalks, centerlines): matte paint with subtle
    /// asphalt bleed-through and tyre wear.
    pub const ROADMARK: u8 = 37;
    /// Automotive tinted glass: glossy sky reflection without night room glow.
    pub const CARGLASS: u8 = 38;
    /// Skyscraper/high-rise curtain-wall glazing: tiles crisp mullions,
    /// spandrel floor bands, and individual per-office night lights in the
    /// shader so 60-100 floor towers look rich at a fraction of the vertices.
    pub const CURTAIN: u8 = 39;

    pub const fn alpha(code: u8) -> f32 {
        1.0 - code as f32 / 64.0
    }
}

/// A colour with a surface material.
pub const fn with(c: Rgba, code: u8) -> Rgba {
    [c[0], c[1], c[2], mat::alpha(code)]
}

/// The material code a colour carries.
pub fn code_of(c: Rgba) -> u8 {
    ((1.0 - c[3]) * 64.0).round() as u8
}

/// Painted window frames and sash bars.
pub const WINDOW_FRAME: Rgba = [0.86, 0.84, 0.78, 1.0];

pub fn darken(c: Rgba, k: f32) -> Rgba {
    [c[0] * k, c[1] * k, c[2] * k, c[3]]
}

impl Mesh {
    pub fn new() -> Self {
        Self::default()
    }

    /// The part of the ground kept clear that a thing over `min..max`
    /// would stand on, if any (not asked of the parts of a thing).
    fn on_clear(&self, min: V3, max: V3) -> Option<[f32; 4]> {
        let c = self.keep_clear?;
        (self.nest == 0 && max[0] > c[0] && min[0] < c[1] && max[2] > c[2] && min[2] < c[3]).then_some(c)
    }

    /// Whether a thing over `min..max` stands on the ground kept clear,
    /// and so is left out (noted in `cleared`, `solid` if a box or roof).
    fn left_out(&mut self, min: V3, max: V3, solid: bool) -> bool {
        let out = self.on_clear(min, max).is_some();
        if out {
            self.cleared.push((min, max, solid));
        }
        out
    }

    /// Smoke comes out here (the top of a chimney or stack).
    pub fn smoke_at(&mut self, p: V3) {
        self.smoke.push((self.positions.len(), p));
    }

    /// Move the smoke of what was drawn from vertex `from` on, as its
    /// vertices were moved.
    pub fn move_smoke(&mut self, from: usize, f: impl Fn(V3) -> V3) {
        for (at, p) in self.smoke.iter_mut() {
            if *at >= from {
                *p = f(*p);
            }
        }
    }

    /// A door on the front (+Z) wall at z, centred at cx, `w` wide and `h`
    /// high (with its frame and fanlight): windows drawn over it already
    /// are taken out, and none will be drawn over it.
    pub fn mark_door(&mut self, cx: f32, z: f32, w: f32, h: f32) {
        let d = Opening { along_x: true, plane: z, u: [cx - w / 2.0 - 0.016, cx + w / 2.0 + 0.016], y: [0.0, h + 0.05] };
        for (o, r) in self.panes.iter_mut() {
            if r.start < r.end && o.meets(&d) {
                let first = self.indices[r.start];
                for i in r.clone() {
                    self.indices[i] = first;
                }
                *r = r.start..r.start;
                self.panes_dropped += 1;
            }
        }
        self.doors.push(d);
    }

    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    /// What was drawn from vertex `from` on moves as `how` says.
    pub fn moves(&mut self, from: usize, how: Motion) {
        self.motion.resize(from, Motion::None);
        self.motion.resize(self.positions.len(), how);
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Triangle with a flat normal; flipped if it would face toward `inside`.
    pub fn tri_out(&mut self, a: V3, b: V3, c: V3, color: Rgba, inside: V3) {
        let mut n = cross(sub(b, a), sub(c, a));
        let centre = scale(add(add(a, b), c), 1.0 / 3.0);
        let (b, c) = if dot(n, sub(centre, inside)) < 0.0 {
            n = scale(n, -1.0);
            (c, b)
        } else {
            (b, c)
        };
        let n = normalize(n);
        let base = self.positions.len() as u32;
        for p in [a, b, c] {
            self.positions.push(p);
            self.normals.push(n);
            self.colors.push(color);
        }
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    /// Planar quad (a,b,c,d in order around the edge), facing away from `inside`.
    pub fn quad_out(&mut self, a: V3, b: V3, c: V3, d: V3, color: Rgba, inside: V3) {
        let mut n = cross(sub(b, a), sub(c, a));
        if dot(n, n) < 1e-12 {
            n = cross(sub(c, a), sub(d, a));
        }
        let centre = scale(add(add(a, b), add(c, d)), 0.25);
        let flip = dot(n, sub(centre, inside)) < 0.0;
        let n = normalize(if flip { scale(n, -1.0) } else { n });
        let base = self.positions.len() as u32;
        let order = if flip { [a, d, c, b] } else { [a, b, c, d] };
        for p in order {
            self.positions.push(p);
            self.normals.push(n);
            self.colors.push(color);
        }
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Horizontal quad facing up.
    /// Recompute flat normals for the triangles from index `from` on (after
    /// their vertices were moved), keeping each face's outward side.
    pub fn renormal(&mut self, from: usize) {
        for tri in self.indices[from..]
            .chunks(3)
            .map(|c| [c[0] as usize, c[1] as usize, c[2] as usize])
            .collect::<Vec<_>>()
        {
            let [a, b, c] = tri;
            let mut n = cross(
                sub(self.positions[b], self.positions[a]),
                sub(self.positions[c], self.positions[a]),
            );
            if dot(n, n) < 1e-14 {
                continue;
            }
            n = normalize(n);
            // Keep the original facing.
            if dot(n, self.normals[a]) < 0.0 {
                n = scale(n, -1.0);
            }
            for v in tri {
                self.normals[v] = n;
            }
        }
    }

    /// Average vertex normals across vertices from `from_v..` that share a
    /// position and have face normals within `acos(cos_crease)` of each other,
    /// so curved vehicle shells shade smoothly while sharp creases stay crisp.
    pub fn smooth_normals_range(&mut self, from_v: usize, cos_crease: f32) {
        let len = self.positions.len();
        if from_v >= len {
            return;
        }
        let mut buckets: std::collections::HashMap<(i32, i32, i32), Vec<usize>> = std::collections::HashMap::new();
        for i in from_v..len {
            let p = self.positions[i];
            let key = (
                (p[0] * 4000.0).round() as i32,
                (p[1] * 4000.0).round() as i32,
                (p[2] * 4000.0).round() as i32,
            );
            buckets.entry(key).or_default().push(i);
        }
        let orig = self.normals[from_v..len].to_vec();
        for group in buckets.values() {
            if group.len() < 2 {
                continue;
            }
            for &i in group {
                let ni = orig[i - from_v];
                let mut acc = ni;
                for &j in group {
                    if i == j {
                        continue;
                    }
                    let nj = orig[j - from_v];
                    if dot(ni, nj) >= cos_crease {
                        acc = add(acc, nj);
                    }
                }
                self.normals[i] = normalize(acc);
            }
        }
    }

    /// A square-section beam from a to b (struts, spokes, legs, rails).
    pub fn beam(&mut self, a: V3, b: V3, r: f32, color: Rgba) {
        let (lo, hi) = ([a[0].min(b[0]) - r, a[1].min(b[1]) - r, a[2].min(b[2]) - r], [a[0].max(b[0]) + r, a[1].max(b[1]) + r, a[2].max(b[2]) + r]);
        if let Some([x0, x1, ..]) = self.on_clear(lo, hi) {
            // A rail across it is cut back to either side; anything else
            // on it is left out.
            let along_x = (b[0] - a[0]).abs() > 0.9 * dot(sub(b, a), sub(b, a)).sqrt();
            self.cleared.push(([lo[0].max(x0), lo[1], lo[2]], [hi[0].min(x1), hi[1], hi[2]], false));
            if along_x {
                let at = |x: f32| add(a, scale(sub(b, a), (x - a[0]) / (b[0] - a[0])));
                let (p, q) = if a[0] < b[0] { (a, b) } else { (b, a) };
                self.nest += 1;
                if p[0] < x0 - 0.005 {
                    self.beam(p, at(x0), r, color);
                }
                if q[0] > x1 + 0.005 {
                    self.beam(at(x1), q, r, color);
                }
                self.nest -= 1;
            }
            return;
        }
        let d = normalize(sub(b, a));
        let up = if d[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let s1 = scale(normalize(cross(d, up)), r);
        let s2 = scale(normalize(cross(d, s1)), r);
        let c = scale(add(a, b), 0.5);
        let corners = [add(s1, s2), sub(s1, s2), scale(add(s1, s2), -1.0), sub(s2, s1)];
        for k in 0..4 {
            let (p, q) = (corners[k], corners[(k + 1) % 4]);
            self.quad_out(add(a, p), add(a, q), add(b, q), add(b, p), color, c);
        }
    }

    /// Subdivided ground-hugging pad from (x0, z0) to (x1, z1) at top height
    /// `y` with a skirt down to `y - 0.035`. Respects `keep_clear`, cutting back
    /// across any driveway channel just like `flat` and low `cuboid` calls.
    pub fn pad(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, color: Rgba) {
        let (ax0, ax1) = (x0.min(x1), x0.max(x1));
        let (az0, az1) = (z0.min(z1), z0.max(z1));
        if ax1 - ax0 < 1e-4 || az1 - az0 < 1e-4 {
            return;
        }
        if let Some([cx0, cx1, ..]) = self.on_clear([ax0, 0.0, az0], [ax1, y, az1]) {
            self.cleared.push(([ax0.max(cx0), 0.0, az0], [ax1.min(cx1), y, az1], false));
            self.nest += 1;
            if ax0 < cx0 - 0.005 {
                self.pad(ax0, az0, cx0, az1, y, color);
            }
            if ax1 > cx1 + 0.005 {
                self.pad(cx1, az0, ax1, az1, y, color);
            }
            self.nest -= 1;
            return;
        }
        let nx = ((ax1 - ax0) / 0.16).ceil().clamp(2.0, 12.0) as usize;
        let nz = ((az1 - az0) / 0.16).ceil().clamp(2.0, 12.0) as usize;
        let at = |i: usize, j: usize| -> (f32, f32) {
            (ax0 + (ax1 - ax0) * i as f32 / nx as f32, az0 + (az1 - az0) * j as f32 / nz as f32)
        };
        for i in 0..nx {
            for j in 0..nz {
                let ((a, b), (c, d)) = (at(i, j), at(i + 1, j + 1));
                self.quad_out([a, y, b], [c, y, b], [c, y, d], [a, y, d], color, [0.5 * (a + c), y - 1.0, 0.5 * (b + d)]);
            }
        }
        let mid = [0.5 * (ax0 + ax1), y, 0.5 * (az0 + az1)];
        let bot = y - 0.035;
        let side = darken(color, 0.85);
        for k in 0..nx {
            for (p, q) in [(at(k, 0), at(k + 1, 0)), (at(k, nz), at(k + 1, nz))] {
                self.quad_out([p.0, bot, p.1], [q.0, bot, q.1], [q.0, y, q.1], [p.0, y, p.1], side, mid);
            }
        }
        for k in 0..nz {
            for (p, q) in [(at(0, k), at(0, k + 1)), (at(nx, k), at(nx, k + 1))] {
                self.quad_out([p.0, bot, p.1], [q.0, bot, q.1], [q.0, y, q.1], [p.0, y, p.1], side, mid);
            }
        }
    }

    pub fn flat(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, color: Rgba) {
        if let Some([cx0, cx1, ..]) = self.on_clear([x0, y, z0], [x1, y, z1]) {
            // Cut back to either side.
            self.cleared.push(([x0.max(cx0), y, z0], [x1.min(cx1), y, z1], false));
            self.nest += 1;
            if x0 < cx0 - 0.005 {
                self.flat(x0, z0, cx0, z1, y, color);
            }
            if x1 > cx1 + 0.005 {
                self.flat(cx1, z0, x1, z1, y, color);
            }
            self.nest -= 1;
            return;
        }
        self.quad_out(
            [x0, y, z0],
            [x1, y, z0],
            [x1, y, z1],
            [x0, y, z1],
            color,
            [0.5 * (x0 + x1), y - 1.0, 0.5 * (z0 + z1)],
        );
    }

    /// Axis-aligned box without a bottom face.
    pub fn cuboid(&mut self, min: V3, max: V3, side: Rgba, top: Rgba) {
        let [x0, y0, z0] = min;
        let [x1, y1, z1] = max;
        if let Some([cx0, cx1, ..]) = self.on_clear(min, max) {
            // A path, bed or step, or a fence rail running across it, is
            // cut back to either side; anything else on it is left out.
            if y1 - y0 <= 0.03 || z1 - z0 <= 0.03 {
                self.cleared.push(([x0.max(cx0), y0, z0], [x1.min(cx1), y1, z1], false));
                self.nest += 1;
                if x0 < cx0 - 0.005 {
                    self.cuboid(min, [cx0, y1, z1], side, top);
                }
                if x1 > cx1 + 0.005 {
                    self.cuboid([cx1, y0, z0], max, side, top);
                }
                self.nest -= 1;
            } else {
                self.cleared.push((min, max, true));
            }
            return;
        }
        // Tar roofs, and the plain grey flat roofs of standing buildings.
        let grey_roof = y0.abs() < 0.005 && top != side && (top[0] - top[2]).abs() < 0.04 && (top[0] - top[1]).abs() < 0.04 && (0.35..0.62).contains(&top[0]);
        if (code_of(top) == mat::TARROOF || grey_roof) && y1 - y0 >= 0.12 && x1 - x0 >= 0.14 && z1 - z0 >= 0.14 {
            self.nest += 1;
            self.flat_roof_detail(min, max, side);
            self.nest -= 1;
        }
        let c = scale(add(min, max), 0.5);
        self.quad_out(
            [x0, y1, z0],
            [x1, y1, z0],
            [x1, y1, z1],
            [x0, y1, z1],
            top,
            c,
        );
        self.quad_out(
            [x0, y0, z1],
            [x1, y0, z1],
            [x1, y1, z1],
            [x0, y1, z1],
            side,
            c,
        );
        self.quad_out(
            [x0, y0, z0],
            [x1, y0, z0],
            [x1, y1, z0],
            [x0, y1, z0],
            side,
            c,
        );
        self.quad_out(
            [x1, y0, z0],
            [x1, y0, z1],
            [x1, y1, z1],
            [x1, y1, z0],
            side,
            c,
        );
        self.quad_out(
            [x0, y0, z0],
            [x0, y0, z1],
            [x0, y1, z1],
            [x0, y1, z0],
            side,
            c,
        );
    }

    pub fn block(&mut self, min: V3, max: V3, color: Rgba) {
        self.cuboid(min, max, color, color);
    }

    /// Gable roof over the rectangle (x0,z0)-(x1,z1) at eave height `y`,
    /// ridge running along X (or Z if `along_z`).
    pub fn gable(
        &mut self,
        x0: f32,
        z0: f32,
        x1: f32,
        z1: f32,
        y: f32,
        h: f32,
        along_z: bool,
        roof: Rgba,
        wall: Rgba,
    ) {
        let o = 0.03;
        if self.left_out([x0 - o, 0.0, z0 - o], [x1 + o, y + h, z1 + o], true) {
            return;
        }
        self.nest += 1;
        self.gable_parts(x0, z0, x1, z1, y, h, along_z, roof, wall);
        self.nest -= 1;
    }

    #[allow(clippy::too_many_arguments)]
    fn gable_parts(
        &mut self,
        x0: f32,
        z0: f32,
        x1: f32,
        z1: f32,
        y: f32,
        h: f32,
        along_z: bool,
        roof: Rgba,
        wall: Rgba,
    ) {
        let inside = [0.5 * (x0 + x1), y + h * 0.3, 0.5 * (z0 + z1)];
        // Eaves and verges overhang the walls; a ridge cap runs along the top.
        // (Models are built around their tile's centre: keep the overhang on
        // the lot.)
        let o = 0.022f32.min(0.5 - x0.abs().max(x1.abs()).max(z0.abs()).max(z1.abs())).max(0.0);
        let ridge = darken(roof, 0.72);
        if !along_z {
            let zm = 0.5 * (z0 + z1);
            let ye = y - h / (0.5 * (z1 - z0)).max(1e-3) * o;
            self.quad_out([x0 - o, ye, z1 + o], [x1 + o, ye, z1 + o], [x1 + o, y + h, zm], [x0 - o, y + h, zm], roof, inside);
            self.quad_out([x0 - o, ye, z0 - o], [x1 + o, ye, z0 - o], [x1 + o, y + h, zm], [x0 - o, y + h, zm], roof, inside);
            self.tri_out([x0, y, z0], [x0, y, z1], [x0, y + h, zm], wall, inside);
            self.tri_out([x1, y, z0], [x1, y, z1], [x1, y + h, zm], wall, inside);
            self.fascia([x0 - o, ye, z1 + o], [x1 + o, ye, z1 + o], inside, Some(true), o);
            self.fascia([x0 - o, ye, z0 - o], [x1 + o, ye, z0 - o], inside, Some(false), o);
            self.beam([x0 - o, y + h + 0.003, zm], [x1 + o, y + h + 0.003, zm], 0.007, ridge);
        } else {
            let xm = 0.5 * (x0 + x1);
            let ye = y - h / (0.5 * (x1 - x0)).max(1e-3) * o;
            self.quad_out([x1 + o, ye, z0 - o], [x1 + o, ye, z1 + o], [xm, y + h, z1 + o], [xm, y + h, z0 - o], roof, inside);
            self.quad_out([x0 - o, ye, z0 - o], [x0 - o, ye, z1 + o], [xm, y + h, z1 + o], [xm, y + h, z0 - o], roof, inside);
            self.tri_out([x0, y, z0], [x1, y, z0], [xm, y + h, z0], wall, inside);
            self.tri_out([x0, y, z1], [x1, y, z1], [xm, y + h, z1], wall, inside);
            self.fascia([x1 + o, ye, z0 - o], [x1 + o, ye, z1 + o], inside, Some(true), o);
            self.fascia([x0 - o, ye, z0 - o], [x0 - o, ye, z1 + o], inside, Some(false), o);
            self.beam([xm, y + h + 0.003, z0 - o], [xm, y + h + 0.003, z1 + o], 0.007, ridge);
        }
    }

    /// A painted fascia board under an eave, from a to b (level), facing
    /// away from `inside`.
    /// `spout`: a downpipe at end a (Some(false)) or b (Some(true)), run
    /// back `set` to the wall and down to the ground, on low eaves.
    fn fascia(&mut self, a: V3, b: V3, inside: V3, spout: Option<bool>, set: f32) {
        if (a[0] - b[0]).abs() + (a[2] - b[2]).abs() < 0.08 {
            return;
        }
        let t = 0.012;
        let board = self.trim.unwrap_or([0.88, 0.86, 0.80, 1.0]);
        self.quad_out([a[0], a[1] - t, a[2]], [b[0], b[1] - t, b[2]], b, a, board, inside);
        // A gutter along the bottom of the board, just proud of it.
        let mid = [0.5 * (a[0] + b[0]), 0.0, 0.5 * (a[2] + b[2])];
        let (ox, oz) = (mid[0] - inside[0], mid[2] - inside[2]);
        let along_x = (a[0] - b[0]).abs() > (a[2] - b[2]).abs();
        let out = if along_x { [0.0, oz.signum() * 0.004] } else { [ox.signum() * 0.004, 0.0] };
        let g = [0.42, 0.42, 0.44, 1.0];
        let y = a[1] - t + 0.002;
        if [a[0], a[2], b[0], b[2]].iter().any(|c| c.abs() > 0.485) {
            return;
        }
        self.beam([a[0] + out[0], y, a[2] + out[1]], [b[0] + out[0], y, b[2] + out[1]], 0.006, g);
        // Downpipes on one- and two-storey eaves long enough to be a house's
        // (not a dormer's or a shed's).
        let len = (a[0] - b[0]).abs() + (a[2] - b[2]).abs();
        let Some(at_b) = spout else { return };
        if y > 0.8 || y < 0.12 || len < 0.3 {
            return;
        }
        let (e, f) = if at_b { (b, a) } else { (a, b) };
        // Along the gutter in from the corner, then back to the wall.
        let k = (set + 0.03) / len;
        let p = [e[0] + (f[0] - e[0]) * k + out[0], e[2] + (f[2] - e[2]) * k + out[1]];
        let set = (set - 0.002).max(0.0);
        let back = if along_x { [0.0, -oz.signum() * set] } else { [-ox.signum() * set, 0.0] };
        let w = [p[0] + back[0], p[1] + back[1]];
        let bend = y - 0.035;
        self.beam([p[0], y, p[1]], [w[0], bend, w[1]], 0.0045, g);
        self.beam([w[0], bend, w[1]], [w[0], 0.02, w[1]], 0.0045, g);
        // The shoe at the foot, turned out from the wall.
        self.beam([w[0], 0.02, w[1]], [w[0] - back[0] * 0.6, 0.004, w[1] - back[1] * 0.6], 0.0045, g);
    }

    /// Hip roof: four slopes up to a short ridge.
    pub fn hip(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, h: f32, roof: Rgba) {
        if self.left_out([x0 - 0.02, y, z0 - 0.02], [x1 + 0.02, y + h, z1 + 0.02], true) {
            return;
        }
        let (dx, dz) = (x1 - x0, z1 - z0);
        let inside = [0.5 * (x0 + x1), y + h * 0.3, 0.5 * (z0 + z1)];
        if dx < 1.2 && dz < 1.2 && h > 0.02 {
            let o = 0.004f32.min(0.5 - x0.abs().max(x1.abs()).max(z0.abs()).max(z1.abs())).max(0.0);
            self.fascia([x0 - o, y, z1 + o], [x1 + o, y, z1 + o], inside, Some(true), o);
            self.fascia([x0 - o, y, z0 - o], [x1 + o, y, z0 - o], inside, Some(false), o);
            self.fascia([x0 - o, y, z0 - o], [x0 - o, y, z1 + o], inside, None, o);
            self.fascia([x1 + o, y, z0 - o], [x1 + o, y, z1 + o], inside, None, o);
        }
        let top = y + h;
        if dx >= dz {
            let i = dz * 0.5;
            let zm = 0.5 * (z0 + z1);
            let (ra, rb) = ([x0 + i, top, zm], [x1 - i, top, zm]);
            self.quad_out([x0, y, z1], [x1, y, z1], rb, ra, roof, inside);
            self.quad_out([x0, y, z0], [x1, y, z0], rb, ra, roof, inside);
            self.tri_out([x0, y, z0], [x0, y, z1], ra, roof, inside);
            self.tri_out([x1, y, z0], [x1, y, z1], rb, roof, inside);
        } else {
            let i = dx * 0.5;
            let xm = 0.5 * (x0 + x1);
            let (ra, rb) = ([xm, top, z0 + i], [xm, top, z1 - i]);
            self.quad_out([x1, y, z0], [x1, y, z1], rb, ra, roof, inside);
            self.quad_out([x0, y, z0], [x0, y, z1], rb, ra, roof, inside);
            self.tri_out([x0, y, z0], [x1, y, z0], ra, roof, inside);
            self.tri_out([x0, y, z1], [x1, y, z1], rb, roof, inside);
        }
    }

    /// Vertical cylinder (open bottom) with a flat cap.
    pub fn cylinder(
        &mut self,
        cx: f32,
        cz: f32,
        y0: f32,
        y1: f32,
        r: f32,
        segs: usize,
        side: Rgba,
        cap: Rgba,
    ) {
        if self.left_out([cx - r, y0.min(y1), cz - r], [cx + r, y0.max(y1), cz + r], false) {
            return;
        }
        let inside = [cx, 0.5 * (y0 + y1), cz];
        let pt = |k: usize, y: f32| {
            let a = k as f32 / segs as f32 * std::f32::consts::TAU;
            [cx + r * a.cos(), y, cz + r * a.sin()]
        };
        for k in 0..segs {
            self.quad_out(
                pt(k, y0),
                pt(k + 1, y0),
                pt(k + 1, y1),
                pt(k, y1),
                side,
                inside,
            );
            self.tri_out(
                [cx, y1, cz],
                pt(k, y1),
                pt(k + 1, y1),
                cap,
                [cx, y1 - 1.0, cz],
            );
        }
    }

    /// Cylinder lying along X, from x0 to x1 (boilers, tanks).
    pub fn cylinder_x(
        &mut self,
        x0: f32,
        x1: f32,
        cy: f32,
        cz: f32,
        r: f32,
        segs: usize,
        side: Rgba,
        cap: Rgba,
    ) {
        if self.left_out([x0.min(x1), cy - r, cz - r], [x0.max(x1), cy + r, cz + r], false) {
            return;
        }
        let pt = |k: usize, x: f32| {
            let a = k as f32 / segs as f32 * std::f32::consts::TAU;
            [x, cy + r * a.cos(), cz + r * a.sin()]
        };
        let inside = [0.5 * (x0 + x1), cy, cz];
        for k in 0..segs {
            self.quad_out(
                pt(k, x0),
                pt(k + 1, x0),
                pt(k + 1, x1),
                pt(k, x1),
                side,
                inside,
            );
            self.tri_out(
                [x1, cy, cz],
                pt(k, x1),
                pt(k + 1, x1),
                cap,
                [x1 - 1.0, cy, cz],
            );
            self.tri_out(
                [x0, cy, cz],
                pt(k, x0),
                pt(k + 1, x0),
                cap,
                [x0 + 1.0, cy, cz],
            );
        }
    }

    /// Cylinder lying along Z, from z0 to z1 (headlamp housings, tailpipes,
    /// rear-mounted spare tyres).
    #[allow(clippy::too_many_arguments)]
    pub fn cylinder_z(
        &mut self,
        cx: f32,
        cy: f32,
        z0: f32,
        z1: f32,
        r: f32,
        segs: usize,
        side: Rgba,
        cap: Rgba,
    ) {
        if self.left_out([cx - r, cy - r, z0.min(z1)], [cx + r, cy + r, z0.max(z1)], false) {
            return;
        }
        let pt = |k: usize, z: f32| {
            let a = k as f32 / segs as f32 * std::f32::consts::TAU;
            [cx + r * a.cos(), cy + r * a.sin(), z]
        };
        let inside = [cx, cy, 0.5 * (z0 + z1)];
        for k in 0..segs {
            self.quad_out(
                pt(k, z0),
                pt(k + 1, z0),
                pt(k + 1, z1),
                pt(k, z1),
                side,
                inside,
            );
            self.tri_out(
                [cx, cy, z1],
                pt(k, z1),
                pt(k + 1, z1),
                cap,
                [cx, cy, z1 - 1.0],
            );
            self.tri_out(
                [cx, cy, z0],
                pt(k, z0),
                pt(k + 1, z0),
                cap,
                [cx, cy, z0 + 1.0],
            );
        }
    }

    pub fn cone(&mut self, cx: f32, cz: f32, y0: f32, y1: f32, r: f32, segs: usize, color: Rgba) {
        if self.left_out([cx - r, y0.min(y1), cz - r], [cx + r, y0.max(y1), cz + r], false) {
            return;
        }
        let inside = [cx, y0 + 0.25 * (y1 - y0), cz];
        let apex = [cx, y1, cz];
        for k in 0..segs {
            let a0 = k as f32 / segs as f32 * std::f32::consts::TAU;
            let a1 = (k + 1) as f32 / segs as f32 * std::f32::consts::TAU;
            self.tri_out(
                [cx + r * a0.cos(), y0, cz + r * a0.sin()],
                [cx + r * a1.cos(), y0, cz + r * a1.sin()],
                apex,
                color,
                inside,
            );
        }
    }

    /// Low-poly blob (octahedron stretched), for tree crowns, smoke and flames.
    /// Low-poly ellipsoid: `rings` latitude bands of `seg` facets.
    pub fn sphere(&mut self, c: V3, r: [f32; 3], color: Rgba, seg: usize, rings: usize) {
        let e = [1.0 * r[0], 1.0 * r[1], 1.0 * r[2]];
        if self.left_out(sub(c, e), add(c, e), false) {
            return;
        }
        let pt = |i: usize, j: usize| -> V3 {
            let th = std::f32::consts::PI * j as f32 / rings as f32;
            let ph = std::f32::consts::TAU * i as f32 / seg as f32;
            [
                c[0] + r[0] * th.sin() * ph.cos(),
                c[1] + r[1] * th.cos(),
                c[2] + r[2] * th.sin() * ph.sin(),
            ]
        };
        for j in 0..rings {
            for i in 0..seg {
                let (a, b) = (pt(i, j), pt(i + 1, j));
                let (d, e) = (pt(i, j + 1), pt(i + 1, j + 1));
                if j == 0 {
                    self.tri_out(a, d, e, color, c);
                } else if j == rings - 1 {
                    self.tri_out(a, b, d, color, c);
                } else {
                    self.quad_out(a, b, e, d, color, c);
                }
            }
        }
    }

    /// A scalloped evergreen bough tier: alternating drooping branch tips and
    /// indented notches around the base, tapering to `y1`, with darker shaded
    /// undersides and soft outward-upward normals.
    #[allow(clippy::too_many_arguments)]
    pub fn pine_tier(&mut self, cx: f32, cz: f32, y0: f32, y1: f32, r: f32, branches: usize, twist: f32, seed: u32, color: Rgba) {
        if self.left_out([cx - r * 1.15, y0.min(y1) - 0.02, cz - r * 1.15], [cx + r * 1.15, y0.max(y1), cz + r * 1.15], false) {
            return;
        }
        let n = branches * 2;
        let h = y1 - y0;
        let apex = [cx, y1, cz];
        let bot_c = [cx, y0 + h * 0.14, cz];
        let jit = |k: usize| {
            let mut x = seed.wrapping_mul(0x9E37_79B9) ^ (k as u32).wrapping_mul(0x85EB_CA6B);
            x ^= x >> 13;
            x = x.wrapping_mul(0xC2B2_AE35);
            x ^= x >> 16;
            (x % 1000) as f32 / 1000.0
        };
        let mut rim = Vec::with_capacity(n);
        for k in 0..n {
            let a = k as f32 / n as f32 * std::f32::consts::TAU + twist;
            let tip = k % 2 == 0;
            let rad = r * if tip { 0.94 + 0.18 * jit(k) } else { 0.62 + 0.10 * jit(k) };
            let dy = if tip { -h * (0.08 + 0.06 * jit(k + 31)) } else { h * 0.08 };
            rim.push([cx + rad * a.cos(), y0 + dy, cz + rad * a.sin()]);
        }
        let col_top = darken(color, 1.06);
        let col_tip = darken(color, 0.92);
        let col_in = darken(color, 0.72);
        let push_tri = |m: &mut Mesh, a: V3, b: V3, d: V3, ca: Rgba, cb: Rgba, cd: Rgba, up_bias: f32| {
            let base = m.positions.len() as u32;
            let fn_ = cross(sub(b, a), sub(d, a));
            let centre = scale(add(add(a, b), d), 1.0 / 3.0);
            let inside = [cx, y0 + h * 0.35, cz];
            let (b, d, cb, cd) = if dot(fn_, sub(centre, inside)) < 0.0 { (d, b, cd, cb) } else { (b, d, cb, cd) };
            for (p, col) in [(a, ca), (b, cb), (d, cd)] {
                let rad_n = normalize([p[0] - cx, up_bias * r, p[2] - cz]);
                m.positions.push(p);
                m.normals.push(rad_n);
                m.colors.push(col);
            }
            m.indices.extend_from_slice(&[base, base + 1, base + 2]);
        };
        for k in 0..n {
            let kn = (k + 1) % n;
            let c0 = if k % 2 == 0 { col_tip } else { col_in };
            let c1 = if kn % 2 == 0 { col_tip } else { col_in };
            push_tri(self, rim[k], rim[kn], apex, c0, c1, col_top, 0.65);
            // Underside cap so low camera angles see shaded dark boughs, not hollow gaps.
            let base = self.positions.len() as u32;
            let under = darken(color, 0.52);
            for p in [rim[kn], rim[k], bot_c] {
                self.positions.push(p);
                self.normals.push([0.0, -1.0, 0.0]);
                self.colors.push(under);
            }
            self.indices.extend_from_slice(&[base, base + 1, base + 2]);
        }
    }

    /// A rounded, irregular low-poly lump (tree crowns, bushes): a sphere of
    /// 10 x 5 facets with each vertex pushed in or out by `seed`, lit from
    /// above with deeper underside shading.
    pub fn lump(&mut self, c: V3, r: [f32; 3], seed: u32, color: Rgba) {
        let e = [1.3 * r[0], 1.3 * r[1], 1.3 * r[2]];
        if self.left_out(sub(c, e), add(c, e), false) {
            return;
        }
        const LON: usize = 10;
        const LAT: usize = 5;
        let jit = |k: u32| {
            let mut h = seed.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
            h ^= h >> 13;
            h = h.wrapping_mul(0xC2B2_AE35);
            h ^= h >> 16;
            0.84 + 0.32 * (h % 1000) as f32 / 1000.0
        };
        let top = [c[0], c[1] + r[1] * jit(999), c[2]];
        let bot = [c[0], c[1] - r[1] * 0.78, c[2]];
        let mut rings = Vec::new();
        for j in 1..LAT {
            let th = std::f32::consts::PI * j as f32 / LAT as f32;
            let (st, ct) = th.sin_cos();
            let twist = j as f32 * 0.48;
            let ring: Vec<V3> = (0..LON)
                .map(|k| {
                    let ph = std::f32::consts::TAU * k as f32 / LON as f32 + twist;
                    let f = jit((j * LON + k) as u32);
                    [c[0] + r[0] * st * ph.cos() * f, c[1] + r[1] * ct * f, c[2] + r[2] * st * ph.sin() * f]
                })
                .collect();
            rings.push(ring);
        }
        // Rounded normals (from the centre, ellipsoid-corrected) so the mass
        // shades softly; deeper underside ambient occlusion.
        let shade = |p: V3| {
            let t = ((p[1] - c[1]) / r[1]).clamp(-1.0, 1.0);
            darken(color, 0.78 + 0.24 * t)
        };
        let normal = |p: V3| normalize([(p[0] - c[0]) / (r[0] * r[0]), (p[1] - c[1]) / (r[1] * r[1]), (p[2] - c[2]) / (r[2] * r[2])]);
        let tri = |m: &mut Mesh, a: V3, b: V3, d: V3| {
            let n = cross(sub(b, a), sub(d, a));
            let centre = scale(add(add(a, b), d), 1.0 / 3.0);
            let (b, d) = if dot(n, sub(centre, c)) < 0.0 { (d, b) } else { (b, d) };
            let base = m.positions.len() as u32;
            for p in [a, b, d] {
                m.positions.push(p);
                m.normals.push(normal(p));
                m.colors.push(shade(p));
            }
            m.indices.extend([base, base + 1, base + 2]);
        };
        for k in 0..LON {
            let k1 = (k + 1) % LON;
            let (a, b) = (rings[0][k], rings[0][k1]);
            tri(self, a, b, top);
            for j in 0..rings.len() - 1 {
                let (p0, p1, q0, q1) = (rings[j][k], rings[j][k1], rings[j + 1][k], rings[j + 1][k1]);
                tri(self, p0, p1, q1);
                tri(self, p0, q1, q0);
            }
            let l = rings.len() - 1;
            tri(self, rings[l][k], rings[l][k1], bot);
        }
    }

    /// A tapered wooden trunk or branch segment from `a` (radius `ra`) to `b`
    /// (radius `rb`) with smooth radial normals and an end cap at `b`.
    pub fn tapered_limb(&mut self, a: V3, b: V3, ra: f32, rb: f32, sides: usize, color: Rgba) {
        let dir = sub(b, a);
        let len2 = dot(dir, dir);
        if len2 < 1e-8 || sides < 3 {
            return;
        }
        let e = ra.max(rb) * 1.1;
        if self.left_out([a[0].min(b[0]) - e, a[1].min(b[1]) - e, a[2].min(b[2]) - e], [a[0].max(b[0]) + e, a[1].max(b[1]) + e, a[2].max(b[2]) + e], false) {
            return;
        }
        let ax = normalize(dir);
        let up_ref = if ax[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        let u = normalize(cross(up_ref, ax));
        let w = normalize(cross(ax, u));
        let mid = scale(add(a, b), 0.5);
        let col_a = darken(color, 0.88);
        let col_b = color;
        let ring_pt = |c: V3, r: f32, k: usize| {
            let th = std::f32::consts::TAU * (k % sides) as f32 / sides as f32;
            let (st, ct) = th.sin_cos();
            let rad = add(scale(u, ct), scale(w, st));
            (add(c, scale(rad, r)), rad)
        };
        let push_smooth_tri = |m: &mut Self, p0: V3, n0: V3, c0: Rgba, p1: V3, n1: V3, c1: Rgba, p2: V3, n2: V3, c2: Rgba| {
            let tc = scale(add(add(p0, p1), p2), 1.0 / 3.0);
            let fn_ = cross(sub(p1, p0), sub(p2, p0));
            let (p1, n1, c1, p2, n2, c2) = if dot(fn_, sub(tc, mid)) < 0.0 {
                (p2, n2, c2, p1, n1, c1)
            } else {
                (p1, n1, c1, p2, n2, c2)
            };
            let base = m.positions.len() as u32;
            for (p, n, c) in [(p0, n0, c0), (p1, n1, c1), (p2, n2, c2)] {
                m.positions.push(p);
                m.normals.push(normalize(n));
                m.colors.push(c);
            }
            m.indices.extend([base, base + 1, base + 2]);
        };
        for k in 0..sides {
            let (a0, na0) = ring_pt(a, ra, k);
            let (a1, na1) = ring_pt(a, ra, k + 1);
            let (b0, nb0) = ring_pt(b, rb, k);
            let (b1, nb1) = ring_pt(b, rb, k + 1);
            push_smooth_tri(self, a0, na0, col_a, a1, na1, col_a, b1, nb1, col_b);
            push_smooth_tri(self, a0, na0, col_a, b1, nb1, col_b, b0, nb0, col_b);
            if rb > 0.002 {
                push_smooth_tri(self, b, ax, col_b, b0, ax, col_b, b1, ax, col_b);
            }
        }
    }

    /// A sculpted, multi-lobed broadleaf foliage spray centred at `c` with
    /// half-extents `r`, shading cohesively around `canopy_center` with a
    /// fuller dome on top and recessed underside ambient occlusion.
    pub fn foliage_tuft(&mut self, c: V3, r: [f32; 3], canopy_center: V3, seed: u32, color: Rgba) {
        let e = [1.35 * r[0], 1.25 * r[1], 1.35 * r[2]];
        if self.left_out(sub(c, e), add(c, e), false) {
            return;
        }
        const LON: usize = 12;
        const LAT: usize = 5;
        let jit = |k: u32| {
            let mut h = seed.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
            h ^= h >> 13;
            h = h.wrapping_mul(0xC2B2_AE35);
            h ^= h >> 16;
            (h % 1000) as f32 / 1000.0
        };
        let phase = jit(777) * std::f32::consts::TAU;
        let top = [c[0], c[1] + r[1] * (0.94 + 0.14 * jit(999)), c[2]];
        let bot = [c[0], c[1] - r[1] * 0.56, c[2]];
        let mut rings = Vec::new();
        for j in 1..LAT {
            let th = std::f32::consts::PI * j as f32 / LAT as f32;
            let (st, ct) = th.sin_cos();
            let twist = j as f32 * 0.42;
            let y_mul = if ct < 0.0 { 0.58 } else { 1.06 };
            let ring: Vec<V3> = (0..LON)
                .map(|k| {
                    let ph = std::f32::consts::TAU * k as f32 / LON as f32 + twist;
                    let lobe = 1.0 + 0.16 * (5.0 * ph + phase).cos() + 0.10 * (3.0 * ph - phase * 0.7).sin();
                    let f = lobe * (0.86 + 0.24 * jit((j * LON + k) as u32));
                    [c[0] + r[0] * st * ph.cos() * f, c[1] + r[1] * ct * y_mul * (0.90 + 0.18 * jit(k as u32 + 50)), c[2] + r[2] * st * ph.sin() * f]
                })
                .collect();
            rings.push(ring);
        }
        let shade = |p: V3| {
            let t = ((p[1] - c[1]) / r[1].max(1e-4)).clamp(-1.0, 1.0);
            let ao = if t < 0.0 { 0.76 + 0.18 * t } else { 0.76 + 0.28 * t };
            let d_can = p[1] - canopy_center[1];
            let crown_lift = (1.0 + d_can * 0.65).clamp(0.82, 1.14);
            darken(color, (ao * crown_lift).clamp(0.58, 1.12))
        };
        let normal = |p: V3| {
            let ln = [(p[0] - c[0]) / (r[0] * r[0]).max(1e-6), (p[1] - c[1]) / (r[1] * r[1]).max(1e-6), (p[2] - c[2]) / (r[2] * r[2]).max(1e-6)];
            let d = sub(p, canopy_center);
            let cn = if dot(d, d) > 1e-8 { normalize(d) } else { [0.0, 1.0, 0.0] };
            let blended = add(scale(normalize(ln), 0.42), scale(cn, 0.58));
            if dot(blended, blended) > 1e-8 { normalize(blended) } else { [0.0, 1.0, 0.0] }
        };
        let tri = |m: &mut Self, a: V3, b: V3, d: V3| {
            let n = cross(sub(b, a), sub(d, a));
            let centre = scale(add(add(a, b), d), 1.0 / 3.0);
            let (b, d) = if dot(n, sub(centre, c)) < 0.0 { (d, b) } else { (b, d) };
            let base = m.positions.len() as u32;
            for p in [a, b, d] {
                m.positions.push(p);
                m.normals.push(normal(p));
                m.colors.push(shade(p));
            }
            m.indices.extend([base, base + 1, base + 2]);
        };
        for k in 0..LON {
            let k1 = (k + 1) % LON;
            let (a, b) = (rings[0][k], rings[0][k1]);
            tri(self, a, b, top);
            for j in 0..rings.len() - 1 {
                let (p0, p1, q0, q1) = (rings[j][k], rings[j][k1], rings[j + 1][k], rings[j + 1][k1]);
                tri(self, p0, p1, q1);
                tri(self, p0, q1, q0);
            }
            let l = rings.len() - 1;
            tri(self, rings[l][k], rings[l][k1], bot);
        }
    }

    /// A whorl of individual 3D evergreen needle bough paddles radiating from
    /// `(cx, y, cz)`: raised spine ridge, feathered downturned side edges,
    /// drooping mid-span with slight tip lift, and deep shaded undersides.
    #[allow(clippy::too_many_arguments)]
    pub fn bough_whorl(&mut self, cx: f32, cz: f32, y: f32, r: f32, droop: f32, thickness: f32, fronds: usize, twist: f32, seed: u32, color: Rgba) {
        if fronds == 0 || self.left_out([cx - r * 1.25, y - droop.abs() - thickness - 0.02, cz - r * 1.25], [cx + r * 1.25, y + thickness + 0.04, cz + r * 1.25], false) {
            return;
        }
        let jit = |k: usize| {
            let mut h = seed.wrapping_mul(0x9E37_79B9) ^ (k as u32).wrapping_mul(0x85EB_CA6B);
            h ^= h >> 13;
            h = h.wrapping_mul(0xC2B2_AE35);
            h ^= h >> 16;
            (h % 1000) as f32 / 1000.0
        };
        let top_c = darken(color, 1.08);
        let mid_c = color;
        let edge_c = darken(color, 0.86);
        let under_c = darken(color, 0.56);
        for k in 0..fronds {
            let ang = k as f32 / fronds as f32 * std::f32::consts::TAU + twist + (jit(k * 7 + 1) - 0.5) * 0.24;
            let (sa, ca) = ang.sin_cos();
            let dir = [ca, 0.0, sa];
            let perp = [-sa, 0.0, ca];
            let flen = r * (0.90 + 0.24 * jit(k * 7 + 2));
            let fdroop = droop * (0.85 + 0.30 * jit(k * 7 + 3));
            let w_base = r * 0.10;
            let w_mid = r * (0.29 + 0.07 * jit(k * 7 + 4));
            let w_tip = r * 0.09;

            let root = [cx + dir[0] * (r * 0.03), y + thickness * 0.18, cz + dir[2] * (r * 0.03)];
            let mid_pt = [cx + dir[0] * (flen * 0.52), y - fdroop * 0.35, cz + dir[2] * (flen * 0.52)];
            let tip_pt = [cx + dir[0] * flen, y - fdroop * 0.80, cz + dir[2] * flen];

            let root_top = [root[0], root[1] + thickness * 0.55, root[2]];
            let mid_top = [mid_pt[0], mid_pt[1] + thickness * 0.85, mid_pt[2]];
            let tip_top = [tip_pt[0], tip_pt[1] + thickness * 0.25, tip_pt[2]];
            let mid_bot = [mid_pt[0], mid_pt[1] - thickness * 0.38, mid_pt[2]];

            let r_l = add(root, scale(perp, w_base));
            let r_r = sub(root, scale(perp, w_base));
            let m_l = add(mid_pt, scale(perp, w_mid));
            let m_r = sub(mid_pt, scale(perp, w_mid));
            let t_l = add(tip_pt, scale(perp, w_tip));
            let t_r = sub(tip_pt, scale(perp, w_tip));

            let inside = mid_pt;
            let push_tri = |m: &mut Self, p0: V3, c0: Rgba, p1: V3, c1: Rgba, p2: V3, c2: Rgba| {
                let tc = scale(add(add(p0, p1), p2), 1.0 / 3.0);
                let mut fn_ = cross(sub(p1, p0), sub(p2, p0));
                let (p1, c1, p2, c2) = if dot(fn_, sub(tc, inside)) < 0.0 {
                    fn_ = scale(fn_, -1.0);
                    (p2, c2, p1, c1)
                } else {
                    (p1, c1, p2, c2)
                };
                if dot(fn_, fn_) < 1e-12 {
                    return;
                }
                let n = normalize(fn_);
                let base = m.positions.len() as u32;
                for (p, col) in [(p0, c0), (p1, c1), (p2, c2)] {
                    m.positions.push(p);
                    m.normals.push(n);
                    m.colors.push(col);
                }
                m.indices.extend([base, base + 1, base + 2]);
            };

            // Upper ridged foliage planes (inner -> mid -> tip).
            push_tri(self, root_top, mid_c, r_l, edge_c, m_l, edge_c);
            push_tri(self, root_top, mid_c, m_l, edge_c, mid_top, top_c);
            push_tri(self, root_top, mid_c, mid_top, top_c, m_r, edge_c);
            push_tri(self, root_top, mid_c, m_r, edge_c, r_r, edge_c);

            push_tri(self, mid_top, top_c, m_l, edge_c, t_l, edge_c);
            push_tri(self, mid_top, top_c, t_l, edge_c, tip_top, top_c);
            push_tri(self, mid_top, top_c, tip_top, top_c, t_r, edge_c);
            push_tri(self, mid_top, top_c, t_r, edge_c, m_r, edge_c);

            // Underside shaded bough planes so low angles stay solid & deep.
            push_tri(self, r_l, under_c, root, under_c, mid_bot, under_c);
            push_tri(self, r_l, under_c, mid_bot, under_c, m_l, edge_c);
            push_tri(self, r_r, under_c, mid_bot, under_c, root, under_c);
            push_tri(self, m_r, edge_c, mid_bot, under_c, r_r, under_c);

            push_tri(self, m_l, edge_c, mid_bot, under_c, t_l, edge_c);
            push_tri(self, tip_top, under_c, t_l, edge_c, mid_bot, under_c);
            push_tri(self, tip_top, under_c, mid_bot, under_c, t_r, edge_c);
            push_tri(self, m_r, edge_c, t_r, edge_c, mid_bot, under_c);
        }
    }

    pub fn blob(&mut self, c: V3, r: [f32; 3], color: Rgba) {
        let e = [1.0 * r[0], 1.0 * r[1], 1.0 * r[2]];
        if self.left_out(sub(c, e), add(c, e), false) {
            return;
        }
        let p = [
            [c[0] + r[0], c[1], c[2]],
            [c[0], c[1], c[2] + r[2]],
            [c[0] - r[0], c[1], c[2]],
            [c[0], c[1], c[2] - r[2]],
        ];
        let top = [c[0], c[1] + r[1], c[2]];
        let bot = [c[0], c[1] - r[1], c[2]];
        for k in 0..4 {
            let (a, b) = (p[k], p[(k + 1) % 4]);
            self.tri_out(a, b, top, color, c);
            self.tri_out(a, b, bot, darken(color, 0.8), c);
        }
    }

    /// What sits on a flat tar roof: a coping round the parapet, and on a
    /// big enough roof a hatch, plant boxes and a vent stack.
    fn flat_roof_detail(&mut self, min: V3, max: V3, wall: Rgba) {
        let [x0, _, z0] = min;
        let [x1, y1, z1] = max;
        let coping = [0.5 * wall[0] + 0.38, 0.5 * wall[1] + 0.37, 0.5 * wall[2] + 0.35, 1.0];
        let (t, h) = (0.012, 0.018);
        self.block([x0, y1, z0], [x1, y1 + h, z0 + t], coping);
        self.block([x0, y1, z1 - t], [x1, y1 + h, z1], coping);
        self.block([x0, y1, z0 + t], [x0 + t, y1 + h, z1 - t], coping);
        self.block([x1 - t, y1, z0 + t], [x1, y1 + h, z1 - t], coping);
        let (w, d) = (x1 - x0, z1 - z0);
        let grey = [0.62, 0.63, 0.64, 1.0];
        // A roof hatch near one corner.
        let (hx, hz) = (x0 + 0.06 * w.min(1.0) + 0.03, z0 + 0.06 * d.min(1.0) + 0.03);
        self.block([hx, y1, hz], [hx + 0.04, y1 + 0.025, hz + 0.04], [0.48, 0.46, 0.44, 1.0]);
        if w >= 0.3 && d >= 0.25 {
            // Plant: two boxes, and a vent stack.
            let (cx, cz) = (x0 + w * 0.62, z0 + d * 0.55);
            self.block([cx, y1, cz], [cx + 0.07, y1 + 0.04, cz + 0.05], grey);
            self.block([cx + 0.09, y1, cz], [cx + 0.14, y1 + 0.035, cz + 0.05], grey);
            self.block([x0 + w * 0.3, y1, z1 - 0.07], [x0 + w * 0.3 + 0.015, y1 + 0.06, z1 - 0.055], [0.30, 0.30, 0.32, 1.0]);
        }
    }

    /// A flat sheet at height y over x0..x1, z0..z1, cut into n by n
    /// squares (so it can bend where it is draped over the ground), with
    /// its edge carried `skirt` down below it.
    #[allow(clippy::too_many_arguments)]
    pub fn sheet(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, n: usize, skirt: f32, color: Rgba) {
        if self.left_out([x0.min(x1), y - skirt, z0.min(z1)], [x0.max(x1), y, z0.max(z1)], false) {
            return;
        }
        let at = |i: usize, j: usize| -> (f32, f32) { (x0 + (x1 - x0) * i as f32 / n as f32, z0 + (z1 - z0) * j as f32 / n as f32) };
        for i in 0..n {
            for j in 0..n {
                let ((a, b), (c, d)) = (at(i, j), at(i + 1, j + 1));
                self.quad_out([a, y, b], [c, y, b], [c, y, d], [a, y, d], color, [0.5 * (a + c), y - 1.0, 0.5 * (b + d)]);
            }
        }
        let mid = [0.5 * (x0 + x1), y, 0.5 * (z0 + z1)];
        for k in 0..n {
            for (p, q) in [(at(k, 0), at(k + 1, 0)), (at(k, n), at(k + 1, n)), (at(0, k), at(0, k + 1)), (at(n, k), at(n, k + 1))] {
                self.quad_out([p.0, y - skirt, p.1], [q.0, y - skirt, q.1], [q.0, y, q.1], [p.0, y, p.1], color, mid);
            }
        }
    }

    /// A row of windows on the four walls of a box: `floors` storeys,
    /// `cols` windows per storey along X sides and `cols_z` along Z sides.
    pub fn windows(
        &mut self,
        min: V3,
        max: V3,
        floors: usize,
        cols: usize,
        cols_z: usize,
        color: Rgba,
    ) {
        let [x0, y0, z0] = min;
        let [x1, y1, z1] = max;
        let fh = (y1 - y0) / floors as f32;
        let e = 0.006;
        let inside = scale(add(min, max), 0.5);
        // A walled box standing on the ground gets a stone plinth.
        if y0.abs() < 0.005 && fh > 0.08 {
            let (ph, o) = ((fh * 0.16).min(0.03), 0.004);
            let stone = [0.44, 0.42, 0.39, 1.0];
            self.quad_out([x0 - o, 0.0, z1 + o], [x1 + o, 0.0, z1 + o], [x1 + o, ph, z1 + o], [x0 - o, ph, z1 + o], stone, inside);
            self.quad_out([x0 - o, 0.0, z0 - o], [x1 + o, 0.0, z0 - o], [x1 + o, ph, z0 - o], [x0 - o, ph, z0 - o], stone, inside);
            self.quad_out([x0 - o, 0.0, z0 - o], [x0 - o, 0.0, z1 + o], [x0 - o, ph, z1 + o], [x0 - o, ph, z0 - o], stone, inside);
            self.quad_out([x1 + o, 0.0, z0 - o], [x1 + o, 0.0, z1 + o], [x1 + o, ph, z1 + o], [x1 + o, ph, z0 - o], stone, inside);
            self.quad_out([x0 - o, ph, z0 - o], [x1 + o, ph, z0 - o], [x1 + o, ph, z1 + o], [x0 - o, ph, z1 + o], stone, scale(add(inside, [0.0, -10.0, 0.0]), 1.0));
        }
        for f in 0..floors {
            let wy0 = y0 + fh * (f as f32 + 0.3);
            let wy1 = y0 + fh * (f as f32 + 0.75);
            let cols = if self.stretch_x > 1.0 { (cols as f32 * self.stretch_x).round() as usize } else { cols };
            for (n, along_x) in [(cols, true), (cols_z, false)] {
                if n == 0 {
                    continue;
                }
                let (a0, a1) = if along_x { (x0, x1) } else { (z0, z1) };
                let w = (a1 - a0) / n as f32;
                for i in 0..n {
                    let u0 = a0 + w * (i as f32 + 0.25);
                    let u1 = a0 + w * (i as f32 + 0.75);
                    let sides: [f32; 2] = if along_x { [z0, z1] } else { [x0, x1] };
                    for (k, plane) in sides.into_iter().enumerate() {
                        let out = if k == 0 { -1.0 } else { 1.0 };
                        // A point on this face: u along it, y up, d out from the wall.
                        let p = |u: f32, y: f32, d: f32| -> V3 {
                            if along_x { [u, y, plane + out * d] } else { [plane + out * d, y, u] }
                        };
                        let fw = (u1 - u0) * 0.09;
                        // No window over a door: the door takes its place.
                        let shut = self.shutters.is_some() && floors <= 3 && n <= 4;
                        let reach = if shut { (u1 - u0) * 0.42 + fw * 0.3 } else { fw };
                        let pane = Opening { along_x, plane, u: [u0 - reach, u1 + reach], y: [wy0 - fw * 0.8, wy1 + fw * 1.5] };
                        if self.doors.iter().any(|d| d.meets(&pane)) {
                            self.panes_dropped += 1;
                            continue;
                        }
                        let start = self.indices.len();
                        self.quad_out(p(u0, wy0, e), p(u1, wy0, e), p(u1, wy1, e), p(u0, wy1, e), color, inside);
                        // Painted frame, a sash bar and a mullion, and a sill.
                        let d = e + 0.002;
                        let frame = WINDOW_FRAME;
                        for (ua, ub, ya, yb) in [
                            (u0, u1, wy0, wy0 + fw),
                            (u0, u1, wy1 - fw, wy1),
                            (u0, u0 + fw, wy0, wy1),
                            (u1 - fw, u1, wy0, wy1),
                            (0.5 * (u0 + u1) - fw * 0.35, 0.5 * (u0 + u1) + fw * 0.35, wy0, wy1),
                            (u0, u1, wy0 + (wy1 - wy0) * 0.55 - fw * 0.35, wy0 + (wy1 - wy0) * 0.55 + fw * 0.35),
                        ] {
                            self.quad_out(p(ua, ya, d), p(ub, ya, d), p(ub, yb, d), p(ua, yb, d), frame, inside);
                        }
                        let sill = [0.70, 0.67, 0.60, 1.0];
                        // Shutters either side on a small building.
                        if let Some(sc) = self.shutters.filter(|_| floors <= 3 && n <= 4) {
                            let sw = (u1 - u0) * 0.42;
                            for (a, b) in [(u0 - sw - fw * 0.3, u0 - fw * 0.3), (u1 + fw * 0.3, u1 + sw + fw * 0.3)] {
                                self.quad_out(p(a, wy0, d), p(b, wy0, d), p(b, wy1, d), p(a, wy1, d), sc, inside);
                                // a rail across each, darker
                                let rc = [sc[0] * 0.7, sc[1] * 0.7, sc[2] * 0.7, 1.0];
                                let ym = 0.5 * (wy0 + wy1);
                                self.quad_out(p(a, ym - fw * 0.3, d + 0.001), p(b, ym - fw * 0.3, d + 0.001), p(b, ym + fw * 0.3, d + 0.001), p(a, ym + fw * 0.3, d + 0.001), rc, inside);
                            }
                        }
                        // A lintel over the window.
                        let (la, lb) = (u0 - fw * 0.8, u1 + fw * 0.8);
                        let (ly0, ly1) = (wy1 + fw * 0.4, wy1 + fw * 1.5);
                        self.quad_out(p(la, ly0, d + 0.004), p(lb, ly0, d + 0.004), p(lb, ly1, d + 0.004), p(la, ly1, d + 0.004), sill, inside);
                        let (sa, sb, sy) = (u0 - fw, u1 + fw, wy0 - fw * 0.8);
                        self.quad_out(p(sa, sy, d + 0.008), p(sb, sy, d + 0.008), p(sb, wy0, d + 0.008), p(sa, wy0, d + 0.008), sill, inside);
                        self.quad_out(p(sa, wy0, 0.0), p(sb, wy0, 0.0), p(sb, wy0, d + 0.008), p(sa, wy0, d + 0.008), sill, inside);
                        self.panes.push((pane, start..self.indices.len()));
                    }
                }
            }
        }
    }

    /// Append another mesh, rotated by `yaw` and moved by `offset`.
    pub fn append(&mut self, other: &Mesh, yaw: f32, offset: V3) {
        if self.keep_clear.is_some() && !other.positions.is_empty() {
            let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
            for p in &other.positions {
                let q = add(rot_y(*p, yaw), offset);
                for k in 0..3 {
                    lo[k] = lo[k].min(q[k]);
                    hi[k] = hi[k].max(q[k]);
                }
            }
            if self.left_out(lo, hi, false) {
                return;
            }
        }
        let base = self.positions.len() as u32;
        for (p, n) in other.positions.iter().zip(&other.normals) {
            self.positions.push(add(rot_y(*p, yaw), offset));
            self.normals.push(rot_y(*n, yaw));
        }
        self.colors.extend_from_slice(&other.colors);
        if !other.woods.is_empty() {
            self.woods.resize(base as usize, 0.0);
            self.woods.extend_from_slice(&other.woods);
        }
        // (Wheels keep turning on a part that's moved but not turned.)
        if !other.motion.is_empty() && yaw == 0.0 {
            self.motion.resize(base as usize, Motion::None);
            self.motion.extend(other.motion.iter().map(|m| match *m {
                Motion::Wheel { y, z, r } => Motion::Wheel { y: y + offset[1], z: z + offset[2], r },
                m => m,
            }));
        }
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    /// Axis-aligned bounds (min, max).
    pub fn bounds(&self) -> (V3, V3) {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for p in &self.positions {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        (lo, hi)
    }

    /// Bake simple sun + sky lighting into the vertex colours (for renderers
    /// without lights, like the macroquad preview). Godot lights it for real.
    pub fn baked(&self, sun: V3) -> Mesh {
        let sun = normalize(sun);
        let mut m = self.clone();
        for (c, n) in m.colors.iter_mut().zip(&self.normals) {
            let diffuse = dot(*n, sun).max(0.0);
            let sky = 0.5 + 0.5 * n[1];
            let k = 0.42 + 0.48 * diffuse + 0.18 * sky;
            *c = [c[0] * k, c[1] * k, c[2] * k, c[3]];
        }
        m
    }
}
