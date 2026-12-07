//! Turning tools (decision 0077 of the CAM work): an insert in a holder (outside, or inside on a boring bar), a grooving or
//! part-off blade, a thread insert. What a shop says of them (the insert's ISO 1832 shape, size and nose radius, the holder's
//! ISO 5608 cutting edge angle and hand), what follows from that (the corner and trailing edge angles, the edge's length, the
//! tip direction a control compensates by), and their outline as the lathe sees it: X up, away from the spindle's axis, and Z
//! to the right, away from the chuck, in mm, the imaginary tip at the origin. `research/turning.md` §1–2 has the sources.

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// A point in the lathe's plane: `z` along the spindle's axis, `x` across it (a radius), mm.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Zx {
    pub z: f64,
    pub x: f64,
}

impl Zx {
    fn along(self, d: Zx, t: f64) -> Zx {
        Zx { z: self.z + t * d.z, x: self.x + t * d.x }
    }
}

/// A direction at `degrees` from the +Z axis toward +X.
fn at(degrees: f64) -> Zx {
    let a = degrees.to_radians();
    Zx { z: a.cos(), x: a.sin() }
}

/// What kind of turning tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurningKind {
    /// An insert in a holder or on a boring bar: turning, facing, profiling, boring.
    Insert,
    /// A blade with a square end: grooving, and parting off.
    Groove,
    /// A thread profile insert: single-point threading.
    Thread,
}

/// Which side of the part it works on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurningSide {
    /// On the outside diameter and the faces.
    Outside,
    /// In a bore, on a boring bar.
    Inside,
}

/// Which way it cuts (ISO 5608's hand): a right-hand tool cuts toward the chuck, on a lathe with the chuck on the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hand {
    Right,
    Left,
    Neutral,
}

/// An insert's shape (ISO 1832's first letter).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InsertShape {
    C,
    D,
    E,
    M,
    S,
    T,
    V,
    W,
    R,
}

/// The shapes, in the order a form offers them.
pub const INSERT_SHAPES: [InsertShape; 9] =
    [InsertShape::C, InsertShape::D, InsertShape::T, InsertShape::V, InsertShape::W, InsertShape::S, InsertShape::E, InsertShape::M, InsertShape::R];

impl InsertShape {
    /// Its corner angle ε, degrees (ISO 1832 Table 1); a round insert has none.
    pub fn corner_angle(self) -> Option<f64> {
        Some(match self {
            InsertShape::C | InsertShape::W => 80.0,
            InsertShape::D => 55.0,
            InsertShape::E => 75.0,
            InsertShape::M => 86.0,
            InsertShape::S => 90.0,
            InsertShape::T => 60.0,
            InsertShape::V => 35.0,
            InsertShape::R => return None,
        })
    }

    /// Its letter.
    pub fn letter(self) -> char {
        match self {
            InsertShape::C => 'C',
            InsertShape::D => 'D',
            InsertShape::E => 'E',
            InsertShape::M => 'M',
            InsertShape::S => 'S',
            InsertShape::T => 'T',
            InsertShape::V => 'V',
            InsertShape::W => 'W',
            InsertShape::R => 'R',
        }
    }

    /// The shape with letter `c`, if any.
    pub fn of_letter(c: char) -> Option<InsertShape> {
        INSERT_SHAPES.into_iter().find(|s| s.letter() == c.to_ascii_uppercase())
    }

    /// The length of one of its cutting edges for an inscribed circle `ic` mm across, from plane geometry
    /// (`research/turning.md` §1): a rhombus ic / sin ε, a triangle ic·√3, a square ic, a trigon (an equilateral hexagon of
    /// 80° and 160° corners) ic/2 · sin 60° / (sin 40° · sin 80°); a round insert's is its diameter.
    pub fn edge_length(self, ic: f64) -> f64 {
        match self {
            InsertShape::T => ic * 3f64.sqrt(),
            InsertShape::S | InsertShape::R => ic,
            InsertShape::W => 0.5 * ic * 60f64.to_radians().sin() / (40f64.to_radians().sin() * 80f64.to_radians().sin()),
            shape => ic / shape.corner_angle().unwrap_or(90.0).to_radians().sin(),
        }
    }
}

/// The insert (ISO 1832).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Insert {
    pub shape: InsertShape,
    /// The diameter of its inscribed circle, mm (12.7 for a "4" in inches, a "12" C or a "15" D in metric).
    pub inscribed: f64,
    pub thickness: f64,
    /// Its corner's nose radius rε, mm.
    pub nose_radius: f64,
    /// Its clearance angle, degrees (ISO 1832's second letter: 0 for N, 7 for C, 11 for P).
    pub clearance: f64,
}

/// A grooving or part-off blade's end.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blade {
    /// Its width along Z, mm.
    pub width: f64,
    /// How deep it cuts, from its end to where the holder is wider, mm.
    pub depth: f64,
    /// The radius of its two corners, mm.
    pub corner_radius: f64,
}

/// A thread insert's profile.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadProfile {
    /// Its included angle, degrees: 60 for ISO metric and Unified threads.
    pub angle: f64,
    /// The radius at its point, mm.
    pub nose_radius: f64,
    /// The finest and the coarsest pitch it cuts, mm.
    pub min_pitch: f64,
    pub max_pitch: f64,
}

/// The holder (ISO 5608), or a boring bar.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurningHolder {
    /// Its cutting edge angle κr, degrees: between the main cutting edge and the way the tool feeds (95 for an L style,
    /// 93 for J, 107.5 for H, 72.5 for V, 90 for G).
    pub cutting_edge_angle: f64,
    /// Its shank's width (along Z on an outside holder) and height, mm; a boring bar's diameter as both.
    pub shank_width: f64,
    pub shank_height: f64,
    /// Its length, mm.
    pub length: f64,
    /// How far the tip stands out past the shank's side toward the cut, mm; for a boring bar, from the bar's axis to its tip.
    pub overhang: f64,
}

/// A turning tool: its kind, side and hand, its insert, blade or thread profile, and its holder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurningTool {
    pub kind: TurningKind,
    pub side: TurningSide,
    pub hand: Hand,
    /// The insert, for an [`TurningKind::Insert`] tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insert: Option<Insert>,
    /// The blade's end, for a [`TurningKind::Groove`] tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blade: Option<Blade>,
    /// The profile, for a [`TurningKind::Thread`] tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<ThreadProfile>,
    pub holder: TurningHolder,
}

/// The largest size of any part of a turning tool, mm.
const MAX_TURNING_SIZE: f64 = 1000.0;
/// How many straight pieces a quarter of a round edge is drawn in.
const ARC_PIECES: usize = 8;

impl TurningTool {
    /// Checks every number and the rules of its kind.
    pub fn validate(&self) -> Result<()> {
        let bad = |m: &str| Err(Error::BadValue(format!("turning tool: {m}")));
        let size = |v: f64| v.is_finite() && v > 0.0 && v <= MAX_TURNING_SIZE;
        let small = |v: f64| v.is_finite() && (0.0..=MAX_TURNING_SIZE).contains(&v);
        let h = self.holder;
        if !(size(h.shank_width) && size(h.shank_height) && size(h.length) && small(h.overhang)) {
            return bad(&format!("the holder's shank, length and overhang must be finite, the first three above 0, at most {MAX_TURNING_SIZE} mm"));
        }
        if !(h.cutting_edge_angle.is_finite() && (0.0..180.0).contains(&h.cutting_edge_angle) && h.cutting_edge_angle > 0.0) {
            return bad("the holder's cutting edge angle must be between 0° and 180°");
        }
        match (self.kind, self.insert, self.blade, self.thread) {
            (TurningKind::Insert, Some(i), None, None) => {
                if !(size(i.inscribed) && size(i.thickness) && small(i.nose_radius) && i.clearance.is_finite() && (0.0..45.0).contains(&i.clearance))
                {
                    return bad("the insert's inscribed circle and thickness must be above 0, its nose radius 0 or more, its clearance 0° to 45°");
                }
                if i.shape != InsertShape::R && 2.0 * i.nose_radius >= i.inscribed {
                    return bad("the insert's nose radius must be less than half its inscribed circle");
                }
                // The insert's trailing edge must leave the part behind the corner, not cut into it.
                if self.trailing_edge_angle().is_some_and(|t| t < 0.0) {
                    return bad(
                        "the holder's cutting edge angle and the insert's corner angle are more than 180° together: its trailing edge would cut into the part",
                    );
                }
            }
            (TurningKind::Groove, None, Some(b), None) => {
                if !(size(b.width) && size(b.depth) && small(b.corner_radius) && 2.0 * b.corner_radius <= b.width) {
                    return bad("the blade's width and depth must be above 0, its corner radius at most half its width");
                }
            }
            (TurningKind::Thread, None, None, Some(t)) => {
                if !(t.angle.is_finite()
                    && t.angle > 0.0
                    && t.angle < 180.0
                    && small(t.nose_radius)
                    && size(t.min_pitch)
                    && t.max_pitch >= t.min_pitch
                    && size(t.max_pitch))
                {
                    return bad(
                        "the thread profile's angle must be between 0° and 180°, its pitches above 0 and its finest no coarser than its coarsest",
                    );
                }
            }
            _ => return bad("an insert tool has an insert, a groove tool a blade and a thread tool a thread profile, and no other"),
        }
        Ok(())
    }

    /// The insert's corner angle ε, degrees, where it has one: an insert's shape's; a thread insert's profile angle.
    pub fn corner_angle(&self) -> Option<f64> {
        match self.kind {
            TurningKind::Insert => self.insert.and_then(|i| i.shape.corner_angle()),
            TurningKind::Thread => self.thread.map(|t| t.angle),
            TurningKind::Groove => Some(90.0),
        }
    }

    /// The trailing edge angle κr' = 180° − κr − ε, degrees: how steeply a profile can fall away under the tool as it feeds
    /// (`research/turning.md` §2). An insert tool's only.
    pub fn trailing_edge_angle(&self) -> Option<f64> {
        (self.kind == TurningKind::Insert).then_some(())?;
        Some(180.0 - self.holder.cutting_edge_angle - self.corner_angle()?)
    }

    /// The radius at its cutting corner, mm.
    pub fn nose_radius(&self) -> f64 {
        match self.kind {
            TurningKind::Insert => self.insert.map_or(0.0, |i| if i.shape == InsertShape::R { 0.5 * i.inscribed } else { i.nose_radius }),
            TurningKind::Groove => self.blade.map_or(0.0, |b| b.corner_radius),
            TurningKind::Thread => self.thread.map_or(0.0, |t| t.nose_radius),
        }
    }

    /// The direction from the nose's centre to the imaginary tip a control compensates by (0 to 9, `research/gcode-lathe.md`
    /// §6), in the X-up picture: 3 for an outside tool cutting toward the chuck, 2 for one inside; 4 and 1 for left-hand
    /// ones; 8 and 6 for thread tools, whose point is the middle of their end; a groove tool's left corner, as an outside
    /// right-hand tool's.
    pub fn tip_direction(&self) -> u8 {
        let left = self.hand == Hand::Left;
        match (self.kind, self.side, left) {
            (TurningKind::Thread, TurningSide::Outside, _) => 8,
            (TurningKind::Thread, TurningSide::Inside, _) => 6,
            (_, TurningSide::Outside, false) => 3,
            (_, TurningSide::Outside, true) => 4,
            (_, TurningSide::Inside, false) => 2,
            (_, TurningSide::Inside, true) => 1,
        }
    }

    /// Its ISO 1832 code, as far as the tool says it: shape, clearance letter, `M` tolerance, `G` fixing, size, thickness and
    /// nose radius in the metric form ("CNMG 120408"), and the inch form beside it where its sizes are inch ones
    /// ("CNMG 432"). An insert tool's only.
    pub fn iso_code(&self) -> Option<String> {
        let i = self.insert.filter(|_| self.kind == TurningKind::Insert)?;
        let clearance = CLEARANCES.into_iter().min_by(|a, b| (a.1 - i.clearance).abs().total_cmp(&(b.1 - i.clearance).abs())).map_or('N', |c| c.0);
        // The tolerance and the kind of hole and chip breaker are not ours to know: the usual ones, a negative insert's
        // "MG" (double-sided, with a hole) and a positive one's "MT" (screwed on through a countersunk hole).
        let usual = if clearance == 'N' { "MG" } else { "MT" };
        let head = format!("{}{}{usual}", i.shape.letter(), clearance);
        let size = (i.shape.edge_length(i.inscribed) + 1e-6).floor() as u32;
        let thick = THICKNESSES
            .iter()
            .find(|(_, mm)| (mm - i.thickness).abs() < 0.01)
            .map_or_else(|| format!("{:02}", (i.thickness + 1e-6).floor() as u32), |(code, _)| (*code).to_string());
        let nose = (10.0 * i.nose_radius).round() as u32;
        let metric = format!("{head} {size:02}{thick}{nose:02}");
        // The inch form: the inscribed circle in eighths, the thickness in sixteenths, the radius in 64ths, where each is one.
        let whole = |mm: f64, per_inch: f64| {
            let n = mm / 25.4 * per_inch;
            ((n - n.round()).abs() < 0.02 && n.round() >= 1.0).then(|| n.round() as u32)
        };
        let inch = match (whole(i.inscribed, 8.0), whole(i.thickness, 16.0), whole(i.nose_radius, 64.0)) {
            (Some(s), Some(t), Some(r)) if s < 10 && t < 10 && r < 10 => Some(format!("{head} {s}{t}{r}")),
            _ => None,
        };
        Some(match inch {
            Some(inch) => format!("{metric} / {inch}"),
            None => metric,
        })
    }

    /// The insert's (or the blade's, or the thread insert's) outline as the lathe sees it, the imaginary tip at the origin:
    /// a closed polygon, its round corners in straight pieces. The cutting corner first.
    pub fn insert_outline(&self) -> Vec<Zx> {
        let raw = match self.kind {
            TurningKind::Insert => self.insert.map(|i| insert_outline(i, self.holder.cutting_edge_angle)).unwrap_or_default(),
            TurningKind::Groove => self.blade.map(blade_outline).unwrap_or_default(),
            TurningKind::Thread => self.thread.map(|t| thread_outline(t, self.holder.shank_width.min(20.0) * 0.5)).unwrap_or_default(),
        };
        self.placed(raw)
    }

    /// The holder's outline (its head and shank, or the boring bar), as [`TurningTool::insert_outline`] places it.
    pub fn holder_outline(&self) -> Vec<Zx> {
        let h = self.holder;
        let raw = match (self.side, self.kind) {
            // A boring bar along +Z out of the bore, its axis `overhang` below the tip.
            (TurningSide::Inside, _) => {
                let (axis, r) = (h.overhang, 0.5 * h.shank_width);
                let from = 0.6 * self.reach_along();
                vec![
                    Zx { z: from, x: axis - r },
                    Zx { z: from + h.length, x: axis - r },
                    Zx { z: from + h.length, x: axis + r },
                    Zx { z: from, x: axis + r },
                ]
            }
            // An outside holder's shank up +X, its side toward the cut `overhang` behind the tip, from just above the insert.
            (TurningSide::Outside, _) => {
                // A grooving or parting blade is held at its full depth: that is how deep it reaches, with its holder above it.
                let bottom = if self.kind == TurningKind::Groove { self.reach_across() } else { 0.6 * self.reach_across() };
                let near = h.overhang;
                vec![
                    Zx { z: near, x: bottom },
                    Zx { z: near + h.shank_width, x: bottom },
                    Zx { z: near + h.shank_width, x: bottom + h.length },
                    Zx { z: near, x: bottom + h.length },
                ]
            }
        };
        self.placed(raw)
    }

    /// How far the insert reaches along Z and across X from the tip, before it is placed, mm.
    fn reach_along(&self) -> f64 {
        insert_extent(self).0
    }

    fn reach_across(&self) -> f64 {
        insert_extent(self).1
    }

    /// The centre of the nose's arc (a blade's corner's, a thread insert's point's), as [`TurningTool::insert_outline`] places
    /// it: what the toolpath's compensation offsets by the nose radius.
    pub fn nose_centre(&self) -> Zx {
        let r = self.nose_radius();
        let raw = match self.kind {
            TurningKind::Thread => Zx { z: 0.0, x: r },
            _ => Zx { z: r, x: r },
        };
        self.placed(vec![raw]).first().copied().unwrap_or_default()
    }

    /// An outline drawn for an outside right-hand tool, turned for this one's side and hand: a left-hand tool is the mirror
    /// in Z, an inside one the mirror in X.
    fn placed(&self, mut points: Vec<Zx>) -> Vec<Zx> {
        if self.hand == Hand::Left {
            points.iter_mut().for_each(|p| p.z = -p.z);
        }
        if self.side == TurningSide::Inside {
            points.iter_mut().for_each(|p| p.x = -p.x);
        }
        points
    }
}

/// The insert's extent along Z and across X from its imaginary tip, as drawn for an outside right-hand tool.
/// ISO 1832's clearance angle letters, degrees.
const CLEARANCES: [(char, f64); 9] =
    [('N', 0.0), ('A', 3.0), ('B', 5.0), ('C', 7.0), ('P', 11.0), ('D', 15.0), ('E', 20.0), ('F', 25.0), ('G', 30.0)];

/// ISO 1832's thickness symbols in the metric code, and the thickness each stands for, mm (the inch sizes they come from).
const THICKNESSES: &[(&str, f64)] = &[
    ("01", 1.59),
    ("T1", 1.98),
    ("02", 2.38),
    ("T2", 2.78),
    ("03", 3.18),
    ("T3", 3.97),
    ("04", 4.76),
    ("05", 5.56),
    ("06", 6.35),
    ("07", 7.94),
    ("09", 9.52),
];

/// What an insert's code says, read ([`read_insert_code`]): each part it gives, mm and degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InsertCode {
    pub shape: Option<InsertShape>,
    pub clearance: Option<f64>,
    pub inscribed: Option<f64>,
    pub thickness: Option<f64>,
    pub nose_radius: Option<f64>,
}

/// Reads an insert's code as it is written on its box, the inverse of [`TurningTool::iso_code`]: "CNMG 120408" (metric: the
/// edge's length in whole mm, the thickness symbol, the nose radius in tenths), "CNMG 432" or "CCMT 32.51" (inch: the
/// inscribed circle in eighths, the thickness in sixteenths, the radius in 64ths). What it cannot read it leaves out; a chip
/// breaker's suffix ("-PM") is passed over.
pub fn read_insert_code(code: &str) -> InsertCode {
    let code: String = code.split('-').next().unwrap_or_default().chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_uppercase();
    let mut read = InsertCode::default();
    let mut chars = code.chars();
    let Some(shape) = chars.next().and_then(InsertShape::of_letter) else { return read };
    read.shape = Some(shape);
    read.clearance = chars.next().and_then(|c| CLEARANCES.iter().find(|(l, _)| *l == c)).map(|(_, a)| *a);
    let rest: String = code.chars().skip(4).collect();
    let number = |s: &str| s.parse::<f64>().ok().filter(|n| n.is_finite() && *n > 0.0);
    // The inscribed circle a standard insert has, from its edge's length cut to whole mm: the nearest eighth of an inch.
    let eighths = |mm: f64| (mm * 8.0 / 25.4).round().max(1.0) * 25.4 / 8.0;
    if rest.len() == 6 && rest.is_ascii() {
        let (size, thick, nose) = (&rest[0..2], &rest[2..4], &rest[4..6]);
        read.inscribed = number(size).map(|edge| eighths(edge / shape.edge_length(1.0)));
        read.thickness = THICKNESSES.iter().find(|(c, _)| *c == thick).map(|(_, mm)| *mm);
        read.nose_radius = number(nose).map(|r| r / 10.0);
    } else if rest.chars().all(|c| c.is_ascii_digit() || c == '.') && (rest.len() == 3 || (rest.len() == 5 && rest.as_bytes().get(2) == Some(&b'.')))
    {
        let last = rest.len() - 1;
        read.inscribed = number(&rest[0..1]).map(|n| n * 25.4 / 8.0);
        read.thickness = number(&rest[1..last]).map(|n| n * 25.4 / 16.0);
        read.nose_radius = number(&rest[last..]).map(|n| n * 25.4 / 64.0);
    }
    read
}

/// `points`, a closed outline, with each point nearer than `step` to the last one kept left out, and the last ones nearer than
/// `step` to the first: an outline to draw at a scale where `step` is a pixel, with no slivers for a renderer to smooth into
/// spikes. Never fewer than three points of an outline that had them.
pub fn thinned(points: &[Zx], step: f64) -> Vec<Zx> {
    let far = |a: &Zx, b: &Zx| (a.z - b.z).hypot(a.x - b.x) >= step;
    let mut kept: Vec<Zx> = Vec::with_capacity(points.len());
    for p in points {
        if kept.last().is_none_or(|q| far(q, p)) {
            kept.push(*p);
        }
    }
    while kept.len() > 3 && kept.first().zip(kept.last()).is_some_and(|(a, b)| !far(a, b)) {
        kept.pop();
    }
    if kept.len() < 3 && points.len() >= 3 {
        return points.to_vec();
    }
    kept
}

fn insert_extent(tool: &TurningTool) -> (f64, f64) {
    let raw = match tool.kind {
        TurningKind::Insert => tool.insert.map(|i| insert_outline(i, tool.holder.cutting_edge_angle)).unwrap_or_default(),
        TurningKind::Groove => tool.blade.map(blade_outline).unwrap_or_default(),
        TurningKind::Thread => tool.thread.map(|t| thread_outline(t, tool.holder.shank_width.min(20.0) * 0.5)).unwrap_or_default(),
    };
    raw.iter().fold((0.0f64, 0.0f64), |(z, x), p| (z.max(p.z), x.max(p.x)))
}

/// A round corner of radius `r` about `centre`, from direction `from` to `to` (degrees from +Z toward +X, the way round
/// that goes anticlockwise), in straight pieces.
fn arc(centre: Zx, r: f64, from: f64, to: f64) -> Vec<Zx> {
    let mut span = to - from;
    while span < 0.0 {
        span += 360.0;
    }
    let pieces = ((span / 90.0) * ARC_PIECES as f64).ceil().max(1.0) as usize;
    // Its quarter points exactly too (the lowest, the leftmost …), so the outline touches the lines a control measures from.
    let mut angles: Vec<f64> = (0..=pieces).map(|k| from + span * k as f64 / pieces as f64).collect();
    let first_quarter = (from / 90.0).floor() as i64 + 1;
    let quarters = (first_quarter..).map(|q| q as f64 * 90.0).take_while(|a| *a < from + span);
    angles.extend(quarters.filter(|a| (a - from).abs() > 1e-9));
    angles.sort_by(f64::total_cmp);
    angles.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    angles.into_iter().map(|a| centre.along(at(a), r)).collect()
}

/// An insert's outline for an outside right-hand tool, its imaginary tip at the origin: the main cutting edge leaves the
/// corner at 180° − κr from +Z (up and back toward +Z for κr over 90°), the trailing edge at ε less than that; the corner
/// rounded by the nose radius, whose circle touches the lines through the imaginary tip along Z and along X.
fn insert_outline(i: Insert, kr: f64) -> Vec<Zx> {
    if i.shape == InsertShape::R {
        let r = 0.5 * i.inscribed;
        return arc(Zx { z: r, x: r }, r, 0.0, 360.0);
    }
    let eps = i.shape.corner_angle().unwrap_or(80.0);
    let (main, trailing) = (180.0 - kr, 180.0 - kr - eps);
    let (e1, e2) = (at(main), at(trailing));
    let l = i.shape.edge_length(i.inscribed);
    // The sharp outline from the sharp corner S at the origin: a rhombus, a triangle, a square, or a trigon's hexagon.
    let sharp: Vec<Zx> = match i.shape {
        InsertShape::T => vec![Zx::default(), Zx::default().along(e2, l), Zx::default().along(e1, l)],
        InsertShape::W => {
            // An equilateral hexagon of 80° and 160° corners: each step turns by 100°, then 20°.
            let mut points = vec![Zx::default()];
            let mut heading = trailing;
            let mut p = Zx::default();
            for k in 0..5 {
                p = p.along(at(heading), l);
                points.push(p);
                heading += if k % 2 == 0 { 20.0 } else { 100.0 };
            }
            points
        }
        _ => {
            let s = Zx::default();
            vec![s, s.along(e2, l), s.along(e2, l).along(e1, l), s.along(e1, l)]
        }
    };
    let r = i.nose_radius;
    if r <= 0.0 {
        return sharp;
    }
    // The nose: its centre on the corner's bisector, r / sin(ε/2) from S. Its arc runs round the outside of the corner, from
    // where it meets the main edge to where it meets the trailing edge: 180° − ε.
    let half = (0.5 * eps).to_radians();
    let bisector = at(0.5 * (main + trailing));
    let centre = Zx::default().along(bisector, r / half.sin());
    let mut out = arc(centre, r, main + 90.0, trailing - 90.0);
    out.extend(sharp.iter().skip(1).copied());
    // The imaginary tip (direction 3) is where the nose circle's tangents along Z and along X meet: r below and r before its
    // centre, whatever the holder's angle.
    let tip = Zx { z: centre.z - r, x: centre.x - r };
    out.into_iter().map(|p| Zx { z: p.z - tip.z, x: p.x - tip.x }).collect()
}

/// A grooving blade's end for an outside tool: its cutting edge along Z at the bottom from its left corner (the imaginary
/// tip) to its right, its sides straight up as deep as it cuts.
fn blade_outline(b: Blade) -> Vec<Zx> {
    let r = b.corner_radius.min(0.5 * b.width);
    let mut out = arc(Zx { z: r, x: r }, r, 180.0, 270.0);
    out.extend(arc(Zx { z: b.width - r, x: r }, r, 270.0, 360.0));
    out.push(Zx { z: b.width, x: b.depth });
    out.push(Zx { z: 0.0, x: b.depth });
    out
}

/// A thread insert's profile for an outside tool: its point at the bottom, the middle of its end at Z 0, its flanks at half
/// its angle each side of X, `height` high.
fn thread_outline(t: ThreadProfile, height: f64) -> Vec<Zx> {
    let half = 0.5 * t.angle;
    let (left, right) = (at(90.0 + half), at(90.0 - half));
    let r = t.nose_radius;
    // The point's round, its centre on the axis of the profile, r / sin(half) above the sharp point.
    let sharp = Zx::default();
    let centre = sharp.along(at(90.0), if r > 0.0 { r / half.to_radians().sin() } else { 0.0 });
    let mut out = if r > 0.0 { arc(centre, r, 270.0 - (90.0 - half), 270.0 + (90.0 - half)) } else { vec![sharp] };
    let reach = height / (half.to_radians().cos().max(1e-6));
    out.push(sharp.along(right, reach));
    out.push(sharp.along(left, reach));
    // The imaginary tip of a thread tool is the middle of its point: the bottom of its nose circle (the sharp point with none).
    let low = if r > 0.0 { centre.x - r } else { 0.0 };
    out.into_iter().map(|p| Zx { z: p.z, x: p.x - low }).collect()
}

#[cfg(test)]
#[path = "turning_tool_tests.rs"]
mod tests;
