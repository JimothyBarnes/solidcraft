use serde_json::{Value, json};

use crate::Session;
use crate::cmd::About;
use crate::schema::manufacture::HoleBottom;

fn tool(number: u32) -> Value {
    json!({
        "number": number, "name": format!("6 mm flat T{number}"), "kind": "flat_end_mill",
        "geometry": {"diameter": 6.0, "corner_radius": 0.0, "flute_length": 18.0, "shoulder_length": 0.0, "overall_length": 60.0,
                     "shank_diameter": 6.0, "tip_angle": 0.0, "tip_diameter": 0.0, "thread_pitch": 0.0},
        "flutes": 3, "holder": {"stick_out": 25.0, "segments": []}, "length_offset": number, "diameter_offset": number,
        "coolant": "flood", "cutting_data": [], "overrides": {"rpm": null, "feed": null}
    })
}

/// A point as the CAM data writes it: `[x, y, z]` in mm.
fn p(x: f64, y: f64, z: f64) -> Value {
    json!([x, y, z])
}

/// A tool change, a plunge, a quarter arc and a retract on a 0.001 mm grid.
fn bracket() -> Value {
    json!({"start": p(0.0, 0.0, 50.0), "moves": [
        {"kind": "tool_change", "tool": 1},
        {"kind": "spindle", "rpm": 1200.0, "direction": "clockwise"},
        {"kind": "rapid", "to": p(10.0, 0.0, 5.0)},
        {"kind": "linear", "to": p(10.0, 0.0, -1.0), "feed": 200.0},
        {"kind": "arc", "to": p(0.0, 10.0, -1.0), "center": p(0.0, 0.0, -1.0), "plane": "xy", "direction": "counter_clockwise", "feed": 400.0},
        {"kind": "rapid", "to": p(0.0, 10.0, 5.0)},
        {"kind": "spindle_stop"}
    ]})
}

fn run(s: &mut Session, id: &str, params: Value) -> Value {
    s.execute(id, &params).unwrap_or_else(|e| panic!("{id} {params}: {e}"))
}

fn refused(s: &mut Session, id: &str, params: Value) -> String {
    match s.execute(id, &params) {
        Ok(v) => panic!("{id} {params} was accepted: {v}"),
        Err(e) => e.to_string(),
    }
}

/// Takes the numbers (the cutting data and any speed of its own) from the design's tool `number`:
/// the tool as it was.
fn without_numbers(s: &mut Session, number: u64) -> Value {
    let tools = run(s, "cam.data", json!({}))["data"]["tools"].clone();
    let was = tools.as_array().and_then(|tools| tools.iter().find(|t| t["number"] == json!(number))).cloned().unwrap();
    let mut tool = was.clone();
    tool["cutting_data"] = json!([]);
    tool["overrides"] = json!({"rpm": null, "feed": null});
    run(s, "cam.tool.edit", json!({"number": number, "tool": tool}));
    was
}

/// A design with tool 1, the default setup and the hand-made bracket toolpath.
fn shop() -> Session {
    let mut s = Session::default();
    run(&mut s, "cam.tool.create", json!({"tool": tool(1)}));
    assert_eq!(run(&mut s, "cam.setup.create", json!({}))["id"], "setup-1");
    assert_eq!(run(&mut s, "cam.op.manual", json!({"setup": "setup-1", "tool": 1, "toolpath": bracket()}))["id"], "op-1");
    s
}

#[test]
fn a_new_design_has_no_manufacture_data() {
    let mut s = Session::default();
    let d = run(&mut s, "cam.data", json!({}));
    assert_eq!((d["setups"].as_u64(), d["tools"].as_u64(), d["operations"].as_u64()), (Some(0), Some(0), Some(0)));
    assert!(s.doc.plugin_data.is_empty(), "reading writes nothing");
}

#[test]
fn a_setup_saves_with_the_design_reopens_and_its_data_is_ready_not_missing() {
    let mut s = shop();
    let before = run(&mut s, "cam.data", json!({}));
    let setup = &before["data"]["setups"][0];
    // The vise defaults: stock 1 mm over on the sides and the top, origin at the stock's top centre, G54.
    assert_eq!(setup["work_offset"], 1);
    assert_eq!(
        setup["stock"],
        json!({"kind": "relative_box", "offsets": {"x_min": 1.0, "x_max": 1.0, "y_min": 1.0, "y_max": 1.0, "z_min": 0.0, "z_max": 1.0}})
    );
    assert_eq!(setup["wcs"]["origin"]["anchor"], json!({"x": "center", "y": "center", "z": "max"}));
    assert_eq!(setup["safe_heights"], json!({"clearance": 25.0, "retract": 5.0}));
    assert!(s.doc.plugin_data.contains_key("solidcraft-cam/data.json") && s.doc.plugin_data.contains_key("solidcraft-cam/meta.json"));
    // Saved in the design container and opened again: the same data.
    let bytes = solidcraft_io::write_design_container(&s.doc).unwrap();
    let mut reopened = Session::new(solidcraft_io::read_design(&bytes).unwrap());
    assert_eq!(run(&mut reopened, "cam.data", json!({})), before);
    // This build writes Manufacture data itself, so the app doesn't call its plugin missing.
    let listed = run(&mut reopened, "storage.list", json!({}));
    let manufacture = listed["plugins"].as_array().unwrap().iter().find(|p| p["plugin"] == "solidcraft-cam").unwrap().clone();
    assert_eq!(manufacture["status"], "ready", "{manufacture}");
    assert_eq!(manufacture["read_only"], false);
}

#[test]
fn a_setup_posts_on_every_built_in_post_and_reads_back() {
    let mut s = shop();
    let fanuc = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "fanuc_mill"}));
    let text = fanuc["text"].as_str().unwrap();
    assert!(text.starts_with("%\nO0001 (SETUP 1)\nN10 (UNVERIFIED OUTPUT FROM SOLIDCRAFT CAM)\n"), "{text}");
    assert!(
        text.contains("\nN110 G0 X10. Y0.\nN120 G43 H1 Z5.\n") && text.contains(" G3 X0. Y10. I-10. J0. F400.\n") && text.ends_with("M30\n%\n"),
        "{text}"
    );
    assert_eq!((fanuc["moves"].as_u64(), fanuc["machine_retracts"].as_u64()), (Some(7), Some(2)));
    let haas = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "program_number": 42, "units": "inch"}));
    let text = haas["text"].as_str().unwrap();
    assert!(text.starts_with("%\nO00042 (SETUP 1)\n") && text.contains("G20") && text.contains("\nG0 X0.3937 Y0.\nG43 H1 Z0.1969\n"), "{text}");
    assert!(text.ends_with("\nG28 G91 Z0.\nG28 Y0.\nG90\nM30\n%\n"), "the table comes home after Z: {text}");
    let rs = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "rs274", "program_name": "bracket"}));
    assert!(rs["text"].as_str().unwrap().starts_with("(bracket)\n(UNVERIFIED OUTPUT FROM SOLIDCRAFT CAM)\n"));
    // Posting reads the design; it never changes it.
    assert_eq!(s.undo.len(), 3);
}

#[test]
fn a_hand_made_hole_posts_as_a_canned_cycle_where_the_post_has_one() {
    let mut s = Session::default();
    run(&mut s, "cam.tool.create", json!({"tool": tool(1)}));
    run(&mut s, "cam.setup.create", json!({}));
    let holes = json!({"start": p(0.0, 0.0, 50.0), "moves": [
        {"kind": "tool_change", "tool": 1},
        {"kind": "rapid", "to": p(5.0, 5.0, 10.0)},
        {"kind": "drill", "to": p(5.0, 5.0, -8.0), "r": 2.0, "retract": 10.0, "cycle": {"type": "chip_break", "peck": 3.0}, "feed": 120.0},
        {"kind": "drill", "to": p(15.0, 5.0, -8.0), "r": 2.0, "retract": 10.0, "cycle": {"type": "chip_break", "peck": 3.0}, "feed": 120.0},
        {"kind": "rapid", "to": p(15.0, 5.0, 50.0)}
    ]});
    run(&mut s, "cam.op.manual", json!({"setup": "setup-1", "tool": 1, "toolpath": holes}));
    let haas = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    let text = haas["text"].as_str().unwrap();
    assert!(text.contains("\nG98 G73 X5. Y5. Z-8. R2. Q3. F120.\nX15. Y5.\nG80\nG0 Z50.\n"), "{text}");
    assert_eq!(haas["moves"], 5);
    // RS274/NGC has no G73: the same holes as plain moves, said so in the notes.
    let rs = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "rs274"}));
    assert!(!rs["text"].as_str().unwrap().contains("G73"));
    assert!(rs["notes"].as_array().unwrap().iter().any(|n| n.as_str().unwrap().contains("plain moves")), "{rs}");
    // A hole that would start below its R plane is refused when it is added, not when it is posted.
    let low = json!({"start": p(0.0, 0.0, 1.0), "moves": [
        {"kind": "drill", "to": p(0.0, 0.0, -5.0), "r": 2.0, "retract": 2.0, "cycle": {"type": "drill", "dwell": 0.0}, "feed": 100.0}
    ]});
    assert!(refused(&mut s, "cam.op.manual", json!({"setup": "setup-1", "tool": 1, "toolpath": low})).contains("R plane"));
}

/// `[x, y, z]` from JSON, each within 1e-9 mm of `want`.
fn near(v: &Value, want: [f64; 3]) -> bool {
    v.as_array().is_some_and(|a| a.len() == 3 && a.iter().zip(want).all(|(x, w)| x.as_f64().is_some_and(|x| (x - w).abs() <= 1e-9)))
}

#[test]
fn a_setup_measures_its_stock_and_wcs_on_the_models_exact_box() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 60, "width": 40, "height": 20, "corner": [0, 0, 0], "body_name": "Block"}));
    run(&mut s, "cam.setup.create", json!({}));
    let undo = s.undo.len();
    let m = run(&mut s, "cam.setup.measure", json!({"id": "setup-1"}));
    assert_eq!(m["bodies"], json!(["Block"]));
    assert!(near(&m["model_box"]["min"], [0.0, 0.0, 0.0]) && near(&m["model_box"]["max"], [60.0, 40.0, 20.0]), "{m}");
    // The vise defaults: stock 1 mm over on the sides and the top, so (-1, -1, 0) to (61, 41, 21),
    // and the origin at its top centre (30, 20, 21). Heights: stock top (0) + 25 and + 5.
    let placed = &m["placement"];
    assert!(near(&placed["origin"], [30.0, 20.0, 21.0]), "{placed}");
    assert!(near(&placed["stock"]["min"], [-31.0, -21.0, -21.0]) && near(&placed["stock"]["max"], [31.0, 21.0, 0.0]), "{placed}");
    assert!(near(&placed["model"]["max"], [30.0, 20.0, -1.0]), "{placed}");
    assert_eq!((placed["clearance_z"].as_f64(), placed["retract_z"].as_f64()), (Some(25.0), Some(5.0)));
    assert_eq!(s.undo.len(), undo, "measuring changes nothing");
    // A second body widens the box; a setup that lists one body measures only that one.
    run(&mut s, "solid.box", json!({"length": 10, "width": 10, "height": 30, "corner": [100, 0, 0], "operation": "new", "body_name": "Post"}));
    let both = run(&mut s, "cam.setup.measure", json!({"id": "setup-1"}));
    assert!(near(&both["model_box"]["max"], [110.0, 40.0, 30.0]), "{both}");
    run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "model_bodies": ["Post"]}));
    let post = run(&mut s, "cam.setup.measure", json!({"id": "setup-1"}));
    assert_eq!(post["bodies"], json!(["Post"]));
    assert!(near(&post["model_box"]["min"], [100.0, 0.0, 0.0]), "{post}");
    // A body the design no longer has, a missing setup and a WCS turned at an angle to the model are refused by name.
    run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "model_bodies": ["Gone"]}));
    assert!(refused(&mut s, "cam.setup.measure", json!({"id": "setup-1"})).contains("'Gone' is not in the design"));
    assert!(refused(&mut s, "cam.setup.measure", json!({"id": "setup-9"})).contains("no setup 'setup-9'"));
    run(
        &mut s,
        "cam.setup.edit",
        json!({"id": "setup-1", "model_bodies": [], "wcs": {"origin": {"kind": "stock_box", "anchor": {"x": "center", "y": "center", "z": "max"}}, "orientation": {"kind": "explicit", "z": [0, 1, 1], "x": [1, 0, 0]}}}),
    );
    assert!(refused(&mut s, "cam.setup.measure", json!({"id": "setup-1"})).contains("not supported yet"));
}

#[test]
fn a_setup_with_nothing_to_machine_says_so() {
    let mut s = Session::default();
    run(&mut s, "cam.setup.create", json!({}));
    assert!(refused(&mut s, "cam.setup.measure", json!({"id": "setup-1"})).contains("no bodies to machine"));
}

/// Tool 3: a 10 mm, 2-flute, 118° drill with data for aluminium (100 m/min, 0.1 mm a tooth): it
/// turns 100 000 / (10 π) = 3183.1 rev/min and feeds 0.2 mm a revolution, 636.6 mm/min.
fn drill10() -> Value {
    json!({
        "number": 3, "name": "10 mm drill", "kind": "drill",
        "geometry": {"diameter": 10.0, "corner_radius": 0.0, "flute_length": 40.0, "shoulder_length": 0.0, "overall_length": 90.0,
                     "shank_diameter": 10.0, "tip_angle": 118f64.to_radians(), "tip_diameter": 0.0, "thread_pitch": 0.0},
        "flutes": 2, "holder": {"stick_out": 50.0, "segments": []}, "length_offset": 3, "diameter_offset": 3, "coolant": "flood",
        "cutting_data": [{"material": "aluminium", "surface_speed": 100.0, "chip_load": 0.1, "plunge_factor": 0.5, "ramp_factor": 0.5}],
        "overrides": {"rpm": null, "feed": null}
    })
}

/// A 60 x 40 x 20 block in the vise setup (stock top at Z 0, clearance 25, retract 5), aluminium.
fn drilling() -> Session {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 60, "width": 40, "height": 20, "corner": [0, 0, 0], "body_name": "Block"}));
    run(&mut s, "cam.tool.create", json!({"tool": drill10()}));
    run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
    s
}

fn three_holes() -> Value {
    json!({"holes": [[-20, -10], [20, -10], [20, 10]], "depth": 10, "cycle": {"type": "peck", "peck": 3}})
}

#[test]
fn a_drill_operation_works_out_its_toolpath_from_the_setup_and_the_tool() {
    let mut s = drilling();
    assert_eq!(run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": three_holes()}))["id"], "op-1");
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let rpm = 100_000.0 / (10.0 * std::f64::consts::PI);
    let n = &t["numbers"];
    assert!((n["rpm"].as_f64().unwrap() - rpm).abs() < 1e-9 && (n["feed"].as_f64().unwrap() - 0.2 * rpm).abs() < 1e-9, "{n}");
    // 10 deep from the part's top (Z -1, under 1 mm of stock): bottom -11. R is the setup's retract
    // above the stock top: 5.
    assert_eq!((n["bottom"].as_f64(), n["r"].as_f64(), n["clearance"].as_f64()), (Some(-11.0), Some(5.0), Some(25.0)));
    // Each hole: 16 mm from R to the bottom in six pecks (to 2, -1, -4, -7, -10, -11), each after
    // the first re-entering 0.5 mm above the last depth (the generic control): 18.5 mm cut a hole.
    assert!((t["feed_length"].as_f64().unwrap() - 55.5).abs() < 1e-9, "{t}");
    // Rapids, worked out peck by peck: out and back in 87.5 a hole and 16 up at its end. The first
    // hole adds 20 down to R, the second 40 across, the third 20 across; then 20 up to clearance.
    assert!((t["rapid_length"].as_f64().unwrap() - 410.5).abs() < 1e-9, "{}", t["rapid_length"]);
    assert!(near(&t["min"], [-20.0, -10.0, -11.0]) && near(&t["max"], [20.0, 10.0, 25.0]), "{t}");
    let holes: Vec<&Value> = t["toolpath"]["moves"].as_array().unwrap().iter().filter(|m| m["kind"] == "drill").collect();
    assert_eq!(holes.len(), 3);
    // Posted for the Haas: one G83 cycle back to R between holes, the drill's speed and coolant.
    let haas = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    let text = haas["text"].as_str().unwrap();
    let expected =
        "\nS3183 M3\nM8\nG0 X-20. Y-10.\nG43 H3 Z25.\nG99 G83 X-20. Y-10. Z-11. R5. Q3. F636.6\nX20. Y-10.\nX20. Y10.\nG80\nG0 Z25.\nM9\nM5\n";
    assert!(text.contains(expected), "{text}");
    // The design keeps the parameters, never the toolpath.
    let data = run(&mut s, "cam.data", json!({}));
    let op = &data["data"]["setups"][0]["operations"][0];
    assert_eq!(op["operation"]["kind"], "drill");
    assert!(op["operation"].get("toolpath").is_none() && op["operation"]["drill"]["holes"].as_array().unwrap().len() == 3, "{op}");
}

#[test]
fn a_drill_operation_follows_its_setup_and_says_what_it_needs() {
    let mut s = drilling();
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": three_holes()}));
    let bottom = |s: &mut Session| run(s, "cam.op.toolpath", json!({"id": "op-1"}))["numbers"]["bottom"].as_f64().unwrap();
    assert_eq!(bottom(&mut s), -11.0);
    // 4 mm more stock on top: the WCS origin rises with the stock top (21 to 25 on the model). The
    // holes stay where they are on the part, 10 below its top (Z 10 on the model), so their bottom
    // is now -15 in the WCS; R stays 5 above the stock.
    run(
        &mut s,
        "cam.setup.edit",
        json!({"id": "setup-1", "stock": {"kind": "relative_box", "offsets": {"x_min": 1, "x_max": 1, "y_min": 1, "y_max": 1, "z_min": 0, "z_max": 5}}}),
    );
    assert!(near(&run(&mut s, "cam.setup.measure", json!({"id": "setup-1"}))["placement"]["origin"], [30.0, 20.0, 25.0]));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert_eq!((t["numbers"]["bottom"].as_f64(), t["numbers"]["r"].as_f64()), (Some(-15.0), Some(5.0)));
    // The tool's numbers are used whatever the setup's material is, or with none.
    let as_it_was = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    for material in ["", "steel", "aluminium"] {
        run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "material": material}));
        assert_eq!(run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}))["numbers"], as_it_was["numbers"], "{material:?}");
    }
    // A tool with none: the error names the two ways out; giving it its numbers back fixes it.
    let number = run(&mut s, "cam.data", json!({}))["data"]["setups"][0]["operations"][0]["tool"].as_u64().unwrap();
    let with_its_numbers = without_numbers(&mut s, number);
    let e = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(e.contains("give the tool its speed and feed per tooth") && e.contains("rpm and feed"), "{e}");
    assert!(refused(&mut s, "cam.post", json!({"setup": "setup-1", "post": "rs274"})).contains("give the tool its speed"));
    run(&mut s, "cam.tool.edit", json!({"number": number, "tool": with_its_numbers}));
    run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    // A tool the design lacks, bad holes: refused, nothing added.
    run(&mut s, "cam.tool.create", json!({"tool": tool(1)}));
    let mut ball = tool(2);
    ball["kind"] = json!("ball_end_mill");
    ball["geometry"]["corner_radius"] = json!(3.0);
    run(&mut s, "cam.tool.create", json!({"tool": ball}));
    let undo = s.undo.len();
    assert!(refused(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 9, "drill": three_holes()})).contains("tool 9"));
    assert!(
        refused(
            &mut s,
            "cam.op.drill",
            json!({"setup": "setup-1", "tool": 3, "drill": {"holes": [], "depth": 5, "cycle": {"type": "drill", "dwell": 0}}})
        )
        .contains("holes")
    );
    assert!(refused(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": {"holes": [[0, 0]], "depth": 5}})).contains("cycle"));
    assert!(refused(&mut s, "cam.op.toolpath", json!({"id": "op-9"})).contains("no operation 'op-9'"));
    assert_eq!(s.undo.len(), undo);
    // Any tool may drill, a flat end mill and a ball end mill too, and each says what to check.
    for (tool, kind) in [(1, "a flat end mill"), (2, "a ball end mill")] {
        let drill = json!({"holes": [[0, 0]], "depth": 3, "cycle": {"type": "drill", "dwell": 0}, "rpm": 3000, "feed": 100});
        let id = run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": tool, "drill": drill}))["id"].clone();
        let notes = run(&mut s, "cam.op.toolpath", json!({"id": id}))["notes"].to_string();
        assert!(notes.contains(&format!("tool {tool} is {kind}, not a drill")), "{notes}");
    }
}

#[test]
fn a_faced_and_drilled_part_posts_as_one_program() {
    let mut s = drilling();
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4}));
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": three_holes()}));
    // Facing takes the stock down to the part's top (Z -1); the holes are 10 deep from there (Z -11).
    // The drill starts where facing ended, changes tool with the spindle stopped (after an
    // optional stop, the tool at home), and comes in from the clearance height.
    let haas = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    let text = haas["text"].as_str().unwrap();
    let join = "\nX-43.\nG0 Z5.\nZ25.\nM9\nM5\nG28 G91 Z0.\nG90\nM1\n(DRILL 2)\nT3 M6 (10 MM DRILL)\nS3183 M3\nM8\nG0 X-20. Y-10.\nG43 H3 Z25.\nG99 G83 X-20. Y-10. Z-11. R5. Q3. F636.6\n";
    assert!(text.contains(join), "{text}");
    // The block has no holes where they are drilled, and that is what the simulation finds.
    let notes = haas["notes"].as_array().unwrap();
    assert!(notes.len() == 1 && notes[0].as_str().unwrap().starts_with("The simulation found 3 move(s) that cut into the part"), "{haas}");
    for post in ["rs274", "fanuc_mill"] {
        let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": post, "units": "inch"}));
        let text = posted["text"].as_str().unwrap();
        assert!(text.find("T4 M6") < text.find("T3 M6") && text.contains("G83"), "{post}:\n{text}");
    }
}

#[test]
fn a_hand_made_toolpath_and_a_drill_operation_post_as_one_program() {
    let mut s = shop();
    run(&mut s, "solid.box", json!({"length": 60, "width": 40, "height": 20, "corner": [0, 0, 0], "body_name": "Block"}));
    run(&mut s, "cam.tool.create", json!({"tool": drill10()}));
    run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "material": "aluminium"}));
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": three_holes()}));
    for post in ["rs274", "fanuc_mill", "haas_mill"] {
        let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": post}));
        let text = posted["text"].as_str().unwrap();
        assert!(text.contains("T1 M6") && text.contains("T3 M6") && text.contains("G83"), "{post}:\n{text}");
        assert!(text.find("T1 M6") < text.find("T3 M6"), "{post}");
    }
}

/// Tool 4: a 20 mm, 4-flute flat end mill with data for aluminium (200 m/min, 0.05 mm a tooth,
/// plunging at half): 200 000 / (20 π) = 3183.1 rev/min, 636.6 mm/min, 318.3 down.
fn mill20() -> Value {
    json!({
        "number": 4, "name": "20 mm flat end mill", "kind": "flat_end_mill",
        "geometry": {"diameter": 20.0, "corner_radius": 0.0, "flute_length": 30.0, "shoulder_length": 0.0, "overall_length": 100.0,
                     "shank_diameter": 20.0, "tip_angle": 0.0, "tip_diameter": 0.0, "thread_pitch": 0.0},
        "flutes": 4, "holder": {"stick_out": 50.0, "segments": []}, "length_offset": 4, "diameter_offset": 4, "coolant": "flood",
        "cutting_data": [{"material": "aluminium", "surface_speed": 200.0, "chip_load": 0.05, "plunge_factor": 0.5, "ramp_factor": 0.5}],
        "overrides": {"rpm": null, "feed": null}
    })
}

#[test]
fn a_facing_operation_takes_the_stock_top_down_to_the_part() {
    let mut s = drilling();
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    assert_eq!(run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4}))["id"], "op-1");
    // The stock is X -31 to 31, Y -21 to 21 in the WCS with 1 mm over the part. One level at Z -1;
    // stepover 14 (70% of 20) puts passes at Y 17, 5.667, -5.667, -17, each from X -43 to 43.
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let rpm = 200_000.0 / (20.0 * std::f64::consts::PI);
    let n = &t["numbers"];
    assert!((n["rpm"].as_f64().unwrap() - rpm).abs() < 1e-9 && (n["feed"].as_f64().unwrap() - 0.2 * rpm).abs() < 1e-9, "{n}");
    assert!((n["plunge_feed"].as_f64().unwrap() - 0.1 * rpm).abs() < 1e-9, "{n}");
    assert_eq!((n["levels"].clone(), n["passes"].as_array().unwrap().len(), n["stepover"].as_f64()), (json!([-1.0]), 4, Some(14.0)));
    // Cut: a 6 mm plunge, four passes of 86, three steps of 34/3. Rapids: 20 down, 6 and 20 up.
    assert!((t["feed_length"].as_f64().unwrap() - 384.0).abs() < 1e-9 && (t["rapid_length"].as_f64().unwrap() - 46.0).abs() < 1e-9, "{t}");
    assert!(near(&t["min"], [-43.0, -17.0, -1.0]) && near(&t["max"], [43.0, 17.0, 25.0]), "{t}");
    let haas = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    let text = haas["text"].as_str().unwrap();
    let expected = "\n(FACE 1)\nT4 M6 (20 MM FLAT END MILL)\nS3183 M3\nM8\nG0 X-43. Y17.\nG43 H4 Z25.\nZ5.\nG1 Z-1. F318.3\nX43. F636.6\nY5.667\nX-43.\nY-5.667\nX43.\nY-17.\nX-43.\nG0 Z5.\nZ25.\nM9\nM5\n";
    assert!(text.contains(expected), "{text}");
    // Changed like any parameter: one way, in two levels to 2 mm below the stock top.
    run(
        &mut s,
        "cam.op.face",
        json!({"setup": "setup-1", "tool": 4, "name": "Face deeper", "face": {"bottom": -2, "stepdown": 1, "pattern": "one_way"}}),
    );
    let deeper = run(&mut s, "cam.op.toolpath", json!({"id": "op-2"}));
    assert_eq!(deeper["numbers"]["levels"], json!([-1.0, -2.0]));
    // No stock on top is refused when its toolpath is asked for.
    assert!(refused(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4, "face": {"angle": 45}})).contains("face"));
    run(
        &mut s,
        "cam.setup.edit",
        json!({"id": "setup-1", "stock": {"kind": "relative_box", "offsets": {"x_min": 1, "x_max": 1, "y_min": 1, "y_max": 1, "z_min": 0, "z_max": 0}}}),
    );
    assert!(refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"})).contains("nothing to face"));
}

#[test]
fn a_view_of_a_setup_has_its_placement_and_its_operations_as_drawn_pieces() {
    use solidcraft_cam::Drawn;
    let mut s = drilling();
    // Nothing to draw before there is a setup. A setup that is gone falls back to the first.
    assert!(crate::cmd::manufacture_view(&Session::default(), None).unwrap().is_none());
    assert!(crate::cmd::manufacture_view(&Session::default(), Some("setup-1")).unwrap().is_none());
    assert_eq!(crate::cmd::manufacture_view(&s, Some("setup-9")).unwrap().unwrap().id, "setup-1");
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4}));
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": three_holes()}));
    // An operation that can't be worked out says why and the rest are still drawn.
    run(
        &mut s,
        "cam.op.drill",
        json!({"setup": "setup-1", "tool": 3, "name": "Too high", "drill": {"holes": [[0, 0]], "r_above": 40, "depth": 5, "depth_to": "full_diameter", "cycle": {"type": "drill", "dwell": 0}}}),
    );
    let undo = s.undo.len();
    let view = crate::cmd::manufacture_view(&s, None).unwrap().unwrap();
    assert_eq!(s.undo.len(), undo, "a view changes nothing");
    assert_eq!((view.id.as_str(), view.operations.len()), ("setup-1", 3));
    assert_eq!((view.placement.origin.x, view.placement.origin.y, view.placement.origin.z), (30.0, 20.0, 21.0));
    // Facing: 2 rapids in (the first goes nowhere and is left out: 1), a plunge, 4 passes and 3
    // steps, 2 rapids out.
    let face = view.operations[0].pieces.as_ref().unwrap();
    let count =
        |pieces: &[(Drawn, solidcraft_kernel::api::Vec3, solidcraft_kernel::api::Vec3)], kind: Drawn| pieces.iter().filter(|x| x.0 == kind).count();
    assert_eq!((count(face, Drawn::Rapid), count(face, Drawn::Plunge), count(face, Drawn::Cut)), (3, 1, 7));
    // Drilling starts where facing ended (X -43, Y -17 at the clearance height) and its pecks cut
    // straight down: six a hole.
    let drill = view.operations[1].pieces.as_ref().unwrap();
    assert_eq!((drill[0].1.x, drill[0].1.y, drill[0].1.z), (-43.0, -17.0, 25.0));
    assert_eq!((count(drill, Drawn::Plunge), count(drill, Drawn::Cut)), (18, 0));
    assert!(view.operations[2].pieces.as_ref().unwrap_err().contains("above the clearance height"), "{:?}", view.operations[2].pieces.as_ref().err());
    // A setup that can't be placed says why, in plain words.
    run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "model_bodies": ["Gone"]}));
    let why = crate::cmd::manufacture_view(&s, Some("setup-1")).err().unwrap();
    assert!(why.contains("'Gone' is not in the design") && !why.contains("cam.view"), "{why}");
}

#[test]
fn a_program_is_posted_to_a_file_and_never_over_one_by_surprise() {
    let mut s = shop();
    let dir = std::env::temp_dir().join(format!("solidcraft-cam-post-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("bracket.nc").to_string_lossy().to_string();
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "path": file}));
    assert_eq!(posted["path"], json!(file));
    // The file holds exactly the program returned.
    assert_eq!(std::fs::read_to_string(&file).unwrap(), posted["text"].as_str().unwrap());
    // A second post to the same file is refused unless it is asked to replace it.
    assert!(refused(&mut s, "cam.post", json!({"setup": "setup-1", "post": "rs274", "path": file})).contains("could not write the program"));
    assert!(std::fs::read_to_string(&file).unwrap().starts_with("%\nO00001"), "the Haas program is still there");
    run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "rs274", "path": file, "overwrite": true}));
    assert!(std::fs::read_to_string(&file).unwrap().starts_with("(Setup 1)"));
    // Without a path nothing is written and none is reported.
    assert_eq!(run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "rs274"}))["path"], json!(null));
    assert!(refused(&mut s, "cam.post", json!({"setup": "setup-1", "post": "rs274", "path": ""})).contains("invalid file path"));
    // A program that can't be posted writes nothing.
    let missing = dir.join("none.nc").to_string_lossy().to_string();
    assert!(refused(&mut s, "cam.post", json!({"setup": "setup-9", "post": "rs274", "path": missing})).contains("no setup"));
    assert!(!std::path::Path::new(&missing).exists());
}

#[test]
fn forms_are_offered_the_posts_and_the_tools_that_can_do_the_work() {
    let library = crate::cmd::manufacture_post_library(None);
    let ids: Vec<&str> = library.posts.iter().map(|post| post.post.as_str()).collect();
    // Three for mills and, since decision 0078 of the CAM work, two for lathes.
    assert_eq!(ids, ["fanuc_lathe", "fanuc_mill", "haas_lathe", "haas_mill", "rs274"]);
    assert!(library.posts.iter().all(|post| !post.name.is_empty() && post.vendor == "SolidCraft" && post.file.is_none()));
    assert!(library.folder.is_none() && library.unread.is_empty());
    let mut s = drilling();
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    let numbers = |s: &Session, operation: &str| crate::cmd::manufacture_tools(&s.doc, operation).iter().map(|t| t.number).collect::<Vec<_>>();
    // Tool 3 is a drill, tool 4 a flat end mill: both face and both drill. The mill is the one made to face.
    assert_eq!((numbers(&s, "face"), numbers(&s, "drill"), numbers(&s, "any")), (vec![3, 4], vec![3, 4], vec![3, 4]));
    let faces = crate::cmd::manufacture_tools(&s.doc, "face");
    assert_eq!((faces[1].diameter, faces[0].starts, faces[1].starts), (20.0, false, true));
    assert!(crate::cmd::manufacture_tools(&Session::default().doc, "face").is_empty());
}

#[test]
fn a_form_previews_an_operation_before_it_is_made() {
    use solidcraft_cam::Drawn;
    use std::f64::consts::PI;
    let mut s = drilling();
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    let before = run(&mut s, "cam.data", json!({}));
    let preview = |s: &Session, command: &str, params: Value| crate::cmd::manufacture_preview(s, command, &params);
    let count =
        |pieces: &[(Drawn, solidcraft_kernel::api::Vec3, solidcraft_kernel::api::Vec3)], kind: Drawn| pieces.iter().filter(|x| x.0 == kind).count();
    // The facing `cam.op.face` would make (see the facing test): 200 m/min on a 20 mm tool, 0.05 mm
    // a tooth on four teeth; three rapids, a plunge, four passes and three steps. It cuts a 6 mm
    // plunge at half the feed and 378 mm at the feed: 1950 / rpm minutes, which is 0.195 pi.
    let face = preview(&s, "cam.op.face", json!({"setup": "setup-1", "tool": 4})).unwrap();
    let rpm = 200_000.0 / (20.0 * PI);
    assert!((face.rpm - rpm).abs() < 1e-9 && (face.feed - 0.2 * rpm).abs() < 1e-9, "{} rpm, {} mm/min", face.rpm, face.feed);
    assert_eq!((count(&face.pieces, Drawn::Rapid), count(&face.pieces, Drawn::Plunge), count(&face.pieces, Drawn::Cut)), (3, 1, 7));
    assert!((face.cut_minutes - 0.195 * PI).abs() < 1e-9, "{}", face.cut_minutes);
    assert_eq!((face.placement.origin.x, face.placement.origin.y, face.placement.origin.z), (30.0, 20.0, 21.0));
    assert!(face.notes.is_empty(), "{:?}", face.notes);
    // A speed and feed typed in are the ones used. At half the stepover the first pass is at Y 24
    // (the stock's edge at 21, the tool's radius 10 out, 7 in) and the last at -24: 48 mm in gaps
    // of at most 7 is eight passes and seven steps.
    let typed = preview(&s, "cam.op.face", json!({"setup": "setup-1", "tool": 4, "face": {"rpm": 5000, "feed": 1200, "stepover": 7}})).unwrap();
    assert_eq!((typed.rpm, typed.feed), (5000.0, 1200.0));
    assert_eq!(count(&typed.pieces, Drawn::Cut), 8 + 7);
    // A drill: 100 m/min on 10 mm, three holes of six pecks each.
    let drill = preview(&s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": three_holes()})).unwrap();
    assert!((drill.rpm - 100_000.0 / (10.0 * PI)).abs() < 1e-9);
    assert_eq!((count(&drill.pieces, Drawn::Plunge), count(&drill.pieces, Drawn::Cut)), (18, 0));
    // What would stop the operation is said in plain words, with no operation or command named.
    let why = |s: &Session, command: &str, params: Value| preview(s, command, params).err().unwrap_or_else(|| panic!("{command} was previewed"));
    for (command, params, expect) in [
        ("cam.op.face", json!({"setup": "setup-9", "tool": 4}), "the design has no setup 'setup-9'"),
        ("cam.op.face", json!({"setup": "setup-1", "tool": 9}), "the design has no tool 9"),
        ("cam.op.face", json!({"setup": "setup-1", "tool": 4, "face": {"stepover": 0}}), "the stepover must be at least"),
        ("cam.op.face", json!({"setup": "setup-1", "tool": 4, "face": {"rpm": 1e300}}), "rpm must be above 0"),
        ("cam.op.face", json!({"setup": 5}), "parameters:"),
        ("cam.op.face", json!(null), "parameters:"),
        ("cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": {"holes": []}}), "drill:"),
        (
            "cam.post",
            json!({"setup": "setup-1", "post": "rs274"}),
            "not a command that adds a drill, face, contour, bore, pocket, slot, engrave, thread, chamfer or turning operation",
        ),
    ] {
        let said = why(&s, command, params.clone());
        assert!(said.contains(expect), "{command} {params}: {said:?} does not say {expect:?}");
        assert!(!said.starts_with("operation") && !said.contains("cam.preview"), "{said}");
    }
    // A tool with no numbers of its own: the two ways out are named, and a speed and feed typed in
    // is one of them.
    let with_its_numbers = without_numbers(&mut s, 4);
    let said = why(&s, "cam.op.face", json!({"setup": "setup-1", "tool": 4}));
    assert!(said.contains("give the tool its speed") && said.contains("rpm and feed") && !said.starts_with("operation"), "{said}");
    assert!(preview(&s, "cam.op.face", json!({"setup": "setup-1", "tool": 4, "face": {"rpm": 5000, "feed": 1200}})).is_ok());
    run(&mut s, "cam.tool.edit", json!({"number": 4, "tool": with_its_numbers}));
    // A preview adds nothing to the design.
    assert_eq!(run(&mut s, "cam.data", json!({})), before);
    // One of the design's own operations still says which it is.
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4}));
    without_numbers(&mut s, 4);
    assert!(refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"})).contains("operation op-1 (Face 1): "));
}

#[test]
fn a_form_previews_a_setup_before_it_is_made() {
    let mut s = Session::default();
    let preview = |s: &Session, params: Value| crate::cmd::manufacture_setup_preview(s, "cam.setup.create", &params);
    // Nothing to machine yet: the reason, as the setup's own commands give it.
    assert!(preview(&s, json!({})).unwrap_err().contains("has no bodies to machine"));
    run(&mut s, "solid.box", json!({"length": 60, "width": 40, "height": 20, "corner": [0, 0, 0], "body_name": "Block"}));
    let before = run(&mut s, "cam.data", json!({}));
    // The vise setup on the 60 x 40 x 20 block: 1 mm over on the sides and top, origin at the top
    // centre of the stock.
    let vise = preview(&s, json!({})).unwrap();
    assert_eq!((vise.origin.x, vise.origin.y, vise.origin.z), (30.0, 20.0, 21.0));
    assert_eq!((vise.stock.min.x, vise.stock.min.y, vise.stock.min.z), (-31.0, -21.0, -21.0));
    assert_eq!((vise.stock.max.x, vise.stock.max.y, vise.stock.max.z), (31.0, 21.0, 0.0));
    // No parameters at all are the defaults too, as for the command.
    assert_eq!(preview(&s, json!(null)).unwrap(), vise);
    // 5 mm on the sides, 2 on top, 3 underneath, origin at the front left corner of the top: the
    // stock runs from the origin 70 along X, 50 along Y and 25 down.
    let corner = preview(
        &s,
        json!({
            "stock": {"kind": "relative_box", "offsets": {"x_min": 5, "x_max": 5, "y_min": 5, "y_max": 5, "z_min": 3, "z_max": 2}},
            "wcs": {"origin": {"kind": "stock_box", "anchor": {"x": "min", "y": "min", "z": "max"}}, "orientation": {"kind": "model"}},
            "work_offset": 2
        }),
    )
    .unwrap();
    assert_eq!((corner.origin.x, corner.origin.y, corner.origin.z), (-5.0, -5.0, 22.0));
    assert_eq!((corner.stock.min.x, corner.stock.min.y, corner.stock.min.z), (0.0, 0.0, -25.0));
    assert_eq!((corner.stock.max.x, corner.stock.max.y, corner.stock.max.z), (70.0, 50.0, 0.0));
    // What the command would refuse, the preview refuses in the same words, without its name.
    for (params, expect) in [
        (json!({"work_offset": 9}), "work offset"),
        (json!({"stock": {"kind": "relative_box", "offsets": {"x_min": -1, "x_max": 1, "y_min": 1, "y_max": 1, "z_min": 0, "z_max": 1}}}), "stock"),
        (json!({"stock": {"kind": "round"}}), "stock:"),
        (json!({"name": 5}), "parameters:"),
        (json!([1, 2]), "parameters:"),
    ] {
        let said = preview(&s, params.clone()).err().unwrap_or_else(|| panic!("{params} was previewed"));
        assert!(said.contains(expect) && !said.contains("cam.preview"), "{params}: {said:?} does not say {expect:?}");
        let command = refused(&mut s, "cam.setup.create", params.clone());
        assert!(command.contains(&said), "{params}: the command says {command:?}, the preview {said:?}");
    }
    // A setup that names a body the design lacks can be made (the body may come back), but there
    // is nowhere to draw it: the preview says so.
    assert!(preview(&s, json!({"model_bodies": ["Gone"]})).unwrap_err().contains("'Gone' is not in the design"));
    // A preview adds nothing to the design.
    assert_eq!(run(&mut s, "cam.data", json!({})), before);
}

#[test]
fn a_feed_the_machine_cannot_reach_is_warned_of_everywhere_and_refused_nowhere() {
    let mut s = drilling();
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "machine": "haas_vf4ss"}));
    let face = |feed: f64| json!({"setup": "setup-1", "tool": 4, "face": {"rpm": 10000, "feed": feed}});
    let preview = |s: &Session, feed: f64| crate::cmd::manufacture_preview(s, "cam.op.face", &face(feed)).unwrap();
    // 833 in/min, 21 158.2 mm/min, is as fast as it cuts.
    assert_eq!(preview(&s, 21_158.2).warnings, vec![]);
    let fast = preview(&s, 1e6);
    let warning = fast.warnings[0].text.clone();
    assert!(warning.contains("1000000 mm/min (39370 in/min)") && warning.contains("the Haas VF-4SS can cut"), "{warning}");
    assert!(!fast.notes.contains(&warning), "it is said once: {:?}", fast.notes);
    let id = run(&mut s, "cam.op.face", face(1e6))["id"].clone();
    let said = |value: &Value| value.to_string().matches("1000000 mm/min (39370 in/min)").count();
    let worked = run(&mut s, "cam.op.toolpath", json!({"id": id}));
    assert_eq!((worked["notes"][0].as_str(), said(&worked["notes"])), (Some(warning.as_str()), 1), "{worked}");
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "units": "mm"}));
    assert_eq!(said(&posted["notes"]), 1, "{}", posted["notes"]);
    assert!(posted["text"].as_str().unwrap().contains("F1000000."), "the feed is not lowered: {}", posted["text"]);
    assert!(run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}))["notes"].to_string().contains("39370 in/min"));
    // That very feed is the most there is, and is past it once it is rounded to a feed in inches,
    // so an inch program of it is refused. Nothing but the warning says so of one a little lower.
    let inch = json!({"setup": "setup-1", "post": "haas_mill", "units": "inch"});
    assert!(refused(&mut s, "cam.post", inch.clone()).contains("at most 1000000 mm/min"));
    run(&mut s, "cam.op.edit", json!({"id": id, "face": {"rpm": 10000, "feed": 990_600}}));
    let posted = run(&mut s, "cam.post", inch);
    assert!(posted["text"].as_str().unwrap().contains("F39000."), "{}", posted["text"]);
    assert_eq!(posted["notes"].to_string().matches("990600 mm/min (39000 in/min)").count(), 1, "{}", posted["notes"]);
    // On another machine, that machine's: the generic mill is warned of at less.
    run(&mut s, "cam.op.edit", json!({"id": id, "face": {"rpm": 10000, "feed": 15000}}));
    assert_eq!(said(&run(&mut s, "cam.op.toolpath", json!({"id": id}))["notes"]), 0);
    run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "machine": "generic_mill"}));
    assert!(run(&mut s, "cam.op.toolpath", json!({"id": id}))["notes"].to_string().contains("most mills can cut"));
    // A hand-made toolpath goes by no field, and is warned of too.
    let mut by_hand = bracket();
    by_hand["moves"][0]["tool"] = json!(4);
    by_hand["moves"][3]["feed"] = json!(1e6);
    let id = run(&mut s, "cam.op.manual", json!({"setup": "setup-1", "tool": 4, "toolpath": by_hand}))["id"].clone();
    assert_eq!(said(&run(&mut s, "cam.op.toolpath", json!({"id": id}))["notes"]), 1);
}

#[test]
fn a_tool_not_made_to_face_and_a_level_past_its_flutes_are_warned_of_everywhere_and_refused_nowhere() {
    let mut s = drilling();
    let mut mill = mill20();
    mill["geometry"]["flute_length"] = json!(5.0);
    run(&mut s, "cam.tool.create", json!({"tool": mill}));
    // Every tool is there to pick, and a form starts with one made to face.
    let tools = crate::cmd::manufacture_tools(&s.doc, "face");
    assert_eq!(tools.iter().map(|tool| (tool.number, tool.starts)).collect::<Vec<_>>(), [(3, false), (4, true)]);
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4, "face": {"rpm": 2000, "feed": 500}}));
    let preview = |s: &Session, tool: u32, bottom: f64| {
        let params = json!({"setup": "setup-1", "tool": tool, "face": {"rpm": 2000, "feed": 500, "bottom": bottom}});
        crate::cmd::manufacture_preview(s, "cam.op.face", &params).unwrap()
    };
    let about = |preview: &crate::cmd::OperationPreview| preview.warnings.iter().map(|warning| warning.about).collect::<Vec<_>>();
    // In the form, each once, and what it is about.
    let drill = preview(&s, 3, -1.0);
    assert!(about(&drill).first() == Some(&About::Tool) && drill.warnings[0].text.contains("is a drill, not made to face"), "{:?}", drill.warnings);
    let deep = preview(&s, 4, -8.0);
    assert!(about(&deep) == [About::Passes] && deep.warnings[0].text.contains("past tool 4's 5 mm of flutes"), "{:?}", deep.warnings);
    assert!(deep.notes.iter().chain(&drill.notes).all(|note| !note.contains("flutes") && !note.contains("not made")));
    // In the toolpath, the program and the sheet, which are made as they were asked for.
    for (change, words) in [
        (json!({"tool": 3, "face": {"rpm": 2000, "feed": 500}}), "is a drill, not made to face"),
        (json!({"tool": 4, "face": {"rpm": 2000, "feed": 500, "bottom": -8}}), "past tool 4's 5 mm of flutes"),
    ] {
        let mut params = change.clone();
        params["id"] = json!("op-1");
        run(&mut s, "cam.op.edit", params);
        let said = |value: &Value| value["notes"].to_string().matches(words).count();
        assert_eq!(said(&run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}))), 1, "{words}");
        let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "units": "mm"}));
        assert_eq!(said(&posted), 1, "{words}: {}", posted["notes"]);
        assert!(posted["text"].as_str().unwrap().contains(&format!("T{}", change["tool"])));
        assert_eq!(said(&run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}))), 1, "{words}");
    }
}

#[test]
fn a_contour_with_any_tool_and_one_that_cuts_the_part_free_are_warned_of_everywhere_and_refused_nowhere() {
    let mut s = drilling();
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    for form in ["contour", "bore"] {
        let tools = crate::cmd::manufacture_tools(&s.doc, form);
        assert_eq!(tools.iter().map(|tool| (tool.number, tool.starts)).collect::<Vec<_>>(), [(3, false), (4, true)], "{form}");
    }
    // Tool 3 is a drill 10 mm across with 40 mm of flutes. The block is 20 high with 1 over it: 21 deep.
    let contour = |bottom: Value| json!({"setup": "setup-1", "tool": 3, "contour": {"rpm": 2000, "feed": 500, "bottom": bottom}});
    let words = [
        "is a drill, not made to cut along a wall",
        "above its tip: below that it leaves stock on the wall",
        "nothing holds a part that is cut all the way down",
    ];
    let preview = crate::cmd::manufacture_preview(&s, "cam.op.contour", &contour(json!(null))).unwrap();
    let about: Vec<About> = preview.warnings.iter().map(|warning| warning.about).collect();
    assert_eq!(about, [About::Tool, About::Tool, About::Holding], "{:?}", preview.warnings);
    assert!(preview.warnings.iter().zip(words).all(|(warning, words)| warning.text.contains(words)), "{:?}", preview.warnings);
    run(&mut s, "cam.op.contour", contour(json!(null)));
    let places = |s: &mut Session| {
        let posted = run(s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "units": "mm"}));
        [run(s, "cam.op.toolpath", json!({"id": "op-1"})), posted, run(s, "cam.setup.sheet", json!({"setup": "setup-1"}))]
            .map(|value| words.map(|words| value["notes"].to_string().matches(words).count()))
    };
    assert_eq!(places(&mut s), [[1, 1, 1]; 3]);
    // Stopped above its bottom, the part is held by what is left under it.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"rpm": 2000, "feed": 500, "bottom": -15}}));
    assert_eq!(places(&mut s), [[1, 1, 0]; 3]);
    // A depth that comes out as 3.3000000000000003 is said as 3.3, in the toolpath's notes too.
    let mut stub = mill20();
    (stub["number"], stub["geometry"]["flute_length"]) = (json!(7), json!(0.2));
    run(&mut s, "cam.tool.create", json!({"tool": stub}));
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "tool": 7, "contour": {"rpm": 2000, "feed": 500, "bottom": -(1.1 + 2.2)}}));
    let notes = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}))["notes"].to_string();
    assert!(notes.contains("the cut is 3.3 mm deep, more than the 0.2 mm tool 7 reaches down a wall"), "{notes}");
}

#[test]
fn a_pocket_with_a_ball_and_rest_machining_after_one_are_warned_of_everywhere() {
    // The plate with a pocket 60 x 40, 6 deep, and the 10 mm end mill (tool 2). Tool 4 is a flat end mill 20 across, tool 5 a ball
    // end mill 20 across and tool 6 one of 10.
    let mut s = plate();
    boxed(&mut s, [20.0, 20.0, 14.0], [60.0, 40.0, 6.0], "cut");
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    for (number, diameter) in [(5, 20.0), (6, 10.0)] {
        let mut ball = mill20();
        (ball["number"], ball["kind"]) = (json!(number), json!("ball_end_mill"));
        (ball["geometry"]["diameter"], ball["geometry"]["corner_radius"]) = (json!(diameter), json!(0.5 * diameter));
        run(&mut s, "cam.tool.create", json!({"tool": ball}));
    }
    let tools = crate::cmd::manufacture_tools(&s.doc, "pocket");
    assert!(tools.len() == 4 && tools.iter().all(|tool| tool.starts == [2, 4].contains(&tool.number)), "{tools:?}");
    let pocket = |tool: u32, more: Value| {
        let mut pocket = json!({"pockets": [[0, 0]], "rpm": 2000, "feed": 500});
        pocket.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        json!({"setup": "setup-1", "tool": tool, "pocket": pocket})
    };
    let places = |s: &mut Session, id: &Value, words: &str| {
        let posted = run(s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "units": "mm"}));
        [run(s, "cam.op.toolpath", json!({"id": id})), posted, run(s, "cam.setup.sheet", json!({"setup": "setup-1"}))]
            .map(|value| value["notes"].to_string().matches(words).count())
    };
    // The ball's own, with a finishing pass.
    let id = run(&mut s, "cam.op.pocket", pocket(6, json!({"finish": 0.5})))["id"].clone();
    for words in ["is a ball end mill, not made to cut a pocket", "it leaves ridges up to", "to its finishing pass tool 6 goes straight down"] {
        assert_eq!(places(&mut s, &id, words), [1, 1, 1], "{words}");
    }
    run(&mut s, "cam.op.delete", json!({"id": id}));
    // Rest machining with tool 2 after a tool of 20: with none before it, after the flat one, and after the ball.
    let rest = |s: &mut Session, before: Option<u32>| {
        let before = before.map(|tool| run(s, "cam.op.pocket", pocket(tool, json!({})))["id"].clone());
        let preview = crate::cmd::manufacture_preview(s, "cam.op.pocket", &pocket(2, json!({"rest": 20}))).unwrap();
        let id = run(s, "cam.op.pocket", pocket(2, json!({"rest": 20})))["id"].clone();
        let said: Vec<(About, String)> =
            preview.warnings.iter().filter(|w| w.text.starts_with("rest machining")).map(|w| (w.about, w.text.clone())).collect();
        let everywhere = places(s, &id, "rest machining takes");
        for id in before.iter().chain([&id]) {
            run(s, "cam.op.delete", json!({"id": id}));
        }
        (said, everywhere)
    };
    let (said, everywhere) = rest(&mut s, None);
    assert!(
        said.len() == 1 && said[0].0 == About::Passes && said[0].1.contains("no operation before it in this setup has a tool that wide"),
        "{said:?}"
    );
    assert_eq!(everywhere, [1, 1, 1]);
    assert_eq!(rest(&mut s, Some(4)), (vec![], [0, 0, 0]));
    let (said, everywhere) = rest(&mut s, Some(5));
    assert!(
        said.len() == 1 && said[0].1.contains("takes tool 5 to have cleared its whole width") && said[0].1.contains("up to 10.000 mm"),
        "{said:?}"
    );
    assert_eq!(everywhere, [1, 1, 1]);
}

#[test]
fn holes_past_the_flutes_are_warned_of_everywhere_and_refused_nowhere() {
    // Tool 3 has 40 mm of flutes.
    let mut s = drilling();
    let drill = json!({"setup": "setup-1", "tool": 3, "drill": {"holes": [[0, 0]], "depth": 45, "cycle": {"type": "peck", "peck": 3}}});
    let words = "the holes go 45 mm deep, past tool 3's 40 mm of flutes: chips can pack";
    let preview = crate::cmd::manufacture_preview(&s, "cam.op.drill", &drill).unwrap();
    assert!(preview.warnings.len() == 1 && preview.warnings[0].about == About::Depth, "{:?}", preview.warnings);
    assert!(preview.warnings[0].text.contains(words) && !preview.notes.iter().any(|note| note.contains("flutes")));
    let id = run(&mut s, "cam.op.drill", drill)["id"].clone();
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "units": "mm"}));
    assert!(posted["text"].as_str().unwrap().contains("G83 X0. Y0. Z-46."), "{}", posted["text"]);
    for value in [run(&mut s, "cam.op.toolpath", json!({"id": id})), posted, run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}))] {
        assert_eq!(value["notes"].to_string().matches(words).count(), 1, "{}", value["notes"]);
    }
}

#[test]
fn a_chamfer_with_a_drill_is_warned_of_everywhere_and_refused_nowhere() {
    // Tool 3 is a drill; tool 6 a chamfer mill, which a form starts with.
    let mut s = drilling();
    run(&mut s, "cam.tool.create", json!({"tool": chamfer10()}));
    let offered = crate::cmd::manufacture_tools(&s.doc, "chamfer");
    let starts: Vec<(u32, bool)> = offered.iter().filter(|tool| [3, 6].contains(&tool.number)).map(|tool| (tool.number, tool.starts)).collect();
    assert_eq!(starts, [(3, false), (6, true)]);
    let chamfer = json!({"setup": "setup-1", "tool": 3});
    let words = "tool 3 is a drill, not made to cut a chamfer: it is made to cut going down, and can break cutting sideways";
    let preview = crate::cmd::manufacture_preview(&s, "cam.op.chamfer", &chamfer).unwrap();
    assert!(preview.warnings.len() == 1 && preview.warnings[0].about == About::Tool, "{:?}", preview.warnings);
    assert!(preview.warnings[0].text.contains(words) && !preview.notes.iter().any(|note| note.contains(words)));
    let id = run(&mut s, "cam.op.chamfer", chamfer)["id"].clone();
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "units": "mm"}));
    for value in [run(&mut s, "cam.op.toolpath", json!({"id": id})), posted, run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}))] {
        assert_eq!(value["notes"].to_string().matches(words).count(), 1, "{}", value["notes"]);
    }
}

#[test]
fn an_engraving_with_a_drill_past_its_flutes_is_warned_of_everywhere_and_refused_nowhere() {
    // Tool 3 is a drill with 40 mm of flutes; tool 7 an engraving tool, which a form starts with.
    let mut s = drilling();
    run(&mut s, "cam.tool.create", json!({"tool": engraver()}));
    let sketch = run(&mut s, "sketch.create", json!({"plane": "XY", "offset": 20}));
    run(&mut s, "sketch.line", json!({"points": [[10, 10], [40, 10]]}));
    run(&mut s, "sketch.finish", json!({}));
    let found = crate::cmd::manufacture_sketches(&s, "setup-1").unwrap();
    assert_eq!(found.len(), 1, "{sketch}");
    let offered = crate::cmd::manufacture_tools(&s.doc, "engrave");
    assert_eq!(offered.iter().map(|tool| (tool.number, tool.starts)).collect::<Vec<_>>(), [(3, false), (7, true)]);
    let engrave = json!({"setup": "setup-1", "tool": 3, "engrave": {"sketch": found[0].name, "depth": 40.5}});
    let words = ["tool 3 is a drill, not made to engrave", "the engraving is 40.5 mm deep, past tool 3's 40 mm of flutes"];
    let preview = crate::cmd::manufacture_preview(&s, "cam.op.engrave", &engrave).unwrap();
    let about: Vec<About> = preview.warnings.iter().map(|warning| warning.about).collect();
    assert_eq!(about, [About::Tool, About::Depth], "{:?}", preview.warnings);
    let id = run(&mut s, "cam.op.engrave", engrave)["id"].clone();
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "units": "mm"}));
    for value in [run(&mut s, "cam.op.toolpath", json!({"id": id})), posted, run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}))] {
        for words in words {
            assert_eq!(value["notes"].to_string().matches(words).count(), 1, "{words}: {}", value["notes"]);
        }
    }
}

#[test]
fn a_thread_with_an_end_mill_is_warned_of_everywhere_and_refused_nowhere() {
    // Tool 2 is a 10 mm end mill, and tool 8 a thread mill, which a form starts with.
    let mut s = plate();
    run(&mut s, "cam.tool.create", json!({"tool": thread_mill()}));
    let offered = crate::cmd::manufacture_tools(&s.doc, "thread");
    assert_eq!(offered.iter().map(|tool| (tool.number, tool.starts, tool.pitch)).collect::<Vec<_>>(), [(2, false, None), (8, true, Some(1.5))]);
    let thread = |pitch: Value| json!({"setup": "setup-1", "tool": 2, "thread": {"holes": [[0, 0]], "diameter": 16, "pitch": pitch, "depth": 6}});
    let none = crate::cmd::manufacture_preview(&s, "cam.op.thread", &thread(json!(null))).err().unwrap();
    assert!(none.contains("tool 2 has no thread pitch: give the thread's"), "{none}");
    let flutes = run(&mut s, "cam.data", json!({}))["data"]["tools"][0]["geometry"]["flute_length"].as_f64().unwrap();
    let words = [
        "tool 2 is a flat end mill, not made to mill a thread".to_string(),
        format!("tool 2's {flutes} mm of flutes are longer than the pitch, 2 mm"),
    ];
    let preview = crate::cmd::manufacture_preview(&s, "cam.op.thread", &thread(json!(2))).unwrap();
    assert!(preview.warnings.len() == 2 && preview.warnings.iter().all(|warning| warning.about == About::Tool), "{:?}", preview.warnings);
    assert_eq!(preview.numbers["turns"], json!(3));
    let id = run(&mut s, "cam.op.thread", thread(json!(2)))["id"].clone();
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "units": "mm"}));
    for value in [run(&mut s, "cam.op.toolpath", json!({"id": id})), posted, run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}))] {
        for words in &words {
            assert_eq!(value["notes"].to_string().matches(words.as_str()).count(), 1, "{words}: {}", value["notes"]);
        }
    }
    // The end mill takes the wall of the hole away, which the simulation finds: there is no hole in the plate.
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1"}));
    assert!(sim["gouge_count"].as_u64().unwrap() > 0 && sim["operations"][0]["skipped"].is_null(), "{sim:#}");
}

#[test]
fn going_straight_down_into_stock_after_a_tab_is_warned_of_everywhere() {
    let mut s = drilling();
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    let contour = |tabs: Value| json!({"setup": "setup-1", "tool": 4, "contour": {"rpm": 2000, "feed": 500, "tabs": tabs}});
    let words = "after each tab tool 4 goes straight down into stock, up to 2.000 mm: it must cut at its center";
    let preview = |s: &Session, tabs: Value| crate::cmd::manufacture_preview(s, "cam.op.contour", &contour(tabs)).unwrap();
    let held = preview(&s, json!({"count": 2}));
    assert!(held.warnings.iter().filter(|warning| warning.about == About::Tool && warning.text.contains(words)).count() == 1, "{:?}", held.warnings);
    assert!(!held.notes.iter().any(|note| note.contains(words)), "{:?}", held.notes);
    assert!(!preview(&s, json!(null)).warnings.iter().any(|warning| warning.text.contains("after each tab")));
    run(&mut s, "cam.op.contour", contour(json!({"count": 2})));
    let said = |value: &Value| value["notes"].to_string().matches(words).count();
    assert_eq!(said(&run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}))), 1);
    assert_eq!(said(&run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "units": "mm"}))), 1);
    assert_eq!(said(&run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}))), 1);
}

#[test]
fn a_spindle_speed_the_machine_cannot_reach_is_warned_of_everywhere_and_refused_nowhere() {
    let mut s = drilling();
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "machine": "haas_vf4ss"}));
    let face = |rpm: f64, feed: f64| json!({"setup": "setup-1", "tool": 4, "face": {"rpm": rpm, "feed": feed}});
    let preview = |s: &Session, rpm: f64, feed: f64| crate::cmd::manufacture_preview(s, "cam.op.face", &face(rpm, feed)).unwrap();
    // 12 000 rev/min is its top speed. (Past 200 000 there is no operation, on any machine.)
    assert_eq!(preview(&s, 12_000.0, 600.0).warnings, vec![]);
    let fast = preview(&s, 150_000.0, 600.0);
    let warning = fast.warnings[0].text.clone();
    assert!(warning.contains("150000 rpm") && warning.contains("the Haas VF-4SS") && warning.contains("12000"), "{warning:?}");
    assert!(!fast.notes.contains(&warning), "it is said once: {:?}", fast.notes);
    let id = run(&mut s, "cam.op.face", face(150_000.0, 600.0))["id"].clone();
    let said = |value: &Value| value.to_string().matches("150000 rpm").count();
    let worked = run(&mut s, "cam.op.toolpath", json!({"id": id}));
    assert_eq!((worked["notes"][0].as_str(), said(&worked["notes"])), (Some(warning.as_str()), 1), "{worked}");
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "units": "mm"}));
    assert_eq!(said(&posted["notes"]), 1, "{}", posted["notes"]);
    assert!(posted["text"].as_str().unwrap().contains("S150000"), "the speed is not lowered: {}", posted["text"]);
    assert!(run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}))["notes"].to_string().contains("150000 rpm"));
    // With a feed that is too fast as well, both are said.
    let both = preview(&s, 150_000.0, 1e6).warnings[0].text.clone();
    assert!(both.contains("150000 rpm") && both.contains("1000000 mm/min (39370 in/min)"), "{both}");
    // On another machine, that machine's: 11 000 is past the generic mill's 10 000.
    run(&mut s, "cam.op.edit", json!({"id": id, "face": {"rpm": 11_000, "feed": 600}}));
    assert!(!run(&mut s, "cam.op.toolpath", json!({"id": id}))["notes"].to_string().contains("rpm"));
    run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "machine": "generic_mill"}));
    let notes = run(&mut s, "cam.op.toolpath", json!({"id": id}))["notes"].to_string();
    assert!(notes.contains("11000 rpm") && notes.contains("most mills"), "{notes}");
    // A hand-made toolpath goes by no field, and is warned of too.
    let mut by_hand = bracket();
    by_hand["moves"][0]["tool"] = json!(4);
    for m in by_hand["moves"].as_array_mut().unwrap().iter_mut().filter(|m| !m["rpm"].is_null()) {
        m["rpm"] = json!(150_000.0);
    }
    let id = run(&mut s, "cam.op.manual", json!({"setup": "setup-1", "tool": 4, "toolpath": by_hand}))["id"].clone();
    assert_eq!(said(&run(&mut s, "cam.op.toolpath", json!({"id": id}))["notes"]), 1);
}

#[test]
fn an_inch_sheet_and_program_say_their_notes_in_inches_too() {
    let mut s = drilling();
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    let fixed = json!({"origin": {"kind": "explicit", "point": [25.4, 0, 20]}, "orientation": {"kind": "model"}});
    run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "wcs": fixed}));
    // The drilling goes 5 mm below the block: the simulation says so in mm.
    let drill = json!({"holes": [[10, 10]], "depth": 25, "cycle": {"type": "drill", "dwell": 0}, "rpm": 1000, "feed": 100});
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": drill}));
    // One deeper than its flutes is in the sheet with why it is left out.
    let deep = json!({"holes": [[10, 10]], "depth": 60, "cycle": {"type": "drill", "dwell": 0}, "rpm": 1000, "feed": 100});
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": deep}));
    let sheet = |s: &mut Session, units: &str| run(s, "cam.setup.sheet", json!({"setup": "setup-1", "units": units}));
    let (mm, inch) = (sheet(&mut s, "mm"), sheet(&mut s, "inch"));
    let (mm_page, inch_page) = (mm["html"].as_str().unwrap(), inch["html"].as_str().unwrap());
    assert!(mm_page.contains("X 25.4 mm, Y 0 mm, Z 20 mm of the model") && !mm_page.contains(" in)"), "{mm_page}");
    assert!(inch_page.contains("X 25.4 mm (1.000 in), Y 0 mm (0.000 in), Z 20 mm (0.7874 in) of the model"), "{inch_page}");
    // 60 mm is 2.3622 in: why the second one can't be worked out.
    assert!(mm_page.contains("60 mm deep, past") && inch_page.contains("60 mm (2.3622 in) deep, past"), "{inch_page}");
    let below = |sheet: &Value| sheet["notes"].as_array().unwrap().iter().any(|n| n.as_str().unwrap().contains("below the bottom of the stock"));
    assert!(below(&mm) && below(&inch), "{} {}", mm["notes"], inch["notes"]);
    let said = inch["notes"].to_string();
    assert!(said.contains(" mm (") && said.matches(" mm ").count() == said.matches(" mm (").count(), "{said}");
    assert!(!mm["notes"].to_string().contains(" in)"), "{}", mm["notes"]);
}

#[test]
fn the_sheet_says_the_length_offset_the_program_calls() {
    // Every post calls the tool's number, whatever offset the tool keeps (decision 0053): T25
    // keeps 5, as T5 did when it was given another number.
    let mut s = drilling();
    let mut tool = run(&mut s, "cam.data", json!({}))["data"]["tools"][0].clone();
    (tool["number"], tool["length_offset"], tool["name"]) = (json!(25), json!(5), json!("Renumbered"));
    run(&mut s, "cam.tool.create", json!({"tool": tool}));
    let drill = json!({"holes": [[0, 0]], "depth": 5, "cycle": {"type": "drill", "dwell": 0}, "rpm": 1000, "feed": 100});
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 25, "drill": drill}));
    let sheet = run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}));
    let page = sheet["html"].as_str().unwrap();
    let row = page.lines().find(|line| line.contains("Renumbered") && line.starts_with("<tr><td class=\"n\">25</td>")).unwrap();
    // T, name, diameter, flutes, stick-out, H, D, lowest Z.
    let offset = row.split("<td").nth(6).unwrap();
    let warned = |notes: &Value| notes.to_string().matches("tool 25 keeps length offset 5, but the program calls H25").count();
    for post in ["haas_mill", "fanuc_mill", "rs274"] {
        let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": post}));
        let text = posted["text"].as_str().unwrap();
        let called: Vec<&str> = text.split_whitespace().filter(|word| word.starts_with('H') && word[1..].parse::<u32>().is_ok()).collect();
        assert_eq!(called, vec!["H25"], "{post}: {text}");
        assert!(offset.contains(">25<"), "{post} calls H25, and the sheet says {offset}: {row}");
        assert_eq!(warned(&posted["notes"]), 1, "{post}: {}", posted["notes"]);
    }
    assert_eq!(warned(&sheet["notes"]), 1, "{}", sheet["notes"]);
}

/// The plate of 100 x 80 x 20 and, 10 beside it, a block 40 high (a vise's jaw, say): faced and
/// cut round in setup-1 with an end mill whose flutes reach past both.
fn plate_and_jaw() -> Session {
    let mut s = plate();
    run(&mut s, "solid.box", json!({"length": 20, "width": 80, "height": 40, "corner": [110, 0, 0], "operation": "new", "body_name": "Jaw"}));
    let mut long = mill10();
    (long["number"], long["geometry"]["flute_length"], long["geometry"]["overall_length"]) = (json!(3), json!(50.0), json!(100.0));
    long["holder"]["stick_out"] = json!(60.0);
    run(&mut s, "cam.tool.create", json!({"tool": long}));
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 3, "face": {"rpm": 5000, "feed": 500}}));
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 3, "contour": {"rpm": 5000, "feed": 500}}));
    s
}

/// Where the zero of setup-1 is in the model, its bodies and its posted program.
fn zero_and_program(s: &mut Session) -> (Value, Value, String) {
    let m = run(s, "cam.setup.measure", json!({"id": "setup-1"}));
    let text = run(s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}))["text"].as_str().unwrap().to_string();
    (m["placement"]["origin"].clone(), m["bodies"].clone(), text)
}

fn show(s: &mut Session, body: &str, visible: bool) {
    run(s, "browser.visibility", json!({"items": [body], "visible": visible}));
}

#[test]
fn a_setup_that_lists_its_bodies_is_the_same_whatever_is_shown() {
    // Decision 0055. With 1 mm of stock on the sides and the top, the zero is over the middle.
    let mut s = plate_and_jaw();
    run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "model_bodies": ["Plate"]}));
    let was = zero_and_program(&mut s);
    assert!(near(&was.0, [50.0, 40.0, 21.0]) && was.1 == json!(["Plate"]), "{was:?}");
    for (body, visible) in [("Jaw", false), ("Jaw", true), ("Plate", false), ("Plate", true)] {
        show(&mut s, body, visible);
        assert_eq!(zero_and_program(&mut s), was, "{body} shown: {visible}");
    }
}

#[test]
fn a_setup_that_lists_no_bodies_says_which_it_machines_once_in_each_place() {
    let mut s = plate_and_jaw();
    // How often each place says it: the toolpaths, a form's preview, the simulation, the sheet
    // and the post.
    let said = |s: &mut Session, shown: &str| -> Vec<(String, usize)> {
        let warning = format!("machines every body that is shown ({shown})");
        let count = |v: &Value| v.to_string().matches(&warning).count();
        let mut all = Vec::new();
        for op in ["op-1", "op-2"] {
            all.push((op.to_string(), count(&run(s, "cam.op.toolpath", json!({"id": op}))["notes"])));
        }
        let face = json!({"setup": "setup-1", "tool": 3, "face": {"rpm": 5000, "feed": 500}});
        let preview = crate::cmd::manufacture_preview(s, "cam.op.face", &face).unwrap();
        let warnings = preview.warnings.iter().map(|warning| warning.text.clone()).collect::<Vec<_>>();
        all.push(("preview".into(), count(&json!([warnings, preview.notes]))));
        all.push(("simulation".into(), count(&run(s, "cam.simulate", json!({"setup": "setup-1"}))["notes"])));
        all.push(("sheet".into(), count(&run(s, "cam.setup.sheet", json!({"setup": "setup-1"}))["notes"])));
        all.push(("post".into(), count(&run(s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}))["notes"])));
        all
    };
    let times = |n: usize| -> Vec<(String, usize)> {
        ["op-1", "op-2", "preview", "simulation", "sheet", "post"].iter().map(|place| (place.to_string(), n)).collect()
    };
    // Both are machined, as before: X from -1 to 131, the top at 41, and all the way down.
    let (zero, bodies, text) = zero_and_program(&mut s);
    assert!(near(&zero, [65.0, 40.0, 41.0]) && bodies == json!(["Plate", "Jaw"]), "{zero} {bodies}");
    assert!(text.contains("Z-41."), "{text}");
    assert_eq!(said(&mut s, "Plate, Jaw"), times(1));
    // With the jaw hidden it is another setup and another program, and that is still said.
    show(&mut s, "Jaw", false);
    let (zero, bodies, text) = zero_and_program(&mut s);
    assert!(near(&zero, [50.0, 40.0, 21.0]) && bodies == json!(["Plate"]), "{zero} {bodies}");
    assert!(text.contains("Z-21.") && !text.contains("Z-41."), "{text}");
    assert_eq!(said(&mut s, "Plate"), times(1));
    // There is nothing to say of a setup that lists its bodies, nor in a design of one body.
    run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "model_bodies": ["Plate"]}));
    assert_eq!(said(&mut s, "Plate"), times(0));
    let mut s = plate();
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 2, "face": {"rpm": 5000, "feed": 500}}));
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    assert!(!posted["notes"].to_string().contains("every body"), "{posted}");
}

#[test]
fn a_renamed_body_stays_in_its_setups_through_undo_and_redo() {
    let mut s = plate_and_jaw();
    run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "model_bodies": ["Plate"], "fixture_bodies": ["Jaw"]}));
    run(&mut s, "cam.setup.create", json!({"model_bodies": ["Jaw", "Plate"]}));
    let lists = |s: &mut Session| {
        let setups = run(s, "cam.data", json!({}))["data"]["setups"].clone();
        json!([setups[0]["model_bodies"], setups[0]["fixture_bodies"], setups[1]["model_bodies"]])
    };
    let names = |s: &Session| s.model.state().bodies.iter().map(|b| b.name.clone()).collect::<Vec<_>>();
    let (zero, _, program) = zero_and_program(&mut s);
    let before = lists(&mut s);
    assert_eq!(before, json!([["Plate"], ["Jaw"], ["Jaw", "Plate"]]));

    // One body: each list that has it has its new name, and the setup is where it was.
    run(&mut s, "body.rename", json!({"body": "Plate", "name": "Part"}));
    let after = json!([["Part"], ["Jaw"], ["Jaw", "Part"]]);
    assert_eq!((lists(&mut s), names(&s)), (after.clone(), vec!["Part".to_string(), "Jaw".to_string()]));
    let now = zero_and_program(&mut s);
    assert_eq!((now.0, now.2), (zero.clone(), program.clone()));
    // One undo puts back the body's name and the lists', and one redo does both again.
    run(&mut s, "edit.undo", json!({}));
    assert_eq!((lists(&mut s), names(&s)), (before.clone(), vec!["Plate".to_string(), "Jaw".to_string()]));
    assert_eq!(zero_and_program(&mut s).0, zero);
    run(&mut s, "edit.redo", json!({}));
    assert_eq!((lists(&mut s), names(&s)), (after, vec!["Part".to_string(), "Jaw".to_string()]));
    run(&mut s, "edit.undo", json!({}));

    // A body that is hidden and locked is both under its new name.
    show(&mut s, "Jaw", false);
    s.visibility.locked_bodies.push("Jaw".into());
    run(&mut s, "body.rename", json!({"body": "Jaw", "name": "Vise"}));
    assert_eq!(lists(&mut s), json!([["Plate"], ["Vise"], ["Vise", "Plate"]]));
    assert!(!s.body_visible("Vise") && s.body_visible("Plate"));
    assert_eq!(s.visibility.locked_bodies, vec!["Vise".to_string()]);

    // Several in one step, and back in one.
    run(&mut s, "body.rename", json!({"bodies": ["Plate", "Vise"], "name": "Thing"}));
    assert_eq!(lists(&mut s), json!([["Thing"], ["Thing (2)"], ["Thing (2)", "Thing"]]));
    assert_eq!(names(&s), vec!["Thing".to_string(), "Thing (2)".to_string()]);
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(lists(&mut s), json!([["Plate"], ["Vise"], ["Vise", "Plate"]]));
    assert_eq!(zero_and_program(&mut s).0, zero);
}

#[test]
fn a_body_is_renamed_where_there_is_no_manufacture_data_or_none_that_can_be_read() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 10, "width": 10, "height": 10, "corner": [0, 0, 0], "body_name": "Block"}));
    run(&mut s, "body.rename", json!({"body": "Block", "name": "Part"}));
    assert!(s.doc.plugin_data.is_empty(), "none is made");
    // Data of a later version, say: the body is renamed and the data is left as it is.
    let unread: &[u8] = b"not to be read";
    s.doc_mut().plugin_data.insert("solidcraft-cam/data.json".into(), unread.into());
    let kept = s.doc.plugin_data.clone();
    run(&mut s, "body.rename", json!({"body": "Part", "name": "Block"}));
    assert_eq!((s.model.state().bodies[0].name.as_str(), s.doc.plugin_data == kept), ("Block", true));
}

#[test]
fn commands_that_measure_the_model_bring_it_up_to_date_first() {
    // A setup is placed on the bodies' exact boxes, so measuring it, working out a toolpath and
    // posting read the evaluated model: the engine finishes a stale model (one left behind by a
    // live drag) before they run. So do making and changing a setup, whose origin may be selected
    // on the model (decision 0048). The others read and write only the design's Manufacture data.
    for spec in super::COMMANDS {
        let measures = matches!(
            spec.id,
            "cam.setup.create"
                | "cam.setup.edit"
                | "cam.setup.measure"
                | "cam.setup.holes"
                | "cam.setup.openings"
                | "cam.setup.outline"
                | "cam.setup.pockets"
                | "cam.setup.sheet"
                | "cam.setup.slots"
                | "cam.op.toolpath"
                | "cam.simulate"
                | "cam.post"
        );
        assert_eq!(spec.reads_model, measures, "{}", spec.id);
    }
}

/// The block of `drilling()` (60 x 40 x 20, its top at Z -1 in the WCS under 1 mm of stock, the
/// origin over its middle) with holes cut in it: four of 6 through it, two of 8 that are 10 deep
/// with flat floors, and a counterbore of 12, 4 deep, on the first of the four. And four things
/// that are not holes from above: a quarter round down one corner, a hole of 5 from below that
/// stops half way up, a hole of 4 along X, and a slot's rounded end is left for the offsetter.
fn holed() -> Session {
    let mut s = drilling();
    let mut cut = |diameter: f64, base: [f64; 3], height: f64, axis: &str| {
        run(
            &mut s,
            "solid.cylinder",
            json!({"diameter": diameter, "height": height, "base": base, "axis": axis, "operation": "cut", "targets": ["Block"]}),
        );
    };
    for (x, y) in [(10.0, 10.0), (50.0, 10.0), (50.0, 30.0), (10.0, 30.0)] {
        cut(6.0, [x, y, -5.0], 30.0, "Z");
    }
    for y in [10.0, 30.0] {
        cut(8.0, [30.0, y, 10.0], 15.0, "Z");
    }
    cut(12.0, [10.0, 10.0, 16.0], 10.0, "Z");
    cut(10.0, [60.0, 40.0, -5.0], 30.0, "Z");
    cut(5.0, [45.0, 20.0, -5.0], 15.0, "Z");
    cut(4.0, [-5.0, 20.0, 15.0], 70.0, "X");
    s
}

#[test]
fn a_setups_holes_are_found_on_the_model_and_grouped() {
    let mut s = holed();
    let before = run(&mut s, "cam.data", json!({}));
    let found = run(&mut s, "cam.setup.holes", json!({"id": "setup-1"}));
    // The most holes first; among the single ones the smaller first.
    //  - Three of the four through holes: the fourth is shorter under its counterbore.
    //  - The two flat-floored holes.
    //  - The fourth through hole, from the counterbore's floor (Z -5) down 16.
    //  - The counterbore: 4 deep, and what is under it is a floor (the step down to the hole of 6),
    //    though its axis runs out of the part.
    let expected = json!([
        {"diameter": 6.0, "top": -1.0, "depth": 20.0, "bottom": "through", "holes": [[20.0, -10.0], [-20.0, 10.0], [20.0, 10.0]]},
        {"diameter": 8.0, "top": -1.0, "depth": 10.0, "bottom": "flat", "holes": [[0.0, -10.0], [0.0, 10.0]]},
        {"diameter": 6.0, "top": -5.0, "depth": 16.0, "bottom": "through", "holes": [[-20.0, -10.0]]},
        {"diameter": 12.0, "top": -1.0, "depth": 4.0, "bottom": "flat", "holes": [[-20.0, -10.0]]},
    ]);
    assert_eq!(found["groups"], expected, "{found:#}");
    assert_eq!((found["id"].as_str(), found["holes"].as_u64()), (Some("setup-1"), Some(7)));
    // The form reads the same list, and finding holes changes nothing.
    let groups = crate::cmd::manufacture_holes(&s, "setup-1").unwrap();
    assert_eq!(serde_json::to_value(&groups).unwrap(), expected);
    assert_eq!(run(&mut s, "cam.data", json!({})), before);
    // More stock on top moves the origin up with it: the holes keep their place on the part.
    run(
        &mut s,
        "cam.setup.edit",
        json!({"id": "setup-1", "stock": {"kind": "relative_box", "offsets": {"x_min": 1, "x_max": 1, "y_min": 1, "y_max": 1, "z_min": 0, "z_max": 5}}}),
    );
    let higher = run(&mut s, "cam.setup.holes", json!({"id": "setup-1"}));
    assert_eq!(
        (higher["groups"][0]["top"].as_f64(), higher["groups"][0]["depth"].as_f64(), higher["groups"][0]["holes"].clone()),
        (Some(-5.0), Some(20.0), expected[0]["holes"].clone())
    );
    // The origin at a corner of the stock moves every centre by half the stock: 31 and 21.
    run(
        &mut s,
        "cam.setup.edit",
        json!({"id": "setup-1", "wcs": {"origin": {"kind": "stock_box", "anchor": {"x": "min", "y": "min", "z": "max"}}, "orientation": {"kind": "model"}}}),
    );
    let corner = run(&mut s, "cam.setup.holes", json!({"id": "setup-1"}));
    assert_eq!(corner["groups"][0]["holes"], json!([[51.0, 11.0], [11.0, 31.0], [51.0, 31.0]]));
    // A boss is no hole, a setup with nothing to machine says so, and so does a missing setup.
    let mut boss = Session::default();
    run(&mut boss, "solid.cylinder", json!({"diameter": 20, "height": 10, "body_name": "Boss"}));
    run(&mut boss, "cam.setup.create", json!({}));
    assert_eq!(run(&mut boss, "cam.setup.holes", json!({"id": "setup-1"}))["groups"], json!([]));
    let mut empty = Session::default();
    run(&mut empty, "cam.setup.create", json!({}));
    assert!(refused(&mut empty, "cam.setup.holes", json!({"id": "setup-1"})).contains("has no bodies to machine"));
    assert!(refused(&mut s, "cam.setup.holes", json!({"id": "setup-9"})).contains("no setup 'setup-9'"));
    assert!(crate::cmd::manufacture_holes(&s, "setup-9").unwrap_err().contains("no setup 'setup-9'"));
}

#[test]
fn an_operation_is_edited_in_place_and_keeps_its_kind() {
    let mut s = drilling();
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4}));
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": three_holes()}));
    let passes = |s: &mut Session| run(s, "cam.op.toolpath", json!({"id": "op-1"}))["numbers"]["passes"].as_array().unwrap().len();
    assert_eq!(passes(&mut s), 4);
    // Half the stepover on the facing: eight passes (see the preview's test), under its own name.
    let undo = s.undo.len();
    let edited = run(&mut s, "cam.op.edit", json!({"id": "op-1", "name": "Face fine", "face": {"stepover": 7}}));
    assert_eq!(edited, json!({"id": "op-1", "setup": "setup-1", "operations": 2}));
    assert_eq!((passes(&mut s), s.undo.len()), (8, undo + 1));
    let data = run(&mut s, "cam.data", json!({}))["data"].clone();
    let op = &data["setups"][0]["operations"][0];
    assert_eq!((op["name"].as_str(), op["tool"].as_u64(), op["operation"]["face"]["stepover"].as_f64()), (Some("Face fine"), Some(4), Some(7.0)));
    // Its parameters are replaced whole: what the new ones leave out goes back to its default.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "face": {"pattern": "one_way"}}));
    assert_eq!(passes(&mut s), 4);
    // Switched off, it is left out of the program; switched on again, it is back.
    let lines = |s: &mut Session| run(s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}))["lines"].as_u64().unwrap();
    let both = lines(&mut s);
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "suppressed": true}));
    assert!(lines(&mut s) < both);
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "suppressed": false}));
    assert_eq!(lines(&mut s), both);
    // The drill operation: deeper holes with another cycle.
    run(&mut s, "cam.op.edit", json!({"id": "op-2", "drill": {"holes": [[0, 0]], "depth": 12, "cycle": {"type": "drill", "dwell": 0}}}));
    assert_eq!(run(&mut s, "cam.op.toolpath", json!({"id": "op-2"}))["numbers"]["bottom"], json!(-13.0));
    // Refused, and nothing changed: another kind's parameters, a tool that can't do the work, a
    // tool or an operation the design lacks, junk.
    let before = run(&mut s, "cam.data", json!({}));
    let undo = s.undo.len();
    for (params, expect) in [
        (json!({"id": "op-1", "drill": three_holes()}), "operation op-1 is a facing: it takes `face`, not `drill`"),
        (json!({"id": "op-2", "face": {}}), "operation op-2 is a drill operation: it takes `drill`, not `face`"),
        (json!({"id": "op-2", "toolpath": bracket()}), "it takes `drill`, not `toolpath`"),
        (json!({"id": "op-1", "tool": 9}), "tool 9"),
        (json!({"id": "op-1", "face": {"stepover": -1}}), "stepover"),
        (json!({"id": "op-9", "name": "x"}), "no operation 'op-9'"),
        (json!({"id": "op-1", "depth": 5}), "parameters:"),
    ] {
        let said = refused(&mut s, "cam.op.edit", params.clone());
        assert!(said.contains(expect), "{params}: {said:?} does not say {expect:?}");
    }
    assert_eq!((run(&mut s, "cam.data", json!({})), s.undo.len()), (before, undo));
    // A hand-made toolpath is replaced the same way: here it retracts 3 mm higher. One that no
    // longer holds together (an arc whose start is off its circle) is refused.
    let mut hand = shop();
    let mut path = bracket();
    path["moves"][5]["to"] = p(0.0, 10.0, 8.0);
    run(&mut hand, "cam.op.edit", json!({"id": "op-1", "toolpath": path}));
    assert_eq!(run(&mut hand, "cam.op.toolpath", json!({"id": "op-1"}))["toolpath"]["moves"][5]["to"], p(0.0, 10.0, 8.0));
    let mut broken = bracket();
    broken["moves"][3]["to"] = p(12.0, 0.0, -1.0);
    assert!(refused(&mut hand, "cam.op.edit", json!({"id": "op-1", "toolpath": broken})).contains("operation op-1"));
}

#[test]
fn a_form_previews_a_changed_setup_before_it_is_changed() {
    let mut s = drilling();
    let before = run(&mut s, "cam.data", json!({}));
    let preview = |s: &Session, command: &str, params: Value| crate::cmd::manufacture_setup_preview(s, command, &params);
    // As it is: the vise setup on the 60 x 40 x 20 block.
    let same = preview(&s, "cam.setup.edit", json!({"id": "setup-1"})).unwrap();
    assert_eq!((same.origin.x, same.origin.y, same.origin.z), (30.0, 20.0, 21.0));
    // 5 mm on top instead of 1: the origin, at the stock's top, rises 4.
    let taller = preview(
        &s,
        "cam.setup.edit",
        json!({"id": "setup-1", "stock": {"kind": "relative_box", "offsets": {"x_min": 1, "x_max": 1, "y_min": 1, "y_max": 1, "z_min": 0, "z_max": 5}}}),
    )
    .unwrap();
    assert_eq!((taller.origin.z, taller.stock.min.z, taller.stock.max.z), (25.0, -25.0, 0.0));
    // What the command would refuse, and what can't be placed, in plain words.
    assert!(preview(&s, "cam.setup.edit", json!({"id": "setup-9"})).unwrap_err().contains("no setup 'setup-9'"));
    assert!(preview(&s, "cam.setup.edit", json!({"id": "setup-1", "work_offset": 9})).unwrap_err().contains("work offset"));
    assert!(preview(&s, "cam.setup.edit", json!({"id": "setup-1", "model_bodies": ["Gone"]})).unwrap_err().contains("'Gone' is not in the design"));
    assert!(preview(&s, "cam.setup.delete", json!({"id": "setup-1"})).unwrap_err().contains("not a command that makes or changes a setup"));
    assert_eq!(run(&mut s, "cam.data", json!({})), before);
}

#[test]
fn every_change_is_one_undo_step() {
    let mut s = Session::default();
    run(&mut s, "cam.setup.create", json!({"name": "Op 1"}));
    run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "work_offset": 2}));
    assert_eq!(run(&mut s, "cam.data", json!({}))["data"]["setups"][0]["work_offset"], 2);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(run(&mut s, "cam.data", json!({}))["data"]["setups"][0]["work_offset"], 1);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(run(&mut s, "cam.data", json!({}))["setups"], 0);
    s.execute("edit.redo", &json!({})).unwrap();
    assert_eq!(run(&mut s, "cam.data", json!({}))["data"]["setups"][0]["name"], "Op 1");
}

#[test]
fn refusals_name_the_problem_and_change_nothing() {
    let mut s = shop();
    let before = run(&mut s, "cam.data", json!({}));
    let undo = s.undo.len();
    let cases = [
        ("cam.tool.create", json!({"tool": {"number": 2}}), "tool:"),
        ("cam.tool.delete", json!({"number": 1}), "uses tool 1"),
        ("cam.tool.delete", json!({"number": 9}), "no tool 9"),
        ("cam.tool.edit", json!({"number": 9, "tool": tool(5)}), "no tool 9"),
        ("cam.op.manual", json!({"setup": "setup-1", "tool": 9, "toolpath": bracket()}), "no tool 9"),
        ("cam.op.manual", json!({"setup": "nope", "tool": 1, "toolpath": bracket()}), "no setup 'nope'"),
        (
            "cam.op.manual",
            json!({"setup": "setup-1", "tool": 1, "toolpath": {"start": p(0.0, 0.0, 0.0), "moves": [{"kind": "linear", "to": p(1.0, 0.0, 0.0), "feed": -5.0}]}}),
            "feed",
        ),
        ("cam.op.delete", json!({"id": "op-9"}), "no operation 'op-9'"),
        ("cam.setup.create", json!({"work_offset": 7}), "work offset"),
        ("cam.setup.create", json!({"stock": {"kind": "from_setup", "setup": "setup-9"}}), "not an earlier setup"),
        ("cam.setup.create", json!({"stock": {"kind": "teleport"}}), "stock:"),
        ("cam.setup.edit", json!({"id": "setup-1", "safe_heights": {"clearance": 1.0, "retract": 5.0}}), "clearance at or above retract"),
        ("cam.setup.edit", json!({"id": "setup-9", "name": "x"}), "no setup 'setup-9'"),
        ("cam.setup.delete", json!({"id": "setup-9"}), "no setup 'setup-9'"),
        ("cam.post", json!({"setup": "setup-1", "post": "nope"}), "no post 'nope'"),
        ("cam.post", json!({"setup": "setup-1", "post": "rs274", "units": "furlongs"}), "mm or inch"),
        ("cam.post", json!({"setup": "setup-1", "post": "fanuc_mill", "program_number": 123456}), "digits"),
        ("cam.data", json!({"extra": 1}), "parameters"),
    ];
    for (id, params, expect) in cases {
        let e = refused(&mut s, id, params.clone());
        assert!(e.contains(expect), "{id} {params}: {e:?} does not mention {expect:?}");
    }
    assert_eq!(run(&mut s, "cam.data", json!({})), before);
    assert_eq!(s.undo.len(), undo, "a refused command leaves no undo step");
}

#[test]
fn a_later_setup_holds_on_to_the_one_its_stock_comes_from() {
    let mut s = shop();
    run(&mut s, "cam.setup.create", json!({"name": "Op 2 (flipped)", "stock": {"kind": "from_setup", "setup": "setup-1"}}));
    assert!(refused(&mut s, "cam.setup.delete", json!({"id": "setup-1"})).contains("takes its stock from 'setup-1'"));
    run(&mut s, "cam.setup.delete", json!({"id": "setup-2"}));
    run(&mut s, "cam.setup.delete", json!({"id": "setup-1"}));
    assert_eq!(run(&mut s, "cam.data", json!({}))["setups"], 0);
    assert!(refused(&mut s, "cam.post", json!({"setup": "setup-1", "post": "rs274"})).contains("no setup 'setup-1'"));
}

#[test]
fn operations_post_in_order_and_must_continue_where_the_last_ended() {
    let mut s = shop();
    run(&mut s, "cam.setup.create", json!({}));
    assert!(refused(&mut s, "cam.post", json!({"setup": "setup-2", "post": "rs274"})).contains("no operations to post"));
    // A second operation that starts where the first ended is posted after it.
    let more = json!({"start": p(0.0, 10.0, 5.0), "moves": [{"kind": "spindle", "rpm": 1200.0, "direction": "clockwise"}, {"kind": "rapid", "to": p(0.0, 0.0, 5.0)}, {"kind": "spindle_stop"}]});
    assert_eq!(run(&mut s, "cam.op.manual", json!({"setup": "setup-1", "tool": 1, "toolpath": more}))["id"], "op-2");
    assert_eq!(run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "rs274"}))["moves"], 10);
    // One that starts somewhere else would jump without a move: refused, naming the gap.
    let away = json!({"start": p(50.0, 50.0, 50.0), "moves": [{"kind": "rapid", "to": p(0.0, 0.0, 50.0)}]});
    run(&mut s, "cam.op.manual", json!({"setup": "setup-1", "tool": 1, "toolpath": away}));
    let e = refused(&mut s, "cam.post", json!({"setup": "setup-1", "post": "rs274"}));
    assert!(e.contains("op-3 starts") && e.contains("mm away"), "{e}");
}

#[test]
fn damaged_manufacture_data_is_kept_and_never_overwritten() {
    let mut s = Session::default();
    let damaged: &[u8] = b"{ this is not the data";
    s.doc_mut().plugin_data.insert("solidcraft-cam/data.json".into(), damaged.into());
    assert!(refused(&mut s, "cam.data", json!({})).contains("can't be read"));
    assert!(refused(&mut s, "cam.setup.create", json!({})).contains("kept as it is"));
    assert_eq!(s.doc.plugin_data.get("solidcraft-cam/data.json").map(|b| b.as_ref().to_vec()), Some(damaged.to_vec()));
}

/// The block of `drilling()` with the 20 mm end mill (tool 4) in the design.
fn milling() -> Session {
    let mut s = drilling();
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    s
}

fn about(v: &Value, want: f64) -> bool {
    v.as_f64().is_some_and(|got| (got - want).abs() <= 1e-9 * want.abs().max(1.0))
}

#[test]
fn a_contour_goes_round_the_outline_read_from_the_model() {
    use std::f64::consts::PI;
    let mut s = milling();
    // The block's outline at its bottom (Z -21 in the WCS, under 1 mm of stock): 60 x 40 about
    // the origin, four lines.
    let found = run(&mut s, "cam.setup.outline", json!({"id": "setup-1"}));
    assert_eq!(
        (found["id"].as_str(), found["z"].as_f64(), found["loops"].as_array().map(Vec::len)),
        (Some("setup-1"), Some(-21.0), Some(1)),
        "{found:#}"
    );
    let l = &found["loops"][0];
    assert!(about(&l["length"], 200.0) && about(&l["area"], 2400.0), "{l:#}");
    assert_eq!((l["min"].clone(), l["max"].clone()), (json!([-30.0, -20.0]), json!([30.0, 20.0])));
    let segments = l["segments"].as_array().unwrap();
    assert_eq!(segments.len(), 4);
    assert!(segments.iter().all(|seg| seg["type"] == "line"), "{segments:?}");
    // The contour: three levels of 7 (21 mm in steps of at most half the 20 mm tool), the centre
    // 10 out, in from the front at Y -33 and on to the wall by an arc of 2 (see the strategy's
    // own test for every move).
    assert_eq!(run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 4}))["id"], "op-1");
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let n = &t["numbers"];
    assert_eq!(n["levels"], json!([-7.0, -14.0, -21.0]));
    assert_eq!((n["stepdown"].as_f64(), n["offset"].as_f64(), n["entries"].clone()), (Some(10.0), Some(10.0), json!([[2.0, -33.0]])));
    assert_eq!((n["leads"].clone(), n["tabs"].clone(), n["tab_top"].clone()), (json!([2.0]), json!([]), Value::Null));
    let rpm = 200_000.0 / (20.0 * PI);
    assert!(about(&n["rpm"], rpm) && about(&n["feed"], 0.2 * rpm) && about(&n["plunge_feed"], 0.1 * rpm), "{n}");
    assert!(about(&n["round"], 200.0 + 20.0 * PI), "{n}");
    assert!(about(&t["feed_length"], 57.0 + 3.0 * (201.0 + 22.0 * PI)) && about(&t["rapid_length"], 97.0 + 2.0 * 17.0_f64.sqrt()), "{t}");
    assert_eq!((t["min"].clone(), t["max"].clone()), (json!([-40.0, -33.0, -21.0]), json!([40.0, 30.0, 25.0])));
    // It posts with its arcs, and the program read back is the toolpath.
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    let text = posted["text"].as_str().unwrap();
    // Four clockwise corner arcs at the first level; the lower levels repeat them. The arcs on
    // to the wall and off it turn the other way: two a level.
    assert!(text.lines().filter(|line| line.contains("G2")).count() >= 4, "{text}");
    assert_eq!(text.lines().filter(|line| line.split_whitespace().any(|word| word == "G3")).count(), 6, "{text}");
    // A raised bottom cuts the block half way up: the same outline, read from a section.
    let half = run(&mut s, "cam.setup.outline", json!({"id": "setup-1", "z": -11}));
    assert_eq!(half["z"].as_f64(), Some(-11.0));
    assert!(about(&half["loops"][0]["length"], 200.0) && about(&half["loops"][0]["area"], 2400.0), "{half:#}");
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"bottom": -11, "leave": 0.5}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert_eq!((t["numbers"]["levels"].clone(), t["numbers"]["offset"].as_f64()), (json!([-5.5, -11.0]), Some(10.5)));
    // A height below the part reads its lowest outline: a cut through into a spoil board.
    assert_eq!(run(&mut s, "cam.setup.outline", json!({"id": "setup-1", "z": -50}))["z"].as_f64(), Some(-21.0));
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"bottom": -22, "stepdown": 11}}));
    assert_eq!(run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}))["numbers"]["levels"], json!([-11.0, -22.0]));
    // The outline follows the model: a quarter round of radius 5 cut down one corner is in it
    // the next time it is read (an outline is kept only for the geometry it was read from).
    run(&mut s, "solid.cylinder", json!({"diameter": 10, "height": 30, "base": [60, 40, -5], "axis": "Z", "operation": "cut", "targets": ["Block"]}));
    let cut = run(&mut s, "cam.setup.outline", json!({"id": "setup-1"}));
    assert!(about(&cut["loops"][0]["length"], 190.0 + 2.5 * PI) && about(&cut["loops"][0]["area"], 2400.0 - 6.25 * PI), "{cut:#}");
    assert_eq!(run(&mut s, "cam.setup.outline", json!({"id": "setup-1"})), cut, "read again, it is the same");
    // Above the part there is no outline; neither is there for a setup that isn't.
    assert!(refused(&mut s, "cam.setup.outline", json!({"id": "setup-1", "z": 5})).contains("has no outline at Z 5 mm"));
    assert!(refused(&mut s, "cam.setup.outline", json!({"id": "setup-1", "z": 1e300})).contains("finite"));
    assert!(refused(&mut s, "cam.setup.outline", json!({"id": "setup-9"})).contains("no setup 'setup-9'"));
    // Another kind's parameters are refused, and so is a tool that can't cut a wall.
    assert!(refused(&mut s, "cam.op.edit", json!({"id": "op-1", "face": {}})).contains("is a contour: it takes `contour`, not `face`"));
    assert!(refused(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 4, "contour": {"tabs": 4}})).contains("contour"));
}

#[test]
fn an_outline_keeps_the_models_arcs_and_leaves_its_holes_alone() {
    use std::f64::consts::{FRAC_PI_2, PI};
    // The holed block: holes through it and into it, and a quarter round of radius 5 down the
    // corner at (30, 20). Its outline is the four sides, 5 short at that corner, and the quarter
    // arc; the holes are openings, not outline.
    let mut s = holed();
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    let found = run(&mut s, "cam.setup.outline", json!({"id": "setup-1"}));
    assert_eq!(found["loops"].as_array().map(Vec::len), Some(1), "{found:#}");
    let l = &found["loops"][0];
    assert!(about(&l["length"], 190.0 + 2.5 * PI) && about(&l["area"], 2400.0 - 6.25 * PI), "{l:#}");
    let arcs: Vec<&Value> = l["segments"].as_array().unwrap().iter().filter(|seg| seg["type"] == "arc").collect();
    assert_eq!(arcs.len(), 1, "{l:#}");
    assert!(about(&arcs[0]["radius"], 5.0) && about(&arcs[0]["center"][0], 30.0) && about(&arcs[0]["center"][1], 20.0), "{:#}", arcs[0]);
    // The 20 mm tool is too big for that corner: its centre rolls 10 from each end of the arc,
    // (25, 20) and (30, 15), and the two turns meet on the diagonal, sqrt(100 - 12.5) from the
    // middle between them. Each turns from its side to there: a quarter less the angle of
    // (h + 2.5, h - 2.5), h being that distance along each axis.
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 4}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let h = (87.5_f64 / 2.0).sqrt();
    let turn = FRAC_PI_2 - (h - 2.5).atan2(h + 2.5);
    assert!(about(&t["numbers"]["round"], 60.0 + 40.0 + 55.0 + 35.0 + 15.0 * PI + 2.0 * 10.0 * turn), "{}", t["numbers"]);
}

#[test]
fn a_contour_is_refused_where_the_part_is_wider_above() {
    // A 20 x 20 foot, 10 high, under a 40 x 40 cap, 10 high: at the foot's outline the tool
    // would cut the cap away.
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 20, "width": 20, "height": 10, "corner": [10, 10, 0], "body_name": "Part"}));
    run(&mut s, "solid.box", json!({"length": 40, "width": 40, "height": 10, "corner": [0, 0, 10], "operation": "join", "targets": ["Part"]}));
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
    let said = refused(&mut s, "cam.setup.outline", json!({"id": "setup-1"}));
    assert!(said.contains("'Part' is wider above the contour's bottom than at it") && said.contains("raise the bottom"), "{said}");
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 4}));
    let said = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(said.contains("operation op-1 (Contour 1)") && said.contains("wider above"), "{said}");
    // The form's preview says the same, in its own words.
    let previewed = crate::cmd::manufacture_preview(&s, "cam.op.contour", &json!({"setup": "setup-1", "tool": 4})).err().unwrap();
    assert!(previewed.contains("wider above") && !previewed.contains("cam.preview") && !previewed.contains("operation"), "{previewed}");
    // From the cap's bottom (Z -11 in the WCS) up, the outline is the cap's: 40 x 40.
    let cap = run(&mut s, "cam.setup.outline", json!({"id": "setup-1", "z": -11}));
    assert!(about(&cap["loops"][0]["length"], 160.0) && about(&cap["loops"][0]["area"], 1600.0), "{cap:#}");
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"bottom": -11}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(about(&t["numbers"]["round"], 160.0 + 20.0 * std::f64::consts::PI), "{}", t["numbers"]);
    let ok = crate::cmd::manufacture_preview(&s, "cam.op.contour", &json!({"setup": "setup-1", "tool": 4, "contour": {"bottom": -11}})).unwrap();
    assert!(ok.pieces.len() > 20 && ok.rpm > 0.0 && ok.feed > 0.0 && ok.cut_minutes > 0.0);
    // The other way up (a cap under a foot) the part is widest at its bottom: fine as it is.
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 40, "height": 10, "corner": [0, 0, 0], "body_name": "Part"}));
    run(&mut s, "solid.box", json!({"length": 20, "width": 20, "height": 10, "corner": [10, 10, 10], "operation": "join", "targets": ["Part"]}));
    run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
    let found = run(&mut s, "cam.setup.outline", json!({"id": "setup-1"}));
    assert!(about(&found["loops"][0]["length"], 160.0), "{found:#}");
}

#[test]
fn rounded_corners_are_arcs_in_the_outline_and_a_chamfer_underneath_is_an_overhang() {
    use std::f64::consts::PI;
    // The block with its four upright edges rounded to a radius of 5: sides of 50 and 30 and four
    // quarter arcs. The 20 mm tool's centre runs 10 out: the same sides, the arcs at 15.
    let mut s = milling();
    run(&mut s, "solid.fillet", json!({"edges": [[0, 0, 10], [60, 0, 10], [60, 40, 10], [0, 40, 10]], "radius": 5, "body": "Block"}));
    let found = run(&mut s, "cam.setup.outline", json!({"id": "setup-1"}));
    assert_eq!(found["loops"].as_array().map(Vec::len), Some(1), "{found:#}");
    let l = &found["loops"][0];
    assert!(about(&l["length"], 160.0 + 10.0 * PI) && about(&l["area"], 2400.0 - (4.0 - PI) * 25.0), "{l:#}");
    let arcs: Vec<&Value> = l["segments"].as_array().unwrap().iter().filter(|seg| seg["type"] == "arc").collect();
    assert!(arcs.len() == 4 && arcs.iter().all(|arc| about(&arc["radius"], 5.0)), "{l:#}");
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 4}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(about(&t["numbers"]["round"], 160.0 + 30.0 * PI), "{}", t["numbers"]);
    // The top edges rounded too: the part is narrower at its top, which is no overhang.
    run(&mut s, "solid.chamfer", json!({"edges": [[30, 0, 20], [30, 40, 20]], "distance": 2, "body": "Block"}));
    assert!(about(&run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}))["numbers"]["round"], 160.0 + 30.0 * PI));
    // A 2 mm chamfer along one bottom edge: at the bottom the part is 2 mm narrower than just
    // above it, so its outline there is not the part's. From the chamfer's top up it is.
    run(&mut s, "solid.chamfer", json!({"edges": [[30, 0, 0]], "distance": 2, "body": "Block"}));
    let said = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(said.contains("wider above the contour's bottom"), "{said}");
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"bottom": -19}}));
    assert!(about(&run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}))["numbers"]["round"], 160.0 + 30.0 * PI));
}

#[test]
fn round_parts_and_several_bodies_have_their_outlines() {
    use std::f64::consts::PI;
    // A disc of diameter 40: its outline is its circle, and the tool's centre runs at 30.
    let mut s = Session::default();
    run(&mut s, "solid.cylinder", json!({"diameter": 40, "height": 10, "body_name": "Disc"}));
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
    let found = run(&mut s, "cam.setup.outline", json!({"id": "setup-1"}));
    let l = &found["loops"][0];
    assert!(about(&l["length"], 40.0 * PI) && about(&l["area"], 400.0 * PI), "{l:#}");
    assert!(l["segments"].as_array().unwrap().iter().all(|seg| seg["type"] == "arc" && about(&seg["radius"], 20.0)), "{l:#}");
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 4}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(about(&t["numbers"]["round"], 60.0 * PI), "{}", t["numbers"]);
    // Round the disc clockwise, in arcs about its middle; on to it and off it by an arc of 2 the
    // other way round, at each of the two levels.
    let moves = t["toolpath"]["moves"].as_array().unwrap();
    let arcs: Vec<&Value> = moves.iter().filter(|m| m["kind"] == "arc").collect();
    let round = |m: &&&Value| m["center"][0].as_f64().is_some_and(|x| x.abs() < 1e-9) && m["center"][1].as_f64().is_some_and(|y| y.abs() < 1e-9);
    assert!(arcs.iter().filter(round).count() >= 4 && arcs.iter().filter(round).all(|m| m["direction"] == "clockwise"), "{moves:?}");
    let leads: Vec<&&Value> = arcs.iter().filter(|m| !round(m)).collect();
    assert!(leads.len() == 4 && leads.iter().all(|m| m["direction"] == "counter_clockwise"), "{moves:?}");
    assert_eq!(t["numbers"]["leads"], json!([2.0]));
    // Two bodies standing apart are two loops, each gone round.
    let mut s = milling();
    run(&mut s, "solid.box", json!({"length": 10, "width": 10, "height": 30, "corner": [100, 0, 0], "operation": "new", "body_name": "Post"}));
    let found = run(&mut s, "cam.setup.outline", json!({"id": "setup-1"}));
    let mut lengths: Vec<f64> = found["loops"].as_array().unwrap().iter().map(|l| l["length"].as_f64().unwrap()).collect();
    lengths.sort_by(f64::total_cmp);
    assert!(lengths.len() == 2 && (lengths[0] - 40.0).abs() < 1e-9 && (lengths[1] - 200.0).abs() < 1e-9, "{lengths:?}");
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 4, "contour": {"bottom": -20}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(about(&t["numbers"]["round"], 240.0 + 40.0 * PI), "{}", t["numbers"]);
    assert_eq!(t["numbers"]["entries"].as_array().map(Vec::len), Some(2));
    // A body hanging in the air above the cut's bottom, beside the others, would be cut into.
    let mut s = milling();
    run(&mut s, "solid.box", json!({"length": 10, "width": 10, "height": 10, "corner": [100, 0, 5], "operation": "new", "body_name": "Shelf"}));
    let said = refused(&mut s, "cam.setup.outline", json!({"id": "setup-1"}));
    assert!(said.contains("'Shelf' is wider above the contour's bottom"), "{said}");
}

#[test]
fn an_outline_with_free_form_edges_is_fitted_with_arcs() {
    use solidcraft_geom::prelude::*;
    use solidcraft_kernel::api::{Loop2, Plane, Region2, Seg2, Vec2, Vec3};
    let q = |x: f64, y: f64| Vec2 { x, y };
    let post =
        |outline: Loop2| solidcraft_kernel::extrude(&Plane::XY, &[Region2 { outer: outline, holes: Vec::new() }], 0.0, 10.0).unwrap().remove(0);
    let at = |z: f64| Plane { origin: Vec3 { x: 0.0, y: 0.0, z }, ..Plane::XY };
    // A post shaped like a D, 10 high: a straight side of 40 and one cubic curve bulging 18.75
    // from it (three quarters of its 25 mm handles).
    let cubic = Seg2::Cubic { p0: q(20.0, 0.0), p1: q(20.0, 25.0), p2: q(-20.0, 25.0), p3: q(-20.0, 0.0) };
    let d = post(Loop2 { segs: vec![Seg2::Line { a: q(-20.0, 0.0), b: q(20.0, 0.0) }, cubic] });
    let found = super::super::cam_outline::outline(&[("Post", &d)], &at(0.0)).unwrap();
    assert_eq!(found.len(), 1);
    let outline = &found[0];
    // Lines and arcs only, closed, counter-clockwise, and never more than 2 microns from the
    // curve: every piece's ends and middle are measured against the curve itself.
    assert!(outline.is_line_arc() && outline.is_closed(1e-9) && outline.is_ccw(), "{outline:?}");
    assert!(outline.segs.len() >= 5, "{} pieces", outline.segs.len());
    let off = |p: Vec2| if p.y <= 1e-9 { p.y.abs() } else { p.dist(cubic.point_at(cubic.closest_param(p))) };
    let worst = outline.segs.iter().flat_map(|seg| [seg.start(), seg.mid(), seg.end()]).map(off).fold(0.0, f64::max);
    assert!(worst <= 0.0021, "{worst} mm from the curve");
    // The area under a cubic with upright handles of 25 over a 40 mm chord is 3/5 of 40 x 25.
    assert!((outline.signed_area() - 600.0).abs() < 0.2, "{}", outline.signed_area());
    // Half way up it is the same outline, read from a section; above the post there is none.
    let cut = super::super::cam_outline::outline(&[("Post", &d)], &at(5.0)).unwrap();
    assert!(cut.len() == 1 && (cut[0].signed_area() - outline.signed_area()).abs() < 0.2, "{cut:?}");
    assert!(super::super::cam_outline::outline(&[("Post", &d)], &at(10.0)).unwrap().is_empty());
    // An elliptical post, 40 by 20 across: four quarter ellipses held exactly (rational
    // quadratics of weight cos 45°). Its outline is arcs within 2 microns of the ellipse,
    // measured to first order (f / |grad f| for f = (x/rx)^2 + (y/ry)^2 - 1).
    let (rx, ry, w) = (20.0, 10.0, std::f64::consts::FRAC_1_SQRT_2);
    let quarter = |a: Vec2, apex: Vec2, b: Vec2| Seg2::Conic { a, apex, b, w };
    let ellipse = post(Loop2 {
        segs: vec![
            quarter(q(rx, 0.0), q(rx, ry), q(0.0, ry)),
            quarter(q(0.0, ry), q(-rx, ry), q(-rx, 0.0)),
            quarter(q(-rx, 0.0), q(-rx, -ry), q(0.0, -ry)),
            quarter(q(0.0, -ry), q(rx, -ry), q(rx, 0.0)),
        ],
    });
    let found = super::super::cam_outline::outline(&[("Oval", &ellipse)], &at(0.0)).unwrap();
    let oval = &found[0];
    assert!(found.len() == 1 && oval.is_line_arc() && oval.is_closed(1e-9) && oval.is_ccw() && oval.segs.len() >= 8, "{oval:?}");
    let off = |p: Vec2| ((p.x / rx).powi(2) + (p.y / ry).powi(2) - 1.0).abs() / (2.0 * p.x / (rx * rx)).hypot(2.0 * p.y / (ry * ry));
    let worst = oval.segs.iter().flat_map(|seg| [seg.start(), seg.mid(), seg.end()]).map(off).fold(0.0, f64::max);
    assert!(worst <= 0.0021, "{worst} mm from the ellipse");
    assert!((oval.signed_area() - std::f64::consts::PI * rx * ry).abs() < 0.2, "{}", oval.signed_area());
    // The offsetter takes the fitted outline: 10 mm out, a smooth convex loop is longer by a
    // full turn of radius 10, and it is still about the ellipse's own 96.88 mm round.
    let length = |l: &Loop2| l.segs.iter().map(|seg| seg.length()).sum::<f64>();
    let grown = solidcraft_cam::offset_region(&Region2 { outer: oval.clone(), holes: Vec::new() }, -10.0).unwrap();
    assert_eq!(grown.len(), 1);
    assert!((length(&grown[0].outer) - (length(oval) + 20.0 * std::f64::consts::PI)).abs() < 1e-3, "{} {}", length(&grown[0].outer), length(oval));
    assert!((length(oval) - 96.884).abs() < 0.01, "{}", length(oval));
}

/// Tool 2: a 10 mm, 3-flute flat end mill with 22 mm of flutes and data for aluminium (150 m/min,
/// 0.05 mm a tooth, plunging and ramping at half): 4774.6 rev/min, 716.2 mm/min.
fn mill10() -> Value {
    json!({
        "number": 2, "name": "10 mm flat end mill", "kind": "flat_end_mill",
        "geometry": {"diameter": 10.0, "corner_radius": 0.0, "flute_length": 22.0, "shoulder_length": 0.0, "overall_length": 72.0,
                     "shank_diameter": 10.0, "tip_angle": 0.0, "tip_diameter": 0.0, "thread_pitch": 0.0},
        "flutes": 3, "holder": {"stick_out": 32.0, "segments": []}, "length_offset": 2, "diameter_offset": 2, "coolant": "flood",
        "cutting_data": [{"material": "aluminium", "surface_speed": 150.0, "chip_load": 0.05, "plunge_factor": 0.5, "ramp_factor": 0.5}],
        "overrides": {"rpm": null, "feed": null}
    })
}

/// A 100 x 80 x 20 plate in the vise setup (1 mm of stock on top and all round, the WCS over its
/// middle at the stock's top) with the 10 mm end mill: in the WCS the plate is X -50 to 50,
/// Y -40 to 40, its top at Z -1.
fn plate() -> Session {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 20, "corner": [0, 0, 0], "body_name": "Plate"}));
    run(&mut s, "cam.tool.create", json!({"tool": mill10()}));
    run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
    s
}

/// A box cut from (or, with `join`, added to) the plate: its corner and size in the plate's own
/// coordinates.
fn boxed(s: &mut Session, corner: [f64; 3], size: [f64; 3], operation: &str) {
    run(
        s,
        "solid.box",
        json!({"length": size[0], "width": size[1], "height": size[2], "corner": corner, "operation": operation, "targets": ["Plate"]}),
    );
}

/// A face clicked for the work offset's Z (decision 0064): each flat face of a block with a round boss
/// on top gives its outward normal, exactly along one of the model's axes; the boss's round side is
/// refused, and so is a click on anything but a face.
#[test]
fn a_flat_face_clicked_gives_the_work_offset_its_z_and_a_round_one_is_refused() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 60, "width": 40, "height": 20, "corner": [0, 0, 0], "body_name": "Block"}));
    run(&mut s, "solid.cylinder", json!({"diameter": 10, "height": 10, "base": [30, 20, 20], "operation": "join", "targets": ["Block"]}));
    let faces = s.world_state().unwrap().bodies[0].body.record().faces.len();
    let (mut normals, mut round) = (std::collections::BTreeSet::new(), 0);
    for index in 0..faces {
        let picked = crate::Sel::Face { body: "Block".into(), index, point: solidcraft_kernel::api::Vec3::default() };
        match crate::cmd::manufacture_face_z(&s, &picked) {
            Ok(z) => {
                assert!(z.iter().filter(|v| v.abs() > 1e-12).count() == 1, "face {index}: {z:?}");
                normals.insert(z.map(|v| v.round() as i32));
            }
            Err(why) => {
                assert!(why.contains("not flat"), "face {index}: {why}");
                round += 1;
            }
        }
    }
    let six: std::collections::BTreeSet<[i32; 3]> = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]].into_iter().collect();
    assert_eq!((normals, round), (six, 1));
    let body = crate::Sel::Body { name: "Block".into() };
    assert!(crate::cmd::manufacture_face_z(&s, &body).unwrap_err().contains("click a flat face"));
}

/// An edge clicked for the work offset's X (decision 0064): each straight edge of a block with a round boss on top gives
/// its direction, exactly along one of the model's axes, X, Y or Z (either way); the boss's round edges are refused, and
/// so is a click on anything but an edge.
#[test]
fn a_straight_edge_clicked_gives_the_work_offset_its_x_and_a_round_one_is_refused() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 60, "width": 40, "height": 20, "corner": [0, 0, 0], "body_name": "Block"}));
    run(&mut s, "solid.cylinder", json!({"diameter": 10, "height": 10, "base": [30, 20, 20], "operation": "join", "targets": ["Block"]}));
    let edges = s.world_state().unwrap().bodies[0].body.record().edges.len();
    let (mut axes, mut straight, mut round) = (std::collections::BTreeSet::new(), 0, 0);
    for index in 0..edges {
        let picked = crate::Sel::Edge { body: "Block".into(), index, point: solidcraft_kernel::api::Vec3::default() };
        match crate::cmd::manufacture_edge_x(&s, &picked) {
            Ok(x) => {
                assert!(x.iter().filter(|v| v.abs() > 1e-12).count() == 1, "edge {index}: {x:?}");
                assert!((x.iter().map(|v| v * v).sum::<f64>() - 1.0).abs() < 1e-12, "edge {index}: {x:?}");
                axes.insert(x.map(|v| v.abs().round() as i32));
                straight += 1;
            }
            Err(why) => {
                assert!(why.contains("not straight"), "edge {index}: {why}");
                round += 1;
            }
        }
    }
    // The box's 12 edges; the boss's top and bottom circles (one or two edges each), and maybe its seam.
    let three: std::collections::BTreeSet<[i32; 3]> = [[1, 0, 0], [0, 1, 0], [0, 0, 1]].into_iter().collect();
    assert_eq!(axes, three);
    assert!(straight >= 12 && round >= 2, "{straight} straight, {round} round");
    let face = crate::Sel::Face { body: "Block".into(), index: 0, point: solidcraft_kernel::api::Vec3::default() };
    assert!(crate::cmd::manufacture_edge_x(&s, &face).unwrap_err().contains("click a straight edge"));
}

/// A part turned over for its second side (decision 0064): a pocket 30 x 20, 6 deep, in the plate's
/// underside (the model's X 10 to 40, Y 10 to 30) is found from above in its setup turned over (Z the
/// model's -Z, X kept, so Y its -Y), cut and posted. Worked out by hand: the origin over the stock's middle
/// is the model's (50, 40); along the turned axes the pocket's middle is X -25, Y +20 (the model's Y 20 is
/// 20 short of 40, along -Y), its walls X -40 to -10, Y 10 to 30, and its floor 6 under the part's top
/// (the plate's bottom, 1 mm under the stock's top): Z -7.
#[test]
fn a_pocket_on_the_underside_is_found_and_cut_from_a_setup_turned_over() {
    let mut s = plate();
    boxed(&mut s, [10.0, 10.0, 0.0], [30.0, 20.0, 6.0], "cut");
    let over = json!({"origin": {"kind": "stock_box", "anchor": {"x": "center", "y": "center", "z": "max"}}, "orientation": {"kind": "explicit", "z": [0, 0, -1], "x": [1, 0, 0]}});
    run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "wcs": over}));
    let found = run(&mut s, "cam.setup.pockets", json!({"id": "setup-1"}));
    assert_eq!(found["pockets"].as_array().map(Vec::len), Some(1), "{found:#}");
    let pocket = &found["pockets"][0];
    assert_eq!(
        (pocket["floor"].as_f64(), pocket["depth"].as_f64(), pocket["size"].clone()),
        (Some(-7.0), Some(6.0), json!([30.0, 20.0])),
        "{pocket:#}"
    );
    let at = pocket["at"].clone();
    let (x, y) = (at[0].as_f64().unwrap(), at[1].as_f64().unwrap());
    assert!((-40.0..=-10.0).contains(&x) && (10.0..=30.0).contains(&y), "{at}");
    // The 10 mm tool's centre keeps 5 from the walls: X -35 to -15, Y 15 to 25 (Y -25 to -15 had the turn been missed).
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [at]}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let (min, max) = (|k: usize| t["min"][k].as_f64().unwrap(), |k: usize| t["max"][k].as_f64().unwrap());
    assert!(min(0) >= -35.0 - 1e-9 && max(0) <= -15.0 + 1e-9 && min(1) >= 15.0 - 1e-9 && max(1) <= 25.0 + 1e-9, "{t}");
    assert_eq!((min(2), max(2)), (-7.0, 25.0), "{t}");
    // The program says so, read back: down to Z -7 in the setup's own coordinates.
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "units": "mm"}));
    let text = posted["text"].as_str().unwrap();
    assert!(text.contains("Z-7.") && text.contains("G54"), "{text}");
    // The simulation, in the same coordinates, finds the pocket's floor cut to size and nothing cut into the part.
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.5}));
    assert_eq!(sim["gouge_count"].as_u64(), Some(0), "{sim}");
}

#[test]
fn a_pocket_is_found_on_the_model_and_cleared_in_rings() {
    // A pocket 60 x 40, 6 deep, in the middle of the plate's top: its floor at Z -7 in the WCS.
    let mut s = plate();
    boxed(&mut s, [20.0, 20.0, 14.0], [60.0, 40.0, 6.0], "cut");
    let found = run(&mut s, "cam.setup.pockets", json!({"id": "setup-1"}));
    assert_eq!(found["pockets"].as_array().map(Vec::len), Some(1), "{found:#}");
    let pocket = &found["pockets"][0];
    assert_eq!(
        (pocket["floor"].as_f64(), pocket["depth"].as_f64(), pocket["size"].clone(), pocket["islands"].as_u64()),
        (Some(-7.0), Some(6.0), json!([60.0, 40.0]), Some(0))
    );
    assert!(about(&pocket["area"], 2400.0) && about(&pocket["widest"], 40.0), "{pocket:#}");
    // Nothing narrows it: a tool passes everywhere for as long as it fits.
    assert!((39.5..=40.0).contains(&pocket["passes"].as_f64().unwrap()), "{pocket:#}");
    let at = pocket["at"].clone();
    assert!(at[0].as_f64().unwrap().abs() < 30.0 && at[1].as_f64().unwrap().abs() < 20.0, "{at}");
    // The form reads the same list, and finding pockets changes nothing.
    assert_eq!(serde_json::to_value(crate::cmd::manufacture_pockets(&s, "setup-1").unwrap()).unwrap(), found["pockets"]);
    // The 10 mm tool's centre keeps 5 from the walls: rings of 26 x 6, 34 x 14, 42 x 22 and
    // 50 x 30, in two levels of 3.5 (see the strategy's own test for every length).
    assert_eq!(run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [at]}}))["id"], "op-1");
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let n = &t["numbers"];
    assert_eq!(
        (n["levels"].clone(), n["rings"].clone(), n["stepover"].as_f64(), n["offset"].as_f64()),
        (json!([[-3.5, -7.0]]), json!([4]), Some(4.0), Some(5.0))
    );
    let level = 128.0_f64.hypot(3.5) + 64.0 + 3.0 * 4.0 + 96.0 + 128.0 + 160.0;
    assert!(about(&t["feed_length"], 2.0 * level + 13.5), "{t}");
    assert_eq!((t["min"][2].as_f64(), t["max"][2].as_f64()), (Some(-7.0), Some(25.0)));
    assert!(t["min"][0].as_f64().unwrap() >= -25.0 - 1e-9 && t["max"][0].as_f64().unwrap() <= 25.0 + 1e-9, "{t}");
    // It posts, ramps and all, and the program read back is the toolpath.
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    assert!(posted["text"].as_str().unwrap().contains("T2 M6"), "{posted}");
    // The pocket follows the model: 4 mm deeper, and the same operation goes down to Z -11.
    boxed(&mut s, [20.0, 20.0, 10.0], [60.0, 40.0, 6.0], "cut");
    let deeper = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let levels: Vec<f64> = deeper["numbers"]["levels"][0].as_array().unwrap().iter().map(|z| z.as_f64().unwrap()).collect();
    assert!(levels.len() == 3 && levels.iter().zip([-11.0 / 3.0, -22.0 / 3.0, -11.0]).all(|(z, want)| (z - want).abs() < 1e-9), "{levels:?}");
    // Changed in place; another kind's parameters are refused, and so is a tool that can't.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "pocket": {"pockets": [[0, 0]], "stepover": 5, "leave": 0.5}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert_eq!((t["numbers"]["stepover"].as_f64(), t["numbers"]["offset"].as_f64()), (Some(5.0), Some(5.5)));
    assert!(refused(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {}})).contains("is a pocket operation: it takes `pocket`, not `contour`"));
    assert!(refused(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2})).contains("pocket"));
    // A stepover of more than half the tool is refused when the operation is made, with the reason.
    let wide = refused(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [[0, 0]], "stepover": 6}}));
    assert!(wide.contains("half of tool 2's diameter"), "{wide}");
    assert!(refused(&mut s, "cam.setup.pockets", json!({"id": "setup-9"})).contains("no setup 'setup-9'"));
}

#[test]
fn islands_holes_and_steps_are_told_apart() {
    // A pocket 80 x 60, 6 deep, with a 20 x 20 island left standing in its middle and a hole of
    // 8 through its floor beside the island.
    let mut s = plate();
    boxed(&mut s, [10.0, 10.0, 14.0], [80.0, 60.0, 6.0], "cut");
    boxed(&mut s, [40.0, 30.0, 14.0], [20.0, 20.0, 6.0], "join");
    run(&mut s, "solid.cylinder", json!({"diameter": 8, "height": 30, "base": [25, 40, -5], "axis": "Z", "operation": "cut", "targets": ["Plate"]}));
    let found = run(&mut s, "cam.setup.pockets", json!({"id": "setup-1"}));
    assert_eq!(found["pockets"].as_array().map(Vec::len), Some(1), "{found:#}");
    let pocket = &found["pockets"][0];
    // The island is one; the hole is air, not an island, and the tool passes over it.
    assert_eq!((pocket["floor"].as_f64(), pocket["size"].clone(), pocket["islands"].as_u64()), (Some(-7.0), json!([80.0, 60.0]), Some(1)));
    assert!(about(&pocket["area"], 4800.0 - 400.0), "{pocket:#}");
    // The widest circle that fits is not the 30 between the island's side and an end wall but a
    // little more, in a corner, touching two walls and the island's corner: its radius r has
    // (30 - r)^2 + (20 - r)^2 = r^2, so r = 50 - sqrt(1200) and it is 30.72 across. The number
    // given is from a search and never more than what fits.
    let widest = pocket["widest"].as_f64().unwrap();
    assert!((30.6..=2.0 * (50.0 - 1200.0_f64.sqrt()) + 1e-9).contains(&widest), "{pocket:#}");
    // A tool passes everywhere while it is narrower than the 20 mm between the island and the
    // long walls; a wider one that fits clears the two ends only.
    assert!((19.5..=20.0).contains(&pocket["passes"].as_f64().unwrap()), "{pocket:#}");
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [pocket["at"]]}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert_eq!(t["numbers"]["rings"], json!([6]), "{}", t["numbers"]);
    // A point on the island's top, on the plate's top or off the part is no pocket's floor.
    let at = |s: &mut Session, x: f64, y: f64| {
        run(s, "cam.op.edit", json!({"id": "op-1", "pocket": {"pockets": [[x, y]]}}));
        refused(s, "cam.op.toolpath", json!({"id": "op-1"}))
    };
    assert!(at(&mut s, 0.0, 0.0).contains("on top of the part"), "the island's top is the part's top");
    assert!(at(&mut s, 45.0, 35.0).contains("on top of the part"));
    assert!(at(&mut s, 80.0, 0.0).contains("nothing of the part under"));
    // Over the hole there is no floor: the ray goes through.
    assert!(at(&mut s, -25.0, 0.0).contains("nothing of the part under"));
    // A step cut into the plate's edge has no wall all round: it is offered as a pocket open at
    // a side (decision 0035; what is made of one is tested on its own below). A point on the
    // plate's top is on no pocket's floor, and that is said: with the operation's name when
    // its toolpath is asked for, without it when a form only asks what it would cut.
    let mut s = plate();
    boxed(&mut s, [70.0, 20.0, 14.0], [30.0, 40.0, 6.0], "cut");
    let found = run(&mut s, "cam.setup.pockets", json!({"id": "setup-1"}))["pockets"].clone();
    assert_eq!((found.as_array().map(Vec::len), found[0]["open"].clone(), found[0]["floor"].clone()), (Some(1), json!(true), json!(-7.0)), "{found}");
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [[0, 0]]}}));
    let said = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(said.contains("operation op-1 (Pocket 1)") && said.contains("on top of the part"), "{said}");
    let previewed =
        crate::cmd::manufacture_preview(&s, "cam.op.pocket", &json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [[0, 0]]}})).err().unwrap();
    assert!(previewed.contains("on top of the part") && !previewed.contains("operation"), "{previewed}");
}

#[test]
fn a_pocket_the_tool_cannot_cut_straight_down_is_refused() {
    // A pocket 40 x 40 at the top that widens to 60 x 60 lower down (a T-slot's shape): the floor
    // is seen through the opening, but the opening's rim hangs over it.
    let mut s = plate();
    boxed(&mut s, [30.0, 20.0, 17.0], [40.0, 40.0, 3.0], "cut");
    boxed(&mut s, [20.0, 10.0, 11.0], [60.0, 60.0, 6.0], "cut");
    assert_eq!(run(&mut s, "cam.setup.pockets", json!({"id": "setup-1"}))["pockets"], json!([]));
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [[0, 0]]}}));
    let said = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(said.contains("in the way above the floor") && said.contains("'Plate'"), "{said}");
    // A pocket inside a pocket: both are found, the larger first. The upper one's region runs
    // over the lower one (air), so it has no island.
    let mut s = plate();
    boxed(&mut s, [20.0, 20.0, 16.0], [60.0, 40.0, 4.0], "cut");
    boxed(&mut s, [30.0, 30.0, 10.0], [20.0, 20.0, 6.0], "cut");
    let found = run(&mut s, "cam.setup.pockets", json!({"id": "setup-1"}));
    let floors: Vec<(f64, Value, u64)> = found["pockets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["floor"].as_f64().unwrap(), p["size"].clone(), p["islands"].as_u64().unwrap()))
        .collect();
    assert_eq!(floors, vec![(-5.0, json!([60.0, 40.0]), 0), (-11.0, json!([20.0, 20.0]), 0)], "the larger first: {found:#}");
    // A round blind hole is a round pocket; the hole through the plate is not one.
    let mut s = plate();
    run(&mut s, "solid.cylinder", json!({"diameter": 30, "height": 10, "base": [30, 40, 12], "axis": "Z", "operation": "cut", "targets": ["Plate"]}));
    run(&mut s, "solid.cylinder", json!({"diameter": 12, "height": 30, "base": [75, 40, -5], "axis": "Z", "operation": "cut", "targets": ["Plate"]}));
    let found = run(&mut s, "cam.setup.pockets", json!({"id": "setup-1"}));
    assert_eq!(found["pockets"].as_array().map(Vec::len), Some(1), "{found:#}");
    let round = &found["pockets"][0];
    assert_eq!((round["floor"].as_f64(), round["size"].clone()), (Some(-9.0), json!([30.0, 30.0])));
    assert!((round["widest"].as_f64().unwrap() - 30.0).abs() <= 0.02 && about(&round["area"], 225.0 * std::f64::consts::PI), "{round:#}");
    // Cleared in circles of 10, 6 and 2 (the centre's own 10, then 4 apart), down a helix.
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [round["at"]]}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert_eq!(t["numbers"]["rings"], json!([3]), "{}", t["numbers"]);
    let moves = t["toolpath"]["moves"].as_array().unwrap();
    assert!(
        moves.iter().filter(|m| m["kind"] == "arc").count() >= 12
            && moves.iter().all(|m| m["kind"] != "arc" || m["direction"] == "counter_clockwise")
    );
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    assert!(
        posted["text"].as_str().unwrap().lines().any(|line| line.starts_with("G3") && line.contains('Z')),
        "a helix is posted as arcs that go down: {}",
        posted["text"]
    );
}

#[test]
fn a_setup_is_simulated_on_its_stock_and_checked_against_the_part() {
    use std::f64::consts::PI;
    // The plate with a pocket 60 x 40, 6 deep: faced with the 20 mm tool, pocketed and
    // contoured with the 10 mm one. In stock 1 mm bigger all round and on top.
    let mut s = plate();
    boxed(&mut s, [20.0, 20.0, 14.0], [60.0, 40.0, 6.0], "cut");
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4}));
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [[0, 0]]}}));
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 2}));
    let before = run(&mut s, "cam.data", json!({}));
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1"}));
    // The stock's longer side (102) in 400 cells of 0.255 mm; its 82 in 322, a hair narrower.
    assert_eq!((sim["cell"].as_f64(), sim["cells"].clone(), sim["tolerance"].as_f64()), (Some(0.255), json!([400, 322]), Some(0.01)));
    assert!(about(&sim["stock_volume"], 102.0 * 82.0 * 21.0), "{sim:#}");
    // Nothing cut into the part, no rapid through material, nothing below the stock.
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64(), sim["below_stock"].as_f64()), (Some(0), Some(0), Some(0.0)), "{sim:#}");
    assert_eq!((sim["gouges"].clone(), sim["rapid_hits"].clone()), (json!([]), json!([])));
    // Each operation's share, to within what the grid can tell: the 1 mm on top; the pocket's
    // 6 mm but for the four corners a 10 mm tool can't reach; the 1 mm of stock round the plate
    // over the 20 mm left of it.
    let ops = sim["operations"].as_array().unwrap();
    let removed: Vec<f64> = ops.iter().map(|op| op["removed"].as_f64().unwrap()).collect();
    assert_eq!(ops.iter().map(|op| op["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Face 1", "Pocket 2", "Contour 3"]);
    assert!(ops.iter().all(|op| op["skipped"].is_null() && op["gouges"] == 0 && op["rapid_hits"] == 0), "{ops:?}");
    let corners = 4.0 * (25.0 - 25.0 * PI / 4.0);
    let want = [102.0 * 82.0, (2400.0 - corners) * 6.0, (102.0 * 82.0 - 8000.0) * 20.0];
    for (got, want) in removed.iter().zip(want) {
        assert!((got - want).abs() < 0.02 * want, "{removed:?}, not {want}");
    }
    assert!(about(&sim["removed"], removed.iter().sum()), "{sim:#}");
    // What stands above the part is those corners; beside the part nothing to speak of.
    assert!((sim["over_part"].as_f64().unwrap() - corners * 6.0).abs() < 0.3 * corners * 6.0, "{}", sim["over_part"]);
    assert!(sim["beside_part"].as_f64().unwrap() < 0.02 * want[2], "{}", sim["beside_part"]);
    // A coarser grid on request; simulating changes nothing.
    let coarse = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 1}));
    assert_eq!((coarse["cells"].clone(), coarse["gouge_count"].as_u64()), (json!([102, 82]), Some(0)));
    assert_eq!(run(&mut s, "cam.data", json!({})), before);
    assert!(refused(&mut s, "cam.simulate", json!({"setup": "setup-9"})).contains("no setup 'setup-9'"));
    assert!(refused(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.001})).contains("at least 0.01 mm"));
}

#[test]
fn a_simulation_finds_a_cut_into_the_part_and_a_rapid_through_the_stock() {
    let mut s = plate();
    // By hand: down to Z -10 (9 mm into the plate, whose top is at -1) and 60 mm along X; then
    // a rapid back at Z -3 beside the slot it cut, through the stock.
    let path = json!({"start": p(-30.0, 0.0, 25.0), "moves": [
        {"kind": "tool_change", "tool": 2},
        {"kind": "spindle", "rpm": 4000.0, "direction": "clockwise"},
        {"kind": "rapid", "to": p(-30.0, 0.0, 5.0)},
        {"kind": "linear", "to": p(-30.0, 0.0, -10.0), "feed": 200.0},
        {"kind": "linear", "to": p(30.0, 0.0, -10.0), "feed": 400.0},
        {"kind": "rapid", "to": p(30.0, 0.0, 5.0)},
        {"kind": "rapid", "to": p(30.0, 20.0, 5.0)},
        {"kind": "rapid", "to": p(30.0, 20.0, -3.0)},
        {"kind": "rapid", "to": p(-30.0, 20.0, -3.0)},
        {"kind": "rapid", "to": p(-30.0, 20.0, 25.0)},
        {"kind": "spindle_stop"}
    ]});
    run(&mut s, "cam.op.manual", json!({"setup": "setup-1", "tool": 2, "toolpath": path, "name": "By hand"}));
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1"}));
    // Two moves cut into the part (the plunge and the slot), 9 mm below its top.
    assert_eq!(sim["gouge_count"].as_u64(), Some(2), "{sim:#}");
    let deepest = &sim["gouges"][1];
    assert_eq!(
        (deepest["operation"].as_str(), deepest["move"].as_u64(), deepest["depth"].as_f64(), deepest["at"][2].as_f64()),
        (Some("op-1"), Some(4), Some(9.0), Some(-10.0))
    );
    // Three rapids pass through material: straight down into it, across at Z -3, and back up
    // out of it.
    assert_eq!(sim["rapid_hit_count"].as_u64(), Some(3), "{sim:#}");
    let hits: Vec<(u64, f64)> =
        sim["rapid_hits"].as_array().unwrap().iter().map(|h| (h["move"].as_u64().unwrap(), h["depth"].as_f64().unwrap())).collect();
    assert_eq!(hits, vec![(7, 3.0), (8, 3.0), (9, 3.0)]);
    assert_eq!(sim["operations"][0]["gouges"].as_u64(), Some(2));
    // An operation whose toolpath can't be worked out is left out, with the reason; the rest run.
    without_numbers(&mut s, 2);
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 2}));
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1"}));
    let skipped = sim["operations"][1]["skipped"].as_str().unwrap_or_default();
    assert!(skipped.contains("give the tool its speed") && skipped.contains("rpm and feed"), "{sim:#}");
    assert_eq!(sim["operations"][0]["gouges"].as_u64(), Some(2));
}

#[test]
fn the_part_a_simulation_checks_against_is_read_from_its_exact_faces() {
    // The plate with a boss of 20 across standing 5 above it, a dome of radius 8 on it, and a
    // 3 mm chamfer along the front edge of its top. The dome is the highest thing: 28 above the
    // plate's bottom, 1 under the stock's top. In the WCS the plate's top is Z -9, the boss's
    // -4, the dome's summit -1; the plate's middle is the origin.
    let mut s = plate();
    run(&mut s, "solid.cylinder", json!({"diameter": 20, "height": 5, "base": [30, 40, 20], "axis": "Z", "operation": "join", "targets": ["Plate"]}));
    run(&mut s, "solid.sphere", json!({"radius": 8, "center": [70, 40, 20], "operation": "join", "targets": ["Plate"]}));
    run(&mut s, "solid.chamfer", json!({"edges": [[50, 0, 20]], "distance": 3, "body": "Plate"}));
    let done = crate::cmd::manufacture_simulation(&s, "setup-1", Some(0.5)).unwrap();
    let (field, part) = (&done.stock.stock, done.stock.part().unwrap());
    assert_eq!((done.placement.model.max.z, done.placement.model.min.z, done.stock.floor), (-1.0, -29.0, -29.0));
    // The part's height over the cell nearest a place, and that cell's own centre.
    let over = |x: f64, y: f64| {
        let (i, j) = (((x - field.x) / field.dx - 0.5).round() as usize, ((y - field.y) / field.dy - 0.5).round() as usize);
        (field.centre(i, j), part[j * field.nx + i])
    };
    // Flat faces, exactly: the plate's top, the boss's top, and nothing beside the plate.
    assert_eq!((over(0.0, 20.0).1, over(-20.0, 0.0).1, over(-27.0, 5.0).1), (-9.0, -4.0, -4.0));
    assert!(over(50.6, 0.0).1 < done.stock.floor && over(0.0, -40.6).1 < done.stock.floor);
    // Just outside the boss's 10 mm radius it is the plate again.
    assert_eq!(over(-31.0, 0.0).1, -9.0);
    // The dome, asked with rays: over a cell d from its axis it stands sqrt(64 - d^2) above the plate.
    for (x, y) in [(20.0, 0.0), (23.0, 2.0), (15.0, -4.0), (26.9, 0.0)] {
        let (at, height) = over(x, y);
        let d = (at.x - 20.0).hypot(at.y);
        assert!((height - (-9.0 + (64.0 - d * d).sqrt())).abs() < 1e-6, "the dome {d} mm from its axis: {height}");
    }
    assert_eq!(over(29.0, 0.0).1, -9.0, "past the dome's foot");
    // The chamfer: from 3 below the top at the plate's front edge (Y -40) up to the top 3 mm in.
    for y in [-39.6, -38.6, -37.4] {
        let (at, height) = over(0.0, y);
        assert!((height - (-12.0 + (at.y + 40.0))).abs() < 1e-6, "the chamfer at Y {}: {height}", at.y);
    }
    assert_eq!(over(0.0, -36.6).1, -9.0);
    // With nothing cut, what stands above the part is the stock less the part within its
    // outline; the 1 mm of stock round it stands beside it.
    let (above, beside) = done.stock.leftover();
    assert!((beside - (102.0 * 82.0 - 8000.0) * 29.0).abs() < 0.02 * 364.0 * 29.0, "{beside}");
    let part_volume = 100.0 * 80.0 * 20.0 + 100.0 * std::f64::consts::PI * 5.0 + 2.0 / 3.0 * std::f64::consts::PI * 512.0 - 0.5 * 9.0 * 100.0;
    assert!((above - (8000.0 * 29.0 - part_volume)).abs() < 0.01 * 8000.0 * 9.0, "{above} and {}", 8000.0 * 29.0 - part_volume);
}

#[test]
fn a_drill_through_the_parts_own_hole_is_not_a_cut_into_the_part() {
    // The block with a hole of 10 through its middle, drilled with the 10 mm drill from its top
    // (Z -1 under 1 mm of stock) to its full diameter 1 mm past its bottom at Z -21. The drill's
    // point (5 / tan 59 long) goes that much further: below the stock, where there is neither
    // part nor material.
    let mut s = drilling();
    run(&mut s, "solid.cylinder", json!({"diameter": 10, "height": 30, "base": [30, 20, -5], "axis": "Z", "operation": "cut", "targets": ["Block"]}));
    let through = |at: [f64; 2]| json!({"holes": [at], "top": -1, "depth": 21, "depth_to": "full_diameter", "cycle": {"type": "peck", "peck": 5}});
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": through([0.0, 0.0])}));
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1"}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    assert!(about(&sim["below_stock"], 1.0 + 5.0 / 59f64.to_radians().tan()), "{sim:#}");
    // The same hole 15 mm to the side, where the part has none, cuts into it: from its top to
    // the stock's bottom, 20 mm.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "drill": through([15.0, 0.0])}));
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1"}));
    assert_eq!(
        (sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64(), sim["gouges"][0]["depth"].as_f64()),
        (Some(1), Some(0), Some(20.0)),
        "{sim:#}"
    );
}

#[test]
fn a_contour_leaves_tabs_and_the_simulation_finds_them_standing() {
    let mut s = milling();
    // Two tabs round the block with the 20 mm tool: the middles of its left and right sides,
    // 2 mm high above the bottom at Z -21, on the tool's centre path 10 out from the block.
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 4, "contour": {"tabs": {"count": 2}}}));
    let n = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}))["numbers"].clone();
    assert_eq!(n["tab_top"].as_f64(), Some(-19.0), "{n}");
    let tabs = n["tabs"].as_array().unwrap();
    assert_eq!(tabs.len(), 2);
    assert!(
        about(&tabs[0][0], -40.0)
            && tabs[0][1].as_f64().unwrap().abs() < 1e-9
            && about(&tabs[1][0], 40.0)
            && tabs[1][1].as_f64().unwrap().abs() < 1e-9,
        "{n}"
    );
    // The stock is 1 mm bigger than the block all round, and the contour takes all of that but
    // the tabs: each is that 1 mm strip for the 26 mm the tool is up, less what its round ends
    // take (twice the area under a circle of 10 from 9 to 10 out), 2 mm high.
    let under = 25.0 * std::f64::consts::PI - (4.5 * 19.0_f64.sqrt() + 50.0 * 0.9_f64.asin());
    let held = 2.0 * 2.0 * (26.0 - 2.0 * under);
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1"}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    let beside = sim["beside_part"].as_f64().unwrap();
    assert!((beside - held).abs() < 0.15 * held, "{beside} mm3 beside the part, not {held}");
    // Without tabs nothing is left beside it.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {}}));
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1"}));
    assert!(sim["beside_part"].as_f64().unwrap() < 0.05 * held, "{sim:#}");
    // Tabs that can't be made are refused with the reason, and so are words that are not tabs.
    let refusal = |s: &mut Session, contour: Value| {
        run(s, "cam.op.edit", json!({"id": "op-1", "contour": contour}));
        refused(s, "cam.op.toolpath", json!({"id": "op-1"}))
    };
    assert!(refusal(&mut s, json!({"tabs": {"count": 6}})).contains("6 tab(s) 6 mm wide do not fit"));
    assert!(refusal(&mut s, json!({"tabs": {"count": 2, "height": 30}})).contains("as high as the cut"));
    assert!(refused(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"tabs": {"count": 2, "shape": "round"}}})).contains("contour"));
    // Straight in and out when the arcs are turned off.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"lead": 0}}));
    let n = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}))["numbers"].clone();
    assert_eq!((n["leads"].clone(), n["entries"].clone()), (json!([0.0]), json!([[0.0, -33.0]])));
}

/// An M6 x 1 tap as tool 5, with data for aluminium at 15 m/min: 795.8 rev/min on its 6 mm.
fn tap6() -> Value {
    json!({
        "number": 5, "name": "M6 x 1 tap", "kind": "tap",
        "geometry": {"diameter": 6.0, "corner_radius": 0.0, "flute_length": 20.0, "shoulder_length": 0.0, "overall_length": 80.0,
                     "shank_diameter": 6.0, "tip_angle": 0.0, "tip_diameter": 0.0, "thread_pitch": 1.0},
        "flutes": 3, "holder": {"stick_out": 40.0, "segments": []}, "length_offset": 5, "diameter_offset": 5, "coolant": "flood",
        "cutting_data": [{"material": "aluminium", "surface_speed": 15.0, "chip_load": 0.1, "plunge_factor": 0.5, "ramp_factor": 0.5}],
        "overrides": {"rpm": null, "feed": null}
    })
}

#[test]
fn a_tap_cuts_its_holes_in_step_with_the_spindle_and_posts_as_g84() {
    let mut s = drilling();
    run(&mut s, "cam.tool.create", json!({"tool": tap6()}));
    let tapped = |pitch: f64| json!({"holes": [[-20, -10], [20, -10]], "depth": 12, "cycle": {"type": "tap", "pitch": pitch}});
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 5, "drill": tapped(1.0)}));
    // A whole 796 rev/min, and one pitch a turn: 796 mm/min. 12 deep from the part's top at Z -1.
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let n = &t["numbers"];
    assert_eq!(
        (n["rpm"].as_f64(), n["feed"].as_f64(), n["bottom"].as_f64(), n["r"].as_f64()),
        (Some(796.0), Some(796.0), Some(-13.0), Some(5.0)),
        "{t}"
    );
    let holes: Vec<&Value> = t["toolpath"]["moves"].as_array().unwrap().iter().filter(|m| m["kind"] == "drill").collect();
    assert!(holes.len() == 2 && holes.iter().all(|m| m["cycle"] == json!({"type": "tap", "pitch": 1.0}) && m["feed"] == json!(796.0)), "{holes:?}");
    // In and back out at the feed: 2 x 18 mm a hole from R 5 to Z -13.
    assert!(about(&t["feed_length"], 72.0), "{t}");
    // Haas and NIST write it as G84, and the program reads back as the tapped holes it is.
    for post in ["haas_mill", "rs274"] {
        let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": post}));
        let text = posted["text"].as_str().unwrap();
        assert!(text.contains("S796 M3") && text.contains("G99 G84 X-20. Y-10. Z-13. R5. F796.\nX20. Y-10.\nG80"), "{post}:\n{text}");
    }
    // The Fanuc-style post has no tapping set up: it says so, and writes nothing.
    let said = refused(&mut s, "cam.post", json!({"setup": "setup-1", "post": "fanuc_mill"}));
    assert!(said.contains("a tapped hole can't be written as plain moves") && said.contains("does not write G84"), "{said}");
    // A thread is not simulated: the operation is left out by name.
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1"}));
    let skipped = sim["operations"][0]["skipped"].as_str().unwrap_or_default();
    assert!(skipped.contains("cuts a thread") && sim["gouge_count"] == 0, "{sim:#}");
    // The setup sheet calls it what it is: a drilling operation that taps is a tap.
    let sheet = run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}));
    assert!(sheet["html"].as_str().unwrap().contains("<td>Drill 1 <span class=\"note\">tap</span></td>"), "{}", sheet["html"]);
    // Drill's form is offered the tap with its pitch, beside the drill. Contour's is offered both, and
    // starts with neither by itself: they are not made for it.
    let offered: Vec<(u32, Option<f64>)> = crate::cmd::manufacture_tools(&s.doc, "drill").iter().map(|t| (t.number, t.pitch)).collect();
    assert_eq!(offered, vec![(3, None), (5, Some(1.0))]);
    let contour: Vec<(u32, bool)> = crate::cmd::manufacture_tools(&s.doc, "contour").iter().map(|t| (t.number, t.starts)).collect();
    assert_eq!(contour, vec![(3, false), (5, false)]);
    // The tap cycle goes by its pitch, and takes no feed.
    let edited = |s: &mut Session, drill: Value| refused(s, "cam.op.edit", json!({"id": "op-1", "drill": drill}));
    assert!(edited(&mut s, tapped(0.0)).contains("the tap cycle goes by its pitch"));
    let mut fed = tapped(1.0);
    fed["feed"] = json!(500);
    assert!(edited(&mut s, fed).contains("give the speed (rpm), not a feed"));
    // A speed given is taken to the whole turn, and the feed follows it.
    let mut slow = tapped(1.0);
    slow["rpm"] = json!(300.4);
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "drill": slow}));
    let n = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}))["numbers"].clone();
    assert_eq!((n["rpm"].as_f64(), n["feed"].as_f64()), (Some(300.0), Some(300.0)));
}

#[test]
fn a_tap_in_another_cycle_and_a_drill_in_the_taps_are_warned_of_everywhere_and_refused_nowhere() {
    // Tool 3 is a drill and tool 5 the M6 x 1 tap, which turns 796 times a minute.
    let mut s = drilling();
    run(&mut s, "cam.tool.create", json!({"tool": tap6()}));
    let drill = |cycle: Value| json!({"holes": [[0, 0]], "depth": 12, "depth_to": "tip", "cycle": cycle});
    let tap = json!({"type": "tap", "pitch": 1.0});
    for (tool, cycle, words, line) in [
        (5, json!({"type": "ream", "dwell": 0}), "1 mm x 796 rpm = 796.0 mm/min", "G85 X0. Y0. Z-13. R5. F796."),
        (5, json!({"type": "drill", "dwell": 0}), "pulls it back at rapid while it is in its thread", "G81 X0. Y0. Z-13. R5. F796."),
        (5, json!({"type": "peck", "peck": 3}), "pulls it back at rapid while it is in its thread", "G83 X0. Y0. Z-13. R5. Q3. F796."),
        (5, json!({"type": "tap", "pitch": 0.75}), "the tap cycle feeds it 0.75 mm each turn", "G84 X0. Y0. Z-13. R5. F597."),
        (3, tap, "tool 3 is a drill, not saved as a tap", "G84 X0. Y0. Z-13."),
    ] {
        let params = json!({"setup": "setup-1", "tool": tool, "drill": drill(cycle)});
        let preview = crate::cmd::manufacture_preview(&s, "cam.op.drill", &params).unwrap();
        assert!(preview.warnings.len() == 1 && preview.warnings[0].about == About::Passes, "{:?}", preview.warnings);
        assert!(preview.warnings[0].text.contains(words), "{:?}", preview.warnings);
        let id = run(&mut s, "cam.op.drill", params)["id"].clone();
        let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "units": "mm"}));
        assert!(posted["text"].as_str().unwrap().contains(line), "{line}: {}", posted["text"]);
        for value in [run(&mut s, "cam.op.toolpath", json!({"id": id})), posted, run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}))] {
            assert_eq!(value["notes"].to_string().matches(words).count(), 1, "{words}: {}", value["notes"]);
        }
        run(&mut s, "cam.op.delete", json!({"id": id}));
    }
}

#[test]
fn a_hole_with_a_drills_point_is_found_and_keeps_no_other_from_being_found() {
    // The tip of the point is on the hole's axis, where the model's surface has no direction. In the block: a hole
    // of 6, 8 deep with a flat floor, and one with a point of 118 degrees: the Hole tool's (5 wide, 12 deep), or
    // one cut with a cylinder and a cone, the point 1.5 long.
    for own in [true, false] {
        let mut s = drilling();
        run(&mut s, "solid.cylinder", json!({"diameter": 6, "height": 30, "base": [10, 20, 12], "operation": "cut", "targets": ["Block"]}));
        if own {
            run(&mut s, "solid.hole", json!({"position": [50, 20, 20], "diameter": 5, "depth": 12, "type": "drilled", "tip_angle": 118}));
        } else {
            run(&mut s, "solid.cylinder", json!({"diameter": 5, "height": 30, "base": [50, 20, 8], "operation": "cut", "targets": ["Block"]}));
            run(&mut s, "solid.cone", json!({"diameter": 5, "height": -1.5, "base": [50, 20, 8], "operation": "cut", "targets": ["Block"]}));
        }
        let found = crate::cmd::manufacture_holes(&s, "setup-1").map(|groups| {
            let mut all: Vec<_> = groups.iter().map(|g| (g.diameter, g.top, g.depth, g.bottom, g.holes.clone())).collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            all
        });
        let expected = vec![(5.0, -1.0, 12.0, HoleBottom::Point, vec![[20.0, 0.0]]), (6.0, -1.0, 8.0, HoleBottom::Flat, vec![[-20.0, 0.0]])];
        assert_eq!(found, Ok(expected), "the Hole tool's: {own}");
    }
}

#[test]
fn a_drills_point_under_the_middle_of_a_cell_does_not_stop_the_simulation() {
    // The stock is 62 x 42 about the hole in the middle of the block: an odd number of cells each way has one
    // whose middle is right over the tip of the hole's point. The drill fits the point, so that nothing of the part
    // is cut: a height read beside the tip must not be so far above it that it is called a gouge.
    for angle in [118.0, 60.0] {
        let mut s = drilling();
        run(&mut s, "solid.hole", json!({"position": [30, 20, 20], "diameter": 10, "depth": 8, "type": "drilled", "tip_angle": angle}));
        let mut tool = drill10();
        (tool["number"], tool["geometry"]["tip_angle"]) = (json!(9), json!(f64::to_radians(angle)));
        run(&mut s, "cam.tool.create", json!({"tool": tool}));
        let drill = json!({"holes": [[0, 0]], "depth": 8, "depth_to": "full_diameter", "cycle": {"type": "drill", "dwell": 0}});
        run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 9, "drill": drill}));
        for cell in [2.0, 0.4, 2.0 / 7.0] {
            let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": cell}));
            assert_eq!(sim["cells"].as_array().unwrap().iter().filter(|n| n.as_u64().unwrap() % 2 == 1).count(), 2, "{sim:#}");
            assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{angle}, cells of {cell}: {sim:#}");
            assert!(sim["operations"][0]["skipped"].is_null() && sim["operations"][0]["removed"].as_f64() > Some(400.0), "{sim:#}");
        }
    }
}

#[test]
fn holes_read_lately_are_read_again_when_the_model_changes() {
    // What was read is kept by the body's geometry: another hole, the same one moved or made wider, and one taken
    // back are each read again.
    let mut s = drilling();
    let found = |s: &Session| -> Vec<(f64, f64, f64, Vec<[f64; 2]>)> {
        let groups = crate::cmd::manufacture_holes(s, "setup-1").unwrap();
        groups.into_iter().map(|g| (g.diameter, g.top, g.depth, g.holes)).collect()
    };
    let cut = |s: &mut Session, diameter: f64, at: [f64; 3]| {
        run(s, "solid.cylinder", json!({"diameter": diameter, "height": 30, "base": at, "operation": "cut", "targets": ["Block"]}));
    };
    assert_eq!(found(&s), vec![]);
    for _ in 0..2 {
        cut(&mut s, 5.0, [10.0, 20.0, 8.0]);
        assert_eq!((found(&s), found(&s)), (vec![(5.0, -1.0, 12.0, vec![[-20.0, 0.0]])], vec![(5.0, -1.0, 12.0, vec![[-20.0, 0.0]])]));
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(found(&s), vec![]);
        cut(&mut s, 5.0, [10.0, 20.0, 10.0]);
        assert_eq!(found(&s), vec![(5.0, -1.0, 10.0, vec![[-20.0, 0.0]])]);
        s.execute("edit.undo", &json!({})).unwrap();
        cut(&mut s, 5.5, [12.0, 20.0, 8.0]);
        assert_eq!(found(&s), vec![(5.5, -1.0, 12.0, vec![[-18.0, 0.0]])]);
        s.execute("edit.undo", &json!({})).unwrap();
    }
}

/// The notes of the operation `id`'s toolpath, of its setup's program and of its sheet.
fn notes_everywhere(s: &mut Session, id: &Value) -> [String; 3] {
    [
        ("cam.op.toolpath", json!({"id": id})),
        ("cam.post", json!({"setup": "setup-1", "post": "haas_mill"})),
        ("cam.setup.sheet", json!({"setup": "setup-1"})),
    ]
    .map(|(command, params)| run(s, command, params)["notes"].to_string())
}

/// The block of `drilling()` with holes for M6 x 1, the last three at Y 10 of the model, and one that is not. In
/// the WCS: at (-20, 0) 5 wide and blind, to Z -13; at (0, 0) the same under a counterbore of 12 that is 4 deep;
/// at (20, 0) 5 wide to Z -13 and 3 wide on through the block; at (-20, -10) 5 wide through it; at (0, -10) 8 wide
/// and blind, to Z -13; and at (20, -10) 5 wide and blind, to Z -13, with a drill's point under that.
fn holes_to_thread() -> Session {
    let mut s = drilling();
    let mut cut = |diameter: f64, x: f64, y: f64, from: f64| {
        run(&mut s, "solid.cylinder", json!({"diameter": diameter, "height": 30, "base": [x, y, from], "operation": "cut", "targets": ["Block"]}));
    };
    for (diameter, x, y, from) in [
        (5.0, 10.0, 20.0, 8.0),
        (5.0, 30.0, 20.0, 8.0),
        (12.0, 30.0, 20.0, 16.0),
        (5.0, 50.0, 20.0, 8.0),
        (3.0, 50.0, 20.0, -5.0),
        (5.0, 10.0, 10.0, -5.0),
        (8.0, 30.0, 10.0, 8.0),
        (5.0, 50.0, 10.0, 8.0),
    ] {
        cut(diameter, x, y, from);
    }
    run(&mut s, "solid.cone", json!({"diameter": 5, "height": -1.5, "base": [50, 10, 8], "operation": "cut", "targets": ["Block"]}));
    run(&mut s, "cam.tool.create", json!({"tool": tap6()}));
    s
}

#[test]
fn a_tap_at_the_bottom_of_its_hole_is_warned_of_everywhere_and_refused_nowhere() {
    let mut s = holes_to_thread();
    let groups = crate::cmd::manufacture_holes(&s, "setup-1").unwrap();
    let mut at: Vec<(i64, i64, f64, f64, HoleBottom)> = groups
        .iter()
        .flat_map(|g| g.holes.iter().map(|h| (h[0].round() as i64, h[1].round() as i64, g.diameter, g.top - g.depth, g.bottom)))
        .collect();
    at.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(b.3.total_cmp(&a.3)));
    assert_eq!(
        at,
        [
            (-20, -10, 5.0, -21.0, HoleBottom::Through),
            (-20, 0, 5.0, -13.0, HoleBottom::Flat),
            (0, -10, 8.0, -13.0, HoleBottom::Flat),
            (0, 0, 12.0, -5.0, HoleBottom::Flat),
            (0, 0, 5.0, -13.0, HoleBottom::Flat),
            (20, -10, 5.0, -13.0, HoleBottom::Point),
            (20, 0, 5.0, -13.0, HoleBottom::Flat),
            (20, 0, 3.0, -21.0, HoleBottom::Through),
        ]
    );
    let words = "can hit the bottom and break";
    // Where the hole is, the top the operation has (none: the model's), how deep it goes, and whether that is
    // to the bottom of the hole or past it.
    let cases = [
        ([-20.0, 0.0], json!(null), 11.9, false),
        ([-20.0, 0.0], json!(null), 12.0, true),
        ([-20.0, 0.0], json!(null), 15.0, true),
        // Under a counterbore, from its own top, the counterbore's or the model's: the counterbore's floor is no bottom.
        ([0.0, 0.0], json!(-5.0), 7.9, false),
        ([0.0, 0.0], json!(-5.0), 8.0, true),
        ([0.0, 0.0], json!(-1.0), 11.9, false),
        ([0.0, 0.0], json!(null), 12.0, true),
        // Where it gets narrower than the tap; and a hole through the part has no bottom.
        ([20.0, 0.0], json!(null), 11.9, false),
        ([20.0, 0.0], json!(null), 12.5, true),
        ([-20.0, -10.0], json!(null), 25.0, false),
        // One too wide for the tap has a bottom too, and one with a drill's point ends where its width does.
        ([0.0, -10.0], json!(null), 11.9, false),
        ([0.0, -10.0], json!(null), 12.5, true),
        ([20.0, -10.0], json!(null), 11.9, false),
        ([20.0, -10.0], json!(null), 12.5, true),
        // No hole of the model is there.
        ([10.0, 0.0], json!(null), 19.0, false),
    ];
    for (hole, top, depth, said) in cases {
        for cycle in [json!({"type": "tap", "pitch": 1.0}), json!({"type": "ream", "dwell": 0})] {
            let drill = json!({"holes": [hole], "top": top, "depth": depth, "depth_to": "tip", "cycle": cycle});
            let params = json!({"setup": "setup-1", "tool": 5, "drill": drill});
            let warnings = crate::cmd::manufacture_preview(&s, "cam.op.drill", &params).unwrap().warnings;
            let found: Vec<_> = warnings.iter().filter(|w| w.text.contains(words)).collect();
            assert_eq!(found.len(), usize::from(said), "{params}: {warnings:?}");
            assert!(found.iter().all(|w| w.about == About::Depth && w.text.contains("whose full width ends at Z -13.000 mm")), "{found:?}");
        }
        let drill = json!({"holes": [hole], "top": top, "depth": depth, "depth_to": "tip", "cycle": {"type": "tap", "pitch": 1.0}});
        let id = run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 5, "drill": drill}))["id"].clone();
        for notes in notes_everywhere(&mut s, &id) {
            assert_eq!(notes.matches(words).count(), usize::from(said), "{hole:?} {depth}: {notes}");
        }
        run(&mut s, "cam.op.delete", json!({"id": id}));
    }
    // An operation saved with its bottom at the model's, as Drill's form did with no sign of it, its holes given or
    // picked: to Z -21, 8 past the bottom. Of several the furthest past is named, and how many there are.
    let given = json!({"holes": [[-20, -10], [-20, 0], [0, 0]], "depth": 11, "depth_to": "tip", "cycle": {"type": "tap", "pitch": 1.0}});
    let picked = json!({"picked": [[7.5, 20, 12], [27.5, 20, 12], [7.5, 10, 12]], "depth": 0, "cycle": {"type": "tap", "pitch": 1.0}});
    for drill in [given, picked] {
        let mut params = json!({"setup": "setup-1", "tool": 5, "drill": drill});
        let id = run(&mut s, "cam.op.drill", params.clone())["id"].clone();
        assert!(notes_everywhere(&mut s, &id).iter().all(|notes| !notes.contains(words)), "{params}");
        run(&mut s, "cam.op.delete", json!({"id": id}));
        params["heights"] = json!({"bottom": {"from": "model_bottom"}});
        let id = run(&mut s, "cam.op.drill", params)["id"].clone();
        for notes in notes_everywhere(&mut s, &id) {
            assert!(notes.matches(words).count() == 1 && notes.contains("goes down to Z -21.000 mm") && notes.contains("2 holes"), "{notes}");
        }
        run(&mut s, "cam.op.delete", json!({"id": id}));
    }
    // The furthest past of them: of three, the shallowest hole, which is neither the first nor the last.
    run(&mut s, "solid.cylinder", json!({"diameter": 5, "height": 30, "base": [40, 30, 14], "operation": "cut", "targets": ["Block"]}));
    let drill = json!({"holes": [[-20, 0], [10, 10], [0, 0]], "depth": 12.5, "depth_to": "tip", "cycle": {"type": "tap", "pitch": 1.0}});
    let warnings = crate::cmd::manufacture_preview(&s, "cam.op.drill", &json!({"setup": "setup-1", "tool": 5, "drill": drill})).unwrap().warnings;
    let text = &warnings.iter().find(|w| w.text.contains(words)).unwrap().text;
    assert!(text.contains("X 10.000 mm Y 10.000 mm, whose full width ends at Z -7.000 mm (3 holes"), "{text}");
    // A drill in the tap cycle, 10 deep to its full diameter: its point is 3 longer, and goes past the bottom at -13.
    for (to, said) in [("tip", false), ("full_diameter", true)] {
        let drill = json!({"holes": [[0, -10]], "depth": 10, "depth_to": to, "cycle": {"type": "tap", "pitch": 1.5}});
        let warnings = crate::cmd::manufacture_preview(&s, "cam.op.drill", &json!({"setup": "setup-1", "tool": 3, "drill": drill})).unwrap().warnings;
        assert_eq!(warnings.iter().any(|w| w.text.contains(words)), said, "{to}: {warnings:?}");
    }
    // A drill is not looked at: the simulation shows what it cuts.
    let drill = json!({"holes": [[-20, 0]], "depth": 15, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
    let warnings = crate::cmd::manufacture_preview(&s, "cam.op.drill", &json!({"setup": "setup-1", "tool": 3, "drill": drill})).unwrap().warnings;
    assert!(warnings.iter().all(|w| !w.text.contains(words)), "{warnings:?}");
}

#[test]
fn a_hole_that_is_not_its_taps_size_is_warned_of_everywhere_and_refused_nowhere() {
    let mut s = holes_to_thread();
    let words = "not the size for a 6 mm thread at a pitch of 1 mm";
    // The first hole going down that is narrower than the tap; with none, the last one it goes into.
    for (hole, top, depth, wide) in [
        ([-20.0, 0.0], json!(null), 11.0, None),
        ([0.0, 0.0], json!(-5.0), 7.0, None),
        ([0.0, 0.0], json!(null), 11.0, None),
        ([0.0, 0.0], json!(-1.0), 3.0, Some("is 12 mm wide")),
        ([20.0, 0.0], json!(null), 11.0, None),
        ([0.0, -10.0], json!(null), 11.0, Some("is 8 mm wide")),
        ([10.0, 0.0], json!(null), 11.0, None),
    ] {
        let drill = json!({"holes": [hole], "top": top, "depth": depth, "depth_to": "tip", "cycle": {"type": "tap", "pitch": 1.0}});
        let params = json!({"setup": "setup-1", "tool": 5, "drill": drill});
        let warnings = crate::cmd::manufacture_preview(&s, "cam.op.drill", &params).unwrap().warnings;
        let found: Vec<_> = warnings.iter().filter(|w| w.text.contains(words)).collect();
        assert_eq!(found.len(), usize::from(wide.is_some()), "{params}: {warnings:?}");
        assert!(found.iter().all(|w| w.about == About::Tool && w.text.contains(wide.unwrap())), "{found:?}");
        let id = run(&mut s, "cam.op.drill", params)["id"].clone();
        for notes in notes_everywhere(&mut s, &id) {
            assert_eq!(notes.matches(words).count(), usize::from(wide.is_some()), "{hole:?}: {notes}");
        }
        run(&mut s, "cam.op.delete", json!({"id": id}));
    }
    // From 1.25 to 0.4 pitches narrower than the tap is its size: for 6 x 1, 4.75 to 5.6. A hole of 5 is right for
    // a pitch of 0.8 to 2.5 alone.
    for (pitch, said) in [(0.79, true), (0.81, false), (2.49, false), (2.51, true)] {
        let drill = json!({"holes": [[-20, 0]], "depth": 11, "depth_to": "tip", "cycle": {"type": "tap", "pitch": pitch}});
        let warnings = crate::cmd::manufacture_preview(&s, "cam.op.drill", &json!({"setup": "setup-1", "tool": 5, "drill": drill})).unwrap().warnings;
        assert_eq!(warnings.iter().any(|w| w.text.contains("not the size for")), said, "{pitch}: {warnings:?}");
    }
}

#[test]
fn a_thread_mill_at_the_bottom_of_its_hole_is_warned_of_everywhere_and_refused_nowhere() {
    // M6 x 1 in the same holes with a 4 mm thread mill, one row of teeth: its tip goes a quarter of a pitch lower
    // than the thread. Its hole is narrower than the thread, not than the tool.
    let mut s = holes_to_thread();
    let mut tool = thread_mill();
    for (key, value) in [("diameter", 4.0), ("thread_pitch", 1.0), ("shank_diameter", 4.0), ("flute_length", 1.0)] {
        tool["geometry"][key] = json!(value);
    }
    run(&mut s, "cam.tool.create", json!({"tool": tool}));
    let words = "can hit the bottom and break";
    for (hole, depth, said) in [
        ([-20.0, 0.0], 11.7, false),
        ([-20.0, 0.0], 11.8, true),
        ([0.0, 0.0], 11.7, false),
        ([0.0, 0.0], 11.8, true),
        ([20.0, 0.0], 11.7, false),
        ([20.0, 0.0], 11.8, true),
        ([-20.0, -10.0], 21.0, false),
        ([10.0, 0.0], 19.0, false),
    ] {
        let thread = json!({"holes": [hole], "diameter": 6, "pitch": 1, "depth": depth});
        let params = json!({"setup": "setup-1", "tool": 8, "thread": thread});
        let warnings = crate::cmd::manufacture_preview(&s, "cam.op.thread", &params).unwrap().warnings;
        let found: Vec<_> = warnings.iter().filter(|w| w.text.contains(words)).collect();
        assert!(found.len() == usize::from(said) && found.iter().all(|w| w.about == About::Depth), "{params}: {warnings:?}");
        let id = run(&mut s, "cam.op.thread", params)["id"].clone();
        for notes in notes_everywhere(&mut s, &id) {
            assert_eq!(notes.matches(words).count(), usize::from(said), "{hole:?} {depth}: {notes}");
        }
        run(&mut s, "cam.op.delete", json!({"id": id}));
    }
}

/// A 10 mm chamfer mill and a 6 mm spot drill, both tool 5 and each with a speed and feed of its own, in that order
/// or the other, and the drill of `drilling()`, tool 3. Their references are 100000 and 100001, as they are made.
fn two_fives(chamfer_first: bool) -> (Session, u64, u64) {
    let of = |name: &str, kind: &str, diameter: f64, rpm: f64, feed: f64| {
        json!({
            "number": 5, "name": name, "kind": kind,
            "geometry": {"diameter": diameter, "corner_radius": 0.0, "flute_length": 15.0, "shoulder_length": 0.0, "overall_length": 60.0,
                         "shank_diameter": diameter, "tip_angle": std::f64::consts::FRAC_PI_2, "tip_diameter": 0.0, "thread_pitch": 0.0},
            "flutes": 2, "holder": {"stick_out": 30.0, "segments": []}, "length_offset": 5, "diameter_offset": 5, "coolant": "flood",
            "cutting_data": [], "overrides": {"rpm": rpm, "feed": feed}
        })
    };
    let chamfer = of("Chamfer mill", "chamfer_mill", 10.0, 3000.0, 450.0);
    let spot = of("Spot drill", "spot_drill", 6.0, 1200.0, 75.0);
    let mut s = drilling();
    for tool in if chamfer_first { [&chamfer, &spot] } else { [&spot, &chamfer] } {
        run(&mut s, "cam.tool.create", json!({"tool": tool}));
    }
    let (first, second) = (100_000, 100_001);
    if chamfer_first { (s, first, second) } else { (s, second, first) }
}

#[test]
fn operations_whose_tools_share_a_number_each_cut_with_their_own() {
    // The spot drill spots a hole at 1200 rpm and 75 mm/min, and the chamfer mill one at 3000 and 225: straight down a
    // tool that is no drill goes at half its feed of 450. In both orders of the tools and of the operations, one after the other and with the drill, tool 3, between them.
    let hole = |tool: u64, x: f64| {
        let drill = json!({"holes": [[x, 0]], "depth": 1, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
        json!({"setup": "setup-1", "tool": tool, "drill": drill})
    };
    let note = "2 tools have the number 5 (";
    for (chamfer_first, spot_first, between) in (0..8).map(|k| (k & 1 == 0, k & 2 == 0, k & 4 == 0)) {
        let what = format!("{chamfer_first} {spot_first} {between}");
        let (mut s, chamfer, spot) = two_fives(chamfer_first);
        let order = if spot_first {
            [(spot, "SPOT DRILL", "S1200 M3", "F75."), (chamfer, "CHAMFER MILL", "S3000 M3", "F225.")]
        } else {
            [(chamfer, "CHAMFER MILL", "S3000 M3", "F225."), (spot, "SPOT DRILL", "S1200 M3", "F75.")]
        };
        let mut ids = Vec::new();
        for (k, (tool, ..)) in order.iter().enumerate() {
            let params = hole(*tool, 10.0 * k as f64);
            // Its form says it as well, before it is made.
            let preview = crate::cmd::manufacture_preview(&s, "cam.op.drill", &params).unwrap();
            assert_eq!(
                preview.warnings.iter().filter(|w| w.about == About::Tool && w.text.starts_with(note)).count(),
                1,
                "{what}: {:?}",
                preview.warnings
            );
            ids.push(run(&mut s, "cam.op.drill", params)["id"].clone());
            if between && k == 0 {
                run(&mut s, "cam.op.drill", hole(3, 20.0));
            }
        }
        // Each one's numbers are its own tool's.
        for (id, (tool, _, speed, feed)) in ids.iter().zip(order) {
            let worked = run(&mut s, "cam.op.toolpath", json!({"id": id}));
            let said = (format!("S{} M3", worked["numbers"]["rpm"]), format!("F{}.", worked["numbers"]["feed"].as_f64().unwrap()));
            assert_eq!((said.0.replace(".0", ""), said.1), (speed.to_string(), feed.to_string()), "{what}: {tool}");
            assert_eq!(worked["notes"].to_string().matches(note).count(), 1, "{what}: {}", worked["notes"]);
        }
        // The program: each tool listed and named, the speed and the feed of each with it, and the note once.
        let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "units": "mm"}));
        let text = posted["text"].as_str().unwrap();
        assert_eq!(posted["notes"].to_string().matches(note).count(), 1, "{what}: {}", posted["notes"]);
        let (start, first) = text.split_once("T5 M6 (").unwrap();
        for (name, diameter) in [("CHAMFER MILL", "10."), ("SPOT DRILL", "6.")] {
            assert_eq!(start.matches(&format!("(T5 {name} - DIA {diameter})")).count(), 1, "{what}: {text}");
        }
        assert!(first.starts_with(order[0].1), "{what}: {text}");
        let second = if between { "T5 M6 (".to_string() + order[1].1 } else { format!("(T5 {} - DIA", order[1].1) };
        let (one, two) = first.split_once(&second).unwrap_or_else(|| panic!("{what}: no {second}: {text}"));
        assert_eq!((text.matches("T5 M6").count(), text.matches("T3 M6").count()), if between { (2, 1) } else { (1, 0) }, "{what}: {text}");
        for (part, own, other) in [(one, order[0], order[1]), (two, order[1], order[0])] {
            assert!(part.contains(own.2) && part.contains(&format!(" {}", own.3)), "{what}: {} is not in {part}", own.2);
            assert!(!part.contains(other.2) && !part.contains(&format!(" {}\n", other.3)), "{what}: {} is in {part}", other.2);
        }
        // The sheet: each tool's row, each operation with the name of its own, and the note once.
        let sheet = run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}));
        let html = sheet["html"].as_str().unwrap();
        assert_eq!((sheet["tools"].as_u64(), sheet["notes"].to_string().matches(note).count()), (Some(2 + u64::from(between)), 1), "{what}");
        let rows: Vec<&str> = html.lines().filter(|line| line.contains(">5<br>")).collect();
        let name = |tool: u64| if tool == spot { ">5<br>Spot drill</td>" } else { ">5<br>Chamfer mill</td>" };
        assert!(rows.len() == 2 && rows[0].contains(name(order[0].0)) && rows[1].contains(name(order[1].0)), "{what}: {rows:?}");
        // The simulation cuts with each one's own shape: a point of 90 degrees 1 deep takes the same of both, so
        // neither is left out, and nothing is hit.
        let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.5}));
        assert!(
            sim["operations"].as_array().unwrap().iter().all(|op| op["skipped"].is_null() && op["removed"].as_f64() > Some(0.0)),
            "{what}: {sim:#}"
        );
        // With one of the operations out of the program there is nothing to say of it.
        run(&mut s, "cam.op.edit", json!({"id": ids[0], "suppressed": true}));
        let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "units": "mm"}));
        let text = posted["text"].as_str().unwrap();
        assert!(!posted["notes"].to_string().contains(note) && !text.contains(order[0].1) && text.contains(order[1].1), "{what}: {text}");
    }
}

#[test]
fn rest_machining_and_the_simulation_go_by_an_operations_own_tool_where_two_share_a_number() {
    // A flat and a ball end mill 20 across, both tool 4, made in either order.
    let mut ball = mill20();
    (ball["kind"], ball["geometry"]["corner_radius"]) = (json!("ball_end_mill"), json!(10.0));
    for (flat_first, with_flat) in [(true, true), (true, false), (false, true), (false, false)] {
        let what = format!("flat made first: {flat_first}, cut with the flat one: {with_flat}");
        let both = |s: &mut Session| {
            for tool in if flat_first { [mill20(), ball.clone()] } else { [ball.clone(), mill20()] } {
                run(s, "cam.tool.create", json!({"tool": tool}));
            }
            if flat_first == with_flat { 100_000 } else { 100_001 }
        };
        // Rest machining with the 10 mm tool 2 after one of them: the ball leaves up to 10 mm, which tool 2 would go
        // down into, and that is to be said; the flat one leaves nothing.
        let mut s = plate();
        boxed(&mut s, [20.0, 20.0, 14.0], [60.0, 40.0, 6.0], "cut");
        let tool = both(&mut s);
        let pocket = |tool: u32, more: Value| {
            let mut pocket = json!({"pockets": [[0, 0]], "rpm": 2000, "feed": 500});
            pocket.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            json!({"setup": "setup-1", "tool": tool, "pocket": pocket})
        };
        run(&mut s, "cam.op.pocket", pocket(tool, json!({})));
        let words = "takes tool 4 to have cleared its whole width, but its end is not flat: it can leave up to 10.000 mm";
        let preview = crate::cmd::manufacture_preview(&s, "cam.op.pocket", &pocket(2, json!({"rest": 20}))).unwrap();
        assert_eq!(preview.warnings.iter().filter(|w| w.text.contains(words)).count(), usize::from(!with_flat), "{what}: {:?}", preview.warnings);
        assert!(preview.warnings.iter().all(|w| !w.text.contains("no operation before it")), "{what}: {:?}", preview.warnings);
        let id = run(&mut s, "cam.op.pocket", pocket(2, json!({"rest": 20})))["id"].clone();
        for notes in notes_everywhere(&mut s, &id) {
            assert_eq!(notes.matches(words).count(), usize::from(!with_flat), "{what}: {notes}");
        }
        // Straight down 10 into the stock: the flat one takes a cylinder, and the ball half a ball. (The cells within
        // 0.75 of one from the tool's edge keep the part: of 0.5 that is 7% of the cylinder, and of 0.1 1.4%.)
        let mut s = drilling();
        let tool = both(&mut s);
        let drill = json!({"holes": [[0, 0]], "depth": 9, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}, "rpm": 2000, "feed": 100});
        run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": tool, "drill": drill}));
        let removed = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.1}))["operations"][0]["removed"].as_f64().unwrap();
        let expected = std::f64::consts::PI * if with_flat { 1000.0 } else { 2000.0 / 3.0 };
        assert!((removed - expected).abs() < 0.03 * expected, "{what}: {removed}, by hand {expected}");
    }
}

#[test]
fn a_shared_number_names_no_tool_to_any_command_and_operations_follow_theirs() {
    let (mut s, chamfer, spot) = two_fives(true);
    let drill = json!({"holes": [[0, 0]], "depth": 1, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
    let id = run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": spot, "drill": drill}))["id"].clone();
    let before = run(&mut s, "cam.data", json!({}));
    let tool = before["data"]["tools"][1].clone();
    // Every command that takes a tool, and every form's preview: with the number of both it is refused with their ids,
    // as it is from a form that was open before the number was shared, and nothing is changed.
    let refusal = "2 tools have the number 5: give the id of the one that is meant, 100000 for 'Chamfer mill', 100001 for 'Spot drill'";
    let on = |key: &str, value: Value| json!({"setup": "setup-1", "tool": 5, key: value});
    for (command, params) in [
        ("cam.tool.edit", json!({"number": 5, "tool": tool})),
        ("cam.tool.delete", json!({"number": 5})),
        ("cam.op.manual", on("toolpath", bracket())),
        ("cam.op.drill", on("drill", drill.clone())),
        ("cam.op.face", on("face", json!({}))),
        ("cam.op.contour", on("contour", json!({}))),
        ("cam.op.bore", on("contour", json!({}))),
        ("cam.op.pocket", on("pocket", json!({"pockets": [[0, 0]]}))),
        ("cam.op.chamfer", on("chamfer", json!({}))),
        ("cam.op.slot", on("slot", json!({"slots": [[0, 0]]}))),
        ("cam.op.engrave", on("engrave", json!({"sketch": "Sketch 1", "depth": 0.2}))),
        ("cam.op.thread", on("thread", json!({"holes": [[0, 0]], "diameter": 10, "depth": 5, "pitch": 1}))),
        ("cam.op.edit", json!({"id": id, "tool": 5})),
    ] {
        let why = refused(&mut s, command, params.clone());
        assert!(why.contains(refusal), "{command}: {why}");
        assert_eq!(run(&mut s, "cam.data", json!({})), before, "{command}");
        if !command.starts_with("cam.tool") && !["cam.op.manual", "cam.op.edit"].contains(&command) {
            let why = crate::cmd::manufacture_preview(&s, command, &params).err().unwrap_or_default();
            assert!(why.contains(refusal), "{command}'s preview: {why}");
        }
    }
    assert!(crate::cmd::manufacture_rims(&s, &on("chamfer", json!({}))).is_err_and(|why| why.contains(refusal)));
    // The lists have both, each with what calls it and with its own operations.
    let rows = run(&mut s, "cam.tool.list", json!({"search": "t5"}));
    let of = |row: &Value| (row["reference"].as_u64(), row["name"].as_str().unwrap().to_string(), row["operations"].as_u64());
    let listed: Vec<_> = rows["tools"].as_array().unwrap().iter().map(of).collect();
    assert_eq!(listed, [(Some(chamfer), "Chamfer mill".into(), Some(0)), (Some(spot), "Spot drill".into(), Some(1))]);
    let offered: Vec<_> = crate::cmd::manufacture_tools(&s.doc, "drill").into_iter().map(|t| (t.reference, t.number)).collect();
    assert_eq!(offered, [(3, 3), (100_000, 5), (100_001, 5)]);
    // The operation goes over to the other one by its id. Then that one gets the number of the drill, tool 3, and
    // keeps its id and the operation; the drill gets an id, and the spot drill is found by its number again.
    let has = |s: &mut Session| run(s, "cam.data", json!({}))["data"]["setups"][0]["operations"][0]["tool"].as_u64();
    run(&mut s, "cam.op.edit", json!({"id": id, "tool": chamfer}));
    assert_eq!(has(&mut s), Some(chamfer));
    let mut moved = before["data"]["tools"][1].clone();
    moved["number"] = json!(3);
    let done = run(&mut s, "cam.tool.edit", json!({"number": chamfer, "tool": moved}));
    assert_eq!((done["number"].as_u64(), done["reference"].as_u64(), has(&mut s)), (Some(3), Some(chamfer), Some(chamfer)));
    assert!(done["notes"][0].as_str().unwrap().starts_with("2 tools have the number 3 ("), "{done}");
    run(&mut s, "cam.op.edit", json!({"id": id, "tool": 5}));
    assert_eq!(has(&mut s), Some(spot));
    assert!(refused(&mut s, "cam.op.edit", json!({"id": id, "tool": 3})).contains("2 tools have the number 3"));
    // One undo puts back a number, the ids it took and the operations together.
    s.execute("edit.undo", &json!({})).unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(run(&mut s, "cam.data", json!({})), before);
    // A tool in use keeps its operation with a number that no other has, with no id, and can't be deleted by either.
    let mut s = drilling();
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": drill}));
    let mut renumbered = drill10();
    renumbered["number"] = json!(8);
    let done = run(&mut s, "cam.tool.edit", json!({"number": 3, "tool": renumbered}));
    assert_eq!((done["reference"].as_u64(), has(&mut s), done["notes"].as_array().unwrap().len()), (Some(8), Some(8), 0));
    assert!(refused(&mut s, "cam.tool.delete", json!({"number": 8})).contains("uses tool 8"));
    assert!(!run(&mut s, "cam.data", json!({}))["data"].to_string().contains("\"id\":100"));
}

/// A 10 mm chamfer mill, 90 degrees at its point, as tool 6, with data for aluminium.
fn chamfer10() -> Value {
    json!({
        "number": 6, "name": "10 mm chamfer mill", "kind": "chamfer_mill",
        "geometry": {"diameter": 10.0, "corner_radius": 0.0, "flute_length": 10.0, "shoulder_length": 0.0, "overall_length": 60.0,
                     "shank_diameter": 10.0, "tip_angle": std::f64::consts::FRAC_PI_2, "tip_diameter": 0.0, "thread_pitch": 0.0},
        "flutes": 4, "holder": {"stick_out": 30.0, "segments": []}, "length_offset": 6, "diameter_offset": 6, "coolant": "flood",
        "cutting_data": [{"material": "aluminium", "surface_speed": 100.0, "chip_load": 0.05, "plunge_factor": 0.5, "ramp_factor": 0.5}],
        "overrides": {"rpm": null, "feed": null}
    })
}

/// A base 100 x 80 x 10 with a boss on it that is `taller` than the base's edge and set in `set_in` from it all
/// round, and a chamfer mill of 90 degrees, 20 across and 15 to the top of its flutes, tool 6. In the WCS the edge is
/// at Z -(taller + 1).
fn bossed(set_in: f64, taller: f64) -> Session {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
    boxed(&mut s, [set_in, set_in, 5.0], [100.0 - 2.0 * set_in, 80.0 - 2.0 * set_in, 5.0 + taller], "join");
    run(&mut s, "cam.tool.create", json!({"tool": chamfer20()}));
    run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
    s
}

fn chamfer20() -> Value {
    let mut tool = chamfer10();
    for (key, value) in [("diameter", 20.0), ("shank_diameter", 20.0), ("flute_length", 15.0), ("overall_length", 100.0)] {
        tool["geometry"][key] = json!(value);
    }
    tool["holder"] = json!({"stick_out": 60.0, "segments": []});
    tool
}

/// A chamfer 0.5 wide with the tip 0.5 below it: of 90 degrees, its axis goes 0.5 from the wall and its tip 1 below
/// the edge, so that `up` above the edge it is `up + 1` from its axis to its side, 10 at the most.
fn half_wide(more: Value) -> Value {
    let mut chamfer = json!({"width": 0.5, "tip_below": 0.5});
    chamfer.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    json!({"setup": "setup-1", "tool": 6, "chamfer": chamfer})
}

const TALLER: &str = "hits what stands taller than the edge";

/// Whether making `params` warns that the tool hits something taller: the same in its form, its toolpath, the
/// program and the sheet, each once or not at all.
fn warned_of_taller(s: &mut Session, params: &Value, what: &str) -> bool {
    let warnings = crate::cmd::manufacture_preview(s, "cam.op.chamfer", params).unwrap_or_else(|why| panic!("{what}: {why}")).warnings;
    let found: Vec<_> = warnings.iter().filter(|w| w.text.contains(TALLER)).collect();
    assert!(found.len() <= 1 && found.iter().all(|w| w.about == About::Tool), "{what}: {warnings:?}");
    let id = run(s, "cam.op.chamfer", params.clone())["id"].clone();
    for notes in notes_everywhere(s, &id) {
        assert_eq!(notes.matches(TALLER).count(), found.len(), "{what}: {notes}");
    }
    run(s, "cam.op.delete", json!({"id": id}));
    found.len() == 1
}

#[test]
fn a_chamfer_that_hits_something_taller_than_its_edge_is_warned_of_everywhere_and_refused_nowhere() {
    // The boss is 25 taller, where the tool is 10 from its axis to its side: that is 0.5 and what it is set in from its
    // edge. Whichever way the edge is named.
    for (set_in, hits) in [(3.0, true), (5.0, true), (8.0, true), (9.4, true), (9.6, false), (12.0, false)] {
        let mut s = bossed(set_in, 25.0);
        let top = -26.0;
        for (way, params) in [
            ("picked on the model", half_wide(json!({"edges": "chains", "chains": [[50, 0, 10]]}))),
            ("outside", half_wide(json!({"edges": "outside", "top": top}))),
            ("all", half_wide(json!({"edges": "all", "top": top}))),
            ("picked", half_wide(json!({"edges": "picked", "outside": true, "top": top}))),
            ("by its heights", {
                let mut params = half_wide(json!({"edges": "outside"}));
                params["heights"] = json!({"top": {"from": "z", "offset": top}});
                params
            }),
        ] {
            assert_eq!(warned_of_taller(&mut s, &params, &format!("set in {set_in}, {way}")), hits, "set in {set_in}, {way}");
        }
        // At the part's own top nothing is taller.
        assert!(!warned_of_taller(&mut s, &half_wide(json!({})), "the part's top"));
    }
    // It is as wide as it is at the top of what it passes: 4 beside a boss 3 taller, and 1.5 beside one of 0.5.
    for (taller, needs) in [(3.0, 4.0), (0.5, 1.5), (8.5, 9.5), (9.5, 10.0)] {
        for (more, hits) in [(-0.1, true), (0.1, false)] {
            let mut s = bossed(needs - 0.5 + more, taller);
            let params = half_wide(json!({"edges": "chains", "chains": [[50, 0, 10]]}));
            assert_eq!(warned_of_taller(&mut s, &params, "low"), hits, "{taller} taller, {more} from {needs}");
        }
    }
}

#[test]
fn a_chamfers_shank_and_holder_are_kept_from_what_is_taller_and_so_is_its_whole_width_across_the_air() {
    let params = half_wide(json!({"edges": "chains", "chains": [[50, 0, 10]]}));
    // A shank 26 across from the top of the flutes, 15 above the tip and so 14 above the edge, and a holder 40 across
    // from 20 above the tip: what is taller than where they begin has to be as far as they are wide.
    for (taller, shank, holder, needs) in
        [(13.0, 26.0, None, 10.0), (25.0, 26.0, None, 13.0), (18.0, 20.0, Some(20.0), 10.0), (25.0, 20.0, Some(20.0), 20.0)]
    {
        for (more, hits) in [(-0.1, true), (0.1, false)] {
            let mut s = bossed(needs - 0.5 + more, taller);
            let mut tool = chamfer20();
            tool["geometry"]["shank_diameter"] = json!(shank);
            if let Some(stick_out) = holder {
                tool["holder"] = json!({"stick_out": stick_out, "segments": [{"length": 30.0, "lower_diameter": 40.0, "upper_diameter": 40.0}]});
            }
            run(&mut s, "cam.tool.edit", json!({"number": 6, "tool": tool}));
            assert_eq!(warned_of_taller(&mut s, &params, "shank"), hits, "{taller} taller, shank {shank}, holder {holder:?}, {more}");
        }
    }
    // A boss 30 x 30 up to Z 15 of the model on a plate, and a wall up to 40 `gap` across from it: the tool goes 0.5
    // from the boss. Up to 5.5 it was refused already, as the tool and its arcs do not fit between them.
    for (gap, hits) in [(8.0, true), (9.0, true), (10.4, true), (14.0, false)] {
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({"length": 120, "width": 60, "height": 5, "corner": [0, 0, 0], "body_name": "Plate"}));
        boxed(&mut s, [15.0, 15.0, 0.0], [30.0, 30.0, 15.0], "join");
        boxed(&mut s, [45.0 + gap, 0.0, 0.0], [20.0, 60.0, 40.0], "join");
        run(&mut s, "cam.tool.create", json!({"tool": chamfer20()}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        let params = half_wide(json!({"edges": "chains", "chains": [[30, 15, 15]]}));
        assert_eq!(warned_of_taller(&mut s, &params, "across"), hits, "a gap of {gap}");
    }
}

/// A base 100 x 80 x 10 with a boss 25 taller in its middle, `set_in` from its two long edges: round, or a cone that
/// is 30 narrower at its top.
fn round_bossed(set_in: f64, cone: bool) -> Session {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
    let across = 80.0 - 2.0 * set_in;
    let mut params = json!({"diameter": across, "height": 25, "base": [50, 40, 10], "operation": "join", "targets": ["Plate"]});
    if cone {
        params["top_diameter"] = json!(across - 30.0);
    }
    run(&mut s, if cone { "solid.cone" } else { "solid.cylinder" }, params);
    run(&mut s, "cam.tool.create", json!({"tool": chamfer20()}));
    run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
    s
}

/// What the form of a chamfer says of something taller.
fn taller_in_its_form(s: &Session, params: &Value) -> Option<String> {
    let warnings = crate::cmd::manufacture_preview(s, "cam.op.chamfer", params).unwrap_or_else(|why| panic!("{params}: {why}")).warnings;
    assert!(!warnings.iter().any(|w| w.text.contains("could not be looked at")), "{params}: {warnings:?}");
    warnings.into_iter().map(|w| w.text).find(|text| text.contains("what stands taller than the edge"))
}

#[test]
fn a_chamfer_is_warned_of_for_what_is_taller_where_the_simulation_finds_it_cut() {
    // The simulation works by heights over a grid, and knows nothing of the warning: they have to say the same. (It
    // takes long with a cone, on a fine grid.)
    let params = half_wide(json!({"edges": "chains", "chains": [[50, 0, 10]]}));
    for (kind, set_in, taller, cell) in [
        ("square", 3.0, 25.0, 0.25),
        ("square", 5.0, 25.0, 0.25),
        ("square", 8.0, 25.0, 0.25),
        ("square", 12.0, 25.0, 0.25),
        ("square", 3.0, 6.0, 0.25),
        ("square", 3.0, 1.0, 0.25),
        ("rounded", 5.0, 25.0, 0.5),
        ("rounded", 12.0, 25.0, 0.5),
        ("round", 8.0, 25.0, 0.25),
        ("cone", 2.0, 25.0, 1.0),
        ("cone", 14.0, 25.0, 1.0),
    ] {
        let what = format!("{kind}, set in {set_in}, {taller} taller");
        let mut s = if kind == "square" || kind == "rounded" { bossed(set_in, taller) } else { round_bossed(set_in, kind == "cone") };
        if kind == "rounded" {
            let (z, far) = (10.0 + taller, 100.0 - set_in);
            let edges = json!([[50.0, set_in, z], [50.0, 80.0 - set_in, z], [set_in, 40.0, z], [far, 40.0, z]]);
            run(&mut s, "solid.fillet", json!({"radius": 3, "edges": edges}));
        }
        let warned = taller_in_its_form(&s, &params).is_some();
        run(&mut s, "cam.op.chamfer", params.clone());
        let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": cell}));
        assert_eq!(warned, sim["gouge_count"].as_u64() > Some(0), "{what}: {}", sim["gouges"]);
    }
}

#[test]
fn all_of_a_chamfers_way_and_all_that_is_taller_beside_it_are_looked_at() {
    let along = |picks: Value| half_wide(json!({"edges": "chains", "chains": picks}));
    // A boss 30 x 30 with a wall 25 taller all round it, `gap` away. Along the boss the tool's axis is 0.5 from it, which
    // needs a gap of 10.5; where its arcs on to it and off it begin and end it is 2 further out, and that needs 12.5.
    // (The simulation leaves out what is within 0.75 of a cell of the tool's edge, 0.19 here, and can't see the 0.1
    // that is missing at 12.4: 0015.)
    for (gap, hits) in [(9.0, true), (11.0, true), (12.4, true), (12.6, false)] {
        let mut s = Session::default();
        let (size, inside) = (70.0 + 2.0 * gap, 30.0 + 2.0 * gap);
        run(&mut s, "solid.box", json!({"length": size, "width": size, "height": 40, "corner": [0, 0, 0], "body_name": "Plate"}));
        boxed(&mut s, [20.0, 20.0, 5.0], [inside, inside, 50.0], "cut");
        boxed(&mut s, [20.0 + gap, 20.0 + gap, 0.0], [30.0, 30.0, 15.0], "join");
        run(&mut s, "cam.tool.create", json!({"tool": chamfer20()}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        let params = along(json!([[35.0 + gap, 20.0 + gap, 15.0]]));
        assert_eq!(taller_in_its_form(&s, &params).is_some(), hits, "a gap of {gap}");
        let id = run(&mut s, "cam.op.chamfer", params)["id"].clone();
        let made = run(&mut s, "cam.op.toolpath", json!({"id": id}));
        assert_eq!(made["numbers"]["leads"], json!([2.0]));
        let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.25}));
        let seen = hits && gap < 12.5 - 0.19;
        assert_eq!(sim["gouge_count"].as_u64() > Some(0), seen, "a gap of {gap}: {}", sim["gouges"]);
    }
    // A boss in two steps, 3 taller than the edge and then 25: 4 is needed beside the first and 10 beside the second,
    // and there is 0.5 more than each is set in. The one that misses the most is named.
    for (low, tall, needs) in [(4.0, 8.0, Some("needs 10.000 mm")), (3.0, 12.0, Some("needs 4.000 mm")), (4.0, 10.0, None)] {
        let mut s = bossed(low, 3.0);
        boxed(&mut s, [tall, tall, 10.0], [100.0 - 2.0 * tall, 80.0 - 2.0 * tall, 25.0], "join");
        let said = taller_in_its_form(&s, &along(json!([[50, 0, 10]])));
        assert_eq!(said.is_some(), needs.is_some(), "{low} and {tall}: {said:?}");
        assert!(needs.is_none_or(|needs| said.as_deref().is_some_and(|said| said.contains(needs))), "{low} and {tall}: {said:?}");
    }
    // The boss's own top edge, where nothing is taller, and the base's, whichever is picked first. The way round the
    // one is not taken for the way round the other.
    for (set_in, hits) in [(5.0, true), (12.0, false)] {
        let s = bossed(set_in, 25.0);
        let (top, base) = (json!([50.0, set_in, 35.0]), json!([50.0, 0.0, 10.0]));
        for picks in [json!([top, base]), json!([base, top])] {
            let said = taller_in_its_form(&s, &along(picks.clone()));
            assert_eq!(said.is_some(), hits, "{picks}: {said:?}");
            assert!(said.is_none_or(|said| said.contains("taller than the edge (Z -26.000 mm)")), "{picks}");
        }
    }
    // Another body of the setup, 25 taller and `gap` beside the one whose edge it is.
    for (gap, hits) in [(8.0, true), (14.0, false)] {
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
        run(&mut s, "solid.box", json!({"length": 20, "width": 80, "height": 35, "corner": [100.0 + gap, 0, 0], "body_name": "Post"}));
        run(&mut s, "cam.tool.create", json!({"tool": chamfer20()}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        assert_eq!(taller_in_its_form(&s, &along(json!([[50, 0, 10]]))).is_some(), hits, "a body {gap} away");
    }
}

/// A base 100 x 80 x 10 and on it a boss `taller` than its top, from Y 40 of the model on, with `tool` (6) and a setup
/// whose WCS is in the middle of both.
fn walled(taller: f64, tool: &Value) -> Session {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
    boxed(&mut s, [20.0, 40.0, 5.0], [60.0, 40.0, 5.0 + taller], "join");
    run(&mut s, "cam.tool.create", json!({"tool": tool}));
    run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
    s
}

/// Whether making `params` warns in these words, of the tool: the same in its form, its toolpath, the program and the
/// sheet, each once or not at all.
fn warned_in(s: &mut Session, command: &str, params: &Value, words: &str, what: &str) -> bool {
    let warnings = crate::cmd::manufacture_preview(s, command, params).unwrap_or_else(|why| panic!("{what}: {why}")).warnings;
    assert!(!warnings.iter().any(|w| w.text.contains("could not be looked at")), "{what}: {warnings:?}");
    let found: Vec<_> = warnings.iter().filter(|w| w.text.contains(words)).collect();
    assert!(found.len() <= 1 && found.iter().all(|w| w.about == About::Tool), "{what}: {warnings:?}");
    let id = run(s, command, params.clone())["id"].clone();
    for notes in notes_everywhere(s, &id) {
        assert_eq!(notes.matches(words).count(), found.len(), "{what}: {notes}");
    }
    run(s, "cam.op.delete", json!({"id": id}));
    found.len() == 1
}

/// `chamfer20()` with a shank this wide from the top of its flutes, 15 above its tip.
fn with_shank(wide: f64) -> Value {
    let mut tool = chamfer20();
    tool["geometry"]["shank_diameter"] = json!(wide);
    tool
}

#[test]
fn an_engraving_that_hits_something_taller_is_warned_of_everywhere_and_refused_nowhere() {
    let words = "hits what stands taller than the surface";
    // 0.2 deep: `up` above the surface the tool is `up + 0.2` from its axis to its side, 10 at the most; and where its
    // shank is 26 across, 13 from 14.8 up.
    for (taller, shank, needs) in [(25.0, 20.0, 10.0), (3.0, 20.0, 3.2), (25.0, 26.0, 13.0), (14.0, 26.0, 10.0)] {
        for (more, hits) in [(-0.1, true), (0.1, false)] {
            let mut s = walled(taller, &with_shank(shank));
            run(&mut s, "sketch.create", json!({"plane": "XY", "offset": 10}));
            run(&mut s, "sketch.line", json!({"points": [[30, 40.0 - needs - more], [70, 40.0 - needs - more]]}));
            run(&mut s, "sketch.finish", json!({}));
            let sketch = crate::cmd::manufacture_sketches(&s, "setup-1").unwrap()[0].name.clone();
            let params = json!({"setup": "setup-1", "tool": 6, "engrave": {"sketch": sketch, "depth": 0.2}});
            let what = format!("{taller} taller, a shank of {shank}, {more} from {needs}");
            assert_eq!(warned_in(&mut s, "cam.op.engrave", &params, words, &what), hits, "{what}");
        }
    }
    // On the boss itself nothing is taller; and the simulation finds the cut into the boss where it is warned of.
    for (y, offset, hits) in [(35.0, 10.0, true), (28.0, 10.0, false), (60.0, 35.0, false)] {
        let mut s = walled(25.0, &chamfer20());
        run(&mut s, "sketch.create", json!({"plane": "XY", "offset": offset}));
        run(&mut s, "sketch.line", json!({"points": [[30, y], [70, y]]}));
        run(&mut s, "sketch.finish", json!({}));
        let sketch = crate::cmd::manufacture_sketches(&s, "setup-1").unwrap()[0].name.clone();
        let params = json!({"setup": "setup-1", "tool": 6, "engrave": {"sketch": sketch, "depth": 0.2}});
        assert_eq!(warned_in(&mut s, "cam.op.engrave", &params, words, "engraved"), hits, "at Y {y}");
        run(&mut s, "cam.op.engrave", params);
        let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.25}));
        assert_eq!(sim["gouge_count"].as_u64() > Some(0), hits, "at Y {y}: {}", sim["gouges"]);
    }
}

#[test]
fn a_drill_that_hits_something_taller_is_warned_of_everywhere_and_refused_nowhere() {
    let words = "hits what stands taller than the top of its hole";
    let drill = json!({"type": "drill", "dwell": 0});
    // A drill of 10, its holder 40 across from 30 above its tip.
    let mut long = with_shank(10.0);
    long["kind"] = json!("drill");
    long["geometry"]["diameter"] = json!(10.0);
    long["geometry"]["tip_angle"] = json!(118.0_f64.to_radians());
    long["geometry"]["flute_length"] = json!(28.0);
    long["holder"] = json!({"stick_out": 30.0, "segments": [{"length": 30.0, "lower_diameter": 40.0, "upper_diameter": 40.0}]});
    for (what, tool, depth, to, taller, needs) in [
        // A spot drilled 1 deep with the 20 mm chamfer mill: `up + 1` from its axis to its side, and 10 at the most.
        ("a spot", chamfer20(), 1.0, "tip", 25.0, 10.0),
        ("a spot beside something low", chamfer20(), 1.0, "tip", 3.0, 4.0),
        ("a spot with a wide shank", with_shank(26.0), 1.0, "tip", 25.0, 13.0),
        // To its full diameter, 10 above its tip, it is 10 at the top of its hole already.
        ("a spot to its full diameter", chamfer20(), 1.0, "full_diameter", 3.0, 10.0),
        // The holder begins 20 above the top of a hole 10 deep.
        ("a holder", long.clone(), 10.0, "tip", 25.0, 20.0),
        ("a holder above it", long, 10.0, "tip", 19.0, 5.0),
    ] {
        for (more, hits) in [(-0.1, true), (0.1, false)] {
            let mut s = walled(taller, &tool);
            let away = needs + more;
            // As a point picked on the base's top, and as one typed in the WCS, which is 1 above the boss's top.
            for (way, holes) in
                [("picked", json!({"points": [[50.0, 40.0 - away, 10.0]]})), ("typed", json!({"holes": [[0.0, -away]], "top": -1.0 - taller}))]
            {
                let mut params = json!({"depth": depth, "depth_to": to, "cycle": drill});
                params.as_object_mut().unwrap().extend(holes.as_object().unwrap().clone());
                let params = json!({"setup": "setup-1", "tool": 6, "drill": params});
                let what = format!("{what}, {way}, {more} from {needs}");
                assert_eq!(warned_in(&mut s, "cam.op.drill", &params, words, &what), hits, "{what}");
            }
            // On top of the boss nothing is taller.
            let on_top = json!({"setup": "setup-1", "tool": 6, "drill": {"points": [[50.0, 60.0, 10.0 + taller]], "depth": depth, "depth_to": "tip", "cycle": drill}});
            assert!(!warned_in(&mut s, "cam.op.drill", &on_top, words, "on top"));
        }
    }
    // Of several holes the one with the least room is named, and one hole that hits is enough.
    let mut s = walled(25.0, &chamfer20());
    let both = json!({"points": [[50.0, 20.0, 10.0], [50.0, 33.0, 10.0], [50.0, 60.0, 35.0], [50.0, 35.0, 10.0]], "depth": 1.0, "depth_to": "tip", "cycle": drill});
    let params = json!({"setup": "setup-1", "tool": 6, "drill": both});
    let warnings = crate::cmd::manufacture_preview(&s, "cam.op.drill", &params).unwrap().warnings;
    let found: Vec<_> = warnings.iter().filter(|w| w.text.contains(words)).collect();
    assert!(found.len() == 1 && found[0].text.contains("its axis is 5.000 mm from it"), "{warnings:?}");
    assert!(warned_in(&mut s, "cam.op.drill", &params, words, "several"));
}

#[test]
fn each_hole_is_looked_at_from_its_own_top_whichever_is_drilled_first() {
    // On top of the boss nothing is taller; on the base, 20 from the boss there is room, and 5 from it there is not.
    let (on_top, far, near) = ([50.0, 60.0, 35.0], [50.0, 20.0, 10.0], [50.0, 35.0, 10.0]);
    for (points, hits) in [([on_top, far], false), ([far, on_top], false), ([on_top, near], true), ([near, on_top], true)] {
        let mut s = walled(25.0, &chamfer20());
        let drill = json!({"points": points, "depth": 1.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
        let params = json!({"setup": "setup-1", "tool": 6, "drill": drill});
        let what = format!("{points:?}");
        assert_eq!(warned_in(&mut s, "cam.op.drill", &params, "what stands taller", &what), hits, "{what}");
    }
}

/// A 10 mm end mill (6) with a shank `shank` across from the top of its flutes, 15 above its tip, and a holder `across`
/// across from `stick_out` above it.
fn held(shank: f64, stick_out: f64, across: f64) -> Value {
    let mut tool = mill10();
    (tool["number"], tool["length_offset"], tool["diameter_offset"]) = (json!(6), json!(6), json!(6));
    (tool["geometry"]["flute_length"], tool["geometry"]["shoulder_length"]) = (json!(15.0), json!(0.0));
    (tool["geometry"]["shank_diameter"], tool["geometry"]["overall_length"]) = (json!(shank), json!(150.0));
    tool["holder"] = json!({"stick_out": stick_out, "segments": [{"length": 40.0, "lower_diameter": across, "upper_diameter": across}]});
    tool
}

#[test]
fn a_shank_or_a_holder_that_hits_the_part_beside_a_pocket_is_warned_of_everywhere_and_refused_nowhere() {
    // A base 100 x 80 x 10 and a wall on it from Y 70 on, 60 taller. A pocket 40 x 20 and 4 deep in the base goes up to
    // Y 60, and so the axis of a 10 mm tool in it up to Y 55, 15 from the wall. (What the simulation says of a shank or a
    // holder may be of stock that is not cut. This is of the part itself, and does not know the stock.)
    let words = "its shank or holder hits the part";
    for (what, tool, hits) in [
        ("a wide holder", held(10.0, 20.0, 60.0), true),
        ("a holder just too wide", held(10.0, 20.0, 30.2), true),
        ("a holder just narrow enough", held(10.0, 20.0, 29.8), false),
        // Its tip is 4 below the base: the holder begins as high as the wall's top with a stick-out of 64.
        ("a wide holder just below the wall's top", held(10.0, 63.9, 60.0), true),
        ("a wide holder just above the wall's top", held(10.0, 64.1, 60.0), false),
        ("a shank just too wide", held(30.2, 100.0, 60.0), true),
        ("a shank just narrow enough", held(29.8, 100.0, 60.0), false),
        // As wide as the cutter, and beside the pocket's own walls, which are lower than the flutes' top.
        ("a shank as wide as the cutter", held(10.0, 100.0, 60.0), false),
    ] {
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
        boxed(&mut s, [0.0, 70.0, 5.0], [100.0, 10.0, 65.0], "join");
        boxed(&mut s, [30.0, 40.0, 6.0], [40.0, 20.0, 20.0], "cut");
        run(&mut s, "cam.tool.create", json!({"tool": tool}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        // The WCS is in the middle of the stock's top, 1 above the wall's.
        let params = json!({"setup": "setup-1", "tool": 6, "pocket": {"pockets": [[0, 10]], "top": -61.0}});
        assert_eq!(warned_in(&mut s, "cam.op.pocket", &params, words, what), hits, "{what}");
    }
}

/// A base 100 x 80, `thick` thick, with its top at Z 10 of the model, and on it a wall `taller` than that from Y 70 on.
fn beside_a_wall(thick: f64, taller: f64) -> Session {
    let mut s = Session::default();
    let base = json!({"length": 100, "width": 80, "height": thick, "corner": [0, 0, 10.0 - thick], "body_name": "Plate"});
    run(&mut s, "solid.box", base);
    boxed(&mut s, [0.0, 70.0, 5.0], [100.0, 10.0, 5.0 + taller], "join");
    s
}

#[test]
fn each_operation_whose_cutter_is_meant_to_touch_the_part_looks_at_its_shank_and_holder() {
    let words = "its shank or holder hits the part";
    // The wall is 60 taller than the base, whose top is at Z -61. How near the tool's axis gets to it, at Y 70:
    // - a round hole of 20 about Y 50 and 6 deep is bored with the axis 5 from its middle: 15;
    // - round the outside of the base it goes 5 outside, at Y 85, where a block as tall as the wall stands up to Y 70
    //   in place of it: 15 (round a boss beside a wall is refused, whatever the tool);
    // - along the middle of a slot of 10 at Y 55, with a tool as wide: 15;
    // - round a hole about Y 50 for M10 x 1.5 it goes 1.5 from its middle: 18.5.
    for (what, room) in [("bore", 15.0), ("contour", 15.0), ("slot", 15.0), ("thread", 18.5)] {
        for (more, hits) in [(0.1, true), (-0.1, false)] {
            let mut s = if what == "contour" { Session::default() } else { beside_a_wall(10.0, 60.0) };
            let holder = json!({"length": 40.0, "lower_diameter": 2.0 * (room + more), "upper_diameter": 2.0 * (room + more)});
            let mut tool = held(10.0, 20.0, 30.0);
            if what == "thread" {
                tool = thread_mill();
            }
            tool["holder"]["segments"] = json!([holder]);
            let cut = |s: &mut Session, diameter: f64, from: f64| {
                let hole = json!({"diameter": diameter, "height": 30, "base": [50, 50, from], "operation": "cut", "targets": ["Plate"]});
                run(s, "solid.cylinder", hole);
            };
            let (command, number, op, strategy) = match what {
                "bore" => {
                    cut(&mut s, 20.0, 4.0);
                    ("cam.op.bore", 6, "contour", json!({"side": "inside", "openings": [[0, 10]], "top": -61.0}))
                }
                "contour" => {
                    run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
                    boxed(&mut s, [40.0, 50.0, 5.0], [20.0, 20.0, 65.0], "join");
                    ("cam.op.contour", 6, "contour", json!({"top": -61.0, "bottom": -65.0}))
                }
                "slot" => {
                    run(&mut s, "sketch.create", json!({"plane": "XY", "offset": 10}));
                    run(&mut s, "sketch.slot.center_to_center", json!({"p0": [30, 55], "p1": [70, 55], "width": 10}));
                    run(&mut s, "sketch.finish", json!({}));
                    run(&mut s, "solid.extrude", json!({"distance": 4, "direction": "negative", "operation": "cut", "profiles": "all"}));
                    ("cam.op.slot", 6, "slot", json!({"slots": [[0, 15]], "top": -61.0}))
                }
                _ => {
                    cut(&mut s, 8.376, -5.0);
                    ("cam.op.thread", 8, "thread", json!({"holes": [[0, 10]], "diameter": 10, "depth": 6, "top": -61.0}))
                }
            };
            run(&mut s, "cam.tool.create", json!({"tool": tool}));
            run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
            let mut params = json!({"setup": "setup-1", "tool": number});
            params[op] = strategy;
            let said = format!("{what}, {more} from {room}");
            let warnings = crate::cmd::manufacture_preview(&s, command, &params).unwrap_or_else(|why| panic!("{said}: {why}")).warnings;
            assert_eq!(warned_in(&mut s, command, &params, words, &said), hits, "{said}: {warnings:?}");
        }
    }
    // The part's own top faced: nothing is taller, however wide the holder is.
    let mut s = beside_a_wall(10.0, 60.0);
    run(&mut s, "cam.tool.create", json!({"tool": held(10.0, 20.0, 200.0)}));
    run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
    assert!(!warned_in(&mut s, "cam.op.face", &json!({"setup": "setup-1", "tool": 6}), "its shank or holder", "faced"));
}

#[test]
fn a_holder_is_looked_at_as_low_as_the_tool_gets_and_not_only_at_its_first_level() {
    // A wall 10 taller than the base, beside a pocket that is cut in levels. The holder begins 20 above the tip, and so
    // comes down past the wall's top where the pocket is more than 10 deep: at its last level alone.
    for (deep, hits) in [(9.9, false), (10.1, true), (19.0, true)] {
        let mut s = beside_a_wall(30.0, 10.0);
        boxed(&mut s, [30.0, 40.0, 10.0 - deep], [40.0, 20.0, 20.0], "cut");
        run(&mut s, "cam.tool.create", json!({"tool": held(10.0, 20.0, 60.0)}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        let params = json!({"setup": "setup-1", "tool": 6, "pocket": {"pockets": [[0, 10]], "top": -11.0, "stepdown": 3.0}});
        let what = format!("{deep} deep");
        assert_eq!(warned_in(&mut s, "cam.op.pocket", &params, "its shank or holder hits the part", &what), hits, "{what}");
        let warnings = crate::cmd::manufacture_preview(&s, "cam.op.pocket", &params).unwrap().warnings;
        let tip = format!("with its tip at Z {:.3} mm", -11.0 - deep);
        assert_eq!(warnings.iter().filter(|warning| warning.text.contains(&tip)).count(), usize::from(hits), "{tip}: {warnings:?}");
    }
}

/// A base 100 x 80 x 10 with a wall on it across its middle, from Y 35 to 45 of the model and 60 taller: in the WCS the
/// base's top is at Z -61 and the wall's at Z -1.
fn with_a_wall_between() -> Session {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
    boxed(&mut s, [0.0, 35.0, 5.0], [100.0, 10.0, 65.0], "join");
    s
}

#[test]
fn a_tool_that_hits_the_part_on_its_way_across_is_warned_of_everywhere_and_refused_nowhere() {
    let words = "hits the part on its way across at the rapid rate";
    let at = |z: f64| json!({"from": "z", "offset": z});
    // Two holes, one on each side of the wall, and two pockets. The way between them is at the retract height: over the
    // wall, through it, and from the first side to the first side alone.
    let drill = |holes: Value| json!({"holes": holes, "top": -61.0, "depth": 3.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
    for (what, retract, command, op, strategy, hits) in [
        ("holes, over the wall", 2.0, "cam.op.drill", "drill", drill(json!([[-20, -25], [-20, 25]])), false),
        ("holes, through the wall", -55.0, "cam.op.drill", "drill", drill(json!([[-20, -25], [-20, 25]])), true),
        ("holes, all on one side", -55.0, "cam.op.drill", "drill", drill(json!([[-20, -25], [20, -25]])), false),
        ("pockets, over the wall", 2.0, "cam.op.pocket", "pocket", json!({"pockets": [[0, -25], [0, 25]], "top": -61.0}), false),
        ("pockets, through the wall", -55.0, "cam.op.pocket", "pocket", json!({"pockets": [[0, -25], [0, 25]], "top": -61.0}), true),
    ] {
        let mut s = with_a_wall_between();
        for y in [10.0, 60.0] {
            boxed(&mut s, [40.0, y, 6.0], [20.0, 10.0, 20.0], "cut");
        }
        // As narrow as its cutter all the way up.
        let mut tool = held(6.0, 110.0, 6.0);
        tool["geometry"]["diameter"] = json!(6.0);
        tool["holder"]["segments"] = json!([]);
        run(&mut s, "cam.tool.create", json!({"tool": tool}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        let mut params = json!({"setup": "setup-1", "tool": 6, "heights": {"retract": at(retract), "clearance": at(10.0)}});
        params[op] = strategy;
        assert_eq!(warned_in(&mut s, command, &params, words, what), hits, "{what}");
    }
    // Along the wall, between two holes `away` from it, with the tip at Z -55: what is needed is what the tool is wide up
    // to the wall's top, 54 higher. A drill of 10 whose holder is 40 across from 30 above its tip: 20.
    for (what, across, needs) in [("a holder", 40.0, 20.0), ("a narrow holder", 12.0, 6.0)] {
        for (more, hits) in [(-0.1, true), (0.1, false)] {
            let mut s = with_a_wall_between();
            let mut tool = held(10.0, 30.0, across);
            tool["geometry"]["flute_length"] = json!(28.0);
            run(&mut s, "cam.tool.create", json!({"tool": tool}));
            run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
            let y = -5.0 - needs - more;
            let mut params = json!({"setup": "setup-1", "tool": 6, "heights": {"retract": at(-55.0), "clearance": at(10.0)}});
            params["drill"] = drill(json!([[-20, y], [20, y]]));
            let what = format!("{what}, {more} from {needs}");
            assert_eq!(warned_in(&mut s, "cam.op.drill", &params, words, &what), hits, "{what}");
        }
    }
}

/// A 6 mm tool as narrow as its cutter all the way up, as tool `number`.
fn narrow(number: u32) -> Value {
    let mut tool = held(6.0, 110.0, 6.0);
    tool["number"] = json!(number);
    tool["geometry"]["diameter"] = json!(6.0);
    tool["holder"]["segments"] = json!([]);
    tool
}

#[test]
fn a_way_across_in_two_axes_may_be_anywhere_in_the_box_between_its_ends() {
    let (line, bend) = ("hits the part on its way across at the rapid rate", "may hit the part on its way across at the rapid rate");
    let at = |z: f64| json!({"from": "z", "offset": z});
    // Between holes at (-40, -30) and (40, 30), with a tool of 6: a boss 60 taller on the line, in the box far from the
    // line, beside the box by 3 and a little less or more, and in the box of a way that goes along X alone.
    let diagonal = json!([[-40, -30], [40, 30]]);
    for (what, corner, size, holes, hits, may) in [
        ("on the line", [45.0, 35.0], [10.0, 10.0], &diagonal, true, false),
        ("in the box", [75.0, 15.0], [5.0, 5.0], &diagonal, false, true),
        ("beside the box by 2.9", [92.9, 20.0], [5.0, 10.0], &diagonal, false, true),
        ("beside the box by 3.1", [93.1, 20.0], [5.0, 10.0], &diagonal, false, false),
        ("beside a way along X", [75.0, 15.0], [5.0, 5.0], &json!([[-40, -30], [40, -30]]), false, false),
    ] {
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
        boxed(&mut s, [corner[0], corner[1], 5.0], [size[0], size[1], 65.0], "join");
        run(&mut s, "cam.tool.create", json!({"tool": narrow(6)}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        let drill = json!({"holes": holes, "top": -61.0, "depth": 3.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
        let params = json!({"setup": "setup-1", "tool": 6, "heights": {"retract": at(-55.0), "clearance": at(10.0)}, "drill": drill});
        assert_eq!(warned_in(&mut s, "cam.op.drill", &params, line, what), hits, "{what}");
        assert_eq!(warned_in(&mut s, "cam.op.drill", &params, bend, what), may, "{what}");
    }
}

#[test]
fn the_way_from_one_operation_to_the_next_is_looked_at_as_the_machine_goes_it() {
    let words = "hits the part on its way across at the rapid rate";
    let at = |z: f64| json!({"from": "z", "offset": z});
    // A hole on each side of the wall, each an operation that ends and starts at its clearance height, through the wall
    // or over it. With the number in the spindle the tool goes straight from one to the other. After a change of tool
    // the Haas and the Fanuc post go home, across and then down, and the generic one comes straight from where it was.
    for (what, number, clearance, sheet, haas, fanuc, generic) in [
        ("the same tool", None, -50.0, 1, 1, 1, 1),
        ("another tool of its number", Some(6), -50.0, 1, 1, 1, 1),
        ("a change of tool", Some(7), -50.0, 0, 0, 0, 1),
        ("the same tool, over the wall", None, 10.0, 0, 0, 0, 0),
        ("a change of tool, over the wall", Some(7), 10.0, 0, 0, 0, 0),
    ] {
        let mut s = with_a_wall_between();
        run(&mut s, "cam.tool.create", json!({"tool": narrow(6)}));
        if let Some(number) = number {
            run(&mut s, "cam.tool.create", json!({"tool": narrow(number)}));
        }
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        let tools: Vec<u64> = crate::cmd::manufacture_data(&s.doc).unwrap().tools.iter().map(|tool| u64::from(tool.reference())).collect();
        let mut ids = Vec::new();
        for (tool, y) in [(tools[0], -25.0), (tools[tools.len() - 1], 25.0)] {
            let drill = json!({"holes": [[-20.0, y]], "top": -61.0, "depth": 3.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
            let params = json!({"setup": "setup-1", "tool": tool, "heights": {"retract": at(-55.0), "clearance": at(clearance)}, "drill": drill});
            ids.push(run(&mut s, "cam.op.drill", params)["id"].clone());
        }
        let count = |s: &mut Session, command: &str, params: Value| run(s, command, params)["notes"].to_string().matches(words).count();
        for id in &ids {
            assert_eq!(count(&mut s, "cam.op.toolpath", json!({"id": id})), 0, "{what}, alone");
        }
        assert_eq!(count(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"})), sheet, "{what}, the sheet");
        for (post, said) in [("haas_mill", haas), ("fanuc_mill", fanuc), ("rs274", generic)] {
            assert_eq!(count(&mut s, "cam.post", json!({"setup": "setup-1", "post": post})), said, "{what}, {post}");
        }
        // Of the operation that comes there.
        let said = run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}))["notes"].to_string();
        assert_eq!(said.matches(&format!("Drill 2: tool 6 {words}")).count(), sheet, "{what}: {said}");
    }
    // One with another tool between them, and the same one switched off: then there is no change of tool.
    let mut s = with_a_wall_between();
    for number in [6, 7] {
        run(&mut s, "cam.tool.create", json!({"tool": narrow(number)}));
    }
    run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
    for (tool, x, y) in [(6, -20.0, -25.0), (7, 20.0, -25.0), (6, -20.0, 25.0)] {
        let drill = json!({"holes": [[x, y]], "top": -61.0, "depth": 3.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
        let heights = json!({"retract": at(-55.0), "clearance": at(-50.0)});
        run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": tool, "heights": heights, "drill": drill}));
    }
    for (off, hits) in [(false, 0), (true, 1)] {
        run(&mut s, "cam.op.edit", json!({"id": "op-2", "suppressed": off}));
        for (command, params) in [("cam.setup.sheet", json!({"setup": "setup-1"})), ("cam.post", json!({"setup": "setup-1", "post": "haas_mill"}))] {
            let said = run(&mut s, command, params)["notes"].to_string();
            assert_eq!(said.matches(words).count(), hits, "switched off: {off}, {command}: {said}");
        }
    }
}

#[test]
fn a_way_over_what_is_lower_than_the_tip_is_clear_where_another_goes_lower() {
    // A wall at the back, up to Z -1, and a boss in the middle, X -10 to 10 and up to Z -40. The second operation comes
    // across it from the first at its clearance height, 10 over it or 5 lower than it, and goes between its own two
    // holes, beside the boss, at Z -55.
    let at = |z: f64| json!({"from": "z", "offset": z});
    for (clearance, hits) in [(-30.0, 0), (-45.0, 1)] {
        let mut s = beside_a_wall(10.0, 60.0);
        boxed(&mut s, [40.0, 30.0, 5.0], [20.0, 15.0, 26.0], "join");
        run(&mut s, "cam.tool.create", json!({"tool": narrow(6)}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        for holes in [json!([[-30, 0]]), json!([[30, 0], [30, -20]])] {
            let drill = json!({"holes": holes, "top": -61.0, "depth": 3.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
            let heights = json!({"retract": at(-55.0), "clearance": at(clearance)});
            run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 6, "heights": heights, "drill": drill}));
        }
        for (command, params) in [("cam.setup.sheet", json!({"setup": "setup-1"})), ("cam.post", json!({"setup": "setup-1", "post": "haas_mill"}))] {
            let said = run(&mut s, command, params)["notes"].to_string();
            assert_eq!(said.matches("hits the part on its way across").count(), hits, "{clearance}, {command}: {said}");
            assert!(!said.contains("may hit the part") && !said.contains("could not be looked at"), "{clearance}, {command}: {said}");
        }
    }
}

/// A base 100 x 120 x 10 with a cone on it, 30 across at its bottom and 6 at its top, 60 higher, with its middle at
/// (0, 30) in the WCS: `up` over the base it is 15 - 0.2 `up` from its middle to its side. The base's top is at Z -61.
fn with_a_cone() -> Session {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 100, "width": 120, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
    let cone = json!({"diameter": 30, "top_diameter": 6, "height": 60, "base": [50, 90, 10], "operation": "join", "targets": ["Plate"]});
    run(&mut s, "solid.cone", cone);
    s
}

/// A tool `diameter` across whose holder is 20 across from `stick_out` above its tip and 60 across from 20 above that.
fn stepped_holder(diameter: f64, stick_out: f64) -> Value {
    let mut tool = held(diameter, stick_out, 20.0);
    tool["geometry"]["diameter"] = json!(diameter);
    tool["holder"]["segments"] = json!([
        {"length": 20.0, "lower_diameter": 20.0, "upper_diameter": 20.0},
        {"length": 40.0, "lower_diameter": 60.0, "upper_diameter": 60.0}
    ]);
    tool
}

#[test]
fn a_holder_that_is_wider_higher_up_is_looked_at_beside_a_cone_where_it_gets_wider() {
    // 40 above the tip the holder is 30 from its axis to its side. A pocket 4 deep has its tip at Z -65, and so that is
    // at Z -25, 36 over the base, where the cone is 7.8: 37.8 from axis to axis. That height is between two of those the
    // part is read at anyway, and at the next one up, at Z -23, it would be 37.4. It is as well where a deeper pocket far
    // away has the part read from lower down: there the next one up is at Z -21.8, and it would be 37.2.
    for deeper in [false, true] {
        for (away, hits) in [(37.7, true), (38.0, false)] {
            let mut s = with_a_cone();
            boxed(&mut s, [30.0, 75.0 - away, 6.0], [40.0, 20.0, 20.0], "cut");
            let mut pockets = vec![json!([0, 25.0 - away])];
            if deeper {
                boxed(&mut s, [5.0, 5.0, 0.5], [20.0, 20.0, 20.0], "cut");
                pockets.push(json!([-35, -45]));
            }
            run(&mut s, "cam.tool.create", json!({"tool": stepped_holder(10.0, 20.0)}));
            run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
            let params = json!({"setup": "setup-1", "tool": 6, "pocket": {"pockets": pockets, "top": -61.0}});
            let what = format!("{away} away, a deeper one: {deeper}");
            let warnings = crate::cmd::manufacture_preview(&s, "cam.op.pocket", &params).unwrap_or_else(|why| panic!("{what}: {why}")).warnings;
            let said = warned_in(&mut s, "cam.op.pocket", &params, "its shank or holder hits the part", &what);
            assert_eq!(said, hits, "{what}: {warnings:?}");
        }
    }
}

#[test]
fn a_tool_on_its_way_across_is_looked_at_beside_a_cone_where_its_holder_gets_wider() {
    // With its tip at Z -55 the holder is 30 from its axis to its side from 42 above it, at Z -13, 48 over the base, where
    // the cone is 5.4: 35.4 from axis to axis. At the next height that is read anyway, at Z -10, it would be 34.8.
    let at = |z: f64| json!({"from": "z", "offset": z});
    for (away, hits) in [(35.3, true), (35.6, false)] {
        let mut s = with_a_cone();
        run(&mut s, "cam.tool.create", json!({"tool": stepped_holder(6.0, 22.0)}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        let holes = json!([[-20, 30.0 - away], [20, 30.0 - away]]);
        let drill = json!({"holes": holes, "top": -61.0, "depth": 3.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
        let params = json!({"setup": "setup-1", "tool": 6, "heights": {"retract": at(-55.0), "clearance": at(10.0)}, "drill": drill});
        let what = format!("{away} away");
        assert_eq!(warned_in(&mut s, "cam.op.drill", &params, "hits the part on its way across", &what), hits, "{what}");
    }
}

#[test]
fn a_part_far_from_the_origin_is_cut_as_the_same_one_near_it() {
    use crate::cmd::cam_outline::{cut_faces, reaching_past};
    use solidcraft_geom::Seg2Geom as _;
    use solidcraft_geom::prelude::*;
    use solidcraft_kernel::Body;
    use solidcraft_kernel::api::{Plane, Seg2, Vec3};
    // A base with a boss whose top edges are rounded, a ball on a post, a ring that lies on the base, and a lid that
    // reaches out past a post under it.
    let made = |at: Vec3| {
        let mut s = Session::default();
        let on = |x: f64, y: f64, z: f64| json!([at.x + x, at.y + y, at.z + z]);
        run(&mut s, "solid.box", json!({"length": 200, "width": 80, "height": 10, "corner": on(0.0, 0.0, 0.0), "body_name": "Plate"}));
        let join = |s: &mut Session, size: [f64; 3], corner: Value| {
            let size = json!({"length": size[0], "width": size[1], "height": size[2], "corner": corner, "operation": "join", "targets": ["Plate"]});
            run(s, "solid.box", size);
        };
        join(&mut s, [30.0, 30.0, 30.0], on(10.0, 10.0, 5.0));
        let edges = json!([on(25.0, 10.0, 35.0), on(25.0, 40.0, 35.0), on(10.0, 25.0, 35.0), on(40.0, 25.0, 35.0)]);
        run(&mut s, "solid.fillet", json!({"radius": 3, "edges": edges}));
        join(&mut s, [4.0, 4.0, 40.0], on(68.0, 38.0, 5.0));
        run(&mut s, "solid.sphere", json!({"radius": 8, "center": on(70.0, 40.0, 30.0), "operation": "join", "targets": ["Plate"]}));
        run(&mut s, "solid.torus", json!({"major": 20, "minor": 6, "center": on(120.0, 40.0, 12.0), "operation": "join", "targets": ["Plate"]}));
        join(&mut s, [10.0, 10.0, 30.0], on(170.0, 30.0, 5.0));
        join(&mut s, [20.0, 20.0, 5.0], on(165.0, 25.0, 34.0));
        s
    };
    let away = Vec3 { x: 1200.0, y: -700.0, z: 300.0 };
    let (near, far) = (made(Vec3::ZERO), made(away));
    let of = |s: &Session| s.world_state().unwrap().bodies.iter().find(|b| b.name == "Plate").unwrap().body.clone();
    let (near, far) = (of(&near), of(&far));
    let plane = |at: Vec3, z: f64| Plane { origin: Vec3 { x: at.x, y: at.y, z: at.z + z }, x: Vec3::X, y: Vec3::Y };
    for z in [10.5, 14.0, 20.0, 27.0, 33.5, 36.0] {
        let cut = |body: &Body, at: Vec3| cut_faces(body, &plane(at, z)).unwrap().unwrap();
        let (here, there) = (cut(&near, Vec3::ZERO), cut(&far, away));
        assert!((here.reach - there.reach).abs() < 1e-7 && here.kept.face_count() == there.kept.face_count(), "{z}");
        let (a, b) = (here.kept.exact_bounds().unwrap(), there.kept.exact_bounds().unwrap());
        assert!(a.min.dist(b.min - away) < 1e-7 && a.max.dist(b.max - away) < 1e-7, "{z}: {a:?} {b:?}");
        // The same rings of the same kinds of edges, wherever each of them begins.
        let edges = |above: &crate::cmd::cam_outline::Above| {
            let mut edges: Vec<(bool, [f64; 4])> = Vec::new();
            for seg in above.faces.iter().flatten().flat_map(|ring| &ring.segs) {
                let (a, b) = (seg.point_at(0.0), seg.point_at(1.0));
                edges.push((matches!(seg, Seg2::Line { .. }), [a.x, a.y, b.x, b.y]));
            }
            edges.sort_by(|a, b| a.1.map(|v| (v * 1e4).round()).partial_cmp(&b.1.map(|v| (v * 1e4).round())).unwrap());
            edges
        };
        let (a, b) = (edges(&here), edges(&there));
        assert!(!a.is_empty() && a.len() == b.len(), "{z}: {} and {}", a.len(), b.len());
        for (a, b) in a.iter().zip(&b) {
            assert!(a.0 == b.0 && a.1.iter().zip(b.1).all(|(a, b)| (a - b).abs() < 1e-7), "{z}: {a:?} {b:?}");
        }
        // What reaches out past the section there is found at both: at 10.5 the ball and the lid do, and at 36, in the
        // lid, nothing does.
        let outlines = |above: &crate::cmd::cam_outline::Above| above.faces.iter().filter_map(|face| face.first().cloned()).collect::<Vec<_>>();
        let past = |body: &Body, at: Vec3, loops: &[solidcraft_kernel::api::Loop2]| {
            reaching_past(&[("Plate", body)], &plane(at, z), loops).unwrap().map(str::to_string)
        };
        let found = (past(&near, Vec3::ZERO, &outlines(&here)), past(&far, away, &outlines(&there)));
        assert_eq!(found.0, found.1, "{z}");
        assert!(!(z == 10.5 && found.0.is_none()) && !(z == 36.0 && found.0.is_some()), "{z}: {found:?}");
    }
}

#[test]
fn a_ball_between_two_of_the_heights_the_part_is_read_at_is_not_missed() {
    // A post 4 x 4 and 105 tall on a base whose top is at Z -106, with a ball 12 across round it. With the tip at Z -101
    // the part is read every 8.333 mm further up, at Z -59.333 and -51, and the ball's middle is halfway, at Z -55.167: it
    // is 4.31 from there to its side at both, and 6 at its middle. A tool of 6 that goes along beside it needs 9 from
    // its middle, and is let past at 7.42 where only those two heights are looked at.
    let at = |z: f64| json!({"from": "z", "offset": z});
    for (away, hits) in [(8.0, true), (8.9, true), (9.2, false)] {
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
        boxed(&mut s, [48.0, 38.0, 5.0], [4.0, 4.0, 110.0], "join");
        // Z 0 is 1 over the post's top, at Z 116 of the model.
        let ball = json!({"radius": 6, "center": [50, 40, 116.0 - 55.0 - 1.0 / 6.0], "operation": "join", "targets": ["Plate"]});
        run(&mut s, "solid.sphere", ball);
        run(&mut s, "cam.tool.create", json!({"tool": narrow(6)}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        let drill =
            json!({"holes": [[-30, away], [30, away]], "top": -106.0, "depth": 3.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
        let params = json!({"setup": "setup-1", "tool": 6, "heights": {"retract": at(-101.0), "clearance": at(10.0)}, "drill": drill});
        let what = format!("{away} from the ball's middle");
        assert_eq!(warned_in(&mut s, "cam.op.drill", &params, "hits the part on its way across", &what), hits, "{what}");
    }
}

/// A base 100 x 80 x 10 with a post 4 x 4 on it up to 105 over it, about `at`, and round that a ball 12 across with its
/// middle at `z` in the WCS, where the base's top is at Z -106 and the post's at Z -1.
fn with_a_ball(at: [f64; 2], z: f64) -> Session {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
    boxed(&mut s, [at[0] - 2.0, at[1] - 2.0, 5.0], [4.0, 4.0, 110.0], "join");
    run(&mut s, "solid.sphere", json!({"radius": 6, "center": [at[0], at[1], z + 116.0], "operation": "join", "targets": ["Plate"]}));
    s
}

#[test]
fn a_ball_is_not_missed_beside_a_chamfer_an_engraving_or_a_hole() {
    // From the base's top the part is read every 8.75 mm, at Z -62.25 and -53.5: the ball's middle is halfway, where it
    // is 6 to its side, and 4.1 at both of those. The 20 mm chamfer mill is 10 from its axis to its side all along
    // there: 16 from axis to middle. A chamfer's axis is 0.5 outside the edge.
    let z = -57.875;
    for (away, hits) in [(15.9, true), (16.1, false)] {
        let mut s = with_a_ball([50.0, away - 0.5], z);
        run(&mut s, "cam.tool.create", json!({"tool": chamfer20()}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        let params = half_wide(json!({"edges": "chains", "chains": [[50, 0, 10]]}));
        let chamfer = warned_in(&mut s, "cam.op.chamfer", &params, TALLER, &format!("a chamfer {away} away"));
        let mut s = with_a_ball([50.0, 60.0], z);
        run(&mut s, "cam.tool.create", json!({"tool": chamfer20()}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        run(&mut s, "sketch.create", json!({"plane": "XY", "offset": 10}));
        run(&mut s, "sketch.line", json!({"points": [[30, 60.0 - away], [70, 60.0 - away]]}));
        run(&mut s, "sketch.finish", json!({}));
        let sketch = crate::cmd::manufacture_sketches(&s, "setup-1").unwrap()[0].name.clone();
        let params = json!({"setup": "setup-1", "tool": 6, "engrave": {"sketch": sketch, "depth": 0.2}});
        let words = "hits what stands taller than the surface";
        let engraved = warned_in(&mut s, "cam.op.engrave", &params, words, &format!("an engraving {away} away"));
        let drill = json!({"holes": [[0, 20.0 - away]], "top": -106.0, "depth": 1.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
        let params = json!({"setup": "setup-1", "tool": 6, "drill": drill});
        let words = "hits what stands taller than the top of its hole";
        let drilled = warned_in(&mut s, "cam.op.drill", &params, words, &format!("a hole {away} away"));
        assert_eq!([chamfer, engraved, drilled], [hits; 3], "a chamfer, an engraving and a hole {away} away");
    }
}

#[test]
fn a_ball_is_not_missed_beside_a_holder() {
    // A pocket 4 deep has its tip at Z -110 and the holder, 20 from its axis to its side, begins at Z -90: the part is
    // read every 7.417 mm from there, at Z -60.333 and -52.917. The ball's middle is halfway, where it is 6 to its side,
    // and 4.7 at both of those: 26 from axis to middle.
    for (away, hits) in [(25.5, true), (25.9, true), (26.2, false)] {
        let mut s = with_a_ball([50.0, 60.0], -56.625);
        boxed(&mut s, [30.0, 45.0 - away, 6.0], [40.0, 20.0, 20.0], "cut");
        run(&mut s, "cam.tool.create", json!({"tool": held(10.0, 20.0, 40.0)}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        let params = json!({"setup": "setup-1", "tool": 6, "pocket": {"pockets": [[0, 15.0 - away]], "top": -106.0}});
        let what = format!("{away} away");
        assert_eq!(warned_in(&mut s, "cam.op.pocket", &params, "its shank or holder hits the part", &what), hits, "{what}");
    }
}

#[test]
fn a_rod_that_lies_is_not_missed_on_the_way_across() {
    // As the ball beside a way across at Z -101 is: a rod 12 across and 40 long that lies along X on a post, with its
    // middle halfway between two of the heights the part is read at.
    let at = |z: f64| json!({"from": "z", "offset": z});
    for (away, hits) in [(8.0, true), (8.9, true), (9.2, false)] {
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
        boxed(&mut s, [48.0, 38.0, 5.0], [4.0, 4.0, 110.0], "join");
        let base = [30.0, 40.0, 116.0 - 55.0 - 1.0 / 6.0];
        run(&mut s, "solid.cylinder", json!({"diameter": 12, "height": 40, "base": base, "axis": "X", "operation": "join", "targets": ["Plate"]}));
        run(&mut s, "cam.tool.create", json!({"tool": narrow(6)}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        let drill =
            json!({"holes": [[-30, away], [30, away]], "top": -106.0, "depth": 3.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
        let params = json!({"setup": "setup-1", "tool": 6, "heights": {"retract": at(-101.0), "clearance": at(10.0)}, "drill": drill});
        let what = format!("{away} from the rod's middle");
        assert_eq!(warned_in(&mut s, "cam.op.drill", &params, "hits the part on its way across", &what), hits, "{what}");
    }
}

#[test]
fn a_free_form_side_is_looked_at_and_where_the_tool_reaches_it_that_a_hit_can_be_missed_is_said_once() {
    // A way across at Z -96, 5 over the base, beside a loft through circles of 10, 40 and 10, 50 apart: its belly is 20
    // from its middle, and a tool of 6 needs 23. Far from it nothing is said. (The drill's own check and the rapids' both
    // reach it, and it is said once.) Beside an ellipse that goes straight up, 60 by 40 at its axes, nothing is unsure: it is seen edge-on.
    let at = |z: f64| json!({"from": "z", "offset": z});
    for (lofted, away, hits, unsure) in
        [(true, 22.5, true, true), (true, 23.5, false, true), (true, 70.0, false, false), (false, 22.8, true, false), (false, 23.2, false, false)]
    {
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({"length": 200, "width": 160, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
        if lofted {
            for (name, z, diameter) in [("S0", 10, 10), ("S1", 60, 40), ("S2", 110, 10)] {
                run(&mut s, "sketch.create", json!({"plane": {"origin": [100, 80, z], "x_dir": [1, 0, 0], "y_dir": [0, 1, 0]}, "name": name}));
                run(&mut s, "sketch.circle.center", json!({"center": [0, 0], "diameter": diameter}));
                run(&mut s, "sketch.finish", json!({}));
            }
            let sections = json!([{"sketch": "S0"}, {"sketch": "S1"}, {"sketch": "S2"}]);
            run(&mut s, "solid.loft", json!({"sections": sections, "operation": "join", "targets": ["Plate"]}));
        } else {
            run(&mut s, "sketch.create", json!({"plane": "XY", "offset": 10}));
            run(&mut s, "sketch.ellipse", json!({"center": [100, 80], "major": [130, 80], "minor_radius": 20}));
            run(&mut s, "sketch.finish", json!({}));
            run(&mut s, "solid.extrude", json!({"distance": 100, "operation": "join", "profiles": "all", "targets": ["Plate"]}));
        }
        let bounds = s.world_state().unwrap().bodies[0].body.exact_bounds().unwrap();
        assert!((bounds.max.z - 110.0).abs() < 1e-6, "{bounds:?}");
        run(&mut s, "cam.tool.create", json!({"tool": narrow(6)}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        let drill =
            json!({"holes": [[-25, away], [25, away]], "top": -101.0, "depth": 3.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
        let params = json!({"setup": "setup-1", "tool": 6, "heights": {"retract": at(-96.0), "clearance": at(10.0)}, "drill": drill});
        let what = format!("lofted: {lofted}, {away} away");
        assert_eq!(warned_in(&mut s, "cam.op.drill", &params, "hits the part on its way across", &what), hits, "{what}");
        assert_eq!(
            warned_in(&mut s, "cam.op.drill", &params, "has faces that are free-form or can't be read exactly, where a hit can be missed", &what),
            unsure,
            "{what}"
        );
    }
}

#[test]
fn a_way_under_a_lid_whose_edges_are_far_away_is_in_its_shadow() {
    // A lid 160 x 120 on a post, 90 over the base, and a cone on it, so that not all walls are upright. A way across
    // under the middle of it, 50 from its edges and 28 from the cone, and one 10 past its side.
    let at = |z: f64| json!({"from": "z", "offset": z});
    for (y, hits) in [(0.0, true), (70.0, false)] {
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({"length": 200, "width": 160, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
        boxed(&mut s, [20.0, 20.0, 5.0], [10.0, 10.0, 96.0], "join");
        boxed(&mut s, [20.0, 20.0, 100.0], [160.0, 120.0, 5.0], "join");
        let cone = json!({"diameter": 20, "top_diameter": 5, "height": 5, "base": [40, 40, 105], "operation": "join", "targets": ["Plate"]});
        run(&mut s, "solid.cone", cone);
        run(&mut s, "cam.tool.create", json!({"tool": narrow(6)}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        let drill = json!({"holes": [[-30, y], [30, y]], "top": -101.0, "depth": 3.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
        let params = json!({"setup": "setup-1", "tool": 6, "heights": {"retract": at(-96.0), "clearance": at(10.0)}, "drill": drill});
        assert_eq!(warned_in(&mut s, "cam.op.drill", &params, "hits the part on its way across", &format!("at Y {y}")), hits, "at Y {y}");
    }
}

#[test]
fn a_ring_that_leans_is_looked_at_by_its_outline_and_not_by_its_edges_alone() {
    // A ring of 20 and 6 that leans by 45 degrees along X: seen from above its outline is 20 cos 45 + 6 = 20.14 out
    // along X, and the edge round its outside 26 cos 45 = 18.38. A tool of 6 that goes along Y beside it needs 23.14.
    let at = |z: f64| json!({"from": "z", "offset": z});
    for (away, hits) in [(22.9, true), (23.4, false)] {
        for side in [1.0, -1.0] {
            let mut s = Session::default();
            run(&mut s, "solid.box", json!({"length": 200, "width": 160, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
            // What holds it, and what the top is known by.
            boxed(&mut s, [98.0, 98.0, 5.0], [4.0, 4.0, 55.0], "join");
            boxed(&mut s, [5.0, 5.0, 5.0], [4.0, 4.0, 105.0], "join");
            // `solid.torus` takes no axis: the ring is turned, moved to where it goes, and joined.
            run(&mut s, "solid.torus", json!({"major": 20, "minor": 6, "operation": "new", "body_name": "Ring"}));
            run(&mut s, "solid.move", json!({"bodies": ["Ring"], "axis": [0, 1, 0], "angle": "45 deg"}));
            run(&mut s, "solid.move", json!({"bodies": ["Ring"], "translate": [100, 80, 60]}));
            let ring = s.world_state().unwrap().bodies.iter().find(|b| b.name == "Ring").unwrap().body.exact_bounds().unwrap();
            let out = 20.0 * std::f64::consts::FRAC_1_SQRT_2 + 6.0;
            assert!((ring.max.x - 100.0 - out).abs() < 1e-3 && (ring.max.y - 106.0).abs() < 1e-3, "{ring:?}");
            run(&mut s, "solid.combine", json!({"target": "Plate", "tools": ["Ring"], "operation": "join"}));
            assert_eq!(s.world_state().unwrap().bodies.len(), 1);
            run(&mut s, "cam.tool.create", json!({"tool": narrow(6)}));
            run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
            let x = side * away;
            let drill = json!({"holes": [[x, -60], [x, 60]], "top": -101.0, "depth": 3.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
            let params = json!({"setup": "setup-1", "tool": 6, "heights": {"retract": at(-96.0), "clearance": at(10.0)}, "drill": drill});
            assert_eq!(warned_in(&mut s, "cam.op.drill", &params, "hits the part on its way across", &format!("at X {x}")), hits, "at X {x}");
        }
    }
}

#[test]
fn a_ball_beside_a_chamfer_mills_cone_is_found_where_it_comes_nearest() {
    // A ball of 5 on the base, `up` over the base's edge with its middle `away` from where the tool's axis goes, along the
    // edge. Over the edge the tool is `h + 1` from its axis to its side, h over the edge, up to 9, and the ball is
    // `sqrt(25 - (h - up)^2)`: the most that is needed is `up + 1 + 2 * 5 / sqrt(2)`, where `h - up` is 3.54. That is
    // 11.57 with its middle 3.5 over the edge, between the edge and the ball's top, 8.5 over it, in the upper half of
    // that. (One that is nearer the edge than that is refused by Chamfer: below, a spot drilled beside it.)
    for (up, needs, nearer) in [(3.5, 11.571, -0.15)] {
        for (more, hits) in [(nearer, true), (0.2, false)] {
            let away = needs + more;
            let mut s = Session::default();
            run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
            run(&mut s, "solid.sphere", json!({"radius": 5, "center": [50, away - 0.5, 10.0 + up], "operation": "join", "targets": ["Plate"]}));
            run(&mut s, "cam.tool.create", json!({"tool": chamfer20()}));
            run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
            let params = half_wide(json!({"edges": "chains", "chains": [[50, 0, 10]]}));
            let what = format!("{up} over the edge, {away} away");
            assert_eq!(warned_in(&mut s, "cam.op.chamfer", &params, TALLER, &what), hits, "{what}");
        }
    }
}

#[test]
fn a_ball_below_a_holes_top_is_found_where_it_comes_nearest_in_the_lower_half() {
    // A spot 1 deep with the 20 mm chamfer mill, `away` from the middle of a ball of 5 that is 3 below the top of the
    // hole: h over that top the tool is `h + 1` from its axis to its side, and the ball's top is 2 over it. The most that
    // is needed is 5.071, 0.54 over the top, in the lower half of those 2, and 5 at either end of them. A drill may touch
    // its own hole by 0.02, so it hits up to 5.051.
    for (away, hits) in [(5.02, true), (5.3, false)] {
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
        run(&mut s, "solid.sphere", json!({"radius": 5, "center": [50, 40.0 + away, 7], "operation": "join", "targets": ["Plate"]}));
        run(&mut s, "cam.tool.create", json!({"tool": chamfer20()}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        // Z 0 is 1 over the ball's top, 2 over the base's.
        let drill = json!({"holes": [[0, 0]], "top": -3.0, "depth": 1.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
        let params = json!({"setup": "setup-1", "tool": 6, "drill": drill});
        let what = format!("{away} away");
        assert_eq!(warned_in(&mut s, "cam.op.drill", &params, "hits what stands taller than the top of its hole", &what), hits, "{what}");
    }
}

#[test]
fn a_free_form_belly_between_two_of_the_heights_the_part_is_read_at_is_said_to_be_where_a_hit_can_be_missed() {
    // A loft on a post through circles of 10, 40 and 10, 10 apart, with its belly halfway between the heights Z -56.42
    // and -48.5 that the part is read at (from a way across at Z -96): there it is much less than its belly's 20. A tool
    // of 6 needs 23. The kernel's silhouettes of it, seen from above, have its belly at only one of its four sides (where
    // its seam is, an edge that the shadow has as well), and just over the base it can't read its trim at all: so a hit
    // beside it can be missed, and that is to be said, at each of its sides. What is more than 23 away is not hit, and far
    // from it nothing is said.
    let at = |z: f64| json!({"from": "z", "offset": z});
    for (away, hits, unsure) in [(22.5, None, true), (23.5, Some(false), true), (60.0, Some(false), false)] {
        for (x, y) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            let mut s = Session::default();
            run(&mut s, "solid.box", json!({"length": 200, "width": 160, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
            boxed(&mut s, [98.0, 78.0, 5.0], [4.0, 4.0, 105.0], "join");
            for (name, z, diameter) in [("S0", 48.55, 10), ("S1", 58.55, 40), ("S2", 68.55, 10)] {
                run(&mut s, "sketch.create", json!({"plane": {"origin": [100, 80, z], "x_dir": [1, 0, 0], "y_dir": [0, 1, 0]}, "name": name}));
                run(&mut s, "sketch.circle.center", json!({"center": [0, 0], "diameter": diameter}));
                run(&mut s, "sketch.finish", json!({}));
            }
            let sections = json!([{"sketch": "S0"}, {"sketch": "S1"}, {"sketch": "S2"}]);
            run(&mut s, "solid.loft", json!({"sections": sections, "operation": "join", "targets": ["Plate"]}));
            run(&mut s, "cam.tool.create", json!({"tool": narrow(6)}));
            run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
            // Along the side, 60 to each side of the middle.
            let ends = [[x * away - y * 60.0, y * away - x * 60.0], [x * away + y * 60.0, y * away + x * 60.0]];
            let drill = json!({"holes": ends, "top": -101.0, "depth": 3.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
            let params = json!({"setup": "setup-1", "tool": 6, "heights": {"retract": at(-96.0), "clearance": at(10.0)}, "drill": drill});
            let what = format!("{away} away at {x} {y}");
            let said = warned_in(&mut s, "cam.op.drill", &params, "hits the part on its way across", &what);
            if let Some(hits) = hits {
                assert_eq!(said, hits, "{what}");
            }
            assert_eq!(warned_in(&mut s, "cam.op.drill", &params, "can't be read exactly, where a hit can be missed", &what), unsure, "{what}");
        }
    }
}

#[test]
fn a_thin_post_that_leans_is_not_missed_beside_a_hole() {
    // A post 0.5 by 2 that leans along X, 50 over 110 up, with its side at Y -1 and its top 105 over the base. Halfway
    // between two of the heights the part is read at, Z -62.25 and -53.5, its middle is at X 49.4 of the model. A hole
    // there is `away` from its side at that height, and 1.74 further along at both of those. A tool of 6 needs 3.
    for (away, hits) in [(2.9, true), (3.1, false)] {
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, -40, 0], "body_name": "Plate"}));
        // Up the model is down this sketch.
        run(&mut s, "sketch.create", json!({"plane": "XZ"}));
        run(&mut s, "sketch.line", json!({"points": [[25, -5], [25.5, -5], [75.5, -115], [75, -115]], "closed": true}));
        run(&mut s, "sketch.finish", json!({}));
        let extrude = json!({"distance": 2, "direction": "symmetric", "operation": "join", "profiles": "all", "targets": ["Plate"]});
        run(&mut s, "solid.extrude", extrude);
        let bounds = s.world_state().unwrap().bodies[0].body.exact_bounds().unwrap();
        assert!((bounds.max.z - 115.0).abs() < 1e-6 && bounds.min.z.abs() < 1e-6, "{bounds:?}");
        // Where its middle is at that height, and how wide it is each way.
        let x = 25.25 + (58.125 - 5.0) * 50.0 / 110.0;
        let body = s.world_state().unwrap().bodies[0].body.clone();
        let plane = solidcraft_kernel::api::Plane { origin: [0.0, 0.0, 58.125].into(), x: [1.0, 0.0, 0.0].into(), y: [0.0, 1.0, 0.0].into() };
        let cut = crate::cmd::cam_outline::cut_faces(&body, &plane).unwrap().unwrap();
        let ring: solidcraft_geom::Aabb2 = solidcraft_geom::Loop2Geom::polyline(&cut.faces[0][0], 1e-3).iter().copied().collect();
        assert!((ring.center().x - x).abs() < 1e-6 && (ring.size().x - 0.5).abs() < 1e-6 && (ring.size().y - 2.0).abs() < 1e-6, "{ring:?}");
        let x = x - 50.0;
        run(&mut s, "cam.tool.create", json!({"tool": narrow(6)}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        let drill = json!({"holes": [[x, -1.0 - away]], "top": -106.0, "depth": 3.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
        let params = json!({"setup": "setup-1", "tool": 6, "drill": drill});
        let what = format!("{away} from its side");
        let words = "hits what stands taller than the top of its hole";
        assert_eq!(warned_in(&mut s, "cam.op.drill", &params, words, &what), hits, "{what}");
    }
}

#[test]
fn the_simulation_finds_a_cut_into_a_free_form_side_that_bulges_out_past_its_edges() {
    // A loft on the base through circles of 20, then 20 or 40, then 20 again, 30 apart. A 10 mm end mill goes straight
    // down 15.5 from its middle, 5.5 outside its circles, into a hole of 10.2 that the part has there: past the
    // straight one by 0.5, and 9.5 into the other's belly. On each side of it, as its seam is an edge on one of them.
    for (x, y) in [(15.5, 0.0), (-15.5, 0.0), (0.0, 15.5), (0.0, -15.5)] {
        for (middle, found) in [(20.0, false), (40.0, true)] {
            let mut s = Session::default();
            run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
            for (name, z, diameter) in [("S0", 10, 20.0), ("S1", 40, middle), ("S2", 70, 20.0)] {
                run(&mut s, "sketch.create", json!({"plane": {"origin": [50, 40, z], "x_dir": [1, 0, 0], "y_dir": [0, 1, 0]}, "name": name}));
                run(&mut s, "sketch.circle.center", json!({"center": [0, 0], "diameter": diameter}));
                run(&mut s, "sketch.finish", json!({}));
            }
            let sections = json!([{"sketch": "S0"}, {"sketch": "S1"}, {"sketch": "S2"}]);
            run(&mut s, "solid.loft", json!({"sections": sections, "operation": "join", "targets": ["Plate"]}));
            let hole = json!({"diameter": 10.2, "height": 3, "base": [50.0 + x, 40.0 + y, 7], "operation": "cut", "targets": ["Plate"]});
            run(&mut s, "solid.cylinder", hole);
            let mut tool = held(10.0, 110.0, 10.0);
            tool["holder"]["segments"] = json!([]);
            run(&mut s, "cam.tool.create", json!({"tool": tool}));
            run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
            let drill = json!({"holes": [[x, y]], "top": -61.0, "depth": 3.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
            run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 6, "drill": drill}));
            let what = format!("{middle} in the middle, at {x} {y}");
            let simulated = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.5}));
            assert_eq!(simulated["gouge_count"].as_u64().unwrap() > 0, found, "{what}: {}", simulated["gouges"]);
            for (command, params) in
                [("cam.post", json!({"setup": "setup-1", "post": "haas_mill"})), ("cam.setup.sheet", json!({"setup": "setup-1"}))]
            {
                let said = run(&mut s, command, params)["notes"].to_string();
                assert_eq!(said.contains("cut into the part"), found, "{what}, {command}: {said}");
            }
        }
    }
}

/// Whether the simulation, and the program after it, find the part cut into by setup-1's operations.
fn found_cut(s: &mut Session, what: &str) -> bool {
    let simulated = run(s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.05}));
    let found = simulated["gouge_count"].as_u64().unwrap() > 0;
    let said = run(s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}))["notes"].to_string();
    assert_eq!(said.contains("cut into the part"), found, "{what}: {said}");
    found
}

#[test]
fn an_engraving_is_let_cut_into_its_own_surface_and_found_cutting_into_a_lower_floor() {
    // 1 deep with the 20 mm chamfer mill, along a line from X 20 to 80 of the model on the base's top: with the base a
    // step 0.5 lower from X 50 on, it cuts 0.5 into that floor, less than its own depth, a groove 1 wide (so that the
    // program's own grid sees it too). Without the step, nothing.
    for (step, found) in [(false, false), (true, true)] {
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
        if step {
            boxed(&mut s, [50.0, 0.0, 9.5], [50.0, 80.0, 1.0], "cut");
        }
        run(&mut s, "cam.tool.create", json!({"tool": chamfer20()}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        run(&mut s, "sketch.create", json!({"plane": "XY", "offset": 10}));
        run(&mut s, "sketch.line", json!({"points": [[20, 40], [80, 40]]}));
        run(&mut s, "sketch.finish", json!({}));
        let sketch = crate::cmd::manufacture_sketches(&s, "setup-1").unwrap()[0].name.clone();
        run(&mut s, "cam.op.engrave", json!({"setup": "setup-1", "tool": 6, "engrave": {"sketch": sketch, "depth": 1.0}}));
        assert_eq!(found_cut(&mut s, &format!("a step: {step}")), found, "a step: {step}");
    }
}

#[test]
fn a_spot_is_let_cut_its_own_hole_and_found_cutting_into_a_wall_beside_it() {
    // A spot 1 deep with the 20 mm chamfer mill at a point picked on the base's top (one typed is taken for a hole the
    // model has), its hole 1 from its axis at the base's top and `h + 1` at h over it. A wall 0.5 taller than the base
    // 1.2 from its axis is cut into by up to 0.3, less than the spot's own depth; one 1.6 from it is not cut. Nor is a
    // pilot hole of 1 that the part has there, 0.5 deep, which the spot goes 0.5 below.
    for (away, pilot, found) in [(1.6, false, false), (1.2, false, true), (1.6, true, false)] {
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Plate"}));
        boxed(&mut s, [50.0 + away, 0.0, 5.0], [10.0, 80.0, 5.5], "join");
        if pilot {
            run(&mut s, "solid.cylinder", json!({"diameter": 1, "height": 0.5, "base": [50, 40, 9.5], "operation": "cut", "targets": ["Plate"]}));
        }
        run(&mut s, "cam.tool.create", json!({"tool": chamfer20()}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        let drill = json!({"points": [[50, 40, 10]], "depth": 1.0, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
        run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 6, "drill": drill}));
        assert_eq!(found_cut(&mut s, &format!("{away} away, a pilot: {pilot}")), found, "{away} away, a pilot: {pilot}");
    }
}

#[test]
fn a_drill_in_a_hole_of_its_own_width_is_not_warned_of_the_holes_wall() {
    // A hole of 10 through the block, drilled on with a drill of 10 from 6 below the block's top: above that its wall is
    // where the drill touches it, and 0.02 less than the drill is its own as well. One of 9.9 is too narrow for it, and
    // all of it is taller. The same with a free-form
    // loft 30 high on the block, far from the hole: then the walls above it are not all upright.
    for lofted in [false, true] {
        for (wide, says) in [(10.0, false), (9.98, false), (10.5, false), (9.9, true)] {
            let mut s = Session::default();
            run(&mut s, "solid.box", json!({"length": 60, "width": 40, "height": 50, "corner": [0, 0, 0], "body_name": "Block"}));
            let mut top = -7.0;
            if lofted {
                for (name, z, diameter) in [("S0", 50, 4), ("S1", 65, 8), ("S2", 80, 4)] {
                    run(&mut s, "sketch.create", json!({"plane": {"origin": [8, 8, z], "x_dir": [1, 0, 0], "y_dir": [0, 1, 0]}, "name": name}));
                    run(&mut s, "sketch.circle.center", json!({"center": [0, 0], "diameter": diameter}));
                    run(&mut s, "sketch.finish", json!({}));
                }
                let sections = json!([{"sketch": "S0"}, {"sketch": "S1"}, {"sketch": "S2"}]);
                run(&mut s, "solid.loft", json!({"sections": sections, "operation": "join", "targets": ["Block"]}));
                top -= 30.0;
            }
            let hole = json!({"diameter": wide, "height": 60, "base": [30, 20, -1], "operation": "cut", "targets": ["Block"]});
            run(&mut s, "solid.cylinder", hole);
            let mut tool = with_shank(10.0);
            tool["kind"] = json!("drill");
            tool["geometry"]["diameter"] = json!(10.0);
            tool["geometry"]["tip_angle"] = json!(118.0_f64.to_radians());
            tool["geometry"]["flute_length"] = json!(60.0);
            tool["holder"]["stick_out"] = json!(90.0);
            run(&mut s, "cam.tool.create", json!({"tool": tool}));
            run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
            let drill = json!({"holes": [[0, 0]], "top": top, "depth": 20, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
            let params = json!({"setup": "setup-1", "tool": 6, "drill": drill});
            let what = format!("a hole of {wide}, a loft: {lofted}");
            assert_eq!(warned_in(&mut s, "cam.op.drill", &params, "what stands taller", &what), says, "{what}");
        }
    }
}

#[test]
fn a_drill_that_fits_its_own_counterbore_is_not_warned_of_something_taller() {
    // A hole of 10 through the block with a counterbore of 22, 6 deep. The drill is 10 all the way up, then one with a
    // shank of 26 from 28 above its tip, which is past the counterbore's floor and wider than it.
    for (shank, hits) in [(10.0, false), (26.0, true)] {
        let mut s = Session::default();
        run(&mut s, "solid.box", json!({"length": 60, "width": 40, "height": 50, "corner": [0, 0, 0], "body_name": "Block"}));
        for (diameter, from) in [(10.0, -1.0), (22.0, 44.0)] {
            let hole = json!({"diameter": diameter, "height": 60, "base": [30, 20, from], "operation": "cut", "targets": ["Block"]});
            run(&mut s, "solid.cylinder", hole);
        }
        let mut tool = with_shank(shank);
        tool["kind"] = json!("drill");
        tool["geometry"]["diameter"] = json!(10.0);
        tool["geometry"]["tip_angle"] = json!(118.0_f64.to_radians());
        tool["geometry"]["flute_length"] = json!(28.0);
        tool["holder"]["stick_out"] = json!(90.0);
        run(&mut s, "cam.tool.create", json!({"tool": tool}));
        run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
        // From the counterbore's floor, 6 below the block's top, 40 deep: the shank goes 12 below that floor.
        let drill = json!({"holes": [[0, 0]], "top": -7.0, "depth": 40, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
        let params = json!({"setup": "setup-1", "tool": 6, "drill": drill});
        assert_eq!(
            warned_in(&mut s, "cam.op.drill", &params, "hits what stands taller than the top of its hole", "a counterbore"),
            hits,
            "a shank of {shank}"
        );
    }
}

#[test]
fn the_simulation_lets_a_chamfer_cut_into_the_part_only_at_the_edge_it_breaks() {
    // A chamfer 0.5 wide and 0.5 down, its tip 1 below the edge. All that is cut where it should not be is less deep than
    // the chamfer itself.
    let mut wrong = Vec::new();
    for (what, set_in, taller, params, cut) in [
        // Round the top of a boss: the base is 0.6 below that edge, and the tip goes 0.4 into it.
        ("a floor above the tip", 20.0, 0.6, half_wide(json!({})), true),
        ("a floor below the tip", 20.0, 1.2, half_wide(json!({})), false),
        // Round the base: a boss 0.4 taller, 0.6 in. The tool's axis is 1.1 from it, where its side is 0.1 above the
        // edge: it goes 0.3 into the boss's top. It is 1.4 wide there, so that 1.2 in is enough.
        ("something a little taller", 0.6, 0.4, half_wide(json!({"edges": "chains", "chains": [[50, 0, 10]]})), true),
        // One 0.2 taller is cut 0.4 deep at most, 0.3 in, which is nearer than the chamfer is wide.
        ("something taller within the chamfer's width", 0.3, 0.2, half_wide(json!({"edges": "chains", "chains": [[50, 0, 10]]})), true),
        ("something a little taller, further in", 1.2, 0.4, half_wide(json!({"edges": "chains", "chains": [[50, 0, 10]]})), false),
        ("nothing near", 20.0, 5.0, half_wide(json!({})), false),
    ] {
        let mut s = bossed(set_in, taller);
        run(&mut s, "cam.op.chamfer", params);
        let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.1}));
        if (sim["gouge_count"].as_u64() > Some(0)) != cut {
            wrong.push(format!("{what}: {} cuts, {}", sim["gouge_count"], sim["gouges"][0]));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn beside_a_sloping_wall_a_chamfers_tool_is_as_wide_as_it_is_at_each_height() {
    // The cone's wall goes in by 0.6 for each millimetre up. `up` above the edge the tool is `up + 1` from its axis
    // to its side, and 10 from 9 up, and the wall is 0.5, what it is set in and 0.6 of `up` away: the most is
    // missing at 9, where the tool's side turns, 4.1 less what it is set in. Another 0.1 is asked for beside a wall
    // that is not upright. Read at the steps alone (8.33 is the nearest below 9) the first would be let past;
    // with the tool as wide as at the top of each, the last would be warned of.
    let params = half_wide(json!({"edges": "chains", "chains": [[50, 0, 10]]}));
    for (set_in, says) in [(3.0, Some("hits")), (4.0, Some("hits")), (4.15, Some("all but touches")), (4.3, None)] {
        let said = taller_in_its_form(&round_bossed(set_in, true), &params);
        let how = said.as_deref().map(|text| if text.contains(" hits what") { "hits" } else { "all but touches" });
        assert_eq!(how, says, "set in {set_in}: {said:?}");
    }
}

#[test]
fn a_chamfer_whose_tip_goes_into_what_is_lower_than_its_edge_is_warned_of_everywhere_and_refused_nowhere() {
    // A boss that is `taller` than the base it is on, set in 20 from its edge: the chamfer is 0.5 down its top edge, and
    // the tip `below` that. The base is in its way where it is nearer to the edge than the tip is. The simulation
    // finds that too, though it is no deeper than the chamfer (0.5). (Where it is 0.1 deep, the cells' middles may be
    // as far from the tip, and it is not asked.)
    let lower = "cuts into what is lower than the edge";
    for (below, taller, hits, found_by_simulation) in [
        (0.5, 0.6, true, Some(true)),
        (0.5, 0.9, true, None),
        (0.5, 1.1, false, Some(false)),
        (0.5, 5.0, false, Some(false)),
        (2.0, 0.6, true, Some(true)),
        (2.0, 1.9, true, Some(true)),
        (2.0, 2.2, true, Some(true)),
        (2.0, 2.4, true, None),
        (2.0, 2.6, false, Some(false)),
    ] {
        let mut s = bossed(20.0, taller);
        for (way, more) in [("outside", json!({})), ("all", json!({"edges": "all"})), ("picked", json!({"edges": "picked", "outside": true}))] {
            let what = format!("{taller} taller, the tip {below} below, {way}");
            let mut params = half_wide(more);
            params["chamfer"]["tip_below"] = json!(below);
            let warnings = crate::cmd::manufacture_preview(&s, "cam.op.chamfer", &params).unwrap_or_else(|why| panic!("{what}: {why}")).warnings;
            let found: Vec<_> = warnings.iter().filter(|w| w.text.contains(lower)).collect();
            assert!(found.len() == usize::from(hits) && found.iter().all(|w| w.about == About::Passes), "{what}: {warnings:?}");
            let id = run(&mut s, "cam.op.chamfer", params)["id"].clone();
            for notes in notes_everywhere(&mut s, &id) {
                assert_eq!(notes.matches(lower).count(), usize::from(hits), "{what}: {notes}");
                assert!(!notes.contains(TALLER), "{what}: {notes}");
            }
            if let Some(found) = found_by_simulation.filter(|_| way == "outside") {
                let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.2}));
                assert_eq!(sim["gouge_count"].as_u64() > Some(0), found, "{what}: {}", sim["gouges"]);
            }
            run(&mut s, "cam.op.delete", json!({"id": id}));
        }
    }
}

#[test]
fn a_chamfer_goes_round_the_parts_top_edge_and_the_simulation_takes_it_as_meant() {
    use std::f64::consts::PI;
    // The block, faced and contoured with the 20 mm tool, then its top edge broken.
    let mut s = milling();
    run(&mut s, "cam.tool.create", json!({"tool": chamfer10()}));
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4}));
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 4}));
    assert_eq!(run(&mut s, "cam.op.chamfer", json!({"setup": "setup-1", "tool": 6}))["id"], "op-3");
    // Half a millimetre wide with a 90 degree tool: 0.5 down the wall from the block's top at
    // Z -1, the tip 1 below that, the axis 1 outside the wall, on and off by arcs of 1 (see the
    // strategy's own test for every move).
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-3"}));
    let n = &t["numbers"];
    assert_eq!(
        (n["top"].as_f64(), n["z"].as_f64(), n["width"].as_f64(), n["leg"].as_f64(), n["offset"].as_f64()),
        (Some(-1.0), Some(-2.5), Some(0.5), Some(0.5), Some(1.0)),
        "{t}"
    );
    assert!(about(&n["round"], 200.0 + 2.0 * PI), "{n}");
    assert!(about(&n["entries"][0][0], 1.0) && about(&n["entries"][0][1], -22.0) && n["leads"] == json!([1.0]), "{n}");
    // The model's edge is sharp, and the chamfer is meant: the simulation finds nothing cut into
    // the part, and the chamfer's triangle (0.5 x 0.5 / 2) taken off round 200 mm of edge, as
    // nearly as cells of 0.155 mm can tell.
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1"}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    let ops = sim["operations"].as_array().unwrap();
    assert!(ops.len() == 3 && ops.iter().all(|op| op["skipped"].is_null() && op["gouges"] == 0), "{ops:?}");
    let taken = ops[2]["removed"].as_f64().unwrap();
    assert!((taken - 25.0).abs() < 8.0, "{taken} mm3 by the chamfer");
    // It posts with its tool. Chamfer's form starts with that tool and is offered the drill, whose
    // point is a cone too (decision 0052 of the CAM work), and not the end mill.
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    assert!(posted["text"].as_str().unwrap().contains("T6 M6"), "{posted}");
    let offered: Vec<(u32, bool)> = crate::cmd::manufacture_tools(&s.doc, "chamfer").iter().map(|t| (t.number, t.starts)).collect();
    assert_eq!(offered, vec![(3, false), (6, true)]);
    // The same toolpath made by hand has no such meaning: every move along the wall cuts into
    // the part.
    let by_hand = t["toolpath"].clone();
    run(&mut s, "cam.op.delete", json!({"id": "op-3"}));
    run(&mut s, "cam.op.manual", json!({"setup": "setup-1", "tool": 6, "toolpath": by_hand}));
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1"}));
    assert!(sim["gouge_count"].as_u64().unwrap() >= 8 && sim["gouges"][0]["depth"].as_f64().unwrap() <= 0.5 + 1e-9, "{sim:#}");
    // What can't be chamfered is refused with the reason; another kind's parameters too.
    assert!(refused(&mut s, "cam.op.chamfer", json!({"setup": "setup-1", "tool": 4})).contains("does not cut a chamfer"));
    let too_wide = refused(&mut s, "cam.op.chamfer", json!({"setup": "setup-1", "tool": 6, "chamfer": {"width": 4.5}}));
    assert!(too_wide.contains("is cut 11 mm across on the tool, and tool 6 is 10 mm"), "{too_wide}");
    run(&mut s, "cam.op.chamfer", json!({"setup": "setup-1", "tool": 6}));
    let id = run(&mut s, "cam.data", json!({}))["data"]["setups"][0]["operations"][3]["id"].as_str().unwrap().to_string();
    assert!(refused(&mut s, "cam.op.edit", json!({"id": id, "face": {}})).contains("is a chamfer: it takes `chamfer`, not `face`"));
    run(&mut s, "cam.op.edit", json!({"id": id, "chamfer": {"width": 1.0, "tip_below": 0.5}}));
    let n = run(&mut s, "cam.op.toolpath", json!({"id": id}))["numbers"].clone();
    assert_eq!((n["z"].as_f64(), n["offset"].as_f64(), n["leads"].clone()), (Some(-2.5), Some(0.5), json!([1.5])));

    // Round a disc of 40 the tool goes in arcs, which the simulation cuts as chords a hair
    // inside them: that hair is not a cut into the part. The chamfer's triangle (0.125 mm2)
    // goes once round at a radius of 19.83: 15.6 mm3, as nearly as cells of 0.105 mm can tell.
    let mut disc = Session::default();
    run(&mut disc, "solid.cylinder", json!({"diameter": 40, "height": 10, "body_name": "Disc"}));
    run(&mut disc, "cam.tool.create", json!({"tool": mill20()}));
    run(&mut disc, "cam.tool.create", json!({"tool": chamfer10()}));
    run(&mut disc, "cam.setup.create", json!({"material": "aluminium"}));
    run(&mut disc, "cam.op.face", json!({"setup": "setup-1", "tool": 4}));
    run(&mut disc, "cam.op.contour", json!({"setup": "setup-1", "tool": 4}));
    run(&mut disc, "cam.op.chamfer", json!({"setup": "setup-1", "tool": 6}));
    let sim = run(&mut disc, "cam.simulate", json!({"setup": "setup-1"}));
    assert_eq!(
        (sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64(), sim["body_hit_count"].as_u64()),
        (Some(0), Some(0), Some(0)),
        "{sim:#}"
    );
    let taken = sim["operations"][2]["removed"].as_f64().unwrap();
    assert!((taken - 15.6).abs() < 4.0, "{taken} mm3 by the chamfer round the disc");

    // A plate with a pocket and an island standing in it as high as the plate: just under the
    // top the island is a piece of its own, inside the plate's outline. The chamfer goes round
    // the plate (100 x 80: 360 mm and the four corners' quarter turns of radius 1) and says
    // that the island's edge is left sharp.
    let mut s = plate();
    boxed(&mut s, [10.0, 10.0, 14.0], [80.0, 60.0, 6.0], "cut");
    boxed(&mut s, [40.0, 30.0, 14.0], [20.0, 20.0, 6.0], "join");
    run(&mut s, "cam.tool.create", json!({"tool": chamfer10()}));
    run(&mut s, "cam.op.chamfer", json!({"setup": "setup-1", "tool": 6}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(about(&t["numbers"]["round"], 360.0 + 2.0 * PI) && t["numbers"]["entries"].as_array().is_some_and(|e| e.len() == 1), "{}", t["numbers"]);
    let notes: Vec<&str> = t["notes"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(notes.iter().any(|n| n.starts_with("1 edge(s) inside the part's outline (an island standing in a pocket) left sharp")), "{notes:?}");
}

#[test]
fn a_setup_sheet_lists_what_the_shop_sets_up_and_what_to_check() {
    // The block faced and contoured with the 20 mm tool (T4), and three holes pecked 10 deep with
    // the 10 mm drill (T3).
    let mut s = milling();
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4}));
    // So far there is nothing to check: no notes, and no heading for them.
    let clean = run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}));
    assert_eq!((clean["notes"].clone(), clean["tools"].as_u64(), clean["operations"].as_u64()), (json!([]), Some(1), Some(1)));
    assert!(!clean["html"].as_str().unwrap().contains("To check"));
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 4}));
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": three_holes()}));
    let sheet = run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1", "date": "2026-11-22"}));
    assert_eq!(
        (sheet["tools"].as_u64(), sheet["operations"].as_u64(), sheet["left_out"].as_u64(), sheet["path"].clone()),
        (Some(2), Some(3), Some(0), Value::Null),
        "{sheet:#}"
    );
    let html = sheet["html"].as_str().unwrap();
    let has = |text: &str| assert!(html.contains(text), "no {text:?} in:\n{html}");
    has("Work offset G54 · 2026-11-22");
    has("Unverified program. Prove it out on the machine first: air cut, then single block.");
    has("<tr><th>Stock</th><td>62.00 × 42.00 × 21.00 mm, aluminium</td></tr>");
    has("<tr><th>Part</th><td>60.00 × 40.00 × 20.00 mm</td></tr>");
    has("<tr><th>Work origin</th><td>G54 at the middle of the stock&#39;s top</td></tr>");
    has("<tr><th>Safe heights</th><td>clearance Z 25.00, retract Z 5.00 mm</td></tr>");
    // The tools the operations use, each with the lowest its tip goes: the drill to Z -11, the
    // end mill to the bottom of the block.
    has(
        "<td>10 mm drill</td><td class=\"n\">10.00</td><td class=\"n\">2</td><td class=\"n\">50.00</td><td class=\"n\">3</td><td class=\"n\">3</td><td class=\"n\">-11.00</td>",
    );
    has(
        "<td>20 mm flat end mill</td><td class=\"n\">20.00</td><td class=\"n\">4</td><td class=\"n\">50.00</td><td class=\"n\">4</td><td class=\"n\">4</td><td class=\"n\">-21.00</td>",
    );
    // The operations in the order they run, and the time in all: what each toolpath gives.
    let minutes: f64 =
        ["op-1", "op-2", "op-3"].iter().map(|id| run(&mut s, "cam.op.toolpath", json!({"id": id}))["cut_minutes"].as_f64().unwrap()).sum();
    assert!(about(&sheet["minutes"], minutes), "{} and {minutes}", sheet["minutes"]);
    for (k, name) in ["Face 1", "Contour 2", "Drill 3"].iter().enumerate() {
        has(&format!("<td class=\"n\">{}</td><td>{name}</td>", k + 1));
    }
    // From above: the three holes as the drill's own circles, and the cuts as lines.
    assert_eq!(html.matches("r=\"5.00\" stroke=\"#1f5fbf\"").count(), 3, "{html}");
    assert!(html.contains("<path d=\"M") && html.contains("<circle cx=\"0\" cy=\"0\""));
    // The contour cuts the part free. The model has no holes where the drill goes, and the sheet
    // says what the simulation found.
    assert_eq!(sheet["notes"].as_array().map(Vec::len), Some(2), "{}", sheet["notes"]);
    has("<h2>To check</h2>\n<ul>\n<li>Contour 2: nothing holds a part that is cut all the way down");
    has("<li>The simulation found 3 move(s) that cut into the part, the deepest ");

    // In inches when asked, or when the design is drawn in inches.
    let inch = run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1", "units": "inch"}));
    assert!(
        inch["html"].as_str().unwrap().contains("<td>2.441 × 1.654 × 0.827 in, aluminium</td>") && !inch["html"].as_str().unwrap().contains("2026")
    );
    assert!(refused(&mut s, "cam.setup.sheet", json!({"setup": "setup-1", "units": "furlong"})).contains("mm or inch"));
    assert!(refused(&mut s, "cam.setup.sheet", json!({"setup": "setup-9"})).contains("no setup 'setup-9'"));

    // What is worth checking gets a line: a drill that goes through into what is under the part,
    // a tool that goes deeper than it sticks out of its holder, a cut into the part.
    run(&mut s, "cam.op.edit", json!({"id": "op-3", "drill": {"holes": [[-20, -10]], "depth": 24, "cycle": {"type": "peck", "peck": 5}}}));
    let mut short = mill20();
    short["holder"]["stick_out"] = json!(20.0);
    run(&mut s, "cam.tool.edit", json!({"number": 4, "tool": short}));
    let sheet = run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}));
    let notes: Vec<&str> = sheet["notes"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    let html = sheet["html"].as_str().unwrap();
    assert!(notes.iter().any(|n| n.contains("A tool goes 4 mm below the bottom of the stock")), "{notes:?}");
    assert!(notes.iter().any(|n| n.contains("The simulation found 1 move(s) that cut into the part")), "{notes:?}");
    assert!(html.contains("T4 goes 21.00 mm below the top of the stock and sticks out 20.00 mm from its holder"), "{html}");
    assert!(html.contains("<h2>To check</h2>"));
    // An operation whose toolpath can't be worked out is listed as not in the program.
    for tool in [3, 4] {
        without_numbers(&mut s, tool);
    }
    let sheet = run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}));
    assert_eq!((sheet["left_out"].as_u64(), sheet["minutes"].as_f64()), (Some(3), Some(0.0)));
    assert!(sheet["html"].as_str().unwrap().contains("Not in the program:"));
}

#[test]
fn a_setup_sheet_is_written_to_an_html_file_and_never_over_one_by_surprise() {
    let mut s = milling();
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4}));
    let dir = std::env::temp_dir().join(format!("solidcraft-cam-sheet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("block.html").to_string_lossy().to_string();
    let sheet = run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1", "path": file}));
    assert_eq!(sheet["path"], json!(file));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), sheet["html"].as_str().unwrap());
    assert!(refused(&mut s, "cam.setup.sheet", json!({"setup": "setup-1", "path": file})).contains("could not write the setup sheet"));
    run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1", "path": file, "overwrite": true}));
    // A sheet is a page: another kind of file is refused, and nothing is written.
    let other = dir.join("block.nc").to_string_lossy().to_string();
    assert!(refused(&mut s, "cam.setup.sheet", json!({"setup": "setup-1", "path": other})).contains("an .html file"));
    assert!(!std::path::Path::new(&other).exists());
    // A setup with no operations still has its stock and origin to say.
    run(&mut s, "cam.op.delete", json!({"id": "op-1"}));
    let empty = run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}));
    assert_eq!((empty["tools"].as_u64(), empty["operations"].as_u64()), (Some(0), Some(0)));
    assert!(empty["html"].as_str().unwrap().contains("<tr><th>Stock</th><td>62.00 × 42.00 × 21.00 mm, aluminium</td></tr>"));
}

#[test]
fn a_simulation_finds_a_holder_in_the_stock() {
    // The plate with a pocket 60 x 40, 15 deep: its floor is at Z -16 under the stock's top. The
    // 10 mm end mill sticks 12 out of a holder 40 across, so at the floor the holder's face is
    // at Z -4, in the stock round the pocket wherever the tool is near a wall.
    let mut s = plate();
    boxed(&mut s, [20.0, 20.0, 5.0], [60.0, 40.0, 15.0], "cut");
    let mut held = mill10();
    held["holder"] = json!({"stick_out": 12.0, "segments": [{"length": 30.0, "lower_diameter": 40.0, "upper_diameter": 40.0}]});
    run(&mut s, "cam.tool.edit", json!({"number": 2, "tool": held}));
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [[0, 0]]}}));
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1"}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    let count = sim["body_hit_count"].as_u64().unwrap();
    assert!(count > 0 && sim["operations"][0]["body_hits"].as_u64() == Some(count), "{sim:#}");
    let hits = sim["body_hits"].as_array().unwrap();
    assert!(hits.iter().all(|hit| hit["part"] == "holder" && hit["operation"] == "op-1"), "{hits:?}");
    let deepest = hits.iter().map(|hit| hit["depth"].as_f64().unwrap()).fold(0.0, f64::max);
    assert!((deepest - 4.0).abs() < 1e-9, "{deepest}");
    // The setup sheet gives it as a line to check.
    let sheet = run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}));
    let said = format!("The simulation found {count} move(s) with a tool's shank or holder in material, the deepest 4 mm (the holder), in Pocket 1.");
    assert!(sheet["notes"].as_array().unwrap().iter().any(|note| note == &json!(said)), "{}", sheet["notes"]);
    // Sticking 20 out, the holder stays above the stock, and nothing is found.
    let mut longer = mill10();
    longer["holder"] = json!({"stick_out": 20.0, "segments": [{"length": 30.0, "lower_diameter": 40.0, "upper_diameter": 40.0}]});
    run(&mut s, "cam.tool.edit", json!({"number": 2, "tool": longer}));
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1"}));
    assert_eq!((sim["body_hit_count"].as_u64(), sim["body_hits"].clone()), (Some(0), json!([])));
}

#[test]
fn operations_are_moved_and_copied_within_their_setup() {
    // The block faced, contoured and drilled, in that order: op-1, op-2, op-3.
    let mut s = milling();
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4}));
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 4}));
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": three_holes()}));
    let order = |s: &mut Session| -> Vec<(String, String)> {
        let d = run(s, "cam.data", json!({}));
        let ops = d["data"]["setups"][0]["operations"].as_array().unwrap().clone();
        ops.iter().map(|o| (o["id"].as_str().unwrap().to_string(), o["name"].as_str().unwrap().to_string())).collect()
    };
    let ids = |s: &mut Session| order(s).into_iter().map(|(id, _)| id).collect::<Vec<_>>().join(" ");
    assert_eq!(ids(&mut s), "op-1 op-2 op-3");
    // The drilling first: holes before the part is cut round. The program follows the order.
    let moved = run(&mut s, "cam.op.move", json!({"id": "op-3", "to": 0}));
    assert_eq!((moved["id"].as_str(), moved["setup"].as_str(), moved["operations"].as_u64()), (Some("op-3"), Some("setup-1"), Some(3)));
    assert_eq!(ids(&mut s), "op-3 op-1 op-2");
    let text = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}))["text"].as_str().unwrap().to_string();
    let (drill, mill) = (text.find("T3 M6").unwrap(), text.find("T4 M6").unwrap());
    assert!(drill < mill, "the drill's tool change comes first: {text}");
    // Past the end is the end; to its own place changes nothing; one undo puts a move back.
    run(&mut s, "cam.op.move", json!({"id": "op-3", "to": 99}));
    assert_eq!(ids(&mut s), "op-1 op-2 op-3");
    run(&mut s, "cam.op.move", json!({"id": "op-2", "to": 1}));
    assert_eq!(ids(&mut s), "op-1 op-2 op-3");
    run(&mut s, "cam.op.move", json!({"id": "op-1", "to": 1}));
    assert_eq!(ids(&mut s), "op-2 op-1 op-3");
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(ids(&mut s), "op-1 op-2 op-3");

    // A copy comes right after what it copies, with an id and a name of its own and the same
    // tool and parameters; a second copy takes the next number.
    let copy = run(&mut s, "cam.op.duplicate", json!({"id": "op-2"}));
    assert_eq!((copy["id"].as_str(), copy["operations"].as_u64()), (Some("op-4"), Some(4)));
    run(&mut s, "cam.op.duplicate", json!({"id": "op-2"}));
    let named: Vec<String> = order(&mut s).into_iter().map(|(id, name)| format!("{id} {name}")).collect();
    assert_eq!(named, ["op-1 Face 1", "op-2 Contour 2", "op-5 Contour 2 (3)", "op-4 Contour 2 (2)", "op-3 Drill 3"]);
    let d = run(&mut s, "cam.data", json!({}));
    let ops = &d["data"]["setups"][0]["operations"];
    assert_eq!(
        (ops[1]["operation"].clone(), ops[1]["tool"].clone(), ops[1]["suppressed"].clone()),
        (ops[3]["operation"].clone(), ops[3]["tool"].clone(), ops[3]["suppressed"].clone())
    );
    let same = |a: &str, b: &str, s: &mut Session| {
        run(s, "cam.op.toolpath", json!({"id": a}))["feed_length"] == run(s, "cam.op.toolpath", json!({"id": b}))["feed_length"]
    };
    assert!(same("op-2", "op-4", &mut s));
    // A copy can be given its name, and a changed copy leaves what it was copied from alone.
    let named = run(&mut s, "cam.op.duplicate", json!({"id": "op-3", "name": "Drill again"}));
    run(&mut s, "cam.op.edit", json!({"id": named["id"], "suppressed": true}));
    let d = run(&mut s, "cam.data", json!({}));
    let ops = d["data"]["setups"][0]["operations"].as_array().unwrap();
    assert_eq!(
        (ops[5]["name"].as_str(), ops[5]["suppressed"].as_bool(), ops[4]["suppressed"].as_bool()),
        (Some("Drill again"), Some(true), Some(false))
    );

    // What is not there is said; hostile numbers are refused, not run.
    assert!(refused(&mut s, "cam.op.move", json!({"id": "op-99", "to": 0})).contains("no operation 'op-99'"));
    assert!(refused(&mut s, "cam.op.duplicate", json!({"id": "op-99"})).contains("no operation 'op-99'"));
    assert!(refused(&mut s, "cam.op.move", json!({"id": "op-1", "to": -1})).contains("invalid"));
    assert!(refused(&mut s, "cam.op.move", json!({"id": "op-1"})).contains("to"));
    assert!(refused(&mut s, "cam.op.duplicate", json!({"id": "op-1", "copies": 2})).contains("copies"));
}

#[test]
fn an_inside_contour_goes_round_an_opening_read_from_the_model() {
    use std::f64::consts::PI;
    // The plate (in the WCS X -50 to 50, Y -40 to 40, its top at Z -1 and its bottom at Z -21)
    // with a window 40 x 30 through it about (-15, 0) and a round pocket of 24, 8 deep, about
    // (30, 0). Tool 2 is the 10 mm end mill.
    let mut s = plate();
    boxed(&mut s, [15.0, 25.0, -5.0], [40.0, 30.0, 30.0], "cut");
    run(&mut s, "solid.cylinder", json!({"diameter": 24, "height": 8, "base": [80, 40, 12], "axis": "Z", "operation": "cut", "targets": ["Plate"]}));
    // Round the inside of the window, named by a point in it: nothing is under the point, so the
    // cut goes through, to the plate's bottom. The tool's centre is 5 inside the wall, 30 x 20
    // and 100 round; 21 mm from the stock's top in steps of at most 5 is five levels of 4.2. It
    // comes down over the middle of the front side and leaves the wall by a quarter turn of 1.
    assert_eq!(
        run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 2, "contour": {"side": "inside", "openings": [[-15, 0]]}}))["id"],
        "op-1"
    );
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let n = &t["numbers"];
    assert!(about(&n["round"], 100.0) && about(&n["offset"], 5.0), "{n}");
    let levels = n["levels"].as_array().unwrap();
    assert!(
        levels.len() == 5 && levels.iter().zip([-4.2, -8.4, -12.6, -16.8, -21.0]).all(|(level, z)| about(level, z)) && n["leads"] == json!([1.0]),
        "{n}"
    );
    assert!(about(&n["entries"][0][0], -15.0) && about(&n["entries"][0][1], -10.0), "{n}");
    assert!(
        t["notes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|note| note.as_str().is_some_and(|note| note.contains("a core about 10.0 mm across is left in its middle"))),
        "{}",
        t["notes"]
    );
    // The simulation: the band the tool passes over is the window with its corners left round
    // (1200 less 4 (25 - 25 pi / 4)) less the middle 20 x 10, through the stock's 21 mm; nothing
    // of the plate is cut into.
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.2}));
    assert_eq!(
        (sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64(), sim["body_hit_count"].as_u64()),
        (Some(0), Some(0), Some(0)),
        "{sim:#}"
    );
    let band = (1200.0 - 4.0 * (25.0 - 25.0 * PI / 4.0) - 200.0) * 21.0;
    let removed = sim["operations"][0]["removed"].as_f64().unwrap();
    assert!((removed - band).abs() < 0.015 * band, "{removed} mm3, not {band}");

    // The round pocket is bored by the same operation under its other name, Bore, which is
    // inside whatever side it is given: its floor is under the point, so the cut goes down to
    // it, Z -9, in two levels of 4.5; the path is a circle of radius 7 about the pocket's
    // middle, every turn of the way down an arc about it.
    assert_eq!(
        run(&mut s, "cam.op.bore", json!({"setup": "setup-1", "tool": 2, "contour": {"side": "outside", "openings": [[30, 0]]}}))["id"],
        "op-2"
    );
    let kept = run(&mut s, "cam.data", json!({}))["data"]["setups"][0]["operations"][1].clone();
    assert_eq!(
        (kept["name"].as_str(), kept["operation"]["kind"].as_str(), kept["operation"]["contour"]["side"].as_str()),
        (Some("Bore 2"), Some("contour"), Some("inside"))
    );
    assert!(refused(&mut s, "cam.op.bore", json!({"setup": "setup-1", "tool": 2})).contains("1 to 1000 openings, not 0"));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-2"}));
    assert!(about(&t["numbers"]["round"], 14.0 * PI) && t["numbers"]["levels"] == json!([-4.5, -9.0]), "{}", t["numbers"]);
    let arcs: Vec<&Value> = t["toolpath"]["moves"].as_array().unwrap().iter().filter(|m| m["kind"] == "arc").collect();
    let about_the_middle = arcs.iter().filter(|m| about(&m["center"][0], 30.0) && m["center"][1].as_f64().is_some_and(|y| y.abs() < 1e-9)).count();
    assert!(about_the_middle >= 12 && arcs.iter().all(|m| m["direction"] == "counter_clockwise"), "{about_the_middle} of {}", arcs.len());
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.2}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    // The pocket is more than twice as wide as the tool, whose centre runs 7 from its middle:
    // the tool passes over the ring from 2 to 12 and leaves a core 4 across, which the
    // operation says. 9 mm of that ring from the stock's top, as nearly as the cells can tell.
    assert!(
        t["notes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|note| note.as_str().is_some_and(|note| note.contains("a core about 4.0 mm across is left in its middle"))),
        "{}",
        t["notes"]
    );
    let bored = sim["operations"][1]["removed"].as_f64().unwrap();
    assert!((bored - 140.0 * PI * 9.0).abs() < 0.02 * 140.0 * PI * 9.0, "{bored} mm3");
    // The setup sheet says which side each goes round, in the words its name does not have.
    let sheet = run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}));
    let html = sheet["html"].as_str().unwrap();
    assert!(
        html.contains("<td>Contour 1 <span class=\"note\">inside</span></td>")
            && html.contains("<td>Bore 2 <span class=\"note\">inside contour</span></td>"),
        "{html}"
    );
    // It posts, the helix as arcs with Z on them.
    let text = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}))["text"].as_str().unwrap().to_string();
    assert!(text.lines().any(|line| line.starts_with("G3 ") && line.contains(" Z-")), "{text}");

    // A bottom a little under the part breaks through: the wall is read at the part's own
    // bottom, and the cut goes as far as it was told (21.5 mm in five levels of 4.3).
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"side": "inside", "openings": [[-15, 0]], "bottom": -21.5}}));
    let through = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}))["numbers"]["levels"].clone();
    assert!(through.as_array().is_some_and(|levels| levels.len() == 5) && about(&through[0], -4.3) && about(&through[4], -21.5), "{through}");
    // Under the pocket's floor there is no opening: a bottom there is refused, not cut.
    run(&mut s, "cam.op.edit", json!({"id": "op-2", "contour": {"side": "inside", "openings": [[30, 0]], "bottom": -12}}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-2"}));
    assert!(why.contains("X 30 mm Y 0 mm is not in an opening of the part at Z -12 mm"), "{why}");
    // Given its bottom, the window is cut that far and no further.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"side": "inside", "openings": [[-15, 0]], "bottom": -10}}));
    assert_eq!(run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}))["numbers"]["levels"], json!([-5.0, -10.0]));
    // What it keeps is what it was given.
    let kept = run(&mut s, "cam.data", json!({}))["data"]["setups"][0]["operations"][0]["operation"]["contour"].clone();
    assert_eq!((kept["side"].clone(), kept["openings"].clone(), kept["bottom"].clone()), (json!("inside"), json!([[-15.0, 0.0]]), json!(-10.0)));

    // Openings of different depths are an operation each; a point on the part or beside it is
    // in no opening; an inside contour needs its openings, and an outside one takes none.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"side": "inside", "openings": [[-15, 0], [30, 0]]}}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(why.contains("the openings are cut to different depths (Z -21 mm and Z -9 mm)"), "{why}");
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"side": "inside", "openings": [[45, 35]]}}));
    assert!(refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"})).contains("X 45 mm Y 35 mm is on top of the part, not in an opening"));
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"side": "inside", "openings": [[70, 0]]}}));
    assert!(refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"})).contains("X 70 mm Y 0 mm is not in an opening of the part at Z -21 mm"));
    // (Those two are refused as the operation is changed: nothing of the model is needed to say so.)
    assert!(refused(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"side": "inside"}})).contains("1 to 1000 openings, not 0"));
    assert!(
        refused(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"openings": [[-15, 0]]}})).contains("openings are for an inside contour")
    );
}

#[test]
fn a_setups_openings_are_listed_for_an_inside_contour() {
    use std::f64::consts::PI;
    // The plate (in the WCS X -50 to 50, Y -40 to 40, its top at Z -1 and its bottom at Z -21)
    // with a window 40 x 30 through it about (-15, 0), a round pocket of 24, 8 deep, about
    // (30, 0), a hole of 10 through it about (30, 25), and a recess of 20 x 10, 5 up into its
    // underside about (-15, -30), which is no opening from above.
    let mut s = plate();
    boxed(&mut s, [15.0, 25.0, -5.0], [40.0, 30.0, 30.0], "cut");
    run(&mut s, "solid.cylinder", json!({"diameter": 24, "height": 8, "base": [80, 40, 12], "axis": "Z", "operation": "cut", "targets": ["Plate"]}));
    run(&mut s, "solid.cylinder", json!({"diameter": 10, "height": 30, "base": [80, 65, -5], "axis": "Z", "operation": "cut", "targets": ["Plate"]}));
    boxed(&mut s, [25.0, 5.0, -1.0], [20.0, 10.0, 6.0], "cut");
    let found = run(&mut s, "cam.setup.openings", json!({"id": "setup-1"}));
    let openings = found["openings"].as_array().unwrap();
    // The ones through the part first, the largest first, then the pocket.
    assert_eq!(openings.len(), 3, "{found:#}");
    let (window, hole, pocket) = (&openings[0], &openings[1], &openings[2]);
    assert_eq!((window["through"].clone(), window["bottom"].clone(), window["depth"].clone()), (json!(true), json!(-21.0), json!(20.0)), "{window}");
    assert_eq!((window["size"].clone(), window["diameter"].clone(), window["islands"].clone()), (json!([40.0, 30.0]), json!(null), json!(0)));
    assert!(about(&window["area"], 1200.0) && window["widest"].as_f64().is_some_and(|widest| (widest - 30.0).abs() < 0.05), "{window}");
    let inside = |opening: &Value, x: [f64; 2], y: [f64; 2]| {
        let (px, py) = (opening["at"][0].as_f64().unwrap(), opening["at"][1].as_f64().unwrap());
        px > x[0] && px < x[1] && py > y[0] && py < y[1]
    };
    assert!(inside(window, [-35.0, 5.0], [-15.0, 15.0]), "{window}");
    assert_eq!((hole["through"].clone(), hole["diameter"].clone(), hole["bottom"].clone()), (json!(true), json!(10.0), json!(-21.0)), "{hole}");
    assert!(inside(hole, [25.0, 35.0], [20.0, 30.0]) && about(&hole["area"], 25.0 * PI), "{hole}");
    assert_eq!(
        (pocket["through"].clone(), pocket["diameter"].clone(), pocket["bottom"].clone()),
        (json!(false), json!(24.0), json!(-9.0)),
        "{pocket}"
    );
    assert_eq!((pocket["depth"].clone(), pocket["size"].clone()), (json!(8.0), json!([24.0, 24.0])), "{pocket}");
    // Each is named by its point: a contour round the inside of every one of them is worked out
    // as it is listed, to the bottom it says (with a 6 mm end mill, tool 3, which goes into the
    // hole of 10).
    let mut small = mill10();
    (small["number"], small["name"]) = (json!(3), json!("6 mm flat end mill"));
    (small["geometry"]["diameter"], small["geometry"]["shank_diameter"]) = (json!(6.0), json!(6.0));
    run(&mut s, "cam.tool.create", json!({"tool": small}));
    for (k, opening) in openings.iter().enumerate() {
        let made = run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 3, "contour": {"side": "inside", "openings": [opening["at"]]}}));
        let t = run(&mut s, "cam.op.toolpath", json!({"id": made["id"]}));
        let levels = t["numbers"]["levels"].as_array().unwrap();
        assert!(about(levels.last().unwrap(), opening["bottom"].as_f64().unwrap()), "opening {k}: {}", t["numbers"]);
    }
    // No such setup; and a design with nothing to machine says so.
    assert!(refused(&mut s, "cam.setup.openings", json!({"id": "setup-9"})).contains("no setup 'setup-9'"));
    assert!(refused(&mut s, "cam.setup.openings", json!({"id": "setup-1", "z": 1})).contains("z"));
}

#[test]
fn a_chamfer_of_all_the_edges_breaks_the_rims_of_the_openings_read_from_the_model() {
    use std::f64::consts::PI;
    // The plate (in the WCS X -50 to 50, Y -40 to 40, its top at Z -1) with a pocket 50 x 40,
    // 8 deep, about (-15, 0) and a round post of 12 standing in its middle; a hole of 8 through
    // the plate about (30, 20); and a recess 10 x 10, 1 deep, about (30, -20), which is not as
    // deep as the tool's point goes (1.5 below the edge).
    let mut s = plate();
    boxed(&mut s, [10.0, 20.0, 12.0], [50.0, 40.0, 8.0], "cut");
    run(&mut s, "solid.cylinder", json!({"diameter": 12, "height": 8, "base": [35, 40, 12], "axis": "Z", "operation": "join", "targets": ["Plate"]}));
    run(&mut s, "solid.cylinder", json!({"diameter": 8, "height": 30, "base": [80, 60, -5], "axis": "Z", "operation": "cut", "targets": ["Plate"]}));
    boxed(&mut s, [75.0, 15.0, 19.0], [10.0, 10.0, 1.0], "cut");
    run(&mut s, "cam.tool.create", json!({"tool": chamfer10()}));
    // The outside edge alone, as before: 360 round the plate and a quarter turn of 1 at each
    // corner; the post in the pocket is said to be left sharp.
    assert_eq!(run(&mut s, "cam.op.chamfer", json!({"setup": "setup-1", "tool": 6}))["id"], "op-1");
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(about(&t["numbers"]["round"], 360.0 + 2.0 * PI), "{}", t["numbers"]);
    assert!(
        t["notes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|note| note.as_str().is_some_and(|note| note.contains("left sharp: a chamfer goes round the outside only")))
    );
    // All the edges: 1 inside the pocket's wall (48 x 38: 172), 1 outside the post (a circle of
    // radius 7), 1 inside the hole (a circle of radius 3); the recess is left sharp, and said.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "chamfer": {"edges": "all"}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let n = &t["numbers"];
    assert!(about(&n["round"], 360.0 + 2.0 * PI + 172.0 + 14.0 * PI + 6.0 * PI), "{n}");
    assert_eq!((n["entries"].as_array().map(Vec::len), n["z"].as_f64()), (Some(4), Some(-2.5)), "{n}");
    let notes: Vec<&str> = t["notes"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert_eq!(notes, ["1 opening(s) with something in the way of the tool's point, which goes 1.50 mm below the edge, left sharp"]);
    // The simulation takes every one of them as meant: nothing is cut into the part.
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.2}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    // What it keeps is what it was given, and a word that is no choice of edges is refused.
    let kept = run(&mut s, "cam.data", json!({}))["data"]["setups"][0]["operations"][0]["operation"]["chamfer"].clone();
    assert_eq!(kept["edges"], "all");
    assert!(refused(&mut s, "cam.op.edit", json!({"id": "op-1", "chamfer": {"edges": "inside"}})).contains("unknown variant"));
}

#[test]
fn operations_that_follow_one_another_with_one_tool_keep_it_in_the_program() {
    // The block faced and then contoured with the same 20 mm tool (T4), then drilled (T3).
    let mut s = milling();
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4}));
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 4}));
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": three_holes()}));
    for post in ["haas_mill", "fanuc_mill", "rs274"] {
        let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": post}));
        let text = posted["text"].as_str().unwrap();
        let lines = |word: &str| text.lines().filter(|line| line.split_whitespace().any(|w| w == word)).count();
        // One change to T4 for its two operations and one to T3; the spindle is started and
        // stopped, and the coolant turned on and off, once for each tool.
        assert_eq!((lines("M6"), text.matches("T4 M6").count(), text.matches("T3 M6").count()), (2, 1, 1), "{post}:\n{text}");
        assert_eq!((lines("M3"), lines("M5"), lines("M8"), lines("M9")), (2, 2, 2, 2), "{post}:\n{text}");
    }
    // The contour's toolpath is the same toolpath: it is the program that leaves the change out.
    let contour = run(&mut s, "cam.op.toolpath", json!({"id": "op-2"}));
    assert_eq!(contour["toolpath"]["moves"][0], json!({"kind": "tool_change", "tool": 4}));
    // The simulation and the setup sheet are as they were: each operation with its own tool.
    let sheet = run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}));
    assert_eq!((sheet["tools"].as_u64(), sheet["operations"].as_u64()), (Some(2), Some(3)));
}

#[test]
fn a_simulation_is_cut_any_part_of_the_way_and_says_where_the_tool_is() {
    // The block faced and contoured with the 20 mm tool (T4), and three holes pecked with the
    // 10 mm drill (T3): the program is the three toolpaths one after another.
    let mut s = milling();
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4}));
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 4}));
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": three_holes()}));
    let lengths: Vec<f64> = ["op-1", "op-2", "op-3"]
        .iter()
        .map(|id| {
            let t = run(&mut s, "cam.op.toolpath", json!({"id": id}));
            t["feed_length"].as_f64().unwrap() + t["rapid_length"].as_f64().unwrap()
        })
        .collect();
    let whole = run(&mut s, "cam.simulate", json!({"setup": "setup-1"}));
    let length = whole["length"].as_f64().unwrap();
    // One after another they are as long as each alone and the two ways across between them,
    // at the clearance height: each less than the block's own diagonal and its stock (75 mm).
    let between = length - lengths.iter().sum::<f64>();
    assert!(between > 0.0 && between < 150.0 && whole["along"] == whole["length"] && whole["tool"].is_null(), "{between} in {whole:#}");
    let at = |s: &mut Session, along: f64| run(s, "cam.simulate", json!({"setup": "setup-1", "along": along}));
    // At the start nothing is cut, and the tool is the first operation's, where its toolpath
    // starts.
    let start = at(&mut s, 0.0);
    assert_eq!(
        (start["removed"].as_f64(), start["tool"]["operation"].as_str(), start["tool"]["number"].as_u64()),
        (Some(0.0), Some("op-1"), Some(4))
    );
    assert_eq!(start["tool"]["at"], run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}))["toolpath"]["start"]);
    // Half way through the contour: the facing is done whole, the drill has done nothing, the
    // tool is the contour's, and the contour has removed some of what it will.
    let part = at(&mut s, lengths[0] + 0.5 * lengths[1]);
    assert_eq!(part["operations"][0]["removed"], whole["operations"][0]["removed"]);
    assert_eq!((part["operations"][2]["removed"].as_f64(), part["tool"]["operation"].as_str()), (Some(0.0), Some("op-2")));
    let contoured = (part["operations"][1]["removed"].as_f64().unwrap(), whole["operations"][1]["removed"].as_f64().unwrap());
    assert!(contoured.0 > 0.0 && contoured.0 < contoured.1 && part["tool"]["minutes"].as_f64().is_some_and(|minutes| minutes > 0.0), "{contoured:?}");
    // The further along, the more is removed, never less; all the way is the simulation,
    // number for number.
    let mut removed = 0.0;
    for k in 0..=20 {
        let now = at(&mut s, length * f64::from(k) / 20.0)["removed"].as_f64().unwrap();
        assert!(now >= removed - 1e-9, "{k}: {now} after {removed}");
        removed = now;
    }
    let end = at(&mut s, length);
    for key in ["removed", "over_part", "beside_part", "gouge_count", "gouges", "rapid_hit_count", "body_hit_count", "operations"] {
        assert_eq!(end[key], whole[key], "{key}");
    }
    assert!(end["tool"].is_null());
    // Past the end is the end, before the start the start; what is no number is refused.
    assert_eq!(at(&mut s, 1e9)["removed"], whole["removed"]);
    assert_eq!(at(&mut s, -5.0)["removed"].as_f64(), Some(0.0));
    let why = refused(&mut s, "cam.simulate", json!({"setup": "setup-1", "along": "half"}));
    assert!(why.contains("invalid type: string \"half\", expected f64"), "{why}");
}

#[test]
fn a_contour_in_passes_cuts_a_shoulder_down_to_its_floor() {
    use std::f64::consts::PI;
    // The plate cut down to 12 thick but for a boss 60 x 40 left standing in its middle, 8
    // high: in the WCS the boss is X -30 to 30, Y -20 to 20, its top at Z -1, and the step
    // round it has its floor at Z -9, 20 wide (21 with the stock's millimetre, 29.7 at the
    // corners). Tool 2 is the 10 mm end mill.
    let mut s = plate();
    boxed(&mut s, [0.0, 0.0, 12.0], [100.0, 80.0, 8.0], "cut");
    boxed(&mut s, [20.0, 20.0, 12.0], [60.0, 40.0, 8.0], "join");
    // Round the boss down to the step's floor: the outline read there is the boss's own. One
    // pass reaches 10 from it; six, four tenths of the tool apart, reach 30: past the corners.
    assert_eq!(run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 2, "contour": {"bottom": -9, "passes": 6}}))["id"], "op-1");
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let n = &t["numbers"];
    assert_eq!(
        (n["passes"].as_u64(), n["stepover"].as_f64(), n["offset"].as_f64(), n["levels"].clone()),
        (Some(6), Some(4.0), Some(5.0), json!([-4.5, -9.0])),
        "{n}"
    );
    // The six rounds are 5, 9, 13, 17, 21 and 25 out from the boss: 200 and a turn of each.
    assert!(about(&n["round"], 1200.0 + 180.0 * PI) && n["entries"].as_array().is_some_and(|entries| entries.len() == 6), "{n}");
    // The simulation: nothing of the part is cut into, and all that stands above it afterwards
    // is the boss's own millimetre of stock, 60 x 40.
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.25}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    assert!(about(&sim["over_part"], 2400.0), "{}", sim["over_part"]);
    // With one pass most of the step still stands.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"bottom": -9}}));
    let one = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.25}));
    assert!(one["over_part"].as_f64().is_some_and(|over| over > 2400.0 + 20_000.0), "{}", one["over_part"]);
    // Tabs go with one pass, and a stepover with more than one.
    let edit = |s: &mut Session, contour: Value| refused(s, "cam.op.edit", json!({"id": "op-1", "contour": contour}));
    assert!(edit(&mut s, json!({"passes": 2, "tabs": {"count": 4}})).contains("tabs go with one pass"));
    assert!(edit(&mut s, json!({"stepover": 3})).contains("give the number of passes"));
    assert!(edit(&mut s, json!({"passes": 2, "stepover": 12})).contains("the stepover must be 0.001 mm to the tool's diameter (10 mm)"));
}

#[test]
fn a_reamed_hole_is_fed_in_and_fed_back_out_and_posts_as_g85() {
    // The block with a 10 mm reamer (tool 7) beside its drill: two holes reamed 12 deep from
    // the block's top at Z -1, from R 5.
    let mut s = drilling();
    let mut reamer = drill10();
    (reamer["number"], reamer["name"], reamer["kind"]) = (json!(7), json!("10 mm reamer"), json!("reamer"));
    reamer["geometry"]["tip_angle"] = json!(0.0);
    run(&mut s, "cam.tool.create", json!({"tool": reamer}));
    let reamed = |dwell: f64| json!({"holes": [[-20, -10], [20, -10]], "depth": 12, "cycle": {"type": "ream", "dwell": dwell}});
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 7, "drill": reamed(0.0)}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let holes: Vec<&Value> = t["toolpath"]["moves"].as_array().unwrap().iter().filter(|m| m["kind"] == "drill").collect();
    assert!(holes.len() == 2 && holes.iter().all(|m| m["cycle"] == json!({"type": "ream", "dwell": 0.0})), "{holes:?}");
    // In and back out at the feed: twice the 18 mm from R 5 to Z -13, for each hole.
    assert!(about(&t["feed_length"], 72.0), "{t}");
    // Haas and NIST write it as G85; the Fanuc-style post, which has no cycle for it yet,
    // writes the moves themselves and says so.
    for post in ["haas_mill", "rs274"] {
        let text = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": post}))["text"].as_str().unwrap().to_string();
        assert!(text.contains("G99 G85 X-20. Y-10. Z-13. R5. F") && text.contains("\nX20. Y-10.\nG80"), "{post}:\n{text}");
    }
    let plain = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "fanuc_mill"}));
    assert!(!plain["text"].as_str().unwrap().contains("G85"), "{}", plain["text"]);
    assert!(
        plain["notes"].as_array().unwrap().iter().any(|n| n.as_str().is_some_and(|n| n.contains("plain moves") && n.contains("G85"))),
        "{}",
        plain["notes"]
    );
    // The setup sheet calls it what it is.
    let sheet = run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}));
    assert!(sheet["html"].as_str().unwrap().contains("<td>Drill 1 <span class=\"note\">ream</span></td>"), "{}", sheet["html"]);
    // With a dwell at the bottom it is G89 on the Haas.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "drill": reamed(0.5)}));
    let text = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}))["text"].as_str().unwrap().to_string();
    assert!(text.contains("G99 G89 X-20. Y-10. Z-13. R5. P0.500 F"), "{text}");
    // Drill's form is offered both tools, and told which one reams.
    let offered: Vec<(u32, bool)> = crate::cmd::manufacture_tools(&s.doc, "drill").iter().map(|t| (t.number, t.reams)).collect();
    assert_eq!(offered, vec![(3, false), (7, true)]);
    // A dwell that is no dwell is refused when the toolpath is worked out, as a drilled hole's is.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "drill": reamed(-1.0)}));
    assert!(refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"})).contains("dwell must be 0 to"));
}

#[test]
fn slots_are_found_on_the_model_and_milled_along_their_middle() {
    use std::f64::consts::PI;
    // The plate (X -50 to 50, Y -40 to 40 in the WCS, its top at Z -1, the 10 mm end mill as
    // tool 2) with slots drawn the way a user draws them, a slot in a sketch cut with an extrude:
    // from its top, 6 deep, a straight one 10 wide from (-30, -25) to (10, -25) and a curved one
    // 8 wide, a quarter turn of radius 18 about (-15, 5) from (-15, 23) round to (-33, 5); and
    // through it, a straight one 12 wide from (35, -10) to (35, 20). A round hole of 8 through
    // it and a square pocket beside them are not slots.
    let mut s = plate();
    run(&mut s, "sketch.create", json!({"plane": "XY", "offset": 20}));
    run(&mut s, "sketch.slot.center_to_center", json!({"p0": [20, 15], "p1": [60, 15], "width": 10}));
    let through = [35.0 - 18.0 * (PI / 4.0).cos(), 45.0 + 18.0 * (PI / 4.0).sin()];
    run(&mut s, "sketch.slot.arc_three_point", json!({"start": [35, 63], "through": through, "end": [17, 45], "width": 8}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"distance": 6, "direction": "negative", "operation": "cut", "profiles": "all"}));
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.slot.center_to_center", json!({"p0": [85, 30], "p1": [85, 60], "width": 12}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"through_all": true, "direction": "symmetric", "operation": "cut", "profiles": "all"}));
    run(&mut s, "solid.cylinder", json!({"diameter": 8, "height": 30, "base": [60, 55, -5], "operation": "cut", "targets": ["Plate"]}));
    boxed(&mut s, [55.0, 30.0, 14.0], [15.0, 12.0, 6.0], "cut");

    // Found: the one through the part first, then the two with floors, the larger first. The
    // hole and the pocket are not offered.
    let found = run(&mut s, "cam.setup.slots", json!({"id": "setup-1"}));
    let slots = found["slots"].as_array().unwrap();
    assert_eq!(slots.len(), 3, "{found:#}");
    let numbers = |slot: &Value| ["bottom", "depth", "width", "length"].map(|key| slot[key].as_f64().unwrap());
    let near = |got: [f64; 4], want: [f64; 4]| got.iter().zip(want).all(|(got, want)| (got - want).abs() < 1e-6);
    let kinds: Vec<(bool, bool)> = slots.iter().map(|slot| (slot["through"] == true, slot["curved"] == true)).collect();
    assert_eq!(kinds, vec![(true, false), (false, false), (false, true)], "{found:#}");
    assert!(near(numbers(&slots[0]), [-21.0, 20.0, 12.0, 30.0]), "{found:#}");
    assert!(near(numbers(&slots[1]), [-7.0, 6.0, 10.0, 40.0]), "{found:#}");
    assert!(near(numbers(&slots[2]), [-7.0, 6.0, 8.0, 9.0 * PI]), "{found:#}");
    assert_eq!(crate::cmd::manufacture_slots(&s, "setup-1").unwrap().len(), 3);
    let at = |k: usize| slots[k]["at"].clone();

    // The straight one with a floor, with the tool as wide as it: two levels of 3.5, each two
    // lengths of the slot down the ramp (40 x tan 3 degrees is 2.1 a length) and one at the level.
    assert_eq!(run(&mut s, "cam.op.slot", json!({"setup": "setup-1", "tool": 2, "slot": {"slots": [at(1)]}}))["id"], "op-1");
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let n = &t["numbers"];
    assert!(about(&n["levels"][0][0], -3.5) && about(&n["levels"][0][1], -7.0) && n["levels"][0].as_array().unwrap().len() == 2, "{n}");
    assert!(n["legs"] == json!([2]) && about(&n["widths"][0], 10.0) && about(&n["lengths"][0], 40.0) && about(&n["stepdown"], 5.0), "{n}");
    assert!(n["left"][0].as_f64().unwrap().abs() < 1e-6 && t["notes"] == json!([]), "{t}");
    assert!((t["feed_length"].as_f64().unwrap() - (5.0 + 4.0 * 40.0_f64.hypot(1.75) + 80.0)).abs() < 1e-6, "{}", t["feed_length"]);

    // The one through the part, to a millimetre under it, with the same tool: narrower than
    // the slot by 2, so a millimetre stays on each wall, and the operation says so.
    let under = json!({"slots": [at(0)], "bottom": -22});
    assert_eq!(run(&mut s, "cam.op.slot", json!({"setup": "setup-1", "tool": 2, "slot": under}))["id"], "op-2");
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-2"}));
    let n = &t["numbers"];
    assert!(n["levels"][0].as_array().unwrap().len() == 5 && about(&n["levels"][0][4], -22.0) && n["legs"] == json!([3]), "{n}");
    assert!((n["left"][0].as_f64().unwrap() - 1.0).abs() < 1e-6, "{n}");
    let note = t["notes"][0].as_str().unwrap();
    assert!(note.contains("is narrower than the slot at") && note.contains("1.000 mm stays on each wall"), "{note}");

    // The curved one with an 8 mm tool (tool 6), as wide as it: along its arc, 9 pi long, two
    // levels of 3.5, each three lengths down the ramp (9 pi x tan 3 degrees is 1.48 a length).
    let mut mill8 = mill10();
    (mill8["number"], mill8["name"]) = (json!(6), json!("8 mm flat end mill"));
    (mill8["geometry"]["diameter"], mill8["geometry"]["shank_diameter"]) = (json!(8.0), json!(8.0));
    run(&mut s, "cam.tool.create", json!({"tool": mill8}));
    assert_eq!(run(&mut s, "cam.op.slot", json!({"setup": "setup-1", "tool": 6, "slot": {"slots": [at(2)]}}))["id"], "op-3");
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-3"}));
    let n = &t["numbers"];
    assert!(n["legs"] == json!([3]) && (n["lengths"][0].as_f64().unwrap() - 9.0 * PI).abs() < 1e-6 && about(&n["stepdown"], 4.0), "{n}");
    assert!(n["levels"][0].as_array().unwrap().len() == 2 && n["left"][0].as_f64().unwrap().abs() < 1e-6 && t["notes"] == json!([]), "{t}");
    let arcs = t["toolpath"]["moves"].as_array().unwrap().iter().filter(|m| m["kind"] == "arc").count();
    assert_eq!(arcs, 8, "three lengths of ramp and one at the level, for each of two levels");

    // Simulated: nothing of the part is cut into by any of the three, tools as wide as their
    // slots among them, and what each of those removes is its slot, 7 deep from the stock's
    // top, as near as the cells are: (40 x 10 + 25 pi) x 7 = 3349.8 and (9 pi x 8 + 16 pi) x 7 = 1935.2.
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.25}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    let removed = |k: usize| sim["operations"][k]["removed"].as_f64().unwrap();
    assert!((removed(0) - (400.0 + 25.0 * PI) * 7.0).abs() < 30.0, "{}", removed(0));
    assert!((removed(2) - (72.0 * PI + 16.0 * PI) * 7.0).abs() < 30.0, "{}", removed(2));
    // All three post, and the program reads back as written.
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    assert!(posted["text"].as_str().unwrap().contains("Z-1.75"), "{}", posted["text"]);

    // What is not a slot is refused when its toolpath is asked for, with what it is; so is a
    // tool wider than the slot. The hole is at (10, 15) in the WCS.
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    run(&mut s, "cam.op.slot", json!({"setup": "setup-1", "tool": 2, "slot": {"slots": [[10, 15]]}}));
    assert!(refused(&mut s, "cam.op.toolpath", json!({"id": "op-4"})).contains("it is round: drill it or bore it"));
    run(&mut s, "cam.op.edit", json!({"id": "op-4", "tool": 4, "slot": {"slots": [at(1)]}}));
    let wide = refused(&mut s, "cam.op.toolpath", json!({"id": "op-4"}));
    assert!(wide.contains("tool 4 (20 mm across) is wider than the slot at") && wide.contains("use a narrower tool"), "{wide}");
    // Its parameters are its own, and checked when they are given.
    assert!(
        refused(&mut s, "cam.op.edit", json!({"id": "op-4", "pocket": {"pockets": [[0, 0]]}}))
            .contains("is a slot operation: it takes `slot`, not `pocket`")
    );
    assert!(
        refused(&mut s, "cam.op.slot", json!({"setup": "setup-1", "tool": 2, "slot": {"slots": []}}))
            .contains("a slot operation cuts 1 to 1000 slots, not 0")
    );
    assert!(
        refused(&mut s, "cam.op.slot", json!({"setup": "setup-1", "tool": 2, "slot": {"slots": [[0, 0]], "ramp_angle": 2}}))
            .contains("the ramp angle must be 0.5 to 30 degrees")
    );
    // Slot's form is offered the drill too (tool 3), and starts with none but the end mills.
    run(&mut s, "cam.tool.create", json!({"tool": drill10()}));
    let mut offered: Vec<(u32, bool)> = crate::cmd::manufacture_tools(&s.doc, "slot").iter().map(|t| (t.number, t.starts)).collect();
    offered.sort_unstable();
    assert_eq!(offered, vec![(2, true), (3, false), (4, true), (6, true)]);
    // Made with the drill, as wide as the first slot, its warnings are in the form, the toolpath, the program and the sheet.
    let words = ["is a drill, not made to cut a slot", "above its tip: below that it leaves stock on the wall"];
    let params = json!({"setup": "setup-1", "tool": 3, "slot": {"slots": [[-10, -25]], "rpm": 2000, "feed": 500}});
    let preview = crate::cmd::manufacture_preview(&s, "cam.op.slot", &params).unwrap();
    assert!(preview.warnings.len() == 2 && preview.warnings.iter().zip(words).all(|(w, words)| w.about == About::Tool && w.text.contains(words)));
    let other: Vec<Value> = run(&mut s, "cam.data", json!({}))["data"]["setups"][0]["operations"].as_array().unwrap().clone();
    for op in other {
        run(&mut s, "cam.op.delete", json!({"id": op["id"]}));
    }
    let id = run(&mut s, "cam.op.slot", params)["id"].clone();
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "units": "mm"}));
    for value in [run(&mut s, "cam.op.toolpath", json!({"id": id})), posted, run(&mut s, "cam.setup.sheet", json!({"setup": "setup-1"}))] {
        assert_eq!(words.map(|words| value["notes"].to_string().matches(words).count()), [1, 1], "{}", value["notes"]);
    }
}

#[test]
fn openings_read_lately_are_kept_and_read_again_when_the_model_changes() {
    // The plate with a window 40 x 30 through it about (-15, 0), and a contour round its inside
    // with the 10 mm tool: 30 x 20 and 100 round.
    let mut s = plate();
    boxed(&mut s, [15.0, 25.0, -5.0], [40.0, 30.0, 30.0], "cut");
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 2, "contour": {"side": "inside", "openings": [[-15, 0]]}}));
    let worked = |s: &mut Session| run(s, "cam.op.toolpath", json!({"id": "op-1"}));
    let first = worked(&mut s);
    assert!(about(&first["numbers"]["round"], 100.0), "{}", first["numbers"]);
    // Asked again, and after a change that leaves the window as it was (a speed), it is the same
    // toolpath but for what was changed: the window is not read from the model again.
    assert_eq!(worked(&mut s), first);
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"side": "inside", "openings": [[-15, 0]], "rpm": 3000}}));
    let faster = worked(&mut s);
    assert!(about(&faster["numbers"]["round"], 100.0) && about(&faster["numbers"]["rpm"], 3000.0), "{}", faster["numbers"]);
    assert_eq!(faster["toolpath"]["start"], first["toolpath"]["start"]);
    // The window made 10 longer: what was kept is of another model, and the contour goes round
    // the window as it is now, 40 x 20 and 120 round.
    boxed(&mut s, [55.0, 25.0, -5.0], [10.0, 30.0, 30.0], "cut");
    assert!(about(&worked(&mut s)["numbers"]["round"], 120.0));
    // A point that is in no opening is refused each time it is asked: a refusal is never kept.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"side": "inside", "openings": [[40, 30]]}}));
    for _ in 0..2 {
        let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
        assert!(why.contains("X 40 mm Y 30 mm is on top of the part, not in an opening"), "{why}");
    }
}

#[test]
fn the_designs_tools_are_listed_by_number_and_searched_by_words() {
    // The block's 10 mm drill (T3), then a 20 mm end mill (T4) that a facing uses and a 10 mm
    // end mill (T2).
    let mut s = drilling();
    run(&mut s, "cam.tool.create", json!({"tool": mill20()}));
    run(&mut s, "cam.tool.create", json!({"tool": mill10()}));
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4}));
    let numbers = |listed: &Value| listed["tools"].as_array().unwrap().iter().map(|tool| tool["number"].as_u64().unwrap()).collect::<Vec<_>>();
    let all = run(&mut s, "cam.tool.list", json!({}));
    assert_eq!((numbers(&all), all["of"].as_u64()), (vec![2, 3, 4], Some(3)));
    assert_eq!(
        all["tools"][2],
        json!({"reference": 4, "number": 4, "name": "20 mm flat end mill", "kind": "flat_end_mill", "diameter": 20.0, "flutes": 4, "flute_length": 30.0,
               "overall_length": 100.0, "stick_out": 50.0, "operations": 1})
    );
    assert_eq!((all["tools"][0]["operations"].as_u64(), all["tools"][1]["kind"].as_str()), (Some(0), Some("drill")));
    // Every word must be found, in any case: in the name, the kind, the number as T3 or the
    // diameter. No words list every tool.
    for (search, found) in [
        ("flat", vec![2, 4]),
        ("FLAT 10", vec![2]),
        ("drill", vec![3]),
        ("t4", vec![4]),
        ("  ", vec![2, 3, 4]),
        ("ball", vec![]),
        ("end mill 20", vec![4]),
        ("10", vec![2, 3]),
    ] {
        let listed = run(&mut s, "cam.tool.list", json!({"search": search}));
        assert_eq!((numbers(&listed), listed["of"].as_u64()), (found, Some(3)), "{search:?}");
    }
    assert_eq!(crate::cmd::manufacture_tool_rows(&crate::cmd::manufacture_data(&s.doc).unwrap(), "mill").len(), 2);
    assert!(refused(&mut s, "cam.tool.list", json!({"search": 5})).contains("parameters"));
    // A design with no Manufacture data has no tools to list.
    assert_eq!(run(&mut Session::default(), "cam.tool.list", json!({})), json!({"tools": [], "of": 0}));
}

#[test]
fn a_program_stops_if_asked_before_every_tool_change_but_the_first() {
    // The block faced with the 20 mm end mill (tool 4) and drilled with the 10 mm drill (tool 3):
    // two tools, one change between them.
    let mut s = milling();
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4}));
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": three_holes()}));
    let posted = |s: &mut Session, params: Value| run(s, "cam.post", params)["text"].as_str().unwrap().to_string();
    // The Haas post: an optional stop after the trip home and before the second tool; none
    // before the first, and none when the program is asked for none.
    let haas = posted(&mut s, json!({"setup": "setup-1", "post": "haas_mill"}));
    assert!(haas.contains("\nG28 G91 Z0.\nG90\nM1\n(DRILL 2)\nT3 M6 (10 MM DRILL)\n"), "{haas}");
    assert_eq!(haas.matches("\nM1\n").count(), 1, "{haas}");
    assert!(haas.find("T4 M6").is_some_and(|first| first < haas.find("\nM1\n").unwrap_or(0)), "{haas}");
    let without = posted(&mut s, json!({"setup": "setup-1", "post": "haas_mill", "optional_stop": false}));
    assert!(!without.contains("M1\n") && without.lines().count() + 1 == haas.lines().count(), "{without}");
    // The NIST post has no word for it; the Fanuc-style post numbers the line like any other.
    assert!(!posted(&mut s, json!({"setup": "setup-1", "post": "rs274"})).contains("M1"));
    let fanuc = posted(&mut s, json!({"setup": "setup-1", "post": "fanuc_mill"}));
    assert_eq!(fanuc.lines().filter(|line| line.ends_with(" M1")).count(), 1, "{fanuc}");
    // A form is told which posts have one.
    let stops = |id: &str| crate::cmd::manufacture_post_library(None).posts.iter().any(|post| post.id == id && post.optional_stop);
    assert_eq!(["haas_mill", "fanuc_mill", "rs274"].map(stops), [true, true, false]);
    assert!(refused(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "optional_stop": "yes"})).contains("parameters"));
}

#[test]
fn a_program_names_its_operations_and_its_tools_unless_asked_not_to() {
    // The block faced and contoured with the 20 mm end mill (tool 4), the contour named by
    // hand, then drilled with the 10 mm drill (tool 3). The design has a tool the setup never
    // takes too, and an operation that is switched off.
    let mut s = milling();
    run(&mut s, "cam.tool.create", json!({"tool": mill10()}));
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4}));
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 4, "name": "Outside (rough), 50%"}));
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": three_holes()}));
    let off = run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 2, "name": "Switched off"}));
    run(&mut s, "cam.op.edit", json!({"id": off["id"], "suppressed": true}));
    let haas = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    let text = haas["text"].as_str().unwrap();
    // The tools at the program's start, in the order it takes them: not the one it never takes.
    assert!(
        text.contains("(PROVE OUT FIRST: AIR CUT, SINGLE BLOCK)\n(T4 20 MM FLAT END MILL - DIA 20.)\n(T3 10 MM DRILL - DIA 10.)\nG17 "),
        "{text}"
    );
    assert!(!text.contains("10 MM FLAT END MILL") && !text.contains("SWITCHED OFF"), "{text}");
    // Each operation's name where it starts: right before its tool's line, which names the
    // tool, or before its own first line where it keeps the tool of the one before. A name is
    // written as a control takes a comment: no parenthesis and no % in it.
    assert!(text.contains("\nG90\n(FACE 1)\nT4 M6 (20 MM FLAT END MILL)\nS3183 M3\n"), "{text}");
    assert!(text.contains("\nG0 Z5.\nZ25.\n(OUTSIDE ROUGH 50)\nG0 X2. Y-33.\nZ5.\n"), "{text}");
    assert!(text.contains("\nG28 G91 Z0.\nG90\nM1\n(DRILL 3)\nT3 M6 (10 MM DRILL)\nS3183 M3\n"), "{text}");
    // All there is to say is that the contour cuts the part free, and that the block has no holes where they are drilled.
    let notes = haas["notes"].as_array().unwrap();
    assert!(notes.len() == 2 && notes[0].as_str().unwrap().contains("nothing holds a part that is cut all the way down"), "{haas}");
    assert!(notes[1].as_str().unwrap().starts_with("The simulation found 3 move(s) that cut into the part"), "{haas}");
    // The diameters are in the program's units.
    let inch = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "units": "inch"}));
    let inch = inch["text"].as_str().unwrap();
    assert!(inch.contains("\n(T4 20 MM FLAT END MILL - DIA 0.7874)\n(T3 10 MM DRILL - DIA 0.3937)\nG17 "), "{inch}");
    // The other posts say the same: on numbered lines, or as the names were typed.
    let fanuc = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "fanuc_mill"}));
    let fanuc = fanuc["text"].as_str().unwrap();
    for said in [" (T3 10 MM DRILL - DIA 10.)", " (OUTSIDE ROUGH 50)", " T3 M6 (10 MM DRILL)"] {
        assert_eq!(fanuc.lines().filter(|line| line.starts_with('N') && line.ends_with(said)).count(), 1, "{said}:\n{fanuc}");
    }
    let reference = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "rs274"}));
    let reference = reference["text"].as_str().unwrap();
    for said in ["(T4 20 mm flat end mill - DIA 20.)", "(Face 1)", "(Outside rough 50)", "T3 M6 (10 mm drill)"] {
        assert_eq!(reference.lines().filter(|line| *line == said).count(), 1, "{said}:\n{reference}");
    }
    // Asked for none: the two lines that say the program is unverified are all it says. Every
    // other line is the same but the one after a name, which need not say again how it moves.
    let without = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "comments": false}));
    let bare = without["text"].as_str().unwrap();
    assert_eq!(
        bare.lines().filter(|line| line.contains('(')).collect::<Vec<_>>()[1..],
        ["(UNVERIFIED OUTPUT FROM SOLIDCRAFT CAM)", "(PROVE OUT FIRST: AIR CUT, SINGLE BLOCK)"]
    );
    let words = |program: &str| {
        program.lines().filter(|line| !line.starts_with('(')).map(|line| line.split(" (").next().unwrap_or(line).to_string()).collect::<Vec<_>>()
    };
    let differing: Vec<(String, String)> = words(bare).into_iter().zip(words(text)).filter(|(quiet, said)| quiet != said).collect();
    assert_eq!(differing, [("X2. Y-33.".to_string(), "G0 X2. Y-33.".to_string())]);
    assert_eq!(words(bare).len(), words(text).len());
    assert_eq!((without["lines"].as_u64().unwrap() + 5, &without["moves"]), (haas["lines"].as_u64().unwrap(), &haas["moves"]));
    assert!(refused(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "comments": "none"})).contains("parameters"));
}

#[test]
fn post_says_each_thing_found_at_the_line_its_move_ends_on() {
    // Decision 0068 of the CAM work. A block 60 x 40 x 20 drilled 5 mm deep, to the tip, at three places where it has no
    // holes, a drill each: three gouges. The setup's origin is its stock's top centre (the block's (30, 20, 21)), so the
    // holes are at X 10, 20 and 30, Y 10. The second and third drills keep the tool the first took: their tool changes go
    // from the program, and each thing found is still at its own hole's line.
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 60, "width": 40, "height": 20, "corner": [0, 0, 0], "body_name": "Block"}));
    let mut drill = tool(1);
    drill["kind"] = json!("drill");
    drill["geometry"]["tip_angle"] = json!(118f64.to_radians());
    drill["geometry"]["flute_length"] = json!(40.0);
    run(&mut s, "cam.tool.create", json!({"tool": drill}));
    run(&mut s, "cam.setup.create", json!({"material": "aluminium"}));
    for x in [10, 20, 30] {
        let at = json!({"holes": [[x, 10]], "depth": 5, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}, "rpm": 1000, "feed": 100});
        run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 1, "drill": at}));
    }
    for post in ["haas_mill", "fanuc_mill"] {
        let program = crate::cmd::manufacture_program(&s, &json!({"setup": "setup-1", "post": post})).unwrap();
        let lines: Vec<&str> = program.text.lines().collect();
        let found: Vec<(&str, crate::cmd::FindingKind)> = program.findings.iter().map(|f| (f.operation.as_str(), f.finding.kind)).collect();
        let gouge = crate::cmd::FindingKind::Gouge;
        assert_eq!(found, [("Drill 1", gouge), ("Drill 2", gouge), ("Drill 3", gouge)], "{post}");
        for (f, x) in program.findings.iter().zip(["X10.", "X20.", "X30."]) {
            let line = f.line.and_then(|n| lines.get(n - 1)).unwrap_or_else(|| panic!("{post}: {f:?}"));
            assert!(line.split_whitespace().any(|w| w == x) && line.split_whitespace().any(|w| w == "Y10."), "{post}: {line}");
        }
        // One tool change only.
        assert_eq!(lines.iter().filter(|line| line.contains("M6")).count(), 1, "{post}");
    }
}

/// What the simulation found, as the sheet, the program and its form say it: the same in all three.
fn found_everywhere(s: &mut Session, what: &str) -> Vec<String> {
    let setup = "setup-1";
    let params = json!({"setup": setup, "post": "haas_mill"});
    let found = |notes: Vec<String>| -> Vec<String> {
        let ours = |n: &String| n.starts_with("The simulation") || n.starts_with("A tool goes") || n.contains(" was not simulated: ");
        notes.into_iter().filter(ours).collect()
    };
    let notes = |value: &Value| value["notes"].as_array().unwrap().iter().map(|n| n.as_str().unwrap().to_string()).collect::<Vec<_>>();
    let sheet = found(notes(&run(s, "cam.setup.sheet", json!({"setup": setup}))));
    let form = found(crate::cmd::manufacture_program(s, &params).unwrap().notes);
    let posted = found(notes(&run(s, "cam.post", params.clone())));
    // Another choice of the form is another program, and the same is found.
    let mut other = params;
    other["program_number"] = json!(77);
    let again = found(crate::cmd::manufacture_program(s, &other).unwrap().notes);
    assert_eq!((&posted, &form, &again), (&sheet, &sheet, &sheet), "{what}");
    sheet
}

#[test]
fn a_program_and_its_form_say_what_the_simulation_finds_as_the_sheet_does_after_every_change() {
    // As in `a_simulation_finds_a_holder_in_the_stock`.
    let mut s = plate();
    boxed(&mut s, [20.0, 20.0, 5.0], [60.0, 40.0, 15.0], "cut");
    let held = |stick_out: f64| {
        let mut tool = mill10();
        tool["holder"] = json!({"stick_out": stick_out, "segments": [{"length": 30.0, "lower_diameter": 40.0, "upper_diameter": 40.0}]});
        json!({"number": 2, "tool": tool})
    };
    run(&mut s, "cam.tool.edit", held(12.0));
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [[0, 0]]}}));
    let holder = found_everywhere(&mut s, "a holder in the stock");
    assert!(holder.len() == 1 && holder[0].contains("the deepest 4 mm (the holder), in Pocket 1."), "{holder:?}");
    // Its tool changed, and changed back: each time what is true then.
    run(&mut s, "cam.tool.edit", held(20.0));
    assert!(found_everywhere(&mut s, "a longer tool").is_empty());
    run(&mut s, "cam.tool.edit", held(12.0));
    assert_eq!(found_everywhere(&mut s, "a short tool again"), holder);
    // Its name.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "name": "Roughing"}));
    let named = found_everywhere(&mut s, "another name");
    assert!(named.len() == 1 && named[0].ends_with("(the holder), in Roughing."), "{named:?}");
    // The model: a hole 4 deep in the part beside the pocket is a cut into it, and is none where the model has an
    // opening there, 10 deep; and is one again when that is undone.
    run(&mut s, "cam.tool.edit", held(20.0));
    assert!(found_everywhere(&mut s, "a longer tool, named").is_empty());
    let drill =
        json!({"setup": "setup-1", "tool": 2, "drill": {"holes": [[0, 35]], "top": 0.0, "depth": 5.0, "cycle": {"type": "drill", "dwell": 0}}});
    run(&mut s, "cam.op.drill", drill);
    let drilled = found_everywhere(&mut s, "a hole the model has not");
    assert!(drilled.len() == 1 && drilled[0].starts_with("The simulation found 1 move(s) that cut into the part"), "{drilled:?}");
    boxed(&mut s, [40.0, 65.0, 10.0], [20.0, 15.0, 15.0], "cut");
    assert!(found_everywhere(&mut s, "the model has it now").is_empty());
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(found_everywhere(&mut s, "and not any more"), drilled);
    // Switched off it is no part of the program.
    run(&mut s, "cam.op.edit", json!({"id": "op-2", "suppressed": true}));
    assert!(found_everywhere(&mut s, "switched off").is_empty());
}

#[test]
fn a_program_says_what_the_simulation_leaves_out_and_finds_with_the_bodies_that_are_shown() {
    // A hole that the model does not have is cut into the part, and a tap is left out: both are said.
    let mut s = drilling();
    run(&mut s, "cam.tool.create", json!({"tool": tap6()}));
    let drill = |tool: u32, cycle: Value| json!({"setup": "setup-1", "tool": tool, "drill": {"holes": [[0, 0]], "depth": 10, "cycle": cycle}});
    run(&mut s, "cam.op.drill", drill(3, json!({"type": "drill", "dwell": 0})));
    let cut = found_everywhere(&mut s, "a drill");
    assert!(cut.len() == 1 && cut[0].starts_with("The simulation found 1 move(s) that cut into the part"), "{cut:?}");
    run(&mut s, "cam.op.drill", drill(5, json!({"type": "tap", "pitch": 1.0})));
    let tapped = found_everywhere(&mut s, "and a tap");
    assert!(tapped.len() == 2 && tapped[0] == cut[0] && tapped[1].contains("Drill 2 was not simulated: "), "{tapped:?}");
    // With another tap it is left out for that one, and nothing else is another.
    let mut other = tap6();
    (other["number"], other["length_offset"], other["diameter_offset"]) = (json!(8), json!(8), json!(8));
    run(&mut s, "cam.tool.create", json!({"tool": other}));
    run(&mut s, "cam.op.edit", json!({"id": "op-2", "tool": 8}));
    let again = found_everywhere(&mut s, "another tap");
    assert!(again.len() == 2 && again[0] == cut[0] && again[1].contains("Drill 2 was not simulated: ") && again[1] != tapped[1], "{again:?}");
    run(&mut s, "cam.op.edit", json!({"id": "op-2", "tool": 5}));
    assert_eq!(found_everywhere(&mut s, "the first tap"), tapped);
    // The setup lists no bodies. With another one shown its stock and its zero are others, and the hole is in the air
    // between the two. Hidden, it is as it was; and shown again.
    run(&mut s, "solid.box", json!({"length": 5, "width": 5, "height": 20, "corner": [200, 0, 0], "body_name": "Far"}));
    let both = found_everywhere(&mut s, "two bodies");
    assert_eq!(both, tapped[1..], "nothing is cut into");
    show(&mut s, "Far", false);
    assert_eq!(found_everywhere(&mut s, "one of them hidden"), tapped);
    show(&mut s, "Far", true);
    assert_eq!(found_everywhere(&mut s, "shown again"), both);
}

#[test]
fn a_program_tells_what_to_check_from_what_is_only_worth_knowing() {
    // A drill faster than the mill turns, whose speed is brought down: worth knowing. A hole that the model does not
    // have, and an end mill that drills: to check.
    let mut s = drilling();
    let mut fast = run(&mut s, "cam.data", json!({}))["data"]["tools"].as_array().unwrap().iter().find(|t| t["number"] == 3).cloned().unwrap();
    fast["cutting_data"][0]["surface_speed"] = json!(900.0);
    run(&mut s, "cam.tool.edit", json!({"number": 3, "tool": fast}));
    run(
        &mut s,
        "cam.op.drill",
        json!({"setup": "setup-1", "tool": 3, "drill": {"holes": [[0, 0]], "depth": 5, "cycle": {"type": "drill", "dwell": 0}}}),
    );
    let worked = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let noted = worked["notes"].as_array().unwrap().iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>();
    assert_eq!(noted.len(), 1, "{noted:?}");
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    let form = crate::cmd::manufacture_program(&s, &json!({"setup": "setup-1", "post": "haas_mill"})).unwrap();
    let lines = |key: &str| posted[key].as_array().unwrap().iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>();
    let (notes, warnings) = (lines("notes"), lines("warnings"));
    assert_eq!((&form.notes, &form.warnings), (&notes, &warnings));
    assert!(warnings.iter().all(|warning| notes.contains(warning)), "{warnings:?}");
    assert!(warnings.iter().any(|w| w.starts_with("The simulation found 1 move(s) that cut into the part")), "{warnings:?}");
    assert!(notes.iter().any(|n| n.contains(&noted[0])) && !warnings.iter().any(|w| w.contains(&noted[0])), "{noted:?}: {warnings:?}");
    // A crash that its operation warns of, and one that says nothing to check.
    let mut s = walled(25.0, &chamfer20());
    run(
        &mut s,
        "cam.op.drill",
        json!({"setup": "setup-1", "tool": 6, "drill": {"points": [[50, 35, 10]], "depth": 1, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}}}),
    );
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    assert!(posted["warnings"][0].as_str().unwrap().starts_with("The simulation found 1 move(s) that cut into the part"), "{posted}");
    let warnings = posted["warnings"].to_string();
    for words in [
        "hits what stands taller than the top of its hole",
        "is a chamfer mill, not a drill",
        "The simulation found 1 move(s) that cut into the part",
    ] {
        assert_eq!(warnings.matches(words).count(), 1, "{words}: {warnings}");
    }
}

#[test]
fn what_a_program_says_follows_its_toolpath_what_it_may_cut_and_its_grid() {
    let mut s = drilling();
    let program = |s: &Session| crate::cmd::manufacture_program(s, &json!({"setup": "setup-1", "post": "haas_mill"})).unwrap().text;
    let drill = |holes: Value, depth: f64| {
        let mut drill = json!({"depth": depth, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
        drill.as_object_mut().unwrap().extend(holes.as_object().unwrap().clone());
        drill
    };
    // A hole that the model does not have, typed: 5 deep, 8 deep, and 5 again.
    let typed = json!({"holes": [[0, 0]], "top": -1.0});
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": drill(typed.clone(), 5.0)}));
    let five = found_everywhere(&mut s, "5 deep");
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "drill": drill(typed.clone(), 8.0)}));
    let eight = found_everywhere(&mut s, "8 deep");
    assert!(five.len() == 1 && eight.len() == 1 && five != eight, "{five:?} and {eight:?}");
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "drill": drill(typed.clone(), 5.0)}));
    assert_eq!(found_everywhere(&mut s, "5 deep again"), five);
    // Picked on the model it is the same program, and is meant to cut into it.
    let before = program(&s);
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "drill": drill(json!({"points": [[30, 20, 20]]}), 5.0)}));
    assert_eq!(program(&s), before);
    assert!(found_everywhere(&mut s, "a point picked").is_empty());
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "drill": drill(typed.clone(), 5.0)}));
    assert_eq!(found_everywhere(&mut s, "typed again"), five);
    // Simulated on other grids in between.
    for cell in [1.0, 0.5] {
        assert_eq!(run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": cell}))["gouge_count"], 1);
        assert_eq!(found_everywhere(&mut s, "after another grid"), five);
    }
}

#[test]
fn a_program_of_a_setup_with_nothing_to_machine_is_posted_and_says_that_it_is_not_simulated() {
    // A toolpath made by hand needs no model, and nothing is refused that was posted before.
    let mut s = shop();
    let words = "The simulation could not be run: ";
    let params = json!({"setup": "setup-1", "post": "haas_mill"});
    let said = |s: &mut Session| {
        let posted = run(s, "cam.post", params.clone());
        let form = crate::cmd::manufacture_program(s, &params).unwrap();
        assert!(posted["text"].as_str() == Some(form.text.as_str()) && form.text.contains("X10."), "{posted}");
        (posted["notes"].to_string().matches(words).count(), form.notes.iter().filter(|note| note.contains(words)).count())
    };
    assert_eq!(said(&mut s), (1, 1), "no bodies");
    run(&mut s, "solid.box", json!({"length": 60, "width": 40, "height": 20, "corner": [0, 0, 0], "body_name": "Block"}));
    assert_eq!(said(&mut s), (0, 0), "a block");
    show(&mut s, "Block", false);
    assert_eq!(said(&mut s), (1, 1), "hidden");
    show(&mut s, "Block", true);
    assert_eq!(said(&mut s), (0, 0), "shown again");
}

#[test]
fn a_form_is_shown_the_program_before_it_is_saved() {
    // The block with its drill and its end mill, and nothing to cut yet: the reason, as
    // `cam.post` gives it.
    let mut s = milling();
    let params = json!({"setup": "setup-1", "post": "haas_mill", "program_number": 12});
    let why = crate::cmd::manufacture_program(&s, &params).err().unwrap_or_default();
    assert!(why.contains("setup 'setup-1' has no operations to post"), "{why:?}");
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 4}));
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": three_holes()}));
    let undo = s.undo.len();
    // Faced and drilled: the program shown is the program the command gives, line for line.
    let shown = crate::cmd::manufacture_program(&s, &params).unwrap();
    let posted = run(&mut s, "cam.post", params.clone());
    assert_eq!(Some(shown.text.as_str()), posted["text"].as_str());
    assert_eq!((Some(shown.lines as u64), Some(shown.moves as u64)), (posted["lines"].as_u64(), posted["moves"].as_u64()));
    assert!(shown.text.starts_with("%\nO00012 (SETUP 1)\n") && shown.text.contains("\n(DRILL 2)\nT3 M6 (10 MM DRILL)\n"), "{}", shown.text);
    // The block has no holes where they are drilled, and that is what the simulation finds.
    assert!(shown.notes.len() == 1 && shown.notes[0].starts_with("The simulation found 3 move(s) that cut into the part"), "{:?}", shown.notes);
    // It follows what is asked, and writes no file whatever it is told.
    let dir = std::env::temp_dir().join(format!("solidcraft-cam-shown-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("shown.nc");
    let quiet =
        json!({"setup": "setup-1", "post": "haas_mill", "units": "inch", "optional_stop": false, "comments": false, "path": file.to_string_lossy()});
    let quiet = crate::cmd::manufacture_program(&s, &quiet).unwrap();
    assert!(quiet.text.contains("G20") && !quiet.text.contains("M1\n") && !quiet.text.contains("(DRILL 2)"), "{}", quiet.text);
    assert_eq!(quiet.lines + 5, shown.lines, "two tools, two names and a stop fewer");
    assert!(!file.exists());
    // What the command would refuse is refused in its words, never a panic, and nothing changes.
    for (hostile, reason) in [
        (json!(null), "parameters"),
        (json!([1, 2]), "parameters"),
        (json!({"setup": "setup-9", "post": "haas_mill"}), "no setup 'setup-9'"),
        (json!({"setup": "setup-1", "post": "none"}), "no post 'none'"),
        (json!({"setup": "setup-1", "post": "haas_mill", "units": "furlong"}), "units must be mm or inch"),
        (json!({"setup": "setup-1", "post": "haas_mill", "comments": 1}), "parameters"),
    ] {
        let why = crate::cmd::manufacture_program(&s, &hostile).err().unwrap_or_default();
        assert!(why.contains(reason), "{hostile}: {why:?}");
    }
    assert_eq!(s.undo.len(), undo);
}

#[test]
fn a_point_picked_on_the_model_is_of_the_pocket_it_is_in() {
    // The plate with a pocket 60 x 40, 6 deep, an island 10 x 10 left standing in it and a
    // smaller pocket 20 x 10, 3 deeper, in its floor; and a round pocket of 16, 4 deep, near a
    // corner. In the model the plate's corner is at the origin and its top at Z 20.
    let mut s = plate();
    boxed(&mut s, [20.0, 20.0, 14.0], [60.0, 40.0, 6.0], "cut");
    boxed(&mut s, [25.0, 25.0, 14.0], [10.0, 10.0, 6.0], "join");
    boxed(&mut s, [50.0, 30.0, 11.0], [20.0, 10.0, 3.0], "cut");
    run(&mut s, "solid.cylinder", json!({"diameter": 16, "height": 10, "base": [10, 70, 16], "operation": "cut", "targets": ["Plate"]}));
    let found = run(&mut s, "cam.setup.pockets", json!({"id": "setup-1"}));
    let pockets = found["pockets"].as_array().unwrap();
    let of_floor = |floor: f64| pockets.iter().position(|pocket| pocket["floor"].as_f64() == Some(floor)).unwrap_or(usize::MAX);
    let (big, small, round) = (of_floor(-7.0), of_floor(-10.0), of_floor(-5.0));
    assert!(pockets.len() == 3 && big < 3 && small < 3 && round < 3, "{found:#}");
    let at = |x: f64, y: f64, z: f64| crate::cmd::manufacture_pocket_at(&s, "setup-1", solidcraft_kernel::api::Vec3 { x, y, z }).unwrap();
    // On a floor: that pocket.
    assert_eq!((at(40.0, 50.0, 14.0), at(60.0, 35.0, 11.0), at(10.0, 70.0, 16.0)), (Some(big), Some(small), Some(round)));
    // On a wall, anywhere between the floor and the part's top: a flat wall, the island's side
    // (the pocket's wall too), and the round wall where a display mesh is off it either way.
    assert_eq!((at(20.0, 40.0, 17.0), at(80.0, 59.0, 19.9), at(35.0, 30.0, 17.0)), (Some(big), Some(big), Some(big)));
    assert_eq!((at(18.0, 70.0, 18.0), at(17.97, 70.0, 16.5), at(18.03, 70.0, 19.0)), (Some(round), Some(round), Some(round)));
    // The small pocket's wall is below the big one's floor; on its rim, at the big one's floor,
    // the point is in the big one all round and in the small one on one side only.
    assert_eq!((at(50.0, 35.0, 12.5), at(50.0, 35.0, 14.0)), (Some(small), Some(big)));
    // On no pocket: the plate's top, the island's top, an outside wall, off the part, over a
    // pocket but above the part, and under a floor.
    for (x, y, z) in [(5.0, 5.0, 20.0), (30.0, 30.0, 20.0), (0.0, 40.0, 10.0), (200.0, 0.0, 0.0), (40.0, 50.0, 30.0), (40.0, 50.0, 5.0)] {
        assert_eq!(at(x, y, z), None, "{x} {y} {z}");
    }
    // Hostile points are on none, and a setup that is not there is said.
    for hostile in [f64::NAN, f64::INFINITY, -f64::INFINITY, 1e300] {
        assert_eq!((at(hostile, 50.0, 14.0), at(40.0, hostile, 14.0), at(40.0, 50.0, hostile)), (None, None, None), "{hostile}");
    }
    let origin = solidcraft_kernel::api::Vec3 { x: 0.0, y: 0.0, z: 0.0 };
    assert!(crate::cmd::manufacture_pocket_at(&s, "setup-9", origin).err().is_some_and(|why| why.contains("no setup 'setup-9'")));
    // A part with no pockets has none to be on.
    let plain = plate();
    assert_eq!(crate::cmd::manufacture_pocket_at(&plain, "setup-1", solidcraft_kernel::api::Vec3 { x: 50.0, y: 40.0, z: 20.0 }), Ok(None));
}

#[test]
fn a_point_picked_on_the_model_is_of_the_hole_it_is_on() {
    // The block with its holes: in the list three of 6 through it, two of 8 with flat floors
    // 10 down, the fourth of 6 under its counterbore, and the counterbore of 12. In the model
    // the block's corner is at the origin and its top at Z 20.
    let s = holed();
    let at = |x: f64, y: f64, z: f64| crate::cmd::manufacture_hole_at(&s, "setup-1", solidcraft_kernel::api::Vec3 { x, y, z }).unwrap();
    // On a wall, anywhere down it: the group and the hole's place in it (by Y, then X).
    assert_eq!((at(53.0, 10.0, 12.0), at(10.0, 33.0, 5.0), at(47.0, 30.0, 18.0)), (Some((0, 0)), Some((0, 1)), Some((0, 2))));
    assert_eq!((at(34.0, 10.0, 15.0), at(30.0, 26.0, 19.0)), (Some((1, 0)), Some((1, 1))));
    // On a flat floor, and a little off a wall as a display mesh is.
    assert_eq!((at(30.0, 10.0, 10.0), at(53.2, 10.0, 12.0), at(52.9, 10.0, 12.0)), (Some((1, 0)), Some((0, 0)), Some((0, 0))));
    // The counterbore's wall and its floor are the counterbore's; under it the hole of 6, whose
    // wall is the nearer close round its rim.
    assert_eq!((at(16.0, 10.0, 18.0), at(14.5, 10.0, 16.0)), (Some((3, 0)), Some((3, 0))));
    assert_eq!((at(13.0, 10.0, 8.0), at(13.2, 10.0, 16.0)), (Some((2, 0)), Some((2, 0))));
    // On no hole a tool comes down into: the block's top, the quarter round down a corner, the
    // hole from below, the hole along X, over a hole but above the part, and off the part.
    for (x, y, z) in [(30.0, 20.0, 20.0), (56.5, 36.5, 10.0), (47.5, 20.0, 5.0), (20.0, 20.0, 17.0), (53.0, 10.0, 25.0), (200.0, 0.0, 0.0)] {
        assert_eq!(at(x, y, z), None, "{x} {y} {z}");
    }
    // Hostile points are on none, and a setup that is not there is said.
    for hostile in [f64::NAN, f64::INFINITY, -f64::INFINITY, 1e300] {
        assert_eq!((at(hostile, 10.0, 12.0), at(53.0, hostile, 12.0), at(53.0, 10.0, hostile)), (None, None, None), "{hostile}");
    }
    let origin = solidcraft_kernel::api::Vec3 { x: 0.0, y: 0.0, z: 0.0 };
    assert!(crate::cmd::manufacture_hole_at(&s, "setup-9", origin).err().is_some_and(|why| why.contains("no setup 'setup-9'")));
}

#[test]
fn a_point_picked_on_the_model_is_of_the_opening_or_the_slot_it_is_in() {
    // The plate with a window 30 x 20 through it, a pocket 20 x 20, 6 deep, and a slot 10 wide,
    // 30 between the centres of its ends and 8 deep, drawn as a user draws one. In the model the
    // plate's corner is at the origin and its top at Z 20.
    let mut s = plate();
    boxed(&mut s, [10.0, 10.0, -5.0], [30.0, 20.0, 30.0], "cut");
    boxed(&mut s, [20.0, 50.0, 14.0], [20.0, 20.0, 6.0], "cut");
    run(&mut s, "sketch.create", json!({"plane": "XY", "offset": 20}));
    run(&mut s, "sketch.slot.center_to_center", json!({"p0": [50, 25], "p1": [80, 25], "width": 10}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"distance": 8, "direction": "negative", "operation": "cut", "profiles": "all"}));
    let openings = run(&mut s, "cam.setup.openings", json!({"id": "setup-1"}))["openings"].as_array().unwrap().clone();
    let slots = run(&mut s, "cam.setup.slots", json!({"id": "setup-1"}))["slots"].as_array().unwrap().clone();
    assert_eq!((openings.len(), slots.len()), (3, 1), "{openings:#?} {slots:#?}");
    let of_size = |size: [f64; 2]| openings.iter().position(|opening| opening["size"] == json!(size)).unwrap_or(usize::MAX);
    let (window, pocket, slot) = (of_size([30.0, 20.0]), of_size([20.0, 20.0]), of_size([40.0, 10.0]));
    assert!(window < 3 && pocket < 3 && slot < 3 && openings[window]["through"] == true, "{openings:#?}");
    let point = |x: f64, y: f64, z: f64| solidcraft_kernel::api::Vec3 { x, y, z };
    let opening_at = |x: f64, y: f64, z: f64| crate::cmd::manufacture_opening_at(&s, "setup-1", point(x, y, z)).unwrap();
    let slot_at = |x: f64, y: f64, z: f64| crate::cmd::manufacture_slot_at(&s, "setup-1", point(x, y, z)).unwrap();
    // The window's wall, anywhere down the part.
    assert_eq!((opening_at(10.0, 20.0, 3.0), opening_at(25.0, 30.0, 19.0)), (Some(window), Some(window)));
    // The pocket's floor and its wall; the slot's floor, its straight wall and its round end.
    assert_eq!((opening_at(30.0, 60.0, 14.0), opening_at(20.0, 60.0, 18.0)), (Some(pocket), Some(pocket)));
    assert_eq!((opening_at(65.0, 25.0, 12.0), opening_at(65.0, 20.0, 15.0), opening_at(85.0, 25.0, 16.0)), (Some(slot), Some(slot), Some(slot)));
    // As a slot it is the one slot; the window and the pocket are openings, and no slots.
    assert_eq!((slot_at(65.0, 25.0, 12.0), slot_at(65.0, 30.0, 19.0), slot_at(85.0, 25.0, 16.0)), (Some(0), Some(0), Some(0)));
    assert_eq!((slot_at(10.0, 20.0, 3.0), slot_at(30.0, 60.0, 14.0)), (None, None));
    // On neither: the plate's top, an outside wall, off the part, and hostile points.
    for (x, y, z) in
        [(90.0, 70.0, 20.0), (0.0, 40.0, 10.0), (200.0, 0.0, 0.0), (f64::NAN, 25.0, 12.0), (65.0, f64::INFINITY, 12.0), (65.0, 25.0, 1e300)]
    {
        assert_eq!((opening_at(x, y, z), slot_at(x, y, z)), (None, None), "{x} {y} {z}");
    }
    // A setup that is not there is said.
    assert!(crate::cmd::manufacture_opening_at(&s, "setup-9", point(0.0, 0.0, 0.0)).err().is_some_and(|why| why.contains("no setup 'setup-9'")));
    assert!(crate::cmd::manufacture_slot_at(&s, "setup-9", point(0.0, 0.0, 0.0)).err().is_some_and(|why| why.contains("no setup 'setup-9'")));
}

#[test]
fn a_pocket_is_finished_with_a_pass_along_its_walls_when_asked() {
    // The plate's pocket 60 x 40, 6 deep (its floor at Z -7 in the WCS), cut with the 10 mm
    // end mill (tool 2) and 0.3 left on its walls for a finishing pass.
    let mut s = plate();
    boxed(&mut s, [20.0, 20.0, 14.0], [60.0, 40.0, 6.0], "cut");
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [[0, 0]], "finish": 0.3}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let n = &t["numbers"];
    // The rings keep 5.3 from the walls; the pass goes once round at the floor, met and left
    // by quarter turns of 1 mm, at the rings' feed.
    assert_eq!(
        (n["finish"].as_f64(), n["offset"].as_f64(), n["finishing"].clone(), n["finish_levels"].clone()),
        (Some(0.3), Some(5.3), json!([1]), json!([[-7.0]])),
        "{n}"
    );
    assert_eq!((n["finish_leads"].clone(), n.get("finish_feed")), (json!([[1.0]]), None), "{n}");
    // The tool's centre comes to 5 from the walls, as without one: X -25 to 25, Y -15 to 15.
    assert!(near(&t["min"], [-25.0, -15.0, -7.0]) && near(&t["max"], [25.0, 15.0, 25.0]), "{t}");
    // Simulated: nothing is cut into, and what is taken out is the pocket less what the tool
    // leaves in its four corners, as a pocket without a finishing pass takes.
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.2}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    let pocket = 60.0 * 40.0 * 7.0 - 4.0 * (1.0 - std::f64::consts::FRAC_PI_4) * 25.0 * 7.0;
    let removed = sim["operations"][0]["removed"].as_f64().unwrap();
    assert!((removed - pocket).abs() < 0.01 * pocket, "{removed} {pocket}");
    // The operation keeps it, a pocket without one keeps none, and it is changed like any parameter.
    let kept = |s: &mut Session| run(s, "cam.data", json!({}))["data"]["setups"][0]["operations"][0]["operation"]["pocket"]["finish"].clone();
    assert_eq!(kept(&mut s), json!(0.3));
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "pocket": {"pockets": [[0, 0]]}}));
    assert_eq!(kept(&mut s), json!(null));
    let plain = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert_eq!(
        (plain["numbers"]["finish"].as_f64(), plain["numbers"]["offset"].as_f64(), plain["numbers"]["finishing"].clone()),
        (Some(0.0), Some(5.0), json!([0]))
    );
    assert_eq!(plain["numbers"]["finish_leads"], json!([[]]));
    // What is no finishing stock is refused, and the program of a finished pocket posts.
    for hostile in [json!(-0.1), json!("light"), json!(1e12)] {
        let why = refused(&mut s, "cam.op.edit", json!({"id": "op-1", "pocket": {"pockets": [[0, 0]], "finish": hostile}}));
        assert!(why.contains("finishing pass must take") || why.contains("pocket"), "{hostile}: {why}");
    }
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "pocket": {"pockets": [[0, 0]], "finish": 0.3}}));
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    assert!(posted["notes"].as_array().unwrap().is_empty() && posted["text"].as_str().unwrap().contains("(POCKET 1)"), "{posted}");
}

#[test]
fn a_chamfer_breaks_the_edges_picked_and_a_point_on_the_model_says_which() {
    use std::f64::consts::PI;
    // The plate of the chamfer of all the edges: a pocket 50 x 40, 8 deep, about (-15, 0) in
    // the WCS with a round post of 12 standing in its middle; a hole of 8 through the plate
    // about (30, 20); and a recess 10 x 10, 1 deep, about (30, -20), not as deep as the tool's
    // point goes. In the model the plate's corner is at the origin and its top at Z 20.
    let mut s = plate();
    boxed(&mut s, [10.0, 20.0, 12.0], [50.0, 40.0, 8.0], "cut");
    run(&mut s, "solid.cylinder", json!({"diameter": 12, "height": 8, "base": [35, 40, 12], "axis": "Z", "operation": "join", "targets": ["Plate"]}));
    run(&mut s, "solid.cylinder", json!({"diameter": 8, "height": 30, "base": [80, 60, -5], "axis": "Z", "operation": "cut", "targets": ["Plate"]}));
    boxed(&mut s, [75.0, 15.0, 19.0], [10.0, 10.0, 1.0], "cut");
    run(&mut s, "cam.tool.create", json!({"tool": chamfer10()}));
    // What a chamfer with tool 6 can break besides the outside edge: the pocket's rim and the
    // hole's, each named by a point in it; the recess is not one of them.
    let asked = json!({"setup": "setup-1", "tool": 6});
    let rims = crate::cmd::manufacture_rims(&s, &asked).unwrap();
    assert_eq!(rims.len(), 2, "{rims:?}");
    let in_pocket = |at: &[f64; 2]| (-40.0..=10.0).contains(&at[0]) && (-20.0..=20.0).contains(&at[1]) && (at[0] + 15.0).hypot(at[1]) > 6.0;
    let in_hole = |at: &[f64; 2]| (at[0] - 30.0).hypot(at[1] - 20.0) < 4.0;
    let (pocket, hole) = (rims.iter().position(in_pocket).unwrap(), rims.iter().position(in_hole).unwrap());
    // A point of the model says which edge: the pocket's wall, its floor and the post's side
    // are the pocket's rim; the hole's wall the hole's; the plate's own walls the outside edge.
    let rim_at = |x: f64, y: f64, z: f64| crate::cmd::manufacture_rim_at(&s, &asked, solidcraft_kernel::api::Vec3 { x, y, z }).unwrap();
    assert_eq!(
        (rim_at(10.0, 40.0, 15.0), rim_at(20.0, 30.0, 12.0), rim_at(41.0, 40.0, 15.0)),
        (Some(pocket + 1), Some(pocket + 1), Some(pocket + 1))
    );
    assert_eq!((rim_at(84.0, 60.0, 10.0), rim_at(80.0, 56.0, 1.0)), (Some(hole + 1), Some(hole + 1)));
    assert_eq!((rim_at(0.0, 40.0, 10.0), rim_at(50.0, 0.0, 5.0), rim_at(100.0, 30.0, 19.0)), (Some(0), Some(0), Some(0)));
    // Neither: the plate's top and the post's (next to every edge), the recess's wall and its
    // floor (the tool's point has no room there), off the part, and hostile points.
    for (x, y, z) in [
        (90.0, 70.0, 20.0),
        (35.0, 40.0, 20.0),
        (75.0, 20.0, 19.5),
        (80.0, 20.0, 19.0),
        (200.0, 0.0, 0.0),
        (f64::NAN, 25.0, 12.0),
        (65.0, f64::INFINITY, 12.0),
        (65.0, 25.0, 1e300),
    ] {
        assert_eq!(rim_at(x, y, z), None, "{x} {y} {z}");
    }
    let nowhere = solidcraft_kernel::api::Vec3 { x: 0.0, y: 0.0, z: 0.0 };
    assert!(
        crate::cmd::manufacture_rim_at(&s, &json!({"setup": "setup-9", "tool": 6}), nowhere)
            .err()
            .is_some_and(|why| why.contains("no setup 'setup-9'"))
    );
    assert!(crate::cmd::manufacture_rims(&s, &json!({"setup": "setup-1", "tool": 9})).err().is_some_and(|why| why.contains("no tool 9")));
    // The hole's rim alone: 1 inside its wall, a circle of radius 3, and nothing else.
    let op = json!({"setup": "setup-1", "tool": 6, "chamfer": {"edges": "picked", "openings": [rims[hole]]}});
    assert_eq!(run(&mut s, "cam.op.chamfer", op)["id"], "op-1");
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(about(&t["numbers"]["round"], 6.0 * PI) && t["numbers"]["entries"].as_array().is_some_and(|e| e.len() == 1), "{}", t["numbers"]);
    assert!(t["notes"].as_array().unwrap().is_empty(), "{}", t["notes"]);
    // The outside edge and the pocket's rim (with the post's edge): 360 and the corners' quarter
    // turns, 172 inside the pocket's wall, and a circle of radius 7 round the post.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "chamfer": {"edges": "picked", "outside": true, "openings": [rims[pocket]]}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(about(&t["numbers"]["round"], 360.0 + 2.0 * PI + 172.0 + 14.0 * PI), "{}", t["numbers"]);
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.2}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    let kept = run(&mut s, "cam.data", json!({}))["data"]["setups"][0]["operations"][0]["operation"]["chamfer"].clone();
    assert_eq!((kept["edges"].clone(), kept["outside"].clone(), kept["openings"].clone()), (json!("picked"), json!(true), json!([rims[pocket]])));
    // Refused, with why: a point where no rim can be broken (the plate's top, the recess),
    // nothing picked, and a pick without the word for it.
    for at in [json!([40, 30]), json!([30, -20])] {
        let op = json!({"id": "op-1", "chamfer": {"edges": "picked", "openings": [at]}});
        run(&mut s, "cam.op.edit", op);
        let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
        assert!(why.contains("there is no opening at X") && why.contains("whose rim the tool can break"), "{at}: {why}");
    }
    assert!(refused(&mut s, "cam.op.edit", json!({"id": "op-1", "chamfer": {"edges": "picked"}})).contains("no edge is picked"));
    assert!(refused(&mut s, "cam.op.edit", json!({"id": "op-1", "chamfer": {"outside": true}})).contains("they go with edges: picked"));
    assert!(
        refused(&mut s, "cam.op.chamfer", json!({"setup": "setup-1", "tool": 6, "chamfer": {"edges": "all", "openings": [[0, 0]]}}))
            .contains("they go with edges: picked")
    );
}

#[test]
fn a_hole_in_what_stands_in_a_pocket_is_an_opening_of_its_own_to_a_chamfer() {
    use std::f64::consts::PI;
    // A pocket 50 x 40, 8 deep, about (-15, 0) in the WCS, with a round post of 20 standing in its
    // middle and a hole of 8 down the post: the pocket's wall goes round the hole as well. With the
    // post a part of the plate the hole is listed first, and with it a body of its own the pocket is.
    let mut first = Vec::new();
    let mut wrong = Vec::new();
    for joined in [true, false] {
        let mut s = plate();
        boxed(&mut s, [10.0, 20.0, 12.0], [50.0, 40.0, 8.0], "cut");
        let post = json!({"diameter": 20, "height": 8, "base": [35, 40, 12], "axis": "Z"});
        let with = |more: Value| {
            let mut all = post.clone();
            all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            all
        };
        let of = if joined { "Plate" } else { "Post" };
        run(
            &mut s,
            "solid.cylinder",
            with(if joined { json!({"operation": "join", "targets": ["Plate"]}) } else { json!({"operation": "new", "body_name": "Post"}) }),
        );
        run(&mut s, "solid.cylinder", with(json!({"diameter": 8, "operation": "cut", "targets": [of]})));
        run(&mut s, "cam.tool.create", json!({"tool": chamfer10()}));
        let asked = json!({"setup": "setup-1", "tool": 6});
        let rims = crate::cmd::manufacture_rims(&s, &asked).unwrap();
        let in_hole = |at: &[f64; 2]| (at[0] + 15.0).hypot(at[1]) < 4.0;
        let hole = rims.iter().position(in_hole).unwrap();
        let pocket = 1 - hole;
        assert!(rims.len() == 2 && !in_hole(&rims[pocket]), "{rims:?}");
        first.push(if hole == 0 { "hole" } else { "pocket" });
        // Each point says its own opening: 1 inside the pocket's wall (172) and a circle of radius 11
        // round the post; a circle of radius 3 in the hole.
        run(&mut s, "cam.op.chamfer", asked.clone());
        for (what, k, round) in [("the pocket", pocket, 172.0 + 22.0 * PI), ("the hole", hole, 6.0 * PI)] {
            run(&mut s, "cam.op.edit", json!({"id": "op-1", "chamfer": {"edges": "picked", "openings": [rims[k]]}}));
            let got = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}))["numbers"]["round"].clone();
            if !about(&got, round) {
                wrong.push(format!("joined: {joined}, the point in {what}: round {got}, not {round}"));
            }
        }
        // So do a click on the pocket's floor and one on the hole's, each away from every wall.
        for (what, k, (x, y)) in [("the pocket", pocket, (15.0, 25.0)), ("the hole", hole, (35.0, 40.0))] {
            let got = crate::cmd::manufacture_rim_at(&s, &asked, solidcraft_kernel::api::Vec3 { x, y, z: 12.0 }).unwrap();
            if got != Some(k + 1) {
                wrong.push(format!("joined: {joined}, a click on the floor of {what}: {got:?}, not {:?}", k + 1));
            }
        }
    }
    assert_eq!(first, ["hole", "pocket"], "both orders are to be seen");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Tool 7: a 6 mm, 90 degree engraving tool with a tip of 0.2.
fn engraver() -> Value {
    json!({
        "number": 7, "name": "6 mm 90 degree engraver", "kind": "engraving",
        "geometry": {"diameter": 6.0, "corner_radius": 0.0, "flute_length": 6.0, "shoulder_length": 0.0, "overall_length": 50.0,
                     "shank_diameter": 6.0, "tip_angle": std::f64::consts::FRAC_PI_2, "tip_diameter": 0.2, "thread_pitch": 0.0},
        "flutes": 2, "holder": {"stick_out": 25.0, "segments": []}, "length_offset": 7, "diameter_offset": 7, "coolant": "flood",
        "cutting_data": [{"material": "aluminium", "surface_speed": 150.0, "chip_load": 0.02, "plunge_factor": 0.5, "ramp_factor": 0.5}],
        "overrides": {"rpm": null, "feed": null}
    })
}

#[test]
fn an_engraving_follows_the_curves_of_a_sketch_on_the_face_they_are_drawn_on() {
    // The plate (its corner at the model's origin, its top at Z 20; in the WCS X -50 to 50,
    // Y -40 to 40, its top at Z -1) with an L drawn on its top: 30 along X and 20 along Y.
    let mut s = plate();
    run(&mut s, "cam.tool.create", json!({"tool": engraver()}));
    run(&mut s, "sketch.create", json!({"plane": "XY", "offset": 20}));
    run(&mut s, "sketch.line", json!({"points": [[20, 20], [50, 20], [50, 40]]}));
    run(&mut s, "sketch.finish", json!({}));
    // What the setup can engrave: that sketch, two pieces of curve 50 long together, on the
    // plate's top.
    let sketches = crate::cmd::manufacture_sketches(&s, "setup-1").unwrap();
    assert_eq!(sketches.len(), 1, "{sketches:?}");
    let mark = sketches[0].name.clone();
    assert!(sketches[0].pieces == 2 && (sketches[0].length - 50.0).abs() <= 1e-9 && (sketches[0].z + 1.0).abs() <= 1e-9, "{sketches:?}");
    // Engraved with tool 7: one run of 50, the tip 0.2 below the top, a groove 0.6 wide.
    assert_eq!(run(&mut s, "cam.op.engrave", json!({"setup": "setup-1", "tool": 7, "engrave": {"sketch": mark}}))["id"], "op-1");
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let n = &t["numbers"];
    assert_eq!((n["runs"].as_u64(), n["z"].as_f64(), n["depth"].as_f64()), (Some(1), Some(-1.2), Some(0.2)), "{n}");
    assert!(about(&n["length"], 50.0) && about(&n["width"], 0.6), "{n}");
    // The L in the WCS: from (-30, -20) to (0, -20) to (0, 0).
    assert!(near(&t["min"], [-30.0, -20.0, -1.2]) && near(&t["max"], [0.0, 0.0, 25.0]), "{t}");
    // Simulated: the model has no groove, and a cut that deep along the curves is the
    // engraving, not a cut into the part. The plate has a millimetre of stock on top, so the
    // cone is 1.2 into the stock: a groove 0.2 wide at its bottom and 2.6 at the stock's top
    // (1.68 mm2) along 50 mm, 84 mm3, and half a cone's worth at each end (2.3 together).
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.1}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    let removed = sim["operations"][0]["removed"].as_f64().unwrap();
    assert!((removed - 86.3).abs() < 2.0, "{removed}");
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    let text = posted["text"].as_str().unwrap();
    assert!(text.contains("(ENGRAVE 1)") && text.contains("Z-1.2"), "{text}");
    // Deeper when asked, and kept as given.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "engrave": {"sketch": mark, "depth": 0.5}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert_eq!((t["numbers"]["z"].as_f64(), t["numbers"]["depth"].as_f64()), (Some(-1.5), Some(0.5)));
    let kept = run(&mut s, "cam.data", json!({}))["data"]["setups"][0]["operations"][0]["operation"].clone();
    assert_eq!(
        (kept["kind"].clone(), kept["engrave"]["sketch"].clone(), kept["engrave"]["depth"].clone()),
        (json!("engrave"), json!(mark), json!(0.5))
    );
    // The sketch changed is another engraving: a third line added to the L's end.
    run(&mut s, "sketch.edit", json!({"sketch": mark}));
    run(&mut s, "sketch.line", json!({"points": [[50, 40], [40, 40]]}));
    run(&mut s, "sketch.finish", json!({}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(about(&t["numbers"]["length"], 60.0) && t["numbers"]["runs"].as_u64() == Some(1), "{}", t["numbers"]);
    // Text is followed along its letters' outlines: a second sketch, and more runs than one.
    run(&mut s, "sketch.create", json!({"plane": "XY", "offset": 20}));
    run(&mut s, "sketch.text", json!({"text": "A1", "at": [10, 55], "height": 10}));
    run(&mut s, "sketch.finish", json!({}));
    let sketches = crate::cmd::manufacture_sketches(&s, "setup-1").unwrap();
    assert_eq!(sketches.len(), 2, "{sketches:?}");
    let label = sketches[1].name.clone();
    assert!(sketches[1].pieces > 8 && sketches[1].length > 30.0, "{sketches:?}");
    assert_eq!(run(&mut s, "cam.op.engrave", json!({"setup": "setup-1", "tool": 7, "engrave": {"sketch": label}}))["id"], "op-2");
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-2"}));
    // An A has an outline and a hole, a 1 an outline: three closed runs, within the text's
    // place on the plate (X 10 to about 25, Y 55 to 65 in the model).
    assert_eq!(t["numbers"]["runs"].as_u64(), Some(3), "{}", t["numbers"]);
    let (min, max) = (t["min"].as_array().unwrap(), t["max"].as_array().unwrap());
    let within = |v: &Value, lo: f64, hi: f64| v.as_f64().is_some_and(|v| v >= lo && v <= hi);
    assert!(
        within(&min[0], -41.0, -38.0) && within(&max[0], -35.0, -20.0) && within(&min[1], 14.0, 16.0) && within(&max[1], 22.0, 27.0),
        "{min:?} {max:?}"
    );
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.1}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    // Refused, with why: a sketch that is not there, one that does not face the tool, and a depth
    // that is none.
    let why = |s: &mut Session, engrave: Value, tool: u32| {
        let made = s.execute("cam.op.engrave", &json!({"setup": "setup-1", "tool": tool, "engrave": engrave}));
        match made {
            Err(e) => e.to_string(),
            Ok(made) => refused(s, "cam.op.toolpath", json!({"id": made["id"]})),
        }
    };
    assert!(why(&mut s, json!({"sketch": "No such sketch"}), 7).contains("the design has no sketch 'No such sketch'"));
    run(&mut s, "sketch.create", json!({"plane": "XZ"}));
    run(&mut s, "sketch.line", json!({"points": [[0, 0], [10, 5]]}));
    run(&mut s, "sketch.finish", json!({}));
    let side = s.world_state().unwrap().sketches.last().unwrap().name.clone();
    assert!(why(&mut s, json!({"sketch": side}), 7).contains("does not face the tool"));
    assert_eq!(crate::cmd::manufacture_sketches(&s, "setup-1").unwrap().len(), 2);
    let mut drill = engraver();
    (drill["number"], drill["kind"], drill["geometry"]["tip_diameter"]) = (json!(8), json!("drill"), json!(0.0));
    run(&mut s, "cam.tool.create", json!({"tool": drill}));
    // A drill engraves as well (decision 0052 of the CAM work), with a warning: its 90 degree point
    // leaves a groove twice as wide as it is deep.
    let made = run(&mut s, "cam.op.engrave", json!({"setup": "setup-1", "tool": 8, "engrave": {"sketch": mark}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": made["id"]}));
    assert!(about(&t["numbers"]["width"], 0.4) && t["notes"].to_string().contains("tool 8 is a drill, not made to engrave"), "{t}");
    // An end mill: the 10 mm one leaves a groove as wide as itself.
    let made = run(&mut s, "cam.op.engrave", json!({"setup": "setup-1", "tool": 2, "engrave": {"sketch": mark}}));
    assert!(about(&run(&mut s, "cam.op.toolpath", json!({"id": made["id"]}))["numbers"]["width"], 10.0));
    assert!(why(&mut s, json!({"sketch": mark, "depth": 0}), 7).contains("the depth must be"));
    assert!(why(&mut s, json!({"depth": 0.2}), 7).contains("sketch"));
}

#[test]
fn a_pocket_is_rest_machined_after_a_wider_tool() {
    // The plate's pocket 60 x 40, 6 deep (its floor at Z -7 in the WCS), cut with a 20 mm end
    // mill (tool 5) and then, where that one did not reach, with the 10 mm one (tool 2).
    let mut s = plate();
    boxed(&mut s, [20.0, 20.0, 14.0], [60.0, 40.0, 6.0], "cut");
    let mut wide = mill10();
    (wide["number"], wide["name"], wide["geometry"]["diameter"], wide["geometry"]["shank_diameter"]) =
        (json!(5), json!("20 mm flat end mill"), json!(20.0), json!(20.0));
    (wide["length_offset"], wide["diameter_offset"]) = (json!(5), json!(5));
    run(&mut s, "cam.tool.create", json!({"tool": wide}));
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 5, "pocket": {"pockets": [[0, 0]]}}));
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [[0, 0]], "rest": 20}}));
    // Four cuts at a level, one in each corner, and the tool nowhere else: its centre comes to
    // 5 from the walls there (X -25 to 25, Y -15 to 15).
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-2"}));
    assert_eq!(t["numbers"]["rest"], json!([4]), "{}", t["numbers"]);
    assert!(near(&t["min"], [-25.0, -15.0, -7.0]) && near(&t["max"], [25.0, 15.0, 25.0]), "{t}");
    let whole = {
        let mut other = plate();
        boxed(&mut other, [20.0, 20.0, 14.0], [60.0, 40.0, 6.0], "cut");
        run(&mut other, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [[0, 0]]}}));
        run(&mut other, "cam.op.toolpath", json!({"id": "op-1"}))["feed_length"].as_f64().unwrap()
    };
    assert!(t["feed_length"].as_f64().unwrap() < 0.2 * whole, "{} {whole}", t["feed_length"]);
    // Simulated one after the other: nothing is cut into. The 20 mm tool takes the pocket but
    // for its corners, round to 10; the 10 mm tool takes those down to its own 5: in each corner
    // (1 - pi / 4) x (10^2 - 5^2), 7 deep, 450.7 mm3 together.
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.2}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    let quarter = 1.0 - std::f64::consts::FRAC_PI_4;
    let (first, second) = (sim["operations"][0]["removed"].as_f64().unwrap(), sim["operations"][1]["removed"].as_f64().unwrap());
    let (pocket, corners) = (60.0 * 40.0 * 7.0 - 4.0 * quarter * 100.0 * 7.0, 4.0 * quarter * 75.0 * 7.0);
    assert!((first - pocket).abs() < 0.01 * pocket && (second - corners).abs() < 0.06 * corners, "{first} {pocket}; {second} {corners}");
    // Kept as given; a tool that is not the wider one is refused, with why.
    let kept = run(&mut s, "cam.data", json!({}))["data"]["setups"][0]["operations"][1]["operation"]["pocket"]["rest"].clone();
    assert_eq!(kept, json!(20.0));
    for narrow in [json!(10), json!(4), json!(-20), json!("wide")] {
        let why = refused(&mut s, "cam.op.edit", json!({"id": "op-2", "pocket": {"pockets": [[0, 0]], "rest": narrow}}));
        assert!(why.contains("rest machining is after a wider tool") || why.contains("pocket"), "{narrow}: {why}");
    }
    // The program of both posts, the second after its own tool change.
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    let text = posted["text"].as_str().unwrap();
    assert!(text.contains("(POCKET 1)") && text.contains("(POCKET 2)") && text.contains("T2 M6"), "{text}");
}

/// Tool 8: a 7 mm thread mill with one row of teeth for a pitch of 1.5, on a neck 20 long.
fn thread_mill() -> Value {
    json!({
        "number": 8, "name": "7 mm thread mill, pitch 1.5", "kind": "thread_mill",
        "geometry": {"diameter": 7.0, "corner_radius": 0.0, "flute_length": 1.5, "shoulder_length": 20.0, "overall_length": 60.0,
                     "shank_diameter": 8.0, "tip_angle": 0.0, "tip_diameter": 0.0, "thread_pitch": 1.5},
        "flutes": 3, "holder": {"stick_out": 30.0, "segments": []}, "length_offset": 8, "diameter_offset": 8, "coolant": "flood",
        "cutting_data": [{"material": "aluminium", "surface_speed": 120.0, "chip_load": 0.03, "plunge_factor": 0.5, "ramp_factor": 0.5}],
        "overrides": {"rpm": null, "feed": null}
    })
}

#[test]
fn a_thread_is_milled_round_drilled_holes_and_posts_as_helical_arcs() {
    // The plate with two holes through it, drilled to 8.376 for M10 x 1.5, about (-20, 0) and
    // (10, 10) in the WCS; a thread 6 deep in each, with tool 8.
    let mut s = plate();
    for base in [[30.0, 40.0, -5.0], [60.0, 50.0, -5.0]] {
        run(&mut s, "solid.cylinder", json!({"diameter": 8.376, "height": 30, "base": base, "axis": "Z", "operation": "cut", "targets": ["Plate"]}));
    }
    run(&mut s, "cam.tool.create", json!({"tool": thread_mill()}));
    let thread = json!({"holes": [[-20, 0], [10, 10]], "diameter": 10, "depth": 6});
    assert_eq!(run(&mut s, "cam.op.thread", json!({"setup": "setup-1", "tool": 8, "thread": thread}))["id"], "op-1");
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let n = &t["numbers"];
    // Drilled to 8.376; two passes, the tool's centre 1.262 and 1.5 from the hole's middle;
    // four turns a pass (one row of teeth, four pitches); the centre fed at 3/10 of the edge.
    assert!(about(&n["minor"], 10.0 - 1.082_531_754_730_548 * 1.5) && n["turns"].as_u64() == Some(4), "{n}");
    assert!(about(&n["passes"][1], 1.5) && (n["passes"][0].as_f64().unwrap() - 1.2622).abs() < 1e-4, "{n}");
    assert!(
        about(&n["centre_feed"], 0.3 * n["feed"].as_f64().unwrap()) && (n["top"].as_f64(), n["bottom"].as_f64()) == (Some(-1.0), Some(-7.0)),
        "{n}"
    );
    // From a quarter of a pitch below the thread's bottom to a quarter above the plate's top, no
    // further out than 1.5 from each hole's middle.
    assert!(near(&t["min"], [-21.5, -1.5, -7.375]) && near(&t["max"], [11.5, 11.5, 25.0]), "{t}");
    // The program: counter-clockwise arcs that rise as they go (G3 with a Z), named, and the
    // note about the holes kept with it.
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    let text = posted["text"].as_str().unwrap();
    let helical = text.lines().filter(|line| line.starts_with("G3 ") && line.contains(" Z")).count();
    assert!(text.contains("(THREAD MILL 1)") && helical >= 2 && !text.contains("G2 "), "{text}");
    assert!(
        posted["notes"].as_array().unwrap().iter().any(|note| note.as_str().is_some_and(|note| note.contains("drilled to 8.376 mm"))),
        "{}",
        posted["notes"]
    );
    for post in ["fanuc_mill", "rs274"] {
        assert!(
            run(&mut s, "cam.post", json!({"setup": "setup-1", "post": post}))["text"].as_str().is_some_and(|text| text.contains("G3")),
            "{post}"
        );
    }
    // The simulation cannot show a thread: the operation is left out of it, and it says why.
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.5}));
    let skipped = sim["operations"][0]["skipped"].as_str().unwrap_or_default();
    assert!(skipped.contains("cuts a thread, which a field of heights can't show"), "{sim:#}");
    // Changed like any operation: left-hand, three passes; and kept as given.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "thread": {"holes": [[-20, 0]], "diameter": 10, "depth": 6, "hand": "left", "passes": 3}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(t["numbers"]["passes"].as_array().is_some_and(|p| p.len() == 3) && near(&t["min"], [-21.5, -1.5, -7.375]), "{t}");
    let kept = run(&mut s, "cam.data", json!({}))["data"]["setups"][0]["operations"][0]["operation"].clone();
    assert_eq!((kept["kind"].clone(), kept["thread"]["hand"].clone(), kept["thread"]["passes"].clone()), (json!("thread"), json!("left"), json!(3)));
    // Refused, with why: no pitch to go by, a thread too small for the tool, no depth.
    let why =
        |s: &mut Session, thread: Value, tool: u32| match s.execute("cam.op.thread", &json!({"setup": "setup-1", "tool": tool, "thread": thread})) {
            Err(e) => e.to_string(),
            Ok(made) => refused(s, "cam.op.toolpath", json!({"id": made["id"]})),
        };
    assert!(why(&mut s, json!({"holes": [[0, 0]], "diameter": 16, "depth": 6}), 2).contains("tool 2 has no thread pitch"));
    assert!(
        why(&mut s, json!({"holes": [[0, 0]], "diameter": 8, "depth": 6, "pitch": 1.25}), 8)
            .contains("does not go into a hole drilled for this thread")
    );
    assert!(why(&mut s, json!({"holes": [[0, 0]], "diameter": 10}), 8).contains("depth"));
}

#[test]
fn a_setup_on_the_haas_vf4ss_runs_its_tools_up_to_twelve_thousand() {
    // The plate's 10 mm end mill (tool 2) wants 150 000 / (10 pi) = 4775 rev/min: under both
    // machines' tops. A 3 mm one wants 15 915: 10 000 on the generic mill, 12 000 on the Haas.
    let mut s = plate();
    let mut small = mill10();
    small["number"] = json!(3);
    small["geometry"]["diameter"] = json!(3.0);
    small["geometry"]["shank_diameter"] = json!(3.0);
    run(&mut s, "cam.tool.create", json!({"tool": small}));
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 3}));
    let rpm = |s: &mut Session| run(s, "cam.op.toolpath", json!({"id": "op-1"}))["numbers"]["rpm"].as_f64().unwrap();
    assert_eq!(rpm(&mut s), 10_000.0);
    run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "machine": "haas_vf4ss"}));
    assert_eq!(rpm(&mut s), 12_000.0);
    assert_eq!(run(&mut s, "cam.data", json!({}))["data"]["setups"][0]["machine"], json!("haas_vf4ss"));
    // A machine this version does not know is refused, and the setup stays on its own.
    let why = refused(&mut s, "cam.setup.edit", json!({"id": "setup-1", "machine": "mazak"}));
    assert!(why.contains("no machine 'mazak'") && why.contains("generic_mill, haas_vf4ss"), "{why}");
    assert_eq!(rpm(&mut s), 12_000.0);
    // The program says the speed.
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    assert!(posted["text"].as_str().unwrap().contains("S12000 M3"), "{posted}");
}

#[test]
fn a_pocket_open_at_a_side_is_found_and_cut_in_passes_from_beside_the_stock() {
    // A step 10 wide and 6 deep along the plate's front: in the WCS its floor is at Z -7, from
    // the front edge (Y -40) to a wall at Y -30.
    let mut s = plate();
    boxed(&mut s, [0.0, 0.0, 14.0], [100.0, 10.0, 6.0], "cut");
    let found = run(&mut s, "cam.setup.pockets", json!({"id": "setup-1"}))["pockets"].clone();
    assert_eq!(found.as_array().map(Vec::len), Some(1), "{found}");
    let step = &found[0];
    assert_eq!(
        (step["open"].clone(), step["floor"].clone(), step["depth"].clone(), step["size"].clone(), step["islands"].clone()),
        (json!(true), json!(-7.0), json!(6.0), json!([100.0, 10.0]), json!(0)),
        "{step}"
    );
    // No wall goes round it and nothing stands across from its wall: a tool of any width goes
    // along it, which the list says with the largest size there is.
    assert_eq!((step["widest"].as_f64(), step["passes"].as_f64()), (Some(100_000.0), Some(100_000.0)), "{step}");
    assert!(about(&step["area"], 1000.0), "{step}");
    // It is no opening that an inside contour could go round.
    assert_eq!(run(&mut s, "cam.setup.openings", json!({"id": "setup-1"}))["openings"], json!([]));
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [[-30, -35]]}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let n = &t["numbers"];
    assert_eq!(
        (n["open"].clone(), n["levels"].clone(), n["rings"].clone(), n["offset"].as_f64()),
        (json!([true]), json!([[-3.5, -7.0]]), json!([3]), Some(5.0)),
        "{n}"
    );
    // The tool's centre: from 7 mm beside the stock at one end to 7 mm beside it at the other,
    // 13 to 5 mm from the wall, down to the floor.
    assert!(near(&t["min"], [-58.0, -43.0, -7.0]) && near(&t["max"], [58.0, -35.0, 25.0]), "{t}");
    // Simulated: nothing is cut into and no rapid meets stock; what is taken is the stock over
    // the step (100 x 10), the millimetre along its front (102 x 1) and at its two ends (1 x 10
    // each), 7 mm down from the stock's top.
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.25}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    let (removed, expected) = (sim["operations"][0]["removed"].as_f64().unwrap(), (1000.0 + 102.0 + 20.0) * 7.0);
    assert!((removed - expected).abs() < 0.02 * expected, "{removed} {expected}");
    // Its program posts on every post, and reads back.
    for post in ["haas_mill", "fanuc_mill", "rs274"] {
        let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": post}));
        assert!(
            posted["notes"].as_array().unwrap().is_empty() && posted["text"].as_str().unwrap().to_uppercase().contains("POCKET 1"),
            "{post}: {posted}"
        );
    }
    // Rest machining of one is not built yet: the operation keeps it, and its toolpath says why
    // there is none.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "pocket": {"pockets": [[-30, -35]], "rest": 16.0}}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(why.contains("rest machining of an open pocket"), "{why}");
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "pocket": {"pockets": [[-30, -35]]}}));
    // Something hanging over the floor is in the tool's way: refused when the pocket is cut.
    boxed(&mut s, [40.0, 5.0, 17.0], [20.0, 10.0, 3.0], "join");
    let said = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(said.contains("reaches out past the foot of its walls"), "{said}");
}

#[test]
fn open_pockets_of_other_shapes_are_found_with_what_stands_on_them() {
    // The plate's top taken down 6 mm all round a boss 40 x 30 in its middle: the floor round
    // the boss, with the boss the one thing standing on it.
    let mut s = plate();
    for (corner, size) in [
        ([0.0, 0.0, 14.0], [100.0, 25.0, 6.0]),
        ([0.0, 55.0, 14.0], [100.0, 25.0, 6.0]),
        ([0.0, 25.0, 14.0], [30.0, 30.0, 6.0]),
        ([70.0, 25.0, 14.0], [30.0, 30.0, 6.0]),
    ] {
        boxed(&mut s, corner, size, "cut");
    }
    let found = run(&mut s, "cam.setup.pockets", json!({"id": "setup-1"}))["pockets"].clone();
    assert_eq!(found.as_array().map(Vec::len), Some(1), "{found}");
    assert_eq!(
        (found[0]["open"].clone(), found[0]["islands"].clone(), found[0]["size"].clone()),
        (json!(true), json!(1), json!([100.0, 80.0])),
        "{found}"
    );
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [found[0]["at"].clone()]}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    // 17 cuts at a level: four at the plate's corners 41 mm from the boss and four 37 mm from
    // it, two along its ends 33 mm from it, and seven all the way round, 29 mm from it to 5.
    assert_eq!((t["numbers"]["open"].clone(), t["numbers"]["rings"].clone()), (json!([true]), json!([17])), "{}", t["numbers"]);
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.25}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    // What is taken: everything over the floor and the millimetre of stock round the plate, 7
    // mm down, but for the boss.
    let (removed, expected) = (sim["operations"][0]["removed"].as_f64().unwrap(), (102.0 * 82.0 - 40.0 * 30.0) * 7.0);
    assert!((removed - expected).abs() < 0.01 * expected, "{removed} {expected}");
}

#[test]
fn an_operations_heights_come_from_where_they_say_and_follow_the_model() {
    // The plate (100 x 80 x 20, the WCS at the stock's top: the plate's top is Z -1, its bottom
    // Z -21), a pocket 60 x 40 x 6 in its top (floor at Z -7) and the 10 mm end mill.
    let mut s = plate();
    boxed(&mut s, [20.0, 20.0, 14.0], [60.0, 40.0, 6.0], "cut");
    let path = |s: &mut Session| run(s, "cam.op.toolpath", json!({"id": "op-1"}));
    // A facing 2 mm above the stock's top down to half a millimetre under the model's top.
    run(
        &mut s,
        "cam.op.face",
        json!({"setup": "setup-1", "tool": 2, "heights": {"top": {"from": "stock_top", "offset": 2}, "bottom": {"from": "model_top", "offset": -0.5}}}),
    );
    let t = path(&mut s);
    assert_eq!(t["numbers"]["levels"], json!([-1.5]), "{}", t["numbers"]);
    // Kept as references: the operation says where they are measured from, not the Z.
    let kept = |s: &mut Session| run(s, "cam.data", json!({}))["data"]["setups"][0]["operations"][0]["heights"].clone();
    assert_eq!(kept(&mut s)["bottom"], json!({"from": "model_top", "offset": -0.5}));
    // Its own clearance and retract: 40 above the stock and 3 above the model's top (Z 2). The
    // toolpath travels at the one, and the rest of the setup's operations keep the setup's 25.
    run(
        &mut s,
        "cam.op.edit",
        json!({"id": "op-1", "heights": {"clearance": {"from": "stock_top", "offset": 40}, "retract": {"from": "model_top", "offset": 3}}}),
    );
    let t = path(&mut s);
    assert_eq!(t["max"][2].as_f64(), Some(40.0), "{t}");
    assert_eq!(t["numbers"]["levels"], json!([-1.0]), "the edit gave it its own top and bottom again");
    // `{}` gives it its own heights again.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "heights": {}}));
    assert_eq!((kept(&mut s), path(&mut s)["max"][2].as_f64()), (json!(null), Some(25.0)));
    run(&mut s, "cam.op.delete", json!({"id": "op-1"}));

    // The pocket with 0.5 left on its floor: the bottom from the feature, half a millimetre up.
    run(
        &mut s,
        "cam.op.pocket",
        json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [[0, 0]]}, "heights": {"bottom": {"from": "feature", "offset": 0.5}}}),
    );
    let id = run(&mut s, "cam.data", json!({}))["data"]["setups"][0]["operations"][0]["id"].clone();
    let levels = |s: &mut Session| run(s, "cam.op.toolpath", json!({"id": id.clone()}))["numbers"]["levels"].clone();
    assert_eq!(levels(&mut s), json!([[-3.25, -6.5]]));
    // Made 2 mm deeper on the model, the pocket's bottom follows it.
    boxed(&mut s, [20.0, 20.0, 12.0], [60.0, 40.0, 2.0], "cut");
    assert_eq!(levels(&mut s), json!([[-4.25, -8.5]]));
    // Its bottom from a point picked on the plate's top (Z 20 in the model, -1 in the WCS) less
    // 3 mm: one Z, Z -4, in one level.
    run(&mut s, "cam.op.edit", json!({"id": id.clone(), "heights": {"bottom": {"from": "point", "offset": -3, "at": [5, 5, 20]}}}));
    assert_eq!(levels(&mut s), json!([[-4.0]]));
    // Below the floor as one Z: refused with what to do instead.
    run(&mut s, "cam.op.edit", json!({"id": id.clone(), "heights": {"bottom": {"from": "z", "offset": -12}}}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": id.clone()}));
    assert!(why.contains("give the floor an offset"), "{why}");
    // A retract above the clearance, a point without its place, a reference that is no reference.
    for wrong in [
        json!({"retract": {"from": "stock_top", "offset": 30}}),
        json!({"top": {"from": "point"}}),
        json!({"top": {"from": "moon"}}),
        json!({"top": {"offset": "up"}}),
    ] {
        let edited = s.execute("cam.op.edit", &json!({"id": id.clone(), "heights": wrong.clone()}));
        let worked = edited.is_ok() && s.execute("cam.op.toolpath", &json!({"id": id.clone()})).is_ok();
        assert!(!worked, "{wrong} was taken");
    }
}

#[test]
fn holes_go_down_to_the_bottom_their_heights_give_and_a_chamfer_takes_no_bottom() {
    // Three holes 10 deep from the block's top (Z -1): their bottom 2 mm above the stock's
    // bottom (Z -21 + 2) instead is a depth of 18.
    let mut s = drilling();
    run(
        &mut s,
        "cam.op.drill",
        json!({"setup": "setup-1", "tool": 3, "drill": three_holes(), "heights": {"bottom": {"from": "stock_bottom", "offset": 2}}}),
    );
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert_eq!(t["numbers"]["bottom"].as_f64(), Some(-19.0), "{}", t["numbers"]);
    // From the stock's top instead of the holes' own top: the same bottom, a hole 18 deep.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "heights": {"top": {"from": "stock_top"}, "bottom": {"from": "z", "offset": -11}}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert_eq!(t["numbers"]["bottom"].as_f64(), Some(-11.0), "{}", t["numbers"]);
    // A bottom above the top: refused with both.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "heights": {"bottom": {"from": "stock_top", "offset": 5}}}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(why.contains("must be below the top"), "{why}");
    // A chamfer goes as deep as its width: a bottom height is refused, and says why.
    run(&mut s, "cam.tool.create", json!({"tool": chamfer10()}));
    run(&mut s, "cam.op.chamfer", json!({"setup": "setup-1", "tool": 6, "heights": {"bottom": {"from": "model_bottom"}}}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-2"}));
    assert!(why.contains("a chamfer goes as deep as its width"), "{why}");
}

#[test]
fn a_contour_goes_round_a_chain_of_edges_picked_on_the_model() {
    use std::f64::consts::PI;
    // A boss 40 x 40 x 10 on the plate's top: the model is 30 high, so in the WCS the boss's top
    // is Z -1, the plate's top (the boss's base) Z -11, and the boss spans X and Y -20 to 20.
    let mut s = plate();
    boxed(&mut s, [30.0, 20.0, 20.0], [40.0, 40.0, 10.0], "join");
    // One click on the boss's base edge picks its whole outline: four edges through four corners.
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 2, "contour": {"edges": [[50, 20, 20]]}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let n = &t["numbers"];
    // Down to the chain's height in levels of at most 5; round it 5 from its walls: four sides
    // of 40 and a quarter circle of 5 at each corner.
    assert_eq!(n["levels"].as_array().and_then(|l| l.last()).and_then(Value::as_f64), Some(-11.0), "{n}");
    assert!((n["round"].as_f64().unwrap() - (160.0 + 10.0 * PI)).abs() < 1e-6, "{n}");
    assert_eq!(t["min"][2].as_f64(), Some(-11.0));
    // Simulated: nothing is cut into, no rapid meets stock.
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.5}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    // The bottom a millimetre above the chain, from its heights: the last level is Z -10.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "heights": {"bottom": {"from": "feature", "offset": 1}}}));
    let n = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}))["numbers"].clone();
    assert_eq!(n["levels"].as_array().and_then(|l| l.last()).and_then(Value::as_f64), Some(-10.0), "{n}");
    // Below the chain, into the plate: the plate reaches out past the boss's outline there, and
    // the contour would cut into it: refused, saying what to do.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "heights": {"bottom": {"from": "feature", "offset": -2}}}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(why.contains("reaches out past the chains picked") && why.contains("'Plate'"), "{why}");
    // A point near no level edge picks nothing, and says so.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "heights": {}, "contour": {"edges": [[50, 40, 25]]}}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(why.contains("no edge lying level is near the point picked"), "{why}");
}

#[test]
fn an_inside_contour_goes_round_the_floor_edge_of_a_pocket_picked_on_the_model() {
    // The plate's pocket 60 x 40, 6 deep: its floor at Z -7 in the WCS, its walls at X -30 and 30,
    // Y -20 and 20. One click on the bottom edge of its front wall picks the floor's outline.
    let mut s = plate();
    boxed(&mut s, [20.0, 20.0, 14.0], [60.0, 40.0, 6.0], "cut");
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 2, "contour": {"side": "inside", "edges": [[50, 20, 14]]}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let n = &t["numbers"];
    // Round the inside 5 from the walls (a rectangle 50 x 30), down to the floor.
    assert!((n["round"].as_f64().unwrap() - 160.0).abs() < 1e-6, "{n}");
    assert!(near(&t["min"], [-25.0, -15.0, -7.0]) && t["max"][0].as_f64() == Some(25.0), "{t}");
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.5}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    // An island in the pocket stands inside the chain: refused, pointing at Pocket.
    boxed(&mut s, [45.0, 35.0, 14.0], [10.0, 10.0, 6.0], "join");
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(why.contains("stands inside the chain picked") && why.contains("Pocket"), "{why}");
    // Openings found and edges picked at once: refused before the model is read.
    let why = refused(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": {"side": "inside", "edges": [[50, 20, 14]], "openings": [[0, 0]]}}));
    assert!(why.contains("not both"), "{why}");
}

/// The points of the feed moves of the toolpath of operation `id` below the height `under`, as
/// X and Y in the WCS.
fn fed_below(s: &mut Session, id: &str, under: f64) -> Vec<[f64; 2]> {
    let t = run(s, "cam.op.toolpath", json!({"id": id}));
    let f = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
    t["toolpath"]["moves"]
        .as_array()
        .map(|moves| moves.iter().filter(|m| m["kind"] != "rapid" && f(&m["to"][2]) < under).map(|m| [f(&m["to"][0]), f(&m["to"][1])]).collect())
        .unwrap_or_default()
}

/// How far the point `p` is from the box from `min` to `max` (0 inside it).
fn off_box(p: &[f64; 2], min: [f64; 2], max: [f64; 2]) -> f64 {
    let out = |v: f64, lo: f64, hi: f64| (lo - v).max(v - hi).max(0.0);
    out(p[0], min[0], max[0]).hypot(out(p[1], min[1], max[1]))
}

/// Whether the toolpaths `a` and `b` (as `cam.op.toolpath` gives them) cut the same: the same
/// numbers, as long, over the same box (a ring may start elsewhere along it).
fn same_cut(a: &Value, b: &Value) -> bool {
    let f = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
    let close = |k: &str| (0..3).all(|i| (f(&a[k][i]) - f(&b[k][i])).abs() <= 1e-6);
    a["numbers"] == b["numbers"] && close("min") && close("max") && (f(&a["feed_length"]) - f(&b["feed_length"])).abs() <= 1e-6
}

#[test]
fn a_pocket_is_cut_inside_chains_of_edges_picked_on_the_model() {
    // The plate's pocket 60 x 40, 6 deep: its floor at Z -7 in the WCS, its walls at X -30 and
    // 30, Y -20 and 20. One click on the bottom edge of its front wall picks the floor's outline,
    // and the pocket inside it is the one found there, cut the same way.
    let mut s = plate();
    boxed(&mut s, [20.0, 20.0, 14.0], [60.0, 40.0, 6.0], "cut");
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"edges": [[50, 20, 14]]}}));
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [[0, 0]]}}));
    let (chain, found) = (run(&mut s, "cam.op.toolpath", json!({"id": "op-1"})), run(&mut s, "cam.op.toolpath", json!({"id": "op-2"})));
    assert_eq!((&chain["numbers"]["levels"], &chain["numbers"]["rings"]), (&json!([[-3.5, -7.0]]), &json!([4])), "{}", chain["numbers"]);
    assert!(same_cut(&chain, &found), "{chain:#} {found:#}");
    // Picked at its top edge instead, there is nothing inside to cut down to: refused, saying
    // what to do; with the bottom given in its heights, it is cut to there.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "pocket": {"edges": [[50, 20, 20]]}}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(why.contains("at the part's top") && why.contains("give the bottom in the heights"), "{why}");
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "heights": {"bottom": {"from": "z", "offset": -7}}}));
    assert!(same_cut(&run(&mut s, "cam.op.toolpath", json!({"id": "op-1"})), &found));
    // Its top edge and its foot picked together are one pocket, to its foot.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "heights": {}, "pocket": {"edges": [[50, 20, 20], [50, 20, 14]]}}));
    assert!(same_cut(&run(&mut s, "cam.op.toolpath", json!({"id": "op-1"})), &found));
    // Below its floor, the part is in the way: refused with the body's name.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "heights": {"bottom": {"from": "z", "offset": -9}}, "pocket": {"edges": [[50, 20, 14]]}}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(why.contains("'Plate' is in the way above the floor of the pocket inside the chain at"), "{why}");
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "heights": {}}));

    // An island 10 x 10 standing in it to the plate's top (X -20 to -10, Y -10 to 0), and a
    // pocket 20 x 16 in its floor 4 deeper (to Z -11; X 5 to 25, Y -5 to 11).
    boxed(&mut s, [30.0, 30.0, 14.0], [10.0, 10.0, 6.0], "join");
    boxed(&mut s, [55.0, 35.0, 10.0], [20.0, 16.0, 4.0], "cut");
    // The floor's chain: the island is gone round as the pocket found there goes round it; the
    // deeper pocket is air under the floor.
    let (chain, found) = (run(&mut s, "cam.op.toolpath", json!({"id": "op-1"})), run(&mut s, "cam.op.toolpath", json!({"id": "op-2"})));
    assert!(same_cut(&chain, &found), "{chain:#} {found:#}");
    // The tool's centre keeps 5 from it.
    assert!(fed_below(&mut s, "op-1", -1.0).iter().all(|p| off_box(p, [-20.0, -10.0], [-10.0, 0.0]) >= 5.0 - 1e-6));
    // The island's top edge picked as well is the same island.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "pocket": {"edges": [[50, 20, 14], [35, 30, 20]]}}));
    assert!(same_cut(&run(&mut s, "cam.op.toolpath", json!({"id": "op-1"})), &found));
    // The deeper pocket's floor edge picked too: below the first chain, it is a pocket of its
    // own, cut to its floor.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "pocket": {"edges": [[50, 20, 14], [65, 35, 10]]}}));
    let both = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let levels = both["numbers"]["levels"].as_array().unwrap();
    assert!(
        levels.len() == 2 && levels[0] == json!([-3.5, -7.0]) && levels[1].as_array().and_then(|l| l.last()) == Some(&json!(-11.0)),
        "{levels:?}"
    );
    // Its top edge, on the first pocket's floor, picked instead: an island of the first pocket,
    // left standing (the tool's centre keeps 5 from it).
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "pocket": {"edges": [[50, 20, 14], [65, 35, 14]]}}));
    let kept = fed_below(&mut s, "op-1", -1.0);
    assert!(!kept.is_empty() && kept.iter().all(|p| off_box(p, [5.0, -5.0], [25.0, 11.0]) >= 5.0 - 1e-6), "{kept:?}");
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.5}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    // Edges picked and pockets found at once: refused before the model is read.
    let why = refused(&mut s, "cam.op.edit", json!({"id": "op-1", "pocket": {"edges": [[50, 20, 14]], "pockets": [[0, 0]]}}));
    assert!(why.contains("not both"), "{why}");
}

#[test]
fn a_chamfer_breaks_chains_of_edges_picked_each_at_its_own_height() {
    use std::f64::consts::PI;
    // The plate with a boss 20 x 20 standing 5 on its top (X 10 to 30, Y 10 to 30 of the plate)
    // and a pocket 30 x 20, 6 deep (X 50 to 80, Y 30 to 50). The model is 25 high and the stock
    // 1 more, so in the WCS the boss's top is Z -1 and the plate's top (the pocket's rim) Z -6.
    let mut s = plate();
    boxed(&mut s, [10.0, 10.0, 20.0], [20.0, 20.0, 5.0], "join");
    boxed(&mut s, [50.0, 30.0, 14.0], [30.0, 20.0, 6.0], "cut");
    run(&mut s, "cam.tool.create", json!({"tool": chamfer10()}));
    // The boss's top front edge and the pocket's front rim, one click each.
    let chains = json!({"edges": "chains", "chains": [[20, 10, 25], [65, 30, 20]]});
    run(&mut s, "cam.op.chamfer", json!({"setup": "setup-1", "tool": 6, "chamfer": chains}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let n = &t["numbers"];
    // Each at its own height: 1 outside the boss (80 and four quarter circles of 1), then 1
    // inside the rim (28 x 18), the tip 1.5 below each.
    assert_eq!(n["heights"], json!([-1.0, -6.0]), "{n}");
    assert!((n["round"].as_f64().unwrap() - (80.0 + 2.0 * PI + 92.0)).abs() < 1e-6, "{n}");
    assert_eq!((t["min"][2].as_f64(), n["z"].as_f64()), (Some(-7.5), Some(-2.5)));
    // Simulated: the chamfers are cut where they were meant, nothing else is cut into.
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.25}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    // The boss's foot has no wall going down from it: refused, saying why.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "chamfer": {"edges": "chains", "chains": [[20, 10, 20]]}}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(why.contains("is not the top edge of a wall that goes straight down"), "{why}");
    // A boss 1 high: the tool's point goes 1.5 below its top, into the plate beside it.
    boxed(&mut s, [10.0, 50.0, 20.0], [10.0, 10.0, 1.0], "join");
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "chamfer": {"edges": "chains", "chains": [[15, 50, 21]]}}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(why.contains("something of the part stands within") && why.contains("the tool would cut into it"), "{why}");
    // Each edge is at its own height: a top in the heights is refused.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "chamfer": chains, "heights": {"top": {"from": "z", "offset": -1}}}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(why.contains("takes no top"), "{why}");
    // Chains with another choice of edges: refused before the model is read.
    let why = refused(&mut s, "cam.op.edit", json!({"id": "op-1", "chamfer": {"edges": "all", "chains": [[20, 10, 25]]}}));
    assert!(why.contains("they go with edges: chains"), "{why}");
}

/// The Haas-style post as a shop might keep its own: another id, a vendor and a version, and a
/// note for the operator at the program's start.
fn shop_post(version: &str) -> String {
    let (_, json) = solidcraft_cam::BUILTIN_POSTS.iter().find(|(id, _)| *id == "haas_mill").unwrap();
    let mut post: Value = serde_json::from_str(json).unwrap();
    post["id"] = json!("shop_haas");
    post["name"] = json!("Our VF-4SS");
    post["vendor"] = json!("A shop");
    post["version"] = json!(version);
    post["properties"].as_array_mut().unwrap().push(json!({"id": "note", "label": "Note for the operator", "kind": "text", "default": ""}));
    post["sequences"]["program_start"].as_array_mut().unwrap().push(json!({"line": "({note})", "when": "note"}));
    serde_json::to_string_pretty(&post).unwrap()
}

#[test]
fn post_files_in_the_post_folder_are_listed_added_and_posted_with() {
    let mut s = shop();
    let dir = std::env::temp_dir().join(format!("solidcraft-cam-posts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let folder = dir.join("posts").to_string_lossy().to_string();
    let downloads = dir.join("downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    let file = downloads.join("vf4ss-post.json").to_string_lossy().to_string();
    std::fs::write(&file, shop_post("1.0")).unwrap();
    // No folder yet: only the posts built in.
    let listed = run(&mut s, "cam.posts.list", json!({"folder": folder}));
    assert_eq!(listed["posts"].as_array().unwrap().len(), 5);
    assert_eq!((listed["folder"].clone(), listed["unread"].clone()), (json!(folder), json!([])));
    // Added: copied into the folder (made for it) as its id names it, the file's own text.
    let added = run(&mut s, "cam.posts.add", json!({"file": file, "folder": folder}));
    let kept = std::path::Path::new(&folder).join("shop_haas.json").to_string_lossy().to_string();
    assert_eq!(added, json!({"post": kept, "id": "shop_haas", "name": "Our VF-4SS", "vendor": "A shop", "version": "1.0"}));
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), shop_post("1.0"));
    // Listed after the posts built in, with who made it and what it offers.
    let library = crate::cmd::manufacture_post_library(Some(&folder));
    let ours = &library.posts[5];
    assert_eq!(
        (ours.post.as_str(), ours.file.as_deref(), ours.vendor.as_str(), ours.version.as_str()),
        (kept.as_str(), Some(kept.as_str()), "A shop", "1.0")
    );
    assert_eq!(ours.properties.iter().map(|p| (p.id.as_str(), p.kind.as_str())).collect::<Vec<_>>(), [("table_home", "bool"), ("note", "text")]);
    assert_eq!(run(&mut s, "cam.posts.list", json!({"folder": folder}))["posts"][5]["post"], json!(kept));
    // Posted with by its path, its properties set: the note said, the table left where it is.
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": kept, "properties": {"note": "Soft jaws, op 1", "table_home": false}}));
    let text = posted["text"].as_str().unwrap();
    assert!(text.starts_with("%\nO00001 (SETUP 1)\n(SOFT JAWS OP 1)\n"), "{text}");
    assert!(text.ends_with("G28 G91 Z0.\nG90\nM30\n%\n"), "{text}");
    assert_eq!(posted["post"], json!(kept));
    // A newer version replaces it only when asked to, and says which it replaced.
    std::fs::write(&file, shop_post("1.1")).unwrap();
    let again = refused(&mut s, "cam.posts.add", json!({"file": file, "folder": folder}));
    assert!(again.contains("has shop_haas.json already (version 1.0); add it with replace"), "{again}");
    let replaced = run(&mut s, "cam.posts.add", json!({"file": file, "folder": folder, "replace": true}));
    assert_eq!((replaced["version"].clone(), replaced["replaced"].clone()), (json!("1.1"), json!("1.0")));
    // Adding the folder's own file changes nothing.
    assert_eq!(run(&mut s, "cam.posts.add", json!({"file": kept, "folder": folder}))["replaced"], json!(null));
    // A file in the folder that is no post is listed with why; other files are not posts.
    std::fs::write(std::path::Path::new(&folder).join("broken.json"), "{\"format\": 1}").unwrap();
    std::fs::write(std::path::Path::new(&folder).join("readme.txt"), "posts go here").unwrap();
    let library = crate::cmd::manufacture_post_library(Some(&folder));
    assert_eq!(library.posts.len(), 6);
    assert_eq!(library.unread.len(), 1);
    assert!(library.unread[0].file.ends_with("broken.json") && library.unread[0].why.contains("missing field"), "{:?}", library.unread);
    // Refused, with why: a property the post has not, a value it does not take, a post that is
    // neither built in nor a file, a file that is no post, a file that is not there.
    let bad = |s: &mut Session, params: Value| refused(s, "cam.post", params);
    assert!(
        bad(&mut s, json!({"setup": "setup-1", "post": kept, "properties": {"coolant": true}}))
            .contains("no property 'coolant' (it has table_home, note)")
    );
    assert!(bad(&mut s, json!({"setup": "setup-1", "post": "haas_mill", "properties": {"table_home": "yes"}})).contains("yes or no"));
    let unknown = bad(&mut s, json!({"setup": "setup-1", "post": "mazak"}));
    assert!(
        unknown.contains("no post 'mazak' (built in: fanuc_lathe, fanuc_mill, haas_lathe, haas_mill, rs274; a post file is named by its path"),
        "{unknown}"
    );
    let broken = std::path::Path::new(&folder).join("broken.json").to_string_lossy().to_string();
    assert!(bad(&mut s, json!({"setup": "setup-1", "post": broken})).contains("missing field"));
    assert!(bad(&mut s, json!({"setup": "setup-1", "post": dir.join("gone.json").to_string_lossy()})).contains("could not read the post file"));
    assert!(refused(&mut s, "cam.posts.add", json!({"file": broken, "folder": folder})).contains("missing field"));
    assert!(refused(&mut s, "cam.posts.add", json!({"file": "post.txt", "folder": folder})).contains("a post file is a .json file"));
    assert_eq!(run(&mut s, "cam.posts.list", json!({"folder": ""}))["unread"][0]["why"], json!("invalid post folder path"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The drill moves of operation `id`: where each goes down to, its R plane and what it returns to.
fn drill_moves(s: &mut Session, id: &str) -> Vec<([f64; 3], f64, f64)> {
    let t = run(s, "cam.op.toolpath", json!({"id": id}));
    let f = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
    let rounded = |v: f64| (v * 1e6).round() / 1e6;
    t["toolpath"]["moves"]
        .as_array()
        .map(|moves| {
            moves
                .iter()
                .filter(|m| m["kind"] == "drill")
                .map(|m| ([rounded(f(&m["to"][0])), rounded(f(&m["to"][1])), rounded(f(&m["to"][2]))], f(&m["r"]), f(&m["retract"])))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn holes_of_any_size_picked_on_the_model_are_drilled_each_from_its_own_top_to_its_own_bottom() {
    // The block with its holes (`holed`), its corner at the model's origin and its top at Z 20; in
    // the WCS its top is Z -1 and its middle X 0 Y 0. One point on the wall of a hole of 6 through
    // it, one on the floor of a hole of 8 (10 deep, flat), one on the counterbore's wall (12, 4
    // deep, flat) and one on the wall of the hole of 6 under it, whose top is the counterbore's
    // floor (Z -5); and the first hole again, lower down its wall.
    let mut s = holed();
    let picked = json!([[53.0, 10.0, 12.0], [30.0, 10.0, 10.0], [16.0, 10.0, 18.0], [13.0, 10.0, 8.0], [47.0, 10.0, 5.0]]);
    let drill = json!({"picked": picked, "r_above": 2, "cycle": {"type": "drill", "dwell": 0}});
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": drill}));
    // Each by its own bottom (decision 0012): a through hole 1 past the part to the drill's full
    // diameter (its 118° point is 5 / tan 59° = 3.004 long), a flat floor to the tip. R 2 above
    // each hole's own top; between holes up to the highest R, 1. The first hole picked twice is
    // drilled once, and the nearest is drilled next.
    let point = 5.0 / 59f64.to_radians().tan();
    let deep = |v: f64| (v * 1e6).round() / 1e6;
    assert_eq!(
        drill_moves(&mut s, "op-1"),
        vec![
            ([20.0, -10.0, deep(-22.0 - point)], 1.0, 1.0),
            ([0.0, -10.0, -11.0], 1.0, 1.0),
            ([-20.0, -10.0, -5.0], 1.0, 1.0),
            ([-20.0, -10.0, deep(-22.0 - point)], -3.0, 1.0),
        ]
    );
    // The design keeps the points picked, not the holes they found.
    let data = run(&mut s, "cam.data", json!({}))["data"].clone();
    let kept = &data["setups"][0]["operations"][0]["operation"]["drill"];
    assert_eq!((kept["picked"].clone(), kept.get("holes")), (picked.clone(), None), "{kept}");
    // Posted for the Haas: each hole a canned cycle back to its own R plane, or to the R plane the
    // tool came across at; the program reads back as its toolpath (cam.post refuses one that doesn't).
    let haas = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    let text = haas["text"].as_str().unwrap();
    assert!(text.contains("G99 G81 X20. Y-10. Z-25.004 R1. F") && text.contains("G98 G81 X-20. Y-10. Z-25.004 R-3. F"), "{text}");
    assert!(haas["notes"].as_array().is_none_or(|notes| notes.iter().all(|n| !n.as_str().unwrap_or("").contains("plain moves"))), "{haas}");
    // A depth given is each hole's own depth below its own top.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "drill": {"picked": picked, "depth": 3, "cycle": {"type": "drill", "dwell": 0}}}));
    let bottoms: Vec<f64> = drill_moves(&mut s, "op-1").iter().map(|(to, ..)| to[2]).collect();
    assert_eq!(bottoms, vec![-4.0, -4.0, -4.0, -8.0]);
    // The heights' own bottom is each hole's, and its offset goes to every one: 0.5 deeper each.
    let heights = json!({"bottom": {"from": "feature", "offset": -0.5}});
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "heights": heights, "drill": {"picked": picked, "cycle": {"type": "drill", "dwell": 0}}}));
    let bottoms: Vec<f64> = drill_moves(&mut s, "op-1").iter().map(|(to, ..)| to[2]).collect();
    assert_eq!(bottoms, vec![deep(-22.5 - point), -11.5, -5.5, deep(-22.5 - point)]);
    // Another reference is one Z for all of them: Z -8, to each one's full diameter or tip.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "heights": {"bottom": {"from": "z", "offset": -8}}}));
    let bottoms: Vec<f64> = drill_moves(&mut s, "op-1").iter().map(|(to, ..)| to[2]).collect();
    assert_eq!(bottoms, vec![deep(-8.0 - point), -8.0, -8.0, deep(-8.0 - point)]);
}

#[test]
fn a_hole_picked_that_is_not_there_is_refused_by_its_point() {
    let mut s = holed();
    // A point on the block's top is on no hole: refused with it, when the toolpath is worked out.
    let drill = json!({"picked": [[53.0, 10.0, 12.0], [30.0, 20.0, 20.0]], "cycle": {"type": "drill", "dwell": 0}});
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": drill}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(why.contains("the hole picked at X 30.000 mm Y 20.000 mm Z 20.000 mm is not there now"), "{why}");
    // Holes, holes picked and points are one at a time, and a point's depth is the operation's.
    let both = json!({"holes": [[0, 0]], "picked": [[53.0, 10.0, 12.0]], "depth": 5, "cycle": {"type": "drill", "dwell": 0}});
    assert!(refused(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": both})).contains("one of them, not several"));
    let points = json!({"points": [[30.0, 20.0, 20.0]], "cycle": {"type": "drill", "dwell": 0}});
    assert!(refused(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": points})).contains("depth"));
}

#[test]
fn points_picked_on_the_model_are_drilled_from_their_own_heights() {
    // Two places on the block's top (Z -1 in the WCS), between its holes, and one on the floor of
    // a hole of 8 (10 down): 2 deep each to the drill's tip, as the operation says.
    let mut s = holed();
    let drill = json!({"points": [[30.0, 20.0, 20.0], [20.0, 20.0, 20.0], [30.0, 10.0, 10.0]], "depth": 2, "cycle": {"type": "drill", "dwell": 0}});
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": drill}));
    assert_eq!(drill_moves(&mut s, "op-1"), vec![([0.0, 0.0, -3.0], 5.0, 5.0), ([-10.0, 0.0, -3.0], 5.0, 5.0), ([0.0, -10.0, -13.0], 5.0, 5.0)]);
    // The 10 mm drill is wider than the hole of 8: going down it, it cuts its wall, a gouge.
    let gouges = |s: &mut Session| run(s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.5}))["gouge_count"].as_u64();
    assert_eq!(gouges(&mut s), Some(1));
    let drill = json!({"points": [[30.0, 20.0, 20.0], [20.0, 20.0, 20.0]], "depth": 2, "cycle": {"type": "drill", "dwell": 0}});
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "drill": drill}));
    // Where the model has no hole the point is meant to cut into it: the simulation does not
    // call that a gouge. A place drilled as one of a group's holes is one.
    assert_eq!(gouges(&mut s), Some(0));
    let drill = json!({"holes": [[10.0, 0.0]], "depth": 2, "cycle": {"type": "drill", "dwell": 0}});
    run(&mut s, "cam.op.drill", json!({"setup": "setup-1", "tool": 3, "drill": drill}));
    assert_eq!(gouges(&mut s), Some(1));
}

/// The plate with a step along its front (decision 0043 of the CAM work): model Y 0 to 30 lowered
/// 10, so in the WCS a ledge at Z -11 from Y -40 to -10, and the wall's foot along it at Y -10,
/// X -50 to 50.
fn stepped() -> Session {
    let mut s = plate();
    boxed(&mut s, [0.0, 0.0, 10.0], [100.0, 30.0, 10.0], "cut");
    s
}

#[test]
fn a_steps_wall_foot_is_a_chain_of_its_own_and_a_contour_runs_along_it_past_both_ends() {
    let mut s = stepped();
    // The ledge's outline goes on from both ends of the foot, along the part's sides, but those
    // edges are no wall's foot: the foot alone is the chain, open.
    let chain = super::manufacture_chain_at(&s, "setup-1", [50.0, 30.0, 10.0]).unwrap();
    assert!(!chain.closed && (chain.length - 100.0).abs() < 1e-6 && (chain.z + 11.0).abs() < 1e-6, "{chain:?}");
    // And the ledge's front edge is a chain of tops with its two sides, open too: 30 + 100 + 30.
    let front = super::manufacture_chain_at(&s, "setup-1", [50.0, 0.0, 10.0]).unwrap();
    assert!(!front.closed && (front.length - 160.0).abs() < 1e-6, "{front:?}");
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 2, "contour": {"edges": [[50, 30, 10]]}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let n = &t["numbers"];
    assert_eq!(n["levels"].as_array().and_then(|l| l.last()).and_then(Value::as_f64), Some(-11.0), "{n}");
    assert_eq!((&n["tabs"], &n["along"]), (&json!([]), &json!(true)));
    // Every cut runs at Y -15, the tool's radius off the wall, from beside the stock past one end
    // of the part (its cutter clear of the part) to beside it past the other.
    let fed = fed_below(&mut s, "op-1", -0.5);
    assert!(!fed.is_empty() && fed.iter().all(|p| (p[1] + 15.0).abs() < 1e-6), "{fed:?}");
    let (west, east) = fed.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(w, e), p| (w.min(p[0]), e.max(p[0])));
    assert!(west < -55.0 && east > 55.0, "{west} {east}");
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.5}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    // Below the ledge the part reaches out past the wall: what stands above the bottom is then
    // the whole plate, whose outline the chain is not on.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "heights": {"bottom": {"from": "feature", "offset": -2}}}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(why.contains("can't go along the open chain"), "{why}");
    // The ledge's front edge at its own height: what stands above the ledge (the back half) is
    // not beside it, though the edge's two sides run in line with that half's ends.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "heights": {}, "contour": {"edges": [[50, 0, 10]]}}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(why.contains("runs nowhere along it") && why.contains("with the bottom given below it"), "{why}");
    // Tabs: nothing is cut free along an open chain.
    let tabs = json!({"edges": [[50, 30, 10]], "tabs": {"count": 2}});
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "contour": tabs}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(why.contains("takes no tabs"), "{why}");
}

#[test]
fn closed_and_open_chains_picked_together_are_refused_with_what_to_do() {
    // A boss 20 x 20 x 5 on the ledge and the wall's foot: a contour goes round one or along the
    // other.
    let mut s = stepped();
    boxed(&mut s, [40.0, 5.0, 10.0], [20.0, 20.0, 5.0], "join");
    run(&mut s, "cam.op.contour", json!({"setup": "setup-1", "tool": 2, "contour": {"edges": [[50, 5, 10], [80, 30, 10]]}}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(why.contains("closed and open") && why.contains("make one contour of each"), "{why}");
}

#[test]
fn a_pocket_beside_an_open_chain_is_the_open_pocket_found_there() {
    // The step's ledge, picked by its wall's foot, is cut as the pocket open at a side that is
    // found on the model there (decision 0035), the same way.
    let mut s = stepped();
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"edges": [[50, 30, 10]]}}));
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [[0, -25]]}}));
    let (chain, found) = (run(&mut s, "cam.op.toolpath", json!({"id": "op-1"})), run(&mut s, "cam.op.toolpath", json!({"id": "op-2"})));
    assert_eq!(chain["numbers"]["open"], json!([true]), "{}", chain["numbers"]);
    assert!(same_cut(&chain, &found), "{chain:#} {found:#}");
    // The ledge's front edge is the top of a wall, with nothing beside it to pocket.
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "pocket": {"edges": [[50, 0, 10]]}}));
    let why = refused(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(why.contains("the top edge of a wall") && why.contains("the foot of its wall"), "{why}");
    // A channel open at one end, picked by its walls' foot (one chain, round its closed end):
    // the same as the channel found there. Model X 40 to 60, Y 50 to 80, 6 deep.
    let mut s = plate();
    boxed(&mut s, [40.0, 50.0, 14.0], [20.0, 30.0, 6.0], "cut");
    let chain = super::manufacture_chain_at(&s, "setup-1", [50.0, 50.0, 14.0]).unwrap();
    assert!(!chain.closed && (chain.length - 80.0).abs() < 1e-6, "{chain:?}");
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"edges": [[50, 50, 14]]}}));
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [[0, 25]]}}));
    let (chain, found) = (run(&mut s, "cam.op.toolpath", json!({"id": "op-1"})), run(&mut s, "cam.op.toolpath", json!({"id": "op-2"})));
    assert!(same_cut(&chain, &found), "{chain:#} {found:#}");
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.5}));
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
}

/// Decision 0074: a selection of a setup's operations simulated and posted. The plate (1 mm of stock over it) with a pocket
/// 60 x 40, 6 deep, faced and then pocketed with the 10 mm end mill. Worked out by hand: in the whole setup the pocket
/// removes its 6 mm (the facing took the millimetre over it); alone, from the raw stock, 7, so 7/6 as much (its corners'
/// radii the same in both). Posted alone, the program has the pocket only, and says it has 1 of the 2.
#[test]
fn a_selection_of_operations_is_simulated_from_the_raw_stock_and_posted_with_a_warning() {
    let mut s = plate();
    boxed(&mut s, [20.0, 20.0, 14.0], [60.0, 40.0, 6.0], "cut");
    run(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 2}));
    let pocket = run(&mut s, "cam.setup.pockets", json!({"id": "setup-1"}))["pockets"][0]["at"].clone();
    run(&mut s, "cam.op.pocket", json!({"setup": "setup-1", "tool": 2, "pocket": {"pockets": [pocket]}}));
    let removed =
        |sim: &Value, id: &str| sim["operations"].as_array().unwrap().iter().find(|op| op["id"] == id).and_then(|op| op["removed"].as_f64());
    let whole = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.5}));
    let alone = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.5, "operations": ["op-2"]}));
    assert_eq!(alone["operations"].as_array().map(Vec::len), Some(1), "{alone}");
    let (after_facing, from_raw) = (removed(&whole, "op-2").unwrap(), removed(&alone, "op-2").unwrap());
    assert!((from_raw / after_facing - 7.0 / 6.0).abs() < 0.01, "{from_raw} mm3 alone, {after_facing} after the facing");
    assert!(alone["notes"].to_string().contains("1 of the setup's 2 operations, from the raw stock"), "{}", alone["notes"]);
    assert!(!whole["notes"].to_string().contains("of the setup's"), "{}", whole["notes"]);
    // Posted alone: the pocket's moves, not the facing's, and the warning; the whole program has no such warning.
    let posted = |s: &mut Session, more: Value| {
        let mut p = json!({"setup": "setup-1", "post": "haas_mill", "units": "mm"});
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        run(s, "cam.post", p)
    };
    let (all, some) = (posted(&mut s, json!({})), posted(&mut s, json!({"operations": ["op-2"]})));
    // (Its comments are in capitals.)
    let names = |p: &Value| ["(FACE 1)", "(POCKET 2)"].map(|name| p["text"].as_str().unwrap().contains(name));
    assert_eq!((names(&all), names(&some)), ([true, true], [false, true]));
    assert!(some["warnings"].to_string().contains("this program has 1 of the setup's 2 operations"), "{}", some["warnings"]);
    assert!(!all["warnings"].to_string().contains("of the setup's"), "{}", all["warnings"]);
    assert!(some["moves"].as_u64() < all["moves"].as_u64());
    // One the setup does not have is refused; a suppressed one named is left out, and said.
    let said = refused(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill", "operations": ["op-9"]}));
    assert!(said.contains("no operation 'op-9'"), "{said}");
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "suppressed": true}));
    let named = posted(&mut s, json!({"operations": ["op-1", "op-2"]}));
    assert!(named["notes"].to_string().contains("Face 1 is suppressed: left out"), "{}", named["notes"]);
    assert!(!named["warnings"].to_string().contains("of the setup's"), "the one there is: {}", named["warnings"]);
}

/// Decision 0076: a setup on a lathe is a turning one. Worked out by hand for a bar part 40 across and 50 long along the
/// model's Z (its axis through the model's origin): on the ST-10 the setup turns, its stock is a bar 1 mm bigger in radius
/// (21), 1 mm on the face and 10 mm past the back, and its origin is on the axis at the part's front face, the model's
/// (0, 0, 50): in the WCS the stock runs from Z -60 to 1 and X -21 to 21, round. Back on a mill it is a milling setup with
/// the vise's defaults; a turning setup with a box for stock, or one on a mill, is refused.
#[test]
fn a_setup_on_a_lathe_turns_a_bar_with_its_origin_on_the_axis_at_the_front_face() {
    let mut s = Session::default();
    run(&mut s, "solid.cylinder", json!({"diameter": 40, "height": 50, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"}));
    let placed = crate::cmd::manufacture_setup_preview(&s, "cam.setup.create", &json!({"machine": "haas_st10"})).unwrap();
    let close = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let p = |v: solidcraft_kernel::api::Vec3| [v.x, v.y, v.z];
    assert!(p(placed.origin).iter().zip([0.0, 0.0, 50.0]).all(|(a, b)| close(*a, b)), "{:?}", placed.origin);
    assert!(p(placed.stock.min).iter().zip([-21.0, -21.0, -60.0]).all(|(a, b)| close(*a, b)), "{:?}", placed.stock);
    assert!(p(placed.stock.max).iter().zip([21.0, 21.0, 1.0]).all(|(a, b)| close(*a, b)), "{:?}", placed.stock);
    assert!(placed.round && close(placed.max_rpm, 6000.0), "{placed:?}");
    run(&mut s, "cam.setup.create", json!({"machine": "haas_st10"}));
    let setup = run(&mut s, "cam.data", json!({}))["data"]["setups"][0].clone();
    assert_eq!(
        (setup["kind"].clone(), setup["stock"].clone(), setup["wcs"]["origin"].clone()),
        (
            json!("turning"),
            json!({"kind": "relative_cylinder", "radial": 1.0, "z_min": 10.0, "z_max": 1.0}),
            json!({"kind": "model_box", "anchor": {"x": "center", "y": "center", "z": "max"}})
        )
    );
    // On a mill again: milling, the vise's stock and origin.
    run(&mut s, "cam.setup.edit", json!({"id": "setup-1", "machine": "haas_vf4ss"}));
    let setup = run(&mut s, "cam.data", json!({}))["data"]["setups"][0].clone();
    assert_eq!(
        (setup["kind"].clone(), setup["stock"]["kind"].clone(), setup["wcs"]["origin"]["kind"].clone()),
        (json!("milling"), json!("relative_box"), json!("stock_box"))
    );
    // A turning setup's stock is a bar; and its machine a lathe.
    let said = refused(
        &mut s,
        "cam.setup.create",
        json!({"machine": "haas_st10", "stock": {"kind": "relative_box", "offsets": {"x_min": 1, "x_max": 1, "y_min": 1, "y_max": 1, "z_min": 0, "z_max": 1}}}),
    );
    assert!(said.contains("its stock is a bar"), "{said}");
}

/// A CNMG 432 in a 95° right-hand holder, as `cam.tool.create` takes a lathe's tool (decision 0077): its turning part, and
/// zeros where a cutter's geometry would be.
fn cnmg432() -> Value {
    json!({
        "number": 5, "name": "CNMG 432 in a 95° holder", "kind": "turning",
        "geometry": {"diameter": 0.0, "corner_radius": 0.0, "flute_length": 0.0, "shoulder_length": 0.0, "overall_length": 0.0,
                     "shank_diameter": 0.0, "tip_angle": 0.0, "tip_diameter": 0.0, "thread_pitch": 0.0},
        "flutes": 1, "holder": {"stick_out": 0.0, "segments": []}, "length_offset": 5, "diameter_offset": 5, "coolant": "flood",
        "cutting_data": [{"material": "aluminium", "surface_speed": 300.0, "chip_load": 0.25, "plunge_factor": 0.5, "ramp_factor": 0.5}],
        "overrides": {"rpm": null, "feed": null},
        "turning": {
            "kind": "insert", "side": "outside", "hand": "right",
            "insert": {"shape": "C", "inscribed": 12.7, "thickness": 4.7625, "nose_radius": 0.79375, "clearance": 0.0},
            "holder": {"cutting_edge_angle": 95.0, "shank_width": 20.0, "shank_height": 20.0, "length": 125.0, "overhang": 5.0}
        }
    })
}

/// Decision 0077: a lathe's tool is kept with its insert and holder, is offered to no milling operation's form, and a
/// milling operation that names it is refused; one with no turning part, or a broken one, is refused when it is made.
#[test]
fn a_lathes_tool_is_kept_with_its_insert_and_holder_and_kept_out_of_milling() {
    let mut s = plate();
    run(&mut s, "cam.tool.create", json!({"tool": cnmg432()}));
    let kept = run(&mut s, "cam.data", json!({}))["data"]["tools"].as_array().unwrap().iter().find(|t| t["number"] == 5).cloned().unwrap();
    assert_eq!((kept["kind"].clone(), kept["turning"]["insert"]["shape"].clone()), (json!("turning"), json!("C")));
    for op in ["face", "contour", "pocket", "chamfer", "drill", "slot"] {
        assert!(crate::cmd::manufacture_tools(&s.doc, op).iter().all(|t| t.number != 5), "{op}");
    }
    let said = refused(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 5}));
    assert!(said.contains("a lathe's tool"), "{said}");
    let mut bare = cnmg432();
    bare.as_object_mut().unwrap().remove("turning");
    bare["number"] = json!(6);
    assert!(refused(&mut s, "cam.tool.create", json!({"tool": bare})).contains("turning part"));
    let mut broken = cnmg432();
    (broken["number"], broken["turning"]["insert"]["nose_radius"]) = (json!(7), json!(9.0));
    assert!(refused(&mut s, "cam.tool.create", json!({"tool": broken})).contains("nose radius"));
}

/// Decision 0078: Face on a lathe. A shaft Ø 40 on the ST-10, the bar 1 mm over on the face; T5 a CNMG in a 95° holder.
/// `cam.op.turn_face` makes the operation; its toolpath is the rough at Z 0.2 and the finish at Z 0, each from X 23 to the
/// nose radius past the axis, at 300 m/min under 3000 rev/min. Only lathe tools are offered to it, and a milling operation
/// on the turning setup, or Face on a lathe on a milling one, is refused.
#[test]
fn face_on_a_lathe_faces_the_bar_down_to_the_part_in_passes_across_the_axis() {
    let mut s = Session::default();
    run(&mut s, "solid.cylinder", json!({"diameter": 40, "height": 50, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"}));
    run(&mut s, "cam.setup.create", json!({"machine": "haas_st10"}));
    run(&mut s, "cam.tool.create", json!({"tool": cnmg432()}));
    let offered: Vec<u32> = crate::cmd::manufacture_tools(&s.doc, "turn_face").iter().map(|t| t.number).collect();
    assert_eq!(offered, vec![5]);
    run(&mut s, "cam.op.turn_face", json!({"setup": "setup-1", "tool": 5}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let n = &t["numbers"];
    assert_eq!((n["surface_speed"].clone(), n["top_speed"].clone(), n["feed_per_rev"].clone()), (json!(300.0), json!(3000.0), json!(0.25)));
    let passes: Vec<f64> = n["passes"].as_array().unwrap().iter().filter_map(Value::as_f64).collect();
    assert!(passes.len() == 2 && (passes[0] - 0.2).abs() < 1e-9 && passes[1].abs() < 1e-9, "{passes:?}");
    let cuts: Vec<&Value> = t["toolpath"]["moves"].as_array().unwrap().iter().filter(|m| m["kind"] == "linear").collect();
    assert_eq!(cuts.len(), 2);
    for cut in cuts {
        assert!((cut["to"][0].as_f64().unwrap() + 25.4 / 32.0).abs() < 1e-9, "{cut}");
    }
    // A milling operation on the turning setup, and Face on a lathe on a milling setup.
    let said = refused(&mut s, "cam.op.face", json!({"setup": "setup-1", "tool": 5}));
    assert!(said.contains("lathe's tool") || said.contains("turning setup"), "{said}");
    run(&mut s, "cam.setup.create", json!({}));
    let said = refused(&mut s, "cam.op.turn_face", json!({"setup": "setup-2", "tool": 5}));
    assert!(said.contains("turning setup on a lathe"), "{said}");
}

/// Decision 0078: Face on a lathe posts with a lathe's post, in diameters, its top speed before its surface speed, read back;
/// a mill's post is refused for the turning setup, as a lathe's is for a milling one, each saying which to choose; and the
/// program says what the turning simulation found (decision 0080: since then, simulated).
#[test]
fn a_turning_setups_program_is_a_lathes_and_says_what_its_simulation_found() {
    let mut s = Session::default();
    run(&mut s, "solid.cylinder", json!({"diameter": 40, "height": 50, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"}));
    run(&mut s, "cam.setup.create", json!({"machine": "haas_st10"}));
    run(&mut s, "cam.tool.create", json!({"tool": cnmg432()}));
    run(&mut s, "cam.op.turn_face", json!({"setup": "setup-1", "tool": 5}));
    for post in ["haas_lathe", "fanuc_lathe"] {
        let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": post}));
        let text = posted["text"].as_str().unwrap();
        let at = |line: &str| text.lines().position(|l| l.starts_with(line)).unwrap_or_else(|| panic!("{post}: no {line}\n{text}"));
        assert!(at("T0505") < at("G99") && at("G50 S3000") + 1 == at("G96 S300 M3") && at("G0 X46.") < at("Z3."), "{post}\n{text}");
        assert!(
            posted["notes"].as_array().unwrap().iter().any(|n| n.as_str().is_some_and(|n| n.contains("most stock left over the part"))),
            "{posted}"
        );
    }
    let said = refused(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_mill"}));
    assert!(said.contains("choose a lathe's post"), "{said}");
    run(&mut s, "cam.setup.create", json!({}));
    let said = refused(&mut s, "cam.post", json!({"setup": "setup-2", "post": "haas_lathe"}));
    assert!(said.contains("choose a mill's post") || said.contains("no operations"), "{said}");
}

/// Decision 0079: Rough and Finish on a lathe, from the model's own profile. A shaft Ø 25 for 20 mm at the front and Ø 40 for
/// 30 behind, on the ST-10 in a Ø 42 bar; T5 a CNMG in a 95° holder. Rough cuts the small step in passes to X 12.7 that stop
/// 0.1 before the shoulder; Finish runs along X 12.5, up the shoulder at Z -20 and along X 20; both post with a lathe's post
/// and read back, the finish's corners as arcs in G18.
#[test]
fn rough_and_finish_on_a_lathe_follow_the_models_profile_and_post() {
    let mut s = Session::default();
    run(&mut s, "solid.cylinder", json!({"diameter": 40, "height": 30, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"}));
    run(&mut s, "solid.cylinder", json!({"diameter": 25, "height": 20, "base": [0, 0, 30], "axis": "Z", "operation": "join", "targets": ["Shaft"]}));
    run(&mut s, "cam.setup.create", json!({"machine": "haas_st10"}));
    run(&mut s, "cam.tool.create", json!({"tool": cnmg432()}));
    assert_eq!(crate::cmd::manufacture_tools(&s.doc, "turn_rough").iter().map(|t| t.number).collect::<Vec<_>>(), vec![5]);
    run(&mut s, "cam.op.turn_rough", json!({"setup": "setup-1", "tool": 5}));
    run(&mut s, "cam.op.turn_finish", json!({"setup": "setup-1", "tool": 5}));
    let rough = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let passes: Vec<(f64, f64)> =
        rough["numbers"]["passes"].as_array().unwrap().iter().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect();
    let want = [19.0, 17.0, 15.0, 13.0, 12.7];
    assert_eq!(passes.len(), want.len(), "{passes:?}");
    for ((x, z), w) in passes.iter().zip(want) {
        assert!((x - w).abs() < 1e-6 && (z + 19.9).abs() < 1e-3, "{passes:?}");
    }
    let finish = run(&mut s, "cam.op.toolpath", json!({"id": "op-2"}));
    let moves = finish["toolpath"]["moves"].as_array().unwrap();
    let on = |x: f64| moves.iter().any(|m| m["kind"] == "linear" && (m["to"][0].as_f64().unwrap() - x).abs() < 1e-9);
    assert!(on(12.5) && on(20.0), "{finish}");
    assert!(moves.iter().filter(|m| m["kind"] == "arc").count() >= 2, "the corners round");
    for post in ["haas_lathe", "fanuc_lathe"] {
        let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": post}));
        let text = posted["text"].as_str().unwrap();
        assert!(text.lines().any(|l| l.starts_with("G2 ") || l.starts_with("G3 ")), "{post}: arcs\n{text}");
        assert!(text.lines().any(|l| l.contains("X25.")) && text.lines().any(|l| l.contains("X40.")), "{post}: the diameters\n{text}");
    }
}

/// Decision 0080: a turning setup simulated as the bar's radius along the axis. The stepped shaft faced, roughed and
/// finished: nothing found, nothing cut below the part; after Rough 0.2 left over the diameters, after Finish no more than the
/// nose rounds into the shoulder's corner. A rapid sent through the bar is found, and the program says each.
#[test]
fn a_turning_setup_is_simulated_as_its_bar_and_says_what_it_finds() {
    let mut s = Session::default();
    run(&mut s, "solid.cylinder", json!({"diameter": 40, "height": 30, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"}));
    run(&mut s, "solid.cylinder", json!({"diameter": 25, "height": 20, "base": [0, 0, 30], "axis": "Z", "operation": "join", "targets": ["Shaft"]}));
    run(&mut s, "cam.setup.create", json!({"machine": "haas_st10"}));
    run(&mut s, "cam.tool.create", json!({"tool": cnmg432()}));
    for op in ["cam.op.turn_face", "cam.op.turn_rough", "cam.op.turn_finish"] {
        run(&mut s, op, json!({"setup": "setup-1", "tool": 5}));
    }
    let sim = crate::cmd::manufacture_turn_simulation(&s, "setup-1", None).unwrap();
    assert!(sim.findings.is_empty() && sim.gouge.is_none() && sim.notes.is_empty(), "{:?} {:?} {:?}", sim.findings, sim.gouge, sim.notes);
    let tol = sim.stock.cell + 1e-3;
    let close = |a: f64, b: f64| (a - b).abs() <= tol;
    assert!(
        close(sim.stock.radius_at(-10.0), 12.5) && close(sim.stock.radius_at(-35.0), 20.0),
        "{} {}",
        sim.stock.radius_at(-10.0),
        sim.stock.radius_at(-35.0)
    );
    assert_eq!(sim.stock.radius_at(0.5), 0.0, "faced");
    let after: Vec<f64> = sim.left.iter().map(|(_, left, _)| left.map_or(f64::NAN, |(_, most)| most)).collect();
    // After Rough, what it leaves on the diameters (0.2, the most of what it leaves) and, in the shoulder's inside corner, that
    // and the fillet its nose leaves there ((√2 - 1) of the nose's radius); after Finish, only the nose's fillet.
    assert!(after[1] >= 0.2 - tol && after[1] <= 0.2 + 0.42 * 25.4 / 32.0 + tol, "after Rough: {after:?}");
    assert!(after[2] <= 0.42 * 25.4 / 32.0 + tol, "after Finish: {after:?}");
    assert_eq!(after.len(), 3);
    assert!(after[2] <= 25.4 / 32.0 + tol, "after Finish: {after:?}");
    let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": "haas_lathe"}));
    let notes: Vec<&str> = posted["notes"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(notes.iter().any(|n| n.contains("most stock left over the part")), "{notes:?}");
    assert!(posted["warnings"].as_array().unwrap().is_empty(), "{posted}");
    // A hand-made rapid through the bar, after the facing.
    run(
        &mut s,
        "cam.op.manual",
        json!({"setup": "setup-1", "tool": 5, "toolpath": {"start": [23.0, 0.0, 3.0], "moves": [
        {"kind": "tool_change", "tool": 5}, {"kind": "rapid", "to": [5.0, 0.0, -10.0]}]}}),
    );
    let sim = crate::cmd::manufacture_turn_simulation(&s, "setup-1", None).unwrap();
    assert!(sim.findings.iter().any(|(_, f)| f.kind == solidcraft_cam::TurnFindingKind::RapidIntoBar), "{:?}", sim.findings);
}

/// A 3 mm grooving and parting blade with 0.2 mm corners, reaching 25 deep (past a Ø 42 bar's centre), as T7.
fn blade3() -> Value {
    let mut t = cnmg432();
    (t["number"], t["name"], t["length_offset"], t["diameter_offset"]) = (json!(7), json!("Groove 3 mm"), json!(7), json!(7));
    t["turning"] = json!({"kind": "groove", "side": "outside", "hand": "right",
        "blade": {"width": 3.0, "depth": 25.0, "corner_radius": 0.2},
        "holder": {"cutting_edge_angle": 90.0, "shank_width": 20.0, "shank_height": 20.0, "length": 125.0, "overhang": 0.0}});
    t
}

/// Decision 0081: Groove and Part-off on a lathe. The stepped shaft with a groove 5 wide and 3 deep in its Ø 40 (Z -30 to
/// -35 in the WCS); T7 a 3 mm blade. Groove plunges at Z -35 and -33 to its floor at X 17; Part-off plunges at Z -53 to
/// past the centre by the blade's corner; both post and read back, and the simulation finds nothing wrong with them. (A
/// blade reaching only 20 could not part the Ø 42 bar: its holder would meet the bar, which the simulation says.)
#[test]
fn a_groove_and_a_part_off_on_a_lathe_follow_the_models_groove_and_back() {
    let mut s = Session::default();
    run(&mut s, "solid.cylinder", json!({"diameter": 40, "height": 30, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"}));
    run(&mut s, "solid.cylinder", json!({"diameter": 25, "height": 20, "base": [0, 0, 30], "axis": "Z", "operation": "join", "targets": ["Shaft"]}));
    run(&mut s, "solid.cylinder", json!({"diameter": 50, "height": 5, "base": [0, 0, 15], "axis": "Z", "body_name": "Ring"}));
    run(&mut s, "solid.cylinder", json!({"diameter": 34, "height": 5, "base": [0, 0, 15], "axis": "Z", "operation": "cut", "targets": ["Ring"]}));
    run(&mut s, "solid.combine", json!({"operation": "cut", "target": "Shaft", "tools": ["Ring"]}));
    run(&mut s, "cam.setup.create", json!({"machine": "haas_st10"}));
    run(&mut s, "cam.tool.create", json!({"tool": blade3()}));
    assert_eq!(crate::cmd::manufacture_tools(&s.doc, "turn_groove").iter().map(|t| t.number).collect::<Vec<_>>(), vec![7]);
    run(&mut s, "cam.op.turn_groove", json!({"setup": "setup-1", "tool": 7}));
    run(&mut s, "cam.op.turn_part_off", json!({"setup": "setup-1", "tool": 7}));
    let plunges = |id: &str, s: &mut Session| -> Vec<(f64, f64)> {
        let t = run(s, "cam.op.toolpath", json!({"id": id}));
        t["numbers"]["plunges"].as_array().unwrap().iter().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect()
    };
    let groove = plunges("op-1", &mut s);
    assert!(groove.len() == 2 && (groove[0].0 + 35.0).abs() < 1e-6 && (groove[1].0 + 33.0).abs() < 1e-6, "{groove:?}");
    assert!(groove.iter().all(|p| (p.1 - 17.0).abs() < 1e-6), "{groove:?}");
    let part = plunges("op-2", &mut s);
    assert!(part.len() == 1 && (part[0].0 + 53.0).abs() < 1e-6 && (part[0].1 + 0.201).abs() < 1e-6, "{part:?}");
    for post in ["haas_lathe", "fanuc_lathe"] {
        let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": post}));
        assert!(posted["text"].as_str().unwrap().contains("X34."), "{post}: the groove's floor, a diameter");
    }
    let sim = crate::cmd::manufacture_turn_simulation(&s, "setup-1", None).unwrap();
    assert!(sim.findings.is_empty() && sim.gouge.is_none(), "{:?} {:?}", sim.findings, sim.gouge);
}

/// Decision 0081: a finish goes over a groove it cannot follow, and what is left at the end of the setup is what is checked.
/// The grooved shaft, T5 a CNMG in a 95° holder and T7 the blade. Rough and Finish alone leave the groove: the program says
/// the stock left at the end is more than a finish leaves (2.5 mm, in the middle of the groove 5 wide, from its walls). With Groove and Part-off after them, it says no such thing, and
/// the Finish's note says it went over the groove.
#[test]
fn a_finish_goes_over_a_groove_and_what_is_left_at_the_end_is_checked() {
    let mut s = Session::default();
    run(&mut s, "solid.cylinder", json!({"diameter": 40, "height": 30, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"}));
    run(&mut s, "solid.cylinder", json!({"diameter": 25, "height": 20, "base": [0, 0, 30], "axis": "Z", "operation": "join", "targets": ["Shaft"]}));
    run(&mut s, "solid.cylinder", json!({"diameter": 50, "height": 5, "base": [0, 0, 15], "axis": "Z", "body_name": "Ring"}));
    run(&mut s, "solid.cylinder", json!({"diameter": 34, "height": 5, "base": [0, 0, 15], "axis": "Z", "operation": "cut", "targets": ["Ring"]}));
    run(&mut s, "solid.combine", json!({"operation": "cut", "target": "Shaft", "tools": ["Ring"]}));
    run(&mut s, "cam.setup.create", json!({"machine": "haas_st10"}));
    run(&mut s, "cam.tool.create", json!({"tool": cnmg432()}));
    run(&mut s, "cam.tool.create", json!({"tool": blade3()}));
    for op in ["cam.op.turn_rough", "cam.op.turn_finish"] {
        run(&mut s, op, json!({"setup": "setup-1", "tool": 5}));
    }
    let said = |s: &mut Session, key: &str| -> Vec<String> {
        let posted = run(s, "cam.post", json!({"setup": "setup-1", "post": "haas_lathe"}));
        posted[key].as_array().unwrap().iter().filter_map(Value::as_str).map(str::to_owned).collect()
    };
    let warnings = said(&mut s, "warnings");
    assert!(warnings.iter().any(|w| w.contains("at the end of the setup (after Finish 2)") && w.contains("2.500 mm")), "{warnings:?}");
    run(&mut s, "cam.op.turn_groove", json!({"setup": "setup-1", "tool": 7}));
    run(&mut s, "cam.op.turn_part_off", json!({"setup": "setup-1", "tool": 7}));
    let warnings = said(&mut s, "warnings");
    assert!(!warnings.iter().any(|w| w.contains("at the end of the setup") || w.contains("stops there")), "{warnings:?}");
    let finish = run(&mut s, "cam.op.toolpath", json!({"id": "op-2"}));
    assert!(finish["notes"].to_string().contains("goes over the fall"), "{finish}");
    let sim = crate::cmd::manufacture_turn_simulation(&s, "setup-1", None).unwrap();
    assert!(sim.findings.is_empty() && sim.gouge.is_none(), "{:?} {:?}", sim.findings, sim.gouge);
}

/// A 60° thread insert for 0.5 to 3 mm pitches, point radius 0.1, as T9.
fn thread60() -> Value {
    let mut t = cnmg432();
    (t["number"], t["name"], t["length_offset"], t["diameter_offset"]) = (json!(9), json!("Thread 60°"), json!(9), json!(9));
    t["turning"] = json!({"kind": "thread", "side": "outside", "hand": "right",
        "thread": {"angle": 60.0, "nose_radius": 0.1, "min_pitch": 0.5, "max_pitch": 3.0},
        "holder": {"cutting_edge_angle": 90.0, "shank_width": 20.0, "shank_height": 20.0, "length": 125.0, "overhang": 5.0}});
    t
}

/// Decision 0082: an M10 thread 15 long on the front Ø 10 of a stepped shaft (Ø 10 for 20 mm in front of a Ø 20 for 30),
/// roughed and finished first with T5; T9 a 60° thread insert. Thread on a lathe takes the model's only thread: 8 passes to
/// its minor diameter 8.160 (ISO 68-1's basic, 10 - 1.22687 × 1.5), from Z 0 to -15; both lathe posts write G32 F1.5 and read
/// it back; the simulation finds nothing, and finds a pass sent 0.1 mm below the minor diameter.
#[test]
fn a_thread_on_a_lathe_cuts_the_models_thread_in_passes_posted_as_g32() {
    let mut s = Session::default();
    run(&mut s, "solid.cylinder", json!({"diameter": 20, "height": 30, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"}));
    run(&mut s, "solid.cylinder", json!({"diameter": 10, "height": 20, "base": [0, 0, 30], "axis": "Z", "operation": "join", "targets": ["Shaft"]}));
    run(&mut s, "solid.thread", json!({"face": [5, 0, 45], "designation": "M10", "length": 15}));
    run(&mut s, "cam.setup.create", json!({"machine": "haas_st10"}));
    run(&mut s, "cam.tool.create", json!({"tool": cnmg432()}));
    run(&mut s, "cam.tool.create", json!({"tool": thread60()}));
    assert_eq!(crate::cmd::manufacture_tools(&s.doc, "turn_thread").iter().map(|t| t.number).collect::<Vec<_>>(), vec![9]);
    let threads = crate::cmd::manufacture_turn_threads(&s, "setup-1");
    assert!(threads.len() == 1 && threads[0].designation == "M10" && (threads[0].span.1 + 15.0).abs() < 1e-6, "{threads:?}");
    for op in ["cam.op.turn_rough", "cam.op.turn_finish"] {
        run(&mut s, op, json!({"setup": "setup-1", "tool": 5}));
    }
    run(&mut s, "cam.op.turn_thread", json!({"setup": "setup-1", "tool": 9}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-3"}));
    let n = &t["numbers"];
    assert!((n["minor"].as_f64().unwrap() - 8.160).abs() < 2e-3, "{n}");
    assert_eq!(n["depths"].as_array().unwrap().len(), 8, "{n}");
    assert!(n["z_start"].as_f64().unwrap().abs() < 1e-6 && (n["z_end"].as_f64().unwrap() + 15.0).abs() < 1e-6, "{n}");
    for post in ["haas_lathe", "fanuc_lathe"] {
        let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": post}));
        let text = posted["text"].as_str().unwrap();
        assert!(text.contains("G32") && text.contains("F1.5"), "{post}: {text}");
        assert!(text.lines().any(|l| l.contains("G97") && l.contains("S2116")), "{post}: a constant speed, the slide held to 125 in/min");
    }
    let sim = crate::cmd::manufacture_turn_simulation(&s, "setup-1", None).unwrap();
    assert!(sim.findings.is_empty() && sim.gouge.is_none(), "{:?} {:?}", sim.findings, sim.gouge);
    // Typed with a major 0.2 smaller over the model's thread, so 0.1 mm deeper on a side: below the model's root, found.
    run(&mut s, "cam.op.edit", json!({"id": "op-3", "turn_thread": {"major": 9.8, "pitch": 1.5, "z_start": 0.0, "z_end": -15.0}}));
    let deeper = crate::cmd::manufacture_turn_simulation(&s, "setup-1", None).unwrap();
    let below: Vec<f64> =
        deeper.findings.iter().filter(|(op, f)| op == "Thread 3" && f.kind == solidcraft_cam::TurnFindingKind::Gouge).map(|(_, f)| f.depth).collect();
    // The last pass 0.1 below, the one before it 0.04 (4.9 - 0.920 × √(7/8) is 4.039, under 4.080).
    let deepest = below.iter().copied().fold(0.0, f64::max);
    assert!((deepest - 0.1).abs() < 0.03 && below.len() >= 2, "{:?}", deeper.findings);
}

/// Decision 0083: the stepped shaft with a Ø 10 hole 20 deep on its axis from the front (its bottom flat); T3 the Ø 10 drill
/// with a 118° point. Drill on a lathe takes the model's hole: its tip to Z -20 at X 0 (the flat bottom's corner said), both
/// lathe posts write it and read it back, and the simulation finds nothing; a Ø 12 drill there is warned of and found cutting
/// 1 mm past the hole.
#[test]
fn a_drill_on_a_lathe_drills_the_models_hole_on_the_axis() {
    let mut s = Session::default();
    run(&mut s, "solid.cylinder", json!({"diameter": 40, "height": 30, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"}));
    run(&mut s, "solid.cylinder", json!({"diameter": 25, "height": 20, "base": [0, 0, 30], "axis": "Z", "operation": "join", "targets": ["Shaft"]}));
    run(&mut s, "solid.cylinder", json!({"diameter": 10, "height": 20, "base": [0, 0, 30], "axis": "Z", "operation": "cut", "targets": ["Shaft"]}));
    run(&mut s, "cam.setup.create", json!({"machine": "haas_st10"}));
    run(&mut s, "cam.tool.create", json!({"tool": drill10()}));
    assert_eq!(crate::cmd::manufacture_tools(&s.doc, "turn_drill").iter().map(|t| t.number).collect::<Vec<_>>(), vec![3]);
    run(&mut s, "cam.op.turn_drill", json!({"setup": "setup-1", "tool": 3}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!((t["numbers"]["tip_z"].as_f64().unwrap() + 20.0).abs() < 1e-6, "{t}");
    assert!(t["notes"].to_string().contains("bottom is flat"), "{t}");
    for post in ["haas_lathe", "fanuc_lathe"] {
        let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": post}));
        let text = posted["text"].as_str().unwrap();
        assert!(text.lines().any(|l| l.starts_with("G1") && l.contains("Z-20.")), "{post}: {text}");
        assert!(text.lines().any(|l| l.contains("G97")), "{post}: a constant speed at X 0");
    }
    let sim = crate::cmd::manufacture_turn_simulation(&s, "setup-1", None).unwrap();
    assert!(sim.findings.is_empty() && sim.gouge.is_none(), "{:?} {:?}", sim.findings, sim.gouge);
    let mut d12 = drill10();
    (d12["number"], d12["geometry"]["diameter"], d12["geometry"]["shank_diameter"]) = (json!(4), json!(12.0), json!(12.0));
    run(&mut s, "cam.tool.create", json!({"tool": d12}));
    run(&mut s, "cam.op.edit", json!({"id": "op-1", "tool": 4}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    assert!(t.to_string().contains("bigger than the hole"), "{t}");
    let sim = crate::cmd::manufacture_turn_simulation(&s, "setup-1", None).unwrap();
    assert!(sim.gouge.is_some_and(|(_, depth)| (depth - 1.0).abs() < 0.03), "{:?}", sim.gouge);
}

/// A boring bar: a CCMT with a 0.4 nose in a Ø 8 bar, its tip 5 above the bar's axis, cutting inside, as T6.
fn bar8() -> Value {
    let mut t = cnmg432();
    (t["number"], t["name"], t["length_offset"], t["diameter_offset"]) = (json!(6), json!("Boring bar Ø 8"), json!(6), json!(6));
    t["turning"] = json!({"kind": "insert", "side": "inside", "hand": "right",
        "insert": {"shape": "C", "inscribed": 6.35, "thickness": 2.38, "nose_radius": 0.4, "clearance": 7.0},
        "holder": {"cutting_edge_angle": 95.0, "shank_width": 8.0, "shank_height": 8.0, "length": 150.0, "overhang": 5.0}});
    t
}

/// Decision 0083: the stepped shaft with a Ø 16 hole 20 deep on its axis, drilled Ø 10 (T3) and bored (T6, a Ø 8 bar): the
/// bore starts in the drilled hole, passes at X 6, 7 and 7.8 (1 mm a side, 0.2 left) and a finish to Ø 16; both lathe posts
/// write it and read it back, and the simulation finds nothing and leaves the hole Ø 16.
#[test]
fn a_bore_on_a_lathe_opens_the_drilled_hole_to_the_models() {
    let mut s = Session::default();
    run(&mut s, "solid.cylinder", json!({"diameter": 40, "height": 30, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"}));
    run(&mut s, "solid.cylinder", json!({"diameter": 25, "height": 20, "base": [0, 0, 30], "axis": "Z", "operation": "join", "targets": ["Shaft"]}));
    run(&mut s, "solid.cylinder", json!({"diameter": 16, "height": 20, "base": [0, 0, 30], "axis": "Z", "operation": "cut", "targets": ["Shaft"]}));
    run(&mut s, "cam.setup.create", json!({"machine": "haas_st10"}));
    run(&mut s, "cam.tool.create", json!({"tool": drill10()}));
    run(&mut s, "cam.tool.create", json!({"tool": bar8()}));
    assert_eq!(crate::cmd::manufacture_tools(&s.doc, "turn_bore").iter().map(|t| t.number).collect::<Vec<_>>(), vec![6]);
    run(&mut s, "cam.op.turn_drill", json!({"setup": "setup-1", "tool": 3}));
    run(&mut s, "cam.op.turn_bore", json!({"setup": "setup-1", "tool": 6}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-2"}));
    let levels: Vec<f64> = t["numbers"]["passes"].as_array().unwrap().iter().map(|p| p[0].as_f64().unwrap()).collect();
    assert_eq!(t["numbers"]["start_diameter"], json!(10.0), "{t}");
    assert!(levels.len() == 3 && [6.0, 7.0, 7.8].iter().zip(&levels).all(|(w, g)| (w - g).abs() < 1e-9), "{levels:?}");
    for post in ["haas_lathe", "fanuc_lathe"] {
        let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": post}));
        assert!(posted["text"].as_str().unwrap().contains("X16."), "{post}: the bore's finish at Ø 16");
    }
    let sim = crate::cmd::manufacture_turn_simulation(&s, "setup-1", None).unwrap();
    assert!(sim.findings.is_empty() && sim.gouge.is_none(), "{:?} {:?}", sim.findings, sim.gouge);
    let k = ((-10.0 - sim.stock.z0) / sim.stock.cell) as usize;
    assert!((sim.stock.inner[k] - 8.0).abs() < 0.03, "the hole Ø 16: {}", sim.stock.inner[k]);
}

/// P2's turned demo part (SPEC §5 P2, decisions 0076 to 0083): a Ø 30 shaft 45 long with a Ø 20 front 18 long, an M20×1.5
/// thread 15 long on it from the front, a relief groove 3 wide down to Ø 17 behind the thread, on the ST-10 in a bar 1 mm over.
/// Faced, roughed and finished (T5, a CNMG in a 95° holder), grooved (T7, a 3 mm blade reaching 25), threaded (T9, a 60°
/// insert) and parted off (T7). Both lathe posts write it in diameter mode and read it back; the simulation finds nothing,
/// and what is left at the end is within what a finish leaves.
#[test]
fn the_turned_demo_part_is_faced_turned_grooved_threaded_and_parted_off() {
    let mut s = Session::default();
    run(&mut s, "solid.cylinder", json!({"diameter": 30, "height": 27, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"}));
    run(&mut s, "solid.cylinder", json!({"diameter": 20, "height": 18, "base": [0, 0, 27], "axis": "Z", "operation": "join", "targets": ["Shaft"]}));
    run(&mut s, "solid.cylinder", json!({"diameter": 25, "height": 3, "base": [0, 0, 27], "axis": "Z", "body_name": "Ring"}));
    run(&mut s, "solid.cylinder", json!({"diameter": 17, "height": 3, "base": [0, 0, 27], "axis": "Z", "operation": "cut", "targets": ["Ring"]}));
    run(&mut s, "solid.combine", json!({"operation": "cut", "target": "Shaft", "tools": ["Ring"]}));
    run(&mut s, "solid.thread", json!({"face": [10, 0, 40], "designation": "M20x1.5", "length": 15}));
    run(&mut s, "cam.setup.create", json!({"machine": "haas_st10"}));
    for tool in [cnmg432(), blade3(), thread60()] {
        run(&mut s, "cam.tool.create", json!({"tool": tool}));
    }
    for (op, tool) in [
        ("cam.op.turn_face", 5),
        ("cam.op.turn_rough", 5),
        ("cam.op.turn_finish", 5),
        ("cam.op.turn_groove", 7),
        ("cam.op.turn_thread", 9),
        ("cam.op.turn_part_off", 7),
    ] {
        run(&mut s, op, json!({"setup": "setup-1", "tool": tool}));
    }
    let thread = run(&mut s, "cam.op.toolpath", json!({"id": "op-5"}));
    assert!((thread["numbers"]["minor"].as_f64().unwrap() - (20.0 - 2.0 * 0.61343 * 1.5)).abs() < 1e-3, "{thread}");
    for post in ["haas_lathe", "fanuc_lathe"] {
        let posted = run(&mut s, "cam.post", json!({"setup": "setup-1", "post": post}));
        let text = posted["text"].as_str().unwrap();
        // Diameters: the Ø 20 and Ø 30 finished, the groove's floor, the thread's root; G32 passes.
        for word in ["X20.", "X30.", "X17.", "X18.16", "G32"] {
            assert!(text.contains(word), "{post}: {word}");
        }
        let warnings: Vec<&str> = posted["warnings"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert!(!warnings.iter().any(|w| w.contains("end of the setup") || w.contains("move ")), "{post}: {warnings:?}");
    }
    let sim = crate::cmd::manufacture_turn_simulation(&s, "setup-1", None).unwrap();
    assert!(sim.findings.is_empty() && sim.gouge.is_none(), "{:?} {:?}", sim.findings, sim.gouge);
}

/// Decision 0084: a block 100 x 80 x 10 with a Ø 40 boss 10 tall in its middle, in the vise setup (1 mm of stock on top and
/// all round): in the WCS the boss's top at Z -1, the block's at -11, its bottom at -21. 3D Rough with the 10 mm end mill:
/// levels 5 apart, and at each flat face with 0.5 left (Z -0.5 and -10.5); beside the boss every cut keeps 25.5 from its
/// axis (its radius, the cutter's and the 0.5 left); the simulation finds nothing cut into the part.
#[test]
fn a_3d_rough_clears_round_the_part_level_by_level() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Block"}));
    run(
        &mut s,
        "solid.cylinder",
        json!({"diameter": 40, "height": 10, "base": [50, 40, 10], "axis": "Z", "operation": "join", "targets": ["Block"]}),
    );
    run(&mut s, "cam.tool.create", json!({"tool": mill10()}));
    run(&mut s, "cam.setup.create", json!({}));
    assert!(crate::cmd::manufacture_tools(&s.doc, "rough3d").iter().any(|t| t.number == 2));
    run(&mut s, "cam.op.rough3d", json!({"setup": "setup-1", "tool": 2}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let levels: Vec<f64> = t["numbers"]["levels"].as_array().unwrap().iter().map(|z| z.as_f64().unwrap()).collect();
    for want in [-0.5, -10.5] {
        assert!(levels.iter().any(|z| (z - want).abs() < 1e-6), "a level at Z {want}: {levels:?}");
    }
    let toolpath: solidcraft_cam::Toolpath = serde_json::from_value(t["toolpath"].clone()).unwrap();
    let mut at = toolpath.start;
    let mut beside = 0;
    for m in &toolpath.moves {
        let to = m.end(at);
        if matches!(m, solidcraft_cam::Move::Linear { .. } | solidcraft_cam::Move::Arc { .. }) && to.z > -10.5 - 1e-6 && (to.z - at.z).abs() < 1e-9 {
            beside += 1;
            assert!(to.x.hypot(to.y) >= 25.5 - 2e-3, "into the boss's 0.5 at {to:?}");
        }
        at = to;
    }
    assert!(beside > 10, "cuts beside the boss: {beside}");
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.5}));
    assert_eq!(sim["gouge_count"].as_u64(), Some(0), "{sim}");
}

#[test]
fn a_waterline_goes_round_a_dome_at_the_tools_radius_level_by_level() {
    // Decision 0086 of the CAM work. A block 100 x 80 x 5 with a dome on it: a sphere of radius 35 about (50, 40, -15), cut
    // flat at the block's bottom, 15 tall over the block. The setup's stock is 1 over the part on top, so in the WCS the
    // dome's top is Z -1, the block's top Z -16 and its bottom Z -21, the dome's axis X 0 Y 0. 2 mm apart from the dome's
    // top: Z -3, -5, ..., -15, the block's top -16, then -17 to -21. Above the block, the tool's centre goes round at the
    // dome's radius there and its own, √(35² - (Z + 36)²) + 5, never nearer; below, round the block; nothing cut into the
    // part.
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 100, "width": 80, "height": 5, "corner": [0, 0, 0], "body_name": "Block"}));
    run(&mut s, "solid.sphere", json!({"radius": 35, "center": [50, 40, -15], "operation": "join", "targets": ["Block"]}));
    run(&mut s, "solid.box", json!({"length": 200, "width": 200, "height": 60, "corner": [-50, -60, -60], "operation": "cut", "targets": ["Block"]}));
    run(&mut s, "cam.tool.create", json!({"tool": mill10()}));
    run(&mut s, "cam.setup.create", json!({}));
    assert!(crate::cmd::manufacture_tools(&s.doc, "waterline").iter().any(|t| t.number == 2));
    run(&mut s, "cam.op.waterline", json!({"setup": "setup-1", "tool": 2, "waterline": {"stepdown": 2.0}}));
    let t = run(&mut s, "cam.op.toolpath", json!({"id": "op-1"}));
    let levels: Vec<f64> = t["numbers"]["levels"].as_array().unwrap().iter().map(|z| z.as_f64().unwrap()).collect();
    let want = [-3.0, -5.0, -7.0, -9.0, -11.0, -13.0, -15.0, -16.0, -17.0, -19.0, -21.0];
    assert_eq!(levels.len(), want.len(), "{levels:?}");
    assert!(levels.iter().zip(want).all(|(z, w)| (z - w).abs() < 1e-6), "{levels:?}");
    let toolpath: solidcraft_cam::Toolpath = serde_json::from_value(t["toolpath"].clone()).unwrap();
    let mut nearest = std::collections::BTreeMap::new();
    let mut at = toolpath.start;
    for m in &toolpath.moves {
        let to = m.end(at);
        let level = matches!(m, solidcraft_cam::Move::Linear { .. } | solidcraft_cam::Move::Arc { .. }) && (to.z - at.z).abs() < 1e-9;
        if level && to.z > -16.0 + 1e-6 {
            let wall = (35.0_f64.powi(2) - (to.z + 36.0).powi(2)).sqrt() + 5.0;
            let off = to.x.hypot(to.y) - wall;
            assert!(off >= -2e-3, "into the dome at {to:?}: {off}");
            let key = (to.z * 1000.0).round() as i64;
            let e = nearest.entry(key).or_insert(f64::INFINITY);
            *e = f64::min(*e, off);
        }
        at = to;
    }
    assert_eq!(nearest.len(), 7, "a round at each level above the block: {nearest:?}");
    // Within 5 µm: each level's section is read a micrometre under it, where the dome is up to 3 µm wider near its top.
    assert!(nearest.values().all(|off| off.abs() < 5e-3), "each round on the dome's radius and the tool's: {nearest:?}");
    let sim = run(&mut s, "cam.simulate", json!({"setup": "setup-1", "cell": 0.5}));
    assert_eq!(sim["gouge_count"].as_u64(), Some(0), "{sim}");
}
