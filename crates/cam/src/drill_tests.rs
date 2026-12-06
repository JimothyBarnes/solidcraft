use std::f64::consts::PI;

use super::*;
use crate::feeds::GENERIC_MAX_RPM;
use crate::manufacture::{BoxAnchor, BoxOffsets, BoxSide, SafeHeights, Setup, SetupKind, Stock, Wcs, WcsOrientation, WcsOrigin};
use crate::placement::Bounds;
use crate::tool::{CuttingData, Holder, Overrides, ToolGeometry};

fn p(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

/// A 10 mm, 2-flute, 118° drill with 40 mm of flutes and data for aluminium: 100 m/min, 0.1 mm a
/// tooth. Its speed is 100 000 / (10 π) rev/min, its feed 0.1 x 2 a revolution.
fn drill10() -> Tool {
    Tool {
        id: None,
        number: 3,
        name: "10 mm drill".into(),
        kind: ToolKind::Drill,
        geometry: ToolGeometry {
            diameter: 10.0,
            corner_radius: 0.0,
            flute_length: 40.0,
            shoulder_length: 0.0,
            overall_length: 90.0,
            shank_diameter: 10.0,
            tip_angle: 118f64.to_radians(),
            tip_diameter: 0.0,
            thread_pitch: 0.0,
        },
        flutes: 2,
        holder: Holder { stick_out: 50.0, segments: vec![] },
        length_offset: 3,
        diameter_offset: 3,
        coolant: Coolant::Flood,
        cutting_data: vec![CuttingData { material: "aluminium".into(), surface_speed: 100.0, chip_load: 0.1, plunge_factor: 0.5, ramp_factor: 0.5 }],
        overrides: Overrides::default(),
        turning: None,
    }
}

const RPM: f64 = 100_000.0 / (10.0 * PI);

/// The vise setup on a 60 x 40 x 20 block with 1 mm of stock on top: the stock top is Z 0 in the
/// WCS and the part's top Z -1, clearance 25, retract 5.
fn placed() -> Placement {
    placed_with(1.0)
}

fn placed_with(on_top: f64) -> Placement {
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
        stock: Stock::RelativeBox { offsets: BoxOffsets { x_min: 1.0, x_max: 1.0, y_min: 1.0, y_max: 1.0, z_min: 0.0, z_max: on_top } },
        model_bodies: vec![],
        fixture_bodies: vec![],
        safe_heights: SafeHeights { clearance: 25.0, retract: 5.0 },
        operations: vec![],
    };
    setup.place(Bounds { min: p(0.0, 0.0, 0.0), max: p(60.0, 40.0, 20.0) }).unwrap()
}

fn op(holes: Vec<[f64; 2]>, depth: f64) -> DrillOp {
    DrillOp {
        holes,
        picked: vec![],
        points: vec![],
        order: HoleOrder::Nearest,
        top: None,
        depth,
        depth_to: DepthTo::Tip,
        r_above: None,
        between: Between::RPlane,
        cycle: DrillCycle::Peck { peck: 4.0 },
        rpm: None,
        feed: None,
    }
}

fn drilled(o: &DrillOp, tool: &Tool) -> Result<Drilled> {
    o.toolpath(None, tool, &placed(), Some("aluminium"))
}

#[test]
fn three_holes_drill_nearest_first_from_the_parts_top_with_the_tools_feeds() {
    // From (0, 0) the nearest is (5, 0), then (20, 0). 12 deep to the tip from the part's top (-1):
    // bottom -13. R 5: the setup's retract above the stock's top (0). Back to R between holes.
    let d = drilled(&op(vec![[0.0, 0.0], [20.0, 0.0], [5.0, 0.0]], 12.0), &drill10()).unwrap();
    assert!(close(d.rpm, RPM) && close(d.feed, 0.2 * RPM), "{} {}", d.rpm, d.feed);
    assert_eq!((d.bottom, d.r, d.clearance), (-13.0, 5.0, 25.0));
    let hole = |x: f64| Move::Drill { to: p(x, 0.0, -13.0), r: 5.0, retract: 5.0, cycle: DrillCycle::Peck { peck: 4.0 }, feed: d.feed };
    assert_eq!(d.toolpath.start, p(0.0, 0.0, 25.0));
    assert_eq!(
        d.toolpath.moves,
        vec![
            Move::ToolChange { tool: 3 },
            Move::Spindle { rpm: d.rpm, direction: SpindleDirection::Clockwise },
            Move::Coolant { mode: Coolant::Flood },
            Move::Rapid { to: p(0.0, 0.0, 25.0) },
            hole(0.0),
            hole(5.0),
            hole(20.0),
            Move::Rapid { to: p(20.0, 0.0, 25.0) },
            Move::Coolant { mode: Coolant::Off },
            Move::SpindleStop,
        ]
    );
    assert!(d.notes.is_empty(), "{:?}", d.notes);
    // As given keeps the list's order.
    let mut given = op(vec![[0.0, 0.0], [20.0, 0.0], [5.0, 0.0]], 12.0);
    given.order = HoleOrder::AsGiven;
    let d = drilled(&given, &drill10()).unwrap();
    let xs: Vec<f64> = d.toolpath.moves.iter().filter_map(|m| if let Move::Drill { to, .. } = m { Some(to.x) } else { None }).collect();
    assert_eq!(xs, vec![0.0, 20.0, 5.0]);
}

#[test]
fn a_holes_depth_is_the_parts_whatever_stock_is_on_it() {
    // 1 mm or 6 mm of stock on top: the WCS origin rides the stock top, but the hole ends 12 mm
    // below the part's top (Z 20 on the model, so Z 8) either way, and R stays 5 above the stock.
    for on_top in [1.0, 6.0] {
        let placement = placed_with(on_top);
        let d = op(vec![[0.0, 0.0]], 12.0).toolpath(None, &drill10(), &placement, Some("aluminium")).unwrap();
        assert_eq!(d.bottom + placement.origin.z, 8.0, "{on_top} mm on top");
        assert_eq!((d.r, d.r + placement.origin.z), (5.0, 25.0 + on_top), "{on_top} mm on top");
    }
    // With no stock on top the R plane is the retract height above the part itself.
    let d = op(vec![[0.0, 0.0]], 12.0).toolpath(None, &drill10(), &placed_with(0.0), Some("aluminium")).unwrap();
    assert_eq!((d.bottom, d.r), (-12.0, 5.0));
}

#[test]
fn heights_follow_the_operation_when_it_sets_them() {
    let mut o = op(vec![[0.0, 0.0], [10.0, 0.0]], 10.0);
    // To full diameter: the 118° point is 5 / tan(59°) longer.
    o.depth_to = DepthTo::FullDiameter;
    o.top = Some(-3.0);
    o.r_above = Some(2.0);
    o.between = Between::Clearance;
    let d = drilled(&o, &drill10()).unwrap();
    let point = 5.0 / 59f64.to_radians().tan();
    assert!(close(d.bottom, -13.0 - point), "{}", d.bottom);
    assert_eq!(d.r, -1.0);
    // Clamps in the way: up to clearance (25) between holes, so there is no rapid up after the last.
    let drills: Vec<&Move> = d.toolpath.moves.iter().filter(|m| matches!(m, Move::Drill { .. })).collect();
    assert!(drills.iter().all(|m| matches!(m, Move::Drill { retract, .. } if *retract == 25.0)));
    assert!(matches!(d.toolpath.moves.get(d.toolpath.moves.len() - 3), Some(Move::Drill { .. })));
    // A flat end mill has no point: full diameter is its tip.
    let mut mill = drill10();
    mill.kind = ToolKind::FlatEndMill;
    mill.geometry.tip_angle = 0.0;
    assert_eq!(drilled(&o, &mill).unwrap().bottom, -13.0);
}

#[test]
fn feeds_given_or_derived_and_capped_are_said_so() {
    let mut o = op(vec![[0.0, 0.0]], 5.0);
    // Both given: used as they are.
    o.rpm = Some(1200.0);
    o.feed = Some(90.0);
    let d = drilled(&o, &drill10()).unwrap();
    assert_eq!((d.rpm, d.feed), (1200.0, 90.0));
    // Only the speed given: the feed keeps the tool's chip, 0.2 mm a revolution.
    o.feed = None;
    let d = drilled(&o, &drill10()).unwrap();
    assert!(close(d.feed, 240.0), "{}", d.feed);
    // A 1 mm drill would spin at 31 831 rev/min: capped at the generic 10 000, and noted.
    let mut small = drill10();
    small.geometry.diameter = 1.0;
    small.geometry.shank_diameter = 1.0;
    small.cutting_data[0].chip_load = 0.02;
    let d = drilled(&op(vec![[0.0, 0.0]], 5.0), &small).unwrap();
    assert_eq!(d.rpm, GENERIC_MAX_RPM);
    assert!(close(d.feed, 0.04 * GENERIC_MAX_RPM), "{}", d.feed);
    assert!(d.notes.iter().any(|n| n.contains("capped at 10000 rpm")), "{:?}", d.notes);
    // The same drill in a setup on the Haas VF-4SS (decision 0036): its spindle's 12 000, and
    // the feed keeps the chip.
    let mut haas = placed();
    haas.max_rpm = crate::machine::machine(Some("haas_vf4ss")).unwrap().max_rpm;
    let d = op(vec![[0.0, 0.0]], 5.0).toolpath(None, &small, &haas, Some("aluminium")).unwrap();
    assert_eq!(d.rpm, 12_000.0);
    assert!(close(d.feed, 0.04 * 12_000.0) && d.notes.iter().any(|n| n.contains("capped at 12000 rpm")), "{} {:?}", d.feed, d.notes);
    // A plunging end mill feeds at its plunge feed: 3 flutes at 0.05, half of it.
    let mut mill = drill10();
    mill.kind = ToolKind::FlatEndMill;
    mill.geometry.tip_angle = 0.0;
    mill.flutes = 3;
    mill.cutting_data[0].chip_load = 0.05;
    let d = drilled(&op(vec![[0.0, 0.0]], 5.0), &mill).unwrap();
    assert!(close(d.feed, 0.5 * 0.15 * RPM), "{}", d.feed);
    // The tool's numbers are used whatever the material; with none, the error says both ways out.
    let placement = placed();
    let of = |material: Option<&str>| op(vec![[0.0, 0.0]], 5.0).toolpath(None, &drill10(), &placement, material).unwrap();
    assert!(of(None) == of(Some("aluminium")) && of(Some("steel")) == of(Some("aluminium")));
    let plain = Tool { cutting_data: vec![], ..drill10() };
    let e = op(vec![[0.0, 0.0]], 5.0).toolpath(None, &plain, &placement, None).unwrap_err().to_string();
    assert!(e.contains("give the tool its speed and feed per tooth") && e.contains("rpm and feed"), "{e}");
}

#[test]
fn what_a_tool_or_the_heights_cannot_do_is_refused() {
    let tap = {
        let mut t = drill10();
        t.kind = ToolKind::Tap;
        t.geometry.tip_angle = 0.0;
        t.geometry.thread_pitch = 1.5;
        t
    };
    let base = op(vec![[0.0, 0.0]], 5.0);
    let with = |f: &dyn Fn(&mut DrillOp)| {
        let mut o = base.clone();
        f(&mut o);
        o
    };
    let cases: Vec<(DrillOp, Tool, &str)> = vec![
        (with(&|o| o.cycle = DrillCycle::Tap { pitch: 0.0 }), drill10(), "the tap cycle goes by its pitch"),
        (with(&|o| o.cycle = DrillCycle::Tap { pitch: f64::NAN }), tap.clone(), "the tap cycle goes by its pitch"),
        (with(&|o| (o.cycle, o.feed) = (DrillCycle::Tap { pitch: 1.5 }, Some(100.0))), tap.clone(), "give the speed (rpm), not a feed"),
        (
            with(&|o| o.cycle = DrillCycle::Tap { pitch: 0.0 }),
            {
                let mut t = tap.clone();
                t.geometry.thread_pitch = 0.0;
                t
            },
            "the tap cycle goes by its pitch",
        ),
        (with(&|o| o.holes.clear()), drill10(), "1 to 10000 holes"),
        (with(&|o| o.holes = vec![[f64::NAN, 0.0]]), drill10(), "finite"),
        (with(&|o| o.top = Some(f64::INFINITY)), drill10(), "top"),
        (with(&|o| o.depth = 0.0), drill10(), "depth"),
        (with(&|o| o.depth = f64::NAN), drill10(), "depth"),
        (with(&|o| o.r_above = Some(0.0)), drill10(), "R plane"),
        (with(&|o| o.r_above = Some(30.0)), drill10(), "above the clearance height"),
        (with(&|o| o.rpm = Some(-1.0)), drill10(), "rpm"),
        (with(&|o| o.feed = Some(f64::NAN)), drill10(), "feed"),
        (with(&|o| o.cycle = DrillCycle::Peck { peck: 0.0 }), drill10(), "peck"),
        // Holes, holes picked and points picked are three ways of saying where: one at a time.
        (with(&|o| o.picked = vec![[0.0, 0.0, 0.0]]), drill10(), "one of them, not several"),
        (with(&|o| (o.holes, o.points) = (vec![], vec![[0.0, 0.0, f64::NAN]])), drill10(), "points picked must be finite"),
        (with(&|o| (o.holes, o.picked) = (vec![], vec![[0.0, 0.0, 0.0]; 10_001])), drill10(), "1 to 10000 holes"),
        (with(&|o| (o.holes, o.points, o.top) = (vec![], vec![[0.0, 0.0, 0.0]], Some(-1.0))), drill10(), "their own tops"),
        // A point has no bottom of its own to go to: its depth is the operation's.
        (with(&|o| (o.holes, o.points, o.depth) = (vec![], vec![[0.0, 0.0, 0.0]], 0.0)), drill10(), "depth"),
        // Holes picked are found on the model by the engine, not here.
        (with(&|o| (o.holes, o.picked) = (vec![], vec![[0.0, 0.0, 0.0]])), drill10(), "found there"),
    ];
    for (o, tool, expect) in cases {
        let e = drilled(&o, &tool).unwrap_err().to_string();
        assert!(e.contains(expect), "{o:?}: {e:?} does not mention {expect:?}");
    }
}

#[test]
fn a_drill_operation_is_plain_json_with_defaults() {
    let o: DrillOp = serde_json::from_str(r#"{"holes": [[1, 2]], "depth": 8, "cycle": {"type": "drill", "dwell": 0}}"#).unwrap();
    assert_eq!((o.order, o.depth_to, o.between, o.top, o.r_above), (HoleOrder::Nearest, DepthTo::Tip, Between::RPlane, None, None));
    assert!(serde_json::from_str::<DrillOp>(r#"{"holes": [], "depth": 8, "cycle": {"type": "drill", "dwell": 0}, "spin": 1}"#).is_err());
    let back: DrillOp = serde_json::from_value(serde_json::to_value(&o).unwrap()).unwrap();
    assert_eq!(back, o);
}

#[test]
fn many_holes_are_ordered_without_trouble() {
    // A 100 x 100 grid, listed column by column: nearest-first visits every hole once.
    let holes: Vec<[f64; 2]> = (0..100).flat_map(|i| (0..100).map(move |j| [f64::from(i) * 5.0, f64::from(j) * 5.0])).collect();
    let d = drilled(&op(holes, 5.0), &drill10()).unwrap();
    let drilled_holes = d.toolpath.moves.iter().filter(|m| matches!(m, Move::Drill { .. })).count();
    assert_eq!(drilled_holes, MAX_HOLES);
    // Each step is to a neighbour 5 mm away: 9 999 steps, 49 995 mm across at R.
    let s = d.toolpath.stats().unwrap();
    assert!(s.rapid_length > 49_995.0, "{}", s.rapid_length);
}

#[test]
fn a_tap_turns_a_whole_number_of_times_a_minute_and_feeds_one_pitch_a_turn() {
    // An M10 x 1.5 tap with data for aluminium at 10 m/min: 10 000 / (10 pi) = 318.3 rev/min,
    // taken as 318, and 1.5 x 318 = 477 mm/min. 12 deep from the part's top, back to R.
    let tap = {
        let mut t = drill10();
        (t.kind, t.name) = (ToolKind::Tap, "M10 x 1.5 tap".into());
        (t.geometry.tip_angle, t.geometry.thread_pitch) = (0.0, 1.5);
        t.cutting_data[0].surface_speed = 10.0;
        t
    };
    let tapping = DrillOp { cycle: DrillCycle::Tap { pitch: 1.5 }, ..op(vec![[0.0, 0.0], [20.0, 0.0]], 12.0) };
    let d = drilled(&tapping, &tap).unwrap();
    assert_eq!((d.rpm, d.feed, d.bottom, d.r), (318.0, 477.0, -13.0, 5.0));
    let hole = |x: f64| Move::Drill { to: p(x, 0.0, -13.0), r: 5.0, retract: 5.0, cycle: DrillCycle::Tap { pitch: 1.5 }, feed: 477.0 };
    assert_eq!(
        d.toolpath.moves,
        vec![
            Move::ToolChange { tool: 3 },
            Move::Spindle { rpm: 318.0, direction: SpindleDirection::Clockwise },
            Move::Coolant { mode: Coolant::Flood },
            Move::Rapid { to: p(0.0, 0.0, 25.0) },
            hole(0.0),
            hole(20.0),
            Move::Rapid { to: p(20.0, 0.0, 25.0) },
            Move::Coolant { mode: Coolant::Off },
            Move::SpindleStop,
        ]
    );
    // A speed typed in is used, to the whole turn, and the feed follows it.
    let d = drilled(&DrillOp { rpm: Some(250.4), ..tapping.clone() }, &tap).unwrap();
    assert_eq!((d.rpm, d.feed), (250.0, 375.0));
    // It posts as G84 and reads back as the tapped holes it is.
    let ctx = crate::ProgramContext { program_number: 7, program_name: "Tapped".into(), ..crate::ProgramContext::default() };
    let posted = crate::Post::builtin("haas_mill").unwrap().write(&drilled(&tapping, &tap).unwrap().toolpath, &ctx).unwrap();
    assert!(posted.text.contains("\nS318 M3\n") && posted.text.contains("\nG99 G84 X0. Y0. Z-13. R5. F477.\nX20. Y0.\nG80\n"), "{}", posted.text);
}

/// An M10 x 1.5 tap with data for aluminium at 10 m/min: 318 whole turns a minute.
fn tap10() -> Tool {
    let mut t = drill10();
    (t.kind, t.name) = (ToolKind::Tap, "M10 x 1.5 tap".into());
    (t.geometry.tip_angle, t.geometry.thread_pitch) = (0.0, 1.5);
    t.cutting_data[0].surface_speed = 10.0;
    t
}

#[test]
fn a_tap_in_another_cycle_goes_as_the_cycle_does_and_is_warned_of() {
    // 12 deep from the part's top at Z -1, from R 5. What each cycle does on the way out, as plain
    // moves: the heights it goes up to at the feed, and the ones it goes up to at rapid.
    let up = |d: &Drilled| {
        let mut out: (Vec<f64>, Vec<f64>) = (vec![], vec![]);
        for m in &d.toolpath.moves {
            let Move::Drill { to, r, retract, cycle, feed } = *m else { continue };
            let mut plain = Vec::new();
            crate::cycle::expand(p(to.x, to.y, r), to, r, retract, cycle, feed, &crate::cycle::CycleMotion::default(), &mut plain);
            let mut z = r;
            for m in plain {
                match m {
                    Move::Linear { to, .. } if to.z > z => out.0.push(to.z),
                    Move::Rapid { to } if to.z > z && z < -1.0 => out.1.push(to.z),
                    _ => {}
                }
                z = match m {
                    Move::Linear { to, .. } | Move::Rapid { to } => to.z,
                    _ => z,
                };
            }
        }
        out
    };
    let of = |cycle: DrillCycle, feed: Option<f64>| drilled(&DrillOp { cycle, feed, ..op(vec![[0.0, 0.0]], 12.0) }, &tap10()).unwrap();
    // Its own cycle: back out at the feed, and nothing to check.
    let own = of(DrillCycle::Tap { pitch: 1.5 }, None);
    assert_eq!((own.rpm, own.feed, up(&own), own.warnings.len()), (318.0, 477.0, (vec![5.0], vec![]), 0));
    // Fed back out with the spindle turning as it was: the same speed and feed unless one is given, and
    // what the feed has to be.
    let cycle = DrillCycle::Ream { dwell: 0.0 };
    let head = of(cycle, None);
    assert_eq!((head.rpm, head.feed, up(&head)), (318.0, 477.0, (vec![5.0], vec![])));
    let [warning] = head.warnings.as_slice() else { panic!("{:?}", head.warnings) };
    assert!(warning.about == About::Passes && warning.text.contains("only a self-reversing tapping head works like that"), "{warning:?}");
    assert!(warning.text.ends_with("1.5 mm x 318 rpm = 477.0 mm/min"), "{warning:?}");
    // There is one direction the spindle is ever told to turn.
    let turns = |d: &Drilled| d.toolpath.moves.iter().filter(|m| matches!(m, Move::Spindle { .. })).count();
    assert_eq!((turns(&own), turns(&head)), (1, 1));
    let fast = of(cycle, Some(500.0));
    assert_eq!((fast.rpm, fast.feed), (318.0, 500.0));
    assert!(
        fast.warnings[0].text.ends_with("= 477.0 mm/min, and it is 500.0 mm/min: that tears the thread or breaks the tap"),
        "{:?}",
        fast.warnings
    );
    // As near as a program's decimals are, there is nothing more to say.
    assert!(of(cycle, Some(477.2)).warnings[0].text.ends_with("= 477.0 mm/min"));
    // The others come up at rapid out of the thread, and that is what is said.
    for (cycle, rapid) in [
        (DrillCycle::Drill { dwell: 0.0 }, vec![5.0]),
        (DrillCycle::Peck { peck: 20.0 }, vec![5.0]),
        (DrillCycle::ChipBreak { peck: 20.0 }, vec![5.0]),
    ] {
        let d = of(cycle, None);
        assert_eq!((d.rpm, d.feed, up(&d)), (318.0, 477.0, (vec![], rapid)), "{cycle:?}");
        let [warning] = d.warnings.as_slice() else { panic!("{cycle:?}: {:?}", d.warnings) };
        assert!(
            warning.about == About::Passes && warning.text.contains("pulls it back at rapid while it is in its thread: that breaks the tap"),
            "{warning:?}"
        );
    }
}

#[test]
fn any_tool_takes_the_tap_cycle_at_its_pitch_and_is_warned_of() {
    let at = |pitch: f64| DrillOp { cycle: DrillCycle::Tap { pitch }, rpm: Some(500.4), ..op(vec![[0.0, 0.0]], 12.0) };
    // A tap at its own pitch, and at another: it goes by the cycle's.
    let (own, other) = (drilled(&at(1.5), &tap10()).unwrap(), drilled(&at(1.25), &tap10()).unwrap());
    assert_eq!((own.rpm, own.feed, own.warnings.len(), other.rpm, other.feed), (500.0, 750.0, 0, 500.0, 625.0));
    let [warning] = other.warnings.as_slice() else { panic!("{:?}", other.warnings) };
    assert!(
        warning.about == About::Passes && warning.text.contains("a pitch of 1.5 mm, and the tap cycle feeds it 1.25 mm each turn"),
        "{warning:?}"
    );
    // Every other kind goes as the tap does, and is warned of once: as no tap, not as no drill.
    for kind in crate::warning::testing::KINDS.into_iter().filter(|kind| *kind != ToolKind::Tap) {
        let flat = {
            let mut t = drill10();
            (t.kind, t.geometry.tip_angle) = (ToolKind::FlatEndMill, 0.0);
            t
        };
        let d = drilled(&at(1.5), &crate::warning::testing::of_kind(&flat, kind)).unwrap();
        assert_eq!((d.toolpath, d.warnings.len()), (own.toolpath.clone(), 1), "{kind:?}");
        let text = &d.warnings[0].text;
        assert!(text.contains("not saved as a tap: the tap cycle feeds it 1.5 mm each turn, and turns the spindle the other way"), "{text}");
    }
}

#[test]
fn what_the_haas_post_writes_for_a_tap_in_each_cycle() {
    // 12 deep at 500 rev/min, in mm and, for 20 an inch, in inches: G84 as it has been, and G85 with the
    // spindle started once, clockwise, and no other word about it.
    let ctx = |units| crate::ProgramContext { program_number: 7, program_name: "Taps".into(), units, ..crate::ProgramContext::default() };
    let inch = {
        let mut t = tap10();
        (t.geometry.diameter, t.geometry.thread_pitch) = (6.35, 1.27);
        t
    };
    let cases = [
        (tap10(), DrillCycle::Tap { pitch: 1.5 }, crate::LengthUnit::Millimetre, "G99 G84 X0. Y0. Z-13. R5. F750."),
        (tap10(), DrillCycle::Ream { dwell: 0.0 }, crate::LengthUnit::Millimetre, "G99 G85 X0. Y0. Z-13. R5. F750."),
        (tap10(), DrillCycle::Drill { dwell: 0.0 }, crate::LengthUnit::Millimetre, "G99 G81 X0. Y0. Z-13. R5. F750."),
        (inch.clone(), DrillCycle::Tap { pitch: 1.27 }, crate::LengthUnit::Inch, "G99 G84 X0. Y0. Z-0.5118 R0.1969 F25."),
        (inch, DrillCycle::Ream { dwell: 0.0 }, crate::LengthUnit::Inch, "G99 G85 X0. Y0. Z-0.5118 R0.1969 F25."),
    ];
    for (tool, cycle, units, line) in cases {
        let d = drilled(&DrillOp { cycle, rpm: Some(500.0), ..op(vec![[0.0, 0.0]], 12.0) }, &tool).unwrap();
        let text = crate::Post::builtin("haas_mill").unwrap().write(&d.toolpath, &ctx(units)).unwrap().text;
        assert!(text.contains(&format!("\n{line}\n")), "{line}:\n{text}");
        // (M30 ends the program.)
        assert_eq!((text.matches("M3\n").count(), text.matches("M4\n").count()), (1, 0), "{text}");
    }
}

/// Three holes of a stepped part, as the engine gives holes picked on the model (decision 0040 of
/// the CAM work), as listed: one on a step 6 below the part's top (-7), 5 deep to the full
/// diameter; one from the part's top (-1), 12 deep to the tip; and one at the floor of a pocket
/// (-11), 4 deep.
fn stepped() -> [HoleAt; 3] {
    [
        HoleAt { at: [10.0, 0.0], top: -7.0, depth: 5.0, depth_to: DepthTo::FullDiameter },
        HoleAt { at: [0.0, 0.0], top: -1.0, depth: 12.0, depth_to: DepthTo::Tip },
        HoleAt { at: [20.0, 0.0], top: -11.0, depth: 4.0, depth_to: DepthTo::Tip },
    ]
}

#[test]
fn holes_of_their_own_heights_go_each_to_its_own_bottom_and_cross_at_the_highest_r_plane() {
    let mut o = op(vec![], 0.0);
    o.order = HoleOrder::AsGiven;
    // R 2 above each hole's own top: -5, 1 and -9. The tool goes across at 1, the highest, so that
    // it never runs into the part above a lower hole; down there first, as the first hole's R is lower.
    o.r_above = Some(2.0);
    let point = 5.0 / 59f64.to_radians().tan();
    let d = o.toolpath_of(&stepped(), None, &drill10(), &placed(), Some("aluminium")).unwrap();
    assert!(close(d.bottom, -12.0 - point) && d.r == 1.0, "{} {}", d.bottom, d.r);
    let hole = |x: f64, z: f64, r: f64| Move::Drill { to: p(x, 0.0, z), r, retract: 1.0, cycle: DrillCycle::Peck { peck: 4.0 }, feed: d.feed };
    assert_eq!(
        d.toolpath.moves,
        vec![
            Move::ToolChange { tool: 3 },
            Move::Spindle { rpm: d.rpm, direction: SpindleDirection::Clockwise },
            Move::Coolant { mode: Coolant::Flood },
            Move::Rapid { to: p(10.0, 0.0, 25.0) },
            Move::Rapid { to: p(10.0, 0.0, 1.0) },
            hole(10.0, -12.0 - point, -5.0),
            hole(0.0, -13.0, 1.0),
            hole(20.0, -15.0, -9.0),
            Move::Rapid { to: p(20.0, 0.0, 25.0) },
            Move::Coolant { mode: Coolant::Off },
            Move::SpindleStop,
        ]
    );
    // Each hole posts as a canned cycle that returns to its own R plane (G99) or to where it
    // started (G98), and the program reads back as the toolpath, on both kinds of control.
    let ctx = crate::ProgramContext { program_number: 8, program_name: "Stepped".into(), ..crate::ProgramContext::default() };
    for post in ["haas_mill", "fanuc_mill"] {
        let posted = crate::Post::builtin(post).unwrap().write(&d.toolpath, &ctx).unwrap();
        assert!(posted.notes.iter().all(|n| !n.contains("plain moves")), "{post}: {:?}", posted.notes);
        let text = posted.text;
        assert!(text.contains("G98 G83 X10. Y0. Z-15.004 R-5. Q4. F") && text.contains("G99 G83 X0. Y0. Z-13. R1. Q4. F"), "{post}: {text}");
        assert!(text.contains("G98 G83 X20. Y0. Z-15. R-9. Q4. F"), "{post}: {text}");
    }
    // The same R plane for all (the setup's retract height): as one height of holes always was,
    // straight down from the clearance height to the first.
    o.r_above = None;
    let d = o.toolpath_of(&stepped(), None, &drill10(), &placed(), Some("aluminium")).unwrap();
    assert_eq!(d.r, 5.0);
    assert!(matches!(d.toolpath.moves.get(4), Some(Move::Drill { r: 5.0, retract: 5.0, .. })), "{:?}", d.toolpath.moves);
    // Over clamps: up to the clearance height between holes, from each hole's own R plane.
    (o.r_above, o.between) = (Some(2.0), Between::Clearance);
    let d = o.toolpath_of(&stepped(), None, &drill10(), &placed(), Some("aluminium")).unwrap();
    let drills: Vec<(f64, f64)> =
        d.toolpath.moves.iter().filter_map(|m| if let Move::Drill { r, retract, .. } = m { Some((*r, *retract)) } else { None }).collect();
    assert_eq!(drills, vec![(-5.0, 25.0), (1.0, 25.0), (-9.0, 25.0)]);
    assert!(matches!(d.toolpath.moves.get(4), Some(Move::Drill { .. })));
}

#[test]
fn holes_past_the_flutes_are_warned_of_and_the_simulation_shows_a_shank_that_is_too_wide() {
    // 15 deep to the tip, with 10 mm of flutes.
    let cut = |flutes: f64, shank: f64, cycle: DrillCycle| {
        let mut tool = drill10();
        (tool.geometry.flute_length, tool.geometry.shank_diameter) = (flutes, shank);
        let d = DrillOp { depth_to: DepthTo::Tip, cycle, ..op(vec![[0.0, 0.0]], 15.0) };
        let d = drilled(&d, &tool).unwrap();
        let mut sim = crate::sim::Simulation::new(placed().stock, 0.25, 0.01).unwrap();
        sim.cut(1, &d.toolpath, &tool).unwrap();
        let said = d.warnings.iter().filter(|w| w.about == About::Depth && w.text.contains("past tool 3's 10 mm of flutes: chips can pack")).count();
        (d.toolpath, said, d.warnings.len(), sim.body_hit_count > 0)
    };
    for cycle in [DrillCycle::Drill { dwell: 0.0 }, DrillCycle::Peck { peck: 4.0 }, DrillCycle::ChipBreak { peck: 4.0 }] {
        let (path, said, all, hit) = cut(10.0, 14.0, cycle);
        assert_eq!((said, all, hit), (1, 1, true), "{cycle:?}");
        // A shank as wide as the drill follows it down. Chips can pack all the same, and the path is the one a long drill takes.
        assert_eq!(cut(10.0, 10.0, cycle), (path.clone(), 1, 1, false), "{cycle:?}");
        assert_eq!(cut(40.0, 10.0, cycle), (path, 0, 0, false), "{cycle:?}");
    }
}

#[test]
fn holes_of_their_own_heights_are_warned_of_by_the_deepest_and_refused_by_the_highest() {
    let o = op(vec![], 0.0);
    let mut holes = stepped();
    // 41 deep to the tip is past 40 mm of flutes: that hole is named, in a warning.
    holes[2].depth = 41.0;
    let d = o.toolpath_of(&holes, None, &drill10(), &placed(), Some("aluminium")).unwrap();
    assert!(d.warnings.len() == 1 && d.warnings[0].about == About::Depth, "{:?}", d.warnings);
    let text = &d.warnings[0].text;
    assert!(text.starts_with("the deepest hole (X 20.000 mm Y 0.000 mm) goes 41 mm deep, past tool 3's 40 mm of flutes"), "{text}");
    // R 2 above a hole on a boss 24 up is above the clearance height (25).
    let mut o = op(vec![], 0.0);
    o.r_above = Some(2.0);
    let holes = [HoleAt { at: [0.0, 0.0], top: 24.0, depth: 5.0, depth_to: DepthTo::Tip }];
    let e = o.toolpath_of(&holes, None, &drill10(), &placed(), Some("aluminium")).unwrap_err().to_string();
    assert!(e.contains("the R plane (26 mm) is above the clearance height (25 mm)"), "{e}");
    let bad = |h: HoleAt| o.toolpath_of(&[h], None, &drill10(), &placed(), Some("aluminium")).unwrap_err().to_string();
    let h = HoleAt { at: [0.0, 0.0], top: 0.0, depth: 5.0, depth_to: DepthTo::Tip };
    assert!(bad(HoleAt { depth: 0.0, ..h }).contains("depth"));
    assert!(bad(HoleAt { top: f64::NAN, ..h }).contains("finite"));
    assert!(bad(HoleAt { at: [1e300, 0.0], ..h }).contains("finite"));
    assert!(o.toolpath_of(&[], None, &drill10(), &placed(), Some("aluminium")).unwrap_err().to_string().contains("1 to 10000 holes"));
}

#[test]
fn holes_picked_and_points_are_plain_json_too() {
    let o: DrillOp = serde_json::from_str(r#"{"picked": [[1, 2, 3]], "cycle": {"type": "drill", "dwell": 0}}"#).unwrap();
    assert_eq!((o.picked.clone(), o.depth, o.holes.len()), (vec![[1.0, 2.0, 3.0]], 0.0, 0));
    assert!(o.validate().is_ok());
    let json = serde_json::to_string(&o).unwrap();
    assert!(!json.contains("holes") && !json.contains("points") && json.contains("picked"), "{json}");
    let o: DrillOp = serde_json::from_str(r#"{"points": [[1, 2, 3]], "depth": 2, "cycle": {"type": "drill", "dwell": 0}}"#).unwrap();
    assert_eq!(serde_json::from_value::<DrillOp>(serde_json::to_value(&o).unwrap()).unwrap(), o);
}

#[test]
fn any_tool_drills_to_its_full_diameter_and_one_not_made_to_is_warned_of() {
    let of = |kind: ToolKind, tip_angle: f64, tip_diameter: f64, corner_radius: f64| {
        let mut t = drill10();
        t.kind = kind;
        (t.geometry.tip_angle, t.geometry.tip_diameter, t.geometry.corner_radius) = (tip_angle, tip_diameter, corner_radius);
        t
    };
    // All 10 mm across: a 118 degree point, a 90 degree one with a flat 2 mm across (4 mm long),
    // a ball, a corner of 2, and a flat end.
    let tools = [
        (drill10(), 5.0 / (59.0_f64.to_radians()).tan(), None),
        (of(ToolKind::ChamferMill, PI / 2.0, 2.0, 0.0), 4.0, Some("a chamfer mill")),
        (of(ToolKind::BallEndMill, 0.0, 0.0, 5.0), 5.0, Some("a ball end mill")),
        (of(ToolKind::BullNoseEndMill, 0.0, 0.0, 2.0), 2.0, Some("a bull nose end mill")),
        (of(ToolKind::FlatEndMill, 0.0, 0.0, 0.0), 0.0, Some("a flat end mill")),
        (of(ToolKind::FaceMill, 0.0, 0.0, 0.0), 0.0, Some("a face mill")),
    ];
    for (tool, point, warned) in tools {
        let to = |depth_to: DepthTo| drilled(&DrillOp { depth_to, ..op(vec![[0.0, 0.0]], 5.0) }, &tool).unwrap();
        let (tip, full) = (to(DepthTo::Tip), to(DepthTo::FullDiameter));
        assert!(close(tool.point_length(), point) && (tip.bottom - full.bottom - point).abs() < 1e-9, "{:?}: {}", tool.kind, tool.point_length());
        match warned {
            Some(kind) => {
                assert!(
                    full.warnings.iter().filter(|w| w.text.contains(&format!("tool 3 is {kind}, not a drill"))).count() == 1,
                    "{:?}",
                    full.warnings
                )
            }
            None => assert!(!full.warnings.iter().any(|w| w.text.contains("not a drill")), "{:?}", full.warnings),
        }
    }
    // A dovetail is widest at its tip: its angle is no point.
    assert_eq!(of(ToolKind::Dovetail, PI / 3.0, 0.0, 0.0).point_length(), 0.0);
    // Those the simulation can't show say so too; those made for holes are not warned of.
    for kind in [ToolKind::ThreadMill, ToolKind::SlotCutter, ToolKind::Dovetail, ToolKind::Lollipop] {
        let warning = drilling_warning(&of(kind, 0.0, 0.0, 0.0)).unwrap_or_default();
        assert!(warning.contains("not a drill") && warning.contains("simulation can't show"), "{kind:?}: {warning}");
        assert!(op(vec![[0.0, 0.0]], 5.0).validate().is_ok(), "{kind:?}");
    }
    for kind in [ToolKind::Drill, ToolKind::SpotDrill, ToolKind::Reamer, ToolKind::Tap] {
        assert_eq!(drilling_warning(&of(kind, 0.0, 0.0, 0.0)), None, "{kind:?}");
    }
}
