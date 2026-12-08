//! Bore (ID) on a lathe (decision 0083 of the CAM work): a boring bar opens the hole the drills left to the part's inside:
//! rough passes along Z toward the chuck, each a depth of cut further out than the last, each stopping where the inside
//! does less what is left, pulled toward the axis and out along Z; then a finish pass along the inside, nose compensated
//! (tip direction 2). An inside tool leaves the bore in Z, never across it. Toolpaths lie in the WCS's XZ plane.
use serde::{Deserialize, Serialize};
use solidcraft_geom::Seg2Geom;
use solidcraft_kernel_api::Vec3;

use crate::placement::Placement;
use crate::tool::{Tool, ToolKind};
use crate::toolpath::{Move, Toolpath};
use crate::turn_face::{DEFAULT_TURN_CLEARANCE, check_turning, ending, spindle, starting};
use crate::turn_profile::{TurnedProfile, inside_boundary, inside_pass_end, inside_tip_path};
use crate::turn_rough::path_moves;
use crate::turning_tool::{TurningKind, TurningSide, TurningTool};
use crate::units::MAX_COORDINATE;
use crate::{Error, Result};

/// The depth of each rough pass on a side, mm, and what is left on the walls and the faces for the finish.
pub const BORE_DEPTH: f64 = 1.0;
pub const BORE_LEAVE_X: f64 = 0.2;
pub const BORE_LEAVE_Z: f64 = 0.1;
/// How far the bar pulls toward the axis off a pass before it leaves along Z, mm.
pub const BORE_PULL_OFF: f64 = 0.3;
const MAX_CLEAR: f64 = 1_000.0;
const MAX_PASSES: usize = 10_000;

/// The parameters of Bore on a lathe; each one not given is its default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnBoreOp {
    /// How deep each rough pass goes on a side, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<f64>,
    /// What the roughing leaves on the walls (a radius) and on the faces, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leave_x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leave_z: Option<f64>,
    /// Whether a finish pass follows the roughing (none: it does).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish: Option<bool>,
    /// The hole it starts in, a diameter, mm (none: the largest the setup's drills leave before it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_diameter: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull_off: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clearance: Option<f64>,
    /// Where the passes stop, Z (none: the hole's end).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_z: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed_per_rev: Option<f64>,
}

/// A bore worked out.
#[derive(Clone, Debug, PartialEq)]
pub struct TurnBored {
    pub toolpath: Toolpath,
    /// Each rough pass: the tip's level and the Z it stops at.
    pub passes: Vec<(f64, f64)>,
    pub finish: bool,
    pub start_diameter: f64,
    pub surface_speed: f64,
    pub top_speed: f64,
    pub feed_per_rev: f64,
    pub warnings: Vec<crate::warning::Warning>,
    pub notes: Vec<String>,
}

fn within(v: Option<f64>, lo: f64, hi: f64) -> bool {
    v.is_none_or(|v| (lo..=hi).contains(&v))
}

/// The boring bar of `tool`: an insert that cuts inside.
fn boring_bar<'a>(tool: &'a Tool, what: &str) -> Result<&'a TurningTool> {
    let bad = |m: String| Err(Error::BadValue(m));
    let Some(turning) = tool.turning.as_ref().filter(|_| tool.kind == ToolKind::Turning) else {
        return bad(format!("tool {} is not a lathe's tool: {what} takes a boring bar", tool.number));
    };
    if turning.kind != TurningKind::Insert {
        return bad(format!("tool {} is a grooving or threading tool: {what} takes a boring bar with a turning insert", tool.number));
    }
    if turning.side != TurningSide::Inside {
        return bad(format!("tool {} cuts outside: {what} takes a boring bar, which cuts inside", tool.number));
    }
    Ok(turning)
}

impl TurnBoreOp {
    pub fn validate(&self, tool: &Tool) -> Result<()> {
        let bad = |m: String| Err(Error::BadValue(m));
        boring_bar(tool, "Bore on a lathe")?;
        if !within(self.depth, 0.01, MAX_COORDINATE) || !within(self.leave_x, 0.0, MAX_COORDINATE) || !within(self.leave_z, 0.0, MAX_COORDINATE) {
            return bad("the depth of cut must be at least 0.01 mm and what is left 0 or more".into());
        }
        if !within(self.start_diameter, 0.01, MAX_COORDINATE) || !within(self.stop_z, -MAX_COORDINATE, MAX_COORDINATE) {
            return bad(format!("the hole it starts in must be above 0 and the Z to stop at within {MAX_COORDINATE} mm"));
        }
        if !within(self.pull_off, 0.0, MAX_CLEAR) || !within(self.clearance, 0.0, MAX_CLEAR) {
            return bad(format!("the pull-off and the clearance must be 0 to {MAX_CLEAR} mm"));
        }
        check_turning(self.top_speed, self.surface_speed, self.feed_per_rev)
    }

    /// The toolpath from `start` (where the tool is; `None` for its waiting point) for `tool` in a turning setup placed at
    /// `placement`, boring `profile`'s hole from the one `drilled` (a diameter: the largest the setup's drills leave before
    /// it), unless the operation gives its own.
    pub fn toolpath(
        &self,
        start: Option<Vec3>,
        tool: &Tool,
        placement: &Placement,
        profile: &TurnedProfile,
        drilled: Option<f64>,
    ) -> Result<TurnBored> {
        self.validate(tool)?;
        let bad = |m: String| Err(Error::BadValue(m));
        if !placement.round {
            return bad("Bore on a lathe needs a turning setup with bar stock".into());
        }
        let turning = boring_bar(tool, "Bore on a lathe")?;
        let Some(hole) = profile.hole_on_axis() else {
            return bad("the part has no hole on the spindle's axis to bore".into());
        };
        let Some(start_diameter) = self.start_diameter.or(drilled) else {
            return bad("there is no hole to start in: drill one first (Drill on a lathe), or type the diameter it starts in".into());
        };
        let start_r = 0.5 * start_diameter;
        // The bar must fit the hole it starts in.
        let bar = turning.holder.shank_width;
        if !(bar < start_diameter) {
            return bad(format!("the bar (Ø {bar:.3}) does not fit the hole it starts in (Ø {start_diameter:.3})"));
        }
        let nose = turning.nose_radius();
        let (depth, leave_x, leave_z) =
            (self.depth.unwrap_or(BORE_DEPTH), self.leave_x.unwrap_or(BORE_LEAVE_X), self.leave_z.unwrap_or(BORE_LEAVE_Z));
        let finish = self.finish.unwrap_or(true);
        let (pull, clear) = (self.pull_off.unwrap_or(BORE_PULL_OFF), self.clearance.unwrap_or(DEFAULT_TURN_CLEARANCE));
        let stop = self.stop_z.unwrap_or(if hole.through { profile.back - nose - 0.5 } else { hole.end });
        let s = spindle(tool, turning, placement, [self.surface_speed, self.top_speed, self.feed_per_rev]);
        let f = s.feed_per_rev;
        let z_start = placement.stock.max.z.max(profile.front) + clear;
        let radius = 0.5 * (placement.stock.max.x - placement.stock.min.x);
        let x_out = radius + clear;
        let at = |x: f64, z: f64| Vec3 { x, y: 0.0, z };
        let mut moves = starting(tool, &s);
        moves.push(Move::Rapid { to: at(x_out, z_start) });
        // The rough passes: levels out from the hole it starts in to the largest the inside allows, less what is left.
        let boundary = inside_boundary(profile, nose, leave_x, leave_z)?;
        let widest = profile.inside.iter().flat_map(|s| [s.start().y, s.end().y]).fold(0.0, f64::max);
        let top = widest - leave_x;
        let mut passes = Vec::new();
        let mut x = start_r;
        let mut prev = start_r;
        for _ in 0..MAX_PASSES {
            if x >= top - 1e-9 {
                break;
            }
            x = (x + depth).min(top);
            let end = inside_pass_end(&boundary, x, z_start).unwrap_or(stop).max(stop);
            if end < z_start - 1e-9 && end < profile.front {
                moves.push(Move::Rapid { to: at(prev, z_start) });
                moves.push(Move::Rapid { to: at(x, z_start) });
                moves.push(Move::Linear { to: at(x, end), feed: f });
                moves.push(Move::Linear { to: at(x - pull, end + pull), feed: f });
                moves.push(Move::Rapid { to: at(x - pull, z_start) });
                passes.push((x, end));
                prev = x - pull;
            }
        }
        if !(x >= top - 1e-9) {
            return bad(format!("more than {MAX_PASSES} passes: make the depth of cut larger"));
        }
        // The finish along the inside, from the hole's mouth, down a blind hole's bottom no further than the hole it started in.
        if finish {
            let path = inside_tip_path(profile, nose, 0.0, 0.0, stop, start_r)?;
            if let (Some(first), Some(last)) = (path.first().map(Seg2Geom::start), path.last().map(Seg2Geom::end)) {
                moves.push(Move::Rapid { to: at(prev.min(first.y), z_start) });
                moves.push(Move::Rapid { to: at(first.y, z_start) });
                moves.push(Move::Linear { to: at(first.y, first.x), feed: f });
                moves.extend(path_moves(&path, f));
                moves.push(Move::Linear { to: at(last.y - pull, last.x + pull), feed: f });
                moves.push(Move::Rapid { to: at(last.y - pull, z_start) });
            }
        }
        moves.push(Move::Rapid { to: at(x_out, z_start) });
        moves.extend(ending(tool));
        let toolpath = Toolpath { start: start.unwrap_or(at(x_out, z_start)), moves };
        toolpath.validate()?;
        Ok(TurnBored {
            toolpath,
            passes,
            finish,
            start_diameter,
            surface_speed: s.surface_speed,
            top_speed: s.top_speed,
            feed_per_rev: f,
            warnings: s.warnings,
            notes: s.notes,
        })
    }
}

#[cfg(test)]
#[path = "turn_bore_tests.rs"]
mod tests;
