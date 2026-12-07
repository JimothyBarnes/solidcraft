//! A toolpath: the moves a machine makes for one operation, in the work coordinate system,
//! with the tool tip as the controlled point. Toolpaths are derived from the design and the
//! operation's parameters, never saved in the design.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use serde::{Deserialize, Serialize};
use solidcraft_kernel_api::{Vec2, Vec3};

use crate::cycle::{self, CycleMotion, DrillCycle};
use crate::units::{LengthUnit, MAX_COORDINATE, MM_PER_INCH};
use crate::{Error, Result};

/// The most moves one toolpath may hold.
pub const MAX_MOVES: usize = 10_000_000;
/// The highest feed accepted, in mm/min (1 km/min).
pub const MAX_FEED: f64 = 1_000_000.0;
/// The highest spindle speed accepted, in rev/min.
pub const MAX_SPINDLE_RPM: f64 = 200_000.0;
/// The highest constant surface speed accepted, m/min (decision 0078 of the CAM work).
pub const MAX_SURFACE_SPEED: f64 = 10_000.0;
/// The longest dwell accepted, in seconds.
pub const MAX_DWELL_SECONDS: f64 = 3_600.0;
/// The longest lead a threading pass may have, mm a revolution.
pub const MAX_LEAD: f64 = 100.0;
/// The highest tool number accepted.
pub const MAX_TOOL_NUMBER: u32 = 99_999;
/// How far the start and end of an arc may differ in distance from its centre in a millimetre
/// program, in mm. This is RS274/NGC's limit for centre-format arcs (NIST IR 6556 §3.5.3.2), so
/// every arc a millimetre program of ours has, a controller following it accepts.
pub const ARC_RADIUS_TOLERANCE: f64 = 0.002;
/// The same limit in an inch program, in mm: 0.0002 inch (the same section). An arc of a
/// toolpath is held to this, the wider of the two, so that what is read back from an inch
/// program is a toolpath; a program is held to the limit of the units it is written in
/// ([`arc_radius_tolerance`]), by the reader and by the posts.
pub const ARC_RADIUS_TOLERANCE_INCH: f64 = 0.0002 * MM_PER_INCH;

/// How far the start and end of an arc may differ in distance from its centre in a program in
/// `units`, in mm.
pub fn arc_radius_tolerance(units: LengthUnit) -> f64 {
    match units {
        LengthUnit::Millimetre => ARC_RADIUS_TOLERANCE,
        LengthUnit::Inch => ARC_RADIUS_TOLERANCE_INCH,
    }
}
/// The smallest arc radius accepted, in mm.
pub(crate) const MIN_ARC_RADIUS: f64 = 1e-3;
/// Start and end closer than this in the arc's plane, in mm, make a full circle.
const FULL_CIRCLE_CHORD: f64 = 1e-6;

/// The plane an arc turns in, named by its two axes (G17, G18, G19). An arc is counter-clockwise
/// when seen from the positive end of the plane's normal axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Plane {
    /// The XY plane, normal Z.
    #[default]
    Xy,
    /// The ZX plane, normal Y.
    Zx,
    /// The YZ plane, normal X.
    Yz,
}

impl Plane {
    /// `p` as (u, v, w): two in-plane coordinates, ordered so that u × v points along the
    /// normal, then the coordinate along the normal.
    pub(crate) fn split(self, p: Vec3) -> (f64, f64, f64) {
        match self {
            Plane::Xy => (p.x, p.y, p.z),
            Plane::Zx => (p.z, p.x, p.y),
            Plane::Yz => (p.y, p.z, p.x),
        }
    }

    /// The point with in-plane coordinates (u, v) and normal coordinate w.
    pub(crate) fn join(self, u: f64, v: f64, w: f64) -> Vec3 {
        match self {
            Plane::Xy => Vec3 { x: u, y: v, z: w },
            Plane::Zx => Vec3 { x: v, y: w, z: u },
            Plane::Yz => Vec3 { x: w, y: u, z: v },
        }
    }
}

/// Which way an arc turns, seen from the positive end of its plane's normal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArcDirection {
    Clockwise,
    CounterClockwise,
}

/// Which way the spindle turns, seen from above the tool looking down its axis at the work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpindleDirection {
    Clockwise,
    CounterClockwise,
}

/// The coolant mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Coolant {
    Off,
    Flood,
    Mist,
}

/// One step of a toolpath. Positions are in mm in the work coordinate system and feeds in mm/min.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Move {
    /// Move at the machine's rapid rate to `to`. Not necessarily a straight line on the machine.
    Rapid { to: Vec3 },
    /// Cut in a straight line to `to` at `feed`.
    Linear { to: Vec3, feed: f64 },
    /// Cut along a circular arc (or a helix, when `to` differs along the plane's normal) to `to`
    /// at `feed`, around `center`. The centre's coordinate along the normal is ignored. When
    /// start and end coincide in the plane the arc is a full circle.
    Arc { to: Vec3, center: Vec3, plane: Plane, direction: ArcDirection, feed: f64 },
    /// Stay still for `seconds`.
    Dwell { seconds: f64 },
    /// Change to tool number `tool`.
    ToolChange { tool: u32 },
    /// Start or change the spindle.
    Spindle { rpm: f64, direction: SpindleDirection },
    /// Start the spindle at a constant surface speed, as a lathe does (G96, decision 0078 of the CAM work): `speed` m/min
    /// where the tool is, X being its distance from the spindle's axis, mm, and never above `top` rev/min (G50).
    SurfaceSpeed { speed: f64, top: f64, direction: SpindleDirection },
    /// The feeds of the moves after it are mm a revolution (`on`, a lathe's G99) or mm a minute (G98, as a mill's always are).
    FeedPerRev { on: bool },
    /// Stop the spindle.
    SpindleStop,
    /// Set the coolant.
    Coolant { mode: Coolant },
    /// One hole of a drilling cycle (decision 0008), along Z: from at or above the R plane at
    /// height `r`, rapid across at the current height to above `to`, rapid down to `r`, cut to
    /// `to` as `cycle` says at `feed`, then rapid up to `retract` (`r` or above).
    Drill { to: Vec3, r: f64, retract: f64, cycle: DrillCycle, feed: f64 },
    /// A threading pass on a lathe (decision 0082 of the CAM work): a straight move to `to` with the slide synchronised to the
    /// spindle, `lead` mm along it each revolution (G32), the spindle at a constant speed.
    Thread { to: Vec3, lead: f64 },
}

impl Move {
    /// Where the tool is after this move, from `from`.
    pub fn end(&self, from: Vec3) -> Vec3 {
        match *self {
            Move::Rapid { to } | Move::Linear { to, .. } | Move::Arc { to, .. } | Move::Thread { to, .. } => to,
            Move::Drill { to, retract, .. } => Vec3 { x: to.x, y: to.y, z: retract },
            _ => from,
        }
    }
}

/// A toolpath: where the tool starts and the moves it makes from there.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Toolpath {
    pub start: Vec3,
    pub moves: Vec<Move>,
}

/// Measures of a toolpath. Lengths in mm, times in minutes, bounds over every point the tool
/// tip passes through (arcs included).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    /// Length cut at feed (lines and arcs).
    pub feed_length: f64,
    /// Length moved at rapid, measured as straight lines.
    pub rapid_length: f64,
    /// Time spent cutting: each feed move's length over its feed.
    pub feed_minutes: f64,
    /// Time spent dwelling.
    pub dwell_minutes: f64,
    /// Number of tool changes.
    pub tool_changes: usize,
    /// The lowest corner of the box around the path.
    pub min: Vec3,
    /// The highest corner of the box around the path.
    pub max: Vec3,
}

impl Stats {
    /// The estimated run time in minutes when rapids move at `rapid_rate` mm/min. Acceleration
    /// is ignored, so real machines take longer.
    pub fn minutes(&self, rapid_rate: f64) -> f64 {
        let rapid = if rapid_rate > 0.0 && rapid_rate.is_finite() { self.rapid_length / rapid_rate } else { 0.0 };
        self.feed_minutes + self.dwell_minutes + rapid
    }
}

/// A toolpath as far as the tool has come part of the way along it ([`Toolpath::upto`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Partway {
    /// The moves made so far as plain moves (holes written out), the last one cut short where
    /// the tool is.
    pub toolpath: Toolpath,
    /// Where the tool's tip is.
    pub at: Vec3,
    /// How far along the tool is and how long the whole toolpath is, mm, as
    /// [`Toolpath::length`] measures.
    pub along: f64,
    pub length: f64,
    /// The time spent so far cutting at feed and dwelling, minutes (rapids take none here).
    pub minutes: f64,
    /// The last tool changed to so far, if any.
    pub tool: Option<u32>,
}

/// An arc shorter than this in its plane is cut short as a line: its two ends are too near one
/// another for an arc between them not to be read as a full circle. Well above
/// [`FULL_CIRCLE_CHORD`], well below anything a machine resolves.
const SHORTEST_PART_OF_AN_ARC: f64 = 1e-4;

/// How one straight piece of a drawn toolpath moves ([`Toolpath::drawn`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    /// At the machine's rapid rate.
    Rapid,
    /// Cutting at feed.
    Cut,
    /// Cutting straight down.
    Plunge,
}

/// The most straight pieces one arc is drawn with.
const MAX_ARC_PIECES: usize = 720;

/// An arc's geometry, worked out from its start.
pub(crate) struct ArcGeom {
    plane: Plane,
    /// Centre in the plane.
    cu: f64,
    cv: f64,
    pub(crate) radius: f64,
    /// Angle of the start around the centre.
    start_angle: f64,
    /// Signed sweep: positive counter-clockwise.
    pub(crate) sweep: f64,
    /// Start and end along the normal.
    w0: f64,
    w1: f64,
}

impl ArcGeom {
    pub(crate) fn new(from: Vec3, to: Vec3, center: Vec3, plane: Plane, direction: ArcDirection) -> std::result::Result<Self, String> {
        Self::within(from, to, center, plane, direction, ARC_RADIUS_TOLERANCE_INCH)
    }

    /// As [`ArcGeom::new`], for an arc of a program, which is held to the limit of its units: its
    /// start and end at most `apart` mm apart in distance from its centre.
    pub(crate) fn within(from: Vec3, to: Vec3, center: Vec3, plane: Plane, direction: ArcDirection, apart: f64) -> std::result::Result<Self, String> {
        let (su, sv, w0) = plane.split(from);
        let (eu, ev, w1) = plane.split(to);
        let (cu, cv, _) = plane.split(center);
        let r0 = (su - cu).hypot(sv - cv);
        let r1 = (eu - cu).hypot(ev - cv);
        if !(r0 >= MIN_ARC_RADIUS) {
            return Err(format!("arc radius {r0} mm is below {MIN_ARC_RADIUS} mm"));
        }
        if !((r0 - r1).abs() <= apart) {
            return Err(format!("arc start is {r0} mm from the centre but its end is {r1} mm (at most {apart} mm apart)"));
        }
        let start_angle = (sv - cv).atan2(su - cu);
        let end_angle = (ev - cv).atan2(eu - cu);
        let full = (eu - su).hypot(ev - sv) <= FULL_CIRCLE_CHORD;
        let ccw = if full { TAU } else { (end_angle - start_angle).rem_euclid(TAU) };
        let sweep = match direction {
            ArcDirection::CounterClockwise => ccw,
            ArcDirection::Clockwise if full => -TAU,
            ArcDirection::Clockwise => -(TAU - ccw).rem_euclid(TAU),
        };
        Ok(Self { plane, cu, cv, radius: 0.5 * (r0 + r1), start_angle, sweep, w0, w1 })
    }

    /// The point a fraction `t` (0 to 1) of the way along the arc.
    pub(crate) fn point(&self, t: f64) -> Vec3 {
        let a = self.start_angle + t * self.sweep;
        self.plane.join(self.cu + self.radius * a.cos(), self.cv + self.radius * a.sin(), self.w0 + t * (self.w1 - self.w0))
    }

    pub(crate) fn length(&self) -> f64 {
        (self.sweep.abs() * self.radius).hypot(self.w1 - self.w0)
    }

    /// The arc as it lies when its plane is XY: its centre, the angle it starts at about it, and
    /// the heights it starts and ends at.
    pub(crate) fn level(&self) -> Option<(Vec2, f64, (f64, f64))> {
        matches!(self.plane, Plane::Xy).then_some((Vec2 { x: self.cu, y: self.cv }, self.start_angle, (self.w0, self.w1)))
    }

    /// The points where the arc reaches its furthest along the in-plane axes (at most four).
    pub(crate) fn extremes(&self) -> impl Iterator<Item = Vec3> + '_ {
        (0..4).filter_map(move |k| {
            let theta = f64::from(k) * FRAC_PI_2;
            // How far (in the arc's own direction) theta is past the start.
            let past = if self.sweep >= 0.0 { (theta - self.start_angle).rem_euclid(TAU) } else { (self.start_angle - theta).rem_euclid(TAU) };
            (past <= self.sweep.abs()).then(|| {
                let t = if self.sweep == 0.0 { 0.0 } else { past / self.sweep.abs() };
                let w = self.w0 + t * (self.w1 - self.w0);
                self.plane.join(self.cu + self.radius * theta.cos(), self.cv + self.radius * theta.sin(), w)
            })
        })
    }
}

fn finite_in_range(p: Vec3) -> bool {
    [p.x, p.y, p.z].iter().all(|c| c.abs() <= MAX_COORDINATE)
}

fn check_feed(feed: f64) -> std::result::Result<(), String> {
    if feed > 0.0 && feed <= MAX_FEED { Ok(()) } else { Err(format!("feed must be above 0 and at most {MAX_FEED} mm/min, not {feed}")) }
}

impl Toolpath {
    /// The fastest feed of its moves that cut (rapids have none), mm/min: `None` where none cuts.
    pub fn fastest_feed(&self) -> Option<f64> {
        let feeds = self.moves.iter().filter_map(|m| match *m {
            Move::Linear { feed, .. } | Move::Arc { feed, .. } | Move::Drill { feed, .. } => Some(feed),
            _ => None,
        });
        feeds.max_by(f64::total_cmp)
    }

    /// The fastest its spindle is told to turn, rev/min: `None` where it is never started.
    pub fn fastest_spindle(&self) -> Option<f64> {
        let speeds = self.moves.iter().filter_map(|m| match *m {
            Move::Spindle { rpm, .. } => Some(rpm),
            _ => None,
        });
        speeds.max_by(f64::total_cmp)
    }

    /// Every move with the point it starts from.
    pub(crate) fn walk(&self) -> impl Iterator<Item = (Vec3, &Move)> {
        self.moves.iter().scan(self.start, |at, m| {
            let from = *at;
            *at = m.end(from);
            Some((from, m))
        })
    }

    /// The toolpath without the changes that change nothing, as a program made of operations
    /// one after another has between two that use the same tool (decision 0022 of the CAM work):
    /// a tool change to the tool already in the spindle goes. With it go the spindle stop just
    /// before it, when the spindle is started again before the tool next moves, and the coolant
    /// off just before it, when the coolant is turned on again before then: they were for a
    /// change that is not one. Then a spindle start at the speed and the way it is turning
    /// already, and a coolant setting that is set already, go too. Everything else is as it
    /// was: every move, and every change that changes something (another speed for the same
    /// tool is still set, with the spindle turning).
    pub fn without_needless_changes(&self) -> Toolpath {
        self.without_needless_changes_marked(&[]).0
    }

    /// [`Toolpath::without_needless_changes`], and where in its result each of `marks` is. A
    /// mark is the index of a move of this toolpath (the first of an operation, say); it comes
    /// back as the index of the first move kept at or after it, which is the result's length
    /// when none is.
    pub fn without_needless_changes_marked(&self, marks: &[usize]) -> (Toolpath, Vec<usize>) {
        let moves_tool =
            |m: &Move| matches!(m, Move::Rapid { .. } | Move::Linear { .. } | Move::Arc { .. } | Move::Drill { .. } | Move::Thread { .. });
        // Each move kept, with its index in this toolpath.
        let mut moves: Vec<(usize, Move)> = Vec::with_capacity(self.moves.len());
        let (mut tool, mut spindle, mut coolant): (Option<u32>, Option<(f64, SpindleDirection)>, Option<Coolant>) = (None, None, None);
        for (k, m) in self.moves.iter().enumerate() {
            match *m {
                Move::ToolChange { tool: number } if tool == Some(number) => {
                    // What is turned on again before the tool next moves need not have stopped.
                    let ahead = || self.moves.iter().skip(k + 1).take_while(|m| !moves_tool(m));
                    let starts = ahead().any(|m| matches!(m, Move::Spindle { .. } | Move::SurfaceSpeed { .. }));
                    let flows = ahead().any(|m| matches!(m, Move::Coolant { mode } if *mode != Coolant::Off));
                    let stopped =
                        moves.iter().rev().take_while(|(_, m)| matches!(m, Move::SpindleStop | Move::Coolant { mode: Coolant::Off })).count();
                    let kept: Vec<(usize, Move)> = moves
                        .split_off(moves.len() - stopped)
                        .into_iter()
                        .filter(|(_, m)| match m {
                            Move::SpindleStop => !starts,
                            _ => !flows,
                        })
                        .collect();
                    moves.extend(kept);
                    let turning = |m: &(usize, Move)| match m.1 {
                        Move::Spindle { rpm, direction } => Some(Some((rpm, direction))),
                        Move::SpindleStop | Move::ToolChange { .. } => Some(None),
                        _ => None,
                    };
                    let flowing = |m: &(usize, Move)| match m.1 {
                        Move::Coolant { mode } => Some(Some(mode)),
                        Move::ToolChange { .. } => Some(None),
                        _ => None,
                    };
                    spindle = moves.iter().rev().find_map(turning).flatten();
                    coolant = moves.iter().rev().find_map(flowing).flatten();
                }
                Move::ToolChange { tool: number } => {
                    // Another tool: what the spindle and the coolant do next is said whatever it is.
                    (tool, spindle, coolant) = (Some(number), None, None);
                    moves.push((k, *m));
                }
                Move::Spindle { rpm, direction } if spindle == Some((rpm, direction)) => {}
                Move::Spindle { rpm, direction } => {
                    spindle = Some((rpm, direction));
                    moves.push((k, *m));
                }
                Move::SpindleStop | Move::SurfaceSpeed { .. } => {
                    spindle = None;
                    moves.push((k, *m));
                }
                Move::Coolant { mode } if coolant == Some(mode) => {}
                Move::Coolant { mode } => {
                    coolant = Some(mode);
                    moves.push((k, *m));
                }
                other => moves.push((k, other)),
            }
        }
        // The moves kept are in the order they were in: a mark is at as many as come before it.
        let at = marks.iter().map(|mark| moves.partition_point(|(k, _)| k < mark)).collect();
        (Toolpath { start: self.start, moves: moves.into_iter().map(|(_, m)| m).collect() }, at)
    }

    /// Checks every number in the toolpath: coordinates finite and within [`MAX_COORDINATE`],
    /// feeds, speeds, dwells and tool numbers in range, arcs with matching start and end radii.
    pub fn validate(&self) -> Result<()> {
        if self.moves.len() > MAX_MOVES {
            return Err(Error::TooManyMoves { count: self.moves.len(), max: MAX_MOVES });
        }
        if !finite_in_range(self.start) {
            return Err(Error::BadValue(format!("the start point must be finite and within {MAX_COORDINATE} mm")));
        }
        // The spindle as each move finds it: a tapped hole is cut in step with it.
        let mut spindle = None;
        for (index, (from, m)) in self.walk().enumerate() {
            Self::check_move(from, m).map_err(|reason| Error::BadMove { index, reason })?;
            match *m {
                Move::Spindle { rpm, direction } => spindle = Some((rpm, direction)),
                Move::SpindleStop | Move::SurfaceSpeed { .. } => spindle = None,
                Move::Drill { cycle: DrillCycle::Tap { pitch }, feed, .. } => {
                    cycle::check_tap(pitch, feed, spindle).map_err(|reason| Error::BadMove { index, reason })?;
                }
                Move::Thread { .. } if spindle.is_none() => {
                    let reason = "a threading pass needs the spindle turning at a constant speed (G97) before it".to_string();
                    return Err(Error::BadMove { index, reason });
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn check_move(from: Vec3, m: &Move) -> std::result::Result<(), String> {
        let check_point = |p: Vec3| {
            if finite_in_range(p) { Ok(()) } else { Err(format!("point must be finite and within {MAX_COORDINATE} mm")) }
        };
        match *m {
            Move::Rapid { to } => check_point(to),
            Move::Linear { to, feed } => {
                check_point(to)?;
                check_feed(feed)
            }
            Move::Arc { to, center, plane, direction, feed } => {
                check_point(to)?;
                check_point(center)?;
                check_feed(feed)?;
                ArcGeom::new(from, to, center, plane, direction).map(|_| ())
            }
            Move::Dwell { seconds } if (0.0..=MAX_DWELL_SECONDS).contains(&seconds) => Ok(()),
            Move::Dwell { seconds } => Err(format!("dwell must be 0 to {MAX_DWELL_SECONDS} s, not {seconds}")),
            Move::ToolChange { tool } if (1..=MAX_TOOL_NUMBER).contains(&tool) => Ok(()),
            Move::ToolChange { tool } => Err(format!("tool number must be 1 to {MAX_TOOL_NUMBER}, not {tool}")),
            Move::Spindle { rpm, .. } if rpm > 0.0 && rpm <= MAX_SPINDLE_RPM => Ok(()),
            Move::Spindle { rpm, .. } => Err(format!("spindle speed must be above 0 and at most {MAX_SPINDLE_RPM} rpm, not {rpm}")),
            Move::SurfaceSpeed { speed, .. } if !(speed > 0.0 && speed <= MAX_SURFACE_SPEED) => {
                Err(format!("surface speed must be above 0 and at most {MAX_SURFACE_SPEED} m/min, not {speed}"))
            }
            Move::SurfaceSpeed { top, .. } if !(top > 0.0 && top <= MAX_SPINDLE_RPM) => {
                Err(format!("the top spindle speed must be above 0 and at most {MAX_SPINDLE_RPM} rpm, not {top}"))
            }
            Move::SpindleStop | Move::Coolant { .. } | Move::SurfaceSpeed { .. } | Move::FeedPerRev { .. } => Ok(()),
            Move::Drill { to, r, retract, cycle, feed } => {
                check_point(to)?;
                check_feed(feed)?;
                cycle::check(from, to, r, retract, cycle)
            }
            Move::Thread { to, lead } => {
                check_point(to)?;
                if lead > 0.0 && lead <= MAX_LEAD {
                    Ok(())
                } else {
                    Err(format!("a thread's lead must be above 0 and at most {MAX_LEAD} mm, not {lead}"))
                }
            }
        }
    }

    /// The toolpath with every hole ([`Move::Drill`]) written out as the plain moves it makes,
    /// with the control's cycle distances `motion`; other moves as they are.
    pub fn expanded(&self, motion: &CycleMotion) -> Result<Toolpath> {
        self.validate()?;
        motion.check().map_err(|e| Error::BadValue(format!("cycle motion: {e}")))?;
        let mut moves = Vec::with_capacity(self.moves.len());
        for (from, m) in self.walk() {
            match *m {
                Move::Drill { to, r, retract, cycle, feed } => cycle::expand(from, to, r, retract, cycle, feed, motion, &mut moves),
                other => moves.push(other),
            }
            if moves.len() > MAX_MOVES {
                return Err(Error::TooManyMoves { count: moves.len(), max: MAX_MOVES });
            }
        }
        Ok(Toolpath { start: self.start, moves })
    }

    /// Lengths, times and bounds of a valid toolpath ([`Toolpath::validate`] first). Holes count as
    /// they run with [`CycleMotion::default`]; [`Toolpath::expanded`] with a post's own motion
    /// first gives that control's numbers.
    pub fn stats(&self) -> Result<Stats> {
        let path = self.expanded(&CycleMotion::default())?;
        path.stats_of_plain_moves()
    }

    /// How long the path is, mm: every rapid as a straight line, every cut along its line or
    /// arc, every hole as the moves it makes with the generic control's cycle distances
    /// ([`CycleMotion::default`]).
    pub fn length(&self) -> Result<f64> {
        let stats = self.stats()?;
        Ok(stats.feed_length + stats.rapid_length)
    }

    /// Where each of its moves ends along it, mm, as [`Toolpath::length`] measures (decision 0075 of the CAM work): one
    /// number a move, in order. A move that takes no distance (a tool change, a dwell) ends where the one before did; a
    /// hole, where the moves it makes end.
    pub fn ends(&self) -> Result<Vec<f64>> {
        let (mut ends, mut done, mut at) = (Vec::with_capacity(self.moves.len()), 0.0, self.start);
        for m in &self.moves {
            done += Toolpath { start: at, moves: vec![*m] }.length()?;
            ends.push(done);
            at = m.end(at);
        }
        Ok(ends)
    }

    /// The toolpath as far as `along` mm of the way along it (as [`Toolpath::length`] measures;
    /// below 0 is the start, past the end the whole of it): the moves made by then, the one the
    /// tool is in cut short where it is (a line at the point reached; an arc about the same
    /// centre, a helix as high as it has come, in two pieces when it is more than half a turn),
    /// and where the tool is. Holes are the plain moves they make. What takes no distance (a
    /// tool change, the spindle, a dwell) is there once the tool has reached where it happens.
    pub fn upto(&self, along: f64) -> Result<Partway> {
        if along.is_nan() {
            return Err(Error::BadValue("how far along a toolpath must be a number".into()));
        }
        let path = self.expanded(&CycleMotion::default())?;
        let length = path.length()?;
        let along = along.clamp(0.0, length);
        let lerp = |a: Vec3, b: Vec3, t: f64| Vec3 { x: a.x + t * (b.x - a.x), y: a.y + t * (b.y - a.y), z: a.z + t * (b.z - a.z) };
        let (mut done, mut minutes, mut at, mut tool) = (0.0, 0.0, path.start, None);
        let mut moves = Vec::new();
        for (index, (from, m)) in path.walk().enumerate() {
            // How long this move is, and its arc when it is one.
            let (len, arc) = match *m {
                Move::Rapid { to } | Move::Linear { to, .. } | Move::Thread { to, .. } => (distance(from, to), None),
                Move::Arc { to, center, plane, direction, .. } => {
                    let arc = ArcGeom::new(from, to, center, plane, direction).map_err(|reason| Error::BadMove { index, reason })?;
                    (arc.length(), Some(arc))
                }
                _ => (0.0, None),
            };
            if done + len <= along {
                // Made whole.
                match *m {
                    Move::Linear { feed, .. } | Move::Arc { feed, .. } | Move::Thread { lead: feed, .. } => minutes += len / feed,
                    Move::Dwell { seconds } => minutes += seconds / 60.0,
                    Move::ToolChange { tool: number } => tool = Some(number),
                    _ => {}
                }
                moves.push(*m);
                at = m.end(from);
                done += len;
                continue;
            }
            // The tool is in this move: the share of it made so far.
            let t = (along - done) / len;
            if t > 0.0 {
                match (*m, arc) {
                    (Move::Rapid { to }, _) => {
                        at = lerp(from, to, t);
                        moves.push(Move::Rapid { to: at });
                    }
                    (Move::Linear { to, feed }, _) => {
                        at = lerp(from, to, t);
                        moves.push(Move::Linear { to: at, feed });
                        minutes += t * len / feed;
                    }
                    (Move::Thread { to, lead }, _) => {
                        at = lerp(from, to, t);
                        moves.push(Move::Thread { to: at, lead });
                        minutes += t * len / lead;
                    }
                    (Move::Arc { center, plane, direction, feed, .. }, Some(arc)) => {
                        at = arc.point(t);
                        let turned = t * arc.sweep.abs();
                        if turned * arc.radius <= SHORTEST_PART_OF_AN_ARC {
                            moves.push(Move::Linear { to: at, feed });
                        } else if turned <= PI {
                            moves.push(Move::Arc { to: at, center, plane, direction, feed });
                        } else {
                            moves.push(Move::Arc { to: arc.point(0.5 * t), center, plane, direction, feed });
                            moves.push(Move::Arc { to: at, center, plane, direction, feed });
                        }
                        minutes += t * len / feed;
                    }
                    _ => {}
                }
            }
            break;
        }
        Ok(Partway { toolpath: Toolpath { start: path.start, moves }, at, along, length, minutes, tool })
    }

    /// The toolpath as straight pieces for a picture: how each moves and its two ends, in order.
    /// Arcs are within `tolerance` mm of the true curve; holes are the moves they make with the
    /// generic control's cycle distances ([`CycleMotion::default`]); moves that go nowhere are left
    /// out.
    pub fn drawn(&self, tolerance: f64) -> Result<Vec<(Drawn, Vec3, Vec3)>> {
        if !(tolerance > 0.0) {
            return Err(Error::BadValue(format!("a drawing tolerance must be above 0, not {tolerance}")));
        }
        let path = self.expanded(&CycleMotion::default())?;
        let mut pieces = Vec::with_capacity(path.moves.len());
        let mut add = |kind: Drawn, a: Vec3, b: Vec3| {
            if a != b {
                pieces.push((kind, a, b));
            }
        };
        for (index, (from, m)) in path.walk().enumerate() {
            match *m {
                Move::Rapid { to } => add(Drawn::Rapid, from, to),
                Move::Linear { to, .. } => {
                    let down = to.x == from.x && to.y == from.y && to.z < from.z;
                    add(if down { Drawn::Plunge } else { Drawn::Cut }, from, to);
                }
                Move::Thread { to, .. } => add(Drawn::Cut, from, to),
                Move::Arc { to, center, plane, direction, .. } => {
                    let arc = ArcGeom::new(from, to, center, plane, direction).map_err(|reason| Error::BadMove { index, reason })?;
                    // A chord over an angle a strays r (1 - cos(a / 2)) from its arc.
                    let per = if tolerance >= arc.radius { FRAC_PI_2 } else { 2.0 * (1.0 - tolerance / arc.radius).acos() };
                    let count = (arc.sweep.abs() / per).ceil().clamp(1.0, MAX_ARC_PIECES as f64) as usize;
                    let mut a = from;
                    for k in 1..=count {
                        let b = if k == count { to } else { arc.point(k as f64 / count as f64) };
                        add(Drawn::Cut, a, b);
                        a = b;
                    }
                }
                Move::Dwell { .. }
                | Move::ToolChange { .. }
                | Move::Spindle { .. }
                | Move::SurfaceSpeed { .. }
                | Move::FeedPerRev { .. }
                | Move::SpindleStop
                | Move::Coolant { .. }
                | Move::Drill { .. } => {}
            }
        }
        Ok(pieces)
    }

    fn stats_of_plain_moves(&self) -> Result<Stats> {
        let mut s =
            Stats { feed_length: 0.0, rapid_length: 0.0, feed_minutes: 0.0, dwell_minutes: 0.0, tool_changes: 0, min: self.start, max: self.start };
        // What turns a feed a revolution into one a minute: the spindle as it was last set.
        let (mut per_rev, mut spindle) = (false, Turning::Stopped);
        for (index, (from, m)) in self.walk().enumerate() {
            match *m {
                Move::Rapid { to } => {
                    s.rapid_length += distance(from, to);
                    include(to, &mut s);
                }
                Move::Linear { to, feed } => {
                    let len = distance(from, to);
                    s.feed_length += len;
                    s.feed_minutes += if per_rev { spindle.minutes(len, feed, from.x, to.x) } else { len / feed };
                    include(to, &mut s);
                }
                Move::Arc { to, center, plane, direction, feed } => {
                    let arc = ArcGeom::new(from, to, center, plane, direction).map_err(|reason| Error::BadMove { index, reason })?;
                    let len = arc.length();
                    s.feed_length += len;
                    s.feed_minutes += if per_rev { spindle.minutes(len, feed, from.x, to.x) } else { len / feed };
                    for p in arc.extremes() {
                        include(p, &mut s);
                    }
                    include(to, &mut s);
                }
                Move::Thread { to, lead } => {
                    // A lead every revolution, whatever the feeds are in.
                    let len = distance(from, to);
                    s.feed_length += len;
                    s.feed_minutes += spindle.minutes(len, lead, from.x, to.x);
                    include(to, &mut s);
                }
                Move::Dwell { seconds } => s.dwell_minutes += seconds / 60.0,
                Move::ToolChange { .. } => s.tool_changes += 1,
                Move::Spindle { rpm, .. } => spindle = Turning::Rpm(rpm),
                Move::SurfaceSpeed { speed, top, .. } => spindle = Turning::Surface { speed, top },
                Move::SpindleStop => spindle = Turning::Stopped,
                Move::FeedPerRev { on } => per_rev = on,
                // Holes were expanded into plain moves first.
                Move::Coolant { .. } | Move::Drill { .. } => {}
            }
        }
        Ok(s)
    }
}

/// How the spindle turns, for the time a feed a revolution takes.
#[derive(Clone, Copy)]
enum Turning {
    Stopped,
    Rpm(f64),
    Surface { speed: f64, top: f64 },
}

impl Turning {
    /// Its speed with the tool `x` mm from the axis, rev/min: a constant surface speed's 1000 v / (2 pi x), never above its top.
    fn rpm(self, x: f64) -> f64 {
        match self {
            Turning::Stopped => 0.0,
            Turning::Rpm(rpm) => rpm,
            Turning::Surface { speed, top } => {
                let r = x.abs();
                if r * 2.0 * std::f64::consts::PI * top <= 1000.0 * speed { top } else { 1000.0 * speed / (2.0 * std::f64::consts::PI * r) }
            }
        }
    }

    /// The minutes `len` mm takes at `feed` mm a revolution, the tool going from `x0` to `x1` mm from the axis: summed in
    /// steps, the speed changing along it. A spindle that is not turning takes no time (the move would not be made).
    fn minutes(self, len: f64, feed: f64, x0: f64, x1: f64) -> f64 {
        const STEPS: usize = 32;
        (0..STEPS)
            .map(|k| {
                let x = x0 + (x1 - x0) * (k as f64 + 0.5) / STEPS as f64;
                let per_minute = feed * self.rpm(x);
                if per_minute > 0.0 { len / STEPS as f64 / per_minute } else { 0.0 }
            })
            .sum()
    }
}

fn include(p: Vec3, s: &mut Stats) {
    s.min = Vec3 { x: s.min.x.min(p.x), y: s.min.y.min(p.y), z: s.min.z.min(p.z) };
    s.max = Vec3 { x: s.max.x.max(p.x), y: s.max.y.max(p.y), z: s.max.z.max(p.z) };
}

fn distance(a: Vec3, b: Vec3) -> f64 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt()
}

#[cfg(test)]
#[path = "toolpath_tests.rs"]
mod tests;
