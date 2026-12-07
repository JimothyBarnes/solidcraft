use std::f64::consts::PI;

use super::*;
use crate::manufacture::{BoxAnchor, BoxSide, SafeHeights, Setup, SetupKind, Stock, Wcs, WcsOrientation, WcsOrigin};
use crate::placement::Bounds;
use crate::tool::{CuttingData, Holder, Overrides, ToolGeometry, ToolKind};
use crate::toolpath::Coolant;
use crate::turn_profile::turned_profile;
use crate::turning_tool::{Hand, Insert, InsertShape, TurningHolder, TurningKind, TurningSide, TurningTool};
use solidcraft_kernel_api::{Loop2, Vec2};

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

fn v(x: f64, y: f64) -> Vec2 {
    Vec2 { x, y }
}

/// A closed ring through `points` in order.
fn ring(points: &[(f64, f64)]) -> Loop2 {
    let p: Vec<Vec2> = points.iter().map(|&(x, y)| v(x, y)).collect();
    Loop2 { segs: (0..p.len()).map(|k| Seg2::Line { a: p[k], b: p[(k + 1) % p.len()] }).collect() }
}

/// Decision 0079's shaft: Ø 25 for 20 mm at the front, Ø 40 for 30 behind, in a Ø 42 bar (the placement's).
fn stepped() -> TurnedProfile {
    turned_profile(&[ring(&[(0.0, -12.5), (0.0, 12.5), (-20.0, 12.5), (-20.0, 20.0), (-50.0, 20.0), (-50.0, -20.0), (-20.0, -20.0), (-20.0, -12.5)])])
        .unwrap()
}

#[test]
fn a_shaft_is_finished_along_its_profile_with_the_nose_compensated() {
    // Nothing left: the tip along X 12.5 and X 20 exactly, up the shoulder at Z -20 exactly; 200 m/min, 0.25 mm a
    // revolution and a 1/32 in nose leave 9.8 µm peak to valley (0.25² / (8 × 0.79375)).
    let f = TurnFinishOp::default().toolpath(None, &cnmg(), &placed(1.0), &stepped()).unwrap();
    let mut at = f.toolpath.start;
    let (mut small, mut big, mut shoulder) = (false, false, false);
    for m in &f.toolpath.moves {
        let to = m.end(at);
        if let Move::Linear { .. } = m {
            small |= close(at.x, 12.5, 1e-9) && close(to.x, 12.5, 1e-9) && to.z < at.z;
            big |= close(at.x, 20.0, 1e-9) && close(to.x, 20.0, 1e-9) && to.z < at.z;
            shoulder |= close(at.z, -20.0, 1e-9) && close(to.z, -20.0, 1e-9) && to.x > at.x;
        }
        at = to;
    }
    assert!(small && big && shoulder, "{:?}", f.toolpath.moves);
    assert!(close(f.roughness, 1000.0 * 0.25 * 0.25 / (8.0 * 25.4 / 32.0), 1e-9) && close(f.roughness, 9.84, 0.01), "{}", f.roughness);
    assert!(f.warnings.is_empty(), "{:?}", f.warnings);
}

#[test]
fn a_chamfer_is_finished_with_the_nose_touching_it_all_along() {
    // A Ø 25 pin chamfered 1 × 45° at its front: on the chamfer the tip's path is the line the nose's centre (the tip and
    // (r, r)) keeps exactly r from, and its ends are moved from the chamfer's by Haas's chart for 45°: r (1 - tan 22.5°)
    // along Z, 2 r (1 - tan 22.5°) on the diameter.
    let chamfered = turned_profile(&[ring(&[(0.0, -11.5), (0.0, 11.5), (-1.0, 12.5), (-30.0, 12.5), (-30.0, -12.5), (-1.0, -12.5)])]).unwrap();
    let r = 25.4 / 32.0;
    let path = crate::turn_profile::tip_path(&chamfered, r, 0.0, 0.0, -30.0).unwrap();
    let slanted: Vec<&Seg2> =
        path.iter().filter(|s| matches!(s, Seg2::Line { a, b } if (a.x - b.x).abs() > 1e-6 && (a.y - b.y).abs() > 1e-6)).collect();
    assert_eq!(slanted.len(), 1, "{path:?}");
    let (a, b) = (slanted[0].start(), slanted[0].end());
    for p in [a, b, slanted[0].mid()] {
        let centre = Vec2 { x: p.x + r, y: p.y + r };
        // The chamfer's line: from (0, 11.5) to (-1, 12.5), x + y = 11.5.
        let off = (centre.x + centre.y - 11.5) / 2f64.sqrt();
        assert!(close(off, r, 1e-6), "{p:?}: {off}");
    }
    // Our path rolls round the chamfer's outer corners on arcs; a path written in straight lines has its corners where the
    // lines meet, and those are Haas's chart's: the line through the chamfer's tip path meets the diameter's (X 12.5) r k
    // behind the chamfer's corner, and the face's (Z 0) r k below its own, k = 1 - tan 22.5° (2 r k on the diameter).
    let k = 1.0 - (22.5f64).to_radians().tan();
    let slope = (b.y - a.y) / (b.x - a.x);
    let on_diameter = a.x + (12.5 - a.y) / slope;
    let on_face = a.y + (0.0 - a.x) * slope;
    assert!(close(on_diameter, -1.0 - r * k, 1e-6), "{on_diameter}");
    assert!(close(on_face, 11.5 - r * k, 1e-6), "{on_face}");
}

#[test]
fn a_finish_goes_over_a_groove_it_cannot_follow_and_on_to_the_back() {
    // A groove 3 deep and 5 wide in the stepped shaft's Ø 40, Z -30 to -35: the CNMG in a 95° holder trails at 5°, so the
    // finish goes over the groove at the level it fell from (the Ø 40's, its nose on the groove's lip) and on along the Ø 40
    // to the back; the groove is said, for a blade, and is not a warning.
    let points = [(0.0, -12.5), (0.0, 12.5), (-20.0, 12.5), (-20.0, 20.0), (-30.0, 20.0), (-30.0, 17.0), (-35.0, 17.0), (-35.0, 20.0)];
    let mut p: Vec<Vec2> = points.iter().map(|&(x, y)| v(x, y)).collect();
    p.extend([v(-50.0, 20.0), v(-50.0, -20.0), v(-20.0, -20.0), v(-20.0, -12.5)]);
    let grooved = turned_profile(&[Loop2 { segs: (0..p.len()).map(|k| Seg2::Line { a: p[k], b: p[(k + 1) % p.len()] }).collect() }]).unwrap();
    let f = TurnFinishOp::default().toolpath(None, &cnmg(), &placed(1.0), &grooved).unwrap();
    assert!(f.warnings.iter().all(|w| !w.text.contains("trailing edge")), "{:?}", f.warnings);
    assert!(f.notes.iter().any(|n| n.contains("goes over the fall") && n.contains("Groove on a lathe")), "{:?}", f.notes);
    // Its cuts: over the groove never below the Ø 40, and behind it at the Ø 40 (the tip's X, the nose compensated).
    let (mut at, mut over, mut behind) = (f.toolpath.start, f64::INFINITY, f64::INFINITY);
    for m in &f.toolpath.moves {
        let to = m.end(at);
        if matches!(m, Move::Linear { .. } | Move::Arc { .. }) {
            for k in 0..=16 {
                let t = f64::from(k) / 16.0;
                let (z, x) = (at.z + (to.z - at.z) * t, at.x + (to.x - at.x) * t);
                if z > -34.0 && z < -31.0 {
                    over = over.min(x);
                }
                if z < -36.0 && z > -49.0 {
                    behind = behind.min(x);
                }
            }
        }
        at = to;
    }
    assert!(over >= 20.0 - 1e-6, "into the groove: {over}");
    assert!(close(behind, 20.0, 1e-6), "the Ø 40 behind the groove: {behind}");
}

#[test]
fn finish_says_what_it_cannot_follow() {
    // A round of 0.5 inside the shoulder's corner, smaller than the 0.79 nose: said.
    let mut segs = vec![
        Seg2::Line { a: v(0.0, -12.5), b: v(0.0, 12.5) },
        Seg2::Line { a: v(0.0, 12.5), b: v(-19.5, 12.5) },
        Seg2::Arc { center: v(-19.5, 13.0), radius: 0.5, start: -PI / 2.0, sweep: -PI / 2.0 },
        Seg2::Line { a: v(-20.0, 13.0), b: v(-20.0, 20.0) },
        Seg2::Line { a: v(-20.0, 20.0), b: v(-50.0, 20.0) },
        Seg2::Line { a: v(-50.0, 20.0), b: v(-50.0, -20.0) },
        Seg2::Line { a: v(-50.0, -20.0), b: v(-20.0, -20.0) },
        Seg2::Line { a: v(-20.0, -20.0), b: v(-20.0, -13.0) },
        Seg2::Arc { center: v(-19.5, -13.0), radius: 0.5, start: PI, sweep: -PI / 2.0 },
        Seg2::Line { a: v(-19.5, -12.5), b: v(0.0, -12.5) },
    ];
    segs.rotate_left(0);
    let rounded = turned_profile(&[Loop2 { segs }]).unwrap();
    let f = TurnFinishOp::default().toolpath(None, &cnmg(), &placed(1.0), &rounded).unwrap();
    assert!(f.warnings.iter().any(|w| w.text.contains("round of 0.500")), "{:?}", f.warnings);
    for bad in [f64::NAN, -1.0] {
        let op = TurnFinishOp { clearance: Some(bad), ..TurnFinishOp::default() };
        assert!(op.toolpath(None, &cnmg(), &placed(1.0), &stepped()).is_err());
    }
}
