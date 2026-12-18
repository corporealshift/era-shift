//! The toolbar (ways, raised, zones, services, lines, land, bulldoze,
//! speed) and the top bar's line. Saving is in `saves_ui.rs`.

use super::*;
use era_world::net::Way;
use era_world::plots::Zone;
use era_world::services::Service;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum FreeAct {
    Way(Way),
    Zone(Option<Zone>),
    Service(Service),
    /// The landmarks' picker (the tool is then `Service(landmark)`).
    Landmark,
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
    /// What a building is and how it's doing (a card, not a change).
    Info,
}

/// The toolbar, in groups: (caption, [(label, act, tooltip)]).
fn groups() -> Vec<(&'static str, Vec<(String, FreeAct, String)>)> {
    let short = |w: Way| match w {
        Way::Lane => "Lane",
        Way::Boulevard => "Blvd.",
        Way::Rail => "Rail",
        w => w.name(),
    };
    let ways = Way::ALL
        .iter()
        .enumerate()
        .map(|(k, &w)| (format!("{} {}", k + 1, short(w)), FreeAct::Way(w), format!("{} ({}): click to start, click again to end; shift-click puts a bend in", w.name(), k + 1)))
        .collect();
    let zone = |key: &str, name: &str, z: Option<Zone>| (format!("{key} {name}"), FreeAct::Zone(z), format!("{name} ({key}): click a plot, drag to paint plots, shift-click a whole side of the street"));
    let zones = vec![
        zone("7", "Homes", Some(Zone::Res)),
        zone("8", "Shops", Some(Zone::Com)),
        zone("9", "Mills", Some(Zone::Ind)),
        zone("0", "Farms", Some(Zone::Farm)),
        zone("U", "Unzone", None),
        ("P Parking".to_string(), FreeAct::Parking, "Parking (P): make a plot a parking lot for the workplaces near it (the motor age)".to_string()),
    ];
    let services = Service::ALL
        .iter()
        .map(|&s| {
            let label = match s {
                Service::Depot => "Depot",
                Service::Waterworks => "Water",
                Service::SewageWorks => "Sewage",
                Service::GrainElevator => "Elevator",
                Service::Mall => "Mall",
                Service::Power => "Power",
                Service::Airport => "Airport",
                Service::Airfield => "Airfield",
                Service::Garage => "Garage",
                Service::Park => "Parks",
                s => s.name().trim_end_matches(" station"),
            };
            let key = service_key(s).map(|k| k.1).unwrap_or("");
            let what = match s {
                Service::Port => "click beside a street along the shore: ships carry the goods of mills near it, and bring the town in",
                Service::College => "click beside a road: it draws newcomers and lifts the streets around it",
                Service::Depot => "click beside the railway: it stands along the track, its platform on the line; goods ship from it, and a street to its front lets people into town",
                Service::GrandStation => "click beside the railway (3 by 2): its train shed opens onto the line; a street to its front brings the people in",
                Service::Park => "pick it again (or N again) for the next kind, Shift+N back: a park on plots (click an empty plot, drag to paint, shift-click a whole side of the street); then dragged out from beside a road over open ground or whole blocks, roads inside closing at its edge, a city park (lawns, paths, groves, a pond when big, up to a kilometre a side), a plaza (draws shoppers to the shops round it), a playground (lifts the homes near it), ball fields (lift homes further off)",
                Service::Airport => "click beside a road with room for its runway (8 by 2, levelled): planes bring visitors and business, who want shops and pay landing fees; the runway's noise puts homes off. It pays its way in a big town once air travel grows; its tool again brings it up to date",
                Service::Airfield => "click beside a road (4 by 1): light planes, and homes near it like the fly-in life",
                Service::Power => "click beside a road: its lines carry power to the buildings they reach, and the town sells it. E again chooses another kind of plant; on the electric company's plant, buy it out",
                Service::Garage => "click beside a road (2 by 2): from 1918 a tall building's people need somewhere to park, and builders stop at 6 floors without it. It holds 400 cars for the buildings within 6 units, and full, its fees pay most of its upkeep",
                _ => "click beside a road",
            };
            let mend = if era_world::parks::is_area(s) { "" } else { " On one of its own kind, bring it up to date" };
            (format!("{} {label}", key.replace("Shift+", "^")), FreeAct::Service(s), format!("{} ({key}; B goes through the services): {what}.{}{mend}", s.name(), if s.sized() { " Pick it again for a bigger size." } else { "" }))
        })
        .collect();
    let one = |label: &str, act: FreeAct, tip: &str| (label.to_string(), act, tip.to_string());
    vec![
        ("Build", ways),
        ("Zone", zones),
        ("Services (B)", services),
        (
            "Landmarks",
            vec![one(
                "Landmarks",
                FreeAct::Landmark,
                "Landmarks (Shift+B goes through them): a grand station, a courthouse, a water tower, an opera house, a museum, a movie palace, a county fairground, a sanatorium, a drive-in, a stadium, a lighthouse, a historic district. Click to choose one. Each draws people and lifts the streets around it, more in some eras than others",
            )],
        ),
        (
            "Lines",
            vec![
                one("T Tram", FreeAct::Tram, "Streetcar track (T) along a road; again on it, take it up"),
                one("^T Bus", FreeAct::Bus, "Bus line (Shift+T) along a paved road from 1925; again on it, end it"),
                one("Y Sewer", FreeAct::Sewer, "Sewer (Y) under a road; on one with a sewer, digs it up"),
                one("L Levee", FreeAct::Levee, "Levee (L) along a bank: click, then click where it ends"),
            ],
        ),
        (
            "Roads and land",
            vec![
                one("W Widen", FreeAct::Widen, "Widen (W) a road: a lane to a street, a street to an avenue, an avenue to a boulevard"),
                one("J Pave", FreeAct::Pave, "Pave (J) a street to the era's surface"),
                one(
                    "^P Kerb",
                    FreeAct::Kerb,
                    "Street parking (Shift+P), from 1915: click a side of a street to park it, shift-click for both sides; click it again to take it up. Shift+P again chooses parallel, diagonal or perpendicular (the last two on avenues and wider); M puts meters on it from 1935. Parked cars ease \"no room for cars\" for the homes and shops along it, but take road space: the road carries fewer cars before it slows",
                ),
                one("K Land", FreeAct::Land, "Buy land (K): drag out a rectangle touching the town's land"),
                one(
                    "Road in",
                    FreeAct::RoadIn,
                    "Road in: ask the county for another road in from the map's edge, a second from 1915 once the town has 1,500 people, a third from 1950 at 4,000. Click on the edge of the town's land, 15 units or more from the other roads in: the county lays a lane straight in to it, the town pays a quarter, and it opens a year on (longer with a bridge). Join your streets to it; lorries leave by whichever road in is quicker",
                ),
                one(
                    "= Level",
                    FreeAct::Level,
                    "Level (=) the ground: drag over it to flatten it to the height where the drag starts, on the town's own land. Not under buildings, services or ways, nor in the water. The earth moved is paid for, dearer in later eras",
                ),
            ],
        ),
        ("Clear", vec![one("X Bulldoze", FreeAct::Dozer, "Bulldoze (X), on the town's own land")]),
        (
            "Look",
            vec![one(
                "- Info",
                FreeAct::Info,
                "Info (-): click a building, a service or a plot to see how it's doing and what's wrong with it: its staff and why it's short of them, its jobs or residents, power, upkeep. Click a road for its traffic, speed and what's queuing on it",
            )],
        ),
    ]
}

/// Each service's own key, and how it's written.
pub(crate) fn service_key(s: Service) -> Option<(Key, &'static str)> {
    Some(match s {
        Service::Police => (Key::Z, "Z"),
        Service::Fire => (Key::F, "F"),
        Service::School => (Key::C, "C"),
        Service::College => (Key::V, "V"),
        Service::Park => (Key::N, "N"),
        // (With Shift; `service_of_key` finds the plot park first.)
        Service::Hospital => (Key::M, "M"),
        Service::Depot => (Key::D, "D"),
        Service::Port => (Key::Q, "Q"),
        Service::Waterworks => (Key::G, "G"),
        Service::SewageWorks => (Key::APOSTROPHE, "'"),
        Service::GrainElevator => (Key::SLASH, "/"),
        Service::Mall => (Key::S, "S"),
        Service::Power => (Key::E, "E"),
        Service::Airport => (Key::A, "A"),
        Service::Airfield => (Key::I, "I"),
        _ => return None,
    })
}

/// The service a key picks.
pub(crate) fn service_of_key(key: Key) -> Option<Service> {
    Service::ALL.into_iter().find(|&s| service_key(s).is_some_and(|k| k.0 == key))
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
            // Landmarks that come by offer, never from the toolbar.
            Service::SteelWorks | Service::RailYard | Service::Asylum | Service::Fairground => MILLS,
        },
        FreeAct::Landmark => LANDMARK,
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

/// A service's icon (for the landmarks' menu).
pub(crate) fn service_icon(s: Service) -> usize {
    icon_of(FreeAct::Service(s))
}

/// Why a tool can't be used yet, if it can't.
fn lock_of(g: &era_world::game::Game, act: FreeAct) -> Option<String> {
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

/// Width of a demand meter's track.
const DEMAND_W: f32 = 30.0;

impl EraCity {
    pub(crate) fn build_free_ui(&mut self, root: &mut Gd<Control>) {
        let mut bar = PanelContainer::new_alloc();
        bar.set_anchors_preset(LayoutPreset::BOTTOM_WIDE);
        bar.set_v_grow_direction(GrowDirection::BEGIN);
        // Groups wrap onto a second row in a window too narrow for them.
        let mut row = godot::classes::HFlowContainer::new_alloc();
        row.add_theme_constant_override("h_separation", 3);
        let group = ButtonGroup::new_gd();
        for (g, (title, members)) in groups().into_iter().enumerate() {
            if g > 0 {
                row.add_child(&godot::classes::VSeparator::new_alloc());
            }
            let mut col = VBoxContainer::new_alloc();
            col.add_theme_constant_override("separation", 1);
            let mut cap = label(title, 11);
            cap.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            if title == "Zone" {
                // The demand meter: what the town wants zoned next.
                let mut head = HBoxContainer::new_alloc();
                head.set_alignment(godot::classes::box_container::AlignmentMode::CENTER);
                head.add_theme_constant_override("separation", 4);
                cap.set_text("Wanted:");
                head.add_child(&cap);
                for name in ["Homes", "Shops", "Mills"] {
                    head.add_child(&label(name, 10));
                    let mut track = godot::classes::ColorRect::new_alloc();
                    track.set_custom_minimum_size(Vector2::new(DEMAND_W, 9.0));
                    track.set_color(rgba(0.0, 0.0, 0.0, 0.18));
                    track.set_v_size_flags(godot::classes::control::SizeFlags::SHRINK_CENTER);
                    track.set_tooltip_text(&format!("{name}: green, the town wants more plots zoned; red, enough are waiting"));
                    let mut fill = godot::classes::ColorRect::new_alloc();
                    fill.set_mouse_filter(MouseFilter::IGNORE);
                    track.add_child(&fill);
                    let mut mid = godot::classes::ColorRect::new_alloc();
                    mid.set_mouse_filter(MouseFilter::IGNORE);
                    mid.set_color(rgba(0.0, 0.0, 0.0, 0.5));
                    mid.set_position(Vector2::new(DEMAND_W / 2.0 - 0.5, 0.0));
                    mid.set_size(Vector2::new(1.0, 9.0));
                    track.add_child(&mid);
                    head.add_child(&track);
                    self.demand_tracks.push(track);
                    self.demand_fills.push(fill);
                }
                col.add_child(&head);
            } else {
                col.add_child(&cap);
            }
            let mut r = HBoxContainer::new_alloc();
            r.add_theme_constant_override("separation", 2);
            for (text, act, tip) in members {
                let mut b = toggle(&text, Some(&group));
                b.add_theme_font_size_override("font_size", 12);
                b.set_button_icon(&tool_icon(icon_of(act)));
                b.set_icon_alignment(godot::global::HorizontalAlignment::CENTER);
                b.set_vertical_icon_alignment(godot::global::VerticalAlignment::TOP);
                b.set_tooltip_text(&tip);
                r.add_child(&b);
                self.free_button_tips.push(tip);
                self.free_button_texts.push(text);
                self.free_buttons.push((b, act));
            }
            if g == 0 {
                let mut b = toggle("R Raised", None);
                b.add_theme_font_size_override("font_size", 12);
                b.set_button_icon(&tool_icon(crate::icons::RAISED));
                b.set_icon_alignment(godot::global::HorizontalAlignment::CENTER);
                b.set_vertical_icon_alignment(godot::global::VerticalAlignment::TOP);
                b.set_tooltip_text("Raised (R): the next ways go up on a deck, over what's below");
                r.add_child(&b);
                self.free_raised_button = Some(b);
                let mut b = toggle("Deep plots", None);
                b.add_theme_font_size_override("font_size", 12);
                b.set_button_icon(&tool_icon(crate::icons::DEEP));
                b.set_icon_alignment(godot::global::HorizontalAlignment::CENTER);
                b.set_vertical_icon_alignment(godot::global::VerticalAlignment::TOP);
                b.set_tooltip_text("Deep plots (Shift+D): the next roads' plots run twice as deep, a yard behind each building, for a suburban lane. Off: a building deep, for a downtown street");
                r.add_child(&b);
                self.free_deep_button = Some(b);
                let mut b = toggle("Loop", None);
                b.add_theme_font_size_override("font_size", 12);
                b.set_button_icon(&tool_icon(crate::icons::LOOP));
                b.set_icon_alignment(godot::global::HorizontalAlignment::CENTER);
                b.set_vertical_icon_alignment(godot::global::VerticalAlignment::TOP);
                b.set_tooltip_text(&format!("Run-round loop (Shift+L): click near the end of a railway line, on the side it should go, to lay a second track beside its last {:.0} units. A train stops with its cars clear of it, and its engine runs round them on the loop and pulls them back out", era_world::loops::loop_length()));
                r.add_child(&b);
                self.free_loop_button = Some(b);
                let mut b = toggle("Shed", None);
                b.add_theme_font_size_override("font_size", 12);
                b.set_button_icon(&tool_icon(crate::icons::SHED));
                b.set_icon_alignment(godot::global::HorizontalAlignment::CENTER);
                b.set_vertical_icon_alignment(godot::global::VerticalAlignment::TOP);
                b.set_tooltip_text(&format!("Engine shed (Shift+E): click near the end of a railway line to build one over its last {:.0} units. A train runs in and the doors shut behind it; inside, its engine is turned and put on the other end, and it comes out engine first", era_world::loops::SHED_LEN));
                r.add_child(&b);
                self.free_shed_button = Some(b);
            }
            col.add_child(&r);
            row.add_child(&col);
        }
        row.add_child(&godot::classes::VSeparator::new_alloc());
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 1);
        let mut cap = label("Time", 11);
        cap.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        col.add_child(&cap);
        let mut r = HBoxContainer::new_alloc();
        let sg = ButtonGroup::new_gd();
        for (t, tip) in [("Pause", "Pause (Space)"), ("1x", "Half a month in 4.5 seconds ([)"), ("3x", "Three times as fast (])")] {
            let mut b = toggle(t, Some(&sg));
            b.set_tooltip_text(tip);
            r.add_child(&b);
            self.free_speed_buttons.push(b);
        }
        col.add_child(&r);
        row.add_child(&col);
        bar.add_child(&row);
        root.add_child(&bar);
        self.free_bar = Some(bar);
        let mut menu = godot::classes::PopupMenu::new_alloc();
        menu.add_theme_font_size_override("font_size", 14);
        let me = self.to_gd();
        menu.connect("id_pressed", &Callable::from_object_method(&me, "pick_landmark"));
        root.add_child(&menu);
        self.landmark_menu = Some(menu);
    }

    fn free_act_now(&self) -> Option<FreeAct> {
        if self.free_dozer {
            Some(FreeAct::Dozer)
        } else if self.free_tram {
            Some(FreeAct::Tram)
        } else if matches!(self.free_line, Some(FreeAct::Bus | FreeAct::Sewer | FreeAct::Levee)) {
            self.free_line
        } else if self.free_parking {
            Some(FreeAct::Parking)
        } else if matches!(self.free_line, Some(FreeAct::Land | FreeAct::RoadIn | FreeAct::Pave | FreeAct::Widen | FreeAct::Kerb | FreeAct::Level | FreeAct::Info)) {
            self.free_line
        } else if let Some(s) = self.free_service {
            Some(FreeAct::Service(s))
        } else if let Some(z) = self.free_zone {
            Some(FreeAct::Zone(z))
        } else {
            Some(FreeAct::Way(self.free_way))
        }
    }

    /// What the tool in hand builds, for the Undo button and its message.
    pub(crate) fn tool_label(&self) -> String {
        if let Some(s) = self.free_service {
            return s.name().to_string();
        }
        if let Some(z) = self.free_zone {
            return match z {
                Some(z) => format!("{} zoning", z.name()),
                None => "unzoning".into(),
            };
        }
        match self.free_line {
            Some(FreeAct::Bus) => return "the bus line".into(),
            Some(FreeAct::Sewer) => return "the sewer".into(),
            Some(FreeAct::Levee) => return "the levee".into(),
            Some(FreeAct::Land) => return "buying land".into(),
            Some(FreeAct::RoadIn) => return "the road in".into(),
            Some(FreeAct::Pave) => return "paving".into(),
            Some(FreeAct::Widen) => return "widening".into(),
            Some(FreeAct::Kerb) => return "the street parking".into(),
            Some(FreeAct::Level) => return "levelling".into(),
            Some(FreeAct::Info) => return "info".into(),
            _ => {}
        }
        if self.free_parking {
            "the parking lot".into()
        } else if self.free_tram {
            "the streetcar track".into()
        } else if self.free_dozer {
            "bulldozing".into()
        } else {
            format!("the {}{}", if self.free_raised { "raised " } else { "" }, self.free_way.name().to_lowercase())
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

    /// Tools that can't be used yet are greyed out, the reason in their
    /// tooltips (their keys still pick them, and a click says why).
    fn show_locks(&mut self) {
        let Some(g) = self.free.as_ref() else { return };
        for (k, (b, act)) in self.free_buttons.iter_mut().enumerate() {
            let why = lock_of(g, *act);
            if b.is_disabled() != why.is_some() {
                b.set_disabled(why.is_some());
                let tip = &self.free_button_tips[k];
                b.set_tooltip_text(&match why {
                    Some(w) => format!("{tip}\n{w}"),
                    None => tip.clone(),
                });
            }
        }
    }

    /// The demand meter: what the town wants zoned next, from last week,
    /// and in each bar's tooltip what it comes from and what holds the
    /// town back.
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
            let half = DEMAND_W / 2.0;
            let w = (v.abs() * half).max(1.0);
            fill.set_position(Vector2::new(if v >= 0.0 { half } else { half - w }, 0.0));
            fill.set_size(Vector2::new(w, 9.0));
            fill.set_color(if v >= 0.0 { rgba(0.25, 0.62, 0.3, 1.0) } else { rgba(0.78, 0.3, 0.25, 1.0) });
        }
    }

    /// A toolbar too wide for the window shows only each tool's key under
    /// its icon (the names are in the tooltips), and takes the names back
    /// when there's room again. Narrower still, its groups wrap.
    fn fit_toolbar(&mut self) {
        let Some(bar) = self.free_bar.as_ref() else { return };
        let Some(vp) = self.base().get_viewport() else { return };
        let room = vp.get_visible_rect().size.x;
        // Its width on one row: the groups side by side.
        let need = bar
            .get_child(0)
            .map(|row| {
                let kids: Vec<f32> = row.get_children().iter_shared().filter_map(|c| c.try_cast::<Control>().ok()).map(|c| c.get_combined_minimum_size().x).collect();
                kids.iter().sum::<f32>() + 3.0 * kids.len().saturating_sub(1) as f32 + 16.0
            })
            .unwrap_or(0.0);
        let compact = match self.free_bar_full {
            // Labelled: drop them when it no longer fits.
            None if need > room => {
                self.free_bar_full = Some(need);
                true
            }
            None => false,
            // Compact: labels back once the labelled width fits.
            Some(full) if full <= room => {
                self.free_bar_full = None;
                false
            }
            Some(_) => true,
        };
        // Compact: the key under each icon (the services have none).
        for (k, (b, _)) in self.free_buttons.iter_mut().enumerate() {
            let full = self.free_button_texts[k].as_str();
            let want = if !compact {
                full
            } else {
                match full.split_once(' ') {
                    Some((key, _)) if key.chars().count() <= 2 => key,
                    _ => "",
                }
            };
            if b.get_text().to_string() != want {
                b.set_text(want);
            }
        }
        if let Some(b) = self.free_raised_button.as_mut() {
            let want = if compact { "R" } else { "R Raised" };
            if b.get_text().to_string() != want {
                b.set_text(want);
            }
        }
        if let Some(b) = self.free_deep_button.as_mut() {
            let want = if compact { "Deep" } else { "Deep plots" };
            if b.get_text().to_string() != want {
                b.set_text(want);
            }
        }
    }

    /// The Undo button: what it would take back, a few times a second.
    pub(crate) fn poll_undo_button(&mut self) {
        self.undo_t -= 0.016;
        if self.undo_t > 0.0 {
            return;
        }
        self.undo_t = 0.4;
        self.show_demand();
        self.fit_toolbar();
        self.show_locks();
        let ready = match (self.free.as_ref(), self.undo.last()) {
            (Some(g), Some(s)) if g.undo_ready(s) => Some(s.what.clone()),
            _ => None,
        };
        if let Some(b) = self.undo_button.as_mut() {
            b.set_disabled(ready.is_none());
            b.set_tooltip_text(&match ready {
                Some(w) => format!("Undo {w}"),
                None => format!("Nothing to undo (builds can be undone for {})", era_world::calendar::months_text(era_world::undo::UNDO_WEEKS)),
            });
        }
    }

    /// The Parks tool: the next kind of park (`step` 1), or the one before
    /// (-1), round and round; kinds not yet open are passed over. Out of
    /// the tool, N takes the park on plots and Shift+N the last kind.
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
        self.free_service = Some(pick);
        self.free_park_from = None;
        self.free_size = 0;
        self.free_plant = None;
        self.free_zone = None;
        self.free_dozer = false;
        self.free_tram = false;
        self.free_line = None;
        self.free_parking = false;
        self.free_pts.clear();
        let what = match pick {
            Service::Park => "on plots: click an empty one, drag to paint".to_string(),
            k => era_world::parks::about(k).to_string(),
        };
        self.show_toast(&format!("{} (N: the next kind of park): {what}", pick.name()));
    }

    /// Follow the free toolbar (clicked) and keep it showing the tool and
    /// speed chosen by keys.
    pub(crate) fn poll_free_ui(&mut self) {
        if self.landmarks_pending > 0 {
            self.landmarks_pending -= 1;
            if self.landmarks_pending == 0 {
                self.open_landmarks();
                self.pick_landmark_kind(self.free_landmark);
            }
        }
        let pressed = self.free_buttons.iter().position(|(b, _)| b.is_pressed());
        if pressed.is_some() && pressed != self.free_button_last && self.free_buttons[pressed.unwrap()].1 == FreeAct::Landmark {
            // The picker: the last landmark is in hand meanwhile.
            self.open_landmarks();
            self.pick_landmark_kind(self.free_landmark);
        } else if pressed.is_some() && pressed != self.free_button_last {
            let act = self.free_buttons[pressed.unwrap()].1;
            self.free_dozer = act == FreeAct::Dozer;
            self.free_tram = act == FreeAct::Tram;
            self.free_line = matches!(act, FreeAct::Bus | FreeAct::Sewer | FreeAct::Levee | FreeAct::Land | FreeAct::RoadIn | FreeAct::Pave | FreeAct::Widen | FreeAct::Kerb | FreeAct::Level | FreeAct::Info).then_some(act);
            self.free_parking = act == FreeAct::Parking;
            self.free_zone = if let FreeAct::Zone(z) = act { Some(z) } else { None };
            self.free_service = if let FreeAct::Service(s) = act { Some(s) } else { None };
            self.free_plant = None;
            self.free_size = 0;
            if let FreeAct::Way(w) = act {
                self.free_way = w;
            }
            // (Loops and sheds are laid with the railway in hand.)
            if act != FreeAct::Way(era_world::net::Way::Rail) {
                self.free_loop = false;
                self.free_shed = false;
            }
            self.free_pts.clear();
        } else if pressed.is_none() && self.free_button_last.map(|k| self.free_buttons[k].1) == Some(FreeAct::Service(Service::Park)) {
            // The Parks button clicked again: the next kind of park (Kyle:
            // "one button that cycles through them").
            self.next_park(1);
        } else if pressed.is_none()
            && let Some(FreeAct::Service(s)) = self.free_button_last.map(|k| self.free_buttons[k].1)
            && s.sized()
        {
            // The same button clicked again: the next size.
            self.step_size(s);
        }
        let now = self.free_act_now();
        let shown = match now {
            Some(FreeAct::Service(s)) if s.is_landmark() => Some(FreeAct::Landmark),
            Some(FreeAct::Service(s)) if era_world::parks::is_park(s) => Some(FreeAct::Service(Service::Park)),
            n => n,
        };
        let want = self.free_buttons.iter().position(|(_, a)| Some(*a) == shown);
        if want != pressed {
            for (i, (b, _)) in self.free_buttons.iter_mut().enumerate() {
                b.set_pressed_no_signal(Some(i) == want);
            }
        }
        self.free_button_last = want;
        // Picking a tool (a button or a key) clicks.
        if now != self.free_act_last {
            if self.free_act_last.is_some() {
                self.synth.play(sound::Sfx::Click);
            }
            self.free_act_last = now;
        }
        if let Some(b) = self.free_raised_button.as_mut() {
            if b.is_pressed() != self.free_raised_last {
                self.free_raised = b.is_pressed();
            } else if b.is_pressed() != self.free_raised {
                b.set_pressed_no_signal(self.free_raised);
            }
            self.free_raised_last = self.free_raised;
        }
        if let Some(b) = self.free_deep_button.as_mut() {
            if b.is_pressed() != self.free_deep_last {
                self.free_deep = b.is_pressed();
            } else if b.is_pressed() != self.free_deep {
                b.set_pressed_no_signal(self.free_deep);
            }
            self.free_deep_last = self.free_deep;
        }
        let mut loop_on = false;
        if let Some(b) = self.free_loop_button.as_mut() {
            if b.is_pressed() != self.free_loop_last {
                self.free_loop = b.is_pressed();
                loop_on = self.free_loop;
            } else if b.is_pressed() != self.free_loop {
                b.set_pressed_no_signal(self.free_loop);
            }
            self.free_loop_last = self.free_loop;
        }
        let mut shed_on = false;
        if let Some(b) = self.free_shed_button.as_mut() {
            if b.is_pressed() != self.free_shed_last {
                self.free_shed = b.is_pressed();
                shed_on = self.free_shed;
            } else if b.is_pressed() != self.free_shed {
                b.set_pressed_no_signal(self.free_shed);
            }
            self.free_shed_last = self.free_shed;
        }
        // (One end-of-line tool at a time: the other's button goes up
        // next time round.)
        if loop_on {
            self.free_shed = false;
            self.take_loop_tool();
        }
        if shed_on {
            self.free_loop = false;
            self.take_loop_tool();
        }
        let sp = self.free_speed_buttons.iter().position(|b| b.is_pressed());
        let cur = [0, 1, 3].iter().position(|&s| s == self.speed);
        if sp.is_some() && sp != self.free_speed_last {
            self.speed = [0, 1, 3][sp.unwrap()];
        } else if sp != cur {
            for (i, b) in self.free_speed_buttons.iter_mut().enumerate() {
                b.set_pressed_no_signal(Some(i) == cur);
            }
        }
        self.free_speed_last = [0, 1, 3].iter().position(|&s| s == self.speed);
    }

    /// The top bar's line in the free world.
    pub(crate) fn free_top_text(&self) -> Option<String> {
        let g = self.free.as_ref()?;
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let st = &g.town.stats;
        let net = era_world::calendar::a_month(st.income - st.expenses);
        let jobless = if st.pop > 0 { 100.0 * (1.0 - st.employed as f32 / st.pop as f32).max(0.0) } else { 0.0 };
        let vacant = 100.0 * g.vacancy();
        if let Some(why) = &g.credit.collapsed {
            return Some(format!("{} {}    THE TOWN IS FINISHED: {why}", MONTHS[g.month_of_year() as usize], g.year()));
        }
        let debt = if g.debt() > 0.0 { format!(", bonds ${:.0}", g.debt()) } else { String::new() };
        let budget = if g.town.service_budget < 0.99 { format!("    Services {:.0}%", g.town.service_budget * 100.0) } else { String::new() };
        let tax_str = if (g.res_tax() - g.biz_tax()).abs() < 0.1 {
            format!("Tax {:.0}%", g.res_tax())
        } else {
            format!("Tax {:.0}/{:.0}%", g.res_tax(), g.biz_tax())
        };
        let mut top = format!(
            "{} {} {} {:02}:{:02}  {}    Pop {}    ${:.0} ({:+.0}/mo{}{debt})    {tax_str}{budget}    Jobs {}    Jobless {jobless:.0}%    Vacant {vacant:.0}%    Commute {} min",
            era_world::calendar::day_of(g.week),
            MONTHS[g.month_of_year() as usize],
            g.year(),
            self.tod as u32,
            (self.tod.fract() * 60.0) as u32 / 10 * 10,
            sentence(era_world::era::era_name_at(g.week)),
            st.pop,
            g.money,
            net,
            g.money_outlook(),
            st.jobs,
            era_world::route::show_minutes(st.avg_commute),
        );
        // While the town lives on its own farms, how well they feed it.
        let (_, food, matters) = g.food();
        if matters > 0.3 {
            top += &format!("    Food {:.0}% home-grown", food * 100.0);
        }
        // The motor age coming (the tile game's warning, from 1911).
        let yf = g.year_f();
        if yf >= 1911.0 && yf < era_world::era::SHIFT_YEAR as f32 {
            top += &format!("    Motor age in {:.1} yrs", era_world::era::SHIFT_YEAR as f32 - yf);
        }
        Some(top)
    }

    /// The money and file keys; the rest go on to `key`.
    /// Say which overlay is showing.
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
}

impl EraCity {
    /// Show the landmarks' menu by its button, each with its price and
    /// (greyed) why it can't be built yet.
    pub(crate) fn open_landmarks(&mut self) {
        let Some(g) = self.free.as_ref() else { return };
        let Some(mut menu) = self.landmark_menu.clone() else { return };
        menu.clear();
        for (id, &s) in era_world::civic::LANDMARKS.iter().enumerate() {
            let price = (s.cost() * era_world::net::price_index(g.year())).round();
            let each = if s == Service::HistoricDistrict { " a plot" } else { "" };
            let text = format!("{}  ${price:.0}{each}", s.name());
            menu.add_icon_item(&tool_icon(service_icon(s)), &text);
            menu.set_item_id(id as i32, id as i32);
            menu.set_item_tooltip(id as i32, &era_world::civic::blurb(s));
            if let Some(why) = g.service_locked(s) {
                menu.set_item_disabled(id as i32, true);
                menu.set_item_tooltip(id as i32, &why);
            }
        }
        let at = self
            .free_buttons
            .iter()
            .find(|(_, a)| *a == FreeAct::Landmark)
            .map(|(b, _)| b.get_screen_position())
            .unwrap_or(Vector2::new(400.0, 400.0));
        menu.reset_size();
        let h = menu.get_size().y as f32;
        menu.set_position(godot::builtin::Vector2i::new(at.x as i32, (at.y - h - 4.0).max(0.0) as i32));
        menu.popup();
    }

    /// Take the railway in hand to lay loops with (the Loop toggle).
    pub(crate) fn take_loop_tool(&mut self) {
        self.free_way = era_world::net::Way::Rail;
        self.free_service = None;
        self.free_plant = None;
        self.free_zone = None;
        self.free_dozer = false;
        self.free_tram = false;
        self.free_line = None;
        self.free_parking = false;
        self.free_pts.clear();
    }

    /// Take the street parking tool (Shift+P, or its button).
    pub(crate) fn take_kerb_tool(&mut self) {
        self.free_service = None;
        self.free_plant = None;
        self.free_zone = None;
        self.free_dozer = false;
        self.free_tram = false;
        self.free_line = Some(FreeAct::Kerb);
        self.free_parking = false;
        self.free_loop = false;
        self.free_shed = false;
        self.free_pts.clear();
    }

    /// Whether a click lays a run-round loop: the Loop toggle is on and
    /// the railway is in hand.
    pub(crate) fn laying_loop(&self) -> bool {
        self.free_loop && self.free_way == era_world::net::Way::Rail && self.free_service.is_none() && self.free_zone.is_none() && self.free_line.is_none() && !self.free_parking && !self.free_tram && !self.free_dozer
    }

    /// Whether a click builds an engine shed: the Shed toggle is on and
    /// the railway is in hand.
    pub(crate) fn laying_shed(&self) -> bool {
        self.free_shed && self.free_way == era_world::net::Way::Rail && self.free_service.is_none() && self.free_zone.is_none() && self.free_line.is_none() && !self.free_parking && !self.free_tram && !self.free_dozer
    }

    /// Take a landmark's tool in hand.
    /// A service's key or button: pick it, and again for its next size, and
    /// after the largest (or if it comes in one) put it down.
    pub(crate) fn step_size(&mut self, s: Service) {
        let held = self.free_service == Some(s);
        let next = if held { self.free_size + 1 } else { 0 };
        if (held && !s.sized()) || next >= era_world::sizes::SIZES {
            self.free_service = None;
            self.free_size = 0;
            return;
        }
        self.free_service = Some(s);
        self.free_size = next;
        if s.sized() {
            let (w, d) = s.footprint(next);
            let more = if next + 1 < era_world::sizes::SIZES { "again for a bigger one" } else { "again to put it down" };
            self.show_toast(&format!("{}, {w:.0} by {d:.0} ({more})", s.name_of(next)));
        }
    }

    pub(crate) fn pick_landmark_kind(&mut self, s: Service) {
        self.free_landmark = s;
        self.free_service = Some(s);
        self.free_plant = None;
        self.free_zone = None;
        self.free_dozer = false;
        self.free_tram = false;
        self.free_line = None;
        self.free_parking = false;
        self.free_pts.clear();
    }
}

#[godot_api(secondary)]
impl EraCity {
    /// A landmark chosen from the menu.
    #[func]
    pub fn pick_landmark(&mut self, id: i64) {
        if let Some(&s) = era_world::civic::LANDMARKS.get(id as usize) {
            self.pick_landmark_kind(s);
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
                self.free_drawn = None;
                self.free_ground = None;
                self.lots_for = None;
                self.free_overlay_key = None;
                self.minimap_key = None;
                self.free_pts.clear();
                self.show_toast(&msg);
            }
            Err(e) => {
                // Older builds are older still.
                self.undo.clear();
                self.synth.play(sound::Sfx::Denied);
                self.show_toast(&e);
            }
        }
        self.undo_t = 0.0;
    }
}
