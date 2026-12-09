//! `cam.*`: the Manufacture workspace's commands. Its data lives in the design as plugin data
//! under `plugins/solidcraft-cam/` (decision 0006 of the CAM work), written here as that folder's
//! built-in owner through the same storage code plugins use, so its size limits and metadata
//! are the same. Every change is one undoable edit; a design whose Manufacture data can't be read
//! keeps it as it is, and changing commands refuse rather than overwrite it.
use serde::de::DeserializeOwned;
use serde_json::Value;
use solidcraft_cam::{
    Bounds, BoxAnchor, BoxOffsets, BoxSide, ChamferEdges, ChamferOp, ContourOp, ContourSide, DrillOp, FaceOp, IntoPart, LengthUnit,
    MANUFACTURE_DATA_OWNER, MANUFACTURE_FORMAT, ManufactureData, Operation, OperationKind, PocketOp, PocketShape, Posted, ProgramContext,
    ProgramTool, SafeHeights, Setup, SetupKind, Stock, Tool, Toolpath, Wcs, WcsOrientation, WcsOrigin,
};
use solidcraft_cam::{HeightFrom, HeightRef, Heights, measure};
use solidcraft_doc::plugin_data::DATA;
use solidcraft_geom::{Loop2Geom as _, PlaneGeom as _, Region2Geom as _, Seg2Geom as _};

use super::cam_tools::{shared_notes, sharing_note};
use super::{CommandSpec, cam_origin};
use crate::plugin::storage::{self, StorageCaller};
use crate::schema::manufacture::{
    CamData, CamDataParams, CamOpChamferParams, CamOpContourParams, CamOpDeleteParams, CamOpDrillParams, CamOpDuplicateParams, CamOpEditParams,
    CamOpFaceParams, CamOpManualParams, CamOpMoveParams, CamOpPocketParams, CamOpToolpath, CamOpToolpathParams, CamOpWritten, CamPostParams,
    CamPosted, CamSetupCreateParams, CamSetupDeleteParams, CamSetupEditParams, CamSetupHoles, CamSetupHolesParams, CamSetupMeasureParams,
    CamSetupMeasured, CamSetupOpenings, CamSetupOpeningsParams, CamSetupOutline, CamSetupOutlineParams, CamSetupPockets, CamSetupPocketsParams,
    CamSetupWritten, CamSimulateParams, CamSimulated, CamSimulatedHit, CamSimulatedOperation, CamToolCreateParams, CamToolDeleteParams,
    CamToolEditParams, CamToolWritten, FoundOpening, FoundPocket, HoleBottom, HoleGroup, OutlineLoop,
};
use crate::schema::{TypedContract, output_schema_for};
use crate::{Result, Session, params::bad};

pub static COMMANDS: &[CommandSpec] = &[
    CommandSpec::new("cam.data", "Manufacture Data", crate::checked!("cam.data", data)).icon("inspect").noundo().read_only().doc_only()
        .contract(&TypedContract::<CamDataParams>::new()).output(output_schema_for::<CamData>)
        .params("→ data: the design's Manufacture data {format, tools, setups} (empty when it has none), setups, tools, operations: counts"),
    CommandSpec::new("cam.tool.create", "Add Tool", crate::checked!("cam.tool.create", tool_create)).icon("cam_tool_new").doc_only()
        .contract(&TypedContract::<CamToolCreateParams>::new()).output(output_schema_for::<CamToolWritten>)
        .params("tool: a tool as in a tool library file, its number free in the design → number, tools: how many the design has"),
    CommandSpec::new("cam.tool.edit", "Edit Tool", crate::checked!("cam.tool.edit", tool_edit)).icon("edit").doc_only()
        .contract(&TypedContract::<CamToolEditParams>::new()).output(output_schema_for::<CamToolWritten>)
        .params("number: the tool to replace, tool: the new tool (operations must still find their tool numbers) → number, tools"),
    CommandSpec::new("cam.tool.delete", "Delete Tool", crate::checked!("cam.tool.delete", tool_delete)).icon("delete").doc_only()
        .contract(&TypedContract::<CamToolDeleteParams>::new()).output(output_schema_for::<CamToolWritten>)
        .params("number → removes one of the design's tools; refused while an operation uses it"),
    CommandSpec::new("cam.tool.list", "Tool Library", crate::checked!("cam.tool.list", tool_list)).icon("library").noundo().read_only().doc_only()
        .contract(&TypedContract::<crate::schema::manufacture::CamToolListParams>::new()).output(output_schema_for::<crate::schema::manufacture::CamToolList>)
        .params("search?: words to look for in a tool's number (T3), name, kind and diameter, every one of them, in any case (default: every tool) → tools: [{number, name, kind, diameter, flutes, flute_length, overall_length, stick_out, operations: how many of the design's operations use it}] by number, lengths in mm; of: how many tools the design has"),
    CommandSpec::new("cam.setup.create", "New Setup", crate::checked!("cam.setup.create", setup_create)).icon("cam_setup")
        .contract(&TypedContract::<CamSetupCreateParams>::new()).output(output_schema_for::<CamSetupWritten>)
        .params("name?, machine?: generic_mill (default, speeds to 10 000 rev/min) | haas_vf4ss (to 12 000), wcs?: {origin, orientation}, where the origin can be {kind: select} with corner: [x, y, z], edge: [x, y, z] (a round edge's center, a straight one's middle), both with body?, or sketch and point: it follows the model, and the setup is refused once that is lost, work_offset?: 1-6 (G54-G59), stock?, model_bodies?, fixture_bodies?, safe_heights? → id; defaults: stock 1 mm over on the sides and top, WCS at the stock's top centre, G54, clearance 25 mm, retract 5 mm"),
    CommandSpec::new("cam.setup.edit", "Edit Setup", crate::checked!("cam.setup.edit", setup_edit)).icon("edit")
        .contract(&TypedContract::<CamSetupEditParams>::new()).output(output_schema_for::<CamSetupWritten>)
        .params("id, then any of name, machine (generic_mill | haas_vf4ss), wcs, work_offset, stock, model_bodies, fixture_bodies, safe_heights → replaces those fields"),
    CommandSpec::new("cam.setup.delete", "Delete Setup", crate::checked!("cam.setup.delete", setup_delete)).icon("delete").doc_only()
        .contract(&TypedContract::<CamSetupDeleteParams>::new()).output(output_schema_for::<CamSetupWritten>)
        .params("id → removes the setup and its operations; refused while a later setup takes its stock from it"),
    CommandSpec::new("cam.setup.measure", "Measure Setup", crate::checked!("cam.setup.measure", setup_measure)).icon("inspect").noundo().read_only()
        .contract(&TypedContract::<CamSetupMeasureParams>::new()).output(output_schema_for::<CamSetupMeasured>)
        .params("id: the setup → bodies measured, model_box in model coordinates, placement: WCS origin and axes in model coordinates, model and stock boxes and clearance_z, retract_z in the WCS (mm), from the bodies' exact boxes"),
    CommandSpec::new("cam.setup.holes", "Find Holes", crate::checked!("cam.setup.holes", setup_holes)).icon("inspect").noundo().read_only()
        .contract(&TypedContract::<CamSetupHolesParams>::new()).output(output_schema_for::<CamSetupHoles>)
        .params("id: the setup → groups: [{diameter, top, depth, bottom: through | flat | point, holes: [[x, y]]}] in the setup's WCS (mm): the whole cylinder walls of its bodies that run along its Z with nothing above them, from the bodies' exact faces; holes of one diameter, top and depth are a group, the group with the most holes first"),
    CommandSpec::new("cam.setup.outline", "Find Outline", crate::checked!("cam.setup.outline", setup_outline)).icon("inspect").noundo().read_only()
        .contract(&TypedContract::<CamSetupOutlineParams>::new()).output(output_schema_for::<CamSetupOutline>)
        .params("id: the setup, z?: a height in its WCS (default the model's bottom) → z, loops: [{segments, length, area, min, max}] in the setup's WCS (mm): the outer loop of every piece of its bodies' section at that height, lines and arcs from the bodies' exact faces, counter-clockwise; refused when a body is wider above that height than at it"),
    CommandSpec::new("cam.setup.pockets", "Find Pockets", crate::checked!("cam.setup.pockets", setup_pockets)).icon("inspect").noundo().read_only()
        .contract(&TypedContract::<CamSetupPocketsParams>::new()).output(output_schema_for::<CamSetupPockets>)
        .params("id: the setup → pockets: [{at: [x, y], floor, depth, widest, passes, size: [x, y], islands, area}] in the setup's WCS (mm): the closed pockets of its bodies, from their exact faces, the largest first: a flat floor facing up, walls all round and nothing seen over it; `at` is a point on the floor, which is what cam.op.pocket names a pocket by, `widest` how far across the widest circle that fits is, and `passes` how wide a tool can be and still pass everywhere in it"),
    CommandSpec::new("cam.setup.openings", "Find Openings", crate::checked!("cam.setup.openings", setup_openings)).icon("inspect").noundo().read_only()
        .contract(&TypedContract::<CamSetupOpeningsParams>::new()).output(output_schema_for::<CamSetupOpenings>)
        .params("id: the setup → openings: [{at: [x, y], bottom, through, depth, widest, size: [x, y], diameter?, islands, area}] in the setup's WCS (mm): what an inside contour (cam.op.contour with side inside) can go round, from the bodies' exact faces: the openings through the part, then its closed pockets, each kind the largest first; `at` is a point in the opening, which is what the contour names it by, `bottom` the Z it is cut down to unless told otherwise, `widest` how far across the widest circle that fits is, and `diameter` is given when the wall is a circle"),
    CommandSpec::new("cam.setup.slots", "Find Slots", crate::checked!("cam.setup.slots", setup_slots)).icon("inspect").noundo().read_only()
        .contract(&TypedContract::<crate::schema::manufacture::CamSetupSlotsParams>::new()).output(output_schema_for::<crate::schema::manufacture::CamSetupSlots>)
        .params("id: the setup → slots: [{at: [x, y], bottom, through, depth, width, length, curved}] in the setup's WCS (mm): its openings through the part and its closed pockets that are slots, from the bodies' exact faces: two half-round ends as wide as the slot with two straight sides, or two arcs about one centre, between them; `at` is a point in the slot, which is what cam.op.slot names it by; the ones through the part first, each kind the largest first"),
    CommandSpec::new("cam.op.manual", "Hand-made Toolpath", crate::checked!("cam.op.manual", op_manual)).icon("edit").doc_only()
        .contract(&TypedContract::<CamOpManualParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: id, name?, tool: one of the design's numbers, toolpath: {start, moves} in mm and mm/min → id of the new operation"),
    CommandSpec::new("cam.op.drill", "Drill", crate::checked!("cam.op.drill", op_drill)).icon("cam_drill").doc_only()
        .contract(&TypedContract::<CamOpDrillParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: id, name?, tool: any (one that is no drill, spot drill, reamer or tap comes with a warning in notes), drill: {holes: [[x, y]] in the WCS from one top, or picked: [[x, y, z]] a point on the wall or floor of each hole, in model coordinates, holes of any size each from its own top (to its own bottom unless depth is given), or points: [[x, y, z]] in model coordinates, each drilled from its own height; depth, cycle ({type: drill, dwell} | {type: peck | chip_break, peck} | {type: ream, dwell}: fed in and fed back out, for a reamer; a tap's is {type: tap, pitch}, its own pitch, and it takes a speed and no feed), order?, top? (holes only), depth_to?, r_above?: each hole's R plane above its own top, between?: the tool crosses at the highest R plane or the clearance height, rpm?, feed?} → id of the new operation; its toolpath is worked out when asked for"),
    CommandSpec::new("cam.op.face", "Face", crate::checked!("cam.op.face", op_face)).icon("cam_face").doc_only()
        .contract(&TypedContract::<CamOpFaceParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: id, name?, tool: a face mill, flat end mill or bull-nose end mill, face?: {top?, bottom?, stepdown?, stepover?, clear?, pattern?: zig_zag | one_way, rpm?, feed?} → id of the new operation: the stock's top down to the model's top in straight passes along X"),
    CommandSpec::new("cam.op.turn_face", "Face (Turning)", crate::checked!("cam.op.turn_face", op_turn_face)).icon("cam_face").doc_only()
        .contract(&TypedContract::<crate::schema::manufacture::CamOpTurnFaceParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: a turning setup's id, name?, tool: a lathe's turning insert that cuts outside, turn_face?: {step?, finish_step?, leave?, past_centre?, clearance?, top_speed?, surface_speed?, feed_per_rev?} → id of the new operation"),
    CommandSpec::new("cam.op.turn_rough", "Rough (Turning)", crate::checked!("cam.op.turn_rough", op_turn_rough)).icon("cam_contour").doc_only()
        .contract(&TypedContract::<crate::schema::manufacture::CamOpTurnRoughParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: a turning setup's id, name?, tool: a lathe's turning insert that cuts outside, turn_rough?: {depth?, leave_x?, leave_z?, pull_off?, clearance?, stop_z?, profile_pass?, top_speed?, surface_speed?, feed_per_rev?} → id of the new operation"),
    CommandSpec::new("cam.op.turn_finish", "Finish (Turning)", crate::checked!("cam.op.turn_finish", op_turn_finish)).icon("cam_contour").doc_only()
        .contract(&TypedContract::<crate::schema::manufacture::CamOpTurnFinishParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: a turning setup's id, name?, tool: a lathe's turning insert that cuts outside, turn_finish?: {clearance?, pull_off?, stop_z?, top_speed?, surface_speed?, feed_per_rev?} → id of the new operation"),
    CommandSpec::new("cam.op.turn_groove", "Groove (Turning)", crate::checked!("cam.op.turn_groove", op_turn_groove)).icon("cam_slot").doc_only()
        .contract(&TypedContract::<crate::schema::manufacture::CamOpTurnGrooveParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: a turning setup's id, name?, tool: a lathe's grooving blade that cuts outside, turn_groove?: {peck?, dwell?, clearance?, top_speed?, surface_speed?, feed_per_rev?} → id of the new operation"),
    CommandSpec::new("cam.op.turn_part_off", "Part-off (Turning)", crate::checked!("cam.op.turn_part_off", op_turn_part_off)).icon("cam_slot").doc_only()
        .contract(&TypedContract::<crate::schema::manufacture::CamOpTurnPartOffParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: a turning setup's id, name?, tool: a lathe's grooving or parting blade, turn_part_off?: {stop_short?, slow_from?, slow_feed?, chamfer?, clearance?, top_speed?, surface_speed?, feed_per_rev?} → id of the new operation"),
    CommandSpec::new("cam.op.turn_bore", "Bore (Turning)", crate::checked!("cam.op.turn_bore", op_turn_bore)).icon("cam_bore").doc_only()
        .contract(&TypedContract::<crate::schema::manufacture::CamOpTurnBoreParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: a turning setup's id, name?, tool: a boring bar (an insert that cuts inside), turn_bore?: {depth?, leave_x?, leave_z?, finish?: bool (true), start_diameter?: the hole it starts in (none: the largest the setup's drills leave before it), pull_off?, clearance?, stop_z?, surface_speed?, top_speed?, feed_per_rev?} → id of the new operation"),
    CommandSpec::new("cam.op.turn_drill", "Drill (Turning)", crate::checked!("cam.op.turn_drill", op_turn_drill)).icon("cam_drill").doc_only()
        .contract(&TypedContract::<crate::schema::manufacture::CamOpTurnDrillParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: a turning setup's id, name?, tool: a drill, spot drill or reamer, held on the spindle's axis, turn_drill?: {tip_z?: where its tip goes (none: to the model's hole on the axis), cycle?: {type: drill, dwell} | {type: peck, peck} | {type: chip_break, peck} | {type: ream, dwell}, clearance?, surface_speed?, top_speed?, feed_per_rev?} → id of the new operation"),
    CommandSpec::new("cam.op.turn_thread", "Thread (Turning)", crate::checked!("cam.op.turn_thread", op_turn_thread)).icon("cam_thread").doc_only()
        .contract(&TypedContract::<crate::schema::manufacture::CamOpTurnThreadParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: a turning setup's id, name?, tool: a thread insert that cuts outside, turn_thread?: {feature?: the model's Thread feature id (none: the setup's only outside thread on the spindle's axis), or major?, pitch?, z_start?, z_end?, left_hand?, starts? typed; passes?, first_depth?, spring_passes?, infeed?: flank|radial, pull_out?, run_in? (leads), clearance?, surface_speed?, top_speed?} → id of the new operation"),
    CommandSpec::new("cam.op.contour", "Contour", crate::checked!("cam.op.contour", op_contour)).icon("cam_contour").doc_only()
        .contract(&TypedContract::<CamOpContourParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: id, name?, tool: a flat or bull-nose end mill, contour?: {top?, bottom?, stepdown?, leave?, direction?: climb | conventional, clear?, lead?: mm (the arcs on to the wall and off it; 0 for none), tabs?: {count, width?, height?}, passes?: how many passes sideways at each level, the furthest from the wall first (outside; default 1), stepover?: mm between them (default 0.4 of the tool's diameter), side?: outside | inside, openings?: [[x, y], …] (inside: a point in each opening to go round), ramp_angle?: radians (inside: default 3 degrees), rpm?, feed?} → id of the new operation: round the outside of the part at its outline (read from the model at the cut's bottom when the toolpath is worked out), the tool going down beside the stock; or, inside, round the inside of each opening's wall (a pocket's, a window's, a round hole's: read from the model where its point is, down to the floor under the point or through the part), the tool going down a ramp along the wall"),
    CommandSpec::new("cam.op.bore", "Bore", crate::checked!("cam.op.bore", op_bore)).icon("cam_bore").doc_only()
        .contract(&TypedContract::<CamOpContourParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: id, name?, tool: a flat or bull-nose end mill narrower than the holes, contour: {openings: [[x, y], …] (a point in each hole, in the WCS), bottom?: Z (default the hole's floor, or through the part), top?, stepdown?, leave?, direction?, lead?, ramp_angle?, rpm?, feed?} → id of the new operation, named Bore: an inside contour (as cam.op.contour with side inside) for round holes wider than the tool, cut down a helix along their wall and once round at each level"),
    CommandSpec::new("cam.op.pocket", "Pocket", crate::checked!("cam.op.pocket", op_pocket)).icon("cam_pocket").doc_only()
        .contract(&TypedContract::<CamOpPocketParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: id, name?, tool: a flat or bull-nose end mill, pocket: {pockets: [[x, y]] a point on each pocket's floor, or edges: [[x, y, z]] a point on an edge of each closed chain to cut inside (model coordinates: each chain a pocket's wall, cut to its own height or the heights' bottom; one inside another and not below it an island of it), top?, stepdown?, stepover?, leave?, finish?: mm left on the walls for a finishing pass along them, rest?: mm, the diameter of a wider tool that cut before (only what it left is cut), direction?: climb | conventional, ramp_angle?, rpm?, feed?} → id of the new operation: each pocket (read from the model at its point when the toolpath is worked out) cleared in rings from the inside out, the tool ramping down the innermost ring; with finish, the walls are cut once more after the last level, at the rings' feed"),
    CommandSpec::new("cam.op.rough3d", "3D Rough", crate::checked!("cam.op.rough3d", op_rough3d)).icon("cam_pocket").doc_only()
        .contract(&TypedContract::<crate::schema::manufacture::CamOpRough3dParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: a milling setup's id, name?, tool: a flat end mill, rough3d?: {top?, bottom?: Z (default the stock's top and the part's bottom), stepdown?: mm (default half the tool's diameter), stepover?: mm (default 40% of it), leave?, leave_floor?: mm left on walls and floors (default 0.5 each), direction?, ramp_angle?, rpm?, feed?} → id of the new operation"),
    CommandSpec::new("cam.op.waterline", "Waterline", crate::checked!("cam.op.waterline", op_waterline)).icon("cam_contour").doc_only()
        .contract(&TypedContract::<crate::schema::manufacture::CamOpWaterlineParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: a milling setup's id, name?, tool: a flat end mill (a ball or bull nose is cut as one would be, and said), waterline?: {top?, bottom?: Z (default the part's top and bottom), stepdown?: mm between levels (default 0.5), leave?: mm left on walls and floors (default 0), direction?: climb | conventional, lead?: mm, the radius of the arcs on to a wall and off it (default a tenth of the tool's diameter), rpm?, feed?} → id of the new operation"),
    CommandSpec::new("cam.op.slot", "Slot", crate::checked!("cam.op.slot", op_slot)).icon("cam_slot").doc_only()
        .contract(&TypedContract::<crate::schema::manufacture::CamOpSlotParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: id, name?, tool: a flat or bull-nose end mill no wider than the slots, slot: {slots: [[x, y]] a point in each slot, top?, bottom?: Z (default each slot's floor, or the part's bottom where it goes through), stepdown?, ramp_angle?, rpm?, feed?} → id of the new operation: each slot (read from the model at its point when the toolpath is worked out) milled along its middle line, the tool going down along the line to and fro no steeper than the ramp angle and once along it at each level; a tool narrower than a slot leaves the same on each wall, which the toolpath's notes say"),
    CommandSpec::new("cam.op.engrave", "Engrave", crate::checked!("cam.op.engrave", op_engrave)).icon("cam_engrave").doc_only()
        .contract(&TypedContract::<crate::schema::manufacture::CamOpEngraveParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: id, name?, tool: any (one that is no engraving tool, chamfer mill, spot drill or end mill is warned of), engrave: {sketch: the sketch's name, depth?: mm below the surface (default 0.2), top?: Z of the surface (default the sketch's own plane), rpm?, feed?} → id of the new operation: the tool's centre along every drawn curve of the sketch, its text too (read from the sketch when the toolpath is worked out), curves that meet cut in one go; the sketch's plane has to face the tool"),
    CommandSpec::new("cam.op.thread", "Thread Mill", crate::checked!("cam.op.thread", op_thread)).icon("cam_thread").doc_only()
        .contract(&TypedContract::<crate::schema::manufacture::CamOpThreadParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: id, name?, tool: one narrower than the drilled holes (one that is no thread mill is warned of, and needs a pitch if it has none), thread: {holes: [[x, y]] the middle of each hole, diameter: the thread's major diameter, depth: mm of thread from the top, pitch?: mm (default the tool's), top?: Z, hand?: right | left, passes?: (default 2), rpm?, feed?: at the cutting edge} → id of the new operation: in each hole the tool goes down its middle, on to a circle round it by a half turn, round counter-clockwise rising a pitch a turn (a right-hand thread from the bottom up, a left-hand one from the top down), and off by a half turn; the holes have to be drilled to the thread's minor diameter first, a quarter of a pitch deeper than the thread"),
    CommandSpec::new("cam.op.chamfer", "Chamfer", crate::checked!("cam.op.chamfer", op_chamfer)).icon("cam_chamfer").doc_only()
        .contract(&TypedContract::<CamOpChamferParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("setup: id, name?, tool: one with a cone at its tip (one that is no chamfer mill or spot drill is warned of), chamfer?: {width?: mm seen from above (default 0.5), tip_below?: mm the tool's tip is below the chamfer (default 1), top?: Z of the edge (default the model's top), edges?: outside | all | picked (with outside?: true and openings?: [[x, y]] a point in each opening), direction?: climb | conventional, lead?, rpm?, feed?} → id of the new operation: once round the part's wall (read from the model at the chamfer's lower edge when the toolpath is worked out), the tool's cone cutting the top outside edge; with edges all, round the inside of every opening in the part's top and round what stands in it as well, but for an opening too narrow for the tool or not open as far down as its point, which is left sharp and said; with edges picked, the outside edge only when asked and the rims of the openings named"),
    CommandSpec::new("cam.op.toolpath", "Operation Toolpath", crate::checked!("cam.op.toolpath", op_toolpath_command)).icon("inspect").noundo().read_only()
        .contract(&TypedContract::<CamOpToolpathParams>::new()).output(output_schema_for::<CamOpToolpath>)
        .params("id: an operation → toolpath worked out now from its parameters, the setup's placement and the tool, with feed_length, rapid_length, cut_minutes, min, max, numbers, notes"),
    CommandSpec::new("cam.op.edit", "Edit Operation", crate::checked!("cam.op.edit", op_edit)).icon("edit").doc_only()
        .contract(&TypedContract::<CamOpEditParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("id, then any of name, tool, suppressed, and the operation's own parameters whole: drill (a drill operation), face (a facing), contour (a contour), pocket (a pocket operation), chamfer (a chamfer), slot (a slot operation) or toolpath (a hand-made one) → replaces those; parameters of another kind of operation are refused"),
    CommandSpec::new("cam.op.delete", "Delete Operation", crate::checked!("cam.op.delete", op_delete)).icon("delete").doc_only()
        .contract(&TypedContract::<CamOpDeleteParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("id → removes the operation"),
    CommandSpec::new("cam.op.move", "Move Operation", crate::checked!("cam.op.move", op_move)).icon("reorder").doc_only()
        .contract(&TypedContract::<CamOpMoveParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("id, to: its place among its setup's operations, from 0 (past the end is the end) → the operation runs there in the setup's order"),
    CommandSpec::new("cam.op.duplicate", "Duplicate Operation", crate::checked!("cam.op.duplicate", op_duplicate)).icon("copy").doc_only()
        .contract(&TypedContract::<CamOpDuplicateParams>::new()).output(output_schema_for::<CamOpWritten>)
        .params("id, name? → a copy of the operation right after it, with an id of its own (its name the operation's with (2) when none is given)"),
    CommandSpec::new("cam.simulate", "Simulate", crate::checked!("cam.simulate", simulate)).icon("cam_simulate").noundo().read_only()
        .contract(&TypedContract::<CamSimulateParams>::new()).output(output_schema_for::<CamSimulated>)
        .params("setup: id, operations?: [id] those of the setup's to cut, from the raw stock (default every one not suppressed), cell?: mm → the setup's operations cut from its stock on a grid of heights: stock_volume, removed, over_part, beside_part (mm3), operations: [{id, name, removed, gouges, rapid_hits, body_hits, skipped?}], gouges and rapid_hits: [{operation, move, at: [x, y, z], depth}] with their counts, body_hits: [{operation, move, part: shank | holder, at, depth}] where a tool's shank or holder is in material, below_stock; the part's heights are read from the bodies' exact faces; a check as fine as its cells (cell, cells, tolerance), never a proof that a program is safe to run"),
    CommandSpec::new("cam.setup.sheet", "Setup Sheet", crate::checked!("cam.setup.sheet", setup_sheet)).icon("cam_setup_sheet").noundo().read_only()
        .contract(&TypedContract::<crate::schema::manufacture::CamSetupSheetParams>::new()).output(output_schema_for::<crate::schema::manufacture::CamSetupSheet>)
        .params("setup: id, units?: mm | inch (default the design's), date?: text to write on it, path?: also write it to this .html file, overwrite?: replace an existing file (default false) → html: one page for the shop with the stock, the work origin, the tools (how far each sticks out, the lowest its tip goes), the operations in order with speeds, feeds and times, the setup from above, and what to check (the operations' and the simulation's notes, a tool that goes deeper than it sticks out)"),
    CommandSpec::new("cam.post", "Post Process", crate::checked!("cam.post", post)).icon("cam_post").noundo().read_only()
        .contract(&TypedContract::<CamPostParams>::new()).output(output_schema_for::<CamPosted>)
        .params("setup: id, operations?: [id] those of the setup's in the program (default every one not suppressed; fewer is a warning), post: rs274 | fanuc_mill | haas_mill | the path of a post file (cam.posts.list), program_number?: default 1, program_name?, units?: mm | inch, path?: also write it to this file, overwrite?: replace an existing file (default false), optional_stop?: write the post's optional stop (M1; a lathe's M01) before every tool change but the first, where the post has one (default true), comments?: write the tools the program takes, each operation's name and each tool's name as comments (default true), properties?: {id: value} for the post's own properties (default each one's default) → text: the program, read back and compared move by move with what was written; never safe to run unproven: prove it on the machine (air cut, single block) first"),
];

/// The built-in owner of `plugins/solidcraft-cam/`.
fn owner() -> StorageCaller {
    StorageCaller {
        id: MANUFACTURE_DATA_OWNER.into(),
        name: "Manufacture".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        data_format: MANUFACTURE_FORMAT,
    }
}

fn parse<T: DeserializeOwned>(cmd: &str, what: &str, v: &Value) -> Result<T> {
    serde_json::from_value(v.clone()).map_err(|e| bad(cmd, format!("{what}: {e}")))
}

fn reply<T: serde::Serialize>(cmd: &str, value: T) -> Result<Value> {
    serde_json::to_value(value).map_err(|e| bad(cmd, e.to_string()))
}

/// A design's Manufacture data, empty when it has none; why not, when it can't be read (the
/// data is then kept as it is). For views such as the Manufacture browser, which only read.
pub fn manufacture_data(doc: &solidcraft_doc::Document) -> std::result::Result<ManufactureData, String> {
    let Some(bytes) = storage::blob(doc, MANUFACTURE_DATA_OWNER, DATA) else { return Ok(ManufactureData::default()) };
    let text = std::str::from_utf8(bytes).map_err(|_| "the design's Manufacture data is not text; it is kept as it is".to_string())?;
    ManufactureData::from_json(text).map_err(|e| format!("the design's Manufacture data can't be read ({e}); it is kept as it is"))
}

/// The design's Manufacture data; empty when it has none.
pub(crate) fn load(s: &Session, cmd: &str) -> Result<ManufactureData> {
    manufacture_data(&s.doc).map_err(|e| bad(cmd, e))
}

/// Checks and writes the Manufacture data as one edit.
pub(super) fn store(s: &mut Session, cmd: &str, data: &ManufactureData) -> Result<()> {
    let json = data.to_json().map_err(|e| bad(cmd, e.to_string()))?;
    storage::put(s, &owner(), DATA, Some(json.as_bytes()))
}

/// The next free `<prefix>-<n>` id among `ids`.
fn next_id<'a>(prefix: &str, ids: impl Iterator<Item = &'a str>) -> String {
    let n = ids.filter_map(|id| id.strip_prefix(prefix).and_then(|r| r.strip_prefix('-')).and_then(|n| n.parse::<u64>().ok())).max().unwrap_or(0);
    format!("{prefix}-{}", n.saturating_add(1))
}

fn data(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.data";
    let _: CamDataParams = parse(CMD, "parameters", p)?;
    let d = load(s, CMD)?;
    let operations = d.setups.iter().map(|x| x.operations.len()).sum();
    reply(
        CMD,
        CamData { data: serde_json::to_value(&d).map_err(|e| bad(CMD, e.to_string()))?, setups: d.setups.len(), tools: d.tools.len(), operations },
    )
}

/// The design's tools as a list shows them, by number: those in which every word of `search` is
/// found, in any case, in the tool's number written `T3`, its name, its kind in words and its
/// diameter; all of them for no words.
pub fn manufacture_tool_rows(d: &ManufactureData, search: &str) -> Vec<crate::schema::manufacture::ToolRow> {
    let words: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
    let mut rows: Vec<crate::schema::manufacture::ToolRow> = d
        .tools
        .iter()
        .filter(|tool| {
            let text = format!("t{} {} {} {}", tool.number, tool.name, kind_words(&tool.kind), tool.geometry.diameter).to_lowercase();
            words.iter().all(|word| text.contains(word.as_str()))
        })
        .map(|tool| crate::schema::manufacture::ToolRow {
            reference: tool.reference(),
            number: tool.number,
            name: tool.name.clone(),
            kind: kind_words(&tool.kind).replace(' ', "_"),
            diameter: tool.geometry.diameter,
            flutes: tool.flutes,
            flute_length: tool.geometry.flute_length,
            overall_length: tool.geometry.overall_length,
            stick_out: tool.holder.stick_out,
            operations: d.setups.iter().flat_map(|setup| &setup.operations).filter(|op| op.tool == tool.reference()).count(),
        })
        .collect();
    rows.sort_by_key(|row| (row.number, row.reference));
    rows
}

fn tool_list(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.tool.list";
    let p: crate::schema::manufacture::CamToolListParams = parse(CMD, "parameters", p)?;
    let d = load(s, CMD)?;
    let tools = manufacture_tool_rows(&d, p.search.as_deref().unwrap_or(""));
    reply(CMD, crate::schema::manufacture::CamToolList { tools, of: d.tools.len() })
}

fn tool_create(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.tool.create";
    let p: CamToolCreateParams = parse(CMD, "parameters", p)?;
    let tool: Tool = parse(CMD, "tool", &p.tool)?;
    let mut d = load(s, CMD)?;
    let number = tool.number;
    let reference = d.add_tool(tool).map_err(|e| bad(CMD, e.to_string()))?;
    store(s, CMD, &d)?;
    reply(CMD, tool_written(&d, number, reference))
}

/// What a command that made or changed the tool called `reference` replies.
fn tool_written(d: &ManufactureData, number: u32, reference: u32) -> CamToolWritten {
    CamToolWritten { number, reference: Some(reference), tools: d.tools.len(), notes: sharing_note(d, reference).into_iter().collect() }
}

fn tool_edit(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.tool.edit";
    let p: CamToolEditParams = parse(CMD, "parameters", p)?;
    let tool: Tool = parse(CMD, "tool", &p.tool)?;
    let mut d = load(s, CMD)?;
    let number = tool.number;
    let reference = d.change_tool(p.number, tool).map_err(|e| bad(CMD, e.to_string()))?;
    store(s, CMD, &d)?;
    reply(CMD, tool_written(&d, number, reference))
}

fn tool_delete(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.tool.delete";
    let p: CamToolDeleteParams = parse(CMD, "parameters", p)?;
    let mut d = load(s, CMD)?;
    let number = d.tool(p.number).map_err(|e| bad(CMD, e.to_string()))?.number;
    d.remove_tool(p.number).map_err(|e| bad(CMD, e.to_string()))?;
    store(s, CMD, &d)?;
    reply(CMD, CamToolWritten { number, reference: None, tools: d.tools.len(), notes: Vec::new() })
}

/// The usual vise setup's defaults (see `CamSetupCreateParams`).
fn default_setup(id: String, name: String) -> Setup {
    Setup { id, name, ..usual_setup(SetupKind::Milling) }
}

/// A setup of `kind` as it usually is: on a mill, in a vise, the stock 1 mm bigger round the sides and on top, the origin
/// at the middle of its top; on a lathe (decision 0076 of the CAM work), a bar 1 mm bigger in radius and on the face and
/// 10 mm longer at the back for the part-off, the origin on the axis at the part's finished front face.
fn usual_setup(kind: SetupKind) -> Setup {
    let centre = |z| BoxAnchor { x: BoxSide::Center, y: BoxSide::Center, z };
    let (origin, stock) = match kind {
        SetupKind::Milling => (
            WcsOrigin::StockBox { anchor: centre(BoxSide::Max) },
            Stock::RelativeBox { offsets: BoxOffsets { x_min: 1.0, x_max: 1.0, y_min: 1.0, y_max: 1.0, z_min: 0.0, z_max: 1.0 } },
        ),
        SetupKind::Turning => {
            (WcsOrigin::ModelBox { anchor: centre(BoxSide::Max) }, Stock::RelativeCylinder { radial: 1.0, z_min: 10.0, z_max: 1.0 })
        }
    };
    Setup {
        id: String::new(),
        name: String::new(),
        kind,
        machine: None,
        material: None,
        wcs: Wcs { origin, orientation: WcsOrientation::Model },
        work_offset: 1,
        stock,
        model_bodies: Vec::new(),
        fixture_bodies: Vec::new(),
        safe_heights: SafeHeights { clearance: 25.0, retract: 5.0 },
        operations: Vec::new(),
    }
}

/// The fields a setup command may set, as given.
struct SetupFields {
    name: Option<String>,
    machine: Option<String>,
    material: Option<String>,
    wcs: Option<Value>,
    work_offset: Option<u8>,
    stock: Option<Value>,
    model_bodies: Option<Vec<String>>,
    fixture_bodies: Option<Vec<String>>,
    safe_heights: Option<Value>,
}

fn apply(cmd: &str, setup: &mut Setup, f: SetupFields) -> Result<()> {
    if let Some(v) = f.name {
        setup.name = v;
    }
    if let Some(v) = f.machine {
        // One of the machines this version knows (decision 0036 of the CAM work).
        let Some(machine) = solidcraft_cam::machine(Some(&v)) else {
            let known: Vec<&str> = solidcraft_cam::BUILTIN_MACHINES.iter().map(|m| m.id).collect();
            return Err(bad(cmd, format!("there is no machine '{v}': one of {}", known.join(", "))));
        };
        // On a lathe a setup is a turning one, with a bar and its origin on the axis at the part's front face, unless
        // they are given; back on a mill, a milling one with the vise's (decision 0076 of the CAM work).
        let kind = match machine.kind {
            solidcraft_cam::MachineKind::Mill => SetupKind::Milling,
            solidcraft_cam::MachineKind::Lathe => SetupKind::Turning,
        };
        if kind != setup.kind {
            let usual = usual_setup(kind);
            setup.kind = kind;
            if f.stock.is_none() {
                setup.stock = usual.stock;
            }
            if f.wcs.is_none() {
                setup.wcs = usual.wcs;
            }
        }
        setup.machine = Some(v);
    }
    if let Some(v) = f.material {
        setup.material = (!v.is_empty()).then_some(v);
    }
    if let Some(v) = f.wcs {
        setup.wcs = parse(cmd, "wcs", &v)?;
    }
    if let Some(v) = f.work_offset {
        setup.work_offset = v;
    }
    if let Some(v) = f.stock {
        setup.stock = parse(cmd, "stock", &v)?;
    }
    if let Some(v) = f.model_bodies {
        setup.model_bodies = v;
    }
    if let Some(v) = f.fixture_bodies {
        setup.fixture_bodies = v;
    }
    if let Some(v) = f.safe_heights {
        setup.safe_heights = parse(cmd, "safe_heights", &v)?;
    }
    Ok(())
}

/// The setup `cam.setup.create`'s parameters describe: the vise setup's defaults with the fields
/// given, under the next free id of `d`.
fn proposed_setup(cmd: &str, d: &ManufactureData, p: &Value) -> Result<Setup> {
    let p: CamSetupCreateParams = parse(cmd, "parameters", p)?;
    let id = next_id("setup", d.setups.iter().map(|x| x.id.as_str()));
    let mut setup = default_setup(id, format!("Setup {}", d.setups.len() + 1));
    let fields = SetupFields {
        name: p.name,
        machine: p.machine,
        material: p.material,
        wcs: p.wcs,
        work_offset: p.work_offset,
        stock: p.stock,
        model_bodies: p.model_bodies,
        fixture_bodies: p.fixture_bodies,
        safe_heights: p.safe_heights,
    };
    apply(cmd, &mut setup, fields)?;
    Ok(setup)
}

fn setup_create(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.setup.create";
    let mut d = load(s, CMD)?;
    let setup = proposed_setup(CMD, &d, &cam_origin::with_origin(s, CMD, p)?)?;
    let id = setup.id.clone();
    d.setups.push(setup);
    store(s, CMD, &d)?;
    reply(CMD, CamSetupWritten { id, setups: d.setups.len() })
}

/// The design's setups as `cam.setup.edit`'s parameters leave them: the setup they name with the
/// fields given replaced, in its place. Returns its id too.
fn edited_setups(cmd: &str, d: &mut ManufactureData, p: &Value) -> Result<String> {
    let p: CamSetupEditParams = parse(cmd, "parameters", p)?;
    let setup = d.setups.iter_mut().find(|x| x.id == p.id).ok_or_else(|| bad(cmd, format!("the design has no setup '{}'", p.id)))?;
    let fields = SetupFields {
        name: p.name,
        machine: p.machine,
        material: p.material,
        wcs: p.wcs,
        work_offset: p.work_offset,
        stock: p.stock,
        model_bodies: p.model_bodies,
        fixture_bodies: p.fixture_bodies,
        safe_heights: p.safe_heights,
    };
    apply(cmd, setup, fields)?;
    Ok(p.id)
}

fn setup_edit(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.setup.edit";
    let mut d = load(s, CMD)?;
    let id = edited_setups(CMD, &mut d, &cam_origin::with_origin(s, CMD, p)?)?;
    store(s, CMD, &d)?;
    reply(CMD, CamSetupWritten { id, setups: d.setups.len() })
}

fn setup_delete(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.setup.delete";
    let p: CamSetupDeleteParams = parse(CMD, "parameters", p)?;
    let mut d = load(s, CMD)?;
    if let Some(later) = d.setups.iter().find(|x| matches!(&x.stock, Stock::FromSetup { setup } if *setup == p.id)) {
        return Err(bad(CMD, format!("setup {} ({}) takes its stock from '{}'", later.id, later.name, p.id)));
    }
    let before = d.setups.len();
    d.setups.retain(|x| x.id != p.id);
    if d.setups.len() == before {
        return Err(bad(CMD, format!("the design has no setup '{}'", p.id)));
    }
    store(s, CMD, &d)?;
    reply(CMD, CamSetupWritten { id: p.id, setups: d.setups.len() })
}

/// Reads the bodies a setup machines, in model coordinates: its model bodies by name, or every
/// visible body when it lists none.
pub(super) fn with_bodies<T>(s: &Session, cmd: &str, setup: &Setup, read: impl FnOnce(&[&solidcraft_doc::ModelBody]) -> Result<T>) -> Result<T> {
    let st = s.world_state()?;
    let bodies: Vec<&solidcraft_doc::ModelBody> = if setup.model_bodies.is_empty() {
        st.bodies.iter().filter(|b| s.body_visible(&b.name)).collect()
    } else {
        let mut named = Vec::with_capacity(setup.model_bodies.len());
        for name in &setup.model_bodies {
            let body = st
                .bodies
                .iter()
                .find(|b| &b.name == name)
                .ok_or_else(|| bad(cmd, format!("the setup's model body '{name}' is not in the design")))?;
            named.push(body);
        }
        named
    };
    read(&bodies)
}

/// The exact box, in model coordinates, of the bodies a setup machines. Returns the box and the
/// bodies' names.
pub(super) fn model_box(s: &Session, cmd: &str, setup: &Setup) -> Result<(Bounds, Vec<String>)> {
    with_bodies(s, cmd, setup, |bodies| {
        let mut boxes = bodies.iter().map(|b| b.body.exact_bounds().map_err(|e| bad(cmd, format!("measuring body '{}': {e}", b.name))));
        let first = boxes
            .next()
            .ok_or_else(|| bad(cmd, format!("setup '{}' has no bodies to machine: show one, or list them in its model_bodies", setup.id)))??;
        let mut b = first;
        for next in boxes {
            b = b.union(&next?);
        }
        Ok((Bounds { min: b.min, max: b.max }, bodies.iter().map(|b| b.name.clone()).collect()))
    })
}

/// Sizes and heights this close are the same when holes are grouped, mm.
const SAME_HOLE: f64 = 1e-6;

/// The holes a setup can drill (decision 0012 of the CAM work): the whole cylinder walls of its
/// bodies along its Z that are open above, in its WCS, grouped by diameter, top and depth.
fn holes(s: &Session, cmd: &str, setup: &Setup) -> Result<Vec<HoleGroup>> {
    let p = cam_origin::place(s, cmd, setup)?.placement;
    let found = with_bodies(s, cmd, setup, |bodies| {
        let mut all = Vec::new();
        for body in bodies {
            let of_body =
                super::cam_holes::holes_read(body, p.z_axis).map_err(|e| bad(cmd, format!("finding the holes of body '{}': {e}", body.name)))?;
            all.extend(of_body);
        }
        Ok(all)
    })?;
    // A WCS coordinate without the last bits of rounding, so equal holes read equal.
    let along = |v: solidcraft_kernel::api::Vec3, a: solidcraft_kernel::api::Vec3| ((v.x * a.x + v.y * a.y + v.z * a.z) * 1e9).round() / 1e9;
    let mut groups: Vec<HoleGroup> = Vec::new();
    for h in found {
        let from = solidcraft_kernel::api::Vec3 { x: h.top.x - p.origin.x, y: h.top.y - p.origin.y, z: h.top.z - p.origin.z };
        let (x, y, top) = (along(from, p.x_axis), along(from, p.y_axis), along(from, p.z_axis));
        let (diameter, depth) = ((2.0 * h.radius * 1e9).round() / 1e9, (h.depth * 1e9).round() / 1e9);
        let bottom = match h.floor {
            None => HoleBottom::Through,
            Some(below) if below <= SAME_HOLE => HoleBottom::Flat,
            Some(_) => HoleBottom::Point,
        };
        let same = |g: &&mut HoleGroup| {
            (g.diameter - diameter).abs() <= SAME_HOLE
                && (g.top - top).abs() <= SAME_HOLE
                && (g.depth - depth).abs() <= SAME_HOLE
                && g.bottom == bottom
        };
        match groups.iter_mut().find(same) {
            Some(g) => g.holes.push([x, y]),
            None => groups.push(HoleGroup { diameter, top, depth, bottom, holes: vec![[x, y]] }),
        }
    }
    for g in &mut groups {
        g.holes.sort_by(|a, b| a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0])));
    }
    groups.sort_by(|a, b| b.holes.len().cmp(&a.holes.len()).then(a.diameter.total_cmp(&b.diameter)).then(b.top.total_cmp(&a.top)));
    Ok(groups)
}

fn setup_holes(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.setup.holes";
    let p: CamSetupHolesParams = parse(CMD, "parameters", p)?;
    let d = load(s, CMD)?;
    let setup = d.setups.iter().find(|x| x.id == p.id).ok_or_else(|| bad(CMD, format!("the design has no setup '{}'", p.id)))?;
    let groups = holes(s, CMD, setup)?;
    reply(CMD, CamSetupHoles { id: p.id, holes: groups.iter().map(|g| g.holes.len()).sum(), groups })
}

/// The holes the setup `id` can drill, for a form to offer; why not, when the setup can't be
/// placed or a body can't be read. It reads the design and changes nothing.
pub fn manufacture_holes(s: &Session, id: &str) -> std::result::Result<Vec<HoleGroup>, String> {
    const CMD: &str = "cam.setup.holes";
    let d = manufacture_data(&s.doc)?;
    let setup = d.setups.iter().find(|x| x.id == id).ok_or_else(|| format!("the design has no setup '{id}'"))?;
    holes(s, CMD, setup).map_err(said)
}

/// How far off a hole's wall, or over its top, a point picked on it may be, mm.
const HOLE_PICK_REACH: f64 = 0.5;

/// Which hole of `groups` the point `at` (in the WCS) was picked on: its group and its place in
/// the group (decision 0030 of the CAM work). The hole is one the point is in or on: no
/// further from its axis than its wall and a little more, no higher than its top, and no lower
/// than a drill's point may reach under its wall's end (the hole's own width). Of several (a
/// counterbore over a smaller hole) the one whose wall the point is nearest.
pub(super) fn hole_picked(groups: &[HoleGroup], at: solidcraft_kernel::api::Vec3) -> Option<(usize, usize)> {
    if !(at.x.is_finite() && at.y.is_finite() && at.z.is_finite()) {
        return None;
    }
    let mut best: Option<((usize, usize), f64)> = None;
    for (g, group) in groups.iter().enumerate() {
        let radius = 0.5 * group.diameter;
        if at.z > group.top + HOLE_PICK_REACH || at.z < group.top - group.depth - group.diameter {
            continue;
        }
        for (h, hole) in group.holes.iter().enumerate() {
            let from_axis =
                measure::apart(solidcraft_kernel::api::Vec2 { x: at.x, y: at.y }, solidcraft_kernel::api::Vec2 { x: hole[0], y: hole[1] });
            let off_wall = (from_axis - radius).abs();
            if from_axis <= radius + HOLE_PICK_REACH && best.is_none_or(|(_, nearest)| off_wall < nearest) {
                best = Some(((g, h), off_wall));
            }
        }
    }
    best.map(|(found, _)| found)
}

/// Which of the holes [`manufacture_holes`] lists for the setup `id` the point `at` of the model
/// was picked on, on its wall or on its bottom: the hole's group and its place in the group, or
/// `None` where the point is on no hole. For a form to turn a click on the model into a hole;
/// why not, when the setup can't be placed or a body can't be read. It reads the design and
/// changes nothing.
pub fn manufacture_hole_at(s: &Session, id: &str, at: solidcraft_kernel::api::Vec3) -> std::result::Result<Option<(usize, usize)>, String> {
    const CMD: &str = "cam.setup.holes";
    let d = manufacture_data(&s.doc)?;
    let setup = d.setups.iter().find(|x| x.id == id).ok_or_else(|| format!("the design has no setup '{id}'"))?;
    let p = cam_origin::place(s, CMD, setup).map_err(said)?.placement;
    let groups = holes(s, CMD, setup).map_err(said)?;
    Ok(hole_picked(&groups, in_wcs(&p, at)))
}

/// The outlines read lately ([`outline_at`]), each under a number made of its bodies' geometry and
/// its plane. Only outlines that were read are kept, never a refusal.
static OUTLINES: std::sync::Mutex<Vec<(u64, Vec<solidcraft_kernel::api::Loop2>)>> = std::sync::Mutex::new(Vec::new());
const OUTLINES_KEPT: usize = 16;

/// An outside thread of a turning setup's bodies on its spindle's axis (decision 0082 of the CAM work): its Thread feature,
/// what the form lists it as, and the thread to cut, in the setup's WCS, or why it cannot be cut on a lathe.
#[derive(Clone, Debug)]
pub struct TurnedThread {
    pub feature: u64,
    /// Its designation, and where it starts and ends along the setup's Z, mm.
    pub designation: String,
    pub span: (f64, f64),
    pub thread: std::result::Result<solidcraft_cam::ThreadToCut, String>,
}

/// The outside threads of `setup`'s bodies on its spindle's axis (placed at `p`), in timeline order.
fn turned_threads(s: &Session, setup: &Setup, p: &Placement) -> std::result::Result<Vec<TurnedThread>, String> {
    let names: Vec<String> =
        with_bodies(s, "cam.op.turn_thread", setup, |bodies| Ok(bodies.iter().map(|b| b.name.clone()).collect())).map_err(said)?;
    let world = s.world_state().map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for t in world.threads.iter().filter(|t| !t.internal && names.contains(&t.body)) {
        let point = solidcraft_kernel::api::Vec3 { x: t.axis_point.x, y: t.axis_point.y, z: t.axis_point.z };
        let axis = solidcraft_kernel::api::Vec3 { x: t.axis.x, y: t.axis.y, z: t.axis.z };
        // On the spindle's axis, or not a lathe's to cut.
        let Some((z0, along)) = p.on_spindle_axis(point, axis, 1e-3) else { continue };
        let (za, zb) = (z0 + along * t.start, z0 + along * t.end);
        let thread = (|| {
            if t.hand == solidcraft_doc::thread_forms::ThreadHand::Both {
                return Err(format!("{}: a right- and a left-hand thread crossing is not cut on a lathe", t.designation));
            }
            let screw = solidcraft_doc::thread_forms::read_thread(&t.designation)?;
            if screw.taper.is_some() {
                return Err(format!("{}: a taper thread is not cut yet (a V insert on a straight path)", t.designation));
            }
            let angle = screw.included_angle.unwrap_or(60.0);
            let groove = screw.modelled_groove(false, t.class.as_deref()).or_else(|_| screw.groove(false));
            if angle < 45.0 || groove.as_ref().is_ok_and(|g| (g.flank_lo - g.flank_hi).abs() > 1e-6) {
                return Err(format!("{}: a V insert does not cut its form (Acme, trapezoidal, square, buttress come later)", t.designation));
            }
            // The face the thread is on is the major diameter the lathe turns. A 60° or 55° thread is cut to its external
            // root, 17/24 of its sharp V deep at 60° (ISO 965's d3, Haas's chart); the thread service's groove is the basic
            // profile's, 5/8 deep, which a turned thread goes past. Another V angle is cut to the service's root.
            let major = if t.radius > 0.0 { 2.0 * t.radius } else { t.major_diameter };
            let by_rule = (angle - 60.0).abs() < 0.5 || (angle - 55.0).abs() < 0.5;
            let minor = groove
                .map(|g| 2.0 * g.root_r)
                .ok()
                .filter(|m| !by_rule && *m > 0.0 && *m < major)
                .unwrap_or_else(|| solidcraft_cam::ThreadToCut::minor_by_rule(major, t.pitch, angle));
            Ok(solidcraft_cam::ThreadToCut {
                major,
                minor,
                pitch: t.pitch,
                starts: t.starts.max(1),
                left_hand: t.hand == solidcraft_doc::thread_forms::ThreadHand::Left,
                angle,
                z_start: za.max(zb),
                z_end: za.min(zb),
            })
        })();
        out.push(TurnedThread { feature: t.feature, designation: t.designation.clone(), span: (za.max(zb), za.min(zb)), thread });
    }
    Ok(out)
}

/// The thread a Thread on a lathe cuts: the one it types; else its model thread, or the setup's only one when it names none.
fn thread_to_cut(
    s: &Session,
    setup: &Setup,
    p: &Placement,
    op: &solidcraft_cam::TurnThreadOp,
) -> std::result::Result<solidcraft_cam::ThreadToCut, String> {
    if let Some(typed) = op.typed(60.0) {
        return Ok(typed);
    }
    let threads = turned_threads(s, setup, p)?;
    let picked = match op.feature {
        Some(id) => threads
            .into_iter()
            .find(|t| t.feature == id)
            .ok_or_else(|| format!("the setup's bodies have no outside thread {id} on the spindle's axis"))?,
        None => match <[TurnedThread; 1]>::try_from(threads) {
            Ok([one]) => one,
            Err(many) if many.is_empty() => {
                return Err(
                    "the setup's bodies have no outside thread on the spindle's axis: add one (a Thread on the shaft's face), or type the thread"
                        .into(),
                );
            }
            Err(_) => return Err("the setup's bodies have more than one outside thread on the spindle's axis: choose one".into()),
        },
    };
    picked.thread
}

/// The outside threads a turning setup's Thread may cut, for its form.
pub fn manufacture_turn_threads(s: &Session, setup_id: &str) -> Vec<TurnedThread> {
    let Ok(d) = manufacture_data(&s.doc) else { return Vec::new() };
    let Some(setup) = d.setups.iter().find(|x| x.id == setup_id && x.kind == SetupKind::Turning) else { return Vec::new() };
    let Ok(placed) = cam_origin::place(s, "cam.op.turn_thread", setup) else { return Vec::new() };
    turned_threads(s, setup, &placed.placement).unwrap_or_default()
}

/// A groove's or a part-off's numbers, as an operation's preview gives them.
fn grooved_numbers(done: &solidcraft_cam::TurnGrooved) -> Value {
    serde_json::json!({
        "surface_speed": done.surface_speed, "top_speed": done.top_speed, "feed_per_rev": done.feed_per_rev,
        "plunges": done.plunges.iter().map(|p| [p.0, p.1]).collect::<Vec<_>>()
    })
}

/// The profile of the part a turning setup turns (decision 0079 of the CAM work): the section of its bodies through the
/// spindle's axis, in the plane of the axis and the work offset's X, whose own coordinates are the lathe's Z and X.
fn turned_profile_of(s: &Session, cmd: &str, setup: &Setup, p: &Placement) -> std::result::Result<solidcraft_cam::TurnedProfile, String> {
    let plane = solidcraft_kernel::api::Plane { origin: p.origin, x: p.z_axis, y: p.x_axis };
    let rings = with_bodies(s, cmd, setup, |bodies| {
        let mut rings = Vec::new();
        for b in bodies {
            if let Some(above) = super::cam_outline::cut_faces(&b.body, &plane).map_err(|e| bad(cmd, format!("body '{}': {e}", b.name)))? {
                rings.extend(above.faces.into_iter().flatten());
            }
        }
        Ok(rings)
    })
    .map_err(said)?;
    solidcraft_cam::turned_profile(&rings).map_err(|e| e.to_string())
}

/// The outline a contour goes round (decision 0013 of the CAM work): the outer loop of every piece
/// of the section of the setup's bodies at the height `z` of its WCS (the model's bottom when
/// `None` or below it: a cut past the part goes round the part's lowest outline), in the WCS, and
/// the height it was read at.
fn outline_at(
    s: &Session,
    cmd: &str,
    setup: &Setup,
    p: &Placement,
    z: Option<f64>,
) -> std::result::Result<(f64, Vec<solidcraft_kernel::api::Loop2>), String> {
    let floor = p.model.min.z;
    let z = z.map_or(floor, |z| z.max(floor));
    if !(z.abs() <= solidcraft_cam::MAX_COORDINATE) {
        return Err(format!("the height to read the outline at must be finite and within {} mm", solidcraft_cam::MAX_COORDINATE));
    }
    // The WCS at that height: a section read in this plane is in the WCS's own X and Y.
    let plane = solidcraft_kernel::api::Plane { origin: p.origin + p.z_axis * z, x: p.x_axis, y: p.y_axis };
    let loops = with_bodies(s, cmd, setup, |bodies| {
        // Reading an outline cuts the bodies, and a form asks again at every change of a number
        // that leaves the outline as it was: one read lately from the same geometry is kept.
        let key = bodies.iter().map(|b| b.geometry_key()).collect::<Option<Vec<u64>>>().map(|geometry| {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            geometry.hash(&mut h);
            bodies.iter().for_each(|b| b.name.hash(&mut h));
            [plane.origin, plane.x, plane.y].iter().flat_map(|v| [v.x, v.y, v.z]).for_each(|v| v.to_bits().hash(&mut h));
            h.finish()
        });
        let known = key.and_then(|k| OUTLINES.lock().ok().and_then(|kept| kept.iter().find(|(at, _)| *at == k).map(|(_, loops)| loops.clone())));
        if let Some(loops) = known {
            return Ok(loops);
        }
        let named: Vec<(&str, &solidcraft_kernel::Body)> = bodies.iter().map(|b| (b.name.as_str(), &b.body)).collect();
        let loops = super::cam_outline::outline(&named, &plane).map_err(|e| bad(cmd, e))?;
        if let Some(key) = key
            && let Ok(mut kept) = OUTLINES.lock()
        {
            kept.retain(|(at, _)| *at != key);
            kept.insert(0, (key, loops.clone()));
            kept.truncate(OUTLINES_KEPT);
        }
        Ok(loops)
    })
    .map_err(said)?;
    if loops.is_empty() {
        return Err(format!("the part has no outline at Z {z} mm: nothing of it is cut by that height or stands flat on it"));
    }
    Ok((z, loops))
}

fn setup_outline(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.setup.outline";
    let p: CamSetupOutlineParams = parse(CMD, "parameters", p)?;
    let d = load(s, CMD)?;
    let setup = d.setups.iter().find(|x| x.id == p.id).ok_or_else(|| bad(CMD, format!("the design has no setup '{}'", p.id)))?;
    let placement = cam_origin::place(s, CMD, setup)?.placement;
    let (z, found) = outline_at(s, CMD, setup, &placement, p.z).map_err(|e| bad(CMD, e))?;
    let mut loops = Vec::with_capacity(found.len());
    for l in &found {
        let around = l.segs.iter().fold(solidcraft_geom::Aabb2::EMPTY, |b, seg| b.union(&seg.bounds()));
        loops.push(OutlineLoop {
            segments: serde_json::to_value(&l.segs).map_err(|e| bad(CMD, e.to_string()))?,
            length: l.segs.iter().map(|seg| seg.length()).sum(),
            area: l.signed_area().abs(),
            min: [around.min.x, around.min.y],
            max: [around.max.x, around.max.y],
        });
    }
    reply(CMD, CamSetupOutline { id: p.id, z, loops })
}

/// The pockets read lately ([`pockets_of`]), each list under a number made of its bodies'
/// geometry, the plane and the points asked for. Only pockets that were read are kept.
static POCKETS: std::sync::Mutex<Vec<(u64, Vec<(solidcraft_kernel::api::Vec2, super::cam_pockets::Pocket)>)>> = std::sync::Mutex::new(Vec::new());

/// Pockets of the setup's bodies (decision 0014 of the CAM work), in its WCS, each with the point
/// on its floor it was found at: the pockets at `points` in their order, or every closed pocket
/// when `None`.
fn pockets_of(
    s: &Session,
    cmd: &str,
    setup: &Setup,
    p: &Placement,
    points: Option<&[[f64; 2]]>,
) -> std::result::Result<Vec<(solidcraft_kernel::api::Vec2, super::cam_pockets::Pocket)>, String> {
    // The WCS itself: floors are heights above its XY plane, regions are in its X and Y.
    let plane = solidcraft_kernel::api::Plane { origin: p.origin, x: p.x_axis, y: p.y_axis };
    with_bodies(s, cmd, setup, |bodies| {
        let key = bodies.iter().map(|b| b.geometry_key()).collect::<Option<Vec<u64>>>().map(|geometry| {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            geometry.hash(&mut h);
            bodies.iter().for_each(|b| b.name.hash(&mut h));
            [plane.origin, plane.x, plane.y].iter().flat_map(|v| [v.x, v.y, v.z]).for_each(|v| v.to_bits().hash(&mut h));
            p.model.max.z.to_bits().hash(&mut h);
            points.map(|points| points.iter().flatten().map(|v| v.to_bits()).collect::<Vec<u64>>()).hash(&mut h);
            h.finish()
        });
        let known = key.and_then(|k| POCKETS.lock().ok().and_then(|kept| kept.iter().find(|(at, _)| *at == k).map(|(_, found)| found.clone())));
        if let Some(found) = known {
            return Ok(found);
        }
        let named: Vec<(&str, &solidcraft_kernel::Body)> = bodies.iter().map(|b| (b.name.as_str(), &b.body)).collect();
        let mut finder = super::cam_pockets::Finder::new(&named, &plane, p.model.max.z);
        let found = match points {
            None => finder.pockets().map_err(|e| bad(cmd, e))?,
            Some(points) => {
                let mut found = Vec::with_capacity(points.len());
                for at in points {
                    let at = solidcraft_kernel::api::Vec2 { x: at[0], y: at[1] };
                    found.push((at, finder.pocket_at(at).map_err(|e| bad(cmd, e))?));
                }
                found
            }
        };
        if let Some(key) = key
            && let Ok(mut kept) = POCKETS.lock()
        {
            kept.retain(|(at, _)| *at != key);
            kept.insert(0, (key, found.clone()));
            kept.truncate(OUTLINES_KEPT);
        }
        Ok(found)
    })
    .map_err(said)
}

/// The openings in the part's top whose rims a chamfer of all the edges breaks (decision 0018 of
/// the CAM work), in the setup's WCS: the air in each, read at the height `at` and open down to
/// `tip`, where the tool's point goes; and how many were left out because they are not.
fn rims_of(
    s: &Session,
    cmd: &str,
    setup: &Setup,
    p: &Placement,
    at: f64,
    tip: f64,
) -> std::result::Result<(Vec<solidcraft_kernel::api::Region2>, usize), String> {
    let plane = solidcraft_kernel::api::Plane { origin: p.origin, x: p.x_axis, y: p.y_axis };
    with_bodies(s, cmd, setup, |bodies| {
        read_or_kept(&RIMS, reading_key(bodies, &plane, &[p.model.max.z, at, tip]), || {
            let named: Vec<(&str, &solidcraft_kernel::Body)> = bodies.iter().map(|b| (b.name.as_str(), &b.body)).collect();
            super::cam_pockets::Finder::new(&named, &plane, p.model.max.z).rims(at, tip).map_err(|e| bad(cmd, e))
        })
    })
    .map_err(said)
}

/// Which of the openings `rims` are the air of `point` is in, if any: inside its wall, on the air
/// or on what stands in it. A hole in what stands in a pocket is inside the pocket's wall too: it
/// is the smallest of them.
fn rim_of(rims: &[solidcraft_kernel::api::Region2], point: solidcraft_kernel::api::Vec2) -> Option<usize> {
    let round_it =
        |rim: &solidcraft_kernel::api::Region2| solidcraft_kernel::api::Region2 { outer: rim.outer.ccw(), holes: Vec::new() }.contains(point);
    let size = |rim: &solidcraft_kernel::api::Region2| rim.outer.signed_area().abs();
    rims.iter().enumerate().filter(|(_, rim)| round_it(rim)).min_by(|a, b| size(a.1).total_cmp(&size(b.1))).map(|(k, _)| k)
}

/// The rims and the openings read lately ([`rims_of`], [`openings_at`]), each under a number made
/// of what the reading depends on ([`reading_key`]).
static RIMS: std::sync::Mutex<Vec<(u64, (Vec<solidcraft_kernel::api::Region2>, usize))>> = std::sync::Mutex::new(Vec::new());
static OPENINGS: std::sync::Mutex<Vec<(u64, Vec<super::cam_pockets::Pocket>)>> = std::sync::Mutex::new(Vec::new());

/// A number for what a reading of `bodies` in `plane` depends on: their geometry and names, the
/// plane, and what else was asked of it (`asked`: heights, points). `None` when a body's
/// geometry has no number, and nothing can be kept.
pub(super) fn reading_key(bodies: &[&solidcraft_doc::ModelBody], plane: &solidcraft_kernel::api::Plane, asked: &[f64]) -> Option<u64> {
    use std::hash::{Hash, Hasher};
    let geometry = bodies.iter().map(|b| b.geometry_key()).collect::<Option<Vec<u64>>>()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    geometry.hash(&mut h);
    bodies.iter().for_each(|b| b.name.hash(&mut h));
    [plane.origin, plane.x, plane.y].iter().flat_map(|v| [v.x, v.y, v.z]).chain(asked.iter().copied()).for_each(|v| v.to_bits().hash(&mut h));
    asked.len().hash(&mut h);
    Some(h.finish())
}

/// What `read` gives, or what it gave lately under the same `key`. Reading openings cuts the
/// bodies and checks exactly that nothing hangs over them, and a form asks again at every change
/// of a number that leaves them as they were. Only what was read is kept, never a refusal.
pub(super) fn read_or_kept<T: Clone>(kept: &std::sync::Mutex<Vec<(u64, T)>>, key: Option<u64>, read: impl FnOnce() -> Result<T>) -> Result<T> {
    read_or_keep(kept, key, OUTLINES_KEPT, read)
}

/// As [`read_or_kept`], with `most` of them kept.
pub(super) fn read_or_keep<T: Clone>(
    kept: &std::sync::Mutex<Vec<(u64, T)>>,
    key: Option<u64>,
    most: usize,
    read: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let known = key.and_then(|k| kept.lock().ok().and_then(|kept| kept.iter().find(|(at, _)| *at == k).map(|(_, found)| found.clone())));
    if let Some(found) = known {
        return Ok(found);
    }
    let found = read()?;
    if let Some(key) = key
        && let Ok(mut kept) = kept.lock()
    {
        kept.retain(|(at, _)| *at != key);
        kept.insert(0, (key, found.clone()));
        kept.truncate(most);
    }
    Ok(found)
}

/// Chains of edges picked on the model, as read lately: by a number for the bodies' geometry,
/// the plane and the points.
static CHAINS: std::sync::Mutex<Vec<(u64, Vec<super::cam_chains::Chain>)>> = std::sync::Mutex::new(Vec::new());
/// Whether picked chains were found clear to be gone round, as checked lately: by a number for
/// the geometry, the chains, the bottom and the side.
static CHAINS_CLEAR: std::sync::Mutex<Vec<(u64, Option<String>)>> = std::sync::Mutex::new(Vec::new());

/// What stands above the bottom of a contour along open chains, as read lately: by a number for
/// the geometry, the chains and the bottom. The walls, or why they can't be cut beside.
static OPEN_WALLS: std::sync::Mutex<Vec<(u64, std::result::Result<Vec<solidcraft_kernel::api::Region2>, String>)>> =
    std::sync::Mutex::new(Vec::new());

/// What a contour along chains of edges picked cuts, in the setup's WCS.
struct PickedChains {
    /// The bottom it is cut down to.
    bottom: f64,
    /// The closed chains, as loops, counter-clockwise: cut round.
    loops: Vec<solidcraft_kernel::api::Loop2>,
    /// The open chains, their pieces end to end, and what stands above the bottom beside them
    /// (decision 0043): cut along, on the side away from it.
    open: Vec<Vec<solidcraft_kernel::api::Seg2>>,
    walls: Vec<solidcraft_kernel::api::Region2>,
}

/// The chains of level edges `picks` name (points on edges, in model coordinates) for a contour
/// round or along them (decisions 0038 and 0043 of the CAM work), in the setup's WCS: the bottom
/// it is cut down to (`bottom`, else the chains' own height and `offset`), the closed chains as
/// loops and the open ones with what stands above the bottom. Refused, with the reason: chains of
/// different heights; round the outside of closed chains anything of the part above the bottom
/// that reaches out past them, round their inside anything in the way above it (checked
/// exactly); and beside open chains nothing standing above the bottom, or something above that
/// reaches out past what does.
fn picked_chains(
    s: &Session,
    cmd: &str,
    setup: &Setup,
    p: &Placement,
    picks: &[[f64; 3]],
    (bottom, offset): (Option<f64>, f64),
    inside: bool,
) -> std::result::Result<PickedChains, String> {
    let plane = solidcraft_kernel::api::Plane { origin: p.origin, x: p.x_axis, y: p.y_axis };
    let points: Vec<solidcraft_kernel::api::Vec3> = picks.iter().map(|at| solidcraft_kernel::api::Vec3 { x: at[0], y: at[1], z: at[2] }).collect();
    let flat: Vec<f64> = picks.iter().flatten().copied().collect();
    with_bodies(s, cmd, setup, |bodies| {
        let named: Vec<(&str, &solidcraft_kernel::Body)> = bodies.iter().map(|b| (b.name.as_str(), &b.body)).collect();
        let chains = read_or_kept(&CHAINS, reading_key(bodies, &plane, &flat), || {
            super::cam_chains::chains(&named, &plane, &points).map_err(|e| bad(cmd, e))
        })?;
        let Some(first) = chains.first() else { return Err(bad(cmd, "no edges are picked")) };
        let z = first.z;
        if let Some(other) = chains.iter().find(|c| (c.z - z).abs() > 1e-6) {
            return Err(bad(cmd, format!("the chains picked are at different heights (Z {:.3} and Z {:.3} mm): make a contour for each", z, other.z)));
        }
        let bottom = bottom.unwrap_or(z + offset);
        let loops: Vec<solidcraft_kernel::api::Loop2> =
            chains.iter().filter(|c| c.closed).map(|c| solidcraft_kernel::api::Loop2 { segs: c.segs.clone() }.ccw()).collect();
        let open: Vec<Vec<solidcraft_kernel::api::Seg2>> = chains.iter().filter(|c| !c.closed).map(|c| c.segs.clone()).collect();
        if !loops.is_empty() && !open.is_empty() {
            return Err(bad(cmd, "the chains picked are closed and open: a contour goes round closed chains or along open ones, so make one contour of each"));
        }
        let mut asked = flat.clone();
        asked.extend([bottom, if inside { 1.0 } else { 0.0 }]);
        let trouble = if loops.is_empty() {
            None
        } else {
            read_or_kept(&CHAINS_CLEAR, reading_key(bodies, &plane, &asked), || {
                if inside {
                    for ring in &loops {
                        if let Some(name) = super::cam_chains::in_the_way(&named, &plane, ring, bottom).map_err(|e| bad(cmd, e))? {
                            return Ok(Some(format!(
                                "something of body '{name}' stands inside the chain picked above the bottom (Z {bottom:.3} mm): round the inside of a chain it must be open; an opening with something in it is cut by Pocket"
                            )));
                        }
                    }
                    Ok(None)
                } else {
                    let cut = plane.offset(bottom);
                    Ok(super::cam_outline::reaching_past(&named, &cut, &loops).map_err(|e| bad(cmd, e))?.map(|name| {
                        format!(
                            "something of body '{name}' above the bottom (Z {bottom:.3} mm) reaches out past the chains picked, so a cut round them would cut into it: pick the chains of everything that stands there, or raise the bottom"
                        )
                    }))
                }
            })?
        };
        if let Some(why) = trouble {
            return Err(bad(cmd, why));
        }
        let walls = if open.is_empty() {
            Vec::new()
        } else {
            asked.push(2.0);
            read_or_kept(&OPEN_WALLS, reading_key(bodies, &plane, &asked), || {
                super::cam_chains::standing_above(&named, &plane, bottom).map_err(|e| bad(cmd, e))
            })?
            .map_err(|why| bad(cmd, why))?
        };
        Ok(PickedChains { bottom, loops, open, walls })
    })
    .map_err(said)
}

/// The pockets inside chains picked, as read lately ([`chain_pockets`]): by a number for the
/// bodies' geometry, the plane, the points and the bottom.
static CHAIN_POCKETS: std::sync::Mutex<Vec<(u64, Vec<(String, super::cam_pockets::Pocket)>)>> = std::sync::Mutex::new(Vec::new());

/// The pockets inside the closed chains of level edges `picks` name (points on edges, in model
/// coordinates) for Pocket (decision 0041 of the CAM work), in the setup's WCS, each with what it
/// is called: each chain that is a wall ([`super::cam_chains::walls`]) is cut inside, down to
/// `bottom` when given, else to its own height, round its islands and what of the part stands
/// in it. Refused, with the reason: a chain that does not close, one at the part's top with no
/// bottom given, and (checked exactly) anything of the part in the way above a pocket's floor.
fn chain_pockets(
    s: &Session,
    cmd: &str,
    setup: &Setup,
    p: &Placement,
    picks: &[[f64; 3]],
    bottom: Option<f64>,
) -> std::result::Result<Vec<(String, super::cam_pockets::Pocket)>, String> {
    let plane = solidcraft_kernel::api::Plane { origin: p.origin, x: p.x_axis, y: p.y_axis };
    let points: Vec<solidcraft_kernel::api::Vec3> = picks.iter().map(|at| solidcraft_kernel::api::Vec3 { x: at[0], y: at[1], z: at[2] }).collect();
    let flat: Vec<f64> = picks.iter().flatten().copied().collect();
    with_bodies(s, cmd, setup, |bodies| {
        let named: Vec<(&str, &solidcraft_kernel::Body)> = bodies.iter().map(|b| (b.name.as_str(), &b.body)).collect();
        let chains = read_or_kept(&CHAINS, reading_key(bodies, &plane, &flat), || {
            super::cam_chains::chains(&named, &plane, &points).map_err(|e| bad(cmd, e))
        })?;
        if chains.is_empty() {
            return Err(bad(cmd, "no edges are picked"));
        }
        if let Some(top) = chains.iter().find(|c| !c.closed && !c.foot) {
            let end = top.segs.last().map(|seg| seg.end()).unwrap_or(solidcraft_kernel::api::Vec2 { x: 0.0, y: 0.0 });
            return Err(bad(
                cmd,
                format!(
                    "the open chain of edges picked that ends at X {:.3} mm Y {:.3} mm is the top edge of a wall, with nothing beside it to pocket: pick the chain at the pocket's floor, the foot of its wall",
                    end.x, end.y
                ),
            ));
        }
        let mut asked = flat.clone();
        asked.extend([f64::from(u8::from(bottom.is_some())), bottom.unwrap_or(0.0), p.model.max.z]);
        read_or_kept(&CHAIN_POCKETS, reading_key(bodies, &plane, &asked), || {
            let as_loop = |c: &super::cam_chains::Chain| solidcraft_kernel::api::Loop2 { segs: c.segs.clone() }.ccw();
            let mut finder = super::cam_pockets::Finder::new(&named, &plane, p.model.max.z);
            let mut found: Vec<(String, super::cam_pockets::Pocket)> = Vec::new();
            let closed: Vec<super::cam_chains::Chain> = chains.iter().filter(|c| c.closed).cloned().collect();
            for (wall, islands) in super::cam_chains::walls(&closed) {
                let Some(chain) = closed.get(wall) else { continue };
                let start = chain.segs.first().map(|seg| seg.start()).unwrap_or(solidcraft_kernel::api::Vec2 { x: 0.0, y: 0.0 });
                let what = format!("the pocket inside the chain at X {:.3} mm Y {:.3} mm Z {:.3} mm", start.x, start.y, chain.z);
                // A micron below the part's top is still its top.
                if bottom.is_none() && p.model.max.z - chain.z <= 1e-3 {
                    return Err(bad(
                        cmd,
                        format!(
                            "{what} is at the part's top, so there is nothing inside it to cut down to: pick the chain at the pocket's floor, or give the bottom in the heights"
                        ),
                    ));
                }
                let islands: Vec<solidcraft_kernel::api::Loop2> = islands.iter().filter_map(|&i| closed.get(i)).map(as_loop).collect();
                let pocket = finder.inside_chain(bottom.unwrap_or(chain.z), &as_loop(chain), &islands, &what).map_err(|e| bad(cmd, e))?;
                found.push((what, pocket));
            }
            // Beside each open chain, the foot of a wall: the floor on its open side, cut as the
            // pocket found there is (decision 0043), once however many chains border it.
            for chain in chains.iter().filter(|c| !c.closed) {
                let start = chain.segs.first().map(|seg| seg.start()).unwrap_or(solidcraft_kernel::api::Vec2 { x: 0.0, y: 0.0 });
                let what = format!("the pocket beside the chain at X {:.3} mm Y {:.3} mm Z {:.3} mm", start.x, start.y, chain.z);
                let pocket = finder.beside_chain(&chain.segs, chain.z, &what).map_err(|e| bad(cmd, e))?;
                if !found.iter().any(|(_, known)| *known == pocket) {
                    found.push((what, pocket));
                }
            }
            Ok(found)
        })
    })
    .map_err(said)
}

/// The chains a chamfer of edges picked breaks, as read lately ([`chamfer_chains`]): by a number for
/// the bodies' geometry, the plane, the points and the tool's numbers.
static CHAMFER_CHAINS: std::sync::Mutex<Vec<(u64, Vec<solidcraft_cam::ChamferChain>)>> = std::sync::Mutex::new(Vec::new());

/// The closed chains of level edges `picks` name (points on edges, in model coordinates) for a
/// chamfer along them (decision 0042 of the CAM work), in the setup's WCS: each at its own
/// height, with the side of it the part is on, read a hair below the chamfer's lower edge
/// (`leg` below the edge); the air beside each checked open from the tool's tip (`tip` below
/// the edge) up, `reach` from it. Refused, with the reason: a chain that does not close, one
/// with no upright wall under it, and one with something in the tool's way.
fn chamfer_chains(
    s: &Session,
    cmd: &str,
    setup: &Setup,
    p: &Placement,
    picks: &[[f64; 3]],
    (leg, tip, reach): (f64, f64, f64),
) -> std::result::Result<Vec<solidcraft_cam::ChamferChain>, String> {
    let plane = solidcraft_kernel::api::Plane { origin: p.origin, x: p.x_axis, y: p.y_axis };
    let points: Vec<solidcraft_kernel::api::Vec3> = picks.iter().map(|at| solidcraft_kernel::api::Vec3 { x: at[0], y: at[1], z: at[2] }).collect();
    let flat: Vec<f64> = picks.iter().flatten().copied().collect();
    with_bodies(s, cmd, setup, |bodies| {
        let named: Vec<(&str, &solidcraft_kernel::Body)> = bodies.iter().map(|b| (b.name.as_str(), &b.body)).collect();
        let chains = read_or_kept(&CHAINS, reading_key(bodies, &plane, &flat), || {
            super::cam_chains::chains(&named, &plane, &points).map_err(|e| bad(cmd, e))
        })?;
        if chains.is_empty() {
            return Err(bad(cmd, "no edges are picked"));
        }
        if let Some(open) = chains.iter().find(|c| !c.closed) {
            let end = open.segs.last().map(|seg| seg.end()).unwrap_or(solidcraft_kernel::api::Vec2 { x: 0.0, y: 0.0 });
            return Err(bad(
                cmd,
                format!(
                    "the chain of edges picked does not close: it ends at X {:.3} mm Y {:.3} mm (where its wall ends, or two edges go on): a chamfer along an open chain is not cut yet, so pick edges that go all the way round",
                    end.x, end.y
                ),
            ));
        }
        let mut asked = flat.clone();
        asked.extend([leg, tip, reach, p.model.max.z]);
        read_or_kept(&CHAMFER_CHAINS, reading_key(bodies, &plane, &asked), || {
            let mut finder = super::cam_pockets::Finder::new(&named, &plane, p.model.max.z);
            let mut found = Vec::with_capacity(chains.len());
            for chain in &chains {
                let start = chain.segs.first().map(|seg| seg.start()).unwrap_or(solidcraft_kernel::api::Vec2 { x: 0.0, y: 0.0 });
                let what = format!("the chain at X {:.3} mm Y {:.3} mm Z {:.3} mm", start.x, start.y, chain.z);
                let ring = solidcraft_kernel::api::Loop2 { segs: chain.segs.clone() }.ccw();
                let wall = finder.chamfer_wall(&ring, chain.z - leg - CHAMFER_WALL_BELOW, chain.z - tip, reach, &what).map_err(|e| bad(cmd, e))?;
                found.push(solidcraft_cam::ChamferChain { top: chain.z, wall });
            }
            Ok(found)
        })
    })
    .map_err(said)
}

/// A chain of edges picked on the model, as a form shows it (decision 0038 of the CAM work).
#[derive(Clone, Debug, PartialEq)]
pub struct PickedChain {
    /// The body it is on, and the lowest of its edges' numbers: what tells one chain from another.
    pub body: String,
    pub first_edge: usize,
    pub closed: bool,
    /// Its length, mm, and its Z in the setup's WCS.
    pub length: f64,
    pub z: f64,
}

/// The chain of level edges the point `at` (model coordinates) is on, for a contour of the setup
/// `id` to go round; why there is none. It reads the design and changes nothing.
pub fn manufacture_chain_at(s: &Session, id: &str, at: [f64; 3]) -> std::result::Result<PickedChain, String> {
    const CMD: &str = "cam.op.contour";
    let d = manufacture_data(&s.doc)?;
    let setup = d.setups.iter().find(|x| x.id == id).ok_or_else(|| format!("the design has no setup '{id}'"))?;
    let p = cam_origin::place(s, CMD, setup).map_err(said)?.placement;
    let plane = solidcraft_kernel::api::Plane { origin: p.origin, x: p.x_axis, y: p.y_axis };
    let point = solidcraft_kernel::api::Vec3 { x: at[0], y: at[1], z: at[2] };
    with_bodies(s, CMD, setup, |bodies| {
        let named: Vec<(&str, &solidcraft_kernel::Body)> = bodies.iter().map(|b| (b.name.as_str(), &b.body)).collect();
        let chains = super::cam_chains::chains(&named, &plane, &[point]).map_err(|e| bad(CMD, e))?;
        let chain = chains.first().ok_or_else(|| bad(CMD, "no chain there"))?;
        Ok(PickedChain {
            body: named.get(chain.body).map_or_else(String::new, |(name, _)| (*name).to_string()),
            first_edge: chain.edges.iter().copied().min().unwrap_or(0),
            closed: chain.closed,
            length: chain.length(),
            z: (chain.z * 1e9).round() / 1e9,
        })
    })
    .map_err(said)
}

/// The opening each of `points` is in ([`super::cam_pockets::Finder::opening_at`]), in their
/// order, in the setup's WCS: read from the model, or as read lately from the same geometry.
fn openings_at(
    s: &Session,
    cmd: &str,
    setup: &Setup,
    p: &Placement,
    points: &[[f64; 2]],
    bottom: Option<f64>,
) -> std::result::Result<Vec<super::cam_pockets::Pocket>, String> {
    let plane = solidcraft_kernel::api::Plane { origin: p.origin, x: p.x_axis, y: p.y_axis };
    // What the reading was asked: the part's top and bottom, the bottom given (or that none
    // was), and the points.
    let asked: Vec<f64> = [p.model.max.z, p.model.min.z, f64::from(u8::from(bottom.is_some())), bottom.unwrap_or(0.0)]
        .into_iter()
        .chain(points.iter().flatten().copied())
        .collect();
    with_bodies(s, cmd, setup, |bodies| {
        read_or_kept(&OPENINGS, reading_key(bodies, &plane, &asked), || {
            let named: Vec<(&str, &solidcraft_kernel::Body)> = bodies.iter().map(|b| (b.name.as_str(), &b.body)).collect();
            let mut finder = super::cam_pockets::Finder::new(&named, &plane, p.model.max.z);
            let mut found = Vec::with_capacity(points.len());
            for at in points {
                let at = solidcraft_kernel::api::Vec2 { x: at[0], y: at[1] };
                found.push(finder.opening_at(at, bottom, p.model.min.z).map_err(|e| bad(cmd, e))?);
            }
            Ok(found)
        })
    })
    .map_err(said)
}

/// The openings an inside contour goes round (decision 0021 of the CAM work), in the setup's WCS,
/// one for each of `points` in their order, and the height their walls were read at: `bottom`
/// when given (the part's own bottom when it is under that), else the floor under the points,
/// or the part's bottom where they go through it. The openings of one operation are cut to one
/// depth.
fn openings_of(
    s: &Session,
    cmd: &str,
    setup: &Setup,
    p: &Placement,
    points: &[[f64; 2]],
    bottom: Option<f64>,
) -> std::result::Result<(f64, Vec<solidcraft_kernel::api::Region2>), String> {
    let found = openings_at(s, cmd, setup, p, points, bottom)?;
    let Some(floor) = found.first().map(|opening| opening.floor) else { return Err("an inside contour needs an opening to go round".into()) };
    if let Some(other) = found.iter().find(|opening| (opening.floor - floor).abs() > 1e-6) {
        return Err(format!(
            "the openings are cut to different depths (Z {floor} mm and Z {} mm): make an operation for each depth, or give the bottom",
            other.floor
        ));
    }
    Ok((floor, found.into_iter().map(|opening| opening.region).collect()))
}

/// About how wide a tool can be and still pass everywhere in `region`, whose widest circle is
/// `widest` across: twice how far its walls can move in before it comes apart or an island's
/// room meets a wall's or another island's. Looked for from the walls inwards (a part that
/// comes apart and then vanishes would look whole again), in sixteen steps and then six halvings.
fn passes_everywhere(region: &solidcraft_kernel::api::Region2, widest: f64) -> f64 {
    let whole = |moved: f64| {
        solidcraft_cam::offset_region(region, moved)
            .is_ok_and(|left| left.len() == 1 && left.first().is_some_and(|one| one.holes.len() == region.holes.len()))
    };
    let (mut passes, mut fails) = (0.0, None);
    for step in 1..=16 {
        // Just short of the widest circle itself, where nothing is left to be whole.
        let moved = 0.5 * widest * (f64::from(step) / 16.0).min(0.999);
        if whole(moved) {
            passes = moved;
        } else {
            fails = Some(moved);
            break;
        }
    }
    let Some(mut fails) = fails else { return widest };
    for _ in 0..6 {
        let between = 0.5 * (passes + fails);
        if whole(between) {
            passes = between;
        } else {
            fails = between;
        }
    }
    (2.0 * passes * 100.0).floor() / 100.0
}

/// The pockets the setup `setup` can cut, as a form or a script reads them.
fn found_pockets(s: &Session, cmd: &str, setup: &Setup) -> std::result::Result<Vec<FoundPocket>, String> {
    let p = cam_origin::place(s, cmd, setup).map_err(said)?.placement;
    let round = |v: f64| (v * 1e9).round() / 1e9;
    let mut out = Vec::new();
    for (at, pocket) in pockets_of(s, cmd, setup, &p, None)? {
        // A pocket open at a side is its whole floor, the outlines of all its faces. It has no
        // wall all round to fit a tool in: a tool must be narrower than the widest place
        // between what stands on its floor and round it.
        let outlines: Vec<&solidcraft_kernel::api::Loop2> = match &pocket.open {
            None => vec![&pocket.region.outer],
            Some(open) => open.floor.iter().map(|face| &face.outer).collect(),
        };
        let around = outlines.iter().flat_map(|l| l.segs.iter()).fold(solidcraft_geom::Aabb2::EMPTY, |b, seg| b.union(&seg.bounds()));
        let (widest, passes, islands, area) = match &pocket.open {
            None => {
                let widest = (2.0 * pocket.region.inradius(1e-4) * 100.0).round() / 100.0;
                (widest, passes_everywhere(&pocket.region, widest), pocket.region.holes.len(), pocket.region.area())
            }
            Some(open) => {
                let widest = (open.across() * 100.0).round() / 100.0;
                (widest, widest, open.islands(), outlines.iter().map(|l| l.signed_area().abs()).sum::<f64>())
            }
        };
        out.push(FoundPocket {
            at: [round(at.x), round(at.y)],
            floor: round(pocket.floor),
            depth: round(p.model.max.z - pocket.floor),
            widest,
            passes,
            size: [round(around.max.x - around.min.x), round(around.max.y - around.min.y)],
            islands,
            area,
            open: pocket.open.is_some(),
        });
    }
    Ok(out)
}

fn setup_pockets(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.setup.pockets";
    let p: CamSetupPocketsParams = parse(CMD, "parameters", p)?;
    let d = load(s, CMD)?;
    let setup = d.setups.iter().find(|x| x.id == p.id).ok_or_else(|| bad(CMD, format!("the design has no setup '{}'", p.id)))?;
    let pockets = found_pockets(s, CMD, setup).map_err(|e| bad(CMD, e))?;
    reply(CMD, CamSetupPockets { id: p.id, pockets })
}

/// The closed pockets the setup `id` can cut, for a form to offer; why not, when the setup can't
/// be placed or a body can't be read. It reads the design and changes nothing.
pub fn manufacture_pockets(s: &Session, id: &str) -> std::result::Result<Vec<FoundPocket>, String> {
    const CMD: &str = "cam.setup.pockets";
    let d = manufacture_data(&s.doc)?;
    let setup = d.setups.iter().find(|x| x.id == id).ok_or_else(|| format!("the design has no setup '{id}'"))?;
    found_pockets(s, CMD, setup)
}

/// Which of the pockets [`manufacture_pockets`] lists for the setup `id` the point `at` of the
/// model was picked on, on its floor or on its wall: its place in that list, or `None` where
/// the point is on no pocket (decision 0030 of the CAM work). For a form to turn a click on the
/// model into a pocket; why not, when the setup can't be placed or a body can't be read. It
/// reads the design and changes nothing.
pub fn manufacture_pocket_at(s: &Session, id: &str, at: solidcraft_kernel::api::Vec3) -> std::result::Result<Option<usize>, String> {
    const CMD: &str = "cam.setup.pockets";
    let d = manufacture_data(&s.doc)?;
    let setup = d.setups.iter().find(|x| x.id == id).ok_or_else(|| format!("the design has no setup '{id}'"))?;
    let p = cam_origin::place(s, CMD, setup).map_err(said)?.placement;
    let found = pockets_of(s, CMD, setup, &p, None)?;
    Ok(super::cam_pockets::picked(found.iter().map(|(_, pocket)| pocket), in_wcs(&p, at), p.model.max.z))
}

/// A point of the model in a placed setup's WCS, where what was found on the model is measured.
pub(super) fn in_wcs(p: &Placement, at: solidcraft_kernel::api::Vec3) -> solidcraft_kernel::api::Vec3 {
    let from = solidcraft_kernel::api::Vec3 { x: at.x - p.origin.x, y: at.y - p.origin.y, z: at.z - p.origin.z };
    let along = |axis: solidcraft_kernel::api::Vec3| from.x * axis.x + from.y * axis.y + from.z * axis.z;
    solidcraft_kernel::api::Vec3 { x: along(p.x_axis), y: along(p.y_axis), z: along(p.z_axis) }
}

/// The diameter of a wall that is a circle: arcs about one centre, of one radius.
fn round_wall(wall: &solidcraft_kernel::api::Loop2) -> Option<f64> {
    let mut circle: Option<(solidcraft_kernel::api::Vec2, f64)> = None;
    for seg in &wall.segs {
        let solidcraft_kernel::api::Seg2::Arc { center, radius, .. } = *seg else { return None };
        match circle {
            None => circle = Some((center, radius)),
            Some((about, of)) if measure::apart(about, center) <= 1e-6 && (of - radius).abs() <= 1e-6 => {}
            Some(_) => return None,
        }
    }
    circle.map(|(_, radius)| 2.0 * radius)
}

/// An opening of a placed setup as it is found: whether it goes through the part, a point in it
/// and its region.
type FoundRegion = (bool, (solidcraft_kernel::api::Vec2, super::cam_pockets::Pocket));

/// The openings of a placed setup with their regions, in the setup's WCS: the ones through the
/// part, then its closed pockets, each kind the largest first, and whether each goes through.
/// What the lists of openings and of slots are made from, and what a picked point is looked
/// for in.
fn found_regions(s: &Session, cmd: &str, setup: &Setup, p: &Placement) -> std::result::Result<Vec<FoundRegion>, String> {
    let plane = solidcraft_kernel::api::Plane { origin: p.origin, x: p.x_axis, y: p.y_axis };
    let windows = with_bodies(s, cmd, setup, |bodies| {
        let named: Vec<(&str, &solidcraft_kernel::Body)> = bodies.iter().map(|b| (b.name.as_str(), &b.body)).collect();
        super::cam_pockets::Finder::new(&named, &plane, p.model.max.z).windows(p.model.min.z).map_err(|e| bad(cmd, e))
    })
    .map_err(said)?;
    // A wall goes all round a closed pocket only: one open at a side is no opening.
    let pockets = pockets_of(s, cmd, setup, p, None)?.into_iter().filter(|(_, pocket)| pocket.open.is_none());
    Ok(windows.into_iter().map(|found| (true, found)).chain(pockets.map(|found| (false, found))).collect())
}

/// Which of the openings [`manufacture_openings`] lists for the setup `id` the point `at` of
/// the model was picked on, on its wall or on its floor: its place in that list, or `None`
/// where the point is on no opening (decision 0030 of the CAM work). It reads the design and
/// changes nothing.
pub fn manufacture_opening_at(s: &Session, id: &str, at: solidcraft_kernel::api::Vec3) -> std::result::Result<Option<usize>, String> {
    const CMD: &str = "cam.setup.openings";
    let d = manufacture_data(&s.doc)?;
    let setup = d.setups.iter().find(|x| x.id == id).ok_or_else(|| format!("the design has no setup '{id}'"))?;
    let p = cam_origin::place(s, CMD, setup).map_err(said)?.placement;
    let found = found_regions(s, CMD, setup, &p)?;
    Ok(super::cam_pockets::picked(found.iter().map(|(_, (_, opening))| opening), in_wcs(&p, at), p.model.max.z))
}

/// Which of the slots [`manufacture_slots`] lists for the setup `id` the point `at` of the model
/// was picked on: its place in that list, or `None` where the point is on no slot (an opening
/// that is no slot is none). It reads the design and changes nothing.
pub fn manufacture_slot_at(s: &Session, id: &str, at: solidcraft_kernel::api::Vec3) -> std::result::Result<Option<usize>, String> {
    const CMD: &str = "cam.setup.slots";
    let d = manufacture_data(&s.doc)?;
    let setup = d.setups.iter().find(|x| x.id == id).ok_or_else(|| format!("the design has no setup '{id}'"))?;
    let p = cam_origin::place(s, CMD, setup).map_err(said)?.placement;
    let found = found_regions(s, CMD, setup, &p)?;
    let slots = found.iter().map(|(_, (_, opening))| opening).filter(|opening| solidcraft_cam::slot_line(&opening.region).is_ok());
    Ok(super::cam_pockets::picked(slots, in_wcs(&p, at), p.model.max.z))
}

/// How near a free-form curve the straight lines it is engraved as stay, mm.
const ENGRAVE_CURVE_TOLERANCE: f64 = 0.01;
/// How far a sketch's plane may lean from facing the tool, as the sine of the angle.
const ENGRAVE_PLANE_LEAN: f64 = 1e-6;

/// The drawn curves of the sketch `name` for a setup placed at `p`, as an engraving follows
/// them (decision 0032 of the CAM work): the Z of the sketch's plane and its curves as lines
/// and arcs, both in the setup's WCS. Drawn curves are what a profile is made of: not
/// construction or centre lines, and not what is projected from the model, but text is.
/// Free-form curves come as short straight lines within [`ENGRAVE_CURVE_TOLERANCE`] of them.
fn sketch_curves(s: &Session, p: &Placement, name: &str) -> std::result::Result<(f64, Vec<solidcraft_kernel::api::Seg2>), String> {
    use solidcraft_kernel::api::{Seg2, Vec2};
    let world = s.world_state().map_err(|e| e.to_string())?;
    let found = world.sketches.iter().find(|ss| ss.name == name).ok_or_else(|| format!("the design has no sketch '{name}'"))?;
    let dot = |a: solidcraft_kernel::api::Vec3, b: solidcraft_kernel::api::Vec3| a.x * b.x + a.y * b.y + a.z * b.z;
    let plane = &found.plane;
    // The sketch's own X and Y as the setup sees them: flat in its XY when the plane faces the tool.
    let (xx, xy, yx, yy) = (dot(plane.x, p.x_axis), dot(plane.x, p.y_axis), dot(plane.y, p.x_axis), dot(plane.y, p.y_axis));
    let lean = dot(plane.x, p.z_axis).abs().max(dot(plane.y, p.z_axis).abs());
    if !(lean <= ENGRAVE_PLANE_LEAN) {
        return Err(format!("sketch '{name}' does not face the tool: its plane has to be parallel to the setup's XY"));
    }
    let origin = in_wcs(p, plane.origin);
    let at = |q: Vec2| Vec2 { x: origin.x + q.x * xx + q.y * yx, y: origin.y + q.x * xy + q.y * yy };
    // Seen from the tool a sketch drawn on the underside is mirrored: its arcs turn the other way.
    let turn = (xx * yy - yx * xy).signum();
    let sk = &found.sketch;
    let mut pieces = Vec::new();
    for (i, curve) in sk.curves.iter().enumerate() {
        if curve.construction || curve.centerline || (curve.link.is_some() && !sk.is_text_curve(i)) {
            continue;
        }
        for seg in sk.segs(i) {
            match seg {
                Seg2::Line { a, b } => pieces.push(Seg2::Line { a: at(a), b: at(b) }),
                Seg2::Arc { center, radius, start, sweep } => {
                    let (c, from) = (at(center), at(Vec2 { x: center.x + start.cos(), y: center.y + start.sin() }));
                    pieces.push(Seg2::Arc { center: c, radius, start: measure::bearing(c, from), sweep: sweep * turn });
                }
                other => {
                    let points = other.polyline(ENGRAVE_CURVE_TOLERANCE);
                    pieces.extend(points.windows(2).filter_map(|w| Some(Seg2::Line { a: at(*w.first()?), b: at(*w.get(1)?) })));
                }
            }
        }
    }
    Ok((origin.z, pieces))
}

/// The sketches an engraving can follow in the setup `id`, for a form to offer: those whose
/// plane faces the tool and that have drawn curves, in the design's order. It reads the design
/// and changes nothing.
pub fn manufacture_sketches(s: &Session, id: &str) -> std::result::Result<Vec<crate::schema::manufacture::FoundSketch>, String> {
    const CMD: &str = "cam.op.engrave";
    let d = manufacture_data(&s.doc)?;
    let setup = d.setups.iter().find(|x| x.id == id).ok_or_else(|| format!("the design has no setup '{id}'"))?;
    let p = cam_origin::place(s, CMD, setup).map_err(said)?.placement;
    let world = s.world_state().map_err(|e| e.to_string())?;
    let mut found: Vec<crate::schema::manufacture::FoundSketch> = Vec::new();
    for sketch in &world.sketches {
        // One of a name is offered: the first, which is the one the operation would read.
        if found.iter().any(|known| known.name == sketch.name) {
            continue;
        }
        let Ok((z, pieces)) = sketch_curves(s, &p, &sketch.name) else { continue };
        if pieces.is_empty() {
            continue;
        }
        let length = pieces.iter().map(solidcraft_geom::Seg2Geom::length).sum::<f64>();
        found.push(crate::schema::manufacture::FoundSketch { name: sketch.name.clone(), pieces: pieces.len(), length, z });
    }
    Ok(found)
}

/// The edges a chamfer of `params` (as `cam.op.chamfer` takes them; whichever edges they name)
/// could break, in the setup's WCS: where the setup sits, the Z of the edge, the chamfer's
/// width, the part's outline at the chamfer's lower edge, and the openings in the part's top
/// whose rims the tool can break (each open as far down as its point goes).
type ChamferEdgesFound = (Placement, f64, f64, Vec<solidcraft_kernel::api::Loop2>, Vec<solidcraft_kernel::api::Region2>);

fn chamfer_edges(s: &Session, params: &Value) -> std::result::Result<ChamferEdgesFound, String> {
    const CMD: &str = "cam.op.chamfer";
    let (id, _, number, operation) = proposed(CMD, given(params)).map_err(said)?;
    let heights = proposed_heights(CMD, given(params)).map_err(said)?;
    let OperationKind::Chamfer { chamfer } = operation else { return Err("the parameters are not a chamfer's".into()) };
    // Whichever edges are named, the heights are the same.
    let chamfer = ChamferOp { edges: ChamferEdges::All, outside: false, openings: Vec::new(), ..chamfer };
    let d = manufacture_data(&s.doc)?;
    let setup = d.setups.iter().find(|x| x.id == id).ok_or_else(|| format!("the design has no setup '{id}'"))?;
    let tool = d.tool(number).map_err(|e| e.to_string())?;
    let p = cam_origin::place(s, CMD, setup).map_err(said)?.placement;
    let op = Operation {
        id: String::new(),
        name: String::new(),
        tool: tool.reference(),
        suppressed: false,
        heights,
        operation: OperationKind::Manual { toolpath: Toolpath::default() },
    };
    let mut chamfer = chamfer;
    if let Some(top) = Levels::of(&op, &p).top(chamfer.top.unwrap_or(p.model.max.z))? {
        chamfer.top = Some(top);
    }
    let wall = chamfer.wall_height(tool, &p).map_err(|e| e.to_string())?;
    let tip = chamfer.tip_height(tool, &p).map_err(|e| e.to_string())?;
    let (_, outline) = outline_at(s, CMD, setup, &p, Some(wall - CHAMFER_WALL_BELOW))?;
    let (rims, _) = rims_of(s, CMD, setup, &p, wall - CHAMFER_WALL_BELOW, tip)?;
    let top = chamfer.top.unwrap_or(p.model.max.z);
    Ok((p, top, chamfer.width.unwrap_or(solidcraft_cam::DEFAULT_CHAMFER_WIDTH), outline, rims))
}

/// The openings whose rims a chamfer of `params` (as `cam.op.chamfer` takes them) can break: a
/// point in each, X and Y in the setup's WCS, as the chamfer's `openings` takes them (decision
/// 0030 of the CAM work). It reads the design and changes nothing.
pub fn manufacture_rims(s: &Session, params: &Value) -> std::result::Result<Vec<[f64; 2]>, String> {
    let (.., rims) = chamfer_edges(s, params)?;
    Ok(rims
        .iter()
        .map(|rim| {
            let air =
                solidcraft_kernel::api::Region2 { outer: rim.outer.ccw(), holes: rim.holes.iter().map(|island| island.ccw().reversed()).collect() };
            // To the micron's thousandth: a point well inside stays inside, and reads as a number.
            let at = air.interior_point();
            [(at.x * 1e6).round() / 1e6, (at.y * 1e6).round() / 1e6]
        })
        .collect())
}

/// Which of [`manufacture_rims`]'s openings each of `points` is in, if any (X and Y in the setup's
/// WCS, as it gives them): the same openings again, where the chamfer's numbers changed which of
/// them the tool can break. It reads the design and changes nothing.
pub fn manufacture_rims_with(s: &Session, params: &Value, points: &[[f64; 2]]) -> std::result::Result<Vec<Option<usize>>, String> {
    let (.., rims) = chamfer_edges(s, params)?;
    Ok(points.iter().map(|at| rim_of(&rims, solidcraft_kernel::api::Vec2 { x: at[0], y: at[1] })).collect())
}

/// How far a picked point may be from an edge's wall and still be on it, mm, more than the
/// chamfer's width: a model that has the chamfer on it is clicked on the chamfer's own face.
const RIM_PICK_REACH: f64 = 0.05;

/// Which edge of a chamfer of `params` the point `at` of the model was picked for: 0 the
/// outside edge (the point is on the part's outer wall), `k + 1` the rim of the opening `k` of
/// [`manufacture_rims`] (on its wall, on its floor, or on what stands in it), `None` where it
/// says neither: on the part's top, which is next to every edge, or in an opening the tool's
/// point has no room in. The nearest wall wins. It reads the design and changes nothing.
pub fn manufacture_rim_at(s: &Session, params: &Value, at: solidcraft_kernel::api::Vec3) -> std::result::Result<Option<usize>, String> {
    let (p, top, width, outline, rims) = chamfer_edges(s, params)?;
    let at = in_wcs(&p, at);
    let q = solidcraft_kernel::api::Vec2 { x: at.x, y: at.y };
    let reach = width + RIM_PICK_REACH;
    let on_the_part = at.z < top - 1e-6
        && at.z >= p.model.min.z - reach
        && (p.model.min.x - reach..=p.model.max.x + reach).contains(&q.x)
        && (p.model.min.y - reach..=p.model.max.y + reach).contains(&q.y);
    if !on_the_part {
        return Ok(None);
    }
    let within = |l: &solidcraft_kernel::api::Loop2| solidcraft_kernel::api::Region2 { outer: l.ccw(), holes: Vec::new() }.contains(q);
    let from = |l: &solidcraft_kernel::api::Loop2| {
        l.segs.iter().map(|seg| measure::apart(seg.point_at(seg.closest_param(q)), q)).fold(f64::INFINITY, f64::min)
    };
    // The part's own outside: the outlines that are in no other (what stands in a pocket has
    // an outline of its own just under the top, which is an inside edge).
    let outer: Vec<&solidcraft_kernel::api::Loop2> = outline
        .iter()
        .filter(|l| {
            l.segs.first().is_some_and(|first| {
                !outline.iter().any(|other| {
                    !std::ptr::eq(other, *l) && solidcraft_kernel::api::Region2 { outer: other.ccw(), holes: Vec::new() }.contains(first.start())
                })
            })
        })
        .collect();
    let outside = outer.iter().map(|l| from(l)).fold(f64::INFINITY, f64::min);
    let nearest = rims
        .iter()
        .enumerate()
        .map(|(k, rim)| (k, std::iter::once(&rim.outer).chain(&rim.holes).map(from).fold(f64::INFINITY, f64::min)))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    Ok(match nearest {
        // On a wall, or on a chamfer the model has there: the nearer wall's edge.
        Some((k, far)) if far <= reach && far <= outside => Some(k + 1),
        _ if outside <= reach => Some(0),
        // Away from every wall: on an opening's floor, or on the part's outside lower down.
        _ => rim_of(&rims, q).map(|k| k + 1).or_else(|| (!outer.iter().any(|l| within(l))).then_some(0)),
    })
}

/// The openings the setup `setup` has for an inside contour, as a form or a script reads them:
/// the ones through the part, then its closed pockets, each kind the largest first.
fn found_openings(s: &Session, cmd: &str, setup: &Setup) -> std::result::Result<Vec<FoundOpening>, String> {
    let p = cam_origin::place(s, cmd, setup).map_err(said)?.placement;
    let round = |v: f64| (v * 1e9).round() / 1e9;
    Ok(found_regions(s, cmd, setup, &p)?
        .into_iter()
        .map(|(through, (at, opening))| {
            let around = opening.region.outer.segs.iter().fold(solidcraft_geom::Aabb2::EMPTY, |b, seg| b.union(&seg.bounds()));
            FoundOpening {
                at: [round(at.x), round(at.y)],
                bottom: round(opening.floor),
                through,
                depth: round(p.model.max.z - opening.floor),
                widest: (2.0 * opening.region.inradius(1e-4) * 100.0).round() / 100.0,
                size: [round(around.max.x - around.min.x), round(around.max.y - around.min.y)],
                diameter: round_wall(&opening.region.outer).map(round),
                islands: opening.region.holes.len(),
                area: opening.region.area(),
            }
        })
        .collect())
}

fn setup_openings(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.setup.openings";
    let p: CamSetupOpeningsParams = parse(CMD, "parameters", p)?;
    let d = load(s, CMD)?;
    let setup = d.setups.iter().find(|x| x.id == p.id).ok_or_else(|| bad(CMD, format!("the design has no setup '{}'", p.id)))?;
    let openings = found_openings(s, CMD, setup).map_err(|e| bad(CMD, e))?;
    reply(CMD, CamSetupOpenings { id: p.id, openings })
}

/// The openings the setup `id` has for an inside contour, for a form to offer; why not, when
/// the setup can't be placed or a body can't be read. It reads the design and changes nothing.
pub fn manufacture_openings(s: &Session, id: &str) -> std::result::Result<Vec<FoundOpening>, String> {
    const CMD: &str = "cam.setup.openings";
    let d = manufacture_data(&s.doc)?;
    let setup = d.setups.iter().find(|x| x.id == id).ok_or_else(|| format!("the design has no setup '{id}'"))?;
    found_openings(s, CMD, setup)
}

/// The slots a slot operation cuts (decision 0026 of the CAM work), in the setup's WCS, one for
/// each of `points` in their order: the opening read from the model where the point is, and how
/// far down its wall was read: `bottom` when given (the part's own bottom when it is under
/// that), else the floor under the point, or the part's bottom where it goes through. Whether
/// each is a slot is the operation's to say.
fn slots_of(
    s: &Session,
    cmd: &str,
    setup: &Setup,
    p: &Placement,
    points: &[[f64; 2]],
    bottom: Option<f64>,
) -> std::result::Result<Vec<solidcraft_cam::SlotShape>, String> {
    let found = openings_at(s, cmd, setup, p, points, bottom)?;
    Ok(found.into_iter().map(|opening| solidcraft_cam::SlotShape { bottom: opening.floor, region: opening.region }).collect())
}

/// The slots the setup `setup` has, as a form or a script reads them: its openings through the
/// part and its closed pockets that are slots (the operation's own test, so what is offered is
/// what it cuts), the ones through the part first, each kind the largest first.
fn found_slots(s: &Session, cmd: &str, setup: &Setup) -> std::result::Result<Vec<crate::schema::manufacture::FoundSlot>, String> {
    let p = cam_origin::place(s, cmd, setup).map_err(said)?.placement;
    // To a millionth of a micron, and a zero without a minus sign.
    let round = |v: f64| (v * 1e9).round() / 1e9 + 0.0;
    Ok(found_regions(s, cmd, setup, &p)?
        .into_iter()
        .filter_map(|(through, (at, opening))| {
            let slot = solidcraft_cam::slot_line(&opening.region).ok()?;
            Some(crate::schema::manufacture::FoundSlot {
                at: [round(at.x), round(at.y)],
                bottom: round(opening.floor),
                through,
                depth: round(p.model.max.z - opening.floor),
                width: round(slot.width),
                length: round(solidcraft_geom::Seg2Geom::length(&slot.line)),
                curved: matches!(slot.line, solidcraft_kernel::api::Seg2::Arc { .. }),
            })
        })
        .collect())
}

fn setup_slots(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.setup.slots";
    let p: crate::schema::manufacture::CamSetupSlotsParams = parse(CMD, "parameters", p)?;
    let d = load(s, CMD)?;
    let setup = d.setups.iter().find(|x| x.id == p.id).ok_or_else(|| bad(CMD, format!("the design has no setup '{}'", p.id)))?;
    let slots = found_slots(s, CMD, setup).map_err(|e| bad(CMD, e))?;
    reply(CMD, crate::schema::manufacture::CamSetupSlots { id: p.id, slots })
}

/// The slots the setup `id` has, for a form to offer; why not, when the setup can't be placed or
/// a body can't be read. It reads the design and changes nothing.
pub fn manufacture_slots(s: &Session, id: &str) -> std::result::Result<Vec<crate::schema::manufacture::FoundSlot>, String> {
    const CMD: &str = "cam.setup.slots";
    let d = manufacture_data(&s.doc)?;
    let setup = d.setups.iter().find(|x| x.id == id).ok_or_else(|| format!("the design has no setup '{id}'"))?;
    found_slots(s, CMD, setup)
}

fn setup_measure(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.setup.measure";
    let p: CamSetupMeasureParams = parse(CMD, "parameters", p)?;
    let d = load(s, CMD)?;
    let setup = d.setups.iter().find(|x| x.id == p.id).ok_or_else(|| bad(CMD, format!("the design has no setup '{}'", p.id)))?;
    let cam_origin::Placed { placement, bodies, model, note } = cam_origin::place(s, CMD, setup)?;
    reply(
        CMD,
        CamSetupMeasured {
            id: p.id,
            bodies,
            model_box: serde_json::to_value(model).map_err(|e| bad(CMD, e.to_string()))?,
            placement: serde_json::to_value(placement).map_err(|e| bad(CMD, e.to_string()))?,
            notes: note.into_iter().collect(),
        },
    )
}

fn op_manual(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.op.manual";
    let p: CamOpManualParams = parse(CMD, "parameters", p)?;
    let toolpath: Toolpath = parse(CMD, "toolpath", &p.toolpath)?;
    let mut d = load(s, CMD)?;
    let tool = d.tool(p.tool).map_err(|e| bad(CMD, e.to_string()))?.reference();
    let id = next_id("op", d.setups.iter().flat_map(|x| &x.operations).map(|o| o.id.as_str()));
    let setup = d.setups.iter_mut().find(|x| x.id == p.setup).ok_or_else(|| bad(CMD, format!("the design has no setup '{}'", p.setup)))?;
    let name = p.name.unwrap_or_else(|| format!("Hand-made toolpath {}", setup.operations.len() + 1));
    setup.operations.push(Operation { id: id.clone(), name, tool, suppressed: false, heights: None, operation: OperationKind::Manual { toolpath } });
    let operations = setup.operations.len();
    store(s, CMD, &d)?;
    reply(CMD, CamOpWritten { id, setup: p.setup, operations })
}

fn op_drill(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.drill", "Drill", p)
}

fn op_face(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.face", "Face", p)
}

fn op_turn_face(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.turn_face", "Face", p)
}

fn op_turn_rough(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.turn_rough", "Rough", p)
}

fn op_turn_finish(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.turn_finish", "Finish", p)
}

fn op_turn_groove(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.turn_groove", "Groove", p)
}

fn op_turn_part_off(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.turn_part_off", "Part-off", p)
}

fn op_rough3d(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.rough3d", "3D Rough", p)
}

fn op_waterline(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.waterline", "Waterline", p)
}

fn op_turn_bore(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.turn_bore", "Bore", p)
}

fn op_turn_drill(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.turn_drill", "Drill", p)
}

fn op_turn_thread(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.turn_thread", "Thread", p)
}

fn op_contour(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.contour", "Contour", p)
}

fn op_bore(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.bore", "Bore", p)
}

fn op_pocket(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.pocket", "Pocket", p)
}

fn op_slot(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.slot", "Slot", p)
}

fn op_engrave(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.engrave", "Engrave", p)
}

fn op_thread(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.thread", "Thread Mill", p)
}

fn op_chamfer(s: &mut Session, p: &Value) -> Result<Value> {
    add_operation(s, "cam.op.chamfer", "Chamfer", p)
}

/// What the parameters of `cmd` (`cam.op.drill`, `cam.op.face`, `cam.op.contour`, `cam.op.pocket`
/// or `cam.op.chamfer`) describe: the setup's id, the name given, the tool's number and the operation.
fn proposed(cmd: &str, p: &Value) -> Result<(String, Option<String>, u32, OperationKind)> {
    match cmd {
        "cam.op.drill" => {
            let p: CamOpDrillParams = parse(cmd, "parameters", p)?;
            let drill: DrillOp = parse(cmd, "drill", &p.drill)?;
            Ok((p.setup, p.name, p.tool, OperationKind::Drill { drill }))
        }
        "cam.op.face" => {
            let p: CamOpFaceParams = parse(cmd, "parameters", p)?;
            let face: FaceOp = match &p.face {
                Some(v) => parse(cmd, "face", v)?,
                None => FaceOp::default(),
            };
            Ok((p.setup, p.name, p.tool, OperationKind::Face { face }))
        }
        "cam.op.turn_face" => {
            let p: crate::schema::manufacture::CamOpTurnFaceParams = parse(cmd, "parameters", p)?;
            let turn_face: solidcraft_cam::TurnFaceOp = match &p.turn_face {
                Some(v) => parse(cmd, "turn_face", v)?,
                None => solidcraft_cam::TurnFaceOp::default(),
            };
            Ok((p.setup, p.name, p.tool, OperationKind::TurnFace { turn_face }))
        }
        "cam.op.turn_rough" => {
            let p: crate::schema::manufacture::CamOpTurnRoughParams = parse(cmd, "parameters", p)?;
            let turn_rough: solidcraft_cam::TurnRoughOp = match &p.turn_rough {
                Some(v) => parse(cmd, "turn_rough", v)?,
                None => solidcraft_cam::TurnRoughOp::default(),
            };
            Ok((p.setup, p.name, p.tool, OperationKind::TurnRough { turn_rough }))
        }
        "cam.op.turn_finish" => {
            let p: crate::schema::manufacture::CamOpTurnFinishParams = parse(cmd, "parameters", p)?;
            let turn_finish: solidcraft_cam::TurnFinishOp = match &p.turn_finish {
                Some(v) => parse(cmd, "turn_finish", v)?,
                None => solidcraft_cam::TurnFinishOp::default(),
            };
            Ok((p.setup, p.name, p.tool, OperationKind::TurnFinish { turn_finish }))
        }
        "cam.op.turn_groove" => {
            let p: crate::schema::manufacture::CamOpTurnGrooveParams = parse(cmd, "parameters", p)?;
            let turn_groove: solidcraft_cam::TurnGrooveOp = match &p.turn_groove {
                Some(v) => parse(cmd, "turn_groove", v)?,
                None => solidcraft_cam::TurnGrooveOp::default(),
            };
            Ok((p.setup, p.name, p.tool, OperationKind::TurnGroove { turn_groove }))
        }
        "cam.op.turn_part_off" => {
            let p: crate::schema::manufacture::CamOpTurnPartOffParams = parse(cmd, "parameters", p)?;
            let turn_part_off: solidcraft_cam::TurnPartOffOp = match &p.turn_part_off {
                Some(v) => parse(cmd, "turn_part_off", v)?,
                None => solidcraft_cam::TurnPartOffOp::default(),
            };
            Ok((p.setup, p.name, p.tool, OperationKind::TurnPartOff { turn_part_off }))
        }
        "cam.op.turn_bore" => {
            let p: crate::schema::manufacture::CamOpTurnBoreParams = parse(cmd, "parameters", p)?;
            let turn_bore: solidcraft_cam::TurnBoreOp = match &p.turn_bore {
                Some(v) => parse(cmd, "turn_bore", v)?,
                None => solidcraft_cam::TurnBoreOp::default(),
            };
            Ok((p.setup, p.name, p.tool, OperationKind::TurnBore { turn_bore }))
        }
        "cam.op.turn_drill" => {
            let p: crate::schema::manufacture::CamOpTurnDrillParams = parse(cmd, "parameters", p)?;
            let turn_drill: solidcraft_cam::TurnDrillOp = match &p.turn_drill {
                Some(v) => parse(cmd, "turn_drill", v)?,
                None => solidcraft_cam::TurnDrillOp::default(),
            };
            Ok((p.setup, p.name, p.tool, OperationKind::TurnDrill { turn_drill }))
        }
        "cam.op.turn_thread" => {
            let p: crate::schema::manufacture::CamOpTurnThreadParams = parse(cmd, "parameters", p)?;
            let turn_thread: solidcraft_cam::TurnThreadOp = match &p.turn_thread {
                Some(v) => parse(cmd, "turn_thread", v)?,
                None => solidcraft_cam::TurnThreadOp::default(),
            };
            Ok((p.setup, p.name, p.tool, OperationKind::TurnThread { turn_thread }))
        }
        "cam.op.contour" => {
            let p: CamOpContourParams = parse(cmd, "parameters", p)?;
            let contour: ContourOp = match &p.contour {
                Some(v) => parse(cmd, "contour", v)?,
                None => ContourOp::default(),
            };
            Ok((p.setup, p.name, p.tool, OperationKind::Contour { contour }))
        }
        "cam.op.bore" => {
            // An inside contour by another name: whatever side it is given, it is cut inside.
            let p: CamOpContourParams = parse(cmd, "parameters", p)?;
            let mut contour: ContourOp = match &p.contour {
                Some(v) => parse(cmd, "contour", v)?,
                None => ContourOp::default(),
            };
            contour.side = ContourSide::Inside;
            Ok((p.setup, p.name, p.tool, OperationKind::Contour { contour }))
        }
        "cam.op.pocket" => {
            let p: CamOpPocketParams = parse(cmd, "parameters", p)?;
            let pocket: PocketOp = parse(cmd, "pocket", &p.pocket)?;
            Ok((p.setup, p.name, p.tool, OperationKind::Pocket { pocket }))
        }
        "cam.op.rough3d" => {
            let p: crate::schema::manufacture::CamOpRough3dParams = parse(cmd, "parameters", p)?;
            let rough3d: solidcraft_cam::Rough3dOp = match &p.rough3d {
                Some(v) => parse(cmd, "rough3d", v)?,
                None => solidcraft_cam::Rough3dOp::default(),
            };
            Ok((p.setup, p.name, p.tool, OperationKind::Rough3d { rough3d }))
        }
        "cam.op.waterline" => {
            let p: crate::schema::manufacture::CamOpWaterlineParams = parse(cmd, "parameters", p)?;
            let waterline: solidcraft_cam::WaterlineOp = match &p.waterline {
                Some(v) => parse(cmd, "waterline", v)?,
                None => solidcraft_cam::WaterlineOp::default(),
            };
            Ok((p.setup, p.name, p.tool, OperationKind::Waterline { waterline }))
        }
        "cam.op.slot" => {
            let p: crate::schema::manufacture::CamOpSlotParams = parse(cmd, "parameters", p)?;
            let slot: solidcraft_cam::SlotOp = parse(cmd, "slot", &p.slot)?;
            Ok((p.setup, p.name, p.tool, OperationKind::Slot { slot }))
        }
        "cam.op.engrave" => {
            let p: crate::schema::manufacture::CamOpEngraveParams = parse(cmd, "parameters", p)?;
            let engrave: solidcraft_cam::EngraveOp = parse(cmd, "engrave", &p.engrave)?;
            Ok((p.setup, p.name, p.tool, OperationKind::Engrave { engrave }))
        }
        "cam.op.thread" => {
            let p: crate::schema::manufacture::CamOpThreadParams = parse(cmd, "parameters", p)?;
            let thread: solidcraft_cam::ThreadOp = parse(cmd, "thread", &p.thread)?;
            Ok((p.setup, p.name, p.tool, OperationKind::Thread { thread }))
        }
        "cam.op.chamfer" => {
            let p: CamOpChamferParams = parse(cmd, "parameters", p)?;
            let chamfer: ChamferOp = match &p.chamfer {
                Some(v) => parse(cmd, "chamfer", v)?,
                None => ChamferOp::default(),
            };
            Ok((p.setup, p.name, p.tool, OperationKind::Chamfer { chamfer }))
        }
        other => Err(bad(other, "not a command that adds a drill, face, contour, bore, pocket, slot, engrave, thread, chamfer or turning operation")),
    }
}

/// The heights `p` (an operation command's parameters) give the operation (decision 0037 of the
/// CAM work), checked; none when they give none, or none but its own.
fn proposed_heights(cmd: &str, p: &Value) -> Result<Option<Heights>> {
    match p.get("heights") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let heights: Heights = parse(cmd, "heights", v)?;
            heights.validate().map_err(|e| bad(cmd, e.to_string()))?;
            Ok((heights != Heights::default()).then_some(heights))
        }
    }
}

/// The WCS Z of the point a height is from, when it is from one: without the last bits of the
/// placement's arithmetic, so that a point on a face at Z 20 reads as that face's height.
fn point_height(placement: &Placement, height: &HeightRef) -> Option<f64> {
    height.at.map(|at| (in_wcs(placement, solidcraft_kernel::api::Vec3 { x: at[0], y: at[1], z: at[2] }).z * 1e9).round() / 1e9)
}

/// The top and bottom an operation's heights give it on its setup's placement (decision 0037 of
/// the CAM work): each is the operation's own unless its heights say otherwise.
struct Levels {
    top: Option<HeightRef>,
    bottom: Option<HeightRef>,
    placement: Placement,
}

impl Levels {
    fn of(op: &Operation, placement: &Placement) -> Levels {
        let heights = op.heights.unwrap_or_default();
        Levels { top: heights.top, bottom: heights.bottom, placement: *placement }
    }

    fn z(&self, height: &HeightRef, own: f64) -> std::result::Result<f64, String> {
        height.resolve(&self.placement, own, point_height(&self.placement, height)).map_err(|e| e.to_string())
    }

    /// The operation's top, when its heights give one other than its own (`own`).
    fn top(&self, own: f64) -> std::result::Result<Option<f64>, String> {
        self.top.as_ref().map(|height| self.z(height, own)).transpose()
    }

    /// Its bottom likewise.
    fn bottom(&self, own: f64) -> std::result::Result<Option<f64>, String> {
        self.bottom.as_ref().map(|height| self.z(height, own)).transpose()
    }

    /// For a cut down to floors found on the model (Pocket, Slot): each floor and an offset when
    /// the bottom is from the feature (or from the setup), one Z otherwise.
    fn floors(&self) -> std::result::Result<(Option<f64>, Option<f64>), String> {
        match &self.bottom {
            None => Ok((None, None)),
            Some(height) if matches!(height.from, HeightFrom::Feature | HeightFrom::Setup) => {
                Ok((None, (height.offset != 0.0).then_some(height.offset)))
            }
            Some(height) => Ok((Some(self.z(height, 0.0)?), None)),
        }
    }

    /// Refuses a bottom for an operation whose depth comes from something else.
    fn no_bottom(&self, why: &str) -> std::result::Result<(), String> {
        match self.bottom {
            Some(_) => Err(format!("a bottom height is not for this operation: {why}")),
            None => Ok(()),
        }
    }
}

/// Adds the operation `cmd`'s parameters describe to its setup, named `word` and its place in
/// the setup when no name is given.
fn add_operation(s: &mut Session, cmd: &str, word: &str, p: &Value) -> Result<Value> {
    let (setup_id, name, tool, operation) = proposed(cmd, p)?;
    let heights = proposed_heights(cmd, p)?;
    let mut d = load(s, cmd)?;
    let tool = d.tool(tool).map_err(|e| bad(cmd, e.to_string()))?.reference();
    let id = next_id("op", d.setups.iter().flat_map(|x| &x.operations).map(|o| o.id.as_str()));
    let setup = d.setups.iter_mut().find(|x| x.id == setup_id).ok_or_else(|| bad(cmd, format!("the design has no setup '{setup_id}'")))?;
    let name = name.unwrap_or_else(|| format!("{word} {}", setup.operations.len() + 1));
    setup.operations.push(Operation { id: id.clone(), name, tool, suppressed: false, heights, operation });
    let operations = setup.operations.len();
    store(s, cmd, &d)?;
    reply(cmd, CamOpWritten { id, setup: setup_id, operations })
}

/// A trouble with `op`, saying which operation: one not made yet (a form's preview) has no id,
/// and its trouble is told as it is.
fn of(op: &Operation, trouble: impl std::fmt::Display) -> String {
    if op.id.is_empty() { trouble.to_string() } else { format!("operation {} ({}): {trouble}", op.id, op.name) }
}

/// One operation's toolpath, the numbers its strategy worked out, what to check and its notes.
struct Worked {
    toolpath: Toolpath,
    numbers: Value,
    warnings: Vec<Warning>,
    notes: Vec<String>,
    /// How far the toolpath is meant to cut into the part as the model has it, and where: a chamfer's
    /// depth at the edges it breaks, which the model may leave sharp. The simulation does not call
    /// that a gouge.
    into_part: IntoPart,
}

impl Worked {
    /// In words, what to check and then the notes.
    fn said(&self) -> Vec<String> {
        self.warnings.iter().map(|warning| &warning.text).chain(&self.notes).cloned().collect()
    }
}

/// The tool and the setup's placement a strategy works from. The placement is measured on the
/// model the first time an operation of the setup needs it.
fn tool_and_placement<'a>(
    s: &Session,
    cmd: &str,
    d: &'a ManufactureData,
    setup: &Setup,
    op: &Operation,
    placed: &mut Option<Placement>,
) -> Result<(&'a Tool, Placement)> {
    let tool = d.tool(op.tool).map_err(|e| bad(cmd, of(op, e)))?;
    let placement = match placed {
        Some(p) => *p,
        None => {
            let p = cam_origin::place(s, cmd, setup)?.placement;
            *placed = Some(p);
            p
        }
    };
    // The operation's own clearance and retract heights, where it has them (decision 0037).
    let Some(heights) = &op.heights else { return Ok((tool, placement)) };
    let point = |height: &Option<HeightRef>| height.as_ref().and_then(|h| point_height(&placement, h));
    let placement = heights.placed(&placement, (point(&heights.clearance), point(&heights.retract))).map_err(|e| bad(cmd, of(op, e)))?;
    Ok((tool, placement))
}

/// The top and depth of holes cut from `top` (`None`: the model's top) `depth` deep, as `op`'s
/// heights give them (decision 0037 of the CAM work): `None` when they are the operation's own.
/// The depth is from the top to the bottom, both the holes' own unless the heights say otherwise.
fn deep_enough(top: Option<f64>, depth: f64, placement: &Placement, op: &Operation) -> std::result::Result<Option<(f64, f64)>, String> {
    let levels = Levels::of(op, placement);
    if levels.top.is_none() && levels.bottom.is_none() {
        return Ok(None);
    }
    let own_top = top.unwrap_or(placement.model.max.z);
    let top = levels.top(own_top)?.unwrap_or(own_top);
    let bottom = levels.bottom(own_top - depth)?.unwrap_or(own_top - depth);
    if !(top - bottom > 0.0) {
        return Err(format!("the bottom (Z {bottom:.3} mm) must be below the top (Z {top:.3} mm)"));
    }
    Ok(Some((top, top - bottom)))
}

/// What to check where `toolpath` turns or cuts faster than the machine `setup` is on can (decision 0049).
fn too_fast(setup: &Setup, toolpath: &Toolpath) -> Option<String> {
    solidcraft_cam::machine(setup.machine.as_deref()).and_then(|machine| machine.too_fast(toolpath))
}

/// `op`'s toolpath from `start` ([`worked_out`]), with a note first where it is faster than the
/// setup's machine can cut: whatever shows, simulates, lists or posts an operation gets it here.
fn work(
    s: &Session,
    cmd: &str,
    d: &ManufactureData,
    setup: &Setup,
    op: &Operation,
    start: Option<solidcraft_kernel::api::Vec3>,
    placed: &mut Option<Placement>,
) -> Result<Worked> {
    let mut worked = worked_out(s, cmd, d, setup, op, start, placed)?;
    // Those that look at the whole tool beside what they cut (decision 0058 of the CAM work) have done so, and a
    // toolpath made by hand needs no part.
    use OperationKind::{Chamfer, Drill, Engrave, Manual};
    // A lathe's tool and bar are not a mill's cutter and block: the turning checks come with the turning simulation.
    if !matches!(op.operation, Manual { .. }) && !op.operation.turns() {
        let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
        if !matches!(op.operation, Drill { .. } | Chamfer { .. } | Engrave { .. }) {
            worked.warnings.extend(super::cam_clear::body_warnings(s, cmd, setup, &placement, tool, &worked.toolpath));
        }
        worked.warnings.extend(super::cam_clear::rapid_warnings(s, cmd, setup, &placement, tool, &worked.toolpath, goes_on(d, setup, op)));
        super::cam_clear::say_unsure_once(&mut worked.warnings);
    }
    if let Some(text) = too_fast(setup, &worked.toolpath) {
        worked.warnings.insert(0, Warning { about: About::Tool, text });
    }
    Ok(worked)
}

/// Whether `op` goes on with the tool number in the spindle: there is no change of tool before it, and
/// it comes straight from where the one before it ended, whatever the post (decision 0060 of the CAM work).
fn goes_on(d: &ManufactureData, setup: &Setup, op: &Operation) -> bool {
    let number = |op: &Operation| d.tool(op.tool).ok().map(|tool| tool.number);
    let before = setup.operations.iter().take_while(|before| before.id != op.id).filter(|before| !before.suppressed).last();
    before.is_some_and(|before| number(before) == number(op))
}

/// `op`'s toolpath from `start` (`None`: where the strategy begins): a hand-made one as given, a
/// strategy's worked out with its tool on the setup's placement.
fn worked_out(
    s: &Session,
    cmd: &str,
    d: &ManufactureData,
    setup: &Setup,
    op: &Operation,
    start: Option<solidcraft_kernel::api::Vec3>,
    placed: &mut Option<Placement>,
) -> Result<Worked> {
    let failed = |e: solidcraft_cam::Error| bad(cmd, of(op, e));
    let material = setup.material.as_deref();
    match &op.operation {
        OperationKind::Manual { toolpath } => Ok(Worked {
            toolpath: toolpath.clone(),
            numbers: Value::Object(Default::default()),
            warnings: Vec::new(),
            notes: Vec::new(),
            into_part: IntoPart::default(),
        }),
        OperationKind::Drill { drill } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            drill.validate().map_err(failed)?;
            // Each hole from its own top to its own depth, as the operation's heights have them
            // (decision 0040 of the CAM work).
            let each = super::cam_drill::holes_of(drill, tool, &placement, || holes(s, cmd, setup).map_err(said))
                .and_then(|found| {
                    let deep = |h: solidcraft_cam::HoleAt| deep_enough(Some(h.top), h.depth, &placement, op);
                    found
                        .into_iter()
                        .map(|h| Ok(deep(h)?.map_or(h, |(top, depth)| solidcraft_cam::HoleAt { top, depth, ..h })))
                        .collect::<std::result::Result<Vec<_>, String>>()
                })
                .map_err(|e| bad(cmd, of(op, e)))?;
            let done = drill.toolpath_of(&each, start, tool, &placement, material).map_err(failed)?;
            let numbers = serde_json::json!({"rpm": done.rpm, "feed": done.feed, "bottom": done.bottom, "r": done.r, "clearance": done.clearance});
            let into_part = super::cam_drill::into_part(drill, &each, tool);
            let mut warnings = done.warnings;
            let ways = super::cam_clear::ways_of_holes(&each, tool);
            warnings.extend(super::cam_clear::taller_warnings(s, cmd, setup, &placement, tool, &ways, &super::cam_clear::Cuts::Holes));
            if let Some(pitch) = super::cam_drill::tapped(drill, tool) {
                // What can't be looked for is not said: the holes are no part of the toolpath.
                let found = holes(s, cmd, setup).unwrap_or_default();
                let threaded = super::cam_drill::threaded(&each, tool);
                warnings.extend(super::cam_drill::thread_warnings(&found, &threaded, tool.number, tool.geometry.diameter, Some(pitch)));
            }
            Ok(Worked { toolpath: done.toolpath, numbers, warnings, notes: done.notes, into_part })
        }
        OperationKind::Face { face } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            let levels = Levels::of(op, &placement);
            let mut face = face.clone();
            if let Some(top) = levels.top(face.top.unwrap_or(placement.stock.max.z)).map_err(|e| bad(cmd, of(op, e)))? {
                face.top = Some(top);
            }
            if let Some(bottom) = levels.bottom(face.bottom.unwrap_or(placement.model.max.z)).map_err(|e| bad(cmd, of(op, e)))? {
                face.bottom = Some(bottom);
            }
            let done = face.toolpath(start, tool, &placement, material).map_err(failed)?;
            let numbers = serde_json::json!({
                "rpm": done.rpm, "feed": done.feed, "plunge_feed": done.plunge_feed, "levels": done.levels, "passes": done.passes, "stepover": done.stepover
            });
            Ok(Worked { toolpath: done.toolpath, numbers, warnings: done.warnings, notes: done.notes, into_part: IntoPart::default() })
        }
        OperationKind::Contour { contour } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            // Its numbers and tool first: what is wrong with them is said before the model is cut.
            contour.validate(tool).map_err(failed)?;
            let levels = Levels::of(op, &placement);
            let mut contour = contour.clone();
            if let Some(top) = levels.top(contour.top.unwrap_or(placement.stock.max.z)).map_err(|e| bad(cmd, of(op, e)))? {
                contour.top = Some(top);
            }
            // A bottom from anything but the opening or outline itself is where they are read;
            // from the feature, it is that bottom and the offset.
            let feature_bottom = levels.bottom.filter(|h| matches!(h.from, HeightFrom::Feature | HeightFrom::Setup));
            if feature_bottom.is_none()
                && let Some(bottom) = levels.bottom(placement.model.min.z).map_err(|e| bad(cmd, of(op, e)))?
            {
                contour.bottom = Some(bottom);
            }
            let mut along = false;
            let done = if !contour.edges.is_empty() {
                // Round chains of edges picked on the model (decision 0038), down to their own
                // height unless its heights say otherwise.
                let inside = contour.side == ContourSide::Inside;
                let given = (contour.bottom, feature_bottom.map_or(0.0, |h| h.offset));
                let picked = picked_chains(s, cmd, setup, &placement, &contour.edges, given, inside).map_err(|e| bad(cmd, of(op, e)))?;
                let contour = ContourOp { bottom: Some(picked.bottom), ..contour.clone() };
                along = !picked.open.is_empty();
                let round = if picked.loops.is_empty() {
                    None
                } else if inside {
                    let openings: Vec<solidcraft_kernel::api::Region2> =
                        picked.loops.into_iter().map(|outer| solidcraft_kernel::api::Region2 { outer, holes: Vec::new() }).collect();
                    Some(contour.toolpath_inside(start, tool, &placement, material, &openings).map_err(failed)?)
                } else {
                    Some(contour.toolpath(start, tool, &placement, material, &picked.loops).map_err(failed)?)
                };
                match round {
                    Some(done) => done,
                    // Along open chains (decision 0043), on the side away from what stands above
                    // the bottom.
                    None => contour.toolpath_along(start, tool, &placement, material, &picked.walls, &picked.open).map_err(failed)?,
                }
            } else if contour.side == ContourSide::Inside {
                // Round the inside of its openings, each read from the model where its point is,
                // down to the bottom it was given (as far as it says: a little under the part
                // breaks through) or, given none, to the one found.
                let (found, openings) = openings_of(s, cmd, setup, &placement, &contour.openings, contour.bottom).map_err(|e| bad(cmd, of(op, e)))?;
                let bottom = Some(contour.bottom.unwrap_or(found) + feature_bottom.map_or(0.0, |h| h.offset));
                ContourOp { bottom, ..contour.clone() }.toolpath_inside(start, tool, &placement, material, &openings).map_err(failed)?
            } else {
                let (found, outline) = outline_at(s, cmd, setup, &placement, contour.bottom).map_err(|e| bad(cmd, of(op, e)))?;
                if let Some(feature) = feature_bottom {
                    contour.bottom = Some(contour.bottom.unwrap_or(found) + feature.offset);
                }
                contour.toolpath(start, tool, &placement, material, &outline).map_err(failed)?
            };
            let numbers = serde_json::json!({
                "rpm": done.rpm, "feed": done.feed, "plunge_feed": done.plunge_feed, "top": done.top, "levels": done.levels,
                "stepdown": done.stepdown, "offset": done.offset, "passes": done.passes, "stepover": done.stepover, "round": done.round,
                "entries": done.entries, "leads": done.leads, "tabs": done.tabs, "tab_top": done.tab_top, "along": along
            });
            Ok(Worked { toolpath: done.toolpath, numbers, warnings: done.warnings, notes: done.notes, into_part: IntoPart::default() })
        }
        OperationKind::Pocket { pocket } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            // Its numbers and tool first: what is wrong with them is said before the model is cut.
            pocket.validate(tool).map_err(failed)?;
            let levels = Levels::of(op, &placement);
            let mut pocket = pocket.clone();
            if let Some(top) = levels.top(pocket.top.unwrap_or(placement.stock.max.z)).map_err(|e| bad(cmd, of(op, e)))? {
                pocket.top = Some(top);
            }
            if levels.bottom.is_some() {
                (pocket.bottom, pocket.floor_offset) = levels.floors().map_err(|e| bad(cmd, of(op, e)))?;
            }
            let shape = |found: super::cam_pockets::Pocket| PocketShape { floor: found.floor, region: found.region, open: found.open };
            let done = if pocket.edges.is_empty() {
                let found = pockets_of(s, cmd, setup, &placement, Some(&pocket.pockets)).map_err(|e| bad(cmd, of(op, e)))?;
                let shapes: Vec<PocketShape> = found.into_iter().map(|(_, found)| shape(found)).collect();
                pocket.toolpath(start, tool, &placement, material, &shapes).map_err(failed)?
            } else {
                // Inside chains of edges picked (decision 0041 of the CAM work).
                let found = chain_pockets(s, cmd, setup, &placement, &pocket.edges, pocket.bottom).map_err(|e| bad(cmd, of(op, e)))?;
                let (names, shapes): (Vec<String>, Vec<PocketShape>) = found.into_iter().map(|(name, found)| (name, shape(found))).unzip();
                pocket.toolpath_named(start, tool, &placement, material, &shapes, &names).map_err(failed)?
            };
            let numbers = serde_json::json!({
                "rpm": done.rpm, "feed": done.feed, "plunge_feed": done.plunge_feed, "ramp_feed": done.ramp_feed, "top": done.top,
                "levels": done.levels, "rings": done.rings.iter().map(Vec::len).collect::<Vec<_>>(), "stepdown": done.stepdown,
                "stepover": done.stepover, "offset": done.offset, "open": done.open, "finish": done.finish, "finish_levels": done.finish_levels,
                "finishing": done.finishing.iter().map(Vec::len).collect::<Vec<_>>(), "finish_leads": done.finish_leads,
                "rest": done.rest.iter().map(Vec::len).collect::<Vec<_>>()
            });
            // Rest machining goes by the tools that cut in the setup before it.
            let before = || {
                let earlier = setup.operations.iter().take_while(|o| o.id != op.id).filter(|o| !o.suppressed);
                earlier.filter_map(|o| d.tool(o.tool).ok()).collect::<Vec<_>>()
            };
            let rest = pocket.rest.and_then(|width| solidcraft_cam::rest_warning(tool, width, &before()));
            let warnings = done.warnings.into_iter().chain(rest).collect();
            Ok(Worked { toolpath: done.toolpath, numbers, warnings, notes: done.notes, into_part: IntoPart::default() })
        }
        OperationKind::Slot { slot } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            // Its numbers and tool first: what is wrong with them is said before the model is cut.
            slot.validate().map_err(failed)?;
            let levels = Levels::of(op, &placement);
            let mut slot = slot.clone();
            if let Some(top) = levels.top(slot.top.unwrap_or(placement.stock.max.z)).map_err(|e| bad(cmd, of(op, e)))? {
                slot.top = Some(top);
            }
            if levels.bottom.is_some() {
                (slot.bottom, slot.floor_offset) = levels.floors().map_err(|e| bad(cmd, of(op, e)))?;
            }
            let shapes = slots_of(s, cmd, setup, &placement, &slot.slots, slot.bottom).map_err(|e| bad(cmd, of(op, e)))?;
            let done = slot.toolpath(start, tool, &placement, material, &shapes).map_err(failed)?;
            let numbers = serde_json::json!({
                "rpm": done.rpm, "feed": done.feed, "plunge_feed": done.plunge_feed, "ramp_feed": done.ramp_feed, "top": done.top,
                "levels": done.levels, "stepdown": done.stepdown, "widths": done.widths, "lengths": done.lengths, "legs": done.legs,
                "left": done.left
            });
            Ok(Worked { toolpath: done.toolpath, numbers, warnings: done.warnings, notes: done.notes, into_part: IntoPart::default() })
        }
        OperationKind::Engrave { engrave } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            // Its numbers first: what is wrong with them is said before the sketch is read.
            engrave.validate().map_err(failed)?;
            let (surface, pieces) = sketch_curves(s, &placement, &engrave.sketch).map_err(|e| bad(cmd, of(op, e)))?;
            let levels = Levels::of(op, &placement);
            levels.no_bottom("an engraving goes its depth below its surface").map_err(|e| bad(cmd, of(op, e)))?;
            let mut engrave = engrave.clone();
            if let Some(top) = levels.top(engrave.top.unwrap_or(surface)).map_err(|e| bad(cmd, of(op, e)))? {
                engrave.top = Some(top);
            }
            let done = engrave.toolpath(start, tool, &placement, material, surface, &pieces).map_err(failed)?;
            let numbers = serde_json::json!({
                "rpm": done.rpm, "feed": done.feed, "plunge_feed": done.plunge_feed, "top": done.top, "z": done.z, "depth": done.depth,
                "width": done.width, "runs": done.runs.len(), "length": done.runs.iter().sum::<f64>()
            });
            let beside = super::cam_clear::engrave_warnings(s, cmd, setup, &placement, tool, &done);
            // The model has no groove: a cut this deep along the curves, into the surface, is the engraving.
            let into_part = super::cam_clear::engraved(&done).map_err(|e| bad(cmd, of(op, e)))?;
            let warnings = done.warnings.into_iter().chain(beside).collect();
            Ok(Worked { toolpath: done.toolpath, numbers, warnings, notes: done.notes, into_part })
        }
        OperationKind::Thread { thread } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            let thread = &deep_enough(thread.top, thread.depth, &placement, op)
                .map_err(|e| bad(cmd, of(op, e)))?
                .map_or_else(|| thread.clone(), |(top, depth)| solidcraft_cam::ThreadOp { top: Some(top), depth, ..thread.clone() });
            let done = thread.toolpath(start, tool, &placement, material).map_err(failed)?;
            let numbers = serde_json::json!({
                "rpm": done.rpm, "feed": done.feed, "centre_feed": done.centre_feed, "plunge_feed": done.plunge_feed, "top": done.top,
                "bottom": done.bottom, "pitch": done.pitch, "minor": done.minor, "passes": done.passes, "turns": done.turns
            });
            // Its tip goes lower than the thread.
            let lowest = done.toolpath.stats().map_or(done.bottom, |stats| stats.min.z.min(done.bottom));
            let threaded: Vec<_> = thread.holes.iter().map(|&at| super::cam_drill::ThreadedHole { at, lowest }).collect();
            let found = holes(s, cmd, setup).unwrap_or_default();
            let mut warnings = done.warnings;
            warnings.extend(super::cam_drill::thread_warnings(&found, &threaded, tool.number, thread.diameter, None));
            Ok(Worked { toolpath: done.toolpath, numbers, warnings, notes: done.notes, into_part: IntoPart::default() })
        }
        OperationKind::TurnFace { turn_face } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            let done = turn_face.toolpath(start, tool, &placement).map_err(failed)?;
            let numbers = serde_json::json!({
                "surface_speed": done.surface_speed, "top_speed": done.top_speed, "feed_per_rev": done.feed_per_rev, "passes": done.passes
            });
            Ok(Worked { toolpath: done.toolpath, numbers, warnings: done.warnings, notes: done.notes, into_part: IntoPart::default() })
        }
        OperationKind::TurnRough { turn_rough } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            turn_rough.validate(tool).map_err(failed)?;
            let profile = turned_profile_of(s, cmd, setup, &placement).map_err(|e| bad(cmd, of(op, e)))?;
            let done = turn_rough.toolpath(start, tool, &placement, &profile).map_err(failed)?;
            let numbers = serde_json::json!({
                "surface_speed": done.surface_speed, "top_speed": done.top_speed, "feed_per_rev": done.feed_per_rev,
                "passes": done.passes.iter().map(|p| [p.0, p.1]).collect::<Vec<_>>(), "profile_pass": done.profile_pass
            });
            Ok(Worked { toolpath: done.toolpath, numbers, warnings: done.warnings, notes: done.notes, into_part: IntoPart::default() })
        }
        OperationKind::TurnFinish { turn_finish } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            turn_finish.validate(tool).map_err(failed)?;
            let profile = turned_profile_of(s, cmd, setup, &placement).map_err(|e| bad(cmd, of(op, e)))?;
            let done = turn_finish.toolpath(start, tool, &placement, &profile).map_err(failed)?;
            let numbers = serde_json::json!({
                "surface_speed": done.surface_speed, "top_speed": done.top_speed, "feed_per_rev": done.feed_per_rev,
                "length": done.length, "roughness": done.roughness
            });
            Ok(Worked { toolpath: done.toolpath, numbers, warnings: done.warnings, notes: done.notes, into_part: IntoPart::default() })
        }
        OperationKind::TurnGroove { turn_groove } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            turn_groove.validate(tool).map_err(failed)?;
            let profile = turned_profile_of(s, cmd, setup, &placement).map_err(|e| bad(cmd, of(op, e)))?;
            let done = turn_groove.toolpath(start, tool, &placement, &profile).map_err(failed)?;
            Ok(Worked {
                numbers: grooved_numbers(&done),
                toolpath: done.toolpath,
                warnings: done.warnings,
                notes: done.notes,
                into_part: IntoPart::default(),
            })
        }
        OperationKind::Rough3d { rough3d } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            rough3d.validate(tool).map_err(failed)?;
            let from = (rough3d.top.unwrap_or(placement.stock.max.z), rough3d.leave_floor.unwrap_or(solidcraft_cam::ROUGH3D_LEAVE));
            let (levels, read) = super::cam_rough3d::levels_and_walls(s, cmd, setup, &placement, from, |flats| rough3d.levels(tool, &placement, flats))
                .map_err(|e| bad(cmd, of(op, e)))?;
            let done = rough3d.toolpath(start, tool, &placement, material, &levels).map_err(failed)?;
            let numbers = serde_json::json!({
                "rpm": done.pocketed.rpm, "feed": done.pocketed.feed, "plunge_feed": done.pocketed.plunge_feed,
                "ramp_feed": done.pocketed.ramp_feed, "stepdown": done.pocketed.stepdown, "stepover": done.pocketed.stepover,
                "levels": done.levels, "skipped": done.skipped
            });
            let notes = done.pocketed.notes.into_iter().chain(read).collect();
            Ok(Worked { toolpath: done.pocketed.toolpath, numbers, warnings: done.pocketed.warnings, notes, into_part: IntoPart::default() })
        }
        OperationKind::Waterline { waterline } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            waterline.validate(tool).map_err(failed)?;
            let from = (waterline.top.unwrap_or(placement.model.max.z), waterline.leave.unwrap_or(0.0));
            let (levels, read) = super::cam_rough3d::levels_and_walls(s, cmd, setup, &placement, from, |flats| waterline.levels(tool, &placement, flats))
                .map_err(|e| bad(cmd, of(op, e)))?;
            let done = waterline.toolpath(start, tool, &placement, material, &levels).map_err(failed)?;
            let numbers = serde_json::json!({
                "rpm": done.rpm, "feed": done.feed, "plunge_feed": done.plunge_feed,
                "stepdown": waterline.stepdown.unwrap_or(solidcraft_cam::DEFAULT_WATERLINE_STEPDOWN),
                "levels": done.levels, "skipped": done.skipped, "rounds": done.rounds
            });
            let notes = done.notes.into_iter().chain(read).collect();
            Ok(Worked { toolpath: done.toolpath, numbers, warnings: done.warnings, notes, into_part: IntoPart::default() })
        }
        OperationKind::TurnBore { turn_bore } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            turn_bore.validate(tool).map_err(failed)?;
            let profile = turned_profile_of(s, cmd, setup, &placement).map_err(|e| bad(cmd, of(op, e)))?;
            // The hole it starts in: the largest a drill on the axis leaves before it in the setup.
            let drilled = setup
                .operations
                .iter()
                .take_while(|o| o.id != op.id)
                .filter(|o| matches!(o.operation, OperationKind::TurnDrill { .. }))
                .filter_map(|o| d.tool(o.tool).ok().map(|t| t.geometry.diameter))
                .reduce(f64::max);
            let done = turn_bore.toolpath(start, tool, &placement, &profile, drilled).map_err(failed)?;
            let numbers = serde_json::json!({
                "surface_speed": done.surface_speed, "top_speed": done.top_speed, "feed_per_rev": done.feed_per_rev,
                "start_diameter": done.start_diameter, "finish": done.finish,
                "passes": done.passes.iter().map(|p| [p.0, p.1]).collect::<Vec<_>>()
            });
            Ok(Worked { toolpath: done.toolpath, numbers, warnings: done.warnings, notes: done.notes, into_part: IntoPart::default() })
        }
        OperationKind::TurnDrill { turn_drill } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            turn_drill.validate(tool).map_err(failed)?;
            let profile = turned_profile_of(s, cmd, setup, &placement).map_err(|e| bad(cmd, of(op, e)))?;
            let hole = profile.hole_on_axis();
            let done = turn_drill.toolpath(start, tool, &placement, hole.as_ref()).map_err(failed)?;
            let numbers = serde_json::json!({
                "surface_speed": done.surface_speed, "top_speed": done.top_speed, "rpm": done.rpm, "feed_per_rev": done.feed_per_rev,
                "tip_z": done.tip_z, "full_z": done.full_z, "hole": hole.map(|h| serde_json::json!({"end": h.end, "through": h.through, "radius": h.radius}))
            });
            Ok(Worked { toolpath: done.toolpath, numbers, warnings: done.warnings, notes: done.notes, into_part: IntoPart::default() })
        }
        OperationKind::TurnThread { turn_thread } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            turn_thread.validate(tool).map_err(failed)?;
            let thread = thread_to_cut(s, setup, &placement, turn_thread).map_err(|e| bad(cmd, of(op, e)))?;
            let done = turn_thread.toolpath(start, tool, &placement, &thread).map_err(failed)?;
            let numbers = serde_json::json!({
                "surface_speed": done.surface_speed, "top_speed": done.top_speed, "rpm": done.rpm, "depths": done.depths,
                "minor": done.minor, "depth": done.depth, "lead": done.lead, "major": thread.major, "pitch": thread.pitch,
                "z_start": thread.z_start, "z_end": thread.z_end
            });
            Ok(Worked { toolpath: done.toolpath, numbers, warnings: done.warnings, notes: done.notes, into_part: IntoPart::default() })
        }
        OperationKind::TurnPartOff { turn_part_off } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            turn_part_off.validate(tool).map_err(failed)?;
            let profile = turned_profile_of(s, cmd, setup, &placement).map_err(|e| bad(cmd, of(op, e)))?;
            let done = turn_part_off.toolpath(start, tool, &placement, &profile).map_err(failed)?;
            Ok(Worked {
                numbers: grooved_numbers(&done),
                toolpath: done.toolpath,
                warnings: done.warnings,
                notes: done.notes,
                into_part: IntoPart::default(),
            })
        }
        OperationKind::Chamfer { chamfer } => {
            let (tool, placement) = tool_and_placement(s, cmd, d, setup, op, placed)?;
            let levels = Levels::of(op, &placement);
            levels.no_bottom("a chamfer goes as deep as its width").map_err(|e| bad(cmd, of(op, e)))?;
            let mut chamfer = chamfer.clone();
            if let Some(top) = levels.top(chamfer.top.unwrap_or(placement.model.max.z)).map_err(|e| bad(cmd, of(op, e)))? {
                chamfer.top = Some(top);
            }
            let chamfer = &chamfer;
            let done = if chamfer.edges == ChamferEdges::Chains {
                // Edges picked on the model, each broken at its own height (decision 0042 of the
                // CAM work).
                chamfer.validate(tool).map_err(failed)?;
                let (leg, tip) = chamfer.depths(tool).map_err(failed)?;
                let reach = chamfer.reach(tool).map_err(failed)?;
                let chains = chamfer_chains(s, cmd, setup, &placement, &chamfer.chains, (leg, tip, reach)).map_err(|e| bad(cmd, of(op, e)))?;
                chamfer.toolpath_chains(start, tool, &placement, material, &chains).map_err(failed)?
            } else {
                // The wall is read a hair below the chamfer's lower edge, where the model has it
                // whether or not it has the chamfer.
                let wall = chamfer.wall_height(tool, &placement).map_err(failed)?;
                // Picked edges leave the outside one out unless it is one of them: the part's
                // outline is read only when it is gone round.
                let picked = chamfer.edges == ChamferEdges::Picked;
                let outline = if !picked || chamfer.outside {
                    outline_at(s, cmd, setup, &placement, Some(wall - CHAMFER_WALL_BELOW)).map_err(|e| bad(cmd, of(op, e)))?.1
                } else {
                    Vec::new()
                };
                if chamfer.edges == ChamferEdges::All || (picked && !chamfer.openings.is_empty()) {
                    // The rims of the openings in the part's top too, each read at the same height
                    // and open as far down as the tool's point goes.
                    let tip = chamfer.tip_height(tool, &placement).map_err(failed)?;
                    let (openings, left_out) = rims_of(s, cmd, setup, &placement, wall - CHAMFER_WALL_BELOW, tip).map_err(|e| bad(cmd, of(op, e)))?;
                    // Picked: the rims named by a point in each, in the chamfer's own order.
                    let (openings, left_out) = if picked {
                        let mut named = Vec::with_capacity(chamfer.openings.len());
                        for at in &chamfer.openings {
                            let point = solidcraft_kernel::api::Vec2 { x: at[0], y: at[1] };
                            let Some(rim) = rim_of(&openings, point).and_then(|k| openings.get(k)) else {
                                return Err(bad(
                                    cmd,
                                    of(
                                        op,
                                        format!(
                                            "there is no opening at X {} mm Y {} mm whose rim the tool can break: none in the part's top there, or one not open as far down as the tool's point goes",
                                            at[0], at[1]
                                        ),
                                    ),
                                ));
                            };
                            named.push(rim.clone());
                        }
                        (named, 0)
                    } else {
                        (openings, left_out)
                    };
                    let mut done = chamfer.toolpath_round(start, tool, &placement, material, &outline, &openings).map_err(failed)?;
                    if left_out > 0 {
                        done.notes.push(format!(
                            "{left_out} opening(s) with something in the way of the tool's point, which goes {:.2} mm below the edge, left sharp",
                            done.top - tip
                        ));
                    }
                    done
                } else {
                    chamfer.toolpath(start, tool, &placement, material, &outline).map_err(failed)?
                }
            };
            let numbers = serde_json::json!({
                "rpm": done.rpm, "feed": done.feed, "plunge_feed": done.plunge_feed, "top": done.top, "z": done.z, "heights": done.heights, "width": done.width,
                "leg": done.leg, "offset": done.offset, "round": done.round, "entries": done.entries, "leads": done.leads
            });
            let beside = super::cam_clear::chamfer_warnings(s, cmd, setup, &placement, tool, &done);
            let into_part = done.into_part();
            let warnings = done.warnings.into_iter().chain(beside).collect();
            Ok(Worked { toolpath: done.toolpath, numbers, warnings, notes: done.notes, into_part })
        }
    }
}

// The Manufacture types a view of a setup is made of, for the UI above the engine.
pub use solidcraft_cam::{
    About, BUILTIN_MACHINES, Blade, BodyPart, Drawn, Engaged, GENERIC_MILL, Hand, INSERT_SHAPES, Insert, InsertCode, InsertShape,
    LOOSE as MANUFACTURE_LOOSE, Machine, MachineKind, Placement, ThreadProfile, ToolShape, TurningHolder, TurningKind, TurningSide, TurningTool,
    Warning, Zx, machine as manufacture_machine, measure as manufacture_measure, read_insert_code, thinned, thread_size as manufacture_thread_size,
};

/// The shape of `tool`, a tool as `cam.tool.create` takes it, for a form to draw before it is made;
/// `None` while it can't be read as one.
pub fn manufacture_tool_shape(tool: &Value) -> Option<ToolShape> {
    serde_json::from_value::<Tool>(tool.clone()).ok().map(|tool| ToolShape::of(&tool))
}

/// Writes `bytes` to the file `path` in one step; a file already there is replaced only when
/// `overwrite`. `what` names the content in the error.
pub(super) fn write_file(cmd: &str, path: &str, bytes: &[u8], overwrite: bool, what: &str) -> Result<()> {
    if path.is_empty() || path.len() > 4096 || path.chars().any(char::is_control) {
        return Err(bad(cmd, "invalid file path"));
    }
    solidcraft_io::vfs::check(path).map_err(|e| bad(cmd, e.to_string()))?;
    #[cfg(not(target_arch = "wasm32"))]
    let result = if overwrite {
        solidcraft_io::write_atomic(std::path::Path::new(path), bytes, false)
    } else {
        solidcraft_io::safe_write::create_atomic(std::path::Path::new(path), bytes)
    };
    #[cfg(target_arch = "wasm32")]
    let result = if !overwrite && solidcraft_io::vfs::exists(path) {
        Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "the file already exists"))
    } else {
        solidcraft_io::vfs::write(path, bytes)
    };
    result.map_err(|e| bad(cmd, format!("could not write {what}: {e}")))
}

/// One of the design's tools for a form to offer.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolChoice {
    /// What a command calls it by: its number, or its id where its number is or has been shared.
    pub reference: u32,
    pub number: u32,
    pub name: String,
    /// Its kind as a tool file names it (`flat_end_mill`).
    pub kind: String,
    /// Its cutting diameter, mm.
    pub diameter: f64,
    /// Its flutes, 1 or more: the teeth its feed a tooth is for.
    pub flutes: u32,
    /// Its thread's pitch, mm, when it is a tap (it cuts holes with the tap cycle at this pitch)
    /// or a thread mill.
    pub pitch: Option<f64>,
    /// Whether it is a reamer: its holes are fed in and fed back out unless told otherwise.
    pub reams: bool,
    /// The speed of its own an operation starts from, rev/min, when it has one.
    pub rpm: Option<f64>,
    /// Whether it has a feed of its own to start from: its numbers, a feed, or a tap's pitch.
    pub fed: bool,
    /// Whether it is a drill, and not another tool that can make a hole.
    pub drills: bool,
    /// Whether the operation's form may start with it by itself, as a tool made for the work (for
    /// Drill a drill, a spot drill or a flat end mill); any other is there to be picked.
    pub starts: bool,
    /// What to check before it goes straight down, when it is not made to.
    pub drilling_warning: Option<String>,
}

/// The design's tools that can do `operation` (`face`, `drill`, `contour`, `bore`, `pocket` or `chamfer`), for a form to offer; every
/// tool for any other word. The operations' own checks decide, so a form never offers a tool its
/// command would refuse.
pub fn manufacture_tools(doc: &solidcraft_doc::Document, operation: &str) -> Vec<ToolChoice> {
    let Ok(data) = manufacture_data(doc) else { return Vec::new() };
    // To Drill a tap has a pitch, at which its own cycle feeds.
    let pitch = |tool: &Tool| (tool.kind == solidcraft_cam::ToolKind::Tap).then_some(tool.geometry.thread_pitch);
    let can = |tool: &Tool| match operation {
        "face" => FaceOp::default().validate(tool).is_ok(),
        "contour" | "bore" => ContourOp::default().validate(tool).is_ok(),
        "pocket" => PocketOp { pockets: vec![[0.0, 0.0]], ..PocketOp::default() }.validate(tool).is_ok(),
        "chamfer" => ChamferOp::default().validate(tool).is_ok(),
        "turn_face" => solidcraft_cam::TurnFaceOp::default().validate(tool).is_ok(),
        "turn_rough" => solidcraft_cam::TurnRoughOp::default().validate(tool).is_ok(),
        "turn_finish" => solidcraft_cam::TurnFinishOp::default().validate(tool).is_ok(),
        "turn_groove" => solidcraft_cam::TurnGrooveOp::default().validate(tool).is_ok(),
        "turn_part_off" => solidcraft_cam::TurnPartOffOp::default().validate(tool).is_ok(),
        "turn_thread" => solidcraft_cam::TurnThreadOp::default().validate(tool).is_ok(),
        "turn_drill" => solidcraft_cam::TurnDrillOp::default().validate(tool).is_ok(),
        "turn_bore" => solidcraft_cam::TurnBoreOp::default().validate(tool).is_ok(),
        "rough3d" => solidcraft_cam::Rough3dOp::default().validate(tool).is_ok(),
        "waterline" => solidcraft_cam::WaterlineOp::default().validate(tool).is_ok(),
        _ => true,
    };
    // A lathe's tools are for turning operations only, and turning operations take only them (decisions 0077 and 0078), but
    // for a drill on the lathe's axis: the design's own drills (decision 0083).
    let lathes = operation.starts_with("turn_") && operation != "turn_drill";
    data.tools
        .iter()
        .filter(|t| (t.kind == solidcraft_cam::ToolKind::Turning) == lathes && can(t))
        .map(|t| ToolChoice {
            reference: t.reference(),
            number: t.number,
            name: t.name.clone(),
            kind: kind_words(&t.kind).replace(' ', "_"),
            diameter: t.geometry.diameter,
            flutes: t.flutes.max(1),
            // To Drill a thread mill is a tool like any other, and only a tap has a pitch to cut at.
            pitch: pitch(t).or((t.kind == solidcraft_cam::ToolKind::ThreadMill && operation != "drill").then_some(t.geometry.thread_pitch)),
            reams: t.kind == solidcraft_cam::ToolKind::Reamer,
            rpm: t.overrides.rpm,
            fed: !t.cutting_data.is_empty() || t.overrides.feed.is_some() || t.kind == solidcraft_cam::ToolKind::Tap,
            drills: t.kind == solidcraft_cam::ToolKind::Drill,
            starts: match operation {
                "face" => solidcraft_cam::FACING_TOOLS.contains(&t.kind),
                "contour" | "bore" | "pocket" | "slot" => solidcraft_cam::WALL_TOOLS.contains(&t.kind),
                "chamfer" => solidcraft_cam::CHAMFER_TOOLS.contains(&t.kind),
                "engrave" => solidcraft_cam::ENGRAVING_TOOLS.contains(&t.kind),
                "thread" => t.kind == solidcraft_cam::ToolKind::ThreadMill,
                "drill" => {
                    matches!(t.kind, solidcraft_cam::ToolKind::Drill | solidcraft_cam::ToolKind::SpotDrill | solidcraft_cam::ToolKind::FlatEndMill)
                }
                _ => true,
            },
            drilling_warning: solidcraft_cam::drilling_warning(t),
        })
        .collect()
}

/// An engine error in a view's own words: what is wrong, without the command's name.
pub(super) fn said(e: crate::EngineError) -> String {
    match e {
        crate::EngineError::BadParams { msg, .. } => msg,
        other => other.to_string(),
    }
}

/// One operation as a view draws it.
pub struct OperationView {
    pub id: String,
    pub name: String,
    /// Its toolpath as straight pieces in the setup's WCS (how each moves, its two ends), or why
    /// it has none.
    pub pieces: std::result::Result<Vec<(Drawn, solidcraft_kernel::api::Vec3, solidcraft_kernel::api::Vec3)>, String>,
    /// What to check before it is run: what Post says of it, and its form's note of a tool that shares
    /// its number (decision 0066 of the CAM work: the browser marks it).
    pub warnings: Vec<Warning>,
}

/// One setup as a view draws it: where it sits on the model, and its operations' toolpaths.
pub struct SetupView {
    pub id: String,
    pub placement: Placement,
    pub operations: Vec<OperationView>,
}

/// How far a drawn arc may stray from the true one, mm.
const VIEW_ARC_TOLERANCE: f64 = 0.02;

/// The setup `id` as a view draws it, or the design's first when `id` is `None` or names no setup
/// (one that was deleted). `Ok(None)` when the design has no setups; the reason when the setup
/// can't be placed on the model (nothing to machine, a work coordinate system this build can't
/// place yet). It reads the design and changes nothing.
/// Operations that are switched off are left out; each one starts where the one before ended, as
/// in the posted program.
pub fn manufacture_view(s: &Session, setup: Option<&str>) -> std::result::Result<Option<SetupView>, String> {
    const CMD: &str = "cam.view";
    let d = manufacture_data(&s.doc)?;
    let Some(setup) = setup.and_then(|id| d.setups.iter().find(|x| x.id == id)).or(d.setups.first()) else { return Ok(None) };
    let placement = cam_origin::place(s, CMD, setup).map_err(said)?.placement;
    let mut placed = Some(placement);
    let mut at = None;
    let mut operations = Vec::new();
    for op in setup.operations.iter().filter(|o| !o.suppressed) {
        let (pieces, warnings) = match work(s, CMD, &d, setup, op, at, &mut placed) {
            Ok(worked) => {
                at = Some(worked.toolpath.moves.iter().fold(worked.toolpath.start, |p, m| m.end(p)));
                let sharing = sharing_note(&d, op.tool).map(|text| Warning { about: About::Tool, text });
                (worked.toolpath.drawn(VIEW_ARC_TOLERANCE).map_err(|e| e.to_string()), worked.warnings.into_iter().chain(sharing).collect())
            }
            Err(e) => {
                at = None;
                (Err(said(e)), Vec::new())
            }
        };
        operations.push(OperationView { id: op.id.clone(), name: op.name.clone(), pieces, warnings });
    }
    Ok(Some(SetupView { id: setup.id.clone(), placement, operations }))
}

/// A preview's parameters as its command would get them: none at all is the empty object.
fn given(params: &Value) -> &Value {
    static NONE: std::sync::LazyLock<Value> = std::sync::LazyLock::new(|| Value::Object(Default::default()));
    if params.is_null() { &NONE } else { params }
}

/// An operation before it is made, as its form shows it.
pub struct OperationPreview {
    /// Where its setup sits on the model.
    pub placement: Placement,
    /// Its toolpath as straight pieces in the setup's WCS: how each moves and its two ends.
    pub pieces: Vec<(Drawn, solidcraft_kernel::api::Vec3, solidcraft_kernel::api::Vec3)>,
    /// Spindle speed, rev/min.
    pub rpm: f64,
    /// Cutting feed, mm/min.
    pub feed: f64,
    /// Time spent feeding and dwelling, minutes.
    pub cut_minutes: f64,
    /// What the strategy worked out, as `cam.op.toolpath` gives it (a contour's levels, a
    /// facing's passes).
    pub numbers: Value,
    /// Things worth showing beside the numbers (a capped spindle speed, a thin chip).
    pub notes: Vec<String>,
    /// What to check before it is run (not in `notes`).
    pub warnings: Vec<Warning>,
    /// Its own clearance and retract heights, Z in the setup's WCS: the setup's, or those its heights
    /// give (decision 0063 of the CAM work: the form shows what each height comes to).
    pub travel: [f64; 2],
}

/// What `command` (`cam.op.face`, `cam.op.drill`, `cam.op.contour`, `cam.op.pocket` or `cam.op.chamfer`) would make from `params`,
/// without making it:
/// for a form to draw the toolpath and show the speed and feed it works out before OK, or to say
/// why there would be no toolpath. It reads the design and changes nothing.
pub fn manufacture_preview(s: &Session, command: &str, params: &Value) -> std::result::Result<OperationPreview, String> {
    const CMD: &str = "cam.preview";
    let (setup_id, name, tool, operation) = proposed(command, given(params)).map_err(said)?;
    let heights = proposed_heights(command, given(params)).map_err(said)?;
    let d = manufacture_data(&s.doc)?;
    let setup = d.setups.iter().find(|x| x.id == setup_id).ok_or_else(|| format!("the design has no setup '{setup_id}'"))?;
    let tool = d.tool(tool).map_err(|e| e.to_string())?.reference();
    // No id: it is not one of the design's operations yet.
    let op = Operation { id: String::new(), name: name.unwrap_or_default(), tool, suppressed: false, heights, operation };
    let mut placed = None;
    let worked = work(s, CMD, &d, setup, &op, None, &mut placed).map_err(said)?;
    let placement = placed.ok_or_else(|| "the setup was not placed on the model".to_string())?;
    let stats = worked.toolpath.stats().map_err(|e| e.to_string())?;
    let number = |key: &str| worked.numbers.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    let sharing = sharing_note(&d, tool).map(|text| Warning { about: About::Tool, text });
    let bodies = super::cam_bodies::note(s, setup).map(|text| Warning { about: About::Setup, text });
    let travel = match &op.heights {
        Some(heights) => {
            let point = |height: &Option<HeightRef>| height.as_ref().and_then(|h| point_height(&placement, h));
            let placed = heights.placed(&placement, (point(&heights.clearance), point(&heights.retract))).map_err(|e| e.to_string())?;
            [placed.clearance_z, placed.retract_z]
        }
        None => [placement.clearance_z, placement.retract_z],
    };
    Ok(OperationPreview {
        placement,
        travel,
        pieces: worked.toolpath.drawn(VIEW_ARC_TOLERANCE).map_err(|e| e.to_string())?,
        rpm: number("rpm"),
        feed: number("feed"),
        cut_minutes: stats.feed_minutes + stats.dwell_minutes,
        numbers: worked.numbers,
        notes: worked.notes,
        warnings: worked.warnings.into_iter().chain(sharing).chain(bodies).collect(),
    })
}

/// Where the setup that `command` (`cam.setup.create` or `cam.setup.edit`) would leave from
/// `params` sits on the model, without making or changing it: for its form to draw the stock and
/// the work origin before OK, or to say why the command would refuse or the setup could not be
/// placed. It reads the design and changes nothing.
pub fn manufacture_setup_preview(s: &Session, command: &str, params: &Value) -> std::result::Result<Placement, String> {
    const CMD: &str = "cam.preview";
    let mut d = manufacture_data(&s.doc)?;
    let at = match command {
        "cam.setup.create" => {
            let params = cam_origin::with_origin(s, CMD, given(params)).map_err(said)?;
            let setup = proposed_setup(CMD, &d, &params).map_err(said)?;
            d.setups.push(setup);
            d.setups.len() - 1
        }
        "cam.setup.edit" => {
            let params = cam_origin::with_origin(s, CMD, given(params)).map_err(said)?;
            let id = edited_setups(CMD, &mut d, &params).map_err(said)?;
            d.setups.iter().position(|x| x.id == id).ok_or_else(|| format!("the design has no setup '{id}'"))?
        }
        other => return Err(format!("`{other}` is not a command that makes or changes a setup")),
    };
    let setup = d.setups.get(at).ok_or_else(|| "the setup was not found again".to_string())?;
    let placement = cam_origin::place(s, CMD, setup).map_err(said)?.placement;
    // What saving it would check.
    d.validate().map_err(|e| e.to_string())?;
    Ok(placement)
}

/// What one operation did to the stock in a simulation.
#[derive(Clone, Debug, PartialEq)]
pub struct SimulatedOperation {
    pub id: String,
    pub name: String,
    /// The volume it removed, mm³.
    pub removed: f64,
    pub gouges: usize,
    pub rapid_hits: usize,
    /// How many of its moves brought the tool's shank or holder into material.
    pub body_hits: usize,
    /// Why it was left out, when its toolpath could not be worked out or its tool can't be shown.
    pub skipped: Option<String>,
}

/// A setup's operations cut from its stock (decision 0015 of the CAM work).
pub struct Simulated {
    /// Where the setup sits on the model.
    pub placement: Placement,
    /// The stock as it is left and what was found while cutting it, in the setup's WCS.
    pub stock: solidcraft_cam::Simulation,
    /// The stock's volume before, mm³.
    pub stock_volume: f64,
    pub operations: Vec<SimulatedOperation>,
}

/// How far below a chamfer's lower edge the part's wall is read for it, mm.
const CHAMFER_WALL_BELOW: f64 = 0.01;
/// How far below the part a cut is a gouge, and below the material's top a rapid is a hit, mm.
const SIMULATION_TOLERANCE: f64 = 0.01;
/// How many cells the stock's longer side is cut into when no cell is given, and the cells
/// that may give.
const SIMULATION_CELLS: f64 = 400.0;
const SIMULATION_CELL: (f64, f64) = (0.05, 1.0);

/// One operation of a setup made ready to be cut any part of the way ([`Playback`]).
pub struct PlaybackOperation {
    pub id: String,
    pub name: String,
    /// Its toolpath, its tool and how far it means to cut into the part as the model has it; or
    /// why it is left out, when its toolpath can't be worked out or its tool can't be shown.
    ready: std::result::Result<(Toolpath, Tool, IntoPart), String>,
    /// How long its toolpath is, mm: 0 when it is left out.
    pub length: f64,
}

/// A setup made ready to be cut from its stock any part of the way (decision 0023 of the CAM
/// work): where it sits, its stock uncut with the part's heights over it, and its operations'
/// toolpaths in their order. Making it reads the model and works every toolpath out; cutting
/// any part of the way from it ([`Playback::at`]) does neither again.
pub struct Playback {
    placement: Placement,
    blank: solidcraft_cam::Simulation,
    stock_volume: f64,
    pub operations: Vec<PlaybackOperation>,
    /// How long the toolpaths are together, mm.
    pub length: f64,
}

/// Where the tool is part of the way through a setup's toolpaths.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolAt {
    /// Which of the setup's operations (those not switched off, in their order) it is in.
    pub operation: usize,
    pub tool: Tool,
    /// Its tip, in the setup's WCS.
    pub at: solidcraft_kernel::api::Vec3,
    /// How far along that operation's toolpath it is, mm, and the time it has spent in it
    /// cutting and dwelling, minutes.
    pub along: f64,
    pub minutes: f64,
}

/// What is written to it, as a number.
struct Numbered(std::collections::hash_map::DefaultHasher);

impl std::fmt::Write for Numbered {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        std::hash::Hasher::write(&mut self.0, text.as_bytes());
        Ok(())
    }
}

/// What simulations lately found ([`Playback::found`]): by a number for all they depend on.
static FOUND: std::sync::Mutex<Vec<(u64, (Vec<String>, Vec<Finding>))>> = std::sync::Mutex::new(Vec::new());

impl Playback {
    fn new(placement: Placement, blank: solidcraft_cam::Simulation, operations: Vec<PlaybackOperation>) -> Playback {
        let size = placement.stock.size();
        let length = operations.iter().map(|op| op.length).sum();
        Playback { placement, blank, stock_volume: size.x * size.y * size.z, operations, length }
    }

    /// A number for all that what is found depends on (decision 0059 of the CAM work): the stock
    /// and its grid, the part's heights, and of each operation its name, its toolpath, its tool and
    /// what it means to cut into the part, or why it is left out.
    fn number(&self) -> Option<u64> {
        use std::fmt::Write;
        use std::hash::{Hash, Hasher};
        let mut all = Numbered(std::collections::hash_map::DefaultHasher::new());
        let (blank, grid) = (&self.blank, &self.blank.stock);
        for v in [grid.x, grid.y, grid.dx, grid.dy, blank.floor, blank.top, blank.tolerance] {
            v.to_bits().hash(&mut all.0);
        }
        (grid.nx, grid.ny).hash(&mut all.0);
        blank.part()?.iter().for_each(|height| height.to_bits().hash(&mut all.0));
        for op in &self.operations {
            write!(all, "{:?}", (&op.name, &op.ready)).ok()?;
        }
        Some(all.0.finish())
    }

    /// What cutting all of it found, in a line each, for the sheet and for a program: it is the
    /// last look before the machine. And each thing found, where it is (decision 0068 of the CAM work).
    fn found(&self) -> (Vec<String>, Vec<Finding>) {
        let found = read_or_kept(&FOUND, self.number(), || {
            let done = self.at(f64::INFINITY).map_err(|e| bad("cam.simulate", e))?.0;
            Ok((lines_of(&done), findings_of(&done)))
        });
        found.unwrap_or_else(|why| (vec![format!("The simulation could not be run: {}", said(why))], Vec::new()))
    }

    /// Where each move of the setup's toolpaths ends along them, mm, as [`Playback::at`] takes it (decision 0075 of the CAM
    /// work): a step at a time through the program. An operation left out has none.
    pub fn ends(&self) -> Vec<f64> {
        let mut before = 0.0;
        let mut all = Vec::new();
        for op in &self.operations {
            if let Some(ends) = op.ready.as_ref().ok().and_then(|(toolpath, ..)| toolpath.ends().ok()) {
                all.extend(ends.into_iter().map(|end| before + end));
            }
            before += op.length;
        }
        all
    }

    /// How far along the setup's toolpaths the end of move `move_index` of operation `operation` is,
    /// mm, as [`Playback::at`] takes it: a finding's place in the program (decision 0068 of the CAM
    /// work). Its moves numbered as a simulation's findings number them (a hole is one move). `None`
    /// where there is no such move, or the operation is left out.
    pub fn along_to(&self, operation: usize, move_index: usize) -> Option<f64> {
        let before: f64 = self.operations.iter().take(operation).map(|op| op.length).sum();
        let (toolpath, _, _) = self.operations.get(operation)?.ready.as_ref().ok()?;
        let moves = toolpath.moves.get(..=move_index)?.to_vec();
        let made = Toolpath { start: toolpath.start, moves }.length().ok()?;
        Some(before + made)
    }

    /// The stock after the first `along` mm of the setup's toolpaths (all of them at
    /// [`Playback::length`] or past it; none below 0), with what was found while cutting that
    /// far, and where the tool is then: nowhere once every toolpath is done. An operation the
    /// tool has not reached has removed nothing.
    pub fn at(&self, along: f64) -> std::result::Result<(Simulated, Option<ToolAt>), String> {
        if along.is_nan() {
            return Err("how far along a setup's toolpaths must be a number".into());
        }
        let whole = along >= self.length;
        let mut stock = self.blank.clone();
        let (mut left, mut tool_at) = (along.max(0.0), None);
        let mut operations = Vec::with_capacity(self.operations.len());
        for (index, op) in self.operations.iter().enumerate() {
            let said = |cut: Option<solidcraft_cam::CutReport>, skipped: Option<String>| SimulatedOperation {
                id: op.id.clone(),
                name: op.name.clone(),
                removed: cut.map_or(0.0, |cut| cut.removed),
                gouges: cut.map_or(0, |cut| cut.gouges),
                rapid_hits: cut.map_or(0, |cut| cut.rapid_hits),
                body_hits: cut.map_or(0, |cut| cut.body_hits),
                skipped,
            };
            operations.push(match &op.ready {
                Err(why) => said(None, Some(why.clone())),
                // Not reached: the tool is in an operation before it.
                Ok(_) if tool_at.is_some() => said(None, None),
                Ok((toolpath, tool, into_part)) => {
                    let cut = if whole || left >= op.length {
                        // Done whole: cut as it is, so that all of them done is the simulation.
                        left -= op.length;
                        stock.cut_meant(index, toolpath, tool, into_part)
                    } else {
                        let part = toolpath.upto(left).map_err(|e| e.to_string())?;
                        tool_at = Some(ToolAt { operation: index, tool: tool.clone(), at: part.at, along: part.along, minutes: part.minutes });
                        stock.cut_meant(index, &part.toolpath, tool, into_part)
                    };
                    match cut {
                        Ok(cut) => said(Some(cut), None),
                        Err(why) => said(None, Some(why.to_string())),
                    }
                }
            });
        }
        Ok((Simulated { placement: self.placement, stock, stock_volume: self.stock_volume, operations }, tool_at))
    }
}

/// The setup `id` made ready to be cut any part of the way: its operations (but those switched
/// off) in turn, on a grid of cells `cell` mm a side (`None`: the stock's longer side over 400,
/// between 0.05 and 1), the part's heights read from the bodies' exact faces. An operation
/// whose toolpath can't be worked out, or whose tool a field of heights can't show, is left
/// out, with the reason. It reads the design and changes nothing.
pub fn manufacture_playback(s: &Session, id: &str, cell: Option<f64>) -> std::result::Result<Playback, String> {
    manufacture_playback_of(s, id, cell, None)
}

/// [`manufacture_playback`] of the setup's operations `only` names (decision 0074 of the CAM work), from the raw stock:
/// every one not suppressed where it names none.
pub fn manufacture_playback_of(s: &Session, id: &str, cell: Option<f64>, only: Option<&[String]>) -> std::result::Result<Playback, String> {
    const CMD: &str = "cam.simulate";
    let d = manufacture_data(&s.doc)?;
    let setup = d.setups.iter().find(|x| x.id == id).ok_or_else(|| format!("the design has no setup '{id}'"))?;
    // A bar turned on a lathe is simulated as it turns, round (decision 0078 of the CAM work: P2's step 5); a block milled
    // from it would be wrong, not a picture of what the lathe does.
    if setup.kind == solidcraft_cam::SetupKind::Turning {
        return Err(format!(
            "{} turns on a lathe: its simulation is the bar's radius along the axis (Simulate's window, Post Process), not cam.simulate's milling stock",
            setup.name
        ));
    }
    let (taken, _) = taken(setup, only)?;
    let placement = cam_origin::place(s, CMD, setup).map_err(said)?.placement;
    let blank = blank_of(s, CMD, setup, &placement, cell)?;
    let mut placed = Some(placement);
    let mut at = None;
    let mut operations = Vec::new();
    for op in taken {
        let tool = d.tool(op.tool);
        let ready = work(s, CMD, &d, setup, op, at, &mut placed).map_err(said).and_then(|worked| {
            at = Some(worked.toolpath.moves.iter().fold(worked.toolpath.start, |p, m| m.end(p)));
            ready_to_cut(worked.toolpath, tool, worked.into_part)
        });
        // Where an operation that is left out would have ended is not where the next begins.
        if ready.is_err() {
            at = None;
        }
        operations.push(PlaybackOperation::new(op, ready));
    }
    Ok(Playback::new(placement, blank, operations))
}

/// The operations of `setup` a simulation or a program takes (decision 0074 of the CAM work): those `only` names, in the
/// setup's order, or every one not suppressed where it names none; and what to say of a suppressed one it names. An id the
/// setup does not have is refused.
/// A turning setup simulated (decision 0080 of the CAM work): the bar as its operations leave it, what was found, and what
/// each operation leaves over the part's profile.
#[derive(Clone, Debug)]
pub struct TurnSimulated {
    pub placement: Placement,
    pub stock: solidcraft_cam::TurnedStock,
    /// The part's radius at each of the stock's cells (at its middle); `None` off the part.
    pub part: Vec<Option<f64>>,
    /// Each thing found, with its operation's name.
    pub findings: Vec<(String, solidcraft_cam::TurnFinding)>,
    /// After each operation, its name, the most stock left over the part's profile and where, and for a finish what it may
    /// leave (the tolerance and the fillet its nose leaves in an inside corner, (√2 - 1) of the nose's radius from the
    /// corner): in a setup with a finish, more than that left at the end is to be checked.
    pub left: Vec<(String, Option<(solidcraft_cam::Zx, f64)>, Option<f64>)>,
    /// What counts as a cut where it should be: the simulation's cell and a micron, mm.
    pub tolerance: f64,
    /// The deepest cut below the part's profile, if there is one.
    pub gouge: Option<(solidcraft_cam::Zx, f64)>,
    /// What could not be simulated, and why.
    pub notes: Vec<String>,
}

/// A turning setup's simulation, of its operations `only` where given: the bar from its stock, each operation's toolpath
/// swept with its insert, and what that finds. Why not, for a setup that mills or a part with no turned profile.
pub fn manufacture_turn_simulation(s: &Session, id: &str, only: Option<&[String]>) -> std::result::Result<TurnSimulated, String> {
    const CMD: &str = "cam.simulate";
    let d = manufacture_data(&s.doc)?;
    let setup = d.setups.iter().find(|x| x.id == id).ok_or_else(|| format!("the design has no setup '{id}'"))?;
    if setup.kind != SetupKind::Turning {
        return Err(format!("{} mills: it is simulated as a milling setup", setup.name));
    }
    let (taken, _) = taken(setup, only)?;
    let placement = cam_origin::place(s, CMD, setup).map_err(said)?.placement;
    let profile = turned_profile_of(s, CMD, setup, &placement)?;
    let radius = 0.5 * (placement.stock.max.x - placement.stock.min.x);
    let mut stock = solidcraft_cam::TurnedStock::bar(placement.stock.min.z, placement.stock.max.z, radius).map_err(|e| e.to_string())?;
    // A cell and a micron's rounding, as the milling simulation's tolerance is its cell's.
    let tolerance = stock.cell + 1e-3;
    let (mut placed, mut at) = (Some(placement), None);
    let (mut findings, mut left, mut notes) = (Vec::new(), Vec::new(), Vec::new());
    for op in taken {
        let worked = match work(s, CMD, &d, setup, op, at, &mut placed) {
            Ok(worked) => worked,
            Err(e) => {
                notes.push(format!("{}: not simulated: {}", op.name, said(e)));
                at = None;
                continue;
            }
        };
        at = Some(worked.toolpath.moves.iter().fold(worked.toolpath.start, |p, m| m.end(p)));
        let Ok(tool) = d.tool(op.tool) else {
            notes.push(format!("{}: not simulated: its tool is not in the design", op.name));
            continue;
        };
        // A lathe's tool by its outlines; a drill on the axis by its point, body and shank (decision 0083).
        let (insert, holder, inside, nose) = match (&tool.turning, &op.operation) {
            (Some(turning), _) => {
                let (insert, holder) = solidcraft_cam::envelopes(turning, &stock);
                (insert, holder, turning.side == solidcraft_cam::TurningSide::Inside, turning.nose_radius())
            }
            (None, OperationKind::TurnDrill { .. }) => {
                let g = &tool.geometry;
                let length = if g.overall_length > 0.0 { g.overall_length } else { g.flute_length * 2.0 };
                let shank = if g.shank_diameter > 0.0 { g.shank_diameter } else { g.diameter };
                let (body, shank) = solidcraft_cam::Envelope::drill(g.diameter, g.tip_angle, g.flute_length, shank, length, stock.cell);
                (body, shank, true, 0.0)
            }
            (None, _) => {
                notes.push(format!("{}: not simulated: its tool is not a lathe's", op.name));
                continue;
            }
        };
        let found = solidcraft_cam::simulate_turning(&mut stock, &worked.toolpath, &insert, &holder, inside, tolerance).map_err(|e| e.to_string())?;
        findings.extend(found.into_iter().map(|f| (op.name.clone(), f)));
        // A threading pass leaves the bar's radius (the crests stay): checked against the root of the model's thread where it
        // has one, else of the thread it cuts across that, and the part elsewhere (decision 0082).
        if let OperationKind::TurnThread { turn_thread } = &op.operation
            && let Ok(thread) = thread_to_cut(s, setup, &placement, turn_thread)
        {
            let modelled: Vec<solidcraft_cam::ThreadToCut> =
                turned_threads(s, setup, &placement).unwrap_or_default().into_iter().filter_map(|t| t.thread.ok()).collect();
            let across = |t: &solidcraft_cam::ThreadToCut, z: f64| z <= t.z_start + 1e-9 && z >= t.z_end - 1e-9;
            let floor = |z: f64| match modelled.iter().find(|t| across(t, z)) {
                Some(t) => Some(0.5 * t.minor),
                None if across(&thread, z) => Some(0.5 * thread.minor),
                None => profile.radius_at(z),
            };
            let below = solidcraft_cam::turn_thread_below(&worked.toolpath, floor, tolerance, stock.cell).map_err(|e| e.to_string())?;
            findings.extend(below.into_iter().map(|f| (op.name.clone(), f)));
        }
        // To the back: a pass along the profile cuts to size as far as there (its nose rounds what is past it).
        let stop = profile.back;
        let check = matches!(op.operation, OperationKind::TurnFinish { .. }).then(|| tolerance + 0.42 * nose);
        left.push((op.name.clone(), solidcraft_cam::turn_left(&stock, &profile, stop), check));
    }
    let gouge = solidcraft_cam::turn_gouge(&stock, &profile, tolerance);
    let part = (0..stock.radius.len()).map(|k| profile.radius_at(stock.z_of(k))).collect();
    Ok(TurnSimulated { placement, stock, part, findings, left, tolerance, gouge, notes })
}

/// A thing a turning simulation found, said as a program's notes say things (mm, the WCS's Z and X as a radius).
pub fn turn_finding_said(operation: &str, f: &solidcraft_cam::TurnFinding) -> String {
    let what = match f.kind {
        solidcraft_cam::TurnFindingKind::RapidIntoBar => "a rapid into the bar",
        solidcraft_cam::TurnFindingKind::HolderInBar => "the holder in the bar",
        solidcraft_cam::TurnFindingKind::Gouge => "a cut below the part",
    };
    format!("{operation}, move {}: {what} at Z {:.3} X {:.3}, {:.3} mm deep", f.move_index, f.at.z, f.at.x, f.depth)
}

fn taken<'a>(setup: &'a Setup, only: Option<&[String]>) -> std::result::Result<(Vec<&'a Operation>, Vec<String>), String> {
    if let Some(missing) = only.into_iter().flatten().find(|id| !setup.operations.iter().any(|op| op.id == **id)) {
        return Err(format!("setup '{}' has no operation '{missing}'", setup.id));
    }
    let named = |op: &Operation| only.is_none_or(|ids| ids.contains(&op.id));
    let left_out = setup
        .operations
        .iter()
        .filter(|op| only.is_some() && op.suppressed && named(op))
        .map(|op| format!("{} is suppressed: left out", op.name))
        .collect();
    Ok((setup.operations.iter().filter(|op| !op.suppressed && named(op)).collect(), left_out))
}

/// What a simulation or a program of a selection says of itself (decision 0074 of the CAM work): how many of the setup's
/// operations it has, where that is not all of them.
fn of_a_selection(setup: &Setup, taken: usize) -> Option<String> {
    let all = setup.operations.iter().filter(|op| !op.suppressed).count();
    (taken < all).then(|| format!("{taken} of the setup's {all} operations, from the raw stock: the others are not cut here"))
}

/// A toolpath with its tool and how far it means to cut into the part, when a simulation can cut
/// with that tool.
type Ready = std::result::Result<(Toolpath, Tool, IntoPart), String>;

fn ready_to_cut(toolpath: Toolpath, tool: solidcraft_cam::Result<&Tool>, into_part: IntoPart) -> Ready {
    let tool = tool.map_err(|e| e.to_string())?;
    solidcraft_cam::Simulation::cuts_with(tool).map_err(|e| e.to_string())?;
    Ok((toolpath, tool.clone(), into_part))
}

impl PlaybackOperation {
    fn new(op: &Operation, ready: Ready) -> PlaybackOperation {
        let length = ready.as_ref().ok().and_then(|(toolpath, ..)| toolpath.length().ok()).unwrap_or(0.0);
        PlaybackOperation { id: op.id.clone(), name: op.name.clone(), ready, length }
    }
}

/// The part's heights read lately: by a number for the bodies' geometry, the plane and the grid.
/// There can be millions in each, and so only a few are kept.
static HEIGHTS: std::sync::Mutex<Vec<(u64, Vec<f64>)>> = std::sync::Mutex::new(Vec::new());
const HEIGHTS_KEPT: usize = 4;

/// The stock of `setup`, placed at `placement`, uncut and with the part's heights over it, on a
/// grid of cells `cell` mm a side ([`manufacture_playback`]).
fn blank_of(
    s: &Session,
    cmd: &str,
    setup: &Setup,
    placement: &Placement,
    cell: Option<f64>,
) -> std::result::Result<solidcraft_cam::Simulation, String> {
    let size = placement.stock.size();
    let cell = cell.unwrap_or_else(|| (size.x.max(size.y) / SIMULATION_CELLS).clamp(SIMULATION_CELL.0, SIMULATION_CELL.1));
    let stock = solidcraft_cam::Simulation::new(placement.stock, cell, SIMULATION_TOLERANCE).map_err(|e| e.to_string())?;
    // The part over the stock's cells, in the WCS: anything below the stock where there is none.
    let plane = solidcraft_kernel::api::Plane { origin: placement.origin, x: placement.x_axis, y: placement.y_axis };
    let (top, below) = (placement.model.max.z, placement.stock.min.z - 1.0);
    let part = with_bodies(s, cmd, setup, |bodies| {
        let grid = &stock.stock;
        let asked = [grid.x, grid.y, grid.dx, grid.dy, grid.nx as f64, grid.ny as f64, top, below];
        read_or_keep(&HEIGHTS, reading_key(bodies, &plane, &asked), HEIGHTS_KEPT, || {
            let named: Vec<(&str, &solidcraft_kernel::Body)> = bodies.iter().map(|b| (b.name.as_str(), &b.body)).collect();
            super::cam_heights::part_heights(&named, &plane, grid, top, below).map_err(|e| bad(cmd, e))
        })
    })
    .map_err(said)?;
    stock.with_part(part).map_err(|e| e.to_string())
}

/// The setup `id`'s operations (but those switched off) cut in turn from its stock, and checked
/// against the part: [`manufacture_playback`] cut all the way.
pub fn manufacture_simulation(s: &Session, id: &str, cell: Option<f64>) -> std::result::Result<Simulated, String> {
    manufacture_playback(s, id, cell)?.at(f64::INFINITY).map(|(simulated, _)| simulated)
}

fn simulate(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.simulate";
    let p: CamSimulateParams = parse(CMD, "parameters", p)?;
    let playback = manufacture_playback_of(s, &p.setup, p.cell, p.operations.as_deref()).map_err(|e| bad(CMD, e))?;
    let (done, tool) = playback.at(p.along.unwrap_or(f64::INFINITY)).map_err(|e| bad(CMD, e))?;
    let (over_part, beside_part) = done.stock.leftover();
    let id_of = |index: usize| done.operations.get(index).map_or_else(String::new, |op| op.id.clone());
    let mut notes: Vec<String> = super::cam_bodies::manufacture_bodies_note(s, &p.setup).into_iter().collect();
    // A selection says so, and what it left out (decision 0074 of the CAM work).
    if p.operations.is_some() {
        let d = load(s, CMD)?;
        if let Some(setup) = d.setups.iter().find(|x| x.id == p.setup) {
            let (taken, left_out) = taken(setup, p.operations.as_deref()).map_err(|e| bad(CMD, e))?;
            notes.extend(of_a_selection(setup, taken.len()).into_iter().chain(left_out));
        }
    }
    reply(
        CMD,
        CamSimulated {
            setup: p.setup,
            notes,
            cell: done.stock.stock.cell,
            cells: [done.stock.stock.nx, done.stock.stock.ny],
            tolerance: done.stock.tolerance,
            stock_volume: done.stock_volume,
            removed: done.stock.removed,
            over_part,
            beside_part,
            below_stock: done.stock.below_stock,
            length: playback.length,
            along: p.along.map_or(playback.length, |along| along.clamp(0.0, playback.length)),
            tool: tool.map(|tool| crate::schema::manufacture::CamSimulatedTool {
                operation: id_of(tool.operation),
                number: tool.tool.number,
                at: [tool.at.x, tool.at.y, tool.at.z],
                minutes: tool.minutes,
            }),
            operations: done
                .operations
                .iter()
                .map(|op| CamSimulatedOperation {
                    id: op.id.clone(),
                    name: op.name.clone(),
                    removed: op.removed,
                    gouges: op.gouges,
                    rapid_hits: op.rapid_hits,
                    body_hits: op.body_hits,
                    skipped: op.skipped.clone(),
                })
                .collect(),
            gouge_count: done.stock.gouge_count,
            gouges: done
                .stock
                .gouges
                .iter()
                .map(|g| CamSimulatedHit { operation: id_of(g.operation), move_index: g.move_index, at: [g.at.x, g.at.y, g.at.z], depth: g.depth })
                .collect(),
            rapid_hit_count: done.stock.rapid_hit_count,
            rapid_hits: done
                .stock
                .rapid_hits
                .iter()
                .map(|h| CamSimulatedHit { operation: id_of(h.operation), move_index: h.move_index, at: [h.at.x, h.at.y, h.at.z], depth: h.depth })
                .collect(),
            body_hit_count: done.stock.body_hit_count,
            body_hits: done
                .stock
                .body_hits
                .iter()
                .map(|h| crate::schema::manufacture::CamSimulatedBodyHit {
                    operation: id_of(h.operation),
                    move_index: h.move_index,
                    part: body_part(h.part).to_string(),
                    at: [h.at.x, h.at.y, h.at.z],
                    depth: h.depth,
                })
                .collect(),
        },
    )
}

/// What a thing a simulation found is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FindingKind {
    /// A cut into the part.
    Gouge,
    /// A rapid through material.
    Rapid,
    /// The tool's shank or holder in material.
    Body(BodyPart),
}

/// One thing a simulation found, where it is (decision 0068 of the CAM work).
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub kind: FindingKind,
    /// Which of the setup's operations (those in the program, in their order), and which of its moves (a hole is one).
    pub operation: usize,
    pub move_index: usize,
    /// Where, in the setup's WCS, and how deep, mm.
    pub at: solidcraft_kernel::api::Vec3,
    pub depth: f64,
}

/// What the simulation `done` found, each thing where it is: cuts into the part first, then rapids through
/// material, then the tool's body in material; each in the program's order. The simulation keeps the first
/// hundred of each, and the deepest.
pub fn findings_of(done: &Simulated) -> Vec<Finding> {
    let sim = &done.stock;
    let found = |kind: FindingKind, operation: usize, move_index: usize, at: solidcraft_kernel::api::Vec3, depth: f64| Finding {
        kind,
        operation,
        move_index,
        at,
        depth,
    };
    let mut gouges: Vec<Finding> = sim.gouges.iter().map(|g| found(FindingKind::Gouge, g.operation, g.move_index, g.at, g.depth)).collect();
    let mut rapids: Vec<Finding> = sim.rapid_hits.iter().map(|h| found(FindingKind::Rapid, h.operation, h.move_index, h.at, h.depth)).collect();
    let mut bodies: Vec<Finding> = sim.body_hits.iter().map(|h| found(FindingKind::Body(h.part), h.operation, h.move_index, h.at, h.depth)).collect();
    for list in [&mut gouges, &mut rapids, &mut bodies] {
        list.sort_by_key(|f| (f.operation, f.move_index));
    }
    gouges.into_iter().chain(rapids).chain(bodies).collect()
}

/// A part of a tool that does not cut, in a word.
/// A length with all its digits, as a note says it: tidied to four decimals where it is shown, and its inches worked out
/// from all of them first, so they are what Simulate shows for it (one rounding).
fn whole(mm: f64) -> String {
    format!("{mm:.9}")
}

/// What the simulation `done` found, in a line each.
fn lines_of(done: &Simulated) -> Vec<String> {
    let mut notes = Vec::new();
    let sim = &done.stock;
    let name_of = |index: usize| done.operations.get(index).map_or("an operation", |op| op.name.as_str());
    if let Some(deepest) = sim.gouges.iter().max_by(|a, b| a.depth.total_cmp(&b.depth)) {
        notes.push(format!(
            "The simulation found {} move(s) that cut into the part, the deepest {} mm, in {}.",
            sim.gouge_count,
            whole(deepest.depth),
            name_of(deepest.operation)
        ));
    }
    if let Some(deepest) = sim.rapid_hits.iter().max_by(|a, b| a.depth.total_cmp(&b.depth)) {
        notes.push(format!(
            "The simulation found {} rapid move(s) through material, the deepest {} mm, in {}.",
            sim.rapid_hit_count,
            whole(deepest.depth),
            name_of(deepest.operation)
        ));
    }
    if let Some(deepest) = sim.body_hits.iter().max_by(|a, b| a.depth.total_cmp(&b.depth)) {
        notes.push(format!(
            "The simulation found {} move(s) with a tool's shank or holder in material, the deepest {} mm (the {}), in {}.",
            sim.body_hit_count,
            whole(deepest.depth),
            body_part(deepest.part),
            name_of(deepest.operation)
        ));
    }
    if sim.below_stock > sim.tolerance {
        notes.push(format!("A tool goes {} mm below the bottom of the stock: check what is under the part.", whole(sim.below_stock)));
    }
    notes.extend(done.operations.iter().filter_map(|op| op.skipped.as_ref().map(|why| format!("{} was not simulated: {why}", op.name))));
    notes
}

fn body_part(part: solidcraft_cam::BodyPart) -> &'static str {
    match part {
        solidcraft_cam::BodyPart::Shank => "shank",
        solidcraft_cam::BodyPart::Holder => "holder",
    }
}

fn op_toolpath_command(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.op.toolpath";
    let p: CamOpToolpathParams = parse(CMD, "parameters", p)?;
    let d = load(s, CMD)?;
    let (setup, op) = d
        .setups
        .iter()
        .find_map(|x| x.operations.iter().find(|o| o.id == p.id).map(|o| (x, o)))
        .ok_or_else(|| bad(CMD, format!("the design has no operation '{}'", p.id)))?;
    let worked = work(s, CMD, &d, setup, op, None, &mut None)?;
    let sharing = sharing_note(&d, op.tool);
    let notes = worked.said().into_iter().chain(sharing).chain(super::cam_bodies::note(s, setup)).map(|note| solidcraft_cam::tidied(&note)).collect();
    let stats = worked.toolpath.stats().map_err(|e| bad(CMD, e.to_string()))?;
    reply(
        CMD,
        CamOpToolpath {
            id: p.id,
            setup: setup.id.clone(),
            toolpath: serde_json::to_value(&worked.toolpath).map_err(|e| bad(CMD, e.to_string()))?,
            feed_length: stats.feed_length,
            rapid_length: stats.rapid_length,
            cut_minutes: stats.feed_minutes + stats.dwell_minutes,
            min: [stats.min.x, stats.min.y, stats.min.z],
            max: [stats.max.x, stats.max.y, stats.max.z],
            numbers: worked.numbers,
            notes,
        },
    )
}

fn op_edit(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.op.edit";
    let p: CamOpEditParams = parse(CMD, "parameters", p)?;
    let mut d = load(s, CMD)?;
    let tool = p.tool.map(|tool| d.tool(tool).map(Tool::reference)).transpose().map_err(|e| bad(CMD, e.to_string()))?;
    let setup = d
        .setups
        .iter_mut()
        .find(|x| x.operations.iter().any(|o| o.id == p.id))
        .ok_or_else(|| bad(CMD, format!("the design has no operation '{}'", p.id)))?;
    let (setup_id, operations) = (setup.id.clone(), setup.operations.len());
    let op = setup.operations.iter_mut().find(|o| o.id == p.id).ok_or_else(|| bad(CMD, format!("the design has no operation '{}'", p.id)))?;
    if let Some(name) = p.name {
        op.name = name;
    }
    if let Some(tool) = tool {
        op.tool = tool;
    }
    if let Some(suppressed) = p.suppressed {
        op.suppressed = suppressed;
    }
    // Its heights, whole (decision 0037): `{}` gives it its own again.
    if let Some(v) = &p.heights {
        op.heights = proposed_heights(CMD, &serde_json::json!({ "heights": v }))?;
    }
    // Its own parameters, whole; another kind's are a mistake, not something to drop quietly.
    let (kind, takes) = match &op.operation {
        OperationKind::Manual { .. } => ("a hand-made toolpath", "toolpath"),
        OperationKind::Drill { .. } => ("a drill operation", "drill"),
        OperationKind::Face { .. } => ("a facing", "face"),
        OperationKind::Contour { .. } => ("a contour", "contour"),
        OperationKind::Pocket { .. } => ("a pocket operation", "pocket"),
        OperationKind::Chamfer { .. } => ("a chamfer", "chamfer"),
        OperationKind::Slot { .. } => ("a slot operation", "slot"),
        OperationKind::Engrave { .. } => ("an engraving", "engrave"),
        OperationKind::Thread { .. } => ("a thread mill operation", "thread"),
        OperationKind::TurnFace { .. } => ("a facing on a lathe", "turn_face"),
        OperationKind::TurnRough { .. } => ("a roughing on a lathe", "turn_rough"),
        OperationKind::TurnFinish { .. } => ("a finish on a lathe", "turn_finish"),
        OperationKind::TurnGroove { .. } => ("a groove on a lathe", "turn_groove"),
        OperationKind::TurnPartOff { .. } => ("a part-off on a lathe", "turn_part_off"),
        OperationKind::TurnThread { .. } => ("a thread on a lathe", "turn_thread"),
        OperationKind::TurnDrill { .. } => ("a hole on a lathe's axis", "turn_drill"),
        OperationKind::TurnBore { .. } => ("a bore on a lathe", "turn_bore"),
        OperationKind::Rough3d { .. } => ("a 3D roughing", "rough3d"),
        OperationKind::Waterline { .. } => ("a waterline finish", "waterline"),
    };
    let given = [
        (&p.toolpath, "toolpath"),
        (&p.drill, "drill"),
        (&p.face, "face"),
        (&p.contour, "contour"),
        (&p.pocket, "pocket"),
        (&p.chamfer, "chamfer"),
        (&p.slot, "slot"),
        (&p.engrave, "engrave"),
        (&p.thread, "thread"),
        (&p.turn_face, "turn_face"),
        (&p.turn_rough, "turn_rough"),
        (&p.turn_finish, "turn_finish"),
        (&p.turn_groove, "turn_groove"),
        (&p.turn_part_off, "turn_part_off"),
        (&p.turn_thread, "turn_thread"),
        (&p.turn_drill, "turn_drill"),
        (&p.turn_bore, "turn_bore"),
        (&p.rough3d, "rough3d"),
        (&p.waterline, "waterline"),
    ];
    for (given, name) in given {
        if given.is_some() && name != takes {
            return Err(bad(CMD, format!("operation {} is {kind}: it takes `{takes}`, not `{name}`", op.id)));
        }
    }
    match &mut op.operation {
        OperationKind::Manual { toolpath } => {
            if let Some(v) = &p.toolpath {
                *toolpath = parse(CMD, "toolpath", v)?;
            }
        }
        OperationKind::Drill { drill } => {
            if let Some(v) = &p.drill {
                *drill = parse(CMD, "drill", v)?;
            }
        }
        OperationKind::Face { face } => {
            if let Some(v) = &p.face {
                *face = parse(CMD, "face", v)?;
            }
        }
        OperationKind::Contour { contour } => {
            if let Some(v) = &p.contour {
                *contour = parse(CMD, "contour", v)?;
            }
        }
        OperationKind::Pocket { pocket } => {
            if let Some(v) = &p.pocket {
                *pocket = parse(CMD, "pocket", v)?;
            }
        }
        OperationKind::Chamfer { chamfer } => {
            if let Some(v) = &p.chamfer {
                *chamfer = parse(CMD, "chamfer", v)?;
            }
        }
        OperationKind::Slot { slot } => {
            if let Some(v) = &p.slot {
                *slot = parse(CMD, "slot", v)?;
            }
        }
        OperationKind::Engrave { engrave } => {
            if let Some(v) = &p.engrave {
                *engrave = parse(CMD, "engrave", v)?;
            }
        }
        OperationKind::Thread { thread } => {
            if let Some(v) = &p.thread {
                *thread = parse(CMD, "thread", v)?;
            }
        }
        OperationKind::TurnFace { turn_face } => {
            if let Some(v) = &p.turn_face {
                *turn_face = parse(CMD, "turn_face", v)?;
            }
        }
        OperationKind::TurnRough { turn_rough } => {
            if let Some(v) = &p.turn_rough {
                *turn_rough = parse(CMD, "turn_rough", v)?;
            }
        }
        OperationKind::TurnFinish { turn_finish } => {
            if let Some(v) = &p.turn_finish {
                *turn_finish = parse(CMD, "turn_finish", v)?;
            }
        }
        OperationKind::TurnGroove { turn_groove } => {
            if let Some(v) = &p.turn_groove {
                *turn_groove = parse(CMD, "turn_groove", v)?;
            }
        }
        OperationKind::TurnPartOff { turn_part_off } => {
            if let Some(v) = &p.turn_part_off {
                *turn_part_off = parse(CMD, "turn_part_off", v)?;
            }
        }
        OperationKind::TurnThread { turn_thread } => {
            if let Some(v) = &p.turn_thread {
                *turn_thread = parse(CMD, "turn_thread", v)?;
            }
        }
        OperationKind::TurnDrill { turn_drill } => {
            if let Some(v) = &p.turn_drill {
                *turn_drill = parse(CMD, "turn_drill", v)?;
            }
        }
        OperationKind::TurnBore { turn_bore } => {
            if let Some(v) = &p.turn_bore {
                *turn_bore = parse(CMD, "turn_bore", v)?;
            }
        }
        OperationKind::Rough3d { rough3d } => {
            if let Some(v) = &p.rough3d {
                *rough3d = parse(CMD, "rough3d", v)?;
            }
        }
        OperationKind::Waterline { waterline } => {
            if let Some(v) = &p.waterline {
                *waterline = parse(CMD, "waterline", v)?;
            }
        }
    }
    store(s, CMD, &d)?;
    reply(CMD, CamOpWritten { id: p.id, setup: setup_id, operations })
}

fn op_delete(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.op.delete";
    let p: CamOpDeleteParams = parse(CMD, "parameters", p)?;
    let mut d = load(s, CMD)?;
    let setup = d
        .setups
        .iter_mut()
        .find(|x| x.operations.iter().any(|o| o.id == p.id))
        .ok_or_else(|| bad(CMD, format!("the design has no operation '{}'", p.id)))?;
    setup.operations.retain(|o| o.id != p.id);
    let (setup_id, operations) = (setup.id.clone(), setup.operations.len());
    store(s, CMD, &d)?;
    reply(CMD, CamOpWritten { id: p.id, setup: setup_id, operations })
}

fn op_move(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.op.move";
    let p: CamOpMoveParams = parse(CMD, "parameters", p)?;
    let mut d = load(s, CMD)?;
    let found = d.setups.iter_mut().find_map(|x| x.operations.iter().position(|o| o.id == p.id).map(|at| (x, at)));
    let (setup, at) = found.ok_or_else(|| bad(CMD, format!("the design has no operation '{}'", p.id)))?;
    let op = setup.operations.remove(at);
    let to = p.to.min(setup.operations.len());
    setup.operations.insert(to, op);
    let (setup_id, operations) = (setup.id.clone(), setup.operations.len());
    store(s, CMD, &d)?;
    reply(CMD, CamOpWritten { id: p.id, setup: setup_id, operations })
}

fn op_duplicate(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.op.duplicate";
    let p: CamOpDuplicateParams = parse(CMD, "parameters", p)?;
    let mut d = load(s, CMD)?;
    let id = next_id("op", d.setups.iter().flat_map(|x| &x.operations).map(|o| o.id.as_str()));
    let found = d.setups.iter_mut().find_map(|x| x.operations.iter().position(|o| o.id == p.id).map(|at| (x, at)));
    let (setup, at) = found.ok_or_else(|| bad(CMD, format!("the design has no operation '{}'", p.id)))?;
    let Some(mut copy) = setup.operations.get(at).cloned() else { return Err(bad(CMD, format!("the design has no operation '{}'", p.id))) };
    // Its own name: the one given, or the operation's with the first number its setup has not.
    let taken = |name: &str| setup.operations.iter().any(|o| o.name == name);
    let numbered = (2..setup.operations.len() + 3).map(|n| format!("{} ({n})", copy.name)).find(|name| !taken(name));
    copy.name = p.name.or(numbered).unwrap_or_else(|| copy.name.clone());
    copy.id.clone_from(&id);
    setup.operations.insert(at + 1, copy);
    let (setup_id, operations) = (setup.id.clone(), setup.operations.len());
    store(s, CMD, &d)?;
    reply(CMD, CamOpWritten { id, setup: setup_id, operations })
}

/// Where a setup's work origin is, in a sheet's words.
fn origin_words(s: &Session, origin: &WcsOrigin) -> String {
    match origin {
        WcsOrigin::StockBox { anchor } | WcsOrigin::ModelBox { anchor } => {
            let of = if matches!(origin, WcsOrigin::ModelBox { .. }) { "part" } else { "stock" };
            let level = match anchor.z {
                BoxSide::Max => "top",
                BoxSide::Min => "bottom",
                BoxSide::Center => "middle height",
            };
            let across = match anchor.x {
                BoxSide::Min => "left",
                BoxSide::Max => "right",
                BoxSide::Center => "",
            };
            let along = match anchor.y {
                BoxSide::Min => "front",
                BoxSide::Max => "back",
                BoxSide::Center => "",
            };
            let place = match (along, across) {
                ("", "") => "the middle".to_string(),
                ("", side) | (side, "") => format!("the middle of the {side} edge"),
                (along, across) => format!("the {along} {across} corner"),
            };
            format!("{place} of the {of}'s {level}")
        }
        WcsOrigin::ModelPoint { reference } => cam_origin::origin_words(s, reference),
        WcsOrigin::Explicit { point } => format!("X {} mm, Y {} mm, Z {} mm of the model", point.x, point.y, point.z),
    }
}

/// What an operation is, in a sheet's words: its kind, but a drilling that taps is a tap, one
/// that reams is a ream, and a contour inside its openings says so.
fn operation_words(operation: &OperationKind) -> String {
    match operation {
        OperationKind::Drill { drill } if matches!(drill.cycle, solidcraft_cam::DrillCycle::Tap { .. }) => "tap".into(),
        OperationKind::Drill { drill } if matches!(drill.cycle, solidcraft_cam::DrillCycle::Ream { .. }) => "ream".into(),
        OperationKind::Contour { contour } if contour.side == ContourSide::Inside => "inside contour".into(),
        other => kind_words(other),
    }
}

/// A kind as serde names it (`flat_end_mill`), in words.
fn kind_words(kind: &impl serde::Serialize) -> String {
    let named = serde_json::to_value(kind).unwrap_or(Value::Null);
    named.as_str().or_else(|| named.get("kind").and_then(Value::as_str)).unwrap_or("").replace('_', " ")
}

fn setup_sheet(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.setup.sheet";
    let p: crate::schema::manufacture::CamSetupSheetParams = parse(CMD, "parameters", p)?;
    let d = load(s, CMD)?;
    let setup = d.setups.iter().find(|x| x.id == p.setup).ok_or_else(|| bad(CMD, format!("the design has no setup '{}'", p.setup)))?;
    let units = match p.units.as_deref() {
        Some("mm") => LengthUnit::Millimetre,
        Some("inch") => LengthUnit::Inch,
        Some(other) => return Err(bad(CMD, format!("units must be mm or inch, not '{other}'"))),
        None => {
            // The design's own: inches where it is drawn in inches or feet.
            let per_mm = crate::doc::display_units::unit_scale(&s.doc.units).0;
            if [25.4, 304.8].iter().any(|mm| (per_mm * mm - 1.0).abs() < 1e-9) { LengthUnit::Inch } else { LengthUnit::Millimetre }
        }
    };
    if let Some(path) = &p.path
        && !(path.to_ascii_lowercase().ends_with(".html") || path.to_ascii_lowercase().ends_with(".htm"))
    {
        return Err(bad(CMD, "a setup sheet is written to an .html file"));
    }
    // The operations as Post Process works them out, in the same order; one whose toolpath can't
    // be worked out is listed with the reason, and the next starts afresh.
    let (mut placed, mut at) = (None, None);
    let (mut operations, mut notes) = (Vec::new(), Vec::new());
    for op in setup.operations.iter().filter(|o| !o.suppressed) {
        let listed = work(s, CMD, &d, setup, op, at, &mut placed).map_err(said).and_then(|worked| {
            let stats = worked.toolpath.stats().map_err(|e| e.to_string())?;
            let pieces = worked.toolpath.drawn(VIEW_ARC_TOLERANCE).map_err(|e| e.to_string())?;
            Ok((worked, stats, pieces))
        });
        let named = solidcraft_cam::SheetOperation {
            name: op.name.clone(),
            tool: op.tool,
            kind: operation_words(&op.operation),
            rpm: None,
            feed: None,
            lowest_z: None,
            minutes: None,
            trouble: None,
            cuts: Vec::new(),
        };
        operations.push(match listed {
            Ok((worked, stats, pieces)) => {
                at = Some(worked.toolpath.moves.iter().fold(worked.toolpath.start, |p, m| m.end(p)));
                notes.extend(worked.said().iter().map(|note| format!("{}: {note}", op.name)));
                let number = |key: &str| worked.numbers.get(key).and_then(Value::as_f64);
                solidcraft_cam::SheetOperation {
                    rpm: number("rpm"),
                    feed: number("feed"),
                    lowest_z: Some(stats.min.z),
                    minutes: Some(stats.feed_minutes + stats.dwell_minutes),
                    cuts: pieces.iter().filter(|(how, ..)| *how != Drawn::Rapid).map(|(_, a, b)| [a.x, a.y, b.x, b.y]).collect(),
                    ..named
                }
            }
            Err(why) => {
                at = None;
                solidcraft_cam::SheetOperation { trouble: Some(why), ..named }
            }
        });
    }
    let placement = match placed {
        Some(placement) => placement,
        None => cam_origin::place(s, CMD, setup)?.placement,
    };
    notes.extend(cam_origin::note(s, setup));
    notes.extend(super::cam_bodies::note(s, setup));
    // What the simulation found.
    match manufacture_playback(s, &setup.id, None) {
        Ok(playback) => notes.extend(playback.found().0),
        Err(why) => notes.push(format!("The simulation could not be run: {why}")),
    }
    let used: Vec<u32> = operations.iter().map(|o| o.tool).collect();
    notes.extend(offset_notes(&d, &used));
    notes.extend(shared_notes(&d, &used));
    let tools: Vec<solidcraft_cam::SheetTool> = d
        .tools
        .iter()
        .filter(|t| used.contains(&t.reference()))
        .map(|t| solidcraft_cam::SheetTool {
            reference: t.reference(),
            number: t.number,
            name: t.name.clone(),
            kind: kind_words(&t.kind),
            diameter: t.geometry.diameter,
            flutes: t.flutes,
            stick_out: t.holder.stick_out,
            // What programs call, whatever offset the tool keeps.
            length_offset: t.number,
            diameter_offset: t.diameter_offset,
        })
        .collect();
    let sheet = solidcraft_cam::SetupSheet {
        title: s.doc.name.clone(),
        setup: setup.name.clone(),
        date: p.date,
        units,
        material: setup.material.clone(),
        work_offset: setup.work_offset,
        origin: in_units(vec![origin_words(s, &setup.wcs.origin)], units).concat(),
        placement,
        tools,
        operations: operations
            .into_iter()
            .map(|op| solidcraft_cam::SheetOperation { trouble: op.trouble.map(|why| in_units(vec![why], units).concat()), ..op })
            .collect(),
        notes: in_units(notes, units),
    };
    let html = sheet.html().map_err(|e| bad(CMD, e.to_string()))?;
    if let Some(path) = &p.path {
        write_file(CMD, path, html.as_bytes(), p.overwrite, "the setup sheet")?;
    }
    reply(
        CMD,
        crate::schema::manufacture::CamSetupSheet {
            html,
            tools: sheet.tools.len(),
            operations: sheet.operations.len(),
            left_out: sheet.operations.iter().filter(|o| o.trouble.is_some()).count(),
            minutes: sheet.operations.iter().filter_map(|o| o.minutes).sum(),
            notes: sheet.notes,
            path: p.path,
        },
    )
}

fn post(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "cam.post";
    let p: CamPostParams = parse(CMD, "parameters", p)?;
    let (posted, notes, warnings, _) = posted_program(s, CMD, &p)?;
    if let Some(path) = &p.path {
        write_file(CMD, path, posted.text.as_bytes(), p.overwrite, "the program")?;
    }
    reply(
        CMD,
        CamPosted {
            post: p.post,
            lines: posted.text.lines().count(),
            text: posted.text,
            moves: posted.written.moves.len(),
            machine_retracts: posted.read_back.machine_retracts,
            tolerance_mm: posted.tolerance,
            notes: notes.into_iter().chain(posted.notes).collect(),
            warnings,
            path: p.path,
        },
    )
}

/// A setup's program before it is saved, as Post Process shows it.
pub struct ProgramPreview {
    pub text: String,
    pub lines: usize,
    /// The moves written, each read back and matched with its toolpath.
    pub moves: usize,
    /// What the operations, the simulation and the post had to say.
    pub notes: Vec<String>,
    /// Those of the notes to check before the program is run.
    pub warnings: Vec<String>,
    /// What the simulation found of it, each where the program is.
    pub findings: Vec<ProgramFinding>,
}

/// A thing the simulation found of a program, and where the program is (decision 0068 of the CAM work).
#[derive(Clone, Debug, PartialEq)]
pub struct ProgramFinding {
    pub finding: Finding,
    /// Its operation's name.
    pub operation: String,
    /// The line of the program its move ends on (counted from 1), where it was written.
    pub line: Option<usize>,
}

/// The program `cam.post` would write from `params`, without writing a file: for Post Process
/// to show the program before it is saved, or to say why there would be none. It reads the
/// design and changes nothing.
pub fn manufacture_program(s: &Session, params: &Value) -> std::result::Result<ProgramPreview, String> {
    const CMD: &str = "cam.preview";
    let p: CamPostParams = parse(CMD, "parameters", given(params)).map_err(said)?;
    let (posted, notes, warnings, findings) = posted_program(s, CMD, &p).map_err(said)?;
    Ok(ProgramPreview {
        warnings,
        findings,
        lines: posted.text.lines().count(),
        moves: posted.written.moves.len(),
        notes: notes.into_iter().chain(posted.notes).collect(),
        text: posted.text,
    })
}

/// What to check where one of the tools `used` (their references) keeps another length offset than
/// programs call for it: they call its number (decision 0053 of the CAM work).
fn offset_notes(d: &ManufactureData, used: &[u32]) -> Vec<String> {
    d.tools
        .iter()
        .filter(|tool| used.contains(&tool.reference()) && tool.length_offset != tool.number)
        .map(|tool| {
            let (number, kept) = (tool.number, tool.length_offset);
            format!("tool {number} keeps length offset {kept}, but the program calls H{number}: set its length in H{number}")
        })
        .collect()
}

/// `notes` as someone who works in `units` reads them: in inches too (decision 0051 of the CAM work).
fn in_units(notes: Vec<String>, units: LengthUnit) -> Vec<String> {
    // The inches from all the digits, then the long numbers tidied: one rounding.
    match units {
        LengthUnit::Millimetre => notes.iter().map(|note| solidcraft_cam::tidied(note)).collect(),
        LengthUnit::Inch => notes.iter().map(|note| solidcraft_cam::tidied(&solidcraft_cam::with_inches(note))).collect(),
    }
}

/// A setup's program as `p` asks for it, read back, and what its operations had to say. It
/// writes no file.
/// A setup's program, what there is to say of it, what of that is to be checked before it is run, and what the
/// simulation found of it, each at its line.
fn posted_program(s: &Session, cmd: &str, p: &CamPostParams) -> Result<(Posted, Vec<String>, Vec<String>, Vec<ProgramFinding>)> {
    let d = load(s, cmd)?;
    let setup = d.setups.iter().find(|x| x.id == p.setup).ok_or_else(|| bad(cmd, format!("the design has no setup '{}'", p.setup)))?;
    let post = super::cam_posts::named(cmd, &p.post)?;
    // A lathe's post for a turning setup, a mill's for a milling one (decision 0078 of the CAM work).
    let turning = setup.kind == SetupKind::Turning;
    if (post.machine_kind == MachineKind::Lathe) != turning {
        let (writes_for, setup_does, wanted) = if turning { ("a mill", "turns on a lathe", "lathe") } else { ("a lathe", "mills", "mill") };
        return Err(bad(
            cmd,
            format!("the {} post writes programs for {writes_for}, and setup '{}' {setup_does}: choose a {wanted}'s post", post.id, setup.name),
        ));
    }
    let units = match p.units.as_deref() {
        None | Some("mm") => LengthUnit::Millimetre,
        Some("inch") => LengthUnit::Inch,
        Some(other) => return Err(bad(cmd, format!("units must be mm or inch, not '{other}'"))),
    };
    // One program: the setup's operations in order (those named, decision 0074 of the CAM work), each starting where the one
    // before ended.
    let (taken, left_out) = taken(setup, p.operations.as_deref()).map_err(|e| bad(cmd, e))?;
    let mut program: Option<Toolpath> = None;
    let mut placed = None;
    let mut notes: Vec<String> = cam_origin::note(s, setup).into_iter().chain(super::cam_bodies::note(s, setup)).collect();
    let mut only_noted: Vec<String> = left_out.clone();
    // A program of some of the setup's operations says so every time: a warning (its words for a program).
    if p.operations.is_some() {
        let all = setup.operations.iter().filter(|op| !op.suppressed).count();
        if taken.len() < all {
            notes.push(format!("this program has {} of the setup's {all} operations", taken.len()));
        }
    }
    notes.extend(left_out);
    // A post whose words for the length offset name the tool calls its number.
    let used: Vec<u32> = taken.iter().map(|o| o.tool).collect();
    if post.tool_length_offset.as_deref().is_some_and(|words| words.contains("{tool}")) {
        notes.extend(offset_notes(&d, &used));
    }
    notes.extend(shared_notes(&d, &used));
    // Where each operation starts in the program, with its name (decision 0029 of the CAM work).
    let mut starts: Vec<(usize, String)> = Vec::new();
    // Each as the simulation cuts it.
    let mut cut: Vec<PlaybackOperation> = Vec::new();
    for op in taken {
        let start = program.as_ref().map(|all| all.moves.iter().fold(all.start, |at, m| m.end(at)));
        let worked = work(s, cmd, &d, setup, op, start, &mut placed)?;
        let of_this = |n: String| format!("operation {} ({}): {n}", op.id, op.name);
        notes.extend(worked.said().into_iter().map(of_this));
        only_noted.extend(worked.notes.iter().cloned().map(of_this));
        let toolpath = &worked.toolpath;
        // After a change of tool as well, where this post does not go across before it comes down.
        if let Some(to) = super::cam_clear::first_way(toolpath)
            && !post.xy_before_z
            && !goes_on(&d, setup, op)
            && !matches!(op.operation, OperationKind::Manual { .. })
        {
            let (tool, placement) = tool_and_placement(s, cmd, &d, setup, op, &mut placed)?;
            let way = Toolpath { start: toolpath.start, moves: vec![solidcraft_cam::Move::Rapid { to }] };
            let said = super::cam_clear::rapid_warnings(s, cmd, setup, &placement, tool, &way, true);
            notes.extend(said.into_iter().map(|warning| of_this(warning.text)));
        }
        cut.push(PlaybackOperation::new(op, ready_to_cut(toolpath.clone(), d.tool(op.tool), worked.into_part.clone())));
        starts.push((program.as_ref().map_or(0, |all| all.moves.len()), op.name.clone()));
        match &mut program {
            None => program = Some(toolpath.clone()),
            Some(all) => {
                let end = all.moves.iter().fold(all.start, |at, m| m.end(at));
                let gap = ((end.x - toolpath.start.x).powi(2) + (end.y - toolpath.start.y).powi(2) + (end.z - toolpath.start.z).powi(2)).sqrt();
                if !(gap <= 1e-6) {
                    return Err(bad(
                        cmd,
                        format!("operation {} starts {gap:.4} mm away from where the one before it ends; give it a rapid from there", op.id),
                    ));
                }
                all.moves.extend(toolpath.moves.iter().copied());
            }
        }
    }
    // Operations that follow one another with the same tool keep it: no change to the tool that
    // is in the spindle, and nothing stopped for one (decision 0022 of the CAM work).
    // What the simulation finds of it, as the sheet says (decision 0059 of the CAM work).
    // Where it can't be, as with no bodies, that is said, and the program is posted as it is.
    let placement = placed.map_or_else(|| cam_origin::place(s, cmd, setup).map(|at| at.placement).map_err(said), Ok);
    let (found, spots) = if turning {
        // The bar as its radius along the axis (decision 0080 of the CAM work): what it finds is to be checked, what each
        // operation leaves is said.
        match manufacture_turn_simulation(s, &p.setup, p.operations.as_deref()) {
            Ok(sim) => {
                let mut found: Vec<String> = sim.findings.iter().map(|(op, f)| turn_finding_said(op, f)).collect();
                found.extend(sim.gouge.map(|(at, depth)| format!("the bar cut below the part at Z {:.3} X {:.3}, {depth:.3} mm deep", at.z, at.x)));
                found.extend(sim.notes);
                // What each operation leaves is said. In a setup that finishes the part, what is left at its end past what a
                // finish leaves is to be checked (a groove a finish goes over is the Groove's after it).
                for (op, left, _) in &sim.left {
                    let Some((at, most)) = left else { continue };
                    let said = format!("after {op}, the most stock left over the part: {most:.3} mm at Z {:.3}", at.z);
                    only_noted.push(said.clone());
                    notes.push(said);
                }
                let beyond = sim.left.iter().filter_map(|(_, _, check)| *check).reduce(f64::max);
                if let (Some(beyond), Some((last, Some((at, most)), _))) = (beyond, sim.left.last())
                    && *most > beyond
                {
                    notes.push(format!(
                        "at the end of the setup (after {last}), {most:.3} mm of stock is left over the part at Z {:.3}: more than a finish leaves",
                        at.z
                    ));
                }
                (found, Vec::new())
            }
            Err(why) => (vec![format!("The simulation could not be run: {why}")], Vec::new()),
        }
    } else {
        match placement.and_then(|placement| Ok((blank_of(s, cmd, setup, &placement, None)?, placement))) {
            Ok((blank, placement)) => Playback::new(placement, blank, cut).found(),
            Err(why) => (vec![format!("The simulation could not be run: {why}")], Vec::new()),
        }
    };
    // Where each operation starts, and each thing found is, in the program as it is posted: marks of the moves
    // they are at (a thing found is at a move, and every move is kept).
    let spots: Vec<(Finding, usize)> =
        spots.into_iter().filter_map(|f| starts.get(f.operation).map(|start| start.0 + f.move_index).map(|k| (f, k))).collect();
    let marks: Vec<usize> = starts.iter().map(|start| start.0).chain(spots.iter().map(|(_, k)| *k)).collect();
    let (program, mut at) =
        program.ok_or_else(|| bad(cmd, format!("setup '{}' has no operations to post", setup.id)))?.without_needless_changes_marked(&marks);
    let spot_marks = at.split_off(starts.len());
    let names: Vec<String> = starts.iter().map(|start| start.1.clone()).collect();
    notes.extend(found.iter().cloned());
    // What the program says of itself: each operation's name where it starts, and its tools. Which
    // tool each has is said by its place, as several may have one number.
    let said = p.comments.unwrap_or(true);
    let place = |reference: &u32| d.tools.iter().position(|tool| tool.reference() == *reference);
    let cuts_with = at.iter().copied().zip(&used).filter_map(|(at, tool)| Some((at, place(tool)?))).collect();
    let ctx = ProgramContext {
        program_number: p.program_number.unwrap_or(1),
        program_name: p.program_name.clone().unwrap_or_else(|| setup.name.clone()),
        units,
        work_offset: setup.work_offset,
        optional_stop: p.optional_stop.unwrap_or(true),
        comments: if said { at.into_iter().zip(starts.into_iter().map(|start| start.1)).collect() } else { Vec::new() },
        tools: if said {
            d.tools.iter().map(|tool| ProgramTool { number: tool.number, name: tool.name.clone(), diameter: tool.geometry.diameter }).collect()
        } else {
            Vec::new()
        },
        cuts_with: if said { cuts_with } else { Vec::new() },
        properties: p.properties.clone(),
    };
    let mut posted = post.write(&program, &ctx).map_err(|e| bad(cmd, e.to_string()))?;
    posted.notes = in_units(std::mem::take(&mut posted.notes), units);
    let findings = spots
        .into_iter()
        .zip(spot_marks)
        .map(|((finding, _), k)| {
            let line = posted.move_lines.get(k).copied().flatten();
            let operation = names.get(finding.operation).cloned().unwrap_or_default();
            ProgramFinding { finding, operation, line }
        })
        .collect();
    // What it found comes first of what is to be checked: the most there is to check, and first to be seen.
    let rest = notes.iter().filter(|note| !only_noted.contains(note) && !found.contains(note));
    let warnings = found.iter().chain(rest).cloned().collect();
    Ok((posted, in_units(notes, units), in_units(warnings, units), findings))
}

#[cfg(test)]
#[path = "manufacture_tests.rs"]
mod tests;
