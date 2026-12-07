//! Groove and Part-off on a lathe, outside (decision 0081 of the CAM work), with a grooving or parting blade (decision 0077:
//! its tip at its corner toward the chuck, the blade reaching its width toward the free end).
//!
//! Groove cuts the rectangular grooves of the part's profile: plunges from above the bar to the floor, the first against the
//! groove's back wall and the last against its front, none more than 0.75 of the blade's width over the last, then along the
//! floor between them. Part-off plunges at the part's back, the blade's free-end side on its back face, to past the centre (or
//! short of it), slowing near the centre, after an optional chamfer of the back edge with the blade's corner.

use serde::{Deserialize, Serialize};
use solidcraft_geom::Seg2Geom;
use solidcraft_kernel_api::{Seg2, Vec3};

use crate::placement::Placement;
use crate::tool::{Tool, ToolKind};
use crate::toolpath::{Move, Toolpath};
use crate::turn_face::{DEFAULT_TURN_CLEARANCE, check_turning, ending, spindle, starting};
use crate::turn_profile::TurnedProfile;
use crate::turning_tool::{Blade, TurningKind, TurningSide};
use crate::units::MAX_COORDINATE;
use crate::warning::{About, Warning};
use crate::{Error, Result};

/// How far a plunge is over the last at most, as a share of the blade's width (`research/turning.md` §6).
pub const GROOVE_OVERLAP: f64 = 0.75;
/// Where Part-off slows unless told, mm from the centre, and by how much its feed is cut there.
pub const PART_OFF_SLOW_FROM: f64 = 2.0;
pub const PART_OFF_SLOW_FEED: f64 = 0.5;
const MAX_CLEAR: f64 = 1_000.0;
const MAX_PLUNGES: usize = 10_000;

/// A rectangular groove of the profile: its walls along Z (front toward the free end), its floor and the lower of its tops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Groove {
    pub front: f64,
    pub back: f64,
    pub floor: f64,
    pub top: f64,
}

/// The rectangular grooves of `profile`'s outside: a wall down, a floor along Z, a wall up; and what else falls toward the
/// chuck (another shape), said.
pub fn grooves(profile: &TurnedProfile) -> (Vec<Groove>, Vec<String>) {
    let segs = &profile.outside;
    let vertical = |s: &Seg2| matches!(s, Seg2::Line { a, b } if (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() > 1e-9);
    let along = |s: &Seg2| matches!(s, Seg2::Line { a, b } if (a.y - b.y).abs() < 1e-9 && b.x < a.x);
    let (mut found, mut other) = (Vec::new(), Vec::new());
    let mut k = 0;
    while k < segs.len() {
        let s = &segs[k];
        let falls = s.end().y < s.start().y - 1e-9 && s.end().x <= s.start().x + 1e-9;
        if !falls {
            k += 1;
            continue;
        }
        if let (true, Some(floor), Some(up)) = (vertical(s), segs.get(k + 1), segs.get(k + 2))
            && along(floor)
            && vertical(up)
            && up.end().y > up.start().y
        {
            found.push(Groove { front: s.start().x, back: up.start().x, floor: floor.start().y, top: s.start().y.min(up.end().y) });
            k += 3;
            continue;
        }
        other.push(format!("the profile falls toward the chuck at Z {:.3} in a shape other than a rectangular groove: not grooved yet", s.start().x));
        k += 1;
    }
    (found, other)
}

/// `tool`'s blade, when it is a grooving or parting blade that cuts outside, as `what` takes; why not, when it is not.
fn outside_blade<'a>(tool: &'a Tool, what: &str) -> Result<&'a Blade> {
    let bad = |m: String| Err(Error::BadValue(m));
    let Some(turning) = tool.turning.as_ref().filter(|_| tool.kind == ToolKind::Turning) else {
        return bad(format!("tool {} is not a lathe's tool: {what} takes a grooving blade", tool.number));
    };
    if turning.kind != TurningKind::Groove {
        return bad(format!("tool {} is not a grooving blade: {what} takes one", tool.number));
    }
    if turning.side != TurningSide::Outside {
        return bad(format!("tool {} cuts inside: {what} takes a blade that cuts outside", tool.number));
    }
    turning.blade.as_ref().ok_or_else(|| Error::BadValue(format!("tool {} has no blade", tool.number)))
}

/// The parameters of Groove (outside) on a lathe; each one not given is its default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnGrooveOp {
    /// How deep each peck goes before the blade backs out a little, mm (none: each plunge in one go).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peck: Option<f64>,
    /// How long the blade stays at the floor, s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dwell: Option<f64>,
    /// How far from the stock the tool waits, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clearance: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed_per_rev: Option<f64>,
}

/// The parameters of Part-off on a lathe; each one not given is its default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnPartOffOp {
    /// Where to stop short of the centre, mm (none: through, past it by the blade's corner radius).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_short: Option<f64>,
    /// How far from the centre the feed is cut, mm, and to what share of itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slow_from: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slow_feed: Option<f64>,
    /// A 45° chamfer of the part's back edge before the cut through, mm (none by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chamfer: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clearance: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed_per_rev: Option<f64>,
}

/// A groove or part-off worked out.
#[derive(Clone, Debug, PartialEq)]
pub struct TurnGrooved {
    pub toolpath: Toolpath,
    /// Each plunge: the tip's Z and the X it goes to.
    pub plunges: Vec<(f64, f64)>,
    pub surface_speed: f64,
    pub top_speed: f64,
    pub feed_per_rev: f64,
    pub warnings: Vec<Warning>,
    pub notes: Vec<String>,
}

fn within(v: Option<f64>, lo: f64, hi: f64) -> bool {
    v.is_none_or(|v| (lo..=hi).contains(&v))
}

impl TurnGrooveOp {
    pub fn validate(&self, tool: &Tool) -> Result<()> {
        outside_blade(tool, "Groove on a lathe")?;
        if !within(self.peck, 1e-3, MAX_COORDINATE) || !within(self.dwell, 0.0, 60.0) || !within(self.clearance, 0.0, MAX_CLEAR) {
            return Err(Error::BadValue(format!(
                "the peck must be above 0, the dwell 0 to 60 s and the clearance 0 to {MAX_CLEAR} mm"
            )));
        }
        check_turning(self.top_speed, self.surface_speed, self.feed_per_rev)
    }

    /// The toolpath grooving `profile`'s rectangular grooves with `tool` in a turning setup placed at `placement`.
    pub fn toolpath(&self, start: Option<Vec3>, tool: &Tool, placement: &Placement, profile: &TurnedProfile) -> Result<TurnGrooved> {
        self.validate(tool)?;
        let blade = outside_blade(tool, "Groove on a lathe")?;
        let turning = tool.turning.as_ref().ok_or_else(|| Error::BadValue("not a lathe's tool".into()))?;
        let (found, other) = grooves(profile);
        let mut warnings: Vec<Warning> = other.into_iter().map(|text| Warning { about: About::Passes, text }).collect();
        if found.is_empty() {
            return Err(Error::BadValue("the part's profile has no rectangular groove to cut".into()));
        }
        let w = blade.width;
        let clear = self.clearance.unwrap_or(DEFAULT_TURN_CLEARANCE);
        let radius = 0.5 * (placement.stock.max.x - placement.stock.min.x);
        let (x_out, z_start) = (radius + clear, placement.stock.max.z.max(profile.front) + clear);
        let s = spindle(tool, turning, placement, [self.surface_speed, self.top_speed, self.feed_per_rev]);
        let f = s.feed_per_rev;
        warnings.extend(s.warnings.iter().cloned());
        let at = |x: f64, z: f64| Vec3 { x, y: 0.0, z };
        let mut moves = starting(tool, &s);
        moves.push(Move::Rapid { to: at(x_out, z_start) });
        let mut plunges = Vec::new();
        for g in &found {
            let width = g.front - g.back;
            if width < w - 1e-9 {
                warnings.push(Warning {
                    about: About::Tool,
                    text: format!("the groove at Z {:.3} is {width:.3} mm wide, narrower than the blade ({w:.3} mm): left", g.front),
                });
                continue;
            }
            if blade.corner_radius > 1e-9 {
                warnings.push(Warning {
                    about: About::Tool,
                    text: format!("the blade's corners round the groove's floor at Z {:.3} by {:.3} mm", g.front, blade.corner_radius),
                });
            }
            // Plunges from the back wall to the front, evenly, none more than 0.75 of the blade over the last.
            let span = width - w;
            let gaps = if span > 1e-9 { (span / (GROOVE_OVERLAP * w) - 1e-9).ceil().max(1.0) } else { 0.0 };
            if !(gaps < MAX_PLUNGES as f64) {
                return Err(Error::BadValue(format!("a groove {width:.3} wide takes more than {MAX_PLUNGES} plunges")));
            }
            let gaps = gaps as usize;
            let zs: Vec<f64> = (0..=gaps).map(|k| if gaps == 0 { g.back } else { g.back + span * k as f64 / gaps as f64 }).collect();
            for &z in &zs {
                moves.push(Move::Rapid { to: at(x_out, z) });
                moves.push(Move::Rapid { to: at(g.top + clear, z) });
                plunge(&mut moves, at, g.top + clear, g.floor, z, f, self.peck);
                if let Some(seconds) = self.dwell.filter(|d| *d > 0.0) {
                    moves.push(Move::Dwell { seconds });
                }
                moves.push(Move::Rapid { to: at(x_out, z) });
                plunges.push((z, g.floor));
            }
            // Along the floor between the walls, where there was more than one plunge.
            if zs.len() > 1 {
                let (last, first) = (zs[zs.len() - 1], zs[0]);
                moves.push(Move::Rapid { to: at(g.top + clear, last) });
                moves.push(Move::Linear { to: at(g.floor, last), feed: f });
                moves.push(Move::Linear { to: at(g.floor, first), feed: f });
                moves.push(Move::Rapid { to: at(x_out, first) });
            }
        }
        moves.push(Move::Rapid { to: at(x_out, z_start) });
        moves.extend(ending(tool));
        let toolpath = Toolpath { start: start.unwrap_or(at(x_out, z_start)), moves };
        toolpath.validate()?;
        Ok(TurnGrooved { toolpath, plunges, surface_speed: s.surface_speed, top_speed: s.top_speed, feed_per_rev: f, warnings, notes: s.notes })
    }
}

/// A plunge at `z` from `from` down to `to` (X), in pecks of `peck` when given: each peck backs out 0.2 mm (or half the peck)
/// and goes on.
fn plunge(moves: &mut Vec<Move>, at: impl Fn(f64, f64) -> Vec3, from: f64, to: f64, z: f64, feed: f64, peck: Option<f64>) {
    let Some(peck) = peck else {
        moves.push(Move::Linear { to: at(to, z), feed });
        return;
    };
    let back = (0.5 * peck).min(0.2);
    let mut x = from;
    while x - to > 1e-9 {
        x = (x - peck).max(to);
        moves.push(Move::Linear { to: at(x, z), feed });
        if x - to > 1e-9 {
            moves.push(Move::Rapid { to: at(x + back, z) });
            moves.push(Move::Rapid { to: at(x + 0.05_f64.min(back), z) });
        }
    }
}

impl TurnPartOffOp {
    pub fn validate(&self, tool: &Tool) -> Result<()> {
        outside_blade(tool, "Part-off on a lathe")?;
        if !within(self.stop_short, 0.0, MAX_COORDINATE)
            || !within(self.slow_from, 0.0, MAX_COORDINATE)
            || !within(self.slow_feed, 0.01, 1.0)
            || !within(self.chamfer, 0.0, MAX_COORDINATE)
            || !within(self.clearance, 0.0, MAX_CLEAR)
        {
            return Err(Error::BadValue("Part-off's distances must be 0 or more and its slow feed a share of 0.01 to 1".into()));
        }
        check_turning(self.top_speed, self.surface_speed, self.feed_per_rev)
    }

    /// The toolpath parting the part whose profile is `profile` off the bar with `tool` in a setup placed at `placement`.
    pub fn toolpath(&self, start: Option<Vec3>, tool: &Tool, placement: &Placement, profile: &TurnedProfile) -> Result<TurnGrooved> {
        self.validate(tool)?;
        let blade = outside_blade(tool, "Part-off on a lathe")?;
        let turning = tool.turning.as_ref().ok_or_else(|| Error::BadValue("not a lathe's tool".into()))?;
        let w = blade.width;
        let clear = self.clearance.unwrap_or(DEFAULT_TURN_CLEARANCE);
        let radius = 0.5 * (placement.stock.max.x - placement.stock.min.x);
        let (x_out, z_start) = (radius + clear, placement.stock.max.z.max(profile.front) + clear);
        // The blade's free-end side on the part's back face; the part's back edge where its outside ends.
        let z = profile.back - w;
        let edge = profile.outside.last().map_or(radius, |s| s.end().y);
        if z < placement.stock.min.z - 1e-9 {
            return Err(Error::BadValue(format!(
                "the bar ends {:.3} mm past the part's back: less than the blade's width ({w:.3}); give the setup more bar past the back",
                profile.back - placement.stock.min.z
            )));
        }
        let s = spindle(tool, turning, placement, [self.surface_speed, self.top_speed, self.feed_per_rev]);
        let f = s.feed_per_rev;
        let at = |x: f64, z: f64| Vec3 { x, y: 0.0, z };
        let mut moves = starting(tool, &s);
        moves.push(Move::Rapid { to: at(x_out, z_start) });
        moves.push(Move::Rapid { to: at(x_out, z) });
        // A 45° chamfer of the back edge with the blade's free-end corner: from c past the face, in to the bar's edge, and
        // down along the chamfer to the face.
        if let Some(c) = self.chamfer.filter(|c| *c > 1e-9) {
            moves.push(Move::Rapid { to: at(x_out, z + c) });
            moves.push(Move::Rapid { to: at(edge + clear, z + c) });
            moves.push(Move::Linear { to: at(edge, z + c), feed: f });
            moves.push(Move::Linear { to: at(edge - c, z), feed: f });
            moves.push(Move::Rapid { to: at(x_out, z) });
        }
        let end = match self.stop_short {
            Some(short) => short,
            None => -blade.corner_radius.max(0.0) - 1e-3,
        };
        let slow = self.slow_from.unwrap_or(PART_OFF_SLOW_FROM).max(end);
        moves.push(Move::Rapid { to: at(edge + clear, z) });
        if slow > end + 1e-9 && slow < edge {
            moves.push(Move::Linear { to: at(slow, z), feed: f });
        }
        moves.push(Move::Linear { to: at(end, z), feed: f * self.slow_feed.unwrap_or(PART_OFF_SLOW_FEED) });
        moves.push(Move::Rapid { to: at(x_out, z) });
        moves.push(Move::Rapid { to: at(x_out, z_start) });
        moves.extend(ending(tool));
        let toolpath = Toolpath { start: start.unwrap_or(at(x_out, z_start)), moves };
        toolpath.validate()?;
        let mut warnings = s.warnings.clone();
        warnings.push(Warning {
            about: About::Holding,
            text: "the part comes off the bar at the end of this operation: catch it, or stop short of the centre".into(),
        });
        Ok(TurnGrooved {
            toolpath,
            plunges: vec![(z, end)],
            surface_speed: s.surface_speed,
            top_speed: s.top_speed,
            feed_per_rev: f,
            warnings,
            notes: s.notes,
        })
    }
}

#[cfg(test)]
#[path = "turn_groove_tests.rs"]
mod tests;
