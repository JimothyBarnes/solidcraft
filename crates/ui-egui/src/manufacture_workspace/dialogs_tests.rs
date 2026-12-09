//! Manufacture's forms, used the way a person uses them: the ribbon's buttons, the fields, the
//! form's own buttons and the save prompt.
use serde_json::{Value, json};

use super::*;
use crate::manufacture_workspace::scene;
use crate::scenario::Harness;

/// The app in Manufacture, with nothing in the design.
fn harness() -> Harness {
    let mut h = Harness::new();
    h.app.preferences.manufacture_units = "design".into();
    h.app.home.open = false;
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.frames(2);
    h
}

/// What the engine says as a form in mm shows it.
fn shown(said: &str) -> String {
    solidcraft_engine::cmd::manufacture_sentence(&solidcraft_engine::cmd::manufacture_tidied(&plain_names(said)))
}

/// A 60 x 40 x 20 block to machine.
fn block(h: &mut Harness) {
    h.app.run("solid.box", json!({"length": 60, "width": 40, "height": 20, "corner": [0, 0, 0]})).unwrap();
}

/// A click on a ribbon button.
fn ribbon(h: &mut Harness, id: &str) {
    h.step(&json!({"click": {"handle": format!("toolbar:{id}")}})).unwrap_or_else(|e| panic!("the ribbon's {id}: {e}"));
    h.frames(3);
}

/// A click on a command in a panel's menu, where the commands the panel has no button for are.
fn panel_menu(h: &mut Harness, panel: &str, id: &str) {
    h.step(&json!({"click": {"handle": format!("panel:MANUFACTURE:{panel}")}})).unwrap_or_else(|e| panic!("the {panel} panel's menu: {e}"));
    h.frames(3);
    h.step(&json!({"click": {"handle": format!("dropdown:{id}")}})).unwrap_or_else(|e| panic!("{id} in the {panel} panel's menu: {e}"));
    h.frames(3);
}

/// A click on a button of the open form.
fn press(h: &mut Harness, label: &str) {
    h.step(&json!({"widget": label})).unwrap_or_else(|e| panic!("{e}"));
    h.frames(3);
}

/// A click on a tab of an operation's form.
fn form_tab(h: &mut Harness, tab: &str) {
    h.step(&json!({"click": {"handle": format!("dialog:form_tab:{tab}")}})).unwrap_or_else(|e| panic!("the {tab} tab: {e}"));
    h.frames(3);
}

/// Whether `text` is with any tab of the open form, which is left on Geometry. (A row that is
/// not there has to be looked for with each of them: with one open the others' rows are not shown.)
fn on_any_tab(h: &mut Harness, text: &str) -> bool {
    let mut found = false;
    for tab in ["tool", "heights", "passes", "linking", "geometry"] {
        // A tab with nothing in it is left out.
        if h.step(&json!({"click": {"handle": format!("dialog:form_tab:{tab}")}})).is_ok() {
            h.frames(3);
            found |= h.widget(text).is_some();
        }
    }
    found
}

fn data(h: &mut Harness) -> Value {
    h.app.run("cam.data", json!({})).unwrap()["data"].clone()
}

fn open(h: &Harness) -> &'static str {
    match &h.app.manufacture_workspace.dialog {
        None => "none",
        Some(Dialog::Tool(_)) => "tool",
        Some(Dialog::Library(_)) => "library",
        Some(Dialog::Import(_)) => "import",
        Some(Dialog::Setup(_)) => "setup",
        Some(Dialog::TurningTool(_)) => "turning_tool",
        Some(Dialog::TurnFace(_)) => "turn_face",
        Some(Dialog::TurnProfile(_)) => "turn_profile",
        Some(Dialog::TurnGroove(_)) => "turn_groove",
        Some(Dialog::TurnThread(_)) => "turn_thread",
        Some(Dialog::TurnDrill(_)) => "turn_drill",
        Some(Dialog::TurnBore(_)) => "turn_bore",
        Some(Dialog::Rough3d(_)) => "rough3d",
        Some(Dialog::Waterline(_)) => "waterline",
        Some(Dialog::TurnSim(_)) => "turn_sim",
        Some(Dialog::Face(_)) => "face",
        Some(Dialog::Contour(_)) => "contour",
        Some(Dialog::Pocket(_)) => "pocket",
        Some(Dialog::Chamfer(_)) => "chamfer",
        Some(Dialog::Drill(_)) => "drill",
        Some(Dialog::Bore(_)) => "bore",
        Some(Dialog::Slot(_)) => "slot",
        Some(Dialog::Engrave(_)) => "engrave",
        Some(Dialog::Thread(_)) => "thread",
        Some(Dialog::Simulate(_)) => "simulate",
        Some(Dialog::Post(_)) => "post",
        Some(Dialog::Posted(_)) => "posted",
    }
}

fn tool_form(h: &mut Harness) -> &mut ToolForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Tool(form)) => form,
        _ => panic!("Add Tool is not open"),
    }
}

fn turning_tool_form(h: &mut Harness) -> &mut TurningToolForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::TurningTool(form)) => form,
        _ => panic!("Add Tool for a lathe is not open"),
    }
}

fn turn_face_form(h: &mut Harness) -> &mut TurnFaceForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::TurnFace(form)) => form,
        _ => panic!("Face on a lathe is not open"),
    }
}

fn turn_profile_form(h: &mut Harness) -> &mut TurnProfileForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::TurnProfile(form)) => form,
        _ => panic!("Rough or Finish on a lathe is not open"),
    }
}

fn turn_groove_form(h: &mut Harness) -> &mut TurnGrooveForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::TurnGroove(form)) => form,
        _ => panic!("Groove or Part-off on a lathe is not open"),
    }
}

fn turn_thread_form(h: &mut Harness) -> &mut TurnThreadForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::TurnThread(form)) => form,
        _ => panic!("Thread on a lathe is not open"),
    }
}

fn turn_drill_form(h: &mut Harness) -> &mut TurnDrillForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::TurnDrill(form)) => form,
        _ => panic!("Drill on a lathe is not open"),
    }
}

fn turn_bore_form(h: &mut Harness) -> &mut TurnBoreForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::TurnBore(form)) => form,
        _ => panic!("Bore on a lathe is not open"),
    }
}

fn waterline_form(h: &mut Harness) -> &mut WaterlineForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Waterline(form)) => form,
        _ => panic!("Waterline is not open"),
    }
}

fn rough3d_form(h: &mut Harness) -> &mut Rough3dForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Rough3d(form)) => form,
        _ => panic!("3D Rough is not open"),
    }
}

fn setup_form(h: &mut Harness) -> &mut SetupForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Setup(form)) => form,
        _ => panic!("New Setup is not open"),
    }
}

fn face_form(h: &mut Harness) -> &mut FaceForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Face(form)) => form,
        _ => panic!("Face is not open"),
    }
}

fn contour_form(h: &mut Harness) -> &mut ContourForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Contour(form)) => form,
        _ => panic!("Contour is not open"),
    }
}

/// The lowest level the open contour's preview cuts at, Z in the setup's WCS: where it cuts down to (decision 0073: no box
/// of its own says it).
fn contour_lowest(h: &mut Harness) -> Option<f64> {
    contour_form(h).worked.get().and_then(|(_, preview)| preview.numbers["levels"].as_array()?.last()?.as_f64())
}

fn pocket_form(h: &mut Harness) -> &mut PocketForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Pocket(form)) => form,
        _ => panic!("Pocket is not open"),
    }
}

fn simulate_form(h: &mut Harness) -> &mut SimForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Simulate(form)) => form,
        _ => panic!("Simulate is not open"),
    }
}

fn drill_form(h: &mut Harness) -> &mut DrillForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Drill(form)) => form,
        _ => panic!("Drill is not open"),
    }
}

fn import_form(h: &mut Harness) -> &mut ImportForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Import(form)) => form,
        _ => panic!("Import Tools is not open"),
    }
}

fn post_form(h: &mut Harness) -> &mut PostForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Post(form)) => form,
        _ => panic!("Post Process is not open"),
    }
}

/// The 20 mm, four-flute end mill of the engine's facing tests, made with Add Tool: 200 m/min and
/// 0.05 mm a tooth, or with no numbers of its own (a tool made by a command can have none).
fn add_mill(h: &mut Harness, numbers: bool) {
    ribbon(h, "cam.tool.create");
    let form = tool_form(h);
    form.diameter = 20.0;
    form.flutes = 4;
    form.flute_length = 30.0;
    form.overall_length = 100.0;
    press(h, "Create");
    assert_eq!(open(h), "none", "{:?}", h.app.status);
    if !numbers {
        let last = data(h)["tools"].as_array().and_then(|tools| tools.last()).and_then(|t| t["number"].as_u64()).unwrap();
        without_numbers(h, last);
    }
}

/// Takes the numbers from the design's tool `number`, but for a speed of its own.
fn without_numbers(h: &mut Harness, number: u64) {
    let tools = data(h)["tools"].clone();
    let mut tool = tools.as_array().and_then(|tools| tools.iter().find(|t| t["number"] == json!(number))).cloned().unwrap();
    tool["cutting_data"] = json!([]);
    h.app.run("cam.tool.edit", json!({"number": number, "tool": tool})).unwrap();
    h.frames(2);
}

#[test]
fn a_part_goes_from_a_tool_to_a_saved_program_through_the_forms() {
    let mut h = harness();
    block(&mut h);
    // Add Tool starts from a 10 mm end mill at the first free number.
    ribbon(&mut h, "cam.tool.create");
    let form = tool_form(&mut h);
    assert_eq!((form.number, form.diameter, form.flutes), (1, 10.0, 3));
    press(&mut h, "Cancel");
    assert_eq!((open(&h), data(&mut h)["tools"].clone()), ("none", json!([])));
    add_mill(&mut h, true);
    let tool = data(&mut h)["tools"][0].clone();
    assert_eq!(
        (tool["number"].as_u64(), tool["name"].as_str(), tool["kind"].as_str()),
        (Some(1), Some("20 mm Flat end mill"), Some("flat_end_mill"))
    );
    assert_eq!(
        (tool["geometry"]["diameter"].as_f64(), tool["flutes"].as_u64(), tool["holder"]["stick_out"].as_f64()),
        (Some(20.0), Some(4), Some(40.0))
    );
    assert_eq!(
        tool["cutting_data"],
        json!([{"material": "any", "surface_speed": 200.0, "chip_load": 0.05, "plunge_factor": 0.5, "ramp_factor": 0.5}])
    );

    // New Setup draws the stock round the block
    // before the setup exists: six sides, twelve edges and the origin's three arms.
    ribbon(&mut h, "cam.setup.create");
    assert_eq!(scene::counts(&h.app), (12, 15, 0));
    form_tab(&mut h, "stock");
    assert!(h.widget("62.00 × 42.00 × 21.00 mm").is_some(), "1 mm over the 60 x 40 x 20 block on the sides and on top");
    assert!(h.widget(tr("manufacture.preview_note")).is_some(), "what is drawn is marked as a preview");
    // 5 mm on the sides instead: the size follows, and still nothing is in the design.
    setup_form(&mut h).side = 5.0;
    h.frames(3);
    assert!(h.widget("70.00 × 50.00 × 21.00 mm").is_some());
    assert_eq!(data(&mut h)["setups"], json!([]));
    setup_form(&mut h).side = 1.0;
    press(&mut h, "Create");
    assert_eq!((open(&h), h.app.manufacture_workspace.active_setup.as_deref()), ("none", Some("setup-1")));
    let setup = data(&mut h)["setups"][0].clone();
    assert_eq!((setup["name"].as_str(), setup["material"].as_str(), setup["work_offset"].as_u64()), (Some("Setup 1"), None, Some(1)));
    assert_eq!(scene::counts(&h.app), (12, 15, 0));

    // Face shows the speed and feed the tool's data gives (200 m/min on 20 mm is 3183.1 rev/min,
    // shown to the whole turn; 0.05 mm on four teeth is a fifth of the speed in mm/min) and draws
    // the toolpath before the operation exists: three rapids, a plunge, four passes and three
    // steps, 0.195 pi minutes.
    ribbon(&mut h, "cam.op.face");
    let rpm = 200_000.0 / (20.0 * std::f64::consts::PI);
    let form = face_form(&mut h);
    assert!(form.rpm == 3183.0 && (form.feed - 0.2 * rpm).abs() < 1e-9, "{} rev/min, {} mm/min", form.rpm, form.feed);
    assert_eq!(form.stepover, 14.0);
    assert_eq!(scene::counts(&h.app), (12, 15, 11));
    assert!(h.widget("0:37").is_some(), "36.8 s of cutting");
    assert!(h.widget(tr("manufacture.preview_note")).is_some(), "what is drawn is marked as a preview");
    assert_eq!(data(&mut h)["setups"][0]["operations"], json!([]));
    press(&mut h, "Create");
    assert_eq!(open(&h), "none");
    let made = h.app.run("cam.op.toolpath", json!({"id": "op-1"})).unwrap();
    assert!((made["numbers"]["rpm"].as_f64().unwrap() - rpm).abs() < 1e-9 && made["numbers"]["stepover"] == json!(14.0), "{}", made["numbers"]);
    assert_eq!(scene::counts(&h.app), (12, 15, 11), "the operation's own toolpath, where the preview was");
    // Nothing was typed, so only the pattern is kept and the facing goes on following its tool.
    assert_eq!(
        data(&mut h)["setups"][0]["operations"][0]["operation"],
        json!({"kind": "face", "face": {"top": null, "bottom": null, "stepdown": null, "stepover": null, "clear": null, "pattern": "zig_zag", "rpm": null, "feed": null}})
    );

    // Post Process saves the Haas program where the save prompt says and shows what was written.
    ribbon(&mut h, "cam.post");
    let design = h.app.session.doc.name.clone();
    let form = post_form(&mut h);
    assert_eq!((form.params()["post"].as_str(), form.params()["units"].as_str()), (Some("haas_mill"), Some("mm")));
    form.program_number = 1001;
    let name = form.file_name(&design);
    assert!(h.widget(tr("manufacture.post_warning")).is_some(), "the form says the output is unverified");
    // The program is in the form before it is saved: its tool and its facing by name.
    h.frames(2);
    let shown = post_form(&mut h).worked.get().map(|(_, program)| program.text.clone()).unwrap_or_default();
    assert!(h.widget("T1 M6 (20 MM FLAT END MILL)").is_some() && h.widget("(FACE 1)").is_some(), "{shown}");
    press(&mut h, "Save Program…");
    h.frames(5);
    assert_eq!(open(&h), "posted", "{:?}", h.app.status);
    let file = h.dir.join(&name);
    let Some(Dialog::Posted(posted)) = &h.app.manufacture_workspace.dialog else { panic!("no report") };
    assert_eq!(posted.path, file.to_string_lossy());
    let (lines, moves) = (posted.lines, posted.moves);
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text, shown, "what was saved is what the form showed");
    // The file is the program the command gives for the same parameters, read back by the command.
    let again = h.app.run("cam.post", json!({"setup": "setup-1", "post": "haas_mill", "units": "mm", "program_number": 1001})).unwrap();
    assert_eq!(Some(text.as_str()), again["text"].as_str());
    assert_eq!((Some(lines), Some(moves)), (again["lines"].as_u64(), again["moves"].as_u64()));
    assert!(
        text.starts_with("%\nO01001 (SETUP 1)\n")
            && text.contains("\n(FACE 1)\nT1 M6 (20 MM FLAT END MILL)\nS3183 M3\n")
            && text.contains("\nG1 Z-1. F318.3\nX43. F636.6\n"),
        "{text}"
    );
    assert!(h.widget(&format!("{lines} lines written to {}", file.to_string_lossy())).is_some());
    assert!(h.widget(tr("manufacture.post_warning")).is_some(), "and so does the report");
    press(&mut h, "Close");
    assert_eq!(open(&h), "none");
}

#[test]
fn a_form_says_what_is_missing_and_why_nothing_would_be_made() {
    let mut h = harness();
    // Nothing to face with, nothing to post, nothing to hold: each form says so and makes nothing.
    ribbon(&mut h, "cam.op.face");
    assert!(h.widget(tr("manufacture.no_setup")).is_some());
    press(&mut h, "Create");
    assert_eq!(open(&h), "face", "Create does nothing until there is something to make");
    ribbon(&mut h, "cam.post");
    assert!(h.widget(tr("manufacture.no_setup")).is_some());
    ribbon(&mut h, "cam.setup.create");
    assert!(h.widget("Setup 'setup-1' has no bodies to machine: show one, or list them in its model_bodies.").is_some());
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"].clone()), ("setup", json!([])));
    // With a block the same form places its stock.
    block(&mut h);
    h.frames(3);
    form_tab(&mut h, "stock");
    assert!(h.widget("62.00 × 42.00 × 21.00 mm").is_some());
    // Stock that ends inside the part is refused before the setup is made, in the command's words.
    setup_form(&mut h).top = -3.0;
    h.frames(3);
    let why = setup_form(&mut h).placed.trouble().unwrap_or_default().to_string();
    assert!(why.contains("stock"), "{why:?}");
    assert!(h.widget(&shown(&why)).is_some());
    assert!(setup_form(&mut h).params()["stock"]["offsets"]["z_max"] == json!(-3.0));
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"].clone()), ("setup", json!([])));
    setup_form(&mut h).top = 1.0;
    press(&mut h, "Create");
    assert_eq!(open(&h), "none");

    // A setup but no tool that faces: Face says which tools would.
    ribbon(&mut h, "cam.op.face");
    assert!(h.widget(tr("manufacture.no_tool_for_face")).is_some());
    press(&mut h, "Cancel");
    // A tool with no cutting data: Face has no speed or feed to show, and says the two ways out.
    add_mill(&mut h, false);
    ribbon(&mut h, "cam.op.face");
    let form = face_form(&mut h);
    assert_eq!((form.rpm, form.feed), (0.0, 0.0));
    let why = form.worked.trouble().unwrap_or_default().to_string();
    assert!(why.contains("give the tool its speed") && why.contains("rpm and feed") && !why.starts_with("operation"), "{why:?}");
    assert!(h.widget(&shown(&why)).is_some());
    assert_eq!(scene::counts(&h.app), (12, 15, 0), "no toolpath to draw yet");
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"].clone()), ("face", json!([])));
    // A speed alone still needs the tool's chip; with a feed too the facing is worked out and made.
    let form = face_form(&mut h);
    (form.rpm, form.typed_rpm) = (5000.0, true);
    h.frames(3);
    assert!(face_form(&mut h).worked.trouble().is_some());
    let form = face_form(&mut h);
    (form.feed, form.typed_feed) = (1200.0, true);
    h.frames(3);
    assert!(face_form(&mut h).worked.trouble().is_none());
    assert_eq!(scene::counts(&h.app), (12, 15, 11));
    press(&mut h, "Create");
    assert_eq!(open(&h), "none");
    let made = h.app.run("cam.op.toolpath", json!({"id": "op-1"})).unwrap();
    assert_eq!((made["numbers"]["rpm"].as_f64(), made["numbers"]["feed"].as_f64()), (Some(5000.0), Some(1200.0)));

    // A tool number that is taken is warned of as it is typed, and no longer when it is another one.
    ribbon(&mut h, "cam.tool.create");
    assert_eq!(tool_form(&mut h).number, 2, "the first free number");
    let taken = |h: &Harness| solidcraft_engine::cmd::manufacture_number_note(&h.app.session.doc, 1, None).unwrap();
    tool_form(&mut h).number = 1;
    h.frames(3);
    let note = taken(&h);
    assert!(note.starts_with("The number 1 is also the number of '") && note.contains("calls H1 for all of them"), "{note}");
    assert!(h.widget(&shown(&note)).is_some());
    tool_form(&mut h).number = 7;
    h.frames(3);
    assert!(h.widget(&shown(&note)).is_none());
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["tools"].as_array().map(Vec::len)), ("none", Some(2)));
}

#[test]
fn what_is_not_typed_in_face_follows_the_tool() {
    let mut h = harness();
    block(&mut h);
    add_mill(&mut h, true);
    // A second tool: the form's own 10 mm, three-flute end mill, with the same numbers.
    ribbon(&mut h, "cam.tool.create");
    press(&mut h, "Create");
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.face");
    let rpm20 = 200_000.0 / (20.0 * std::f64::consts::PI);
    let form = face_form(&mut h);
    assert_eq!(form.params(), json!({"setup": "setup-1", "tool": 1, "face": {"pattern": "zig_zag"}}));
    assert!((form.stepover, form.typed_stepover) == (14.0, false) && form.rpm == 3183.0);
    // The 10 mm tool: 70% of it is 7, and the same surface speed on half the diameter is twice the
    // spindle speed; three teeth at 0.05 mm are 0.15 mm a turn.
    form.tool = 1;
    h.frames(3);
    let form = face_form(&mut h);
    assert_eq!((form.stepover, form.params()["tool"].as_u64()), (7.0, Some(2)));
    assert!(form.rpm == 6366.0 && (form.feed - 0.3 * rpm20).abs() < 1e-9, "{} rev/min, {} mm/min", form.rpm, form.feed);
    // What is typed is kept as typed, whichever tool is picked after.
    (form.stepover, form.typed_stepover) = (5.0, true);
    (form.multiple_depths, form.stepdown) = (true, 0.5);
    form.pattern = 1;
    (form.rpm, form.typed_rpm) = (9000.0, true);
    form.tool = 0;
    h.frames(3);
    let form = face_form(&mut h);
    assert_eq!(
        form.params(),
        json!({"setup": "setup-1", "tool": 1, "face": {"pattern": "one_way", "stepover": 5.0, "stepdown": 0.5, "rpm": 9000.0}})
    );
    // A speed typed alone keeps the tool's chip. 0.05 mm on four teeth at 9000 rev/min would be
    // 1800 mm/min; with only a quarter of the diameter engaged the chip thins to
    // 2 sqrt(1/4 - 1/16) = sqrt(3)/2 of the feed per tooth, so the feed is raised by 2/sqrt(3).
    assert_eq!((form.stepover, form.rpm), (5.0, 9000.0));
    assert!((form.feed - 3600.0 / 3f64.sqrt()).abs() < 1e-9, "{}", form.feed);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none");
    let made = h.app.run("cam.op.toolpath", json!({"id": "op-1"})).unwrap();
    // 1 mm of stock in levels of at most 0.5.
    assert_eq!(made["numbers"]["levels"], json!([-0.5, -1.0]));
    assert_eq!((made["numbers"]["rpm"].as_f64(), made["numbers"]["stepover"].as_f64()), (Some(9000.0), Some(5.0)));
    // A second setup picked in the form becomes the one the viewport draws.
    h.app.run("cam.setup.create", json!({"name": "Op 2", "material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.face");
    assert_eq!(face_form(&mut h).setup, 0, "the active setup");
    face_form(&mut h).setup = 1;
    h.frames(3);
    assert_eq!(h.app.manufacture_workspace.active_setup.as_deref(), Some("setup-2"));
    assert_eq!(face_form(&mut h).params()["setup"], "setup-2");
}

#[test]
fn add_tool_writes_the_tool_each_kind_needs() {
    let mut h = harness();
    let form = ToolForm::new(&h.app);
    // An end mill has no corner radius and no tip angle, and is kept with the numbers shown.
    let flat = form.params("mm")["tool"].clone();
    assert_eq!((flat["name"].as_str(), flat["kind"].as_str()), (Some("10 mm Flat end mill"), Some("flat_end_mill")));
    assert_eq!((flat["geometry"]["corner_radius"].as_f64(), flat["geometry"]["tip_angle"].as_f64()), (Some(0.0), Some(0.0)));
    assert_eq!(
        (flat["cutting_data"].clone(), flat["length_offset"].as_u64(), flat["diameter_offset"].as_u64()),
        (json!([{"material": "any", "surface_speed": 200.0, "chip_load": 0.05, "plunge_factor": 0.5, "ramp_factor": 0.5}]), Some(1), Some(1))
    );
    // 22 mm of flute and 10 more out of the holder.
    assert_eq!(flat["holder"], json!({"stick_out": 32.0, "segments": []}));
    let of = |kind: &str, change: &dyn Fn(&mut ToolForm)| {
        let mut form = ToolForm::new(&h.app);
        form.kind = KINDS.iter().position(|k| k.0 == kind).unwrap();
        change(&mut form);
        form.params("mm")["tool"].clone()
    };
    // A ball end mill's corner radius is half its diameter, whatever the field holds; a bull-nose
    // end mill's is the one typed; a drill's tip angle is written in radians.
    assert_eq!(of("ball_end_mill", &|f| f.diameter = 6.0)["geometry"]["corner_radius"], json!(3.0));
    assert_eq!(of("bull_nose_end_mill", &|f| f.corner_radius = 0.5)["geometry"]["corner_radius"], json!(0.5));
    let drill = of("drill", &|f| f.tip_angle = 90.0);
    assert!((drill["geometry"]["tip_angle"].as_f64().unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    assert_eq!((drill["name"].as_str(), drill["geometry"]["corner_radius"].as_f64()), (Some("10 mm Drill"), Some(0.0)));
    assert_eq!(of("reamer", &|_| {})["geometry"]["tip_angle"], json!(0.0));
    // A tap has its thread's pitch, and no other kind has one.
    let tap = of("tap", &|f| (f.diameter, f.pitch) = (6.0, 1.25));
    assert_eq!(
        (tap["name"].as_str(), tap["geometry"]["thread_pitch"].as_f64(), tap["geometry"]["tip_angle"].as_f64()),
        (Some("6 mm Tap"), Some(1.25), Some(0.0))
    );
    assert_eq!(drill["geometry"]["thread_pitch"], json!(0.0));
    // A chamfer mill has its angle and the flat at its tip.
    let chamfer = of("chamfer_mill", &|f| (f.tip_angle, f.tip_flat) = (f.usual_tip_angle(), 1.0));
    assert!((chamfer["geometry"]["tip_angle"].as_f64().unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    assert_eq!((chamfer["name"].as_str(), chamfer["geometry"]["tip_diameter"].as_f64()), (Some("10 mm Chamfer mill"), Some(1.0)));
    assert_eq!(drill["geometry"]["tip_diameter"], json!(0.0));
    // A name typed is kept, and so are the numbers.
    let named = of("flat_end_mill", &|f| {
        f.name = "  Rougher ".into();
        f.surface_speed = 120.0;
        f.chip_load = 0.04;
    });
    assert_eq!(named["name"], "Rougher");
    assert_eq!(
        named["cutting_data"],
        json!([{"material": "any", "surface_speed": 120.0, "chip_load": 0.04, "plunge_factor": 0.5, "ramp_factor": 0.5}])
    );
    // Every kind offered is a tool the command takes as the form first shows it, at the next free number.
    for (i, (kind, _)) in KINDS.iter().enumerate() {
        let mut form = ToolForm::new(&h.app);
        assert_eq!(form.number as usize, i + 1);
        form.kind = i;
        assert!(form.accept(&mut h.app).is_none(), "{kind}: {:?}", h.app.status);
    }
    assert_eq!(data(&mut h)["tools"].as_array().map(Vec::len), Some(KINDS.len()));
    // Picking a kind sets the flutes such a tool usually has, until the number is typed.
    ribbon(&mut h, "cam.tool.create");
    let form = tool_form(&mut h);
    form.kind = 4;
    assert_eq!((form.usual_flutes(), form.pointed()), (2, true));
}

#[test]
fn an_inch_design_is_shown_and_started_in_inches() {
    let mut h = harness();
    assert!(imperial("in") && imperial("ft") && !imperial("mm") && !imperial("cm") && !imperial("m") && !imperial("furlong"));
    assert_eq!((plain_length(10.0, "mm"), plain_length(9.525, "in"), plain_length(12.7, "in")), ("10 mm".into(), "0.375 in".into(), "0.5 in".into()));
    assert_eq!((plain_length(2.5, "cm"), plain_length(0.0, "mm")), ("0.25 cm".to_string(), "0 mm".to_string()));
    // The 60 x 40 x 20 mm block is made first: a design's own commands read plain numbers in its
    // units, and it is in inches from here on.
    block(&mut h);
    h.app.run("document.units", json!({"units": "in"})).unwrap();
    // Half an inch, 650 ft/min and two thou a tooth; 0.04 in of stock; the program in inches.
    let tool = ToolForm::new(&h.app);
    assert_eq!((tool.diameter, tool.flute_length, tool.overall_length), (12.7, 31.75, 76.2));
    assert!((tool.surface_speed / 0.3048 - 650.0).abs() < 1e-9 && (tool.chip_load / 25.4 - 0.002).abs() < 1e-12);
    assert_eq!(tool.params("in")["tool"]["name"], "0.5 in Flat end mill");
    let setup = SetupForm::new(&h.app);
    assert_eq!((setup.side, setup.top, setup.bottom), (1.016, 1.016, 0.0));
    assert_eq!(PostForm::new(&h.app).params()["units"], "inch");
    // The stock's size reads in inches: the block with 0.04 in over on the sides and on top.
    ribbon(&mut h, "cam.setup.create");
    assert_eq!(setup_form(&mut h).stock_size("in", 3).as_deref(), Some("2.442 × 1.655 × 0.827 in"));
}

#[test]
fn a_tool_has_one_set_of_numbers_that_every_operation_starts_from() {
    use std::f64::consts::PI;
    let mut h = harness();
    ribbon(&mut h, "cam.tool.create");
    // The speed and the surface speed are one number at the tool's diameter, and the one typed
    // last is held: 200 m/min on 10 mm, then on 20; then 5000 rev/min on 10, then on 20.
    let both = |h: &mut Harness| (tool_form(h).speed(), (tool_form(h).surface() * 1e6).round() / 1e6);
    assert_eq!(both(&mut h), (6366.0, 200.0));
    tool_form(&mut h).diameter = 20.0;
    assert_eq!(both(&mut h), (3183.0, 200.0));
    tool_form(&mut h).set_speed(5000.0);
    assert_eq!(both(&mut h), (5000.0, (100.0 * PI * 1e6).round() / 1e6));
    tool_form(&mut h).diameter = 10.0;
    assert_eq!(both(&mut h), (5000.0, (50.0 * PI * 1e6).round() / 1e6));
    tool_form(&mut h).set_speed(0.0);
    assert_eq!(both(&mut h), (6366.0, 200.0));
    // The tool stands beside its fields, also while a size makes no tool; there is no material.
    for diameter in [0.0, 10.0] {
        tool_form(&mut h).diameter = diameter;
        h.frames(3);
        assert!(h.step(&json!({"move": {"handle": "manufacture:tool:picture"}})).is_ok(), "{diameter}");
    }
    assert!(h.widget(tr("manufacture.tool_rpm")).is_some() && h.widget(tr_label("Material")).is_none());
    tool_form(&mut h).set_speed(5000.0);
    press(&mut h, "Create");
    let made = data(&mut h)["tools"][0].clone();
    assert_eq!((open(&h), made["overrides"].clone()), ("none", json!({"rpm": 5000.0, "feed": null})));
    assert!((made["cutting_data"][0]["surface_speed"].as_f64().unwrap() - 50.0 * PI).abs() < 1e-9, "{made}");

    // Operations start from its numbers, in a setup of any material or none: 0.05 mm on three
    // teeth at its 5000 rev/min.
    block(&mut h);
    h.app.run("cam.setup.create", json!({})).unwrap();
    for material in ["", "steel"] {
        h.app.run("cam.setup.edit", json!({"id": "setup-1", "material": material})).unwrap();
        ribbon(&mut h, "cam.op.face");
        let form = face_form(&mut h);
        assert!(form.worked.get().is_some() && form.rpm == 5000.0 && (form.feed - 750.0).abs() < 1e-9, "{material:?}: {} {}", form.rpm, form.feed);
        press(&mut h, "Cancel");
    }
    // A tool with a speed of its own and no more (one made by a command): each form shows it at
    // once, with no feed yet to work it out with. T2 has neither, and does not show T1's.
    without_numbers(&mut h, 1);
    add_mill(&mut h, false);
    ribbon(&mut h, "cam.op.contour");
    let form = contour_form(&mut h);
    assert!(form.worked.get().is_none() && (form.rpm, form.typed_rpm) == (5000.0, false), "{}", form.rpm);
    press(&mut h, "Cancel");
    ribbon(&mut h, "cam.op.face");
    for (tool, rpm) in [(0, 5000.0), (1, 0.0), (0, 5000.0)] {
        face_form(&mut h).tool = tool;
        h.frames(3);
        let form = face_form(&mut h);
        assert!(form.worked.get().is_none() && (form.rpm, form.typed_rpm) == (rpm, false), "T{}: {}", tool + 1, form.rpm);
    }
    // Nor is the feed of a tool that has one left there for a tool that has none.
    press(&mut h, "Cancel");
    add_mill(&mut h, true);
    ribbon(&mut h, "cam.op.face");
    face_form(&mut h).tool = 2;
    h.frames(3);
    assert!(face_form(&mut h).worked.get().is_some() && face_form(&mut h).feed > 0.0);
    face_form(&mut h).tool = 0;
    h.frames(3);
    let form = face_form(&mut h);
    assert!(form.worked.get().is_none() && (form.rpm, form.feed) == (5000.0, 0.0), "{} {}", form.rpm, form.feed);
    // A feed typed is all it waits for; the speed is the tool's still, and not the operation's.
    let form = face_form(&mut h);
    (form.feed, form.typed_feed) = (600.0, true);
    h.frames(3);
    assert!(face_form(&mut h).worked.get().is_some() && face_form(&mut h).rpm == 5000.0);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0]["operation"]["face"].clone();
    assert_eq!((&kept["rpm"], &kept["feed"]), (&Value::Null, &json!(600.0)));
    let numbers = h.app.run("cam.op.toolpath", json!({"id": "op-1"})).unwrap()["numbers"].clone();
    assert_eq!((&numbers["rpm"], &numbers["feed"]), (&json!(5000.0), &json!(600.0)));
    // Changed, it is the tool's speed until it is taken away, and the numbers shown are kept.
    let mut form = ToolForm::edit(&h.app, 1).unwrap();
    assert_eq!((form.speed(), form.typed_rpm), (5000.0, true));
    form.set_speed(0.0);
    let tool = form.params("mm")["tool"].clone();
    assert!(tool["overrides"]["rpm"].is_null());
    assert_eq!((&tool["cutting_data"][0]["surface_speed"], &tool["cutting_data"][0]["chip_load"]), (&json!(200.0), &json!(0.05)));
}

#[test]
fn of_tools_as_wide_a_form_starts_with_a_drill_then_one_with_a_feed_then_the_first() {
    let tool = |diameter: f64, drills: bool, fed: bool| ToolChoice {
        reference: 1,
        kind: String::new(),
        number: 1,
        name: String::new(),
        diameter,
        flutes: 2,
        pitch: None,
        reams: false,
        rpm: None,
        fed,
        drills,
        starts: true,
        drilling_warning: None,
    };
    // Four as wide, the drill with no feed of its own; one wider and one narrower.
    let tools = [
        tool(6.0, false, false),
        tool(6.0, false, true),
        tool(6.0, false, true),
        tool(6.0, true, false),
        tool(8.0, false, false),
        tool(4.0, false, false),
    ];
    let of = |places: &[usize]| places.iter().map(|&at| (at, &tools[at])).collect::<Vec<_>>();
    for (places, first) in [(&[0, 1, 2, 3][..], 3), (&[0, 1, 2], 1), (&[2, 1, 0], 1), (&[0], 0)] {
        assert_eq!(of(places).into_iter().max_by(wider).map(|(at, _)| at), Some(first), "{places:?}");
        assert_eq!(of(places).into_iter().min_by(narrower).map(|(at, _)| at), Some(first), "{places:?}");
    }
    // The width comes first.
    assert_eq!(of(&[0, 1, 2, 3, 4, 5]).into_iter().max_by(wider).map(|(at, _)| at), Some(4));
    assert_eq!(of(&[0, 1, 2, 3, 4, 5]).into_iter().min_by(narrower).map(|(at, _)| at), Some(5));

    // Drill, for holes of 6: the drill, and neither of the end mills as wide listed round it.
    let mut h = harness();
    holed(&mut h);
    for kind in ["flat_end_mill", "drill", "flat_end_mill", "ball_end_mill"] {
        add_tool(&mut h, kind, 6.0);
    }
    h.app.run("cam.setup.create", json!({})).unwrap();
    ribbon(&mut h, "cam.op.drill");
    let form = drill_form(&mut h);
    assert_eq!((form.tools.len(), form.tool, form.tools[form.tool].drills), (4, 1, true));
    assert!(form.worked.get().is_some() && form.tools[form.tool].drilling_warning.is_none());
    // Any of them may be picked, and drills; one not made to says what to check, once.
    for (tool, kind) in [(0, "a flat end mill"), (3, "a ball end mill")] {
        (drill_form(&mut h).tool, drill_form(&mut h).picked_tool) = (tool, true);
        h.frames(3);
        let form = drill_form(&mut h);
        let warning = form.tools[tool].drilling_warning.clone().unwrap_or_default();
        assert!(warning.contains(&format!("tool {} is {kind}, not a drill", tool + 1)), "{warning}");
        let warnings = form.worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_else(|| panic!("{:?}", form.worked.trouble()));
        assert_eq!(warnings.iter().filter(|said| said.text == warning).count(), 1, "{warnings:?}");
        assert_eq!(h.widgets(&shown(&warning)).len(), 1);
    }
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"][0]["tool"].clone()), ("none", json!(4)), "{:?}", h.app.status);
}

#[test]
fn a_tool_that_can_not_be_worked_out_shows_no_other_tools_speed_or_feed() {
    let mut h = harness();
    holed(&mut h);
    for kind in ["flat_end_mill", "ball_end_mill"] {
        add_tool(&mut h, kind, 6.0);
    }
    h.app.run("cam.setup.create", json!({})).unwrap();
    ribbon(&mut h, "cam.op.drill");
    let numbers = |h: &mut Harness| (drill_form(h).rpm, drill_form(h).feed);
    let of_the_first = numbers(&mut h);
    assert!(drill_form(&mut h).worked.get().is_some() && of_the_first.0 > 0.0 && of_the_first.1 > 0.0, "{of_the_first:?}");
    // To a depth that is none it can't be worked out, and its own numbers stay.
    let depth = drill_form(&mut h).depth;
    (drill_form(&mut h).depth, drill_form(&mut h).typed_depth) = (-1.0, true);
    h.frames(3);
    assert!(
        drill_form(&mut h).worked.trouble().is_some_and(|why| why.contains("the depth must be above 0")),
        "{:?}",
        drill_form(&mut h).worked.trouble()
    );
    assert_eq!(numbers(&mut h), of_the_first);
    // Nor can the other, which has a feed too: the numbers are not its own, and do not stay.
    (drill_form(&mut h).tool, drill_form(&mut h).picked_tool) = (1, true);
    h.frames(3);
    let form = drill_form(&mut h);
    assert!(form.tools[1].fed && form.worked.get().is_none());
    assert_eq!(numbers(&mut h), (0.0, 0.0));
    // A depth it can go to: its own.
    drill_form(&mut h).depth = depth;
    h.frames(3);
    assert!(drill_form(&mut h).worked.get().is_some() && drill_form(&mut h).feed > 0.0, "{:?}", drill_form(&mut h).worked.trouble());
}

#[test]
fn drill_starts_with_a_tool_made_for_holes_when_there_is_one_and_takes_a_thread_mill_for_no_tap() {
    let mut h = harness();
    holed(&mut h);
    // Holes of 6: a ball end mill fits them best, and a narrower drill is made for them.
    add_tool(&mut h, "ball_end_mill", 6.0);
    h.app.run("cam.setup.create", json!({})).unwrap();
    ribbon(&mut h, "cam.op.drill");
    assert_eq!(drill_form(&mut h).tool, 0, "the only one");
    press(&mut h, "Cancel");
    add_tool(&mut h, "drill", 5.0);
    add_tool(&mut h, "thread_mill", 4.0);
    ribbon(&mut h, "cam.op.drill");
    assert_eq!((drill_form(&mut h).tools.len(), drill_form(&mut h).tool), (3, 1));
    // A thread mill has a pitch, but it is no tap: it has no tap cycle here.
    let form = drill_form(&mut h);
    (form.tool, form.picked_tool) = (2, true);
    h.frames(3);
    assert_eq!((drill_form(&mut h).tap(), drill_form(&mut h).params()["drill"]["cycle"]["type"].clone()), (None, json!("drill")));
}

#[test]
fn a_speed_typed_stays_when_tab_goes_on_through_the_fields_after_it() {
    let mut h = harness();
    h.app.preferences.manufacture_units = "in".into();
    let go = |h: &mut Harness, field: &str| {
        h.step(&json!({"click": {"handle": format!("dialog:{}", tr(field))}})).unwrap();
        h.frames(3);
    };
    let typed = |h: &mut Harness, field: &str, text: &str, tabs: usize| {
        go(h, field);
        h.step(&json!({"key": "A", "cmd": true})).unwrap();
        h.step(&json!({"text": text})).unwrap();
        h.frames(3);
        for _ in 0..tabs {
            h.step(&json!({"key": "Tab"})).unwrap();
            h.frames(3);
        }
    };
    // 7500 rev/min on half an inch is 981.7477 ft/min, worded 981.75: Tab through that field, and
    // the next, types nothing in it.
    ribbon(&mut h, "cam.tool.create");
    typed(&mut h, "manufacture.tool_rpm", "7500", 3);
    let form = tool_form(&mut h);
    assert_eq!((form.speed(), form.typed_rpm), (7500.0, true));
    press(&mut h, "Create");
    assert_eq!(data(&mut h)["tools"][0]["overrides"]["rpm"], json!(7500.0));
    // A surface speed typed takes over, and the speed follows it: 500 ft/min is 3820 rev/min.
    ribbon(&mut h, "cam.tool.create");
    typed(&mut h, "manufacture.tool_rpm", "7500", 1);
    typed(&mut h, "manufacture.tool_surface_speed", "500", 1);
    let form = tool_form(&mut h);
    assert!(!form.typed_rpm && form.speed() == 3820.0 && (form.surface() - 152.4).abs() < 1e-9, "{} {}", form.speed(), form.surface());
    press(&mut h, "Cancel");
    // Nor does Tab type an operation's feed, or its speed: they go on following the tool. 0.0021 in
    // on three teeth at 7512 rev/min is 47.3256 in/min, worded 47.33.
    let mut tool = data(&mut h)["tools"][0].clone();
    tool["overrides"]["rpm"] = json!(7512.0);
    tool["cutting_data"][0]["chip_load"] = json!(0.0021 * 25.4);
    h.app.run("cam.tool.edit", json!({"number": 1, "tool": tool})).unwrap();
    block(&mut h);
    h.app.run("cam.setup.create", json!({})).unwrap();
    ribbon(&mut h, "cam.op.face");
    go(&mut h, "manufacture.face_spindle_speed");
    for _ in 0..3 {
        h.step(&json!({"key": "Tab"})).unwrap();
        h.frames(3);
    }
    let form = face_form(&mut h);
    assert!((form.feed / 25.4 - 47.3256).abs() < 1e-9 && form.rpm == 7512.0, "{} {}", form.rpm, form.feed / 25.4);
    assert_eq!((form.typed_rpm, form.typed_feed), (false, false));
    typed(&mut h, "manufacture.face_feed", "30", 1);
    let form = face_form(&mut h);
    assert!(form.typed_feed && (form.feed - 762.0).abs() < 1e-9, "{}", form.feed);
}

#[test]
fn a_feed_a_minute_and_a_feed_a_tooth_follow_each_other_and_the_one_typed_last_is_held() {
    let mut h = harness();
    let typed = |h: &mut Harness, field: &str, text: &str, tabs: usize| {
        h.step(&json!({"click": {"handle": format!("dialog:{}", tr(field))}})).unwrap();
        h.frames(3);
        h.step(&json!({"key": "A", "cmd": true})).unwrap();
        h.step(&json!({"text": text})).unwrap();
        h.frames(3);
        for _ in 0..tabs {
            h.step(&json!({"key": "Tab"})).unwrap();
            h.frames(3);
        }
    };
    block(&mut h);
    // T1 with four flutes and T2 with three, 20 and 10 mm across, at 200 m/min: 3183 and 6366 rev/min.
    add_mill(&mut h, true);
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.preferences.manufacture_units = "in".into();
    h.app.run("cam.setup.create", json!({})).unwrap();
    ribbon(&mut h, "cam.op.face");
    let choose = |h: &mut Harness, tool: usize| {
        face_form(h).tool = tool;
        h.frames(3);
    };
    choose(&mut h, 0);
    let (rpm, feed) = (face_form(&mut h).rpm, face_form(&mut h).feed);
    assert!(rpm == 3183.0 && (feed - 0.05 * 4.0 * 3183.1).abs() < 0.1, "{rpm} {feed}");
    assert!(h.widget(tr("manufacture.face_feed")).is_some() && h.widget(tr("manufacture.tool_chip_load")).is_some());
    // 0.003 in a tooth: 0.0762 x 4 x 3183 mm/min, kept whole however far Tab goes.
    typed(&mut h, "manufacture.tool_chip_load", "0.003", 3);
    let form = face_form(&mut h);
    assert!(form.typed_feed && form.feed_held.is_some_and(|held| (held.each - 0.0762).abs() < 1e-12));
    assert!((form.feed - 0.0762 * 4.0 * 3183.0).abs() < 1e-6, "{}", form.feed);
    // Another speed, and a tool with other flutes, at once when it is made: the feed a tooth holds.
    typed(&mut h, "manufacture.face_spindle_speed", "5000", 4);
    assert!((face_form(&mut h).feed - 0.0762 * 4.0 * 5000.0).abs() < 1e-6, "{}", face_form(&mut h).feed);
    (face_form(&mut h).typed_rpm, face_form(&mut h).tool) = (false, 1);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let face = data(&mut h)["setups"][0]["operations"][0]["operation"]["face"].clone();
    let made = face["feed"].as_f64().unwrap();
    assert!((made - 0.0762 * 3.0 * 6366.0).abs() < 1e-6 && face["rpm"].is_null(), "{face}");
    // A smaller change than the feeds a minute are told apart by is one here: 0.0031 in.
    ribbon(&mut h, "cam.op.face");
    choose(&mut h, 0);
    typed(&mut h, "manufacture.tool_chip_load", "0.0031", 1);
    assert!((face_form(&mut h).feed - 0.0031 * 25.4 * 4.0 * 3183.0).abs() < 1e-6, "{}", face_form(&mut h).feed);
    // A feed a minute typed after it is held instead, at any speed.
    typed(&mut h, "manufacture.face_feed", "30", 2);
    typed(&mut h, "manufacture.face_spindle_speed", "2000", 1);
    let form = face_form(&mut h);
    assert!(form.feed_held.is_none() && (form.feed - 762.0).abs() < 1e-9, "{}", form.feed);
    press(&mut h, "Cancel");
    // Opened again, a kept operation holds its feed a minute, unchanged.
    let form = FaceForm::edit(&h.app, "op-1").unwrap();
    assert!(form.feed_held.is_none() && form.feed == made);
    // A feed a tooth with no speed yet is no feed to give: the form asks for the speed.
    assert_eq!(given_feed(true, Some(HeldFeed { each: 0.05, a_minute: 0.0 }), 0.0), None);
    assert_eq!(given_feed(true, Some(HeldFeed { each: 0.0, a_minute: 100.0 }), 0.0), Some(0.0));
    assert_eq!((given_feed(true, None, 5.0), given_feed(false, None, 5.0)), (Some(5.0), None));
}

/// Types `text` in a form's field as a person does, a frame and more between its digits, and goes
/// on with Tab through the fields after it.
fn type_by_digits(h: &mut Harness, field: &str, text: &str, tabs: usize) {
    h.step(&json!({"click": {"handle": format!("dialog:{}", tr(field))}})).unwrap();
    h.frames(3);
    h.step(&json!({"key": "A", "cmd": true})).unwrap();
    for digit in text.chars() {
        h.step(&json!({"text": digit.to_string()})).unwrap();
        h.frames(3);
    }
    for _ in 0..tabs {
        h.step(&json!({"key": "Tab"})).unwrap();
        h.frames(3);
    }
}

#[test]
fn a_speed_typed_digit_by_digit_types_no_feed() {
    let mut h = harness();
    holed(&mut h);
    // T1, 20 mm, four flutes, 3183 rev/min; T2 a 6 mm drill.
    add_mill(&mut h, true);
    add_tool(&mut h, "drill", 6.0);
    h.app.run("cam.setup.create", json!({})).unwrap();
    h.app.preferences.manufacture_units = "in".into();
    // Nothing typed but the speed: its first digit is 1 rev/min, where the feed there was is
    // 159 mm a tooth, more than the field takes. The feed goes on following the tool.
    ribbon(&mut h, "cam.op.face");
    face_form(&mut h).tool = 0;
    h.frames(3);
    type_by_digits(&mut h, "manufacture.face_spindle_speed", "12000", 3);
    let form = face_form(&mut h);
    assert!(!form.typed_feed && form.feed_held.is_none(), "{} {:?}", form.feed, form.feed_held);
    assert!(form.rpm == 12000.0 && (form.feed - 0.05 * 4.0 * 12000.0).abs() < 1e-6, "{} {}", form.rpm, form.feed);
    // A feed a minute typed is held: 100 in/min is 5 in a tooth at the first digit's 5 rev/min.
    type_by_digits(&mut h, "manufacture.face_feed", "100", 1);
    type_by_digits(&mut h, "manufacture.face_spindle_speed", "5000", 3);
    let form = face_form(&mut h);
    assert!(form.feed_held.is_none() && (form.feed - 2540.0).abs() < 1e-9, "{} {:?}", form.feed, form.feed_held);
    // A feed a tooth typed is held, also by way of a feed a minute past the most its field takes.
    type_by_digits(&mut h, "manufacture.tool_chip_load", "0.05", 1);
    type_by_digits(&mut h, "manufacture.face_spindle_speed", "900000", 3);
    type_by_digits(&mut h, "manufacture.face_spindle_speed", "2000", 3);
    let form = face_form(&mut h);
    assert!(form.feed_held.is_some() && (form.feed - 1.27 * 4.0 * 2000.0).abs() < 1e-6, "{} {:?}", form.feed, form.feed_held);
    press(&mut h, "Cancel");
    // Drill too, where 1 rev/min makes the feed there was 1000 mm a revolution.
    ribbon(&mut h, "cam.op.drill");
    (drill_form(&mut h).tool, drill_form(&mut h).picked_tool) = (1, true);
    h.frames(3);
    type_by_digits(&mut h, "manufacture.face_spindle_speed", "1200", 2);
    let form = drill_form(&mut h);
    assert!(!form.typed_feed && (form.feed - 0.1 * 1200.0).abs() < 1e-6, "{} {:?}", form.feed, form.feed_held);
}

#[test]
fn a_form_warns_of_a_feed_its_machine_cannot_reach_and_still_makes_it() {
    let mut h = harness();
    holed(&mut h);
    add_mill(&mut h, true);
    add_tool(&mut h, "tap", 7.0);
    h.app.run("cam.setup.create", json!({"machine": "haas_vf4ss"})).unwrap();
    ribbon(&mut h, "cam.op.face");
    face_form(&mut h).tool = 0;
    h.frames(3);
    let warned = |h: &mut Harness| face_form(h).worked.get().and_then(|(_, preview)| preview.warnings.first().map(|warning| warning.text.clone()));
    assert_eq!(warned(&mut h), None);
    (face_form(&mut h).feed, face_form(&mut h).typed_feed) = (25_000.0, true);
    h.frames(3);
    let warning = warned(&mut h).unwrap();
    assert!(warning.contains("25000 mm/min (984 in/min)") && h.widget(&shown(&warning)).is_some(), "{warning}");
    // A speed typed past the spindle's is said with it, once, and goes when the speed does.
    (face_form(&mut h).rpm, face_form(&mut h).typed_rpm) = (15_000.0, true);
    h.frames(3);
    let both = warned(&mut h).unwrap();
    assert!(both.contains("15000 rpm is faster than the Haas VF-4SS can turn, 12000 rpm; a feed of 25000 mm/min"), "{both}");
    assert_eq!((h.widgets(&shown(&both)).len(), face_form(&mut h).rpm), (1, 15_000.0));
    face_form(&mut h).rpm = 12_000.0;
    h.frames(3);
    assert_eq!(warned(&mut h), Some(warning));
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"][0]["operation"]["face"]["feed"].as_f64()), ("none", Some(25_000.0)));
    // A tap's feed is its pitch's, which is not typed: 1 mm a turn at 12 000 is under it, and a
    // pitch of 4 is not.
    let mut tap = data(&mut h)["tools"][1].clone();
    tap["geometry"]["thread_pitch"] = json!(4.0);
    h.app.run("cam.tool.edit", json!({"number": 2, "tool": tap})).unwrap();
    ribbon(&mut h, "cam.op.drill");
    let form = drill_form(&mut h);
    (form.tool, form.picked_tool, form.rpm, form.typed_rpm) = (1, true, 8000.0, true);
    h.frames(3);
    let form = drill_form(&mut h);
    let warning = form
        .worked
        .get()
        .and_then(|(_, preview)| preview.warnings.first().map(|warning| warning.text.clone()))
        .unwrap_or_else(|| panic!("{:?}", form.worked.trouble()));
    assert!(warning.contains("32000 mm/min (1260 in/min)") && h.widget(&shown(&warning)).is_some(), "{warning}");
    press(&mut h, "Cancel");
}

#[test]
fn a_form_in_inches_says_what_the_engine_says_in_inches_too() {
    let mut h = harness();
    holed(&mut h);
    add_tool(&mut h, "drill", 6.0);
    h.app.run("cam.setup.create", json!({})).unwrap();
    ribbon(&mut h, "cam.op.drill");
    // Past the 40 mm of flutes, 1.5748 in. 50.8 mm and the 118 degree point of 6, 3 / tan 59, is
    // 52.602581857 mm: shown as 52.6026, which is 2.0710 in.
    (drill_form(&mut h).depth, drill_form(&mut h).typed_depth) = (50.8, true);
    h.frames(3);
    let warnings = drill_form(&mut h).worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
    let why = warnings.first().map(|warning| warning.text.clone()).unwrap_or_default();
    assert!(
        warnings.len() == 1 && why.contains("52.60258185") && h.widget(&solidcraft_engine::cmd::manufacture_sentence(&why)).is_none(),
        "{warnings:?}"
    );
    let rest = "of flutes: chips can pack, and a shank wider than the hole hits the part. Use a longer tool, or check it in the simulation.";
    let mm = &format!("The holes go 52.6026 mm deep, past tool 1's 40 mm {rest}");
    let both = &format!("The holes go 52.6026 mm (2.071 in) deep, past tool 1's 40 mm (1.5748 in) {rest}");
    assert!(h.widget(mm).is_some() && h.widget(both).is_none(), "{why}");
    h.app.preferences.manufacture_units = "in".into();
    h.frames(3);
    assert!(h.widget(both).is_some() && h.widget(mm).is_none(), "{why}");
    press(&mut h, "Cancel");
}

#[test]
fn a_tool_given_another_number_takes_its_offsets_with_it() {
    let mut h = harness();
    add_tool(&mut h, "drill", 6.0);
    add_tool(&mut h, "drill", 8.0);
    let offsets = |h: &mut Harness, at: usize| {
        let tool = data(h)["tools"][at].clone();
        (tool["number"].as_u64(), tool["length_offset"].as_u64(), tool["diameter_offset"].as_u64())
    };
    assert_eq!(offsets(&mut h, 0), (Some(1), Some(1), Some(1)));
    edit(&mut h.app, &Target::Tool(1));
    h.frames(3);
    tool_form(&mut h).number = 25;
    h.frames(3);
    press(&mut h, "OK");
    assert_eq!((open(&h), offsets(&mut h, 0)), ("none", (Some(25), Some(25), Some(25))), "{:?}", h.app.status);
    // Offsets that were not its number were given it on purpose, and stay.
    let mut other = data(&mut h)["tools"][1].clone();
    (other["length_offset"], other["diameter_offset"]) = (json!(40), json!(2));
    h.app.run("cam.tool.edit", json!({"number": 2, "tool": other})).unwrap();
    edit(&mut h.app, &Target::Tool(2));
    h.frames(3);
    tool_form(&mut h).number = 30;
    h.frames(3);
    press(&mut h, "OK");
    assert_eq!(offsets(&mut h, 1), (Some(30), Some(40), Some(30)));
}

#[test]
fn drill_shows_its_feed_a_revolution_alone_and_holds_it() {
    let mut h = harness();
    holed(&mut h);
    add_tool(&mut h, "drill", 6.0);
    h.app.run("cam.setup.create", json!({})).unwrap();
    ribbon(&mut h, "cam.op.drill");
    // 0.05 mm on two lips is 0.1 mm a revolution, 1000 mm/min at 10 000 rev/min.
    assert!(h.widget(tr("manufacture.feed_per_rev")).is_some());
    assert!(h.widget(tr("manufacture.face_feed")).is_none() && h.widget(tr("manufacture.tool_chip_load")).is_none());
    let form = drill_form(&mut h);
    assert!((form.feed / form.rpm - 0.1).abs() < 1e-9 && !form.typed_feed, "{} {}", form.rpm, form.feed);
    h.step(&json!({"click": {"handle": format!("dialog:{}", tr("manufacture.feed_per_rev"))}})).unwrap();
    h.frames(3);
    h.step(&json!({"key": "A", "cmd": true})).unwrap();
    h.step(&json!({"text": "0.15"})).unwrap();
    h.frames(3);
    h.step(&json!({"key": "Tab"})).unwrap();
    h.frames(3);
    assert!((drill_form(&mut h).feed - 1500.0).abs() < 1e-9, "{}", drill_form(&mut h).feed);
    (drill_form(&mut h).rpm, drill_form(&mut h).typed_rpm) = (2000.0, true);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let drill = data(&mut h)["setups"][0]["operations"][0]["operation"]["drill"].clone();
    assert!((drill["feed"].as_f64().unwrap() - 300.0).abs() < 1e-9, "{drill}");
    // Opened again it shows and holds 0.15 mm a revolution, and the feed kept is not touched.
    row_menu(&mut h, "Drill 1 (T1)", "manufacture.edit");
    let form = drill_form(&mut h);
    assert!(form.feed == drill["feed"].as_f64().unwrap() && form.feed_held.is_some_and(|held| (held.each - 0.15).abs() < 1e-12));
    (form.rpm, form.typed_rpm) = (1000.0, true);
    h.frames(3);
    assert!((drill_form(&mut h).feed - 150.0).abs() < 1e-9, "{}", drill_form(&mut h).feed);
    press(&mut h, "Cancel");
}

#[test]
fn manufacture_is_in_inches_whatever_the_design_is_in_and_its_forms_send_the_sizes_they_show() {
    use crate::manufacture_workspace::units;
    let mut h = harness();
    block(&mut h);
    assert_eq!((h.app.session.doc.units.as_str(), units(&h.app).as_str()), ("mm", "mm"), "these tests follow the design");
    // Inches unless changed, in a design in mm too, and for a value this version does not know.
    assert_eq!(crate::prefs::Prefs::default().manufacture_units, "in");
    for stored in ["furlong", "in"] {
        h.app.preferences.manufacture_units = stored.into();
        assert_eq!(units(&h.app), "in", "{stored}");
    }
    assert_eq!((ToolForm::new(&h.app).diameter, SetupForm::new(&h.app).side), (12.7, 1.016));
    assert_eq!(PostForm::new(&h.app).params()["units"], "inch");
    // The sizes the commands would fill in with their own round millimetres are sent as shown:
    // 0.020 and 0.040 in, 0.008 in, and tabs 0.250 by 0.080 in.
    let sent = |h: &Harness| {
        let mut contour = ContourForm::new(&h.app);
        contour.tabs = 2;
        let (chamfer, engrave) = (ChamferForm::new(&h.app).params(), EngraveForm::new(&h.app).params());
        let tabs = contour.params()["contour"]["tabs"].clone();
        [&chamfer["chamfer"]["width"], &chamfer["chamfer"]["tip_below"], &engrave["engrave"]["depth"], &tabs["width"], &tabs["height"]]
            .map(|size| size.as_f64().map(|mm| (mm / 25.4 * 1e6).round() / 1e6))
    };
    assert_eq!(sent(&h), [0.02, 0.04, 0.008, 0.25, 0.08].map(Some));
    // In millimetres they are the commands' own, and left to them.
    h.app.preferences.manufacture_units = "mm".into();
    assert_eq!((units(&h.app).as_str(), sent(&h)), ("mm", [None; 5]));
    assert_eq!((ToolForm::new(&h.app).diameter, PostForm::new(&h.app).params()["units"].clone()), (10.0, json!("mm")));
    // The control channel takes the three it knows.
    assert_eq!(h.call("ui.prefs", json!({"manufacture_units": "in"}))["ok"], true);
    assert_eq!(h.call("ui.prefs", json!({"manufacture_units": "furlong"}))["ok"], false);
    assert_eq!(units(&h.app), "in");
}

#[test]
fn post_process_names_the_file_and_comes_back_when_nothing_is_saved() {
    let mut h = harness();
    block(&mut h);
    assert_eq!(PostForm::new(&h.app).file_name("//"), "program.nc", "no setup and no name to go by");
    h.app.run("cam.setup.create", json!({"name": "Op 1: top"})).unwrap();
    ribbon(&mut h, "cam.post");
    let form = post_form(&mut h);
    // Letters, digits and underscores are kept; every run of anything else is one dash.
    assert_eq!(form.file_name("Bracket v2"), "Bracket-v2-Op-1-top.nc");
    assert_eq!(form.file_name("a/b\\c:  d_e"), "a-b-c-d_e-Op-1-top.nc");
    assert_eq!(form.file_name(""), "Op-1-top.nc");
    // A typed program name is sent; left empty, the command uses the setup's.
    assert!(form.params().get("program_name").is_none());
    form.program_name = " TOP SIDE ".into();
    form.program_number = 7;
    assert_eq!(
        form.params(),
        json!({"setup": "setup-1", "post": "haas_mill", "units": "mm", "program_number": 7, "optional_stop": true, "program_name": "TOP SIDE"})
    );
    // The setup has nothing to post: the form says so in the command's words, and Save
    // Program... asks for no file.
    let slot = crate::picker_test_support::Slot::default();
    crate::picker_test_support::save(&mut h.app, &slot);
    h.frames(2);
    let why = post_form(&mut h).worked.trouble().unwrap_or_default().to_string();
    assert!(why.contains("setup 'setup-1' has no operations to post"), "{why:?}");
    assert!(h.widget(&shown(&why)).is_some());
    press(&mut h, "Save Program…");
    assert_eq!(open(&h), "post", "nothing to save, so no save prompt");
    // Faced (the setup names no material, so the speed and the feed are typed), the setup has a
    // program and the form shows it.
    add_tool(&mut h, "flat_end_mill", 20.0);
    h.app.run("cam.op.face", json!({"setup": "setup-1", "tool": 1, "face": {"rpm": 3000, "feed": 600}})).unwrap();
    h.frames(3);
    assert_eq!((open(&h), post_form(&mut h).worked.trouble()), ("post", None));
    assert!(h.widget("O00007 (TOP SIDE)").is_some() && h.widget(&shown(&why)).is_none());
    // No file chosen in the save prompt: the form is back as it was, and nothing was posted.
    press(&mut h, "Save Program…");
    assert_eq!(open(&h), "none", "the save prompt is up");
    *slot.borrow_mut() = Some(None);
    h.frames(5);
    assert_eq!((open(&h), post_form(&mut h).program_number, post_form(&mut h).error.clone()), ("post", 7, None));
    // A file chosen where none can be written: the form is back with the command's reason.
    let file = h.dir.join("no such folder").join("top.nc");
    press(&mut h, "Save Program…");
    *slot.borrow_mut() = Some(Some(file.to_string_lossy().into_owned()));
    h.frames(5);
    assert_eq!(open(&h), "post");
    let why = post_form(&mut h).error.clone().unwrap_or_default();
    assert!(why.contains("could not write the program"), "{why:?}");
    assert!(h.widget(&shown(&why)).is_some() && !file.exists());
    assert_eq!(
        (minutes_seconds(0.195 * std::f64::consts::PI), minutes_seconds(2.0), minutes_seconds(61.51)),
        ("0:37".into(), "2:00".into(), "61:31".into())
    );
    assert_eq!((minutes_seconds(-1.0), minutes_seconds(f64::NAN)), ("0:00".to_string(), "0:00".to_string()));
}

#[test]
fn the_ribbon_has_each_form_and_a_form_belongs_to_manufacture() {
    let mut h = harness();
    let placed = [
        ("cam.setup.create", "SETUP"),
        ("cam.op.face", "MILLING"),
        ("cam.op.contour", "MILLING"),
        ("cam.op.pocket", "MILLING"),
        ("cam.op.chamfer", "MILLING"),
        ("cam.op.rough3d", "3D"),
        ("cam.op.waterline", "3D"),
        ("cam.op.drill", "DRILLING"),
        ("cam.op.bore", "DRILLING"),
        ("cam.op.turn_face", "TURNING"),
        ("cam.op.turn_rough", "TURNING"),
        ("cam.op.turn_finish", "TURNING"),
        ("cam.simulate", "ACTIONS"),
        ("cam.post", "ACTIONS"),
        ("cam.setup.sheet", "ACTIONS"),
        ("cam.tool.create", "MANAGE"),
    ];
    for (id, panel) in placed {
        assert_eq!(crate::workspace::destination(solidcraft_engine::find_command(id).unwrap()), Some(("MANUFACTURE", panel)), "{id}");
        assert!(crate::scenario::handle_at(&format!("toolbar:{id}")).is_some(), "{id} is on the ribbon");
    }
    // Slot is Milling's fifth: a panel has four buttons, so it is in the panel's menu. Bore has
    // a button of its own, in Drilling, and Thread Mill is in Drilling's menu.
    let slot = solidcraft_engine::find_command("cam.op.slot").unwrap();
    assert_eq!(crate::workspace::destination(slot), Some(("MANUFACTURE", "MILLING")));
    assert!(crate::scenario::handle_at("toolbar:cam.op.slot").is_none(), "no button of its own");
    panel_menu(&mut h, "MILLING", "cam.op.slot");
    assert_eq!(open(&h), "slot");
    h.app.manufacture_workspace.dialog = None;
    ribbon(&mut h, "cam.op.bore");
    assert_eq!(open(&h), "bore");
    h.app.manufacture_workspace.dialog = None;
    // Other commands have no form here, and run as before.
    assert!(!start(&mut h.app, "cam.op.manual") && !start(&mut h.app, "solid.box"));
    assert_eq!(open(&h), "none");
    // Another command's own dialog takes the form's place: the two are never open together.
    ribbon(&mut h, "cam.tool.create");
    h.app.start("component.create");
    h.frames(2);
    assert!(h.app.dialog.is_some(), "New Component has a dialog of its own");
    assert_eq!(open(&h), "none");
    crate::dialogs::cancel(&mut h.app);
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.frames(2);
    // Leaving Manufacture closes the form.
    ribbon(&mut h, "cam.tool.create");
    assert_eq!(open(&h), "tool");
    crate::workspace::enter(&mut h.app, "design").unwrap();
    h.frames(2);
    assert_eq!(open(&h), "none");
    // Started from Design (the command search), a form opens in Manufacture.
    h.app.start("cam.setup.create");
    h.frames(2);
    assert!(crate::manufacture_workspace::active(&h.app));
    assert_eq!(open(&h), "setup");
    // Not while a sketch is being edited: Manufacture can't be entered then, and the reason is said.
    press(&mut h, "Cancel");
    crate::workspace::enter(&mut h.app, "design").unwrap();
    h.app.run("sketch.create", json!({"plane": "XY"})).unwrap();
    assert!(start(&mut h.app, "cam.setup.create"), "the command is ours even when its form can't open");
    assert!(!crate::manufacture_workspace::active(&h.app));
    assert_eq!(open(&h), "none");
    assert_eq!(h.app.status.as_ref().map(|s| (s.0.as_str(), s.2)), Some((tr("manufacture.error_finish_operation"), true)));
}

/// The 60 x 40 x 20 block with the holes of the engine's hole tests: four of 6 through it, the
/// first under a counterbore of 12 that is 4 deep, and two of 8 that are 10 deep with flat floors.
/// Under the vise setup the block's top is at Z -1 and the origin is over its middle.
fn holed(h: &mut Harness) {
    block(h);
    let mut cut = |diameter: f64, base: [f64; 3], height: f64| {
        h.app.run("solid.cylinder", json!({"diameter": diameter, "height": height, "base": base, "operation": "cut"})).unwrap();
    };
    for (x, y) in [(10.0, 10.0), (50.0, 10.0), (50.0, 30.0), (10.0, 30.0)] {
        cut(6.0, [x, y, -5.0], 30.0);
    }
    for y in [10.0, 30.0] {
        cut(8.0, [30.0, y, 10.0], 15.0);
    }
    cut(12.0, [10.0, 10.0, 16.0], 10.0);
}

/// A tool of `kind` and `diameter` with 40 mm of flute and Add Tool's own cutting data for
/// aluminium (200 m/min, 0.05 mm a tooth), at the next free number.
fn add_tool(h: &mut Harness, kind: &str, diameter: f64) {
    let mut form = ToolForm::new(&h.app);
    form.kind = KINDS.iter().position(|k| k.0 == kind).unwrap();
    form.diameter = diameter;
    (form.flutes, form.tip_angle) = (form.usual_flutes(), form.usual_tip_angle());
    (form.flute_length, form.overall_length) = (40.0, 90.0);
    assert!(form.accept(&mut h.app).is_none(), "{:?}", h.app.status);
}

#[test]
fn drill_offers_the_holes_found_on_the_model_and_suits_the_tool_and_depth_to_them() {
    let mut h = harness();
    holed(&mut h);
    // T1 a 6 mm drill, T2 a 10 mm drill, T3 an 8 mm end mill.
    add_tool(&mut h, "drill", 6.0);
    add_tool(&mut h, "drill", 10.0);
    add_tool(&mut h, "flat_end_mill", 8.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.drill");
    // The largest group first: the three holes of 6 that go through 20 mm of part. The widest
    // tool that is no wider is the 6 mm drill; the depth is the part's 20 and 1 more, to the
    // drill's full diameter.
    let form = drill_form(&mut h);
    assert_eq!((form.groups().len(), form.group, form.tool, form.depth), (4, 0, 0, 21.0));
    let three = json!([[20.0, -10.0], [-20.0, 10.0], [20.0, 10.0]]);
    let plain = json!({"type": "drill", "dwell": 0.0});
    assert_eq!(
        form.params(),
        json!({"setup": "setup-1", "tool": 1, "drill": {"holes": three, "top": -1.0, "depth": 21.0, "depth_to": "full_diameter", "cycle": plain}})
    );
    // 200 m/min on 6 mm asks 10610 rev/min: capped at the generic 10 000, and the form says so.
    // 0.05 mm on two lips is 1000 mm/min there.
    assert!(form.rpm == 10_000.0 && (form.feed - 1000.0).abs() < 1e-9, "{} rev/min, {} mm/min: {:?}", form.rpm, form.feed, form.worked.trouble());
    let capped = form.worked.get().map(|(_, preview)| preview.notes.join(" ")).unwrap_or_default();
    assert!(capped.contains("capped at 10000 rpm"), "{capped:?}");
    assert!(h.widget(&shown(&capped)).is_some());
    form_tab(&mut h, "geometry");
    assert!(h.widget("3 × Ø6.00 × 20.00 mm, through").is_some());
    form_tab(&mut h, "heights");
    assert!(h.widget(&solidcraft_ui_text::format("manufacture.drill_depth_through", &[("past", "1.00 mm")])).is_some());
    // With the Heights tab open its heights are planes too (decision 0063), two triangles and four edges each: the clearance,
    // the retract and the lowest cut (a drill cuts nothing along, so there is no highest cut).
    let drawn = scene::counts(&h.app);
    assert!(drawn.2 > 0 && (drawn.0, drawn.1) == (12 + 2 * 3, 15 + 4 * 3), "the drilling is drawn before it exists: {drawn:?}");

    // The two flat-floored holes of 8: the end mill of 8 suits them, and the depth is their 10 to
    // the tool's tip, so nothing cuts below the floor.
    drill_form(&mut h).group = 1;
    h.frames(3);
    let form = drill_form(&mut h);
    assert_eq!((form.tool, form.depth, form.params()["tool"].as_u64(), form.params()["drill"]["depth_to"].as_str()), (2, 10.0, Some(3), Some("tip")));
    assert_eq!(form.params()["drill"]["holes"], json!([[0.0, -10.0], [0.0, 10.0]]));
    assert!(h.widget(tr("manufacture.drill_depth_flat")).is_some());
    form_tab(&mut h, "geometry");
    assert!(h.widget("2 × Ø8.00 × 10.00 mm, flat floor").is_some());
    // The counterbore of 12 is 4 deep with a floor (the step to the hole of 6): the 10 mm drill is
    // the widest that fits, to its tip.
    drill_form(&mut h).group = 3;
    h.frames(3);
    let form = drill_form(&mut h);
    assert_eq!(
        (form.tool, form.depth, form.params()["drill"]["top"].as_f64(), form.params()["drill"]["depth_to"].as_str()),
        (1, 4.0, Some(-1.0), Some("tip"))
    );
    // A tool picked by hand stays picked, and one wider than the holes is pointed out.
    (form.tool, form.picked_tool) = (1, true);
    form.group = 0;
    h.frames(3);
    assert_eq!(drill_form(&mut h).tool, 1);
    assert!(h.widget(tr("manufacture.drill_tool_wider")).is_some());
    // A depth typed is kept for these holes and is not carried to others.
    let form = drill_form(&mut h);
    (form.tool, form.picked_tool) = (0, false);
    (form.depth, form.typed_depth) = (12.5, true);
    h.frames(3);
    assert_eq!(drill_form(&mut h).params()["drill"]["depth"], json!(12.5));
    assert!(h.widget(tr("manufacture.drill_tool_wider")).is_none());
    drill_form(&mut h).group = 2;
    h.frames(3);
    // The hole under the counterbore: from the counterbore's floor (Z -5), 16 of part and 1 more.
    let form = drill_form(&mut h);
    assert_eq!((form.depth, form.typed_depth, form.params()["drill"]["top"].as_f64()), (17.0, false, Some(-5.0)));
    // Pecking takes the tool's diameter a peck until another is typed.
    form.group = 0;
    form.cycle = 1;
    h.frames(3);
    let form = drill_form(&mut h);
    assert_eq!(form.params()["drill"]["cycle"], json!({"type": "peck", "peck": 6.0}));
    (form.peck, form.typed_peck) = (2.0, true);
    form.cycle = 2;
    h.frames(3);
    assert_eq!(drill_form(&mut h).params()["drill"]["cycle"], json!({"type": "chip_break", "peck": 2.0}));
    drill_form(&mut h).cycle = 0;
    assert_eq!(data(&mut h)["setups"][0]["operations"], json!([]));
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    // The form closed, its planes with it.
    assert_eq!(scene::counts(&h.app), (12, 15, drawn.2), "the operation's own toolpath, where the preview was");

    // The program: one canned cycle over the three holes, nearest next. A 118 degree point on
    // 6 mm is 3 / tan 59 = 1.803 long, so the tip goes to -1 - 21 - 1.803; R is the setup's 5 mm
    // above the stock.
    let posted = h.app.run("cam.post", json!({"setup": "setup-1", "post": "haas_mill"})).unwrap();
    let text = posted["text"].as_str().unwrap();
    assert!(text.contains("\n(DRILL 1)\nT1 M6 (6 MM DRILL)\nS10000 M3\n"), "{text}");
    assert!(text.contains("G99 G81 X20. Y-10. Z-23.803 R5. F1000.\nX20. Y10.\nX-20. Y10.\nG80\n"), "{text}");
}

#[test]
fn drill_says_what_is_missing_and_when_there_is_nothing_to_drill() {
    let mut h = harness();
    block(&mut h);
    ribbon(&mut h, "cam.op.drill");
    assert!(h.widget(tr("manufacture.no_setup")).is_some());
    h.app.run("cam.setup.create", json!({})).unwrap();
    ribbon(&mut h, "cam.op.drill");
    assert!(h.widget(tr("manufacture.no_tool_for_drill")).is_some());
    // A drill, but a block with no holes: nothing to pick, and Create does nothing.
    add_tool(&mut h, "drill", 6.0);
    ribbon(&mut h, "cam.op.drill");
    assert!(drill_form(&mut h).groups().is_empty() && h.widget(tr("manufacture.drill_no_holes")).is_some());
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"].clone()), ("drill", json!([])));
    // A hole cut while the form is open is found: the design changed under it.
    h.app.run("solid.cylinder", json!({"diameter": 6, "height": 30, "base": [30, 20, -5], "operation": "cut"})).unwrap();
    h.frames(3);
    let form = drill_form(&mut h);
    assert_eq!((form.groups().len(), form.params()["drill"]["holes"].clone()), (1, json!([[0.0, 0.0]])));
    // A setup that can't be placed says why, in the engine's words.
    h.app.run("cam.setup.edit", json!({"id": "setup-1", "model_bodies": ["Gone"]})).unwrap();
    h.frames(3);
    let why = drill_form(&mut h).found.trouble().unwrap_or_default().to_string();
    assert!(why.contains("'Gone' is not in the design"), "{why:?}");
    assert!(h.widget(&shown(&why)).is_some());
    // A hole deeper than the drill's flutes is warned of, and a click on that opens Heights: Add Tool's own drill
    // has 22 mm of flute, and 28 mm to the full diameter needs the point's 1.8 mm more.
    h.app.run("cam.setup.edit", json!({"id": "setup-1", "model_bodies": []})).unwrap();
    add_tool(&mut h, "drill", 5.0);
    let short = ToolForm::new(&h.app);
    let number = short.number;
    let mut short = short;
    short.kind = 4;
    short.diameter = 6.0;
    assert!(short.accept(&mut h.app).is_none());
    ribbon(&mut h, "cam.op.drill");
    let form = drill_form(&mut h);
    form.tool = form.tools.iter().position(|tool| tool.number == number).unwrap();
    form.picked_tool = true;
    (form.depth, form.typed_depth) = (28.0, true);
    h.frames(3);
    let warnings = drill_form(&mut h).worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
    let why = warnings.first().map(|warning| shown(&warning.text)).unwrap_or_default();
    assert!(why.contains("of flutes: chips can pack"), "{warnings:?}");
    assert!(h.widget(tr("manufacture.drill_depth")).is_none());
    press(&mut h, &shown(&why));
    assert!(h.widget(tr("manufacture.drill_depth")).is_some());
    // The depth each kind of bottom asks for (decision 0012), the engine's rule.
    let group = |bottom| HoleGroup { diameter: 6.0, top: -1.0, depth: 20.0, bottom, holes: vec![[0.0, 0.0]] };
    assert_eq!(manufacture_hole_depth(&group(HoleBottom::Through), None), (21.0, "full_diameter"));
    assert_eq!(manufacture_hole_depth(&group(HoleBottom::Point), None), (20.0, "full_diameter"));
    assert_eq!(manufacture_hole_depth(&group(HoleBottom::Flat), None), (20.0, "tip"));
}

/// A right click on a Browser row, and a pick from the menu it opens.
fn row_menu(h: &mut Harness, row: &str, entry: &str) {
    h.step(&json!({"click": {"browser": row}, "button": "right"})).unwrap_or_else(|e| panic!("{row}: {e}"));
    h.frames(3);
    h.step(&json!({"click": {"handle": format!("browser:menu:{entry}")}})).unwrap_or_else(|e| panic!("{row} > {entry}: {e}"));
    h.frames(3);
}

/// The block with a 20 mm end mill (T1), the vise setup in aluminium and a facing.
fn faced(h: &mut Harness) {
    block(h);
    add_tool(h, "flat_end_mill", 20.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    h.app.run("cam.op.face", json!({"setup": "setup-1", "tool": 1})).unwrap();
    h.frames(3);
}

#[test]
fn the_browsers_eyes_show_and_hide_toolpaths_and_nothing_else() {
    let mut h = harness();
    faced(&mut h);
    let eye = |h: &mut Harness, row: &str| {
        h.step(&json!({"click": {"handle": format!("eye:{row}")}})).unwrap_or_else(|e| panic!("{row}: {e}"));
        h.frames(3);
    };
    let lines = |h: &Harness| scene::counts(&h.app).2;
    let (before, kept) = (h.app.session.revision, data(&mut h));
    assert_eq!(lines(&h), 11);
    // The facing's eye hides its toolpath, and shows it again.
    eye(&mut h, "Face 1 (T1)");
    assert_eq!(lines(&h), 0);
    eye(&mut h, "Face 1 (T1)");
    assert_eq!(lines(&h), 11);
    // The setup's hides them all; one shown of them turns it on again, and it then hides them all.
    h.app.run("cam.op.duplicate", json!({"id": "op-1"})).unwrap();
    h.frames(3);
    let both = lines(&h);
    assert!(both > 11, "{both}");
    eye(&mut h, "Setup 1 (G54)");
    assert_eq!(lines(&h), 0);
    eye(&mut h, "Face 1 (T1)");
    assert_eq!(lines(&h), 11);
    eye(&mut h, "Setup 1 (G54)");
    assert_eq!(lines(&h), 0);
    // It is only the picture: the program still has both, and the design is as it was.
    let posted = h.app.run("cam.post", json!({"setup": "setup-1", "post": "haas_mill"})).unwrap();
    assert!(posted["text"].as_str().is_some_and(|text| text.matches("(FACE 1").count() == 2), "{}", posted["text"]);
    h.app.run("cam.op.delete", json!({"id": "op-2"})).unwrap();
    assert_eq!(data(&mut h)["setups"], kept["setups"]);
    assert!(h.app.session.revision > before);
    // An operation out of the program has no toolpath drawn, so it has no eye, nor has its setup.
    eye(&mut h, "Setup 1 (G54)");
    assert_eq!(lines(&h), 11);
    h.app.run("cam.op.edit", json!({"id": "op-1", "suppressed": true})).unwrap();
    h.frames(3);
    for row in ["Face 1 (T1)", "Setup 1 (G54)"] {
        assert!(h.step(&json!({"click": {"handle": format!("eye:{row}")}})).is_err(), "{row}");
    }
    // One made after a hidden one is deleted shows, whatever its id.
    h.app.run("cam.op.edit", json!({"id": "op-1", "suppressed": false})).unwrap();
    h.frames(3);
    eye(&mut h, "Face 1 (T1)");
    assert_eq!(lines(&h), 0);
    h.app.run("cam.op.delete", json!({"id": "op-1"})).unwrap();
    h.frames(3);
    h.app.run("cam.op.face", json!({"setup": "setup-1", "tool": 1})).unwrap();
    h.frames(3);
    assert_eq!(lines(&h), 11);
}

#[test]
fn the_browser_edits_and_deletes_what_its_rows_stand_for() {
    let mut h = harness();
    faced(&mut h);
    assert_eq!(scene::counts(&h.app), (12, 15, 11));
    // Edit on the facing's row opens its form on what the facing keeps: nothing typed.
    row_menu(&mut h, "Face 1 (T1)", "manufacture.edit");
    assert_eq!(open(&h), "face");
    let form = face_form(&mut h);
    assert_eq!((form.tool, form.stepover, form.typed_stepover, form.typed_rpm), (0, 14.0, false, false));
    assert!(h.widget("Face 1").is_some() && h.widget("OK").is_some() && h.widget("Create").is_none(), "the window is the facing's own");
    assert!(h.widget(tr("manufacture.preview_note_edit")).is_some() && h.widget(tr("manufacture.preview_note")).is_none());
    // The facing is drawn as the form would leave it, once: its own toolpath gives way.
    assert_eq!(scene::counts(&h.app), (12, 15, 11));
    let form = face_form(&mut h);
    (form.stepover, form.typed_stepover) = (7.0, true);
    h.frames(3);
    // Eight passes and seven steps at half the stepover, with the same three rapids and plunge.
    assert_eq!(scene::counts(&h.app), (12, 15, 19));
    press(&mut h, "OK");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0].clone();
    assert_eq!((kept["id"].as_str(), kept["name"].as_str(), kept["tool"].as_u64()), (Some("op-1"), Some("Face 1"), Some(1)));
    assert_eq!(kept["operation"]["face"]["stepover"], json!(7.0));
    assert_eq!(scene::counts(&h.app), (12, 15, 19));

    // A double click on the setup's row opens its form on the setup as it is; 3 mm on top instead
    // of 1 raises the origin with the stock's top, and the setup keeps its id and its operation.
    h.step(&json!({"click": {"browser": "Setup 1 (G54)"}, "double": true})).unwrap();
    h.frames(3);
    assert_eq!(open(&h), "setup");
    let form = setup_form(&mut h);
    assert_eq!((form.name.as_str(), form.side, form.top, form.bottom, form.origin, form.work_offset), ("Setup 1", 1.0, 1.0, 0.0, 0, 0));
    form.top = 3.0;
    form.work_offset = 1;
    h.frames(3);
    form_tab(&mut h, "stock");
    assert!(h.widget("62.00 × 42.00 × 23.00 mm").is_some());
    press(&mut h, "OK");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let setup = data(&mut h)["setups"][0].clone();
    assert_eq!(
        (setup["id"].as_str(), setup["work_offset"].as_u64(), setup["stock"]["offsets"]["z_max"].as_f64()),
        (Some("setup-1"), Some(2), Some(3.0))
    );
    assert_eq!((setup["material"].as_str(), setup["operations"].as_array().map(Vec::len)), (Some("aluminium"), Some(1)));

    // The tool: a tool an operation uses can't be deleted (the command says so, on the status
    // line), but it can be changed.
    h.step(&json!({"click": {"chevron": "Tools"}})).unwrap();
    h.frames(3);
    row_menu(&mut h, "T1 20 mm Flat end mill", "cam.tool.delete");
    assert_eq!(data(&mut h)["tools"].as_array().map(Vec::len), Some(1));
    assert!(h.app.status.as_ref().is_some_and(|s| s.2 && s.0.contains("uses tool 1")), "{:?}", h.app.status);
    row_menu(&mut h, "T1 20 mm Flat end mill", "manufacture.edit");
    assert_eq!(open(&h), "tool");
    let form = tool_form(&mut h);
    assert_eq!((form.number, form.name.as_str(), form.diameter, form.flutes), (1, "20 mm Flat end mill", 20.0, 3));
    form.flutes = 4;
    form.name = "Rougher".into();
    press(&mut h, "OK");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let tool = data(&mut h)["tools"][0].clone();
    assert_eq!(
        (tool["name"].as_str(), tool["flutes"].as_u64(), tool["holder"]["stick_out"].as_f64(), tool["length_offset"].as_u64()),
        (Some("Rougher"), Some(4), Some(50.0), Some(1))
    );
    // Four teeth instead of three: the facing, which follows its tool, feeds a third faster. At
    // 0.05 mm a tooth that is a fifth of the speed in mm/min, raised because 7 mm of a 20 mm tool
    // thins the chip to 2 sqrt(0.35 x 0.65) of the feed per tooth.
    let rpm = 200_000.0 / (20.0 * std::f64::consts::PI);
    let made = h.app.run("cam.op.toolpath", json!({"id": "op-1"})).unwrap();
    let feed = 0.2 * rpm / (2.0 * (0.35f64 * 0.65).sqrt());
    assert!((made["numbers"]["feed"].as_f64().unwrap() - feed).abs() < 1e-9, "{}", made["numbers"]);

    // Delete on the rows: the facing, then its tool, then the setup. Each is one undo step.
    row_menu(&mut h, "Face 1 (T1)", "cam.op.delete");
    assert_eq!(data(&mut h)["setups"][0]["operations"], json!([]));
    row_menu(&mut h, "T1 Rougher", "cam.tool.delete");
    assert_eq!(data(&mut h)["tools"], json!([]));
    row_menu(&mut h, "Setup 1 (G55)", "cam.setup.delete");
    assert_eq!(data(&mut h)["setups"], json!([]));
    h.app.run("edit.undo", json!({})).unwrap();
    assert_eq!(data(&mut h)["setups"].as_array().map(Vec::len), Some(1));
}

#[test]
fn a_form_changes_only_what_it_shows() {
    let mut h = harness();
    holed(&mut h);
    add_tool(&mut h, "drill", 6.0);
    add_tool(&mut h, "flat_end_mill", 20.0);
    // A setup and operations made by a script, with parts the forms do not show: safe heights, a
    // facing's own heights, a drill's order, dwell and R plane, a tool's holder and second material.
    h.app.run("cam.setup.create", json!({"name": "Top", "material": "aluminium", "safe_heights": {"clearance": 40.0, "retract": 3.0}})).unwrap();
    h.app.run("cam.op.face", json!({"setup": "setup-1", "tool": 2, "face": {"bottom": -1.5, "clear": 4.0, "stepover": 12.0}})).unwrap();
    let drill = json!({
        "holes": [[20.0, -10.0], [20.0, 10.0]], "order": "as_given", "top": -1.0, "depth": 9.0, "depth_to": "full_diameter",
        "r_above": 2.0, "between": "clearance", "cycle": {"type": "drill", "dwell": 0.5}, "rpm": 2000.0
    });
    h.app.run("cam.op.drill", json!({"setup": "setup-1", "tool": 1, "drill": drill})).unwrap();
    let mut tool = data(&mut h)["tools"][0].clone();
    tool["holder"] = json!({"stick_out": 45.0, "segments": [{"length": 30.0, "lower_diameter": 20.0, "upper_diameter": 32.0}]});
    tool["cutting_data"]
        .as_array_mut()
        .unwrap()
        .push(json!({"material": "steel", "surface_speed": 80.0, "chip_load": 0.03, "plunge_factor": 0.4, "ramp_factor": 0.4}));
    tool["length_offset"] = json!(21);
    h.app.run("cam.tool.edit", json!({"number": 1, "tool": tool})).unwrap();
    let kept = data(&mut h);
    // Opened and left alone, each form gives back exactly what the design keeps.
    assert_eq!(ToolForm::edit(&h.app, 1).unwrap().params("mm"), json!({"number": 1, "tool": kept["tools"][0]}));
    let face = FaceForm::edit(&h.app, "op-1").unwrap();
    assert_eq!(
        face.params(),
        json!({"setup": "setup-1", "tool": 2, "face": {"top": null, "bottom": -1.5, "clear": 4.0, "stepover": 12.0, "pattern": "zig_zag"}})
    );
    let drilled = DrillForm::edit(&h.app, "op-2").unwrap();
    assert_eq!(drilled.params()["drill"], {
        let mut same = kept["setups"][0]["operations"][1]["operation"]["drill"].clone();
        same.as_object_mut().unwrap().remove("feed");
        same
    });
    let setup = SetupForm::edit(&h.app, "setup-1").unwrap().params();
    assert_eq!((setup["id"].as_str(), setup["name"].as_str(), setup.get("material")), (Some("setup-1"), Some("Top"), None));
    assert_eq!((setup["stock"].clone(), setup["wcs"].clone()), (kept["setups"][0]["stock"].clone(), kept["setups"][0]["wcs"].clone()));
    // The safe heights it shows are the setup's own as kept; the bodies it does not show are not given.
    assert_eq!(setup["safe_heights"], kept["setups"][0]["safe_heights"]);
    assert!(setup.get("model_bodies").is_none());

    // The drill operation's form keeps its two holes and changes its depth and cycle.
    h.frames(3);
    row_menu(&mut h, "Drill 2 (T1)", "manufacture.edit");
    assert_eq!(open(&h), "drill");
    form_tab(&mut h, "geometry");
    assert!(h.widget("2, as made").is_some());
    form_tab(&mut h, "heights");
    assert!(h.widget(tr("manufacture.drill_depth_point")).is_some());
    let form = drill_form(&mut h);
    assert_eq!((form.depth, form.typed_depth, form.rpm, form.typed_rpm, form.typed_feed), (9.0, true, 2000.0, true, false));
    form.depth = 11.0;
    form.cycle = 1;
    (form.peck, form.typed_peck) = (3.0, true);
    press(&mut h, "OK");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let after = data(&mut h)["setups"][0]["operations"][1]["operation"]["drill"].clone();
    assert_eq!((after["depth"].as_f64(), after["cycle"].clone()), (Some(11.0), json!({"type": "peck", "peck": 3.0})));
    for key in ["holes", "order", "top", "depth_to", "r_above", "between", "rpm"] {
        assert_eq!(after[key], drill[key], "{key} is as the script made it");
    }
    // The setup's safe heights are still the script's after its form changed its name.
    h.step(&json!({"click": {"browser": "Top (G54)"}, "double": true})).unwrap();
    h.frames(3);
    setup_form(&mut h).name = "Top side".into();
    press(&mut h, "OK");
    let setup = data(&mut h)["setups"][0].clone();
    assert_eq!((setup["name"].as_str(), setup["safe_heights"].clone()), (Some("Top side"), json!({"clearance": 40.0, "retract": 3.0})));

    // What a form can't show, it does not open: a fixed stock box, a hand-made toolpath. The
    // status line says why.
    h.app
        .run(
            "cam.setup.create",
            json!({"name": "Bar", "stock": {"kind": "fixed_box", "size": [80, 50, 25], "anchor": {"x": "center", "y": "center", "z": "min"}}}),
        )
        .unwrap();
    assert_eq!(SetupForm::edit(&h.app, "setup-2").err().as_deref(), Some(tr("manufacture.edit_unsupported_setup")));
    edit(&mut h.app, &Target::Setup("setup-2".into()));
    assert_eq!((open(&h), h.app.status.as_ref().map(|s| (s.0.as_str(), s.2))), ("none", Some((tr("manufacture.edit_unsupported_setup"), true))));
    let path = json!({"start": [0.0, 0.0, 50.0], "moves": [{"kind": "rapid", "to": [0.0, 0.0, 5.0]}]});
    h.app.run("cam.op.manual", json!({"setup": "setup-1", "tool": 1, "toolpath": path})).unwrap();
    edit(&mut h.app, &Target::Operation("op-3".into()));
    assert_eq!((open(&h), h.app.status.as_ref().map(|s| s.0.as_str())), ("none", Some(tr("manufacture.edit_unsupported_operation"))));
    edit(&mut h.app, &Target::Operation("op-9".into()));
    assert!(h.app.status.as_ref().is_some_and(|s| s.0.contains("no operation 'op-9'")));
    edit(&mut h.app, &Target::Tool(9));
    assert!(h.app.status.as_ref().is_some_and(|s| s.0.contains("no tool 9")));
}

#[test]
fn tools_go_out_to_a_library_file_and_back_in() {
    let mut h = harness();
    for id in ["cam.library.import", "cam.library.export"] {
        assert_eq!(crate::workspace::destination(solidcraft_engine::find_command(id).unwrap()), Some(("MANUFACTURE", "MANAGE")), "{id}");
    }
    let status = |h: &Harness| h.app.status.as_ref().map(|s| (s.0.clone(), s.2));
    // Nothing to export yet: said, and no file is asked for.
    h.app.start("cam.library.export");
    h.frames(3);
    assert_eq!(status(&h), Some((tr("manufacture.library_no_tools").to_string(), true)));
    // Two tools go out to the file the save prompt names.
    add_tool(&mut h, "flat_end_mill", 10.0);
    add_tool(&mut h, "drill", 6.0);
    h.app.start("cam.library.export");
    h.frames(5);
    let file = h.dir.join(file_name(&format!("{} tools", h.app.session.doc.name), "tools", "json"));
    let path = file.to_string_lossy().to_string();
    assert!(file.exists(), "{path}: {:?}", h.app.status);
    assert_eq!(status(&h), Some((solidcraft_ui_text::format("manufacture.library_exported", &[("tools", "2"), ("path", &path)]), false)));

    // Into a design without them: both are new and ticked, and Import copies them.
    for number in [1, 2] {
        h.app.run("cam.tool.delete", json!({"number": number})).unwrap();
    }
    h.app.start("cam.library.import");
    h.frames(3);
    assert_eq!(open(&h), "import");
    assert!(h.widget(tr("manufacture.library_choose")).is_some());
    import_form(&mut h).path = path.clone();
    h.frames(3);
    let form = import_form(&mut h);
    assert_eq!((form.library().map(|l| l.tools.len()), form.picked.iter().copied().collect::<Vec<_>>()), (Some(2), vec![0, 1]));
    assert_eq!(form.params(), json!({"path": path, "places": [0, 1], "replace": false}));
    assert!(h.widget("T1 10 mm Flat end mill, Ø10.00 mm: new").is_some() && h.widget("T2 6 mm Drill, Ø6.00 mm: new").is_some());
    press(&mut h, "Import");
    assert_eq!((open(&h), data(&mut h)["tools"].as_array().map(Vec::len)), ("none", Some(2)));
    assert_eq!(status(&h), Some((solidcraft_ui_text::format("manufacture.library_imported", &[("added", "2"), ("updated", "0")]), false)));

    // Again: both are in the design as they are in the file, so there is nothing to import.
    h.app.start("cam.library.import");
    import_form(&mut h).path = path.clone();
    h.frames(3);
    assert!(import_form(&mut h).picked.is_empty());
    assert!(h.widget("T1 10 mm Flat end mill, Ø10.00 mm: already in the design").is_some());
    press(&mut h, "Import");
    assert_eq!(open(&h), "import", "Import does nothing with nothing ticked");
    press(&mut h, "Cancel");

    // The design's drill changed since: it differs, and is only updated when ticked by hand.
    let mut drill = data(&mut h)["tools"][1].clone();
    drill["flutes"] = json!(3);
    h.app.run("cam.tool.edit", json!({"number": 2, "tool": drill})).unwrap();
    h.app.start("cam.library.import");
    import_form(&mut h).path = path.clone();
    h.frames(3);
    let form = import_form(&mut h);
    assert_eq!(form.params(), json!({"path": path, "places": [], "replace": false}));
    assert!(h.widget(&format!("T2 6 mm Drill, Ø6.00 mm: {}", tr("manufacture.library_differs"))).is_some());
    import_form(&mut h).picked.insert(1);
    assert_eq!(import_form(&mut h).params(), json!({"path": path, "places": [1], "replace": true}));
    press(&mut h, "Import");
    assert_eq!((open(&h), data(&mut h)["tools"][1]["flutes"].as_u64()), ("none", Some(2)));
    assert_eq!(status(&h), Some((solidcraft_ui_text::format("manufacture.library_imported", &[("added", "0"), ("updated", "1")]), false)));

    // A file that is no tool library: the reason, in the form. Browse takes the file the system's
    // prompt gives.
    h.app.start("cam.library.import");
    import_form(&mut h).path = "notes.txt".into();
    h.frames(3);
    let why = import_form(&mut h).listed.trouble().unwrap_or_default().to_string();
    assert!(why.contains("a tool library is a .json file"), "{why:?}");
    assert!(h.widget(&shown(&why)).is_some());
    let slot = crate::picker_test_support::Slot::default();
    crate::picker_test_support::open(&mut h.app, &slot);
    press(&mut h, tr("manufacture.library_browse"));
    *slot.borrow_mut() = Some(Some(path.clone()));
    h.frames(5);
    assert_eq!((open(&h), import_form(&mut h).path.clone()), ("import", path));
    assert_eq!(
        (file_name("Bracket v2 tools", "tools", "json"), file_name(" / ", "tools", "json")),
        ("Bracket-v2-tools.json".to_string(), "tools.json".to_string())
    );
}

#[test]
fn contour_cuts_round_the_part_and_keeps_only_what_is_typed() {
    use std::f64::consts::PI;
    let mut h = harness();
    // Nothing to cut round or with: the form says what to make first.
    ribbon(&mut h, "cam.op.contour");
    assert_eq!(open(&h), "contour");
    assert!(h.widget(tr("manufacture.no_setup")).is_some());
    press(&mut h, "Cancel");
    block(&mut h);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.contour");
    assert!(h.widget(tr("manufacture.no_tool_for_contour")).is_some());
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"].clone()), ("contour", json!([])));
    press(&mut h, "Cancel");
    add_tool(&mut h, "drill", 6.0);
    ribbon(&mut h, "cam.op.contour");
    // A drill is not made for walls. With nothing else the form has it, and says so.
    assert!(h.widget(tr("manufacture.no_tool_for_contour")).is_none());
    let warnings = contour_form(&mut h).worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
    assert!(warnings.iter().any(|warning| warning.text.contains("is a drill, not made to cut along a wall")), "{warnings:?}");
    press(&mut h, "Cancel");

    // With the 20 mm end mill (T2) the form shows what the engine works out, nothing typed: down
    // to the block's bottom (Z -21 under 1 mm of stock), in steps of at most half the tool, at
    // the speed and feed of the tool's data for a cut as wide as the tool.
    add_mill(&mut h, true);
    ribbon(&mut h, "cam.op.contour");
    let rpm = 200_000.0 / (20.0 * PI);
    let form = contour_form(&mut h);
    assert_eq!((form.heights.bottom_z(), form.stepdown, form.typed_stepdown, form.leave, form.direction), (None, 10.0, false, 0.0, 0));
    // On to the wall by an arc of a tenth of the tool, and no tabs.
    assert_eq!((form.lead, form.typed_lead, form.tabs), (2.0, false, 0));
    assert!(form.rpm == 3183.0 && (form.feed - 0.2 * rpm).abs() < 1e-9, "{} rev/min, {} mm/min", form.rpm, form.feed);
    assert!(h.widget("3 × 7.00 mm").is_some(), "21 mm in three levels of 7");
    // 57 mm of plunging at half the feed and three rounds of 201 + 22 pi at the feed: 87.1 s.
    assert!(h.widget("1:27").is_some());
    assert!(h.widget(tr("manufacture.contour_loose")).is_some() && h.widget(tr("manufacture.preview_note")).is_some());
    assert!(!on_any_tab(&mut h, tr("manufacture.contour_tabs_note")) && !on_any_tab(&mut h, tr("manufacture.contour_tab_width")));
    // Drawn before it exists: a rapid down to the retract height and one back up at the end,
    // and at each of the three levels a plunge, the way in, the arc on to the wall in six
    // pieces, five straight runs (the side it starts on is in two), four corners of thirteen
    // pieces each, the arc off the wall in six and a rapid up; and between levels a hop back to
    // where it goes down.
    let drawn = scene::counts(&h.app);
    assert_eq!(drawn, (12, 15, 2 + 3 * (1 + 1 + 6 + 5 + 4 * 13 + 6 + 1) + 2));
    assert_eq!(data(&mut h)["setups"][0]["operations"], json!([]));
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    // Nothing was typed, so only the direction is kept: the contour goes on following the model
    // and its tool.
    assert_eq!(
        data(&mut h)["setups"][0]["operations"][0]["operation"],
        json!({"kind": "contour", "contour": {"top": null, "bottom": null, "stepdown": null, "leave": null, "direction": "climb", "clear": null, "rpm": null, "feed": null, "lead": null, "tabs": null, "passes": null, "stepover": null, "side": "outside", "openings": [], "ramp_angle": null}})
    );
    assert_eq!(scene::counts(&h.app), drawn, "the operation's own toolpath, where the preview was");
    let made = h.app.run("cam.op.toolpath", json!({"id": "op-1"})).unwrap();
    assert_eq!(made["numbers"]["levels"], json!([-7.0, -14.0, -21.0]));
    h.frames(3);
    h.step(&json!({"click": {"browser": "Contour 1 (T2)"}})).unwrap_or_else(|e| panic!("its row in the Browser: {e}"));

    // What is typed is kept: 10 mm short of the bottom (its bottom height from Z, kept as the contour's own Z, decision
    // 0073), 4 mm steps, half a millimetre left on the wall, the other way round.
    ribbon(&mut h, "cam.op.contour");
    let form = contour_form(&mut h);
    form.heights.set("bottom", "z", -11.0);
    (form.stepdown, form.typed_stepdown) = (4.0, true);
    form.leave = 0.5;
    form.direction = 1;
    // Two tabs, and a bigger arc on to the wall: the tabs' width and height appear, 6 and 2
    // until typed, and the note says what holds the part.
    (form.lead, form.typed_lead, form.tabs) = (5.0, true, 2);
    h.frames(3);
    assert!(h.widget("3 × 3.67 mm").is_some(), "11 mm in three levels");
    // The form no longer warns that the part is loose. (The Browser's row of the first contour, which has no tabs, still
    // does: its words are that row's description, decision 0066.)
    let loose = contour_form(&mut h).worked.get().is_some_and(|(_, preview)| preview.warnings.iter().any(|w| matches!(w.about, About::Holding)));
    assert!(h.widget(tr("manufacture.contour_tabs_note")).is_some() && !loose);
    assert!(h.widget(tr("manufacture.contour_tab_width")).is_some() && h.widget(tr("manufacture.contour_tab_height")).is_some());
    let form = contour_form(&mut h);
    assert_eq!((form.tab_width, form.tab_height, form.worked.trouble()), (6.0, 2.0, None));
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][1]["operation"]["contour"].clone();
    assert_eq!(
        (kept["bottom"].as_f64(), kept["stepdown"].as_f64(), kept["leave"].as_f64(), kept["direction"].as_str(), kept["rpm"].clone()),
        (Some(-11.0), Some(4.0), Some(0.5), Some("conventional"), Value::Null)
    );
    // The tabs are kept as a number of them: their size stays the engine's own until typed.
    assert_eq!((kept["lead"].as_f64(), kept["tabs"].clone()), (Some(5.0), json!({"count": 2, "width": null, "height": null})));
    assert_eq!(h.app.run("cam.op.toolpath", json!({"id": "op-2"})).unwrap()["numbers"]["tab_top"], json!(-9.0));
    // Opened again, the form shows them; with the tabs taken away it keeps none.
    let mut form = ContourForm::edit(&h.app, "op-2").unwrap();
    assert_eq!((form.lead, form.typed_lead, form.tabs, form.tab_width, form.typed_tab_width), (5.0, true, 2, 6.0, false));
    assert_eq!(form.params()["contour"]["tabs"], json!({"count": 2}));
    (form.tab_height, form.typed_tab_height) = (1.5, true);
    assert_eq!(form.params()["contour"]["tabs"], json!({"count": 2, "height": 1.5}));
    form.tabs = 0;
    assert_eq!(form.params()["contour"].get("tabs"), None);
    let made = h.app.run("cam.op.toolpath", json!({"id": "op-2"})).unwrap();
    assert_eq!((made["numbers"]["levels"].as_array().map(Vec::len), made["numbers"]["offset"].as_f64()), (Some(3), Some(10.5)));
}

#[test]
fn contour_says_why_it_would_cut_into_the_part_and_its_form_changes_only_what_it_shows() {
    let mut h = harness();
    // A 20 x 20 foot under a 40 x 40 cap: round the foot's outline the tool would cut the cap.
    h.app.run("solid.box", json!({"length": 20, "width": 20, "height": 10, "corner": [10, 10, 0], "body_name": "Part"})).unwrap();
    h.app.run("solid.box", json!({"length": 40, "width": 40, "height": 10, "corner": [0, 0, 10], "operation": "join", "targets": ["Part"]})).unwrap();
    add_mill(&mut h, true);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.contour");
    let form = contour_form(&mut h);
    let why = form.worked.trouble().unwrap_or_default().to_string();
    assert!(why.contains("wider above the contour's bottom") && !why.starts_with("operation"), "{why:?}");
    // Its bottom is its own until a Z is chosen for it on the Heights tab (decision 0073).
    assert_eq!(form.heights.bottom_z(), None);
    assert!(h.widget(&shown(&why)).is_some());
    assert_eq!(scene::counts(&h.app).2, 0, "no toolpath to draw");
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"].clone()), ("contour", json!([])));
    // Down to the cap's bottom only (Z -11), the outline is the cap's and the contour is made.
    contour_form(&mut h).heights.set("bottom", "z", -11.0);
    h.frames(3);
    assert!(contour_form(&mut h).worked.trouble().is_none() && scene::counts(&h.app).2 > 0);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    assert_eq!(data(&mut h)["setups"][0]["operations"][0]["operation"]["contour"]["bottom"], json!(-11.0));

    // A contour made by a script, with parts the form does not show (its top, its clearance):
    // opened and left alone, the form gives back what the design keeps.
    h.app
        .run("cam.op.contour", json!({"setup": "setup-1", "tool": 1, "contour": {"top": -1.0, "bottom": -11.0, "clear": 4.0, "stepdown": 5.0}}))
        .unwrap();
    let form = ContourForm::edit(&h.app, "op-2").unwrap();
    assert_eq!(
        form.params(),
        json!({"setup": "setup-1", "tool": 1, "contour": {"top": -1.0, "bottom": -11.0, "stepdown": 5.0, "direction": "climb", "clear": 4.0, "side": "outside", "openings": [], "ramp_angle": null}})
    );
    assert!(ContourForm::edit(&h.app, "op-9").is_err());
    // Its row's Edit opens the form on what it keeps; a change is one edit of the operation.
    h.frames(3);
    row_menu(&mut h, "Contour 2 (T1)", "manufacture.edit");
    assert_eq!(open(&h), "contour");
    assert!(h.widget("Contour 2").is_some() && h.widget("OK").is_some() && h.widget("Create").is_none());
    assert!(h.widget(tr("manufacture.preview_note_edit")).is_some());
    let form = contour_form(&mut h);
    assert_eq!((form.heights.bottom_z(), form.stepdown, form.typed_stepdown, form.typed_rpm), (Some(-11.0), 5.0, true, false));
    form.leave = 0.2;
    press(&mut h, "OK");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][1].clone();
    assert_eq!((kept["id"].as_str(), kept["name"].as_str(), kept["tool"].as_u64()), (Some("op-2"), Some("Contour 2"), Some(1)));
    assert_eq!(
        kept["operation"]["contour"],
        json!({"top": -1.0, "bottom": -11.0, "stepdown": 5.0, "leave": 0.2, "direction": "climb", "clear": 4.0, "rpm": null, "feed": null, "lead": null, "tabs": null, "passes": null, "stepover": null, "side": "outside", "openings": [], "ramp_angle": null})
    );
    // A double click on the row opens the same form.
    h.step(&json!({"click": {"browser": "Contour 1 (T1)"}, "double": true})).unwrap();
    h.frames(3);
    assert_eq!(open(&h), "contour");
    press(&mut h, "Cancel");
}

/// A 100 x 80 x 20 plate with a pocket 60 x 40, 6 deep, in the middle of its top, and a round
/// one of 16, 4 deep, near a corner.
fn pocketed_plate(h: &mut Harness) {
    h.app.run("solid.box", json!({"length": 100, "width": 80, "height": 20, "corner": [0, 0, 0], "body_name": "Plate"})).unwrap();
    h.app
        .run("solid.box", json!({"length": 60, "width": 40, "height": 6, "corner": [20, 20, 14], "operation": "cut", "targets": ["Plate"]}))
        .unwrap();
    h.app.run("solid.cylinder", json!({"diameter": 16, "height": 10, "base": [10, 70, 16], "operation": "cut", "targets": ["Plate"]})).unwrap();
}

#[test]
fn pocket_offers_the_pockets_found_and_the_widest_tool_that_fits() {
    let mut h = harness();
    // No pockets to find in a plain block: the form says what a pocket is.
    block(&mut h);
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.pocket");
    assert_eq!(open(&h), "pocket");
    assert!(h.widget(tr("manufacture.pocket_none")).is_some());
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"].clone()), ("pocket", json!([])));
    press(&mut h, "Cancel");

    // The plate's two pockets, the larger first. T1 is the 10 mm end mill, T2 a 20 mm one.
    let mut h = harness();
    pocketed_plate(&mut h);
    add_tool(&mut h, "flat_end_mill", 10.0);
    add_tool(&mut h, "flat_end_mill", 20.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.pocket");
    let form = pocket_form(&mut h);
    let found: Vec<(f64, [f64; 2])> = form.pockets().iter().map(|p| (p.floor, p.size)).collect();
    assert_eq!(found, vec![(-7.0, [60.0, 40.0]), (-5.0, [16.0, 16.0])]);
    // Both at once, to begin with: the widest tool that passes everywhere in both is the 10 mm
    // one (the round pocket is 16 across), and both are previewed. Their levels and rings are
    // each pocket's own, so the form gives none.
    assert_eq!((form.pocket, form.picked().len(), form.tool, form.picked_tool, form.stepover, form.stepdown), (0, 2, 0, false, 4.0, 5.0));
    assert_eq!(form.params()["pocket"]["pockets"].as_array().map(Vec::len), Some(2));
    form_tab(&mut h, "geometry");
    assert!(h.widget("All 2 pockets").is_some() && h.widget(tr("manufacture.pocket_rings")).is_none());
    assert!(!pocket_form(&mut h).tool_too_wide() && scene::counts(&h.app).2 > 0 && h.widget(tr("manufacture.preview_note")).is_some());
    let both = scene::counts(&h.app).2;
    // The big one alone: the 20 mm tool fits and is the widest that does. Its centre's 40 x 20
    // and one ring 8 in; 7 mm deep in one level of at most 10.
    pocket_form(&mut h).pocket = 1;
    h.frames(3);
    let form = pocket_form(&mut h);
    assert_eq!((form.picked().len(), form.tool, form.picked_tool, form.stepover, form.stepdown), (1, 1, false, 8.0, 10.0));
    assert!(h.widget("60.00 × 40.00 × 6.00 mm").is_some(), "the pocket by its size and its depth below the part's top");
    assert!(h.widget("1 × 7.00 mm").is_some() && !pocket_form(&mut h).tool_too_wide());
    assert!(scene::counts(&h.app).2 > 0 && scene::counts(&h.app).2 < both);
    // The round one: only the 10 mm tool fits it. 5 mm deep under the stock's top, one level;
    // the centre's circle of radius 3 is the one ring.
    pocket_form(&mut h).pocket = 2;
    h.frames(3);
    let form = pocket_form(&mut h);
    assert_eq!((form.tool, form.stepover, form.stepdown), (0, 4.0, 5.0));
    assert!(h.widget("1 × 5.00 mm").is_some(), "one level of 5");
    // A tool picked by hand stays picked; one too wide for the pocket is pointed out and the
    // engine says how wide the pocket is.
    let form = pocket_form(&mut h);
    (form.tool, form.picked_tool) = (1, true);
    h.frames(3);
    let form = pocket_form(&mut h);
    assert!(form.tool_too_wide());
    let why = form.worked.trouble().unwrap_or_default().to_string();
    assert!(why.contains("does not fit") && why.contains("16.0"), "{why:?}");
    assert!(h.widget(tr("manufacture.pocket_tool_wide")).is_some() && h.widget(&shown(&why)).is_some());
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"].clone()), ("pocket", json!([])));
    // The 10 mm tool in the big pocket, by hand: four rings in two levels of 3.5.
    let form = pocket_form(&mut h);
    (form.pocket, form.tool) = (1, 0);
    h.frames(3);
    assert!(h.widget("2 × 3.50 mm").is_some() && h.widget("4").is_some());
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    // Only the pocket's point and the direction are kept: the rest follows the tool.
    let kept = data(&mut h)["setups"][0]["operations"][0].clone();
    assert_eq!((kept["name"].as_str(), kept["tool"].as_u64(), kept["operation"]["kind"].as_str()), (Some("Pocket 1"), Some(1), Some("pocket")));
    let pocket = &kept["operation"]["pocket"];
    assert_eq!(
        (pocket["pockets"].as_array().map(Vec::len), pocket["direction"].as_str(), pocket["stepover"].clone(), pocket["stepdown"].clone()),
        (Some(1), Some("climb"), Value::Null, Value::Null)
    );
    let made = h.app.run("cam.op.toolpath", json!({"id": "op-1"})).unwrap();
    assert_eq!((made["numbers"]["rings"].clone(), made["numbers"]["levels"].clone()), (json!([4]), json!([[-3.5, -7.0]])));

    // Its row's Edit opens the form on the pocket it has; a change is one edit of the operation.
    h.frames(3);
    row_menu(&mut h, "Pocket 1 (T1)", "manufacture.edit");
    assert_eq!(open(&h), "pocket");
    assert!(h.widget("1, as made").is_some() && h.widget("OK").is_some() && h.widget("Create").is_none());
    let form = pocket_form(&mut h);
    assert_eq!((form.tool, form.picked_tool, form.typed_stepover), (0, true, false));
    (form.stepover, form.typed_stepover) = (5.0, true);
    form.leave = 0.25;
    form.direction = 1;
    press(&mut h, "OK");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let after = data(&mut h)["setups"][0]["operations"][0]["operation"]["pocket"].clone();
    assert_eq!(
        (after["pockets"].clone(), after["stepover"].as_f64(), after["leave"].as_f64(), after["direction"].as_str()),
        (pocket["pockets"].clone(), Some(5.0), Some(0.25), Some("conventional"))
    );
    assert!(PocketForm::edit(&h.app, "op-9").is_err());
    // Left at its defaults, the form makes one operation of both pockets with the tool that
    // suits both: Create is all it takes.
    ribbon(&mut h, "cam.op.pocket");
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][1].clone();
    assert_eq!((kept["tool"].as_u64(), kept["operation"]["pocket"]["pockets"].as_array().map(Vec::len)), (Some(1), Some(2)));
    let made = h.app.run("cam.op.toolpath", json!({"id": "op-2"})).unwrap();
    assert_eq!(made["numbers"]["levels"], json!([[-3.5, -7.0], [-5.0]]));
    // One pocket found is offered as it is, with no "all".
    let mut h = harness();
    h.app.run("solid.box", json!({"length": 100, "width": 80, "height": 20, "corner": [0, 0, 0], "body_name": "Plate"})).unwrap();
    h.app
        .run("solid.box", json!({"length": 60, "width": 40, "height": 6, "corner": [20, 20, 14], "operation": "cut", "targets": ["Plate"]}))
        .unwrap();
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.pocket");
    let form = pocket_form(&mut h);
    assert_eq!((form.pocket, form.picked().len(), form.pockets().len()), (0, 1, 1));
    form_tab(&mut h, "geometry");
    assert!(h.widget("60.00 × 40.00 × 6.00 mm").is_some() && h.widget("2 × 3.50 mm").is_some());
}

#[test]
fn simulate_draws_the_stock_as_it_is_left_and_says_what_it_found() {
    let mut h = harness();
    // Nothing to simulate yet: the window says what to make first.
    ribbon(&mut h, "cam.simulate");
    assert_eq!(open(&h), "simulate");
    assert!(h.widget(tr("manufacture.no_setup")).is_some());
    press(&mut h, "Close");
    assert_eq!(open(&h), "none");

    // The plate with its two pockets, faced with the 20 mm tool (T2) and the big pocket cut
    // with the 10 mm one (T1).
    pocketed_plate(&mut h);
    add_tool(&mut h, "flat_end_mill", 10.0);
    add_tool(&mut h, "flat_end_mill", 20.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    h.app.run("cam.op.face", json!({"setup": "setup-1", "tool": 2})).unwrap();
    h.app.run("cam.op.pocket", json!({"setup": "setup-1", "tool": 1, "pocket": {"pockets": [[0, 0]]}})).unwrap();
    h.frames(3);
    assert_eq!((scene::counts(&h.app).0, scene::stock_triangles(&h.app)), (12, 0), "the stock's box, and no simulated stock");
    ribbon(&mut h, "cam.simulate");
    let simulated = simulate_form(&mut h).simulated().expect("a simulation");
    assert_eq!((simulated.stock.gouge_count, simulated.stock.rapid_hit_count, simulated.operations.len()), (0, 0, 2));
    // The stock is 102 x 82 x 21: 175.64 cm3. Facing takes the 1 mm on top, 8.36 cm3.
    assert!(h.widget("175.64 cm³").is_some() && h.widget("8.36 cm³").is_some());
    assert!(h.widget("Face 1").is_some() && h.widget("Pocket 2").is_some());
    assert!(h.widget(tr("manufacture.sim_no_gouge")).is_some() && h.widget(tr("manufacture.sim_no_rapid")).is_some());
    assert!(h.widget(tr("manufacture.sim_no_body")).is_some());
    assert!(h.widget(tr("manufacture.sim_note")).is_some(), "a check, not a proof");
    // On the model: the stock as it is left, in place of its box (whose edges stay) and of the
    // toolpaths that left it so.
    assert_eq!(scene::counts(&h.app), (0, 15, 0));
    assert!(scene::stock_triangles(&h.app) > 100_000, "{}", scene::stock_triangles(&h.app));
    // The surface is a hair above the plate's top (model Z 20) and the pocket's floor (Z 14),
    // and it comes down on the open side of the pocket's walls, where the model's own faces
    // can't hide it: every piece of it that goes below the top lies wholly over the pocket's
    // opening (X 20 to 80, Y 20 to 60), none of it behind a wall. The millimetre of stock still
    // standing all round the plate has its sides too, outside the plate's own walls and down
    // to the stock's bottom (Z 0).
    let surface = scene::stock_surface(&h.app);
    let low: Vec<_> = surface.iter().filter(|triangle| triangle.iter().any(|v| v[2] < 19.9)).collect();
    assert!(low.len() > 50_000, "{}", low.len());
    let over_pocket = |v: &[f32; 3]| (20.0..=80.0).contains(&v[0]) && (20.0..=60.0).contains(&v[1]);
    let beside_plate = |v: &[f32; 3]| !(0.0..=100.0).contains(&v[0]) || !(0.0..=80.0).contains(&v[1]);
    let sides = low.iter().filter(|triangle| triangle.iter().all(beside_plate)).count();
    let behind = low.iter().filter(|triangle| !triangle.iter().all(over_pocket) && !triangle.iter().all(beside_plate)).count();
    assert!(behind == 0 && sides > 1_000, "{behind} behind a wall and {sides} at the stock's sides, of {}", low.len());
    let heights = |from: f32, to: f32| surface.iter().flatten().filter(|v| v[2] > from && v[2] < to).count();
    assert!(heights(20.0, 20.04) > 100_000 && heights(14.0, 14.04) > 100_000 && heights(14.04, 20.0) == 0 && heights(20.04, 30.0) == 0);
    assert!(heights(-0.01, 0.04) > 1_000 && heights(0.04, 14.0) == 0, "the sides reach the stock's bottom");
    press(&mut h, "Close");
    assert_eq!((open(&h), scene::counts(&h.app).0, scene::stock_triangles(&h.app)), ("none", 12, 0));

    // A toolpath made by hand that goes 9 mm into the plate and then rapids through the stock:
    // the window says how many moves, how deep and in which operation.
    let at = |x: f64, y: f64, z: f64| json!([x, y, z]);
    let path = json!({"start": at(-30.0, -30.0, 25.0), "moves": [
        {"kind": "tool_change", "tool": 1},
        {"kind": "spindle", "rpm": 4000.0, "direction": "clockwise"},
        {"kind": "rapid", "to": at(-30.0, -30.0, 5.0)},
        {"kind": "linear", "to": at(-30.0, -30.0, -10.0), "feed": 200.0},
        {"kind": "linear", "to": at(30.0, -30.0, -10.0), "feed": 400.0},
        {"kind": "rapid", "to": at(30.0, -30.0, 5.0)},
        {"kind": "rapid", "to": at(30.0, 30.0, 5.0)},
        {"kind": "rapid", "to": at(30.0, 30.0, -4.0)},
        {"kind": "rapid", "to": at(30.0, 30.0, 25.0)},
        {"kind": "spindle_stop"}
    ]});
    h.app.run("cam.op.manual", json!({"setup": "setup-1", "tool": 1, "toolpath": path, "name": "By hand"})).unwrap();
    ribbon(&mut h, "cam.simulate");
    let simulated = simulate_form(&mut h).simulated().expect("a simulation");
    assert_eq!((simulated.stock.gouge_count, simulated.stock.rapid_hit_count), (2, 2));
    let gouges = solidcraft_ui_text::format("manufacture.sim_gouges", &[("count", "2"), ("depth", "9.00 mm"), ("operation", "By hand")]);
    let rapids = solidcraft_ui_text::format("manufacture.sim_rapids", &[("count", "2"), ("depth", "3.00 mm"), ("operation", "By hand")]);
    assert!(h.widget(&gouges).is_some() && h.widget(&rapids).is_some(), "{gouges} / {rapids}");
    assert!(h.widget(tr("manufacture.sim_no_gouge")).is_none());
    press(&mut h, "Close");
}

#[test]
fn drill_shows_the_heights_a_tap_is_kept_to_and_warns_of_a_hole_that_is_not_its_own() {
    // A hole of 5 (drilled for M6), 12 deep in the block (its top at Z -1); a 5 mm drill (T1), and taps of 6 x 1
    // (T2) and 10 x 1.5 (T3).
    let mut h = harness();
    block(&mut h);
    h.app.run("solid.cylinder", json!({"diameter": 5, "height": 12, "base": [30, 20, 8], "operation": "cut"})).unwrap();
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    add_tool(&mut h, "drill", 5.0);
    for (diameter, pitch) in [(6.0, 1.0), (10.0, 1.5)] {
        let mut tool = ToolForm::new(&h.app);
        tool.kind = KINDS.iter().position(|k| k.0 == "tap").unwrap();
        (tool.diameter, tool.pitch, tool.flute_length, tool.overall_length) = (diameter, pitch, 25.0, 80.0);
        (tool.flutes, tool.tip_angle) = (tool.usual_flutes(), tool.usual_tip_angle());
        assert!(tool.accept(&mut h.app).is_none(), "{:?}", h.app.status);
    }
    ribbon(&mut h, "cam.op.drill");
    let pick = |h: &mut Harness, tool: usize| {
        let form = drill_form(h);
        (form.tool, form.picked_tool) = (tool, true);
        h.frames(3);
    };
    let bottom = |h: &mut Harness| drill_form(h).worked.get().and_then(|(_, preview)| preview.numbers["bottom"].as_f64()).unwrap();
    pick(&mut h, 1);
    assert_eq!(bottom(&mut h), -12.0, "a pitch short of the hole's bottom");
    // With the drill the bottom is set to the model's own. A tap is kept to it as well, and shows it.
    pick(&mut h, 0);
    drill_form(&mut h).heights.set("bottom", "model_bottom", 0.0);
    h.frames(3);
    pick(&mut h, 1);
    form_tab(&mut h, "heights");
    assert_eq!(
        (bottom(&mut h), h.widget(tr("manufacture.height_bottom")).is_some()),
        (-21.0, true),
        "Z of the tap's tip, and whether the form shows why"
    );
    // That height is how deep it goes, in place of the depth. The tap goes past the end of its hole, which the
    // simulation can't show: it is said with any tab, and a click on it opens Heights.
    let past = "it can hit the bottom and break";
    let said = |h: &mut Harness, words: &str| {
        let warnings = drill_form(h).worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        let text = warnings.iter().find(|w| w.text.contains(words)).map(|w| shown(&w.text));
        assert!(text.iter().all(|text| h.widget(text).is_some()), "{text:?} is not shown");
        text
    };
    assert!(h.widget(tr("manufacture.depth_replaced")).is_some() && h.widget(tr("manufacture.drill_depth")).is_none());
    form_tab(&mut h, "geometry");
    let text = said(&mut h, past).unwrap();
    press(&mut h, &text);
    assert!(h.widget(tr("manufacture.height_bottom")).is_some());
    // A drill may go past the end of a hole the model has: the simulation shows what it cuts.
    pick(&mut h, 0);
    assert_eq!(said(&mut h, past), None);
    pick(&mut h, 1);
    drill_form(&mut h).heights.set("bottom", "feature", 0.0);
    h.frames(3);
    assert!(
        said(&mut h, past).is_none() && h.widget(tr("manufacture.depth_replaced")).is_none() && h.widget(tr("manufacture.drill_depth")).is_some()
    );
    // A depth typed is looked at as well: to the bottom, 12 down, and just short of it.
    for (depth, at_bottom) in [(12.0, true), (11.9, false), (12.5, true)] {
        (drill_form(&mut h).depth, drill_form(&mut h).typed_depth) = (depth, true);
        h.frames(3);
        assert_eq!(said(&mut h, past).is_some(), at_bottom, "{depth}");
    }
    drill_form(&mut h).typed_depth = false;
    h.frames(3);
    // The M6 tap is for that hole, and the M10 tap is not: that is said with any tab, and a click on it opens Tool.
    form_tab(&mut h, "geometry");
    assert_eq!(said(&mut h, "not the size for"), None);
    pick(&mut h, 2);
    let text = said(&mut h, "not the size for").unwrap();
    press(&mut h, &text);
    assert!(h.widget(tr("manufacture.field_tool")).is_some());
}

#[test]
fn drill_taps_with_a_tap_at_its_pitch_and_a_speed_only() {
    let mut h = harness();
    holed(&mut h);
    // T1 a 6 mm drill, T2 a tap of 7 with Add Tool's 1 mm pitch.
    add_tool(&mut h, "drill", 6.0);
    add_tool(&mut h, "tap", 7.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.drill");
    // The holes of 6 get the drill: a tap is never picked for a hole's width.
    let form = drill_form(&mut h);
    assert_eq!((form.group, form.tool, form.depth), (0, 0, 21.0));
    assert!(on_any_tab(&mut h, tr("manufacture.drill_cycle")) && !on_any_tab(&mut h, tr("manufacture.tool_thread_pitch")));
    // The tap picked: its own cycle at its pitch, and through the part's 20 mm the tip goes 1 mm
    // and three pitches further, so that its full thread is through and not only its chamfer.
    let form = drill_form(&mut h);
    (form.tool, form.picked_tool) = (1, true);
    h.frames(3);
    let form = drill_form(&mut h);
    assert_eq!(form.depth, 24.0);
    let drill = form.params()["drill"].clone();
    assert_eq!(
        (drill["cycle"].clone(), drill["depth"].as_f64(), drill["depth_to"].as_str()),
        (json!({"type": "tap", "pitch": 1.0}), Some(24.0), Some("tip"))
    );
    // 200 m/min on 7 mm is 9095 rev/min, to the whole turn, and one pitch a turn.
    assert_eq!((form.rpm, form.feed, form.worked.trouble()), (9095.0, 9095.0, None));
    assert!(h.widget(tr("manufacture.drill_tool_wider")).is_none() && h.widget(tr("manufacture.drill_tap_hole")).is_none());
    form_tab(&mut h, "passes");
    assert!(h.widget(tr("manufacture.drill_cycle")).is_some() && h.widget(tr("manufacture.tool_thread_pitch")).is_some());
    assert_eq!((drill_form(&mut h).pitch, drill_form(&mut h).typed_pitch), (1.0, false));
    form_tab(&mut h, "heights");
    assert!(h.widget(tr("manufacture.drill_depth_tap")).is_some() && h.widget(tr("manufacture.height_bottom")).is_some());
    form_tab(&mut h, "tool");
    assert!(h.widget(tr("manufacture.drill_tap_feed")).is_some());
    assert!(h.widget("1.00 mm/rev").is_some(), "the feed is its pitch, shown and not typed");
    // A speed typed is the tap's; its feed stays its pitch, and a feed typed is never sent.
    let form = drill_form(&mut h);
    (form.rpm, form.typed_rpm, form.typed_feed) = (400.0, true, true);
    h.frames(3);
    let form = drill_form(&mut h);
    assert_eq!((form.params()["drill"].get("feed"), form.params()["drill"]["rpm"].as_f64()), (None, Some(400.0)));
    assert_eq!(form.worked.get().map(|(_, preview)| preview.feed), Some(400.0));
    assert!(h.widget("1.00 mm/rev").is_some());
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0].clone();
    assert_eq!((kept["tool"].as_u64(), kept["operation"]["drill"]["cycle"].clone()), (Some(2), json!({"type": "tap", "pitch": 1.0})));
    assert_eq!((kept["operation"]["drill"]["rpm"].as_f64(), kept["operation"]["drill"]["feed"].clone()), (Some(400.0), Value::Null));
    // Opened again it is still a tapped hole, at its tap's pitch.
    let form = DrillForm::edit(&h.app, "op-1").unwrap();
    assert_eq!((form.tool, form.params()["drill"]["cycle"].clone()), (1, json!({"type": "tap", "pitch": 1.0})));
    // Blind holes are tapped to one pitch short of their bottom: the two of 8 that are 10 deep.
    ribbon(&mut h, "cam.op.drill");
    let form = drill_form(&mut h);
    (form.group, form.tool, form.picked_tool) = (1, 1, true);
    h.frames(3);
    assert_eq!(drill_form(&mut h).depth, 9.0);
    press(&mut h, "Cancel");
}

#[test]
fn drill_keeps_a_taps_cycle_and_feed_apart_from_a_drills() {
    // T1 a 6 mm drill, T2 a tap of 7 with Add Tool's 1 mm pitch. 500 rev/min is typed for both.
    let mut h = harness();
    holed(&mut h);
    add_tool(&mut h, "drill", 6.0);
    add_tool(&mut h, "tap", 7.0);
    h.app.run("cam.setup.create", json!({})).unwrap();
    ribbon(&mut h, "cam.op.drill");
    let at = |name: &str| CYCLES.iter().position(|cycle| cycle.0 == name).unwrap();
    let pick = |h: &mut Harness, tool: usize| {
        (drill_form(h).tool, drill_form(h).picked_tool) = (tool, true);
        h.frames(3);
    };
    // What is given to the command: the cycle, and the feed where one is typed; and the feed it comes to.
    let given = |h: &mut Harness| {
        let drill = drill_form(h).params()["drill"].clone();
        let feed = drill_form(h).worked.get().map(|(_, preview)| preview.feed).unwrap();
        (drill["cycle"]["type"].as_str().unwrap().to_string(), drill.get("feed").and_then(Value::as_f64), feed)
    };
    let form = drill_form(&mut h);
    (form.rpm, form.typed_rpm, form.feed, form.typed_feed) = (500.0, true, 100.0, true);
    (form.cycle, form.picked_cycle) = (at("peck"), true);
    h.frames(3);
    assert_eq!(given(&mut h), ("peck".to_string(), Some(100.0), 100.0));
    // The drill was to be pecked. Pecked, a tap breaks: it is tapped, at its pitch.
    pick(&mut h, 1);
    assert_eq!(given(&mut h), ("tap".to_string(), None, 500.0));
    // With a tapping head it is fed back out, at its pitch's feed until one is typed. What the feed
    // has to be is said once, with any tab, and a click on it opens Passes.
    (drill_form(&mut h).cycle, drill_form(&mut h).picked_cycle) = (at("ream"), true);
    h.frames(3);
    assert_eq!(given(&mut h), ("ream".to_string(), None, 500.0));
    let warning = |h: &mut Harness| -> String {
        let warnings = drill_form(h).worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        shown(&warnings[0].text)
    };
    form_tab(&mut h, "geometry");
    let said = warning(&mut h);
    assert!(said.ends_with("1 mm x 500 rpm = 500.0 mm/min.") && h.widgets(&shown(&said)).len() == 1, "{said}");
    press(&mut h, &shown(&said));
    assert!(h.widget(tr("manufacture.drill_cycle")).is_some());
    (drill_form(&mut h).feed, drill_form(&mut h).typed_feed) = (450.0, true);
    h.frames(3);
    assert!(warning(&mut h).ends_with("and it is 450.0 mm/min: that tears the thread or breaks the tap."), "{}", warning(&mut h));
    // Each has its own again when it is picked again.
    pick(&mut h, 0);
    assert_eq!(given(&mut h), ("peck".to_string(), Some(100.0), 100.0));
    pick(&mut h, 1);
    assert_eq!(given(&mut h), ("ream".to_string(), Some(450.0), 450.0));
    for cycle in ["drill", "peck", "chip_break"] {
        drill_form(&mut h).cycle = at(cycle);
        h.frames(3);
        assert!(warning(&mut h).contains("pulls it back at rapid while it is in its thread: that breaks the tap"), "{cycle}");
    }
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"][0]["tool"].clone()), ("none", json!(2)), "{:?}", h.app.status);
    // Changed from its row it has the cycle and the feed it was kept with.
    let form = DrillForm::edit(&h.app, "op-1").unwrap();
    let drill = form.params()["drill"].clone();
    assert_eq!((drill["cycle"]["type"].as_str(), drill["feed"].as_f64()), (Some("chip_break"), Some(450.0)));
}

#[test]
fn drill_takes_the_tap_cycle_with_any_tool_and_asks_for_its_pitch() {
    // Two drills of 6 (T1, T2) and the holes of 6.
    let mut h = harness();
    holed(&mut h);
    add_tool(&mut h, "drill", 6.0);
    add_tool(&mut h, "drill", 6.0);
    h.app.run("cam.setup.create", json!({})).unwrap();
    ribbon(&mut h, "cam.op.drill");
    let tap = CYCLES.iter().position(|cycle| cycle.0 == "tap").unwrap();
    let form = drill_form(&mut h);
    (form.tool, form.picked_tool, form.cycle, form.picked_cycle) = (0, true, tap, true);
    h.frames(3);
    // That its pitch is to be typed is said once, with any tab, and a click on it opens Passes.
    form_tab(&mut h, "geometry");
    press(&mut h, tr("manufacture.thread_pitch_missing"));
    assert!(h.widget(tr("manufacture.tool_thread_pitch")).is_some());
    let why = drill_form(&mut h).worked.trouble().unwrap().to_string();
    assert!(why.contains("goes by its pitch") && h.widget(&shown(&why)).is_none(), "{why}");
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"].clone()), ("drill", json!([])));
    // With it the holes are tapped, as deep as with a tap, and what to check is said.
    (drill_form(&mut h).pitch, drill_form(&mut h).typed_pitch) = (1.25, true);
    h.frames(3);
    let form = drill_form(&mut h);
    assert_eq!((form.params()["drill"]["cycle"].clone(), form.depth), (json!({"type": "tap", "pitch": 1.25}), 24.75));
    let warnings = form.worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap();
    // Its holes are as wide as the thread would be, which is said too.
    assert!(
        warnings.len() == 2
            && warnings[0].text.contains("is a drill, not saved as a tap")
            && warnings[1].text.contains("is 6 mm wide, not the size for a 6 mm thread at a pitch of 1.25 mm (3 holes"),
        "{warnings:?}"
    );
    for warning in &warnings {
        assert_eq!(h.widgets(&shown(&warning.text)).len(), 1, "{warning:?}");
    }
    // A pitch is for the tool it was typed for: another one is asked for its own.
    drill_form(&mut h).tool = 1;
    h.frames(3);
    // (Text on one line is a node of its own in the button that it is in, at the same place.)
    let mut places = h.widgets(tr("manufacture.thread_pitch_missing"));
    places.dedup();
    assert_eq!((drill_form(&mut h).pitch, places.len()), (0.0, 1), "{places:?}");
    (drill_form(&mut h).pitch, drill_form(&mut h).typed_pitch) = (1.0, true);
    h.frames(3);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0].clone();
    assert_eq!((kept["tool"].clone(), kept["operation"]["drill"]["cycle"].clone()), (json!(2), json!({"type": "tap", "pitch": 1.0})));
    row_menu(&mut h, "Drill 1 (T2)", "manufacture.edit");
    h.frames(3);
    let form = drill_form(&mut h);
    assert_eq!((form.pitch, form.typed_pitch, form.params()["drill"]["cycle"].clone()), (1.0, true, json!({"type": "tap", "pitch": 1.0})));
}

#[test]
fn a_feed_typed_to_drill_with_is_not_the_taps_after_a_tap_was_chosen() {
    let mut h = harness();
    holed(&mut h);
    add_tool(&mut h, "drill", 6.0);
    add_tool(&mut h, "tap", 7.0);
    h.app.run("cam.setup.create", json!({})).unwrap();
    ribbon(&mut h, "cam.op.drill");
    let form = drill_form(&mut h);
    (form.rpm, form.typed_rpm, form.feed, form.typed_feed) = (500.0, true, 100.0, true);
    h.frames(3);
    // The tap goes 1 mm a turn, 500 mm/min, and the drill after it at the 100 typed for it.
    for tool in [1, 0] {
        let form = drill_form(&mut h);
        (form.tool, form.picked_tool) = (tool, true);
        h.frames(3);
        let form = drill_form(&mut h);
        assert!(form.worked.get().is_some(), "{:?}", form.worked.trouble());
    }
    let form = drill_form(&mut h);
    assert_eq!((form.params()["drill"]["feed"].clone(), form.feed), (json!(100.0), 100.0));
}

fn chamfer_form(h: &mut Harness) -> &mut ChamferForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Chamfer(form)) => form,
        _ => panic!("Chamfer is not open"),
    }
}

#[test]
fn chamfer_breaks_the_top_edge_and_keeps_only_what_is_typed() {
    use std::f64::consts::PI;
    let mut h = harness();
    // Nothing to chamfer or with: the form says what to make first.
    ribbon(&mut h, "cam.op.chamfer");
    assert_eq!(open(&h), "chamfer");
    assert!(h.widget(tr("manufacture.no_setup")).is_some());
    press(&mut h, "Cancel");
    block(&mut h);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    add_tool(&mut h, "flat_end_mill", 10.0);
    ribbon(&mut h, "cam.op.chamfer");
    assert!(h.widget(tr("manufacture.no_tool_for_chamfer")).is_some(), "an end mill cuts no chamfer");
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"].clone()), ("chamfer", json!([])));
    press(&mut h, "Cancel");

    // With a 10 mm, 90 degree chamfer mill (T2): half a millimetre wide, the tip 1 below it. The
    // block's top is Z -1 under 1 mm of stock, so the tip runs at Z -2.5.
    add_tool(&mut h, "chamfer_mill", 10.0);
    ribbon(&mut h, "cam.op.chamfer");
    let form = chamfer_form(&mut h);
    assert_eq!((form.tool, form.width, form.typed_width, form.tip_below, form.typed_tip_below, form.direction), (0, 0.5, false, 1.0, false, 0));
    // 200 m/min on its 10 mm, and its own 0.05 mm a tooth on four teeth: nothing is added for
    // the chip a narrow cut thins.
    let rpm = 200_000.0 / (10.0 * PI);
    let feed = 0.05 * 4.0 * rpm;
    assert!(form.rpm == rpm.round() && (form.feed - feed).abs() < 1e-6, "{} rev/min, {} mm/min: {:?}", form.rpm, form.feed, form.worked.trouble());
    assert!(h.widget("-2.50 mm").is_some(), "where the tip runs");
    form_tab(&mut h, "geometry");
    assert!(h.widget(tr("manufacture.chamfer_note")).is_some() && h.widget(tr("manufacture.preview_note")).is_some());
    assert!(scene::counts(&h.app).2 > 0, "drawn before it exists");
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    // Nothing was typed, so only the direction is kept.
    assert_eq!(
        data(&mut h)["setups"][0]["operations"][0]["operation"],
        json!({"kind": "chamfer", "chamfer": {"width": null, "tip_below": null, "top": null, "edges": "outside", "direction": "climb", "lead": null, "rpm": null, "feed": null}})
    );
    let made = h.app.run("cam.op.toolpath", json!({"id": "op-1"})).unwrap();
    assert_eq!((made["numbers"]["z"].as_f64(), made["numbers"]["offset"].as_f64()), (Some(-2.5), Some(1.0)));

    // What is typed is kept: 2 mm wide with the tip half a millimetre below, the other way round.
    ribbon(&mut h, "cam.op.chamfer");
    let form = chamfer_form(&mut h);
    (form.width, form.typed_width, form.tip_below, form.typed_tip_below, form.direction) = (2.0, true, 0.5, true, 1);
    h.frames(3);
    assert!(h.widget("-3.50 mm").is_some(), "2 down the wall and half a millimetre more");
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][1]["operation"]["chamfer"].clone();
    assert_eq!(
        (kept["width"].as_f64(), kept["tip_below"].as_f64(), kept["direction"].as_str(), kept["rpm"].clone()),
        (Some(2.0), Some(0.5), Some("conventional"), Value::Null)
    );
    // A chamfer too wide for the tool says which number to change, and nothing is made.
    ribbon(&mut h, "cam.op.chamfer");
    let form = chamfer_form(&mut h);
    (form.width, form.typed_width) = (4.5, true);
    h.frames(3);
    let why = chamfer_form(&mut h).worked.trouble().unwrap_or_default().to_string();
    assert!(why.contains("a narrower chamfer, the tip less far below, or a bigger tool"), "{why:?}");
    assert!(h.widget(&shown(&why)).is_some());
    press(&mut h, "Cancel");
    // Its row's Edit opens the form on what it keeps.
    let form = ChamferForm::edit(&h.app, "op-2").unwrap();
    assert_eq!((form.width, form.typed_width, form.tip_below, form.direction, form.typed_rpm), (2.0, true, 0.5, 1, false));
    assert_eq!(form.params()["chamfer"], json!({"width": 2.0, "tip_below": 0.5, "top": null, "direction": "conventional", "lead": null}));
    assert!(ChamferForm::edit(&h.app, "op-9").is_err());
}

#[test]
fn the_setup_sheet_is_saved_where_the_save_prompt_says() {
    let mut h = harness();
    let status = |h: &Harness| h.app.status.as_ref().map(|s| (s.0.clone(), s.2));
    // No setup yet: said, and no file is asked for.
    h.app.start("cam.setup.sheet");
    h.frames(3);
    assert_eq!(status(&h), Some((tr("manufacture.no_setup").to_string(), true)));
    // The block faced with the 20 mm end mill: the button asks where to save, and the page for
    // the setup the viewport draws is written there. No form opens.
    block(&mut h);
    add_mill(&mut h, true);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    h.app.run("cam.op.face", json!({"setup": "setup-1", "tool": 1})).unwrap();
    ribbon(&mut h, "cam.setup.sheet");
    h.frames(5);
    let file = h.dir.join(file_name(&format!("{} setup sheet", h.app.session.doc.name), "setup-sheet", "html"));
    let path = file.to_string_lossy().to_string();
    assert!(file.exists(), "{path}: {:?}", h.app.status);
    assert_eq!(status(&h), Some((solidcraft_ui_text::format("manufacture.sheet_saved", &[("path", &path)]), false)));
    assert_eq!(open(&h), "none");
    let html = std::fs::read_to_string(&file).unwrap();
    assert!(html.starts_with("<!DOCTYPE html>") && html.contains("Face 1") && html.contains("<svg") && html.contains("Unverified program"), "{html}");
    assert!(html.contains("<tr><th>Stock</th><td>62.00 × 42.00 × 21.00 mm, aluminium</td></tr>"));
}

#[test]
fn simulate_says_when_a_holder_is_in_the_stock() {
    let mut h = harness();
    // The plate's big pocket (6 deep under 1 mm of stock) cut with a 10 mm end mill that sticks
    // only 5 out of a holder 40 across: at the floor the holder's face is 2 into the stock.
    pocketed_plate(&mut h);
    add_tool(&mut h, "flat_end_mill", 10.0);
    let mut tool = data(&mut h)["tools"][0].clone();
    tool["holder"] = json!({"stick_out": 5.0, "segments": [{"length": 30.0, "lower_diameter": 40.0, "upper_diameter": 40.0}]});
    h.app.run("cam.tool.edit", json!({"number": 1, "tool": tool})).unwrap();
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    h.app.run("cam.op.pocket", json!({"setup": "setup-1", "tool": 1, "pocket": {"pockets": [[0, 0]]}})).unwrap();
    h.frames(3);
    ribbon(&mut h, "cam.simulate");
    let simulated = simulate_form(&mut h).simulated().expect("a simulation");
    let count = simulated.stock.body_hit_count;
    assert!(count > 0 && simulated.stock.gouge_count == 0, "{count}");
    let said = solidcraft_ui_text::format(
        "manufacture.sim_body",
        &[("count", &count.to_string()), ("depth", "2.00 mm"), ("part", tr("manufacture.sim_part_holder")), ("operation", "Pocket 1")],
    );
    assert!(h.widget(&shown(&said)).is_some(), "{said}");
    assert!(h.widget(tr("manufacture.sim_no_body")).is_none() && h.widget(tr("manufacture.sim_no_gouge")).is_some());
    press(&mut h, "Close");
}

#[test]
fn the_browser_copies_reorders_and_leaves_out_operations() {
    let mut h = harness();
    // The block faced (op-1), then contoured with the same tool (op-2).
    faced(&mut h);
    h.app.run("cam.op.contour", json!({"setup": "setup-1", "tool": 1})).unwrap();
    h.frames(3);
    let order = |h: &mut Harness| -> Vec<String> {
        let ops = data(h)["setups"][0]["operations"].as_array().unwrap().clone();
        ops.iter()
            .map(|o| format!("{} {}{}", o["id"].as_str().unwrap(), o["name"].as_str().unwrap(), if o["suppressed"] == true { " (off)" } else { "" }))
            .collect()
    };
    assert_eq!(order(&mut h), ["op-1 Face 1", "op-2 Contour 2"]);
    // Move down on the facing puts it after the contour; Move up brings it back. The first row
    // has no way up and the last no way down.
    row_menu(&mut h, "Face 1 (T1)", "manufacture.move_down");
    assert_eq!(order(&mut h), ["op-2 Contour 2", "op-1 Face 1"]);
    row_menu(&mut h, "Face 1 (T1)", "manufacture.move_up");
    assert_eq!(order(&mut h), ["op-1 Face 1", "op-2 Contour 2"]);
    // Their entries are there, greyed: the first's way up and the last's way down. (A click on a greyed entry runs
    // nothing in the app; this harness's click on one reaches the entry below it, so they're read, not clicked.)
    let greyed = |place: usize| -> Vec<String> {
        let words = ["Duplicate", "Simulate", "Post Process"].map(String::from);
        let menu = crate::manufacture_workspace::browser::operation_menu("op-1", false, place, 2, &words);
        menu.iter().filter(|item| !item.enabled).map(|item| item.id.clone()).collect()
    };
    assert_eq!((greyed(0), greyed(1)), (vec!["manufacture.move_up".to_string()], vec!["manufacture.move_down".to_string()]));
    // Asked all the same, nothing moves.
    h.app.run("cam.op.move", json!({"id": "op-1", "to": 0})).unwrap();
    h.app.run("cam.op.move", json!({"id": "op-2", "to": 2})).unwrap();
    h.frames(3);
    assert_eq!(order(&mut h), ["op-1 Face 1", "op-2 Contour 2"]);
    // Duplicate adds a copy right after, named for what it copies.
    row_menu(&mut h, "Face 1 (T1)", "cam.op.duplicate");
    assert_eq!(order(&mut h), ["op-1 Face 1", "op-3 Face 1 (2)", "op-2 Contour 2"]);
    // Suppress leaves an operation out of the program and of the drawing; the same entry, then
    // Unsuppress, puts it back.
    let lines = scene::counts(&h.app).2;
    row_menu(&mut h, "Face 1 (2) (T1)", "cam.op.edit");
    assert_eq!(order(&mut h), ["op-1 Face 1", "op-3 Face 1 (2) (off)", "op-2 Contour 2"]);
    assert!(scene::counts(&h.app).2 < lines, "its toolpath is no longer drawn");
    row_menu(&mut h, "Face 1 (2) (T1)", "cam.op.edit");
    assert_eq!(order(&mut h), ["op-1 Face 1", "op-3 Face 1 (2)", "op-2 Contour 2"]);
    assert_eq!(scene::counts(&h.app).2, lines);
    // Each is one step to undo.
    h.app.run("edit.undo", json!({})).unwrap();
    h.app.run("edit.undo", json!({})).unwrap();
    h.app.run("edit.undo", json!({})).unwrap();
    assert_eq!(order(&mut h), ["op-1 Face 1", "op-2 Contour 2"]);
}

fn bore_form(h: &mut Harness) -> &mut BoreForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Bore(form)) => form,
        _ => panic!("Bore is not open"),
    }
}

#[test]
fn bore_offers_the_holes_and_the_widest_end_mill_that_leaves_room_for_its_helix() {
    let mut h = harness();
    // The block (60 x 40 x 20) with a hole of 24 through it and a hole of 16, 8 deep, and three
    // end mills: 20 (T1), 10 (T2) and 6 mm (T3).
    block(&mut h);
    h.app.run("solid.cylinder", json!({"diameter": 24, "height": 30, "base": [18, 20, -5], "operation": "cut"})).unwrap();
    h.app.run("solid.cylinder", json!({"diameter": 16, "height": 8, "base": [45, 20, 12], "operation": "cut"})).unwrap();
    add_tool(&mut h, "flat_end_mill", 20.0);
    add_tool(&mut h, "flat_end_mill", 10.0);
    add_tool(&mut h, "flat_end_mill", 6.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.bore");
    assert_eq!(open(&h), "bore");
    h.frames(3);
    // The holes Drill offers, and for the first group the widest tool that is no more than nine
    // tenths of the hole: the 20 mm one goes into the hole of 24, the 10 mm one into the 16.
    let form = bore_form(&mut h);
    let sizes: Vec<(f64, usize)> = form.groups().iter().map(|group| (group.diameter, group.holes.len())).collect();
    assert_eq!(sizes.len(), 2, "{sizes:?}");
    let through = form.groups().iter().position(|group| group.diameter == 24.0).unwrap();
    form.group = through;
    h.frames(3);
    let form = bore_form(&mut h);
    assert_eq!((form.tool, form.picked_tool), (0, false));
    form.group = 1 - through;
    h.frames(3);
    let form = bore_form(&mut h);
    assert_eq!(form.tool, 1, "the 10 mm tool for the hole of 16");
    form_tab(&mut h, "geometry");
    assert!(h.widget(tr("manufacture.bore_note")).is_some() && h.widget(tr("manufacture.preview_note")).is_some());
    assert!(scene::counts(&h.app).2 > 0, "drawn before it exists");
    // Create: an inside contour named Bore on the hole's centre, down to its floor (Z -9: the
    // block's top is at -1 under the stock and the hole 8 deep), with nothing typed kept.
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0].clone();
    assert_eq!((kept["name"].as_str(), kept["tool"].as_u64(), kept["operation"]["kind"].as_str()), (Some("Bore 1"), Some(2), Some("contour")));
    let contour = &kept["operation"]["contour"];
    assert_eq!(
        (contour["side"].clone(), contour["openings"].clone(), contour["bottom"].clone()),
        (json!("inside"), json!([[15.0, 0.0]]), json!(-9.0))
    );
    assert_eq!((contour["rpm"].clone(), contour["feed"].clone(), contour["direction"].clone()), (json!(null), json!(null), json!("climb")));
    // The hole through the block next: bored through, with the 20 mm tool.
    ribbon(&mut h, "cam.op.bore");
    h.frames(3);
    bore_form(&mut h).group = through;
    h.frames(3);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][1].clone();
    assert_eq!(
        (kept["name"].as_str(), kept["tool"].as_u64(), kept["operation"]["contour"]["bottom"].clone()),
        (Some("Bore 2"), Some(1), json!(null))
    );
    // The simulation: both holes cut, nothing of the block cut into.
    let sim = h.app.run("cam.simulate", json!({"setup": "setup-1"})).unwrap();
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    // Edit on a bore's row opens Contour's form on it: it is an inside contour, on the hole it
    // has, with the depth and the steps Bore's form leaves to the hole and the tool.
    row_menu(&mut h, "Bore 1 (T2)", "manufacture.edit");
    assert_eq!(open(&h), "contour");
    form_tab(&mut h, "geometry");
    let count = solidcraft_ui_text::format("manufacture.pocket_kept", &[("count", "1")]);
    assert!(h.widget(&count).is_some() && h.widget(tr("manufacture.contour_side_inside")).is_some() && h.widget("OK").is_some());
    assert!(h.widget(tr("manufacture.contour_tabs")).is_none(), "no tabs inside");
    let form = contour_form(&mut h);
    assert_eq!((form.inside(), form.heights.bottom_z()), (true, Some(-9.0)));
    (form.rpm, form.typed_rpm) = (3000.0, true);
    press(&mut h, "OK");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0]["operation"]["contour"].clone();
    assert_eq!((kept["rpm"].clone(), kept["side"].clone(), kept["openings"].clone()), (json!(3000.0), json!("inside"), json!([[15.0, 0.0]])));
}

#[test]
fn contour_goes_round_the_inside_of_openings_found_on_the_model() {
    let mut h = harness();
    // The block (60 x 40 x 20) with end mills of 20 (T1), 10 (T2) and 6 mm (T3). It has no
    // openings yet: the outside is what a contour goes round, and inside says there is nothing.
    block(&mut h);
    add_tool(&mut h, "flat_end_mill", 20.0);
    add_tool(&mut h, "flat_end_mill", 10.0);
    add_tool(&mut h, "flat_end_mill", 6.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.contour");
    let form = contour_form(&mut h);
    assert!(!form.inside() && form.openings().is_empty());
    form_tab(&mut h, "geometry");
    assert!(h.widget(tr("manufacture.contour_tabs")).is_some() && h.widget(tr("manufacture.contour_side")).is_some());
    contour_form(&mut h).side = 1;
    h.frames(3);
    assert!(h.widget(tr("manufacture.contour_no_openings")).is_some() && !on_any_tab(&mut h, tr("manufacture.contour_tabs")));
    press(&mut h, "Create");
    assert_eq!(open(&h), "contour", "nothing to go round the inside of");
    press(&mut h, "Cancel");
    assert_eq!(data(&mut h)["setups"][0]["operations"], json!([]));

    // A window 20 x 16 through it, a round pocket of 16, 8 deep, and two holes of 9 through it.
    h.app.run("solid.box", json!({"length": 20, "width": 16, "height": 30, "corner": [6, 12, -5], "operation": "cut"})).unwrap();
    h.app.run("solid.cylinder", json!({"diameter": 16, "height": 8, "base": [45, 20, 12], "operation": "cut"})).unwrap();
    for y in [6, 34] {
        h.app.run("solid.cylinder", json!({"diameter": 9, "height": 30, "base": [45, y, -5], "operation": "cut"})).unwrap();
    }
    ribbon(&mut h, "cam.op.contour");
    contour_form(&mut h).side = 1;
    h.frames(3);
    // What goes through the part together first, then each opening alone: the largest first,
    // the ones through the part before the pocket.
    let form = contour_form(&mut h);
    assert_eq!(
        form.choice_labels("mm", 2),
        ["All 3 through the part", "20.00 × 16.00 mm, through", "Ø9.00 mm, through", "Ø9.00 mm, through", "Ø16.00 × 8.00 mm"]
    );
    // All three: the 6 mm tool is the widest that goes into the holes of 9 with room to spare.
    assert_eq!((form.opening, form.picked().len(), form.tool, form.picked_tool), (0, 3, 2, false));
    // The window alone: the 10 mm tool, and its bottom is the part's.
    form.opening = 1;
    h.frames(3);
    assert_eq!((contour_form(&mut h).tool, contour_form(&mut h).heights.bottom_z()), (1, None));
    assert!(contour_lowest(&mut h).is_some_and(|z| (z + 21.0).abs() < 1e-9), "{:?}", contour_lowest(&mut h));
    assert!(h.widget(tr("manufacture.contour_inside_note")).is_some() && h.widget(tr("manufacture.preview_note")).is_some());
    assert!(scene::counts(&h.app).2 > 0, "drawn before it exists");
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0].clone();
    assert_eq!((kept["name"].as_str(), kept["tool"].as_u64(), kept["operation"]["kind"].as_str()), (Some("Contour 1"), Some(2), Some("contour")));
    // A point in the window names it (its middle: X 6 to 26 and Y 12 to 28 of the block, whose
    // middle the WCS is over); nothing typed is kept, and no tabs.
    let contour = &kept["operation"]["contour"];
    assert_eq!((contour["side"].clone(), contour["openings"].clone()), (json!("inside"), json!([[-14.0, 0.0]])));
    assert_eq!((contour["bottom"].clone(), contour["tabs"].clone(), contour["rpm"].clone()), (json!(null), json!(null), json!(null)));
    // The pocket's wall: cut to its floor, which the model gives (Z -9).
    ribbon(&mut h, "cam.op.contour");
    contour_form(&mut h).side = 1;
    h.frames(3);
    contour_form(&mut h).opening = 4;
    h.frames(3);
    assert_eq!(contour_lowest(&mut h), Some(-9.0));
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let levels = h.app.run("cam.op.toolpath", json!({"id": "op-2"})).unwrap()["numbers"]["levels"].clone();
    assert_eq!(levels.as_array().and_then(|levels| levels.last()).and_then(Value::as_f64), Some(-9.0), "{levels}");
    // Everything through the part in one operation, with the 6 mm tool.
    ribbon(&mut h, "cam.op.contour");
    contour_form(&mut h).side = 1;
    h.frames(3);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][2].clone();
    assert_eq!((kept["tool"].as_u64(), kept["operation"]["contour"]["openings"].as_array().map(Vec::len)), (Some(3), Some(3)));
    // Nothing of the block is cut into by any of them.
    let sim = h.app.run("cam.simulate", json!({"setup": "setup-1"})).unwrap();
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    // Changed from its row, an inside contour stays inside, on the openings it has.
    row_menu(&mut h, "Contour 1 (T2)", "manufacture.edit");
    assert_eq!(open(&h), "contour");
    let count = solidcraft_ui_text::format("manufacture.pocket_kept", &[("count", "1")]);
    assert!(h.widget(&count).is_some() && h.widget(tr("manufacture.contour_side_inside")).is_some());
    let form = contour_form(&mut h);
    form.leave = 0.2;
    press(&mut h, "OK");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let contour = data(&mut h)["setups"][0]["operations"][0]["operation"]["contour"].clone();
    assert_eq!(
        (contour["side"].clone(), contour["openings"].clone(), contour["leave"].clone()),
        (json!("inside"), json!([[-14.0, 0.0]]), json!(0.2))
    );
}

#[test]
fn chamfer_breaks_all_the_top_edges_when_asked() {
    use std::f64::consts::PI;
    let mut h = harness();
    // The block (60 x 40 x 20) with a pocket 30 x 20, 6 deep, and a hole of 8 through it, and a
    // 10 mm, 90 degree chamfer mill (T1).
    block(&mut h);
    h.app.run("solid.box", json!({"length": 30, "width": 20, "height": 6, "corner": [5, 10, 14], "operation": "cut"})).unwrap();
    h.app.run("solid.cylinder", json!({"diameter": 8, "height": 30, "base": [48, 20, -5], "operation": "cut"})).unwrap();
    add_tool(&mut h, "chamfer_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.chamfer");
    h.frames(3);
    form_tab(&mut h, "geometry");
    // The outside edge unless asked: 1 outside the block's wall, 200 and the four corners round.
    let round = |h: &mut Harness| chamfer_form(h).worked.get().and_then(|(_, preview)| preview.numbers["round"].as_f64()).unwrap();
    assert_eq!(chamfer_form(&mut h).edges, 0);
    assert!((round(&mut h) - (200.0 + 2.0 * PI)).abs() < 1e-6);
    assert!(h.widget(tr("manufacture.chamfer_note")).is_some() && h.widget(tr("manufacture.chamfer_edges")).is_some());
    // All the top edges: 1 inside the pocket's wall as well (28 x 18: 92) and 1 inside the hole
    // (a circle of radius 3).
    chamfer_form(&mut h).edges = 1;
    h.frames(3);
    assert!((round(&mut h) - (200.0 + 2.0 * PI + 92.0 + 6.0 * PI)).abs() < 1e-6, "{}", round(&mut h));
    assert!(h.widget(tr("manufacture.chamfer_all_note")).is_some() && h.widget(tr("manufacture.chamfer_note")).is_none());
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0]["operation"]["chamfer"].clone();
    assert_eq!((kept["edges"].clone(), kept["width"].clone(), kept["rpm"].clone()), (json!("all"), json!(null), json!(null)));
    let sim = h.app.run("cam.simulate", json!({"setup": "setup-1"})).unwrap();
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    // Changed from its row it is still all the edges, and can go back to the outside one.
    row_menu(&mut h, "Chamfer 1 (T1)", "manufacture.edit");
    assert_eq!((open(&h), chamfer_form(&mut h).edges), ("chamfer", 1));
    chamfer_form(&mut h).edges = 0;
    press(&mut h, "OK");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    assert_eq!(data(&mut h)["setups"][0]["operations"][0]["operation"]["chamfer"]["edges"], "outside");
}

#[test]
fn simulate_shows_the_stock_part_of_the_way_with_the_tool_and_plays_it_through() {
    let mut h = harness();
    faced(&mut h);
    ribbon(&mut h, "cam.simulate");
    h.frames(3);
    // All the way, as it opens: the facing's millimetre is gone, and no tool is drawn.
    let form = simulate_form(&mut h);
    let (length, whole) = (form.length(), form.simulated().expect("a simulation").stock.removed);
    assert!(length > 0.0 && whole > 0.0 && form.along.is_none() && form.tool().is_none() && !form.playing);
    assert_eq!(scene::tool_triangles(&h.app), (0, 0));
    assert!(h.widget(tr("manufacture.sim_position")).is_some() && h.widget(tr("manufacture.sim_tool_done")).is_some());
    // Half way along: less is removed, the tool is the facing's, and it is drawn: solid, with
    // no holder, which the tool's data does not describe.
    simulate_form(&mut h).along = Some(0.5 * length);
    h.frames(3);
    let form = simulate_form(&mut h);
    let (half, tool) = (form.simulated().expect("a simulation").stock.removed, form.tool().expect("the tool").clone());
    assert!(half > 0.0 && half < whole, "{half} of {whole}");
    assert_eq!((tool.operation, tool.tool.number), (0, 1));
    // (Its flat end and its top are 32 triangles each, its sides 64 for each part of it.)
    let (solid, see_through) = scene::tool_triangles(&h.app);
    assert!(solid >= 128 && solid % 32 == 0 && see_through == 0, "{solid} and {see_through}");
    let said =
        solidcraft_ui_text::format("manufacture.sim_tool_value", &[("tool", "1"), ("operation", "Face 1"), ("time", &minutes_seconds(tool.minutes))]);
    assert!(h.widget(&said).is_some(), "{said}");
    // Play goes on from there by itself; Pause stops it where it is.
    press(&mut h, "Play");
    assert!(simulate_form(&mut h).playing);
    h.frames(5);
    let later = simulate_form(&mut h).along.expect("still on its way");
    assert!(later > 0.5 * length, "{later}");
    press(&mut h, "Pause");
    let stopped = simulate_form(&mut h).along;
    h.frames(5);
    assert_eq!((simulate_form(&mut h).playing, simulate_form(&mut h).along), (false, stopped));
    // Played from all the way it starts again from the start; and it ends all the way, stopped.
    simulate_form(&mut h).along = None;
    press(&mut h, "Play");
    assert!(simulate_form(&mut h).along.is_some_and(|along| along < 0.5 * length) && simulate_form(&mut h).playing);
    simulate_form(&mut h).along = Some(length - 1e-6);
    h.frames(5);
    let form = simulate_form(&mut h);
    assert!(form.along.is_none() && !form.playing && form.tool().is_none());
    assert_eq!(form.simulated().expect("a simulation").stock.removed, whole);
}

#[test]
fn contour_has_its_rows_in_tabs_and_what_matters_under_them_all() {
    let mut h = harness();
    block(&mut h);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    add_mill(&mut h, true);
    ribbon(&mut h, "cam.op.contour");
    let rows = [
        ("tool", "manufacture.face_spindle_speed"),
        ("geometry", "manufacture.contour_side"),
        ("heights", "manufacture.height_bottom"),
        ("passes", "manufacture.face_stepdown"),
        ("linking", "manufacture.contour_lead"),
    ];
    // Tool is open at first. Each tab has its own rows and no other's; the levels, the time and
    // what there is to put right are there with every one of them.
    for (at, (tab, _)) in rows.iter().enumerate() {
        if at > 0 {
            form_tab(&mut h, tab);
        }
        for (of, row) in rows {
            assert_eq!(h.widget(tr(row)).is_some(), of == *tab, "{row} with {tab} open");
        }
        for under in ["3 × 7.00 mm", "1:27", tr("manufacture.contour_loose")] {
            assert!(h.widget(under).is_some(), "{under} with {tab} open");
        }
    }
    // The form opens again on the tab that was open last.
    press(&mut h, "Cancel");
    ribbon(&mut h, "cam.op.contour");
    assert!(h.widget(tr("manufacture.contour_lead")).is_some() && h.widget(tr("manufacture.face_spindle_speed")).is_none());
    // A click on what there is to put right opens the tab it is put right in: with two tabs left
    // to hold the part, there is nothing to say.
    press(&mut h, tr("manufacture.contour_loose"));
    assert!(h.widget(tr("manufacture.contour_tabs")).is_some() && h.widget(tr("manufacture.contour_lead")).is_none());
    contour_form(&mut h).tabs = 2;
    h.frames(3);
    assert!(h.widget(tr("manufacture.contour_loose")).is_none() && h.widget(tr("manufacture.contour_tabs_note")).is_some());
    // The tool goes straight down into stock after each, which is the tool's to check: a click on that opens Tool.
    let warnings = contour_form(&mut h).worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
    assert!(warnings.len() == 1 && warnings[0].text.contains("straight down into stock, up to 2.000 mm"), "{warnings:?}");
    press(&mut h, &shown(&warnings[0].text));
    assert!(h.widget(tr("manufacture.face_spindle_speed")).is_some() && h.widget(tr("manufacture.contour_tabs")).is_none());
    // One bottom (decision 0073): its bottom height, with no box of its own beside it. From Z, it is kept as the contour's
    // own Z to cut down to, as a contour always kept it; from anything else, as a bottom height.
    form_tab(&mut h, "heights");
    assert!(h.widget("Cut down to Z").is_none() && h.widget(tr("manufacture.height_bottom")).is_some());
    contour_form(&mut h).heights.set("bottom", "z", -11.0);
    h.frames(3);
    let params = contour_form(&mut h).params();
    assert_eq!((params["contour"]["bottom"].clone(), params.get("heights").cloned()), (json!(-11.0), None));
    assert_eq!(contour_lowest(&mut h), Some(-11.0));
    contour_form(&mut h).heights.set("bottom", "model_bottom", 0.0);
    h.frames(3);
    let params = contour_form(&mut h).params();
    assert_eq!((params["contour"].get("bottom"), params["heights"]["bottom"].clone()), (None, json!({"from": "model_bottom", "offset": 0.0})));
}

#[test]
fn face_has_its_rows_in_tabs_and_a_click_on_a_warning_opens_its_tab() {
    let mut h = harness();
    block(&mut h);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    // T1 a drill and T2 an end mill. Both are offered, and the form starts with the one made to face.
    add_tool(&mut h, "drill", 10.0);
    add_tool(&mut h, "flat_end_mill", 10.0);
    ribbon(&mut h, "cam.op.face");
    let warnings = |h: &mut Harness| face_form(h).worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
    assert_eq!((face_form(&mut h).tool, face_form(&mut h).tools.len(), warnings(&mut h)), (1, 2, vec![]));
    let rows = [
        ("tool", tr("manufacture.face_spindle_speed")),
        ("geometry", tr("manufacture.face_note")),
        ("heights", tr("manufacture.height_bottom")),
        ("passes", tr("manufacture.face_stepover")),
    ];
    let look = |tab: &str| solidcraft_ui_text::format("manufacture.tab_look", &[("tab", tr(&format!("manufacture.tab_{tab}")))]);
    for (at, (tab, _)) in rows.iter().enumerate() {
        if at > 0 {
            form_tab(&mut h, tab);
        }
        for (of, row) in rows {
            assert_eq!(h.widget(row).is_some(), of == *tab, "{row} with {tab} open");
        }
        assert!(h.widget(tr("manufacture.face_time")).is_some() && h.widget(&look(tab)).is_none(), "{tab}");
    }
    assert!(h.step(&json!({"click": {"handle": "dialog:form_tab:linking"}})).is_err(), "Face has nothing in Linking");
    // Multiple depths brings the stepdown.
    assert!(h.widget(tr("manufacture.face_stepdown")).is_none());
    face_form(&mut h).multiple_depths = true;
    h.frames(3);
    assert!(h.widget(tr("manufacture.face_stepdown")).is_some());
    face_form(&mut h).multiple_depths = false;
    // With the drill there are two things to check: the tool, and the ridges its point leaves. They
    // are in view with every tab, the tabs they are about are marked, and a click opens them.
    face_form(&mut h).tool = 0;
    h.frames(3);
    let said: Vec<String> = warnings(&mut h).iter().map(|warning| shown(&warning.text)).collect();
    assert!(said.len() == 2 && said[0].contains("is a drill, not made to face") && said[1].contains("ridges up to 1.000 mm high"), "{said:?}");
    for (tab, _) in rows {
        form_tab(&mut h, tab);
        assert!(said.iter().all(|text| h.widgets(text).len() == 1), "each once with {tab} open");
        assert_eq!(h.widget(&look(tab)).is_some(), tab == "tool" || tab == "passes", "{tab}");
    }
    form_tab(&mut h, "geometry");
    press(&mut h, &said[1]);
    assert!(h.widget(tr("manufacture.face_stepover")).is_some() && h.widget(tr("manufacture.face_note")).is_none());
    press(&mut h, &said[0]);
    assert!(h.widget(tr("manufacture.face_spindle_speed")).is_some() && h.widget(tr("manufacture.face_stepover")).is_none());
    // The machinist decides: it is made, with the drill.
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"][0]["tool"].as_u64()), ("none", Some(1)), "{:?}", h.app.status);
    // With no tool made to face, the form starts with the one there is, and says so.
    h.app.run("cam.op.delete", json!({"id": "op-1"})).unwrap();
    h.app.run("cam.tool.delete", json!({"number": 2})).unwrap();
    ribbon(&mut h, "cam.op.face");
    assert_eq!((face_form(&mut h).tool, face_form(&mut h).missing(), warnings(&mut h).len()), (0, None, 2));
    press(&mut h, "Cancel");
    // A setup that lists none of its bodies is looked at in Geometry, where the setup is.
    h.app.run("solid.box", json!({"length": 20, "width": 20, "height": 20, "corner": [80, 0, 0], "operation": "new_body"})).unwrap();
    ribbon(&mut h, "cam.op.face");
    let bodies = warnings(&mut h).pop().unwrap().text;
    assert!(bodies.contains("machines every body that is shown") && h.widgets(&shown(&bodies)).len() == 1, "{bodies}");
    press(&mut h, &shown(&bodies));
    assert!(h.widget(tr("manufacture.face_note")).is_some() && h.widget(&look("geometry")).is_some());
}

#[test]
fn contour_and_bore_start_with_an_end_mill_and_take_any_tool_with_warnings() {
    let mut h = harness();
    block(&mut h);
    h.app.run("solid.cylinder", json!({"diameter": 24, "height": 30, "base": [30, 20, -5], "operation": "cut"})).unwrap();
    // T1 a drill, wider than T2, an end mill. Both fit in the hole.
    add_tool(&mut h, "drill", 12.0);
    add_tool(&mut h, "flat_end_mill", 8.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    let said = |preview: Option<&OperationPreview>| -> Vec<String> {
        let warnings = preview.map(|preview| preview.warnings.as_slice()).unwrap_or_default();
        warnings.iter().map(|warning| shown(&warning.text)).collect()
    };
    // Round the outside, and then round the inside, where the form picks the widest that fits of those made for it.
    ribbon(&mut h, "cam.op.contour");
    for side in [0, 1] {
        contour_form(&mut h).side = side;
        h.frames(3);
        let form = contour_form(&mut h);
        assert_eq!((form.tool, form.stepdown), (1, 4.0), "side {side}");
        assert!(form.worked.get().is_some(), "{:?}", form.worked.trouble());
    }
    // Nothing holds the part round the outside: in the app's own words, and not the engine's as well.
    contour_form(&mut h).side = 0;
    h.frames(3);
    let engine = said(contour_form(&mut h).worked.get().map(|(_, preview)| preview)).pop().unwrap();
    assert!(engine.starts_with("Nothing holds a part") && h.widget(&engine).is_none());
    assert_eq!(h.widgets(tr("manufacture.contour_loose")).len(), 1);
    // The drill, picked: its warnings are in view, a click on one opens Tool, and it is made.
    contour_form(&mut h).tool = 0;
    h.frames(3);
    form_tab(&mut h, "geometry");
    let warnings = said(contour_form(&mut h).worked.get().map(|(_, preview)| preview));
    assert!(warnings[0].contains("is a drill, not made to cut along a wall") && h.widgets(&warnings[0]).len() == 1, "{warnings:?}");
    press(&mut h, &warnings[0]);
    assert!(h.widget(tr("manufacture.face_spindle_speed")).is_some());
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"][0]["tool"].as_u64()), ("none", Some(1)), "{:?}", h.app.status);
    // Bore, the same.
    ribbon(&mut h, "cam.op.bore");
    assert_eq!(bore_form(&mut h).tool, 1);
    (bore_form(&mut h).tool, bore_form(&mut h).picked_tool) = (0, true);
    h.frames(3);
    let warnings = said(bore_form(&mut h).worked.get().map(|(_, preview)| preview));
    assert!(warnings.iter().any(|text| text.contains("is a drill, not made to cut along a wall")), "{warnings:?}");
    assert!(warnings.iter().all(|text| h.widgets(&shown(text)).len() == 1), "{warnings:?}");
    form_tab(&mut h, "passes");
    press(&mut h, warnings.iter().find(|text| text.contains("is a drill")).unwrap());
    assert!(h.widget(tr("manufacture.face_spindle_speed")).is_some());
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"][1]["tool"].as_u64()), ("none", Some(1)), "{:?}", h.app.status);
}

#[test]
fn contour_keeps_what_was_picked_while_another_tab_is_open() {
    let mut h = harness();
    // The block with a window 20 x 16 and a hole of 9 through it.
    block(&mut h);
    h.app.run("solid.box", json!({"length": 20, "width": 16, "height": 30, "corner": [6, 12, -5], "operation": "cut"})).unwrap();
    for y in [6, 34] {
        h.app.run("solid.cylinder", json!({"diameter": 9, "height": 30, "base": [45, y, -5], "operation": "cut"})).unwrap();
    }
    add_tool(&mut h, "flat_end_mill", 6.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.op.contour");
    contour_form(&mut h).side = 1;
    h.frames(3);
    let round = |x: f64, y: f64| {
        let across = std::f64::consts::FRAC_1_SQRT_2 * 4.5;
        [x - across, y + across, 18.0]
    };
    let (low, high) = (round(45.0, 6.0), round(45.0, 34.0));
    let picking = |h: &Harness| crate::manufacture_workspace::picking::active(&h.app);
    let lit = |h: &Harness| h.app.dialog.as_ref().map(|d| d.inputs[0].items.len());
    // With Tool open a click on the model picks nothing: all three openings, as at first.
    let all = contour_form(&mut h).params();
    click_model(&mut h, low);
    assert_eq!((lit(&h), contour_form(&mut h).picked().len(), h.app.session.selection.clone()), (Some(0), 3, vec![]));
    assert_eq!(contour_form(&mut h).params(), all);
    // With Geometry open it picks the hole.
    form_tab(&mut h, "geometry");
    click_model(&mut h, low);
    let one = contour_form(&mut h).params();
    assert_eq!((picking(&h), lit(&h), contour_form(&mut h).picked().len()), (true, Some(1), 1));
    assert_ne!(one, all);
    // With each of the others open the hole stays picked and lit, and a click on another hole or
    // on the picked one itself changes nothing, nor what the app has selected.
    for tab in ["tool", "heights", "passes", "linking"] {
        form_tab(&mut h, tab);
        for at in [high, low] {
            click_model(&mut h, at);
            assert_eq!((lit(&h), contour_form(&mut h).params()), (Some(1), one.clone()), "{tab}");
            assert!(h.app.session.selection.is_empty(), "{tab}: the app selects nothing: {:?}", h.app.session.selection);
        }
    }
    // Back on Geometry the next click adds to it.
    form_tab(&mut h, "geometry");
    assert_eq!((picking(&h), lit(&h), contour_form(&mut h).params()), (true, Some(1), one.clone()));
    click_model(&mut h, high);
    assert_eq!((lit(&h), contour_form(&mut h).picked().len()), (Some(2), 2));
    // A point picked for a height is the height's, and leaves the openings as they are; and a
    // height no longer waits for one when another tab is opened.
    let two = contour_form(&mut h).params()["contour"]["openings"].clone();
    form_tab(&mut h, "heights");
    contour_form(&mut h).heights.pick("top");
    h.frames(3);
    click_model(&mut h, [30.0, 35.0, 20.0]);
    let form = contour_form(&mut h);
    assert!(!form.heights.picking() && form.params()["heights"]["top"]["at"].is_array(), "{}", form.params());
    assert_eq!(form.params()["contour"]["openings"], two);
    form.heights.pick("top");
    h.frames(3);
    form_tab(&mut h, "geometry");
    assert!(!contour_form(&mut h).heights.picking());
    assert_eq!((picking(&h), lit(&h), contour_form(&mut h).params()["contour"]["openings"].clone()), (true, Some(2), two));
}

#[test]
fn contour_says_what_a_row_is_for_over_its_name_and_over_its_box() {
    let mut h = harness();
    block(&mut h);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    add_mill(&mut h, true);
    ribbon(&mut h, "cam.op.contour");
    // A length's, a choice's and a feed's, whose row is made another way.
    for (tab, row, boxed, help) in [
        ("passes", "manufacture.face_stepdown", "dialog:length:", "manufacture.help_stepdown"),
        ("passes", "manufacture.contour_direction", "dialog:", "manufacture.help_direction"),
        ("tool", "manufacture.face_feed", "dialog:", "manufacture.help_feed"),
    ] {
        form_tab(&mut h, tab);
        let name = h.widget(tr(row)).unwrap_or_else(|| panic!("{row}"));
        for at in [json!(name), json!({"handle": format!("{boxed}{}", tr(row))})] {
            h.step(&json!({"move": {"handle": "dialog:form_tab:linking"}})).unwrap();
            h.frames(60);
            assert_eq!(h.widgets(tr(help)).len(), 0, "{row}, the pointer elsewhere");
            h.step(&json!({"move": at})).unwrap_or_else(|e| panic!("{row}: {e}"));
            // A second over it.
            h.frames(60);
            assert_eq!(h.widgets(tr(help)).len(), 1, "{row}, at {at}");
        }
    }
}

#[test]
fn what_is_typed_stays_in_its_field_when_it_comes_in_one_frame_with_tabs() {
    use egui::{Event, Key, Modifiers};
    let key = |key: Key, modifiers: Modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    let (tab, back) = (key(Key::Tab, Modifiers::NONE), key(Key::Tab, Modifiers::SHIFT));
    let text = |text: &str| Event::Text(text.into());
    // Contour's form on its speed and feeds, with the speed's text selected as a click and Ctrl+A
    // leave it. A slow frame takes all of the keys pressed while the one before it was drawn.
    let typed = |events: Vec<Event>| -> (f64, f64, f64) {
        let mut h = harness();
        block(&mut h);
        h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
        add_mill(&mut h, true);
        ribbon(&mut h, "cam.op.contour");
        h.step(&json!({"click": {"handle": format!("dialog:{}", tr("manufacture.face_spindle_speed"))}})).unwrap();
        h.frames(3);
        h.step(&json!({"key": "A", "cmd": true})).unwrap();
        h.frames(3);
        h.app.synthetic.extend(events);
        h.frames(20);
        let form = contour_form(&mut h);
        (form.rpm, form.feed, form.feed / form.rpm / 4.0)
    };
    // The speed, and Tab: the speed is what was typed, and the feed follows it as it does when
    // it is typed slowly (the same each time, as 4 flutes at the tool's 0.05 mm a tooth).
    let mut wrong = Vec::new();
    let mut check = |what: &str, got: (f64, f64, f64), want: (f64, f64)| {
        if (got.0 - want.0).abs() > 1e-6 || (got.1 - want.1).abs() > 1e-6 {
            wrong.push(format!("{what}: {} rev/min and {} mm/min, not {} and {}", got.0, got.1, want.0, want.1));
        }
    };
    let slow = typed(vec![text("5000")]);
    assert_eq!(slow.0, 5000.0);
    check("a speed and Tab", typed(vec![text("5000"), tab.clone()]), (5000.0, slow.1));
    // The speed, Tab, the feed and Tab: each in its own field, the feed in place of the one there.
    let both = vec![text("5000"), tab.clone(), text("600"), tab.clone()];
    check("a speed, Tab, a feed and Tab", typed(both), (5000.0, 600.0));
    // A digit at a time, as keys give them.
    let digits = vec![text("5"), text("0"), text("0"), text("0"), tab.clone(), text("6"), text("0"), text("0"), tab.clone()];
    check("the same a digit at a time", typed(digits), (5000.0, 600.0));
    // On to the feed and back, and another speed in place of the first.
    let there_and_back = vec![text("5000"), tab, text("600"), back, text("7000")];
    check("a speed, Tab, a feed, Shift+Tab and another speed", typed(there_and_back), (7000.0, 600.0));
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn what_is_typed_stays_in_its_field_however_its_keys_fall_into_frames() {
    // The control channel's own events, a key with its release, as a script's are: pushed as it
    // pushes them, as the harness's own calls draw frames until they are taken. Between one key and
    // the next the app draws some frames, or only runs its logic, as it does for a request while the
    // window waits to be drawn (or is covered): then no pass takes the input, and eframe gives it to
    // the app's hook again in front of what has come since.
    let mut h = harness();
    h.app.preferences.manufacture_units = "in".into();
    block(&mut h);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    add_mill(&mut h, true);
    // How often only the logic is run between two keys, and how many frames are drawn after that.
    let between = [(0, 0), (0, 1), (0, 3), (1, 0), (2, 1)];
    let mut wrong = Vec::new();
    for way in 0..between.len().pow(3) {
        let gaps = [0, 1, 2].map(|k| between[way / between.len().pow(k) % between.len()]);
        ribbon(&mut h, "cam.op.contour");
        h.step(&json!({"click": {"handle": format!("dialog:{}", tr("manufacture.face_spindle_speed"))}})).unwrap();
        h.frames(3);
        h.step(&json!({"key": "A", "cmd": true})).unwrap();
        h.frames(3);
        let mut pending: Vec<egui::Event> = Vec::new();
        let none = egui::Modifiers::NONE;
        let tab = |pressed| egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed, repeat: false, modifiers: none };
        let tab = || vec![egui::Event::ModifiersChanged(none), tab(true), tab(false), egui::Event::ModifiersChanged(none)];
        let text = |text: &str| vec![egui::Event::Text(text.into())];
        for (events, (logic, frames)) in [text("5000"), tab(), text("20")].into_iter().zip(gaps) {
            h.app.synthetic.extend(events);
            for _ in 0..logic {
                let mut raw = egui::RawInput { events: std::mem::take(&mut pending), ..Default::default() };
                h.app.raw_input_hook(&mut raw);
                pending = raw.events;
            }
            for _ in 0..frames {
                h.frame_with(std::mem::take(&mut pending));
            }
        }
        h.app.synthetic.extend(tab());
        h.frame_with(std::mem::take(&mut pending));
        h.frames(20);
        let form = contour_form(&mut h);
        if (form.rpm - 5000.0).abs() > 1e-6 || (form.feed - 508.0).abs() > 1e-6 {
            wrong.push(format!("logic alone and frames {gaps:?}: {} rev/min, {} mm/min", form.rpm, form.feed));
        }
        press(&mut h, "Cancel");
    }
    assert!(wrong.is_empty(), "{} of 125: {:#?}", wrong.len(), &wrong[..wrong.len().min(8)]);
}

#[test]
fn contour_says_that_nothing_holds_the_part_by_the_depth_it_cuts_to() {
    let mut h = harness();
    block(&mut h);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    add_mill(&mut h, true);
    ribbon(&mut h, "cam.op.contour");
    let lowest = |h: &mut Harness| {
        let levels = contour_form(h).worked.get().map(|(_, preview)| preview.numbers["levels"].clone()).unwrap();
        levels.as_array().and_then(|levels| levels.last()?.as_f64()).unwrap()
    };
    let loose = |h: &Harness| h.widget(tr("manufacture.contour_loose")).is_some();
    // The block's bottom is at Z -21, and it is cut down to there unless something else is said.
    assert_eq!((lowest(&mut h), loose(&h)), (-21.0, true));
    // Down to Z -5 the part stands on what is under it.
    contour_form(&mut h).heights.set("bottom", "z", -5.0);
    h.frames(3);
    assert_eq!((lowest(&mut h), loose(&h)), (-5.0, false));
    // At the model's bottom: all the way down again, with nothing to hold it.
    contour_form(&mut h).heights.set("bottom", "model_bottom", 0.0);
    h.frames(3);
    assert_eq!((lowest(&mut h), loose(&h)), (-21.0, true));
    // And 5 above it leaves the part standing.
    contour_form(&mut h).heights.set("bottom", "model_bottom", 5.0);
    h.frames(3);
    assert_eq!((lowest(&mut h), loose(&h)), (-16.0, false));
}

#[test]
fn contour_takes_passes_sideways_and_keeps_its_tabs_for_one() {
    use std::f64::consts::PI;
    let mut h = harness();
    // The block (60 x 40 x 20) with a 10 mm end mill (T1).
    block(&mut h);
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.contour");
    h.frames(3);
    // One pass as it opens, with its tabs offered and no stepover to ask for.
    let round = |h: &mut Harness| contour_form(h).worked.get().and_then(|(_, preview)| preview.numbers["round"].as_f64()).unwrap();
    let form = contour_form(&mut h);
    assert_eq!((form.passes, form.stepover, form.typed_stepover), (1, 4.0, false));
    assert!((round(&mut h) - (200.0 + 10.0 * PI)).abs() < 1e-6);
    assert!(on_any_tab(&mut h, tr("manufacture.contour_passes")) && on_any_tab(&mut h, tr("manufacture.contour_tabs")));
    assert!(!on_any_tab(&mut h, tr("manufacture.face_stepover")) && !on_any_tab(&mut h, tr("manufacture.contour_passes_note")));
    // All the way down nothing holds the part, and the form says so; down to a shoulder's floor
    // the part stands where it was, and the form does not.
    assert!(h.widget(tr("manufacture.contour_loose")).is_some());
    contour_form(&mut h).heights.set("bottom", "z", -9.0);
    h.frames(3);
    assert!(h.widget(tr("manufacture.contour_loose")).is_none());
    contour_form(&mut h).heights.set("bottom", "feature", 0.0);
    h.frames(3);
    assert!(h.widget(tr("manufacture.contour_loose")).is_some());
    // Three passes: 5, 9 and 13 out from the block, four tenths of the tool apart. The stepover
    // is asked for, the tabs are not, and what the form would send has no tabs in it.
    let form = contour_form(&mut h);
    (form.passes, form.tabs) = (3, 4);
    h.frames(3);
    assert!((round(&mut h) - (600.0 + 54.0 * PI)).abs() < 1e-6, "{}", round(&mut h));
    form_tab(&mut h, "passes");
    assert!(h.widget(tr("manufacture.face_stepover")).is_some() && h.widget(tr("manufacture.contour_passes_note")).is_some());
    assert!(!on_any_tab(&mut h, tr("manufacture.contour_tabs")));
    assert_eq!(contour_form(&mut h).params()["contour"], json!({"direction": "climb", "passes": 3}));
    // A stepover typed is kept; the default is left to the command.
    let form = contour_form(&mut h);
    (form.stepover, form.typed_stepover) = (2.5, true);
    h.frames(3);
    assert!((round(&mut h) - (600.0 + 2.0 * PI * (5.0 + 7.5 + 10.0))).abs() < 1e-6, "{}", round(&mut h));
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0]["operation"]["contour"].clone();
    assert_eq!((kept["passes"].clone(), kept["stepover"].clone(), kept["tabs"].clone()), (json!(3), json!(2.5), json!(null)));
    // Changed from its row it has its passes and, made with them, no tabs; back to one pass
    // the tabs can be had again.
    row_menu(&mut h, "Contour 1 (T1)", "manufacture.edit");
    let form = contour_form(&mut h);
    assert_eq!((form.passes, form.stepover, form.typed_stepover, form.tabs), (3, 2.5, true, 0));
    (form.passes, form.tabs) = (1, 4);
    h.frames(3);
    assert!(h.widget(tr("manufacture.contour_tabs")).is_some());
    press(&mut h, "OK");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0]["operation"]["contour"].clone();
    assert_eq!(
        (kept["passes"].clone(), kept["stepover"].clone(), kept["tabs"].clone()),
        (json!(null), json!(null), json!({"count": 4, "width": null, "height": null}))
    );
}

#[test]
fn drill_feeds_a_reamers_holes_in_and_back_out() {
    let mut h = harness();
    // The block with two holes of 10 through it, a 10 mm drill (T1) and a 10 mm reamer (T2).
    block(&mut h);
    for x in [15, 45] {
        h.app.run("solid.cylinder", json!({"diameter": 10, "height": 30, "base": [x, 20, -5], "operation": "cut"})).unwrap();
    }
    add_tool(&mut h, "drill", 10.0);
    add_tool(&mut h, "reamer", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.drill");
    h.frames(3);
    // As it opens: the drill, though the reamer is as wide (a reamer is never picked for a
    // hole by its width), and a plain drilling cycle.
    let form = drill_form(&mut h);
    assert_eq!((form.tool, word(&CYCLES, form.cycle), form.picked_cycle), (0, "drill", false));
    // The reamer picked: its holes are fed in and fed back out, with no peck to ask for.
    let form = drill_form(&mut h);
    (form.tool, form.picked_tool) = (1, true);
    h.frames(3);
    let form = drill_form(&mut h);
    assert_eq!(word(&CYCLES, form.cycle), "ream");
    assert_eq!(form.params()["drill"]["cycle"], json!({"type": "ream", "dwell": 0.0}));
    form_tab(&mut h, "passes");
    assert!(h.widget(tr("manufacture.drill_peck")).is_none() && h.widget(tr("manufacture.drill_cycle")).is_some());
    // Back to the drill, it drills again; a cycle picked by hand stays whatever the tool.
    drill_form(&mut h).tool = 0;
    h.frames(3);
    assert_eq!(word(&CYCLES, drill_form(&mut h).cycle), "drill");
    let form = drill_form(&mut h);
    (form.tool, form.cycle, form.picked_cycle) = (1, 1, true);
    h.frames(3);
    assert_eq!(word(&CYCLES, drill_form(&mut h).cycle), "peck");
    let form = drill_form(&mut h);
    (form.cycle, form.picked_cycle) = (3, false);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0].clone();
    assert_eq!((kept["tool"].as_u64(), kept["operation"]["drill"]["cycle"].clone()), (Some(2), json!({"type": "ream", "dwell": 0.0})));
    // Changed from its row it is still a reamed hole.
    row_menu(&mut h, "Drill 1 (T2)", "manufacture.edit");
    let form = drill_form(&mut h);
    assert_eq!((word(&CYCLES, form.cycle), form.picked_cycle), ("ream", true));
    press(&mut h, "OK");
    assert_eq!(data(&mut h)["setups"][0]["operations"][0]["operation"]["drill"]["cycle"], json!({"type": "ream", "dwell": 0.0}));
}

fn slot_form(h: &mut Harness) -> &mut SlotForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Slot(form)) => form,
        _ => panic!("Slot is not open"),
    }
}

/// The app in Manufacture on a 100 x 80 x 20 plate with two slots drawn the way a user draws
/// them, a slot in a sketch cut with an extrude: one 10 wide and 6 deep from the plate's top, 40
/// between the centres of its ends, and one 12 wide through the plate, 30 between its centres.
/// The plate is made in Design, where sketches are drawn.
fn slotted_plate() -> Harness {
    let mut h = Harness::new();
    h.app.preferences.manufacture_units = "design".into();
    h.app.home.open = false;
    let mut run = |command: &str, params: Value| {
        h.app.run(command, params).unwrap_or_else(|e| panic!("{command}: {e}"));
    };
    run("solid.box", json!({"length": 100, "width": 80, "height": 20, "corner": [0, 0, 0], "body_name": "Plate"}));
    run("sketch.create", json!({"plane": "XY", "offset": 20}));
    run("sketch.slot.center_to_center", json!({"p0": [20, 15], "p1": [60, 15], "width": 10}));
    run("sketch.finish", json!({}));
    run("solid.extrude", json!({"distance": 6, "direction": "negative", "operation": "cut", "profiles": "all"}));
    run("sketch.create", json!({"plane": "XY"}));
    run("sketch.slot.center_to_center", json!({"p0": [85, 30], "p1": [85, 60], "width": 12}));
    run("sketch.finish", json!({}));
    run("solid.extrude", json!({"through_all": true, "direction": "symmetric", "operation": "cut", "profiles": "all"}));
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.frames(2);
    h
}

#[test]
fn slot_offers_the_slots_found_and_the_widest_tool_that_goes_into_them() {
    let mut h = harness();
    // No slots to find in a plain block: the form says what a slot is. Slot is in the Milling
    // panel's menu, with Bore.
    block(&mut h);
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    assert!(crate::scenario::handle_at("toolbar:cam.op.slot").is_none(), "no button of its own");
    panel_menu(&mut h, "MILLING", "cam.op.slot");
    assert_eq!(open(&h), "slot");
    assert!(h.widget(tr("manufacture.slot_none")).is_some());
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"].clone()), ("slot", json!([])));
    press(&mut h, "Cancel");

    // The plate's two slots, the one through it first. T1 is a 10 mm end mill, T2 a 12 mm one
    // and T3 a 20 mm one.
    let mut h = slotted_plate();
    for diameter in [10.0, 12.0, 20.0] {
        add_tool(&mut h, "flat_end_mill", diameter);
    }
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    panel_menu(&mut h, "MILLING", "cam.op.slot");
    let form = slot_form(&mut h);
    let found: Vec<(bool, f64, f64, f64)> = form.slots().iter().map(|s| (s.through, s.width, s.length, s.depth)).collect();
    assert_eq!(found, vec![(true, 12.0, 30.0, 20.0), (false, 10.0, 40.0, 6.0)]);
    // Both at once, to begin with: the widest tool that goes into both is the 10 mm one, which
    // leaves a millimetre on each wall of the wider slot, and the form says so.
    assert_eq!((form.slot, form.tool, form.picked().len()), (0, 0, 2));
    assert_eq!(form.params()["slot"]["slots"].as_array().map(Vec::len), Some(2));
    let notes = form.worked.get().map(|(_, preview)| preview.notes.join(" ")).unwrap_or_default();
    assert!(notes.contains("1.000 mm stays on each wall"), "{notes}");
    form_tab(&mut h, "geometry");
    assert!(h.widget(tr("manufacture.slot_note")).is_some() && h.widget(tr("manufacture.slot_tool_wide")).is_none());
    // One bottom row, its Bottom height (decision 0073), and no box of its own.
    form_tab(&mut h, "heights");
    assert!(h.widget("Cut down to Z").is_none() && h.widget(tr("manufacture.height_bottom")).is_some());
    // The one through the part alone: the 12 mm tool, as wide as it, down to the part's bottom
    // unless a Z is chosen for its bottom: a millimetre under it breaks through.
    slot_form(&mut h).slot = 1;
    h.frames(3);
    let form = slot_form(&mut h);
    assert_eq!((form.tool, form.picked().len(), form.stepdown, form.heights.bottom_z()), (1, 1, 6.0, None));
    assert!(form.worked.get().is_some_and(|(_, preview)| preview.notes.is_empty()));
    let last_level = |h: &mut Harness| slot_form(h).worked.get().and_then(|(_, preview)| preview.numbers["levels"][0].as_array()?.last()?.as_f64());
    assert!(last_level(&mut h).is_some_and(|z| (z + 21.0).abs() < 1e-6));
    slot_form(&mut h).heights.set("bottom", "z", -22.0);
    h.frames(3);
    assert_eq!((slot_form(&mut h).params()["slot"]["bottom"].as_f64(), last_level(&mut h)), (Some(-22.0), Some(-22.0)));
    // The blind one alone: the 10 mm tool again, in two levels, and its own bottom again.
    slot_form(&mut h).slot = 2;
    h.frames(3);
    let form = slot_form(&mut h);
    assert_eq!((form.tool, form.stepdown, form.heights.bottom_z()), (0, 5.0, None));
    let levels = form.worked.get().map(|(_, preview)| preview.numbers["levels"][0].as_array().map_or(0, Vec::len));
    assert_eq!(levels, Some(2));
    assert!(h.widget(tr("manufacture.contour_levels")).is_some());
    // A tool picked by hand that is wider than the slot: the form says so, and nothing is made.
    let form = slot_form(&mut h);
    (form.tool, form.picked_tool) = (2, true);
    h.frames(3);
    assert!(h.widget(tr("manufacture.slot_tool_wide")).is_some());
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"].clone()), ("slot", json!([])));
    // The 10 mm tool again, and Create makes the operation on that slot.
    slot_form(&mut h).tool = 0;
    h.frames(3);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0].clone();
    assert_eq!((kept["name"].as_str(), kept["tool"].as_u64(), kept["operation"]["kind"].as_str()), (Some("Slot 1"), Some(1), Some("slot")));
    assert_eq!(kept["operation"]["slot"]["slots"].as_array().map(Vec::len), Some(1));
    assert_eq!(kept["operation"]["slot"]["stepdown"], Value::Null);
    // Changed from its row, its slots stay the ones it has, and a stepdown typed is kept.
    row_menu(&mut h, "Slot 1 (T1)", "manufacture.edit");
    assert_eq!(open(&h), "slot");
    let form = slot_form(&mut h);
    (form.stepdown, form.typed_stepdown) = (2.0, true);
    h.frames(3);
    let levels = slot_form(&mut h).worked.get().map(|(_, preview)| preview.numbers["levels"][0].as_array().map_or(0, Vec::len));
    assert_eq!(levels, Some(4));
    press(&mut h, "OK");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let after = data(&mut h)["setups"][0]["operations"][0]["operation"]["slot"].clone();
    assert_eq!((after["slots"].clone(), after["stepdown"].as_f64()), (kept["operation"]["slot"]["slots"].clone(), Some(2.0)));
}

#[test]
fn bore_goes_to_the_bottom_typed_to_break_through() {
    let mut h = harness();
    // The block with a hole of 24 through it and a 20 mm end mill (T1): in the WCS the block's
    // bottom is at Z -21.
    block(&mut h);
    h.app.run("solid.cylinder", json!({"diameter": 24, "height": 30, "base": [18, 20, -5], "operation": "cut"})).unwrap();
    add_tool(&mut h, "flat_end_mill", 20.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.bore");
    h.frames(3);
    // The hole goes through: its bottom is left to the command, which takes the part's (Z -21), until a Z is chosen for it
    // on the Heights tab (decision 0073: no box of its own).
    let form = bore_form(&mut h);
    assert_eq!((form.heights.bottom_z(), form.params()["contour"]["bottom"].clone()), (None, json!(null)));
    let last = |h: &mut Harness| bore_form(h).worked.get().and_then(|(_, preview)| preview.numbers["levels"].as_array()?.last()?.as_f64());
    assert!(last(&mut h).is_some_and(|z| (z + 21.0).abs() < 1e-9), "{:?}", last(&mut h));
    form_tab(&mut h, "heights");
    assert!(h.widget("Cut down to Z").is_none() && h.widget(tr("manufacture.height_bottom")).is_some());
    // Half a millimetre under the part: the helix goes that far, and the operation keeps it as its own bottom.
    bore_form(&mut h).heights.set("bottom", "z", -21.5);
    h.frames(3);
    assert_eq!(last(&mut h), Some(-21.5));
    assert_eq!(bore_form(&mut h).params().get("heights"), None);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    assert_eq!(data(&mut h)["setups"][0]["operations"][0]["operation"]["contour"]["bottom"], json!(-21.5));
}

fn library_form(h: &mut Harness) -> &mut LibraryForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Library(form)) => form,
        _ => panic!("the tool library is not open"),
    }
}

/// The numbers of the tools the open tool library lists, in its order.
fn listed(h: &Harness) -> Vec<u32> {
    match &h.app.manufacture_workspace.dialog {
        Some(Dialog::Library(form)) => form.rows(&h.app).iter().map(|row| row.number).collect(),
        _ => panic!("the tool library is not open"),
    }
}

/// A click on something the open window has a handle for.
fn click(h: &mut Harness, handle: &str) {
    h.step(&json!({"click": {"handle": handle}})).unwrap_or_else(|e| panic!("{handle}: {e}"));
    h.frames(3);
}

#[test]
fn the_tool_library_lists_searches_sorts_and_changes_the_designs_tools() {
    let mut h = harness();
    // The block with a 20 mm end mill (T1) that a facing uses, a 6 mm drill (T2) and a 10 mm
    // end mill (T3).
    block(&mut h);
    add_tool(&mut h, "flat_end_mill", 20.0);
    add_tool(&mut h, "drill", 6.0);
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    h.app.run("cam.op.face", json!({"setup": "setup-1", "tool": 1})).unwrap();
    // On the ribbon's Manage panel, beside Add Tool: the design's tools, by number.
    assert_eq!(crate::workspace::destination(solidcraft_engine::find_command("cam.tool.list").unwrap()), Some(("MANUFACTURE", "MANAGE")));
    ribbon(&mut h, "cam.tool.list");
    assert_eq!((open(&h), listed(&h)), ("library", vec![1, 2, 3]));
    assert!(h.widget(tr("manufacture.library_pick")).is_some());
    // Searched by words, each of which must be found.
    library_form(&mut h).search = "flat".into();
    h.frames(3);
    assert_eq!(listed(&h), vec![1, 3]);
    // Sorted by a click on a heading: the diameter, the smallest first, then the largest first,
    // then as listed again.
    click(&mut h, "manufacture:library:sort:3");
    assert_eq!(listed(&h), vec![3, 1]);
    click(&mut h, "manufacture:library:sort:3");
    assert_eq!(listed(&h), vec![1, 3]);
    click(&mut h, "manufacture:library:sort:3");
    assert_eq!((listed(&h), library_form(&mut h).sort.1), (vec![1, 3], crate::ui_kit::Sort::Listed));
    // A click picks a tool. Delete is refused while an operation uses it, and the window says why.
    click(&mut h, "manufacture:library:tool:1");
    assert_eq!(library_form(&mut h).picked, Some(1));
    assert!(h.widget(tr("manufacture.library_pick")).is_none());
    click(&mut h, "manufacture:library:delete");
    assert!(library_form(&mut h).error.is_some(), "a tool in use is not deleted");
    assert_eq!(data(&mut h)["tools"].as_array().map(Vec::len), Some(3));
    // The 10 mm end mill is not used: it goes, and nothing is picked any more.
    click(&mut h, "manufacture:library:tool:3");
    click(&mut h, "manufacture:library:delete");
    assert_eq!((data(&mut h)["tools"].as_array().map(Vec::len), listed(&h)), (Some(2), vec![1]));
    assert_eq!((library_form(&mut h).picked, library_form(&mut h).error.clone()), (None, None));
    // Add Tool opens its form in the window's place, and the window comes back when the form
    // closes, with its search and with the new tool.
    click(&mut h, "manufacture:library:add");
    assert_eq!(open(&h), "tool");
    tool_form(&mut h).diameter = 8.0;
    press(&mut h, "Create");
    assert_eq!(open(&h), "library", "{:?}", h.app.status);
    assert_eq!(library_form(&mut h).search, "flat");
    assert_eq!((listed(&h).len(), data(&mut h)["tools"].as_array().map(Vec::len)), (2, Some(3)));
    // A tool's own form is opened from its row, and comes back here too, changed or not.
    click(&mut h, "manufacture:library:tool:1");
    click(&mut h, "manufacture:library:edit");
    assert_eq!(open(&h), "tool");
    press(&mut h, "Cancel");
    assert_eq!(open(&h), "library");
    // A form started from the ribbon while one of the window's is open does not bring the
    // window back when it closes.
    click(&mut h, "manufacture:library:add");
    ribbon(&mut h, "cam.setup.create");
    assert_eq!(open(&h), "setup");
    press(&mut h, "Cancel");
    assert_eq!(open(&h), "none");
    // Export Tool Library writes the design's three tools to a file and leaves the window open.
    ribbon(&mut h, "cam.tool.list");
    assert_eq!((open(&h), listed(&h)), ("library", vec![1, 2, 3]));
    click(&mut h, "manufacture:library:export");
    h.frames(5);
    let file = h.dir.join(file_name(&format!("{} tools", h.app.session.doc.name), "tools", "json"));
    assert!(file.exists() && open(&h) == "library", "{}: {:?}", file.display(), h.app.status);
    // Import Tools opens its form in the window's place too, and the window comes back when it
    // closes: with the drill, deleted since, in the list again once it is imported, and as it
    // was when nothing is.
    click(&mut h, "manufacture:library:tool:2");
    click(&mut h, "manufacture:library:delete");
    assert_eq!(listed(&h), vec![1, 3]);
    click(&mut h, "manufacture:library:import");
    assert_eq!(open(&h), "import");
    import_form(&mut h).path = file.to_string_lossy().to_string();
    h.frames(3);
    assert_eq!(import_form(&mut h).picked.iter().copied().collect::<Vec<_>>(), vec![1]);
    press(&mut h, "Import");
    assert_eq!((open(&h), listed(&h)), ("library", vec![1, 2, 3]), "{:?}", h.app.status);
    click(&mut h, "manufacture:library:import");
    assert_eq!(open(&h), "import");
    press(&mut h, "Cancel");
    assert_eq!((open(&h), listed(&h)), ("library", vec![1, 2, 3]));
    // Close closes it.
    press(&mut h, "Close");
    assert_eq!(open(&h), "none");
}

#[test]
fn post_process_offers_the_stop_between_tools_where_the_post_has_one() {
    let mut h = harness();
    // The block with a 20 mm end mill (T1), the vise setup and a facing.
    faced(&mut h);
    ribbon(&mut h, "cam.post");
    // The Haas post, as the form opens: the tick is there, and on.
    assert!(h.widget(tr("manufacture.post_optional_stop")).is_some());
    assert_eq!(post_form(&mut h).params()["optional_stop"], json!(true));
    // Unticked, the program is asked for none.
    post_form(&mut h).optional_stop = false;
    h.frames(2);
    assert_eq!(post_form(&mut h).params()["optional_stop"], json!(false));
    // The NIST post has no word for an optional stop: there is nothing to tick.
    let reference = post_form(&mut h).post_index("rs274").unwrap();
    post_form(&mut h).post = reference;
    h.frames(3);
    assert!(h.widget(tr("manufacture.post_optional_stop")).is_none());
    press(&mut h, "Cancel");
    assert_eq!(open(&h), "none");
}

#[test]
fn post_process_and_its_report_say_what_to_check_before_the_rest() {
    let mut h = harness();
    // The block faced, and a drill (T2) that is faster than the mill turns, whose speed is brought down, which is worth
    // knowing. It drills a hole that the block does not have, which is to be checked.
    faced(&mut h);
    add_tool(&mut h, "drill", 6.0);
    let mut fast = data(&mut h)["tools"].as_array().unwrap().iter().find(|tool| tool["number"] == 2).cloned().unwrap();
    fast["cutting_data"] = json!([{"material": "aluminium", "surface_speed": 900.0, "chip_load": 0.05, "plunge_factor": 0.5, "ramp_factor": 0.5}]);
    fast["overrides"] = json!({"rpm": null, "feed": null});
    h.app.run("cam.tool.edit", json!({"number": 2, "tool": fast})).unwrap();
    h.app
        .run("cam.op.drill", json!({"setup": "setup-1", "tool": 2, "drill": {"holes": [[0, 0]], "depth": 5, "cycle": {"type": "drill", "dwell": 0}}}))
        .unwrap();
    ribbon(&mut h, "cam.post");
    h.frames(3);
    let (notes, warnings) = post_form(&mut h).worked.get().map(|(_, program)| (program.notes.clone(), program.warnings.clone())).unwrap();
    let rest: Vec<String> = notes.iter().filter(|note| !warnings.contains(note)).cloned().collect();
    assert!(warnings.iter().any(|said| said.starts_with("The simulation found 1 move(s) that cut into the part")), "{warnings:?}");
    assert!(!rest.is_empty(), "{notes:?}");
    let in_order = |h: &Harness, what: &str| {
        let height = |said: &String| h.widget(&shown(said)).unwrap_or_else(|| panic!("{what}: not shown: {said}"))[1];
        let last = warnings.iter().map(height).fold(f64::NEG_INFINITY, f64::max);
        let first = rest.iter().map(height).fold(f64::INFINITY, f64::min);
        assert!(last < first, "{what}: {warnings:?} down to {last}, {rest:?} from {first}");
    };
    in_order(&h, "the form");
    // It is saved all the same, and the window that says so says them in the same way.
    press(&mut h, "Save Program…");
    h.frames(5);
    assert_eq!(open(&h), "posted", "{:?}", h.app.status);
    in_order(&h, "the report");
}

#[test]
fn post_process_shows_the_program_it_would_save() {
    let mut h = harness();
    // The block faced with a 20 mm end mill (T1) and drilled once with a 6 mm drill (T2).
    faced(&mut h);
    add_tool(&mut h, "drill", 6.0);
    h.app
        .run("cam.op.drill", json!({"setup": "setup-1", "tool": 2, "drill": {"holes": [[0, 0]], "depth": 5, "cycle": {"type": "drill", "dwell": 0}}}))
        .unwrap();
    ribbon(&mut h, "cam.post");
    // The program as Save Program... would write it: the command's own, its lines counted, its
    // tools and its operations named where the form opens on it.
    let (lines, text) = post_form(&mut h).worked.get().map(|(_, program)| (program.lines, program.text.clone())).unwrap();
    let params = post_form(&mut h).params();
    let posted = h.app.run("cam.post", params).unwrap();
    assert_eq!((Some(text.as_str()), Some(lines as u64)), (posted["text"].as_str(), posted["lines"].as_u64()));
    assert!(h.widget(&solidcraft_ui_text::format("manufacture.post_program_lines", &[("lines", &lines.to_string())])).is_some());
    for line in ["(T1 20 MM FLAT END MILL - DIA 20.)", "(T2 6 MM DRILL - DIA 6.)", "(FACE 1)", "T1 M6 (20 MM FLAT END MILL)"] {
        assert!(h.widget(line).is_some(), "{line}:\n{text}");
    }
    // The pane scrolls with the wheel, to the program's last line and back to its first.
    assert!(h.widget("M30").is_none(), "the end is out of view as the form opens:\n{text}");
    let at = h.widget("(FACE 1)").map(|at| egui::pos2(at[0] as f32, at[1] as f32)).unwrap();
    let wheel = |h: &mut Harness, turn: f32| {
        for _ in 0..40 {
            h.app.synthetic.push(egui::Event::PointerMoved(at));
            h.app.synthetic.push(egui::Event::MouseWheel {
                source: egui::MouseWheelSource::Unknown,
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, turn),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
            });
            h.frames(2);
        }
        // egui's smoothed scrolling runs on for some frames after the last wheel event.
        h.frames(30);
    };
    wheel(&mut h, -400.0);
    assert!(h.widget("M30").is_some() && h.widget("(FACE 1)").is_none(), "the wheel reaches the end of the program");
    wheel(&mut h, 400.0);
    assert!(h.widget("M30").is_none() && h.widget("(FACE 1)").is_some(), "and comes back to its start");
    // It follows the form: without the stop it is a line shorter, in inches it says so, and
    // for another controller it is that controller's.
    post_form(&mut h).optional_stop = false;
    h.frames(2);
    assert_eq!(post_form(&mut h).worked.get().map(|(_, program)| program.lines), Some(lines - 1));
    post_form(&mut h).units = 1;
    h.frames(2);
    assert!(h.widget("G17 G40 G49 G80 G90 G94 G20").is_some());
    let reference = post_form(&mut h).post_index("rs274").unwrap();
    post_form(&mut h).post = reference;
    h.frames(2);
    assert!(h.widget("(T1 20 mm Flat end mill - DIA 0.7874)").is_some());
    // Nothing left to post: the reason takes the program's place, and there is nothing to save.
    for id in ["op-1", "op-2"] {
        h.app.run("cam.op.edit", json!({"id": id, "suppressed": true})).unwrap();
    }
    h.frames(3);
    let why = post_form(&mut h).worked.trouble().unwrap_or_default().to_string();
    assert!(why.contains("no operations to post"), "{why:?}");
    assert!(h.widget(&shown(&why)).is_some() && h.widget("(T1 20 mm Flat end mill - DIA 0.7874)").is_none());
    press(&mut h, "Cancel");
    assert_eq!(open(&h), "none");
}

#[test]
fn pocket_takes_the_pockets_clicked_on_the_model() {
    let mut h = harness();
    // The plate's two pockets and a third, 30 x 10 and 5 deep, near another corner: in the list
    // the 60 x 40 one, the 30 x 10 one, then the round one of 16.
    pocketed_plate(&mut h);
    h.app.run("solid.box", json!({"length": 30, "width": 10, "height": 5, "corner": [65, 5, 15], "operation": "cut", "targets": ["Plate"]})).unwrap();
    add_tool(&mut h, "flat_end_mill", 6.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    // From above, where every floor faces the eye, and far enough back that the whole plate is
    // in the middle of the view, clear of the Browser and of the form.
    for view in ["top", "fit"] {
        h.step(&json!({"call": "ui.view", "params": {"view": view}})).unwrap();
    }
    let distance = h.call("ui.camera", json!({}))["result"]["distance"].as_f64().unwrap();
    h.step(&json!({"call": "ui.camera", "params": {"distance": 2.2 * distance}})).unwrap();
    h.frames(3);
    ribbon(&mut h, "cam.op.pocket");
    form_tab(&mut h, "geometry");
    let form = pocket_form(&mut h);
    let sizes: Vec<[f64; 2]> = form.pockets().iter().map(|pocket| pocket.size).collect();
    assert_eq!(sizes, vec![[60.0, 40.0], [30.0, 10.0], [16.0, 16.0]]);
    assert_eq!((form.pocket, form.picked().len(), form.picks.clone()), (0, 3, vec![]));
    // The form says its pockets can be clicked; the viewport picks for it once the pointer is
    // put to use on the model, and not before.
    assert!(!crate::manufacture_workspace::picking::active(&h.app) && h.widget(tr("manufacture.pocket_pick_hint")).is_some());
    let click = |h: &mut Harness, at: [f64; 3]| {
        h.step(&json!({"click": {"world": at}})).unwrap_or_else(|e| panic!("a click at {at:?}: {e}"));
        h.frames(3);
    };
    let (big, long, round, top) = ([50.0, 40.0, 14.0], [80.0, 10.0, 15.0], [10.0, 70.0, 16.0], [5.0, 40.0, 20.0]);
    // A click on the big pocket's floor: that pocket alone, the row's own choice of it.
    click(&mut h, big);
    let form = pocket_form(&mut h);
    assert_eq!((form.pocket, form.picked().len(), form.picks.clone(), form.pick_missed()), (1, 1, vec![], false));
    assert_eq!(form.picked()[0].size, [60.0, 40.0]);
    // A click on the round one adds it: two of the three, a choice the row gains.
    click(&mut h, round);
    let form = pocket_form(&mut h);
    assert_eq!((form.pocket, form.picks.clone(), form.picked().len()), (4, vec![0, 2], 2));
    assert_eq!(form.params()["pocket"]["pockets"].as_array().map(Vec::len), Some(2));
    assert!(h.widget("2 of 3, picked on the model").is_some());
    // A click on the plate's top is on no pocket: nothing changes, and the form says so.
    click(&mut h, top);
    let form = pocket_form(&mut h);
    assert_eq!((form.picks.clone(), form.pick_missed()), (vec![0, 2], true));
    assert!(h.widget(tr("manufacture.pocket_pick_missed")).is_some());
    // The big one's floor again takes it out: the round one alone.
    click(&mut h, big);
    let form = pocket_form(&mut h);
    assert_eq!((form.pocket, form.picks.clone(), form.picked()[0].size, form.pick_missed()), (3, vec![], [16.0, 16.0], false));
    // The round one's again: none is left picked, so it is all of them, as the form opened.
    click(&mut h, round);
    let form = pocket_form(&mut h);
    assert_eq!((form.pocket, form.picked().len(), form.picks.clone()), (0, 3, vec![]));
    // Every one picked, one after another, is all of them too.
    for at in [long, big, round] {
        click(&mut h, at);
    }
    let form = pocket_form(&mut h);
    assert_eq!((form.pocket, form.picked().len(), form.picks.clone()), (0, 3, vec![]));
    // A choice from the row's list is the choice: what was picked is forgotten, and the next
    // click picks afresh.
    h.step(&json!({"widget": "All 3 pockets"})).unwrap();
    h.frames(3);
    h.step(&json!({"widget": "30.00 × 10.00 × 5.00 mm"})).unwrap();
    h.frames(3);
    let form = pocket_form(&mut h);
    assert_eq!((form.pocket, form.picked().len(), form.picks.clone()), (2, 1, vec![]));
    click(&mut h, round);
    let form = pocket_form(&mut h);
    assert_eq!((form.pocket, form.picks.clone(), form.picked()[0].size), (3, vec![], [16.0, 16.0]));
    click(&mut h, big);
    let form = pocket_form(&mut h);
    assert_eq!((form.pocket, form.picks.clone()), (4, vec![0, 2]));
    // Created: the operation cuts the two picked, and the viewport no longer picks for a form.
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let made = data(&mut h)["setups"][0]["operations"][0]["operation"]["pocket"]["pockets"].clone();
    assert_eq!(made.as_array().map(Vec::len), Some(2), "{made}");
    assert!(!crate::manufacture_workspace::picking::active(&h.app) && h.app.dialog.is_none());
    // An operation being changed keeps its pockets: nothing is picked for it.
    row_menu(&mut h, "Pocket 1 (T1)", "manufacture.edit");
    assert_eq!(open(&h), "pocket");
    h.frames(2);
    assert!(!crate::manufacture_workspace::picking::active(&h.app) && h.widget(tr("manufacture.pocket_pick_hint")).is_none());
    press(&mut h, "Cancel");
    // Cancel, another command's form and leaving Manufacture all stop the picking.
    ribbon(&mut h, "cam.op.pocket");
    click(&mut h, big);
    assert!(crate::manufacture_workspace::picking::active(&h.app));
    press(&mut h, "Cancel");
    assert!(h.app.dialog.is_none());
    // A form opened again picks nothing until the pointer is put to use on the model again:
    // where it rests, on the ribbon's button, says nothing.
    ribbon(&mut h, "cam.op.pocket");
    h.frames(4);
    assert_eq!((open(&h), pocket_form(&mut h).pocket, h.app.dialog.is_none()), ("pocket", 0, true));
    click(&mut h, big);
    assert!(crate::manufacture_workspace::picking::active(&h.app));
    ribbon(&mut h, "cam.op.face");
    h.frames(2);
    assert_eq!((open(&h), h.app.dialog.is_none()), ("face", true));
    press(&mut h, "Cancel");
    ribbon(&mut h, "cam.op.pocket");
    click(&mut h, big);
    assert!(crate::manufacture_workspace::picking::active(&h.app));
    crate::workspace::enter(&mut h.app, "design").unwrap();
    h.frames(3);
    assert_eq!((open(&h), h.app.dialog.is_none()), ("none", true));
    // Escape closes the form, as it did before, and the picking goes with it.
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.frames(2);
    ribbon(&mut h, "cam.op.pocket");
    click(&mut h, big);
    assert_eq!((open(&h), pocket_form(&mut h).pocket, crate::manufacture_workspace::picking::active(&h.app)), ("pocket", 1, true));
    h.step(&json!({"key": "Escape"})).unwrap();
    h.frames(3);
    assert_eq!((open(&h), h.app.dialog.is_none()), ("none", true));
}

#[test]
fn drill_takes_the_holes_clicked_on_the_model() {
    let mut h = harness();
    // The block's holes, as the form lists them: three of 6 through it, two of 8 with flat
    // floors, the fourth of 6 under its counterbore, and the counterbore of 12. T1 is a 6 mm
    // drill and T2 an 8 mm one.
    holed(&mut h);
    add_tool(&mut h, "drill", 6.0);
    add_tool(&mut h, "drill", 8.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    // From the corner, far enough back that the block is in the middle of the view: the far
    // side of each hole's wall is seen through its mouth.
    for view in ["home", "fit"] {
        h.step(&json!({"call": "ui.view", "params": {"view": view}})).unwrap();
    }
    let distance = h.call("ui.camera", json!({}))["result"]["distance"].as_f64().unwrap();
    h.step(&json!({"call": "ui.camera", "params": {"distance": 2.2 * distance}})).unwrap();
    h.frames(3);
    ribbon(&mut h, "cam.op.drill");
    form_tab(&mut h, "geometry");
    let form = drill_form(&mut h);
    assert_eq!((form.group, form.holes.picks.clone(), form.groups().len()), (0, vec![], 4));
    assert_eq!(form.params()["drill"]["holes"], json!([[20.0, -10.0], [-20.0, 10.0], [20.0, 10.0]]));
    assert!(!crate::manufacture_workspace::picking::active(&h.app) && h.widget(tr("manufacture.hole_pick_hint")).is_some());
    // A point 2 mm down the far side of the wall of the hole at `x`, `y` of the block.
    let wall = |x: f64, y: f64, diameter: f64| {
        let across = std::f64::consts::FRAC_1_SQRT_2 * 0.5 * diameter;
        [x - across, y + across, 18.0]
    };
    let click = |h: &mut Harness, at: [f64; 3]| {
        h.step(&json!({"click": {"world": at}})).unwrap_or_else(|e| panic!("a click at {at:?}: {e}"));
        h.frames(3);
    };
    // One of the three through holes: that hole alone is drilled, and the form says so.
    click(&mut h, wall(50.0, 30.0, 6.0));
    let form = drill_form(&mut h);
    assert_eq!((form.group, form.holes.picks.clone(), form.holes.missed()), (0, vec![2], false));
    assert_eq!(form.params()["drill"]["holes"], json!([[20.0, 10.0]]));
    assert!(h.widget("1 of these 3, picked on the model.").is_some());
    // Another of them: two of the three.
    click(&mut h, wall(50.0, 10.0, 6.0));
    let form = drill_form(&mut h);
    assert_eq!((form.group, form.holes.picks.clone()), (0, vec![0, 2]));
    assert_eq!(form.params()["drill"]["holes"], json!([[20.0, -10.0], [20.0, 10.0]]));
    // The block's top is on no hole: nothing changes, and the form says so.
    click(&mut h, [30.0, 20.0, 20.0]);
    let form = drill_form(&mut h);
    assert_eq!((form.holes.picks.clone(), form.holes.missed()), (vec![0, 2], true));
    assert!(h.widget(tr("manufacture.hole_pick_missed")).is_some());
    // A hole of another size: its group is the one drilled now, that hole alone, with the
    // tool that suits it; the holes of 6 are picked no longer.
    click(&mut h, wall(30.0, 10.0, 8.0));
    let picked = h.app.dialog.as_ref().map(|d| d.inputs[0].items.len());
    let form = drill_form(&mut h);
    assert_eq!((form.group, form.holes.picks.clone(), form.tool, picked), (1, vec![0], 1, Some(1)));
    assert_eq!(form.params()["drill"]["holes"], json!([[0.0, -10.0]]));
    // The other hole of 8: both are every hole of the group, as the row's own choice of it is.
    click(&mut h, wall(30.0, 30.0, 8.0));
    let form = drill_form(&mut h);
    assert_eq!((form.group, form.holes.picks.clone()), (1, vec![]));
    assert!(h.widget(tr("manufacture.hole_pick_hint")).is_some());
    // The first again takes it out: the other alone.
    click(&mut h, wall(30.0, 10.0, 8.0));
    let form = drill_form(&mut h);
    assert_eq!((form.group, form.holes.picks.clone()), (1, vec![1]));
    // A choice from the row's list is the choice: what was picked is forgotten.
    drill_form(&mut h).group = 0;
    h.frames(3);
    let picked = h.app.dialog.as_ref().map(|d| d.inputs[0].items.len());
    let form = drill_form(&mut h);
    assert_eq!((form.group, form.holes.picks.clone(), form.tool, picked), (0, vec![], 0, Some(0)));
    // Created with one hole picked: the operation drills that hole, and the picking stops.
    click(&mut h, wall(10.0, 30.0, 6.0));
    assert_eq!(drill_form(&mut h).holes.picks, vec![1]);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    assert_eq!(data(&mut h)["setups"][0]["operations"][0]["operation"]["drill"]["holes"], json!([[-20.0, 10.0]]));
    assert!(h.app.dialog.is_none());
    // An operation being changed keeps its holes: nothing is picked for it.
    row_menu(&mut h, "Drill 1 (T1)", "manufacture.edit");
    assert_eq!(open(&h), "drill");
    h.frames(2);
    assert!(!crate::manufacture_workspace::picking::active(&h.app) && h.widget(tr("manufacture.hole_pick_hint")).is_none());
    press(&mut h, "Cancel");
    // From Drill's form to Pocket's and back, each picks its own things afresh.
    ribbon(&mut h, "cam.op.drill");
    click(&mut h, wall(50.0, 30.0, 6.0));
    assert_eq!(drill_form(&mut h).holes.picks, vec![2]);
    ribbon(&mut h, "cam.op.pocket");
    h.frames(2);
    assert_eq!((open(&h), h.app.dialog.is_none()), ("pocket", true), "the holes' picks went with their form");
    form_tab(&mut h, "geometry");
    click(&mut h, [30.0, 20.0, 20.0]);
    assert!(crate::manufacture_workspace::picking::active(&h.app) && pocket_form(&mut h).pick_missed());
    ribbon(&mut h, "cam.op.drill");
    h.frames(2);
    assert_eq!((drill_form(&mut h).holes.picks.clone(), h.app.dialog.is_none()), (vec![], true));
    press(&mut h, "Cancel");
    assert!(h.app.dialog.is_none());
}

#[test]
fn drill_takes_holes_of_any_size_and_points_clicked_on_the_model() {
    let mut h = harness();
    // The block's holes (`holed`): three of 6 through it, two of 8 with flat floors 10 deep, and
    // the fourth of 6 under the counterbore of 12. T1 is a 6 mm drill and T2 an 8 mm one.
    holed(&mut h);
    add_tool(&mut h, "drill", 6.0);
    add_tool(&mut h, "drill", 8.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.op.drill");
    // Holes picked on the model (decision 0040): none yet, and how to pick them. That there is something to pick is said
    // with every tab, and a click on it opens Geometry.
    drill_form(&mut h).geometry = 1;
    h.frames(3);
    form_tab(&mut h, "heights");
    assert!(h.widget(tr("manufacture.drill_own_bottoms")).is_some() && drill_form(&mut h).worked.trouble().is_some());
    assert!(h.widget(tr("manufacture.drill_depth")).is_none(), "each hole to its own bottom: no depth to type");
    press(&mut h, tr("manufacture.drill_pick_missing"));
    assert!(h.widget(tr("manufacture.drill_picked_none")).is_some() && h.widget(tr("manufacture.drill_picked_hint")).is_some());
    // A point 2 mm down the far side of the wall of the hole at `x`, `y` of the block.
    let wall = |x: f64, y: f64, diameter: f64| {
        let across = std::f64::consts::FRAC_1_SQRT_2 * 0.5 * diameter;
        [x - across, y + across, 18.0]
    };
    // A hole of 8 and one of 6, of two groups: both are drilled, each to its own bottom, with the
    // drill that suits the smaller.
    click_model(&mut h, wall(30.0, 10.0, 8.0));
    click_model(&mut h, wall(50.0, 30.0, 6.0));
    let form = drill_form(&mut h);
    let drill = form.params()["drill"].clone();
    assert_eq!((form.tool, drill["picked"].as_array().map(Vec::len), drill["depth"].as_f64(), drill.get("holes")), (0, Some(2), Some(0.0), None));
    assert!(h.widget("2 holes: 1 × Ø6.00, 1 × Ø8.00").is_some());
    // The hole of 6 to the drill's full diameter 1 past the part (Z -1 - 21 - 3 / tan 59°); the
    // hole of 8 to the tip at its floor (Z -11).
    let numbers = drill_form(&mut h).worked.get().map(|(_, p)| p.numbers.clone()).unwrap();
    assert!((numbers["bottom"].as_f64().unwrap() + 22.0 + 3.0 / 59f64.to_radians().tan()).abs() < 1e-9, "{numbers}");
    form_tab(&mut h, "heights");
    assert!(h.widget(&solidcraft_ui_text::format("manufacture.drill_depth_own", &[("past", "1.00 mm")])).is_some());
    form_tab(&mut h, "geometry");
    // The block's top is on no hole, and the form says so; a click on the hole of 8 again takes it out.
    click_model(&mut h, [30.0, 20.0, 20.0]);
    assert!(drill_form(&mut h).picked.missed && h.widget(tr("manufacture.hole_pick_missed")).is_some());
    click_model(&mut h, wall(30.0, 10.0, 8.0));
    assert!(h.widget("1 hole: 1 × Ø6.00").is_some());
    // Not to its own bottom: a depth typed, below each hole's own top, to the tip.
    let form = drill_form(&mut h);
    form.own_bottoms = false;
    (form.depth, form.typed_depth) = (2.0, true);
    h.frames(3);
    form_tab(&mut h, "heights");
    assert!(h.widget(tr("manufacture.drill_depth")).is_some());
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let made = data(&mut h)["setups"][0]["operations"][0]["operation"]["drill"].clone();
    assert_eq!((made["picked"].as_array().map(Vec::len), made["depth"].as_f64(), made["depth_to"].as_str()), (Some(1), Some(2.0), Some("tip")));
    assert!(h.app.dialog.is_none());
    // Points picked: a place on the block's top, drilled from there as deep as the drill is wide
    // until a depth is typed. (Nearer the face's middle the click would take the middle itself, a
    // point the face offers, as Move's points do.) A click there again takes it out.
    ribbon(&mut h, "cam.op.drill");
    drill_form(&mut h).geometry = 2;
    h.frames(3);
    form_tab(&mut h, "geometry");
    assert!(h.widget(tr("manufacture.drill_points_hint")).is_some() && h.widget(tr("manufacture.drill_picked_none")).is_some());
    click_model(&mut h, [20.0, 20.0, 20.0]);
    let form = drill_form(&mut h);
    assert_eq!(form.points.len(), 1, "{:?}", h.app.status);
    let at = form.points[0];
    assert!((at[0] - 20.0).abs() < 0.2 && (at[1] - 20.0).abs() < 0.2 && (at[2] - 20.0).abs() < 1e-6, "{at:?}");
    assert_eq!((form.params()["drill"]["points"].clone(), form.params()["drill"]["depth"].as_f64()), (json!([at]), Some(6.0)));
    assert!(h.widget(tr("manufacture.drill_points_value_one")).is_some());
    // With Heights open a click there does not take it out, and selects nothing.
    form_tab(&mut h, "heights");
    assert!(h.widget(tr("manufacture.drill_depth_points")).is_some());
    click_model(&mut h, [20.0, 20.0, 20.0]);
    assert!(drill_form(&mut h).points.len() == 1 && h.app.session.selection.is_empty(), "{:?}", h.app.session.selection);
    form_tab(&mut h, "geometry");
    click_model(&mut h, [20.0, 20.0, 20.0]);
    assert!(drill_form(&mut h).points.is_empty());
    // Two places, and Create: one Drill of both, each from its own height (the block's top, Z -1).
    click_model(&mut h, [20.0, 20.0, 20.0]);
    click_model(&mut h, [40.0, 20.0, 20.0]);
    assert_eq!(drill_form(&mut h).points.len(), 2);
    let numbers = drill_form(&mut h).worked.get().map(|(_, p)| p.numbers.clone()).unwrap();
    assert!((numbers["bottom"].as_f64().unwrap() + 7.0).abs() < 1e-6, "{numbers}");
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let made = data(&mut h)["setups"][0]["operations"][1]["operation"]["drill"].clone();
    assert_eq!((made["points"].as_array().map(Vec::len), made.get("picked")), (Some(2), None), "{made}");
    // Changed from its row, it keeps its points: its geometry is said, not offered.
    row_menu(&mut h, "Drill 2 (T1)", "manufacture.edit");
    assert_eq!((open(&h), drill_form(&mut h).geometry), ("drill", 2));
    form_tab(&mut h, "geometry");
    assert!(h.widget(tr("manufacture.drill_geometry_points")).is_some());
    press(&mut h, "OK");
    assert_eq!(data(&mut h)["setups"][0]["operations"][1]["operation"]["drill"]["points"], made["points"]);
}

#[test]
fn drill_has_its_rows_in_tabs_and_with_another_open_keeps_no_pick_of_another_list() {
    // The holes of 6 are the first group: at (20, -10), (-20, 10) and (20, 10) in the WCS, in that order.
    let mut h = harness();
    holed(&mut h);
    add_tool(&mut h, "drill", 6.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.op.drill");
    let rows = [
        ("tool", tr("manufacture.feed_per_rev")),
        ("geometry", tr("manufacture.hole_pick_hint")),
        ("heights", tr("manufacture.drill_depth")),
        ("passes", tr("manufacture.drill_cycle")),
    ];
    for (tab, _) in rows {
        form_tab(&mut h, tab);
        for (of, row) in rows {
            assert_eq!(h.widget(row).is_some(), of == tab, "{row} with {tab} open");
        }
        assert!(h.widget(tr("manufacture.face_time")).is_some(), "{tab}");
    }
    let across = std::f64::consts::FRAC_1_SQRT_2 * 3.0;
    let wall = |x: f64, y: f64| [x - across, y + across, 18.0];
    let holes = |h: &mut Harness| drill_form(h).params()["drill"]["holes"].clone();
    // One of them is clicked. With another tab open a click on the next is neither the form's pick nor the app's own.
    form_tab(&mut h, "geometry");
    click_model(&mut h, wall(50.0, 30.0));
    assert_eq!((drill_form(&mut h).holes.picks.clone(), holes(&mut h)), (vec![2], json!([[20.0, 10.0]])));
    for tab in ["passes", "heights", "tool"] {
        form_tab(&mut h, tab);
        click_model(&mut h, wall(50.0, 10.0));
        assert_eq!(holes(&mut h), json!([[20.0, 10.0]]), "{tab}");
        assert!(h.app.session.selection.is_empty(), "{tab}: {:?}", h.app.session.selection);
    }
    // A hole of 6 is cut that comes first in the group, so the third is another one now. What was picked is let go
    // of, as with Geometry open: all four are drilled, and the form says to check.
    let cut = |h: &mut Harness, x: f64| {
        h.app.run("solid.cylinder", json!({"diameter": 6, "height": 30, "base": [x, 4, -5], "operation": "cut"})).unwrap();
        h.frames(3);
    };
    cut(&mut h, 20.0);
    let group = drill_form(&mut h).groups()[0].holes.clone();
    assert!(group.len() == 4 && group[2] != [20.0, 10.0], "the one picked is at another place: {group:?}");
    assert_eq!((drill_form(&mut h).holes.picks.clone(), holes(&mut h)), (vec![], json!(group)));
    press(&mut h, tr("manufacture.found_changed"));
    assert!(h.widget(tr("manufacture.hole_pick_hint")).is_some());
    assert_eq!(holes(&mut h), json!(group));
    // The same while a height waits for its point.
    click_model(&mut h, wall(50.0, 30.0));
    assert_eq!(holes(&mut h), json!([[20.0, 10.0]]));
    form_tab(&mut h, "heights");
    drill_form(&mut h).heights.pick("top");
    h.frames(2);
    assert!(drill_form(&mut h).heights.picking());
    cut(&mut h, 40.0);
    let group = drill_form(&mut h).groups()[0].holes.clone();
    assert!(group.len() == 5 && drill_form(&mut h).heights.picking());
    assert_eq!((drill_form(&mut h).holes.picks.clone(), holes(&mut h)), (vec![], json!(group)));
}

#[test]
fn bore_takes_the_holes_clicked_on_the_model() {
    let mut h = harness();
    // The block with a hole of 24 through it and two of 14, 8 deep, and end mills of 20 (T1)
    // and 10 mm (T2). The two of 14 are the first group, the larger one.
    block(&mut h);
    h.app.run("solid.cylinder", json!({"diameter": 24, "height": 30, "base": [16, 20, -5], "operation": "cut"})).unwrap();
    for y in [10.0, 30.0] {
        h.app.run("solid.cylinder", json!({"diameter": 14, "height": 8, "base": [45, y, 12], "operation": "cut"})).unwrap();
    }
    add_tool(&mut h, "flat_end_mill", 20.0);
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    for view in ["home", "fit"] {
        h.step(&json!({"call": "ui.view", "params": {"view": view}})).unwrap();
    }
    let distance = h.call("ui.camera", json!({}))["result"]["distance"].as_f64().unwrap();
    h.step(&json!({"call": "ui.camera", "params": {"distance": 2.2 * distance}})).unwrap();
    h.frames(3);
    ribbon(&mut h, "cam.op.bore");
    form_tab(&mut h, "geometry");
    let form = bore_form(&mut h);
    let sizes: Vec<(f64, usize)> = form.groups().iter().map(|group| (group.diameter, group.holes.len())).collect();
    assert_eq!((sizes, form.group, form.holes.picks.clone()), (vec![(14.0, 2), (24.0, 1)], 0, vec![]));
    assert!(!crate::manufacture_workspace::picking::active(&h.app) && h.widget(tr("manufacture.hole_pick_hint")).is_some());
    let wall = |x: f64, y: f64, diameter: f64| {
        let across = std::f64::consts::FRAC_1_SQRT_2 * 0.5 * diameter;
        [x - across, y + across, 18.0]
    };
    let click = |h: &mut Harness, at: [f64; 3]| {
        h.step(&json!({"click": {"world": at}})).unwrap_or_else(|e| panic!("a click at {at:?}: {e}"));
        h.frames(3);
    };
    // One of the two holes of 14: that one alone is bored.
    click(&mut h, wall(45.0, 30.0, 14.0));
    let form = bore_form(&mut h);
    assert_eq!((form.group, form.holes.picks.clone(), form.tool), (0, vec![1], 1));
    assert_eq!(form.params()["contour"]["openings"], json!([[15.0, 10.0]]));
    assert!(h.widget("1 of these 2, picked on the model.").is_some());
    // The hole of 24: its group now, the only hole of it, with the tool that suits it.
    click(&mut h, wall(16.0, 20.0, 24.0));
    let form = bore_form(&mut h);
    assert_eq!((form.group, form.holes.picks.clone(), form.tool), (1, vec![], 0));
    assert_eq!(form.params()["contour"]["openings"], json!([[-14.0, 0.0]]));
    // The block's top is on no hole.
    click(&mut h, [30.0, 5.0, 20.0]);
    assert!(bore_form(&mut h).holes.missed() && h.widget(tr("manufacture.hole_pick_missed")).is_some());
    // The other hole of 14, and Create: the operation bores that hole, and the picking stops.
    click(&mut h, wall(45.0, 10.0, 14.0));
    let form = bore_form(&mut h);
    assert_eq!((form.group, form.holes.picks.clone(), form.holes.missed()), (0, vec![0], false));
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let made = data(&mut h)["setups"][0]["operations"][0].clone();
    assert_eq!((made["name"].as_str(), made["operation"]["contour"]["openings"].clone()), (Some("Bore 1"), json!([[15.0, -10.0]])));
    assert!(h.app.dialog.is_none());
}

#[test]
fn bore_has_its_rows_in_tabs_and_with_another_open_keeps_no_pick_of_another_list() {
    // A block with nothing in it: that there are no holes is said with any tab, and a click on it
    // opens Geometry.
    let mut h = harness();
    block(&mut h);
    add_tool(&mut h, "flat_end_mill", 4.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.bore");
    form_tab(&mut h, "passes");
    press(&mut h, tr("manufacture.drill_no_holes"));
    assert!(h.widget(tr("manufacture.field_setup")).is_some() && h.widget(tr("manufacture.drill_holes")).is_none());
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"].clone()), ("bore", json!([])));
    // The holes of 6 are the first group: at (20, -10), (-20, 10) and (20, 10) in the WCS, in that order.
    let mut h = harness();
    holed(&mut h);
    add_tool(&mut h, "flat_end_mill", 4.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.op.bore");
    let rows = [
        ("tool", tr("manufacture.face_spindle_speed")),
        ("geometry", tr("manufacture.hole_pick_hint")),
        ("heights", tr("manufacture.height_bottom")),
        ("passes", tr("manufacture.contour_direction")),
    ];
    for (tab, _) in rows {
        form_tab(&mut h, tab);
        for (of, row) in rows {
            assert_eq!(h.widget(row).is_some(), of == tab, "{row} with {tab} open");
        }
        assert!(h.widget(tr("manufacture.face_time")).is_some(), "{tab}");
    }
    let across = std::f64::consts::FRAC_1_SQRT_2 * 3.0;
    let wall = |x: f64, y: f64| [x - across, y + across, 18.0];
    let holes = |h: &mut Harness| bore_form(h).params()["contour"]["openings"].clone();
    // One bottom (decision 0073): a bottom height that is not the bore's own is kept as a bottom height, and no box or note
    // of its own is beside it.
    form_tab(&mut h, "heights");
    for (from, kept) in [("model_bottom", true), ("feature", false)] {
        bore_form(&mut h).heights.set("bottom", from, 0.0);
        h.frames(3);
        assert_eq!(bore_form(&mut h).params().get("heights").is_some(), kept, "{from}");
        assert!(h.widget("Cut down to Z").is_none(), "{from}");
    }
    // One of them is clicked. With another tab open a click on the next is neither the form's pick nor the app's own.
    form_tab(&mut h, "geometry");
    click_model(&mut h, wall(50.0, 30.0));
    assert_eq!((bore_form(&mut h).holes.picks.clone(), holes(&mut h)), (vec![2], json!([[20.0, 10.0]])));
    for tab in ["passes", "heights", "tool"] {
        form_tab(&mut h, tab);
        click_model(&mut h, wall(50.0, 10.0));
        assert_eq!(holes(&mut h), json!([[20.0, 10.0]]), "{tab}");
        assert!(h.app.session.selection.is_empty(), "{tab}: {:?}", h.app.session.selection);
    }
    // A hole of 6 is cut that comes first in the group, so the third is another one now: all four are bored, and
    // the form says to check. The same while a height waits for its point.
    for (x, waits) in [(20.0, false), (40.0, true)] {
        if waits {
            press(&mut h, tr("manufacture.found_changed"));
            click_model(&mut h, wall(50.0, 30.0));
            assert_eq!(holes(&mut h), json!([[20.0, 10.0]]));
            form_tab(&mut h, "heights");
            bore_form(&mut h).heights.pick("top");
            h.frames(2);
        }
        h.app.run("solid.cylinder", json!({"diameter": 6, "height": 30, "base": [x, 4, -5], "operation": "cut"})).unwrap();
        h.frames(3);
        assert_eq!(bore_form(&mut h).heights.picking(), waits);
        let group = bore_form(&mut h).groups()[0].holes.clone();
        assert!(group.len() == if waits { 5 } else { 4 } && group[2] != [20.0, 10.0], "the one picked is at another place: {group:?}");
        assert_eq!((bore_form(&mut h).holes.picks.clone(), holes(&mut h)), (vec![], json!(group)), "waits: {waits}");
    }
}

/// The view from the corner, far enough back that the part is in the middle of the window: the
/// far side of a wall is seen through its opening's mouth.
fn from_the_corner(h: &mut Harness) {
    for view in ["home", "fit"] {
        h.step(&json!({"call": "ui.view", "params": {"view": view}})).unwrap();
    }
    let distance = h.call("ui.camera", json!({}))["result"]["distance"].as_f64().unwrap();
    h.step(&json!({"call": "ui.camera", "params": {"distance": 2.2 * distance}})).unwrap();
    h.frames(3);
}

/// A click where the model's point `at` is on the screen.
fn click_model(h: &mut Harness, at: [f64; 3]) {
    h.step(&json!({"click": {"world": at}})).unwrap_or_else(|e| panic!("a click at {at:?}: {e}"));
    h.frames(3);
}

#[test]
fn a_setup_keeps_the_bodies_ticked_and_one_that_lists_none_goes_on_until_it_is_told_to() {
    let mut h = harness();
    // A block of 60 x 40 x 20, a jaw 40 high 10 mm beside it, and a third body that is hidden.
    for (name, [x, y, z], at) in [("Block", [60, 40, 20], 0), ("Jaw", [20, 40, 40], 70), ("Spare", [10, 10, 10], 200)] {
        let params = json!({"length": x, "width": y, "height": z, "corner": [at, 0, 0], "operation": "new", "body_name": name});
        h.app.run("solid.box", params).unwrap();
    }
    let show = |h: &mut Harness, body: &str, visible: bool| {
        h.app.run("browser.visibility", json!({"items": [body], "visible": visible})).unwrap();
        h.frames(3);
    };
    show(&mut h, "Spare", false);
    let ticked = |h: &mut Harness| -> Vec<String> { setup_form(h).bodies.iter().filter(|(_, on)| *on).map(|(body, _)| body.name.clone()).collect() };
    let zero = |h: &mut Harness| {
        let at = setup_form(h).placed.get().map(|(_, placed)| placed.origin).unwrap();
        [at.x, at.y, at.z].map(|v| (v * 1e6).round() / 1e6)
    };
    let kept = |h: &mut Harness, setup: usize| data(h)["setups"][setup]["model_bodies"].clone();

    // A new setup starts with the bodies shown. The stock is 1 mm over them, and the zero in the
    // middle of its top: X from -1 to 91.
    ribbon(&mut h, "cam.setup.create");
    assert_eq!((ticked(&mut h), zero(&mut h)), (vec!["Block".to_string(), "Jaw".to_string()], [45.0, 20.0, 41.0]));
    assert!(h.widget("Spare (hidden)").is_some() && h.widget(tr("manufacture.setup_bodies_shown")).is_none());
    // Without the jaw, X is from -1 to 61.
    press(&mut h, "Jaw");
    assert_eq!((ticked(&mut h), zero(&mut h)), (vec!["Block".to_string()], [30.0, 20.0, 21.0]));
    // With none ticked it would be every body shown again: it says to choose one, and waits.
    press(&mut h, "Block");
    assert!(ticked(&mut h).is_empty() && h.widget(tr("manufacture.setup_no_body")).is_some());
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"].clone()), ("setup", json!([])));
    press(&mut h, "Block");
    assert!(h.widget(tr("manufacture.setup_no_body")).is_none());
    // Hidden and shown while the form is open, a body stays as it was ticked.
    for visible in [false, true] {
        show(&mut h, "Block", visible);
        assert_eq!(ticked(&mut h), vec!["Block".to_string()], "shown: {visible}");
    }
    press(&mut h, "Create");
    assert_eq!((open(&h), kept(&mut h, 0)), ("none", json!(["Block"])), "{:?}", h.app.status);
    // Whatever is hidden or shown after that, it is the same setup.
    let placed = h.app.run("cam.setup.measure", json!({"id": "setup-1"})).unwrap();
    for (body, visible) in [("Jaw", false), ("Spare", true), ("Block", false), ("Block", true), ("Spare", false), ("Jaw", true)] {
        show(&mut h, body, visible);
        assert_eq!(h.app.run("cam.setup.measure", json!({"id": "setup-1"})).unwrap(), placed, "{body} shown: {visible}");
    }

    // One that lists none, as every setup made before: its form says so, and shows what it
    // machines now, which goes with what is shown.
    h.app.run("cam.setup.create", json!({})).unwrap();
    let edit = |h: &mut Harness, id: &str| {
        let form = SetupForm::edit(&h.app, id).unwrap();
        h.app.manufacture_workspace.dialog = Some(Dialog::Setup(form));
        h.frames(3);
    };
    edit(&mut h, "setup-2");
    assert!(h.widget(tr("manufacture.setup_bodies_shown")).is_some() && setup_form(&mut h).params().get("model_bodies").is_none());
    assert_eq!((ticked(&mut h), zero(&mut h)), (vec!["Block".to_string(), "Jaw".to_string()], [45.0, 20.0, 41.0]));
    show(&mut h, "Jaw", false);
    assert_eq!((ticked(&mut h), zero(&mut h)), (vec!["Block".to_string()], [30.0, 20.0, 21.0]));
    show(&mut h, "Jaw", true);
    // Another name leaves it listing none.
    setup_form(&mut h).name = "Older".into();
    h.frames(3);
    press(&mut h, "OK");
    assert_eq!((open(&h), kept(&mut h, 1), data(&mut h)["setups"][1]["name"].clone()), ("none", json!([]), json!("Older")));
    // The simulation's window says it of that setup, once, and nothing of the one with a list.
    let note = solidcraft_engine::cmd::manufacture_bodies_note(&h.app.session, "setup-2").unwrap();
    assert_eq!(solidcraft_engine::cmd::manufacture_bodies_note(&h.app.session, "setup-1"), None);
    ribbon(&mut h, "cam.simulate");
    for (setup, times) in [(1, 1), (0, 0)] {
        match h.app.manufacture_workspace.dialog.as_mut() {
            Some(Dialog::Simulate(form)) => form.setup = setup,
            _ => panic!("Simulate is not open"),
        }
        h.frames(3);
        assert_eq!(h.widgets(&shown(&note)).len(), times, "setup {setup}");
    }
    h.app.manufacture_workspace.dialog = None;
    // Told to keep the ones it has, it lists them.
    edit(&mut h, "setup-2");
    press(&mut h, tr("manufacture.setup_bodies_keep"));
    assert!(h.widget(tr("manufacture.setup_bodies_shown")).is_none());
    press(&mut h, "OK");
    assert_eq!((open(&h), kept(&mut h, 1)), ("none", json!(["Block", "Jaw"])), "{:?}", h.app.status);

    // A body listed that is gone is shown, and can be taken out.
    h.app.run("cam.setup.edit", json!({"id": "setup-2", "model_bodies": ["Block", "Gone"]})).unwrap();
    edit(&mut h, "setup-2");
    assert!(setup_form(&mut h).placed.result.is_err() && h.widget("Gone (not in the design)").is_some());
    press(&mut h, "Gone (not in the design)");
    assert_eq!((ticked(&mut h), zero(&mut h)), (vec!["Block".to_string()], [30.0, 20.0, 21.0]));
    press(&mut h, "OK");
    assert_eq!((open(&h), kept(&mut h, 1)), ("none", json!(["Block"])), "{:?}", h.app.status);
}

#[test]
fn new_setup_takes_its_origin_from_a_click_on_the_model_or_a_sketch() {
    let mut h = harness();
    // The block of 60 x 40 x 20 with its holes, and a sketch with a point beside it.
    holed(&mut h);
    h.app.run("sketch.create", json!({"plane": "XY", "name": "Zero"})).unwrap();
    h.app.run("sketch.point", json!({"point": [75, -10], "id": "here"})).unwrap();
    h.app.run("sketch.finish", json!({})).unwrap();
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.frames(2);
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.setup.create");
    let zero = |h: &mut Harness| {
        let form = setup_form(h);
        let placed = form.placed.get().map(|(_, placement)| placement.origin);
        placed.map(|o| [o.x, o.y, o.z].map(|v| (v * 1e6).round() / 1e6)).unwrap_or_else(|| panic!("{:?}", form.placed.trouble()))
    };
    // A click before Select is none of the form's.
    let corner = [60.0, 0.0, 20.0];
    click_model(&mut h, corner);
    assert_eq!((setup_form(&mut h).origin, crate::manufacture_workspace::picking::active(&h.app)), (0, false));
    assert_eq!(zero(&mut h), [30.0, 20.0, 21.0]);
    // A corner; a straight edge, away from its middle; the rim of a hole; the sketch's point.
    for (click, at, kind) in [
        (corner, corner, OriginKind::Corner),
        ([18.0, 0.0, 20.0], [30.0, 0.0, 20.0], OriginKind::Middle),
        ([30.0, 6.0, 20.0], [30.0, 10.0, 20.0], OriginKind::Center),
        ([75.0, -10.0, 0.0], [75.0, -10.0, 0.0], OriginKind::SketchPoint),
    ] {
        press(&mut h, tr("manufacture.origin_select"));
        assert!(setup_form(&mut h).selecting && h.widget(tr("manufacture.origin_selecting")).is_some(), "{kind:?}");
        click_model(&mut h, click);
        let form = setup_form(&mut h);
        assert_eq!((form.selecting, form.origin, form.not_taken.clone()), (false, ORIGINS.len(), None), "{kind:?}");
        assert!(matches!(&form.own, Some(OwnOrigin::Selected(selected)) if selected.kind == kind), "{kind:?}: {:?}", form.own);
        assert_eq!(zero(&mut h), at, "{kind:?}");
        assert!(!crate::manufacture_workspace::picking::active(&h.app), "{kind:?}");
    }
    assert!(h.widget(&solidcraft_ui_text::format("manufacture.origin_sketch_point", &[("name", "Zero")])).is_some());
    // Escape while it waits, and a second press, leave the origin as it was and the form open.
    for escape in [true, false] {
        press(&mut h, tr("manufacture.origin_select"));
        if escape {
            h.step(&json!({"key": "Escape"})).unwrap();
            h.frames(3);
        } else {
            press(&mut h, tr("manufacture.origin_select"));
        }
        assert_eq!((open(&h), setup_form(&mut h).selecting, setup_form(&mut h).origin), ("setup", false, ORIGINS.len()));
        assert_eq!(zero(&mut h), [75.0, -10.0, 0.0]);
    }
    // One of the stock's points instead, and back to a corner; made, it is kept as selected.
    setup_form(&mut h).origin = 0;
    h.frames(3);
    assert_eq!(zero(&mut h), [30.0, 20.0, 21.0]);
    press(&mut h, tr("manufacture.origin_select"));
    click_model(&mut h, corner);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["wcs"]["origin"].clone();
    assert_eq!(kept["kind"], json!("model_point"));
    // Opened again it is as it was, and OK changes nothing.
    edit(&mut h.app, &Target::Setup("setup-1".into()));
    h.frames(3);
    assert_eq!((setup_form(&mut h).origin, zero(&mut h)), (ORIGINS.len(), corner));
    press(&mut h, "OK");
    assert_eq!(data(&mut h)["setups"][0]["wcs"]["origin"], kept);
    // The corner rounded away: no zero, the form says so, and OK does nothing until there is one.
    h.app.run("solid.fillet", json!({"edges": [[60, 0, 10]], "radius": 3})).unwrap();
    edit(&mut h.app, &Target::Setup("setup-1".into()));
    h.frames(3);
    let trouble = setup_form(&mut h).placed.trouble().unwrap_or_default().to_string();
    assert!(trouble.contains("is not found") && trouble.contains("select it again"), "{trouble}");
    assert!(h.widget(&shown(&trouble)).is_some());
    let form = SetupForm::edit(&h.app, "setup-1").unwrap();
    assert!(form.accept(&mut h.app).is_some(), "a setup with no zero is not changed");
    press(&mut h, tr("manufacture.origin_select"));
    click_model(&mut h, [30.0, 6.0, 20.0]);
    assert_eq!(zero(&mut h), [30.0, 10.0, 20.0]);
    press(&mut h, "OK");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    assert_ne!(data(&mut h)["setups"][0]["wcs"]["origin"], kept);
    // A fixed point a script gave is shown, and kept as it is.
    let fixed = json!({"origin": {"kind": "explicit", "point": [1.0, 2.0, 3.0]}, "orientation": {"kind": "model"}});
    h.app.run("cam.setup.edit", json!({"id": "setup-1", "wcs": fixed})).unwrap();
    edit(&mut h.app, &Target::Setup("setup-1".into()));
    h.frames(3);
    assert_eq!((setup_form(&mut h).origin, zero(&mut h)), (ORIGINS.len(), [1.0, 2.0, 3.0]));
    press(&mut h, "OK");
    assert_eq!(data(&mut h)["setups"][0]["wcs"], fixed);
}

#[test]
fn pocket_has_its_rows_in_tabs_takes_any_tool_and_picks_only_with_geometry_open() {
    let mut h = harness();
    pocketed_plate(&mut h);
    // T1 a drill, T2 an end mill and T3 a ball end mill, all as wide. The form starts with the end mill.
    for kind in ["drill", "flat_end_mill", "ball_end_mill"] {
        add_tool(&mut h, kind, 8.0);
    }
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    h.step(&json!({"call": "ui.view", "params": {"view": "top"}})).unwrap();
    h.frames(3);
    ribbon(&mut h, "cam.op.pocket");
    assert_eq!(pocket_form(&mut h).tool, 1);
    let rows = [
        ("tool", tr("manufacture.face_spindle_speed")),
        ("geometry", tr("manufacture.pocket_note")),
        ("heights", tr("manufacture.height_bottom")),
        ("passes", tr("manufacture.pocket_finish")),
    ];
    for (tab, _) in rows {
        form_tab(&mut h, tab);
        for (of, row) in rows {
            assert_eq!(h.widget(row).is_some(), of == tab, "{row} with {tab} open");
        }
        assert!(h.widget(tr("manufacture.face_time")).is_some(), "{tab}");
    }
    // The large pocket, clicked with Geometry open. With another tab open a click on the round one is neither the
    // form's pick nor the app's own.
    form_tab(&mut h, "geometry");
    click_model(&mut h, [50.0, 40.0, 14.0]);
    assert_eq!((pocket_form(&mut h).pocket, pocket_form(&mut h).picked().len()), (1, 1));
    let wanted = pocket_form(&mut h).params()["pocket"]["pockets"].clone();
    for tab in ["passes", "tool"] {
        form_tab(&mut h, tab);
        click_model(&mut h, [10.0, 70.0, 16.0]);
        assert_eq!(pocket_form(&mut h).params()["pocket"]["pockets"], wanted, "{tab}");
        assert!(h.app.session.selection.is_empty(), "{tab}: {:?}", h.app.session.selection);
    }
    // With the ball and a finishing pass: what it is, its ridges, and what it goes straight down into. With rest machining after
    // a tool there is none of, that too. A click opens the tab each is about, and it is made.
    let form = pocket_form(&mut h);
    (form.tool, form.picked_tool, form.finish) = (2, true, 0.5);
    h.frames(3);
    let said = |h: &mut Harness| -> Vec<String> {
        let warnings = pocket_form(h).worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        warnings.iter().map(|warning| shown(&warning.text)).collect()
    };
    let about = |said: &[String], words: &str| said.iter().find(|text| text.contains(words)).cloned().unwrap_or_else(|| panic!("{words}: {said:?}"));
    let warnings = said(&mut h);
    assert!(warnings.iter().all(|text| h.widgets(&shown(text)).len() == 1), "{warnings:?}");
    about(&warnings, "is a ball end mill, not made to cut a pocket");
    press(&mut h, &about(&warnings, "leaves ridges up to"));
    assert!(h.widget(tr("manufacture.face_stepover")).is_some() && h.widget(tr("manufacture.face_spindle_speed")).is_none());
    press(&mut h, &about(&warnings, "To its finishing pass tool 3 goes straight down"));
    assert!(h.widget(tr("manufacture.face_spindle_speed")).is_some());
    pocket_form(&mut h).rest = 20.0;
    h.frames(3);
    let warnings = said(&mut h);
    press(&mut h, &about(&warnings, "takes the 20 mm tool before it to have a flat end"));
    assert!(h.widget(tr("manufacture.pocket_rest")).is_some());
    pocket_form(&mut h).rest = 0.0;
    h.frames(3);
    press(&mut h, "Create");
    let made = data(&mut h)["setups"][0]["operations"][0].clone();
    assert_eq!((open(&h), made["tool"].as_u64(), made["operation"]["pocket"]["pockets"].clone()), ("none", Some(3), wanted), "{:?}", h.app.status);

    // Edges picked: a click on the chain picked, with another tab open, does not take it out, and selects nothing.
    let mut h = harness();
    h.app.run("solid.box", json!({"length": 100, "width": 80, "height": 20, "corner": [0, 0, 0], "body_name": "Plate"})).unwrap();
    h.app
        .run("solid.box", json!({"length": 60, "width": 40, "height": 6, "corner": [20, 20, 14], "operation": "cut", "targets": ["Plate"]}))
        .unwrap();
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.op.pocket");
    pocket_form(&mut h).geometry = 1;
    h.frames(3);
    // That there is something to pick opens Geometry.
    press(&mut h, tr("manufacture.contour_chains_missing"));
    assert!(h.widget(tr("manufacture.pocket_chains_hint")).is_some());
    click_model(&mut h, [50.0, 60.0, 14.0]);
    assert_eq!(pocket_form(&mut h).chains.len(), 1, "{:?}", h.app.status);
    for tab in ["passes", "heights"] {
        form_tab(&mut h, tab);
        click_model(&mut h, [50.0, 60.0, 14.0]);
        assert_eq!(pocket_form(&mut h).chains.len(), 1, "{tab}");
        assert!(h.app.session.selection.is_empty(), "{tab}: {:?}", h.app.session.selection);
    }
}

#[test]
fn slot_has_its_rows_in_tabs_and_takes_any_tool_with_warnings() {
    let mut h = slotted_plate();
    // T1 a drill and T2 an end mill, both as wide as the narrower slot. The form starts with the end mill.
    add_tool(&mut h, "drill", 10.0);
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    panel_menu(&mut h, "MILLING", "cam.op.slot");
    assert_eq!(slot_form(&mut h).tool, 1);
    // One slot, so that it has its own levels to show.
    slot_form(&mut h).slot = 2;
    h.frames(3);
    assert_eq!(slot_form(&mut h).tool, 1);
    let rows = [
        ("tool", tr("manufacture.face_spindle_speed")),
        ("geometry", tr("manufacture.slot_note")),
        ("heights", tr("manufacture.height_bottom")),
        ("passes", tr("manufacture.face_stepdown")),
    ];
    for (tab, _) in rows {
        form_tab(&mut h, tab);
        for (of, row) in rows {
            assert_eq!(h.widget(row).is_some(), of == tab, "{row} with {tab} open");
        }
        assert!(h.widget(tr("manufacture.face_time")).is_some() && h.widget(tr("manufacture.contour_levels")).is_some(), "{tab}");
    }
    // The drill, picked: a click on its warning opens Tool, and it is made.
    (slot_form(&mut h).tool, slot_form(&mut h).picked_tool) = (0, true);
    h.frames(3);
    let warnings = slot_form(&mut h).worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
    let text = shown(&warnings[0].text);
    assert!(text.contains("is a drill, not made to cut a slot") && h.widgets(&text).len() == 1, "{warnings:?}");
    press(&mut h, &text);
    assert!(h.widget(tr("manufacture.face_spindle_speed")).is_some());
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"][0]["tool"].as_u64()), ("none", Some(1)), "{:?}", h.app.status);
}

#[test]
fn slot_with_another_tab_open_picks_nothing_and_keeps_no_pick_of_another_list() {
    let mut h = slotted_plate();
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    panel_menu(&mut h, "MILLING", "cam.op.slot");
    form_tab(&mut h, "geometry");
    let (through, floored) = ([79.0, 45.0, 18.0], [40.0, 20.0, 18.0]);
    click_model(&mut h, floored);
    assert_eq!((slot_form(&mut h).slot, slot_form(&mut h).picked()[0].width), (2, 10.0));
    let wanted = slot_form(&mut h).params()["slot"]["slots"].clone();
    // With Passes or Tool open a click on the other slot is neither the form's pick nor the app's own.
    for tab in ["passes", "tool"] {
        form_tab(&mut h, tab);
        click_model(&mut h, through);
        assert_eq!(slot_form(&mut h).params()["slot"]["slots"], wanted, "{tab}");
        assert!(h.app.session.selection.is_empty(), "{tab}: {:?}", h.app.session.selection);
    }
    // Another slot is cut through the part, and comes before that one in the list. The place picked is
    // another slot's now, so it is let go of, as with Geometry open: all of them are chosen, and the form says to check.
    let mut cut = |command: &str, mut params: Value| {
        params["operation"] = json!("cut");
        h.app.run(command, params).unwrap();
    };
    cut("solid.box", json!({"length": 30, "width": 14, "height": 30, "corner": [25, 53, -5]}));
    for x in [25, 55] {
        cut("solid.cylinder", json!({"diameter": 14, "height": 30, "base": [x, 60, -5]}));
    }
    h.frames(3);
    let form = slot_form(&mut h);
    let widths: Vec<f64> = form.slots().iter().map(|slot| slot.width).collect();
    assert!(widths.len() == 3 && widths[1] != 10.0, "the slot picked is at another place: {widths:?}");
    assert_eq!((form.slot, form.picked().len(), form.picks.clone()), (0, 3, vec![]), "{widths:?}");
    assert!(h.widget(tr("manufacture.found_changed")).is_some());
    press(&mut h, tr("manufacture.found_changed"));
    assert!(h.widget(tr("manufacture.slot_note")).is_some());
    assert_eq!((slot_form(&mut h).slot, slot_form(&mut h).picked().len()), (0, 3));
}

#[test]
fn a_slot_or_a_pocket_chosen_from_its_row_is_not_another_one_when_the_list_changes() {
    // The slot 10 wide is the second of two, the row's choice 2. Another slot comes before it.
    let mut h = slotted_plate();
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    panel_menu(&mut h, "MILLING", "cam.op.slot");
    slot_form(&mut h).slot = 2;
    h.frames(3);
    assert_eq!(slot_form(&mut h).picked()[0].width, 10.0);
    for (command, params) in [
        ("solid.box", json!({"length": 30, "width": 14, "height": 30, "corner": [25, 53, -5], "operation": "cut"})),
        ("solid.cylinder", json!({"diameter": 14, "height": 30, "base": [25, 60, -5], "operation": "cut"})),
        ("solid.cylinder", json!({"diameter": 14, "height": 30, "base": [55, 60, -5], "operation": "cut"})),
    ] {
        h.app.run(command, params).unwrap();
    }
    h.frames(3);
    let form = slot_form(&mut h);
    assert_eq!((form.slots().len(), form.slot, form.picked().len()), (3, 0, 3), "all of them, and not the second of the new list");
    assert!(h.widget(tr("manufacture.found_changed")).is_some());
    press(&mut h, "Cancel");
    // Pocket, the same: its second pocket, and then another one is cut.
    let mut h = harness();
    pocketed_plate(&mut h);
    add_tool(&mut h, "flat_end_mill", 6.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.pocket");
    let before = pocket_form(&mut h).pockets().len();
    assert!(before > 1);
    pocket_form(&mut h).pocket = 2;
    h.frames(3);
    assert_eq!(pocket_form(&mut h).picked().len(), 1);
    h.app.run("solid.box", json!({"length": 12, "width": 12, "height": 10, "corner": [2, 2, 17], "operation": "cut"})).unwrap();
    h.frames(3);
    let form = pocket_form(&mut h);
    assert_eq!((form.pockets().len(), form.pocket, form.picked().len()), (before + 1, 0, before + 1));
    assert!(h.widget(tr("manufacture.found_changed")).is_some());
}

#[test]
fn slot_takes_the_slots_clicked_on_the_model() {
    // The plate's two slots, the one through it first (12 wide, along Y at X 85), then the one
    // 6 deep (10 wide, along X at Y 15). T1 is a 10 mm end mill.
    let mut h = slotted_plate();
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    panel_menu(&mut h, "MILLING", "cam.op.slot");
    form_tab(&mut h, "geometry");
    let form = slot_form(&mut h);
    assert_eq!((form.slot, form.picked().len(), form.picks.clone()), (0, 2, vec![]));
    assert!(!crate::manufacture_workspace::picking::active(&h.app) && h.widget(tr("manufacture.slot_pick_hint")).is_some());
    // The walls seen from the corner: the through slot's at X 79 and the other's at Y 20.
    let (through, floored, top) = ([79.0, 45.0, 18.0], [40.0, 20.0, 18.0], [50.0, 60.0, 20.0]);
    // The slot with a floor: that one alone, the row's own choice of it.
    click_model(&mut h, floored);
    let form = slot_form(&mut h);
    assert_eq!((form.slot, form.picked().len(), form.picks.clone(), form.pick_missed()), (2, 1, vec![], false));
    assert_eq!(form.picked()[0].width, 10.0);
    // The plate's top is on no slot: nothing changes, and the form says so.
    click_model(&mut h, top);
    let form = slot_form(&mut h);
    assert_eq!((form.slot, form.pick_missed()), (2, true));
    assert!(h.widget(tr("manufacture.slot_pick_missed")).is_some());
    // The other slot too: both are every slot, the row's first choice.
    click_model(&mut h, through);
    let form = slot_form(&mut h);
    assert_eq!((form.slot, form.picked().len(), form.picks.clone(), form.pick_missed()), (0, 2, vec![], false));
    // The first again takes it out: the one through the plate alone.
    click_model(&mut h, floored);
    let form = slot_form(&mut h);
    assert_eq!((form.slot, form.picked().len(), form.picked()[0].through), (1, 1, true));
    // A choice from the row's list forgets the picks.
    slot_form(&mut h).slot = 2;
    h.frames(3);
    assert_eq!((slot_form(&mut h).slot, h.app.dialog.as_ref().map(|d| d.inputs[0].items.len())), (2, Some(0)));
    // Created on a slot clicked: the operation mills that slot, and the picking stops.
    click_model(&mut h, through);
    assert_eq!(slot_form(&mut h).slot, 1);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let made = data(&mut h)["setups"][0]["operations"][0]["operation"]["slot"]["slots"].clone();
    assert_eq!(made.as_array().map(Vec::len), Some(1), "{made}");
    assert!(h.app.dialog.is_none());
}

#[test]
fn contour_takes_the_openings_clicked_on_the_model() {
    let mut h = harness();
    // The block with a window 20 x 16 through it, two holes of 9 through it and a round pocket
    // of 16, 8 deep; T1 is a 6 mm end mill. The row's choices: all three that go through, the
    // window, each hole, the pocket.
    block(&mut h);
    h.app.run("solid.box", json!({"length": 20, "width": 16, "height": 30, "corner": [6, 12, -5], "operation": "cut"})).unwrap();
    h.app.run("solid.cylinder", json!({"diameter": 16, "height": 8, "base": [45, 20, 12], "operation": "cut"})).unwrap();
    for y in [6, 34] {
        h.app.run("solid.cylinder", json!({"diameter": 9, "height": 30, "base": [45, y, -5], "operation": "cut"})).unwrap();
    }
    add_tool(&mut h, "flat_end_mill", 6.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.op.contour");
    form_tab(&mut h, "geometry");
    // Round the outside nothing is picked, and the form does not say it could be.
    h.frames(2);
    assert!(!crate::manufacture_workspace::picking::active(&h.app) && h.widget(tr("manufacture.opening_pick_hint")).is_none());
    contour_form(&mut h).side = 1;
    h.frames(3);
    let form = contour_form(&mut h);
    assert_eq!((form.opening, form.picked().len(), form.choices().len(), form.picks.clone()), (0, 3, 5, vec![]));
    assert!(!crate::manufacture_workspace::picking::active(&h.app) && h.widget(tr("manufacture.opening_pick_hint")).is_some());
    // The far side of each wall, 2 mm down it, as it is seen from the corner.
    let round = |x: f64, y: f64, diameter: f64| {
        let across = std::f64::consts::FRAC_1_SQRT_2 * 0.5 * diameter;
        [x - across, y + across, 18.0]
    };
    let (window, low, high, pocket) = ([6.0, 20.0, 18.0], round(45.0, 6.0, 9.0), round(45.0, 34.0, 9.0), round(45.0, 20.0, 16.0));
    // One hole: that hole alone, the row's own choice of it.
    click_model(&mut h, low);
    assert!(crate::manufacture_workspace::picking::active(&h.app));
    let form = contour_form(&mut h);
    assert_eq!((form.picked().len(), form.picks.clone(), form.pick_missed()), (1, vec![], false));
    assert_eq!((form.picked()[0].diameter, form.picked()[0].through), (Some(9.0), true));
    let alone = form.opening;
    assert!((2..=3).contains(&alone));
    // The other hole too: two of the three that go through, a choice the row gains.
    click_model(&mut h, high);
    let form = contour_form(&mut h);
    assert_eq!((form.opening, form.picked().len(), form.picks.len(), form.choices().len()), (5, 2, 2, 6));
    assert_eq!(form.params()["contour"]["openings"].as_array().map(Vec::len), Some(2));
    assert!(h.widget("2 of 3, picked on the model").is_some());
    // The window too: all three that go through, the row's first choice.
    click_model(&mut h, window);
    let form = contour_form(&mut h);
    assert_eq!((form.opening, form.picked().len(), form.picks.clone(), form.choices().len()), (0, 3, vec![], 5));
    // The pocket is cut to another depth: it alone is cut round now, and the others are
    // picked no longer.
    click_model(&mut h, pocket);
    let picked = h.app.dialog.as_ref().map(|d| d.inputs[0].items.len());
    let form = contour_form(&mut h);
    assert_eq!((form.opening, form.picked().len(), form.picked()[0].through, picked), (4, 1, false, Some(1)));
    // The block's top is on no opening.
    click_model(&mut h, [30.0, 35.0, 20.0]);
    assert!(contour_form(&mut h).pick_missed() && h.widget(tr("manufacture.opening_pick_missed")).is_some());
    // A choice from the row's list forgets the picks; round the outside nothing is picked.
    contour_form(&mut h).opening = 1;
    h.frames(3);
    assert_eq!((contour_form(&mut h).opening, h.app.dialog.as_ref().map(|d| d.inputs[0].items.len())), (1, Some(0)));
    contour_form(&mut h).side = 0;
    h.frames(3);
    assert!(h.app.dialog.is_none());
    // Inside again, a hole clicked, and Create: the contour goes round that hole.
    contour_form(&mut h).side = 1;
    h.frames(3);
    click_model(&mut h, high);
    assert_eq!(contour_form(&mut h).opening, 5 - alone, "the other hole of the two");
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let made = data(&mut h)["setups"][0]["operations"][0]["operation"]["contour"].clone();
    assert_eq!((made["side"].clone(), made["openings"].as_array().map(Vec::len)), (json!("inside"), Some(1)), "{made}");
    assert!(h.app.dialog.is_none());
}

/// What the open form would have its command cut.
fn form_params(h: &Harness) -> Value {
    match &h.app.manufacture_workspace.dialog {
        Some(Dialog::Contour(form)) => form.params(),
        Some(Dialog::Pocket(form)) => form.params(),
        Some(Dialog::Slot(form)) => form.params(),
        Some(Dialog::Drill(form)) => form.params(),
        Some(Dialog::Bore(form)) => form.params(),
        Some(Dialog::Thread(form)) => form.params(),
        _ => panic!("{} takes no picks of this kind", open(h)),
    }
}

#[test]
fn what_is_picked_in_a_form_stays_until_what_is_found_changes_and_then_the_form_says_so() {
    // A point 2 mm down the far side of a hole's wall, as it is seen from the corner.
    let wall = |x: f64, y: f64, diameter: f64| {
        let across = std::f64::consts::FRAC_1_SQRT_2 * 0.5 * diameter;
        [x - across, y + across, 18.0]
    };
    let mut lost: Vec<String> = Vec::new();
    // Picks one thing of several with a click at `at`, and has the app select a body, let it go,
    // hide it and show it: the design is as it was, so the form has to cut what it did. (A
    // setup that lists no bodies machines the ones that are shown: hidden, there is nothing to find.)
    let mut check = |h: &mut Harness, at: [f64; 3]| {
        let form = open(h);
        h.frames(3);
        let first = form_params(h);
        click_model(h, at);
        let picked = form_params(h);
        assert_ne!(picked, first, "{form}: the click picks one thing of several");
        let body = h.app.session.model.state().bodies[0].name.clone();
        for (what, command, params) in [
            ("selecting", "select.set", json!({"items": [{"type": "body", "name": body}]})),
            ("letting go", "select.clear", json!({})),
            ("hiding", "browser.visibility", json!({"items": [body], "visible": false})),
            ("showing", "browser.visibility", json!({"items": [body], "visible": true})),
        ] {
            h.app.run(command, params).unwrap();
            h.frames(3);
            if what != "hiding" && form_params(h) != picked {
                lost.push(format!("{form}: what was picked, after {what}"));
            }
        }
        if h.widget(tr("manufacture.found_changed")).is_some() {
            lost.push(format!("{form}: says that what is found changed, and it did not"));
        }
        // A block beside the part is machined too: the zero moves, and everything found with it.
        h.app.run("solid.box", json!({"length": 10, "width": 10, "height": 5, "corner": [200, 0, 0], "body_name": "Beside"})).unwrap();
        h.frames(3);
        if h.widget(tr("manufacture.found_changed")).is_none() {
            lost.push(format!("{form}: does not say that what is found changed"));
        }
        press(h, "Cancel");
    };

    // A window and two holes through the block: round the inside of one hole.
    let mut h = harness();
    block(&mut h);
    h.app.run("solid.box", json!({"length": 20, "width": 16, "height": 30, "corner": [6, 12, -5], "operation": "cut"})).unwrap();
    for y in [6, 34] {
        h.app.run("solid.cylinder", json!({"diameter": 9, "height": 30, "base": [45, y, -5], "operation": "cut"})).unwrap();
    }
    add_tool(&mut h, "flat_end_mill", 6.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.op.contour");
    form_tab(&mut h, "geometry");
    contour_form(&mut h).side = 1;
    check(&mut h, wall(45.0, 34.0, 9.0));

    // One of the plate's two pockets, from above.
    let mut h = harness();
    pocketed_plate(&mut h);
    add_tool(&mut h, "flat_end_mill", 6.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    h.step(&json!({"call": "ui.view", "params": {"view": "top"}})).unwrap();
    h.frames(3);
    ribbon(&mut h, "cam.op.pocket");
    form_tab(&mut h, "geometry");
    check(&mut h, [50.0, 40.0, 14.0]);

    // One of the plate's two slots.
    let mut h = slotted_plate();
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    panel_menu(&mut h, "MILLING", "cam.op.slot");
    form_tab(&mut h, "geometry");
    check(&mut h, [40.0, 20.0, 18.0]);

    // One of the three holes of 6 through the block.
    let mut h = harness();
    holed(&mut h);
    add_tool(&mut h, "drill", 6.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.op.drill");
    form_tab(&mut h, "geometry");
    check(&mut h, wall(50.0, 30.0, 6.0));

    // The same hole where holes of any size are picked, of which there are none at first.
    let mut h = harness();
    holed(&mut h);
    add_tool(&mut h, "drill", 6.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.op.drill");
    drill_form(&mut h).geometry = HOLES_PICKED;
    form_tab(&mut h, "geometry");
    check(&mut h, wall(50.0, 30.0, 6.0));

    // One of two holes of 14, bored; then one of two drilled for M10, threaded.
    let mut h = harness();
    block(&mut h);
    for y in [10.0, 30.0] {
        h.app.run("solid.cylinder", json!({"diameter": 14, "height": 8, "base": [45, y, 12], "operation": "cut"})).unwrap();
    }
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.op.bore");
    form_tab(&mut h, "geometry");
    check(&mut h, wall(45.0, 30.0, 14.0));
    let mut h = harness();
    block(&mut h);
    for x in [15.0, 45.0] {
        h.app.run("solid.cylinder", json!({"diameter": 8.4, "height": 30, "base": [x, 20, -5], "operation": "cut"})).unwrap();
    }
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    let mut tool = ToolForm::new(&h.app);
    tool.kind = KINDS.iter().position(|k| k.0 == "thread_mill").unwrap();
    (tool.diameter, tool.pitch, tool.flute_length, tool.overall_length) = (7.0, 1.5, 22.0, 60.0);
    (tool.flutes, tool.tip_angle) = (tool.usual_flutes(), tool.usual_tip_angle());
    assert!(tool.accept(&mut h.app).is_none(), "{:?}", h.app.status);
    from_the_corner(&mut h);
    panel_menu(&mut h, "DRILLING", "cam.op.thread");
    form_tab(&mut h, "geometry");
    check(&mut h, wall(45.0, 20.0, 8.4));
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn what_is_picked_in_a_form_goes_when_the_setup_or_what_is_found_changes() {
    let mut h = harness();
    // The block with two holes through it, and two setups that find the same openings.
    block(&mut h);
    for y in [6, 34] {
        h.app.run("solid.cylinder", json!({"diameter": 9, "height": 30, "base": [45, y, -5], "operation": "cut"})).unwrap();
    }
    add_tool(&mut h, "flat_end_mill", 6.0);
    for _ in 0..2 {
        h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    }
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.op.contour");
    form_tab(&mut h, "geometry");
    let across = std::f64::consts::FRAC_1_SQRT_2 * 4.5;
    let high = [45.0 - across, 34.0 + across, 18.0];
    (contour_form(&mut h).side, contour_form(&mut h).setup) = (1, 0);
    h.frames(3);
    let lit = |h: &Harness| h.app.dialog.as_ref().map(|d| d.inputs[0].items.len());
    click_model(&mut h, high);
    assert_eq!((contour_form(&mut h).picked().len(), lit(&h)), (1, Some(1)));
    // The other setup's openings are others, although they are in the same places.
    let found = contour_form(&mut h).openings().to_vec();
    contour_form(&mut h).setup = 1;
    h.frames(3);
    assert_eq!((contour_form(&mut h).picked().len(), lit(&h)), (2, Some(0)));
    assert_eq!(contour_form(&mut h).openings(), found);
    assert!(h.widget(tr("manufacture.found_changed")).is_none(), "another setup was chosen in the form");
    // A third hole cut while one is picked: what is found is another list.
    click_model(&mut h, high);
    assert_eq!((contour_form(&mut h).picked().len(), lit(&h)), (1, Some(1)));
    h.app.run("solid.cylinder", json!({"diameter": 9, "height": 30, "base": [15, 20, -5], "operation": "cut"})).unwrap();
    h.frames(3);
    assert_eq!((contour_form(&mut h).openings().len(), contour_form(&mut h).picked().len(), lit(&h)), (3, 3, Some(0)));
    assert!(h.widget(tr("manufacture.found_changed")).is_some());
    // Round the outside none of them is cut, and there is nothing to say of them.
    contour_form(&mut h).side = 0;
    h.frames(3);
    assert!(h.widget(tr("manufacture.found_changed")).is_none());
}

#[test]
fn pocket_takes_a_finishing_pass_when_one_is_asked_for() {
    let mut h = harness();
    // The plate's big pocket alone, with the 10 mm end mill (T1).
    pocketed_plate(&mut h);
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.pocket");
    pocket_form(&mut h).pocket = 1;
    h.frames(3);
    // None unless asked for: nothing is said of one to the command, and the rings end on the wall.
    let form = pocket_form(&mut h);
    assert_eq!((form.finish, form.params()["pocket"].get("finish")), (0.0, None));
    let (plain, offset) = form.worked.get().map(|(_, preview)| (preview.cut_minutes, preview.numbers["offset"].as_f64())).unwrap();
    assert_eq!(offset, Some(5.0));
    form_tab(&mut h, "passes");
    assert!(h.widget(tr("manufacture.pocket_finish")).is_some());
    // 0.3 mm for a finishing pass: the rings keep it from the walls, the pass goes once round
    // at the floor, and the cut takes a little longer.
    pocket_form(&mut h).finish = 0.3;
    h.frames(3);
    let form = pocket_form(&mut h);
    assert_eq!(form.params()["pocket"]["finish"], json!(0.3));
    let (finished, numbers) = form.worked.get().map(|(_, preview)| (preview.cut_minutes, preview.numbers.clone())).unwrap();
    assert_eq!((numbers["offset"].as_f64(), numbers["finish"].as_f64(), numbers["finishing"].clone()), (Some(5.3), Some(0.3), json!([1])));
    assert!(finished > plain, "{finished} {plain}");
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    assert_eq!(data(&mut h)["setups"][0]["operations"][0]["operation"]["pocket"]["finish"], json!(0.3));
    // The form that changes it opens on it, and taking it away takes the pass away.
    row_menu(&mut h, "Pocket 1 (T1)", "manufacture.edit");
    assert_eq!((open(&h), pocket_form(&mut h).finish), ("pocket", 0.3));
    pocket_form(&mut h).finish = 0.0;
    h.frames(3);
    press(&mut h, "OK");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    assert_eq!(data(&mut h)["setups"][0]["operations"][0]["operation"]["pocket"]["finish"], json!(null));
}

#[test]
fn chamfer_takes_the_edges_clicked_on_the_model() {
    use std::f64::consts::PI;
    let mut h = harness();
    // The block (60 x 40 x 20) with a pocket 30 x 20, 6 deep, and a hole of 8 through it, and a
    // 10 mm, 90 degree chamfer mill (T1).
    block(&mut h);
    h.app.run("solid.box", json!({"length": 30, "width": 20, "height": 6, "corner": [5, 10, 14], "operation": "cut"})).unwrap();
    h.app.run("solid.cylinder", json!({"diameter": 8, "height": 30, "base": [48, 20, -5], "operation": "cut"})).unwrap();
    add_tool(&mut h, "chamfer_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.op.chamfer");
    h.frames(3);
    let round = |h: &mut Harness| chamfer_form(h).worked.get().and_then(|(_, preview)| preview.numbers["round"].as_f64()).unwrap();
    form_tab(&mut h, "geometry");
    assert_eq!(chamfer_form(&mut h).edges, 0);
    assert!(!crate::manufacture_workspace::picking::active(&h.app) && h.widget(tr("manufacture.chamfer_pick_hint")).is_some());
    // What the corner's view shows: the pocket's wall at X 5 and its floor, the far side of the
    // hole's wall just under its mouth, the block's own walls at X 60 and Y 0, and its top.
    let (wall, floor, hole) = ([5.0, 20.0, 17.0], [20.0, 20.0, 14.0], [48.0 - 8.0_f64.sqrt(), 20.0 + 8.0_f64.sqrt(), 19.0]);
    let (right, front, top) = ([60.0, 20.0, 10.0], [30.0, 0.0, 10.0], [55.0, 35.0, 20.0]);
    // The pocket's wall: its rim, 1 inside the wall (28 x 18: 92), with the outside edge the
    // form starts with (200 and its four corners): a choice the row gains.
    click_model(&mut h, wall);
    let form = chamfer_form(&mut h);
    assert_eq!((form.edges, form.picked.0, form.picked.1.len(), form.pick_missed()), (2, true, 1, false));
    assert_eq!(form.params()["chamfer"]["edges"], "picked");
    assert!((round(&mut h) - (200.0 + 2.0 * PI + 92.0)).abs() < 1e-6, "{}", round(&mut h));
    assert!(h.widget(tr("manufacture.chamfer_picked_note")).is_some());
    // The block's top says no edge: nothing changes, and the form says so.
    click_model(&mut h, top);
    let form = chamfer_form(&mut h);
    assert_eq!((form.edges, form.picked.1.len(), form.pick_missed()), (2, 1, true));
    assert!(h.widget(tr("manufacture.chamfer_pick_missed")).is_some());
    // A wall of the block takes the outside edge out; the other wall puts it back, lit now.
    click_model(&mut h, right);
    let form = chamfer_form(&mut h);
    assert_eq!((form.edges, form.picked.0, form.picked.1.len(), form.pick_missed()), (2, false, 1, false));
    assert!((round(&mut h) - 92.0).abs() < 1e-6, "{}", round(&mut h));
    click_model(&mut h, front);
    assert!(chamfer_form(&mut h).picked.0);
    // The hole too: every edge, which is the row's own second choice.
    click_model(&mut h, hole);
    assert_eq!(chamfer_form(&mut h).edges, 1);
    assert!((round(&mut h) - (200.0 + 2.0 * PI + 92.0 + 6.0 * PI)).abs() < 1e-6, "{}", round(&mut h));
    // The block's wall takes the outside edge out again; the pocket's floor, its rim.
    click_model(&mut h, right);
    let form = chamfer_form(&mut h);
    assert_eq!((form.edges, form.picked.0, form.picked.1.len()), (2, false, 2));
    click_model(&mut h, floor);
    let form = chamfer_form(&mut h);
    assert_eq!((form.edges, form.picked.0, form.picked.1.len()), (2, false, 1));
    assert!((round(&mut h) - 6.0 * PI).abs() < 1e-6, "{}", round(&mut h));
    // A choice from the row's list forgets the picks.
    chamfer_form(&mut h).edges = 0;
    h.frames(3);
    assert_eq!((chamfer_form(&mut h).edges, h.app.dialog.as_ref().map(|d| d.inputs[0].items.len())), (0, Some(0)));
    assert!((round(&mut h) - (200.0 + 2.0 * PI)).abs() < 1e-6);
    // The outside edge the row stands for counts as picked: one click on a wall of the block
    // takes it out, and nothing is lit for it. With no edge picked the form says what to do,
    // and Create does nothing.
    click_model(&mut h, right);
    let form = chamfer_form(&mut h);
    assert_eq!((form.edges, form.none_picked(), form.pick_missed()), (2, true, false));
    assert_eq!(h.app.dialog.as_ref().map(|d| d.inputs[0].items.len()), Some(0));
    assert!(h.widget(tr("manufacture.chamfer_none_picked")).is_some() && h.widget("0 of 3, picked on the model").is_some());
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"].clone()), ("chamfer", json!([])));
    // A second click puts it back, lit now, which is the row's own choice again; a third takes
    // it out again.
    click_model(&mut h, right);
    assert_eq!((chamfer_form(&mut h).edges, h.app.dialog.as_ref().map(|d| d.inputs[0].items.len())), (0, Some(1)));
    assert!((round(&mut h) - (200.0 + 2.0 * PI)).abs() < 1e-6);
    click_model(&mut h, right);
    assert!(chamfer_form(&mut h).none_picked());
    // All the top edges, from the row, then one click on the pocket's wall: all but its rim.
    chamfer_form(&mut h).edges = 1;
    h.frames(3);
    click_model(&mut h, wall);
    let form = chamfer_form(&mut h);
    assert_eq!((form.edges, form.picked.0, form.picked.1.len()), (2, true, 1));
    assert!((round(&mut h) - (200.0 + 2.0 * PI + 6.0 * PI)).abs() < 1e-6, "{}", round(&mut h));
    // The outside edge, from the row, and the hole's rim clicked: both.
    chamfer_form(&mut h).edges = 0;
    h.frames(3);
    click_model(&mut h, hole);
    let form = chamfer_form(&mut h);
    assert_eq!((form.edges, form.picked.0, form.picked.1.len()), (2, true, 1));
    // Created on the hole's rim alone (the outside edge clicked out): the operation breaks
    // that edge alone, and the picking stops.
    click_model(&mut h, front);
    assert_eq!((chamfer_form(&mut h).edges, chamfer_form(&mut h).picked.0), (2, false));
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    assert!(h.app.dialog.is_none());
    let kept = data(&mut h)["setups"][0]["operations"][0]["operation"]["chamfer"].clone();
    assert_eq!((kept["edges"].clone(), kept.get("outside"), kept["openings"].as_array().map(Vec::len)), (json!("picked"), None, Some(1)), "{kept}");
    let sim = h.app.run("cam.simulate", json!({"setup": "setup-1"})).unwrap();
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    // Changed from its row it keeps the edge picked, whatever else is changed.
    row_menu(&mut h, "Chamfer 1 (T1)", "manufacture.edit");
    assert_eq!((open(&h), chamfer_form(&mut h).edges, chamfer_form(&mut h).picked.1.len()), ("chamfer", 2, 1));
    (chamfer_form(&mut h).width, chamfer_form(&mut h).typed_width) = (0.8, true);
    h.frames(3);
    press(&mut h, "OK");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let after = data(&mut h)["setups"][0]["operations"][0]["operation"]["chamfer"].clone();
    assert_eq!((after["edges"].clone(), after["openings"].clone(), after["width"].clone()), (json!("picked"), kept["openings"].clone(), json!(0.8)));
}

/// The block with a pocket 20 x 20 in it, 1.8 deep, and two holes of 8 through it, at X 36 and X 50;
/// a 10 mm, 90 degree chamfer mill (T1); and Chamfer open on it, seen from the corner. A tip that is
/// 1.6 below the chamfer and not 1 goes 2.1 down, which is more than the pocket.
fn chamfer_by_a_shallow_pocket() -> Harness {
    let mut h = harness();
    block(&mut h);
    h.app.run("solid.box", json!({"length": 20, "width": 20, "height": 5, "corner": [4, 10, 18.2], "operation": "cut"})).unwrap();
    for x in [36, 50] {
        h.app.run("solid.cylinder", json!({"diameter": 8, "height": 30, "base": [x, 20, -5], "operation": "cut"})).unwrap();
    }
    add_tool(&mut h, "chamfer_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.op.chamfer");
    form_tab(&mut h, "geometry");
    h
}

/// The far side of the wall of its hole at `x`, just under its mouth.
fn by_hole(x: f64) -> [f64; 3] {
    [x - 8.0_f64.sqrt(), 20.0 + 8.0_f64.sqrt(), 19.0]
}

#[test]
fn chamfer_keeps_the_edges_clicked_while_its_numbers_change() {
    let mut h = chamfer_by_a_shallow_pocket();
    let numbers: [(&str, fn(&mut ChamferForm)); 5] = [
        ("speed", |form| (form.rpm, form.typed_rpm) = (3000.0, true)),
        ("feed", |form| (form.feed, form.typed_feed) = (400.0, true)),
        ("direction", |form| form.direction = 1),
        ("width", |form| (form.width, form.typed_width) = (0.4, true)),
        ("tip", |form| (form.tip_below, form.typed_tip_below) = (0.9, true)),
    ];
    let mut lost = Vec::new();
    for (name, change) in numbers {
        // The rim of one hole, with the outside edge the form starts with.
        chamfer_form(&mut h).edges = 0;
        h.frames(3);
        click_model(&mut h, by_hole(50.0));
        let picked = chamfer_form(&mut h).picked.clone();
        assert_eq!((chamfer_form(&mut h).edges, picked.0, picked.1.len()), (2, true, 1), "{name}");
        change(chamfer_form(&mut h));
        h.frames(3);
        let form = chamfer_form(&mut h);
        if (form.edges, &form.picked) != (2, &picked) {
            lost.push(name);
        }
        // The same click takes it out again: it is the one picked.
        click_model(&mut h, by_hole(50.0));
        if chamfer_form(&mut h).edges != 0 {
            lost.push("to take out");
        }
    }
    assert!(lost.is_empty(), "lost: {lost:?}");
}

#[test]
fn chamfer_leaves_an_opening_clicked_out_while_the_tool_can_break_fewer() {
    let mut h = chamfer_by_a_shallow_pocket();
    let rims = |h: &mut Harness| {
        let params = chamfer_form(h).params();
        solidcraft_engine::cmd::manufacture_rims(&h.app.session, &params).unwrap()
    };
    // All of them, and the hole that is listed next after the pocket clicked out.
    chamfer_form(&mut h).edges = 1;
    h.frames(3);
    let listed = rims(&mut h);
    let pocket = listed.iter().position(|at| at[0] < 0.0).unwrap();
    assert!(listed.len() == 3 && pocket < 2, "a hole is listed after the pocket: {listed:?}");
    let (out, kept) = if listed[pocket + 1][0] < 12.0 { (36.0, 50.0) } else { (50.0, 36.0) };
    click_model(&mut h, by_hole(out));
    let has = |h: &mut Harness, x: f64| chamfer_form(h).picked.1.iter().any(|at| (at[0] - (x - 30.0)).hypot(at[1]) < 4.0);
    assert_eq!((chamfer_form(&mut h).edges, chamfer_form(&mut h).picked.1.len(), has(&mut h, out), has(&mut h, kept)), (2, 2, false, true));
    // The tool's point goes deeper than the pocket now, whose rim it can't break. Then the outside
    // edge is clicked out: of the holes, only the one that was picked still is.
    (chamfer_form(&mut h).tip_below, chamfer_form(&mut h).typed_tip_below) = (1.6, true);
    h.frames(3);
    assert_eq!(rims(&mut h).len(), 2);
    click_model(&mut h, [60.0, 20.0, 10.0]);
    assert!(!chamfer_form(&mut h).picked.0);
    assert_eq!((has(&mut h, out), has(&mut h, kept)), (false, true), "{out} was clicked out: {:?}", chamfer_form(&mut h).picked);
    // The pocket's rim is said to be left sharp, with any tab, and a click on that opens Passes. It
    // is still picked: with the tip where it was it is broken again, and the hole is still out.
    let sharp = solidcraft_ui_text::format("manufacture.chamfer_left_sharp", &[("count", "1")]);
    press(&mut h, &sharp);
    assert!(h.widget(tr("manufacture.chamfer_tip_below")).is_some());
    for again in [false, true] {
        // No width is nothing to find edges for, and lets go of none; nor does the same width again
        // (the second time with nothing else changed).
        let width = chamfer_form(&mut h).width;
        (chamfer_form(&mut h).width, chamfer_form(&mut h).typed_width) = (0.0, true);
        h.frames(3);
        assert!(chamfer_form(&mut h).worked.trouble().is_some());
        chamfer_form(&mut h).width = width;
        chamfer_form(&mut h).tip_below = 1.0;
        h.frames(3);
        assert!(h.widget(&sharp).is_none(), "again: {again}");
        assert_eq!(
            (chamfer_form(&mut h).picked.0, chamfer_form(&mut h).picked.1.len(), has(&mut h, out), has(&mut h, kept)),
            (false, 2, false, true),
            "again: {again}"
        );
    }
    assert!(h.widget(tr("manufacture.found_changed")).is_none(), "the model is as it was");
}

#[test]
fn chamfer_has_its_rows_in_tabs_and_lets_go_of_its_picks_when_the_model_changes() {
    let mut h = chamfer_by_a_shallow_pocket();
    let rows = [
        ("tool", tr("manufacture.face_spindle_speed")),
        ("geometry", tr("manufacture.chamfer_edges")),
        ("heights", tr("manufacture.height_retract")),
        ("passes", tr("manufacture.chamfer_width")),
    ];
    for (tab, _) in rows {
        form_tab(&mut h, tab);
        for (of, row) in rows {
            assert_eq!(h.widget(row).is_some(), of == tab, "{row} with {tab} open");
        }
        assert!(h.widget(tr("manufacture.face_time")).is_some() && h.widget(tr("manufacture.chamfer_tip_z")).is_some(), "{tab}");
    }
    // A hole's rim is clicked, and the outside edge out. With another tab open a click on the other
    // hole is neither the form's pick nor the app's own.
    form_tab(&mut h, "geometry");
    click_model(&mut h, by_hole(50.0));
    click_model(&mut h, [60.0, 20.0, 10.0]);
    let picked = chamfer_form(&mut h).picked.clone();
    assert_eq!((picked.0, picked.1.len()), (false, 1));
    for tab in ["passes", "heights", "tool"] {
        form_tab(&mut h, tab);
        click_model(&mut h, by_hole(36.0));
        assert_eq!((chamfer_form(&mut h).edges, &chamfer_form(&mut h).picked), (2, &picked), "{tab}");
        assert!(h.app.session.selection.is_empty(), "{tab}: {:?}", h.app.session.selection);
    }
    // A third hole is cut with that tab open: nothing that was picked stands. No edge is, which is
    // said, as is that the model changed; the outside edge, which was clicked out, is not broken.
    let cut = |h: &mut Harness, y: f64| {
        h.app.run("solid.cylinder", json!({"diameter": 6, "height": 30, "base": [43, y, -5], "operation": "cut"})).unwrap();
        h.frames(3);
    };
    cut(&mut h, 33.0);
    assert!(chamfer_form(&mut h).none_picked());
    assert!(h.widget(tr("manufacture.found_changed")).is_some());
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"].clone()), ("chamfer", json!([])));
    press(&mut h, tr("manufacture.chamfer_none_picked"));
    click_model(&mut h, by_hole(50.0));
    assert_eq!((chamfer_form(&mut h).edges, &chamfer_form(&mut h).picked), (2, &picked));
    // All the edges, from the row, are all of them when a fourth is cut. Its own is clicked out then.
    chamfer_form(&mut h).edges = 1;
    h.frames(3);
    form_tab(&mut h, "passes");
    cut(&mut h, 7.0);
    let entries = |h: &mut Harness| chamfer_form(h).worked.get().and_then(|(_, preview)| preview.numbers["entries"].as_array().map(Vec::len));
    assert_eq!((chamfer_form(&mut h).edges, entries(&mut h)), (1, Some(6)), "the outside edge, the pocket and four holes");
    form_tab(&mut h, "geometry");
    let across = 3.0 * std::f64::consts::FRAC_1_SQRT_2;
    click_model(&mut h, [43.0 - across, 7.0 + across, 19.0]);
    assert_eq!((chamfer_form(&mut h).edges, entries(&mut h)), (2, Some(5)));
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0]["operation"]["chamfer"].clone();
    assert_eq!((kept["outside"].clone(), kept["openings"].as_array().map(Vec::len)), (json!(true), Some(4)), "{kept}");
}

#[test]
fn chamfer_offers_a_drill_and_starts_with_a_chamfer_mill() {
    let mut h = harness();
    block(&mut h);
    add_tool(&mut h, "drill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    // With a drill alone (T1) it starts with that, and says so with any tab: a click opens Tool.
    ribbon(&mut h, "cam.op.chamfer");
    let words = "tool 1 is a drill, not made to cut a chamfer";
    let warning = |h: &mut Harness| {
        let warnings = chamfer_form(h).worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        warnings.iter().find(|warning| warning.text.contains(words)).map(|warning| warning.text.clone())
    };
    form_tab(&mut h, "passes");
    let text = warning(&mut h).unwrap();
    press(&mut h, &shown(&text));
    assert!(h.widget(tr("manufacture.face_spindle_speed")).is_some() && h.widgets(&shown(&text)).len() == 1);
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"][0]["tool"].clone()), ("none", json!(1)), "{:?}", h.app.status);
    // With a chamfer mill as well (T2) it starts with that, and the drill is there to be picked.
    add_tool(&mut h, "chamfer_mill", 10.0);
    ribbon(&mut h, "cam.op.chamfer");
    let form = chamfer_form(&mut h);
    assert_eq!((form.params()["tool"].clone(), form.tool), (json!(2), 1));
    assert_eq!(warning(&mut h), None);
    chamfer_form(&mut h).tool = 0;
    h.frames(3);
    assert!(warning(&mut h).is_some());
}

fn engrave_form(h: &mut Harness) -> &mut EngraveForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Engrave(form)) => form,
        _ => panic!("Engrave is not open"),
    }
}

#[test]
fn engrave_follows_a_sketch_and_keeps_only_what_is_typed() {
    // The block (60 x 40 x 20) with an L drawn on its top: 30 along X and 20 along Y. It is
    // made in Design, where sketches are drawn.
    let mut h = Harness::new();
    h.app.preferences.manufacture_units = "design".into();
    h.app.home.open = false;
    block(&mut h);
    h.app.run("sketch.create", json!({"plane": "XY", "offset": 20})).unwrap();
    h.app.run("sketch.line", json!({"points": [[10, 10], [40, 10], [40, 30]]})).unwrap();
    h.app.run("sketch.finish", json!({})).unwrap();
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.frames(2);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    // No tool that engraves yet: the form says what to add.
    panel_menu(&mut h, "MILLING", "cam.op.engrave");
    h.frames(3);
    assert_eq!(open(&h), "engrave");
    assert!(h.widget(tr("manufacture.no_tool_for_engrave")).is_some());
    press(&mut h, "Cancel");
    // With a 10 mm, 90 degree chamfer mill (T1) it opens on the sketch: 50 mm of curve, the tip
    // 0.2 below the block's top (Z -1 in the WCS), a groove 0.4 wide.
    add_tool(&mut h, "chamfer_mill", 10.0);
    panel_menu(&mut h, "MILLING", "cam.op.engrave");
    h.frames(3);
    let form = engrave_form(&mut h);
    assert_eq!((form.sketches().len(), form.sketch, form.depth, form.typed_depth), (1, 0, 0.2, false));
    let name = form.sketch_name.clone();
    assert_eq!((name.is_empty(), form.sketches()[0].name == name), (false, true));
    let numbers = |h: &mut Harness| engrave_form(h).worked.get().map(|(_, preview)| preview.numbers.clone()).unwrap();
    let n = numbers(&mut h);
    assert!((n["length"].as_f64().unwrap() - 50.0).abs() < 1e-9 && (n["z"].as_f64().unwrap() + 1.2).abs() < 1e-9, "{n}");
    assert!((n["width"].as_f64().unwrap() - 0.4).abs() < 1e-9 && n["runs"].as_u64() == Some(1), "{n}");
    let rows =
        [("tool", tr("manufacture.face_spindle_speed")), ("geometry", tr("manufacture.engrave_note")), ("heights", tr("manufacture.engrave_depth"))];
    for (tab, _) in rows {
        form_tab(&mut h, tab);
        for (of, row) in rows {
            assert_eq!(h.widget(row).is_some(), of == tab, "{row} with {tab} open");
        }
        assert!(h.widget(tr("manufacture.engrave_width")).is_some() && h.widget(tr("manufacture.face_time")).is_some(), "{tab}");
    }
    assert!(h.step(&json!({"click": {"handle": "dialog:form_tab:passes"}})).is_err(), "an engraving has nothing in Passes");
    // Nothing typed: the command is given the sketch's name alone.
    assert_eq!(engrave_form(&mut h).params()["engrave"], json!({"sketch": name}));
    // A depth typed is kept; the speed and feed are the tool's own and are not.
    let form = engrave_form(&mut h);
    (form.depth, form.typed_depth) = (0.4, true);
    h.frames(3);
    assert!((numbers(&mut h)["z"].as_f64().unwrap() + 1.4).abs() < 1e-9);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0].clone();
    assert_eq!((kept["name"].clone(), kept["operation"]["kind"].clone()), (json!("Engrave 1"), json!("engrave")));
    let engrave = kept["operation"]["engrave"].clone();
    assert_eq!((engrave["sketch"].clone(), engrave["depth"].clone(), engrave["rpm"].clone()), (json!(name), json!(0.4), json!(null)));
    let sim = h.app.run("cam.simulate", json!({"setup": "setup-1"})).unwrap();
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
    // Changed from its row it opens on what it has, and a new depth is the change.
    row_menu(&mut h, "Engrave 1 (T1)", "manufacture.edit");
    assert_eq!(open(&h), "engrave");
    let form = engrave_form(&mut h);
    assert_eq!((form.sketch_name.clone(), form.depth, form.typed_depth), (name.clone(), 0.4, true));
    engrave_form(&mut h).depth = 0.3;
    h.frames(3);
    press(&mut h, "OK");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let engrave = data(&mut h)["setups"][0]["operations"][0]["operation"]["engrave"].clone();
    assert_eq!((engrave["sketch"].clone(), engrave["depth"].clone()), (json!(name), json!(0.3)));
    // A second sketch is another choice of the row, and choosing it engraves that one.
    h.app.run("sketch.create", json!({"plane": "XY", "offset": 20})).unwrap();
    h.app.run("sketch.line", json!({"points": [[5, 35], [25, 35]]})).unwrap();
    h.app.run("sketch.finish", json!({})).unwrap();
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.frames(2);
    panel_menu(&mut h, "MILLING", "cam.op.engrave");
    h.frames(3);
    assert_eq!((engrave_form(&mut h).sketches().len(), engrave_form(&mut h).sketch_name.clone()), (2, name.clone()));
    engrave_form(&mut h).sketch = 1;
    h.frames(3);
    let form = engrave_form(&mut h);
    assert!(form.sketch_name != name && form.sketch == 1);
    assert!((numbers(&mut h)["length"].as_f64().unwrap() - 20.0).abs() < 1e-9);
}

#[test]
fn engrave_starts_with_a_tool_made_for_it_and_a_click_on_a_warning_opens_its_tab() {
    let mut h = Harness::new();
    h.app.preferences.manufacture_units = "design".into();
    h.app.home.open = false;
    block(&mut h);
    h.app.run("sketch.create", json!({"plane": "XY", "offset": 20})).unwrap();
    h.app.run("sketch.line", json!({"points": [[10, 10], [40, 10]]})).unwrap();
    h.app.run("sketch.finish", json!({})).unwrap();
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.frames(2);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    // A drill (T1) is offered, and the chamfer mill (T2) is what it starts with. Each has 40 mm of flutes.
    add_tool(&mut h, "drill", 6.0);
    add_tool(&mut h, "chamfer_mill", 10.0);
    panel_menu(&mut h, "MILLING", "cam.op.engrave");
    let warnings = |h: &mut Harness| -> Vec<String> {
        let worked = engrave_form(h).worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        worked.iter().map(|warning| shown(&warning.text)).collect()
    };
    assert_eq!((engrave_form(&mut h).tool, warnings(&mut h)), (1, vec![]));
    let form = engrave_form(&mut h);
    (form.tool, form.depth, form.typed_depth) = (0, 40.5, true);
    h.frames(3);
    let said = warnings(&mut h);
    assert!(said.len() == 2 && said[0].contains("is a drill, not made to engrave") && said[1].contains("past tool 1's 40 mm of flutes"), "{said:?}");
    for (text, row) in [(&said[1], "manufacture.engrave_depth"), (&said[0], "manufacture.face_spindle_speed")] {
        form_tab(&mut h, "geometry");
        assert_eq!(h.widgets(text).len(), 1);
        press(&mut h, text);
        assert!(h.widget(tr(row)).is_some(), "{row}");
    }
    press(&mut h, "Create");
    assert_eq!((open(&h), data(&mut h)["setups"][0]["operations"][0]["tool"].clone()), ("none", json!(1)), "{:?}", h.app.status);
}

#[test]
fn engrave_follows_the_sketch_chosen_when_its_own_is_no_longer_there() {
    // Two sketches on the block's top, 50 and 20 mm long, and an engraving of one that is gone.
    let mut h = Harness::new();
    h.app.preferences.manufacture_units = "design".into();
    h.app.home.open = false;
    block(&mut h);
    for points in [json!([[10, 10], [40, 10], [40, 30]]), json!([[5, 35], [25, 35]])] {
        h.app.run("sketch.create", json!({"plane": "XY", "offset": 20})).unwrap();
        h.app.run("sketch.line", json!({"points": points})).unwrap();
        h.app.run("sketch.finish", json!({})).unwrap();
    }
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.frames(2);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    add_tool(&mut h, "chamfer_mill", 10.0);
    panel_menu(&mut h, "MILLING", "cam.op.engrave");
    let names: Vec<String> = engrave_form(&mut h).sketches().iter().map(|sketch| sketch.name.clone()).collect();
    assert_eq!(names.len(), 2);
    press(&mut h, "Create");
    h.app.run("cam.op.edit", json!({"id": "op-1", "engrave": {"sketch": "Gone"}})).unwrap();
    // Its form has that name first, then the two there are. Each row is the sketch it says.
    let mut chosen = Vec::new();
    for row in [1, 2] {
        row_menu(&mut h, "Engrave 1 (T1)", "manufacture.edit");
        h.frames(3);
        let form = engrave_form(&mut h);
        assert_eq!((form.sketch_name.as_str(), form.sketch), ("Gone", 0));
        form.sketch = row;
        h.frames(3);
        chosen.push(engrave_form(&mut h).sketch_name.clone());
        press(&mut h, "Cancel");
    }
    assert_eq!(chosen, names);
}

#[test]
fn pocket_cuts_only_what_a_wider_tool_left_when_told_of_one() {
    let mut h = harness();
    // The plate's big pocket alone (60 x 40), with the 10 mm end mill (T1).
    pocketed_plate(&mut h);
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.pocket");
    pocket_form(&mut h).pocket = 1;
    h.frames(3);
    // The whole pocket unless told of a tool before: nothing is said of one to the command.
    let form = pocket_form(&mut h);
    assert_eq!((form.rest, form.params()["pocket"].get("rest")), (0.0, None));
    let whole = form.worked.get().map(|(_, preview)| preview.cut_minutes).unwrap();
    form_tab(&mut h, "passes");
    assert!(h.widget(tr("manufacture.pocket_rest")).is_some() && h.widget(tr("manufacture.pocket_rest_note")).is_none());
    // After a 20 mm tool: four cuts at a level, one in each corner, in a small part of the time.
    pocket_form(&mut h).rest = 20.0;
    h.frames(3);
    let form = pocket_form(&mut h);
    assert_eq!(form.params()["pocket"]["rest"], json!(20.0));
    let (minutes, numbers) = form.worked.get().map(|(_, preview)| (preview.cut_minutes, preview.numbers.clone())).unwrap();
    assert_eq!(numbers["rest"], json!([4]), "{numbers}");
    assert!(minutes < 0.3 * whole, "{minutes} {whole}");
    assert!(h.widget(tr("manufacture.pocket_rest_note")).is_some());
    // A tool that is not the wider one is refused in the form, with why, and nothing is made.
    pocket_form(&mut h).rest = 8.0;
    h.frames(3);
    assert!(pocket_form(&mut h).worked.trouble().is_some_and(|why| why.contains("rest machining is after a wider tool")));
    pocket_form(&mut h).rest = 20.0;
    h.frames(3);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    assert_eq!(data(&mut h)["setups"][0]["operations"][0]["operation"]["pocket"]["rest"], json!(20.0));
    // The form that changes it opens on it, and taking it away is the whole pocket again.
    row_menu(&mut h, "Pocket 1 (T1)", "manufacture.edit");
    assert_eq!(open(&h), "pocket");
    assert_eq!(pocket_form(&mut h).rest, 20.0);
    pocket_form(&mut h).rest = 0.0;
    h.frames(3);
    press(&mut h, "OK");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    assert_eq!(data(&mut h)["setups"][0]["operations"][0]["operation"]["pocket"]["rest"], json!(null));
}

fn thread_form(h: &mut Harness) -> &mut ThreadForm {
    match h.app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Thread(form)) => form,
        _ => panic!("Thread Mill is not open"),
    }
}

#[test]
fn thread_mill_offers_the_holes_and_suggests_the_thread_they_are_drilled_for() {
    let mut h = harness();
    // The block (60 x 40 x 20) with two holes of 8.4 through it, as drilled for M10 x 1.5.
    block(&mut h);
    for x in [15, 45] {
        h.app.run("solid.cylinder", json!({"diameter": 8.4, "height": 30, "base": [x, 20, -5], "operation": "cut"})).unwrap();
    }
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    // Thread Mill is in the Drilling panel's menu. No tool yet: the form says what to add.
    panel_menu(&mut h, "DRILLING", "cam.op.thread");
    h.frames(3);
    assert_eq!(open(&h), "thread");
    assert!(h.widget(tr("manufacture.no_tool_for_thread")).is_some());
    press(&mut h, "Cancel");
    // Add Tool makes one: 7 mm across, teeth 1.5 apart along 22 mm (T1).
    let mut tool = ToolForm::new(&h.app);
    tool.kind = KINDS.iter().position(|k| k.0 == "thread_mill").unwrap();
    (tool.diameter, tool.pitch, tool.flute_length, tool.overall_length) = (7.0, 1.5, 22.0, 60.0);
    (tool.flutes, tool.tip_angle) = (tool.usual_flutes(), tool.usual_tip_angle());
    assert!(tool.accept(&mut h.app).is_none(), "{:?}", h.app.status);
    let made = data(&mut h)["tools"][0].clone();
    assert_eq!((made["kind"].clone(), made["geometry"]["thread_pitch"].clone()), (json!("thread_mill"), json!(1.5)));
    // The form opens on the two holes and suggests the thread they are drilled for: 8.4 and
    // 1.0825 pitches is 10.02, M10; all the way through; two passes, right-hand.
    panel_menu(&mut h, "DRILLING", "cam.op.thread");
    h.frames(3);
    let form = thread_form(&mut h);
    assert_eq!((form.groups().len(), form.diameter, form.depth, form.passes, form.hand), (1, 10.0, 20.0, 2, 0));
    let numbers = |h: &mut Harness| thread_form(h).worked.get().map(|(_, preview)| preview.numbers.clone()).unwrap();
    let n = numbers(&mut h);
    // Drilled to 8.376; the tool's teeth are longer than the thread, so one turn a pass.
    assert!(
        (n["minor"].as_f64().unwrap() - 8.376).abs() < 1e-3 && n["turns"].as_u64() == Some(1) && n["passes"].as_array().map(Vec::len) == Some(2),
        "{n}"
    );
    form_tab(&mut h, "geometry");
    assert!(h.widget(tr("manufacture.thread_drill")).is_some() && h.widget(tr("manufacture.thread_note")).is_some());
    let thread = thread_form(&mut h).params()["thread"].clone();
    assert_eq!(
        (thread["holes"].as_array().map(Vec::len), thread["diameter"].clone(), thread["depth"].clone(), thread.get("hand"), thread.get("passes")),
        (Some(2), json!(10.0), json!(20.0), None, None)
    );
    // A depth typed is the depth; a thread the tool does not go into is refused in the form.
    let form = thread_form(&mut h);
    (form.depth, form.typed_depth) = (12.0, true);
    h.frames(3);
    assert_eq!(numbers(&mut h)["bottom"].as_f64().map(|z| (z * 1e6).round() / 1e6), Some(-13.0));
    let form = thread_form(&mut h);
    (form.diameter, form.typed_diameter) = (8.0, true);
    h.frames(3);
    assert!(thread_form(&mut h).worked.trouble().is_some_and(|why| why.contains("does not go into a hole drilled for this thread")));
    let form = thread_form(&mut h);
    (form.diameter, form.typed_diameter) = (10.0, true);
    h.frames(3);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0].clone();
    assert_eq!((kept["name"].clone(), kept["operation"]["kind"].clone()), (json!("Thread Mill 1"), json!("thread")));
    let thread = kept["operation"]["thread"].clone();
    assert_eq!(
        (thread["diameter"].clone(), thread["depth"].clone(), thread["holes"].as_array().map(Vec::len), thread["hand"].clone()),
        (json!(10.0), json!(12.0), Some(2), json!("right"))
    );
    // The simulation cannot show a thread: the operation is left out of it, and it says why.
    let sim = h.app.run("cam.simulate", json!({"setup": "setup-1"})).unwrap();
    assert!(sim["operations"][0]["skipped"].as_str().is_some_and(|why| why.contains("cuts a thread")), "{sim:#}");
    // Changed from its row it keeps its holes; left-hand in three passes is the change.
    row_menu(&mut h, "Thread Mill 1 (T1)", "manufacture.edit");
    assert_eq!(open(&h), "thread");
    let form = thread_form(&mut h);
    assert_eq!((form.diameter, form.depth, form.passes, form.hand), (10.0, 12.0, 2, 0));
    (form.hand, form.passes) = (1, 3);
    h.frames(3);
    assert_eq!(thread_form(&mut h).worked.trouble(), None);
    press(&mut h, "OK");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let after = data(&mut h)["setups"][0]["operations"][0]["operation"]["thread"].clone();
    assert_eq!(
        (after["hand"].clone(), after["passes"].clone(), after["holes"].clone(), after["depth"].clone()),
        (json!("left"), json!(3), thread["holes"].clone(), json!(12.0))
    );
}

#[test]
fn thread_mill_takes_any_tool_and_asks_for_the_pitch_of_one_that_has_none() {
    // A block with a hole drilled for 1/2-13, and a 6 mm end mill (T1) with 40 mm of flutes.
    let mut h = harness();
    block(&mut h);
    let drilled = 27.0 / 64.0 * 25.4;
    h.app.run("solid.cylinder", json!({"diameter": drilled, "height": 30, "base": [30, 20, -5], "operation": "cut"})).unwrap();
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    add_tool(&mut h, "flat_end_mill", 6.0);
    panel_menu(&mut h, "DRILLING", "cam.op.thread");
    let form = thread_form(&mut h);
    assert_eq!((form.tool, form.pitch, form.diameter, form.worked.get().is_some()), (0, 0.0, 0.0, false));
    // That a pitch is to be typed is said once, with any tab, and a click on it opens Geometry.
    form_tab(&mut h, "passes");
    press(&mut h, tr("manufacture.thread_pitch_missing"));
    assert!(h.widget(tr("manufacture.tool_thread_pitch")).is_some());
    let why = thread_form(&mut h).worked.trouble().unwrap().to_string();
    assert!(why.contains("has no thread pitch") && h.widget(&shown(&why)).is_none(), "{why}");
    press(&mut h, "Create");
    assert_eq!(open(&h), "thread");
    // 13 an inch, as it is typed to four places: the size the hole is for, and what to check.
    let form = thread_form(&mut h);
    (form.pitch, form.typed_pitch) = (0.0769 * 25.4, true);
    h.frames(3);
    let form = thread_form(&mut h);
    assert!((form.diameter - 12.7).abs() < 1e-9 && form.worked.trouble().is_none(), "{} {:?}", form.diameter, form.worked.trouble());
    assert!(h.widget(tr("manufacture.thread_pitch_missing")).is_none());
    let warnings = |h: &mut Harness| -> Vec<String> {
        let warnings = thread_form(h).worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        warnings.iter().map(|warning| shown(&warning.text)).collect()
    };
    let said = warnings(&mut h);
    assert!(said.len() == 2 && said[0].contains("not made to mill a thread") && said[1].contains("longer than the pitch"), "{said:?}");
    assert!(said.iter().all(|text| h.widgets(text).len() == 1), "{said:?}");
    press(&mut h, &said[1]);
    assert!(h.widget(tr("manufacture.face_spindle_speed")).is_some());
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0].clone();
    assert_eq!((kept["tool"].clone(), kept["operation"]["thread"]["pitch"].clone()), (json!(1), json!(0.0769 * 25.4)));
    // Changed from its row it has the pitch that was typed.
    row_menu(&mut h, "Thread Mill 1 (T1)", "manufacture.edit");
    let form = thread_form(&mut h);
    assert!(form.typed_pitch && (form.pitch - 0.0769 * 25.4).abs() < 1e-12 && (form.diameter - 12.7).abs() < 1e-9);
    press(&mut h, "Cancel");
    // With a thread mill as well (T2) it starts with that and its own pitch, which is not kept. One
    // typed is, until it is taken out or another tool is picked.
    let mut tool = ToolForm::new(&h.app);
    tool.kind = KINDS.iter().position(|k| k.0 == "thread_mill").unwrap();
    (tool.diameter, tool.pitch, tool.flute_length, tool.overall_length) = (8.0, 1.5, 1.5, 60.0);
    (tool.flutes, tool.tip_angle) = (tool.usual_flutes(), tool.usual_tip_angle());
    assert!(tool.accept(&mut h.app).is_none(), "{:?}", h.app.status);
    panel_menu(&mut h, "DRILLING", "cam.op.thread");
    let state = |h: &mut Harness| {
        let form = thread_form(h);
        (form.params()["tool"].clone(), form.pitch, form.params()["thread"].get("pitch").cloned())
    };
    assert_eq!(state(&mut h), (json!(2), 1.5, None));
    // It sticks 11.5 out of its holder: there is something to say of a thread 20 deep, and not of one of 10.
    let said = warnings(&mut h);
    assert!(said.len() == 1 && said[0].contains("more than the 11.5 mm tool 2 reaches down a hole"), "{said:?}");
    form_tab(&mut h, "tool");
    press(&mut h, &said[0]);
    assert!(h.widget(tr("manufacture.thread_depth")).is_some());
    (thread_form(&mut h).depth, thread_form(&mut h).typed_depth) = (10.0, true);
    h.frames(3);
    assert_eq!(warnings(&mut h), Vec::<String>::new());
    for (typed, kept) in [(2.0, Some(json!(2.0))), (0.0, None)] {
        let form = thread_form(&mut h);
        (form.pitch, form.typed_pitch) = (typed, true);
        h.frames(3);
        assert_eq!(state(&mut h), (json!(2), if typed > 0.0 { typed } else { 1.5 }, kept));
    }
    (thread_form(&mut h).pitch, thread_form(&mut h).typed_pitch) = (2.0, true);
    h.frames(3);
    thread_form(&mut h).tool = 0;
    h.frames(3);
    assert_eq!(state(&mut h), (json!(1), 0.0, None));
    // With no pitch there is no size to suggest, and not the last tool's.
    assert_eq!(thread_form(&mut h).diameter, 0.0);
}

#[test]
fn thread_mill_has_its_rows_in_tabs_and_with_another_open_keeps_no_pick_of_another_list() {
    // The holes of 6 are the first group: at (20, -10), (-20, 10) and (20, 10) in the WCS, in that order.
    let mut h = harness();
    holed(&mut h);
    let mut tool = ToolForm::new(&h.app);
    tool.kind = KINDS.iter().position(|k| k.0 == "thread_mill").unwrap();
    (tool.diameter, tool.pitch, tool.flute_length, tool.overall_length) = (4.0, 1.0, 1.0, 60.0);
    (tool.flutes, tool.tip_angle) = (tool.usual_flutes(), tool.usual_tip_angle());
    assert!(tool.accept(&mut h.app).is_none(), "{:?}", h.app.status);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    panel_menu(&mut h, "DRILLING", "cam.op.thread");
    let rows = [
        ("tool", tr("manufacture.face_spindle_speed")),
        ("geometry", tr("manufacture.thread_diameter")),
        ("heights", tr("manufacture.thread_depth")),
    ];
    for tab in ["tool", "geometry", "heights", "passes"] {
        form_tab(&mut h, tab);
        for (of, row) in rows {
            assert_eq!(h.widget(row).is_some(), of == tab, "{row} with {tab} open");
        }
        // The one row in Passes is called what its tab is.
        assert_eq!(h.widgets(tr("manufacture.thread_passes")).len() > 1, tab == "passes", "{tab}");
        assert!(h.widget(tr("manufacture.face_time")).is_some() && h.widget(tr("manufacture.thread_drill")).is_some(), "{tab}");
    }
    let across = std::f64::consts::FRAC_1_SQRT_2 * 3.0;
    let wall = |x: f64, y: f64| [x - across, y + across, 18.0];
    let holes = |h: &mut Harness| thread_form(h).params()["thread"]["holes"].clone();
    // One of them is clicked. With another tab open a click on the next is neither the form's pick nor the app's own.
    form_tab(&mut h, "geometry");
    click_model(&mut h, wall(50.0, 30.0));
    assert_eq!((thread_form(&mut h).holes.picks.clone(), holes(&mut h)), (vec![2], json!([[20.0, 10.0]])));
    for tab in ["passes", "heights", "tool"] {
        form_tab(&mut h, tab);
        click_model(&mut h, wall(50.0, 10.0));
        assert_eq!(holes(&mut h), json!([[20.0, 10.0]]), "{tab}");
        assert!(h.app.session.selection.is_empty(), "{tab}: {:?}", h.app.session.selection);
    }
    // A hole of 6 is cut that comes first in the group, so the third is another one now: all four are threaded, and
    // the form says to check.
    h.app.run("solid.cylinder", json!({"diameter": 6, "height": 30, "base": [20, 4, -5], "operation": "cut"})).unwrap();
    h.frames(3);
    let group = thread_form(&mut h).groups()[0].holes.clone();
    assert!(group.len() == 4 && group[2] != [20.0, 10.0], "the one picked is at another place: {group:?}");
    assert_eq!((thread_form(&mut h).holes.picks.clone(), holes(&mut h)), (vec![], json!(group)));
    press(&mut h, tr("manufacture.found_changed"));
    assert!(h.widget(tr("manufacture.hole_pick_hint")).is_some());
    // That there are no holes is said with any tab as well.
    let mut h = harness();
    block(&mut h);
    add_tool(&mut h, "flat_end_mill", 4.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    panel_menu(&mut h, "DRILLING", "cam.op.thread");
    form_tab(&mut h, "passes");
    press(&mut h, tr("manufacture.drill_no_holes"));
    assert!(h.widget(tr("manufacture.field_setup")).is_some() && h.widget(tr("manufacture.drill_holes")).is_none());
}

#[test]
fn thread_mill_says_what_goes_to_the_bottom_of_a_hole_and_where_its_depth_is_from() {
    // A hole of 8.5 drilled for M10, 12 deep in the block (its top at Z -1), and a 7 mm thread mill with one row
    // of teeth of 1.5: its tip starts 0.375 under the thread.
    let mut h = harness();
    block(&mut h);
    h.app.run("solid.cylinder", json!({"diameter": 8.5, "height": 12, "base": [30, 20, 8], "operation": "cut"})).unwrap();
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    let mut tool = ToolForm::new(&h.app);
    tool.kind = KINDS.iter().position(|k| k.0 == "thread_mill").unwrap();
    (tool.diameter, tool.pitch, tool.flute_length, tool.overall_length) = (7.0, 1.5, 1.5, 80.0);
    (tool.flutes, tool.tip_angle) = (tool.usual_flutes(), tool.usual_tip_angle());
    assert!(tool.accept(&mut h.app).is_none(), "{:?}", h.app.status);
    panel_menu(&mut h, "DRILLING", "cam.op.thread");
    let past = |h: &mut Harness| {
        let warnings = thread_form(h).worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        let said = warnings.iter().find(|w| w.text.contains("it can hit the bottom and break"));
        let text = said.map(|w| shown(&w.text));
        assert!(text.iter().all(|text| h.widget(text).is_some()), "{text:?} is not shown");
        text
    };
    assert_eq!((thread_form(&mut h).depth, past(&mut h)), (10.5, None), "a pitch short of the bottom");
    for (depth, at_bottom) in [(11.6, false), (11.7, true), (12.5, true)] {
        (thread_form(&mut h).depth, thread_form(&mut h).typed_depth) = (depth, true);
        h.frames(3);
        assert_eq!(past(&mut h).is_some(), at_bottom, "{depth}");
    }
    form_tab(&mut h, "tool");
    let text = past(&mut h).unwrap();
    press(&mut h, &text);
    assert!(h.widget(tr("manufacture.thread_depth")).is_some());
    thread_form(&mut h).typed_depth = false;
    for (from, replaced) in [("model_bottom", true), ("feature", false)] {
        thread_form(&mut h).heights.set("bottom", from, 0.0);
        h.frames(3);
        let shown = (h.widget(tr("manufacture.depth_replaced")).is_some(), h.widget(tr("manufacture.thread_depth")).is_some());
        assert_eq!((shown, past(&mut h).is_some()), ((replaced, !replaced), replaced), "{from}");
    }
}

#[test]
fn thread_mill_suggests_the_unified_size_where_its_pitch_is_an_inch_threads() {
    // The thread, its drilled hole, a thread mill that fits in it, the pitch and the major diameter, mm.
    let inch = 25.4;
    let cases = [
        ("1/4-20", 0.201 * inch, 4.0, inch / 20.0, 0.25 * inch),
        ("10-32", 0.159 * inch, 3.0, inch / 32.0, 0.19 * inch),
        ("3/8-16", 0.3125 * inch, 6.0, inch / 16.0, 0.375 * inch),
        ("1/2-13", 27.0 / 64.0 * inch, 8.0, inch / 13.0, 0.5 * inch),
        ("M6 x 1", 5.0, 4.0, 1.0, 6.0),
        ("M10 x 1.5", 8.5, 7.0, 1.5, 10.0),
    ];
    let mut wrong = Vec::new();
    for (name, hole, width, pitch, major) in cases {
        let mut h = harness();
        block(&mut h);
        h.app.run("solid.cylinder", json!({"diameter": hole, "height": 30, "base": [30, 20, -5], "operation": "cut"})).unwrap();
        h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
        let mut tool = ToolForm::new(&h.app);
        tool.kind = KINDS.iter().position(|k| k.0 == "thread_mill").unwrap();
        (tool.diameter, tool.pitch, tool.flute_length, tool.overall_length) = (width, pitch, 22.0, 60.0);
        (tool.flutes, tool.tip_angle) = (tool.usual_flutes(), tool.usual_tip_angle());
        assert!(tool.accept(&mut h.app).is_none(), "{name}: {:?}", h.app.status);
        panel_menu(&mut h, "DRILLING", "cam.op.thread");
        h.frames(3);
        let form = thread_form(&mut h);
        assert!(form.groups().len() == 1 && form.worked.trouble().is_none(), "{name}: {:?}", form.worked.trouble());
        if (form.diameter - major).abs() > 1e-6 {
            wrong.push(format!("{name}: {:.4} mm ({:.4} in), not {major:.4} mm ({:.4} in)", form.diameter, form.diameter / inch, major / inch));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn new_setup_takes_the_heights_the_tool_travels_and_lifts_at() {
    let mut h = harness();
    block(&mut h);
    add_tool(&mut h, "flat_end_mill", 10.0);
    ribbon(&mut h, "cam.setup.create");
    assert_eq!(open(&h), "setup");
    // 25 mm above the stock between cuts and 5 mm within one, until other heights are typed.
    let form = setup_form(&mut h);
    assert_eq!((form.clearance, form.retract), (25.0, 5.0));
    form_tab(&mut h, "program");
    assert!(h.widget(tr("manufacture.setup_clearance")).is_some() && h.widget(tr("manufacture.setup_retract")).is_some());
    // A clamp stands 30 mm above the stock: 40 and 3.
    let form = setup_form(&mut h);
    (form.clearance, form.retract) = (40.0, 3.0);
    h.frames(3);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    assert_eq!(data(&mut h)["setups"][0]["safe_heights"], json!({"clearance": 40.0, "retract": 3.0}));
    // An operation travels at the one: a facing's highest move is 40 mm above the stock's
    // top, which is Z 0.
    h.app.run("cam.op.face", json!({"setup": "setup-1", "tool": 1})).unwrap();
    let cut = h.app.run("cam.op.toolpath", json!({"id": "op-1"})).unwrap();
    assert_eq!(cut["max"][2].as_f64(), Some(40.0), "{}", cut["max"]);
    // The form that changes the setup opens on them, and a retract above the clearance is
    // refused with the reason.
    let form = SetupForm::edit(&h.app, "setup-1").unwrap();
    assert_eq!((form.clearance, form.retract), (40.0, 3.0));
    h.app.manufacture_workspace.dialog = Some(Dialog::Setup(form));
    h.frames(3);
    let form = setup_form(&mut h);
    (form.clearance, form.retract) = (2.0, 3.0);
    h.frames(3);
    assert!(
        setup_form(&mut h).placed.trouble().is_some_and(|why| why.contains("clearance at or above retract")),
        "{:?}",
        setup_form(&mut h).placed.trouble()
    );
    press(&mut h, "OK");
    assert_eq!(open(&h), "setup");
    assert_eq!(data(&mut h)["setups"][0]["safe_heights"], json!({"clearance": 40.0, "retract": 3.0}));
}

/// The work offset turned by the form's Flip Z and Rotate 90° (decision 0064), said in words, kept by the
/// setup, and shown again when it is changed; Reset puts the model's axes back. Worked out by hand: turned
/// over, Z is the model's -Z with X kept; a quarter turn then takes X to where Y is, the model's -Y.
#[test]
fn new_setup_turns_the_work_offset_over_and_a_quarter_turn() {
    let mut h = harness();
    block(&mut h);
    ribbon(&mut h, "cam.setup.create");
    assert_eq!(open(&h), "setup");
    assert_eq!(setup_form(&mut h).turn, Turn::default());
    assert!(h.widget(tr("manufacture.orientation_model")).is_some());
    press(&mut h, tr("manufacture.orientation_flip"));
    assert_eq!(setup_form(&mut h).turn, Turn { z: [0.0, 0.0, -1.0], x: [1.0, 0.0, 0.0] });
    let words = solidcraft_ui_text::format("manufacture.orientation_turned", &[("z", "−Z"), ("x", "+X")]);
    assert!(h.widget(&words).is_some(), "{words}");
    press(&mut h, tr("manufacture.orientation_rotate"));
    let turned = Turn { z: [0.0, 0.0, -1.0], x: [0.0, -1.0, 0.0] };
    assert_eq!(setup_form(&mut h).turn, turned);
    // Four quarter turns are the one it was.
    for _ in 0..4 {
        press(&mut h, tr("manufacture.orientation_rotate"));
    }
    assert_eq!(setup_form(&mut h).turn, turned);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    assert_eq!(data(&mut h)["setups"][0]["wcs"]["orientation"], json!({"kind": "explicit", "z": [0.0, 0.0, -1.0], "x": [0.0, -1.0, 0.0]}));
    // Its operations work in it: a facing's top is the stock's top, Z 0, and it travels 25 above it.
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.op.face", json!({"setup": "setup-1", "tool": 1})).unwrap();
    let cut = h.app.run("cam.op.toolpath", json!({"id": "op-1"})).unwrap();
    assert_eq!(cut["max"][2].as_f64(), Some(25.0), "{}", cut["max"]);
    // Changed: the form opens on it, and Reset puts the model's axes back.
    let form = SetupForm::edit(&h.app, "setup-1").unwrap();
    assert_eq!(form.turn, turned);
    h.app.manufacture_workspace.dialog = Some(Dialog::Setup(form));
    h.frames(3);
    press(&mut h, tr("manufacture.orientation_reset"));
    press(&mut h, "OK");
    assert_eq!(data(&mut h)["setups"][0]["wcs"]["orientation"], json!({"kind": "model"}));
}

/// Select Z face stands the part on the face clicked (decision 0064). Worked out by hand for the block
/// 60 x 40 x 20 with 1 mm of stock on its sides and top: its front face (the model's Y 0) gives Z the
/// model's -Y with X kept, so Y is the model's +Z; the stock's top centre is 1 mm out from that face, at
/// the middle of its width and height: the model's (30, -1, 10).
#[test]
fn new_setup_stands_the_part_on_the_face_clicked() {
    let mut h = harness();
    block(&mut h);
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.frames(2);
    ribbon(&mut h, "cam.setup.create");
    (setup_form(&mut h).side, setup_form(&mut h).top) = (1.0, 1.0);
    h.frames(2);
    press(&mut h, tr("manufacture.orientation_select"));
    assert!(setup_form(&mut h).selecting_z && h.widget(tr("manufacture.orientation_selecting")).is_some());
    click_model(&mut h, [30.0, 0.0, 10.0]);
    let form = setup_form(&mut h);
    assert_eq!((form.turn, form.selecting_z), (Turn { z: [0.0, -1.0, 0.0], x: [1.0, 0.0, 0.0] }, false), "{:?}", form.not_taken);
    let words = solidcraft_ui_text::format("manufacture.orientation_turned", &[("z", "−Y"), ("x", "+X")]);
    assert!(h.widget(&words).is_some(), "{words}");
    h.frames(3);
    let origin = setup_form(&mut h).placed.get().map(|(_, p)| [p.origin.x, p.origin.y, p.origin.z].map(|v| (v * 1e6).round() / 1e6));
    assert_eq!(origin, Some([30.0, -1.0, 10.0]));
    // Escape while it waits keeps the orientation as it was.
    press(&mut h, tr("manufacture.orientation_select"));
    h.step(&json!({"key": "Escape"})).unwrap();
    h.frames(2);
    assert_eq!((setup_form(&mut h).turn.z, setup_form(&mut h).selecting_z), ([0.0, -1.0, 0.0], false));
    press(&mut h, "Create");
    assert_eq!(data(&mut h)["setups"][0]["wcs"]["orientation"], json!({"kind": "explicit", "z": [0.0, -1.0, 0.0], "x": [1.0, 0.0, 0.0]}));
}

/// Heights you can see (decision 0063): beside each height what it comes to. Worked out by hand for the
/// block 60 x 40 x 20 in the vise setup (1 mm of stock on top, the origin on the stock's top): the
/// clearance is Z 25 and the retract Z 5, and an outside contour cuts down to the part's bottom, Z -21. A
/// clearance 10 above the setup's comes to Z 35.
#[test]
fn the_heights_tab_says_what_each_height_comes_to() {
    let mut h = harness();
    faced(&mut h);
    ribbon(&mut h, "cam.op.contour");
    form_tab(&mut h, "heights");
    h.frames(3);
    let decimals = h.app.preferences.length_decimals;
    let length = move |z: f64| solidcraft_engine::doc::display_units::format_length(z, "mm", decimals);
    let shows = |h: &Harness, key: &str, z: f64| h.widget(&solidcraft_ui_text::format(key, &[("z", &length(z))])).is_some();
    let seen = contour_form(&mut h).worked.get().map(|(_, preview)| super::heights::Seen::of(preview)).unwrap();
    assert_eq!((seen.clearance, seen.retract, seen.lowest_cut, seen.stock.0, seen.part), (25.0, 5.0, Some(-21.0), 0.0, (-1.0, -21.0)));
    assert!(shows(&h, "manufacture.height_comes_to", 25.0) && shows(&h, "manufacture.height_comes_to", 5.0), "the clearance and the retract");
    assert!(shows(&h, "manufacture.height_lowest_cut", -21.0), "the lowest cut");
    // Over them the side view of them is drawn.
    assert!(solidcraft_ui_registry::handle_at("dialog:heights_side_view").is_some());
    contour_form(&mut h).heights.set("clearance", "setup", 10.0);
    h.frames(4);
    assert!(shows(&h, "manufacture.height_comes_to", 35.0), "a clearance 10 above the setup's");
    assert_eq!(contour_form(&mut h).worked.get().map(|(_, preview)| preview.travel), Some([35.0, 5.0]));
}

#[test]
fn new_setup_puts_the_setup_on_a_machine_and_its_tools_run_to_its_top_speed() {
    let mut h = harness();
    block(&mut h);
    // A 3 mm end mill wants 21 221 rev/min from its 200 m/min (T1).
    add_tool(&mut h, "flat_end_mill", 3.0);
    ribbon(&mut h, "cam.setup.create");
    // The generic mill to start with, and the Haas VF-4SS offered, each with its top speed.
    assert_eq!(setup_form(&mut h).machine, 0);
    assert!(h.widget(tr("manufacture.setup_machine")).is_some() && h.widget("Generic mill, up to 10000 rpm").is_some());
    assert_eq!(setup_form(&mut h).params().get("machine"), None);
    setup_form(&mut h).machine = 1;
    h.frames(3);
    assert_eq!(setup_form(&mut h).params()["machine"], json!("haas_vf4ss"));
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    assert_eq!(data(&mut h)["setups"][0]["machine"], json!("haas_vf4ss"));
    // Its tools run to 12 000 there.
    h.app.run("cam.op.face", json!({"setup": "setup-1", "tool": 1})).unwrap();
    let rpm = |h: &mut Harness| h.app.run("cam.op.toolpath", json!({"id": "op-1"})).unwrap()["numbers"]["rpm"].as_f64();
    assert_eq!(rpm(&mut h), Some(12_000.0));
    // The next setup starts on the same machine.
    ribbon(&mut h, "cam.setup.create");
    assert_eq!(setup_form(&mut h).machine, 1);
    press(&mut h, "Cancel");
    // Changed back to the generic mill: 10 000.
    let mut form = SetupForm::edit(&h.app, "setup-1").unwrap();
    assert_eq!(form.machine, 1);
    form.machine = 0;
    assert_eq!(form.params()["machine"], json!("generic_mill"));
    assert!(form.accept(&mut h.app).is_none(), "{:?}", h.app.status);
    assert_eq!(rpm(&mut h), Some(10_000.0));
}

#[test]
fn pocket_offers_a_pocket_open_at_a_side_and_cuts_it_in_passes() {
    let mut h = harness();
    // The plate with a step 10 wide and 6 deep along its front, which no wall goes round, and
    // T1, a 10 mm end mill.
    h.app.run("solid.box", json!({"length": 100, "width": 80, "height": 20, "corner": [0, 0, 0], "body_name": "Plate"})).unwrap();
    h.app.run("solid.box", json!({"length": 100, "width": 10, "height": 6, "corner": [0, 0, 14], "operation": "cut", "targets": ["Plate"]})).unwrap();
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.pocket");
    assert_eq!(open(&h), "pocket");
    let form = pocket_form(&mut h);
    let found: Vec<(f64, [f64; 2], bool)> = form.pockets().iter().map(|p| (p.floor, p.size, p.open)).collect();
    assert_eq!(found, vec![(-7.0, [100.0, 10.0], true)]);
    // It is offered by its size and said to be open; nothing stands across from its wall, so
    // no tool is too wide for it.
    form_tab(&mut h, "geometry");
    assert!(h.widget("100.00 × 10.00 × 6.00 mm, open").is_some());
    assert!(!pocket_form(&mut h).tool_too_wide() && scene::counts(&h.app).2 > 0);
    // Two levels of 3.5 mm, and three passes at each where a closed pocket's rings are counted.
    assert!(h.widget("2 × 3.50 mm").is_some() && h.widget("3").is_some());
    assert!(h.widget(tr("manufacture.pocket_passes")).is_some() && h.widget(tr("manufacture.pocket_rings")).is_none());
    assert!(h.widget(tr("manufacture.pocket_open_note")).is_some() && h.widget(tr("manufacture.pocket_note")).is_none());
    let numbers = pocket_form(&mut h).worked.get().map(|(_, preview)| preview.numbers.clone()).unwrap();
    assert_eq!((numbers["open"].clone(), numbers["rings"].clone()), (json!([true]), json!([3])));
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0].clone();
    assert_eq!((kept["name"].as_str(), kept["operation"]["kind"].as_str()), (Some("Pocket 1"), Some("pocket")));
    // Simulated, it cuts into nothing and no rapid meets the stock.
    let sim = h.app.run("cam.simulate", json!({"setup": "setup-1"})).unwrap();
    assert_eq!((sim["gouge_count"].as_u64(), sim["rapid_hit_count"].as_u64()), (Some(0), Some(0)), "{sim:#}");
}

#[test]
fn an_operations_form_makes_the_tool_it_needs_and_comes_back_with_it() {
    let mut h = harness();
    block(&mut h);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    // Face with no tool yet: the form says so and offers to make one.
    ribbon(&mut h, "cam.op.face");
    assert!(h.widget(tr("manufacture.no_tool_for_face")).is_some() && h.widget(tr("manufacture.new_tool")).is_some());
    press(&mut h, tr("manufacture.new_tool"));
    // Add Tool, set to a face mill 50 mm across, in the form's place.
    let tool = match h.app.manufacture_workspace.dialog.as_ref() {
        Some(Dialog::Tool(form)) => form,
        _ => panic!("Add Tool is not open: {}", open(&h)),
    };
    assert_eq!((KINDS[tool.kind].0, tool.diameter, tool.number), ("face_mill", 50.0, 1));
    press(&mut h, "Create");
    // Back in Face, with the face mill picked: its toolpath is worked out from it.
    assert_eq!(open(&h), "face", "{:?}", h.app.status);
    let form = face_form(&mut h);
    assert_eq!((form.tool, form.missing()), (0, None));
    assert!(form.worked.get().is_some(), "{:?}", form.worked.trouble());
    assert!((form.stepover - 35.0).abs() < 1e-9, "70% of the 50 mm face mill: {}", form.stepover);
    press(&mut h, "Create");
    assert_eq!(data(&mut h)["setups"][0]["operations"][0]["tool"], json!(1));

    // Pocket, with a pocket to cut and a tool there already, the face mill: the button is by the Tool row too. Add Tool
    // is set to a flat end mill; cancelled, Pocket comes back as it was.
    h.app.run("solid.box", json!({"length": 20, "width": 20, "height": 5, "corner": [20, 10, 15], "operation": "cut"})).unwrap();
    ribbon(&mut h, "cam.op.pocket");
    let before = pocket_form(&mut h).params();
    press(&mut h, tr("manufacture.new_tool"));
    let kind = match h.app.manufacture_workspace.dialog.as_ref() {
        Some(Dialog::Tool(form)) => KINDS[form.kind].0,
        _ => panic!("Add Tool is not open: {}", open(&h)),
    };
    assert_eq!(kind, "flat_end_mill");
    press(&mut h, "Cancel");
    assert_eq!(open(&h), "pocket");
    assert_eq!(pocket_form(&mut h).params(), before);
    assert_eq!(data(&mut h)["tools"].as_array().map(Vec::len), Some(1), "nothing was made");
    press(&mut h, "Cancel");

    // Drill with only a face mill: it may drill, with a warning, and the new tool offered is a
    // drill. Made there it is picked by hand, so the form keeps it whatever the holes' size. The
    // block has no holes, so at points.
    ribbon(&mut h, "cam.op.drill");
    drill_form(&mut h).geometry = POINTS_PICKED;
    h.frames(3);
    let form = drill_form(&mut h);
    let warning = form.tools[form.tool].drilling_warning.clone().unwrap_or_default();
    assert!(form.tools.len() == 1 && warning.contains("tool 1 is a face mill, not a drill"), "{warning}");
    assert!(h.widget(&shown(&warning)).is_some() && h.widget(tr("manufacture.no_tool_for_drill")).is_none());
    press(&mut h, tr("manufacture.new_tool"));
    let kind = match h.app.manufacture_workspace.dialog.as_ref() {
        Some(Dialog::Tool(form)) => KINDS[form.kind].0,
        _ => panic!("Add Tool is not open: {}", open(&h)),
    };
    assert_eq!(kind, "drill");
    press(&mut h, "Create");
    assert_eq!(open(&h), "drill", "{:?}", h.app.status);
    let form = drill_form(&mut h);
    assert!(form.picked_tool && form.missing().is_none());
    assert_eq!(form.params()["tool"], json!(2));
}

#[test]
fn an_operations_heights_are_set_in_its_form_kept_and_picked_on_the_model() {
    let mut h = harness();
    // The plate with its pocket 60 x 40 x 6 (floor at Z -7) and the 10 mm end mill.
    pocketed_plate(&mut h);
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    // Face: its own heights give no `heights`; the tab is there to open.
    ribbon(&mut h, "cam.op.face");
    assert_eq!(face_form(&mut h).params().get("heights"), None);
    assert!(h.widget(tr("manufacture.tab_heights")).is_some());
    // From 2 above the stock's top down to half a millimetre under the model's top: one level,
    // at Z -1.5, previewed.
    let form = face_form(&mut h);
    form.heights.set("top", "stock_top", 2.0);
    form.heights.set("bottom", "model_top", -0.5);
    h.frames(3);
    let form = face_form(&mut h);
    assert_eq!(form.params()["heights"], json!({"top": {"from": "stock_top", "offset": 2.0}, "bottom": {"from": "model_top", "offset": -0.5}}));
    assert_eq!(form.worked.get().map(|(_, p)| p.numbers["levels"].clone()), Some(json!([-1.5])), "{:?}", form.worked.trouble());
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0]["heights"].clone();
    assert_eq!(kept["bottom"], json!({"from": "model_top", "offset": -0.5}));
    // The form that changes it opens on them; set back to its own, the operation keeps none.
    row_menu(&mut h, "Face 1 (T1)", "manufacture.edit");
    let form = face_form(&mut h);
    assert_eq!(form.params()["heights"], kept);
    form.heights.set("top", "feature", 0.0);
    form.heights.set("bottom", "feature", 0.0);
    h.frames(3);
    press(&mut h, "OK");
    assert_eq!(data(&mut h)["setups"][0]["operations"][0].get("heights"), None);

    // Pocket on the big pocket, half a millimetre left on its floor: the last level at Z -6.5.
    ribbon(&mut h, "cam.op.pocket");
    pocket_form(&mut h).pocket = 1;
    pocket_form(&mut h).heights.set("bottom", "feature", 0.5);
    h.frames(3);
    let levels = |h: &mut Harness| pocket_form(h).worked.get().map(|(_, p)| p.numbers["levels"].clone());
    assert_eq!(levels(&mut h), Some(json!([[-3.25, -6.5]])));
    // Its bottom from a point picked on the model: the button waits for a click, which is the
    // height's and not a pocket picked; the click on the plate's top (Z 20, so Z -1 in the
    // WCS), less 3, is one Z for the pocket: Z -4.
    form_tab(&mut h, "heights");
    pocket_form(&mut h).heights.pick("bottom");
    h.frames(2);
    pocket_form(&mut h).heights.set("bottom", "point", -3.0);
    from_the_corner(&mut h);
    click_model(&mut h, [95.0, 75.0, 20.0]);
    h.frames(3);
    let form = pocket_form(&mut h);
    assert!(!form.heights.picking());
    assert_eq!(form.pocket, 1, "the click picked no pocket");
    let bottom = form.params()["heights"]["bottom"].clone();
    assert_eq!((bottom["from"].clone(), bottom["offset"].clone()), (json!("point"), json!(-3.0)), "{bottom}");
    assert!((bottom["at"][2].as_f64().unwrap() - 20.0).abs() < 1e-6, "{bottom}");
    assert_eq!(levels(&mut h), Some(json!([[-4.0]])));
}

#[test]
fn contour_goes_round_chains_of_edges_clicked_on_the_model() {
    use std::f64::consts::PI;
    let mut h = harness();
    // The plate (100 x 80 x 20) with a boss 40 x 40 x 10 on its top, and a 10 mm end mill.
    h.app.run("solid.box", json!({"length": 100, "width": 80, "height": 20, "corner": [0, 0, 0], "body_name": "Plate"})).unwrap();
    h.app
        .run("solid.box", json!({"length": 40, "width": 40, "height": 10, "corner": [30, 20, 20], "operation": "join", "targets": ["Plate"]}))
        .unwrap();
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.op.contour");
    // Edges picked on the model: none yet, and the form says how to pick them.
    form_tab(&mut h, "geometry");
    contour_form(&mut h).geometry = 1;
    h.frames(3);
    assert!(h.widget(tr("manufacture.contour_chains_none")).is_some() && h.widget(tr("manufacture.contour_chains_hint")).is_some());
    assert!(crate::manufacture_workspace::picking::active(&h.app) || h.app.dialog.is_none());
    // A click on the boss's front base edge picks its whole outline, closed; the contour goes
    // round it, 5 from its walls, down to the plate's top (Z -11 in the WCS).
    click_model(&mut h, [50.0, 20.0, 20.0]);
    let form = contour_form(&mut h);
    assert_eq!(form.chains.len(), 1, "{:?}", h.app.status);
    assert!(form.chains[0].1.closed && (form.chains[0].1.length - 160.0).abs() < 1e-6, "{:?}", form.chains[0]);
    // With another tab open a click on an edge changes nothing, nor what the app has selected.
    form_tab(&mut h, "passes");
    for at in [[70.0, 40.0, 20.0], [50.0, 0.0, 20.0]] {
        click_model(&mut h, at);
        assert_eq!((contour_form(&mut h).chains.len(), h.app.session.selection.clone()), (1, vec![]), "{at:?}");
    }
    form_tab(&mut h, "geometry");
    assert_eq!(contour_form(&mut h).params()["contour"]["edges"].as_array().map(Vec::len), Some(1));
    let numbers = contour_form(&mut h).worked.get().map(|(_, p)| p.numbers.clone()).unwrap();
    assert!((numbers["round"].as_f64().unwrap() - (160.0 + 10.0 * PI)).abs() < 1e-6, "{numbers}");
    assert_eq!(numbers["levels"].as_array().and_then(|l| l.last()).cloned(), Some(json!(-11.0)));
    assert!(h.widget(&solidcraft_ui_text::format("manufacture.contour_chain_closed", &[("length", "160.00 mm")])).is_some());
    // A click on another edge of the same outline takes it out again; a click on the plate's
    // top, on no edge, picks nothing.
    click_model(&mut h, [70.0, 40.0, 20.0]);
    assert!(contour_form(&mut h).chains.is_empty());
    click_model(&mut h, [50.0, 40.0, 20.0]);
    click_model(&mut h, [50.0, 20.0, 20.0]);
    assert_eq!(contour_form(&mut h).chains.len(), 1);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0]["operation"]["contour"].clone();
    assert_eq!((kept["side"].clone(), kept["edges"].as_array().map(Vec::len)), (json!("outside"), Some(1)), "{kept}");
    // Changed from its row it keeps its edges.
    row_menu(&mut h, "Contour 1 (T1)", "manufacture.edit");
    assert_eq!((open(&h), contour_form(&mut h).geometry), ("contour", 1));
    press(&mut h, "OK");
    assert_eq!(data(&mut h)["setups"][0]["operations"][0]["operation"]["contour"]["edges"], kept["edges"]);
}

#[test]
fn contour_and_pocket_go_along_an_open_chain_clicked_on_the_model() {
    let mut h = harness();
    // The plate (100 x 80 x 20) with a step along its front: Y 0 to 30 lowered 10, its ledge at
    // Z 10 (Z -11 in the WCS); and a 10 mm end mill.
    h.app.run("solid.box", json!({"length": 100, "width": 80, "height": 20, "corner": [0, 0, 0], "body_name": "Plate"})).unwrap();
    h.app
        .run("solid.box", json!({"length": 100, "width": 30, "height": 10, "corner": [0, 0, 10], "operation": "cut", "targets": ["Plate"]}))
        .unwrap();
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.op.contour");
    form_tab(&mut h, "geometry");
    contour_form(&mut h).geometry = 1;
    h.frames(3);
    assert!(h.widget(tr("manufacture.contour_open_chains_note")).is_none());
    // A click on the foot of the step's wall picks it alone, open, and the form says how an open
    // chain is cut: along it, down to the ledge.
    click_model(&mut h, [50.0, 30.0, 10.0]);
    let form = contour_form(&mut h);
    assert_eq!(form.chains.len(), 1, "{:?}", h.app.status);
    assert!(!form.chains[0].1.closed && (form.chains[0].1.length - 100.0).abs() < 1e-6, "{:?}", form.chains[0]);
    assert!(h.widget(&solidcraft_ui_text::format("manufacture.contour_chain_open", &[("length", "100.00 mm")])).is_some());
    assert!(h.widget(tr("manufacture.contour_open_chains_note")).is_some());
    let numbers = contour_form(&mut h).worked.get().map(|(_, p)| p.numbers.clone()).unwrap();
    assert_eq!(numbers["levels"].as_array().and_then(|l| l.last()).cloned(), Some(json!(-11.0)), "{numbers}");
    // It has no side to choose, no arcs in and out and no tabs: none is shown, and what was left
    // in them from before goes nowhere; nor is it said to go round the part.
    let not_shown = ["manufacture.contour_lead", "manufacture.contour_tabs", "manufacture.contour_note"];
    assert!(not_shown.iter().all(|key| !on_any_tab(&mut h, tr(*key))));
    let form = contour_form(&mut h);
    (form.side, form.tabs, form.lead, form.typed_lead) = (1, 3, 2.0, true);
    h.frames(3);
    let contour = contour_form(&mut h).params()["contour"].clone();
    assert!(contour["side"] == "outside" && contour["tabs"].is_null() && contour["lead"].is_null(), "{contour}");
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    // Changed from its row, its chains are not picked again, and the form still knows them open.
    row_menu(&mut h, "Contour 1 (T1)", "manufacture.edit");
    h.frames(3);
    assert!(contour_form(&mut h).along() && not_shown.iter().all(|key| !on_any_tab(&mut h, tr(*key))));
    assert!(h.widget(tr("manufacture.contour_open_chains_note")).is_some());
    press(&mut h, "Cancel");
    // Pocket: the same click picks the ledge beside the wall, cut as a pocket open at a side.
    ribbon(&mut h, "cam.op.pocket");
    form_tab(&mut h, "geometry");
    pocket_form(&mut h).geometry = 1;
    h.frames(3);
    click_model(&mut h, [50.0, 30.0, 10.0]);
    assert_eq!(pocket_form(&mut h).chains.len(), 1, "{:?}", h.app.status);
    assert!(h.widget(tr("manufacture.pocket_open_chains_note")).is_some());
    assert!(h.widget(tr("manufacture.pocket_open_note")).is_some() && h.widget(tr("manufacture.pocket_note")).is_none());
    let numbers = pocket_form(&mut h).worked.get().map(|(_, p)| p.numbers.clone()).unwrap();
    assert_eq!(numbers["open"], json!([true]), "{numbers}");
}

#[test]
fn pocket_cuts_inside_chains_of_edges_clicked_on_the_model() {
    let mut h = harness();
    // The plate (100 x 80 x 20) with a pocket 60 x 40, 6 deep (X 20 to 80, Y 20 to 60, its floor
    // at Z 14), an island 10 x 10 standing in it to the plate's top, and a 10 mm end mill.
    h.app.run("solid.box", json!({"length": 100, "width": 80, "height": 20, "corner": [0, 0, 0], "body_name": "Plate"})).unwrap();
    h.app
        .run("solid.box", json!({"length": 60, "width": 40, "height": 6, "corner": [20, 20, 14], "operation": "cut", "targets": ["Plate"]}))
        .unwrap();
    h.app
        .run("solid.box", json!({"length": 10, "width": 10, "height": 6, "corner": [30, 30, 14], "operation": "join", "targets": ["Plate"]}))
        .unwrap();
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.op.pocket");
    form_tab(&mut h, "geometry");
    let found = pocket_form(&mut h).worked.get().map(|(_, p)| p.numbers.clone()).unwrap();
    // Edges picked on the model: none yet, and the form says how to pick them.
    pocket_form(&mut h).geometry = 1;
    h.frames(3);
    assert!(h.widget(tr("manufacture.contour_chains_none")).is_some() && h.widget(tr("manufacture.pocket_chains_hint")).is_some());
    // A click on the foot of the pocket's back wall picks the floor's whole outline, closed: the
    // pocket inside it is cut as the one found is, round the island, to its floor (Z -7 in the WCS).
    click_model(&mut h, [50.0, 60.0, 14.0]);
    let form = pocket_form(&mut h);
    assert_eq!(form.chains.len(), 1, "{:?}", h.app.status);
    assert!(form.chains[0].1.closed && (form.chains[0].1.length - 200.0).abs() < 1e-6, "{:?}", form.chains[0]);
    assert_eq!(form.params()["pocket"]["edges"].as_array().map(Vec::len), Some(1));
    let numbers = pocket_form(&mut h).worked.get().map(|(_, p)| p.numbers.clone()).unwrap();
    assert_eq!((numbers["levels"].clone(), numbers["rings"].clone()), (found["levels"].clone(), found["rings"].clone()), "{numbers}");
    assert_eq!(numbers["levels"], json!([[-3.5, -7.0]]));
    // Its top edge as well: two chains, one pocket, the same cut; clicked again, taken out.
    click_model(&mut h, [50.0, 60.0, 20.0]);
    assert!(
        h.widget(&solidcraft_ui_text::format("manufacture.contour_chains_value", &[("count", "2"), ("closed", "2"), ("length", "400.00 mm")]))
            .is_some()
    );
    assert_eq!(pocket_form(&mut h).worked.get().map(|(_, p)| p.numbers["rings"].clone()), Some(found["rings"].clone()));
    click_model(&mut h, [50.0, 60.0, 20.0]);
    assert_eq!(pocket_form(&mut h).chains.len(), 1);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0]["operation"]["pocket"].clone();
    assert_eq!((kept["edges"].as_array().map(Vec::len), kept.get("pockets").and_then(Value::as_array).map_or(0, Vec::len)), (Some(1), 0), "{kept}");
    // Changed from its row it keeps its edges.
    row_menu(&mut h, "Pocket 1 (T1)", "manufacture.edit");
    assert_eq!((open(&h), pocket_form(&mut h).geometry), ("pocket", 1));
    press(&mut h, "OK");
    assert_eq!(data(&mut h)["setups"][0]["operations"][0]["operation"]["pocket"]["edges"], kept["edges"]);
}

#[test]
fn chamfer_breaks_chains_of_edges_clicked_on_the_model_each_at_its_own_height() {
    let mut h = harness();
    // The plate (100 x 80 x 20) with a boss 20 x 20 standing 5 on its top (X 10 to 30, Y 10 to
    // 30) and a pocket 30 x 20, 6 deep (X 50 to 80, Y 30 to 50), and a 10 mm chamfer mill.
    h.app.run("solid.box", json!({"length": 100, "width": 80, "height": 20, "corner": [0, 0, 0], "body_name": "Plate"})).unwrap();
    h.app
        .run("solid.box", json!({"length": 20, "width": 20, "height": 5, "corner": [10, 10, 20], "operation": "join", "targets": ["Plate"]}))
        .unwrap();
    h.app
        .run("solid.box", json!({"length": 30, "width": 20, "height": 6, "corner": [50, 30, 14], "operation": "cut", "targets": ["Plate"]}))
        .unwrap();
    add_tool(&mut h, "chamfer_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    from_the_corner(&mut h);
    ribbon(&mut h, "cam.op.chamfer");
    // Edges picked on the model: none yet, and the form says how to pick them, not why nothing
    // can be cut.
    chamfer_form(&mut h).geometry = 1;
    h.frames(3);
    press(&mut h, tr("manufacture.contour_chains_missing"));
    assert!(h.widget(tr("manufacture.contour_chains_none")).is_some() && h.widget(tr("manufacture.chamfer_chains_hint")).is_some());
    assert!(h.widget(tr("manufacture.chamfer_note")).is_none());
    // The boss's top front edge and the pocket's front rim: each broken at its own height (Z -1
    // and Z -6 in the WCS).
    click_model(&mut h, [20.0, 10.0, 25.0]);
    click_model(&mut h, [65.0, 30.0, 20.0]);
    let form = chamfer_form(&mut h);
    assert_eq!(form.chains.len(), 2, "{:?}", h.app.status);
    let numbers = form.worked.get().map(|(_, p)| p.numbers.clone()).unwrap();
    assert_eq!(numbers["heights"], json!([-1.0, -6.0]), "{numbers}");
    assert!(
        h.widget(&solidcraft_ui_text::format("manufacture.contour_chains_value", &[("count", "2"), ("closed", "2"), ("length", "180.00 mm")]))
            .is_some()
    );
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["setups"][0]["operations"][0]["operation"]["chamfer"].clone();
    assert_eq!((kept["edges"].clone(), kept["chains"].as_array().map(Vec::len)), (json!("chains"), Some(2)), "{kept}");
    // Changed from its row it keeps its chains.
    row_menu(&mut h, "Chamfer 1 (T1)", "manufacture.edit");
    assert_eq!((open(&h), chamfer_form(&mut h).geometry), ("chamfer", 1));
    press(&mut h, "OK");
    assert_eq!(data(&mut h)["setups"][0]["operations"][0]["operation"]["chamfer"]["chains"], kept["chains"]);
}

/// The Haas-style post as a shop keeps its own: another id and name, who made it, a version,
/// and a note for the operator said at the program's start.
fn shop_post(version: &str) -> String {
    // The built-in Haas post's own file, what a shop starts its own from.
    let mut post: Value = serde_json::from_str(include_str!("../../../cam/posts/haas_mill.json")).unwrap();
    post["id"] = json!("shop_haas");
    post["name"] = json!("Our VF-4SS");
    post["vendor"] = json!("A shop");
    post["version"] = json!(version);
    post["properties"].as_array_mut().unwrap().push(json!({"id": "note", "label": "Note for the operator", "kind": "text", "default": ""}));
    post["sequences"]["program_start"].as_array_mut().unwrap().push(json!({"line": "({note})", "when": "note"}));
    serde_json::to_string_pretty(&post).unwrap()
}

#[test]
fn post_process_offers_the_post_folders_posts_with_their_properties() {
    let mut h = harness();
    faced(&mut h);
    let dir = std::env::temp_dir().join(format!("solidcraft-ui-posts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let folder = dir.join("posts").to_string_lossy().to_string();
    h.app.manufacture_workspace.post_folder = Some(folder.clone());
    let file = dir.join("vf4ss-post.json").to_string_lossy().to_string();
    std::fs::write(&file, shop_post("2")).unwrap();
    ribbon(&mut h, "cam.post");
    // The Haas post built in: who made it, its own property ticked by default, and the folder.
    let made = solidcraft_ui_text::format("manufacture.post_vendor_version", &[("vendor", "SolidCraft"), ("version", "1")]);
    assert!(h.widget(&made).is_some());
    assert!(h.widget(&folder).is_some());
    let table = "Table forward at the end (G28 Y0.)";
    // The program as the form would save it, worked out again as the form changes.
    let program = |h: &mut Harness| post_form(h).worked.get().map(|(_, program)| program.text.clone()).unwrap_or_default();
    assert!(h.widget(table).is_some() && program(&mut h).contains("\nG28 Y0.\n"));
    assert!(post_form(&mut h).params().get("properties").is_none(), "nothing differs from the post's defaults");
    // Unticked, the program leaves the table where it is.
    press(&mut h, table);
    assert_eq!(post_form(&mut h).params()["properties"], json!({"table_home": false}));
    h.frames(2);
    assert!(!program(&mut h).contains("G28 Y0."));
    // Add post file: the file the prompt gives is copied into the folder and picked, and its own
    // properties are offered from their defaults.
    let slot = crate::picker_test_support::Slot::default();
    crate::picker_test_support::open(&mut h.app, &slot);
    press(&mut h, tr("manufacture.post_add"));
    *slot.borrow_mut() = Some(Some(file.clone()));
    h.frames(5);
    assert_eq!(open(&h), "post");
    let kept = std::path::Path::new(&folder).join("shop_haas.json").to_string_lossy().to_string();
    assert_eq!(post_form(&mut h).entry().map(|entry| entry.post.clone()), Some(kept.clone()));
    assert!(h.widget(&solidcraft_ui_text::format("manufacture.post_added", &[("name", "Our VF-4SS")])).is_some());
    assert!(h.widget("A shop, version 2").is_some() && h.widget("Note for the operator").is_some());
    h.frames(2);
    assert!(post_form(&mut h).params().get("properties").is_none() && program(&mut h).contains("\nG28 Y0.\n"), "its own defaults");
    // A note typed: said at the program's start, in capitals as the post writes comments.
    h.step(&json!({"click": {"handle": "dialog:Note for the operator"}})).unwrap();
    h.step(&json!({"text": "Soft jaws, op 1"})).unwrap();
    h.frames(3);
    assert_eq!(post_form(&mut h).params()["properties"], json!({"note": "Soft jaws, op 1"}));
    assert!(h.widget("(SOFT JAWS OP 1)").is_some());
    // A newer version added again replaces it, and says which version it replaced.
    std::fs::write(&file, shop_post("3")).unwrap();
    press(&mut h, tr("manufacture.post_add"));
    *slot.borrow_mut() = Some(Some(file.clone()));
    h.frames(5);
    assert!(h.widget(&solidcraft_ui_text::format("manufacture.post_replaced", &[("name", "Our VF-4SS"), ("old", "2")])).is_some());
    assert!(h.widget("A shop, version 3").is_some());
    // A file that is no post is not added, and the form says why.
    let broken = dir.join("broken.json").to_string_lossy().to_string();
    std::fs::write(&broken, "{}").unwrap();
    press(&mut h, tr("manufacture.post_add"));
    *slot.borrow_mut() = Some(Some(broken.clone()));
    h.frames(5);
    let why = post_form(&mut h).error.clone().unwrap_or_default();
    assert!(why.contains("missing field"), "{why:?}");
    // One put in the folder by hand is listed with why when the form opens again.
    std::fs::copy(&broken, std::path::Path::new(&folder).join("broken.json")).unwrap();
    press(&mut h, "Cancel");
    ribbon(&mut h, "cam.post");
    let unread = solidcraft_engine::cmd::manufacture_post_library(Some(&folder)).unread;
    let said = solidcraft_ui_text::format("manufacture.post_unread", &[("file", "broken.json"), ("why", &unread[0].why)]);
    assert!(h.widget(&said).is_some(), "{said}");
    press(&mut h, "Cancel");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn post_process_without_a_post_folder_offers_the_posts_built_in() {
    let mut h = harness();
    faced(&mut h);
    ribbon(&mut h, "cam.post");
    let form = post_form(&mut h);
    // The lathe's posts among them, by name (decision 0078 of the CAM work).
    assert_eq!((form.post_index("fanuc_mill"), form.post_index("haas_mill"), form.post_index("rs274")), (Some(1), Some(3), Some(4)));
    assert_eq!((form.post_index("fanuc_lathe"), form.post_index("haas_lathe")), (Some(0), Some(2)));
    assert!(h.widget(tr("manufacture.post_no_folder")).is_some());
    // Nowhere to add a post to: the button does nothing.
    press(&mut h, tr("manufacture.post_add"));
    assert!(!h.app.file_picker_busy() && open(&h) == "post");
    press(&mut h, "Cancel");
}

/// The tool that the form gives its command.
fn tool_sent(dialog: &Dialog) -> Option<u64> {
    let params = match dialog {
        Dialog::Face(form) => form.params(),
        Dialog::Contour(form) => form.params(),
        Dialog::Pocket(form) => form.params(),
        Dialog::Chamfer(form) => form.params(),
        Dialog::Drill(form) => form.params(),
        Dialog::Bore(form) => form.params(),
        Dialog::Slot(form) => form.params(),
        Dialog::Engrave(form) => form.params(),
        Dialog::Thread(form) => form.params(),
        _ => Value::Null,
    };
    params["tool"].as_u64()
}

/// Picks the tool at `place` in the form's list.
fn pick_tool(dialog: &mut Dialog, place: usize) {
    match dialog {
        Dialog::Face(form) => form.tool = place,
        Dialog::Contour(form) => form.tool = place,
        Dialog::Pocket(form) => form.tool = place,
        Dialog::Chamfer(form) => form.tool = place,
        Dialog::Drill(form) => form.tool = place,
        Dialog::Bore(form) => form.tool = place,
        Dialog::Slot(form) => form.tool = place,
        Dialog::Engrave(form) => form.tool = place,
        Dialog::Thread(form) => form.tool = place,
        _ => panic!("no form with a tool"),
    }
}

/// Adds a chamfer mill, which every operation takes, with `number`, and gives what it is called by.
fn add_numbered(h: &mut Harness, number: u32, name: &str, diameter: f64) -> u64 {
    let mut form = ToolForm::new(&h.app);
    form.kind = KINDS.iter().position(|kind| kind.0 == "chamfer_mill").unwrap();
    (form.number, form.name, form.diameter) = (number, name.into(), diameter);
    (form.flutes, form.tip_angle) = (form.usual_flutes(), form.usual_tip_angle());
    let tool = form.params("mm")["tool"].clone();
    h.app.run("cam.tool.create", json!({"tool": tool})).unwrap()["reference"].as_u64().unwrap()
}

#[test]
fn every_form_takes_and_keeps_the_very_tool_where_two_share_a_number() {
    // Tool 1, the first in every list, and two more that are both tool 5, in either order.
    for names in [["Spotting", "Breaking"], ["Breaking", "Spotting"]] {
        let mut h = harness();
        block(&mut h);
        h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
        add_numbered(&mut h, 1, "Neither", 8.0);
        for name in names {
            add_numbered(&mut h, 5, name, 6.0);
        }
        let fives: Vec<(String, u64)> = data(&mut h)["tools"].as_array().unwrap()[1..]
            .iter()
            .map(|t| (t["name"].as_str().unwrap().to_string(), t["id"].as_u64().unwrap()))
            .collect();
        // A new operation has the tool picked in its form's list, and the one just made with New tool.
        let forms: [fn(&SolveApp) -> Dialog; 9] = [
            |app| Dialog::Face(FaceForm::new(app)),
            |app| Dialog::Contour(ContourForm::new(app)),
            |app| Dialog::Pocket(PocketForm::new(app)),
            |app| Dialog::Chamfer(ChamferForm::new(app)),
            |app| Dialog::Drill(DrillForm::new(app)),
            |app| Dialog::Bore(BoreForm::new(app)),
            |app| Dialog::Slot(SlotForm::new(app)),
            |app| Dialog::Engrave(EngraveForm::new(app)),
            |app| Dialog::Thread(ThreadForm::new(app)),
        ];
        let mut wrong = Vec::new();
        for (k, form) in forms.iter().enumerate() {
            for (place, (name, called)) in fives.iter().enumerate() {
                let mut dialog = form(&h.app);
                pick_tool(&mut dialog, place + 1);
                if tool_sent(&dialog) != Some(*called) {
                    wrong.push(format!("form {k}: {name} picked, and {:?} sent for {called}", tool_sent(&dialog)));
                }
                let mut dialog = form(&h.app);
                dialog.tool_made(&h.app, *called as u32);
                if tool_sent(&dialog) != Some(*called) {
                    wrong.push(format!("form {k}: {name} made, and {:?} sent for {called}", tool_sent(&dialog)));
                }
            }
        }
        // A saved operation's form has its tool, and gives it back.
        for (command, key, what) in [
            ("cam.op.face", "face", json!({})),
            ("cam.op.contour", "contour", json!({})),
            ("cam.op.bore", "contour", json!({"openings": [[0, 0]]})),
            ("cam.op.pocket", "pocket", json!({"pockets": [[0, 0]]})),
            ("cam.op.chamfer", "chamfer", json!({})),
            ("cam.op.drill", "drill", json!({"holes": [[0, 0]], "depth": 1, "cycle": {"type": "drill", "dwell": 0}})),
            ("cam.op.slot", "slot", json!({"slots": [[0, 0]]})),
            ("cam.op.engrave", "engrave", json!({"sketch": "Sketch1", "depth": 0.2})),
            ("cam.op.thread", "thread", json!({"holes": [[0, 0]], "diameter": 10, "depth": 5, "pitch": 1})),
        ] {
            for (name, called) in &fives {
                let made = h.app.run(command, json!({"setup": "setup-1", "tool": called, key: what})).unwrap();
                let id = made["id"].as_str().unwrap().to_string();
                edit(&mut h.app, &Target::Operation(id.clone()));
                let sent = h.app.manufacture_workspace.dialog.take().as_ref().and_then(tool_sent);
                if sent != Some(*called) {
                    wrong.push(format!("{command} with {name}: its form has {sent:?} for {called} ({:?})", h.app.status));
                }
                h.app.run("cam.op.delete", json!({"id": id})).unwrap();
            }
        }
        assert!(wrong.is_empty(), "{names:?}:\n{}", wrong.join("\n"));
    }
}

#[test]
fn a_form_opens_with_its_operations_own_tool_or_not_at_all() {
    let mut h = harness();
    faced(&mut h);
    let tools = manufacture_tools(&h.app.session.doc, "face");
    assert_eq!((kept_tool(&tools, 1), kept_tool(&[], 1).is_err()), (Ok(0), true));
    for reference in [0, 2, 100_000] {
        assert!(kept_tool(&tools, reference).unwrap_err().contains(&format!("tool {reference} is not in the list")));
    }
    // Lists tell tools apart as far as it takes: by the name, then by the kind, then by which of those alike it is.
    let tool = |name: &str, kind: &str| ToolChoice { name: name.into(), kind: kind.into(), ..tools[0].clone() };
    let labels = tool_labels(&[tool("A", "drill"), tool("B", "drill"), tool("B", "tap"), tool("C", "drill"), tool("C", "drill"), tool("B", "x_y")]);
    let (drill, tap) = (library::LibraryForm::kind_label("drill"), library::LibraryForm::kind_label("tap"));
    let expected =
        ["T1 A", &format!("T1 B ({drill})"), &format!("T1 B ({tap})"), &format!("T1 C ({drill}) (1)"), &format!("T1 C ({drill}) (2)"), "T1 B (x y)"];
    assert_eq!(labels, expected);
}

#[test]
fn add_tool_the_browser_and_the_library_go_by_the_very_tool_where_two_share_a_number() {
    let mut h = harness();
    block(&mut h);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    let spotting = add_numbered(&mut h, 5, "Spotting", 6.0);
    assert_eq!(spotting, 5, "alone with its number it is called by that");
    let drill = json!({"holes": [[0, 0]], "depth": 1, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}, "rpm": 2000, "feed": 100});
    h.app.run("cam.op.drill", json!({"setup": "setup-1", "tool": 5, "drill": drill})).unwrap();
    h.frames(3);
    let its = |h: &mut Harness| {
        let data = data(h);
        let called = &data["setups"][0]["operations"][0]["tool"];
        let tools = data["tools"].as_array().unwrap();
        let own = tools.iter().find(|t| t.get("id").unwrap_or(&t["number"]) == called).unwrap();
        (own["name"].as_str().unwrap().to_string(), tools.len())
    };
    // From Drill's form, New tool makes another tool 5, which is warned of and made: it is the form's, and no other.
    panel_or_ribbon_drill(&mut h);
    form_tab(&mut h, "tool");
    press(&mut h, tr("manufacture.new_tool"));
    assert_eq!(open(&h), "tool");
    let form = tool_form(&mut h);
    form.kind = KINDS.iter().position(|kind| kind.0 == "spot_drill").unwrap();
    (form.number, form.name) = (5, "Breaking".into());
    h.frames(3);
    assert!(h.widget(&shown(&solidcraft_engine::cmd::manufacture_number_note(&h.app.session.doc, 5, None).unwrap())).is_some());
    press(&mut h, "Create");
    assert_eq!((open(&h), its(&mut h)), ("drill", ("Spotting".to_string(), 2)));
    let ids: Vec<u64> = data(&mut h)["tools"].as_array().unwrap().iter().map(|t| t["id"].as_u64().unwrap()).collect();
    let (spotting, breaking) = (ids[0], ids[1]);
    assert_eq!(drill_form(&mut h).params()["tool"].as_u64(), Some(breaking));
    press(&mut h, "Cancel");
    // The browser says which tool 5 the operation has. Its form, changed and accepted, keeps it.
    assert!(h.step(&json!({"click": {"browser": "Drill 1 (T5 Spotting)"}})).is_ok());
    for depth in [2.0, 3.0] {
        row_menu(&mut h, "Drill 1 (T5 Spotting)", "manufacture.edit");
        assert_eq!((open(&h), drill_form(&mut h).params()["tool"].as_u64()), ("drill", Some(spotting)));
        assert!(h.widget("T5 Spotting").is_some() || on_any_tab(&mut h, "T5 Spotting"));
        (drill_form(&mut h).depth, drill_form(&mut h).typed_depth) = (depth, true);
        h.frames(3);
        press(&mut h, "OK");
        assert_eq!((open(&h), its(&mut h).0.as_str()), ("none", "Spotting"), "{:?}", h.app.status);
        assert_eq!(data(&mut h)["setups"][0]["operations"][0]["operation"]["drill"]["depth"].as_f64(), Some(depth));
    }
    // The browser's rows: each one's own form, and its own Delete.
    h.step(&json!({"click": {"chevron": "Tools"}})).unwrap();
    h.frames(3);
    row_menu(&mut h, "T5 Breaking", "manufacture.edit");
    let opened = (tool_form(&mut h).name.clone(), tool_form(&mut h).number);
    assert_eq!((open(&h), opened), ("tool", ("Breaking".to_string(), 5)));
    // (Its form warns of the other one, and not of itself.)
    let note = solidcraft_engine::cmd::manufacture_number_note(&h.app.session.doc, 5, Some(breaking as u32)).unwrap();
    assert!(note.contains("'Spotting'") && !note.contains("'Breaking'") && h.widget(&shown(&note)).is_some(), "{note}");
    tool_form(&mut h).name = "Countersink".into();
    press(&mut h, "OK");
    let names = |h: &mut Harness| data(h)["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!((open(&h), names(&mut h)), ("none", vec!["Spotting".to_string(), "Countersink".to_string()]), "{:?}", h.app.status);
    row_menu(&mut h, "T5 Spotting", "cam.tool.delete");
    assert!(names(&mut h).len() == 2 && h.app.status.as_ref().is_some_and(|s| s.2 && s.0.contains("uses tool")), "{:?}", h.app.status);
    // One that no operation has is deleted, and it alone, though it is neither the first nor the last of its number.
    let spare = add_numbered(&mut h, 5, "Spare", 7.0);
    add_numbered(&mut h, 5, "Other", 8.0);
    h.frames(3);
    row_menu(&mut h, "T5 Spare", "cam.tool.delete");
    assert_eq!(names(&mut h), ["Spotting", "Countersink", "Other"], "{:?}", h.app.status);
    assert!(data(&mut h)["tools"].as_array().unwrap().iter().all(|t| t["id"].as_u64() != Some(spare)));
    row_menu(&mut h, "T5 Other", "cam.tool.delete");
    assert_eq!(names(&mut h), ["Spotting", "Countersink"], "{:?}", h.app.status);
    // The library: each picked and changed by itself, with what its number means, and the other one left alone.
    ribbon(&mut h, "cam.tool.list");
    for (called, name) in [(spotting, "Spotting"), (breaking, "Countersink")] {
        click(&mut h, &format!("manufacture:library:tool:{called}"));
        let note = solidcraft_engine::cmd::manufacture_number_note(&h.app.session.doc, 5, Some(called as u32)).unwrap();
        assert!(library_form(&mut h).picked == Some(called as u32) && h.widget(&shown(&note)).is_some(), "{name}: {note}");
        click(&mut h, "manufacture:library:edit");
        assert_eq!((open(&h), tool_form(&mut h).name.as_str()), ("tool", name));
        tool_form(&mut h).flutes = 4;
        press(&mut h, "OK");
        assert_eq!(open(&h), "library");
    }
    click(&mut h, &format!("manufacture:library:tool:{breaking}"));
    click(&mut h, "manufacture:library:delete");
    assert_eq!((names(&mut h), its(&mut h).0.as_str()), (vec!["Spotting".to_string()], "Spotting"), "{:?}", library_form(&mut h).error);
    press(&mut h, "Close");
    // Alone with its number again it is said by that.
    assert!(h.step(&json!({"click": {"browser": "Drill 1 (T5)"}})).is_ok());
}

/// Opens Drill's form as a new operation.
fn panel_or_ribbon_drill(h: &mut Harness) {
    ribbon(h, "cam.op.drill");
    assert_eq!(open(h), "drill");
}

#[test]
fn import_tools_ticks_each_tool_by_itself_where_two_share_a_number() {
    let mut h = harness();
    // A file with two tools 5, and a design with another one: neither is taken for it.
    add_numbered(&mut h, 5, "Spotting", 6.0);
    add_numbered(&mut h, 5, "Breaking", 10.0);
    let file = h.dir.join("fives.json").to_string_lossy().to_string();
    h.app.run("cam.library.export", json!({"path": file})).unwrap();
    let mut h = harness();
    add_numbered(&mut h, 5, "Mine", 8.0);
    h.app.start("cam.library.import");
    h.frames(3);
    import_form(&mut h).path = file.clone();
    h.frames(3);
    let line = |name: &str, diameter: &str| format!("T5 {name}, Ø{diameter} mm: {}", tr("manufacture.library_beside"));
    assert!(h.widget(&line("Spotting", "6.00")).is_some() && h.widget(&line("Breaking", "10.00")).is_some());
    assert_eq!(import_form(&mut h).params(), json!({"path": file, "places": [], "replace": false}), "none is added unasked");
    // The second one alone is ticked, and is the one that comes in.
    press(&mut h, &line("Breaking", "10.00"));
    assert_eq!(import_form(&mut h).params(), json!({"path": file, "places": [1], "replace": false}));
    press(&mut h, "Import");
    let names = |h: &mut Harness| data(h)["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!((open(&h), names(&mut h)), ("none", vec!["Mine".to_string(), "Breaking".to_string()]), "{:?}", h.app.status);
    assert!(h.app.status.as_ref().is_some_and(|s| !s.2 && s.0.contains("2 tools have the number 5 (")), "{:?}", h.app.status);
    // One that could be either of two is said to be, and can't be ticked.
    let twins = ["8.5", "9.5"].map(|diameter| add_numbered(&mut h, 6, "Twin", diameter.parse().unwrap()));
    assert_ne!(twins[0], twins[1]);
    let mut other = data(&mut h)["tools"][2].clone();
    other.as_object_mut().unwrap().remove("id");
    (other["geometry"]["diameter"], other["geometry"]["shank_diameter"]) = (json!(7.5), json!(7.5));
    std::fs::write(&file, json!({"format": 1, "name": "Twins", "tools": [other]}).to_string()).unwrap();
    h.app.start("cam.library.import");
    h.frames(3);
    import_form(&mut h).path = file.clone();
    h.frames(3);
    let line = format!("T6 Twin, Ø7.50 mm: {}", tr("manufacture.library_unclear"));
    assert!(h.widget(&line).is_some(), "{:?}", import_form(&mut h).library().map(|l| format!("{:?}", l.tools)));
    import_form(&mut h).picked.insert(0);
    assert_eq!(import_form(&mut h).params()["places"], json!([]), "not even when it is asked for");
}

#[test]
fn what_is_typed_or_shown_for_one_tool_is_not_anothers_of_its_number() {
    // Two taps of 6 mm, both tool 5: of 1 mm and of 0.75 mm. A pitch typed for one of them is not the other's, which
    // starts with its own, whichever comes first, and it is not there again when its tool is picked again.
    let mut h = harness();
    holed(&mut h);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    for (name, pitch) in [("Coarse", 1.0), ("Fine", 0.75)] {
        let mut form = ToolForm::new(&h.app);
        form.kind = KINDS.iter().position(|kind| kind.0 == "tap").unwrap();
        (form.number, form.name, form.diameter, form.pitch) = (5, name.into(), 6.0, pitch);
        (form.flutes, form.tip_angle) = (form.usual_flutes(), form.usual_tip_angle());
        assert!(form.accept(&mut h.app).is_none(), "{:?}", h.app.status);
    }
    ribbon(&mut h, "cam.op.drill");
    let pick = |h: &mut Harness, place: usize| {
        let form = drill_form(h);
        (form.tool, form.picked_tool) = (place, true);
        h.frames(3);
        let form = drill_form(h);
        (form.pitch, form.typed_pitch, form.params()["drill"]["cycle"]["pitch"].as_f64())
    };
    assert_eq!(pick(&mut h, 0), (1.0, false, Some(1.0)));
    for (from, to, own) in [(0, 1, 0.75), (1, 0, 1.0)] {
        pick(&mut h, from);
        (drill_form(&mut h).pitch, drill_form(&mut h).typed_pitch) = (1.25, true);
        h.frames(3);
        assert_eq!(pick(&mut h, from), (1.25, true, Some(1.25)), "typed for {from}");
        assert_eq!(pick(&mut h, to), (own, false, Some(own)), "from {from} to {to}");
    }
    // A speed and a feed that were worked out for one are not shown for the other.
    let mut tools = manufacture_tools(&h.app.session.doc, "drill");
    tools.iter_mut().for_each(|tool| (tool.fed, tool.rpm) = (true, None));
    let called: Vec<Option<u64>> = tools.iter().map(|tool| Some(u64::from(tool.reference))).collect();
    assert!(tools.len() == 2 && tools[0].number == tools[1].number && called[0] != called[1], "{tools:?}");
    for (place, last, shown) in [(0, 0, true), (0, 1, false), (1, 0, false), (1, 1, true)] {
        let expected = if shown { (900.0, 450.0) } else { (0.0, 0.0) };
        assert_eq!(unworked(&tools, place, called[last], (false, false), (900.0, 450.0)), expected, "{place} after {last}");
    }
    assert_eq!(unworked(&tools, 0, Some(5), (false, false), (900.0, 450.0)), (0.0, 0.0), "their number is neither's");
}

#[test]
fn new_setup_add_tool_and_post_process_say_what_each_row_is_for() {
    // Each row's name, and its help after a second over the name. Those of a length, a choice, a number and a text are
    // looked at over their boxes as well, as each is made another way.
    let mut h = harness();
    block(&mut h);
    let look = |h: &mut Harness, rows: &[(&str, &str, Option<&str>)]| {
        for (row, help, boxed) in rows {
            let help = tr(*help);
            assert!(help.len() > 10 && !help.starts_with("manufacture."), "{row}: {help}");
            // Its name and, where the box is called by it too, the box: both, whichever is listed first.
            let mut places = h.widgets(row);
            places.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
            places.dedup();
            assert!(!places.is_empty(), "no row {row}");
            for at in places.into_iter().map(|at| json!(at)).chain(boxed.map(|handle| json!({"handle": handle}))) {
                h.step(&json!({"move": {"handle": "dialog:Cancel"}})).unwrap();
                h.frames(60);
                assert_eq!(h.widgets(help).len(), 0, "{row}, the pointer elsewhere");
                h.step(&json!({"move": at})).unwrap_or_else(|e| panic!("{row}: {e}"));
                h.frames(60);
                assert_eq!(h.widgets(help).len(), 1, "{row}, at {at}");
            }
        }
    };
    // Add Tool: the rows every tool has, then those that some have.
    ribbon(&mut h, "cam.tool.create");
    look(
        &mut h,
        &[
            (tr("manufacture.tool_number"), "manufacture.help_tool_number", Some("dialog:Number")),
            (tr_label("Name"), "manufacture.help_tool_name", Some("dialog:Name")),
            (tr_label("Type"), "manufacture.help_tool_type", Some("dialog:Type")),
            (tr("ui.diameter"), "manufacture.help_tool_diameter", Some("dialog:length:Diameter")),
            (tr("manufacture.tool_flutes"), "manufacture.help_tool_flutes", None),
            (tr("manufacture.tool_flute_length"), "manufacture.help_tool_flute_length", None),
            (tr("manufacture.tool_overall_length"), "manufacture.help_tool_overall_length", None),
            (tr("manufacture.tool_coolant"), "manufacture.help_tool_coolant", None),
            (tr("manufacture.tool_rpm"), "manufacture.help_tool_rpm", None),
            (tr("manufacture.tool_surface_speed"), "manufacture.help_tool_surface_speed", None),
            (tr("manufacture.tool_chip_load"), "manufacture.help_tool_chip_load", None),
        ],
    );
    for (kind, row, help) in [
        ("bull_nose_end_mill", "manufacture.tool_corner_radius", "manufacture.help_tool_corner_radius"),
        ("drill", "manufacture.tool_tip_angle", "manufacture.help_tool_tip_angle"),
        ("chamfer_mill", "manufacture.tool_tip_flat", "manufacture.help_tool_tip_flat"),
        ("thread_mill", "manufacture.tool_thread_pitch", "manufacture.help_tool_pitch"),
    ] {
        tool_form(&mut h).kind = KINDS.iter().position(|known| known.0 == kind).unwrap();
        h.frames(3);
        look(&mut h, &[(tr(row), help, None)]);
    }
    press(&mut h, "Cancel");
    // New Setup, tab by tab: with one body it is named, and with two each has a box.
    ribbon(&mut h, "cam.setup.create");
    look(
        &mut h,
        &[
            (tr("manufacture.setup_machine"), "manufacture.help_setup_machine", None),
            (tr("manufacture.setup_bodies"), "manufacture.help_setup_bodies", None),
            (tr("manufacture.setup_origin"), "manufacture.help_setup_origin", None),
        ],
    );
    form_tab(&mut h, "stock");
    look(
        &mut h,
        &[
            (tr("manufacture.setup_stock_side"), "manufacture.help_setup_stock_side", None),
            (tr("manufacture.setup_stock_top"), "manufacture.help_setup_stock_top", None),
            (tr("manufacture.setup_stock_bottom"), "manufacture.help_setup_stock_bottom", None),
        ],
    );
    form_tab(&mut h, "program");
    look(
        &mut h,
        &[
            (tr_label("Name"), "manufacture.help_setup_name", Some("dialog:Name")),
            (tr("manufacture.setup_work_offset"), "manufacture.help_setup_work_offset", None),
            (tr("manufacture.setup_clearance"), "manufacture.help_setup_clearance", None),
            (tr("manufacture.setup_retract"), "manufacture.help_setup_retract", None),
        ],
    );
    press(&mut h, "Create");
    h.app.run("solid.box", json!({"length": 10, "width": 10, "height": 10, "corner": [100, 0, 0], "body_name": "Other"})).unwrap();
    ribbon(&mut h, "cam.setup.create");
    look(&mut h, &[("Other", "manufacture.help_setup_bodies", None)]);
    press(&mut h, "Cancel");
    // Post Process: the post says what it is itself over its box, where it has something to say.
    add_mill(&mut h, true);
    h.app.run("cam.op.face", json!({"setup": "setup-1", "tool": 1})).unwrap();
    ribbon(&mut h, "cam.post");
    let post = post_form(&mut h).library.posts.iter().position(|post| post.id == "haas_mill").unwrap();
    post_form(&mut h).post = post;
    h.frames(3);
    look(
        &mut h,
        &[
            (tr("manufacture.field_setup"), "manufacture.help_post_setup", None),
            (tr("ui.units"), "manufacture.help_post_units", None),
            (tr("manufacture.post_program_number"), "manufacture.help_post_program_number", None),
            (tr("manufacture.post_program_name"), "manufacture.help_post_program_name", None),
            (tr("manufacture.post_optional_stop"), "manufacture.help_post_optional_stop", None),
        ],
    );
    // The controller's help is over its name alone.
    let (help, own) = (tr("manufacture.help_post_controller"), post_form(&mut h).library.posts[post].description.clone());
    let mut places = h.widgets(tr("manufacture.post_controller"));
    places.sort_by(|a, b| a[0].total_cmp(&b[0]));
    places.dedup();
    assert!(places.len() == 2 && own.len() > 10 && own != help, "{places:?} {own:?}");
    for (at, said, unsaid) in [(places[0], help, own.as_str()), (places[1], own.as_str(), help)] {
        h.step(&json!({"move": {"handle": "dialog:Cancel"}})).unwrap();
        h.frames(60);
        h.step(&json!({"move": at})).unwrap();
        h.frames(60);
        assert_eq!((h.widgets(said).len(), h.widgets(unsaid).len()), (1, 0), "at {at:?}");
    }
}

#[test]
fn the_browser_and_the_simulation_say_what_the_engine_says_as_the_forms_do() {
    // A hole that was picked and is not on the model: there is no toolpath, and why has lengths in it.
    let mut h = harness();
    block(&mut h);
    add_tool(&mut h, "drill", 6.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    let drill = json!({"picked": [[1, 2, 3]], "depth": 5, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}});
    h.app.run("cam.op.drill", json!({"setup": "setup-1", "tool": 1, "drill": drill})).unwrap();
    let rest = "is not there now: no hole the setup can drill has its wall or bottom there; pick it again";
    let in_mm = "X 1.000 mm Y 2.000 mm Z 3.000 mm";
    let in_both = "X 1.000 mm (0.0394 in) Y 2.000 mm (0.0787 in) Z 3.000 mm (0.1181 in)";
    for (units, lengths, others) in [("design", in_mm, in_both), ("in", in_both, in_mm)] {
        h.app.preferences.manufacture_units = units.into();
        h.frames(3);
        let why = scene::operation_trouble(&h.app, "op-1").unwrap();
        assert_eq!(why, format!("operation op-1 (Drill 1): the hole picked at {in_mm} {rest}"));
        // Under the operation's row in the browser: a sentence, without its id and the name that stands above it.
        let browser = |lengths: &str| format!("The hole picked at {lengths} {rest}.");
        assert!(h.widget(&browser(lengths)).is_some() && h.widget(&browser(others)).is_none() && h.widget(&why).is_none(), "{units}");
        // In the simulation: after the operation's name, and that once.
        let left_out = |lengths: &str| {
            let why = format!("the hole picked at {lengths} {rest}");
            solidcraft_ui_text::format("manufacture.sim_skipped", &[("operation", "Drill 1"), ("why", &why)])
        };
        assert_eq!(left_out(in_mm), format!("Drill 1 was left out: the hole picked at {in_mm} {rest}"));
        assert!(h.widget(&left_out(lengths)).is_none());
        ribbon(&mut h, "cam.simulate");
        h.frames(3);
        assert!(h.widget(&left_out(lengths)).is_some() && h.widget(&left_out(others)).is_none(), "{units}");
        press(&mut h, "Close");
    }
    // With one that can be simulated as well, at the end it is not said that every operation is done; without the
    // one that was left out, or with it out of the program, it is.
    let drill = json!({"holes": [[0, 0]], "depth": 5, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}, "rpm": 1000, "feed": 100});
    h.app.run("cam.op.drill", json!({"setup": "setup-1", "tool": 1, "drill": drill})).unwrap();
    let (every, but) = (tr("manufacture.sim_tool_done"), tr("manufacture.sim_tool_done_but"));
    for (command, params, left_out) in [
        ("cam.op.edit", json!({"id": "op-2", "name": "Drill 2"}), true),
        ("cam.op.edit", json!({"id": "op-1", "suppressed": true}), false),
        ("cam.op.edit", json!({"id": "op-1", "suppressed": false}), true),
        ("cam.op.delete", json!({"id": "op-1"}), false),
    ] {
        h.app.run(command, params.clone()).unwrap();
        ribbon(&mut h, "cam.simulate");
        h.frames(3);
        assert_eq!((h.widget(every).is_some(), h.widget(but).is_some()), (!left_out, left_out), "{params}");
        press(&mut h, "Close");
    }
    // Only its own id and name are left out, and only at the start.
    for (why, short) in [
        ("operation op-1 (A): no", "no"),
        ("operation op-2 (A): no", "operation op-2 (A): no"),
        ("no: operation op-1 (A): no", "no: operation op-1 (A): no"),
    ] {
        assert_eq!(beside_its_name(why, "op-1", "A"), short);
    }
}

#[test]
fn the_browser_marks_what_to_check_and_what_has_no_toolpath() {
    // Decision 0066 of the CAM work. Three drills in the block: one 5 mm deep, one past the drill's 40 mm of
    // flutes, and one at a hole picked that is not on the model.
    use crate::ui_kit::Status;
    let mut h = harness();
    block(&mut h);
    add_tool(&mut h, "drill", 6.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    let cycle = json!({"type": "drill", "dwell": 0});
    for drill in [
        json!({"holes": [[0, 0]], "depth": 5, "depth_to": "tip", "cycle": cycle, "rpm": 1000, "feed": 100}),
        json!({"holes": [[0, 0]], "depth": 50.8, "depth_to": "tip", "cycle": cycle, "rpm": 1000, "feed": 100}),
        json!({"picked": [[1, 2, 3]], "depth": 5, "depth_to": "tip", "cycle": cycle}),
    ] {
        h.app.run("cam.op.drill", json!({"setup": "setup-1", "tool": 1, "drill": drill})).unwrap();
    }
    h.frames(3);
    // What the engine says of each, as Post does: nothing of the first, the flutes of the second.
    let view = solidcraft_engine::cmd::manufacture_view(&h.app.session, None).unwrap().unwrap();
    let warned: Vec<Vec<String>> = view.operations.iter().map(|op| op.warnings.iter().map(|w| w.text.clone()).collect()).collect();
    assert!(warned[0].is_empty() && warned[1].iter().any(|w| w.contains("past tool 1's 40 mm of flutes")), "{warned:?}");
    // The marks drawn, each by its row.
    let marks = || {
        let mut marks: Vec<String> = solidcraft_ui_registry::handles("status:").into_iter().map(|(name, _)| name).collect();
        marks.sort();
        marks.dedup();
        marks
    };
    assert_eq!(marks(), ["status:error:Drill 3 (T1)", "status:error:Setup 1 (G54)", "status:warning:Drill 2 (T1)"]);
    // On hover, each says what the form says: the warning in the form's units, why there is no toolpath, and the
    // setup which of its operations those are.
    let flutes = "of flutes: chips can pack, and a shank wider than the hole hits the part. Use a longer tool, or check it in the simulation.";
    // To the tip: 50.8 mm, 2.000 in.
    let mm = format!("The holes go 50.8 mm deep, past tool 1's 40 mm {flutes}");
    let both = format!("The holes go 50.8 mm (2.000 in) deep, past tool 1's 40 mm (1.5748 in) {flutes}");
    let gone = "The hole picked at X 1.000 mm Y 2.000 mm Z 3.000 mm is not there now: no hole the setup can drill has its wall or bottom there; pick it again.";
    let said = |h: &Harness, id: &str, name: &str| {
        crate::manufacture_workspace::browser::operation_mark(&h.app, id, name).map(|(status, tip)| (status, tip.plain()))
    };
    assert_eq!(said(&h, "op-1", "Drill 1"), None);
    assert_eq!(said(&h, "op-2", "Drill 2"), Some((Status::Warning, mm.clone())));
    assert_eq!(said(&h, "op-3", "Drill 3"), Some((Status::Error, gone.to_string())));
    h.app.preferences.manufacture_units = "in".into();
    h.frames(3);
    assert_eq!(said(&h, "op-2", "Drill 2"), Some((Status::Warning, both)));
    h.app.preferences.manufacture_units = "design".into();
    let of_setup = |h: &Harness| {
        let marks: Vec<_> = ["op-1", "op-2", "op-3"]
            .into_iter()
            .zip(["Drill 1", "Drill 2", "Drill 3"])
            .map(|(id, name)| (name, crate::manufacture_workspace::browser::operation_mark(&h.app, id, name)))
            .collect();
        let named: Vec<_> = marks.iter().map(|(name, mark)| (*name, mark.as_ref())).collect();
        crate::manufacture_workspace::browser::setup_mark(&named).map(|(status, tip)| (status, tip.plain()))
    };
    assert_eq!(of_setup(&h), Some((Status::Error, "No toolpath: Drill 3\nTo check: Drill 2".to_string())));
    // Out of the program, an operation is not marked; the setup's mark is then its other operations'.
    h.app.run("cam.op.edit", json!({"id": "op-3", "suppressed": true})).unwrap();
    h.frames(3);
    assert_eq!(marks(), ["status:warning:Drill 2 (T1)", "status:warning:Setup 1 (G54)"]);
    // Another setup made active: its operations are worked out and this one's are not, so nothing is marked.
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    h.app.manufacture_workspace.active_setup = Some("setup-2".into());
    h.frames(3);
    assert_eq!(marks(), Vec::<String>::new());
    h.app.manufacture_workspace.active_setup = Some("setup-1".into());
    h.frames(3);
    assert_eq!(marks(), ["status:warning:Drill 2 (T1)", "status:warning:Setup 1 (G54)"]);
}

#[test]
fn the_browser_selects_operations_and_draws_the_others_toolpaths_faint() {
    // Decision 0067 of the CAM work. Three drills in the block, at X 10, 20 and 30.
    let mut h = harness();
    block(&mut h);
    add_tool(&mut h, "drill", 6.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    for x in [10, 20, 30] {
        let drill = json!({"holes": [[x, 0]], "depth": 5, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}, "rpm": 1000, "feed": 100});
        h.app.run("cam.op.drill", json!({"setup": "setup-1", "tool": 1, "drill": drill})).unwrap();
    }
    h.frames(3);
    // Each one's pieces, as the view has them. A toolpath drawn bright is drawn where the model hides it too, faintly;
    // one drawn faint is not: so the lines drawn hidden are the setup's own (its origin's axes) and the bright pieces.
    let view = solidcraft_engine::cmd::manufacture_view(&h.app.session, None).unwrap().unwrap();
    let pieces: Vec<usize> = view.operations.iter().map(|op| op.pieces.as_ref().map_or(0, Vec::len)).collect();
    let all: usize = pieces.iter().sum();
    assert!(pieces.iter().all(|n| *n > 0), "{pieces:?}");
    let own = scene::hidden_lines(&h.app) - all;
    let selected = |h: &Harness| {
        ["op-1", "op-2", "op-3"].into_iter().filter(|id| crate::manufacture_workspace::operation_selected(&h.app, id)).collect::<Vec<_>>()
    };
    let check = |h: &Harness, want: &[&str]| {
        assert_eq!(selected(h), want);
        // Only Manufacture's: nothing of the design is selected by it.
        assert!(h.app.session.selection.is_empty(), "{:?}", h.app.session.selection);
        // Every piece is drawn, bright or faint.
        assert_eq!(scene::counts(&h.app).2, all, "{want:?}");
        let lit: usize = ["op-1", "op-2", "op-3"].iter().zip(&pieces).filter(|(id, _)| want.is_empty() || want.contains(id)).map(|(_, n)| n).sum();
        assert_eq!(scene::hidden_lines(&h.app), own + lit, "{want:?}");
    };
    check(&h, &[]);
    let click = |h: &mut Harness, row: &str, with: &str| {
        let mut step = json!({"click": {"browser": row}});
        if !with.is_empty() {
            step[with] = json!(true);
        }
        h.step(&step).unwrap_or_else(|e| panic!("{row}: {e}"));
        h.frames(3);
    };
    // A click selects it alone; Ctrl a click adds one or takes it out; Shift a range.
    click(&mut h, "Drill 2 (T1)", "");
    check(&h, &["op-2"]);
    click(&mut h, "Drill 3 (T1)", "ctrl");
    check(&h, &["op-2", "op-3"]);
    click(&mut h, "Drill 2 (T1)", "ctrl");
    check(&h, &["op-3"]);
    click(&mut h, "Drill 1 (T1)", "");
    click(&mut h, "Drill 2 (T1)", "shift");
    check(&h, &["op-1", "op-2"]);
    // The setup's row selects none: every toolpath bright.
    click(&mut h, "Setup 1 (G54)", "");
    check(&h, &[]);
    // One selected and then deleted is selected no more.
    click(&mut h, "Drill 2 (T1)", "");
    check(&h, &["op-2"]);
    h.app.run("cam.op.delete", json!({"id": "op-2"})).unwrap();
    h.frames(3);
    assert_eq!(selected(&h), Vec::<&str>::new());
    assert_eq!(scene::hidden_lines(&h.app), own + pieces[0] + pieces[2]);
    // Nor once another setup is active.
    click(&mut h, "Drill 3 (T1)", "");
    assert_eq!(selected(&h), ["op-3"]);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    h.app.manufacture_workspace.active_setup = Some("setup-2".into());
    h.frames(3);
    assert_eq!(selected(&h), Vec::<&str>::new());
}

#[test]
fn simulate_lists_what_the_program_finds_and_a_click_shows_it() {
    // Decision 0068 of the CAM work. Drills into the block where it has no holes: each hole a gouge, one move each. Three
    // drills of a hole each, at X 10, 20 and 30, Y 10; then one of twelve holes, for more gouges than are listed.
    let mut h = harness();
    block(&mut h);
    add_tool(&mut h, "drill", 6.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    let drill =
        |holes: Value| json!({"holes": holes, "depth": 5, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}, "rpm": 1000, "feed": 100});
    for x in [10, 20, 30] {
        h.app.run("cam.op.drill", json!({"setup": "setup-1", "tool": 1, "drill": drill(json!([[x, 10]]))})).unwrap();
    }
    ribbon(&mut h, "cam.simulate");
    h.frames(3);
    let form = simulate_form(&mut h);
    let found: Vec<_> = form.findings.iter().map(|f| (f.kind, f.operation)).collect();
    let gouge = solidcraft_engine::cmd::FindingKind::Gouge;
    assert_eq!(found, [(gouge, 0), (gouge, 1), (gouge, 2)]);
    // Each a row: its operation and move, how deep and where.
    let second = form.findings[1].clone();
    assert!((second.at.x - 20.0).abs() < 1.0 && (second.at.y - 10.0).abs() < 1.0, "{second:?}");
    for i in 0..3 {
        assert!(crate::scenario::rect_of(&format!("dialog:sim_finding:{i}")).is_some(), "row {i}");
    }
    // A click on the second shows the end of its move: the tool in Drill 2, back up over its hole; Drill 2 selected in the
    // browser, so its toolpath is the bright one; and its place marked.
    h.step(&json!({"click": {"handle": "dialog:sim_finding:1"}})).unwrap();
    h.frames(3);
    let form = simulate_form(&mut h);
    let tool = form.tool().cloned().unwrap_or_else(|| panic!("the tool is shown, at {:?}", form.along));
    assert_eq!(tool.operation, 1);
    assert!((tool.at.x - 20.0).abs() < 1e-6 && (tool.at.y - 10.0).abs() < 1e-6, "{:?}", tool.at);
    assert_eq!((form.picked, form.mark()), (Some(1), Some(second.at)));
    assert!(crate::manufacture_workspace::operation_selected(&h.app, "op-2") && !crate::manufacture_workspace::operation_selected(&h.app, "op-1"));
    // The slider moved: the mark goes.
    let form = simulate_form(&mut h);
    form.along = Some(0.0);
    form.picked = None;
    h.frames(2);
    assert_eq!(simulate_form(&mut h).mark(), None);
    press(&mut h, "Close");
    // Twelve holes more, on the block whether its origin is at its middle or at a corner: fifteen gouges, ten listed and
    // the rest counted.
    let holes: Vec<[f64; 2]> = (0..12).map(|i| [10.0 + 1.5 * f64::from(i), 5.0]).collect();
    h.app.run("cam.op.drill", json!({"setup": "setup-1", "tool": 1, "drill": drill(json!(holes))})).unwrap();
    ribbon(&mut h, "cam.simulate");
    h.frames(3);
    assert_eq!(simulate_form(&mut h).findings.len(), 15);
    assert!(crate::scenario::rect_of("dialog:sim_finding:9").is_some() && crate::scenario::rect_of("dialog:sim_finding:10").is_none());
    assert!(h.widget("and 5 more").is_some());
    press(&mut h, "Close");
}

#[test]
fn post_lists_what_the_simulation_finds_and_a_click_shows_its_line() {
    // Decision 0068 of the CAM work. Three drills into the block where it has no holes, at X 10, 20 and 30, Y 10: a
    // gouge each, each at the line of the program its hole is drilled on.
    let mut h = harness();
    block(&mut h);
    add_tool(&mut h, "drill", 6.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    for x in [10, 20, 30] {
        let drill = json!({"holes": [[x, 10]], "depth": 5, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}, "rpm": 1000, "feed": 100});
        h.app.run("cam.op.drill", json!({"setup": "setup-1", "tool": 1, "drill": drill})).unwrap();
    }
    ribbon(&mut h, "cam.post");
    h.frames(3);
    let (text, second) =
        post_form(&mut h).worked.get().map(|(_, program)| (program.text.clone(), program.findings.get(1).and_then(|f| f.line))).expect("a program");
    let lines: Vec<&str> = text.lines().collect();
    let second = second.expect("the second at a line");
    assert!(lines[second - 1].split_whitespace().any(|w| w == "X20."), "{}", lines[second - 1]);
    // Each a row, its line in it; none marked in the program yet.
    for i in 0..3 {
        assert!(crate::scenario::rect_of(&format!("dialog:post_finding:{i}")).is_some(), "row {i}");
    }
    assert!(crate::scenario::rect_of("dialog:lines:manufacture_post_program:shown").is_none());
    // A click on the second: its line marked, and in view in the program's pane.
    h.step(&json!({"click": {"handle": "dialog:post_finding:1"}})).unwrap();
    h.frames(3);
    assert_eq!(post_form(&mut h).picked, Some(1));
    let pane = crate::scenario::rect_of("dialog:lines:manufacture_post_program").expect("the program's pane");
    let shown = crate::scenario::rect_of("dialog:lines:manufacture_post_program:shown").expect("the line marked");
    assert!(pane.contains_rect(shown), "{shown:?} in {pane:?}");
    assert!(h.widget(lines[second - 1]).is_some());
    press(&mut h, "Cancel");
}

#[test]
fn messages_call_operations_by_their_names_and_round_a_length_once() {
    // Operations by their names, as people call them; the engine's words keep the id (for scripts).
    for (said, plain) in [
        ("operation op-3 (Contour 3): after each tab", "Contour 3: after each tab"),
        ("Operation op-12 (Outside (50)): too deep", "Outside (50): too deep"),
        ("first operation op-1 (A): one; then operation op-2 (B): two", "first A: one; then B: two"),
        ("an operation op-x (A): not an id", "an operation op-x (A): not an id"),
        ("operation op-4 (no colon)", "operation op-4 (no colon)"),
        ("no operation here", "no operation here"),
        ("", ""),
    ] {
        assert_eq!(plain_names(said), plain, "{said}");
    }
    assert_eq!(in_units_of("mm", "operation op-3 (Contour 3): after each tab"), "Contour 3: after each tab.");
    // One rounding: a gouge 2.8016 mm deep is 0.1103 in, as Simulate shows it; rounded to 2.80 mm first it would be 0.1102 in.
    let depth = 2.8016;
    let simulate = solidcraft_engine::doc::display_units::format_length(depth, "in", 2);
    let note = format!("The simulation found 1 move(s) that cut into the part, the deepest {depth:.9} mm, in Drill 1.");
    let said = in_units_of("in", &note);
    assert!(simulate.starts_with("0.1103") && said.contains("the deepest 2.8016 mm (0.1103 in)"), "{simulate} / {said}");
    assert_eq!(in_units_of("mm", &note), "The simulation found 1 move(s) that cut into the part, the deepest 2.8016 mm, in Drill 1.");
}

#[test]
fn pocket_finds_and_works_out_beside_the_window() {
    // Decision 0070 of the CAM work. With no wait at all, the form opens and is drawn before its search and its toolpath
    // are worked out: they come in later frames, the same as the engine finds them.
    let mut h = harness();
    pocketed_plate(&mut h);
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    let found = solidcraft_engine::cmd::manufacture_pockets(&h.app.session, "setup-1").unwrap().len();
    assert!(found > 0);
    WAIT_IN_TESTS.with(|wait| wait.set(Some(std::time::Duration::ZERO)));
    ribbon(&mut h, "cam.op.pocket");
    assert_eq!(open(&h), "pocket");
    // The window goes on drawing frames while the work runs, and takes the answers up as they come (half a minute at most).
    let done = |h: &mut Harness| {
        let form = pocket_form(h);
        form.pockets().len() == found && form.worked.working().is_none() && form.worked.get().is_some()
    };
    let mut frames = 0;
    while !done(&mut h) && frames < 30_000 {
        h.frames(1);
        std::thread::sleep(std::time::Duration::from_millis(1));
        frames += 1;
    }
    WAIT_IN_TESTS.with(|wait| wait.set(None));
    assert!(done(&mut h), "{:?} after {frames} frames", pocket_form(&mut h).worked.trouble());
    press(&mut h, "Cancel");
}

#[test]
fn the_viewports_toolpaths_are_worked_out_beside_the_window() {
    // Decision 0070 of the CAM work. A facing's toolpath is 11 lines; with no wait at all, a copy of it made is drawn in a
    // later frame (as many lines as the engine's view has pieces), the window drawing meanwhile.
    let mut h = harness();
    faced(&mut h);
    assert_eq!(scene::counts(&h.app).2, 11);
    WAIT_IN_TESTS.with(|wait| wait.set(Some(std::time::Duration::ZERO)));
    h.app.run("cam.op.duplicate", json!({"id": "op-1"})).unwrap();
    let view = solidcraft_engine::cmd::manufacture_view(&h.app.session, None).unwrap().unwrap();
    let both: usize = view.operations.iter().map(|op| op.pieces.as_ref().map_or(0, Vec::len)).sum();
    assert!(both > 11, "{both}");
    let mut frames = 0;
    while scene::counts(&h.app).2 != both && frames < 30_000 {
        h.frames(1);
        std::thread::sleep(std::time::Duration::from_millis(1));
        frames += 1;
    }
    WAIT_IN_TESTS.with(|wait| wait.set(None));
    assert_eq!(scene::counts(&h.app).2, both, "after {frames} frames");
}

#[test]
fn a_pocket_form_saved_as_the_defaults_is_where_a_new_one_starts() {
    // Decision 0071 of the CAM work. Kept: what was typed and chosen. Not kept: the pockets picked, the tool, its speed and
    // feed. A new form starts from them; an operation edited starts from itself; forgotten, a form starts as before.
    use super::defaults::Started;
    let mut h = harness();
    let dir = std::env::temp_dir().join(format!("solidcraft-ui-defaults-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("cam").join("defaults.json");
    h.app.manufacture_workspace.defaults_file = Some(file.to_string_lossy().to_string());
    pocketed_plate(&mut h);
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.pocket");
    let form = pocket_form(&mut h);
    assert_eq!(form.started, Started::Plain);
    assert!(form.params()["pocket"].get("stepdown").is_none(), "nothing typed: the stepdown follows the tool");
    // Typed: a stepdown of 3 mm, 0.5 mm left on the walls, the other direction, 5000 rev/min; saved.
    (form.stepdown, form.typed_stepdown, form.leave, form.direction, form.rpm, form.typed_rpm) = (3.0, true, 0.5, 1, 5000.0, true);
    let direction = form.params()["pocket"]["direction"].clone();
    h.frames(2);
    press(&mut h, "Save as defaults");
    h.frames(2);
    assert_eq!(open(&h), "pocket", "the form stays open");
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let values = &kept["pocket"]["values"];
    assert_eq!((values["stepdown"].as_f64(), values["leave"].as_f64(), &values["direction"]), (Some(3.0), Some(0.5), &direction));
    for not_kept in ["pockets", "rpm", "feed", "tool", "setup"] {
        assert!(values.get(not_kept).is_none() && kept["pocket"].get(not_kept).is_none(), "{not_kept}: {kept}");
    }
    press(&mut h, "Cancel");
    // A new form starts from them, says so, and the speed follows the tool again.
    ribbon(&mut h, "cam.op.pocket");
    h.frames(3);
    let form = pocket_form(&mut h);
    assert_eq!(form.started, Started::FromDefaults);
    assert_eq!((form.stepdown, form.typed_stepdown, form.leave, form.direction, form.typed_rpm), (3.0, true, 0.5, 1, false));
    assert!(h.widget(&format!("{} · {}", tr("manufacture.defaults_used"), tr("manufacture.defaults_forget"))).is_some());
    // Made with a stepdown of its own, 2 mm.
    pocket_form(&mut h).stepdown = 2.0;
    h.frames(2);
    press(&mut h, "Create");
    // Edited, an operation starts from itself, not from the defaults.
    edit(&mut h.app, &Target::Operation("op-1".into()));
    h.frames(3);
    let form = pocket_form(&mut h);
    assert_eq!((form.started.clone(), form.stepdown), (Started::Plain, 2.0));
    press(&mut h, "Cancel");
    // Forgotten: a new form starts as it did, and the file keeps no pocket defaults.
    ribbon(&mut h, "cam.op.pocket");
    h.step(&json!({"click": {"handle": "dialog:defaults_forget"}})).unwrap();
    h.frames(2);
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert!(kept.get("pocket").is_none(), "{kept}");
    press(&mut h, "Cancel");
    ribbon(&mut h, "cam.op.pocket");
    let form = pocket_form(&mut h);
    assert_eq!((form.started.clone(), form.typed_stepdown), (Started::Plain, false));
    press(&mut h, "Cancel");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_operation_form_saves_its_defaults_and_starts_from_them() {
    // Decision 0071 of the CAM work: each form, saved as its kind's defaults, is kept under its kind, and a new form of the
    // kind says it started from them. Saving is there once the form could make its operation: the plate has a slot, a
    // hole of 16 (for drilling, boring and thread milling) and a sketch over it to engrave.
    let mut h = slotted_plate();
    let dir = std::env::temp_dir().join(format!("solidcraft-ui-every-default-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("defaults.json");
    h.app.manufacture_workspace.defaults_file = Some(file.to_string_lossy().to_string());
    h.app.run("solid.cylinder", json!({"diameter": 16, "height": 30, "base": [30, 50, -5], "operation": "cut", "targets": ["Plate"]})).unwrap();
    h.app.run("sketch.create", json!({"plane": "XY", "offset": 20})).unwrap();
    h.app.run("sketch.line", json!({"points": [[50, 50], [80, 50], [80, 70]]})).unwrap();
    h.app.run("sketch.finish", json!({})).unwrap();
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.frames(2);
    for (kind, diameter) in [("flat_end_mill", 10.0), ("face_mill", 50.0), ("drill", 6.0), ("chamfer_mill", 10.0), ("thread_mill", 4.0)] {
        add_tool(&mut h, kind, diameter);
    }
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    let said = format!("{} · {}", tr("manufacture.defaults_used"), tr("manufacture.defaults_forget"));
    let mut wrong: Vec<String> = Vec::new();
    // Each by its button, or its panel's menu where it has no button of its own.
    let open = |h: &mut Harness, command: &str| match command {
        "cam.op.slot" | "cam.op.engrave" => panel_menu(h, "MILLING", command),
        "cam.op.thread" => panel_menu(h, "DRILLING", command),
        _ => ribbon(h, command),
    };
    for (command, kind) in [
        ("cam.op.face", "face"),
        ("cam.op.contour", "contour"),
        ("cam.op.slot", "slot"),
        ("cam.op.chamfer", "chamfer"),
        ("cam.op.engrave", "engrave"),
        ("cam.op.drill", "drill"),
        ("cam.op.bore", "bore"),
        ("cam.op.thread", "thread"),
    ] {
        open(&mut h, command);
        h.frames(3);
        let plain = h.widget(&said).is_none();
        press(&mut h, "Save as defaults");
        h.frames(2);
        let kept: Value = std::fs::read_to_string(&file).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        press(&mut h, "Cancel");
        open(&mut h, command);
        h.frames(3);
        let from = h.widget(&said).is_some();
        press(&mut h, "Cancel");
        if !(plain && kept[kind]["values"].is_object() && from) {
            wrong.push(format!("{kind}: plain {plain}, kept {}, from them {from}", kept[kind]));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn operations_selected_together_are_changed_together() {
    // Decision 0071 of the CAM work. Three pockets, each with a stepdown of 1 mm; the first two selected in the browser.
    // The first's form, opened, says it changes the other too; a stepdown of 2.5 given there goes to both, each keeping its
    // own pocket; the third is as it was.
    let mut h = harness();
    pocketed_plate(&mut h);
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    let found = h.app.run("cam.setup.pockets", json!({"id": "setup-1"})).unwrap();
    let at: Vec<Value> = found["pockets"].as_array().unwrap().iter().map(|pocket| pocket["at"].clone()).collect();
    assert!(at.len() >= 2, "{found}");
    for pocket in [&at[0], &at[1], &at[0]] {
        h.app.run("cam.op.pocket", json!({"setup": "setup-1", "tool": 1, "pocket": {"pockets": [pocket], "stepdown": 1}})).unwrap();
    }
    h.frames(3);
    h.step(&json!({"click": {"browser": "Pocket 1 (T1)"}})).unwrap();
    h.step(&json!({"click": {"browser": "Pocket 2 (T1)"}, "ctrl": true})).unwrap();
    h.frames(2);
    // A double click on the first, as a person opens it: its first click selects it alone for a moment, and the two are
    // selected again when the second comes.
    h.step(&json!({"click": {"browser": "Pocket 1 (T1)"}, "double": true})).unwrap();
    h.frames(3);
    assert!(crate::manufacture_workspace::operation_selected(&h.app, "op-2"), "both selected still");
    let more = solidcraft_ui_text::format("manufacture.edit_also", &[("count", "1")]);
    assert!(h.widget(&format!("Pocket 1 {more}")).is_some(), "the title says it changes one more");
    let form = pocket_form(&mut h);
    (form.stepdown, form.typed_stepdown) = (2.5, true);
    h.frames(2);
    press(&mut h, tr_label("OK"));
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let ops = data(&mut h)["setups"][0]["operations"].clone();
    let of = |k: usize| (ops[k]["operation"]["pocket"]["stepdown"].as_f64(), ops[k]["operation"]["pocket"]["pockets"].clone());
    assert_eq!(of(0), (Some(2.5), json!([at[0]])));
    assert_eq!(of(1), (Some(2.5), json!([at[1]])), "its own pocket kept");
    assert_eq!(of(2), (Some(1.0), json!([at[0]])), "not selected: as it was");
}

#[test]
fn simulate_shows_how_much_of_the_cutter_is_in_material_at_most() {
    // Decision 0072 of the CAM work. A pocket's first ring cuts the full width of the tool: 180° of its leading half. Its row
    // in Simulate says so, and a click shows that move, as a finding's does.
    let mut h = harness();
    pocketed_plate(&mut h);
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    let found = h.app.run("cam.setup.pockets", json!({"id": "setup-1"})).unwrap();
    let pocket = found["pockets"][0]["at"].clone();
    h.app.run("cam.op.pocket", json!({"setup": "setup-1", "tool": 1, "pocket": {"pockets": [pocket]}})).unwrap();
    ribbon(&mut h, "cam.simulate");
    h.frames(3);
    let form = simulate_form(&mut h);
    let engaged = form.engaged.first().copied().expect("the pocket's engagement");
    assert_eq!(engaged.operation, 0);
    assert!(engaged.degrees > 170.0, "{engaged:?}");
    assert!(crate::scenario::rect_of("dialog:sim_engaged:0").is_some());
    h.step(&json!({"click": {"handle": "dialog:sim_engaged:0"}})).unwrap();
    h.frames(3);
    let form = simulate_form(&mut h);
    assert_eq!((form.picked_engaged, form.mark()), (Some(0), Some(engaged.at)));
    assert_eq!(form.tool().map(|tool| tool.operation), Some(0), "the tool shown in the pocket, at the end of that move");
    press(&mut h, "Close");
}

#[test]
fn the_heights_tab_draws_the_heights_on_the_model() {
    // Decision 0063 of the CAM work: while an operation's form shows its Heights tab, its clearance, its retract, and the
    // highest and the lowest it cuts are planes over its stock, two translucent triangles each.
    let mut h = harness();
    block(&mut h);
    add_tool(&mut h, "face_mill", 50.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.face");
    h.frames(3);
    let before = scene::counts(&h.app).0;
    h.step(&json!({"click": {"handle": "dialog:form_tab:heights"}})).unwrap();
    h.frames(3);
    assert_eq!(scene::counts(&h.app).0, before + 8, "four planes");
    h.step(&json!({"click": {"handle": "dialog:form_tab:tool"}})).unwrap();
    h.frames(3);
    assert_eq!(scene::counts(&h.app).0, before, "none on another tab");
    press(&mut h, "Cancel");
}

/// Select X edge turns the work offset about Z so X runs along the edge clicked (decision 0064). Worked out by hand for
/// the block 60 x 40 x 20: its left top edge (the model's X 0, Z 20) runs along the model's Y, square to X, so X takes the
/// model's +Y (the positive way) with Z kept (+Z); an upright edge runs along Z, and is refused with the reason.
#[test]
fn new_setup_runs_x_along_the_edge_clicked() {
    let mut h = harness();
    block(&mut h);
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.frames(2);
    ribbon(&mut h, "cam.setup.create");
    h.frames(2);
    // Its buttons keep the form to its width (two rows): none goes past the right of its header, as one row of five did.
    // They are in the column of the fields (decision 0085 of the CAM work), each row starting where the origin's Select
    // does, right of the labels. Reset is there once the part has been turned.
    let header = solidcraft_ui_registry::rect_of("dialog:header").unwrap();
    let button = |key: &str| {
        let label = tr(key);
        solidcraft_ui_registry::rect_of(&format!("dialog:button::{label}")).unwrap_or_else(|| panic!("{label}"))
    };
    let column = button("manufacture.origin_select").left();
    assert!(column >= header.left() + solidcraft_theme::Tokens::get().form_label_width, "{column} in the labels' column");
    for key in ["flip", "rotate", "select", "select_x"] {
        let key = format!("manufacture.orientation_{key}");
        let at = button(&key);
        assert!(at.right() <= header.right() + 0.5, "{key}: {at:?} past the header {header:?}");
        assert!(at.left() >= column - 0.5, "{key}: {at:?} left of the fields' column {column}");
    }
    for key in ["flip", "select"] {
        let key = format!("manufacture.orientation_{key}");
        assert!((button(&key).left() - column).abs() <= 0.5, "{key}: its row starts where the fields do");
    }
    assert!(h.widget(tr("manufacture.orientation_reset")).is_none(), "Reset with nothing to reset");
    press(&mut h, tr("manufacture.orientation_flip"));
    assert!(button("manufacture.orientation_reset").right() <= header.right() + 0.5);
    press(&mut h, tr("manufacture.orientation_reset"));
    assert!(setup_form(&mut h).turn.is_model() && h.widget(tr("manufacture.orientation_reset")).is_none());
    press(&mut h, tr("manufacture.orientation_select_x"));
    assert!(setup_form(&mut h).selecting_x && h.widget(tr("manufacture.orientation_selecting_x")).is_some());
    click_model(&mut h, [0.0, 0.0, 10.0]);
    let form = setup_form(&mut h);
    assert_eq!((form.turn, form.selecting_x), (Turn::default(), true));
    assert_eq!(form.not_taken.as_deref(), Some(tr("manufacture.orientation_x_along_z")));
    click_model(&mut h, [0.0, 20.0, 20.0]);
    let form = setup_form(&mut h);
    assert_eq!((form.turn, form.selecting_x), (Turn { z: [0.0, 0.0, 1.0], x: [0.0, 1.0, 0.0] }, false), "{:?}", form.not_taken);
    let words = solidcraft_ui_text::format("manufacture.orientation_turned", &[("z", "+Z"), ("x", "+Y")]);
    assert!(h.widget(&words).is_some(), "{words}");
    // Escape while it waits keeps the orientation as it was.
    press(&mut h, tr("manufacture.orientation_select_x"));
    h.step(&json!({"key": "Escape"})).unwrap();
    h.frames(2);
    assert_eq!((setup_form(&mut h).turn.x, setup_form(&mut h).selecting_x), ([0.0, 1.0, 0.0], false));
    press(&mut h, "Create");
    assert_eq!(data(&mut h)["setups"][0]["wcs"]["orientation"], json!({"kind": "explicit", "z": [0.0, 0.0, 1.0], "x": [0.0, 1.0, 0.0]}));
}

#[test]
fn x_along_an_edge_keeps_its_way_and_is_never_along_z() {
    let model = Turn::default();
    assert_eq!(model.with_x([0.0, -1.0, 0.0]), Some(Turn { z: [0.0, 0.0, 1.0], x: [0.0, 1.0, 0.0] }), "the positive way, square to the X before");
    assert_eq!(model.with_x([-1.0, 0.0, 0.0]), Some(model), "the way it pointed before");
    assert_eq!(model.with_x([0.0, 0.0, -1.0]), None);
    let over = model.flipped();
    assert_eq!(over.with_x([0.0, 1.0, 0.0]).map(|t| t.x), Some([0.0, 1.0, 0.0]));
}

/// Decision 0063: an operation that cuts down to several floors lists each under Bottom, from the top down. Worked out by
/// hand for the plate with a pocket 6 deep and a round one 4 deep, both in one pocket operation: its floors are the
/// part's top less 4 and less 6. One floor lists none (the lowest cut says it).
#[test]
fn the_heights_tab_lists_each_floor_where_there_are_several() {
    let mut h = harness();
    pocketed_plate(&mut h);
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    let found = h.app.run("cam.setup.pockets", json!({"id": "setup-1"})).unwrap();
    let all: Vec<Value> = found["pockets"].as_array().unwrap().iter().map(|p| p["at"].clone()).collect();
    assert_eq!(all.len(), 2, "{found}");
    h.app.run("cam.op.pocket", json!({"setup": "setup-1", "tool": 1, "pocket": {"pockets": all}})).unwrap();
    h.app.manufacture_workspace.dialog = Some(Dialog::Pocket(PocketForm::edit(&h.app, "op-1").unwrap()));
    h.frames(3);
    form_tab(&mut h, "heights");
    h.frames(3);
    let seen = pocket_form(&mut h).worked.get().map(|(_, preview)| super::heights::Seen::of(preview)).unwrap();
    let top = seen.part.0;
    assert_eq!(seen.floors, vec![top - 4.0, top - 6.0]);
    let decimals = h.app.preferences.length_decimals;
    let length = |z: f64| solidcraft_engine::doc::display_units::format_length(z, "mm", decimals);
    let listed = format!("{}, {}", length(top - 4.0), length(top - 6.0));
    assert!(h.widget(&listed).is_some(), "{listed}");
    press(&mut h, "Cancel");
    // One pocket: one floor, none listed.
    h.app.run("cam.op.pocket", json!({"setup": "setup-1", "tool": 1, "pocket": {"pockets": [all[0].clone()]}})).unwrap();
    h.app.manufacture_workspace.dialog = Some(Dialog::Pocket(PocketForm::edit(&h.app, "op-2").unwrap()));
    h.frames(3);
    form_tab(&mut h, "heights");
    h.frames(3);
    let seen = pocket_form(&mut h).worked.get().map(|(_, preview)| super::heights::Seen::of(preview)).unwrap();
    assert!(seen.floors.is_empty(), "{:?}", seen.floors);
    assert!(h.widget(tr("manufacture.height_floors").trim()).is_none());
    press(&mut h, "Cancel");
}

/// The widths of the number boxes the last frame drew: their accessibility nodes (a number box is a spin button).
fn number_box_widths(h: &Harness) -> Vec<f64> {
    let Some(tree) = h.output.accesskit_update.as_ref() else { return Vec::new() };
    tree.nodes.iter().filter(|(_, n)| n.role() == egui::accesskit::Role::SpinButton).filter_map(|(_, n)| n.bounds()).map(|b| b.width()).collect()
}

#[test]
fn every_number_box_of_a_form_is_one_width() {
    // The layout's follow-up (decision 0065 of the CAM work): a form's number boxes are one width, whatever they hold, on
    // every tab, wide enough for "100.00 in/min". In inches the speed, the feed and the feed a tooth ("0.001969 in") are
    // of different lengths, and so are the passes' lengths.
    let mut h = harness();
    pocketed_plate(&mut h);
    h.app.run("document.units", json!({"units": "in"})).unwrap();
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    ribbon(&mut h, "cam.op.pocket");
    h.frames(3);
    let mut widths = Vec::new();
    for tab in ["tool", "passes", "heights"] {
        form_tab(&mut h, tab);
        h.frames(2);
        let these = number_box_widths(&h);
        assert!(these.len() >= 3, "{tab}: {these:?}");
        widths.extend(these);
    }
    let least = f64::from(solidcraft_theme::Tokens::get().control_height * super::form_tabs::NUMBER_BOX);
    let first = widths[0];
    assert!(widths.iter().all(|w| (w - first).abs() <= 0.5) && first >= least - 0.5, "{widths:?}, at least {least}");
    press(&mut h, "Cancel");
}

#[test]
fn new_setup_has_three_tabs_and_post_its_rows_in_named_groups() {
    // New Setup in three tabs (decision 0085 of the CAM work; the owner, 2026-12-09: "buttons and fields everywhere"): the
    // machine, bodies, origin and orientation; the stock; the program's name, work offset and heights. It opens on the
    // first, whose rows are all a new setup usually needs. Post Process in named groups (decision 0065): the program, its
    // options and the post files.
    let mut h = harness();
    block(&mut h);
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.frames(2);
    ribbon(&mut h, "cam.setup.create");
    h.frames(2);
    let tabs = [
        ("setup", ["manufacture.setup_machine", "manufacture.setup_origin", "manufacture.setup_orientation"]),
        ("stock", ["manufacture.setup_stock_side", "manufacture.setup_stock_top", "manufacture.setup_stock_size"]),
        ("program", ["manufacture.setup_work_offset", "manufacture.setup_clearance", "manufacture.setup_retract"]),
    ];
    assert_eq!(setup_form(&mut h).tab, super::form_tabs::SetupTab::Setup);
    for (tab, rows) in tabs {
        form_tab(&mut h, tab);
        for (other, theirs) in tabs {
            for key in theirs {
                assert_eq!(h.widget(tr(key)).is_some(), other == tab, "{key} with the {tab} tab open");
            }
        }
        assert!(rows.iter().all(|key| h.widget(tr(*key)).is_some()));
    }
    // What the form is waiting for is said whichever tab is open: a pick begun on the first, with the last open.
    form_tab(&mut h, "setup");
    press(&mut h, tr("manufacture.origin_select"));
    form_tab(&mut h, "program");
    assert!(setup_form(&mut h).selecting && h.widget(tr("manufacture.origin_selecting")).is_some());
    setup_form(&mut h).selecting = false;
    press(&mut h, "Create");
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.op.face", json!({"setup": "setup-1", "tool": 1})).unwrap();
    ribbon(&mut h, "cam.post");
    h.frames(3);
    for group in ["program", "options", "post_files"] {
        let heading = tr(&format!("manufacture.group_{group}")).to_string();
        assert!(h.widget(&heading).is_some(), "{heading}");
    }
    press(&mut h, "Cancel");
}

#[test]
fn the_empty_browser_has_the_button_that_makes_a_setup() {
    // UX.md section 4: an empty browser says what to do first, with the button that does it. Pressed, it opens New Setup, as
    // the ribbon's does; with a setup, it is gone.
    let mut h = harness();
    block(&mut h);
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.frames(3);
    assert!(h.widget(tr("manufacture.browser_empty")).is_some());
    // The browser's own, under its words: the lower of the two (the ribbon over the browser has one of the same name).
    let both = h.widgets(tr("cmd.cam_setup_create"));
    assert_eq!(both.len(), 2);
    let button = both.into_iter().max_by(|a, b| a[1].total_cmp(&b[1])).unwrap();
    let ribbon = solidcraft_ui_registry::handle_at("toolbar:cam.setup.create").unwrap();
    assert!((f64::from(ribbon.x) - button[0]).abs() + (f64::from(ribbon.y) - button[1]).abs() > 10.0, "{button:?} is the ribbon's");
    h.step(&json!({"click": button})).unwrap();
    h.frames(3);
    assert_eq!(open(&h), "setup");
    press(&mut h, "Create");
    h.frames(3);
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    assert!(h.widget(tr("manufacture.browser_empty")).is_none());
}

#[test]
fn simulate_and_post_take_the_operations_selected_in_the_browser() {
    // Decision 0074 of the CAM work. A face and a pocket in one setup, the pocket selected. From the ribbon, Simulate cuts
    // every operation, as before, and offers the one selected; from the pocket's menu, it cuts the pocket alone, from the raw
    // stock, and says so. Post from the face's menu (it not selected) posts the face alone, with the engine's warning that
    // the program has 1 of the setup's 2 operations.
    let mut h = harness();
    pocketed_plate(&mut h);
    add_tool(&mut h, "flat_end_mill", 10.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    h.app.run("cam.op.face", json!({"setup": "setup-1", "tool": 1})).unwrap();
    let found = h.app.run("cam.setup.pockets", json!({"id": "setup-1"})).unwrap();
    h.app.run("cam.op.pocket", json!({"setup": "setup-1", "tool": 1, "pocket": {"pockets": [found["pockets"][0]["at"].clone()]}})).unwrap();
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    crate::manufacture_workspace::select_operations(&mut h.app, ["op-2".to_string()]);
    h.frames(3);
    let cut = |h: &mut Harness| -> Vec<String> {
        simulate_form(h).worked.get().map(|(_, done)| done.0.operations.iter().map(|op| op.id.clone()).collect()).unwrap_or_default()
    };
    let note = solidcraft_ui_text::format("manufacture.selection_from_raw", &[("count", "1"), ("all", "2")]);
    ribbon(&mut h, "cam.simulate");
    h.frames(3);
    assert_eq!(simulate_form(&mut h).chosen.as_ref().map(|c| (c.ids.clone(), c.take)), Some((vec!["op-2".to_string()], 1)));
    assert_eq!(cut(&mut h), ["op-1", "op-2"]);
    assert!(h.widget(tr("manufacture.selection_operations")).is_some() && h.widget(&note).is_none());
    press(&mut h, "Close");
    h.frames(2);
    row_menu(&mut h, "Pocket 2 (T1)", "cam.simulate");
    h.frames(4);
    assert_eq!(cut(&mut h), ["op-2"]);
    assert!(h.widget(&note).is_some(), "{note}");
    press(&mut h, "Close");
    // From the face's menu: the face alone (it is selected for it), and the program says it has 1 of the 2.
    h.frames(2);
    row_menu(&mut h, "Face 1 (T1)", "cam.post");
    h.frames(4);
    assert_eq!(open(&h), "post");
    assert!(crate::manufacture_workspace::operation_selected(&h.app, "op-1") && !crate::manufacture_workspace::operation_selected(&h.app, "op-2"));
    assert_eq!(post_form(&mut h).params()["operations"], json!(["op-1"]));
    let warnings = post_form(&mut h).worked.get().map(|(_, program)| program.warnings.join(" ")).unwrap_or_default();
    assert!(warnings.contains("this program has 1 of the setup's 2 operations"), "{warnings}");
    press(&mut h, "Cancel");
}

#[test]
fn simulate_steps_a_move_at_a_time_and_play_stops_where_something_is_found() {
    // Decision 0075 of the CAM work. Three drills of a hole each into the block where it has no holes: each a cut into the
    // part. Played from the start, it stops at the end of the first's move, that finding shown as a click on it shows it;
    // played again, at the second's. With the stop off it plays to the end. A move back from the end and on again is the
    // end; from the start, a move on and back again is the start.
    let mut h = harness();
    block(&mut h);
    add_tool(&mut h, "drill", 6.0);
    h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
    let drill =
        |holes: Value| json!({"holes": holes, "depth": 5, "depth_to": "tip", "cycle": {"type": "drill", "dwell": 0}, "rpm": 1000, "feed": 100});
    for x in [10, 20, 30] {
        h.app.run("cam.op.drill", json!({"setup": "setup-1", "tool": 1, "drill": drill(json!([[x, 10]]))})).unwrap();
    }
    ribbon(&mut h, "cam.simulate");
    h.frames(3);
    assert!(simulate_form(&mut h).stop_at_findings && h.widget(tr("manufacture.sim_stop_at_findings")).is_some());
    let play_until_stopped = |h: &mut Harness| {
        press(h, "Play");
        let mut frames = 0;
        while simulate_form(h).playing && frames < 2_000 {
            h.frames(1);
            frames += 1;
        }
        assert!(!simulate_form(h).playing, "still playing after {frames} frames");
    };
    for i in 0..2 {
        play_until_stopped(&mut h);
        let stopped = simulate_form(&mut h).along;
        assert_eq!(simulate_form(&mut h).picked, Some(i), "stopped at {stopped:?}");
        // Where a click on that finding shows it.
        simulate_form(&mut h).go_to(i);
        assert_eq!(simulate_form(&mut h).along, stopped, "finding {i}");
    }
    simulate_form(&mut h).stop_at_findings = false;
    play_until_stopped(&mut h);
    assert_eq!((simulate_form(&mut h).along, simulate_form(&mut h).picked), (None, None), "played to the end");
    // A move back from the end, and on again.
    press(&mut h, tr("manufacture.sim_back_a_move"));
    let back = simulate_form(&mut h).along;
    assert!(back.is_some_and(|along| along > 0.0 && along < simulate_form(&mut h).length()), "{back:?}");
    press(&mut h, tr("manufacture.sim_on_a_move"));
    assert_eq!(simulate_form(&mut h).along, None);
    // From the start, a move on and back again.
    simulate_form(&mut h).along = Some(0.0);
    h.frames(2);
    press(&mut h, tr("manufacture.sim_on_a_move"));
    let on = simulate_form(&mut h).along;
    assert!(on.is_some_and(|along| along > 0.0), "{on:?}");
    press(&mut h, tr("manufacture.sim_back_a_move"));
    assert_eq!(simulate_form(&mut h).along, Some(0.0));
    press(&mut h, "Close");
}

#[test]
fn new_setup_on_a_lathe_takes_a_bar_with_its_origin_on_the_axis() {
    // Decision 0076 of the CAM work. A shaft 40 across and 50 long along the model's Z. New Setup on the ST-10 shows the bar's
    // rows and the spindle's axis, not Rotate 90°; it would make a bar 1 mm over on the radius and on the face and 10 past
    // the back, Ø 42 × 61 mm, the origin on the axis at the part's front face; it draws the bar round (48 pieces, each two
    // triangles of its side and one of each end); and it makes a turning setup. Back on a mill, the vise's rows again.
    let mut h = harness();
    h.app.run("solid.cylinder", json!({"diameter": 40, "height": 50, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"})).unwrap();
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.frames(2);
    ribbon(&mut h, "cam.setup.create");
    let st10 = solidcraft_engine::cmd::BUILTIN_MACHINES.iter().position(|m| m.id == "haas_st10").unwrap();
    setup_form(&mut h).machine = st10;
    h.frames(3);
    assert!(setup_form(&mut h).lathe());
    assert!(h.widget(tr("manufacture.setup_spindle_axis")).is_some() && h.widget(tr("manufacture.orientation_rotate")).is_none());
    form_tab(&mut h, "stock");
    for key in ["manufacture.setup_bar_radial", "manufacture.setup_bar_face", "manufacture.setup_bar_back"] {
        assert!(h.widget(tr(key)).is_some(), "{key}");
    }
    assert!(h.widget(tr("manufacture.setup_stock_side")).is_none());
    let params = setup_form(&mut h).params();
    assert_eq!(params["stock"], json!({"kind": "relative_cylinder", "radial": 1.0, "z_min": 10.0, "z_max": 1.0}));
    assert_eq!(params["wcs"]["origin"], json!({"kind": "model_box", "anchor": {"x": "center", "y": "center", "z": "max"}}));
    assert!(h.widget("Ø 42.00 × 61.00 mm").is_some(), "the bar's size");
    assert_eq!(scene::counts(&h.app).0, 48 * 4, "the bar drawn round");
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    assert_eq!(data(&mut h)["setups"][0]["kind"], json!("turning"));
    // A new setup on a mill again: the vise's rows.
    ribbon(&mut h, "cam.setup.create");
    setup_form(&mut h).machine = 0;
    h.frames(3);
    form_tab(&mut h, "stock");
    assert!(!setup_form(&mut h).lathe() && h.widget(tr("manufacture.setup_stock_side")).is_some());
    assert_eq!(setup_form(&mut h).params()["stock"]["kind"], json!("relative_box"));
    press(&mut h, "Cancel");
}

#[test]
fn add_tool_on_a_lathe_builds_an_insert_in_its_holder_and_draws_it() {
    // Decision 0077 of the CAM work. On a turning setup Add Tool builds a lathe's tool: a CNMG 432 in a 95° holder to start,
    // its ISO code, trailing edge angle (180 − 95 − 80 = 5°) and tip direction (3) said under its fields, and the tool drawn
    // beside them. A DNMG 150608 typed fills the shape, thickness and nose; Create keeps a lathe's tool, which no milling
    // form offers. Every preset makes a tool. The Type list goes to the milling form and back.
    let mut h = harness();
    h.app.run("solid.cylinder", json!({"diameter": 40, "height": 50, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"})).unwrap();
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.app.run("cam.setup.create", json!({"machine": "haas_st10"})).unwrap();
    h.frames(2);
    ribbon(&mut h, "cam.tool.create");
    assert_eq!(open(&h), "turning_tool");
    h.frames(3);
    for key in ["manufacture.group_insert", "manufacture.insert_inscribed", "manufacture.insert_nose_radius", "manufacture.group_holder"] {
        assert!(h.widget(tr(key)).is_some(), "{key}");
    }
    assert!(h.widget("CNMG 120408 / CNMG 432").is_some() && h.widget("5.0°").is_some(), "its code and trailing angle");
    assert!(h.step(&json!({"move": {"handle": "manufacture:tool:picture"}})).is_ok(), "the tool drawn");
    type_by_digits(&mut h, "manufacture.insert_code", "DNMG 150608", 0);
    let form = turning_tool_form(&mut h);
    let tool = form.tool().expect("a DNMG in a 95° holder is a tool");
    let insert = tool.insert.unwrap();
    assert_eq!(insert.shape, solidcraft_engine::cmd::InsertShape::D);
    assert!((insert.thickness - 6.35).abs() < 1e-9 && (insert.nose_radius - 0.8).abs() < 1e-9 && (insert.inscribed - 12.7).abs() < 1e-9);
    // 180 − 95 − 55: 30° behind the corner.
    assert!(tool.trailing_edge_angle().is_some_and(|t| (t - 30.0).abs() < 1e-9));
    h.frames(3);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let kept = data(&mut h)["tools"][0].clone();
    assert_eq!((kept["kind"].clone(), kept["turning"]["insert"]["shape"].clone()), (json!("turning"), json!("D")));
    assert!(solidcraft_engine::cmd::manufacture_tools(&h.app.session.doc, "face").is_empty(), "no milling operation offers it");
    // Each preset makes a tool; the milling form from the Type list, and back.
    ribbon(&mut h, "cam.tool.create");
    let made = turning_tool_form(&mut h).presets_made();
    assert!(made.iter().all(Option::is_some), "{made:?}");
    turning_tool_form(&mut h).to_milling = true;
    h.frames(2);
    assert_eq!(open(&h), "tool");
    tool_form(&mut h).to_lathe = true;
    h.frames(2);
    assert_eq!(open(&h), "turning_tool");
    press(&mut h, "Cancel");
}

#[test]
fn face_on_a_turning_setup_faces_the_bar_with_a_lathe_tool_made_from_its_form() {
    // Decision 0078 of the CAM work. A shaft Ø 40 on the ST-10. Face on its turning setup is Face on a lathe: with no lathe
    // tool it says so, and New Tool opens the lathe's Add Tool, whose tool comes back picked. The facing is worked out as it
    // is set: two passes (the rough and the finish), the speed and feed from the tool's preset (200 m/min, 0.25 mm a
    // revolution) under 3000 rev/min, a nose radius past the axis. Create makes it, drawn in the browser with Face's icon.
    // Contour there is for a milling setup, and says so.
    let mut h = harness();
    h.app.run("solid.cylinder", json!({"diameter": 40, "height": 50, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"})).unwrap();
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.app.preferences.manufacture_units = "mm".into();
    h.app.run("cam.setup.create", json!({"machine": "haas_st10"})).unwrap();
    h.frames(2);
    ribbon(&mut h, "cam.op.face");
    assert_eq!(open(&h), "turn_face");
    assert!(h.widget(tr("manufacture.no_tool_for_turn_face")).is_some());
    press(&mut h, tr("manufacture.new_tool"));
    assert_eq!(open(&h), "turning_tool");
    press(&mut h, "Create");
    assert_eq!(open(&h), "turn_face", "{:?}", h.app.status);
    h.frames(3);
    let form = turn_face_form(&mut h);
    assert!(form.missing().is_none());
    assert_eq!((form.top_speed, form.surface_speed, form.feed_per_rev), (3000.0, 200.0, 0.25));
    assert!((form.past_centre - 25.4 / 32.0).abs() < 1e-9, "{}", form.past_centre);
    assert!(h.widget("2").is_some(), "two passes");
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let op = data(&mut h)["setups"][0]["operations"][0].clone();
    assert_eq!((op["operation"]["kind"].clone(), op["tool"].clone()), (json!("turn_face"), json!(1)));
    let made = h.app.run("cam.op.toolpath", json!({"id": "op-1"})).unwrap();
    assert_eq!(made["numbers"]["passes"].as_array().map(Vec::len), Some(2));
    // A milling operation on the turning setup: said, no form.
    ribbon(&mut h, "cam.op.contour");
    assert_eq!(open(&h), "none");
    assert!(h.app.status.as_ref().is_some_and(|s| s.0.contains(tr("manufacture.turning_setup_no_milling"))), "{:?}", h.app.status);
}

#[test]
fn rough_and_finish_on_a_lathe_come_from_the_turning_panel_and_follow_the_part() {
    // Decision 0079 of the CAM work. A shaft Ø 25 for 20 mm at the front and Ø 40 for 30 behind, on the ST-10; T1 a CNMG in
    // a 95° holder. Rough from the Turning panel: five passes, at 2 mm a side to the small diameter and its 0.2, from the
    // model's own profile; Create. Finish from the panel: its theoretical finish said (0.25 mm a revolution on a 1/32 in nose:
    // 9.8 µm), and Create. Both kept as the lathe's operations they are.
    let mut h = harness();
    h.app.run("solid.cylinder", json!({"diameter": 40, "height": 30, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"})).unwrap();
    h.app
        .run("solid.cylinder", json!({"diameter": 25, "height": 20, "base": [0, 0, 30], "axis": "Z", "operation": "join", "targets": ["Shaft"]}))
        .unwrap();
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.app.preferences.manufacture_units = "mm".into();
    h.app.run("cam.setup.create", json!({"machine": "haas_st10"})).unwrap();
    let zeros = json!({"diameter": 0.0, "corner_radius": 0.0, "flute_length": 0.0, "shoulder_length": 0.0, "overall_length": 0.0,
                       "shank_diameter": 0.0, "tip_angle": 0.0, "tip_diameter": 0.0, "thread_pitch": 0.0});
    h.app
        .run(
            "cam.tool.create",
            json!({"tool": {
        "number": 1, "name": "CNMG 120408 · L 95°", "kind": "turning", "geometry": zeros, "flutes": 1,
        "holder": {"stick_out": 0.0, "segments": []}, "length_offset": 1, "diameter_offset": 1, "coolant": "flood",
        "cutting_data": [{"material": "any", "surface_speed": 200.0, "chip_load": 0.25, "plunge_factor": 0.5, "ramp_factor": 0.5}],
        "overrides": {"rpm": null, "feed": null},
        "turning": {"kind": "insert", "side": "outside", "hand": "right",
                    "insert": {"shape": "C", "inscribed": 12.7, "thickness": 4.7625, "nose_radius": 0.79375, "clearance": 0.0},
                    "holder": {"cutting_edge_angle": 95.0, "shank_width": 20.0, "shank_height": 20.0, "length": 125.0, "overhang": 5.0}}}}),
        )
        .unwrap();
    h.frames(2);
    ribbon(&mut h, "cam.op.turn_rough");
    assert_eq!(open(&h), "turn_profile");
    h.frames(3);
    let form = turn_profile_form(&mut h);
    assert!(form.rough && form.missing().is_none());
    assert_eq!((form.depth, form.leave_x, form.leave_z), (2.0, 0.2, 0.1));
    assert!((form.stop_z + 50.0).abs() < 1e-9, "the part's back: {}", form.stop_z);
    assert!(h.widget("5").is_some(), "five passes");
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    ribbon(&mut h, "cam.op.turn_finish");
    h.frames(3);
    assert!(!turn_profile_form(&mut h).rough);
    assert!(h.widget("9.8 µm Rt").is_some(), "the theoretical finish");
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let ops = data(&mut h)["setups"][0]["operations"].clone();
    let kinds: Vec<&str> = ops.as_array().unwrap().iter().filter_map(|o| o["operation"]["kind"].as_str()).collect();
    assert_eq!(kinds, ["turn_rough", "turn_finish"]);
}

#[test]
fn groove_and_part_off_on_a_lathe_come_from_the_turning_panels_menu() {
    // Decision 0081 of the CAM work. The stepped shaft with a groove 5 wide and 3 deep in its Ø 40, on the ST-10; T7 a 3 mm
    // blade reaching 25. Groove from the Turning panel's menu: two plunges, Create. Part-off from the same menu: one plunge,
    // a chamfer typed, Create. Both kept as the lathe's operations they are, the chamfer with Part-off.
    let mut h = harness();
    h.app.run("solid.cylinder", json!({"diameter": 40, "height": 30, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"})).unwrap();
    h.app
        .run("solid.cylinder", json!({"diameter": 25, "height": 20, "base": [0, 0, 30], "axis": "Z", "operation": "join", "targets": ["Shaft"]}))
        .unwrap();
    h.app.run("solid.cylinder", json!({"diameter": 50, "height": 5, "base": [0, 0, 15], "axis": "Z", "body_name": "Ring"})).unwrap();
    h.app
        .run("solid.cylinder", json!({"diameter": 34, "height": 5, "base": [0, 0, 15], "axis": "Z", "operation": "cut", "targets": ["Ring"]}))
        .unwrap();
    h.app.run("solid.combine", json!({"operation": "cut", "target": "Shaft", "tools": ["Ring"]})).unwrap();
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.app.preferences.manufacture_units = "mm".into();
    h.app.run("cam.setup.create", json!({"machine": "haas_st10"})).unwrap();
    let zeros = json!({"diameter": 0.0, "corner_radius": 0.0, "flute_length": 0.0, "shoulder_length": 0.0, "overall_length": 0.0,
                       "shank_diameter": 0.0, "tip_angle": 0.0, "tip_diameter": 0.0, "thread_pitch": 0.0});
    h.app
        .run(
            "cam.tool.create",
            json!({"tool": {
        "number": 7, "name": "Groove 3 mm", "kind": "turning", "geometry": zeros, "flutes": 1,
        "holder": {"stick_out": 0.0, "segments": []}, "length_offset": 7, "diameter_offset": 7, "coolant": "flood",
        "cutting_data": [{"material": "any", "surface_speed": 120.0, "chip_load": 0.08, "plunge_factor": 1.0, "ramp_factor": 1.0}],
        "overrides": {"rpm": null, "feed": null},
        "turning": {"kind": "groove", "side": "outside", "hand": "right",
                    "blade": {"width": 3.0, "depth": 25.0, "corner_radius": 0.2},
                    "holder": {"cutting_edge_angle": 90.0, "shank_width": 20.0, "shank_height": 20.0, "length": 125.0, "overhang": 0.0}}}}),
        )
        .unwrap();
    h.frames(2);
    panel_menu(&mut h, "TURNING", "cam.op.turn_groove");
    assert_eq!(open(&h), "turn_groove");
    h.frames(3);
    let form = turn_groove_form(&mut h);
    assert!(!form.part_off && form.missing().is_none(), "{:?}", form.missing());
    assert!(h.widget("2").is_some(), "two plunges");
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    panel_menu(&mut h, "TURNING", "cam.op.turn_part_off");
    h.frames(3);
    let form = turn_groove_form(&mut h);
    assert!(form.part_off);
    form.chamfer = 0.5;
    h.frames(3);
    assert!(h.widget("1").is_some(), "one plunge");
    // Its warning (listed under every tab) is its own, that the part comes off the bar, not a milling cut's that nothing
    // holds the part.
    assert!(h.widget(tr("manufacture.contour_loose")).is_none(), "the milling words for a lathe's part-off");
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let ops = data(&mut h)["setups"][0]["operations"].clone();
    let kinds: Vec<&str> = ops.as_array().unwrap().iter().filter_map(|o| o["operation"]["kind"].as_str()).collect();
    assert_eq!(kinds, ["turn_groove", "turn_part_off"]);
    assert_eq!(ops[1]["operation"]["turn_part_off"]["chamfer"], json!(0.5), "{ops}");
}

#[test]
fn thread_on_a_lathe_comes_from_the_turning_panels_menu_and_takes_the_models_thread() {
    // Decision 0082 of the CAM work. An M10 thread 15 long on the front Ø 10 of a stepped shaft on the ST-10; T9 a 60° thread
    // insert. Thread from the Turning panel's menu: the model's thread picked, 8 passes to the minor diameter 8.160; Create,
    // kept with the model's thread by its feature.
    let mut h = harness();
    h.app.run("solid.cylinder", json!({"diameter": 20, "height": 30, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"})).unwrap();
    h.app
        .run("solid.cylinder", json!({"diameter": 10, "height": 20, "base": [0, 0, 30], "axis": "Z", "operation": "join", "targets": ["Shaft"]}))
        .unwrap();
    h.app.run("solid.thread", json!({"face": [5, 0, 45], "designation": "M10", "length": 15})).unwrap();
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.app.preferences.manufacture_units = "mm".into();
    h.app.run("cam.setup.create", json!({"machine": "haas_st10"})).unwrap();
    let zeros = json!({"diameter": 0.0, "corner_radius": 0.0, "flute_length": 0.0, "shoulder_length": 0.0, "overall_length": 0.0,
                       "shank_diameter": 0.0, "tip_angle": 0.0, "tip_diameter": 0.0, "thread_pitch": 0.0});
    h.app
        .run(
            "cam.tool.create",
            json!({"tool": {
        "number": 9, "name": "Thread 60°", "kind": "turning", "geometry": zeros, "flutes": 1,
        "holder": {"stick_out": 0.0, "segments": []}, "length_offset": 9, "diameter_offset": 9, "coolant": "flood",
        "cutting_data": [{"material": "any", "surface_speed": 120.0, "chip_load": 0.1, "plunge_factor": 1.0, "ramp_factor": 1.0}],
        "overrides": {"rpm": null, "feed": null},
        "turning": {"kind": "thread", "side": "outside", "hand": "right",
                    "thread": {"angle": 60.0, "nose_radius": 0.1, "min_pitch": 0.5, "max_pitch": 3.0},
                    "holder": {"cutting_edge_angle": 90.0, "shank_width": 20.0, "shank_height": 20.0, "length": 125.0, "overhang": 5.0}}}}),
        )
        .unwrap();
    h.frames(2);
    panel_menu(&mut h, "TURNING", "cam.op.turn_thread");
    assert_eq!(open(&h), "turn_thread");
    h.frames(3);
    let form = turn_thread_form(&mut h);
    assert!(form.missing().is_none() && form.thread == 0, "the model's thread");
    assert!(h.widget("8").is_some(), "eight passes");
    assert!(h.widget("8.160 mm").is_some(), "the minor diameter");
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let ops = data(&mut h)["setups"][0]["operations"].clone();
    assert_eq!(ops[0]["operation"]["kind"], json!("turn_thread"), "{ops}");
    assert!(ops[0]["operation"]["turn_thread"]["feature"].is_u64(), "{ops}");
}

#[test]
fn drill_on_a_lathe_comes_from_the_turning_panels_menu_and_drills_the_models_hole() {
    // Decision 0083 of the CAM work. The stepped shaft with a Ø 10 hole 20 deep on its axis, on the ST-10; T3 a Ø 10 drill.
    // Drill from the Turning panel's menu: to the model's hole, its tip at Z -20; Create, kept without a Z of its own.
    let mut h = harness();
    h.app.run("solid.cylinder", json!({"diameter": 40, "height": 30, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"})).unwrap();
    h.app
        .run("solid.cylinder", json!({"diameter": 25, "height": 20, "base": [0, 0, 30], "axis": "Z", "operation": "join", "targets": ["Shaft"]}))
        .unwrap();
    h.app
        .run("solid.cylinder", json!({"diameter": 10, "height": 20, "base": [0, 0, 30], "axis": "Z", "operation": "cut", "targets": ["Shaft"]}))
        .unwrap();
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.app.preferences.manufacture_units = "mm".into();
    h.app.run("cam.setup.create", json!({"machine": "haas_st10"})).unwrap();
    h.app
        .run(
            "cam.tool.create",
            json!({"tool": {
        "number": 3, "name": "10 mm drill", "kind": "drill",
        "geometry": {"diameter": 10.0, "corner_radius": 0.0, "flute_length": 40.0, "shoulder_length": 0.0, "overall_length": 90.0,
                     "shank_diameter": 10.0, "tip_angle": 118f64.to_radians(), "tip_diameter": 0.0, "thread_pitch": 0.0},
        "flutes": 2, "holder": {"stick_out": 50.0, "segments": []}, "length_offset": 3, "diameter_offset": 3, "coolant": "flood",
        "cutting_data": [{"material": "any", "surface_speed": 80.0, "chip_load": 0.1, "plunge_factor": 0.5, "ramp_factor": 0.5}],
        "overrides": {"rpm": null, "feed": null}}}),
        )
        .unwrap();
    h.frames(2);
    panel_menu(&mut h, "TURNING", "cam.op.turn_drill");
    assert_eq!(open(&h), "turn_drill");
    h.frames(3);
    let form = turn_drill_form(&mut h);
    assert!(form.missing().is_none() && form.to_hole, "to the model's hole");
    assert!((form.tip_z + 20.0).abs() < 1e-6, "its tip at the hole's bottom: {}", form.tip_z);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let ops = data(&mut h)["setups"][0]["operations"].clone();
    assert_eq!(ops[0]["operation"]["kind"], json!("turn_drill"), "{ops}");
    assert!(ops[0]["operation"]["turn_drill"]["tip_z"].is_null(), "{ops}");
}

#[test]
fn bore_on_a_lathe_comes_from_the_turning_panels_menu_and_starts_in_the_drilled_hole() {
    // Decision 0083 of the CAM work. The stepped shaft with a Ø 16 hole 20 deep, drilled Ø 10 (T3); T6 a Ø 8 boring bar.
    // Bore from the Turning panel's menu: it starts in the drilled hole, 3 passes; Create, kept without a start of its own.
    let mut h = harness();
    h.app.run("solid.cylinder", json!({"diameter": 40, "height": 30, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"})).unwrap();
    h.app
        .run("solid.cylinder", json!({"diameter": 25, "height": 20, "base": [0, 0, 30], "axis": "Z", "operation": "join", "targets": ["Shaft"]}))
        .unwrap();
    h.app
        .run("solid.cylinder", json!({"diameter": 16, "height": 20, "base": [0, 0, 30], "axis": "Z", "operation": "cut", "targets": ["Shaft"]}))
        .unwrap();
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.app.preferences.manufacture_units = "mm".into();
    h.app.run("cam.setup.create", json!({"machine": "haas_st10"})).unwrap();
    let zeros = json!({"diameter": 0.0, "corner_radius": 0.0, "flute_length": 0.0, "shoulder_length": 0.0, "overall_length": 0.0,
                       "shank_diameter": 0.0, "tip_angle": 0.0, "tip_diameter": 0.0, "thread_pitch": 0.0});
    h.app
        .run(
            "cam.tool.create",
            json!({"tool": {
        "number": 3, "name": "10 mm drill", "kind": "drill",
        "geometry": {"diameter": 10.0, "corner_radius": 0.0, "flute_length": 40.0, "shoulder_length": 0.0, "overall_length": 90.0,
                     "shank_diameter": 10.0, "tip_angle": 118f64.to_radians(), "tip_diameter": 0.0, "thread_pitch": 0.0},
        "flutes": 2, "holder": {"stick_out": 50.0, "segments": []}, "length_offset": 3, "diameter_offset": 3, "coolant": "flood",
        "cutting_data": [{"material": "any", "surface_speed": 80.0, "chip_load": 0.1, "plunge_factor": 0.5, "ramp_factor": 0.5}],
        "overrides": {"rpm": null, "feed": null}}}),
        )
        .unwrap();
    h.app
        .run(
            "cam.tool.create",
            json!({"tool": {
        "number": 6, "name": "Boring bar Ø 8", "kind": "turning", "geometry": zeros, "flutes": 1,
        "holder": {"stick_out": 0.0, "segments": []}, "length_offset": 6, "diameter_offset": 6, "coolant": "flood",
        "cutting_data": [{"material": "any", "surface_speed": 150.0, "chip_load": 0.1, "plunge_factor": 1.0, "ramp_factor": 1.0}],
        "overrides": {"rpm": null, "feed": null},
        "turning": {"kind": "insert", "side": "inside", "hand": "right",
                    "insert": {"shape": "C", "inscribed": 6.35, "thickness": 2.38, "nose_radius": 0.4, "clearance": 7.0},
                    "holder": {"cutting_edge_angle": 95.0, "shank_width": 8.0, "shank_height": 8.0, "length": 150.0, "overhang": 5.0}}}}),
        )
        .unwrap();
    h.app.run("cam.op.turn_drill", json!({"setup": "setup-1", "tool": 3})).unwrap();
    h.frames(2);
    panel_menu(&mut h, "TURNING", "cam.op.turn_bore");
    assert_eq!(open(&h), "turn_bore");
    h.frames(3);
    let form = turn_bore_form(&mut h);
    assert!(form.missing().is_none() && form.from_drills, "from the drilled hole");
    assert!((form.start_diameter - 10.0).abs() < 1e-9, "the drilled hole: {}", form.start_diameter);
    assert!(h.widget("3").is_some(), "three passes");
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let ops = data(&mut h)["setups"][0]["operations"].clone();
    assert_eq!(ops[1]["operation"]["kind"], json!("turn_bore"), "{ops}");
    assert!(ops[1]["operation"]["turn_bore"]["start_diameter"].is_null(), "{ops}");
}

#[test]
fn rough_3d_and_waterline_come_from_their_panel_and_work_level_by_level() {
    // Decision 0084 of the CAM work. A block 100 x 80 x 10 with a Ø 40 boss 10 tall, in the vise setup; T2 a 10 mm end mill.
    // 3D Rough from the 3D panel: its levels worked out and said; Create, kept as the 3D roughing it is.
    let mut h = harness();
    h.app.run("solid.box", json!({"length": 100, "width": 80, "height": 10, "corner": [0, 0, 0], "body_name": "Block"})).unwrap();
    h.app
        .run("solid.cylinder", json!({"diameter": 40, "height": 10, "base": [50, 40, 10], "axis": "Z", "operation": "join", "targets": ["Block"]}))
        .unwrap();
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.app.preferences.manufacture_units = "mm".into();
    h.app
        .run(
            "cam.tool.create",
            json!({"tool": {
        "number": 2, "name": "10 mm flat end mill", "kind": "flat_end_mill",
        "geometry": {"diameter": 10.0, "corner_radius": 0.0, "flute_length": 22.0, "shoulder_length": 0.0, "overall_length": 72.0,
                     "shank_diameter": 10.0, "tip_angle": 0.0, "tip_diameter": 0.0, "thread_pitch": 0.0},
        "flutes": 3, "holder": {"stick_out": 32.0, "segments": []}, "length_offset": 2, "diameter_offset": 2, "coolant": "flood",
        "cutting_data": [{"material": "aluminium", "surface_speed": 150.0, "chip_load": 0.05, "plunge_factor": 0.5, "ramp_factor": 0.5}],
        "overrides": {"rpm": null, "feed": null}}}),
        )
        .unwrap();
    h.app.run("cam.setup.create", json!({})).unwrap();
    h.frames(2);
    assert_eq!(crate::toolbar::ribbon_label(&h.app, "3D"), "3D", "the panel's name as written, not \"3d\"");
    ribbon(&mut h, "cam.op.rough3d");
    assert_eq!(open(&h), "rough3d");
    h.frames(5);
    let form = rough3d_form(&mut h);
    assert!(form.missing().is_none(), "{:?}", form.missing());
    assert!((form.stepdown - 5.0).abs() < 1e-9 && (form.leave - 0.5).abs() < 1e-9, "{} {}", form.stepdown, form.leave);
    assert!(form.worked.result.is_ok(), "{:?}", form.error);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let ops = data(&mut h)["setups"][0]["operations"].clone();
    assert_eq!(ops[0]["operation"]["kind"], json!("rough3d"), "{ops}");
    // Waterline from the same panel (decision 0086): 0.5 mm between levels and nothing left, until typed; its levels worked
    // out; Create keeps it after the roughing, a waterline finish.
    ribbon(&mut h, "cam.op.waterline");
    assert_eq!(open(&h), "waterline");
    h.frames(5);
    let form = waterline_form(&mut h);
    assert!(form.missing().is_none() && form.worked.result.is_ok(), "{:?}", form.error);
    assert!((form.stepdown - 0.5).abs() < 1e-9 && form.leave == 0.0, "{} {}", form.stepdown, form.leave);
    press(&mut h, "Create");
    assert_eq!(open(&h), "none", "{:?}", h.app.status);
    let ops = data(&mut h)["setups"][0]["operations"].clone();
    assert_eq!(ops[1]["operation"]["kind"], json!("waterline"), "{ops}");
}

#[test]
fn simulate_on_a_turning_setup_draws_the_bar_as_its_operations_leave_it() {
    // Decision 0080 of the CAM work. The stepped shaft faced, roughed and finished on the ST-10: Simulate opens the turning
    // simulation, which finds nothing, says what each operation leaves, and draws the bar round in place of the stock.
    let mut h = harness();
    h.app.run("solid.cylinder", json!({"diameter": 40, "height": 30, "base": [0, 0, 0], "axis": "Z", "body_name": "Shaft"})).unwrap();
    h.app
        .run("solid.cylinder", json!({"diameter": 25, "height": 20, "base": [0, 0, 30], "axis": "Z", "operation": "join", "targets": ["Shaft"]}))
        .unwrap();
    crate::workspace::enter(&mut h.app, "manufacture").unwrap();
    h.app.preferences.manufacture_units = "mm".into();
    h.app.run("cam.setup.create", json!({"machine": "haas_st10"})).unwrap();
    let zeros = json!({"diameter": 0.0, "corner_radius": 0.0, "flute_length": 0.0, "shoulder_length": 0.0, "overall_length": 0.0,
                       "shank_diameter": 0.0, "tip_angle": 0.0, "tip_diameter": 0.0, "thread_pitch": 0.0});
    h.app
        .run(
            "cam.tool.create",
            json!({"tool": {
        "number": 1, "name": "CNMG 120408 · L 95°", "kind": "turning", "geometry": zeros, "flutes": 1,
        "holder": {"stick_out": 0.0, "segments": []}, "length_offset": 1, "diameter_offset": 1, "coolant": "flood",
        "cutting_data": [{"material": "any", "surface_speed": 200.0, "chip_load": 0.25, "plunge_factor": 0.5, "ramp_factor": 0.5}],
        "overrides": {"rpm": null, "feed": null},
        "turning": {"kind": "insert", "side": "outside", "hand": "right",
                    "insert": {"shape": "C", "inscribed": 12.7, "thickness": 4.7625, "nose_radius": 0.79375, "clearance": 0.0},
                    "holder": {"cutting_edge_angle": 95.0, "shank_width": 20.0, "shank_height": 20.0, "length": 125.0, "overhang": 5.0}}}}),
        )
        .unwrap();
    for op in ["cam.op.turn_face", "cam.op.turn_rough", "cam.op.turn_finish"] {
        h.app.run(op, json!({"setup": "setup-1", "tool": 1})).unwrap();
    }
    h.frames(2);
    let before = scene::counts(&h.app).0;
    ribbon(&mut h, "cam.simulate");
    assert_eq!(open(&h), "turn_sim");
    h.frames(5);
    assert!(h.widget(tr("manufacture.turn_sim_nothing")).is_some(), "nothing found");
    assert!(h.widget("Rough 2").is_some() && h.widget("Finish 3").is_some(), "what each leaves");
    assert!(scene::counts(&h.app).0 > before, "the bar drawn round, cut");
    press(&mut h, tr("ui.close"));
    assert_eq!(open(&h), "none");
}
