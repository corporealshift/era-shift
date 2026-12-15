//! Modular true-scale era skyscrapers and high-rises fitted to arbitrary
//! footprints (1x1 plots up to whole 8x6 city blocks, 4 to 100 floors).
//!
//! Six architectural eras, four distinct massing archetypes per era, curated
//! masonry/granite/curtain-wall palettes, plus exact multi-stage `LodTier`
//! silhouettes so distant skylines keep setbacks, bundled tubes, and spires.

use crate::mesh::*;

/// Standard floor-to-floor height in world units (~2.4 m at town scale).
pub const FLOOR_H: f32 = 0.15;

/// Specification for a procedural era skyscraper or high-rise tower.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct SkySpec {
    /// Era architectural style (0..=5):
    /// 0: 1895 Chicago School / Beaux-Arts (brick/terracotta, stone podium, deep cornice)
    /// 1: 1928 Art Deco Ziggurat (limestone/buff/obsidian, vertical fluting, setbacks, spire)
    /// 2: 1950s Postwar Modernist Slab (travertine/concrete podium, cantilevered slab, ribbon bands)
    /// 3: 1960s-70s International / Brutalist (Miesian curtain wall, bundled tubes, or precast concrete)
    /// 4: 1980s-90s Postmodern Corporate (granite cladding, chamfered shafts, pediment/pyramid crowns)
    /// 5: 2000s+ Contemporary / Tapered Glass Supertall (tapered/sculpted glass, sky gardens, spires)
    pub style: u8,
    /// Footprint width in quarter-units (`4` = 1.0u, `8` = 2.0u, up to `36` = 9.0u).
    pub w_q: u8,
    /// Footprint depth in quarter-units (`4` = 1.0u, `8` = 2.0u, up to `28` = 7.0u).
    pub d_q: u8,
    /// Floor count (`4..=100`).
    pub floors: u8,
    /// True for residential tower (balconies/warmer interior glazing), false for office/commercial.
    pub residential: bool,
    /// Procedural seed (`0..=63`) selecting archetype, crown, trim, and palette.
    pub seed: u8,
}

/// One simplified silhouette stage for `Far` chunk LOD baking.
#[derive(Clone, Copy, Debug)]
pub struct LodTier {
    pub x0: f32,
    pub x1: f32,
    pub z0: f32,
    pub z1: f32,
    pub y0: f32,
    pub y1: f32,
    /// Horizontal top scale relative to base (`1.0` = vertical prism, `< 1.0` = tapered).
    pub top_scale: f32,
    pub wall: Rgba,
    pub roof: Rgba,
    /// Optional pyramid/hip cap height above `y1` (`0.0` = flat).
    pub cap_h: f32,
}

impl SkySpec {
    #[inline]
    pub fn width(self) -> f32 {
        (self.w_q.max(3) as f32) * 0.25
    }

    #[inline]
    pub fn depth(self) -> f32 {
        (self.d_q.max(3) as f32) * 0.25
    }

    #[inline]
    pub fn height(self) -> f32 {
        (self.floors.clamp(4, 100) as f32) * FLOOR_H
    }

    /// Build the full-detail architectural mesh for this skyscraper.
    pub fn build(self) -> Mesh {
        let mut m = Mesh::new();
        let w = self.width();
        let d = self.depth();
        let h = self.height();
        let arch = self.seed % 4;
        let pal = (self.seed / 4) % 4;
        let flip = ((self.seed / 16) & 1) == 1;

        // Ground plaza pad covering the footprint cleanly without edge Z-fighting.
        let pad_col = match self.style {
            0 | 1 => with([0.66, 0.64, 0.60, 1.0], mat::PAVING),
            2 | 3 => with([0.62, 0.62, 0.60, 1.0], mat::CONCRETE),
            4 => with([0.64, 0.60, 0.58, 1.0], mat::PAVING),
            _ => with([0.58, 0.60, 0.62, 1.0], mat::PAVING),
        };
        let hw = (w * 0.5 - 0.025).max(0.28);
        let hd = (d * 0.5 - 0.025).max(0.28);
        m.pad(-hw, -hd, hw, hd, 0.006, pad_col);

        match self.style {
            0 => build_chicago(&mut m, hw, hd, h, arch, pal, flip, self.residential),
            1 => build_art_deco(&mut m, hw, hd, h, arch, pal, flip, self.residential),
            2 => build_postwar(&mut m, hw, hd, h, arch, pal, flip, self.residential),
            3 => build_international(&mut m, hw, hd, h, arch, pal, flip, self.residential),
            4 => build_postmodern(&mut m, hw, hd, h, arch, pal, flip, self.residential),
            _ => build_supertall(&mut m, hw, hd, h, arch, pal, flip, self.residential),
        }

        // Subtle plaza landscaping on generous street margins so towers feel grounded.
        if hw >= 0.65 && hd >= 0.55 {
            add_plaza_planters(&mut m, hw, hd, self.seed);
        }
        m
    }

    /// Lightweight multi-stage silhouette tiers for `Far` chunk LOD baking
    /// (preserves stepped Art Deco setbacks, bundled tubes, twin towers, and
    /// tapered glass supertalls at ~40-80 vertices).
    pub fn lod_tiers(self) -> Vec<LodTier> {
        let hw = (self.width() * 0.5 - 0.025).max(0.28);
        let hd = (self.depth() * 0.5 - 0.025).max(0.28);
        let h = self.height();
        let arch = self.seed % 4;
        let pal = (self.seed / 4) % 4;
        let flip = ((self.seed / 16) & 1) == 1;
        let roof_flat = with([0.36, 0.37, 0.38, 1.0], mat::TARROOF);

        match self.style {
            0 => {
                let (stone, brick, roof) = chicago_palette(pal);
                let pod_h = (h * 0.22).clamp(FLOOR_H * 2.0, FLOOR_H * 4.0);
                let (bx, bz) = (hw * 0.92, hd * 0.90);
                let mut out = vec![LodTier {
                    x0: -bx, x1: bx, z0: -bz, z1: bz, y0: 0.0, y1: pod_h,
                    top_scale: 1.0, wall: stone, roof: stone, cap_h: 0.0,
                }];
                if arch == 3 && h >= FLOOR_H * 10.0 {
                    // Base + slender campanile tower
                    let mid_h = (h * 0.52).max(pod_h + FLOOR_H * 2.0);
                    out.push(LodTier {
                        x0: -bx * 0.96, x1: bx * 0.96, z0: -bz * 0.96, z1: bz * 0.96,
                        y0: pod_h, y1: mid_h, top_scale: 1.0, wall: brick, roof, cap_h: 0.0,
                    });
                    let tx = (bx * 0.44).min(bz * 0.65);
                    let tz = (bz * 0.46).min(bx * 0.65);
                    out.push(LodTier {
                        x0: -tx, x1: tx, z0: -tz, z1: tz, y0: mid_h, y1: h,
                        top_scale: 1.0, wall: brick, roof, cap_h: (tx.min(tz) * 0.9).min(0.45),
                    });
                } else {
                    let cap_h = if arch == 2 { (bx.min(bz) * 0.55).min(0.42) } else { 0.0 };
                    out.push(LodTier {
                        x0: -bx * 0.96, x1: bx * 0.96, z0: -bz * 0.94, z1: bz * 0.94,
                        y0: pod_h, y1: h, top_scale: 1.0, wall: brick, roof, cap_h,
                    });
                }
                out
            }
            1 => {
                let (wall, _trim, crown) = deco_palette(pal);
                let (bx, bz) = (hw * 0.92, hd * 0.90);
                if arch == 3 && hw >= 0.72 {
                    // Twin Art Deco towers on broad limestone base
                    let pod_h = (h * 0.28).clamp(FLOOR_H * 3.0, FLOOR_H * 8.0);
                    let gap = (bx * 0.14).max(0.08);
                    let tw = (bx - gap) * 0.46;
                    let td = bz * 0.72;
                    let cx = gap * 0.5 + tw;
                    vec![
                        LodTier { x0: -bx, x1: bx, z0: -bz, z1: bz, y0: 0.0, y1: pod_h, top_scale: 1.0, wall, roof: roof_flat, cap_h: 0.0 },
                        LodTier { x0: -cx - tw, x1: -cx + tw, z0: -td, z1: td, y0: pod_h, y1: h * 0.94, top_scale: 1.0, wall, roof: crown, cap_h: 0.22 },
                        LodTier { x0: cx - tw, x1: cx + tw, z0: -td, z1: td, y0: pod_h, y1: h * 0.94, top_scale: 1.0, wall, roof: crown, cap_h: 0.22 },
                    ]
                } else {
                    // Classic 3-stage telescoping Art Deco ziggurat
                    let y1 = (h * 0.30).max(FLOOR_H * 3.0);
                    let y2 = h * 0.68;
                    let y3 = h * 0.92;
                    let cap_h = (bx.min(bz) * 0.55).clamp(0.14, 0.55);
                    vec![
                        LodTier { x0: -bx, x1: bx, z0: -bz, z1: bz, y0: 0.0, y1, top_scale: 1.0, wall, roof: roof_flat, cap_h: 0.0 },
                        LodTier { x0: -bx * 0.78, x1: bx * 0.78, z0: -bz * 0.78, z1: bz * 0.78, y0: y1, y1: y2, top_scale: 1.0, wall, roof: roof_flat, cap_h: 0.0 },
                        LodTier { x0: -bx * 0.56, x1: bx * 0.56, z0: -bz * 0.56, z1: bz * 0.56, y0: y2, y1: y3, top_scale: 1.0, wall, roof: crown, cap_h },
                    ]
                }
            }
            2 => {
                let (stone, spandrel, _glass) = postwar_palette(pal);
                let (bx, bz) = (hw * 0.92, hd * 0.88);
                let pod_h = (h * 0.16).clamp(FLOOR_H * 1.5, FLOOR_H * 3.0);
                let shift = if arch == 0 {
                    if flip { -bx * 0.18 } else { bx * 0.18 }
                } else {
                    0.0
                };
                let (sx, sz) = if arch == 0 { (bx * 0.68, bz * 0.56) } else { (bx * 0.84, bz * 0.68) };
                vec![
                    LodTier { x0: -bx, x1: bx, z0: -bz, z1: bz, y0: 0.0, y1: pod_h, top_scale: 1.0, wall: stone, roof: roof_flat, cap_h: 0.0 },
                    LodTier { x0: shift - sx, x1: shift + sx, z0: -sz, z1: sz, y0: pod_h, y1: h, top_scale: 1.0, wall: spandrel, roof: roof_flat, cap_h: 0.0 },
                ]
            }
            3 => {
                let (frame, conc, glass_c) = intl_palette(pal);
                let wall = if arch == 2 || arch == 3 { conc } else { with(glass_c, mat::CONCRETE) };
                let (bx, bz) = (hw * 0.86, hd * 0.82);
                if arch == 1 && hw >= 0.65 && h >= FLOOR_H * 16.0 {
                    // Bundled-tube stepped silhouette
                    let sgn = if flip { -1.0 } else { 1.0 };
                    vec![
                        LodTier { x0: -bx, x1: bx, z0: -bz, z1: bz, y0: 0.0, y1: h * 0.50, top_scale: 1.0, wall, roof: frame, cap_h: 0.0 },
                        LodTier {
                            x0: if sgn > 0.0 { -bx } else { -bx * 0.35 },
                            x1: if sgn > 0.0 { bx * 0.35 } else { bx },
                            z0: -bz * 0.92, z1: bz * 0.92, y0: h * 0.50, y1: h * 0.78,
                            top_scale: 1.0, wall, roof: frame, cap_h: 0.0,
                        },
                        LodTier {
                            x0: if sgn > 0.0 { -bx * 0.92 } else { -bx * 0.10 },
                            x1: if sgn > 0.0 { bx * 0.10 } else { bx * 0.92 },
                            z0: -bz * 0.72, z1: bz * 0.72, y0: h * 0.78, y1: h,
                            top_scale: 1.0, wall, roof: frame, cap_h: 0.0,
                        },
                    ]
                } else {
                    vec![LodTier {
                        x0: -bx, x1: bx, z0: -bz, z1: bz, y0: 0.0, y1: h,
                        top_scale: 1.0, wall, roof: roof_flat, cap_h: 0.0,
                    }]
                }
            }
            4 => {
                let (granite, _glass, cap) = pomo_palette(pal);
                let (bx, bz) = (hw * 0.88, hd * 0.84);
                let y1 = (h * 0.25).max(FLOOR_H * 2.5);
                let y2 = h * 0.78;
                let cap_h = (bx.min(bz) * 0.58).clamp(0.16, 0.55);
                vec![
                    LodTier { x0: -bx, x1: bx, z0: -bz, z1: bz, y0: 0.0, y1, top_scale: 1.0, wall: granite, roof: roof_flat, cap_h: 0.0 },
                    LodTier { x0: -bx * 0.84, x1: bx * 0.84, z0: -bz * 0.82, z1: bz * 0.82, y0: y1, y1: y2, top_scale: 1.0, wall: granite, roof: roof_flat, cap_h: 0.0 },
                    LodTier { x0: -bx * 0.68, x1: bx * 0.68, z0: -bz * 0.68, z1: bz * 0.68, y0: y2, y1: h, top_scale: 1.0, wall: granite, roof: cap, cap_h },
                ]
            }
            _ => {
                let (glass_c, metal, _accent) = supertall_palette(pal);
                let wall = with(glass_c, mat::CONCRETE);
                let (bx, bz) = (hw * 0.88, hd * 0.84);
                let pod_h = (h * 0.14).clamp(FLOOR_H * 2.0, FLOOR_H * 4.0);
                if arch == 0 {
                    // Tapered glass supertall
                    vec![
                        LodTier { x0: -bx, x1: bx, z0: -bz, z1: bz, y0: 0.0, y1: pod_h, top_scale: 1.0, wall: metal, roof: roof_flat, cap_h: 0.0 },
                        LodTier { x0: -bx * 0.86, x1: bx * 0.86, z0: -bz * 0.84, z1: bz * 0.84, y0: pod_h, y1: h, top_scale: 0.56, wall, roof: metal, cap_h: (bx.min(bz) * 0.45).clamp(0.15, 0.5) },
                    ]
                } else if arch == 3 && hw >= 0.78 {
                    // Twin sleek glass towers over podium
                    let gap = (bx * 0.16).max(0.08);
                    let tw = (bx - gap) * 0.46;
                    let td = bz * 0.74;
                    let cx = gap * 0.5 + tw;
                    vec![
                        LodTier { x0: -bx, x1: bx, z0: -bz, z1: bz, y0: 0.0, y1: pod_h, top_scale: 1.0, wall: metal, roof: roof_flat, cap_h: 0.0 },
                        LodTier { x0: -cx - tw, x1: -cx + tw, z0: -td, z1: td, y0: pod_h, y1: h, top_scale: 0.86, wall, roof: metal, cap_h: 0.0 },
                        LodTier { x0: cx - tw, x1: cx + tw, z0: -td, z1: td, y0: pod_h, y1: h * 0.88, top_scale: 0.86, wall, roof: metal, cap_h: 0.0 },
                    ]
                } else {
                    // Stepped contemporary sky-terrace tower
                    let y2 = h * 0.56;
                    let y3 = h * 0.84;
                    vec![
                        LodTier { x0: -bx, x1: bx, z0: -bz, z1: bz, y0: 0.0, y1: pod_h, top_scale: 1.0, wall: metal, roof: roof_flat, cap_h: 0.0 },
                        LodTier { x0: -bx * 0.86, x1: bx * 0.86, z0: -bz * 0.82, z1: bz * 0.82, y0: pod_h, y1: y2, top_scale: 1.0, wall, roof: roof_flat, cap_h: 0.0 },
                        LodTier { x0: -bx * 0.70, x1: bx * 0.70, z0: -bz * 0.68, z1: bz * 0.68, y0: y2, y1: y3, top_scale: 1.0, wall, roof: roof_flat, cap_h: 0.0 },
                        LodTier { x0: -bx * 0.54, x1: bx * 0.54, z0: -bz * 0.54, z1: bz * 0.54, y0: y3, y1: h, top_scale: 0.82, wall, roof: metal, cap_h: 0.0 },
                    ]
                }
            }
        }
    }
}

// ---- Palettes --------------------------------------------------------------

fn chicago_palette(pal: u8) -> (Rgba, Rgba, Rgba) {
    match pal % 4 {
        0 => (
            with([0.74, 0.70, 0.62, 1.0], mat::STONE),
            with([0.62, 0.30, 0.22, 1.0], mat::BRICK),
            with([0.28, 0.44, 0.38, 1.0], mat::METAL), // patina copper
        ),
        1 => (
            with([0.78, 0.74, 0.66, 1.0], mat::STONE),
            with([0.76, 0.64, 0.48, 1.0], mat::BRICK), // Chicago buff terracotta
            with([0.34, 0.36, 0.39, 1.0], mat::SLATE),
        ),
        2 => (
            with([0.56, 0.52, 0.48, 1.0], mat::STONE),
            with([0.50, 0.30, 0.24, 1.0], mat::STONE), // Richardsonian brownstone
            with([0.28, 0.30, 0.33, 1.0], mat::SLATE),
        ),
        _ => (
            with([0.82, 0.79, 0.72, 1.0], mat::STONE),
            with([0.80, 0.74, 0.64, 1.0], mat::STONE), // Beaux-Arts cream limestone
            with([0.26, 0.42, 0.36, 1.0], mat::METAL),
        ),
    }
}

fn deco_palette(pal: u8) -> (Rgba, Rgba, Rgba) {
    match pal % 4 {
        0 => (
            with([0.82, 0.78, 0.70, 1.0], mat::STONE),   // Indiana limestone
            with([0.56, 0.46, 0.30, 1.0], mat::METAL),   // bronze trim
            with([0.78, 0.80, 0.82, 1.0], mat::METAL),   // brushed steel crown
        ),
        1 => (
            with([0.72, 0.64, 0.52, 1.0], mat::BRICK),   // warm buff brick
            with([0.84, 0.80, 0.72, 1.0], mat::STONE),   // cream stone ribs
            with([0.30, 0.46, 0.40, 1.0], mat::METAL),   // verdigris crown
        ),
        2 => (
            with([0.22, 0.22, 0.24, 1.0], mat::STONE),   // American Radiator black granite
            with([0.76, 0.62, 0.30, 1.0], mat::METAL),   // gold/brass spandrels
            with([0.80, 0.68, 0.34, 1.0], mat::METAL),
        ),
        _ => (
            with([0.70, 0.68, 0.66, 1.0], mat::STONE),   // silver-grey granite
            with([0.28, 0.36, 0.38, 1.0], mat::METAL),   // dark teal bronze
            with([0.82, 0.84, 0.86, 1.0], mat::METAL),
        ),
    }
}

fn postwar_palette(pal: u8) -> (Rgba, Rgba, Rgba) {
    match pal % 4 {
        0 => (
            with([0.82, 0.80, 0.74, 1.0], mat::STONE),
            with([0.48, 0.66, 0.62, 1.0], mat::METAL),   // Lever House seafoam
            with([0.30, 0.48, 0.52, 1.0], mat::CURTAIN),
        ),
        1 => (
            with([0.78, 0.75, 0.68, 1.0], mat::CONCRETE),
            with([0.74, 0.72, 0.66, 1.0], mat::STONE),   // travertine slab
            with([0.26, 0.34, 0.44, 1.0], mat::CURTAIN),
        ),
        2 => (
            with([0.72, 0.74, 0.76, 1.0], mat::CONCRETE),
            with([0.38, 0.48, 0.58, 1.0], mat::METAL),   // mid-century steel blue
            with([0.28, 0.40, 0.54, 1.0], mat::CURTAIN),
        ),
        _ => (
            with([0.80, 0.72, 0.64, 1.0], mat::BRICK),   // tan postwar brick
            with([0.76, 0.74, 0.70, 1.0], mat::CONCRETE),
            with([0.26, 0.32, 0.38, 1.0], mat::CURTAIN),
        ),
    }
}

fn intl_palette(pal: u8) -> (Rgba, Rgba, Rgba) {
    match pal % 4 {
        0 => (
            with([0.16, 0.14, 0.13, 1.0], mat::METAL),   // Miesian dark bronze
            with([0.72, 0.70, 0.66, 1.0], mat::CONCRETE),
            [0.20, 0.24, 0.28, 1.0],
        ),
        1 => (
            with([0.14, 0.15, 0.18, 1.0], mat::METAL),   // black anodized steel
            with([0.62, 0.61, 0.58, 1.0], mat::CONCRETE),
            [0.18, 0.24, 0.32, 1.0],
        ),
        2 => (
            with([0.68, 0.70, 0.72, 1.0], mat::METAL),   // silver aluminium
            with([0.80, 0.78, 0.72, 1.0], mat::CONCRETE), // warm Brutalist precast
            [0.26, 0.36, 0.46, 1.0],
        ),
        _ => (
            with([0.30, 0.26, 0.22, 1.0], mat::METAL),   // Cor-Ten / bronze
            with([0.68, 0.64, 0.58, 1.0], mat::CONCRETE),
            [0.28, 0.30, 0.28, 1.0],
        ),
    }
}

fn pomo_palette(pal: u8) -> (Rgba, Rgba, Rgba) {
    match pal % 4 {
        0 => (
            with([0.72, 0.56, 0.52, 1.0], mat::STONE),   // rose granite
            with([0.28, 0.46, 0.52, 1.0], mat::CURTAIN),
            with([0.28, 0.48, 0.44, 1.0], mat::METAL),   // copper-teal cap
        ),
        1 => (
            with([0.80, 0.74, 0.64, 1.0], mat::STONE),   // warm buff granite
            with([0.24, 0.40, 0.56, 1.0], mat::CURTAIN),
            with([0.36, 0.44, 0.52, 1.0], mat::SLATE),
        ),
        2 => (
            with([0.48, 0.46, 0.48, 1.0], mat::STONE),   // charcoal granite
            with([0.34, 0.52, 0.56, 1.0], mat::CURTAIN),
            with([0.76, 0.78, 0.80, 1.0], mat::METAL),
        ),
        _ => (
            with([0.68, 0.44, 0.36, 1.0], mat::BRICK),   // postmodern red brick & limestone
            with([0.26, 0.38, 0.48, 1.0], mat::CURTAIN),
            with([0.30, 0.44, 0.40, 1.0], mat::METAL),
        ),
    }
}

fn supertall_palette(pal: u8) -> ([f32; 4], Rgba, Rgba) {
    match pal % 4 {
        0 => (
            [0.36, 0.56, 0.72, 1.0],                     // crisp sky-blue glass
            with([0.84, 0.86, 0.88, 1.0], mat::METAL),   // white/silver steel
            with([0.24, 0.38, 0.50, 1.0], mat::METAL),
        ),
        1 => (
            [0.34, 0.56, 0.52, 1.0],                     // emerald/sea-glass
            with([0.78, 0.80, 0.80, 1.0], mat::METAL),
            with([0.24, 0.36, 0.34, 1.0], mat::METAL),
        ),
        2 => (
            [0.44, 0.50, 0.58, 1.0],                     // silver-chrome glass
            with([0.26, 0.28, 0.32, 1.0], mat::METAL),   // dark titanium fins
            with([0.84, 0.86, 0.88, 1.0], mat::METAL),
        ),
        _ => (
            [0.30, 0.42, 0.58, 1.0],                     // deep sapphire glass
            with([0.76, 0.72, 0.66, 1.0], mat::METAL),   // champagne aluminium
            with([0.22, 0.30, 0.42, 1.0], mat::METAL),
        ),
    }
}

// ---- Shared Low-Poly Architectural Primitives ------------------------------

const ROOF_TAR: Rgba = with([0.34, 0.35, 0.37, 1.0], mat::TARROOF);
const DARK_IRON: Rgba = with([0.18, 0.19, 0.21, 1.0], mat::METAL);
const LOBBY_GLASS: Rgba = with([0.30, 0.44, 0.56, 1.0], mat::GLASS);

/// Build a vertical curtain-wall glazed shaft with 3D corner/intermediate
/// structural piers and periodic belt courses (low vertex count even at 60+ floors!).
#[allow(clippy::too_many_arguments)]
fn glazed_shaft(
    m: &mut Mesh,
    x0: f32,
    z0: f32,
    x1: f32,
    z1: f32,
    y0: f32,
    y1: f32,
    glass: Rgba,
    pier: Rgba,
    roof: Rgba,
    pier_step: f32,
    pier_w: f32,
    pier_d: f32,
    belt_floors: usize,
) {
    if y1 <= y0 + 0.02 || x1 <= x0 + 0.04 || z1 <= z0 + 0.04 {
        return;
    }
    // Inner curtain-wall volume (just 20 verts for all 4 walls + roof!)
    m.cuboid([x0, y0, z0], [x1, y1, z1], glass, roof);

    // 4 solid corner piers anchoring the silhouette
    let cw = (pier_w * 1.35).min((x1 - x0) * 0.16);
    let cd = (pier_w * 1.35).min((z1 - z0) * 0.16);
    for &(cx, sx) in &[(x0, 1.0f32), (x1, -1.0)] {
        for &(cz, sz) in &[(z0, 1.0f32), (z1, -1.0)] {
            let px0 = (cx - sx * pier_d).min(cx + sx * cw);
            let px1 = (cx - sx * pier_d).max(cx + sx * cw);
            let pz0 = (cz - sz * pier_d).min(cz + sz * cd);
            let pz1 = (cz - sz * pier_d).max(cz + sz * cd);
            m.cuboid([px0, y0, pz0], [px1, y1, pz1], pier, pier);
        }
    }

    // Intermediate vertical piers / fins along X faces (+Z and -Z)
    let span_x = (x1 - x0) - 2.0 * cw;
    let nx = ((span_x / pier_step).round() as usize).clamp(0, 14);
    if nx >= 2 {
        for i in 1..nx {
            let x = x0 + cw + span_x * (i as f32 / nx as f32);
            m.block([x - pier_w * 0.5, y0, z1], [x + pier_w * 0.5, y1, z1 + pier_d], pier);
            m.block([x - pier_w * 0.5, y0, z0 - pier_d], [x + pier_w * 0.5, y1, z0], pier);
        }
    }
    // Intermediate vertical piers / fins along Z faces (+X and -X)
    let span_z = (z1 - z0) - 2.0 * cd;
    let nz = ((span_z / pier_step).round() as usize).clamp(0, 14);
    if nz >= 2 {
        for i in 1..nz {
            let z = z0 + cd + span_z * (i as f32 / nz as f32);
            m.block([x1, y0, z - pier_w * 0.5], [x1 + pier_d, y1, z + pier_w * 0.5], pier);
            m.block([x0 - pier_d, y0, z - pier_w * 0.5], [x0, y1, z + pier_w * 0.5], pier);
        }
    }

    // Periodic horizontal belt/spandrel ledges (capped so 100-floor towers stay lean)
    if belt_floors > 0 {
        let floors = ((y1 - y0) / FLOOR_H).floor() as usize;
        let step = belt_floors.max(floors / 16).max(1);
        let mut f = step;
        while f < floors {
            let y = y0 + f as f32 * FLOOR_H;
            m.block(
                [x0 - pier_d * 0.7, y - 0.014, z0 - pier_d * 0.7],
                [x1 + pier_d * 0.7, y + 0.014, z1 + pier_d * 0.7],
                pier,
            );
            f += step;
        }
    }
    // Top parapet coping
    m.block(
        [x0 - pier_d * 0.9, y1 - 0.032, z0 - pier_d * 0.9],
        [x1 + pier_d * 0.9, y1 + 0.025, z1 + pier_d * 0.9],
        pier,
    );
}

/// Build a tapered four-sided glass/masonry prism (for contemporary supertalls).
#[allow(clippy::too_many_arguments)]
fn tapered_prism(
    m: &mut Mesh,
    x0: f32,
    z0: f32,
    x1: f32,
    z1: f32,
    y0: f32,
    y1: f32,
    top_scale: f32,
    wall: Rgba,
    roof: Rgba,
) {
    let cx = 0.5 * (x0 + x1);
    let cz = 0.5 * (z0 + z1);
    let tx0 = cx + (x0 - cx) * top_scale;
    let tx1 = cx + (x1 - cx) * top_scale;
    let tz0 = cz + (z0 - cz) * top_scale;
    let tz1 = cz + (z1 - cz) * top_scale;
    let inside = [cx, 0.5 * (y0 + y1), cz];

    let b00 = [x0, y0, z0];
    let b10 = [x1, y0, z0];
    let b11 = [x1, y0, z1];
    let b01 = [x0, y0, z1];
    let t00 = [tx0, y1, tz0];
    let t10 = [tx1, y1, tz0];
    let t11 = [tx1, y1, tz1];
    let t01 = [tx0, y1, tz1];

    m.quad_out(b00, b10, t10, t00, wall, inside);
    m.quad_out(b10, b11, t11, t10, wall, inside);
    m.quad_out(b11, b01, t01, t11, wall, inside);
    m.quad_out(b01, b00, t00, t01, wall, inside);
    m.quad_out(t00, t10, t11, t01, roof, inside);
}

/// Add a grand street-facing lobby entrance & awning/canopy at +Z.
fn lobby_entrance(m: &mut Mesh, z_front: f32, w: f32, h: f32, frame: Rgba, canopy: Rgba) {
    let ew = (w * 0.34).clamp(0.16, 0.65);
    let eh = h.clamp(0.16, 0.34);
    m.mark_door(0.0, z_front, ew, eh);
    m.block([-ew * 0.52, 0.0, z_front - 0.01], [ew * 0.52, eh + 0.025, z_front + 0.028], frame);
    m.block([-ew * 0.44, 0.0, z_front + 0.022], [ew * 0.44, eh, z_front + 0.032], LOBBY_GLASS);
    // Entrance canopy projecting toward the sidewalk
    m.block([-ew * 0.60, eh + 0.01, z_front], [ew * 0.60, eh + 0.042, z_front + 0.11], canopy);
}

/// Add a recessed rooftop mechanical penthouse & optional spire/mast.
fn rooftop_crown_mech(m: &mut Mesh, cx: f32, cz: f32, rx: f32, rz: f32, y: f32, wall: Rgba, spire_h: f32) {
    let pw = (rx * 0.55).clamp(0.10, 0.65);
    let pd = (rz * 0.55).clamp(0.10, 0.55);
    let ph = (0.14 + rx.min(rz) * 0.16).min(0.32);
    m.cuboid([cx - pw, y, cz - pd], [cx + pw, y + ph, cz + pd], wall, ROOF_TAR);
    if spire_h > 0.05 {
        let base_r = (pw.min(pd) * 0.18).clamp(0.015, 0.045);
        m.cylinder(cx, cz, y + ph, y + ph + spire_h * 0.38, base_r, 6, wall, DARK_IRON);
        m.cone(cx, cz, y + ph + spire_h * 0.38, y + ph + spire_h, base_r * 0.72, 6, DARK_IRON);
    }
}

/// Add residential cantilevered balcony strips on a shaft (cheaply: 1 ledge every 2 floors).
fn residential_balconies(m: &mut Mesh, x0: f32, z0: f32, x1: f32, z1: f32, y0: f32, y1: f32, col: Rgba) {
    let floors = ((y1 - y0) / FLOOR_H).floor() as usize;
    let step = (floors / 12).max(2);
    let bw = ((x1 - x0) * 0.72).max(0.18);
    let cx = 0.5 * (x0 + x1);
    let mut f = 1;
    while f < floors {
        let y = y0 + f as f32 * FLOOR_H;
        m.block([cx - bw * 0.5, y, z1], [cx + bw * 0.5, y + 0.036, z1 + 0.055], col);
        m.block([cx - bw * 0.5, y, z0 - 0.055], [cx + bw * 0.5, y + 0.036, z0], col);
        f += step;
    }
}

/// Low-poly stone planters & miniature plaza trees on wide street setbacks.
fn add_plaza_planters(m: &mut Mesh, hw: f32, hd: f32, seed: u8) {
    let stone = with([0.64, 0.62, 0.58, 1.0], mat::STONE);
    let foliage = with(
        if seed % 2 == 0 { [0.24, 0.44, 0.22, 1.0] } else { [0.28, 0.48, 0.24, 1.0] },
        mat::FOLIAGE,
    );
    let bark = with([0.36, 0.26, 0.18, 1.0], mat::BARK);
    let z = hd - 0.06;
    for sgn in [-1.0f32, 1.0] {
        let x = sgn * (hw - 0.09);
        m.block([x - 0.055, 0.0, z - 0.055], [x + 0.055, 0.045, z + 0.055], stone);
        m.cylinder(x, z, 0.045, 0.14, 0.012, 5, bark, bark);
        m.sphere([x, 0.20, z], [0.065, 0.075, 0.065], foliage, 6, 4);
    }
}

// ---- Era 0: 1895 Chicago School / Beaux-Arts -------------------------------

#[allow(clippy::too_many_arguments)]
fn build_chicago(m: &mut Mesh, hw: f32, hd: f32, h: f32, arch: u8, pal: u8, _flip: bool, residential: bool) {
    let (stone, brick, roof) = chicago_palette(pal);
    let glass = with(
        if residential { [0.28, 0.34, 0.40, 1.0] } else { [0.24, 0.32, 0.38, 1.0] },
        mat::CURTAIN,
    );
    let (bx, bz) = (hw * 0.92, hd * 0.90);
    let pod_h = (h * 0.22).clamp(FLOOR_H * 2.0, FLOOR_H * 4.0);

    // Rusticated limestone podium with arcade piers
    glazed_shaft(m, -bx, -bz, bx, bz, 0.0, pod_h, glass, stone, stone, 0.26, 0.06, 0.025, 0);
    // Heavy podium cornice separating base from shaft
    m.block([-bx - 0.035, pod_h - 0.03, -bz - 0.035], [bx + 0.035, pod_h + 0.028, bz + 0.035], stone);
    lobby_entrance(m, bz, bx * 2.0, pod_h * 0.72, stone, DARK_IRON);

    match arch {
        1 if bx >= 0.65 => {
            // Beaux-Arts H-plan / light-court wings above podium
            let wing_w = (bx * 0.54).max(0.24);
            let bridge_z = bz * 0.22;
            glazed_shaft(m, -bx * 0.96, -bz * 0.94, -bx * 0.96 + wing_w, bz * 0.94, pod_h, h, glass, brick, roof, 0.24, 0.048, 0.022, 3);
            glazed_shaft(m, bx * 0.96 - wing_w, -bz * 0.94, bx * 0.96, bz * 0.94, pod_h, h, glass, brick, roof, 0.24, 0.048, 0.022, 3);
            glazed_shaft(m, -bx * 0.96 + wing_w - 0.04, -bz * 0.85, bx * 0.96 - wing_w + 0.04, bridge_z, pod_h, h * 0.96, glass, brick, ROOF_TAR, 0.24, 0.045, 0.02, 3);
            // Ornate mansard caps on both front wings
            let mh = (wing_w * 0.32).clamp(0.10, 0.28);
            m.hip(-bx * 0.98, -bz * 0.96, -bx * 0.96 + wing_w + 0.02, bz * 0.96, h, mh, roof);
            m.hip(bx * 0.96 - wing_w - 0.02, -bz * 0.96, bx * 0.98, bz * 0.96, h, mh, roof);
        }
        2 => {
            // Romanesque masonry shaft with steep hip roof & copper lantern
            glazed_shaft(m, -bx * 0.95, -bz * 0.93, bx * 0.95, bz * 0.93, pod_h, h, glass, brick, roof, 0.25, 0.055, 0.024, 4);
            m.block([-bx - 0.03, h - 0.04, -bz - 0.03], [bx + 0.03, h + 0.02, bz + 0.03], stone);
            let rh = (bx.min(bz) * 0.55).clamp(0.14, 0.42);
            m.hip(-bx * 0.96, -bz * 0.94, bx * 0.96, bz * 0.94, h + 0.02, rh, roof);
            let lr = (bx.min(bz) * 0.14).clamp(0.05, 0.16);
            m.cuboid([-lr, h + rh * 0.72, -lr], [lr, h + rh + 0.14, lr], stone, roof);
            m.hip(-lr * 1.1, -lr * 1.1, lr * 1.1, lr * 1.1, h + rh + 0.14, lr * 1.1, roof);
        }
        3 if h >= FLOOR_H * 10.0 => {
            // Broad commercial base + central clock/campanile tower
            let mid_h = (h * 0.52).max(pod_h + FLOOR_H * 2.0);
            glazed_shaft(m, -bx * 0.96, -bz * 0.94, bx * 0.96, bz * 0.94, pod_h, mid_h, glass, brick, ROOF_TAR, 0.24, 0.05, 0.022, 3);
            m.block([-bx - 0.035, mid_h - 0.03, -bz - 0.035], [bx + 0.035, mid_h + 0.03, bz + 0.035], stone);
            let tx = (bx * 0.44).min(bz * 0.65).max(0.20);
            let tz = (bz * 0.46).min(bx * 0.65).max(0.20);
            glazed_shaft(m, -tx, -tz, tx, tz, mid_h, h, glass, brick, roof, 0.22, 0.045, 0.02, 4);
            m.block([-tx - 0.03, h - 0.03, -tz - 0.03], [tx + 0.03, h + 0.025, tz + 0.03], stone);
            let ch = (tx.min(tz) * 0.95).clamp(0.16, 0.46);
            m.hip(-tx * 0.96, -tz * 0.96, tx * 0.96, tz * 0.96, h + 0.025, ch, roof);
            m.cone(0.0, 0.0, h + 0.025 + ch, h + 0.025 + ch + 0.22, 0.018, 6, DARK_IRON);
        }
        _ => {
            // Classic Chicago School tripartite palace (base + shaft + attic + deep bracketed cornice)
            let attic_h = (FLOOR_H * 1.3).min(h * 0.16);
            let shaft_top = (h - attic_h).max(pod_h + FLOOR_H);
            glazed_shaft(m, -bx * 0.95, -bz * 0.93, bx * 0.95, bz * 0.93, pod_h, shaft_top, glass, brick, stone, 0.24, 0.052, 0.022, 3);
            // Recessed attic frieze + deep projecting cornice
            m.block([-bx * 0.98, shaft_top - 0.02, -bz * 0.96], [bx * 0.98, shaft_top + 0.025, bz * 0.96], stone);
            glazed_shaft(m, -bx * 0.94, -bz * 0.92, bx * 0.94, bz * 0.92, shaft_top, h, glass, stone, ROOF_TAR, 0.22, 0.05, 0.018, 0);
            m.block([-bx - 0.06, h - 0.035, -bz - 0.06], [bx + 0.06, h + 0.035, bz + 0.06], stone);
            rooftop_crown_mech(m, 0.0, -bz * 0.15, bx * 0.65, bz * 0.55, h + 0.035, brick, 0.0);
        }
    }
}

// ---- Era 1: 1928 Art Deco / Jazz Age Ziggurat ------------------------------

#[allow(clippy::too_many_arguments)]
fn build_art_deco(m: &mut Mesh, hw: f32, hd: f32, h: f32, arch: u8, pal: u8, _flip: bool, residential: bool) {
    let (wall, trim, crown) = deco_palette(pal);
    let glass = with(
        if residential { [0.24, 0.30, 0.36, 1.0] } else { [0.20, 0.28, 0.36, 1.0] },
        mat::CURTAIN,
    );
    let (bx, bz) = (hw * 0.92, hd * 0.90);

    if arch == 3 && hw >= 0.72 {
        // Central Park / San Remo style twin Art Deco towers over a shared limestone podium
        let pod_h = (h * 0.28).clamp(FLOOR_H * 3.0, FLOOR_H * 8.0);
        glazed_shaft(m, -bx, -bz, bx, bz, 0.0, pod_h, glass, wall, ROOF_TAR, 0.22, 0.048, 0.022, 3);
        m.block([-bx - 0.025, pod_h - 0.03, -bz - 0.025], [bx + 0.025, pod_h + 0.02, bz + 0.025], trim);
        lobby_entrance(m, bz, bx * 2.0, (pod_h * 0.45).min(0.32), trim, trim);

        let gap = (bx * 0.14).max(0.08);
        let tw = (bx - gap) * 0.46;
        let td = bz * 0.72;
        let cx = gap * 0.5 + tw;
        let mid_h = pod_h + (h - pod_h) * 0.62;
        let top_h = h * 0.94;
        for sx in [-cx, cx] {
            glazed_shaft(m, sx - tw, -td, sx + tw, td, pod_h, mid_h, glass, wall, ROOF_TAR, 0.20, 0.042, 0.02, 4);
            glazed_shaft(m, sx - tw * 0.76, -td * 0.76, sx + tw * 0.76, td * 0.76, mid_h, top_h, glass, wall, crown, 0.18, 0.036, 0.018, 4);
            m.hip(sx - tw * 0.72, -td * 0.72, sx + tw * 0.72, td * 0.72, top_h, (tw.min(td) * 0.75).clamp(0.12, 0.34), crown);
            m.cone(sx, 0.0, top_h + (tw.min(td) * 0.75).clamp(0.12, 0.34), top_h + 0.55, 0.016, 6, crown);
        }
        return;
    }

    // Telescoping Art Deco ziggurat with strong vertical fluting & ornate setback crown
    let y1 = (h * 0.30).max(FLOOR_H * 3.0);
    let y2 = h * 0.68;
    let y3 = h * 0.92;
    glazed_shaft(m, -bx, -bz, bx, bz, 0.0, y1, glass, wall, ROOF_TAR, 0.22, 0.052, 0.026, 4);
    lobby_entrance(m, bz, bx * 2.0, (y1 * 0.42).min(0.34), trim, trim);

    // Stage 2 setback
    let (x2, z2) = (bx * 0.78, bz * 0.78);
    glazed_shaft(m, -x2, -z2, x2, z2, y1, y2, glass, wall, ROOF_TAR, 0.20, 0.048, 0.025, 5);
    m.block([-x2 - 0.02, y2 - 0.025, -z2 - 0.02], [x2 + 0.02, y2 + 0.02, z2 + 0.02], trim);

    // Stage 3 slender fluted crown shaft
    let (x3, z3) = (bx * 0.56, bz * 0.56);
    glazed_shaft(m, -x3, -z3, x3, z3, y2, y3, glass, wall, crown, 0.18, 0.042, 0.024, 5);

    // Crown treatment by archetype
    let crown_base = y3;
    match arch {
        1 => {
            // Chrysler-style stepped metallic terraced crown + needle spire
            let step_h = ((h - y3) * 0.55).max(0.12);
            m.cuboid([-x3 * 0.80, crown_base, -z3 * 0.80], [x3 * 0.80, crown_base + step_h, z3 * 0.80], crown, crown);
            m.cuboid([-x3 * 0.56, crown_base + step_h, -z3 * 0.56], [x3 * 0.56, crown_base + step_h * 1.85, z3 * 0.56], crown, crown);
            let peak_y = crown_base + step_h * 1.85;
            let pyr_h = (x3.min(z3) * 0.65).clamp(0.14, 0.42);
            m.hip(-x3 * 0.56, -z3 * 0.56, x3 * 0.56, z3 * 0.56, peak_y, pyr_h, crown);
            let spire = (h * 0.14).clamp(0.28, 1.35);
            m.cone(0.0, 0.0, peak_y + pyr_h * 0.9, peak_y + pyr_h + spire, (x3.min(z3) * 0.10).clamp(0.015, 0.045), 6, crown);
        }
        2 => {
            // Black & Gold stepped lantern with glowing accent crown band
            let lh = ((h - y3) * 0.9).max(0.16);
            m.cuboid([-x3 * 0.72, crown_base, -z3 * 0.72], [x3 * 0.72, crown_base + lh, z3 * 0.72], trim, crown);
            m.cuboid([-x3 * 0.44, crown_base + lh, -z3 * 0.44], [x3 * 0.44, crown_base + lh * 1.6, z3 * 0.44], crown, crown);
            let spire = (h * 0.10).clamp(0.20, 0.85);
            m.cone(0.0, 0.0, crown_base + lh * 1.6, crown_base + lh * 1.6 + spire, 0.022, 6, trim);
        }
        _ => {
            // Empire State style mooring mast & tiered steel spire
            let mast_base = crown_base + ((h - y3) * 0.6).max(0.12);
            m.cuboid([-x3 * 0.72, crown_base, -z3 * 0.72], [x3 * 0.72, mast_base, z3 * 0.72], wall, crown);
            let r = (x3.min(z3) * 0.30).clamp(0.06, 0.24);
            let mast_h = (h * 0.08).clamp(0.18, 0.65);
            m.cylinder(0.0, 0.0, mast_base, mast_base + mast_h, r, 8, crown, crown);
            let spire = (h * 0.13).clamp(0.26, 1.25);
            m.cone(0.0, 0.0, mast_base + mast_h, mast_base + mast_h + spire, r * 0.35, 6, DARK_IRON);
        }
    }
}

// ---- Era 2: 1950s Postwar Modernist Slab -----------------------------------

#[allow(clippy::too_many_arguments)]
fn build_postwar(m: &mut Mesh, hw: f32, hd: f32, h: f32, arch: u8, pal: u8, flip: bool, residential: bool) {
    let (stone, spandrel, glass) = postwar_palette(pal);
    let (bx, bz) = (hw * 0.92, hd * 0.88);
    let pod_h = (h * 0.16).clamp(FLOOR_H * 1.6, FLOOR_H * 3.0);

    // Sleek 2-story travertine/glazed podium
    m.cuboid([-bx, 0.0, -bz], [bx, pod_h, bz], stone, ROOF_TAR);
    m.block([-bx + 0.05, 0.03, bz], [bx - 0.05, pod_h - 0.05, bz + 0.012], LOBBY_GLASS);
    m.block([-bx - 0.015, pod_h - 0.03, -bz - 0.015], [bx + 0.015, pod_h + 0.015, bz + 0.015], spandrel);
    lobby_entrance(m, bz, bx * 2.0, (pod_h * 0.75).min(0.28), DARK_IRON, spandrel);

    match arch {
        0 => {
            // Lever House asymmetric floating slab over podium
            let shift = if flip { -bx * 0.18 } else { bx * 0.18 };
            let (sx, sz) = (bx * 0.68, bz * 0.56);
            glazed_shaft(m, shift - sx, -sz, shift + sx, sz, pod_h, h, glass, spandrel, ROOF_TAR, 0.24, 0.024, 0.014, 1);
            if residential {
                residential_balconies(m, shift - sx, -sz, shift + sx, sz, pod_h + FLOOR_H, h, stone);
            }
            rooftop_crown_mech(m, shift, 0.0, sx, sz, h, spandrel, 0.0);
        }
        2 if bx >= 0.55 && bz >= 0.50 => {
            // Cruciform / T-plan modernist tower
            let (sx, sz) = (bx * 0.88, bz * 0.44);
            let (cx, cz) = (bx * 0.42, bz * 0.84);
            glazed_shaft(m, -sx, -sz, sx, sz, pod_h, h, glass, spandrel, ROOF_TAR, 0.24, 0.028, 0.016, 2);
            glazed_shaft(m, -cx, -cz, cx, cz, pod_h, h * 0.96, glass, stone, ROOF_TAR, 0.24, 0.028, 0.016, 2);
            rooftop_crown_mech(m, 0.0, 0.0, cx, sz, h, stone, 0.0);
        }
        _ => {
            // Mid-century solid limestone end-walls + crisp horizontal ribbon glazing
            let (sx, sz) = (bx * 0.84, bz * 0.68);
            glazed_shaft(m, -sx, -sz, sx, sz, pod_h, h, glass, spandrel, ROOF_TAR, 0.26, 0.022, 0.014, 1);
            // Bold solid travertine end shear walls
            let end_w = (sx * 0.14).clamp(0.05, 0.18);
            m.cuboid([-sx - 0.015, pod_h, -sz - 0.015], [-sx + end_w, h + 0.03, sz + 0.015], stone, stone);
            m.cuboid([sx - end_w, pod_h, -sz - 0.015], [sx + 0.015, h + 0.03, sz + 0.015], stone, stone);
            if residential {
                residential_balconies(m, -sx + end_w, -sz, sx - end_w, sz, pod_h + FLOOR_H, h, stone);
            }
            rooftop_crown_mech(m, 0.0, 0.0, sx * 0.7, sz * 0.7, h, stone, 0.0);
        }
    }
}

// ---- Era 3: 1960s-70s International / Brutalist ----------------------------

#[allow(clippy::too_many_arguments)]
fn build_international(m: &mut Mesh, hw: f32, hd: f32, h: f32, arch: u8, pal: u8, flip: bool, residential: bool) {
    let (frame, conc, glass_rgb) = intl_palette(pal);
    let glass = with(glass_rgb, mat::CURTAIN);
    let (bx, bz) = (hw * 0.86, hd * 0.82);
    let lob_h = (FLOOR_H * 2.0).min(h * 0.20);

    match arch {
        1 if hw >= 0.65 && h >= FLOOR_H * 16.0 => {
            // Sears / Willis style bundled-tube stepped steel tower
            let sgn = if flip { -1.0 } else { 1.0 };
            let y1 = h * 0.50;
            let y2 = h * 0.78;
            // Full base bundle
            glazed_shaft(m, -bx, -bz, bx, bz, 0.0, y1, glass, frame, ROOF_TAR, 0.20, 0.026, 0.016, 4);
            lobby_entrance(m, bz, bx * 2.0, lob_h * 0.8, frame, frame);
            // Mid bundle (2/3 footprint)
            let (mx0, mx1) = if sgn > 0.0 { (-bx, bx * 0.35) } else { (-bx * 0.35, bx) };
            glazed_shaft(m, mx0, -bz * 0.92, mx1, bz * 0.92, y1, y2, glass, frame, ROOF_TAR, 0.20, 0.026, 0.016, 4);
            // Upper crown bundle
            let (tx0, tx1) = if sgn > 0.0 { (-bx * 0.92, bx * 0.10) } else { (-bx * 0.10, bx * 0.92) };
            glazed_shaft(m, tx0, -bz * 0.72, tx1, bz * 0.72, y2, h, glass, frame, ROOF_TAR, 0.20, 0.026, 0.016, 4);
            // Twin broadcast masts
            let tcx = 0.5 * (tx0 + tx1);
            let sp = (h * 0.14).clamp(0.32, 1.45);
            for dx in [-0.14, 0.14] {
                let x = tcx + dx * (tx1 - tx0).min(1.0);
                m.cone(x, 0.0, h, h + sp, 0.018, 6, with([0.86, 0.86, 0.86, 1.0], mat::METAL));
            }
        }
        2 => {
            // Sculpted Brutalist precast concrete with deep recessed ribbon bands
            glazed_shaft(m, -bx, -bz, bx, bz, 0.0, h, glass, conc, ROOF_TAR, 0.32, 0.068, 0.036, 1);
            lobby_entrance(m, bz, bx * 2.0, lob_h * 0.8, conc, conc);
            // Heavy cantilevered concrete mechanical crown
            let ch = (FLOOR_H * 1.5).min(0.28);
            m.cuboid([-bx - 0.03, h - 0.02, -bz - 0.03], [bx + 0.03, h + ch, bz + 0.03], conc, ROOF_TAR);
        }
        3 => {
            // Concrete point-block / residential balcony tower
            let (sx, sz) = if residential { (bx * 0.86, bz * 0.78) } else { (bx * 0.92, bz * 0.84) };
            glazed_shaft(m, -sx, -sz, sx, sz, 0.0, h, glass, conc, ROOF_TAR, 0.28, 0.044, 0.022, 2);
            residential_balconies(m, -sx, -sz, sx, sz, lob_h, h, conc);
            lobby_entrance(m, sz, sx * 2.0, lob_h * 0.8, conc, frame);
            rooftop_crown_mech(m, 0.0, 0.0, sx * 0.65, sz * 0.65, h, conc, 0.0);
        }
        _ => {
            // Miesian Seagram box: recessed double-height glass lobby behind pilotis + bronze curtain wall
            m.cuboid([-bx * 0.84, 0.0, -bz * 0.82], [bx * 0.84, lob_h, bz * 0.82], LOBBY_GLASS, frame);
            // Perimeter structural pilotis columns
            let cols = ((bx * 2.0 / 0.34).round() as usize).clamp(2, 10);
            for i in 0..=cols {
                let x = -bx + (bx * 2.0) * (i as f32 / cols as f32);
                m.block([x - 0.02, 0.0, bz - 0.04], [x + 0.02, lob_h, bz], frame);
                m.block([x - 0.02, 0.0, -bz], [x + 0.02, lob_h, -bz + 0.04], frame);
            }
            // Monolithic curtain wall shaft with crisp vertical I-beam mullions
            glazed_shaft(m, -bx, -bz, bx, bz, lob_h, h, glass, frame, ROOF_TAR, 0.18, 0.020, 0.018, 6);
            // Recessed dark louvered mechanical top
            let mh = (FLOOR_H * 1.4).min(0.26);
            m.cuboid([-bx * 0.88, h, -bz * 0.86], [bx * 0.88, h + mh, bz * 0.86], frame, ROOF_TAR);
        }
    }
}

// ---- Era 4: 1980s-90s Postmodern Corporate ---------------------------------

#[allow(clippy::too_many_arguments)]
fn build_postmodern(m: &mut Mesh, hw: f32, hd: f32, h: f32, arch: u8, pal: u8, _flip: bool, residential: bool) {
    let (granite, glass, cap) = pomo_palette(pal);
    let (bx, bz) = (hw * 0.88, hd * 0.84);
    let y1 = (h * 0.24).max(FLOOR_H * 2.5);
    let y2 = h * 0.78;

    // Granite podium with monumental arched/framed entry portal
    glazed_shaft(m, -bx, -bz, bx, bz, 0.0, y1, glass, granite, ROOF_TAR, 0.24, 0.056, 0.025, 2);
    let port_w = (bx * 0.42).clamp(0.18, 0.56);
    let port_h = (y1 * 0.68).clamp(0.20, 0.44);
    m.cuboid([-port_w, 0.0, bz], [port_w, port_h, bz + 0.06], granite, granite);
    m.gable(-port_w - 0.02, bz - 0.01, port_w + 0.02, bz + 0.07, port_h, port_w * 0.42, true, granite, granite);
    m.mark_door(0.0, bz + 0.06, port_w * 1.3, port_h * 0.82);
    m.block([-port_w * 0.65, 0.0, bz + 0.055], [port_w * 0.65, port_h * 0.82, bz + 0.066], LOBBY_GLASS);

    // Mid shaft (stepped slightly in with corner notches)
    let (x2, z2) = (bx * 0.86, bz * 0.84);
    glazed_shaft(m, -x2, -z2, x2, z2, y1, y2, glass, granite, ROOF_TAR, 0.22, 0.048, 0.022, 3);
    if residential {
        residential_balconies(m, -x2, -z2, x2, z2, y1 + FLOOR_H, y2, granite);
    }

    // Upper crown shaft + iconic Postmodern top
    let (x3, z3) = (bx * 0.70, bz * 0.70);
    glazed_shaft(m, -x3, -z3, x3, z3, y2, h, glass, granite, cap, 0.20, 0.044, 0.02, 3);

    match arch {
        0 => {
            // Iconic Chippendale broken-pediment crown (AT&T / Sony style)
            let ph = (x3.min(z3) * 0.55).clamp(0.16, 0.44);
            let gap = x3 * 0.18;
            m.gable(-x3, -z3, -gap, z3, h, ph, true, granite, granite);
            m.gable(gap, -z3, x3, z3, h, ph, true, granite, granite);
        }
        1 => {
            // Illuminated copper/glass pyramid crown + finial
            let ph = (x3.min(z3) * 0.82).clamp(0.20, 0.58);
            m.hip(-x3, -z3, x3, z3, h, ph, cap);
            m.cone(0.0, 0.0, h + ph * 0.92, h + ph + (h * 0.09).clamp(0.18, 0.75), 0.02, 6, cap);
        }
        2 => {
            // Stepped Postmodern lantern & colonnade crown
            let lh = (FLOOR_H * 1.8).min(0.32);
            m.cuboid([-x3 * 0.74, h, -z3 * 0.74], [x3 * 0.74, h + lh, z3 * 0.74], glass, cap);
            m.block([-x3 * 0.82, h + lh - 0.03, -z3 * 0.82], [x3 * 0.82, h + lh + 0.03, z3 * 0.82], granite);
            m.hip(-x3 * 0.76, -z3 * 0.76, x3 * 0.76, z3 * 0.76, h + lh + 0.03, lh * 0.75, cap);
        }
        _ => {
            // Broad pitched granite gable crown with recessed oculus/glass notch
            let ph = (x3.min(z3) * 0.62).clamp(0.16, 0.48);
            m.gable(-x3, -z3, x3, z3, h, ph, false, cap, granite);
            m.block([-x3 * 0.28, h + ph * 0.15, z3 - 0.01], [x3 * 0.28, h + ph * 0.65, z3 + 0.02], LOBBY_GLASS);
        }
    }
}

// ---- Era 5: 2000s+ Contemporary / Tapered Glass Supertall ------------------

#[allow(clippy::too_many_arguments)]
fn build_supertall(m: &mut Mesh, hw: f32, hd: f32, h: f32, arch: u8, pal: u8, flip: bool, residential: bool) {
    let (glass_rgb, metal, accent) = supertall_palette(pal);
    let glass = with(glass_rgb, mat::CURTAIN);
    let (bx, bz) = (hw * 0.88, hd * 0.84);
    let pod_h = (h * 0.14).clamp(FLOOR_H * 2.0, FLOOR_H * 4.0);

    // Double-height glass & steel podium atrium
    glazed_shaft(m, -bx, -bz, bx, bz, 0.0, pod_h, glass, metal, ROOF_TAR, 0.26, 0.028, 0.018, 0);
    lobby_entrance(m, bz, bx * 2.0, (pod_h * 0.78).min(0.34), metal, accent);

    match arch {
        0 => {
            // Sleek tapered glass supertall with diagonal fins & twin spires
            let (sx, sz) = (bx * 0.86, bz * 0.84);
            tapered_prism(m, -sx, -sz, sx, sz, pod_h, h, 0.56, glass, metal);
            // 4 sleek sloped corner steel spines following the taper
            for &(x_s, z_s) in &[(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let p0 = [x_s * sx, pod_h, z_s * sz];
                let p1 = [x_s * sx * 0.56, h, z_s * sz * 0.56];
                m.beam(p0, p1, 0.024, metal);
            }
            // Horizontal sky-lobby accent rings
            for frac in [0.36f32, 0.68] {
                let y = pod_h + (h - pod_h) * frac;
                let sc = 1.0 - (1.0 - 0.56) * frac;
                m.block(
                    [-sx * sc - 0.015, y - 0.025, -sz * sc - 0.015],
                    [sx * sc + 0.015, y + 0.025, sz * sc + 0.015],
                    metal,
                );
            }
            // Slanted glass crown & twin spires
            let (tx, tz) = (sx * 0.56, sz * 0.56);
            let ch = (tx.min(tz) * 0.75).clamp(0.18, 0.55);
            tapered_prism(m, -tx, -tz, tx, tz, h, h + ch, 0.72, glass, metal);
            let sp = (h * 0.14).clamp(0.32, 1.55);
            m.cone(0.0, 0.0, h + ch, h + ch + sp, (tx.min(tz) * 0.10).clamp(0.016, 0.045), 6, metal);
        }
        1 => {
            // Shifting cantilevered sky-terrace volumes with green setback decks
            let green = with([0.26, 0.48, 0.24, 1.0], mat::GRASS);
            let y2 = pod_h + (h - pod_h) * 0.42;
            let y3 = pod_h + (h - pod_h) * 0.76;
            let sgn = if flip { -1.0f32 } else { 1.0 };
            glazed_shaft(m, -bx * 0.86, -bz * 0.82, bx * 0.86, bz * 0.82, pod_h, y2, glass, metal, green, 0.22, 0.022, 0.016, 4);
            let sh1 = sgn * bx * 0.08;
            glazed_shaft(m, sh1 - bx * 0.70, -bz * 0.68, sh1 + bx * 0.70, bz * 0.68, y2, y3, glass, metal, green, 0.22, 0.022, 0.016, 4);
            let sh2 = -sgn * bx * 0.06;
            glazed_shaft(m, sh2 - bx * 0.54, -bz * 0.54, sh2 + bx * 0.54, bz * 0.54, y3, h, glass, accent, metal, 0.20, 0.022, 0.016, 4);
            if residential {
                residential_balconies(m, -bx * 0.86, -bz * 0.82, bx * 0.86, bz * 0.82, pod_h + FLOOR_H, y2, metal);
            }
            rooftop_crown_mech(m, sh2, 0.0, bx * 0.45, bz * 0.45, h, accent, (h * 0.08).clamp(0.20, 0.75));
        }
        3 if hw >= 0.78 => {
            // Contemporary twin glass towers linked by a glazed skybridge
            let gap = (bx * 0.16).max(0.08);
            let tw = (bx - gap) * 0.46;
            let td = bz * 0.74;
            let cx = gap * 0.5 + tw;
            let h_a = h;
            let h_b = h * 0.86;
            let (xa, xb) = if flip { (cx, -cx) } else { (-cx, cx) };
            glazed_shaft(m, xa - tw, -td, xa + tw, td, pod_h, h_a, glass, metal, metal, 0.22, 0.022, 0.016, 5);
            glazed_shaft(m, xb - tw, -td, xb + tw, td, pod_h, h_b, glass, metal, metal, 0.22, 0.022, 0.016, 5);
            // Elevated glass skybridge connecting the twin towers
            let by = pod_h + (h_b - pod_h) * 0.62;
            let bh = (FLOOR_H * 1.8).min(0.30);
            m.cuboid([-cx + tw - 0.02, by, -td * 0.42], [cx - tw + 0.02, by + bh, td * 0.42], glass, metal);
            m.block([-cx + tw - 0.02, by - 0.025, -td * 0.44], [cx - tw + 0.02, by, td * 0.44], accent);
            // Angled blade parapets on both tops
            m.cuboid([xa - tw * 0.9, h_a, -td * 0.8], [xa + tw * 0.9, h_a + 0.18, td * 0.8], accent, metal);
            rooftop_crown_mech(m, xa, 0.0, tw * 0.6, td * 0.6, h_a + 0.18, metal, (h * 0.10).clamp(0.24, 0.95));
        }
        _ => {
            // Sculpted bevelled sail / diagonal wedge crown supertall
            let (sx, sz) = (bx * 0.82, bz * 0.78);
            let split_y = h * 0.82;
            glazed_shaft(m, -sx, -sz, sx, sz, pod_h, split_y, glass, metal, ROOF_TAR, 0.20, 0.022, 0.018, 5);
            if residential {
                residential_balconies(m, -sx, -sz, sx, sz, pod_h + FLOOR_H, split_y, metal);
            }
            // Dramatic diagonal sail slice rising from one edge to the opposite edge
            let (lo_z, hi_z) = if flip { (sz, -sz) } else { (-sz, sz) };
            let inside = [0.0, split_y - 0.1, 0.0];
            let b0 = [-sx, split_y, lo_z];
            let b1 = [sx, split_y, lo_z];
            let b2 = [sx, split_y, hi_z];
            let b3 = [-sx, split_y, hi_z];
            let t2 = [sx, h, hi_z];
            let t3 = [-sx, h, hi_z];
            // Sloped glass roof plane
            m.quad_out(b0, b1, t2, t3, glass, inside);
            // Tall back/front vertical glass face under the peak
            m.quad_out(b3, b2, t2, t3, glass, inside);
            // Triangular side walls
            m.tri_out(b0, b3, t3, metal, inside);
            m.tri_out(b1, t2, b2, metal, inside);
            // Crisp metallic ridge blade along the peak
            m.block([-sx - 0.015, h - 0.02, hi_z - 0.02], [sx + 0.015, h + 0.04, hi_z + 0.02], accent);
            let sp = (h * 0.11).clamp(0.22, 1.0);
            m.cone(0.0, hi_z * 0.65, h - 0.05, h + sp, 0.016, 6, metal);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_era_skyscrapers_build_cleanly_within_footprint_and_vertex_budget() {
        for style in 0..=5u8 {
            for arch in 0..4u8 {
                for (w_q, d_q, floors) in [(4, 4, 14), (8, 4, 30), (16, 12, 60), (24, 16, 95)] {
                    let spec = SkySpec {
                        style,
                        w_q,
                        d_q,
                        floors,
                        residential: arch % 2 == 1,
                        seed: arch + (style * 4),
                    };
                    let mesh = spec.build();
                    assert!(!mesh.indices.is_empty(), "empty mesh for {spec:?}");
                    assert!(
                        mesh.positions.iter().all(|p| p[0].is_finite() && p[1].is_finite() && p[2].is_finite()),
                        "non-finite vertex in {spec:?}"
                    );
                    let (lo, hi) = mesh.bounds();
                    let hw = spec.width() * 0.5 + 0.16;
                    let hd = spec.depth() * 0.5 + 0.18;
                    assert!(lo[0] >= -hw && hi[0] <= hw, "X out of bounds for {spec:?}: [{}, {}] vs +/-{hw}", lo[0], hi[0]);
                    assert!(lo[2] >= -hd && hi[2] <= hd, "Z out of bounds for {spec:?}: [{}, {}] vs +/-{hd}", lo[2], hi[2]);
                    assert!(hi[1] >= spec.height() * 0.9, "too short for {spec:?}: {} vs {}", hi[1], spec.height());
                    // Even a 95-floor whole-block supertall must stay well under 8,000 verts!
                    assert!(
                        mesh.vertex_count() < 8_000,
                        "vertex budget exceeded for {spec:?}: {} verts",
                        mesh.vertex_count()
                    );
                    // Multi-stage Far LOD tiers must be present and non-empty.
                    let tiers = spec.lod_tiers();
                    assert!(!tiers.is_empty(), "missing LOD tiers for {spec:?}");
                    if style == 1 {
                        assert!(tiers.len() >= 3, "Art Deco ziggurat should have multi-stage Far LOD");
                    }
                }
            }
        }
    }
}
