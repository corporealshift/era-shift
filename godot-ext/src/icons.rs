//! Tool icons, drawn in code: a tiny anti-aliased rasteriser and one small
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

/// Draw tool `k` (in `Tool::ALL` order) in the palette's ink and accent.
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
        _ => c.circle(0.5, 0.5, 0.3, ink),
    }
    c.finish()
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_tool_draws_something() {
        for k in 0..23 {
            let px = super::draw(k, [1.0; 4], [0.8, 0.6, 0.3, 1.0]);
            assert_eq!(px.len(), super::SIZE * super::SIZE * 4);
            let opaque = px.chunks(4).filter(|p| p[3] > 128).count();
            assert!(opaque > 80, "icon {k} has {opaque} opaque pixels");
        }
    }
}
