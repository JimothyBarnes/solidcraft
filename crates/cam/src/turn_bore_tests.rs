use super::*;
use crate::manufacture::{BoxAnchor, BoxSide, SafeHeights, Setup, SetupKind, Stock, Wcs, WcsOrientation, WcsOrigin};
use crate::placement::Bounds;
use crate::tool::{CuttingData, Holder, Overrides, ToolGeometry};
use crate::toolpath::Coolant;
use crate::turn_profile::turned_profile;
use crate::turning_tool::{Hand, Insert, InsertShape, TurningHolder};
use solidcraft_kernel_api::{Loop2, Seg2, Vec2};

fn p(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

/// T6: a CCMT insert with a 0.4 nose in a Ø 8 boring bar, right hand; 150 m/min and 0.1 mm a revolution.
fn bar(diameter: f64) -> Tool {
    Tool {
        id: None,
        number: 6,
        name: "Boring bar".into(),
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
        length_offset: 6,
        diameter_offset: 6,
        coolant: Coolant::Flood,
        cutting_data: vec![CuttingData { material: "any".into(), surface_speed: 150.0, chip_load: 0.1, plunge_factor: 1.0, ramp_factor: 1.0 }],
        overrides: Overrides::default(),
        turning: Some(TurningTool {
            kind: TurningKind::Insert,
            side: TurningSide::Inside,
            hand: Hand::Right,
            insert: Some(Insert { shape: InsertShape::C, inscribed: 6.35, thickness: 2.38, nose_radius: 0.4, clearance: 7.0 }),
            blade: None,
            thread: None,
            holder: TurningHolder {
                cutting_edge_angle: 95.0,
                shank_width: diameter,
                shank_height: diameter,
                length: 150.0,
                overhang: 0.6 * diameter,
            },
        }),
    }
}

/// A shaft Ø 40 × 50 along Z on the ST-10, in a bar 1 mm over on the radius and the face.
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

/// A closed ring through `points` in order.
fn ring(points: &[(f64, f64)]) -> Loop2 {
    let p: Vec<Vec2> = points.iter().map(|&(x, y)| Vec2 { x, y }).collect();
    Loop2 { segs: (0..p.len()).map(|k| Seg2::Line { a: p[k], b: p[(k + 1) % p.len()] }).collect() }
}

/// The Ø 40 shaft with a Ø 16 hole 20 deep from its front, its bottom flat.
fn bored16() -> TurnedProfile {
    turned_profile(&[ring(&[(0.0, -20.0), (0.0, -8.0), (-20.0, -8.0), (-20.0, 8.0), (0.0, 8.0), (0.0, 20.0), (-50.0, 20.0), (-50.0, -20.0)])])
        .unwrap()
}

#[test]
fn a_bar_bores_a_drilled_hole_out_in_passes_and_finishes_it_to_size() {
    // Decision 0083: from the Ø 10 the drill left to Ø 16 at 2 mm a side, 0.2 left on the wall and 0.1 on the bottom:
    // passes at X 7 and 7.8 (8 less 0.2), each to Z -19.9; the finish along the wall at X 8 to the bottom at Z -20 and down
    // it to the drilled hole's X 5. Every rapid inside the part stays inside the finished hole; out along Z, not across.
    let op = TurnBoreOp { depth: Some(2.0), ..TurnBoreOp::default() };
    let done = op.toolpath(None, &bar(8.0), &placed(), &bored16(), Some(10.0)).unwrap();
    assert_eq!(done.passes.len(), 2, "{:?}", done.passes);
    for ((x, z), want) in done.passes.iter().zip([7.0, 7.8]) {
        assert!(close(*x, want, 1e-9) && close(*z, -19.9, 1e-6), "{:?}", done.passes);
    }
    let (mut at, mut on_wall, mut lowest_bottom) = (done.toolpath.start, false, f64::INFINITY);
    for m in &done.toolpath.moves {
        let to = m.end(at);
        if let Move::Rapid { .. } = m
            && (to.z < -1e-9 || at.z < -1e-9)
        {
            assert!(to.x < 8.0 - 0.4 && at.x < 8.0 - 0.4, "a rapid inside the hole: {at:?} to {to:?}");
            assert!(close(to.x, at.x, 1e-9), "out along Z, not across: {at:?} to {to:?}");
        }
        if matches!(m, Move::Linear { .. } | Move::Arc { .. }) {
            on_wall |= close(to.x, 8.0, 1e-6) && to.z < -10.0;
            if close(to.z, -20.0, 1e-6) {
                lowest_bottom = lowest_bottom.min(to.x);
            }
        }
        at = to;
    }
    assert!(on_wall, "the finish along the wall at X 8");
    assert!(close(lowest_bottom, 5.0, 1e-6), "down the bottom to the drilled hole: {lowest_bottom}");
}

#[test]
fn a_bore_needs_a_hole_to_start_in_that_its_bar_fits() {
    let p = bored16();
    assert!(TurnBoreOp::default().toolpath(None, &bar(8.0), &placed(), &p, None).unwrap_err().to_string().contains("drill one first"));
    let typed = TurnBoreOp { start_diameter: Some(10.0), ..TurnBoreOp::default() };
    assert!(typed.toolpath(None, &bar(8.0), &placed(), &p, None).is_ok());
    assert!(TurnBoreOp::default().toolpath(None, &bar(12.0), &placed(), &p, Some(10.0)).unwrap_err().to_string().contains("does not fit"));
    // A part solid to the axis has no hole to bore; a bar that cuts outside is not a boring bar.
    let solid = turned_profile(&[ring(&[(0.0, -20.0), (0.0, 20.0), (-50.0, 20.0), (-50.0, -20.0)])]).unwrap();
    assert!(TurnBoreOp::default().toolpath(None, &bar(8.0), &placed(), &solid, Some(10.0)).is_err());
    let mut outside = bar(8.0);
    if let Some(t) = outside.turning.as_mut() {
        t.side = TurningSide::Outside;
    }
    assert!(TurnBoreOp::default().validate(&outside).is_err());
    for bad in [
        TurnBoreOp { depth: Some(0.0), ..TurnBoreOp::default() },
        TurnBoreOp { leave_x: Some(f64::NAN), ..TurnBoreOp::default() },
        TurnBoreOp { start_diameter: Some(-1.0), ..TurnBoreOp::default() },
        TurnBoreOp { stop_z: Some(f64::INFINITY), ..TurnBoreOp::default() },
    ] {
        assert!(bad.validate(&bar(8.0)).is_err(), "{bad:?}");
    }
    // Bored through: the passes run on past the back, by the nose and 0.5.
    let upper = ring(&[(0.0, 8.0), (0.0, 20.0), (-50.0, 20.0), (-50.0, 8.0)]);
    let lower = ring(&[(0.0, -8.0), (-50.0, -8.0), (-50.0, -20.0), (0.0, -20.0)]);
    let through = turned_profile(&[upper, lower]).unwrap();
    let done = TurnBoreOp::default().toolpath(None, &bar(8.0), &placed(), &through, Some(10.0)).unwrap();
    assert!(done.passes.iter().all(|(_, z)| close(*z, -50.9, 1e-6)), "{:?}", done.passes);
}
