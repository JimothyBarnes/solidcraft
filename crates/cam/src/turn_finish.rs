//! Finish turning, outside (decision 0079 of the CAM work): one pass along the part's profile with nothing left, from the
//! front face's outer corner round it and along the outside to where it stops, the tool's nose radius compensated in the
//! toolpath (the path is the imaginary tip's, tip direction 3, so tapers and arcs come out as drawn). Its toolpath is worked
//! out from the turning setup's placement, the tool and the part's profile, never stored.

use serde::{Deserialize, Serialize};
use solidcraft_geom::Seg2Geom;
use solidcraft_kernel_api::{Seg2, Vec3};

use crate::placement::Placement;
use crate::tool::Tool;
use crate::toolpath::{Move, Toolpath};
use crate::turn_face::{DEFAULT_TURN_CLEARANCE, check_turning, ending, outside_insert, spindle, starting};
use crate::turn_profile::{TurnedProfile, tip_path};
use crate::turn_rough::{DEFAULT_PULL_OFF, followable, path_moves};
use crate::units::MAX_COORDINATE;
use crate::warning::{About, Warning};
use crate::{Error, Result};

const MAX_CLEAR: f64 = 1_000.0;

/// The parameters of Finish (outside) on a lathe; each one not given is its default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnFinishOp {
    /// How far from the stock the tool waits, in X above it and in Z before its face, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clearance: Option<f64>,
    /// How far the pass pulls off at 45° at its end, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull_off: Option<f64>,
    /// Where to stop toward the chuck, a Z (default the part's back).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_z: Option<f64>,
    /// The top speed, rev/min, the surface speed, m/min, and the feed a revolution, mm, in place of the tool's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed_per_rev: Option<f64>,
}

/// A finish worked out.
#[derive(Clone, Debug, PartialEq)]
pub struct TurnFinished {
    pub toolpath: Toolpath,
    /// How long the pass along the profile is, mm, and the theoretical peak-to-valley height its feed and the nose leave,
    /// µm (`research/turning.md` §3: f² / 8r).
    pub length: f64,
    pub roughness: f64,
    pub surface_speed: f64,
    pub top_speed: f64,
    pub feed_per_rev: f64,
    pub warnings: Vec<Warning>,
    pub notes: Vec<String>,
}

impl TurnFinishOp {
    /// Checks the parameters, with `tool` to finish with: a lathe's insert tool that cuts outside.
    pub fn validate(&self, tool: &Tool) -> Result<()> {
        let bad = |m: String| Err(Error::BadValue(m));
        outside_insert(tool, "Finish on a lathe")?;
        let within = |v: Option<f64>, lo: f64, hi: f64| v.is_none_or(|v| (lo..=hi).contains(&v));
        if !within(self.pull_off, 0.0, MAX_CLEAR) || !within(self.clearance, 0.0, MAX_CLEAR) {
            return bad(format!("the pull-off and the clearance must be 0 to {MAX_CLEAR} mm"));
        }
        if !within(self.stop_z, -MAX_COORDINATE, MAX_COORDINATE) {
            return bad(format!("the Z to stop at must be finite and within {MAX_COORDINATE} mm"));
        }
        check_turning(self.top_speed, self.surface_speed, self.feed_per_rev)
    }

    /// The toolpath from `start` (where the tool is; `None` for its waiting point above the stock and before its face) for
    /// `tool` in a turning setup placed at `placement`, finishing the part whose profile is `profile`.
    pub fn toolpath(&self, start: Option<Vec3>, tool: &Tool, placement: &Placement, profile: &TurnedProfile) -> Result<TurnFinished> {
        self.validate(tool)?;
        if !placement.round {
            return Err(Error::BadValue("Finish on a lathe needs a turning setup with bar stock".into()));
        }
        let turning = outside_insert(tool, "Finish on a lathe")?;
        let nose = turning.nose_radius();
        let pull = self.pull_off.unwrap_or(DEFAULT_PULL_OFF);
        let clear = self.clearance.unwrap_or(DEFAULT_TURN_CLEARANCE);
        let stop = self.stop_z.unwrap_or(profile.back);
        let stock = placement.stock;
        let radius = 0.5 * (stock.max.x - stock.min.x);
        let (x_out, z_start) = (radius + clear, stock.max.z.max(profile.front) + clear);
        let s = spindle(tool, turning, placement, [self.surface_speed, self.top_speed, self.feed_per_rev]);
        let f = s.feed_per_rev;
        let mut warnings = s.warnings.clone();
        let path = tip_path(profile, nose, 0.0, 0.0, stop)?;
        let followed = followable(&path, turning.trailing_edge_angle());
        let angle = turning.trailing_edge_angle().unwrap_or(0.0);
        warnings.extend(followed.stopped.map(|z| Warning {
            about: About::Passes,
            text: format!(
                "the profile falls toward the chuck at Z {z:.3} more steeply than the tool's trailing edge ({angle:.1}°) can follow: the finish stops there"
            ),
        }));
        let mut notes = s.notes.clone();
        // A fall it goes over is a groove for a blade (decision 0081): said, not a warning; what is left at the end of the
        // setup is the simulation's to say.
        notes.extend(followed.bridged.iter().map(|(from, to, _)| {
            format!("the finish goes over the fall from Z {from:.3} to Z {to:.3}, too steep for the tool's trailing edge ({angle:.1}°): a groove is cut with a blade (Groove on a lathe)")
        }));
        let path = followed.path;
        // An inside round smaller than the nose: the nose rounds it bigger.
        for seg in &profile.outside {
            if let Seg2::Arc { radius, sweep, center, .. } = *seg
                && sweep < 0.0
                && radius < nose - 1e-9
            {
                warnings.push(Warning {
                    about: About::Tool,
                    text: format!(
                        "the round of {radius:.3} mm at Z {:.3} is smaller than the tool's nose ({nose:.3} mm): it is left as the nose rounds it",
                        center.x
                    ),
                });
            }
        }
        let (Some(first), Some(last)) = (path.first().map(Seg2Geom::start), path.last().map(Seg2Geom::end)) else {
            return Err(Error::BadValue("the profile has nothing the tool can follow".into()));
        };
        let at = |x: f64, z: f64| Vec3 { x, y: 0.0, z };
        let mut moves = starting(tool, &s);
        // Before the face at the corner's height, in to the face, along the profile, off it at 45°, out and back.
        moves.push(Move::Rapid { to: at(x_out, z_start) });
        moves.push(Move::Rapid { to: at(first.y, z_start) });
        moves.push(Move::Linear { to: at(first.y, first.x), feed: f });
        moves.extend(path_moves(&path, f));
        moves.push(Move::Linear { to: at(last.y + pull, last.x + pull), feed: f });
        moves.push(Move::Rapid { to: at(x_out, last.x + pull) });
        moves.push(Move::Rapid { to: at(x_out, z_start) });
        moves.extend(ending(tool));
        let toolpath = Toolpath { start: start.unwrap_or(at(x_out, z_start)), moves };
        toolpath.validate()?;
        let length = path
            .iter()
            .map(|seg| {
                (0..16)
                    .map(|k| seg.point_at(f64::from(k) / 16.0))
                    .zip((1..=16).map(|k| seg.point_at(f64::from(k) / 16.0)))
                    .map(|(a, b)| (a.x - b.x).hypot(a.y - b.y))
                    .sum::<f64>()
            })
            .sum();
        let roughness = if nose > 0.0 { 1000.0 * f * f / (8.0 * nose) } else { f64::INFINITY };
        Ok(TurnFinished { toolpath, length, roughness, surface_speed: s.surface_speed, top_speed: s.top_speed, feed_per_rev: f, warnings, notes })
    }
}

#[cfg(test)]
#[path = "turn_finish_tests.rs"]
mod tests;
