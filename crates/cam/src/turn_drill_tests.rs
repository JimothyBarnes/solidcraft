use super::*;
use crate::manufacture::{BoxAnchor, BoxSide, SafeHeights, Setup, SetupKind, Stock, Wcs, WcsOrientation, WcsOrigin};
use crate::placement::Bounds;
use crate::tool::{CuttingData, Holder, Overrides, ToolGeometry};

fn p(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

/// T3: a Ø 10 drill with a 118° point, 40 of flutes, 80 long; 80 m/min and 0.1 mm a flute, two flutes.
fn drill(diameter: f64, kind: ToolKind) -> Tool {
    Tool {
        id: None,
        number: 3,
        name: "Drill".into(),
        kind,
        geometry: ToolGeometry {
            diameter,
            corner_radius: 0.0,
            flute_length: 40.0,
            shoulder_length: 40.0,
            overall_length: 80.0,
            shank_diameter: diameter,
            tip_angle: if kind == ToolKind::Reamer { 0.0 } else { 118f64.to_radians() },
            tip_diameter: 0.0,
            thread_pitch: 0.0,
        },
        flutes: 2,
        holder: Holder { stick_out: 0.0, segments: vec![] },
        length_offset: 3,
        diameter_offset: 3,
        coolant: Coolant::Flood,
        cutting_data: vec![CuttingData { material: "any".into(), surface_speed: 80.0, chip_load: 0.1, plunge_factor: 1.0, ramp_factor: 1.0 }],
        overrides: Overrides::default(),
        turning: None,
    }
}

/// A shaft Ø 40 × 50 along Z on the ST-10 (6000 rev/min), in a bar 1 mm over on the radius and the face: the bar is Ø 42.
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

/// A Ø 10 hole 20 deep on the axis from the front, its bottom a drill's point.
const BLIND: HoleOnAxis = HoleOnAxis { front: 0.0, end: -20.0, through: false, radius: 5.0, flat_bottom: false };

/// The Z of each feed move's end.
fn fed(path: &Toolpath) -> Vec<f64> {
    path.moves.iter().filter_map(|m| if let Move::Linear { to, .. } = m { Some(to.z) } else { None }).collect()
}

#[test]
fn a_drill_on_the_axis_goes_to_the_holes_depth_at_a_constant_speed() {
    // Decision 0083: the Ø 10 drill to the hole's bottom, its tip at Z -20 and its full diameter at -20 + 5 / tan 59° =
    // -16.996; at X 0 all the way, from 2 before the bar's face (Z 1). 80 m/min at Ø 10 is 2546 rev/min; 0.2 mm a revolution.
    let done = TurnDrillOp::default().toolpath(None, &drill(10.0, ToolKind::Drill), &placed(), Some(&BLIND)).unwrap();
    assert!(close(done.tip_z, -20.0, 1e-9) && close(done.full_z, -16.996, 1e-3), "{} {}", done.tip_z, done.full_z);
    assert_eq!(fed(&done.toolpath), vec![-20.0]);
    assert_eq!((done.rpm, done.feed_per_rev), (2546.0, 0.2));
    assert!(done.toolpath.moves.contains(&Move::Spindle { rpm: 2546.0, direction: SpindleDirection::Clockwise }));
    let mut at = done.toolpath.start;
    for m in &done.toolpath.moves {
        let to = m.end(at);
        if matches!(m, Move::Linear { .. }) || (to.z < 3.0 - 1e-9 && matches!(m, Move::Rapid { .. })) {
            assert!(to.x == 0.0 && at.x == 0.0, "on the axis below the clearance: {m:?}");
        }
        at = to;
    }
    assert!(done.warnings.is_empty() && done.notes.is_empty(), "{:?} {:?}", done.warnings, done.notes);
}

#[test]
fn pecks_chip_breaks_and_a_hole_through() {
    // Pecks of 5 from the front: four, out of the hole after each and back to 0.5 above where it was.
    let op = TurnDrillOp { cycle: Some(DrillCycle::Peck { peck: 5.0 }), ..TurnDrillOp::default() };
    let done = op.toolpath(None, &drill(10.0, ToolKind::Drill), &placed(), Some(&BLIND)).unwrap();
    assert_eq!(fed(&done.toolpath), vec![-5.0, -10.0, -15.0, -20.0]);
    let rapids: Vec<f64> = done.toolpath.moves.iter().filter_map(|m| if let Move::Rapid { to } = m { Some(to.z) } else { None }).collect();
    assert!(rapids.windows(2).any(|w| close(w[0], 3.0, 1e-9) && close(w[1], -4.5, 1e-9)), "{rapids:?}");
    // Chip breaks back off 0.2 each time and stay in the hole.
    let op = TurnDrillOp { cycle: Some(DrillCycle::ChipBreak { peck: 5.0 }), ..TurnDrillOp::default() };
    let done = op.toolpath(None, &drill(10.0, ToolKind::Drill), &placed(), Some(&BLIND)).unwrap();
    let rapids: Vec<f64> = done.toolpath.moves.iter().filter_map(|m| if let Move::Rapid { to } = m { Some(to.z) } else { None }).collect();
    assert!(rapids.iter().any(|z| close(*z, -4.8, 1e-9)) && !rapids.iter().any(|z| close(*z, -4.5, 1e-9)), "{rapids:?}");
    // Through a part 50 long: past its back by the point and 0.5.
    let through = HoleOnAxis { end: -50.0, through: true, ..BLIND };
    let done = TurnDrillOp::default().toolpath(None, &drill(10.0, ToolKind::Drill), &placed(), Some(&through)).unwrap();
    assert!(close(done.tip_z, -50.0 - 3.004 - 0.5, 1e-3), "{}", done.tip_z);
    // A reamer is fed back out.
    let done = TurnDrillOp::default().toolpath(None, &drill(10.0, ToolKind::Reamer), &placed(), Some(&BLIND)).unwrap();
    assert_eq!(fed(&done.toolpath), vec![-20.0, 3.0]);
}

#[test]
fn a_drill_says_what_it_leaves_and_what_it_cuts_and_refuses_what_cannot_be() {
    let bigger = TurnDrillOp::default().toolpath(None, &drill(12.0, ToolKind::Drill), &placed(), Some(&BLIND)).unwrap();
    assert!(bigger.warnings.iter().any(|w| w.text.contains("bigger than the hole")), "{:?}", bigger.warnings);
    let smaller = TurnDrillOp::default().toolpath(None, &drill(8.0, ToolKind::Drill), &placed(), Some(&BLIND)).unwrap();
    assert!(smaller.notes.iter().any(|n| n.contains("leaves 1.000 mm")), "{:?}", smaller.notes);
    let flat = HoleOnAxis { flat_bottom: true, ..BLIND };
    let done = TurnDrillOp::default().toolpath(None, &drill(10.0, ToolKind::Drill), &placed(), Some(&flat)).unwrap();
    assert!(done.notes.iter().any(|n| n.contains("bottom is flat")), "{:?}", done.notes);
    // No hole in the model and none typed; typed above the front; hostile numbers; a tap's cycle; a lathe's insert.
    assert!(TurnDrillOp::default().toolpath(None, &drill(10.0, ToolKind::Drill), &placed(), None).is_err());
    let typed = TurnDrillOp { tip_z: Some(-12.0), ..TurnDrillOp::default() };
    assert!(close(typed.toolpath(None, &drill(10.0, ToolKind::Drill), &placed(), None).unwrap().tip_z, -12.0, 1e-9));
    for bad in [
        TurnDrillOp { tip_z: Some(5.0), ..TurnDrillOp::default() },
        TurnDrillOp { tip_z: Some(f64::NAN), ..TurnDrillOp::default() },
        TurnDrillOp { cycle: Some(DrillCycle::Peck { peck: 0.0 }), ..TurnDrillOp::default() },
        TurnDrillOp { cycle: Some(DrillCycle::Tap { pitch: 1.5 }), ..TurnDrillOp::default() },
        TurnDrillOp { feed_per_rev: Some(-1.0), ..TurnDrillOp::default() },
    ] {
        assert!(bad.toolpath(None, &drill(10.0, ToolKind::Drill), &placed(), Some(&BLIND)).is_err(), "{bad:?}");
    }
    let mut insert = drill(10.0, ToolKind::Drill);
    insert.kind = ToolKind::Turning;
    assert!(TurnDrillOp::default().validate(&insert).is_err());
}
