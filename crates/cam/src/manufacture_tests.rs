use super::*;
use crate::FIRST_TOOL_ID;
use crate::tool::{Holder, Overrides, ToolGeometry, ToolKind};
use crate::toolpath::{Coolant, Move};

fn p(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

fn tool(number: u32) -> Tool {
    Tool {
        id: None,
        number,
        name: format!("T{number}"),
        kind: ToolKind::FlatEndMill,
        geometry: ToolGeometry {
            diameter: 6.0,
            corner_radius: 0.0,
            flute_length: 18.0,
            shoulder_length: 0.0,
            overall_length: 60.0,
            shank_diameter: 6.0,
            tip_angle: 0.0,
            tip_diameter: 0.0,
            thread_pitch: 0.0,
        },
        flutes: 3,
        holder: Holder::default(),
        length_offset: number,
        diameter_offset: number,
        coolant: Coolant::Flood,
        cutting_data: vec![],
        overrides: Overrides::default(),
        turning: None,
    }
}

/// One milling setup in a vise: stock 1 mm over the model on the sides and 2 mm on top, origin
/// at the top centre of the stock, G54, one hand-made toolpath with tool 1.
fn shop() -> ManufactureData {
    ManufactureData {
        format: MANUFACTURE_FORMAT,
        tools: vec![tool(1), tool(2)],
        last_tool_id: None,
        setups: vec![Setup {
            id: "setup-1".into(),
            name: "Op 1 (vise)".into(),
            kind: SetupKind::Milling,
            machine: None,
            material: None,
            wcs: Wcs {
                origin: WcsOrigin::StockBox { anchor: BoxAnchor { x: BoxSide::Center, y: BoxSide::Center, z: BoxSide::Max } },
                orientation: WcsOrientation::Model,
            },
            work_offset: 1,
            stock: Stock::RelativeBox { offsets: BoxOffsets { x_min: 1.0, x_max: 1.0, y_min: 1.0, y_max: 1.0, z_min: 0.0, z_max: 2.0 } },
            model_bodies: vec!["body:Bracket".into()],
            fixture_bodies: vec![],
            safe_heights: SafeHeights { clearance: 25.0, retract: 5.0 },
            operations: vec![Operation {
                id: "op-1".into(),
                name: "Hand-made square".into(),
                tool: 1,
                suppressed: false,
                heights: None,
                operation: OperationKind::Manual {
                    toolpath: Toolpath {
                        start: p(0.0, 0.0, 25.0),
                        moves: vec![Move::Rapid { to: p(0.0, 0.0, 5.0) }, Move::Linear { to: p(10.0, 0.0, -1.0), feed: 300.0 }],
                    },
                },
            }],
        }],
    }
}

#[test]
fn empty_and_full_data_round_trip_through_json() {
    let empty = ManufactureData::default();
    assert_eq!(ManufactureData::from_json(&empty.to_json().unwrap()).unwrap(), empty);
    let full = shop();
    let json = full.to_json().unwrap();
    assert!(json.contains(r#""kind": "relative_box""#) && json.contains(r#""kind": "stock_box""#) && json.contains(r#""kind": "manual""#));
    assert_eq!(ManufactureData::from_json(&json).unwrap(), full);
}

#[test]
fn a_setup_may_take_its_stock_from_an_earlier_setup_only() {
    let mut d = shop();
    let mut second = d.setups[0].clone();
    second.id = "setup-2".into();
    second.operations.clear();
    second.stock = Stock::FromSetup { setup: "setup-1".into() };
    d.setups.push(second.clone());
    assert!(d.validate().is_ok());
    // Pointing forward (or at itself) would make a loop: refused.
    d.setups[0].stock = Stock::FromSetup { setup: "setup-2".into() };
    assert!(d.validate().unwrap_err().to_string().contains("not an earlier setup"));
}

#[test]
fn hostile_data_is_refused_with_a_reason() {
    let nan = f64::NAN;
    let cases: Vec<(&str, Box<dyn Fn(&mut ManufactureData)>)> = vec![
        ("format", Box::new(|d| d.format = 99)),
        ("used twice", Box::new(|d| d.tools[1].number = 1)),
        (
            "used twice",
            Box::new(|d| {
                let again = d.setups[0].clone();
                d.setups.push(again);
            }),
        ),
        ("not one of the design's tools", Box::new(|d| d.setups[0].operations[0].tool = 9)),
        ("id of 1 to 64", Box::new(|d| d.setups[0].id = "has space".into())),
        ("id of 1 to 64", Box::new(|d| d.setups[0].operations[0].id = String::new())),
        ("work offset", Box::new(|d| d.setups[0].work_offset = 0)),
        ("work offset", Box::new(|d| d.setups[0].work_offset = 7)),
        ("clearance at or above retract", Box::new(|d| d.setups[0].safe_heights = SafeHeights { clearance: 2.0, retract: 5.0 })),
        ("clearance at or above retract", Box::new(move |d| d.setups[0].safe_heights.clearance = nan)),
        ("stock sizes", Box::new(|d| d.setups[0].stock = Stock::RelativeBox { offsets: BoxOffsets { x_min: -1.0, ..BoxOffsets::default() } })),
        (
            "stock sizes",
            Box::new(|d| {
                d.setups[0].stock =
                    Stock::FixedBox { size: p(0.0, 10.0, 10.0), anchor: BoxAnchor { x: BoxSide::Min, y: BoxSide::Min, z: BoxSide::Min } }
            }),
        ),
        ("WCS origin", Box::new(move |d| d.setups[0].wcs.origin = WcsOrigin::Explicit { point: p(nan, 0.0, 0.0) })),
        ("not parallel", Box::new(|d| d.setups[0].wcs.orientation = WcsOrientation::Explicit { z: p(0.0, 0.0, 1.0), x: p(0.0, 0.0, 2.0) })),
        ("not parallel", Box::new(|d| d.setups[0].wcs.orientation = WcsOrientation::Explicit { z: p(0.0, 0.0, 0.0), x: p(1.0, 0.0, 0.0) })),
        ("control characters", Box::new(|d| d.setups[0].model_bodies = vec!["body\u{0}x".into()])),
        ("control characters", Box::new(|d| d.setups[0].wcs.origin = WcsOrigin::ModelPoint { reference: String::new() })),
        ("name of at most", Box::new(|d| d.setups[0].name = "x".repeat(201))),
        ("material name", Box::new(|d| d.setups[0].material = Some(String::new()))),
        ("material name", Box::new(|d| d.setups[0].material = Some("a\nb".into()))),
        (
            "stepover",
            Box::new(|d| d.setups[0].operations[0].operation = OperationKind::Face { face: FaceOp { stepover: Some(7.0), ..FaceOp::default() } }),
        ),
        (
            "the tap cycle goes by its pitch",
            Box::new(|d| {
                let cycle = crate::DrillCycle::Tap { pitch: 0.0 };
                d.setups[0].operations[0].operation = OperationKind::Drill { drill: DrillOp { cycle, ..drill_op() } };
            }),
        ),
        (
            "1 to 10000 holes",
            Box::new(|d| d.setups[0].operations[0].operation = OperationKind::Drill { drill: DrillOp { holes: vec![], ..drill_op() } }),
        ),
        (
            "finite",
            Box::new(move |d| {
                if let OperationKind::Manual { toolpath } = &mut d.setups[0].operations[0].operation {
                    toolpath.moves.push(Move::Rapid { to: p(nan, 0.0, 0.0) });
                }
            }),
        ),
    ];
    for (expect, mutate) in &cases {
        let mut d = shop();
        mutate(&mut d);
        let e = d.validate().expect_err(expect).to_string();
        assert!(e.contains(expect), "{e:?} does not mention {expect:?}");
        assert!(d.to_json().is_err());
    }
    // An operation id must be unique across the whole design, not just its setup.
    let mut d = shop();
    let mut second = d.setups[0].clone();
    second.id = "setup-2".into();
    d.setups.push(second);
    assert!(d.validate().unwrap_err().to_string().contains("op-1"));
    // Unknown fields and broken JSON are refused when read.
    let json = shop().to_json().unwrap();
    assert!(ManufactureData::from_json(&json.replacen("\"suppressed\": false", "\"suppressed\": false, \"extra\": 1", 1)).is_err());
    assert!(ManufactureData::from_json("{").is_err());
}

fn drill_op() -> DrillOp {
    serde_json::from_str(r#"{"holes": [[0, 0], [10, 0]], "depth": 5, "cycle": {"type": "peck", "peck": 2}}"#).unwrap()
}

#[test]
fn a_drill_operation_and_a_stock_material_save_and_read_back() {
    let mut d = shop();
    d.setups[0].material = Some("aluminium".into());
    d.setups[0].operations[0].operation = OperationKind::Drill { drill: drill_op() };
    let json = d.to_json().unwrap();
    assert!(json.contains("\"kind\": \"drill\"") && json.contains("\"material\": \"aluminium\""), "{json}");
    assert_eq!(ManufactureData::from_json(&json).unwrap(), d);
    // Data written before setups had a material still reads, with none.
    let older = json.replace("\"material\": \"aluminium\",", "");
    assert_eq!(ManufactureData::from_json(&older).unwrap().setups[0].material, None);
}

#[test]
fn a_design_that_faces_with_a_tool_not_made_to_is_kept() {
    let mut d = shop();
    d.tools[0].kind = crate::tool::ToolKind::BallEndMill;
    d.tools[0].geometry.corner_radius = 0.5 * d.tools[0].geometry.diameter;
    d.setups[0].operations[0].operation = OperationKind::Face { face: FaceOp::default() };
    assert_eq!(ManufactureData::from_json(&d.to_json().unwrap()).unwrap(), d);
}

#[test]
fn a_facing_operation_saves_and_reads_back_with_its_defaults() {
    let mut d = shop();
    d.setups[0].operations[0].operation = OperationKind::Face { face: FaceOp { stepdown: Some(1.5), ..FaceOp::default() } };
    let json = d.to_json().unwrap();
    assert!(json.contains("\"kind\": \"face\"") && json.contains("\"stepdown\": 1.5"), "{json}");
    assert_eq!(ManufactureData::from_json(&json).unwrap(), d);
    // A facing with nothing set is all defaults.
    let bare: OperationKind = serde_json::from_str(r#"{"kind": "face", "face": {}}"#).unwrap();
    assert_eq!(bare, OperationKind::Face { face: FaceOp::default() });
}

/// `shop()` with an operation for each of its tools, called `T1` and `T2` as they are.
fn two_tools() -> ManufactureData {
    let mut d = shop();
    let mut second = d.setups[0].operations[0].clone();
    (second.id, second.tool) = ("op-2".into(), 2);
    d.setups[0].operations.push(second);
    d
}

/// The name of each operation's tool, in order.
fn cuts_with(d: &ManufactureData) -> Vec<String> {
    d.setups.iter().flat_map(|s| &s.operations).map(|op| d.tool(op.tool).unwrap().name.clone()).collect()
}

fn named(number: u32, name: &str) -> Tool {
    Tool { name: name.into(), ..tool(number) }
}

#[test]
fn tools_of_one_number_are_told_apart_and_operations_keep_theirs() {
    let mut d = two_tools();
    // Another tool 1: both of them get an id, and the first one's operation calls it by that.
    let added = d.add_tool(named(1, "Spot drill")).unwrap();
    assert_eq!((added, FIRST_TOOL_ID), (100_001, 100_000));
    assert_eq!(d.tools.iter().map(|t| (t.number, t.id)).collect::<Vec<_>>(), [(1, Some(100_000)), (2, None), (1, Some(100_001))]);
    assert_eq!(d.setups[0].operations.iter().map(|o| o.tool).collect::<Vec<_>>(), [100_000, 2]);
    assert_eq!(cuts_with(&d), ["T1", "T2"]);
    d.validate().unwrap();
    // Each is found by its id, and the number they share finds neither.
    assert_eq!((d.tool(100_000).unwrap().name.as_str(), d.tool(100_001).unwrap().name.as_str()), ("T1", "Spot drill"));
    for why in [d.tool(1).unwrap_err(), d.clone().change_tool(1, named(1, "x")).unwrap_err(), d.clone().remove_tool(1).unwrap_err()] {
        let why = why.to_string();
        assert!(why.contains("2 tools have the number 1") && why.contains("100000 for 'T1', 100001 for 'Spot drill'"), "{why}");
    }
    assert_eq!(d.tool(2).unwrap().name, "T2");
    for none in [0, 3, 99_999, 100_002, u32::MAX] {
        assert_eq!(d.tool(none).unwrap_err().to_string(), Error::BadValue(format!("the design has no tool {none}")).to_string());
    }
    let sharing = |d: &ManufactureData, reference: u32| d.sharing(d.tool(reference).unwrap()).map(|t| t.name.clone()).collect::<Vec<_>>();
    assert_eq!((sharing(&d, 100_000), sharing(&d, 100_001), sharing(&d, 2)), (vec!["Spot drill".to_string()], vec!["T1".to_string()], vec![]));
    // It is all there when it is read again.
    assert_eq!(ManufactureData::from_json(&d.to_json().unwrap()).unwrap(), d);
    // A third one gets an id alone, and the others keep theirs.
    assert_eq!(d.add_tool(named(1, "Third")).unwrap(), 100_002);
    assert_eq!(d.tools.iter().map(|t| t.id).collect::<Vec<_>>(), [Some(100_000), None, Some(100_001), Some(100_002)]);
    // With another number, and alone with the one it had, a tool keeps its id, and its number finds it too.
    assert_eq!(d.change_tool(100_001, named(7, "Spot drill")).unwrap(), 100_001);
    d.remove_tool(100_002).unwrap();
    assert_eq!((d.tool(1).unwrap().reference(), d.tool(7).unwrap().reference()), (100_000, 100_001));
    assert_eq!(cuts_with(&d), ["T1", "T2"]);
    // An id is not given again, also when the tool that had the last one is gone.
    assert_eq!(d.add_tool(named(7, "Fourth")).unwrap(), 100_003);
    assert!(d.tool(100_002).is_err());
    d.validate().unwrap();
    // A tool that is used is not taken out, whatever it is called by.
    for reference in [1, 100_000] {
        let why = d.remove_tool(reference).unwrap_err().to_string();
        assert!(why.contains("operation op-1 (Hand-made square) uses tool"), "{why}");
    }
}

#[test]
fn an_operation_follows_its_tool_when_its_number_changes() {
    // To a number that no tool has.
    let mut d = two_tools();
    assert_eq!(d.change_tool(1, named(3, "T1")).unwrap(), 3);
    assert_eq!((cuts_with(&d), d.setups[0].operations[0].tool, d.tools[0].id), (vec!["T1".into(), "T2".into()], 3, None));
    // The other one to the number that the first one had: the first one's operation is not taken along.
    assert_eq!(d.change_tool(2, named(1, "T2")).unwrap(), 1);
    assert_eq!((cuts_with(&d), d.last_tool_id), (vec!["T1".to_string(), "T2".to_string()], None));
    d.validate().unwrap();
    // Two that swap theirs at once.
    let mut d = two_tools();
    d.set_tools(vec![named(2, "T1"), named(1, "T2")]).unwrap();
    assert_eq!((cuts_with(&d), d.last_tool_id), (vec!["T1".to_string(), "T2".to_string()], None));
    d.validate().unwrap();
    // To one that another tool has: both get an id, and each operation calls its own.
    let mut d = two_tools();
    assert_eq!(d.change_tool(1, named(2, "T1")).unwrap(), 100_000);
    assert_eq!(d.setups[0].operations.iter().map(|o| o.tool).collect::<Vec<_>>(), [100_000, 100_001]);
    assert_eq!(cuts_with(&d), ["T1", "T2"]);
    d.validate().unwrap();
}

#[test]
fn whatever_is_done_to_the_tools_each_operation_keeps_its_own_and_no_id_comes_back() {
    // The same steps each time, from a generator of our own (Knuth's multiplier): tools added to, taken to and
    // taken out of five numbers, each with a name of its own, and operations on many of them.
    let mut seed = 20_261_130_u64;
    let mut next = |below: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % below.max(1)
    };
    let (mut shared, mut moved, mut gone) = (0, 0, 0);
    for round in 0..60 {
        let mut d = two_tools();
        let mut made = 2;
        // Every id there has been, with the name of the tool it was given to.
        let mut given: std::collections::BTreeMap<u32, String> = Default::default();
        for step in 0..60 {
            let before = cuts_with(&d);
            let at = next(d.tools.len());
            let (reference, name) = (d.tools[at].reference(), d.tools[at].name.clone());
            let number = 1 + next(5) as u32;
            match next(4) {
                0 if d.tools.len() < 12 => {
                    made += 1;
                    let name = format!("T{made}");
                    let added = d.add_tool(named(number, &name)).unwrap();
                    assert_eq!(d.tool(added).unwrap().name, name);
                    let mut op = d.setups[0].operations[0].clone();
                    (op.id, op.tool) = (format!("op-{made}"), added);
                    if next(2) == 0 {
                        d.setups[0].operations.push(op);
                    }
                }
                1 => {
                    let used = before.contains(&name);
                    assert_eq!(d.remove_tool(reference).is_err(), used, "{round}.{step}");
                    gone += usize::from(!used);
                }
                _ => {
                    let changed = d.change_tool(reference, named(number, &name)).unwrap();
                    assert_eq!(d.tool(changed).unwrap().name, name, "{round}.{step}");
                    moved += 1;
                }
            }
            let after = cuts_with(&d);
            assert_eq!(after[..before.len()], before, "{round}.{step}: an operation has another tool");
            d.validate().unwrap();
            for t in &d.tools {
                shared += usize::from(d.sharing(t).next().is_some());
                assert!(d.sharing(t).next().is_none() || t.id.is_some(), "{round}.{step}: {} shares its number and has no id", t.name);
                if let Some(id) = t.id {
                    assert_eq!(given.entry(id).or_insert_with(|| t.name.clone()), &t.name, "{round}.{step}: id {id} was another tool's");
                }
                assert_eq!(d.tool(t.reference()).unwrap().name, t.name);
                // Its number finds it where it alone has that, and nothing otherwise.
                assert_eq!(d.tool(t.number).is_ok_and(|found| found.name == t.name), d.sharing(t).next().is_none(), "{round}.{step}");
            }
            assert_eq!(ManufactureData::from_json(&d.to_json().unwrap()).unwrap(), d);
        }
    }
    assert!(shared > 5_000 && moved > 1_000 && gone > 50, "{shared} tools shared a number, {moved} were changed and {gone} taken out");
}

#[test]
fn with_no_number_shared_nothing_more_is_saved() {
    // Older versions refuse a field they do not know: a design where no number is shared has none.
    let mut d = two_tools();
    let before = d.to_json().unwrap();
    d.change_tool(2, named(2, "T2")).unwrap();
    d.add_tool(named(3, "T3")).unwrap();
    d.remove_tool(3).unwrap();
    assert_eq!(d.to_json().unwrap(), before);
    let json: serde_json::Value = serde_json::from_str(&before).unwrap();
    assert!(json.get("last_tool_id").is_none() && json["tools"].as_array().unwrap().iter().all(|t| t.get("id").is_none()), "{before}");
}

#[test]
fn hostile_tool_ids_are_refused_and_nothing_is_half_done() {
    let mut good = two_tools();
    good.add_tool(named(1, "Spot drill")).unwrap();
    type Change = fn(&mut ManufactureData);
    let cases: [(&str, Change); 9] = [
        ("used twice", |d| d.tools[2].id = d.tools[0].id),
        ("not by tools that each have an id", |d| d.tools[2].id = None),
        ("not by tools that each have an id", |d| d.tools[0].id = None),
        ("the design has given no id 5", |d| d.tools[1].id = Some(5)),
        ("the design has given no id 100002", |d| d.tools[1].id = Some(100_002)),
        ("the design has given no id", |d| d.last_tool_id = None),
        ("99999 is no tool id", |d| (d.tools, d.last_tool_id) = (vec![tool(1), tool(2)], Some(99_999))),
        // A number that is shared names no tool of an operation, and neither does an id that nothing has.
        ("is not one of the design's tools", |d| d.setups[0].operations[0].tool = 1),
        ("is not one of the design's tools", |d| d.setups[0].operations[1].tool = 100_002),
    ];
    for (expect, change) in cases {
        let mut d = good.clone();
        change(&mut d);
        let why = d.validate().expect_err(expect).to_string();
        assert!(why.contains(expect) && d.to_json().is_err(), "{why:?} does not mention {expect:?}");
    }
    // An id is the design's to give, and stays: one that comes with a tool is refused, but for its own.
    let mut d = good.clone();
    let own = d.tools[0].clone();
    assert!(d.add_tool(own.clone()).is_err() && d.change_tool(2, own.clone()).is_err() && d.change_tool(100_001, own.clone()).is_err());
    assert_eq!((d.change_tool(100_000, own.clone()).unwrap(), &d), (100_000, &good));
    // With no id left to give, what needs one is refused and changes nothing; what needs none is done.
    d.last_tool_id = Some(u32::MAX);
    let before = d.clone();
    let why = d.add_tool(named(2, "Another")).unwrap_err().to_string();
    assert!(why.contains("has given every id") && d == before, "{why}");
    assert!(d.change_tool(2, named(1, "T2")).is_err() && d == before);
    assert_eq!(d.add_tool(named(3, "Third")).unwrap(), 3);
}
