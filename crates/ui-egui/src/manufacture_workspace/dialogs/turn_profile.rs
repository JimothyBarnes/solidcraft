//! Rough and Finish on a lathe's form (decision 0079 of the CAM work): the outside turned to the part's profile, roughed in
//! passes along Z with stock left for the finish, or finished in one pass along it with the nose compensated. One form for
//! both: they take the same tool, setup and spindle, and Rough adds its cuts and what it leaves. It offers the turning
//! setups and the lathe's tools that cut outside, builds the parameters of `cam.op.turn_rough` or `cam.op.turn_finish` and
//! shows what they would cut before Create, as the other operations' forms do.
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

/// Rough or Finish on a lathe.
pub(crate) struct TurnProfileForm {
    /// Rough (`true`) or Finish.
    pub rough: bool,
    setups: Vec<SetupChoice>,
    tools: Vec<ToolChoice>,
    pub setup: usize,
    pub tool: usize,
    /// Rough's depth of cut a side, and what it leaves on the diameters (a radius) and the faces, mm.
    pub depth: f64,
    pub leave_x: f64,
    pub leave_z: f64,
    /// Whether Rough's last pass follows the profile.
    pub profile_pass: bool,
    /// The pull-off at 45° and the clearance, mm.
    pub pull_off: f64,
    pub clearance: f64,
    /// Where to stop toward the chuck, a Z: the part's back until typed.
    pub stop_z: f64,
    pub typed_stop: bool,
    /// The top speed, rev/min, the surface speed, m/min, and the feed a revolution, mm: as the operation works them out until
    /// typed.
    pub top_speed: f64,
    pub surface_speed: f64,
    pub feed_per_rev: f64,
    pub typed_top_speed: bool,
    pub typed_surface_speed: bool,
    pub typed_feed: bool,
    /// What these parameters would cut, drawn on the model.
    pub(super) worked: Worked<OperationPreview>,
    drawn_setup: Option<usize>,
    editing: Option<Edited>,
    pub error: Option<String>,
}

impl TurnProfileForm {
    /// The command's word for its kind, and the parameters' key.
    fn kind(&self) -> &'static str {
        if self.rough { "turn_rough" } else { "turn_finish" }
    }

    fn command(&self) -> &'static str {
        if self.rough { "cam.op.turn_rough" } else { "cam.op.turn_finish" }
    }

    pub fn new(app: &SolveApp, rough: bool) -> TurnProfileForm {
        let (setups, setup) = turning_setups(app);
        let tools = manufacture_tools(&app.session.doc, if rough { "turn_rough" } else { "turn_finish" });
        // In an inch shop's units the starting numbers are round in inches: 0.080 a cut, 0.008 and 0.004 left, 0.020 off.
        let inch = imperial(&super::super::units(app));
        let round = |mm: f64, inches: f64| if inch { inches * 25.4 } else { mm };
        TurnProfileForm {
            rough,
            setups,
            tools,
            setup,
            tool: 0,
            depth: round(2.0, 0.08),
            leave_x: round(0.2, 0.008),
            leave_z: round(0.1, 0.004),
            profile_pass: true,
            pull_off: round(0.5, 0.02),
            clearance: round(2.0, 0.08),
            stop_z: 0.0,
            typed_stop: false,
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

    /// The form for changing the roughing or finish on a lathe `id`; why not, when the design has none.
    pub fn edit(app: &SolveApp, id: &str) -> Result<TurnProfileForm, String> {
        let (setup, name, tool, kind, base) = kept_operation(app, id)?;
        let rough = match kind.as_str() {
            "turn_rough" => true,
            "turn_finish" => false,
            _ => return Err(format!("operation {id} is not a roughing or a finish on a lathe")),
        };
        let mut form = TurnProfileForm::new(app, rough);
        let tools = manufacture_tools(&app.session.doc, form.kind());
        (form.setups, form.setup) = (vec![setup], 0);
        form.tool = kept_tool(&tools, tool)?;
        form.tools = tools;
        let number = |key: &str| base[key].as_f64();
        form.depth = number("depth").unwrap_or(form.depth);
        form.leave_x = number("leave_x").unwrap_or(form.leave_x);
        form.leave_z = number("leave_z").unwrap_or(form.leave_z);
        form.pull_off = number("pull_off").unwrap_or(form.pull_off);
        form.clearance = number("clearance").unwrap_or(form.clearance);
        form.profile_pass = base["profile_pass"].as_bool().unwrap_or(true);
        (form.stop_z, form.typed_stop) = number("stop_z").map_or((0.0, false), |v| (v, true));
        (form.top_speed, form.typed_top_speed) = number("top_speed").map_or((0.0, false), |v| (v, true));
        (form.surface_speed, form.typed_surface_speed) = number("surface_speed").map_or((0.0, false), |v| (v, true));
        (form.feed_per_rev, form.typed_feed) = number("feed_per_rev").map_or((0.0, false), |v| (v, true));
        form.editing = Some(Edited { id: json!(id), title: name, base, ..Edited::default() });
        Ok(form)
    }

    /// Takes the tool called `reference`, just made with Add Tool opened from this form.
    pub(super) fn take_tool(&mut self, app: &SolveApp, reference: u32) {
        self.tools = manufacture_tools(&app.session.doc, self.kind());
        if let Some(at) = self.tools.iter().position(|t| t.reference == reference) {
            self.tool = at;
        }
    }

    /// What is missing before it can be made, if anything.
    pub fn missing(&self) -> Option<&'static str> {
        if self.setups.is_empty() {
            Some(tr("manufacture.no_turning_setup"))
        } else if self.tools.is_empty() {
            Some(tr("manufacture.no_tool_for_turn_face"))
        } else {
            None
        }
    }

    /// The command's parameters. What was not typed is left to the command, so it follows the tool, the machine and the part.
    pub fn params(&self) -> Value {
        let mut own = self.editing.as_ref().map_or_else(|| json!({}), |edited| edited.base.clone());
        if self.rough {
            own["depth"] = json!(self.depth);
            own["leave_x"] = json!(self.leave_x);
            own["leave_z"] = json!(self.leave_z);
            own["profile_pass"] = json!(self.profile_pass);
        }
        own["pull_off"] = json!(self.pull_off);
        own["clearance"] = json!(self.clearance);
        set_or_clear(&mut own, "stop_z", self.typed_stop.then_some(self.stop_z));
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

    /// Works it out, if its parameters or the design changed, and shows what was not typed as it gives it.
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
            if !self.typed_stop {
                // The part's back, where it stops unless told.
                self.stop_z = preview.placement.model.min.z;
            }
        }
    }

    pub fn accept(mut self, app: &mut SolveApp) -> Option<TurnProfileForm> {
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

    pub(super) fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<TurnProfileForm> {
        let tab_of = self.kind();
        let mut tab = app.manufacture_workspace.form_tabs.get(tab_of).copied().unwrap_or_default();
        self.refresh(app);
        let setup_labels: Vec<&str> = self.setups.iter().map(|s| s.label.as_str()).collect();
        let tool_labels = tool_labels(&self.tools);
        let tool_labels: Vec<&str> = tool_labels.iter().map(String::as_str).collect();
        let missing = self.missing();
        let ready = missing.is_none() && self.worked.result.is_ok();
        let time = self.worked.get().map(|(_, preview)| minutes_seconds(preview.cut_minutes));
        let passes = self.worked.get().and_then(|(_, preview)| preview.numbers["passes"].as_array().map(Vec::len)).map(|n| n.to_string());
        let finish = self.worked.get().and_then(|(_, preview)| preview.numbers["roughness"].as_f64()).map(|rt| format!("{rt:.1} µm Rt"));
        let warnings = self.worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        let tabs = [Tab::Tool, Tab::Geometry, Tab::Passes, Tab::Linking].map(|tab| (tab, form_tabs::warned(&warnings, tab)));
        if self.drawn_setup != Some(self.setup)
            && let Some(picked) = self.setups.get(self.setup)
        {
            app.manufacture_workspace.active_setup = Some(picked.id.clone());
            self.drawn_setup = Some(self.setup);
        }
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (title, ok) = window_words(&self.editing, if self.rough { "cmd.cam_op_turn_rough" } else { "cmd.cam_op_turn_finish" });
        let mut new_tool = false;
        let rough = self.rough;
        let id = if rough { "sc_manufacture_turn_rough" } else { "sc_manufacture_turn_finish" };
        let (closed, action) = ui_kit::Window::new(egui::Id::unique(id), "cam_contour", &title)
            .placed(pivot, at)
            .cards(FORM_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), None)
            .show(ctx, ready, |ui| {
                if let Some(missing) = missing {
                    ui_kit::text(ui, missing, ui_kit::Text::Note("manufacture_turn_profile_missing"));
                    if self.tools.is_empty() && !self.setups.is_empty() {
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                    }
                    return;
                }
                form_tabs::page(ui, &mut tab, &tabs, |ui, tab| match tab {
                    Tab::Tool => {
                        form_tabs::group(ui, "manufacture.group_tool");
                        helped(ui, "manufacture.help_tool", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.field_tool"), "manufacture_turn_profile_tool", &mut self.tool, &tool_labels)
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
                            _ => ui_kit::choice_row(
                                ui,
                                tr("manufacture.field_setup"),
                                "manufacture_turn_profile_setup",
                                &mut self.setup,
                                &setup_labels,
                            ),
                        });
                        self.typed_stop |= helped(ui, "manufacture.help_turn_stop_z", |ui| {
                            ui_kit::row(ui, tr("manufacture.turn_stop_z"), |ui| ui_kit::length_field(ui, &mut self.stop_z, units, decimals))
                        })
                        .changed();
                        if rough {
                            form_tabs::group(ui, "manufacture.group_stock_to_leave");
                            helped(ui, "manufacture.help_turn_leave_x", |ui| {
                                ui_kit::row(ui, tr("manufacture.turn_leave_x"), |ui| ui_kit::length_field(ui, &mut self.leave_x, units, decimals))
                            });
                            helped(ui, "manufacture.help_turn_leave_z", |ui| {
                                ui_kit::row(ui, tr("manufacture.turn_leave_z"), |ui| ui_kit::length_field(ui, &mut self.leave_z, units, decimals))
                            });
                        }
                        said(ui, tr(if rough { "manufacture.turn_rough_note" } else { "manufacture.turn_finish_note" }));
                    }
                    Tab::Passes => {
                        form_tabs::group(ui, "manufacture.group_cutting");
                        if rough {
                            helped(ui, "manufacture.help_turn_rough_depth", |ui| {
                                ui_kit::row(ui, tr("manufacture.turn_rough_depth"), |ui| ui_kit::length_field(ui, &mut self.depth, units, decimals))
                            });
                            let along = ui_kit::checkbox(ui, tr("manufacture.turn_profile_pass"), &mut self.profile_pass);
                            ui_kit::BackingTooltipExt::backing_on_hover_text(along, tr("manufacture.help_turn_profile_pass"));
                        } else {
                            said(ui, tr("manufacture.turn_finish_note"));
                        }
                    }
                    Tab::Linking => {
                        form_tabs::group(ui, "manufacture.group_linking");
                        helped(ui, "manufacture.help_turn_clearance", |ui| {
                            ui_kit::row(ui, tr("manufacture.turn_clearance"), |ui| ui_kit::length_field(ui, &mut self.clearance, units, decimals))
                        });
                        helped(ui, "manufacture.help_turn_pull_off", |ui| {
                            ui_kit::row(ui, tr("manufacture.turn_pull_off"), |ui| ui_kit::length_field(ui, &mut self.pull_off, units, decimals))
                        });
                    }
                    Tab::Heights => {}
                });
                form_tabs::below(ui, |ui| {
                    let facts: Vec<(&str, &str)> = [
                        (tr("manufacture.face_time"), time.as_deref()),
                        (tr("manufacture.turn_face_passes"), passes.as_deref()),
                        (tr("manufacture.turn_roughness"), finish.as_deref()),
                    ]
                    .into_iter()
                    .filter_map(|(name, value)| value.map(|value| (name, value)))
                    .collect();
                    form_tabs::strip(ui, &mut tab, &warnings, &facts, self.worked.working());
                    for note in self.worked.get().map(|(_, preview)| preview.notes.as_slice()).unwrap_or_default() {
                        let note = super::in_units(ui, note);
                        said(ui, &note);
                    }
                    if ready {
                        ui_kit::text(ui, preview_note(&self.editing), ui_kit::Text::Note("manufacture_turn_profile_preview_note"));
                    }
                    refusal(ui, self.error.as_deref().or(self.worked.trouble()));
                });
            });
        app.manufacture_workspace.form_tabs.insert(tab_of, tab);
        if new_tool {
            super::new_tool_for(app, super::Dialog::TurnProfile(self), "turning");
            return None;
        }
        match action {
            ui_kit::Action::Ok => self.accept(app),
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}
