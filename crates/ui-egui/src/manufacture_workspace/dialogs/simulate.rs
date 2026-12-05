//! Simulate's window (decisions 0015 and 0023 of the CAM work): the setup's operations cut from
//! its stock on a grid of heights, what was found, and the stock as it is left drawn on the model
//! (`super::super::scene`): all the way, or as far along the program as its slider is, with the
//! tool where it is then; and played through. It runs no command and changes nothing:
//! `cam.simulate` gives a script the same numbers. What the whole program finds is listed a row
//! each: a click shows it, the stock and the tool as they are at the end of that move, its
//! operation selected in the browser and the place marked on the model (decision 0068).
use serde_json::json;
use solidcraft_engine::cmd::{
    BodyPart, Engaged, Finding, FindingKind as Kind, Playback, Simulated, ToolAt, findings_of, manufacture_bodies_note, manufacture_playback_of,
};
use solidcraft_engine::doc::display_units::format_length;
use solidcraft_kernel::api::Vec3;
use solidcraft_ui_text::tr;

use super::{Chosen, SetupChoice, Worked, imperial, minutes_seconds, refusal, setups};
use crate::SolveApp;
use crate::ui_kit;

/// Ends of moves closer than this, mm, are one place for stepping and stopping.
const STEP_SLACK: f64 = 1e-6;

/// How long playing a setup's toolpaths through takes, seconds, whatever their length.
const PLAY_SECONDS: f64 = 20.0;
/// The longest one frame plays for, seconds: after a frame that took longer the tool does not jump.
const LONGEST_FRAME: f64 = 0.1;
/// How many findings of each kind are listed a row each.
const LISTED: usize = 10;

/// Simulate: a setup's stock as its operations leave it, or as far as they have come.
pub(crate) struct SimForm {
    setups: Vec<SetupChoice>,
    pub setup: usize,
    /// The operations selected in the browser when it opened, to cut alone (decision 0074 of the CAM work).
    pub chosen: Option<Chosen>,
    /// The setup picked made ready to be cut: the model read and its toolpaths worked out, once.
    /// (Boxed, as what is shown is: the window is one of several forms kept in one enum.)
    prepared: Worked<std::sync::Arc<Playback>>,
    /// How far along the setup's toolpaths the stock is shown, mm: `None` is all the way, where
    /// the window starts.
    pub along: Option<f64>,
    /// Whether it is playing: `along` goes on by itself, frame by frame, to the end.
    pub playing: bool,
    /// Whether playing stops at the end of the first move where something is found (decision 0075 of the CAM work).
    pub stop_at_findings: bool,
    /// The stock that far along, and where the tool is then.
    pub(super) worked: Worked<Box<(Simulated, Option<ToolAt>)>>,
    /// What to check about the bodies the setup machines, if anything.
    bodies_note: Worked<Option<String>>,
    /// The setup of the list the viewport was last told to draw.
    drawn_setup: Option<usize>,
    /// What the whole program finds, a row each, and how many of each kind it found in all (gouges,
    /// rapids, the tool's body): kept from when the stock was last shown all the way.
    pub(crate) findings: Vec<Finding>,
    counts: [usize; 3],
    /// The finding last clicked, while it is shown: its place is marked on the model.
    pub(crate) picked: Option<usize>,
    /// The most each operation's cutter was in material in the whole program, and where (decision 0072 of the CAM work),
    /// and the one of them last clicked, while it is shown.
    pub(crate) engaged: Vec<Engaged>,
    pub(crate) picked_engaged: Option<usize>,
}

/// A volume held in mm³ as a person reads it: cubic centimetres, or cubic inches in an inch design.
pub(super) fn volume(mm3: f64, units: &str) -> String {
    if imperial(units) { format!("{:.3} in³", mm3 / 16_387.064) } else { format!("{:.2} cm³", mm3 / 1000.0) }
}

impl SimForm {
    /// For the setup the viewport draws.
    pub fn new(app: &SolveApp) -> SimForm {
        let (setups, setup) = setups(app);
        // Operations selected in the browser: their setup, and they are what is cut unless every one is chosen.
        let chosen = Chosen::of(app);
        let setup = chosen.as_ref().and_then(|chosen| setups.iter().position(|s| s.id == chosen.setup)).unwrap_or(setup);
        SimForm {
            setups,
            setup,
            chosen,
            prepared: Worked::new(),
            along: None,
            playing: false,
            stop_at_findings: true,
            worked: Worked::new(),
            bodies_note: Worked::new(),
            drawn_setup: None,
            findings: Vec::new(),
            counts: [0; 3],
            picked: None,
            engaged: Vec::new(),
            picked_engaged: None,
        }
    }

    /// Where the finding clicked is, in the setup's WCS, while it is shown.
    pub(crate) fn mark(&self) -> Option<Vec3> {
        let engaged = self.picked_engaged.and_then(|i| self.engaged.get(i)).map(|e| e.at);
        self.picked.and_then(|i| self.findings.get(i)).map(|f| f.at).or(engaged)
    }

    /// Shows where operation `operation`'s cutter was most in material (the `i`th of [`SimForm::engaged`]), as a finding is
    /// shown. Its operation's id, for the browser to select.
    pub(crate) fn go_to_engaged(&mut self, i: usize) -> Option<String> {
        let engaged = self.engaged.get(i)?;
        let playback = self.prepared.get().map(|(_, playback)| playback)?;
        let along = playback.along_to(engaged.operation, engaged.move_index)?;
        let id = playback.operations.get(engaged.operation)?.id.clone();
        (self.along, self.playing, self.picked, self.picked_engaged) = ((along < playback.length).then_some(along), false, None, Some(i));
        Some(id)
    }

    /// Shows the finding `i`: the stock and the tool as they are at the end of its move. Its
    /// operation's id, for the browser to select.
    pub(crate) fn go_to(&mut self, i: usize) -> Option<String> {
        let finding = self.findings.get(i)?;
        let playback = self.prepared.get().map(|(_, playback)| playback)?;
        let along = playback.along_to(finding.operation, finding.move_index)?;
        let id = playback.operations.get(finding.operation)?.id.clone();
        (self.along, self.playing, self.picked, self.picked_engaged) = ((along < playback.length).then_some(along), false, Some(i), None);
        Some(id)
    }

    /// A move on or back (decision 0075 of the CAM work): the stock shown at the end of the next move of the program, or of
    /// the one before, and not playing. Past the last, all the way.
    pub(crate) fn step(&mut self, on: bool) {
        let Some(playback) = self.prepared.get().map(|(_, playback)| playback.clone()) else { return };
        let ends = playback.ends();
        let here = self.along.unwrap_or(playback.length);
        let to = if on {
            ends.iter().copied().find(|end| *end > here + STEP_SLACK)
        } else {
            Some(ends.iter().copied().rev().find(|end| *end < here - STEP_SLACK).unwrap_or(0.0))
        };
        (self.along, self.playing, self.picked, self.picked_engaged) = (to.filter(|to| *to < playback.length), false, None, None);
    }

    /// The first of what was found whose move ends past `from` and at or before `to`, as far along as its move ends: where
    /// playing stops (decision 0075 of the CAM work).
    fn finding_between(&self, from: f64, to: f64) -> Option<(usize, f64)> {
        let playback = self.prepared.get().map(|(_, playback)| playback)?;
        self.findings
            .iter()
            .enumerate()
            .filter_map(|(i, f)| playback.along_to(f.operation, f.move_index).map(|along| (i, along)))
            .filter(|(_, along)| *along > from + STEP_SLACK && *along <= to)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The simulation as far as it is shown, none while it could not be run.
    #[cfg(test)]
    pub fn simulated(&self) -> Option<&Simulated> {
        self.worked.get().map(|(_, shown)| &shown.0)
    }

    /// Where the tool is, when the stock is shown part of the way.
    #[cfg(test)]
    pub fn tool(&self) -> Option<&ToolAt> {
        self.worked.get().and_then(|(_, shown)| shown.1.as_ref())
    }

    /// How long the setup's toolpaths are together, mm: 0 while they could not be worked out.
    pub fn length(&self) -> f64 {
        self.prepared.get().map_or(0.0, |(_, playback)| playback.length)
    }

    /// Starts playing, from the start when the stock is shown all the way; or stops.
    pub fn play(&mut self, on: bool) {
        if on && self.along.is_none() {
            self.along = Some(0.0);
        }
        self.playing = on && self.length() > 0.0;
    }

    /// Makes the setup picked ready again when it or the design changed, and cuts it as far as
    /// it is shown when that or the place changed.
    fn refresh(&mut self, app: &SolveApp) {
        let setup = self.setups.get(self.setup).map_or("", |s| s.id.as_str()).to_string();
        if setup.is_empty() {
            return;
        }
        self.bodies_note.refresh(app, &json!({"setup": setup}), || Ok(manufacture_bodies_note(&app.session, &setup)));
        // Made ready and cut beside the window (decision 0070 of the CAM work): the model read and the toolpaths worked
        // out once, then the stock cut as far as it is shown, from what was made ready (its number in what is asked).
        // A selection is cut alone, from the raw stock (decision 0074 of the CAM work).
        let only = self.chosen.as_ref().and_then(|chosen| chosen.only(&setup)).map(<[String]>::to_vec);
        let asked = json!({"setup": setup, "only": only});
        let make = {
            let setup = setup.clone();
            move |s: &solidcraft_engine::Session| manufacture_playback_of(s, &setup, None, only.as_deref()).map(std::sync::Arc::new)
        };
        if self.prepared.refresh_beside(app, &asked, make) {
            // Another setup, or another design: all the way again.
            (self.along, self.playing) = (None, false);
        }
        let along = self.along;
        let ready = self.prepared.get().map(|(number, _)| number);
        let playback = self.prepared.result.clone();
        self.worked.refresh_beside(app, &json!({"setup": setup, "along": along, "ready": ready}), move |_| match playback {
            Ok(playback) => playback.at(along.unwrap_or(f64::INFINITY)).map(Box::new),
            Err(why) => Err(why),
        });
        // All the way: what the whole program finds (once that is what is shown, not while it is being cut).
        if self.along.is_none() && self.worked.working().is_none() {
            match self.worked.get() {
                Some((_, shown)) => {
                    let stock = &shown.0.stock;
                    let found = findings_of(&shown.0);
                    if found != self.findings {
                        (self.findings, self.picked) = (found, None);
                    }
                    let mut engaged = stock.engaged.clone();
                    engaged.sort_by_key(|e| e.operation);
                    if engaged != self.engaged {
                        (self.engaged, self.picked_engaged) = (engaged, None);
                    }
                    self.counts = [stock.gouge_count, stock.rapid_hit_count, stock.body_hit_count];
                }
                None => {
                    (self.findings, self.counts, self.picked) = (Vec::new(), [0; 3], None);
                    (self.engaged, self.picked_engaged) = (Vec::new(), None);
                }
            }
        }
    }

    /// One frame of playing: on by the frame's share of [`PLAY_SECONDS`], and all the way and
    /// stopped at the end.
    fn advance(&mut self, ctx: &egui::Context) {
        let length = self.length();
        if !self.playing || !(length > 0.0) {
            self.playing = false;
            return;
        }
        let frame = f64::from(ctx.input(|input| input.stable_dt)).clamp(0.0, LONGEST_FRAME);
        let from = self.along.unwrap_or(length);
        let next = from + frame * length / PLAY_SECONDS;
        // Stopped where something is found, and it shown as a click on it shows it.
        if let Some((i, at)) = self.finding_between(from, next).filter(|_| self.stop_at_findings) {
            (self.along, self.playing, self.picked, self.picked_engaged) = ((at < length).then_some(at), false, Some(i), None);
            ctx.request_repaint();
            return;
        }
        if next >= length {
            (self.along, self.playing) = (None, false);
        } else {
            self.along = Some(next);
        }
        ctx.request_repaint();
    }

    pub(super) fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<SimForm> {
        self.advance(ctx);
        self.refresh(app);
        let working = self.prepared.working().or(self.worked.working());
        if working.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let length = self.length();
        // Where the tool is, in words: its number, the operation it is in and the time cut in it.
        let tool_words = self.worked.get().map(|(_, shown)| match &shown.1 {
            Some(tool) => {
                let operation = shown.0.operations.get(tool.operation).map_or("", |operation| operation.name.as_str());
                let (number, time) = (tool.tool.number.to_string(), minutes_seconds(tool.minutes));
                solidcraft_ui_text::format("manufacture.sim_tool_value", &[("tool", &number), ("operation", operation), ("time", &time)])
            }
            // At the end: of all of them, or of those that were not left out.
            None if shown.0.operations.iter().any(|operation| operation.skipped.is_some()) => tr("manufacture.sim_tool_done_but").to_string(),
            None => tr("manufacture.sim_tool_done").to_string(),
        });
        let (mut shown_to, mut play, mut go, mut go_engaged) = (self.along.unwrap_or(length), None, None, None);
        let mut step = None;
        let setup_labels: Vec<&str> = self.setups.iter().map(|s| s.label.as_str()).collect();
        // The setup picked is the one the viewport draws.
        if self.drawn_setup != Some(self.setup)
            && let Some(picked) = self.setups.get(self.setup)
        {
            app.manufacture_workspace.active_setup = Some(picked.id.clone());
            self.drawn_setup = Some(self.setup);
        }
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_simulate"), "cam_simulate", tr("cmd.cam_simulate"))
            .placed(pivot, at)
            .fields()
            .actions("", tr("ui.close"), None)
            .show(ctx, true, |ui| {
                if self.setups.is_empty() {
                    ui_kit::text(ui, tr("manufacture.no_setup"), ui_kit::Text::Note("manufacture_sim_missing"));
                    return;
                }
                ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_sim_setup", &mut self.setup, &setup_labels);
                let setup = self.setups.get(self.setup).map_or(String::new(), |s| s.id.clone());
                if let Some(chosen) = self.chosen.as_mut() {
                    chosen.row(ui, &setup);
                    if let Some(note) = chosen.note(&setup) {
                        ui_kit::status_line(ui, &note, ui_kit::StatusTone::Dim);
                    }
                }
                // Being made ready or cut beside the window, once that has taken long enough to be seen.
                if let Some(took) = working.filter(|took| *took >= super::SAY_WORKING) {
                    let said = format!("{}: {} s", tr("manufacture.working"), took.as_secs());
                    ui_kit::status_line(ui, &said, ui_kit::StatusTone::Dim);
                }
                if let Some((_, Some(note))) = self.bodies_note.get() {
                    let note = super::in_units_of(units, note);
                    ui_kit::status_line(ui, &note, ui_kit::StatusTone::Warning);
                }
                let Some(simulated) = self.worked.get().map(|(_, shown)| &shown.0) else {
                    refusal(ui, self.worked.trouble());
                    return;
                };
                // How far along the program the stock is shown, and playing it through.
                if length > 0.0 {
                    // Play or Pause, and beside it the slider, as wide as what is left of the row.
                    let slider = ui_kit::Slider { show_value: false, ..Default::default() };
                    let (label, icon) = if self.playing { ("manufacture.sim_pause", "stop") } else { ("manufacture.sim_play", "play") };
                    let mut pressed = false;
                    let moved = ui_kit::row(ui, tr("manufacture.sim_position"), |ui| {
                        ui.horizontal(|ui| {
                            pressed = ui_kit::icon_label_button(ui, tr(label), icon, true, false).clicked();
                            ui_kit::slider(ui, &mut shown_to, 0.0..=length, slider)
                        })
                        .inner
                    })
                    .changed();
                    if moved {
                        play = Some(false);
                    } else {
                        shown_to = f64::NAN;
                    }
                    if pressed {
                        play = Some(!self.playing);
                    }
                    // A move back or on, and whether playing stops where something is found (decision 0075 of the CAM work).
                    ui.horizontal_wrapped(|ui| {
                        if ui_kit::icon_label_button(ui, tr("manufacture.sim_back_a_move"), "undo", true, false).clicked() {
                            step = Some(false);
                        }
                        if ui_kit::icon_label_button(ui, tr("manufacture.sim_on_a_move"), "redo", true, false).clicked() {
                            step = Some(true);
                        }
                        ui_kit::checkbox(ui, tr("manufacture.sim_stop_at_findings"), &mut self.stop_at_findings);
                    });
                    if let Some(words) = &tool_words {
                        ui_kit::value_row(ui, tr("manufacture.sim_tool"), words);
                    }
                }
                let stock = &simulated.stock;
                let (over, _) = stock.leftover();
                let cell = solidcraft_ui_text::format("manufacture.sim_grid_value", &[("cell", &format_length(stock.stock.cell, units, decimals))]);
                ui_kit::value_row(ui, tr("manufacture.sim_grid"), &cell);
                ui_kit::value_row(ui, tr("manufacture.sim_stock"), &volume(simulated.stock_volume, units));
                ui_kit::value_row(ui, tr("manufacture.sim_removed"), &volume(stock.removed, units));
                ui_kit::value_row(ui, tr("manufacture.sim_left"), &volume(over, units));
                for operation in &simulated.operations {
                    match &operation.skipped {
                        None => {
                            ui_kit::value_row(ui, &operation.name, &volume(operation.removed, units));
                        }
                        Some(why) => {
                            let why = super::part_in_units(units, super::beside_its_name(why, &operation.id, &operation.name));
                            let said = solidcraft_ui_text::format("manufacture.sim_skipped", &[("operation", &operation.name), ("why", &why)]);
                            ui_kit::status_line(ui, &said, ui_kit::StatusTone::Warning);
                        }
                    }
                }
                let name_of = |index: usize| simulated.operations.get(index).map_or("", |operation| operation.name.as_str());
                match stock.gouges.iter().max_by(|a, b| a.depth.total_cmp(&b.depth)) {
                    None => {
                        ui_kit::status_line(ui, tr("manufacture.sim_no_gouge"), ui_kit::StatusTone::Dim);
                    }
                    Some(worst) => {
                        let (count, depth) = (stock.gouge_count.to_string(), format_length(worst.depth, units, decimals));
                        let said = solidcraft_ui_text::format(
                            "manufacture.sim_gouges",
                            &[("count", &count), ("depth", &depth), ("operation", name_of(worst.operation))],
                        );
                        ui_kit::status_line(ui, &said, ui_kit::StatusTone::Error);
                    }
                }
                match stock.rapid_hits.iter().max_by(|a, b| a.depth.total_cmp(&b.depth)) {
                    None => {
                        ui_kit::status_line(ui, tr("manufacture.sim_no_rapid"), ui_kit::StatusTone::Dim);
                    }
                    Some(worst) => {
                        let (count, depth) = (stock.rapid_hit_count.to_string(), format_length(worst.depth, units, decimals));
                        let said = solidcraft_ui_text::format(
                            "manufacture.sim_rapids",
                            &[("count", &count), ("depth", &depth), ("operation", name_of(worst.operation))],
                        );
                        ui_kit::status_line(ui, &said, ui_kit::StatusTone::Error);
                    }
                }
                match stock.body_hits.iter().max_by(|a, b| a.depth.total_cmp(&b.depth)) {
                    None => {
                        ui_kit::status_line(ui, tr("manufacture.sim_no_body"), ui_kit::StatusTone::Dim);
                    }
                    Some(worst) => {
                        let (count, depth) = (stock.body_hit_count.to_string(), format_length(worst.depth, units, decimals));
                        let part = tr(match worst.part {
                            solidcraft_engine::cmd::BodyPart::Shank => "manufacture.sim_part_shank",
                            solidcraft_engine::cmd::BodyPart::Holder => "manufacture.sim_part_holder",
                        });
                        let said = solidcraft_ui_text::format(
                            "manufacture.sim_body",
                            &[("count", &count), ("depth", &depth), ("part", part), ("operation", name_of(worst.operation))],
                        );
                        ui_kit::status_line(ui, &said, ui_kit::StatusTone::Error);
                    }
                }
                if stock.below_stock > stock.tolerance {
                    let said = solidcraft_ui_text::format("manufacture.sim_below", &[("depth", &format_length(stock.below_stock, units, decimals))]);
                    ui_kit::status_line(ui, &said, ui_kit::StatusTone::Warning);
                }
                // What the whole program finds, a row each: a click shows it.
                if !self.findings.is_empty() {
                    ui_kit::text(ui, tr("manufacture.sim_findings"), ui_kit::Text::Note("manufacture_sim_findings"));
                }
                let rows: Vec<(String, Kind)> = self
                    .findings
                    .iter()
                    .map(|f| {
                        let step = solidcraft_ui_text::format("manufacture.finding_move", &[("move", &(f.move_index + 1).to_string())]);
                        (finding_words(f, name_of(f.operation), &step, units, decimals), f.kind)
                    })
                    .collect();
                go = finding_rows(ui, "sim_finding", &rows, self.counts, self.picked);
                // How much of each operation's cutter was in material at most (decision 0072), a row each: a click shows it.
                if !self.engaged.is_empty() {
                    ui_kit::text(ui, tr("manufacture.sim_engagement"), ui_kit::Text::Note("manufacture_sim_engagement"));
                }
                for (i, engaged) in self.engaged.iter().enumerate() {
                    let length = |mm: f64| format_length(mm, units, decimals);
                    let at = format!("X {} Y {} Z {}", length(engaged.at.x), length(engaged.at.y), length(engaged.at.z));
                    let step = solidcraft_ui_text::format("manufacture.finding_move", &[("move", &(engaged.move_index + 1).to_string())]);
                    let degrees = format!("{:.0}", engaged.degrees);
                    let said = solidcraft_ui_text::format(
                        "manufacture.sim_engaged",
                        &[("operation", name_of(engaged.operation)), ("step", &step), ("degrees", &degrees), ("at", &at)],
                    );
                    let tone = if self.picked_engaged == Some(i) { ui_kit::StatusTone::Warning } else { ui_kit::StatusTone::Dim };
                    let row = ui_kit::status_line(ui, &said, tone).interact(egui::Sense::click());
                    row.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &said));
                    if row.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    solidcraft_ui_registry::publish_target(&format!("dialog:sim_engaged:{i}"), row.rect);
                    if row.clicked() {
                        go_engaged = Some(i);
                    }
                }
                ui_kit::text(ui, tr("manufacture.sim_legend"), ui_kit::Text::Note("manufacture_sim_legend"));
                ui_kit::status_line(ui, tr("manufacture.sim_note"), ui_kit::StatusTone::Warning);
            });
        // The slider moved: shown there (all the way at its end), and not playing.
        if !shown_to.is_nan() && length > 0.0 {
            self.along = (shown_to < length).then_some(shown_to.max(0.0));
            (self.picked, self.picked_engaged) = (None, None);
        }
        if let Some(on) = play {
            self.play(on);
            (self.picked, self.picked_engaged) = (None, None);
            ctx.request_repaint();
        }
        if let Some(on) = step {
            self.step(on);
            ctx.request_repaint();
        }
        // A finding clicked: shown, and its operation selected in the browser (its toolpath the bright one).
        if let Some(id) = go.and_then(|i| self.go_to(i)).or_else(|| go_engaged.and_then(|i| self.go_to_engaged(i))) {
            crate::manufacture_workspace::select_operations(app, [id]);
            ctx.request_repaint();
        }
        (action == ui_kit::Action::None && !closed).then_some(self)
    }
}

/// A finding in words, as Simulate and Post list it: its operation, where it is in the program (`step`: its move, or
/// its line), what it is, how deep and where, in `units`.
pub(super) fn finding_words(finding: &Finding, operation: &str, step: &str, units: &str, decimals: u8) -> String {
    let length = |mm: f64| format_length(mm, units, decimals);
    let at = format!("X {} Y {} Z {}", length(finding.at.x), length(finding.at.y), length(finding.at.z));
    let depth = length(finding.depth);
    let mut args = vec![("operation", operation), ("step", step), ("depth", depth.as_str()), ("at", at.as_str())];
    let key = match finding.kind {
        Kind::Gouge => "manufacture.finding_gouge",
        Kind::Rapid => "manufacture.finding_rapid",
        Kind::Body(part) => {
            args.push((
                "part",
                tr(match part {
                    BodyPart::Shank => "manufacture.sim_part_shank",
                    BodyPart::Holder => "manufacture.sim_part_holder",
                }),
            ));
            "manufacture.finding_body"
        }
    };
    solidcraft_ui_text::format(key, &args)
}

/// Rows of findings (`rows`: each in words, and its kind, in the order found), ten of each kind and then how many more
/// of `counts` there are (gouges, rapids, the tool's body); the one `picked` in the warning colour. Each row is a button,
/// its handle `dialog:{id}:{i}`. The row clicked, if one was.
pub(super) fn finding_rows(ui: &mut egui::Ui, id: &str, rows: &[(String, Kind)], counts: [usize; 3], picked: Option<usize>) -> Option<usize> {
    let mut clicked = None;
    for (rank, count) in counts.iter().enumerate() {
        let of_kind = || rows.iter().enumerate().filter(move |(_, (_, kind))| kind_rank(*kind) == rank);
        for (i, (said, _)) in of_kind().take(LISTED) {
            let tone = if picked == Some(i) { ui_kit::StatusTone::Warning } else { ui_kit::StatusTone::Error };
            let row = ui_kit::status_line(ui, said, tone).interact(egui::Sense::click());
            row.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), said));
            if row.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            solidcraft_ui_registry::publish_target(&format!("dialog:{id}:{i}"), row.rect);
            if row.clicked() {
                clicked = Some(i);
            }
        }
        let more = count.saturating_sub(of_kind().take(LISTED).count());
        if more > 0 {
            let said = solidcraft_ui_text::format("manufacture.sim_findings_more", &[("count", &more.to_string())]);
            ui_kit::status_line(ui, &said, ui_kit::StatusTone::Dim);
        }
    }
    clicked
}

/// How many of each kind there are in `findings`: gouges, rapids, the tool's body.
pub(super) fn counted(findings: impl Iterator<Item = Kind>) -> [usize; 3] {
    let mut counts = [0; 3];
    for kind in findings {
        if let Some(count) = counts.get_mut(kind_rank(kind)) {
            *count += 1;
        }
    }
    counts
}

/// The order a finding's kind is listed in: gouges, rapids, the tool's body.
fn kind_rank(kind: Kind) -> usize {
    match kind {
        Kind::Gouge => 0,
        Kind::Rapid => 1,
        Kind::Body(_) => 2,
    }
}
