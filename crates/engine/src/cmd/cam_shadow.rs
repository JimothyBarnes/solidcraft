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
use solidcraft_cam::PartAt;
use solidcraft_doc::project::extruded_along;
use solidcraft_geom::prelude::*;
use solidcraft_geom::section::CurveAccuracy;
use solidcraft_geom::{Aabb2, Seg2Geom};
use solidcraft_kernel::api::{Loop2, Plane, Seg2, Vec2, Vec3};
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
    /// The boxes round its free-form faces, seen from above, but for those that go straight up (the
    /// kernel can miss parts of the silhouettes of the others), and round those it can't read the
    /// trim of, but for flat ones. Each holds all of its face.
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
                    if !is_point(&spline.points)? {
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
    // A face whose trim the kernel can't read has no silhouettes: as a free-form face, unless it is flat or
    // goes straight up, when its edges are all there is of it seen from above.
    for (face, _) in &def.report.unsupported_trims {
        if kept.planar_face(*face).is_none() && !extruded_along(kept.record(), *face, plane.normal()) {
            found.freeform.push(seen_box(kept, *face, plane)?);
        }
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
    // Where any of its control points is not finite, some of these are not.
    let along: Vec<Vec2> = (0..=4).map(|k| seg.point_at(0.25 * f64::from(k))).collect();
    if !is_point(&along)? || !is_small(seg.bounds())? {
        segs.extend(fitted(seg)?);
    }
    Ok(())
}

/// Whether `points` are all one, as near as makes no difference. An error where one is not finite, or
/// there are none: a box round them would leave out those, and what can't be read is no point.
fn is_point(points: &[Vec2]) -> Result<bool, String> {
    if !points.iter().all(|point| point.is_finite()) {
        return Err("a curve has a place that is not finite".into());
    }
    is_small(points.iter().copied().collect())
}

/// Whether the box `around` something is that of a point.
fn is_small(around: Aabb2) -> Result<bool, String> {
    if around.is_empty() { Err("a curve has no place".into()) } else { Ok(around.diagonal() <= POINT) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Session;
    use serde_json::{Value, json};

    fn made(id: &str, params: Value) -> Body {
        let mut s = Session::default();
        s.execute(id, &params).unwrap_or_else(|e| panic!("{id} {params}: {e}"));
        s.world_state().unwrap().bodies[0].body.clone()
    }

    fn at(z: f64) -> Plane {
        Plane { origin: Vec3 { x: 0.0, y: 0.0, z }, x: Vec3::X, y: Vec3::Y }
    }

    #[test]
    fn what_cant_be_read_is_an_error_and_only_what_is_a_point_is_left_out() {
        let v = |x: f64, y: f64| Vec2 { x, y };
        let mut segs = Vec::new();
        // An upright edge, seen from above.
        add(&Seg2::Line { a: v(3.0, 4.0), b: v(3.0, 4.0 + 1e-9) }, &mut segs).unwrap();
        assert!(segs.is_empty());
        add(&Seg2::Line { a: v(3.0, 4.0), b: v(3.0, 4.001) }, &mut segs).unwrap();
        // A whole circle ends where it begins.
        add(&Seg2::Arc { center: v(0.0, 0.0), radius: 5.0, start: 0.0, sweep: std::f64::consts::TAU }, &mut segs).unwrap();
        assert!(segs.len() >= 2, "{segs:?}");
        // One end that is not finite, the other, and both: the box round it is a point, or nothing.
        let read = segs.len();
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for (a, b) in [(v(bad, 0.0), v(1.0, 1.0)), (v(1.0, 1.0), v(0.0, bad)), (v(bad, bad), v(bad, bad))] {
                assert!(add(&Seg2::Line { a, b }, &mut segs).is_err(), "{a:?} {b:?}");
            }
            let cubic = Seg2::Cubic { p0: v(1.0, 1.0), p1: v(1.0, bad), p2: v(1.0, 1.0), p3: v(1.0, 1.0) };
            assert!(add(&cubic, &mut segs).is_err(), "{bad}");
            assert!(is_point(&[v(1.0, 1.0), v(bad, 1.0)]).is_err());
        }
        assert!(is_point(&[]).is_err() && segs.len() == read);
        // A mesh has no exact faces or edges.
        let corner = |x: f64, y: f64, z: f64| Vec3 { x, y, z };
        let corners = [corner(0.0, 0.0, 0.0), corner(20.0, 0.0, 0.0), corner(0.0, 20.0, 0.0), corner(0.0, 0.0, 20.0)];
        let mesh = solidcraft_kernel::mesh_body(&corners, &[[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]]).unwrap();
        let solid = made("solid.box", json!({"length": 10, "width": 10, "height": 10, "corner": [30, 0, 0]}));
        let why = shadow(&[("Solid", &solid), ("Mesh", &mesh)], &at(5.0)).err().unwrap();
        assert!(why.contains("'Mesh'") && why.contains("mesh"), "{why}");
    }

    #[test]
    fn a_shadow_has_what_is_exact_apart_from_what_is_only_measured() {
        // How far out its lines and arcs go the other way along X, of those that are exact and of those that are
        // measured. (A ring's seam goes round its tube where X is greatest, and is as far out there as its outline.)
        let out = |part: &PartAt| {
            let needs = |needs: f64| {
                let path = [(Vec2 { x: -100.0, y: -50.0 }, Vec2 { x: -100.0, y: 50.0 })];
                solidcraft_cam::too_near(&path, std::slice::from_ref(part), |_| needs, 0.0).unwrap()
            };
            needs(99.0).map(|found| 100.0 - found.room)
        };
        // A ball, and a ring that lies: exact, and 8 and 26 out.
        let ball = shadow(&[("Ball", &made("solid.sphere", json!({"radius": 8, "center": [0, 0, 20]})))], &at(1.0)).unwrap();
        let lying = made("solid.torus", json!({"major": 20, "minor": 6, "center": [0, 0, 20]}));
        let lying = shadow(&[("Ring", &lying)], &at(1.0)).unwrap();
        for (shadow, want) in [(&ball, 8.0), (&lying, 26.0)] {
            // The nearest place is named to within 0.05.
            assert!(out(&shadow.part).is_some_and(|out| (out - want).abs() < 0.06), "{want}: {:?}", out(&shadow.part));
            assert!(out(&shadow.measured).is_none() && shadow.off < 1e-3 && shadow.freeform.is_none(), "{want}: {}", shadow.off);
        }
        // One that leans by 45 degrees along X (`solid.torus` takes no axis): its outline is 20 cos 45 + 6 out, and is
        // measured; on this side its edges are not so far out. One that stands is as far out as its tube, however that is known.
        for (degrees, want) in [(45.0_f64, 20.0 * std::f64::consts::FRAC_1_SQRT_2 + 6.0), (90.0, 6.0)] {
            let flat = made("solid.torus", json!({"major": 20, "minor": 6}));
            let turned = solidcraft_kernel::transform(&flat, Vec3 { x: 0.0, y: 0.0, z: 40.0 }, Vec3::ZERO, Vec3::Y, degrees.to_radians()).unwrap();
            let bounds = turned.exact_bounds().unwrap();
            assert!((bounds.max.x - want).abs() < 1e-3 && (bounds.max.y - 26.0).abs() < 1e-3, "{degrees}: {bounds:?}");
            let turned = shadow(&[("Ring", &turned)], &at(1.0)).unwrap();
            let (exact, measured) = (out(&turned.part), out(&turned.measured));
            let most = exact.into_iter().chain(measured).fold(f64::NEG_INFINITY, f64::max);
            assert!((most - want).abs() < 0.06, "{degrees}: {exact:?} and {measured:?}, not {want}");
            assert!(turned.off.max(turned.measured_off) < 1e-2 && turned.freeform.is_none(), "{degrees}: {} {}", turned.off, turned.measured_off);
            if degrees == 45.0 {
                assert!(measured.is_some() && exact.is_none_or(|exact| exact < want - 1.0), "{exact:?} and {measured:?}");
            }
        }
    }
}
