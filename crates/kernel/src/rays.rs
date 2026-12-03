//! Rays fired together for how far each goes before it meets the body, and nothing more (the CAM
//! work's Simulate heights, its decision 0062): in one solve session (`solidcore_ops::Body::ray_depths`),
//! without the face each meets and its normal there, which a ray onto a cone's tip has none of.
//! [`Body::fire_rays`] fires each ray in a session of its own, many times slower on curved faces.

use solidcore_record::Vec3;

use crate::{Body, KernelError, Result};

impl Body {
    /// How far along each of `rays` (`(origin, direction)`) it first meets the body, `None` where
    /// it meets nothing in front of its origin: each hit's `depth` as [`Body::fire_rays`] gives it,
    /// by the same exact solve, without the face, edge and normal it meets, so a ray onto a cone's
    /// tip is answered too. Each ray's own answer or error, in order: one whose origin or direction
    /// is not finite, or whose direction is zero, is an error. A mesh body's rays are
    /// [`Body::fire_rays`]'s.
    pub fn ray_depths(&self, rays: &[(Vec3, Vec3)]) -> Vec<Result<Option<f64>>> {
        if self.is_mesh() {
            return self.fire_rays(rays).into_iter().map(|hit| hit.map(|hit| hit.map(|hit| hit.depth))).collect();
        }
        let finite = |v: Vec3| v.x.is_finite() && v.y.is_finite() && v.z.is_finite();
        // The kernel makes each direction a unit one, and refuses one of no length (a part with such a ray is
        // halved down to it, which is then fired alone for its own error).
        let unit: Vec<Result<(Vec3, Vec3)>> = rays
            .iter()
            .map(|&(origin, dir)| {
                if finite(origin) && finite(dir) {
                    Ok((origin, dir))
                } else {
                    Err(KernelError::Invalid(format!("ray: the origin {origin} and direction {dir} must be finite, the direction not zero")))
                }
            })
            .collect();
        let form = match self.ops_body_result("ray", || KernelError::Failed("ray: the body has no solidcore form".into())) {
            Ok(form) => form,
            Err(e) => return unit.into_iter().map(|ray| ray.and_then(|_| Err(e.clone()))).collect(),
        };
        let (ops, order) = &*form;
        let valid: Vec<([f64; 3], [f64; 3])> =
            unit.iter().filter_map(|ray| ray.as_ref().ok().map(|(o, d)| ([o.x, o.y, o.z], [d.x, d.y, d.z]))).collect();
        let mut fired = shared(ops, order, &valid).into_iter();
        unit.into_iter()
            .map(|ray| {
                ray?;
                fired.next().unwrap_or(Ok(None))
            })
            .collect()
    }
}

/// A batch of this many rays or more is shared out over threads.
const SHARED_FROM: usize = 256;

/// The most threads a batch is shared out over: the rest of the machine's cores are left to the
/// window and whatever else runs.
const MOST_THREADS: usize = 8;

/// `rays` shared out over a thread a core (up to [`MOST_THREADS`]), each part fired at a copy of
/// the body of its own (`solidcore_ops::Body::copy`: the same faces in the same order), so that their
/// solves don't wait on one body's lock: each ray's solve on a curved face is certified, which
/// costs. Each ray's answer is the one it has alone. A short batch, one machine core, or the browser
/// build runs on this thread; a part whose body can't be copied fires at the body itself.
fn shared(ops: &solidcore_ops::Body, order: &solidcore_ops::Order, rays: &[([f64; 3], [f64; 3])]) -> Vec<Result<Option<f64>>> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(MOST_THREADS);
    if rays.len() < SHARED_FROM || threads < 2 {
        return together(ops, order, rays);
    }
    let parts: Vec<&[([f64; 3], [f64; 3])]> = rays.chunks(rays.len().div_ceil(threads)).collect();
    let answers = crate::par::map_on_threads(&parts, threads, |part| match ops.copy() {
        Ok(copy) => together(&copy, order, part),
        Err(_) => together(ops, order, part),
    });
    answers
        .into_iter()
        .zip(&parts)
        .flat_map(|(answer, part)| answer.unwrap_or_else(|| part.iter().map(|_| Err(KernelError::Failed("ray: its thread failed".into()))).collect()))
        .collect()
}

/// `rays` fired in one solve session (`solidcore_ops::Body::ray_depths`), many times faster on curved
/// faces. Where one of them fails, none is answered that way: each half is fired so again, down to
/// the rays that fail, which are fired by themselves for each one's own answer or error.
fn together(ops: &solidcore_ops::Body, order: &solidcore_ops::Order, rays: &[([f64; 3], [f64; 3])]) -> Vec<Result<Option<f64>>> {
    if let Ok(depths) = ops.ray_depths(rays) {
        return depths.into_iter().map(Ok).collect();
    }
    if rays.len() > 1 {
        let (first, rest) = rays.split_at(rays.len() / 2);
        let mut depths = together(ops, order, first);
        depths.extend(together(ops, order, rest));
        return depths;
    }
    ops.fire_rays(order, rays)
        .unwrap_or_else(|e| rays.iter().map(|_| Err(e.clone())).collect())
        .into_iter()
        .map(|hit| hit.map(|hit| hit.map(|hit| hit.distance)).map_err(|e| KernelError::Failed(format!("ray: {e}"))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box's top, its edge and past it: the depths [`Body::fire_rays`] gives, ray by ray; one not
    /// finite and one with no direction are each their own error, and the others are still answered.
    #[test]
    fn ray_depths_are_the_depths_rays_fired_together_give() {
        let body = crate::box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 10.0, 10.0)).unwrap();
        let down = Vec3::new(0.0, 0.0, -2.0);
        let rays = [
            (Vec3::new(3.0, 4.0, 20.0), down),
            (Vec3::new(10.0, 5.0, 20.0), down),
            (Vec3::new(30.0, 5.0, 20.0), down),
            (Vec3::new(f64::NAN, 4.0, 20.0), down),
            (Vec3::new(3.0, 4.0, 20.0), Vec3::new(0.0, 0.0, 0.0)),
        ];
        let depths = body.ray_depths(&rays);
        let picks = body.fire_rays(&rays);
        assert_eq!(depths.len(), 5);
        for (depth, pick) in depths.iter().zip(&picks) {
            match (depth, pick) {
                (Ok(depth), Ok(pick)) => assert_eq!(*depth, pick.as_ref().map(|pick| pick.depth)),
                (Err(_), Err(_)) => {}
                _ => panic!("{depth:?} and {pick:?}"),
            }
        }
        assert!(matches!(depths[..3], [Ok(Some(top)), Ok(Some(edge)), Ok(None)] if (top - 10.0).abs() < 1e-9 && (edge - 10.0).abs() < 1e-6));
        assert!(depths[3].is_err() && depths[4].is_err());
        assert!(body.ray_depths(&[]).is_empty());
    }
}
