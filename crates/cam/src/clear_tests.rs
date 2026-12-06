use super::*;
use crate::{Coolant, CuttingData, Holder, HolderSegment, Overrides, ToolGeometry, ToolKind};

fn v(x: f64, y: f64) -> Vec2 {
    Vec2 { x, y }
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop2 {
    let c = [v(x0, y0), v(x1, y0), v(x1, y1), v(x0, y1)];
    Loop2 { segs: (0..4).map(|i| Seg2::Line { a: c[i], b: c[(i + 1) % 4] }).collect() }
}

#[test]
fn the_place_with_the_least_room_is_found_wherever_on_the_path_it_is() {
    // A block 10 square, and a path past its corner (10, 10) at 45 degrees: the nearest it gets is 2, in the middle
    // of one long piece.
    let part = [PartAt::new(5.0, vec![vec![rect(0.0, 0.0, 10.0, 10.0)]])];
    let half = 2.0 / 2.0_f64.sqrt();
    let path = [(v(10.0 + half - 37.0, 10.0 + half + 37.0), v(10.0 + half + 41.3, 10.0 + half - 41.3))];
    assert_eq!(too_near(&path, &part, |_| 1.999, 0.0005).unwrap(), None);
    let found = too_near(&path, &part, |_| 2.001, 0.0).unwrap().unwrap();
    assert!((found.room - 2.0).abs() < 1.1e-3 && apart(found.at, v(10.0 + half, 10.0 + half)) < 0.07, "{found:?}");
    // What is allowed for is asked for as well; below 0 it lets that much go.
    assert!(too_near(&path, &part, |_| 1.9, 0.11).unwrap().is_some());
    assert_eq!(too_near(&path, &part, |_| 2.01, -0.02).unwrap(), None);
    assert!(too_near(&path, &part, |_| 2.1, -0.02).unwrap().is_some());
    // A path 1000 times as long is looked at in places almost 6 mm apart, and is not let past.
    let far = 40_000.0;
    let long = [(v(10.0 + half - far, 10.0 + half + far), v(10.0 + half + far, 10.0 + half - far))];
    assert!(too_near(&long, &part, |_| 2.001, 0.001).unwrap().is_some());
}

#[test]
fn inside_the_part_there_is_no_room_and_in_a_hole_there_is_as_much_as_to_its_wall() {
    let part = [PartAt::new(5.0, vec![vec![rect(0.0, 0.0, 100.0, 100.0), rect(40.0, 40.0, 60.0, 60.0)]])];
    // Far from all its edges, and a piece that goes nowhere.
    for path in [vec![(v(20.0, 20.0), v(22.0, 20.0))], vec![(v(20.0, 20.0), v(20.0, 20.0))]] {
        let found = too_near(&path, &part, |_| 3.0, 0.0).unwrap().unwrap();
        assert_eq!((found.room, found.needs, found.missing()), (0.0, 3.0, 3.0));
    }
    let hole = [(v(50.0, 45.0), v(50.0, 55.0))];
    assert_eq!(too_near(&hole, &part, |_| 4.9, 0.0).unwrap(), None);
    assert!((too_near(&hole, &part, |_| 5.5, 0.0).unwrap().unwrap().room - 5.0).abs() < 0.06);
    // Where nothing of the tool is it needs no room, even inside the part.
    assert_eq!(too_near(&[(v(20.0, 20.0), v(22.0, 20.0))], &part, |_| 0.0, 0.1).unwrap(), None);
    // Out of the hole through its wall, and nothing at all.
    assert!(too_near(&[(v(50.0, 50.0), v(50.0, 70.0))], &part, |_| 0.5, 0.0).unwrap().is_some());
    assert_eq!(too_near(&[], &part, |_| 5.0, 0.0).unwrap(), None);
    assert_eq!(too_near(&hole, &[], |_| 5.0, 0.0).unwrap(), None);
}

#[test]
fn what_is_inside_the_part_is_found_as_by_drawing_its_outlines_each_time() {
    // A round plate of radius 50 with a round hole of 20 in it that is not in its middle, a square beside it, and a square
    // island in the hole.
    let round = |x: f64, y: f64, radius: f64| Loop2 { segs: vec![Seg2::Arc { center: v(x, y), radius, start: 0.0, sweep: std::f64::consts::TAU }] };
    let pieces = vec![vec![round(0.0, 0.0, 50.0), round(10.0, 5.0, 20.0)], vec![rect(60.0, -10.0, 80.0, 10.0)], vec![rect(8.0, 3.0, 12.0, 7.0)]];
    let part = PartAt::new(5.0, pieces.clone());
    let by_hand = |p: Vec2| pieces.iter().any(|rings| rings[0].contains(p) && !rings[1..].iter().any(|hole| hole.contains(p)));
    let mut places: Vec<Vec2> = (0..90).flat_map(|i| (0..70).map(move |j| v(-56.3 + 1.6 * i as f64, -54.7 + 1.6 * j as f64))).collect();
    // On and beside the sides, the corners and the middles of all their boxes.
    for ring in pieces.iter().flatten() {
        let bounds: Aabb2 = ring.polyline(1e-3).iter().copied().collect();
        for x in [bounds.min.x, bounds.center().x, bounds.max.x] {
            for y in [bounds.min.y, bounds.center().y, bounds.max.y] {
                let off = [-1e-3, -1e-6, -1e-9, -f64::EPSILON, 0.0, f64::EPSILON, 1e-9, 1e-6, 1e-3];
                places.extend(off.iter().flat_map(|dx| off.iter().map(move |dy| v(x + dx, y + dy))));
            }
        }
    }
    places.extend([v(f64::NAN, 0.0), v(0.0, f64::NAN), v(f64::INFINITY, 0.0), v(0.0, f64::NEG_INFINITY)]);
    for p in &places {
        assert_eq!(part.inside(*p), by_hand(*p), "{p:?}");
    }
    let inside = places.iter().filter(|p| part.inside(**p)).count();
    assert!(inside > 1000 && places.len() - inside > 1000, "{inside} of {}", places.len());
    // In the plate, its hole, the island in that, the square, and beside them all.
    let found = [v(-30.0, 0.0), v(20.0, 5.0), v(10.0, 5.0), v(70.0, 0.0), v(55.0, 0.0)].map(|p| part.inside(p));
    assert_eq!(found, [true, false, true, true, false]);
}

#[test]
fn a_way_that_is_not_known_is_anywhere_in_the_box_between_its_ends() {
    // From (0, 0) to (40, 30), and back the other way and along the other diagonal: the same box.
    let block = |x: f64, y: f64| [PartAt::new(5.0, vec![vec![rect(x, y, x + 4.0, y + 4.0)]])];
    for (a, b) in [(v(0.0, 0.0), v(40.0, 30.0)), (v(40.0, 30.0), v(0.0, 0.0)), (v(0.0, 30.0), v(40.0, 0.0))] {
        let found = |part: &[PartAt], needs: f64| too_near_between(a, b, part, |_| needs, 0.0).unwrap();
        // Wholly inside it and 13 from its nearest side, beside it by 3, and at a corner by 5.
        let inside = found(&block(18.0, 13.0), 2.0).unwrap();
        assert!(inside.room == 0.0 && inside.needs == 2.0 && inside.at.x >= 18.0 && inside.at.x <= 22.0, "{inside:?}");
        assert!(found(&block(43.0, 10.0), 3.1).is_some() && found(&block(43.0, 10.0), 2.9).is_none());
        assert!(found(&block(43.0, 34.0), 5.1).is_some() && found(&block(43.0, 34.0), 4.9).is_none());
        // In the part all over, in a hole through it with room all round, and where nothing of the tool is.
        assert_eq!(found(&[PartAt::new(5.0, vec![vec![rect(-99.0, -99.0, 99.0, 99.0)]])], 2.0).unwrap().room, 0.0);
        let hole = [PartAt::new(5.0, vec![vec![rect(-99.0, -99.0, 99.0, 99.0), rect(-9.0, -9.0, 49.0, 39.0)]])];
        assert!(found(&hole, 8.9).is_none() && found(&hole, 9.1).is_some());
        assert!(found(&block(18.0, 13.0), 0.0).is_none());
    }
}

#[test]
fn of_several_heights_the_one_that_misses_the_most_is_named_and_what_is_not_finite_is_no_room() {
    // 3 away where 4 is needed, and 8 away where 10 is.
    let part = [PartAt::new(1.0, vec![vec![rect(0.0, 0.0, 10.0, 10.0)]]), PartAt::new(2.0, vec![vec![rect(0.0, 0.0, 5.0, 10.0)]])];
    let path = [(v(13.0, 0.0), v(13.0, 10.0))];
    let needs = |at: &PartAt| if at.up_to < 1.5 { 4.0 } else { 10.0 };
    for part in [part.to_vec(), part.iter().rev().cloned().collect()] {
        let found = too_near(&path, &part, needs, 0.0).unwrap().unwrap();
        assert!((found.room - 8.0).abs() < 1e-9 && found.needs == 10.0, "{found:?}");
    }
    for bad in [f64::NAN, f64::INFINITY] {
        assert!(too_near(&[(v(bad, 0.0), v(13.0, 10.0))], &part, needs, 0.0).is_err());
        assert!(too_near(&path, &part, |_| bad, 0.0).is_err());
    }
}

#[test]
fn a_tool_is_as_wide_as_the_widest_of_its_cutter_shank_and_holder_up_to_there() {
    // 90 degrees and 20 across: as wide as it is high up to 10. Its flutes end at 15, its shank is 26 across, and its
    // holder begins at 40, 40 across and then 60 at 50.
    let mut tool = Tool {
        id: None,
        number: 7,
        name: "20 mm 90 degree chamfer mill".into(),
        kind: ToolKind::ChamferMill,
        geometry: ToolGeometry {
            diameter: 20.0,
            corner_radius: 0.0,
            flute_length: 15.0,
            shoulder_length: 0.0,
            overall_length: 100.0,
            shank_diameter: 26.0,
            tip_angle: std::f64::consts::FRAC_PI_2,
            tip_diameter: 0.0,
            thread_pitch: 0.0,
        },
        flutes: 4,
        holder: Holder { stick_out: 40.0, segments: vec![HolderSegment { length: 10.0, lower_diameter: 40.0, upper_diameter: 60.0 }] },
        length_offset: 7,
        diameter_offset: 7,
        coolant: Coolant::Flood,
        cutting_data: vec![CuttingData { material: "aluminium".into(), surface_speed: 100.0, chip_load: 0.05, plunge_factor: 0.5, ramp_factor: 0.5 }],
        overrides: Overrides::default(),
        turning: None,
    };
    for (up, wide) in [
        (-1.0, 0.0),
        (0.0, 0.0),
        (4.0, 4.0),
        (10.0, 10.0),
        (14.9, 10.0),
        (15.0, 13.0),
        (39.9, 13.0),
        (40.0, 20.0),
        (45.0, 25.0),
        (50.0, 30.0),
        (500.0, 30.0),
    ] {
        assert!((tool.widest(up) - wide).abs() < 1e-9, "{up}: {} and not {wide}", tool.widest(up));
    }
    for turn in [0.0, 10.0, 15.0, 40.0, 50.0] {
        assert!(tool.turns().iter().any(|at| (at - turn).abs() < 1e-9), "{turn}: {:?}", tool.turns());
    }
    // What is wider than the cutter: nothing up to 15, the shank from there, the holder from 40.
    for (up, wide) in [(14.9, 0.0), (15.0, 13.0), (39.9, 13.0), (40.0, 20.0), (45.0, 25.0), (500.0, 30.0)] {
        assert!((tool.body(up) - wide).abs() < 1e-9, "{up}: {} and not {wide}", tool.body(up));
    }
    assert_eq!(tool.body_from(), Some(15.0));
    // A shank as wide as the cutter is not, and with no holder neither is anything.
    tool.geometry.shank_diameter = 20.0;
    assert_eq!((tool.body(39.9), tool.body(40.0), tool.body_from()), (0.0, 20.0, Some(40.0)));
    let held = std::mem::take(&mut tool.holder.segments);
    assert_eq!((tool.body(500.0), tool.body_from()), (0.0, None));
    tool.holder.segments = held;
    // A shank narrower than the cutter takes nothing from it.
    tool.geometry.shank_diameter = 6.0;
    assert_eq!(tool.widest(30.0), 10.0);
}
