//! The tabs down the left side of an operation's form, the rows of the open one, and what stays
//! in view under them all (decision 0054 of the CAM work).
//!
//! The tabs are in one order in every form. What matters whichever tab is open (warnings, notes,
//! the cutting time) is drawn by [`below`]: the open tab's rows scroll where they have too little
//! room, and what is below them does not.
use egui::{Color32, Painter, Rect, Stroke, pos2, vec2};
use solidcraft_engine::cmd::{About, Warning};
use solidcraft_theme::Tokens;
use solidcraft_ui_text::tr;

use crate::ui_kit::{self, BackingTooltipExt as _};

/// How wide a form with tabs is, in the kit's cards: its rows are as wide as a form's without.
pub(super) const FORM_CARDS: f32 = 1.85;

/// A tab of an operation's form, in the order the tabs are always in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tab {
    #[default]
    Tool,
    Geometry,
    Heights,
    Passes,
    Linking,
}

impl Tab {
    /// Its name in its handle, `dialog:form_tab:<key>`.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Tab::Tool => "tool",
            Tab::Geometry => "geometry",
            Tab::Heights => "heights",
            Tab::Passes => "passes",
            Tab::Linking => "linking",
        }
    }

    pub(crate) fn name(self) -> &'static str {
        tr(match self {
            Tab::Tool => "manufacture.tab_tool",
            Tab::Geometry => "manufacture.tab_geometry",
            Tab::Heights => "manufacture.tab_heights",
            Tab::Passes => "manufacture.tab_passes",
            Tab::Linking => "manufacture.tab_linking",
        })
    }

    /// The lines of its symbol, in a square of one by one, y down.
    fn lines(self) -> Vec<Vec<[f32; 2]>> {
        match self {
            // An end mill: its shank, its body and two flutes.
            Tab::Tool => vec![
                vec![[0.36, 0.42], [0.36, 0.0], [0.64, 0.0], [0.64, 0.42]],
                vec![[0.26, 0.42], [0.74, 0.42], [0.74, 1.0], [0.26, 1.0], [0.26, 0.42]],
                vec![[0.26, 0.74], [0.74, 0.5]],
                vec![[0.26, 1.0], [0.74, 0.76]],
            ],
            // The outline of a part with a step in it.
            Tab::Geometry => vec![vec![[0.06, 0.94], [0.06, 0.1], [0.56, 0.1], [0.56, 0.5], [0.94, 0.5], [0.94, 0.94], [0.06, 0.94]]],
            // Three levels, and an arrow from the lowest to the highest.
            Tab::Heights => vec![
                vec![[0.0, 0.06], [0.56, 0.06]],
                vec![[0.0, 0.5], [0.56, 0.5]],
                vec![[0.0, 0.94], [0.56, 0.94]],
                vec![[0.82, 0.94], [0.82, 0.06]],
                vec![[0.66, 0.24], [0.82, 0.06], [0.98, 0.24]],
            ],
            // Passes to and fro.
            Tab::Passes => vec![vec![[0.04, 0.1], [0.96, 0.1], [0.96, 0.5], [0.04, 0.5], [0.04, 0.9], [0.96, 0.9]]],
            // Along, and off by an arc.
            Tab::Linking => {
                let arc = (0..=8).map(|k| {
                    let angle = std::f32::consts::FRAC_PI_2 * (1.0 - k as f32 / 8.0);
                    [0.5 + 0.4 * angle.cos(), 0.5 + 0.4 * angle.sin()]
                });
                vec![[[0.04, 0.9]].into_iter().chain(arc).chain([[0.9, 0.08]]).collect()]
            }
        }
    }

    fn paint(self, painter: &Painter, at: Rect, ink: Color32) {
        for line in self.lines() {
            let points = line.into_iter().map(|[x, y]| pos2(at.left() + x * at.width(), at.top() + y * at.height())).collect();
            painter.add(egui::Shape::line(points, Stroke::new(1.5, ink)));
        }
    }
}

/// Where the height of what [`below`] drew last is kept, for [`page`] to leave room for it.
fn below_memory() -> egui::Id {
    egui::Id::unique("sc_manufacture_form_below")
}

/// The `tabs` of a form, each with whether something in it needs a look, and beside them the
/// `rows` of the open one. A tab that is not among them is not opened: the first is.
pub(super) fn page(ui: &mut egui::Ui, open: &mut Tab, tabs: &[(Tab, bool)], rows: impl FnOnce(&mut egui::Ui, Tab)) {
    let t = Tokens::get();
    if !tabs.iter().any(|(tab, _)| tab == open) {
        *open = tabs.first().map_or(Tab::Tool, |(tab, _)| *tab);
    }
    let font = egui::FontId::proportional(t.font_small);
    let widest =
        tabs.iter().map(|(tab, _)| ui.painter().layout_no_wrap(tab.name().to_owned(), font.clone(), t.form_ink).size().x).fold(0.0_f32, f32::max);
    let size = vec2((widest + t.space_8 * 2.0).clamp(t.control_height * 2.0, t.control_height * 3.5), t.control_height + t.space_24);
    let column = size.y * tabs.len() as f32;
    // The rows take what the screen leaves beside the window's own header and buttons and what is
    // below them, and at least as much as the tabs.
    let below = ui.data(|d| d.get_temp::<f32>(below_memory())).unwrap_or(0.0);
    let screen = ui.ctx().content_rect().height() - t.form_header_height - t.form_footer_height - t.space_24 * 4.0;
    let room = (screen - below).max(column);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = t.space_12;
        ui.allocate_ui_with_layout(vec2(size.x, column), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (tab, look) in tabs {
                if button(ui, size, *tab, *tab == *open, *look).clicked() {
                    *open = *tab;
                }
            }
        });
        let tab = *open;
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(column);
            egui::ScrollArea::vertical()
                .id_salt(("manufacture_form_tab", tab.key()))
                .max_height(room)
                .min_scrolled_height(column)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = t.form_gap_y;
                    rows(ui, tab);
                });
        });
    });
}

/// One tab: its symbol, its name under it, and a dot where something in it needs a look.
fn button(ui: &mut egui::Ui, size: egui::Vec2, tab: Tab, on: bool, look: bool) -> egui::Response {
    let t = Tokens::get();
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let name = tab.name();
    if on || response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, t.control_radius, if on { t.selected_bg } else { t.hover });
    }
    if response.has_focus() {
        ui.painter().rect_stroke(rect, t.control_radius, Stroke::new(1.0, t.form_primary), egui::StrokeKind::Inside);
    }
    let ink = if on { t.form_primary } else { t.form_ink };
    let symbol = Rect::from_center_size(pos2(rect.center().x, rect.top() + t.space_8 + t.space_10), vec2(t.space_16, t.space_16));
    tab.paint(ui.painter(), symbol, ink);
    if look {
        ui.painter().circle_filled(symbol.right_top() + vec2(t.space_6, 0.0), t.space_4, t.warning);
    }
    let mut job = egui::text::LayoutJob::simple_singleline(name.to_owned(), egui::FontId::proportional(t.font_small), ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width((rect.width() - t.space_4).max(0.0));
    let galley = ui.painter().layout_job(job);
    let at = pos2(rect.center().x - galley.size().x / 2.0, rect.bottom() - t.space_6 - galley.size().y);
    ui.painter().galley(at, galley, ink);
    // Said in words too: a dot alone is nothing to a screen reader.
    let said = if look { solidcraft_ui_text::format("manufacture.tab_look", &[("tab", name)]) } else { name.to_owned() };
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), on, &said));
    solidcraft_ui_registry::publish_target(&format!("dialog:form_tab:{}", tab.key()), rect);
    response.backing_on_hover_text(said)
}

/// What stays in view under the tabs and their rows, whichever tab is open.
pub(super) fn below(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let t = Tokens::get();
    let drawn = ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = t.form_gap_y;
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), t.space_8), egui::Sense::hover());
        t.secondary_hline(ui.painter(), line.x_range(), line.center().y, t.dialog_rule);
        add(ui);
    });
    solidcraft_ui_registry::publish_rect("dialog:form_below", drawn.response.rect);
    let height = drawn.response.rect.height();
    let before = ui.data(|d| d.get_temp::<f32>(below_memory()));
    if before.is_none_or(|before| (before - height).abs() > 0.5) {
        ui.data_mut(|d| d.insert_temp(below_memory(), height));
        ui.ctx().request_repaint();
    }
}

/// Something to put right in `tab`, said below the rows: a click on it opens the tab.
pub(super) fn to_do(ui: &mut egui::Ui, open: &mut Tab, tab: Tab, what: &str) {
    let said = ui_kit::status_line(ui, what, ui_kit::StatusTone::Warning).interact(egui::Sense::click());
    said.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), what));
    if said.has_focus() {
        ui.painter().rect_stroke(said.rect, Tokens::get().radius_sm, Stroke::new(1.0, Tokens::get().form_primary), egui::StrokeKind::Outside);
    }
    if said.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if said.clicked() {
        *open = tab;
    }
}

/// The tab with what a warning is about.
fn tab_of(warning: &Warning) -> Tab {
    match warning.about {
        About::Tool => Tab::Tool,
        About::Setup | About::Holding => Tab::Geometry,
        About::Passes => Tab::Passes,
        About::Depth => Tab::Heights,
    }
}

/// Whether one of `warnings` is about something on `tab`.
pub(super) fn warned(warnings: &[Warning], tab: Tab) -> bool {
    warnings.iter().any(|warning| tab_of(warning) == tab)
}

/// What the engine warns of, below the rows: a click on a warning opens its tab.
pub(super) fn to_check(ui: &mut egui::Ui, open: &mut Tab, warnings: &[Warning]) {
    for warning in warnings {
        to_do(ui, open, tab_of(warning), &super::worded(ui, warning));
    }
}

/// A row (`add` draws it and gives back its box) with its help, the message `help`: shown over its
/// name and over its box.
pub(super) fn helped(ui: &mut egui::Ui, help: &str, add: impl FnOnce(&mut egui::Ui) -> egui::Response) -> egui::Response {
    let help = tr(help);
    ui_kit::with_row_label_tooltip(ui, help, add).backing_on_hover_text(help)
}

/// [`helped`] for a row named by the message `label` whose box `add` gives back something else
/// than its response.
pub(super) fn helped_row<R>(ui: &mut egui::Ui, label: &'static str, help: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    helped_named(ui, tr(label), help, add)
}

/// [`helped_row`] for a row whose name is `name` as it is.
pub(super) fn helped_named<R>(ui: &mut egui::Ui, name: &str, help: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let help = tr(help);
    ui_kit::with_row_label_tooltip(ui, help, |ui| {
        ui_kit::row(ui, name, |ui| {
            let given = add(ui);
            // Senses no click or drag, so the box below it still takes both.
            ui.interact(ui.min_rect(), ui.scope_id().with("manufacture_help"), egui::Sense::hover()).backing_on_hover_text(help);
            given
        })
    })
}

/// What a row or a form does, in words, as large as the rows' names.
pub(super) fn said(ui: &mut egui::Ui, what: &str) {
    ui_kit::status_line(ui, what, ui_kit::StatusTone::Dim);
}
