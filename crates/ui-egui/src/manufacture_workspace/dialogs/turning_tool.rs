//! A lathe's tool, built from its parts (decision 0077 of the CAM work): an insert (or a grooving blade, or a thread insert)
//! and its holder or boring bar, with a drawing of it to scale beside the fields, as the lathe sees it (X up, Z to the right),
//! that follows every number typed; and the angles that say what it can reach. Presets of common tools to start from.
use serde_json::{Value, json};
use solidcraft_engine::cmd::{INSERT_SHAPES, TurningKind, TurningSide, TurningTool, Zx, manufacture_data, manufacture_number_note, read_insert_code};
use solidcraft_theme::Tokens;
use solidcraft_ui_text::{tr, tr_label};

use super::form_tabs::helped_row;
use super::{ANY_MATERIAL, Edited, Worked, form_tabs, refusal, surface_speed_field, window_words};
use crate::SolveApp;
use crate::ui_kit;

/// The kinds, as the form offers them: the command's word and the label; after them, a milling tool (the other form).
const KINDS: [(&str, &str); 3] =
    [("insert", "manufacture.turning_kind_insert"), ("groove", "manufacture.turning_kind_groove"), ("thread", "manufacture.turning_kind_thread")];
const SIDES: [(&str, &str); 2] = [("outside", "manufacture.turning_side_outside"), ("inside", "manufacture.turning_side_inside")];
const HANDS: [(&str, &str); 3] =
    [("right", "manufacture.turning_hand_right"), ("left", "manufacture.turning_hand_left"), ("neutral", "manufacture.turning_hand_neutral")];
/// The holder styles a form offers (ISO 5608's letter and cutting edge angle κr); after them, an angle typed.
const STYLES: [(char, f64); 7] = [('L', 95.0), ('J', 93.0), ('H', 107.5), ('V', 72.5), ('G', 90.0), ('K', 75.0), ('D', 45.0)];

/// A lathe's tool to start from: its kind, side, insert shape (an index into [`INSERT_SHAPES`]), the insert's inscribed circle,
/// thickness, nose radius and clearance, the holder's angle, shank width, height, length and overhang, mm and degrees.
struct Preset {
    kind: usize,
    side: usize,
    shape: usize,
    insert: [f64; 4],
    holder: [f64; 5],
    /// A blade's width, depth and corner radius; a thread insert's angle, nose radius, finest and coarsest pitch.
    blade: [f64; 3],
    thread: [f64; 4],
}

/// Our own presets (decision 0077): a CNMG 432 in a 95° holder, a DNMG 432 and a VNMG 332 in 93° ones, a CCMT 32.51 on a
/// 16 mm boring bar, a 3 mm grooving and part-off blade, a 60° outside thread insert. Inch sizes are exact in mm.
const PRESETS: &[Preset] = &[
    Preset { kind: 0, side: 0, shape: 0, insert: [12.7, 4.7625, 0.79375, 0.0], holder: [95.0, 20.0, 20.0, 125.0, 5.0], blade: BLADE, thread: THREAD },
    Preset { kind: 0, side: 0, shape: 1, insert: [12.7, 4.7625, 0.79375, 0.0], holder: [93.0, 20.0, 20.0, 125.0, 8.0], blade: BLADE, thread: THREAD },
    Preset {
        kind: 0,
        side: 0,
        shape: 3,
        insert: [9.525, 4.7625, 0.79375, 0.0],
        holder: [93.0, 20.0, 20.0, 125.0, 10.0],
        blade: BLADE,
        thread: THREAD,
    },
    Preset { kind: 0, side: 1, shape: 0, insert: [9.525, 3.97, 0.397, 7.0], holder: [95.0, 16.0, 16.0, 150.0, 10.0], blade: BLADE, thread: THREAD },
    Preset { kind: 1, side: 0, shape: 0, insert: [12.7, 4.7625, 0.79375, 0.0], holder: [90.0, 20.0, 20.0, 125.0, 0.0], blade: BLADE, thread: THREAD },
    Preset { kind: 2, side: 0, shape: 0, insert: [12.7, 4.7625, 0.79375, 0.0], holder: [90.0, 20.0, 20.0, 125.0, 5.0], blade: BLADE, thread: THREAD },
];
const BLADE: [f64; 3] = [3.0, 20.0, 0.2];
/// The drawing's width, and its greatest height, in form cards: a detail of the tool's head, square, beside the fields; and
/// the window's width, with room for both.
const TURNING_PICTURE: f32 = 0.85;
const TURNING_CARDS: f32 = 2.5;
const THREAD: [f64; 4] = [60.0, 0.1, 0.5, 3.0];

/// The form for a lathe's tool.
pub(crate) struct TurningToolForm {
    pub number: u32,
    /// The name typed; empty for one made from the tool's code.
    pub name: String,
    pub kind: usize,
    pub side: usize,
    pub hand: usize,
    /// An index into [`INSERT_SHAPES`].
    pub shape: usize,
    /// The insert's inscribed circle, thickness and nose radius, mm, and clearance, degrees.
    pub inscribed: f64,
    pub thickness: f64,
    pub nose_radius: f64,
    pub clearance: f64,
    /// An insert's code typed: filled in from when it is read.
    pub code: String,
    /// An index into [`STYLES`], or past them for the angle typed.
    pub style: usize,
    pub cutting_edge_angle: f64,
    pub shank_width: f64,
    pub shank_height: f64,
    pub length: f64,
    pub overhang: f64,
    pub blade: [f64; 3],
    pub thread: [f64; 4],
    /// Surface speed, m/min, and feed per revolution, mm.
    pub surface_speed: f64,
    pub feed_per_rev: f64,
    /// The preset it was last started from.
    pub preset: usize,
    /// Whether the form asks to be a milling tool's instead.
    pub to_milling: bool,
    taken: Worked<Option<String>>,
    editing: Option<Edited>,
    pub error: Option<String>,
}

impl TurningToolForm {
    /// A new lathe's tool, the first preset's, under the next free number.
    pub fn new(app: &SolveApp) -> TurningToolForm {
        let data = manufacture_data(&app.session.doc).unwrap_or_default();
        let number = (1..).find(|n| !data.tools.iter().any(|t| t.number == *n)).unwrap_or(1);
        let mut form = TurningToolForm {
            number,
            name: String::new(),
            kind: 0,
            side: 0,
            hand: 0,
            shape: 0,
            inscribed: 0.0,
            thickness: 0.0,
            nose_radius: 0.0,
            clearance: 0.0,
            code: String::new(),
            style: 0,
            cutting_edge_angle: 95.0,
            shank_width: 0.0,
            shank_height: 0.0,
            length: 0.0,
            overhang: 0.0,
            blade: BLADE,
            thread: THREAD,
            surface_speed: 200.0,
            feed_per_rev: 0.25,
            preset: 0,
            to_milling: false,
            taken: Worked::new(),
            editing: None,
            error: None,
        };
        form.start_from(0);
        form
    }

    /// The form for changing the lathe's tool `reference`: why not, when the design has no such tool or it is not a lathe's.
    pub fn edit(app: &SolveApp, reference: u32) -> Result<TurningToolForm, String> {
        let data = manufacture_data(&app.session.doc)?;
        let tool = data.tool(reference).map_err(|e| e.to_string())?;
        let turning = tool.turning.clone().ok_or_else(|| tr("manufacture.edit_unsupported_tool").to_string())?;
        let base = serde_json::to_value(tool).map_err(|e| e.to_string())?;
        let mut form = TurningToolForm::new(app);
        let word = |options: &[(&str, &str)], v: &Value| options.iter().position(|o| Some(o.0) == v.as_str()).unwrap_or(0);
        let t = &base["turning"];
        (form.kind, form.side, form.hand) = (word(&KINDS, &t["kind"]), word(&SIDES, &t["side"]), word(&HANDS, &t["hand"]));
        if let Some(i) = turning.insert {
            form.shape = INSERT_SHAPES.iter().position(|s| *s == i.shape).unwrap_or(0);
            (form.inscribed, form.thickness, form.nose_radius, form.clearance) = (i.inscribed, i.thickness, i.nose_radius, i.clearance);
        }
        if let Some(b) = turning.blade {
            form.blade = [b.width, b.depth, b.corner_radius];
        }
        if let Some(p) = turning.thread {
            form.thread = [p.angle, p.nose_radius, p.min_pitch, p.max_pitch];
        }
        let h = turning.holder;
        form.cutting_edge_angle = h.cutting_edge_angle;
        form.style = STYLES.iter().position(|s| (s.1 - h.cutting_edge_angle).abs() < 1e-9).unwrap_or(STYLES.len());
        (form.shank_width, form.shank_height, form.length, form.overhang) = (h.shank_width, h.shank_height, h.length, h.overhang);
        if let Some(data) = tool.cutting_data.first() {
            (form.surface_speed, form.feed_per_rev) = (data.surface_speed, data.chip_load);
        }
        (form.number, form.name) = (tool.number, tool.name.clone());
        form.editing = Some(Edited { id: json!(reference), title: tool.name.clone(), base, ..Edited::default() });
        Ok(form)
    }

    /// Every field as preset `i` has it.
    fn start_from(&mut self, i: usize) {
        let Some(p) = PRESETS.get(i) else { return };
        (self.kind, self.side, self.shape, self.preset) = (p.kind, p.side, p.shape, i);
        [self.inscribed, self.thickness, self.nose_radius, self.clearance] = p.insert;
        [self.cutting_edge_angle, self.shank_width, self.shank_height, self.length, self.overhang] = p.holder;
        self.style = STYLES.iter().position(|s| (s.1 - self.cutting_edge_angle).abs() < 1e-9).unwrap_or(STYLES.len());
        (self.blade, self.thread) = (p.blade, p.thread);
        self.code.clear();
    }

    /// The tool as the form has it, as `cam.tool.create` takes its turning part.
    fn turning(&self) -> Value {
        let word = |options: &[(&'static str, &str)], i: usize| options.get(i).map_or(options[0].0, |o| o.0);
        let kind = word(&KINDS, self.kind);
        let shape = INSERT_SHAPES.get(self.shape).map_or('C', |s| s.letter());
        let mut turning = json!({
            "kind": kind, "side": word(&SIDES, self.side), "hand": word(&HANDS, self.hand),
            "holder": {
                "cutting_edge_angle": self.cutting_edge_angle, "shank_width": self.shank_width, "shank_height": self.shank_height,
                "length": self.length, "overhang": self.overhang
            }
        });
        match kind {
            "groove" => turning["blade"] = json!({"width": self.blade[0], "depth": self.blade[1], "corner_radius": self.blade[2]}),
            "thread" => {
                turning["thread"] =
                    json!({"angle": self.thread[0], "nose_radius": self.thread[1], "min_pitch": self.thread[2], "max_pitch": self.thread[3]})
            }
            _ => {
                turning["insert"] = json!({
                    "shape": shape.to_string(), "inscribed": self.inscribed, "thickness": self.thickness,
                    "nose_radius": self.nose_radius, "clearance": self.clearance
                })
            }
        }
        turning
    }

    /// What the tool is, read back as the CAM engine reads it: `None` while its numbers do not make a tool.
    pub(crate) fn tool(&self) -> Option<TurningTool> {
        let tool: TurningTool = serde_json::from_value(self.turning()).ok()?;
        tool.validate().ok()?;
        Some(tool)
    }

    /// The `cam.tool.create` (or `cam.tool.edit`) parameters.
    pub fn params(&self) -> Value {
        let name = match self.name.trim() {
            "" => self.usual_name(),
            typed => typed.to_string(),
        };
        let mut tool = json!({
            "number": self.number, "name": name, "kind": "turning",
            "geometry": {"diameter": 0.0, "corner_radius": 0.0, "flute_length": 0.0, "shoulder_length": 0.0, "overall_length": 0.0,
                         "shank_diameter": 0.0, "tip_angle": 0.0, "tip_diameter": 0.0, "thread_pitch": 0.0},
            "flutes": 1, "holder": {"stick_out": 0.0, "segments": []},
            "length_offset": self.number, "diameter_offset": self.number, "coolant": "flood",
            "cutting_data": [{"material": ANY_MATERIAL, "surface_speed": self.surface_speed, "chip_load": self.feed_per_rev,
                              "plunge_factor": 0.5, "ramp_factor": 0.5}],
            "overrides": {"rpm": null, "feed": null},
            "turning": self.turning()
        });
        match &self.editing {
            Some(edited) => {
                // What the form does not show (its coolant, its offsets) stays as it is.
                for key in ["coolant", "length_offset", "diameter_offset"] {
                    if let Some(kept) = edited.base.get(key) {
                        tool[key] = kept.clone();
                    }
                }
                json!({"number": edited.id.clone(), "tool": tool})
            }
            None => json!({"tool": tool}),
        }
    }

    /// A name made from what it is: its code and its holder's angle ("CNMG 120408 · L 95°"), a blade's width, a thread
    /// insert's angle.
    fn usual_name(&self) -> String {
        let style = match STYLES.get(self.style) {
            Some((letter, angle)) => format!("{letter} {angle}°"),
            None => format!("{}°", self.cutting_edge_angle),
        };
        match self.tool() {
            Some(tool) if tool.kind == TurningKind::Insert => {
                let code = tool.iso_code().unwrap_or_default();
                let metric = code.split(" / ").next().unwrap_or_default().to_string();
                format!("{metric} · {style}")
            }
            Some(tool) if tool.kind == TurningKind::Groove => format!("{} {} mm", tr("manufacture.turning_kind_groove"), self.blade[0]),
            _ => format!("{} {}°", tr("manufacture.turning_kind_thread"), self.thread[0]),
        }
    }

    /// Reads an insert's code typed ("CNMG 432", "CNMG 120408", "CCMT 09T304"): what it says fills its fields; what it does not
    /// say stays as it was.
    fn read_code(&mut self) {
        let read = read_insert_code(&self.code);
        if let Some(shape) = read.shape {
            self.shape = INSERT_SHAPES.iter().position(|s| *s == shape).unwrap_or(self.shape);
        }
        self.clearance = read.clearance.unwrap_or(self.clearance);
        self.inscribed = read.inscribed.unwrap_or(self.inscribed);
        self.thickness = read.thickness.unwrap_or(self.thickness);
        self.nose_radius = read.nose_radius.unwrap_or(self.nose_radius);
    }

    pub(super) fn show(mut self, app: &mut SolveApp, ctx: &egui::Context, units: &str, decimals: u8) -> Option<TurningToolForm> {
        let own = self.editing.as_ref().and_then(|edited| edited.id.as_u64()).and_then(|own| u32::try_from(own).ok());
        let number = self.number;
        self.taken.refresh(app, &json!(number), || Ok(manufacture_number_note(&app.session.doc, number, own)));
        let (pivot, at) = crate::shell::floating_editor_anchor(app, ctx);
        let (title, ok) = window_words(&self.editing, "cmd.cam_tool_create");
        let ready = self.tool().is_some();
        let (closed, action) = ui_kit::Window::new(egui::Id::unique("sc_manufacture_turning_tool"), "cam_turning_tool", &title)
            .placed(pivot, at)
            .cards(TURNING_CARDS)
            .fields()
            .actions(ok, tr("ui.cancel"), None)
            .show(ctx, ready, |ui| {
                // The tool drawn beside its fields, where there is room for both; over them where there is not, in sight.
                let t = Tokens::get();
                let picture = TURNING_PICTURE * t.form_card_width;
                let fields = ui.available_width() - picture - t.space_12;
                if fields < t.form_card_width {
                    picture_of(ui, self.tool().as_ref(), egui::vec2(ui.available_width(), picture));
                    self.fields(ui, units, decimals);
                } else {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = t.space_12;
                        let beside = ui
                            .vertical(|ui| {
                                ui.set_width(fields);
                                self.fields(ui, units, decimals);
                            })
                            .response
                            .rect;
                        picture_of(ui, self.tool().as_ref(), egui::vec2(picture, picture.min(beside.height())));
                    });
                }
                if let Some((_, Some(taken))) = self.taken.get() {
                    ui_kit::status_line(ui, taken, ui_kit::StatusTone::Warning);
                }
                refusal(ui, self.error.as_deref());
            });
        match action {
            ui_kit::Action::Ok => self.accept(app),
            _ if closed => None,
            _ => Some(self),
        }
    }

    fn accept(mut self, app: &mut SolveApp) -> Option<TurningToolForm> {
        let command = if self.editing.is_some() { "cam.tool.edit" } else { "cam.tool.create" };
        match app.run(command, self.params()) {
            Ok(made) => {
                if self.editing.is_none() {
                    app.manufacture_workspace.made_tool = made.get("reference").and_then(Value::as_u64).and_then(|made| u32::try_from(made).ok());
                }
                None
            }
            Err(why) => {
                self.error = Some(why);
                Some(self)
            }
        }
    }

    fn fields(&mut self, ui: &mut egui::Ui, units: &str, decimals: u8) {
        super::form_tabs::number_boxes(ui);
        let labels = |options: &[(&str, &str)]| -> Vec<String> { options.iter().map(|o| tr(o.1).to_string()).collect() };
        // What it is, and a preset to start from.
        form_tabs::group(ui, "manufacture.group_tool");
        let presets: Vec<String> = PRESETS.iter().enumerate().map(|(i, _)| preset_label(i)).collect();
        let presets: Vec<&str> = presets.iter().map(String::as_str).collect();
        let mut preset = self.preset;
        if ui_kit::choice_row(ui, tr("manufacture.turning_preset"), "manufacture_turning_preset", &mut preset, &presets).changed() {
            self.start_from(preset);
        }
        let mut kinds = labels(&KINDS);
        kinds.push(tr("manufacture.kind_milling").to_string());
        let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
        let mut kind = self.kind;
        if ui_kit::choice_row(ui, tr_label("Type"), "manufacture_turning_kind", &mut kind, &kinds).changed() {
            if kind == KINDS.len() {
                self.to_milling = true;
            } else {
                self.kind = kind;
            }
        }
        let sides = labels(&SIDES);
        let sides: Vec<&str> = sides.iter().map(String::as_str).collect();
        ui_kit::choice_row(ui, tr("manufacture.turning_side"), "manufacture_turning_side", &mut self.side, &sides);
        let hands = labels(&HANDS);
        let hands: Vec<&str> = hands.iter().map(String::as_str).collect();
        ui_kit::choice_row(ui, tr("manufacture.turning_hand"), "manufacture_turning_hand", &mut self.hand, &hands);
        ui_kit::row(ui, tr("manufacture.tool_number"), |ui| ui_kit::whole_number_field(ui, &mut self.number, 1..=9999, ""));
        let usual_name = self.usual_name();
        ui_kit::row(ui, tr_label("Name"), |ui| ui_kit::text_field(ui, &mut self.name, &usual_name));
        // The insert, the blade or the thread profile.
        match self.kind {
            1 => {
                form_tabs::group(ui, "manufacture.group_blade");
                for (label, value) in
                    ["manufacture.blade_width", "manufacture.blade_depth", "manufacture.blade_corner"].into_iter().zip(self.blade.iter_mut())
                {
                    ui_kit::row(ui, tr(label), |ui| ui_kit::length_field(ui, value, units, decimals));
                }
            }
            2 => {
                form_tabs::group(ui, "manufacture.group_thread_profile");
                let [angle, nose, finest, coarsest] = &mut self.thread;
                ui_kit::row(ui, tr("manufacture.thread_angle"), |ui| ui_kit::number_field(ui, angle, 1.0..=179.0, 0.5, "°"));
                ui_kit::row(ui, tr("manufacture.insert_nose_radius"), |ui| ui_kit::length_field(ui, nose, units, decimals));
                ui_kit::row(ui, tr("manufacture.thread_min_pitch"), |ui| ui_kit::length_field(ui, finest, units, decimals));
                ui_kit::row(ui, tr("manufacture.thread_max_pitch"), |ui| ui_kit::length_field(ui, coarsest, units, decimals));
            }
            _ => {
                form_tabs::group(ui, "manufacture.group_insert");
                // A code typed fills the fields it says.
                // Shown faint while nothing is typed: the insert's own code, metric.
                let said = self.tool().and_then(|t| t.iso_code()).and_then(|c| c.split(" / ").next().map(str::to_string)).unwrap_or_default();
                let typed = ui_kit::row(ui, tr("manufacture.insert_code"), |ui| ui_kit::text_field(ui, &mut self.code, &said));
                if typed.1 {
                    self.read_code();
                }
                let shapes: Vec<String> =
                    INSERT_SHAPES.iter().map(|s| s.corner_angle().map_or(format!("{}", s.letter()), |a| format!("{} · {a}°", s.letter()))).collect();
                let shapes: Vec<&str> = shapes.iter().map(String::as_str).collect();
                ui_kit::choice_row(ui, tr("manufacture.insert_shape"), "manufacture_insert_shape", &mut self.shape, &shapes);
                ui_kit::row(ui, tr("manufacture.insert_inscribed"), |ui| ui_kit::length_field(ui, &mut self.inscribed, units, decimals));
                ui_kit::row(ui, tr("manufacture.insert_thickness"), |ui| ui_kit::length_field(ui, &mut self.thickness, units, decimals));
                ui_kit::row(ui, tr("manufacture.insert_nose_radius"), |ui| ui_kit::length_field(ui, &mut self.nose_radius, units, decimals));
                ui_kit::row(ui, tr("manufacture.insert_clearance"), |ui| ui_kit::number_field(ui, &mut self.clearance, 0.0..=44.0, 0.5, "°"));
            }
        }
        // The holder, or the boring bar.
        form_tabs::group(ui, "manufacture.group_holder");
        let mut styles: Vec<String> = STYLES.iter().map(|(letter, angle)| format!("{letter} · {angle}°")).collect();
        styles.push(tr("manufacture.holder_style_own").to_string());
        let styles: Vec<&str> = styles.iter().map(String::as_str).collect();
        if ui_kit::choice_row(ui, tr("manufacture.holder_style"), "manufacture_holder_style", &mut self.style, &styles).changed()
            && let Some((_, angle)) = STYLES.get(self.style)
        {
            self.cutting_edge_angle = *angle;
        }
        if ui_kit::row(ui, tr("manufacture.holder_angle"), |ui| ui_kit::number_field(ui, &mut self.cutting_edge_angle, 1.0..=179.0, 0.5, "°"))
            .changed()
        {
            self.style = STYLES.iter().position(|s| (s.1 - self.cutting_edge_angle).abs() < 1e-9).unwrap_or(STYLES.len());
        }
        let inside = self.side == 1;
        let width = if inside { "manufacture.holder_bar_diameter" } else { "manufacture.holder_shank_width" };
        ui_kit::row(ui, tr(width), |ui| ui_kit::length_field(ui, &mut self.shank_width, units, decimals));
        if !inside {
            ui_kit::row(ui, tr("manufacture.holder_shank_height"), |ui| ui_kit::length_field(ui, &mut self.shank_height, units, decimals));
        } else {
            self.shank_height = self.shank_width;
        }
        ui_kit::row(ui, tr("manufacture.holder_length"), |ui| ui_kit::length_field(ui, &mut self.length, units, decimals));
        ui_kit::row(ui, tr("manufacture.holder_overhang"), |ui| ui_kit::length_field(ui, &mut self.overhang, units, decimals));
        // What follows from it.
        if let Some(tool) = self.tool() {
            if let Some(code) = tool.iso_code() {
                ui_kit::value_row(ui, tr("manufacture.insert_code_is"), &code);
            }
            if let Some(trailing) = tool.trailing_edge_angle() {
                ui_kit::value_row(ui, tr("manufacture.turning_trailing"), &format!("{trailing:.1}°"));
            }
            ui_kit::value_row(ui, tr("manufacture.turning_tip"), &tool.tip_direction().to_string());
        }
        // Its speed and feed.
        form_tabs::group(ui, "manufacture.group_speed_feed");
        helped_row(ui, "manufacture.tool_surface_speed", "manufacture.help_tool_surface_speed", |ui| {
            surface_speed_field(ui, &mut self.surface_speed, units)
        });
        ui_kit::row(ui, tr("manufacture.turning_feed_per_rev"), |ui| ui_kit::length_field(ui, &mut self.feed_per_rev, units, decimals.max(3)));
    }
}

/// A preset's label: its code (or a blade's width, a thread insert's angle) and its kind.
fn preset_label(i: usize) -> String {
    let Some(p) = PRESETS.get(i) else { return String::new() };
    let kind = KINDS.get(p.kind).map_or("", |k| tr(k.1));
    match p.kind {
        1 => format!("{} mm · {kind}", p.blade[0]),
        2 => format!("{}° · {kind}", p.thread[0]),
        _ => {
            let shape = INSERT_SHAPES.get(p.shape).map_or('C', |s| s.letter());
            let side = SIDES.get(p.side).map_or("", |s| tr(s.1));
            format!("{shape} · {}° · {side}", p.holder[0])
        }
    }
}

/// Draws `tool` to scale in a box `size` big, as the lathe sees it (X up, Z to the right): its holder see-through, its
/// insert solid, the line of the part's surface through its imaginary tip, the tip and the nose's centre marked, and its
/// angles.
fn picture_of(ui: &mut egui::Ui, tool: Option<&TurningTool>, size: egui::Vec2) {
    let (whole, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    crate::scenario::publish_handle("manufacture:tool:picture", whole.center());
    let Some(tool) = tool else { return };
    let t = Tokens::get();
    // A line of its angles on the side away from the tool (under an outside one, over a boring bar), the drawing in the rest.
    let font = egui::FontId::proportional(t.font_small);
    let strip = t.font_small + t.space_8;
    let below = tool.side == TurningSide::Outside;
    let (rect, words) = if below {
        (egui::Rect::from_min_max(whole.min, whole.max - egui::vec2(0.0, strip)), egui::pos2(whole.left() + t.space_4, whole.bottom() - t.space_4))
    } else {
        (egui::Rect::from_min_max(whole.min + egui::vec2(0.0, strip), whole.max), egui::pos2(whole.left() + t.space_4, whole.top() + t.space_4))
    };
    let (insert, holder) = (tool.insert_outline(), tool.holder_outline());
    // A detail of the tool's head, as a drawing would show it: the insert and the holder near it, which runs on out of the
    // picture (its length is a number in the form), so that the insert is big enough to check.
    let reach = insert.iter().fold(0.0_f64, |m, p| m.max(p.z.abs()).max(p.x.abs()));
    let near = (reach + tool.holder.shank_width).max(2.5 * reach);
    let within = |p: &Zx| Zx { z: p.z.clamp(-near, near), x: p.x.clamp(-near, near) };
    let start = (Zx { z: 0.0, x: 0.0 }, Zx { z: 0.0, x: 0.0 });
    let (lo, hi) = insert
        .iter()
        .chain(&holder)
        .map(within)
        .fold(start, |(lo, hi), p| (Zx { z: lo.z.min(p.z), x: lo.x.min(p.x) }, Zx { z: hi.z.max(p.z), x: hi.x.max(p.x) }));
    // Room round it, and the line of the part's surface a little beyond the tip.
    let (margin, pad) = (f64::from(t.space_8), 0.12 * near);
    let (lo, hi) = (Zx { z: lo.z - pad, x: lo.x - pad }, Zx { z: hi.z + pad, x: hi.x + pad });
    let scale = ((f64::from(rect.width()) - 2.0 * margin) / (hi.z - lo.z)).min((f64::from(rect.height()) - 2.0 * margin) / (hi.x - lo.x));
    if !(scale > 0.0 && scale.is_finite()) {
        return;
    }
    let at = |p: Zx| egui::pos2(rect.left() + (margin + (p.z - lo.z) * scale) as f32, rect.bottom() - (margin + (p.x - lo.x) * scale) as f32);
    let painter = ui.painter_at(rect);
    // The holder see-through, as the viewport draws one; the insert solid. Each outline is convex, and points closer than a
    // pixel are one (a small nose's pieces would make slivers whose smoothed edges spike out across the picture).
    let outline = |points: &[Zx]| {
        let mut drawn: Vec<egui::Pos2> = Vec::with_capacity(points.len());
        for p in points.iter().map(|p| at(*p)) {
            if drawn.last().is_none_or(|q| q.distance(p) >= 1.0) {
                drawn.push(p);
            }
        }
        while drawn.len() > 3 && drawn.first().zip(drawn.last()).is_some_and(|(a, b)| a.distance(*b) < 1.0) {
            drawn.pop();
        }
        drawn
    };
    let shank = outline(&holder);
    if shank.len() >= 3 {
        painter.add(egui::Shape::convex_polygon(shank, t.construction_plane, egui::Stroke::new(1.0, t.construction_geom)));
    }
    let tip = outline(&insert);
    if tip.len() >= 3 {
        painter.add(egui::Shape::convex_polygon(tip, t.manipulator.gamma_multiply(0.85), egui::Stroke::new(1.0, t.body_edge)));
    }
    // The part's surface through the tip (dashed), the imaginary tip, and the nose's centre.
    let dash = egui::Stroke::new(1.0, t.form_dim);
    painter.extend(egui::Shape::dashed_line(&[at(Zx { z: lo.z, x: 0.0 }), at(Zx { z: hi.z, x: 0.0 })], dash, 4.0, 3.0));
    painter.circle_stroke(at(Zx::default()), 3.0, egui::Stroke::new(1.5, t.warning));
    let centre = at(tool.nose_centre());
    let cross = egui::Stroke::new(1.0, t.text);
    painter.line_segment([centre - egui::vec2(3.0, 0.0), centre + egui::vec2(3.0, 0.0)], cross);
    painter.line_segment([centre - egui::vec2(0.0, 3.0), centre + egui::vec2(0.0, 3.0)], cross);
    // Its angles: the corner's, the cutting edge's and the trailing edge's.
    let mut angles = Vec::new();
    if let Some(corner) = tool.corner_angle() {
        angles.push(format!("ε {corner}°"));
    }
    if tool.kind == TurningKind::Insert {
        angles.push(format!("κr {}°", tool.holder.cutting_edge_angle));
    }
    if let Some(trailing) = tool.trailing_edge_angle() {
        angles.push(format!("κr′ {trailing:.1}°"));
    }
    let align = if below { egui::Align2::LEFT_BOTTOM } else { egui::Align2::LEFT_TOP };
    ui.painter_at(whole).text(words, align, angles.join("   "), font, t.text_dim);
}

#[cfg(test)]
impl TurningToolForm {
    /// Each preset's tool, as the form makes it from the preset; the form is left at the last.
    pub(super) fn presets_made(&mut self) -> Vec<Option<TurningTool>> {
        (0..PRESETS.len())
            .map(|i| {
                self.start_from(i);
                self.tool()
            })
            .collect()
    }
}
