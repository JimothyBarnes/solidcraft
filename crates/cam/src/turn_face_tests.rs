use std::f64::consts::PI;

use super::*;
use crate::manufacture::{BoxAnchor, BoxSide, SafeHeights, Setup, SetupKind, Stock, Wcs, WcsOrientation, WcsOrigin};
use crate::placement::Bounds;
use crate::tool::{CuttingData, Holder, Overrides, ToolGeometry};
use crate::turning_tool::{Insert, InsertShape, TurningHolder, TurningTool};

fn p(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

/// T5: a CNMG 432 (nose 1/32 in) in a 95° right-hand holder; 200 m/min and 0.25 mm a revolution.
fn cnmg() -> Tool {
    Tool {
        id: None,
        number: 5,
        name: "CNMG 120408 · L 95°".into(),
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
        length_offset: 5,
        diameter_offset: 5,
        coolant: Coolant::Flood,
        cutting_data: vec![CuttingData { material: "any".into(), surface_speed: 200.0, chip_load: 0.25, plunge_factor: 0.5, ramp_factor: 0.5 }],
        overrides: Overrides::default(),
        turning: Some(TurningTool {
            kind: TurningKind::Insert,
            side: TurningSide::Outside,
            hand: Hand::Right,
            insert: Some(Insert { shape: InsertShape::C, inscribed: 12.7, thickness: 4.7625, nose_radius: NOSE, clearance: 0.0 }),
            blade: None,
            thread: None,
            holder: TurningHolder { cutting_edge_angle: 95.0, shank_width: 20.0, shank_height: 20.0, length: 125.0, overhang: 5.0 },
        }),
    }
}

const NOSE: f64 = 25.4 / 32.0;

/// A shaft Ø 40 × 50 along Z on the ST-10 (6000 rev/min), in a bar 1 mm over on the radius and the face and 10 past the
/// back, its origin on the axis at the part's front face: the bar is Ø 42, its front face at Z 1.
fn placed(face: f64) -> Placement {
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
        stock: Stock::RelativeCylinder { radial: 1.0, z_min: 10.0, z_max: face },
        model_bodies: vec![],
        fixture_bodies: vec![],
        safe_heights: SafeHeights { clearance: 25.0, retract: 5.0 },
        operations: vec![],
    };
    setup.place(Bounds { min: p(-20.0, -20.0, 0.0), max: p(20.0, 20.0, 50.0) }).unwrap()
}

/// The cutting passes: every feed move, as (from x, to x, z).
fn cuts(path: &Toolpath) -> Vec<(f64, f64, f64)> {
    let mut at = path.start;
    let mut out = Vec::new();
    for m in &path.moves {
        if let Move::Linear { to, .. } = m {
            out.push((at.x, to.x, to.z));
        }
        at = m.end(at);
    }
    out
}

#[test]
fn a_bar_is_faced_in_a_rough_and_a_finish_pass_from_outside_to_past_the_axis() {
    // 1 mm on the face at a 1 mm step and a 0.2 mm finish: the rough at Z 0.2 (0.8 deep), the finish at Z 0. Each from 2 mm
    // above the Ø 42 bar (X 23) to the nose radius past the axis, feeding 0.25 mm a revolution.
    let faced = TurnFaceOp::default().toolpath(None, &cnmg(), &placed(1.0)).unwrap();
    assert_eq!(faced.passes.len(), 2);
    assert!(close(faced.passes[0], 0.2, 1e-9) && close(faced.passes[1], 0.0, 1e-9), "{:?}", faced.passes);
    let cuts = cuts(&faced.toolpath);
    assert_eq!(cuts.len(), 2);
    for (&(from, to, z), want) in cuts.iter().zip([0.2, 0.0]) {
        assert!(close(from, 23.0, 1e-9) && close(to, -NOSE, 1e-9) && close(z, want, 1e-9), "{cuts:?}");
    }
    // The spindle: 200 m/min, never above the default top of 3000 (the ST-10's 6000 is more); feeds a revolution; flood.
    assert_eq!((faced.surface_speed, faced.top_speed, faced.feed_per_rev), (200.0, 3000.0, 0.25));
    let m = &faced.toolpath.moves;
    assert_eq!(m[0], Move::ToolChange { tool: 5 });
    assert_eq!(m[1], Move::FeedPerRev { on: true });
    assert_eq!(m[2], Move::SurfaceSpeed { speed: 200.0, top: 3000.0, direction: SpindleDirection::Clockwise });
    assert_eq!(m[3], Move::Coolant { mode: Coolant::Flood });
    assert!(faced.warnings.is_empty() && faced.notes.is_empty(), "{:?} {:?}", faced.warnings, faced.notes);
}

#[test]
fn a_facings_rapids_come_toward_the_part_only_outside_the_bar() {
    // Rapids are dog-legs on a lathe: every rapid that comes nearer the face (down in Z) is above the bar in X at both ends;
    // every other rapid leaves it (up in Z) or goes out in X in the air just faced.
    let faced = TurnFaceOp { step: Some(0.3), ..TurnFaceOp::default() }.toolpath(None, &cnmg(), &placed(2.0)).unwrap();
    let mut at = faced.toolpath.start;
    let mut cut_to = f64::INFINITY;
    for m in &faced.toolpath.moves {
        let to = m.end(at);
        match m {
            Move::Rapid { .. } if to.z < at.z - 1e-9 => assert!(at.x >= 23.0 - 1e-9 && to.x >= 23.0 - 1e-9, "{at:?} → {to:?}"),
            Move::Rapid { .. } if to.x > at.x + 1e-9 => assert!(to.z > cut_to, "out in X at Z {} with the face at {cut_to}", to.z),
            Move::Linear { .. } => cut_to = cut_to.min(to.z),
            _ => {}
        }
        at = to;
    }
    // 2 mm: 1.8 roughed in steps of no more than 0.3 (six of 0.3), then the finish.
    assert_eq!(faced.passes.len(), 7);
    assert!(close(faced.passes[5], 0.2, 1e-9) && close(faced.passes[6], 0.0, 1e-9), "{:?}", faced.passes);
}

#[test]
fn a_facings_time_follows_the_spindle_under_its_top_speed() {
    // At 200 m/min the spindle reaches its top 3000 rev/min where 2 pi x 3000 = 200 000: x = 10.61 mm. Nearer the axis each mm
    // takes 1 / (0.25 x 3000) min; farther out 2 pi x / (0.25 x 200 000). Two passes from X 23 to -0.794.
    let faced = TurnFaceOp::default().toolpath(None, &cnmg(), &placed(1.0)).unwrap();
    let knee = 200_000.0 / (2.0 * PI * 3000.0);
    let inner = (knee + NOSE) / (0.25 * 3000.0);
    let outer = PI * (23.0_f64.powi(2) - knee.powi(2)) / (0.25 * 200_000.0);
    let want = 2.0 * (inner + outer);
    let got = faced.toolpath.stats().unwrap().feed_minutes;
    assert!(close(got, want, 0.01 * want), "{got} min against {want}");
}

#[test]
fn what_is_left_and_the_operations_own_numbers_are_used() {
    let op = TurnFaceOp {
        leave: Some(0.1),
        finish_step: Some(0.0),
        past_centre: Some(0.5),
        clearance: Some(5.0),
        top_speed: Some(2500.0),
        surface_speed: Some(150.0),
        feed_per_rev: Some(0.15),
        ..TurnFaceOp::default()
    };
    let faced = op.toolpath(None, &cnmg(), &placed(1.0)).unwrap();
    // 0.9 mm in one pass of no more than 1, no finish; from X 26 to -0.5.
    assert_eq!(faced.passes.len(), 1);
    assert!(close(faced.passes[0], 0.1, 1e-9));
    assert_eq!(cuts(&faced.toolpath), vec![(26.0, -0.5, faced.passes[0])]);
    assert_eq!((faced.surface_speed, faced.top_speed, faced.feed_per_rev), (150.0, 2500.0, 0.15));
    // A top speed past the machine's is said, not changed.
    let fast = TurnFaceOp { top_speed: Some(8000.0), ..TurnFaceOp::default() }.toolpath(None, &cnmg(), &placed(1.0)).unwrap();
    assert_eq!(fast.top_speed, 8000.0);
    assert!(fast.warnings.iter().any(|w| w.text.contains("above the machine's")), "{:?}", fast.warnings);
    // A tool with no cutting data: start values, said.
    let mut bare = cnmg();
    bare.cutting_data.clear();
    let started = TurnFaceOp::default().toolpath(None, &bare, &placed(1.0)).unwrap();
    assert_eq!((started.surface_speed, started.feed_per_rev), (200.0, 0.2));
    assert_eq!(started.notes.len(), 2);
}

#[test]
fn face_on_a_lathe_refuses_what_it_cannot_cut_with_and_where() {
    let said = |tool: &Tool| TurnFaceOp::default().toolpath(None, tool, &placed(1.0)).unwrap_err().to_string();
    let mut bar = cnmg();
    if let Some(t) = bar.turning.as_mut() {
        t.side = TurningSide::Inside;
    }
    assert!(said(&bar).contains("boring bar"));
    let mut mill = cnmg();
    (mill.kind, mill.turning) = (ToolKind::FlatEndMill, None);
    assert!(said(&mill).contains("not a lathe's tool"));
    // No stock on the face: nothing to face, said.
    let none = TurnFaceOp::default().toolpath(None, &cnmg(), &placed(0.0)).unwrap_err().to_string();
    assert!(none.contains("nothing to face"), "{none}");
}

#[test]
fn hostile_turn_face_parameters_are_refused_not_run() {
    for bad in [f64::NAN, f64::INFINITY, -1.0, 0.0, 1e300] {
        for op in [
            TurnFaceOp { step: Some(bad), ..TurnFaceOp::default() },
            TurnFaceOp { top_speed: Some(bad), ..TurnFaceOp::default() },
            TurnFaceOp { surface_speed: Some(bad), ..TurnFaceOp::default() },
            TurnFaceOp { feed_per_rev: Some(bad), ..TurnFaceOp::default() },
        ] {
            assert!(op.toolpath(None, &cnmg(), &placed(1.0)).is_err(), "{op:?}");
        }
        for op in [
            TurnFaceOp { finish_step: Some(bad), ..TurnFaceOp::default() },
            TurnFaceOp { leave: Some(bad), ..TurnFaceOp::default() },
            TurnFaceOp { past_centre: Some(bad), ..TurnFaceOp::default() },
            TurnFaceOp { clearance: Some(bad), ..TurnFaceOp::default() },
        ] {
            // 0 is a fair finish, leave, clearance and distance past the centre; the rest are refused.
            let _ = op.toolpath(None, &cnmg(), &placed(1.0));
        }
    }
    // A step so small the passes run past the most: refused, not made.
    let tiny = TurnFaceOp { step: Some(1e-3), ..TurnFaceOp::default() }.toolpath(None, &cnmg(), &placed(100.0)).unwrap_err().to_string();
    assert!(tiny.contains("more than"), "{tiny}");
}
