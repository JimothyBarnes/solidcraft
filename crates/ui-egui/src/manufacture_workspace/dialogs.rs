//! Manufacture's forms: Add Tool, Import Tools, New Setup, Face, Contour, Pocket, Chamfer, Drill, Bore, Simulate and Post Process. Each is a front end that
//! builds the parameters of one `cam.*` command and runs it: every change is a command, and a
//! script calls the command directly and sees no window. They are standalone windows, opened
//! when the ribbon starts one of those commands ([`start`]) and drawn once a frame ([`show`]).
//!
//! New Setup, Face, Contour, Pocket and Drill show what they would make before OK: the engine works it out from the
//! parameters as they are typed (`manufacture_setup_preview`, `manufacture_preview`), the viewport
//! draws it (`super::scene`), and the form says why when there would be nothing to make. Post
//! Process shows the program it would save in the same way (`manufacture_program`). A form
//! also stays open with the command's own words when the command refuses, so the reason is
//! beside the fields that fix it.
//!
//! Numbers are held in mm, mm/min, m/min and degrees, as the commands take them, and shown in
//! Manufacture's units (`super::units`).
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

use serde_json::{Value, json};
use solidcraft_engine::cmd::{
    About, CamLibraryToolStatus, CamLibraryTools, CamPostEntry, CamPostLibrary, CamPostProperty, HoleBottom, HoleGroup, MANUFACTURE_BREAKTHROUGH,
    OperationPreview, OriginKind, Placement, ProgramPreview, SelectedOrigin, SetupBody, Simulated, ToolAt, ToolChoice, Warning, manufacture_bodies,
    manufacture_click_origin, manufacture_data, manufacture_edge_x, manufacture_face_z, manufacture_hole_at, manufacture_hole_depth,
    manufacture_holes, manufacture_library, manufacture_measure, manufacture_number_note, manufacture_origin_note, manufacture_post_folder,
    manufacture_post_library, manufacture_preview, manufacture_program, manufacture_selected_origin, manufacture_setup_preview,
    manufacture_tool_shape, manufacture_tools,
};
use solidcraft_engine::doc::display_units::{format_length, length_number, unit_scale};
use solidcraft_ui_text::{tr, tr_label};

use crate::SolveApp;
use crate::ui_kit;

use form_tabs::{FORM_CARDS, helped, helped_named, helped_row};

pub(crate) use form_tabs::Tab;
pub(crate) use heights::Seen;
pub(crate) use rough3d::Rough3dForm;
pub(crate) use turn_bore::TurnBoreForm;
pub(crate) use turn_drill::TurnDrillForm;
pub(crate) use turn_face::TurnFaceForm;
pub(crate) use turn_groove::TurnGrooveForm;
pub(crate) use turn_profile::TurnProfileForm;
pub(crate) use turn_sim::TurnSimForm;
pub(crate) use turn_thread::TurnThreadForm;
pub(crate) use waterline::WaterlineForm;
pub(crate) use turning_tool::TurningToolForm;

/// Whether the open operation form shows its Heights tab: its heights are drawn on the model then (decision 0063 of the CAM
/// work). Each kind of form keeps the tab it shows.
pub(crate) fn heights_open(app: &SolveApp) -> bool {
    let key = match app.manufacture_workspace.dialog.as_ref() {
        Some(Dialog::Face(_)) => FACE_TAB,
        Some(Dialog::Drill(_)) => DRILL_TAB,
        Some(Dialog::Pocket(_)) => "pocket",
        Some(Dialog::Contour(_)) => "contour",
        Some(Dialog::Slot(_)) => "slot",
        Some(Dialog::Chamfer(_)) => "chamfer",
        Some(Dialog::Engrave(_)) => "engrave",
        Some(Dialog::Bore(_)) => "bore",
        Some(Dialog::Thread(_)) => "thread",
        _ => return false,
    };
    app.manufacture_workspace.form_tabs.get(key) == Some(&Tab::Heights)
}

mod bore;
mod chamfer;
mod contour;
mod defaults;
mod engrave;
mod form_tabs;
mod heights;
mod library;
mod pocket;
mod rough3d;
mod simulate;
mod slot;
mod thread;
mod turn_bore;
mod turn_drill;
mod turn_face;
mod turn_groove;
mod turn_profile;
mod turn_sim;
mod turn_thread;
mod turning_tool;
mod waterline;
pub(crate) use bore::BoreForm;
pub(crate) use chamfer::ChamferForm;
pub(crate) use contour::ContourForm;
pub(crate) use engrave::EngraveForm;
pub(crate) use library::LibraryForm;
pub(crate) use pocket::PocketForm;
pub(crate) use simulate::SimForm;
pub(crate) use slot::SlotForm;
pub(crate) use thread::ThreadForm;

/// The open form.
pub(crate) enum Dialog {
    Tool(ToolForm),
    /// A lathe's tool, built from its insert and holder (decision 0077 of the CAM work).
    TurningTool(TurningToolForm),
    Library(LibraryForm),
    Import(ImportForm),
    Setup(SetupForm),
    Face(FaceForm),
    Contour(ContourForm),
    Pocket(PocketForm),
    Chamfer(ChamferForm),
    Drill(DrillForm),
    Bore(BoreForm),
    Slot(SlotForm),
    Engrave(EngraveForm),
    Thread(ThreadForm),
    /// Face on a lathe (decision 0078 of the CAM work).
    TurnFace(TurnFaceForm),
    /// Rough or Finish on a lathe (decision 0079 of the CAM work).
    TurnProfile(TurnProfileForm),
    /// Groove or Part-off on a lathe (decision 0081 of the CAM work).
    TurnGroove(TurnGrooveForm),
    /// Thread on a lathe (decision 0082 of the CAM work).
    TurnThread(TurnThreadForm),
    /// Drill on a lathe (decision 0083 of the CAM work).
    TurnDrill(TurnDrillForm),
    /// Bore on a lathe (decision 0083 of the CAM work).
    TurnBore(TurnBoreForm),
    /// 3D Rough (decision 0084 of the CAM work).
    Rough3d(Rough3dForm),
    Waterline(WaterlineForm),
    /// Simulate on a turning setup: the bar as its radius along the axis (decision 0080 of the CAM work).
    TurnSim(TurnSimForm),
    Simulate(SimForm),
    Post(PostForm),
    Posted(Posted),
}

/// What the Browser asks a form to change.
pub(crate) enum Target {
    Tool(u32),
    Setup(String),
    Operation(String),
}

/// What a form in edit mode changes: the thing's id as its command takes it, the title its window
/// carries, and its parameters as the design keeps them, so that what the form does not show stays
/// as it is.
#[derive(Default)]
struct Edited {
    id: Value,
    title: String,
    base: Value,
    /// The other operations of its kind selected with it in the browser, changed with it (decision 0071 of the CAM
    /// work), and the tool and heights it had: what is changed in the form is given to them, and nothing else.
    others: Vec<String>,
    tool: u32,
    heights: Value,
}

/// What is never given from one operation to another changed with it: what each has picked on the part.
const PICKS: [&str; 9] = ["pockets", "edges", "openings", "slots", "chains", "picked", "sketch", "holes", "points"];

/// Runs `request` (`cam.op.edit` of the operation `edited` is, as its form asks it) and gives the other operations changed
/// with it what was changed in the form: the fields of its kind that differ from what it had (but its picks), and the tool
/// and the heights where those changed. All of them, or (where one is refused) none: the design goes back to before.
fn run_edit(app: &mut SolveApp, edited: &Edited, request: Value) -> Result<Value, String> {
    if edited.others.is_empty() {
        return app.run("cam.op.edit", request);
    }
    let checkpoint = app.run("edit.checkpoint", json!({})).ok().and_then(|v| v["checkpoint"].as_u64());
    let done = edit_all(app, edited, request);
    // Refused: back to before any of them. Done: the checkpoint is dropped (`forget`), the changes kept.
    if let Some(id) = checkpoint {
        let _ = app.run("edit.restore_checkpoint", json!({"checkpoint": id, "forget": done.is_ok()}));
    }
    done
}

fn edit_all(app: &mut SolveApp, edited: &Edited, request: Value) -> Result<Value, String> {
    let made = app.run("cam.op.edit", request.clone())?;
    let kind =
        request.as_object().and_then(|all| all.keys().find(|key| !matches!(key.as_str(), "id" | "tool" | "heights")).cloned()).unwrap_or_default();
    let (was, now) = (edited.base.as_object().cloned().unwrap_or_default(), request[&kind].as_object().cloned().unwrap_or_default());
    let changed: Vec<(String, Option<Value>)> = was
        .keys()
        .chain(now.keys())
        .filter(|key| !PICKS.contains(&key.as_str()))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .filter(|key| was.get(*key) != now.get(*key))
        .map(|key| (key.clone(), now.get(key).cloned()))
        .collect();
    let own = |heights: &Value| if heights.is_null() { json!({}) } else { heights.clone() };
    let tool_changed = request["tool"].as_u64() != Some(u64::from(edited.tool));
    let heights_changed = own(&request["heights"]) != own(&edited.heights);
    for other in &edited.others {
        let (_, _, _, other_kind, mut base) = kept_operation(app, other)?;
        if other_kind != kind {
            continue;
        }
        if let Some(fields) = base.as_object_mut() {
            for (key, value) in &changed {
                match value {
                    Some(value) => fields.insert(key.clone(), value.clone()),
                    None => fields.remove(key),
                };
            }
        }
        let mut asked = json!({"id": other, &kind: base});
        if tool_changed {
            asked["tool"] = request["tool"].clone();
        }
        if heights_changed {
            asked["heights"] = own(&request["heights"]);
        }
        app.run("cam.op.edit", asked)?;
    }
    Ok(made)
}

/// The form of `dialog`'s operation being changed, if it is one.
fn editing_of(dialog: &mut Dialog) -> Option<&mut Edited> {
    match dialog {
        Dialog::Face(form) => form.editing.as_mut(),
        Dialog::Contour(form) => form.editing.as_mut(),
        Dialog::Pocket(form) => form.editing.as_mut(),
        Dialog::Chamfer(form) => form.editing.as_mut(),
        Dialog::Slot(form) => form.editing.as_mut(),
        Dialog::Engrave(form) => form.editing.as_mut(),
        Dialog::Thread(form) => form.editing.as_mut(),
        Dialog::Drill(form) => form.editing.as_mut(),
        _ => None,
    }
}

/// An operation's form opened with others of its kind selected in the browser, it among them: they are changed with it
/// (decision 0071 of the CAM work). Its tool and heights are kept to tell what is changed.
fn with_others(app: &SolveApp, dialog: &mut Dialog, id: &str) {
    let Ok((_, _, tool, kind, _)) = kept_operation(app, id) else { return };
    let heights = manufacture_data(&app.session.doc)
        .ok()
        .and_then(|data| data.setups.iter().flat_map(|s| s.operations.iter()).find(|o| o.id == id).and_then(|o| o.heights))
        .and_then(|heights| serde_json::to_value(heights).ok())
        .unwrap_or(Value::Null);
    let uid = app.session.uid;
    let others: Vec<String> = if super::operation_selected(app, id) {
        app.manufacture_workspace
            .selected_operations
            .iter()
            .filter(|(design, other)| *design == uid && other != id)
            .filter(|(_, other)| kept_operation(app, other).is_ok_and(|(.., other_kind, _)| other_kind == kind))
            .map(|(_, other)| other.clone())
            .collect()
    } else {
        Vec::new()
    };
    if let Some(edited) = editing_of(dialog) {
        (edited.tool, edited.heights, edited.others) = (tool, heights, others);
    }
}

/// What an open form adds to the viewport.
pub(crate) enum Shown<'a> {
    /// A setup not made yet: its stock and work origin, in place of the active setup's.
    Setup(&'a Placement),
    /// An operation not made yet: its toolpath, with the active setup.
    Operation(&'a OperationPreview),
    /// A simulation: the stock as the setup's operations leave it, or as far as they have come
    /// with the tool where it is then, in place of the stock box; and the place of the finding
    /// clicked, in the setup's WCS (decision 0068 of the CAM work).
    Stock(&'a Simulated, Option<&'a ToolAt>, Option<solidcraft_kernel::api::Vec3>),
    /// A turning setup's simulation: its bar as the operations leave it, drawn round in place of the stock (decision 0080).
    Turned(&'a solidcraft_engine::cmd::TurnSimulated),
}

impl Dialog {
    /// The tool called `reference` was made with Add Tool opened from this form: an operation's
    /// form picks it.
    fn tool_made(&mut self, app: &SolveApp, reference: u32) {
        match self {
            Dialog::Face(form) => form.take_tool(app, reference),
            Dialog::Drill(form) => form.take_tool(app, reference),
            Dialog::Contour(form) => form.take_tool(app, reference),
            Dialog::Pocket(form) => form.take_tool(app, reference),
            Dialog::Chamfer(form) => form.take_tool(app, reference),
            Dialog::Bore(form) => form.take_tool(app, reference),
            Dialog::Slot(form) => form.take_tool(app, reference),
            Dialog::Engrave(form) => form.take_tool(app, reference),
            Dialog::Thread(form) => form.take_tool(app, reference),
            Dialog::TurnFace(form) => form.take_tool(app, reference),
            Dialog::TurnProfile(form) => form.take_tool(app, reference),
            Dialog::TurnGroove(form) => form.take_tool(app, reference),
            Dialog::TurnThread(form) => form.take_tool(app, reference),
            Dialog::TurnDrill(form) => form.take_tool(app, reference),
            Dialog::TurnBore(form) => form.take_tool(app, reference),
            Dialog::Rough3d(form) => form.take_tool(app, reference),
            Dialog::Waterline(form) => form.take_tool(app, reference),
            _ => {}
        }
    }

    /// Whether the form takes what is clicked on the model (`super::picking`).
    fn takes_picks(&self) -> bool {
        // A height waiting for a point clicked on the model, whatever the form.
        let heights = match self {
            Dialog::Face(form) => Some(&form.heights),
            Dialog::Drill(form) => Some(&form.heights),
            Dialog::Contour(form) => Some(&form.heights),
            Dialog::Pocket(form) => Some(&form.heights),
            Dialog::Chamfer(form) => Some(&form.heights),
            Dialog::Bore(form) => Some(&form.heights),
            Dialog::Slot(form) => Some(&form.heights),
            Dialog::Engrave(form) => Some(&form.heights),
            Dialog::Thread(form) => Some(&form.heights),
            _ => None,
        };
        if heights.is_some_and(heights::HeightsForm::picking) {
            return true;
        }
        match self {
            Dialog::Setup(form) => form.selecting || form.selecting_z || form.selecting_x,
            Dialog::Pocket(form) => form.editing.is_none(),
            Dialog::Drill(form) => form.editing.is_none(),
            Dialog::Bore(_) => true,
            Dialog::Slot(form) => form.editing.is_none(),
            Dialog::Contour(form) => form.editing.is_none() && (form.inside() || form.geometry == 1),
            Dialog::Chamfer(form) => form.editing.is_none(),
            Dialog::Thread(form) => form.editing.is_none(),
            _ => false,
        }
    }

    /// The operation the open form is changing, if it is changing one: its own toolpath gives way
    /// to the form's preview in the viewport.
    pub(crate) fn edited_operation(&self) -> Option<&str> {
        match self {
            Dialog::Face(FaceForm { editing: Some(edited), .. })
            | Dialog::Contour(ContourForm { editing: Some(edited), .. })
            | Dialog::Pocket(PocketForm { editing: Some(edited), .. })
            | Dialog::Chamfer(ChamferForm { editing: Some(edited), .. })
            | Dialog::Slot(SlotForm { editing: Some(edited), .. })
            | Dialog::Engrave(EngraveForm { editing: Some(edited), .. })
            | Dialog::Thread(ThreadForm { editing: Some(edited), .. })
            | Dialog::Drill(DrillForm { editing: Some(edited), .. }) => edited.id.as_str(),
            _ => None,
        }
    }

    /// What the form adds to the viewport, with a number that changes when that does.
    pub(crate) fn shown(&self) -> Option<(u64, Shown<'_>)> {
        match self {
            Dialog::Setup(form) => form.placed.get().map(|(key, placement)| (key, Shown::Setup(placement))),
            Dialog::Face(form) => form.worked.get().map(|(key, preview)| (key, Shown::Operation(preview))),
            Dialog::Contour(form) => form.worked.get().map(|(key, preview)| (key, Shown::Operation(preview))),
            Dialog::Pocket(form) => form.worked.get().map(|(key, preview)| (key, Shown::Operation(preview))),
            Dialog::Chamfer(form) => form.worked.get().map(|(key, preview)| (key, Shown::Operation(preview))),
            Dialog::Drill(form) => form.worked.get().map(|(key, preview)| (key, Shown::Operation(preview))),
            Dialog::Bore(form) => form.worked.get().map(|(key, preview)| (key, Shown::Operation(preview))),
            Dialog::Slot(form) => form.worked.get().map(|(key, preview)| (key, Shown::Operation(preview))),
            Dialog::Engrave(form) => form.worked.get().map(|(key, preview)| (key, Shown::Operation(preview))),
            Dialog::Thread(form) => form.worked.get().map(|(key, preview)| (key, Shown::Operation(preview))),
            Dialog::TurnFace(form) => form.worked.get().map(|(key, preview)| (key, Shown::Operation(preview))),
            Dialog::TurnProfile(form) => form.worked.get().map(|(key, preview)| (key, Shown::Operation(preview))),
            Dialog::TurnGroove(form) => form.worked.get().map(|(key, preview)| (key, Shown::Operation(preview))),
            Dialog::TurnThread(form) => form.worked.get().map(|(key, preview)| (key, Shown::Operation(preview))),
            Dialog::TurnDrill(form) => form.worked.get().map(|(key, preview)| (key, Shown::Operation(preview))),
            Dialog::TurnBore(form) => form.worked.get().map(|(key, preview)| (key, Shown::Operation(preview))),
            Dialog::Rough3d(form) => form.worked.get().map(|(key, preview)| (key, Shown::Operation(preview))),
            Dialog::Waterline(form) => form.worked.get().map(|(key, preview)| (key, Shown::Operation(preview))),
            Dialog::TurnSim(form) => form.worked.get().map(|(key, sim)| (key, Shown::Turned(sim))),
            Dialog::Simulate(form) => form.worked.get().map(|(key, shown)| {
                let mark = form.mark();
                // The scene is built again when the mark moves, as when the stock does.
                let marked = mark.map_or(0, |at| {
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    [at.x, at.y, at.z].map(f64::to_bits).hash(&mut h);
                    h.finish()
                });
                (key ^ marked, Shown::Stock(&shown.0, shown.1.as_ref(), mark))
            }),
            _ => None,
        }
    }
}

/// The tool kinds Add Tool offers: the command's word and the label.
const KINDS: [(&str, &str); 10] = [
    ("flat_end_mill", "manufacture.kind_flat_end_mill"),
    ("face_mill", "manufacture.kind_face_mill"),
    ("bull_nose_end_mill", "manufacture.kind_bull_nose_end_mill"),
    ("ball_end_mill", "manufacture.kind_ball_end_mill"),
    ("drill", "manufacture.kind_drill"),
    ("spot_drill", "manufacture.kind_spot_drill"),
    ("reamer", "manufacture.kind_reamer"),
    ("tap", "manufacture.kind_tap"),
    ("thread_mill", "manufacture.kind_thread_mill"),
    ("chamfer_mill", "manufacture.kind_chamfer_mill"),
];
const COOLANTS: [(&str, &str); 3] =
    [("flood", "manufacture.coolant_flood"), ("mist", "manufacture.coolant_mist"), ("off", "manufacture.coolant_off")];
/// Where New Setup can put the work origin on the stock: the label and the anchor's x, y, z.
const ORIGINS: [(&str, [&str; 3]); 5] = [
    ("manufacture.origin_top_center", ["center", "center", "max"]),
    ("manufacture.origin_top_front_left", ["min", "min", "max"]),
    ("manufacture.origin_top_front_right", ["max", "min", "max"]),
    ("manufacture.origin_top_back_left", ["min", "max", "max"]),
    ("manufacture.origin_top_back_right", ["max", "max", "max"]),
];
/// Where New Setup can put the work origin on a lathe (decision 0076 of the CAM work): on the spindle axis, at the part's
/// finished front face or at the stock's: the label, and the box it is a point of.
const ORIGINS_TURNING: [(&str, &str); 2] = [("manufacture.origin_part_face", "model_box"), ("manufacture.origin_stock_face", "stock_box")];
/// A bar's stock past the part's back on a lathe, mm: room for the part-off blade and the chuck.
const BAR_BACK: f64 = 10.0;

/// The drilling cycles Drill offers: the command's word and the label.
const CYCLES: [(&str, &str); 5] = [
    ("drill", "manufacture.cycle_drill"),
    ("peck", "manufacture.cycle_peck"),
    ("chip_break", "manufacture.cycle_chip_break"),
    ("ream", "manufacture.cycle_ream"),
    ("tap", "manufacture.cycle_tap"),
];
/// What Drill drills (decision 0040 of the CAM work): a group of the holes found on the model,
/// holes of any size picked on it, or points picked on it.
const DRILL_GEOMETRIES: [(&str, &str); 3] =
    [("found", "manufacture.drill_geometry_found"), ("picked", "manufacture.drill_geometry_picked"), ("points", "manufacture.drill_geometry_points")];
const HOLES_PICKED: usize = 1;
const POINTS_PICKED: usize = 2;
/// How near a point clicked must be to a point picked to take it out, mm.
const SAME_POINT: f64 = 0.5;
const PATTERNS: [(&str, &str); 2] = [("zig_zag", "manufacture.pattern_zig_zag"), ("one_way", "manufacture.pattern_one_way")];
const UNITS: [(&str, &str); 2] = [("mm", "manufacture.units_mm"), ("inch", "manufacture.units_inch")];
const WORK_OFFSETS: [&str; 6] = ["G54", "G55", "G56", "G57", "G58", "G59"];

/// Where a setup on the machine `id` is in `solidcraft_engine::cmd::BUILTIN_MACHINES`: the generic mill
/// for none, or for one this version does not know.
fn machine_index(id: Option<&str>) -> usize {
    solidcraft_engine::cmd::manufacture_machine(id)
        .and_then(|known| solidcraft_engine::cmd::BUILTIN_MACHINES.iter().position(|m| m.id == known.id))
        .unwrap_or(0)
}

/// Whether the `index`th of the machines this version knows is a lathe.
fn is_lathe(index: usize) -> bool {
    solidcraft_engine::cmd::BUILTIN_MACHINES.get(index).is_some_and(|m| m.kind == solidcraft_engine::cmd::MachineKind::Lathe)
}

/// The machines a setup can be on, as New Setup offers them: each with its top speed.
fn machine_labels() -> Vec<String> {
    solidcraft_engine::cmd::BUILTIN_MACHINES
        .iter()
        .map(|m| {
            let generic = match m.kind {
                solidcraft_engine::cmd::MachineKind::Mill => tr("manufacture.machine_generic_mill"),
                solidcraft_engine::cmd::MachineKind::Lathe => tr("manufacture.machine_generic_lathe"),
            };
            let name = if m.name.is_empty() { generic } else { m.name };
            solidcraft_ui_text::format("manufacture.setup_machine_choice", &[("name", name), ("rpm", &format!("{}", m.max_rpm.round()))])
        })
        .collect()
}
/// The file kinds a program is saved as.
const PROGRAM_EXTENSIONS: [&str; 4] = ["nc", "tap", "gcode", "txt"];
/// The fastest spindle and feed a field takes; the commands have the last word.
const MAX_RPM: f64 = 1_000_000.0;
/// A field stepping by 1 words its number to two decimals (by 0.001, to five): how far that can
/// be from the number itself, for each 1 of the step.
const WORDED: f64 = 0.0051;
/// The largest feed a tooth or a revolution a field takes, mm.
const MAX_EACH: f64 = 100.0;
/// What a tool's one set of settings is kept under, where the format has a material's name: it is
/// shown nowhere, and they are used whatever the stock is.
const ANY_MATERIAL: &str = "any";
/// How wide Add Tool is, in form cards, and the tool's picture beside its fields.
const TOOL_CARDS: f32 = 2.0;
const TOOL_PICTURE: f32 = 0.45;
const MAX_FEED: f64 = 1_000_000.0;

/// The command's word of a choice, the first when the index is out of range.
fn word(choices: &[(&'static str, &'static str)], index: usize) -> &'static str {
    choices.get(index).or(choices.first()).map_or("", |c| c.0)
}

fn labels(choices: &[(&'static str, &'static str)]) -> Vec<&'static str> {
    choices.iter().map(|c| tr(c.1)).collect()
}

/// Whether the unit `units` is the inch or the foot: speeds then read in feet a minute, and a
/// new form starts from round inch sizes.
/// A length a form makes up itself from the tool's size (a stepdown, a stepover, a lead), as an inch
/// shop would type it where Manufacture works in inches: to a thousandth of an inch (decision 0065 of
/// the CAM work), and that is the value used. In mm it is as it was worked out.
pub(super) fn made_up(app: &SolveApp, mm: f64) -> f64 {
    if imperial(&crate::manufacture_workspace::units(app)) { (mm / 25.4 * 1000.0).round() / 1000.0 * 25.4 } else { mm }
}

fn imperial(units: &str) -> bool {
    let per_mm = unit_scale(units).0;
    [25.4, 304.8].iter().any(|mm| (per_mm * mm - 1.0).abs() < 1e-9)
}

/// A new form's starting size and whether the form sends it: `mm` in millimetres, the command's
/// own default, which is left to it; in inches the round `inch` (held in mm), which it has to be
/// sent, or the form would show one size and cut another.
fn starting(units: &str, mm: f64, inch: f64) -> (f64, bool) {
    if imperial(units) { (inch, true) } else { (mm, false) }
}

/// A length as a name says it, in the units shown: "10 mm", "0.375 in".
fn plain_length(mm: f64, units: &str) -> String {
    let shown = format_length(mm, units, 4);
    match shown.split_once(' ') {
        Some((number, unit)) if number.contains('.') => format!("{} {unit}", number.trim_end_matches('0').trim_end_matches('.')),
        _ => shown,
    }
}

/// A number held in one unit and typed in another (`shown = held * per`). The field is given
/// back the number it set while that still stands for the held one, so a round trip that lands a
/// hair off never rewrites what is being typed (as `ui_kit::angle_field` does for radians).
/// Whether a number was typed or dragged: going through the field with Tab gives its number back
/// as it is worded, without its last digits, which changes nothing and types nothing.
fn scaled_field(ui: &mut egui::Ui, held: &mut f64, per: f64, most: f64, step: f64, suffix: &str) -> bool {
    let memory = ui.next_auto_id().with("manufacture_scaled_field");
    let mut shown = *held * per;
    if let Some(last) = ui.data(|d| d.get_temp::<f64>(memory)).filter(|last| (last - shown).abs() <= 1e-9 * last.abs().max(1.0)) {
        shown = last;
    }
    let before = shown;
    // Never a limit below the number there is: the field would lower it to that when it is drawn,
    // or when Tab goes through it, which counts as a change. One worked out from another field can
    // be past the limit, if only while that one is being typed (a feed a tooth at the 1 rev/min
    // that 12000 starts with). The command refuses one that is too much.
    let most = (most * per).max(before);
    let response = ui_kit::number_field(ui, &mut shown, 0.0..=most, step, suffix);
    let typed = response.changed() && (shown - before).abs() > WORDED * step;
    if typed {
        *held = shown / per;
        ui.data_mut(|d| d.insert_temp(memory, shown));
    }
    typed
}

/// A feed held in mm/min, typed in the unit shown, a minute.
fn feed_field(ui: &mut egui::Ui, feed: &mut f64, units: &str) -> bool {
    let (per, unit) = unit_scale(units);
    scaled_field(ui, feed, per, MAX_FEED, 1.0, &format!(" {unit}/min"))
}

/// A feed held in mm a tooth or (`turn`) a revolution, typed in the unit shown.
fn each_field(ui: &mut egui::Ui, each: &mut f64, units: &str, turn: bool) -> bool {
    let (per, unit) = unit_scale(units);
    let step = if imperial(units) { 0.0001 } else { 0.001 };
    scaled_field(ui, each, per, MAX_EACH, step, &format!(" {unit}{}", if turn { "/rev" } else { "" }))
}

/// A surface speed held in m/min, typed in feet a minute where the design is in inches or feet.
fn surface_speed_field(ui: &mut egui::Ui, speed: &mut f64, units: &str) -> bool {
    if imperial(units) {
        scaled_field(ui, speed, 1.0 / 0.3048, 10_000.0, 1.0, " ft/min")
    } else {
        scaled_field(ui, speed, 1.0, 10_000.0, 1.0, " m/min")
    }
}

/// The speed and feed an operation's form shows while it can't be worked out (nothing picked yet, a
/// tool with no feed), those not `typed` (speed, feed) of the ones `shown`. They stay only while
/// the tool is the one they were worked out for (`last`, its reference) and has a feed of its own
/// to come back to, so no tool shows another's. The speed is the tool's own, when it has one.
fn unworked(tools: &[ToolChoice], tool: usize, last: Option<u64>, typed: (bool, bool), shown: (f64, f64)) -> (f64, f64) {
    let chosen = tools.get(tool);
    let stay = chosen.is_some_and(|tool| tool.fed && last == Some(u64::from(tool.reference)));
    let (speed, feed) = if stay { shown } else { (0.0, 0.0) };
    let speed = chosen.and_then(|tool| tool.rpm).unwrap_or(speed);
    (if typed.0 { shown.0 } else { speed }, if typed.1 { shown.1 } else { feed })
}

/// Which of two tools as wide a form starts with, each with its place in the form's list: a drill
/// (where the form makes holes) before another tool, one with a feed of its own before one
/// without, then the one listed first. The greater is the one.
fn preferred(a: &(usize, &ToolChoice), b: &(usize, &ToolChoice)) -> std::cmp::Ordering {
    let rank = |tool: &(usize, &ToolChoice)| (tool.1.drills, tool.1.fed, std::cmp::Reverse(tool.0));
    rank(a).cmp(&rank(b))
}

/// For `max_by`: the widest tool, and of those as wide the [`preferred`] one.
fn wider(a: &(usize, &ToolChoice), b: &(usize, &ToolChoice)) -> std::cmp::Ordering {
    a.1.diameter.total_cmp(&b.1.diameter).then_with(|| preferred(a, b))
}

/// For `min_by`: the narrowest tool, and of those as narrow the [`preferred`] one.
fn narrower(a: &(usize, &ToolChoice), b: &(usize, &ToolChoice)) -> std::cmp::Ordering {
    a.1.diameter.total_cmp(&b.1.diameter).then_with(|| preferred(b, a))
}

/// A feed typed for each tooth (for Drill, each revolution): it is held when the speed or the tool
/// changes, and the feed a minute follows (decision 0045 of the CAM work).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HeldFeed {
    /// mm a tooth (a revolution).
    each: f64,
    /// The teeth (revolutions) a minute the feed a minute is for: 0 while there is no speed.
    a_minute: f64,
}

impl HeldFeed {
    /// Brings the feed a minute to `a_minute` teeth (revolutions). It stays as it is, to the last
    /// digit, while they are the same, and where no feed is held.
    fn follow(held: &mut Option<HeldFeed>, feed: &mut f64, a_minute: f64) {
        if let Some(held) = held
            && held.a_minute != a_minute
        {
            held.a_minute = a_minute;
            *feed = held.each * a_minute;
        }
    }
}

/// The flutes of the tool chosen, 1 while there is none.
fn flutes(tools: &[ToolChoice], tool: usize) -> f64 {
    tools.get(tool).map_or(1.0, |tool| f64::from(tool.flutes.max(1)))
}

/// The feed a minute an operation is given: the one typed, or none. One typed for each tooth is
/// none while there is no speed to make a feed a minute of it.
fn given_feed(typed: bool, held: Option<HeldFeed>, feed: f64) -> Option<f64> {
    (typed && held.is_none_or(|held| held.a_minute > 0.0)).then_some(feed)
}

/// An operation's spindle speed and feed rows; whether the speed and the feed were typed just now.
/// With the tool's `flutes` the feed is shown a minute and a tooth, each following the other, and
/// without (Drill) a revolution alone. The one typed last is held (decision 0045 of the CAM work).
fn speed_and_feed(
    ui: &mut egui::Ui,
    rpm: &mut f64,
    (feed, held): (&mut f64, &mut Option<HeldFeed>),
    flutes: Option<f64>,
    units: &str,
) -> (bool, bool) {
    form_tabs::group(ui, "manufacture.group_speed_feed");
    let speed = helped(ui, "manufacture.help_spindle_speed", |ui| {
        ui_kit::row(ui, tr("manufacture.face_spindle_speed"), |ui| ui_kit::number_field(ui, rpm, 0.0..=MAX_RPM, 10.0, " rpm"))
    })
    .changed();
    let a_minute = *rpm * flutes.unwrap_or(1.0);
    HeldFeed::follow(held, feed, a_minute);
    let mut typed = false;
    if flutes.is_some() && helped_row(ui, "manufacture.face_feed", "manufacture.help_feed", |ui| feed_field(ui, feed, units)) {
        (*held, typed) = (None, true);
    }
    let mut each = match held {
        Some(held) => held.each,
        None if a_minute > 0.0 => Some(*feed / a_minute).filter(|each| each.is_finite()).unwrap_or(0.0),
        None => 0.0,
    };
    let (label, help) = match flutes {
        Some(_) => ("manufacture.tool_chip_load", "manufacture.help_chip_load"),
        None => ("manufacture.feed_per_rev", "manufacture.help_feed_per_rev"),
    };
    if helped_row(ui, label, help, |ui| each_field(ui, &mut each, units, flutes.is_none())) {
        (*held, *feed, typed) = (Some(HeldFeed { each, a_minute }), each * a_minute, true);
    }
    (speed, typed)
}

/// `warning` as a form says it: in the app's own words where there are some for it.
fn worded(ui: &egui::Ui, warning: &Warning) -> String {
    worded_in(&ui.data(|d| d.get_temp::<String>(units_memory())).unwrap_or_default(), warning)
}

/// [`worded`] where no form is open (the browser's marks): in `units`.
pub(super) fn worded_in(units: &str, warning: &Warning) -> String {
    match warning.about {
        // The milling one; Part-off's on a lathe says its own.
        About::Holding if warning.text == solidcraft_engine::cmd::MANUFACTURE_LOOSE => tr("manufacture.contour_loose").to_string(),
        _ => in_units_of(units, &warning.text),
    }
}

/// The tools a form may start with by itself: those made for its work, or all where none is.
fn starters(tools: &[ToolChoice]) -> impl Iterator<Item = (usize, &ToolChoice)> {
    let made = tools.iter().any(|tool| tool.starts);
    tools.iter().enumerate().filter(move |(_, tool)| tool.starts || !made)
}

/// Sets a number an operation keeps, or takes it out so the command's own default applies.
fn set_or_clear(object: &mut Value, key: &str, value: Option<f64>) {
    match value {
        Some(value) => object[key] = json!(value),
        None => {
            if let Some(fields) = object.as_object_mut() {
                fields.remove(key);
            }
        }
    }
}

/// The title and the OK label of a form's window: the command's own to make something, the
/// thing's name and "OK" to change it.
fn window_words(editing: &Option<Edited>, command: &'static str) -> (String, &'static str) {
    match editing {
        Some(edited) if !edited.others.is_empty() => {
            let more = solidcraft_ui_text::format("manufacture.edit_also", &[("count", &edited.others.len().to_string())]);
            (format!("{} {more}", edited.title), tr_label("OK"))
        }
        Some(edited) => (edited.title.clone(), tr_label("OK")),
        None => (tr(command).to_string(), tr("ui.create")),
    }
}

/// The line that marks what is drawn on the model as a preview: of something new, or of a change.
fn preview_note(editing: &Option<Edited>) -> &'static str {
    tr(if editing.is_some() { "manufacture.preview_note_edit" } else { "manufacture.preview_note" })
}

/// A command's refusal, or why a preview has nothing to show, in the form.
fn refusal(ui: &mut egui::Ui, why: Option<&str>) {
    if let Some(why) = why.filter(|why| !why.is_empty()) {
        let why = in_units(ui, why);
        ui_kit::text(ui, &why, ui_kit::Text::Error("manufacture_refusal"));
    }
}

/// Where [`show`] keeps the units the forms are in, for what is drawn in them.
fn units_memory() -> egui::Id {
    egui::Id::unique("sc_manufacture_units")
}

/// Something the engine says, which is in mm, as it is shown: a sentence, with the inches too where
/// the forms are in inches or feet (decision 0051 of the CAM work).
fn in_units(ui: &egui::Ui, said: &str) -> String {
    in_units_of(&ui.data(|d| d.get_temp::<String>(units_memory())).unwrap_or_default(), said)
}

/// [`in_units`] where no form is open: in `units`.
pub(super) fn in_units_of(units: &str, said: &str) -> String {
    solidcraft_engine::cmd::manufacture_sentence(&part_in_units(units, said))
}

/// `why` an operation has no toolpath, without its id and name, for where its name stands already.
pub(super) fn beside_its_name<'a>(why: &'a str, id: &str, name: &str) -> &'a str {
    why.strip_prefix(format!("operation {id} ({name}): ").as_str()).unwrap_or(why)
}

/// [`in_units_of`] for a part of a line, which is no sentence.
fn part_in_units(units: &str, said: &str) -> String {
    // The inches from all the digits, then the long numbers tidied: one rounding, as Simulate's own.
    let said = plain_names(said);
    let said = if imperial(units) { solidcraft_engine::cmd::manufacture_with_inches(&said) } else { said };
    solidcraft_engine::cmd::manufacture_tidied(&said)
}

/// `said` with each operation called by its name, as a person calls it: "operation op-3 (Contour 3): ..." is
/// "Contour 3: ...". The engine's words keep the id, for scripts and the agent.
pub(super) fn plain_names(said: &str) -> String {
    let mut out = String::with_capacity(said.len());
    let mut rest = said;
    loop {
        let at = ["operation op-", "Operation op-"].iter().filter_map(|word| rest.find(word)).min();
        let Some(at) = at else { break };
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        let after = from.get("operation op-".len()..).unwrap_or_default();
        let digits = after.len() - after.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let named = after
            .get(digits..)
            .filter(|_| digits > 0)
            .and_then(|tail| tail.strip_prefix(" ("))
            .and_then(|tail| tail.find("): ").map(|end| (tail.get(..end).unwrap_or_default(), tail.get(end + 3..).unwrap_or_default())));
        match named {
            Some((name, then)) => {
                out.push_str(name);
                out.push_str(": ");
                rest = then;
            }
            // Not one: the word as it is, and on.
            None => {
                let (word, then) = from.split_at(1);
                out.push_str(word);
                rest = then;
            }
        }
    }
    out.push_str(rest);
    out
}

/// How long a form waits for work it started beside the window before it goes on showing what it had: what is quick is
/// shown at once, as when it was worked out on the window's thread. Under the 100 ms the window may stop for at most
/// while toolpaths are worked out (UX.md §6), with room for the frame itself.
pub(super) const QUICK: std::time::Duration = std::time::Duration::from_millis(50);

/// How long work beside the window runs before the form says it is working, and for how long: what comes a few frames
/// late is shown then, without a word flashing up first.
pub(super) const SAY_WORKING: std::time::Duration = std::time::Duration::from_millis(400);

#[cfg(test)]
thread_local! {
    /// Tests wait for every answer (none of them depends on time), but the one that sets this to wait no time at all.
    pub(super) static WAIT_IN_TESTS: std::cell::Cell<Option<std::time::Duration>> = const { std::cell::Cell::new(None) };
}

/// How long to wait for an answer before going on without it.
#[cfg(not(test))]
pub(super) fn wait_for_answer() -> Option<std::time::Duration> {
    Some(QUICK)
}

/// In tests, forever (none of them depends on time), but in one that says otherwise (and never longer than outside tests).
#[cfg(test)]
pub(super) fn wait_for_answer() -> Option<std::time::Duration> {
    WAIT_IN_TESTS.with(std::cell::Cell::get).map(|wait| wait.min(QUICK))
}

/// Work a form started beside the window (decision 0070 of the CAM work), and what it was asked for.
struct Beside<T> {
    key: u64,
    asked: u64,
    tool: Option<u64>,
    /// A list of things found ([`Worked::find_beside`]) or not.
    finding: bool,
    since: web_time::Instant,
    answer: std::sync::mpsc::Receiver<Result<T, String>>,
}

/// What a form's parameters would make, worked out again when they or the design change.
struct Worked<T> {
    /// What it was last worked out for.
    key: Option<u64>,
    /// The design and the parameters of that, without the design's revision.
    asked: Option<u64>,
    /// [`Worked::get`]'s number: the key it last came out different for.
    number: u64,
    /// [`Worked::find`]'s list as it last was, while there is none (the bodies are hidden, say).
    last: Option<T>,
    /// Whether that list changed with nothing else asked for: what is picked in it may be
    /// something else now.
    changed: bool,
    result: Result<T, String>,
    /// The number of the tool it was last worked out with, for an operation's form.
    tool: Option<u64>,
    /// The work running beside the window, if any: one at a time.
    beside: Option<Beside<T>>,
}

impl<T> Worked<T> {
    fn new() -> Worked<T> {
        Worked { key: None, asked: None, number: 0, last: None, changed: false, result: Err(String::new()), tool: None, beside: None }
    }

    /// How long the work running beside the window has taken so far, while there is some.
    fn working(&self) -> Option<std::time::Duration> {
        self.beside.as_ref().map(|beside| beside.since.elapsed())
    }

    /// Works it out with `make` if `params` or the design changed since the last time; whether
    /// it did.
    fn refresh(&mut self, app: &SolveApp, params: &Value, make: impl FnOnce() -> Result<T, String>) -> bool {
        let (asked, key) = Self::keys(app, params);
        if self.key == Some(key) {
            return false;
        }
        self.worked_out(key, asked, params.get("tool").and_then(Value::as_u64), make());
        true
    }

    /// Takes up what was worked out for `key`.
    fn worked_out(&mut self, key: u64, asked: u64, tool: Option<u64>, result: Result<T, String>) {
        (self.key, self.asked, self.number) = (Some(key), Some(asked), key);
        self.result = result;
        if self.result.is_ok() {
            self.tool = tool;
        }
    }

    /// [`Worked::refresh`] for a list of things found on the model, which what is picked in a form
    /// are places in. The design's revision also goes up when only the selection or what is shown
    /// changes (`Session::refresh_display`): the same list, found for the same design and
    /// parameters, is the list there was, also when for a while there was none. Its number stays,
    /// and so does what is picked in it. Whether there is another list.
    fn find(&mut self, app: &SolveApp, params: &Value, make: impl FnOnce() -> Result<T, String>) -> bool
    where
        T: PartialEq,
    {
        let (asked, key) = Self::keys(app, params);
        if self.key == Some(key) {
            return false;
        }
        self.found(key, asked, make())
    }

    /// Takes up a list found for `key`: whether there is another list.
    fn found(&mut self, key: u64, asked: u64, found: Result<T, String>) -> bool
    where
        T: PartialEq,
    {
        self.key = Some(key);
        if self.asked != Some(asked) {
            (self.asked, self.number, self.last, self.changed) = (Some(asked), key, None, false);
            self.result = found;
            return true;
        }
        let before = std::mem::replace(&mut self.result, found).ok().or_else(|| self.last.take());
        match &self.result {
            Err(_) => {
                self.last = before;
                false
            }
            Ok(list) if before.as_ref() == Some(list) => false,
            Ok(_) => {
                self.changed |= before.is_some();
                self.number = key;
                true
            }
        }
    }

    /// `params` of the open design as a number, and with the design's revision as another.
    fn keys(app: &SolveApp, params: &Value) -> (u64, u64) {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        app.session.uid.hash(&mut h);
        params.to_string().hash(&mut h);
        let asked = h.finish();
        app.session.revision.hash(&mut h);
        (asked, h.finish())
    }

    /// [`Worked::refresh`] beside the window (decision 0070 of the CAM work): `make` works it out on a copy of the
    /// design, on a worker, while the window goes on drawing what it had. What is quick is taken up at once, as before.
    /// Whether what is shown changed.
    fn refresh_beside(
        &mut self,
        app: &SolveApp,
        params: &Value,
        make: impl FnOnce(&solidcraft_engine::Session) -> Result<T, String> + Send + 'static,
    ) -> bool
    where
        T: Send + 'static,
    {
        self.beside(app, params, false, make)
    }

    /// [`Worked::find`] beside the window: whether there is another list.
    fn find_beside(
        &mut self,
        app: &SolveApp,
        params: &Value,
        make: impl FnOnce(&solidcraft_engine::Session) -> Result<T, String> + Send + 'static,
    ) -> bool
    where
        T: PartialEq + Send + 'static,
    {
        self.beside_found(app, params, make)
    }

    /// The answer of the work running beside the window, if it came: `None` while it runs (or when none does).
    fn answered(&mut self, wait: Option<std::time::Duration>) -> Option<(Beside<T>, Result<T, String>)> {
        let beside = self.beside.take()?;
        let answer = match wait {
            None => beside.answer.recv().map_err(|_| std::sync::mpsc::RecvTimeoutError::Disconnected),
            Some(wait) => beside.answer.recv_timeout(wait),
        };
        match answer {
            Ok(result) => Some((beside, result)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                self.beside = Some(beside);
                None
            }
            // The worker ended with no answer (it panicked): said, as a refusal is.
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Some((beside, Err("the work stopped with no answer".to_string()))),
        }
    }

    /// Starts `make` on a worker, on a copy of the design. In the browser, where there are no threads, it works it
    /// out at once.
    fn start(
        app: &SolveApp,
        make: impl FnOnce(&solidcraft_engine::Session) -> Result<T, String> + Send + 'static,
    ) -> std::sync::mpsc::Receiver<Result<T, String>>
    where
        T: Send + 'static,
    {
        let (send, answer) = std::sync::mpsc::channel();
        let copy = app.session.scratch();
        #[cfg(not(target_arch = "wasm32"))]
        let spawned = std::thread::Builder::new().name("manufacture".into()).spawn(move || {
            let _ = send.send(make(&copy));
        });
        #[cfg(target_arch = "wasm32")]
        let spawned: std::io::Result<()> = {
            let _ = send.send(make(&copy));
            Ok(())
        };
        if let Err(why) = spawned {
            let (send, answer) = std::sync::mpsc::channel();
            let _ = send.send(Err(format!("the work could not be started: {why}")));
            return answer;
        }
        answer
    }

    fn beside(
        &mut self,
        app: &SolveApp,
        params: &Value,
        finding: bool,
        make: impl FnOnce(&solidcraft_engine::Session) -> Result<T, String> + Send + 'static,
    ) -> bool
    where
        T: Send + 'static,
    {
        let (asked, key) = Self::keys(app, params);
        let tool = params.get("tool").and_then(Value::as_u64);
        // What was running: taken up when it is what is asked now; dropped when it is not.
        let mut shown = false;
        if let Some((beside, result)) = self.answered(Some(std::time::Duration::ZERO))
            && beside.key == key
            && !beside.finding
        {
            self.worked_out(beside.key, beside.asked, beside.tool, result);
            shown = true;
        }
        if self.key == Some(key) || self.beside.is_some() {
            return shown;
        }
        self.beside = Some(Beside { key, asked, tool, finding, since: web_time::Instant::now(), answer: Self::start(app, make) });
        match self.answered(wait_for_answer()) {
            Some((beside, result)) => {
                self.worked_out(beside.key, beside.asked, beside.tool, result);
                true
            }
            None => shown,
        }
    }

    fn beside_found(
        &mut self,
        app: &SolveApp,
        params: &Value,
        make: impl FnOnce(&solidcraft_engine::Session) -> Result<T, String> + Send + 'static,
    ) -> bool
    where
        T: PartialEq + Send + 'static,
    {
        let (asked, key) = Self::keys(app, params);
        let mut changed = false;
        if let Some((beside, result)) = self.answered(Some(std::time::Duration::ZERO))
            && beside.key == key
            && beside.finding
        {
            changed = self.found(beside.key, beside.asked, result);
        }
        if self.key == Some(key) || self.beside.is_some() {
            return changed;
        }
        self.beside = Some(Beside { key, asked, tool: None, finding: true, since: web_time::Instant::now(), answer: Self::start(app, make) });
        match self.answered(wait_for_answer()) {
            Some((beside, result)) => self.found(beside.key, beside.asked, result),
            None => changed,
        }
    }

    /// What was worked out, with a number that changes when it does.
    fn get(&self) -> Option<(u64, &T)> {
        self.key?;
        Some((self.number, self.result.as_ref().ok()?))
    }

    fn trouble(&self) -> Option<&str> {
        self.result.as_ref().err().map(String::as_str)
    }
}

/// Operations selected in the browser, for Simulate and Post to take (decision 0074 of the CAM work): their setup, their ids
/// in its order, how many it has that are not suppressed, and whether the form takes them (0) or every operation (1). Opened
/// from the ribbon, a form takes every operation, as before, and offers them; from an operation's menu, it takes them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Chosen {
    pub setup: String,
    pub ids: Vec<String>,
    pub all: usize,
    pub take: usize,
}

impl Chosen {
    /// What is selected in the browser now (the browser keeps it to one setup's): none where nothing is.
    pub(crate) fn of(app: &SolveApp) -> Option<Chosen> {
        let data = manufacture_data(&app.session.doc).ok()?;
        data.setups.iter().find_map(|setup| {
            let ids: Vec<String> = setup.operations.iter().filter(|op| super::operation_selected(app, &op.id)).map(|op| op.id.clone()).collect();
            let all = setup.operations.iter().filter(|op| !op.suppressed).count();
            (!ids.is_empty()).then(|| Chosen { setup: setup.id.clone(), ids, all, take: 1 })
        })
    }

    /// The ids to take while the setup shown is theirs and the selection is what is taken.
    pub(crate) fn only(&self, setup: &str) -> Option<&[String]> {
        (self.setup == setup && self.take == 0).then_some(self.ids.as_slice())
    }

    /// The row choosing between them and every operation, while the setup shown is theirs.
    fn row(&mut self, ui: &mut egui::Ui, setup: &str) {
        if self.setup != setup {
            return;
        }
        let selected = solidcraft_ui_text::format("manufacture.selection_selected", &[("count", &self.ids.len().to_string())]);
        let labels = [selected.as_str(), tr("manufacture.selection_every")];
        helped(ui, "manufacture.help_selection", |ui| {
            ui_kit::choice_row(ui, tr("manufacture.selection_operations"), "manufacture_selection", &mut self.take, &labels)
        });
    }

    /// What to say of a selection taken that is not all the setup's operations.
    fn note(&self, setup: &str) -> Option<String> {
        let taken = self.only(setup)?.len();
        (taken < self.all)
            .then(|| solidcraft_ui_text::format("manufacture.selection_from_raw", &[("count", &taken.to_string()), ("all", &self.all.to_string())]))
    }
}

/// Simulate or Post, open, takes the operations selected in the browser (opened from an operation's menu, decision 0074
/// of the CAM work).
pub(super) fn take_selected(app: &mut SolveApp) {
    let chosen = match app.manufacture_workspace.dialog.as_mut() {
        Some(Dialog::Simulate(form)) => form.chosen.as_mut(),
        Some(Dialog::Post(form)) => form.chosen.as_mut(),
        _ => None,
    };
    if let Some(chosen) = chosen {
        chosen.take = 0;
    }
}

/// One of the design's setups for a form to offer.
struct SetupChoice {
    id: String,
    name: String,
    /// The name with its work offset, as the Browser shows it.
    label: String,
}

/// The design's setups, and the one the viewport draws.
fn setups(app: &SolveApp) -> (Vec<SetupChoice>, usize) {
    let Ok(data) = manufacture_data(&app.session.doc) else { return (Vec::new(), 0) };
    let list: Vec<SetupChoice> = data
        .setups
        .iter()
        .map(|s| SetupChoice { id: s.id.clone(), name: s.name.clone(), label: format!("{} (G{})", s.name, 53 + u32::from(s.work_offset)) })
        .collect();
    let active = app.manufacture_workspace.active_setup.as_deref();
    let at = list.iter().position(|s| Some(s.id.as_str()) == active).unwrap_or(0);
    (list, at)
}

/// Where the tool called `reference` is in the list of an operation's form. An operation's form
/// opens with its own tool or not at all: at another place the operation would be changed to
/// another tool with nothing said.
fn kept_tool(tools: &[ToolChoice], reference: u32) -> Result<usize, String> {
    let at = tools.iter().position(|t| t.reference == reference);
    at.ok_or_else(|| format!("the operation's tool {reference} is not in the list of its form: choose its tool with cam.op.edit"))
}

/// What a form's list calls each of `tools`, as far as it takes to tell them apart: its number and
/// its name, then its kind as well, then which of those that are alike it is.
fn tool_labels(tools: &[ToolChoice]) -> Vec<String> {
    let mut labels: Vec<String> = tools.iter().map(|t| format!("T{} {}", t.number, t.name)).collect();
    let more: [fn(&ToolChoice, usize) -> String; 2] = [|t, _| library::LibraryForm::kind_label(&t.kind), |_, which| which.to_string()];
    for more in more {
        let mut having: BTreeMap<String, usize> = BTreeMap::new();
        for label in &labels {
            *having.entry(label.clone()).or_default() += 1;
        }
        let mut before: BTreeMap<String, usize> = BTreeMap::new();
        for (tool, label) in tools.iter().zip(&mut labels) {
            if having.get(label).is_some_and(|count| *count > 1) {
                let which = before.entry(label.clone()).or_default();
                *which += 1;
                *label = format!("{label} ({})", more(tool, *which));
            }
        }
    }
    labels
}

/// Add Tool: one of the design's tools.
pub(crate) struct ToolForm {
    pub number: u32,
    /// The name typed; empty for the diameter and the kind ("10 mm Flat end mill").
    pub name: String,
    pub kind: usize,
    /// Lengths in mm.
    pub diameter: f64,
    pub corner_radius: f64,
    pub flutes: u32,
    typed_flutes: bool,
    pub flute_length: f64,
    pub overall_length: f64,
    /// Degrees, for a drill, a spot drill or a chamfer mill: the kind's usual angle until typed.
    pub tip_angle: f64,
    typed_tip_angle: bool,
    /// The flat at a chamfer mill's tip, mm across.
    pub tip_flat: f64,
    /// mm a turn, for a tap.
    pub pitch: f64,
    pub coolant: usize,
    /// m/min: what the speed goes by until one is typed ([`ToolForm::surface`]).
    pub surface_speed: f64,
    /// mm a tooth.
    pub chip_load: f64,
    /// The speed operations start from with it, rev/min, once typed: it and the surface speed are
    /// one number at the tool's diameter, and the one typed last is held ([`ToolForm::speed`]).
    pub rpm: f64,
    pub typed_rpm: bool,
    /// What to check where other tools have its number, as it is typed.
    taken: Worked<Option<String>>,
    /// The tool being changed, when the form changes one, by its reference.
    editing: Option<Edited>,
    pub error: Option<String>,
    /// Whether the form asks to be a lathe's tool's instead (decision 0077 of the CAM work).
    pub to_lathe: bool,
}

impl ToolForm {
    /// Add Tool opened from an operation's form: set to `kind` (a word of [`KINDS`]), a face mill 50
    /// mm across (2 in).
    pub fn for_kind(app: &SolveApp, kind: &str) -> ToolForm {
        let mut form = ToolForm::new(app);
        form.kind = KINDS.iter().position(|known| known.0 == kind).unwrap_or(0);
        (form.flutes, form.tip_angle) = (form.usual_flutes(), form.usual_tip_angle());
        if kind == "face_mill" {
            let inch = imperial(&super::units(app));
            (form.diameter, form.corner_radius, form.flute_length) = if inch { (50.8, 0.79375, 6.35) } else { (50.0, 1.0, 6.0) };
        }
        form
    }

    /// A flat end mill at the first free tool number: 10 mm, or half an inch in inches.
    pub fn new(app: &SolveApp) -> ToolForm {
        let used: Vec<u32> = manufacture_data(&app.session.doc).map(|d| d.tools.iter().map(|t| t.number).collect()).unwrap_or_default();
        let number = (1..=99_999).find(|n| !used.contains(n)).unwrap_or(1);
        let inch = imperial(&super::units(app));
        let (diameter, corner_radius, flute_length, overall_length) = if inch { (12.7, 0.79375, 31.75, 76.2) } else { (10.0, 1.0, 22.0, 72.0) };
        ToolForm {
            number,
            name: String::new(),
            kind: 0,
            diameter,
            corner_radius,
            flutes: 3,
            typed_flutes: false,
            flute_length,
            overall_length,
            tip_angle: 118.0,
            typed_tip_angle: false,
            tip_flat: 0.0,
            // 20 threads an inch, or 1 mm.
            pitch: if inch { 1.27 } else { 1.0 },
            coolant: 0,
            // 650 ft/min and 0.002 in a tooth, or 200 m/min and 0.05 mm.
            surface_speed: if inch { 198.12 } else { 200.0 },
            chip_load: if inch { 0.0508 } else { 0.05 },
            rpm: 0.0,
            typed_rpm: false,
            taken: Worked::new(),
            editing: None,
            error: None,
            to_lathe: false,
        }
    }

    /// The form for changing the design's tool called `reference`; why not, when it has no such tool or the
    /// tool is of a kind Add Tool does not offer (one from a tool library file).
    pub fn edit(app: &SolveApp, reference: u32) -> Result<ToolForm, String> {
        let data = manufacture_data(&app.session.doc)?;
        let tool = data.tool(reference).map_err(|e| e.to_string())?;
        let number = tool.number;
        let base = serde_json::to_value(tool).map_err(|e| e.to_string())?;
        let kind =
            KINDS.iter().position(|k| Some(k.0) == base["kind"].as_str()).ok_or_else(|| tr("manufacture.edit_unsupported_tool").to_string())?;
        let coolant = COOLANTS.iter().position(|c| Some(c.0) == base["coolant"].as_str()).unwrap_or(0);
        let data = tool.cutting_data.first();
        let inch = imperial(&super::units(app));
        Ok(ToolForm {
            number,
            name: tool.name.clone(),
            kind,
            diameter: tool.geometry.diameter,
            corner_radius: tool.geometry.corner_radius,
            flutes: tool.flutes,
            typed_flutes: true,
            flute_length: tool.geometry.flute_length,
            overall_length: tool.geometry.overall_length,
            tip_angle: if tool.geometry.tip_angle > 0.0 { tool.geometry.tip_angle.to_degrees() } else { 118.0 },
            typed_tip_angle: true,
            tip_flat: tool.geometry.tip_diameter,
            pitch: if tool.geometry.thread_pitch > 0.0 { tool.geometry.thread_pitch } else { 1.0 },
            coolant,
            surface_speed: data.map_or(if inch { 198.12 } else { 200.0 }, |c| c.surface_speed),
            chip_load: data.map_or(if inch { 0.0508 } else { 0.05 }, |c| c.chip_load),
            rpm: tool.overrides.rpm.unwrap_or(0.0),
            typed_rpm: tool.overrides.rpm.is_some(),
            to_lathe: false,
            taken: Worked::new(),
            editing: Some(Edited { id: json!(tool.reference()), title: format!("T{number} {}", tool.name), base, ..Edited::default() }),
            error: None,
        })
    }

    /// The tool's speed, rev/min: the one typed, else what its surface speed is at its diameter.
    pub fn speed(&self) -> f64 {
        if self.typed_rpm {
            return self.rpm;
        }
        let rpm = self.surface_speed * 1000.0 / (std::f64::consts::PI * self.diameter);
        if rpm.is_finite() { rpm.clamp(0.0, MAX_RPM).round() } else { 0.0 }
    }

    /// Types the speed; 0 goes back to the surface speed.
    pub fn set_speed(&mut self, rpm: f64) {
        (self.rpm, self.typed_rpm) = (rpm, rpm > 0.0);
    }

    /// The tool's surface speed, m/min: the one typed, or what a speed typed since is at its
    /// diameter, within what a tool may have.
    pub fn surface(&self) -> f64 {
        let speed = std::f64::consts::PI * self.diameter * self.rpm / 1000.0;
        if self.typed_rpm && speed.is_finite() && speed > 0.0 { speed.clamp(0.1, 10_000.0) } else { self.surface_speed }
    }

    fn pointed(&self) -> bool {
        matches!(word(&KINDS, self.kind), "drill" | "spot_drill" | "chamfer_mill")
    }

    /// The angle at the tip a tool of this kind usually has, degrees, until one is typed.
    fn usual_tip_angle(&self) -> f64 {
        if word(&KINDS, self.kind) == "chamfer_mill" { 90.0 } else { 118.0 }
    }

    /// The flutes a tool of this kind usually has, until the number is typed.
    fn usual_flutes(&self) -> u32 {
        match word(&KINDS, self.kind) {
            "drill" | "spot_drill" => 2,
            "chamfer_mill" => 4,
            "face_mill" => 5,
            "reamer" => 6,
            _ => 3,
        }
    }

    /// The name the tool gets when none is typed: its diameter in the design's `units` and its kind.
    fn usual_name(&self, units: &str) -> String {
        format!("{} {}", plain_length(self.diameter, units), labels(&KINDS).get(self.kind).copied().unwrap_or(""))
    }

    /// The `cam.tool.create` parameters, the tool named in the design's `units` when no name is
    /// typed; or `cam.tool.edit`'s, the tool as the design keeps it with the form's fields put in
    /// (its holder, offsets that are not its number, any more cutting data it has and a feed of its
    /// own stay as they are).
    pub fn params(&self, units: &str) -> Value {
        let kind = word(&KINDS, self.kind);
        let name = match self.name.trim() {
            "" => self.usual_name(units),
            typed => typed.to_string(),
        };
        let shown =
            json!({"material": ANY_MATERIAL, "surface_speed": self.surface(), "chip_load": self.chip_load, "plunge_factor": 0.5, "ramp_factor": 0.5});
        let Some(edited) = &self.editing else {
            let corner_radius = match kind {
                "bull_nose_end_mill" => self.corner_radius,
                "ball_end_mill" => 0.5 * self.diameter,
                _ => 0.0,
            };
            return json!({"tool": {
                "number": self.number, "name": name, "kind": kind,
                "geometry": {
                    "diameter": self.diameter, "corner_radius": corner_radius, "flute_length": self.flute_length, "shoulder_length": 0.0,
                    "overall_length": self.overall_length, "shank_diameter": self.diameter,
                    "tip_angle": if self.pointed() { self.tip_angle.to_radians() } else { 0.0 },
                    "tip_diameter": if kind == "chamfer_mill" { self.tip_flat } else { 0.0 },
                    "thread_pitch": if matches!(kind, "tap" | "thread_mill") { self.pitch } else { 0.0 }
                },
                "flutes": self.flutes,
                "holder": {"stick_out": self.overall_length.min(self.flute_length + 10.0), "segments": []},
                "length_offset": self.number, "diameter_offset": self.number,
                "coolant": word(&COOLANTS, self.coolant),
                "cutting_data": [shown],
                "overrides": {"rpm": self.typed_rpm.then_some(self.rpm), "feed": null}
            }});
        };
        let mut tool = edited.base.clone();
        let same_kind = tool["kind"].as_str() == Some(kind);
        let was = tool["geometry"].clone();
        let geometry = &mut tool["geometry"];
        // A shank that was the tool's own diameter follows it.
        if was["shank_diameter"] == was["diameter"] {
            geometry["shank_diameter"] = json!(self.diameter);
        }
        geometry["diameter"] = json!(self.diameter);
        geometry["corner_radius"] = match kind {
            "bull_nose_end_mill" => json!(self.corner_radius),
            "ball_end_mill" => json!(0.5 * self.diameter),
            _ if same_kind => was["corner_radius"].clone(),
            _ => json!(0.0),
        };
        geometry["flute_length"] = json!(self.flute_length);
        geometry["overall_length"] = json!(self.overall_length);
        // The angle as kept, unless it was changed: degrees and back would move its last digit.
        let kept_angle = was["tip_angle"].as_f64().filter(|kept| same_kind && (kept.to_degrees() - self.tip_angle).abs() < 1e-9);
        geometry["tip_angle"] = match (self.pointed(), kept_angle) {
            (true, Some(kept)) => json!(kept),
            (true, None) => json!(self.tip_angle.to_radians()),
            (false, _) if same_kind => was["tip_angle"].clone(),
            (false, _) => json!(0.0),
        };
        geometry["tip_diameter"] = match kind {
            "chamfer_mill" => json!(self.tip_flat),
            _ if same_kind => was["tip_diameter"].clone(),
            _ => json!(0.0),
        };
        geometry["thread_pitch"] = match kind {
            "tap" | "thread_mill" => json!(self.pitch),
            _ if same_kind => was["thread_pitch"].clone(),
            _ => json!(0.0),
        };
        // Offsets that were its number go with it; any others were given it on purpose.
        for offset in ["length_offset", "diameter_offset"] {
            if tool[offset] == tool["number"] {
                tool[offset] = json!(self.number);
            }
        }
        tool["number"] = json!(self.number);
        tool["name"] = json!(name);
        tool["kind"] = json!(kind);
        tool["flutes"] = json!(self.flutes);
        tool["coolant"] = json!(word(&COOLANTS, self.coolant));
        if tool["holder"]["stick_out"].as_f64().is_some_and(|out| out > self.overall_length) {
            tool["holder"]["stick_out"] = json!(self.overall_length);
        }
        // The settings shown are its first cutting data, or the first it gets; any more stays.
        let mut data = tool["cutting_data"].as_array().cloned().unwrap_or_default();
        match data.first_mut() {
            Some(first) => {
                for key in ["surface_speed", "chip_load"] {
                    first[key] = shown[key].clone();
                }
            }
            None => data.push(shown),
        }
        tool["cutting_data"] = Value::Array(data);
        tool["overrides"]["rpm"] = json!(self.typed_rpm.then_some(self.rpm));
        json!({"number": edited.id, "tool": tool})
    }

    /// Runs the command: the form again, with the reason, when it refuses.
    pub fn accept(mut self, app: &mut SolveApp) -> Option<ToolForm> {
        let params = self.params(&super::units(app));
        let command = if self.editing.is_some() { "cam.tool.edit" } else { "cam.tool.create" };
        match app.run(command, params) {
            Ok(made) => {
                // A form that opened Add Tool takes the tool made when it comes back.
                if self.editing.is_none() {
                    app.manufacture_workspace.made_tool = made.get("reference").and_then(Value::as_u64).and_then(|made| u32::try_from(made).ok());
                }
                None
            }
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<ToolForm> {
        let own = self.editing.as_ref().and_then(|edited| edited.id.as_u64()).and_then(|own| u32::try_from(own).ok());
        let number = self.number;
        self.taken.refresh(app, &json!(number), || Ok(manufacture_number_note(&app.session.doc, number, own)));
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (title, ok) = window_words(&self.editing, "cmd.cam_tool_create");
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_tool"), "cam_tool", &title)
            .placed(pivot, at)
            .cards(TOOL_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), None)
            .show(ctx, true, |ui| {
                // The tool as it is typed stands beside its fields, where there is room for both.
                let t = solidcraft_theme::Tokens::get();
                let picture = TOOL_PICTURE * t.form_card_width;
                let fields = ui.available_width() - picture - t.space_12;
                if fields < t.form_card_width {
                    self.fields(ui, units, decimals);
                } else {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = t.space_12;
                        let beside = ui
                            .vertical(|ui| {
                                ui.set_width(fields);
                                self.fields(ui, units, decimals);
                            })
                            .response
                            .rect;
                        if let Some(shape) = manufacture_tool_shape(&self.params(units)["tool"]) {
                            library::standing_outline(ui, &shape, egui::vec2(picture, beside.height()));
                        }
                    });
                }
                if let Some((_, Some(taken))) = self.taken.get() {
                    let taken = in_units(ui, taken);
                    ui_kit::status_line(ui, &taken, ui_kit::StatusTone::Warning);
                }
                refusal(ui, self.error.as_deref());
            });
        match action {
            ui_kit::Action::Ok => self.accept(app),
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }

    fn fields(&mut self, ui: &mut egui::Ui, units: &str, decimals: u8) {
        let (mut kinds, coolants) = (labels(&KINDS), labels(&COOLANTS));
        // After the milling kinds, a lathe's tool: the form for one (decision 0077 of the CAM work).
        if self.editing.is_none() {
            kinds.push(tr("manufacture.kind_turning"));
        }
        helped(ui, "manufacture.help_tool_number", |ui| {
            ui_kit::row(ui, tr("manufacture.tool_number"), |ui| ui_kit::whole_number_field(ui, &mut self.number, 1..=99_999, ""))
        });
        let usual_name = self.usual_name(units);
        helped_named(ui, tr_label("Name"), "manufacture.help_tool_name", |ui| ui_kit::text_field(ui, &mut self.name, &usual_name));
        let kind = self.kind;
        helped(ui, "manufacture.help_tool_type", |ui| ui_kit::choice_row(ui, tr_label("Type"), "manufacture_tool_kind", &mut self.kind, &kinds));
        if self.kind >= KINDS.len() {
            (self.kind, self.to_lathe) = (kind, true);
        }
        if self.kind != kind && !self.typed_flutes {
            self.flutes = self.usual_flutes();
        }
        if self.kind != kind && !self.typed_tip_angle {
            self.tip_angle = self.usual_tip_angle();
        }
        helped(ui, "manufacture.help_tool_diameter", |ui| {
            ui_kit::row(ui, tr("ui.diameter"), |ui| ui_kit::length_field(ui, &mut self.diameter, units, decimals))
        });
        if word(&KINDS, self.kind) == "bull_nose_end_mill" {
            helped(ui, "manufacture.help_tool_corner_radius", |ui| {
                ui_kit::row(ui, tr("manufacture.tool_corner_radius"), |ui| ui_kit::length_field(ui, &mut self.corner_radius, units, decimals))
            });
        }
        if self.pointed() {
            self.typed_tip_angle |= helped(ui, "manufacture.help_tool_tip_angle", |ui| {
                ui_kit::row(ui, tr("manufacture.tool_tip_angle"), |ui| ui_kit::angle_field(ui, &mut self.tip_angle))
            })
            .changed();
        }
        if word(&KINDS, self.kind) == "chamfer_mill" {
            helped(ui, "manufacture.help_tool_tip_flat", |ui| {
                ui_kit::row(ui, tr("manufacture.tool_tip_flat"), |ui| ui_kit::length_field(ui, &mut self.tip_flat, units, decimals))
            });
        }
        if matches!(word(&KINDS, self.kind), "tap" | "thread_mill") {
            helped(ui, "manufacture.help_tool_pitch", |ui| {
                ui_kit::row(ui, tr("manufacture.tool_thread_pitch"), |ui| ui_kit::length_field(ui, &mut self.pitch, units, decimals))
            });
        }
        let flutes = helped(ui, "manufacture.help_tool_flutes", |ui| {
            ui_kit::row(ui, tr("manufacture.tool_flutes"), |ui| ui_kit::whole_number_field(ui, &mut self.flutes, 1..=1000, ""))
        });
        if flutes.changed() {
            self.typed_flutes = true;
        }
        helped(ui, "manufacture.help_tool_flute_length", |ui| {
            ui_kit::row(ui, tr("manufacture.tool_flute_length"), |ui| ui_kit::length_field(ui, &mut self.flute_length, units, decimals))
        });
        helped(ui, "manufacture.help_tool_overall_length", |ui| {
            ui_kit::row(ui, tr("manufacture.tool_overall_length"), |ui| ui_kit::length_field(ui, &mut self.overall_length, units, decimals))
        });
        helped(ui, "manufacture.help_tool_coolant", |ui| {
            ui_kit::choice_row(ui, tr("manufacture.tool_coolant"), "manufacture_tool_coolant", &mut self.coolant, &coolants)
        });
        ui.add_space(6.0);
        ui_kit::text(ui, tr("manufacture.tool_cutting_data"), ui_kit::Text::Heading("manufacture_tool_cutting_data"));
        // One number two ways: typing either sets the other, at the tool's diameter.
        let (mut rpm, mut surface) = (self.speed(), self.surface());
        let typed = helped(ui, "manufacture.help_tool_rpm", |ui| {
            ui_kit::row(ui, tr("manufacture.tool_rpm"), |ui| ui_kit::number_field(ui, &mut rpm, 0.0..=MAX_RPM, 10.0, " rpm"))
        });
        if typed.changed() {
            self.set_speed(rpm);
        }
        if helped_row(ui, "manufacture.tool_surface_speed", "manufacture.help_tool_surface_speed", |ui| surface_speed_field(ui, &mut surface, units))
        {
            (self.surface_speed, self.typed_rpm) = (surface, false);
        }
        helped(ui, "manufacture.help_tool_chip_load", |ui| {
            ui_kit::row(ui, tr("manufacture.tool_chip_load"), |ui| ui_kit::length_field(ui, &mut self.chip_load, units, decimals.max(3)))
        });
    }
}

/// A file name from `words`: letters, digits and `_` kept, every run of anything else one `-`;
/// `fallback` when nothing is left.
fn file_name(words: &str, fallback: &str, extension: &str) -> String {
    let plain: String = words.chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '-' }).collect();
    let plain = plain.split('-').filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-");
    format!("{}.{extension}", if plain.is_empty() { fallback } else { plain.as_str() })
}

/// Export Tool Library: asks where to save and writes the design's tools there as a tool library
/// file, for another design or machine to import. The save prompt asks before replacing a file.
fn export_library(app: &mut SolveApp) {
    if manufacture_data(&app.session.doc).is_ok_and(|data| data.tools.is_empty()) {
        app.set_status(tr("manufacture.library_no_tools"), true);
        return;
    }
    let name = file_name(&format!("{} tools", app.session.doc.name), "tools", "json");
    app.pick_save(&name, &["json"], |app, path| {
        let Some(path) = path else { return };
        // A refusal (a file that is not .json) is on the status line already.
        if let Ok(written) = app.run("cam.library.export", json!({"path": path, "overwrite": true})) {
            let tools = written.get("tools").and_then(Value::as_u64).unwrap_or(0).to_string();
            app.set_status(solidcraft_ui_text::format("manufacture.library_exported", &[("tools", &tools), ("path", &path)]), false);
        }
    });
}

/// Setup Sheet: asks where to save and writes there the sheet of the setup the viewport draws, a
/// page for the shop. The save prompt asks before replacing a file.
fn save_sheet(app: &mut SolveApp) {
    let (list, at) = setups(app);
    let Some(setup) = list.get(at).map(|setup| setup.id.clone()) else {
        app.set_status(tr("manufacture.no_setup"), true);
        return;
    };
    let name = file_name(&format!("{} setup sheet", app.session.doc.name), "setup-sheet", "html");
    app.pick_save(&name, &["html"], move |app, path| {
        let Some(path) = path else { return };
        // A refusal is on the status line already.
        let units = if imperial(&super::units(app)) { "inch" } else { "mm" };
        if app.run("cam.setup.sheet", json!({"setup": setup, "path": path, "overwrite": true, "units": units})).is_ok() {
            app.set_status(solidcraft_ui_text::format("manufacture.sheet_saved", &[("path", &path)]), false);
        }
    });
}

/// Import Tools: copies tools from a tool library file into the design.
pub(crate) struct ImportForm {
    /// The library file.
    pub path: String,
    /// What the file holds, each tool compared with the design's.
    listed: Worked<CamLibraryTools>,
    /// The places in the file of the tools ticked: several may have one number.
    pub picked: std::collections::BTreeSet<usize>,
    /// The listing the ticks were last set for: a new listing ticks its new tools.
    ticked_for: Option<u64>,
    pub error: Option<String>,
}

impl ImportForm {
    pub fn new() -> ImportForm {
        ImportForm { path: String::new(), listed: Worked::new(), picked: Default::default(), ticked_for: None, error: None }
    }

    /// The library's name and its tools, once a file is read.
    pub fn library(&self) -> Option<&CamLibraryTools> {
        self.listed.get().map(|(_, library)| library)
    }

    /// Reads the file again when the path or the design changed. A new listing starts with its
    /// new tools ticked; a tool that differs from the design's is only updated, and one whose number
    /// another has only added, when ticked by hand.
    fn refresh(&mut self, app: &SolveApp) {
        let path = self.path.trim().to_string();
        let read = || if path.is_empty() { Err(String::new()) } else { manufacture_library(&app.session.doc, &path) };
        if self.listed.refresh(app, &json!(path), read) {
            self.error = None;
        }
        let listing = self.listed.get().map(|(key, _)| key);
        if self.ticked_for != listing {
            self.ticked_for = listing;
            let new = |library: &CamLibraryTools| library.tools.iter().filter(|t| t.status == CamLibraryToolStatus::New).map(|t| t.place).collect();
            self.picked = self.library().map(new).unwrap_or_default();
        }
    }

    /// The `cam.library.import` parameters: the tools ticked that the design does not already
    /// have as they are, updating the design's where a ticked one differs.
    pub fn params(&self) -> Value {
        let tools = self.library().map(|library| library.tools.as_slice()).unwrap_or_default();
        let ticked =
            |status: CamLibraryToolStatus| tools.iter().filter(move |t| t.status == status && self.picked.contains(&t.place)).map(|t| t.place);
        let differing: Vec<usize> = ticked(CamLibraryToolStatus::Differs).collect();
        let added = ticked(CamLibraryToolStatus::New).chain(ticked(CamLibraryToolStatus::Beside));
        let mut places: Vec<usize> = added.chain(differing.iter().copied()).collect();
        places.sort_unstable();
        json!({"path": self.path.trim(), "places": places, "replace": !differing.is_empty()})
    }

    fn anything_to_import(&self) -> bool {
        self.params()["places"].as_array().is_some_and(|places| !places.is_empty())
    }

    /// Runs the command and says what it did on the status line: the form again, with the reason,
    /// when it refuses.
    pub fn accept(mut self, app: &mut SolveApp) -> Option<ImportForm> {
        self.refresh(app);
        if !self.anything_to_import() {
            return Some(self);
        }
        match app.run("cam.library.import", self.params()) {
            Ok(done) => {
                let count = |key: &str| done.get(key).and_then(Value::as_array).map_or(0, Vec::len).to_string();
                let mut said =
                    solidcraft_ui_text::format("manufacture.library_imported", &[("added", &count("added")), ("updated", &count("updated"))]);
                // What to check, where tools share their numbers now.
                for note in done.get("notes").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                    said = format!("{said}. {note}");
                }
                app.set_status(said, false);
                None
            }
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<ImportForm> {
        self.refresh(app);
        // Each tool as a line: what it is, and how it compares with the design's.
        let lines: Vec<(usize, CamLibraryToolStatus, String)> = self
            .library()
            .map(|library| library.tools.as_slice())
            .unwrap_or_default()
            .iter()
            .map(|t| {
                let status = tr(match t.status {
                    CamLibraryToolStatus::New => "manufacture.library_new",
                    CamLibraryToolStatus::Beside => "manufacture.library_beside",
                    CamLibraryToolStatus::Unclear => "manufacture.library_unclear",
                    CamLibraryToolStatus::Same => "manufacture.library_same",
                    CamLibraryToolStatus::Differs => "manufacture.library_differs",
                });
                let (number, diameter) = (t.number.to_string(), format_length(t.diameter, units, decimals));
                let line = solidcraft_ui_text::format(
                    "manufacture.library_tool",
                    &[("number", &number), ("name", &t.name), ("diameter", &diameter), ("status", status)],
                );
                (t.place, t.status, line)
            })
            .collect();
        let named = self.library().map(|library| library.name.clone());
        let ready = self.anything_to_import();
        let mut browse = false;
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_import"), "library", tr("cmd.cam_library_import"))
            .placed(pivot, at)
            .fields()
            .actions(tr("manufacture.library_import"), tr("ui.cancel"), None)
            .show(ctx, ready, |ui| {
                ui_kit::text_row(ui, tr("manufacture.library_file"), &mut self.path, tr("manufacture.library_file_hint"));
                browse = ui_kit::text_button(ui, tr("manufacture.library_browse"), true).clicked();
                match (&named, self.listed.trouble()) {
                    (Some(name), _) => {
                        ui_kit::text(ui, name, ui_kit::Text::Heading("manufacture_library_name"));
                        if lines.is_empty() {
                            ui_kit::text(ui, tr("manufacture.library_empty"), ui_kit::Text::Note("manufacture_library_empty"));
                        }
                        for (place, status, line) in &lines {
                            if matches!(status, CamLibraryToolStatus::Same | CamLibraryToolStatus::Unclear) {
                                ui_kit::text(ui, line, ui_kit::Text::Note("manufacture_library_same"));
                                continue;
                            }
                            let mut ticked = self.picked.contains(place);
                            if ui_kit::checkbox(ui, line, &mut ticked).changed() {
                                if ticked {
                                    self.picked.insert(*place);
                                } else {
                                    self.picked.remove(place);
                                }
                            }
                        }
                    }
                    (None, Some(why)) if !why.is_empty() => refusal(ui, Some(why)),
                    _ => {
                        ui_kit::text(ui, tr("manufacture.library_choose"), ui_kit::Text::Note("manufacture_library_choose"));
                    }
                }
                refusal(ui, self.error.as_deref());
            });
        if browse {
            // The system's prompt: the form stays, and takes the file chosen when there is one.
            app.pick_open_for(&["json"], |app, path| {
                if let (Some(path), Some(Dialog::Import(form))) = (path, app.manufacture_workspace.dialog.as_mut()) {
                    form.path = path;
                }
            });
        }
        match action {
            ui_kit::Action::Ok => self.accept(app),
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}

/// New Setup: how the part is held and where its work origin is.
pub(crate) struct SetupForm {
    /// The tab open: what is machined and where its zero is, the stock, the program's own settings.
    pub tab: form_tabs::SetupTab,
    /// The name typed; empty for the command's own ("Setup 2").
    pub name: String,
    /// Stock beyond the model, mm: on each side, on top and underneath.
    pub side: f64,
    pub top: f64,
    pub bottom: f64,
    /// Which of the machines this version knows the setup is on (`solidcraft_engine::cmd::BUILTIN_MACHINES`):
    /// the generic mill first.
    pub machine: usize,
    /// Whether the machine was a lathe when the stock's rows were last set for one (decision 0076 of the CAM work): another
    /// kind of machine picked sets them as that kind's are at first.
    was_lathe: bool,
    /// How high above the stock's top the tool travels between cuts and operations (clearance)
    /// and how high it lifts within one (retract), mm.
    pub clearance: f64,
    pub retract: f64,
    /// One of the stock's points ([`ORIGINS`]), or after them the one in `own`.
    pub origin: usize,
    /// An origin that is none of the stock's points: the one selected, or the one a setup being
    /// changed has.
    own: Option<OwnOrigin>,
    /// Whether the form waits for the origin to be clicked on the model or on a sketch.
    pub selecting: bool,
    /// How the work offset is turned from the model's axes (decision 0064 of the CAM work).
    pub turn: Turn,
    /// Whether the form waits for a flat face to be clicked, for the work offset's Z.
    pub selecting_z: bool,
    /// Whether the form waits for a straight edge to be clicked, for the work offset's X.
    pub selecting_x: bool,
    /// Why what was clicked last can't be the origin.
    not_taken: Option<String>,
    /// 0 for G54 up to 5 for G59.
    pub work_offset: usize,
    /// The name the command gives the setup when none is typed.
    usual_name: String,
    /// The design's bodies, each with whether the setup machines it; also a body the setup lists
    /// that is gone from the design.
    pub bodies: Vec<(SetupBody, bool)>,
    /// Whether the setup keeps the bodies ticked, by their names: a new one does. One that lists
    /// none machines every body that is shown, until a body is ticked or unticked or it is told
    /// to keep the ones it has (decision 0055 of the CAM work).
    pub list_bodies: bool,
    /// The design's bodies as they were found.
    found: Worked<Vec<SetupBody>>,
    /// Where the setup would sit on the model.
    placed: Worked<Placement>,
    /// The setup being changed, when the form changes one.
    editing: Option<Edited>,
    pub error: Option<String>,
}

/// How a setup's work offset is turned from the model's axes (decision 0064 of the CAM work): its Z
/// and X, each along one of the model's six axis directions, in model coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Turn {
    pub z: [f64; 3],
    pub x: [f64; 3],
}

impl Default for Turn {
    fn default() -> Turn {
        Turn { z: [0.0, 0.0, 1.0], x: [1.0, 0.0, 0.0] }
    }
}

impl Turn {
    /// Turned over, for a part's second side: Z the other way, X kept (so Y the other way too).
    pub fn flipped(self) -> Turn {
        // (0 stays 0, not -0.)
        Turn { z: self.z.map(|v| if v == 0.0 { 0.0 } else { -v }), ..self }
    }

    /// A quarter turn about Z, anticlockwise seen from above: X goes where Y was.
    /// With Z straight out of a face (`z`, the model's axis direction it is along): X kept where it is
    /// square to it, else the first of the model's +X, +Y and +Z that is.
    pub fn with_z(self, z: [f64; 3]) -> Turn {
        let square = |x: [f64; 3]| (z[0] * x[0] + z[1] * x[1] + z[2] * x[2]).abs() < 1e-9;
        let x = if square(self.x) {
            self.x
        } else {
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].into_iter().find(|x| square(*x)).unwrap_or(self.x)
        };
        Turn { z, x }
    }

    /// With X along an edge (`x`, the model's axis direction it is along, either way): the way along it X pointed
    /// before where it can be, else the model's positive way; `None` where the edge is not square to Z.
    pub fn with_x(self, x: [f64; 3]) -> Option<Turn> {
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        if dot(self.z, x).abs() > 1e-9 {
            return None;
        }
        let way = dot(self.x, x);
        let back = way < -1e-9 || (way.abs() <= 1e-9 && x.iter().sum::<f64>() < 0.0);
        // (0 stays 0, not -0.)
        let x = if back { x.map(|v| if v == 0.0 { 0.0 } else { -v }) } else { x };
        Some(Turn { x, ..self })
    }

    pub fn rotated(self) -> Turn {
        let [zx, zy, zz] = self.z;
        let [xx, xy, xz] = self.x;
        Turn { x: [zy * xz - zz * xy, zz * xx - zx * xz, zx * xy - zy * xx], ..self }
    }

    pub fn is_model(&self) -> bool {
        *self == Turn::default()
    }

    /// As a setup keeps it.
    fn params(&self) -> Value {
        if self.is_model() { json!({"kind": "model"}) } else { json!({"kind": "explicit", "z": self.z, "x": self.x}) }
    }

    /// A setup's orientation as the form can show it: the model's, or turned square to it.
    fn kept(orientation: &Value) -> Option<Turn> {
        match orientation["kind"].as_str()? {
            "model" => Some(Turn::default()),
            "explicit" => {
                let axis = |v: &Value| -> Option<[f64; 3]> {
                    let v: [f64; 3] = serde_json::from_value(v.clone()).ok()?;
                    axis_name(v).map(|_| v)
                };
                Some(Turn { z: axis(&orientation["z"])?, x: axis(&orientation["x"])? })
            }
            _ => None,
        }
    }

    /// In words: the model's axes, or which of the model's its Z and X run along.
    fn words(&self) -> String {
        match (self.is_model(), axis_name(self.z), axis_name(self.x)) {
            (true, ..) => tr("manufacture.orientation_model").to_string(),
            (false, Some(z), Some(x)) => solidcraft_ui_text::format("manufacture.orientation_turned", &[("z", z), ("x", x)]),
            _ => String::new(),
        }
    }
}

/// The name of the model's axis direction `v` is along ("+X", "−Z"), or `None` for one at an angle.
fn axis_name(v: [f64; 3]) -> Option<&'static str> {
    const NAMES: [([f64; 3], &str); 6] = [
        ([1.0, 0.0, 0.0], "+X"),
        ([-1.0, 0.0, 0.0], "−X"),
        ([0.0, 1.0, 0.0], "+Y"),
        ([0.0, -1.0, 0.0], "−Y"),
        ([0.0, 0.0, 1.0], "+Z"),
        ([0.0, 0.0, -1.0], "−Z"),
    ];
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    NAMES.iter().find(|(axis, _)| len > 0.0 && (0..3).all(|k| (v[k] / len - axis[k]).abs() <= 1e-9)).map(|(_, name)| *name)
}

/// A setup's work origin that is none of the stock's points.
#[derive(Clone, Debug, PartialEq)]
enum OwnOrigin {
    /// Selected on the model or on a sketch (decision 0048 of the CAM work).
    Selected(SelectedOrigin),
    /// A point in model coordinates, mm (one a script gave).
    Point([f64; 3]),
}

impl OwnOrigin {
    fn params(&self) -> Value {
        match self {
            OwnOrigin::Selected(selected) => json!({"kind": "model_point", "reference": selected.reference}),
            OwnOrigin::Point(point) => json!({"kind": "explicit", "point": point}),
        }
    }

    /// The one a setup keeps, if it is one a form can show.
    fn kept(app: &SolveApp, origin: &Value) -> Option<OwnOrigin> {
        match origin["kind"].as_str()? {
            "model_point" => manufacture_selected_origin(&app.session, origin["reference"].as_str()?).map(OwnOrigin::Selected),
            "explicit" => serde_json::from_value(origin["point"].clone()).ok().map(OwnOrigin::Point),
            _ => None,
        }
    }

    fn label(&self, units: &str, decimals: u8) -> String {
        match self {
            OwnOrigin::Selected(SelectedOrigin { kind, of, .. }) => {
                let key = match kind {
                    OriginKind::Corner => "manufacture.origin_corner",
                    OriginKind::Center => "manufacture.origin_center",
                    OriginKind::Middle => "manufacture.origin_middle",
                    OriginKind::SketchPoint => "manufacture.origin_sketch_point",
                };
                solidcraft_ui_text::format(key, &[("name", of)])
            }
            OwnOrigin::Point(point) => point.iter().map(|v| format_length(*v, units, decimals)).collect::<Vec<_>>().join(", "),
        }
    }
}

impl SetupForm {
    /// The vise setup the command starts from: 1 mm of stock on the sides and on top (0.04 in in
    /// inches), the origin at the stock's top centre, G54, the tool travelling 25 mm
    /// above the stock and lifting to 5 mm above it (1 in and 0.2 in).
    pub fn new(app: &SolveApp) -> SetupForm {
        let data = manufacture_data(&app.session.doc).unwrap_or_default();
        let inch = imperial(&super::units(app));
        let over = if inch { 1.016 } else { 1.0 };
        // On the machine the design's last setup is on: a shop's setups are mostly for one.
        let machine = data.setups.last().map_or(0, |setup| machine_index(setup.machine.as_deref()));
        let lathe = is_lathe(machine);
        let mut form = SetupForm {
            tab: form_tabs::SetupTab::default(),
            name: String::new(),
            side: over,
            top: over,
            bottom: if lathe { made_up(app, BAR_BACK) } else { 0.0 },
            machine,
            was_lathe: lathe,
            clearance: if inch { 25.4 } else { 25.0 },
            retract: if inch { 5.08 } else { 5.0 },
            origin: 0,
            own: None,
            selecting: false,
            turn: Turn::default(),
            selecting_z: false,
            selecting_x: false,
            not_taken: None,
            work_offset: 0,
            usual_name: format!("Setup {}", data.setups.len() + 1),
            bodies: Vec::new(),
            list_bodies: true,
            found: Worked::new(),
            placed: Worked::new(),
            editing: None,
            error: None,
        };
        form.find_bodies(app);
        form
    }

    /// The form for changing the setup `id`; why not, when the design has no such setup or its
    /// stock or work origin is of a kind the form does not show (one a script made).
    pub fn edit(app: &SolveApp, id: &str) -> Result<SetupForm, String> {
        let data = manufacture_data(&app.session.doc)?;
        let setup = data.setups.iter().find(|s| s.id == id).ok_or_else(|| format!("the design has no setup '{id}'"))?;
        let base = serde_json::to_value(setup).map_err(|e| e.to_string())?;
        let other = || tr("manufacture.edit_unsupported_setup").to_string();
        // A box round the model with the same stock on all four sides, and the origin at one of
        // the stock's top points the form offers, selected on the model or a sketch, or a point,
        // turned as the model is.
        // On a lathe (decision 0076 of the CAM work), a bar: its stock on the radius, on the face and past the back, and the
        // origin on the axis at one of the two front faces.
        let lathe = base["kind"] == "turning";
        let offset = |side: &str| base["stock"]["offsets"][side].as_f64();
        let bar = |key: &str| base["stock"][key].as_f64();
        let (side, top, bottom, even) = if lathe {
            (bar("radial"), bar("z_max"), bar("z_min"), true)
        } else {
            let side = offset("x_min");
            (
                side,
                offset("z_max"),
                offset("z_min"),
                ["x_max", "y_min", "y_max"].iter().all(|k| offset(k).is_some_and(|v| side.is_some_and(|s| (v - s).abs() < 1e-9))),
            )
        };
        let (Some(side), Some(top), Some(bottom)) = (side, top, bottom) else { return Err(other()) };
        let anchor = &base["wcs"]["origin"]["anchor"];
        let kind = base["wcs"]["origin"]["kind"].as_str().unwrap_or_default();
        let own = OwnOrigin::kept(app, &base["wcs"]["origin"]);
        let on_axis = *anchor == json!({"x": "center", "y": "center", "z": "max"});
        let origin = match (&own, lathe) {
            (Some(_), false) => Some(ORIGINS.len()),
            (Some(_), true) => Some(ORIGINS_TURNING.len()),
            (None, false) if kind == "stock_box" => ORIGINS.iter().position(|o| json!({"x": o.1[0], "y": o.1[1], "z": o.1[2]}) == *anchor),
            (None, true) => ORIGINS_TURNING.iter().position(|o| o.1 == kind).filter(|_| on_axis),
            (None, false) => None,
        };
        let turn = Turn::kept(&base["wcs"]["orientation"]);
        let shown = base["stock"]["kind"] == if lathe { "relative_cylinder" } else { "relative_box" } && even;
        let (Some(origin), Some(turn)) = (origin.filter(|_| shown), turn) else { return Err(other()) };
        let mut form = SetupForm {
            tab: form_tabs::SetupTab::default(),
            name: setup.name.clone(),
            side,
            top,
            bottom,
            machine: machine_index(setup.machine.as_deref()),
            was_lathe: lathe,
            clearance: setup.safe_heights.clearance,
            retract: setup.safe_heights.retract,
            origin,
            own,
            selecting: false,
            turn,
            selecting_z: false,
            selecting_x: false,
            not_taken: None,
            work_offset: usize::from(setup.work_offset.clamp(1, 6)) - 1,
            usual_name: setup.name.clone(),
            bodies: setup.model_bodies.iter().map(|name| (SetupBody { name: name.clone(), shown: false }, true)).collect(),
            list_bodies: !setup.model_bodies.is_empty(),
            found: Worked::new(),
            placed: Worked::new(),
            editing: Some(Edited { id: json!(id), title: setup.name.clone(), base: Value::Null, ..Edited::default() }),
            error: None,
        };
        form.find_bodies(app);
        Ok(form)
    }

    /// Brings the bodies up to date with the design, each ticked as it was. A body that was not
    /// there before is ticked for a new setup if it is shown, as all of them are at first. While
    /// the setup lists none, the ones shown are ticked: those are what it machines.
    fn find_bodies(&mut self, app: &SolveApp) {
        if !self.found.find(app, &Value::Null, || Ok(manufacture_bodies(&app.session))) {
            return;
        }
        let found = self.found.get().map(|(_, found)| found.clone()).unwrap_or_default();
        let (list, new) = (self.list_bodies, self.editing.is_none());
        let before = std::mem::take(&mut self.bodies);
        let was = |name: &str| before.iter().find(|(body, _)| body.name == name).map(|(_, on)| *on);
        // One the setup lists that is gone: shown so that it can be taken out.
        let gone = before.iter().filter(|(body, on)| *on && list && !new && !found.iter().any(|b| b.name == body.name)).cloned();
        let bodies = found.iter().map(|body| (body.clone(), if list { was(&body.name).unwrap_or(new && body.shown) } else { body.shown }));
        self.bodies = bodies.chain(gone).collect();
    }

    /// Whether the setup would keep a list with no body in it, which is no list: it would machine
    /// every body that is shown.
    fn no_body_ticked(&self) -> bool {
        self.list_bodies && !self.bodies.is_empty() && !self.bodies.iter().any(|(_, on)| *on)
    }

    /// The bodies as the form names them: which are hidden, and which are gone.
    fn body_labels(&self) -> Vec<String> {
        let found = self.found.get().map_or(&[][..], |(_, found)| found.as_slice());
        let label = |body: &SetupBody| match found.iter().any(|b| b.name == body.name) {
            false => solidcraft_ui_text::format("manufacture.setup_body_gone", &[("name", &body.name)]),
            true if !body.shown => solidcraft_ui_text::format("manufacture.setup_body_hidden", &[("name", &body.name)]),
            true => body.name.clone(),
        };
        self.bodies.iter().map(|(body, _)| label(body)).collect()
    }

    /// The `cam.setup.create` parameters, or `cam.setup.edit`'s for the setup being changed. The
    /// bodies are not given while the setup lists none, so it goes on listing none.
    pub fn params(&self) -> Value {
        let lathe = self.lathe();
        let [x, y, z] = ORIGINS.get(self.origin).or(ORIGINS.first()).map_or(["center", "center", "max"], |o| o.1);
        let on_axis = json!({"x": "center", "y": "center", "z": "max"});
        let origin = match &self.own {
            Some(own) if self.origin >= self.origin_count() => own.params(),
            _ if lathe => json!({"kind": ORIGINS_TURNING.get(self.origin).map_or("model_box", |o| o.1), "anchor": on_axis}),
            _ => json!({"kind": "stock_box", "anchor": {"x": x, "y": y, "z": z}}),
        };
        // On a lathe a bar (decision 0076 of the CAM work): the stock on the radius, on the face and past the back.
        let stock = if lathe {
            json!({"kind": "relative_cylinder", "radial": self.side, "z_min": self.bottom, "z_max": self.top})
        } else {
            json!({"kind": "relative_box", "offsets": {
                "x_min": self.side, "x_max": self.side, "y_min": self.side, "y_max": self.side, "z_min": self.bottom, "z_max": self.top
            }})
        };
        let mut params = json!({
            "stock": stock,
            "wcs": {"origin": origin, "orientation": self.turn.params()},
            "work_offset": self.work_offset.min(5) + 1,
            "safe_heights": {"clearance": self.clearance, "retract": self.retract},
        });
        if !self.name.trim().is_empty() {
            params["name"] = json!(self.name.trim());
        }
        let listed: Vec<&str> = self.bodies.iter().filter(|(_, on)| *on).map(|(body, _)| body.name.as_str()).collect();
        if self.list_bodies && !listed.is_empty() {
            params["model_bodies"] = json!(listed);
        }
        // The generic mill is what a new setup is on unless it says otherwise; a setup being
        // changed is told which, so that one can be taken off a machine.
        let machine = solidcraft_engine::cmd::BUILTIN_MACHINES.get(self.machine).map_or(solidcraft_engine::cmd::GENERIC_MILL, |m| m.id);
        if self.editing.is_some() || machine != solidcraft_engine::cmd::GENERIC_MILL {
            params["machine"] = json!(machine);
        }
        if let Some(edited) = &self.editing {
            params["id"] = edited.id.clone();
        }
        params
    }

    fn command(&self) -> &'static str {
        if self.editing.is_some() { "cam.setup.edit" } else { "cam.setup.create" }
    }

    /// Works out where the setup would sit, if its parameters or the design changed.
    fn refresh(&mut self, app: &SolveApp) {
        self.find_bodies(app);
        let (command, params) = (self.command(), self.params());
        if self.placed.refresh(app, &params, || manufacture_setup_preview(&app.session, command, &params)) {
            self.error = None;
        }
    }

    /// Runs the command (a new setup becomes the one drawn): the form again, with the reason,
    /// when the setup can't be placed or the command refuses.
    pub fn accept(mut self, app: &mut SolveApp) -> Option<SetupForm> {
        self.refresh(app);
        if self.placed.result.is_err() || self.no_body_ticked() {
            return Some(self);
        }
        match app.run(self.command(), self.params()) {
            Ok(made) => {
                if self.editing.is_none() {
                    app.manufacture_workspace.active_setup = made.get("id").and_then(Value::as_str).map(str::to_string);
                }
                None
            }
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    /// While the form waits for its origin: takes what was clicked, or why it can't be one, and
    /// waits on; Escape leaves the origin as it was (and is not for the window).
    fn select(&mut self, app: &mut SolveApp, ctx: &egui::Context) {
        if !self.selecting {
            return;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            (self.selecting, self.not_taken) = (false, None);
            return;
        }
        let Some(picked) = super::picking::clicked_origin(app, ctx) else { return };
        match manufacture_click_origin(&app.session, &picked) {
            Ok(selected) => {
                (self.own, self.origin) = (Some(OwnOrigin::Selected(selected)), self.origin_count());
                (self.selecting, self.not_taken) = (false, None);
            }
            Err(why) => self.not_taken = Some(why),
        }
    }

    /// While the form waits for a face for the work offset's Z: takes what was clicked, or why it can't
    /// be, and waits on; Escape leaves the orientation as it was. A face square to the model's axes
    /// turns the work offset (with X kept where it can be); one at an angle can't be placed yet.
    fn select_z(&mut self, app: &mut SolveApp, ctx: &egui::Context) {
        if !self.selecting_z {
            return;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            (self.selecting_z, self.not_taken) = (false, None);
            return;
        }
        let Some(picked) = super::picking::clicked_face(app, ctx) else { return };
        match manufacture_face_z(&app.session, &picked) {
            Ok(z) => match axis_name(z) {
                Some(_) => {
                    // Exactly the axis it is along, not the last bits of the face's normal.
                    let z = z.map(|v| if v.abs() > 0.5 { v.signum() } else { 0.0 });
                    self.turn = self.turn.with_z(z);
                    (self.selecting_z, self.not_taken) = (false, None);
                }
                None => self.not_taken = Some(tr("manufacture.orientation_at_an_angle").to_string()),
            },
            Err(why) => self.not_taken = Some(why),
        }
    }

    /// While the form waits for an edge for the work offset's X: takes what was clicked, or why it can't be, and waits
    /// on; Escape leaves the orientation as it was. A straight edge square to Z and to the model's axes turns the work
    /// offset about Z, Z kept; one at an angle can't be placed yet.
    fn select_x(&mut self, app: &mut SolveApp, ctx: &egui::Context) {
        if !self.selecting_x {
            return;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            (self.selecting_x, self.not_taken) = (false, None);
            return;
        }
        let Some(picked) = super::picking::clicked_edge_for(app, ctx, "manufacture.orientation_select_x") else { return };
        match manufacture_edge_x(&app.session, &picked) {
            Ok(x) => match axis_name(x) {
                Some(_) => {
                    // Exactly the axis it is along, not the last bits of the edge's direction.
                    let x = x.map(|v| if v.abs() > 0.5 { v.signum() } else { 0.0 });
                    match self.turn.with_x(x) {
                        Some(turn) => {
                            self.turn = turn;
                            (self.selecting_x, self.not_taken) = (false, None);
                        }
                        None => self.not_taken = Some(tr("manufacture.orientation_x_along_z").to_string()),
                    }
                }
                None => self.not_taken = Some(tr("manufacture.orientation_edge_at_an_angle").to_string()),
            },
            Err(why) => self.not_taken = Some(why),
        }
    }

    /// What to check about how the origin selected is found now, if anything.
    fn origin_note(&self, app: &SolveApp) -> Option<String> {
        match &self.own {
            Some(OwnOrigin::Selected(selected)) if self.origin >= self.origin_count() => manufacture_origin_note(&app.session, &selected.reference),
            _ => None,
        }
    }

    /// The stock's size along X, Y and Z, in the units shown.
    fn stock_size(&self, units: &str, decimals: u8) -> Option<String> {
        let placed = self.placed.get()?.1;
        let size = placed.stock.size();
        let (per, unit) = unit_scale(units);
        let places = usize::from(decimals.min(8));
        // A bar: its diameter and its length.
        if placed.round {
            return Some(format!("Ø {:.places$} × {:.places$} {unit}", size.x * per, size.z * per));
        }
        Some(format!("{:.places$} × {:.places$} × {:.places$} {unit}", size.x * per, size.y * per, size.z * per))
    }

    /// Whether the machine picked is a lathe (decision 0076 of the CAM work).
    pub(crate) fn lathe(&self) -> bool {
        is_lathe(self.machine)
    }

    /// How many of the stock's points New Setup offers for the origin on the machine picked.
    fn origin_count(&self) -> usize {
        if self.lathe() { ORIGINS_TURNING.len() } else { ORIGINS.len() }
    }

    /// Another kind of machine picked: the stock's rows and the origin as that kind's are at first.
    fn follow_machine(&mut self, app: &SolveApp) {
        let lathe = self.lathe();
        if lathe == self.was_lathe {
            return;
        }
        // An origin selected on the model stays the one; one of the stock's points is the new kind's first.
        let was = if self.was_lathe { ORIGINS_TURNING.len() } else { ORIGINS.len() };
        let selected = self.own.is_some() && self.origin >= was;
        self.was_lathe = lathe;
        self.bottom = if lathe { made_up(app, BAR_BACK) } else { 0.0 };
        self.origin = if selected { self.origin_count() } else { 0 };
    }

    fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<SetupForm> {
        self.select(app, ctx);
        self.select_z(app, ctx);
        self.select_x(app, ctx);
        self.follow_machine(app);
        self.refresh(app);
        let lathe = self.lathe();
        let own = self.own.as_ref().map(|own| own.label(units, decimals));
        let points: Vec<&str> = if lathe { ORIGINS_TURNING.iter().map(|o| tr(o.0)).collect() } else { ORIGINS.iter().map(|o| tr(o.0)).collect() };
        let origins: Vec<&str> = points.into_iter().chain(own.as_deref()).collect();
        let origin_note = self.origin_note(app);
        let machines = machine_labels();
        let machines: Vec<&str> = machines.iter().map(String::as_str).collect();
        let size = self.stock_size(units, decimals);
        let (bodies, none) = (self.body_labels(), self.no_body_ticked());
        let ready = self.placed.result.is_ok() && !none;
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (title, ok) = window_words(&self.editing, "cmd.cam_setup_create");
        let mut tab = self.tab;
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_setup"), "cam_setup", &title)
            .placed(pivot, at)
            .cards(FORM_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), None)
            .show(ctx, ready, |ui| {
                // In three tabs (the owner, 2026-12-09): what is machined and where its zero is, the stock, and the program's own
                // settings; every input, pick and button in the column on the right.
                let look = none || origin_note.is_some();
                let tabs = [(form_tabs::SetupTab::Setup, look), (form_tabs::SetupTab::Stock, false), (form_tabs::SetupTab::Program, false)];
                form_tabs::page(ui, &mut tab, &tabs, |ui, tab| match tab {
                    form_tabs::SetupTab::Setup => {
                        helped(ui, "manufacture.help_setup_machine", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.setup_machine"), "manufacture_setup_machine", &mut self.machine, &machines)
                        });
                        // The bodies it machines: only named where there is nothing to choose between.
                        if let ([(_, true)], [only]) = (self.bodies.as_slice(), bodies.as_slice()) {
                            helped(ui, "manufacture.help_setup_bodies", |ui| ui_kit::value_row(ui, tr("manufacture.setup_bodies"), only));
                        } else {
                            for (k, ((_, on), label)) in self.bodies.iter_mut().zip(&bodies).enumerate() {
                                let name = if k == 0 { tr("manufacture.setup_bodies") } else { "" };
                                let ticked = ui_kit::row(ui, name, |ui| ui_kit::checkbox(ui, label, on));
                                self.list_bodies |= ticked.changed();
                                ui_kit::BackingTooltipExt::backing_on_hover_text(ticked, tr("manufacture.help_setup_bodies"));
                            }
                        }
                        helped(ui, "manufacture.help_setup_origin", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.setup_origin"), "manufacture_setup_origin", &mut self.origin, &origins)
                        });
                        ui_kit::row(ui, "", |ui| {
                            if ui_kit::icon_label_button(ui, tr("manufacture.origin_select"), "point", true, false).clicked() {
                                (self.selecting, self.selecting_z, self.selecting_x, self.not_taken) = (!self.selecting, false, false, None);
                            }
                        });
                        // On a lathe the spindle's axis, Z along it, the way round from the chuck to the part's free end.
                        if lathe {
                            let along = axis_name(self.turn.z)
                                .map_or(String::new(), |z| solidcraft_ui_text::format("manufacture.spindle_along", &[("z", z)]));
                            helped(ui, "manufacture.help_setup_spindle_axis", |ui| {
                                ui_kit::value_row(ui, tr("manufacture.setup_spindle_axis"), &along)
                            });
                        } else {
                            helped(ui, "manufacture.help_setup_orientation", |ui| {
                                ui_kit::value_row(ui, tr("manufacture.setup_orientation"), &self.turn.words())
                            });
                        }
                        // Turning it by steps, then taking it from the model; Reset once it has been turned.
                        ui_kit::row(ui, "", |ui| {
                            ui.horizontal_wrapped(|ui| {
                                if ui_kit::icon_label_button(ui, tr("manufacture.orientation_flip"), "turn_around", true, false).clicked() {
                                    self.turn = self.turn.flipped();
                                }
                                // About a lathe's spindle a part is the same however it is turned: no Rotate 90°, no X edge.
                                if !lathe
                                    && ui_kit::icon_label_button(ui, tr("manufacture.orientation_rotate"), "rotate_member", true, false).clicked()
                                {
                                    self.turn = self.turn.rotated();
                                }
                                if !self.turn.is_model()
                                    && ui_kit::icon_label_button(ui, tr("manufacture.orientation_reset"), "reset", true, false).clicked()
                                {
                                    self.turn = Turn::default();
                                }
                            });
                        });
                        ui_kit::row(ui, "", |ui| {
                            ui.horizontal_wrapped(|ui| {
                                if ui_kit::icon_label_button(ui, tr("manufacture.orientation_select"), "plane", true, false).clicked() {
                                    (self.selecting_z, self.selecting, self.selecting_x, self.not_taken) = (!self.selecting_z, false, false, None);
                                }
                                if !lathe && ui_kit::icon_label_button(ui, tr("manufacture.orientation_select_x"), "axis_edge", true, false).clicked()
                                {
                                    (self.selecting_x, self.selecting, self.selecting_z, self.not_taken) = (!self.selecting_x, false, false, None);
                                }
                            });
                        });
                    }
                    form_tabs::SetupTab::Stock => {
                        // On a lathe a bar (decision 0076 of the CAM work): its stock on the radius, on the face, and past the back.
                        let rows = if lathe {
                            [
                                ("manufacture.help_setup_bar_radial", "manufacture.setup_bar_radial"),
                                ("manufacture.help_setup_bar_face", "manufacture.setup_bar_face"),
                                ("manufacture.help_setup_bar_back", "manufacture.setup_bar_back"),
                            ]
                        } else {
                            [
                                ("manufacture.help_setup_stock_side", "manufacture.setup_stock_side"),
                                ("manufacture.help_setup_stock_top", "manufacture.setup_stock_top"),
                                ("manufacture.help_setup_stock_bottom", "manufacture.setup_stock_bottom"),
                            ]
                        };
                        for ((help, label), value) in rows.into_iter().zip([&mut self.side, &mut self.top, &mut self.bottom]) {
                            helped(ui, help, |ui| ui_kit::row(ui, tr(label), |ui| ui_kit::length_field(ui, value, units, decimals)));
                        }
                        if let Some(size) = &size {
                            ui_kit::value_row(ui, tr("manufacture.setup_stock_size"), size);
                        }
                    }
                    form_tabs::SetupTab::Program => {
                        helped_named(ui, tr_label("Name"), "manufacture.help_setup_name", |ui| {
                            ui_kit::text_field(ui, &mut self.name, &self.usual_name)
                        });
                        helped(ui, "manufacture.help_setup_work_offset", |ui| {
                            let label = tr("manufacture.setup_work_offset");
                            ui_kit::choice_row(ui, label, "manufacture_setup_offset", &mut self.work_offset, &WORK_OFFSETS)
                        });
                        helped(ui, "manufacture.help_setup_clearance", |ui| {
                            ui_kit::row(ui, tr("manufacture.setup_clearance"), |ui| ui_kit::length_field(ui, &mut self.clearance, units, decimals))
                        });
                        helped(ui, "manufacture.help_setup_retract", |ui| {
                            ui_kit::row(ui, tr("manufacture.setup_retract"), |ui| ui_kit::length_field(ui, &mut self.retract, units, decimals))
                        });
                    }
                });
                // What is to be seen whichever tab is open: picking on the model, and what is wrong.
                form_tabs::below(ui, |ui| {
                    if self.selecting {
                        ui_kit::text(ui, tr("manufacture.origin_selecting"), ui_kit::Text::Note("manufacture_origin_selecting"));
                    }
                    if self.selecting_z {
                        ui_kit::text(ui, tr("manufacture.orientation_selecting"), ui_kit::Text::Note("manufacture_orientation_selecting"));
                    }
                    if self.selecting_x {
                        ui_kit::text(ui, tr("manufacture.orientation_selecting_x"), ui_kit::Text::Note("manufacture_orientation_selecting_x"));
                    }
                    if let Some(note) = &origin_note {
                        ui_kit::status_line(ui, note, ui_kit::StatusTone::Warning);
                    }
                    if none {
                        ui_kit::status_line(ui, tr("manufacture.setup_no_body"), ui_kit::StatusTone::Error);
                    }
                    if self.bodies.len() > 1 && !self.list_bodies {
                        ui_kit::status_line(ui, tr("manufacture.setup_bodies_shown"), ui_kit::StatusTone::Warning);
                        self.list_bodies |= ui_kit::icon_label_button(ui, tr("manufacture.setup_bodies_keep"), "cam_setup", true, false).clicked();
                    }
                    if ready {
                        ui_kit::text(ui, preview_note(&self.editing), ui_kit::Text::Note("manufacture_setup_preview_note"));
                    }
                    refusal(ui, self.not_taken.as_deref().or(self.error.as_deref()).or(self.placed.trouble()));
                });
            });
        self.tab = tab;
        match action {
            ui_kit::Action::Ok => self.accept(app),
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}

/// Where the tab Face had open last is kept.
const FACE_TAB: &str = "face";
/// Where the tab Drill had open last is kept.
const DRILL_TAB: &str = "drill";

/// Face: the stock's top down to the part.
pub(crate) struct FaceForm {
    setups: Vec<SetupChoice>,
    tools: Vec<ToolChoice>,
    pub setup: usize,
    pub tool: usize,
    pub pattern: usize,
    /// mm: 70% of the tool's diameter until it is typed.
    pub stepover: f64,
    pub typed_stepover: bool,
    pub multiple_depths: bool,
    /// mm, when there are multiple depths.
    pub stepdown: f64,
    /// Spindle speed, rev/min, and cutting feed, mm/min: what the tool's cutting data gives for
    /// it (the speed shown to the whole turn, as a program words it),
    /// until typed.
    pub rpm: f64,
    pub feed: f64,
    pub typed_rpm: bool,
    pub typed_feed: bool,
    /// The feed typed for each tooth, when that was typed last: it is held.
    pub feed_held: Option<HeldFeed>,
    /// The facing these parameters would make.
    worked: Worked<OperationPreview>,
    /// The setup of the list the viewport was last told to draw.
    drawn_setup: Option<usize>,
    /// The facing being changed, when the form changes one: its `face` parameters as kept.
    editing: Option<Edited>,
    pub error: Option<String>,
    /// Its heights (decision 0037 of the CAM work).
    pub heights: heights::HeightsForm,
    /// Whether it started from the defaults kept for its kind's forms (decision 0071 of the CAM work).
    pub(super) started: defaults::Started,
}

/// The setup an operation is in and the operation, as the design keeps them: `(setup, name, tool,
/// kind, parameters)`, the parameters being the `drill`, `face`, `contour`, `pocket` or `toolpath` object.
fn kept_operation(app: &SolveApp, id: &str) -> Result<(SetupChoice, String, u32, String, Value), String> {
    let data = manufacture_data(&app.session.doc)?;
    let (setup, op) = data
        .setups
        .iter()
        .find_map(|s| s.operations.iter().find(|o| o.id == id).map(|o| (s, o)))
        .ok_or_else(|| format!("the design has no operation '{id}'"))?;
    let kept = serde_json::to_value(&op.operation).map_err(|e| e.to_string())?;
    let kind = kept["kind"].as_str().unwrap_or_default().to_string();
    let params = kept.get(match kind.as_str() {
        "manual" => "toolpath",
        other => other,
    });
    let choice =
        SetupChoice { id: setup.id.clone(), name: setup.name.clone(), label: format!("{} (G{})", setup.name, 53 + u32::from(setup.work_offset)) };
    Ok((choice, op.name.clone(), op.tool, kind, params.cloned().unwrap_or(Value::Null)))
}

impl FaceForm {
    /// Takes the tool called `reference`, just made with Add Tool opened from this form: the
    /// tools that can cut it again, with that one picked.
    pub(super) fn take_tool(&mut self, app: &SolveApp, reference: u32) {
        self.tools = manufacture_tools(&app.session.doc, "face");
        if let Some(at) = self.tools.iter().position(|t| t.reference == reference) {
            self.tool = at;
        }
    }

    /// For the setup the viewport draws and the first tool made to face, or the first there is.
    pub fn new(app: &SolveApp) -> FaceForm {
        let (setups, setup) = setups(app);
        let tools = manufacture_tools(&app.session.doc, "face");
        let tool = starters(&tools).next().map_or(0, |(at, _)| at);
        let stepover = tools.get(tool).map_or(0.0, |t| made_up(app, 0.7 * t.diameter));
        let mut form = FaceForm {
            setups,
            tools,
            setup,
            tool,
            pattern: 0,
            stepover,
            typed_stepover: false,
            multiple_depths: false,
            stepdown: if imperial(&super::units(app)) { 1.016 } else { 1.0 },
            rpm: 0.0,
            feed: 0.0,
            typed_rpm: false,
            typed_feed: false,
            feed_held: None,
            worked: Worked::new(),
            drawn_setup: None,
            editing: None,
            heights: heights::HeightsForm::new([true; 4]),
            error: None,
            started: defaults::Started::Plain,
        };
        // A new form starts from the defaults kept for its kind's forms, where there are some.
        let (started, kept) = defaults::start(app, "face");
        if let Some(kept) = kept {
            form.fill(&kept.values);
            if let Some(heights) = &kept.heights {
                form.heights = heights::HeightsForm::from_value(heights, [true; 4]);
            }
        }
        form.started = started;
        form
    }

    /// Its own settings from `base`, an operation's parameters or the defaults of its kind's forms: what is there was typed
    /// or chosen, and what is not follows the tool.
    fn fill(&mut self, base: &Value) {
        let number = |key: &str| base[key].as_f64();
        self.pattern = PATTERNS.iter().position(|p| Some(p.0) == base["pattern"].as_str()).unwrap_or(0);
        (self.stepover, self.typed_stepover) = number("stepover").map_or((self.stepover, false), |v| (v, true));
        (self.stepdown, self.multiple_depths) = number("stepdown").map_or((self.stepdown, false), |v| (v, true));
        (self.rpm, self.typed_rpm) = number("rpm").map_or((0.0, false), |v| (v, true));
        (self.feed, self.typed_feed) = number("feed").map_or((0.0, false), |v| (v, true));
    }

    /// The form for changing the facing `id`, in the setup it is in; why not, when the design has
    /// no such facing.
    pub fn edit(app: &SolveApp, id: &str) -> Result<FaceForm, String> {
        let (setup, name, tool, kind, base) = kept_operation(app, id)?;
        if kind != "face" {
            return Err(format!("operation {id} is not a facing"));
        }
        let tools = manufacture_tools(&app.session.doc, "face");
        let mut form = FaceForm::new(app);
        form.setups = vec![setup];
        form.setup = 0;
        form.tool = kept_tool(&tools, tool)?;
        form.tools = tools;
        // An operation being changed starts from itself, never from the defaults.
        form.fill(&base);
        form.started = defaults::Started::Plain;
        form.heights = heights::HeightsForm::kept(app, id, [true; 4]);
        form.editing = Some(Edited { id: json!(id), title: name, base, ..Edited::default() });
        Ok(form)
    }

    /// What is missing before a facing can be made, if anything.
    pub fn missing(&self) -> Option<&'static str> {
        if self.setups.is_empty() {
            Some(tr("manufacture.no_setup"))
        } else if self.tools.is_empty() {
            Some(tr("manufacture.no_tool_for_face"))
        } else {
            None
        }
    }

    /// The `cam.op.face` parameters. What was not typed is left to the command, so it keeps
    /// following the tool: the stepover its diameter, the speed and feed its cutting data. A
    /// facing being changed starts from its parameters as kept, so its heights and the like stay.
    pub fn params(&self) -> Value {
        let mut face = self.editing.as_ref().map_or_else(|| json!({}), |edited| edited.base.clone());
        face["pattern"] = json!(word(&PATTERNS, self.pattern));
        set_or_clear(&mut face, "stepover", self.typed_stepover.then_some(self.stepover));
        set_or_clear(&mut face, "stepdown", self.multiple_depths.then_some(self.stepdown));
        set_or_clear(&mut face, "rpm", self.typed_rpm.then_some(self.rpm));
        set_or_clear(&mut face, "feed", given_feed(self.typed_feed, self.feed_held, self.feed));
        with_heights(
            &self.heights,
            json!({
                "setup": self.setups.get(self.setup).map_or("", |s| s.id.as_str()),
                "tool": self.tools.get(self.tool).map_or(0, |t| t.reference),
                "face": face,
            }),
        )
    }

    /// Works the facing out, if its parameters or the design changed, and shows the numbers that
    /// were not typed as it gives them.
    fn refresh(&mut self, app: &SolveApp) {
        if !self.typed_stepover {
            self.stepover = self.tools.get(self.tool).map_or(self.stepover, |t| made_up(app, 0.7 * t.diameter));
        }
        // Twice: a feed held for each tooth follows the speed the first gives.
        for _ in 0..2 {
            HeldFeed::follow(&mut self.feed_held, &mut self.feed, self.rpm * flutes(&self.tools, self.tool));
            let params = self.params();
            if !self.worked.refresh_beside(app, &params, {
                let params = params.clone();
                move |s| manufacture_preview(s, "cam.op.face", &params)
            }) {
                return;
            }
            self.error = None;
            if self.worked.result.is_err() {
                let (typed, shown) = ((self.typed_rpm, self.typed_feed), (self.rpm, self.feed));
                (self.rpm, self.feed) = unworked(&self.tools, self.tool, self.worked.tool, typed, shown);
            }
            if let Ok(preview) = &self.worked.result {
                if !self.typed_rpm {
                    self.rpm = preview.rpm.round();
                }
                if !self.typed_feed {
                    self.feed = preview.feed;
                }
            }
        }
    }

    /// Runs the command: the form again, with the reason, when the facing can't be worked out or
    /// the command refuses.
    pub fn accept(mut self, app: &mut SolveApp) -> Option<FaceForm> {
        self.refresh(app);
        if self.missing().is_some() || self.worked.result.is_err() {
            return Some(self);
        }
        let mut params = self.params();
        let made = match &self.editing {
            Some(edited) => run_edit(
                app,
                edited,
                json!({"id": edited.id, "tool": params["tool"], "heights": params.get("heights").cloned().unwrap_or_else(|| json!({})), "face": params["face"].take()}),
            ),
            None => app.run("cam.op.face", params),
        };
        match made {
            Ok(_) => None,
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<FaceForm> {
        let mut tab = app.manufacture_workspace.form_tabs.get(FACE_TAB).copied().unwrap_or_default();
        // A height waits for its point while its tab is open.
        if tab != Tab::Heights {
            self.heights.let_go();
        }
        // A point clicked on the model for one of its heights is that height's, not a pick of the form's own.
        self.heights.take_point(app, ctx);
        self.refresh(app);
        let setup_labels: Vec<&str> = self.setups.iter().map(|s| s.label.as_str()).collect();
        let tool_labels = tool_labels(&self.tools);
        let tool_labels: Vec<&str> = tool_labels.iter().map(String::as_str).collect();
        let patterns = labels(&PATTERNS);
        let missing = self.missing();
        let ready = missing.is_none() && self.worked.result.is_ok();
        let time = self.worked.get().map(|(_, preview)| minutes_seconds(preview.cut_minutes));
        let warnings = self.worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        let tabs = [Tab::Tool, Tab::Geometry, Tab::Heights, Tab::Passes].map(|tab| (tab, form_tabs::warned(&warnings, tab)));
        // The setup picked is the one the viewport draws, so the facing is seen on its own stock.
        if self.drawn_setup != Some(self.setup)
            && let Some(picked) = self.setups.get(self.setup)
        {
            app.manufacture_workspace.active_setup = Some(picked.id.clone());
            self.drawn_setup = Some(self.setup);
        }
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (title, ok) = window_words(&self.editing, "cmd.cam_op_face");
        let (mut new_tool, mut forget) = (false, false);
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_face"), "cam_face", &title)
            .placed(pivot, at)
            .cards(FORM_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), Some(tr("manufacture.save_defaults")))
            .show(ctx, ready, |ui| {
                if let Some(missing) = missing {
                    ui_kit::text(ui, missing, ui_kit::Text::Note("manufacture_face_missing"));
                    // With no tool to cut with, one can be made here and the form comes back with it.
                    if self.tools.is_empty() {
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                    }
                    return;
                }
                form_tabs::page(ui, &mut tab, &tabs, |ui, tab| match tab {
                    Tab::Tool => {
                        form_tabs::group(ui, "manufacture.group_tool");
                        helped(ui, "manufacture.help_tool", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.field_tool"), "manufacture_face_tool", &mut self.tool, &tool_labels)
                        });
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                        let flutes = Some(flutes(&self.tools, self.tool));
                        let (rpm, feed) = speed_and_feed(ui, &mut self.rpm, (&mut self.feed, &mut self.feed_held), flutes, units);
                        self.typed_rpm |= rpm;
                        self.typed_feed |= feed;
                    }
                    Tab::Geometry => {
                        form_tabs::group(ui, "manufacture.group_what_to_cut");
                        // An operation stays in its setup: the row is a choice only for a new one.
                        helped(ui, "manufacture.help_setup", |ui| match (&self.editing, setup_labels.first()) {
                            (Some(_), Some(label)) => ui_kit::value_row(ui, tr("manufacture.field_setup"), label),
                            _ => ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_face_setup", &mut self.setup, &setup_labels),
                        });
                        form_tabs::said(ui, tr("manufacture.face_note"));
                    }
                    Tab::Heights => {
                        form_tabs::group(ui, "manufacture.group_heights");
                        self.heights.rows(ui, units, decimals, self.worked.get().map(|(_, preview)| heights::Seen::of(preview)).as_ref());
                    }
                    Tab::Passes => {
                        form_tabs::group(ui, "manufacture.group_cutting");
                        helped(ui, "manufacture.help_face_pattern", |ui| {
                            ui_kit::choice_row(ui, tr_label("Pattern"), "manufacture_face_pattern", &mut self.pattern, &patterns)
                        });
                        self.typed_stepover |= helped(ui, "manufacture.help_face_stepover", |ui| {
                            ui_kit::row(ui, tr("manufacture.face_stepover"), |ui| ui_kit::length_field(ui, &mut self.stepover, units, decimals))
                        })
                        .changed();
                        form_tabs::group(ui, "manufacture.group_stepdown");
                        let multiple = ui_kit::checkbox(ui, tr("manufacture.face_multiple"), &mut self.multiple_depths);
                        ui_kit::BackingTooltipExt::backing_on_hover_text(multiple, tr("manufacture.help_face_multiple"));
                        if self.multiple_depths {
                            helped(ui, "manufacture.help_stepdown", |ui| {
                                ui_kit::row(ui, tr("manufacture.face_stepdown"), |ui| ui_kit::length_field(ui, &mut self.stepdown, units, decimals))
                            });
                        }
                    }
                    Tab::Linking => {}
                });
                form_tabs::below(ui, |ui| {
                    let facts: Vec<(&str, &str)> = [(tr("manufacture.face_time"), time.as_deref())]
                        .into_iter()
                        .filter_map(|(name, value)| value.map(|value| (name, value)))
                        .collect();
                    forget = defaults::line(ui, &self.started);
                    form_tabs::strip(ui, &mut tab, &warnings, &facts, self.worked.working());
                    for note in self.worked.get().map(|(_, preview)| preview.notes.as_slice()).unwrap_or_default() {
                        let note = in_units(ui, note);
                        form_tabs::said(ui, &note);
                    }
                    if ready {
                        ui_kit::text(ui, preview_note(&self.editing), ui_kit::Text::Note("manufacture_face_preview_note"));
                    }
                    refusal(ui, self.error.as_deref().or(self.worked.trouble()));
                });
            });
        app.manufacture_workspace.form_tabs.insert(FACE_TAB, tab);
        if new_tool {
            let kind = "face_mill";
            new_tool_for(app, Dialog::Face(self), kind);
            return None;
        }
        if forget {
            defaults::forget(app, "face", tr("cmd.cam_op_face"));
            self.started = defaults::Started::Plain;
        }
        match action {
            ui_kit::Action::Ok => self.accept(app),
            // Kept as the defaults of its kind's forms; the form stays open.
            ui_kit::Action::Apply => {
                defaults::save(app, "face", "face", tr("cmd.cam_op_face"), &self.params());
                Some(self)
            }
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}

/// The holes picked on the model, as Drill says them: how many, and of which sizes, the smallest
/// first ("5 holes: 4 × Ø6.00, 1 × Ø10.00").
fn picked_said(diameters: &[f64], units: &str, decimals: u8) -> String {
    if diameters.is_empty() {
        return tr("manufacture.drill_picked_none").to_string();
    }
    let mut sizes: Vec<(f64, usize)> = Vec::new();
    for &d in diameters {
        match sizes.iter_mut().find(|(size, _)| (size - d).abs() <= 1e-6) {
            Some((_, count)) => *count += 1,
            None => sizes.push((d, 1)),
        }
    }
    sizes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let sizes: Vec<String> = sizes
        .iter()
        .map(|(d, count)| {
            solidcraft_ui_text::format(
                "manufacture.drill_picked_size",
                &[("count", &count.to_string()), ("diameter", &length_number(*d, units, decimals))],
            )
        })
        .collect();
    let key = if diameters.len() == 1 { "manufacture.drill_picked_value_one" } else { "manufacture.drill_picked_value" };
    solidcraft_ui_text::format(key, &[("count", &diameters.len().to_string()), ("sizes", &sizes.join(", "))])
}

/// A group of holes as Drill offers it, diameter by depth: "4 × Ø6.00 × 20.00 mm, through".
fn group_label(group: &HoleGroup, units: &str, decimals: u8) -> String {
    let bottom = tr(match group.bottom {
        HoleBottom::Through => "manufacture.bottom_through",
        HoleBottom::Flat => "manufacture.bottom_flat",
        HoleBottom::Point => "manufacture.bottom_point",
    });
    let (count, diameter, depth) =
        (group.holes.len().to_string(), length_number(group.diameter, units, decimals), format_length(group.depth, units, decimals));
    solidcraft_ui_text::format("manufacture.drill_group", &[("count", &count), ("diameter", &diameter), ("depth", &depth), ("bottom", bottom)])
}

/// The cycle and the feed of Drill's form for the sort of tool that is not picked, a tap or any other,
/// for when one is picked again. A tap is not pecked, or fed, as the drill before it was.
#[derive(Default)]
struct Aside {
    cycle: usize,
    picked_cycle: bool,
    feed: f64,
    typed_feed: bool,
    feed_held: Option<HeldFeed>,
}

/// Drill: holes found on the model, a group at a time, or holes of any size or points picked on it.
pub(crate) struct DrillForm {
    setups: Vec<SetupChoice>,
    tools: Vec<ToolChoice>,
    pub setup: usize,
    /// What it drills: its place in [`DRILL_GEOMETRIES`].
    pub geometry: usize,
    /// The geometry the picks on the model were made for: another one forgets them.
    left_geometry: usize,
    /// Holes picked: each with its group and its place in the group.
    pub picked: super::picking::Picks<(usize, usize)>,
    /// Holes picked: each to its own bottom, or to the depth typed below its own top.
    pub own_bottoms: bool,
    /// Points picked, in model coordinates.
    pub points: Vec<[f64; 3]>,
    /// The holes the setup picked can drill, in groups, as the engine found them.
    found: Worked<Vec<HoleGroup>>,
    pub group: usize,
    /// The holes of the group picked on the model, when they are not all of them.
    pub holes: super::picking::HolePicks,
    /// The group the depth and the tool were last suited to.
    suited_to: Option<usize>,
    pub tool: usize,
    /// Whether the tool was picked by hand: until then it follows the holes' diameter.
    pub picked_tool: bool,
    pub cycle: usize,
    /// Whether the cycle was picked by hand: until then a reamer's holes are fed in and fed
    /// back out, a tap's are tapped, and another tool's are drilled.
    pub picked_cycle: bool,
    /// The pitch the tap cycle goes by, mm: the tool's own until typed, and 0 until then where it
    /// has none. It is for the tool called this: another one starts with its own.
    pub pitch: f64,
    pub typed_pitch: bool,
    pitch_of: Option<u32>,
    /// Whether the cycle and the feed are a tap's, and those of the other sort of tool.
    for_tap: bool,
    aside: Aside,
    /// mm a peck, for the pecking cycles: the tool's diameter until it is typed.
    pub peck: f64,
    pub typed_peck: bool,
    /// mm below the holes' top: what their own bottom asks for until it is typed.
    pub depth: f64,
    pub typed_depth: bool,
    /// Spindle speed, rev/min, and feed, mm/min: what the tool's cutting data gives until typed.
    pub rpm: f64,
    pub feed: f64,
    pub typed_rpm: bool,
    pub typed_feed: bool,
    /// The feed typed for each tooth, when that was typed last: it is held.
    pub feed_held: Option<HeldFeed>,
    /// The drilling these parameters would make.
    worked: Worked<OperationPreview>,
    /// The setup of the list the viewport was last told to draw.
    drawn_setup: Option<usize>,
    /// The drill operation being changed, when the form changes one: its `drill` parameters as
    /// kept. Its holes stay the ones it has.
    editing: Option<Edited>,
    pub error: Option<String>,
    /// Its heights (decision 0037 of the CAM work).
    pub heights: heights::HeightsForm,
    /// Whether it started from the defaults kept for its kind's forms (decision 0071 of the CAM work).
    pub(super) started: defaults::Started,
}

impl DrillForm {
    /// Takes the tool called `reference`, just made with Add Tool opened from this form: the
    /// tools that can cut it again, with that one picked.
    pub(super) fn take_tool(&mut self, app: &SolveApp, reference: u32) {
        self.tools = manufacture_tools(&app.session.doc, "drill");
        if let Some(at) = self.tools.iter().position(|t| t.reference == reference) {
            self.tool = at;
            self.picked_tool = true;
        }
    }

    /// For the setup the viewport draws, its largest group of holes and the tool that suits them.
    pub fn new(app: &SolveApp) -> DrillForm {
        let (setups, setup) = setups(app);
        let mut form = DrillForm {
            setups,
            tools: manufacture_tools(&app.session.doc, "drill"),
            setup,
            geometry: 0,
            left_geometry: 0,
            picked: super::picking::Picks::new(),
            own_bottoms: true,
            points: Vec::new(),
            found: Worked::new(),
            group: 0,
            holes: super::picking::HolePicks::new(),
            suited_to: None,
            tool: 0,
            picked_tool: false,
            cycle: 0,
            picked_cycle: false,
            pitch: 0.0,
            typed_pitch: false,
            pitch_of: None,
            for_tap: false,
            aside: Aside::default(),
            peck: 0.0,
            typed_peck: false,
            depth: 0.0,
            typed_depth: false,
            rpm: 0.0,
            feed: 0.0,
            typed_rpm: false,
            typed_feed: false,
            feed_held: None,
            worked: Worked::new(),
            drawn_setup: None,
            editing: None,
            heights: heights::HeightsForm::new([true; 4]),
            error: None,
            started: defaults::Started::Plain,
        };
        // A new form starts from the defaults kept for its kind's forms, where there are some.
        let (started, kept) = defaults::start(app, "drill");
        if let Some(kept) = kept {
            form.fill(&kept.values);
            if let Some(heights) = &kept.heights {
                form.heights = heights::HeightsForm::from_value(heights, [true; 4]);
            }
        }
        form.started = started;
        form
    }

    /// Its own settings from `base`, an operation's parameters or the defaults of its kind's forms: what is there was typed
    /// or chosen, and what is not follows the tool.
    fn fill(&mut self, base: &Value) {
        let cycle = base["cycle"]["type"].as_str();
        (self.cycle, self.picked_cycle) = (CYCLES.iter().position(|c| Some(c.0) == cycle).unwrap_or(0), cycle.is_some());
        (self.peck, self.typed_peck) = base["cycle"]["peck"].as_f64().map_or((0.0, false), |v| (v, true));
        (self.rpm, self.typed_rpm) = base["rpm"].as_f64().map_or((0.0, false), |v| (v, true));
        (self.feed, self.typed_feed) = base["feed"].as_f64().map_or((0.0, false), |v| (v, true));
    }

    /// The form for changing the drill operation `id`: its tool, cycle, depth, speed and feed, on
    /// the holes it has. Why not, when the design has no such drill operation.
    pub fn edit(app: &SolveApp, id: &str) -> Result<DrillForm, String> {
        let (setup, name, tool, kind, base) = kept_operation(app, id)?;
        if kind != "drill" {
            return Err(format!("operation {id} is not a drill operation"));
        }
        let mut form = DrillForm::new(app);
        form.setups = vec![setup];
        form.setup = 0;
        (form.tool, form.picked_tool) = (kept_tool(&form.tools, tool)?, true);
        // An operation being changed starts from itself, never from the defaults; its cycle is the one it has.
        form.fill(&base);
        (form.picked_cycle, form.started) = (true, defaults::Started::Plain);
        // What it has is for the tool it has.
        (form.for_tap, form.pitch_of) = (form.tap().is_some(), Some(tool));
        let pitch = base["cycle"]["pitch"].as_f64();
        (form.pitch, form.typed_pitch) = (pitch.or(form.tap()).unwrap_or(0.0), pitch.is_some() && pitch != form.tap());
        (form.depth, form.typed_depth) = (base["depth"].as_f64().unwrap_or(0.0), true);
        form.heights = heights::HeightsForm::kept(app, id, [true; 4]);
        // Its holes or points picked stay the ones it has.
        let has = |key: &str| base[key].as_array().is_some_and(|picks| !picks.is_empty());
        if has("picked") {
            (form.geometry, form.own_bottoms) = (HOLES_PICKED, form.depth == 0.0);
        } else if has("points") {
            form.geometry = POINTS_PICKED;
        }
        form.left_geometry = form.geometry;
        form.editing = Some(Edited { id: json!(id), title: name, base, ..Edited::default() });
        Ok(form)
    }

    /// The holes picked on the model (holes picked) as the holes found have them: each hole's
    /// group, its centre and the point it was clicked at, in the order they were picked.
    fn picked_holes(&self) -> Vec<(&HoleGroup, solidcraft_kernel::api::Vec3)> {
        self.picked.picked().into_iter().filter_map(|((group, _), point)| self.groups().get(group).map(|g| (g, point))).collect()
    }

    /// Whether there is something to drill: a group of holes, or holes or points picked.
    fn has_holes(&self) -> bool {
        self.editing.is_some()
            || match self.geometry {
                HOLES_PICKED => !self.picked_holes().is_empty(),
                POINTS_PICKED => !self.points.is_empty(),
                _ => self.picked().is_some(),
            }
    }

    /// Takes the point clicked on the model since the last frame, if one was: picked, or taken
    /// out when one picked is that near.
    fn take_point(&mut self, app: &mut SolveApp, ctx: &egui::Context) -> bool {
        let Some(point) = super::picking::clicked_spot(app, ctx) else { return false };
        // To the micron: a click is no more exact than that.
        let micron = |v: f64| (v * 1e6).round() / 1e6;
        let at = [micron(point.x), micron(point.y), micron(point.z)];
        let near = |p: &[f64; 3]| manufacture_measure::apart_in_space((*p).into(), at.into()) <= SAME_POINT;
        match self.points.iter().position(near) {
            Some(picked) => {
                self.points.remove(picked);
            }
            None => self.points.push(at),
        }
        true
    }

    /// What is missing before holes can be drilled, if anything.
    pub fn missing(&self) -> Option<&'static str> {
        if self.setups.is_empty() {
            Some(tr("manufacture.no_setup"))
        } else if self.tools.is_empty() {
            Some(tr("manufacture.no_tool_for_drill"))
        } else {
            None
        }
    }

    /// The groups of holes found, none while they could not be.
    pub fn groups(&self) -> &[HoleGroup] {
        self.found.get().map_or(&[], |(_, groups)| groups.as_slice())
    }

    fn picked(&self) -> Option<&HoleGroup> {
        self.groups().get(self.group)
    }

    /// The tool that suits holes of `diameter`: the widest that is no wider, else the narrowest.
    /// A tap or a reamer is never picked this way: a tap is wider than the hole it threads, a
    /// reamer finishes a hole another tool has made, and whether a hole is to be tapped or
    /// reamed is not the model's to say.
    fn fitting_tool(&self, diameter: f64) -> usize {
        // Of the tools made for it, when there are any: the others are there to be picked.
        let made_for_it = self.tools.iter().any(|tool| tool.starts);
        let drills = || self.tools.iter().enumerate().filter(|(_, tool)| tool.pitch.is_none() && !tool.reams && (tool.starts || !made_for_it));
        let fits = drills().filter(|(_, tool)| tool.diameter <= diameter + 1e-6).max_by(wider);
        fits.or(drills().min_by(narrower)).map_or(0, |(at, _)| at)
    }

    /// The pitch of the tool picked, when it is a tap.
    fn tap(&self) -> Option<f64> {
        self.tools.get(self.tool).and_then(|tool| tool.pitch)
    }

    /// The pitch that is tapped at, where the tool is a tap or the cycle is the tap's: 0 where
    /// there is none yet.
    fn tapped(&self) -> Option<f64> {
        if word(&CYCLES, self.cycle) == "tap" { Some(self.pitch) } else { self.tap() }
    }

    /// Suits the cycle, the feed and the pitch to the tool, when another one is picked (decision
    /// 0057 of the CAM work).
    fn suit_cycle(&mut self) {
        let Some((number, reams)) = self.tools.get(self.tool).map(|tool| (tool.reference, tool.reams)) else { return };
        let own = self.tap();
        // What was picked and typed for a drill is not for a tap, nor the other way round.
        if self.for_tap != own.is_some() {
            let now =
                Aside { cycle: self.cycle, picked_cycle: self.picked_cycle, feed: self.feed, typed_feed: self.typed_feed, feed_held: self.feed_held };
            let before = std::mem::replace(&mut self.aside, now);
            (self.cycle, self.picked_cycle) = (before.cycle, before.picked_cycle);
            (self.feed, self.typed_feed, self.feed_held) = (before.feed, before.typed_feed, before.feed_held);
            self.for_tap = own.is_some();
        }
        if self.pitch_of != Some(number) {
            (self.pitch_of, self.typed_pitch) = (Some(number), false);
        }
        // No pitch typed is the tool's own.
        self.typed_pitch &= self.pitch > 0.0;
        if !self.typed_pitch {
            self.pitch = own.unwrap_or(0.0);
        }
        // Until another cycle is picked a tap's holes are tapped, a reamer's are fed in and fed back
        // out, and another tool's are neither.
        if !self.picked_cycle {
            let at = |name: &str| CYCLES.iter().position(|cycle| cycle.0 == name).unwrap_or(0);
            if own.is_some() {
                self.cycle = at("tap");
            } else if reams {
                self.cycle = at("ream");
            } else if [at("ream"), at("tap")].contains(&self.cycle) {
                self.cycle = 0;
            }
        }
    }

    /// The depth the tool picked takes `group` to when none is typed, and what it is measured
    /// to: a drill's by the holes' bottom ([`drill_depth`]); a tap's to its tip, a few pitches
    /// past a through hole and one pitch short of a blind one's bottom.
    fn suited_depth(&self, group: &HoleGroup) -> (f64, &'static str) {
        manufacture_hole_depth(group, self.tapped().filter(|pitch| *pitch > 0.0))
    }

    /// The `cam.op.drill` parameters: the group's centres and top, the depth its bottom asks for
    /// or the one typed, and the cycle. A speed or feed that was not typed is left to the command.
    /// A drill operation being changed keeps its own holes, top and the rest as kept.
    pub fn params(&self) -> Value {
        let cycle = match word(&CYCLES, self.cycle) {
            "tap" => json!({"type": "tap", "pitch": self.pitch}),
            plain @ ("drill" | "ream") => json!({"type": plain, "dwell": 0.0}),
            pecking => json!({"type": pecking, "peck": self.peck}),
        };
        let tap_cycle = cycle["type"] == "tap";
        // Holes picked go to their own bottoms unless a depth is typed (to the tip).
        let own = self.geometry == HOLES_PICKED && self.own_bottoms;
        let depth = if own { 0.0 } else { self.depth };
        let micron = |v: f64| (v * 1e6).round() / 1e6;
        let mut drill = match (&self.editing, self.picked()) {
            (Some(edited), _) => {
                let mut kept = edited.base.clone();
                // A cycle's dwell stays as kept; the form does not show it.
                let plain = cycle["type"] == kept["cycle"]["type"] && matches!(cycle["type"].as_str(), Some("drill" | "ream"));
                kept["depth"] = json!(depth);
                if self.geometry == HOLES_PICKED {
                    kept["depth_to"] = json!("tip");
                }
                if !plain {
                    kept["cycle"] = cycle;
                }
                kept
            }
            (None, _) if self.geometry == HOLES_PICKED => {
                let picked: Vec<[f64; 3]> = self.picked_holes().iter().map(|(_, p)| [micron(p.x), micron(p.y), micron(p.z)]).collect();
                json!({"picked": picked, "depth": depth, "depth_to": "tip", "cycle": cycle})
            }
            (None, _) if self.geometry == POINTS_PICKED => {
                json!({"points": self.points, "depth": depth, "depth_to": "tip", "cycle": cycle})
            }
            (None, Some(group)) => {
                let (suited, to) = self.suited_depth(group);
                let depth = if self.typed_depth { self.depth } else { suited };
                json!({"holes": self.holes.of(group), "top": group.top, "depth": depth, "depth_to": to, "cycle": cycle})
            }
            (None, None) => json!({"holes": [], "top": null, "depth": self.depth, "depth_to": "tip", "cycle": cycle}),
        };
        set_or_clear(&mut drill, "rpm", self.typed_rpm.then_some(self.rpm));
        // The tap cycle's feed is its pitch times its speed: never typed.
        set_or_clear(&mut drill, "feed", given_feed(self.typed_feed && !tap_cycle, self.feed_held, self.feed));
        with_heights(
            &self.heights,
            json!({
                "setup": self.setups.get(self.setup).map_or("", |s| s.id.as_str()),
                "tool": self.tools.get(self.tool).map_or(0, |t| t.reference),
                "drill": drill,
            }),
        )
    }

    /// Finds the setup's holes and works the drilling out, when the design or a field changed,
    /// and shows what was not typed as the holes and the tool give it.
    fn refresh(&mut self, app: &SolveApp) {
        // An operation being changed keeps its holes: nothing is looked for or suited to them.
        if self.editing.is_none() {
            let setup = self.setups.get(self.setup).map_or("", |s| s.id.as_str()).to_string();
            if self.found.find_beside(app, &json!(setup), {
                let setup = setup.clone();
                move |s| manufacture_holes(s, &setup)
            }) {
                // Other holes: start from their largest group again.
                (self.group, self.suited_to) = (0, None);
            }
            if self.found.get().is_some() && self.group >= self.groups().len() {
                self.group = 0;
            }
            if self.geometry == HOLES_PICKED {
                // The drill that suits the smallest hole picked, unless one was picked.
                let smallest = self.picked_holes().iter().map(|(group, _)| group.diameter).min_by(f64::total_cmp);
                if let Some(diameter) = smallest.filter(|_| !self.picked_tool) {
                    self.tool = self.fitting_tool(diameter);
                }
            }
            if self.geometry != 0 {
                // A depth below each one's own top: as deep as the tool is wide until one is typed.
                if !self.typed_depth {
                    self.depth = self.tools.get(self.tool).map_or(self.depth, |tool| tool.diameter);
                }
            } else {
                if self.suited_to != Some(self.group) {
                    // Another group: its own depth, and the tool that suits it unless one was picked.
                    (self.suited_to, self.typed_depth) = (Some(self.group), false);
                    if let Some(diameter) = self.picked().map(|group| group.diameter).filter(|_| !self.picked_tool) {
                        self.tool = self.fitting_tool(diameter);
                    }
                }
                // (Before its depth, which goes by the cycle.)
                self.suit_cycle();
                if let Some(suited) = self.picked().map(|group| self.suited_depth(group).0).filter(|_| !self.typed_depth) {
                    self.depth = suited;
                }
            }
        }
        self.suit_cycle();
        if !self.typed_peck {
            self.peck = self.tools.get(self.tool).map_or(self.peck, |tool| tool.diameter);
        }
        // Nothing is worked out of what is still being looked for the first time (decision 0070 of the CAM work): the form
        // says it is working, and refuses nothing yet.
        if self.found.working().is_some() && self.found.get().is_none() {
            return;
        }
        // Twice: a feed held for each tooth follows the speed the first gives.
        for _ in 0..2 {
            HeldFeed::follow(&mut self.feed_held, &mut self.feed, self.rpm);
            let params = self.params();
            if !self.worked.refresh_beside(app, &params, {
                let params = params.clone();
                move |s| manufacture_preview(s, "cam.op.drill", &params)
            }) {
                return;
            }
            self.error = None;
            if self.worked.result.is_err() {
                let (typed, shown) = ((self.typed_rpm, self.typed_feed), (self.rpm, self.feed));
                (self.rpm, self.feed) = unworked(&self.tools, self.tool, self.worked.tool, typed, shown);
            }
            if let Ok(preview) = &self.worked.result {
                if !self.typed_rpm {
                    self.rpm = preview.rpm.round();
                }
                if !self.typed_feed {
                    self.feed = preview.feed;
                }
                // Drilling holds its feed a revolution, also one an operation was kept with.
                if self.typed_feed && self.feed_held.is_none() && self.rpm > 0.0 {
                    self.feed_held = Some(HeldFeed { each: self.feed / self.rpm, a_minute: self.rpm });
                }
            }
        }
    }

    /// Runs the command: the form again, with the reason, when the drilling can't be worked out
    /// or the command refuses.
    pub fn accept(mut self, app: &mut SolveApp) -> Option<DrillForm> {
        self.refresh(app);
        if self.missing().is_some() || !self.has_holes() || self.worked.result.is_err() {
            return Some(self);
        }
        let mut params = self.params();
        let made = match &self.editing {
            Some(edited) => run_edit(
                app,
                edited,
                json!({"id": edited.id, "tool": params["tool"], "heights": params.get("heights").cloned().unwrap_or_else(|| json!({})), "drill": params["drill"].take()}),
            ),
            None => app.run("cam.op.drill", params),
        };
        match made {
            Ok(_) => None,
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<DrillForm> {
        let mut tab = app.manufacture_workspace.form_tabs.get(DRILL_TAB).copied().unwrap_or_default();
        // A height waits for its point while its tab is open.
        if tab != Tab::Heights {
            self.heights.let_go();
        }
        // A point clicked on the model for one of its heights is that height's, not a pick of the form's own.
        self.heights.take_point(app, ctx);
        // With Geometry open, what is picked on the model is what is drilled (decisions 0030 and 0040 of the CAM work):
        // a group chosen from the row's list forgets it, and a hole or a point clicked is taken and
        // worked out. Another geometry forgets what was picked for the last, and its depth.
        let picks = self.editing.is_none();
        if picks && self.geometry != self.left_geometry {
            self.holes.forget(app);
            self.picked.forget(app);
            self.points.clear();
            (self.left_geometry, self.suited_to, self.typed_depth) = (self.geometry, None, false);
        }
        if picks && self.geometry == 0 {
            self.holes.follow_row(app, self.group);
        }
        self.refresh(app);
        if picks {
            let found = self.found.get().map(|(key, _)| key);
            let setup = self.setups.get(self.setup).map_or("", |s| s.id.as_str()).to_string();
            let (choosing, busy) = (tab == Tab::Geometry, self.heights.picking());
            let changed = match self.geometry {
                // With another tab open a click is taken, and nothing is done with it.
                HOLES_PICKED if !choosing => {
                    super::picking::faces_again(app);
                    let let_go = self.picked.let_go_of_others(found);
                    if !busy {
                        self.picked.hold(app, ctx, "Holes");
                    }
                    let_go
                }
                POINTS_PICKED if !choosing => {
                    if !busy {
                        super::picking::clicked_spot(app, ctx);
                    }
                    false
                }
                _ if !choosing => {
                    super::picking::faces_again(app);
                    self.holes.hold(app, ctx, found, busy)
                }
                HOLES_PICKED => {
                    super::picking::faces_again(app);
                    let on_hole = |app: &SolveApp, point| manufacture_hole_at(&app.session, &setup, point).ok().flatten();
                    self.picked.take(app, ctx, "Holes", found, on_hole).is_some()
                }
                POINTS_PICKED => !busy && self.take_point(app, ctx),
                _ => {
                    super::picking::faces_again(app);
                    let groups = self.found.get().map_or(&[][..], |(_, groups)| groups.as_slice());
                    self.holes.take(app, ctx, found, &setup, groups, &mut self.group)
                }
            };
            if changed {
                self.refresh(app);
            }
        }
        let picking = self.picked().filter(|_| picks && self.geometry == 0).map(|group| self.holes.says(group.holes.len()));
        let geometries = labels(&DRILL_GEOMETRIES);
        let picked_widths: Vec<f64> = self.picked_holes().iter().map(|(group, _)| group.diameter).collect();
        let holes_said = picked_said(&picked_widths, units, decimals);
        let points_said = match self.points.len() {
            0 => tr("manufacture.drill_picked_none").to_string(),
            1 => tr("manufacture.drill_points_value_one").to_string(),
            count => solidcraft_ui_text::format("manufacture.drill_points_value", &[("count", &count.to_string())]),
        };
        let picked_hint = tr(if self.picked.missed { "manufacture.hole_pick_missed" } else { "manufacture.drill_picked_hint" });
        // Nothing picked yet: nothing to work out, and nothing refused.
        let nothing = !self.has_holes();
        let setup_labels: Vec<&str> = self.setups.iter().map(|s| s.label.as_str()).collect();
        let tool_labels = tool_labels(&self.tools);
        let tool_labels: Vec<&str> = tool_labels.iter().map(String::as_str).collect();
        let group_labels: Vec<String> = self.groups().iter().map(|group| group_label(group, units, decimals)).collect();
        let group_labels: Vec<&str> = group_labels.iter().map(String::as_str).collect();
        let cycles = labels(&CYCLES);
        // The widths the form compares while a tool is being picked: the group's, or the
        // smallest hole picked.
        let narrowest = match self.geometry {
            HOLES_PICKED => picked_widths.iter().copied().min_by(f64::total_cmp),
            POINTS_PICKED => None,
            _ => self.groups().get(self.group).map(|group| group.diameter),
        };
        let tool_widths: Vec<f64> = self.tools.iter().map(|tool| tool.diameter).collect();
        let missing = self.missing();
        let ready = missing.is_none() && self.has_holes() && self.worked.result.is_ok();
        let time = self.worked.get().filter(|_| !nothing).map(|(_, preview)| minutes_seconds(preview.cut_minutes));
        // How the depth is measured: for the holes picked, or as the operation being changed keeps it.
        let past = format_length(MANUFACTURE_BREAKTHROUGH, units, decimals);
        let tap = self.tapped();
        let tap_cycle = word(&CYCLES, self.cycle) == "tap";
        let own = self.geometry == HOLES_PICKED && self.own_bottoms;
        let measured = match &self.editing {
            _ if own && tap.is_some() => Some(tr("manufacture.drill_depth_own_tap").to_string()),
            _ if own => Some(solidcraft_ui_text::format("manufacture.drill_depth_own", &[("past", &past)])),
            _ if tap.is_some() => Some(tr("manufacture.drill_depth_tap").to_string()),
            _ if self.geometry == POINTS_PICKED => Some(tr("manufacture.drill_depth_points").to_string()),
            _ if self.geometry != 0 => Some(tr("manufacture.drill_depth_tip").to_string()),
            Some(edited) if edited.base["depth_to"] == "full_diameter" => Some(tr("manufacture.drill_depth_point").to_string()),
            Some(_) => Some(tr("manufacture.drill_depth_tip").to_string()),
            None => self.picked().map(|group| match group.bottom {
                HoleBottom::Through => solidcraft_ui_text::format("manufacture.drill_depth_through", &[("past", &past)]),
                HoleBottom::Point => tr("manufacture.drill_depth_point").to_string(),
                HoleBottom::Flat => tr("manufacture.drill_depth_flat").to_string(),
            }),
        };
        // The holes of an operation being changed: how many it has.
        let kept_holes = self.editing.as_ref().map(|edited| {
            let count: usize = ["holes", "picked", "points"].iter().map(|key| edited.base[*key].as_array().map_or(0, Vec::len)).sum();
            solidcraft_ui_text::format("manufacture.drill_holes_kept", &[("count", &count.to_string())])
        });
        let holes_row = tr(if self.geometry == POINTS_PICKED { "manufacture.drill_points" } else { "manufacture.drill_holes" });
        // The setup picked is the one the viewport draws, so the holes are seen on its own stock.
        if self.drawn_setup != Some(self.setup)
            && let Some(picked) = self.setups.get(self.setup)
        {
            app.manufacture_workspace.active_setup = Some(picked.id.clone());
            self.drawn_setup = Some(self.setup);
        }
        let no_pitch = tap_cycle && self.pitch <= 0.0;
        // A tap is wider than the hole it threads: whether the hole is its size is the engine's to say.
        let wider =
            kept_holes.is_none() && tap.is_none() && narrowest.zip(tool_widths.get(self.tool)).is_some_and(|(hole, tool)| *tool > hole + 1e-6);
        // Points picked are drilled where they are, whatever is found.
        let changed = self.editing.is_none() && self.geometry != POINTS_PICKED && self.found.changed;
        let none_found = kept_holes.is_none() && self.geometry != POINTS_PICKED && group_labels.is_empty();
        // Why no holes could be looked for, that there are none to drill from here, or that none are picked.
        let to_pick = if none_found {
            Some(self.found.trouble().filter(|why| !why.is_empty()).unwrap_or(tr("manufacture.drill_no_holes")).to_string())
        } else {
            nothing.then(|| tr("manufacture.drill_pick_missing").to_string())
        };
        // With nothing to work out yet, what the tool itself has to be checked for.
        let warnings = match self.worked.get() {
            Some((_, preview)) if !nothing => preview.warnings.clone(),
            _ => {
                let text = self.tools.get(self.tool).filter(|_| !tap_cycle).and_then(|tool| tool.drilling_warning.clone());
                text.map(|text| Warning { about: About::Tool, text }).into_iter().collect()
            }
        };
        let mut tabs = [(Tab::Tool, wider), (Tab::Geometry, changed || to_pick.is_some()), (Tab::Heights, false), (Tab::Passes, no_pitch)];
        for (tab, look) in &mut tabs {
            *look |= form_tabs::warned(&warnings, *tab);
        }
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (title, ok) = window_words(&self.editing, "cmd.cam_op_drill");
        let (mut new_tool, mut forget) = (false, false);
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_drill"), "cam_drill", &title)
            .placed(pivot, at)
            .cards(FORM_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), Some(tr("manufacture.save_defaults")))
            .show(ctx, ready, |ui| {
                if let Some(missing) = missing {
                    ui_kit::text(ui, missing, ui_kit::Text::Note("manufacture_drill_missing"));
                    // With no tool to cut with, one can be made here and the form comes back with it.
                    if self.tools.is_empty() {
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                    }
                    return;
                }
                form_tabs::page(ui, &mut tab, &tabs, |ui, tab| match tab {
                    Tab::Tool => {
                        form_tabs::group(ui, "manufacture.group_tool");
                        let tool = self.tool;
                        helped(ui, "manufacture.help_tool", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.field_tool"), "manufacture_drill_tool", &mut self.tool, &tool_labels)
                        });
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                        self.picked_tool |= self.tool != tool;
                        if tap_cycle {
                            // Its speed is typed; its feed follows, one pitch a turn.
                            let pitch = self.pitch;
                            self.typed_rpm |= ui_kit::row(ui, tr("manufacture.face_spindle_speed"), |ui| {
                                ui_kit::number_field(ui, &mut self.rpm, 0.0..=MAX_RPM, 10.0, " rpm")
                            })
                            .changed();
                            let (_, unit) = unit_scale(units);
                            let each = format!("{} {unit}/rev", length_number(pitch, units, decimals));
                            ui_kit::value_row(ui, tr("manufacture.feed_per_rev"), &each);
                            form_tabs::said(ui, tr("manufacture.drill_tap_feed"));
                        } else {
                            let (rpm, feed) = speed_and_feed(ui, &mut self.rpm, (&mut self.feed, &mut self.feed_held), None, units);
                            self.typed_rpm |= rpm;
                            self.typed_feed |= feed;
                        }
                    }
                    Tab::Geometry => {
                        form_tabs::group(ui, "manufacture.group_what_to_cut");
                        if let (Some(kept), Some(setup)) = (&kept_holes, setup_labels.first()) {
                            // An operation stays in its setup and on its holes.
                            helped(ui, "manufacture.help_setup", |ui| ui_kit::value_row(ui, tr("manufacture.field_setup"), setup));
                            let geometry = geometries.get(self.geometry).copied().unwrap_or_default();
                            helped(ui, "manufacture.help_drill_geometry", |ui| ui_kit::value_row(ui, tr("manufacture.drill_geometry"), geometry));
                            ui_kit::value_row(ui, holes_row, kept);
                            return;
                        }
                        helped(ui, "manufacture.help_setup", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_drill_setup", &mut self.setup, &setup_labels)
                        });
                        helped(ui, "manufacture.help_drill_geometry", |ui| {
                            let label = tr("manufacture.drill_geometry");
                            ui_kit::choice_row(ui, label, "manufacture_drill_geometry", &mut self.geometry, &geometries)
                        });
                        if self.geometry == POINTS_PICKED {
                            // Points need no hole: a vertex, a centre or a place on a face.
                            ui_kit::value_row(ui, holes_row, &points_said);
                            form_tabs::said(ui, tr("manufacture.drill_points_hint"));
                        } else if none_found {
                            // Said below, with every tab.
                        } else if self.geometry == HOLES_PICKED {
                            ui_kit::value_row(ui, holes_row, &holes_said);
                            form_tabs::said(ui, picked_hint);
                        } else {
                            helped(ui, "manufacture.help_drill_holes", |ui| {
                                ui_kit::choice_row(ui, tr("manufacture.drill_holes"), "manufacture_drill_holes", &mut self.group, &group_labels)
                            });
                            if let Some(picking) = &picking {
                                form_tabs::said(ui, picking);
                            }
                        }
                    }
                    Tab::Heights => {
                        form_tabs::group(ui, "manufacture.group_heights");
                        // Holes picked go each to its own bottom, or a depth typed below each one's top; with a
                        // bottom height all go down to that.
                        let replaced = self.heights.replaces_bottom();
                        let own_row = self.geometry == HOLES_PICKED;
                        if replaced {
                            form_tabs::said(ui, tr("manufacture.depth_replaced"));
                        }
                        if own_row && !replaced {
                            let box_of = ui_kit::checkbox(ui, tr("manufacture.drill_own_bottoms"), &mut self.own_bottoms);
                            if box_of.changed() && !self.own_bottoms && self.depth <= 0.0 {
                                self.depth = tool_widths.get(self.tool).copied().unwrap_or(1.0);
                            }
                            ui_kit::BackingTooltipExt::backing_on_hover_text(box_of, tr("manufacture.help_drill_own_bottoms"));
                        }
                        if !replaced && !(own_row && self.own_bottoms) {
                            self.typed_depth |= helped(ui, "manufacture.help_drill_depth", |ui| {
                                ui_kit::row(ui, tr("manufacture.drill_depth"), |ui| ui_kit::length_field(ui, &mut self.depth, units, decimals))
                            })
                            .changed();
                        }
                        if let Some(measured) = measured.as_ref().filter(|_| !replaced) {
                            form_tabs::said(ui, measured);
                        }
                        self.heights.rows(ui, units, decimals, self.worked.get().map(|(_, preview)| heights::Seen::of(preview)).as_ref());
                    }
                    Tab::Passes => {
                        let cycle = self.cycle;
                        form_tabs::group(ui, "manufacture.group_cycle");
                        helped(ui, "manufacture.help_drill_cycle", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.drill_cycle"), "manufacture_drill_cycle", &mut self.cycle, &cycles)
                        });
                        self.picked_cycle |= self.cycle != cycle;
                        if word(&CYCLES, self.cycle) == "tap" {
                            self.typed_pitch |= helped(ui, "manufacture.help_thread_pitch", |ui| {
                                ui_kit::row(ui, tr("manufacture.tool_thread_pitch"), |ui| ui_kit::length_field(ui, &mut self.pitch, units, decimals))
                            })
                            .changed();
                        }
                        if matches!(word(&CYCLES, self.cycle), "peck" | "chip_break") {
                            self.typed_peck |= helped(ui, "manufacture.help_drill_peck", |ui| {
                                ui_kit::row(ui, tr("manufacture.drill_peck"), |ui| ui_kit::length_field(ui, &mut self.peck, units, decimals))
                            })
                            .changed();
                        }
                    }
                    Tab::Linking => {}
                });
                form_tabs::below(ui, |ui| {
                    if let Some(what) = &to_pick {
                        let what = in_units(ui, what);
                        form_tabs::to_do(ui, &mut tab, Tab::Geometry, &what);
                    }
                    if wider {
                        form_tabs::to_do(ui, &mut tab, Tab::Tool, tr("manufacture.drill_tool_wider"));
                    }
                    if no_pitch {
                        form_tabs::to_do(ui, &mut tab, Tab::Passes, tr("manufacture.thread_pitch_missing"));
                    }
                    if changed {
                        form_tabs::to_do(ui, &mut tab, Tab::Geometry, tr("manufacture.found_changed"));
                    }
                    let facts: Vec<(&str, &str)> = [(tr("manufacture.face_time"), time.as_deref())]
                        .into_iter()
                        .filter_map(|(name, value)| value.map(|value| (name, value)))
                        .collect();
                    forget = defaults::line(ui, &self.started);
                    form_tabs::strip(ui, &mut tab, &warnings, &facts, self.worked.working().or(self.found.working()));
                    for note in self.worked.get().map(|(_, preview)| preview.notes.as_slice()).unwrap_or_default() {
                        let note = in_units(ui, note);
                        form_tabs::said(ui, &note);
                    }
                    if ready {
                        ui_kit::text(ui, preview_note(&self.editing), ui_kit::Text::Note("manufacture_drill_preview_note"));
                    }
                    refusal(ui, self.error.as_deref().or(self.worked.trouble().filter(|_| !nothing && !no_pitch)));
                });
            });
        app.manufacture_workspace.form_tabs.insert(DRILL_TAB, tab);
        if new_tool {
            let kind = match word(&CYCLES, self.cycle) {
                "ream" => "reamer",
                "tap" => "tap",
                _ => "drill",
            };
            new_tool_for(app, Dialog::Drill(self), kind);
            return None;
        }
        if forget {
            defaults::forget(app, "drill", tr("cmd.cam_op_drill"));
            self.started = defaults::Started::Plain;
        }
        match action {
            ui_kit::Action::Ok => self.accept(app),
            // Kept as the defaults of its kind's forms; the form stays open.
            ui_kit::Action::Apply => {
                defaults::save(app, "drill", "drill", tr("cmd.cam_op_drill"), &self.params());
                Some(self)
            }
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}

/// Minutes as `min:s`, to the nearest second.
fn minutes_seconds(minutes: f64) -> String {
    let seconds = (minutes * 60.0).round().clamp(0.0, 1e9) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The post folder Post Process lists and adds to: `cam/posts` in SolidCraft's data folder (decision
/// 0039 of the CAM work), or the one a test gives; a test given none has none, and leaves the
/// person's own alone.
fn post_folder(app: &SolveApp) -> Option<String> {
    match &app.manufacture_workspace.post_folder {
        Some(folder) => Some(folder.clone()),
        None if cfg!(test) => None,
        None => manufacture_post_folder(),
    }
}

/// Post Process: a setup's program, for one controller, saved to a file.
pub(crate) struct PostForm {
    setups: Vec<SetupChoice>,
    /// The posts built in, then the post folder's.
    library: CamPostLibrary,
    pub setup: usize,
    /// The operations selected in the browser when it opened, to post alone (decision 0074 of the CAM work).
    pub chosen: Option<Chosen>,
    pub post: usize,
    pub units: usize,
    pub program_number: u32,
    /// The program's name; the setup's when empty.
    pub program_name: String,
    /// Whether the post's optional stop is written before tool changes, where it has one.
    pub optional_stop: bool,
    /// The post's own properties as set here, by id: those not here have their defaults. They
    /// are the post's alone, so another post picked starts from its own defaults.
    pub properties: std::collections::BTreeMap<String, Value>,
    /// The post `properties` belong to (what `cam.post` takes as `post`).
    properties_of: String,
    /// What adding a post file to the folder said.
    pub added: Option<String>,
    /// The program these choices would save, or why there would be none.
    worked: Worked<ProgramPreview>,
    pub error: Option<String>,
    /// The finding of the program last clicked: its line is marked in the program, and scrolled to once
    /// (decision 0068 of the CAM work).
    pub picked: Option<usize>,
    scroll: bool,
}

impl PostForm {
    /// For the setup the viewport draws, in Manufacture's units, for the Haas-style post.
    pub fn new(app: &SolveApp) -> PostForm {
        let (setups, setup) = setups(app);
        // Operations selected in the browser: their setup, and they are what is posted unless every one is chosen.
        let chosen = Chosen::of(app);
        let setup = chosen.as_ref().and_then(|chosen| setups.iter().position(|s| s.id == chosen.setup)).unwrap_or(setup);
        let library = manufacture_post_library(post_folder(app).as_deref());
        // A turning setup's program is a lathe's (decision 0078 of the CAM work).
        let usual = if turning_active(app) { "haas_lathe" } else { "haas_mill" };
        let post = library.posts.iter().position(|post| post.post == usual).unwrap_or(0);
        let units = usize::from(imperial(&super::units(app)));
        PostForm {
            setups,
            library,
            setup,
            chosen,
            post,
            units,
            program_number: 1,
            program_name: String::new(),
            optional_stop: true,
            properties: std::collections::BTreeMap::new(),
            properties_of: String::new(),
            added: None,
            worked: Worked::new(),
            error: None,
            picked: None,
            scroll: false,
        }
    }

    /// The post picked.
    pub fn entry(&self) -> Option<&CamPostEntry> {
        self.library.posts.get(self.post)
    }

    /// Where the post library has `post` (an id or a file), for a test to pick it.
    #[cfg(test)]
    pub fn post_index(&self, post: &str) -> Option<usize> {
        self.library.posts.iter().position(|entry| entry.post == post)
    }

    /// The `cam.post` parameters, without the file.
    pub fn params(&self) -> Value {
        let entry = self.entry();
        let mut params = json!({
            "setup": self.setups.get(self.setup).map_or("", |s| s.id.as_str()),
            "post": entry.map_or("", |p| p.post.as_str()),
            "units": word(&UNITS, self.units),
            "program_number": self.program_number,
            "optional_stop": self.optional_stop,
        });
        if !self.program_name.trim().is_empty() {
            params["program_name"] = json!(self.program_name.trim());
        }
        let setup = self.setups.get(self.setup).map_or("", |s| s.id.as_str());
        if let Some(only) = self.chosen.as_ref().and_then(|chosen| chosen.only(setup)) {
            params["operations"] = json!(only);
        }
        // Only what differs from the post's own defaults, and only for the post picked.
        let set: serde_json::Map<String, Value> = entry
            .filter(|entry| entry.post == self.properties_of)
            .into_iter()
            .flat_map(|entry| &entry.properties)
            .filter_map(|property| {
                self.properties.get(&property.id).filter(|value| **value != property.default).map(|value| (property.id.clone(), value.clone()))
            })
            .collect();
        if !set.is_empty() {
            params["properties"] = Value::Object(set);
        }
        params
    }

    /// The posts listed again, the folder read afresh, and `pick` picked where it is listed.
    fn reload(&mut self, app: &SolveApp, pick: Option<&str>) {
        let picked = pick.map(str::to_string).or_else(|| self.entry().map(|entry| entry.post.clone()));
        self.library = manufacture_post_library(post_folder(app).as_deref());
        self.post = picked.and_then(|post| self.library.posts.iter().position(|entry| entry.post == post)).unwrap_or(0);
    }

    /// The post's labels for the Post row: its name, and where two have one name, who made each
    /// and which version, or its file.
    fn post_labels(&self) -> Vec<String> {
        let posts = &self.library.posts;
        posts
            .iter()
            .map(|entry| {
                let shared = posts.iter().filter(|other| other.name == entry.name).count() > 1;
                let more = [entry.vendor.as_str(), entry.version.as_str()].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ");
                let file = entry.file.as_deref().map(|file| file.rsplit(['/', '\\']).next().unwrap_or(file));
                match (shared, more.is_empty(), file) {
                    (false, _, _) => entry.name.clone(),
                    (true, false, _) => format!("{} ({more})", entry.name),
                    (true, true, Some(file)) => format!("{} ({file})", entry.name),
                    (true, true, None) => entry.name.clone(),
                }
            })
            .collect()
    }

    /// Asks for a post file, then copies it into the post folder (in place of the folder's
    /// own of that post, a newer version) and picks it. The form comes back as it was when no
    /// file is chosen, and with the reason when the file is no post.
    fn add_post(self, app: &mut SolveApp) -> Option<PostForm> {
        if app.file_picker_busy() {
            return Some(self);
        }
        app.pick_open_for(&["json"], move |app, path| {
            let mut form = self;
            if let Some(path) = path {
                let mut params = json!({"file": path, "replace": true});
                if let Some(folder) = &form.library.folder {
                    params["folder"] = json!(folder);
                }
                match app.run("cam.posts.add", params) {
                    Ok(added) => {
                        form.reload(app, added["post"].as_str());
                        let name = added["name"].as_str().unwrap_or_default();
                        form.added = Some(match added["replaced"].as_str() {
                            Some(old) => solidcraft_ui_text::format("manufacture.post_replaced", &[("name", name), ("old", old)]),
                            None => solidcraft_ui_text::format("manufacture.post_added", &[("name", name)]),
                        });
                        form.error = None;
                    }
                    Err(why) => form.error = Some(why),
                }
            }
            app.manufacture_workspace.dialog = Some(Dialog::Post(form));
        });
        None
    }

    /// The file name offered: the design's and the setup's names, with letters, digits and `_`
    /// kept and every run of anything else a `-`.
    pub fn file_name(&self, design: &str) -> String {
        let setup = self.setups.get(self.setup).map_or("", |s| s.name.as_str());
        file_name(&format!("{design} {setup}"), "program", "nc")
    }

    /// Asks where to save, then posts there and shows what was written. The form comes back as
    /// it was when no file is chosen, and with the reason when the program can't be posted. The
    /// save prompt has already asked before replacing a file.
    pub fn accept(mut self, app: &mut SolveApp) -> Option<PostForm> {
        if app.file_picker_busy() {
            return Some(self);
        }
        let params = self.params();
        let name = self.file_name(&app.session.doc.name);
        app.pick_save(&name, &PROGRAM_EXTENSIONS, move |app, path| {
            let Some(path) = path else {
                app.manufacture_workspace.dialog = Some(Dialog::Post(self));
                return;
            };
            let mut params = params;
            params["path"] = json!(path);
            params["overwrite"] = json!(true);
            app.manufacture_workspace.dialog = Some(match app.run("cam.post", params) {
                Ok(result) => Dialog::Posted(Posted::new(&result, path)),
                Err(why) => {
                    self.error = Some(why);
                    Dialog::Post(self)
                }
            });
        });
        None
    }

    fn show(mut self, app: &mut SolveApp, ctx: &egui::Context) -> Option<PostForm> {
        let (shown_in, decimals) = (super::units(app), app.preferences.length_decimals);
        let setup_labels: Vec<&str> = self.setups.iter().map(|s| s.label.as_str()).collect();
        let post_labels = self.post_labels();
        let post_labels: Vec<&str> = post_labels.iter().map(String::as_str).collect();
        // Another post picked starts from its own defaults.
        let picked = self.entry().map(|entry| entry.post.clone()).unwrap_or_default();
        if picked != self.properties_of {
            self.properties.clear();
            self.properties_of = picked;
        }
        let mut add = false;
        let units = labels(&UNITS);
        let has_setup = !self.setups.is_empty();
        // The program as these choices would save it, worked out again when they or the design
        // change: what there is to save is seen before it is, and so is why there is nothing.
        if has_setup {
            let params = self.params();
            let make = {
                let params = params.clone();
                move |s: &solidcraft_engine::Session| manufacture_program(s, &params)
            };
            if self.worked.refresh_beside(app, &params, make) {
                self.error = None;
            }
        }
        let ready = has_setup && self.worked.result.is_ok();
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_post"), "cam_post", tr("cmd.cam_post"))
            .placed(pivot, at)
            .fields()
            .actions(tr("manufacture.post_save"), tr("ui.cancel"), None)
            .show(ctx, ready, |ui| {
                form_tabs::number_boxes(ui);
                if !has_setup {
                    ui_kit::text(ui, tr("manufacture.no_setup"), ui_kit::Text::Note("manufacture_post_missing"));
                    return;
                }
                // In named groups, as an operation's form is (decision 0065 of the CAM work).
                form_tabs::group(ui, "manufacture.group_program");
                helped(ui, "manufacture.help_post_setup", |ui| {
                    ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_post_setup", &mut self.setup, &setup_labels)
                });
                let setup = self.setups.get(self.setup).map_or(String::new(), |s| s.id.clone());
                if let Some(chosen) = self.chosen.as_mut() {
                    chosen.row(ui, &setup);
                }
                // Over its box, what the post says of itself.
                let help = tr("manufacture.help_post_controller");
                let post_row = ui_kit::with_row_label_tooltip(ui, help, |ui| {
                    ui_kit::choice_row(ui, tr("manufacture.post_controller"), "manufacture_post_controller", &mut self.post, &post_labels)
                });
                if let Some(entry) = self.library.posts.get(self.post) {
                    let of_its_own = entry.description.as_str();
                    post_row.on_hover_text(if of_its_own.is_empty() { help } else { of_its_own });
                    if let Some(made) = made_by(entry) {
                        ui_kit::value_row(ui, tr("manufacture.post_made_by"), &made);
                    }
                }
                helped(ui, "manufacture.help_post_units", |ui| {
                    ui_kit::choice_row(ui, tr("ui.units"), "manufacture_post_units", &mut self.units, &units)
                });
                helped(ui, "manufacture.help_post_program_number", |ui| {
                    let label = tr("manufacture.post_program_number");
                    ui_kit::row(ui, label, |ui| ui_kit::whole_number_field(ui, &mut self.program_number, 0..=99_999, ""))
                });
                let usual_name = self.setups.get(self.setup).map_or("", |s| s.name.as_str());
                helped_row(ui, "manufacture.post_program_name", "manufacture.help_post_program_name", |ui| {
                    ui_kit::text_field(ui, &mut self.program_name, usual_name)
                });
                // The stop between tools, for the posts that have a word for it, and the post's own properties, as its maker
                // named them: options, where it has any.
                let stops = self.library.posts.get(self.post).is_some_and(|post| post.optional_stop);
                let properties = self.library.posts.get(self.post).map(|entry| entry.properties.clone()).unwrap_or_default();
                if stops || !properties.is_empty() {
                    form_tabs::group(ui, "manufacture.group_options");
                }
                if stops {
                    let stop = ui_kit::checkbox(ui, tr("manufacture.post_optional_stop"), &mut self.optional_stop);
                    ui_kit::BackingTooltipExt::backing_on_hover_text(stop, tr("manufacture.help_post_optional_stop"));
                }
                for property in &properties {
                    property_row(ui, property, &mut self.properties);
                }
                // The post folder, where a machine maker's or a shop's posts go.
                form_tabs::group(ui, "manufacture.group_post_files");
                let folder = self.library.folder.clone();
                ui_kit::value_row(ui, tr("manufacture.post_folder"), folder.as_deref().unwrap_or(tr("manufacture.post_no_folder")));
                add = ui_kit::icon_label_button(ui, tr("manufacture.post_add"), "import", folder.is_some(), false).clicked();
                if let Some(added) = &self.added {
                    ui_kit::text(ui, added, ui_kit::Text::Note("manufacture_post_added"));
                }
                for unread in &self.library.unread {
                    let file = unread.file.rsplit(['/', '\\']).next().unwrap_or(&unread.file);
                    let said = solidcraft_ui_text::format("manufacture.post_unread", &[("file", file), ("why", &unread.why)]);
                    ui_kit::text(ui, &said, ui_kit::Text::Note("manufacture_post_unread"));
                }
                ui_kit::status_line(ui, tr("manufacture.post_warning"), ui_kit::StatusTone::Warning);
                // Being written beside the window (decision 0070 of the CAM work), once that has taken long enough to be seen.
                if let Some(took) = self.worked.working() {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                    if took >= SAY_WORKING {
                        let said = format!("{}: {} s", tr("manufacture.working"), took.as_secs());
                        ui_kit::status_line(ui, &said, ui_kit::StatusTone::Dim);
                    }
                }
                refusal(ui, self.error.as_deref().or(self.worked.trouble()));
                // The program comes last: in a window too short for the form it is the program's
                // pane that runs off the end, never the warning or what the operations had to say.
                if let Some((_, program)) = self.worked.get() {
                    program_notes(ui, "manufacture_post_program_note", &program.notes, &program.warnings);
                    // What the simulation finds of the program, each at its line: a click shows the line.
                    if !program.findings.is_empty() {
                        ui_kit::text(ui, tr("manufacture.post_findings"), ui_kit::Text::Note("manufacture_post_findings"));
                    }
                    let rows: Vec<(String, solidcraft_engine::cmd::FindingKind)> = program
                        .findings
                        .iter()
                        .map(|f| {
                            let step = f.line.map_or_else(|| tr("manufacture.finding_unwritten").to_string(), |line| line_words(&program.text, line));
                            (simulate::finding_words(&f.finding, &f.operation, &step, &shown_in, decimals), f.finding.kind)
                        })
                        .collect();
                    let counts = simulate::counted(program.findings.iter().map(|f| f.finding.kind));
                    if let Some(i) = simulate::finding_rows(ui, "post_finding", &rows, counts, self.picked) {
                        (self.picked, self.scroll) = (Some(i), true);
                    }
                    let lines = solidcraft_ui_text::format("manufacture.post_program_lines", &[("lines", &program.lines.to_string())]);
                    ui_kit::text(ui, &lines, ui_kit::Text::Note("manufacture_post_program_lines"));
                    let shown = self.picked.and_then(|i| program.findings.get(i)).and_then(|f| f.line);
                    program_lines(ui, "manufacture_post_program", &program.text, shown, std::mem::take(&mut self.scroll));
                }
            });
        match action {
            ui_kit::Action::Ok if ready => self.accept(app),
            ui_kit::Action::None if !closed && add => self.add_post(app),
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}

/// Where a finding is in a program, in words: its line, counted from 1, and the line's own number where it has one
/// ("line 57 (N570)").
fn line_words(text: &str, line: usize) -> String {
    let said = solidcraft_ui_text::format("manufacture.finding_line", &[("line", &line.to_string())]);
    let number = text
        .lines()
        .nth(line.saturating_sub(1))
        .and_then(|words| words.split_whitespace().next())
        .filter(|word| word.strip_prefix('N').is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())));
    match number {
        Some(number) => format!("{said} ({number})"),
        None => said,
    }
}

/// A program's text, a line each in a pane that scrolls, as the kit's `text_lines` shows it; the line `shown` (counted
/// from 1) marked as selected, and scrolled to, a few lines down the pane, where `scroll` (decision 0068 of the CAM work).
fn program_lines(ui: &mut egui::Ui, id: &str, text: &str, shown: Option<usize>, scroll: bool) {
    let t = solidcraft_theme::Tokens::get();
    let lines: Vec<&str> = text.lines().collect();
    let font = egui::FontId::monospace(t.font_small);
    let height = ui.fonts_mut(|f| f.row_height(&font));
    let mut area = egui::ScrollArea::vertical().id_salt(id).max_height(t.control_height * 15.0);
    if scroll && let Some(line) = shown {
        area = area.vertical_scroll_offset(line.saturating_sub(4) as f32 * (height + ui.spacing().item_spacing.y));
    }
    let response = area.show_rows(ui, height, lines.len(), |ui, rows| {
        for (k, line) in lines.iter().enumerate().skip(rows.start).take(rows.len()) {
            let mut words = egui::RichText::new(*line).font(font.clone()).color(t.form_ink);
            if shown == Some(k + 1) {
                words = words.color(t.selected_ink).background_color(t.selected_bg);
            }
            let label = ui_kit::BackingTooltipExt::backing_on_hover_text(ui.add(egui::Label::new(words).truncate()), *line);
            if shown == Some(k + 1) {
                solidcraft_ui_registry::publish_target(&format!("dialog:lines:{id}:shown"), label.rect);
            }
        }
    });
    solidcraft_ui_registry::publish_rect(&format!("dialog:lines:{id}"), response.inner_rect);
}

/// What there is to say of a program, a line each: first what to check before it is run, as
/// warnings, and then the rest.
fn program_notes(ui: &mut egui::Ui, id: &'static str, notes: &[String], warnings: &[String]) {
    for warning in warnings {
        ui_kit::status_line(ui, &in_units(ui, warning), ui_kit::StatusTone::Warning);
    }
    for note in notes.iter().filter(|note| !warnings.contains(note)) {
        ui_kit::text(ui, &in_units(ui, note), ui_kit::Text::Note(id));
    }
}

/// Who made a post and which version it is, as Post Process says it; nothing where its file
/// says neither.
fn made_by(entry: &CamPostEntry) -> Option<String> {
    match (entry.vendor.is_empty(), entry.version.is_empty()) {
        (true, true) => None,
        (false, true) => Some(entry.vendor.clone()),
        (true, false) => Some(solidcraft_ui_text::format("manufacture.post_version_only", &[("version", &entry.version)])),
        (false, false) => {
            Some(solidcraft_ui_text::format("manufacture.post_vendor_version", &[("vendor", &entry.vendor), ("version", &entry.version)]))
        }
    }
}

/// A row for one of a post's properties: a tick for yes or no, a number field, a list of its
/// choices, or a line of text. A value the same as the default is kept as given; `params`
/// sends only those that differ.
fn property_row(ui: &mut egui::Ui, property: &CamPostProperty, set: &mut std::collections::BTreeMap<String, Value>) {
    let value = set.get(&property.id).cloned().unwrap_or_else(|| property.default.clone());
    let label = property.label.as_str();
    let response = match property.kind.as_str() {
        "bool" => {
            let mut on = value.as_bool().unwrap_or(false);
            let response = ui_kit::checkbox(ui, label, &mut on);
            if response.changed() {
                set.insert(property.id.clone(), json!(on));
            }
            Some(response)
        }
        "number" => {
            let (min, max) = (property.min.unwrap_or(0.0), property.max.unwrap_or(0.0));
            let mut number = value.as_f64().unwrap_or(min).clamp(min, max);
            let speed = 10f64.powi(-i32::from(property.decimals.unwrap_or(0)));
            let response = ui_kit::row(ui, label, |ui| ui_kit::number_field(ui, &mut number, min..=max, speed, ""));
            if response.changed() {
                set.insert(property.id.clone(), json!(number));
            }
            Some(response)
        }
        "choice" => {
            let labels: Vec<&str> = property.choices.iter().map(|choice| choice.label.as_str()).collect();
            let mut index = property.choices.iter().position(|choice| Some(choice.value.as_str()) == value.as_str()).unwrap_or(0);
            let response = ui_kit::choice_row(ui, label, &format!("manufacture_post_property_{}", property.id), &mut index, &labels);
            if let Some(choice) = property.choices.get(index)
                && Some(choice.value.as_str()) != value.as_str()
            {
                set.insert(property.id.clone(), json!(choice.value));
            }
            Some(response)
        }
        _ => {
            let mut text = value.as_str().unwrap_or_default().to_string();
            let (_, changed) = ui_kit::text_row(ui, label, &mut text, "");
            if changed {
                let text: String = text.chars().take(solidcraft_engine::cmd::MAX_POST_PROPERTY_TEXT).collect();
                set.insert(property.id.clone(), json!(text));
            }
            None
        }
    };
    if let Some(response) = response
        && !property.description.is_empty()
    {
        response.on_hover_text(&property.description);
    }
}

/// What Post Process wrote.
pub(crate) struct Posted {
    pub path: String,
    pub lines: u64,
    /// The moves written, each read back and matched with its toolpath.
    pub moves: u64,
    pub notes: Vec<String>,
    /// Those of the notes to check before it is run.
    pub warnings: Vec<String>,
}

impl Posted {
    /// From `cam.post`'s reply for the file at `path`.
    fn new(result: &Value, path: String) -> Posted {
        let count = |key: &str| result.get(key).and_then(Value::as_u64).unwrap_or(0);
        let said = |key: &str| -> Vec<String> {
            let lines = result.get(key).and_then(Value::as_array);
            lines.map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
        };
        Posted { path, lines: count("lines"), moves: count("moves"), notes: said("notes"), warnings: said("warnings") }
    }

    fn show(self, ctx: &egui::Context) -> Option<Posted> {
        let written = solidcraft_ui_text::format("manufacture.posted_lines", &[("lines", &self.lines.to_string()), ("path", &self.path)]);
        let checked = solidcraft_ui_text::format("manufacture.posted_checked", &[("moves", &self.moves.to_string())]);
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_posted"), "cam_post", tr("manufacture.posted_title"))
            .actions("", tr("ui.close"), None)
            .show(ctx, true, |ui| {
                ui_kit::text(ui, &written, ui_kit::Text::Report("manufacture_posted_lines", false));
                ui_kit::text(ui, &checked, ui_kit::Text::Note("manufacture_posted_checked"));
                program_notes(ui, "manufacture_posted_note", &self.notes, &self.warnings);
                ui_kit::status_line(ui, tr("manufacture.post_warning"), ui_kit::StatusTone::Warning);
            });
        (action == ui_kit::Action::None && !closed).then_some(self)
    }
}

/// Whether the setup the viewport draws is a turning one (decision 0076 of the CAM work): Add Tool then builds a lathe's tool.
fn turning_active(app: &SolveApp) -> bool {
    let Ok(data) = manufacture_data(&app.session.doc) else { return false };
    let active = app.manufacture_workspace.active_setup.as_deref();
    data.setups
        .iter()
        .find(|s| Some(s.id.as_str()) == active)
        .or(data.setups.first())
        .is_some_and(|s| serde_json::to_value(s.kind).is_ok_and(|k| k == "turning"))
}

/// Whether the design's tool `reference` is a lathe's.
fn is_lathe_tool(app: &SolveApp, reference: u32) -> bool {
    manufacture_data(&app.session.doc).ok().and_then(|data| data.tool(reference).ok().map(|t| t.turning.is_some())).unwrap_or(false)
}

/// Opens the form of a Manufacture command that was started (the ribbon, the command search, a
/// shortcut): whether `id` has one. Started outside Manufacture, the form opens there; when
/// Manufacture can't be entered now, the reason goes to the status line and nothing opens.
pub(crate) fn start(app: &mut SolveApp, id: &str) -> bool {
    if !matches!(
        id,
        "cam.tool.create"
            | "cam.tool.list"
            | "cam.library.import"
            | "cam.library.export"
            | "cam.setup.create"
            | "cam.op.face"
            | "cam.op.contour"
            | "cam.op.pocket"
            | "cam.op.chamfer"
            | "cam.op.drill"
            | "cam.op.bore"
            | "cam.op.slot"
            | "cam.op.engrave"
            | "cam.op.thread"
            | "cam.op.turn_face"
            | "cam.op.turn_rough"
            | "cam.op.turn_finish"
            | "cam.op.turn_groove"
            | "cam.op.turn_part_off"
            | "cam.op.turn_thread"
            | "cam.op.turn_drill"
            | "cam.op.turn_bore"
            | "cam.op.rough3d"
            | "cam.op.waterline"
            | "cam.simulate"
            | "cam.setup.sheet"
            | "cam.post"
    ) {
        return false;
    }
    if !super::active(app)
        && let Err(why) = crate::workspace::enter(app, "manufacture")
    {
        app.set_status(why, true);
        return true;
    }
    // A command started afresh has no window to come back to when its form closes, and picks
    // nothing another form's picking left.
    app.manufacture_workspace.resume = None;
    super::picking::stop(app);
    if id == "cam.library.export" {
        // No form: the save prompt is all it asks.
        export_library(app);
        return true;
    }
    if id == "cam.setup.sheet" {
        save_sheet(app);
        return true;
    }
    // A turning setup takes turning operations (decision 0078 of the CAM work): its Face is Face on a lathe, and the milling
    // ones are for a milling setup.
    let turning = turning_active(app);
    if turning && id.starts_with("cam.op.") && id != "cam.op.face" && !id.starts_with("cam.op.turn_") {
        // Said, not reported: nothing went wrong.
        app.set_status(tr("manufacture.turning_setup_no_milling").to_string(), false);
        return true;
    }
    app.manufacture_workspace.dialog = Some(match id {
        "cam.op.face" | "cam.op.turn_face" if turning => Dialog::TurnFace(TurnFaceForm::new(app)),
        "cam.op.turn_face" => Dialog::TurnFace(TurnFaceForm::new(app)),
        "cam.op.turn_rough" => Dialog::TurnProfile(TurnProfileForm::new(app, true)),
        "cam.op.turn_groove" => Dialog::TurnGroove(TurnGrooveForm::new(app, false)),
        "cam.op.turn_part_off" => Dialog::TurnGroove(TurnGrooveForm::new(app, true)),
        "cam.op.turn_thread" => Dialog::TurnThread(TurnThreadForm::new(app)),
        "cam.op.turn_drill" => Dialog::TurnDrill(TurnDrillForm::new(app)),
        "cam.op.turn_bore" => Dialog::TurnBore(TurnBoreForm::new(app)),
        "cam.op.rough3d" => Dialog::Rough3d(Rough3dForm::new(app)),
        "cam.op.waterline" => Dialog::Waterline(WaterlineForm::new(app)),
        "cam.simulate" if turning => Dialog::TurnSim(TurnSimForm::new(app)),
        "cam.op.turn_finish" => Dialog::TurnProfile(TurnProfileForm::new(app, false)),
        "cam.tool.create" if turning => Dialog::TurningTool(TurningToolForm::new(app)),
        "cam.tool.create" => Dialog::Tool(ToolForm::new(app)),
        "cam.tool.list" => Dialog::Library(LibraryForm::new()),
        "cam.library.import" => Dialog::Import(ImportForm::new()),
        "cam.setup.create" => Dialog::Setup(SetupForm::new(app)),
        "cam.op.face" => Dialog::Face(FaceForm::new(app)),
        "cam.op.contour" => Dialog::Contour(ContourForm::new(app)),
        "cam.op.pocket" => Dialog::Pocket(PocketForm::new(app)),
        "cam.op.chamfer" => Dialog::Chamfer(ChamferForm::new(app)),
        "cam.op.drill" => Dialog::Drill(DrillForm::new(app)),
        "cam.op.bore" => Dialog::Bore(BoreForm::new(app)),
        "cam.op.slot" => Dialog::Slot(SlotForm::new(app)),
        "cam.op.engrave" => Dialog::Engrave(EngraveForm::new(app)),
        "cam.op.thread" => Dialog::Thread(ThreadForm::new(app)),
        "cam.simulate" => Dialog::Simulate(SimForm::new(app)),
        _ => Dialog::Post(PostForm::new(app)),
    });
    true
}

/// An operation command's parameters with the heights of its form, when they are not its own.
fn with_heights(heights: &heights::HeightsForm, mut params: Value) -> Value {
    if let Some(given) = heights.params() {
        params["heights"] = given;
    }
    params
}

/// Opens Add Tool, set to `kind` with cutting data for the stock of the setup `setup`, in the
/// place of the operation's form `form`, which comes back when Add Tool closes: with the tool
/// made picked, or as it was.
pub(super) fn new_tool_for(app: &mut SolveApp, form: Dialog, kind: &str) {
    app.manufacture_workspace.dialog = Some(match kind {
        "turning" => Dialog::TurningTool(TurningToolForm::new(app)),
        _ => Dialog::Tool(ToolForm::for_kind(app, kind)),
    });
    app.manufacture_workspace.resume = Some(Box::new(form));
    app.manufacture_workspace.made_tool = None;
}

/// Opens the form that changes a tool, a setup or an operation (the Browser's Edit, or a double
/// click on its row). What has no form, or is of a kind its form does not show, says so on the
/// status line.
pub(crate) fn edit(app: &mut SolveApp, target: &Target) {
    app.manufacture_workspace.resume = None;
    super::picking::stop(app);
    let form = match target {
        Target::Tool(reference) if is_lathe_tool(app, *reference) => TurningToolForm::edit(app, *reference).map(Dialog::TurningTool),
        Target::Tool(reference) => ToolForm::edit(app, *reference).map(Dialog::Tool),
        Target::Setup(id) => SetupForm::edit(app, id).map(Dialog::Setup),
        Target::Operation(id) => kept_operation(app, id).and_then(|(.., kind, _)| match kind.as_str() {
            "face" => FaceForm::edit(app, id).map(Dialog::Face),
            // Inside or outside, and a bore too: what Bore makes is an inside contour.
            "contour" => ContourForm::edit(app, id).map(Dialog::Contour),
            "pocket" => PocketForm::edit(app, id).map(Dialog::Pocket),
            "chamfer" => ChamferForm::edit(app, id).map(Dialog::Chamfer),
            "slot" => SlotForm::edit(app, id).map(Dialog::Slot),
            "engrave" => EngraveForm::edit(app, id).map(Dialog::Engrave),
            "thread" => ThreadForm::edit(app, id).map(Dialog::Thread),
            "turn_face" => TurnFaceForm::edit(app, id).map(Dialog::TurnFace),
            "turn_rough" | "turn_finish" => TurnProfileForm::edit(app, id).map(Dialog::TurnProfile),
            "turn_groove" | "turn_part_off" => TurnGrooveForm::edit(app, id).map(Dialog::TurnGroove),
            "turn_thread" => TurnThreadForm::edit(app, id).map(Dialog::TurnThread),
            "turn_drill" => TurnDrillForm::edit(app, id).map(Dialog::TurnDrill),
            "turn_bore" => TurnBoreForm::edit(app, id).map(Dialog::TurnBore),
            "rough3d" => Rough3dForm::edit(app, id).map(Dialog::Rough3d),
            "waterline" => WaterlineForm::edit(app, id).map(Dialog::Waterline),
            "drill" => DrillForm::edit(app, id).map(Dialog::Drill),
            _ => Err(tr("manufacture.edit_unsupported_operation").to_string()),
        }),
    };
    match form {
        Ok(mut form) => {
            if let Target::Operation(id) = target {
                with_others(app, &mut form, id);
            }
            app.manufacture_workspace.dialog = Some(form);
        }
        Err(why) => app.set_status(why, true),
    }
}

/// The open form, if any. Called once a frame. One command's form is open at a time: a form
/// closes when Manufacture is left, and when another command opens its own dialog or tool.
pub(crate) fn show(app: &mut SolveApp, ctx: &egui::Context) {
    // The viewport's toolpaths, when they are worked out beside the window: taken up when they come.
    super::scene::tick(app, ctx);
    let Some(dialog) = app.manufacture_workspace.dialog.take() else {
        super::picking::stop(app);
        return;
    };
    // The viewport's picks for a form are the form's own; any other dialog closes it.
    if !super::active(app) || app.dialog.as_ref().is_some_and(|d| !matches!(d.kind, crate::dialogs::Kind::ManufacturePick)) || app.tool.is_some() {
        app.manufacture_workspace.resume = None;
        super::picking::stop(app);
        return;
    }
    let (units, decimals) = (super::units(app), app.preferences.length_decimals);
    ctx.data_mut(|d| d.insert_temp(units_memory(), units.clone()));
    let kept = match dialog {
        Dialog::Tool(form) => match form.show(app, ctx, &units, decimals) {
            Some(form) if form.to_lathe => Some(Dialog::TurningTool(TurningToolForm::new(app))),
            other => other.map(Dialog::Tool),
        },
        Dialog::TurningTool(form) => match form.show(app, ctx, &units, decimals) {
            Some(form) if form.to_milling => Some(Dialog::Tool(ToolForm::new(app))),
            other => other.map(Dialog::TurningTool),
        },
        Dialog::Library(form) => form.show(app, ctx, &units, decimals).map(Dialog::Library),
        Dialog::Import(form) => form.show(app, ctx, &units, decimals).map(Dialog::Import),
        Dialog::Setup(form) => form.show(app, ctx, &units, decimals).map(Dialog::Setup),
        Dialog::Face(form) => form.show(app, ctx, &units, decimals).map(Dialog::Face),
        Dialog::Contour(form) => form.show(app, ctx, &units, decimals).map(Dialog::Contour),
        Dialog::Pocket(form) => form.show(app, ctx, &units, decimals).map(Dialog::Pocket),
        Dialog::Chamfer(form) => form.show(app, ctx, &units, decimals).map(Dialog::Chamfer),
        Dialog::Drill(form) => form.show(app, ctx, &units, decimals).map(Dialog::Drill),
        Dialog::Bore(form) => form.show(app, ctx, &units, decimals).map(Dialog::Bore),
        Dialog::Slot(form) => form.show(app, ctx, &units, decimals).map(Dialog::Slot),
        Dialog::Engrave(form) => form.show(app, ctx, &units, decimals).map(Dialog::Engrave),
        Dialog::Thread(form) => form.show(app, ctx, &units, decimals).map(Dialog::Thread),
        Dialog::TurnFace(form) => form.show(app, ctx, &units, decimals).map(Dialog::TurnFace),
        Dialog::TurnProfile(form) => form.show(app, ctx, &units, decimals).map(Dialog::TurnProfile),
        Dialog::TurnGroove(form) => form.show(app, ctx, &units, decimals).map(Dialog::TurnGroove),
        Dialog::TurnThread(form) => form.show(app, ctx, &units, decimals).map(Dialog::TurnThread),
        Dialog::TurnDrill(form) => form.show(app, ctx, &units, decimals).map(Dialog::TurnDrill),
        Dialog::TurnBore(form) => form.show(app, ctx, &units, decimals).map(Dialog::TurnBore),
        Dialog::Rough3d(form) => form.show(app, ctx, &units, decimals).map(Dialog::Rough3d),
        Dialog::Waterline(form) => form.show(app, ctx, &units, decimals).map(Dialog::Waterline),
        Dialog::TurnSim(form) => form.show(app, ctx, &units, decimals).map(Dialog::TurnSim),
        Dialog::Simulate(form) => form.show(app, ctx, &units, decimals).map(Dialog::Simulate),
        Dialog::Post(form) => form.show(app, ctx).map(Dialog::Post),
        Dialog::Posted(done) => done.show(ctx).map(Dialog::Posted),
    };
    // A form that opened another while it ran keeps that one; a form that closes gives way to
    // the window it was opened from (the tool library, or an operation's form that asked for a
    // new tool, which takes the tool made), when there is one.
    if app.manufacture_workspace.dialog.is_none() {
        app.manufacture_workspace.dialog = match kept {
            Some(kept) => Some(kept),
            None => {
                let made = app.manufacture_workspace.made_tool.take();
                app.manufacture_workspace.resume.take().map(|window| {
                    let mut window = *window;
                    if let Some(reference) = made {
                        window.tool_made(app, reference);
                    }
                    window
                })
            }
        };
    }
    // The viewport picks only while a form that takes picks is open.
    if !app.manufacture_workspace.dialog.as_ref().is_some_and(Dialog::takes_picks) {
        super::picking::stop(app);
    }
}

#[cfg(test)]
#[path = "dialogs_tests.rs"]
mod tests;
