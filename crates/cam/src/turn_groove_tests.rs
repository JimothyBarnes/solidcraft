use std::f64::consts::PI;

use super::*;
use crate::turning_tool::Blade;
use solidcraft_kernel_api::Vec2;
use crate::manufacture::{BoxAnchor, BoxSide, SafeHeights, Setup, SetupKind, Stock, Wcs, WcsOrientation, WcsOrigin};
use crate::placement::Bounds;
use crate::tool::{CuttingData, Holder, Overrides, ToolGeometry, ToolKind};
use crate::toolpath::{ArcGeom, Coolant, SpindleDirection};
use crate::turn_profile::turned_profile;
use crate::turning_tool::{Hand, Insert, InsertShape, TurningHolder, TurningKind, TurningSide, TurningTool};
use solidcraft_kernel_api::Loop2;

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


/// T7: a 3 mm grooving and parting blade with 0.2 mm corners, reaching 20 deep, in a 90° holder.
fn blade() -> Tool {
    let mut t = cnmg();
    t.number = 7;
    if let Some(turning) = t.turning.as_mut() {
        (turning.kind, turning.insert, turning.blade) = (TurningKind::Groove, None, Some(Blade { width: 3.0, depth: 20.0, corner_radius: 0.2 }));
        turning.holder.cutting_edge_angle = 90.0;
    }
    t
}

/// The shaft with a groove `width` wide and 3 deep in the Ø 40, its front wall at Z -30.
fn grooved(width: f64) -> TurnedProfile {
    let back = -30.0 - width;
    turned_profile(&[ring(&[
        (0.0, -12.5),
        (0.0, 12.5),
        (-20.0, 12.5),
        (-20.0, 20.0),
        (-30.0, 20.0),
        (-30.0, 17.0),
        (back, 17.0),
        (back, 20.0),
        (-50.0, 20.0),
        (-50.0, -20.0),
        (-20.0, -20.0),
        (-20.0, -12.5),
    ])])
    .unwrap()
}

#[test]
fn a_groove_is_found_in_the_profile_and_cut_in_plunges_from_wall_to_wall() {
    let (found, other) = grooves(&grooved(5.0));
    assert_eq!(found, vec![Groove { front: -30.0, back: -35.0, floor: 17.0, top: 20.0 }]);
    assert!(other.is_empty(), "{other:?}");
    // 5 wide with a 3 mm blade: against the back wall (Z -35, the blade to -32), then 2 over (no more than 2.25), against the
    // front (Z -33, the blade to -30); each to the floor at X 17; then along the floor between them.
    let g = TurnGrooveOp::default().toolpath(None, &blade(), &placed(1.0), &grooved(5.0)).unwrap();
    assert_eq!(g.plunges, vec![(-35.0, 17.0), (-33.0, 17.0)]);
    let mut at = g.toolpath.start;
    let mut along_floor = false;
    for m in &g.toolpath.moves {
        let to = m.end(at);
        if let Move::Linear { .. } = m {
            along_floor |= close(at.x, 17.0, 1e-9) && close(to.x, 17.0, 1e-9) && close(at.z, -33.0, 1e-9) && close(to.z, -35.0, 1e-9);
            // Never deeper than the floor, never outside the groove's walls.
            assert!(to.x >= 17.0 - 1e-9 && to.z >= -35.0 - 1e-9 && to.z + 3.0 <= -30.0 + 1e-9, "{to:?}");
        }
        at = to;
    }
    assert!(along_floor);
    assert!(g.warnings.iter().any(|w| w.text.contains("round the groove's floor")), "{:?}", g.warnings);
    // As wide as the blade: one plunge. Narrower: said and left.
    assert_eq!(TurnGrooveOp::default().toolpath(None, &blade(), &placed(1.0), &grooved(3.0)).unwrap().plunges, vec![(-33.0, 17.0)]);
    let narrow = TurnGrooveOp::default().toolpath(None, &blade(), &placed(1.0), &grooved(2.0)).unwrap();
    assert!(narrow.plunges.is_empty() && narrow.warnings.iter().any(|w| w.text.contains("narrower than the blade")));
    // Pecks of 1 back out and go on to the floor.
    let pecked = TurnGrooveOp { peck: Some(1.0), ..TurnGrooveOp::default() }.toolpath(None, &blade(), &placed(1.0), &grooved(3.0)).unwrap();
    assert!(pecked.toolpath.moves.len() > g.toolpath.moves.len() - 4);
    // A shaft with no groove has nothing to cut; a turning insert is no blade.
    assert!(TurnGrooveOp::default().toolpath(None, &blade(), &placed(1.0), &stepped()).is_err());
    assert!(TurnGrooveOp::default().toolpath(None, &cnmg(), &placed(1.0), &grooved(5.0)).unwrap_err().to_string().contains("not a grooving blade"));
}

#[test]
fn a_part_is_parted_off_at_its_back_slowing_near_the_centre() {
    // The shaft's back at Z -50: the blade's free-end side on it, its tip at Z -53; in to X 2 at the feed, then to past the
    // centre by the corner radius at half the feed.
    let p = TurnPartOffOp::default().toolpath(None, &blade(), &placed(1.0), &stepped()).unwrap();
    assert_eq!(p.plunges.len(), 1);
    let (z, end) = p.plunges[0];
    assert!(close(z, -53.0, 1e-9) && close(end, -0.201, 1e-9), "{:?}", p.plunges);
    let cuts: Vec<(f64, f64)> = p.toolpath.moves.iter().filter_map(|m| if let Move::Linear { to, feed } = m { Some((to.x, *feed)) } else { None }).collect();
    assert_eq!(cuts.len(), 2);
    assert!(close(cuts[0].0, 2.0, 1e-9) && close(cuts[0].1, 0.25, 1e-9) && close(cuts[1].1, 0.125, 1e-9), "{cuts:?}");
    assert!(p.warnings.iter().any(|w| w.text.contains("comes off the bar")));
    // Stopping 0.5 short; a 1 mm chamfer of the back edge first, its corner from (Z -51, X 20) down to (Z -50, X 19).
    let short = TurnPartOffOp { stop_short: Some(0.5), ..TurnPartOffOp::default() }.toolpath(None, &blade(), &placed(1.0), &stepped()).unwrap();
    assert!(close(short.plunges[0].1, 0.5, 1e-9));
    let chamfered = TurnPartOffOp { chamfer: Some(1.0), ..TurnPartOffOp::default() }.toolpath(None, &blade(), &placed(1.0), &stepped()).unwrap();
    let corner = |to: Vec3| Vec2 { x: to.z + 3.0, y: to.x };
    let chamfer_cut = chamfered.toolpath.moves.iter().any(|m| matches!(m, Move::Linear { to, .. } if close(corner(*to).x, -50.0, 1e-9) && close(corner(*to).y, 19.0, 1e-9)));
    assert!(chamfer_cut, "{:?}", chamfered.toolpath.moves);
    // Too little bar past the back for the blade: said.
    for bad in [f64::NAN, -1.0] {
        assert!(TurnPartOffOp { chamfer: Some(bad), ..TurnPartOffOp::default() }.validate(&blade()).is_err());
    }
}
