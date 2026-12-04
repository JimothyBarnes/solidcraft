//! Pocket's form (decision 0014 of the CAM work): the closed pockets found on the model, cleared
//! in rings: all of them unless one is picked; or the pockets inside chains of edges picked on
//! the model (decision 0041). It builds the parameters of `cam.op.pocket` (of `cam.op.edit` for
//! a pocket operation being changed) and shows what they would cut before OK, as the other
//! operations' forms do.
use serde_json::{Value, json};
use solidcraft_engine::cmd::{
    FoundPocket, OperationPreview, PickedChain, ToolChoice, manufacture_pocket_at, manufacture_pockets, manufacture_preview, manufacture_tools,
};
use solidcraft_engine::doc::display_units::{format_length, length_number};
use solidcraft_ui_text::tr;

use super::contour::{DIRECTIONS, EDGES_PICKED, GEOMETRIES, chains_said, take_chain};
use super::form_tabs::{self, FORM_CARDS, Tab, helped, said};
use super::{
    Edited, SetupChoice, Worked, kept_operation, labels, minutes_seconds, preview_note, refusal, set_or_clear, setups, speed_and_feed, window_words,
    word,
};
use crate::SolveApp;
use crate::manufacture_workspace::picking;
use crate::ui_kit;

/// Where the tab this form had open last is kept.
const TAB_OF: &str = "pocket";
/// What the form's picks on the model are called.
const PICKED: &str = "Pockets";
/// The stepover and the stepdown a pocket takes when none is typed, as shares of the tool's
/// diameter (the engine's own defaults, shown in the fields).
const STEPOVER_SHARE: f64 = 0.4;
const STEPDOWN_SHARE: f64 = 0.5;

/// Pocket: a closed pocket found on the model.
pub(crate) struct PocketForm {
    setups: Vec<SetupChoice>,
    tools: Vec<ToolChoice>,
    pub setup: usize,
    /// The closed pockets the setup picked can cut, as the engine found them.
    found: Worked<Vec<FoundPocket>>,
    /// What it cuts: the pockets found, or inside edges picked (its place in [`GEOMETRIES`]).
    pub geometry: usize,
    /// The chains of edges picked on the model: the point clicked on each, in model
    /// coordinates, and the chain it named.
    pub chains: Vec<([f64; 3], PickedChain)>,
    /// Why the last click on the model named no chain, if it did not.
    chain_trouble: Option<String>,
    /// Which of the form's choices is picked: with more than one pocket found the first choice
    /// is all of them, and the pockets follow it one by one; after them, while several are
    /// picked on the model, a choice that stands for those.
    pub pocket: usize,
    /// The pockets picked on the model, when they are several and not all: their places among
    /// those found, in order. One pocket picked, or every one, is a choice of the row's own.
    pub picks: Vec<usize>,
    /// What was clicked on the model.
    clicked: picking::ListPicks,
    /// The choice and the picks the tool was last suited to.
    suited_to: Option<(usize, Vec<usize>)>,
    pub tool: usize,
    /// Whether the tool was picked by hand: until then it is the widest that passes everywhere
    /// in the pockets picked.
    pub picked_tool: bool,
    pub direction: usize,
    /// mm: 40% of the tool's diameter until it is typed.
    pub stepover: f64,
    pub typed_stepover: bool,
    /// mm: half the tool's diameter until it is typed.
    pub stepdown: f64,
    pub typed_stepdown: bool,
    /// Stock left on the walls, mm.
    pub leave: f64,
    /// Stock the rings leave on the walls for a finishing pass along them, mm: 0 for none.
    pub finish: f64,
    /// Rest machining: the diameter of the wider tool that cut the pocket before, mm: 0 for
    /// the whole pocket.
    pub rest: f64,
    /// Spindle speed, rev/min, and cutting feed, mm/min: what the tool's cutting data gives for
    /// it, until typed.
    pub rpm: f64,
    pub feed: f64,
    pub typed_rpm: bool,
    pub typed_feed: bool,
    /// The feed typed for each tooth, when that was typed last: it is held.
    pub feed_held: Option<super::HeldFeed>,
    /// The pocketing these parameters would make.
    pub(super) worked: Worked<OperationPreview>,
    /// The setup of the list the viewport was last told to draw.
    drawn_setup: Option<usize>,
    /// The pocket operation being changed, when the form changes one: its `pocket` parameters as
    /// kept. Its pockets stay the ones it has.
    pub(super) editing: Option<Edited>,
    pub error: Option<String>,
    /// Its heights (decision 0037 of the CAM work).
    pub heights: super::heights::HeightsForm,
    /// Whether it started from the defaults kept for pocket forms (decision 0071 of the CAM work).
    pub(super) started: super::defaults::Started,
}

impl PocketForm {
    /// Takes the tool called `reference`, just made with Add Tool opened from this form: the
    /// tools that can cut it again, with that one picked.
    pub(super) fn take_tool(&mut self, app: &SolveApp, reference: u32) {
        self.tools = manufacture_tools(&app.session.doc, "pocket");
        if let Some(at) = self.tools.iter().position(|t| t.reference == reference) {
            self.tool = at;
            self.picked_tool = true;
        }
    }

    /// For the setup the viewport draws, all its pockets and the widest tool that clears them.
    pub fn new(app: &SolveApp) -> PocketForm {
        let (setups, setup) = setups(app);
        let tools = manufacture_tools(&app.session.doc, "pocket");
        let tool = super::starters(&tools).next().map_or(0, |(at, _)| at);
        let mut form = PocketForm {
            setups,
            tools,
            setup,
            found: Worked::new(),
            geometry: 0,
            chains: Vec::new(),
            chain_trouble: None,
            pocket: 0,
            picks: Vec::new(),
            clicked: picking::ListPicks::new(),
            suited_to: None,
            tool,
            picked_tool: false,
            direction: 0,
            stepover: 0.0,
            typed_stepover: false,
            stepdown: 0.0,
            typed_stepdown: false,
            leave: 0.0,
            finish: 0.0,
            rest: 0.0,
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
        // A new form starts from the defaults kept for pocket forms, where there are some.
        let (started, kept) = super::defaults::start(app, "pocket");
        if let Some(kept) = kept {
            form.fill(&kept.values);
            if let Some(heights) = &kept.heights {
                form.heights = super::heights::HeightsForm::from_value(heights, [true; 4]);
            }
        }
        form.started = started;
        form
    }

    /// Its fields from `base`, an operation's pocket parameters or the defaults of pocket forms: what is there was typed
    /// or chosen, and what is not follows the tool.
    fn fill(&mut self, base: &Value) {
        let number = |key: &str| base[key].as_f64();
        self.direction = DIRECTIONS.iter().position(|d| Some(d.0) == base["direction"].as_str()).unwrap_or(0);
        (self.stepover, self.typed_stepover) = number("stepover").map_or((0.0, false), |v| (v, true));
        (self.stepdown, self.typed_stepdown) = number("stepdown").map_or((0.0, false), |v| (v, true));
        self.leave = number("leave").unwrap_or(0.0);
        self.finish = number("finish").unwrap_or(0.0);
        self.rest = number("rest").unwrap_or(0.0);
        (self.rpm, self.typed_rpm) = number("rpm").map_or((0.0, false), |v| (v, true));
        (self.feed, self.typed_feed) = number("feed").map_or((0.0, false), |v| (v, true));
    }

    /// The form for changing the pocket operation `id`, on the pockets it has; why not, when the
    /// design has no such pocket operation.
    pub fn edit(app: &SolveApp, id: &str) -> Result<PocketForm, String> {
        let (setup, name, tool, kind, base) = kept_operation(app, id)?;
        if kind != "pocket" {
            return Err(format!("operation {id} is not a pocket operation"));
        }
        let mut form = PocketForm::new(app);
        form.setups = vec![setup];
        form.setup = 0;
        (form.tool, form.picked_tool) = (super::kept_tool(&form.tools, tool)?, true);
        // An operation being changed starts from itself, never from the defaults.
        form.fill(&base);
        form.started = super::defaults::Started::Plain;
        form.heights = super::heights::HeightsForm::kept(app, id, [true; 4]);
        // Its chains stay the ones it has: shown by how many points name them.
        if base["edges"].as_array().is_some_and(|edges| !edges.is_empty()) {
            form.geometry = EDGES_PICKED;
        }
        form.editing = Some(Edited { id: json!(id), title: name, base, ..super::Edited::default() });
        Ok(form)
    }

    /// The pockets found, none while they could not be.
    pub fn pockets(&self) -> &[FoundPocket] {
        self.found.get().map_or(&[], |(_, found)| found.as_slice())
    }

    /// Whether the choices start with all the pockets at once: when more than one was found.
    fn offers_all(&self) -> bool {
        self.pockets().len() > 1
    }

    /// The pockets the choice picked stands for: all of them, one, or the several picked on
    /// the model; none while it cuts inside edges picked.
    pub fn picked(&self) -> Vec<&FoundPocket> {
        if self.geometry == EDGES_PICKED {
            return Vec::new();
        }
        let all = self.pockets();
        if !self.picks.is_empty() {
            return self.picks.iter().filter_map(|at| all.get(*at)).collect();
        }
        match (self.offers_all(), self.pocket) {
            (true, 0) => all.iter().collect(),
            (true, choice) => all.get(choice - 1).into_iter().collect(),
            (false, choice) => all.get(choice).into_iter().collect(),
        }
    }

    /// Whether the last click on the model was on no pocket.
    #[cfg(test)]
    pub fn pick_missed(&self) -> bool {
        self.clicked.missed()
    }

    /// What is missing before a pocket can be cut, if anything.
    pub fn missing(&self) -> Option<&'static str> {
        if self.setups.is_empty() {
            Some(tr("manufacture.no_setup"))
        } else if self.tools.is_empty() {
            Some(tr("manufacture.no_tool_for_contour"))
        } else if self.editing.is_none() && self.geometry != EDGES_PICKED && self.found.result.as_ref().is_ok_and(Vec::is_empty) {
            Some(tr("manufacture.pocket_none"))
        } else {
            None
        }
    }

    /// The tool that suits `pockets`: the widest that passes everywhere in every one of them
    /// (through their necks, round their islands), so each is cleared whole; when none does, the
    /// widest that fits in them all; else the narrowest there is.
    fn fitting_tool(&self, pockets: &[&FoundPocket]) -> usize {
        let narrower = |than: f64| super::starters(&self.tools).filter(move |(_, tool)| tool.diameter < than - 1e-6).max_by(super::wider);
        let least = |of: fn(&FoundPocket) -> f64| pockets.iter().map(|pocket| of(pocket)).fold(f64::INFINITY, f64::min);
        narrower(least(|pocket| pocket.passes))
            .or(narrower(least(|pocket| pocket.widest)))
            .or(super::starters(&self.tools).min_by(super::narrower))
            .map_or(0, |(at, _)| at)
    }

    /// Whether the tool picked is too wide for one of the pockets picked.
    pub fn tool_too_wide(&self) -> bool {
        let too_wide = |tool: &ToolChoice| self.picked().iter().any(|pocket| tool.diameter >= pocket.widest - 1e-6);
        self.editing.is_none() && self.tools.get(self.tool).is_some_and(too_wide)
    }

    /// The `cam.op.pocket` parameters: the point on the floor of each pocket picked, and what was
    /// typed. What was not typed is left to the command, so it keeps following the tool. A pocket
    /// operation being changed keeps its own pockets and the rest as kept.
    pub fn params(&self) -> Value {
        let mut pocket = match &self.editing {
            Some(edited) => edited.base.clone(),
            None if self.geometry == EDGES_PICKED => json!({"edges": self.chains.iter().map(|(at, _)| *at).collect::<Vec<_>>()}),
            None => json!({"pockets": self.picked().iter().map(|found| found.at).collect::<Vec<_>>()}),
        };
        pocket["direction"] = json!(word(&DIRECTIONS, self.direction));
        set_or_clear(&mut pocket, "stepover", self.typed_stepover.then_some(self.stepover));
        set_or_clear(&mut pocket, "stepdown", self.typed_stepdown.then_some(self.stepdown));
        set_or_clear(&mut pocket, "leave", (self.leave > 0.0).then_some(self.leave));
        set_or_clear(&mut pocket, "finish", (self.finish > 0.0).then_some(self.finish));
        set_or_clear(&mut pocket, "rest", (self.rest > 0.0).then_some(self.rest));
        set_or_clear(&mut pocket, "rpm", self.typed_rpm.then_some(self.rpm));
        set_or_clear(&mut pocket, "feed", super::given_feed(self.typed_feed, self.feed_held, self.feed));
        super::with_heights(
            &self.heights,
            json!({
                "setup": self.setups.get(self.setup).map_or("", |s| s.id.as_str()),
                "tool": self.tools.get(self.tool).map_or(0, |t| t.reference),
                "pocket": pocket,
            }),
        )
    }

    /// Finds the setup's pockets and works the pocketing out, when the design or a field
    /// changed, and shows what was not typed as the pocket and the tool give it.
    fn refresh(&mut self, app: &SolveApp) {
        // An operation being changed keeps its pockets: nothing is looked for or suited to them.
        if self.editing.is_none() {
            let setup = self.setups.get(self.setup).map_or("", |s| s.id.as_str()).to_string();
            if self.found.find_beside(app, &json!({"id": setup}), {
                let setup = setup.clone();
                move |s| manufacture_pockets(s, &setup)
            }) {
                // Other pockets: the first choice again. A choice and the picks are places in the list.
                (self.pocket, self.suited_to) = (0, None);
            }
            let choices = self.pockets().len() + usize::from(self.offers_all()) + usize::from(!self.picks.is_empty());
            if self.found.get().is_some() {
                self.pocket = self.pocket.min(choices.saturating_sub(1));
            }
            let suited = self.suited_to.as_ref().is_some_and(|(choice, picks)| *choice == self.pocket && *picks == self.picks);
            if !suited && !self.picked().is_empty() {
                if !self.picked_tool {
                    self.tool = self.fitting_tool(&self.picked());
                }
                self.suited_to = Some((self.pocket, self.picks.clone()));
            }
        }
        let diameter = self.tools.get(self.tool).map(|t| t.diameter);
        if !self.typed_stepover {
            self.stepover = diameter.map_or(self.stepover, |d| super::made_up(app, STEPOVER_SHARE * d));
        }
        if !self.typed_stepdown {
            self.stepdown = diameter.map_or(self.stepdown, |d| super::made_up(app, STEPDOWN_SHARE * d));
        }
        self.leave = self.leave.max(0.0);
        self.finish = self.finish.max(0.0);
        self.rest = self.rest.max(0.0);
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
                move |s| manufacture_preview(s, "cam.op.pocket", &params)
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

    /// A pocket found, as the form offers it: its size across and its depth below the part's
    /// top, its islands when it has any ("70.00 × 44.00 × 8.00 mm, islands: 1"), and that it is
    /// open at a side when it is ("100.00 × 10.00 × 6.00 mm, open").
    fn label(found: &FoundPocket, units: &str, decimals: u8) -> String {
        let (width, height, depth) = (
            length_number(found.size[0], units, decimals),
            length_number(found.size[1], units, decimals),
            format_length(found.depth, units, decimals),
        );
        let islands = found.islands.to_string();
        let key = match (found.open, found.islands > 0) {
            (false, false) => "manufacture.pocket_label",
            (false, true) => "manufacture.pocket_label_islands",
            (true, false) => "manufacture.pocket_label_open",
            (true, true) => "manufacture.pocket_label_open_islands",
        };
        solidcraft_ui_text::format(key, &[("width", &width), ("height", &height), ("depth", &depth), ("islands", &islands)])
    }

    /// The levels and the rings a pocket would be cut in, as the form says them: for one
    /// pocket, since each of several has its own.
    fn worked_out(&self, units: &str, decimals: u8) -> Option<(String, String)> {
        let (_, preview) = self.worked.get()?;
        let levels = preview.numbers.get("levels")?.as_array().filter(|each| each.len() == 1)?.first()?.as_array()?;
        let (top, floor) = (preview.numbers.get("top")?.as_f64()?, levels.last()?.as_f64()?);
        let each = format_length((top - floor) / levels.len().max(1) as f64, units, decimals);
        let levels = solidcraft_ui_text::format("manufacture.contour_levels_value", &[("count", &levels.len().to_string()), ("depth", &each)]);
        let rings = preview.numbers.get("rings")?.as_array()?.first()?.as_u64()?.to_string();
        Some((levels, rings))
    }

    /// Runs the command: the form again, with the reason, when the pocketing can't be worked out
    /// or the command refuses.
    pub fn accept(mut self, app: &mut SolveApp) -> Option<PocketForm> {
        self.refresh(app);
        if self.missing().is_some() || self.worked.result.is_err() {
            return Some(self);
        }
        let mut params = self.params();
        let made = match &self.editing {
            Some(edited) => super::run_edit(
                app,
                edited,
                json!({"id": edited.id, "tool": params["tool"], "heights": params.get("heights").cloned().unwrap_or_else(|| json!({})), "pocket": params["pocket"].take()}),
            ),
            None => app.run("cam.op.pocket", params),
        };
        match made {
            Ok(_) => None,
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    pub(super) fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<PocketForm> {
        let mut tab = app.manufacture_workspace.form_tabs.get(TAB_OF).copied().unwrap_or_default();
        // A height waits for its point while its tab is open.
        if tab != Tab::Heights {
            self.heights.let_go();
        }
        // A point clicked on the model for one of its heights is that height's, not a pick of the form's own.
        self.heights.take_point(app, ctx);
        // With Geometry open, what is picked on the model is what is cut (decision 0030 of the CAM work): a choice
        // from the row's list forgets it, and a pocket clicked is taken and worked out. Inside
        // edges picked (decision 0041), each edge clicked names its chain, and a chain picked
        // again is taken out.
        let edges = self.geometry == EDGES_PICKED;
        let picks = self.editing.is_none() && !edges;
        if self.editing.is_none() && edges && !self.heights.picking() {
            if tab == Tab::Geometry {
                let setup = self.setups.get(self.setup).map_or("", |s| s.id.as_str()).to_string();
                take_chain(app, ctx, &setup, &mut self.chains, &mut self.chain_trouble);
            } else {
                // The click is taken, and nothing is done with it.
                picking::clicked_edge(app, ctx);
            }
        }
        if picks {
            picking::faces_again(app);
            self.clicked.follow_row(app, self.pocket, &mut self.picks);
        }
        self.refresh(app);
        if picks {
            let found = self.found.get().map(|(key, _)| key);
            let setup = self.setups.get(self.setup).map_or("", |s| s.id.as_str()).to_string();
            let count = self.pockets().len();
            let on_pocket = |app: &SolveApp, point| manufacture_pocket_at(&app.session, &setup, point).ok().flatten();
            if tab == Tab::Geometry {
                if self.clicked.take(app, ctx, PICKED, found, count, on_pocket, &mut self.pocket, &mut self.picks) {
                    self.refresh(app);
                }
            } else if !self.heights.picking() {
                self.clicked.hold(app, ctx, PICKED);
            }
        }
        let picking = picks.then(|| self.clicked.says("manufacture.pocket_pick_hint", "manufacture.pocket_pick_missed"));
        let setup_labels: Vec<&str> = self.setups.iter().map(|s| s.label.as_str()).collect();
        let tool_labels = super::tool_labels(&self.tools);
        let tool_labels: Vec<&str> = tool_labels.iter().map(String::as_str).collect();
        // All of them first, when there is more than one; then each by its size.
        let all = solidcraft_ui_text::format("manufacture.pocket_all", &[("count", &self.pockets().len().to_string())]);
        // After them, while several are picked on the model, the choice that stands for those.
        let several = (!self.picks.is_empty()).then(|| {
            let (count, of) = (self.picks.len().to_string(), self.pockets().len().to_string());
            solidcraft_ui_text::format("manufacture.picked_of", &[("count", &count), ("of", &of)])
        });
        let pocket_labels: Vec<String> = self
            .offers_all()
            .then_some(all)
            .into_iter()
            .chain(self.pockets().iter().map(|found| Self::label(found, units, decimals)))
            .chain(several)
            .collect();
        let pocket_labels: Vec<&str> = pocket_labels.iter().map(String::as_str).collect();
        let kept = self.editing.as_ref().map(|edited| {
            let count = edited.base[if edges { "edges" } else { "pockets" }].as_array().map_or(0, Vec::len).to_string();
            solidcraft_ui_text::format("manufacture.pocket_kept", &[("count", &count)])
        });
        let geometries = labels(&GEOMETRIES);
        let geometry = self.geometry;
        let chains_said = chains_said(&self.chains, units, decimals);
        let directions = labels(&DIRECTIONS);
        let missing = self.missing();
        let ready = missing.is_none() && self.worked.result.is_ok() && (self.editing.is_some() || !edges || !self.chains.is_empty());
        let time = self.worked.get().map(|(_, preview)| minutes_seconds(preview.cut_minutes));
        let worked_out = self.worked_out(units, decimals);
        let (picked_open, picked_closed) = if edges {
            // Beside or inside chains picked: as they were worked out, else as the chains are.
            let worked = self.worked.get().and_then(|(_, preview)| preview.numbers.get("open")?.as_array());
            let open: Vec<bool> = match worked {
                Some(open) => open.iter().map(|open| open.as_bool() == Some(true)).collect(),
                None => self.chains.iter().map(|(_, chain)| !chain.closed).collect(),
            };
            (open.contains(&true), open.is_empty() || open.contains(&false))
        } else {
            let picked = self.picked();
            (picked.iter().any(|pocket| pocket.open), picked.is_empty() || picked.iter().any(|pocket| !pocket.open))
        };
        // A pocket open at a side is cut in passes along its walls, not in rings.
        let in_passes = self
            .worked
            .get()
            .is_some_and(|(_, preview)| preview.numbers.get("open").and_then(|open| open.get(0)).and_then(Value::as_bool) == Some(true));
        let too_wide = self.tool_too_wide();
        let changed = self.editing.is_none() && !edges && self.found.changed;
        let to_pick = self.editing.is_none() && edges && self.chains.is_empty();
        let warnings = self.worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        let tabs = [(Tab::Tool, too_wide), (Tab::Geometry, changed || to_pick), (Tab::Heights, false), (Tab::Passes, false)]
            .map(|(tab, look)| (tab, look || form_tabs::warned(&warnings, tab)));
        // The setup picked is the one the viewport draws, so the pocket is seen on its own stock.
        if self.drawn_setup != Some(self.setup)
            && let Some(picked) = self.setups.get(self.setup)
        {
            app.manufacture_workspace.active_setup = Some(picked.id.clone());
            self.drawn_setup = Some(self.setup);
        }
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (title, ok) = window_words(&self.editing, "cmd.cam_op_pocket");
        let (mut new_tool, mut forget) = (false, false);
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_pocket"), "cam_pocket", &title)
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
                            ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_pocket_setup", &mut self.setup, &setup_labels);
                        }
                        _ => {}
                    }
                    ui_kit::text(ui, missing, ui_kit::Text::Note("manufacture_pocket_missing"));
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
                            ui_kit::choice_row(ui, tr("manufacture.field_tool"), "manufacture_pocket_tool", &mut self.tool, &tool_labels)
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
                            _ => ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_pocket_setup", &mut self.setup, &setup_labels),
                        });
                        // What it cuts: the pockets found on the model, or inside chains of edges picked on it.
                        helped(ui, "manufacture.help_pocket_geometry", |ui| {
                            let label = tr("manufacture.contour_geometry");
                            match &kept {
                                Some(_) => ui_kit::value_row(ui, label, geometries.get(geometry).copied().unwrap_or_default()),
                                None => ui_kit::choice_row(ui, label, "manufacture_pocket_geometry", &mut self.geometry, &geometries),
                            }
                        });
                        match &kept {
                            Some(kept) => {
                                ui_kit::value_row(ui, tr(if edges { "manufacture.contour_chains" } else { "manufacture.pocket_choice" }), kept);
                            }
                            None if edges => {
                                helped(ui, "manufacture.help_pocket_chains", |ui| {
                                    ui_kit::value_row(ui, tr("manufacture.contour_chains"), &chains_said)
                                });
                                said(ui, tr("manufacture.pocket_chains_hint"));
                                if self.chains.iter().any(|(_, chain)| !chain.closed) {
                                    said(ui, tr("manufacture.pocket_open_chains_note"));
                                }
                                if let Some(why) = &self.chain_trouble {
                                    let why = super::in_units(ui, why);
                                    ui_kit::status_line(ui, &why, ui_kit::StatusTone::Warning);
                                }
                            }
                            None => {
                                helped(ui, "manufacture.help_pocket_choice", |ui| {
                                    let label = tr("manufacture.pocket_choice");
                                    ui_kit::choice_row(ui, label, "manufacture_pocket_choice", &mut self.pocket, &pocket_labels)
                                });
                                if let Some(picking) = picking {
                                    said(ui, picking);
                                }
                            }
                        }
                        // What the pockets picked are: rings for those with a wall all round, passes
                        // along the walls for those open at a side.
                        if picked_closed {
                            said(ui, tr("manufacture.pocket_note"));
                        }
                        if picked_open {
                            said(ui, tr("manufacture.pocket_open_note"));
                        }
                    }
                    Tab::Heights => {
                        form_tabs::group(ui, "manufacture.group_heights");
                        self.heights.rows(ui, units, decimals, self.worked.get().map(|(_, preview)| super::heights::Seen::of(preview)).as_ref());
                    }
                    Tab::Passes => {
                        form_tabs::group(ui, "manufacture.group_stepdown");
                        self.typed_stepdown |= helped(ui, "manufacture.help_stepdown", |ui| {
                            ui_kit::row(ui, tr("manufacture.face_stepdown"), |ui| ui_kit::length_field(ui, &mut self.stepdown, units, decimals))
                        })
                        .changed();
                        form_tabs::group(ui, "manufacture.group_cutting");
                        helped(ui, "manufacture.help_direction", |ui| {
                            let label = tr("manufacture.contour_direction");
                            ui_kit::choice_row(ui, label, "manufacture_pocket_direction", &mut self.direction, &directions)
                        });
                        self.typed_stepover |= helped(ui, "manufacture.help_pocket_stepover", |ui| {
                            ui_kit::row(ui, tr("manufacture.face_stepover"), |ui| ui_kit::length_field(ui, &mut self.stepover, units, decimals))
                        })
                        .changed();
                        form_tabs::group(ui, "manufacture.group_stock_to_leave");
                        helped(ui, "manufacture.help_contour_leave", |ui| {
                            ui_kit::row(ui, tr("manufacture.contour_leave"), |ui| ui_kit::length_field(ui, &mut self.leave, units, decimals))
                        });
                        helped(ui, "manufacture.help_pocket_finish", |ui| {
                            ui_kit::row(ui, tr("manufacture.pocket_finish"), |ui| ui_kit::length_field(ui, &mut self.finish, units, decimals))
                        });
                        form_tabs::group(ui, "manufacture.group_rest");
                        helped(ui, "manufacture.help_pocket_rest", |ui| {
                            ui_kit::row(ui, tr("manufacture.pocket_rest"), |ui| ui_kit::length_field(ui, &mut self.rest, units, decimals))
                        });
                        if self.rest > 0.0 {
                            said(ui, tr("manufacture.pocket_rest_note"));
                        }
                    }
                    Tab::Linking => {}
                });
                form_tabs::below(ui, |ui| {
                    if to_pick {
                        form_tabs::to_do(ui, &mut tab, Tab::Geometry, tr("manufacture.contour_chains_missing"));
                    }
                    if too_wide {
                        form_tabs::to_do(ui, &mut tab, Tab::Tool, tr("manufacture.pocket_tool_wide"));
                    }
                    if changed {
                        form_tabs::to_do(ui, &mut tab, Tab::Geometry, tr("manufacture.found_changed"));
                    }
                    let rings_name = tr(if in_passes { "manufacture.pocket_passes" } else { "manufacture.pocket_rings" });
                    let facts: Vec<(&str, &str)> = [
                        (tr("manufacture.contour_levels"), worked_out.as_ref().map(|(levels, _)| levels.as_str())),
                        (rings_name, worked_out.as_ref().map(|(_, rings)| rings.as_str())),
                        (tr("manufacture.face_time"), time.as_deref()),
                    ]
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
                        ui_kit::text(ui, preview_note(&self.editing), ui_kit::Text::Note("manufacture_pocket_preview_note"));
                    }
                    // Why the pockets could not be looked for matters only for those found.
                    let found_trouble = if edges { None } else { self.found.trouble() };
                    // Nothing picked yet is said above, not refused.
                    let worked_trouble = if edges && self.chains.is_empty() { None } else { self.worked.trouble() };
                    refusal(ui, self.error.as_deref().or(found_trouble).or(worked_trouble));
                });
            });
        app.manufacture_workspace.form_tabs.insert(TAB_OF, tab);
        if new_tool {
            let kind = "flat_end_mill";
            super::new_tool_for(app, super::Dialog::Pocket(self), kind);
            return None;
        }
        if forget {
            super::defaults::forget(app, "pocket", tr("cmd.cam_op_pocket"));
            self.started = super::defaults::Started::Plain;
        }
        match action {
            ui_kit::Action::Ok => self.accept(app),
            // Kept as the defaults of pocket forms; the form stays open.
            ui_kit::Action::Apply => {
                super::defaults::save(app, "pocket", "pocket", tr("cmd.cam_op_pocket"), &self.params());
                Some(self)
            }
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}
