//! Many rays at one body, with what the kernel makes of the body to fire one made once.

use solidcore::geom::tol::{brep_zone_tol_3d, SmallTopoType};
use solidcore::intersect::point_class::PointClassType;
use solidcore::query::brep::{BrepQuery, Ray};
use solidcore::{Point3, Vec3};

use crate::body::Body;
use crate::session::with_body;
use crate::{Error, Result};

impl Body {
    /// How far along each of the rays from `origins`, all along `direction`, it first meets this
    /// body: the distances [`Body::fire_ray`] answers for each, by the same solve on its faces,
    /// edges and vertices at the same tolerance, `None` where one meets nothing. The body's
    /// cache, its faces' caches and its box are made once for all of them. (The first *face* met,
    /// [`Body::face_hit_by_ray`], is not the same: a ray through a face's seam can meet none.)
    /// The kernel's solves may add UV trim curves to the body, as for one ray.
    ///
    /// # Errors
    /// Those of [`Body::fire_ray`] for any of the rays, but that the entity each meets is not
    /// looked up: none of them is answered then.
    pub fn fire_rays(&self, origins: &[[f64; 3]], direction: [f64; 3]) -> Result<Vec<Option<f64>>> {
        let finite = |p: &[f64; 3]| p.iter().all(|x| x.is_finite());
        if !finite(&direction) || !origins.iter().all(finite) {
            return Err(Error::Argument);
        }
        let along = Vec3::new(direction[0], direction[1], direction[2]);
        let rays = origins
            .iter()
            .map(|p| Ray::new(Point3::new(p[0], p[1], p[2]), along).map_err(|_| Error::Argument))
            .collect::<Result<Vec<_>>>()?;
        with_body("fire_rays", self, |k, b| {
            let tol = brep_zone_tol_3d(k, b, SmallTopoType::NormalSize);
            let query = BrepQuery::of_brep(b);
            let mut distances = Vec::with_capacity(rays.len());
            for ray in &rays {
                let fired = query.ray_fire_live(k, b, ray.origin(), ray.direction(), tol)?;
                let met = &fired.intersection;
                distances.push(match (met.point_class(), met.object()) {
                    (PointClassType::Unknown, _) | (_, None) => None,
                    (_, Some(_)) => Some(met.deviation()),
                });
            }
            Ok(distances)
        })
    }
}
