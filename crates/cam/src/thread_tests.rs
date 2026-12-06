use std::f64::consts::PI;

use super::*;
use crate::manufacture::{BoxAnchor, BoxOffsets, BoxSide, SafeHeights, Setup, SetupKind, Stock, Wcs, WcsOrientation, WcsOrigin};
use crate::placement::Bounds;
use crate::tool::{CuttingData, Holder, Overrides, ToolGeometry};
use crate::toolpath::ArcDirection;
use crate::warning::testing::{KINDS, of_kind};

fn p(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

/// Tool 8: a 3-flute thread mill 7 mm across with one row of teeth for a pitch of 1.5, on a neck
/// that reaches 20 mm down a hole, and data for aluminium (120 m/min, 0.03 mm a tooth, going
/// down at half).
fn thread_mill() -> Tool {
    Tool {
        id: None,
        number: 8,
        name: "7 mm thread mill, pitch 1.5".into(),
        kind: ToolKind::ThreadMill,
        geometry: ToolGeometry {
            diameter: 7.0,
            corner_radius: 0.0,
            flute_length: 1.5,
            shoulder_length: 20.0,
            overall_length: 60.0,
            shank_diameter: 8.0,
            tip_angle: 0.0,
            tip_diameter: 0.0,
            thread_pitch: 1.5,
        },
        flutes: 3,
        holder: Holder { stick_out: 30.0, segments: vec![] },
        length_offset: 8,
        diameter_offset: 8,
        coolant: Coolant::Flood,
        cutting_data: vec![CuttingData { material: "aluminium".into(), surface_speed: 120.0, chip_load: 0.03, plunge_factor: 0.5, ramp_factor: 0.5 }],
        overrides: Overrides::default(),
        turning: None,
    }
}

/// The vise setup on a 100 x 80 x 20 block with 1 mm of stock all round and on top: the WCS at
/// the middle of the stock's top, so the block's top is Z -1; clearance 25, retract 5.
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
        stock: Stock::RelativeBox { offsets: BoxOffsets { x_min: 1.0, x_max: 1.0, y_min: 1.0, y_max: 1.0, z_min: 0.0, z_max: 1.0 } },
        model_bodies: vec![],
        fixture_bodies: vec![],
        safe_heights: SafeHeights { clearance: 25.0, retract: 5.0 },
        operations: vec![],
    };
    setup.place(Bounds { min: p(0.0, 0.0, 0.0), max: p(100.0, 80.0, 20.0) }).unwrap()
}

/// M10 x 1.5, 6 deep, in one hole at (10, 5).
fn m10() -> ThreadOp {
    ThreadOp { holes: vec![[10.0, 5.0]], diameter: 10.0, depth: 6.0, ..ThreadOp::default() }
}

fn threaded(op: &ThreadOp, tool: &Tool) -> Result<Threaded> {
    op.toolpath(None, tool, &placed(), Some("aluminium"))
}

/// Each move that cuts or goes down the hole, in order: a line as (None, its end, its feed), an
/// arc as (its centre, its end, its feed); every arc must be counter-clockwise.
fn cuts(path: &Toolpath) -> Vec<(Option<Vec3>, Vec3, f64)> {
    path.moves
        .iter()
        .filter_map(|m| match *m {
            Move::Linear { to, feed } => Some((None, to, feed)),
            Move::Arc { to, center, direction, feed, .. } => {
                assert_eq!(direction, ArcDirection::CounterClockwise, "{m:?}");
                Some((Some(center), to, feed))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_right_hand_thread_is_milled_from_the_bottom_up_round_the_hole() {
    // M10 x 1.5 with the 7 mm tool: the thread is 0.5413 x 1.5 = 0.812 deep in the wall of a
    // hole drilled to 10 - 1.0825 x 1.5 = 8.376. The tool's centre goes round 1.5 from the
    // hole's middle at full depth, and 0.812 x (1 - sqrt 0.5) = 0.238 less on the first of two
    // passes. One row of teeth: a turn for each of the four pitches in 6 mm.
    let d = threaded(&m10(), &thread_mill()).unwrap();
    // Each feed it speaks of has its unit, and so is said in inches too in a form in inches.
    let feeds = d.notes.iter().find(|note| note.contains("the edge is fed")).unwrap();
    assert!(crate::with_inches(feeds).matches(" in/min)").count() == 2, "{feeds}");
    assert!(close(d.minor, 10.0 - 2.0 * THREAD_DEPTH * 1.5) && (d.minor - 8.376).abs() < 1e-3, "{}", d.minor);
    let first = 1.5 - (1.0 - 0.5_f64.sqrt()) * THREAD_DEPTH * 1.5;
    assert!(d.passes.len() == 2 && close(d.passes[0], first) && close(d.passes[1], 1.5) && (first - 1.2622).abs() < 1e-4, "{:?}", d.passes);
    assert_eq!((d.turns, d.pitch, d.top, d.bottom), (4, 1.5, -1.0, -7.0));
    // The speed is the tool's at its 7 mm (120 m/min), the feed 0.03 mm a tooth on three teeth
    // at the edge, and the centre's 3/10 of that: its circle is 3 across where the edge's is 10.
    let rpm = 120_000.0 / (PI * 7.0);
    assert!(close(d.rpm, rpm) && close(d.feed, 0.09 * rpm) && close(d.centre_feed, 0.027 * rpm) && close(d.plunge_feed, 0.045 * rpm), "{d:?}");
    // The moves, by hand, for the first turn of the first pass: down the hole's middle to a
    // quarter of a pitch below the thread's bottom (Z -7.375); on to the circle by a half turn
    // about the point half way out, rising to Z -7; once round the hole's middle in two halves,
    // rising 1.5; off by a half turn back to the middle, rising 0.375 more.
    let c = cuts(&d.toolpath);
    assert_eq!(c.len(), 2 * 4 * 5, "{c:#?}");
    let (a, half) = (first, 0.5 * first);
    let want = [
        (None, p(10.0, 5.0, -7.375), d.plunge_feed),
        (Some(p(10.0 + half, 5.0, -7.0)), p(10.0 + a, 5.0, -7.0), d.centre_feed),
        (Some(p(10.0, 5.0, -6.25)), p(10.0 - a, 5.0, -6.25), d.centre_feed),
        (Some(p(10.0, 5.0, -5.5)), p(10.0 + a, 5.0, -5.5), d.centre_feed),
        (Some(p(10.0 + half, 5.0, -5.125)), p(10.0, 5.0, -5.125), d.centre_feed),
    ];
    for (got, want) in c.iter().zip(&want) {
        let same = |a: Vec3, b: Vec3| close(a.x, b.x) && close(a.y, b.y) && close(a.z, b.z);
        assert!(
            got.0.is_some() == want.0.is_some() && got.0.zip(want.0).is_none_or(|(g, w)| same(g, w)) && same(got.1, want.1) && close(got.2, want.2),
            "{got:?} {want:?}"
        );
    }
    // Every line is in the hole's middle, at the feed for going down; the turns of a pass begin
    // 1.5 apart, from the bottom up, and the last one ends at the hole's top; the second pass
    // goes back down the middle and does the same 0.238 further out.
    let lines: Vec<&(Option<Vec3>, Vec3, f64)> = c.iter().filter(|m| m.0.is_none()).collect();
    assert!(lines.iter().all(|m| close(m.1.x, 10.0) && close(m.1.y, 5.0) && close(m.2, d.plunge_feed)));
    let starts: Vec<f64> = lines.iter().map(|m| m.1.z).collect();
    assert!(starts.iter().zip([-7.375, -5.875, -4.375, -2.875, -7.375, -5.875, -4.375, -2.875]).all(|(z, want)| close(*z, want)), "{starts:?}");
    assert!(close(c[19].1.z, -0.625) && close(c[18].1.z, -1.0) && close(c[23].1.x, 11.5) && close(c[39].1.z, -0.625), "{:?} {:?}", c[19], c[23]);
    // What is fed: down the middle (12.375 from the retract height, 0.75 between turns, 6.75
    // back down for the second pass), and for each turn two half turns of half the radius and
    // one whole turn, each a helix.
    let s = d.toolpath.stats().unwrap();
    let turn = |a: f64| 2.0 * (0.5 * PI * a).hypot(0.375) + (2.0 * PI * a).hypot(1.5);
    assert!(close(s.feed_length, 12.375 + 6.0 * 0.75 + 6.75 + 4.0 * (turn(first) + turn(1.5))), "{}", s.feed_length);
    assert!(d.notes.iter().any(|n| n.contains("drilled to 8.376 mm and 0.375 mm deeper than the thread")), "{:?}", d.notes);
    // A left-hand thread goes the same way round, from the top down.
    let left = threaded(&ThreadOp { hand: ThreadHand::Left, ..m10() }, &thread_mill()).unwrap();
    let c = cuts(&left.toolpath);
    let starts: Vec<f64> = c.iter().filter(|m| m.0.is_none()).map(|m| m.1.z).collect();
    assert!(starts.iter().zip([-0.625, -2.125, -3.625, -5.125, -0.625, -2.125, -3.625, -5.125]).all(|(z, want)| close(*z, want)), "{starts:?}");
    assert!(
        close(c[1].1.z, -1.0) && close(c[3].1.z, -2.5) && close(c[4].1.z, -2.875) && close(c[18].1.z, -7.0) && close(c[19].1.z, -7.375),
        "{:?}",
        &c[..5]
    );
    assert!(close(left.toolpath.stats().unwrap().feed_length, 5.625 + 6.0 * 0.75 + 6.75 + 4.0 * (turn(first) + turn(1.5))));
}

#[test]
fn teeth_for_the_whole_thread_cut_it_in_one_turn_and_several_holes_one_after_another() {
    // The same thread with a tool whose teeth run 6 mm (four pitches of 1.5): one turn makes
    // the whole thread. One pass asked: four arcs a hole, after one move down its middle.
    let mut full = thread_mill();
    full.geometry.flute_length = 6.0;
    let op = ThreadOp { holes: vec![[10.0, 5.0], [-20.0, 5.0], [-20.0, -15.0]], passes: Some(1), ..m10() };
    let d = threaded(&op, &full).unwrap();
    assert_eq!((d.turns, d.passes.clone()), (1, vec![1.5]));
    let c = cuts(&d.toolpath);
    assert_eq!(c.len(), 3 * 5);
    for (k, hole) in op.holes.iter().enumerate() {
        let m = &c[5 * k..5 * k + 5];
        assert!(m[0].0.is_none() && close(m[0].1.x, hole[0]) && close(m[0].1.y, hole[1]) && close(m[0].1.z, -7.375), "{m:?}");
        assert!(close(m[1].1.x, hole[0] + 1.5) && close(m[3].1.z, -5.5) && close(m[4].1.x, hole[0]) && close(m[4].1.z, -5.125), "{m:?}");
    }
    // Between holes the tool is at the retract height: up the hole's middle, across, and down.
    let rapids: Vec<Vec3> = d.toolpath.moves.iter().filter_map(|m| if let Move::Rapid { to } = *m { Some(to) } else { None }).collect();
    let want = [
        (10.0, 5.0, 25.0),
        (10.0, 5.0, 5.0),
        (10.0, 5.0, 5.0),
        (-20.0, 5.0, 5.0),
        (-20.0, 5.0, 5.0),
        (-20.0, -15.0, 5.0),
        (-20.0, -15.0, 5.0),
        (-20.0, -15.0, 25.0),
    ];
    assert!(
        rapids.len() == want.len() && rapids.iter().zip(want).all(|(at, w)| close(at.x, w.0) && close(at.y, w.1) && close(at.z, w.2)),
        "{rapids:?}"
    );
    // Teeth 1.5 apart cut that pitch and no other, which is warned of, and take a turn for each
    // thread of it (decision 0052 of the CAM work); one row of teeth cuts any finer one.
    let rows = threaded(&ThreadOp { pitch: Some(1.0), ..m10() }, &full).unwrap();
    let fine = threaded(&ThreadOp { pitch: Some(1.0), ..m10() }, &thread_mill()).unwrap();
    assert_eq!((rows.warnings.len(), rows.turns, fine.warnings.len()), (1, 6, 0), "{:?} {:?}", rows.warnings, fine.warnings);
    assert!(rows.warnings[0].text.contains("tool 8's teeth are 1.5 mm apart along 6 mm, and the thread's pitch is 1 mm"), "{:?}", rows.warnings);
    assert!(close(fine.minor, 10.0 - 2.0 * THREAD_DEPTH) && fine.turns == 6 && close(fine.pitch, 1.0), "{} {}", fine.minor, fine.turns);
    // Three passes: 57.7%, 81.6% and all of the depth.
    let three = threaded(&ThreadOp { passes: Some(3), ..m10() }, &full).unwrap();
    let cut = THREAD_DEPTH * 1.5;
    let want = [1.5 - (1.0 - (1.0_f64 / 3.0).sqrt()) * cut, 1.5 - (1.0 - (2.0_f64 / 3.0).sqrt()) * cut, 1.5];
    assert!(three.passes.iter().zip(want).all(|(a, w)| close(*a, w)), "{:?}", three.passes);
}

#[test]
fn what_cannot_be_thread_milled_is_refused_with_the_reason() {
    let mill = {
        let mut t = thread_mill();
        (t.kind, t.geometry.thread_pitch) = (ToolKind::FlatEndMill, 0.0);
        t
    };
    let cases: Vec<(ThreadOp, Tool, &str)> = vec![
        (m10(), mill, "tool 8 has no thread pitch: give the thread's"),
        (ThreadOp { holes: vec![], ..m10() }, thread_mill(), "cuts 1 to 1000 holes"),
        (ThreadOp { holes: vec![[f64::NAN, 0.0]], ..m10() }, thread_mill(), "the holes' places"),
        // M8 x 1.25 is drilled to 6.647: the 7 mm tool does not go in.
        (ThreadOp { diameter: 8.0, pitch: Some(1.25), ..m10() }, thread_mill(), "does not go into a hole drilled for this thread (6.647 mm)"),
        (ThreadOp { diameter: 0.0, ..m10() }, thread_mill(), "major diameter"),
        (ThreadOp { pitch: Some(0.0), ..m10() }, thread_mill(), "the thread's pitch must be"),
        (ThreadOp { pitch: Some(f64::NAN), ..m10() }, thread_mill(), "the thread's pitch must be"),
        (ThreadOp { depth: 0.0, ..m10() }, thread_mill(), "the thread's depth must be above 0"),
        (ThreadOp { passes: Some(0), ..m10() }, thread_mill(), "1 to 20 passes"),
        (ThreadOp { passes: Some(21), ..m10() }, thread_mill(), "1 to 20 passes"),
        (ThreadOp { top: Some(5.0), ..m10() }, thread_mill(), "the retract height (5 mm) must be above the holes' top (5 mm)"),
        (ThreadOp { rpm: Some(0.0), ..m10() }, thread_mill(), "rpm must be above 0"),
        (ThreadOp { feed: Some(-1.0), ..m10() }, thread_mill(), "feed must be above 0"),
    ];
    for (op, tool, why) in cases {
        let e = threaded(&op, &tool).unwrap_err().to_string();
        assert!(e.contains(why), "{op:?}: {e}");
    }
}

/// M10 x 1.5 with its pitch given, at one speed and feed, for tools that have neither.
fn typed() -> ThreadOp {
    ThreadOp { pitch: Some(1.5), rpm: Some(3000.0), feed: Some(300.0), ..m10() }
}

#[test]
fn any_tool_that_fits_takes_a_turn_for_every_pitch_and_is_warned_of() {
    // The thread mill has one row of teeth. Every other kind as a 7 mm tool with 20 mm of flutes
    // goes the same way: how far apart its teeth are is not known.
    let row = cuts(&threaded(&typed(), &thread_mill()).unwrap().toolpath);
    let flat = {
        let mut t = thread_mill();
        (t.kind, t.geometry.thread_pitch, t.geometry.flute_length) = (ToolKind::FlatEndMill, 0.0, 20.0);
        (t.geometry.shank_diameter, t.geometry.shoulder_length) = (7.0, 0.0);
        t
    };
    for kind in KINDS.into_iter().filter(|kind| *kind != ToolKind::ThreadMill) {
        let tool = of_kind(&flat, kind);
        let d = threaded(&typed(), &tool).unwrap();
        assert_eq!((d.turns, cuts(&d.toolpath).len()), (4, row.len()), "{kind:?}");
        assert!(cuts(&d.toolpath).iter().zip(&row).all(|(a, b)| a.0 == b.0 && a.1 == b.1), "{kind:?}");
        let texts: Vec<&str> = d.warnings.iter().map(|warning| warning.text.as_str()).collect();
        assert!(texts.len() == 2 && texts[0].contains("not made to mill a thread"), "{kind:?}: {texts:?}");
        assert!(
            texts[1].contains("20 mm of flutes are longer than the pitch, 1.5 mm") && texts[1].contains("a plain hole 10 mm across"),
            "{texts:?}"
        );
        assert!(d.warnings.iter().all(|warning| warning.about == About::Tool));
        // No longer than the pitch, it cuts one thread alone.
        let mut narrow = tool.clone();
        narrow.geometry.flute_length = 1.5;
        assert_eq!(threaded(&typed(), &narrow).unwrap().warnings.len(), 1, "{kind:?}");
        // A tap's feed is its pitch's unless one is given. The others have no pitch to go by.
        let without = threaded(&ThreadOp { pitch: None, feed: None, ..typed() }, &tool);
        if kind == ToolKind::Tap {
            assert!(without.unwrap().warnings.iter().any(|warning| warning.text.contains("give the operation a feed")));
        } else {
            assert!(without.unwrap_err().to_string().contains("has no thread pitch"), "{kind:?}");
        }
    }
}

#[test]
fn an_end_mill_for_a_thread_mill_leaves_a_plain_hole_which_the_simulation_finds() {
    // 7 mm across with 20 mm of flutes round a hole of 8.376: it takes the wall away to 10 across,
    // where the part's is, as it is warned it can. The model has the drilled hole.
    let tool = {
        let mut t = thread_mill();
        (t.kind, t.geometry.thread_pitch, t.geometry.flute_length) = (ToolKind::FlatEndMill, 0.0, 20.0);
        t
    };
    let d = threaded(&typed(), &tool).unwrap();
    let hole = typed().holes[0];
    let stock = Bounds { min: p(hole[0] - 10.0, hole[1] - 10.0, -21.0), max: p(hole[0] + 10.0, hole[1] + 10.0, -1.0) };
    let blank = crate::sim::Simulation::new(stock, 0.1, 0.01).unwrap();
    let f = blank.stock.clone();
    let out = |k: usize| {
        let c = f.centre(k % f.nx, k / f.nx);
        (c.x - hole[0]).hypot(c.y - hole[1])
    };
    let part = (0..f.nx * f.ny).map(|k| if out(k) < 0.5 * d.minor { -22.0 } else { -1.0 }).collect();
    let mut sim = blank.with_part(part).unwrap();
    assert!(sim.cut(0, &d.toolpath, &tool).unwrap().gouges > 0);
    let cut = |k: &usize| sim.stock.heights[*k] < -1.0 - 1e-6;
    let widest = (0..f.nx * f.ny).filter(cut).map(out).fold(0.0, f64::max);
    assert!((widest - 5.0).abs() < 0.15, "{widest}");
}

#[test]
fn teeth_at_another_pitch_and_a_thread_past_the_reach_are_warned_of() {
    // Teeth 1.5 apart along 12 mm cut eight threads in a turn. At 1 mm they take a turn for each, as
    // a tool with one row does, and are warned of.
    let rows = {
        let mut t = thread_mill();
        t.geometry.flute_length = 12.0;
        t
    };
    let one = {
        let mut t = thread_mill();
        (t.geometry.flute_length, t.geometry.thread_pitch) = (1.0, 1.0);
        t
    };
    assert!(threaded(&m10(), &rows).unwrap().warnings.is_empty());
    let fine = ThreadOp { pitch: Some(1.0), ..typed() };
    let (d, by_one) = (threaded(&fine, &rows).unwrap(), threaded(&fine, &one).unwrap());
    assert!(by_one.warnings.is_empty() && cuts(&d.toolpath) == cuts(&by_one.toolpath));
    let [teeth] = d.warnings.as_slice() else { panic!("{:?}", d.warnings) };
    assert!(teeth.text.contains("teeth are 1.5 mm apart along 12 mm, and the thread's pitch is 1 mm"), "{teeth:?}");
    // Three rows along 4.5 mm are three rows at a pitch of 5 as well, which is longer than they are.
    let short = {
        let mut t = thread_mill();
        t.geometry.flute_length = 4.5;
        t
    };
    let coarse = threaded(&ThreadOp { diameter: 16.0, pitch: Some(5.0), depth: 10.0, ..typed() }, &short).unwrap();
    assert_eq!((coarse.warnings.len(), coarse.turns), (1, 2), "{:?}", coarse.warnings);
    assert!(coarse.warnings[0].text.contains("teeth are 1.5 mm apart along 4.5 mm, and the thread's pitch is 5 mm"), "{:?}", coarse.warnings);
    // The neck reaches 20 mm: a thread 19.625 deep is the deepest there is nothing to say of. One of
    // 19.8 is cut as with a longer tool. The simulation leaves a thread mill out, which is said.
    let deep = ThreadOp { depth: 19.8, ..m10() };
    assert!(threaded(&ThreadOp { depth: 19.625, ..m10() }, &thread_mill()).unwrap().warnings.is_empty());
    let longer = {
        let mut t = thread_mill();
        t.geometry.shoulder_length = 25.0;
        t
    };
    let d = threaded(&deep, &thread_mill()).unwrap();
    assert_eq!(d.toolpath, threaded(&deep, &longer).unwrap().toolpath);
    let [past] = d.warnings.as_slice() else { panic!("{:?}", d.warnings) };
    assert!(past.about == About::Depth && past.text.contains("more than the 20 mm tool 8 reaches down a hole"), "{past:?}");
    assert!(past.text.contains("The simulation can't show what it cuts") && !past.text.contains("check it in the simulation"), "{past:?}");
    // With no shoulder given, the wider shank of a tool that is no thread mill begins at its flutes'
    // end. As wide as the tool it goes down the hole with it.
    for (shank, warned) in [(8.0, 1), (7.0, 0)] {
        let mut t = thread_mill();
        (t.kind, t.geometry.thread_pitch) = (ToolKind::SlotCutter, 0.0);
        (t.geometry.shoulder_length, t.geometry.shank_diameter) = (0.0, shank);
        let d = threaded(&typed(), &t).unwrap();
        assert_eq!(d.warnings.iter().filter(|warning| warning.about == About::Depth).count(), warned, "{shank}: {:?}", d.warnings);
    }
}

#[test]
fn a_drilled_hole_and_a_pitch_say_which_thread_it_is() {
    // Every size up to an inch that the source lists a tap drill for: the major diameter in inches,
    // and the threads an inch and the drill of each of its series.
    let unified: [(f64, &[(f64, f64)]); 20] = [
        (0.060, &[(80.0, 0.047)]),
        (0.073, &[(64.0, 0.060), (72.0, 0.060)]),
        (0.086, &[(56.0, 0.070), (64.0, 0.070)]),
        (0.099, &[(48.0, 0.079), (56.0, 0.082)]),
        (0.112, &[(40.0, 0.089), (48.0, 0.094)]),
        (0.125, &[(40.0, 0.102), (44.0, 0.104)]),
        (0.138, &[(32.0, 0.107), (40.0, 0.113)]),
        (0.164, &[(32.0, 0.136), (36.0, 0.136)]),
        (0.190, &[(24.0, 0.150), (32.0, 0.159)]),
        (0.216, &[(24.0, 0.177), (28.0, 0.182), (32.0, 0.188)]),
        (0.250, &[(20.0, 0.201), (28.0, 0.213), (32.0, 0.219)]),
        (0.3125, &[(18.0, 0.257), (24.0, 0.272), (32.0, 0.281)]),
        (0.375, &[(16.0, 0.313), (24.0, 0.332), (32.0, 0.344)]),
        (0.4375, &[(14.0, 0.368), (20.0, 0.391), (28.0, 0.404)]),
        (0.5, &[(13.0, 0.422), (20.0, 0.453), (28.0, 0.469)]),
        (0.5625, &[(12.0, 0.484), (18.0, 0.500), (24.0, 0.516)]),
        (0.625, &[(11.0, 0.531), (18.0, 0.563), (24.0, 0.578)]),
        (0.75, &[(10.0, 0.656), (16.0, 0.688), (20.0, 0.703)]),
        (0.875, &[(9.0, 0.766), (14.0, 0.797), (20.0, 0.828)]),
        (1.0, &[(8.0, 0.875), (12.0, 0.922), (20.0, 0.953)]),
    ];
    let mut wrong = Vec::new();
    for (major, series) in unified {
        for &(per_inch, drill) in series {
            // The pitch as it is, and as it is typed in inches to four places.
            for pitch in [25.4 / per_inch, 25.4 * (1e4 / per_inch).round() / 1e4] {
                for hole in [25.4 * drill, 25.4 * major - 2.0 * THREAD_DEPTH * 25.4 / per_inch] {
                    let got = thread_size(hole, pitch) / 25.4;
                    if (got - major).abs() > 1e-9 {
                        wrong.push(format!("{major}-{per_inch} ({pitch} mm), a hole of {hole}: {got}"));
                    }
                }
            }
        }
    }
    // Bigger ones, two with four and a half threads an inch, in a hole as wide as the minor diameter.
    for (major, per_inch) in [(1.125, 7.0), (1.375, 6.0), (1.5, 12.0), (1.75, 5.0), (2.0, 4.5), (2.25, 4.5), (3.75, 4.0)] {
        let got = thread_size(25.4 * major - 2.0 * THREAD_DEPTH * 25.4 / per_inch, 25.4 / per_inch) / 25.4;
        if (got - major).abs() > 1e-9 {
            wrong.push(format!("{major}-{per_inch}: {got}"));
        }
    }
    // ISO metric, coarse and fine, in a hole one pitch narrower and in one as wide as the minor diameter.
    let metric = [
        (1.6, 0.35),
        (1.6, 0.2),
        (2.0, 0.4),
        (2.5, 0.45),
        (3.0, 0.5),
        (4.0, 0.7),
        (5.0, 0.8),
        (6.0, 1.0),
        (8.0, 1.25),
        (8.0, 1.0),
        (10.0, 1.5),
        (12.0, 1.75),
        (16.0, 2.0),
        (16.0, 1.5),
        (20.0, 2.5),
        (24.0, 3.0),
        (30.0, 3.5),
        (36.0, 4.0),
        (48.0, 5.0),
        (64.0, 6.0),
    ];
    for (major, pitch) in metric {
        for hole in [major - pitch, major - 2.0 * THREAD_DEPTH * pitch] {
            let got = thread_size(hole, pitch);
            if (got - major).abs() > 1e-9 {
                wrong.push(format!("M{major} x {pitch}, a hole of {hole}: {got}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    for v in [f64::NAN, f64::INFINITY, -1.0, 0.0, 5e-324, 1e300] {
        let _ = (thread_size(v, 1.5), thread_size(8.5, v), thread_size(v, v), thread_size(v, 25.4));
    }
}

#[test]
fn hostile_numbers_never_panic_and_a_thread_is_plain_json() {
    let bad = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1e300, 1e300, -1.0, 0.0, 1e-320, 5e-324, f64::MAX, f64::MIN];
    for &v in &bad {
        for field in 0..7 {
            let mut op = m10();
            match field {
                0 => op.diameter = v,
                1 => op.pitch = Some(v),
                2 => op.top = Some(v),
                3 => op.depth = v,
                4 => op.rpm = Some(v),
                5 => op.feed = Some(v),
                _ => op.holes = vec![[v, v]],
            }
            let _ = threaded(&op, &thread_mill());
        }
        let _ = m10().toolpath(Some(p(v, v, v)), &thread_mill(), &placed(), Some("aluminium"));
        for size in 0..4 {
            let mut tool = thread_mill();
            match size {
                0 => tool.geometry.diameter = v,
                1 => tool.geometry.thread_pitch = v,
                2 => tool.geometry.flute_length = v,
                _ => tool.geometry.shoulder_length = v,
            }
            if let Ok(d) = threaded(&m10(), &tool) {
                assert!(d.passes.iter().all(|a| a.is_finite() && *a > 0.0) && d.turns >= 1, "{v}: {d:?}");
            }
        }
    }
    for passes in [0, 1, 20, u32::MAX] {
        let _ = threaded(&ThreadOp { passes: Some(passes), ..m10() }, &thread_mill());
    }
    let op: ThreadOp = serde_json::from_str(r#"{"holes": [[10, 5]], "diameter": 10, "depth": 6}"#).unwrap();
    assert_eq!(op, m10());
    let op: ThreadOp = serde_json::from_str(r#"{"holes": [[0, 0]], "diameter": 8, "depth": 5, "pitch": 1.25, "hand": "left", "passes": 3}"#).unwrap();
    assert_eq!((op.pitch, op.hand, op.passes), (Some(1.25), ThreadHand::Left, Some(3)));
    assert!(serde_json::from_str::<ThreadOp>(r#"{"holes": [[0, 0]], "diameter": 8}"#).is_err());
    assert!(serde_json::from_str::<ThreadOp>(r#"{"holes": [[0, 0]], "diameter": 8, "depth": 5, "taper": 1}"#).is_err());
    assert_eq!(serde_json::from_value::<ThreadOp>(serde_json::to_value(&op).unwrap()).unwrap(), op);
}
