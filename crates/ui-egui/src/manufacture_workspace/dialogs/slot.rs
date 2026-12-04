//! Slot's form (decision 0026 of the CAM work): the slots found on the model, milled along
//! their middle: all of them unless one is picked. It builds the parameters of `cam.op.slot` (of
//! `cam.op.edit` for a slot operation being changed) and shows what they would cut before OK, as
//! the other operations' forms do.
use serde_json::{Value, json};
use solidcraft_engine::cmd::{
    FoundSlot, OperationPreview, ToolChoice, manufacture_preview, manufacture_slot_at, manufacture_slots, manufacture_tools,
};
use solidcraft_engine::doc::display_units::{format_length, length_number};
use solidcraft_ui_text::tr;

use super::form_tabs::{self, FORM_CARDS, Tab, helped, said};
use super::{
    Edited, SetupChoice, Worked, kept_operation, minutes_seconds, preview_note, refusal, set_or_clear, setups, speed_and_feed, window_words,
};
use crate::SolveApp;
use crate::manufacture_workspace::picking;
use crate::ui_kit;

/// Where the tab this form had open last is kept.
const TAB_OF: &str = "slot";
/// What the form's picks on the model are called.
const PICKED: &str = "Slots";
/// The stepdown a slot takes when none is typed, as a share of the tool's diameter (the engine's
/// own default, shown in the field).
const STEPDOWN_SHARE: f64 = 0.5;

/// Slot: slots found on the model, each milled along its middle.
pub(crate) struct SlotForm {
    setups: Vec<SetupChoice>,
    tools: Vec<ToolChoice>,
    pub setup: usize,
    /// The slots the setup picked has, as the engine found them.
    found: Worked<Vec<FoundSlot>>,
    /// Which of the form's choices is picked: with more than one slot found the first choice is
    /// all of them, and the slots follow it one by one; after them, while several are picked on
    /// the model, a choice that stands for those.
    pub slot: usize,
    /// The slots picked on the model, when they are several and not all: their places among
    /// those found, in order. One slot picked, or every one, is a choice of the row's own.
    pub picks: Vec<usize>,
    /// What was clicked on the model.
    clicked: picking::ListPicks,
    /// The choice and the picks the tool was last suited to.
    suited_to: Option<(usize, Vec<usize>)>,
    pub tool: usize,
    /// Whether the tool was picked by hand: until then it is the widest that goes into every
    /// slot picked.
    pub picked_tool: bool,
    /// The Z the cut ends at: where the slots picked end, when they end at one height, until it
    /// is typed (a little under the part, to break through).
    pub bottom: f64,
    pub typed_bottom: bool,
    /// mm: half the tool's diameter until it is typed.
    pub stepdown: f64,
    pub typed_stepdown: bool,
    /// Spindle speed, rev/min, and cutting feed, mm/min: what the tool's cutting data gives for
    /// it, until typed.
    pub rpm: f64,
    pub feed: f64,
    pub typed_rpm: bool,
    pub typed_feed: bool,
    /// The feed typed for each tooth, when that was typed last: it is held.
    pub feed_held: Option<super::HeldFeed>,
    /// The slotting these parameters would make.
    pub(super) worked: Worked<OperationPreview>,
    /// The setup of the list the viewport was last told to draw.
    drawn_setup: Option<usize>,
    /// The slot operation being changed, when the form changes one: its `slot` parameters as
    /// kept. Its slots stay the ones it has.
    pub(super) editing: Option<Edited>,
    pub error: Option<String>,
    /// Its heights (decision 0037 of the CAM work).
    pub heights: super::heights::HeightsForm,
    /// Whether it started from the defaults kept for its kind's forms (decision 0071 of the CAM work).
    pub(super) started: super::defaults::Started,
}

impl SlotForm {
    /// Takes the tool called `reference`, just made with Add Tool opened from this form: the
    /// tools that can cut it again, with that one picked.
    pub(super) fn take_tool(&mut self, app: &SolveApp, reference: u32) {
        self.tools = manufacture_tools(&app.session.doc, "slot");
        if let Some(at) = self.tools.iter().position(|t| t.reference == reference) {
            self.tool = at;
            self.picked_tool = true;
        }
    }

    /// For the setup the viewport draws, all its slots and the widest tool that goes into them.
    pub fn new(app: &SolveApp) -> SlotForm {
        let (setups, setup) = setups(app);
        let tools = manufacture_tools(&app.session.doc, "slot");
        let tool = super::starters(&tools).next().map_or(0, |(at, _)| at);
        let mut form = SlotForm {
            setups,
            tools,
            setup,
            found: Worked::new(),
            slot: 0,
            picks: Vec::new(),
            clicked: picking::ListPicks::new(),
            suited_to: None,
            tool,
            picked_tool: false,
            bottom: 0.0,
            typed_bottom: false,
            stepdown: 0.0,
            typed_stepdown: false,
            rpm: 0.0,
            feed: 0.0,
            typed_rpm: false,
            typed_feed: false,
            feed_held: None,
            worked: Worked::new(),
            drawn_setup: None,
            editing: None,
            heights: super::heights::HeightsForm::new([true; 4]),
            error: None,
            started: super::defaults::Started::Plain,
        };
        // A new form starts from the defaults kept for its kind's forms, where there are some.
        let (started, kept) = super::defaults::start(app, "slot");
        if let Some(kept) = kept {
            form.fill(&kept.values);
            if let Some(heights) = &kept.heights {
                form.heights = super::heights::HeightsForm::from_value(heights, [true; 4]);
            }
        }
        form.started = started;
        form
    }

    /// Its own settings from `base`, an operation's parameters or the defaults of its kind's forms: what is there was typed
    /// or chosen, and what is not follows the tool.
    fn fill(&mut self, base: &Value) {
        let number = |key: &str| base[key].as_f64();
        (self.stepdown, self.typed_stepdown) = number("stepdown").map_or((0.0, false), |v| (v, true));
        (self.rpm, self.typed_rpm) = number("rpm").map_or((0.0, false), |v| (v, true));
        (self.feed, self.typed_feed) = number("feed").map_or((0.0, false), |v| (v, true));
    }

    /// The form for changing the slot operation `id`, on the slots it has; why not, when the
    /// design has no such slot operation.
    pub fn edit(app: &SolveApp, id: &str) -> Result<SlotForm, String> {
        let (setup, name, tool, kind, base) = kept_operation(app, id)?;
        if kind != "slot" {
            return Err(format!("operation {id} is not a slot operation"));
        }
        let number = |key: &str| base[key].as_f64();
        let mut form = SlotForm::new(app);
        form.setups = vec![setup];
        form.setup = 0;
        (form.tool, form.picked_tool) = (super::kept_tool(&form.tools, tool)?, true);
        (form.bottom, form.typed_bottom) = number("bottom").map_or((0.0, false), |v| (v, true));
        // An operation being changed starts from itself, never from the defaults.
        form.fill(&base);
        form.started = super::defaults::Started::Plain;
        form.heights = super::heights::HeightsForm::kept(app, id, [true; 4]);
        form.editing = Some(Edited { id: json!(id), title: name, base, ..super::Edited::default() });
        Ok(form)
    }

    /// The slots found, none while they could not be.
    pub fn slots(&self) -> &[FoundSlot] {
        self.found.get().map_or(&[], |(_, found)| found.as_slice())
    }

    /// Whether the choices start with all the slots at once: when more than one was found.
    fn offers_all(&self) -> bool {
        self.slots().len() > 1
    }

    /// The slots the choice picked stands for: all of them, one, or the several picked on the
    /// model.
    pub fn picked(&self) -> Vec<&FoundSlot> {
        let all = self.slots();
        if !self.picks.is_empty() {
            return self.picks.iter().filter_map(|at| all.get(*at)).collect();
        }
        match (self.offers_all(), self.slot) {
            (true, 0) => all.iter().collect(),
            (true, choice) => all.get(choice - 1).into_iter().collect(),
            (false, choice) => all.get(choice).into_iter().collect(),
        }
    }

    /// Whether the last click on the model was on no slot.
    #[cfg(test)]
    pub fn pick_missed(&self) -> bool {
        self.clicked.missed()
    }

    /// Where the slots to cut end, when they all end at one height: the slots picked as they
    /// were found, or, for an operation being changed, as it was last worked out.
    fn common_bottom(&self) -> Option<f64> {
        let mut bottoms: Vec<f64> = match &self.editing {
            None => self.picked().iter().map(|slot| slot.bottom).collect(),
            Some(_) => {
                let (_, preview) = self.worked.get()?;
                preview.numbers.get("levels")?.as_array()?.iter().filter_map(|levels| levels.as_array()?.last()?.as_f64()).collect()
            }
        };
        let first = bottoms.pop()?;
        bottoms.iter().all(|other| (other - first).abs() <= 1e-6).then_some(first)
    }

    /// What is missing before a slot can be cut, if anything.
    pub fn missing(&self) -> Option<&'static str> {
        if self.setups.is_empty() {
            Some(tr("manufacture.no_setup"))
        } else if self.tools.is_empty() {
            Some(tr("manufacture.no_tool_for_contour"))
        } else if self.editing.is_none() && self.found.result.as_ref().is_ok_and(Vec::is_empty) {
            Some(tr("manufacture.slot_none"))
        } else {
            None
        }
    }

    /// The tool that suits `slots`: the widest that is no wider than the narrowest of them, so
    /// that it goes into every one; else the narrowest there is, which then says why it does not.
    fn fitting_tool(&self, slots: &[&FoundSlot]) -> usize {
        let narrowest = slots.iter().map(|slot| slot.width).fold(f64::INFINITY, f64::min);
        let fits = super::starters(&self.tools).filter(|(_, tool)| tool.diameter <= narrowest + 1e-6).max_by(super::wider);
        fits.or(super::starters(&self.tools).min_by(super::narrower)).map_or(0, |(at, _)| at)
    }

    /// Whether the tool picked is wider than one of the slots picked.
    pub fn tool_too_wide(&self) -> bool {
        let too_wide = |tool: &ToolChoice| self.picked().iter().any(|slot| tool.diameter > slot.width + 1e-6);
        self.editing.is_none() && self.tools.get(self.tool).is_some_and(too_wide)
    }

    /// The `cam.op.slot` parameters: the point in each slot picked, and what was typed. What was
    /// not typed is left to the command, so it keeps following the tool. A slot operation being
    /// changed keeps its own slots and the rest as kept.
    pub fn params(&self) -> Value {
        let mut slot = match &self.editing {
            Some(edited) => edited.base.clone(),
            None => json!({"slots": self.picked().iter().map(|found| found.at).collect::<Vec<_>>()}),
        };
        set_or_clear(&mut slot, "bottom", self.typed_bottom.then_some(self.bottom));
        set_or_clear(&mut slot, "stepdown", self.typed_stepdown.then_some(self.stepdown));
        set_or_clear(&mut slot, "rpm", self.typed_rpm.then_some(self.rpm));
        set_or_clear(&mut slot, "feed", super::given_feed(self.typed_feed, self.feed_held, self.feed));
        super::with_heights(
            &self.heights,
            json!({
                "setup": self.setups.get(self.setup).map_or("", |s| s.id.as_str()),
                "tool": self.tools.get(self.tool).map_or(0, |t| t.reference),
                "slot": slot,
            }),
        )
    }

    /// Finds the setup's slots and works the slotting out, when the design or a field changed,
    /// and shows what was not typed as the slots and the tool give it.
    fn refresh(&mut self, app: &SolveApp) {
        // An operation being changed keeps its slots: nothing is looked for or suited to them.
        if self.editing.is_none() {
            let setup = self.setups.get(self.setup).map_or("", |s| s.id.as_str()).to_string();
            if self.found.find_beside(app, &json!({"id": setup}), {
                let setup = setup.clone();
                move |s| manufacture_slots(s, &setup)
            }) {
                // Other slots: the first choice again. A choice and the picks are places in the list.
                (self.slot, self.suited_to) = (0, None);
            }
            let choices = self.slots().len() + usize::from(self.offers_all()) + usize::from(!self.picks.is_empty());
            if self.found.get().is_some() {
                self.slot = self.slot.min(choices.saturating_sub(1));
            }
            let suited = self.suited_to.as_ref().is_some_and(|(choice, picks)| *choice == self.slot && *picks == self.picks);
            if !suited && !self.picked().is_empty() {
                // Other slots: their own bottom again, and the tool that suits them.
                self.typed_bottom = false;
                if !self.picked_tool {
                    self.tool = self.fitting_tool(&self.picked());
                }
                self.suited_to = Some((self.slot, self.picks.clone()));
            }
        }
        if !self.typed_bottom
            && let Some(bottom) = self.common_bottom()
        {
            self.bottom = bottom;
        }
        if !self.typed_stepdown {
            self.stepdown = self.tools.get(self.tool).map_or(self.stepdown, |tool| super::made_up(app, STEPDOWN_SHARE * tool.diameter));
        }
        // Nothing is worked out of what is still being looked for the first time (decision 0070 of the CAM work): the form
        // says it is working, and refuses nothing yet.
        if self.found.working().is_some() && self.found.get().is_none() {
            return;
        }
        // Twice: a feed held for each tooth follows the speed the first gives.
        for _ in 0..2 {
            super::HeldFeed::follow(&mut self.feed_held, &mut self.feed, self.rpm * super::flutes(&self.tools, self.tool));
            let params = self.params();
            if !self.worked.refresh_beside(app, &params, {
                let params = params.clone();
                move |s| manufacture_preview(s, "cam.op.slot", &params)
            }) {
                return;
            }
            self.error = None;
            if self.worked.result.is_err() {
                let (typed, shown) = ((self.typed_rpm, self.typed_feed), (self.rpm, self.feed));
                (self.rpm, self.feed) = super::unworked(&self.tools, self.tool, self.worked.tool, typed, shown);
            }
            if let Ok(preview) = &self.worked.result {
                if !self.typed_rpm {
                    self.rpm = preview.rpm.round();
                }
                if !self.typed_feed {
                    self.feed = preview.feed;
                }
            }
        }
    }

    /// A slot found, as the form offers it: its width, its length from end to end and its depth
    /// below the part's top ("10.00 × 50.00 × 6.00 mm"), or that it goes through the part.
    fn label(found: &FoundSlot, units: &str, decimals: u8) -> String {
        let width = length_number(found.width, units, decimals);
        let whole = found.length + found.width;
        if found.through {
            let length = format_length(whole, units, decimals);
            solidcraft_ui_text::format("manufacture.slot_label_through", &[("width", &width), ("length", &length)])
        } else {
            let (length, depth) = (length_number(whole, units, decimals), format_length(found.depth, units, decimals));
            solidcraft_ui_text::format("manufacture.slot_label", &[("width", &width), ("length", &length), ("depth", &depth)])
        }
    }

    /// The levels a slot would be cut in, as the form says them: for one slot, since each of
    /// several has its own.
    fn worked_out(&self, units: &str, decimals: u8) -> Option<String> {
        let (_, preview) = self.worked.get()?;
        let levels = preview.numbers.get("levels")?.as_array().filter(|each| each.len() == 1)?.first()?.as_array()?;
        let (top, bottom) = (preview.numbers.get("top")?.as_f64()?, levels.last()?.as_f64()?);
        let each = format_length((top - bottom) / levels.len().max(1) as f64, units, decimals);
        Some(solidcraft_ui_text::format("manufacture.contour_levels_value", &[("count", &levels.len().to_string()), ("depth", &each)]))
    }

    /// Runs the command: the form again, with the reason, when the slotting can't be worked out
    /// or the command refuses.
    pub fn accept(mut self, app: &mut SolveApp) -> Option<SlotForm> {
        self.refresh(app);
        if self.missing().is_some() || self.worked.result.is_err() {
            return Some(self);
        }
        let mut params = self.params();
        let made = match &self.editing {
            Some(edited) => super::run_edit(
                app,
                edited,
                json!({"id": edited.id, "tool": params["tool"], "heights": params.get("heights").cloned().unwrap_or_else(|| json!({})), "slot": params["slot"].take()}),
            ),
            None => app.run("cam.op.slot", params),
        };
        match made {
            Ok(_) => None,
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    pub(super) fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<SlotForm> {
        let mut tab = app.manufacture_workspace.form_tabs.get(TAB_OF).copied().unwrap_or_default();
        // A height waits for its point while its tab is open.
        if tab != Tab::Heights {
            self.heights.let_go();
        }
        // A point clicked on the model for one of its heights is that height's, not a pick of the form's own.
        self.heights.take_point(app, ctx);
        // With Geometry open, what is picked on the model is what is cut (decision 0030 of the CAM work): a choice
        // from the row's list forgets it, and a slot clicked is taken and worked out.
        let picks = self.editing.is_none();
        if picks {
            self.clicked.follow_row(app, self.slot, &mut self.picks);
        }
        self.refresh(app);
        if picks {
            let found = self.found.get().map(|(key, _)| key);
            let setup = self.setups.get(self.setup).map_or("", |s| s.id.as_str()).to_string();
            let count = self.slots().len();
            let on_slot = |app: &SolveApp, point| manufacture_slot_at(&app.session, &setup, point).ok().flatten();
            if tab == Tab::Geometry {
                if self.clicked.take(app, ctx, PICKED, found, count, on_slot, &mut self.slot, &mut self.picks) {
                    self.refresh(app);
                }
            } else if !self.heights.picking() {
                self.clicked.hold(app, ctx, PICKED);
            }
        }
        let picking = picks.then(|| self.clicked.says("manufacture.slot_pick_hint", "manufacture.slot_pick_missed"));
        let setup_labels: Vec<&str> = self.setups.iter().map(|s| s.label.as_str()).collect();
        let tool_labels = super::tool_labels(&self.tools);
        let tool_labels: Vec<&str> = tool_labels.iter().map(String::as_str).collect();
        // All of them first, when there is more than one; then each by its size; after them,
        // while several are picked on the model, the choice that stands for those.
        let all = solidcraft_ui_text::format("manufacture.slot_all", &[("count", &self.slots().len().to_string())]);
        let several = (!self.picks.is_empty()).then(|| {
            let (count, of) = (self.picks.len().to_string(), self.slots().len().to_string());
            solidcraft_ui_text::format("manufacture.picked_of", &[("count", &count), ("of", &of)])
        });
        let slot_labels: Vec<String> = self
            .offers_all()
            .then_some(all)
            .into_iter()
            .chain(self.slots().iter().map(|found| Self::label(found, units, decimals)))
            .chain(several)
            .collect();
        let slot_labels: Vec<&str> = slot_labels.iter().map(String::as_str).collect();
        let kept = self.editing.as_ref().map(|edited| {
            let count = edited.base["slots"].as_array().map_or(0, Vec::len).to_string();
            solidcraft_ui_text::format("manufacture.slot_kept", &[("count", &count)])
        });
        let missing = self.missing();
        let ready = missing.is_none() && self.worked.result.is_ok();
        let time = self.worked.get().map(|(_, preview)| minutes_seconds(preview.cut_minutes));
        let levels = self.worked_out(units, decimals);
        let too_wide = self.tool_too_wide();
        // One bottom to show: slots that end at different heights each keep their own.
        let one_bottom = self.typed_bottom || self.common_bottom().is_some();
        let changed = self.editing.is_none() && self.found.changed;
        let warnings = self.worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        let tabs = [(Tab::Tool, too_wide), (Tab::Geometry, changed), (Tab::Heights, false), (Tab::Passes, false)]
            .map(|(tab, look)| (tab, look || form_tabs::warned(&warnings, tab)));
        // The setup picked is the one the viewport draws, so the slot is seen on its own stock.
        if self.drawn_setup != Some(self.setup)
            && let Some(picked) = self.setups.get(self.setup)
        {
            app.manufacture_workspace.active_setup = Some(picked.id.clone());
            self.drawn_setup = Some(self.setup);
        }
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (title, ok) = window_words(&self.editing, "cmd.cam_op_slot");
        let (mut new_tool, mut forget) = (false, false);
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_slot"), "cam_slot", &title)
            .placed(pivot, at)
            .cards(FORM_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), Some(tr("manufacture.save_defaults")))
            .show(ctx, ready, |ui| {
                if let Some(missing) = missing {
                    // An operation stays in its setup: the row is a choice only for a new one.
                    match (&self.editing, setup_labels.first()) {
                        (Some(_), Some(label)) => {
                            ui_kit::value_row(ui, tr("manufacture.field_setup"), label);
                        }
                        _ if !setup_labels.is_empty() => {
                            ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_slot_setup", &mut self.setup, &setup_labels);
                        }
                        _ => {}
                    }
                    ui_kit::text(ui, missing, ui_kit::Text::Note("manufacture_slot_missing"));
                    // With no tool to cut with, one can be made here and the form comes back with it.
                    if self.tools.is_empty() {
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                    }
                    return;
                }
                form_tabs::page(ui, &mut tab, &tabs, |ui, tab| match tab {
                    Tab::Tool => {
                        form_tabs::group(ui, "manufacture.group_tool");
                        let tool = self.tool;
                        helped(ui, "manufacture.help_tool", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.field_tool"), "manufacture_slot_tool", &mut self.tool, &tool_labels)
                        });
                        self.picked_tool |= self.tool != tool;
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                        let flutes = Some(super::flutes(&self.tools, self.tool));
                        let (rpm, feed) = speed_and_feed(ui, &mut self.rpm, (&mut self.feed, &mut self.feed_held), flutes, units);
                        self.typed_rpm |= rpm;
                        self.typed_feed |= feed;
                    }
                    Tab::Geometry => {
                        form_tabs::group(ui, "manufacture.group_what_to_cut");
                        // An operation stays in its setup: the row is a choice only for a new one.
                        helped(ui, "manufacture.help_setup", |ui| match (&self.editing, setup_labels.first()) {
                            (Some(_), Some(label)) => ui_kit::value_row(ui, tr("manufacture.field_setup"), label),
                            _ => ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_slot_setup", &mut self.setup, &setup_labels),
                        });
                        helped(ui, "manufacture.help_slot_choice", |ui| match &kept {
                            Some(kept) => ui_kit::value_row(ui, tr("manufacture.slot_choice"), kept),
                            None => ui_kit::choice_row(ui, tr("manufacture.slot_choice"), "manufacture_slot_choice", &mut self.slot, &slot_labels),
                        });
                        if let Some(picking) = picking {
                            said(ui, picking);
                        }
                        said(ui, tr("manufacture.slot_note"));
                    }
                    Tab::Heights => {
                        form_tabs::group(ui, "manufacture.group_heights");
                        if self.heights.replaces_bottom() {
                            said(ui, tr("manufacture.contour_bottom_replaced"));
                        } else if one_bottom {
                            self.typed_bottom |= helped(ui, "manufacture.help_slot_bottom", |ui| {
                                ui_kit::row(ui, tr("manufacture.contour_bottom"), |ui| ui_kit::length_field(ui, &mut self.bottom, units, decimals))
                            })
                            .changed();
                        }
                        self.heights.rows(ui, units, decimals, self.worked.get().map(|(_, preview)| super::heights::Seen::of(preview)).as_ref());
                    }
                    Tab::Passes => {
                        form_tabs::group(ui, "manufacture.group_stepdown");
                        self.typed_stepdown |= helped(ui, "manufacture.help_stepdown", |ui| {
                            ui_kit::row(ui, tr("manufacture.face_stepdown"), |ui| ui_kit::length_field(ui, &mut self.stepdown, units, decimals))
                        })
                        .changed();
                    }
                    Tab::Linking => {}
                });
                form_tabs::below(ui, |ui| {
                    if too_wide {
                        form_tabs::to_do(ui, &mut tab, Tab::Tool, tr("manufacture.slot_tool_wide"));
                    }
                    if changed {
                        form_tabs::to_do(ui, &mut tab, Tab::Geometry, tr("manufacture.found_changed"));
                    }
                    let facts: Vec<(&str, &str)> =
                        [(tr("manufacture.contour_levels"), levels.as_deref()), (tr("manufacture.face_time"), time.as_deref())]
                            .into_iter()
                            .filter_map(|(name, value)| value.map(|value| (name, value)))
                            .collect();
                    forget = super::defaults::line(ui, &self.started);
                    form_tabs::strip(ui, &mut tab, &warnings, &facts, self.worked.working().or(self.found.working()));
                    for note in self.worked.get().map(|(_, preview)| preview.notes.as_slice()).unwrap_or_default() {
                        let note = super::in_units(ui, note);
                        said(ui, &note);
                    }
                    if ready {
                        ui_kit::text(ui, preview_note(&self.editing), ui_kit::Text::Note("manufacture_slot_preview_note"));
                    }
                    refusal(ui, self.error.as_deref().or(self.found.trouble()).or(self.worked.trouble()));
                });
            });
        app.manufacture_workspace.form_tabs.insert(TAB_OF, tab);
        if new_tool {
            let kind = "flat_end_mill";
            super::new_tool_for(app, super::Dialog::Slot(self), kind);
            return None;
        }
        if forget {
            super::defaults::forget(app, "slot", tr("cmd.cam_op_slot"));
            self.started = super::defaults::Started::Plain;
        }
        match action {
            ui_kit::Action::Ok => self.accept(app),
            // Kept as the defaults of its kind's forms; the form stays open.
            ui_kit::Action::Apply => {
                super::defaults::save(app, "slot", "slot", tr("cmd.cam_op_slot"), &self.params());
                Some(self)
            }
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}
