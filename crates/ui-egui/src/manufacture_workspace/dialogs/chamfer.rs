//! Chamfer's form (decision 0018 of the CAM work): the top outside edge of the part broken with
//! a chamfer mill, or its top edges found or picked; or chains of edges picked on the model, each
//! at its own height (decision 0042). It builds the parameters of `cam.op.chamfer` (of
//! `cam.op.edit` for a chamfer being changed) and shows what they would cut before OK, as the
//! other operations' forms do.
use serde_json::{Value, json};
use solidcraft_engine::cmd::{
    OperationPreview, PickedChain, ToolChoice, manufacture_preview, manufacture_rim_at, manufacture_rims, manufacture_rims_with, manufacture_tools,
};
use solidcraft_engine::doc::display_units::format_length;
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

/// Its name among the forms whose open tab is kept.
const TAB_OF: &str = "chamfer";
/// What the form's picks on the model are called.
const PICKED: &str = "Edges";
/// The choice of edges the row gains while edges are picked on the model: after [`EDGES`].
const PICKED_EDGES: usize = 2;

/// A chamfer's width and how far the tool's tip is below it when neither is typed, mm (the
/// engine's own defaults, shown in the fields).
const WIDTH: f64 = 0.5;
const TIP_BELOW: f64 = 1.0;

/// Which edges are broken: the command's word and the label.
const EDGES: [(&str, &str); 2] = [("outside", "manufacture.chamfer_edges_outside"), ("all", "manufacture.chamfer_edges_all")];

/// The openings the form has listed, each with an edge's number of its own: 0 is the outside edge,
/// and these follow. Which of them the tool can break changes with the form's numbers, and with it
/// their places in that list. An edge picked is the same one all the same.
#[derive(Default)]
struct Openings {
    /// A point in each, X and Y in the setup's WCS.
    seen: Vec<[f64; 2]>,
    /// Its place among those the tool can break now, where it is one of them.
    now: Vec<Option<usize>>,
    /// Those the tool can break, and what they were asked for with, as last found.
    rims: Vec<[f64; 2]>,
    asked: Option<Value>,
    /// Another one where these are other openings: on a changed model, or in another setup.
    number: u64,
}

impl Openings {
    /// Starts over with `rims`.
    fn start(&mut self, rims: &[[f64; 2]]) {
        (self.seen, self.now) = (rims.to_vec(), (0..rims.len()).map(Some).collect());
        self.number += 1;
    }

    /// The tool can break `rims` now, and those listed before are at the places `now` among them.
    fn follow(&mut self, rims: &[[f64; 2]], now: Vec<Option<usize>>) {
        self.now = now;
        for (k, at) in rims.iter().enumerate() {
            if !self.now.contains(&Some(k)) {
                self.seen.push(*at);
                self.now.push(Some(k));
            }
        }
    }

    /// The edge at the place `at` among those the tool can break (0 the outside edge, then `rims`).
    fn edge(&self, at: usize) -> Option<usize> {
        let Some(k) = at.checked_sub(1) else { return Some(0) };
        self.now.iter().position(|now| *now == Some(k)).map(|edge| edge + 1)
    }

    /// Where `edge` is among those the tool can break, as [`Openings::edge`] has them.
    fn place(&self, edge: usize) -> Option<usize> {
        let Some(k) = edge.checked_sub(1) else { return Some(0) };
        self.now.get(k).copied().flatten().map(|at| at + 1)
    }
}

/// Chamfer: the top outside edge of the part, or all its top edges.
pub(crate) struct ChamferForm {
    setups: Vec<SetupChoice>,
    tools: Vec<ToolChoice>,
    pub setup: usize,
    pub tool: usize,
    /// What it breaks: the edges found on the model at the part's top, or chains of edges picked
    /// on it (its place in [`GEOMETRIES`]).
    pub geometry: usize,
    /// The geometry as the form last showed it: another one since forgets what was picked.
    left_geometry: usize,
    /// The chains of edges picked on the model: the point clicked on each, in model
    /// coordinates, and the chain it named.
    pub chains: Vec<([f64; 3], PickedChain)>,
    /// Why the last click on the model named no chain, if it did not.
    chain_trouble: Option<String>,
    /// Which of [`EDGES`]: the outside edge alone, or the rims of the openings in the top too;
    /// or [`PICKED_EDGES`], the edges picked on the model.
    pub edges: usize,
    /// The edges picked, when they are neither the outside edge alone nor all of them: whether
    /// the outside edge is one, and a point in each opening whose rim is.
    pub picked: (bool, Vec<[f64; 2]>),
    /// The openings whose rims the tool can break, as the form's numbers have them: a point in
    /// each.
    rims: Worked<Vec<[f64; 2]>>,
    /// Those and the ones found for other numbers, which edges are told apart by.
    openings: Openings,
    /// Whether the model changed so that those are others.
    found_changed: bool,
    /// What was clicked on the model: the faces, each with the edge it says ([`Openings`]).
    clicked: picking::Picks<usize>,
    /// The choice of edges as the clicks last left it: another one since is the row's own.
    left_at: usize,
    /// The edges the row's choice stands for that no click has taken out ([`Openings`]): they
    /// count as picked though nothing lights them, so a click
    /// on one takes it out, as a click on an edge picked does (the owner, 2026-11-24: the
    /// outside edge to start with, easy to take out).
    chosen: Vec<usize>,
    /// The edges the clicks stand for, lit on the model, as they last were.
    lit: Vec<usize>,
    pub direction: usize,
    /// How wide the chamfer is seen from above, mm: half a millimetre until it is typed.
    pub width: f64,
    pub typed_width: bool,
    /// How far the tool's tip is below the chamfer, mm: 1 until it is typed.
    pub tip_below: f64,
    pub typed_tip_below: bool,
    /// Spindle speed, rev/min, and cutting feed, mm/min: what the tool's cutting data gives for
    /// it, until typed.
    pub rpm: f64,
    pub feed: f64,
    pub typed_rpm: bool,
    pub typed_feed: bool,
    /// The feed typed for each tooth, when that was typed last: it is held.
    pub feed_held: Option<super::HeldFeed>,
    /// The chamfer these parameters would make.
    pub(super) worked: Worked<OperationPreview>,
    /// The setup of the list the viewport was last told to draw.
    drawn_setup: Option<usize>,
    /// The chamfer being changed, when the form changes one: its `chamfer` parameters as kept.
    pub(super) editing: Option<Edited>,
    pub error: Option<String>,
    /// Its heights (decision 0037 of the CAM work).
    pub heights: super::heights::HeightsForm,
    /// Whether it started from the defaults kept for its kind's forms (decision 0071 of the CAM work).
    pub(super) started: super::defaults::Started,
}

impl ChamferForm {
    /// Takes the tool called `reference`, just made with Add Tool opened from this form: the
    /// tools that can cut it again, with that one picked.
    pub(super) fn take_tool(&mut self, app: &SolveApp, reference: u32) {
        self.tools = manufacture_tools(&app.session.doc, "chamfer");
        if let Some(at) = self.tools.iter().position(|t| t.reference == reference) {
            self.tool = at;
        }
    }

    /// For the setup the viewport draws and the first tool made to cut a chamfer, if there is one.
    pub fn new(app: &SolveApp) -> ChamferForm {
        let (setups, setup) = setups(app);
        // 0.020 in and 0.040 in.
        let units = crate::manufacture_workspace::units(app);
        let (width, typed_width) = super::starting(&units, WIDTH, 0.508);
        let (tip_below, typed_tip_below) = super::starting(&units, TIP_BELOW, 1.016);
        let tools = manufacture_tools(&app.session.doc, "chamfer");
        let tool = super::starters(&tools).next().map_or(0, |(at, _)| at);
        let mut form = ChamferForm {
            setups,
            tools,
            setup,
            tool,
            geometry: 0,
            left_geometry: 0,
            chains: Vec::new(),
            chain_trouble: None,
            edges: 0,
            picked: (false, Vec::new()),
            rims: Worked::new(),
            openings: Openings::default(),
            found_changed: false,
            clicked: picking::Picks::new(),
            left_at: 0,
            chosen: vec![0],
            lit: Vec::new(),
            direction: 0,
            width,
            typed_width,
            tip_below,
            typed_tip_below,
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
        let (started, kept) = super::defaults::start(app, "chamfer");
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
        self.direction = DIRECTIONS.iter().position(|d| Some(d.0) == base["direction"].as_str()).unwrap_or(0);
        (self.width, self.typed_width) = number("width").map_or((WIDTH, false), |v| (v, true));
        (self.tip_below, self.typed_tip_below) = number("tip_below").map_or((TIP_BELOW, false), |v| (v, true));
        (self.rpm, self.typed_rpm) = number("rpm").map_or((0.0, false), |v| (v, true));
        (self.feed, self.typed_feed) = number("feed").map_or((0.0, false), |v| (v, true));
    }

    /// The form for changing the chamfer `id`, in the setup it is in; why not, when the design
    /// has no such chamfer.
    pub fn edit(app: &SolveApp, id: &str) -> Result<ChamferForm, String> {
        let (setup, name, tool, kind, base) = kept_operation(app, id)?;
        if kind != "chamfer" {
            return Err(format!("operation {id} is not a chamfer"));
        }
        let mut form = ChamferForm::new(app);
        form.setups = vec![setup];
        form.setup = 0;
        form.tool = super::kept_tool(&form.tools, tool)?;
        form.edges = EDGES.iter().position(|e| Some(e.0) == base["edges"].as_str()).unwrap_or(0);
        // Edges picked stay as they are kept: a chamfer being changed takes no picks.
        if base["edges"] == "picked" {
            let openings =
                base["openings"].as_array().map(|all| all.iter().filter_map(|at| Some([at.get(0)?.as_f64()?, at.get(1)?.as_f64()?])).collect());
            form.picked = (base["outside"].as_bool().unwrap_or(false), openings.unwrap_or_default());
            form.edges = PICKED_EDGES;
        }
        // Its chains stay the ones it has: shown by how many points name them.
        if base["edges"] == "chains" {
            (form.geometry, form.left_geometry) = (EDGES_PICKED, EDGES_PICKED);
        }
        form.left_at = form.edges;
        // An operation being changed starts from itself, never from the defaults.
        form.fill(&base);
        form.started = super::defaults::Started::Plain;
        form.heights = super::heights::HeightsForm::kept(app, id, [true, true, true, false]);
        form.editing = Some(Edited { id: json!(id), title: name, base, ..super::Edited::default() });
        Ok(form)
    }

    /// What is missing before a chamfer can be made, if anything.
    pub fn missing(&self) -> Option<&'static str> {
        if self.setups.is_empty() {
            Some(tr("manufacture.no_setup"))
        } else if self.tools.is_empty() {
            Some(tr("manufacture.no_tool_for_chamfer"))
        } else {
            None
        }
    }

    /// The `cam.op.chamfer` parameters. What was not typed is left to the command: the width
    /// and the tip's depth its own, the speed and feed the tool's cutting data. A chamfer being
    /// changed starts from its parameters as kept, so what the form does not show (the height of
    /// its edge, its arcs) stays.
    pub fn params(&self) -> Value {
        let mut chamfer = self.editing.as_ref().map_or_else(|| json!({}), |edited| edited.base.clone());
        let kept_chains = chamfer.get("chains").cloned();
        // The outside edge alone is what a chamfer is unless it says otherwise: only the other
        // choices are written, and the picked edges only with theirs.
        if let Some(kept) = chamfer.as_object_mut() {
            ["edges", "outside", "openings", "chains"].iter().for_each(|key| {
                kept.remove(*key);
            });
        }
        if self.geometry == EDGES_PICKED {
            // Chains of edges picked: a chamfer being changed keeps its own.
            chamfer["edges"] = json!("chains");
            chamfer["chains"] = match (&self.editing, kept_chains) {
                (Some(_), Some(kept)) => kept,
                _ => json!(self.chains.iter().map(|(at, _)| *at).collect::<Vec<_>>()),
            };
        } else if self.edges == PICKED_EDGES {
            chamfer["edges"] = json!("picked");
            if self.picked.0 {
                chamfer["outside"] = json!(true);
            }
            if !self.picked.1.is_empty() {
                chamfer["openings"] = json!(self.picked.1);
            }
        } else if word(&EDGES, self.edges) == "all" {
            chamfer["edges"] = json!("all");
        }
        chamfer["direction"] = json!(word(&DIRECTIONS, self.direction));
        set_or_clear(&mut chamfer, "width", self.typed_width.then_some(self.width));
        set_or_clear(&mut chamfer, "tip_below", self.typed_tip_below.then_some(self.tip_below));
        set_or_clear(&mut chamfer, "rpm", self.typed_rpm.then_some(self.rpm));
        set_or_clear(&mut chamfer, "feed", super::given_feed(self.typed_feed, self.feed_held, self.feed));
        super::with_heights(
            &self.heights,
            json!({
                "setup": self.setups.get(self.setup).map_or("", |s| s.id.as_str()),
                "tool": self.tools.get(self.tool).map_or(0, |t| t.reference),
                "chamfer": chamfer,
            }),
        )
    }

    /// The form's parameters that say which edges can be broken: no word about the ones to break,
    /// nor how fast and which way round.
    fn asked(&self) -> Value {
        let mut asked = self.params();
        if let Some(chamfer) = asked["chamfer"].as_object_mut() {
            ["edges", "outside", "openings", "chains", "direction", "rpm", "feed"].iter().for_each(|key| {
                chamfer.remove(*key);
            });
        }
        asked
    }

    /// Whether the last click on the model was on no edge the tool can break.
    #[cfg(test)]
    pub fn pick_missed(&self) -> bool {
        self.clicked.missed
    }

    /// The edges the row's choice `edges` stands for: none for the edges picked, which say their
    /// own. All of them are also those the tool can't break as its numbers are now.
    fn of_choice(&self, edges: usize) -> Vec<usize> {
        match edges {
            0 => vec![0],
            1 => (0..=self.openings.seen.len()).collect(),
            _ => Vec::new(),
        }
    }

    /// How many of the edges picked the tool can't break as its numbers are now.
    fn left_sharp(&self) -> usize {
        self.chosen.iter().chain(&self.lit).filter(|edge| self.openings.place(**edge).is_none()).count()
    }

    /// Has the edges picked that the tool can break broken: the row's own choice of them where it
    /// has one (the outside edge alone, and all of them), else a choice the row gains, which may
    /// be none.
    fn settle(&mut self) {
        let rims = &self.openings.rims;
        let mut picked: Vec<usize> = self.chosen.iter().chain(&self.lit).filter_map(|edge| self.openings.place(*edge)).collect();
        picked.sort_unstable();
        picked.dedup();
        self.edges = if picked == [0] {
            0
        } else if picked.len() == rims.len() + 1 {
            1
        } else {
            self.picked = (picked.contains(&0), picked.iter().filter_map(|at| rims.get(at.checked_sub(1)?).copied()).collect());
            PICKED_EDGES
        };
        self.left_at = self.edges;
    }

    /// Takes the edges found for `asked`. For other numbers each edge picked stays the one it is,
    /// and waits while the tool can't break it. On a changed model, or in another setup, nothing
    /// clicked stands: the row's own choice does, and where there is none, no edge is picked.
    fn relist(&mut self, app: &SolveApp, asked: Value) {
        let Some(rims) = self.rims.get().map(|(_, rims)| rims.clone()) else { return };
        let before = self.openings.asked.replace(asked);
        let asked = self.openings.asked.as_ref();
        let (same, setup) = (before.as_ref() == asked, before.as_ref().map(|a| &a["setup"]) == asked.map(|a| &a["setup"]));
        // The same numbers as before others that nothing can be found for, such as no width.
        if same && self.openings.rims == rims {
            return;
        }
        let seen = &self.openings.seen;
        let now = asked.filter(|_| setup && !same).and_then(|asked| manufacture_rims_with(&app.session, asked, seen).ok());
        self.openings.rims.clone_from(&rims);
        let kept = now.is_some();
        match now {
            Some(now) => self.openings.follow(&rims, now),
            None => {
                self.openings.start(&rims);
                self.found_changed = setup;
            }
        }
        // A chamfer being changed keeps the edges it has.
        if self.editing.is_some() {
            return;
        }
        if !kept {
            self.lit.clear();
            self.picked = (false, Vec::new());
            self.chosen = self.of_choice(self.edges);
        } else {
            if self.edges == 1 {
                self.chosen = self.of_choice(1).into_iter().filter(|edge| !self.lit.contains(edge)).collect();
            }
            self.settle();
        }
    }

    /// Takes what was clicked on the model since the last frame (decision 0030 of the CAM
    /// work): a wall of the part is its outside edge, a wall or the floor of an opening (or of
    /// what stands in it) the opening's rim. A click on an edge not picked picks it; a click on
    /// one picked takes it out, whether a click picked it or the row's choice did (the outside
    /// edge the form starts with is taken out by one click on a wall of the part). Whether what
    /// is cut changed.
    fn take_picks(&mut self, app: &mut SolveApp, ctx: &egui::Context) -> bool {
        let asked = self.asked();
        let found = self.rims.get().map(|_| self.openings.number);
        let openings = &self.openings;
        let on_edge = |app: &SolveApp, point| openings.edge(manufacture_rim_at(&app.session, &asked, point).ok().flatten()?);
        let Some(mut clicked) = self.clicked.take(app, ctx, PICKED, found, on_edge) else { return false };
        // An edge the row's choice stood for, clicked: the click takes it out, and it is
        // not lit.
        let new: Vec<usize> = clicked.iter().filter(|edge| !self.lit.contains(edge)).copied().collect();
        for edge in new {
            if let Some(at) = self.chosen.iter().position(|chosen| *chosen == edge) {
                self.chosen.remove(at);
                self.clicked.keep(app, |lit| *lit != edge);
                clicked.retain(|lit| *lit != edge);
            }
        }
        self.lit = clicked;
        self.settle();
        true
    }

    /// Whether no edge is picked: every one the form started with was clicked out.
    pub fn none_picked(&self) -> bool {
        self.edges == PICKED_EDGES && !self.picked.0 && self.picked.1.is_empty()
    }

    /// Works the chamfer out, if its parameters or the design changed, and shows the numbers that
    /// were not typed as it gives them.
    fn refresh(&mut self, app: &SolveApp) {
        (self.width, self.tip_below) = (self.width.max(0.0), self.tip_below.max(0.0));
        let asked = self.asked();
        if self.rims.find_beside(app, &asked, {
            let asked = asked.clone();
            move |s| manufacture_rims(s, &asked)
        }) {
            self.relist(app, asked);
        }
        // Nothing is worked out of what is still being looked for the first time (decision 0070 of the CAM work): the form
        // says it is working, and refuses nothing yet.
        if self.rims.working().is_some() && self.rims.get().is_none() {
            return;
        }
        // Twice: a feed held for each tooth follows the speed the first gives.
        for _ in 0..2 {
            super::HeldFeed::follow(&mut self.feed_held, &mut self.feed, self.rpm * super::flutes(&self.tools, self.tool));
            let params = self.params();
            if !self.worked.refresh_beside(app, &params, {
                let params = params.clone();
                move |s| manufacture_preview(s, "cam.op.chamfer", &params)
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

    /// Runs the command: the form again, with the reason, when the chamfer can't be worked out or
    /// the command refuses.
    pub fn accept(mut self, app: &mut SolveApp) -> Option<ChamferForm> {
        self.refresh(app);
        if self.missing().is_some() || self.worked.result.is_err() {
            return Some(self);
        }
        let mut params = self.params();
        let made = match &self.editing {
            Some(edited) => super::run_edit(
                app,
                edited,
                json!({"id": edited.id, "tool": params["tool"], "heights": params.get("heights").cloned().unwrap_or_else(|| json!({})), "chamfer": params["chamfer"].take()}),
            ),
            None => app.run("cam.op.chamfer", params),
        };
        match made {
            Ok(_) => None,
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    pub(super) fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<ChamferForm> {
        let mut tab = app.manufacture_workspace.form_tabs.get(TAB_OF).copied().unwrap_or_default();
        // A height waits for its point while its tab is open.
        if tab != Tab::Heights {
            self.heights.let_go();
        }
        // A point clicked on the model for one of its heights is that height's, not a pick of the form's own.
        self.heights.take_point(app, ctx);
        // With Geometry open, what is picked on the model is what is broken (decision 0030 of the
        // CAM work): a choice from the row's list forgets it, and an edge clicked is taken and
        // worked out. With another tab open a click is taken all the same, and nothing is done
        // with it.
        let (choosing, busy) = (tab == Tab::Geometry, self.heights.picking());
        let chained = self.geometry == EDGES_PICKED;
        let picks = self.editing.is_none() && self.missing().is_none() && !chained;
        // Another geometry: what was picked for the other is let go of.
        if self.editing.is_none() && self.geometry != self.left_geometry {
            self.clicked.forget(app);
            picking::stop(app);
            self.lit.clear();
            self.picked = (false, Vec::new());
            self.chosen = self.of_choice(self.edges);
            self.left_geometry = self.geometry;
        }
        // Chains of edges picked (decision 0042): each edge clicked names its chain, and a chain
        // picked again is taken out.
        if self.editing.is_none() && chained && !busy {
            if choosing {
                let setup = self.setups.get(self.setup).map_or("", |s| s.id.as_str()).to_string();
                take_chain(app, ctx, &setup, &mut self.chains, &mut self.chain_trouble);
            } else {
                picking::clicked_edge(app, ctx);
            }
        }
        if picks {
            picking::faces_again(app);
        }
        if picks && self.edges != self.left_at {
            self.clicked.forget(app);
            self.left_at = self.edges;
            self.chosen = self.of_choice(self.edges);
            self.lit.clear();
        }
        self.refresh(app);
        if picks && choosing {
            if self.take_picks(app, ctx) {
                self.refresh(app);
            }
        } else if picks {
            // What was clicked on other openings was let go of as they were listed.
            self.clicked.let_go_of_others(self.rims.get().map(|_| self.openings.number));
            if !busy {
                self.clicked.hold(app, ctx, PICKED);
            }
        }
        let picking = picks.then(|| tr(if self.clicked.missed { "manufacture.chamfer_pick_missed" } else { "manufacture.chamfer_pick_hint" }));
        let setup_labels: Vec<&str> = self.setups.iter().map(|s| s.label.as_str()).collect();
        let tool_labels = super::tool_labels(&self.tools);
        let tool_labels: Vec<&str> = tool_labels.iter().map(String::as_str).collect();
        let directions = labels(&DIRECTIONS);
        // The row's choices: its own two, and while edges are picked, how many of how many.
        let picked_label = (self.edges == PICKED_EDGES).then(|| {
            let count = usize::from(self.picked.0) + self.picked.1.len();
            let of = self.rims.get().map_or(count, |(_, rims)| rims.len() + 1);
            solidcraft_ui_text::format("manufacture.picked_of", &[("count", &count.to_string()), ("of", &of.to_string())])
        });
        let mut edges = labels(&EDGES);
        edges.extend(picked_label.as_deref());
        let missing = self.missing();
        let ready = missing.is_none() && self.worked.result.is_ok() && (self.editing.is_some() || !chained || !self.chains.is_empty());
        let none_picked = if chained { self.editing.is_none() && self.chains.is_empty() } else { self.none_picked() };
        let geometries = labels(&GEOMETRIES);
        let geometry = self.geometry;
        let chains_said = chains_said(&self.chains, units, decimals);
        let kept_chains = self
            .editing
            .as_ref()
            .and_then(|edited| edited.base["chains"].as_array().map(Vec::len))
            .map(|count| solidcraft_ui_text::format("manufacture.pocket_kept", &[("count", &count.to_string())]));
        let time = self.worked.get().map(|(_, preview)| minutes_seconds(preview.cut_minutes));
        // Where the tool's tip runs: the number to check against what is beside the part.
        // (Edges picked are at their own heights, each with its own.)
        let tip = self
            .worked
            .get()
            .filter(|_| !chained)
            .and_then(|(_, preview)| preview.numbers.get("z")?.as_f64())
            .map(|z| format_length(z, units, decimals));
        // The setup picked is the one the viewport draws, so the chamfer is seen on its own stock.
        if self.drawn_setup != Some(self.setup)
            && let Some(picked) = self.setups.get(self.setup)
        {
            app.manufacture_workspace.active_setup = Some(picked.id.clone());
            self.drawn_setup = Some(self.setup);
        }
        // What there is to put right, said below the rows whichever tab is open, and the tabs it is in.
        let warnings = self.worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        // (All the edges are those the tool can break: what that leaves out is among the notes.)
        let left_sharp = if picks && self.edges != 1 { self.left_sharp() } else { 0 };
        let left_sharp =
            (left_sharp > 0).then(|| solidcraft_ui_text::format("manufacture.chamfer_left_sharp", &[("count", &left_sharp.to_string())]));
        let to_pick = (none_picked && left_sharp.is_none())
            .then(|| tr(if chained { "manufacture.contour_chains_missing" } else { "manufacture.chamfer_none_picked" }));
        let changed = picks && self.found_changed && self.edges != 0;
        let mut tabs =
            [(Tab::Tool, false), (Tab::Geometry, to_pick.is_some() || changed), (Tab::Heights, false), (Tab::Passes, left_sharp.is_some())];
        for (tab, look) in &mut tabs {
            *look |= form_tabs::warned(&warnings, *tab);
        }
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (title, ok) = window_words(&self.editing, "cmd.cam_op_chamfer");
        let (mut new_tool, mut forget) = (false, false);
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_chamfer"), "cam_chamfer", &title)
            .placed(pivot, at)
            .cards(FORM_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), Some(tr("manufacture.save_defaults")))
            .show(ctx, ready, |ui| {
                if let Some(missing) = missing {
                    ui_kit::text(ui, missing, ui_kit::Text::Note("manufacture_chamfer_missing"));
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
                            ui_kit::choice_row(ui, tr("manufacture.field_tool"), "manufacture_chamfer_tool", &mut self.tool, &tool_labels)
                        });
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                        let flutes = Some(super::flutes(&self.tools, self.tool));
                        let (rpm, feed) = speed_and_feed(ui, &mut self.rpm, (&mut self.feed, &mut self.feed_held), flutes, units);
                        self.typed_rpm |= rpm;
                        self.typed_feed |= feed;
                    }
                    Tab::Geometry => {
                        form_tabs::group(ui, "manufacture.group_what_to_cut");
                        // An operation stays in its setup and on its geometry: the rows are choices only for a new one.
                        helped(ui, "manufacture.help_setup", |ui| match (&self.editing, setup_labels.first()) {
                            (Some(_), Some(label)) => ui_kit::value_row(ui, tr("manufacture.field_setup"), label),
                            _ => ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_chamfer_setup", &mut self.setup, &setup_labels),
                        });
                        // What it breaks: edges found on the model, or chains of edges picked on it.
                        helped(ui, "manufacture.help_contour_geometry", |ui| {
                            let label = tr("manufacture.contour_geometry");
                            if self.editing.is_some() {
                                ui_kit::value_row(ui, label, geometries.get(geometry).copied().unwrap_or_default())
                            } else {
                                ui_kit::choice_row(ui, label, "manufacture_chamfer_geometry", &mut self.geometry, &geometries)
                            }
                        });
                        if chained {
                            let chains = kept_chains.as_ref().unwrap_or(&chains_said);
                            helped(ui, "manufacture.help_contour_chains", |ui| ui_kit::value_row(ui, tr("manufacture.contour_chains"), chains));
                            if kept_chains.is_none() {
                                said(ui, tr("manufacture.chamfer_chains_hint"));
                                if let Some(why) = &self.chain_trouble {
                                    said(ui, why);
                                }
                            }
                            return;
                        }
                        helped(ui, "manufacture.help_chamfer_edges", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.chamfer_edges"), "manufacture_chamfer_edges", &mut self.edges, &edges)
                        });
                        if let Some(picking) = picking {
                            said(ui, picking);
                        }
                        let note = match self.edges {
                            PICKED_EDGES if none_picked => None,
                            PICKED_EDGES => Some("manufacture.chamfer_picked_note"),
                            1 => Some("manufacture.chamfer_all_note"),
                            _ => Some("manufacture.chamfer_note"),
                        };
                        if let Some(note) = note {
                            said(ui, tr(note));
                        }
                    }
                    Tab::Heights => {
                        form_tabs::group(ui, "manufacture.group_heights");
                        self.heights.rows(ui, units, decimals, self.worked.get().map(|(_, preview)| super::heights::Seen::of(preview)).as_ref());
                    }
                    Tab::Passes => {
                        form_tabs::group(ui, "manufacture.group_cutting");
                        helped(ui, "manufacture.help_direction", |ui| {
                            let label = tr("manufacture.contour_direction");
                            ui_kit::choice_row(ui, label, "manufacture_chamfer_direction", &mut self.direction, &directions)
                        });
                        form_tabs::group(ui, "manufacture.group_chamfer");
                        self.typed_width |= helped(ui, "manufacture.help_chamfer_width", |ui| {
                            ui_kit::row(ui, tr("manufacture.chamfer_width"), |ui| ui_kit::length_field(ui, &mut self.width, units, decimals))
                        })
                        .changed();
                        self.typed_tip_below |= helped(ui, "manufacture.help_chamfer_tip_below", |ui| {
                            ui_kit::row(ui, tr("manufacture.chamfer_tip_below"), |ui| ui_kit::length_field(ui, &mut self.tip_below, units, decimals))
                        })
                        .changed();
                    }
                    Tab::Linking => {}
                });
                form_tabs::below(ui, |ui| {
                    if let Some(what) = to_pick {
                        form_tabs::to_do(ui, &mut tab, Tab::Geometry, what);
                    }
                    if let Some(what) = &left_sharp {
                        form_tabs::to_do(ui, &mut tab, Tab::Passes, what);
                    }
                    if changed {
                        form_tabs::to_do(ui, &mut tab, Tab::Geometry, tr("manufacture.found_changed"));
                    }
                    let facts: Vec<(&str, &str)> =
                        [(tr("manufacture.chamfer_tip_z"), tip.as_deref()), (tr("manufacture.face_time"), time.as_deref())]
                            .into_iter()
                            .filter_map(|(name, value)| value.map(|value| (name, value)))
                            .collect();
                    forget = super::defaults::line(ui, &self.started);
                    form_tabs::strip(ui, &mut tab, &warnings, &facts, self.worked.working().or(self.rims.working()));
                    for note in self.worked.get().map(|(_, preview)| preview.notes.as_slice()).unwrap_or_default() {
                        let note = super::in_units(ui, note);
                        said(ui, &note);
                    }
                    if ready {
                        ui_kit::text(ui, preview_note(&self.editing), ui_kit::Text::Note("manufacture_chamfer_preview_note"));
                    }
                    // With no edge picked it is said above; the engine's refusal says it again.
                    refusal(ui, self.error.as_deref().or(self.worked.trouble().filter(|_| !none_picked)));
                });
            });
        app.manufacture_workspace.form_tabs.insert(TAB_OF, tab);
        if new_tool {
            let kind = "chamfer_mill";
            super::new_tool_for(app, super::Dialog::Chamfer(self), kind);
            return None;
        }
        if forget {
            super::defaults::forget(app, "chamfer", tr("cmd.cam_op_chamfer"));
            self.started = super::defaults::Started::Plain;
        }
        match action {
            ui_kit::Action::Ok => self.accept(app),
            // Kept as the defaults of its kind's forms; the form stays open.
            ui_kit::Action::Apply => {
                super::defaults::save(app, "chamfer", "chamfer", tr("cmd.cam_op_chamfer"), &self.params());
                Some(self)
            }
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}
