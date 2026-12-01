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
use solidcore_record::{Plane, Seg2, Vec3};
use solidcraft_cam::PartAt;
use solidcraft_geom::prelude::*;
use solidcraft_geom::section::CurveAccuracy;
use solidcraft_geom::{Aabb2, Seg2Geom};
use solidcraft_kernel::{Body, PlanarPiece, hlr, projection};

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
    /// The lines and arcs that its edge is among, all in it.
    pub part: PartAt,
    /// How far off they may be, mm, as far as that is known.
    pub off: f64,
    /// Whether some were only measured at samples, which is no bound between them.
    pub sampled: bool,
    /// Whether it has faces that are free-form, whose silhouettes the kernel can miss parts of.
    pub freeform: bool,
}

/// The shadow of `bodies` (each with its name, for errors) above `plane`.
pub(super) fn shadow(bodies: &[(&str, &Body)], plane: &Plane) -> Result<Shadow, String> {
    let mut segs: Vec<Seg2> = Vec::new();
    let mut shadow = Shadow { part: PartAt::of_edges(0.0, Vec::new()), off: 0.0, sampled: false, freeform: false };
    for &(name, body) in bodies {
        let of = |why: String| format!("body '{name}' from above: {why}");
        let Some(above) = cut_faces(body, plane).map_err(of)? else { continue };
        edges(&above.kept, plane, &mut segs).map_err(of)?;
        silhouettes(&above.kept, plane, &mut segs, &mut shadow).map_err(of)?;
    }
    shadow.part = PartAt::of_edges(0.0, segs);
    Ok(shadow)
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

/// Adds the silhouettes of `kept`'s curved faces, seen from above `plane`, to `segs`, and what is
/// known of them to `shadow`.
fn silhouettes(kept: &Body, plane: &Plane, segs: &mut Vec<Seg2>, shadow: &mut Shadow) -> Result<(), String> {
    let said = |e: hlr::HlrError| format!("its outline can't be found ({e:?})");
    let opts = hlr::Options { trim_samples: SAMPLES, threads: 1, freeform: true, ..hlr::Options::default() };
    let def = hlr::prepare(kept.record(), &opts).map_err(said)?;
    if let Some((_, why)) = def.report.unsupported_trims.first() {
        return Err(format!("a face can't be read ({why})"));
    }
    shadow.freeform |= !def.report.freeform_faces.is_empty();
    let view = hlr::View { x: plane.x, y: plane.y, d: plane.normal() };
    let placed = hlr::Placement { body: 0, rotation: [Vec3::X, Vec3::Y, Vec3::Z], translation: Vec3::ZERO - plane.origin };
    let mut off = 0.0_f64;
    for silhouette in hlr::silhouettes(&def, &placed, &view, &opts).map_err(said)? {
        match silhouette.accuracy {
            CurveAccuracy::Analytic => {}
            CurveAccuracy::Bounded { max_deviation_mm } => off = off.max(max_deviation_mm),
            CurveAccuracy::Sampled { max_sample_deviation_mm } => {
                off = off.max(max_sample_deviation_mm);
                shadow.sampled = true;
            }
        }
        for seg in &silhouette.geometry {
            add(seg, segs)?;
        }
    }
    off += def.report.max_trim_chord;
    if !off.is_finite() {
        return Err("how exact its outline is is not known".into());
    }
    shadow.off = shadow.off.max(off);
    Ok(())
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
