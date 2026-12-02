//! Whether a tool that goes along a path at one height has room beside it (decision 0058 of the CAM
//! work). A tool with a cone is wider higher up, and its shank and its holder may be wider still: how
//! far it has to be from something depends on how high that stands.
//!
//! The part is given as what level planes cut of it, each with the height up to which it stands for
//! the part. At each the path has to be as far from it as the tool is wide there.

use std::sync::Arc;

use solidcraft_geom::{Aabb2, Loop2Geom, Ring, Seg2Geom};
use solidcraft_kernel_api::{Loop2, Seg2, Vec2};

use crate::measure::apart;
use crate::sim::ToolShape;
use crate::tool::Tool;
use crate::{Error, Result};

/// How near one another the places are that a path is looked at where there is little room, mm, and
/// the most of them: on a long path they are further apart.
const STEP: f64 = 0.02;
const MOST_STEPS: f64 = 20_000.0;
/// Once a place is found, how much worse another has to be to be named instead, mm. It keeps a path
/// that is too near all the way along from being looked at so closely all the way.
const WORSE: f64 = 0.05;
/// How much wider than its cutter a shank or a holder is to count as wider, mm.
const WIDER: f64 = 1e-6;

/// How near an outline is drawn to find what is inside it, mm: as [`Loop2Geom::contains`] draws it,
/// which does so each time it is asked.
const DRAWN: f64 = 1e-3;
/// How much larger than it the box round it is, mm: what rounding could make of its sides.
const ROUND: f64 = 1e-6;

/// The part at one height, as a level plane there cuts it.
#[derive(Clone, Debug)]
pub struct PartAt {
    /// The height up to which this stands for the part: the tool is taken as wide as it is at the
    /// most up to there.
    pub up_to: f64,
    /// Its pieces, X and Y in the WCS: each one's outline, then its holes, drawn once, each with
    /// the box round it.
    pieces: Arc<[Vec<(Aabb2, Ring<Vec2>)>]>,
    /// All their edges, each with the box round it.
    edges: Arc<[(Aabb2, Seg2)]>,
}

/// A place on a path with less room than the tool needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TooNear {
    pub at: Vec2,
    /// How far the tool's axis is from the part there, mm (0 inside it), and how far it has to be.
    pub room: f64,
    pub needs: f64,
}

impl TooNear {
    /// How much room is missing, mm.
    pub fn missing(&self) -> f64 {
        self.needs - self.room
    }
}

impl PartAt {
    pub fn new(up_to: f64, pieces: Vec<Vec<Loop2>>) -> PartAt {
        let edges = pieces.iter().flatten().flat_map(|ring| &ring.segs).map(|seg| (seg.bounds(), *seg)).collect();
        let drawn = |ring: &Loop2| {
            let drawn = ring.polyline(DRAWN);
            (drawn.iter().copied().collect::<Aabb2>().inflated(ROUND), drawn)
        };
        let pieces = pieces.iter().map(|rings| rings.iter().map(drawn).collect()).collect();
        PartAt { up_to, pieces, edges }
    }

    /// Edges alone, with nothing inside them: whether a place is in what they are the edges of is
    /// to be asked of something else.
    pub fn of_edges(up_to: f64, edges: Vec<Seg2>) -> PartAt {
        PartAt { up_to, pieces: Arc::new([]), edges: edges.into_iter().map(|seg| (seg.bounds(), seg)).collect() }
    }

    fn inside(&self, p: Vec2) -> bool {
        let in_it = |(bounds, drawn): &(Aabb2, Ring<Vec2>)| bounds.contains(p) && drawn.contains(p);
        self.pieces.iter().any(|rings| rings.split_first().is_some_and(|(outline, holes)| in_it(outline) && !holes.iter().any(in_it)))
    }

    /// The edges that may be within `within` of the straight piece of a path from `a` to `b`.
    fn near(&self, a: Vec2, b: Vec2, within: f64) -> Vec<&Seg2> {
        let mut around = Aabb2::default();
        around.add(a);
        around.add(b);
        let around = around.inflated(within);
        self.edges.iter().filter(|(bounds, _)| bounds.meets(&around)).map(|(_, seg)| seg).collect()
    }
}

/// The place on `path` (straight pieces, X and Y in the WCS) that misses the most of the room the
/// tool needs (within [`WORSE`]), where one has less than that and `allow` more. `needs` says how
/// far the tool's axis has to be from the part at each of `part`. Below 0, `allow` is how much less
/// will do: beside a wall the tool is meant to touch.
///
/// The room changes by no more than one goes along, so that the places looked at are as far apart
/// as there is room to spare, and [`STEP`] at the least. Between two that near, the nearest the path
/// gets to something is square to it: `r` away, it is no more than `hypot(r, half of STEP)` from
/// the nearer of them, and that is what is asked of them.
pub fn too_near(path: &[(Vec2, Vec2)], part: &[PartAt], needs: impl Fn(&PartAt) -> f64, allow: f64) -> Result<Option<TooNear>> {
    let length: f64 = path.iter().map(|(a, b)| apart(*a, *b)).sum();
    if !length.is_finite() {
        return Err(Error::BadValue("the path to look beside is not finite".into()));
    }
    let step = STEP.max(length / MOST_STEPS);
    let mut worst: Option<TooNear> = None;
    for section in part {
        let needed = needs(section);
        if !needed.is_finite() {
            return Err(Error::BadValue("how wide the tool is is not finite".into()));
        }
        // Nothing of the tool is there yet: it needs no room.
        if needed <= 0.0 {
            continue;
        }
        let enough = if allow >= 0.0 { (needed + allow).hypot(0.5 * step) } else { needed + allow };
        // Only what is nearer than this is of interest.
        let mut least = worst.map_or(enough, |worst| enough.min(needed - worst.missing() - WORSE));
        for &(a, b) in path {
            if !(least > 0.0) {
                break;
            }
            // Where nothing is near, the whole piece is inside the part or none of it.
            if section.inside(a) {
                worst = Some(TooNear { at: a, room: 0.0, needs: needed });
                break;
            }
            let near = section.near(a, b, least);
            let long = apart(a, b);
            let mut along = 0.0;
            while !near.is_empty() && least > 0.0 {
                let share = if long > 0.0 { (along / long).min(1.0) } else { 0.0 };
                let p = Vec2 { x: a.x + (b.x - a.x) * share, y: a.y + (b.y - a.y) * share };
                let room = near.iter().map(|seg| apart(p, seg.point_at(seg.closest_param(p)))).fold(f64::INFINITY, f64::min);
                if room < least {
                    worst = Some(TooNear { at: p, room, needs: needed });
                    least = room - WORSE;
                }
                if along >= long {
                    break;
                }
                along = (along + (room - least).max(step)).min(long);
            }
        }
    }
    Ok(worst)
}

/// As [`too_near`], where the tool may go from `a` to `b` by any way in the box between them, as at
/// the rapid rate: a control may move each axis as fast as it can.
pub fn too_near_between(a: Vec2, b: Vec2, part: &[PartAt], needs: impl Fn(&PartAt) -> f64, allow: f64) -> Result<Option<TooNear>> {
    let (low, high) = (Vec2 { x: a.x.min(b.x), y: a.y.min(b.y) }, Vec2 { x: a.x.max(b.x), y: a.y.max(b.y) });
    let (right, left) = (Vec2 { x: high.x, y: low.y }, Vec2 { x: low.x, y: high.y });
    let mut worst = too_near(&[(low, right), (right, high), (high, left), (left, low)], part, &needs, allow)?;
    // What is wholly inside the box may be near none of its sides.
    for section in part {
        let needed = needs(section);
        let within = |p: &Vec2| p.x >= low.x && p.x <= high.x && p.y >= low.y && p.y <= high.y;
        if needed > worst.map_or(0.0, |worst| worst.missing())
            && let Some(at) = section.edges.iter().map(|(_, seg)| seg.point_at(0.0)).find(within)
        {
            worst = Some(TooNear { at, room: 0.0, needs: needed });
        }
    }
    Ok(worst)
}

impl Tool {
    /// How far from its axis the tool is at the most anywhere up to `up` above its tip, mm: its
    /// cutter, its shank and, where its data describes one, its holder.
    pub fn widest(&self, up: f64) -> f64 {
        self.beside(up, 0.0).fold(self.out(up), f64::max)
    }

    /// How far from its axis its shank and its holder are at the most anywhere up to `up` above
    /// its tip, mm, where they are wider than its cutter: 0 where nothing of them is yet.
    pub fn body(&self, up: f64) -> f64 {
        self.beside(up, 0.5 * self.geometry.diameter + WIDER).fold(0.0, f64::max)
    }

    /// How far above its tip the first of its shank and its holder begins that is wider than its
    /// cutter, mm; `None` when neither is anywhere.
    pub fn body_from(&self) -> Option<f64> {
        let shape = ToolShape::of(self);
        let least = 0.5 * self.geometry.diameter + WIDER;
        let pieces = shape.shank.windows(2).chain(shape.holder.windows(2));
        let begins = pieces.filter_map(|piece| match piece {
            [[lower, from], [upper, _]] if lower.max(*upper) > least => Some(*from),
            _ => None,
        });
        begins.reduce(f64::min)
    }

    /// How wide each piece of its shank and its holder is at the most up to `up` above its tip,
    /// of those that are wider than `least`.
    fn beside(&self, up: f64, least: f64) -> impl Iterator<Item = f64> {
        let shape = ToolShape::of(self);
        let pieces: Vec<_> = shape.shank.windows(2).chain(shape.holder.windows(2)).map(<[[f64; 2]]>::to_vec).collect();
        pieces.into_iter().filter_map(move |piece| match piece[..] {
            [[lower, from], [upper, to]] if from <= up => {
                let share = if to > from { ((up - from) / (to - from)).min(1.0) } else { 1.0 };
                Some(lower.max(lower + (upper - lower) * share)).filter(|wide| *wide > least)
            }
            _ => None,
        })
    }

    /// The heights above its tip where the tool's side turns or steps, mm, each once and from the
    /// lowest up: between two of them it is straight.
    pub fn turns(&self) -> Vec<f64> {
        let shape = ToolShape::of(self);
        let mut turns: Vec<f64> = [shape.cutting, shape.shank, shape.holder].iter().flatten().map(|point| point[1]).collect();
        turns.sort_by(f64::total_cmp);
        turns.dedup();
        turns
    }
}

#[cfg(test)]
#[path = "clear_tests.rs"]
mod tests;
