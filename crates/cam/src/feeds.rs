//! Spindle speed and feeds for one operation (decision 0009): the operation's own numbers where
//! it gives them, otherwise the tool's cutting data for the setup's stock material.

use crate::tool::{Engagement, FeedWarning, Tool, ToolKind};
use crate::toolpath::MAX_FEED;
use crate::{Error, Result};

/// The generic mill's top spindle speed, rev/min (decisions 0009 and 0036): the speed a setup on
/// no machine of its own is kept to.
pub const GENERIC_MAX_RPM: f64 = 10_000.0;
/// The share of a cutting feed used to plunge when the operation gives both its numbers, so the
/// tool's data is never asked.
const TYPED_PLUNGE_FACTOR: f64 = 0.5;

/// What an operation runs at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OpFeeds {
    pub rpm: f64,
    /// Cutting feed, mm/min.
    pub feed: f64,
    /// Feed straight down, mm/min.
    pub plunge_feed: f64,
    /// Feed down a ramp, mm/min.
    pub ramp_feed: f64,
    /// Things worth showing beside the numbers (a capped spindle speed, a thin chip).
    pub notes: Vec<String>,
}

/// Speed and feeds for `tool` at `engagement` in the setup's `material` on a machine whose top
/// speed is `max_rpm`, with the operation's own `rpm` and `feed` used where given (both checked
/// by the operation). A speed given alone keeps the tool's chip: the feeds scale with it.
pub(crate) fn op_feeds(
    tool: &Tool,
    engagement: Engagement,
    material: Option<&str>,
    max_rpm: f64,
    rpm: Option<f64>,
    feed: Option<f64>,
) -> Result<OpFeeds> {
    if let (Some(rpm), Some(feed)) = (rpm, feed) {
        return Ok(OpFeeds { rpm, feed, plunge_feed: feed * TYPED_PLUNGE_FACTOR, ramp_feed: feed * TYPED_PLUNGE_FACTOR, notes: Vec::new() });
    }
    // A feed given alone, with no cutting data for the stock: the tool's own speed goes with it.
    let has_data = tool.cutting_data.iter().any(|c| c.material == material.unwrap_or(""));
    if let (None, Some(feed), Some(own)) = (rpm, feed, tool.overrides.rpm)
        && !has_data
        && tool.kind != ToolKind::Tap
    {
        tool.validate()?;
        let notes = if own > max_rpm { vec![describe(&FeedWarning::SpindleCapped { wanted: own, max: max_rpm })] } else { Vec::new() };
        let slower = feed * TYPED_PLUNGE_FACTOR;
        return Ok(OpFeeds { rpm: own.min(max_rpm), feed, plunge_feed: slower, ramp_feed: slower, notes });
    }
    let sf = tool.speeds_feeds(material.unwrap_or(""), engagement, max_rpm).map_err(|e| {
        if material.is_none() { Error::BadValue(format!("{e}: give the setup its stock material, or the operation its rpm and feed")) } else { e }
    })?;
    // Warnings about a number the operation gives itself don't apply.
    let applies = |w: &&FeedWarning| match w {
        FeedWarning::SpindleCapped { .. } => rpm.is_none(),
        FeedWarning::ChipTooThin { .. } | FeedWarning::ChipTooThick { .. } => feed.is_none(),
    };
    let notes = sf.warnings.iter().filter(applies).map(describe).collect();
    let rpm = rpm.unwrap_or(sf.rpm);
    let cutting = feed.unwrap_or(sf.feed * rpm / sf.rpm);
    let plunge_feed = cutting * sf.plunge_feed / sf.feed;
    let ramp_feed = cutting * sf.ramp_feed / sf.feed;
    if !(cutting > 0.0 && cutting <= MAX_FEED && plunge_feed > 0.0 && ramp_feed > 0.0) {
        return Err(Error::BadValue(format!("the feed {cutting} mm/min is out of range")));
    }
    Ok(OpFeeds { rpm, feed: cutting, plunge_feed, ramp_feed, notes })
}

fn describe(w: &FeedWarning) -> String {
    match *w {
        FeedWarning::SpindleCapped { wanted, max } => {
            format!("spindle speed capped at {max:.0} rpm, the top speed of the setup's machine (the tool's data asks {wanted:.0})")
        }
        FeedWarning::ChipTooThin { chip, intended } => {
            format!("the chip is {chip:.4} mm, much thinner than the {intended:.4} mm intended: the edge rubs")
        }
        FeedWarning::ChipTooThick { chip, intended } => format!("the chip is {chip:.4} mm, much thicker than the {intended:.4} mm intended"),
    }
}

#[cfg(test)]
#[path = "feeds_tests.rs"]
mod tests;
