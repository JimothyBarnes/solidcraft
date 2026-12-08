//! 3D Rough's form (decision 0084 of the CAM work): the stock taken off a level at a time round the part, each level cleared
//! as an open pocket round what of the part stands at it and above. It builds the parameters of `cam.op.rough3d` and shows
//! what they would cut before Create: the levels, the time.
use serde_json::{Value, json};
use solidcraft_engine::cmd::{OperationPreview, ToolChoice, manufacture_preview, manufacture_tools};
use solidcraft_ui_text::tr;

use super::form_tabs::{self, FORM_CARDS, Tab, helped, said};
use super::{
    Edited, HeldFeed, SetupChoice, Worked, imperial, kept_operation, kept_tool, minutes_seconds, preview_note, refusal, run_edit, set_or_clear,
    setups, speed_and_feed, tool_labels, window_words,
};
use crate::SolveApp;
use crate::ui_kit;

/// 3D Rough.
pub(crate) struct Rough3dForm {
    setups: Vec<SetupChoice>,
    tools: Vec<ToolChoice>,
    pub setup: usize,
    pub tool: usize,
    /// The most a level takes off and how far apart its passes are, mm (until typed: the tool's half and 40% of its diameter);
    /// the stock left on walls and floors, mm.
    pub stepdown: f64,
    pub stepover: f64,
    pub leave: f64,
    pub leave_floor: f64,
    pub typed_stepdown: bool,
    pub typed_stepover: bool,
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

impl Rough3dForm {
    pub fn new(app: &SolveApp) -> Rough3dForm {
        let (setups, setup) = setups(app);
        let tools = manufacture_tools(&app.session.doc, "rough3d");
        let inch = imperial(&super::super::units(app));
        let round = |mm: f64, inches: f64| if inch { inches * 25.4 } else { mm };
        Rough3dForm {
            setups,
            tools,
            setup,
            tool: 0,
            stepdown: 0.0,
            stepover: 0.0,
            leave: round(0.5, 0.02),
            leave_floor: round(0.5, 0.02),
            typed_stepdown: false,
            typed_stepover: false,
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

    /// The form for changing the 3D roughing `id`; why not, when the design has none.
    pub fn edit(app: &SolveApp, id: &str) -> Result<Rough3dForm, String> {
        let (setup, name, tool, kind, base) = kept_operation(app, id)?;
        if kind != "rough3d" {
            return Err(format!("operation {id} is not a 3D roughing"));
        }
        let mut form = Rough3dForm::new(app);
        let tools = manufacture_tools(&app.session.doc, "rough3d");
        (form.setups, form.setup) = (vec![setup], 0);
        form.tool = kept_tool(&tools, tool)?;
        form.tools = tools;
        let number = |key: &str| base[key].as_f64();
        (form.stepdown, form.typed_stepdown) = number("stepdown").map_or((0.0, false), |v| (v, true));
        (form.stepover, form.typed_stepover) = number("stepover").map_or((0.0, false), |v| (v, true));
        form.leave = number("leave").unwrap_or(form.leave);
        form.leave_floor = number("leave_floor").unwrap_or(form.leave_floor);
        (form.rpm, form.typed_rpm) = number("rpm").map_or((0.0, false), |v| (v, true));
        (form.feed, form.typed_feed) = number("feed").map_or((0.0, false), |v| (v, true));
        form.editing = Some(Edited { id: json!(id), title: name, base, ..Edited::default() });
        Ok(form)
    }

    pub(super) fn take_tool(&mut self, app: &SolveApp, reference: u32) {
        self.tools = manufacture_tools(&app.session.doc, "rough3d");
        if let Some(at) = self.tools.iter().position(|t| t.reference == reference) {
            self.tool = at;
        }
    }

    pub fn missing(&self) -> Option<&'static str> {
        if self.setups.is_empty() {
            Some(tr("manufacture.no_setup"))
        } else if self.tools.is_empty() {
            Some(tr("manufacture.no_tool_for_rough3d"))
        } else {
            None
        }
    }

    pub fn params(&self) -> Value {
        let mut own = self.editing.as_ref().map_or_else(|| json!({}), |edited| edited.base.clone());
        set_or_clear(&mut own, "stepdown", self.typed_stepdown.then_some(self.stepdown));
        set_or_clear(&mut own, "stepover", self.typed_stepover.then_some(self.stepover));
        own["leave"] = json!(self.leave);
        own["leave_floor"] = json!(self.leave_floor);
        set_or_clear(&mut own, "rpm", self.typed_rpm.then_some(self.rpm));
        set_or_clear(&mut own, "feed", super::given_feed(self.typed_feed, self.feed_held, self.feed));
        json!({
            "setup": self.setups.get(self.setup).map_or("", |s| s.id.as_str()),
            "tool": self.tools.get(self.tool).map_or(0, |t| t.reference),
            "rough3d": own,
        })
    }

    fn refresh(&mut self, app: &SolveApp) {
        let params = self.params();
        if !self.worked.refresh_beside(app, &params, {
            let params = params.clone();
            move |s| manufacture_preview(s, "cam.op.rough3d", &params)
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
            if !self.typed_stepover {
                self.stepover = number("stepover").unwrap_or(self.stepover);
            }
        }
    }

    pub fn accept(mut self, app: &mut SolveApp) -> Option<Rough3dForm> {
        self.refresh(app);
        if self.missing().is_some() || self.worked.result.is_err() {
            return Some(self);
        }
        let mut params = self.params();
        let made = match &self.editing {
            Some(edited) => {
                let request = json!({"id": edited.id, "tool": params["tool"], "rough3d": params["rough3d"].take()});
                run_edit(app, edited, request)
            }
            None => app.run("cam.op.rough3d", params),
        };
        match made {
            Ok(_) => None,
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    pub(super) fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<Rough3dForm> {
        let mut tab = app.manufacture_workspace.form_tabs.get("rough3d").copied().unwrap_or_default();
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
        let (title, ok) = window_words(&self.editing, "cmd.cam_op_rough3d");
        let mut new_tool = false;
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_rough3d"), "cam_pocket", &title)
            .placed(pivot, anchor)
            .cards(FORM_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), None)
            .show(ctx, ready, |ui| {
                if let Some(missing) = missing {
                    ui_kit::text(ui, missing, ui_kit::Text::Note("manufacture_rough3d_missing"));
                    if self.tools.is_empty() && !self.setups.is_empty() {
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                    }
                    return;
                }
                form_tabs::page(ui, &mut tab, &tabs, |ui, tab| match tab {
                    Tab::Tool => {
                        form_tabs::group(ui, "manufacture.group_tool");
                        helped(ui, "manufacture.help_tool", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.field_tool"), "manufacture_rough3d_tool", &mut self.tool, &tool_labels)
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
                            _ => ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_rough3d_setup", &mut self.setup, &setup_labels),
                        });
                        said(ui, tr("manufacture.rough3d_note"));
                    }
                    Tab::Passes => {
                        form_tabs::group(ui, "manufacture.group_cutting");
                        self.typed_stepdown |= helped(ui, "manufacture.help_rough3d_stepdown", |ui| {
                            ui_kit::row(ui, tr("manufacture.rough3d_stepdown"), |ui| ui_kit::length_field(ui, &mut self.stepdown, units, decimals))
                        })
                        .changed();
                        self.typed_stepover |= helped(ui, "manufacture.help_rough3d_stepover", |ui| {
                            ui_kit::row(ui, tr("manufacture.rough3d_stepover"), |ui| ui_kit::length_field(ui, &mut self.stepover, units, decimals))
                        })
                        .changed();
                        helped(ui, "manufacture.help_rough3d_leave", |ui| {
                            ui_kit::row(ui, tr("manufacture.rough3d_leave"), |ui| ui_kit::length_field(ui, &mut self.leave, units, decimals))
                        });
                        helped(ui, "manufacture.help_rough3d_leave_floor", |ui| {
                            ui_kit::row(ui, tr("manufacture.rough3d_leave_floor"), |ui| {
                                ui_kit::length_field(ui, &mut self.leave_floor, units, decimals)
                            })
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
                        ui_kit::text(ui, preview_note(&self.editing), ui_kit::Text::Note("manufacture_rough3d_preview_note"));
                    }
                    refusal(ui, self.error.as_deref().or(self.worked.trouble()));
                });
            });
        app.manufacture_workspace.form_tabs.insert("rough3d", tab);
        if new_tool {
            super::new_tool_for(app, super::Dialog::Rough3d(self), "flat_end_mill");
            return None;
        }
        match action {
            ui_kit::Action::Ok => self.accept(app),
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}
