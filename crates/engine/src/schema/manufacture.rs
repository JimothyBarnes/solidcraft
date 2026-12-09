//! Typed contracts for the `cam.*` commands: the Manufacture data a design keeps under
//! `plugins/solidcraft-cam/` (decision 0006 of the CAM work) and posting it as G-code. Tools,
//! toolpaths, WCS, stock and safe heights travel as JSON in `solidcraft_cam`'s own shapes (a tool
//! as in a tool library file, a toolpath as `{start, moves}`), checked as hostile input there.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Read the design's Manufacture data.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamDataParams {}

/// The design's Manufacture data: `{format, tools, setups}`, empty when it has none.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamData {
    pub data: Value,
    pub setups: usize,
    pub tools: usize,
    pub operations: usize,
}

/// Add a tool to the design's tools.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamToolCreateParams {
    /// A tool as in a tool library file. Another tool may have its number: that is noted.
    pub tool: Value,
}

/// Replace one of the design's tools.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamToolEditParams {
    /// The number of the tool to replace, or its id where its number is shared.
    pub number: u32,
    /// The new tool, which keeps the old one's id and operations, also with another number.
    pub tool: Value,
}

/// Remove one of the design's tools. Refused while an operation uses it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamToolDeleteParams {
    /// Its number, or its id where its number is shared.
    pub number: u32,
}

/// What a tool command left.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamToolWritten {
    pub number: u32,
    /// What commands call the tool by from now on: its number, or its id where its number is or
    /// has been shared. None for a tool that was deleted.
    pub reference: Option<u32>,
    /// How many tools the design has now.
    pub tools: usize,
    /// What to check, where other tools have its number.
    pub notes: Vec<String>,
}

/// List the design's tools.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamToolListParams {
    /// Words to look for in a tool's number (`T3`), name, kind and diameter: every word must be
    /// found, in any case. None, or no words, lists every tool.
    #[serde(default)]
    pub search: Option<String>,
}

/// One of the design's tools, as a list shows it; lengths in mm.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct ToolRow {
    /// What commands call it by: its number, or its id where its number is or has been shared.
    pub reference: u32,
    pub number: u32,
    pub name: String,
    /// Its kind as a tool file names it (`flat_end_mill`).
    pub kind: String,
    pub diameter: f64,
    pub flutes: u32,
    pub flute_length: f64,
    pub overall_length: f64,
    /// How far it sticks out of its holder.
    pub stick_out: f64,
    /// How many of the design's operations use it: a tool in use can't be deleted.
    pub operations: usize,
}

/// The design's tools that were asked for, by number.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamToolList {
    pub tools: Vec<ToolRow>,
    /// How many tools the design has, listed or not.
    pub of: usize,
}

/// Create a setup. Every field is optional; the defaults are the usual vise setup: stock 1 mm
/// over the model on the sides and the top, WCS at the top centre of the stock with the model's
/// axes, G54, clearance 25 mm and retract 5 mm above the stock.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamSetupCreateParams {
    #[serde(default)]
    pub name: Option<String>,
    /// The machine it is on: generic_mill (the default: speeds to 10 000 rev/min) or haas_vf4ss (to
    /// 12 000).
    #[serde(default)]
    pub machine: Option<String>,
    /// The stock's material, as the tools' cutting data names it (`aluminium`); feeds come from
    /// it. An empty string clears it.
    #[serde(default)]
    pub material: Option<String>,
    /// `{origin, orientation}` as in the Manufacture data. The origin can also be `{kind: select}`
    /// with one thing it is to follow as the model changes: `corner: [x, y, z]` a corner of a
    /// solid, or `edge: [x, y, z]` a point on an edge (a round one's center, a straight one's
    /// middle), in model coordinates (mm), with `body` where bodies touch; or `sketch` and
    /// `point`, a sketch's feature id and its point's id. It is kept as a `model_point`.
    #[serde(default)]
    pub wcs: Option<Value>,
    /// 1 to 6 for G54 to G59.
    #[serde(default)]
    pub work_offset: Option<u8>,
    /// `{kind: relative_box | fixed_box | relative_cylinder | from_body | from_setup, …}`.
    #[serde(default)]
    pub stock: Option<Value>,
    /// The bodies to machine, by stable name (none: every visible body).
    #[serde(default)]
    pub model_bodies: Option<Vec<String>>,
    /// Bodies to keep clear of, by stable name.
    #[serde(default)]
    pub fixture_bodies: Option<Vec<String>>,
    /// `{clearance, retract}` in mm above the stock top.
    #[serde(default)]
    pub safe_heights: Option<Value>,
}

/// Change a setup: the fields given replace the setup's.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamSetupEditParams {
    /// The setup's id (`setup-1`, …).
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub machine: Option<String>,
    /// The stock's material, as the tools' cutting data names it (`aluminium`); feeds come from
    /// it. An empty string clears it.
    #[serde(default)]
    pub material: Option<String>,
    #[serde(default)]
    pub wcs: Option<Value>,
    #[serde(default)]
    pub work_offset: Option<u8>,
    #[serde(default)]
    pub stock: Option<Value>,
    #[serde(default)]
    pub model_bodies: Option<Vec<String>>,
    #[serde(default)]
    pub fixture_bodies: Option<Vec<String>>,
    #[serde(default)]
    pub safe_heights: Option<Value>,
}

/// Delete a setup and its operations. Refused while a later setup takes its stock from it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamSetupDeleteParams {
    pub id: String,
}

/// Measure a setup on the model: its stock box, work coordinate system and safe heights.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamSetupMeasureParams {
    pub id: String,
}

/// A setup placed on the model, measured on the bodies' exact boxes (never a display mesh).
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamSetupMeasured {
    pub id: String,
    /// The bodies measured: the setup's model bodies, or every visible body when it lists none.
    pub bodies: Vec<String>,
    /// Their box in model coordinates: `{min: [x, y, z], max: [x, y, z]}`, mm.
    pub model_box: Value,
    /// `{origin, x_axis, y_axis, z_axis}` in model coordinates, then `model` and `stock` boxes and
    /// `clearance_z`, `retract_z` in the WCS, mm.
    pub placement: Value,
    /// What to check about it: a work origin selected on the model that has moved and was found by
    /// its shape.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// Find the holes a setup can drill.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamSetupHolesParams {
    pub id: String,
}

/// How a hole ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HoleBottom {
    /// It comes out of the part.
    Through,
    /// A flat floor at the end of its wall.
    Flat,
    /// A drill's point below the end of its wall.
    Point,
}

/// Holes of one diameter, one top and one depth, in a setup's WCS, mm.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct HoleGroup {
    pub diameter: f64,
    /// The Z of the upper end of the holes' walls.
    pub top: f64,
    /// The length of the walls down from there.
    pub depth: f64,
    pub bottom: HoleBottom,
    /// The holes' centres, `[x, y]`.
    pub holes: Vec<[f64; 2]>,
}

/// The holes of a setup's bodies that open along its Z, found on their exact faces (never a
/// display mesh) and grouped, the group with the most holes first.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamSetupHoles {
    pub id: String,
    /// How many holes there are in all.
    pub holes: usize,
    pub groups: Vec<HoleGroup>,
}

/// Read the outline of a setup's bodies at a height.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamSetupOutlineParams {
    pub id: String,
    /// The height, as Z in the setup's WCS; left out, or below the model, the model's bottom.
    #[serde(default)]
    pub z: Option<f64>,
}

/// One closed loop of an outline, in a setup's WCS, mm.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct OutlineLoop {
    /// Its lines and arcs in order, counter-clockwise, as a sketch profile writes them: `{type:
    /// line, a: [x, y], b: [x, y]}` or `{type: arc, center: [x, y], radius, start, sweep}` (angles
    /// in radians, a positive sweep counter-clockwise).
    pub segments: Value,
    pub length: f64,
    /// The area it encloses.
    pub area: f64,
    /// The box round it, `[x, y]` of its least and greatest corners.
    pub min: [f64; 2],
    pub max: [f64; 2],
}

/// The outline of a setup's bodies at a height: the outer loop of every piece of their section
/// there, read from their exact faces (never a display mesh). What a contour goes round.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamSetupOutline {
    pub id: String,
    /// The Z the outline was read at.
    pub z: f64,
    pub loops: Vec<OutlineLoop>,
}

/// Find the closed pockets a setup can cut.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamSetupPocketsParams {
    pub id: String,
}

/// A pocket of a setup's bodies, in the setup's WCS, mm.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct FoundPocket {
    /// A point on its floor, `[x, y]`: what a pocket operation names it by.
    pub at: [f64; 2],
    /// The Z of its floor.
    pub floor: f64,
    /// How far its floor is below the part's top.
    pub depth: f64,
    /// About how far across the widest circle that fits in it is (from a search, never more than
    /// what fits): a tool must be narrower.
    pub widest: f64,
    /// About how wide a tool can be and still pass everywhere in it: through its necks, and
    /// between its islands and its walls. A wider tool that fits clears only part of it.
    pub passes: f64,
    /// The sizes along X and Y of the box round its wall.
    pub size: [f64; 2],
    /// How many islands stand in it.
    pub islands: usize,
    /// The area of the air above its floor, the islands taken out. Of a pocket open at a side,
    /// the area within its floor's outline.
    pub area: f64,
    /// Whether it is open at a side (a step, a shoulder, a channel open at an end, the floor
    /// round a boss): it has no wall all round, and is cut in passes along the walls it has.
    /// Then `widest` and `passes` are how wide a tool can be and still go along them: twice
    /// the furthest a place on its floor is from them where something stands across from them
    /// (a channel's other wall), and 100 000 (no limit) where nothing does. `islands` is what
    /// stands on its floor.
    pub open: bool,
}

/// The closed pockets of a setup's bodies, found on their exact faces (never a display mesh): a
/// flat floor facing up, walls all round, and nothing seen over it from places along its wall
/// (a pocket is checked exactly, for a fillet at the foot of its walls too, when it is cut).
/// The largest first.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamSetupPockets {
    pub id: String,
    pub pockets: Vec<FoundPocket>,
}

/// Find the openings a setup has for an inside contour.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamSetupOpeningsParams {
    pub id: String,
}

/// An opening of a setup's bodies that an inside contour can go round, in the setup's WCS, mm.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct FoundOpening {
    /// A point in it, `[x, y]`: what an inside contour names it by.
    pub at: [f64; 2],
    /// The Z a contour round its inside goes down to unless told otherwise: the part's bottom
    /// for an opening through it, else its floor.
    pub bottom: f64,
    /// Whether it goes through the part.
    pub through: bool,
    /// How far that bottom is below the part's top.
    pub depth: f64,
    /// About how far across the widest circle that fits in it is (from a search, never more than
    /// what fits): a tool must be narrower.
    pub widest: f64,
    /// The sizes along X and Y of the box round its wall.
    pub size: [f64; 2],
    /// Its diameter, when its wall is a circle.
    pub diameter: Option<f64>,
    /// How many things stand in it, which the tool goes round too.
    pub islands: usize,
    /// The area within its wall, what stands in it taken out.
    pub area: f64,
}

/// The openings of a setup's bodies, found on their exact faces (never a display mesh): the
/// ones through the part first, then the closed pockets (it is their walls a contour goes
/// round), each kind the largest first. Nothing was seen over any of them from places along its
/// wall; an opening is checked exactly when it is cut.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamSetupOpenings {
    pub id: String,
    pub openings: Vec<FoundOpening>,
}

/// Find the slots a setup has.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamSetupSlotsParams {
    pub id: String,
}

/// A slot of a setup's bodies, in the setup's WCS, mm.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct FoundSlot {
    /// A point in it, `[x, y]`: what a slot operation names it by.
    pub at: [f64; 2],
    /// The Z a slot operation cuts it down to unless told otherwise: the part's bottom for a
    /// slot through it, else its floor.
    pub bottom: f64,
    /// Whether it goes through the part.
    pub through: bool,
    /// How far its bottom is below the part's top.
    pub depth: f64,
    /// How wide it is: a tool must be no wider.
    pub width: f64,
    /// How long its middle line is, from the centre of one end to the centre of the other.
    pub length: f64,
    /// Whether its middle line is an arc (its sides arcs about one centre), not a straight line.
    pub curved: bool,
}

/// The slots of a setup's bodies, found on their exact faces (never a display mesh): its
/// openings through the part and its closed pockets that have two half-round ends as wide as
/// themselves with straight sides, or arcs about one centre, between them. The ones through the
/// part first, each kind the largest first.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamSetupSlots {
    pub id: String,
    pub slots: Vec<FoundSlot>,
}

/// What a setup command left.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamSetupWritten {
    pub id: String,
    /// How many setups the design has now.
    pub setups: usize,
}

/// Add a hand-made toolpath operation to a setup.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpManualParams {
    /// The setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers.
    pub tool: u32,
    /// `{start: [x, y, z], moves: [{kind: rapid | linear | arc | dwell | tool_change | spindle |
    /// spindle_stop | coolant | drill, …}]}`, points as `[x, y, z]` in mm, feeds in mm/min. A
    /// `drill` is one hole: `{to, r, retract, cycle: {type: drill, dwell} | {type: peck | chip_break,
    /// peck}, feed}`.
    pub toolpath: Value,
}

/// Delete an operation.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpDeleteParams {
    /// The operation's id (`op-1`, …).
    pub id: String,
}

/// Move an operation to another place in its setup's order.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpMoveParams {
    /// The operation's id (`op-1`, …).
    pub id: String,
    /// Its place among its setup's operations, counted from 0; past the end is the end.
    pub to: usize,
}

/// Add a copy of an operation right after it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpDuplicateParams {
    /// The operation's id (`op-1`, …).
    pub id: String,
    /// The copy's name; when not given, the operation's with the first of (2), (3), … that
    /// its setup does not have yet.
    #[serde(default)]
    pub name: Option<String>,
}

/// Change an operation: the fields given replace the operation's.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpEditParams {
    /// The operation's id (`op-1`, …).
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers, of a kind the operation can use.
    #[serde(default)]
    pub tool: Option<u32>,
    /// Leave the operation out of toolpaths and programs (true), or put it back (false).
    #[serde(default)]
    pub suppressed: Option<bool>,
    /// A drill operation's parameters, whole, as `cam.op.drill` takes them.
    #[serde(default)]
    pub drill: Option<Value>,
    /// A facing operation's parameters, whole, as `cam.op.face` takes them.
    #[serde(default)]
    pub face: Option<Value>,
    /// A contour operation's parameters, whole, as `cam.op.contour` takes them.
    #[serde(default)]
    pub contour: Option<Value>,
    /// A pocket operation's parameters, whole, as `cam.op.pocket` takes them.
    #[serde(default)]
    pub pocket: Option<Value>,
    /// A slot operation's parameters, whole, as `cam.op.slot` takes them.
    #[serde(default)]
    pub slot: Option<Value>,
    /// An engraving's parameters, whole, as `cam.op.engrave` takes them.
    #[serde(default)]
    pub engrave: Option<Value>,
    /// A thread mill operation's parameters, whole, as `cam.op.thread` takes them.
    #[serde(default)]
    pub thread: Option<Value>,
    /// Face on a lathe's parameters, whole, as `cam.op.turn_face` takes them.
    #[serde(default)]
    pub turn_face: Option<Value>,
    /// Rough on a lathe's parameters, whole, as `cam.op.turn_rough` takes them.
    #[serde(default)]
    pub turn_rough: Option<Value>,
    /// Finish on a lathe's parameters, whole, as `cam.op.turn_finish` takes them.
    #[serde(default)]
    pub turn_finish: Option<Value>,
    /// Groove on a lathe's parameters, whole, as `cam.op.turn_groove` takes them.
    #[serde(default)]
    pub turn_groove: Option<Value>,
    /// Part-off on a lathe's parameters, whole, as `cam.op.turn_part_off` takes them.
    #[serde(default)]
    pub turn_part_off: Option<Value>,
    /// Thread on a lathe's parameters, whole, as `cam.op.turn_thread` takes them.
    #[serde(default)]
    pub turn_thread: Option<Value>,
    /// Drill on a lathe's parameters, whole, as `cam.op.turn_drill` takes them.
    #[serde(default)]
    pub turn_drill: Option<Value>,
    /// Bore on a lathe's parameters, whole, as `cam.op.turn_bore` takes them.
    #[serde(default)]
    pub turn_bore: Option<Value>,
    /// 3D Rough's parameters, whole, as `cam.op.rough3d` takes them.
    #[serde(default)]
    pub rough3d: Option<Value>,
    /// Waterline's parameters, whole, as `cam.op.waterline` takes them.
    #[serde(default)]
    pub waterline: Option<Value>,
    /// A chamfer's parameters, whole, as `cam.op.chamfer` takes them.
    #[serde(default)]
    pub chamfer: Option<Value>,
    /// A hand-made operation's toolpath, whole, as `cam.op.manual` takes it.
    #[serde(default)]
    pub toolpath: Option<Value>,
    /// The operation's heights (decision 0037 of the CAM work): `{clearance?, retract?, top?,
    /// bottom?}`, each `{from?: setup | stock_top | stock_bottom | model_top | model_bottom | feature
    /// (default) | point | z, offset?: mm up, at?: [x, y, z] the point picked, in model
    /// coordinates}`; a height not given is the operation's own.
    #[serde(default)]
    pub heights: Option<Value>,
}

/// Add a drill operation to a setup (decision 0009 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpDrillParams {
    /// The setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: any tool may drill, and one not made to is warned of.
    pub tool: u32,
    /// `{holes: [[x, y], …] in the WCS from one top | picked: [[x, y, z], …] a point on each
    /// hole's wall or floor in model coordinates, holes of any size each from its own top (to its
    /// own bottom unless a depth is given) | points: [[x, y, z], …] in model coordinates, each
    /// drilled from its own height, depth, cycle: {type: drill, dwell} | {type: peck |
    /// chip_break, peck} | {type: ream, dwell} (fed in and fed back out, for a reamer) | {type:
    /// tap, pitch} (with a tap, at its own pitch; it takes a speed and no feed),
    /// order?: nearest | as_given, top?: Z (holes only; default the model's top), depth_to?:
    /// tip | full_diameter, r_above?: mm above the top (default the setup's retract), between?:
    /// r_plane | clearance, rpm?, feed?}`, mm and mm/min.
    pub drill: Value,
    /// The operation's heights (decision 0037 of the CAM work): `{clearance?, retract?, top?,
    /// bottom?}`, each `{from?: setup | stock_top | stock_bottom | model_top | model_bottom | feature
    /// (default) | point | z, offset?: mm up, at?: [x, y, z] the point picked, in model
    /// coordinates}`; a height not given is the operation's own.
    #[serde(default)]
    pub heights: Option<Value>,
}

/// Add a facing operation to a setup (decision 0010 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpFaceParams {
    /// The setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: a face mill, flat end mill or bull-nose end mill.
    pub tool: u32,
    /// `{top?: Z (default the stock top), bottom?: Z (default the model's top), stepdown?: mm
    /// (default one level), stepover?: mm (default 70% of the tool's diameter), clear?: mm past the
    /// stock (default 2), pattern?: zig_zag | one_way, rpm?, feed?}`; every field has a default.
    #[serde(default)]
    pub face: Option<Value>,
    /// The operation's heights (decision 0037 of the CAM work): `{clearance?, retract?, top?,
    /// bottom?}`, each `{from?: setup | stock_top | stock_bottom | model_top | model_bottom | feature
    /// (default) | point | z, offset?: mm up, at?: [x, y, z] the point picked, in model
    /// coordinates}`; a height not given is the operation's own.
    #[serde(default)]
    pub heights: Option<Value>,
}

/// Add Face on a lathe to a turning setup (decision 0078 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpTurnFaceParams {
    /// The turning setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: a lathe's turning insert that cuts outside.
    pub tool: u32,
    /// `{step?: mm a roughing pass (default 1), finish_step?: mm the last (default 0.2, 0 for none), leave?: mm on the face
    /// (default 0), past_centre?: mm past the axis (default the nose radius), clearance?: mm above the bar and before its
    /// face (default 2), top_speed?: rev/min (default the machine's or 3000, the lower), surface_speed?: m/min,
    /// feed_per_rev?: mm (default the tool's)}`; every field has a default.
    #[serde(default)]
    pub turn_face: Option<Value>,
}

/// Add Rough (outside) on a lathe to a turning setup (decision 0079 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpTurnRoughParams {
    /// The turning setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: a lathe's turning insert that cuts outside.
    pub tool: u32,
    /// `{depth?: mm a side (default 2), leave_x?: mm on the diameters, a radius (0.2), leave_z?: mm on the faces (0.1),
    /// pull_off?: mm at 45° (0.5), clearance?: mm above the bar and before its face (2), stop_z?: Z (the part's back),
    /// profile_pass?: bool (true), top_speed?, surface_speed?, feed_per_rev?}`; every field has a default.
    #[serde(default)]
    pub turn_rough: Option<Value>,
}

/// Add Finish (outside) on a lathe to a turning setup (decision 0079 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpTurnFinishParams {
    /// The turning setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: a lathe's turning insert that cuts outside.
    pub tool: u32,
    /// `{clearance?: mm (2), pull_off?: mm at 45° (0.5), stop_z?: Z (the part's back), top_speed?, surface_speed?,
    /// feed_per_rev?}`; every field has a default.
    #[serde(default)]
    pub turn_finish: Option<Value>,
}

/// Add Groove (outside) on a lathe to a turning setup (decision 0081 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpTurnGrooveParams {
    /// The turning setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: a lathe's grooving blade that cuts outside.
    pub tool: u32,
    /// `{peck?: mm (none), dwell?: s at the floor (none), clearance?: mm (2), top_speed?, surface_speed?, feed_per_rev?}`.
    #[serde(default)]
    pub turn_groove: Option<Value>,
}

/// Add Part-off on a lathe to a turning setup (decision 0081 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpTurnPartOffParams {
    /// The turning setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: a lathe's grooving or parting blade that cuts outside.
    pub tool: u32,
    /// `{stop_short?: mm short of the centre (none: through, past it by the blade's corner), slow_from?: mm from the centre
    /// (2), slow_feed?: share of the feed there (0.5), chamfer?: mm, 45° on the back edge first (none), clearance?,
    /// top_speed?, surface_speed?, feed_per_rev?}`.
    #[serde(default)]
    pub turn_part_off: Option<Value>,
}

/// Add 3D Rough (Z-level roughing) to a milling setup (decision 0084 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpRough3dParams {
    /// The milling setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: a flat end mill.
    pub tool: u32,
    /// `{top?, bottom?, stepdown?, stepover?, leave?, leave_floor?, direction?, ramp_angle?, rpm?, feed?}`.
    #[serde(default)]
    pub rough3d: Option<Value>,
}

/// Add Waterline (finishing a level at a time) to a milling setup (decision 0086 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpWaterlineParams {
    /// The milling setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: a flat end mill.
    pub tool: u32,
    /// `{top?, bottom?, stepdown?, leave?, direction?, lead?, rpm?, feed?}`.
    #[serde(default)]
    pub waterline: Option<Value>,
}

/// Add Bore (ID) on a lathe to a turning setup (decision 0083 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpTurnBoreParams {
    /// The turning setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: a boring bar.
    pub tool: u32,
    /// `{depth?, leave_x?, leave_z?, finish?, start_diameter?, pull_off?, clearance?, stop_z?, surface_speed?, top_speed?,
    /// feed_per_rev?}`.
    #[serde(default)]
    pub turn_bore: Option<Value>,
}

/// Add Drill on a lathe (on the spindle's axis) to a turning setup (decision 0083 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpTurnDrillParams {
    /// The turning setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: a drill, spot drill or reamer.
    pub tool: u32,
    /// `{tip_z?: where its tip goes (none: to the model's hole on the axis), cycle?: {type: drill|peck|chip_break|ream, ...},
    /// clearance?, surface_speed?, top_speed?, feed_per_rev?}`.
    #[serde(default)]
    pub turn_drill: Option<Value>,
}

/// Add Thread (outside) on a lathe to a turning setup (decision 0082 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpTurnThreadParams {
    /// The turning setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: a lathe's thread insert that cuts outside.
    pub tool: u32,
    /// `{feature?: the model's Thread feature id, or major?, pitch?, z_start?, z_end?, left_hand?, starts? typed; passes?,
    /// first_depth?, spring_passes?, infeed?: flank|radial, pull_out?, run_in? (leads), clearance?, surface_speed?,
    /// top_speed?}`.
    #[serde(default)]
    pub turn_thread: Option<Value>,
}

/// Add a contour operation to a setup (decision 0013 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpContourParams {
    /// The setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: a flat or bull-nose end mill.
    pub tool: u32,
    /// `{top?: Z (default the stock top), bottom?: Z (default the model's bottom), stepdown?: mm
    /// (default half the tool's diameter), leave?: mm of stock left on the wall (default 0),
    /// direction?: climb | conventional, clear?: mm past the stock where the tool goes down
    /// (default 2), lead?: mm, the radius of the arcs on to the wall and off it (default a tenth
    /// of the tool's diameter; 0 for straight in and out), tabs?: {count, width?: mm (default 6),
    /// height?: mm above the bottom (default 2)} bridges of stock left round each part (default
    /// none), passes?: how many passes sideways the tool takes at each level, the one furthest
    /// from the wall first and the last on it (outside only, and without tabs; default 1),
    /// stepover?: mm between them (default four tenths of the tool's diameter),
    /// side?: outside | inside (default outside), openings?: [[x, y], …] (inside: a point
    /// in each opening to go round, in the WCS), ramp_angle?: radians (inside: the way down
    /// along the wall, default 3 degrees), rpm?, feed?}`; every field has a default.
    #[serde(default)]
    pub contour: Option<Value>,
    /// The operation's heights (decision 0037 of the CAM work): `{clearance?, retract?, top?,
    /// bottom?}`, each `{from?: setup | stock_top | stock_bottom | model_top | model_bottom | feature
    /// (default) | point | z, offset?: mm up, at?: [x, y, z] the point picked, in model
    /// coordinates}`; a height not given is the operation's own.
    #[serde(default)]
    pub heights: Option<Value>,
}

/// Add a pocket operation to a setup (decision 0014 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpPocketParams {
    /// The setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: a flat or bull-nose end mill that fits the pockets.
    pub tool: u32,
    /// `{pockets: [[x, y], …] a point on the floor of each pocket, in the WCS (as
    /// `cam.setup.pockets` gives them), or edges: [[x, y, z], …] a point on an edge of each
    /// closed chain of level edges to cut inside, in model coordinates (decision 0041 of the CAM
    /// work: each chain a pocket's wall, cut down to its own height or the heights' bottom, round
    /// what of the part stands in it; a chain inside another and not below it is an island of
    /// it), top?: Z (default the stock top), stepdown?: mm (default
    /// half the tool's diameter), stepover?: mm (default 40% of the tool's diameter, at most
    /// half), leave?: mm of stock left on the walls (default 0), finish?: mm the rings leave on
    /// the walls for one last pass along them to take, after the last level (default 0: no
    /// finishing pass), rest?: mm, the diameter of a wider tool that cut the pocket before (only
    /// what it could not reach is cut), direction?: climb | conventional, ramp_angle?: radians
    /// (default 3 degrees), rpm?, feed?}`.
    pub pocket: Value,
    /// The operation's heights (decision 0037 of the CAM work): `{clearance?, retract?, top?,
    /// bottom?}`, each `{from?: setup | stock_top | stock_bottom | model_top | model_bottom | feature
    /// (default) | point | z, offset?: mm up, at?: [x, y, z] the point picked, in model
    /// coordinates}`; a height not given is the operation's own.
    #[serde(default)]
    pub heights: Option<Value>,
}

/// Add a slot operation to a setup (decision 0026 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpSlotParams {
    /// The setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: a flat or bull-nose end mill no wider than the slots.
    pub tool: u32,
    /// `{slots: [[x, y], …] a point in each slot, in the WCS (as `cam.setup.slots` gives
    /// them), top?: Z (default the stock top), bottom?: Z (default each slot's own floor, or
    /// the part's bottom where it goes through), stepdown?: mm (default half the tool's
    /// diameter), ramp_angle?: radians (default 3 degrees), rpm?, feed?}`.
    pub slot: Value,
    /// The operation's heights (decision 0037 of the CAM work): `{clearance?, retract?, top?,
    /// bottom?}`, each `{from?: setup | stock_top | stock_bottom | model_top | model_bottom | feature
    /// (default) | point | z, offset?: mm up, at?: [x, y, z] the point picked, in model
    /// coordinates}`; a height not given is the operation's own.
    #[serde(default)]
    pub heights: Option<Value>,
}

/// Add an engraving to a setup (decision 0032 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpEngraveParams {
    /// The setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: an engraving tool, a chamfer mill, a spot drill or an
    /// end mill.
    pub tool: u32,
    /// `{sketch: the name of the sketch whose drawn curves are followed (its text too), depth?:
    /// mm below the surface (default 0.2), top?: Z of the surface in the WCS (default the
    /// sketch's own plane), rpm?, feed?}`.
    pub engrave: Value,
    /// The operation's heights (decision 0037 of the CAM work): `{clearance?, retract?, top?,
    /// bottom?}`, each `{from?: setup | stock_top | stock_bottom | model_top | model_bottom | feature
    /// (default) | point | z, offset?: mm up, at?: [x, y, z] the point picked, in model
    /// coordinates}`; a height not given is the operation's own.
    #[serde(default)]
    pub heights: Option<Value>,
}

/// Add a thread mill operation to a setup (decision 0034 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpThreadParams {
    /// The setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: a thread mill narrower than the drilled holes.
    pub tool: u32,
    /// `{holes: [[x, y], …] the middle of each hole in the WCS, diameter: mm, the thread's major
    /// diameter (10 for M10), depth: mm of thread down from the top, pitch?: mm (default the
    /// tool's), top?: Z of the holes' top (default the model's top), hand?: right (default) |
    /// left, passes?: how many passes its depth is taken in (default 2), rpm?, feed?: mm/min
    /// at the cutting edge}`.
    pub thread: Value,
    /// The operation's heights (decision 0037 of the CAM work): `{clearance?, retract?, top?,
    /// bottom?}`, each `{from?: setup | stock_top | stock_bottom | model_top | model_bottom | feature
    /// (default) | point | z, offset?: mm up, at?: [x, y, z] the point picked, in model
    /// coordinates}`; a height not given is the operation's own.
    #[serde(default)]
    pub heights: Option<Value>,
}

/// A sketch an engraving can follow in a setup: one whose plane faces the tool.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct FoundSketch {
    pub name: String,
    /// How many pieces of curve it comes to, and how long they are together, mm.
    pub pieces: usize,
    pub length: f64,
    /// The Z of its plane in the setup's WCS.
    pub z: f64,
}

/// Add a chamfer to a setup (decision 0018 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpChamferParams {
    /// The setup's id.
    pub setup: String,
    #[serde(default)]
    pub name: Option<String>,
    /// One of the design's tool numbers: a chamfer mill or a spot drill.
    pub tool: u32,
    /// `{width?: mm, the chamfer seen from above (default 0.5), tip_below?: mm the tool's tip is
    /// below the chamfer's lower edge (default 1), top?: Z of the edge that is chamfered (default
    /// the model's top), edges?: outside (default) | all (the rims of the openings in the part's
    /// top and what stands in them too) | picked (then outside?: true for the outside edge, and
    /// openings?: [[x, y], …], a point in each opening whose rim is broken, in the WCS),
    /// direction?: climb | conventional, lead?: mm, the radius of the arcs on to the wall and off
    /// it, rpm?, feed?}`; every field has a default.
    #[serde(default)]
    pub chamfer: Option<Value>,
    /// The operation's heights (decision 0037 of the CAM work): `{clearance?, retract?, top?,
    /// bottom?}`, each `{from?: setup | stock_top | stock_bottom | model_top | model_bottom | feature
    /// (default) | point | z, offset?: mm up, at?: [x, y, z] the point picked, in model
    /// coordinates}`; a height not given is the operation's own.
    #[serde(default)]
    pub heights: Option<Value>,
}

/// Work out one operation's toolpath.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamOpToolpathParams {
    /// The operation's id.
    pub id: String,
}

/// One operation's toolpath, worked out from its parameters now (never stored), and its measures.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamOpToolpath {
    pub id: String,
    pub setup: String,
    /// `{start, moves}` in the setup's WCS, mm and mm/min; holes are one `drill` move each.
    pub toolpath: Value,
    /// Length cut at feed and moved at rapid (holes as the generic control runs them), mm.
    pub feed_length: f64,
    pub rapid_length: f64,
    /// Time cutting and dwelling, minutes; rapids depend on the machine and are left out.
    pub cut_minutes: f64,
    /// The box the tool tip passes through, in the WCS.
    pub min: [f64; 3],
    pub max: [f64; 3],
    /// What the strategy worked out (a drill: rpm, feed, bottom, r, clearance; a facing: rpm, feed,
    /// plunge_feed, levels, passes, stepover; a contour: rpm, feed, plunge_feed, top, levels,
    /// stepdown, offset, round, entries; a pocket: rpm, feed, plunge_feed, ramp_feed, top, levels
    /// and rings for each pocket, stepdown, stepover, offset); empty for a hand-made toolpath.
    pub numbers: Value,
    pub notes: Vec<String>,
}

/// What an operation command left.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamOpWritten {
    pub id: String,
    pub setup: String,
    /// How many operations the setup has now.
    pub operations: usize,
}

/// Simulate a setup's operations on its stock (decision 0015 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamSimulateParams {
    /// The setup's id.
    pub setup: String,
    /// The side of a cell of the grid the stock is held on, mm; left out, the stock's longer
    /// side over 400, kept between 0.05 and 1.
    #[serde(default)]
    pub cell: Option<f64>,
    /// How far along the setup's toolpaths to cut, mm (their lengths one after another, rapids
    /// as straight lines); left out, all the way. Below 0 is the start, past the end the end.
    #[serde(default)]
    pub along: Option<f64>,
    /// The setup's operations to take, by id (decision 0074 of the CAM work): in the setup's order, whatever the order
    /// given; left out, every one not suppressed. One the setup does not have is refused; a suppressed one is left out.
    #[serde(default)]
    pub operations: Option<Vec<String>>,
}

/// Where the tool is in a simulation cut part of the way.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct CamSimulatedTool {
    /// The operation it is in.
    pub operation: String,
    /// Its tool number.
    pub number: u32,
    /// Its tip, `[x, y, z]` in the setup's WCS.
    pub at: [f64; 3],
    /// The time it has spent in that operation cutting and dwelling, minutes.
    pub minutes: f64,
}

/// What one operation did to the stock in a simulation.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct CamSimulatedOperation {
    pub id: String,
    pub name: String,
    /// The volume it removed, mm³.
    pub removed: f64,
    /// How many of its moves cut into the part, and how many of its rapids passed through
    /// material.
    pub gouges: usize,
    pub rapid_hits: usize,
    /// How many of its moves brought the tool's shank or holder into material.
    pub body_hits: usize,
    /// Why it was left out, when its toolpath could not be worked out or its tool can't be shown.
    pub skipped: Option<String>,
}

/// A place a simulation found a cut into the part, or a rapid through material.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct CamSimulatedHit {
    /// The operation's id and which of its moves (from 0).
    pub operation: String,
    #[serde(rename = "move")]
    pub move_index: usize,
    /// Where, `[x, y, z]` in the setup's WCS: the tool's height over the cell where it was
    /// deepest.
    pub at: [f64; 3],
    /// How far below the part (a gouge) or below the material's top (a rapid), mm.
    pub depth: f64,
}

/// A move a simulation found bringing a part of the tool that does not cut into material.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct CamSimulatedBodyHit {
    /// The operation's id and which of its moves (from 0).
    pub operation: String,
    #[serde(rename = "move")]
    pub move_index: usize,
    /// `shank` (the tool above its flutes) or `holder`.
    pub part: String,
    /// Where, `[x, y, z]` in the setup's WCS: that part's own height over the cell where it was
    /// deepest in material.
    pub at: [f64; 3],
    /// How far into the material, mm.
    pub depth: f64,
}

/// A setup's operations cut from its stock on a grid of heights, and what was found: a check as
/// fine as its cells, never a proof that a program is safe to run.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamSimulated {
    pub setup: String,
    /// What to check about the setup.
    pub notes: Vec<String>,
    /// The side of a cell, mm, the cells along X and Y, and how far below the part or the
    /// material's top counts, mm.
    pub cell: f64,
    pub cells: [usize; 2],
    pub tolerance: f64,
    /// The stock's volume before, and the volume removed, mm³.
    pub stock_volume: f64,
    pub removed: f64,
    /// The volume still standing above the part where there is part under it, and standing
    /// where there is none, mm³.
    pub over_part: f64,
    pub beside_part: f64,
    /// How far below the stock's bottom the lowest cut went, mm (0 when none did).
    pub below_stock: f64,
    /// How long the setup's toolpaths are together, mm, how far along them this was cut, and
    /// where the tool is then: nowhere when they were cut all the way.
    pub length: f64,
    pub along: f64,
    pub tool: Option<CamSimulatedTool>,
    pub operations: Vec<CamSimulatedOperation>,
    /// How many moves cut into the part, and the first hundred of them.
    pub gouge_count: usize,
    pub gouges: Vec<CamSimulatedHit>,
    /// How many rapids passed through material, and the first hundred of them.
    pub rapid_hit_count: usize,
    pub rapid_hits: Vec<CamSimulatedHit>,
    /// How many moves brought a tool's shank or holder into material, and the first hundred of
    /// them. A holder is checked where the tool's data describes one.
    pub body_hit_count: usize,
    pub body_hits: Vec<CamSimulatedBodyHit>,
}

/// Write a setup's sheet for the shop (decision 0019 of the CAM work).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamSetupSheetParams {
    /// The setup's id.
    pub setup: String,
    /// `mm` or `inch`; default: the design's own unit.
    #[serde(default)]
    pub units: Option<String>,
    /// The day to write on the sheet, as text; none when left out.
    #[serde(default)]
    pub date: Option<String>,
    /// Also write the page to this `.html` file.
    #[serde(default)]
    pub path: Option<String>,
    /// Replace a file that is already there (default false).
    #[serde(default)]
    pub overwrite: bool,
}

/// A setup sheet: one page of HTML, and what it lists.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamSetupSheet {
    pub html: String,
    pub tools: usize,
    pub operations: usize,
    /// The operations it lists as not in the program: their toolpaths could not be worked out.
    pub left_out: usize,
    /// The cutting time in all, minutes.
    pub minutes: f64,
    /// The lines it gives to check.
    pub notes: Vec<String>,
    /// The file the page was written to, when a path was given.
    pub path: Option<String>,
}

/// Post a setup's operations as one program.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamPostParams {
    /// The setup's id.
    pub setup: String,
    /// The setup's operations to take, by id (decision 0074 of the CAM work): in the setup's order, whatever the order
    /// given; left out, every one not suppressed. One the setup does not have is refused; a suppressed one is left out.
    #[serde(default)]
    pub operations: Option<Vec<String>>,
    /// A built-in post (`rs274`, `fanuc_mill`, `haas_mill`) or the path of a post file
    /// (`cam.posts.list` lists them).
    pub post: String,
    /// Default 1.
    #[serde(default)]
    pub program_number: Option<u32>,
    /// Default: the setup's name.
    #[serde(default)]
    pub program_name: Option<String>,
    /// `mm` (default) or `inch`.
    #[serde(default)]
    pub units: Option<String>,
    /// Also write the program to this file.
    #[serde(default)]
    pub path: Option<String>,
    /// Replace a file that is already there (default false).
    #[serde(default)]
    pub overwrite: bool,
    /// Write the post's optional stop (M1; a lathe's M01) before every tool change but the first, where the
    /// post has one (default true): with the control's Optional Stop on, the machine waits there.
    #[serde(default)]
    pub optional_stop: Option<bool>,
    /// Write what the program is doing as comments (default true): the tools it takes, listed at
    /// its start, each operation's name where the operation starts, and each tool's name on the
    /// line that changes to it.
    #[serde(default)]
    pub comments: Option<bool>,
    /// Values for the post's own properties, by id (`cam.posts.list` gives them); a property not
    /// given has its default.
    #[serde(default)]
    pub properties: std::collections::BTreeMap<String, Value>,
}

/// List the posts: the ones built in and every post file in the post folder.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamPostsListParams {
    /// The post folder (default: `cam/posts` in SolidCraft's per-user data folder).
    #[serde(default)]
    pub folder: Option<String>,
}

/// One of a choice property's values.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct CamPostChoice {
    /// What the post writes.
    pub value: String,
    pub label: String,
}

/// A property a post offers whoever posts with it.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct CamPostProperty {
    pub id: String,
    pub label: String,
    /// `bool`, `number`, `choice` or `text`.
    pub kind: String,
    pub default: Value,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<CamPostChoice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// A number's decimal places.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u8>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
}

/// A post in the post library.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct CamPostEntry {
    /// What `cam.post` takes as `post`: a built-in post's id, or the post file's path.
    pub post: String,
    pub id: String,
    pub name: String,
    /// Who made it.
    pub vendor: String,
    pub version: String,
    pub description: String,
    /// The post file; none for a post built in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// Whether it has an optional stop to write before tool changes (`cam.post`'s `optional_stop`).
    pub optional_stop: bool,
    pub properties: Vec<CamPostProperty>,
}

/// A `.json` file in the post folder that is not a post this build reads, and why.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct CamPostUnread {
    pub file: String,
    pub why: String,
}

/// The post library: the posts built in, then the post folder's.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct CamPostLibrary {
    /// The folder listed, if any.
    pub folder: Option<String>,
    pub posts: Vec<CamPostEntry>,
    pub unread: Vec<CamPostUnread>,
}

/// Copy a post file into the post folder, as `<its id>.json`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamPostsAddParams {
    /// The post file.
    pub file: String,
    /// The post folder (default: as `cam.posts.list`).
    #[serde(default)]
    pub folder: Option<String>,
    /// Replace the folder's post file of the same id (default false): a newer version of it.
    #[serde(default)]
    pub replace: bool,
}

/// A post file copied into the post folder.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamPostAdded {
    /// Its path in the folder: what `cam.post` takes as `post`.
    pub post: String,
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub version: String,
    /// The version of the post file it replaced, where it replaced one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaced: Option<String>,
}

/// A posted program and what reading it back found. The program is never "safe to run": it says
/// so in its first lines, and must be proven on the machine first.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamPosted {
    pub post: String,
    pub text: String,
    pub lines: usize,
    /// Moves written (after arcs were split or turned into lines), all read back within tolerance.
    pub moves: usize,
    pub machine_retracts: usize,
    /// The largest position difference read-back accepted, mm.
    pub tolerance_mm: f64,
    pub notes: Vec<String>,
    /// Those of the notes to check before the program is run.
    pub warnings: Vec<String>,
    /// The file the program was written to, when a path was given.
    pub path: Option<String>,
}

/// Write the design's tools to a tool library file.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamLibraryExportParams {
    /// A `.json` file.
    pub path: String,
    /// The library's name; default the design's.
    #[serde(default)]
    pub name: Option<String>,
    /// Replace an existing file. Default false: an existing file is refused.
    #[serde(default)]
    pub overwrite: bool,
}

/// What an export wrote.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamLibraryExported {
    pub path: String,
    pub tools: usize,
    pub bytes: usize,
}

/// Read a tool library file and compare it with the design's tools.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamLibraryReadParams {
    /// A tool library `.json` file.
    pub path: String,
}

/// What a library tool is to the design's tools. Its number alone makes it none of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CamLibraryToolStatus {
    /// The design has no tool of that number.
    New,
    /// The design has other tools of that number, of another kind or with another name and
    /// geometry: importing adds it beside them.
    Beside,
    /// The design's copy is the same.
    Same,
    /// The design's copy differs: importing with `replace` updates it.
    Differs,
    /// It could be any of several of the design's tools: importing it is refused.
    Unclear,
}

/// One tool of a library.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamLibraryTool {
    /// Where it is in the library, from 0: several may have one number.
    pub place: usize,
    pub number: u32,
    pub name: String,
    pub kind: Value,
    /// mm.
    pub diameter: f64,
    pub status: CamLibraryToolStatus,
}

/// A library's tools.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamLibraryTools {
    pub name: String,
    pub tools: Vec<CamLibraryTool>,
}

/// Copy tools from a library file into the design.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamLibraryImportParams {
    pub path: String,
    /// The tool numbers to copy; default all.
    #[serde(default)]
    pub numbers: Option<Vec<u32>>,
    /// The places in the library of the tools to copy, as `cam.library.read` lists them; default
    /// all. With `numbers` too, only what both name.
    #[serde(default)]
    pub places: Option<Vec<usize>>,
    /// Update design tools that differ from the library's. Default false: a difference is refused.
    #[serde(default)]
    pub replace: bool,
}

/// What an import did, by tool number.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CamLibraryImported {
    pub added: Vec<u32>,
    pub updated: Vec<u32>,
    pub same: Vec<u32>,
    /// What to check, where tools that were added or updated share their number.
    pub notes: Vec<String>,
}
