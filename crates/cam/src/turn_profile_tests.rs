use super::*;

fn v(x: f64, y: f64) -> Vec2 {
    Vec2 { x, y }
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

/// A closed ring through `points` in order.
fn ring(points: &[(f64, f64)]) -> Loop2 {
    let p: Vec<Vec2> = points.iter().map(|&(x, y)| v(x, y)).collect();
    Loop2 { segs: (0..p.len()).map(|k| Seg2::Line { a: p[k], b: p[(k + 1) % p.len()] }).collect() }
}

/// Decision 0079's shaft, as its section through the axis has it: Ø 25 for 20 mm at the front (Z 0 to -20), Ø 40 for 30
/// behind (to Z -50); both sides of the axis.
fn stepped() -> Loop2 {
    ring(&[(0.0, -12.5), (0.0, 12.5), (-20.0, 12.5), (-20.0, 20.0), (-50.0, 20.0), (-50.0, -20.0), (-20.0, -20.0), (-20.0, -12.5)])
}

#[test]
fn a_shafts_profile_is_its_outside_from_the_front_corner_to_the_back() {
    let p = turned_profile(&[stepped()]).unwrap();
    assert_eq!((p.front, p.back), (0.0, -50.0));
    // The small diameter, the shoulder, the big diameter: the faces at either end are not turned.
    let ends: Vec<(Vec2, Vec2)> = p.outside.iter().map(|s| (s.start(), s.end())).collect();
    assert_eq!(ends, vec![(v(0.0, 12.5), v(-20.0, 12.5)), (v(-20.0, 12.5), v(-20.0, 20.0)), (v(-20.0, 20.0), v(-50.0, 20.0))]);
    // The obstacle is closed, counter-clockwise, and carries Ø 40 on past the back.
    assert!(p.region.outer.is_ccw() && p.region.outer.is_closed(1e-9));
    assert!(p.region.outer.contains(v(-55.0, 19.0)) && !p.region.outer.contains(v(-55.0, 21.0)));
    // The same ring the other way round gives the same.
    assert_eq!(turned_profile(&[stepped().reversed()]).unwrap().outside, p.outside);
}

#[test]
fn a_roughing_pass_stops_at_the_shoulder_less_what_is_left_and_runs_along_its_last_level() {
    // A 0.8 mm nose, 0.2 left on the diameters and 0.1 on the faces: a pass at X 19 stops 0.1 before the shoulder at Z -20;
    // one at X 12.7, the small diameter and what is left, runs along it to the same place (touching is not stopping); one
    // above the big diameter and its 0.2 meets nothing; one at X 10 meets the front face at Z 0.1.
    let p = turned_profile(&[stepped()]).unwrap();
    let b = tip_boundary(&p, 0.8, 0.2, 0.1).unwrap();
    for (x, want) in [(19.0, Some(-19.9)), (12.7, Some(-19.9)), (20.3, None), (10.0, Some(0.1))] {
        let got = pass_end(&b, x, 2.0);
        match (got, want) {
            (Some(g), Some(w)) => assert!(close(g, w, 1e-3), "X {x}: {g} not {w}"),
            (g, w) => assert_eq!(g, w, "X {x}"),
        }
    }
}

#[test]
fn a_rounded_and_chamfered_profile_keeps_its_arcs_and_a_crooked_one_is_refused() {
    // A Ø 20 pin, its front edge chamfered 1 × 45° and its back corner a quarter round of 2 into a Ø 30 collar.
    let mut segs = vec![
        Seg2::Line { a: v(0.0, -9.0), b: v(0.0, 9.0) },
        Seg2::Line { a: v(0.0, 9.0), b: v(-1.0, 10.0) },
        Seg2::Line { a: v(-1.0, 10.0), b: v(-18.0, 10.0) },
        Seg2::Arc { center: v(-18.0, 12.0), radius: 2.0, start: -PI / 2.0, sweep: -PI / 2.0 },
        Seg2::Line { a: v(-20.0, 12.0), b: v(-20.0, 15.0) },
        Seg2::Line { a: v(-20.0, 15.0), b: v(-30.0, 15.0) },
        Seg2::Line { a: v(-30.0, 15.0), b: v(-30.0, -15.0) },
    ];
    // The mirror below the axis, back to the start.
    segs.push(Seg2::Line { a: v(-30.0, -15.0), b: v(-20.0, -15.0) });
    segs.push(Seg2::Line { a: v(-20.0, -15.0), b: v(-20.0, -12.0) });
    segs.push(Seg2::Arc { center: v(-18.0, -12.0), radius: 2.0, start: PI, sweep: -PI / 2.0 });
    segs.push(Seg2::Line { a: v(-18.0, -10.0), b: v(-1.0, -10.0) });
    segs.push(Seg2::Line { a: v(-1.0, -10.0), b: v(0.0, -9.0) });
    let p = turned_profile(&[Loop2 { segs }]).unwrap();
    assert_eq!(p.outside.len(), 5, "{:?}", p.outside);
    assert!(matches!(p.outside[2], Seg2::Arc { radius, .. } if radius == 2.0));
    // Bored through: two rings, neither across the axis: since decision 0083 a profile with its inside, a tube Ø 10 inside.
    let tube = [ring(&[(0.0, 5.0), (0.0, 10.0), (-20.0, 10.0), (-20.0, 5.0)]), ring(&[(0.0, -10.0), (0.0, -5.0), (-20.0, -5.0), (-20.0, -10.0)])];
    let p = turned_profile(&tube).unwrap();
    assert!(p.through && p.inside_at(-10.0) == Some(5.0), "{p:?}");
    // Nothing above the axis on either side is refused.
    assert!(turned_profile(&[ring(&[(0.0, -10.0), (0.0, -5.0), (-20.0, -5.0), (-20.0, -10.0)])]).is_err());
    // Nothing, or two parts across the axis.
    assert!(turned_profile(&[]).is_err());
    assert!(turned_profile(&[stepped(), stepped()]).is_err());
    // Hostile numbers for the boundary.
    let p = turned_profile(&[stepped()]).unwrap();
    for bad in [f64::NAN, -1.0, f64::INFINITY] {
        assert!(tip_boundary(&p, bad, 0.2, 0.1).is_err() && tip_boundary(&p, 0.8, bad, 0.1).is_err());
    }
}

#[test]
fn the_tip_follows_the_profile_a_nose_radius_off_it_to_where_it_stops() {
    // The shaft finished (nothing left) with a 0.8 nose: the tip from the front face's corner (Z 0, X 12.5 - 0.8, where the
    // nose touches the face and the diameter at once) round the corner, along X 12.5 to the shoulder, up its face at Z -20 to
    // X 20, round, along X 20 until the nose's centre is at the stop, Z -45 (the imaginary tip at -45.8): the part is to size
    // as far as the stop. Every point of it is a nose radius's centre-offset from the part.
    let p = turned_profile(&[stepped()]).unwrap();
    let path = tip_path(&p, 0.8, 0.0, 0.0, -45.0).unwrap();
    let (first, last) = (path[0].start(), path.last().unwrap().end());
    assert!(close(first.x, 0.0, 1e-6) && close(first.y, 11.7, 1e-6), "{first:?}");
    assert!(close(last.x, -45.8, 1e-6) && close(last.y, 20.0, 1e-6), "{last:?}");
    // On the small diameter the tip is at X 12.5 (its X is the diameter's), on the shoulder at Z -20.
    let at = |x: f64| path.iter().any(|s| close(s.start().y, x, 1e-6) && close(s.end().y, x, 1e-6) && (s.start().x - s.end().x).abs() > 1.0);
    assert!(at(12.5) && at(20.0), "{path:?}");
    assert!(path.iter().any(|s| close(s.start().x, -20.0, 1e-6) && close(s.end().x, -20.0, 1e-6)), "{path:?}");
    // What is left moves it out: 0.2 on the diameter, 0.1 on the shoulder.
    let rough = tip_path(&p, 0.8, 0.2, 0.1, -45.0).unwrap();
    assert!(rough.iter().any(|s| close(s.start().y, 12.7, 1e-6) && close(s.end().y, 12.7, 1e-6)), "{rough:?}");
    assert!(rough.iter().any(|s| close(s.start().x, -19.9, 1e-6) && close(s.end().x, -19.9, 1e-6)), "{rough:?}");
    // A stop past the back carries the last diameter on; one before the front gives nothing.
    assert!(tip_path(&p, 0.8, 0.0, 0.0, 5.0).is_err());
}

#[test]
fn a_shaft_in_pieces_that_touch_face_to_face_is_one_profile() {
    // The stepped shaft as two bodies meeting at Z -20 (the Ø 25 front and the Ø 40 back), the back one turned the other way:
    // their shared edge (the Ø 25 across the shoulder's face) is inside the part, so the profile is the shaft's own. Pieces
    // that do not touch stay refused.
    let front = ring(&[(0.0, -12.5), (0.0, 12.5), (-20.0, 12.5), (-20.0, -12.5)]);
    let back = ring(&[(-20.0, -20.0), (-50.0, -20.0), (-50.0, 20.0), (-20.0, 20.0)]);
    let whole = turned_profile(&[stepped()]).unwrap();
    let pieces = turned_profile(&[front.clone(), back]).unwrap();
    assert_eq!((pieces.front, pieces.back), (0.0, -50.0));
    for z in [-1.0, -19.9, -20.1, -49.0] {
        assert_eq!(pieces.radius_at(z), whole.radius_at(z), "Z {z}");
    }
    let apart = ring(&[(-21.0, -20.0), (-50.0, -20.0), (-50.0, 20.0), (-21.0, 20.0)]);
    assert!(turned_profile(&[front, apart]).is_err());
}

#[test]
fn a_hole_on_the_axis_is_the_profiles_inside_blind_or_through() {
    // Decision 0083: the Ø 25 / Ø 40 shaft with a Ø 10 hole 20 deep from the front: its inside from the front face's inner
    // corner (Z 0, X 5) along the wall to Z -20, then down its flat bottom to the axis; the outside as before.
    let blind = ring(&[
        (0.0, -12.5),
        (0.0, -5.0),
        (-20.0, -5.0),
        (-20.0, 5.0),
        (0.0, 5.0),
        (0.0, 12.5),
        (-20.0, 12.5),
        (-20.0, 20.0),
        (-50.0, 20.0),
        (-50.0, -20.0),
        (-20.0, -20.0),
        (-20.0, -12.5),
    ]);
    let p = turned_profile(&[blind]).unwrap();
    let whole = turned_profile(&[stepped()]).unwrap();
    assert_eq!((p.front, p.back, p.through), (0.0, -50.0, false));
    assert_eq!(p.outside, whole.outside);
    let ends: Vec<(Vec2, Vec2)> = p.inside.iter().map(|s| (s.start(), s.end())).collect();
    assert_eq!(ends, vec![(v(0.0, 5.0), v(-20.0, 5.0)), (v(-20.0, 5.0), v(-20.0, 0.0))]);
    assert_eq!((p.inside_at(-10.0), p.inside_at(-30.0), p.hole_end()), (Some(5.0), None, Some(-20.0)));
    let hole = p.hole_on_axis().unwrap();
    assert!(hole.flat_bottom && !hole.through && hole.radius == 5.0 && hole.end == -20.0 && hole.front == 0.0, "{hole:?}");
    // An outside tool's obstacle is still the part as if solid to the axis.
    assert!(p.region.outer.contains(v(-10.0, 2.0)) && p.region.outer.contains(v(-30.0, 19.0)));
    // Bored through: one ring each side of the axis; the inside runs from the front to the back face's inner corner.
    let upper = ring(&[(0.0, 5.0), (0.0, 12.5), (-20.0, 12.5), (-20.0, 20.0), (-50.0, 20.0), (-50.0, 5.0)]);
    let lower = ring(&[(0.0, -5.0), (-50.0, -5.0), (-50.0, -20.0), (-20.0, -20.0), (-20.0, -12.5), (0.0, -12.5)]);
    let p = turned_profile(&[upper, lower]).unwrap();
    assert_eq!((p.front, p.back, p.through), (0.0, -50.0, true));
    assert_eq!(p.outside, whole.outside);
    let ends: Vec<(Vec2, Vec2)> = p.inside.iter().map(|s| (s.start(), s.end())).collect();
    assert_eq!(ends, vec![(v(0.0, 5.0), v(-50.0, 5.0))]);
    assert_eq!((p.inside_at(-49.0), p.hole_end()), (Some(5.0), Some(-50.0)));
    assert!(p.hole_on_axis().is_some_and(|h| h.through && !h.flat_bottom && h.end == -50.0));
    assert!(whole.hole_on_axis().is_none());
    assert_eq!((whole.inside_at(-10.0), whole.hole_end()), (None, None), "solid to the axis");
}
