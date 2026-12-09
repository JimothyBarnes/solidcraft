//! The Manufacture browser, in the shared Browser: the design's setups with their operations, and
//! its tools, read from the design's Manufacture data. It only reads; every change is a `cam.*`
//! command. A row's menu has Edit (its form, also a double click) and Delete (its command); an
//! operation's has a copy, out of the program and back in, and earlier and later in its setup's
//! order as well. The eyes of the active setup and its operations, whose toolpaths are the ones
//! drawn, show and hide those: only the picture, not what is simulated or posted. The active
//! setup's operations, and the setup, are marked at their rows' ends where there is something to
//! check or no toolpath, the words on hover (decision 0066 of the CAM work). The active setup's
//! operations in the program can be selected, as the design's rows are: the toolpaths of those
//! selected are drawn bright and the others faint; a click on the setup selects none (decision
//! 0067).
use egui::Id;
use serde_json::{Value, json};
use solidcraft_theme::Tokens;

use super::dialogs::Target;
use crate::SolveApp;
use crate::ui_kit::{
    Item, Row, Status, StatusTip, Text,
    browser::{Event, How, Node, NodeMenu, RowOut, Rows, Selectable},
};

/// The menu entry that opens a row's form; the other entries are commands.
const EDIT: &str = "manufacture.edit";
/// The entries that move an operation earlier and later in its setup's order: one command,
/// `cam.op.move`, under two names.
const MOVE_UP: &str = "manufacture.move_up";
const MOVE_DOWN: &str = "manufacture.move_down";

/// The kind of selectable row an operation's is: a Shift range takes operations only.
const OPERATION_ROWS: u32 = 1;

/// What a click in the browser did to which operations are selected.
pub(super) enum Pick {
    /// The setup's row: none.
    Nothing,
    /// An operation's row, and how.
    Operation(String, How),
}

/// What a row's menu or a double click asked for.
enum Ask {
    Edit(Target),
    Run(String, Value),
}

/// A row's menu: Edit, and Delete with the command and parameters that do it.
fn menu(delete: &str, params: Value) -> Vec<Item> {
    vec![Item::action(EDIT, "Edit", "edit"), Item::action(delete, "Delete", "delete").with(params)]
}

/// An operation's menu: Edit, a copy, out of the program and back in, earlier and later in its
/// setup's order (`place` of `count`), simulated and posted (with the operations selected with it), and Delete. `words`:
/// Duplicate's, Simulate's and Post Process's, in the app's language.
pub(super) fn operation_menu(id: &str, suppressed: bool, place: usize, count: usize, words: &[String; 3]) -> Vec<Item> {
    let [duplicate, simulate, post] = words;
    vec![
        Item::action(EDIT, "Edit", "edit"),
        Item::action("cam.op.duplicate", duplicate, "copy").with(json!({"id": id})),
        Item::action("cam.op.edit", if suppressed { "Unsuppress" } else { "Suppress" }, "suppress")
            .with(json!({"id": id, "suppressed": !suppressed})),
        Item::action(MOVE_UP, "Move up", "reorder").with(json!({"id": id, "to": place.saturating_sub(1)})).on(place > 0),
        Item::action(MOVE_DOWN, "Move down", "reorder").with(json!({"id": id, "to": place + 1})).on(place + 1 < count),
        Item::action("cam.simulate", simulate, "cam_simulate").with(json!({"id": id})),
        Item::action("cam.post", post, "cam_post").with(json!({"id": id})),
        Item::action("cam.op.delete", "Delete", "delete").with(json!({"id": id})),
    ]
}

/// An operation's mark at its row's end: the error's where its toolpath can't be worked out, the
/// warning's where it has something to check (what Post says of it), and the words on hover.
pub(super) fn operation_mark(app: &SolveApp, id: &str, name: &str) -> Option<(Status, StatusTip)> {
    let units = super::units(app);
    if let Some(why) = super::scene::operation_trouble(app, id) {
        let why = super::dialogs::in_units_of(&units, super::dialogs::beside_its_name(&why, id, name));
        return Some((Status::Error, StatusTip { error: Some(why), ..StatusTip::default() }));
    }
    let said: Vec<String> = super::scene::operation_warnings(app, id).iter().map(|warning| super::dialogs::worded_in(&units, warning)).collect();
    (!said.is_empty()).then(|| (Status::Warning, StatusTip { warning: Some(said.join("\n")), ..StatusTip::default() }))
}

/// A setup's mark: the worse of its operations' (each by its name), and on hover which have no
/// toolpath and which have something to check.
pub(super) fn setup_mark(marks: &[(&str, Option<&(Status, StatusTip)>)]) -> Option<(Status, StatusTip)> {
    let names = |status: Status| {
        let names: Vec<&str> = marks.iter().filter(|(_, mark)| mark.is_some_and(|(s, _)| *s == status)).map(|(name, _)| *name).collect();
        (!names.is_empty()).then(|| names.join(", "))
    };
    let said = |key: &str, names: String| solidcraft_ui_text::format(key, &[("operations", &names)]);
    let tip = StatusTip {
        error: names(Status::Error).map(|names| said("manufacture.browser_no_toolpath", names)),
        warning: names(Status::Warning).map(|names| said("manufacture.browser_to_check", names)),
        ..StatusTip::default()
    };
    let worst = marks.iter().filter_map(|(_, mark)| mark.map(|(status, _)| *status)).max()?;
    Some((worst, tip))
}

/// What a click on the row's eye, or a drag over it, sets it to.
fn eye_set(events: &[Event]) -> Option<bool> {
    events.iter().rev().find_map(|event| match event {
        Event::Eye { visible, .. } => Some(*visible),
        _ => None,
    })
}

/// Notes what a row's events ask of the thing the row stands for.
fn asked(events: Vec<Event>, target: impl Fn() -> Target, asks: &mut Vec<Ask>) {
    for event in events {
        match event {
            Event::Open(_) => asks.push(Ask::Edit(target())),
            Event::Action { action, .. } if action == EDIT => asks.push(Ask::Edit(target())),
            Event::Action { action, params, .. } if action == MOVE_UP || action == MOVE_DOWN => {
                asks.push(Ask::Run("cam.op.move".into(), params.unwrap_or(Value::Null)));
            }
            Event::Action { action, params, .. } => asks.push(Ask::Run(action, params.unwrap_or(Value::Null))),
            _ => {}
        }
    }
}

pub(crate) fn show(app: &mut SolveApp, rows: &mut Rows<'_>) {
    let t = Tokens::get();
    rows.ui().add_space(t.space_4);
    let data = match solidcraft_engine::cmd::manufacture_data(&app.session.doc) {
        Ok(data) => data,
        Err(why) => {
            let why = super::dialogs::in_units_of(&super::units(app), &why);
            crate::ui_kit::text(rows.ui(), &why, Text::Note("manufacture_data"));
            return;
        }
    };
    if data.setups.is_empty() {
        // An empty browser says what to do first, with the button that does it (UX.md section 4).
        crate::ui_kit::text(rows.ui(), app.tr("manufacture.browser_empty"), Text::Note("manufacture_setups"));
        let label = app.tr("cmd.cam_setup_create").to_string();
        if crate::ui_kit::icon_label_button(rows.ui(), &label, "cam_setup", true, false).clicked() {
            super::dialogs::start(app, "cam.setup.create");
        }
    }
    // The setup the viewport draws: the one whose radio is on, the first until one is picked.
    let active = data
        .setups
        .iter()
        .find(|s| app.manufacture_workspace.active_setup.as_deref() == Some(s.id.as_str()))
        .or(data.setups.first())
        .map(|s| s.id.clone());
    // An operation that is gone is not hidden: one made later can have its id.
    let uid = app.session.uid;
    let kept = |id: &String| data.setups.iter().flat_map(|s| &s.operations).any(|op| op.id == *id);
    app.manufacture_workspace.hidden_toolpaths.retain(|(design, id)| *design != uid || kept(id));
    // Nor selected; and only the active setup's are.
    let in_active = |id: &String| data.setups.iter().filter(|s| active.as_ref() == Some(&s.id)).flat_map(|s| &s.operations).any(|op| op.id == *id);
    app.manufacture_workspace.selected_operations.retain(|(design, id)| *design != uid || in_active(id));
    let mut pick = None;
    // The selectable rows, each by its row's id, in the order drawn: what a Shift range names.
    let mut by_row: Vec<(u64, String)> = Vec::new();
    let mut eyes: Vec<(String, bool)> = Vec::new();
    let mut asks = Vec::new();
    let words = ["manufacture.duplicate", "cmd.cam_simulate", "cmd.cam_post"].map(|key| app.tr(key).to_string());
    for setup in &data.setups {
        let key = format!("manufacture:browser:setup:{}", setup.id);
        let label = format!("{} (G{})", setup.name, 53 + u32::from(setup.work_offset));
        let is_active = active.as_deref() == Some(setup.id.as_str());
        // The active setup's toolpaths are the ones drawn. Its eye is on while any of them shows,
        // and sets them all; one out of the program has none.
        let drawn: Vec<&str> = setup.operations.iter().filter(|op| is_active && !op.suppressed).map(|op| op.id.as_str()).collect();
        let eye = (!drawn.is_empty()).then(|| drawn.iter().any(|id| super::toolpath_visible(app, id)));
        // Only the active setup's operations are worked out, so only they are marked: those in the program.
        let marks: Vec<_> =
            setup.operations.iter().map(|op| if drawn.contains(&op.id.as_str()) { operation_mark(app, &op.id, &op.name) } else { None }).collect();
        let named: Vec<_> = setup.operations.iter().zip(&marks).map(|(op, mark)| (op.name.as_str(), mark.as_ref())).collect();
        let (status, tip) = setup_mark(&named).unzip();
        let item =
            Row { icon: "cam_setup", label: &label, name: true, radio: Some(is_active), eye, status, status_tip: tip.as_ref(), ..Row::default() };
        let entries = || menu("cam.setup.delete", json!({"id": setup.id}));
        let (open, events) = branch(app, rows, &key, item, true, NodeMenu::Items(&entries));
        if events.iter().any(|event| matches!(event, Event::Activate(_))) {
            app.manufacture_workspace.active_setup = Some(setup.id.clone());
        }
        if events.iter().any(|event| matches!(event, Event::Activate(_) | Event::Click(_))) {
            pick = Some(Pick::Nothing);
        }
        if let Some(visible) = eye_set(&events) {
            eyes.extend(drawn.iter().map(|id| (id.to_string(), visible)));
        }
        asked(events, || Target::Setup(setup.id.clone()), &mut asks);
        if is_active && let Some(why) = super::scene::trouble(app) {
            let why = super::dialogs::in_units_of(&super::units(app), &why);
            crate::ui_kit::text(rows.ui(), &why, Text::Note("manufacture_setup_trouble"));
        }
        if open {
            for ((place, op), mark) in setup.operations.iter().enumerate().zip(&marks) {
                let key = format!("manufacture:browser:op:{}", op.id);
                // Its tool's number, and its name where that is not enough to say which it is.
                let tool = data.tool(op.tool).ok();
                let which = tool.filter(|tool| data.sharing(tool).next().is_some()).map(|tool| format!(" {}", tool.name)).unwrap_or_default();
                let label = format!("{} (T{}{which})", op.name, tool.map_or(op.tool, |tool| tool.number));
                let entries = || operation_menu(&op.id, op.suppressed, place, setup.operations.len(), &words);
                // An operation left out of the program is listed faintly.
                let eye = drawn.contains(&op.id.as_str()).then(|| super::toolpath_visible(app, &op.id));
                let (status, tip) = (mark.as_ref().map(|(status, _)| *status), mark.as_ref().map(|(_, tip)| tip));
                let item = Row {
                    depth: 1,
                    icon: operation_icon(&op.operation),
                    label: &label,
                    name: true,
                    dim: op.suppressed,
                    selected: super::operation_selected(app, &op.id),
                    eye,
                    status,
                    status_tip: tip,
                    ..Row::default()
                };
                // Those whose toolpaths are drawn can be selected.
                let select = if eye.is_some() {
                    by_row.push((crate::browser::node_id(&key), op.id.clone()));
                    Selectable::Yes(OPERATION_ROWS)
                } else {
                    Selectable::No
                };
                let out = row(rows, &key, item, select, NodeMenu::Items(&entries));
                if let Some(how) = out.events.iter().find_map(|event| match event {
                    Event::Select { how, .. } => Some(how.clone()),
                    _ => None,
                }) {
                    pick = Some(Pick::Operation(op.id.clone(), how));
                }
                if let Some(visible) = eye_set(&out.events) {
                    eyes.push((op.id.clone(), visible));
                }
                asked(out.events, || Target::Operation(op.id.clone()), &mut asks);
                // An operation whose toolpath can't be worked out says why, where it is listed.
                if is_active && let Some(why) = super::scene::operation_trouble(app, &op.id) {
                    let why = super::dialogs::beside_its_name(&why, &op.id, &op.name);
                    let why = super::dialogs::in_units_of(&super::units(app), why);
                    crate::ui_kit::text(rows.ui(), &why, Text::Note("manufacture_operation_trouble"));
                }
            }
        }
    }
    if !data.tools.is_empty() {
        let label = app.tr("manufacture.browser_tools").to_string();
        let tools = Row { icon: "library", label: &label, name: true, ..Row::default() };
        if branch(app, rows, "manufacture:browser:tools", tools, false, NodeMenu::None).0 {
            for tool in &data.tools {
                let key = format!("manufacture:browser:tool:{}", tool.reference());
                let label = format!("T{} {}", tool.number, tool.name);
                let entries = || menu("cam.tool.delete", json!({"number": tool.reference()}));
                let item = Row { depth: 1, icon: "cam_tool", label: &label, name: true, ..Row::default() };
                let out = row(rows, &key, item, Selectable::No, NodeMenu::Items(&entries));
                asked(out.events, || Target::Tool(tool.reference()), &mut asks);
            }
        }
    }
    rows.ui().add_space(t.space_4);
    if let Some(pick) = pick {
        // A click that selects one of several selected alone keeps them, for a double click on it (whose first click it is).
        let before: Vec<String> = by_row.iter().filter(|(_, id)| super::operation_selected(app, id)).map(|(_, id)| id.clone()).collect();
        let alone = match &pick {
            Pick::Operation(id, How::Only) => Some(id.clone()),
            _ => None,
        };
        let held = &mut app.manufacture_workspace.held_selection;
        match alone {
            Some(id) if before.len() > 1 && before.contains(&id) => *held = Some((uid, id, before, web_time::Instant::now())),
            Some(id) if held.as_ref().is_some_and(|(design, again, ..)| *design == uid && *again == id) => {}
            _ => *held = None,
        }
        let now = selected_after(&by_row, |id| super::operation_selected(app, id), pick);
        super::select_operations(app, now);
    }
    for (id, visible) in eyes {
        super::show_toolpath(app, &id, visible);
    }
    let double = rows.ui().ctx().options(|o| o.input_options.max_double_click_delay);
    for ask in asks {
        match ask {
            Ask::Edit(target) => {
                // A double click on one of several selected operations: they are selected again, and its form changes them all.
                if let Target::Operation(id) = &target
                    && let Some((design, on, held, when)) = app.manufacture_workspace.held_selection.take()
                    && design == uid
                    && on == *id
                    && when.elapsed().as_secs_f64() <= 2.0 * double
                {
                    super::select_operations(app, held);
                }
                super::dialogs::edit(app, &target)
            }
            // Simulate and Post from an operation's menu: on the operations selected with it, or on it alone (decision
            // 0074 of the CAM work).
            Ask::Run(command, params) if matches!(command.as_str(), "cam.simulate" | "cam.post") => {
                if let Some(id) = params["id"].as_str()
                    && !super::operation_selected(app, id)
                {
                    super::select_operations(app, [id.to_string()]);
                }
                super::dialogs::start(app, &command);
                super::dialogs::take_selected(app);
            }
            // A refusal (a tool an operation still uses) goes to the status line.
            Ask::Run(command, params) => {
                let _ = app.run(&command, params);
            }
        }
    }
}

/// The icon of an operation's row: its command's, by the kind of operation it is. A contour
/// round the inside of openings has Bore's, the command that makes one.
fn operation_icon(operation: &impl serde::Serialize) -> &'static str {
    let kept = serde_json::to_value(operation).unwrap_or(Value::Null);
    match (kept["kind"].as_str().unwrap_or_default(), kept["contour"]["side"].as_str()) {
        ("face" | "turn_face", _) => "cam_face",
        ("turn_rough" | "turn_finish", _) => "cam_contour",
        ("turn_groove" | "turn_part_off", _) => "cam_slot",
        ("turn_thread", _) => "cam_thread",
        ("turn_drill", _) => "cam_drill",
        ("turn_bore", _) => "cam_bore",
        ("contour", Some("inside")) => "cam_bore",
        ("contour", _) => "cam_contour",
        ("pocket", _) => "cam_pocket",
        ("rough3d", _) => "cam_pocket",
        ("waterline", _) => "cam_contour",
        ("slot", _) => "cam_slot",
        ("engrave", _) => "cam_engrave",
        ("thread", _) => "cam_thread",
        ("chamfer", _) => "cam_chamfer",
        ("drill", _) => "cam_drill",
        _ => "edit",
    }
}

fn row(rows: &mut Rows<'_>, key: &str, row: Row<'_>, select: Selectable, menu: NodeMenu<'_>) -> RowOut {
    rows.row(Node { id: crate::browser::node_id(key), key, row, select, menu, ..Node::default() })
}

/// The operations selected after `pick`, of the selectable rows `by_row` (each by its row's id, in
/// the order drawn), where `selected` says which are selected now.
pub(super) fn selected_after(by_row: &[(u64, String)], selected: impl Fn(&str) -> bool, pick: Pick) -> Vec<String> {
    let now = || by_row.iter().filter(|(_, id)| selected(id)).map(|(_, id)| id.clone());
    let named = |rows: &[u64]| by_row.iter().filter(|(row, _)| rows.contains(row)).map(|(_, id)| id.clone()).collect::<Vec<_>>();
    match pick {
        Pick::Nothing => Vec::new(),
        Pick::Operation(id, How::Only) => vec![id],
        Pick::Operation(id, How::Toggle) if selected(&id) => now().filter(|other| *other != id).collect(),
        Pick::Operation(id, How::Toggle) => now().chain([id]).collect(),
        Pick::Operation(_, How::Range(rows)) => named(&rows),
        Pick::Operation(_, How::RangeAdd(rows)) => now().chain(named(&rows)).collect(),
    }
}

fn fold_id(app: &SolveApp, rows: &mut Rows<'_>, key: &str) -> Id {
    rows.ui().make_persistent_id((app.session.uid, key))
}

/// A row that folds: whether it is open, and what else happened on it.
fn branch(app: &SolveApp, rows: &mut Rows<'_>, key: &str, mut item: Row<'_>, default_open: bool, menu: NodeMenu<'_>) -> (bool, Vec<Event>) {
    let id = fold_id(app, rows, key);
    let mut open = rows.ui().data(|data| data.get_temp::<bool>(id)).unwrap_or(default_open);
    item.fold = Some(open);
    let mut events = row(rows, key, item, Selectable::No, menu).events;
    events.retain(|event| match event {
        Event::Fold { open: now, .. } => {
            rows.ui().data_mut(|data| data.insert_temp(id, *now));
            open = *now;
            false
        }
        _ => true,
    });
    (open, events)
}
