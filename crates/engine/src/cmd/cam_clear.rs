//! What a tool hits beside what it chamfers, engraves or drills (decision 0058 of the CAM work). It
//! may be wider higher up, and its shank and its holder may be wider still, so that what stands
//! taller than the edge, the surface or the top of the hole has to be further away than its point
//! is. A chamfer's tip is lower than its edge as well, so that a floor beside it may be in its way.
//! Both are looked for along the toolpath itself, whichever way its edges are named, and are warned
//! of. What can't be looked at is said too: it is not taken for clear.
use std::collections::BTreeMap;
use std::sync::Mutex;

use solidcraft_cam::{
    Chamfered, DepthTo, Drawn, Engraved, HoleAt, Move, PartAt, Placement, Setup, TooNear, Tool, Toolpath, Warning, measure, too_near,
    too_near_between,
};
use solidcraft_geom::PlaneGeom as _;
use solidcraft_kernel::api::{Plane, Vec2, Vec3};
use solidcraft_kernel::{Body, FaceSurface};

use super::About;
use super::cam_heights::tops_at;
use super::cam_outline::{cut_faces, hair_of};
use super::cam_shadow::{Shadow, shadow};
use super::manufacture::{read_or_keep, reading_key, said, with_bodies};
use crate::{Session, params::bad};

/// How near the straight pieces that the path is looked at as are to its arcs, mm.
const CHORDS: f64 = 0.002;
/// How much more room than the tool's width is asked for, mm: what those pieces and the arcs fitted
/// to free-form edges are off by. Where walls are curved up the part, what they may bulge out
/// between two heights they are read at, too.
const CLOSE: f64 = 0.005;
const BULGE: f64 = 0.1;
/// Both, for all but a hole, whose own wall is meant to be touched.
const OTHERS: [f64; 2] = [CLOSE, BULGE];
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
/// Where walls are not upright the part is looked at from above (decision 0061). Between two heights
/// the tool widens by no more than this, mm, before it is said to hit or to all but touch there.
const NARROW: f64 = 0.02;
/// The most times the heights between two turns of the tool are halved, on one way. After that the
/// tool is taken to be as wide as it is at the upper one.
const MOST_HALVED: usize = 64;
/// How much worse something between two heights may be than what was found to be looked for, mm.
const MUCH_WORSE: f64 = 0.05;
/// How far above a height its shadow is cut, mm, off any face that lies there.
const HAIR_ABOVE: f64 = THIN;
/// Just above and just below a height where the tool turns, mm: there it has turned already, and not
/// yet.
const A_LITTLE: f64 = 1e-6;
/// What is said of free-form faces that the tool reaches.
const UNSURE: &str = "has faces that are free-form or can't be read exactly, where a hit can be missed";
/// How many readings between two heights are kept, and how many shadows: more than an operation
/// with as many heights as may be looked at asks for, as otherwise all of them are read each time.
const BETWEEN_KEPT: usize = 2 * MOST_HEIGHTS;
const SHADOWS_KEPT: usize = 512;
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
static SAMPLED: Mutex<Vec<(u64, Between)>> = Mutex::new(Vec::new());
static SHADOWS: Mutex<Vec<(u64, Shadow)>> = Mutex::new(Vec::new());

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
    fn allow(&self) -> [f64; 2] {
        match self {
            Cuts::Holes => [-AT_THE_WALL; 2],
            _ => OTHERS,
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

/// The part as it is read for what is beside a way, each reading once and kept.
struct Reading<'a> {
    highest: f64,
    /// The part between two heights, where its walls there are upright: with no sections where
    /// they are not.
    between: &'a dyn Fn(f64, f64) -> Result<Between, String>,
    /// The same with sections at many heights where they are not.
    sampled: &'a dyn Fn(f64, f64) -> Result<Between, String>,
    /// The part above a height, seen from above.
    shadow: &'a dyn Fn(f64) -> Result<Shadow, String>,
    /// The part's highest point at each of these places.
    tops: &'a dyn Fn(&[Vec2]) -> Result<Vec<Option<f64>>, String>,
}

/// What `look` finds of the setup's bodies; where they can't be looked at, that is said.
fn looked(s: &Session, cmd: &str, setup: &Setup, placement: &Placement, look: impl FnOnce(&Reading) -> Result<Vec<Warning>, String>) -> Vec<Warning> {
    let plane = Plane { origin: placement.origin, x: placement.x_axis, y: placement.y_axis };
    let found = with_bodies(s, cmd, setup, |bodies| {
        let named: Vec<(&str, &Body)> = bodies.iter().map(|b| (b.name.as_str(), &b.body)).collect();
        let read = |kept: &Mutex<Vec<(u64, Between)>>, from: f64, to: f64, sampled: bool| {
            let key = reading_key(bodies, &plane, &[from, to]);
            let read = || between(&named, &plane, (from, to), sampled).map_err(|e| bad(cmd, e));
            read_or_keep(kept, key, BETWEEN_KEPT, read).map_err(said)
        };
        let shadow = |z: f64| {
            let key = reading_key(bodies, &plane, &[z]);
            read_or_keep(&SHADOWS, key, SHADOWS_KEPT, || shadow(&named, &plane.offset(z)).map_err(|e| bad(cmd, e))).map_err(said)
        };
        let highest = placement.model.max.z;
        let reading = Reading {
            highest,
            between: &|from, to| read(&BETWEEN, from, to, false),
            sampled: &|from, to| read(&SAMPLED, from, to, true),
            shadow: &shadow,
            tops: &|at| tops_at(&named, &plane, at, highest),
        };
        look(&reading).map_err(|e| bad(cmd, e))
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

/// Where the engraving `done` is meant to cut into the part: along its cuts, as wide as it is at
/// its surface, and into that surface alone.
pub(super) fn engraved(done: &Engraved) -> Result<solidcraft_cam::IntoPart, solidcraft_cam::Error> {
    let pieces = done.toolpath.drawn(CHORDS)?;
    let along = pieces.iter().filter(|(how, a, b)| *how != Drawn::Rapid && a.z.min(b.z) < done.top).map(|(_, a, b)| solidcraft_cam::Along {
        a: Vec2 { x: a.x, y: a.y },
        b: Vec2 { x: b.x, y: b.y },
        reach: 0.5 * done.width,
        top: done.top,
        below: 0.0,
    });
    Ok(solidcraft_cam::IntoPart { depth: done.depth, at: Some(solidcraft_cam::Meant::Along(along.collect())) })
}

/// Where the engraving `done` goes, for what stands taller than its surface.
pub(super) fn engrave_warnings(s: &Session, cmd: &str, setup: &Setup, placement: &Placement, tool: &Tool, done: &Engraved) -> Vec<Warning> {
    looked(s, cmd, setup, placement, |reading| taller(reading, tool, &[way_at(&done.toolpath, done.top, done.z)?], &Cuts::Lines))
}

/// The worst place along `ways`, in words, where one has less room beside what is taller than the
/// tool needs.
fn taller(reading: &Reading, tool: &Tool, ways: &[Way], cuts: &Cuts) -> Result<Vec<Warning>, String> {
    let turns = tool.turns();
    let mut found = Found::default();
    let mut heights: Vec<f64> = Vec::new();
    for way in ways.iter().filter(|way| reading.highest > way.from + THIN) {
        if !heights.contains(&way.from) {
            heights.push(way.from);
        }
        if heights.len() > MOST_HEIGHTS {
            return Err(format!("it cuts from more than {MOST_HEIGHTS} heights"));
        }
        let along = Along { tip: way.tip, from: way.from, width: &|up| tool.widest(up), turns: &turns, allow: cuts.allow() };
        beside(reading, &way.path, &along, way.from, &mut found)?;
    }
    let unsure = found.unsure(tool);
    let Some((found, from)) = found.worst else { return Ok(unsure.into_iter().collect()) };
    let hits = if found.missing() > 0.0 { "hits" } else { "all but touches" };
    let (above, out) = cuts.words();
    let text = format!(
        "tool {} {hits} what stands taller than {above} (Z {from:.3} mm): at X {:.3} mm Y {:.3} mm its axis is {:.3} mm from it, and its cutter, shank or holder needs {:.3} mm. Do not run it like this: use a narrower or a longer tool, or leave that {out} out",
        tool.number, found.at.x, found.at.y, found.room, found.needs
    );
    Ok([Warning { about: About::Tool, text }].into_iter().chain(unsure).collect())
}

/// What to check where the shank or the holder of `tool` is too near the part as it goes along
/// `toolpath` (decision 0060 of the CAM work): of an operation whose cutter is meant to touch the
/// part, so that only what is wider than that is looked at. It is the part itself, whatever stock
/// is still there.
pub(super) fn body_warnings(s: &Session, cmd: &str, setup: &Setup, placement: &Placement, tool: &Tool, toolpath: &Toolpath) -> Vec<Warning> {
    let Some(begins) = tool.body_from() else { return Vec::new() };
    looked(s, cmd, setup, placement, |reading| {
        let ways = lowest_ways(toolpath)?;
        // From where it begins at the lowest, for all of them: for the others it is not there yet lower down.
        let from = ways.iter().map(|way| way.tip).fold(f64::INFINITY, f64::min) + begins;
        let turns: Vec<f64> = tool.turns().into_iter().filter(|turn| *turn >= begins).collect();
        let mut found = Found::default();
        for way in &ways {
            let along = Along { tip: way.tip, from, width: &|up| tool.body(up), turns: &turns, allow: OTHERS };
            beside(reading, &way.path, &along, way.tip, &mut found)?;
        }
        let unsure = found.unsure(tool);
        let Some((found, tip)) = found.worst else { return Ok(unsure.into_iter().collect()) };
        let hits = if found.missing() > 0.0 { "hits" } else { "all but touches" };
        let text = format!(
            "tool {}: its shank or holder {hits} the part, with its tip at Z {tip:.3} mm: at X {:.3} mm Y {:.3} mm its axis is {:.3} mm from it, and its shank or holder needs {:.3} mm. Do not run it like this: use a longer tool, or a narrower holder",
            tool.number, found.at.x, found.at.y, found.room, found.needs
        );
        Ok([Warning { about: About::Tool, text }].into_iter().chain(unsure).collect())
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
        let turns = tool.turns();
        let (mut straight, mut bent) = (Found::default(), Found::default());
        for way in &ways {
            // There is nothing of it below its tip.
            let width = |up: f64| if up > 0.0 { tool.widest(up).max(THIN) } else { 0.0 };
            let along = Along { tip: way.tip, from, width: &width, turns: &turns, allow: OTHERS };
            beside(reading, &way.path, &along, way.tip, &mut straight)?;
            if straight.worst.is_none() {
                let across: Vec<(Vec2, Vec2)> = way.path.iter().copied().filter(|(a, b)| sideways(a.x, b.x) && sideways(a.y, b.y)).collect();
                beside_boxes(reading, &across, &along, way.tip, &mut bent)?;
            }
        }
        let place = |(found, tip): (TooNear, f64)| {
            format!(
                "with its tip at Z {tip:.3} mm: at X {:.3} mm Y {:.3} mm its axis is {:.3} mm from it, and the tool, its shank or its holder needs {:.3} mm",
                found.at.x, found.at.y, found.room, found.needs
            )
        };
        let unsure = straight.unsure(tool).or_else(|| bent.unsure(tool));
        let text = if let Some(worst) = straight.worst {
            let hits = if worst.0.missing() > 0.0 { "hits" } else { "all but touches" };
            format!(
                "tool {} {hits} the part on its way across at the rapid rate, {}. Do not run it like this: raise the height it goes across at",
                tool.number,
                place(worst)
            )
        } else if let Some(worst) = bent.worst {
            format!(
                "tool {} may hit the part on its way across at the rapid rate, where the machine does not go in a straight line, {}. Raise the height it goes across at, or make sure of how the machine goes",
                tool.number,
                place(worst)
            )
        } else {
            return Ok(unsure.into_iter().collect());
        };
        Ok([Warning { about: About::Tool, text }].into_iter().chain(unsure).collect())
    })
}

/// How a tool goes along a way, for what is beside it.
struct Along<'a> {
    tip: f64,
    /// From which height up it is looked at.
    from: f64,
    /// How far from its axis it is at the most anywhere up to so far above its tip: 0 where there
    /// is nothing of it yet.
    width: &'a dyn Fn(f64) -> f64,
    /// How far above its tip its side turns or steps.
    turns: &'a [f64],
    /// How much more room than that is asked for, mm (less, below 0), beside upright walls and others.
    allow: [f64; 2],
}

/// What is found beside an operation's ways.
#[derive(Default)]
struct Found {
    /// The place that misses the most room, with the height that is said of it.
    worst: Option<(TooNear, f64)>,
    /// A place where the tool reaches a face that is free-form or can't be read exactly, or what may
    /// be one, with its tip's height.
    unsure: Option<(Vec2, f64)>,
}

impl Found {
    /// What to check beside free-form faces, where the tool reaches any.
    fn unsure(&self, tool: &Tool) -> Option<Warning> {
        let (at, tip) = self.unsure?;
        let text = format!(
            "tool {}: what is beside its way near X {:.3} mm Y {:.3} mm, with its tip at Z {tip:.3} mm, {UNSURE}: measure that the tool, its shank and its holder clear them",
            tool.number, at.x, at.y
        );
        Some(Warning { about: About::Tool, text })
    }
}

/// Leaves the first of `warnings` that says there are free-form faces: an operation is looked at
/// for more than one thing, and one says it for all.
pub(super) fn say_unsure_once(warnings: &mut Vec<Warning>) {
    let mut said = false;
    warnings.retain(|warning| !warning.text.contains(UNSURE) || !std::mem::replace(&mut said, true));
}

/// How near something is to a way: the place that misses the most of the room it needs at each of
/// these, where one misses any of it and what is allowed.
type Near<'a> = &'a dyn Fn(&[PartAt], &dyn Fn(&PartAt) -> f64, f64) -> Result<Option<TooNear>, String>;

/// Adds to `found` what is beside `path`, with the height `z`.
fn beside(reading: &Reading, path: &[(Vec2, Vec2)], along: &Along, z: f64, found: &mut Found) -> Result<(), String> {
    looked_beside(reading, path, along, z, found, &|part, needs, allow| too_near(path, part, needs, allow).map_err(|e| e.to_string()))
}

/// As [`beside`], where the tool may go by any way in the box between the ends of each of `pieces`.
fn beside_boxes(reading: &Reading, pieces: &[(Vec2, Vec2)], along: &Along, z: f64, found: &mut Found) -> Result<(), String> {
    looked_beside(reading, pieces, along, z, found, &|part, needs, allow| {
        let mut found: Option<TooNear> = None;
        for (a, b) in pieces {
            let here = too_near_between(*a, *b, part, needs, allow).map_err(|e| e.to_string())?;
            found = here.filter(|here| found.is_none_or(|was| here.missing() > was.missing())).or(found);
        }
        Ok(found)
    })
}

fn looked_beside(reading: &Reading, path: &[(Vec2, Vec2)], along: &Along, z: f64, found: &mut Found, near: Near) -> Result<(), String> {
    if path.is_empty() || !(reading.highest > along.from + THIN) {
        return Ok(());
    }
    let wide = |part: &PartAt| if part.up_to > along.tip + THIN { (along.width)(part.up_to - along.tip) } else { 0.0 };
    let [upright, sloping] = along.allow;
    let between = (reading.between)(along.from, reading.highest)?;
    if between.upright {
        keep(&mut found.worst, near(&between.part, &wide, upright)?, z);
        return Ok(());
    }
    if below_shadows(reading, path, along, z, found, near)? {
        // The kernel can miss parts of a free-form face's silhouettes: these are not proof, and neither
        // are sections, but one may show what the other does not.
        keep(&mut found.worst, near(&(reading.sampled)(along.from, reading.highest)?.part, &wide, sloping)?, z);
    }
    Ok(())
}

/// Looks for what is beside `path` in the part's shadows; whether the tool reaches any free-form
/// faces in them, or what may be one.
///
/// Between two heights the tool is at least as wide as just above the lower one, and no wider than
/// just below the upper one. Everything of the part there is in the shadow at the lower one. So it hits
/// where it is nearer to that than the first, and is clear where it is as far as the second. Where
/// neither is so, the heights between are halved. Between two turns of a tool whose side is
/// upright there both are the same, and one shadow is all that is read.
fn below_shadows(reading: &Reading, path: &[(Vec2, Vec2)], along: &Along, z: f64, found: &mut Found, near: Near) -> Result<bool, String> {
    // Where each run of it begins: if that is not in a shadow and it goes near none of its edges, none
    // of the run is in it.
    let mut starts: Vec<Vec2> = Vec::new();
    let mut end: Option<Vec2> = None;
    for (a, b) in path {
        if end != Some(*a) {
            starts.push(*a);
        }
        end = Some(*b);
    }
    let tops = (reading.tops)(&starts)?;
    let mut heights: Vec<f64> =
        along.turns.iter().map(|turn| along.tip + turn).filter(|z| *z > along.from + THIN && *z < reading.highest - THIN).collect();
    heights.extend([along.from, reading.highest]);
    heights.sort_by(f64::total_cmp);
    heights.dedup_by(|a, b| (*a - *b).abs() <= 2.0 * A_LITTLE);
    // The lowest last, to be looked at first: a shadow there holds all those above it.
    let mut bands: Vec<(f64, f64)> =
        heights.windows(2).rev().filter_map(|band| <[f64; 2]>::try_from(band).ok()).map(|[low, high]| (low, high)).collect();
    let [_, sloping] = along.allow;
    let (mut halved, mut freeform) = (0, false);
    while let Some((low, high)) = bands.pop() {
        let least = (along.width)(low - along.tip + A_LITTLE);
        let most = (along.width)(high - along.tip - A_LITTLE).max(least);
        // Nothing of it is there.
        if !(most > 0.0) {
            continue;
        }
        let shadow = (reading.shadow)(low + HAIR_ABOVE.min(0.25 * (high - low)))?;
        if !freeform
            && let Some(boxes) = &shadow.freeform
            && let Some(reached) = near(std::slice::from_ref(boxes), &|_| most, 0.0)?
        {
            freeform = true;
            found.unsure = found.unsure.or(Some((reached.at, along.tip)));
        }
        // Nothing there can be worse than what was found.
        if found.worst.is_some_and(|(worst, _)| most <= worst.missing()) {
            continue;
        }
        let inside = starts.iter().zip(&tops).find(|(_, top)| top.is_some_and(|top| top > low + THIN)).map(|(at, _)| *at);
        let within = |needs: f64, allow: f64, measured: f64| -> Result<Option<TooNear>, String> {
            if let Some(at) = inside {
                return Ok(Some(TooNear { at, room: 0.0, needs }));
            }
            let exact = near(std::slice::from_ref(&shadow.part), &|_| needs, allow)?;
            let other = near(std::slice::from_ref(&shadow.measured), &|_| needs, measured)?;
            Ok(other.filter(|other| exact.is_none_or(|exact| other.missing() > exact.missing())).or(exact))
        };
        // What is only measured has that 0.1 mm more whatever is cut: no wall that is meant to be touched is.
        let Some(may) = within(most, sloping + shadow.off, sloping.max(BULGE) + shadow.measured_off)? else { continue };
        // A hole's own wall is meant to be touched here as well.
        let touches = sloping.min(0.0);
        let does = if least > 0.0 { within(least, touches, touches)? } else { None };
        if does.is_some_and(|does| does.missing() > 0.0) {
            keep(&mut found.worst, does, z);
        }
        if found.worst.is_some_and(|(worst, _)| may.missing() <= worst.missing() + MUCH_WORSE) {
            continue;
        }
        if most - least <= NARROW {
            keep(&mut found.worst, Some(TooNear { needs: least, ..may }), z);
        } else if halved < MOST_HALVED {
            halved += 1;
            let middle = 0.5 * (low + high);
            bands.extend([(middle, high), (low, middle)]);
        } else {
            keep(&mut found.worst, Some(may), z);
        }
    }
    Ok(freeform)
}

/// Where `toolpath` first goes from its start, when that is somewhere else and at the rapid rate.
pub(super) fn first_way(toolpath: &Toolpath) -> Option<Vec3> {
    let first = toolpath.moves.iter().find_map(|m| match *m {
        Move::Rapid { to } => Some(Some(to)),
        Move::Linear { .. } | Move::Arc { .. } | Move::Drill { .. } | Move::Thread { .. } => Some(None),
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
            let found = (reading.sampled)(way.tip, edge)?;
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

/// The part from the height `from` up to `to`; where its walls are not upright, at many heights
/// when it is to be `sampled`, and otherwise at none.
fn between(bodies: &[(&str, &Body)], plane: &Plane, (from, to): (f64, f64), sampled: bool) -> Result<Between, String> {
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
    let part = if upright || sampled { cut_at(bodies, plane, &places(&levels, upright, hair))? } else { Vec::new() };
    Ok(Between { part, upright })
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
