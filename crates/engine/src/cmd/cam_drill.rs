//! Drill's holes (decision 0040 of the CAM work): the holes of a group at one top and one depth,
//! holes picked on the model of any size, each found among the holes the setup can drill each
//! time the toolpath is worked out and drilled from its own top to its own bottom (decision 0012's
//! rule), and points picked on the model, each drilled from its own height.
use solidcraft_cam::{DepthTo, DrillCycle, DrillOp, HoleAt, Placement, Tool, ToolKind, Warning, measure};
use solidcraft_kernel::api::{Vec2, Vec3};

use super::About;

use crate::schema::manufacture::{HoleBottom, HoleGroup};

/// How far past the part a through hole is drilled, at the drill's full diameter, mm.
pub const MANUFACTURE_BREAKTHROUGH: f64 = 1.0;
/// How many pitches further a tap's tip goes through a through hole, so that its full thread is
/// past the part and not only its chamfer.
const TAP_LEAD: f64 = 3.0;

/// The depth a hole that ends as `bottom`, its wall `depth` long, is cut to from its top when no
/// depth is given, and what it is measured to (decision 0012 of the CAM work): with a drill, a
/// through hole to the drill's full diameter a little past the part, a pointed hole to its full
/// diameter at the end of its wall, and a flat-floored hole to its tip, so that a point never cuts
/// below the floor; with a tap of `tap` pitch, to its tip, a few pitches past a through hole and a
/// pitch short of a blind one's bottom.
fn own_depth(bottom: HoleBottom, depth: f64, tap: Option<f64>) -> (f64, DepthTo) {
    match (tap, bottom) {
        (None, HoleBottom::Through) => (depth + MANUFACTURE_BREAKTHROUGH, DepthTo::FullDiameter),
        (None, HoleBottom::Point) => (depth, DepthTo::FullDiameter),
        (None, HoleBottom::Flat) => (depth, DepthTo::Tip),
        (Some(pitch), HoleBottom::Through) => (depth + MANUFACTURE_BREAKTHROUGH + TAP_LEAD * pitch, DepthTo::Tip),
        (Some(pitch), HoleBottom::Flat | HoleBottom::Point) => ((depth - pitch).max(pitch), DepthTo::Tip),
    }
}

/// The depth the holes of `group` are cut to with a drill (`tap`: `None`) or a tap of that pitch
/// when no depth is typed, and what it is measured to, as `cam.op.drill` takes it (`tip` or
/// `full_diameter`), for a form to show what the command would do.
pub fn manufacture_hole_depth(group: &HoleGroup, tap: Option<f64>) -> (f64, &'static str) {
    let (depth, to) = own_depth(group.bottom, group.depth, tap);
    (
        depth,
        match to {
            DepthTo::Tip => "tip",
            DepthTo::FullDiameter => "full_diameter",
        },
    )
}

/// The pitch `drill` cuts a thread at with `tool`, if it does: the tap cycle's, or a tap's own in
/// any other cycle (decision 0057 of the CAM work).
pub(super) fn tapped(drill: &DrillOp, tool: &Tool) -> Option<f64> {
    match drill.cycle {
        DrillCycle::Tap { pitch } => Some(pitch),
        _ => (tool.kind == ToolKind::Tap).then_some(tool.geometry.thread_pitch),
    }
}

/// A hole that a thread is cut in: its middle, X and Y in the WCS, and the lowest Z the tool goes
/// to in it.
#[derive(Clone, Copy, Debug)]
pub(super) struct ThreadedHole {
    pub at: [f64; 2],
    pub lowest: f64,
}

/// The holes of `each` as `tool` threads them.
pub(super) fn threaded(each: &[HoleAt], tool: &Tool) -> Vec<ThreadedHole> {
    let point = |to: DepthTo| if to == DepthTo::FullDiameter { tool.point_length() } else { 0.0 };
    each.iter().map(|h| ThreadedHole { at: h.at, lowest: h.top - h.depth - point(h.depth_to) }).collect()
}

/// A place in an operation this near to the middle of a hole of the model is in that hole, and
/// heights this near are one, mm.
const SAME_PLACE: f64 = 1e-3;
/// How many of its pitches a tap is wider than its hole, at the least and at the most: from what
/// one that forms its thread needs to a little under the thread's minor diameter (1.08).
const TAP_HOLES: (f64, f64) = (0.4, 1.25);

/// What to check where tool `number` cuts a thread `major` mm wide in `holes`, by the model's holes
/// there (`groups`), which a simulation that can't show a thread does not say: that it goes to the
/// bottom of one or past it, and with a tap (its `pitch`) that one is not its size. Nothing is
/// said where the model has no hole.
///
/// The tool goes through every hole of the model at its place that starts above its lowest point.
/// The first that is narrower than the thread is the one that is threaded; with none, the last it
/// goes into. Each has its bottom, also where it steps down to a smaller one, but for one as wide
/// as the thread that goes on as another (a counterbore over the hole).
pub(super) fn thread_warnings(groups: &[HoleGroup], holes: &[ThreadedHole], number: u32, major: f64, pitch: Option<f64>) -> Vec<Warning> {
    // How far past its bottom, the hole, and the Z of the bottom; and the hole with its width.
    let mut past: Vec<(f64, ThreadedHole, f64)> = Vec::new();
    let mut unsuited: Vec<(ThreadedHole, f64)> = Vec::new();
    for hole in holes {
        let here = |at: &[f64; 2]| measure::apart(Vec2 { x: at[0], y: at[1] }, Vec2 { x: hole.at[0], y: hole.at[1] }) <= SAME_PLACE;
        let mut there: Vec<&HoleGroup> = groups.iter().filter(|g| g.holes.iter().any(here)).collect();
        there.sort_by(|a, b| b.top.total_cmp(&a.top));
        let into: Vec<&HoleGroup> = there.iter().filter(|g| hole.lowest < g.top - SAME_PLACE).copied().collect();
        let deepest = into
            .iter()
            .filter(|g| g.bottom != HoleBottom::Through)
            .map(|g| (g.top - g.depth, g))
            .filter(|(end, g)| g.diameter < major || !there.iter().any(|next| next.diameter < g.diameter && (next.top - end).abs() <= SAME_PLACE))
            .map(|(end, _)| (end - hole.lowest, *hole, end))
            .filter(|(by, ..)| *by >= -1e-6)
            .max_by(|a, b| a.0.total_cmp(&b.0));
        past.extend(deepest);
        if let Some(pitch) = pitch.filter(|pitch| *pitch > 0.0)
            && let Some(wide) = into.iter().find(|g| g.diameter < major).or(into.last()).map(|g| g.diameter)
            && !(major - TAP_HOLES.1 * pitch - 1e-6..=major - TAP_HOLES.0 * pitch + 1e-6).contains(&wide)
        {
            unsuited.push((*hole, wide));
        }
    }
    let of = |count: usize| if count > 1 { format!(" ({count} holes are like that)") } else { String::new() };
    let place = |hole: &ThreadedHole| format!("the hole at X {:.3} mm Y {:.3} mm", hole.at[0], hole.at[1]);
    let mut warnings = Vec::new();
    if let (Some((hole, wide)), Some(pitch)) = (unsuited.first(), pitch) {
        let text = format!(
            "{} is {wide} mm wide, not the size for a {major} mm thread at a pitch of {pitch} mm{}: tool {number} can break, or leave a poor thread. Check the tap, its pitch and the holes",
            place(hole),
            of(unsuited.len())
        );
        warnings.push(Warning { about: About::Tool, text });
    }
    if let Some((_, hole, end)) = past.iter().max_by(|a, b| a.0.total_cmp(&b.0)) {
        let text = format!(
            "tool {number} goes down to Z {:.3} mm in {}, whose full width ends at Z {end:.3} mm{}: it can hit the bottom and break, and the simulation does not show it. Check the depth and the heights",
            hole.lowest,
            place(hole),
            of(past.len())
        );
        warnings.push(Warning { about: About::Depth, text });
    }
    warnings
}

fn point(p: &[f64; 3]) -> Vec3 {
    Vec3 { x: p[0], y: p[1], z: p[2] }
}

/// The holes `drill` drills in `placement`'s WCS, each with its own top and depth as the operation
/// gives them, before its heights: the holes of a group, the points picked, or the holes picked,
/// found among `groups` (read only for those). A hole picked twice is drilled once. Refused, with
/// the point, where a hole picked is no longer found.
pub(super) fn holes_of(
    drill: &DrillOp,
    tool: &solidcraft_cam::Tool,
    placement: &Placement,
    groups: impl FnOnce() -> Result<Vec<HoleGroup>, String>,
) -> Result<Vec<HoleAt>, String> {
    if !drill.holes.is_empty() {
        let top = drill.top.unwrap_or(placement.model.max.z);
        return Ok(drill.holes.iter().map(|&at| HoleAt { at, top, depth: drill.depth, depth_to: drill.depth_to }).collect());
    }
    if !drill.points.is_empty() {
        return Ok(drill
            .points
            .iter()
            .map(|p| {
                let at = super::manufacture::in_wcs(placement, point(p));
                HoleAt { at: [at.x, at.y], top: at.z, depth: drill.depth, depth_to: drill.depth_to }
            })
            .collect());
    }
    let groups = groups()?;
    // A tap goes as deep in any other cycle.
    let tap = tapped(drill, tool);
    let mut taken: Vec<(usize, usize)> = Vec::new();
    let mut holes = Vec::with_capacity(drill.picked.len());
    for p in &drill.picked {
        let Some((g, h)) = super::manufacture::hole_picked(&groups, super::manufacture::in_wcs(placement, point(p))) else {
            return Err(format!(
                "the hole picked at X {:.3} mm Y {:.3} mm Z {:.3} mm is not there now: no hole the setup can drill has its wall or bottom there; pick it again",
                p[0], p[1], p[2]
            ));
        };
        let (Some(group), false) = (groups.get(g), taken.contains(&(g, h))) else { continue };
        let Some(&at) = group.holes.get(h) else { continue };
        taken.push((g, h));
        let (depth, depth_to) = if drill.depth > 0.0 { (drill.depth, drill.depth_to) } else { own_depth(group.bottom, group.depth, tap) };
        holes.push(HoleAt { at, top: group.top, depth, depth_to });
    }
    Ok(holes)
}

/// How far `tool` drilling the points of `drill` is meant to cut into the part as the model has
/// it, and where: a point picked is drilled where the model may have no hole yet (a spot, a hole
/// to come), as deep as its hole goes below its own height and as wide as the tool is at its top,
/// so the simulation does not call that a gouge, and calls one as deep anywhere else one. None for
/// holes, which are the model's own.
pub(super) fn into_part(drill: &DrillOp, holes: &[HoleAt], tool: &solidcraft_cam::Tool) -> solidcraft_cam::IntoPart {
    if drill.points.is_empty() {
        return solidcraft_cam::IntoPart::default();
    }
    let point = tool.point_length();
    let deep = |h: &HoleAt| match h.depth_to {
        DepthTo::FullDiameter => h.depth + point,
        DepthTo::Tip => h.depth,
    };
    let along = holes.iter().map(|h| {
        let at = solidcraft_kernel::api::Vec2 { x: h.at[0], y: h.at[1] };
        let reach = tool.out(deep(h)).min(0.5 * tool.geometry.diameter);
        solidcraft_cam::Along { a: at, b: at, reach, top: h.top, below: deep(h) }
    });
    let depth = holes.iter().map(deep).fold(0.0, f64::max);
    solidcraft_cam::IntoPart { depth, at: Some(solidcraft_cam::Meant::Along(along.collect())) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(bottom: HoleBottom) -> HoleGroup {
        HoleGroup { diameter: 6.0, top: 0.0, depth: 10.0, bottom, holes: vec![[0.0, 0.0]] }
    }

    #[test]
    fn a_holes_own_depth_is_what_its_bottom_asks_of_a_drill_or_a_tap() {
        assert_eq!(manufacture_hole_depth(&group(HoleBottom::Through), None), (11.0, "full_diameter"));
        assert_eq!(manufacture_hole_depth(&group(HoleBottom::Point), None), (10.0, "full_diameter"));
        assert_eq!(manufacture_hole_depth(&group(HoleBottom::Flat), None), (10.0, "tip"));
        // A tap of 1.5 mm: 1 past the part and three pitches more, or a pitch short of a floor.
        assert_eq!(manufacture_hole_depth(&group(HoleBottom::Through), Some(1.5)), (15.5, "tip"));
        assert_eq!(manufacture_hole_depth(&group(HoleBottom::Flat), Some(1.5)), (8.5, "tip"));
        // Never less than a pitch, in a hole shallower than two.
        assert_eq!(manufacture_hole_depth(&HoleGroup { depth: 1.0, ..group(HoleBottom::Point) }, Some(1.5)), (1.5, "tip"));
    }
}
