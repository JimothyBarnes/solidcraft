//! What a tool hits beside what it chamfers, engraves or drills (decision 0058 of the CAM work). It
//! may be wider higher up, and its shank and its holder may be wider still, so that what stands
//! taller than the edge, the surface or the top of the hole has to be further away than its point
//! is. A chamfer's tip is lower than its edge as well, so that a floor beside it may be in its way.
//! Both are looked for along the toolpath itself, whichever way its edges are named, and are warned
//! of. What can't be looked at is said too: it is not taken for clear.
use std::collections::BTreeMap;
use std::sync::Mutex;

use solidcore_record::{Plane, Vec2, Vec3};
use solidcraft_cam::{
    Chamfered, DepthTo, Drawn, Engraved, HoleAt, Move, PartAt, Placement, Setup, TooNear, Tool, Toolpath, Warning, measure, too_near,
    too_near_between,
};
use solidcraft_geom::PlaneGeom as _;
use solidcraft_kernel::{Body, FaceSurface};

use super::About;
use super::cam::{read_or_kept, reading_key, said, with_bodies};
use super::cam_outline::{cut_faces, hair_of};
use crate::{Session, params::bad};

/// How near the straight pieces that the path is looked at as are to its arcs, mm.
const CHORDS: f64 = 0.002;
/// How much more room than the tool's width is asked for, mm: what those pieces and the arcs fitted
/// to free-form edges are off by. Where walls are curved up the part, what they may bulge out
/// between two heights they are read at, too.
const CLOSE: f64 = 0.005;
const BULGE: f64 = 0.1;
/// How much less than the tool's width will do below the edge, mm: there it touches its own wall.
const AT_THE_WALL: f64 = 0.02;
/// The cosine between an upright wall's normal and the tool's axis is no more than this.
const UPRIGHT: f64 = 1e-9;
/// Heights this near one another, mm, are one; and so are those of a move and the tool's tip.
const THIN: f64 = 0.01;
const SAME: f64 = THIN;
/// A move across is one by more than this, mm, in X or in Y.
const SIDEWAYS: f64 = 1e-4;
/// The most heights an operation may cut from to be looked at.
const MOST_HEIGHTS: usize = 64;
/// The most heights the part is read at where a tool turns, over all the heights its tip is at.
const MOST_TURNS: usize = 256;
/// Where walls are not upright: the heights the part is read at between its level faces. The steps
/// from the lowest one up and how many of them, and how many (and how small at the least) all the
/// way up.
const FINE: f64 = 0.5;
const FINE_STEPS: usize = 10;
const COARSE_STEPS: f64 = 12.0;
const LEAST_STEP: f64 = 0.1;

/// The part from one height up to another, as level planes cut it, and whether all its walls above
/// the first are upright, so that it only changes at its level faces.
#[derive(Clone)]
struct Between {
    part: Vec<PartAt>,
    upright: bool,
}

/// What was read lately: by a number for the bodies' geometry, the plane and the heights.
static BETWEEN: Mutex<Vec<(u64, Between)>> = Mutex::new(Vec::new());
static AT: Mutex<Vec<(u64, Vec<PartAt>)>> = Mutex::new(Vec::new());

/// The way a tool goes with its tip at one height, for what stands taller than where it cuts.
pub(super) struct Way {
    /// The height of the edge, the surface or the top of the holes that it cuts: what is taller
    /// is in its way.
    pub from: f64,
    pub tip: f64,
    /// Straight pieces, X and Y in the WCS: one that goes nowhere is a place it goes down at.
    pub path: Vec<(Vec2, Vec2)>,
}

/// What a tool cuts, for what is said of what is taller.
pub(super) enum Cuts {
    Edges,
    Lines,
    /// Its own hole is as wide as it is: there it is meant to touch.
    Holes,
}

impl Cuts {
    /// How much more room than the tool's width is asked for, mm, beside upright walls and others.
    fn allow(&self, upright: bool) -> f64 {
        match self {
            Cuts::Holes => -AT_THE_WALL,
            _ if upright => CLOSE,
            _ => BULGE,
        }
    }

    /// The words for what it cuts from, and for leaving it out.
    fn words(&self) -> (&'static str, &'static str) {
        match self {
            Cuts::Edges => ("the edge", "edge"),
            Cuts::Lines => ("the surface", "line"),
            Cuts::Holes => ("the top of its hole", "hole"),
        }
    }
}

/// The part between two heights, and at places ([`cut_at`]), read once and kept.
struct Reading<'a> {
    highest: f64,
    between: &'a dyn Fn(f64, f64) -> Result<Between, String>,
    at: &'a dyn Fn(&[(f64, f64)]) -> Result<Vec<PartAt>, String>,
}

/// What `look` finds of the setup's bodies; where they can't be looked at, that is said.
fn looked(s: &Session, cmd: &str, setup: &Setup, placement: &Placement, look: impl FnOnce(&Reading) -> Result<Vec<Warning>, String>) -> Vec<Warning> {
    let plane = Plane { origin: placement.origin, x: placement.x_axis, y: placement.y_axis };
    let found = with_bodies(s, cmd, setup, |bodies| {
        let named: Vec<(&str, &Body)> = bodies.iter().map(|b| (b.name.as_str(), &b.body)).collect();
        let between = |from: f64, to: f64| {
            let key = reading_key(bodies, &plane, &[from, to]);
            read_or_kept(&BETWEEN, key, || between(&named, &plane, (from, to)).map_err(|e| bad(cmd, e))).map_err(said)
        };
        let at = |places: &[(f64, f64)]| {
            let asked: Vec<f64> = places.iter().flat_map(|(z, up_to)| [*z, *up_to]).collect();
            read_or_kept(&AT, reading_key(bodies, &plane, &asked), || cut_at(&named, &plane, places).map_err(|e| bad(cmd, e))).map_err(said)
        };
        look(&Reading { highest: placement.model.max.z, between: &between, at: &at }).map_err(|e| bad(cmd, e))
    });
    found.unwrap_or_else(|why| {
        let why = said(why);
        let text = format!(
            "what is beside the tool's way could not be looked at ({why}): check that the tool, its shank and its holder clear all of it, and that its tip does, and simulate it"
        );
        vec![Warning { about: About::Tool, text }]
    })
}

/// What to check where `tool` goes along `ways` and something stands taller than what it cuts.
pub(super) fn taller_warnings(s: &Session, cmd: &str, setup: &Setup, placement: &Placement, tool: &Tool, ways: &[Way], cuts: &Cuts) -> Vec<Warning> {
    looked(s, cmd, setup, placement, |reading| taller(reading, tool, ways, cuts))
}

/// The ways of the holes `each`, as `tool` drills them.
pub(super) fn ways_of_holes(each: &[HoleAt], tool: &Tool) -> Vec<Way> {
    let mut ways: Vec<Way> = Vec::new();
    for hole in each {
        let at = Vec2 { x: hole.at[0], y: hole.at[1] };
        let past = if hole.depth_to == DepthTo::FullDiameter { tool.point_length() } else { 0.0 };
        let (from, tip) = (hole.top, hole.top - hole.depth - past);
        match ways.iter_mut().find(|way| way.from == from && way.tip == tip) {
            Some(way) => way.path.push((at, at)),
            None => ways.push(Way { from, tip, path: vec![(at, at)] }),
        }
    }
    ways
}

/// The way a toolpath goes with its tip at `tip`: where it cuts there, goes down to it, and its
/// arcs on to it and off it. Higher up the tool is no wider at any height.
pub(super) fn way_at(toolpath: &Toolpath, from: f64, tip: f64) -> Result<Way, String> {
    let pieces = toolpath.drawn(CHORDS).map_err(|e| e.to_string())?;
    let path: Vec<(Vec2, Vec2)> = pieces
        .iter()
        .filter(|(how, a, b)| *how != Drawn::Rapid && (a.z.min(b.z) - tip).abs() <= SAME)
        .map(|(_, a, b)| (Vec2 { x: a.x, y: a.y }, Vec2 { x: b.x, y: b.y }))
        .collect();
    if path.is_empty() { Err(format!("no cut was found at Z {tip:.3} mm")) } else { Ok(Way { from, tip, path }) }
}

/// Where the engraving `done` goes, for what stands taller than its surface.
pub(super) fn engrave_warnings(s: &Session, cmd: &str, setup: &Setup, placement: &Placement, tool: &Tool, done: &Engraved) -> Vec<Warning> {
    looked(s, cmd, setup, placement, |reading| taller(reading, tool, &[way_at(&done.toolpath, done.top, done.z)?], &Cuts::Lines))
}

/// The worst place along `ways`, in words, where one has less room beside what is taller than the
/// tool needs.
fn taller(reading: &Reading, tool: &Tool, ways: &[Way], cuts: &Cuts) -> Result<Vec<Warning>, String> {
    let mut worst: Option<(TooNear, f64)> = None;
    let mut heights: Vec<f64> = Vec::new();
    for way in ways.iter().filter(|way| reading.highest > way.from + THIN) {
        if !heights.contains(&way.from) {
            heights.push(way.from);
        }
        if heights.len() > MOST_HEIGHTS {
            return Err(format!("it cuts from more than {MOST_HEIGHTS} heights"));
        }
        let wide = |part: &PartAt| tool.widest(part.up_to - way.tip);
        let found = (reading.between)(way.from, reading.highest)?;
        let allow = cuts.allow(found.upright);
        keep(&mut worst, too_near(&way.path, &found.part, wide, allow).map_err(|e| e.to_string())?, way.from);
        if !found.upright {
            // A sloping wall and the tool's side are both straight between these.
            let turns = tool.turns().into_iter().map(|turn| way.tip + turn).filter(|z| *z > way.from + THIN && *z < reading.highest - THIN);
            let part = (reading.at)(&turns.map(|z| (z, z + THIN)).collect::<Vec<_>>())?;
            keep(&mut worst, too_near(&way.path, &part, wide, allow).map_err(|e| e.to_string())?, way.from);
        }
    }
    let Some((found, from)) = worst else { return Ok(Vec::new()) };
    let hits = if found.missing() > 0.0 { "hits" } else { "all but touches" };
    let (above, out) = cuts.words();
    let text = format!(
        "tool {} {hits} what stands taller than {above} (Z {from:.3} mm): at X {:.3} mm Y {:.3} mm its axis is {:.3} mm from it, and its cutter, shank or holder needs {:.3} mm. Do not run it like this: use a narrower or a longer tool, or leave that {out} out",
        tool.number, found.at.x, found.at.y, found.room, found.needs
    );
    Ok(vec![Warning { about: About::Tool, text }])
}

/// What to check where the shank or the holder of `tool` is too near the part as it goes along
/// `toolpath` (decision 0060 of the CAM work): of an operation whose cutter is meant to touch the
/// part, so that only what is wider than that is looked at. It is the part itself, whatever stock
/// is still there.
pub(super) fn body_warnings(s: &Session, cmd: &str, setup: &Setup, placement: &Placement, tool: &Tool, toolpath: &Toolpath) -> Vec<Warning> {
    let Some(begins) = tool.body_from() else { return Vec::new() };
    looked(s, cmd, setup, placement, |reading| {
        let ways = lowest_ways(toolpath)?;
        let lowest = ways.iter().map(|way| way.tip).fold(f64::INFINITY, f64::min);
        let from = lowest + begins;
        if !(reading.highest > from + THIN) {
            return Ok(Vec::new());
        }
        // Read once, from where it begins at the lowest: for the others it is not there yet lower down.
        let found = (reading.between)(from, reading.highest)?;
        let allow = if found.upright { CLOSE } else { BULGE };
        let turns: Vec<f64> = tool.turns().into_iter().filter(|turn| *turn >= begins).collect();
        let turned = if found.upright { Vec::new() } else { at_turns(reading, &ways, &turns, from)? };
        let mut worst: Option<(TooNear, f64)> = None;
        for way in &ways {
            let wide = |part: &PartAt| tool.body(part.up_to - way.tip);
            keep(&mut worst, too_near(&way.path, &found.part, wide, allow).map_err(|e| e.to_string())?, way.tip);
            for part in turned.iter().filter(|part| turns_at(way, &turns, part)) {
                keep(&mut worst, too_near(&way.path, std::slice::from_ref(part), wide, allow).map_err(|e| e.to_string())?, way.tip);
            }
        }
        let Some((found, tip)) = worst else { return Ok(Vec::new()) };
        let hits = if found.missing() > 0.0 { "hits" } else { "all but touches" };
        let text = format!(
            "tool {}: its shank or holder {hits} the part, with its tip at Z {tip:.3} mm: at X {:.3} mm Y {:.3} mm its axis is {:.3} mm from it, and its shank or holder needs {:.3} mm. Do not run it like this: use a longer tool, or a narrower holder",
            tool.number, found.at.x, found.at.y, found.room, found.needs
        );
        Ok(vec![Warning { about: About::Tool, text }])
    })
}

/// What to check where `tool` comes too near the part on its way across at the machine's rapid
/// rate (decision 0060 of the CAM work), between cuts, levels, holes or operations, lower than the
/// part is: the whole of it, as nothing of it is meant to touch anything there. Where it goes in X
/// and in Y it may be anywhere in the box between, as the simulation has it. `from_start` is
/// whether it comes straight from where `toolpath` starts.
pub(super) fn rapid_warnings(
    s: &Session,
    cmd: &str,
    setup: &Setup,
    placement: &Placement,
    tool: &Tool,
    toolpath: &Toolpath,
    from_start: bool,
) -> Vec<Warning> {
    looked(s, cmd, setup, placement, |reading| {
        let ways = ways_across(toolpath, reading.highest, from_start)?;
        let from = ways.iter().map(|way| way.tip).fold(f64::INFINITY, f64::min);
        if ways.is_empty() {
            return Ok(Vec::new());
        }
        let found = (reading.between)(from, reading.highest)?;
        let allow = if found.upright { CLOSE } else { BULGE };
        let turns = tool.turns();
        let turned = if found.upright { Vec::new() } else { at_turns(reading, &ways, &turns, from)? };
        let (mut straight, mut bent): (Option<(TooNear, f64)>, Option<(TooNear, f64)>) = (None, None);
        for way in &ways {
            // There is nothing of it below its tip.
            let wide = |part: &PartAt| if part.up_to > way.tip + THIN { tool.widest(part.up_to - way.tip).max(THIN) } else { 0.0 };
            let own = turned.iter().filter(|part| turns_at(way, &turns, part)).map(std::slice::from_ref);
            for part in std::iter::once(found.part.as_slice()).chain(own) {
                keep(&mut straight, too_near(&way.path, part, wide, allow).map_err(|e| e.to_string())?, way.tip);
                for (a, b) in way.path.iter().filter(|(a, b)| straight.is_none() && sideways(a.x, b.x) && sideways(a.y, b.y)) {
                    keep(&mut bent, too_near_between(*a, *b, part, wide, allow).map_err(|e| e.to_string())?, way.tip);
                }
            }
        }
        let place = |(found, tip): (TooNear, f64)| {
            format!(
                "with its tip at Z {tip:.3} mm: at X {:.3} mm Y {:.3} mm its axis is {:.3} mm from it, and the tool, its shank or its holder needs {:.3} mm",
                found.at.x, found.at.y, found.room, found.needs
            )
        };
        let text = if let Some(worst) = straight {
            let hits = if worst.0.missing() > 0.0 { "hits" } else { "all but touches" };
            format!(
                "tool {} {hits} the part on its way across at the rapid rate, {}. Do not run it like this: raise the height it goes across at",
                tool.number,
                place(worst)
            )
        } else if let Some(worst) = bent {
            format!(
                "tool {} may hit the part on its way across at the rapid rate, where the machine does not go in a straight line, {}. Raise the height it goes across at, or make sure of how the machine goes",
                tool.number,
                place(worst)
            )
        } else {
            return Ok(Vec::new());
        };
        Ok(vec![Warning { about: About::Tool, text }])
    })
}

/// The part where the tool turns at `turns` above its tip, for all of `ways`, from `from` up. All of
/// it is read together, each height once, as only what was read lately is kept.
fn at_turns(reading: &Reading, ways: &[Way], turns: &[f64], from: f64) -> Result<Vec<PartAt>, String> {
    let mut heights: Vec<f64> = ways.iter().flat_map(|way| turns.iter().map(|turn| way.tip + turn)).collect();
    heights.retain(|z| *z > from + THIN && *z < reading.highest - THIN);
    heights.sort_by(f64::total_cmp);
    heights.dedup();
    if heights.len() > MOST_TURNS {
        return Err(format!("the part would have to be read at more than {MOST_TURNS} heights"));
    }
    (reading.at)(&heights.iter().map(|z| (*z, z + THIN)).collect::<Vec<_>>())
}

/// Whether `part` was read ([`at_turns`]) where the tool turns on `way`.
fn turns_at(way: &Way, turns: &[f64], part: &PartAt) -> bool {
    turns.iter().any(|turn| way.tip + turn + THIN == part.up_to)
}

/// Where `toolpath` first goes from its start, when that is somewhere else and at the rapid rate.
pub(super) fn first_way(toolpath: &Toolpath) -> Option<Vec3> {
    let first = toolpath.moves.iter().find_map(|m| match *m {
        Move::Rapid { to } => Some(Some(to)),
        Move::Linear { .. } | Move::Arc { .. } | Move::Drill { .. } => Some(None),
        _ => None,
    });
    first.flatten().filter(|to| *to != toolpath.start)
}

/// Where `toolpath` cuts, each piece once, with the tip as low as it gets there: lower its shank
/// and its holder are nearer to what stands beside it, at every height. A piece that goes down or up, as a ramp
/// or a helix does, is taken to have its tip where the next level cut under it has (the lowest
/// there is where none has): as low as it gets, or lower.
fn lowest_ways(toolpath: &Toolpath) -> Result<Vec<Way>, String> {
    let pieces = toolpath.drawn(CHORDS).map_err(|e| e.to_string())?;
    let cuts: Vec<_> = pieces.iter().filter(|(how, ..)| *how != Drawn::Rapid).collect();
    let mut levels: Vec<f64> = cuts.iter().filter(|(_, a, b)| (a.z - b.z).abs() <= SAME).map(|(_, a, b)| a.z.min(b.z)).collect();
    levels.sort_by(f64::total_cmp);
    levels.dedup_by(|a, b| (*a - *b).abs() <= SAME);
    let lowest = cuts.iter().map(|(_, a, b)| a.z.min(b.z)).fold(f64::INFINITY, f64::min);
    let tips = cuts.into_iter().map(|(_, a, b)| {
        let low = a.z.min(b.z);
        (levels.iter().rev().find(|level| **level <= low + SAME).copied().unwrap_or(lowest), *a, *b)
    });
    once_each(tips)
}

/// Whether a move between these goes across, in X or in Y.
fn sideways(a: f64, b: f64) -> bool {
    (a - b).abs() > SIDEWAYS
}

/// Where `toolpath` goes across at the machine's rapid rate with the tip lower than `highest`, each
/// piece once, at the lowest. Its first is left out unless it comes `from_start`. Straight up and down the tool only goes where it cuts, or has cut.
fn ways_across(toolpath: &Toolpath, highest: f64, from_start: bool) -> Result<Vec<Way>, String> {
    let pieces = toolpath.drawn(CHORDS).map_err(|e| e.to_string())?;
    let left_out = usize::from(!from_start && first_way(toolpath).is_some());
    let across = pieces.iter().skip(left_out).filter(|(how, a, b)| *how == Drawn::Rapid && (sideways(a.x, b.x) || sideways(a.y, b.y)));
    once_each(across.map(|(_, a, b)| (a.z.min(b.z), *a, *b)).filter(|(tip, ..)| *tip < highest - THIN))
}

/// Pieces of a toolpath, each with its tip's height, as ways: each piece once, whichever way it
/// goes (to a ten-thousandth of a millimetre), with its tip at the lowest.
fn once_each(pieces: impl Iterator<Item = (f64, Vec3, Vec3)>) -> Result<Vec<Way>, String> {
    let place = |p: Vec3| [(p.x * 1e4).round() as i64, (p.y * 1e4).round() as i64];
    let mut once: BTreeMap<[[i64; 2]; 2], (f64, Vec2, Vec2)> = BTreeMap::new();
    for (tip, a, b) in pieces {
        let (from, to) = (place(a), place(b));
        let key = if from <= to { [from, to] } else { [to, from] };
        let kept = once.entry(key).or_insert((tip, Vec2 { x: a.x, y: a.y }, Vec2 { x: b.x, y: b.y }));
        kept.0 = kept.0.min(tip);
    }
    let mut ways: Vec<Way> = Vec::new();
    for (tip, a, b) in once.into_values() {
        match ways.iter_mut().find(|way| way.tip == tip) {
            Some(way) => way.path.push((a, b)),
            None => ways.push(Way { from: tip, tip, path: vec![(a, b)] }),
        }
    }
    if ways.len() > MOST_HEIGHTS {
        return Err(format!("it goes along at more than {MOST_HEIGHTS} heights"));
    }
    Ok(ways)
}

/// Keeps `found`, at the height `z`, in place of one that misses less.
fn keep(worst: &mut Option<(TooNear, f64)>, found: Option<TooNear>, z: f64) {
    if let Some(found) = found.filter(|found| worst.is_none_or(|(was, _)| found.missing() > was.missing())) {
        *worst = Some((found, z));
    }
}

/// What to check about the part beside the chamfer `done`, made with `tool`.
pub(super) fn chamfer_warnings(s: &Session, cmd: &str, setup: &Setup, placement: &Placement, tool: &Tool, done: &Chamfered) -> Vec<Warning> {
    looked(s, cmd, setup, placement, |reading| beside_chamfer(reading, tool, done))
}

fn beside_chamfer(reading: &Reading, tool: &Tool, done: &Chamfered) -> Result<Vec<Warning>, String> {
    let depth = done.top - done.z;
    let mut tops = done.heights.clone();
    tops.push(done.top);
    tops.sort_by(f64::total_cmp);
    tops.dedup_by(|a, b| (*a - *b).abs() <= THIN);
    let ways = tops.iter().map(|top| way_at(&done.toolpath, *top, top - depth)).collect::<Result<Vec<_>, _>>()?;
    let mut warnings = taller(reading, tool, &ways, &Cuts::Edges)?;
    let mut lower: Option<(TooNear, f64)> = None;
    for way in &ways {
        // Below the chamfer, whose own wall is as far away as the tool is wide at its lower edge.
        let edge = way.from - done.leg;
        if edge > way.tip + THIN {
            let found = (reading.between)(way.tip, edge)?;
            let wide = |part: &PartAt| tool.widest(part.up_to - way.tip);
            keep(&mut lower, too_near(&way.path, &found.part, wide, -AT_THE_WALL).map_err(|e| e.to_string())?, way.tip);
        }
    }
    if let Some((found, tip)) = lower {
        let text = format!(
            "tool {}, its tip at Z {tip:.3} mm, cuts into what is lower than the edge, at X {:.3} mm Y {:.3} mm: use a smaller chamfer, or have the tip less far below it",
            tool.number, found.at.x, found.at.y
        );
        warnings.push(Warning { about: About::Passes, text });
    }
    Ok(warnings)
}

/// The part from the height `from` up to `to`.
fn between(bodies: &[(&str, &Body)], plane: &Plane, (from, to): (f64, f64)) -> Result<Between, String> {
    let up = plane.normal();
    let hair = hair_of(bodies.iter().map(|(_, body)| body.size()).fold(0.0, f64::max));
    // Only its faces above `from`: a slope further down is no reason to look closer. The cut's own
    // face is not one of them.
    let cut = from + hair.min(0.25 * (to - from));
    let (mut levels, mut upright) = (vec![from, to], true);
    for &(name, body) in bodies {
        let Some(above) = cut_faces(body, &plane.offset(cut)).map_err(|e| format!("body '{name}' at Z {cut:.3} mm: {e}"))? else { continue };
        for face in 0..above.kept.face_count() {
            if let Some(on) = above.kept.planar_face(face) {
                if measure::looks_up(&on, up) || measure::looks_down(&on, up) {
                    levels.push(plane.height(on.origin));
                } else {
                    upright &= measure::slope(&on, up).abs() <= UPRIGHT;
                }
            } else if let Some(FaceSurface::Cylinder { axis, .. }) = solidcraft_kernel::face_surface(&above.kept, face) {
                upright &= measure::runs_along(axis, up, measure::ALONG);
            } else {
                upright = false;
            }
        }
    }
    levels.retain(|z| *z == from || *z == to || (*z > cut + THIN && *z < to - THIN));
    levels.sort_by(f64::total_cmp);
    levels.dedup_by(|a, b| (*a - *b).abs() <= THIN);
    Ok(Between { part: cut_at(bodies, plane, &places(&levels, upright, hair))?, upright })
}

/// Where the part is read between its level faces at `levels` (the first and the last are where it
/// is looked at from and to): each height, and up to which one it stands for the part.
fn places(levels: &[f64], upright: bool, hair: f64) -> Vec<(f64, f64)> {
    let (Some(&from), Some(&to)) = (levels.first(), levels.last()) else { return Vec::new() };
    let mut steps = Vec::new();
    if !upright {
        let coarse = ((to - from) / LEAST_STEP).ceil().clamp(1.0, COARSE_STEPS);
        steps.extend((1..=FINE_STEPS).map(|k| from + FINE * k as f64));
        steps.extend((1..COARSE_STEPS as usize).map(|k| from + (to - from) * k as f64 / coarse));
        steps.sort_by(f64::total_cmp);
        steps.dedup_by(|a, b| (*a - *b).abs() <= THIN);
    }
    let mut places = Vec::new();
    for band in levels.windows(2) {
        let [low, high] = band else { continue };
        if upright {
            places.push((0.5 * (low + high), *high));
            continue;
        }
        let in_by = hair.min(0.25 * (high - low));
        let (first, last) = (low + in_by, high - in_by);
        places.push((first, first));
        places.extend(steps.iter().filter(|z| **z > first && **z < last).map(|z| (*z, *z)));
        places.push((last, *high));
    }
    places
}

/// The part at `places`, each with the height it stands for the part up to.
fn cut_at(bodies: &[(&str, &Body)], plane: &Plane, places: &[(f64, f64)]) -> Result<Vec<PartAt>, String> {
    let mut part = Vec::with_capacity(places.len());
    for &(z, up_to) in places {
        let mut pieces = Vec::new();
        for &(name, body) in bodies {
            if let Some(above) = cut_faces(body, &plane.offset(z)).map_err(|e| format!("body '{name}' at Z {z:.3} mm: {e}"))? {
                pieces.extend(above.faces);
            }
        }
        part.push(PartAt::new(up_to, pieces));
    }
    Ok(part)
}
