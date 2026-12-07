use super::*;
use crate::manufacture::{BoxAnchor, BoxSide, SafeHeights, Setup, SetupKind, Stock, Wcs, WcsOrientation, WcsOrigin};
use crate::placement::Bounds;
use crate::tool::{CuttingData, Holder, Overrides, ToolGeometry};
use crate::turning_tool::{TurningHolder, TurningTool};

fn p(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

/// T9: a 60° thread insert for 0.5 to 3 mm pitches, point radius 0.1, outside, right hand; 120 m/min.
fn insert60() -> Tool {
    Tool {
        id: None,
        number: 9,
        name: "Thread 60° ext".into(),
        kind: ToolKind::Turning,
        geometry: ToolGeometry {
            diameter: 0.0,
            corner_radius: 0.0,
            flute_length: 0.0,
            shoulder_length: 0.0,
            overall_length: 0.0,
            shank_diameter: 0.0,
            tip_angle: 0.0,
            tip_diameter: 0.0,
            thread_pitch: 0.0,
        },
        flutes: 1,
        holder: Holder { stick_out: 0.0, segments: vec![] },
        length_offset: 9,
        diameter_offset: 9,
        coolant: Coolant::Flood,
        cutting_data: vec![CuttingData { material: "any".into(), surface_speed: 120.0, chip_load: 0.1, plunge_factor: 1.0, ramp_factor: 1.0 }],
        overrides: Overrides::default(),
        turning: Some(TurningTool {
            kind: TurningKind::Thread,
            side: TurningSide::Outside,
            hand: Hand::Right,
            insert: None,
            blade: None,
            thread: Some(ThreadProfile { angle: 60.0, nose_radius: 0.1, min_pitch: 0.5, max_pitch: 3.0 }),
            holder: TurningHolder { cutting_edge_angle: 90.0, shank_width: 20.0, shank_height: 20.0, length: 125.0, overhang: 5.0 },
        }),
    }
}

/// A shaft Ø 40 × 50 along Z on the ST-10 (6000 rev/min), in a bar 1 mm over on the radius: the bar is Ø 42.
fn placed() -> Placement {
    let setup = Setup {
        id: "setup-1".into(),
        name: "Op 1".into(),
        kind: SetupKind::Turning,
        machine: Some("haas_st10".into()),
        material: None,
        wcs: Wcs {
            origin: WcsOrigin::ModelBox { anchor: BoxAnchor { x: BoxSide::Center, y: BoxSide::Center, z: BoxSide::Max } },
            orientation: WcsOrientation::Model,
        },
        work_offset: 1,
        stock: Stock::RelativeCylinder { radial: 1.0, z_min: 10.0, z_max: 1.0 },
        model_bodies: vec![],
        fixture_bodies: vec![],
        safe_heights: SafeHeights { clearance: 25.0, retract: 5.0 },
        operations: vec![],
    };
    setup.place(Bounds { min: p(-20.0, -20.0, 0.0), max: p(20.0, 20.0, 50.0) }).unwrap()
}

/// M10×1.5 by the rule, from the front face (Z 0) 15 mm back.
fn m10() -> ThreadToCut {
    ThreadToCut {
        major: 10.0,
        minor: ThreadToCut::minor_by_rule(10.0, 1.5, 60.0),
        pitch: 1.5,
        starts: 1,
        left_hand: false,
        angle: 60.0,
        z_start: 0.0,
        z_end: -15.0,
    }
}

/// Each pass: the Z its threading move starts at, its X, and its threading moves (from, to).
fn passes(path: &Toolpath) -> Vec<(f64, f64, Vec<(Vec3, Vec3)>)> {
    let mut out: Vec<(f64, f64, Vec<(Vec3, Vec3)>)> = Vec::new();
    let mut threading = false;
    for (from, m) in path.walk() {
        if let Move::Thread { to, .. } = *m {
            if !threading {
                out.push((from.z, from.x, Vec::new()));
            }
            if let Some(last) = out.last_mut() {
                last.2.push((from, to));
            }
            threading = true;
        } else {
            threading = false;
        }
    }
    out
}

#[test]
fn m10_is_cut_in_eight_passes_of_the_same_chip_area_to_its_minor_diameter() {
    // Decision 0082's example: the depth 0.61343 × 1.5 = 0.920, the minor diameter 8.160; 8 passes for a 1.5 mm pitch, the
    // depth after each 0.920·√(n/8): 0.325, 0.460, 0.563, 0.650, 0.727, 0.797, 0.860, 0.920 (the last takes 0.060).
    let t = m10();
    assert!(close(t.minor, 8.160, 1e-3) && close(t.depth(), 0.920, 1e-3), "{t:?}");
    assert_eq!(passes_for(1.5), 8);
    let done = TurnThreadOp::default().toolpath(None, &insert60(), &placed(), &t).unwrap();
    let want = [0.325, 0.460, 0.563, 0.650, 0.727, 0.797, 0.860, 0.920];
    assert_eq!(done.depths.len(), 8);
    for (got, want) in done.depths.iter().zip(want) {
        assert!(close(*got, want, 1e-3), "{:?}", done.depths);
    }
    // Each pass at the major's radius less its depth, the last at the minor's; two threading moves each (along, then out).
    let p = passes(&done.toolpath);
    assert_eq!(p.len(), 8);
    for ((_, x, moves), d) in p.iter().zip(&done.depths) {
        assert!(close(*x, 5.0 - d, 1e-9) && moves.len() == 2, "{x} {moves:?}");
    }
    assert!(close(2.0 * p[7].1, 8.160, 1e-3));
    // Flank infeed: each pass starts its depth × tan 29.5° further toward the chuck than a radial one would, from 4 leads
    // (6 mm) before the thread.
    let k = 29.5_f64.to_radians().tan();
    for ((z, _, _), d) in p.iter().zip(&done.depths) {
        assert!(close(*z, 6.0 - d * k, 1e-9), "{z}");
    }
    // Along to a lead short of the end, then out at 45° to the end: the thread is never cut past Z -15.
    let (_, x, moves) = &p[0];
    assert!(close(moves[0].1.z, -13.5, 1e-9) && close(moves[0].1.x, *x, 1e-9));
    assert!(close(moves[1].1.z, -15.0, 1e-9) && close(moves[1].1.x, x + 1.5, 1e-9));
    // A constant speed: 120 m/min at Ø 10 is 3820 rev/min, 3000 under the top speed, held to 2116 so the slide moves no more
    // than 3175 mm/min (125 in/min) at a 1.5 mm lead a revolution, said.
    assert_eq!(done.rpm, 2116.0);
    assert!(done.toolpath.moves.contains(&Move::Spindle { rpm: 2116.0, direction: SpindleDirection::Clockwise }));
    assert!(done.notes.iter().any(|n| n.contains("held at 2116")) && done.warnings.is_empty(), "{:?} {:?}", done.notes, done.warnings);
    assert!(done.toolpath.moves.iter().all(|m| !matches!(m, Move::Thread { lead, .. } if *lead != 1.5)));
    // Its time is its threading length at 1.5 mm a revolution and 3000 rev/min.
    let s = done.toolpath.stats().unwrap();
    assert!(s.feed_minutes > 0.0, "{s:?}");
}

#[test]
fn a_radial_or_typed_thread_and_one_of_two_starts() {
    // Radially, every pass starts at the same Z. A 1/2-13 UNC thread by the rule is 0.0472 in deep.
    let op = TurnThreadOp { infeed: Some(Infeed::Radial), ..TurnThreadOp::default() };
    let done = op.toolpath(None, &insert60(), &placed(), &m10()).unwrap();
    let p = passes(&done.toolpath);
    assert!(p.iter().all(|(z, _, _)| close(*z, 6.0, 1e-9)), "{p:?}");
    let pitch = 25.4 / 13.0;
    assert!(close(0.5 * (12.7 - ThreadToCut::minor_by_rule(12.7, pitch, 60.0)) / 25.4, 0.0472, 5e-5));
    // Typed, two starts: the lead 3 mm, F3; the second start's passes a pitch further back, from 4 leads (12 mm) before.
    let typed = TurnThreadOp {
        major: Some(10.0),
        pitch: Some(1.5),
        z_start: Some(0.0),
        z_end: Some(-15.0),
        starts: Some(2),
        infeed: Some(Infeed::Radial),
        ..TurnThreadOp::default()
    };
    let t = typed.typed(60.0).unwrap();
    assert_eq!((t.lead(), t.starts), (3.0, 2));
    let done = typed.toolpath(None, &insert60(), &placed(), &t).unwrap();
    let p = passes(&done.toolpath);
    let n = done.depths.len();
    assert_eq!(p.len(), 2 * n);
    assert!(close(p[0].0, 12.0, 1e-9) && close(p[n].0, 13.5, 1e-9), "{} {}", p[0].0, p[n].0);
    assert!(TurnThreadOp { feature: Some(4), ..typed }.typed(60.0).is_none(), "the model's thread is not typed");
}

#[test]
fn a_left_hand_thread_is_cut_away_from_the_chuck_from_behind_it() {
    let t = ThreadToCut { left_hand: true, ..m10() };
    let done = TurnThreadOp::default().toolpath(None, &insert60(), &placed(), &t).unwrap();
    for (z, _, moves) in passes(&done.toolpath) {
        assert!(z < -15.0, "it starts behind the thread's end: {z}");
        assert!(moves.iter().all(|(a, b)| b.z > a.z), "{moves:?}");
    }
    assert!(done.notes.iter().any(|n| n.contains("relief groove")), "{:?}", done.notes);
}

#[test]
fn a_thread_says_what_does_not_fit_and_refuses_what_cannot_be() {
    // A 55° Whitworth thread with a 60° insert, and a 4 mm pitch it is not made for: said.
    let whit = ThreadToCut { angle: 55.0, minor: ThreadToCut::minor_by_rule(10.0, 1.5, 55.0), ..m10() };
    assert!(close(whit.depth(), 0.64033 * 1.5, 1e-9));
    let done = TurnThreadOp::default().toolpath(None, &insert60(), &placed(), &whit).unwrap();
    assert!(done.warnings.iter().any(|w| w.text.contains("angle")), "{:?}", done.warnings);
    let coarse = ThreadToCut { pitch: 4.0, minor: ThreadToCut::minor_by_rule(10.0, 4.0, 60.0), ..m10() };
    let done = TurnThreadOp::default().toolpath(None, &insert60(), &placed(), &coarse).unwrap();
    assert!(done.warnings.iter().any(|w| w.text.contains("outside what the insert cuts")), "{:?}", done.warnings);
    // A speed typed that moves the slide fast is to be checked: 120 m/min typed, 3000 rev/min, a 6 mm lead is 18 000 mm/min.
    let fast = ThreadToCut { pitch: 3.0, starts: 2, minor: ThreadToCut::minor_by_rule(10.0, 3.0, 60.0), ..m10() };
    let typed = TurnThreadOp { surface_speed: Some(120.0), ..TurnThreadOp::default() };
    let done = typed.toolpath(None, &insert60(), &placed(), &fast).unwrap();
    assert!(done.warnings.iter().any(|w| w.text.contains("may not hold the lead")), "{:?}", done.warnings);
    // What cannot be cut: no depth, backwards, hostile numbers, a turning insert.
    for bad in [
        ThreadToCut { minor: 10.0, ..m10() },
        ThreadToCut { z_start: -15.0, z_end: 0.0, ..m10() },
        ThreadToCut { major: f64::NAN, ..m10() },
        ThreadToCut { starts: 0, ..m10() },
        ThreadToCut { pitch: 1e9, ..m10() },
    ] {
        assert!(TurnThreadOp::default().toolpath(None, &insert60(), &placed(), &bad).is_err(), "{bad:?}");
    }
    for op in [
        TurnThreadOp { passes: Some(0), ..TurnThreadOp::default() },
        TurnThreadOp { first_depth: Some(-1.0), ..TurnThreadOp::default() },
        TurnThreadOp { run_in: Some(f64::INFINITY), ..TurnThreadOp::default() },
        TurnThreadOp { pitch: Some(f64::NAN), ..TurnThreadOp::default() },
    ] {
        assert!(op.validate(&insert60()).is_err(), "{op:?}");
    }
    let mut not_thread = insert60();
    if let Some(t) = not_thread.turning.as_mut() {
        t.kind = TurningKind::Insert;
    }
    assert!(TurnThreadOp::default().validate(&not_thread).is_err());
    // A typed first depth: as many passes as it takes, none deeper than it.
    let op = TurnThreadOp { first_depth: Some(0.4), ..TurnThreadOp::default() };
    let done = op.toolpath(None, &insert60(), &placed(), &m10()).unwrap();
    assert!(done.depths[0] <= 0.4 + 1e-9 && done.depths.len() == 6, "{:?}", done.depths);
}
