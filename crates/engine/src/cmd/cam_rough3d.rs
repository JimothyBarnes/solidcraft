//! 3D Rough's and Waterline's levels from the exact model (decisions 0084 and 0086 of the CAM work). At each level, what stands there and above it is
//! read as one body's section: the part joined with every level's walls carried straight down, so that a level's section
//! is its own and every one's above it, as one set of regions that do not overlap. What of the part above a level reaches
//! out past those walls (an overhang between two levels) is found by `reaching_past`, and sections between the levels are
//! added until nothing does, or they are a hundredth of a millimetre apart and it is said.
use solidcraft_cam::{Placement, Setup};
use solidcraft_geom::prelude::*;
use solidcraft_kernel::api::{Loop2, Plane, Region2};
use solidcraft_kernel::{Body, BoolOp};

use super::cam_outline::{cut_faces, reaching_past};
use super::manufacture::{said, with_bodies};
use crate::Session;

/// The nearest two sections are read apart while looking for what reaches past a level's walls, mm.
const FINEST: f64 = 0.01;
/// How far under the height it stands for a level's section is read, mm: a level at a flat face (with what is left on it)
/// is read just inside the part, not in the face's own plane.
const UNDER: f64 = 1e-3;

/// The regions of `body`'s section in `plane`: each face's outline with its holes, in the plane's coordinates.
fn section(body: &Body, plane: &Plane) -> Result<Vec<Region2>, String> {
    let Some(cut) = cut_faces(body, plane)? else { return Ok(Vec::new()) };
    Ok(cut
        .faces
        .into_iter()
        .filter_map(|rings| {
            let (outer, holes) = rings.split_first()?;
            Some(Region2 { outer: outer.ccw(), holes: holes.iter().map(|h| h.ccw().reversed()).collect() })
        })
        .collect())
}

/// `walls` (in `plane`) carried straight down from it to `below` (a distance under it), joined into `grown`.
fn carried_down(grown: Body, plane: &Plane, walls: &[Region2], below: f64) -> Result<Body, String> {
    if walls.is_empty() {
        return Ok(grown);
    }
    let prisms = solidcraft_kernel::extrude(plane, walls, -below, 0.0).map_err(|e| format!("carrying a level's walls down: {e}"))?;
    let mut grown = grown;
    for prism in &prisms {
        grown = solidcraft_kernel::boolean(&grown, prism, BoolOp::Union).map_err(|e| format!("joining a level's walls: {e}"))?.unwrap_or(grown);
    }
    Ok(grown)
}

/// The levels in `setup` (placed at `p`) that `levels` makes of the part's flat upward faces' heights, each with its walls,
/// top first, read from `top` down (each `leave_floor` under its level); and what is to be said.
pub(super) fn levels_and_walls(
    s: &Session,
    cmd: &str,
    setup: &Setup,
    p: &Placement,
    (top, leave_floor): (f64, f64),
    levels: impl FnOnce(&[f64]) -> solidcraft_cam::Result<Vec<f64>>,
) -> Result<(Vec<(f64, Vec<Region2>)>, Vec<String>), String> {
    with_bodies(s, cmd, setup, |bodies| {
        let fail = |e: String| crate::params::bad(cmd, e);
        // The part's flat upward faces are levels of their own.
        let planes: Vec<Plane> = bodies.iter().flat_map(|b| (0..b.body.record().faces.len()).filter_map(|f| b.body.planar_face(f))).collect();
        let levels = levels(&p.up_heights(&planes)).map_err(|e| fail(e.to_string()))?;
        // The part's bodies as one, then each level's walls joined into it as it goes down.
        let mut grown: Option<Body> = None;
        for b in bodies {
            grown = Some(match grown {
                None => b.body.clone(),
                Some(g) => solidcraft_kernel::boolean(&g, &b.body, BoolOp::Union).map_err(|e| fail(format!("joining the setup's bodies: {e}")))?.unwrap_or(g),
            });
        }
        let Some(mut grown) = grown else { return Err(fail("the setup has no bodies to rough".into())) };
        let named: Vec<(&str, &Body)> = bodies.iter().map(|b| (b.name.as_str(), &b.body)).collect();
        let below = (top - p.model.min.z).abs() + 10.0;
        let (mut out, mut notes) = (Vec::with_capacity(levels.len()), Vec::new());
        let mut last = top;
        for z in levels {
            let h = z - leave_floor - UNDER;
            let plane = p.plane_at(h);
            let mut walls = section(&grown, &plane).map_err(fail)?;
            // What of the part above reaches out past them: sections between this level and the one above, ever closer.
            let mut parts = 1_u32;
            loop {
                let outers: Vec<Loop2> = walls.iter().map(|r| r.outer.clone()).collect();
                let Some(name) = (if outers.is_empty() { None } else { reaching_past(&named, &plane, &outers).map_err(fail)? }) else { break };
                parts *= 2;
                let step = (last - h) / f64::from(parts);
                if !(step >= FINEST) {
                    notes.push(format!(
                        "body '{name}' reaches out past what was read of it above Z {z:.3} mm, even read every {FINEST} mm: check that level in Simulate"
                    ));
                    break;
                }
                for k in (1..parts).step_by(2) {
                    let at = p.plane_at(h + step * f64::from(k));
                    let more = section(&grown, &at).map_err(fail)?;
                    grown = carried_down(grown, &at, &more, below).map_err(fail)?;
                }
                walls = section(&grown, &plane).map_err(fail)?;
            }
            grown = carried_down(grown, &plane, &walls, below).map_err(fail)?;
            out.push((z, walls));
            last = h;
        }
        Ok((out, notes))
    })
    .map_err(said)
}
