//! Tool icons (from the tile game, and six for the free world's own
//! tools), drawn in code: a tiny anti-aliased rasteriser and one small
//! picture per tool. Icons use two colours from the UI palette (`ink` and
//! `accent`), so they reskin with the era's theme.

/// RGBA, 0..1.
pub type Col = [f32; 4];

/// Icon size in pixels, and the supersampling factor.
pub const SIZE: usize = 34;
const SS: usize = 4;
const BIG: usize = SIZE * SS;

enum Shape {
    Rect(f32, f32, f32, f32),
    Circle(f32, f32, f32),
    Ring(f32, f32, f32, f32),
    Poly(Vec<(f32, f32)>),
    Line((f32, f32), (f32, f32), f32),
}

impl Shape {
    /// Does the shape cover point (x, y) (unit coordinates, y down)?
    fn hit(&self, x: f32, y: f32) -> bool {
        match self {
            Shape::Rect(x0, y0, x1, y1) => x >= *x0 && x <= *x1 && y >= *y0 && y <= *y1,
            Shape::Circle(cx, cy, r) => (x - cx).powi(2) + (y - cy).powi(2) <= r * r,
            Shape::Ring(cx, cy, r, w) => {
                let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
                (d - r).abs() <= w / 2.0
            }
            Shape::Poly(p) => {
                let mut inside = false;
                let n = p.len();
                for k in 0..n {
                    let (a, b) = (p[k], p[(k + n - 1) % n]);
                    if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                        inside = !inside;
                    }
                }
                inside
            }
            Shape::Line(a, b, w) => {
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let len2 = dx * dx + dy * dy;
                let t = if len2 > 0.0 { (((x - a.0) * dx + (y - a.1) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
                let (px, py) = (a.0 + t * dx, a.1 + t * dy);
                (x - px).powi(2) + (y - py).powi(2) <= (w / 2.0).powi(2)
            }
        }
    }
}

/// A canvas the icons paint on, painter's order; painting `CLEAR` cuts holes.
struct Canvas {
    px: Vec<Col>,
}

const CLEAR: Col = [0.0, 0.0, 0.0, 0.0];

impl Canvas {
    fn new() -> Self {
        Canvas { px: vec![CLEAR; BIG * BIG] }
    }
    fn paint(&mut self, s: Shape, c: Col) {
        for j in 0..BIG {
            for i in 0..BIG {
                let (x, y) = ((i as f32 + 0.5) / BIG as f32, (j as f32 + 0.5) / BIG as f32);
                if s.hit(x, y) {
                    self.px[j * BIG + i] = c;
                }
            }
        }
    }
    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Col) {
        self.paint(Shape::Rect(x0, y0, x1, y1), c);
    }
    fn circle(&mut self, x: f32, y: f32, r: f32, c: Col) {
        self.paint(Shape::Circle(x, y, r), c);
    }
    fn ring(&mut self, x: f32, y: f32, r: f32, w: f32, c: Col) {
        self.paint(Shape::Ring(x, y, r, w), c);
    }
    fn poly(&mut self, p: &[(f32, f32)], c: Col) {
        self.paint(Shape::Poly(p.to_vec()), c);
    }
    fn line(&mut self, a: (f32, f32), b: (f32, f32), w: f32, c: Col) {
        self.paint(Shape::Line(a, b, w), c);
    }
    /// Downsample to SIZE x SIZE RGBA8 (straight alpha).
    fn finish(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(SIZE * SIZE * 4);
        for j in 0..SIZE {
            for i in 0..SIZE {
                let mut acc = [0.0f32; 4];
                for b in 0..SS {
                    for a in 0..SS {
                        let c = self.px[(j * SS + b) * BIG + i * SS + a];
                        for k in 0..3 {
                            acc[k] += c[k] * c[3];
                        }
                        acc[3] += c[3];
                    }
                }
                let n = (SS * SS) as f32;
                let alpha = acc[3] / n;
                for k in 0..3 {
                    let v = if acc[3] > 0.0 { acc[k] / acc[3] } else { 0.0 };
                    out.push((v.clamp(0.0, 1.0) * 255.0).round() as u8);
                }
                out.push((alpha.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
        }
        out
    }
}

fn with_alpha(c: Col, a: f32) -> Col {
    [c[0], c[1], c[2], c[3] * a]
}

/// A house with a gable roof, door and window, at (x, base y) with width w.
fn house(c: &mut Canvas, x: f32, y: f32, w: f32, ink: Col, accent: Col) {
    let h = w * 0.7;
    c.rect(x, y - h, x + w, y, ink);
    c.poly(&[(x - w * 0.12, y - h), (x + w * 0.5, y - h - w * 0.55), (x + w * 1.12, y - h)], accent);
    c.rect(x + w * 0.38, y - h * 0.62, x + w * 0.62, y, CLEAR);
    c.rect(x + w * 0.12, y - h * 0.8, x + w * 0.3, y - h * 0.52, CLEAR);
}

/// Rails: two rails and sleepers along a vertical band.
fn rails(c: &mut Canvas, ink: Col, accent: Col) {
    for k in 0..6 {
        let y = 0.12 + k as f32 * 0.15;
        c.rect(0.22, y, 0.78, y + 0.06, accent);
    }
    c.rect(0.32, 0.06, 0.39, 0.94, ink);
    c.rect(0.61, 0.06, 0.68, 0.94, ink);
}

/// The tile game's tools keep their numbers (its `Tool::ALL` order):
pub const ROAD: usize = 0;
pub const RAIL: usize = 1;
pub const DEPOT: usize = 2;
pub const STREETCAR: usize = 3;
pub const HOMES: usize = 4;
pub const MILLS: usize = 5;
pub const SHOPS: usize = 6;
pub const BULLDOZE: usize = 7;
pub const WIDEN: usize = 8;
pub const PARKING: usize = 9;
pub const POLICE: usize = 11;
pub const FIRE: usize = 12;
pub const SCHOOL: usize = 13;
pub const COLLEGE: usize = 14;
pub const PORT: usize = 15;
pub const PARK: usize = 16;
pub const HOSPITAL: usize = 17;
pub const LEVEE: usize = 18;
pub const WATERWORKS: usize = 19;
pub const FARMS: usize = 20;
pub const LAND: usize = 21;
pub const MALL: usize = 22;
pub const SEWER: usize = 23;
pub const SEWAGE_WORKS: usize = 24;
pub const GRAIN_ELEVATOR: usize = 25;
pub const EXPRESSWAY: usize = 26;
/// and the free world's own come after.
pub const LANE: usize = 27;
pub const AVENUE: usize = 28;
pub const BOULEVARD: usize = 29;
pub const RAISED: usize = 30;
pub const PAVE: usize = 31;
pub const UNZONE: usize = 32;
pub const POWER: usize = 33;
pub const AIRPORT: usize = 34;
pub const AIRFIELD: usize = 35;
pub const LANDMARK: usize = 36;
pub const GRAND_STATION: usize = 37;
pub const COURTHOUSE: usize = 38;
pub const WATER_TOWER: usize = 39;
pub const OPERA: usize = 40;
pub const MUSEUM: usize = 41;
pub const MOVIES: usize = 42;
pub const COUNTY_FAIR: usize = 43;
pub const SANATORIUM: usize = 44;
pub const DRIVE_IN: usize = 45;
pub const STADIUM: usize = 46;
pub const LIGHTHOUSE: usize = 47;
pub const HISTORIC: usize = 48;
pub const LEVEL: usize = 49;
pub const INFO: usize = 50;
pub const DEEP: usize = 51;
pub const LOOP: usize = 52;
pub const SHED: usize = 53;
pub const BUS: usize = 54;
pub const KERB: usize = 55;
pub const GARAGE: usize = 56;
pub const FREIGHT_DEPOT: usize = 57;
#[cfg(test)]
pub const COUNT: usize = 58;

/// Draw icon `k` in the palette's ink and accent.
pub fn draw(k: usize, ink: Col, accent: Col) -> Vec<u8> {
    let mut c = Canvas::new();
    let soft = with_alpha(ink, 0.55);
    match k {
        // Road: a street in perspective with a centre line.
        0 => {
            c.poly(&[(0.38, 0.06), (0.62, 0.06), (0.94, 0.94), (0.06, 0.94)], ink);
            for (y0, y1) in [(0.12, 0.24), (0.34, 0.5), (0.62, 0.86)] {
                let w0 = 0.018 + y0 * 0.03;
                let w1 = 0.018 + y1 * 0.03;
                c.poly(&[(0.5 - w0, y0), (0.5 + w0, y0), (0.5 + w1, y1), (0.5 - w1, y1)], accent);
            }
        }
        1 => rails(&mut c, ink, accent),
        // Depot: a station house on a platform by the track.
        2 => {
            c.rect(0.04, 0.84, 0.96, 0.9, accent);
            c.rect(0.16, 0.42, 0.84, 0.78, ink);
            c.poly(&[(0.06, 0.44), (0.5, 0.14), (0.94, 0.44)], accent);
            c.rect(0.43, 0.56, 0.57, 0.78, CLEAR);
            c.rect(0.22, 0.52, 0.34, 0.64, CLEAR);
            c.rect(0.66, 0.52, 0.78, 0.64, CLEAR);
            c.circle(0.5, 0.32, 0.05, ink);
        }
        // Streetcar: body, windows, trolley pole and the rail.
        3 => {
            c.line((0.5, 0.26), (0.78, 0.06), 0.045, accent);
            c.rect(0.1, 0.26, 0.9, 0.78, ink);
            for x in [0.17, 0.37, 0.57] {
                c.rect(x, 0.34, x + 0.15, 0.5, CLEAR);
            }
            c.rect(0.75, 0.34, 0.84, 0.72, CLEAR);
            c.rect(0.04, 0.86, 0.96, 0.9, accent);
            c.circle(0.27, 0.8, 0.07, accent);
            c.circle(0.73, 0.8, 0.07, accent);
        }
        // Homes: a cottage and a smaller one behind.
        4 => {
            house(&mut c, 0.56, 0.62, 0.32, soft, with_alpha(accent, 0.6));
            house(&mut c, 0.1, 0.9, 0.52, ink, accent);
        }
        // Industry: a sawtooth mill with a smoking chimney.
        5 => {
            c.circle(0.8, 0.12, 0.08, soft);
            c.circle(0.68, 0.06, 0.05, soft);
            c.rect(0.72, 0.18, 0.84, 0.6, accent);
            c.poly(
                &[(0.06, 0.9), (0.06, 0.5), (0.26, 0.36), (0.26, 0.5), (0.46, 0.36), (0.46, 0.5), (0.66, 0.36), (0.66, 0.5), (0.94, 0.5), (0.94, 0.9)],
                ink,
            );
            for x in [0.14, 0.4, 0.66] {
                c.rect(x, 0.62, x + 0.14, 0.76, CLEAR);
            }
        }
        // Shops: a storefront with a striped awning.
        6 => {
            c.rect(0.12, 0.2, 0.88, 0.9, ink);
            c.rect(0.12, 0.12, 0.88, 0.22, accent);
            for k in 0..5 {
                let x = 0.08 + k as f32 * 0.17;
                c.poly(&[(x, 0.3), (x + 0.17, 0.3), (x + 0.17, 0.46), (x + 0.085, 0.4), (x, 0.46)], if k % 2 == 0 { accent } else { soft });
            }
            c.rect(0.2, 0.54, 0.5, 0.76, CLEAR);
            c.rect(0.6, 0.54, 0.78, 0.9, CLEAR);
        }
        // Bulldoze: a dozer with its blade raised.
        7 => {
            c.rect(0.06, 0.34, 0.14, 0.82, accent);
            c.line((0.14, 0.62), (0.34, 0.56), 0.06, accent);
            c.rect(0.3, 0.38, 0.8, 0.66, ink);
            c.rect(0.5, 0.18, 0.76, 0.4, ink);
            c.rect(0.56, 0.24, 0.7, 0.36, CLEAR);
            c.rect(0.26, 0.7, 0.94, 0.9, soft);
            for x in [0.34, 0.5, 0.66, 0.82] {
                c.circle(x, 0.8, 0.05, ink);
            }
        }
        // Widen road: a wide road with arrows pushing out.
        8 => {
            c.rect(0.28, 0.06, 0.72, 0.94, ink);
            c.rect(0.48, 0.12, 0.52, 0.88, accent);
            for (x, d) in [(0.24, -1.0f32), (0.76, 1.0)] {
                c.poly(&[(x, 0.4), (x + d * 0.2, 0.5), (x, 0.6)], accent);
            }
        }
        // Parking: a P sign.
        9 => {
            c.rect(0.12, 0.08, 0.88, 0.92, ink);
            c.rect(0.33, 0.22, 0.44, 0.8, CLEAR);
            c.ring(0.5, 0.39, 0.13, 0.11, CLEAR);
            c.rect(0.33, 0.26, 0.5, 0.52, CLEAR);
            c.rect(0.44, 0.31, 0.5, 0.47, ink);
        }
        // Remove rail: track with a cross over it.
        10 => {
            rails(&mut c, soft, with_alpha(accent, 0.5));
            c.line((0.14, 0.14), (0.86, 0.86), 0.12, accent);
            c.line((0.86, 0.14), (0.14, 0.86), 0.12, accent);
        }
        // Police: a star badge.
        11 => {
            let star: Vec<(f32, f32)> = (0..10)
                .map(|k| {
                    let a = std::f32::consts::PI * (k as f32 / 5.0) - std::f32::consts::FRAC_PI_2;
                    let r = if k % 2 == 0 { 0.44 } else { 0.2 };
                    (0.5 + r * a.cos(), 0.53 + r * a.sin())
                })
                .collect();
            c.poly(&star, ink);
            c.circle(0.5, 0.53, 0.1, accent);
        }
        // Fire: a flame with three tongues and a hot core.
        12 => {
            c.poly(
                &[
                    (0.48, 0.04), (0.62, 0.3), (0.72, 0.18), (0.82, 0.48), (0.82, 0.7), (0.7, 0.88), (0.5, 0.95),
                    (0.3, 0.88), (0.18, 0.7), (0.2, 0.44), (0.3, 0.56), (0.34, 0.3),
                ],
                ink,
            );
            c.poly(&[(0.5, 0.46), (0.62, 0.68), (0.6, 0.84), (0.5, 0.88), (0.4, 0.84), (0.38, 0.68)], accent);
        }
        // School: a schoolhouse with a bell tower.
        13 => {
            c.rect(0.1, 0.48, 0.9, 0.9, ink);
            c.poly(&[(0.04, 0.5), (0.5, 0.3), (0.96, 0.5)], accent);
            c.rect(0.42, 0.14, 0.58, 0.34, ink);
            c.poly(&[(0.38, 0.16), (0.5, 0.04), (0.62, 0.16)], accent);
            c.circle(0.5, 0.25, 0.04, accent);
            c.rect(0.43, 0.64, 0.57, 0.9, CLEAR);
            c.rect(0.18, 0.58, 0.32, 0.72, CLEAR);
            c.rect(0.68, 0.58, 0.82, 0.72, CLEAR);
        }
        // College: a portico of columns.
        14 => {
            c.poly(&[(0.06, 0.3), (0.5, 0.08), (0.94, 0.3)], accent);
            c.rect(0.08, 0.3, 0.92, 0.36, ink);
            for x in [0.14, 0.34, 0.54, 0.74] {
                c.rect(x, 0.4, x + 0.12, 0.82, ink);
            }
            c.rect(0.06, 0.84, 0.94, 0.92, accent);
        }
        // Port: an anchor.
        15 => {
            c.ring(0.5, 0.15, 0.08, 0.06, ink);
            c.rect(0.46, 0.22, 0.54, 0.84, ink);
            c.rect(0.28, 0.32, 0.72, 0.39, ink);
            c.ring(0.5, 0.5, 0.36, 0.09, accent);
            c.rect(0.0, 0.0, 1.0, 0.56, CLEAR);
            c.rect(0.46, 0.22, 0.54, 0.86, ink);
            c.ring(0.5, 0.15, 0.08, 0.06, ink);
            c.rect(0.28, 0.32, 0.72, 0.39, ink);
            c.poly(&[(0.08, 0.6), (0.2, 0.48), (0.24, 0.62)], accent);
            c.poly(&[(0.92, 0.6), (0.8, 0.48), (0.76, 0.62)], accent);
        }
        // Park: a tree and a bench.
        16 => {
            c.rect(0.44, 0.5, 0.56, 0.84, accent);
            c.circle(0.5, 0.36, 0.26, ink);
            c.circle(0.32, 0.48, 0.15, ink);
            c.circle(0.68, 0.48, 0.15, ink);
            c.rect(0.06, 0.86, 0.94, 0.92, accent);
        }
        // Hospital: a cross in a circle.
        17 => {
            c.circle(0.5, 0.5, 0.44, ink);
            c.rect(0.42, 0.22, 0.58, 0.78, accent);
            c.rect(0.22, 0.42, 0.78, 0.58, accent);
        }
        // Levee: an earth bank holding back waves.
        18 => {
            c.poly(&[(0.04, 0.62), (0.36, 0.3), (0.64, 0.3), (0.96, 0.62)], ink);
            for y in [0.72, 0.86] {
                for k in 0..4 {
                    let x = 0.08 + k as f32 * 0.24;
                    c.line((x, y), (x + 0.1, y - 0.06), 0.06, accent);
                    c.line((x + 0.1, y - 0.06), (x + 0.2, y), 0.06, accent);
                }
            }
        }
        // Waterworks: a drop of water with a highlight.
        19 => {
            c.poly(&[(0.5, 0.06), (0.25, 0.56), (0.75, 0.56)], ink);
            c.circle(0.5, 0.64, 0.27, ink);
            c.line((0.37, 0.58), (0.35, 0.72), 0.06, accent);
        }
        // Farms: furrowed fields under a sun.
        20 => {
            c.circle(0.78, 0.2, 0.12, accent);
            c.poly(&[(0.04, 0.46), (0.96, 0.4), (0.96, 0.94), (0.04, 0.94)], ink);
            for k in 0..5 {
                let x = 0.12 + k as f32 * 0.19;
                c.line((x, 0.52), (x - 0.06 + k as f32 * 0.02, 0.9), 0.045, accent);
            }
        }
        // Buy land: a surveyor's flag on a staked-out plot.
        21 => {
            c.poly(&[(0.06, 0.72), (0.6, 0.6), (0.94, 0.76), (0.4, 0.9)], with_alpha(ink, 0.45));
            for (x, y) in [(0.06, 0.72), (0.6, 0.6), (0.94, 0.76), (0.4, 0.9)] {
                c.circle(x, y, 0.045, accent);
            }
            c.rect(0.46, 0.1, 0.52, 0.76, ink);
            c.poly(&[(0.52, 0.1), (0.86, 0.2), (0.52, 0.32)], accent);
        }
        // Mall: a long low block with a skylight and a shopping bag.
        22 => {
            c.rect(0.06, 0.5, 0.94, 0.86, with_alpha(ink, 0.55));
            c.poly(&[(0.3, 0.5), (0.5, 0.36), (0.7, 0.5)], accent);
            c.rect(0.42, 0.66, 0.58, 0.86, ink);
            c.rect(0.12, 0.08, 0.4, 0.4, ink);
            c.rect(0.18, 0.02, 0.2, 0.12, ink);
            c.rect(0.32, 0.02, 0.34, 0.12, ink);
            c.rect(0.18, 0.02, 0.34, 0.04, ink);
        }
        // Sewer: a pipe under the street, running out to the water.
        23 => {
            c.rect(0.04, 0.14, 0.96, 0.3, with_alpha(ink, 0.55));
            c.rect(0.08, 0.46, 0.72, 0.66, ink);
            c.ring(0.74, 0.56, 0.14, 0.05, ink);
            c.rect(0.3, 0.3, 0.38, 0.46, ink);
            for k in 0..3 {
                let x = 0.1 + k as f32 * 0.3;
                c.line((x, 0.86), (x + 0.12, 0.8), 0.06, accent);
                c.line((x + 0.12, 0.8), (x + 0.24, 0.86), 0.06, accent);
            }
        }
        // Sewage works: two round tanks and a pump house.
        24 => {
            c.ring(0.3, 0.62, 0.2, 0.07, ink);
            c.circle(0.3, 0.62, 0.11, accent);
            c.ring(0.72, 0.62, 0.2, 0.07, ink);
            c.circle(0.72, 0.62, 0.11, accent);
            c.rect(0.36, 0.14, 0.66, 0.38, ink);
            c.poly(&[(0.32, 0.16), (0.51, 0.04), (0.7, 0.16)], ink);
        }
        // Grain elevator: the tall bin house with its cupola, by the track.
        25 => {
            c.rect(0.3, 0.2, 0.7, 0.86, ink);
            c.poly(&[(0.26, 0.22), (0.5, 0.06), (0.74, 0.22)], ink);
            c.rect(0.42, 0.0, 0.58, 0.12, ink);
            c.rect(0.34, 0.5, 0.66, 0.56, accent);
            c.rect(0.04, 0.9, 0.96, 0.95, with_alpha(ink, 0.6));
        }
        // Expressway: a viaduct on piers, two carriageways and a median.
        26 => {
            c.rect(0.02, 0.3, 0.98, 0.52, ink);
            c.rect(0.02, 0.4, 0.98, 0.42, accent);
            for x in [0.06, 0.2, 0.34, 0.48, 0.62, 0.76, 0.9] {
                c.rect(x, 0.34, x + 0.06, 0.36, CLEAR);
                c.rect(x, 0.46, x + 0.06, 0.48, CLEAR);
            }
            for x in [0.16, 0.46, 0.76] {
                c.rect(x, 0.52, x + 0.08, 0.9, ink);
            }
            c.rect(0.02, 0.9, 0.98, 0.95, with_alpha(ink, 0.6));
        }
        // The free world's own tools.
        // Country lane: two wheel ruts across grass, in perspective.
        LANE => {
            c.poly(&[(0.4, 0.06), (0.6, 0.06), (0.9, 0.94), (0.1, 0.94)], soft);
            c.line((0.45, 0.06), (0.27, 0.94), 0.07, ink);
            c.line((0.55, 0.06), (0.73, 0.94), 0.07, ink);
            for (x, y) in [(0.12, 0.5), (0.86, 0.36), (0.2, 0.2), (0.9, 0.74)] {
                c.poly(&[(x - 0.05, y + 0.06), (x, y - 0.06), (x + 0.05, y + 0.06)], accent);
            }
        }
        // Avenue: a street with trees along both sides.
        AVENUE => {
            c.poly(&[(0.42, 0.06), (0.58, 0.06), (0.8, 0.94), (0.2, 0.94)], ink);
            c.line((0.5, 0.1), (0.5, 0.9), 0.025, accent);
            for (t, r) in [(0.18, 0.05), (0.5, 0.075), (0.84, 0.1)] {
                let (xl, xr) = (0.36 - 0.24 * t, 0.64 + 0.24 * t);
                let y = 0.06 + 0.88 * t;
                for x in [xl - r * 1.1, xr + r * 1.1] {
                    c.rect(x - 0.012, y - r * 0.2, x + 0.012, y + r * 0.9, ink);
                    c.circle(x, y - r * 0.4, r, accent);
                }
            }
        }
        // Boulevard: two carriageways with a planted middle.
        BOULEVARD => {
            c.poly(&[(0.36, 0.06), (0.47, 0.06), (0.4, 0.94), (0.04, 0.94)], ink);
            c.poly(&[(0.53, 0.06), (0.64, 0.06), (0.96, 0.94), (0.6, 0.94)], ink);
            c.poly(&[(0.48, 0.06), (0.52, 0.06), (0.58, 0.94), (0.42, 0.94)], soft);
            for (t, r) in [(0.16, 0.045), (0.45, 0.065), (0.78, 0.085)] {
                c.circle(0.5, 0.06 + 0.88 * t, r, accent);
            }
        }
        // Raised: a deck carried on arches.
        RAISED => {
            c.rect(0.02, 0.26, 0.98, 0.4, ink);
            c.rect(0.02, 0.2, 0.98, 0.24, accent);
            c.rect(0.04, 0.4, 0.96, 0.9, ink);
            for x in [0.2, 0.5, 0.8] {
                c.circle(x, 0.62, 0.11, CLEAR);
                c.rect(x - 0.11, 0.62, x + 0.11, 0.9, CLEAR);
            }
            c.rect(0.0, 0.9, 1.0, 0.95, with_alpha(ink, 0.6));
        }
        // Pave: setts laid in staggered courses.
        PAVE => {
            for row in 0..4 {
                let y = 0.1 + row as f32 * 0.21;
                let off = if row % 2 == 0 { 0.0 } else { 0.13 };
                for k in -1..4 {
                    let x = 0.06 + off + k as f32 * 0.26;
                    let (x0, x1) = (x.max(0.04), (x + 0.22).min(0.96));
                    if x1 - x0 > 0.05 {
                        c.rect(x0, y, x1, y + 0.17, if (row + k) % 3 == 0 { accent } else { ink });
                    }
                }
            }
        }
        // Unzone: a plot's dashed outline, struck out.
        UNZONE => {
            for k in 0..4 {
                let a = 0.1 + k as f32 * 0.21;
                let b = a + 0.12;
                c.rect(a, 0.1, b, 0.16, ink);
                c.rect(a, 0.84, b, 0.9, ink);
                c.rect(0.1, a, 0.16, b, ink);
                c.rect(0.84, a, 0.9, b, ink);
            }
            c.line((0.28, 0.28), (0.72, 0.72), 0.1, accent);
            c.line((0.72, 0.28), (0.28, 0.72), 0.1, accent);
        }
        POWER => {
            // A power pole and its crossarm, and a lightning bolt.
            c.rect(0.26, 0.14, 0.33, 0.92, ink);
            c.rect(0.1, 0.2, 0.5, 0.26, ink);
            for x in [0.12, 0.27, 0.42] {
                c.rect(x, 0.12, x + 0.05, 0.2, ink);
            }
            c.poly(&[(0.72, 0.08), (0.52, 0.5), (0.66, 0.5), (0.56, 0.92), (0.88, 0.4), (0.72, 0.4), (0.84, 0.08)], accent);
        }
        AIRPORT => {
            // An airliner seen from above, nose up, over a runway's end.
            c.rect(0.1, 0.86, 0.9, 0.92, accent);
            c.poly(&[(0.5, 0.06), (0.56, 0.16), (0.56, 0.36), (0.92, 0.52), (0.92, 0.58), (0.56, 0.5), (0.55, 0.7), (0.68, 0.78), (0.68, 0.82), (0.5, 0.78), (0.32, 0.82), (0.32, 0.78), (0.45, 0.7), (0.44, 0.5), (0.08, 0.58), (0.08, 0.52), (0.44, 0.36), (0.44, 0.16)], ink);
        }
        AIRFIELD => {
            // A light plane, high wing straight across, and a windsock.
            c.poly(&[(0.42, 0.2), (0.48, 0.14), (0.54, 0.2), (0.54, 0.3), (0.86, 0.3), (0.86, 0.38), (0.54, 0.38), (0.52, 0.66), (0.64, 0.7), (0.64, 0.75), (0.48, 0.74), (0.32, 0.75), (0.32, 0.7), (0.44, 0.66), (0.42, 0.38), (0.1, 0.38), (0.1, 0.3), (0.42, 0.3)], ink);
            c.rect(0.82, 0.55, 0.85, 0.92, ink);
            c.poly(&[(0.85, 0.55), (0.98, 0.6), (0.98, 0.66), (0.85, 0.64)], accent);
        }
        LANDMARK | MUSEUM => {
            // A temple front: pediment, columns, steps (the museum hangs a
            // banner between its columns).
            c.poly(&[(0.12, 0.34), (0.5, 0.12), (0.88, 0.34)], if k == LANDMARK { accent } else { ink });
            c.rect(0.14, 0.36, 0.86, 0.42, ink);
            for x in [0.2, 0.36, 0.56, 0.72] {
                c.rect(x, 0.44, x + 0.08, 0.76, ink);
            }
            c.rect(0.1, 0.78, 0.9, 0.84, ink);
            c.rect(0.06, 0.86, 0.94, 0.92, ink);
            if k == MUSEUM {
                c.rect(0.45, 0.46, 0.55, 0.66, accent);
            }
        }
        GRAND_STATION => {
            // The train shed's arch and the clock tower beside it.
            c.ring(0.42, 0.78, 0.36, 0.08, ink);
            c.rect(0.0, 0.78, 1.0, 1.0, CLEAR);
            for x in [0.24, 0.42, 0.6] {
                c.line((x, 0.5), (x, 0.78), 0.04, ink);
            }
            c.rect(0.04, 0.78, 0.8, 0.86, ink);
            c.rect(0.76, 0.14, 0.94, 0.86, ink);
            c.poly(&[(0.74, 0.16), (0.85, 0.04), (0.96, 0.16)], ink);
            c.circle(0.85, 0.3, 0.06, accent);
        }
        COURTHOUSE => {
            // Two wings, the centre with its clock tower and flag.
            c.rect(0.08, 0.5, 0.92, 0.88, ink);
            c.poly(&[(0.06, 0.52), (0.2, 0.4), (0.8, 0.4), (0.94, 0.52)], ink);
            c.rect(0.4, 0.2, 0.6, 0.5, ink);
            c.poly(&[(0.38, 0.22), (0.5, 0.08), (0.62, 0.22)], accent);
            c.circle(0.5, 0.32, 0.06, accent);
            for x in [0.16, 0.28, 0.66, 0.78] {
                c.rect(x, 0.6, x + 0.06, 0.7, CLEAR);
            }
            c.rect(0.45, 0.7, 0.55, 0.88, CLEAR);
        }
        WATER_TOWER => {
            // A tank with a pointed roof on splayed legs.
            c.rect(0.26, 0.24, 0.74, 0.5, ink);
            c.poly(&[(0.24, 0.25), (0.5, 0.08), (0.76, 0.25)], ink);
            c.rect(0.26, 0.33, 0.74, 0.4, accent);
            c.line((0.32, 0.5), (0.2, 0.94), 0.06, ink);
            c.line((0.68, 0.5), (0.8, 0.94), 0.06, ink);
            c.line((0.3, 0.6), (0.7, 0.8), 0.04, ink);
            c.line((0.7, 0.6), (0.3, 0.8), 0.04, ink);
            c.rect(0.47, 0.5, 0.53, 0.94, ink);
        }
        OPERA => {
            // A domed front with arches below.
            c.circle(0.5, 0.36, 0.18, accent);
            c.rect(0.3, 0.36, 0.7, 0.42, ink);
            c.rect(0.1, 0.42, 0.9, 0.9, ink);
            for x in [0.22, 0.44, 0.66] {
                c.rect(x, 0.62, x + 0.12, 0.9, CLEAR);
                c.circle(x + 0.06, 0.62, 0.06, CLEAR);
            }
            c.rect(0.06, 0.88, 0.94, 0.94, ink);
        }
        MOVIES => {
            // The front, its blade sign and the marquee over the doors.
            c.rect(0.16, 0.3, 0.84, 0.92, ink);
            c.rect(0.42, 0.04, 0.58, 0.6, accent);
            c.rect(0.06, 0.6, 0.94, 0.72, accent);
            for x in [0.26, 0.42, 0.58] {
                c.rect(x, 0.78, x + 0.12, 0.92, CLEAR);
            }
        }
        COUNTY_FAIR => {
            // A Ferris wheel on its legs, a striped tent by it.
            c.ring(0.42, 0.4, 0.3, 0.06, ink);
            for (dx, dy) in [(0.3, 0.0), (-0.3, 0.0), (0.0, 0.3), (0.0, -0.3), (0.21, 0.21), (-0.21, 0.21), (0.21, -0.21), (-0.21, -0.21)] {
                c.line((0.42, 0.4), (0.42 + dx, 0.4 + dy), 0.03, ink);
                c.circle(0.42 + dx, 0.4 + dy + 0.04, 0.045, accent);
            }
            c.line((0.42, 0.4), (0.24, 0.94), 0.05, ink);
            c.line((0.42, 0.4), (0.6, 0.94), 0.05, ink);
            c.poly(&[(0.66, 0.94), (0.8, 0.6), (0.96, 0.94)], accent);
        }
        SANATORIUM => {
            // A long building with porches along it, a cupola in the middle.
            c.rect(0.04, 0.42, 0.96, 0.9, ink);
            c.poly(&[(0.02, 0.44), (0.14, 0.32), (0.86, 0.32), (0.98, 0.44)], ink);
            c.rect(0.4, 0.18, 0.6, 0.36, ink);
            c.poly(&[(0.38, 0.2), (0.5, 0.06), (0.62, 0.2)], accent);
            for y in [0.56, 0.72] {
                c.rect(0.08, y, 0.92, y + 0.04, CLEAR);
            }
            c.rect(0.45, 0.76, 0.55, 0.9, accent);
        }
        DRIVE_IN => {
            // The big screen on its legs, a car facing it.
            c.rect(0.1, 0.08, 0.9, 0.5, ink);
            c.rect(0.16, 0.14, 0.84, 0.44, accent);
            c.rect(0.2, 0.5, 0.26, 0.66, ink);
            c.rect(0.74, 0.5, 0.8, 0.66, ink);
            c.rect(0.24, 0.78, 0.76, 0.88, ink);
            c.poly(&[(0.34, 0.78), (0.4, 0.68), (0.6, 0.68), (0.66, 0.78)], ink);
            c.circle(0.34, 0.9, 0.06, ink);
            c.circle(0.66, 0.9, 0.06, ink);
        }
        STADIUM => {
            // A bowl of stands round the field, light towers at its ends.
            c.ring(0.5, 0.62, 0.36, 0.12, ink);
            c.circle(0.5, 0.62, 0.22, accent);
            c.rect(0.0, 0.62, 1.0, 1.0, CLEAR);
            c.rect(0.12, 0.6, 0.88, 0.7, ink);
            for x in [0.08, 0.86] {
                c.rect(x, 0.1, x + 0.06, 0.7, ink);
                c.rect(x - 0.04, 0.06, x + 0.1, 0.16, accent);
            }
            c.rect(0.06, 0.74, 0.94, 0.86, ink);
        }
        LIGHTHOUSE => {
            // A banded tower, its lamp lit, on the rocks; beams either side.
            c.poly(&[(0.38, 0.86), (0.44, 0.3), (0.56, 0.3), (0.62, 0.86)], ink);
            c.rect(0.41, 0.52, 0.59, 0.62, accent);
            c.rect(0.4, 0.24, 0.6, 0.3, ink);
            c.rect(0.44, 0.14, 0.56, 0.24, accent);
            c.poly(&[(0.42, 0.14), (0.5, 0.06), (0.58, 0.14)], ink);
            c.poly(&[(0.4, 0.17), (0.04, 0.08), (0.04, 0.28)], accent);
            c.poly(&[(0.6, 0.17), (0.96, 0.08), (0.96, 0.28)], accent);
            c.rect(0.2, 0.86, 0.8, 0.94, ink);
        }
        HISTORIC => {
            // A sign board on two posts, a gas lamp either side, over a
            // brick pavement.
            c.rect(0.3, 0.3, 0.7, 0.58, ink);
            c.rect(0.34, 0.36, 0.66, 0.52, accent);
            c.rect(0.33, 0.58, 0.37, 0.86, ink);
            c.rect(0.63, 0.58, 0.67, 0.86, ink);
            for x in [0.14f32, 0.86] {
                c.rect(x - 0.02, 0.3, x + 0.02, 0.86, ink);
                c.rect(x - 0.06, 0.18, x + 0.06, 0.3, accent);
                c.poly(&[(x - 0.07, 0.18), (x, 0.11), (x + 0.07, 0.18)], ink);
            }
            c.rect(0.04, 0.86, 0.96, 0.94, ink);
        }
        LEVEL => {
            // A hillside with a flat shelf cut into it (the earth taken
            // away faint above it), a spirit level on the shelf.
            c.poly(&[(0.32, 0.62), (0.7, 0.42), (0.7, 0.62)], soft);
            c.poly(&[(0.04, 0.94), (0.04, 0.78), (0.32, 0.62), (0.7, 0.62), (0.96, 0.28), (0.96, 0.94)], ink);
            c.rect(0.34, 0.5, 0.66, 0.6, accent);
            c.rect(0.44, 0.525, 0.56, 0.575, CLEAR);
            c.circle(0.5, 0.55, 0.022, ink);
        }
        INFO => {
            // An "i" on a disc.
            c.circle(0.5, 0.5, 0.44, ink);
            c.circle(0.5, 0.26, 0.075, accent);
            c.rect(0.36, 0.4, 0.58, 0.48, accent);
            c.rect(0.44, 0.4, 0.58, 0.72, accent);
            c.rect(0.36, 0.7, 0.66, 0.78, accent);
        }
        DEEP => {
            // Two long plots back from a road, a house at the front of
            // each and its yard behind.
            c.rect(0.0, 0.8, 1.0, 0.96, ink);
            for x in [0.06, 0.52] {
                c.rect(x, 0.04, x + 0.42, 0.76, with_alpha(accent, 0.35));
                c.rect(x + 0.08, 0.5, x + 0.34, 0.76, ink);
                c.poly(&[(x + 0.04, 0.52), (x + 0.21, 0.36), (x + 0.38, 0.52)], ink);
                c.circle(x + 0.21, 0.18, 0.09, accent);
            }
        }
        LOOP => {
            // A line ending at a buffer stop, and a loop beside it: out
            // over one crossover, along, and back over the other.
            c.line((0.0, 0.7), (0.9, 0.7), 0.09, ink);
            c.rect(0.88, 0.58, 0.97, 0.82, ink);
            c.line((0.78, 0.7), (0.62, 0.32), 0.08, accent);
            c.line((0.62, 0.32), (0.34, 0.32), 0.08, accent);
            c.line((0.34, 0.32), (0.16, 0.7), 0.08, accent);
            for x in [0.08, 0.3, 0.52, 0.74] {
                c.rect(x, 0.62, x + 0.04, 0.78, soft);
            }
        }
        SHED => {
            // An engine shed end on: its gable, the smoke vent on the
            // ridge, and the line running in at its open doorway.
            c.poly(&[(0.1, 0.4), (0.5, 0.14), (0.9, 0.4)], ink);
            c.rect(0.16, 0.38, 0.84, 0.86, ink);
            c.rect(0.42, 0.06, 0.58, 0.2, ink);
            c.rect(0.33, 0.5, 0.67, 0.86, accent);
            c.line((0.0, 0.9), (1.0, 0.9), 0.07, ink);
            c.line((0.44, 0.86), (0.44, 0.6), 0.04, soft);
            c.line((0.56, 0.86), (0.56, 0.6), 0.04, soft);
        }
        BUS => {
            // Side profile of a municipal bus: sloped windshield, three windows, two wheels.
            c.rect(0.10, 0.30, 0.88, 0.72, ink);
            c.rect(0.15, 0.36, 0.34, 0.52, accent);
            c.rect(0.39, 0.36, 0.58, 0.52, accent);
            c.rect(0.63, 0.36, 0.82, 0.52, accent);
            c.rect(0.10, 0.56, 0.88, 0.61, soft);
            c.circle(0.28, 0.76, 0.11, accent);
            c.circle(0.72, 0.76, 0.11, accent);
            c.line((0.04, 0.88), (0.96, 0.88), 0.05, soft);
        }
        KERB => {
            // A street from above: a sidewalk down each side, cars nosed
            // in at an angle along the left kerb, nose to tail along the
            // right, and the bay lines between them.
            c.rect(0.0, 0.0, 0.12, 1.0, soft);
            c.rect(0.88, 0.0, 1.0, 1.0, soft);
            c.rect(0.12, 0.0, 0.88, 1.0, ink);
            for y in [0.08, 0.38, 0.68] {
                c.line((0.13, y + 0.02), (0.4, y + 0.22), 0.025, soft);
                c.poly(&[(0.15, y + 0.1), (0.21, y + 0.04), (0.42, y + 0.2), (0.36, y + 0.26)], accent);
            }
            for y in [0.06, 0.54] {
                c.rect(0.72, y, 0.85, y + 0.36, accent);
                c.line((0.7, y - 0.03), (0.87, y - 0.03), 0.025, soft);
            }
            c.line((0.5, 0.0), (0.5, 1.0), 0.03, soft);
        }
        GARAGE => {
            // Open decks on their columns, a car on two of them.
            for y in [0.12, 0.4, 0.68] {
                c.rect(0.08, y + 0.18, 0.92, y + 0.26, ink);
            }
            for x in [0.08, 0.86] {
                c.rect(x, 0.12, x + 0.06, 0.94, ink);
            }
            for (x, y) in [(0.22, 0.16), (0.5, 0.44), (0.22, 0.72)] {
                c.rect(x, y + 0.04, x + 0.28, y + 0.12, accent);
                c.rect(x + 0.06, y - 0.02, x + 0.21, y + 0.05, accent);
            }
        }
        FREIGHT_DEPOT => {
            // Goods shed with cargo bay doors, stacked freight crates & jib crane over rail line.
            c.poly(&[(0.06, 0.42), (0.36, 0.22), (0.66, 0.42)], ink);
            c.rect(0.10, 0.40, 0.62, 0.78, ink);
            c.rect(0.16, 0.52, 0.34, 0.78, accent);
            c.rect(0.40, 0.52, 0.56, 0.78, accent);
            // Stacked cargo boxes + crane mast on right dock
            c.rect(0.68, 0.62, 0.82, 0.78, accent);
            c.rect(0.84, 0.66, 0.95, 0.78, soft);
            c.rect(0.71, 0.48, 0.83, 0.60, soft);
            c.line((0.88, 0.66), (0.88, 0.18), 0.05, ink);
            c.line((0.88, 0.22), (0.66, 0.10), 0.045, ink);
            c.line((0.04, 0.84), (0.96, 0.84), 0.07, ink);
            for x in [0.16, 0.36, 0.56, 0.76] {
                c.rect(x, 0.86, x + 0.07, 0.94, soft);
            }
        }
        _ => c.circle(0.5, 0.5, 0.3, ink),
    }
    c.finish()
}

/// A circular status badge (`SIZE x SIZE` RGBA8) for floating service-need icons.
pub fn need_rgba(n: era_world::inspect::Need) -> Vec<u8> {
    use era_world::inspect::Need;
    let mut c = Canvas::new();
    let ring: Col = [0.08, 0.10, 0.14, 0.96];
    let bg: Col = n.color();
    let fg: Col = match n {
        Need::NoPower => [0.10, 0.10, 0.12, 1.0],
        _ => [0.98, 0.98, 0.99, 1.0],
    };
    let dark: Col = [0.10, 0.10, 0.14, 1.0];
    c.circle(0.50, 0.50, 0.45, ring);
    c.circle(0.50, 0.50, 0.39, bg);
    match n {
        Need::Fire => {
            c.poly(&[(0.50, 0.20), (0.64, 0.42), (0.69, 0.58), (0.62, 0.74), (0.38, 0.74), (0.31, 0.58), (0.38, 0.40)], fg);
            c.poly(&[(0.50, 0.44), (0.57, 0.58), (0.50, 0.72), (0.43, 0.58)], [0.98, 0.78, 0.15, 1.0]);
        }
        Need::Flooded => {
            for y in [0.43, 0.59] {
                c.line((0.26, y), (0.38, y - 0.06), 0.075, fg);
                c.line((0.38, y - 0.06), (0.50, y), 0.075, fg);
                c.line((0.50, y), (0.62, y - 0.06), 0.075, fg);
                c.line((0.62, y - 0.06), (0.74, y), 0.075, fg);
            }
        }
        Need::NoRoad => {
            c.poly(&[(0.34, 0.74), (0.43, 0.26), (0.57, 0.26), (0.66, 0.74)], fg);
            c.rect(0.48, 0.34, 0.52, 0.46, dark);
            c.rect(0.48, 0.56, 0.52, 0.68, dark);
            c.line((0.27, 0.27), (0.73, 0.73), 0.09, ring);
        }
        Need::NoPower => {
            c.poly(
                &[(0.55, 0.21), (0.34, 0.52), (0.48, 0.52), (0.42, 0.79), (0.66, 0.46), (0.52, 0.46)],
                fg,
            );
        }
        Need::FoulWater => {
            c.poly(&[(0.50, 0.22), (0.66, 0.52), (0.62, 0.68), (0.50, 0.74), (0.38, 0.68), (0.34, 0.52)], fg);
            c.line((0.35, 0.42), (0.65, 0.70), 0.08, dark);
            c.line((0.65, 0.42), (0.35, 0.70), 0.08, dark);
        }
        Need::NoWater => {
            c.poly(&[(0.50, 0.22), (0.67, 0.53), (0.63, 0.70), (0.50, 0.76), (0.37, 0.70), (0.33, 0.53)], fg);
            c.circle(0.45, 0.58, 0.045, bg);
        }
        Need::NoWorkers => {
            c.circle(0.50, 0.35, 0.11, fg);
            c.poly(&[(0.30, 0.72), (0.34, 0.54), (0.44, 0.49), (0.56, 0.49), (0.66, 0.54), (0.70, 0.72)], fg);
        }
        // Behind the times: an arrow up (two, badly behind).
        Need::Behind => {
            c.poly(&[(0.50, 0.20), (0.73, 0.48), (0.59, 0.48), (0.59, 0.77), (0.41, 0.77), (0.41, 0.48), (0.27, 0.48)], fg);
        }
        Need::Behind2 => {
            c.poly(&[(0.50, 0.18), (0.72, 0.42), (0.28, 0.42)], fg);
            c.poly(&[(0.50, 0.42), (0.72, 0.66), (0.28, 0.66)], fg);
            c.rect(0.42, 0.64, 0.58, 0.79, fg);
        }
        // A crowded station: three heads in a row over a platform.
        Need::Crowded => {
            for x in [0.33, 0.50, 0.67] {
                c.circle(x, 0.40, 0.075, fg);
                c.rect(x - 0.065, 0.48, x + 0.065, 0.64, fg);
            }
            c.rect(0.24, 0.68, 0.76, 0.74, fg);
        }
    }
    c.finish()
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_tool_draws_something() {
        for k in 0..super::COUNT {
            let px = super::draw(k, [1.0; 4], [0.8, 0.6, 0.3, 1.0]);
            assert_eq!(px.len(), super::SIZE * super::SIZE * 4);
            let opaque = px.chunks(4).filter(|p| p[3] > 128).count();
            assert!(opaque > 80, "icon {k} has {opaque} opaque pixels");
        }
    }

    #[test]
    fn every_need_badge_draws_something() {
        for n in era_world::inspect::Need::ALL {
            let px = super::need_rgba(n);
            assert_eq!(px.len(), super::SIZE * super::SIZE * 4);
            let opaque = px.chunks(4).filter(|p| p[3] > 128).count();
            assert!(opaque > 200, "need {n:?} has {opaque} opaque pixels");
        }
    }
}
