//! The part's turned profile (decision 0079 of the CAM work): the half of its section through the spindle's axis, as the lathe
//! sees it, and the boundary the tool's imaginary tip keeps to beside it.
//!
//! Points are [`Vec2`]s with `x` along the axis (the lathe's Z, + toward the free end) and `y` from it (the lathe's X, a
//! radius). The section comes from the model's exact faces (decision 0076): lines and arcs.

use std::f64::consts::{PI, TAU};

use solidcraft_geom::{Loop2Geom, Seg2Geom};
use solidcraft_kernel_api::{Loop2, Region2, Seg2, Vec2};

use crate::offset::offset_region;
use crate::{Error, Result};

/// How near the axis a point is on it, mm.
const ON_AXIS: f64 = 1e-6;
/// How near two points are one, where pieces of a section touch, mm.
const SAME_POINT: f64 = 1e-6;
/// How far a pass's level is taken above a boundary it runs along, so that touching it is not stopping at it, mm.
const TOUCH: f64 = 1e-6;

/// A part turned about the axis, as its profile has it.
#[derive(Clone, Debug, PartialEq)]
pub struct TurnedProfile {
    /// What is turned: the outline from the front face's outer corner to the back face's, the faces left out, front first.
    pub outside: Vec<Seg2>,
    /// The part as the tool must not cut into it: the half section closed along the axis, its back face replaced by its last
    /// diameter carried on past the back (the bar beyond the part is left for holding and parting off, not turned below it).
    pub region: Region2,
    /// Where its front and back faces are along the axis, mm.
    pub front: f64,
    pub back: f64,
    /// Its inside, a hole on the axis (decision 0083 of the CAM work): from the front face's inner corner along the hole's
    /// walls and steps to its bottom, down to the axis, or to the back face's inner corner when it goes through. Empty for a
    /// part solid to the axis.
    pub inside: Vec<Seg2>,
    /// Whether the hole goes through the part.
    pub through: bool,
}

/// The profile of a part whose section through the axis has the rings `rings` (each face's rings, outer first, as a section
/// reads them; the whole section, both sides of the axis). The part is one ring across the axis (solid to the axis, or with a
/// blind hole on it), or one ring on each side of it (bored through).
pub fn turned_profile(rings: &[Loop2]) -> Result<TurnedProfile> {
    let bad = |m: &str| Err(Error::BadValue(m.into()));
    let crossing = |ring: &&Loop2| {
        let ys = ring.segs.iter().flat_map(|s| [s.start().y, s.end().y, s.mid().y]);
        let (lo, hi) = ys.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), y| (lo.min(y), hi.max(y)));
        lo < -ON_AXIS && hi > ON_AXIS
    };
    let crossing_rings: Vec<&Loop2> = rings.iter().filter(crossing).collect();
    let ring = match crossing_rings.as_slice() {
        [] => return bored_through(rings),
        [one] => one.ccw(),
        // A body made of pieces joined end to end can have its section in touching faces, one a piece: their shared edges
        // cancel, and what is left is one ring.
        many => match joined(many) {
            Some(one) => one.ccw(),
            None => return bad("the section has more than one piece across the axis: one turned part at a time"),
        },
    };
    // The pieces of the ring above the axis, each segment split where it crosses it.
    let mut pieces: Vec<(Seg2, bool)> = Vec::new();
    for seg in &ring.segs {
        for piece in split_at_axis(seg) {
            let above = piece.mid().y > ON_AXIS;
            pieces.push((piece, above));
        }
    }
    // One run of them above the axis, from where the ring crosses it going up (the front) to where it comes down (the back).
    let n = pieces.len();
    let first = (0..n).find(|&k| !pieces[k].1 && pieces[(k + 1) % n].1).map(|k| (k + 1) % n);
    let Some(first) = first else { return bad("the section does not reach above the axis") };
    let run: Vec<Seg2> = (0..n).map(|k| pieces[(first + k) % n]).take_while(|p| p.1).map(|p| p.0).collect();
    if pieces.iter().filter(|p| p.1).count() != run.len() {
        return bad("the section crosses the axis more than twice: one turned part at a time, solid about its axis");
    }
    profile_of(&run, false)
}

/// The profile of a part bored through: the ring of its section above the axis (`rings` has one on each side, and none
/// across), from the back face's inner corner round to it again.
fn bored_through(rings: &[Loop2]) -> Result<TurnedProfile> {
    let bad = |m: &str| Err(Error::BadValue(m.into()));
    let above = |ring: &&Loop2| ring.segs.iter().flat_map(|s| [s.start().y, s.end().y, s.mid().y]).all(|y| y > ON_AXIS);
    let above_rings: Vec<&Loop2> = rings.iter().filter(above).collect();
    let ring = match above_rings.as_slice() {
        [] => return bad("the part's section does not reach above the spindle's axis: is the setup's axis the part's?"),
        [one] => one.ccw(),
        many => match joined(many) {
            Some(one) => one.ccw(),
            None => return bad("the section has more than one piece above the axis: one turned part at a time"),
        },
    };
    // From the back face's inner corner: the segment after the last of the back face going down.
    let back = ring.segs.iter().flat_map(|s| [s.start().x, s.end().x]).fold(f64::INFINITY, f64::min);
    let on_back = |s: &Seg2| (s.start().x - back).abs() <= 1e-6 && (s.end().x - back).abs() <= 1e-6;
    let n = ring.segs.len();
    let Some(after) = (0..n).find(|&k| on_back(&ring.segs[k]) && !on_back(&ring.segs[(k + 1) % n])).map(|k| (k + 1) % n) else {
        return bad("the part bored through has no back face");
    };
    let run: Vec<Seg2> = (0..n).map(|k| ring.segs[(after + k) % n]).collect();
    profile_of(&run, true)
}

/// The profile from `run`, the section above the axis counter-clockwise: the inside toward the front (none for a part solid
/// to the axis), the front face up, the outside toward the back, the back face down.
fn profile_of(run: &[Seg2], through: bool) -> Result<TurnedProfile> {
    let bad = |m: &str| Err(Error::BadValue(m.into()));
    let ends = || run.iter().flat_map(|s| [s.start().x, s.end().x]);
    let front = ends().fold(f64::NEG_INFINITY, f64::max);
    let Some(end) = run.last().map(Seg2Geom::end) else { return bad("the section does not reach above the axis") };
    let back = end.x;
    if !(front > back) || ends().any(|x| x < back - 1e-6) {
        return bad("the section's front is not toward the free end (+Z), or its back is not its end toward the chuck");
    }
    // The faces at either end, left out of what is turned; the inside before the front face. (A front that comes to a point
    // on the axis, a cone or a ball, has no front face: the outside starts there.)
    let on_face = |s: &Seg2, at: f64| (s.start().x - at).abs() <= 1e-6 && (s.end().x - at).abs() <= 1e-6;
    let i0 = run.iter().position(|s| on_face(s, front)).unwrap_or(0);
    let lead = run[i0..].iter().take_while(|s| on_face(s, front)).count();
    let trail = run.iter().rev().take_while(|s| on_face(s, back)).count();
    if i0 + lead + trail >= run.len() {
        return bad("the section has no outside between its front and back faces");
    }
    let outside: Vec<Seg2> = run[i0 + lead..run.len() - trail].to_vec();
    let inside: Vec<Seg2> = run[..i0].iter().rev().map(Seg2Geom::reversed).collect();
    // The obstacle for a tool outside: the front face, the outside, the last diameter carried past the back, down to the axis
    // and back along it, as if solid to the axis (what is inside is not an outside tool's).
    let end = run.last().map_or(Vec2 { x: back, y: 0.0 }, Seg2Geom::end);
    let last = outside.last().map_or(end, Seg2Geom::end);
    let beyond = (front - back).abs().max(10.0);
    let past = Vec2 { x: back - beyond, y: last.y };
    let foot = Vec2 { x: past.x, y: 0.0 };
    let mut segs: Vec<Seg2> = run[i0..i0 + lead].to_vec();
    let first = segs.first().map_or(Vec2 { x: front, y: 0.0 }, Seg2Geom::start);
    segs.extend(outside.iter().cloned());
    segs.push(Seg2::Line { a: last, b: past });
    segs.push(Seg2::Line { a: past, b: foot });
    segs.push(Seg2::Line { a: foot, b: Vec2 { x: front, y: 0.0 } });
    if first.y > ON_AXIS {
        segs.push(Seg2::Line { a: Vec2 { x: front, y: 0.0 }, b: first });
    }
    let region = Region2 { outer: Loop2 { segs }, holes: Vec::new() };
    Ok(TurnedProfile { outside, region, front, back, inside, through })
}

impl TurnedProfile {
    /// The part's outside radius at `z`: the most its outside reaches there; `None` beyond its front or its back.
    pub fn radius_at(&self, z: f64) -> Option<f64> {
        if !(z <= self.front && z >= self.back) {
            return None;
        }
        self.outside.iter().flat_map(|s| across(s, z)).reduce(f64::max)
    }

    /// The radius of the part's hole at `z`: the most its inside reaches there; `None` where there is no hole (beyond a blind
    /// hole's bottom, or beyond the front or the back).
    pub fn inside_at(&self, z: f64) -> Option<f64> {
        if !(z <= self.front && z >= self.back) {
            return None;
        }
        self.inside.iter().flat_map(|s| across(s, z)).reduce(f64::max).filter(|r| *r > ON_AXIS)
    }

    /// The hole on the axis as a drill sees it: where it ends, whether through, its smallest radius, whether its bottom is
    /// flat; `None` for a part solid to the axis.
    pub fn hole_on_axis(&self) -> Option<crate::turn_drill::HoleOnAxis> {
        let end = self.hole_end()?;
        // Its walls: what of the inside does not come down to the axis (a blind hole's bottom does).
        let walls = self.inside.iter().filter(|s| s.start().y > ON_AXIS && s.end().y > ON_AXIS);
        let radius = walls.flat_map(|s| [s.start().y, s.end().y, s.mid().y]).reduce(f64::min)?;
        let flat_bottom = !self.through
            && self.inside.last().is_some_and(|s| (s.start().x - end).abs() <= 1e-6 && (s.end().x - end).abs() <= 1e-6 && s.end().y <= ON_AXIS);
        Some(crate::turn_drill::HoleOnAxis { front: self.front, end, through: self.through, radius, flat_bottom })
    }

    /// Where the hole ends along Z: its bottom's deepest point on the axis, or the back for a hole through; `None` for a part
    /// solid to the axis.
    pub fn hole_end(&self) -> Option<f64> {
        if self.inside.is_empty() {
            return None;
        }
        if self.through {
            return Some(self.back);
        }
        self.inside.iter().flat_map(|s| [s.start(), s.end()]).filter(|p| p.y <= ON_AXIS).map(|p| p.x).reduce(f64::min)
    }
}

/// Where `seg` crosses the line x = `at`: the y of each crossing (both ends of a segment lying on it).
fn across(seg: &Seg2, at: f64) -> Vec<f64> {
    match *seg {
        Seg2::Line { a, b } => {
            if a.x == b.x {
                return if a.x == at { vec![a.y, b.y] } else { Vec::new() };
            }
            if (a.x - at) * (b.x - at) > 0.0 {
                return Vec::new();
            }
            vec![a.y + (b.y - a.y) * (at - a.x) / (b.x - a.x)]
        }
        Seg2::Arc { center, radius, start, sweep } if radius > 0.0 => {
            let c = (at - center.x) / radius;
            if !(-1.0..=1.0).contains(&c) {
                return Vec::new();
            }
            [c.acos(), -c.acos()]
                .into_iter()
                .filter(|&angle| {
                    let along = if sweep >= 0.0 { (angle - start).rem_euclid(TAU) } else { (start - angle).rem_euclid(TAU) };
                    along <= sweep.abs() + 1e-12
                })
                .map(|angle| center.y + radius * angle.sin())
                .collect()
        }
        _ => Vec::new(),
    }
}

/// The rings `rings` (counter-clockwise or not) of touching pieces as one ring: each segment split where another's end lies on
/// it, the pieces two rings share (one each way) left out, and the rest joined end to end. `None` when they are not one ring.
fn joined(rings: &[&Loop2]) -> Option<Loop2> {
    let segs: Vec<Seg2> = rings.iter().flat_map(|r| r.ccw().segs).collect();
    let ends: Vec<Vec2> = segs.iter().flat_map(|s| [s.start(), s.end()]).collect();
    let near = |a: Vec2, b: Vec2| (a.x - b.x).abs() <= SAME_POINT && (a.y - b.y).abs() <= SAME_POINT;
    // Split each line at the ends of the others that lie on it (the shared edges of touching pieces are lines across the
    // axis or along it).
    let mut pieces: Vec<Seg2> = Vec::new();
    for s in &segs {
        let Seg2::Line { a, b } = *s else {
            pieces.push(*s);
            continue;
        };
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length2 = dx * dx + dy * dy;
        if length2 <= 0.0 {
            continue;
        }
        let mut cuts: Vec<f64> = ends
            .iter()
            .filter_map(|p| {
                let t = ((p.x - a.x) * dx + (p.y - a.y) * dy) / length2;
                let off = ((p.x - a.x) * dy - (p.y - a.y) * dx).abs() / length2.sqrt();
                (off <= SAME_POINT && t > 1e-9 && t < 1.0 - 1e-9).then_some(t)
            })
            .collect();
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|x, y| (*x - *y).abs() < 1e-12);
        let mut from = a;
        for t in cuts.into_iter().chain([1.0]) {
            let to = if t >= 1.0 { b } else { Vec2 { x: a.x + dx * t, y: a.y + dy * t } };
            pieces.push(Seg2::Line { a: from, b: to });
            from = to;
        }
    }
    // The pieces two rings share, one each way, are inside the part: left out.
    let mut gone = vec![false; pieces.len()];
    for i in 0..pieces.len() {
        if gone[i] {
            continue;
        }
        let (a, b) = (pieces[i].start(), pieces[i].end());
        if let Some(j) = (i + 1..pieces.len()).find(|&j| !gone[j] && near(pieces[j].start(), b) && near(pieces[j].end(), a)) {
            (gone[i], gone[j]) = (true, true);
        }
    }
    let mut left: Vec<Seg2> = pieces.into_iter().zip(gone).filter(|(_, g)| !g).map(|(s, _)| s).collect();
    // End to end, from the first.
    let mut ring = vec![left.swap_remove(0)];
    while !left.is_empty() {
        let end = ring.last().map(Seg2Geom::end)?;
        let next = left.iter().position(|s| near(s.start(), end))?;
        ring.push(left.swap_remove(next));
    }
    let closed = ring.first().zip(ring.last()).is_some_and(|(f, l)| near(f.start(), l.end()));
    closed.then_some(Loop2 { segs: ring })
}

/// `seg` in pieces that each lie on one side of the axis (y = 0).
fn split_at_axis(seg: &Seg2) -> Vec<Seg2> {
    match *seg {
        Seg2::Line { a, b } if (a.y < -ON_AXIS && b.y > ON_AXIS) || (a.y > ON_AXIS && b.y < -ON_AXIS) => {
            let t = a.y / (a.y - b.y);
            let m = Vec2 { x: a.x + (b.x - a.x) * t, y: 0.0 };
            vec![Seg2::Line { a, b: m }, Seg2::Line { a: m, b }]
        }
        Seg2::Arc { center, radius, start, sweep } if radius > 0.0 => {
            // Where the circle meets the axis, as fractions of the sweep strictly inside it.
            let s = -center.y / radius;
            if !(-1.0..=1.0).contains(&s) {
                return vec![*seg];
            }
            let mut cuts: Vec<f64> = [s.asin(), PI - s.asin()]
                .into_iter()
                .map(|angle| {
                    let along = if sweep >= 0.0 { (angle - start).rem_euclid(TAU) } else { (start - angle).rem_euclid(TAU) };
                    along / sweep.abs()
                })
                .filter(|t| *t > 1e-9 && *t < 1.0 - 1e-9)
                .collect();
            cuts.sort_by(f64::total_cmp);
            cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
            let mut out = Vec::new();
            let mut from = 0.0;
            for t in cuts.into_iter().chain([1.0]) {
                out.push(Seg2::Arc { center, radius, start: start + sweep * from, sweep: sweep * (t - from) });
                from = t;
            }
            out
        }
        _ => vec![*seg],
    }
}

/// The boundary the imaginary tip of an outside tool with a nose of radius `nose` (tip direction 3) keeps to beside
/// `profile`, with `leave_x` mm left on its diameters (a radius) and `leave_z` on its faces: the part grown by the nose, the
/// path of the nose's centre, moved out by what is left (as a lathe's roughing cycle moves it) and back to the tip.
pub fn tip_boundary(profile: &TurnedProfile, nose: f64, leave_x: f64, leave_z: f64) -> Result<Vec<Region2>> {
    if !(nose >= 0.0 && leave_x >= 0.0 && leave_z >= 0.0) || ![nose, leave_x, leave_z].iter().all(|v| v.is_finite()) {
        return Err(Error::BadValue("the nose radius and what is left must be finite and 0 or more".into()));
    }
    let grown = if nose > 0.0 { offset_region(&profile.region, -nose)? } else { vec![profile.region.clone()] };
    let by = Vec2 { x: leave_z - nose, y: leave_x - nose };
    Ok(grown.iter().map(|r| moved(r, by)).collect())
}

/// The path of the imaginary tip of an outside tool (tip direction 3, nose `nose`) along `profile`'s outside, `leave_x` and
/// `leave_z` mm off it: from the front face's outer corner (the tip touching the face there) round the corner and along the
/// outside until the nose's centre is at `stop` (a Z), where it is cut off: the part is cut to its size as far as `stop`, and
/// the nose rounds what is past it (the imaginary tip is a nose's radius further on). It lies on [`tip_boundary`]'s
/// boundary: the nose's centre `nose` from the part, the arcs round its outer corners and the trims at its inner ones as the
/// part's offset has them.
pub fn tip_path(profile: &TurnedProfile, nose: f64, leave_x: f64, leave_z: f64, stop: f64) -> Result<Vec<Seg2>> {
    let bad = |m: String| Err(Error::BadValue(m));
    if !stop.is_finite() {
        return bad("the Z to stop at must be finite".into());
    }
    let boundary = tip_boundary(profile, nose, leave_x, leave_z)?;
    let by = Vec2 { x: leave_z - nose, y: leave_x - nose };
    // The imaginary tip is the nose's radius toward the chuck of its centre.
    let stop = stop - nose;
    let Some(top) = profile.outside.first().map(Seg2Geom::start) else { return bad("the profile has no outside".into()) };
    if top.y <= ON_AXIS {
        return bad("a front that comes to a point on the axis is not turned yet: give the part a front face".into());
    }
    // Where the grown front face meets its corner's arc, moved as the boundary is: the tip at the face's corner.
    let start = Vec2 { x: profile.front + nose + by.x, y: top.y + by.y };
    let Some(outer) = boundary.iter().map(|r| &r.outer).find(|l| l.segs.iter().any(|s| near(s.start(), start))) else {
        return bad("the part's offset has no corner where its front face meets its outside".into());
    };
    let n = outer.segs.len();
    let Some(first) = outer.segs.iter().position(|s| near(s.start(), start)) else {
        return bad("the part's offset has no corner where its front face meets its outside".into());
    };
    let mut path = Vec::new();
    for k in 0..n {
        let seg = &outer.segs[(first + k) % n];
        let (a, b) = (seg.start(), seg.end());
        if a.x <= stop + 1e-9 {
            break;
        }
        if b.x >= stop - 1e-9 && !(seg_min_x(seg) < stop - 1e-9) {
            path.push(*seg);
            continue;
        }
        // It runs past the stop: up to it, and no further.
        path.extend(cut_at_x(seg, stop));
        break;
    }
    if path.is_empty() {
        return bad(format!("nothing of the outside lies before Z {stop:.3}"));
    }
    Ok(path)
}

fn near(a: Vec2, b: Vec2) -> bool {
    (a.x - b.x).abs() <= 1e-4 && (a.y - b.y).abs() <= 1e-4
}

/// The least x `seg` reaches.
fn seg_min_x(seg: &Seg2) -> f64 {
    match *seg {
        Seg2::Arc { center, radius, start, sweep } => {
            let mut lo = seg.start().x.min(seg.end().x);
            let along = if sweep >= 0.0 { (PI - start).rem_euclid(TAU) } else { (start - PI).rem_euclid(TAU) };
            if along <= sweep.abs() {
                lo = lo.min(center.x - radius);
            }
            lo
        }
        _ => seg.start().x.min(seg.end().x),
    }
}

/// `seg` from its start to where it first comes to x = `at`.
fn cut_at_x(seg: &Seg2, at: f64) -> Option<Seg2> {
    match *seg {
        Seg2::Line { a, b } => {
            if (b.x - a.x).abs() < 1e-12 {
                return None;
            }
            let t = ((at - a.x) / (b.x - a.x)).clamp(0.0, 1.0);
            Some(Seg2::Line { a, b: Vec2 { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t } })
        }
        Seg2::Arc { center, radius, start, sweep } if radius > 0.0 => {
            let c = ((at - center.x) / radius).clamp(-1.0, 1.0);
            let t = [c.acos(), -c.acos()]
                .into_iter()
                .map(|angle| {
                    let along = if sweep >= 0.0 { (angle - start).rem_euclid(TAU) } else { (start - angle).rem_euclid(TAU) };
                    along / sweep.abs()
                })
                .filter(|t| (0.0..=1.0).contains(t))
                .reduce(f64::min)?;
            Some(Seg2::Arc { center, radius, start, sweep: sweep * t })
        }
        _ => None,
    }
}

/// `region` moved by `by`.
fn moved(region: &Region2, by: Vec2) -> Region2 {
    let shift = |p: Vec2| Vec2 { x: p.x + by.x, y: p.y + by.y };
    let ring = |l: &Loop2| Loop2 {
        segs: l
            .segs
            .iter()
            .map(|s| match *s {
                Seg2::Line { a, b } => Seg2::Line { a: shift(a), b: shift(b) },
                Seg2::Arc { center, radius, start, sweep } => Seg2::Arc { center: shift(center), radius, start, sweep },
                ref other => *other,
            })
            .collect(),
    };
    Region2 { outer: ring(&region.outer), holes: region.holes.iter().map(ring).collect() }
}

/// The part as an inside tool must not cut into it (decision 0083): above its inside's walls and past a blind hole's bottom,
/// the inside carried on past the back for a hole through, closed well outside the part. Counter-clockwise.
fn inside_region(profile: &TurnedProfile) -> Result<Region2> {
    let (Some(first), Some(last)) = (profile.inside.first().map(Seg2Geom::start), profile.inside.last().map(Seg2Geom::end)) else {
        return Err(Error::BadValue("the part has no hole on the spindle's axis".into()));
    };
    let beyond = (profile.front - profile.back).abs().max(10.0);
    let outer = profile.outside.iter().flat_map(|s| [s.start().y, s.end().y]).fold(first.y, f64::max) + beyond;
    let far = profile.back - beyond;
    let mut segs: Vec<Seg2> = profile.inside.clone();
    // On past the hole's end: a blind hole's along the axis, a hole through's at its last radius.
    segs.push(Seg2::Line { a: last, b: Vec2 { x: far, y: last.y } });
    segs.push(Seg2::Line { a: Vec2 { x: far, y: last.y }, b: Vec2 { x: far, y: outer } });
    segs.push(Seg2::Line { a: Vec2 { x: far, y: outer }, b: Vec2 { x: profile.front, y: outer } });
    segs.push(Seg2::Line { a: Vec2 { x: profile.front, y: outer }, b: first });
    Ok(Region2 { outer: Loop2 { segs }.ccw(), holes: Vec::new() })
}

/// The boundary the imaginary tip of an inside tool with a nose of radius `nose` (tip direction 2: the tip toward the chuck
/// and away from the axis of the nose's centre) keeps to in `profile`'s hole, with `leave_x` mm left on its walls and `leave_z`
/// on its faces: the part grown by the nose, moved toward the axis and the front by what is left, and on to the tip.
pub fn inside_boundary(profile: &TurnedProfile, nose: f64, leave_x: f64, leave_z: f64) -> Result<Vec<Region2>> {
    if !(nose >= 0.0 && leave_x >= 0.0 && leave_z >= 0.0) || ![nose, leave_x, leave_z].iter().all(|v| v.is_finite()) {
        return Err(Error::BadValue("the nose radius and what is left must be finite and 0 or more".into()));
    }
    let region = inside_region(profile)?;
    let grown = if nose > 0.0 { offset_region(&region, -nose)? } else { vec![region] };
    let by = Vec2 { x: leave_z - nose, y: nose - leave_x };
    Ok(grown.iter().map(|r| moved(r, by)).collect())
}

/// The path of the imaginary tip of an inside tool (tip direction 2, nose `nose`) along `profile`'s inside, `leave_x` and
/// `leave_z` mm off it: from the front face's inner corner round it and along the hole toward the chuck, until the nose's
/// centre is at `stop` (a Z), or, down a blind hole's bottom, until the tip comes to `floor` from the axis (the hole it
/// started in: below it there is nothing to cut). It lies on [`inside_boundary`]'s boundary.
pub fn inside_tip_path(profile: &TurnedProfile, nose: f64, leave_x: f64, leave_z: f64, stop: f64, floor: f64) -> Result<Vec<Seg2>> {
    let bad = |m: String| Err(Error::BadValue(m));
    if !(stop.is_finite() && floor.is_finite()) {
        return bad("the Z to stop at and the hole it starts in must be finite".into());
    }
    let boundary = inside_boundary(profile, nose, leave_x, leave_z)?;
    let by = Vec2 { x: leave_z - nose, y: nose - leave_x };
    let stop = stop - nose;
    let Some(mouth) = profile.inside.first().map(Seg2Geom::start) else { return bad("the part has no hole on the spindle's axis".into()) };
    // Where the grown front face meets its corner's arc, moved as the boundary is: the tip at the hole's mouth.
    let start = Vec2 { x: profile.front + nose + by.x, y: mouth.y + by.y };
    let Some(outer) = boundary.iter().map(|r| r.outer.reversed()).find(|l| l.segs.iter().any(|s| near(s.start(), start))) else {
        return bad("the part's offset has no corner where its front face meets its hole".into());
    };
    let n = outer.segs.len();
    let Some(first) = outer.segs.iter().position(|s| near(s.start(), start)) else {
        return bad("the part's offset has no corner where its front face meets its hole".into());
    };
    let mut path = Vec::new();
    for k in 0..n {
        let seg = outer.segs[(first + k) % n];
        let (a, b) = (seg.start(), seg.end());
        if a.x <= stop + 1e-9 || a.y <= floor + 1e-9 {
            break;
        }
        // Down to the floor (a blind hole's bottom, toward the axis): to it, and no further.
        if b.y < floor - 1e-9 {
            let t = if (a.y - b.y).abs() > 1e-12 { (a.y - floor) / (a.y - b.y) } else { 1.0 };
            path.push(seg.part(0.0, t.clamp(0.0, 1.0)));
            break;
        }
        if b.x >= stop - 1e-9 {
            path.push(seg);
            continue;
        }
        path.extend(cut_at_x(&seg, stop));
        break;
    }
    if path.is_empty() {
        return bad(format!("nothing of the hole lies before Z {stop:.3}"));
    }
    Ok(path)
}

/// Where a pass at the level `x` (the tip's distance from the axis), coming from `z_from` toward the chuck, first meets
/// `boundary`: the greatest Z at or before `z_from` where it crosses it, or `None` where it meets nothing. Running along the
/// boundary at its own height is not meeting it.
pub fn pass_end(boundary: &[Region2], x: f64, z_from: f64) -> Option<f64> {
    let level = x + TOUCH;
    boundary
        .iter()
        .flat_map(Region2::loops)
        .flat_map(|l| l.segs.iter())
        .flat_map(|s| crossings(s, level))
        .filter(|z| *z <= z_from + 1e-9)
        .reduce(f64::max)
}

/// [`pass_end`] for a pass inside a hole: running along a wall at its own height, below it, is not meeting it.
pub fn inside_pass_end(boundary: &[Region2], x: f64, z_from: f64) -> Option<f64> {
    let level = x - TOUCH;
    boundary
        .iter()
        .flat_map(Region2::loops)
        .flat_map(|l| l.segs.iter())
        .flat_map(|s| crossings(s, level))
        .filter(|z| *z <= z_from + 1e-9)
        .reduce(f64::max)
}

/// Where `seg` crosses the line y = `level`: the x of each crossing.
fn crossings(seg: &Seg2, level: f64) -> Vec<f64> {
    match *seg {
        Seg2::Line { a, b } => {
            if (a.y - level) * (b.y - level) > 0.0 || a.y == b.y {
                return Vec::new();
            }
            let t = (level - a.y) / (b.y - a.y);
            vec![a.x + (b.x - a.x) * t]
        }
        Seg2::Arc { center, radius, start, sweep } if radius > 0.0 => {
            let s = (level - center.y) / radius;
            if !(-1.0..=1.0).contains(&s) {
                return Vec::new();
            }
            [s.asin(), PI - s.asin()]
                .into_iter()
                .filter(|&angle| {
                    let along = if sweep >= 0.0 { (angle - start).rem_euclid(TAU) } else { (start - angle).rem_euclid(TAU) };
                    along <= sweep.abs() + 1e-12
                })
                .map(|angle| center.x + radius * angle.cos())
                .collect()
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
#[path = "turn_profile_tests.rs"]
mod tests;
