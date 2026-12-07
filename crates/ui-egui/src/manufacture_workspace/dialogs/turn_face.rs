//! Face on a lathe's form (decision 0078 of the CAM work): the bar's end faced down to the part's front face in passes across
//! it. The Face button opens it in place of milling's Face when the setup the viewport draws turns. It offers the turning
//! setups and the lathe's tools that cut outside, builds the parameters of `cam.op.turn_face` and shows what they would cut
//! before Create, as the other operations' forms do.
use serde_json::{Value, json};
use solidcraft_engine::cmd::{OperationPreview, ToolChoice, manufacture_data, manufacture_preview, manufacture_tools};
use solidcraft_ui_text::tr;

use super::form_tabs::{self, FORM_CARDS, Tab, helped, said};
use super::{
    Edited, SetupChoice, Worked, imperial, kept_operation, kept_tool, minutes_seconds, preview_note, refusal, run_edit, set_or_clear, setups,
    surface_speed_field, tool_labels, window_words,
};
use crate::SolveApp;
use crate::ui_kit;

/// Its name among the forms whose open tab is kept.
const TAB_OF: &str = "turn_face";

/// Face on a lathe.
pub(crate) struct TurnFaceForm {
    setups: Vec<SetupChoice>,
    tools: Vec<ToolChoice>,
    pub setup: usize,
    pub tool: usize,
    /// The depth of a roughing pass and of the finish, and what is left on the face, mm.
    pub step: f64,
    pub finish_step: f64,
    pub leave: f64,
    /// How far from the stock the tool waits, mm.
    pub clearance: f64,
    /// How far past the axis each pass goes, mm: the tool's nose radius until typed.
    pub past_centre: f64,
    pub typed_past_centre: bool,
    /// The top speed, rev/min, the surface speed, m/min, and the feed a revolution, mm: as the operation works them out
    /// (the machine's or 3000, the tool's cutting data) until typed.
    pub top_speed: f64,
    pub surface_speed: f64,
    pub feed_per_rev: f64,
    pub typed_top_speed: bool,
    pub typed_surface_speed: bool,
    pub typed_feed: bool,
    /// The facing these parameters would make, drawn on the model.
    pub(super) worked: Worked<OperationPreview>,
    drawn_setup: Option<usize>,
    editing: Option<Edited>,
    pub error: Option<String>,
}

/// The turning setups of the design, and the one the viewport draws when it turns.
pub(super) fn turning_setups(app: &SolveApp) -> (Vec<SetupChoice>, usize) {
    let (all, at) = setups(app);
    let Ok(data) = manufacture_data(&app.session.doc) else { return (Vec::new(), 0) };
    let turns = |id: &str| data.setups.iter().any(|s| s.id == id && serde_json::to_value(s.kind).is_ok_and(|k| k == "turning"));
    let drawn = all.get(at).map(|s| s.id.clone());
    let list: Vec<SetupChoice> = all.into_iter().filter(|s| turns(&s.id)).collect();
    let at = list.iter().position(|s| Some(&s.id) == drawn.as_ref()).unwrap_or(0);
    (list, at)
}

impl TurnFaceForm {
    pub fn new(app: &SolveApp) -> TurnFaceForm {
        let (setups, setup) = turning_setups(app);
        let tools = manufacture_tools(&app.session.doc, "turn_face");
        // In an inch shop's units the starting numbers are round in inches: 0.040 a pass, 0.008 to finish, 0.080 clear.
        let inch = imperial(&super::super::units(app));
        TurnFaceForm {
            setups,
            tools,
            setup,
            tool: 0,
            step: if inch { 1.016 } else { 1.0 },
            finish_step: if inch { 0.2032 } else { 0.2 },
            leave: 0.0,
            clearance: if inch { 2.032 } else { 2.0 },
            past_centre: 0.0,
            typed_past_centre: false,
            top_speed: 0.0,
            surface_speed: 0.0,
            feed_per_rev: 0.0,
            typed_top_speed: false,
            typed_surface_speed: false,
            typed_feed: false,
            worked: Worked::new(),
            drawn_setup: None,
            editing: None,
            error: None,
        }
    }

    /// The form for changing the facing on a lathe `id`; why not, when the design has none.
    pub fn edit(app: &SolveApp, id: &str) -> Result<TurnFaceForm, String> {
        let (setup, name, tool, kind, base) = kept_operation(app, id)?;
        if kind != "turn_face" {
            return Err(format!("operation {id} is not a facing on a lathe"));
        }
        let tools = manufacture_tools(&app.session.doc, "turn_face");
        let mut form = TurnFaceForm::new(app);
        (form.setups, form.setup) = (vec![setup], 0);
        form.tool = kept_tool(&tools, tool)?;
        form.tools = tools;
        let number = |key: &str| base[key].as_f64();
        form.step = number("step").unwrap_or(form.step);
        form.finish_step = number("finish_step").unwrap_or(form.finish_step);
        form.leave = number("leave").unwrap_or(0.0);
        form.clearance = number("clearance").unwrap_or(form.clearance);
        (form.past_centre, form.typed_past_centre) = number("past_centre").map_or((0.0, false), |v| (v, true));
        (form.top_speed, form.typed_top_speed) = number("top_speed").map_or((0.0, false), |v| (v, true));
        (form.surface_speed, form.typed_surface_speed) = number("surface_speed").map_or((0.0, false), |v| (v, true));
        (form.feed_per_rev, form.typed_feed) = number("feed_per_rev").map_or((0.0, false), |v| (v, true));
        form.editing = Some(Edited { id: json!(id), title: name, base, ..Edited::default() });
        Ok(form)
    }

    /// Takes the tool called `reference`, just made with Add Tool opened from this form.
    pub(super) fn take_tool(&mut self, app: &SolveApp, reference: u32) {
        self.tools = manufacture_tools(&app.session.doc, "turn_face");
        if let Some(at) = self.tools.iter().position(|t| t.reference == reference) {
            self.tool = at;
        }
    }

    /// What is missing before a facing on a lathe can be made, if anything.
    pub fn missing(&self) -> Option<&'static str> {
        if self.setups.is_empty() {
            Some(tr("manufacture.no_turning_setup"))
        } else if self.tools.is_empty() {
            Some(tr("manufacture.no_tool_for_turn_face"))
        } else {
            None
        }
    }

    /// The `cam.op.turn_face` parameters. What was not typed is left to the command, so it follows the tool and the machine.
    pub fn params(&self) -> Value {
        let mut face = self.editing.as_ref().map_or_else(|| json!({}), |edited| edited.base.clone());
        face["step"] = json!(self.step);
        face["finish_step"] = json!(self.finish_step);
        face["leave"] = json!(self.leave);
        face["clearance"] = json!(self.clearance);
        set_or_clear(&mut face, "past_centre", self.typed_past_centre.then_some(self.past_centre));
        set_or_clear(&mut face, "top_speed", self.typed_top_speed.then_some(self.top_speed));
        set_or_clear(&mut face, "surface_speed", self.typed_surface_speed.then_some(self.surface_speed));
        set_or_clear(&mut face, "feed_per_rev", self.typed_feed.then_some(self.feed_per_rev));
        json!({
            "setup": self.setups.get(self.setup).map_or("", |s| s.id.as_str()),
            "tool": self.tools.get(self.tool).map_or(0, |t| t.reference),
            "turn_face": face,
        })
    }

    /// Works the facing out, if its parameters or the design changed, and shows what was not typed as it gives it.
    fn refresh(&mut self, app: &SolveApp) {
        let params = self.params();
        if !self.worked.refresh_beside(app, &params, {
            let params = params.clone();
            move |s| manufacture_preview(s, "cam.op.turn_face", &params)
        }) {
            return;
        }
        self.error = None;
        if let Ok(preview) = &self.worked.result {
            let number = |key: &str| preview.numbers.get(key).and_then(Value::as_f64);
            if !self.typed_top_speed {
                self.top_speed = number("top_speed").unwrap_or(self.top_speed);
            }
            if !self.typed_surface_speed {
                self.surface_speed = number("surface_speed").unwrap_or(self.surface_speed);
            }
            if !self.typed_feed {
                self.feed_per_rev = number("feed_per_rev").unwrap_or(self.feed_per_rev);
            }
            if !self.typed_past_centre {
                // Each pass ends this far past the axis, at X below 0.
                let cuts = preview.pieces.iter().filter(|(kind, ..)| matches!(kind, solidcraft_engine::cmd::Drawn::Cut));
                if let Some(end) = cuts.map(|(_, _, to)| to.x).reduce(f64::min) {
                    self.past_centre = -end;
                }
            }
        }
    }

    pub fn accept(mut self, app: &mut SolveApp) -> Option<TurnFaceForm> {
        self.refresh(app);
        if self.missing().is_some() || self.worked.result.is_err() {
            return Some(self);
        }
        let mut params = self.params();
        let made = match &self.editing {
            Some(edited) => run_edit(app, edited, json!({"id": edited.id, "tool": params["tool"], "turn_face": params["turn_face"].take()})),
            None => app.run("cam.op.turn_face", params),
        };
        match made {
            Ok(_) => None,
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    pub(super) fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<TurnFaceForm> {
        let mut tab = app.manufacture_workspace.form_tabs.get(TAB_OF).copied().unwrap_or_default();
        self.refresh(app);
        let setup_labels: Vec<&str> = self.setups.iter().map(|s| s.label.as_str()).collect();
        let tool_labels = tool_labels(&self.tools);
        let tool_labels: Vec<&str> = tool_labels.iter().map(String::as_str).collect();
        let missing = self.missing();
        let ready = missing.is_none() && self.worked.result.is_ok();
        let time = self.worked.get().map(|(_, preview)| minutes_seconds(preview.cut_minutes));
        let passes = self.worked.get().and_then(|(_, preview)| preview.numbers["passes"].as_array().map(Vec::len)).map(|n| n.to_string());
        let warnings = self.worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        let tabs = [Tab::Tool, Tab::Geometry, Tab::Passes, Tab::Linking].map(|tab| (tab, form_tabs::warned(&warnings, tab)));
        if self.drawn_setup != Some(self.setup)
            && let Some(picked) = self.setups.get(self.setup)
        {
            app.manufacture_workspace.active_setup = Some(picked.id.clone());
            self.drawn_setup = Some(self.setup);
        }
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (title, ok) = window_words(&self.editing, "cmd.cam_op_turn_face");
        let mut new_tool = false;
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_turn_face"), "cam_face", &title)
            .placed(pivot, at)
            .cards(FORM_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), None)
            .show(ctx, ready, |ui| {
                if let Some(missing) = missing {
                    ui_kit::text(ui, missing, ui_kit::Text::Note("manufacture_turn_face_missing"));
                    if self.tools.is_empty() && !self.setups.is_empty() {
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                    }
                    return;
                }
                form_tabs::page(ui, &mut tab, &tabs, |ui, tab| match tab {
                    Tab::Tool => {
                        form_tabs::group(ui, "manufacture.group_tool");
                        helped(ui, "manufacture.help_tool", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.field_tool"), "manufacture_turn_face_tool", &mut self.tool, &tool_labels)
                        });
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                        form_tabs::group(ui, "manufacture.group_speed_feed");
                        self.typed_surface_speed |=
                            form_tabs::helped_row(ui, "manufacture.tool_surface_speed", "manufacture.help_turn_surface_speed", |ui| {
                                surface_speed_field(ui, &mut self.surface_speed, units)
                            });
                        self.typed_top_speed |= helped(ui, "manufacture.help_turn_top_speed", |ui| {
                            ui_kit::row(ui, tr("manufacture.turn_top_speed"), |ui| {
                                ui_kit::number_field(ui, &mut self.top_speed, 1.0..=200_000.0, 50.0, " rev/min")
                            })
                        })
                        .changed();
                        self.typed_feed |= helped(ui, "manufacture.help_turn_feed_per_rev", |ui| {
                            ui_kit::row(ui, tr("manufacture.turning_feed_per_rev"), |ui| {
                                ui_kit::length_field(ui, &mut self.feed_per_rev, units, decimals.max(3))
                            })
                        })
                        .changed();
                    }
                    Tab::Geometry => {
                        form_tabs::group(ui, "manufacture.group_what_to_cut");
                        helped(ui, "manufacture.help_setup", |ui| match (&self.editing, setup_labels.first()) {
                            (Some(_), Some(label)) => ui_kit::value_row(ui, tr("manufacture.field_setup"), label),
                            _ => ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_turn_face_setup", &mut self.setup, &setup_labels),
                        });
                        helped(ui, "manufacture.help_turn_face_leave", |ui| {
                            ui_kit::row(ui, tr("manufacture.turn_face_leave"), |ui| ui_kit::length_field(ui, &mut self.leave, units, decimals))
                        });
                        said(ui, tr("manufacture.turn_face_note"));
                    }
                    Tab::Passes => {
                        form_tabs::group(ui, "manufacture.group_cutting");
                        helped(ui, "manufacture.help_turn_face_step", |ui| {
                            ui_kit::row(ui, tr("manufacture.turn_face_step"), |ui| ui_kit::length_field(ui, &mut self.step, units, decimals))
                        });
                        helped(ui, "manufacture.help_turn_face_finish", |ui| {
                            ui_kit::row(ui, tr("manufacture.turn_face_finish"), |ui| ui_kit::length_field(ui, &mut self.finish_step, units, decimals))
                        });
                    }
                    Tab::Linking => {
                        form_tabs::group(ui, "manufacture.group_linking");
                        helped(ui, "manufacture.help_turn_clearance", |ui| {
                            ui_kit::row(ui, tr("manufacture.turn_clearance"), |ui| ui_kit::length_field(ui, &mut self.clearance, units, decimals))
                        });
                        self.typed_past_centre |= helped(ui, "manufacture.help_turn_face_past_centre", |ui| {
                            ui_kit::row(ui, tr("manufacture.turn_face_past_centre"), |ui| {
                                ui_kit::length_field(ui, &mut self.past_centre, units, decimals)
                            })
                        })
                        .changed();
                    }
                    Tab::Heights => {}
                });
                form_tabs::below(ui, |ui| {
                    let facts: Vec<(&str, &str)> =
                        [(tr("manufacture.face_time"), time.as_deref()), (tr("manufacture.turn_face_passes"), passes.as_deref())]
                            .into_iter()
                            .filter_map(|(name, value)| value.map(|value| (name, value)))
                            .collect();
                    form_tabs::strip(ui, &mut tab, &warnings, &facts, self.worked.working());
                    for note in self.worked.get().map(|(_, preview)| preview.notes.as_slice()).unwrap_or_default() {
                        let note = super::in_units(ui, note);
                        said(ui, &note);
                    }
                    if ready {
                        ui_kit::text(ui, preview_note(&self.editing), ui_kit::Text::Note("manufacture_turn_face_preview_note"));
                    }
                    refusal(ui, self.error.as_deref().or(self.worked.trouble()));
                });
            });
        app.manufacture_workspace.form_tabs.insert(TAB_OF, tab);
        if new_tool {
            super::new_tool_for(app, super::Dialog::TurnFace(self), "turning");
            return None;
        }
        match action {
            ui_kit::Action::Ok => self.accept(app),
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}
