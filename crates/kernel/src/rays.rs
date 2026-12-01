//! Many rays at one body.

use solidcore_record::Vec3;
use solidcraft_geom::Vec3Geom as _;

use crate::{Body, KernelError, Result};

impl Body {
    /// How far along each of the rays from `origins`, all along `dir`, it first meets the body:
    /// the depths [`Body::fire_ray`] answers one at a time, by the same exact solve on its faces,
    /// edges and vertices, `None` where one meets nothing. What has to be made of the body first
    /// is made once for all of them. No normal is worked out, so a ray at the tip of a cone,
    /// which has none, is answered too. Where one of the rays has an error there is no answer for
    /// any: an error is never taken for a ray that meets nothing.
    pub fn fire_rays(&self, origins: &[Vec3], dir: Vec3) -> Result<Vec<Option<f64>>> {
        self.require_brep("firing rays")?;
        let d = dir.normalized().ok_or_else(|| KernelError::Invalid(format!("rays: the direction {dir} must have a length")))?;
        let form = self.ops_body().ok_or_else(|| KernelError::Failed("rays: the body has no solidcore form".into()))?;
        let origins: Vec<[f64; 3]> = origins.iter().map(|at| [at.x, at.y, at.z]).collect();
        form.0.fire_rays(&origins, [d.x, d.y, d.z]).map_err(|e| KernelError::Failed(format!("rays: {e}")))
    }
}
