//! How far the place of an area that is furthest from a set of cuts is from them: how high a tool
//! whose end is round or pointed leaves material between the cuts goes by it (decision 0052 of the
//! CAM work).
//!
//! The area is looked at in squares. No place of a square is further from the cuts than its
//! middle is and half its diagonal more. The square that may hold the furthest place is looked at
//! next, in four. So there is always a distance that no place is past, and that is what is given:
//! never less than the truth.

use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::f64::consts::SQRT_2;

use solidcraft_geom::{Aabb2, Region2Geom, Seg2Geom};
use solidcraft_kernel_api::{Region2, Seg2, Vec2};

/// How much more than the truth the answer may be, mm, unless that takes too many squares.
const TOLERANCE: f64 = 0.01;
/// The most squares looked at after the first ones.
const MOST_SQUARES: usize = 5_000;
/// The most squares along a side of the area to begin with.
const MOST_ALONG: f64 = 32.0;

/// A square: its middle, half its side, and what no place in it is further from the cuts than.
struct Square {
    middle: Vec2,
    half: f64,
    most: f64,
}

impl Ord for Square {
    fn cmp(&self, other: &Square) -> Ordering {
        self.most.total_cmp(&other.most)
    }
}

impl PartialOrd for Square {
    fn partial_cmp(&self, other: &Square) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Square {
    fn eq(&self, other: &Square) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Square {}

/// How far the furthest place of an area in the box `around` is from some cuts, mm: never less
/// than it is. `far` is how far a place is from the cuts, `holds` whether it is in the area, and
/// `near` whether a place of the area may be no further than so much from it. 0 with no area or
/// no cuts.
pub(crate) fn furthest(around: Aabb2, far: impl Fn(Vec2) -> f64, holds: impl Fn(Vec2) -> bool, near: impl Fn(Vec2, f64) -> bool) -> f64 {
    let (width, height) = (around.max.x - around.min.x, around.max.y - around.min.y);
    if !(width > 0.0 && height > 0.0 && width.is_finite() && height.is_finite()) {
        return 0.0;
    }
    // A square, unless none of the area is in it, and how far its middle is when that is in the area.
    let look = |middle: Vec2, half: f64| -> Option<(Square, f64)> {
        let (reach, inside) = (half * SQRT_2, holds(middle));
        if !inside && !near(middle, reach) {
            return None;
        }
        let from = far(middle);
        from.is_finite().then_some((Square { middle, half, most: from + reach }, if inside { from } else { 0.0 }))
    };
    let half = 0.5 * width.min(height).max(width.max(height) / MOST_ALONG);
    let along = |length: f64| (0.5 * length / half - 1e-9).ceil().clamp(1.0, MOST_ALONG) as usize;
    let (mut squares, mut best, mut looked) = (BinaryHeap::new(), 0.0_f64, 0);
    for i in 0..along(width) {
        for j in 0..along(height) {
            let middle = Vec2 { x: around.min.x + (2 * i + 1) as f64 * half, y: around.min.y + (2 * j + 1) as f64 * half };
            if let Some((square, from)) = look(middle, half) {
                best = best.max(from);
                squares.push(square);
            }
        }
    }
    while let Some(square) = squares.pop() {
        // It has the most of them all: no place is further.
        if square.most <= best + TOLERANCE || looked >= MOST_SQUARES {
            return square.most.max(best);
        }
        let half = 0.5 * square.half;
        for (x, y) in [(-half, -half), (-half, half), (half, -half), (half, half)] {
            looked += 1;
            if let Some((part, from)) = look(Vec2 { x: square.middle.x + x, y: square.middle.y + y }, half) {
                best = best.max(from);
                squares.push(Square { most: part.most.min(square.most), ..part });
            }
        }
    }
    best
}

/// How far `p` is from the nearest of `segs`.
pub(crate) fn from_segs<'a>(segs: impl Iterator<Item = &'a Seg2>, p: Vec2) -> f64 {
    let far = |seg: &Seg2| {
        let q = seg.point_at(seg.closest_param(p));
        (p.x - q.x).hypot(p.y - q.y)
    };
    segs.map(far).fold(f64::INFINITY, f64::min)
}

/// The sides of `regions`.
pub(crate) fn sides(regions: &[Region2]) -> impl Iterator<Item = &Seg2> {
    regions.iter().flat_map(|r| std::iter::once(&r.outer).chain(&r.holes)).flat_map(|l| &l.segs)
}

/// The box round `regions`.
pub(crate) fn around(regions: &[Region2]) -> Aabb2 {
    sides(regions).fold(Aabb2::EMPTY, |b, seg| b.union(&seg.bounds()))
}

/// How far the place of `regions` that is furthest from `cuts` is from them: never less than it is.
pub(crate) fn furthest_in(regions: &[Region2], cuts: &[&Seg2]) -> f64 {
    let holds = |p: Vec2| regions.iter().any(|r| r.contains(p));
    let near = |p: Vec2, most: f64| from_segs(sides(regions), p) <= most;
    furthest(around(regions), |p| from_segs(cuts.iter().copied(), p), holds, near)
}

#[cfg(test)]
#[path = "furthest_tests.rs"]
mod tests;
