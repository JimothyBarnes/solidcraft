//! Post-processing: a [`Toolpath`] to G-code for one controller, by one fixed writer driven by a
//! [`Post`] file (decision 0005). A post only picks options, formats numbers and fills named
//! slots in fixed lines; there is no scripting. Every program is read back with our reader and
//! compared with what was meant before it is returned, so a post can never hand out text that
//! does something else.
//!
//! Holes go out as canned cycles where the post's [`Cycles`] says the control has them and every
//! control we know reads them alike, and as plain moves otherwise (decision 0008).
//!
//! The output is never "safe to run": every program starts by saying it is unverified and must
//! be proven on the machine first (air cut, single block).

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};
use solidcraft_kernel_api::Vec3;

use crate::cycle::{self, CycleMotion, DrillCycle, G98Rule};
use crate::gcode_reader::{ReadBack, ReadSettings, read};
use crate::toolpath::{ArcDirection, ArcGeom, Coolant, Move, Plane, SpindleDirection, Toolpath, arc_radius_tolerance};
use crate::units::{LengthUnit, MAX_COORDINATE};
use crate::{Error, Result};

/// The post file format this build reads.
pub const POST_FORMAT: u32 = 1;
/// The posts built into the app, by id.
pub const BUILTIN_POSTS: &[(&str, &str)] = &[
    ("fanuc_lathe", include_str!("../posts/fanuc_lathe.json")),
    ("fanuc_mill", include_str!("../posts/fanuc_mill.json")),
    ("haas_lathe", include_str!("../posts/haas_lathe.json")),
    ("haas_mill", include_str!("../posts/haas_mill.json")),
    ("rs274", include_str!("../posts/rs274.json")),
];
/// The most short lines one arc may become when it cannot be written as an arc.
const MAX_ARC_SEGMENTS: usize = 10_000;
/// The safety text every program opens with (our own wording; each line fits 48 characters).
const SAFETY_LINES: [&str; 2] = ["UNVERIFIED OUTPUT FROM SOLIDCRAFT CAM", "PROVE OUT FIRST: AIR CUT, SINGLE BLOCK"];

/// The kind of machine a post writes for: the machines' own (decision 0076 of the CAM work).
pub use crate::machine::MachineKind;

/// Decimal places per kind of number.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Numbers {
    pub length_mm: u8,
    pub length_inch: u8,
    pub feed_mm: u8,
    pub feed_inch: u8,
    pub speed: u8,
    pub dwell: u8,
    /// Write `10.` rather than `10.000`.
    pub strip_trailing_zeros: bool,
    /// A lathe's feeds a revolution (G99, decision 0078 of the CAM work): mm and inch decimals.
    #[serde(default = "rev_mm_decimals")]
    pub feed_per_rev_mm: u8,
    #[serde(default = "rev_inch_decimals")]
    pub feed_per_rev_inch: u8,
}

fn rev_mm_decimals() -> u8 {
    3
}

fn rev_inch_decimals() -> u8 {
    4
}

/// Line numbers (`N…`) on every line but tape marks and the program number.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineNumbers {
    pub start: u32,
    pub step: u32,
}

/// How comments are written. Comments are always in parentheses.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comments {
    pub upper_case: bool,
    pub max_length: usize,
}

/// Whether modal words are written again when unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Modal {
    pub repeat_motion: bool,
    pub repeat_feed: bool,
}

/// What arcs the controller takes. Arcs are always written in centre format (I, J, K).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Arcs {
    /// The planes arcs may be written in; arcs in other planes become lines.
    pub planes: Vec<Plane>,
    /// Whether an arc may also move along its plane's normal.
    pub helical: bool,
    /// Arcs sweeping more are split into equal pieces.
    pub max_sweep_degrees: f64,
    /// Arcs with a smaller radius (mm) become lines.
    pub min_radius: f64,
    /// How far (mm) lines replacing an arc may stray from it.
    pub linearize_tolerance: f64,
}

/// Which drilling cycles the control takes as canned cycles, and how it runs them (decision
/// 0008). A hole whose cycle is off here, or that a canned cycle can't say exactly, is written as
/// plain moves with `motion`'s distances.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cycles {
    /// G81: a hole with no dwell.
    pub drill: bool,
    /// G82: a hole with a dwell at the bottom (needs the post's `dwell`).
    pub dwell: bool,
    /// G83: pecks with a full retract.
    pub peck: bool,
    /// G73: pecks with a chip-breaking back-off.
    pub chip_break: bool,
    /// G84: a hole tapped in step with the spindle. A post without it refuses a tapped hole: it
    /// can't be written as plain moves.
    #[serde(default)]
    pub tap: bool,
    /// G85: a hole fed in and fed back out, for a reamer; with the post's `dwell`, G89 for one
    /// that dwells at the bottom. A post without it writes the moves out plainly.
    #[serde(default)]
    pub ream: bool,
    /// What the control's G98 returns to.
    pub g98: G98Rule,
    /// The control's own cycle distances, used to draw and simulate holes and to write them as
    /// plain moves.
    pub motion: CycleMotion,
}

/// The fixed lines of a program. Each may use `{placeholders}`; see [`Post::from_json`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sequences {
    pub program_start: Vec<Line>,
    pub safe_start: Vec<Line>,
    pub tool_change_before: Vec<Line>,
    pub tool_change_after: Vec<Line>,
    pub operation_start: Vec<Line>,
    pub program_end: Vec<Line>,
}

/// One fixed line: written always (a post file gives it as text), or only when one of the post's
/// properties says so (`{"line": "G28 Y0.", "when": "table_home"}`; decision 0039).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged, try_from = "serde_json::Value")]
pub enum Line {
    Always(String),
    When {
        line: String,
        /// `id`: kept when the property is on (a yes/no that is yes, a number that is not zero,
        /// a text that is not empty); `!id`: when it is off; `id=value` and `id!=value`: when a
        /// choice is, or is not, that value.
        when: String,
    },
}

impl Line {
    /// The line's text, placeholders not yet filled.
    pub fn text(&self) -> &str {
        match self {
            Line::Always(text) | Line::When { line: text, .. } => text,
        }
    }
}

impl From<&str> for Line {
    fn from(text: &str) -> Line {
        Line::Always(text.to_string())
    }
}

impl TryFrom<serde_json::Value> for Line {
    type Error = String;

    fn try_from(value: serde_json::Value) -> std::result::Result<Line, String> {
        const SHAPE: &str = "a line is text, or {\"line\": text, \"when\": a property}";
        match value {
            serde_json::Value::String(text) => Ok(Line::Always(text)),
            serde_json::Value::Object(map) => {
                let (mut line, mut when) = (None, None);
                for (key, value) in map {
                    match (key.as_str(), value) {
                        ("line", serde_json::Value::String(text)) => line = Some(text),
                        ("when", serde_json::Value::String(text)) => when = Some(text),
                        (other, _) => return Err(format!("{SHAPE}; '{other}' is not one of them, or is not text")),
                    }
                }
                match (line, when) {
                    (Some(line), Some(when)) => Ok(Line::When { line, when }),
                    _ => Err(format!("{SHAPE}; it needs both")),
                }
            }
            _ => Err(SHAPE.into()),
        }
    }
}

/// The most properties a post may offer.
pub const MAX_POST_PROPERTIES: usize = 50;
/// The most choices one property may offer.
const MAX_PROPERTY_CHOICES: usize = 50;
/// The longest text a text property may hold, in characters.
pub const MAX_PROPERTY_TEXT: usize = 100;
/// The largest number a number property may hold, either way.
const MAX_PROPERTY_NUMBER: f64 = 1e6;

/// What kind of value a property holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PropertyKind {
    /// Yes or no: only for a line's `when`.
    Bool,
    /// A number between `min` and `max`, written with `decimals` places.
    Number,
    /// One of `choices`: its `value` is written, its `label` shown.
    Choice,
    /// Text for a comment: written only inside one, cleaned as comments are.
    Text,
}

/// One of a choice property's values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropertyChoice {
    /// What the post's lines get: `M8`, `G28 Y0.`.
    pub value: String,
    /// What Post Process shows.
    pub label: String,
}

/// A choice a post offers whoever posts with it (decision 0039): set in Post Process, given to
/// `cam.post` as `properties`, and used by the post's lines by name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Property {
    /// How the post's lines name it: `{id}` and `"when": "id"`.
    pub id: String,
    /// What Post Process shows.
    pub label: String,
    pub kind: PropertyKind,
    /// The value when none is given.
    pub default: serde_json::Value,
    /// A choice's values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<PropertyChoice>,
    /// A number's least and greatest values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// A number's decimal places, 0 to 4 (default 0: written as a whole number).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u8>,
    /// More words on what it does, for whoever posts.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}

/// A property's value as the post's lines use it.
#[derive(Clone, Debug, PartialEq)]
enum Setting {
    Flag(bool),
    /// As written, and whether it is not zero.
    Number(String, bool),
    Choice(String),
    /// Cleaned for a comment.
    Text(String),
}

impl Property {
    fn check(&self) -> std::result::Result<(), String> {
        let id = &self.id;
        let mut chars = self.id.chars();
        if self.id.len() > 32
            || !chars.next().is_some_and(|c| c.is_ascii_lowercase())
            || !chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            return Err(format!("property '{id}': an id is 1 to 32 of a-z, 0-9 and _, starting with a letter"));
        }
        if PLACEHOLDERS.contains(&id.as_str()) {
            return Err(format!("property '{id}': the post's own placeholder has that name"));
        }
        let shown = |text: &str| !text.trim().is_empty() && text.chars().count() <= 100 && !text.chars().any(char::is_control);
        if !shown(&self.label) || self.description.chars().count() > 2000 {
            return Err(format!("property '{id}': a label is 1 to 100 characters, a description at most 2000"));
        }
        let number_parts = self.min.is_some() || self.max.is_some() || self.decimals.is_some();
        match self.kind {
            PropertyKind::Bool | PropertyKind::Text if number_parts || !self.choices.is_empty() => {
                return Err(format!("property '{id}': min, max, decimals and choices are for numbers and choices"));
            }
            PropertyKind::Number => {
                let (Some(min), Some(max)) = (self.min, self.max) else {
                    return Err(format!("property '{id}': a number needs min and max"));
                };
                if !(min.abs() <= MAX_PROPERTY_NUMBER && max.abs() <= MAX_PROPERTY_NUMBER && min <= max) {
                    return Err(format!("property '{id}': min and max between -{MAX_PROPERTY_NUMBER} and {MAX_PROPERTY_NUMBER}, min not above max"));
                }
                if self.decimals.unwrap_or(0) > 4 || !self.choices.is_empty() {
                    return Err(format!("property '{id}': a number has 0 to 4 decimals and no choices"));
                }
            }
            PropertyKind::Choice => {
                if number_parts || self.choices.is_empty() || self.choices.len() > MAX_PROPERTY_CHOICES {
                    return Err(format!("property '{id}': a choice has 1 to {MAX_PROPERTY_CHOICES} choices and no min, max or decimals"));
                }
                let mut values = BTreeSet::new();
                for choice in &self.choices {
                    let v = &choice.value;
                    if v.trim().is_empty() || v.len() > 64 || !v.chars().all(|c| c == ' ' || (c.is_ascii_graphic() && !"(){}%;".contains(c))) {
                        return Err(format!("property '{id}': choice '{v}': a value is 1 to 64 of printable ASCII without ( ) {{ }} % ;"));
                    }
                    if !shown(&choice.label) || !values.insert(v.as_str()) {
                        return Err(format!("property '{id}': choice '{v}': each has its own value and a label of 1 to 100 characters"));
                    }
                }
            }
            PropertyKind::Bool | PropertyKind::Text => {}
        }
        self.setting(&self.default, &Comments { upper_case: false, max_length: 256 })
            .map(|_| ())
            .map_err(|e| format!("property '{id}': default: {e}"))
    }

    /// The values worth checking the post's lines with: every value a yes/no or a choice can
    /// have, a number's least and greatest.
    fn values(&self) -> Vec<serde_json::Value> {
        match self.kind {
            PropertyKind::Bool => vec![true.into(), false.into()],
            PropertyKind::Number => [self.min, self.max].into_iter().flatten().map(serde_json::Value::from).collect(),
            PropertyKind::Choice => self.choices.iter().map(|c| serde_json::Value::from(c.value.as_str())).collect(),
            PropertyKind::Text => vec!["TEXT".into()],
        }
    }

    fn setting(&self, value: &serde_json::Value, comments: &Comments) -> std::result::Result<Setting, String> {
        match self.kind {
            PropertyKind::Bool => value.as_bool().map(Setting::Flag).ok_or_else(|| "yes or no (true or false)".into()),
            PropertyKind::Number => {
                let (min, max) = (self.min.unwrap_or(0.0), self.max.unwrap_or(0.0));
                let v = value.as_f64().filter(|v| (min..=max).contains(v)).ok_or_else(|| format!("a number from {min} to {max}"))?;
                let decimals = self.decimals.unwrap_or(0);
                let text = if decimals == 0 { format!("{}", v.round()) } else { format_decimal(v, decimals, false) };
                let text = if text == "-0" { "0".to_string() } else { text };
                let nonzero = text.parse::<f64>().is_ok_and(|v| v != 0.0);
                Ok(Setting::Number(text, nonzero))
            }
            PropertyKind::Choice => {
                let v = value.as_str().filter(|v| self.choices.iter().any(|c| c.value == *v));
                let values = self.choices.iter().map(|c| c.value.as_str()).collect::<Vec<_>>().join(", ");
                v.map(|v| Setting::Choice(v.to_string())).ok_or_else(|| format!("one of {values}"))
            }
            PropertyKind::Text => {
                let v = value
                    .as_str()
                    .filter(|v| v.chars().count() <= MAX_PROPERTY_TEXT)
                    .ok_or_else(|| format!("text of at most {MAX_PROPERTY_TEXT} characters"))?;
                Ok(Setting::Text(clean_comment(v, comments)))
            }
        }
    }
}

/// A post: everything controller-specific about writing G-code, as data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Post {
    pub format: u32,
    pub id: String,
    pub name: String,
    pub description: String,
    /// Who made the post: a machine maker, a shop, SolidCraft (decision 0039).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub vendor: String,
    /// Which version of it this is, as its maker numbers them.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub version: String,
    /// The choices it offers whoever posts with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<Property>,
    pub machine_kind: MachineKind,
    pub numbers: Numbers,
    pub line_numbers: Option<LineNumbers>,
    pub comments: Comments,
    pub modal: Modal,
    pub arcs: Arcs,
    /// Digits of the `{program_number}`, zero-padded; `None` when the post has no program number.
    pub program_number_digits: Option<u8>,
    /// Whether dwells are written (`G4 P<seconds>`, always with all `numbers.dwell` decimals, so a
    /// control that reads a P without a fraction as milliseconds still reads seconds); otherwise a
    /// dwell is refused.
    pub dwell: bool,
    /// Drilling cycles. A post file without them writes every hole as plain moves.
    #[serde(default)]
    pub cycles: Cycles,
    /// Words put before the first move after a tool change (e.g. `G43 H{tool}`).
    pub tool_length_offset: Option<String>,
    /// Whether the first move after a tool change goes to its X and Y first and only then down
    /// to its Z, on a line of its own with the length offset's words: for a post whose tool
    /// change leaves the tool at machine home, far above the work, where one move in all three
    /// axes comes down on its way across (whatever stands beside the work is in its way).
    #[serde(default)]
    pub xy_before_z: bool,
    /// The word for an optional stop (`M1`), written on a line of its own before every tool
    /// change but the program's first when the program asks for it ([`ProgramContext`]): with
    /// the control's optional stop switched on the machine waits there, the tool at home and
    /// the spindle stopped, for whoever runs it to look at the cut. `None` for a post that
    /// writes none; a post file from before this has none.
    #[serde(default)]
    pub optional_stop: Option<String>,
    pub sequences: Sequences,
}

/// A tool as a program names it in its comments (decision 0029 of the CAM work).
#[derive(Clone, Debug, PartialEq)]
pub struct ProgramTool {
    pub number: u32,
    /// The tool's name, as whoever keeps the tools calls it.
    pub name: String,
    /// The diameter it cuts, mm.
    pub diameter: f64,
}

/// What a program is for, beyond its moves.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgramContext {
    pub program_number: u32,
    pub program_name: String,
    /// The units the program is written in.
    pub units: LengthUnit,
    /// The work offset, 1 to 6 for G54 to G59.
    pub work_offset: u8,
    /// Whether the post's optional stop is written before tool changes, where it has one.
    pub optional_stop: bool,
    /// What the program says along the way, as `(index, text)`: `text` as a comment on a line of
    /// its own before the lines that move `index` of the toolpath writes (an operation's name,
    /// where the operation starts). Before a tool change it goes right before the tool's own
    /// line, after the lines that take the last tool home. An index past the last move says
    /// nothing, and neither does a text with nothing a comment can hold.
    pub comments: Vec<(usize, String)>,
    /// What the tools are. Each one the toolpath changes to is listed at the program's start,
    /// in the order they are first taken, and named on the line that changes to it; a tool that
    /// is not here is changed to without a word.
    pub tools: Vec<ProgramTool>,
    /// Where operations start, as `(index, place)`, in order: from move `index` of the toolpath on,
    /// the number of the tool at `place` in `tools` means that one. It tells apart tools that share
    /// a number (decision 0050 of the CAM work). Where it does not, such a number names none
    /// of them: never the first.
    pub cuts_with: Vec<(usize, usize)>,
    /// Values for the post's properties, by id; a property not here has its default.
    pub properties: BTreeMap<String, serde_json::Value>,
}

impl Default for ProgramContext {
    fn default() -> Self {
        Self {
            program_number: 1,
            program_name: "PROGRAM".into(),
            units: LengthUnit::Millimetre,
            work_offset: 1,
            optional_stop: true,
            comments: Vec::new(),
            tools: Vec::new(),
            cuts_with: Vec::new(),
            properties: BTreeMap::new(),
        }
    }
}

/// A written program and what reading it back found.
#[derive(Clone, Debug, PartialEq)]
pub struct Posted {
    pub text: String,
    /// The moves the text was written to make, after arcs were split or turned into lines and
    /// holes the post can't write as canned cycles into plain moves.
    pub written: Toolpath,
    /// The program read back with our reader; it matched `written` within [`Posted::tolerance`].
    pub read_back: ReadBack,
    /// The largest position difference accepted, in mm (half the output resolution).
    pub tolerance: f64,
    /// Things worth knowing (an arc written as lines, a move too short to write).
    pub notes: Vec<String>,
    /// For each move of the toolpath posted, the last line of the text it was written on (counted
    /// from 1), where it wrote any: what was written before the move itself (the end of a canned
    /// cycle, a comment, a tool change) comes first, and the move last. A finding is shown at its
    /// line by this (decision 0068 of the CAM work).
    pub move_lines: Vec<Option<usize>>,
}

/// How many more decimals a tap's feed is written with than other feeds.
const TAP_FEED_DECIMALS: u8 = 2;
/// How far the pitch a tap's feed and spindle speed say, as written, may be from its own, as a
/// share of it.
const TAP_PITCH_SLOP: f64 = 1e-4;

const PLACEHOLDERS: &[&str] = &["program_number", "program_name", "units_code", "work_offset", "tool"];

impl Post {
    /// The built-in post `id`.
    pub fn builtin(id: &str) -> Result<Post> {
        let (_, json) = BUILTIN_POSTS.iter().find(|(name, _)| *name == id).ok_or_else(|| Error::BadPost(format!("no built-in post '{id}'")))?;
        Post::from_json(json)
    }

    /// Reads and checks a post file. Placeholders are `{program_number}`, `{program_name}`,
    /// `{units_code}` (G20/G21), `{work_offset}` (G54…G59), `{tool}` (only in the tool-change
    /// lines and the tool length offset) and the id of each of the post's properties (a text one
    /// only inside a comment; a yes/no one only in a line's `when`). Every fixed line must read
    /// without making a move, whatever the properties are set to.
    pub fn from_json(json: &str) -> Result<Post> {
        let post: Post = serde_json::from_str(json).map_err(|e| Error::BadPost(e.to_string()))?;
        post.check()?;
        Ok(post)
    }

    fn check(&self) -> Result<()> {
        let bad = |m: String| Err(Error::BadPost(format!("{}: {m}", self.id)));
        if self.format != POST_FORMAT {
            return bad(format!("format {} (this build reads {POST_FORMAT})", self.format));
        }
        // A lathe's post (decision 0078 of the CAM work): arcs in G18 only, no drilling cycles yet, and its T word takes the
        // tool's offset, so no length offset words.
        if self.machine_kind == MachineKind::Lathe {
            let c = &self.cycles;
            if self.arcs.planes.iter().any(|p| *p != Plane::Zx) || c.drill || c.dwell || c.peck || c.chip_break || c.tap || c.ream {
                return bad("a lathe's post takes arcs in the zx plane only, and no drilling cycles yet".into());
            }
            if self.tool_length_offset.is_some() {
                return bad("a lathe's post has no tool_length_offset: its T word takes the tool's offset".into());
            }
        }
        if self.id.is_empty() || self.id.len() > 64 || !self.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
            return bad("id must be 1 to 64 of a-z, 0-9 and _".into());
        }
        if self.name.chars().count() > 100 || self.description.chars().count() > 2000 {
            return bad("name or description too long".into());
        }
        if self.vendor.chars().count() > 100
            || self.version.chars().count() > 32
            || format!("{}{}", self.vendor, self.version).chars().any(char::is_control)
        {
            return bad("vendor (at most 100 characters) or version (at most 32) too long, or not one line".into());
        }
        if self.properties.len() > MAX_POST_PROPERTIES {
            return bad(format!("at most {MAX_POST_PROPERTIES} properties"));
        }
        let mut ids = BTreeSet::new();
        for property in &self.properties {
            property.check().or_else(bad)?;
            if !ids.insert(property.id.as_str()) {
                return bad(format!("property '{}' is there twice", property.id));
            }
        }
        let n = self.numbers;
        if !(1..=6).contains(&n.length_mm) || !(1..=6).contains(&n.length_inch) || n.feed_mm > 4 || n.feed_inch > 4 || n.speed > 3 || n.dwell > 3 {
            return bad("decimals out of range (lengths 1-6, feeds 0-4, speed and dwell 0-3)".into());
        }
        if !(2..=6).contains(&n.feed_per_rev_mm) || !(3..=6).contains(&n.feed_per_rev_inch) {
            return bad("decimals of feeds a revolution out of range (mm 2-6, inch 3-6)".into());
        }
        if let Some(l) = self.line_numbers
            && (l.start > 99_999 || !(1..=1000).contains(&l.step))
        {
            return bad("line numbers start at 0-99999 with a step of 1-1000".into());
        }
        if !(48..=256).contains(&self.comments.max_length) {
            return bad("comments.max_length must be 48 to 256".into());
        }
        let a = &self.arcs;
        if !(1.0..=360.0).contains(&a.max_sweep_degrees) || !(0.0..=1000.0).contains(&a.min_radius) || !(1e-4..=1.0).contains(&a.linearize_tolerance)
        {
            return bad("arcs: max_sweep_degrees 1-360, min_radius 0-1000 mm, linearize_tolerance 0.0001-1 mm".into());
        }
        if self.dwell && n.dwell == 0 {
            return bad("a post that writes dwells needs numbers.dwell of 1 to 3 (a P without a fraction is milliseconds on some controls)".into());
        }
        if let Some(d) = self.program_number_digits
            && !(1..=8).contains(&d)
        {
            return bad("program_number_digits must be 1 to 8".into());
        }
        if let Err(e) = self.cycles.motion.check() {
            return bad(format!("cycles.motion: {e}"));
        }
        if self.cycles.dwell && !self.dwell {
            return bad("cycles.dwell needs dwell: G82's P is written as a dwell's is".into());
        }
        if !self.optional_stop.as_deref().is_none_or(|word| matches!(word, "M1" | "M01")) {
            return bad("optional_stop must be M1 or M01, the optional program stop".into());
        }
        if self.xy_before_z && !self.sequences.tool_change_before.iter().any(|line| line.text().contains("G28") || line.text().contains("G53")) {
            return bad(
                "xy_before_z needs tool_change_before to take the tool to machine home (G28 or G53): only from there is Z left for a line of its own"
                    .into(),
            );
        }
        let s = &self.sequences;
        let groups: [(&str, &[Line], bool); 6] = [
            ("program_start", &s.program_start, false),
            ("safe_start", &s.safe_start, false),
            ("tool_change_before", &s.tool_change_before, true),
            ("tool_change_after", &s.tool_change_after, true),
            ("operation_start", &s.operation_start, false),
            ("program_end", &s.program_end, false),
        ];
        let tlo = self.tool_length_offset.iter().map(|line| Line::from(line.as_str())).collect::<Vec<_>>();
        let groups = groups.into_iter().chain([("tool_length_offset", tlo.as_slice(), true)]);
        for (name, lines, _) in groups.clone() {
            if lines.len() > 50 {
                return bad(format!("{name}: at most 50 lines"));
            }
            if let Some(line) = lines.iter().find(|line| line.text().chars().count() > 200) {
                return bad(format!("{name}: a line longer than 200 characters: {}", line.text().chars().take(40).collect::<String>()));
            }
            for line in lines {
                if let Line::When { when, .. } = line {
                    self.condition_check(when).map_err(|e| Error::BadPost(format!("{}: {name}: {e}", self.id)))?;
                }
            }
        }
        // The lines as every property's default writes them, then with one property at a time
        // set to each value it can take (a number at either end): a choice that makes a move is
        // refused here, not when a program is posted with it.
        let defaults = self.settings(&BTreeMap::new())?;
        let mut cases: Vec<(String, BTreeMap<String, Setting>)> = vec![(String::new(), defaults.clone())];
        for property in &self.properties {
            for value in property.values() {
                if let Ok(setting) = property.setting(&value, &self.comments)
                    && defaults.get(&property.id) != Some(&setting)
                {
                    let mut case = defaults.clone();
                    case.insert(property.id.clone(), setting);
                    cases.push((format!(" (with {} = {value})", property.id), case));
                }
            }
        }
        for (with, settings) in cases {
            let sample = Fill {
                program_number: self.program_number_digits.map(|_| "1".into()),
                program_name: "TEST".into(),
                units_code: "G21",
                work_offset: "G54".into(),
                tool: Some(1),
                settings,
            };
            let no_tool = Fill { tool: None, ..sample.clone() };
            for (name, lines, tool) in groups.clone() {
                let fill = if tool { &sample } else { &no_tool };
                let mut text = String::new();
                for line in lines {
                    let kept = keeps(line, fill).map_err(|e| Error::BadPost(format!("{}: {name}{with}: {e}", self.id)))?;
                    if kept {
                        text.push_str(&render(line.text(), fill).map_err(|e| Error::BadPost(format!("{}: {name}{with}: {e}", self.id)))?);
                        text.push('\n');
                    }
                }
                let settings = ReadSettings { lathe: self.machine_kind == MachineKind::Lathe, ..ReadSettings::default() };
                let r = read(&text, &settings).map_err(|e| Error::BadPost(format!("{}: {name}{with} does not read: {e}", self.id)))?;
                // Not a move, nor the first part of one: a rapid across at machine home is not
                // the toolpath's either.
                if !r.toolpath.moves.is_empty() || r.end != Vec3::default() {
                    return bad(format!("{name}{with} makes moves; fixed lines may only set modes"));
                }
            }
        }
        Ok(())
    }

    /// Whether a line's `when` names one of the post's properties in a way its kind allows.
    fn condition_check(&self, when: &str) -> std::result::Result<(), String> {
        let (id, value) = condition(when);
        let property = self.properties.iter().find(|p| p.id == id).ok_or_else(|| format!("when \"{when}\": the post has no property '{id}'"))?;
        match (property.kind, value) {
            (PropertyKind::Choice, Some(value)) if property.choices.iter().any(|c| c.value == value) => Ok(()),
            (PropertyKind::Choice, Some(value)) => Err(format!("when \"{when}\": '{value}' is not one of {id}'s choices")),
            (PropertyKind::Choice, None) => Err(format!("when \"{when}\": {id} is a choice: \"{id}=value\" or \"{id}!=value\"")),
            (_, Some(_)) => Err(format!("when \"{when}\": only a choice is compared with a value: \"{id}\" or \"!{id}\"")),
            (_, None) => Ok(()),
        }
    }

    /// The properties' values as the lines use them: `given` where it has one, the default where
    /// not. A value of the wrong kind, or for a property the post does not have, is refused.
    fn settings(&self, given: &BTreeMap<String, serde_json::Value>) -> Result<BTreeMap<String, Setting>> {
        if let Some(id) = given.keys().find(|id| !self.properties.iter().any(|p| &p.id == *id)) {
            let ids = self.properties.iter().map(|p| p.id.as_str()).collect::<Vec<_>>();
            let has = if ids.is_empty() { "none".to_string() } else { ids.join(", ") };
            return Err(Error::BadValue(format!("the {} post has no property '{id}' (it has {has})", self.id)));
        }
        self.properties
            .iter()
            .map(|p| {
                let value = given.get(&p.id).unwrap_or(&p.default);
                p.setting(value, &self.comments)
                    .map(|setting| (p.id.clone(), setting))
                    .map_err(|e| Error::BadValue(format!("{} ({}): {e}", p.label, p.id)))
            })
            .collect()
    }

    /// Writes `toolpath` as a program, reads it back and checks it against what was meant.
    pub fn write(&self, toolpath: &Toolpath, ctx: &ProgramContext) -> Result<Posted> {
        self.check()?;
        toolpath.validate()?;
        let mut w = Writer::new(self, ctx)?;
        w.program(toolpath)?;
        let text = w.lines.join("\n") + "\n";
        let written = Toolpath { start: toolpath.start, moves: std::mem::take(&mut w.written) };
        let lathe = self.machine_kind == MachineKind::Lathe;
        let read_back = read(&text, &ReadSettings { start: toolpath.start, block_delete: false, g98: self.cycles.g98, lathe })?;
        let tolerance = 0.5 * ctx.units.to_mm(10f64.powi(-i32::from(w.length_decimals)));
        compare(&written, &read_back.toolpath, tolerance, &w)?;
        Ok(Posted { text, written, read_back, tolerance, notes: std::mem::take(&mut w.notes), move_lines: std::mem::take(&mut w.move_lines) })
    }
}

/// Values for the placeholders.
#[derive(Clone)]
struct Fill {
    program_number: Option<String>,
    program_name: String,
    units_code: &'static str,
    work_offset: String,
    tool: Option<u32>,
    /// The post's properties, by id.
    settings: BTreeMap<String, Setting>,
}

/// A `when`'s property and, for a choice, the value it is compared with: `id`, `!id`,
/// `id=value`, `id!=value`. The `!` of the first and last is left for [`keeps`].
fn condition(when: &str) -> (&str, Option<&str>) {
    let when = when.trim();
    match when.split_once('=') {
        Some((id, value)) => (id.trim().trim_end_matches('!').trim(), Some(value.trim())),
        None => (when.trim_start_matches('!').trim(), None),
    }
}

/// Whether `line` is written with these properties.
fn keeps(line: &Line, fill: &Fill) -> std::result::Result<bool, String> {
    let Line::When { when, .. } = line else { return Ok(true) };
    let (id, value) = condition(when);
    let negated = when.trim().starts_with('!') || when.contains("!=");
    let on = match (fill.settings.get(id), value) {
        (Some(Setting::Flag(on)), None) => *on,
        (Some(Setting::Number(_, nonzero)), None) => *nonzero,
        (Some(Setting::Text(text)), None) => !text.is_empty(),
        (Some(Setting::Choice(chosen)), Some(value)) => chosen == value,
        (None, _) => return Err(format!("when \"{when}\": no property '{id}'")),
        _ => return Err(format!("when \"{when}\": only a choice is compared with a value, and a choice always is")),
    };
    Ok(on != negated)
}

/// `line` with its placeholders filled; an unknown or unavailable placeholder is an error.
fn render(line: &str, fill: &Fill) -> std::result::Result<String, String> {
    let mut out = String::new();
    let mut rest = line;
    // Whether the text so far has opened a comment it has not closed.
    let mut in_comment = false;
    while let Some(open) = rest.find(['{', '}']) {
        let (before, after) = rest.split_at(open);
        out.push_str(before);
        for c in before.chars() {
            match c {
                '(' => in_comment = true,
                ')' => in_comment = false,
                _ => {}
            }
        }
        if after.starts_with('}') {
            return Err("a '}' with no '{'".into());
        }
        let close = after.find('}').ok_or("a '{' with no '}'")?;
        let name = after.get(1..close).unwrap_or("");
        let value = match name {
            "program_number" => fill.program_number.clone().ok_or("{program_number} needs program_number_digits")?,
            "program_name" => fill.program_name.clone(),
            "units_code" => fill.units_code.to_string(),
            "work_offset" => fill.work_offset.clone(),
            "tool" => fill.tool.map(|t| t.to_string()).ok_or("{tool} only in tool-change lines and the tool length offset")?,
            other => match fill.settings.get(other) {
                Some(Setting::Number(text, _) | Setting::Choice(text)) => text.clone(),
                Some(Setting::Text(text)) if in_comment => text.clone(),
                Some(Setting::Text(_)) => return Err(format!("{{{other}}} is text: only inside a comment, as ({{{other}}})")),
                Some(Setting::Flag(_)) => return Err(format!("{{{other}}} is yes or no: it goes in a line's when, not in its text")),
                None => {
                    let known = PLACEHOLDERS.iter().copied().chain(fill.settings.keys().map(String::as_str)).collect::<Vec<_>>();
                    return Err(format!("unknown placeholder {{{other}}} (known: {})", known.join(", ")));
                }
            },
        };
        out.push_str(&value);
        rest = after.get(close + 1..).unwrap_or("");
    }
    out.push_str(rest);
    Ok(out)
}

/// Text safe inside a comment: printable ASCII, with a space for anything else, for a
/// parenthesis, for `%` (a program's first and last line, and nowhere between) and for `;` (the
/// end of a block on a control's screen); runs of spaces as one, none at either end, cut to
/// length. And never a message: a comment whose first printing characters are `MSG,`, spaced or
/// in small letters, is one for the operator's display (NIST IR 6556 3.3.4), so a comma that
/// follows nothing but letters loses its place to a space.
fn clean_comment(text: &str, comments: &Comments) -> String {
    let mut cleaned: String = text.chars().map(|c| if c.is_ascii_graphic() && !matches!(c, '(' | ')' | '%' | ';') { c } else { ' ' }).collect();
    if let Some(at) = cleaned.find(|c: char| !(c.is_ascii_alphabetic() || c == ' '))
        && cleaned.get(at..=at) == Some(",")
    {
        cleaned.replace_range(at..=at, " ");
    }
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned = if comments.upper_case { cleaned.to_ascii_uppercase() } else { cleaned };
    let cut: String = cleaned.chars().take(comments.max_length.saturating_sub(2)).collect();
    cut.trim_end().to_string()
}

/// `value` with `decimals` places, always with a decimal point (on Fanuc-style controls `X1`
/// may mean 0.001), `-0` written as `0`.
/// How many places a thread's lead is written to: 4 in mm, 6 in inches (1/13 in is 0.076923), more than a feed's.
fn lead_places(units: LengthUnit) -> u8 {
    if units == LengthUnit::Inch { 6 } else { 4 }
}

fn format_decimal(value: f64, decimals: u8, strip: bool) -> String {
    let mut s = format!("{:.*}", usize::from(decimals), value);
    if s.starts_with('-') && s.chars().all(|c| matches!(c, '-' | '0' | '.')) {
        s.remove(0);
    }
    if strip && s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
    }
    if !s.contains('.') {
        s.push('.');
    }
    s
}

/// A canned cycle being written: the words its holes share. A hole with the same words is one more
/// `X… Y…` line of it.
#[derive(Clone, Debug, PartialEq)]
struct CycleKey {
    /// The return mode and the cycle code (`G99 G81`).
    head: [String; 2],
    /// Z, R, Q or P, and F.
    tail: Vec<String>,
    /// For G98, the height every hole returns to.
    height: Option<String>,
}

/// The program as it is being written.
struct Writer<'a> {
    post: &'a Post,
    ctx: &'a ProgramContext,
    lines: Vec<String>,
    next_line_number: Option<u32>,
    length_decimals: u8,
    feed_decimals: u8,
    /// The last X, Y, Z written (as text and as the value a reader gets back, in mm); `None`
    /// when unknown, so the next move writes it.
    out: [Option<(String, f64)>; 3],
    /// The exact position the toolpath is at.
    at: Vec3,
    motion: Option<&'static str>,
    feed: Option<String>,
    plane: Option<Plane>,
    spindle_on: bool,
    /// The spindle speed as a reader gets it back from the last S written, rev/min.
    spindle_speed: Option<f64>,
    /// The tool whose length offset goes on the next move.
    pending_offset: Option<u32>,
    /// How many tool changes have been written.
    tool_changes: usize,
    /// What is still to be said, by the index of the move it goes before.
    comments: BTreeMap<usize, Vec<&'a str>>,
    /// The number of the tool in the spindle, and where in the context's tools the one is that
    /// the program has named for it.
    in_spindle: Option<(u32, Option<usize>)>,
    /// Whether the machine's position is known: not at the program start (the machine is
    /// wherever it was) nor after a tool change. Until it is, the next move must be a rapid,
    /// and it writes all three axes.
    position_known: bool,
    /// The canned cycle in force, if any.
    cycle: Option<CycleKey>,
    /// The post's properties as this program has them.
    settings: BTreeMap<String, Setting>,
    written: Vec<Move>,
    notes: Vec<String>,
    /// [`Posted::move_lines`], as the moves are written.
    move_lines: Vec<Option<usize>>,
    /// A lathe's post (decision 0078 of the CAM work): X written as a diameter, no Y, T with its offset, the spindle at a
    /// surface speed; and whether feeds are a revolution's (G99) as last written, `None` before G98 or G99.
    lathe: bool,
    per_rev: Option<bool>,
}

impl<'a> Writer<'a> {
    fn new(post: &'a Post, ctx: &'a ProgramContext) -> Result<Self> {
        if !(1..=6).contains(&ctx.work_offset) {
            return Err(Error::BadValue(format!("work offset {} (1 to 6 for G54 to G59)", ctx.work_offset)));
        }
        if let Some(d) = post.program_number_digits
            && ctx.program_number.to_string().len() > usize::from(d)
        {
            return Err(Error::BadValue(format!("program number {} has more than {d} digits", ctx.program_number)));
        }
        let (length_decimals, feed_decimals) = match ctx.units {
            LengthUnit::Millimetre => (post.numbers.length_mm, post.numbers.feed_mm),
            LengthUnit::Inch => (post.numbers.length_inch, post.numbers.feed_inch),
        };
        let mut comments: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
        for (index, text) in &ctx.comments {
            comments.entry(*index).or_default().push(text.as_str());
        }
        Ok(Self {
            post,
            ctx,
            lines: Vec::new(),
            next_line_number: post.line_numbers.map(|l| l.start),
            length_decimals,
            feed_decimals,
            out: [None, None, None],
            at: Vec3::default(),
            motion: None,
            feed: None,
            plane: None,
            spindle_on: false,
            spindle_speed: None,
            pending_offset: None,
            tool_changes: 0,
            comments,
            in_spindle: None,
            position_known: false,
            cycle: None,
            settings: post.settings(&ctx.properties)?,
            written: Vec::new(),
            notes: Vec::new(),
            move_lines: Vec::new(),
            lathe: post.machine_kind == MachineKind::Lathe,
            per_rev: None,
        })
    }

    fn fill(&self, tool: Option<u32>) -> Fill {
        Fill {
            program_number: self.post.program_number_digits.map(|d| format!("{:0width$}", self.ctx.program_number, width = usize::from(d))),
            program_name: self.comment_text(&self.ctx.program_name),
            units_code: if self.ctx.units == LengthUnit::Inch { "G20" } else { "G21" },
            work_offset: format!("G{}", 53 + u32::from(self.ctx.work_offset)),
            tool,
            settings: self.settings.clone(),
        }
    }

    /// Text safe inside a comment ([`clean_comment`]).
    fn comment_text(&self, text: &str) -> String {
        clean_comment(text, &self.post.comments)
    }

    /// Writes each of `comments`, cleaned already, on a line of its own. The line that moves
    /// next says how it moves, whatever the line before the comments said: an operation read
    /// from its name down starts with a line that is whole.
    /// Whether an operation starts at move `index`.
    fn starts(&self, index: usize) -> bool {
        self.ctx.cuts_with.iter().any(|(start, _)| *start == index)
    }

    fn say(&mut self, comments: &[String]) {
        for comment in comments {
            self.emit(format!("({comment})"));
        }
        if !comments.is_empty() {
            self.motion = None;
        }
    }

    /// Where in the context's tools the one is that tool `number` means at move `index`: the
    /// operation's own there, or the only one with that number. `None` for a tool the program was
    /// told nothing of, and where it could be any of several.
    fn tool_at(&self, index: usize, number: u32) -> Option<usize> {
        let tools = &self.ctx.tools;
        let own = self.ctx.cuts_with.iter().rev().find(|(start, _)| *start <= index).map(|(_, place)| *place);
        own.filter(|place| tools.get(*place).is_some_and(|t| t.number == number)).or_else(|| {
            let mut all = tools.iter().enumerate().filter(|(_, t)| t.number == number).map(|(place, _)| place);
            all.next().filter(|_| all.next().is_none())
        })
    }

    /// The name of the tool at `place` as a comment holds it, cut to `room` characters: `None` for
    /// no tool, and for a name with nothing a comment can hold.
    fn tool_name(&self, place: Option<usize>, room: usize) -> Option<String> {
        let name: String = self.comment_text(&self.ctx.tools.get(place?)?.name).chars().take(room).collect();
        let name = name.trim_end();
        (!name.is_empty()).then(|| name.to_string())
    }

    /// A tool's line in the list at the program's start: its number, its name and the diameter
    /// it cuts, in the program's units. A long name gives way: the number and the diameter are
    /// what a wrong tool is caught by.
    fn tool_line(&self, place: usize) -> Option<String> {
        let known = self.ctx.tools.get(place)?;
        let room = self.post.comments.max_length.saturating_sub(2);
        let head = format!("T{}", known.number);
        let diameter =
            if known.diameter > 0.0 && known.diameter <= MAX_COORDINATE { format!("DIA {}", self.length(known.diameter).0) } else { String::new() };
        // "T1 NAME - DIA 20.": a space, and " - " where there is a diameter.
        let taken = head.len() + 1 + if diameter.is_empty() { 0 } else { diameter.len() + 3 };
        let name = self.tool_name(Some(place), room.saturating_sub(taken)).unwrap_or_default();
        let line = match (name.is_empty(), diameter.is_empty()) {
            (false, false) => format!("{head} {name} - {diameter}"),
            (false, true) => format!("{head} {name}"),
            (true, false) => format!("{head} {diameter}"),
            (true, true) => head,
        };
        Some(line.chars().take(room).collect())
    }

    fn emit(&mut self, line: String) {
        let unnumbered = line.starts_with('%') || line.starts_with('O') || line.starts_with('o');
        match (self.next_line_number, self.post.line_numbers) {
            (Some(n), Some(l)) if !unnumbered => {
                self.lines.push(format!("N{n} {line}"));
                let next = n.saturating_add(l.step);
                self.next_line_number = Some(if next > 99_999 { l.start } else { next });
            }
            _ => self.lines.push(line),
        }
    }

    fn sequence(&mut self, lines: &[Line], tool: Option<u32>) -> Result<()> {
        let fill = self.fill(tool);
        for line in lines {
            if keeps(line, &fill).map_err(|e| Error::BadPost(format!("{}: {e}", self.post.id)))? {
                let text = render(line.text(), &fill).map_err(|e| Error::BadPost(format!("{}: {e}", self.post.id)))?;
                self.emit(text);
            }
        }
        Ok(())
    }

    fn program(&mut self, toolpath: &Toolpath) -> Result<()> {
        self.at = toolpath.start;
        let s = &self.post.sequences;
        self.sequence(&s.program_start.clone(), None)?;
        for text in SAFETY_LINES {
            let c = self.comment_text(text);
            self.emit(format!("({c})"));
        }
        // The tools the program takes, in the order it first takes them (decision 0029): at its
        // tool changes, and where an operation goes on with another tool of the same number.
        let (mut listed, mut number) = (BTreeSet::new(), None);
        for (index, m) in toolpath.moves.iter().enumerate() {
            let change = if let Move::ToolChange { tool } = *m { Some(tool) } else { None };
            number = change.or(number);
            if (change.is_some() || self.starts(index))
                && let Some(place) = number.and_then(|number| self.tool_at(index, number))
                && listed.insert(place)
                && let Some(line) = self.tool_line(place)
            {
                self.emit(format!("({line})"));
            }
        }
        self.sequence(&s.safe_start.clone(), None)?;
        self.sequence(&s.operation_start.clone(), None)?;
        self.move_lines = vec![None; toolpath.moves.len()];
        for (index, m) in toolpath.moves.iter().enumerate() {
            let before = self.lines.len();
            self.one(index, m)?;
            if self.lines.len() > before
                && let Some(line) = self.move_lines.get_mut(index)
            {
                *line = Some(self.lines.len());
            }
        }
        self.end_cycle();
        self.sequence(&self.post.sequences.program_end.clone(), None)?;
        Ok(())
    }

    /// A length as written and as read back (mm).
    fn length(&self, mm: f64) -> (String, f64) {
        let text = format_decimal(self.ctx.units.from_mm(mm), self.length_decimals, self.post.numbers.strip_trailing_zeros);
        let back = text.parse::<f64>().map(|v| self.ctx.units.to_mm(v)).unwrap_or(f64::NAN);
        (text, back)
    }

    /// The length of axis `k` (0 X, 1 Y, 2 Z) as written and as read back (mm): a lathe's X written as a diameter.
    fn axis_length(&self, k: usize, mm: f64) -> (String, f64) {
        if self.lathe && k == 0 {
            let (text, back) = self.length(2.0 * mm);
            (text, 0.5 * back)
        } else {
            self.length(mm)
        }
    }

    /// The decimals of a feed: a lathe's feed a revolution has its own.
    fn feed_places(&self) -> u8 {
        match (self.per_rev, self.ctx.units) {
            (Some(true), LengthUnit::Millimetre) => self.post.numbers.feed_per_rev_mm,
            (Some(true), LengthUnit::Inch) => self.post.numbers.feed_per_rev_inch,
            _ => self.feed_decimals,
        }
    }

    fn feed_word(&mut self, feed: f64) -> Option<String> {
        let text = format_decimal(self.ctx.units.from_mm(feed), self.feed_places(), self.post.numbers.strip_trailing_zeros);
        if self.post.modal.repeat_feed || self.feed.as_deref() != Some(text.as_str()) {
            self.feed = Some(text.clone());
            Some(format!("F{text}"))
        } else {
            None
        }
    }

    fn motion_word(&mut self, code: &'static str) -> Option<String> {
        if self.post.modal.repeat_motion || self.motion != Some(code) {
            self.motion = Some(code);
            Some(code.to_string())
        } else {
            None
        }
    }

    /// Axis words for `to`: changed axes only, or all of them (`all`). Returns the words and
    /// whether any was needed.
    fn axis_words(&mut self, to: Vec3, all: bool) -> Vec<String> {
        let mut words = Vec::new();
        for (k, (letter, v)) in [('X', to.x), ('Y', to.y), ('Z', to.z)].into_iter().enumerate() {
            // A lathe has no Y: its toolpaths lie in Y 0 (checked before the move is written).
            if self.lathe && k == 1 {
                continue;
            }
            let (text, back) = self.axis_length(k, v);
            let Some(slot) = self.out.get_mut(k) else { continue };
            if all || slot.as_ref().map(|(t, _)| t != &text).unwrap_or(true) {
                words.push(format!("{letter}{text}"));
                *slot = Some((text, back));
            }
        }
        words
    }

    fn one(&mut self, index: usize, m: &Move) -> Result<()> {
        let bad = |reason: String| Error::BadMove { index, reason };
        let first_after_change = !self.position_known;
        if self.lathe {
            let off = |p: Vec3| p.y.abs() > 1e-9;
            let ys = match *m {
                Move::Rapid { to } | Move::Linear { to, .. } | Move::Thread { to, .. } => off(to),
                Move::Arc { to, center, plane, .. } => off(to) || off(center) || plane != Plane::Zx,
                // A hole first after a tool change is refused below as every post refuses it.
                Move::Drill { .. } if !first_after_change => return Err(bad("drilling on a lathe's axis is not written yet".into())),
                _ => false,
            };
            if ys || off(self.at) {
                return Err(bad("a lathe's toolpath lies in the XZ plane through the spindle's axis: Y must be 0".into()));
            }
        }
        // What is said before this move, as a comment holds it: never in the middle of a
        // canned cycle, so one is ended for it. A text with nothing to say ends nothing.
        let mut said: Vec<String> = self
            .comments
            .remove(&index)
            .unwrap_or_default()
            .into_iter()
            .map(|text| self.comment_text(text))
            .filter(|text| !text.is_empty())
            .collect();
        // An operation that goes on with another tool of the number in the spindle has no change
        // to it to be named at.
        if !matches!(m, Move::ToolChange { .. })
            && self.starts(index)
            && let Some((number, named)) = self.in_spindle
            && let Some(place) = self.tool_at(index, number).filter(|place| Some(*place) != named)
        {
            said.extend(self.tool_line(place));
            self.in_spindle = Some((number, Some(place)));
        }
        if !said.is_empty() || !matches!(m, Move::Drill { .. }) {
            self.end_cycle();
        }
        // Before the lines the move writes; a tool change says it later, before its own line.
        if !matches!(m, Move::ToolChange { .. }) {
            self.say(&said);
        }
        match *m {
            Move::Rapid { to } => {
                // A tool change came before this move: the tool is where that left it.
                let changed = self.pending_offset.is_some();
                let mut offset: Vec<String> = Vec::new();
                if let Some(tool) = self.pending_offset.take()
                    && let Some(tlo) = self.post.tool_length_offset.clone()
                {
                    offset.push(render(&tlo, &self.fill(Some(tool))).map_err(|e| Error::BadPost(format!("{}: {e}", self.post.id)))?);
                }
                let axes = self.axis_words(to, first_after_change);
                if axes.is_empty() {
                    self.notes.push(format!("move {index}: a rapid too short to write was left out"));
                    self.at = to;
                    return Ok(());
                }
                if first_after_change {
                    self.motion = None;
                }
                // From machine home: across first, at the height the tool change left the tool,
                // then down with the length offset. One move, on two lines.
                let (across, down): (Vec<String>, Vec<String>) =
                    if changed && self.post.xy_before_z { axes.into_iter().partition(|word| !word.starts_with('Z')) } else { (axes, Vec::new()) };
                if !across.is_empty() && !down.is_empty() {
                    let mut first: Vec<String> = self.motion_word("G0").into_iter().collect();
                    first.extend(across);
                    self.emit(first.join(" "));
                    offset.extend(self.motion_word("G0"));
                    offset.extend(down);
                    self.emit(offset.join(" "));
                } else {
                    offset.extend(self.motion_word("G0"));
                    offset.extend(across);
                    offset.extend(down);
                    self.emit(offset.join(" "));
                }
                self.written.push(Move::Rapid { to });
                self.at = to;
                self.position_known = true;
            }
            _ if first_after_change && matches!(m, Move::Linear { .. } | Move::Arc { .. } | Move::Drill { .. } | Move::Thread { .. }) => {
                return Err(bad("the first move of a program or after a tool change must be a rapid".into()));
            }
            Move::Linear { to, feed } => self.linear(index, to, feed),
            Move::Thread { to, lead } => self.thread(index, to, lead)?,
            Move::Arc { to, center, plane, direction, feed } => self.arc(index, to, center, plane, direction, feed)?,
            Move::Drill { to, r, retract, cycle, feed } => self.drill(index, to, r, retract, cycle, feed)?,
            Move::Dwell { seconds } => {
                if !self.post.dwell {
                    return Err(bad(format!("the {} post has no verified dwell format yet", self.post.id)));
                }
                // Never stripped: `P1.` could read as milliseconds on some controls; `P1.000` cannot.
                self.emit(format!("G4 P{}", format_decimal(seconds, self.post.numbers.dwell, false)));
                self.written.push(*m);
            }
            Move::ToolChange { tool } => {
                if self.spindle_on {
                    return Err(bad("stop the spindle before a tool change".into()));
                }
                self.sequence(&self.post.sequences.tool_change_before.clone(), Some(tool))?;
                // An optional stop where the last tool has finished and the tool is out of the
                // way: not before the program's first tool, which nothing has cut before.
                if self.tool_changes > 0
                    && self.ctx.optional_stop
                    && let Some(word) = self.post.optional_stop.clone()
                {
                    self.emit(word);
                }
                self.tool_changes += 1;
                // The operation that starts with this tool, then the tool by its name, where
                // whoever runs the program in single block reads them (decision 0029).
                self.say(&said);
                // A long name is cut: the line is no longer than a comment alone may be. A lathe's turret takes the tool's
                // station and its offset, the same number, in one word (`research/gcode-lathe.md` §5).
                if self.lathe && tool > 99 {
                    return Err(bad(format!("tool {tool}: a lathe's T word holds a station of 1 to 99")));
                }
                let line = if self.lathe { format!("T{tool:02}{tool:02}") } else { format!("T{tool} M6") };
                let room = self.post.comments.max_length.saturating_sub(line.len() + 3);
                let place = self.tool_at(index, tool);
                self.in_spindle = Some((tool, place));
                match self.tool_name(place, room) {
                    Some(name) => self.emit(format!("{line} ({name})")),
                    None => self.emit(line),
                }
                self.sequence(&self.post.sequences.tool_change_after.clone(), Some(tool))?;
                self.out = [None, None, None];
                self.pending_offset = Some(tool);
                self.position_known = false;
                self.written.push(*m);
            }
            Move::Spindle { rpm, direction } => {
                let s = format_decimal(rpm, self.post.numbers.speed, true);
                let s = s.strip_suffix('.').unwrap_or(&s).to_string();
                let code = if direction == SpindleDirection::Clockwise { "M3" } else { "M4" };
                // A lathe says the speed is an rpm: G96 may have been in force.
                self.emit(if self.lathe { format!("G97 S{s} {code}") } else { format!("S{s} {code}") });
                self.spindle_on = true;
                self.spindle_speed = s.parse().ok();
                self.written.push(*m);
            }
            // A lathe's spindle (decision 0078 of the CAM work): the top speed on a line of its own, never G50 with an axis
            // word, then the surface speed in m/min or ft/min and the spindle on (`research/gcode-lathe.md` §3, 11).
            Move::SurfaceSpeed { speed, top, direction } if self.lathe => {
                let whole = |v: f64| {
                    let s = format_decimal(v, self.post.numbers.speed, true);
                    s.strip_suffix('.').unwrap_or(&s).to_string()
                };
                let per_minute = if self.ctx.units == LengthUnit::Inch { speed / 0.3048 } else { speed };
                let code = if direction == SpindleDirection::Clockwise { "M3" } else { "M4" };
                self.emit(format!("G50 S{}", whole(top)));
                self.emit(format!("G96 S{} {code}", whole(per_minute)));
                self.spindle_on = true;
                self.spindle_speed = None;
                self.written.push(*m);
            }
            // Feeds a revolution or a minute, written where the mode changes.
            Move::FeedPerRev { on } if self.lathe => {
                if self.per_rev != Some(on) {
                    self.emit(if on { "G99" } else { "G98" }.into());
                    self.per_rev = Some(on);
                    // The next feed is said again, in the new mode.
                    self.feed = None;
                    self.written.push(*m);
                }
            }
            // A lathe's spindle and feeds: only a lathe's post writes them.
            Move::SurfaceSpeed { .. } | Move::FeedPerRev { .. } => {
                return Err(Error::BadPost(
                    "this toolpath turns on a lathe (constant surface speed, feed a revolution); this post writes programs for mills".into(),
                ));
            }
            Move::SpindleStop => {
                self.emit("M5".into());
                self.spindle_on = false;
                self.spindle_speed = None;
                self.written.push(*m);
            }
            Move::Coolant { mode } => {
                self.emit(
                    match mode {
                        Coolant::Off => "M9",
                        Coolant::Flood => "M8",
                        Coolant::Mist => "M7",
                    }
                    .into(),
                );
                self.written.push(*m);
            }
        }
        Ok(())
    }

    /// Ends the canned cycle in force, if any.
    fn end_cycle(&mut self) {
        if self.cycle.take().is_some() {
            self.emit("G80".into());
            self.motion = None;
        }
    }

    /// The canned cycle words for a hole from `from`, or why it can't be one. G98 is used only when
    /// the hole returns to the height it started at: every control we know reads that alike.
    fn cycle_key(&self, from: Vec3, to: Vec3, r: f64, retract: f64, cycle: DrillCycle, feed: f64) -> std::result::Result<CycleKey, String> {
        let c = &self.post.cycles;
        let (code, on) = match cycle {
            DrillCycle::Drill { dwell } if dwell > 0.0 => ("G82", c.dwell),
            DrillCycle::Drill { .. } => ("G81", c.drill),
            DrillCycle::Peck { .. } => ("G83", c.peck),
            DrillCycle::ChipBreak { .. } => ("G73", c.chip_break),
            DrillCycle::Tap { .. } => ("G84", c.tap),
            DrillCycle::Ream { dwell } if dwell > 0.0 => ("G89", c.ream && c.dwell),
            DrillCycle::Ream { .. } => ("G85", c.ream),
        };
        if !on {
            return Err(format!("the {} post does not write {code}", self.post.id));
        }
        let (z_text, z_back) = self.length(to.z);
        let (r_text, r_back) = self.length(r);
        let (retract_text, _) = self.length(retract);
        if !(r_back > z_back) {
            return Err("its R plane and bottom round to the same height".into());
        }
        let (mode, height) = if retract_text == r_text {
            ("G99", None)
        } else if self.length(from.z).0 == retract_text {
            ("G98", Some(retract_text))
        } else {
            return Err("it returns to a height that is neither its R plane nor where it started".into());
        };
        let mut tail = vec![format!("Z{z_text}"), format!("R{r_text}")];
        match cycle {
            DrillCycle::Peck { peck } | DrillCycle::ChipBreak { peck } => {
                let (q_text, q_back) = self.length(peck);
                if !(q_back > 0.0) {
                    return Err("its peck rounds to 0".into());
                }
                tail.push(format!("Q{q_text}"));
            }
            // Never stripped, as a dwell's P (see `Post::dwell`).
            DrillCycle::Drill { dwell } | DrillCycle::Ream { dwell } if dwell > 0.0 => {
                tail.push(format!("P{}", format_decimal(dwell, self.post.numbers.dwell, false)));
            }
            DrillCycle::Drill { .. } | DrillCycle::Tap { .. } | DrillCycle::Ream { .. } => {}
        }
        // A tap's feed says its pitch, with the spindle speed: two more decimals than other
        // feeds (Haas's workbook writes F32.1429 for 14 threads an inch at 450 rev/min), and
        // the two as written must still be the pitch.
        let decimals =
            if matches!(cycle, DrillCycle::Tap { .. }) { self.feed_decimals.saturating_add(TAP_FEED_DECIMALS).min(6) } else { self.feed_decimals };
        let feed_text = format_decimal(self.ctx.units.from_mm(feed), decimals, self.post.numbers.strip_trailing_zeros);
        if let DrillCycle::Tap { pitch } = cycle {
            let written = feed_text.parse::<f64>().ok().map(|f| self.ctx.units.to_mm(f)).zip(self.spindle_speed).map(|(feed, speed)| feed / speed);
            if !written.is_some_and(|written| (written - pitch).abs() <= TAP_PITCH_SLOP * pitch) {
                return Err(format!(
                    "its feed and the spindle speed as written say a pitch of {} mm, not {pitch}: give the tap a spindle speed the post writes exactly",
                    written.unwrap_or(f64::NAN)
                ));
            }
        }
        tail.push(format!("F{feed_text}"));
        Ok(CycleKey { head: [mode.to_string(), code.to_string()], tail, height })
    }

    /// One hole: one line of a canned cycle (starting it when its words differ from the one in
    /// force), or plain moves.
    fn drill(&mut self, index: usize, to: Vec3, r: f64, retract: f64, cycle: DrillCycle, feed: f64) -> Result<()> {
        let from = self.at;
        let key = match self.cycle_key(from, to, r, retract, cycle, feed) {
            Ok(key) => key,
            // A tapped hole is cut in step with the spindle, which plain moves can't say.
            Err(why) if matches!(cycle, DrillCycle::Tap { .. }) => {
                return Err(Error::BadMove {
                    index,
                    reason: format!("a tapped hole can't be written as plain moves, and not as a cycle because {why}"),
                });
            }
            Err(why) => {
                self.end_cycle();
                self.notes.push(format!("move {index}: hole written as plain moves because {why}"));
                let mut moves = Vec::new();
                cycle::expand(from, to, r, retract, cycle, feed, &self.post.cycles.motion, &mut moves);
                for m in &moves {
                    self.one(index, m)?;
                }
                return Ok(());
            }
        };
        // X and Y on every line, so a hole right above the last still drills.
        let (x_text, x_back) = self.length(to.x);
        let (y_text, y_back) = self.length(to.y);
        let xy = [format!("X{x_text}"), format!("Y{y_text}")];
        if self.cycle.as_ref() == Some(&key) {
            self.emit(xy.join(" "));
        } else {
            self.end_cycle();
            let line: Vec<String> = key.head.iter().cloned().chain(xy).chain(key.tail.iter().cloned()).collect();
            self.emit(line.join(" "));
            self.feed = key.tail.last().and_then(|f| f.strip_prefix('F')).map(str::to_string);
            self.motion = None;
            self.cycle = Some(key);
        }
        // The control's Z after a hole is its retract height, not the Z word.
        self.out = [Some((x_text, x_back)), Some((y_text, y_back)), None];
        self.written.push(Move::Drill { to, r, retract, cycle, feed });
        self.at = Vec3 { x: to.x, y: to.y, z: retract };
        Ok(())
    }

    fn linear(&mut self, index: usize, to: Vec3, feed: f64) {
        let axes = self.axis_words(to, false);
        if axes.is_empty() {
            self.notes.push(format!("move {index}: a cut too short to write was left out"));
            self.at = to;
            return;
        }
        let mut words: Vec<String> = self.motion_word("G1").into_iter().collect();
        words.extend(axes);
        words.extend(self.feed_word(feed));
        self.emit(words.join(" "));
        self.written.push(Move::Linear { to, feed });
        self.at = to;
    }

    /// A threading pass on a lathe (decision 0082 of the CAM work): G32 to `to` with F the lead, under feeds a revolution and
    /// a constant spindle speed; the lead to more places than a feed, as a thread's lead must be exact.
    fn thread(&mut self, index: usize, to: Vec3, lead: f64) -> Result<()> {
        let bad = |reason: &str| Err(Error::BadMove { index, reason: reason.to_string() });
        if !self.lathe {
            return bad("a threading pass (G32) is a lathe's: a mill's post does not write it");
        }
        if self.per_rev != Some(true) {
            return bad("a threading pass needs feeds a revolution (G99) in force: its F is the lead");
        }
        let axes = self.axis_words(to, false);
        if axes.is_empty() {
            self.notes.push(format!("move {index}: a threading pass too short to write was left out"));
            self.at = to;
            return Ok(());
        }
        let text = format_decimal(self.ctx.units.from_mm(lead), lead_places(self.ctx.units), self.post.numbers.strip_trailing_zeros);
        let mut words: Vec<String> = self.motion_word("G32").into_iter().collect();
        words.extend(axes);
        if self.post.modal.repeat_feed || self.feed.as_deref() != Some(text.as_str()) {
            words.push(format!("F{text}"));
            self.feed = Some(text);
        }
        self.emit(words.join(" "));
        self.written.push(Move::Thread { to, lead });
        self.at = to;
        Ok(())
    }

    fn arc(&mut self, index: usize, to: Vec3, center: Vec3, plane: Plane, direction: ArcDirection, feed: f64) -> Result<()> {
        let geom = ArcGeom::new(self.at, to, center, plane, direction).map_err(|reason| Error::BadMove { index, reason })?;
        let (_, _, w0) = plane.split(self.at);
        let (_, _, w1) = plane.split(to);
        let a = &self.post.arcs;
        let why_lines = if !a.planes.contains(&plane) {
            Some("its plane is not in the post's arc planes")
        } else if !a.helical && (w1 - w0).abs() > 1e-9 {
            Some("the post takes no helical arcs")
        } else if geom.radius < a.min_radius {
            Some("its radius is below the post's smallest")
        } else {
            None
        };
        if let Some(why) = why_lines {
            return self.arc_as_lines(index, &geom, feed, why);
        }
        let pieces = (geom.sweep.abs() / a.max_sweep_degrees.to_radians() - 1e-9).ceil().max(1.0);
        let pieces = pieces.min(MAX_ARC_SEGMENTS as f64) as usize;
        // Check every piece writes and reads back as the arc meant before writing any of it.
        let mut planned = Vec::with_capacity(pieces);
        let saved = self.out.clone();
        let mut start = self.at;
        for k in 1..=pieces {
            let end = if k == pieces { to } else { geom.point(k as f64 / pieces as f64) };
            let piece_sweep = geom.sweep / pieces as f64;
            match self.arc_words(start, end, center, plane, direction, piece_sweep) {
                Some(words) => planned.push((end, words)),
                None => {
                    self.out = saved;
                    return self.arc_as_lines(index, &geom, feed, "its rounded numbers would not read back as this arc");
                }
            }
            start = end;
        }
        if self.plane != Some(plane) {
            self.emit(
                match plane {
                    Plane::Xy => "G17",
                    Plane::Zx => "G18",
                    Plane::Yz => "G19",
                }
                .into(),
            );
            self.plane = Some(plane);
        }
        let code = if direction == ArcDirection::Clockwise { "G2" } else { "G3" };
        for (end, (axis_words, offsets)) in planned {
            let mut words: Vec<String> = self.motion_word(code).into_iter().collect();
            words.extend(axis_words);
            words.extend(offsets);
            words.extend(self.feed_word(feed));
            self.emit(words.join(" "));
            self.written.push(Move::Arc { to: end, center, plane, direction, feed });
            self.at = end;
        }
        Ok(())
    }

    /// The words of one arc piece from `start` to `end`, or `None` when its rounded numbers would
    /// break the reader's radius rule or read as a different sweep (a tiny arc whose ends round
    /// together reads as a full circle). Updates the written position only when it returns words.
    fn arc_words(
        &mut self,
        start: Vec3,
        end: Vec3,
        center: Vec3,
        plane: Plane,
        direction: ArcDirection,
        sweep: f64,
    ) -> Option<(Vec<String>, Vec<String>)> {
        // Where the reader thinks the tool is: the last value written, or (before any) the exact start.
        let back = |k: usize, exact: f64, me: &Self| me.out.get(k).and_then(|o| o.as_ref().map(|(_, b)| *b)).unwrap_or(exact);
        let start_back = Vec3 { x: back(0, start.x, self), y: back(1, start.y, self), z: back(2, start.z, self) };
        let end_back = Vec3 { x: self.axis_length(0, end.x).1, y: self.axis_length(1, end.y).1, z: self.axis_length(2, end.z).1 };
        let (su, sv, _) = plane.split(start_back);
        let (cu, cv, _) = plane.split(center);
        let (ou_text, ou_back) = self.length(cu - su);
        let (ov_text, ov_back) = self.length(cv - sv);
        let center_back = plane.join(su + ou_back, sv + ov_back, 0.0);
        // The control reads the program in its own units and holds an arc to their limit.
        let read = ArcGeom::within(start_back, end_back, center_back, plane, direction, arc_radius_tolerance(self.ctx.units)).ok()?;
        if !((read.sweep - sweep).abs() <= 1e-3 * TAU) {
            return None;
        }
        // In-plane axes are always written (a full circle has no changed axis); the normal axis when it changes.
        let (in_plane, normal): ([usize; 2], usize) = match plane {
            Plane::Xy => ([0, 1], 2),
            Plane::Zx => ([2, 0], 1),
            Plane::Yz => ([1, 2], 0),
        };
        let letters = ['X', 'Y', 'Z'];
        let ends = [end.x, end.y, end.z];
        let mut axis_words = Vec::new();
        for k in [0usize, 1, 2] {
            if self.lathe && k == 1 {
                continue;
            }
            let (text, back) = self.axis_length(k, ends.get(k).copied().unwrap_or(0.0));
            let changed = self.out.get(k).map(|o| o.as_ref().map(|(t, _)| t != &text).unwrap_or(true)).unwrap_or(true);
            if in_plane.contains(&k) || (k == normal && changed) {
                axis_words.push(format!("{}{text}", letters.get(k).copied().unwrap_or('X')));
                if let Some(slot) = self.out.get_mut(k) {
                    *slot = Some((text, back));
                }
            }
        }
        let offset_letters = match plane {
            Plane::Xy => ['I', 'J'],
            Plane::Zx => ['K', 'I'],
            Plane::Yz => ['J', 'K'],
        };
        let offsets = vec![format!("{}{ou_text}", offset_letters[0]), format!("{}{ov_text}", offset_letters[1])];
        Some((axis_words, offsets))
    }

    fn arc_as_lines(&mut self, index: usize, geom: &ArcGeom, feed: f64, why: &str) -> Result<()> {
        let tol = self.post.arcs.linearize_tolerance;
        let per = if tol >= geom.radius { std::f64::consts::FRAC_PI_2 } else { 2.0 * (1.0 - tol / geom.radius).acos() };
        let n = (geom.sweep.abs() / per).ceil().max(1.0);
        if !(n <= MAX_ARC_SEGMENTS as f64) {
            return Err(Error::BadMove { index, reason: format!("an arc that needs more than {MAX_ARC_SEGMENTS} lines ({why})") });
        }
        let n = n as usize;
        self.notes.push(format!("move {index}: arc written as {n} lines because {why}"));
        for k in 1..=n {
            self.linear(index, geom.point(k as f64 / n as f64), feed);
        }
        Ok(())
    }
}

/// Checks the read-back moves against the written ones: positions within `tol`, centres within
/// twice that, feeds and speeds within half their last digit, arcs of the same length.
fn compare(written: &Toolpath, read: &Toolpath, tol: f64, w: &Writer<'_>) -> Result<()> {
    let mismatch = |index: usize, message: String| Err(Error::PostMismatch { index, message });
    if written.moves.len() != read.moves.len() {
        return mismatch(written.moves.len().min(read.moves.len()), format!("{} moves written, {} read back", written.moves.len(), read.moves.len()));
    }
    let feed_tol = 0.5 * w.ctx.units.to_mm(10f64.powi(-i32::from(w.feed_decimals))) + 1e-9;
    let rev_places = if w.ctx.units == LengthUnit::Inch { w.post.numbers.feed_per_rev_inch } else { w.post.numbers.feed_per_rev_mm };
    let rev_tol = 0.5 * w.ctx.units.to_mm(10f64.powi(-i32::from(rev_places))) + 1e-9;
    // A surface speed is written in m/min or ft/min, to the speed's decimals.
    let per_unit = if w.ctx.units == LengthUnit::Inch { 0.3048 } else { 1.0 };
    let surface_tol = 0.5 * per_unit * 10f64.powi(-i32::from(w.post.numbers.speed)) + 1e-9;
    let mut per_rev = false;
    let speed_tol = 0.5 * 10f64.powi(-i32::from(w.post.numbers.speed)) + 1e-9;
    let dwell_tol = 0.5 * 10f64.powi(-i32::from(w.post.numbers.dwell)) + 1e-9;
    let near = |a: Vec3, b: Vec3, t: f64| (a.x - b.x).abs() <= t && (a.y - b.y).abs() <= t && (a.z - b.z).abs() <= t;
    let tol = tol + 1e-9;
    let (mut at_w, mut at_r) = (written.start, read.start);
    for (index, (a, b)) in written.moves.iter().zip(&read.moves).enumerate() {
        if let Move::FeedPerRev { on } = *a {
            per_rev = on;
        }
        let feed_tol = if per_rev { rev_tol } else { feed_tol };
        let ok = match (*a, *b) {
            (Move::Rapid { to: p }, Move::Rapid { to: q }) => near(p, q, tol),
            (Move::Linear { to: p, feed: f }, Move::Linear { to: q, feed: g }) => near(p, q, tol) && (f - g).abs() <= feed_tol,
            (
                Move::Arc { to: p, center: c, plane, direction, feed: f },
                Move::Arc { to: q, center: d, plane: plane2, direction: direction2, feed: g },
            ) => {
                let (cu, cv, _) = plane.split(c);
                let (du, dv, _) = plane.split(d);
                let read = ArcGeom::within(at_r, q, d, plane2, direction2, arc_radius_tolerance(w.ctx.units));
                let lengths = ArcGeom::new(at_w, p, c, plane, direction).ok().zip(read.ok());
                plane == plane2
                    && direction == direction2
                    && near(p, q, tol)
                    && (cu - du).abs() <= 2.0 * tol
                    && (cv - dv).abs() <= 2.0 * tol
                    && (f - g).abs() <= feed_tol
                    && lengths.is_some_and(|(x, y)| (x.length() - y.length()).abs() <= 8.0 * tol)
            }
            (Move::Dwell { seconds: s }, Move::Dwell { seconds: t }) => (s - t).abs() <= dwell_tol,
            (Move::Thread { to: p, lead: f }, Move::Thread { to: q, lead: g }) => {
                let lead_tol = 0.5 * w.ctx.units.to_mm(10f64.powi(-i32::from(lead_places(w.ctx.units)))) + 1e-9;
                near(p, q, tol) && (f - g).abs() <= lead_tol
            }
            (Move::Drill { to: p, r: r1, retract: t1, cycle: c1, feed: f }, Move::Drill { to: q, r: r2, retract: t2, cycle: c2, feed: g }) => {
                let same_cycle = match (c1, c2) {
                    (DrillCycle::Drill { dwell: a }, DrillCycle::Drill { dwell: b }) => (a - b).abs() <= dwell_tol,
                    (DrillCycle::Peck { peck: a }, DrillCycle::Peck { peck: b })
                    | (DrillCycle::ChipBreak { peck: a }, DrillCycle::ChipBreak { peck: b }) => (a - b).abs() <= tol,
                    (DrillCycle::Tap { pitch: a }, DrillCycle::Tap { pitch: b }) => (a - b).abs() <= TAP_PITCH_SLOP * a,
                    (DrillCycle::Ream { dwell: a }, DrillCycle::Ream { dwell: b }) => (a - b).abs() <= dwell_tol,
                    _ => false,
                };
                near(p, q, tol) && (r1 - r2).abs() <= tol && (t1 - t2).abs() <= tol && (f - g).abs() <= feed_tol && same_cycle
            }
            (Move::Spindle { rpm: r, direction: d }, Move::Spindle { rpm: s, direction: e }) => d == e && (r - s).abs() <= speed_tol,
            (Move::SurfaceSpeed { speed: v, top: t, direction: d }, Move::SurfaceSpeed { speed: u, top: s, direction: e }) => {
                d == e && (v - u).abs() <= surface_tol && (t - s).abs() <= speed_tol
            }
            (x, y) => x == y,
        };
        if !ok {
            return mismatch(index, format!("wrote {a:?} but it reads back as {b:?}"));
        }
        at_w = a.end(at_w);
        at_r = b.end(at_r);
    }
    Ok(())
}

#[cfg(test)]
#[path = "post_tests.rs"]
mod tests;
