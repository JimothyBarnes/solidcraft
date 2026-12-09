//! The CAM engine for SolidCraft's Manufacture workspace: the [`Toolpath`] a machining operation
//! produces, its [`Move`]s, and the units and tolerances they are measured in.
//!
//! The crate knows nothing of documents, designs or the UI. Its inputs are plain data and its
//! outputs are toolpaths and reports, so it can be tested on its own. Later phases add the
//! strategies that compute toolpaths and the post-processor here. [`read_gcode`] reads G-code
//! back into a toolpath, so every program we write can be checked against its source. Holes are
//! one [`Move::Drill`] each (decision 0008); [`Toolpath::expanded`] gives the moves they make.
//!
//! Units are millimetres, minutes and radians internally: positions in mm, feeds in mm/min,
//! spindle speeds in rev/min, dwells in seconds. [`LengthUnit`] converts at the edges only.
//!
//! Every input is checked ([`Toolpath::validate`], [`Tolerance::new`]) and every size is capped
//! ([`MAX_MOVES`]): a bad toolpath is an error, never a panic.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod chamfer;
mod clear;
mod contour;
mod cycle;
mod design_tools;
mod drill;
mod engrave;
mod face;
mod feeds;
mod furthest;
mod gcode_reader;
mod heights;
mod into_part;
mod machine;
mod manufacture;
pub mod measure;
mod offset;
mod open_contour;
mod open_pocket;
mod placement;
mod pocket;
mod post;
mod rough3d;
mod sheet;
mod sim;
mod slot;
mod thread;
mod tool;
mod toolpath;
mod turn_bore;
mod turn_drill;
mod turn_face;
mod turn_finish;
mod turn_groove;
mod turn_profile;
mod turn_rough;
mod turn_sim;
mod turn_thread;
mod turning_tool;
mod units;
mod warning;
mod waterline;

pub use chamfer::{
    CHAMFER_TIP_ANGLES, CHAMFER_TOOLS, ChamferChain, ChamferEdges, ChamferOp, ChamferWall, Chamfered, DEFAULT_CHAMFER_TIP_BELOW,
    DEFAULT_CHAMFER_WIDTH, MIN_CHAMFER_WIDTH,
};
pub use clear::{PartAt, TooNear, too_near, too_near_between};
pub use contour::{
    ContourOp, ContourSide, Contoured, CutDirection, DEFAULT_CONTOUR_CLEAR, DEFAULT_CONTOUR_STEPDOWN, DEFAULT_CONTOUR_STEPOVER, DEFAULT_LEAD_RADIUS,
    DEFAULT_TAB_HEIGHT, DEFAULT_TAB_WIDTH, MAX_CONTOUR_LEVELS, MAX_CONTOUR_OPENINGS, MAX_CONTOUR_PASSES, MAX_TABS, Tabs, WALL_TOOLS,
};
pub use cycle::{CycleMotion, DrillCycle, G98Rule, MAX_CYCLE_DISTANCE, MAX_PECKS, MIN_HOLE_DEPTH, MIN_PECK, PeckRetract};
pub use design_tools::FIRST_TOOL_ID;
pub use drill::{Between, DepthTo, DrillOp, Drilled, HoleAt, HoleOrder, MAX_HOLES, drilling_warning};
pub use engrave::{DEFAULT_ENGRAVE_DEPTH, ENGRAVING_TOOLS, EngraveOp, Engraved, MAX_ENGRAVE_PIECES, MIN_ENGRAVE_DEPTH};
pub use face::{DEFAULT_FACE_CLEAR, DEFAULT_FACE_STEPOVER, FACING_TOOLS, FaceOp, FacePattern, Faced, MAX_FACE_LEVELS, MAX_FACE_PASSES};
pub use feeds::GENERIC_MAX_RPM;
pub use gcode_reader::{MAX_LINE_CHARS, MAX_LINES, ReadBack, ReadSettings, read as read_gcode};
pub use heights::{HeightFrom, HeightRef, Heights};
pub use into_part::{Along, BrokenEdge, BrokenEdges, IntoPart, Meant};
pub use machine::{BUILTIN_MACHINES, GENERIC_LATHE, GENERIC_MILL, Machine, machine, machine_of};

pub use manufacture::{
    BoxAnchor, BoxOffsets, BoxSide, MANUFACTURE_DATA_OWNER, MANUFACTURE_FORMAT, MAX_DESIGN_TOOLS, MAX_OPERATIONS, MAX_REFERENCES, MAX_SETUPS,
    ManufactureData, Operation, OperationKind, SafeHeights, Setup, SetupKind, Stock, Wcs, WcsOrientation, WcsOrigin,
};
pub use offset::{JOINT_TOLERANCE, MAX_OFFSET_SEGMENTS, offset_region, offset_regions};
pub use open_pocket::OpenFloor;
pub use placement::{Bounds, Placement};
pub use pocket::{
    DEFAULT_POCKET_STEPDOWN, DEFAULT_POCKET_STEPOVER, DEFAULT_RAMP_ANGLE, MAX_POCKET_LEVELS, MAX_POCKET_RINGS, MAX_POCKET_STEPOVER, MAX_POCKETS,
    PocketOp, PocketShape, Pocketed,
};
pub use post::{
    Arcs, BUILTIN_POSTS, Comments, Cycles, Line, LineNumbers, MAX_POST_PROPERTIES, MAX_PROPERTY_TEXT, MachineKind, Modal, Numbers, POST_FORMAT, Post,
    Posted, ProgramContext, ProgramTool, Property, PropertyChoice, PropertyKind, Sequences,
};
pub use rough3d::{ROUGH3D_LEAVE, Rough3dOp, Roughed3d};
pub use sheet::{MAX_SHEET_PIECES, MAX_SHEET_ROWS, SetupSheet, SheetOperation, SheetTool};
pub use sim::{BodyHit, BodyPart, CutReport, Engaged, Gouge, HeightField, MAX_FIELD_CELLS, MAX_LISTED, MIN_CELL, RapidHit, Simulation, ToolShape};
pub use slot::{DEFAULT_SLOT_STEPDOWN, MAX_SLOT_LEVELS, MAX_SLOTS, SlotLine, SlotOp, SlotShape, Slotted, slot_line};
pub use thread::{DEFAULT_THREAD_PASSES, MAX_THREAD_PASSES, MAX_THREADS, THREAD_DEPTH, ThreadHand, ThreadOp, Threaded, thread_size};
pub use tool::{
    CuttingData, Engagement, FeedWarning, Holder, HolderSegment, MAX_CUTTING_DATA, MAX_HOLDER_SEGMENTS, MAX_TOOLS, Overrides, SpeedsFeeds,
    TOOL_LIBRARY_FORMAT, Tool, ToolGeometry, ToolKind, ToolLibrary,
};
pub use toolpath::{
    ARC_RADIUS_TOLERANCE, ARC_RADIUS_TOLERANCE_INCH, ArcDirection, Coolant, Drawn, MAX_DWELL_SECONDS, MAX_FEED, MAX_MOVES, MAX_SPINDLE_RPM,
    MAX_TOOL_NUMBER, Move, Partway, Plane, SpindleDirection, Stats, Toolpath,
};
pub use turn_bore::{BORE_DEPTH, BORE_LEAVE_X, BORE_LEAVE_Z, BORE_PULL_OFF, TurnBoreOp, TurnBored};
pub use turn_drill::{HoleOnAxis, TurnDrillOp, TurnDrilled, point_length as drill_point_length};
pub use turn_face::{DEFAULT_TOP_SPEED, DEFAULT_TURN_CLEARANCE, DEFAULT_TURN_FACE_FINISH, DEFAULT_TURN_FACE_STEP, TurnFaceOp, TurnFaced};
pub use turn_finish::{TurnFinishOp, TurnFinished};
pub use turn_groove::{GROOVE_OVERLAP, Groove, PART_OFF_SLOW_FEED, PART_OFF_SLOW_FROM, TurnGrooveOp, TurnGrooved, TurnPartOffOp, grooves};
pub use turn_profile::{TurnedProfile, turned_profile};
pub use turn_rough::{DEFAULT_LEAVE_X, DEFAULT_LEAVE_Z, DEFAULT_PULL_OFF, DEFAULT_ROUGH_DEPTH, TurnRoughOp, TurnRoughed};
pub use turn_sim::{
    Envelope, MAX_TURN_CELLS, TURN_CELL, TurnFinding, TurnFindingKind, TurnedStock, envelopes, gouge as turn_gouge, left as turn_left,
    simulate as simulate_turning, thread_below as turn_thread_below,
};
pub use turn_thread::{
    DEPTH_55, DEPTH_60, Infeed, MIN_LAST_PASS, PULL_OUT_LEADS, RUN_IN_LEADS, THREAD_FEED_CHECK, ThreadToCut, TurnThreadOp, TurnThreaded, pass_depths,
    passes_for,
};
pub use turning_tool::{
    Blade, Hand, INSERT_SHAPES, Insert, InsertCode, InsertShape, ThreadProfile, TurningHolder, TurningKind, TurningSide, TurningTool, Zx,
    read_insert_code, thinned,
};
pub use units::{DEFAULT_TOLERANCE, LengthUnit, MAX_COORDINATE, MM_PER_INCH, Tolerance, sentence, tidied, with_inches};
pub use warning::{About, LOOSE, Warning, rest_warning};
pub use waterline::{DEFAULT_WATERLINE_STEPDOWN, WaterlineOp, Waterlined};

/// Why a toolpath or a value was refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Error {
    /// A move is not usable: the index of the move and why.
    #[error("move {index}: {reason}")]
    BadMove { index: usize, reason: String },
    /// The toolpath has more moves than [`MAX_MOVES`].
    #[error("too many moves: {count} (at most {max})")]
    TooManyMoves { count: usize, max: usize },
    /// A G-code program could not be read: the 1-based line and why.
    #[error("line {line}: {message}")]
    Gcode { line: usize, message: String },
    /// A post file is not usable.
    #[error("post: {0}")]
    BadPost(String),
    /// A written program did not read back as the moves it was written for.
    #[error("post read-back, move {index}: {message}")]
    PostMismatch { index: usize, message: String },
    /// A value outside its allowed range.
    #[error("{0}")]
    BadValue(String),
}

/// The crate's result type.
pub type Result<T> = std::result::Result<T, Error>;
