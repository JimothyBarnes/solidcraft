//! The part as heights over a simulation's grid (decision 0015 of the CAM work): the highest
//! point of the bodies over each cell's centre, read from their exact B-rep, never a mesh.
//!
//! A flat face that faces up fills the cells its region covers, exactly: a level one at its own
//! height, a sloping one (a chamfer) at its plane's height over each cell. Its rings are read as
//! Contour and Pocket read theirs. A face that stands upright tops nothing. Any other face (a
//! fillet, a drill point's cone, a dome) may be the top over the cells under it, and those are
//! asked one by one with an exact ray fired down, about a tenth of a millisecond each; which
//! cells those are is the box round the face, or the whole body's where that can't be told
//! ([`around`]). A face may reach out past its edges: a free-form one lies within the control
//! points of its surface, and not within its edges' (a loft's belly).
use solidcraft_cam::{HeightField, measure};
use solidcraft_geom::prelude::*;
use solidcraft_kernel::api::record::brep::blend::BlendDefinition;
use solidcraft_kernel::api::record::brep::{Curve, Surface};
use solidcraft_kernel::api::{Loop2, Plane, Vec2, Vec3};
use solidcraft_kernel::{Body, FaceSurface};

use super::cam_outline::face_rings;

/// A direction this near square to up is upright.
const UPRIGHT: f64 = 1e-9;
/// The most cells asked with a ray.
const MAX_RAYS: usize = 2_000_000;
/// Where a cell's ray is refused, how far beside its centre, each of two ways, it is fired again, mm:
/// the tip of a drill's point has no outward normal. So near, the side of the point is far less
/// above its tip than the cut into the part that a simulation calls a gouge.
const BESIDE: f64 = 1e-3;
/// How many rays are fired together: with one set-up of the body, and one at a time where any of
/// them has an error.
const TOGETHER: usize = 4096;
/// How near a flat face's curved edges are followed when its cells are filled, mm.
const EDGE_TOLERANCE: f64 = 1e-3;

/// The highest point of `bodies` (each with its name, for errors) over each cell of `field`'s
/// grid, which lies in `plane`'s coordinates with heights along its normal: `below` where there
/// is nothing. `top` is a height nothing of the bodies passes.
pub(super) fn part_heights(bodies: &[(&str, &Body)], plane: &Plane, field: &HeightField, top: f64, below: f64) -> Result<Vec<f64>, String> {
    let up = plane.normal();
    let mut heights = vec![below; field.nx * field.ny];
    let mut asked = vec![false; field.nx * field.ny];
    let mut rays = 0;
    for &(name, body) in bodies {
        if body.is_mesh() {
            return Err(format!("body '{name}' is a mesh and has no exact faces: convert it to a solid first"));
        }
        let said = |e: solidcraft_kernel::KernelError| format!("body '{name}': {e}");
        let whole = body.exact_bounds().map_err(said)?;
        let whole = [whole.min, whole.max];
        // Never more than the whole of it, which it has no part outside of.
        let held = |face: usize| around(body, face).map_or(whole, |[lo, hi]| [lo.max(whole[0]), hi.min(whole[1])]);
        // The boxes (in the body's own coordinates) round the faces that may top the cells
        // under them and are not flat.
        let mut boxes: Vec<[Vec3; 2]> = Vec::new();
        for face in 0..body.face_count() {
            let flat = match solidcraft_kernel::face_surface(body, face) {
                Some(FaceSurface::Plane { .. }) => body.planar_face(face),
                Some(FaceSurface::Cylinder { axis, .. }) if measure::runs_along(axis, up, measure::ALONG) => continue,
                Some(_) => None,
                None => body.planar_face(face),
            };
            let Some(on) = flat else {
                boxes.push(held(face));
                continue;
            };
            let rise = measure::slope(&on, up);
            // Upright, or facing down: never the top of anything.
            if rise <= UPRIGHT {
                continue;
            }
            // Facing up, level or sloping: its region's cells, each at the plane's height there.
            // Its rings are read in its own plane and looked at from above.
            let seen = face_rings(body, face, &on).map(|rings| {
                let from_above =
                    |ring: &Loop2| ring.polyline(EDGE_TOLERANCE).into_iter().map(|at| plane.to_local(on.to_world(at))).collect::<Vec<Vec2>>();
                rings.iter().map(from_above).collect::<Vec<_>>()
            });
            match seen {
                Ok(outlines) if rise >= measure::ALONG => {
                    let level = (plane.height(on.origin) * 1e9).round() / 1e9;
                    fill(&mut heights, field, &outlines, |_| level);
                }
                Ok(outlines) => fill(&mut heights, field, &outlines, |at| measure::rise_to(&on, plane.to_world(at), up)),
                Err(_) => boxes.push(held(face)),
            }
        }
        // The cells under those boxes, each asked once for this body.
        asked.fill(false);
        let mut under: Vec<(usize, Vec2)> = Vec::new();
        for [lo, hi] in boxes {
            let corners = (0..8).map(|k| Vec3 {
                x: if k & 1 == 0 { lo.x } else { hi.x },
                y: if k & 2 == 0 { lo.y } else { hi.y },
                z: if k & 4 == 0 { lo.z } else { hi.z },
            });
            let (mut least, mut most) = (Vec2 { x: f64::INFINITY, y: f64::INFINITY }, Vec2 { x: f64::NEG_INFINITY, y: f64::NEG_INFINITY });
            for corner in corners {
                let at = plane.to_local(corner);
                (least, most) = (Vec2 { x: least.x.min(at.x), y: least.y.min(at.y) }, Vec2 { x: most.x.max(at.x), y: most.y.max(at.y) });
            }
            let Some((i0, i1)) = field.columns(least.x, most.x) else { continue };
            let Some((j0, j1)) = field.rows(least.y, most.y) else { continue };
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let Some(done) = asked.get_mut(j * field.nx + i) else { continue };
                    if std::mem::replace(done, true) {
                        continue;
                    }
                    rays += 1;
                    if rays > MAX_RAYS {
                        return Err(format!("the part's curved faces cover more than {MAX_RAYS} cells: simulate with a larger cell"));
                    }
                    under.push((j * field.nx + i, field.centre(i, j)));
                }
            }
        }
        let from = |at: Vec2| plane.to_world(at) + up * (top + 1.0);
        let together = |at: &[Vec2]| fired(body, &at.iter().map(|at| from(*at)).collect::<Vec<_>>(), -up);
        let one = |at: Vec2, by: f64| body.fire_ray(from(Vec2 { x: at.x + by, y: at.y + by }), -up).map(|hit| hit.map(|hit| hit.depth));
        for cells in under.chunks(TOGETHER) {
            let at: Vec<Vec2> = cells.iter().map(|(_, at)| *at).collect();
            for ((cell, _), depth) in cells.iter().zip(depths(&at, together, one).map_err(said)?) {
                if let Some(depth) = depth
                    && let Some(height) = heights.get_mut(*cell)
                {
                    // Without the last bits of the ray's arithmetic.
                    *height = height.max(((top + 1.0 - depth) * 1e9).round() / 1e9);
                }
            }
        }
    }
    Ok(heights)
}

/// The highest point of `bodies` (each with its name, for errors) over each place of `at`, which is
/// in `plane`'s coordinates, with heights along its normal; `None` where there is nothing. `top` is
/// a height nothing of the bodies passes.
pub(super) fn tops_at(bodies: &[(&str, &Body)], plane: &Plane, at: &[Vec2], top: f64) -> Result<Vec<Option<f64>>, String> {
    let up = plane.normal();
    let from = |at: Vec2| plane.to_world(at) + up * (top + 1.0);
    let mut tops: Vec<Option<f64>> = vec![None; at.len()];
    for &(name, body) in bodies {
        if body.is_mesh() {
            return Err(format!("body '{name}' is a mesh and has no exact faces: convert it to a solid first"));
        }
        let together = |at: &[Vec2]| fired(body, &at.iter().map(|at| from(*at)).collect::<Vec<_>>(), -up);
        let one = |at: Vec2, by: f64| body.fire_ray(from(Vec2 { x: at.x + by, y: at.y + by }), -up).map(|hit| hit.map(|hit| hit.depth));
        for (places, tops) in at.chunks(TOGETHER).zip(tops.chunks_mut(TOGETHER)) {
            let met = depths(places, together, one).map_err(|e| format!("body '{name}': {e}"))?;
            for (found, depth) in tops.iter_mut().zip(met) {
                let height = depth.map(|depth| top + 1.0 - depth);
                *found = found.map_or(height, |was| Some(height.map_or(was, |height| was.max(height))));
            }
        }
    }
    Ok(tops)
}

/// How far along `dir` the ray from each of `from` first meets `body`, `None` where it meets
/// nothing: each ray's own answer or error ([`Body::ray_depths`]: the distances alone, not the faces
/// met and their normals, which cost many times the rays).
fn fired(body: &Body, from: &[Vec3], dir: Vec3) -> Vec<solidcraft_kernel::Result<Option<f64>>> {
    body.ray_depths(&from.iter().map(|at| (*at, dir)).collect::<Vec<_>>())
}

/// How far down the body is at each place of `at`, `None` where there is nothing: all asked
/// `together`, which is much faster, each with its own answer. One with an error is asked again
/// [`BESIDE`] its place, by `one`, and the others aren't asked again. Where it has an error there too, so does the answer: an error is never
/// taken for nothing being there. Too few or too many answers would be other places': then each
/// place is asked alone.
fn depths<E>(
    at: &[Vec2],
    together: impl Fn(&[Vec2]) -> Vec<Result<Option<f64>, E>>,
    one: impl Fn(Vec2, f64) -> Result<Option<f64>, E>,
) -> Result<Vec<Option<f64>>, E> {
    let met = together(at);
    if met.len() != at.len() {
        return at.iter().map(|at| one(*at, 0.0).or_else(|_| one(*at, BESIDE))).collect();
    }
    at.iter().zip(met).map(|(at, depth)| depth.or_else(|_| one(*at, BESIDE))).collect()
}

/// Raises the cells of `heights` whose centres lie in the region `outlines` bound (the outer
/// ring and its holes: a point inside an odd number of them) to `height` there, a row at a time.
fn fill(heights: &mut [f64], field: &HeightField, outlines: &[Vec<Vec2>], height: impl Fn(Vec2) -> f64) {
    let (low, high) = outlines.iter().flatten().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.y), hi.max(p.y)));
    // The rows whose centres lie between the lowest and the highest point of the rings.
    let Some((first, last)) = field.rows(low, high) else { return };
    let mut crossings: Vec<f64> = Vec::new();
    for j in first..=last {
        let y = field.centre(0, j).y;
        crossings.clear();
        for outline in outlines {
            for (k, a) in outline.iter().enumerate() {
                let Some(b) = outline.get((k + 1) % outline.len()) else { continue };
                if (a.y > y) != (b.y > y) {
                    crossings.push(a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x));
                }
            }
        }
        crossings.sort_by(f64::total_cmp);
        for &[from, to] in crossings.as_chunks::<2>().0 {
            let Some((i0, i1)) = field.columns(from, to) else { continue };
            for i in i0..=i1 {
                let at = field.centre(i, j);
                if at.x < from || at.x > to {
                    continue;
                }
                if let Some(cell) = heights.get_mut(j * field.nx + i) {
                    *cell = cell.max(height(at));
                }
            }
        }
    }
}

/// The box (in the body's coordinates) that holds all of face `face` of `body`, where that can be
/// told; `None` where it can't.
/// - A sphere or a torus: by its own size.
/// - A flat face, a cylinder and a cone: by its edges ([`hold_edges`]), and a cone by its tip. Each
///   place of it lies on a straight line in it that ends at its edges, or at that tip.
/// - Any other: by the control points of its surface ([`hold_net`]), and as far again as its net
///   can be from it. An offset of a blend can't be told: its record doesn't keep that.
pub(super) fn around(body: &Body, face: usize) -> Option<[Vec3; 2]> {
    let mut held = Held::default();
    match solidcraft_kernel::face_surface(body, face) {
        Some(FaceSurface::Sphere { center, radius }) => held.hold(center, radius),
        Some(FaceSurface::Torus { center, major, minor, .. }) => held.hold(center, major + minor),
        Some(FaceSurface::Plane { .. } | FaceSurface::Cylinder { .. }) => hold_edges(body, face, &mut held)?,
        Some(FaceSurface::Cone { apex, .. }) => {
            hold_edges(body, face, &mut held)?;
            held.hold(apex, 0.0);
        }
        None => {
            let face = body.record().faces.get(face)?;
            let off = match &face.surface {
                Surface::Blend { definition } => match definition.as_ref() {
                    BlendDefinition::Procedural(blend) => blend.bound,
                    BlendDefinition::ExactRound(_) => 0.0,
                    BlendDefinition::Offset(offset) => offset.bound,
                    // Its net's bound is worked out by the kernel when it reads it, not kept.
                    BlendDefinition::BlendOffset(_) => return None,
                },
                _ => 0.0,
            };
            hold_net(face.nurbs.as_ref().unwrap_or(&face.surface), off, &mut held)?;
        }
    }
    held.around()
}

/// Grows `held` to hold the edges of face `face` of `body`. `None` when one gives no box
/// ([`hold_curve`]) or there are none.
fn hold_edges(body: &Body, face: usize, held: &mut Held) -> Option<()> {
    let record = body.record();
    let edges = solidcraft_kernel::face_edge_indices(body, face);
    if edges.is_empty() {
        return None;
    }
    for edge in edges {
        if let Some(circle) = solidcraft_kernel::edge_circle(body, edge) {
            held.hold(circle.center, circle.radius);
            continue;
        }
        let e = record.edges.get(edge)?;
        for vertex in e.vertices {
            held.hold(Vec3::from(record.vertices.get(vertex as usize)?.point), 0.0);
        }
        hold_curve(e.nurbs.as_ref().unwrap_or(&e.curve), 0.0, held)?;
    }
    Some(())
}

/// Grows `held` to hold the whole of a spline surface, each point with `reach` to spare: it lies
/// within its control points, as their weights are positive. `None` for any other surface, for a
/// weight that is not, and for a reach that is no length.
fn hold_net(surface: &Surface, reach: f64, held: &mut Held) -> Option<()> {
    if !(reach >= 0.0) {
        return None;
    }
    match surface {
        Surface::Spline { points, .. } => points.iter().flatten().for_each(|point| held.hold(Vec3::from(*point), reach)),
        Surface::RationalSpline { homogeneous, .. } => {
            for [x, y, z, w] in homogeneous.iter().flatten() {
                if !(*w > 0.0) {
                    return None;
                }
                held.hold(Vec3 { x: x / w, y: y / w, z: z / w }, reach);
            }
        }
        _ => return None,
    }
    Some(())
}

/// A box grown to hold points, each with a reach every way.
struct Held {
    lo: Vec3,
    hi: Vec3,
}

impl Default for Held {
    fn default() -> Held {
        Held {
            lo: Vec3 { x: f64::INFINITY, y: f64::INFINITY, z: f64::INFINITY },
            hi: Vec3 { x: f64::NEG_INFINITY, y: f64::NEG_INFINITY, z: f64::NEG_INFINITY },
        }
    }
}

impl Held {
    fn hold(&mut self, centre: Vec3, reach: f64) {
        self.lo = Vec3 { x: self.lo.x.min(centre.x - reach), y: self.lo.y.min(centre.y - reach), z: self.lo.z.min(centre.z - reach) };
        self.hi = Vec3 { x: self.hi.x.max(centre.x + reach), y: self.hi.y.max(centre.y + reach), z: self.hi.z.max(centre.z + reach) };
    }

    fn around(&self) -> Option<[Vec3; 2]> {
        let finite = |v: Vec3| v.x.is_finite() && v.y.is_finite() && v.z.is_finite();
        (self.lo.x <= self.hi.x && finite(self.lo) && finite(self.hi)).then_some([self.lo, self.hi])
    }
}

/// Grows `held` to hold the whole of `curve`, each point with `reach` to spare: a line edge is
/// held by its ends (the caller's), a circle or an ellipse by its centre and its radius every
/// way, a polyline by its points, a spline by its control points (it lies within them), and the
/// meeting of two surfaces by the curve that leads it and its tolerance. `None` for a spline
/// with a weight that is not positive.
fn hold_curve(curve: &Curve, reach: f64, held: &mut Held) -> Option<()> {
    match curve {
        Curve::Line { .. } => {}
        Curve::Circle { frame, radius } => held.hold(Vec3::from(frame.origin), radius.abs() + reach),
        Curve::Ellipse { frame, radii } => held.hold(Vec3::from(frame.origin), radii.iter().fold(0.0_f64, |most, r| most.max(r.abs())) + reach),
        Curve::Polyline { points } | Curve::Spline { points, .. } => points.iter().for_each(|point| held.hold(Vec3::from(*point), reach)),
        Curve::RationalSpline { homogeneous, .. } => {
            for [x, y, z, w] in homogeneous {
                if !(*w > 0.0) {
                    return None;
                }
                held.hold(Vec3 { x: x / w, y: y / w, z: z / w }, reach);
            }
        }
        Curve::SurfaceIntersection { leader, tolerance, .. } => hold_curve(leader, reach + tolerance.abs(), held)?,
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Session;
    use serde_json::{Value, json};

    fn run(s: &mut Session, id: &str, params: Value) {
        s.execute(id, &params).unwrap_or_else(|e| panic!("{id} {params}: {e}"));
    }

    /// A plate 40 x 30 x 10 and what `more` does to it: its middle is at (20, 15) and its top at 10.
    fn plate(more: &[(&str, Value)]) -> Session {
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
        for (id, params) in more {
            let mut params = params.clone();
            if params.get("operation").is_some() {
                params["targets"] = json!(["Plate"]);
            }
            run(&mut s, id, params);
        }
        s
    }

    fn shapes() -> Vec<(&'static str, Session)> {
        let on = |more: Value| {
            let mut params = json!({"base": [20, 15, 10], "operation": "join"});
            params.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            params
        };
        let edges = json!([[20, 0, 10], [20, 30, 10], [0, 15, 10], [40, 15, 10]]);
        vec![
            ("a cone with a flat top", plate(&[("solid.cone", on(json!({"diameter": 20, "top_diameter": 8, "height": 6})))])),
            ("a cone with a point", plate(&[("solid.cone", on(json!({"diameter": 20, "top_diameter": 0, "height": 6})))])),
            ("a dome", plate(&[("solid.sphere", json!({"diameter": 20, "center": [20, 15, 10], "operation": "join"}))])),
            ("rounded edges and corners", plate(&[("solid.fillet", json!({"radius": 2, "edges": edges}))])),
            ("a round edge on a boss", {
                let boss = on(json!({"diameter": 16, "height": 5}));
                plate(&[("solid.cylinder", boss), ("solid.fillet", json!({"radius": 2, "edges": [[28, 15, 15]]}))])
            }),
            ("a cylinder on its side", {
                let mut lying = json!({"diameter": 12, "height": 20, "base": [10, 15, 10], "operation": "join"});
                lying["axis"] = json!([1, 0, 0]);
                plate(&[("solid.cylinder", lying)])
            }),
            ("a hole with a drill's point", {
                let cone = json!({"diameter": 8, "top_diameter": 0, "height": 3, "base": [20, 15, 5], "axis": [0, 0, -1], "operation": "cut"});
                plate(&[("solid.cylinder", json!({"diameter": 8, "height": 10, "base": [20, 15, 5], "operation": "cut"})), ("solid.cone", cone)])
            }),
        ]
    }

    #[test]
    fn rays_fired_together_meet_the_body_where_one_at_a_time_does() {
        let down = Vec3 { x: 0.0, y: 0.0, z: -1.0 };
        for (what, s) in &shapes() {
            let st = s.world_state().unwrap();
            let body = &st.bodies[0].body;
            // From 2 mm beside the plate to 2 mm past it, in steps of 1 and of a half: through its edges, its corners
            // and its middle, where the tips, seams and rims are. And a little off them.
            let mut at: Vec<Vec3> = Vec::new();
            for (step, off) in [(1.0, 0.0), (0.5, 0.0), (1.0, 1e-7), (1.0, 1e-4), (0.7, 0.13)] {
                let (nx, ny) = ((44.0 / step) as usize, (34.0 / step) as usize);
                at.extend(
                    (0..=nx).flat_map(|i| (0..=ny).map(move |j| Vec3 { x: step * i as f64 - 2.0 + off, y: step * j as f64 - 2.0 + off, z: 30.0 })),
                );
            }
            let together = fired(body, &at, down);
            assert_eq!(together.len(), at.len());
            // And as the heights take them: a ray with an error asked again beside its place.
            let from = |p: Vec2| Vec3 { x: p.x, y: p.y, z: 30.0 };
            let places: Vec<Vec2> = at.iter().map(|at| Vec2 { x: at.x, y: at.y }).collect();
            let found = depths(
                &places,
                |places| fired(body, &places.iter().map(|p| from(*p)).collect::<Vec<_>>(), down),
                |p, by| body.fire_ray(from(Vec2 { x: p.x + by, y: p.y + by }), down).map(|hit| hit.map(|hit| hit.depth)),
            )
            .unwrap_or_else(|e| panic!("{what}: {e}"));
            let (mut hits, mut refused) = (0, 0);
            for ((at, depth), found) in at.iter().zip(&together).zip(&found) {
                match body.fire_ray(*at, down) {
                    // The same solve: the very same depth, also through a seam, where the first face met is none
                    // (`Body::raycast_face`) though the part is there.
                    Ok(hit) => {
                        hits += usize::from(hit.is_some());
                        let alone = hit.map(|hit| hit.depth);
                        assert!(matches!(depth, Ok(depth) if *depth == alone), "{what}, at {} {}: {depth:?} and {alone:?}", at.x, at.y);
                        assert_eq!(*found, alone, "{what}, at {} {}", at.x, at.y);
                    }
                    // One ray alone has an error: at a tip, which has no normal, or where its solve fails. Together, by its
                    // depth alone, a tip is answered, as one beside it is; a failed solve is the same error. The heights
                    // take the depth beside it.
                    Err(_) => {
                        refused += 1;
                        let beside = Vec3 { x: at.x + BESIDE, y: at.y + BESIDE, z: at.z };
                        let near = body.fire_ray(beside, down).unwrap().map(|hit| hit.depth).unwrap();
                        let close = |depth: Option<f64>| depth.is_some_and(|depth| (depth - near).abs() < 2.0 * BESIDE);
                        assert!(depth.as_ref().map_or(true, |depth| close(*depth)), "{what}, at {} {}: {depth:?} and {near}", at.x, at.y);
                        assert!(close(*found), "{what}, at {} {}: {found:?} and {near}", at.x, at.y);
                    }
                }
            }
            assert!(hits > 5000 && refused < 10, "{what}: {hits} and {refused}");
        }
    }

    #[test]
    fn the_heights_are_those_of_one_ray_at_a_time() {
        for (what, s) in &shapes() {
            let st = s.world_state().unwrap();
            let body = &st.bodies[0].body;
            let field = HeightField::flat(Vec2 { x: -2.0, y: -2.0 }, Vec2 { x: 42.0, y: 32.0 }, 0.5, 0.0).unwrap();
            let heights = part_heights(&[("Plate", body)], &Plane::XY, &field, 30.0, -5.0).unwrap_or_else(|e| panic!("{what}: {e}"));
            for j in 0..field.ny {
                for i in 0..field.nx {
                    let at = field.centre(i, j);
                    let fire = |by: f64| body.fire_ray(Vec3 { x: at.x + by, y: at.y + by, z: 31.0 }, Vec3 { x: 0.0, y: 0.0, z: -1.0 });
                    let one = fire(0.0).or_else(|_| fire(BESIDE)).unwrap().map_or(-5.0, |hit| 31.0 - hit.depth);
                    let height = heights[j * field.nx + i];
                    assert!((height - one).abs() < 2e-3, "{what}, at {} {}: {height} and {one}", at.x, at.y);
                }
            }
        }
    }

    /// The plate with a loft on it through three circles, each with its middle and its diameter, in planes square to Z or
    /// to X.
    fn lofted(circles: [([f64; 3], f64); 3], lying: bool) -> Session {
        let mut s = plate(&[]);
        let (x_dir, y_dir) = if lying { ([0, 1, 0], [0, 0, 1]) } else { ([1, 0, 0], [0, 1, 0]) };
        for (name, (origin, diameter)) in ["S0", "S1", "S2"].iter().zip(circles) {
            run(&mut s, "sketch.create", json!({"plane": {"origin": origin, "x_dir": x_dir, "y_dir": y_dir}, "name": name}));
            run(&mut s, "sketch.circle.center", json!({"center": [0, 0], "diameter": diameter}));
            run(&mut s, "sketch.finish", json!({}));
        }
        let sections = json!([{"sketch": "S0"}, {"sketch": "S1"}, {"sketch": "S2"}]);
        run(&mut s, "solid.loft", json!({"sections": sections, "operation": "join", "targets": ["Plate"]}));
        s
    }

    #[test]
    fn the_heights_over_a_face_that_bulges_out_past_its_edges_are_those_of_one_ray_at_a_time() {
        // A loft that stands, whose side's edges are no further than 5 from its middle but for its seam, and its belly
        // 10. One that lies, and cones that do, one with a point.
        let standing = lofted([([20.0, 15.0, 10.0], 10.0), ([20.0, 15.0, 17.0], 20.0), ([20.0, 15.0, 24.0], 10.0)], false);
        let lying = lofted([([8.0, 15.0, 17.0], 8.0), ([20.0, 15.0, 17.0], 16.0), ([32.0, 15.0, 17.0], 8.0)], true);
        let cone = json!({"diameter": 14, "top_diameter": 6, "height": 24, "base": [8, 15, 14], "axis": [1, 0, 0], "operation": "join"});
        let pointed = json!({"diameter": 14, "top_diameter": 0, "height": 24, "base": [8, 15, 14], "axis": [1, 0, 0], "operation": "join"});
        for (what, s) in [
            ("a loft", standing),
            ("a loft that lies", lying),
            ("a cone that lies", plate(&[("solid.cone", cone)])),
            ("a cone with a point that lies", plate(&[("solid.cone", pointed)])),
        ] {
            let st = s.world_state().unwrap();
            let body = &st.bodies[0].body;
            let field = HeightField::flat(Vec2 { x: -2.0, y: -2.0 }, Vec2 { x: 42.0, y: 32.0 }, 0.5, 0.0).unwrap();
            let heights = part_heights(&[("Plate", body)], &Plane::XY, &field, 30.0, -5.0).unwrap_or_else(|e| panic!("{what}: {e}"));
            // All the cells that are wrong, not only the first.
            let (mut wrong, mut over, mut refused) = (Vec::new(), 0, 0);
            for j in 0..field.ny {
                for i in 0..field.nx {
                    let at = field.centre(i, j);
                    let fire = |by: f64| body.fire_ray(Vec3 { x: at.x + by, y: at.y + by, z: 31.0 }, Vec3 { x: 0.0, y: 0.0, z: -1.0 });
                    let Ok(hit) = fire(0.0).or_else(|_| fire(BESIDE)) else {
                        refused += 1;
                        continue;
                    };
                    let one = hit.map_or(-5.0, |hit| 31.0 - hit.depth);
                    over += usize::from(one > 11.0);
                    let height = heights[j * field.nx + i];
                    if !((height - one).abs() < 2e-3) {
                        wrong.push((at.x, at.y, height, one));
                    }
                }
            }
            let most = wrong.iter().map(|(_, _, height, one)| (height - one).abs()).fold(0.0, f64::max);
            assert!(over > 500 && refused < 10, "{what}: {over} cells over it, {refused} refused");
            assert!(
                wrong.is_empty(),
                "{what}: {} cells are wrong, {over} are over it, by up to {most}: {:?}",
                wrong.len(),
                &wrong[..wrong.len().min(6)]
            );
        }
    }

    #[test]
    fn where_rays_fired_together_have_an_error_each_is_fired_alone_and_none_is_taken_for_nothing_there() {
        let at: Vec<Vec2> = (0..5).map(|k| Vec2 { x: k as f64, y: 0.0 }).collect();
        // Alone the second has nothing there, the third an error which it has not beside its middle.
        let one = |at: Vec2, by: f64| match at.x as usize {
            1 => Ok(None),
            2 if by == 0.0 => Err("at its middle"),
            2 => Ok(Some(20.0 + by)),
            k => Ok(Some(k as f64)),
        };
        let alone = Ok(vec![Some(0.0), None, Some(20.0 + BESIDE), Some(3.0), Some(4.0)]);
        // Together each has its own answer, the third its error: that one alone is asked again, beside its middle.
        let together = |at: &[Vec2]| -> Vec<Result<Option<f64>, &str>> { at.iter().map(|at| one(*at, 0.0)).collect() };
        assert_eq!(depths(&at, together, one), alone);
        let only_the_third = |at: Vec2, by: f64| if at.x as usize == 2 && by == BESIDE { one(at, by) } else { Err("asked again") };
        assert_eq!(depths(&at, together, only_the_third), alone);
        // Not too few answers, which would be another place's: each is asked alone.
        assert_eq!(depths(&at, |at| vec![Ok(None); at.len() - 1], one), alone);
        assert_eq!(depths(&at, |at| vec![Ok(Some(7.0)); at.len()], |_, _| Err("not asked")), Ok(vec![Some(7.0); 5]));
        // One that has an error both times is an error.
        assert_eq!(depths(&at, |at| vec![Err("together"); at.len()], |at, _| if at.x > 3.0 { Err("alone") } else { Ok(None) }), Err("alone"));
    }

    #[test]
    fn rays_that_are_not_finite_are_errors_none_are_nothing_and_a_mesh_answers_as_one_ray_does() {
        let s = plate(&[]);
        let st = s.world_state().unwrap();
        let body = &st.bodies[0].body;
        let (at, down) = (Vec3 { x: 5.0, y: 5.0, z: 30.0 }, Vec3 { x: 0.0, y: 0.0, z: -1.0 });
        assert!(fired(body, &[], down).is_empty());
        let met = fired(body, &[at], down);
        assert!(matches!(&met[..], [Ok(Some(depth))] if *depth == 20.0), "{met:?}");
        // Each ray has its own answer: one that isn't finite is an error, and the ray beside it is still answered.
        for bad in [f64::NAN, f64::INFINITY] {
            let met = fired(body, &[at, Vec3 { x: bad, ..at }], down);
            assert!(matches!(&met[..], [Ok(Some(_)), Err(_)]), "{met:?}");
            assert!(matches!(&fired(body, &[at], Vec3 { x: bad, ..down })[..], [Err(_)]));
        }
        assert!(matches!(&fired(body, &[at], Vec3 { x: 0.0, y: 0.0, z: 0.0 })[..], [Err(_)]));
        let corner = |x: f64, y: f64, z: f64| Vec3 { x, y, z };
        let corners = [corner(0.0, 0.0, 0.0), corner(20.0, 0.0, 0.0), corner(0.0, 20.0, 0.0), corner(0.0, 0.0, 20.0)];
        let mesh = solidcraft_kernel::mesh_body(&corners, &[[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]]).unwrap();
        // Heights refuse a mesh before any ray is fired; fired at, it answers as one ray does.
        let alone = mesh.fire_ray(at, down).unwrap().map(|hit| hit.depth);
        assert!(alone.is_some());
        let met = fired(&mesh, &[at], down);
        assert!(matches!(&met[..], [Ok(depth)] if *depth == alone), "{met:?}");
    }
}
