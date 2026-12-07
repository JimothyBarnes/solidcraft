//! Single-point threading on a lathe, outside (decision 0082 of the CAM work): a V thread cut in passes of decreasing depth
//! (the depth after pass n is d1·√n, each pass taking the same chip area), by modified flank infeed or radially. Each pass is
//! a threading move synchronised to the spindle (G32) from a run-in before the thread to its end, and a pull-out at 45°,
//! with the spindle at a constant speed. Toolpaths lie in the WCS's XZ plane, X the tip's distance from the spindle's axis.
use serde::{Deserialize, Serialize};
use solidcraft_kernel_api::Vec3;

use crate::placement::Placement;
use crate::tool::{Tool, ToolKind};
use crate::toolpath::{MAX_LEAD, Move, Toolpath};
use crate::turn_face::{DEFAULT_TOP_SPEED, DEFAULT_TURN_CLEARANCE, START_SURFACE_SPEED, check_turning, ending};
use crate::turning_tool::{Hand, ThreadProfile, TurningKind, TurningSide};
use crate::units::MAX_COORDINATE;
use crate::warning::{About, Warning};
use crate::{Coolant, Error, Result, SpindleDirection};

/// An external 60° V thread's depth, a share of its pitch: 17/24 of the sharp V's height 0.866 P (`research/turning.md` §7).
pub const DEPTH_60: f64 = 0.61343;
/// An external 55° (Whitworth) thread's depth, a share of its pitch: 2/3 of its sharp V's 0.96049 P.
pub const DEPTH_55: f64 = 0.64033;
/// The thinnest last pass a thread is cut with, mm (Sandvik's advice, `research/turning.md` §7).
pub const MIN_LAST_PASS: f64 = 0.05;
/// How many leads before the thread each pass starts, at least: the slide must be at speed when it reaches the thread.
pub const RUN_IN_LEADS: f64 = 4.0;
/// The pull-out at the thread's end, leads along Z (and as much out in X: 45°), as Haas's Settings 95 and 96 come.
pub const PULL_OUT_LEADS: f64 = 1.0;
/// Modified flank infeed goes in this far inside half the thread's angle, degrees, so the trailing flank does not rub.
pub const FLANK_OFF: f64 = 0.5;
/// The threading feed above which the machine is to be checked, mm/min: 125 in/min, Haas's lathe workbook's.
pub const THREAD_FEED_CHECK: f64 = 3175.0;
const MAX_PASSES: u32 = 200;
const MAX_SPRING_PASSES: u32 = 20;
const MAX_STARTS: u32 = 16;
const MAX_LEADS: f64 = 100.0;
const MAX_CLEAR: f64 = 1_000.0;

/// How each pass goes in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Infeed {
    /// Along the leading flank, [`FLANK_OFF`] inside it: the leading edge cuts, the trailing one follows.
    #[default]
    Flank,
    /// Straight in: both flanks cut. For fine pitches.
    Radial,
}

/// The thread to cut, as the engine reads it from the model or from the operation's own numbers: on the setup's spindle
/// axis, diameters in mm, Z in the work coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadToCut {
    pub major: f64,
    /// The external thread's minor (root) diameter: the final pass's.
    pub minor: f64,
    pub pitch: f64,
    pub starts: u32,
    pub left_hand: bool,
    /// Its included angle, degrees.
    pub angle: f64,
    /// Where it starts, toward the free end, and where it ends, toward the chuck.
    pub z_start: f64,
    pub z_end: f64,
}

impl ThreadToCut {
    /// The minor diameter of an external V thread of `angle` (60 or 55 degrees) by the rule: the major less twice its depth.
    pub fn minor_by_rule(major: f64, pitch: f64, angle: f64) -> f64 {
        let share = if (angle - 55.0).abs() < 0.5 { DEPTH_55 } else { DEPTH_60 };
        major - 2.0 * share * pitch
    }

    /// How far it goes along Z each revolution: its pitch times its starts.
    pub fn lead(&self) -> f64 {
        self.pitch * f64::from(self.starts.max(1))
    }

    /// Its depth on a side, mm.
    pub fn depth(&self) -> f64 {
        0.5 * (self.major - self.minor)
    }
}

/// The parameters of Thread (outside) on a lathe; each one not given is its default. The thread is the model's (`feature`,
/// a Thread feature's id), or typed: `major`, `pitch`, `z_start`, `z_end`, `left_hand`, `starts`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnThreadOp {
    /// The model's thread: its Thread feature's id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<u64>,
    /// A thread typed: its major diameter and pitch, mm, where it starts and ends along Z, its hand and its starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub major: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z_start: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z_end: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_hand: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts: Option<u32>,
    /// How many passes (none: by the pitch), or how deep the first is, mm (the passes then as many as that takes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passes: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_depth: Option<f64>,
    /// Passes again at the final depth (none by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spring_passes: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub infeed: Option<Infeed>,
    /// The pull-out at the thread's end and the run-in before it, leads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull_out: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_in: Option<f64>,
    /// How far from the stock the tool waits, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clearance: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_speed: Option<f64>,
}

/// A thread worked out.
#[derive(Clone, Debug, PartialEq)]
pub struct TurnThreaded {
    pub toolpath: Toolpath,
    /// Each pass's depth on a side, mm, from the first to the last (spring passes at the end).
    pub depths: Vec<f64>,
    /// The thread's minor diameter, its depth on a side and its lead, mm.
    pub minor: f64,
    pub depth: f64,
    pub lead: f64,
    /// The spindle's constant speed, rev/min, and the surface speed and top speed it is from.
    pub rpm: f64,
    pub surface_speed: f64,
    pub top_speed: f64,
    pub warnings: Vec<Warning>,
    pub notes: Vec<String>,
}

fn within(v: Option<f64>, lo: f64, hi: f64) -> bool {
    v.is_none_or(|v| (lo..=hi).contains(&v))
}

/// The thread insert of `tool`, cutting outside.
fn outside_thread_insert<'a>(tool: &'a Tool, what: &str) -> Result<&'a ThreadProfile> {
    let bad = |m: String| Err(Error::BadValue(m));
    let Some(turning) = tool.turning.as_ref().filter(|_| tool.kind == ToolKind::Turning) else {
        return bad(format!("tool {} is not a lathe's tool: {what} takes a thread insert", tool.number));
    };
    if turning.kind != TurningKind::Thread {
        return bad(format!("tool {} is not a thread insert: {what} takes one", tool.number));
    }
    if turning.side != TurningSide::Outside {
        return bad(format!("tool {} cuts inside: {what} takes a thread insert that cuts outside", tool.number));
    }
    turning.thread.as_ref().ok_or_else(|| Error::BadValue(format!("tool {} has no thread profile", tool.number)))
}

/// How many passes a thread of `pitch` mm is cut in by default: the middle of ISCAR's ranges (`research/turning.md` §7),
/// between them by the pitch.
pub fn passes_for(pitch: f64) -> u32 {
    const TABLE: [(f64, f64); 8] = [(0.5, 5.0), (1.0, 7.0), (1.5, 8.0), (2.0, 10.0), (2.5, 11.0), (3.0, 12.0), (4.0, 15.0), (6.0, 16.0)];
    let n = match TABLE.iter().position(|&(p, _)| pitch <= p) {
        Some(0) => 4.0_f64.max(TABLE[0].1 * pitch / TABLE[0].0).min(TABLE[0].1),
        Some(k) => {
            let ((p0, n0), (p1, n1)) = (TABLE[k - 1], TABLE[k]);
            n0 + (n1 - n0) * (pitch - p0) / (p1 - p0)
        }
        None => TABLE[TABLE.len() - 1].1,
    };
    n.round().clamp(1.0, f64::from(MAX_PASSES)) as u32
}

/// The depth after each pass of a thread `depth` mm deep in `n` passes of the same chip area: `depth`·√(k/n). Fewer passes
/// while the last would be thinner than [`MIN_LAST_PASS`].
pub fn pass_depths(depth: f64, n: u32) -> Vec<f64> {
    let mut n = n.max(1);
    while n > 1 && depth * (1.0 - (f64::from(n - 1) / f64::from(n)).sqrt()) < MIN_LAST_PASS {
        n -= 1;
    }
    (1..=n).map(|k| depth * (f64::from(k) / f64::from(n)).sqrt()).collect()
}

impl TurnThreadOp {
    /// Checks the parameters, with `tool` to thread with: a lathe's thread insert that cuts outside.
    pub fn validate(&self, tool: &Tool) -> Result<()> {
        let bad = |m: String| Err(Error::BadValue(m));
        outside_thread_insert(tool, "Thread on a lathe")?;
        if !within(self.major, 0.1, MAX_COORDINATE) || !within(self.pitch, 0.05, MAX_LEAD) {
            return bad(format!("the major diameter must be 0.1 to {MAX_COORDINATE} mm and the pitch 0.05 to {MAX_LEAD} mm"));
        }
        if !within(self.z_start, -MAX_COORDINATE, MAX_COORDINATE) || !within(self.z_end, -MAX_COORDINATE, MAX_COORDINATE) {
            return bad(format!("where the thread starts and ends must be within {MAX_COORDINATE} mm"));
        }
        if !self.starts.is_none_or(|s| (1..=MAX_STARTS).contains(&s)) {
            return bad(format!("a thread has 1 to {MAX_STARTS} starts"));
        }
        if !self.passes.is_none_or(|n| (1..=MAX_PASSES).contains(&n)) || !self.spring_passes.is_none_or(|n| n <= MAX_SPRING_PASSES) {
            return bad(format!("a thread is cut in 1 to {MAX_PASSES} passes, with up to {MAX_SPRING_PASSES} spring passes"));
        }
        if !within(self.first_depth, 1e-3, MAX_COORDINATE) {
            return bad("the first pass's depth must be above 0".into());
        }
        if !within(self.pull_out, 0.0, MAX_LEADS) || !within(self.run_in, 0.5, MAX_LEADS) || !within(self.clearance, 0.0, MAX_CLEAR) {
            return bad(format!(
                "the pull-out must be 0 to {MAX_LEADS} leads, the run-in 0.5 to {MAX_LEADS} leads and the clearance 0 to {MAX_CLEAR} mm"
            ));
        }
        check_turning(self.top_speed, self.surface_speed, None)
    }

    /// The thread typed in the operation, its minor diameter by the rule for `angle`; `None` when it is the model's or not
    /// all of it is typed.
    pub fn typed(&self, angle: f64) -> Option<ThreadToCut> {
        if self.feature.is_some() {
            return None;
        }
        let (major, pitch, z_start, z_end) = (self.major?, self.pitch?, self.z_start?, self.z_end?);
        Some(ThreadToCut {
            major,
            minor: ThreadToCut::minor_by_rule(major, pitch, angle),
            pitch,
            starts: self.starts.unwrap_or(1),
            left_hand: self.left_hand.unwrap_or(false),
            angle,
            z_start,
            z_end,
        })
    }

    /// The toolpath from `start` (where the tool is; `None` for its waiting point) for `tool` in a turning setup placed at
    /// `placement`, cutting `thread`.
    pub fn toolpath(&self, start: Option<Vec3>, tool: &Tool, placement: &Placement, thread: &ThreadToCut) -> Result<TurnThreaded> {
        self.validate(tool)?;
        let bad = |m: String| Err(Error::BadValue(m));
        if !placement.round {
            return bad("Thread on a lathe needs a turning setup with bar stock".into());
        }
        let profile = outside_thread_insert(tool, "Thread on a lathe")?;
        let turning = tool.turning.as_ref().ok_or_else(|| Error::BadValue("not a lathe's tool".into()))?;
        let t = *thread;
        let lead = t.lead();
        let depth = t.depth();
        let numbers = [t.major, t.minor, t.pitch, t.angle, t.z_start, t.z_end];
        if numbers.iter().any(|v| !v.is_finite()) || !(t.minor > 0.0 && depth > 0.0) || !(lead > 0.0 && lead <= MAX_LEAD) {
            return bad(format!(
                "the thread must have a major diameter above its minor ({:.3} and {:.3} mm) and a lead of up to {MAX_LEAD} mm",
                t.major, t.minor
            ));
        }
        if !(t.z_start > t.z_end) {
            return bad("a thread starts toward the free end and ends toward the chuck: its start's Z must be above its end's".into());
        }
        if !(1..=MAX_STARTS).contains(&t.starts) {
            return bad(format!("a thread has 1 to {MAX_STARTS} starts"));
        }
        let mut warnings = Vec::new();
        let mut notes = Vec::new();
        if (profile.angle - t.angle).abs() > 0.5 {
            warnings.push(Warning {
                about: About::Tool,
                text: format!(
                    "the insert's angle ({:.1}°) is not the thread's ({:.1}°): its flanks will not be the thread's",
                    profile.angle, t.angle
                ),
            });
        }
        if t.pitch < profile.min_pitch - 1e-9 || t.pitch > profile.max_pitch + 1e-9 {
            warnings.push(Warning {
                about: About::Tool,
                text: format!(
                    "the pitch ({:.3} mm) is outside what the insert cuts ({:.3} to {:.3} mm): its point may be too wide or too narrow",
                    t.pitch, profile.min_pitch, profile.max_pitch
                ),
            });
        }
        // The passes.
        let mut depths = match (self.passes, self.first_depth) {
            (Some(n), _) => pass_depths(depth, n),
            (None, Some(first)) => {
                let n = ((depth / first).powi(2) - 1e-9).ceil().clamp(1.0, f64::from(MAX_PASSES)) as u32;
                pass_depths(depth, n)
            }
            (None, None) => pass_depths(depth, passes_for(t.pitch)),
        };
        depths.extend(std::iter::repeat_n(depth, self.spring_passes.unwrap_or(0) as usize));
        // The spindle: a constant speed, the surface speed's at the major diameter, under the top speed.
        let data = tool.cutting_data.first();
        let surface_speed = match (self.surface_speed, data) {
            (Some(v), _) => v,
            (None, Some(d)) => d.surface_speed,
            (None, None) => {
                notes.push(format!("tool {} has no cutting data: {START_SURFACE_SPEED} m/min was used", tool.number));
                START_SURFACE_SPEED
            }
        };
        let machine_top = placement.max_rpm;
        let top_speed = self.top_speed.unwrap_or(DEFAULT_TOP_SPEED.min(machine_top));
        if top_speed > machine_top + 1e-9 {
            warnings.push(Warning {
                about: About::Tool,
                text: format!(
                    "the top speed ({top_speed:.0} rev/min) is above the machine's ({machine_top:.0} rev/min): the control holds it at its own"
                ),
            });
        }
        // The slide moves a lead each revolution: by default the spindle is held so it moves no faster than the check, said;
        // a speed typed is the machinist's, warned of above it.
        let mut rpm = (1000.0 * surface_speed / (std::f64::consts::PI * t.major)).min(top_speed).round().max(1.0);
        let held = (THREAD_FEED_CHECK / lead).floor().max(1.0);
        if rpm > held {
            if self.surface_speed.is_none() && self.top_speed.is_none() {
                notes.push(format!(
                    "the spindle is held at {held:.0} rev/min so the slide moves no faster than {THREAD_FEED_CHECK:.0} mm/min (125 in/min) threading a {lead:.3} mm lead; type a speed to go faster where the machine can"
                ));
                rpm = held;
            } else {
                let feed = rpm * lead;
                warnings.push(Warning {
                    about: About::Tool,
                    text: format!(
                        "the slide moves {feed:.0} mm/min threading ({rpm:.0} rev/min, a {lead:.3} mm lead): above about {THREAD_FEED_CHECK:.0} mm/min (125 in/min) a lathe may not hold the lead; check your machine's, or slow the spindle"
                    ),
                });
            }
        }
        let direction = if turning.hand == Hand::Left { SpindleDirection::CounterClockwise } else { SpindleDirection::Clockwise };
        // Which way it cuts: toward the chuck, a left-hand thread away from it.
        let (z_in, z_out, way) = if t.left_hand { (t.z_end, t.z_start, 1.0) } else { (t.z_start, t.z_end, -1.0) };
        let clear = self.clearance.unwrap_or(DEFAULT_TURN_CLEARANCE);
        let run = (self.run_in.unwrap_or(RUN_IN_LEADS) * lead).max(if t.left_hand { 0.0 } else { clear });
        let pull = (self.pull_out.unwrap_or(PULL_OUT_LEADS) * lead).min(z_in.max(z_out) - z_in.min(z_out));
        if t.left_hand {
            notes.push(format!(
                "a left-hand thread is cut away from the chuck: each pass starts {run:.3} mm behind the thread's end, where the part must have a relief groove"
            ));
        }
        let radius = 0.5 * (placement.stock.max.x - placement.stock.min.x);
        let x_out = radius.max(0.5 * t.major) + clear;
        let flank = match self.infeed.unwrap_or_default() {
            Infeed::Flank => (0.5 * t.angle - FLANK_OFF).max(0.0).to_radians().tan(),
            Infeed::Radial => 0.0,
        };
        let at = |x: f64, z: f64| Vec3 { x, y: 0.0, z };
        let mut moves = vec![Move::ToolChange { tool: tool.number }, Move::FeedPerRev { on: true }, Move::Spindle { rpm, direction }];
        if tool.coolant != Coolant::Off {
            moves.push(Move::Coolant { mode: tool.coolant });
        }
        let first_z = z_in - way * run;
        moves.push(Move::Rapid { to: at(x_out, first_z) });
        for k in 0..t.starts {
            // Each start a pitch further back along the way it cuts.
            let phase = f64::from(k) * t.pitch;
            for &d in &depths {
                let x = 0.5 * t.major - d;
                let z_from = z_in - way * (run + phase) + way * d * flank;
                moves.push(Move::Rapid { to: at(x_out, z_from) });
                moves.push(Move::Rapid { to: at(x, z_from) });
                if pull > 1e-9 {
                    moves.push(Move::Thread { to: at(x, z_out - way * pull), lead });
                    moves.push(Move::Thread { to: at(x + pull, z_out), lead });
                } else {
                    moves.push(Move::Thread { to: at(x, z_out), lead });
                }
                moves.push(Move::Rapid { to: at(x_out, z_out) });
            }
        }
        moves.push(Move::Rapid { to: at(x_out, first_z) });
        moves.extend(ending(tool));
        let toolpath = Toolpath { start: start.unwrap_or(at(x_out, first_z)), moves };
        toolpath.validate()?;
        Ok(TurnThreaded { toolpath, depths, minor: t.minor, depth, lead, rpm, surface_speed, top_speed, warnings, notes })
    }
}

#[cfg(test)]
#[path = "turn_thread_tests.rs"]
mod tests;
