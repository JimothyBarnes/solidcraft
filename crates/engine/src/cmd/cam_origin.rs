//! A setup's work origin selected on the model or on a sketch, and the one place where a setup is
//! put on the model ([`place`]), so that every form, toolpath, simulation, setup sheet and program
//! has the same zero (decision 0048 of the CAM work).
//!
//! What was selected is kept by its name (a corner, an edge) or its ids (a sketch's point), with
//! where it was then, and found again as the model changes. It is found strictly, for a wrong
//! zero moves every cut: where it is gone, or could be one of several, there is an error and
//! never the nearest one. (The references construction geometry keeps fall back to the nearest
//! corner, and a construction point made from one goes there too, so neither is used here.)
use serde::{Deserialize, Serialize};
use serde_json::Value;
use solidcraft_cam::{Bounds, Placement, Setup, WcsOrigin, measure};
use solidcraft_doc::{ModelBody, ModelState, construct, naming};
use solidcraft_kernel as kernel;
use solidcraft_kernel::api::Vec3;
use solidcraft_kernel::api::record::brep::Curve;

use super::manufacture::model_box;
use crate::{Result, Sel, Session, params::bad};

/// How near a corner or an edge of the model a point given for it has to be, mm.
const REACH: f64 = 1e-2;
/// How far from its edge the point of an edge clicked may be, mm: it is on the edge as the screen
/// draws it. Which edge it is comes with it, so this only tells one that has changed since.
const DRAWN_REACH: f64 = 2.0;
/// Two things this much nearer or further than each other are as near, mm.
const AS_NEAR: f64 = 1e-6;

type Found<T> = std::result::Result<T, String>;

/// What an origin was selected on, as its reference keeps it (JSON): where it was then is in
/// model coordinates, mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "on", rename_all = "snake_case", deny_unknown_fields)]
enum Link {
    /// A corner of a body, by its name, and where it was.
    Corner { body: String, name: String, was: [f64; 3] },
    /// The center of a round edge of a body, by the edge's name, and a point that was on it.
    Center { body: String, edge: String, was: [f64; 3] },
    /// The middle of a straight edge of a body, the same way.
    Middle { body: String, edge: String, was: [f64; 3] },
    /// A point of a sketch, by the sketch's feature and the point's id.
    Sketch { sketch: u64, point: String },
}

/// What kind of point a work origin was selected at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OriginKind {
    Corner,
    /// The center of a round edge.
    Center,
    /// The middle of a straight edge.
    Middle,
    SketchPoint,
}

/// A work origin selected on the model or on a sketch.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectedOrigin {
    /// What a setup keeps for it: the `reference` of its `model_point` origin.
    pub reference: String,
    pub kind: OriginKind,
    /// The name of the body or the sketch it is on.
    pub of: String,
}

/// A point found again: where it is, how sure that is, and whether it is where it was.
struct Hit {
    point: Vec3,
    /// Found by exact history, and not one of several alike.
    exact: bool,
    /// One of several alike, told apart only by where they lie.
    alike: bool,
    still_there: bool,
}

/// A setup on the model.
pub(super) struct Placed {
    pub placement: Placement,
    /// The bodies it machines, by name, and their box in model coordinates.
    pub bodies: Vec<String>,
    pub model: Bounds,
    /// What to check about how its work origin was found.
    pub note: Option<String>,
}

/// Puts `setup` on the model: the only place that does, for it finds the work origin.
pub(super) fn place(s: &Session, cmd: &str, setup: &Setup) -> Result<Placed> {
    let (model, bodies) = model_box(s, cmd, setup)?;
    let (origin, note) = match &setup.wcs.origin {
        WcsOrigin::ModelPoint { reference } => {
            let (point, note) = find(s, reference).map_err(|why| bad(cmd, format!("the work origin of setup {}: {why}", setup.id)))?;
            (Some(point), note)
        }
        WcsOrigin::StockBox { .. } | WcsOrigin::ModelBox { .. } | WcsOrigin::Explicit { .. } => (None, None),
    };
    let placement = setup.place_at(model, origin).map_err(|e| bad(cmd, e.to_string()))?;
    Ok(Placed { placement, bodies, model, note })
}

/// `params` of `cam.setup.create` or `cam.setup.edit` with a work origin given by what it is
/// selected on (`{"kind": "select", ...}`, see [`manufacture_select_origin`]) as a setup keeps it.
pub(super) fn with_origin(s: &Session, cmd: &str, params: &Value) -> Result<Value> {
    let mut params = params.clone();
    let Some(origin) = params.get_mut("wcs").and_then(|wcs| wcs.get_mut("origin")) else { return Ok(params) };
    match origin.get("kind").and_then(Value::as_str) {
        Some("select") => {
            let mut on = origin.clone();
            if let Some(fields) = on.as_object_mut() {
                fields.remove("kind");
            }
            let selected = manufacture_select_origin(s, &on).map_err(|why| bad(cmd, format!("wcs.origin: {why}")))?;
            *origin = serde_json::json!({"kind": "model_point", "reference": selected.reference});
        }
        // One kept before, given again: it has to be found.
        Some("model_point") => {
            let reference = origin.get("reference").and_then(Value::as_str).unwrap_or_default();
            find(s, reference).map_err(|why| bad(cmd, format!("wcs.origin: {why}")))?;
        }
        _ => {}
    }
    Ok(params)
}

/// What a work origin can be selected on, by a point in model coordinates (mm) or a sketch's ids.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct On {
    #[serde(default)]
    corner: Option<[f64; 3]>,
    #[serde(default)]
    edge: Option<[f64; 3]>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    sketch: Option<u64>,
    #[serde(default)]
    point: Option<String>,
}

/// The work origin selected on `on`: `{"corner": [x, y, z]}` a corner of the model, `{"edge": [x,
/// y, z]}` a point on one of its edges (a round edge's center, a straight one's middle), both
/// in model coordinates (mm) and with `"body"` where bodies touch, or `{"sketch": id, "point": id}`
/// a sketch's point. Refused, with why, where that is nothing the origin could follow. It reads
/// the design and changes nothing.
pub fn manufacture_select_origin(s: &Session, on: &Value) -> Found<SelectedOrigin> {
    let on: On = serde_json::from_value(on.clone()).map_err(|e| e.to_string())?;
    let st = s.world_state().map_err(|e| e.to_string())?;
    let link = match on {
        On { corner: Some(at), edge: None, body, sketch: None, point: None } => corner_at(&st, at, body.as_deref())?,
        On { corner: None, edge: Some(at), body, sketch: None, point: None } => edge_at(&st, at, body.as_deref())?,
        On { corner: None, edge: None, body: None, sketch: Some(sketch), point: Some(point) } => Link::Sketch { sketch, point },
        _ => return Err("select one thing: a corner, an edge, or a sketch and its point".into()),
    };
    checked(s, &st, &link)
}

/// The work origin selected by clicking `picked` in the viewport: a corner, an edge (the very one
/// clicked: the point that comes with it is only near it) or a sketch's point, as
/// [`manufacture_select_origin`] takes them. It reads the design and changes nothing.
pub fn manufacture_click_origin(s: &Session, picked: &Sel) -> Found<SelectedOrigin> {
    let st = s.world_state().map_err(|e| e.to_string())?;
    let link = match picked {
        Sel::Vertex { body, point } if !body.is_empty() => corner_at(&st, [point.x, point.y, point.z], Some(body))?,
        Sel::Edge { body, index, point } => {
            let solids = solids(&st, Some(body))?;
            let b = solids.first().ok_or_else(|| format!("there is no body '{body}'"))?;
            match kernel::edge_distance(&b.body, *index, *point).map_err(|e| e.to_string())? {
                Some(far) if far <= DRAWN_REACH => edge_link(b, *index)?,
                _ => return Err("the model has changed since that click: click again".into()),
            }
        }
        Sel::ExternalSketchPoint { sketch, id } => Link::Sketch { sketch: *sketch, point: id.clone() },
        _ => return Err("click a corner, an edge or a sketch point".into()),
    };
    checked(s, &st, &link)
}

/// The work offset's Z a click on the model gives (decision 0064 of the CAM work): straight out of the
/// flat face clicked, its outward unit normal in model coordinates. A face that isn't flat, or a
/// click on anything but a face, is refused with the reason. It reads the design and changes nothing.
pub fn manufacture_face_z(s: &Session, picked: &Sel) -> Found<[f64; 3]> {
    let Sel::Face { body, index, .. } = picked else { return Err("click a flat face of the part".into()) };
    let st = s.world_state().map_err(|e| e.to_string())?;
    let solids = solids(&st, Some(body))?;
    let b = solids.first().ok_or_else(|| format!("there is no body '{body}'"))?;
    match kernel::face_surface(&b.body, *index) {
        Some(kernel::FaceSurface::Plane { normal, .. }) => Ok([normal.x, normal.y, normal.z]),
        Some(_) => Err("that face is not flat: click a flat face, and Z comes straight out of it".into()),
        None => Err("the model has changed since that click: click again".into()),
    }
}

/// The work offset's X a click on the model gives (decision 0064 of the CAM work): along the straight
/// edge clicked, its unit direction in model coordinates (either way along it; the form chooses). An
/// edge that isn't straight, or a click on anything but an edge, is refused with the reason. It reads
/// the design and changes nothing.
pub fn manufacture_edge_x(s: &Session, picked: &Sel) -> Found<[f64; 3]> {
    let Sel::Edge { body, index, .. } = picked else { return Err("click a straight edge of the part".into()) };
    let st = s.world_state().map_err(|e| e.to_string())?;
    let solids = solids(&st, Some(body))?;
    let b = solids.first().ok_or_else(|| format!("there is no body '{body}'"))?;
    let Some(curve) = b.body.edge_curve(*index) else { return Err("the model has changed since that click: click again".into()) };
    if curve.kind() != kernel::EdgeCurveKind::Line {
        return Err("that edge is not straight: click a straight edge, and X runs along it".into());
    }
    let [from, to] = curve.interval();
    match curve.tangent(0.5 * (from + to)) {
        Some(along) if along.x.is_finite() && along.y.is_finite() && along.z.is_finite() => Ok([along.x, along.y, along.z]),
        _ => Err("that edge has no direction to take: click another".into()),
    }
}

/// `link` as a setup keeps it, if it is found now as it will be from now on, and is what was
/// selected.
fn checked(s: &Session, st: &ModelState, link: &Link) -> Found<SelectedOrigin> {
    let hit = hit(s, st, link)?;
    if !hit.still_there {
        return Err(format!("{} can't be told from another: select something else", words(s, link)));
    }
    let reference = serde_json::to_string(link).map_err(|e| e.to_string())?;
    named(s, link, reference)
}

/// What the work origin kept as `reference` was selected on, also where it is lost; `None` where
/// `reference` is not one this version reads.
pub fn manufacture_selected_origin(s: &Session, reference: &str) -> Option<SelectedOrigin> {
    let link = serde_json::from_str::<Link>(reference).ok()?;
    named(s, &link, reference.to_string()).ok()
}

/// What to check about how the work origin kept as `reference` is found now, if anything.
pub fn manufacture_origin_note(s: &Session, reference: &str) -> Option<String> {
    find(s, reference).ok().and_then(|(_, note)| note)
}

/// What to check about how the work origin of `setup` is found now, if anything.
pub(super) fn note(s: &Session, setup: &Setup) -> Option<String> {
    match &setup.wcs.origin {
        WcsOrigin::ModelPoint { reference } => manufacture_origin_note(s, reference),
        WcsOrigin::StockBox { .. } | WcsOrigin::ModelBox { .. } | WcsOrigin::Explicit { .. } => None,
    }
}

/// Where a work origin selected on the model or on a sketch is, in a sheet's words.
pub(super) fn origin_words(s: &Session, reference: &str) -> String {
    serde_json::from_str::<Link>(reference).map_or_else(|_| "a point of the model".to_string(), |link| words(s, &link))
}

fn named(s: &Session, link: &Link, reference: String) -> Found<SelectedOrigin> {
    let (kind, of) = match link {
        Link::Corner { body, .. } => (OriginKind::Corner, body.clone()),
        Link::Center { body, .. } => (OriginKind::Center, body.clone()),
        Link::Middle { body, .. } => (OriginKind::Middle, body.clone()),
        Link::Sketch { sketch, .. } => (OriginKind::SketchPoint, sketch_name(s, *sketch)),
    };
    Ok(SelectedOrigin { reference, kind, of })
}

fn sketch_name(s: &Session, sketch: u64) -> String {
    s.doc.feature(sketch).map_or_else(|| format!("sketch {sketch}"), |f| f.name.clone())
}

fn words(s: &Session, link: &Link) -> String {
    match link {
        Link::Corner { body, .. } => format!("the corner selected on '{body}'"),
        Link::Center { body, .. } => format!("the center of the round edge selected on '{body}'"),
        Link::Middle { body, .. } => format!("the middle of the straight edge selected on '{body}'"),
        Link::Sketch { sketch, point } => format!("the point {point} of '{}'", sketch_name(s, *sketch)),
    }
}

/// Where the work origin kept as `reference` is now, in model coordinates, and what to check
/// about how it was found; why it is not found.
fn find(s: &Session, reference: &str) -> Found<(Vec3, Option<String>)> {
    let link: Link =
        serde_json::from_str(reference).map_err(|_| "it was selected in a way this version does not know: select it again".to_string())?;
    let st = s.world_state().map_err(|e| e.to_string())?;
    let what = words(s, &link);
    let hit = hit(s, &st, &link).map_err(|why| format!("{what} is not found ({why}): select it again"))?;
    if !hit.point.is_finite() {
        return Err(format!("{what} has no place: select it again"));
    }
    if hit.alike && !hit.still_there {
        return Err(format!("{what} was one of several alike, and none is sure to be it now: select it again"));
    }
    let note = (!hit.exact && !hit.still_there)
        .then(|| format!("the work origin, {what}, has moved and was found by its shape, not by its history: check that it is the right one"));
    Ok((hit.point, note))
}

fn hit(s: &Session, st: &ModelState, link: &Link) -> Found<Hit> {
    match link {
        Link::Corner { body, name, was } => on_body(st, body, |b| {
            let hit = naming::locate_vertex(b, name, at(*was))?;
            let alike = numbered(name) || naming::vertex_names(b).get(hit.vertex).is_none_or(|now| numbered(now));
            Ok(Hit { point: hit.point, exact: hit.verified, alike, still_there: hit.on_point })
        }),
        Link::Center { body, edge, was } | Link::Middle { body, edge, was } => {
            let center = matches!(link, Link::Center { .. });
            on_body(st, body, |b| {
                let hit = naming::locate_edge(b, edge, at(*was))?;
                let alike = numbered(edge) || naming::edge_names(b).get(hit.edge).is_none_or(|now| numbered(now));
                Ok(Hit { point: edge_point(b, hit.edge, center)?, exact: hit.verified, alike, still_there: hit.on_point })
            })
        }
        Link::Sketch { sketch, point } => {
            let Some(feature) = s.doc.feature(*sketch) else { return Err("the sketch is gone".into()) };
            let result = s.model.result(*sketch);
            if let Some(why) = result.and_then(|r| r.error.as_ref()) {
                return Err(format!("'{}' has an error: {why}", feature.name));
            }
            if result.is_none_or(|r| r.skipped) {
                return Err(format!("'{}' is switched off, or after where the history stands", feature.name));
            }
            if st.sketch_copies.get(sketch).is_some_and(|copies| !copies.is_empty()) {
                return Err(format!("'{}' is on more than one copy of its part", feature.name));
            }
            let point = construct::sketch_point_position(st, *sketch, point).ok_or("the sketch has no such point")?;
            Ok(Hit { point, exact: true, alike: false, still_there: true })
        }
    }
}

/// Finds something on the body named `body`, or, when no body has that name any more (it was
/// renamed, or joined to another), on the one body where it is found by exact history.
fn on_body(st: &ModelState, body: &str, find: impl Fn(&ModelBody) -> Found<Hit>) -> Found<Hit> {
    if let Some(b) = st.bodies.iter().find(|b| b.name == body) {
        return if b.body.is_mesh() { Err(format!("'{body}' is a mesh now")) } else { find(b) };
    }
    let mut found = st.bodies.iter().filter(|b| !b.body.is_mesh()).filter_map(|b| find(b).ok()).filter(|hit| hit.exact && !hit.alike);
    match (found.next(), found.next()) {
        (Some(one), None) => Ok(one),
        (Some(_), Some(_)) => Err(format!("there is no body '{body}', and more than one other has it")),
        (None, _) => Err(format!("there is no body '{body}'")),
    }
}

/// The center of a round edge, or the middle of a straight one.
fn edge_point(b: &ModelBody, edge: usize, center: bool) -> Found<Vec3> {
    if center {
        return kernel::edge_circle(&b.body, edge).map(|circle| circle.center).ok_or_else(|| "the edge is not round now".to_string());
    }
    if !straight(b, edge) {
        return Err("the edge is not straight now".into());
    }
    kernel::edge_middle(&b.body, edge).map_err(|e| e.to_string())?.ok_or_else(|| "the edge has no middle".to_string())
}

fn straight(b: &ModelBody, edge: usize) -> bool {
    b.body.record().edges.get(edge).is_some_and(|e| matches!(e.curve, Curve::Line { .. }))
}

/// Whether a name ends in a number (`~2`), as those of several things alike do: which number one
/// has goes by where they lie.
fn numbered(name: &str) -> bool {
    name.rsplit_once('~').is_some_and(|(_, number)| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
}

fn at(p: [f64; 3]) -> Vec3 {
    Vec3 { x: p[0], y: p[1], z: p[2] }
}

/// The bodies something can be selected on: the one named, or every one that has exact edges.
fn solids<'a>(st: &'a ModelState, body: Option<&str>) -> Found<Vec<&'a ModelBody>> {
    let found: Vec<&ModelBody> = st.bodies.iter().filter(|b| body.is_none_or(|name| b.name == name)).collect();
    match (body, found.as_slice()) {
        (Some(name), []) => Err(format!("there is no body '{name}'")),
        (Some(name), [one]) if one.body.is_mesh() => {
            Err(format!("'{name}' is a mesh and has no exact corners or edges: convert it to a solid first"))
        }
        _ => Ok(found.into_iter().filter(|b| !b.body.is_mesh()).collect()),
    }
}

/// The nearest of `near` (how far, what), where there is one within reach and no other as near.
fn one_nearest<T>(near: Vec<(f64, T)>, what: &str) -> Found<T> {
    let mut near: Vec<(f64, T)> = near.into_iter().filter(|(far, _)| *far <= REACH).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut near = near.into_iter();
    match (near.next(), near.next()) {
        (Some((a, _)), Some((b, _))) if b - a <= AS_NEAR => {
            Err(format!("there is more than one {what} there: select one that is on its own, or give its body"))
        }
        (Some((_, one)), _) => Ok(one),
        (None, _) => Err(format!("there is no {what} of a solid there")),
    }
}

fn corner_at(st: &ModelState, given: [f64; 3], body: Option<&str>) -> Found<Link> {
    let mut near = Vec::new();
    for b in solids(st, body)? {
        for (k, vertex) in b.body.record().vertices.iter().enumerate() {
            near.push((measure::apart_in_space(at(vertex.point), at(given)), (b, k, vertex.point)));
        }
    }
    let (b, vertex, was) = one_nearest(near, "corner")?;
    let name = naming::vertex_names(b).get(vertex).filter(|name| !name.is_empty()).cloned().ok_or("that corner has no name to follow it by")?;
    Ok(Link::Corner { body: b.name.clone(), name, was })
}

fn edge_at(st: &ModelState, given: [f64; 3], body: Option<&str>) -> Found<Link> {
    let mut near = Vec::new();
    for b in solids(st, body)? {
        for edge in 0..b.body.record().edges.len() {
            if let Some(far) = kernel::edge_distance(&b.body, edge, at(given)).map_err(|e| e.to_string())? {
                near.push((far, (b, edge)));
            }
        }
    }
    let (b, edge) = one_nearest(near, "edge")?;
    edge_link(b, edge)
}

/// The link to edge `edge` of `b`, with a point that is on it and on no other.
fn edge_link(b: &ModelBody, edge: usize) -> Found<Link> {
    let was = kernel::edge_middle(&b.body, edge).map_err(|e| e.to_string())?.ok_or("that edge can't be followed")?;
    let was = [was.x, was.y, was.z];
    let name = naming::edge_names(b).get(edge).filter(|name| !name.is_empty()).cloned().ok_or("that edge has no name to follow it by")?;
    let body = b.name.clone();
    if straight(b, edge) {
        Ok(Link::Middle { body, edge: name, was })
    } else if kernel::edge_circle(&b.body, edge).is_some() {
        Ok(Link::Center { body, edge: name, was })
    } else {
        Err("that edge is neither round nor straight, so it has no center or middle to use".into())
    }
}

#[cfg(test)]
#[path = "cam_origin_tests.rs"]
mod tests;
