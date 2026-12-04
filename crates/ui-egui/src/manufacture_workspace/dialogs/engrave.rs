//! Engrave's form (decision 0032 of the CAM work): the tool's centre along the drawn curves of
//! a sketch, a little below the face they are drawn on. It builds the parameters of
//! `cam.op.engrave` (of `cam.op.edit` for an engraving being changed) and shows what they would
//! cut before OK, as the other operations' forms do.
use serde_json::{Value, json};
use solidcraft_engine::cmd::{FoundSketch, OperationPreview, ToolChoice, manufacture_preview, manufacture_sketches, manufacture_tools};
use solidcraft_engine::doc::display_units::format_length;
use solidcraft_ui_text::tr;

use super::form_tabs::{self, FORM_CARDS, Tab, helped, said};
use super::{
    Edited, SetupChoice, Worked, kept_operation, minutes_seconds, preview_note, refusal, set_or_clear, setups, speed_and_feed, window_words,
};
use crate::SolveApp;
use crate::ui_kit;

/// Its name among the forms whose open tab is kept.
const TAB_OF: &str = "engrave";
/// How deep an engraving goes when no depth is typed, mm (the engine's own default, shown in
/// the field).
const DEPTH: f64 = 0.2;

/// Engrave: a sketch's curves, followed.
pub(crate) struct EngraveForm {
    setups: Vec<SetupChoice>,
    tools: Vec<ToolChoice>,
    pub setup: usize,
    pub tool: usize,
    /// The sketches the setup can engrave: those that face the tool and have drawn curves.
    sketches: Worked<Vec<FoundSketch>>,
    /// The names the row offers, as it last did: theirs, after one kept that is not among them.
    offered: Vec<String>,
    /// Which of those it is, and its name: the name is what the engraving keeps, so a sketch that
    /// is no longer there (one being changed that was renamed or turned away) is still said.
    pub sketch: usize,
    pub sketch_name: String,
    /// The choice as the name last left it: another one since is the row's own.
    left_at: usize,
    /// How deep the tool's tip goes, mm: 0.2 until it is typed.
    pub depth: f64,
    pub typed_depth: bool,
    /// Spindle speed, rev/min, and cutting feed, mm/min: what the tool's cutting data gives for
    /// it, until typed.
    pub rpm: f64,
    pub feed: f64,
    pub typed_rpm: bool,
    pub typed_feed: bool,
    /// The feed typed for each tooth, when that was typed last: it is held.
    pub feed_held: Option<super::HeldFeed>,
    /// The engraving these parameters would make.
    pub(super) worked: Worked<OperationPreview>,
    /// The setup of the list the viewport was last told to draw.
    drawn_setup: Option<usize>,
    /// The engraving being changed, when the form changes one: its `engrave` parameters as kept.
    pub(super) editing: Option<Edited>,
    pub error: Option<String>,
    /// Its heights (decision 0037 of the CAM work).
    pub heights: super::heights::HeightsForm,
    /// Whether it started from the defaults kept for its kind's forms (decision 0071 of the CAM work).
    pub(super) started: super::defaults::Started,
}

impl EngraveForm {
    /// Takes the tool called `reference`, just made with Add Tool opened from this form: the
    /// tools that can cut it again, with that one picked.
    pub(super) fn take_tool(&mut self, app: &SolveApp, reference: u32) {
        self.tools = manufacture_tools(&app.session.doc, "engrave");
        if let Some(at) = self.tools.iter().position(|t| t.reference == reference) {
            self.tool = at;
        }
    }

    /// For the setup the viewport draws, the first sketch it can engrave and the first tool that
    /// can engrave.
    pub fn new(app: &SolveApp) -> EngraveForm {
        let (setups, setup) = setups(app);
        // 0.008 in.
        let (depth, typed_depth) = super::starting(&crate::manufacture_workspace::units(app), DEPTH, 0.2032);
        let tools = manufacture_tools(&app.session.doc, "engrave");
        let tool = super::starters(&tools).next().map_or(0, |(at, _)| at);
        let mut form = EngraveForm {
            setups,
            tools,
            setup,
            tool,
            sketches: Worked::new(),
            offered: Vec::new(),
            sketch: 0,
            sketch_name: String::new(),
            left_at: 0,
            depth,
            typed_depth,
            rpm: 0.0,
            feed: 0.0,
            typed_rpm: false,
            typed_feed: false,
            feed_held: None,
            worked: Worked::new(),
            drawn_setup: None,
            editing: None,
            heights: super::heights::HeightsForm::new([true, true, true, false]),
            error: None,
            started: super::defaults::Started::Plain,
        };
        // A new form starts from the defaults kept for its kind's forms, where there are some.
        let (started, kept) = super::defaults::start(app, "engrave");
        if let Some(kept) = kept {
            form.fill(&kept.values);
            if let Some(heights) = &kept.heights {
                form.heights = super::heights::HeightsForm::from_value(heights, [true, true, true, false]);
            }
        }
        form.started = started;
        form
    }

    /// Its own settings from `base`, an operation's parameters or the defaults of its kind's forms: what is there was typed
    /// or chosen, and what is not follows the tool.
    fn fill(&mut self, base: &Value) {
        let number = |key: &str| base[key].as_f64();
        (self.depth, self.typed_depth) = number("depth").map_or((DEPTH, false), |v| (v, true));
        (self.rpm, self.typed_rpm) = number("rpm").map_or((0.0, false), |v| (v, true));
        (self.feed, self.typed_feed) = number("feed").map_or((0.0, false), |v| (v, true));
    }

    /// The form for changing the engraving `id`, in the setup it is in; why not, when the design
    /// has no such engraving.
    pub fn edit(app: &SolveApp, id: &str) -> Result<EngraveForm, String> {
        let (setup, name, tool, kind, base) = kept_operation(app, id)?;
        if kind != "engrave" {
            return Err(format!("operation {id} is not an engraving"));
        }
        let mut form = EngraveForm::new(app);
        form.setups = vec![setup];
        form.setup = 0;
        form.tool = super::kept_tool(&form.tools, tool)?;
        form.sketch_name = base["sketch"].as_str().unwrap_or_default().to_string();
        // An operation being changed starts from itself, never from the defaults.
        form.fill(&base);
        form.started = super::defaults::Started::Plain;
        form.heights = super::heights::HeightsForm::kept(app, id, [true, true, true, false]);
        form.editing = Some(Edited { id: json!(id), title: name, base, ..super::Edited::default() });
        Ok(form)
    }

    /// The sketches offered, when they have been found.
    pub fn sketches(&self) -> &[FoundSketch] {
        self.sketches.get().map_or(&[], |(_, found)| found.as_slice())
    }

    /// What is missing before an engraving can be made, if anything.
    pub fn missing(&self) -> Option<&'static str> {
        if self.setups.is_empty() {
            Some(tr("manufacture.no_setup"))
        } else if self.tools.is_empty() {
            Some(tr("manufacture.no_tool_for_engrave"))
        } else if self.sketch_name.is_empty() {
            Some(tr("manufacture.engrave_none"))
        } else {
            None
        }
    }

    /// The `cam.op.engrave` parameters. What was not typed is left to the command: the depth
    /// its own, the speed and feed the tool's cutting data. An engraving being changed starts
    /// from its parameters as kept, so what the form does not show (a surface of its own) stays.
    pub fn params(&self) -> Value {
        let mut engrave = self.editing.as_ref().map_or_else(|| json!({}), |edited| edited.base.clone());
        engrave["sketch"] = json!(self.sketch_name);
        set_or_clear(&mut engrave, "depth", self.typed_depth.then_some(self.depth));
        set_or_clear(&mut engrave, "rpm", self.typed_rpm.then_some(self.rpm));
        set_or_clear(&mut engrave, "feed", super::given_feed(self.typed_feed, self.feed_held, self.feed));
        super::with_heights(
            &self.heights,
            json!({
                "setup": self.setups.get(self.setup).map_or("", |s| s.id.as_str()),
                "tool": self.tools.get(self.tool).map_or(0, |t| t.reference),
                "engrave": engrave,
            }),
        )
    }

    /// Finds the setup's sketches and works the engraving out, if its parameters or the design
    /// changed, and shows the numbers that were not typed as it gives them.
    fn refresh(&mut self, app: &SolveApp) {
        self.depth = self.depth.max(0.0);
        let setup = self.setups.get(self.setup).map_or("", |s| s.id.as_str()).to_string();
        self.sketches.refresh(app, &json!(setup), || manufacture_sketches(&app.session, &setup));
        // The row's own choice names the sketch, by the names it showed; else the name says which
        // row it is, and with no name yet the first sketch is the one.
        let mut names: Vec<String> = self.sketches().iter().map(|sketch| sketch.name.clone()).collect();
        if self.sketch != self.left_at {
            if let Some(name) = self.offered.get(self.sketch).or(names.get(self.sketch)) {
                self.sketch_name = name.clone();
            }
        } else if self.sketch_name.is_empty()
            && let Some(first) = names.first()
        {
            self.sketch_name = first.clone();
        }
        if !self.sketch_name.is_empty() && !names.contains(&self.sketch_name) {
            names.insert(0, self.sketch_name.clone());
        }
        self.sketch = names.iter().position(|name| *name == self.sketch_name).unwrap_or(0);
        (self.left_at, self.offered) = (self.sketch, names);
        // Twice: a feed held for each tooth follows the speed the first gives.
        for _ in 0..2 {
            super::HeldFeed::follow(&mut self.feed_held, &mut self.feed, self.rpm * super::flutes(&self.tools, self.tool));
            let params = self.params();
            if !self.worked.refresh_beside(app, &params, {
                let params = params.clone();
                move |s| manufacture_preview(s, "cam.op.engrave", &params)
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

    /// Runs the command: the form again, with the reason, when the engraving can't be worked out
    /// or the command refuses.
    pub fn accept(mut self, app: &mut SolveApp) -> Option<EngraveForm> {
        self.refresh(app);
        if self.missing().is_some() || self.worked.result.is_err() {
            return Some(self);
        }
        let mut params = self.params();
        let made = match &self.editing {
            Some(edited) => super::run_edit(
                app,
                edited,
                json!({"id": edited.id, "tool": params["tool"], "heights": params.get("heights").cloned().unwrap_or_else(|| json!({})), "engrave": params["engrave"].take()}),
            ),
            None => app.run("cam.op.engrave", params),
        };
        match made {
            Ok(_) => None,
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    pub(super) fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<EngraveForm> {
        let mut tab = app.manufacture_workspace.form_tabs.get(TAB_OF).copied().unwrap_or_default();
        // A height waits for its point while its tab is open.
        if tab != Tab::Heights {
            self.heights.let_go();
        }
        // A point clicked on the model for one of its heights is that height's, not a pick of the form's own.
        self.heights.take_point(app, ctx);
        self.refresh(app);
        let setup_labels: Vec<&str> = self.setups.iter().map(|s| s.label.as_str()).collect();
        let tool_labels = super::tool_labels(&self.tools);
        let tool_labels: Vec<&str> = tool_labels.iter().map(String::as_str).collect();
        let offered = self.offered.clone();
        let sketch_labels: Vec<&str> = offered.iter().map(String::as_str).collect();
        let missing = self.missing();
        let ready = missing.is_none() && self.worked.result.is_ok();
        let number = |key: &str| self.worked.get().and_then(|(_, preview)| preview.numbers.get(key)?.as_f64());
        let length = number("length").map(|v| format_length(v, units, decimals));
        let width = number("width").map(|v| format_length(v, units, decimals));
        let time = self.worked.get().map(|(_, preview)| minutes_seconds(preview.cut_minutes));
        // The setup picked is the one the viewport draws, so the engraving is seen on its own stock.
        if self.drawn_setup != Some(self.setup)
            && let Some(picked) = self.setups.get(self.setup)
        {
            app.manufacture_workspace.active_setup = Some(picked.id.clone());
            self.drawn_setup = Some(self.setup);
        }
        // What to check, said below the rows whichever tab is open, and the tabs it is in. (An
        // engraving has nothing to choose of its passes.)
        let warnings = self.worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        let tabs = [Tab::Tool, Tab::Geometry, Tab::Heights].map(|tab| (tab, form_tabs::warned(&warnings, tab)));
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (title, ok) = window_words(&self.editing, "cmd.cam_op_engrave");
        let (mut new_tool, mut forget) = (false, false);
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_engrave"), "cam_engrave", &title)
            .placed(pivot, at)
            .cards(FORM_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), Some(tr("manufacture.save_defaults")))
            .show(ctx, ready, |ui| {
                if let Some(missing) = missing {
                    ui_kit::text(ui, missing, ui_kit::Text::Note("manufacture_engrave_missing"));
                    // With no tool to cut with, one can be made here and the form comes back with it.
                    if self.tools.is_empty() {
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                    }
                    return;
                }
                form_tabs::page(ui, &mut tab, &tabs, |ui, tab| match tab {
                    Tab::Tool => {
                        form_tabs::group(ui, "manufacture.group_tool");
                        helped(ui, "manufacture.help_tool", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.field_tool"), "manufacture_engrave_tool", &mut self.tool, &tool_labels)
                        });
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
                            _ => ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_engrave_setup", &mut self.setup, &setup_labels),
                        });
                        helped(ui, "manufacture.help_engrave_sketch", |ui| {
                            let label = tr("manufacture.engrave_sketch");
                            ui_kit::choice_row(ui, label, "manufacture_engrave_sketch", &mut self.sketch, &sketch_labels)
                        });
                        said(ui, tr("manufacture.engrave_note"));
                    }
                    Tab::Heights => {
                        form_tabs::group(ui, "manufacture.group_heights");
                        self.typed_depth |= helped(ui, "manufacture.help_engrave_depth", |ui| {
                            ui_kit::row(ui, tr("manufacture.engrave_depth"), |ui| ui_kit::length_field(ui, &mut self.depth, units, decimals))
                        })
                        .changed();
                        self.heights.rows(ui, units, decimals, self.worked.get().map(|(_, preview)| super::heights::Seen::of(preview)).as_ref());
                    }
                    Tab::Passes | Tab::Linking => {}
                });
                form_tabs::below(ui, |ui| {
                    let facts: Vec<(&str, &str)> = [
                        (tr("manufacture.engrave_length"), length.as_deref()),
                        (tr("manufacture.engrave_width"), width.as_deref()),
                        (tr("manufacture.face_time"), time.as_deref()),
                    ]
                    .into_iter()
                    .filter_map(|(name, value)| value.map(|value| (name, value)))
                    .collect();
                    forget = super::defaults::line(ui, &self.started);
                    form_tabs::strip(ui, &mut tab, &warnings, &facts, self.worked.working());
                    for note in self.worked.get().map(|(_, preview)| preview.notes.as_slice()).unwrap_or_default() {
                        let note = super::in_units(ui, note);
                        said(ui, &note);
                    }
                    if ready {
                        ui_kit::text(ui, preview_note(&self.editing), ui_kit::Text::Note("manufacture_engrave_preview_note"));
                    }
                    refusal(ui, self.error.as_deref().or(self.worked.trouble()));
                });
            });
        app.manufacture_workspace.form_tabs.insert(TAB_OF, tab);
        if new_tool {
            let kind = "chamfer_mill";
            super::new_tool_for(app, super::Dialog::Engrave(self), kind);
            return None;
        }
        if forget {
            super::defaults::forget(app, "engrave", tr("cmd.cam_op_engrave"));
            self.started = super::defaults::Started::Plain;
        }
        match action {
            ui_kit::Action::Ok => self.accept(app),
            // Kept as the defaults of its kind's forms; the form stays open.
            ui_kit::Action::Apply => {
                super::defaults::save(app, "engrave", "engrave", tr("cmd.cam_op_engrave"), &self.params());
                Some(self)
            }
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}
