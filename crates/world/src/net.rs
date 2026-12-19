//! Roads and railways: one graph of nodes and cubic segments. A segment
//! is a way (a road of some type, or a railway) built in some year; a node
//! may stand above the ground (a raised road's deck). Where ways cross at
//! grade they meet at a node: a junction of roads, a level crossing of a
//! road and a railway. A raised way passes over without meeting.
//!
//! Heights come from each segment's profile: on the ground it follows the
//! land (filling dips to a gentle grade), over water it is a bridge, and
//! between raised nodes it is a deck on piers.

use crate::geom::*;
use crate::water::{WATER_LEVEL, wet};
use crate::Map;

/// What a segment is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Way {
    /// A dirt country lane, one lane each way.
    Lane,
    /// A town street with sidewalks, one lane each way.
    Street,
    /// Two lanes each way.
    Avenue,
    /// Two lanes each way either side of a planted median.
    Boulevard,
    /// Two fast lanes each way, no sidewalks, no frontage.
    Expressway,
    Rail,
}

impl Way {
    pub const ALL: [Way; 6] = [Way::Lane, Way::Street, Way::Avenue, Way::Boulevard, Way::Expressway, Way::Rail];

    pub fn name(self) -> &'static str {
        match self {
            Way::Lane => "Country lane",
            Way::Street => "Street",
            Way::Avenue => "Avenue",
            Way::Boulevard => "Boulevard",
            Way::Expressway => "Expressway",
            Way::Rail => "Railway",
        }
    }

    pub fn is_road(self) -> bool {
        self != Way::Rail
    }

    /// Half the way's width, sidewalks included (a railway's bed: two
    /// tracks, `track::GAP` apart).
    pub const fn half(self) -> f32 {
        match self {
            Way::Lane => 0.32,
            Way::Street => 0.5,
            Way::Avenue => 0.72,
            Way::Boulevard => 0.95,
            Way::Expressway => 0.8,
            Way::Rail => 0.48,
        }
    }

    /// Sidewalk width each side (none on lanes, expressways and rails).
    pub fn sidewalk(self) -> f32 {
        match self {
            Way::Street => 0.1,
            Way::Avenue | Way::Boulevard => 0.12,
            _ => 0.0,
        }
    }

    /// Width of the median between the two directions.
    pub fn median(self) -> f32 {
        match self {
            Way::Boulevard => 0.26,
            Way::Expressway => 0.08,
            _ => 0.0,
        }
    }

    /// Lanes each way.
    pub fn lanes(self) -> usize {
        match self {
            Way::Avenue | Way::Boulevard | Way::Expressway => 2,
            _ => 1,
        }
    }

    /// The offset of lane k (0 innermost) from the centre line, on the
    /// right of the direction of travel.
    pub fn lane_offset(self, k: usize) -> f32 {
        let road = self.half() - self.sidewalk() - self.median() * 0.5;
        let w = road / self.lanes() as f32;
        self.median() * 0.5 + w * (k as f32 + 0.5)
    }

    /// Top speed, units per second of game time.
    pub fn speed(self) -> f32 {
        match self {
            Way::Lane => 0.6,
            Way::Street => 1.0,
            Way::Avenue => 1.2,
            Way::Boulevard => 1.3,
            Way::Expressway => 2.2,
            Way::Rail => 2.0,
        }
    }

    /// The first year it can be built.
    pub fn from_year(self) -> i32 {
        match self {
            Way::Lane | Way::Street | Way::Rail => 1885,
            Way::Avenue => 1900,
            Way::Boulevard => 1910,
            Way::Expressway => 1950,
        }
    }

    /// Price per unit of length on the ground, in 1885 dollars (the tile
    /// game charged $40 a road tile, $80 a rail tile).
    pub fn cost(self) -> f64 {
        match self {
            Way::Lane => 25.0,
            Way::Street => 40.0,
            Way::Avenue => 80.0,
            Way::Boulevard => 120.0,
            Way::Expressway => 220.0,
            Way::Rail => 80.0,
        }
    }

    /// The steepest it may climb (rise per unit along it): streets as
    /// steep as real ones get, the wide ways gentler, the railway gentlest
    /// (looser than a main line's 1 to 2%, so it can still cross the
    /// hills). Kyle: "15 / 10 / 7 / 4".
    pub fn grade(self) -> f32 {
        match self {
            Way::Lane | Way::Street => 0.15,
            Way::Avenue | Way::Boulevard => 0.10,
            Way::Expressway => 0.07,
            Way::Rail => 0.04,
        }
    }

    /// The first year tunnels can be bored for this kind of way.
    pub fn tunnel_year(self) -> i32 {
        match self {
            Way::Rail => 1895,
            _ => 1920,
        }
    }

    /// The tightest bend allowed (radius, in units). Early roads, laid by
    /// survey chain and horse, are held to gentler bends; fast ways always
    /// need wide ones.
    pub fn min_radius(self, year: i32) -> f32 {
        let base = match self {
            Way::Lane => 0.6,
            Way::Street => 0.8,
            Way::Avenue => 1.4,
            Way::Boulevard => 2.0,
            Way::Expressway => 6.0,
            Way::Rail => 4.0,
        };
        let era = if year < 1900 {
            1.6
        } else if year < 1930 {
            1.3
        } else {
            1.0
        };
        base * era
    }
}

/// Prices rise over the years: a dollar of 1885 buys less road later.
pub fn price_index(year: i32) -> f64 {
    1.0 + 0.012 * (year - 1885).max(0) as f64
}

/// Extra per unit of length over water / valleys, on a raised deck, and
/// through a tunnel.
pub const BRIDGE_EXTRA: f64 = 300.0;
pub const DECK_EXTRA: f64 = 150.0;
pub const TUNNEL_EXTRA: f64 = 520.0;
/// How high a raised way stands, and the clearance of a bridge over water.
pub const DECK_HEIGHT: f32 = 1.0;
pub const CLEARANCE: f32 = 0.22;
/// How far above dry valley ground a bridge deck starts/ends (from rim to
/// rim) once a dip exceeds `MAX_BANK`, and the minimum cover over a tunnel.
pub const VALLEY_BRIDGE_DROP: f32 = 0.35;
pub const TUNNEL_COVER: f32 = 0.45;
/// Structural bridge styles: each unlocks in its era, has a span and
/// clearance height envelope, and carries its own cost and architecture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum BridgeKind {
    /// Automatically pick the best eligible style for the era, way, span and
    /// clearance height.
    #[default]
    Auto,
    /// Battered timber trestle bents with X-bracing (1885+, short/low).
    TimberTrestle,
    /// Multi-span stone masonry arches with cutwater piers (1885+, short/medium).
    StoneArch,
    /// Riveted steel plate girders on piers (1895+, medium spans).
    SteelGirder,
    /// Overhead Warren/Pratt steel through-truss (1895+, medium-long / heavy rail).
    SteelTruss,
    /// Parabolic steel deck arch springing from valley walls (1905+, deep gorges).
    SteelArch,
    /// Tapered concrete box-girder viaduct on hammerhead piers (1930+, long/modern).
    ConcreteViaduct,
    /// Tall twin pylons with fan of stay cables (1955+, long & high crossings).
    CableStayed,
    /// Twin monumental towers with sweeping catenary cables (1920+, unlimited road spans).
    Suspension,
}

impl BridgeKind {
    pub const ALL: [BridgeKind; 9] = [
        BridgeKind::Auto,
        BridgeKind::TimberTrestle,
        BridgeKind::StoneArch,
        BridgeKind::SteelGirder,
        BridgeKind::SteelTruss,
        BridgeKind::SteelArch,
        BridgeKind::ConcreteViaduct,
        BridgeKind::CableStayed,
        BridgeKind::Suspension,
    ];

    pub const CHOICES: [BridgeKind; 8] = [
        BridgeKind::TimberTrestle,
        BridgeKind::StoneArch,
        BridgeKind::SteelGirder,
        BridgeKind::SteelTruss,
        BridgeKind::SteelArch,
        BridgeKind::ConcreteViaduct,
        BridgeKind::CableStayed,
        BridgeKind::Suspension,
    ];

    pub fn name(self) -> &'static str {
        match self {
            BridgeKind::Auto => "Auto bridge",
            BridgeKind::TimberTrestle => "Timber trestle",
            BridgeKind::StoneArch => "Stone arch",
            BridgeKind::SteelGirder => "Steel girder",
            BridgeKind::SteelTruss => "Steel truss",
            BridgeKind::SteelArch => "Steel arch",
            BridgeKind::ConcreteViaduct => "Concrete viaduct",
            BridgeKind::CableStayed => "Cable-stayed",
            BridgeKind::Suspension => "Suspension",
        }
    }

    pub fn short_name(self) -> &'static str {
        match self {
            BridgeKind::Auto => "Auto",
            BridgeKind::TimberTrestle => "Trestle",
            BridgeKind::StoneArch => "Stone",
            BridgeKind::SteelGirder => "Girder",
            BridgeKind::SteelTruss => "Truss",
            BridgeKind::SteelArch => "Arch",
            BridgeKind::ConcreteViaduct => "Viaduct",
            BridgeKind::CableStayed => "Stayed",
            BridgeKind::Suspension => "Susp.",
        }
    }

    pub fn from_year(self) -> i32 {
        match self {
            BridgeKind::Auto | BridgeKind::TimberTrestle | BridgeKind::StoneArch => 1885,
            BridgeKind::SteelGirder | BridgeKind::SteelTruss => 1895,
            BridgeKind::SteelArch => 1905,
            BridgeKind::Suspension => 1920,
            BridgeKind::ConcreteViaduct => 1930,
            BridgeKind::CableStayed => 1955,
        }
    }

    /// Shortest span (in units) where this bridge form makes structural sense.
    pub fn min_span(self) -> f32 {
        match self {
            BridgeKind::SteelTruss => 2.0,
            BridgeKind::SteelArch => 3.5,
            BridgeKind::CableStayed => 5.5,
            BridgeKind::Suspension => 7.5,
            _ => 0.0,
        }
    }

    /// Longest single bridged span (in units) this bridge type can carry.
    pub fn max_span(self) -> f32 {
        match self {
            BridgeKind::TimberTrestle => 10.0,
            BridgeKind::StoneArch => 12.0,
            BridgeKind::SteelGirder => 16.0,
            BridgeKind::SteelTruss => 26.0,
            BridgeKind::SteelArch => 32.0,
            BridgeKind::ConcreteViaduct => 36.0,
            BridgeKind::CableStayed => 55.0,
            BridgeKind::Suspension | BridgeKind::Auto => f32::INFINITY,
        }
    }

    /// Deepest clearance height from riverbed / valley floor to deck (units).
    pub fn max_height(self) -> f32 {
        match self {
            BridgeKind::TimberTrestle => 2.6,
            BridgeKind::StoneArch => 3.0,
            BridgeKind::SteelGirder => 4.2,
            BridgeKind::SteelTruss => 5.5,
            BridgeKind::ConcreteViaduct => 8.0,
            BridgeKind::SteelArch => 8.5,
            BridgeKind::CableStayed => 14.0,
            BridgeKind::Suspension | BridgeKind::Auto => f32::INFINITY,
        }
    }

    /// Whether this bridge type can carry `way`.
    pub fn allows_way(self, way: Way) -> bool {
        match self {
            BridgeKind::Suspension => way.is_road(),
            _ => true,
        }
    }

    /// Relative construction cost multiplier on top of `BRIDGE_EXTRA`.
    pub fn cost_mult(self) -> f64 {
        match self {
            BridgeKind::Auto => 1.0,
            BridgeKind::TimberTrestle => 0.75,
            BridgeKind::StoneArch => 1.15,
            BridgeKind::SteelGirder => 1.0,
            BridgeKind::SteelTruss => 1.35,
            BridgeKind::SteelArch => 1.65,
            BridgeKind::ConcreteViaduct => 1.25,
            BridgeKind::CableStayed => 2.10,
            BridgeKind::Suspension => 2.50,
        }
    }

    /// Cycle to the next style (wrapping around `ALL`).
    pub fn next(self) -> BridgeKind {
        let i = Self::ALL.iter().position(|&k| k == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    /// Cycle to the previous style.
    pub fn prev(self) -> BridgeKind {
        let i = Self::ALL.iter().position(|&k| k == self).unwrap_or(0);
        Self::ALL[(i + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    /// All concrete bridge types structurally eligible for this span, clearance
    /// height, year and way kind.
    pub fn eligible(span: f32, height: f32, year: i32, way: Way) -> Vec<BridgeKind> {
        Self::CHOICES
            .into_iter()
            .filter(|k| {
                k.from_year() <= year
                    && k.allows_way(way)
                    && span >= k.min_span() - 1e-3
                    && span <= k.max_span() + 1e-3
                    && height <= k.max_height() + 1e-3
            })
            .collect()
    }

    /// Check whether this bridge kind can carry a crossing of `span` length
    /// and `height` max clearance in `year` for `way`, explaining why not (and
    /// suggesting valid alternatives) if it cannot.
    pub fn check(self, span: f32, height: f32, year: i32, way: Way) -> Result<BridgeKind, String> {
        let alts = || {
            let ok = Self::eligible(span, height, year, way);
            if ok.is_empty() {
                String::new()
            } else {
                let list: Vec<&str> = ok.iter().map(|k| k.name()).collect();
                format!(" — press V for {}", list.join(", "))
            }
        };
        if self == BridgeKind::Auto {
            return self.resolve(span, height, year, way).ok_or_else(|| {
                let soonest = Self::CHOICES
                    .into_iter()
                    .filter(|k| k.allows_way(way) && span >= k.min_span() && span <= k.max_span() && height <= k.max_height())
                    .min_by_key(|k| k.from_year());
                match soonest {
                    Some(k) => format!(
                        "Crossing too long or high for {year} bridges (span {span:.1}, height {height:.1}; {} arrives in {})",
                        k.name(),
                        k.from_year()
                    ),
                    None => format!("Crossing exceeds structural bridge limits (span {span:.1}, height {height:.1})"),
                }
            });
        }
        if self.from_year() > year {
            return Err(format!("{} bridges arrive in {}{}", self.name(), self.from_year(), alts()));
        }
        if !self.allows_way(way) {
            return Err(format!("{} bridges carry roads only, not railways{}", self.name(), alts()));
        }
        if span < self.min_span() - 1e-3 {
            return Err(format!(
                "{} bridge needs a span of at least {:.1} units (this span is {span:.1}){}",
                self.name(),
                self.min_span(),
                alts()
            ));
        }
        if span > self.max_span() + 1e-3 {
            return Err(format!(
                "{} bridge spans at most {:.0} units (this span is {span:.1}){}",
                self.name(),
                self.max_span(),
                alts()
            ));
        }
        if height > self.max_height() + 1e-3 {
            return Err(format!(
                "{} bridge clears at most {:.1} units high (this drop is {height:.1}){}",
                self.name(),
                self.max_height(),
                alts()
            ));
        }
        Ok(self)
    }

    /// Resolve `self` (picking the best era- and geometry-authentic style when
    /// `Auto`) for a bridge of `span` length and `height` max clearance.
    pub fn resolve(self, span: f32, height: f32, year: i32, way: Way) -> Option<BridgeKind> {
        if self != BridgeKind::Auto {
            return self.check(span, height, year, way).ok();
        }
        let ok = Self::eligible(span, height, year, way);
        if ok.is_empty() {
            return None;
        }
        // Preferred order depends on era, way type, span length, and valley depth.
        let prefs: &[BridgeKind] = if span >= 28.0 || height >= 8.5 {
            if way.is_road() && year >= 1955 {
                &[BridgeKind::CableStayed, BridgeKind::Suspension, BridgeKind::ConcreteViaduct, BridgeKind::SteelArch]
            } else {
                &[BridgeKind::Suspension, BridgeKind::CableStayed, BridgeKind::ConcreteViaduct, BridgeKind::SteelArch]
            }
        } else if height >= 3.4 {
            // Deep gorge / high valley crossing: arch, viaduct, or stayed.
            if year >= 1955 && span >= 14.0 {
                &[BridgeKind::SteelArch, BridgeKind::ConcreteViaduct, BridgeKind::CableStayed, BridgeKind::SteelTruss, BridgeKind::Suspension]
            } else if year >= 1930 {
                &[BridgeKind::SteelArch, BridgeKind::ConcreteViaduct, BridgeKind::SteelTruss, BridgeKind::Suspension, BridgeKind::SteelGirder]
            } else {
                &[BridgeKind::SteelArch, BridgeKind::SteelTruss, BridgeKind::SteelGirder, BridgeKind::Suspension]
            }
        } else if way == Way::Rail {
            if year < 1895 {
                &[BridgeKind::TimberTrestle, BridgeKind::StoneArch]
            } else if year < 1935 {
                &[BridgeKind::SteelTruss, BridgeKind::SteelGirder, BridgeKind::SteelArch, BridgeKind::StoneArch, BridgeKind::TimberTrestle]
            } else {
                &[BridgeKind::ConcreteViaduct, BridgeKind::SteelTruss, BridgeKind::SteelGirder, BridgeKind::SteelArch, BridgeKind::CableStayed]
            }
        } else if year < 1895 {
            if way == Way::Lane {
                &[BridgeKind::TimberTrestle, BridgeKind::StoneArch]
            } else {
                &[BridgeKind::StoneArch, BridgeKind::TimberTrestle]
            }
        } else if year < 1930 {
            if span >= 8.0 {
                &[BridgeKind::SteelTruss, BridgeKind::SteelArch, BridgeKind::SteelGirder, BridgeKind::Suspension, BridgeKind::StoneArch]
            } else {
                &[BridgeKind::StoneArch, BridgeKind::SteelGirder, BridgeKind::SteelTruss, BridgeKind::TimberTrestle]
            }
        } else if matches!(way, Way::Expressway | Way::Boulevard) {
            if span >= 16.0 {
                &[BridgeKind::CableStayed, BridgeKind::ConcreteViaduct, BridgeKind::SteelArch, BridgeKind::Suspension, BridgeKind::SteelTruss]
            } else {
                &[BridgeKind::ConcreteViaduct, BridgeKind::SteelArch, BridgeKind::SteelGirder, BridgeKind::CableStayed, BridgeKind::Suspension]
            }
        } else {
            &[BridgeKind::ConcreteViaduct, BridgeKind::SteelGirder, BridgeKind::SteelTruss, BridgeKind::SteelArch, BridgeKind::CableStayed, BridgeKind::Suspension, BridgeKind::StoneArch]
        };
        for &k in prefs {
            if ok.contains(&k) {
                return Some(k);
            }
        }
        ok.first().copied()
    }
}
/// The steepest a way laid before grades climbs (rise per unit; see
/// `Seg::graded`). Ways laid since keep to their kind's (`Way::grade`).
pub const MAX_GRADE: f32 = 0.14;
/// The deepest a way's cutting may go into the ground, and the highest its
/// embankment may stand on it (units; a unit is about 16 m): past them a
/// way is too steep for the ground there.
pub const MAX_CUT: f32 = 1.0;
pub const MAX_BANK: f32 = 1.0;
/// How far round a node the land's fall is read (`Net::lay_nodes`): past
/// a junction's reach, and past where most ways' beds ease the ground
/// beside them back to its own slope.
pub const TILT_REACH: f32 = 2.0;
/// Snapping and joining distance.
pub const EPS: f32 = 0.05;
pub const MIN_SEG: f32 = 0.2;
/// Spacing of a profile's samples.
pub const PROFILE_STEP: f32 = 0.25;
/// Rounded kerb radius at junctions.
pub const CORNER_R: f32 = 0.18;
/// How many pieces of a street a junction may reach through (`Net::reach`).
pub(crate) const REACH: u8 = 4;
/// How far short of a join a junction stops on the piece before it
/// rather than reaching through (clear of the join's own bend).
const ONWARD_CLEAR: f32 = 0.3;
/// How far along curving streets a corner looks for where their kerbs
/// meet (`Net::corner_reach`); past it, they're taken as running straight.
const CORNER_LOOK: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Node {
    pub p: P,
    /// Height above the ground (0: on it).
    pub elev: f32,
    /// How the land falls where it was laid (rise per unit east and
    /// south: `Net::lay_nodes`): the junction there tilts with it as far
    /// as the ways meeting there may climb (`Net::tilt`). Nothing in saves
    /// from before (format 11 and older): their junctions lie flat.
    #[serde(default, deserialize_with = "crate::save::since_12", serialize_with = "crate::save::write_since_12")]
    pub tilt: P,
    /// The height of the ground it was laid on (`Net::lay_nodes`): it
    /// keeps it, as the ways laid beside it later move the ground round
    /// it. None in the water, and in saves from before (format 11 and
    /// older): those lie at the ground's height as it is now.
    #[serde(default, deserialize_with = "crate::save::since_12", serialize_with = "crate::save::write_since_12")]
    pub ground: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Seg {
    pub a: usize,
    pub b: usize,
    /// The curve's two inner control points.
    pub c: [P; 2],
    pub way: Way,
    /// The year it was built (its surface and bridge style go by it).
    pub built: i32,
    /// Car trips along it a week (commuters and trucks), smoothed.
    #[serde(default)]
    pub vol: f32,
    /// Of those, the trucks (goods carts before the motor age), smoothed
    /// alike.
    #[serde(default)]
    pub trucks: f32,
    /// Laid with the map (the railway, the way in): kept up by the county
    /// and the railway company, not the town.
    #[serde(default)]
    pub county: bool,
    /// Streetcar track laid along it, and how many ride it a week.
    #[serde(default)]
    pub tram: bool,
    /// Bus line running along it.
    #[serde(default)]
    pub bus: bool,
    #[serde(default)]
    pub riders: f32,
    /// A sewer runs under it.
    #[serde(default)]
    pub sewer: bool,
    /// Paved since it was built (modern::DIRT, SETTS or ASPHALT).
    #[serde(default)]
    pub paved: u8,
    /// Wear, 0 (sound) to 1 (potholes and ruts).
    #[serde(default)]
    pub wear: f32,
    /// Its plots run deep (the road tool's Deep plots): `plots::DEEP`
    /// back from the road rather than `plots::PLOT_DEPTH`.
    #[serde(default)]
    pub deep: bool,
    /// Street parking along its kerbs (`kerb.rs`).
    #[serde(default)]
    pub kerb: crate::kerb::Kerb,
    /// Laid to its kind's grade (`Way::grade`), cut into the ground as
    /// well as banked up on it (`Net::profile`). False for the ways of
    /// saves from before grades (format 10): they stand as they were
    /// drawn, banked up to `MAX_GRADE` and brought down to their
    /// junctions.
    #[serde(default, deserialize_with = "crate::save::since_11", serialize_with = "crate::save::write_since_11")]
    pub graded: bool,
    /// Chosen bridge style for bridged/elevated stretches (format 13; `Auto`
    /// picks an era- and span-appropriate bridge automatically).
    #[serde(default, deserialize_with = "crate::save::since_13", serialize_with = "crate::save::write_since_13")]
    pub bridge: BridgeKind,
    /// Whether deep cuttings through hills become tunnels (format 13).
    #[serde(default, deserialize_with = "crate::save::since_13", serialize_with = "crate::save::write_since_13")]
    pub tunnel: bool,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Net {
    pub nodes: Vec<Node>,
    pub segs: Vec<Seg>,
    /// Its index, if it has been made since its shape last changed (not
    /// saved; see `Net::index`). Whatever changes the shape clears it:
    /// `split_seg`, `push_seg`, `remove_seg`, `compact`, `merge_through`.
    #[serde(skip)]
    held: crate::near::Held,
}

/// Solve a x = b for three unknowns (None if it's singular).
fn solve3(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<[f64; 3]> {
    for c in 0..3 {
        let p = (c..3).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[p][c].abs() < 1e-9 {
            return None;
        }
        a.swap(c, p);
        b.swap(c, p);
        let (pivot, bc) = (a[c], b[c]);
        for (r, (row, br)) in a.iter_mut().zip(b.iter_mut()).enumerate() {
            if r != c {
                let f = row[c] / pivot[c];
                for (x, &y) in row.iter_mut().zip(&pivot).skip(c) {
                    *x -= f * y;
                }
                *br -= f * bc;
            }
        }
    }
    Some([b[0] / a[0][0], b[1] / a[1][1], b[2] / a[2][2]])
}

/// The plane a junction lies on (`Net::plane`): its node's place and
/// height, and its tilt (rise per unit east and south).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plane {
    pub p: P,
    pub y: f32,
    pub tilt: P,
}

impl Plane {
    /// Its height at q.
    pub fn y(&self, q: P) -> f32 {
        self.y + dot(self.tilt, sub(q, self.p))
    }
}

/// Why a way can't be laid where it lies for steepness
/// (`Net::too_steep`): the words, and the points along it where it's too
/// steep (for the preview).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Steep {
    pub why: String,
    pub at: Vec<P>,
}

/// One end of a segment, at a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct End {
    pub seg: usize,
    /// The segment's start (node `a`) rather than its end.
    pub at_a: bool,
}

/// Where a way leaves a junction.
#[derive(Clone, Copy, Debug)]
pub struct Mouth {
    /// The end of the piece it leaves the node by.
    pub from: End,
    /// The end of the piece it lies on: `from`'s, or one further along
    /// the street where the junction reaches through short pieces (see
    /// `Net::reach`), `pieces` of them.
    pub end: End,
    pub pieces: u8,
    pub way: Way,
    /// Direction it leaves the node in (unit).
    pub dir: P,
    /// How far along the street the junction reaches, how far of that
    /// along the piece it lies on, and the parameter there.
    pub trim: f32,
    pub trim_here: f32,
    pub t: f32,
    /// The centre of the way there, and its direction away from the node.
    pub at: P,
    pub along: P,
}

impl Mouth {
    pub fn half(&self) -> f32 {
        self.way.half()
    }

    /// The way's edge at the mouth, `h` from the centre, on its left (as
    /// it leaves the node) or its right.
    pub fn edge(&self, h: f32, on_left: bool) -> P {
        add(self.at, mul(if on_left { left(self.along) } else { right(self.along) }, h))
    }
}

/// The roads (or the railways) meeting at a node.
#[derive(Clone, Debug)]
pub struct Junction {
    pub node: usize,
    pub p: P,
    /// Anticlockwise.
    pub mouths: Vec<Mouth>,
}

/// Which way a vehicle turns going through a junction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Straight,
    Left,
    Right,
    /// Back the way it came (only at a dead end).
    Back,
}

/// A way through a junction: in along one segment, out along another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub node: usize,
    pub from: End,
    pub to: End,
    pub turn: Turn,
}

/// Where the way's bed is at a point along it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bed {
    /// On the ground (or an embankment raised from it).
    Ground,
    /// Over water or spanning a steep valley.
    Bridge,
    /// On a raised deck well above the land.
    Deck,
    /// Bored underground through a ridge or hill.
    Tunnel,
}

/// A point along a segment's profile.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub t: f32,
    pub p: P,
    /// Distance along the segment.
    pub s: f32,
    /// The way's height there, and the land's.
    pub y: f32,
    pub ground: f32,
    pub bed: Bed,
}

impl Net {
    pub fn bez(&self, s: usize) -> Bez {
        let g = &self.segs[s];
        [self.nodes[g.a].p, g.c[0], g.c[1], self.nodes[g.b].p]
    }

    /// Index its ways by where they lie (`near::Ways`), for `nearest_on`,
    /// `over_way` and `ends` to look things up in until its shape changes.
    /// In a city they'd otherwise go through every way each time.
    pub fn index(&mut self) {
        if self.held.0.is_none() {
            self.held.0 = Some(std::sync::Arc::new(crate::near::NetIndex::new(self)));
        }
    }

    /// Its ways by where they lie: its own index if it has one.
    pub fn ways(&self) -> std::sync::Arc<crate::near::NetIndex> {
        self.held.0.clone().unwrap_or_else(|| std::sync::Arc::new(crate::near::NetIndex::new(self)))
    }

    pub fn ends(&self, n: usize) -> Vec<End> {
        if let Some(i) = &self.held.0 {
            return i.ends.get(n).cloned().unwrap_or_default();
        }
        self.ends_afresh(n)
    }

    pub(crate) fn ends_afresh(&self, n: usize) -> Vec<End> {
        let mut v = Vec::new();
        for (s, g) in self.segs.iter().enumerate() {
            if g.a == n {
                v.push(End { seg: s, at_a: true });
            }
            if g.b == n {
                v.push(End { seg: s, at_a: false });
            }
        }
        v
    }

    /// The node at the other end of segment s from node n.
    pub fn other_node(&self, s: usize, n: usize) -> usize {
        if self.segs[s].a == n { self.segs[s].b } else { self.segs[s].a }
    }

    pub fn other(&self, e: End) -> usize {
        if e.at_a { self.segs[e.seg].b } else { self.segs[e.seg].a }
    }

    pub fn node_of(&self, e: End) -> usize {
        if e.at_a { self.segs[e.seg].a } else { self.segs[e.seg].b }
    }

    /// The direction a segment leaves its node in, at that end.
    pub fn dir_from(&self, e: End) -> P {
        let b = self.bez(e.seg);
        if e.at_a { tangent(&b, 0.0) } else { mul(tangent(&b, 1.0), -1.0) }
    }

    pub fn raised(&self, s: usize) -> bool {
        let g = &self.segs[s];
        self.nodes[g.a].elev > 0.0 || self.nodes[g.b].elev > 0.0
    }

    /// The nearest node with a way within r that `ok` accepts.
    pub fn nearest_node(&self, p: P, r: f32, ok: impl Fn(&Seg) -> bool) -> Option<usize> {
        let mut used = vec![false; self.nodes.len()];
        for g in self.segs.iter().filter(|g| ok(g)) {
            used[g.a] = true;
            used[g.b] = true;
        }
        self.nodes
            .iter()
            .enumerate()
            .filter(|(n, q)| used[*n] && dist(q.p, p) <= r)
            .min_by(|a, b| dist(a.1.p, p).total_cmp(&dist(b.1.p, p)))
            .map(|(n, _)| n)
    }

    /// The nearest point on any way `ok` accepts, within r: (segment,
    /// parameter, point, distance).
    pub fn nearest_on(&self, p: P, r: f32, ok: impl Fn(&Seg) -> bool) -> Option<(usize, f32, P, f32)> {
        if let Some(i) = &self.held.0 {
            return i.ways.nearest_on(self, p, r, ok);
        }
        self.nearest_among(0..self.segs.len(), p, r, ok)
    }

    /// `nearest_on` among the segments `cand` (ascending; `near::Ways`
    /// gives the ones near p).
    pub fn nearest_among(&self, cand: impl IntoIterator<Item = impl std::borrow::Borrow<usize>>, p: P, r: f32, ok: impl Fn(&Seg) -> bool) -> Option<(usize, f32, P, f32)> {
        self.nearest_sampled(cand, p, r, ok, |_, b| std::borrow::Cow::Owned(samples(b)))
    }

    /// `nearest_among`, with each segment's `samples` from `sm` (an index
    /// keeps them).
    pub(crate) fn nearest_sampled<'a>(
        &self,
        cand: impl IntoIterator<Item = impl std::borrow::Borrow<usize>>,
        p: P,
        r: f32,
        ok: impl Fn(&Seg) -> bool,
        sm: impl Fn(usize, &Bez) -> std::borrow::Cow<'a, [(f32, P)]>,
    ) -> Option<(usize, f32, P, f32)> {
        let mut best: Option<(usize, f32, P, f32)> = None;
        for s in cand {
            let s = *s.borrow();
            if !ok(&self.segs[s]) {
                continue;
            }
            let b = self.bez(s);
            if !near_box(&b, p, r) {
                continue;
            }
            let sm = sm(s, &b);
            for w in sm.windows(2) {
                let (q, f) = closest_on(w[0].1, w[1].1, p);
                let d = dist(q, p);
                if d <= r && best.is_none_or(|bb| d < bb.3) {
                    best = Some((s, w[0].0 + (w[1].0 - w[0].0) * f, q, d));
                }
            }
        }
        best
    }

    /// Whether p lies on a way: within its width (less `inset`) of its
    /// centre line. Exact, unlike a mask sampled on a grid.
    pub fn over_way(&self, p: P, inset: f32) -> bool {
        if let Some(i) = &self.held.0 {
            return i.ways.over_way(self, p, inset);
        }
        (0..self.segs.len()).any(|s| {
            let h = self.segs[s].way.half() - inset;
            let b = self.bez(s);
            h > 0.0 && near_box(&b, p, h) && samples(&b).windows(2).any(|w| dist(closest_on(w[0].1, w[1].1, p).0, p) < h)
        })
    }

    fn new_node(&mut self, p: P, elev: f32) -> usize {
        self.nodes.push(Node { p, elev, tilt: [0.0, 0.0], ground: None });
        self.nodes.len() - 1
    }

    /// Split a segment at t; returns the new node between the halves (at
    /// the height between its ends').
    pub fn split_seg(&mut self, s: usize, t: f32) -> usize {
        self.held.0 = None;
        let b = self.bez(s);
        let (l, r) = split(&b, t);
        let g = self.segs[s];
        let elev = self.nodes[g.a].elev + (self.nodes[g.b].elev - self.nodes[g.a].elev) * t;
        let n = self.new_node(l[3], elev);
        self.segs[s] = Seg { b: n, c: [l[1], l[2]], ..g };
        self.segs.push(Seg { a: n, b: g.b, c: [r[1], r[2]], ..g });
        n
    }

    /// The node at p for a way of `way` at height `elev`: an existing node
    /// of a way at that height within `EPS`, a split in one passing within
    /// `EPS`, or a new node.
    pub fn attach(&mut self, p: P, way: Way, elev: f32) -> usize {
        let same_level = |n: &Node| (n.elev - elev).abs() < 0.05;
        let joins = |g: &Seg| g.way.is_road() == way.is_road() || elev == 0.0;
        let nodes = self.nodes.clone();
        if let Some(n) = self.nearest_node(p, EPS, |g| joins(g) && (same_level(&nodes[g.a]) || same_level(&nodes[g.b]))) {
            if same_level(&self.nodes[n]) {
                return n;
            }
        }
        let flat_enough = |g: &Seg| joins(g) && same_level(&nodes[g.a]) && same_level(&nodes[g.b]);
        if let Some((s, t, _, _)) = self.nearest_on(p, EPS, flat_enough) {
            let l = length(&self.bez(s));
            if t * l < EPS {
                return self.segs[s].a;
            }
            if (1.0 - t) * l < EPS {
                return self.segs[s].b;
            }
            return self.split_seg(s, t);
        }
        self.new_node(p, elev)
    }

    /// Add one segment between two nodes along a curve whose ends are
    /// moved onto the nodes. No crossings are looked for.
    fn push_seg(&mut self, a: usize, b: usize, mut c: Bez, way: Way, built: i32) -> Option<usize> {
        if a == b {
            return None;
        }
        let (pa, pb) = (self.nodes[a].p, self.nodes[b].p);
        let (da, db) = (sub(pa, c[0]), sub(pb, c[3]));
        c[0] = pa;
        c[1] = add(c[1], da);
        c[2] = add(c[2], db);
        c[3] = pb;
        if length(&c) < MIN_SEG * 0.5 {
            return None;
        }
        if self.segs.iter().any(|g| {
            (g.a == a && g.b == b && dist(g.c[0], c[1]) < 0.1 && dist(g.c[1], c[2]) < 0.1)
                || (g.a == b && g.b == a && dist(g.c[0], c[2]) < 0.1 && dist(g.c[1], c[1]) < 0.1)
        }) {
            return None;
        }
        self.held.0 = None;
        self.segs.push(Seg { a, b, c: [c[1], c[2]], way, built, vol: 0.0, trucks: 0.0, county: false, tram: false, bus: false, riders: 0.0, sewer: false, paved: 0, wear: 0.0, deep: false, kerb: Default::default(), graded: true, bridge: BridgeKind::Auto, tunnel: false });
        Some(self.segs.len() - 1)
    }

    /// Add a way along a curve, from height `elev.0` above the ground to
    /// `elev.1`. Its ends join ways they touch at the same height; where it
    /// crosses a way at grade (both on the ground) they meet at a node.
    /// Returns the new segments.
    pub fn add_way(&mut self, b: Bez, way: Way, elev: (f32, f32), built: i32) -> Vec<usize> {
        let mut out = Vec::new();
        if length(&b) < MIN_SEG {
            return out;
        }
        let mut start = self.attach(b[0], way, elev.0);
        let mut rest = b;
        rest[1] = add(rest[1], sub(self.nodes[start].p, rest[0]));
        rest[0] = self.nodes[start].p;
        let end_p = b[3];
        let on_ground = elev.0 == 0.0 && elev.1 == 0.0;
        if on_ground {
            // (A way laid along another finds it again after every split:
            // plan_way refuses those, and this stops any other runaway.)
            for _ in 0..400 {
                let mut first: Option<(f32, usize, f32)> = None;
                // (`length` and `crossings`, sampling the rest once.)
                let rest_s = samples(&rest);
                let rest_len: f32 = rest_s.windows(2).map(|w| dist(w[0].1, w[1].1)).sum();
                let (l1, h1) = bbox(&rest);
                for s in 0..self.segs.len() {
                    if self.raised(s) {
                        continue;
                    }
                    let sb = self.bez(s);
                    let (l2, h2) = bbox(&sb);
                    if l1[0] > h2[0] || l2[0] > h1[0] || l1[1] > h2[1] || l2[1] > h1[1] {
                        continue;
                    }
                    for (tn, to) in crossings_sampled(&rest_s, &sb) {
                        if tn * rest_len < EPS * 2.0 || (1.0 - tn) * rest_len < EPS * 2.0 {
                            continue;
                        }
                        if first.is_none_or(|f| tn < f.0) {
                            first = Some((tn, s, to));
                        }
                    }
                }
                let Some((tn, s, to)) = first else { break };
                let sl = length(&self.bez(s));
                let n = if to * sl < EPS * 3.0 {
                    self.segs[s].a
                } else if (1.0 - to) * sl < EPS * 3.0 {
                    self.segs[s].b
                } else {
                    self.split_seg(s, to)
                };
                let (l, r) = split(&rest, tn);
                if let Some(k) = self.push_seg(start, n, l, way, built) {
                    out.push(k);
                }
                start = n;
                rest = r;
                rest[1] = add(rest[1], sub(self.nodes[n].p, rest[0]));
                rest[0] = self.nodes[n].p;
            }
        }
        let end = self.attach(end_p, way, elev.1);
        if let Some(k) = self.push_seg(start, end, rest, way, built) {
            out.push(k);
        }
        out
    }

    /// Take a segment away, and any node left with no way.
    pub fn remove_seg(&mut self, s: usize) {
        self.held.0 = None;
        self.segs.remove(s);
        self.compact();
        self.merge_through();
    }

    /// Drop nodes no segment uses, renumbering the rest.
    pub fn compact(&mut self) {
        self.held.0 = None;
        let mut used = vec![false; self.nodes.len()];
        for g in &self.segs {
            used[g.a] = true;
            used[g.b] = true;
        }
        let mut map = vec![usize::MAX; self.nodes.len()];
        let mut nodes = Vec::new();
        for (n, node) in self.nodes.iter().enumerate() {
            if used[n] {
                map[n] = nodes.len();
                nodes.push(*node);
            }
        }
        for g in self.segs.iter_mut() {
            g.a = map[g.a];
            g.b = map[g.b];
        }
        self.nodes = nodes;
    }

    /// Whether a node just joins two pieces of one way running on
    /// smoothly (no junction, no corner).
    pub fn through(&self, n: usize) -> bool {
        let e = self.ends(n);
        e.len() == 2
            && self.segs[e[0].seg].way == self.segs[e[1].seg].way
            && dot(self.dir_from(e[0]), self.dir_from(e[1])) < -0.985
    }

    /// Whether a node joins two pieces of one way running on without a
    /// real corner (one street for its plots).
    pub fn smooth(&self, n: usize) -> bool {
        let e = self.ends(n);
        e.len() == 2 && self.segs[e[0].seg].way == self.segs[e[1].seg].way && dot(self.dir_from(e[0]), self.dir_from(e[1])) < -0.9
    }

    /// Whether a segment has plots along it: roads on the ground that
    /// aren't expressways.
    pub fn fronted(&self, s: usize) -> bool {
        let w = self.segs[s].way;
        w.is_road() && w != Way::Expressway && !self.raised(s)
    }

    /// Ways at grade meeting at a node (what a street's end butts into).
    pub fn grade_degree(&self, n: usize) -> usize {
        self.ends(n).iter().filter(|e| !self.raised(e.seg)).count()
    }

    /// Streets: runs of fronted segments joined end to end through
    /// `through` nodes. Each is its segments, its points in order
    /// (sampled), and its end nodes.
    pub fn streets(&self) -> Vec<(Vec<usize>, Vec<P>, usize, usize)> {
        let mut done: Vec<bool> = (0..self.segs.len()).map(|s| !self.fronted(s)).collect();
        let mut out = Vec::new();
        for s0 in 0..self.segs.len() {
            if done[s0] {
                continue;
            }
            done[s0] = true;
            let mut start = (s0, true);
            let mut node = self.segs[s0].a;
            let mut guard = 0;
            while self.smooth(node) && guard < self.segs.len() {
                guard += 1;
                let Some(e) = self.ends(node).into_iter().find(|e| e.seg != start.0) else { break };
                if e.seg == s0 || done[e.seg] {
                    break;
                }
                done[e.seg] = true;
                start = (e.seg, !e.at_a);
                node = self.other(e);
            }
            let first_node = node;
            let mut segs = Vec::new();
            let mut pts: Vec<P> = Vec::new();
            let (mut cur, mut fwd) = start;
            let mut guard = 0;
            loop {
                guard += 1;
                done[cur] = true;
                segs.push(cur);
                let mut sm: Vec<P> = samples(&self.bez(cur)).into_iter().map(|(_, p)| p).collect();
                if !fwd {
                    sm.reverse();
                }
                if !pts.is_empty() {
                    sm.remove(0);
                }
                pts.extend(sm);
                let end = if fwd { self.segs[cur].b } else { self.segs[cur].a };
                let next = if self.smooth(end) { self.ends(end).into_iter().find(|e| e.seg != cur) } else { None };
                match next {
                    Some(e) if !segs.contains(&e.seg) && self.fronted(e.seg) && guard <= self.segs.len() => {
                        cur = e.seg;
                        fwd = e.at_a;
                    }
                    _ => {
                        out.push((segs, pts, first_node, end));
                        break;
                    }
                }
            }
        }
        out
    }

    /// Join two straight pieces of one way wherever a node does nothing
    /// but split them (left behind when a crossing way is removed). Not
    /// where they differ in what's on or under them (streetcar track on
    /// one side of the crossing only, a sewer, the paving, the county's
    /// lane, deep plots): joined, one side's would have been lost or given
    /// to the other.
    pub fn merge_through(&mut self) {
        self.held.0 = None;
        loop {
            let mut merged = false;
            for n in 0..self.nodes.len() {
                if !self.through(n) {
                    continue;
                }
                let e = self.ends(n);
                let (b1, b2) = (self.bez(e[0].seg), self.bez(e[1].seg));
                let (x, y) = (self.other(e[0]), self.other(e[1]));
                if !is_straight(&b1) || !is_straight(&b2) || x == y {
                    continue;
                }
                let (g1, g2) = (self.segs[e[0].seg], self.segs[e[1].seg]);
                if g1.tram != g2.tram || g1.bus != g2.bus || g1.sewer != g2.sewer || g1.paved != g2.paved || g1.county != g2.county || g1.deep != g2.deep || g1.graded != g2.graded || g1.bridge != g2.bridge || g1.tunnel != g2.tunnel {
                    continue;
                }
                // Street parking: only the same on both sides of both
                // (a side is the way's left or right, which one piece may
                // run the other way round from the other).
                let both = |k: &crate::kerb::Kerb| !k.on() || (k.left && k.right);
                if !g1.kerb.same_layout(&g2.kerb) || !both(&g1.kerb) {
                    continue;
                }
                let (px, py, pn) = (self.nodes[x].p, self.nodes[y].p, self.nodes[n].p);
                if cross(sub(pn, px), norm(sub(py, px))).abs() > 1e-3 {
                    continue;
                }
                let g = self.segs[e[0].seg];
                let built = g.built.min(self.segs[e[1].seg].built);
                let paved = g.paved.min(self.segs[e[1].seg].paved);
                let wear = g.wear.max(self.segs[e[1].seg].wear);
                let (s1, s2) = (e[0].seg.max(e[1].seg), e[0].seg.min(e[1].seg));
                self.segs.remove(s1);
                self.segs.remove(s2);
                self.segs.push(Seg { a: x, b: y, c: [lerp(px, py, 1.0 / 3.0), lerp(px, py, 2.0 / 3.0)], way: g.way, built, vol: g.vol, trucks: g.trucks, county: g.county, tram: g.tram, bus: g.bus, riders: g.riders, sewer: g.sewer, paved, wear, deep: g.deep, graded: g.graded, bridge: g.bridge, tunnel: g.tunnel, kerb: crate::kerb::Kerb { spaces: g1.kerb.spaces + g2.kerb.spaces, want: g1.kerb.want + g2.kerb.want, ..g1.kerb } });
                merged = true;
                break;
            }
            if !merged {
                break;
            }
        }
        self.compact();
    }

    /// The junction of the roads (or the railways) at a node: the ways
    /// that meet there and how far each is cut back for the junction's
    /// rounded kerbs.
    pub fn junction(&self, n: usize, rail: bool) -> Junction {
        if !rail && self.within(n).is_some() {
            return Junction { node: n, p: self.nodes[n].p, mouths: Vec::new() };
        }
        self.junction_here(n, rail)
    }

    /// The junction at n as if no other reached through it.
    fn junction_here(&self, n: usize, rail: bool) -> Junction {
        let p = self.nodes[n].p;
        let mut ends: Vec<(f32, End, P)> = self
            .ends(n)
            .into_iter()
            .filter(|e| (self.segs[e.seg].way == Way::Rail) == rail)
            .map(|e| {
                let d = self.dir_from(e);
                (d[1].atan2(d[0]), e, d)
            })
            .collect();
        ends.sort_by(|a, b| b.0.total_cmp(&a.0));
        let k = ends.len();
        let mut trim = vec![0.0f32; k];
        if k >= 2 && !rail {
            for i in 0..k {
                let j = (i + 1) % k;
                let (hi, hj) = (self.segs[ends[i].1.seg].way.half(), self.segs[ends[j].1.seg].way.half());
                if let Some((s, u)) = self.corner_reach(p, ends[i].1, hi, ends[j].1, hj)
                    && s > 0.0
                    && u > 0.0
                {
                    trim[i] = trim[i].max(s + CORNER_R);
                    trim[j] = trim[j].max(u + CORNER_R);
                }
            }
        }
        let mouths = ends
            .iter()
            .zip(trim)
            .map(|(&(_, e, d), tr)| {
                let (end, here, pieces, before) = if rail { (e, 0.0, 0, 0.0) } else { self.reach(e, tr) };
                let b = self.bez(end.seg);
                let t = param_at(&b, here, !end.at_a);
                let tan = tangent(&b, t);
                Mouth { from: e, end, pieces, way: self.segs[end.seg].way, dir: d, trim: before + here, trim_here: here, t, at: eval(&b, t), along: if end.at_a { tan } else { mul(tan, -1.0) } }
            })
            .collect();
        Junction { node: n, p, mouths }
    }

    /// How far along two streets leaving p (by ends e1, then e2 the next
    /// anticlockwise) their kerbs meet: where e1's left edge crosses e2's
    /// right edge, h1 and h2 out. Straight pieces as `gap_corner` has it;
    /// where either curves, along the streets as they run (on through
    /// the pieces a junction may reach through), so two leaving close
    /// together and curving apart meet where they really part, not where
    /// their first directions would have them (Kyle's 1947 town: streets
    /// 14 degrees apart, a road's width apart 1.2 out, paved as one to 4.2).
    fn corner_reach(&self, p: P, e1: End, h1: f32, e2: End, h2: f32) -> Option<(f32, f32)> {
        let (d1, d2) = (self.dir_from(e1), self.dir_from(e2));
        if is_straight(&self.bez(e1.seg)) && is_straight(&self.bez(e2.seg)) {
            return gap_corner(p, d1, h1, d2, h2);
        }
        let (l, r) = (self.edge_out(e1, h1, true), self.edge_out(e2, h2, false));
        for w1 in l.windows(2) {
            let mut first: Option<(f32, f32)> = None;
            for w2 in r.windows(2) {
                if let Some((f, g)) = seg_cross(w1[0].1, w1[1].1, w2[0].1, w2[1].1) {
                    let (s, u) = (w1[0].0 + f * (w1[1].0 - w1[0].0), w2[0].0 + g * (w2[1].0 - w2[0].0));
                    if first.is_none_or(|b| u < b.1) {
                        first = Some((s, u));
                    }
                }
            }
            if first.is_some() {
                return first;
            }
        }
        gap_corner(p, d1, h1, d2, h2)
    }

    /// The edge of the street leaving by end e, h out on its left or
    /// right, as a line of (distance along, point) out from the node, on
    /// through the pieces a junction may reach through (`reach`), to
    /// CORNER_LOOK along, then straight on as it last ran.
    fn edge_out(&self, e: End, h: f32, on_left: bool) -> Vec<(f32, P)> {
        let mut out: Vec<(f32, P)> = Vec::new();
        let (mut e, mut run, mut last) = (e, 0.0f32, None::<(P, P)>);
        'pieces: for _ in 0..=REACH {
            let b = self.bez(e.seg);
            let mut sm = samples(&b);
            if !e.at_a {
                sm.reverse();
            }
            for (t, q) in sm {
                if let Some((lq, _)) = last {
                    let step = dist(lq, q);
                    if step < 1e-6 {
                        continue;
                    }
                    run += step;
                }
                let tan = norm(tangent(&b, t));
                let d = if e.at_a { tan } else { mul(tan, -1.0) };
                out.push((run, add(q, mul(if on_left { left(d) } else { right(d) }, h))));
                last = Some((q, d));
                if run >= CORNER_LOOK {
                    break 'pieces;
                }
            }
            match self.onward(self.other(e), e.seg) {
                Some(next) => e = next,
                None => break,
            }
        }
        if let (Some((q, d)), Some(&(s, _))) = (last, out.last()) {
            out.push((s + 50.0, add(add(q, mul(d, 50.0)), mul(if on_left { left(d) } else { right(d) }, h))));
        }
        out
    }

    /// The next piece of the street on from `seg` at node n, if n does
    /// nothing but join the two (running on smoothly, on the ground), or
    /// a railway crosses it there at grade (a level crossing).
    fn onward(&self, n: usize, seg: usize) -> Option<End> {
        if !self.runs_on(n) || self.segs[seg].way == Way::Rail {
            return None;
        }
        let next = self.road_ends(n).into_iter().find(|x| x.seg != seg)?;
        (!self.raised(seg) && !self.raised(next.seg)).then_some(next)
    }

    /// The ends of roads (not railways) at node n.
    fn road_ends(&self, n: usize) -> Vec<End> {
        self.ends(n).into_iter().filter(|e| self.segs[e.seg].way != Way::Rail).collect()
    }

    /// Whether a street runs on through node n: two pieces of it joined
    /// there without a real corner, all on the ground, a railway there
    /// crossing it at grade if any (a level crossing; Kyle: a narrow
    /// junction beside one "looks very wonky"). A junction near may reach
    /// on through it (`reach`).
    pub fn runs_on(&self, n: usize) -> bool {
        let e = self.road_ends(n);
        e.len() == 2
            && self.segs[e[0].seg].way == self.segs[e[1].seg].way
            && dot(self.dir_from(e[0]), self.dir_from(e[1])) < -0.9
            && self.ends(n).iter().all(|x| !self.raised(x.seg))
    }

    /// Where a junction's mouth lies, `d` along the street leaving it by
    /// end e: on that piece, no more than 45% along it (the rest is for
    /// the junction at its other end); but where the piece only runs on
    /// into the next of the same street (it was drawn in two strokes, a
    /// crossing street has gone, or a railway crosses it there at grade),
    /// the junction reaches on into that one, so a short piece beside a narrow corner doesn't cut the
    /// corner short, leaving its kerb to double back across the
    /// junction. (The end of the piece it lies on, how far along that,
    /// the pieces passed, and their length.)
    fn reach(&self, e: End, d: f32) -> (End, f32, u8, f32) {
        let (mut e, mut d, mut before) = (e, d, 0.0);
        for k in 0..REACH {
            let l = length(&self.bez(e.seg));
            if d <= l * 0.45 {
                return (e, d, k, before);
            }
            let Some(next) = self.onward(self.other(e), e.seg) else {
                return (e, l * 0.45, k, before);
            };
            // Short of the node, clear of its own bend: on this piece.
            if d <= l - ONWARD_CLEAR {
                return (e, d, k, before);
            }
            before += l;
            d = (d - l).max(EPS);
            e = next;
        }
        let l = length(&self.bez(e.seg));
        (e, d.min(l * 0.45), REACH, before)
    }

    /// The junction reaching through node n (one only joining two pieces
    /// of a street), if one does: its node and the mouth that does.
    pub fn within(&self, n: usize) -> Option<(usize, Mouth)> {
        if !self.runs_on(n) {
            return None;
        }
        for start in self.road_ends(n) {
            // Back along the street from n to the first node that isn't
            // just a join: a junction that may reach this far.
            let mut e = start;
            for passed in 1..=REACH {
                let m = self.other(e);
                let arrive = End { seg: e.seg, at_a: !e.at_a };
                match self.onward(m, e.seg) {
                    Some(next) if passed < REACH => e = next,
                    _ => {
                        let j = self.junction_here(m, false);
                        if let Some(mo) = j.mouths.iter().find(|mo| mo.from == arrive)
                            && mo.pieces >= passed
                        {
                            return Some((m, *mo));
                        }
                        break;
                    }
                }
            }
        }
        None
    }

    /// How far the junction at a segment's end reaches along it (all of
    /// it, where it lies wholly within one), and the node whose height it
    /// is drawn level at: the end's own, or that of a junction reaching
    /// through it from further along the street.
    pub fn cover(&self, s: usize, at_a: bool) -> (f32, usize) {
        let n = if at_a { self.segs[s].a } else { self.segs[s].b };
        if self.segs[s].way == Way::Rail {
            return (0.0, n);
        }
        let here = End { seg: s, at_a };
        if let Some((m, mo)) = self.within(n) {
            return (if mo.end == here { mo.trim_here } else { f32::INFINITY }, m);
        }
        match self.junction_here(n, false).mouths.iter().find(|mo| mo.from == here) {
            Some(mo) if mo.end == here => (mo.trim_here, n),
            Some(_) => (f32::INFINITY, n),
            None => (0.0, n),
        }
    }

    /// Every road junction, and every segment's span between the junctions
    /// at its ends: (t at a, t at b).
    pub fn spans(&self) -> (Vec<Junction>, Vec<(f32, f32)>) {
        let js: Vec<Junction> = (0..self.nodes.len()).map(|n| self.junction(n, false)).collect();
        let mut sp = vec![(0.0, 1.0); self.segs.len()];
        for j in &js {
            for m in &j.mouths {
                if m.end.at_a {
                    sp[m.end.seg].0 = m.t;
                } else {
                    sp[m.end.seg].1 = m.t;
                }
                // Pieces it reaches through lie wholly within it: none of
                // them left (just their far end, for traffic to pass
                // through on its way).
                let mut e = m.from;
                for _ in 0..m.pieces {
                    let far = if e.at_a { 1.0 } else { 0.0 };
                    sp[e.seg] = (far, far);
                    match self.onward(self.other(e), e.seg) {
                        Some(next) => e = next,
                        None => break,
                    }
                }
            }
        }
        (js, sp)
    }

    /// The ways on from arriving along `from` at its node: other ways of
    /// the same mode, or back where there are none. Trains don't turn:
    /// at a switch they go on along the line either way, over a crossing
    /// straight (`track`).
    pub fn links_from(&self, from: End) -> Vec<Link> {
        let n = self.node_of(from);
        let rail = self.segs[from.seg].way == Way::Rail;
        let ends: Vec<End> = self.ends(n).into_iter().filter(|e| (self.segs[e.seg].way == Way::Rail) == rail).collect();
        let heading = mul(self.dir_from(from), -1.0);
        let mut v = Vec::new();
        for &to in &ends {
            if to == from {
                continue;
            }
            let out = self.dir_from(to);
            let d = dot(heading, out);
            // (At a switch or a crossing only straight on: see `track`.)
            if rail && d < if ends.len() > 2 { crate::track::SWITCH_DOT } else { crate::track::KINK_DOT } {
                continue;
            }
            let turn = if d > 0.5f32.sqrt() {
                Turn::Straight
            } else if cross(heading, out) > 0.0 {
                Turn::Right
            } else {
                Turn::Left
            };
            v.push(Link { node: n, from, to, turn });
        }
        if v.is_empty() {
            v.push(Link { node: n, from, to: from, turn: Turn::Back });
        }
        v
    }

    /// The height of a node's way: on the ground (or just clear of the
    /// water), plus its height above it.
    pub fn node_y(&self, map: &Map, n: usize) -> f32 {
        let node = &self.nodes[n];
        let base = match node.ground {
            Some(g) => g,
            None if wet(&map.ground, node.p) => WATER_LEVEL + CLEARANCE,
            None => map.height(node.p),
        };
        base + node.elev
    }

    /// A segment's profile: points every `PROFILE_STEP` with the way's
    /// height and bed.
    pub fn profile(&self, map: &Map, s: usize) -> Vec<Sample> {
        self.profile_pinned(map, s, true)
    }

    /// A segment's profile as its bed is laid in the ground the rules see
    /// (`Game::settle`): as `profile`, but where the grade lifts an end
    /// off its node, left lifted (as it always was: the plots beside
    /// steep streets lie as they did).
    pub fn profile_as_laid(&self, map: &Map, s: usize) -> Vec<Sample> {
        self.profile_pinned(map, s, false)
    }

    /// Where a profile's samples fall along segment s: every
    /// `PROFILE_STEP` or a little less, as (parameter, point, distance
    /// along).
    fn stations(&self, s: usize) -> Vec<(f32, P, f32)> {
        let b = self.bez(s);
        let l = length(&b);
        let n = ((l / PROFILE_STEP).ceil() as usize).max(1);
        let mut out = Vec::with_capacity(n + 1);
        let mut acc = 0.0;
        let mut prev = b[0];
        let mut walk = ParamWalk::new(&b);
        for k in 0..=n {
            let t = walk.at(l * k as f32 / n as f32);
            let p = eval(&b, t);
            acc += dist(prev, p);
            prev = p;
            out.push((t, p, acc));
        }
        out
    }

    /// Bridge geometry metrics for segment s: `(longest_span, max_clearance)`
    /// across all contiguous `Bed::Bridge` or `Bed::Deck` stretches, or `None`
    /// if the segment has no bridge or deck.
    pub fn bridge_metrics_of(pr: &[Sample]) -> Option<(f32, f32)> {
        let mut max_span = 0.0f32;
        let mut max_clear = 0.0f32;
        let mut i = 0;
        let n = pr.len();
        while i < n {
            if matches!(pr[i].bed, Bed::Bridge | Bed::Deck) {
                let start = i;
                let mut clear = 0.0f32;
                while i < n && matches!(pr[i].bed, Bed::Bridge | Bed::Deck) {
                    clear = clear.max((pr[i].y - pr[i].ground).max(0.0));
                    i += 1;
                }
                let s0 = if start > 0 { pr[start - 1].s } else { pr[start].s };
                let s1 = if i < n { pr[i].s } else { pr[i - 1].s };
                max_span = max_span.max((s1 - s0).max(0.0));
                max_clear = max_clear.max(clear);
            } else {
                i += 1;
            }
        }
        (max_span > 1e-3).then_some((max_span, max_clear))
    }

    /// Resolved concrete `BridgeKind` for segment s (taking into account its
    /// chosen `Seg::bridge`, built year, way kind, span length, and clearance
    /// height). Falls back cleanly for legacy/county bridges.
    pub fn resolved_bridge(&self, s: usize, pr: &[Sample]) -> BridgeKind {
        let g = self.segs[s];
        let (span, clear) = Self::bridge_metrics_of(pr).unwrap_or((4.0, 1.0));
        if g.bridge != BridgeKind::Auto {
            return g.bridge;
        }
        // County rail & roads coming into town over rivers, lakes and island sounds
        // get proper masonry arch and iron/steel truss spans scaled to the crossing.
        if g.county {
            return if span > 13.0 {
                if g.way == Way::Rail { BridgeKind::SteelTruss } else { BridgeKind::SteelArch }
            } else {
                BridgeKind::StoneArch
            };
        }
        g.bridge.resolve(span, clear, g.built, g.way).unwrap_or_else(|| {
            if span > 12.0 {
                BridgeKind::SteelTruss
            } else if g.built < 1895 {
                BridgeKind::TimberTrestle
            } else if g.built < 1930 {
                BridgeKind::SteelTruss
            } else {
                BridgeKind::ConcreteViaduct
            }
        })
    }

    /// How far a way on the ground (not raised) runs on a bridge: the
    /// stretches of its profile that are `Bed::Bridge` (water or steep valley).
    pub fn bridged(&self, map: &Map, s: usize) -> f32 {
        let pr = self.profile(map, s);
        pr.windows(2).filter(|w| w[0].bed == Bed::Bridge).map(|w| w[1].s - w[0].s).sum()
    }

    fn profile_pinned(&self, map: &Map, s: usize, pin: bool) -> Vec<Sample> {
        self.profile_judged(map, s, pin).0
    }

    /// The profile, and for a way laid to its grade (`Seg::graded`) that
    /// can't keep to it between its junctions, the grade it would climb
    /// there instead.
    fn profile_judged(&self, map: &Map, s: usize, pin: bool) -> (Vec<Sample>, Option<f32>) {
        let g = self.segs[s];
        let (ya, yb) = (self.node_y(map, g.a), self.node_y(map, g.b));
        let raised = self.raised(s);
        let st = self.stations(s);
        let n = st.len() - 1;
        let mut out: Vec<Sample> = Vec::with_capacity(n + 1);
        for (k, (t, p, acc)) in st.into_iter().enumerate() {
            let ground = map.height(p);
            let water = wet(&map.ground, p);
            let y = if raised {
                let f = k as f32 / n as f32;
                ya + (yb - ya) * f
            } else if water {
                WATER_LEVEL + CLEARANCE
            } else {
                ground
            };
            let y = if water { y.max(WATER_LEVEL + CLEARANCE) } else { y };
            out.push(Sample { t, p, s: acc, y, ground, bed: Bed::Ground });
        }
        out[0].y = ya;
        out[n].y = yb;
        let mut need = None;
        if !raised && g.graded {
            need = self.grade_bed(map, s, &mut out);
        } else if !raised {
            // Gentle grades: fill dips and ramp up to bridges (never cut).
            for _ in 0..2 {
                for k in 1..=n {
                    let ds = out[k].s - out[k - 1].s;
                    out[k].y = out[k].y.max(out[k - 1].y - MAX_GRADE * ds);
                }
                for k in (0..n).rev() {
                    let ds = out[k + 1].s - out[k].s;
                    out[k].y = out[k].y.max(out[k + 1].y - MAX_GRADE * ds);
                }
            }
            // As drawn, a street lies level with its junctions (drawn flat
            // at their node's height) out to where each ends, and comes
            // away from there. The grade can lift it off a junction
            // where the ground falls faster than it allows, and the
            // ground can drop away just past one: bring it to the
            // junction's height there, the difference taken up over the
            // stretch beyond (more steeply, cutting into the ground or
            // banked up on it if it must).
            if pin {
                let l = out[n].s.max(1e-4);
                let [(ta, na), (tb, nb)] = self.held_ends(s, &out, false);
                let (ya, yb) = (self.node_y(map, na), self.node_y(map, nb));
                let y_at = |out: &[Sample], d: f32| -> f32 {
                    let k = out.partition_point(|q| q.s < d).clamp(1, n);
                    let (a, b) = (out[k - 1], out[k]);
                    let f = if b.s > a.s { ((d - a.s) / (b.s - a.s)).clamp(0.0, 1.0) } else { 0.0 };
                    a.y + (b.y - a.y) * f
                };
                if ta + tb >= l {
                    for q in out.iter_mut() {
                        q.y = ya + (yb - ya) * q.s / l;
                    }
                } else {
                    for (at_a, node_y, tr) in [(true, ya, ta), (false, yb, tb)] {
                        let edge = if at_a { tr } else { l - tr };
                        let lift = y_at(&out, edge) - node_y;
                        let room = (l - ta - tb).max(1e-4);
                        let reach = (lift.abs() / (0.5 * MAX_GRADE)).clamp(1e-4, room);
                        for q in out.iter_mut() {
                            let from_end = if at_a { q.s } else { l - q.s };
                            if from_end <= tr {
                                q.y = node_y;
                            } else {
                                q.y -= lift * (1.0 - (from_end - tr) / reach).max(0.0);
                            }
                            if wet(&map.ground, q.p) {
                                q.y = q.y.max(WATER_LEVEL + CLEARANCE);
                            }
                        }
                    }
                }
            }
        }
        for smp in out.iter_mut() {
            smp.bed = if wet(&map.ground, smp.p) {
                Bed::Bridge
            } else if smp.y - smp.ground > 0.35 && raised {
                Bed::Deck
            } else {
                Bed::Ground
            };
        }
        // Give wider water crossings (rivers, lakes, island straits) clean arch/truss
        // clearance above the water surface rather than hugging the waterline at 0.22u.
        if !raised {
            let m = out.len();
            let mut i = 0;
            while i < m {
                if out[i].bed == Bed::Bridge {
                    let b0 = i;
                    while i < m && out[i].bed == Bed::Bridge {
                        i += 1;
                    }
                    let b1 = i;
                    let span = out[b1.min(m - 1)].s - out[b0.saturating_sub(1)].s;
                    let extra = ((span - 3.5) * 0.025).clamp(0.0, 0.42);
                    if extra > 0.02 && b0 > 0 && b1 < m {
                        let lift_y = WATER_LEVEL + CLEARANCE + extra;
                        for smp in &mut out[b0..b1] {
                            smp.y = smp.y.max(lift_y);
                        }
                        // Ease smoothly down onto the dry banks respecting grade.
                        let gr = if g.graded { g.way.grade().max(0.06) } else { MAX_GRADE };
                        for k in (0..b0).rev() {
                            let ds = out[k + 1].s - out[k].s;
                            let want = out[k + 1].y - gr * ds;
                            if want > out[k].y {
                                out[k].y = want;
                            } else {
                                break;
                            }
                        }
                        for k in b1..m {
                            let ds = out[k].s - out[k - 1].s;
                            let want = out[k - 1].y - gr * ds;
                            if want > out[k].y {
                                out[k].y = want;
                            } else {
                                break;
                            }
                        }
                    }
                } else {
                    i += 1;
                }
            }
        }
        if !raised && g.graded && need.is_none() {
            let m = out.len();
            let l = out[m - 1].s.max(1e-4);
            let (y_start, y_end) = (out[0].y, out[m - 1].y);
            let chord_y = move |s_pos: f32| y_start + (y_end - y_start) * (s_pos / l);
            let floor = WATER_LEVEL + CLEARANCE;
            // Valley bridges: scan contiguous crossings where either the chord
            // stands well above dry valley ground (`> VALLEY_BRIDGE_DROP`) OR
            // the way crosses water (`Bed::Bridge`). Treating dry canyon walls
            // and any river at the canyon floor as one unified crossing keeps
            // high gorge bridges smooth from rim to rim instead of plunging
            // down to water level in the middle.
            let mut i = 1;
            while i + 1 < m {
                let over_gap = (chord_y(out[i].s) - out[i].ground) > VALLEY_BRIDGE_DROP || out[i].bed == Bed::Bridge;
                if over_gap {
                    let start = i;
                    let mut peak_chord = 0.0f32;
                    let mut peak_bed = 0.0f32;
                    let mut has_dry_gap = false;
                    let mut has_water = false;
                    while i + 1 < m && ((chord_y(out[i].s) - out[i].ground) > VALLEY_BRIDGE_DROP || out[i].bed == Bed::Bridge) {
                        let c_drop = chord_y(out[i].s) - out[i].ground;
                        peak_chord = peak_chord.max(c_drop);
                        peak_bed = peak_bed.max(out[i].y - out[i].ground);
                        if out[i].bed == Bed::Bridge {
                            has_water = true;
                        } else {
                            has_dry_gap = true;
                        }
                        i += 1;
                    }
                    let chosen_dip = g.bridge != BridgeKind::Auto && peak_chord > 0.65;
                    let high_valley = peak_bed > MAX_BANK || peak_chord > MAX_BANK + 0.15 || chosen_dip;
                    if high_valley || (has_dry_gap && has_water && peak_chord > 0.65) {
                        let y0 = out[start - 1].y.max(chord_y(out[start - 1].s));
                        let y1 = out[i].y.max(chord_y(out[i].s));
                        let s0 = out[start - 1].s;
                        let span = (out[i].s - s0).max(1e-4);
                        for smp in &mut out[start..i] {
                            let f = ((smp.s - s0) / span).clamp(0.0, 1.0);
                            smp.y = (y0 + (y1 - y0) * f).max(if wet(&map.ground, smp.p) { floor } else { f32::NEG_INFINITY });
                            smp.bed = Bed::Bridge;
                        }
                        // Un-carve dry rim approaches that `grade_bed` had pulled down toward the canyon floor.
                        let gr = g.way.grade();
                        for k in (0..start).rev() {
                            if out[k].bed != Bed::Ground {
                                break;
                            }
                            let ds = out[k + 1].s - out[k].s;
                            let target = out[k].ground.min(out[k + 1].y + gr * ds).max(out[k + 1].y - gr * ds);
                            if target > out[k].y {
                                out[k].y = target;
                            }
                        }
                        for k in i..m {
                            if out[k].bed != Bed::Ground {
                                break;
                            }
                            let ds = out[k].s - out[k - 1].s;
                            let target = out[k].ground.min(out[k - 1].y + gr * ds).max(out[k - 1].y - gr * ds);
                            if target > out[k].y {
                                out[k].y = target;
                            }
                        }
                    }
                } else {
                    i += 1;
                }
            }
            // Tunnels: when enabled on this segment, bore cleanly along the
            // chord through dry ridges whose rock cover exceeds `TUNNEL_COVER`
            // (and peak depth > 0.65, length >= 0.75).
            if g.tunnel {
                let mut i = 1;
                while i + 1 < m {
                    let cover = out[i].ground - chord_y(out[i].s);
                    if out[i].bed == Bed::Ground && cover > TUNNEL_COVER {
                        let start = i;
                        let mut peak = 0.0f32;
                        while i + 1 < m && out[i].bed == Bed::Ground && (out[i].ground - chord_y(out[i].s)) > TUNNEL_COVER {
                            peak = peak.max(out[i].ground - chord_y(out[i].s));
                            i += 1;
                        }
                        let run_len = out[i.saturating_sub(1)].s - out[start].s;
                        if peak > 0.65 && run_len >= 0.75 {
                            let y0 = out[start - 1].y.min(chord_y(out[start - 1].s));
                            let y1 = out[i].y.min(chord_y(out[i].s));
                            let s0 = out[start - 1].s;
                            let span = (out[i].s - s0).max(1e-4);
                            for smp in &mut out[start..i] {
                                let f = ((smp.s - s0) / span).clamp(0.0, 1.0);
                                smp.y = y0 + (y1 - y0) * f;
                                smp.bed = Bed::Tunnel;
                            }
                            // Ease any approach ramp right outside the portals smoothly back to ground.
                            let gr = g.way.grade();
                            for k in (0..start).rev() {
                                let ds = out[k + 1].s - out[k].s;
                                if out[k].bed == Bed::Ground {
                                    out[k].y = out[k].y.min(out[k + 1].y + gr * ds).max(out[k + 1].y - gr * ds);
                                }
                            }
                            for k in i..m {
                                let ds = out[k].s - out[k - 1].s;
                                if out[k].bed == Bed::Ground {
                                    out[k].y = out[k].y.min(out[k - 1].y + gr * ds).max(out[k - 1].y - gr * ds);
                                }
                            }
                        }
                    } else {
                        i += 1;
                    }
                }
            }
        }
        (out, need)
    }

    /// How far along segment s each of its junctions holds it (out to the
    /// first of its samples past the junction's edge, so the way meets it
    /// exactly there), and the junction's node: this end's own, or one
    /// further along the street that reaches through it. It's held on the
    /// junction's plane (`Net::plane`): level, but for a graded way's
    /// junction tilting with the land. For the a end, then the b end. A
    /// graded railway is held across its own level crossings too if
    /// `crossings`.
    fn held_ends(&self, s: usize, out: &[Sample], crossings: bool) -> [(f32, usize); 2] {
        let g = self.segs[s];
        let l = out[out.len() - 1].s.max(1e-4);
        let road = g.way != Way::Rail;
        let cover = |at_a: bool| -> (f32, usize) {
            if !road {
                // A railway crossing a street within a junction (see
                // `runs_on`) is level with it, right across it (as far
                // out as it reaches, and its sidewalks).
                let node = if at_a { g.a } else { g.b };
                return match self.within(node) {
                    Some((m, _)) => (self.junction_here(m, false).mouths.iter().map(|mo| mo.trim).fold(0.0, f32::max) + 0.3, m),
                    // A graded railway lies on the deck of a crossing of
                    // its own right across it, where its grade allows (see
                    // `grade_bed`).
                    None if g.graded && crossings => (self.crossing_reach(End { seg: s, at_a }), node),
                    None => (0.0, node),
                };
            }
            let (tr, node) = self.cover(s, at_a);
            (tr.max(0.0), node)
        };
        let past = |tr: f32, at_a: bool| -> f32 {
            if tr <= 0.0 {
                return 0.0;
            }
            out.iter().map(|q| if at_a { q.s } else { l - q.s }).filter(|&d| d >= tr - 1e-4).fold(l, f32::min)
        };
        let ((tra, na), (trb, nb)) = (cover(true), cover(false));
        [(past(tra, true), na), (past(trb, false), nb)]
    }

    /// How far along a railway from its end at a level crossing the
    /// crossing's deck reaches (the roads' width and sidewalks across it,
    /// and the railway's bed, at the angle they cross), 0 if there's none.
    fn crossing_reach(&self, rail: End) -> f32 {
        let node = self.node_of(rail);
        let along = norm(self.dir_from(rail));
        self.ends(node)
            .into_iter()
            .filter(|e| self.segs[e.seg].way.is_road() && !self.raised(e.seg))
            .map(|e| {
                let w = self.segs[e.seg].way;
                let sin = cross(along, norm(self.dir_from(e))).abs().max(0.2);
                (w.half() + w.sidewalk() + Way::Rail.half()) / sin + 0.05
            })
            .fold(0.0, f32::max)
    }

    /// Lay a graded way's bed (`Seg::graded`) through the ground: level
    /// with its junctions, and between them as near the ground as its
    /// grade allows, cutting through the rises as much as it banks up
    /// over the dips (halfway between the lowest line over the ground the
    /// grade allows and the highest under it), and clear of the water.
    /// `out` comes with the ground's heights (a bridge's over the water);
    /// returns the grade it would climb between its junctions where that's
    /// steeper than its kind may (it's laid straight between them then).
    fn grade_bed(&self, map: &Map, s: usize, out: &mut [Sample]) -> Option<f32> {
        let n = out.len() - 1;
        let l = out[n].s.max(1e-4);
        let gr = self.segs[s].way.grade();
        // Its junctions' planes, how far it lies on each, and its height
        // where it leaves each.
        let ends = |held: [(f32, usize); 2]| {
            let [(ta, na), (tb, nb)] = held;
            let (pa, pb) = (self.plane(map, na), self.plane(map, nb));
            let at = |d: f32| out[out.partition_point(|q| q.s < d - 1e-4).min(n)].p;
            (ta, tb, pa, pb, pa.y(at(ta)), pb.y(at(l - tb)))
        };
        // (The climb it needs between its junctions.)
        let climb = |(ta, tb, _, _, ya, yb): (f32, f32, Plane, Plane, f32, f32)| {
            let room = l - ta - tb;
            let (from, over) = if room > 0.05 { (ta, room) } else { (0.0, l) };
            ((yb - ya).abs() / over, from, over)
        };
        let mut held = ends(self.held_ends(s, out, true));
        // A railway that can't lie on its level crossings' decks and keep
        // to its grade runs across them on its grade.
        if self.segs[s].way == Way::Rail && climb(held).0 > gr * 1.0005 {
            held = ends(self.held_ends(s, out, false));
        }
        let (ta, tb, pa, pb, ya, yb) = held;
        let (need, from, over) = climb(held);
        // On each junction's plane across it.
        let on_planes = |out: &mut [Sample]| {
            for q in out.iter_mut() {
                if q.s <= ta + 1e-4 {
                    q.y = pa.y(q.p);
                } else if q.s >= l - tb - 1e-4 {
                    q.y = pb.y(q.p);
                }
            }
        };
        if need > gr * 1.0005 {
            for q in out.iter_mut() {
                q.y = ya + (yb - ya) * ((q.s - from) / over).clamp(0.0, 1.0);
            }
            if over < l {
                on_planes(out);
            }
            return Some(need);
        }
        let floor = WATER_LEVEL + CLEARANCE;
        let mut fill: Vec<f32> = out.iter().map(|q| q.y).collect();
        let mut cut = fill.clone();
        let mut clear: Vec<f32> = out.iter().map(|q| if wet(&map.ground, q.p) { floor } else { f32::NEG_INFINITY }).collect();
        for k in 1..=n {
            let d = gr * (out[k].s - out[k - 1].s);
            fill[k] = fill[k].max(fill[k - 1] - d);
            cut[k] = cut[k].min(cut[k - 1] + d);
            clear[k] = clear[k].max(clear[k - 1] - d);
        }
        for k in (0..n).rev() {
            let d = gr * (out[k + 1].s - out[k].s);
            fill[k] = fill[k].max(fill[k + 1] - d);
            cut[k] = cut[k].min(cut[k + 1] + d);
            clear[k] = clear[k].max(clear[k + 1] - d);
        }
        for (k, q) in out.iter_mut().enumerate() {
            let (da, db) = ((q.s - ta).max(0.0), (l - tb - q.s).max(0.0));
            let (lo, hi) = ((ya - gr * da).max(yb - gr * db), (ya + gr * da).min(yb + gr * db));
            q.y = (0.5 * (fill[k] + cut[k])).max(clear[k]).max(lo).min(hi);
            if clear[k] == floor {
                q.y = q.y.max(floor);
            }
        }
        on_planes(out);
        None
    }

    /// How the nodes of the new segments `segs` lie, before their beds
    /// are laid in the ground: a new node's height, the ground's there
    /// (`Node::ground`; one already laid keeps its own), and for each of
    /// them, new or gaining a way, where the land falls (`Node::tilt`): a
    /// plane fitted to the dry ground `TILT_REACH` round it as it lies
    /// (not under the ways of `laid`, the ways already there, nor where
    /// their banks ease it back to its own slope beside them, unless that
    /// leaves too little of it), and above all to how each way already
    /// there climbs from it, so they climb on through it as they did.
    pub fn lay_nodes(&mut self, map: &Map, segs: &[usize], laid: &Net) {
        const N: usize = 16;
        // How far along a way already there its climb from the node is
        // read, and how much that counts beside a point of the land (four
        // times all of them, `TILT_REACH` out, along it).
        const ALONG: f32 = 1.5;
        const WAYS: f64 = 4.0 * (N as f64 / 2.0) * (TILT_REACH as f64 * TILT_REACH as f64);
        let mut at: Vec<usize> = segs.iter().flat_map(|&s| [self.segs[s].a, self.segs[s].b]).collect();
        at.sort_unstable();
        at.dedup();
        for n in at {
            let p = self.nodes[n].p;
            if wet(&map.ground, p) {
                continue;
            }
            let new = n >= laid.nodes.len() || laid.nodes[n].p != p;
            if new {
                self.nodes[n].ground = Some(map.height(p));
            }
            let y = self.node_y(map, n);
            // The ways already there: each one's direction from it and its
            // climb that way.
            let height_at = |s: usize, d: f32| -> f32 {
                let pr = laid.profile(map, s);
                let k = pr.partition_point(|q| q.s < d).clamp(1, pr.len() - 1);
                let (a, b) = (pr[k - 1], pr[k]);
                a.y + (b.y - a.y) * ((d - a.s) / (b.s - a.s).max(1e-4)).clamp(0.0, 1.0)
            };
            let mut ways: Vec<(P, f32)> = Vec::new();
            if !new {
                for e in laid.ends(n) {
                    let l = length(&laid.bez(e.seg));
                    let d = ALONG.min(l);
                    let yd = height_at(e.seg, if e.at_a { d } else { l - d });
                    ways.push((norm(laid.dir_from(e)), (yd - y) / d.max(1e-3)));
                }
            } else if let Some((s, t, _, dd)) = laid.nearest_on(p, 0.05, |_| true)
                && dd < 0.05
                && !laid.raised(s)
            {
                let b = laid.bez(s);
                let l = length(&b);
                let at = l * t;
                let (lo, hi) = ((at - ALONG).max(0.0), (at + ALONG).min(l));
                if hi - lo > 0.1 {
                    ways.push((norm(tangent(&b, t)), (height_at(s, hi) - height_at(s, lo)) / (hi - lo)));
                }
            }
            let ring: Vec<P> = (0..N).map(|k| {
                let a = k as f32 * std::f32::consts::TAU / N as f32;
                add(p, mul([a.cos(), a.sin()], TILT_REACH))
            }).collect();
            let banked = |q: P| {
                laid.nearest_on(q, 3.0, |_| true).is_some_and(|(s, _, _, d)| {
                    d < laid.segs[s].way.half() + crate::game::VERGE + crate::game::BANK
                })
            };
            let mut pts: Vec<P> = ring.iter().copied().filter(|&q| !wet(&map.ground, q) && !banked(q)).collect();
            if pts.len() < 6 {
                pts = ring.into_iter().filter(|&q| !wet(&map.ground, q)).collect();
            }
            if pts.len() < 3 && ways.is_empty() {
                continue;
            }
            // Least squares: h = h0 + tx (x - px) + tz (z - pz) over the
            // land, and tx dx + tz dz = climb along each way.
            let (mut a, mut b) = ([[0.0f64; 3]; 3], [0.0f64; 3]);
            let mut row = |r: [f64; 3], h: f64, w: f64| {
                for i in 0..3 {
                    for j in 0..3 {
                        a[i][j] += w * r[i] * r[j];
                    }
                    b[i] += w * r[i] * h;
                }
            };
            for q in &pts {
                row([1.0, (q[0] - p[0]) as f64, (q[1] - p[1]) as f64], map.height(*q) as f64, 1.0);
            }
            for &(d, climb) in &ways {
                row([0.0, d[0] as f64, d[1] as f64], climb as f64, WAYS);
            }
            if pts.is_empty() {
                // (Its height, from the ways alone.)
                row([1.0, 0.0, 0.0], y as f64, 1.0);
            }
            if let Some(x) = solve3(a, b) {
                self.nodes[n].tilt = [x[1] as f32, x[2] as f32];
            }
        }
    }

    /// The tilt of the junction at node n (rise per unit east and south):
    /// the land's there (`Node::tilt`), but no steeper along any way
    /// meeting there than that way may climb (`Way::grade`): as near the
    /// land's as that allows, along the ways above all (so each climbs on
    /// through it as it would, and it gives way across them). Where a road
    /// crosses the railway, only along the line (the railway's bed and
    /// the crossing's deck lie level across it). Level where a way laid
    /// before grades meets, or a raised one, or none.
    pub fn tilt(&self, n: usize) -> P {
        let node = self.nodes[n];
        if node.elev != 0.0 || node.tilt == [0.0, 0.0] {
            return [0.0, 0.0];
        }
        let ends = self.ends(n);
        if ends.is_empty() || ends.iter().any(|e| !self.segs[e.seg].graded || self.raised(e.seg)) {
            return [0.0, 0.0];
        }
        let dirs: Vec<(P, f32)> = ends.iter().map(|&e| (norm(self.dir_from(e)), self.segs[e.seg].way.grade())).collect();
        let mut t0 = node.tilt;
        let line = ends.iter().find(|e| self.segs[e.seg].way == Way::Rail).map(|&e| norm(self.dir_from(e)));
        if let Some(a) = line.filter(|_| ends.iter().any(|e| self.segs[e.seg].way.is_road())) {
            let along = dot(t0, a).clamp(-Way::Rail.grade(), Way::Rail.grade());
            t0 = mul(a, along);
            let fits = dirs.iter().all(|&(d, gr)| dot(t0, d).abs() <= gr + 1e-5);
            return if fits { t0 } else { [0.0, 0.0] };
        }
        let fits = |t: P| dirs.iter().all(|&(d, gr)| dot(t, d).abs() <= gr + 1e-5);
        if fits(t0) {
            return t0;
        }
        // The nearest that fits, measured along each way (and a little
        // across them all): of where it meets each limit, and where it
        // meets two, and level.
        let mut m = [0.05f32, 0.0, 0.05];
        for &(d, _) in &dirs {
            m = [m[0] + d[0] * d[0], m[1] + d[0] * d[1], m[2] + d[1] * d[1]];
        }
        let det = m[0] * m[2] - m[1] * m[1];
        let inv = [m[2] / det, -m[1] / det, m[0] / det];
        let by_inv = |a: P| [inv[0] * a[0] + inv[1] * a[1], inv[1] * a[0] + inv[2] * a[1]];
        let cost = |t: P| {
            let u = sub(t, t0);
            m[0] * u[0] * u[0] + 2.0 * m[1] * u[0] * u[1] + m[2] * u[1] * u[1]
        };
        let lines: Vec<(P, f32)> = dirs.iter().flat_map(|&(d, gr)| [(d, gr), (d, -gr)]).collect();
        let mut best = ([0.0, 0.0], cost([0.0, 0.0]));
        let mut consider = |t: P| {
            if fits(t) && cost(t) < best.1 {
                best = (t, cost(t));
            }
        };
        for &(a, c) in &lines {
            let ma = by_inv(a);
            consider(sub(t0, mul(ma, (dot(a, t0) - c) / dot(a, ma))));
        }
        for (i, &(a, c)) in lines.iter().enumerate() {
            for &(b, e) in &lines[i + 1..] {
                let det = a[0] * b[1] - a[1] * b[0];
                if det.abs() > 1e-4 {
                    consider([(c * b[1] - e * a[1]) / det, (a[0] * e - b[0] * c) / det]);
                }
            }
        }
        best.0
    }

    /// The plane the junction at node n lies on.
    pub fn plane(&self, map: &Map, n: usize) -> Plane {
        Plane { p: self.nodes[n].p, y: self.node_y(map, n), tilt: self.tilt(n) }
    }

    /// Why segment s, laid to its grade, can't be built as it lies: it
    /// would climb between its junctions more steeply than its kind may
    /// (`Way::grade`), or cut deeper into the ground or bank up higher on
    /// it than any way may (`MAX_CUT`, `MAX_BANK`). None if it can, or
    /// isn't graded, or is raised (`Game::plan_way` judges ramps).
    pub fn too_steep(&self, map: &Map, s: usize) -> Option<Steep> {
        let g = self.segs[s];
        if !g.graded || self.raised(s) {
            return None;
        }
        let (pr, need) = self.profile_judged(map, s, true);
        let gr = g.way.grade();
        if let Some(need) = need {
            let at: Vec<P> = pr.windows(2).filter(|w| (w[1].y - w[0].y).abs() > gr * (w[1].s - w[0].s) + 1e-4).flat_map(|w| [w[0].p, w[1].p]).collect();
            let name = g.way.name().to_lowercase();
            let a = if name.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
            // (A tenth of a point where it's only just over.)
            let pc = if (need * 100.0).round() <= (gr * 100.0).round() { format!("{:.1}", (need * 1000.0).ceil() / 10.0) } else { format!("{:.0}", need * 100.0) };
            return Some(Steep { why: format!("Too steep: {pc}% here; {a} {name} can climb {:.0}%", gr * 100.0), at });
        }
        let dry: Vec<&Sample> = pr.iter().filter(|q| q.bed == Bed::Ground && !wet(&map.ground, q.p)).collect();
        let cut = dry.iter().map(|q| q.ground - q.y).fold(0.0, f32::max);
        let bank = dry.iter().map(|q| q.y - q.ground).fold(0.0, f32::max);
        if cut > MAX_CUT {
            let at = dry.iter().filter(|q| q.ground - q.y > MAX_CUT).map(|q| q.p).collect();
            let ty = g.way.tunnel_year();
            let hint = if g.built < ty {
                let kind = if g.way == Way::Rail { "rail" } else { "road" };
                format!(" ({kind} tunnels arrive in {ty})")
            } else {
                String::new()
            };
            return Some(Steep { why: format!("The ground rises too far here: it would need a cutting {cut:.1} units deep ({MAX_CUT:.0} at most){hint}"), at });
        }
        if bank > MAX_BANK {
            let at = dry.iter().filter(|q| q.y - q.ground > MAX_BANK).map(|q| q.p).collect();
            return Some(Steep { why: format!("The ground falls away too far here: it would need an embankment {bank:.1} units high ({MAX_BANK:.0} at most)"), at });
        }
        None
    }

    /// The earth a graded way's bed moves (cubic units): its cuttings and
    /// embankments across its width, with their sloping sides. None moved
    /// for ways laid before grades (they were paid for as they were).
    pub fn earthwork(&self, map: &Map, s: usize) -> f32 {
        let g = self.segs[s];
        if !g.graded || self.raised(s) {
            return 0.0;
        }
        let w = 2.0 * g.way.half();
        let pr = self.profile(map, s);
        pr.windows(2)
            .filter(|p| p.iter().all(|q| q.bed == Bed::Ground && !wet(&map.ground, q.p)))
            .map(|p| {
                let d = 0.5 * ((p[0].y - p[0].ground).abs() + (p[1].y - p[1].ground).abs());
                (p[1].s - p[0].s) * (d * w + d * d)
            })
            .sum()
    }

    /// The way's height at parameter t of segment s.
    pub fn height_at(&self, map: &Map, s: usize, t: f32) -> f32 {
        let pr = self.profile(map, s);
        let k = pr.partition_point(|q| q.t < t);
        if k == 0 {
            return pr[0].y;
        }
        if k >= pr.len() {
            return pr[pr.len() - 1].y;
        }
        let (a, b) = (pr[k - 1], pr[k]);
        let f = if b.t > a.t { (t - a.t) / (b.t - a.t) } else { 0.0 };
        a.y + (b.y - a.y) * f
    }
}

/// The corner between two ways leaving p in directions d1 then d2
/// (anticlockwise), h1 and h2 wide each side: where d1's left edge meets
/// d2's right edge, as distances along each. None if they run parallel.
pub fn gap_corner(p: P, d1: P, h1: f32, d2: P, h2: f32) -> Option<(f32, f32)> {
    let a = add(p, mul(left(d1), h1));
    let b = add(p, mul(right(d2), h2));
    let c = cross(d1, d2);
    if c.abs() < 0.03 {
        return None;
    }
    let ba = sub(b, a);
    Some((cross(ba, d2) / c, cross(ba, d1) / c))
}

/// Whether a piece runs straight (its handles on the line between its ends).
pub fn is_straight(b: &Bez) -> bool {
    let d = norm(sub(b[3], b[0]));
    [b[1], b[2]].iter().all(|c| cross(sub(*c, b[0]), d).abs() < 1e-3)
}

/// Where segments ab and cd cross: how far along each (0 to 1).
fn seg_cross(a: P, b: P, c: P, d: P) -> Option<(f32, f32)> {
    let (r, s) = (sub(b, a), sub(d, c));
    let den = cross(r, s);
    if den.abs() < 1e-9 {
        return None;
    }
    let ca = sub(c, a);
    let (f, g) = (cross(ca, s) / den, cross(ca, r) / den);
    ((0.0..=1.0).contains(&f) && (0.0..=1.0).contains(&g)).then_some((f, g))
}

pub fn corner_point(p: P, d1: P, h1: f32, d2: P, h2: f32) -> Option<P> {
    gap_corner(p, d1, h1, d2, h2).map(|(s, _)| add(add(p, mul(left(d1), h1)), mul(d1, s)))
}

impl Junction {
    /// The kerb line from way k's left edge round to the next way's right
    /// edge, `inset` in from their outer edges: a rounded corner, or
    /// straight across where the edges don't meet. `n` points.
    pub fn corner(&self, k: usize, inset: f32, n: usize) -> Vec<P> {
        let m = &self.mouths[k];
        let q = &self.mouths[(k + 1) % self.mouths.len()];
        let (h1, h2) = (m.half() - inset, q.half() - inset);
        let a = m.edge(h1, true);
        let b = q.edge(h2, false);
        // Aimed along each way as it runs at its mouth (where the streets
        // curve, not as they left the node): for straight ones the same.
        let c = cross(m.along, q.along);
        let x = (c.abs() >= 0.03).then(|| add(a, mul(m.along, cross(sub(b, a), q.along) / c))).filter(|x| dist(*x, self.p) < 3.0 * h1.max(h2) + m.trim.max(q.trim));
        (0..n)
            .map(|i| {
                let t = i as f32 / (n - 1) as f32;
                match x {
                    Some(x) => lerp(lerp(a, x, t), lerp(x, b, t), t),
                    None => lerp(a, b, t),
                }
            })
            .collect()
    }

    /// The junction's outline `inset` in from the ways' edges,
    /// anticlockwise.
    pub fn outline(&self, inset: f32, n: usize) -> Vec<P> {
        let mut v = Vec::new();
        if self.mouths.len() < 2 {
            return v;
        }
        for k in 0..self.mouths.len() {
            let m = &self.mouths[k];
            v.push(m.edge(m.half() - inset, false));
            v.extend(self.corner(k, inset, n));
        }
        v
    }
}

/// The point on segment ab nearest p, and how far along it is.
pub fn closest_on(a: P, b: P, p: P) -> (P, f32) {
    let ab = sub(b, a);
    let l2 = dot(ab, ab);
    let f = if l2 < 1e-12 { 0.0 } else { (dot(sub(p, a), ab) / l2).clamp(0.0, 1.0) };
    (lerp(a, b, f), f)
}

/// The box round a curve's control points (the curve lies inside it).
pub fn bbox(b: &Bez) -> (P, P) {
    let mut lo = b[0];
    let mut hi = b[0];
    for q in b {
        lo = [lo[0].min(q[0]), lo[1].min(q[1])];
        hi = [hi[0].max(q[0]), hi[1].max(q[1])];
    }
    (lo, hi)
}

fn near_box(b: &Bez, p: P, r: f32) -> bool {
    let (lo, hi) = bbox(b);
    p[0] >= lo[0] - r && p[0] <= hi[0] + r && p[1] >= lo[1] - r && p[1] <= hi[1] + r
}

/// Where two curves cross: (t on the first, t on the second).
pub fn crossings(b1: &Bez, b2: &Bez) -> Vec<(f32, f32)> {
    let (l1, h1) = bbox(b1);
    let (l2, h2) = bbox(b2);
    if l1[0] > h2[0] || l2[0] > h1[0] || l1[1] > h2[1] || l2[1] > h1[1] {
        return Vec::new();
    }
    crossings_sampled(&samples(b1), b2)
}

/// `crossings` with b1 already sampled (and its box already found to
/// meet b2's). A piece of b1 that stays clear of b2's box (by a margin far
/// beyond rounding) can't cross it, and is passed over.
fn crossings_sampled(s1: &[(f32, P)], b2: &Bez) -> Vec<(f32, f32)> {
    const CLEAR: f32 = 0.01;
    let (l2, h2) = bbox(b2);
    let s2 = samples(b2);
    let mut out = Vec::new();
    for w1 in s1.windows(2) {
        let (a, b) = (w1[0].1, w1[1].1);
        if a[0].max(b[0]) < l2[0] - CLEAR || a[0].min(b[0]) > h2[0] + CLEAR || a[1].max(b[1]) < l2[1] - CLEAR || a[1].min(b[1]) > h2[1] + CLEAR {
            continue;
        }
        for w2 in s2.windows(2) {
            let (c, d) = (w2[0].1, w2[1].1);
            let r = sub(b, a);
            let s = sub(d, c);
            let den = cross(r, s);
            if den.abs() < 1e-9 {
                continue;
            }
            let ca = sub(c, a);
            let t = cross(ca, s) / den;
            let u = cross(ca, r) / den;
            if (0.0..1.0).contains(&t) && (0.0..1.0).contains(&u) {
                out.push((w1[0].0 + (w1[1].0 - w1[0].0) * t, w2[0].0 + (w2[1].0 - w2[0].0) * u));
            }
        }
    }
    out
}

/// The tightest radius along a curve.
pub fn min_radius(b: &Bez) -> f32 {
    let d1 = |t: f32| {
        let u = 1.0 - t;
        add(add(mul(sub(b[1], b[0]), 3.0 * u * u), mul(sub(b[2], b[1]), 6.0 * u * t)), mul(sub(b[3], b[2]), 3.0 * t * t))
    };
    let d2 = |t: f32| add(mul(add(sub(b[2], mul(b[1], 2.0)), b[0]), 6.0 * (1.0 - t)), mul(add(sub(b[3], mul(b[2], 2.0)), b[1]), 6.0 * t));
    let mut r = f32::MAX;
    for k in 0..=40 {
        let t = k as f32 / 40.0;
        let (v, a) = (d1(t), d2(t));
        let sp = len(v);
        if sp < 1e-4 {
            continue;
        }
        let kappa = cross(v, a).abs() / (sp * sp * sp);
        if kappa > 1e-6 {
            r = r.min(1.0 / kappa);
        }
    }
    r
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn flat_map() -> Map {
        let mut m = Map::new(1);
        m.water = Default::default();
        m.ground = crate::ground::Ground::flat(m.size());
        m.ground.height.v.iter_mut().for_each(|h| *h = crate::water::SHORE);
        m
    }

    #[test]
    fn crossing_roads_meet_and_a_deck_passes_over() {
        let mut n = Net::default();
        n.add_way(straight([10.0, 20.0], [30.0, 20.0]), Way::Street, (0.0, 0.0), 1885);
        n.add_way(straight([20.0, 10.0], [20.0, 30.0]), Way::Street, (0.0, 0.0), 1885);
        assert_eq!(n.segs.len(), 4);
        let x = n.nearest_node([20.0, 20.0], 0.01, |_| true).unwrap();
        assert_eq!(n.ends(x).len(), 4);
        // A raised road over the same junction doesn't meet it.
        n.add_way(straight([12.0, 12.0], [28.0, 28.0]), Way::Avenue, (DECK_HEIGHT, DECK_HEIGHT), 1920);
        assert_eq!(n.segs.len(), 5);
        assert_eq!(n.ends(x).len(), 4);
        let j = n.junction(x, false);
        assert_eq!(j.mouths.len(), 4);
        assert!(j.mouths.iter().all(|m| m.trim > 0.4 && m.trim < 1.0), "{:?}", j.mouths.iter().map(|m| m.trim).collect::<Vec<_>>());
    }

    #[test]
    fn a_narrow_corner_reaches_through_a_level_crossing_beside_it() {
        // Kyle: a narrow junction with a level crossing just beside it
        // "should be possible but it looks very wonky": the corner couldn't
        // reach past the crossing, so its kerb doubled back over the
        // junction. A railway crossing both streets 1.6-1.8 from the node.
        let a = 29f32.to_radians();
        let dir = [a.cos(), a.sin()];
        let j = [20.0, 20.0];
        let c = add(j, mul(dir, 1.55));
        let across = [-dir[1], dir[0]];
        let mut n = Net::default();
        n.add_way(straight([10.0, 20.0], [30.0, 20.0]), Way::Street, (0.0, 0.0), 1885);
        n.add_way(straight(j, add(j, mul(dir, 8.0))), Way::Street, (0.0, 0.0), 1885);
        n.add_way(straight(add(c, mul(across, 6.0)), add(c, mul(across, -6.0))), Way::Rail, (0.0, 0.0), 1885);
        let x = n.nearest_node(j, 0.01, |_| true).unwrap();
        let crossings: Vec<usize> = (0..n.nodes.len()).filter(|&k| n.ends(k).len() == 4).collect();
        assert_eq!(crossings.len(), 2, "the railway crosses both streets");
        let jn = n.junction(x, false);
        assert_eq!(jn.mouths.len(), 3);
        assert_eq!(jn.mouths.iter().filter(|m| m.pieces == 1).count(), 2, "{jn:?}");
        for &k in &crossings {
            assert!(n.junction(k, false).mouths.is_empty());
            assert_eq!(n.within(k).map(|w| w.0), Some(x));
            // The crossing is still one for the trains.
            assert_eq!(n.junction(k, true).mouths.len(), 2);
        }
        // Each street, as drawn outside the junction, keeps off the
        // other's roadway.
        let (_, spans) = n.spans();
        let road = |s: usize| n.segs[s].way != Way::Rail;
        let main = |s: usize| (n.nodes[n.segs[s].a].p[1] - 20.0).abs() < 1e-3 && (n.nodes[n.segs[s].b].p[1] - 20.0).abs() < 1e-3;
        let line = |s: usize| -> Vec<P> { (0..=40).map(|k| eval(&n.bez(s), k as f32 / 40.0)).collect() };
        for s in (0..n.segs.len()).filter(|&s| road(s)) {
            let (t0, t1) = spans[s];
            if t1 - t0 < 1e-4 {
                continue;
            }
            let b = n.bez(s);
            for k in 0..=20 {
                let t = t0 + (t1 - t0) * k as f32 / 20.0;
                let (p, d) = (eval(&b, t), tangent(&b, t));
                for side in [left(d), right(d)] {
                    let e = add(p, mul(side, 0.5));
                    for o in (0..n.segs.len()).filter(|&o| road(o) && main(o) != main(s)) {
                        let near = line(o).windows(2).map(|w| dist(e, closest_on(w[0], w[1], e).0)).fold(f32::MAX, f32::min);
                        assert!(near > 0.49, "seg {s} at t {t:.2} lies {near:.2} from seg {o}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_narrow_corner_reaches_through_a_short_piece_beside_it() {
        // Streets meeting at 29 degrees part about 2.1 from the node; a
        // piece of either shorter than that beside the junction (the
        // street drawn in two strokes) used to stop the corner short, its
        // kerb doubling back over the junction.
        let a = 29f32.to_radians();
        let dir = [a.cos(), a.sin()];
        let j = [20.0, 20.0];
        let up = |d: f32| add(j, mul(dir, d));
        for short_branch in [true, false] {
            let mut n = Net::default();
            if short_branch {
                n.add_way(straight([10.0, 20.0], [30.0, 20.0]), Way::Street, (0.0, 0.0), 1885);
                n.add_way(straight(j, up(1.55)), Way::Street, (0.0, 0.0), 1885);
                n.add_way(straight(up(1.55), up(8.0)), Way::Street, (0.0, 0.0), 1885);
            } else {
                n.add_way(straight([10.0, 20.0], [21.2, 20.0]), Way::Street, (0.0, 0.0), 1885);
                n.add_way(straight([21.2, 20.0], [30.0, 20.0]), Way::Street, (0.0, 0.0), 1885);
                n.add_way(straight(j, up(8.0)), Way::Street, (0.0, 0.0), 1885);
            }
            assert_eq!(n.segs.len(), 4);
            let x = n.nearest_node(j, 0.01, |_| true).unwrap();
            let jn = n.junction(x, false);
            assert_eq!(jn.mouths.len(), 3);
            assert_eq!(jn.mouths.iter().filter(|m| m.pieces == 1).count(), 1, "{jn:?}");
            assert!(jn.mouths.iter().all(|m| m.trim < 2.5), "{jn:?}");
            // The join it reaches through is no junction of its own.
            let join = (0..n.nodes.len()).find(|&k| k != x && n.ends(k).len() == 2).unwrap();
            assert!(n.junction(join, false).mouths.is_empty());
            assert_eq!(n.within(join).map(|w| w.0), Some(x));
            // Each street, as drawn outside the junction, keeps off the
            // other's roadway, the part within the junction included.
            let (_, spans) = n.spans();
            let main = |s: usize| (n.nodes[n.segs[s].a].p[1] - 20.0).abs() < 1e-3 && (n.nodes[n.segs[s].b].p[1] - 20.0).abs() < 1e-3;
            let line = |s: usize| -> Vec<P> { (0..=40).map(|k| eval(&n.bez(s), k as f32 / 40.0)).collect() };
            for s in 0..n.segs.len() {
                let (t0, t1) = spans[s];
                if t1 - t0 < 1e-4 {
                    continue;
                }
                let b = n.bez(s);
                for k in 0..=20 {
                    let t = t0 + (t1 - t0) * k as f32 / 20.0;
                    let (p, d) = (eval(&b, t), tangent(&b, t));
                    for side in [left(d), right(d)] {
                        let e = add(p, mul(side, 0.5));
                        for o in (0..n.segs.len()).filter(|&o| main(o) != main(s)) {
                            let near = line(o).windows(2).map(|w| dist(e, closest_on(w[0], w[1], e).0)).fold(f32::MAX, f32::min);
                            assert!(near > 0.49, "short branch {short_branch}: seg {s} at t {t:.2} lies {near:.2} from seg {o}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn streets_leaving_close_together_and_curving_apart_part_where_they_do() {
        // Kyle's 1947 town: two streets leaving a node 14 degrees apart,
        // then curving away. Taken as straight, their kerbs met 4.1 out
        // and the junction paved a long triangle between them; they're a
        // road's width apart well before that.
        let j = [20.0, 20.0];
        let at = |deg: f32| {
            let a = deg.to_radians();
            [a.cos(), a.sin()]
        };
        let mut n = Net::default();
        n.add_way(straight([10.0, 20.0], j), Way::Street, (0.0, 0.0), 1885);
        for sign in [1.0f32, -1.0] {
            let end = add(j, [4.0, 5.0 * sign]);
            let bz = [j, add(j, mul(at(7.0 * sign), 0.8)), sub(end, mul(at(60.0 * sign), 1.2)), end];
            n.add_way(bz, Way::Street, (0.0, 0.0), 1885);
        }
        let x = n.nearest_node(j, 0.01, |_| true).unwrap();
        let jn = n.junction(x, false);
        assert_eq!(jn.mouths.len(), 3);
        let branches: Vec<&Mouth> = jn.mouths.iter().filter(|m| m.dir[0] > 0.5).collect();
        assert_eq!(branches.len(), 2);
        // Where the streets really part.
        let (b1, b2) = (n.bez(branches[0].from.seg), n.bez(branches[1].from.seg));
        let apart = (1..400).map(|k| k as f32 * 0.01).find(|&d| dist(eval(&b1, param_at(&b1, d, !branches[0].from.at_a)), eval(&b2, param_at(&b2, d, !branches[1].from.at_a))) >= 1.0).unwrap();
        for m in &branches {
            assert!(m.trim < apart + 2.0 * CORNER_R, "trim {:.2}, the streets a road apart at {apart:.2}", m.trim);
        }
        // Drawn outside the junction, neither runs onto the other's roadway.
        let (_, spans) = n.spans();
        let line = |s: usize| -> Vec<P> { (0..=80).map(|k| eval(&n.bez(s), k as f32 / 80.0)).collect() };
        let (s1, s2) = (branches[0].from.seg, branches[1].from.seg);
        for (s, o) in [(s1, s2), (s2, s1)] {
            let (t0, t1) = spans[s];
            let b = n.bez(s);
            for k in 0..=40 {
                let t = t0 + (t1 - t0) * k as f32 / 40.0;
                let (p, d) = (eval(&b, t), tangent(&b, t));
                for side in [left(d), right(d)] {
                    let e = add(p, mul(side, 0.5));
                    let near = line(o).windows(2).map(|w| dist(e, closest_on(w[0], w[1], e).0)).fold(f32::MAX, f32::min);
                    assert!(near > 0.49, "seg {s} at t {t:.2} lies {near:.2} from seg {o}");
                }
            }
        }
        // Straight streets keep the corner they had.
        let mut s = Net::default();
        s.add_way(straight([10.0, 20.0], [30.0, 20.0]), Way::Street, (0.0, 0.0), 1885);
        s.add_way(straight(j, add(j, mul(at(29.0), 8.0))), Way::Street, (0.0, 0.0), 1885);
        let k = s.nearest_node(j, 0.01, |_| true).unwrap();
        let narrow = s.junction(k, false).mouths.iter().map(|m| m.trim).fold(0.0f32, f32::max);
        let (cs, _) = gap_corner(j, [1.0, 0.0], 0.5, at(29.0), 0.5).or(gap_corner(j, at(29.0), 0.5, [1.0, 0.0], 0.5)).unwrap();
        assert!((narrow - (cs.abs() + CORNER_R)).abs() < 0.05, "{narrow:.2} vs {:.2}", cs.abs() + CORNER_R);
    }

    #[test]
    fn a_road_over_a_railway_makes_a_level_crossing_without_turns_between() {
        let mut n = Net::default();
        n.add_way(straight([0.0, 20.0], [40.0, 20.0]), Way::Rail, (0.0, 0.0), 1885);
        n.add_way(straight([20.0, 10.0], [20.0, 30.0]), Way::Lane, (0.0, 0.0), 1885);
        let x = n.nearest_node([20.0, 20.0], 0.01, |_| true).unwrap();
        assert_eq!(n.ends(x).len(), 4);
        for e in n.ends(x) {
            for l in n.links_from(e) {
                assert_eq!(n.segs[l.from.seg].way == Way::Rail, n.segs[l.to.seg].way == Way::Rail);
                if n.segs[e.seg].way == Way::Rail {
                    assert_eq!(l.turn, Turn::Straight);
                }
            }
        }
        // The road's junction there is just the road running through.
        assert_eq!(n.junction(x, false).mouths.len(), 2);
        assert_eq!(n.junction(x, true).mouths.len(), 2);
        // Taking the road away mends the railway into one piece.
        let road: Vec<usize> = (0..n.segs.len()).filter(|&s| n.segs[s].way == Way::Lane).collect();
        n.remove_seg(road[1]);
        n.remove_seg(road[0]);
        assert_eq!(n.segs.len(), 1);
    }

    /// Raise the ground by `f` of each lattice point's place.
    pub(crate) fn shape(m: &mut Map, f: impl Fn(P) -> f32) {
        let h = &mut m.ground.height;
        for j in 0..h.ny {
            for i in 0..h.nx {
                let p = [i as f32 * h.step, j as f32 * h.step];
                let v = h.at(i, j) + f(p);
                h.set(i, j, v);
            }
        }
    }

    #[test]
    fn a_graded_street_cuts_through_a_rise_and_banks_over_a_dip() {
        // Along x: a rise at 20 and a dip at 35, each steeper than a
        // street may climb.
        let mut m = flat_map();
        let base = m.height([0.0, 0.0]);
        shape(&mut m, |p| 0.6 * (-((p[0] - 20.0) / 1.0).powi(2)).exp() - 0.6 * (-((p[0] - 35.0) / 1.0).powi(2)).exp());
        let mut n = Net::default();
        n.add_way(straight([10.0, 20.0], [45.0, 20.0]), Way::Street, (0.0, 0.0), 1885);
        assert!(n.segs[0].graded);
        let pr = n.profile(&m, 0);
        for w in pr.windows(2) {
            let g = (w[1].y - w[0].y).abs() / (w[1].s - w[0].s);
            assert!(g <= Way::Street.grade() + 1e-3, "grade {g} at {:?}", w[0].p);
        }
        let at = |x: f32| *pr.iter().min_by(|a, b| (a.p[0] - x).abs().total_cmp(&(b.p[0] - x).abs())).unwrap();
        assert!((pr[0].y - base).abs() < 1e-4 && (pr[pr.len() - 1].y - base).abs() < 1e-4);
        let (rise, dip) = (at(20.0), at(35.0));
        assert!(rise.ground - rise.y > 0.1, "cut into the rise: {rise:?}");
        assert!(dip.y - dip.ground > 0.1, "banked over the dip: {dip:?}");
        assert!(n.too_steep(&m, 0).is_none());
        assert!(n.earthwork(&m, 0) > 0.1);
        // A way laid before grades banks up only, to the old grade.
        n.segs[0].graded = false;
        let old = n.profile(&m, 0);
        assert!(old.iter().all(|q| q.y >= q.ground - 1e-4));
        assert_eq!((n.too_steep(&m, 0), n.earthwork(&m, 0)), (None, 0.0));
    }

    #[test]
    fn a_road_across_a_river_bridges_it_and_ramps_up() {
        let mut m = flat_map();
        m.water.rivers.push(crate::water::River { line: vec![[0.0, 20.0], [128.0, 20.0]], width: 2.0 });
        m.water.carve(&mut m.ground, 1.5);
        let mut n = Net::default();
        n.add_way(straight([20.0, 12.0], [20.0, 28.0]), Way::Street, (0.0, 0.0), 1885);
        let pr = n.profile(&m, 0);
        let mid = pr.iter().find(|s| (s.p[1] - 20.0).abs() < 0.2).unwrap();
        assert_eq!(mid.bed, Bed::Bridge);
        assert!(mid.y >= WATER_LEVEL + CLEARANCE - 1e-4);
        for w in pr.windows(2) {
            let g = (w[1].y - w[0].y).abs() / (w[1].s - w[0].s);
            assert!(g <= Way::Street.grade() + 0.01, "grade {g} at {:?}", w[0].p);
        }
        assert!(pr[0].bed == Bed::Ground && pr[pr.len() - 1].bed == Bed::Ground);
    }

    #[test]
    fn radius_of_a_bend() {
        // A quarter circle of radius 3, near enough.
        let k = 0.5523 * 3.0;
        let b = [[3.0, 0.0], [3.0, k], [k, 3.0], [0.0, 3.0]];
        let r = min_radius(&b);
        assert!((r - 3.0).abs() < 0.15, "{r}");
        assert!(min_radius(&straight([0.0, 0.0], [5.0, 0.0])) > 1e5);
        assert!(Way::Street.min_radius(1885) > Way::Street.min_radius(1950));
    }

    #[test]
    fn lanes_sit_inside_the_road() {
        for w in Way::ALL {
            for k in 0..w.lanes() {
                let o = w.lane_offset(k);
                assert!(o > 0.0 && o < w.half() - w.sidewalk(), "{w:?} lane {k}: {o}");
            }
        }
    }
}
