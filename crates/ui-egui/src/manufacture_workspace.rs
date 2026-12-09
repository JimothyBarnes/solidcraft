//! The Manufacture workspace: setups, tools and operations of the CAM work, on the model, with
//! its own camera. Everything it does is a `cam.*` command (data in, commands out, as RFC 0015
//! asks of plugin workspaces), so it can move behind a plugin later without a rewrite.
//!
//! Entering keeps the Design camera and restores Manufacture's own; leaving does the reverse
//! (UX.md §2: switching keeps both cameras).
use crate::SolveApp;
use solidcraft_viewport::Camera;

pub(crate) mod browser;
pub(crate) mod dialogs;
pub(crate) mod picking;
pub(crate) mod scene;

/// Manufacture's ribbon tabs.
pub const TABS: &[&str] = &["MANUFACTURE"];

/// The ribbon's Milling panel, in its order: what an end mill does. The first four are its
/// buttons (a panel has four at most) and the rest are in its menu, from where one can be pinned
/// to the ribbon (`crate::workspace` has the panel's row). A hole bored with an end mill is in the
/// Drilling panel, with the holes' other operations: a button of its own there (the owner's
/// choice, 2026-11-24).
/// The 3D milling operations (P3, decisions 0003 and 0084 of the CAM work): 3D Rough first.
pub(crate) const MILLING_3D: &[&str] = &["cam.op.rough3d", "cam.op.waterline"];
pub(crate) const MILLING: &[&str] = &["cam.op.face", "cam.op.contour", "cam.op.pocket", "cam.op.chamfer", "cam.op.slot", "cam.op.engrave"];
/// The lathe's operations (decisions 0078, 0079 and 0081 to 0083 of the CAM work): Face, Rough and Finish on the ribbon,
/// Groove, Part-off, Thread, Drill and Bore in its menu.
pub(crate) const TURNING: &[&str] = &[
    "cam.op.turn_face",
    "cam.op.turn_rough",
    "cam.op.turn_finish",
    "cam.op.turn_groove",
    "cam.op.turn_part_off",
    "cam.op.turn_thread",
    "cam.op.turn_drill",
    "cam.op.turn_bore",
];

/// The units Manufacture shows and takes lengths in: its own preference's (inches unless changed),
/// whatever the design is in, or the design's when the preference says so (decision 0044).
pub(crate) fn units(app: &SolveApp) -> String {
    match app.preferences.manufacture_units.as_str() {
        "design" => app.session.doc.units.clone(),
        "mm" => "mm".into(),
        _ => "in".into(),
    }
}

/// Manufacture's units in Preferences, on the Design page.
pub(crate) fn units_preference(app: &mut SolveApp, ui: &mut egui::Ui) {
    use crate::prefs::MANUFACTURE_UNITS;
    let design = app.tr("prefs.manufacture_units_design");
    let mut selected = MANUFACTURE_UNITS.iter().position(|unit| *unit == app.preferences.manufacture_units).unwrap_or(0);
    crate::ui_kit::row(ui, app.tr("prefs.manufacture_units"), |ui| {
        crate::ui_kit::segmented(
            ui,
            &mut selected,
            &["in", "mm", design],
            crate::ui_kit::Segments {
                intrinsic: true,
                targets: &["prefs:manufacture_units:in", "prefs:manufacture_units:mm", "prefs:manufacture_units:design"],
                ..Default::default()
            },
        )
    });
    if let Some(unit) = MANUFACTURE_UNITS.get(selected)
        && app.preferences.manufacture_units != *unit
    {
        app.preferences.manufacture_units = (*unit).into();
    }
}

/// Whether the viewport draws the toolpath of the operation `id` of the open design.
pub(crate) fn toolpath_visible(app: &SolveApp, id: &str) -> bool {
    !app.manufacture_workspace.hidden_toolpaths.contains(&(app.session.uid, id.to_string()))
}

/// Whether the operation `id` of the open design is selected in the browser.
pub(crate) fn operation_selected(app: &SolveApp, id: &str) -> bool {
    app.manufacture_workspace.selected_operations.contains(&(app.session.uid, id.to_string()))
}

/// Whether the toolpath of the operation `id` is drawn bright: it is selected in the browser, or
/// none of the open design is.
pub(crate) fn toolpath_lit(app: &SolveApp, id: &str) -> bool {
    let uid = app.session.uid;
    operation_selected(app, id) || !app.manufacture_workspace.selected_operations.iter().any(|(design, _)| *design == uid)
}

/// Selects the operations `ids` of the open design in the browser, in place of those it had.
pub(crate) fn select_operations(app: &mut SolveApp, ids: impl IntoIterator<Item = String>) {
    let uid = app.session.uid;
    let selected = &mut app.manufacture_workspace.selected_operations;
    selected.retain(|(design, _)| *design != uid);
    selected.extend(ids.into_iter().map(|id| (uid, id)));
}

/// Draws the toolpath of the operation `id` of the open design, or leaves it out.
pub(crate) fn show_toolpath(app: &mut SolveApp, id: &str, visible: bool) {
    let key = (app.session.uid, id.to_string());
    if visible {
        app.manufacture_workspace.hidden_toolpaths.remove(&key);
    } else {
        app.manufacture_workspace.hidden_toolpaths.insert(key);
    }
}

/// How the workspace menu shows Manufacture: the slug of its handle (`workspace:menu:manufacture`),
/// the message ids of its description and of its tab list, and its accent ramp (the main accent).
pub(crate) const STYLE: (&str, &str, &str, Option<solidcraft_theme::AccentRamp>) =
    ("manufacture", "ui.workspace_manufacture_cam_description", "ui.workspace_manufacture_tabs", None);

/// Manufacture's row in the workspace menu: current while shown, waiting while an operation is under way.
pub(crate) fn menu_item(app: &SolveApp) -> crate::ui_kit::Item {
    crate::context_menu::act("ui.workspace.manufacture", "Manufacture", "ws_manufacture")
        .with(serde_json::json!({"workspace":"manufacture"}))
        .key(if active(app) { "current" } else { "" })
        .on(entry_open(app))
}

#[derive(Default)]
pub struct State {
    /// The Design camera and projection while Manufacture is shown.
    design_camera: Option<(Camera, bool)>,
    /// Manufacture's own camera and projection, kept while Design is shown.
    manufacture_camera: Option<(Camera, bool)>,
    /// The Design tab to go back to.
    previous_tab: Option<String>,
    /// The setup the viewport draws, by id; the design's first when `None` or gone.
    pub(crate) active_setup: Option<String>,
    /// The operations whose toolpaths the viewport leaves out, each with the open design it is in
    /// (`Session::uid`): what the browser's eyes hide. Only the picture: it is not kept in the
    /// design, and the simulation and the program have every operation.
    hidden_toolpaths: std::collections::BTreeSet<(u64, String)>,
    /// The operations selected in the browser, each with the open design it is in: theirs are the
    /// toolpaths drawn bright, the others' faint (decision 0067 of the CAM work). Only the picture,
    /// as the eyes are.
    selected_operations: std::collections::BTreeSet<(u64, String)>,
    /// The operations that were selected (in the open design, by id) before a click selected one of them alone, and when:
    /// if that click was the first of a double click on it, its form changes them all (decision 0071 of the CAM work).
    held_selection: Option<(u64, String, Vec<String>, web_time::Instant)>,
    /// What the viewport draws of it, kept until the design changes.
    pub(crate) scene: std::sync::Mutex<scene::Cache>,
    /// The open form (Add Tool, Import Tools, New Setup, Face, Drill, Post Process), if any.
    pub(crate) dialog: Option<dialogs::Dialog>,
    /// The window that comes back when the open form closes: the tool library, while a form it
    /// opened (Add Tool, a tool's own) is open.
    pub(crate) resume: Option<Box<dialogs::Dialog>>,
    /// The tab each kind of operation's form had open last, by its name (`"contour"`), until the
    /// app is closed.
    pub(crate) form_tabs: std::collections::BTreeMap<&'static str, dialogs::Tab>,
    /// The number of the tool Add Tool just made, for the operation's form it was opened from.
    pub(crate) made_tool: Option<u32>,
    /// A post folder other than SolidCraft's own, for Post Process to list and add to (a test's).
    pub(crate) post_folder: Option<String>,
    /// A defaults file other than SolidCraft's own (a test's): the operation forms' defaults (decision 0071 of the CAM work).
    pub(crate) defaults_file: Option<String>,
}

pub fn active(app: &SolveApp) -> bool {
    TABS.contains(&app.ui.tab.as_str())
}

/// Whether Manufacture can be entered now: not while a sketch, tool, dialog or load is under way.
pub fn entry_open(app: &SolveApp) -> bool {
    app.session.active_sketch.is_none() && app.tool.is_none() && app.dialog.is_none() && !app.file_load.busy()
}

/// Entering and leaving while the workspace follows the view (`workspace_follows_view`): Manufacture
/// is a model view with Manufacture's ribbon, so entering it focuses a model view first, as Design
/// does, and leaving it puts the Design ribbon back before the other workspace's view is focused.
pub(crate) fn focus(app: &mut SolveApp, workspace: &str, focus_view: fn(&mut SolveApp, &str) -> Result<(), String>) -> Result<(), String> {
    if workspace == "manufacture" {
        if !entry_open(app) {
            return Err(solidcraft_ui_text::tr("manufacture.error_finish_operation").into());
        }
        focus_view(app, "design")?;
        return enter(app, true);
    }
    if active(app) {
        // A form's picking on the model is a viewport dialog of its own (`picking`): it ends with
        // the workspace, as the form does, and keeps no other switch from happening. Refused, it
        // is put back as it was.
        let picking = if picking::active(app) { app.dialog.take() } else { None };
        if !crate::workspace::switcher_available(app) {
            if picking.is_some() {
                app.dialog = picking;
            }
            return Err(solidcraft_ui_text::tr("workspace_focus.finish_operation").into());
        }
        enter(app, false)?;
    }
    focus_view(app, workspace)?;
    // A model view comes back with the ribbon it had (`workspace::remember_view`): Design asked
    // for from another view shows Design's, not Manufacture's.
    if workspace == "design" && active(app) {
        enter(app, false)?;
    }
    Ok(())
}

pub fn enter(app: &mut SolveApp, manufacture: bool) -> Result<(), String> {
    if manufacture {
        if !entry_open(app) {
            return Err(solidcraft_ui_text::tr("manufacture.error_finish_operation").into());
        }
        if !active(app) {
            app.manufacture_workspace.previous_tab = Some(app.ui.tab.clone());
            app.manufacture_workspace.design_camera = Some((app.cam, app.ui.perspective));
            if let Some((camera, perspective)) = app.manufacture_workspace.manufacture_camera.take() {
                app.cam = camera;
                app.ui.up_axis = camera.up;
                app.ui.perspective = perspective;
            }
            app.ui.tab = "MANUFACTURE".into();
        }
    } else if active(app) {
        app.manufacture_workspace.manufacture_camera = Some((app.cam, app.ui.perspective));
        if let Some((camera, perspective)) = app.manufacture_workspace.design_camera.take() {
            app.cam = camera;
            app.ui.up_axis = camera.up;
            app.ui.perspective = perspective;
        }
        app.ui.tab = app.manufacture_workspace.previous_tab.take().unwrap_or_else(|| "MODEL".into());
    }
    app.ui.ribbon_context = None;
    app.cancel_view_animation();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::Harness;
    use serde_json::json;

    fn harness() -> Harness {
        let mut h = Harness::new();
        h.app.home.open = false;
        h
    }

    /// With the workspace following the view (upstream's default), Manufacture is the model view
    /// with Manufacture's ribbon: Render opens a view of its own, Manufacture comes back to the
    /// model view, and Design asked for from the Render view shows Design's ribbon there.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn with_the_workspace_following_the_view_manufacture_is_the_model_view_with_its_ribbon() {
        use solidcraft_views::ViewKind;
        let mut app = crate::SolveApp::new(Default::default(), Default::default());
        assert!(app.preferences.workspace_follows_view);
        let model = app.docs.views.active().id;
        crate::workspace::enter(&mut app, "manufacture").unwrap();
        assert!(active(&app));
        assert_eq!(app.docs.views.active().id, model);
        crate::workspace::enter(&mut app, "render").unwrap();
        let render = app.docs.views.active().id;
        assert_eq!(app.docs.views.active().kind, ViewKind::Render);
        assert!(!active(&app));
        crate::workspace::enter(&mut app, "manufacture").unwrap();
        assert_eq!(app.docs.views.active().id, model);
        assert!(active(&app), "back on the model view, with Manufacture's ribbon");
        // The Render view's tab clicked, then Design: the model view, with Design's ribbon.
        crate::documents::focus_view(&mut app, render);
        assert_eq!(app.docs.views.active().id, render);
        crate::workspace::enter(&mut app, "design").unwrap();
        assert_eq!(app.docs.views.active().id, model);
        assert!(!active(&app), "Design asked for shows Design's ribbon");
        assert_eq!(app.ui.tab, "MODEL");
        assert!(crate::workspace::enter(&mut app, "lathe").is_err());
    }

    #[test]
    fn the_workspace_menu_lists_manufacture_and_enters_it() {
        let mut h = harness();
        let item =
            crate::context_menu::items(&h.app, &crate::context_menu::Target::Workspace).into_iter().find(|item| item.label == "Manufacture").unwrap();
        assert!(item.enabled && item.id == "ui.workspace.manufacture");
        crate::workspace::enter(&mut h.app, "manufacture").unwrap();
        assert!(active(&h.app));
        assert_eq!(crate::workspace::visible_tabs(&h.app), TABS);
        assert_eq!(crate::workspace::destination(solidcraft_engine::find_command("cam.setup.create").unwrap()), Some(("MANUFACTURE", "SETUP")));
    }

    #[test]
    fn switching_to_manufacture_and_back_keeps_both_cameras() {
        // UX.md §6 P0: Design's camera and Manufacture's are each kept.
        let mut h = harness();
        h.app.cam.distance = 123.0;
        let design = h.app.cam;
        crate::workspace::enter(&mut h.app, "manufacture").unwrap();
        h.app.cam.distance = 456.0;
        let manufacture = h.app.cam;
        crate::workspace::enter(&mut h.app, "design").unwrap();
        assert!(!active(&h.app));
        assert_eq!(h.app.cam, design);
        crate::workspace::enter(&mut h.app, "manufacture").unwrap();
        assert_eq!(h.app.cam, manufacture);
        // Leaving for Drawing or Render goes through Design's camera too.
        crate::workspace::enter(&mut h.app, "drawing").unwrap();
        assert!(!active(&h.app) && crate::drawing_workspace::active(&h.app));
        crate::workspace::enter(&mut h.app, "manufacture").unwrap();
        assert!(active(&h.app) && !crate::drawing_workspace::active(&h.app));
        assert_eq!(h.app.cam, manufacture);
    }

    #[test]
    fn the_control_channel_enters_manufacture_and_reports_it() {
        let mut h = harness();
        assert_eq!(h.call("ui.workspace", json!({"workspace": "manufacture"}))["result"]["workspace"], "manufacture");
        assert!(active(&h.app));
        assert_eq!(h.call("ui.workspace", json!({}))["result"]["workspace"], "manufacture");
        assert_eq!(h.call("ui.workspace", json!({"workspace": "design"}))["result"]["workspace"], "design");
        assert!(!active(&h.app));
    }

    #[test]
    fn a_setup_made_from_the_ribbon_is_saved_in_the_design() {
        let mut h = harness();
        crate::workspace::enter(&mut h.app, "manufacture").unwrap();
        h.app.run("cam.setup.create", json!({})).unwrap();
        let data = h.app.run("cam.data", json!({})).unwrap();
        assert_eq!(data["setups"], 1);
        assert_eq!(data["data"]["setups"][0]["name"], "Setup 1");
    }

    /// The labels of the Browser rows drawn this frame.
    fn browser_labels(h: &mut Harness) -> Vec<String> {
        h.frames(3);
        crate::browser::drawn_rows().into_iter().map(|(label, ..)| label).collect()
    }

    #[test]
    fn the_browser_lists_setups_operations_and_tools() {
        let mut h = harness();
        crate::workspace::enter(&mut h.app, "manufacture").unwrap();
        let tool = json!({
            "number": 3, "name": "6 mm flat", "kind": "flat_end_mill",
            "geometry": {"diameter": 6.0, "corner_radius": 0.0, "flute_length": 18.0, "shoulder_length": 0.0, "overall_length": 60.0,
                         "shank_diameter": 6.0, "tip_angle": 0.0, "tip_diameter": 0.0, "thread_pitch": 0.0},
            "flutes": 3, "holder": {"stick_out": 25.0, "segments": []}, "length_offset": 3, "diameter_offset": 3,
            "coolant": "flood", "cutting_data": [], "overrides": {"rpm": null, "feed": null}
        });
        h.app.run("cam.tool.create", json!({"tool": tool})).unwrap();
        h.app.run("cam.setup.create", json!({"name": "Op 1", "work_offset": 2})).unwrap();
        let path = json!({"start": [0.0, 0.0, 50.0], "moves": [{"kind": "rapid", "to": [0.0, 0.0, 5.0]}]});
        h.app.run("cam.op.manual", json!({"setup": "setup-1", "tool": 3, "toolpath": path, "name": "Face"})).unwrap();
        let labels = browser_labels(&mut h);
        for expected in ["Op 1 (G55)", "Face (T3)"] {
            assert!(labels.iter().any(|l| l == expected), "{expected:?} not in {labels:?}");
        }
        // Back in Design the Browser shows the model again, not the setups.
        crate::workspace::enter(&mut h.app, "design").unwrap();
        assert!(!browser_labels(&mut h).iter().any(|l| l == "Op 1 (G55)"));
    }

    /// A 60 x 40 x 20 block, a 20 mm end mill with data for aluminium, the vise setup and a facing.
    fn faced_block(h: &mut Harness) {
        h.app.run("solid.box", json!({"length": 60, "width": 40, "height": 20, "corner": [0, 0, 0]})).unwrap();
        let tool = json!({
            "number": 4, "name": "20 mm flat end mill", "kind": "flat_end_mill",
            "geometry": {"diameter": 20.0, "corner_radius": 0.0, "flute_length": 30.0, "shoulder_length": 0.0, "overall_length": 100.0,
                         "shank_diameter": 20.0, "tip_angle": 0.0, "tip_diameter": 0.0, "thread_pitch": 0.0},
            "flutes": 4, "holder": {"stick_out": 50.0, "segments": []}, "length_offset": 4, "diameter_offset": 4, "coolant": "flood",
            "cutting_data": [{"material": "aluminium", "surface_speed": 200.0, "chip_load": 0.05, "plunge_factor": 0.5, "ramp_factor": 0.5}],
            "overrides": {"rpm": null, "feed": null}
        });
        h.app.run("cam.tool.create", json!({"tool": tool})).unwrap();
        h.app.run("cam.setup.create", json!({"material": "aluminium"})).unwrap();
        h.app.run("cam.op.face", json!({"setup": "setup-1", "tool": 4})).unwrap();
    }

    #[test]
    fn the_viewport_draws_the_active_setups_stock_origin_and_toolpaths() {
        use crate::gpu::LINE_SIZE;
        let mut h = harness();
        faced_block(&mut h);
        // Nothing of Manufacture is drawn in Design.
        assert_eq!((scene::counts(&h.app), scene::key(&h.app)), ((0, 0, 0), 0));
        let design = crate::viewport::build_highlight(&h.app).merged();
        crate::workspace::enter(&mut h.app, "manufacture").unwrap();
        // The stock's six sides (two triangles each); its twelve edges and the origin's three
        // arms; the facing's eleven pieces (three rapids, a plunge, four passes, three steps).
        assert_eq!(scene::counts(&h.app), (12, 15, 11), "{:?}", scene::trouble(&h.app));
        // The highlight scene, the path a real frame takes, gains exactly those.
        let shown = crate::viewport::build_highlight(&h.app).merged();
        assert_eq!((shown.lines.len() - design.lines.len()) / LINE_SIZE, 11);
        assert_eq!((shown.guide_lines.len() - design.guide_lines.len()) / LINE_SIZE, 15);
        assert_eq!((shown.guide_trans.len() - design.guide_trans.len()) / crate::gpu::TRI_SIZE, 36);
        // A second setup is drawn once its radio is picked: its stock and origin, no toolpath yet.
        h.app.run("cam.setup.create", json!({"name": "Op 2"})).unwrap();
        assert_eq!(scene::counts(&h.app), (12, 15, 11));
        let first = scene::key(&h.app);
        h.app.manufacture_workspace.active_setup = Some("setup-2".into());
        assert_ne!(scene::key(&h.app), first);
        assert_eq!(scene::counts(&h.app), (12, 15, 0));
        // A setup that can't be placed draws nothing and says why.
        h.app.run("cam.setup.edit", json!({"id": "setup-2", "model_bodies": ["Gone"]})).unwrap();
        assert_eq!(scene::counts(&h.app), (0, 0, 0));
        assert!(scene::trouble(&h.app).unwrap().contains("'Gone' is not in the design"));
        // A setup that is gone falls back to the first.
        h.app.run("cam.setup.delete", json!({"id": "setup-2"})).unwrap();
        assert_eq!(scene::counts(&h.app), (12, 15, 11));
        assert!(scene::trouble(&h.app).is_none());
    }

    #[test]
    fn the_browser_marks_the_active_setup_and_says_why_one_cannot_be_drawn() {
        let mut h = harness();
        faced_block(&mut h);
        crate::workspace::enter(&mut h.app, "manufacture").unwrap();
        h.app.run("cam.setup.create", json!({"name": "Op 2", "model_bodies": ["Gone"]})).unwrap();
        let labels = browser_labels(&mut h);
        assert!(labels.iter().any(|l| l == "Setup 1 (G54)") && labels.iter().any(|l| l == "Face 1 (T4)"), "{labels:?}");
        let why = "The setup's model body 'Gone' is not in the design.";
        assert!(h.widget(why).is_none(), "the first setup is the one drawn, and it is fine");
        h.app.manufacture_workspace.active_setup = Some("setup-2".into());
        h.frames(3);
        assert!(h.widget(why).is_some(), "the Browser says why the active setup is not drawn");
    }

    #[test]
    fn the_browser_says_why_an_operation_has_no_toolpath() {
        let mut h = harness();
        faced_block(&mut h);
        crate::workspace::enter(&mut h.app, "manufacture").unwrap();
        h.frames(3);
        assert!(scene::operation_trouble(&h.app, "op-1").is_none());
        // With no numbers its tool can't give the facing its speed and feed: the reason is under
        // the operation's row, and its toolpath is gone from the viewport.
        let mut tool = h.app.run("cam.data", json!({})).unwrap()["data"]["tools"][0].clone();
        tool["cutting_data"] = json!([]);
        h.app.run("cam.tool.edit", json!({"number": tool["number"].clone(), "tool": tool})).unwrap();
        h.frames(3);
        let why = scene::operation_trouble(&h.app, "op-1").unwrap();
        assert!(why.starts_with("operation op-1 (Face 1): ") && why.contains("give the tool its speed"), "{why}");
        // Under its row, which names it, as a sentence without its id and name.
        let shown = dialogs::in_units_of("mm", dialogs::beside_its_name(&why, "op-1", "Face 1"));
        assert!(shown.starts_with("Tool 4: no speed of its own") && shown.ends_with("rpm and feed."), "{shown}");
        assert!(h.widget(&shown).is_some() && h.widget(&why).is_none(), "{shown}");
        assert_eq!(scene::counts(&h.app), (12, 15, 0));
    }

    #[test]
    fn manufacture_waits_while_an_operation_is_under_way() {
        let mut h = harness();
        h.app.run("sketch.create", json!({"plane": "XY"})).unwrap();
        assert!(h.app.session.active_sketch.is_some());
        assert!(crate::workspace::enter(&mut h.app, "manufacture").is_err());
        assert!(!active(&h.app));
    }
}
