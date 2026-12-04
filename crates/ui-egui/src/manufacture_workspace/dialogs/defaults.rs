//! An operation's form saved as the defaults of its kind (decision 0071 of the CAM work): what was typed and chosen in
//! it, and its heights, but nothing picked on the part, no Z of the part, and not the tool or its speed and feed, which
//! follow the tool. Kept per user, never in the design, in `cam/defaults.json` in SolidCraft's data folder (beside
//! `cam/posts`); the browser has no such folder and keeps none. A new form of the kind starts from them.
use serde_json::{Map, Value, json};

use crate::SolveApp;

/// The file in the data folder.
const FILE: &str = "defaults.json";
/// A file larger than this is not ours, and is not read.
const MAX_BYTES: u64 = 1024 * 1024;

/// What is not kept, wherever it is in a form's parameters: what is picked on this part, a Z of this part, a thread's
/// size, and the speed and the feed (they follow the tool).
const NOT_KEPT: [&str; 15] =
    ["pockets", "edges", "openings", "slots", "chains", "picked", "sketch", "holes", "points", "top", "bottom", "diameter", "pitch", "rpm", "feed"];

/// The defaults of an operation's kind: its parameters, and its heights where it has them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kept {
    pub values: Value,
    pub heights: Option<Value>,
}

/// The file: a test's own, or the one in the data folder. Tests never read or write the user's: without a file of their
/// own they have no defaults.
fn file(app: &SolveApp) -> Option<std::path::PathBuf> {
    match &app.manufacture_workspace.defaults_file {
        Some(path) => Some(path.into()),
        None if cfg!(test) => None,
        None => solidcraft_engine::recovery::data_dir().map(|dir| dir.join("cam").join(FILE)),
    }
}

/// Every kind's defaults as the file has them: none where there is no file.
fn all(app: &SolveApp) -> Result<Map<String, Value>, String> {
    let Some(path) = file(app) else { return Ok(Map::new()) };
    let size = match std::fs::metadata(&path) {
        Ok(meta) => meta.len(),
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(why) => return Err(format!("the defaults file {} can't be read: {why}", path.display())),
    };
    if size > MAX_BYTES {
        return Err(format!("the defaults file {} is larger than a defaults file is", path.display()));
    }
    let text = std::fs::read_to_string(&path).map_err(|why| format!("the defaults file {} can't be read: {why}", path.display()))?;
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(all)) => Ok(all),
        Ok(_) | Err(_) => Err(format!("the defaults file {} is not a defaults file", path.display())),
    }
}

/// The defaults kept for forms of `kind` (`"pocket"`), if any.
pub(crate) fn of(app: &SolveApp, kind: &str) -> Result<Option<Kept>, String> {
    let all = all(app)?;
    Ok(all.get(kind).and_then(|kept| {
        let values = kept.get("values").filter(|values| values.is_object())?.clone();
        let heights = kept.get("heights").filter(|heights| heights.is_object()).cloned();
        Some(Kept { values, heights })
    }))
}

/// `values` without what is not kept ([`NOT_KEPT`]), at any depth.
pub(crate) fn kept_of(values: &Value) -> Value {
    match values {
        Value::Object(map) => {
            Value::Object(map.iter().filter(|(key, _)| !NOT_KEPT.contains(&key.as_str())).map(|(key, v)| (key.clone(), kept_of(v))).collect())
        }
        other => other.clone(),
    }
}

/// Heights without those at a point picked on this part.
fn heights_kept(heights: &Value) -> Option<Value> {
    let map: Map<String, Value> =
        heights.as_object()?.iter().filter(|(_, height)| height.get("at").is_none()).map(|(k, v)| (k.clone(), v.clone())).collect();
    (!map.is_empty()).then_some(Value::Object(map))
}

/// Keeps `values` (a form's operation parameters, its kind's part: `params["pocket"]`) and `heights` as the defaults
/// of forms of `kind`, or forgets them (`None`).
pub(crate) fn keep(app: &SolveApp, kind: &str, kept: Option<(&Value, Option<&Value>)>) -> Result<(), String> {
    let Some(path) = file(app) else { return Err("there is no data folder to keep defaults in".to_string()) };
    let mut all = all(app)?;
    match kept {
        Some((values, heights)) => {
            let heights = heights.and_then(heights_kept);
            all.insert(kind.to_string(), json!({"values": kept_of(values), "heights": heights}));
        }
        None => {
            all.remove(kind);
        }
    }
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|why| format!("the folder {} can't be made: {why}", folder.display()))?;
    }
    let text = serde_json::to_string_pretty(&Value::Object(all)).map_err(|why| why.to_string())?;
    // Written whole and then put in place, so a file half written is never read.
    let fresh = path.with_extension("json.new");
    std::fs::write(&fresh, text).map_err(|why| format!("the defaults file {} can't be written: {why}", fresh.display()))?;
    std::fs::rename(&fresh, &path).map_err(|why| format!("the defaults file {} can't be written: {why}", path.display()))
}

/// How a form started: as it does with no defaults, from its kind's defaults, or with them unread (why).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Started {
    #[default]
    Plain,
    FromDefaults,
    Unread(String),
}

/// The defaults a new form of `kind` starts from, and how it started.
pub(crate) fn start(app: &SolveApp, kind: &str) -> (Started, Option<Kept>) {
    match of(app, kind) {
        Ok(Some(kept)) => (Started::FromDefaults, Some(kept)),
        Ok(None) => (Started::Plain, None),
        Err(why) => (Started::Unread(why), None),
    }
}

/// Over a form's strip: that it started from the defaults, and **forget** them; or why they could not be read. Whether
/// forget was clicked.
pub(crate) fn line(ui: &mut egui::Ui, started: &Started) -> bool {
    match started {
        Started::Plain => false,
        Started::FromDefaults => {
            let said = format!("{} · {}", solidcraft_ui_text::tr("manufacture.defaults_used"), solidcraft_ui_text::tr("manufacture.defaults_forget"));
            let row = crate::ui_kit::status_line(ui, &said, crate::ui_kit::StatusTone::Dim).interact(egui::Sense::click());
            row.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &said));
            if row.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            solidcraft_ui_registry::publish_target("dialog:defaults_forget", row.rect);
            row.clicked()
        }
        Started::Unread(why) => {
            crate::ui_kit::status_line(ui, why, crate::ui_kit::StatusTone::Warning);
            false
        }
    }
}

/// Keeps a form's `params` (all of them, as its command takes them; its kind's own under `part`, as `"contour"` for a
/// bore) as the defaults of forms of `kind`, called `title` (the form's own title), and says so on the status line, or
/// why not.
pub(crate) fn save(app: &mut SolveApp, kind: &str, part: &str, title: &str, params: &Value) {
    match keep(app, kind, Some((&params[part], params.get("heights")))) {
        Ok(()) => app.set_status(solidcraft_ui_text::format("manufacture.defaults_saved", &[("operation", title)]), false),
        Err(why) => app.set_status(why, true),
    }
}

/// Forgets the defaults of forms of `kind`, called `title`, and says so, or why not.
pub(crate) fn forget(app: &mut SolveApp, kind: &str, title: &str) {
    match keep(app, kind, None) {
        Ok(()) => app.set_status(solidcraft_ui_text::format("manufacture.defaults_forgotten", &[("operation", title)]), false),
        Err(why) => app.set_status(why, true),
    }
}
