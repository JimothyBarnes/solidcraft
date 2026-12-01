//! The part above a height, seen from above: its shadow (decision 0061 of the CAM work). A shadow
//! gets smaller with height and holds every bulge, lean and overhang above it, so that a tool
//! which is no wider lower down hits the part just where it is nearer to the shadow at some height
//! than it is wide there.
//!
//! The edge of a shadow is among these, and all of them lie in it: the section at its height, the
//! edges above that, and the silhouettes of the curved faces above it as the kernel traces them.
//! So no outline has to be put together to know how far a place outside it is from it. Whether a
//! place is in it is another question, for the part's highest point there ([`super::cam_heights`]).
//!
//! What can't be read is an error, and never taken for nothing being there.
use solidcore_record::{Loop2, Plane, Seg2, Vec2, Vec3};
use solidcraft_cam::PartAt;
use solidcraft_doc::project::extruded_along;
use solidcraft_geom::prelude::*;
use solidcraft_geom::section::CurveAccuracy;
use solidcraft_geom::{Aabb2, Seg2Geom};
use solidcraft_kernel::{Body, PlanarPiece, hlr, projection};

use super::cam_heights::around;
use super::cam_outline::{cut_faces, fitted, spline_arcs};

/// How many samples of each piece of a face's edge its silhouettes are trimmed by. With the 1,024
/// of a sketch's projection a ring takes 0.8 s, and with these 9 ms, its silhouettes as exact and
/// their ends off by 0.0004 mm at the most ([`hlr::PrepareReport::max_trim_chord`]).
const SAMPLES: usize = 64;
/// The steps one edge's projection may take.
const EDGE_WORK: usize = 262_144;
/// Something no larger than this seen from above is a point, mm, as an upright edge is. It is the
/// end of what meets it there.
const POINT: f64 = 1e-6;

/// What of some bodies is above a height, seen from above.
#[derive(Clone)]
pub(super) struct Shadow {
    /// The lines and arcs that its edge is among, all in it, but for those that are `measured`.
    pub part: PartAt,
    /// How far off those may be at the most, mm.
    pub off: f64,
    /// Those that were only measured at samples, which is no bound between them.
    pub measured: PartAt,
    /// How far off those are at the samples at the most, mm.
    pub measured_off: f64,
    /// The boxes round its free-form faces, seen from above, but for those that go straight up: the
    /// kernel can miss parts of the silhouettes of the others. Each holds all of its face.
    pub freeform: Option<PartAt>,
}

/// The shadow of `bodies` (each with its name, for errors) above `plane`.
pub(super) fn shadow(bodies: &[(&str, &Body)], plane: &Plane) -> Result<Shadow, String> {
    let mut found = Found::default();
    for &(name, body) in bodies {
        let of = |why: String| format!("body '{name}' from above: {why}");
        let Some(above) = cut_faces(body, plane).map_err(of)? else { continue };
        edges(&above.kept, plane, &mut found.segs).map_err(of)?;
        silhouettes(&above.kept, plane, &mut found).map_err(of)?;
    }
    Ok(Shadow {
        part: PartAt::of_edges(0.0, found.segs),
        off: found.off,
        measured: PartAt::of_edges(0.0, found.measured),
        measured_off: found.measured_off,
        freeform: (!found.freeform.is_empty()).then(|| PartAt::new(0.0, found.freeform.into_iter().map(|ring| vec![ring]).collect())),
    })
}

/// What is found of a shadow so far.
#[derive(Default)]
struct Found {
    segs: Vec<Seg2>,
    off: f64,
    measured: Vec<Seg2>,
    measured_off: f64,
    freeform: Vec<Loop2>,
}

/// Adds the edges of `kept`, seen in `plane`, to `segs`.
fn edges(kept: &Body, plane: &Plane, segs: &mut Vec<Seg2>) -> Result<(), String> {
    let record = kept.record();
    let tol = kept.planar_edges_tolerance();
    for edge in &record.edges {
        let end = |v: u32| record.vertices.get(v as usize).map(|v| Vec3::from(v.point));
        let [Some(a), Some(b)] = edge.vertices.map(end) else { return Err("an edge has no end".into()) };
        let read = projection::project_curve(edge.parameters(), edge.interval, true, [a, b], plane, tol, &mut { EDGE_WORK });
        for piece in read.ok_or("an edge can't be read exactly")? {
            match &piece {
                PlanarPiece::Seg(seg) => add(seg, segs)?,
                PlanarPiece::Spline(spline) => {
                    if !is_point(spline.points.iter().copied().collect())? {
                        segs.extend(spline_arcs(spline)?);
                    }
                }
            }
        }
    }
    Ok(())
}

/// Adds the silhouettes of `kept`'s curved faces, seen from above `plane`, to what is `found`.
fn silhouettes(kept: &Body, plane: &Plane, found: &mut Found) -> Result<(), String> {
    let said = |e: hlr::HlrError| format!("its outline can't be found ({e:?})");
    let mut opts = hlr::Options { trim_samples: SAMPLES, threads: 1, ..hlr::Options::default() };
    let def = hlr::prepare(kept.record(), &opts).map_err(said)?;
    if let Some((_, why)) = def.report.unsupported_trims.first() {
        return Err(format!("a face can't be read ({why})"));
    }
    // A face that goes straight up is seen edge-on all over: its edges are all there is of it.
    let others = def.report.freeform_faces.iter().copied().filter(|face| !extruded_along(kept.record(), *face, plane.normal()));
    for face in others {
        opts.freeform = true;
        found.freeform.push(seen_box(kept, face, plane)?);
    }
    let view = hlr::View { x: plane.x, y: plane.y, d: plane.normal() };
    let placed = hlr::Placement { body: 0, rotation: [Vec3::X, Vec3::Y, Vec3::Z], translation: Vec3::ZERO - plane.origin };
    let trimmed = def.report.max_trim_chord;
    for silhouette in hlr::silhouettes(&def, &placed, &view, &opts).map_err(said)? {
        let (segs, most, off) = match silhouette.accuracy {
            CurveAccuracy::Analytic => (&mut found.segs, &mut found.off, 0.0),
            CurveAccuracy::Bounded { max_deviation_mm } => (&mut found.segs, &mut found.off, max_deviation_mm),
            CurveAccuracy::Sampled { max_sample_deviation_mm } => (&mut found.measured, &mut found.measured_off, max_sample_deviation_mm),
        };
        let off = off + trimmed;
        if !off.is_finite() {
            return Err("how exact its outline is is not known".into());
        }
        *most = most.max(off);
        for seg in &silhouette.geometry {
            add(seg, segs)?;
        }
    }
    Ok(())
}

/// The box round `kept`'s face `face`, or round all of it where that can't be told, as it is seen in
/// `plane`.
fn seen_box(kept: &Body, face: usize, plane: &Plane) -> Result<Loop2, String> {
    let [lo, hi] = match around(kept, face) {
        Some(held) => held,
        None => kept.exact_bounds().map(|bounds| [bounds.min, bounds.max]).map_err(|e| e.to_string())?,
    };
    let corner =
        |k: usize| Vec3 { x: if k & 1 == 0 { lo.x } else { hi.x }, y: if k & 2 == 0 { lo.y } else { hi.y }, z: if k & 4 == 0 { lo.z } else { hi.z } };
    let seen: Aabb2 = (0..8).map(|k| plane.to_local(corner(k))).collect();
    if seen.is_empty() {
        return Err("where a free-form face is is not known".into());
    }
    let (right, left) = (Vec2 { x: seen.max.x, y: seen.min.y }, Vec2 { x: seen.min.x, y: seen.max.y });
    let corners = [seen.min, right, seen.max, left, seen.min];
    let segs = corners.windows(2).filter_map(|ends| <[Vec2; 2]>::try_from(ends).ok()).map(|[a, b]| Seg2::Line { a, b }).collect();
    Ok(Loop2 { segs })
}

/// Adds `seg` to `segs` as lines and arcs, unless it is a point.
fn add(seg: &Seg2, segs: &mut Vec<Seg2>) -> Result<(), String> {
    if !is_point(seg.bounds())? {
        segs.extend(fitted(seg)?);
    }
    Ok(())
}

/// Whether something with the box `around` it is a point. A box leaves out what is not finite, and
/// one with nothing in it is no point.
fn is_point(around: Aabb2) -> Result<bool, String> {
    if around.is_empty() { Err("a curve has no finite place".into()) } else { Ok(around.diagonal() <= POINT) }
}
