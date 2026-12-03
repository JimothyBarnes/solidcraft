//! Chains of edges picked on the model, for a contour round them (decision 0038 of the CAM work),
//! read exactly from the bodies' B-rep, never a mesh.
//!
//! An edge is named by a point on it, as upstream's own commands name edges: the edge nearest the
//! point that lies level (in a plane parallel to the setup's XY) is the one. Its chain is the edges
//! joined to it end to end at its height, carried on through every vertex where exactly one other
//! level edge of that height goes on (a boss's outline is one chain, whatever its corners; at a
//! vertex where two could go on, the chain stops: which one is meant can't be told). A chain that
//! comes back to where it began is closed.
//!
//! A chain follows the wall it borders (decision 0043): an edge is the foot of a wall when the
//! body stands above it on one side, and a top when nothing does, and a chain goes on only to
//! edges of its own kind. A step's wall foot is a chain of its own, open where the ledge's
//! outline goes on along the part's sides.
use solidcraft_cam::measure::{self, apart};
use solidcraft_geom::{Loop2Geom, PlaneGeom, Seg2Geom};
use solidcraft_kernel::api::{Loop2, Plane, Region2, Seg2, Vec2, Vec3};
use solidcraft_kernel::{Body, BoolOp, PlanarPiece};

use super::cam_outline::{cut_faces, fitted, hair_of, reaching_past, spline_arcs};

/// The most edges a body may have for its edges to be picked.
const MAX_BODY_EDGES: usize = 20_000;
/// The most edges one chain may have.
const MAX_CHAIN_EDGES: usize = 10_000;
/// How far a picked point may be from the edge it names, mm: a click lands on the edge as the
/// screen draws it, a little off the exact curve.
const REACH: f64 = 2.0;

/// A chain of level edges, in a plane's coordinates.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Chain {
    /// Its height above the plane.
    pub z: f64,
    /// Its pieces, end to end from its start.
    pub segs: Vec<Seg2>,
    pub closed: bool,
    /// Whether its edges are the foot of a wall (the body stands above them on one side), not
    /// the top of one (nothing stands above them).
    pub foot: bool,
    /// The body it is on (its place in the list) and the edges it is made of.
    pub body: usize,
    pub edges: Vec<usize>,
}

impl Chain {
    pub(super) fn length(&self) -> f64 {
        self.segs.iter().map(Seg2Geom::length).sum()
    }
}

/// The most pieces of the part that may stand above the bottom beside open chains.
const MAX_WALLS: usize = 1_000;

/// A level edge of a body.
#[derive(Clone)]
struct Level {
    edge: usize,
    z: f64,
    /// Its pieces in the plane, from its first vertex to its second.
    segs: Vec<Seg2>,
    ends: [u32; 2],
}

/// `p` in `plane`'s coordinates: its place in the plane, and its height above it.
fn local(plane: &Plane, p: Vec3) -> (Vec2, f64) {
    (plane.to_local(p), plane.height(p))
}

/// The level edges of `body` in `plane`: each that lies in a plane parallel to it, read as lines
/// and arcs. An edge that can't be read so is not offered.
fn levels(body: &Body, plane: &Plane) -> Result<Vec<Level>, String> {
    if body.is_mesh() {
        return Ok(Vec::new());
    }
    let record = body.record();
    if record.edges.len() > MAX_BODY_EDGES {
        return Err(format!("it has more than {MAX_BODY_EDGES} edges"));
    }
    let tol = body.planar_edges_tolerance().max(1e-6);
    let vertex = |v: u32| record.vertices.get(v as usize).map(|v| local(plane, Vec3 { x: v.point[0], y: v.point[1], z: v.point[2] }));
    let level: Vec<usize> = (0..record.edges.len())
        .filter(|&i| {
            let Some(edge) = record.edges.get(i) else { return false };
            matches!((vertex(edge.vertices[0]), vertex(edge.vertices[1])), (Some(a), Some(b)) if (a.1 - b.1).abs() <= tol)
        })
        .collect();
    let read = body.planar_edges(plane, &level);
    let mut out = Vec::new();
    for (&i, pieces) in level.iter().zip(read) {
        let (Some(pieces), Some(edge)) = (pieces, record.edges.get(i)) else { continue };
        let mut segs = Vec::new();
        let mut readable = true;
        for piece in &pieces {
            match piece {
                PlanarPiece::Seg(s) => match fitted(s) {
                    Ok(more) => segs.extend(more),
                    Err(_) => readable = false,
                },
                PlanarPiece::Spline(s) => match spline_arcs(s) {
                    Ok(more) => segs.extend(more),
                    Err(_) => readable = false,
                },
            }
        }
        let (Some(start), Some((_, z))) = (vertex(edge.vertices[0]).map(|v| v.0), vertex(edge.vertices[0])) else { continue };
        if !readable || segs.is_empty() {
            continue;
        }
        // From its first vertex to its second.
        let (first, last) = (segs.first().map(Seg2Geom::start), segs.last().map(Seg2Geom::end));
        if let (Some(first), Some(last)) = (first, last)
            && apart(last, start) < apart(first, start)
        {
            segs = segs.iter().rev().map(Seg2Geom::reversed).collect();
        }
        // Without the last bits of the arithmetic, so that an edge at Z -13 reads -13.
        out.push(Level { edge: i, z: (z * 1e9).round() / 1e9, segs, ends: edge.vertices });
    }
    Ok(out)
}

/// How far the point `p` (in the plane, at the height `h`) is from `level`.
fn distance(level: &Level, p: Vec2, h: f64) -> f64 {
    let across = level.segs.iter().map(|seg| apart(p, seg.point_at(seg.closest_param(p)))).fold(f64::INFINITY, f64::min);
    measure::slant(across, h - level.z)
}

/// Which of `levels` at the height `z` are the foot of a wall: `body` stands above each on one
/// side, so it lies on the outline of the body's section a hair above `z`. The others are tops;
/// levels at other heights are neither, and read `false`.
fn feet(body: &Body, plane: &Plane, levels: &[Level], z: f64, (hair, tol): (f64, f64)) -> Result<Vec<bool>, String> {
    let at_z = |l: &Level| (l.z - z).abs() <= tol;
    if !levels.iter().any(at_z) {
        return Ok(vec![false; levels.len()]);
    }
    let rings: Vec<Loop2> = cut_faces(body, &plane.offset(z + hair))?.map(|above| above.faces.into_iter().flatten().collect()).unwrap_or_default();
    let on_outline = |p: Vec2| rings.iter().flat_map(|r| r.segs.iter()).any(|seg| apart(p, seg.point_at(seg.closest_param(p))) <= hair);
    Ok(levels.iter().map(|l| at_z(l) && l.segs.get(l.segs.len() / 2).is_some_and(|seg| on_outline(seg.point_at(0.5)))).collect())
}

/// The chain of `levels` that `start` is in: carried on from each of its ends through every vertex
/// where exactly one other level edge of its height and its kind (`foot`: which are the foot of a
/// wall) goes on, until it comes back or can't go on.
fn chain_from(levels: &[Level], start: usize, tol: f64, foot: &[bool]) -> Result<(Vec<(usize, bool)>, bool), String> {
    let Some(first) = levels.get(start) else { return Ok((Vec::new(), false)) };
    let z = first.z;
    let kind = foot.get(start).copied().unwrap_or(false);
    // The level edges of the chain's height at the vertex `v` other than `arriving`, the edge the
    // chain comes to it by: each with whether it is gone along backwards (to its first vertex).
    let at = |v: u32, arriving: usize| -> Vec<(usize, bool)> {
        levels
            .iter()
            .enumerate()
            .filter(|(k, l)| *k != arriving && (l.z - z).abs() <= tol && foot.get(*k).copied().unwrap_or(false) == kind && l.ends.contains(&v))
            .map(|(k, l)| (k, l.ends[0] != v))
            .collect()
    };
    let mut order = vec![(start, false)];
    let (begin, mut end) = (first.ends[0], first.ends[1]);
    if begin == end {
        return Ok((order, true));
    }
    // On from its end, while exactly one edge goes on and it is not in the chain yet.
    let mut arriving = start;
    loop {
        let next = at(end, arriving);
        let [(k, backwards)] = next.as_slice() else { break };
        if order.iter().any(|(used, _)| used == k) {
            break;
        }
        let Some(l) = levels.get(*k) else { break };
        end = if *backwards { l.ends[0] } else { l.ends[1] };
        order.push((*k, *backwards));
        arriving = *k;
        if order.len() > MAX_CHAIN_EDGES {
            return Err(format!("a chain of more than {MAX_CHAIN_EDGES} edges"));
        }
        if end == begin {
            // Closed, unless more than the chain's own two edges meet where it began.
            let closes = at(begin, arriving).len() == 1;
            return Ok((order, closes));
        }
    }
    // Back from its beginning, likewise.
    let (mut begin, mut arriving) = (begin, start);
    loop {
        let next = at(begin, arriving);
        let [(k, away)] = next.as_slice() else { break };
        if order.iter().any(|(used, _)| used == k) {
            break;
        }
        let Some(l) = levels.get(*k) else { break };
        // Gone along so that it ends at `begin`: backwards when `begin` is its first vertex.
        let backwards = !*away;
        begin = if backwards { l.ends[1] } else { l.ends[0] };
        order.insert(0, (*k, backwards));
        arriving = *k;
        if order.len() > MAX_CHAIN_EDGES {
            return Err(format!("a chain of more than {MAX_CHAIN_EDGES} edges"));
        }
    }
    Ok((order, false))
}

/// The chains `picks` (points on edges, in model coordinates) name in `bodies` (each with its
/// name), in `plane`'s coordinates: one for each pick, but for picks on a chain already named.
pub(super) fn chains(bodies: &[(&str, &Body)], plane: &Plane, picks: &[Vec3]) -> Result<Vec<Chain>, String> {
    let size = bodies.iter().map(|(_, body)| body.size()).fold(0.0, f64::max);
    let tol = hair_of(size) * 0.1;
    let mut read: Vec<Option<Vec<Level>>> = (0..bodies.len()).map(|_| None).collect();
    let mut out: Vec<Chain> = Vec::new();
    for pick in picks {
        let (p, h) = local(plane, *pick);
        let here = format!("X {:.3} mm Y {:.3} mm Z {:.3} mm", pick.x, pick.y, pick.z);
        // The nearest level edge of any body.
        let mut best: Option<(usize, usize, f64)> = None;
        for (b, &(name, body)) in bodies.iter().enumerate() {
            let Some(slot) = read.get_mut(b) else { continue };
            if slot.is_none() {
                *slot = Some(levels(body, plane).map_err(|e| format!("body '{name}': {e}"))?);
            }
            for (k, level) in slot.iter().flatten().enumerate() {
                let far = distance(level, p, h);
                if far <= REACH && best.is_none_or(|(.., nearest)| far < nearest) {
                    best = Some((b, k, far));
                }
            }
        }
        let Some((b, k, _)) = best else {
            return Err(format!(
                "no edge lying level is near the point picked at {here}: the edges picked must lie flat in the setup's XY, such as a wall's top or bottom edge"
            ));
        };
        let Some(levels) = read.get(b).and_then(Option::as_ref) else { continue };
        let Some(edge) = levels.get(k).map(|l| l.edge) else { continue };
        if out.iter().any(|chain| chain.body == b && chain.edges.contains(&edge)) {
            continue;
        }
        let z = levels.get(k).map_or(h, |l| l.z);
        let Some(&(name, body)) = bodies.get(b) else { continue };
        let foot = feet(body, plane, levels, z, (hair_of(size), tol)).map_err(|e| format!("body '{name}': {e}"))?;
        let (order, closed) = chain_from(levels, k, tol, &foot)?;
        let mut segs = Vec::new();
        let mut edges = Vec::new();
        for (k, backwards) in order {
            let Some(l) = levels.get(k) else { continue };
            edges.push(l.edge);
            if backwards {
                segs.extend(l.segs.iter().rev().map(Seg2Geom::reversed));
            } else {
                segs.extend(l.segs.iter().copied());
            }
        }
        out.push(Chain { z, segs, closed, foot: foot.get(k).copied().unwrap_or(false), body: b, edges });
    }
    Ok(out)
}

/// Whether the loops `a` and `b` are of one outline, as a wall's top edge and its foot are: as
/// large, and round the same middle, to a millionth.
pub(super) fn same_outline(a: &Loop2, b: &Loop2) -> bool {
    let (area_a, area_b) = (a.signed_area().abs(), b.signed_area().abs());
    (area_a - area_b).abs() <= 1e-6 * area_a.max(1.0) && apart(a.centroid(), b.centroid()) <= 1e-6 * area_a.sqrt().max(1.0)
}

/// Which of the closed `chains` are pockets' walls and which their islands (decision 0041 of the
/// CAM work), as Pocket cuts inside them. Chains of one outline (a wall's top edge and its foot)
/// are one, from the lowest of them to the highest. An outline inside no other is a pocket's
/// wall; one inside a wall (the smallest outline round it) is an island of it, left standing,
/// unless it is below that one's floor, where it is the wall of a deeper pocket; one inside an
/// island is the wall of a pocket in it when it is below the island's top, and stands with it
/// when it is not. Each wall in the order picked, the lowest chain of its outline, with one chain
/// of each of its islands.
pub(super) fn walls(chains: &[Chain]) -> Vec<(usize, Vec<usize>)> {
    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        Wall,
        Island(usize),
        Stands,
    }
    let n = chains.len();
    let loops: Vec<Loop2> = chains.iter().map(|c| Loop2 { segs: c.segs.clone() }.ccw()).collect();
    let area: Vec<f64> = loops.iter().map(|l| l.signed_area().abs()).collect();
    let area_of = |i: usize| area.get(i).copied().unwrap_or(0.0);
    let z = |i: usize| chains.get(i).map_or(0.0, |c| c.z);
    let same = |a: usize, b: usize| matches!((loops.get(a), loops.get(b)), (Some(a), Some(b)) if same_outline(a, b));
    // Each chain's outline: the first chain picked of it; and how low and how high it was picked.
    let outline: Vec<usize> = (0..n).map(|i| (0..i).find(|&j| same(j, i)).unwrap_or(i)).collect();
    let outline = &outline;
    let of = |o: usize| (0..n).filter(move |&i| outline.get(i) == Some(&o));
    let low = |o: usize| of(o).map(z).fold(f64::INFINITY, f64::min);
    let high = |o: usize| of(o).map(z).fold(f64::NEG_INFINITY, f64::max);
    let firsts: Vec<usize> = (0..n).filter(|&i| outline.get(i) == Some(&i)).collect();
    // The smallest outline round each: larger, with its start inside.
    let round = |o: usize| {
        let start = loops.get(o).and_then(|l| l.segs.first()).map(Seg2Geom::start)?;
        firsts
            .iter()
            .copied()
            .filter(|&r| r != o && !same(r, o) && area_of(r) > area_of(o) && loops.get(r).is_some_and(|l| l.contains(start)))
            .min_by(|&a, &b| area_of(a).total_cmp(&area_of(b)))
    };
    // What each outline is, from the outermost in.
    let mut outer_first = firsts.clone();
    outer_first.sort_by(|&a, &b| area_of(b).total_cmp(&area_of(a)));
    let mut kind = vec![Kind::Wall; n];
    for o in outer_first {
        let is = match round(o).map(|r| (r, kind.get(r).copied().unwrap_or(Kind::Wall))) {
            None => Kind::Wall,
            Some((r, Kind::Wall)) if low(o) >= low(r) - 1e-6 => Kind::Island(r),
            Some((_, Kind::Wall)) => Kind::Wall,
            Some((r, _)) if low(o) < high(r) - 1e-6 => Kind::Wall,
            Some(_) => Kind::Stands,
        };
        if let Some(k) = kind.get_mut(o) {
            *k = is;
        }
    }
    let lowest = |o: usize| of(o).min_by(|&a, &b| z(a).total_cmp(&z(b))).unwrap_or(o);
    firsts
        .iter()
        .copied()
        .filter(|&o| kind.get(o) == Some(&Kind::Wall))
        .map(|wall| (lowest(wall), firsts.iter().copied().filter(|&o| kind.get(o) == Some(&Kind::Island(wall))).collect()))
        .collect()
}

/// Checks that the inside of the closed chain `ring` (in `plane`'s coordinates) is open above the
/// height `bottom`: the region it bounds, shrunk by a hair, as a prism from just above `bottom` to
/// above the bodies, meets none of them. The name of a body in the way, when one is.
pub(super) fn in_the_way<'a>(bodies: &[(&'a str, &Body)], plane: &Plane, ring: &Loop2, bottom: f64) -> Result<Option<&'a str>, String> {
    let size = bodies.iter().map(|(_, body)| body.size()).fold(0.0, f64::max);
    let hair = hair_of(size);
    let cut = plane.offset(bottom + hair);
    let mut top = 0.0_f64;
    for &(name, body) in bodies {
        if let Some(above) = cut_faces(body, &cut).map_err(|e| format!("body '{name}': {e}"))? {
            top = top.max(above.reach);
        }
    }
    if top <= hair {
        return Ok(None);
    }
    let region = Region2 { outer: ring.ccw(), holes: Vec::new() };
    let within = solidcraft_cam::offset_region(&region, hair).map_err(|e| format!("the chain: {e}"))?;
    if within.is_empty() {
        return Ok(None);
    }
    let prisms = solidcraft_kernel::extrude(&cut, &within, 0.0, top + hair).map_err(|e| format!("checking the chain: {e}"))?;
    for &(name, body) in bodies {
        for prism in &prisms {
            if solidcraft_kernel::boolean(prism, body, BoolOp::Intersect).map_err(|e| format!("checking body '{name}': {e}"))?.is_some() {
                return Ok(Some(name));
            }
        }
    }
    Ok(None)
}

/// What stands above the height `bottom` of `plane` beside a contour along open chains (decision
/// 0043 of the CAM work), in the plane's coordinates: the outline of each piece of the bodies'
/// section a hair above it, counter-clockwise, but those inside another (an island in a closed
/// pocket of a wall, which the tool beside the chains never reaches). Refused (the inner error),
/// with the reason: nothing stands there, or something of the part above it reaches out past
/// what does (checked exactly), so a cut beside it would cut into that. The outer error is a
/// body that can't be read.
pub(super) fn standing_above(bodies: &[(&str, &Body)], plane: &Plane, bottom: f64) -> Result<Result<Vec<Region2>, String>, String> {
    let size = bodies.iter().map(|(_, body)| body.size()).fold(0.0, f64::max);
    let cut = plane.offset(bottom + hair_of(size));
    let mut outers: Vec<Loop2> = Vec::new();
    for &(name, body) in bodies {
        if let Some(above) = cut_faces(body, &cut).map_err(|e| format!("body '{name}': {e}"))? {
            outers.extend(above.faces.iter().filter_map(|rings| rings.first()).map(Loop2Geom::ccw));
        }
        if outers.len() > MAX_WALLS {
            return Ok(Err(format!("more than {MAX_WALLS} pieces of the part stand above the bottom (Z {bottom:.3} mm)")));
        }
    }
    let inside_another =
        |i: usize, l: &Loop2| outers.iter().enumerate().any(|(j, other)| j != i && l.segs.first().is_some_and(|seg| other.contains(seg.start())));
    let walls: Vec<Loop2> = outers.iter().enumerate().filter(|(i, l)| !inside_another(*i, l)).map(|(_, l)| l.clone()).collect();
    if walls.is_empty() {
        return Ok(Err(format!(
            "nothing of the part stands above the bottom (Z {bottom:.3} mm) beside the open chains: along the top edge of a wall, give the bottom in the heights, below the edge"
        )));
    }
    if let Some(name) = reaching_past(bodies, &plane.offset(bottom), &walls)? {
        return Ok(Err(format!(
            "something of body '{name}' above the bottom (Z {bottom:.3} mm) reaches out past what stands at the bottom, so a cut along the open chains would cut into it: raise the bottom to its underside"
        )));
    }
    Ok(Ok(walls.into_iter().map(|outer| Region2 { outer, holes: Vec::new() }).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(a: (f64, f64), b: (f64, f64)) -> Seg2 {
        Seg2::Line { a: Vec2 { x: a.0, y: a.1 }, b: Vec2 { x: b.0, y: b.1 } }
    }

    fn level(edge: usize, a: (f64, f64), b: (f64, f64), ends: [u32; 2]) -> Level {
        Level { edge, z: 0.0, segs: vec![line(a, b)], ends }
    }

    fn square(z: f64, x0: f64, x1: f64) -> Chain {
        let c = [(x0, x0), (x1, x0), (x1, x1), (x0, x1)];
        let segs = (0..4).map(|i| line(c[i], c[(i + 1) % 4])).collect();
        Chain { z, segs, closed: true, foot: true, body: 0, edges: Vec::new() }
    }

    #[test]
    fn a_chain_inside_another_and_not_below_it_is_its_island_and_one_below_it_a_deeper_pocket() {
        let chains = vec![
            // 0: a pocket's floor at Z -10, 100 square.
            square(-10.0, 0.0, 100.0),
            // 1: an island's top in it at Z -2.
            square(-2.0, 10.0, 40.0),
            // 2: a deeper pocket in its floor, to Z -15.
            square(-15.0, 60.0, 90.0),
            // 3: a pocket in the island's top, to Z -5, and 4, a chain standing in that one.
            square(-5.0, 20.0, 30.0),
            square(-5.0, 22.0, 28.0),
            // 5: a pocket elsewhere.
            square(-4.0, 200.0, 250.0),
            // 6: the island's foot, of its top's outline; 7: the first pocket's top edge, of its
            // floor's.
            square(-10.0, 10.0, 40.0),
            square(0.0, 0.0, 100.0),
            // 8: a boss's foot on the island's top: it stands with the island.
            square(-2.0, 12.0, 18.0),
        ];
        assert_eq!(walls(&chains), vec![(0, vec![1]), (2, vec![]), (3, vec![4]), (5, vec![])]);
        // The order they are picked in changes only the order the pockets are cut in, and a
        // pocket picked at its top edge and its foot is cut to its foot.
        let mut backwards = chains.clone();
        backwards.reverse();
        let back = |i: usize| chains.len() - 1 - i;
        assert_eq!(walls(&backwards), vec![(back(0), vec![back(6)]), (back(5), vec![]), (back(3), vec![back(4)]), (back(2), vec![])]);
        assert!(walls(&[]).is_empty());
    }

    #[test]
    fn a_chain_goes_on_through_corners_where_one_edge_goes_on_and_stops_where_two_do() {
        // A square 0..10 (vertices 0 1 2 3), its edges given out of order and one backwards, and a
        // line from its corner 2 out to (20, 10) (vertex 4).
        let square = vec![
            level(10, (10.0, 0.0), (10.0, 10.0), [1, 2]),
            level(11, (0.0, 0.0), (10.0, 0.0), [0, 1]),
            level(12, (0.0, 10.0), (0.0, 0.0), [3, 0]),
            level(13, (0.0, 10.0), (10.0, 10.0), [3, 2]),
        ];
        let tops = [false; 5];
        let (order, closed) = chain_from(&square, 1, 1e-6, &tops).unwrap();
        assert!(closed);
        assert_eq!(order.iter().map(|(k, _)| square[*k].edge).collect::<Vec<_>>(), vec![11, 10, 13, 12]);
        // The top edge, given from 3 to 2, is gone along backwards.
        assert_eq!(order.iter().find(|(k, _)| square[*k].edge == 13).map(|(_, b)| *b), Some(true));
        // With a spur at corner 2, two edges go on there: the chain stops at it from both sides.
        let mut spur = square;
        spur.push(level(14, (10.0, 10.0), (20.0, 10.0), [2, 4]));
        let (order, closed) = chain_from(&spur, 1, 1e-6, &tops).unwrap();
        assert!(!closed);
        assert_eq!(order.iter().map(|(k, _)| spur[*k].edge).collect::<Vec<_>>(), vec![13, 12, 11, 10]);
        // An edge of another height does not join: lifted, the right side stops the chain.
        let mut high = spur.clone();
        if let Some(l) = high.get_mut(0) {
            l.z = 5.0;
        }
        let (order, closed) = chain_from(&high, 1, 1e-6, &tops).unwrap();
        assert!(!closed && !order.iter().any(|(k, _)| high[*k].edge == 10));
    }

    #[test]
    fn a_chain_goes_on_only_along_edges_of_its_own_kind() {
        // A ledge 0..10 square (vertices 0 1 2 3) whose back edge, 13 (3 to 2), is the foot of
        // the wall standing on it; its front and sides are tops of the faces going down.
        let ledge = vec![
            level(10, (10.0, 0.0), (10.0, 10.0), [1, 2]),
            level(11, (0.0, 0.0), (10.0, 0.0), [0, 1]),
            level(12, (0.0, 10.0), (0.0, 0.0), [3, 0]),
            level(13, (0.0, 10.0), (10.0, 10.0), [3, 2]),
        ];
        let foot = [false, false, false, true];
        // The wall's foot is a chain of its own, open at both ends.
        let (order, closed) = chain_from(&ledge, 3, 1e-6, &foot).unwrap();
        assert!(!closed);
        assert_eq!(order.iter().map(|(k, _)| ledge[*k].edge).collect::<Vec<_>>(), vec![13]);
        // The tops are one open chain round the other three sides, in order, from either.
        let (order, closed) = chain_from(&ledge, 1, 1e-6, &foot).unwrap();
        assert!(!closed);
        assert_eq!(order.iter().map(|(k, _)| ledge[*k].edge).collect::<Vec<_>>(), vec![12, 11, 10]);
        let (again, _) = chain_from(&ledge, 2, 1e-6, &foot).unwrap();
        assert_eq!(again, order);
        // All of one kind, the outline closes as before; with no kinds given, every edge is a top.
        let (order, closed) = chain_from(&ledge, 3, 1e-6, &[true; 4]).unwrap();
        assert!(closed && order.len() == 4);
        let (order, closed) = chain_from(&ledge, 0, 1e-6, &[]).unwrap();
        assert!(closed && order.len() == 4);
    }
}
