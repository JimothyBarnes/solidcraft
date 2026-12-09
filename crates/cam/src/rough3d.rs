//! 3D Rough (decision 0084 of the CAM work): Z-level roughing. The stock is taken off a level at a time, each level cleared
//! round what of the part stands at it and above (its walls, which the engine reads from the exact model and hands in) as
//! P1's open pocket clears a floor round its walls: passes a stepover apart from the open side in, the last one the stock to
//! leave from the walls. A level above the part, where nothing stands, is cleared as a closed pocket over the stock grown by
//! the tool, to its edge. The levels go down a stepdown at a time from the stock's top to the part's bottom, with the part's
//! flat upward faces (and the stock left on floors above them) as levels of their own.
use serde::{Deserialize, Serialize};
use solidcraft_kernel_api::{Loop2, Region2, Seg2, Vec2, Vec3};

use crate::contour::{CutDirection, DEFAULT_CONTOUR_CLEAR};
use crate::open_pocket::{self, OpenFloor};
use crate::placement::Placement;
use crate::pocket::{DEFAULT_POCKET_STEPDOWN, DEFAULT_POCKET_STEPOVER, PocketOp, PocketShape, Pocketed};
use crate::tool::Tool;
use crate::units::MAX_COORDINATE;
use crate::{Error, Result};

/// The stock 3D Rough leaves on walls and on floors by default, mm: the usual roughing allowance.
pub const ROUGH3D_LEAVE: f64 = 0.5;
/// Two levels nearer than this are one, mm.
const SAME_LEVEL: f64 = 0.01;
const MAX_LEVELS: usize = 2_000;

/// The parameters of 3D Rough; each one not given is its default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rough3dOp {
    /// The Z the roughing starts from (none: the stock's top) and goes down to (none: the part's bottom).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<f64>,
    /// The most one level takes off, mm (none: half the tool's diameter), and how far apart its passes are (none: 40% of it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stepdown: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stepover: Option<f64>,
    /// The stock left on the walls and on the floors, mm (none: [`ROUGH3D_LEAVE`] each).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leave: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leave_floor: Option<f64>,
    #[serde(default)]
    pub direction: CutDirection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ramp_angle: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rpm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed: Option<f64>,
}

/// A 3D roughing worked out: its toolpath and the rest as the pocket gives them, and the levels it cleared.
#[derive(Clone, Debug, PartialEq)]
pub struct Roughed3d {
    pub pocketed: Pocketed,
    /// Each level cleared, Z, top first; and those left out (nothing to clear there).
    pub levels: Vec<f64>,
    pub skipped: Vec<f64>,
}

fn within(v: Option<f64>, lo: f64, hi: f64) -> bool {
    v.is_none_or(|v| (lo..=hi).contains(&v))
}

impl Rough3dOp {
    /// The pocket each level is cleared as.
    fn pocket(&self, tool: &Tool) -> PocketOp {
        PocketOp {
            pockets: vec![[0.0, 0.0]],
            edges: Vec::new(),
            top: None,
            bottom: None,
            floor_offset: None,
            stepdown: Some(self.stepdown.unwrap_or(DEFAULT_POCKET_STEPDOWN * tool.geometry.diameter)),
            stepover: self.stepover,
            leave: Some(self.leave.unwrap_or(ROUGH3D_LEAVE)),
            finish: None,
            rest: None,
            direction: self.direction,
            ramp_angle: self.ramp_angle,
            rpm: self.rpm,
            feed: self.feed,
        }
    }

    pub fn validate(&self, tool: &Tool) -> Result<()> {
        let bad = |m: String| Err(Error::BadValue(m));
        if !within(self.top, -MAX_COORDINATE, MAX_COORDINATE) || !within(self.bottom, -MAX_COORDINATE, MAX_COORDINATE) {
            return bad(format!("the top and the bottom must be finite and within {MAX_COORDINATE} mm"));
        }
        if !within(self.leave, 0.0, MAX_COORDINATE) || !within(self.leave_floor, 0.0, MAX_COORDINATE) {
            return bad("the stock left on walls and floors must be 0 or more".into());
        }
        self.pocket(tool).validate(tool)
    }

    /// The levels, top first: a stepdown at a time from the top to the bottom, and at each of `flats` (the part's flat
    /// upward faces, Z) with the stock left on floors above it, between them.
    pub fn levels(&self, tool: &Tool, placement: &Placement, flats: &[f64]) -> Result<Vec<f64>> {
        self.validate(tool)?;
        let top = self.top.unwrap_or(placement.stock.max.z);
        let bottom = self.bottom.unwrap_or(placement.model.min.z);
        let stepdown = self.stepdown.unwrap_or(DEFAULT_POCKET_STEPDOWN * tool.geometry.diameter);
        if !(top - bottom > SAME_LEVEL) {
            return Err(Error::BadValue(format!("the bottom (Z {bottom:.3} mm) must be below the top (Z {top:.3} mm)")));
        }
        let count = ((top - bottom) / stepdown - 1e-9).ceil();
        if !(count <= MAX_LEVELS as f64) {
            return Err(Error::BadValue(format!("{:.3} mm in steps of {stepdown} mm takes more than {MAX_LEVELS} levels", top - bottom)));
        }
        let lf = self.leave_floor.unwrap_or(ROUGH3D_LEAVE);
        let mut levels: Vec<f64> = (1..=count as usize).map(|k| (top - stepdown * k as f64).max(bottom)).collect();
        levels.extend(flats.iter().map(|f| f + lf).filter(|z| *z < top - SAME_LEVEL && *z > bottom + SAME_LEVEL));
        levels.sort_by(|a, b| b.total_cmp(a));
        levels.dedup_by(|a, b| (*a - *b).abs() <= SAME_LEVEL);
        Ok(levels)
    }

    /// The toolpath from `start` for `tool` in a setup placed at `placement`, its stock `material`, clearing each of
    /// `levels` (a Z, top first, and the walls at it: what stands there and above, which do not overlap) round its walls.
    pub fn toolpath(
        &self,
        start: Option<Vec3>,
        tool: &Tool,
        placement: &Placement,
        material: Option<&str>,
        levels: &[(f64, Vec<Region2>)],
    ) -> Result<Roughed3d> {
        self.validate(tool)?;
        let bad = |m: String| Err(Error::BadValue(m));
        if levels.is_empty() {
            return bad("there are no levels to rough".into());
        }
        let pocket = self.pocket(tool);
        let radius = 0.5 * tool.geometry.diameter;
        let leave = self.leave.unwrap_or(ROUGH3D_LEAVE);
        let stepover = self.stepover.unwrap_or(DEFAULT_POCKET_STEPOVER * tool.geometry.diameter);
        let stock = &placement.stock;
        let outline = rectangle(Vec2 { x: stock.min.x, y: stock.min.y }, Vec2 { x: stock.max.x, y: stock.max.y });
        let beyond = radius + DEFAULT_CONTOUR_CLEAR;
        let beside = (Vec2 { x: stock.min.x - beyond, y: stock.min.y - beyond }, Vec2 { x: stock.max.x + beyond, y: stock.max.y + beyond });
        let mut above = self.top.unwrap_or(stock.max.z);
        let (mut bands, mut names, mut cleared, mut skipped) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (z, walls) in levels {
            let shape = if walls.is_empty() {
                // Nothing stands here: the whole stock, to its edge, as a closed pocket grown by the tool's reach.
                let grown = Vec2 { x: radius + leave, y: radius + leave };
                let region = rectangle(
                    Vec2 { x: stock.min.x - grown.x, y: stock.min.y - grown.y },
                    Vec2 { x: stock.max.x + grown.x, y: stock.max.y + grown.y },
                );
                PocketShape { floor: *z, region, open: None }
            } else {
                let open = OpenFloor { floor: vec![outline.clone()], walls: walls.clone() };
                // Nothing of the floor the tool reaches round the walls: nothing to clear at this level.
                let plan = open_pocket::plan(&open, beside, radius, (radius + leave, 0.0), stepover, self.direction)?;
                if plan.steps.is_empty() {
                    skipped.push(*z);
                    continue;
                }
                PocketShape { floor: *z, region: outline.clone(), open: Some(open) }
            };
            bands.push((above, shape));
            names.push(format!("the level at Z {z:.3} mm"));
            cleared.push(*z);
            above = *z;
        }
        if bands.is_empty() {
            return bad("the tool reaches nothing to rough at any level: the stock is no wider than the part, or the tool too wide".into());
        }
        let pocketed = pocket.toolpath_banded(start, tool, placement, material, &bands, &names)?;
        Ok(Roughed3d { pocketed, levels: cleared, skipped })
    }
}

/// The rectangle from `lo` to `hi`, counter-clockwise.
fn rectangle(lo: Vec2, hi: Vec2) -> Region2 {
    let p = [lo, Vec2 { x: hi.x, y: lo.y }, hi, Vec2 { x: lo.x, y: hi.y }];
    Region2 { outer: Loop2 { segs: (0..4).map(|k| Seg2::Line { a: p[k], b: p[(k + 1) % 4] }).collect() }, holes: Vec::new() }
}

#[cfg(test)]
#[path = "rough3d_tests.rs"]
mod tests;
