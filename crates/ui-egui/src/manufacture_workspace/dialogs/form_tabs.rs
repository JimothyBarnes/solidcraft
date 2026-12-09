//! The tabs along the top of an operation's form, the rows of the open one in their groups, and
//! what stays in view under them all (decisions 0054 and 0065 of the CAM work).
//!
//! The tabs are in one order in every form. What matters whichever tab is open (warnings, notes,
//! the cutting time) is drawn by [`below`]: the open tab's rows scroll where they have too little
//! room, and what is below them does not.
use egui::{Rect, Stroke, pos2, vec2};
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

/// A form's tabs: an operation's ([`Tab`]) or New Setup's ([`SetupTab`]).
pub(crate) trait FormTab: Copy + PartialEq {
    /// Its name in its handle, `dialog:form_tab:<key>`.
    fn key(self) -> &'static str;
    /// Its name on the form.
    fn name(self) -> &'static str;
}

impl FormTab for Tab {
    fn key(self) -> &'static str {
        Tab::key(self)
    }

    fn name(self) -> &'static str {
        Tab::name(self)
    }
}

/// New Setup's tabs: what is machined and where its zero is, the stock, and the program's own settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SetupTab {
    #[default]
    Setup,
    Stock,
    Program,
}

impl FormTab for SetupTab {
    fn key(self) -> &'static str {
        match self {
            SetupTab::Setup => "setup",
            SetupTab::Stock => "stock",
            SetupTab::Program => "program",
        }
    }

    fn name(self) -> &'static str {
        tr(match self {
            SetupTab::Setup => "manufacture.tab_setup",
            SetupTab::Stock => "manufacture.tab_stock",
            SetupTab::Program => "manufacture.tab_program",
        })
    }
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
}

/// Where the height of what [`below`] drew last is kept, for [`page`] to leave room for it.
fn below_memory() -> egui::Id {
    egui::Id::unique("sc_manufacture_form_below")
}

/// How wide a form's number boxes are, in control heights: room for "100.00 in/min".
pub(super) const NUMBER_BOX: f32 = 3.5;

/// Every number box from here on one width, whatever it holds (a longer number still widens its own): set where a form's
/// rows begin, as the kit sets a number box's width.
pub(super) fn number_boxes(ui: &mut egui::Ui) {
    ui.spacing_mut().interact_size.x = Tokens::get().control_height * NUMBER_BOX;
}

/// The `tabs` of a form along its top, each with whether something in it needs a look, and under
/// them the `rows` of the open one (decision 0065 of the CAM work: the rows have the form's whole
/// width). A tab that is not among them is not opened: the first is.
pub(super) fn page<T: FormTab>(ui: &mut egui::Ui, open: &mut T, tabs: &[(T, bool)], rows: impl FnOnce(&mut egui::Ui, T)) {
    let t = Tokens::get();
    if !tabs.iter().any(|(tab, _)| tab == open)
        && let Some((first, _)) = tabs.first()
    {
        *open = *first;
    }
    let strip = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = t.space_4;
            for (tab, look) in tabs {
                if button(ui, *tab, *tab == *open, *look).clicked() {
                    *open = *tab;
                }
            }
        })
        .response
        .rect;
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
    t.secondary_hline(ui.painter(), line.x_range(), line.center().y, t.dialog_rule);
    // The rows take what the screen leaves beside the window's own header and buttons, the tabs and
    // what is below them.
    let below = ui.data(|d| d.get_temp::<f32>(below_memory())).unwrap_or(0.0);
    let screen = ui.ctx().content_rect().height() - t.form_header_height - t.form_footer_height - t.space_24 * 4.0 - strip.height();
    let least = t.control_height * 4.0;
    let room = (screen - below).max(least);
    let tab = *open;
    egui::ScrollArea::vertical()
        .id_salt(("manufacture_form_tab", tab.key()))
        .max_height(room)
        .min_scrolled_height(least)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = t.form_gap_y;
            number_boxes(ui);
            ui.add_space(t.space_4);
            rows(ui, tab);
        });
}

/// One tab: its name, underlined when it is open, and a dot after it where something in it needs a
/// look.
fn button<T: FormTab>(ui: &mut egui::Ui, tab: T, on: bool, look: bool) -> egui::Response {
    let t = Tokens::get();
    let name = tab.name();
    let ink = if on { t.form_primary } else { t.form_ink };
    let font = if on { crate::ui_kit::type_face::semibold(t.font_label) } else { egui::FontId::proportional(t.font_label) };
    let galley = ui.painter().layout_no_wrap(name.to_owned(), font, ink);
    let dot = if look { t.space_8 + t.space_4 } else { 0.0 };
    let size = vec2(galley.size().x + dot + t.space_12 * 2.0, t.control_height + t.space_8);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, t.control_radius, t.hover);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(rect, t.control_radius, Stroke::new(1.0, t.form_primary), egui::StrokeKind::Inside);
    }
    let at = pos2(rect.left() + t.space_12, rect.center().y - galley.size().y / 2.0);
    let text = Rect::from_min_size(at, galley.size());
    ui.painter().galley(at, galley, ink);
    if look {
        ui.painter().circle_filled(pos2(text.right() + t.space_8, text.top() + t.space_4), t.space_4, t.warning);
    }
    if on {
        let y = rect.bottom() - 1.0;
        ui.painter().line_segment([pos2(rect.left() + t.space_4, y), pos2(rect.right() - t.space_4, y)], Stroke::new(2.0, t.form_primary));
    }
    // Said in words too: a dot alone is nothing to a screen reader.
    let said = if look { solidcraft_ui_text::format("manufacture.tab_look", &[("tab", name)]) } else { name.to_owned() };
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), on, &said));
    solidcraft_ui_registry::publish_target(&format!("dialog:form_tab:{}", tab.key()), rect);
    response.backing_on_hover_text(said)
}

/// The heading of a group of a tab's rows (decision 0065 of the CAM work: "Speed and feed",
/// "Stepdown"), the message `heading`: smaller than a row's name, and dimmer.
pub(super) fn group(ui: &mut egui::Ui, heading: &str) {
    let t = Tokens::get();
    ui.add_space(t.space_4);
    ui.label(egui::RichText::new(tr(heading)).size(t.font_small).strong().color(t.form_dim));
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

/// The foot of a form, the same whichever tab is open (decision 0065 of the CAM work): one line with
/// how many warnings there are (a click shows them, and a click on one opens its tab) and `facts`
/// (each a name and its value: what the strategy worked out, the cutting time), then the warnings
/// when they are shown. They are shown until hidden, and at first where there is one.
pub(super) fn strip(ui: &mut egui::Ui, open: &mut Tab, warnings: &[Warning], facts: &[(&str, &str)], working: Option<std::time::Duration>) {
    let t = Tokens::get();
    let key = egui::Id::unique("sc_manufacture_form_strip_hidden");
    let hidden = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = t.space_12;
        if !warnings.is_empty() {
            let count = warnings.len().to_string();
            let words = solidcraft_ui_text::format("manufacture.strip_to_check", &[("count", &count)]);
            let shown = if hidden { tr("manufacture.strip_show") } else { tr("manufacture.strip_hide") };
            // The kit's warning line, which a click shows or hides the warnings with (as `to_do`'s lines open a tab).
            let said = format!("{words} · {shown}");
            let toggle = ui_kit::status_line(ui, &said, ui_kit::StatusTone::Warning).interact(egui::Sense::click());
            toggle.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &said));
            if toggle.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            solidcraft_ui_registry::publish_target("dialog:form_strip_warnings", toggle.rect);
            if toggle.clicked() {
                ui.data_mut(|d| d.insert_temp(key, !hidden));
            }
        }
        // Work running beside the window (decision 0070 of the CAM work), once it has taken long enough to be seen: how
        // long so far. The window is drawn again a tenth of a second on, to take its answer up when it comes.
        let seconds = working.filter(|took| *took >= super::SAY_WORKING).map(|took| format!("{} s", took.as_secs()));
        if working.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        let working = seconds.as_deref().map(|seconds| (tr("manufacture.working"), seconds));
        // Each its name, then its value: two words a screen reader says apart.
        for (name, value) in working.iter().chain(facts) {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = t.space_4;
                ui.label(egui::RichText::new(*name).size(t.font_label).color(t.form_dim));
                ui.label(egui::RichText::new(*value).size(t.font_label).color(t.form_ink));
            });
        }
    });
    if !hidden {
        to_check(ui, open, warnings);
    }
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
