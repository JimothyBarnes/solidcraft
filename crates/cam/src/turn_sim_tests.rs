use super::*;
use crate::manufacture::{BoxAnchor, BoxSide, SafeHeights, Setup, SetupKind, Stock, Wcs, WcsOrientation, WcsOrigin};
use crate::placement::Bounds;
use crate::placement::Placement;
use crate::tool::Tool;
use crate::tool::{CuttingData, Holder, Overrides, ToolGeometry, ToolKind};
use crate::toolpath::Coolant;
use crate::toolpath::Move;
use crate::turn_face::TurnFaceOp;
use crate::turn_finish::TurnFinishOp;
use crate::turn_profile::turned_profile;
use crate::turn_rough::TurnRoughOp;
use crate::turning_tool::{Hand, Insert, InsertShape, TurningHolder, TurningKind, TurningSide, TurningTool};
use solidcraft_kernel_api::Loop2;
use solidcraft_kernel_api::{Seg2, Vec2, Vec3};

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

/// The bar of [`placed`]: Ø 42 from Z -60 to its front at Z 1 (the part's front at Z 0, 10 past the back at -50).
fn bar() -> TurnedStock {
    TurnedStock::bar(-60.0, 1.0, 21.0).unwrap()
}

fn run(stock: &mut TurnedStock, path: &Toolpath) -> Vec<TurnFinding> {
    let tool = cnmg();
    let (insert, holder) = envelopes(tool.turning.as_ref().unwrap(), stock);
    simulate(stock, path, &insert, &holder, false, stock.cell + 1e-6).unwrap()
}

#[test]
fn face_rough_and_finish_leave_the_shaft_as_drawn() {
    let p = stepped();
    let mut stock = bar();
    let tol = stock.cell + 1e-6;
    // Faced: nothing left past Z 0; the bar as it was behind it.
    let faced = TurnFaceOp::default().toolpath(None, &cnmg(), &placed(1.0)).unwrap();
    let found = run(&mut stock, &faced.toolpath);
    assert!(found.is_empty(), "{found:?}");
    assert_eq!(stock.radius_at(0.5), 0.0);
    assert!(close(stock.radius_at(-1.0), 21.0, 1e-9));
    // Roughed: the small diameter and its 0.2, the big and its 0.2, nothing below the profile.
    let rough = TurnRoughOp::default().toolpath(None, &cnmg(), &placed(1.0), &p).unwrap();
    let found = run(&mut stock, &rough.toolpath);
    assert!(found.is_empty(), "{found:?}");
    assert!(
        close(stock.radius_at(-10.0), 12.7, tol) && close(stock.radius_at(-35.0), 20.2, tol),
        "{} {}",
        stock.radius_at(-10.0),
        stock.radius_at(-35.0)
    );
    assert!(gouge(&stock, &p, tol).is_none());
    // Finished: as drawn, within a cell; nothing left over it but at the shoulder's corner the nose rounds.
    let finish = TurnFinishOp::default().toolpath(None, &cnmg(), &placed(1.0), &p).unwrap();
    let found = run(&mut stock, &finish.toolpath);
    assert!(found.is_empty(), "{found:?}");
    assert!(
        close(stock.radius_at(-10.0), 12.5, tol) && close(stock.radius_at(-35.0), 20.0, tol),
        "{} {}",
        stock.radius_at(-10.0),
        stock.radius_at(-35.0)
    );
    assert!(gouge(&stock, &p, tol).is_none(), "{:?}", gouge(&stock, &p, tol));
    let (_, most) = left(&stock, &p, -49.0).unwrap();
    assert!(most <= 25.4 / 32.0 + tol, "only the corner's round: {most}");
}

#[test]
fn a_rapid_through_the_bar_and_a_plunge_that_buries_the_holder_are_found() {
    let at = |x: f64, z: f64| Vec3 { x, y: 0.0, z };
    // From above the bar, a rapid straight in to X 10 at Z -10: through it.
    let through = Toolpath { start: at(23.0, 3.0), moves: vec![Move::Rapid { to: at(10.0, -10.0) }] };
    let mut stock = bar();
    let found = run(&mut stock, &through);
    assert_eq!(found.iter().map(|f| (f.kind, f.move_index)).collect::<Vec<_>>(), vec![(TurnFindingKind::RapidIntoBar, 0)]);
    // A plunge 16 mm into the bar at Z -30: the 95° holder's shank, 7.7 above the tip and 5 to 25 behind it, comes down on
    // bar the insert has not cut. (At Z -10 it would not: the insert clears what the shank passes over there, and the rest
    // of the shank is past the bar's end.)
    let plunge = Toolpath { start: at(23.0, 3.0), moves: vec![Move::Rapid { to: at(23.0, -30.0) }, Move::Linear { to: at(5.0, -30.0), feed: 0.1 }] };
    let mut stock = bar();
    let found = run(&mut stock, &plunge);
    assert_eq!(found.iter().map(|f| (f.kind, f.move_index)).collect::<Vec<_>>(), vec![(TurnFindingKind::HolderInBar, 1)]);
    // A pass below the profile is a gouge.
    let deep = Toolpath { start: at(23.0, 3.0), moves: vec![Move::Rapid { to: at(11.0, 3.0) }, Move::Linear { to: at(11.0, -5.0), feed: 0.25 }] };
    let mut stock = bar();
    run(&mut stock, &deep);
    let (where_, depth) = gouge(&stock, &stepped(), stock.cell).unwrap();
    assert!(close(depth, 1.5, stock.cell) && where_.z > -5.5, "{where_:?} {depth}");
}

#[test]
fn a_bar_needs_a_length_and_a_radius() {
    for (lo, hi, r) in [(0.0, 0.0, 10.0), (0.0, 10.0, 0.0), (f64::NAN, 10.0, 10.0), (0.0, f64::INFINITY, 10.0), (0.0, 10.0, -1.0)] {
        assert!(TurnedStock::bar(lo, hi, r).is_err(), "{lo} {hi} {r}");
    }
    // A long bar has longer cells, never more than the most.
    let long = TurnedStock::bar(0.0, 100_000.0, 10.0).unwrap();
    assert!(long.radius.len() <= MAX_TURN_CELLS + 1 && long.cell > TURN_CELL);
}

#[test]
fn a_drill_on_the_axis_opens_the_bars_hole_and_is_found_where_it_should_not_go() {
    // Decision 0083: a Ø 10 drill with a 118° point, its tip from Z 2 to Z -20 along the axis: the bar's hole is 5 along it,
    // the point's cone below: 5 / tan 59° = 3.004 long, so at Z -18.5 the hole is (20 - 18.5) tan 59° = 2.496. Sent there at
    // the rapid rate it is found coming into the bar. The part's Ø 10 hole 20 deep: nothing cut past it; a Ø 12 drill is.
    let mut stock = TurnedStock::bar(-60.0, 1.0, 21.0).unwrap();
    let (body, shank) = Envelope::drill(10.0, 118f64.to_radians(), 40.0, 10.0, 80.0, stock.cell);
    let path = Toolpath {
        start: p(0.0, 0.0, 2.0),
        moves: vec![Move::FeedPerRev { on: true }, Move::Linear { to: p(0.0, 0.0, -20.0), feed: 0.2 }, Move::Rapid { to: p(0.0, 0.0, 2.0) }],
    };
    let tol = stock.cell + 1e-6;
    let found = simulate(&mut stock, &path, &body, &shank, true, tol).unwrap();
    assert!(found.is_empty(), "{found:?}");
    let k = |z: f64| ((z - stock.z0) / stock.cell) as usize;
    assert!((stock.inner[k(-10.0)] - 5.0).abs() < 1e-9 && (stock.radius[k(-10.0)] - 21.0).abs() < 1e-9);
    assert!((stock.inner[k(-18.5)] - 1.5 * 59f64.to_radians().tan()).abs() < 0.05, "{}", stock.inner[k(-18.5)]);
    assert_eq!(stock.inner[k(-25.0)], 0.0);
    let blind = crate::turn_profile::turned_profile(&[ring(&[
        (0.0, -20.0),
        (0.0, -5.0),
        (-20.0, -5.0),
        (-20.0, 5.0),
        (0.0, 5.0),
        (0.0, 20.0),
        (-50.0, 20.0),
        (-50.0, -20.0),
    ])])
    .unwrap();
    // (The bar is not yet turned to Ø 40: what is left is over the outside, not in the hole.)
    assert!(gouge(&stock, &blind, tol).is_none());
    // A rapid down the hole the drill made is free; one deeper, into the solid, is found.
    let mut again = stock.clone();
    let rapid = Toolpath { start: p(0.0, 0.0, 2.0), moves: vec![Move::Rapid { to: p(0.0, 0.0, -10.0) }, Move::Rapid { to: p(0.0, 0.0, -24.0) }] };
    let found = simulate(&mut again, &rapid, &body, &shank, true, tol).unwrap();
    assert!(found.len() == 1 && found[0].move_index == 1 && found[0].kind == TurnFindingKind::RapidIntoBar, "{found:?}");
    let mut big = TurnedStock::bar(-60.0, 1.0, 21.0).unwrap();
    let (body12, shank12) = Envelope::drill(12.0, 118f64.to_radians(), 40.0, 12.0, 80.0, big.cell);
    simulate(&mut big, &path, &body12, &shank12, true, tol).unwrap();
    let (_, depth) = gouge(&big, &blind, tol).unwrap();
    assert!((depth - 1.0).abs() < 1e-6, "{depth}");
}
