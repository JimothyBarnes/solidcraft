//! What Manufacture draws in the viewport (UX.md §2): the active setup's stock box and work
//! origin on the model, and its operations' toolpaths. It reads the engine's view of the setup
//! (`solidcraft_engine::cmd::manufacture_view`), worked out once per change to the design and kept
//! until the next. It goes into the highlight scene, which is built again only when its key
//! changes. An open form adds what it would make (`super::dialogs::Shown`): New Setup its stock
//! and origin in place of the active setup's, an operation's form its toolpath, and Simulate the
//! stock as the operations leave it in place of the stock's box, with the tool where it is when
//! the stock is shown part of the way.
//!
//! Colours: Manufacture has no theme tokens of its own yet (one is a line in every theme file),
//! so it borrows tokens by meaning: the reference-geometry colours for the stock, the one X/Y/Z
//! set for the origin, the manipulator blue for cutting moves, the joint amber for rapids and the
//! proposed-geometry green for plunges. Each already has its colour-vision variants. The stock a
//! simulation leaves is the reference-geometry colour where it still stands above the part, the
//! figures' "ok" where it is cut to size and the interference colour where it is cut into. The
//! tool is the cutting moves' blue where it cuts, a body's own colour along its shank and a
//! body's edge colour for its holder.
use std::hash::{Hash, Hasher};

use solidcraft_engine::cmd::{Drawn, Placement, SetupView, Simulated, ToolAt, ToolShape, Warning, manufacture_view};
use solidcraft_theme::Tokens;

use super::dialogs::Shown;
use crate::SolveApp;
use crate::gpu::GpuScene;
use crate::viewport::c4;

/// The most toolpath pieces drawn; a longer program is drawn up to here.
const MAX_PIECES: usize = 2_000_000;
/// The origin triad's arms, as a share of the stock's longest side.
const TRIAD_SHARE: f64 = 0.2;
/// The most triangles the stock a simulation leaves is drawn with.
const MAX_STOCK_TRIANGLES: usize = 400_000;
/// How far above its heights the stock a simulation leaves is drawn, mm: where it is cut to size
/// it would otherwise lie in the model's own faces.
const STOCK_LIFT: f64 = 0.02;
/// How far from the part's height the stock still counts as cut to size, mm.
const TO_SIZE: f64 = 0.02;
/// How strongly a height's plane is filled, while an operation's Heights tab is open.
const PLANE_FILL: f32 = 0.12;
/// How big the mark of a finding clicked in Simulate is, pixels across.
const MARK_SIZE: f32 = 12.0;
/// How much fainter a toolpath is drawn while another is selected: its colours' alpha divided by this.
const FAINT: u8 = 4;
/// How many flat sides the tool is drawn with round its axis.
const TOOL_SIDES: usize = 32;

/// The active setup's view, kept until the design or the active setup changes.
#[derive(Default)]
pub(crate) struct Cache {
    key: Option<u64>,
    view: Option<Result<Option<SetupView>, String>>,
    /// The view being worked out beside the window (decision 0070 of the CAM work), and what for. The one before is
    /// drawn meanwhile.
    pending: Option<(u64, std::sync::mpsc::Receiver<Result<Option<SetupView>, String>>)>,
    /// A number that changes when the view does: the highlight scene is built again then.
    shown: u64,
}

/// What the view is worked out for: the open design, its revision and the active setup.
fn view_key(app: &SolveApp) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    app.session.uid.hash(&mut h);
    app.session.revision.hash(&mut h);
    app.manufacture_workspace.active_setup.hash(&mut h);
    h.finish()
}

/// Takes up the view being worked out, if it came within `wait` (`None`: however long it takes), when it is still
/// what `key` asks for; dropped when it is not.
fn take_answer(cache: &mut Cache, key: u64, wait: Option<std::time::Duration>) {
    let Some((asked, answer)) = cache.pending.take() else { return };
    let got = match wait {
        None => answer.recv().map_err(|_| std::sync::mpsc::RecvTimeoutError::Disconnected),
        Some(wait) => answer.recv_timeout(wait),
    };
    let view = match got {
        Ok(view) => view,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            cache.pending = Some((asked, answer));
            return;
        }
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err("the toolpaths' work stopped with no answer".to_string()),
    };
    if asked == key {
        (cache.key, cache.view, cache.shown) = (Some(key), Some(view), cache.shown.wrapping_add(1));
    }
}

/// Starts working the view out on a copy of the design, beside the window, and waits a moment for it.
fn start(app: &SolveApp, cache: &mut Cache, key: u64) {
    let (send, answer) = std::sync::mpsc::channel();
    let (copy, setup) = (app.session.scratch(), app.manufacture_workspace.active_setup.clone());
    let work = move || {
        let _ = send.send(manufacture_view(&copy, setup.as_deref()));
    };
    #[cfg(not(target_arch = "wasm32"))]
    if let Err(why) = std::thread::Builder::new().name("manufacture view".into()).spawn(work) {
        (cache.key, cache.view, cache.shown) =
            (Some(key), Some(Err(format!("the toolpaths could not be worked out: {why}"))), cache.shown.wrapping_add(1));
        return;
    }
    #[cfg(target_arch = "wasm32")]
    work();
    cache.pending = Some((key, answer));
    take_answer(cache, key, super::dialogs::wait_for_answer());
}

/// Each frame: takes the view up when it comes, and while it is being worked out has the window drawn again a tenth
/// of a second on.
pub(crate) fn tick(app: &SolveApp, ctx: &egui::Context) {
    let key = view_key(app);
    let mut cache = app.manufacture_workspace.scene.lock().unwrap_or_else(|e| e.into_inner());
    let before = cache.shown;
    take_answer(&mut cache, key, Some(std::time::Duration::ZERO));
    if cache.pending.is_some() {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    } else if cache.shown != before {
        ctx.request_repaint();
    }
}

/// What of Manufacture the highlight scene depends on, beyond the design's revision.
pub(crate) fn key(app: &SolveApp) -> u64 {
    if !super::active(app) {
        return 0;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    app.manufacture_workspace.active_setup.hash(&mut h);
    app.manufacture_workspace.hidden_toolpaths.hash(&mut h);
    app.manufacture_workspace.selected_operations.hash(&mut h);
    app.manufacture_workspace.scene.lock().map_or(0, |cache| cache.shown).hash(&mut h);
    form(app).map(|(key, _)| key).hash(&mut h);
    h.finish().max(1)
}

/// What the open form adds, with the number that changes when that does.
fn form(app: &SolveApp) -> Option<(u64, Shown<'_>)> {
    app.manufacture_workspace.dialog.as_ref().and_then(|dialog| dialog.shown())
}

/// Why the active setup can't be drawn, if it can't (no bodies to machine, a turned work
/// coordinate system): for the browser to say.
pub(crate) fn trouble(app: &SolveApp) -> Option<String> {
    with_view(app, |view| view.as_ref().err().cloned())
}

/// The active setup's view as it was last worked out (decision 0070 of the CAM work): worked out again beside the
/// window when the design or the active setup changed, the one before read meanwhile.
fn with_view<T>(app: &SolveApp, read: impl FnOnce(&Result<Option<SetupView>, String>) -> T) -> T {
    let key = view_key(app);
    let mut cache = app.manufacture_workspace.scene.lock().unwrap_or_else(|e| e.into_inner());
    take_answer(&mut cache, key, Some(std::time::Duration::ZERO));
    if cache.key != Some(key) && cache.pending.is_none() {
        start(app, &mut cache, key);
    }
    match &cache.view {
        Some(view) => read(view),
        None => read(&Ok(None)),
    }
}

/// Why an operation of the active setup has no toolpath, if it has none: for the browser to say.
pub(crate) fn operation_trouble(app: &SolveApp, id: &str) -> Option<String> {
    with_view(app, |view| match view {
        Ok(Some(view)) => view.operations.iter().find(|o| o.id == id).and_then(|o| o.pieces.as_ref().err().cloned()),
        _ => None,
    })
}

/// What to check of an operation of the active setup, as Post says it of it: for the browser to mark.
pub(crate) fn operation_warnings(app: &SolveApp, id: &str) -> Vec<Warning> {
    with_view(app, |view| match view {
        Ok(Some(view)) => view.operations.iter().find(|o| o.id == id).map(|o| o.warnings.clone()).unwrap_or_default(),
        _ => Vec::new(),
    })
}

/// Adds the active setup, and what an open form would make, to the highlight scene: nothing
/// outside Manufacture.
pub(crate) fn draw(app: &SolveApp, sc: &mut GpuScene) {
    if !super::active(app) {
        return;
    }
    let form = form(app).map(|(_, shown)| shown);
    if let Some(Shown::Setup(placement)) = form {
        placed(sc, placement, true);
        return;
    }
    // A simulation shows the stock as it is left, in place of the box it started as.
    let simulated = match form {
        Some(Shown::Stock(simulated, tool, mark)) => {
            stock_left(sc, simulated);
            if let Some(tool) = tool {
                tool_there(sc, &simulated.placement, tool);
            }
            // The finding clicked: a mark at its place, seen through the stock and the part too. A
            // line from the place to itself, which the line shader caps into a square the same size
            // at every zoom.
            if let Some(at) = mark {
                let t = Tokens::get();
                let (p, colour) = (&simulated.placement, sc.color(c4(t.interference)));
                let at = on_model(p, at.x, at.y, at.z);
                sc.line(at, at, colour, MARK_SIZE, false);
                sc.hidden_line(at, at, colour, MARK_SIZE);
            }
            Some(simulated)
        }
        _ => None,
    };
    // A turning setup's simulation: its bar drawn round as it is left (decision 0080 of the CAM work), in place of the stock.
    let turned = matches!(form, Some(Shown::Turned(_)));
    if let Some(Shown::Turned(sim)) = form {
        turned_bar(sc, sim);
    }
    let mut left = MAX_PIECES;
    // An operation its form is changing is drawn as the form would leave it, not as it is.
    let changing = app.manufacture_workspace.dialog.as_ref().and_then(|dialog| dialog.edited_operation());
    with_view(app, |view| {
        if let Ok(Some(view)) = view {
            placed(sc, &view.placement, simulated.is_none() && !turned);
            // The stock as it is left is the picture of the toolpaths: they are not drawn over it.
            for operation in view.operations.iter().filter(|operation| Some(operation.id.as_str()) != changing && simulated.is_none() && !turned) {
                // Its eye in the browser is off.
                if !super::toolpath_visible(app, &operation.id) {
                    continue;
                }
                // Faint where others are selected in the browser (decision 0067 of the CAM work).
                if let Ok(pieces) = &operation.pieces {
                    toolpath(sc, &view.placement, pieces, &mut left, !super::toolpath_lit(app, &operation.id));
                }
            }
        }
    });
    if let Some(Shown::Operation(preview)) = form {
        toolpath(sc, &preview.placement, &preview.pieces, &mut left, false);
        if super::dialogs::heights_open(app) {
            heights(sc, preview);
        }
    }
}

/// The heights an operation's form shows while its Heights tab is open (decision 0063 of the CAM work), as planes over its
/// stock: its clearance and retract in the rapids' colour, and the highest and the lowest it cuts in the cutting moves'
/// colour, the lowest in the interference colour where it goes below the stock.
fn heights(sc: &mut GpuScene, preview: &solidcraft_engine::cmd::OperationPreview) {
    let t = Tokens::get();
    let seen = super::dialogs::Seen::of(preview);
    let p = &preview.placement;
    let (lo, hi) = (p.stock.min, p.stock.max);
    let below = seen.lowest_cut.is_some_and(|z| z < seen.stock.1 - TO_SIZE);
    let levels = [
        Some((seen.clearance, t.joint_manipulator)),
        Some((seen.retract, t.joint_manipulator)),
        seen.highest_cut.map(|z| (z, t.manipulator)),
        seen.lowest_cut.map(|z| (z, if below { t.interference } else { t.manipulator })),
    ];
    for (z, colour) in levels.into_iter().flatten() {
        let corner = |i: usize| on_model(p, if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, z);
        let fill = sc.color(c4(colour.gamma_multiply(PLANE_FILL)));
        for i in [0, 1, 3, 0, 3, 2] {
            sc.guide_tri(corner(i), fill);
        }
        let edge = sc.color(c4(colour));
        for (a, b) in [(0, 1), (1, 3), (3, 2), (2, 0)] {
            sc.guide_line(corner(a), corner(b), edge, 1.2);
        }
    }
}

/// A lathe setup's bar (decision 0076 of the CAM work): a cylinder about the WCS Z axis through the middle of the stock's
/// box, as wide as it, translucent (with `sides`) and its two end circles and four lines along it drawn.
fn bar(sc: &mut GpuScene, p: &Placement, sides: bool, fill: crate::gpu::PaletteIndex, edge: crate::gpu::PaletteIndex) {
    let (lo, hi) = (p.stock.min, p.stock.max);
    let (cx, cy, r) = (0.5 * (lo.x + hi.x), 0.5 * (lo.y + hi.y), 0.5 * (hi.x - lo.x));
    let at = |k: usize, z: f64| {
        let a = std::f64::consts::TAU * k as f64 / BAR_SEGMENTS as f64;
        on_model(p, cx + r * a.cos(), cy + r * a.sin(), z)
    };
    for k in 0..BAR_SEGMENTS {
        let (a0, a1, b0, b1) = (at(k, lo.z), at(k + 1, lo.z), at(k, hi.z), at(k + 1, hi.z));
        if sides {
            for corner in [a0, a1, b1, a0, b1, b0] {
                sc.guide_tri(corner, fill);
            }
            for (z, (c0, c1)) in [(lo.z, (a1, a0)), (hi.z, (b0, b1))] {
                for corner in [on_model(p, cx, cy, z), c0, c1] {
                    sc.guide_tri(corner, fill);
                }
            }
        }
        sc.guide_line(a0, a1, edge, 1.2);
        sc.guide_line(b0, b1, edge, 1.2);
        if k % (BAR_SEGMENTS / 4) == 0 {
            sc.guide_line(a0, b0, edge, 1.2);
        }
    }
}

/// A turning simulation's bar as it is left (decision 0080 of the CAM work): its radius along the axis, swept round, drawn
/// over the model as the milling simulation's stock is, a hair outside it, each run coloured by what it is against the part:
/// cut into it, still standing above it, or cut to size. Runs of one radius and kind are drawn as one piece, the steps
/// between them as rings coloured as the stronger of the two, the bar's ends closed to the axis; a long bar of many radii is
/// drawn at a coarser step.
fn turned_bar(sc: &mut GpuScene, sim: &solidcraft_engine::cmd::TurnSimulated) {
    let t = Tokens::get();
    let (standing, to_size, cut_into) = (sc.color(c4(t.construction_geom)), sc.color(c4(t.figure_ok)), sc.color(c4(t.interference)));
    let edge = sc.color(c4(t.construction_geom));
    let stock = &sim.stock;
    // The bar's radius at a cell; none where its hole has opened it right out (decision 0083).
    let solid = |k: usize| {
        let r = stock.radius.get(k).copied().unwrap_or(0.0);
        if r <= stock.inner.get(k).copied().unwrap_or(0.0) + TO_SIZE { 0.0 } else { r }
    };
    let kind = |k: usize| {
        let r = solid(k);
        match sim.part.get(k).copied().flatten() {
            Some(part) if r < part - TO_SIZE => Left::CutInto,
            Some(part) if r > part + TO_SIZE => Left::Standing,
            Some(_) => Left::ToSize,
            None if r > TO_SIZE => Left::Standing,
            None => Left::Gone,
        }
    };
    let colour = |left: Left| match left {
        Left::CutInto => cut_into,
        Left::ToSize => to_size,
        Left::Standing | Left::Gone => standing,
    };
    // The runs (z from, z to, r, kind, the hole's radius at its first and its last cell), back first.
    let step = (stock.radius.len() / 4000).max(1);
    let hole = |k: usize| stock.inner.get(k).copied().unwrap_or(0.0);
    let mut runs: Vec<(f64, f64, f64, Left, f64, f64)> = Vec::new();
    let mut k = 0;
    while k < stock.radius.len() {
        let (r, left) = (solid(k), kind(k));
        let mut end = k + step;
        while end < stock.radius.len() && (solid(end) - r).abs() < 1e-3 && kind(end) == left {
            end += step;
        }
        let end = end.min(stock.radius.len());
        runs.push((stock.z_of(k) - 0.5 * stock.cell, stock.z_of(end) - 0.5 * stock.cell, r, left, hole(k), hole(end - 1)));
        k = end;
    }
    // A hair outside the bar, and its straight pieces outside the round they stand for.
    let out = |r: f64| if r > TO_SIZE { (r + TO_SIZE) / (std::f64::consts::PI / BAR_SEGMENTS as f64).cos() } else { 0.0 };
    // A hole's radius drawn a hair inside it; none where there is no hole.
    let inward = |h: f64| if h > TO_SIZE { h - TO_SIZE } else { 0.0 };
    let p = &sim.placement;
    let mut before: Option<(f64, Left, f64)> = None;
    for &(from, to, r, left, first_hole, last_hole) in &runs {
        let (was, was_left, was_hole) = before.unwrap_or((0.0, Left::Gone, 0.0));
        // The face between the run before (or the bar's back) and this one, as the stronger of the two: where one side has
        // nothing, it is a face of the other, down to that one's hole (the part's front face round a hole drilled in it).
        let (a, b) = match (was > 0.0, r > 0.0) {
            (true, false) => (out(was), inward(was_hole)),
            (false, true) => (inward(first_hole), out(r)),
            _ => (out(was), out(r)),
        };
        if (a - b).abs() > 1e-9 {
            revolved(sc, p, &[(from, a), (from, b)], colour(left.max(was_left)), edge);
        }
        if r > TO_SIZE {
            revolved(sc, p, &[(from, out(r)), (to, out(r))], colour(left), edge);
        }
        before = Some((r, left, last_hole));
    }
    // The bar's front face, to the axis or to its hole there.
    if let Some(&(_, to, r, left, _, last_hole)) = runs.last()
        && r > 0.0
    {
        revolved(sc, p, &[(to, out(r)), (to, inward(last_hole))], colour(left), edge);
    }
}

/// The surface swept by the outline `points` ((z, r) in the WCS, the axis its Z) about the axis: guide triangles `fill`
/// and, where it bends, circles `edge`.
fn revolved(sc: &mut GpuScene, p: &Placement, points: &[(f64, f64)], fill: crate::gpu::PaletteIndex, edge: crate::gpu::PaletteIndex) {
    let at = |k: usize, (z, r): (f64, f64)| {
        let a = std::f64::consts::TAU * k as f64 / BAR_SEGMENTS as f64;
        on_model(p, r * a.cos(), r * a.sin(), z)
    };
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a.1 <= 0.0 && b.1 <= 0.0 {
            continue;
        }
        for k in 0..BAR_SEGMENTS {
            for corner in [at(k, a), at(k + 1, a), at(k + 1, b), at(k, a), at(k + 1, b), at(k, b)] {
                sc.guide_tri(corner, fill);
            }
            if b.1 > 0.0 {
                sc.guide_line(at(k, b), at(k + 1, b), edge, 1.0);
            }
        }
    }
}

/// How many straight pieces a bar's circles are drawn in.
const BAR_SEGMENTS: usize = 48;

/// A WCS point in the model's coordinates.
fn on_model(p: &Placement, x: f64, y: f64, z: f64) -> [f32; 3] {
    let at = |o: f64, a: f64, b: f64, c: f64| (o + a * x + b * y + c * z) as f32;
    [
        at(p.origin.x, p.x_axis.x, p.y_axis.x, p.z_axis.x),
        at(p.origin.y, p.x_axis.y, p.y_axis.y, p.z_axis.y),
        at(p.origin.z, p.x_axis.z, p.y_axis.z, p.z_axis.z),
    ]
}

/// A setup's stock and work origin; the stock's box with its `sides`, or by its edges alone.
fn placed(sc: &mut GpuScene, p: &Placement, sides: bool) {
    let t = Tokens::get();
    // The stock: six translucent sides and twelve edges, reference geometry like a construction
    // plane (depth-tested, never cut by a section).
    let (lo, hi) = (p.stock.min, p.stock.max);
    let corner =
        |i: usize| on_model(p, if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z });
    let fill = sc.color(c4(t.construction_plane));
    let edge = sc.color(c4(t.construction_geom));
    if p.round {
        bar(sc, p, sides, fill, edge);
    } else {
        for side in [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]].into_iter().filter(|_| sides) {
            for i in [0, 1, 2, 0, 2, 3] {
                sc.guide_tri(corner(side[i]), fill);
            }
        }
        for (a, b) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
            sc.guide_line(corner(a), corner(b), edge, 1.2);
        }
    }
    // The work origin: X, Y and Z arms in the one set of axis colours, and thinner where the part
    // hides them (under a part turned over, decision 0064), so the origin is never lost.
    let size = p.stock.size();
    let arm = (TRIAD_SHARE * size.x.max(size.y).max(size.z)).max(1.0);
    for (to, colour) in [([arm, 0.0, 0.0], t.axis_x), ([0.0, arm, 0.0], t.axis_y), ([0.0, 0.0, arm], t.axis_z)] {
        let colour = sc.color(c4(colour));
        let (from, to) = (on_model(p, 0.0, 0.0, 0.0), on_model(p, to[0], to[1], to[2]));
        sc.guide_line(from, to, colour, 2.5);
        sc.hidden_line(from, to, colour, 1.5);
    }
}

/// What a cell of a simulated stock is, weakest first: where cells of two kinds meet, the picture
/// shows the stronger.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Left {
    /// No part there, and no stock left.
    Gone,
    ToSize,
    Standing,
    CutInto,
}

/// The stock a simulation left (decision 0015 of the CAM work), drawn over the model: a surface
/// through the cells' heights, a hair above them, each patch coloured by what its cells are: cut
/// into the part, still standing above it, or cut to size. Where the stock is below the model's
/// own face (cut into it, by mistake or as a chamfer on an edge the model leaves sharp means
/// to) the surface is drawn on that face: the cut itself is inside the model, where it could not
/// be seen. Where nothing is left and there is no part, nothing is drawn.
///
/// The surface is a patch wider than the cells all round: each of its corners stands as high as
/// the highest cell within a patch of it. A wall of the model lies somewhere between two cells,
/// and a surface that came down between those two would be partly behind the wall, where the
/// model's own face would show through it; this way it comes down on the open side of every
/// wall. A fine grid is drawn every few cells, each corner still standing for all the cells
/// round it. (A groove narrower than three patches is drawn closed.) At the stock's own sides
/// the surface goes down to the stock's bottom wherever stock still stands there.
fn stock_left(sc: &mut GpuScene, simulated: &Simulated) {
    let t = Tokens::get();
    let (stock, p) = (&simulated.stock, &simulated.placement);
    let (field, part, model) = (&stock.stock, stock.part(), stock.model());
    let (standing, to_size, cut_into) = (sc.color(c4(t.construction_geom)), sc.color(c4(t.figure_ok)), sc.color(c4(t.interference)));
    let patches = field.nx.saturating_sub(1) * field.ny.saturating_sub(1);
    let stride = ((2 * patches) as f64 / MAX_STOCK_TRIANGLES as f64).sqrt().ceil().max(1.0) as usize;
    // A cell: how high it is drawn (its stock's top, or the model's face where the stock is
    // below it), and what it is against the part as it is meant.
    let cell = |i: usize, j: usize| {
        let at = |heights: Option<&[f64]>| heights.and_then(|heights| heights.get(j * field.nx + i)).copied().unwrap_or(f64::NEG_INFINITY);
        let (meant, face) = (at(part), at(model));
        field.at(i, j).map(|height| {
            let left = if meant > stock.floor && height < meant - TO_SIZE {
                Left::CutInto
            } else if height > meant.max(stock.floor) + TO_SIZE {
                Left::Standing
            } else if meant > stock.floor {
                Left::ToSize
            } else {
                Left::Gone
            };
            (height.max(face), left)
        })
    };
    // A corner of the surface: as high as the highest cell within a patch of it, and what the
    // cells that high are.
    let corner = |i: usize, j: usize| {
        let round = move || {
            let rows = j.saturating_sub(stride)..=(j + stride).min(field.ny.saturating_sub(1));
            let columns = i.saturating_sub(stride)..=(i + stride).min(field.nx.saturating_sub(1));
            rows.flat_map(move |jj| columns.clone().filter_map(move |ii| cell(ii, jj)))
        };
        let top = round().map(|(top, _)| top).fold(stock.floor, f64::max);
        let left = round().filter(|(height, _)| *height >= top - TO_SIZE).map(|(_, left)| left).max().unwrap_or(Left::Gone);
        (field.centre(i, j), top, left)
    };
    // The corners: every few cells, and one more all round at the stock's own sides, down at its
    // bottom, so that stock still standing at a side shows that side.
    let along = |from: f64, cells: usize, side: f64, centre: &dyn Fn(usize) -> f64| {
        let within = (0..cells).step_by(stride).map(|k| (centre(k), Some(k)));
        std::iter::once((from, None)).chain(within).chain(std::iter::once((from + cells as f64 * side, None))).collect::<Vec<_>>()
    };
    let columns = along(field.x, field.nx, field.dx, &|i| field.centre(i, 0).x);
    let rows = along(field.y, field.ny, field.dy, &|j| field.centre(0, j).y);
    let row = |&(y, j): &(f64, Option<usize>)| {
        let at = |&(x, i): &(f64, Option<usize>)| match (i, j) {
            (Some(i), Some(j)) => corner(i, j),
            _ => (solidcraft_kernel::api::Vec2 { x, y }, stock.floor, Left::Gone),
        };
        columns.iter().map(at).collect::<Vec<_>>()
    };
    let mut near: Option<Vec<_>> = None;
    for far in rows.iter().map(row) {
        for (a, b) in near.iter().flat_map(|near| near.windows(2).zip(far.windows(2))) {
            let (&[a, b], &[d, c]) = (a, b) else { continue };
            // A patch is what its highest corners are: a wall belongs to what stands above it.
            let corners = [a, b, c, d];
            let top = corners.iter().map(|corner| corner.1).fold(f64::NEG_INFINITY, f64::max);
            let highest = corners.iter().filter(|corner| corner.1 >= top - TO_SIZE).map(|corner| corner.2).max();
            let strongest = corners.iter().map(|corner| corner.2).max();
            let colour = match if highest == Some(Left::Gone) { strongest } else { highest } {
                Some(Left::CutInto) => cut_into,
                Some(Left::Standing) => standing,
                Some(Left::ToSize) => to_size,
                Some(Left::Gone) | None => continue,
            };
            let [a, b, c, d] = corners.map(|(at, top, _)| on_model(p, at.x, at.y, top + STOCK_LIFT));
            for [u, v, w] in [[a, b, c], [a, c, d]] {
                let (e, f) = ([v[0] - u[0], v[1] - u[1], v[2] - u[2]], [w[0] - u[0], w[1] - u[1], w[2] - u[2]]);
                let n = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
                let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                let n = if length > 0.0 { [n[0] / length, n[1] / length, n[2] / length] } else { [0.0, 0.0, 1.0] };
                for vertex in [u, v, w] {
                    sc.tri(vertex, n, colour);
                }
            }
        }
        near = Some(far);
    }
}

/// The tool where a simulation shown part of the way has it (decision 0023 of the CAM work):
/// its shape as the simulation cuts and checks with it ([`ToolShape`]), turned about its axis in
/// [`TOOL_SIDES`] flat sides, closed at its top. What cuts and the shank are solid; the holder,
/// which is wide and close above the cut, is see-through like the stock's box, with its rings
/// drawn as lines.
fn tool_there(sc: &mut GpuScene, p: &Placement, tool: &ToolAt) {
    let t = Tokens::get();
    let shape = ToolShape::of(&tool.tool);
    let (cutting, shank) = (sc.color(c4(t.manipulator)), sc.color(c4(t.body)));
    let (holder, holder_edge) = (sc.color(c4(t.construction_plane)), sc.color(c4(t.construction_geom)));
    let mut parts = vec![(shape.cutting, cutting, true), (shape.shank, shank, true), (shape.holder, holder, false)];
    parts.retain(|(outline, ..)| outline.len() > 1);
    // Closed at its top: from the last ring in to the axis.
    if let Some((outline, ..)) = parts.last_mut()
        && let Some(&[_, top]) = outline.last()
    {
        outline.push([0.0, top]);
    }
    let ring = |out: f64, above: f64, side: usize| {
        let turned = std::f64::consts::TAU * side as f64 / TOOL_SIDES as f64;
        on_model(p, tool.at.x + out * turned.cos(), tool.at.y + out * turned.sin(), tool.at.z + above)
    };
    for (outline, colour, solid) in &parts {
        for (&[out0, above0], &[out1, above1]) in outline.iter().zip(outline.iter().skip(1)) {
            for side in 0..TOOL_SIDES {
                // One flat piece between two rings, facing out: its corners counter-clockwise
                // seen from outside the tool.
                let corners = [ring(out0, above0, side), ring(out0, above0, side + 1), ring(out1, above1, side + 1), ring(out1, above1, side)];
                for [u, v, w] in [[corners[0], corners[1], corners[2]], [corners[0], corners[2], corners[3]]] {
                    let (e, f) = ([v[0] - u[0], v[1] - u[1], v[2] - u[2]], [w[0] - u[0], w[1] - u[1], w[2] - u[2]]);
                    let n = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
                    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                    // A piece that comes to a point at the axis is one triangle, not two.
                    if length > 0.0 {
                        let n = [n[0] / length, n[1] / length, n[2] / length];
                        for vertex in [u, v, w] {
                            if *solid {
                                sc.tri(vertex, n, *colour);
                            } else {
                                sc.guide_tri(vertex, *colour);
                            }
                        }
                    }
                }
                // What is see-through shows its shape by its rings.
                if !*solid && out0 > 0.0 {
                    sc.guide_line(corners[0], corners[1], holder_edge, 1.2);
                }
            }
        }
    }
}

/// A toolpath's pieces, up to `left` of them: rapids thin, cuts heavier; where the model hides a
/// piece it shows faintly. A `faint` one (another is selected) is thin, at a quarter of its colours'
/// strength, and not drawn where the model hides it.
fn toolpath(
    sc: &mut GpuScene,
    p: &Placement,
    pieces: &[(Drawn, solidcraft_kernel::api::Vec3, solidcraft_kernel::api::Vec3)],
    left: &mut usize,
    faint: bool,
) {
    let t = Tokens::get();
    let mut colour = |c: egui::Color32| {
        let [r, g, b, a] = c4(c);
        sc.color([r, g, b, if faint { a / FAINT } else { a }])
    };
    let (cut, rapid, plunge) = (colour(t.manipulator), colour(t.joint_manipulator), colour(t.preview_sketch));
    let take = pieces.len().min(*left);
    *left -= take;
    sc.reserve_lines(take, if faint { 0 } else { take });
    for (kind, a, b) in pieces.iter().take(take) {
        let (colour, width) = match kind {
            Drawn::Rapid => (rapid, 1.0),
            Drawn::Cut => (cut, 1.8),
            Drawn::Plunge => (plunge, 1.8),
        };
        let width = if faint { 1.0 } else { width };
        let (a, b) = (on_model(p, a.x, a.y, a.z), on_model(p, b.x, b.y, b.z));
        sc.line(a, b, colour, width, false);
        if !faint {
            sc.hidden_line(a, b, colour, 1.0);
        }
    }
}

/// How many triangles the tool is drawn with where a simulation shown part of the way has it,
/// solid ones and see-through ones, for tests: none when no tool is shown.
#[cfg(test)]
pub(crate) fn tool_triangles(app: &SolveApp) -> (usize, usize) {
    let mut sc = GpuScene::default();
    if let Some(Shown::Stock(simulated, Some(tool), _)) = form(app).map(|(_, shown)| shown) {
        tool_there(&mut sc, &simulated.placement, tool);
    }
    (sc.tris.len() / crate::gpu::TRI_SIZE / 3, sc.guide_trans.len() / crate::gpu::TRI_SIZE / 3)
}

/// How many triangles the stock a simulation left is drawn with, for tests.
#[cfg(test)]
pub(crate) fn stock_triangles(app: &SolveApp) -> usize {
    stock_surface(app).len()
}

/// The triangles the stock a simulation left is drawn with, in the model's coordinates, for
/// tests.
#[cfg(test)]
pub(crate) fn stock_surface(app: &SolveApp) -> Vec<[[f32; 3]; 3]> {
    let mut sc = GpuScene::default();
    draw(app, &mut sc);
    let vertex = |bytes: &[u8; crate::gpu::TRI_SIZE]| {
        let at = |k: usize| bytes.get(4 * k..4 * k + 4).and_then(|b| b.try_into().ok()).map_or(f32::NAN, f32::from_le_bytes);
        [at(0), at(1), at(2)]
    };
    let vertices: Vec<[f32; 3]> = sc.tris.as_chunks::<{ crate::gpu::TRI_SIZE }>().0.iter().map(vertex).collect();
    vertices.as_chunks::<3>().0.to_vec()
}

/// How many lines the scene draws where the model hides them, for tests: a toolpath drawn faint
/// has none (decision 0067 of the CAM work).
#[cfg(test)]
pub(crate) fn hidden_lines(app: &SolveApp) -> usize {
    let mut sc = GpuScene::default();
    draw(app, &mut sc);
    sc.hidden.len() / crate::gpu::LINE_SIZE
}

/// How much of a setup the scene holds, for tests: translucent triangles, reference lines and
/// toolpath lines.
#[cfg(test)]
pub(crate) fn counts(app: &SolveApp) -> (usize, usize, usize) {
    let mut sc = GpuScene::default();
    draw(app, &mut sc);
    (sc.guide_trans.len() / crate::gpu::TRI_SIZE / 3, sc.guide_lines.len() / crate::gpu::LINE_SIZE, sc.lines.len() / crate::gpu::LINE_SIZE)
}
