//! The Manufacture browser, in the shared Browser: the design's setups with their operations, and
//! its tools, read from the design's Manufacture data. It only reads; every change is a `cam.*`
//! command. A row's menu has Edit (its form, also a double click) and Delete (its command); an
//! operation's has a copy, out of the program and back in, and earlier and later in its setup's
//! order as well. The eyes of the active setup and its operations, whose toolpaths are the ones
//! drawn, show and hide those: only the picture, not what is simulated or posted.
use egui::Id;
use serde_json::{Value, json};
use solidcraft_theme::Tokens;

use super::dialogs::Target;
use crate::SolveApp;
use crate::ui_kit::{
    Item, Row, Text,
    browser::{Event, Node, NodeMenu, RowOut, Rows},
};

/// The menu entry that opens a row's form; the other entries are commands.
const EDIT: &str = "manufacture.edit";
/// The entries that move an operation earlier and later in its setup's order: one command,
/// `cam.op.move`, under two names.
const MOVE_UP: &str = "manufacture.move_up";
const MOVE_DOWN: &str = "manufacture.move_down";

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
/// setup's order (`place` of `count`), and Delete.
pub(super) fn operation_menu(id: &str, suppressed: bool, place: usize, count: usize, duplicate: &str) -> Vec<Item> {
    vec![
        Item::action(EDIT, "Edit", "edit"),
        Item::action("cam.op.duplicate", duplicate, "copy").with(json!({"id": id})),
        Item::action("cam.op.edit", if suppressed { "Unsuppress" } else { "Suppress" }, "suppress")
            .with(json!({"id": id, "suppressed": !suppressed})),
        Item::action(MOVE_UP, "Move up", "reorder").with(json!({"id": id, "to": place.saturating_sub(1)})).on(place > 0),
        Item::action(MOVE_DOWN, "Move down", "reorder").with(json!({"id": id, "to": place + 1})).on(place + 1 < count),
        Item::action("cam.op.delete", "Delete", "delete").with(json!({"id": id})),
    ]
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
        // An empty browser says what to do first (UX.md section 4).
        crate::ui_kit::text(rows.ui(), app.tr("manufacture.browser_empty"), Text::Note("manufacture_setups"));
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
    let mut eyes: Vec<(String, bool)> = Vec::new();
    let mut asks = Vec::new();
    let duplicate = app.tr("manufacture.duplicate").to_string();
    for setup in &data.setups {
        let key = format!("manufacture:browser:setup:{}", setup.id);
        let label = format!("{} (G{})", setup.name, 53 + u32::from(setup.work_offset));
        let is_active = active.as_deref() == Some(setup.id.as_str());
        // The active setup's toolpaths are the ones drawn. Its eye is on while any of them shows,
        // and sets them all; one out of the program has none.
        let drawn: Vec<&str> = setup.operations.iter().filter(|op| is_active && !op.suppressed).map(|op| op.id.as_str()).collect();
        let eye = (!drawn.is_empty()).then(|| drawn.iter().any(|id| super::toolpath_visible(app, id)));
        let item = Row { icon: "cam_setup", label: &label, name: true, radio: Some(is_active), eye, ..Row::default() };
        let entries = || menu("cam.setup.delete", json!({"id": setup.id}));
        let (open, events) = branch(app, rows, &key, item, true, NodeMenu::Items(&entries));
        if events.iter().any(|event| matches!(event, Event::Activate(_))) {
            app.manufacture_workspace.active_setup = Some(setup.id.clone());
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
            for (place, op) in setup.operations.iter().enumerate() {
                let key = format!("manufacture:browser:op:{}", op.id);
                // Its tool's number, and its name where that is not enough to say which it is.
                let tool = data.tool(op.tool).ok();
                let which = tool.filter(|tool| data.sharing(tool).next().is_some()).map(|tool| format!(" {}", tool.name)).unwrap_or_default();
                let label = format!("{} (T{}{which})", op.name, tool.map_or(op.tool, |tool| tool.number));
                let entries = || operation_menu(&op.id, op.suppressed, place, setup.operations.len(), &duplicate);
                // An operation left out of the program is listed faintly.
                let eye = drawn.contains(&op.id.as_str()).then(|| super::toolpath_visible(app, &op.id));
                let item =
                    Row { depth: 1, icon: operation_icon(&op.operation), label: &label, name: true, dim: op.suppressed, eye, ..Row::default() };
                let out = row(rows, &key, item, NodeMenu::Items(&entries));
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
                let out = row(rows, &key, Row { depth: 1, icon: "cam_tool", label: &label, name: true, ..Row::default() }, NodeMenu::Items(&entries));
                asked(out.events, || Target::Tool(tool.reference()), &mut asks);
            }
        }
    }
    rows.ui().add_space(t.space_4);
    for (id, visible) in eyes {
        super::show_toolpath(app, &id, visible);
    }
    for ask in asks {
        match ask {
            Ask::Edit(target) => super::dialogs::edit(app, &target),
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
        ("face", _) => "cam_face",
        ("contour", Some("inside")) => "cam_bore",
        ("contour", _) => "cam_contour",
        ("pocket", _) => "cam_pocket",
        ("slot", _) => "cam_slot",
        ("engrave", _) => "cam_engrave",
        ("thread", _) => "cam_thread",
        ("chamfer", _) => "cam_chamfer",
        ("drill", _) => "cam_drill",
        _ => "edit",
    }
}

fn row(rows: &mut Rows<'_>, key: &str, row: Row<'_>, menu: NodeMenu<'_>) -> RowOut {
    rows.row(Node { id: crate::browser::node_id(key), key, row, menu, ..Node::default() })
}

fn fold_id(app: &SolveApp, rows: &mut Rows<'_>, key: &str) -> Id {
    rows.ui().make_persistent_id((app.session.uid, key))
}

/// A row that folds: whether it is open, and what else happened on it.
fn branch(app: &SolveApp, rows: &mut Rows<'_>, key: &str, mut item: Row<'_>, default_open: bool, menu: NodeMenu<'_>) -> (bool, Vec<Event>) {
    let id = fold_id(app, rows, key);
    let mut open = rows.ui().data(|data| data.get_temp::<bool>(id)).unwrap_or(default_open);
    item.fold = Some(open);
    let mut events = row(rows, key, item, menu).events;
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
