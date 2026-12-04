//! Contour's form (decisions 0013 and 0021 of the CAM work): round the outside of the part, or
//! round the inside of openings found on the model. It builds the parameters of `cam.op.contour`
//! (of `cam.op.edit` for a contour being changed) and shows what they would cut before OK, as
//! the other operations' forms do.
use serde_json::{Value, json};
use solidcraft_engine::cmd::{
    FoundOpening, OperationPreview, PickedChain, Placement, ToolChoice, manufacture_chain_at, manufacture_opening_at, manufacture_openings,
    manufacture_preview, manufacture_setup_preview, manufacture_tools,
};
use solidcraft_engine::doc::display_units::{format_length, length_number};
use solidcraft_ui_text::tr;

use super::form_tabs::{self, FORM_CARDS, Tab, helped, said};
use super::{
    Edited, SetupChoice, Worked, kept_operation, labels, minutes_seconds, preview_note, refusal, set_or_clear, setups, speed_and_feed, window_words,
    word,
};
use crate::SolveApp;
use crate::manufacture_workspace::picking;
use crate::ui_kit;

/// What the form's picks on the model are called.
const PICKED: &str = "Openings";
/// Which way round the cut goes: the command's word and the label.
pub(super) const DIRECTIONS: [(&str, &str); 2] = [("climb", "manufacture.direction_climb"), ("conventional", "manufacture.direction_conventional")];
/// Which side of a wall the cut goes round: the command's word and the label.
const SIDES: [(&str, &str); 2] = [("outside", "manufacture.contour_side_outside"), ("inside", "manufacture.contour_side_inside")];
/// What the contour goes round: what is found on the model (the part's outline, or openings), or
/// chains of edges picked on the model (decision 0038 of the CAM work).
pub(super) const GEOMETRIES: [(&str, &str); 2] = [("found", "manufacture.contour_geometry_found"), ("edges", "manufacture.contour_geometry_edges")];
/// Which of [`GEOMETRIES`] is the edges picked.
pub(super) const EDGES_PICKED: usize = 1;

/// For a form that picks chains of edges on the model in the setup `setup` (Contour's, and
/// Pocket's, decision 0041 of the CAM work): takes the edge clicked since the last frame, if one
/// was, and its chain is picked, or taken out of `chains` when it is picked already. Why a click
/// named no chain is left in `trouble`.
pub(super) fn take_chain(
    app: &mut SolveApp,
    ctx: &egui::Context,
    setup: &str,
    chains: &mut Vec<([f64; 3], PickedChain)>,
    trouble: &mut Option<String>,
) {
    let Some(point) = picking::clicked_edge(app, ctx) else { return };
    // To the micron: a click is no more exact than that.
    let micron = |v: f64| (v * 1e6).round() / 1e6;
    let at = [micron(point.x), micron(point.y), micron(point.z)];
    match manufacture_chain_at(&app.session, setup, at) {
        Ok(chain) => {
            *trouble = None;
            let same = |c: &PickedChain| c.body == chain.body && c.first_edge == chain.first_edge;
            match chains.iter().position(|(_, picked)| same(picked)) {
                Some(at) => {
                    chains.remove(at);
                }
                None => chains.push((at, chain)),
            }
        }
        Err(why) => *trouble = Some(why),
    }
}

/// What the `chains` picked are, as a form says it: how many, how many closed, how long; of one,
/// whether it is closed.
pub(super) fn chains_said(chains: &[([f64; 3], PickedChain)], units: &str, decimals: u8) -> String {
    if chains.is_empty() {
        return tr("manufacture.contour_chains_none").to_string();
    }
    let long = format_length(chains.iter().map(|(_, c)| c.length).sum(), units, decimals);
    if let [(_, one)] = chains {
        let key = if one.closed { "manufacture.contour_chain_closed" } else { "manufacture.contour_chain_open" };
        return solidcraft_ui_text::format(key, &[("length", &long)]);
    }
    let closed = chains.iter().filter(|(_, c)| c.closed).count().to_string();
    solidcraft_ui_text::format("manufacture.contour_chains_value", &[("count", &chains.len().to_string()), ("closed", &closed), ("length", &long)])
}
/// [`SIDES`] as they are said of chains picked: the same words for the command.
const CHAIN_SIDES: [(&str, &str); 2] = [("outside", "manufacture.contour_chains_outside"), ("inside", "manufacture.contour_chains_inside")];
/// The widest tool picked for an opening, as a share of the widest circle that fits in it.
const WIDEST_TOOL: f64 = 0.9;
/// The stepdown a contour takes when none is typed, as a share of the tool's diameter (the
/// engine's own default, shown in the field).
const STEPDOWN_SHARE: f64 = 0.5;
/// How far apart sideways a contour's passes are when no stepover is typed, as a share of the
/// tool's diameter (the engine's own default, shown in the field), and the most passes there are.
const STEPOVER_SHARE: f64 = 0.4;
const MOST_PASSES: u32 = 100;
/// The radius of the arcs on to the wall and off it when none is typed, as a share of the
/// tool's diameter, and a tab's width and height, mm (the engine's own defaults, shown in the
/// fields).
const LEAD_SHARE: f64 = 0.1;
const TAB_WIDTH: f64 = 6.0;
const TAB_HEIGHT: f64 = 2.0;

/// Its name among the forms whose open tab is kept.
const TAB_OF: &str = "contour";

/// Contour: round the outside of the part, or round the inside of its openings.
pub(crate) struct ContourForm {
    setups: Vec<SetupChoice>,
    tools: Vec<ToolChoice>,
    pub setup: usize,
    /// Which of [`SIDES`]: round the outside of the part, or round the inside of openings.
    pub side: usize,
    /// The openings the setup picked has, as the engine found them: looked for once the side
    /// is inside.
    found: Worked<Vec<FoundOpening>>,
    /// Which of the choices of openings is cut ([`ContourForm::choices`]).
    pub opening: usize,
    /// The openings picked on the model, when they are none of the row's own choices: their
    /// places among those found, in order.
    pub picks: Vec<usize>,
    /// What was clicked on the model: the faces, each with the opening it is of.
    clicked: picking::Picks<usize>,
    /// The choice as the clicks on the model last left it: another one since is the row's own.
    left_at: usize,
    /// The choice of openings and the picks the tool was last suited to.
    suited_to: Option<(usize, Vec<usize>)>,
    pub tool: usize,
    /// Whether the tool was picked by hand: until then, inside, it is the widest that fits the
    /// openings picked.
    pub picked_tool: bool,
    pub direction: usize,
    /// The Z the cut goes down to in the setup's WCS, mm: the part's bottom until it is typed.
    pub bottom: f64,
    pub typed_bottom: bool,
    /// mm: half the tool's diameter until it is typed.
    pub stepdown: f64,
    pub typed_stepdown: bool,
    /// Stock left on the wall, mm.
    pub leave: f64,
    /// Outside: how many passes sideways at each level, the last one on the wall: one until
    /// typed. Their distance apart, mm: four tenths of the tool's diameter until it is typed.
    pub passes: u32,
    pub stepover: f64,
    pub typed_stepover: bool,
    /// The radius of the arcs on to the wall and off it, mm: a tenth of the tool's diameter
    /// until it is typed. 0 is straight in and out.
    pub lead: f64,
    pub typed_lead: bool,
    /// How many tabs hold each part: none until typed. Their width and height, mm.
    pub tabs: u32,
    pub tab_width: f64,
    pub tab_height: f64,
    pub typed_tab_width: bool,
    pub typed_tab_height: bool,
    /// Spindle speed, rev/min, and cutting feed, mm/min: what the tool's cutting data gives for
    /// it, until typed.
    pub rpm: f64,
    pub feed: f64,
    pub typed_rpm: bool,
    pub typed_feed: bool,
    /// The feed typed for each tooth, when that was typed last: it is held.
    pub feed_held: Option<super::HeldFeed>,
    /// Where the setup sits on the model: the part's bottom is read from it. (Boxed: it is the
    /// largest thing here, and the form is one of several kept in one enum.)
    placed: Worked<Box<Placement>>,
    /// The contour these parameters would make.
    pub(super) worked: Worked<OperationPreview>,
    /// The setup of the list the viewport was last told to draw.
    drawn_setup: Option<usize>,
    /// The contour being changed, when the form changes one: its `contour` parameters as kept.
    pub(super) editing: Option<Edited>,
    pub error: Option<String>,
    /// Its heights (decision 0037 of the CAM work).
    pub heights: super::heights::HeightsForm,
    /// Which of [`GEOMETRIES`].
    pub geometry: usize,
    /// The chains picked on the model: the point clicked on each, in model coordinates, and the
    /// chain it named.
    pub chains: Vec<([f64; 3], PickedChain)>,
    /// Whether the contour being changed goes along open chains, as it was last worked out.
    pub kept_along: bool,
    /// Why the last click on the model named no chain, if it did not.
    chain_trouble: Option<String>,
    /// Whether it started from the defaults kept for its kind's forms (decision 0071 of the CAM work).
    pub(super) started: super::defaults::Started,
}

impl ContourForm {
    /// Takes the tool called `reference`, just made with Add Tool opened from this form: the
    /// tools that can cut it again, with that one picked.
    pub(super) fn take_tool(&mut self, app: &SolveApp, reference: u32) {
        self.tools = manufacture_tools(&app.session.doc, "contour");
        if let Some(at) = self.tools.iter().position(|t| t.reference == reference) {
            self.tool = at;
            self.picked_tool = true;
        }
    }

    /// For the setup the viewport draws and the first tool made to cut a wall, or the first there is.
    pub fn new(app: &SolveApp) -> ContourForm {
        let (setups, setup) = setups(app);
        let tools = manufacture_tools(&app.session.doc, "contour");
        let (tool, diameter) = super::starters(&tools).next().map_or((0, 0.0), |(at, t)| (at, t.diameter));
        let made_up = |share: f64| super::made_up(app, share * diameter);
        let (stepdown, lead, stepover) = (made_up(STEPDOWN_SHARE), made_up(LEAD_SHARE), made_up(STEPOVER_SHARE));
        // Tabs 0.250 in wide and 0.080 in high.
        let units = crate::manufacture_workspace::units(app);
        let (tab_width, typed_tab_width) = super::starting(&units, TAB_WIDTH, 6.35);
        let (tab_height, typed_tab_height) = super::starting(&units, TAB_HEIGHT, 2.032);
        let mut form = ContourForm {
            setups,
            tools,
            setup,
            side: 0,
            found: Worked::new(),
            opening: 0,
            picks: Vec::new(),
            clicked: picking::Picks::new(),
            left_at: 0,
            suited_to: None,
            tool,
            picked_tool: false,
            direction: 0,
            bottom: 0.0,
            typed_bottom: false,
            stepdown,
            typed_stepdown: false,
            leave: 0.0,
            passes: 1,
            stepover,
            typed_stepover: false,
            lead,
            typed_lead: false,
            tabs: 0,
            tab_width,
            tab_height,
            typed_tab_width,
            typed_tab_height,
            rpm: 0.0,
            feed: 0.0,
            typed_rpm: false,
            typed_feed: false,
            feed_held: None,
            placed: Worked::new(),
            worked: Worked::new(),
            drawn_setup: None,
            editing: None,
            heights: super::heights::HeightsForm::new([true; 4]),
            geometry: 0,
            chains: Vec::new(),
            kept_along: false,
            chain_trouble: None,
            error: None,
            started: super::defaults::Started::Plain,
        };
        // A new form starts from the defaults kept for its kind's forms, where there are some.
        let (started, kept) = super::defaults::start(app, "contour");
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
        self.side = SIDES.iter().position(|side| Some(side.0) == base["side"].as_str()).unwrap_or(0);
        self.direction = DIRECTIONS.iter().position(|d| Some(d.0) == base["direction"].as_str()).unwrap_or(0);
        (self.stepdown, self.typed_stepdown) = number("stepdown").map_or((self.stepdown, false), |v| (v, true));
        self.leave = number("leave").unwrap_or(0.0);
        self.passes = base["passes"].as_u64().map_or(1, |passes| u32::try_from(passes).unwrap_or(MOST_PASSES)).clamp(1, MOST_PASSES);
        (self.stepover, self.typed_stepover) = number("stepover").map_or((self.stepover, false), |v| (v, true));
        (self.lead, self.typed_lead) = number("lead").map_or((self.lead, false), |v| (v, true));
        let tabs = &base["tabs"];
        self.tabs = tabs["count"].as_u64().map_or(0, |count| u32::try_from(count).unwrap_or(u32::MAX));
        (self.tab_width, self.typed_tab_width) = tabs["width"].as_f64().map_or((TAB_WIDTH, false), |v| (v, true));
        (self.tab_height, self.typed_tab_height) = tabs["height"].as_f64().map_or((TAB_HEIGHT, false), |v| (v, true));
        (self.rpm, self.typed_rpm) = number("rpm").map_or((0.0, false), |v| (v, true));
        (self.feed, self.typed_feed) = number("feed").map_or((0.0, false), |v| (v, true));
    }

    /// The form for changing the contour `id`, in the setup it is in; why not, when the design
    /// has no such contour.
    pub fn edit(app: &SolveApp, id: &str) -> Result<ContourForm, String> {
        let (setup, name, tool, kind, base) = kept_operation(app, id)?;
        if kind != "contour" {
            return Err(format!("operation {id} is not a contour"));
        }
        let tools = manufacture_tools(&app.session.doc, "contour");
        let number = |key: &str| base[key].as_f64();
        let mut form = ContourForm::new(app);
        form.setups = vec![setup];
        form.setup = 0;
        (form.tool, form.picked_tool) = (super::kept_tool(&tools, tool)?, true);
        form.tools = tools;
        (form.bottom, form.typed_bottom) = number("bottom").map_or((0.0, false), |v| (v, true));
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

    /// What is missing before a contour can be made, if anything.
    pub fn missing(&self) -> Option<&'static str> {
        if self.setups.is_empty() {
            Some(tr("manufacture.no_setup"))
        } else if self.tools.is_empty() {
            Some(tr("manufacture.no_tool_for_contour"))
        } else {
            None
        }
    }

    /// Takes the edge clicked on the model since the last frame, if one was: its chain is picked,
    /// or taken out when it is picked already. Why a click named no chain is kept to say.
    fn take_edge(&mut self, app: &mut SolveApp, ctx: &egui::Context) {
        let setup = self.setups.get(self.setup).map_or("", |s| s.id.as_str()).to_string();
        take_chain(app, ctx, &setup, &mut self.chains, &mut self.chain_trouble);
    }

    /// What the chains picked are, as the form says it: how many, how many closed, how long.
    fn chains_said(&self, units: &str, decimals: u8) -> String {
        chains_said(&self.chains, units, decimals)
    }

    /// Whether the cut goes round the inside of openings.
    pub fn inside(&self) -> bool {
        word(&SIDES, self.side) == "inside" && !self.along()
    }

    /// Whether it goes along open chains (decision 0043 of the CAM work), which have no side to
    /// choose, no arcs in and out and no tabs: every chain picked is open. A contour being
    /// changed keeps its chains, and says so when it is worked out.
    pub fn along(&self) -> bool {
        match &self.editing {
            Some(_) => self.kept_along,
            None => self.geometry == EDGES_PICKED && !self.chains.is_empty() && self.chains.iter().all(|(_, chain)| !chain.closed),
        }
    }

    /// The openings found, none while they could not be (or the side is the outside).
    pub fn openings(&self) -> &[FoundOpening] {
        self.found.get().map_or(&[], |(_, found)| found.as_slice())
    }

    /// What the form offers to cut round the inside of, as places in [`ContourForm::openings`]:
    /// every two or more openings that are cut to one depth, together, then each one alone;
    /// and after them, while openings are picked on the model that are none of those choices,
    /// the choice that stands for them.
    pub fn choices(&self) -> Vec<Vec<usize>> {
        let found = self.openings();
        let mut together: Vec<Vec<usize>> = Vec::new();
        for (at, opening) in found.iter().enumerate() {
            let alike = |group: &Vec<usize>| {
                group
                    .first()
                    .and_then(|first| found.get(*first))
                    .is_some_and(|first| first.through == opening.through && (first.bottom - opening.bottom).abs() <= 1e-6)
            };
            match together.iter_mut().find(|group| alike(group)) {
                Some(group) => group.push(at),
                None => together.push(vec![at]),
            }
        }
        together.retain(|group| group.len() > 1);
        together.into_iter().chain((0..found.len()).map(|at| vec![at])).chain((!self.picks.is_empty()).then(|| self.picks.clone())).collect()
    }

    /// Whether the last click on the model was on no opening.
    #[cfg(test)]
    pub fn pick_missed(&self) -> bool {
        self.clicked.missed
    }

    /// Takes what was clicked on the model since the last frame (decision 0030 of the CAM
    /// work), inside. The opening clicked last says how deep the cut goes, and the ones cut to
    /// another depth are picked no longer; the ones picked are the row's own choice of them
    /// where it has one, else a choice the row gains. Whether what is cut changed.
    fn take_picks(&mut self, app: &mut SolveApp, ctx: &egui::Context) -> bool {
        let found = self.found.get().map(|(key, _)| key);
        let setup = self.setups.get(self.setup).map_or("", |s| s.id.as_str()).to_string();
        let on_opening = |app: &SolveApp, point| manufacture_opening_at(&app.session, &setup, point).ok().flatten();
        let changed = match self.clicked.take(app, ctx, PICKED, found, on_opening) {
            None => false,
            Some(clicked) => {
                self.picks.clear();
                let openings = self.openings();
                let alike = |a: usize, b: usize| {
                    openings.get(a).zip(openings.get(b)).is_some_and(|(a, b)| a.through == b.through && (a.bottom - b.bottom).abs() <= 1e-6)
                };
                let mut picks: Vec<usize> =
                    clicked.last().map_or(Vec::new(), |last| clicked.iter().copied().filter(|at| alike(*at, *last)).collect());
                picks.sort_unstable();
                self.clicked.keep(app, |at| picks.contains(at));
                // The row's own choice of them, where it has one: none picked is its first.
                let own = if picks.is_empty() { Some(0) } else { self.choices().iter().position(|choice| *choice == picks) };
                match own {
                    Some(choice) => self.opening = choice,
                    None => (self.opening, self.picks) = (self.choices().len(), picks),
                }
                true
            }
        };
        self.left_at = self.opening;
        changed
    }

    /// The openings the choice picked stands for.
    pub fn picked(&self) -> Vec<&FoundOpening> {
        let found = self.openings();
        self.choices().get(self.opening).map(|choice| choice.iter().filter_map(|at| found.get(*at)).collect()).unwrap_or_default()
    }

    /// The choices of openings as the form offers them: "40.00 × 30.00 mm, through the part",
    /// "Ø24.00 mm, 8.00 mm deep", "All 3 through the part".
    pub fn choice_labels(&self, units: &str, decimals: u8) -> Vec<String> {
        let found = self.openings();
        let label = |choice: &Vec<usize>| {
            let Some(first) = choice.first().and_then(|at| found.get(*at)) else { return String::new() };
            let (count, depth) = (choice.len().to_string(), format_length(first.depth, units, decimals));
            let (width, height) = (length_number(first.size[0], units, decimals), format_length(first.size[1], units, decimals));
            let diameter = first.diameter.map(|diameter| format_length(diameter, units, decimals)).unwrap_or_default();
            let key = match (choice.len() > 1, first.through, first.diameter.is_some()) {
                (true, true, _) => "manufacture.contour_openings_through",
                (true, false, _) => "manufacture.contour_openings_deep",
                (false, true, true) => "manufacture.contour_round_through",
                (false, false, true) => "manufacture.contour_round_deep",
                (false, true, false) => "manufacture.contour_opening_through",
                (false, false, false) => "manufacture.contour_opening_deep",
            };
            solidcraft_ui_text::format(key, &[("count", &count), ("depth", &depth), ("width", &width), ("height", &height), ("diameter", &diameter)])
        };
        let mut labels: Vec<String> = self.choices().iter().map(label).collect();
        // The openings picked on the model: how many they are, of those cut to their depth.
        if let (false, Some(last)) = (self.picks.is_empty(), labels.last_mut()) {
            let first = self.picks.first().and_then(|at| found.get(*at));
            let alike =
                first.map_or(0, |first| found.iter().filter(|o| o.through == first.through && (o.bottom - first.bottom).abs() <= 1e-6).count());
            *last = solidcraft_ui_text::format("manufacture.picked_of", &[("count", &self.picks.len().to_string()), ("of", &alike.to_string())]);
        }
        labels
    }

    /// The tool that suits openings the narrowest of which lets a circle `widest` across in: the
    /// widest tool that is no more than nine tenths of that, else the narrowest there is, which
    /// then says why it does not fit.
    fn fitting_tool(&self, widest: f64) -> usize {
        let fits = super::starters(&self.tools).filter(|(_, tool)| tool.diameter <= WIDEST_TOOL * widest + 1e-6).max_by(super::wider);
        fits.or(super::starters(&self.tools).min_by(super::narrower)).map_or(0, |(at, _)| at)
    }

    /// The `cam.op.contour` parameters. What was not typed is left to the command, so it keeps
    /// following the model and the tool: the bottom the part's (inside, the opening's floor, or
    /// through), the stepdown and the arcs the tool's diameter, the speed and feed its cutting
    /// data. Inside, a point in each opening picked names it; there are no tabs there. A contour
    /// being changed starts from its parameters as kept, so what the form does not show (its
    /// top, its clearance, its side and its openings) stays.
    pub fn params(&self) -> Value {
        let mut contour = self.editing.as_ref().map_or_else(|| json!({}), |edited| edited.base.clone());
        if self.editing.is_none() && self.geometry == EDGES_PICKED {
            contour["side"] = json!(if self.along() { "outside" } else { word(&SIDES, self.side) });
            contour["edges"] = json!(self.chains.iter().map(|(at, _)| *at).collect::<Vec<_>>());
        } else if self.editing.is_none() && self.inside() {
            contour["side"] = json!("inside");
            contour["openings"] = json!(self.picked().iter().map(|opening| opening.at).collect::<Vec<_>>());
        }
        contour["direction"] = json!(word(&DIRECTIONS, self.direction));
        set_or_clear(&mut contour, "bottom", self.typed_bottom.then_some(self.bottom));
        set_or_clear(&mut contour, "stepdown", self.typed_stepdown.then_some(self.stepdown));
        set_or_clear(&mut contour, "leave", (self.leave > 0.0).then_some(self.leave));
        set_or_clear(&mut contour, "lead", (self.typed_lead && !self.along()).then_some(self.lead));
        // Passes sideways are the outside's, and a stepover is what lies between two or more.
        let passes = if self.inside() { 1 } else { self.passes };
        if passes > 1 {
            contour["passes"] = json!(passes);
        } else if let Some(kept) = contour.as_object_mut() {
            kept.remove("passes");
        }
        set_or_clear(&mut contour, "stepover", (passes > 1 && self.typed_stepover).then_some(self.stepover));
        if self.tabs > 0 && !self.inside() && !self.along() && passes == 1 {
            let mut tabs = json!({"count": self.tabs});
            set_or_clear(&mut tabs, "width", self.typed_tab_width.then_some(self.tab_width));
            set_or_clear(&mut tabs, "height", self.typed_tab_height.then_some(self.tab_height));
            contour["tabs"] = tabs;
        } else if let Some(kept) = contour.as_object_mut() {
            kept.remove("tabs");
        }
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

    /// Works the contour out, if its parameters or the design changed, and shows the numbers that
    /// were not typed as it gives them.
    fn refresh(&mut self, app: &SolveApp) {
        // The part's bottom, read where the setup sits: known even when the contour can't be
        // worked out, which is when it most needs changing.
        let setup = json!({"id": self.setups.get(self.setup).map_or("", |s| s.id.as_str())});
        self.placed.refresh(app, &setup, || manufacture_setup_preview(&app.session, "cam.setup.edit", &setup).map(Box::new));
        // Inside, the openings are looked for, and the tool follows the ones picked until it
        // is picked by hand. A contour being changed keeps its openings: nothing is looked for.
        if self.inside() && self.editing.is_none() && self.geometry != EDGES_PICKED {
            let id = self.setups.get(self.setup).map_or("", |s| s.id.as_str()).to_string();
            if self.found.find_beside(app, &setup, {
                let id = id.clone();
                move |s| manufacture_openings(s, &id)
            }) {
                (self.opening, self.suited_to) = (0, None);
            }
            if self.found.get().is_some() {
                self.opening = self.opening.min(self.choices().len().saturating_sub(1));
            }
            let suited = self.suited_to.as_ref().is_some_and(|(choice, picks)| *choice == self.opening && *picks == self.picks);
            if !suited {
                self.suited_to = Some((self.opening, self.picks.clone()));
                let widest = self.picked().iter().map(|opening| opening.widest).fold(f64::INFINITY, f64::min);
                if !self.picked_tool && widest.is_finite() {
                    self.tool = self.fitting_tool(widest);
                }
            }
        }
        if !self.typed_bottom {
            // Where the cut ends unless typed: inside, where the openings picked end (a
            // contour being changed says where it ended when it was last worked out).
            let worked = || self.lowest();
            let found = match (self.inside(), &self.editing) {
                // Round chains picked: their height.
                _ if self.geometry == EDGES_PICKED && self.editing.is_none() => self.chains.first().map(|(_, chain)| chain.z),
                _ if self.geometry == EDGES_PICKED => worked(),
                (true, None) => self.picked().first().map(|opening| opening.bottom),
                (true, Some(_)) => worked(),
                (false, _) => None,
            };
            if let Some(bottom) = found.or(self.placed.result.as_ref().ok().map(|placement| placement.model.min.z)) {
                self.bottom = bottom;
            }
        }
        if !self.typed_stepdown {
            self.stepdown = self.tools.get(self.tool).map_or(self.stepdown, |t| super::made_up(app, STEPDOWN_SHARE * t.diameter));
        }
        if !self.typed_lead {
            self.lead = self.tools.get(self.tool).map_or(self.lead, |t| super::made_up(app, LEAD_SHARE * t.diameter));
        }
        if !self.typed_stepover {
            self.stepover = self.tools.get(self.tool).map_or(self.stepover, |t| super::made_up(app, STEPOVER_SHARE * t.diameter));
        }
        self.passes = self.passes.clamp(1, MOST_PASSES);
        (self.leave, self.lead) = (self.leave.max(0.0), self.lead.max(0.0));
        // Twice: a feed held for each tooth follows the speed the first gives.
        for _ in 0..2 {
            super::HeldFeed::follow(&mut self.feed_held, &mut self.feed, self.rpm * super::flutes(&self.tools, self.tool));
            let params = self.params();
            if !self.worked.refresh_beside(app, &params, {
                let params = params.clone();
                move |s| manufacture_preview(s, "cam.op.contour", &params)
            }) {
                return;
            }
            self.error = None;
            if self.worked.result.is_err() {
                let (typed, shown) = ((self.typed_rpm, self.typed_feed), (self.rpm, self.feed));
                (self.rpm, self.feed) = super::unworked(&self.tools, self.tool, self.worked.tool, typed, shown);
            }
            if let Ok(preview) = &self.worked.result {
                self.kept_along = preview.numbers.get("along").and_then(Value::as_bool) == Some(true);
                if !self.typed_rpm {
                    self.rpm = preview.rpm.round();
                }
                if !self.typed_feed {
                    self.feed = preview.feed;
                }
            }
        }
    }

    /// The Z of the lowest level it would cut, once that is worked out.
    fn lowest(&self) -> Option<f64> {
        self.worked.get()?.1.numbers.get("levels")?.as_array()?.last()?.as_f64()
    }

    /// The levels the contour would cut, as the form says them: how many, and how deep each.
    fn levels(&self, units: &str, decimals: u8) -> Option<String> {
        let (_, preview) = self.worked.get()?;
        let levels = preview.numbers.get("levels")?.as_array()?;
        let (top, bottom) = (preview.numbers.get("top")?.as_f64()?, levels.last()?.as_f64()?);
        let each = format_length((top - bottom) / levels.len().max(1) as f64, units, decimals);
        Some(solidcraft_ui_text::format("manufacture.contour_levels_value", &[("count", &levels.len().to_string()), ("depth", &each)]))
    }

    /// Runs the command: the form again, with the reason, when the contour can't be worked out or
    /// the command refuses.
    pub fn accept(mut self, app: &mut SolveApp) -> Option<ContourForm> {
        self.refresh(app);
        let nothing_picked = self.inside() && self.editing.is_none() && self.picked().is_empty();
        if self.missing().is_some() || nothing_picked || self.worked.result.is_err() {
            return Some(self);
        }
        let mut params = self.params();
        let made = match &self.editing {
            Some(edited) => super::run_edit(
                app,
                edited,
                json!({"id": edited.id, "tool": params["tool"], "heights": params.get("heights").cloned().unwrap_or_else(|| json!({})), "contour": params["contour"].take()}),
            ),
            None => app.run("cam.op.contour", params),
        };
        match made {
            Ok(_) => None,
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    pub(super) fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<ContourForm> {
        let mut tab = app.manufacture_workspace.form_tabs.get(TAB_OF).copied().unwrap_or_default();
        // A height waits for its point while its tab is open.
        if tab != Tab::Heights {
            self.heights.let_go();
        }
        // A point clicked on the model for one of its heights is that height's, not a pick of the form's own.
        self.heights.take_point(app, ctx);
        // What is cut is picked while Geometry is open. With another tab open a click on the model
        // is taken all the same and nothing is done with it: what was picked is kept, and the
        // app selects nothing (which Delete would then delete).
        let choosing = tab == Tab::Geometry;
        // Inside, what is picked on the model is what is cut round (decision 0030 of the CAM
        // work): a choice from the row's list forgets it, and an opening clicked is taken and
        // worked out.
        let picks = self.editing.is_none() && self.inside() && self.geometry != EDGES_PICKED;
        // Round edges picked: each edge clicked names its chain, and a chain picked again is
        // taken out.
        if self.editing.is_none() && self.geometry == EDGES_PICKED && !self.heights.picking() {
            if choosing {
                self.take_edge(app, ctx);
            } else {
                picking::clicked_edge(app, ctx);
            }
        }
        if picks {
            picking::faces_again(app);
        }
        if picks && self.opening != self.left_at {
            self.clicked.forget(app);
            self.picks.clear();
        }
        self.refresh(app);
        if picks && choosing {
            if self.take_picks(app, ctx) {
                self.refresh(app);
            }
        } else if picks && !self.heights.picking() {
            self.clicked.hold(app, ctx, PICKED);
        }
        let picking = picks.then(|| tr(if self.clicked.missed { "manufacture.opening_pick_missed" } else { "manufacture.opening_pick_hint" }));
        let setup_labels: Vec<&str> = self.setups.iter().map(|s| s.label.as_str()).collect();
        let tool_labels = super::tool_labels(&self.tools);
        let tool_labels: Vec<&str> = tool_labels.iter().map(String::as_str).collect();
        let directions = labels(&DIRECTIONS);
        let sides = labels(if self.geometry == EDGES_PICKED { &CHAIN_SIDES } else { &SIDES });
        let (inside, along) = (self.inside(), self.along());
        let choice_labels = self.choice_labels(units, decimals);
        let choice_labels: Vec<&str> = choice_labels.iter().map(String::as_str).collect();
        // The openings of a contour being changed: how many it has.
        let kept_openings = self.editing.as_ref().map(|edited| {
            let count = edited.base["openings"].as_array().map_or(0, Vec::len).to_string();
            solidcraft_ui_text::format("manufacture.pocket_kept", &[("count", &count)])
        });
        let missing = self.missing();
        let edges = self.geometry == EDGES_PICKED;
        let ready = missing.is_none()
            && self.worked.result.is_ok()
            && (self.editing.is_some() || if edges { !self.chains.is_empty() } else { !inside || !self.picked().is_empty() });
        let geometries = labels(&GEOMETRIES);
        let geometry = self.geometry;
        let chains_said = self.chains_said(units, decimals);
        let time = self.worked.get().map(|(_, preview)| minutes_seconds(preview.cut_minutes));
        let levels = self.levels(units, decimals);
        // The setup picked is the one the viewport draws, so the contour is seen on its own stock.
        if self.drawn_setup != Some(self.setup)
            && let Some(picked) = self.setups.get(self.setup)
        {
            app.manufacture_workspace.active_setup = Some(picked.id.clone());
            self.drawn_setup = Some(self.setup);
        }
        // What there is to put right, said below the rows whichever tab is open, and the tabs it is in.
        let to_pick = match self.editing {
            Some(_) => None,
            None if edges => self.chains.is_empty().then(|| tr("manufacture.contour_chains_missing").to_string()),
            // Why no openings could be looked for, or that the part has none.
            None if inside && choice_labels.is_empty() => {
                Some(self.found.trouble().filter(|why| !why.is_empty()).unwrap_or(tr("manufacture.contour_no_openings")).to_string())
            }
            None => None,
        };
        let warnings = self.worked.get().map(|(_, preview)| preview.warnings.clone()).unwrap_or_default();
        // Tabs hold a part that is cut round all the way down, in one pass sideways.
        let tabbed = !inside && !along && self.passes <= 1;
        // Round the outside, or round edges picked, nothing found is cut.
        let changed = inside && !edges && self.found.changed;
        let mut tabs = vec![(Tab::Tool, false), (Tab::Geometry, to_pick.is_some() || changed), (Tab::Heights, false), (Tab::Passes, false)];
        // Along an open chain there are no arcs in and out, and nothing else in Linking.
        if !along {
            tabs.push((Tab::Linking, false));
        }
        for (tab, look) in &mut tabs {
            *look |= form_tabs::warned(&warnings, *tab);
        }
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (title, ok) = window_words(&self.editing, "cmd.cam_op_contour");
        let (mut new_tool, mut forget) = (false, false);
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_contour"), "cam_contour", &title)
            .placed(pivot, at)
            .cards(FORM_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), Some(tr("manufacture.save_defaults")))
            .show(ctx, ready, |ui| {
                if let Some(missing) = missing {
                    ui_kit::text(ui, missing, ui_kit::Text::Note("manufacture_contour_missing"));
                    // With no tool to cut with, one can be made here and the form comes back with it.
                    if self.tools.is_empty() {
                        new_tool = ui_kit::icon_label_button(ui, tr("manufacture.new_tool"), "cam_tool_new", true, false).clicked();
                    }
                    return;
                }
                form_tabs::page(ui, &mut tab, &tabs, |ui, tab| match tab {
                    Tab::Tool => {
                        let tool = self.tool;
                        form_tabs::group(ui, "manufacture.group_tool");
                        helped(ui, "manufacture.help_tool", |ui| {
                            ui_kit::choice_row(ui, tr("manufacture.field_tool"), "manufacture_contour_tool", &mut self.tool, &tool_labels)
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
                        // An operation stays in its setup: the row is a choice only for a new one.
                        match (&self.editing, setup_labels.first()) {
                            (Some(_), Some(label)) => {
                                helped(ui, "manufacture.help_setup", |ui| ui_kit::value_row(ui, tr("manufacture.field_setup"), label));
                            }
                            _ => {
                                helped(ui, "manufacture.help_setup", |ui| {
                                    ui_kit::choice_row(ui, tr("manufacture.field_setup"), "manufacture_contour_setup", &mut self.setup, &setup_labels)
                                });
                            }
                        }
                        // What it goes round: found on the model, or chains of edges picked on it.
                        // A contour being changed stays on it, on its side and on its openings.
                        helped(ui, "manufacture.help_contour_geometry", |ui| match &kept_openings {
                            Some(_) => {
                                ui_kit::value_row(ui, tr("manufacture.contour_geometry"), geometries.get(geometry).copied().unwrap_or_default())
                            }
                            None => {
                                let label = tr("manufacture.contour_geometry");
                                ui_kit::choice_row(ui, label, "manufacture_contour_geometry", &mut self.geometry, &geometries)
                            }
                        });
                        if !along {
                            helped(ui, "manufacture.help_contour_side", |ui| match &kept_openings {
                                Some(_) => ui_kit::value_row(ui, tr("manufacture.contour_side"), sides.get(self.side).copied().unwrap_or_default()),
                                None => ui_kit::choice_row(ui, tr("manufacture.contour_side"), "manufacture_contour_side", &mut self.side, &sides),
                            });
                        }
                        match &kept_openings {
                            Some(_) if edges => {
                                let count = self.editing.as_ref().and_then(|e| e.base["edges"].as_array().map(Vec::len)).unwrap_or(0).to_string();
                                let kept = solidcraft_ui_text::format("manufacture.pocket_kept", &[("count", &count)]);
                                ui_kit::value_row(ui, tr("manufacture.contour_chains"), &kept);
                            }
                            Some(kept) if inside => {
                                ui_kit::value_row(ui, tr("manufacture.contour_opening"), kept);
                            }
                            None if edges => {
                                helped(ui, "manufacture.help_contour_chains", |ui| {
                                    ui_kit::value_row(ui, tr("manufacture.contour_chains"), &chains_said)
                                });
                                said(ui, tr("manufacture.contour_chains_hint"));
                                if let Some(why) = &self.chain_trouble {
                                    let why = super::in_units(ui, why);
                                    ui_kit::status_line(ui, &why, ui_kit::StatusTone::Warning);
                                }
                            }
                            None if inside && !choice_labels.is_empty() => {
                                helped(ui, "manufacture.help_contour_opening", |ui| {
                                    let label = tr("manufacture.contour_opening");
                                    ui_kit::choice_row(ui, label, "manufacture_contour_opening", &mut self.opening, &choice_labels)
                                });
                                if let Some(picking) = picking {
                                    said(ui, picking);
                                }
                            }
                            _ => {}
                        }
                        // Tabs hold a part cut round its outside in one pass: there are none inside, and
                        // none with passes, which cut away the stock a tab would hold on to.
                        if tabbed {
                            form_tabs::group(ui, "manufacture.group_holding");
                            helped(ui, "manufacture.help_contour_tabs", |ui| {
                                ui_kit::row(ui, tr("manufacture.contour_tabs"), |ui| ui_kit::whole_number_field(ui, &mut self.tabs, 0..=1000, ""))
                            });
                        }
                        if self.tabs > 0 && tabbed {
                            self.typed_tab_width |= helped(ui, "manufacture.help_contour_tab_width", |ui| {
                                let label = tr("manufacture.contour_tab_width");
                                ui_kit::row(ui, label, |ui| ui_kit::length_field(ui, &mut self.tab_width, units, decimals))
                            })
                            .changed();
                            self.typed_tab_height |= helped(ui, "manufacture.help_contour_tab_height", |ui| {
                                let label = tr("manufacture.contour_tab_height");
                                ui_kit::row(ui, label, |ui| ui_kit::length_field(ui, &mut self.tab_height, units, decimals))
                            })
                            .changed();
                            said(ui, tr("manufacture.contour_tabs_note"));
                        }
                        if along || (edges && self.chains.iter().any(|(_, chain)| !chain.closed)) {
                            said(ui, tr("manufacture.contour_open_chains_note"));
                        } else if inside {
                            said(ui, tr("manufacture.contour_inside_note"));
                        } else {
                            said(ui, tr("manufacture.contour_note"));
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
                        form_tabs::group(ui, "manufacture.group_stepdown");
                        self.typed_stepdown |= helped(ui, "manufacture.help_stepdown", |ui| {
                            ui_kit::row(ui, tr("manufacture.face_stepdown"), |ui| ui_kit::length_field(ui, &mut self.stepdown, units, decimals))
                        })
                        .changed();
                        form_tabs::group(ui, "manufacture.group_stock_to_leave");
                        helped(ui, "manufacture.help_contour_leave", |ui| {
                            ui_kit::row(ui, tr("manufacture.contour_leave"), |ui| ui_kit::length_field(ui, &mut self.leave, units, decimals))
                        });
                        form_tabs::group(ui, "manufacture.group_cutting");
                        helped(ui, "manufacture.help_direction", |ui| {
                            let label = tr("manufacture.contour_direction");
                            ui_kit::choice_row(ui, label, "manufacture_contour_direction", &mut self.direction, &directions)
                        });
                        // Passes sideways, from the outside in to the wall: the outside's.
                        if !inside {
                            helped(ui, "manufacture.help_contour_passes", |ui| {
                                let label = tr("manufacture.contour_passes");
                                ui_kit::row(ui, label, |ui| ui_kit::whole_number_field(ui, &mut self.passes, 1..=MOST_PASSES, ""))
                            });
                        }
                        if !inside && self.passes > 1 {
                            self.typed_stepover |= helped(ui, "manufacture.help_contour_stepover", |ui| {
                                ui_kit::row(ui, tr("manufacture.face_stepover"), |ui| ui_kit::length_field(ui, &mut self.stepover, units, decimals))
                            })
                            .changed();
                            said(ui, tr("manufacture.contour_passes_note"));
                        }
                    }
                    Tab::Linking => {
                        form_tabs::group(ui, "manufacture.group_lead");
                        self.typed_lead |= helped(ui, "manufacture.help_contour_lead", |ui| {
                            ui_kit::row(ui, tr("manufacture.contour_lead"), |ui| ui_kit::length_field(ui, &mut self.lead, units, decimals))
                        })
                        .changed();
                    }
                });
                form_tabs::below(ui, |ui| {
                    if let Some(what) = &to_pick {
                        let what = super::in_units(ui, what);
                        form_tabs::to_do(ui, &mut tab, Tab::Geometry, &what);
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
                        ui_kit::text(ui, preview_note(&self.editing), ui_kit::Text::Note("manufacture_contour_preview_note"));
                    }
                    refusal(ui, self.error.as_deref().or(self.worked.trouble()));
                });
            });
        app.manufacture_workspace.form_tabs.insert(TAB_OF, tab);
        if new_tool {
            let kind = "flat_end_mill";
            super::new_tool_for(app, super::Dialog::Contour(self), kind);
            return None;
        }
        if forget {
            super::defaults::forget(app, "contour", tr("cmd.cam_op_contour"));
            self.started = super::defaults::Started::Plain;
        }
        match action {
            ui_kit::Action::Ok => self.accept(app),
            // Kept as the defaults of its kind's forms; the form stays open.
            ui_kit::Action::Apply => {
                super::defaults::save(app, "contour", "contour", tr("cmd.cam_op_contour"), &self.params());
                Some(self)
            }
            ui_kit::Action::None if !closed => Some(self),
            _ => None,
        }
    }
}
