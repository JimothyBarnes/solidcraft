use std::f64::consts::PI;

use super::*;
use crate::manufacture::{BoxAnchor, BoxOffsets, BoxSide, SafeHeights, Setup, SetupKind, Stock, Wcs, WcsOrientation, WcsOrigin};
use crate::placement::Bounds;
use crate::sim::Simulation;
use crate::tool::{CuttingData, Holder, Overrides, ToolGeometry};
use crate::warning::About;

fn p(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

/// Tool 4: a 20 mm, 4-flute flat end mill with 30 mm of flutes and data for aluminium (200 m/min,
/// 0.05 mm a tooth, plunging at half): 200 000 / (20 π) rev/min, 0.2 mm a revolution.
fn mill20() -> Tool {
    Tool {
        number: 4,
        name: "20 mm flat end mill".into(),
        kind: ToolKind::FlatEndMill,
        geometry: ToolGeometry {
            diameter: 20.0,
            corner_radius: 0.0,
            flute_length: 30.0,
            shoulder_length: 0.0,
            overall_length: 100.0,
            shank_diameter: 20.0,
            tip_angle: 0.0,
            tip_diameter: 0.0,
            thread_pitch: 0.0,
        },
        flutes: 4,
        holder: Holder { stick_out: 50.0, segments: vec![] },
        length_offset: 4,
        diameter_offset: 4,
        coolant: Coolant::Flood,
        cutting_data: vec![CuttingData { material: "aluminium".into(), surface_speed: 200.0, chip_load: 0.05, plunge_factor: 0.5, ramp_factor: 0.5 }],
        overrides: Overrides::default(),
    }
}

const RPM: f64 = 200_000.0 / (20.0 * PI);

/// The vise setup on a 60 x 40 x 20 block with `on_top` mm of stock over it. With 1 mm: the stock
/// is X -31 to 31, Y -21 to 21 in the WCS, its top Z 0, the model's top Z -1; clearance 25, retract 5.
fn placed(on_top: f64) -> Placement {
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

fn faced(op: &FaceOp, tool: &Tool) -> Result<Faced> {
    op.toolpath(None, tool, &placed(1.0), Some("aluminium"))
}

/// The cutting passes: every feed move along X at a level, as (from x, to x, y, z).
fn cuts(path: &Toolpath) -> Vec<(f64, f64, f64, f64)> {
    let mut at = path.start;
    let mut out = Vec::new();
    for m in &path.moves {
        if let Move::Linear { to, .. } = m
            && to.x != at.x
        {
            out.push((at.x, to.x, to.y, to.z));
        }
        at = m.end(at);
    }
    out
}

#[test]
fn facing_takes_the_stock_top_down_to_the_part_in_zig_zag_passes() {
    // 1 mm to take off, in one level at Z -1. Stepover 14 (70% of 20): the first pass at
    // Y 21 + 10 - 14 = 17 and the last at -17, 34 apart, so three gaps of 34/3. Each pass runs
    // from X -43 to 43: the stock's 31, the tool's radius 10 and 2 clear.
    let d = faced(&FaceOp::default(), &mill20()).unwrap();
    let (y1, y2) = (17.0 - 34.0 * 1.0 / 3.0, 17.0 - 34.0 * 2.0 / 3.0);
    assert_eq!(d.levels, vec![-1.0]);
    assert_eq!(d.passes, vec![17.0, y1, y2, -17.0]);
    assert!(close(d.rpm, RPM) && close(d.feed, 0.2 * RPM) && close(d.plunge_feed, 0.1 * RPM), "{} {} {}", d.rpm, d.feed, d.plunge_feed);
    let (cut, plunge) = (d.feed, d.plunge_feed);
    assert_eq!(d.toolpath.start, p(-43.0, 17.0, 25.0));
    assert_eq!(
        d.toolpath.moves,
        vec![
            Move::ToolChange { tool: 4 },
            Move::Spindle { rpm: d.rpm, direction: SpindleDirection::Clockwise },
            Move::Coolant { mode: Coolant::Flood },
            Move::Rapid { to: p(-43.0, 17.0, 25.0) },
            Move::Rapid { to: p(-43.0, 17.0, 5.0) },
            Move::Linear { to: p(-43.0, 17.0, -1.0), feed: plunge },
            Move::Linear { to: p(43.0, 17.0, -1.0), feed: cut },
            Move::Linear { to: p(43.0, y1, -1.0), feed: cut },
            Move::Linear { to: p(-43.0, y1, -1.0), feed: cut },
            Move::Linear { to: p(-43.0, y2, -1.0), feed: cut },
            Move::Linear { to: p(43.0, y2, -1.0), feed: cut },
            Move::Linear { to: p(43.0, -17.0, -1.0), feed: cut },
            Move::Linear { to: p(-43.0, -17.0, -1.0), feed: cut },
            Move::Rapid { to: p(-43.0, -17.0, 5.0) },
            Move::Rapid { to: p(-43.0, -17.0, 25.0) },
            Move::Coolant { mode: Coolant::Off },
            Move::SpindleStop,
        ]
    );
    // Measured: a 6 mm plunge, four passes of 86 and three steps of 34/3 cut 384 mm; rapids are
    // 20 down, then 6 and 20 back up.
    let s = d.toolpath.stats().unwrap();
    assert!(close(s.feed_length, 384.0) && close(s.rapid_length, 46.0), "{} {}", s.feed_length, s.rapid_length);
    // The whole top is covered: the passes reach past both Y edges, are never more than the
    // stepover apart, and the first and last bite exactly the stepover into the stock.
    assert!(d.passes[0] + 10.0 >= 21.0 && d.passes[3] - 10.0 <= -21.0);
    assert!(d.passes.windows(2).all(|w| w[0] - w[1] <= d.stepover + 1e-9));
    assert!(close(21.0 - (d.passes[0] - 10.0), 14.0) && close((d.passes[3] + 10.0) + 21.0, 14.0));
}

#[test]
fn deeper_facing_goes_down_in_equal_levels() {
    // 3 mm in steps of at most 1.2: three levels of 1.
    let d = faced(&FaceOp { bottom: Some(-3.0), stepdown: Some(1.2), ..FaceOp::default() }, &mill20()).unwrap();
    assert_eq!(d.levels, vec![-1.0, -2.0, -3.0]);
    // Each level plunges beside the stock from the retract height (6, 7 and 8 mm) and cuts 378.
    let s = d.toolpath.stats().unwrap();
    assert!(close(s.feed_length, 21.0 + 3.0 * 378.0), "{}", s.feed_length);
    let zs: Vec<f64> = cuts(&d.toolpath).iter().map(|c| c.3).collect();
    assert_eq!(zs, vec![-1.0; 4].into_iter().chain(vec![-2.0; 4]).chain(vec![-3.0; 4]).collect::<Vec<_>>());
    // A stepdown that divides the depth is used as it is.
    let d = faced(&FaceOp { bottom: Some(-3.0), stepdown: Some(1.5), ..FaceOp::default() }, &mill20()).unwrap();
    assert_eq!(d.levels, vec![-1.5, -3.0]);
}

#[test]
fn one_way_passes_all_cut_the_same_way() {
    let d = faced(&FaceOp { pattern: FacePattern::OneWay, ..FaceOp::default() }, &mill20()).unwrap();
    let passes = cuts(&d.toolpath);
    assert_eq!(passes.len(), 4);
    assert!(passes.iter().all(|&(from, to, _, z)| from == -43.0 && to == 43.0 && z == -1.0), "{passes:?}");
    // Four passes of 86 and a 6 mm plunge before each; between passes the tool is at the retract height.
    let s = d.toolpath.stats().unwrap();
    assert!(close(s.feed_length, 4.0 * 86.0 + 4.0 * 6.0), "{}", s.feed_length);
    let mut at = d.toolpath.start;
    for m in &d.toolpath.moves {
        if let Move::Rapid { to } = m
            && to.x != at.x
        {
            assert_eq!((at.z, to.z), (5.0, 5.0), "a move back across the stock below the retract height");
        }
        at = m.end(at);
    }
}

#[test]
fn stepover_and_clearance_given_are_used_and_a_wide_tool_takes_one_pass() {
    // Stepover 10, clear 5: first pass at 21, last at -21, 42 apart in five gaps of 8.4; X from -46.
    let d = faced(&FaceOp { stepover: Some(10.0), clear: Some(5.0), ..FaceOp::default() }, &mill20()).unwrap();
    assert_eq!(d.passes.len(), 6);
    assert!(d.passes.windows(2).all(|w| close(w[0] - w[1], 8.4)), "{:?}", d.passes);
    assert_eq!((d.passes[0], d.passes[5]), (21.0, -21.0));
    assert!(cuts(&d.toolpath).iter().all(|c| c.0.abs() == 46.0 && c.1.abs() == 46.0));
    // A 100 mm face mill is wider than the 42 mm stock: one pass down the middle, X -83 to 83.
    let mut face = mill20();
    face.kind = ToolKind::FaceMill;
    face.geometry.diameter = 100.0;
    face.geometry.shank_diameter = 32.0;
    face.geometry.flute_length = 10.0;
    face.flutes = 6;
    let d = faced(&FaceOp::default(), &face).unwrap();
    assert_eq!(d.passes, vec![0.0]);
    assert_eq!(cuts(&d.toolpath), vec![(-83.0, 83.0, 0.0, -1.0)]);
    // Speed and feed typed in: used as they are, plunging at half the feed.
    let d = faced(&FaceOp { rpm: Some(2000.0), feed: Some(500.0), ..FaceOp::default() }, &mill20()).unwrap();
    assert_eq!((d.rpm, d.feed, d.plunge_feed), (2000.0, 500.0, 250.0));
}

#[test]
fn what_cannot_be_faced_is_refused_with_the_reason() {
    let cases: Vec<(FaceOp, Tool, &str)> = vec![
        (FaceOp { stepover: Some(25.0), ..FaceOp::default() }, mill20(), "at most the tool's diameter"),
        (FaceOp { stepover: Some(0.0), ..FaceOp::default() }, mill20(), "stepover"),
        (FaceOp { stepover: Some(0.001), ..FaceOp::default() }, mill20(), "more than 10000 passes"),
        (FaceOp { clear: Some(-1.0), ..FaceOp::default() }, mill20(), "clearance past the stock"),
        (FaceOp { bottom: Some(-3.0), stepdown: Some(0.001), ..FaceOp::default() }, mill20(), "more than 1000 levels"),
        (FaceOp { stepdown: Some(0.0), ..FaceOp::default() }, mill20(), "stepdown"),
        (FaceOp { top: Some(10.0), ..FaceOp::default() }, mill20(), "retract height"),
        (FaceOp { top: Some(-2.0), bottom: Some(-1.0), ..FaceOp::default() }, mill20(), "must be below the top"),
        (FaceOp { bottom: Some(f64::NAN), ..FaceOp::default() }, mill20(), "finite"),
        (FaceOp { rpm: Some(0.0), ..FaceOp::default() }, mill20(), "rpm"),
        (FaceOp { feed: Some(-1.0), ..FaceOp::default() }, mill20(), "feed"),
    ];
    for (op, tool, expect) in cases {
        let e = faced(&op, &tool).unwrap_err().to_string();
        assert!(e.contains(expect), "{op:?}: {e:?} does not mention {expect:?}");
    }
    // No stock on top of the part: there is nothing to face, said so rather than an empty program.
    let e = FaceOp::default().toolpath(None, &mill20(), &placed(0.0), Some("aluminium")).unwrap_err().to_string();
    assert!(e.contains("nothing to face"), "{e}");
    // The tool's numbers are used whatever the material; with none, the error names both ways out.
    assert!(FaceOp::default().toolpath(None, &mill20(), &placed(1.0), None).is_ok());
    let plain = Tool { cutting_data: vec![], ..mill20() };
    let e = FaceOp::default().toolpath(None, &plain, &placed(1.0), Some("aluminium")).unwrap_err().to_string();
    assert!(e.contains("give the tool its speed and feed per tooth") && e.contains("rpm and feed"), "{e}");
}

/// Tool 4 as a tool of `kind`, with what its kind needs.
fn of_kind(kind: ToolKind) -> Tool {
    let mut t = mill20();
    t.kind = kind;
    let g = &mut t.geometry;
    match kind {
        ToolKind::BallEndMill | ToolKind::Lollipop => g.corner_radius = 10.0,
        ToolKind::BullNoseEndMill => g.corner_radius = 2.0,
        ToolKind::ChamferMill | ToolKind::Engraving | ToolKind::SpotDrill | ToolKind::Drill | ToolKind::Dovetail => g.tip_angle = 0.5 * PI,
        ToolKind::Tap | ToolKind::ThreadMill => g.thread_pitch = 1.5,
        ToolKind::FlatEndMill | ToolKind::FaceMill | ToolKind::Reamer | ToolKind::SlotCutter => {}
    }
    t.validate().unwrap();
    t
}

/// What `d` warns of about `about`.
fn warned(d: &Faced, about: About) -> Vec<&str> {
    d.warnings.iter().filter(|warning| warning.about == about).map(|warning| warning.text.as_str()).collect()
}

#[test]
fn any_tool_faces_as_a_flat_one_of_its_size_does_and_one_not_made_to_is_warned_of() {
    let op = FaceOp { rpm: Some(2000.0), feed: Some(500.0), ..FaceOp::default() };
    let flat = faced(&op, &mill20()).unwrap();
    assert_eq!(flat.warnings, vec![]);
    let sideways = "can break cutting sideways";
    for (kind, name, seen) in [
        (ToolKind::FaceMill, "", true),
        (ToolKind::BullNoseEndMill, "", true),
        (ToolKind::BallEndMill, "a ball end mill", true),
        (ToolKind::ChamferMill, "a chamfer mill", true),
        (ToolKind::Engraving, "an engraving tool", true),
        (ToolKind::Drill, "a drill", true),
        (ToolKind::SpotDrill, "a spot drill", true),
        (ToolKind::Reamer, "a reamer", true),
        (ToolKind::Tap, "a tap", false),
        (ToolKind::ThreadMill, "a thread mill", false),
        (ToolKind::SlotCutter, "a slot cutter", false),
        (ToolKind::Dovetail, "a dovetail cutter", false),
        (ToolKind::Lollipop, "a lollipop cutter", false),
    ] {
        let tool = of_kind(kind);
        let d = faced(&op, &tool).unwrap();
        // It goes nowhere that the flat one doesn't.
        assert_eq!(d.toolpath, flat.toolpath, "{kind:?}");
        let about = warned(&d, About::Tool);
        assert_eq!(about.len(), usize::from(!name.is_empty()), "{kind:?}: {about:?}");
        for text in about {
            assert!(text.starts_with(&format!("tool 4 is {name}, not made to face: ")), "{text}");
            assert_eq!((text.contains(sideways), text.contains("can't show")), (kind.is_axial(), !seen), "{text}");
        }
        // What is said of the simulation is so.
        assert_eq!(Simulation::cuts_with(&tool).is_ok(), seen, "{kind:?}");
    }
    // A tap's own feed is its pitch times its speed: 1.5 mm a turn. That is said unless a feed is given.
    let tapped = faced(&FaceOp { rpm: Some(2000.0), ..FaceOp::default() }, &of_kind(ToolKind::Tap)).unwrap();
    assert!(close(tapped.feed, 3000.0) && warned(&tapped, About::Tool).iter().any(|text| text.contains("give the operation a feed")));
}

/// The stock of `placed(1.0)` after `d`, and the highest and the lowest of what is left of its top.
fn simulated(d: &Faced, tool: &Tool) -> (Simulation, f64, f64) {
    let mut sim = Simulation::new(placed(1.0).stock, 0.1, 0.01).unwrap();
    sim.cut(1, &d.toolpath, tool).unwrap();
    let (low, high) = sim.stock.heights.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), &z| (low.min(z), high.max(z)));
    (sim, high, low)
}

#[test]
fn the_ridges_a_tool_leaves_between_its_passes_are_warned_of_as_high_as_they_are() {
    let sized = |kind: ToolKind, diameter: f64, corner_radius: f64| {
        let mut t = of_kind(kind);
        (t.geometry.diameter, t.geometry.shank_diameter, t.geometry.corner_radius) = (diameter, diameter, corner_radius);
        t.validate().unwrap();
        t
    };
    let op = |stepover: f64| FaceOp { stepover: Some(stepover), bottom: Some(-3.0), ..FaceOp::default() };
    // The stock is 42 wide and the passes go from a radius less a stepover past one side to as far
    // past the other. (tool, operation, distance between passes, height of the ridges)
    let cases = [
        // From 23 to -23 in 6 steps, so 23 / 6 out from each: 10 - sqrt(10² - (23 / 6)²).
        (of_kind(ToolKind::BallEndMill), op(8.0), 46.0 / 6.0, 10.0 - (100.0 - 529.0_f64 / 36.0).sqrt()),
        // From 27 to -27 in 14, with a point that rises as fast as it widens: half the distance.
        (of_kind(ToolKind::ChamferMill), op(4.0), 54.0 / 14.0, 27.0 / 14.0),
        // From 17 to -17 in 4, 4.25 out, with a corner of 3 that begins 3 out: 3 - sqrt(3² - 1.25²).
        (sized(ToolKind::BullNoseEndMill, 12.0, 3.0), op(10.0), 8.5, 3.0 - (9.0_f64 - 1.5625).sqrt()),
        // The default stepover, 14: from 17 to -17 in 3. The point would rise 5.667 in half of that, and the cut is 1 deep.
        (of_kind(ToolKind::ChamferMill), FaceOp::default(), 34.0 / 3.0, 1.0),
    ];
    for (tool, op, apart, high) in cases {
        let d = faced(&op, &tool).unwrap();
        let bottom = op.bottom.unwrap_or(-1.0);
        assert!(close(d.passes[0] - d.passes[1], apart), "{:?}", d.passes);
        let said = warned(&d, About::Passes);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains(&format!("it leaves ridges up to {high:.3} mm high")), "{said:?}");
        // In the simulation they are as high, to what a cell of 0.1 mm can tell on a slope of 1 or less, and nothing is cut below the bottom.
        let (sim, highest, lowest) = simulated(&d, &tool);
        assert!(highest - bottom <= high + 1e-6 && highest - bottom >= high - 0.06, "{highest} {high}");
        assert!((-1e-9..0.06).contains(&(lowest - bottom)), "{lowest}");
        assert_eq!((sim.rapid_hit_count, sim.body_hit_count), (0, 0));
    }
    // A flat end as far out as the passes meet leaves none, whatever its corner, and none is said.
    for tool in [mill20(), of_kind(ToolKind::BullNoseEndMill), of_kind(ToolKind::Reamer)] {
        let d = faced(&FaceOp::default(), &tool).unwrap();
        assert_eq!(warned(&d, About::Passes), Vec::<&str>::new(), "{:?}", tool.kind);
        let (_, highest, lowest) = simulated(&d, &tool);
        assert_eq!((highest, lowest), (-1.0, -1.0), "{:?}", tool.kind);
    }
}

#[test]
fn a_level_past_the_flutes_is_warned_of_and_the_simulation_shows_the_shank_in_it() {
    let mut short = mill20();
    short.geometry.flute_length = 5.0;
    let op = FaceOp { bottom: Some(-9.0), ..FaceOp::default() };
    let d = faced(&op, &short).unwrap();
    assert_eq!(d.levels, vec![-9.0]);
    let said = warned(&d, About::Passes);
    assert!(said.len() == 1 && said[0].starts_with("each level is 9 mm deep, past tool 4's 5 mm of flutes"), "{said:?}");
    assert!(said[0].ends_with("check it in the simulation"), "{said:?}");
    // 4 mm of stock is beside the shank, which does not cut.
    let (sim, _, lowest) = simulated(&d, &short);
    assert!(sim.body_hit_count > 0 && close(sim.body_hits[0].depth, 4.0) && lowest == -9.0, "{:?}", sim.body_hits);
    // In levels of just its flutes (-5, then -10) there is nothing to say and nothing hits.
    let d = faced(&FaceOp { bottom: Some(-10.0), stepdown: Some(5.0), ..op }, &short).unwrap();
    assert_eq!((d.levels.as_slice(), d.warnings.len()), ([-5.0, -10.0].as_slice(), 0));
    assert_eq!(simulated(&d, &short).0.body_hit_count, 0);
}

#[test]
fn how_far_a_tools_end_rises_is_worked_out_for_any_numbers() {
    // Flat to 3 and a corner of 3 from there; a point from a flat tip of 2 across; a dovetail, widest at its tip.
    let mut bull = of_kind(ToolKind::BullNoseEndMill);
    (bull.geometry.diameter, bull.geometry.corner_radius) = (12.0, 3.0);
    assert!(bull.rise(3.0) == 0.0 && close(bull.rise(6.0), 3.0) && close(bull.rise(60.0), 3.0));
    assert!(close(bull.rise(4.8), 3.0 - (9.0_f64 - 3.24).sqrt()));
    let mut point = of_kind(ToolKind::ChamferMill);
    point.geometry.tip_diameter = 2.0;
    assert!(point.rise(1.0) == 0.0 && close(point.rise(4.0), 3.0) && close(point.rise(10.0), 9.0));
    assert_eq!(of_kind(ToolKind::Dovetail).rise(9.0), 0.0);
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0, 0.0, 1e300] {
        for kind in [ToolKind::BallEndMill, ToolKind::Drill] {
            let mut odd = of_kind(kind);
            (odd.geometry.diameter, odd.geometry.corner_radius, odd.geometry.tip_angle, odd.geometry.tip_diameter) = (v, v, v, v);
            let _ = (odd.rise(v), odd.rise(3.0), of_kind(kind).rise(v));
            let _ = faced(&FaceOp { rpm: Some(1000.0), feed: Some(100.0), stepover: Some(5.0), ..FaceOp::default() }, &odd);
        }
    }
}

#[test]
fn a_facing_operation_is_plain_json_and_every_field_has_a_default() {
    let op: FaceOp = serde_json::from_str("{}").unwrap();
    assert_eq!(op, FaceOp::default());
    let op: FaceOp = serde_json::from_str(r#"{"pattern": "one_way", "stepover": 12, "bottom": -2}"#).unwrap();
    assert_eq!((op.pattern, op.stepover, op.bottom), (FacePattern::OneWay, Some(12.0), Some(-2.0)));
    assert!(serde_json::from_str::<FaceOp>(r#"{"angle": 45}"#).is_err());
    assert_eq!(serde_json::from_value::<FaceOp>(serde_json::to_value(&op).unwrap()).unwrap(), op);
}
