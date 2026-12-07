use std::f64::consts::PI;

use super::*;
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

#[test]
fn a_shaft_is_roughed_in_equal_cuts_to_the_shoulder_then_along_its_profile() {
    // From radius 21 in cuts of 2 to the small diameter and its 0.2: X 19, 17, 15, 13 and 12.7, each stopping 0.1 before the
    // shoulder at Z -20; then along the profile at what is left, which takes the big step from 21 to 20.2.
    let r = TurnRoughOp::default().toolpath(None, &cnmg(), &placed(1.0), &stepped()).unwrap();
    let xs: Vec<f64> = r.passes.iter().map(|p| p.0).collect();
    assert_eq!(xs.len(), 5, "{:?}", r.passes);
    for (got, want) in xs.iter().zip([19.0, 17.0, 15.0, 13.0, 12.7]) {
        assert!(close(*got, want, 1e-9), "{xs:?}");
    }
    assert!(r.passes.iter().all(|p| close(p.1, -19.9, 1e-3)), "{:?}", r.passes);
    assert!(r.profile_pass && r.warnings.is_empty(), "{:?}", r.warnings);
    // The pass along the profile ends at the back, at the big diameter and its 0.2.
    let mut at = r.toolpath.start;
    let mut lowest_big = f64::INFINITY;
    for m in &r.toolpath.moves {
        let to = m.end(at);
        if matches!(m, Move::Linear { .. } | Move::Arc { .. }) && to.z < -20.5 {
            lowest_big = lowest_big.min(to.x);
        }
        at = to;
    }
    assert!(close(lowest_big, 20.2, 1e-6), "{lowest_big}");
    // It starts with the turret, feeds a revolution and the spindle at the tool's surface speed, under the top speed.
    let m = &r.toolpath.moves;
    assert_eq!((m[0], m[1]), (Move::ToolChange { tool: 5 }, Move::FeedPerRev { on: true }));
    assert_eq!(m[2], Move::SurfaceSpeed { speed: 200.0, top: 3000.0, direction: SpindleDirection::Clockwise });
    assert_eq!(m[3], Move::Coolant { mode: Coolant::Flood });
}

#[test]
fn a_roughings_rapids_stay_before_the_bar_or_back_out_along_z() {
    let r = TurnRoughOp::default().toolpath(None, &cnmg(), &placed(1.0), &stepped()).unwrap();
    let mut at = r.toolpath.start;
    for m in &r.toolpath.moves {
        let to = m.end(at);
        if let Move::Rapid { .. } = m {
            let before_the_bar = at.z >= 3.0 - 1e-9 && to.z >= 3.0 - 1e-9;
            let backing_out = to.z >= at.z - 1e-9 && (to.x >= at.x - 1e-9);
            assert!(before_the_bar || backing_out, "{at:?} -> {to:?}");
        }
        at = to;
    }
}

#[test]
fn the_profiles_arcs_turn_the_way_they_are_drawn() {
    // Each arc of the pass along the profile passes through the middle of the arc it was made from.
    let p = stepped();
    let path = crate::turn_profile::tip_path(&p, 25.4 / 32.0, 0.2, 0.1, -50.0).unwrap();
    let moves = path_moves(&path, 0.25);
    let mut from = Vec3 { x: path[0].start().y, y: 0.0, z: path[0].start().x };
    let mut arcs = 0;
    for (seg, m) in path.iter().zip(&moves) {
        if let Move::Arc { to, center, plane, direction, .. } = *m {
            let geom = ArcGeom::new(from, to, center, plane, direction).unwrap();
            let (mid, want) = (geom.point(0.5), seg.mid());
            assert!(close(mid.z, want.x, 1e-6) && close(mid.x, want.y, 1e-6), "{mid:?} against {want:?}");
            arcs += 1;
        }
        from = m.end(from);
    }
    assert!(arcs >= 2, "the corners round the front and the shoulder");
}

#[test]
fn a_fall_toward_the_chuck_is_said_and_not_followed_past_what_the_tool_can() {
    // A groove 3 deep and 5 wide in the Ø 40 behind the shoulder: the passes stop at the wall before it, and the pass along
    // the profile cannot follow its steep side (the CNMG in a 95° holder trails at 5°), so it goes over it at the level it
    // fell from and on along the Ø 40 and its 0.2 to the back.
    let grooved = grooved();
    let r = TurnRoughOp::default().toolpath(None, &cnmg(), &placed(1.0), &grooved).unwrap();
    assert!(r.warnings.iter().any(|w| w.text.contains("falls toward the chuck at Z -30.000") && w.text.contains("3.000 mm")), "{:?}", r.warnings);
    assert!(!r.warnings.iter().any(|w| w.text.contains("stops there")), "{:?}", r.warnings);
    assert!(r.notes.iter().any(|n| n.contains("goes over the fall")), "{:?}", r.notes);
    let (over_groove, behind) = lowest_cuts(&r.toolpath, (-34.0, -31.0), -36.0);
    assert!(over_groove >= 20.2 - 1e-6, "into the groove: {over_groove}");
    assert!(close(behind, 20.2, 1e-6), "the Ø 40 behind the groove: {behind}");
}

/// The lowest X of the cutting moves' ends between `span`'s two Zs, and behind `behind`.
fn lowest_cuts(path: &Toolpath, span: (f64, f64), behind: f64) -> (f64, f64) {
    let (mut at, mut over, mut back) = (path.start, f64::INFINITY, f64::INFINITY);
    for m in &path.moves {
        let to = m.end(at);
        if matches!(m, Move::Linear { .. } | Move::Arc { .. }) {
            // Along a cut, at its ends and in between.
            for k in 0..=16 {
                let t = f64::from(k) / 16.0;
                let (z, x) = (at.z + (to.z - at.z) * t, at.x + (to.x - at.x) * t);
                if z > span.0 && z < span.1 {
                    over = over.min(x);
                }
                if z < behind {
                    back = back.min(x);
                }
            }
        }
        at = to;
    }
    (over, back)
}

/// A groove 3 deep and 5 wide in the stepped shaft's Ø 40, Z -30 to -35.
fn grooved() -> TurnedProfile {
    turned_profile(&[ring(&[
        (0.0, -12.5),
        (0.0, 12.5),
        (-20.0, 12.5),
        (-20.0, 20.0),
        (-30.0, 20.0),
        (-30.0, 17.0),
        (-35.0, 17.0),
        (-35.0, 20.0),
        (-50.0, 20.0),
        (-50.0, -20.0),
        (-20.0, -20.0),
        (-20.0, -12.5),
    ])])
    .unwrap()
}

#[test]
fn rough_on_a_lathe_refuses_what_it_cannot_and_hostile_numbers() {
    for bad in [f64::NAN, f64::INFINITY, -1.0, 0.0] {
        let op = TurnRoughOp { depth: Some(bad), ..TurnRoughOp::default() };
        assert!(op.toolpath(None, &cnmg(), &placed(1.0), &stepped()).is_err(), "{bad}");
        let op = TurnRoughOp { stop_z: Some(f64::NAN), ..TurnRoughOp::default() };
        assert!(op.toolpath(None, &cnmg(), &placed(1.0), &stepped()).is_err());
    }
    // A boring bar, and a bar no bigger than the part.
    let mut bar = cnmg();
    if let Some(t) = bar.turning.as_mut() {
        t.side = TurningSide::Inside;
    }
    assert!(TurnRoughOp::default().toolpath(None, &bar, &placed(1.0), &stepped()).unwrap_err().to_string().contains("boring bar"));
    let tight = turned_profile(&[ring(&[(0.0, -21.0), (0.0, 21.0), (-50.0, 21.0), (-50.0, -21.0)])]).unwrap();
    assert!(TurnRoughOp::default().toolpath(None, &cnmg(), &placed(1.0), &tight).unwrap_err().to_string().contains("nothing to rough"));
    // A cut so fine it would take more passes than there may be.
    let fine = TurnRoughOp { depth: Some(1e-3), ..TurnRoughOp::default() };
    assert!(fine.toolpath(None, &cnmg(), &placed(1.0), &stepped()).unwrap_err().to_string().contains("more than"));
    let _ = (PI, Hand::Right, TurningKind::Insert);
}
