//! Which of a design's tools is meant (decision 0050 of the CAM work).
//!
//! A tool's number is the machine's pocket, and two tools may have the same one: often one cutter,
//! kept as two kinds. A number that several tools have names none of them, so each of those has
//! an id, given by the design. What calls a tool is its *reference*: its id, or its number where it
//! has none. Ids start above the highest tool number, so that one value says either. A design
//! where no number is or has been shared has no ids, and is saved as it was before there were any.
//!
//! Everything that looks for a tool does it here: what could mean several is refused, and never
//! taken for the first.
use std::collections::BTreeMap;

use crate::manufacture::ManufactureData;
use crate::tool::Tool;
use crate::toolpath::MAX_TOOL_NUMBER;
use crate::{Error, Result};

/// The first id that a design gives.
pub const FIRST_TOOL_ID: u32 = MAX_TOOL_NUMBER + 1;

/// The most tools that a refusal names.
const MOST_NAMED: usize = 8;

fn bad<T>(why: String) -> Result<T> {
    Err(Error::BadValue(why))
}

impl Tool {
    /// What calls this tool in its design: its id, or its number where it has none.
    pub fn reference(&self) -> u32 {
        self.id.unwrap_or(self.number)
    }
}

impl ManufactureData {
    /// Where in `tools` the tool is that `reference` calls: by its id, or by its number where one
    /// tool alone has that.
    fn tool_place(&self, reference: u32) -> Result<usize> {
        let called = |t: &Tool| if reference < FIRST_TOOL_ID { t.number == reference } else { t.id == Some(reference) };
        let found: Vec<(usize, &Tool)> = self.tools.iter().enumerate().filter(|(_, t)| called(t)).collect();
        match found.as_slice() {
            [(place, _)] => Ok(*place),
            [] => bad(format!("the design has no tool {reference}")),
            several => {
                let each = several.iter().take(MOST_NAMED).map(|(_, t)| format!("{} for '{}'", t.reference(), t.name));
                let more = several.len().saturating_sub(MOST_NAMED);
                let more = if more > 0 { format!(" and {more} more") } else { String::new() };
                let each = each.collect::<Vec<_>>().join(", ");
                bad(format!("{} tools have the number {reference}: give the id of the one that is meant, {each}{more}", several.len()))
            }
        }
    }

    /// The tool that `reference` calls: its id, or its number where one tool alone has that. With
    /// several of that number it is refused, with their ids.
    pub fn tool(&self, reference: u32) -> Result<&Tool> {
        let place = self.tool_place(reference)?;
        self.tools.get(place).ok_or_else(|| Error::BadValue(format!("the design has no tool {reference}")))
    }

    /// The design's other tools with the number of `tool`, one of its own.
    pub fn sharing<'a>(&'a self, tool: &'a Tool) -> impl Iterator<Item = &'a Tool> {
        self.tools.iter().filter(move |t| t.number == tool.number && t.reference() != tool.reference())
    }

    /// Adds `tool`, whose number others may have, and gives its reference. Operations keep their
    /// tools: where the number was one tool's alone, that one gets an id, and what calls it changes.
    pub fn add_tool(&mut self, tool: Tool) -> Result<u32> {
        if tool.id.is_some() {
            return bad("a tool that is added has no id: its design gives it one where it needs it".into());
        }
        let place = self.tools.len();
        let mut tools = self.tools.clone();
        tools.push(tool);
        self.set_tools(tools)?;
        self.reference_at(place)
    }

    /// Puts `tool` in the place of the one that `reference` calls, whose id it keeps, and gives its
    /// reference. Its number may be another one, also one that others have: operations keep
    /// their tools.
    pub fn change_tool(&mut self, reference: u32, mut tool: Tool) -> Result<u32> {
        let place = self.tool_place(reference)?;
        let mut tools = self.tools.clone();
        let Some(slot) = tools.get_mut(place) else { return bad(format!("the design has no tool {reference}")) };
        if tool.id.is_some() && tool.id != slot.id {
            return bad("a tool keeps the id that its design gave it: leave the id out".into());
        }
        tool.id = slot.id;
        *slot = tool;
        self.set_tools(tools)?;
        self.reference_at(place)
    }

    /// Takes out the tool that `reference` calls, unless an operation uses it. Its id is not given
    /// again.
    pub fn remove_tool(&mut self, reference: u32) -> Result<()> {
        let place = self.tool_place(reference)?;
        let called = self.reference_at(place)?;
        if let Some(op) = self.setups.iter().flat_map(|s| &s.operations).find(|o| o.tool == called) {
            return bad(format!("operation {} ({}) uses tool {reference}", op.id, op.name));
        }
        self.tools = std::mem::take(&mut self.tools).into_iter().enumerate().filter(|(k, _)| *k != place).map(|(_, t)| t).collect();
        Ok(())
    }

    fn reference_at(&self, place: usize) -> Result<u32> {
        self.tools.get(place).map(Tool::reference).ok_or_else(|| Error::BadValue("the design has no such tool".into()))
    }

    /// Takes `tools` for the design's, each the same tool as the one in its place now and any more
    /// added at the end: gives an id to each that shares its number and has none, and has every
    /// operation call its own tool as it is called now. All of it, or nothing.
    pub(crate) fn set_tools(&mut self, mut tools: Vec<Tool>) -> Result<()> {
        let mut having: BTreeMap<u32, usize> = BTreeMap::new();
        for t in &tools {
            *having.entry(t.number).or_default() += 1;
        }
        let mut last = self.last_tool_id;
        for t in tools.iter_mut().filter(|t| t.id.is_none() && having.get(&t.number).is_some_and(|count| *count > 1)) {
            let Some(next) = last.map_or(Some(FIRST_TOOL_ID), |last| last.checked_add(1)) else {
                return bad("the design has given every id there is for tools that share a number".into());
            };
            (t.id, last) = (Some(next), Some(next));
        }
        // From what all of them were called to what all of them are, at once. With one tool changed
        // at a time that is the same, but where two swap their numbers, one after the other would
        // give both of their operations one tool.
        let now: BTreeMap<u32, u32> = self.tools.iter().zip(&tools).map(|(was, is)| (was.reference(), is.reference())).collect();
        for op in self.setups.iter_mut().flat_map(|s| &mut s.operations) {
            if let Some(reference) = now.get(&op.tool) {
                op.tool = *reference;
            }
        }
        (self.tools, self.last_tool_id) = (tools, last);
        Ok(())
    }

    /// Each tool, and that each is called by something that no other one is.
    pub(crate) fn check_tools(&self) -> Result<()> {
        for (i, t) in self.tools.iter().enumerate() {
            t.validate()?;
            let before = || self.tools.iter().take(i);
            if let Some(id) = t.id {
                if id < FIRST_TOOL_ID || self.last_tool_id.is_none_or(|last| id > last) {
                    return bad(format!("tool {}: the design has given no id {id}", t.number));
                }
                if before().any(|u| u.id == t.id) {
                    return bad(format!("tool id {id} is used twice in the design"));
                }
            }
            if before().any(|u| u.number == t.number && (u.id.is_none() || t.id.is_none())) {
                return bad(format!("tool number {} is used twice in the design, and not by tools that each have an id", t.number));
            }
        }
        match self.last_tool_id {
            Some(last) if last < FIRST_TOOL_ID => bad(format!("{last} is no tool id")),
            _ => Ok(()),
        }
    }
}
