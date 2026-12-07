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
    /// How deep it goes: its holes, or an engraving.
    Depth,
    /// That nothing holds the part once it is cut free.
    Holding,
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
        ToolKind::Turning => "a lathe's tool",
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

/// Where the cut is `depth` deep beside a wall, and that is past where anything wider than the
/// tool's cutting diameter begins.
pub(crate) fn past_reach(tool: &Tool, depth: f64) -> Option<Warning> {
    let g = tool.geometry;
    let reach = if g.shoulder_length > 0.0 { g.shoulder_length } else { g.flute_length };
    (depth > reach + 1e-9).then(|| Warning {
        about: About::Tool,
        text: format!(
            "the cut is {depth} mm deep, more than the {reach} mm tool {} reaches down a wall: above that it can rub on the part or hit it. Use a longer tool, or check it in the simulation{}",
            tool.number,
            unseen(tool)
        ),
    })
}

/// Where `tool` is none of the kinds `made` for walls, and is not as wide as its diameter all the
/// way up from its tip: what it leaves on a wall it goes along.
pub(crate) fn wall(tool: &Tool, made: &[ToolKind]) -> Option<Warning> {
    let point = tool.point_length();
    let text = if made.contains(&tool.kind) {
        return None;
    } else if tool.kind == ToolKind::Dovetail {
        format!("tool {} is widest at its tip: above that it leaves stock on the wall", tool.number)
    } else if point > RIDGE {
        format!("tool {} is as wide as its diameter only from {point:.3} mm above its tip: below that it leaves stock on the wall", tool.number)
    } else {
        return None;
    };
    Some(Warning { about: About::Tool, text })
}

/// Where `tool` goes round an opening that it clears to its middle, `out` from its path, in a cut
/// `depth` deep, and leaves a peak there.
pub(crate) fn peak(tool: &Tool, out: f64, depth: f64) -> Option<Warning> {
    let high = tool.rise(out).min(depth);
    (high > RIDGE).then(|| Warning {
        about: About::Tool,
        text: format!(
            "tool {}'s end is not flat as far out as the middle of the opening: it leaves a peak up to {high:.3} mm high there",
            tool.number
        ),
    })
}

/// Round the outside of a part, all the way down and with no tabs.
pub(crate) fn loose() -> Warning {
    Warning { about: About::Holding, text: LOOSE.into() }
}

/// What a milling cut all the way down warns (the app has its own words for it).
pub const LOOSE: &str = "nothing holds a part that is cut all the way down: leave tabs, stop above its bottom, or hold it another way";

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

/// Where `tool` goes straight down beside a wall to its finishing pass, in what is left between
/// the rings: ridges up to `high`.
pub(crate) fn plunges_to_finish(tool: &Tool, high: f64) -> Option<Warning> {
    (high > RIDGE).then(|| Warning {
        about: About::Tool,
        text: format!(
            "to its finishing pass tool {} goes straight down where ridges up to {high:.3} mm high are left: it must cut at its center. Check that it does, and that its feed down is slow enough",
            tool.number
        ),
    })
}

/// How much the width of a tool as typed may be off and still be that tool's, mm: more than three
/// places in inches are.
const AS_WIDE: f64 = 0.02;

/// What to check where rest machining with `tool` takes a tool `width` across to have cleared its
/// whole width, and goes straight down there. `before` are the tools of the setup's operations
/// before it. `None` when those as wide are all flat at their ends.
pub fn rest_warning(tool: &Tool, width: f64, before: &[&Tool]) -> Option<Warning> {
    let as_wide = before.iter().filter(|t| (t.geometry.diameter - width).abs() <= AS_WIDE);
    let text = match as_wide.map(|t| (t.point_length(), t.number)).max_by(|a, b| a.0.total_cmp(&b.0)) {
        Some((high, _)) if high <= RIDGE => return None,
        Some((high, number)) => format!(
            "rest machining takes tool {number} to have cleared its whole width, but its end is not flat: it can leave up to {high:.3} mm, which tool {} goes straight down into. It must cut at its center: check that it does, and that its feed down is slow enough",
            tool.number
        ),
        None => format!(
            "rest machining takes the {width} mm tool before it to have a flat end, and no operation before it in this setup has a tool that wide. After one with a round or pointed end tool {} goes straight down into what is left: check that end, or that tool {} cuts at its center",
            tool.number, tool.number
        ),
    };
    Some(Warning { about: About::Passes, text })
}

/// The lowest ridge that is warned of, and the least that is of going down into stock, mm.
pub(crate) const RIDGE: f64 = 1e-3;

/// How far apart straight passes are that leave ridges as high as those between passes `stepover`
/// from each other that turn by `turn` radians at most. At a corner a place between two passes is
/// at its furthest `out` from the sides of the one, and `(stepover - out) / cos(turn / 2)` from the
/// corner of the other: more than half the stepover.
pub(crate) fn apart_at_corners(stepover: f64, turn: f64) -> f64 {
    2.0 * stepover / (1.0 + (0.5 * turn).cos())
}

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

#[cfg(test)]
pub(crate) mod testing {
    use std::f64::consts::PI;

    use solidcraft_kernel_api::Vec3;

    use super::*;
    use crate::placement::Bounds;
    use crate::toolpath::{Move, Toolpath};

    pub(crate) const KINDS: [ToolKind; 14] = [
        ToolKind::FlatEndMill,
        ToolKind::BallEndMill,
        ToolKind::BullNoseEndMill,
        ToolKind::ChamferMill,
        ToolKind::Engraving,
        ToolKind::FaceMill,
        ToolKind::Drill,
        ToolKind::SpotDrill,
        ToolKind::Reamer,
        ToolKind::Tap,
        ToolKind::ThreadMill,
        ToolKind::SlotCutter,
        ToolKind::Dovetail,
        ToolKind::Lollipop,
    ];

    /// `flat` as a tool of `kind` of its size, with what the kind needs: a point of 90 degrees, a
    /// corner of a tenth of its diameter.
    pub(crate) fn of_kind(flat: &Tool, kind: ToolKind) -> Tool {
        let mut t = flat.clone();
        t.kind = kind;
        let g = &mut t.geometry;
        match kind {
            ToolKind::BallEndMill | ToolKind::Lollipop => g.corner_radius = 0.5 * g.diameter,
            ToolKind::BullNoseEndMill => g.corner_radius = 0.1 * g.diameter,
            ToolKind::ChamferMill | ToolKind::Engraving | ToolKind::SpotDrill | ToolKind::Drill | ToolKind::Dovetail => g.tip_angle = 0.5 * PI,
            ToolKind::Tap | ToolKind::ThreadMill => g.thread_pitch = 1.5,
            ToolKind::FlatEndMill | ToolKind::FaceMill | ToolKind::Reamer | ToolKind::SlotCutter | ToolKind::Turning => {}
        }
        t.validate().unwrap();
        t
    }

    /// Where each move of `path` straight down at a feed ends, and the volume `tool` removes from
    /// `stock` in it, mm³.
    pub(crate) fn straight_down(stock: Bounds, path: &Toolpath, tool: &Tool) -> Vec<(Vec3, f64)> {
        thickest_down(stock, path, tool).into_iter().map(|(at, removed, _)| (at, removed)).collect()
    }

    /// [`straight_down`], and how thick what is removed is at most, mm.
    pub(crate) fn thickest_down(stock: Bounds, path: &Toolpath, tool: &Tool) -> Vec<(Vec3, f64, f64)> {
        thickest_after(&mut Simulation::new(stock, 0.25, 0.01).unwrap(), path, tool)
    }

    /// [`thickest_down`] in what `sim` has left so far.
    pub(crate) fn thickest_after(sim: &mut Simulation, path: &Toolpath, tool: &Tool) -> Vec<(Vec3, f64, f64)> {
        let (mut at, mut found) = (path.start, Vec::new());
        for m in &path.moves {
            let to = m.end(at);
            let down = matches!(m, Move::Linear { .. }) && (at.x - to.x).hypot(at.y - to.y) < 1e-9 && to.z < at.z;
            let (before, stood) = (sim.removed, if down { sim.stock.heights.clone() } else { Vec::new() });
            sim.cut(1, &Toolpath { start: at, moves: vec![*m] }, tool).unwrap();
            if down {
                let thickest = stood.iter().zip(&sim.stock.heights).map(|(was, is)| was - is).fold(0.0, f64::max);
                found.push((to, sim.removed - before, thickest));
            }
            at = to;
        }
        found
    }
}
