//! Face on a lathe (decision 0078 of the CAM work): the bar's end taken down to the part's front face in passes across it,
//! each from outside the stock to past the axis, deeper in Z each time, the last a light finish. Its toolpath is worked out
//! from the turning setup's placement and the tool, never stored.
//!
//! The toolpath lies in the setup's XZ plane through the spindle's axis (the WCS Z axis): X is the tool's distance from the
//! axis, mm, Y is 0. It is the path of the tool's imaginary tip; a face along X is cut by the nose at the tip's own Z, so it
//! needs no compensation. It runs the spindle at a constant surface speed under a top speed, and feeds a revolution.

use serde::{Deserialize, Serialize};
use solidcraft_kernel_api::Vec3;

use crate::placement::Placement;
use crate::tool::{Tool, ToolKind};
use crate::toolpath::{Coolant, MAX_SPINDLE_RPM, MAX_SURFACE_SPEED, Move, SpindleDirection, Toolpath};
use crate::turning_tool::{Hand, TurningKind, TurningSide, TurningTool};
use crate::units::MAX_COORDINATE;
use crate::warning::{About, Warning};
use crate::{Error, Result};

/// The depth of a roughing pass unless the operation says, mm.
pub const DEFAULT_TURN_FACE_STEP: f64 = 1.0;
/// The depth of the finishing pass unless the operation says, mm.
pub const DEFAULT_TURN_FACE_FINISH: f64 = 0.2;
/// How far from the stock the tool waits, in X above it and in Z before its face, unless the operation says, mm.
pub const DEFAULT_TURN_CLEARANCE: f64 = 2.0;
/// The top spindle speed unless the operation says (or the machine's, when that is lower), rev/min: a chuck's rating, not
/// the motor's, sets the real limit (`research/turning.md` §5).
pub const DEFAULT_TOP_SPEED: f64 = 3000.0;
/// The surface speed and feed a revolution for a tool with no cutting data: start values for steel with a coated carbide
/// insert (`research/turning.md` §9).
pub(crate) const START_SURFACE_SPEED: f64 = 200.0;
const START_FEED_PER_REV: f64 = 0.2;
/// The most passes one facing may take.
pub const MAX_TURN_FACE_PASSES: usize = 1_000;
/// The smallest step accepted, mm.
const MIN_STEP: f64 = 1e-3;
/// The largest clearance and distance past the centre accepted, mm.
const MAX_CLEAR: f64 = 1_000.0;
/// The largest feed a revolution accepted, mm.
const MAX_FEED_PER_REV: f64 = 50.0;
/// Lengths closer than this are one, mm.
const SAME: f64 = 1e-6;

/// The parameters of Face on a lathe; each one not given is its default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnFaceOp {
    /// The depth of each roughing pass along Z, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    /// The depth of the last pass, mm; 0 for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish_step: Option<f64>,
    /// What is left on the part's front face, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leave: Option<f64>,
    /// How far past the axis each pass goes, mm (default the tool's nose radius, so that the nose's centre crosses it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub past_centre: Option<f64>,
    /// How far from the stock the tool waits, in X above it and in Z before its face, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clearance: Option<f64>,
    /// The fastest the spindle may turn as the tool nears the axis, rev/min.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_speed: Option<f64>,
    /// The surface speed, m/min, and the feed a revolution, mm, in place of the tool's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed_per_rev: Option<f64>,
}

/// A facing worked out.
#[derive(Clone, Debug, PartialEq)]
pub struct TurnFaced {
    pub toolpath: Toolpath,
    /// The Z of each pass, from the first to the last (the finish).
    pub passes: Vec<f64>,
    /// The spindle's surface speed, m/min, its top speed, rev/min, and the feed, mm a revolution.
    pub surface_speed: f64,
    pub top_speed: f64,
    pub feed_per_rev: f64,
    pub warnings: Vec<Warning>,
    /// Where the numbers came from, when not from the tool.
    pub notes: Vec<String>,
}

/// `tool`'s turning part, when it is a lathe's turning insert that cuts outside, as `what` (an operation's name) takes;
/// why not, when it is not.
pub(crate) fn outside_insert<'a>(tool: &'a Tool, what: &str) -> Result<&'a TurningTool> {
    let bad = |m: String| Err(Error::BadValue(m));
    let Some(turning) = tool.turning.as_ref().filter(|_| tool.kind == ToolKind::Turning) else {
        return bad(format!("tool {} is not a lathe's tool: {what} takes a turning insert in its holder", tool.number));
    };
    if turning.kind != TurningKind::Insert {
        return bad(format!("tool {} is a grooving or threading tool: {what} takes a turning insert", tool.number));
    }
    if turning.side != TurningSide::Outside {
        return bad(format!("tool {} is a boring bar: {what} takes a tool that cuts outside", tool.number));
    }
    Ok(turning)
}

/// Checks a turning operation's own spindle and feed, where it gives them.
pub(crate) fn check_turning(top_speed: Option<f64>, surface_speed: Option<f64>, feed_per_rev: Option<f64>) -> Result<()> {
    let bad = |m: String| Err(Error::BadValue(m));
    if !top_speed.is_none_or(|v| v > 0.0 && v <= MAX_SPINDLE_RPM) {
        return bad(format!("the top speed must be above 0 and at most {MAX_SPINDLE_RPM} rev/min"));
    }
    if !surface_speed.is_none_or(|v| v > 0.0 && v <= MAX_SURFACE_SPEED) {
        return bad(format!("the surface speed must be above 0 and at most {MAX_SURFACE_SPEED} m/min"));
    }
    if !feed_per_rev.is_none_or(|v| v > 0.0 && v <= MAX_FEED_PER_REV) {
        return bad(format!("the feed must be above 0 and at most {MAX_FEED_PER_REV} mm a revolution"));
    }
    Ok(())
}

/// How a turning operation runs the spindle and feeds.
pub(crate) struct Spindle {
    pub surface_speed: f64,
    pub top_speed: f64,
    pub feed_per_rev: f64,
    pub direction: SpindleDirection,
    pub warnings: Vec<Warning>,
    pub notes: Vec<String>,
}

/// The spindle and the feed of a turning operation with `tool` (turning part `turning`) in a setup placed at `placement`:
/// the operation's own, else the tool's first cutting data, else start values (said); the top speed the operation's, else
/// the machine's or [`DEFAULT_TOP_SPEED`], the lower (above the machine's is said, not changed).
pub(crate) fn spindle(tool: &Tool, turning: &TurningTool, placement: &Placement, own: [Option<f64>; 3]) -> Spindle {
    let [surface, top, feed] = own;
    let data = tool.cutting_data.first();
    let mut notes = Vec::new();
    let surface_speed = match (surface, data) {
        (Some(v), _) => v,
        (None, Some(d)) => d.surface_speed,
        (None, None) => {
            notes.push(format!("tool {} has no cutting data: {START_SURFACE_SPEED} m/min was used", tool.number));
            START_SURFACE_SPEED
        }
    };
    let feed_per_rev = match (feed, data) {
        (Some(v), _) => v,
        (None, Some(d)) => d.chip_load,
        (None, None) => {
            notes.push(format!("tool {} has no cutting data: {START_FEED_PER_REV} mm a revolution was used", tool.number));
            START_FEED_PER_REV
        }
    };
    let machine_top = placement.max_rpm;
    let top_speed = top.unwrap_or(DEFAULT_TOP_SPEED.min(machine_top));
    let mut warnings = Vec::new();
    if top_speed > machine_top + 1e-9 {
        warnings.push(Warning {
            about: About::Tool,
            text: format!(
                "the top speed ({top_speed:.0} rev/min) is above the machine's ({machine_top:.0} rev/min): the control holds it at its own"
            ),
        });
    }
    // A right-hand tool, its insert toward the machine, cuts with the spindle turning M03 (`research/gcode-lathe.md` §3).
    let direction = if turning.hand == Hand::Left { SpindleDirection::CounterClockwise } else { SpindleDirection::Clockwise };
    Spindle { surface_speed, top_speed, feed_per_rev, direction, warnings, notes }
}

/// The moves that start a lathe's tool: the turret to it, feeds a revolution, the spindle at its surface speed, the coolant.
pub(crate) fn starting(tool: &Tool, s: &Spindle) -> Vec<Move> {
    let mut moves = vec![
        Move::ToolChange { tool: tool.number },
        Move::FeedPerRev { on: true },
        Move::SurfaceSpeed { speed: s.surface_speed, top: s.top_speed, direction: s.direction },
    ];
    if tool.coolant != Coolant::Off {
        moves.push(Move::Coolant { mode: tool.coolant });
    }
    moves
}

/// The moves that end a lathe's tool: the coolant off and the spindle stopped (feeds stay a revolution's: a lathe's next
/// operation feeds so too, and says so if not).
pub(crate) fn ending(tool: &Tool) -> Vec<Move> {
    let mut moves = Vec::new();
    if tool.coolant != Coolant::Off {
        moves.push(Move::Coolant { mode: Coolant::Off });
    }
    moves.push(Move::SpindleStop);
    moves
}

impl TurnFaceOp {
    /// Checks the parameters, with `tool` to face with: a lathe's insert tool that cuts outside.
    pub fn validate(&self, tool: &Tool) -> Result<()> {
        let bad = |m: String| Err(Error::BadValue(m));
        outside_insert(tool, "Face on a lathe")?;
        let within = |v: Option<f64>, lo: f64, hi: f64| v.is_none_or(|v| (lo..=hi).contains(&v));
        if !within(self.step, MIN_STEP, MAX_COORDINATE) {
            return bad(format!("the step must be at least {MIN_STEP} mm"));
        }
        if !within(self.finish_step, 0.0, MAX_COORDINATE) || !within(self.leave, 0.0, MAX_COORDINATE) {
            return bad("the finish step and what is left on the face must be 0 or more".into());
        }
        if !within(self.past_centre, 0.0, MAX_CLEAR) || !within(self.clearance, 0.0, MAX_CLEAR) {
            return bad(format!("the clearance and the distance past the centre must be 0 to {MAX_CLEAR} mm"));
        }
        check_turning(self.top_speed, self.surface_speed, self.feed_per_rev)
    }

    /// The toolpath from `start` (where the tool is; `None` for its waiting point above the stock and before its face) for
    /// `tool` in a turning setup placed at `placement`.
    pub fn toolpath(&self, start: Option<Vec3>, tool: &Tool, placement: &Placement) -> Result<TurnFaced> {
        self.validate(tool)?;
        let bad = |m: String| Err(Error::BadValue(m));
        if !placement.round {
            return bad("Face on a lathe needs a turning setup with bar stock".into());
        }
        let turning = tool.turning.as_ref().ok_or_else(|| Error::BadValue(format!("tool {} is not a lathe's tool", tool.number)))?;
        let (stock, model) = (placement.stock, placement.model);
        // The spindle's axis is the WCS Z axis (a turning setup's origin is on it); the bar's radius is half its box.
        let radius = 0.5 * (stock.max.x - stock.min.x);
        let (front, face) = (stock.max.z, model.max.z + self.leave.unwrap_or(0.0));
        let depth = front - face;
        if !(depth > SAME) {
            return bad(format!(
                "nothing to face: the stock's front face (Z {front:.3} mm) is not past the part's ({face:.3} mm). Give the setup stock on the face"
            ));
        }
        // Roughing passes of equal depth, none deeper than the step, then the finish.
        let finish = self.finish_step.unwrap_or(DEFAULT_TURN_FACE_FINISH).min(depth);
        let step = self.step.unwrap_or(DEFAULT_TURN_FACE_STEP);
        let rough = depth - finish;
        let count = if rough > SAME { (rough / step - 1e-9).ceil().max(1.0) } else { 0.0 };
        if !(count < MAX_TURN_FACE_PASSES as f64) {
            return bad(format!("{rough:.3} mm in steps of {step} mm takes more than {MAX_TURN_FACE_PASSES} passes"));
        }
        let count = count as usize;
        let mut passes: Vec<f64> = (1..=count).map(|k| front - rough * k as f64 / count as f64).collect();
        if finish > SAME || passes.is_empty() {
            passes.push(face);
        }
        let spindle = spindle(tool, turning, placement, [self.surface_speed, self.top_speed, self.feed_per_rev]);
        let (surface_speed, top_speed, feed_per_rev) = (spindle.surface_speed, spindle.top_speed, spindle.feed_per_rev);
        let mut warnings = spindle.warnings.clone();
        let notes = spindle.notes.clone();
        if feed_per_rev > 2.0 * turning.nose_radius().max(0.05) {
            warnings.push(Warning {
                about: About::Tool,
                text: format!(
                    "a feed of {feed_per_rev} mm a revolution is more than twice the nose radius ({:.3} mm): a rough face",
                    turning.nose_radius()
                ),
            });
        }
        if step > 0.67 * turning.insert.map_or(f64::INFINITY, |i| i.shape.edge_length(i.inscribed)) {
            warnings
                .push(Warning { about: About::Passes, text: format!("a step of {step} mm is more than two thirds of the insert's cutting edge") });
        }
        let clear = self.clearance.unwrap_or(DEFAULT_TURN_CLEARANCE);
        let past = self.past_centre.unwrap_or(turning.nose_radius());
        let (x_out, x_end, z_clear) = (radius + clear, -past, front + clear);
        let at = |x: f64, z: f64| Vec3 { x, y: 0.0, z };
        let mut moves = starting(tool, &spindle);
        // Above the stock in X and before its face in Z; then each pass: in along Z outside the stock, across to past the
        // axis, off the face in Z, and back out in X in the air just faced.
        moves.push(Move::Rapid { to: at(x_out, z_clear) });
        for &z in &passes {
            moves.push(Move::Rapid { to: at(x_out, z) });
            moves.push(Move::Linear { to: at(x_end, z), feed: feed_per_rev });
            moves.push(Move::Rapid { to: at(x_end, z + clear) });
            moves.push(Move::Rapid { to: at(x_out, z + clear) });
        }
        moves.push(Move::Rapid { to: at(x_out, z_clear) });
        moves.extend(ending(tool));
        let toolpath = Toolpath { start: start.unwrap_or(at(x_out, z_clear)), moves };
        toolpath.validate()?;
        Ok(TurnFaced { toolpath, passes, surface_speed, top_speed, feed_per_rev, warnings, notes })
    }
}

#[cfg(test)]
#[path = "turn_face_tests.rs"]
mod tests;
