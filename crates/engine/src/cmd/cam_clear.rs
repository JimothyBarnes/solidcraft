//! What a chamfer's tool hits beside the edge it breaks (decision 0058 of the CAM work). It is wider
//! higher up, so that what stands taller than the edge has to be further away than the edge is,
//! on the part's own side as well; and its tip is lower than the edge, so that a floor beside it may
//! be in its way. Both are looked for along the toolpath itself, whichever way its edges are named,
//! and are warned of. What can't be looked at is said too: it is not taken for clear.
use std::sync::Mutex;

use solidcore_record::{Plane, Vec2};
use solidcraft_cam::{Chamfered, Drawn, PartAt, Placement, Setup, TooNear, Tool, Warning, measure, too_near};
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

/// What to check about the part beside the chamfer `done`, made with `tool`.
pub(super) fn chamfer_warnings(s: &Session, cmd: &str, setup: &Setup, placement: &Placement, tool: &Tool, done: &Chamfered) -> Vec<Warning> {
    let plane = Plane { origin: placement.origin, x: placement.x_axis, y: placement.y_axis };
    let looked = with_bodies(s, cmd, setup, |bodies| {
        let named: Vec<(&str, &Body)> = bodies.iter().map(|b| (b.name.as_str(), &b.body)).collect();
        let between = |from: f64, to: f64| {
            let key = reading_key(bodies, &plane, &[from, to]);
            read_or_kept(&BETWEEN, key, || between(&named, &plane, (from, to)).map_err(|e| bad(cmd, e))).map_err(said)
        };
        let at = |places: &[(f64, f64)]| {
            let asked: Vec<f64> = places.iter().flat_map(|(z, up_to)| [*z, *up_to]).collect();
            read_or_kept(&AT, reading_key(bodies, &plane, &asked), || cut_at(&named, &plane, places).map_err(|e| bad(cmd, e))).map_err(said)
        };
        looked_at(placement.model.max.z, tool, done, between, at).map_err(|e| bad(cmd, e))
    });
    looked.unwrap_or_else(|why| {
        let why = said(why);
        let text = format!(
            "what is beside the edges could not be looked at ({why}): check that the tool, its shank and its holder clear all of it, and that its tip does, and simulate it"
        );
        vec![Warning { about: About::Tool, text }]
    })
}

fn looked_at(
    highest: f64,
    tool: &Tool,
    done: &Chamfered,
    between: impl Fn(f64, f64) -> Result<Between, String>,
    at: impl Fn(&[(f64, f64)]) -> Result<Vec<PartAt>, String>,
) -> Result<Vec<Warning>, String> {
    let pieces = done.toolpath.drawn(CHORDS).map_err(|e| e.to_string())?;
    let depth = done.top - done.z;
    let mut tops = done.heights.clone();
    tops.push(done.top);
    tops.sort_by(f64::total_cmp);
    tops.dedup_by(|a, b| (*a - *b).abs() <= THIN);
    let (mut taller, mut lower): (Option<(TooNear, f64)>, Option<(TooNear, f64)>) = (None, None);
    let keep = |worst: &mut Option<(TooNear, f64)>, found: Option<TooNear>, z: f64| {
        if let Some(found) = found.filter(|found| worst.is_none_or(|(was, _)| found.missing() > was.missing())) {
            *worst = Some((found, z));
        }
    };
    for top in tops {
        let tip = top - depth;
        // Where it goes with its tip down there, down to it and its arcs on to the wall and off it
        // too. Higher up it is no wider at any height.
        let down = |a: f64, b: f64| (a.min(b) - tip).abs() <= THIN;
        let path: Vec<(Vec2, Vec2)> = pieces
            .iter()
            .filter(|(how, a, b)| *how != Drawn::Rapid && down(a.z, b.z))
            .map(|(_, a, b)| (Vec2 { x: a.x, y: a.y }, Vec2 { x: b.x, y: b.y }))
            .collect();
        if path.is_empty() {
            return Err(format!("no cut was found at Z {tip:.3} mm"));
        }
        let wide = |part: &PartAt| tool.widest(part.up_to - tip);
        if highest > top + THIN {
            let found = between(top, highest)?;
            let allow = if found.upright { CLOSE } else { BULGE };
            keep(&mut taller, too_near(&path, &found.part, wide, allow).map_err(|e| e.to_string())?, top);
            if !found.upright {
                // A sloping wall and the tool's side are both straight between these.
                let turns = tool.turns().into_iter().map(|turn| tip + turn).filter(|z| *z > top + THIN && *z < highest - THIN);
                let part = at(&turns.map(|z| (z, z + THIN)).collect::<Vec<_>>())?;
                keep(&mut taller, too_near(&path, &part, wide, allow).map_err(|e| e.to_string())?, top);
            }
        }
        // Below the chamfer, whose own wall is as far away as the tool is wide at its lower edge.
        let edge = top - done.leg;
        if edge > tip + THIN {
            let found = between(tip, edge)?;
            keep(&mut lower, too_near(&path, &found.part, wide, -AT_THE_WALL).map_err(|e| e.to_string())?, tip);
        }
    }
    let mut warnings = Vec::new();
    if let Some((found, top)) = taller {
        let hits = if found.missing() > 0.0 { "hits" } else { "all but touches" };
        let text = format!(
            "tool {} {hits} what stands taller than the edge (Z {top:.3} mm): at X {:.3} mm Y {:.3} mm its axis is {:.3} mm from it, and its cutter, shank or holder needs {:.3} mm. Do not run it like this: use a narrower tool, or leave that edge out",
            tool.number, found.at.x, found.at.y, found.room, found.needs
        );
        warnings.push(Warning { about: About::Tool, text });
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
