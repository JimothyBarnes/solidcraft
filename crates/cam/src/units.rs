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

/// `text` with the numbers in it that have more than six decimals (a length worked out, with all
/// its digits: `54.61546500581353`) to four, where that leaves something of them. Shorter ones,
/// as they were typed or meant, stay, and so do one in a name and one with an exponent.
pub fn tidied(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(|c: char| c.is_ascii_digit()) {
        let (before, from) = rest.split_at(at);
        let end = from.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(from.len());
        let (number, after) = from.split_at(end);
        out.push_str(before);
        let in_a_name = out.chars().next_back().is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '.'))
            || after.chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_');
        // A full stop after it is the sentence's, not the number's.
        let digits = number.trim_end_matches('.');
        let long = digits.split_once('.').is_some_and(|(_, decimals)| decimals.len() > 6 && !decimals.contains('.'));
        let short = digits.parse::<f64>().ok().filter(|_| long && !in_a_name).map(|value| trimmed(value, 4, 0)).filter(|text| text != "0");
        match short {
            Some(short) => {
                out.push_str(&short);
                out.push_str(number.get(digits.len()..).unwrap_or_default());
            }
            None => out.push_str(number),
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// `text` as a sentence: with a capital letter first, unless it starts with something that is no
/// word (a number, a name in quotes, a command's id), and a full stop last, where it ends with a
/// letter, a number or the end of a bracket or a quote. Given twice it is the same.
pub fn sentence(text: &str) -> String {
    let word = text.split(|c: char| c.is_whitespace()).next().unwrap_or_default();
    let word = word.trim_end_matches([',', ':', ';', '.']);
    let plain = !word.is_empty() && word.chars().all(|c| c.is_ascii_alphabetic() || matches!(c, '\'' | '-'));
    let mut out = String::with_capacity(text.len() + 1);
    let mut letters = text.chars();
    if let Some(first) = letters.next().filter(|_| plain) {
        out.push(first.to_ascii_uppercase());
        out.push_str(letters.as_str());
    } else {
        out.push_str(text);
    }
    if out.chars().next_back().is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, ')' | '\'' | '"' | '%')) {
        out.push('.');
    }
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
    fn what_is_said_is_shown_as_a_sentence_and_names_stay_as_they_are() {
        for (said, shown) in [
            ("tool 2 is a tap: check it", "Tool 2 is a tap: check it."),
            ("rest-machining, then", "Rest-machining, then."),
            ("check the depth. It is 6 mm (0.236 in)", "Check the depth. It is 6 mm (0.236 in)."),
            ("the body is 'plate'", "The body is 'plate'."),
            ("Done.", "Done."),
            ("is it?", "Is it?"),
            ("choose one:", "Choose one:"),
            // What is no word stays: a number, a name in quotes, a command, a file, and what starts with an accent.
            ("2 tools have it", "2 tools have it."),
            ("'plate' is gone", "'plate' is gone."),
            ("cam.op.edit: no", "cam.op.edit: no."),
            ("my_post.json is no post", "my_post.json is no post."),
            ("élan", "élan."),
            ("穴がありません。", "穴がありません。"),
            ("穴がありません", "穴がありません"),
            ("", ""),
            (" ", " "),
            (".", "."),
        ] {
            assert_eq!(sentence(said), shown, "{said:?}");
            assert_eq!(sentence(shown), shown, "given twice: {said:?}");
        }
        // With the inches first, the full stop is after them.
        assert_eq!(sentence(&with_inches("it is 25.4 mm")), "It is 25.4 mm (1.000 in).");
    }

    #[test]
    fn numbers_with_all_their_digits_are_tidied_and_no_others() {
        for (long, short) in [
            ("the holes go 54.61546500581353 mm deep", "the holes go 54.6155 mm deep"),
            ("-3.00000000000001 mm (12.3456789).", "-3 mm (12.3457)."),
            ("It is 1.23456789. Next 2.5000000.", "It is 1.2346. Next 2.5."),
            // Six decimals or fewer are as they were meant, and nothing becomes 0.
            ("0.000984 in, 0.0005 mm, 1000000.032", "0.000984 in, 0.0005 mm, 1000000.032"),
            ("0.00000001 mm, 0.00004999 mm", "0.00000001 mm, 0.00004999 mm"),
            // A name, an exponent, a version: not a number on its own.
            (
                "T1.23456789, 1.23456789e-7, v_1.23456789, 1.2.3456789, 1.23456789mm",
                "T1.23456789, 1.23456789e-7, v_1.23456789, 1.2.3456789, 1.23456789mm",
            ),
            ("", ""),
            ("\u{e9}1.23456789 \u{e9} 1.23456789\u{e9}", "\u{e9}1.23456789 \u{e9} 1.23456789\u{e9}"),
        ] {
            assert_eq!(tidied(long), short, "{long}");
            assert_eq!(tidied(short), short, "given twice: {long}");
        }
        for odd in ["9".repeat(5000) + ".12345678", "1.".repeat(5000), ".".repeat(5000) + "1.12345678", "1.2345678 ".repeat(2000)] {
            let tidy = tidied(&odd);
            assert_eq!(tidied(&tidy), tidy, "{}", &odd[..20]);
        }
        // And then the inches: 54.6155 / 25.4 is 2.1502.
        assert_eq!(with_inches(&tidied("54.61546500581353 mm")), "54.6155 mm (2.1502 in)");
        assert_eq!(with_inches("X 12.700 mm Y -25.400 mm Z 0.000 mm"), "X 12.700 mm (0.500 in) Y -25.400 mm (-1.000 in) Z 0.000 mm (0.000 in)");
    }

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
