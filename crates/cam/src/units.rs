//! Length units at the edges (UI, posts) and the tolerances CAM computations are made to.

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// Millimetres in one inch (exact by definition).
pub const MM_PER_INCH: f64 = 25.4;

/// The largest coordinate magnitude a toolpath may use, in mm (100 m): far beyond any machine,
/// small enough that arithmetic on it stays exact to well under a micron.
pub const MAX_COORDINATE: f64 = 100_000.0;

/// The default chordal tolerance in mm: how far a computed path may stray from the exact one.
pub const DEFAULT_TOLERANCE: f64 = 0.01;

/// The length unit a program or a display uses. Internally everything is millimetres.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LengthUnit {
    #[default]
    Millimetre,
    Inch,
}

impl LengthUnit {
    /// `value` in this unit, as millimetres.
    pub fn to_mm(self, value: f64) -> f64 {
        match self {
            LengthUnit::Millimetre => value,
            LengthUnit::Inch => value * MM_PER_INCH,
        }
    }

    /// `mm` millimetres, in this unit.
    pub fn from_mm(self, mm: f64) -> f64 {
        match self {
            LengthUnit::Millimetre => mm,
            LengthUnit::Inch => mm / MM_PER_INCH,
        }
    }
}

/// `text` with inches after each length and feed in it that says it is in mm: `32.75 mm deep` is
/// `32.75 mm (1.2894 in) deep`. The engine's notes and refusals are worded in mm. The mm stay, as
/// some of the numbers beside them (`X 1.000 Y 2.000`) do not say their unit and are left as they are,
/// and so are areas, volumes, and a length whose inches are there (so a text can be given twice).
pub fn with_inches(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 32);
    let mut rest = text;
    while let Some(at) = rest.find(" mm") {
        let (before, after) = rest.split_at(at);
        let after = after.get(3..).unwrap_or_default();
        out.push_str(before);
        out.push_str(" mm");
        rest = after;
        // `mm` on its own, or a feed: not `mm2`, `mm²`, `mm a turn`'s kind of thing is a length.
        let feed = after.strip_prefix("/min");
        let then = feed.unwrap_or(after);
        if then.chars().next().is_some_and(|c| c.is_alphanumeric() || matches!(c, '²' | '³' | '/' | '_')) {
            continue;
        }
        let Some(mm) = last_number(before) else { continue };
        if feed.is_some() {
            out.push_str("/min");
            rest = then;
        }
        if inches_follow(then) {
            continue;
        }
        let inches = mm / MM_PER_INCH;
        let (text, unit) = if feed.is_some() { (trimmed(inches, 1, 0), "in/min") } else { (trimmed(inches, 4, 3), "in") };
        out.push_str(&format!(" ({text} {unit})"));
    }
    out.push_str(rest);
    out
}

/// The number `text` ends with, when it is one on its own (not the end of a name).
fn last_number(text: &str) -> Option<f64> {
    let from = text.char_indices().rev().take_while(|(_, c)| c.is_ascii_digit() || *c == '.').last()?.0;
    let (before, number) = text.split_at_checked(from)?;
    let (before, sign) = match before.strip_suffix('-') {
        Some(minus) => (minus, -1.0),
        None => (before, 1.0),
    };
    if before.chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    number.parse::<f64>().ok().filter(|mm| mm.is_finite()).map(|mm| sign * mm)
}

/// Whether `text` goes on with a length or a feed in inches in brackets: ` (1.25 in)`.
fn inches_follow(text: &str) -> bool {
    let Some(inside) = text.strip_prefix(" (").and_then(|rest| rest.split_once(')')).map(|(inside, _)| inside) else { return false };
    inside.strip_suffix(" in/min").or(inside.strip_suffix(" in")).is_some_and(|number| number.parse::<f64>().is_ok())
}

/// `value` to `most` decimals, without its last zeros past `least` of them, and never `-0`.
fn trimmed(value: f64, most: usize, least: usize) -> String {
    let mut text = format!("{value:.most$}");
    for _ in least..most {
        match text.strip_suffix('0') {
            Some(shorter) => text = shorter.to_string(),
            None => break,
        }
    }
    if let Some(whole) = text.strip_suffix('.') {
        text = whole.to_string();
    }
    match text.strip_prefix('-') {
        Some(zero) if zero.chars().all(|c| matches!(c, '0' | '.')) => zero.to_string(),
        _ => text,
    }
}

/// A positive, finite tolerance in mm. The smallest allowed is a tenth of a micron, the
/// largest 10 mm: below that rounding dominates, above it the number is a mistake.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "f64", into = "f64")]
pub struct Tolerance(f64);

impl Tolerance {
    /// The smallest tolerance accepted, in mm.
    pub const MIN: f64 = 1e-4;
    /// The largest tolerance accepted, in mm.
    pub const MAX: f64 = 10.0;

    /// A tolerance of `mm` millimetres, refused outside [`Tolerance::MIN`]..=[`Tolerance::MAX`].
    pub fn new(mm: f64) -> Result<Self> {
        if !(Self::MIN..=Self::MAX).contains(&mm) {
            return Err(Error::BadValue(format!("tolerance must be between {} and {} mm, not {mm}", Self::MIN, Self::MAX)));
        }
        Ok(Self(mm))
    }

    /// The tolerance in mm.
    pub fn mm(self) -> f64 {
        self.0
    }
}

impl Default for Tolerance {
    fn default() -> Self {
        Self(DEFAULT_TOLERANCE)
    }
}

impl TryFrom<f64> for Tolerance {
    type Error = Error;
    fn try_from(mm: f64) -> Result<Self> {
        Self::new(mm)
    }
}

impl From<Tolerance> for f64 {
    fn from(t: Tolerance) -> f64 {
        t.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inches_go_after_each_length_and_feed_in_mm() {
        for (mm, both) in [
            // 32.75 / 25.4 = 1.28937, 31.75 / 25.4 = 1.25, 25.4 is an inch and 0.01 is 0.0004.
            (
                "the holes go 32.75 mm deep, past tool 6's 31.75 mm of flutes",
                "the holes go 32.75 mm (1.2894 in) deep, past tool 6's 31.75 mm (1.250 in) of flutes",
            ),
            ("25.4 mm", "25.4 mm (1.000 in)"),
            ("0.01 mm, and 0 mm.", "0.01 mm (0.0004 in), and 0 mm (0.000 in)."),
            ("(Z -5.080 mm) below", "(Z -5.080 mm (-0.200 in)) below"),
            ("-0.000 mm", "-0.000 mm (0.000 in)"),
            // Feeds: 254 / 25.4 = 10, 100 / 25.4 = 3.937.
            ("the feed 254 mm/min is out of range, 100 mm/min", "the feed 254 mm/min (10 in/min) is out of range, 100 mm/min (3.9 in/min)"),
            ("1000000 mm/min, not 1000000.032", "1000000 mm/min (39370.1 in/min), not 1000000.032"),
            // What says no unit, or another one, is as it was.
            ("X 1.000 Y 2.000", "X 1.000 Y 2.000"),
            ("5 mm2, 5 mm3, 5 mm², 5 mm³, 5 mm/rev, 5mm, mm, a mm", "5 mm2, 5 mm3, 5 mm², 5 mm³, 5 mm/rev, 5mm, mm, a mm"),
            ("T5 mm, v1.5 mm, x-3 mm, . mm, 1.2.3 mm, - mm", "T5 mm, v1.5 mm, x-3 mm, . mm, 1.2.3 mm, - mm"),
            ("", ""),
            (" mm", " mm"),
            ("\u{e9} 2.54 mm \u{e9} mm\u{e9}", "\u{e9} 2.54 mm (0.100 in) \u{e9} mm\u{e9}"),
            // Where the inches are there already.
            (
                "21336 mm/min (840 in/min) is faster than 21158 mm/min (833 in/min)",
                "21336 mm/min (840 in/min) is faster than 21158 mm/min (833 in/min)",
            ),
            ("2.54 mm (0.1 in) and 2.54 mm (wide)", "2.54 mm (0.1 in) and 2.54 mm (0.100 in) (wide)"),
        ] {
            assert_eq!(with_inches(mm), both, "{mm}");
            assert_eq!(with_inches(both), both, "given twice: {mm}");
        }
        // However long or odd, it is read, and nothing in it is lost.
        for odd in ["9".repeat(5000) + " mm", " mm".repeat(5000), "1 mm (".repeat(5000), "1 mm (2 in".repeat(5000), "-".repeat(5000) + "1 mm"] {
            let both = with_inches(&odd);
            assert!(both.len() >= odd.len() && with_inches(&both) == both, "{}", &odd[..20]);
        }
    }

    #[test]
    fn an_inch_is_exactly_25_4_mm_both_ways() {
        assert_eq!(LengthUnit::Inch.to_mm(1.0), 25.4);
        assert_eq!(LengthUnit::Inch.from_mm(254.0), 10.0);
        assert_eq!(LengthUnit::Millimetre.to_mm(3.5), 3.5);
    }

    #[test]
    fn tolerances_outside_their_range_or_not_finite_are_refused() {
        for bad in [0.0, -1.0, 1e-5, 11.0, f64::NAN, f64::INFINITY] {
            assert!(Tolerance::new(bad).is_err(), "{bad}");
        }
        assert_eq!(Tolerance::new(0.005).map(Tolerance::mm), Ok(0.005));
        assert_eq!(Tolerance::default().mm(), DEFAULT_TOLERANCE);
    }

    #[test]
    fn a_tolerance_read_from_json_is_checked() {
        assert!(serde_json::from_str::<Tolerance>("-0.1").is_err());
        assert_eq!(serde_json::from_str::<Tolerance>("0.02").map(Tolerance::mm).ok(), Some(0.02));
    }
}
