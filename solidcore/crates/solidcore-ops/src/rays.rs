//! Many rays at one body, with what the kernel makes of the body to fire one made once.

use solidcore::query::brep::{BrepQuery, Ray};
use solidcore::{Point3, Vec3};

use crate::body::Body;
use crate::session::with_body;
use crate::{Error, Result};

impl Body {
    /// How far along each of the rays from `origins`, all along `direction`, it first meets a
    /// face: the distances [`Body::face_hit_by_ray`] answers for each, `None` where one meets no
    /// face. The query's cache is made once for all of them. The kernel's solves may add UV trim
    /// curves to the body, as for one ray.
    ///
    /// # Errors
    /// Those of [`Body::face_hit_by_ray`] for any of the rays: none of them is answered then.
    pub fn first_face_distances(
        &self,
        origins: &[[f64; 3]],
        direction: [f64; 3],
    ) -> Result<Vec<Option<f64>>> {
        let finite = |p: &[f64; 3]| p.iter().all(|x| x.is_finite());
        if !finite(&direction) || !origins.iter().all(finite) {
            return Err(Error::Argument);
        }
        let along = Vec3::new(direction[0], direction[1], direction[2]);
        let rays = origins
            .iter()
            .map(|p| Ray::new(Point3::new(p[0], p[1], p[2]), along).map_err(|_| Error::Argument))
            .collect::<Result<Vec<_>>>()?;
        with_body("first_face_distances", self, |k, b| {
            let query = BrepQuery::of_brep(b);
            let first = |ray| Ok(query.first_face_hit(k, b, ray)?.map(|hit| hit.distance));
            rays.into_iter().map(first).collect()
        })
    }
}
