//! A design's tools that share a number (decision 0050 of the CAM work): what to check where a
//! program takes them for one cutter. Which tool is meant is found by `ManufactureData::tool` alone.
use solidcraft_cam::{ManufactureData, Tool};

/// Whether tools may share a number. Not in the app yet: its forms still find a tool by its
/// number, and could take another one of that number.
pub(super) const SHARED_NUMBERS: bool = cfg!(test);

/// The most tools a note names.
const MOST_NAMED: usize = 8;

/// What to check of `tools`, all of one number.
fn text(tools: &[&Tool]) -> Option<String> {
    let number = tools.first().filter(|_| tools.len() > 1)?.number;
    let mut names = tools.iter().take(MOST_NAMED).map(|t| format!("'{}'", t.name)).collect::<Vec<_>>().join(", ");
    if tools.len() > MOST_NAMED {
        names += &format!(" and {} more", tools.len() - MOST_NAMED);
    }
    Some(format!(
        "{} tools have the number {number} ({names}): a program takes them for one cutter, with no change between them when one follows the other, and calls H{number} for all of them. If they are not one cutter, give them different numbers",
        tools.len()
    ))
}

/// What to check of the tool called `reference` where others of the design have its number: in an
/// operation's form and toolpath, and where a tool is made or changed.
pub(super) fn sharing_note(d: &ManufactureData, reference: u32) -> Option<String> {
    let tool = d.tool(reference).ok()?;
    text(&std::iter::once(tool).chain(d.sharing(tool)).collect::<Vec<_>>())
}

/// What to check of a program or a sheet whose operations use the tools called `used`: once for
/// each number that more than one of them has.
pub(super) fn shared_notes(d: &ManufactureData, used: &[u32]) -> Vec<String> {
    let mut by_number: std::collections::BTreeMap<u32, Vec<&Tool>> = Default::default();
    for tool in d.tools.iter().filter(|t| used.contains(&t.reference())) {
        by_number.entry(tool.number).or_default().push(tool);
    }
    by_number.values().filter_map(|tools| text(tools)).collect()
}
