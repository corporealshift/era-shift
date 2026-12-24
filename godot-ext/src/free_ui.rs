//! Consolidated bottom dock, category submenu drawers, contextual tool
//! options, demand meter, and structured top-bar formatting. Saving is in
//! `saves_ui.rs`.

use super::*;
use era_world::net::Way;
use era_world::plots::Zone;
use era_world::services::Service;

/// Top-level categories on the bottom dock (keys 1–7).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DockCat {
    Roads,
    Zones,
    Transit,
    Utilities,
    Services,
    Landmarks,
    Land,
}

impl DockCat {
    pub(crate) const ALL: [DockCat; 7] = [
        DockCat::Roads,
        DockCat::Zones,
        DockCat::Transit,
        DockCat::Utilities,
        DockCat::Services,
        DockCat::Landmarks,
        DockCat::Land,
    ];

    pub(crate) fn index(self) -> usize {
        match self {
            DockCat::Roads => 0,
            DockCat::Zones => 1,
            DockCat::Transit => 2,
            DockCat::Utilities => 3,
            DockCat::Services => 4,
            DockCat::Landmarks => 5,
            DockCat::Land => 6,
        }
    }

    pub(crate) fn key_label(self) -> &'static str {
        match self {
            DockCat::Roads => "1",
            DockCat::Zones => "2",
            DockCat::Transit => "3",
            DockCat::Utilities => "4",
            DockCat::Services => "5",
            DockCat::Landmarks => "6",
            DockCat::Land => "7",
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            DockCat::Roads => "Roads",
            DockCat::Zones => "Zones",
            DockCat::Transit => "Transit",
            DockCat::Utilities => "Utilities",
            DockCat::Services => "Services",
            DockCat::Landmarks => "Landmarks",
            DockCat::Land => "Land",
        }
    }

    pub(crate) fn icon(self) -> usize {
        use crate::icons::*;
        match self {
            DockCat::Roads => ROAD,
            DockCat::Zones => HOMES,
            DockCat::Transit => RAIL,
            DockCat::Utilities => POWER,
            DockCat::Services => POLICE,
            DockCat::Landmarks => LANDMARK,
            DockCat::Land => LAND,
        }
    }

    pub(crate) fn default_act(self) -> FreeAct {
        match self {
            DockCat::Roads => FreeAct::Way(Way::Street),
            DockCat::Zones => FreeAct::Zone(Some(Zone::Res)),
            DockCat::Transit => FreeAct::Way(Way::Rail),
            DockCat::Utilities => FreeAct::Service(Service::Waterworks),
            DockCat::Services => FreeAct::Service(Service::Police),
            DockCat::Landmarks => FreeAct::Service(Service::GrandStation),
            DockCat::Land => FreeAct::Land,
        }
    }

    pub(crate) fn tip(self) -> &'static str {
        match self {
            DockCat::Roads => "Roads, upgrades & parking (1) — press 1 again to cycle tools",
            DockCat::Zones => "Zone plots for homes, shops, mills & farms (2) — press 2 again to cycle",
            DockCat::Transit => "Rail, streetcars, buses, port & airports (3) — press 3 again to cycle",
            DockCat::Utilities => "Power, water, sewage, sewer pipes & levees (4) — press 4 again to cycle",
            DockCat::Services => "Police, fire, schools, hospitals, parks & trade (5) — press 5 again to cycle",
            DockCat::Landmarks => "Civic landmarks & historic districts (6) — press 6 again to cycle",
            DockCat::Land => "Buy town land & level terrain (7) — press 7 again to cycle",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FreeAct {
    Way(Way),
    /// Run-round loop beside a railway end.
    Loop,
    /// Engine shed over a railway end.
    Shed,
    Zone(Option<Zone>),
    Service(Service),
    Tram,
    Bus,
    Sewer,
    Levee,
    Parking,
    Land,
    /// Ask the county for another road in (`county::Game::ask_road_in`).
    RoadIn,
    Pave,
    Widen,
    /// Street parking along a road's kerbs (`era_world::kerb`).
    Kerb,
    Level,
    Dozer,
    /// Neutral inspect/select tool (default).
    Info,
}

impl FreeAct {
    /// Which bottom-dock category owns this tool, if any.
    pub(crate) fn category(self) -> Option<DockCat> {
        match self {
            FreeAct::Way(Way::Rail) | FreeAct::Loop | FreeAct::Shed | FreeAct::Tram | FreeAct::Bus => Some(DockCat::Transit),
            FreeAct::Way(_) | FreeAct::Widen | FreeAct::Pave | FreeAct::RoadIn | FreeAct::Kerb | FreeAct::Parking => Some(DockCat::Roads),
            FreeAct::Zone(_) => Some(DockCat::Zones),
            FreeAct::Sewer | FreeAct::Levee => Some(DockCat::Utilities),
            FreeAct::Land | FreeAct::Level => Some(DockCat::Land),
            FreeAct::Service(s) if s.is_landmark() => Some(DockCat::Landmarks),
            FreeAct::Service(Service::Garage) => Some(DockCat::Roads),
            FreeAct::Service(Service::Depot | Service::FreightDepot | Service::Port | Service::Airport | Service::Airfield) => Some(DockCat::Transit),
            FreeAct::Service(Service::Power | Service::Waterworks | Service::SewageWorks) => Some(DockCat::Utilities),
            FreeAct::Service(_) => Some(DockCat::Services),
            FreeAct::Dozer | FreeAct::Info => None,
        }
    }

    pub(crate) fn short_name(self) -> &'static str {
        match self {
            FreeAct::Way(Way::Lane) => "Lane",
            FreeAct::Way(Way::Street) => "Street",
            FreeAct::Way(Way::Avenue) => "Avenue",
            FreeAct::Way(Way::Boulevard) => "Blvd.",
            FreeAct::Way(Way::Expressway) => "Express",
            FreeAct::Way(Way::Rail) => "Railway",
            FreeAct::Loop => "Loop",
            FreeAct::Shed => "Shed",
            FreeAct::Zone(Some(Zone::Res)) => "Homes",
            FreeAct::Zone(Some(Zone::Com)) => "Shops",
            FreeAct::Zone(Some(Zone::Ind)) => "Mills",
            FreeAct::Zone(Some(Zone::Farm)) => "Farms",
            FreeAct::Zone(None) => "Unzone",
            FreeAct::Tram => "Streetcar",
            FreeAct::Bus => "Bus Line",
            FreeAct::Sewer => "Sewer Pipe",
            FreeAct::Levee => "Levee",
            FreeAct::Parking => "Lot",
            FreeAct::Land => "Buy Land",
            FreeAct::RoadIn => "Road In",
            FreeAct::Pave => "Pave",
            FreeAct::Widen => "Widen",
            FreeAct::Kerb => "Street Park",
            FreeAct::Level => "Level",
            FreeAct::Dozer => "Bulldoze",
            FreeAct::Info => "Inspect",
            FreeAct::Service(s) => match s {
                Service::Police => "Police",
                Service::Fire => "Fire",
                Service::School => "School",
                Service::College => "College",
                Service::Park => "Parks",
                Service::CityPark => "City Park",
                Service::Plaza => "Plaza",
                Service::Playground => "Playground",
                Service::BallFields => "Ball Fields",
                Service::Hospital => "Hospital",
                Service::Depot => "Passenger",
                Service::FreightDepot => "Freight",
                Service::Port => "Port",
                Service::Waterworks => "Water",
                Service::SewageWorks => "Sewage",
                Service::GrainElevator => "Elevator",
                Service::Mall => "Mall",
                Service::Power => "Power",
                Service::Airport => "Airport",
                Service::Airfield => "Airfield",
                Service::Garage => "Garage",
                Service::GrandStation => "Grand Stn",
                Service::Courthouse => "Courthouse",
                Service::WaterTower => "Water Twr",
                Service::OperaHouse => "Opera",
                Service::Museum => "Museum",
                Service::MoviePalace => "Movies",
                Service::CountyFair => "Fair",
                Service::Sanatorium => "Sanatorium",
                Service::DriveIn => "Drive-In",
                Service::Stadium => "Stadium",
                Service::Lighthouse => "Lighthouse",
                Service::HistoricDistrict => "Historic",
                s => s.name(),
            },
        }
    }

    pub(crate) fn full_name(self) -> &'static str {
        match self {
            FreeAct::Way(w) => w.name(),
            FreeAct::Loop => "Run-round Loop",
            FreeAct::Shed => "Engine Shed",
            FreeAct::Zone(Some(z)) => z.name(),
            FreeAct::Zone(None) => "Unzone",
            FreeAct::Tram => "Streetcar Track",
            FreeAct::Bus => "Bus Line",
            FreeAct::Sewer => "Sewer Pipe",
            FreeAct::Levee => "Levee",
            FreeAct::Parking => "Parking Lot",
            FreeAct::Land => "Buy Land",
            FreeAct::RoadIn => "County Road In",
            FreeAct::Pave => "Pave Road",
            FreeAct::Widen => "Widen Road",
            FreeAct::Kerb => "Street Parking",
            FreeAct::Level => "Level Ground",
            FreeAct::Dozer => "Bulldoze",
            FreeAct::Info => "Inspect",
            FreeAct::Service(s) => s.name(),
        }
    }

    pub(crate) fn hint(self) -> &'static str {
        match self {
            FreeAct::Way(Way::Rail) => "Click start, click end · Shift-click bends · R raised · V bridge style · T tunnel",
            FreeAct::Way(Way::Expressway) => "Click start, click end · Shift-click bends · R raised · V bridge style · T tunnel",
            FreeAct::Way(_) => "Click start, click end · Shift-click bends · R raised · V bridge · T tunnel · G deep plots",
            FreeAct::Loop => "Click near a railway end to add a run-round loop",
            FreeAct::Shed => "Click near a railway end to build an engine shed",
            FreeAct::Zone(_) => "Click a plot, drag to paint, or Shift-click a whole street side",
            FreeAct::Tram => "Click a road to lay or remove streetcar tracks",
            FreeAct::Bus => "Click a paved road to start or end a bus route",
            FreeAct::Sewer => "Click a road to lay or remove a sewer pipe underneath",
            FreeAct::Levee => "Click river bank to start, then click where the levee ends",
            FreeAct::Parking => "Click an empty plot to build a surface parking lot",
            FreeAct::Land => "Drag from town land outward to buy a new parcel",
            FreeAct::RoadIn => "Click the town boundary (15+ units from existing roads in)",
            FreeAct::Pave => "Click a street to pave it to the era's surface",
            FreeAct::Widen => "Click a road to widen it to the next class",
            FreeAct::Kerb => "Click a kerb side (Shift-click both) · R style · M meters",
            FreeAct::Level => "Drag across town land to flatten it to the starting elevation",
            FreeAct::Dozer => "Click on town land to demolish a road, plot or building",
            FreeAct::Info => "Click any building, service, plot or road to inspect it",
            FreeAct::Service(Service::Power) => "Click beside a road to place a plant · R switches plant type",
            FreeAct::Service(Service::Depot) => "Click beside the railway (with a street at front for commuters & shops) · R changes size",
            FreeAct::Service(Service::FreightDepot) => "Click beside the railway near mills or farms (noisy for homes) · R changes size",
            FreeAct::Service(Service::GrandStation) => "Click beside the railway (3×2) to place the grand station",
            FreeAct::Service(Service::Port) => "Click beside a waterfront street to place a port",
            FreeAct::Service(Service::Park) => "Click or drag over plots (Shift-click a side) · R switches park kind",
            FreeAct::Service(s) if era_world::parks::is_area(s) => "Drag out from beside a road over open ground or blocks · R switches park kind",
            FreeAct::Service(Service::HistoricDistrict) => "Click or drag over plots to protect old buildings",
            FreeAct::Service(s) if s.sized() => "Click beside a road to place (or on an existing one to upgrade) · R changes size",
            FreeAct::Service(_) => "Click beside a road to place (or on an existing one to upgrade)",
        }
    }
}

/// Sub-groups displayed inside a category drawer: (optional group header, items).
fn drawer_groups(cat: DockCat) -> Vec<(Option<&'static str>, Vec<FreeAct>)> {
    match cat {
        DockCat::Roads => vec![
            (
                Some("Build"),
                vec![
                    FreeAct::Way(Way::Lane),
                    FreeAct::Way(Way::Street),
                    FreeAct::Way(Way::Avenue),
                    FreeAct::Way(Way::Boulevard),
                    FreeAct::Way(Way::Expressway),
                ],
            ),
            (Some("Upgrade"), vec![FreeAct::Widen, FreeAct::Pave, FreeAct::RoadIn]),
            (Some("Parking"), vec![FreeAct::Kerb, FreeAct::Parking, FreeAct::Service(Service::Garage)]),
        ],
        DockCat::Zones => vec![(
            None,
            vec![
                FreeAct::Zone(Some(Zone::Res)),
                FreeAct::Zone(Some(Zone::Com)),
                FreeAct::Zone(Some(Zone::Ind)),
                FreeAct::Zone(Some(Zone::Farm)),
                FreeAct::Zone(None),
            ],
        )],
        DockCat::Transit => vec![
            (
                Some("Rail"),
                vec![
                    FreeAct::Way(Way::Rail),
                    FreeAct::Loop,
                    FreeAct::Shed,
                    FreeAct::Service(Service::Depot),
                    FreeAct::Service(Service::FreightDepot),
                ],
            ),
            (Some("Street"), vec![FreeAct::Tram, FreeAct::Bus]),
            (Some("Sea & Air"), vec![FreeAct::Service(Service::Port), FreeAct::Service(Service::Airfield), FreeAct::Service(Service::Airport)]),
        ],
        DockCat::Utilities => vec![(
            None,
            vec![
                FreeAct::Service(Service::Power),
                FreeAct::Service(Service::Waterworks),
                FreeAct::Service(Service::SewageWorks),
                FreeAct::Sewer,
                FreeAct::Levee,
            ],
        )],
        DockCat::Services => vec![
            (
                Some("Civic"),
                vec![
                    FreeAct::Service(Service::Police),
                    FreeAct::Service(Service::Fire),
                    FreeAct::Service(Service::School),
                    FreeAct::Service(Service::College),
                    FreeAct::Service(Service::Hospital),
                    FreeAct::Service(Service::Park),
                ],
            ),
            (Some("Trade"), vec![FreeAct::Service(Service::GrainElevator), FreeAct::Service(Service::Mall)]),
        ],
        DockCat::Landmarks => vec![(None, era_world::civic::LANDMARKS.iter().copied().map(FreeAct::Service).collect())],
        DockCat::Land => vec![(None, vec![FreeAct::Land, FreeAct::Level])],
    }
}

/// Ordered flat list of all tools inside a category (used for key cycling).
pub(crate) fn category_acts(cat: DockCat) -> Vec<FreeAct> {
    drawer_groups(cat).into_iter().flat_map(|(_, acts)| acts).collect()
}

/// Tooltip text for a tool button.
fn tool_tip(act: FreeAct) -> String {
    match act {
        FreeAct::Way(w) => format!("{}: click to start, click again to end; Shift-click puts a bend in. R toggles raised deck.", w.name()),
        FreeAct::Loop => format!(
            "Run-round loop: click near a railway end on the side the loop should go ({:.0} units). Trains uncouple and run around to pull back out.",
            era_world::loops::loop_length()
        ),
        FreeAct::Shed => format!(
            "Engine shed: click near a railway end to build over its last {:.0} units. Trains enter, turn inside, and emerge engine-first.",
            era_world::loops::SHED_LEN
        ),
        FreeAct::Zone(Some(z)) => format!("{}: click a plot, drag to paint plots, or Shift-click a whole street side.", z.name()),
        FreeAct::Zone(None) => "Unzone (U): clear zoning from plots (click, drag, or Shift-click a street side).".into(),
        FreeAct::Tram => "Streetcar track: lay or remove tracks along a road.".into(),
        FreeAct::Bus => "Bus line: start or end a bus route along a paved road (from 1925).".into(),
        FreeAct::Sewer => "Sewer pipe: lay or dig up a sewer main under a road.".into(),
        FreeAct::Levee => "Levee: click a bank to start, then click where the flood wall ends.".into(),
        FreeAct::Parking => "Parking lot: turn an empty plot into surface parking for nearby workplaces (motor age).".into(),
        FreeAct::Land => "Buy land: drag a rectangle outward from the town's existing land.".into(),
        FreeAct::RoadIn => "Road in: ask the county for another highway connection from the map edge (15+ units from existing ones).".into(),
        FreeAct::Pave => "Pave: upgrade a street to the current era's road surface.".into(),
        FreeAct::Widen => "Widen: upgrade a lane to street, street to avenue, or avenue to boulevard.".into(),
        FreeAct::Kerb => "Street parking (from 1915): click a side of a street, Shift-click for both. R changes layout; M toggles meters (from 1935).".into(),
        FreeAct::Level => "Level ground: drag to flatten town land to the height where the drag began.".into(),
        FreeAct::Dozer => "Bulldoze (X): demolish roads, buildings, or services on town land.".into(),
        FreeAct::Info => "Inspect (I): click any building, service, plot, or road to see its details and problems.".into(),
        FreeAct::Service(s) if s.is_landmark() => format!("{}: {}", s.name(), era_world::civic::blurb(s)),
        FreeAct::Service(s) => {
            let what = match s {
                Service::Port => "click beside a shore street: ships carry mill goods and bring newcomers",
                Service::College => "click beside a road: draws newcomers and lifts nearby streets",
                Service::Depot => "click beside the railway with a street to its front: brings newcomers and commuters into town and boosts nearby shops",
                Service::FreightDepot => "click beside the railway near mills or farms: ships industrial and farm goods by rail (noisy for homes right beside it)",
                Service::Park => "click or drag over plots, or pick City Park / Plaza / Playground / Ball Fields below (R cycles)",
                Service::Airport => "click beside a road (8×2 levelled): brings visitors and business; noisy for homes",
                Service::Airfield => "click beside a road (4×1): light planes and fly-in appeal for homes",
                Service::Power => "click beside a road: powers the town. R or options below pick plant kind; click private plant to buy out",
                Service::Garage => "click beside a road (2×2): from 1918, tall buildings past 6 floors need parking (400 spaces)",
                _ => "click beside a road to build; click an existing one to upgrade it",
            };
            let sized = if s.sized() { " Choose Small / Medium / Large below or press R." } else { "" };
            format!("{}: {what}.{sized}", s.name())
        }
    }
}

/// A tool's icon.
fn icon_of(act: FreeAct) -> usize {
    use crate::icons::*;
    match act {
        FreeAct::Way(w) => match w {
            Way::Lane => LANE,
            Way::Street => ROAD,
            Way::Avenue => AVENUE,
            Way::Boulevard => BOULEVARD,
            Way::Expressway => EXPRESSWAY,
            Way::Rail => RAIL,
        },
        FreeAct::Loop => LOOP,
        FreeAct::Shed => SHED,
        FreeAct::Zone(z) => match z {
            Some(Zone::Res) => HOMES,
            Some(Zone::Com) => SHOPS,
            Some(Zone::Ind) => MILLS,
            Some(Zone::Farm) => FARMS,
            None => UNZONE,
        },
        FreeAct::Service(s) => match s {
            Service::Police => POLICE,
            Service::Fire => FIRE,
            Service::School => SCHOOL,
            Service::College => COLLEGE,
            Service::Port => PORT,
            Service::Park | Service::CityPark | Service::Plaza | Service::Playground | Service::BallFields => PARK,
            Service::Hospital => HOSPITAL,
            Service::Depot => DEPOT,
            Service::FreightDepot => FREIGHT_DEPOT,
            Service::Waterworks => WATERWORKS,
            Service::SewageWorks => SEWAGE_WORKS,
            Service::GrainElevator => GRAIN_ELEVATOR,
            Service::Mall | Service::TownCentre => MALL,
            Service::Power => POWER,
            Service::Airport => AIRPORT,
            Service::Airfield => AIRFIELD,
            Service::GrandStation => GRAND_STATION,
            Service::Courthouse => COURTHOUSE,
            Service::WaterTower => WATER_TOWER,
            Service::OperaHouse => OPERA,
            Service::Museum => MUSEUM,
            Service::MoviePalace => MOVIES,
            Service::CountyFair => COUNTY_FAIR,
            Service::Sanatorium => SANATORIUM,
            Service::DriveIn => DRIVE_IN,
            Service::Stadium => STADIUM,
            Service::Lighthouse => LIGHTHOUSE,
            Service::HistoricDistrict => HISTORIC,
            Service::Garage => GARAGE,
            Service::RailPlatform => DEPOT,
            Service::FreightSiding => FREIGHT_DEPOT,
            Service::DockBerth | Service::DockWarehouse => PORT,
            Service::AirportWing | Service::AirportRunway => AIRPORT,
            Service::SteelWorks | Service::RailYard | Service::Asylum | Service::Fairground => MILLS,
        },
        FreeAct::Tram => STREETCAR,
        FreeAct::Bus => BUS,
        FreeAct::Sewer => SEWER,
        FreeAct::Levee => LEVEE,
        FreeAct::Parking => PARKING,
        FreeAct::Land => LAND,
        FreeAct::RoadIn => LANE,
        FreeAct::Pave => PAVE,
        FreeAct::Widen => WIDEN,
        FreeAct::Kerb => KERB,
        FreeAct::Level => LEVEL,
        FreeAct::Dozer => BULLDOZE,
        FreeAct::Info => INFO,
    }
}

/// Why a tool can't be used yet, if it can't.
pub(crate) fn lock_of(g: &era_world::game::Game, act: FreeAct) -> Option<String> {
    match act {
        FreeAct::Way(w) if w.from_year() > g.year() => Some(format!("{}s arrive in {}", w.name(), w.from_year())),
        FreeAct::Service(s) => g.service_locked(s),
        FreeAct::Parking if g.year() < era_world::era::SHIFT_YEAR => Some(format!("Parking lots come with the motor age ({})", era_world::era::SHIFT_YEAR)),
        FreeAct::Kerb if g.year() < era_world::kerb::KERB_YEAR => Some(format!("Street parking comes with the motor age ({})", era_world::kerb::KERB_YEAR)),
        FreeAct::Bus if g.year() < era_world::sim::BUS_YEAR => Some(format!("Buses come with motor streets in {}", era_world::sim::BUS_YEAR)),
        FreeAct::RoadIn => g.road_in_locked(),
        _ => None,
    }
}

/// Format an integer with comma thousands separators.
pub(crate) fn fmt_int(n: i64) -> String {
    let neg = n < 0;
    let s = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3 + 1);
    if neg {
        out.push('-');
    }
    let rem = s.len() % 3;
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (i + 3 - rem) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Format a dollar figure like `$12,450` or `-$850`.
pub(crate) fn fmt_money(v: f64) -> String {
    let n = v.round() as i64;
    if n < 0 {
        format!("-${}", fmt_int(-n))
    } else {
        format!("${}", fmt_int(n))
    }
}

/// Format a signed monthly cashflow like `+$320/mo` or `-$140/mo`.
pub(crate) fn fmt_signed_money(v: f64) -> String {
    let n = v.round() as i64;
    if n < 0 {
        format!("-${}/mo", fmt_int(-n))
    } else {
        format!("+${}/mo", fmt_int(n))
    }
}

/// Height of a vertical demand bar track.
const DEMAND_H: f32 = 34.0;
const DEMAND_W: f32 = 12.0;

fn make_tool_button(text: &str, icon: usize, tip: &str, min_w: f32, min_h: f32) -> Gd<Button> {
    let mut b = toggle(text, None);
    b.add_theme_font_size_override("font_size", 12);
    b.set_button_icon(&tool_icon(icon));
    b.set_icon_alignment(godot::global::HorizontalAlignment::CENTER);
    b.set_vertical_icon_alignment(godot::global::VerticalAlignment::TOP);
    b.set_custom_minimum_size(Vector2::new(min_w, min_h));
    b.set_tooltip_text(tip);
    b
}

impl EraCity {
    pub(crate) fn build_free_ui(&mut self, root: &mut Gd<Control>) {
        let me = self.to_gd();

        // ------------------------------------------------------------
        // 1. Main single-row bottom dock (centered at bottom)
        // ------------------------------------------------------------
        let mut bar = PanelContainer::new_alloc();
        bar.set_anchors_preset(LayoutPreset::CENTER_BOTTOM);
        bar.set_h_grow_direction(GrowDirection::BOTH);
        bar.set_v_grow_direction(GrowDirection::BEGIN);
        bar.set_offset(godot::builtin::Side::BOTTOM, -6.0);

        let mut row = HBoxContainer::new_alloc();
        row.add_theme_constant_override("separation", 6);
        row.set_alignment(godot::classes::box_container::AlignmentMode::CENTER);

        // Compact vertical R / C / I demand bars on the left of the dock.
        let mut dem_box = VBoxContainer::new_alloc();
        dem_box.add_theme_constant_override("separation", 2);
        dem_box.set_alignment(godot::classes::box_container::AlignmentMode::CENTER);
        let mut dem_cap = label("Demand", 10);
        dem_cap.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        dem_box.add_child(&dem_cap);
        let mut dem_bars = HBoxContainer::new_alloc();
        dem_bars.add_theme_constant_override("separation", 5);
        dem_bars.set_alignment(godot::classes::box_container::AlignmentMode::CENTER);
        for (short, name) in [("H", "Homes"), ("S", "Shops"), ("M", "Mills")] {
            let mut col = VBoxContainer::new_alloc();
            col.add_theme_constant_override("separation", 1);
            col.set_alignment(godot::classes::box_container::AlignmentMode::CENTER);
            let mut track = godot::classes::ColorRect::new_alloc();
            track.set_custom_minimum_size(Vector2::new(DEMAND_W, DEMAND_H));
            track.set_color(rgba(0.0, 0.0, 0.0, 0.22));
            track.set_h_size_flags(godot::classes::control::SizeFlags::SHRINK_CENTER);
            track.set_tooltip_text(&format!("{name}: green means the town wants more zoned; red means enough are waiting"));
            let mut fill = godot::classes::ColorRect::new_alloc();
            fill.set_mouse_filter(MouseFilter::IGNORE);
            track.add_child(&fill);
            let mut mid = godot::classes::ColorRect::new_alloc();
            mid.set_mouse_filter(MouseFilter::IGNORE);
            mid.set_color(rgba(1.0, 1.0, 1.0, 0.45));
            mid.set_position(Vector2::new(0.0, DEMAND_H / 2.0 - 0.5));
            mid.set_size(Vector2::new(DEMAND_W, 1.0));
            track.add_child(&mid);
            col.add_child(&track);
            let mut lbl = label(short, 10);
            lbl.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            lbl.set_tooltip_text(name);
            col.add_child(&lbl);
            dem_bars.add_child(&col);
            self.demand_tracks.push(track);
            self.demand_fills.push(fill);
        }
        dem_box.add_child(&dem_bars);
        row.add_child(&dem_box);
        row.add_child(&godot::classes::VSeparator::new_alloc());

        // 7 Category buttons (1..7)
        for cat in DockCat::ALL {
            let text = format!("{} {}", cat.key_label(), cat.name());
            let mut b = make_tool_button(&text, cat.icon(), cat.tip(), 72.0, 54.0);
            let call = Callable::from_object_method(&me, "on_dock_cat").bind(&[Variant::from(cat.index() as i32)]);
            b.connect("pressed", &call);
            row.add_child(&b);
            self.dock_cats.push((b, cat));
        }

        row.add_child(&godot::classes::VSeparator::new_alloc());

        // 2 Direct utility buttons: Inspect (I) and Bulldoze (X)
        for (text, act, min_w) in [("I Inspect", FreeAct::Info, 68.0), ("X Bulldoze", FreeAct::Dozer, 72.0)] {
            let tip = tool_tip(act);
            let idx = self.free_buttons.len() as i32;
            let mut b = make_tool_button(text, icon_of(act), &tip, min_w, 54.0);
            let call = Callable::from_object_method(&me, "on_tool_btn").bind(&[Variant::from(idx)]);
            b.connect("pressed", &call);
            row.add_child(&b);
            self.free_button_tips.push(tip);
            self.free_buttons.push((b, act));
        }

        bar.add_child(&row);
        root.add_child(&bar);
        self.free_bar = Some(bar);

        // ------------------------------------------------------------
        // 2. Floating submenu drawer (anchored directly above the dock)
        // ------------------------------------------------------------
        let mut drawer = PanelContainer::new_alloc();
        drawer.set_anchors_preset(LayoutPreset::CENTER_BOTTOM);
        drawer.set_h_grow_direction(GrowDirection::BOTH);
        drawer.set_v_grow_direction(GrowDirection::BEGIN);
        drawer.set_visible(false);

        let mut dcol = VBoxContainer::new_alloc();
        dcol.add_theme_constant_override("separation", 3);

        // Header bar: active category + tool hint + close button
        let mut dhead = HBoxContainer::new_alloc();
        dhead.add_theme_constant_override("separation", 8);
        let mut dtitle = label("", 13);
        dtitle.set_h_size_flags(godot::classes::control::SizeFlags::EXPAND_FILL);
        dhead.add_child(&dtitle);
        let mut close = Button::new_alloc();
        close.set_text("×");
        close.set_tooltip_text("Close submenu (Esc or right-click puts the tool down)");
        close.add_theme_font_size_override("font_size", 13);
        close.set_custom_minimum_size(Vector2::new(24.0, 20.0));
        close.set_focus_mode(godot::classes::control::FocusMode::NONE);
        close.connect("pressed", &Callable::from_object_method(&me, "on_close_drawer"));
        dhead.add_child(&close);
        dcol.add_child(&dhead);
        self.free_drawer_title = Some(dtitle);

        // One pre-built page per category (switched via visibility)
        for cat in DockCat::ALL {
            if cat == DockCat::Landmarks {
                let mut grid = GridContainer::new_alloc();
                grid.set_columns(6);
                grid.add_theme_constant_override("h_separation", 4);
                grid.add_theme_constant_override("v_separation", 4);
                grid.set_visible(false);
                for &s in era_world::civic::LANDMARKS.iter() {
                    let act = FreeAct::Service(s);
                    let tip = tool_tip(act);
                    let idx = self.free_buttons.len() as i32;
                    let mut b = make_tool_button(act.short_name(), icon_of(act), &tip, 84.0, 50.0);
                    let call = Callable::from_object_method(&me, "on_tool_btn").bind(&[Variant::from(idx)]);
                    b.connect("pressed", &call);
                    grid.add_child(&b);
                    self.free_button_tips.push(tip);
                    self.free_buttons.push((b, act));
                }
                dcol.add_child(&grid);
                self.free_drawer_pages.push((cat, grid.upcast()));
            } else {
                let mut page = HBoxContainer::new_alloc();
                page.add_theme_constant_override("separation", 6);
                page.set_alignment(godot::classes::box_container::AlignmentMode::CENTER);
                page.set_visible(false);
                for (gi, (caption, acts)) in drawer_groups(cat).into_iter().enumerate() {
                    if gi > 0 {
                        page.add_child(&godot::classes::VSeparator::new_alloc());
                    }
                    let mut gcol = VBoxContainer::new_alloc();
                    gcol.add_theme_constant_override("separation", 2);
                    if let Some(title) = caption {
                        let mut cap = label(title, 10);
                        cap.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
                        gcol.add_child(&cap);
                    }
                    let mut grow = HBoxContainer::new_alloc();
                    grow.add_theme_constant_override("separation", 3);
                    for act in acts {
                        let tip = tool_tip(act);
                        let idx = self.free_buttons.len() as i32;
                        let mut b = make_tool_button(act.short_name(), icon_of(act), &tip, 64.0, 50.0);
                        let call = Callable::from_object_method(&me, "on_tool_btn").bind(&[Variant::from(idx)]);
                        b.connect("pressed", &call);
                        grow.add_child(&b);
                        self.free_button_tips.push(tip);
                        self.free_buttons.push((b, act));
                    }
                    gcol.add_child(&grow);
                    page.add_child(&gcol);
                }
                dcol.add_child(&page);
                self.free_drawer_pages.push((cat, page.upcast()));
            }
        }

        // Contextual tool options bar (Raised / Deep plots / Building size / Power plant kind / Kerb style & meters)
        let mut opt_sep = godot::classes::HSeparator::new_alloc();
        opt_sep.set_visible(false);
        dcol.add_child(&opt_sep);
        self.free_opt_sep = Some(opt_sep);

        let mut opt_row = HBoxContainer::new_alloc();
        opt_row.add_theme_constant_override("separation", 5);
        opt_row.set_alignment(godot::classes::box_container::AlignmentMode::CENTER);
        opt_row.set_visible(false);

        let opt_label = label("", 12);
        opt_row.add_child(&opt_label);
        self.free_opt_label = Some(opt_label);

        let mut b_raised = toggle("Raised (R)", None);
        b_raised.add_theme_font_size_override("font_size", 12);
        b_raised.set_tooltip_text("Raised deck (R): elevate the next road or railway over what lies below");
        b_raised.connect("pressed", &Callable::from_object_method(&me, "on_toggle_raised"));
        opt_row.add_child(&b_raised);
        self.free_raised_button = Some(b_raised);

        let mut b_deep = toggle("Deep (G)", None);
        b_deep.add_theme_font_size_override("font_size", 12);
        b_deep.set_tooltip_text("Deep plots (G): make plots along new lanes/streets twice as deep with back yards");
        b_deep.connect("pressed", &Callable::from_object_method(&me, "on_toggle_deep"));
        opt_row.add_child(&b_deep);
        self.free_deep_button = Some(b_deep);

        let mut b_tunnel = toggle("Tunnel (T)", None);
        b_tunnel.add_theme_font_size_override("font_size", 12);
        b_tunnel.set_tooltip_text("Tunnel (T): bore through hills instead of deep cuttings (rail from 1895, roads from 1920; deep cuts also tunnel automatically)");
        b_tunnel.connect("pressed", &Callable::from_object_method(&me, "on_toggle_tunnel"));
        opt_row.add_child(&b_tunnel);
        self.free_tunnel_button = Some(b_tunnel);

        // Inline compact bridge-style selector right in the same options strip (keeps drawer height slim).
        let mut br_row = HBoxContainer::new_alloc();
        br_row.add_theme_constant_override("separation", 3);
        br_row.set_alignment(godot::classes::box_container::AlignmentMode::CENTER);
        br_row.set_visible(false);
        let br_sep = godot::classes::VSeparator::new_alloc();
        br_row.add_child(&br_sep);
        let br_lbl = label("Bridge (V):", 11);
        br_row.add_child(&br_lbl);
        for (k, &bk) in era_world::net::BridgeKind::ALL.iter().enumerate() {
            let mut b = toggle(bk.short_name(), None);
            b.add_theme_font_size_override("font_size", 11);
            let call = Callable::from_object_method(&me, "on_pick_bridge").bind(&[Variant::from(k as i32)]);
            b.connect("pressed", &call);
            br_row.add_child(&b);
            self.free_bridge_buttons.push(b);
        }
        opt_row.add_child(&br_row);
        self.free_bridge_row = Some(br_row);

        for sz in 0..era_world::sizes::SIZES {
            let mut b = toggle(["Small", "Medium", "Large"][sz as usize], None);
            b.add_theme_font_size_override("font_size", 12);
            let call = Callable::from_object_method(&me, "on_pick_size").bind(&[Variant::from(sz as i32)]);
            b.connect("pressed", &call);
            opt_row.add_child(&b);
            self.free_size_buttons.push(b);
        }

        for (k, pk) in era_world::power::PLANTS.iter().enumerate() {
            let mut b = toggle(pk.short, None);
            b.add_theme_font_size_override("font_size", 12);
            b.set_tooltip_text(&format!("{}: generates {:.0} units of power (${:.0}/mo upkeep)", pk.name, pk.capacity, pk.fixed));
            let call = Callable::from_object_method(&me, "on_pick_plant").bind(&[Variant::from(k as i32)]);
            b.connect("pressed", &call);
            opt_row.add_child(&b);
            self.free_plant_buttons.push(b);
        }

        for (k, style) in [era_world::kerb::Style::Parallel, era_world::kerb::Style::Diagonal, era_world::kerb::Style::Perpendicular].into_iter().enumerate() {
            let mut b = toggle(style.name(), None);
            b.add_theme_font_size_override("font_size", 12);
            let fits = if style == era_world::kerb::Style::Parallel { "streets and wider" } else { "avenues and wider" };
            b.set_tooltip_text(&format!("{} kerb parking ({fits}): {:.0} spaces per unit", style.name(), (1.0 / style.spacing()).round()));
            let call = Callable::from_object_method(&me, "on_pick_kerb").bind(&[Variant::from(k as i32)]);
            b.connect("pressed", &call);
            opt_row.add_child(&b);
            self.free_kerb_buttons.push(b);
        }

        for (k, &pk) in era_world::parks::PARK_KINDS.iter().enumerate() {
            let short = match pk {
                Service::Park => "Plot Park",
                Service::CityPark => "City Park",
                Service::Plaza => "Plaza",
                Service::Playground => "Playground",
                Service::BallFields => "Ball Fields",
                s => s.name(),
            };
            let tip = match pk {
                Service::Park => "Plot park: click an empty plot, drag to paint, or Shift-click a whole street side".to_string(),
                k => format!("{}: {}", k.name(), era_world::parks::about(k)),
            };
            let mut b = toggle(short, None);
            b.add_theme_font_size_override("font_size", 12);
            b.set_tooltip_text(&tip);
            let call = Callable::from_object_method(&me, "on_pick_park").bind(&[Variant::from(k as i32)]);
            b.connect("pressed", &call);
            opt_row.add_child(&b);
            self.free_park_buttons.push(b);
        }

        let mut b_meters = toggle("Meters (M)", None);
        b_meters.add_theme_font_size_override("font_size", 12);
        b_meters.set_tooltip_text("Parking meters (M, from 1935): collect small revenue per occupied kerb space");
        b_meters.connect("pressed", &Callable::from_object_method(&me, "on_toggle_meters"));
        opt_row.add_child(&b_meters);
        self.free_meters_button = Some(b_meters);

        dcol.add_child(&opt_row);
        self.free_opt_row = Some(opt_row);

        drawer.add_child(&dcol);
        root.add_child(&drawer);
        self.free_drawer = Some(drawer);
    }

    /// Which tool is currently active.
    pub(crate) fn free_act_now(&self) -> FreeAct {
        if self.free_dozer {
            FreeAct::Dozer
        } else if self.free_tram {
            FreeAct::Tram
        } else if let Some(act) = self.free_line {
            act
        } else if self.free_parking {
            FreeAct::Parking
        } else if let Some(s) = self.free_service {
            FreeAct::Service(s)
        } else if let Some(z) = self.free_zone {
            FreeAct::Zone(z)
        } else if self.laying_loop() {
            FreeAct::Loop
        } else if self.laying_shed() {
            FreeAct::Shed
        } else {
            FreeAct::Way(self.free_way)
        }
    }

    /// Select any tool cleanly, resetting mutually exclusive tool flags.
    pub(crate) fn select_act(&mut self, act: FreeAct) {
        if let Some(g) = self.free.as_ref()
            && let Some(why) = lock_of(g, act)
        {
            self.synth.play(sound::Sfx::Denied);
            self.show_toast(&why);
            return;
        }
        let same_service = matches!(act, FreeAct::Service(s) if self.free_service == Some(s));
        self.free_dozer = false;
        self.free_tram = false;
        self.free_line = None;
        self.free_parking = false;
        self.free_zone = None;
        self.free_service = None;
        self.free_loop = false;
        self.free_shed = false;
        self.free_pts.clear();
        self.free_land_from = None;
        self.free_park_from = None;
        if !same_service {
            self.free_plant = None;
            self.free_size = 0;
        }
        match act {
            FreeAct::Way(w) => {
                self.free_way = w;
            }
            FreeAct::Loop => {
                self.free_way = Way::Rail;
                self.free_loop = true;
            }
            FreeAct::Shed => {
                self.free_way = Way::Rail;
                self.free_shed = true;
            }
            FreeAct::Zone(z) => {
                self.free_zone = Some(z);
            }
            FreeAct::Service(s) => {
                if s.is_landmark() {
                    self.free_landmark = s;
                }
                self.free_service = Some(s);
            }
            FreeAct::Tram => {
                self.free_tram = true;
            }
            FreeAct::Parking => {
                self.free_parking = true;
            }
            FreeAct::Dozer => {
                self.free_dozer = true;
            }
            FreeAct::Bus | FreeAct::Sewer | FreeAct::Levee | FreeAct::Land | FreeAct::RoadIn | FreeAct::Pave | FreeAct::Widen | FreeAct::Kerb | FreeAct::Level | FreeAct::Info => {
                self.free_line = Some(act);
            }
        }
        if let Some(cat) = act.category() {
            self.free_last_in_cat[cat.index()] = act;
        }
    }

    /// Return to neutral Inspect mode and close any open submenu drawer.
    pub(crate) fn select_inspect(&mut self) {
        self.free_open_cat = None;
        self.select_act(FreeAct::Info);
    }

    /// Open a category drawer (or cycle unlocked tools within it if already open).
    pub(crate) fn press_category_key(&mut self, cat: DockCat, reverse: bool) {
        let acts = category_acts(cat);
        let unlocked = |a: FreeAct| self.free.as_ref().is_none_or(|g| lock_of(g, a).is_none());
        if self.free_open_cat == Some(cat) {
            let cur = self.free_act_now();
            let pos = acts.iter().position(|&a| a == cur).unwrap_or(0);
            let n = acts.len();
            let next = (1..=n)
                .map(|step| {
                    let idx = if reverse { (pos + n - step % n) % n } else { (pos + step) % n };
                    acts[idx]
                })
                .find(|&a| unlocked(a));
            if let Some(a) = next {
                self.select_act(a);
            }
        } else {
            self.free_open_cat = Some(cat);
            let pref = self.free_last_in_cat[cat.index()];
            let pick = if unlocked(pref) { Some(pref) } else { acts.into_iter().find(|&a| unlocked(a)) };
            if let Some(a) = pick {
                self.select_act(a);
            }
        }
    }

    /// Current way-building options (raised deck, deep plots, bridge style, tunnel).
    pub(crate) fn free_way_opts(&self) -> era_world::game::WayOpts {
        era_world::game::WayOpts {
            raised: self.free_raised,
            deep: self.free_deep,
            bridge: self.free_bridge,
            tunnel: self.free_tunnel,
        }
    }

    /// Cycle through era-unlocked bridge architectures valid for the active way (`V`).
    pub(crate) fn cycle_bridge_kind(&mut self, reverse: bool) {
        let year = self.free.as_ref().map(|g| g.year()).unwrap_or(1885);
        let way = self.free_way;
        let all = era_world::net::BridgeKind::ALL;
        let cur = all.iter().position(|&k| k == self.free_bridge).unwrap_or(0);
        let n = all.len();
        for step in 1..=n {
            let idx = if reverse { (cur + n - step % n) % n } else { (cur + step) % n };
            let bk = all[idx];
            if bk.from_year() <= year && bk.allows_way(way) {
                self.on_pick_bridge(idx as i32);
                return;
            }
        }
    }

    /// Contextual `R` key: Raised for ways, Size for sized services, Plant kind for Power, Layout for Kerb.
    pub(crate) fn press_variant_key(&mut self) {
        match self.free_act_now() {
            FreeAct::Way(_) => {
                self.free_raised = !self.free_raised;
                self.show_toast(if self.free_raised {
                    "Raised deck on (R): next road or railway builds elevated"
                } else {
                    "Raised deck off (R): back to ground level"
                });
            }
            FreeAct::Service(Service::Power) => {
                let Some(g) = self.free.as_ref() else { return };
                let kinds = g.plant_kinds();
                if kinds.len() <= 1 {
                    self.show_toast("Only one power plant type is available in this era");
                    return;
                }
                let now = self.plant_kind();
                let i = kinds.iter().position(|&k| k == now).unwrap_or(0);
                let next = kinds[(i + 1) % kinds.len()];
                self.free_plant = Some(next);
                let p = era_world::power::PLANTS[next as usize];
                self.show_toast(&format!("{}: generates {:.0} units of power (R for next)", p.name, p.capacity));
            }
            FreeAct::Service(s) if era_world::parks::is_park(s) => {
                self.next_park(1);
            }
            FreeAct::Service(s) if s.sized() => {
                self.free_size = (self.free_size + 1) % era_world::sizes::SIZES;
                let (w, d) = s.footprint(self.free_size);
                self.show_toast(&format!("{}, {w:.0}×{d:.0} (R for next size)", s.name_of(self.free_size)));
            }
            FreeAct::Kerb => {
                self.free_kerb_style = self.free_kerb_style.next();
                let fits = if self.free_kerb_style == era_world::kerb::Style::Parallel { "streets and wider" } else { "avenues and wider" };
                self.show_toast(&format!(
                    "{} parking ({fits}): {:.0} spaces per unit (R for next)",
                    self.free_kerb_style.name(),
                    (1.0 / self.free_kerb_style.spacing()).round()
                ));
            }
            _ => {}
        }
    }

    /// What the tool in hand builds, for the Undo button and its message.
    pub(crate) fn tool_label(&self) -> String {
        match self.free_act_now() {
            FreeAct::Service(s) => s.name().to_string(),
            FreeAct::Zone(Some(z)) => format!("{} zoning", z.name()),
            FreeAct::Zone(None) => "unzoning".into(),
            FreeAct::Bus => "the bus line".into(),
            FreeAct::Sewer => "the sewer".into(),
            FreeAct::Levee => "the levee".into(),
            FreeAct::Land => "buying land".into(),
            FreeAct::RoadIn => "the road in".into(),
            FreeAct::Pave => "paving".into(),
            FreeAct::Widen => "widening".into(),
            FreeAct::Kerb => "the street parking".into(),
            FreeAct::Level => "levelling".into(),
            FreeAct::Info => "info".into(),
            FreeAct::Parking => "the parking lot".into(),
            FreeAct::Tram => "the streetcar track".into(),
            FreeAct::Dozer => "bulldozing".into(),
            FreeAct::Loop => "the run-round loop".into(),
            FreeAct::Shed => "the engine shed".into(),
            FreeAct::Way(w) => format!("the {}{}", if self.free_raised { "raised " } else { "" }, w.name().to_lowercase()),
        }
    }

    /// Keep the click (or drag) that just ended, if it built anything.
    pub(crate) fn undo_commit(&mut self) {
        let Some((m, what)) = self.undo_mark.take() else { return };
        let Some(step) = self.free.as_ref().and_then(|g| g.undo_step(m, &what)) else { return };
        self.undo.push(step);
        if self.undo.len() > era_world::undo::UNDO_DEPTH {
            self.undo.remove(0);
        }
        self.undo_t = 0.0;
    }

    /// Tools that can't be used yet are greyed out, the reason in their tooltips.
    /// Landmark buttons also show their live inflation-adjusted price in their tooltips.
    fn show_locks(&mut self) {
        let Some(g) = self.free.as_ref() else { return };
        let year = g.year();
        for (k, (b, act)) in self.free_buttons.iter_mut().enumerate() {
            let why = lock_of(g, *act);
            let disabled = why.is_some();
            if b.is_disabled() != disabled {
                b.set_disabled(disabled);
            }
            let base = &self.free_button_tips[k];
            let price_note = match *act {
                FreeAct::Service(s) if s.is_landmark() => {
                    let price = (s.cost() * era_world::net::price_index(year)).round();
                    let each = if s == Service::HistoricDistrict { " / plot" } else { "" };
                    format!("\nCost: {}{each}", fmt_money(price))
                }
                _ => String::new(),
            };
            let tip = match why {
                Some(w) => format!("{base}{price_note}\nLocked: {w}"),
                None => format!("{base}{price_note}"),
            };
            if b.get_tooltip_text().to_string() != tip {
                b.set_tooltip_text(&tip);
            }
        }
    }

    /// The vertical R / C / I demand bars on the bottom dock.
    fn show_demand(&mut self) {
        let d = self.free.as_ref().map(|g| g.town.stats.demand).unwrap_or_default();
        if let Some(g) = self.free.as_ref()
            && self.demand_week != Some(g.week)
        {
            self.demand_week = Some(g.week);
            for (track, note) in self.demand_tracks.iter_mut().zip(g.demand_notes()) {
                track.set_tooltip_text(&note);
            }
        }
        for (fill, v) in self.demand_fills.iter_mut().zip(d) {
            let half = DEMAND_H / 2.0;
            let h = (v.abs() * half).max(1.5);
            // Positive demand rises upward from center; negative drops downward.
            fill.set_position(Vector2::new(0.0, if v >= 0.0 { half - h } else { half }));
            fill.set_size(Vector2::new(DEMAND_W, h));
            fill.set_color(if v >= 0.0 { rgba(0.24, 0.72, 0.34, 1.0) } else { rgba(0.84, 0.30, 0.25, 1.0) });
        }
    }

    /// Update the contextual options strip inside the open drawer.
    fn sync_drawer_options(&mut self, now: FreeAct) {
        let year = self.free.as_ref().map(|g| g.year()).unwrap_or(1885);
        let plant_kinds = self.free.as_ref().map(|g| g.plant_kinds()).unwrap_or_default();
        let active_plant = self.plant_kind();
        let active_size = self.free_size;
        let active_kerb = self.free_kerb_style;
        let show_way = matches!(now, FreeAct::Way(_));
        let show_deep = matches!(now, FreeAct::Way(w) if w.is_road() && w != Way::Expressway);
        let show_sized = matches!(now, FreeAct::Service(s) if s.sized());
        let show_power = now == FreeAct::Service(Service::Power) && plant_kinds.len() > 1;
        let show_park = matches!(now, FreeAct::Service(s) if era_world::parks::is_park(s));
        let show_kerb = now == FreeAct::Kerb;
        let any = show_way || show_sized || show_power || show_park || show_kerb;

        if let Some(sep) = self.free_opt_sep.as_mut() {
            sep.set_visible(any);
        }
        if let Some(row) = self.free_opt_row.as_mut() {
            row.set_visible(any);
        }
        if let Some(lbl) = self.free_opt_label.as_mut() {
            let txt = if show_way {
                "Options:"
            } else if show_sized {
                "Size (R):"
            } else if show_power {
                "Plant (R):"
            } else if show_park {
                "Park (R):"
            } else if show_kerb {
                "Layout (R):"
            } else {
                ""
            };
            if lbl.get_text().to_string() != txt {
                lbl.set_text(txt);
            }
        }
        if let Some(b) = self.free_raised_button.as_mut() {
            b.set_visible(show_way);
            b.set_pressed_no_signal(self.free_raised);
        }
        if let Some(b) = self.free_deep_button.as_mut() {
            b.set_visible(show_deep);
            b.set_pressed_no_signal(self.free_deep);
        }
        if let Some(b) = self.free_tunnel_button.as_mut() {
            let ty = self.free_way.tunnel_year();
            let ok = year >= ty;
            b.set_visible(show_way);
            b.set_disabled(!ok);
            b.set_pressed_no_signal(self.free_tunnel && ok);
            let tip = if ok {
                "Tunnel (T): bore through moderate hills instead of cutting (steep ridges also tunnel automatically)".to_string()
            } else {
                format!("Tunnel (T): {} tunnels arrive in {ty}", if self.free_way == Way::Rail { "rail" } else { "road" })
            };
            if b.get_tooltip_text().to_string() != tip {
                b.set_tooltip_text(&tip);
            }
        }
        if let Some(row) = self.free_bridge_row.as_mut() {
            row.set_visible(show_way);
        }
        if show_way {
            let way = self.free_way;
            let active_br = self.free_bridge;
            for (k, b) in self.free_bridge_buttons.iter_mut().enumerate() {
                let bk = era_world::net::BridgeKind::ALL[k];
                let locked_year = bk.from_year() > year;
                let locked_way = !bk.allows_way(way);
                b.set_disabled(locked_year || locked_way);
                b.set_pressed_no_signal(active_br == bk);
                let tip = if bk == era_world::net::BridgeKind::Auto {
                    "Auto bridge (V): automatically picks a valid era-appropriate bridge for the crossing's length and height".to_string()
                } else {
                    let span_txt = if bk.max_span().is_finite() {
                        if bk.min_span() > 0.0 {
                            format!("{:.1}–{:.0} u span", bk.min_span(), bk.max_span())
                        } else {
                            format!("up to {:.0} u span", bk.max_span())
                        }
                    } else {
                        format!("{:.1}+ u span", bk.min_span())
                    };
                    let h_txt = if bk.max_height().is_finite() { format!("max {:.1} u high", bk.max_height()) } else { "any height".to_string() };
                    let extra = if locked_year {
                        format!(" · Unlocks in {}", bk.from_year())
                    } else if locked_way {
                        " · Roads only".to_string()
                    } else {
                        String::new()
                    };
                    format!("{} bridge ({span_txt}, {h_txt}, {:.0}% bridge cost){extra}", bk.name(), bk.cost_mult() * 100.0)
                };
                if b.get_tooltip_text().to_string() != tip {
                    b.set_tooltip_text(&tip);
                }
            }
        }
        for (sz, b) in self.free_size_buttons.iter_mut().enumerate() {
            b.set_visible(show_sized);
            if show_sized
                && let FreeAct::Service(s) = now
            {
                let (w, d) = s.footprint(sz as u8);
                let label = format!("{} ({w:.0}×{d:.0})", ["Small", "Medium", "Large"][sz]);
                if b.get_text().to_string() != label {
                    b.set_text(&label);
                }
                let tip = format!("{}, {w:.0} by {d:.0}", s.name_of(sz as u8));
                if b.get_tooltip_text().to_string() != tip {
                    b.set_tooltip_text(&tip);
                }
                b.set_pressed_no_signal(active_size == sz as u8);
            }
        }
        for (k, b) in self.free_plant_buttons.iter_mut().enumerate() {
            let vis = show_power && plant_kinds.contains(&(k as u8));
            b.set_visible(vis);
            if vis {
                b.set_pressed_no_signal(active_plant == k as u8);
            }
        }
        for (k, b) in self.free_kerb_buttons.iter_mut().enumerate() {
            b.set_visible(show_kerb);
            if show_kerb {
                let st = [era_world::kerb::Style::Parallel, era_world::kerb::Style::Diagonal, era_world::kerb::Style::Perpendicular][k];
                b.set_pressed_no_signal(active_kerb == st);
            }
        }
        for (k, b) in self.free_park_buttons.iter_mut().enumerate() {
            b.set_visible(show_park);
            if show_park {
                let pk = era_world::parks::PARK_KINDS[k];
                let locked = self.free.as_ref().and_then(|g| g.service_locked(pk));
                b.set_disabled(locked.is_some());
                b.set_pressed_no_signal(now == FreeAct::Service(pk));
                if let Some(why) = locked {
                    b.set_tooltip_text(&format!("{}: locked — {why}", pk.name()));
                }
            }
        }
        if let Some(b) = self.free_meters_button.as_mut() {
            let meters_ok = year >= era_world::kerb::METER_YEAR;
            b.set_visible(show_kerb);
            b.set_disabled(!meters_ok);
            b.set_pressed_no_signal(self.free_kerb_meters && meters_ok);
            if !meters_ok {
                b.set_tooltip_text(&format!("Parking meters arrive in {}", era_world::kerb::METER_YEAR));
            }
        }
    }

    /// Position the floating drawer cleanly right above the bottom dock and clear of the minimap.
    fn layout_drawer(&mut self) {
        let Some(mut drawer) = self.free_drawer.clone() else { return };
        if !drawer.is_visible() {
            return;
        }
        let bar_h = self.free_bar.as_ref().map(|b| b.get_size().y).unwrap_or(72.0);
        drawer.reset_size();
        drawer.set_offset(godot::builtin::Side::BOTTOM, -(bar_h + 12.0));
        // Keep clear of the minimap on narrower windows if needed.
        if let Some(vp) = self.base().get_viewport() {
            let vw = vp.get_visible_rect().size.x;
            let dw = drawer.get_size().x;
            let min_left = if vw < 1180.0 { 8.0 } else { MINIMAP_PX as f32 + 28.0 };
            let centered_left = (vw - dw) * 0.5;
            if centered_left < min_left && min_left + dw + 8.0 <= vw {
                let shift = min_left - centered_left;
                drawer.set_offset(godot::builtin::Side::LEFT, -dw * 0.5 + shift);
                drawer.set_offset(godot::builtin::Side::RIGHT, dw * 0.5 + shift);
            } else {
                drawer.set_offset(godot::builtin::Side::LEFT, -dw * 0.5);
                drawer.set_offset(godot::builtin::Side::RIGHT, dw * 0.5);
            }
        }
    }

    /// The Undo button, demand bars, and lock states (refreshed periodically).
    pub(crate) fn poll_undo_button(&mut self) {
        self.undo_t -= 0.016;
        if self.undo_t > 0.0 {
            return;
        }
        self.undo_t = 0.25;
        self.show_demand();
        self.show_locks();
        let ready = match (self.free.as_ref(), self.undo.last()) {
            (Some(g), Some(s)) if g.undo_ready(s) => Some(s.what.clone()),
            _ => None,
        };
        if let Some(b) = self.undo_button.as_mut() {
            b.set_disabled(ready.is_none());
            b.set_tooltip_text(&match ready {
                Some(w) => format!("Undo {w} (Ctrl+Z)"),
                None => format!("Nothing to undo (builds can be undone for {})", era_world::calendar::months_text(era_world::undo::UNDO_WEEKS)),
            });
        }
    }

    /// Synchronize dock button states, drawer visibility, contextual options, and speed controls.
    pub(crate) fn poll_free_ui(&mut self) {
        if self.landmarks_pending > 0 {
            self.landmarks_pending -= 1;
            if self.landmarks_pending == 0 {
                self.free_open_cat = Some(DockCat::Landmarks);
                self.select_act(FreeAct::Service(self.free_landmark));
            }
        }

        let now = self.free_act_now();
        let active_cat = now.category();

        // Click sound on tool change
        if Some(now) != self.free_act_last {
            if self.free_act_last.is_some() {
                self.synth.play(sound::Sfx::Click);
            }
            self.free_act_last = Some(now);
        }

        // Highlight active category on the dock
        for (b, cat) in self.dock_cats.iter_mut() {
            let pressed = Some(*cat) == active_cat || self.free_open_cat == Some(*cat);
            if b.is_pressed() != pressed {
                b.set_pressed_no_signal(pressed);
            }
        }

        // Highlight active tool inside drawers and direct dock buttons
        for (b, act) in self.free_buttons.iter_mut() {
            let pressed = *act == now || (*act == FreeAct::Service(Service::Park) && matches!(now, FreeAct::Service(s) if era_world::parks::is_park(s)));
            if b.is_pressed() != pressed {
                b.set_pressed_no_signal(pressed);
            }
        }

        // Show / hide the submenu drawer and its active category page
        let open_cat = self.free_open_cat;
        if let Some(d) = self.free_drawer.as_mut() {
            let show = open_cat.is_some() && self.video.is_none();
            if d.is_visible() != show {
                d.set_visible(show);
            }
        }
        if let Some(cat) = open_cat {
            for (c, page) in self.free_drawer_pages.iter_mut() {
                let want = *c == cat;
                if page.is_visible() != want {
                    page.set_visible(want);
                }
            }
            if let Some(lbl) = self.free_drawer_title.as_mut() {
                let title = if now.category() == Some(cat) {
                    format!("{}  ·  {}  —  {}", cat.name(), now.full_name(), now.hint())
                } else {
                    format!("{}  —  pick a tool", cat.name())
                };
                if lbl.get_text().to_string() != title {
                    lbl.set_text(&title);
                }
            }
            self.sync_drawer_options(now);
            self.layout_drawer();
        }

        // Speed buttons in the top bar
        let sp = self.free_speed_buttons.iter().position(|b| b.is_pressed());
        let cur = [0, 1, 3].iter().position(|&s| s == self.speed);
        if sp.is_some() && sp != self.free_speed_last {
            self.set_speed([0, 1, 3][sp.unwrap()]);
        } else if sp != cur {
            for (i, b) in self.free_speed_buttons.iter_mut().enumerate() {
                b.set_pressed_no_signal(Some(i) == cur);
            }
        }
        self.free_speed_last = [0, 1, 3].iter().position(|&s| s == self.speed);
    }

    /// Structured top-bar text segments: (date_era, treasury, metrics).
    pub(crate) fn free_top_parts(&self) -> Option<(String, String, String)> {
        let g = self.free.as_ref()?;
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let st = &g.town.stats;
        let date = format!(
            "{} {} {}  {:02}:{:02}  ·  {}",
            era_world::calendar::day_of(g.week),
            MONTHS[g.month_of_year() as usize],
            g.year(),
            self.tod as u32,
            (self.tod.fract() * 60.0) as u32 / 10 * 10,
            sentence(era_world::era::era_name_at(g.week)),
        );
        if let Some(why) = &g.credit.collapsed {
            return Some((date, format!("BANKRUPT: {why}"), String::new()));
        }
        let net = era_world::calendar::a_month(st.income - st.expenses);
        let debt = if g.debt() > 0.0 { format!(" · Bonds {}", fmt_money(g.debt())) } else { String::new() };
        let tax = if (g.res_tax() - g.biz_tax()).abs() < 0.1 {
            format!("Tax {:.0}%", g.res_tax())
        } else {
            format!("Tax {:.0}/{:.0}%", g.res_tax(), g.biz_tax())
        };
        let budget = if g.town.service_budget < 0.99 { format!(" · Svc {:.0}%", g.town.service_budget * 100.0) } else { String::new() };
        let treasury = format!("{} ({}{}){debt}  ·  {tax}{budget}", fmt_money(g.money), fmt_signed_money(net), g.money_outlook());

        let jobless = if st.pop > 0 { 100.0 * (1.0 - st.employed as f32 / st.pop as f32).max(0.0) } else { 0.0 };
        let vacant = 100.0 * g.vacancy();
        let mut metrics = format!(
            "Pop {}    Jobs {}    Jobless {jobless:.0}%    Vacant {vacant:.0}%    Commute {} min",
            fmt_int(st.pop as i64),
            fmt_int(st.jobs as i64),
            era_world::route::show_minutes(st.avg_commute),
        );
        let (_, food, matters) = g.food();
        if matters > 0.3 {
            metrics += &format!("    Food {:.0}%", food * 100.0);
        }
        let yf = g.year_f();
        if yf >= 1911.0 && yf < era_world::era::SHIFT_YEAR as f32 {
            metrics += &format!("    Motor age in {:.1} yrs", era_world::era::SHIFT_YEAR as f32 - yf);
        }
        Some((date, treasury, metrics))
    }

    /// The kind of plant the Power tool builds now.
    pub(crate) fn plant_kind(&self) -> u8 {
        let Some(g) = self.free.as_ref() else { return 0 };
        match self.free_plant {
            Some(k) if g.plant_kinds().contains(&k) => k,
            _ => g.plant_now(),
        }
    }

    pub(crate) fn say_overlay(&mut self) {
        let msg = match Overlay::LIST.iter().find(|o| o.0 == self.free_overlay) {
            Some(o) if o.1 != ' ' => format!("Overlay: {} (Alt+{}): {}", o.2, o.1, self.free_overlay.legend()),
            Some(o) => format!("Overlay: {} ({})", o.2, self.free_overlay.legend()),
            None => "Overlay off".to_string(),
        };
        self.show_toast(&msg);
    }

    pub(crate) fn free_swallow(&mut self, k: &Gd<InputEventKey>) -> bool {
        let key = k.get_keycode();
        if key == Key::Z && k.is_ctrl_pressed() {
            self.undo_last();
            return true;
        }
        if key == Key::F5 {
            self.quick_save();
            return true;
        }
        if key == Key::F9 {
            self.load_game();
            return true;
        }
        if (key == Key::ENTER || key == Key::KP_ENTER || key == Key::BACKSPACE || key == Key::G) && self.free.as_ref().is_some_and(|g| g.offers.open.is_some()) {
            if key == Key::BACKSPACE {
                self.decline_offer();
            } else if key == Key::G {
                self.show_offer_site();
            } else {
                self.accept_offer();
            }
            return true;
        }
        if key == Key::F3 || key == Key::F4 {
            if let Some(g) = free_mut!(self) {
                let b = g.adjust_service_budget(if key == Key::F3 { -1 } else { 1 });
                self.show_toast(&format!("Services' budget {:.0}%", b * 100.0));
            }
            return true;
        }
        if key == Key::F10 || key == Key::F11 {
            if let Some(g) = free_mut!(self) {
                let m = if key == Key::F10 { g.issue_bond() } else { g.repay_bond() };
                self.show_toast(&m);
            }
            return true;
        }
        if key == Key::F6 || key == Key::F7 {
            if let Some(g) = free_mut!(self) {
                g.adjust_tax(if key == Key::F6 { -1.0 } else { 1.0 });
                let msg = if (g.res_tax() - g.biz_tax()).abs() < 0.1 {
                    format!("Tax {:.0}%", g.res_tax())
                } else {
                    format!("Tax Homes {:.0}% / Biz {:.0}%", g.res_tax(), g.biz_tax())
                };
                self.show_toast(&msg);
            }
            return true;
        }
        false
    }

    /// Cycle through the unlocked kinds of park (`step` +1 forward, -1 back).
    pub(crate) fn next_park(&mut self, step: i32) {
        use era_world::parks::PARK_KINDS;
        let n = PARK_KINDS.len() as i32;
        let now = self.free_service.and_then(|s| PARK_KINDS.iter().position(|&k| k == s));
        let start = match now {
            Some(i) => i as i32 + step,
            None if step > 0 => 0,
            None => n - 1,
        };
        let open = |s: Service| self.free.as_ref().is_none_or(|g| g.service_locked(s).is_none());
        let pick = (0..n).map(|k| PARK_KINDS[(start + step * k).rem_euclid(n) as usize]).find(|&s| open(s)).unwrap_or(Service::Park);
        self.select_act(FreeAct::Service(pick));
        let what = match pick {
            Service::Park => "on plots: click an empty one, drag to paint".to_string(),
            k => era_world::parks::about(k).to_string(),
        };
        self.show_toast(&format!("{} (R: next park kind): {what}", pick.name()));
    }

    /// Take the street parking tool.
    pub(crate) fn take_kerb_tool(&mut self) {
        self.select_act(FreeAct::Kerb);
        self.free_open_cat = Some(DockCat::Roads);
    }

    /// Whether a click lays a run-round loop.
    pub(crate) fn laying_loop(&self) -> bool {
        self.free_loop && self.free_way == Way::Rail && self.free_service.is_none() && self.free_zone.is_none() && self.free_line.is_none() && !self.free_parking && !self.free_tram && !self.free_dozer
    }

    /// Whether a click builds an engine shed.
    pub(crate) fn laying_shed(&self) -> bool {
        self.free_shed && self.free_way == Way::Rail && self.free_service.is_none() && self.free_zone.is_none() && self.free_line.is_none() && !self.free_parking && !self.free_tram && !self.free_dozer
    }
}

#[godot_api(secondary)]
impl EraCity {
    /// Click on one of the 7 main bottom-dock category buttons.
    #[func]
    pub fn on_dock_cat(&mut self, idx: i32) {
        let Some(&cat) = DockCat::ALL.get(idx as usize) else { return };
        if self.free_open_cat == Some(cat) {
            self.free_open_cat = None;
        } else {
            self.free_open_cat = Some(cat);
            let pref = self.free_last_in_cat[cat.index()];
            let unlocked = |a: FreeAct| self.free.as_ref().is_none_or(|g| lock_of(g, a).is_none());
            let pick = if unlocked(pref) { Some(pref) } else { category_acts(cat).into_iter().find(|&a| unlocked(a)) };
            if let Some(a) = pick {
                self.select_act(a);
            }
        }
    }

    /// Click on a tool button inside a drawer or a direct dock button (Inspect / Bulldoze).
    #[func]
    pub fn on_tool_btn(&mut self, idx: i32) {
        let Some(&(_, act)) = self.free_buttons.get(idx as usize) else { return };
        let cur = self.free_act_now();
        if act == FreeAct::Info || act == FreeAct::Dozer {
            self.free_open_cat = None;
            if cur == act && act == FreeAct::Dozer {
                self.select_act(FreeAct::Info);
            } else {
                self.select_act(act);
            }
            return;
        }
        if cur == act || (act == FreeAct::Service(Service::Park) && matches!(cur, FreeAct::Service(s) if era_world::parks::is_park(s))) {
            // Clicking an already-selected sized service cycles its size; Parks cycles park kind.
            if act == FreeAct::Service(Service::Park) {
                self.next_park(1);
            } else if let FreeAct::Service(s) = act
                && s.sized()
            {
                self.free_size = (self.free_size + 1) % era_world::sizes::SIZES;
                let (w, d) = s.footprint(self.free_size);
                self.show_toast(&format!("{}, {w:.0}×{d:.0} (R for next size)", s.name_of(self.free_size)));
            }
        } else {
            self.select_act(act);
        }
    }

    #[func]
    pub fn on_close_drawer(&mut self) {
        self.free_open_cat = None;
    }

    #[func]
    pub fn on_toggle_raised(&mut self) {
        self.free_raised = !self.free_raised;
    }

    #[func]
    pub fn on_toggle_deep(&mut self) {
        self.free_deep = !self.free_deep;
    }

    #[func]
    pub fn on_toggle_tunnel(&mut self) {
        let ty = self.free_way.tunnel_year();
        if self.free.as_ref().is_some_and(|g| g.year() < ty) {
            let kind = if self.free_way == Way::Rail { "Rail" } else { "Road" };
            self.show_toast(&format!("{kind} tunnels arrive in {ty}"));
            return;
        }
        self.free_tunnel = !self.free_tunnel;
        self.show_toast(if self.free_tunnel {
            "Tunnel preference on (T): bore through moderate hills instead of cutting"
        } else {
            "Tunnel preference off (T): steep ridges still tunnel automatically"
        });
    }

    #[func]
    pub fn on_pick_bridge(&mut self, idx: i32) {
        let Some(&bk) = era_world::net::BridgeKind::ALL.get(idx as usize) else { return };
        let year = self.free.as_ref().map(|g| g.year()).unwrap_or(1885);
        if bk.from_year() > year {
            self.show_toast(&format!("{} bridges arrive in {}", bk.name(), bk.from_year()));
            return;
        }
        if !bk.allows_way(self.free_way) {
            self.show_toast(&format!("{} bridges carry roads only", bk.name()));
            return;
        }
        self.free_bridge = bk;
        if bk == era_world::net::BridgeKind::Auto {
            self.show_toast("Bridge style: Auto (V cycles styles)");
        } else {
            let span_txt = if bk.max_span().is_finite() { format!("max {:.0}u", bk.max_span()) } else { "unlimited span".to_string() };
            let h_txt = if bk.max_height().is_finite() { format!("max {:.1}h", bk.max_height()) } else { "any height".to_string() };
            self.show_toast(&format!("Bridge style: {} ({span_txt}, {h_txt}) · V cycles", bk.name()));
        }
    }

    #[func]
    pub fn on_pick_size(&mut self, sz: i32) {
        self.free_size = (sz as u8).min(era_world::sizes::SIZES - 1);
        if let Some(s) = self.free_service
            && s.sized()
        {
            let (w, d) = s.footprint(self.free_size);
            self.show_toast(&format!("{}, {w:.0}×{d:.0}", s.name_of(self.free_size)));
        }
    }

    #[func]
    pub fn on_pick_plant(&mut self, kind: i32) {
        let k = kind as u8;
        if self.free.as_ref().is_some_and(|g| g.plant_kinds().contains(&k)) {
            self.free_plant = Some(k);
            let p = era_world::power::PLANTS[k as usize];
            self.show_toast(&format!("{}: generates {:.0} units of power", p.name, p.capacity));
        }
    }

    #[func]
    pub fn on_pick_park(&mut self, idx: i32) {
        if let Some(&pk) = era_world::parks::PARK_KINDS.get(idx as usize) {
            self.select_act(FreeAct::Service(pk));
        }
    }

    #[func]
    pub fn on_pick_kerb(&mut self, idx: i32) {
        self.free_kerb_style = match idx {
            1 => era_world::kerb::Style::Diagonal,
            2 => era_world::kerb::Style::Perpendicular,
            _ => era_world::kerb::Style::Parallel,
        };
    }

    #[func]
    pub fn on_toggle_meters(&mut self) {
        if self.free.as_ref().is_some_and(|g| g.year() < era_world::kerb::METER_YEAR) {
            self.show_toast(&format!("Parking meters arrive in {}", era_world::kerb::METER_YEAR));
            return;
        }
        self.free_kerb_meters = !self.free_kerb_meters;
    }

    #[func]
    pub fn open_pause_menu(&mut self) {
        if self.menu_open() {
            if self.in_game {
                self.menu_resume();
            }
        } else {
            self.show_menu(true);
        }
    }

    #[func]
    pub fn clear_overlay(&mut self) {
        self.free_overlay = Overlay::None;
        for (head, grid) in self.overlay_groups.iter_mut() {
            head.set_pressed_no_signal(false);
            grid.set_visible(false);
        }
    }

    /// Ctrl+Z / the Undo button: take back the last build.
    #[func]
    pub fn undo_last(&mut self) {
        let Some(step) = self.undo.pop() else {
            self.synth.play(sound::Sfx::Denied);
            self.show_toast(&format!("Nothing to undo (builds can be undone for {})", era_world::calendar::months_text(era_world::undo::UNDO_WEEKS)));
            return;
        };
        let Some(g) = free_mut!(self) else { return };
        match g.undo(step) {
            Ok(msg) => {
                self.synth.play(sound::Sfx::Cash);
                // (What it puts back is just there again.)
                self.free_rise.settle();
                self.free_drawn = None;
                self.free_ground = None;
                self.lots_for = None;
                self.free_overlay_key = None;
                self.minimap_key = None;
                self.free_pts.clear();
                self.show_toast(&msg);
            }
            Err(e) => {
                self.undo.clear();
                self.synth.play(sound::Sfx::Denied);
                self.show_toast(&e);
            }
        }
        self.undo_t = 0.0;
    }
}
