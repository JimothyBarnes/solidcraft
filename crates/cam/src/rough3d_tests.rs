use super::*;
use crate::manufacture::{BoxAnchor, BoxOffsets, BoxSide, SafeHeights, Setup, SetupKind, Stock, Wcs, WcsOrientation, WcsOrigin};
use crate::placement::Bounds;
use crate::tool::{CuttingData, Holder, Overrides, ToolGeometry, ToolKind};
use crate::toolpath::{Coolant, Move};

fn p(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

/// A 10 mm, 3-flute flat end mill with 25 mm of flutes.
fn mill10() -> Tool {
    Tool {
        id: None,
        number: 2,
        name: "10 mm flat end mill".into(),
        kind: ToolKind::FlatEndMill,
        geometry: ToolGeometry {
            diameter: 10.0,
            corner_radius: 0.0,
            flute_length: 25.0,
            shoulder_length: 0.0,
            overall_length: 75.0,
            shank_diameter: 10.0,
            tip_angle: 0.0,
            tip_diameter: 0.0,
            thread_pitch: 0.0,
        },
        flutes: 3,
        holder: Holder { stick_out: 40.0, segments: vec![] },
        length_offset: 2,
        diameter_offset: 2,
        coolant: Coolant::Flood,
        cutting_data: vec![CuttingData { material: "aluminium".into(), surface_speed: 150.0, chip_load: 0.05, plunge_factor: 0.5, ramp_factor: 0.5 }],
        overrides: Overrides::default(),
        turning: None,
    }
}

/// A part 100 x 80 x 20 in a stock 10 mm over all round and 1 mm on top: the WCS at the middle of the stock's top, so the
/// stock is X ±60, Y ±50, Z -21 to 0, and the part's bottom Z -21.
fn placed() -> Placement {
    let setup = Setup {
        id: "setup-1".into(),
        name: "Op 1".into(),
        kind: SetupKind::Milling,
        machine: None,
        material: Some("aluminium".into()),
        wcs: Wcs {
            origin: WcsOrigin::StockBox { anchor: BoxAnchor { x: BoxSide::Center, y: BoxSide::Center, z: BoxSide::Max } },
            orientation: WcsOrientation::Model,
        },
        work_offset: 1,
        stock: Stock::RelativeBox { offsets: BoxOffsets { x_min: 10.0, x_max: 10.0, y_min: 10.0, y_max: 10.0, z_min: 0.0, z_max: 1.0 } },
        model_bodies: vec![],
        fixture_bodies: vec![],
        safe_heights: SafeHeights { clearance: 25.0, retract: 5.0 },
        operations: vec![],
    };
    setup.place(Bounds { min: p(0.0, 0.0, 0.0), max: p(100.0, 80.0, 20.0) }).unwrap()
}

/// A square of half its side `a` about the WCS's Z axis.
fn square(a: f64) -> Region2 {
    rectangle(Vec2 { x: -a, y: -a }, Vec2 { x: a, y: a })
}

/// How far (x, y) is from the square of half side `a`: 0 inside it.
fn from_square(x: f64, y: f64, a: f64) -> f64 {
    (x.abs() - a).max(0.0).hypot((y.abs() - a).max(0.0))
}

#[test]
fn the_levels_go_down_a_stepdown_at_a_time_and_stop_at_flat_faces() {
    // A 10 mm cutter: 5 mm a level from the stock's top (Z 0) to the part's bottom (Z -21), and a flat face at Z -1 with
    // 0.5 left on it: Z -0.5, -5, -10, -15, -20, -21.
    let levels = Rough3dOp::default().levels(&mill10(), &placed(), &[-1.0]).unwrap();
    assert_eq!(levels, vec![-0.5, -5.0, -10.0, -15.0, -20.0, -21.0]);
    // A flat face within a hundredth of a level is that level.
    let levels = Rough3dOp::default().levels(&mill10(), &placed(), &[-5.505]).unwrap();
    assert_eq!(levels.len(), 5, "{levels:?}");
    for bad in [Rough3dOp { leave: Some(-1.0), ..Rough3dOp::default() }, Rough3dOp { top: Some(f64::NAN), ..Rough3dOp::default() }] {
        assert!(bad.levels(&mill10(), &placed(), &[]).is_err(), "{bad:?}");
    }
    assert!(Rough3dOp { bottom: Some(5.0), ..Rough3dOp::default() }.levels(&mill10(), &placed(), &[]).is_err());
}

#[test]
fn each_level_is_cleared_round_its_walls_and_never_into_them() {
    // A boss widening as it goes down (half sides 20, 25 and 30 at Z -3, -6 and -9): at each level every cut keeps the
    // cutter's radius and the 0.5 left from that level's walls, and none goes below the lowest level.
    let levels = vec![(-3.0, vec![square(20.0)]), (-6.0, vec![square(25.0)]), (-9.0, vec![square(30.0)])];
    let done = Rough3dOp::default().toolpath(None, &mill10(), &placed(), None, &levels).unwrap();
    assert_eq!(done.levels, vec![-3.0, -6.0, -9.0]);
    let path = &done.pocketed.toolpath;
    let (mut at, mut cuts) = (path.start, 0);
    for m in &path.moves {
        let to = m.end(at);
        if matches!(m, Move::Linear { .. } | Move::Arc { .. }) {
            assert!(to.z >= -9.0 - 1e-9, "below the lowest level: {to:?}");
            for (z, a) in [(-3.0, 20.0), (-6.0, 25.0), (-9.0, 30.0)] {
                if (to.z - z).abs() < 1e-9 && (at.z - z).abs() < 1e-9 {
                    cuts += 1;
                    assert!(from_square(to.x, to.y, a) >= 5.5 - 1e-6, "into the walls at Z {z}: {to:?}");
                }
            }
        }
        at = to;
    }
    assert!(cuts > 10, "the levels are cut: {cuts}");
}

#[test]
fn a_level_with_nothing_to_clear_is_left_out_and_one_above_the_part_cleared_to_the_stocks_edge() {
    // Walls wider than the stock leave nothing at Z -9; a level with no walls (above the part) is cut across the stock to
    // its edge: a cut reaches the stock's sides (X ±60) within the cutter's radius.
    let levels = vec![(-3.0, Vec::new()), (-6.0, vec![square(20.0)]), (-9.0, vec![square(80.0)])];
    let done = Rough3dOp::default().toolpath(None, &mill10(), &placed(), None, &levels).unwrap();
    assert_eq!((done.levels.clone(), done.skipped.clone()), (vec![-3.0, -6.0], vec![-9.0]));
    let path = &done.pocketed.toolpath;
    let (mut at, mut widest) = (path.start, 0.0_f64);
    for m in &path.moves {
        let to = m.end(at);
        if matches!(m, Move::Linear { .. } | Move::Arc { .. }) && (to.z + 3.0).abs() < 1e-9 {
            widest = widest.max(to.x.abs());
        }
        at = to;
    }
    assert!(widest >= 60.0 - 1e-6, "to the stock's edge at Z -3: {widest}");
    // Nothing to rough at all is refused.
    assert!(Rough3dOp::default().toolpath(None, &mill10(), &placed(), None, &[(-3.0, vec![square(80.0)])]).is_err());
    assert!(Rough3dOp::default().toolpath(None, &mill10(), &placed(), None, &[]).is_err());
}
