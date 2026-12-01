//! Many rays at one body.

use solidcore_record::Vec3;

use crate::{Body, KernelError, Result};

impl Body {
    /// How far along each of the rays from `origins`, all along `dir`, it first meets one of the
    /// body's faces, decided exactly, as [`Body::raycast_face`] does one at a time: `None` where
    /// one meets none. What has to be made of the body first is made once for all of them.
    /// Unlike there an error is not a ray that meets nothing: where one of the rays has one there
    /// is no answer for any.
    pub fn first_face_distances(&self, origins: &[Vec3], dir: Vec3) -> Result<Vec<Option<f64>>> {
        self.require_brep("firing rays")?;
        let form = self.ops_body().ok_or_else(|| KernelError::Failed("rays: the body has no solidcore form".into()))?;
        let origins: Vec<[f64; 3]> = origins.iter().map(|at| [at.x, at.y, at.z]).collect();
        form.0.first_face_distances(&origins, [dir.x, dir.y, dir.z]).map_err(|e| KernelError::Failed(format!("rays: {e}")))
    }
}
