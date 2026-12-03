//! Many rays at one body for how far each goes before it meets the body (the SolidCraft CAM work's
//! heights, its decisions 0061 and 0062): one solve session, with what the kernel makes of the
//! body to fire a ray made once for all of them. [`Body::fire_rays`] fires each ray as a call of its
//! own, with its own snapshot of the body, and makes the body's search structure again after a ray
//! whose solve added trims, which on a curved face is nearly every ray: many times slower over the
//! thousands of rays a part's heights take.

use solidcore::geom::tol::{brep_zone_tol_3d, SmallTopoType};
use solidcore::intersect::point_class::PointClassType;
use solidcore::query::brep::{BrepQuery, Ray};
use solidcore::{Point3, Vec3};

use crate::body::Body;
use crate::session::{with_body, Answer};
use crate::{Error, Result};

/// The depths a call of [`Body::ray_depths`] answers.
pub struct Depths(pub Vec<Option<f64>>);

impl Answer for Depths {}

impl Body {
    /// How far along each of `rays` (`(origin, direction)`) it first meets this body, `None`
    /// where one meets nothing: the distance [`Body::fire_ray`] answers for each, by the same
    /// solve on the body's faces, edges and vertices at the same tolerance, in one session, the
    /// body's cache, its faces' caches and its box made once for all of them. The entity each
    /// meets is not looked up. The kernel's solves may add UV trim curves to the body, as for one
    /// ray.
    ///
    /// # Errors
    /// [`Error::Argument`] for a coordinate that is not finite or a direction of no length; those
    /// of [`Body::fire_ray`] for any of the rays. Then none is answered, and the body is as it was:
    /// fire those rays one by one ([`Body::fire_rays`]) for each one's own answer.
    pub fn ray_depths(&self, rays: &[([f64; 3], [f64; 3])]) -> Result<Vec<Option<f64>>> {
        let finite = |p: &[f64; 3]| p.iter().all(|x| x.is_finite());
        let rays = rays
            .iter()
            .map(|(origin, direction)| {
                if !finite(origin) || !finite(direction) {
                    return Err(Error::Argument);
                }
                Ray::new(
                    Point3::new(origin[0], origin[1], origin[2]),
                    Vec3::new(direction[0], direction[1], direction[2]),
                )
                .map_err(|_| Error::Argument)
            })
            .collect::<Result<Vec<_>>>()?;
        with_body("ray_depths", self, |k, b| {
            let tol = brep_zone_tol_3d(k, b, SmallTopoType::NormalSize);
            let query = BrepQuery::of_brep(b);
            let mut depths = Vec::with_capacity(rays.len());
            for ray in &rays {
                let fired = query.ray_fire_live(k, b, ray.origin(), ray.direction(), tol)?;
                let met = &fired.intersection;
                depths.push(match (met.point_class(), met.object()) {
                    (PointClassType::Unknown, _) | (_, None) => None,
                    (_, Some(_)) => Some(met.deviation()),
                });
            }
            Ok(Depths(depths))
        })
        .map(|Depths(depths)| depths)
    }
}
