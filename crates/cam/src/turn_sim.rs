//! Simulating a turning setup (decision 0080 of the CAM work): the bar as its radius at each step along the axis, cut by
//! the insert's outline swept along the toolpath, and what that finds: a rapid into the bar, the holder in it, a gouge below
//! the part's profile, and the stock left over it.
//!
//! The toolpath is the imaginary tip's, in the setup's XZ plane (X the radius). A tool is its outlines as the lathe sees them
//! ([`crate::TurningTool::insert_outline`]), read once into its lowest X at each cell's offset from the tip.

use crate::toolpath::{ArcGeom, Move, Toolpath};
use crate::turn_profile::TurnedProfile;
use crate::turning_tool::{TurningTool, Zx};
use crate::{Error, Result};

/// The cell along Z unless the bar is too long for it, mm.
pub const TURN_CELL: f64 = 0.02;
/// The most cells a bar may have: a longer bar has longer cells.
pub const MAX_TURN_CELLS: usize = 200_000;
/// The most steps one move is walked in.
const MAX_STEPS: usize = 200_000;

/// The bar: its radius at the middle of each cell along Z, mm; nothing beyond its ends.
#[derive(Clone, Debug, PartialEq)]
pub struct TurnedStock {
    /// Where the first cell begins, along Z, and how long each is, mm.
    pub z0: f64,
    pub cell: f64,
    pub radius: Vec<f64>,
}

impl TurnedStock {
    /// A bar of radius `radius` from `z_min` to `z_max`.
    pub fn bar(z_min: f64, z_max: f64, radius: f64) -> Result<TurnedStock> {
        let length = z_max - z_min;
        if !(length > 0.0 && length.is_finite() && radius > 0.0 && radius.is_finite()) {
            return Err(Error::BadValue("a bar needs a length and a radius above 0".into()));
        }
        let cell = TURN_CELL.max(length / MAX_TURN_CELLS as f64);
        let count = (length / cell).ceil().max(1.0) as usize;
        Ok(TurnedStock { z0: z_min, cell, radius: vec![radius; count] })
    }

    /// The middle of cell `k`, along Z.
    pub fn z_of(&self, k: usize) -> f64 {
        self.z0 + (k as f64 + 0.5) * self.cell
    }

    /// The cell `z` is in, if it is on the bar.
    fn cell_of(&self, z: f64) -> Option<i64> {
        let k = ((z - self.z0) / self.cell).floor();
        (k.is_finite() && k >= 0.0 && k < self.radius.len() as f64).then_some(k as i64)
    }

    /// The bar's radius at `z`: 0 off its ends.
    pub fn radius_at(&self, z: f64) -> f64 {
        self.cell_of(z).and_then(|k| self.radius.get(k as usize).copied()).unwrap_or(0.0)
    }
}

/// An outline read as its lowest X at each cell's offset from the tip: `lows[k]` is at the offset `first + k` cells.
#[derive(Clone, Debug, PartialEq)]
pub struct Envelope {
    first: i64,
    lows: Vec<f64>,
}

impl Envelope {
    /// `outline` (a closed polygon, the tip at its origin) at cells `cell` long.
    pub fn of(outline: &[Zx], cell: f64) -> Envelope {
        let (lo, hi) = outline.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.z), hi.max(p.z)));
        if !(lo.is_finite() && hi.is_finite() && cell > 0.0) {
            return Envelope { first: 0, lows: Vec::new() };
        }
        let (first, last) = ((lo / cell).floor() as i64, (hi / cell).ceil() as i64);
        let lows = (first..=last)
            .map(|k| {
                let z = k as f64 * cell;
                let n = outline.len();
                (0..n)
                    .filter_map(|i| {
                        let (a, b) = (outline[i], outline[(i + 1) % n]);
                        if (a.z - z) * (b.z - z) > 0.0 || a.z == b.z {
                            return None;
                        }
                        Some(a.x + (b.x - a.x) * (z - a.z) / (b.z - a.z))
                    })
                    .fold(f64::INFINITY, f64::min)
            })
            .collect();
        Envelope { first, lows }
    }
}

/// What the simulation of a turning setup finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnFindingKind {
    /// A rapid move whose insert would come into the bar.
    RapidIntoBar,
    /// The holder in the bar while the tool cuts.
    HolderInBar,
    /// The bar cut below the part's profile.
    Gouge,
}

/// A thing found, at its move (the toolpath's index) and place, and how deep, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurnFinding {
    pub kind: TurnFindingKind,
    pub move_index: usize,
    pub at: Zx,
    pub depth: f64,
}

/// `tool`'s insert and holder as the simulation reads them, at the bar's cells.
pub fn envelopes(tool: &TurningTool, stock: &TurnedStock) -> (Envelope, Envelope) {
    (Envelope::of(&tool.insert_outline(), stock.cell), Envelope::of(&tool.holder_outline(), stock.cell))
}

/// Runs `path` over `stock` with the insert `insert` and the holder `holder` (their [`Envelope`]s): feed moves cut, rapids
/// only look. Things deeper than `tolerance` are found, one a move and kind.
pub fn simulate(stock: &mut TurnedStock, path: &Toolpath, insert: &Envelope, holder: &Envelope, tolerance: f64) -> Result<Vec<TurnFinding>> {
    let mut found = Vec::new();
    for (index, (from, m)) in path.walk().enumerate() {
        let points: Vec<Zx> = match *m {
            Move::Rapid { to } | Move::Linear { to, .. } => {
                let steps = steps(Zx { z: from.z, x: from.x }, Zx { z: to.z, x: to.x }, stock.cell)?;
                (0..=steps).map(|k| k as f64 / steps as f64).map(|t| Zx { z: from.z + (to.z - from.z) * t, x: from.x + (to.x - from.x) * t }).collect()
            }
            Move::Arc { to, center, plane, direction, .. } => {
                let arc = ArcGeom::new(from, to, center, plane, direction).map_err(|reason| Error::BadMove { index, reason })?;
                let n = ((arc.length() / (0.5 * stock.cell)).ceil() as usize).clamp(1, MAX_STEPS);
                (0..=n).map(|k| arc.point(k as f64 / n as f64)).map(|p| Zx { z: p.z, x: p.x }).collect()
            }
            _ => continue,
        };
        let rapid = matches!(m, Move::Rapid { .. });
        let mut seen = [false; 2];
        for tip in points {
            if rapid {
                if !seen[0] && let Some((at, depth)) = into(stock, insert, tip, tolerance) {
                    found.push(TurnFinding { kind: TurnFindingKind::RapidIntoBar, move_index: index, at, depth });
                    seen[0] = true;
                }
                continue;
            }
            if !seen[1] && let Some((at, depth)) = into(stock, holder, tip, tolerance) {
                found.push(TurnFinding { kind: TurnFindingKind::HolderInBar, move_index: index, at, depth });
                seen[1] = true;
            }
            cut(stock, insert, tip);
        }
    }
    Ok(found)
}

/// How many steps a move from `a` to `b` is walked in: none longer than half a cell.
fn steps(a: Zx, b: Zx, cell: f64) -> Result<usize> {
    let n = ((a.z - b.z).hypot(a.x - b.x) / (0.5 * cell)).ceil().max(1.0);
    if !(n <= MAX_STEPS as f64) {
        return Err(Error::BadValue(format!("a move longer than {MAX_STEPS} half cells")));
    }
    Ok(n as usize)
}

/// The bar no higher than `outline` placed with its tip at `tip`, and never below the axis.
fn cut(stock: &mut TurnedStock, outline: &Envelope, tip: Zx) {
    let Some(base) = nearest(stock, tip.z) else { return };
    // The tip's place within its cell moves the outline by less than a cell: it is read at the tip's own cell.
    for (k, low) in outline.lows.iter().enumerate() {
        let at = base + outline.first + k as i64;
        if let Some(r) = usize::try_from(at).ok().and_then(|at| stock.radius.get_mut(at)) {
            *r = r.min((tip.x + low).max(0.0));
        }
    }
}

/// How deep `outline` with its tip at `tip` comes into the bar, and where, when deeper than `tolerance`.
fn into(stock: &TurnedStock, outline: &Envelope, tip: Zx, tolerance: f64) -> Option<(Zx, f64)> {
    let base = nearest(stock, tip.z)?;
    let mut deepest: Option<(Zx, f64)> = None;
    for (k, low) in outline.lows.iter().enumerate() {
        let at = base + outline.first + k as i64;
        let Some(&r) = usize::try_from(at).ok().and_then(|at| stock.radius.get(at)) else { continue };
        let depth = r - (tip.x + low);
        if depth > tolerance && deepest.is_none_or(|(_, d)| depth > d) {
            deepest = Some((Zx { z: stock.z_of(at as usize), x: tip.x + low }, depth));
        }
    }
    deepest
}

/// The cell `z` is in, counted from the bar's first, also beyond its ends: an outline whose tip is past an end may still
/// reach onto the bar. `None` far from it.
fn nearest(stock: &TurnedStock, z: f64) -> Option<i64> {
    let k = ((z - stock.z0) / stock.cell).floor();
    (k.is_finite() && k.abs() < 1e9).then_some(k as i64)
}

/// Where the bar was cut below `profile`'s outside radius by more than `tolerance`: the deepest place and how deep.
pub fn gouge(stock: &TurnedStock, profile: &TurnedProfile, tolerance: f64) -> Option<(Zx, f64)> {
    let mut deepest: Option<(Zx, f64)> = None;
    for (k, &r) in stock.radius.iter().enumerate() {
        let z = stock.z_of(k);
        let Some(p) = profile.radius_at(z) else { continue };
        let depth = p - r;
        if depth > tolerance && deepest.is_none_or(|(_, d)| depth > d) {
            deepest = Some((Zx { z, x: r }, depth));
        }
    }
    deepest
}

/// The most stock left over `profile`'s outside radius, between its front and `stop`, and where.
pub fn left(stock: &TurnedStock, profile: &TurnedProfile, stop: f64) -> Option<(Zx, f64)> {
    let mut most: Option<(Zx, f64)> = None;
    for (k, &r) in stock.radius.iter().enumerate() {
        let z = stock.z_of(k);
        if z < stop {
            continue;
        }
        let Some(p) = profile.radius_at(z) else { continue };
        let over = r - p;
        if most.is_none_or(|(_, m)| over > m) {
            most = Some((Zx { z, x: r }, over));
        }
    }
    most
}

#[cfg(test)]
#[path = "turn_sim_tests.rs"]
mod tests;
