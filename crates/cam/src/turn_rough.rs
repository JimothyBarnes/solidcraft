//! Rough turning, outside (decision 0079 of the CAM work): the bar taken down to the part's profile and what is left for the
//! finish, in passes along Z, each a depth of cut deeper, from before the bar's face to where it meets the part, with a 45°
//! pull-off; then a pass along the profile at what is left takes off the steps. Its toolpath is worked out from the turning
//! setup's placement, the tool and the part's profile ([`TurnedProfile`]), never stored.
//!
//! The toolpath is the path of the tool's imaginary tip (tip direction 3) in the setup's XZ plane, as Face's is: the profile
//! is grown by the nose radius and moved back to the tip, so tapers and arcs come out as drawn.

use serde::{Deserialize, Serialize};
use solidcraft_geom::Seg2Geom;
use solidcraft_kernel_api::{Seg2, Vec2, Vec3};

use crate::placement::Placement;
use crate::tool::Tool;
use crate::toolpath::{ArcDirection, Move, Plane, Toolpath};
use crate::turn_face::{DEFAULT_TURN_CLEARANCE, check_turning, ending, outside_insert, spindle, starting};
use crate::turn_profile::{TurnedProfile, pass_end, tip_boundary, tip_path};
use crate::units::MAX_COORDINATE;
use crate::warning::{About, Warning};
use crate::{Error, Result};

/// The depth of cut a side unless the operation says, mm (`research/turning.md` §4: Haas's G71 default is 2.5).
pub const DEFAULT_ROUGH_DEPTH: f64 = 2.0;
/// What is left for the finish unless the operation says, mm: a radius on the diameters, along Z on the faces.
pub const DEFAULT_LEAVE_X: f64 = 0.2;
pub const DEFAULT_LEAVE_Z: f64 = 0.1;
/// How far each pass pulls off at 45° before it goes back, mm.
pub const DEFAULT_PULL_OFF: f64 = 0.5;
/// The most passes one roughing may take.
pub const MAX_ROUGH_PASSES: usize = 1_000;
const MIN_STEP: f64 = 1e-3;
const MAX_CLEAR: f64 = 1_000.0;

/// The parameters of Rough (outside) on a lathe; each one not given is its default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnRoughOp {
    /// The depth of cut a side, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<f64>,
    /// What is left for the finish on the diameters (a radius) and on the faces, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leave_x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leave_z: Option<f64>,
    /// How far each pass pulls off at 45°, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull_off: Option<f64>,
    /// How far from the stock the tool waits, in X above it and in Z before its face, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clearance: Option<f64>,
    /// Where to stop toward the chuck, a Z (default the part's back).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_z: Option<f64>,
    /// Whether a last pass follows the profile at what is left (default yes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_pass: Option<bool>,
    /// The top speed, rev/min, the surface speed, m/min, and the feed a revolution, mm, in place of the tool's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed_per_rev: Option<f64>,
}

/// A roughing worked out.
#[derive(Clone, Debug, PartialEq)]
pub struct TurnRoughed {
    pub toolpath: Toolpath,
    /// Each pass along Z: the tip's X and the Z it stops at.
    pub passes: Vec<(f64, f64)>,
    /// Whether the last pass along the profile was made.
    pub profile_pass: bool,
    pub surface_speed: f64,
    pub top_speed: f64,
    pub feed_per_rev: f64,
    pub warnings: Vec<Warning>,
    pub notes: Vec<String>,
}

impl TurnRoughOp {
    /// Checks the parameters, with `tool` to rough with: a lathe's insert tool that cuts outside.
    pub fn validate(&self, tool: &Tool) -> Result<()> {
        let bad = |m: String| Err(Error::BadValue(m));
        outside_insert(tool, "Rough on a lathe")?;
        let within = |v: Option<f64>, lo: f64, hi: f64| v.is_none_or(|v| (lo..=hi).contains(&v));
        if !within(self.depth, MIN_STEP, MAX_COORDINATE) {
            return bad(format!("the depth of cut must be at least {MIN_STEP} mm"));
        }
        if !within(self.leave_x, 0.0, MAX_COORDINATE) || !within(self.leave_z, 0.0, MAX_COORDINATE) {
            return bad("what is left for the finish must be 0 or more".into());
        }
        if !within(self.pull_off, 0.0, MAX_CLEAR) || !within(self.clearance, 0.0, MAX_CLEAR) {
            return bad(format!("the pull-off and the clearance must be 0 to {MAX_CLEAR} mm"));
        }
        if !within(self.stop_z, -MAX_COORDINATE, MAX_COORDINATE) {
            return bad(format!("the Z to stop at must be finite and within {MAX_COORDINATE} mm"));
        }
        check_turning(self.top_speed, self.surface_speed, self.feed_per_rev)
    }

    /// The toolpath from `start` (where the tool is; `None` for its waiting point above the stock and before its face) for
    /// `tool` in a turning setup placed at `placement`, roughing the part whose profile is `profile`.
    pub fn toolpath(&self, start: Option<Vec3>, tool: &Tool, placement: &Placement, profile: &TurnedProfile) -> Result<TurnRoughed> {
        self.validate(tool)?;
        let bad = |m: String| Err(Error::BadValue(m));
        if !placement.round {
            return bad("Rough on a lathe needs a turning setup with bar stock".into());
        }
        let turning = outside_insert(tool, "Rough on a lathe")?;
        let nose = turning.nose_radius();
        let (leave_x, leave_z) = (self.leave_x.unwrap_or(DEFAULT_LEAVE_X), self.leave_z.unwrap_or(DEFAULT_LEAVE_Z));
        let depth = self.depth.unwrap_or(DEFAULT_ROUGH_DEPTH);
        let pull = self.pull_off.unwrap_or(DEFAULT_PULL_OFF);
        let clear = self.clearance.unwrap_or(DEFAULT_TURN_CLEARANCE);
        let stop = self.stop_z.unwrap_or(profile.back);
        let stock = placement.stock;
        let radius = 0.5 * (stock.max.x - stock.min.x);
        let (x_out, z_start) = (radius + clear, stock.max.z.max(profile.front) + clear);
        // The deepest level: the part's smallest radius and what is left.
        let floor = profile.outside.iter().map(lowest).fold(f64::INFINITY, f64::min) + leave_x;
        if !(floor < radius - 1e-9) {
            return bad(format!(
                "nothing to rough: the bar's radius ({radius:.3} mm) is not above the part's smallest and what is left ({floor:.3} mm)"
            ));
        }
        let count = ((radius - floor) / depth - 1e-9).ceil().max(1.0);
        if !(count <= MAX_ROUGH_PASSES as f64) {
            return bad(format!("{:.3} mm in cuts of {depth} mm takes more than {MAX_ROUGH_PASSES} passes", radius - floor));
        }
        let levels: Vec<f64> = (1..=count as usize).map(|k| (radius - depth * k as f64).max(floor)).collect();
        let boundary = tip_boundary(profile, nose, leave_x, leave_z)?;
        let s = spindle(tool, turning, placement, [self.surface_speed, self.top_speed, self.feed_per_rev]);
        let f = s.feed_per_rev;
        let at = |x: f64, z: f64| Vec3 { x, y: 0.0, z };
        let mut moves = starting(tool, &s);
        moves.push(Move::Rapid { to: at(x_out, z_start) });
        let mut passes = Vec::new();
        for &x in &levels {
            // A level that meets the front face before the part's outside has nothing of the outside to take.
            let end = pass_end(&boundary, x, z_start).unwrap_or(stop).max(stop);
            if end >= profile.front - 1e-9 {
                continue;
            }
            moves.push(Move::Rapid { to: at(x, z_start) });
            moves.push(Move::Linear { to: at(x, end), feed: f });
            moves.push(Move::Linear { to: at(x + pull, end + pull), feed: f });
            moves.push(Move::Rapid { to: at(x + pull, z_start) });
            passes.push((x, end));
        }
        let mut warnings = s.warnings.clone();
        let mut notes = s.notes.clone();
        // A fall toward the chuck is left for a tool that reaches (a groove for a blade): said; what is left at the end of
        // the setup is the simulation's to check (decision 0080).
        notes.extend(falls(profile, stop));
        // The last pass along the profile at what is left, from the front face's corner to the stop.
        let profile_pass = self.profile_pass.unwrap_or(true);
        if profile_pass {
            let path = tip_path(profile, nose, leave_x, leave_z, stop)?;
            let followed = followable(&path, turning.trailing_edge_angle());
            let angle = turning.trailing_edge_angle().unwrap_or(0.0);
            warnings.extend(followed.stopped.map(|z| Warning {
                about: About::Passes,
                text: format!(
                    "the profile falls toward the chuck at Z {z:.3} more steeply than the tool's trailing edge ({angle:.1}°) can follow: the pass along it stops there"
                ),
            }));
            notes.extend(followed.bridged.iter().map(|(from, to, _)| {
                format!("the pass along the profile goes over the fall from Z {from:.3} to Z {to:.3}, too steep for the tool's trailing edge ({angle:.1}°)")
            }));
            let path = followed.path;
            if let (Some(first), Some(last)) = (path.first().map(Seg2Geom::start), path.last().map(Seg2Geom::end)) {
                moves.push(Move::Rapid { to: at(first.y, z_start) });
                moves.push(Move::Linear { to: at(first.y, first.x), feed: f });
                moves.extend(path_moves(&path, f));
                moves.push(Move::Linear { to: at(last.y + pull, last.x + pull), feed: f });
                moves.push(Move::Rapid { to: at(x_out, last.x + pull) });
            }
        }
        moves.push(Move::Rapid { to: at(x_out, z_start) });
        moves.extend(ending(tool));
        let toolpath = Toolpath { start: start.unwrap_or(at(x_out, z_start)), moves };
        toolpath.validate()?;
        Ok(TurnRoughed { toolpath, passes, profile_pass, surface_speed: s.surface_speed, top_speed: s.top_speed, feed_per_rev: f, warnings, notes })
    }
}

/// The least radius `seg` comes to.
fn lowest(seg: &Seg2) -> f64 {
    (0..=16).map(|k| seg.point_at(f64::from(k) / 16.0).y).fold(f64::INFINITY, f64::min)
}

/// Where the profile falls toward the chuck before `stop` (a groove, an undercut): roughing passes stop at the wall before
/// it, and what is below is left for a tool that can reach it. One note a fall.
fn falls(profile: &TurnedProfile, stop: f64) -> Vec<String> {
    let mut out = Vec::new();
    let mut high = f64::NEG_INFINITY;
    for seg in &profile.outside {
        let (a, b) = (seg.start(), seg.end());
        if a.x <= stop {
            break;
        }
        high = high.max(a.y);
        if b.y < high - 1e-6 && b.x < a.x {
            out.push(format!(
                "the part's profile falls toward the chuck at Z {:.3}: the passes along Z stop at the wall before it, and leave {:.3} mm below for a tool that can reach",
                a.x,
                high - b.y
            ));
            high = b.y.max(high);
        }
    }
    out
}

/// What of a path a tool can follow (see [`followable`]).
pub(crate) struct Followed {
    /// The path as the tool follows it.
    pub path: Vec<Seg2>,
    /// The Z where it stops, at a fall toward the chuck that does not come back up.
    pub stopped: Option<f64>,
    /// Each fall it passes over, at the level it fell from: the Z it leaves the path at, the Z it comes back to it, and the
    /// level (the tip's distance from the axis).
    pub bridged: Vec<(f64, f64, f64)>,
}

/// `path` as a tool whose trailing edge leaves the angle `trailing` (degrees, from the -Z direction down) can follow it: a
/// fall toward the chuck steeper than that would drag the trailing edge through the part, so the tool passes over it at the
/// level it fell from, to where the path comes back up to that level (a groove, left for a blade, as decision 0081 has it),
/// or stops there when the path does not come back up.
pub(crate) fn followable(path: &[Seg2], trailing: Option<f64>) -> Followed {
    let Some(limit) = trailing else { return Followed { path: path.to_vec(), stopped: None, bridged: Vec::new() } };
    let steepest = |seg: &Seg2| {
        (0..8)
            .map(|k| {
                let (a, b) = (seg.point_at(f64::from(k) / 8.0), seg.point_at(f64::from(k + 1) / 8.0));
                let (back, down) = (a.x - b.x, a.y - b.y);
                if down > 1e-9 && back >= -1e-9 { down.atan2(back.max(0.0)).to_degrees() } else { 0.0 }
            })
            .fold(0.0, f64::max)
    };
    let mut out = Vec::new();
    let mut bridged = Vec::new();
    let (mut k, mut rest) = (0, None);
    while let Some(seg) = rest.take().or_else(|| path.get(k).copied()) {
        if steepest(&seg) <= limit + 1e-6 {
            out.push(seg);
            k += 1;
            continue;
        }
        let from = seg.start();
        let Some((j, t)) = comes_back(path, k, &seg, from.y) else {
            return Followed { path: out, stopped: Some(from.x), bridged };
        };
        let back_on = if j == k { seg } else { path[j] };
        let to = back_on.point_at(t);
        if from.x - to.x > 1e-9 {
            out.push(Seg2::Line { a: from, b: Vec2 { x: to.x, y: from.y } });
        }
        bridged.push((from.x, to.x, from.y));
        k = j + 1;
        // What is left of the segment it comes back on, unless that is nothing.
        let left = back_on.part(t, 1.0);
        if left.length() > 1e-6 {
            (k, rest) = (j, Some(left));
        }
    }
    Followed { path: out, stopped: None, bridged }
}

/// Where `path`, from its `k`th segment (`first` in its place), having fallen below `level`, first comes back up to it: the
/// segment's index and the parameter along it.
fn comes_back(path: &[Seg2], k: usize, first: &Seg2, level: f64) -> Option<(usize, f64)> {
    const SAMPLES: u32 = 64;
    let mut below = false;
    for (j, &next) in path.iter().enumerate().skip(k) {
        let seg = if j == k { *first } else { next };
        let mut before = 0.0;
        for i in 0..=SAMPLES {
            let t = f64::from(i) / f64::from(SAMPLES);
            let y = seg.point_at(t).y;
            if y < level - 1e-6 {
                below = true;
            } else if below && y >= level - 1e-9 {
                // Between the sample below and this one, where it is at the level.
                let (mut lo, mut hi) = (before, t);
                for _ in 0..50 {
                    let mid = 0.5 * (lo + hi);
                    if seg.point_at(mid).y >= level - 1e-9 { hi = mid } else { lo = mid }
                }
                return Some((j, hi));
            }
            before = t;
        }
    }
    None
}

/// The moves along `path` (the tip's, in the profile's coordinates: x along the axis, y from it) at the feed `feed`.
pub(crate) fn path_moves(path: &[Seg2], feed: f64) -> Vec<Move> {
    let at = |p: Vec2| Vec3 { x: p.y, y: 0.0, z: p.x };
    path.iter()
        .map(|seg| match *seg {
            Seg2::Arc { center, sweep, .. } => Move::Arc {
                to: at(seg.end()),
                center: at(center),
                plane: Plane::Zx,
                direction: if sweep >= 0.0 { ArcDirection::CounterClockwise } else { ArcDirection::Clockwise },
                feed,
            },
            _ => Move::Linear { to: at(seg.end()), feed },
        })
        .collect()
}

#[cfg(test)]
#[path = "turn_rough_tests.rs"]
mod tests;
