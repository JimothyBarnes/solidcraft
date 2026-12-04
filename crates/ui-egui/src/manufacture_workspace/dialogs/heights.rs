//! The Heights section of an operation's form (decision 0037 of the CAM work): clearance,
//! retract, top and bottom, each from a reference with an offset, as `cam.op.*`'s `heights`
//! takes them. Folded until opened; a form whose heights are left alone gives none, so the
//! operation's own are used, as before.
use serde_json::{Value, json};
use solidcraft_engine::Sel;
use solidcraft_engine::cmd::{Drawn, OperationPreview};
use solidcraft_engine::doc::display_units::format_length;
use solidcraft_theme::Tokens;
use solidcraft_ui_text::tr;

use super::form_tabs::helped;
use super::{labels, word};
use crate::SolveApp;
use crate::manufacture_workspace::picking;
use crate::ui_kit;

/// What clearance and retract are measured from: the setup's own first.
const FROM_TRAVEL: [(&str, &str); 5] = [
    ("setup", "manufacture.height_from_setup"),
    ("stock_top", "manufacture.height_from_stock_top"),
    ("model_top", "manufacture.height_from_model_top"),
    ("point", "manufacture.height_from_point"),
    ("z", "manufacture.height_from_z"),
];
/// What a top is measured from: the operation's own first.
const FROM_TOP: [(&str, &str); 6] = [
    ("feature", "manufacture.height_from_feature"),
    ("stock_top", "manufacture.height_from_stock_top"),
    ("model_top", "manufacture.height_from_model_top"),
    ("model_bottom", "manufacture.height_from_model_bottom"),
    ("point", "manufacture.height_from_point"),
    ("z", "manufacture.height_from_z"),
];
/// What a bottom is measured from: the operation's own first.
const FROM_BOTTOM: [(&str, &str); 7] = [
    ("feature", "manufacture.height_from_feature"),
    ("model_bottom", "manufacture.height_from_model_bottom"),
    ("stock_bottom", "manufacture.height_from_stock_bottom"),
    ("model_top", "manufacture.height_from_model_top"),
    ("stock_top", "manufacture.height_from_stock_top"),
    ("point", "manufacture.height_from_point"),
    ("z", "manufacture.height_from_z"),
];
/// The heights, in the order the section shows them, with their keys and labels.
const HEIGHTS: [(&str, &str); 4] = [
    ("clearance", "manufacture.height_clearance"),
    ("retract", "manufacture.height_retract"),
    ("top", "manufacture.height_top"),
    ("bottom", "manufacture.height_bottom"),
];

/// What the help on each height's row says, in the same order.
const HEIGHTS_HELP: [&str; 4] =
    ["manufacture.help_height_clearance", "manufacture.help_height_retract", "manufacture.help_height_top", "manufacture.help_height_bottom"];

fn froms(height: usize) -> &'static [(&'static str, &'static str)] {
    match height {
        0 | 1 => &FROM_TRAVEL,
        2 => &FROM_TOP,
        _ => &FROM_BOTTOM,
    }
}

/// One height as the section has it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Row {
    /// Which of its references.
    from: usize,
    /// mm, up positive.
    offset: f64,
    /// The point picked on the model, in model coordinates, for a height from one.
    at: Option<[f64; 3]>,
}

/// An operation's heights in its form.
#[derive(Clone, Debug)]
pub(crate) struct HeightsForm {
    rows: [Row; 4],
    /// Which of the heights the operation takes.
    shown: [bool; 4],
    /// The height waiting for a point to be clicked on the model, and what was picked for the
    /// form when it began (put back after the click, so the form's own picks stay as they are),
    /// read at the next frame.
    picking: Option<(usize, Option<Vec<Sel>>)>,
}

impl HeightsForm {
    /// The operation's own heights: `shown` says which of clearance, retract, top and bottom it
    /// takes.
    pub(crate) fn new(shown: [bool; 4]) -> HeightsForm {
        HeightsForm { rows: Default::default(), shown, picking: None }
    }

    /// The heights of the operation `id` as the design keeps them.
    pub(crate) fn kept(app: &SolveApp, id: &str, shown: [bool; 4]) -> HeightsForm {
        let kept = solidcraft_engine::cmd::manufacture_data(&app.session.doc)
            .ok()
            .and_then(|data| data.setups.iter().flat_map(|s| s.operations.iter()).find(|o| o.id == id).and_then(|o| o.heights))
            .and_then(|heights| serde_json::to_value(heights).ok())
            .unwrap_or(Value::Null);
        HeightsForm::from_value(&kept, shown)
    }

    /// The heights `kept` gives (as an operation keeps them, or as defaults keep them: decision 0071 of the CAM work).
    pub(crate) fn from_value(kept: &Value, shown: [bool; 4]) -> HeightsForm {
        let mut form = HeightsForm::new(shown);
        for (k, (key, _)) in HEIGHTS.iter().enumerate() {
            let Some(height) = kept.get(*key) else { continue };
            let from = height["from"].as_str().unwrap_or("feature");
            // The setup's and the feature's are one choice, each in its own list.
            let at = froms(k).iter().position(|f| f.0 == from || (k < 2 && from == "feature") || (k >= 2 && from == "setup")).unwrap_or(0);
            let point = height["at"].as_array().and_then(|v| Some([v.first()?.as_f64()?, v.get(1)?.as_f64()?, v.get(2)?.as_f64()?]));
            if let Some(row) = form.rows.get_mut(k) {
                *row = Row { from: at, offset: height["offset"].as_f64().unwrap_or(0.0), at: point };
            }
        }
        form
    }

    /// The `heights` parameter: `None` when every height shown is the operation's own.
    pub(crate) fn params(&self) -> Option<Value> {
        self.params_without("")
    }

    /// The `heights` parameter without the height `left` (`"bottom"`), which the operation keeps itself.
    pub(crate) fn params_without(&self, left: &str) -> Option<Value> {
        let mut heights = serde_json::Map::new();
        for (k, (key, _)) in HEIGHTS.iter().enumerate() {
            let (Some(row), true) = (self.rows.get(k), self.shown.get(k).copied().unwrap_or(false)) else { continue };
            if *key == left {
                continue;
            }
            if row.from == 0 && row.offset == 0.0 {
                continue;
            }
            let from = word(froms(k), row.from);
            let mut height = json!({"from": from, "offset": row.offset});
            if from == "point" {
                match row.at {
                    Some(at) => height["at"] = json!(at),
                    // Not picked yet: no height of its own until it is.
                    None => continue,
                }
            }
            heights.insert((*key).into(), height);
        }
        (!heights.is_empty()).then_some(Value::Object(heights))
    }

    /// Whether a height is waiting for a point on the model: the form's own picking waits.
    pub(crate) fn picking(&self) -> bool {
        self.picking.is_some()
    }

    /// Whether the bottom is measured from something else than the operation's own, and so is
    /// where the cut goes down to whatever the operation says.
    pub(crate) fn replaces_bottom(&self) -> bool {
        let Some(k) = HEIGHTS.iter().position(|h| h.0 == "bottom") else { return false };
        let (Some(row), true) = (self.rows.get(k), self.shown.get(k).copied().unwrap_or(false)) else { return false };
        match word(froms(k), row.from) {
            "feature" => false,
            "point" => row.at.is_some(),
            _ => true,
        }
    }

    /// The bottom's Z where it is shown and from Z (the setup's zero); `None` where it is from anything else.
    pub(crate) fn bottom_z(&self) -> Option<f64> {
        let k = HEIGHTS.iter().position(|h| h.0 == "bottom")?;
        let row = self.rows.get(k).filter(|_| self.shown.get(k).copied().unwrap_or(false))?;
        (word(froms(k), row.from) == "z").then_some(row.offset)
    }

    /// The bottom's offset where it is shown and from the operation's own bottom; `None` where it is from anything else.
    pub(crate) fn own_bottom_offset(&self) -> Option<f64> {
        let k = HEIGHTS.iter().position(|h| h.0 == "bottom")?;
        let row = self.rows.get(k).filter(|_| self.shown.get(k).copied().unwrap_or(false))?;
        (word(froms(k), row.from) == "feature").then_some(row.offset)
    }

    /// Waits for no point any longer: another of the form's tabs was opened.
    pub(crate) fn let_go(&mut self) {
        self.picking = None;
    }

    /// Takes the point clicked on the model for the height waiting for one, if one was clicked
    /// since the last frame, and puts back what was picked for the form. Whether it took one.
    pub(crate) fn take_point(&mut self, app: &mut SolveApp, ctx: &egui::Context) -> bool {
        let Some((height, before)) = self.picking.take() else { return false };
        let before = before.unwrap_or_else(|| picking::picked_now(app));
        match picking::clicked_point(app, ctx, &before) {
            Some(point) => {
                if let Some(row) = self.rows.get_mut(height) {
                    // To the micron: a click is no more exact than that.
                    let micron = |v: f64| (v * 1e6).round() / 1e6;
                    row.at = Some([micron(point.x), micron(point.y), micron(point.z)]);
                }
                true
            }
            None => {
                self.picking = Some((height, Some(before)));
                false
            }
        }
    }

    /// The rows of a form's tab for them: where each height the operation takes is measured from,
    /// its offset, and for a point, the point and a button to pick it. With the operation's preview
    /// (`seen`), a side view of them over the stock and the part, and beside each offset what it
    /// comes to (decision 0063 of the CAM work).
    pub(crate) fn rows(&mut self, ui: &mut egui::Ui, units: &str, decimals: u8, seen: Option<&Seen>) {
        if let Some(seen) = seen {
            side_view(ui, seen, units, decimals);
        }
        // Set in, as the kit's nested rows are: which height each is of is seen at a glance.
        let offset = format!("  {}", tr("manufacture.height_offset"));
        for (k, ((key, label), help)) in HEIGHTS.iter().zip(HEIGHTS_HELP).enumerate() {
            if !self.shown.get(k).copied().unwrap_or(false) {
                continue;
            }
            let names = labels(froms(k));
            let Some(row) = self.rows.get_mut(k) else { continue };
            helped(ui, help, |ui| ui_kit::choice_row(ui, tr(*label), &format!("manufacture_height_{key}"), &mut row.from, &names));
            let comes_to =
                seen.and_then(|seen| seen.of_height(k)).map(|(key, z)| solidcraft_ui_text::format(key, &[("z", &format_length(z, units, decimals))]));
            helped(ui, "manufacture.help_height_offset", |ui| {
                ui_kit::row(ui, &offset, |ui| {
                    let field = ui_kit::length_field(ui, &mut row.offset, units, decimals);
                    if let Some(comes_to) = &comes_to {
                        ui.label(egui::RichText::new(comes_to).size(Tokens::get().font_label).color(Tokens::get().form_dim));
                    }
                    field
                })
            });
            if let Some(seen) = seen.filter(|seen| HEIGHTS.get(k).is_some_and(|h| h.0 == "bottom") && !seen.floors.is_empty()) {
                let floors = seen.floors.iter().map(|z| format_length(*z, units, decimals)).collect::<Vec<_>>().join(", ");
                ui_kit::value_row(ui, &format!("  {}", tr("manufacture.height_floors")), &floors);
            }
            if word(froms(k), row.from) != "point" {
                continue;
            }
            match (self.picking.as_ref().is_some_and(|(at, _)| *at == k), row.at) {
                (true, _) => {
                    ui_kit::text(ui, tr("manufacture.height_picking"), ui_kit::Text::Note("manufacture_height_picking"));
                }
                (false, at) => {
                    if let Some(at) = at {
                        let place = at.iter().map(|v| format_length(*v, units, decimals)).collect::<Vec<_>>().join(", ");
                        ui_kit::value_row(ui, tr("manufacture.height_point"), &place);
                    }
                    if ui_kit::icon_label_button(ui, tr("manufacture.height_pick"), "point", true, false).clicked() {
                        self.picking = Some((k, None));
                    }
                }
            }
        }
    }
}

/// Floors closer than this are one floor, mm.
const SAME_FLOOR: f64 = 1e-6;

/// What an operation's preview shows of its heights (decision 0063 of the CAM work), Z in the setup's
/// WCS: its clearance and retract, the highest and the lowest it cuts at, and the stock's and the
/// part's top and bottom.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Seen {
    pub clearance: f64,
    pub retract: f64,
    /// The highest Z of its cuts along (not its plunges, which start at the retract height), and the
    /// lowest of its cuts and plunges; `None` where it has none.
    pub highest_cut: Option<f64>,
    pub lowest_cut: Option<f64>,
    /// The floors it cuts down to, from the top down, where there are two or more: each pocket's lowest level (a pocket
    /// reports its levels pocket by pocket). Empty where there is one.
    pub floors: Vec<f64>,
    pub stock: (f64, f64),
    pub part: (f64, f64),
}

impl Seen {
    pub(crate) fn of(preview: &OperationPreview) -> Seen {
        let zs = |cuts: fn(&Drawn) -> bool| -> Vec<f64> {
            preview.pieces.iter().filter(|(drawn, ..)| cuts(drawn)).flat_map(|(_, a, b)| [a.z, b.z]).collect()
        };
        let highest_cut = zs(|d| matches!(d, Drawn::Cut)).into_iter().reduce(f64::max);
        let lowest_cut = zs(|d| !matches!(d, Drawn::Rapid)).into_iter().reduce(f64::min);
        let mut floors: Vec<f64> = preview.numbers["levels"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|levels| levels.as_array()?.iter().filter_map(serde_json::Value::as_f64).filter(|z| z.is_finite()).reduce(f64::min))
            .collect();
        floors.sort_by(|a, b| b.total_cmp(a));
        floors.dedup_by(|a, b| (*a - *b).abs() <= SAME_FLOOR);
        if floors.len() < 2 {
            floors.clear();
        }
        let p = &preview.placement;
        Seen {
            clearance: preview.travel[0],
            retract: preview.travel[1],
            highest_cut,
            lowest_cut,
            floors,
            stock: (p.stock.max.z, p.stock.min.z),
            part: (p.model.max.z, p.model.min.z),
        }
    }

    /// What height `k` of [`HEIGHTS`] comes to: its message, and the Z.
    fn of_height(&self, k: usize) -> Option<(&'static str, f64)> {
        match HEIGHTS.get(k)?.0 {
            "clearance" => Some(("manufacture.height_comes_to", self.clearance)),
            "retract" => Some(("manufacture.height_comes_to", self.retract)),
            "top" => self.highest_cut.map(|z| ("manufacture.height_highest_cut", z)),
            "bottom" => self.lowest_cut.map(|z| ("manufacture.height_lowest_cut", z)),
            _ => None,
        }
    }
}

/// The heights seen from the side, to scale up and down: the stock, the part in it, the clearance
/// (dashed) and retract lines, and the band the tool cuts in, in the warning colour where it goes
/// below the stock. Each line's Z is written at its right.
fn side_view(ui: &mut egui::Ui, seen: &Seen, units: &str, decimals: u8) {
    let t = Tokens::get();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), t.control_height * 4.5), egui::Sense::hover());
    solidcraft_ui_registry::publish_target("dialog:heights_side_view", rect);
    let painter = ui.painter_at(rect);
    let mut said: Vec<String> = Vec::new();
    let mut zs = vec![seen.clearance, seen.retract, seen.stock.0, seen.stock.1, seen.part.0, seen.part.1];
    zs.extend(seen.highest_cut.into_iter().chain(seen.lowest_cut));
    let (hi, lo) = zs.iter().fold((f64::MIN, f64::MAX), |(hi, lo), z| (hi.max(*z), lo.min(*z)));
    let span = (hi - lo).max(1e-6);
    let pad = t.space_8;
    let y = |z: f64| rect.top() + pad + ((hi - z) / span) as f32 * (rect.height() - 2.0 * pad);
    let (left, right) = (rect.left() + t.space_24, rect.left() + rect.width() * 0.58);
    let stock = egui::Rect::from_x_y_ranges(left..=right, y(seen.stock.0)..=y(seen.stock.1));
    painter.rect_filled(stock, 0.0, t.form_dim.gamma_multiply(0.25));
    let part = egui::Rect::from_x_y_ranges((left + t.space_16)..=(right - t.space_16), y(seen.part.0)..=y(seen.part.1));
    painter.rect_filled(part, 0.0, t.form_dim.gamma_multiply(0.6));
    let label_x = right + t.space_12;
    let font = egui::FontId::proportional(t.font_small);
    let line = |z: f64, dashed: bool, colour: egui::Color32, key: &str| {
        let at = y(z);
        if dashed {
            painter.extend(egui::Shape::dashed_line(&[egui::pos2(rect.left(), at), egui::pos2(right, at)], egui::Stroke::new(1.2, colour), 6.0, 4.0));
        } else {
            painter.line_segment([egui::pos2(rect.left(), at), egui::pos2(right, at)], egui::Stroke::new(1.2, colour));
        }
        let text = solidcraft_ui_text::format(key, &[("z", &format_length(z, units, decimals))]);
        painter.text(egui::pos2(label_x, at), egui::Align2::LEFT_CENTER, &text, font.clone(), colour);
        text
    };
    said.push(line(seen.clearance, true, t.form_primary, "manufacture.side_clearance"));
    said.push(line(seen.retract, false, t.form_primary, "manufacture.side_retract"));
    if let (Some(top), Some(bottom)) = (seen.highest_cut.or(seen.lowest_cut), seen.lowest_cut) {
        let below = bottom < seen.stock.1 - 1e-9;
        let colour = if below { t.warning } else { t.form_ink };
        let band = egui::Rect::from_x_y_ranges((rect.left() + t.space_4)..=(rect.left() + t.space_12), y(top)..=y(bottom));
        painter.rect_filled(band, 0.0, colour);
        said.push(line(bottom, false, colour, "manufacture.side_lowest_cut"));
    }
    // What it draws, in words, for a screen reader: its lines' names and heights.
    let said = said.join(", ");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
}

#[cfg(test)]
impl HeightsForm {
    /// Sets the height `key` to be from `from` with `offset`, as its rows would.
    pub(crate) fn set(&mut self, key: &str, from: &str, offset: f64) {
        let Some(k) = HEIGHTS.iter().position(|h| h.0 == key) else { return };
        if let (Some(row), Some(at)) = (self.rows.get_mut(k), froms(k).iter().position(|f| f.0 == from)) {
            (row.from, row.offset) = (at, offset);
        }
    }

    /// Presses the height `key`'s button to pick its point on the model.
    pub(crate) fn pick(&mut self, key: &str) {
        self.set(key, "point", 0.0);
        self.picking = HEIGHTS.iter().position(|h| h.0 == key).map(|k| (k, None));
    }
}
