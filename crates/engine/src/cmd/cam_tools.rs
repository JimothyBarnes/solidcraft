//! A design's tools that share a number (decision 0050 of the CAM work): what to check where a
//! program takes them for one cutter. Which tool is meant is found by `ManufactureData::tool` alone.
use solidcraft_cam::{ManufactureData, Tool};

/// The most tools a note names.
const MOST_NAMED: usize = 8;

/// `tools` by their names.
fn named(tools: &[&Tool]) -> String {
    let names = tools.iter().take(MOST_NAMED).map(|t| format!("'{}'", t.name)).collect::<Vec<_>>().join(", ");
    if tools.len() > MOST_NAMED { format!("{names} and {} more", tools.len() - MOST_NAMED) } else { names }
}

/// What a program makes of tools that all have `number`, and what to do where that is wrong.
fn meant(number: u32) -> String {
    format!(
        "a program takes them for one cutter, with no change between them when one follows the other, and calls H{number} for all of them. If they are not one cutter, give them different numbers"
    )
}

/// What to check of `tools`, all of one number.
fn text(tools: &[&Tool]) -> Option<String> {
    let number = tools.first().filter(|_| tools.len() > 1)?.number;
    Some(format!("{} tools have the number {number} ({}): {}", tools.len(), named(tools), meant(number)))
}

/// What to check of a tool with `number` where others of the design have it, but for the one
/// called `except` (the tool itself): for its form to say as the number is typed, and for a list.
pub fn manufacture_number_note(doc: &solidcraft_doc::Document, number: u32, except: Option<u32>) -> Option<String> {
    let data = super::manufacture::manufacture_data(doc).ok()?;
    let others: Vec<&Tool> = data.tools.iter().filter(|t| t.number == number && Some(t.reference()) != except).collect();
    (!others.is_empty()).then(|| format!("The number {number} is also the number of {}: {}", named(&others), meant(number)))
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
