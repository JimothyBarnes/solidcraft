//! Bore's form (decision 0021 of the CAM work): round holes wider than the tool, cut with an end
//! mill down a helix along their wall. It offers the holes Drill offers, a group at a time,
//! builds the parameters of `cam.op.bore` and shows what they would cut before Create, as the
//! other operations' forms do. What it makes is an inside contour, and is changed in Contour's
//! form.
use serde_json::{Value, json};
use solidcraft_engine::cmd::{HoleBottom, HoleGroup, OperationPreview, ToolChoice, manufacture_holes, manufacture_preview, manufacture_tools};
use solidcraft_ui_text::tr;

use super::contour::DIRECTIONS;
use super::form_tabs::{self, FORM_CARDS, Tab, helped, said};
use super::{
    SetupChoice, Worked, group_label, labels, minutes_seconds, preview_note, refusal, set_or_clear, setups, speed_and_feed, window_words, word,
};
use crate::SolveApp;
use crate::manufacture_workspace::picking;
use crate::ui_kit;

/// The widest tool picked for a hole, as a share of the hole's diameter: room for the helix.
const WIDEST_TOOL: f64 = 0.9;

/// Its name among the forms whose open tab is kept.
const TAB_OF: &str = "bore";

/// Bore: round holes found on the model, a group at a time, each wider than the tool.
pub(crate) struct BoreForm {
    setups: Vec<SetupChoice>,
    tools: Vec<ToolChoice>,
    pub setup: usize,
    /// The holes the setup picked has, in groups, as the engine found them.
    found: Worked<Vec<HoleGroup>>,
    pub group: usize,
    /// The holes of the group picked on the model, when they are not all of them.
    pub holes: picking::HolePicks,
    /// The group the tool was last suited to.
    suited_to: Option<usize>,
    pub tool: usize,
    /// Whether the tool was picked by hand: until then it is the widest that goes into the holes
    /// with room for its helix.
    pub picked_tool: bool,
    pub direction: usize,
    /// The Z the cut ends at: the end of the holes' wall until it is typed (a little under the
    /// part, to break through).
    pub bottom: f64,
    pub typed_bottom: bool,
    /// Spindle speed, rev/min, and cutting feed, mm/min: what the tool's cutting data gives for
    /// it, until typed.
    pub rpm: f64,
    pub feed: f64,
    pub typed_rpm: bool,
    pub typed_feed: bool,
    /// The feed typed for each tooth, when that was typed last: it is held.
    pub feed_held: Option<super::HeldFeed>,
    /// The boring these parameters would make.
    pub(super) worked: Worked<OperationPreview>,
    /// The setup of the list the viewport was last told to draw.
    drawn_setup: Option<usize>,
    pub error: Option<String>,
    /// Its heights (decision 0037 of the CAM work).
    pub heights: super::heights::HeightsForm,
    /// Whether it started from the defaults kept for its kind's forms (decision 0071 of the CAM work).
    pub(super) started: super::defaults::Started,
}

impl BoreForm {
    /// Takes the tool called `reference`, just made with Add Tool opened from this form: the
    /// tools that can cut it again, with that one picked.
    pub(super) fn take_tool(&mut self, app: &SolveApp, reference: u32) {
        self.tools = manufacture_tools(&app.session.doc, "bore");
        if let Some(at) = self.tools.iter().position(|t| t.reference == reference) {
            self.tool = at;
            self.picked_tool = true;
        }
    }

    /// For the setup the viewport draws, its largest group of holes and the tool that suits them.
    pub fn new(app: &SolveApp) -> BoreForm {
        let (setups, setup) = setups(app);
        let tools = manufacture_tools(&app.session.doc, "bore");
        let tool = super::starters(&tools).next().map_or(0, |(at, _)| at);
        let mut form = BoreForm {
            setups,
            tools,
            setup,
            found: Worked::new(),
            group: 0,
            holes: picking::HolePicks::new(),
            suited_to: None,
            tool,
            picked_tool: false,
            direction: 0,
            bottom: 0.0,
            typed_bottom: false,
            rpm: 0.0,
            feed: 0.0,
            typed_rpm: false,
            typed_feed: false,
            feed_held: None,
            worked: Worked::new(),
            drawn_setup: None,
            heights: super::heights::HeightsForm::new([true; 4]),
            error: None,
            started: super::defaults::Started::Plain,
        };
        // A new form starts from the defaults kept for its kind's forms, where there are some.
        let (started, kept) = super::defaults::start(app, "bore");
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
        self.direction = DIRECTIONS.iter().position(|d| Some(d.0) == base["direction"].as_str()).unwrap_or(0);
        (self.rpm, self.typed_rpm) = number("rpm").map_or((0.0, false), |v| (v, true));
        (self.feed, self.typed_feed) = number("feed").map_or((0.0, false), |v| (v, true));
    }

    /// What is missing before holes can be bored, if anything.
    pub fn missing(&self) -> Option<&'static str> {
        if self.setups.is_empty() {
            Some(tr("manufacture.no_setup"))
        } else if self.tools.is_empty() {
            Some(tr("manufacture.no_tool_for_contour"))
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

    /// The tool that suits holes of `diameter`: the widest that leaves room for its helix (nine
    /// tenths of the hole at most), else the narrowest there is, which then says why it does
    /// not fit.
    fn fitting_tool(&self, diameter: f64) -> usize {
        let fits = super::starters(&self.tools).filter(|(_, tool)| tool.diameter <= WIDEST_TOOL * diameter + 1e-6).max_by(super::wider);
        fits.or(super::starters(&self.tools).min_by(super::narrower)).map_or(0, |(at, _)| at)
    }

    /// The `cam.op.bore` parameters: a point in each hole of the group (its centre), and where
    /// the cut ends: where it was typed to, else at the end of the wall of a hole with a floor or
    /// a drill's point, and through the part for one that goes through. A speed or feed that was
    /// not typed is left to the command.
    pub fn params(&self) -> Value {
        let mut contour = match self.picked() {
            Some(group) => {
                let bottom = match group.bottom {
                    _ if self.typed_bottom => json!(self.bottom),
                    HoleBottom::Through => Value::Null,
                    HoleBottom::Flat | HoleBottom::Point => json!(group.top - group.depth),
                };
                json!({"side": "inside", "openings": self.holes.of(group), "bottom": bottom})
            }
            None => json!({"side": "inside", "openings": []}),
        };
        contour["direction"] = json!(word(&DIRECTIONS, self.direction));
        set_or_clear(&mut contour, "rpm", self.typed_rpm.then_some(self.rpm));
        set_or_clear(&mut contour, "feed", super::given_feed(self.typed_feed, self.feed_held, self.feed));
        super::with_heights(
            &self.heights,
            json!({
                "setup": self.setups.get(self.setup).map_or("", |s| s.id.as_str()),
                "tool": self.tools.get(self.tool).map_or(0, |t| t.reference),
                "contour": contour,
            }),
        )
    }

    /// Finds the setup's holes and works the boring out, when the design or a field changed, and
    /// shows what was not typed as the holes and the tool give it.
    fn refresh(&mut self, app: &SolveApp) {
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
        if self.suited_to != Some(self.group) {
            // Other holes: their own bottom again, and the tool that suits them.
            (self.suited_to, self.typed_bottom) = (Some(self.group), false);
            if let Some(diameter) = self.picked().map(|group| group.diameter).filter(|_| !self.picked_tool) {
                self.tool = self.fitting_tool(diameter);
            }
        }
        if let Some(ends) = self.picked().map(|group| group.top - group.depth).filter(|_| !self.typed_bottom) {
            self.bottom = ends;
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
                move |s| manufacture_preview(s, "cam.op.bore", &params)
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

    /// Runs the command: the form again, with the reason, when the boring can't be worked out or
    /// the command refuses.
    pub fn accept(mut self, app: &mut SolveApp) -> Option<BoreForm> {
        self.refresh(app);
        if self.missing().is_some() || self.picked().is_none() || self.worked.result.is_err() {
            return Some(self);
        }
        match app.run("cam.op.bore", self.params()) {
            Ok(_) => None,
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    pub(super) fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<BoreForm> {
        let mut tab = app.manufacture_workspace.form_tabs.get(TAB_OF).copied().unwrap_or_default();
        // A height waits for its point while its tab is open.
        if tab != Tab::Heights {
            self.heights.let_go();
        }
        // A point clicked on the model for one of its heights is that height's, not a pick of the form's own.
        self.heights.take_point(app, ctx);
        // With Geometry open, what is picked on the model is what is bored (decision 0030 of the CAM
        // work): a group chosen from the row's list forgets it, and a hole clicked is taken and
        // worked out. With another tab open a click is taken, and nothing is done with it.
        let (choosing, busy) = (tab == Tab::Geometry, self.heights.picking());
        self.holes.follow_row(app, self.group);
        self.refresh(app);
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
        let picking = self.picked().map(|group| self.holes.says(group.holes.len()));
        let setup_labels: Vec<&str> = self.setups.iter().map(|s| s.label.as_str()).collect();
        let tool_labels = super::tool_labels(&self.tools);
        let tool_labels: Vec<&str> = tool_labels.iter().map(String::as_str).collect();
        let group_labels: Vec<String> = self.groups().iter().map(|group| group_label(group, units, decimals)).collect();
        let group_labels: Vec<&str> = group_labels.iter().map(String::as_str).collect();
        let directions = labels(&DIRECTIONS);
        let missing = self.missing();
        let ready = missing.is_none() && self.picked().is_some() && self.worked.result.is_ok();
        let time = self.worked.get().map(|(_, preview)| minutes_seconds(preview.cut_minutes));
        // The setup picked is the one the viewport draws, so the holes are seen on its own stock.
        if self.drawn_setup != Some(self.setup)
            && let Some(picked) = self.setups.get(self.setup)
        {
            app.manufacture_workspace.active_setup = Some(picked.id.clone());
            self.drawn_setup = Some(self.setup);
        }
        // What there is to put right, said below the rows whichever tab is open, and the tabs it is in:
        // why no holes could be looked for, or that there are none to bore from here.
        let none_found = group_labels
            .is_empty()
            .then(|| self.found.trouble().filter(|why| !why.is_empty()).unwrap_or(tr("manufacture.drill_no_holes")).to_string());
        let changed = self.found.changed;
        let warnings = self.worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        let mut tabs = [(Tab::Tool, false), (Tab::Geometry, none_found.is_some() || changed), (Tab::Heights, false), (Tab::Passes, false)];
        for (tab, look) in &mut tabs {
            *look |= form_tabs::warned(&warnings, *tab);
        }
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (title, ok) = window_words(&None, "cmd.cam_op_bore");
        let (mut new_tool, mut forget) = (false, false);
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_bore"), "cam_bore", &title)
            .placed(pivot, at)
            .cards(FORM_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), Some(tr("manufacture.save_defaults")))
            .show(ctx, ready, |ui| {
                if let Some(missing) = missing {
                    ui_kit::text(ui, missing, ui_kit::Text::Note("manufacture_bore_missing"));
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
                            ui_kit::choice_row(ui, tr("manufacture.field_tool"), "manufacture_bore_tool", &mut self.tool, &tool_labels)
                        });
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                        self.picked_tool |= self.tool != tool;
                        let flutes = Some(super::flutes(&self.tools, self.tool));
                        let (rpm, feed) = speed_and_feed(ui, &mut self.rpm, (&mut self.feed, &mut self.feed_held), flutes, units);
                        self.typed_rpm |= rpm;
                        self.typed_feed |= feed;
                    }
                    Tab::Geometry => {
                        form_tabs::group(ui, "manufacture.group_what_to_cut");
                        helped(ui, "manufacture.help_setup", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_bore_setup", &mut self.setup, &setup_labels)
                        });
                        // With none found, that is said below, with every tab.
                        if !group_labels.is_empty() {
                            helped(ui, "manufacture.help_bore_holes", |ui| {
                                ui_kit::choice_row(ui, tr("manufacture.drill_holes"), "manufacture_bore_holes", &mut self.group, &group_labels)
                            });
                            if let Some(picking) = &picking {
                                said(ui, picking);
                            }
                            said(ui, tr("manufacture.bore_note"));
                        }
                    }
                    Tab::Heights => {
                        form_tabs::group(ui, "manufacture.group_heights");
                        if self.heights.replaces_bottom() {
                            said(ui, tr("manufacture.contour_bottom_replaced"));
                        } else {
                            self.typed_bottom |= helped(ui, "manufacture.help_contour_bottom", |ui| {
                                ui_kit::row(ui, tr("manufacture.contour_bottom"), |ui| ui_kit::length_field(ui, &mut self.bottom, units, decimals))
                            })
                            .changed();
                        }
                        self.heights.rows(ui, units, decimals, self.worked.get().map(|(_, preview)| super::heights::Seen::of(preview)).as_ref());
                    }
                    Tab::Passes => {
                        form_tabs::group(ui, "manufacture.group_cutting");
                        helped(ui, "manufacture.help_direction", |ui| {
                            let label = tr("manufacture.contour_direction");
                            ui_kit::choice_row(ui, label, "manufacture_bore_direction", &mut self.direction, &directions)
                        });
                    }
                    Tab::Linking => {}
                });
                form_tabs::below(ui, |ui| {
                    if let Some(what) = &none_found {
                        let what = super::in_units(ui, what);
                        form_tabs::to_do(ui, &mut tab, Tab::Geometry, &what);
                    }
                    if changed {
                        form_tabs::to_do(ui, &mut tab, Tab::Geometry, tr("manufacture.found_changed"));
                    }
                    let facts: Vec<(&str, &str)> = [(tr("manufacture.face_time"), time.as_deref())]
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
                        ui_kit::text(ui, preview_note(&None), ui_kit::Text::Note("manufacture_bore_preview_note"));
                    }
                    // With no holes found that is said above; the engine's refusal says less.
                    refusal(ui, self.error.as_deref().or(self.worked.trouble().filter(|_| none_found.is_none())));
                });
            });
        app.manufacture_workspace.form_tabs.insert(TAB_OF, tab);
        if new_tool {
            let kind = "flat_end_mill";
            super::new_tool_for(app, super::Dialog::Bore(self), kind);
            return None;
        }
        if forget {
            super::defaults::forget(app, "bore", tr("cmd.cam_op_bore"));
            self.started = super::defaults::Started::Plain;
        }
        match action {
            ui_kit::Action::Ok => self.accept(app),
            // Kept as the defaults of its kind's forms; the form stays open.
            ui_kit::Action::Apply => {
                super::defaults::save(app, "bore", "contour", tr("cmd.cam_op_bore"), &self.params());
                Some(self)
            }
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}
