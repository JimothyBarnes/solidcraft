//! Thread on a lathe's form (decision 0082 of the CAM work): an outside V thread cut with a thread insert in passes
//! synchronised to the spindle. The thread is one of the model's (a Thread feature on the setup's bodies, on the spindle's
//! axis) or typed; then how it is cut: the passes, the infeed, the run-in and pull-out. It builds the parameters of
//! `cam.op.turn_thread` and shows what they would cut before Create: the minor diameter, the passes, the time.
use serde_json::{Value, json};
use solidcraft_engine::cmd::{OperationPreview, ToolChoice, TurnedThread, manufacture_preview, manufacture_tools, manufacture_turn_threads};
use solidcraft_engine::doc::display_units::format_length;
use solidcraft_ui_text::tr;

use super::form_tabs::{self, FORM_CARDS, Tab, helped, said};
use super::turn_face::turning_setups;
use super::{
    Edited, SetupChoice, Worked, imperial, kept_operation, kept_tool, minutes_seconds, preview_note, refusal, run_edit, set_or_clear,
    surface_speed_field, tool_labels, window_words,
};
use crate::SolveApp;
use crate::ui_kit;

const HANDS: [&str; 2] = ["manufacture.thread_hand_right", "manufacture.thread_hand_left"];
const INFEEDS: [(&str, &str); 2] = [("flank", "manufacture.thread_infeed_flank"), ("radial", "manufacture.thread_infeed_radial")];
const RUN_IN: f64 = 4.0;
const PULL_OUT: f64 = 1.0;

/// Thread on a lathe.
pub(crate) struct TurnThreadForm {
    setups: Vec<SetupChoice>,
    tools: Vec<ToolChoice>,
    threads: Vec<TurnedThread>,
    pub setup: usize,
    pub tool: usize,
    /// Which of the model's threads; one past them: typed.
    pub thread: usize,
    /// The typed thread: major diameter and pitch, mm; where it starts and ends along Z; its hand; its starts.
    pub major: f64,
    pub pitch: f64,
    pub z_start: f64,
    pub z_end: f64,
    pub hand: usize,
    pub starts: u32,
    /// Passes (0: by the pitch), spring passes, the infeed.
    pub passes: u32,
    pub spring_passes: u32,
    pub infeed: usize,
    /// The run-in and the pull-out, leads; the clearance, mm.
    pub run_in: f64,
    pub pull_out: f64,
    pub clearance: f64,
    pub top_speed: f64,
    pub surface_speed: f64,
    pub typed_top_speed: bool,
    pub typed_surface_speed: bool,
    /// Whether the passes were typed: until then the form shows the number the pitch gives.
    pub typed_passes: bool,
    pub(super) worked: Worked<OperationPreview>,
    drawn_setup: Option<usize>,
    threads_of: Option<usize>,
    editing: Option<Edited>,
    pub error: Option<String>,
}

impl TurnThreadForm {
    pub fn new(app: &SolveApp) -> TurnThreadForm {
        let (setups, setup) = turning_setups(app);
        let tools = manufacture_tools(&app.session.doc, "turn_thread");
        let inch = imperial(&super::super::units(app));
        let round = |mm: f64, inches: f64| if inch { inches * 25.4 } else { mm };
        let mut form = TurnThreadForm {
            setups,
            tools,
            threads: Vec::new(),
            setup,
            tool: 0,
            thread: 0,
            major: round(10.0, 0.5),
            pitch: round(1.5, 1.0 / 13.0),
            z_start: 0.0,
            z_end: round(-15.0, -0.75),
            hand: 0,
            starts: 1,
            passes: 0,
            spring_passes: 0,
            infeed: 0,
            run_in: RUN_IN,
            pull_out: PULL_OUT,
            clearance: round(2.0, 0.08),
            top_speed: 0.0,
            surface_speed: 0.0,
            typed_top_speed: false,
            typed_surface_speed: false,
            typed_passes: false,
            worked: Worked::new(),
            drawn_setup: None,
            threads_of: None,
            editing: None,
            error: None,
        };
        form.read_threads(app);
        form
    }

    /// The model's threads for the setup picked, read again when it changes.
    fn read_threads(&mut self, app: &SolveApp) {
        if self.threads_of == Some(self.setup) {
            return;
        }
        self.threads = self.setups.get(self.setup).map(|s| manufacture_turn_threads(&app.session, &s.id)).unwrap_or_default();
        self.thread = self.thread.min(self.threads.len());
        self.threads_of = Some(self.setup);
    }

    /// The form for changing the thread on a lathe `id`; why not, when the design has none.
    pub fn edit(app: &SolveApp, id: &str) -> Result<TurnThreadForm, String> {
        let (setup, name, tool, kind, base) = kept_operation(app, id)?;
        if kind != "turn_thread" {
            return Err(format!("operation {id} is not a thread on a lathe"));
        }
        let mut form = TurnThreadForm::new(app);
        let tools = manufacture_tools(&app.session.doc, "turn_thread");
        (form.setups, form.setup, form.threads_of) = (vec![setup], 0, None);
        form.tool = kept_tool(&tools, tool)?;
        form.tools = tools;
        form.read_threads(app);
        let number = |key: &str| base[key].as_f64();
        let whole = |key: &str| base[key].as_u64().and_then(|n| u32::try_from(n).ok());
        form.thread = match base["feature"].as_u64() {
            Some(feature) => form.threads.iter().position(|t| t.feature == feature).unwrap_or(form.threads.len()),
            None if base["major"].is_number() => form.threads.len(),
            None => 0,
        };
        form.major = number("major").unwrap_or(form.major);
        form.pitch = number("pitch").unwrap_or(form.pitch);
        form.z_start = number("z_start").unwrap_or(form.z_start);
        form.z_end = number("z_end").unwrap_or(form.z_end);
        form.hand = usize::from(base["left_hand"].as_bool().unwrap_or(false));
        form.starts = whole("starts").unwrap_or(1);
        (form.passes, form.typed_passes) = whole("passes").map_or((0, false), |n| (n, true));
        form.spring_passes = whole("spring_passes").unwrap_or(0);
        form.infeed = INFEEDS.iter().position(|i| Some(i.0) == base["infeed"].as_str()).unwrap_or(0);
        form.run_in = number("run_in").unwrap_or(RUN_IN);
        form.pull_out = number("pull_out").unwrap_or(PULL_OUT);
        form.clearance = number("clearance").unwrap_or(form.clearance);
        (form.top_speed, form.typed_top_speed) = number("top_speed").map_or((0.0, false), |v| (v, true));
        (form.surface_speed, form.typed_surface_speed) = number("surface_speed").map_or((0.0, false), |v| (v, true));
        form.editing = Some(Edited { id: json!(id), title: name, base, ..Edited::default() });
        Ok(form)
    }

    pub(super) fn take_tool(&mut self, app: &SolveApp, reference: u32) {
        self.tools = manufacture_tools(&app.session.doc, "turn_thread");
        if let Some(at) = self.tools.iter().position(|t| t.reference == reference) {
            self.tool = at;
        }
    }

    fn typed(&self) -> bool {
        self.thread >= self.threads.len()
    }

    pub fn missing(&self) -> Option<&'static str> {
        if self.setups.is_empty() {
            Some(tr("manufacture.no_turning_setup"))
        } else if self.tools.is_empty() {
            Some(tr("manufacture.no_thread_insert"))
        } else {
            None
        }
    }

    pub fn params(&self) -> Value {
        let mut own = self.editing.as_ref().map_or_else(|| json!({}), |edited| edited.base.clone());
        let typed = self.typed();
        let set = |own: &mut Value, key: &str, value: Option<Value>| match value {
            Some(value) => own[key] = value,
            None => {
                if let Some(o) = own.as_object_mut() {
                    o.remove(key);
                }
            }
        };
        set(&mut own, "feature", self.threads.get(self.thread).filter(|_| !typed).map(|t| json!(t.feature)));
        for (key, value) in [("major", self.major), ("pitch", self.pitch), ("z_start", self.z_start), ("z_end", self.z_end)] {
            set_or_clear(&mut own, key, typed.then_some(value));
        }
        set(&mut own, "left_hand", (typed && self.hand == 1).then_some(json!(true)));
        set(&mut own, "starts", (typed && self.starts > 1).then_some(json!(self.starts)));
        set(&mut own, "passes", (self.typed_passes && self.passes > 0).then_some(json!(self.passes)));
        set(&mut own, "spring_passes", (self.spring_passes > 0).then_some(json!(self.spring_passes)));
        set(&mut own, "infeed", (self.infeed == 1).then_some(json!("radial")));
        own["run_in"] = json!(self.run_in);
        own["pull_out"] = json!(self.pull_out);
        own["clearance"] = json!(self.clearance);
        set_or_clear(&mut own, "top_speed", self.typed_top_speed.then_some(self.top_speed));
        set_or_clear(&mut own, "surface_speed", self.typed_surface_speed.then_some(self.surface_speed));
        json!({
            "setup": self.setups.get(self.setup).map_or("", |s| s.id.as_str()),
            "tool": self.tools.get(self.tool).map_or(0, |t| t.reference),
            "turn_thread": own,
        })
    }

    fn refresh(&mut self, app: &SolveApp) {
        self.read_threads(app);
        let params = self.params();
        if !self.worked.refresh_beside(app, &params, {
            let params = params.clone();
            move |s| manufacture_preview(s, "cam.op.turn_thread", &params)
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
            // The passes the pitch gives, its spring passes left out.
            if !self.typed_passes
                && let Some(depths) = preview.numbers.get("depths").and_then(Value::as_array)
            {
                let main = depths.len().saturating_sub(self.spring_passes as usize);
                self.passes = u32::try_from(main).unwrap_or(self.passes);
            }
        }
    }

    pub fn accept(mut self, app: &mut SolveApp) -> Option<TurnThreadForm> {
        self.refresh(app);
        if self.missing().is_some() || self.worked.result.is_err() {
            return Some(self);
        }
        let mut params = self.params();
        let made = match &self.editing {
            Some(edited) => {
                let request = json!({"id": edited.id, "tool": params["tool"], "turn_thread": params["turn_thread"].take()});
                run_edit(app, edited, request)
            }
            None => app.run("cam.op.turn_thread", params),
        };
        match made {
            Ok(_) => None,
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    pub(super) fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<TurnThreadForm> {
        let mut tab = app.manufacture_workspace.form_tabs.get("turn_thread").copied().unwrap_or_default();
        self.refresh(app);
        let setup_labels: Vec<&str> = self.setups.iter().map(|s| s.label.as_str()).collect();
        let tool_labels = tool_labels(&self.tools);
        let tool_labels: Vec<&str> = tool_labels.iter().map(String::as_str).collect();
        let span = |z: f64| format_length(z, units, decimals);
        let thread_names: Vec<String> =
            self.threads.iter().map(|t| format!("{} (Z {} to {})", t.designation, span(t.span.0), span(t.span.1))).collect();
        let mut thread_labels: Vec<&str> = thread_names.iter().map(String::as_str).collect();
        thread_labels.push(tr("manufacture.thread_typed"));
        let hands: Vec<&str> = HANDS.iter().map(|k| tr(*k)).collect();
        let infeeds: Vec<&str> = INFEEDS.iter().map(|(_, k)| tr(*k)).collect();
        let missing = self.missing();
        let ready = missing.is_none() && self.worked.result.is_ok();
        let time = self.worked.get().map(|(_, preview)| minutes_seconds(preview.cut_minutes));
        let numbers = self.worked.get().map(|(_, preview)| preview.numbers.clone());
        let passes = numbers.as_ref().and_then(|n| n["depths"].as_array().map(Vec::len)).map(|n| n.to_string());
        let minor = numbers.as_ref().and_then(|n| n["minor"].as_f64()).map(|m| format_length(m, units, decimals.max(3)));
        let warnings = self.worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        let tabs = [Tab::Tool, Tab::Geometry, Tab::Passes, Tab::Linking].map(|tab| (tab, form_tabs::warned(&warnings, tab)));
        if self.drawn_setup != Some(self.setup)
            && let Some(picked) = self.setups.get(self.setup)
        {
            app.manufacture_workspace.active_setup = Some(picked.id.clone());
            self.drawn_setup = Some(self.setup);
            self.threads_of = None;
        }
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (title, ok) = window_words(&self.editing, "cmd.cam_op_turn_thread");
        let mut new_tool = false;
        let typed = self.typed();
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_turn_thread"), "cam_thread", &title)
            .placed(pivot, at)
            .cards(FORM_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), None)
            .show(ctx, ready, |ui| {
                if let Some(missing) = missing {
                    ui_kit::text(ui, missing, ui_kit::Text::Note("manufacture_turn_thread_missing"));
                    if self.tools.is_empty() && !self.setups.is_empty() {
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                    }
                    return;
                }
                form_tabs::page(ui, &mut tab, &tabs, |ui, tab| match tab {
                    Tab::Tool => {
                        form_tabs::group(ui, "manufacture.group_tool");
                        helped(ui, "manufacture.help_tool", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.field_tool"), "manufacture_turn_thread_tool", &mut self.tool, &tool_labels)
                        });
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                        form_tabs::group(ui, "manufacture.group_speed_feed");
                        self.typed_surface_speed |=
                            form_tabs::helped_row(ui, "manufacture.tool_surface_speed", "manufacture.help_turn_thread_speed", |ui| {
                                surface_speed_field(ui, &mut self.surface_speed, units)
                            });
                        self.typed_top_speed |= helped(ui, "manufacture.help_turn_top_speed", |ui| {
                            ui_kit::row(ui, tr("manufacture.turn_top_speed"), |ui| {
                                ui_kit::number_field(ui, &mut self.top_speed, 1.0..=200_000.0, 50.0, " rev/min")
                            })
                        })
                        .changed();
                    }
                    Tab::Geometry => {
                        form_tabs::group(ui, "manufacture.group_what_to_cut");
                        helped(ui, "manufacture.help_setup", |ui| match (&self.editing, setup_labels.first()) {
                            (Some(_), Some(label)) => ui_kit::value_row(ui, tr("manufacture.field_setup"), label),
                            _ => {
                                ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_turn_thread_setup", &mut self.setup, &setup_labels)
                            }
                        });
                        helped(ui, "manufacture.help_turn_thread_which", |ui| {
                            ui_kit::choice_row(
                                ui,
                                tr("manufacture.turn_thread_which"),
                                "manufacture_turn_thread_which",
                                &mut self.thread,
                                &thread_labels,
                            )
                        });
                        if typed {
                            helped(ui, "manufacture.help_thread_diameter", |ui| {
                                ui_kit::row(ui, tr("manufacture.thread_diameter"), |ui| ui_kit::length_field(ui, &mut self.major, units, decimals))
                            });
                            helped(ui, "manufacture.help_turn_thread_pitch", |ui| {
                                ui_kit::row(ui, tr("manufacture.tool_thread_pitch"), |ui| {
                                    ui_kit::length_field(ui, &mut self.pitch, units, decimals.max(4))
                                })
                            });
                            helped(ui, "manufacture.help_turn_thread_span", |ui| {
                                ui_kit::row(ui, tr("manufacture.thread_z_start"), |ui| ui_kit::length_field(ui, &mut self.z_start, units, decimals))
                            });
                            ui_kit::row(ui, tr("manufacture.thread_z_end"), |ui| ui_kit::length_field(ui, &mut self.z_end, units, decimals));
                            helped(ui, "manufacture.help_thread_hand", |ui| {
                                ui_kit::choice_row(ui, tr("manufacture.thread_hand"), "manufacture_turn_thread_hand", &mut self.hand, &hands)
                            });
                            ui_kit::row(ui, tr("manufacture.thread_starts"), |ui| ui_kit::whole_number_field(ui, &mut self.starts, 1..=16, ""));
                        }
                        said(ui, tr("manufacture.turn_thread_note"));
                    }
                    Tab::Passes => {
                        form_tabs::group(ui, "manufacture.group_cutting");
                        self.typed_passes |= helped(ui, "manufacture.help_turn_thread_passes", |ui| {
                            ui_kit::row(ui, tr("manufacture.thread_passes"), |ui| ui_kit::whole_number_field(ui, &mut self.passes, 1..=200, ""))
                        })
                        .changed();
                        helped(ui, "manufacture.help_thread_spring_passes", |ui| {
                            ui_kit::row(ui, tr("manufacture.thread_spring_passes"), |ui| {
                                ui_kit::whole_number_field(ui, &mut self.spring_passes, 0..=20, "")
                            })
                        });
                        helped(ui, "manufacture.help_thread_infeed", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.thread_infeed"), "manufacture_turn_thread_infeed", &mut self.infeed, &infeeds)
                        });
                    }
                    Tab::Linking => {
                        form_tabs::group(ui, "manufacture.group_linking");
                        helped(ui, "manufacture.help_thread_run_in", |ui| {
                            ui_kit::row(ui, tr("manufacture.thread_run_in"), |ui| ui_kit::number_field(ui, &mut self.run_in, 0.5..=100.0, 0.5, ""))
                        });
                        helped(ui, "manufacture.help_thread_pull_out", |ui| {
                            ui_kit::row(ui, tr("manufacture.thread_pull_out"), |ui| {
                                ui_kit::number_field(ui, &mut self.pull_out, 0.0..=100.0, 0.5, "")
                            })
                        });
                        helped(ui, "manufacture.help_turn_clearance", |ui| {
                            ui_kit::row(ui, tr("manufacture.turn_clearance"), |ui| ui_kit::length_field(ui, &mut self.clearance, units, decimals))
                        });
                    }
                    Tab::Heights => {}
                });
                form_tabs::below(ui, |ui| {
                    let facts: Vec<(&str, &str)> = [
                        (tr("manufacture.face_time"), time.as_deref()),
                        (tr("manufacture.thread_passes"), passes.as_deref()),
                        (tr("manufacture.thread_minor"), minor.as_deref()),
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
                        ui_kit::text(ui, preview_note(&self.editing), ui_kit::Text::Note("manufacture_turn_thread_preview_note"));
                    }
                    refusal(ui, self.error.as_deref().or(self.worked.trouble()));
                });
            });
        app.manufacture_workspace.form_tabs.insert("turn_thread", tab);
        if new_tool {
            super::new_tool_for(app, super::Dialog::TurnThread(self), "turning");
            return None;
        }
        match action {
            ui_kit::Action::Ok => self.accept(app),
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}
