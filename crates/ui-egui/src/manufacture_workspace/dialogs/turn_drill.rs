//! Drill on a lathe's form (decision 0083 of the CAM work): one of the design's drills on the spindle's axis, to the model's
//! hole on the axis or to a Z typed, in the milling Drill's cycles. It builds the parameters of `cam.op.turn_drill` and shows
//! what they would cut before Create: where the tip goes and where the full diameter reaches.
use serde_json::{Value, json};
use solidcraft_engine::cmd::{OperationPreview, ToolChoice, manufacture_preview, manufacture_tools};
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

/// The cycles a drill on a lathe's axis takes: the milling Drill's, but tapping.
const CYCLES: [(&str, &str); 4] = [
    ("drill", "manufacture.cycle_drill"),
    ("peck", "manufacture.cycle_peck"),
    ("chip_break", "manufacture.cycle_chip_break"),
    ("ream", "manufacture.cycle_ream"),
];

/// Drill on a lathe.
pub(crate) struct TurnDrillForm {
    setups: Vec<SetupChoice>,
    tools: Vec<ToolChoice>,
    pub setup: usize,
    pub tool: usize,
    /// To the model's hole on the axis, or to `tip_z`, mm.
    pub to_hole: bool,
    pub tip_z: f64,
    pub cycle: usize,
    pub peck: f64,
    pub dwell: f64,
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

impl TurnDrillForm {
    pub fn new(app: &SolveApp) -> TurnDrillForm {
        let (setups, setup) = turning_setups(app);
        let tools = manufacture_tools(&app.session.doc, "turn_drill");
        let inch = imperial(&super::super::units(app));
        let round = |mm: f64, inches: f64| if inch { inches * 25.4 } else { mm };
        TurnDrillForm {
            setups,
            tools,
            setup,
            tool: 0,
            to_hole: true,
            tip_z: round(-20.0, -0.75),
            cycle: 0,
            peck: round(5.0, 0.2),
            dwell: 0.0,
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

    /// The form for changing the drill on a lathe `id`; why not, when the design has none.
    pub fn edit(app: &SolveApp, id: &str) -> Result<TurnDrillForm, String> {
        let (setup, name, tool, kind, base) = kept_operation(app, id)?;
        if kind != "turn_drill" {
            return Err(format!("operation {id} is not a drill on a lathe"));
        }
        let mut form = TurnDrillForm::new(app);
        let tools = manufacture_tools(&app.session.doc, "turn_drill");
        (form.setups, form.setup) = (vec![setup], 0);
        form.tool = kept_tool(&tools, tool)?;
        form.tools = tools;
        let number = |key: &str| base[key].as_f64();
        (form.tip_z, form.to_hole) = number("tip_z").map_or((form.tip_z, true), |z| (z, false));
        let cycle = &base["cycle"];
        form.cycle = CYCLES.iter().position(|c| Some(c.0) == cycle["type"].as_str()).unwrap_or(0);
        form.peck = cycle["peck"].as_f64().unwrap_or(form.peck);
        form.dwell = cycle["dwell"].as_f64().unwrap_or(0.0);
        form.clearance = number("clearance").unwrap_or(form.clearance);
        (form.top_speed, form.typed_top_speed) = number("top_speed").map_or((0.0, false), |v| (v, true));
        (form.surface_speed, form.typed_surface_speed) = number("surface_speed").map_or((0.0, false), |v| (v, true));
        (form.feed_per_rev, form.typed_feed) = number("feed_per_rev").map_or((0.0, false), |v| (v, true));
        form.editing = Some(Edited { id: json!(id), title: name, base, ..Edited::default() });
        Ok(form)
    }

    pub(super) fn take_tool(&mut self, app: &SolveApp, reference: u32) {
        self.tools = manufacture_tools(&app.session.doc, "turn_drill");
        if let Some(at) = self.tools.iter().position(|t| t.reference == reference) {
            self.tool = at;
        }
    }

    pub fn missing(&self) -> Option<&'static str> {
        if self.setups.is_empty() {
            Some(tr("manufacture.no_turning_setup"))
        } else if self.tools.is_empty() {
            Some(tr("manufacture.no_axis_drill"))
        } else {
            None
        }
    }

    pub fn params(&self) -> Value {
        let mut own = self.editing.as_ref().map_or_else(|| json!({}), |edited| edited.base.clone());
        set_or_clear(&mut own, "tip_z", (!self.to_hole).then_some(self.tip_z));
        let kind = CYCLES.get(self.cycle).map_or("drill", |c| c.0);
        own["cycle"] = match kind {
            "peck" | "chip_break" => json!({"type": kind, "peck": self.peck}),
            _ => json!({"type": kind, "dwell": self.dwell}),
        };
        own["clearance"] = json!(self.clearance);
        set_or_clear(&mut own, "top_speed", self.typed_top_speed.then_some(self.top_speed));
        set_or_clear(&mut own, "surface_speed", self.typed_surface_speed.then_some(self.surface_speed));
        set_or_clear(&mut own, "feed_per_rev", self.typed_feed.then_some(self.feed_per_rev));
        json!({
            "setup": self.setups.get(self.setup).map_or("", |s| s.id.as_str()),
            "tool": self.tools.get(self.tool).map_or(0, |t| t.reference),
            "turn_drill": own,
        })
    }

    fn refresh(&mut self, app: &SolveApp) {
        let params = self.params();
        if !self.worked.refresh_beside(app, &params, {
            let params = params.clone();
            move |s| manufacture_preview(s, "cam.op.turn_drill", &params)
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
            if self.to_hole {
                self.tip_z = number("tip_z").unwrap_or(self.tip_z);
            }
        }
    }

    pub fn accept(mut self, app: &mut SolveApp) -> Option<TurnDrillForm> {
        self.refresh(app);
        if self.missing().is_some() || self.worked.result.is_err() {
            return Some(self);
        }
        let mut params = self.params();
        let made = match &self.editing {
            Some(edited) => {
                let request = json!({"id": edited.id, "tool": params["tool"], "turn_drill": params["turn_drill"].take()});
                run_edit(app, edited, request)
            }
            None => app.run("cam.op.turn_drill", params),
        };
        match made {
            Ok(_) => None,
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    pub(super) fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<TurnDrillForm> {
        let mut tab = app.manufacture_workspace.form_tabs.get("turn_drill").copied().unwrap_or_default();
        self.refresh(app);
        let setup_labels: Vec<&str> = self.setups.iter().map(|s| s.label.as_str()).collect();
        let tool_labels = tool_labels(&self.tools);
        let tool_labels: Vec<&str> = tool_labels.iter().map(String::as_str).collect();
        let cycles: Vec<&str> = CYCLES.iter().map(|(_, k)| tr(*k)).collect();
        let missing = self.missing();
        let ready = missing.is_none() && self.worked.result.is_ok();
        let time = self.worked.get().map(|(_, preview)| minutes_seconds(preview.cut_minutes));
        let numbers = self.worked.get().map(|(_, preview)| preview.numbers.clone());
        let at = |key: &str| numbers.as_ref().and_then(|n| n[key].as_f64()).map(|z| format_length(z, units, decimals));
        let (tip, full) = (at("tip_z"), at("full_z"));
        let warnings = self.worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        let tabs = [Tab::Tool, Tab::Geometry, Tab::Passes, Tab::Linking].map(|tab| (tab, form_tabs::warned(&warnings, tab)));
        if self.drawn_setup != Some(self.setup)
            && let Some(picked) = self.setups.get(self.setup)
        {
            app.manufacture_workspace.active_setup = Some(picked.id.clone());
            self.drawn_setup = Some(self.setup);
        }
        let (pivot, anchor) = crate::shell::floating_editor_anchor(app, ctx);
        let (title, ok) = window_words(&self.editing, "cmd.cam_op_turn_drill");
        let mut new_tool = false;
        let kind = CYCLES.get(self.cycle).map_or("drill", |c| c.0);
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_turn_drill"), "cam_drill", &title)
            .placed(pivot, anchor)
            .cards(FORM_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), None)
            .show(ctx, ready, |ui| {
                if let Some(missing) = missing {
                    ui_kit::text(ui, missing, ui_kit::Text::Note("manufacture_turn_drill_missing"));
                    if self.tools.is_empty() && !self.setups.is_empty() {
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                    }
                    return;
                }
                form_tabs::page(ui, &mut tab, &tabs, |ui, tab| match tab {
                    Tab::Tool => {
                        form_tabs::group(ui, "manufacture.group_tool");
                        helped(ui, "manufacture.help_tool", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.field_tool"), "manufacture_turn_drill_tool", &mut self.tool, &tool_labels)
                        });
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                        form_tabs::group(ui, "manufacture.group_speed_feed");
                        self.typed_surface_speed |=
                            form_tabs::helped_row(ui, "manufacture.tool_surface_speed", "manufacture.help_turn_drill_speed", |ui| {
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
                                ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_turn_drill_setup", &mut self.setup, &setup_labels)
                            }
                        });
                        let to_hole = ui_kit::checkbox(ui, tr("manufacture.turn_drill_to_hole"), &mut self.to_hole);
                        ui_kit::BackingTooltipExt::backing_on_hover_text(to_hole, tr("manufacture.help_turn_drill_to_hole"));
                        if !self.to_hole {
                            ui_kit::row(ui, tr("manufacture.turn_drill_tip_z"), |ui| ui_kit::length_field(ui, &mut self.tip_z, units, decimals));
                        }
                        said(ui, tr("manufacture.turn_drill_note"));
                    }
                    Tab::Passes => {
                        form_tabs::group(ui, "manufacture.group_cutting");
                        helped(ui, "manufacture.help_drill_cycle", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.drill_cycle"), "manufacture_turn_drill_cycle", &mut self.cycle, &cycles)
                        });
                        match kind {
                            "peck" | "chip_break" => {
                                helped(ui, "manufacture.help_drill_peck", |ui| {
                                    ui_kit::row(ui, tr("manufacture.drill_peck"), |ui| ui_kit::length_field(ui, &mut self.peck, units, decimals))
                                });
                            }
                            _ => {
                                helped(ui, "manufacture.help_turn_drill_dwell", |ui| {
                                    ui_kit::row(ui, tr("manufacture.turn_drill_dwell"), |ui| {
                                        ui_kit::number_field(ui, &mut self.dwell, 0.0..=60.0, 0.1, " s")
                                    })
                                });
                            }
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
                    let facts: Vec<(&str, &str)> = [
                        (tr("manufacture.face_time"), time.as_deref()),
                        (tr("manufacture.turn_drill_tip_z"), tip.as_deref()),
                        (tr("manufacture.turn_drill_full_at"), full.as_deref()),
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
                        ui_kit::text(ui, preview_note(&self.editing), ui_kit::Text::Note("manufacture_turn_drill_preview_note"));
                    }
                    refusal(ui, self.error.as_deref().or(self.worked.trouble()));
                });
            });
        app.manufacture_workspace.form_tabs.insert("turn_drill", tab);
        if new_tool {
            super::new_tool_for(app, super::Dialog::TurnDrill(self), "drill");
            return None;
        }
        match action {
            ui_kit::Action::Ok => self.accept(app),
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}
