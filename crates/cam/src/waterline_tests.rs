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
/// stock is X ±60, Y ±50, Z -21 to 0, and the part Z -21 to -1.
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

/// The square of half side `a` about the WCS's Z axis, counter-clockwise.
fn square(a: f64) -> Loop2 {
    let q = [Vec2 { x: -a, y: -a }, Vec2 { x: a, y: -a }, Vec2 { x: a, y: a }, Vec2 { x: -a, y: a }];
    Loop2 { segs: (0..4).map(|k| Seg2::Line { a: q[k], b: q[(k + 1) % 4] }).collect() }
}

fn block(a: f64) -> Region2 {
    Region2 { outer: square(a), holes: Vec::new() }
}

/// How far (x, y) is from the square of half side `a`, outside it: 0 inside.
fn from_square(x: f64, y: f64, a: f64) -> f64 {
    (x.abs() - a).max(0.0).hypot((y.abs() - a).max(0.0))
}

/// Every cutting move's end at the height `z`, with where it came from.
fn cuts_at(path: &Toolpath, z: f64) -> Vec<(Vec3, Vec3)> {
    let (mut at, mut out) = (path.start, Vec::new());
    for m in &path.moves {
        let to = m.end(at);
        if matches!(m, Move::Linear { .. } | Move::Arc { .. }) && (to.z - z).abs() < 1e-9 && (at.z - z).abs() < 1e-9 {
            out.push((at, to));
        }
        at = to;
    }
    out
}

#[test]
fn the_levels_go_down_a_stepdown_at_a_time_from_the_parts_top_and_stop_at_flat_faces() {
    // From the part's top (Z -1) to its bottom (Z -21) half a millimetre at a time: 40 levels, the first Z -1.5, the last
    // Z -21; a flat face on one of them is that one. 2 mm apart: Z -3, -5, ..., -21 and the flat face at Z -10 between.
    let levels = WaterlineOp::default().levels(&mill10(), &placed(), &[-11.0]).unwrap();
    assert_eq!((levels.len(), levels[0], levels[39]), (40, -1.5, -21.0), "{levels:?}");
    let two = WaterlineOp { stepdown: Some(2.0), ..WaterlineOp::default() };
    let levels = two.levels(&mill10(), &placed(), &[-10.0]).unwrap();
    assert_eq!(levels, vec![-3.0, -5.0, -7.0, -9.0, -10.0, -11.0, -13.0, -15.0, -17.0, -19.0, -21.0]);
    // Stock left on the floors lifts a flat face's level by it.
    let left = WaterlineOp { stepdown: Some(2.0), leave: Some(0.25), ..WaterlineOp::default() };
    assert!(left.levels(&mill10(), &placed(), &[-10.0]).unwrap().contains(&-9.75));
    for bad in [
        WaterlineOp { stepdown: Some(0.0), ..WaterlineOp::default() },
        WaterlineOp { stepdown: Some(f64::NAN), ..WaterlineOp::default() },
        WaterlineOp { leave: Some(-1.0), ..WaterlineOp::default() },
        WaterlineOp { top: Some(f64::INFINITY), ..WaterlineOp::default() },
        WaterlineOp { lead: Some(-0.1), ..WaterlineOp::default() },
        WaterlineOp { bottom: Some(5.0), ..WaterlineOp::default() },
        WaterlineOp { stepdown: Some(1e-9), ..WaterlineOp::default() },
    ] {
        assert!(bad.levels(&mill10(), &placed(), &[]).is_err(), "{bad:?}");
    }
}

#[test]
fn each_level_is_cut_once_round_the_wall_at_the_tools_radius_and_never_into_it() {
    // A boss widening as it goes down (half sides 20 and 25 at Z -3 and -6): at each level every cut keeps the cutter's
    // radius from that level's walls and the round touches them (the nearest cut is the radius off, 5 mm); where the tool
    // goes down it is in the air beside every level's walls above.
    let levels = vec![(-3.0, vec![block(20.0)]), (-6.0, vec![block(25.0)])];
    let done = WaterlineOp::default().toolpath(None, &mill10(), &placed(), None, &levels).unwrap();
    assert_eq!((done.levels.clone(), done.rounds), (vec![-3.0, -6.0], 2));
    for (z, a) in [(-3.0, 20.0), (-6.0, 25.0)] {
        let cuts = cuts_at(&done.toolpath, z);
        assert!(cuts.len() > 4, "Z {z}: {}", cuts.len());
        let nearest = cuts.iter().map(|(_, to)| from_square(to.x, to.y, a)).fold(f64::INFINITY, f64::min);
        assert!((nearest - 5.0).abs() < 1e-6, "Z {z}: the round is {nearest} from the wall, not the radius");
    }
    let (mut at, mut downs) = (done.toolpath.start, 0);
    for m in &done.toolpath.moves {
        let to = m.end(at);
        if let Move::Linear { .. } = m
            && to.z < at.z - 1e-9
        {
            downs += 1;
            for (z, a) in [(-3.0, 20.0), (-6.0, 25.0)] {
                if to.z <= z + 1e-9 {
                    assert!(from_square(to.x, to.y, a) >= 5.0 - 1e-6, "down into the wall at Z {z}: {to:?}");
                }
            }
        }
        at = to;
    }
    assert_eq!(downs, 2, "down once a round");
}

#[test]
fn climb_goes_round_a_boss_clockwise_and_conventional_the_other_way() {
    // With a clockwise spindle, climb keeps the wall on the tool's right: clockwise round a boss (the area its cuts sweep
    // is negative), conventional counter-clockwise.
    let levels = vec![(-3.0, vec![block(20.0)])];
    let swept = |direction: CutDirection| {
        let done = WaterlineOp { direction, ..WaterlineOp::default() }.toolpath(None, &mill10(), &placed(), None, &levels).unwrap();
        cuts_at(&done.toolpath, -3.0).iter().map(|(a, b)| 0.5 * (a.x * b.y - b.x * a.y)).sum::<f64>()
    };
    let (climb, conventional) = (swept(CutDirection::Climb), swept(CutDirection::Conventional));
    assert!(climb < -1000.0 && conventional > 1000.0, "climb {climb}, conventional {conventional}");
}

#[test]
fn a_hollow_is_cut_round_its_inside_and_the_stock_left_keeps_the_tool_off() {
    // A ring: half side 30 outside, a hollow of half side 12 in it. At its level the tool goes round the outside (5 mm off)
    // and round the inside of the hollow (5 mm in from its walls: X and Y within ±7): two rounds. With 0.5 left on the walls,
    // both are half a millimetre further off.
    let ring = Region2 { outer: square(30.0), holes: vec![square(12.0).reversed()] };
    let inside = |x: f64, y: f64| x.abs().max(y.abs()) < 12.0;
    for (leave, off) in [(None, 5.0), (Some(0.5), 5.5)] {
        let op = WaterlineOp { leave, ..WaterlineOp::default() };
        let done = op.toolpath(None, &mill10(), &placed(), None, &[(-4.0, vec![ring.clone()])]).unwrap();
        assert_eq!(done.rounds, 2);
        let cuts = cuts_at(&done.toolpath, -4.0);
        let (ins, outs): (Vec<Vec3>, Vec<Vec3>) = cuts.iter().map(|(_, to)| *to).partition(|to| inside(to.x, to.y));
        let wall_in = ins.iter().map(|to| 12.0 - to.x.abs().max(to.y.abs())).fold(f64::INFINITY, f64::min);
        let wall_out = outs.iter().map(|to| from_square(to.x, to.y, 30.0)).fold(f64::INFINITY, f64::min);
        assert!((wall_in - off).abs() < 1e-6 && (wall_out - off).abs() < 1e-6, "{leave:?}: inside {wall_in}, outside {wall_out}");
    }
}

#[test]
fn a_level_with_no_wall_the_tool_reaches_is_left_out_and_none_at_all_refused() {
    // Above the part (nothing stands there) and where the part is wider than the stock there is no wall to finish.
    let levels = vec![(-2.0, Vec::new()), (-3.0, vec![block(20.0)]), (-4.0, vec![block(90.0)])];
    let done = WaterlineOp::default().toolpath(None, &mill10(), &placed(), None, &levels).unwrap();
    assert_eq!((done.levels.clone(), done.skipped.clone()), (vec![-3.0], vec![-2.0, -4.0]));
    assert!(WaterlineOp::default().toolpath(None, &mill10(), &placed(), None, &[(-2.0, Vec::new())]).is_err());
    assert!(WaterlineOp::default().toolpath(None, &mill10(), &placed(), None, &[]).is_err());
}

#[test]
fn a_ball_is_cut_as_a_flat_end_mill_would_be_and_said() {
    let mut ball = mill10();
    ball.kind = ToolKind::BallEndMill;
    ball.geometry.corner_radius = 5.0;
    let done = WaterlineOp::default().toolpath(None, &ball, &placed(), None, &[(-3.0, vec![block(20.0)])]).unwrap();
    assert!(done.notes.iter().any(|n| n.contains("as a flat end mill would be")), "{:?}", done.notes);
    // A drill is not made to cut sideways: said.
    let mut drill = mill10();
    drill.kind = ToolKind::Drill;
    let done = WaterlineOp::default().toolpath(None, &drill, &placed(), None, &[(-3.0, vec![block(20.0)])]).unwrap();
    assert!(!done.warnings.is_empty());
}
