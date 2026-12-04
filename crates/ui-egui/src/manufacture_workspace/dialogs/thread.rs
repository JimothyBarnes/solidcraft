//! Thread Mill's form (decision 0034 of the CAM work): internal threads cut by going round
//! drilled holes with a thread mill. It offers the holes Drill offers, a group at a time, builds
//! the parameters of `cam.op.thread` (of `cam.op.edit` for a thread mill operation being
//! changed) and shows what they would cut before OK, as the other operations' forms do.
use serde_json::{Value, json};
use solidcraft_engine::cmd::{
    HoleBottom, HoleGroup, OperationPreview, ToolChoice, manufacture_holes, manufacture_preview, manufacture_thread_size, manufacture_tools,
};
use solidcraft_engine::doc::display_units::format_length;
use solidcraft_ui_text::tr;

use super::form_tabs::{self, FORM_CARDS, Tab, helped, said};
use super::{
    Edited, SetupChoice, Worked, group_label, kept_operation, labels, minutes_seconds, preview_note, refusal, set_or_clear, setups, speed_and_feed,
    window_words, word,
};
use crate::SolveApp;
use crate::manufacture_workspace::picking;
use crate::ui_kit;

/// Which way the thread turns: the command's word and the label.
const HANDS: [(&str, &str); 2] = [("right", "manufacture.thread_hand_right"), ("left", "manufacture.thread_hand_left")];
/// How many passes the thread's depth is taken in until another number is picked: the engine's
/// own default.
const PASSES: u32 = 2;
/// Its name among the forms whose open tab is kept.
const TAB_OF: &str = "thread";

/// Thread Mill: round holes found on the model, a group at a time.
pub(crate) struct ThreadForm {
    setups: Vec<SetupChoice>,
    tools: Vec<ToolChoice>,
    pub setup: usize,
    /// The holes the setup picked has, in groups, as the engine found them.
    found: Worked<Vec<HoleGroup>>,
    pub group: usize,
    /// The holes of the group picked on the model, when they are not all of them.
    pub holes: picking::HolePicks,
    /// The group and the tool the thread's pitch, size and depth were last suggested for.
    suited_to: Option<(usize, usize)>,
    pub tool: usize,
    /// The thread's pitch, mm: the tool's own until typed, and 0 until then where it has none.
    pub pitch: f64,
    pub typed_pitch: bool,
    /// The thread's major diameter, mm: the size the holes are drilled for at that pitch
    /// ([`manufacture_thread_size`]) until typed.
    pub diameter: f64,
    pub typed_diameter: bool,
    /// How far down from the holes' top the thread goes, mm: all of a hole that goes through,
    /// one pitch short of the bottom of one that does not, until typed.
    pub depth: f64,
    pub typed_depth: bool,
    pub passes: u32,
    /// Which of [`HANDS`].
    pub hand: usize,
    /// Spindle speed, rev/min, and the feed at the cutting edge, mm/min: what the tool's
    /// cutting data gives for it, until typed.
    pub rpm: f64,
    pub feed: f64,
    pub typed_rpm: bool,
    pub typed_feed: bool,
    /// The feed typed for each tooth, when that was typed last: it is held.
    pub feed_held: Option<super::HeldFeed>,
    /// The threads these parameters would make.
    pub(super) worked: Worked<OperationPreview>,
    /// The setup of the list the viewport was last told to draw.
    drawn_setup: Option<usize>,
    /// The operation being changed, when the form changes one: its `thread` parameters as kept.
    pub(super) editing: Option<Edited>,
    pub error: Option<String>,
    /// Its heights (decision 0037 of the CAM work).
    pub heights: super::heights::HeightsForm,
    /// Whether it started from the defaults kept for its kind's forms (decision 0071 of the CAM work).
    pub(super) started: super::defaults::Started,
}

impl ThreadForm {
    /// Takes the tool called `reference`, just made with Add Tool opened from this form: the
    /// tools that can cut it again, with that one picked.
    pub(super) fn take_tool(&mut self, app: &SolveApp, reference: u32) {
        self.tools = manufacture_tools(&app.session.doc, "thread");
        if let Some(at) = self.tools.iter().position(|t| t.reference == reference) {
            self.tool = at;
        }
    }

    /// For the setup the viewport draws, its largest group of holes and the first thread mill, if
    /// there is one.
    pub fn new(app: &SolveApp) -> ThreadForm {
        let (setups, setup) = setups(app);
        let tools = manufacture_tools(&app.session.doc, "thread");
        let tool = super::starters(&tools).next().map_or(0, |(at, _)| at);
        let mut form = ThreadForm {
            setups,
            tools,
            setup,
            found: Worked::new(),
            group: 0,
            holes: picking::HolePicks::new(),
            suited_to: None,
            tool,
            pitch: 0.0,
            typed_pitch: false,
            diameter: 0.0,
            typed_diameter: false,
            depth: 0.0,
            typed_depth: false,
            passes: PASSES,
            hand: 0,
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
        let (started, kept) = super::defaults::start(app, "thread");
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
        self.passes = base["passes"].as_u64().and_then(|passes| u32::try_from(passes).ok()).unwrap_or(PASSES);
        self.hand = HANDS.iter().position(|hand| Some(hand.0) == base["hand"].as_str()).unwrap_or(0);
        (self.rpm, self.typed_rpm) = number("rpm").map_or((0.0, false), |v| (v, true));
        (self.feed, self.typed_feed) = number("feed").map_or((0.0, false), |v| (v, true));
    }

    /// The form for changing the thread mill operation `id`, in the setup it is in; why not,
    /// when the design has no such operation. Its holes stay the ones it has.
    pub fn edit(app: &SolveApp, id: &str) -> Result<ThreadForm, String> {
        let (setup, name, tool, kind, base) = kept_operation(app, id)?;
        if kind != "thread" {
            return Err(format!("operation {id} is not a thread mill operation"));
        }
        let number = |key: &str| base[key].as_f64();
        let mut form = ThreadForm::new(app);
        form.setups = vec![setup];
        form.setup = 0;
        form.tool = super::kept_tool(&form.tools, tool)?;
        (form.pitch, form.typed_pitch) = number("pitch").map_or((0.0, false), |v| (v, true));
        (form.diameter, form.typed_diameter) = (number("diameter").unwrap_or(0.0), true);
        (form.depth, form.typed_depth) = (number("depth").unwrap_or(0.0), true);
        // An operation being changed starts from itself, never from the defaults.
        form.fill(&base);
        form.started = super::defaults::Started::Plain;
        form.heights = super::heights::HeightsForm::kept(app, id, [true; 4]);
        form.editing = Some(Edited { id: json!(id), title: name, base, ..super::Edited::default() });
        Ok(form)
    }

    /// What is missing before threads can be milled, if anything.
    pub fn missing(&self) -> Option<&'static str> {
        if self.setups.is_empty() {
            Some(tr("manufacture.no_setup"))
        } else if self.tools.is_empty() {
            Some(tr("manufacture.no_tool_for_thread"))
        } else {
            None
        }
    }

    /// The groups of holes found, none while they could not be.
    pub fn groups(&self) -> &[HoleGroup] {
        self.found.get().map_or(&[], |(_, groups)| groups.as_slice())
    }

    fn picked(&self) -> Option<&HoleGroup> {
        self.groups().get(self.group)
    }

    /// The pitch of the tool picked, mm, where it has one.
    fn own_pitch(&self) -> Option<f64> {
        self.tools.get(self.tool).and_then(|tool| tool.pitch)
    }

    /// The `cam.op.thread` parameters: the middle of each hole of the group, their top, the
    /// thread's size and depth, and what was picked or typed. An operation being changed starts
    /// from its parameters as kept, so its holes and what the form does not show stay.
    pub fn params(&self) -> Value {
        let mut thread = self.editing.as_ref().map_or_else(|| json!({}), |edited| edited.base.clone());
        if self.editing.is_none()
            && let Some(group) = self.picked()
        {
            thread["holes"] = json!(self.holes.of(group));
            thread["top"] = json!(group.top);
        }
        set_or_clear(&mut thread, "pitch", self.typed_pitch.then_some(self.pitch));
        thread["diameter"] = json!(self.diameter);
        thread["depth"] = json!(self.depth);
        // Only what is other than usual is written: a whole number of passes, a left hand.
        if let Some(kept) = thread.as_object_mut() {
            kept.remove("passes");
            kept.remove("hand");
        }
        if self.passes != PASSES {
            thread["passes"] = json!(self.passes);
        }
        if word(&HANDS, self.hand) == "left" {
            thread["hand"] = json!("left");
        }
        set_or_clear(&mut thread, "rpm", self.typed_rpm.then_some(self.rpm));
        set_or_clear(&mut thread, "feed", super::given_feed(self.typed_feed, self.feed_held, self.feed));
        super::with_heights(
            &self.heights,
            json!({
                "setup": self.setups.get(self.setup).map_or("", |s| s.id.as_str()),
                "tool": self.tools.get(self.tool).map_or(0, |t| t.reference),
                "thread": thread,
            }),
        )
    }

    /// Finds the setup's holes and works the threads out, when the design or a field changed,
    /// and shows what was not typed as the holes and the tool give it.
    fn refresh(&mut self, app: &SolveApp) {
        (self.diameter, self.depth, self.passes) = (self.diameter.max(0.0), self.depth.max(0.0), self.passes.clamp(1, 20));
        // No pitch typed is the tool's own.
        self.typed_pitch &= self.pitch > 0.0;
        if self.editing.is_none() {
            let setup = self.setups.get(self.setup).map_or("", |s| s.id.as_str()).to_string();
            if self.found.find_beside(app, &json!(setup), {
                let setup = setup.clone();
                move |s| manufacture_holes(s, &setup)
            }) {
                // Other holes: start from their largest group again.
                (self.group, self.suited_to) = (0, None);
            }
            if self.found.get().is_some() && self.group >= self.groups().len() {
                self.group = 0;
            }
            if self.suited_to != Some((self.group, self.tool)) {
                // Other holes or another tool: the thread they suggest, again.
                (self.suited_to, self.typed_pitch) = (Some((self.group, self.tool)), false);
                (self.typed_diameter, self.typed_depth) = (false, false);
            }
        }
        if !self.typed_pitch {
            self.pitch = self.own_pitch().unwrap_or(0.0);
        }
        if self.editing.is_none() {
            let pitch = self.pitch;
            // With no pitch there is no size to suggest: not the one of other holes or another tool.
            if !self.typed_diameter {
                self.diameter = 0.0;
            }
            if let Some(group) = self.picked().cloned().filter(|_| pitch > 0.0) {
                if !self.typed_diameter {
                    self.diameter = manufacture_thread_size(group.diameter, pitch);
                }
                if !self.typed_depth {
                    self.depth = match group.bottom {
                        HoleBottom::Through => group.depth,
                        HoleBottom::Flat | HoleBottom::Point => (group.depth - pitch).max(0.5 * group.depth),
                    };
                }
            }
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
                move |s| manufacture_preview(s, "cam.op.thread", &params)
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

    /// Runs the command: the form again, with the reason, when the threads can't be worked out
    /// or the command refuses.
    pub fn accept(mut self, app: &mut SolveApp) -> Option<ThreadForm> {
        self.refresh(app);
        if self.missing().is_some() || (self.editing.is_none() && self.picked().is_none()) || self.worked.result.is_err() {
            return Some(self);
        }
        let mut params = self.params();
        let made = match &self.editing {
            Some(edited) => super::run_edit(
                app,
                edited,
                json!({"id": edited.id, "tool": params["tool"], "heights": params.get("heights").cloned().unwrap_or_else(|| json!({})), "thread": params["thread"].take()}),
            ),
            None => app.run("cam.op.thread", params),
        };
        match made {
            Ok(_) => None,
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    pub(super) fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<ThreadForm> {
        let mut tab = app.manufacture_workspace.form_tabs.get(TAB_OF).copied().unwrap_or_default();
        // A height waits for its point while its tab is open.
        if tab != Tab::Heights {
            self.heights.let_go();
        }
        // A point clicked on the model for one of its heights is that height's, not a pick of the form's own.
        self.heights.take_point(app, ctx);
        // With Geometry open, what is picked on the model is what is threaded (decision 0030 of the
        // CAM work): a group chosen from the row's list forgets it, and a hole clicked is taken and
        // worked out. With another tab open a click is taken, and nothing is done with it.
        let (choosing, busy) = (tab == Tab::Geometry, self.heights.picking());
        let picks = self.editing.is_none();
        if picks {
            self.holes.follow_row(app, self.group);
        }
        self.refresh(app);
        if picks {
            let found = self.found.get().map(|(key, _)| key);
            let changed = if choosing {
                let setup = self.setups.get(self.setup).map_or("", |s| s.id.as_str()).to_string();
                let groups = self.found.get().map_or(&[][..], |(_, groups)| groups.as_slice());
                self.holes.take(app, ctx, found, &setup, groups, &mut self.group)
            } else {
                self.holes.hold(app, ctx, found, busy)
            };
            if changed {
                self.refresh(app);
            }
        }
        let picking = self.picked().filter(|_| picks).map(|group| self.holes.says(group.holes.len()));
        let setup_labels: Vec<&str> = self.setups.iter().map(|s| s.label.as_str()).collect();
        let tool_labels = super::tool_labels(&self.tools);
        let tool_labels: Vec<&str> = tool_labels.iter().map(String::as_str).collect();
        let group_labels: Vec<String> = self.groups().iter().map(|group| group_label(group, units, decimals)).collect();
        let group_labels: Vec<&str> = group_labels.iter().map(String::as_str).collect();
        let hands = labels(&HANDS);
        let missing = self.missing();
        let ready = missing.is_none() && (self.editing.is_some() || self.picked().is_some()) && self.worked.result.is_ok();
        let number = |key: &str| self.worked.get().and_then(|(_, preview)| preview.numbers.get(key)?.as_f64());
        let drill = number("minor").map(|v| format_length(v, units, decimals));
        let time = self.worked.get().map(|(_, preview)| minutes_seconds(preview.cut_minutes));
        // The holes of an operation being changed are the ones it has: how many.
        let kept = self.editing.as_ref().map(|edited| {
            let count = edited.base["holes"].as_array().map_or(0, Vec::len);
            solidcraft_ui_text::format("manufacture.slot_kept", &[("count", &count.to_string())])
        });
        // The setup picked is the one the viewport draws, so the holes are seen on its own stock.
        if self.drawn_setup != Some(self.setup)
            && let Some(picked) = self.setups.get(self.setup)
        {
            app.manufacture_workspace.active_setup = Some(picked.id.clone());
            self.drawn_setup = Some(self.setup);
        }
        // What there is to put right, said below the rows whichever tab is open, and the tabs it is in:
        // why no holes could be looked for, or that there are none to thread from here; and that the
        // tool has no pitch, and none is typed.
        let none_found = (picks && group_labels.is_empty())
            .then(|| self.found.trouble().filter(|why| !why.is_empty()).unwrap_or(tr("manufacture.drill_no_holes")).to_string());
        let no_pitch = self.pitch <= 0.0;
        let changed = picks && self.found.changed;
        let warnings = self.worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        let mut tabs =
            [(Tab::Tool, false), (Tab::Geometry, none_found.is_some() || no_pitch || changed), (Tab::Heights, false), (Tab::Passes, false)];
        for (tab, look) in &mut tabs {
            *look |= form_tabs::warned(&warnings, *tab);
        }
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (title, ok) = window_words(&self.editing, "cmd.cam_op_thread");
        let (mut new_tool, mut forget) = (false, false);
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_thread"), "cam_thread", &title)
            .placed(pivot, at)
            .cards(FORM_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), Some(tr("manufacture.save_defaults")))
            .show(ctx, ready, |ui| {
                if let Some(missing) = missing {
                    ui_kit::text(ui, missing, ui_kit::Text::Note("manufacture_thread_missing"));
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
                            ui_kit::choice_row(ui, tr("manufacture.field_tool"), "manufacture_thread_tool", &mut self.tool, &tool_labels)
                        });
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                        let flutes = Some(super::flutes(&self.tools, self.tool));
                        let (rpm, feed) = speed_and_feed(ui, &mut self.rpm, (&mut self.feed, &mut self.feed_held), flutes, units);
                        self.typed_rpm |= rpm;
                        self.typed_feed |= feed;
                    }
                    Tab::Geometry => {
                        form_tabs::group(ui, "manufacture.group_what_to_cut");
                        // An operation stays in its setup and keeps its holes: rows to read, not to choose.
                        match (&kept, setup_labels.first()) {
                            (Some(kept), Some(label)) => {
                                helped(ui, "manufacture.help_setup", |ui| ui_kit::value_row(ui, tr("manufacture.field_setup"), label));
                                ui_kit::value_row(ui, tr("manufacture.drill_holes"), kept);
                            }
                            _ => {
                                helped(ui, "manufacture.help_setup", |ui| {
                                    ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_thread_setup", &mut self.setup, &setup_labels)
                                });
                                // With none found, that is said below, with every tab.
                                if !group_labels.is_empty() {
                                    helped(ui, "manufacture.help_thread_holes", |ui| {
                                        let label = tr("manufacture.drill_holes");
                                        ui_kit::choice_row(ui, label, "manufacture_thread_holes", &mut self.group, &group_labels)
                                    });
                                    if let Some(picking) = &picking {
                                        said(ui, picking);
                                    }
                                }
                            }
                        }
                        self.typed_pitch |= helped(ui, "manufacture.help_thread_pitch", |ui| {
                            ui_kit::row(ui, tr("manufacture.tool_thread_pitch"), |ui| ui_kit::length_field(ui, &mut self.pitch, units, decimals))
                        })
                        .changed();
                        self.typed_diameter |= helped(ui, "manufacture.help_thread_diameter", |ui| {
                            ui_kit::row(ui, tr("manufacture.thread_diameter"), |ui| ui_kit::length_field(ui, &mut self.diameter, units, decimals))
                        })
                        .changed();
                        helped(ui, "manufacture.help_thread_hand", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.thread_hand"), "manufacture_thread_hand", &mut self.hand, &hands)
                        });
                        said(ui, tr("manufacture.thread_note"));
                    }
                    Tab::Heights => {
                        form_tabs::group(ui, "manufacture.group_heights");
                        if self.heights.replaces_bottom() {
                            said(ui, tr("manufacture.depth_replaced"));
                        } else {
                            self.typed_depth |= helped(ui, "manufacture.help_thread_depth", |ui| {
                                ui_kit::row(ui, tr("manufacture.thread_depth"), |ui| ui_kit::length_field(ui, &mut self.depth, units, decimals))
                            })
                            .changed();
                        }
                        self.heights.rows(ui, units, decimals, self.worked.get().map(|(_, preview)| super::heights::Seen::of(preview)).as_ref());
                    }
                    Tab::Passes => {
                        form_tabs::group(ui, "manufacture.group_cutting");
                        helped(ui, "manufacture.help_thread_passes", |ui| {
                            ui_kit::row(ui, tr("manufacture.thread_passes"), |ui| ui_kit::whole_number_field(ui, &mut self.passes, 1..=20, ""))
                        });
                    }
                    Tab::Linking => {}
                });
                form_tabs::below(ui, |ui| {
                    if let Some(what) = &none_found {
                        let what = super::in_units(ui, what);
                        form_tabs::to_do(ui, &mut tab, Tab::Geometry, &what);
                    }
                    if no_pitch {
                        form_tabs::to_do(ui, &mut tab, Tab::Geometry, tr("manufacture.thread_pitch_missing"));
                    }
                    if changed {
                        form_tabs::to_do(ui, &mut tab, Tab::Geometry, tr("manufacture.found_changed"));
                    }
                    let facts: Vec<(&str, &str)> =
                        [(tr("manufacture.thread_drill"), drill.as_deref()), (tr("manufacture.face_time"), time.as_deref())]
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
                        ui_kit::text(ui, preview_note(&self.editing), ui_kit::Text::Note("manufacture_thread_preview_note"));
                    }
                    // With no holes or no pitch that is said above; the engine's refusal says it again.
                    let said_above = none_found.is_some() || no_pitch;
                    refusal(ui, self.error.as_deref().or(self.worked.trouble().filter(|_| !said_above)));
                });
            });
        app.manufacture_workspace.form_tabs.insert(TAB_OF, tab);
        if new_tool {
            let kind = "thread_mill";
            super::new_tool_for(app, super::Dialog::Thread(self), kind);
            return None;
        }
        if forget {
            super::defaults::forget(app, "thread", tr("cmd.cam_op_thread"));
            self.started = super::defaults::Started::Plain;
        }
        match action {
            ui_kit::Action::Ok => self.accept(app),
            // Kept as the defaults of its kind's forms; the form stays open.
            ui_kit::Action::Apply => {
                super::defaults::save(app, "thread", "thread", tr("cmd.cam_op_thread"), &self.params());
                Some(self)
            }
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}
