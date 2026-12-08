//! Undo for the player's builds, and the demand meter's numbers.
//!
//! A build the player makes goes through `apply_undoable`, which keeps the
//! tiles it changed as they were (people who moved out of a demolished
//! house included), the money it cost and any land it bought. `undo` puts
//! them back, for up to `UNDO_MONTHS` after the build.

use crate::*;

/// How long after a build it can still be undone.
pub const UNDO_MONTHS: u32 = 6;
/// How many builds are kept.
pub const UNDO_DEPTH: usize = 20;

#[derive(Clone, Debug)]
pub struct UndoStep {
    pub what: String,
    tiles: Vec<(usize, Tile)>,
    roads: roads::RoadNet,
    refund: f64,
    owned: Option<Vec<bool>>,
    land_bought: u32,
    month: u32,
}

impl World {
    /// `apply`, remembering how to take it back.
    pub fn apply_undoable(&mut self, tool: Tool, cells: &[usize]) -> Plan {
        let roads = self.roads.clone();
        self.apply_undoable_roads(tool, cells, roads)
    }

    /// `apply_undoable`, with the road graph as it was before the build.
    pub fn apply_undoable_roads(&mut self, tool: Tool, cells: &[usize], roads: roads::RoadNet) -> Plan {
        let before = self.tiles.clone();
        let (owned, land_bought) = (self.owned.clone(), self.land_bought);
        let p = self.apply(tool, cells);
        if p.ops.is_empty() {
            return p;
        }
        let tiles: Vec<(usize, Tile)> = (0..N).filter(|&i| self.tiles[i] != before[i]).map(|i| (i, before[i].clone())).collect();
        let what = if p.displaced > 0 { format!("{} ({} people moved)", tool.name(), p.displaced) } else { tool.name().to_string() };
        self.undo.push(UndoStep {
            what,
            tiles,
            roads,
            refund: p.cost,
            owned: (owned != self.owned).then_some(owned),
            land_bought,
            month: self.month,
        });
        if self.undo.len() > UNDO_DEPTH {
            self.undo.remove(0);
        }
        p
    }

    /// What Ctrl+Z would undo, if anything.
    pub fn undo_ready(&self) -> Option<&str> {
        self.undo.last().filter(|s| self.month <= s.month + UNDO_MONTHS).map(|s| s.what.as_str())
    }

    /// Take back the last build: its tiles as they were, its cost refunded.
    pub fn undo(&mut self) -> Result<String, String> {
        let Some(step) = self.undo.pop() else { return Err("Nothing to undo".into()) };
        if self.month > step.month + UNDO_MONTHS {
            self.undo.clear();
            return Err(format!("Too long ago to undo (builds can be undone for {UNDO_MONTHS} months)"));
        }
        for (i, t) in step.tiles {
            self.tiles[i] = t;
        }
        self.roads = step.roads;
        if let Some(o) = step.owned {
            self.owned = o;
            self.land_bought = step.land_bought;
        }
        self.money += step.refund;
        self.fix_joins();
        self.refresh_network();
        self.build_net();
        let msg = format!("Undid {}: ${:.0} back", step.what, step.refund);
        self.say(&msg);
        Ok(msg)
    }

    /// What the town wants zoned next: homes, shops and mills, each from
    /// -1 (more than enough lots waiting) to 1 (zone more). Read from the
    /// same numbers growth uses, less the empty lots already zoned.
    pub fn demand(&self) -> [f32; 3] {
        let pop = self.population() as f32;
        let (mut employed, mut jobs, mut ind_jobs, mut com_cap) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let mut empty = [0.0f32; 3];
        for t in &self.tiles {
            employed += t.employed as f32;
            jobs += t.eff_jobs as f32;
            if let Some(b) = &t.building {
                match b.kind.zone() {
                    Zone::Ind => ind_jobs += t.eff_jobs as f32,
                    Zone::Com if !b.abandoned && b.kind.is_shop() => com_cap += b.cap as f32,
                    _ => {}
                }
            } else if let Kind::Lot(z) = t.kind
                && t.connected
                && t.joined.is_none()
            {
                match z {
                    Zone::Res => empty[0] += 1.0,
                    Zone::Com => empty[1] += 1.0,
                    Zone::Ind => empty[2] += 1.0,
                    Zone::Farm => {}
                }
            }
        }
        let open = jobs - employed;
        // Homes: families waiting for a home, less what the empty lots and
        // empty flats will take.
        // Only flats newcomers would take (the same desirability floor
        // arrivals use): empty homes on streets nobody wants don't count.
        let spare: f32 = self
            .tiles
            .iter()
            .filter_map(|t| t.building.as_ref().filter(|b| b.kind.zone() == Zone::Res && !b.abandoned && t.connected && t.desir >= 0.3).map(|b| (b.cap - b.occ.min(b.cap)) as f32))
            .sum();
        let homes = (self.housing_demand - empty[0] * BKind::Cottage.capacity() as f32 - spare * 0.5) / 30.0;
        // Shops: about one shop place per eight people.
        // From 1970 the town's shortage of jobs counts too (offices).
        let shops = (((pop * 0.12 - com_cap) / 10.0).max(self.office_need()) - empty[1]) / 4.0;
        // Mills: people out of work (and a few more) against open jobs.
        let mut mills = (((pop - employed) + 20.0 + pop * 0.05 - open) / 40.0 - empty[2]) / 4.0;
        if ind_jobs > pop * 1.3 + 40.0 {
            mills = mills.min(-0.5);
        }
        [homes.clamp(-1.0, 1.0), shops.clamp(-1.0, 1.0), mills.clamp(-1.0, 1.0)]
    }
}
