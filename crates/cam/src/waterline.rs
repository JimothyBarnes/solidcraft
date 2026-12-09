//! Waterline finishing (decision 0086 of the CAM work): the part's walls finished a level at a time, once round the part's
//! outline at each level. The outline at a level is the part's shadow above it (what stands there and above, read by the
//! engine from the exact model as 3D Rough's walls are); the tool's centre goes round it at the tool's radius and the stock to
//! leave, outside what stands and inside the hollows, climb by default. It goes down at the start of a quarter turn in the air
//! beside the wall, meets the wall by it, goes once round, leaves by another quarter turn and goes up. The levels go down a
//! stepdown at a time from the part's top to its bottom, with the part's flat upward faces as levels of their own.
//!
//! The toolpath is a flat end mill's. A ball or a bull nose cut by it touches nothing below its tip and leaves stock on
//! slopes; their own waterline comes with the drop-cutter (decision 0003).
use serde::{Deserialize, Serialize};
use solidcraft_geom::Seg2Geom;
use solidcraft_kernel_api::{Loop2, Region2, Seg2, Vec2, Vec3};

use crate::contour::{CutDirection, DEFAULT_LEAD_RADIUS, Round, apart, cut, go_round, round_within};
use crate::feeds::op_feeds;
use crate::offset::{JOINT_TOLERANCE, offset_regions, winding};
use crate::placement::Placement;
use crate::tool::{Engagement, Tool, ToolKind};
use crate::toolpath::{Coolant, Move, SpindleDirection, Toolpath};
use crate::units::MAX_COORDINATE;
use crate::warning::{self, Warning};
use crate::{Error, Result};

/// How far apart the levels are by default, mm: a flat end mill on a slope leaves steps this tall.
pub const DEFAULT_WATERLINE_STEPDOWN: f64 = 0.5;
/// Two levels nearer than this are one, mm.
const SAME_LEVEL: f64 = 0.01;
const MAX_LEVELS: usize = 2_000;
/// How far past the stock's edge the outer boundary of where the tool may go is, beyond its reach, mm.
const PAST_STOCK: f64 = 1.0;

/// The parameters of Waterline; each one not given is its default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaterlineOp {
    /// The Z the finishing starts from (none: the part's top) and goes down to (none: the part's bottom).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<f64>,
    /// How far apart the levels are, mm (none: [`DEFAULT_WATERLINE_STEPDOWN`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stepdown: Option<f64>,
    /// The stock left on the walls and on the floors, mm (none: 0, the finished size).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leave: Option<f64>,
    #[serde(default)]
    pub direction: CutDirection,
    /// The radius of the quarter turns on to the wall and off it, mm (none: a tenth of the tool's diameter; 0: none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rpm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed: Option<f64>,
}

/// A waterline worked out.
#[derive(Clone, Debug, PartialEq)]
pub struct Waterlined {
    pub toolpath: Toolpath,
    pub rpm: f64,
    pub feed: f64,
    pub plunge_feed: f64,
    /// Each level cut, Z, top first; and those with no wall the tool reaches.
    pub levels: Vec<f64>,
    pub skipped: Vec<f64>,
    /// How many times the tool goes round, every level's together.
    pub rounds: usize,
    pub warnings: Vec<Warning>,
    pub notes: Vec<String>,
}

fn within(v: Option<f64>, lo: f64, hi: f64) -> bool {
    v.is_none_or(|v| (lo..=hi).contains(&v))
}

impl WaterlineOp {
    pub fn validate(&self, tool: &Tool) -> Result<()> {
        let bad = |m: String| Err(Error::BadValue(m));
        let g = tool.geometry;
        if !(g.diameter > 0.0 && g.diameter <= MAX_COORDINATE) {
            return bad(format!("tool {}'s diameter must be above 0", tool.number));
        }
        if !within(self.top, -MAX_COORDINATE, MAX_COORDINATE) || !within(self.bottom, -MAX_COORDINATE, MAX_COORDINATE) {
            return bad(format!("the top and the bottom must be finite and within {MAX_COORDINATE} mm"));
        }
        if !self.stepdown.is_none_or(|s| s > 0.0 && s <= MAX_COORDINATE) {
            return bad("the stepdown must be above 0".into());
        }
        if !within(self.leave, 0.0, MAX_COORDINATE) || !within(self.lead, 0.0, MAX_COORDINATE) {
            return bad("the stock to leave and the lead radius must be 0 or more".into());
        }
        if !within(self.rpm, 0.0, crate::toolpath::MAX_SPINDLE_RPM) || !within(self.feed, 0.0, crate::toolpath::MAX_FEED) {
            return bad("the speed and the feed must be 0 or more and within the machine's".into());
        }
        Ok(())
    }

    /// The levels, top first: a stepdown at a time from the top (none: the part's) to the bottom, and at each of `flats`
    /// (the part's flat upward faces, Z) with the stock left on floors above it, between them.
    pub fn levels(&self, tool: &Tool, placement: &Placement, flats: &[f64]) -> Result<Vec<f64>> {
        self.validate(tool)?;
        let top = self.top.unwrap_or(placement.model.max.z);
        let bottom = self.bottom.unwrap_or(placement.model.min.z);
        let stepdown = self.stepdown.unwrap_or(DEFAULT_WATERLINE_STEPDOWN);
        if !(top - bottom > SAME_LEVEL) {
            return Err(Error::BadValue(format!("the bottom (Z {bottom:.3} mm) must be below the top (Z {top:.3} mm)")));
        }
        let count = ((top - bottom) / stepdown - 1e-9).ceil();
        if !(count <= MAX_LEVELS as f64) {
            return Err(Error::BadValue(format!("{:.3} mm in steps of {stepdown} mm takes more than {MAX_LEVELS} levels", top - bottom)));
        }
        let leave = self.leave.unwrap_or(0.0);
        let mut levels: Vec<f64> = (1..=count as usize).map(|k| (top - stepdown * k as f64).max(bottom)).collect();
        levels.extend(flats.iter().map(|f| f + leave).filter(|z| *z < top - SAME_LEVEL && *z > bottom + SAME_LEVEL));
        levels.sort_by(|a, b| b.total_cmp(a));
        levels.dedup_by(|a, b| (*a - *b).abs() <= SAME_LEVEL);
        Ok(levels)
    }

    /// The toolpath from `start` for `tool` in a setup placed at `placement`, its stock `material`, round each of `levels`
    /// (a Z, top first, and the part's shadow above it: what stands there and above, regions that do not overlap).
    pub fn toolpath(
        &self,
        start: Option<Vec3>,
        tool: &Tool,
        placement: &Placement,
        material: Option<&str>,
        levels: &[(f64, Vec<Region2>)],
    ) -> Result<Waterlined> {
        self.validate(tool)?;
        let bad = |m: String| Err(Error::BadValue(m));
        if levels.is_empty() {
            return bad("there are no levels to finish".into());
        }
        let g = tool.geometry;
        let radius = 0.5 * g.diameter;
        let offset = radius + self.leave.unwrap_or(0.0);
        let lead = self.lead.unwrap_or(DEFAULT_LEAD_RADIUS * g.diameter);
        let stepdown = self.stepdown.unwrap_or(DEFAULT_WATERLINE_STEPDOWN);
        let stock = &placement.stock;
        // Where the tool may be at a level: inside a rectangle past the stock by its reach, outside the part's shadow.
        let past = offset + radius + PAST_STOCK;
        let (lo, hi) = (Vec2 { x: stock.min.x - past, y: stock.min.y - past }, Vec2 { x: stock.max.x + past, y: stock.max.y + past });
        let fence = (Vec2 { x: lo.x + offset, y: lo.y + offset }, Vec2 { x: hi.x - offset, y: hi.y - offset });
        let (mut cut_levels, mut skipped, mut all) = (Vec::new(), Vec::new(), Vec::new());
        for (z, shadow) in levels {
            let air = air(lo, hi, shadow);
            let moved = offset_regions(&air, offset).map_err(|e| Error::BadValue(format!("the part's outline at Z {z:.3} mm: {e}")))?;
            let mut rounds: Vec<Round> = Vec::new();
            for region in &moved {
                if !is_fence(&region.outer, fence) {
                    rounds.push(round_within(region, None, self.direction, lead, true));
                }
                rounds.extend((0..region.holes.len()).map(|k| round_within(region, Some(k), self.direction, lead, true)));
            }
            rounds.retain(|r| !r.segs.is_empty());
            if rounds.is_empty() {
                skipped.push(*z);
                continue;
            }
            cut_levels.push(*z);
            all.push((*z, rounds));
        }
        let Some(first) = all.first().and_then(|(_, rounds)| rounds.first()).map(|r| r.entry) else {
            return bad("there is no wall to finish at any level: the part has none the tool reaches between the top and the bottom".into());
        };
        let f = op_feeds(tool, Engagement { axial: stepdown.max(1e-4), radial: g.diameter }, material, placement.max_rpm, self.rpm, self.feed)?;
        let (retract, clearance) = (placement.retract_z, placement.clearance_z);
        let at = |p: Vec2, z: f64| Vec3 { x: p.x, y: p.y, z };
        let mut moves = vec![Move::ToolChange { tool: tool.number }, Move::Spindle { rpm: f.rpm, direction: SpindleDirection::Clockwise }];
        if tool.coolant != Coolant::Off {
            moves.push(Move::Coolant { mode: tool.coolant });
        }
        moves.push(Move::Rapid { to: at(first, clearance) });
        let mut last = first;
        let mut count = 0;
        for (z, rounds) in &all {
            for r in rounds {
                // Above where it goes down, down in the air beside the wall, on to it, once round, off it and up.
                if apart(last, r.entry) > JOINT_TOLERANCE {
                    moves.push(Move::Rapid { to: at(r.entry, retract) });
                }
                moves.push(Move::Linear { to: at(r.entry, *z), feed: f.plunge_feed });
                let mut here = r.entry;
                if let Some((on, _)) = &r.leads {
                    cut(&mut moves, on, here, r.start, (*z, *z), f.feed);
                }
                go_round(&mut moves, r, *z, None, f.feed, f.plunge_feed);
                here = r.start;
                if let Some((_, off)) = &r.leads {
                    cut(&mut moves, off, r.start, off.end(), (*z, *z), f.feed);
                    here = off.end();
                }
                moves.push(Move::Rapid { to: at(here, retract) });
                last = here;
                count += 1;
            }
        }
        moves.push(Move::Rapid { to: at(last, clearance) });
        if tool.coolant != Coolant::Off {
            moves.push(Move::Coolant { mode: Coolant::Off });
        }
        moves.push(Move::SpindleStop);
        let toolpath = Toolpath { start: start.unwrap_or(at(first, clearance)), moves };
        toolpath.validate()?;

        let lowest = cut_levels.last().copied().unwrap_or(placement.model.max.z);
        let checks = [
            warning::not_made(tool, &[ToolKind::FlatEndMill, ToolKind::BullNoseEndMill, ToolKind::BallEndMill], "finish walls"),
            warning::tapping_feed(tool, self.feed),
            warning::past_reach(tool, placement.stock.max.z - lowest),
        ];
        let warnings: Vec<Warning> = checks.into_iter().flatten().collect();
        let mut notes = f.notes;
        if matches!(tool.kind, ToolKind::BallEndMill | ToolKind::BullNoseEndMill) {
            notes.push(format!(
                "tool {} is cut as a flat end mill would be: it touches nothing below its tip, and leaves stock on slopes; a ball's and a bull nose's own waterline comes with parallel finishing",
                tool.number
            ));
        }
        if lead > 0.0 && all.iter().any(|(_, rounds)| rounds.iter().any(|r| r.leads.is_none())) {
            notes.push("there is no room for the arcs on to a wall and off it somewhere: the tool goes down at the wall there".into());
        }
        Ok(Waterlined { toolpath, rpm: f.rpm, feed: f.feed, plunge_feed: f.plunge_feed, levels: cut_levels, skipped, rounds: count, warnings, notes })
    }
}

/// Where the tool's centre may be at a level, before it is kept its radius from everything: the rectangle from `lo` to `hi`
/// with what stands there (`shadow`) taken out, each hollow in it a region of its own, with what stands in the hollow taken
/// out of it in turn. Outer loops counter-clockwise, holes clockwise.
fn air(lo: Vec2, hi: Vec2, shadow: &[Region2]) -> Vec<Region2> {
    let p = [lo, Vec2 { x: hi.x, y: lo.y }, hi, Vec2 { x: lo.x, y: hi.y }];
    let fence = Loop2 { segs: (0..4).map(|k| Seg2::Line { a: p[k], b: p[(k + 1) % 4] }).collect() };
    // The places the tool may be in: the rectangle, and each hollow of what stands.
    let mut places: Vec<Region2> = vec![Region2 { outer: fence, holes: Vec::new() }];
    places.extend(shadow.iter().flat_map(|r| r.holes.iter().map(|h| Region2 { outer: h.reversed(), holes: Vec::new() })));
    let first = |l: &Loop2| l.segs.first().map(Seg2Geom::start);
    // How many places each lies in: what stands goes in the one it lies in that is inside the most of the others.
    let depth: Vec<usize> = places
        .iter()
        .map(|place| {
            let Some(p) = first(&place.outer) else { return 0 };
            places.iter().filter(|other| !std::ptr::eq(*other, place) && winding(p, &other.outer) != 0).count()
        })
        .collect();
    for standing in shadow {
        let Some(p) = first(&standing.outer) else { continue };
        let home = (0..places.len()).filter(|&k| winding(p, &places[k].outer) != 0).max_by_key(|&k| depth[k]);
        if let Some(k) = home {
            places[k].holes.push(standing.outer.reversed());
        }
    }
    places
}

/// Whether `outer` is the rectangle from `fence.0` to `fence.1`: the outer boundary past the stock, which is not cut.
fn is_fence(outer: &Loop2, fence: (Vec2, Vec2)) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-6;
    outer.segs.len() == 4
        && outer.segs.iter().all(|s| {
            let p = s.start();
            matches!(s, Seg2::Line { .. }) && (near(p.x, fence.0.x) || near(p.x, fence.1.x)) && (near(p.y, fence.0.y) || near(p.y, fence.1.y))
        })
}

#[cfg(test)]
#[path = "waterline_tests.rs"]
mod tests;
