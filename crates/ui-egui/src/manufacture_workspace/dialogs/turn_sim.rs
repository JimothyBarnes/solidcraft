//! Simulate on a turning setup (decision 0080 of the CAM work): the bar as the setup's operations leave it, drawn round on the
//! model, and what the simulation found: a rapid into the bar, the holder in it, a cut below the part; and what each operation
//! leaves over the part's profile. The milling Simulate's stock and playback are a block's; a bar is its radius along the axis.
use serde_json::json;
use solidcraft_engine::cmd::{TurnSimulated, manufacture_turn_simulation, turn_finding_said};
use solidcraft_engine::doc::display_units::format_length;
use solidcraft_ui_text::tr;

use super::form_tabs::{self, said};
use super::{Worked, refusal, setups};
use crate::SolveApp;
use crate::ui_kit;

/// The turning setup simulated, and its simulation.
pub(crate) struct TurnSimForm {
    pub setup: String,
    label: String,
    pub(super) worked: Worked<TurnSimulated>,
}

impl TurnSimForm {
    /// For the setup the viewport draws.
    pub fn new(app: &SolveApp) -> TurnSimForm {
        let (list, at) = setups(app);
        let (setup, label) = list.get(at).map_or_else(|| (String::new(), String::new()), |s| (s.id.clone(), s.label.clone()));
        TurnSimForm { setup, label, worked: Worked::new() }
    }

    /// Simulates it again when the design changed.
    fn refresh(&mut self, app: &SolveApp) {
        let id = self.setup.clone();
        self.worked.refresh_beside(app, &json!({"setup": id}), move |s| manufacture_turn_simulation(s, &id, None));
    }

    pub(super) fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<TurnSimForm> {
        self.refresh(app);
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let title = tr("cmd.cam_simulate");
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_turn_sim"), "cam_simulate", title)
            .placed(pivot, at)
            .cards(form_tabs::FORM_CARDS)
            .fields()
            .actions(tr("ui.close"), tr("ui.cancel"), None)
            .show(ctx, true, |ui| {
                ui_kit::value_row(ui, tr("manufacture.field_setup"), &self.label);
                if let Some((_, sim)) = self.worked.get() {
                    form_tabs::group(ui, "manufacture.group_turn_found");
                    if sim.findings.is_empty() && sim.gouge.is_none() {
                        said(ui, tr("manufacture.turn_sim_nothing"));
                    }
                    for (op, f) in &sim.findings {
                        let text = super::in_units_of(units, &turn_finding_said(op, f));
                        ui_kit::status_line(ui, &text, ui_kit::StatusTone::Warning);
                    }
                    if let Some((at, depth)) = sim.gouge {
                        let text = solidcraft_ui_text::format(
                            "manufacture.turn_sim_gouge",
                            &[("z", &format_length(at.z, units, decimals)), ("depth", &format_length(depth, units, decimals))],
                        );
                        ui_kit::status_line(ui, &text, ui_kit::StatusTone::Warning);
                    }
                    form_tabs::group(ui, "manufacture.group_turn_left");
                    for (op, left, _) in &sim.left {
                        let value = left.map_or_else(String::new, |(at, most)| {
                            solidcraft_ui_text::format(
                                "manufacture.turn_sim_left",
                                &[("left", &format_length(most, units, decimals)), ("z", &format_length(at.z, units, decimals))],
                            )
                        });
                        ui_kit::value_row(ui, op, &value);
                    }
                    for note in &sim.notes {
                        said(ui, note);
                    }
                }
                said(ui, tr("manufacture.turn_sim_note"));
                refusal(ui, self.worked.trouble());
            });
        match action {
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}
