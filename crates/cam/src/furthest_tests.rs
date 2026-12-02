use solidcraft_geom::Loop2Geom;
use solidcraft_kernel_api::Loop2;

use super::*;

fn q(x: f64, y: f64) -> Vec2 {
    Vec2 { x, y }
}

/// The square from -`half` to `half` both ways, counter-clockwise.
fn square(half: f64) -> Loop2 {
    let c = [q(-half, -half), q(half, -half), q(half, half), q(-half, half)];
    Loop2 { segs: (0..4).map(|i| Seg2::Line { a: c[i], b: c[(i + 1) % 4] }).collect() }
}

/// The answer for the area `outer` with these loops cut.
fn answer(outer: Loop2, cuts: &[Loop2]) -> f64 {
    let region = Region2 { outer, holes: Vec::new() };
    let segs: Vec<&Seg2> = cuts.iter().flat_map(|l| &l.segs).collect();
    furthest_in(&[region], &segs)
}

#[test]
fn the_furthest_place_is_at_a_corner_between_rings_or_in_the_middle() {
    // Squares 4 apart down to one of 2 across, whose middle is 1 from it: between two corners a place is 4 / (1 + cos 45
    // degrees) from both, 2.343, and more than the 2 it is between sides.
    let corner = 4.0 / (1.0 + 0.5_f64.sqrt());
    let rings: Vec<Loop2> = [9.0, 5.0, 1.0].map(square).to_vec();
    let far = answer(square(9.0), &rings);
    assert!(far >= corner && far <= corner + 0.02, "{far} {corner}");
    // With the last ring 6 across its middle is 3 from it, the furthest of all.
    let rings: Vec<Loop2> = [11.0, 7.0, 3.0].map(square).to_vec();
    let far = answer(square(11.0), &rings);
    assert!((3.0..=3.02).contains(&far), "{far}");
    // One pass down the middle of a strip 2 wide and 40 long: its corners are the furthest, 1 from it.
    let strip = [q(0.0, -1.0), q(40.0, -1.0), q(40.0, 1.0), q(0.0, 1.0)];
    let strip = Loop2 { segs: (0..4).map(|i| Seg2::Line { a: strip[i], b: strip[(i + 1) % 4] }).collect() };
    let far = answer(strip, &[Loop2 { segs: vec![Seg2::Line { a: q(0.0, 0.0), b: q(40.0, 0.0) }] }]);
    assert!((1.0..=1.02).contains(&far), "{far}");
    // Circles 4 apart, with the middle 1 from the last: the same all the way round between two, 2.
    let circle = |radius: f64| Loop2::circle(q(3.0, -2.0), radius);
    let far = answer(circle(9.0), &[9.0, 5.0, 1.0].map(circle));
    assert!((2.0..=2.2).contains(&far), "however many squares that takes: {far}");
}

#[test]
fn the_answer_is_never_less_than_at_any_place_of_the_area() {
    // Triangles and holes of many shapes, with a few cuts anywhere in them: no place asked on a grid is further than the answer.
    let mut seed = 7_u64;
    let mut next = |from: f64, to: f64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        from + (to - from) * ((seed >> 33) as f64 / (1_u64 << 31) as f64)
    };
    for case in 0..60 {
        let c = [q(next(-30.0, -10.0), next(-30.0, -10.0)), q(next(10.0, 40.0), next(-30.0, 0.0)), q(next(-10.0, 10.0), next(10.0, 40.0))];
        let outer = Loop2 { segs: (0..3).map(|i| Seg2::Line { a: c[i], b: c[(i + 1) % 3] }).collect() };
        let region = Region2 { outer, holes: vec![Loop2::circle(q(0.0, -3.0), next(0.5, 3.0)).reversed()] };
        let cuts: Vec<Seg2> =
            (0..3).map(|_| Seg2::Line { a: q(next(-20.0, 20.0), next(-20.0, 20.0)), b: q(next(-20.0, 20.0), next(-20.0, 20.0)) }).collect();
        let far = furthest_in(std::slice::from_ref(&region), &cuts.iter().collect::<Vec<_>>());
        let mut most = 0.0_f64;
        for i in 0..140 {
            for j in 0..140 {
                let p = q(-30.0 + 0.5 * f64::from(i), -30.0 + 0.5 * f64::from(j));
                if region.contains(p) {
                    most = most.max(from_segs(cuts.iter(), p));
                }
            }
        }
        // The grid's nearest place to the furthest one is at most half its diagonal from it, when that is in the area too.
        assert!(far >= most && far <= most + 1.5, "case {case}: {far} {most}");
    }
}

#[test]
fn no_area_no_cuts_and_numbers_that_are_none_never_panic() {
    assert_eq!(answer(square(5.0), &[]), 0.0);
    assert_eq!(furthest_in(&[], &[&Seg2::Line { a: q(0.0, 0.0), b: q(1.0, 0.0) }]), 0.0);
    for v in [f64::NAN, f64::INFINITY, -1e300, 1e300, 0.0] {
        let _ = answer(square(v), &[square(1.0)]);
        let _ = answer(square(5.0), &[square(v)]);
    }
}
