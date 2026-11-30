//! `cam.library.*`: tool library files (the CAM work's tool item). A library is a JSON file of
//! tools (`solidcraft_cam::ToolLibrary`) kept anywhere the person likes, for example one per
//! machine; a design keeps its own copies (`cam.tool.*`), so a library can move or change without
//! changing a saved design. Reading compares the library with the design's copies, so the UI can
//! offer "library differs: update?"; importing with `replace` is that update.
use serde_json::Value;
use solidcraft_cam::{TOOL_LIBRARY_FORMAT, Tool, ToolLibrary};

use super::CommandSpec;
use super::cam::{load, store};
use super::cam_tools::{SHARED_NUMBERS, sharing_note};
use crate::schema::cam::{
    CamLibraryExportParams, CamLibraryExported, CamLibraryImportParams, CamLibraryImported, CamLibraryReadParams, CamLibraryTool,
    CamLibraryToolStatus, CamLibraryTools,
};
use crate::schema::{TypedContract, output_schema_for};
use crate::{Result, Session, params::bad};

/// The largest tool library file read, in bytes.
const MAX_LIBRARY_BYTES: usize = 16 * 1024 * 1024;

pub static COMMANDS: &[CommandSpec] = &[
    CommandSpec::new("cam.library.export", "Export Tool Library", crate::checked!("cam.library.export", export)).icon("export").noundo().read_only().doc_only()
        .contract(&TypedContract::<CamLibraryExportParams>::new()).output(output_schema_for::<CamLibraryExported>)
        .params("path: a .json file, name?: the library's name, overwrite?: replace an existing file (default false) → writes the design's tools as a tool library"),
    CommandSpec::new("cam.library.read", "Read Tool Library", crate::checked!("cam.library.read", read)).icon("inspect").noundo().read_only().doc_only()
        .contract(&TypedContract::<CamLibraryReadParams>::new()).output(output_schema_for::<CamLibraryTools>)
        .params("path: a tool library .json file → name, tools: [{place, number, name, kind, diameter, status: new | beside | same | differs | unclear}] against the design's tools"),
    CommandSpec::new("cam.library.import", "Import Tools", crate::checked!("cam.library.import", import)).icon("edit").doc_only()
        .contract(&TypedContract::<CamLibraryImportParams>::new()).output(output_schema_for::<CamLibraryImported>)
        .params("path, numbers? and places?: the tools to copy, by number and by place in what cam.library.read lists (default all), replace?: update design tools that differ (default false) → added, updated, same; one undoable edit"),
];

fn path(cmd: &str, value: &str) -> Result<()> {
    if value.is_empty() || value.len() > 4096 || value.chars().any(char::is_control) {
        return Err(bad(cmd, "invalid library path"));
    }
    if !value.to_ascii_lowercase().ends_with(".json") {
        return Err(bad(cmd, "a tool library is a .json file"));
    }
    solidcraft_io::vfs::check(value).map_err(|e| bad(cmd, e.to_string()))
}

fn reply(cmd: &str, value: impl serde::Serialize) -> Result<Value> {
    serde_json::to_value(value).map_err(|e| bad(cmd, e.to_string()))
}

fn read_library(cmd: &str, p: &str) -> Result<ToolLibrary> {
    path(cmd, p)?;
    let bytes = solidcraft_io::vfs::read(p, MAX_LIBRARY_BYTES).map_err(|e| bad(cmd, format!("could not read the tool library: {e}")))?;
    let text = std::str::from_utf8(&bytes).map_err(|_| bad(cmd, "the tool library is not text"))?;
    ToolLibrary::from_json(text).map_err(|e| bad(cmd, e.to_string()))
}

fn export(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.library.export";
    let p: CamLibraryExportParams = serde_json::from_value(p.clone()).map_err(|e| bad(CMD, e.to_string()))?;
    path(CMD, &p.path)?;
    let data = load(s, CMD)?;
    let library = ToolLibrary {
        format: TOOL_LIBRARY_FORMAT,
        name: p.name.unwrap_or_else(|| s.doc.name.clone()),
        tools: data.tools.iter().map(plain).collect(),
    };
    let json = library.to_json().map_err(|e| bad(CMD, e.to_string()))?;
    let bytes = json.into_bytes();
    super::cam::write_file(CMD, &p.path, &bytes, p.overwrite, "the tool library")?;
    reply(CMD, CamLibraryExported { path: p.path, tools: library.tools.len(), bytes: bytes.len() })
}

/// `tool` as a library has it: its id is its design's.
fn plain(tool: &Tool) -> Tool {
    Tool { id: None, ..tool.clone() }
}

/// What a library's tool is to the design's tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Is {
    /// The design has no tool of its number.
    New,
    /// The design has other tools of its number, and it is none of them.
    Beside,
    Same,
    /// The design's tool at this place with changes.
    Changed(usize),
    /// Which tool of the design it is can't be told.
    Unclear,
}

fn status(is: &Is) -> CamLibraryToolStatus {
    match is {
        Is::New => CamLibraryToolStatus::New,
        Is::Beside => CamLibraryToolStatus::Beside,
        Is::Same => CamLibraryToolStatus::Same,
        Is::Changed(_) => CamLibraryToolStatus::Differs,
        Is::Unclear => CamLibraryToolStatus::Unclear,
    }
}

/// What each of `library` is to the tools of `design` (decision 0050 of the CAM work). A number is
/// not enough to take one tool for another, as a program would then cut with something else. A
/// tool that is the same is the same. Of those left over, one is the design's with changes where
/// they have the number and the kind, and either the name or else the geometry: and where that
/// holds for only one of each. Each of the design's is taken for one tool at most.
fn compared(design: &[Tool], library: &[Tool]) -> Vec<Is> {
    let mut found: Vec<Option<Is>> = vec![None; library.len()];
    let mut taken = vec![false; design.len()];
    for (tool, is) in library.iter().zip(&mut found) {
        let same = design.iter().zip(&mut taken).find(|(t, taken)| !**taken && plain(t) == *tool);
        if let Some((_, taken)) = same {
            (*taken, *is) = (true, Some(Is::Same));
        }
    }
    let alike = |a: &Tool, b: &Tool| a.number == b.number && a.kind == b.kind;
    let by_name = |a: &Tool, b: &Tool| alike(a, b) && a.name == b.name;
    let by_shape = |a: &Tool, b: &Tool| alike(a, b) && a.geometry == b.geometry;
    let rules: [&dyn Fn(&Tool, &Tool) -> bool; 2] = [&by_name, &by_shape];
    for rule in rules {
        let could: Vec<Vec<usize>> = library
            .iter()
            .zip(&found)
            .map(|(tool, is)| match is {
                Some(_) => Vec::new(),
                None => design.iter().zip(&taken).enumerate().filter(|(_, (t, taken))| !**taken && rule(t, tool)).map(|(at, _)| at).collect(),
            })
            .collect();
        for (is, places) in found.iter_mut().zip(&could) {
            match places.as_slice() {
                [] => {}
                [at] if could.iter().filter(|places| places.contains(at)).count() == 1 => *is = Some(Is::Changed(*at)),
                _ => *is = Some(Is::Unclear),
            }
        }
        for at in could.into_iter().flatten() {
            if let Some(taken) = taken.get_mut(at) {
                *taken = true;
            }
        }
    }
    let numbered = |tool: &Tool| design.iter().any(|t| t.number == tool.number);
    found.into_iter().zip(library).map(|(is, tool)| is.unwrap_or(if numbered(tool) { Is::Beside } else { Is::New })).collect()
}

/// The library file at `path`, its tools compared with the design's.
fn listed(cmd: &str, design: &[solidcraft_cam::Tool], path: &str) -> Result<CamLibraryTools> {
    let library = read_library(cmd, path)?;
    let tools = library
        .tools
        .iter()
        .zip(compared(design, &library.tools))
        .enumerate()
        .map(|(place, (t, is))| CamLibraryTool {
            place,
            number: t.number,
            name: t.name.clone(),
            kind: serde_json::to_value(t.kind).unwrap_or(Value::Null),
            diameter: t.geometry.diameter,
            status: status(&is),
        })
        .collect();
    Ok(CamLibraryTools { name: library.name, tools })
}

fn read(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.library.read";
    let p: CamLibraryReadParams = serde_json::from_value(p.clone()).map_err(|e| bad(CMD, e.to_string()))?;
    let data = load(s, CMD)?;
    reply(CMD, listed(CMD, &data.tools, &p.path)?)
}

/// What `cam.library.read` gives for the library file at `path`, for the Import Tools form to
/// list while a path is typed; why not, in plain words. It reads the file and changes nothing.
pub fn manufacture_library(doc: &solidcraft_doc::Document, path: &str) -> std::result::Result<CamLibraryTools, String> {
    const CMD: &str = "cam.library.read";
    let data = super::cam::manufacture_data(doc)?;
    listed(CMD, &data.tools, path).map_err(|e| match e {
        crate::EngineError::BadParams { msg, .. } => msg,
        other => other.to_string(),
    })
}

fn import(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.library.import";
    let p: CamLibraryImportParams = serde_json::from_value(p.clone()).map_err(|e| bad(CMD, e.to_string()))?;
    let library = read_library(CMD, &p.path)?;
    if let Some(numbers) = &p.numbers
        && let Some(missing) = numbers.iter().find(|n| !library.tools.iter().any(|t| t.number == **n))
    {
        return Err(bad(CMD, format!("the library has no tool {missing}")));
    }
    if let Some(missing) = p.places.iter().flatten().find(|place| **place >= library.tools.len()) {
        return Err(bad(CMD, format!("the library has {} tools, and none at place {missing} (the first is at 0)", library.tools.len())));
    }
    let mut data = load(s, CMD)?;
    // Compared as `cam.library.read` lists them: all of them, whichever are copied.
    let found = compared(&data.tools, &library.tools);
    let (mut added, mut updated, mut same, mut notes) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut written = Vec::new();
    let copied = |place: usize, tool: &Tool| {
        p.numbers.as_ref().is_none_or(|numbers| numbers.contains(&tool.number)) && p.places.as_ref().is_none_or(|places| places.contains(&place))
    };
    for (_, (tool, is)) in library.tools.into_iter().zip(found).enumerate().filter(|(place, (tool, _))| copied(*place, tool)) {
        let number = tool.number;
        match is {
            Is::Same => same.push(number),
            Is::New | Is::Beside => {
                if !SHARED_NUMBERS && data.tools.iter().any(|t| t.number == number) {
                    return Err(bad(CMD, format!("the design already has a tool {number}")));
                }
                written.push(data.tools.len());
                data.add_tool(tool).map_err(|e| bad(CMD, e.to_string()))?;
                added.push(number);
            }
            Is::Changed(at) if p.replace => {
                // By its place, as what calls it can have changed with the tools added before.
                let reference = data.tools.get(at).map(Tool::reference).ok_or_else(|| bad(CMD, format!("the design has no tool {number}")))?;
                data.change_tool(reference, tool).map_err(|e| bad(CMD, e.to_string()))?;
                written.push(at);
                updated.push(number);
            }
            Is::Changed(_) => {
                return Err(bad(CMD, format!("the design's tool {number} differs from the library's; import it with replace to update it")));
            }
            Is::Unclear => {
                return Err(bad(
                    CMD,
                    format!(
                        "which of the design's tools is the library's tool {number} ('{}') can't be told: leave it out, and change the one that is meant with cam.tool.edit",
                        tool.name
                    ),
                ));
            }
        }
    }
    for note in written.into_iter().filter_map(|at| sharing_note(&data, data.tools.get(at)?.reference())) {
        if !notes.contains(&note) {
            notes.push(note);
        }
    }
    if !added.is_empty() || !updated.is_empty() {
        store(s, CMD, &data)?;
    }
    reply(CMD, CamLibraryImported { added, updated, same, notes })
}

#[cfg(test)]
#[path = "cam_library_tests.rs"]
mod tests;
