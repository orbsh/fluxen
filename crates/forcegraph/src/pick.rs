//! Pointer → node resolution without reading pixels back from the GPU.
//!
//! Every node is projected with the same camera the view uses (and the label
//! layer uses), so "the label that sits on this sphere" and "the node a click
//! hits" are the same answer by construction. A merged CSS-pixel radius makes
//! small nodes still clickable; ties go to the nearer node (smaller depth), so
//! a sphere in front of another wins.

use crate::camera::Camera;
use crate::force::Body;

/// Extra reach around a node's drawn sphere, in CSS pixels.
///
/// The balls are 2.5–3.7 px in radius (the DSL's default `link_width_px` ×
/// `node_size_ratio`), so a hit test against the sphere alone asks the pointer
/// to land within a 6 px dot: measured on the running panel, hovering a node's
/// centre raised its card and 4 px off it did not. That is indistinguishable
/// from "hovering does nothing", and hovering is the only way to read a node's
/// details. The slack is a *hit tolerance*, not a drawn size — the picture is
/// unchanged — and both the hover probe and the press share it, so the node a
/// card names is the node a press grabs.
pub const PICK_SLACK_PX: f32 = 12.0;

pub fn pick(
    camera: &Camera,
    viewport: (f32, f32),
    bodies: &[Body],
    radius_px: &[f32],
    point: (f32, f32),
) -> Option<usize> {
    let mut best: Option<(usize, f32, f32)> = None;
    for (index, body) in bodies.iter().enumerate() {
        let Some(screen) = camera.project(viewport, body.pos) else {
            continue;
        };
        let radius = radius_px.get(index).copied().unwrap_or(4.0).max(2.0) + PICK_SLACK_PX;
        let dx = screen.x - point.0;
        let dy = screen.y - point.1;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq > radius * radius {
            continue;
        }
        let better = match best {
            None => true,
            // The frontmost node under the pointer wins: depth is the discriminator, and screen distance
            // only breaks an equal-depth tie. Comparing distance first let a node behind another win
            // whenever its centre happened to be a little closer, which the 12 px hit slack makes common.
            Some((_, best_dist, best_depth)) => {
                screen.depth < best_depth || (screen.depth == best_depth && dist_sq < best_dist)
            }
        };
        if better {
            best = Some((index, dist_sq, screen.depth));
        }
    }
    best.map(|(index, _, _)| index)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::math::Vec3;

    fn bodies_at(xs: &[f32]) -> Vec<Body> {
        xs.iter()
            .map(|x| Body {
                pos: Vec3::new(*x, 0.0, 0.0),
                weight: 1.0,
                ..Body::default()
            })
            .collect()
    }

    fn flat_camera() -> Camera {
        Camera {
            distance: 100.0,
            forward: Vec3::new(0.0, 0.0, -1.0),
            up: Vec3::UP,
            ..Camera::default()
        }
    }

    #[test]
    fn clicking_a_node_returns_it() {
        let cam = flat_camera();
        let bodies = bodies_at(&[-10.0, 0.0, 10.0]);
        let target = cam.project((800.0, 600.0), bodies[2].pos).unwrap();
        let hit = pick(
            &cam,
            (800.0, 600.0),
            &bodies,
            &[6.0, 6.0, 6.0],
            (target.x, target.y),
        );
        assert_eq!(hit, Some(2));
    }

    #[test]
    fn empty_space_hits_nothing() {
        let cam = flat_camera();
        let bodies = bodies_at(&[0.0]);
        let hit = pick(&cam, (800.0, 600.0), &bodies, &[4.0], (5.0, 5.0));
        assert_eq!(hit, None);
    }

    #[test]
    fn a_hit_does_not_need_pixel_precision() {
        // The drawn sphere is ~3 px; a pointer 8 px off its centre is still
        // "on" the node (the slack), and 20 px off is not.
        let cam = flat_camera();
        let bodies = bodies_at(&[0.0]);
        let target = cam.project((800.0, 600.0), bodies[0].pos).unwrap();
        assert_eq!(
            pick(
                &cam,
                (800.0, 600.0),
                &bodies,
                &[3.0],
                (target.x + 8.0, target.y)
            ),
            Some(0)
        );
        assert_eq!(
            pick(
                &cam,
                (800.0, 600.0),
                &bodies,
                &[3.0],
                (target.x + 20.0, target.y)
            ),
            None
        );
    }

    #[test]
    fn the_nearest_node_wins_when_two_overlap() {
        let cam = flat_camera();
        // Same screen position, one closer to the eye (larger +z).
        let bodies = vec![
            Body {
                pos: Vec3::new(0.0, 0.0, 40.0),
                weight: 1.0,
                ..Body::default()
            },
            Body {
                pos: Vec3::new(0.0, 0.0, 60.0),
                weight: 1.0,
                ..Body::default()
            },
        ];
        let target = cam.project((800.0, 600.0), bodies[0].pos).unwrap();
        let hit = pick(
            &cam,
            (800.0, 600.0),
            &bodies,
            &[40.0, 40.0],
            (target.x, target.y),
        );
        assert_eq!(hit, Some(1));
    }
}

#[cfg(test)]
mod depth_tests {
    use super::{PICK_SLACK_PX, pick};
    use crate::force::Body;
    use crate::math::Vec3;

    fn flat_camera() -> super::Camera {
        super::Camera {
            distance: 100.0,
            forward: Vec3::new(0.0, 0.0, -1.0),
            up: Vec3::UP,
            ..super::Camera::default()
        }
    }

    #[test]
    fn the_front_node_wins_even_when_the_behind_one_is_closer_to_the_pointer() {
        let camera = flat_camera();
        let vp = (800.0, 600.0);
        // Behind: on the pointer's ray at z=0 (depth 100). Front: one unit off the ray at z=10 (depth 90),
        // still inside the hit radius.
        let behind = Vec3::new(0.0, 0.0, 0.0);
        let front = Vec3::new(0.5, 0.0, 10.0);
        let p = camera.project(vp, behind).unwrap();
        let point = (p.x, p.y);
        let bodies = vec![
            Body {
                pos: front,
                ..Body::default()
            },
            Body {
                pos: behind,
                ..Body::default()
            },
        ];
        let radius = vec![4.0, 4.0];
        // Both must be hit: the front is inside the radius, the behind is dead centre.
        let fp = camera.project(vp, front).unwrap();
        let d = ((fp.x - point.0).powi(2) + (fp.y - point.1).powi(2)).sqrt();
        assert!(
            d <= 4.0 + PICK_SLACK_PX,
            "the front is within the hit radius: {d}"
        );
        assert_eq!(
            pick(&camera, vp, &bodies, &radius, point),
            Some(0),
            "the front node wins over a behind one that sits closer to the pointer"
        );
    }
}
