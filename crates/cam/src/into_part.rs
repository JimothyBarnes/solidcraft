//! How far a toolpath is meant to cut into the part as the model has it, and where (decisions 0018
//! and 0058 of the CAM work): a chamfer on an edge the model leaves sharp. The simulation calls
//! such a cut no gouge, and one as deep anywhere else it does.

use solidcore_record::{Loop2, Vec2};
use solidcraft_geom::{Loop2Geom, Seg2Geom};

use crate::measure::apart;
use crate::sim::HeightField;

/// How far off a cell may be and still be at the edge, mm: across, outside its wall (a cell's
/// height is read that near its centre at the most) and past the chamfer's width, and up or down
/// (the edge's height as it was typed).
const OUTSIDE: f64 = 0.01;
const PAST: f64 = 0.05;

/// How far a toolpath is meant to cut into the part, and where.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IntoPart {
    /// How far below the model it may cut, mm.
    pub depth: f64,
    /// The edges it may do so at; anywhere when `None`.
    pub at: Option<BrokenEdges>,
}

impl From<f64> for IntoPart {
    /// As far as `depth`, anywhere.
    fn from(depth: f64) -> IntoPart {
        IntoPart { depth, at: None }
    }
}

/// The edges a chamfer breaks, and how far into the part from each, seen from above, mm.
#[derive(Clone, Debug, PartialEq)]
pub struct BrokenEdges {
    pub width: f64,
    pub edges: Vec<BrokenEdge>,
}

/// An edge that is broken.
#[derive(Clone, Debug, PartialEq)]
pub struct BrokenEdge {
    /// Its Z.
    pub top: f64,
    /// Its wall, X and Y in the WCS, and whether the part is inside it (else round it).
    pub wall: Loop2,
    pub part_inside: bool,
}

impl IntoPart {
    /// The cells of `field` it may cut into the part at, given the part's height over each
    /// (`model`); `None` for all of them.
    pub(crate) fn cells(&self, field: &HeightField, model: &[f64]) -> Option<Vec<bool>> {
        let at = self.at.as_ref()?;
        let mut cells = vec![false; field.heights.len()];
        let wide = at.width + PAST;
        for edge in &at.edges {
            // At the edge the model has it sharp, or a chamfer no deeper than this one.
            let heights = edge.top - self.depth - PAST..=edge.top + PAST;
            for seg in &edge.wall.segs {
                let around = seg.bounds().inflated(wide);
                let (Some((i0, i1)), Some((j0, j1))) = (field.columns(around.min.x, around.max.x), field.rows(around.min.y, around.max.y)) else {
                    continue;
                };
                for j in j0..=j1 {
                    for i in i0..=i1 {
                        let k = j * field.nx + i;
                        let at_its_height = model.get(k).is_some_and(|height| heights.contains(height));
                        let Some(cell) = cells.get_mut(k).filter(|cell| at_its_height && !**cell) else { continue };
                        let p = field.centre(i, j);
                        let off = apart(p, seg.point_at(seg.closest_param(p)));
                        *cell = off <= OUTSIDE || (off <= wide && edge.on_the_part(p));
                    }
                }
            }
        }
        Some(cells)
    }
}

impl BrokenEdge {
    fn on_the_part(&self, p: Vec2) -> bool {
        self.wall.contains(p) == self.part_inside
    }
}
