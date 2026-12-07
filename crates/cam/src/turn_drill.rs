//! Drilling on a lathe's axis (decision 0083 of the CAM work): one of the design's drills in the turret at X 0, the work
//! turning at a constant speed (G97: in G96 the spindle would run to its limit at X 0), its tip along Z to the hole's depth,
//! in the milling Drill's cycles (decision 0008) written out as moves. Toolpaths lie in the WCS's XZ plane.
use serde::{Deserialize, Serialize};
use solidcraft_kernel_api::Vec3;

use crate::cycle::DrillCycle;
use crate::placement::Placement;
use crate::tool::{Tool, ToolKind};
use crate::toolpath::{Move, Toolpath};
use crate::turn_face::{DEFAULT_TOP_SPEED, DEFAULT_TURN_CLEARANCE, START_SURFACE_SPEED, check_turning, ending};
use crate::units::MAX_COORDINATE;
use crate::warning::{About, Warning};
use crate::{Coolant, Error, Result, SpindleDirection};

/// How far above the depth reached a peck comes back down at the rapid rate before it feeds on, mm.
pub const PECK_BACK: f64 = 0.5;
/// How far a chip break backs off, mm.
pub const CHIP_BACK: f64 = 0.2;
/// How far past the part's back a drill goes through, beyond its point, mm.
pub const THROUGH_PAST: f64 = 0.5;
const MAX_CLEAR: f64 = 1_000.0;
const MAX_PECKS: usize = 10_000;

/// The model's hole on the axis, as the engine reads it from the part's inside, in the setup's WCS.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoleOnAxis {
    /// The part's front, Z.
    pub front: f64,
    /// The hole's deepest point on the axis (a blind hole's bottom) or the part's back (a hole through), Z.
    pub end: f64,
    /// Whether it goes through.
    pub through: bool,
    /// Its smallest radius from the front to its end, mm.
    pub radius: f64,
    /// Whether its bottom is flat (a blind hole's, across the axis).
    pub flat_bottom: bool,
}

/// The parameters of Drill on a lathe; each one not given is its default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnDrillOp {
    /// Where the drill's tip goes, the WCS Z (none: to the model's hole on the axis).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip_z: Option<f64>,
    /// How it drills (none: straight to the depth, a reamer's fed back out).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycle: Option<DrillCycle>,
    /// How far before the face the drill starts and comes back to, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clearance: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed_per_rev: Option<f64>,
}

/// A hole on the axis worked out.
#[derive(Clone, Debug, PartialEq)]
pub struct TurnDrilled {
    pub toolpath: Toolpath,
    /// Where the tip goes, and where the full diameter reaches, Z.
    pub tip_z: f64,
    pub full_z: f64,
    pub rpm: f64,
    pub surface_speed: f64,
    pub top_speed: f64,
    pub feed_per_rev: f64,
    pub warnings: Vec<Warning>,
    pub notes: Vec<String>,
}

fn within(v: Option<f64>, lo: f64, hi: f64) -> bool {
    v.is_none_or(|v| (lo..=hi).contains(&v))
}

/// `tool`, a drill for the axis: a drill, spot drill or reamer with a diameter.
fn axis_drill(tool: &Tool) -> Result<()> {
    if !matches!(tool.kind, ToolKind::Drill | ToolKind::SpotDrill | ToolKind::Reamer) {
        return Err(Error::BadValue(format!(
            "tool {} is not a drill: Drill on a lathe takes a drill, a spot drill or a reamer, held on the spindle's axis",
            tool.number
        )));
    }
    if !(tool.geometry.diameter > 0.0 && tool.geometry.diameter <= MAX_COORDINATE) {
        return Err(Error::BadValue(format!("tool {} has no diameter", tool.number)));
    }
    Ok(())
}

/// How long a drill's point is: its radius over the tangent of half its tip angle (radians); none for a flat one.
pub fn point_length(tool: &Tool) -> f64 {
    let (r, angle) = (0.5 * tool.geometry.diameter, tool.geometry.tip_angle);
    if angle > 0.0 && angle < std::f64::consts::PI { r / (0.5 * angle).tan() } else { 0.0 }
}

impl TurnDrillOp {
    /// Checks the parameters, with `tool` to drill with.
    pub fn validate(&self, tool: &Tool) -> Result<()> {
        let bad = |m: String| Err(Error::BadValue(m));
        axis_drill(tool)?;
        if !within(self.tip_z, -MAX_COORDINATE, MAX_COORDINATE) || !within(self.clearance, 0.0, MAX_CLEAR) {
            return bad(format!("where the tip goes must be within {MAX_COORDINATE} mm, and the clearance 0 to {MAX_CLEAR} mm"));
        }
        match self.cycle {
            Some(DrillCycle::Peck { peck } | DrillCycle::ChipBreak { peck }) if !(0.01..=MAX_COORDINATE).contains(&peck) => {
                return bad("a peck must be at least 0.01 mm".into());
            }
            Some(DrillCycle::Drill { dwell } | DrillCycle::Ream { dwell }) if !(0.0..=60.0).contains(&dwell) => {
                return bad("a dwell must be 0 to 60 s".into());
            }
            Some(DrillCycle::Tap { .. }) => return bad("tapping on a lathe's axis comes later".into()),
            _ => {}
        }
        check_turning(self.top_speed, self.surface_speed, self.feed_per_rev)
    }

    /// The toolpath from `start` (where the tool is; `None` for its waiting point) for `tool` in a turning setup placed at
    /// `placement`, drilling `hole` (the model's, when it has one on the axis).
    pub fn toolpath(&self, start: Option<Vec3>, tool: &Tool, placement: &Placement, hole: Option<&HoleOnAxis>) -> Result<TurnDrilled> {
        self.validate(tool)?;
        let bad = |m: String| Err(Error::BadValue(m));
        if !placement.round {
            return bad("Drill on a lathe needs a turning setup with bar stock".into());
        }
        let (d, point) = (tool.geometry.diameter, point_length(tool));
        let (mut warnings, mut notes) = (Vec::new(), Vec::new());
        let tip_z = match (self.tip_z, hole) {
            (Some(z), _) => z,
            (None, Some(h)) if h.through => h.end - point - THROUGH_PAST,
            (None, Some(h)) => h.end,
            (None, None) => return bad("the part has no hole on the spindle's axis: type where the drill's tip goes".into()),
        };
        let front = hole.map_or(placement.model.max.z, |h| h.front);
        if !(tip_z < front) {
            return bad(format!("the drill's tip must go below the part's front (Z {front:.3}), not to Z {tip_z:.3}"));
        }
        if let Some(h) = hole {
            let (r, hr) = (0.5 * d, h.radius);
            if r > hr + 1e-6 {
                warnings.push(Warning {
                    about: About::Tool,
                    text: format!("the drill (Ø {d:.3}) is bigger than the hole (Ø {:.3}): it cuts the part", 2.0 * hr),
                });
            } else if r < hr - 1e-6 {
                notes.push(format!("the drill (Ø {d:.3}) leaves {:.3} mm on a side of the hole (Ø {:.3}) for Bore", hr - r, 2.0 * hr));
            }
            if h.flat_bottom && self.tip_z.is_none() && point > 0.0 {
                notes.push(format!(
                    "the hole's bottom is flat: the drill's point leaves its corner, its full diameter reaching Z {:.3}; bore or flatten it",
                    tip_z + point
                ));
            }
        }
        // The spindle: a constant speed, the surface speed's at the drill's diameter, under the top speed.
        let data = tool.cutting_data.first();
        let surface_speed = match (self.surface_speed, data) {
            (Some(v), _) => v,
            (None, Some(c)) => c.surface_speed,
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
        let rpm = (1000.0 * surface_speed / (std::f64::consts::PI * d)).min(top_speed).round().max(1.0);
        let feed = match (self.feed_per_rev, data) {
            (Some(v), _) => v,
            (None, Some(c)) => c.chip_load * f64::from(tool.flutes.max(1)),
            (None, None) => {
                notes.push(format!("tool {} has no cutting data: 0.1 mm a revolution was used", tool.number));
                0.1
            }
        };
        check_turning(None, None, Some(feed))?;
        let clear = self.clearance.unwrap_or(DEFAULT_TURN_CLEARANCE);
        let face = placement.stock.max.z.max(front);
        let z_clear = face + clear;
        let radius = 0.5 * (placement.stock.max.x - placement.stock.min.x);
        let x_out = radius + clear;
        let at = |z: f64| Vec3 { x: 0.0, y: 0.0, z };
        let mut moves = vec![
            Move::ToolChange { tool: tool.number },
            Move::FeedPerRev { on: true },
            Move::Spindle { rpm, direction: SpindleDirection::Clockwise },
        ];
        if tool.coolant != Coolant::Off {
            moves.push(Move::Coolant { mode: tool.coolant });
        }
        moves.push(Move::Rapid { to: Vec3 { x: x_out, y: 0.0, z: z_clear } });
        moves.push(Move::Rapid { to: at(z_clear) });
        let reamer = tool.kind == ToolKind::Reamer;
        let cycle = self.cycle.unwrap_or(if reamer { DrillCycle::Ream { dwell: 0.0 } } else { DrillCycle::Drill { dwell: 0.0 } });
        match cycle {
            DrillCycle::Drill { dwell } | DrillCycle::Ream { dwell } => {
                moves.push(Move::Linear { to: at(tip_z), feed });
                if dwell > 0.0 {
                    moves.push(Move::Dwell { seconds: dwell });
                }
                // A reamer is fed back out: a rapid out would drag a line down the finished wall.
                moves.push(if matches!(cycle, DrillCycle::Ream { .. }) {
                    Move::Linear { to: at(z_clear), feed }
                } else {
                    Move::Rapid { to: at(z_clear) }
                });
            }
            DrillCycle::Peck { peck } | DrillCycle::ChipBreak { peck } => {
                let full_out = matches!(cycle, DrillCycle::Peck { .. });
                // Pecks are counted from the part's front (faced, it is the bar's).
                let mut z = front;
                for _ in 0..MAX_PECKS {
                    let next = (z - peck).max(tip_z);
                    moves.push(Move::Linear { to: at(next), feed });
                    if next <= tip_z + 1e-9 {
                        break;
                    }
                    if full_out {
                        moves.push(Move::Rapid { to: at(z_clear) });
                        moves.push(Move::Rapid { to: at(next + PECK_BACK) });
                    } else {
                        moves.push(Move::Rapid { to: at(next + CHIP_BACK) });
                    }
                    z = next;
                }
                if !moves.last().is_some_and(|m| matches!(m, Move::Linear { to, .. } if to.z <= tip_z + 1e-9)) {
                    return bad(format!("more than {MAX_PECKS} pecks: make the peck longer"));
                }
                moves.push(Move::Rapid { to: at(z_clear) });
            }
            DrillCycle::Tap { .. } => return bad("tapping on a lathe's axis comes later".into()),
        }
        moves.push(Move::Rapid { to: Vec3 { x: x_out, y: 0.0, z: z_clear } });
        moves.extend(ending(tool));
        let toolpath = Toolpath { start: start.unwrap_or(Vec3 { x: x_out, y: 0.0, z: z_clear }), moves };
        toolpath.validate()?;
        Ok(TurnDrilled { toolpath, tip_z, full_z: tip_z + point, rpm, surface_speed, top_speed, feed_per_rev: feed, warnings, notes })
    }
}

#[cfg(test)]
#[path = "turn_drill_tests.rs"]
mod tests;
