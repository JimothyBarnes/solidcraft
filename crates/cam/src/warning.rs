//! What to check before a program is run, where a tool does work it is not made for or goes past
//! its flutes (decision 0052 of the CAM work). Both can be what a machinist means to do, so they
//! are said and not refused.

use crate::sim::Simulation;
use crate::tool::{Tool, ToolKind};

/// What a warning is about, so that a form can show where to look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    /// The tool, or its speed or feed.
    Tool,
    /// The setup the operation is in.
    Setup,
    /// How deep or how far apart its passes are.
    Passes,
}

/// Something to check. The operation is made and posted as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub about: About,
    pub text: String,
}

/// What a tool of this kind is called in a warning.
pub(crate) fn named(kind: ToolKind) -> &'static str {
    match kind {
        ToolKind::FlatEndMill => "a flat end mill",
        ToolKind::BallEndMill => "a ball end mill",
        ToolKind::BullNoseEndMill => "a bull nose end mill",
        ToolKind::ChamferMill => "a chamfer mill",
        ToolKind::Engraving => "an engraving tool",
        ToolKind::FaceMill => "a face mill",
        ToolKind::Drill => "a drill",
        ToolKind::SpotDrill => "a spot drill",
        ToolKind::Reamer => "a reamer",
        ToolKind::Tap => "a tap",
        ToolKind::ThreadMill => "a thread mill",
        ToolKind::SlotCutter => "a slot cutter",
        ToolKind::Dovetail => "a dovetail cutter",
        ToolKind::Lollipop => "a lollipop cutter",
    }
}

/// What to add for a tool that the simulation leaves out.
pub(crate) fn unseen(tool: &Tool) -> &'static str {
    if Simulation::cuts_with(tool).is_ok() { "" } else { ". The simulation can't show what it cuts" }
}

/// Where `tool` is none of the kinds `made` for `work` ("face"), which cuts sideways.
pub(crate) fn not_made(tool: &Tool, made: &[ToolKind], work: &str) -> Option<Warning> {
    if made.contains(&tool.kind) {
        return None;
    }
    let why = if tool.kind.is_axial() { "it is made to cut going down, and can break cutting sideways. Check" } else { "check" };
    let text = format!("tool {} is {}, not made to {work}: {why} the tool, its depth and its feed{}", tool.number, named(tool.kind), unseen(tool));
    Some(Warning { about: About::Tool, text })
}

/// Where a tap cuts sideways at the feed it taps with, as the operation gives no `feed`.
pub(crate) fn tapping_feed(tool: &Tool, feed: Option<f64>) -> Option<Warning> {
    (tool.kind == ToolKind::Tap && feed.is_none()).then(|| Warning {
        about: About::Tool,
        text: format!("tool {}'s feed is its pitch times its speed, which is for tapping: give the operation a feed", tool.number),
    })
}

/// Where each level is `depth` deep, and that is past the flutes of `tool`.
pub(crate) fn past_flutes(tool: &Tool, depth: f64) -> Option<Warning> {
    let flutes = tool.geometry.flute_length;
    (depth > flutes + 1e-9).then(|| Warning {
        about: About::Passes,
        text: format!(
            "each level is {depth} mm deep, past tool {}'s {flutes} mm of flutes: above them it does not cut, and can hit the part or break. Use a smaller stepdown, or check it in the simulation{}",
            tool.number,
            unseen(tool)
        ),
    })
}

/// Where `tool` goes straight down `depth` into stock after a tab. Whether it cuts at its center
/// is not among its numbers, so this is said of any tool.
pub(crate) fn plunges_after_tabs(tool: &Tool, depth: f64) -> Option<Warning> {
    (depth > RIDGE).then(|| Warning {
        about: About::Tool,
        text: format!(
            "after each tab tool {} goes straight down into stock, up to {depth:.3} mm: it must cut at its center. Check that it does, and that its feed down is slow enough",
            tool.number
        ),
    })
}

/// The lowest ridge that is warned of, and the least that is of going down into stock, mm.
const RIDGE: f64 = 1e-3;

/// Where `tool` leaves ridges between straight passes `apart` from each other, in a cut `depth` deep.
pub(crate) fn ridges(tool: &Tool, apart: f64, depth: f64) -> Option<Warning> {
    let high = tool.rise(0.5 * apart).min(depth);
    (high > RIDGE).then(|| Warning {
        about: About::Passes,
        text: format!(
            "tool {}'s end is not flat as far out as its passes meet: it leaves ridges up to {high:.3} mm high between them. A smaller stepover leaves lower ones",
            tool.number
        ),
    })
}
