use std::f64::consts::PI;

use super::*;
use crate::manufacture::{BoxAnchor, BoxOffsets, BoxSide, SafeHeights, Setup, SetupKind, Stock, Wcs, WcsOrientation, WcsOrigin};
use crate::placement::Bounds;
use crate::sim::Simulation;
use crate::tool::{CuttingData, Holder, Overrides, ToolGeometry};
use crate::toolpath::{ArcDirection, Plane};
use crate::warning::testing::{KINDS, of_kind};
use solidcraft_kernel_api::Seg2;

fn p(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

fn q(x: f64, y: f64) -> Vec2 {
    Vec2 { x, y }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

/// Tool 7: a 10 mm, 4-flute chamfer mill, 90 degrees at its point, with 10 mm of flutes and data
/// for aluminium: 100 m/min and 0.05 mm a tooth, plunging at half.
fn chamfer10() -> Tool {
    Tool {
        id: None,
        number: 7,
        name: "10 mm 90 degree chamfer mill".into(),
        kind: ToolKind::ChamferMill,
        geometry: ToolGeometry {
            diameter: 10.0,
            corner_radius: 0.0,
            flute_length: 10.0,
            shoulder_length: 0.0,
            overall_length: 60.0,
            shank_diameter: 10.0,
            tip_angle: 0.5 * PI,
            tip_diameter: 0.0,
            thread_pitch: 0.0,
        },
        flutes: 4,
        holder: Holder { stick_out: 30.0, segments: vec![] },
        length_offset: 7,
        diameter_offset: 7,
        coolant: Coolant::Flood,
        cutting_data: vec![CuttingData { material: "aluminium".into(), surface_speed: 100.0, chip_load: 0.05, plunge_factor: 0.5, ramp_factor: 0.5 }],
        overrides: Overrides::default(),
        turning: None,
    }
}

/// The 60 x 40 x 20 block faced already: the stock is 1 mm bigger all round and no higher. In
/// the WCS (the middle of the stock's top) the block is X -30 to 30, Y -20 to 20, its top at Z 0.
fn faced_block() -> Placement {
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
        stock: Stock::RelativeBox { offsets: BoxOffsets { x_min: 1.0, x_max: 1.0, y_min: 1.0, y_max: 1.0, z_min: 0.0, z_max: 0.0 } },
        model_bodies: vec![],
        fixture_bodies: vec![],
        safe_heights: SafeHeights { clearance: 25.0, retract: 5.0 },
        operations: vec![],
    };
    setup.place(Bounds { min: p(0.0, 0.0, 0.0), max: p(60.0, 40.0, 20.0) }).unwrap()
}

fn block_outline() -> Loop2 {
    let corners = [(-30.0, -20.0), (30.0, -20.0), (30.0, 20.0), (-30.0, 20.0)];
    Loop2 { segs: (0..4).map(|i| Seg2::Line { a: q(corners[i].0, corners[i].1), b: q(corners[(i + 1) % 4].0, corners[(i + 1) % 4].1) }).collect() }
}

fn chamfered(op: &ChamferOp, tool: &Tool) -> Result<Chamfered> {
    op.toolpath(None, tool, &faced_block(), Some("aluminium"), &[block_outline()])
}

fn same_moves(got: &[Move], want: &[Move]) -> bool {
    let near = |a: Vec3, b: Vec3| (a.x - b.x).abs() <= 1e-9 && (a.y - b.y).abs() <= 1e-9 && (a.z - b.z).abs() <= 1e-9;
    got.len() == want.len()
        && got.iter().zip(want).all(|(g, w)| match (*g, *w) {
            (Move::Rapid { to: a }, Move::Rapid { to: b }) => near(a, b),
            (Move::Linear { to: a, feed: f }, Move::Linear { to: b, feed: h }) => near(a, b) && close(f, h),
            (Move::Arc { to: a, center: c, plane: m, direction: d, feed: f }, Move::Arc { to: b, center: e, plane: n, direction: o, feed: h }) => {
                near(a, b) && near(c, e) && m == n && d == o && close(f, h)
            }
            (a, b) => a == b,
        })
}

#[test]
fn a_chamfer_goes_once_round_the_wall_below_the_edge_and_outside_it() {
    // Half a millimetre of chamfer with a 90 degree tool: it goes 0.5 down the wall, the tip is
    // 1 below that (Z -1.5 under the block's top at 0), and at 45 degrees the axis is then 1
    // outside the wall: the centre goes round at X ±31 and Y ±21, the corners arcs of 1 about
    // the block's own. The arcs on and off are 1 too (the chamfer and half a millimetre, which
    // here is also a tenth of the tool): down at (1, -22), on to the wall at the middle of the
    // front, clockwise round, and off to (-1, -22).
    let d = chamfered(&ChamferOp::default(), &chamfer10()).unwrap();
    assert_eq!((d.top, d.z, d.width, d.leg, d.offset), (0.0, -1.5, 0.5, 0.5, 1.0));
    assert_eq!((d.entries.clone(), d.leads.clone()), (vec![[1.0, -22.0]], vec![1.0]));
    assert!(close(d.round, 200.0 + 2.0 * PI), "{}", d.round);
    assert_eq!(ChamferOp::default().wall_height(&chamfer10(), &faced_block()).unwrap(), -0.5);
    // 100 m/min on its 10 mm, and its own 0.05 mm a tooth on four teeth: nothing is added for
    // the chip a narrow cut thins.
    let rpm = 100_000.0 / (10.0 * PI);
    let feed = 0.05 * 4.0 * rpm;
    assert!(close(d.rpm, rpm) && close(d.feed, feed) && close(d.plunge_feed, 0.5 * feed), "{} {} {}", d.rpm, d.feed, d.plunge_feed);
    let z = -1.5;
    let arc = |x: f64, y: f64, cx: f64, cy: f64, direction: ArcDirection| Move::Arc {
        to: p(x, y, z),
        center: p(cx, cy, z),
        plane: Plane::Xy,
        direction,
        feed: d.feed,
    };
    let line = |x: f64, y: f64| Move::Linear { to: p(x, y, z), feed: d.feed };
    let (on, round) = (ArcDirection::CounterClockwise, ArcDirection::Clockwise);
    let want = vec![
        Move::ToolChange { tool: 7 },
        Move::Spindle { rpm: d.rpm, direction: SpindleDirection::Clockwise },
        Move::Coolant { mode: Coolant::Flood },
        Move::Rapid { to: p(1.0, -22.0, 25.0) },
        Move::Rapid { to: p(1.0, -22.0, 5.0) },
        Move::Linear { to: p(1.0, -22.0, z), feed: d.plunge_feed },
        arc(0.0, -21.0, 0.0, -22.0, on),
        line(-30.0, -21.0),
        arc(-31.0, -20.0, -30.0, -20.0, round),
        line(-31.0, 20.0),
        arc(-30.0, 21.0, -30.0, 20.0, round),
        line(30.0, 21.0),
        arc(31.0, 20.0, 30.0, 20.0, round),
        line(31.0, -20.0),
        arc(30.0, -21.0, 30.0, -20.0, round),
        line(0.0, -21.0),
        arc(-1.0, -22.0, 0.0, -22.0, on),
        Move::Rapid { to: p(-1.0, -22.0, 5.0) },
        Move::Rapid { to: p(-1.0, -22.0, 25.0) },
        Move::Coolant { mode: Coolant::Off },
        Move::SpindleStop,
    ];
    assert!(same_moves(&d.toolpath.moves, &want), "{:#?}", d.toolpath.moves);
    // Conventional goes the other way round: down at (-1, -22).
    let d = chamfered(&ChamferOp { direction: CutDirection::Conventional, ..ChamferOp::default() }, &chamfer10()).unwrap();
    assert_eq!(d.entries, vec![[-1.0, -22.0]]);
}

#[test]
fn the_tools_angle_and_tip_and_the_numbers_given_place_the_cut() {
    // A 60 degree tool with a 2 mm flat at its tip, a chamfer 1 wide, the tip half a millimetre
    // below it: 30 degrees from the axis, so the chamfer goes sqrt(3) down the wall, and the
    // axis is the flat's 1 and 0.5 tan 30 outside it.
    let pointed = {
        let mut t = chamfer10();
        (t.geometry.tip_angle, t.geometry.tip_diameter) = (PI / 3.0, 2.0);
        t
    };
    let op = ChamferOp { width: Some(1.0), tip_below: Some(0.5), top: Some(-2.0), ..ChamferOp::default() };
    let d = chamfered(&op, &pointed).unwrap();
    let slope = (PI / 6.0).tan();
    assert!(close(d.leg, 3.0_f64.sqrt()) && close(d.offset, 1.0 + 0.5 * slope) && close(d.z, -2.0 - 3.0_f64.sqrt() - 0.5), "{d:?}");
    assert!(close(op.wall_height(&pointed, &faced_block()).unwrap(), -2.0 - 3.0_f64.sqrt()));
    // The arcs on and off: the chamfer's 1 and half a millimetre, more than a tenth of the tool.
    assert_eq!(d.leads, vec![1.5]);
    // A spot drill chamfers too; an end mill does not.
    let spot = {
        let mut t = chamfer10();
        t.kind = ToolKind::SpotDrill;
        t
    };
    assert_eq!(chamfered(&ChamferOp::default(), &spot).unwrap().offset, 1.0);
    // Speed and feed typed in are used as they are; no arcs when none are asked for.
    let d = chamfered(&ChamferOp { rpm: Some(4000.0), feed: Some(300.0), lead: Some(0.0), ..ChamferOp::default() }, &chamfer10()).unwrap();
    assert_eq!((d.rpm, d.feed, d.plunge_feed, d.leads.clone(), d.entries.clone()), (4000.0, 300.0, 150.0, vec![0.0], vec![[0.0, -21.0]]));
    assert!(d.notes.is_empty(), "{:?}", d.notes);
}

/// The faced block's stock in cells of 0.1 mm with the block as the part: its top at Z 0 where
/// the block is, nothing elsewhere.
fn block_in_stock() -> Simulation {
    let sim = Simulation::new(Bounds { min: p(-31.0, -21.0, -20.0), max: p(31.0, 21.0, 0.0) }, 0.1, 0.01).unwrap();
    let f = sim.stock.clone();
    let part = (0..f.nx * f.ny)
        .map(|k| {
            let c = f.centre(k % f.nx, k / f.nx);
            if c.x.abs() < 30.0 && c.y.abs() < 20.0 { 0.0 } else { -21.0 }
        })
        .collect();
    sim.with_part(part).unwrap()
}

#[test]
fn the_simulation_finds_the_chamfer_where_it_was_meant() {
    let d = chamfered(&ChamferOp::default(), &chamfer10()).unwrap();
    // Meant to cut the chamfer's half millimetre into the sharp edge the model has: no gouge.
    let mut sim = block_in_stock();
    let cut = sim.cut_meant(0, &d.toolpath, &chamfer10(), &d.into_part()).unwrap();
    assert_eq!((cut.gouges, cut.rapid_hits), (0, 0));
    // Along the front wall (Y -20) the stock rises at 45 degrees from 0.5 below the top at the
    // wall to the top 0.5 in: over each cell's own centre, exactly.
    let f = sim.stock.clone();
    let height = |x: f64, y: f64| f.at(((x - f.x) / f.dx - 0.5).round() as usize, ((y - f.y) / f.dy - 0.5).round() as usize).unwrap();
    for (k, inside) in [0.05, 0.15, 0.25, 0.35, 0.45].into_iter().enumerate() {
        let want = -0.5 + inside;
        assert!((height(10.05, -20.0 + inside) - want).abs() < 1e-9, "cell {k}: {} and {want}", height(10.05, -20.0 + inside));
        assert!((height(-30.0 + inside, 5.05) - want).abs() < 1e-9, "the left wall, cell {k}");
    }
    assert_eq!((height(10.05, -19.45), height(0.05, 0.05)), (0.0, 0.0), "past the chamfer the top is as it was");
    // The part is taken to be what the chamfer left: nothing stands above it, nothing is below.
    let part = sim.part().unwrap();
    assert!(f.heights.iter().zip(part).all(|(stock, part)| *part <= -20.0 || (stock - part).abs() < 1e-9));
    // Round a corner the chamfer follows the tool's arc about the block's corner: 0.5 down at
    // the corner itself, by a cell's width or so.
    assert!((height(29.95, -19.95) + 0.5).abs() < 0.1, "{}", height(29.95, -19.95));
    // Cut without saying it was meant, the same toolpath cuts into the part: every move along
    // the wall, 0.45 deep at the cell nearest it.
    let mut plain = block_in_stock();
    let cut = plain.cut(0, &d.toolpath, &chamfer10()).unwrap();
    assert!(cut.gouges >= 8, "{}", cut.gouges);
    assert!(
        plain.gouges.iter().all(|g| g.depth <= 0.5 + 1e-9) && plain.gouges.iter().any(|g| (g.depth - 0.45).abs() < 1e-9),
        "{:?}",
        plain.gouges.first()
    );
    // A chamfer cut deeper than it says it means to is still found: the same path 1 mm lower.
    let lower = |by: f64| Toolpath {
        start: d.toolpath.start,
        moves: d
            .toolpath
            .moves
            .iter()
            .map(|m| match *m {
                Move::Linear { to, feed } if to.z < 0.0 => Move::Linear { to: p(to.x, to.y, to.z - by), feed },
                Move::Arc { to, center, plane, direction, feed } => {
                    Move::Arc { to: p(to.x, to.y, to.z - by), center: p(center.x, center.y, center.z - by), plane, direction, feed }
                }
                other => other,
            })
            .collect(),
    };
    let mut deep = block_in_stock();
    assert!(deep.cut_into(0, &lower(1.0), &chamfer10(), d.leg).unwrap().gouges > 0);
    assert!(deep.cut_into(0, &lower(1.0), &chamfer10(), -1.0).is_err() && deep.cut_into(0, &lower(1.0), &chamfer10(), f64::NAN).is_err());
    // What is meant is measured from the model, not from what a pass before left: the chamfer
    // cut as meant and then again 0.3 lower is 0.8 into the edge where 0.5 was meant. The cells
    // within 0.29 of the wall are below what was meant, each 0.3 below what the first pass left.
    let mut twice = block_in_stock();
    assert_eq!(twice.cut_meant(0, &d.toolpath, &chamfer10(), &d.into_part()).unwrap().gouges, 0);
    let again = twice.cut_into(1, &lower(0.3), &chamfer10(), d.leg).unwrap();
    assert!(again.gouges >= 8, "{}", again.gouges);
    // (Along the wall exactly 0.3; on the arcs on and off it, where the tool is a hair further
    // out, a hair less.)
    assert!(twice.gouges.iter().all(|g| g.operation == 1 && g.depth > 0.25 && g.depth <= 0.3 + 1e-9), "{:?}", twice.gouges);
    assert!(twice.gouges.iter().filter(|g| (g.depth - 0.3).abs() < 1e-9).count() >= 4);
    let f = twice.stock.clone();
    let cell = |x: f64, y: f64| ((y - f.y) / f.dy - 0.5).round() as usize * f.nx + ((x - f.x) / f.dx - 0.5).round() as usize;
    let (model, part) = (twice.model().unwrap(), twice.part().unwrap());
    // The model is as it was given; the part as meant is what the first pass left where the
    // second went too far (0.45 down at the cell by the wall), and what the second left where
    // it did not (0.35 in: 0.15 down, then 0.45).
    assert_eq!((model[cell(10.05, -19.95)], model[cell(10.05, -19.65)]), (0.0, 0.0));
    assert!((part[cell(10.05, -19.95)] + 0.45).abs() < 1e-9 && (part[cell(10.05, -19.65)] + 0.45).abs() < 1e-9);
    assert!((f.heights[cell(10.05, -19.95)] + 0.75).abs() < 1e-9, "the stock is cut all the same");
    // What is cut afterwards is judged against the part as it was meant: a flat tool passing
    // 0.2 below the top over the chamfered edge alone (its side 0.3 inside the wall) cuts air,
    // where on the sharp edge it would have cut into the part.
    let pass = Toolpath { start: p(-10.0, -24.7, -0.2), moves: vec![Move::Linear { to: p(10.0, -24.7, -0.2), feed: 500.0 }] };
    let flat = Tool { kind: ToolKind::FlatEndMill, ..chamfer10() };
    let mut after = block_in_stock();
    after.cut_meant(0, &d.toolpath, &chamfer10(), &d.into_part()).unwrap();
    let cut = after.cut(1, &pass, &flat).unwrap();
    assert_eq!((cut.gouges, cut.removed), (0, 0.0));
    let sharp = block_in_stock().cut(0, &pass, &flat).unwrap();
    assert_eq!(sharp.gouges, 1);
}

#[test]
fn a_cut_as_deep_as_the_chamfer_is_meant_at_the_edges_it_breaks_alone() {
    let d = chamfered(&ChamferOp { tip_below: Some(0.5), ..ChamferOp::default() }, &chamfer10()).unwrap();
    assert!(close(d.offset, 0.5) && close(d.leg, 0.5) && close(d.z, -1.0), "{} {} {}", d.offset, d.leg, d.z);
    // Across the air from one long side of the block (the one the arcs on and off are not at) something else stands:
    // up to `z`, 1.2 from the block. The tool's axis is 0.7 from it, where its side is 0.3 below the block's top.
    let side = if d.entries[0][1] > 0.0 { -1.0 } else { 1.0 };
    let beside = |z: f64| {
        let sim = Simulation::new(Bounds { min: p(-36.0, -26.0, -20.0), max: p(36.0, 26.0, 1.0) }, 0.1, 0.01).unwrap();
        let f = sim.stock.clone();
        let part = (0..f.nx * f.ny).map(|k| match f.centre(k % f.nx, k / f.nx) {
            c if c.x.abs() < 30.0 && c.y.abs() < 20.0 => 0.0,
            c if c.x.abs() < 30.0 && side * c.y > 21.2 && side * c.y < 25.0 => z,
            _ => -21.0,
        });
        sim.with_part(part.collect()).unwrap()
    };
    // Its edge at the block's height, a little higher and a little lower: 0.3 to 0.35, and 0.15, of it are cut off,
    // which is less than the chamfer's half millimetre, and is not meant. Lower than the tool's side there nothing is.
    for (z, depth) in [(0.0, Some(0.25)), (0.05, Some(0.3)), (-0.1, Some(0.15)), (-0.35, None), (-5.0, None)] {
        let mut sim = beside(z);
        let cut = sim.cut_meant(0, &d.toolpath, &chamfer10(), &d.into_part()).unwrap();
        assert_eq!(cut.gouges > 0, depth.is_some(), "up to {z}: {:?}", sim.gouges);
        // The first cell's middle is 0.05 in from its side.
        let deepest = sim.gouges.iter().map(|g| g.depth).fold(0.0, f64::max);
        assert!(depth.is_none_or(|depth| (deepest - depth).abs() < 1e-6), "up to {z}: {deepest}");
        // It is cut all the same, and where that was meant anywhere nothing was said.
        let mut anywhere = beside(z);
        assert_eq!(anywhere.cut_into(0, &d.toolpath, &chamfer10(), d.leg).unwrap().gouges, 0, "up to {z}");
        assert_eq!(anywhere.stock, sim.stock);
    }
    // Nor is it meant further from the edge than the chamfer is wide, where the block is at the edge's height and on the
    // part's side of it: 20, 3 and 1 in from the block's long side.
    for y in [0.0, 17.0, 19.0] {
        let at = |x: f64| p(x, y, -0.3);
        let moves = vec![Move::Linear { to: at(-10.0), feed: 100.0 }, Move::Linear { to: at(10.0), feed: 100.0 }];
        let across = Toolpath { start: p(-10.0, y, 5.0), moves };
        assert!(block_in_stock().cut_meant(0, &across, &chamfer10(), &d.into_part()).unwrap().gouges > 0, "at Y {y}");
        assert_eq!(block_in_stock().cut_into(0, &across, &chamfer10(), d.leg).unwrap().gouges, 0, "at Y {y}");
    }
    // Nor into what is taller than the edge, though all of it is nearer than that: a rib 0.2 tall from 0.3 to 0.5 in. Over
    // the first cell of it the tool's side is 0.15 below the edge.
    let ribbed = || {
        let sim = Simulation::new(Bounds { min: p(-36.0, -26.0, -20.0), max: p(36.0, 26.0, 1.0) }, 0.1, 0.01).unwrap();
        let f = sim.stock.clone();
        let part = (0..f.nx * f.ny).map(|k| {
            let c = f.centre(k % f.nx, k / f.nx);
            match (30.0 - c.x.abs()).min(20.0 - c.y.abs()) {
                inside if inside < 0.0 => -21.0,
                inside if inside > 0.3 && inside < 0.5 => 0.2,
                _ => 0.0,
            }
        });
        sim.with_part(part.collect()).unwrap()
    };
    let mut sim = ribbed();
    assert!(sim.cut_meant(0, &d.toolpath, &chamfer10(), &d.into_part()).unwrap().gouges > 0);
    let deepest = sim.gouges.iter().map(|g| g.depth).fold(0.0, f64::max);
    assert!((deepest - 0.35).abs() < 1e-6, "{deepest}: {:?}", sim.gouges);
    assert_eq!(ribbed().cut_into(0, &d.toolpath, &chamfer10(), d.leg).unwrap().gouges, 0);
    // With its tip at the chamfer's lower edge the tool's axis goes along the wall itself: 0.2 across the air its side is
    // 0.3 below the top. What stands there is nearer than the chamfer is wide, and at the edge's height.
    let d = chamfered(&ChamferOp { tip_below: Some(0.0), ..ChamferOp::default() }, &chamfer10()).unwrap();
    assert!(close(d.offset, 0.0) && close(d.z, -0.5), "{} {}", d.offset, d.z);
    let side = if d.entries[0][1] > 0.0 { -1.0 } else { 1.0 };
    let sim = Simulation::new(Bounds { min: p(-36.0, -26.0, -20.0), max: p(36.0, 26.0, 1.0) }, 0.1, 0.01).unwrap();
    let f = sim.stock.clone();
    let part = (0..f.nx * f.ny).map(|k| match f.centre(k % f.nx, k / f.nx) {
        c if c.x.abs() < 30.0 && c.y.abs() < 20.0 => 0.0,
        c if c.x.abs() < 25.0 && side * c.y > 20.2 && side * c.y < 25.0 => 0.0,
        _ => -21.0,
    });
    let mut sim = sim.with_part(part.collect()).unwrap();
    assert!(sim.cut_meant(0, &d.toolpath, &chamfer10(), &d.into_part()).unwrap().gouges > 0);
    let deepest = sim.gouges.iter().map(|g| g.depth).fold(0.0, f64::max);
    assert!((deepest - 0.25).abs() < 1e-6, "{deepest}: {:?}", sim.gouges);
    // The model may have the chamfer already, as deep as this one or less deep.
    for has in [0.5, 0.2] {
        let sim = block_in_stock();
        let f = sim.stock.clone();
        let part = sim.part().unwrap().iter().enumerate().map(|(k, height)| {
            let c = f.centre(k % f.nx, k / f.nx);
            let inside = (30.0 - c.x.abs()).min(20.0 - c.y.abs());
            if *height < -1.0 { *height } else { (inside - has).min(0.0) }
        });
        let mut sim =
            Simulation::new(Bounds { min: p(-31.0, -21.0, -20.0), max: p(31.0, 21.0, 0.0) }, 0.1, 0.01).unwrap().with_part(part.collect()).unwrap();
        assert_eq!(sim.cut_meant(0, &d.toolpath, &chamfer10(), &d.into_part()).unwrap().gouges, 0, "{has}: {:?}", sim.gouges);
    }
}

#[test]
fn a_chamfer_round_an_arc_is_not_a_cut_into_the_part() {
    // A disc of 40: the tool goes round it in arcs, which the simulation cuts as they are (cut
    // as chords, a hair inside the arc, the cone was a hair nearer the disc and cut as much
    // lower: a cut into the part all round). On a coarse grid as on a fine one: no gouge, and
    // the chamfer no deeper than its half millimetre anywhere round the disc.
    let disc = Loop2 { segs: vec![Seg2::Arc { center: q(0.0, 0.0), radius: 20.0, start: 0.0, sweep: 2.0 * PI }] };
    let d = ChamferOp::default().toolpath(None, &chamfer10(), &faced_block(), Some("aluminium"), &[disc]).unwrap();
    for cell in [0.25, 0.1] {
        let sim = Simulation::new(Bounds { min: p(-31.0, -21.0, -20.0), max: p(31.0, 21.0, 0.0) }, cell, 0.01).unwrap();
        let f = sim.stock.clone();
        let part: Vec<f64> =
            (0..f.nx * f.ny).map(|k| if f.centre(k % f.nx, k / f.nx).x.hypot(f.centre(k % f.nx, k / f.nx).y) < 20.0 { 0.0 } else { -21.0 }).collect();
        let mut sim = sim.with_part(part.clone()).unwrap();
        let cut = sim.cut_meant(0, &d.toolpath, &chamfer10(), &d.into_part()).unwrap();
        assert_eq!(cut.gouges, 0, "cells of {cell}: {:?}", sim.gouges.first());
        let deepest = sim.stock.heights.iter().zip(&part).filter(|(_, part)| **part > -20.0).map(|(stock, part)| part - stock).fold(0.0, f64::max);
        assert!(deepest <= d.leg + 1e-9 && deepest > 0.3, "cells of {cell}: the chamfer goes {deepest} down");
        // Told nothing was meant, the same toolpath is a cut into the part at every arc.
        let mut plain =
            Simulation::new(Bounds { min: p(-31.0, -21.0, -20.0), max: p(31.0, 21.0, 0.0) }, cell, 0.01).unwrap().with_part(part).unwrap();
        assert!(plain.cut(0, &d.toolpath, &chamfer10()).unwrap().gouges >= 2);
    }
}

#[test]
fn an_island_standing_in_a_pocket_is_left_sharp_and_said() {
    // Just under the top of a plate with a pocket and an island in it, the section has two
    // pieces: the plate, and the island inside the plate's outline. The chamfer goes round the
    // outside exactly as it does without the island, and says what it left.
    let island = Loop2 { segs: vec![Seg2::Arc { center: q(8.0, 2.0), radius: 9.0, start: 0.0, sweep: 2.0 * PI }] };
    let alone = chamfered(&ChamferOp::default(), &chamfer10()).unwrap();
    for outline in [vec![block_outline(), island.clone()], vec![island.clone(), block_outline()]] {
        let d = ChamferOp::default().toolpath(None, &chamfer10(), &faced_block(), Some("aluminium"), &outline).unwrap();
        assert!(same_moves(&d.toolpath.moves, &alone.toolpath.moves));
        assert_eq!((d.entries.len(), d.round), (1, alone.round));
        assert_eq!(
            d.notes,
            ["1 edge(s) inside the part's outline (an island standing in a pocket) left sharp: a chamfer goes round the outside only"]
        );
    }
    assert!(alone.notes.is_empty());
    // Two parts side by side are each an outside, and each is gone round.
    let beside = Loop2 { segs: vec![Seg2::Arc { center: q(60.0, 0.0), radius: 9.0, start: 0.0, sweep: 2.0 * PI }] };
    let d = ChamferOp::default().toolpath(None, &chamfer10(), &faced_block(), Some("aluminium"), &[block_outline(), beside]).unwrap();
    assert!(d.entries.len() == 2 && d.notes.is_empty() && close(d.round, alone.round + 20.0 * PI), "{:?} {}", d.notes, d.round);
    // More loops than a part has are refused before any is looked at.
    let many = vec![island; MAX_CHAMFER_OUTLINES + 1];
    let refused = ChamferOp::default().toolpath(None, &chamfer10(), &faced_block(), None, &many).unwrap_err().to_string();
    assert!(refused.contains("1 to 1000 loops"), "{refused}");
}

#[test]
fn what_cannot_be_chamfered_is_refused_with_the_reason() {
    let mill = {
        let mut t = chamfer10();
        (t.kind, t.geometry.tip_angle) = (ToolKind::FlatEndMill, 0.0);
        t
    };
    let needle = {
        let mut t = chamfer10();
        t.geometry.tip_angle = 1e-5;
        t
    };
    let dovetail = of_kind(&mill, ToolKind::Dovetail);
    let cases: Vec<(ChamferOp, Tool, &str)> = vec![
        (ChamferOp::default(), mill, "does not cut a chamfer"),
        (ChamferOp::default(), needle, "tip angle is too sharp for a chamfer 0.5 mm wide"),
        (ChamferOp::default(), dovetail, "widest at its tip: it does not cut a chamfer"),
        // 4.5 wide with the tip 1 below: 2 x (1 + 4.5) = 11 mm across on a 10 mm tool.
        (ChamferOp { width: Some(4.5), ..ChamferOp::default() }, chamfer10(), "is cut 11 mm across on the tool, and tool 7 is 10 mm"),
        (ChamferOp { width: Some(0.0), ..ChamferOp::default() }, chamfer10(), "chamfer's width"),
        (ChamferOp { tip_below: Some(-0.1), ..ChamferOp::default() }, chamfer10(), "below the chamfer"),
        (ChamferOp { top: Some(f64::NAN), ..ChamferOp::default() }, chamfer10(), "finite"),
        (ChamferOp { top: Some(6.0), ..ChamferOp::default() }, chamfer10(), "retract height"),
        (ChamferOp { lead: Some(-1.0), ..ChamferOp::default() }, chamfer10(), "arcs in and out"),
        (ChamferOp { rpm: Some(0.0), ..ChamferOp::default() }, chamfer10(), "rpm"),
        (ChamferOp { feed: Some(-1.0), ..ChamferOp::default() }, chamfer10(), "feed"),
    ];
    for (op, tool, expect) in cases {
        let e = chamfered(&op, &tool).unwrap_err().to_string();
        assert!(e.contains(expect), "{op:?}: {e:?} does not mention {expect:?}");
    }
    // The widest chamfer this tool cuts with its tip 1 below: 4 mm.
    assert_eq!(chamfered(&ChamferOp { width: Some(4.0), ..ChamferOp::default() }, &chamfer10()).unwrap().offset, 1.0);
    let with =
        |outline: &[Loop2]| ChamferOp::default().toolpath(None, &chamfer10(), &faced_block(), Some("aluminium"), outline).unwrap_err().to_string();
    assert!(with(&[]).contains("no outline"));
    let plain = Tool { cutting_data: vec![], ..chamfer10() };
    let e = ChamferOp::default().toolpath(None, &plain, &faced_block(), None, &[block_outline()]).unwrap_err().to_string();
    assert!(e.contains("give the tool its speed and feed per tooth") && e.contains("rpm and feed"), "{e}");
}

#[test]
fn any_tool_with_a_cone_cuts_the_same_chamfer_and_one_not_made_to_is_warned_of() {
    // Every kind as a 10 mm tool, with a point of 90 degrees where it has one, at one speed and feed.
    let op = ChamferOp { rpm: Some(3000.0), feed: Some(400.0), ..ChamferOp::default() };
    let flat = {
        let mut t = chamfer10();
        (t.kind, t.geometry.tip_angle) = (ToolKind::FlatEndMill, 0.0);
        t
    };
    let places = |d: &Chamfered| -> Vec<Vec3> {
        let to = |m: &Move| match *m {
            Move::Rapid { to } | Move::Linear { to, .. } | Move::Arc { to, .. } => Some(to),
            _ => None,
        };
        d.toolpath.moves.iter().filter_map(to).collect()
    };
    let made = chamfered(&op, &chamfer10()).unwrap();
    let removed = |d: &Chamfered, tool: &Tool| {
        let cut = block_in_stock().cut_into(0, &d.toolpath, tool, d.leg).unwrap();
        assert_eq!((cut.gouges, cut.rapid_hits, cut.body_hits), (0, 0, 0), "{:?}", tool.kind);
        cut.removed
    };
    let usual = removed(&made, &chamfer10());
    assert!(usual > 0.0);
    let mut cuts = Vec::new();
    for kind in KINDS {
        let tool = of_kind(&flat, kind);
        match chamfered(&op, &tool) {
            Ok(d) => {
                cuts.push(kind);
                assert_eq!((places(&d), removed(&d, &tool)), (places(&made), usual), "{kind:?}");
                let warned: Vec<About> = d.warnings.iter().map(|warning| warning.about).collect();
                let expect = if CHAMFER_TOOLS.contains(&kind) { vec![] } else { vec![About::Tool] };
                assert_eq!(warned, expect, "{kind:?}: {:?}", d.warnings);
                assert!(d.warnings.iter().all(|warning| warning.text.contains("not made to cut a chamfer")), "{:?}", d.warnings);
            }
            Err(e) => assert!(e.to_string().contains("does not cut a chamfer"), "{kind:?}: {e}"),
        }
    }
    assert_eq!(cuts, [ToolKind::ChamferMill, ToolKind::Engraving, ToolKind::Drill, ToolKind::SpotDrill]);
}

#[test]
fn a_drills_point_cuts_the_chamfer_at_its_own_angle() {
    // 118 degrees: tan 59 is 1.664279, so half a millimetre wide goes 0.300430 down the wall, and the
    // axis is 1.664279 outside it with the tip 1 below that.
    let mut drill = chamfer10();
    (drill.kind, drill.geometry.tip_angle) = (ToolKind::Drill, 118_f64.to_radians());
    let d = chamfered(&ChamferOp::default(), &drill).unwrap();
    assert!((d.leg - 0.300430).abs() < 1e-6 && (d.offset - 1.664279).abs() < 1e-6 && (d.z + 1.300430).abs() < 1e-6, "{d:?}");
    // In the simulation the stock rises from there to the top, half a millimetre in.
    let mut sim = block_in_stock();
    let cut = sim.cut_into(0, &d.toolpath, &drill, d.leg).unwrap();
    assert_eq!((cut.gouges, cut.rapid_hits, cut.body_hits), (0, 0, 0));
    let f = sim.stock.clone();
    let height = |x: f64, y: f64| f.at(((x - f.x) / f.dx - 0.5).round() as usize, ((y - f.y) / f.dy - 0.5).round() as usize).unwrap();
    for inside in [0.05, 0.15, 0.25, 0.35, 0.45] {
        let want = (inside - 0.5) / 1.664279;
        assert!((height(10.05, -20.0 + inside) - want).abs() < 1e-6, "{inside} in: {} and {want}", height(10.05, -20.0 + inside));
    }
    assert_eq!(height(10.05, -19.45), 0.0);
}

#[test]
fn a_chamfer_past_the_flutes_or_at_an_unusual_angle_is_cut_and_warned_of() {
    let with = |change: fn(&mut ToolGeometry)| {
        let mut t = chamfer10();
        change(&mut t.geometry);
        t
    };
    let op = ChamferOp::default();
    let usual = chamfered(&op, &chamfer10()).unwrap();
    assert!(usual.warnings.is_empty());
    // 0.5 down the wall and the tip 1 below that: 1.5 up the tool. With just that much flute there is
    // nothing to say; with 1 mm it is the same path, and the simulation finds the tool above its
    // flutes in the part.
    let hits = |d: &Chamfered, tool: &Tool| block_in_stock().cut_into(0, &d.toolpath, tool, d.leg).unwrap().body_hits;
    let (just, short) = (with(|g| g.flute_length = 1.5), with(|g| g.flute_length = 1.0));
    assert!(chamfered(&op, &just).unwrap().warnings.is_empty());
    let d = chamfered(&op, &short).unwrap();
    assert_eq!(d.toolpath, usual.toolpath);
    let [past] = d.warnings.as_slice() else { panic!("{:?}", d.warnings) };
    assert!(past.about == About::Passes && past.text.contains("up to 1.5 mm above the tip, past tool 7's 1 mm of flutes"), "{past:?}");
    assert_eq!((hits(&usual, &chamfer10()), hits(&d, &short) > 0), (0, true));
    // 0.1 radians: tan 0.05 is 0.0500417, so it goes 9.992 mm down, which is past the 10 mm of flutes
    // with the tip 1 below that. 170 degrees with the tip on the chamfer's lower edge: 0.044 mm.
    let sharp = chamfered(&op, &with(|g| g.tip_angle = 0.1)).unwrap();
    let about: Vec<About> = sharp.warnings.iter().map(|warning| warning.about).collect();
    assert_eq!(about, [About::Tool, About::Passes], "{:?}", sharp.warnings);
    assert!(sharp.warnings[0].text.contains("is 5.7 degrees, so a chamfer 0.5 mm wide goes 9.992 mm down the wall"), "{:?}", sharp.warnings);
    let on_the_edge = ChamferOp { tip_below: Some(0.0), ..ChamferOp::default() };
    let blunt = chamfered(&on_the_edge, &with(|g| g.tip_angle = 170_f64.to_radians())).unwrap();
    let [unusual] = blunt.warnings.as_slice() else { panic!("{:?}", blunt.warnings) };
    assert!(unusual.text.contains("is 170.0 degrees, so a chamfer 0.5 mm wide goes 0.044 mm down the wall"), "{unusual:?}");
    // 20 and 160 degrees are usual.
    for angle in [CHAMFER_TIP_ANGLES.0, CHAMFER_TIP_ANGLES.1] {
        let mut t = chamfer10();
        t.geometry.tip_angle = angle;
        assert!(chamfered(&on_the_edge, &t).unwrap().warnings.is_empty(), "{angle}");
    }
}

#[test]
fn hostile_numbers_never_panic_and_a_chamfer_is_plain_json() {
    let bad = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1e300, 1e300, -1.0, 0.0, 1e-320, 5e-324, f64::MAX, f64::MIN];
    for &v in &bad {
        for field in 0..6 {
            let mut op = ChamferOp::default();
            match field {
                0 => op.width = Some(v),
                1 => op.tip_below = Some(v),
                2 => op.top = Some(v),
                3 => op.lead = Some(v),
                4 => op.rpm = Some(v),
                _ => op.feed = Some(v),
            }
            let _ = chamfered(&op, &chamfer10());
        }
        // Picked edges of hostile numbers: points, and openings read for them.
        let picked = ChamferOp { edges: ChamferEdges::Picked, openings: vec![[v, v]], ..ChamferOp::default() };
        let odd = Region2 { outer: rectangle((v, 2.0), (-8.0, v)), holes: Vec::new() };
        let _ = picked.toolpath_round(None, &chamfer10(), &faced_block(), Some("aluminium"), &[block_outline()], &[odd]);
        let _ = picked.toolpath_round(None, &chamfer10(), &faced_block(), Some("aluminium"), &[], &[]);
        for size in 0..4 {
            let mut odd = chamfer10();
            match size {
                0 => odd.geometry.diameter = v,
                1 => odd.geometry.tip_angle = v,
                2 => odd.geometry.tip_diameter = v,
                _ => odd.geometry.flute_length = v,
            }
            if let Ok(done) = chamfered(&ChamferOp::default(), &odd) {
                assert!(done.offset.is_finite() && done.offset >= 0.0 && done.z.is_finite(), "{v}: {done:?}");
            }
        }
    }
    let op: ChamferOp = serde_json::from_str("{}").unwrap();
    assert_eq!(op, ChamferOp::default());
    let op: ChamferOp = serde_json::from_str(r#"{"width": 1, "tip_below": 0.5, "direction": "conventional"}"#).unwrap();
    assert_eq!((op.width, op.tip_below, op.direction), (Some(1.0), Some(0.5), CutDirection::Conventional));
    assert!(serde_json::from_str::<ChamferOp>(r#"{"angle": 45}"#).is_err());
    assert_eq!(serde_json::from_value::<ChamferOp>(serde_json::to_value(&op).unwrap()).unwrap(), op);
}

fn rectangle(x: (f64, f64), y: (f64, f64)) -> Loop2 {
    let corners = [(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)];
    Loop2 { segs: (0..4).map(|i| Seg2::Line { a: q(corners[i].0, corners[i].1), b: q(corners[(i + 1) % 4].0, corners[(i + 1) % 4].1) }).collect() }
}

fn circle(x: f64, y: f64, radius: f64) -> Loop2 {
    Loop2 { segs: vec![Seg2::Arc { center: q(x, y), radius, start: 0.0, sweep: 2.0 * PI }] }
}

/// A chamfer of all the edges of the block with `openings` in its top.
fn all_round(op: &ChamferOp, openings: &[Region2]) -> Result<Chamfered> {
    ChamferOp { edges: ChamferEdges::All, ..op.clone() }.toolpath_round(
        None,
        &chamfer10(),
        &faced_block(),
        Some("aluminium"),
        &[block_outline()],
        openings,
    )
}

/// The block in its stock with openings already cut in both: `floor` gives the Z of what is
/// under a place in an opening (below the stock's bottom for one that goes through), and
/// nothing for a place on the block's top.
fn block_with(floor: impl Fn(f64, f64) -> Option<f64>) -> Simulation {
    let sim = Simulation::new(Bounds { min: p(-31.0, -21.0, -20.0), max: p(31.0, 21.0, 0.0) }, 0.1, 0.01).unwrap();
    let f = sim.stock.clone();
    let under = |k: usize| {
        let c = f.centre(k % f.nx, k / f.nx);
        if c.x.abs() < 30.0 && c.y.abs() < 20.0 { floor(c.x, c.y).unwrap_or(0.0) } else { -21.0 }
    };
    let mut sim = sim.with_part((0..f.nx * f.ny).map(under).collect()).unwrap();
    for k in 0..f.nx * f.ny {
        let c = f.centre(k % f.nx, k / f.nx);
        if c.x.abs() < 30.0 && c.y.abs() < 20.0 && floor(c.x, c.y).is_some() {
            sim.stock.heights[k] = under(k).max(-20.0);
        }
    }
    sim
}

#[test]
fn a_chamfer_of_all_the_edges_goes_round_inside_an_opening_too() {
    // A pocket X -22 to 2, Y -8 to 8 in the block's top. The tool's centre is 1 inside its wall
    // as it is 1 outside the block's: a rectangle X -21 to 1, Y -7 to 7, 72 round. It goes down
    // at (-11, -6), on to the middle of the front side by a quarter turn of 1, counter-clockwise
    // round (climb, the wall on its right), and off by a quarter turn to (-9, -6).
    let pocket = Region2 { outer: rectangle((-22.0, 2.0), (-8.0, 8.0)), holes: Vec::new() };
    let alone = chamfered(&ChamferOp::default(), &chamfer10()).unwrap();
    let d = all_round(&ChamferOp::default(), std::slice::from_ref(&pocket)).unwrap();
    assert_eq!((d.top, d.z, d.width, d.leg, d.offset), (0.0, -1.5, 0.5, 0.5, 1.0));
    assert_eq!(ChamferOp::default().tip_height(&chamfer10(), &faced_block()).unwrap(), d.z);
    assert_eq!((d.entries.clone(), d.leads.clone()), (vec![[1.0, -22.0], [-11.0, -6.0]], vec![1.0, 1.0]));
    assert!(close(d.round, 200.0 + 2.0 * PI + 72.0), "{}", d.round);
    let z = -1.5;
    let arc = |x: f64, y: f64| Move::Arc {
        to: p(x, y, z),
        center: p(-10.0, -6.0, z),
        plane: Plane::Xy,
        direction: ArcDirection::CounterClockwise,
        feed: d.feed,
    };
    let line = |x: f64, y: f64| Move::Linear { to: p(x, y, z), feed: d.feed };
    // The outside as it is cut alone, then the pocket's rim.
    let mut want = alone.toolpath.moves[..alone.toolpath.moves.len() - 3].to_vec();
    want.extend([
        Move::Rapid { to: p(-11.0, -6.0, 5.0) },
        Move::Linear { to: p(-11.0, -6.0, z), feed: d.plunge_feed },
        arc(-10.0, -7.0),
        line(1.0, -7.0),
        line(1.0, 7.0),
        line(-21.0, 7.0),
        line(-21.0, -7.0),
        line(-10.0, -7.0),
        arc(-9.0, -6.0),
        Move::Rapid { to: p(-9.0, -6.0, 5.0) },
        Move::Rapid { to: p(-9.0, -6.0, 25.0) },
        Move::Coolant { mode: Coolant::Off },
        Move::SpindleStop,
    ]);
    assert!(same_moves(&d.toolpath.moves, &want), "{:#?}", &d.toolpath.moves[alone.toolpath.moves.len() - 3..]);
    assert!(d.notes.is_empty(), "{:?}", d.notes);

    // The simulation, the pocket cut 6 deep already: nothing is cut into, and the stock rises
    // at 45 degrees from 0.5 below the top at the pocket's wall to the top 0.5 back from it,
    // over each cell's own centre, exactly: at its front wall (Y -8) and its right one (X 2).
    let in_pocket = |x: f64, y: f64| (x > -22.0 && x < 2.0 && y.abs() < 8.0).then_some(-6.0);
    let mut sim = block_with(in_pocket);
    let cut = sim.cut_meant(0, &d.toolpath, &chamfer10(), &d.into_part()).unwrap();
    assert_eq!((cut.gouges, cut.rapid_hits), (0, 0));
    let f = sim.stock.clone();
    let height = |x: f64, y: f64| f.at(((x - f.x) / f.dx - 0.5).round() as usize, ((y - f.y) / f.dy - 0.5).round() as usize).unwrap();
    for (k, back) in [0.05, 0.15, 0.25, 0.35, 0.45].into_iter().enumerate() {
        let want = -0.5 + back;
        assert!((height(-10.05, -8.0 - back) - want).abs() < 1e-9, "the front wall, cell {k}: {}", height(-10.05, -8.0 - back));
        assert!((height(2.0 + back, 3.05) - want).abs() < 1e-9, "the right wall, cell {k}: {}", height(2.0 + back, 3.05));
    }
    assert_eq!(
        (height(-10.05, -8.55), height(2.55, 3.05), height(-10.05, 0.05)),
        (0.0, 0.0, -6.0),
        "the top past the chamfer, and the pocket's floor"
    );
    // Cut without saying it was meant, the rim is a cut into the part like the outside edge.
    assert!(block_with(in_pocket).cut(0, &d.toolpath, &chamfer10()).unwrap().gouges > alone_gouges());

    // The other way round, the outside goes counter-clockwise and the inside clockwise.
    let other = all_round(&ChamferOp { direction: CutDirection::Conventional, ..ChamferOp::default() }, std::slice::from_ref(&pocket)).unwrap();
    let turns: Vec<ArcDirection> =
        other.toolpath.moves.iter().filter_map(|m| if let Move::Arc { direction, .. } = m { Some(*direction) } else { None }).collect();
    // Round the outside: on, four corners and off, the on and off arcs turning the other way
    // from the corners; inside, the two arcs on and off.
    assert_eq!(turns.len(), 8, "{turns:?}");
    assert_eq!(turns.iter().filter(|t| **t == ArcDirection::CounterClockwise).count(), 4, "{turns:?}");
    assert!(close(other.round, d.round));
}

/// How many moves of the outside chamfer alone cut into a part that is not said to be meant.
fn alone_gouges() -> usize {
    let alone = chamfered(&ChamferOp::default(), &chamfer10()).unwrap();
    block_in_stock().cut(0, &alone.toolpath, &chamfer10()).unwrap().gouges
}

#[test]
fn what_stands_in_an_opening_is_chamfered_and_a_hole_is_gone_round_inside() {
    // A pocket X -25 to 15, Y -15 to 15 with a round post of 10 standing in it about (-5, 0),
    // and a hole of 6 about (22, 10). The tool's centre goes round the block (200 + 2 pi),
    // 1 inside the pocket's wall (38 x 28: 132), 1 outside the post (a circle of radius 6) and
    // 1 inside the hole (a circle of radius 2).
    let pocket = Region2 { outer: rectangle((-25.0, 15.0), (-15.0, 15.0)), holes: vec![circle(-5.0, 0.0, 5.0)] };
    let hole = Region2 { outer: circle(22.0, 10.0, 3.0), holes: Vec::new() };
    let d = all_round(&ChamferOp::default(), &[pocket, hole]).unwrap();
    assert!(close(d.round, 200.0 + 2.0 * PI + 132.0 + 12.0 * PI + 4.0 * PI), "{}", d.round);
    assert_eq!((d.entries.len(), d.leads.clone()), (4, vec![1.0; 4]), "{:?}", d.entries);
    // Round the post clockwise (climb round the outside of what stands there), every arc of
    // that round about its middle at radius 6; the tool goes down 1 further out and 1 back.
    let arcs: Vec<(Vec3, Vec3, ArcDirection)> = d
        .toolpath
        .moves
        .iter()
        .filter_map(|m| if let Move::Arc { to, center, direction, .. } = m { Some((*to, *center, *direction)) } else { None })
        .collect();
    let about = |x: f64, y: f64, radius: f64| {
        arcs.iter()
            .filter(|(to, center, _)| {
                (center.x - x).abs() < 1e-9 && (center.y - y).abs() < 1e-9 && ((to.x - x).hypot(to.y - y) - radius).abs() < 1e-9
            })
            .collect::<Vec<_>>()
    };
    let (post, bore) = (about(-5.0, 0.0, 6.0), about(22.0, 10.0, 2.0));
    assert!(post.len() >= 2 && post.iter().all(|(.., direction)| *direction == ArcDirection::Clockwise), "{post:?}");
    assert!(bore.len() >= 2 && bore.iter().all(|(.., direction)| *direction == ArcDirection::CounterClockwise), "{bore:?}");
    let from = |entry: [f64; 2], x: f64, y: f64| (entry[0] - x).hypot(entry[1] - y);
    assert!(close(from(d.entries[2], -5.0, 0.0), 50f64.sqrt()), "{:?}", d.entries[2]);
    // In the hole the arcs on and off are 1 inside a path of radius 2: down 1 from its middle
    // and 1 back along the way.
    assert!(close(from(d.entries[3], 22.0, 10.0), 2f64.sqrt()), "{:?}", d.entries[3]);

    // The simulation: the pocket 6 deep with the post standing to the top, the hole through.
    let floor = |x: f64, y: f64| {
        let (post, hole) = ((x + 5.0).hypot(y), (x - 22.0).hypot(y - 10.0));
        if hole < 3.0 {
            Some(-21.0)
        } else if x > -25.0 && x < 15.0 && y.abs() < 15.0 && post > 5.0 {
            Some(-6.0)
        } else {
            None
        }
    };
    let mut sim = block_with(floor);
    let cut = sim.cut_meant(0, &d.toolpath, &chamfer10(), &d.into_part()).unwrap();
    assert_eq!((cut.gouges, cut.rapid_hits), (0, 0));
    let f = sim.stock.clone();
    let height = |x: f64, y: f64| f.at(((x - f.x) / f.dx - 0.5).round() as usize, ((y - f.y) / f.dy - 0.5).round() as usize).unwrap();
    // On the post the chamfer is a cone about its middle: as far below the top at a place as
    // the place is from 0.5 inside the post's wall. In the block round the hole likewise.
    for (x, y) in [(-0.05, 0.05), (-0.25, 0.05), (-5.05, 4.75), (-8.25, -3.45)] {
        let want = (4.5 - (x + 5.0f64).hypot(y)).min(0.0);
        assert!(want < 0.0 && (height(x, y) - want).abs() < 1e-6, "on the post at {x} {y}: {} and {want}", height(x, y));
    }
    for (x, y) in [(25.05, 10.05), (25.35, 10.05), (22.05, 6.85)] {
        let want = ((x - 22.0f64).hypot(y - 10.0) - 3.5).min(0.0);
        assert!(want < 0.0 && (height(x, y) - want).abs() < 1e-6, "round the hole at {x} {y}: {} and {want}", height(x, y));
    }
    assert_eq!((height(-5.05, 0.05), height(0.05, 0.05)), (0.0, -6.0), "the post's top, and the pocket's floor beside it");
}

#[test]
fn an_opening_the_tool_does_not_fit_in_is_left_sharp_and_said() {
    // A slot 1.6 wide: the tool's centre must be 1 from each of its walls, and there is no such
    // place. The outside is cut as it is alone.
    let alone = chamfered(&ChamferOp::default(), &chamfer10()).unwrap();
    let slot = Region2 { outer: rectangle((10.0, 11.6), (-5.0, 5.0)), holes: Vec::new() };
    let d = all_round(&ChamferOp::default(), std::slice::from_ref(&slot)).unwrap();
    assert!(same_moves(&d.toolpath.moves, &alone.toolpath.moves));
    assert_eq!(d.notes, ["1 opening(s) too narrow for the tool to go round inside left sharp"]);
    // With all the edges asked for, what stands in a pocket is not left sharp, so nothing is
    // said of it: its edge is cut where its opening is given, as above.
    let island = circle(8.0, 2.0, 9.0);
    let all = ChamferOp { edges: ChamferEdges::All, ..ChamferOp::default() };
    let d = all.toolpath(None, &chamfer10(), &faced_block(), Some("aluminium"), &[block_outline(), island]).unwrap();
    assert!(same_moves(&d.toolpath.moves, &alone.toolpath.moves) && d.notes.is_empty(), "{:?}", d.notes);
    // Openings are for all the edges; and no more of them are taken than a part has.
    let refused = ChamferOp::default().toolpath_round(None, &chamfer10(), &faced_block(), None, &[block_outline()], std::slice::from_ref(&slot));
    assert!(refused.unwrap_err().to_string().contains("openings are for a chamfer of all the edges"));
    let many = vec![slot; MAX_CHAMFER_OUTLINES + 1];
    assert!(all_round(&ChamferOp::default(), &many).unwrap_err().to_string().contains("at most 1000"));
    // Openings that are no shape at all never panic.
    for v in [f64::NAN, f64::INFINITY, -1e300, 1e300, 0.0] {
        let odd = Region2 { outer: rectangle((v, 2.0), (-8.0, v)), holes: vec![circle(v, 0.0, v)] };
        let _ = all_round(&ChamferOp::default(), &[odd]);
        let _ = all_round(&ChamferOp::default(), &[Region2 { outer: Loop2 { segs: Vec::new() }, holes: vec![Loop2 { segs: Vec::new() }] }]);
    }
    // The edges are kept by name, the outside alone unless said.
    let op: ChamferOp = serde_json::from_str(r#"{"edges": "all"}"#).unwrap();
    assert_eq!((op.edges, ChamferOp::default().edges), (ChamferEdges::All, ChamferEdges::Outside));
    assert!(serde_json::from_str::<ChamferOp>(r#"{"edges": "inside"}"#).is_err());
}

#[test]
fn picked_edges_are_the_only_ones_broken() {
    // The block with the pocket X -22 to 2, Y -8 to 8 in its top, and the pocket's rim alone
    // picked, by a point in it. The tool goes round inside the pocket as it does for all the
    // edges (down at (-11, -6), 72 round, off at (-9, -6)) and nowhere round the block.
    let pocket = Region2 { outer: rectangle((-22.0, 2.0), (-8.0, 8.0)), holes: Vec::new() };
    let picked = |outside: bool, points: Vec<[f64; 2]>, regions: &[Region2]| {
        ChamferOp { edges: ChamferEdges::Picked, outside, openings: points, ..ChamferOp::default() }.toolpath_round(
            None,
            &chamfer10(),
            &faced_block(),
            Some("aluminium"),
            &[block_outline()],
            regions,
        )
    };
    let d = picked(false, vec![[-10.0, 0.0]], std::slice::from_ref(&pocket)).unwrap();
    assert_eq!((d.entries.clone(), d.leads.clone(), d.z), (vec![[-11.0, -6.0]], vec![1.0], -1.5));
    assert!(close(d.round, 72.0) && d.notes.is_empty(), "{} {:?}", d.round, d.notes);
    let mut at = d.toolpath.start;
    for m in &d.toolpath.moves {
        at = m.end(at);
        assert!(
            (-21.0 - 1e-9..=1.0 + 1e-9).contains(&at.x) && (-7.0 - 1e-9..=7.0 + 1e-9).contains(&at.y),
            "{m:?} ends at {at:?}, outside the pocket"
        );
    }
    // With the outside edge picked as well it is the chamfer of all the edges, move for move;
    // the outside edge alone, picked, is the chamfer as it is with no word about edges.
    let both = picked(true, vec![[-10.0, 0.0]], std::slice::from_ref(&pocket)).unwrap();
    let all = all_round(&ChamferOp::default(), std::slice::from_ref(&pocket)).unwrap();
    assert!(same_moves(&both.toolpath.moves, &all.toolpath.moves), "{:#?}", both.toolpath.moves);
    let outside = picked(true, vec![], &[]).unwrap();
    let alone = chamfered(&ChamferOp::default(), &chamfer10()).unwrap();
    assert!(same_moves(&outside.toolpath.moves, &alone.toolpath.moves), "{:#?}", outside.toolpath.moves);
    // The rim alone needs no outline of the part at all.
    let rim = ChamferOp { edges: ChamferEdges::Picked, openings: vec![[-10.0, 0.0]], ..ChamferOp::default() };
    let d = rim.toolpath_round(None, &chamfer10(), &faced_block(), Some("aluminium"), &[], std::slice::from_ref(&pocket)).unwrap();
    assert!(close(d.round, 72.0));
    // What is refused, and why.
    let why = |r: Result<Chamfered>| r.unwrap_err().to_string();
    assert!(why(picked(false, vec![], &[])).contains("no edge is picked"));
    assert!(
        why(picked(false, vec![[-10.0, 0.0], [20.0, 0.0]], std::slice::from_ref(&pocket)))
            .contains("1 openings were read from the model for the chamfer's 2 points")
    );
    assert!(why(picked(false, vec![[f64::NAN, 0.0]], std::slice::from_ref(&pocket))).contains("the openings picked"));
    // A hole 1.5 across: the tool's centre has nowhere to be 1 inside its wall.
    let narrow = Region2 { outer: circle(20.0, 0.0, 0.75), holes: Vec::new() };
    assert!(why(picked(false, vec![[20.0, 0.0]], std::slice::from_ref(&narrow))).contains("does not fit in any opening that is picked"));
    // ...and with the pocket picked too it is left sharp, and said.
    let d = picked(false, vec![[-10.0, 0.0], [20.0, 0.0]], &[pocket.clone(), narrow]).unwrap();
    assert!(close(d.round, 72.0) && d.notes.iter().any(|n| n.contains("1 opening(s) too narrow")), "{:?}", d.notes);
    for odd in [
        ChamferOp { outside: true, ..ChamferOp::default() },
        ChamferOp { openings: vec![[0.0, 0.0]], ..ChamferOp::default() },
        ChamferOp { edges: ChamferEdges::All, outside: true, ..ChamferOp::default() },
    ] {
        assert!(odd.validate(&chamfer10()).unwrap_err().to_string().contains("they go with edges: picked"), "{odd:?}");
    }
    // As the design keeps it: a chamfer with no picked edges has no word of them, as before.
    let kept = serde_json::to_value(ChamferOp::default()).unwrap();
    assert!(kept.get("outside").is_none() && kept.get("openings").is_none() && kept["edges"] == "outside", "{kept}");
    let op: ChamferOp = serde_json::from_str(r#"{"edges": "picked", "outside": true, "openings": [[1, 2]]}"#).unwrap();
    assert_eq!((op.edges, op.outside, op.openings.clone()), (ChamferEdges::Picked, true, vec![[1.0, 2.0]]));
    assert_eq!(serde_json::from_value::<ChamferOp>(serde_json::to_value(&op).unwrap()).unwrap(), op);
}

#[test]
fn edges_picked_are_broken_each_at_its_own_height_on_the_side_away_from_the_part() {
    // On the block (its top at Z 0): a boss 10 x 10 (X -20 to -10, Y -5 to 5) standing to Z 4,
    // whose top edge is picked, the part inside it; and a pocket X 2 to 22, Y -8 to 8, whose rim
    // is picked, the part outside it.
    let boss_wall = rectangle((-20.0, -10.0), (-5.0, 5.0));
    let pocket = Region2 { outer: rectangle((2.0, 22.0), (-8.0, 8.0)), holes: Vec::new() };
    let boss = ChamferChain { top: 4.0, wall: ChamferWall::Outside(boss_wall.clone()) };
    let rim = ChamferChain { top: 0.0, wall: ChamferWall::Inside(pocket.clone()) };
    let op = ChamferOp { edges: ChamferEdges::Chains, chains: vec![[0.0, 0.0, 0.0]], ..ChamferOp::default() };
    let along = |chains: &[ChamferChain]| op.toolpath_chains(None, &chamfer10(), &faced_block(), Some("aluminium"), chains);
    let d = along(&[boss.clone(), rim.clone()]).unwrap();
    // Round the boss 1 outside it (40 and four quarter circles of 1) with the tip 1.5 below its
    // top, then 1 inside the pocket's wall (18 x 14) with the tip 1.5 below the block's top.
    assert_eq!((d.heights.clone(), d.top, d.z), (vec![4.0, 0.0], 4.0, 2.5));
    assert!(close(d.round, 40.0 + 2.0 * PI + 64.0) && d.notes.is_empty(), "{} {:?}", d.round, d.notes);
    // One tool change, and every cut at one of the two heights.
    assert_eq!(d.toolpath.moves.iter().filter(|m| matches!(m, Move::ToolChange { .. })).count(), 1);
    let mut at = d.toolpath.start;
    for m in &d.toolpath.moves {
        at = m.end(at);
        if matches!(m, Move::Linear { .. } | Move::Arc { .. }) {
            assert!(close(at.z, 2.5) || close(at.z, -1.5), "{m:?}");
        }
    }
    // Each is cut as a chamfer of that edge alone is: the boss as the part's outline with its
    // top given, the rim as an opening picked.
    let boss_alone =
        ChamferOp { top: Some(4.0), ..ChamferOp::default() }.toolpath(None, &chamfer10(), &faced_block(), Some("aluminium"), &[boss_wall]).unwrap();
    assert!(same_moves(&along(std::slice::from_ref(&boss)).unwrap().toolpath.moves, &boss_alone.toolpath.moves));
    let rim_alone = ChamferOp { edges: ChamferEdges::Picked, openings: vec![[10.0, 0.0]], ..ChamferOp::default() }
        .toolpath_round(None, &chamfer10(), &faced_block(), Some("aluminium"), &[], std::slice::from_ref(&pocket))
        .unwrap();
    assert!(same_moves(&along(std::slice::from_ref(&rim)).unwrap().toolpath.moves, &rim_alone.toolpath.moves));
    // A rim too narrow for the tool: left sharp, and said; alone, there is nothing to go round.
    let narrow = ChamferChain { top: 0.0, wall: ChamferWall::Inside(Region2 { outer: circle(-25.0, 15.0, 0.75), holes: Vec::new() }) };
    let d = along(&[boss.clone(), narrow.clone()]).unwrap();
    assert!(d.notes.iter().any(|n| n.contains("1 rim(s) picked too narrow")), "{:?}", d.notes);
    let why = |r: Result<Chamfered>| r.unwrap_err().to_string();
    assert!(why(along(&[narrow])).contains("does not fit along any edge picked"));
    // What is refused, and why.
    assert!(why(along(&[])).contains("1 to 1000 chains"));
    assert!(why(along(&[ChamferChain { top: 6.0, ..boss.clone() }])).contains("retract height"));
    assert!(why(ChamferOp::default().toolpath_chains(None, &chamfer10(), &faced_block(), Some("aluminium"), &[boss])).contains("edges: chains"));
    assert!(why(op.toolpath(None, &chamfer10(), &faced_block(), Some("aluminium"), &[block_outline()])).contains("not an outline"));
    let refused = |odd: ChamferOp| odd.validate(&chamfer10()).unwrap_err().to_string();
    assert!(refused(ChamferOp { top: Some(0.0), ..op.clone() }).contains("takes no top"));
    assert!(refused(ChamferOp { chains: Vec::new(), ..op.clone() }).contains("the edges picked: 1 to 1000 points"));
    assert!(refused(ChamferOp { chains: vec![[f64::NAN, 0.0, 0.0]], ..op.clone() }).contains("the edges picked"));
    assert!(refused(ChamferOp { chains: vec![[0.0; 3]], ..ChamferOp::default() }).contains("they go with edges: chains"));
    // As the design keeps it.
    let kept: ChamferOp = serde_json::from_str(r#"{"edges": "chains", "chains": [[1, 2, 3]]}"#).unwrap();
    assert_eq!((kept.edges, kept.chains.clone()), (ChamferEdges::Chains, vec![[1.0, 2.0, 3.0]]));
    assert_eq!(serde_json::from_value::<ChamferOp>(serde_json::to_value(&kept).unwrap()).unwrap(), kept);
    assert!(serde_json::to_value(ChamferOp::default()).unwrap().get("chains").is_none());
    // Hostile numbers in what the engine reads never panic.
    for v in [f64::NAN, f64::INFINITY, -1e300, 0.0, 5e-324, f64::MAX] {
        let odd = rectangle((v, 2.0), (-8.0, v));
        let _ = along(&[ChamferChain { top: v, wall: ChamferWall::Outside(odd.clone()) }]);
        let _ = along(&[ChamferChain { top: 0.0, wall: ChamferWall::Inside(Region2 { outer: odd.clone(), holes: vec![circle(v, v, v)] }) }]);
        let _ = along(&[ChamferChain { top: 0.0, wall: ChamferWall::Outside(circle(0.0, 0.0, v)) }]);
    }
}
