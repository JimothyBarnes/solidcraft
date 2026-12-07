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

/// How many steps an outline is read in to a cell: a cell is read at its middle's own place against the tip, to an eighth.
const READS_A_CELL: f64 = 8.0;

/// An outline read as its lowest X along Z from the tip, in steps an eighth of a cell: `lows[k]` is at `(first + k) step`.
#[derive(Clone, Debug, PartialEq)]
pub struct Envelope {
    step: f64,
    first: i64,
    lows: Vec<f64>,
}

impl Envelope {
    /// `outline` (a closed polygon, the tip at its origin) for a bar of cells `cell` long.
    pub fn of(outline: &[Zx], cell: f64) -> Envelope {
        let step = cell / READS_A_CELL;
        let (lo, hi) = outline.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.z), hi.max(p.z)));
        if !(lo.is_finite() && hi.is_finite() && step > 0.0) {
            return Envelope { step: 1.0, first: 0, lows: Vec::new() };
        }
        let (first, last) = ((lo / step).floor() as i64, (hi / step).ceil() as i64);
        let lows = (first..=last)
            .map(|k| {
                let z = k as f64 * step;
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
        Envelope { step, first, lows }
    }

    /// The outline's lowest X at `z` from the tip; infinite where it does not reach.
    fn low(&self, z: f64) -> f64 {
        let k = (z / self.step).round() as i64 - self.first;
        usize::try_from(k).ok().and_then(|k| self.lows.get(k).copied()).unwrap_or(f64::INFINITY)
    }

    /// The bar's cells the outline covers with its tip at `tip_z`: from the first to the last, maybe past the bar's ends.
    fn cells(&self, stock: &TurnedStock, tip_z: f64) -> std::ops::RangeInclusive<i64> {
        let reach = |k: i64| tip_z + k as f64 * self.step;
        let at = |z: f64| ((z - stock.z0) / stock.cell).floor().clamp(-1e9, 1e9) as i64;
        at(reach(self.first))..=at(reach(self.first + self.lows.len() as i64))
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
/// only look. Things deeper than `tolerance` are found, one a move and kind. A threading pass leaves the bar's radius as it is
/// (a helix is not a radius: the crests stay) and has its holder checked; [`thread_below`] checks how deep it goes.
pub fn simulate(stock: &mut TurnedStock, path: &Toolpath, insert: &Envelope, holder: &Envelope, tolerance: f64) -> Result<Vec<TurnFinding>> {
    let mut found = Vec::new();
    for (index, (from, m)) in path.walk().enumerate() {
        let points: Vec<Zx> = match *m {
            Move::Rapid { to } | Move::Linear { to, .. } | Move::Thread { to, .. } => {
                let steps = steps(Zx { z: from.z, x: from.x }, Zx { z: to.z, x: to.x }, stock.cell)?;
                (0..=steps)
                    .map(|k| k as f64 / steps as f64)
                    .map(|t| Zx { z: from.z + (to.z - from.z) * t, x: from.x + (to.x - from.x) * t })
                    .collect()
            }
            Move::Arc { to, center, plane, direction, .. } => {
                let arc = ArcGeom::new(from, to, center, plane, direction).map_err(|reason| Error::BadMove { index, reason })?;
                let n = ((arc.length() / (0.5 * stock.cell)).ceil() as usize).clamp(1, MAX_STEPS);
                (0..=n).map(|k| arc.point(k as f64 / n as f64)).map(|p| Zx { z: p.z, x: p.x }).collect()
            }
            _ => continue,
        };
        let rapid = matches!(m, Move::Rapid { .. });
        let threading = matches!(m, Move::Thread { .. });
        let mut seen = [false; 2];
        for tip in points {
            if rapid {
                if !seen[0]
                    && let Some((at, depth)) = into(stock, insert, tip, tolerance)
                {
                    found.push(TurnFinding { kind: TurnFindingKind::RapidIntoBar, move_index: index, at, depth });
                    seen[0] = true;
                }
                continue;
            }
            if !seen[1]
                && let Some((at, depth)) = into(stock, holder, tip, tolerance)
            {
                found.push(TurnFinding { kind: TurnFindingKind::HolderInBar, move_index: index, at, depth });
                seen[1] = true;
            }
            if !threading {
                cut(stock, insert, tip);
            }
        }
    }
    Ok(found)
}

/// Each threading pass of `path` checked against `floor`, the least distance from the axis its tip may come to at a Z (the
/// thread's minor radius across the thread, the part's radius elsewhere; `None` where there is no part): a pass deeper than
/// that by more than `tolerance` is a cut below the part, found once a pass, where it is deepest (decision 0082 of the CAM
/// work).
pub fn thread_below(path: &Toolpath, floor: impl Fn(f64) -> Option<f64>, tolerance: f64, cell: f64) -> Result<Vec<TurnFinding>> {
    let mut found = Vec::new();
    for (index, (from, m)) in path.walk().enumerate() {
        let Move::Thread { to, .. } = *m else { continue };
        let n = steps(Zx { z: from.z, x: from.x }, Zx { z: to.z, x: to.x }, cell)?;
        let mut deepest: Option<(Zx, f64)> = None;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            let tip = Zx { z: from.z + (to.z - from.z) * t, x: from.x + (to.x - from.x) * t };
            let Some(least) = floor(tip.z) else { continue };
            let depth = least - tip.x;
            if depth > tolerance && deepest.is_none_or(|(_, d)| depth > d) {
                deepest = Some((tip, depth));
            }
        }
        if let Some((at, depth)) = deepest {
            found.push(TurnFinding { kind: TurnFindingKind::Gouge, move_index: index, at, depth });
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

/// The bar no higher than `outline` placed with its tip at `tip`, and never below the axis: each cell read at its middle.
fn cut(stock: &mut TurnedStock, outline: &Envelope, tip: Zx) {
    for j in outline.cells(stock, tip.z) {
        let Ok(j) = usize::try_from(j) else { continue };
        let Some(z) = (j < stock.radius.len()).then(|| stock.z_of(j)) else { continue };
        let low = outline.low(z - tip.z);
        if let Some(r) = stock.radius.get_mut(j)
            && low.is_finite()
        {
            *r = r.min((tip.x + low).max(0.0));
        }
    }
}

/// How deep `outline` with its tip at `tip` comes into the bar, and where, when deeper than `tolerance`.
fn into(stock: &TurnedStock, outline: &Envelope, tip: Zx, tolerance: f64) -> Option<(Zx, f64)> {
    let mut deepest: Option<(Zx, f64)> = None;
    for j in outline.cells(stock, tip.z) {
        let Ok(j) = usize::try_from(j) else { continue };
        let Some(&r) = stock.radius.get(j) else { continue };
        // Nothing there (faced off), or the bar is the solid from -r to r about the axis: the tool past the axis is no deeper
        // than all of it.
        if r <= tolerance {
            continue;
        }
        let z = stock.z_of(j);
        let low = outline.low(z - tip.z);
        let depth = r - (tip.x + low).max(-r);
        if low.is_finite() && depth > tolerance && deepest.is_none_or(|(_, d)| depth > d) {
            deepest = Some((Zx { z, x: tip.x + low }, depth));
        }
    }
    deepest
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

/// The most stock left over `profile`'s outside, between its front and `stop`, and where: at each place, how far the bar's
/// surface is from the part, the least over the places near it of the distance to the part's radius there (stock left on a
/// shoulder's face is as thick as it is along Z, not as the shoulder is tall).
pub fn left(stock: &TurnedStock, profile: &TurnedProfile, stop: f64) -> Option<(Zx, f64)> {
    let part: Vec<Option<f64>> = (0..stock.radius.len()).map(|k| profile.radius_at(stock.z_of(k))).collect();
    let mut most: Option<(Zx, f64)> = None;
    for (k, &r) in stock.radius.iter().enumerate() {
        let z = stock.z_of(k);
        let Some(p) = part[k].filter(|_| z >= stop) else { continue };
        let mut over = r - p;
        if over > 0.0 {
            for j in 1..=stock.radius.len() {
                let dz = j as f64 * stock.cell;
                if dz >= over {
                    break;
                }
                for i in [k.checked_add(j), k.checked_sub(j)].into_iter().flatten() {
                    if let Some(q) = part.get(i).copied().flatten() {
                        over = over.min(dz.hypot((r - q).max(0.0)));
                    }
                }
            }
        }
        if most.is_none_or(|(_, m)| over > m) {
            most = Some((Zx { z, x: r }, over));
        }
    }
    most
}

#[cfg(test)]
#[path = "turn_sim_tests.rs"]
mod tests;
