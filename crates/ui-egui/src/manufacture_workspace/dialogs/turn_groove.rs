//! Groove and Part-off on a lathe's form (decision 0081 of the CAM work): the part's rectangular grooves cut in plunges with a
//! grooving blade, or the part parted off the bar at its back. One form for both: they take the same blade, setup and
//! spindle; Groove adds its peck and dwell, Part-off where it stops, where it slows and its chamfer. It builds the parameters
//! of `cam.op.turn_groove` or `cam.op.turn_part_off` and shows what they would cut before Create.
use serde_json::{Value, json};
use solidcraft_engine::cmd::{OperationPreview, ToolChoice, manufacture_preview, manufacture_tools};
use solidcraft_ui_text::tr;

use super::form_tabs::{self, FORM_CARDS, Tab, helped, said};
use super::turn_face::turning_setups;
use super::{
    Edited, SetupChoice, Worked, imperial, kept_operation, kept_tool, minutes_seconds, preview_note, refusal, run_edit, set_or_clear,
    surface_speed_field, tool_labels, window_words,
};
use crate::SolveApp;
use crate::ui_kit;

/// Groove or Part-off on a lathe.
pub(crate) struct TurnGrooveForm {
    /// Part-off (`true`) or Groove.
    pub part_off: bool,
    setups: Vec<SetupChoice>,
    tools: Vec<ToolChoice>,
    pub setup: usize,
    pub tool: usize,
    /// Groove's peck (0: none), mm, and dwell at the floor, s.
    pub peck: f64,
    pub dwell: f64,
    /// Part-off: whether it stops short of the centre and by how much, where it slows and to what share of its feed, and its
    /// chamfer of the back edge (0: none), mm.
    pub stop_short: bool,
    pub short_by: f64,
    pub slow_from: f64,
    pub slow_feed: f64,
    pub chamfer: f64,
    pub clearance: f64,
    pub top_speed: f64,
    pub surface_speed: f64,
    pub feed_per_rev: f64,
    pub typed_top_speed: bool,
    pub typed_surface_speed: bool,
    pub typed_feed: bool,
    pub(super) worked: Worked<OperationPreview>,
    drawn_setup: Option<usize>,
    editing: Option<Edited>,
    pub error: Option<String>,
}

impl TurnGrooveForm {
    fn kind(&self) -> &'static str {
        if self.part_off { "turn_part_off" } else { "turn_groove" }
    }

    fn command(&self) -> &'static str {
        if self.part_off { "cam.op.turn_part_off" } else { "cam.op.turn_groove" }
    }

    pub fn new(app: &SolveApp, part_off: bool) -> TurnGrooveForm {
        let (setups, setup) = turning_setups(app);
        let tools = manufacture_tools(&app.session.doc, if part_off { "turn_part_off" } else { "turn_groove" });
        // In an inch shop's units the starting numbers are round in inches.
        let inch = imperial(&super::super::units(app));
        let round = |mm: f64, inches: f64| if inch { inches * 25.4 } else { mm };
        TurnGrooveForm {
            part_off,
            setups,
            tools,
            setup,
            tool: 0,
            peck: 0.0,
            dwell: 0.0,
            stop_short: false,
            short_by: round(0.5, 0.02),
            slow_from: round(2.0, 0.08),
            slow_feed: 0.5,
            chamfer: 0.0,
            clearance: round(2.0, 0.08),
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

    /// The form for changing the groove or part-off on a lathe `id`; why not, when the design has none.
    pub fn edit(app: &SolveApp, id: &str) -> Result<TurnGrooveForm, String> {
        let (setup, name, tool, kind, base) = kept_operation(app, id)?;
        let part_off = match kind.as_str() {
            "turn_part_off" => true,
            "turn_groove" => false,
            _ => return Err(format!("operation {id} is not a groove or a part-off on a lathe")),
        };
        let mut form = TurnGrooveForm::new(app, part_off);
        let tools = manufacture_tools(&app.session.doc, form.kind());
        (form.setups, form.setup) = (vec![setup], 0);
        form.tool = kept_tool(&tools, tool)?;
        form.tools = tools;
        let number = |key: &str| base[key].as_f64();
        form.peck = number("peck").unwrap_or(0.0);
        form.dwell = number("dwell").unwrap_or(0.0);
        (form.short_by, form.stop_short) = number("stop_short").map_or((form.short_by, false), |v| (v, true));
        form.slow_from = number("slow_from").unwrap_or(form.slow_from);
        form.slow_feed = number("slow_feed").unwrap_or(form.slow_feed);
        form.chamfer = number("chamfer").unwrap_or(0.0);
        form.clearance = number("clearance").unwrap_or(form.clearance);
        (form.top_speed, form.typed_top_speed) = number("top_speed").map_or((0.0, false), |v| (v, true));
        (form.surface_speed, form.typed_surface_speed) = number("surface_speed").map_or((0.0, false), |v| (v, true));
        (form.feed_per_rev, form.typed_feed) = number("feed_per_rev").map_or((0.0, false), |v| (v, true));
        form.editing = Some(Edited { id: json!(id), title: name, base, ..Edited::default() });
        Ok(form)
    }

    pub(super) fn take_tool(&mut self, app: &SolveApp, reference: u32) {
        self.tools = manufacture_tools(&app.session.doc, self.kind());
        if let Some(at) = self.tools.iter().position(|t| t.reference == reference) {
            self.tool = at;
        }
    }

    pub fn missing(&self) -> Option<&'static str> {
        if self.setups.is_empty() {
            Some(tr("manufacture.no_turning_setup"))
        } else if self.tools.is_empty() {
            Some(tr("manufacture.no_blade"))
        } else {
            None
        }
    }

    pub fn params(&self) -> Value {
        let mut own = self.editing.as_ref().map_or_else(|| json!({}), |edited| edited.base.clone());
        if self.part_off {
            set_or_clear(&mut own, "stop_short", self.stop_short.then_some(self.short_by));
            own["slow_from"] = json!(self.slow_from);
            own["slow_feed"] = json!(self.slow_feed);
            set_or_clear(&mut own, "chamfer", (self.chamfer > 0.0).then_some(self.chamfer));
        } else {
            set_or_clear(&mut own, "peck", (self.peck > 0.0).then_some(self.peck));
            set_or_clear(&mut own, "dwell", (self.dwell > 0.0).then_some(self.dwell));
        }
        own["clearance"] = json!(self.clearance);
        set_or_clear(&mut own, "top_speed", self.typed_top_speed.then_some(self.top_speed));
        set_or_clear(&mut own, "surface_speed", self.typed_surface_speed.then_some(self.surface_speed));
        set_or_clear(&mut own, "feed_per_rev", self.typed_feed.then_some(self.feed_per_rev));
        let mut params = json!({
            "setup": self.setups.get(self.setup).map_or("", |s| s.id.as_str()),
            "tool": self.tools.get(self.tool).map_or(0, |t| t.reference),
        });
        params[self.kind()] = own;
        params
    }

    fn refresh(&mut self, app: &SolveApp) {
        let params = self.params();
        let command = self.command();
        if !self.worked.refresh_beside(app, &params, {
            let params = params.clone();
            move |s| manufacture_preview(s, command, &params)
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
        }
    }

    pub fn accept(mut self, app: &mut SolveApp) -> Option<TurnGrooveForm> {
        self.refresh(app);
        if self.missing().is_some() || self.worked.result.is_err() {
            return Some(self);
        }
        let mut params = self.params();
        let kind = self.kind();
        let made = match &self.editing {
            Some(edited) => {
                let mut request = json!({"id": edited.id, "tool": params["tool"]});
                request[kind] = params[kind].take();
                run_edit(app, edited, request)
            }
            None => app.run(self.command(), params),
        };
        match made {
            Ok(_) => None,
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    pub(super) fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<TurnGrooveForm> {
        let tab_of = self.kind();
        let mut tab = app.manufacture_workspace.form_tabs.get(tab_of).copied().unwrap_or_default();
        self.refresh(app);
        let setup_labels: Vec<&str> = self.setups.iter().map(|s| s.label.as_str()).collect();
        let tool_labels = tool_labels(&self.tools);
        let tool_labels: Vec<&str> = tool_labels.iter().map(String::as_str).collect();
        let missing = self.missing();
        let ready = missing.is_none() && self.worked.result.is_ok();
        let time = self.worked.get().map(|(_, preview)| minutes_seconds(preview.cut_minutes));
        let plunges = self.worked.get().and_then(|(_, preview)| preview.numbers["plunges"].as_array().map(Vec::len)).map(|n| n.to_string());
        let warnings = self.worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        let tabs = [Tab::Tool, Tab::Geometry, Tab::Passes, Tab::Linking].map(|tab| (tab, form_tabs::warned(&warnings, tab)));
        if self.drawn_setup != Some(self.setup)
            && let Some(picked) = self.setups.get(self.setup)
        {
            app.manufacture_workspace.active_setup = Some(picked.id.clone());
            self.drawn_setup = Some(self.setup);
        }
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let part_off = self.part_off;
        let (title, ok) = window_words(&self.editing, if part_off { "cmd.cam_op_turn_part_off" } else { "cmd.cam_op_turn_groove" });
        let mut new_tool = false;
        let id = if part_off { "sc_manufacture_turn_part_off" } else { "sc_manufacture_turn_groove" };
        let (closed, action) = ui_kit::Window::new(egui::Id::unique(id), "cam_slot", &title)
            .placed(pivot, at)
            .cards(FORM_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), None)
            .show(ctx, ready, |ui| {
                if let Some(missing) = missing {
                    ui_kit::text(ui, missing, ui_kit::Text::Note("manufacture_turn_groove_missing"));
                    if self.tools.is_empty() && !self.setups.is_empty() {
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                    }
                    return;
                }
                form_tabs::page(ui, &mut tab, &tabs, |ui, tab| match tab {
                    Tab::Tool => {
                        form_tabs::group(ui, "manufacture.group_tool");
                        helped(ui, "manufacture.help_tool", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.field_tool"), "manufacture_turn_groove_tool", &mut self.tool, &tool_labels)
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
                            _ => {
                                ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_turn_groove_setup", &mut self.setup, &setup_labels)
                            }
                        });
                        if part_off {
                            helped(ui, "manufacture.help_part_off_chamfer", |ui| {
                                ui_kit::row(ui, tr("manufacture.part_off_chamfer"), |ui| ui_kit::length_field(ui, &mut self.chamfer, units, decimals))
                            });
                        }
                        said(ui, tr(if part_off { "manufacture.part_off_note" } else { "manufacture.turn_groove_note" }));
                    }
                    Tab::Passes => {
                        form_tabs::group(ui, "manufacture.group_cutting");
                        if part_off {
                            let short = ui_kit::checkbox(ui, tr("manufacture.part_off_stop_short"), &mut self.stop_short);
                            ui_kit::BackingTooltipExt::backing_on_hover_text(short, tr("manufacture.help_part_off_stop_short"));
                            if self.stop_short {
                                ui_kit::row(ui, tr("manufacture.part_off_short_by"), |ui| {
                                    ui_kit::length_field(ui, &mut self.short_by, units, decimals)
                                });
                            }
                            helped(ui, "manufacture.help_part_off_slow", |ui| {
                                ui_kit::row(ui, tr("manufacture.part_off_slow_from"), |ui| {
                                    ui_kit::length_field(ui, &mut self.slow_from, units, decimals)
                                })
                            });
                            ui_kit::row(ui, tr("manufacture.part_off_slow_feed"), |ui| {
                                ui_kit::number_field(ui, &mut self.slow_feed, 0.01..=1.0, 0.05, "")
                            });
                        } else {
                            helped(ui, "manufacture.help_groove_peck", |ui| {
                                ui_kit::row(ui, tr("manufacture.groove_peck"), |ui| ui_kit::length_field(ui, &mut self.peck, units, decimals))
                            });
                            helped(ui, "manufacture.help_groove_dwell", |ui| {
                                ui_kit::row(ui, tr("manufacture.groove_dwell"), |ui| ui_kit::number_field(ui, &mut self.dwell, 0.0..=60.0, 0.1, " s"))
                            });
                        }
                    }
                    Tab::Linking => {
                        form_tabs::group(ui, "manufacture.group_linking");
                        helped(ui, "manufacture.help_turn_clearance", |ui| {
                            ui_kit::row(ui, tr("manufacture.turn_clearance"), |ui| ui_kit::length_field(ui, &mut self.clearance, units, decimals))
                        });
                    }
                    Tab::Heights => {}
                });
                form_tabs::below(ui, |ui| {
                    let facts: Vec<(&str, &str)> =
                        [(tr("manufacture.face_time"), time.as_deref()), (tr("manufacture.groove_plunges"), plunges.as_deref())]
                            .into_iter()
                            .filter_map(|(name, value)| value.map(|value| (name, value)))
                            .collect();
                    form_tabs::strip(ui, &mut tab, &warnings, &facts, self.worked.working());
                    for note in self.worked.get().map(|(_, preview)| preview.notes.as_slice()).unwrap_or_default() {
                        let note = super::in_units(ui, note);
                        said(ui, &note);
                    }
                    if ready {
                        ui_kit::text(ui, preview_note(&self.editing), ui_kit::Text::Note("manufacture_turn_groove_preview_note"));
                    }
                    refusal(ui, self.error.as_deref().or(self.worked.trouble()));
                });
            });
        app.manufacture_workspace.form_tabs.insert(tab_of, tab);
        if new_tool {
            super::new_tool_for(app, super::Dialog::TurnGroove(self), "turning");
            return None;
        }
        match action {
            ui_kit::Action::Ok => self.accept(app),
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}
