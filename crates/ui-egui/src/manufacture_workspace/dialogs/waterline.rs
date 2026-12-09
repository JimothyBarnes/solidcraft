//! Waterline's form (decision 0086 of the CAM work): the part's walls finished a level at a time, once round the part's
//! outline at each. It builds the parameters of `cam.op.waterline` and shows what they would cut before Create: the levels,
//! the time.
use serde_json::{Value, json};
use solidcraft_engine::cmd::{OperationPreview, ToolChoice, manufacture_preview, manufacture_tools};
use solidcraft_ui_text::tr;

use super::form_tabs::{self, FORM_CARDS, Tab, helped, said};
use super::{
    Edited, HeldFeed, SetupChoice, Worked, kept_operation, kept_tool, minutes_seconds, preview_note, refusal, run_edit, set_or_clear,
    setups, speed_and_feed, tool_labels, window_words,
};
use crate::SolveApp;
use crate::ui_kit;

/// Waterline.
pub(crate) struct WaterlineForm {
    setups: Vec<SetupChoice>,
    tools: Vec<ToolChoice>,
    pub setup: usize,
    pub tool: usize,
    /// How far apart the levels are, mm (until typed: 0.5), and the stock left on walls and floors, mm.
    pub stepdown: f64,
    pub leave: f64,
    pub typed_stepdown: bool,
    pub rpm: f64,
    pub feed: f64,
    pub typed_rpm: bool,
    pub typed_feed: bool,
    feed_held: Option<HeldFeed>,
    pub(super) worked: Worked<OperationPreview>,
    drawn_setup: Option<usize>,
    editing: Option<Edited>,
    pub error: Option<String>,
}

impl WaterlineForm {
    pub fn new(app: &SolveApp) -> WaterlineForm {
        let (setups, setup) = setups(app);
        let tools = manufacture_tools(&app.session.doc, "waterline");
        WaterlineForm {
            setups,
            tools,
            setup,
            tool: 0,
            stepdown: 0.0,
            leave: 0.0,
            typed_stepdown: false,
            rpm: 0.0,
            feed: 0.0,
            typed_rpm: false,
            typed_feed: false,
            feed_held: None,
            worked: Worked::new(),
            drawn_setup: None,
            editing: None,
            error: None,
        }
    }

    /// The form for changing the waterline finish `id`; why not, when the design has none.
    pub fn edit(app: &SolveApp, id: &str) -> Result<WaterlineForm, String> {
        let (setup, name, tool, kind, base) = kept_operation(app, id)?;
        if kind != "waterline" {
            return Err(format!("operation {id} is not a waterline finish"));
        }
        let mut form = WaterlineForm::new(app);
        let tools = manufacture_tools(&app.session.doc, "waterline");
        (form.setups, form.setup) = (vec![setup], 0);
        form.tool = kept_tool(&tools, tool)?;
        form.tools = tools;
        let number = |key: &str| base[key].as_f64();
        (form.stepdown, form.typed_stepdown) = number("stepdown").map_or((0.0, false), |v| (v, true));
        form.leave = number("leave").unwrap_or(form.leave);
        (form.rpm, form.typed_rpm) = number("rpm").map_or((0.0, false), |v| (v, true));
        (form.feed, form.typed_feed) = number("feed").map_or((0.0, false), |v| (v, true));
        form.editing = Some(Edited { id: json!(id), title: name, base, ..Edited::default() });
        Ok(form)
    }

    pub(super) fn take_tool(&mut self, app: &SolveApp, reference: u32) {
        self.tools = manufacture_tools(&app.session.doc, "waterline");
        if let Some(at) = self.tools.iter().position(|t| t.reference == reference) {
            self.tool = at;
        }
    }

    pub fn missing(&self) -> Option<&'static str> {
        if self.setups.is_empty() {
            Some(tr("manufacture.no_setup"))
        } else if self.tools.is_empty() {
            Some(tr("manufacture.no_tool_for_waterline"))
        } else {
            None
        }
    }

    pub fn params(&self) -> Value {
        let mut own = self.editing.as_ref().map_or_else(|| json!({}), |edited| edited.base.clone());
        set_or_clear(&mut own, "stepdown", self.typed_stepdown.then_some(self.stepdown));
        own["leave"] = json!(self.leave);
        set_or_clear(&mut own, "rpm", self.typed_rpm.then_some(self.rpm));
        set_or_clear(&mut own, "feed", super::given_feed(self.typed_feed, self.feed_held, self.feed));
        json!({
            "setup": self.setups.get(self.setup).map_or("", |s| s.id.as_str()),
            "tool": self.tools.get(self.tool).map_or(0, |t| t.reference),
            "waterline": own,
        })
    }

    fn refresh(&mut self, app: &SolveApp) {
        let params = self.params();
        if !self.worked.refresh_beside(app, &params, {
            let params = params.clone();
            move |s| manufacture_preview(s, "cam.op.waterline", &params)
        }) {
            return;
        }
        self.error = None;
        if let Ok(preview) = &self.worked.result {
            let number = |key: &str| preview.numbers.get(key).and_then(Value::as_f64);
            if !self.typed_rpm {
                self.rpm = number("rpm").unwrap_or(self.rpm);
            }
            if !self.typed_feed {
                self.feed = number("feed").unwrap_or(self.feed);
            }
            if !self.typed_stepdown {
                self.stepdown = number("stepdown").unwrap_or(self.stepdown);
            }
        }
    }

    pub fn accept(mut self, app: &mut SolveApp) -> Option<WaterlineForm> {
        self.refresh(app);
        if self.missing().is_some() || self.worked.result.is_err() {
            return Some(self);
        }
        let mut params = self.params();
        let made = match &self.editing {
            Some(edited) => {
                let request = json!({"id": edited.id, "tool": params["tool"], "waterline": params["waterline"].take()});
                run_edit(app, edited, request)
            }
            None => app.run("cam.op.waterline", params),
        };
        match made {
            Ok(_) => None,
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    pub(super) fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<WaterlineForm> {
        let mut tab = app.manufacture_workspace.form_tabs.get("waterline").copied().unwrap_or_default();
        self.refresh(app);
        let setup_labels: Vec<&str> = self.setups.iter().map(|s| s.label.as_str()).collect();
        let tool_labels = tool_labels(&self.tools);
        let tool_labels: Vec<&str> = tool_labels.iter().map(String::as_str).collect();
        let missing = self.missing();
        let ready = missing.is_none() && self.worked.result.is_ok();
        let time = self.worked.get().map(|(_, preview)| minutes_seconds(preview.cut_minutes));
        let levels = self.worked.get().and_then(|(_, preview)| preview.numbers["levels"].as_array().map(Vec::len)).map(|n| n.to_string());
        let warnings = self.worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        let tabs = [Tab::Tool, Tab::Geometry, Tab::Passes].map(|tab| (tab, form_tabs::warned(&warnings, tab)));
        if self.drawn_setup != Some(self.setup)
            && let Some(picked) = self.setups.get(self.setup)
        {
            app.manufacture_workspace.active_setup = Some(picked.id.clone());
            self.drawn_setup = Some(self.setup);
        }
        let (pivot, anchor) = crate::shell::floating_editor_anchor(app, ctx);
        let (title, ok) = window_words(&self.editing, "cmd.cam_op_waterline");
        let mut new_tool = false;
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_waterline"), "cam_contour", &title)
            .placed(pivot, anchor)
            .cards(FORM_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), None)
            .show(ctx, ready, |ui| {
                if let Some(missing) = missing {
                    ui_kit::text(ui, missing, ui_kit::Text::Note("manufacture_waterline_missing"));
                    if self.tools.is_empty() && !self.setups.is_empty() {
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                    }
                    return;
                }
                form_tabs::page(ui, &mut tab, &tabs, |ui, tab| match tab {
                    Tab::Tool => {
                        form_tabs::group(ui, "manufacture.group_tool");
                        helped(ui, "manufacture.help_tool", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.field_tool"), "manufacture_waterline_tool", &mut self.tool, &tool_labels)
                        });
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                        let flutes = Some(super::flutes(&self.tools, self.tool));
                        let (rpm, feed) = speed_and_feed(ui, &mut self.rpm, (&mut self.feed, &mut self.feed_held), flutes, units);
                        self.typed_rpm |= rpm;
                        self.typed_feed |= feed;
                    }
                    Tab::Geometry => {
                        form_tabs::group(ui, "manufacture.group_what_to_cut");
                        helped(ui, "manufacture.help_setup", |ui| match (&self.editing, setup_labels.first()) {
                            (Some(_), Some(label)) => ui_kit::value_row(ui, tr("manufacture.field_setup"), label),
                            _ => ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_waterline_setup", &mut self.setup, &setup_labels),
                        });
                        said(ui, tr("manufacture.waterline_note"));
                    }
                    Tab::Passes => {
                        form_tabs::group(ui, "manufacture.group_cutting");
                        self.typed_stepdown |= helped(ui, "manufacture.help_waterline_stepdown", |ui| {
                            ui_kit::row(ui, tr("manufacture.waterline_stepdown"), |ui| ui_kit::length_field(ui, &mut self.stepdown, units, decimals))
                        })
                        .changed();
                        helped(ui, "manufacture.help_waterline_leave", |ui| {
                            ui_kit::row(ui, tr("manufacture.waterline_leave"), |ui| ui_kit::length_field(ui, &mut self.leave, units, decimals))
                        });
                    }
                    Tab::Linking | Tab::Heights => {}
                });
                form_tabs::below(ui, |ui| {
                    let facts: Vec<(&str, &str)> =
                        [(tr("manufacture.face_time"), time.as_deref()), (tr("manufacture.rough3d_levels"), levels.as_deref())]
                            .into_iter()
                            .filter_map(|(name, value)| value.map(|value| (name, value)))
                            .collect();
                    form_tabs::strip(ui, &mut tab, &warnings, &facts, self.worked.working());
                    for note in self.worked.get().map(|(_, preview)| preview.notes.as_slice()).unwrap_or_default() {
                        let note = super::in_units(ui, note);
                        said(ui, &note);
                    }
                    if ready {
                        ui_kit::text(ui, preview_note(&self.editing), ui_kit::Text::Note("manufacture_waterline_preview_note"));
                    }
                    refusal(ui, self.error.as_deref().or(self.worked.trouble()));
                });
            });
        app.manufacture_workspace.form_tabs.insert("waterline", tab);
        if new_tool {
            super::new_tool_for(app, super::Dialog::Waterline(self), "flat_end_mill");
            return None;
        }
        match action {
            ui_kit::Action::Ok => self.accept(app),
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}
