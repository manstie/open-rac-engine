//! The hero's view of solid geometry (PLAN.md P1.16).
//!
//! The controller only asks a [`CollisionWorld`] to sweep capsules, spheres and rays, and
//! what each body's [`Material`] is, so a game or mash-up can put any geometry behind it.
//! [`ParryWorld`] is the bundled backend: a list of boxes and balls, queried with
//! `parry3d`.

use crate::{rail::GrindRail, water::WaterVolume};
use bevy::{math::ops, prelude::*};
use parry3d::{
    math::Pose,
    query::{Ray, ShapeCastOptions, cast_shapes, contact},
    shape::{Ball, Capsule, Cuboid, Shape},
};
use rac_sim::SimId;
use std::sync::Arc;

/// Identifies a body in a [`CollisionWorld`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BodyId(pub u32);

/// A vertical capsule: two sphere centres `half_height` above and below its centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CapsuleShape {
    pub half_height: f32,
    pub radius: f32,
}

/// Where a sweep first touched something.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SweepHit {
    /// How far along the motion the shape got before touching, from 0 to 1.
    pub fraction: f32,
    /// The surface normal, pointing out of the obstacle towards the swept shape.
    pub normal: Vec3,
    pub body: BodyId,
}

/// What a surface does to the hero beyond being solid, after the games' collision
/// materials (`hero-controller.md`, "Wall jump", "Ledges", "Getting hit and dying").
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Material {
    #[default]
    Solid,
    /// A wall-jump surface (the games' material 15): wall jumps off it go higher and can
    /// be chained without limit.
    WallJump,
    /// Can't be grabbed as a ledge or wall-jumped from (the games' materials 9, 10, 12).
    NoGrab,
    /// Hurts the hero standing on it (the games' material 17).
    Hazard,
    /// Kills the hero standing on it.
    Deadly,
    /// Collides with nothing for now, keeping its place in the list: a Dynamo platform
    /// folded away (its class's collision off, moby +0x98 0).
    Ghost,
    /// A magnetic floor: with the Gravity Boots the hero walks on it whichever way it
    /// faces (the games' materials 2, 17 and 18; `hero-controller.md`, "The Gravity
    /// Boots").
    Magnetic,
}

/// A body the swept shape already overlaps, and how to get out of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Penetration {
    /// The direction to move the shape to separate it.
    pub normal: Vec3,
    pub depth: f32,
    pub body: BodyId,
}

/// How a platform carries the hero, after the flags of UYA's moving-collision record
/// (+0x3C; `hero-controller.md`, "Moving platforms"). The default is the plain kind.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Carry {
    /// Flag 2: it carries him in the air too, as when he stands on it, until he lands on
    /// something else.
    pub in_air: bool,
    /// Flag 0x10: off it, its carry across dies away faster
    /// ([`crate::profile::PlatformProfile::air_brake_quick`]).
    pub quick_release: bool,
}

/// How a body moved during the current tick: turned by `turn` about where it was, and
/// moved by `translation`, so a point riding it goes where [`BodyMotion::carry`] says.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyMotion {
    /// Where the body's origin is now.
    pub origin: Vec3,
    pub translation: Vec3,
    pub turn: Quat,
    pub carry: Carry,
}

impl Default for BodyMotion {
    fn default() -> Self {
        Self {
            origin: Vec3::ZERO,
            translation: Vec3::ZERO,
            turn: Quat::IDENTITY,
            carry: Carry::default(),
        }
    }
}

impl BodyMotion {
    /// How far a point fixed to the body moved this tick, from where it was at its start
    /// (UYA's old matrix to the new, 0x4493C0). A body that doesn't turn carries exactly
    /// its translation, with no rounding from going round its origin, so standing on still
    /// ground can't drift him and peers stay bit for bit the same.
    pub fn carry(&self, point: Vec3) -> Vec3 {
        if self.turn == Quat::IDENTITY {
            return self.translation;
        }
        let before = self.origin - self.translation;
        self.origin + self.turn * (point - before) - point
    }

    /// The heading a facing of `yaw` turns to with the body (the hero's yaw, about +Y from
    /// −Z, as [`crate::HeroMotion::yaw`]): what its turn does to the facing, seen from
    /// above.
    pub fn turned_yaw(&self, yaw: f32) -> f32 {
        if self.turn == Quat::IDENTITY {
            return yaw;
        }
        let facing = Vec3::new(-ops::sin(yaw), 0.0, -ops::cos(yaw));
        let turned = self.turn * facing;
        if turned.x.abs() + turned.z.abs() <= f32::EPSILON {
            return yaw;
        }
        ops::atan2(-turned.x, -turned.z)
    }

    /// Whether it moved at all.
    pub fn is_still(&self) -> bool {
        self.translation == Vec3::ZERO && self.turn == Quat::IDENTITY
    }
}

pub trait CollisionWorld: Send + Sync {
    /// The first body hit by `capsule` moving from `centre` by `motion`.
    fn cast_capsule(&self, capsule: CapsuleShape, centre: Vec3, motion: Vec3) -> Option<SweepHit>;
    /// The first body hit by a sphere moving from `centre` by `motion`.
    fn cast_sphere(&self, radius: f32, centre: Vec3, motion: Vec3) -> Option<SweepHit>;
    /// The first body the segment from `origin` to `origin + motion` enters. A segment
    /// that starts inside a body hits it at fraction 0.
    fn cast_ray(&self, origin: Vec3, motion: Vec3) -> Option<SweepHit>;
    /// Every body `capsule` overlaps at `centre`.
    fn capsule_penetrations(&self, capsule: CapsuleShape, centre: Vec3) -> Vec<Penetration>;
    /// [`CollisionWorld::cast_capsule`] with the capsule turned by `turn` from upright,
    /// as the Gravity Boots turn the hero. A world that only knows upright capsules may
    /// leave this as it is, sweeping it upright.
    fn cast_turned_capsule(
        &self,
        capsule: CapsuleShape,
        turn: Quat,
        centre: Vec3,
        motion: Vec3,
    ) -> Option<SweepHit> {
        let _ = turn;
        self.cast_capsule(capsule, centre, motion)
    }
    /// [`CollisionWorld::capsule_penetrations`] with the capsule turned by `turn`.
    fn turned_capsule_penetrations(
        &self,
        capsule: CapsuleShape,
        turn: Quat,
        centre: Vec3,
    ) -> Vec<Penetration> {
        let _ = turn;
        self.capsule_penetrations(capsule, centre)
    }
    /// How `body` moved during the current tick, so the hero can ride it.
    fn body_motion(&self, body: BodyId) -> BodyMotion;
    fn material(&self, body: BodyId) -> Material;
    /// The rails the hero can grind along. A [`crate::rail::RailPoint`] names one by its
    /// index here.
    fn rails(&self) -> &[GrindRail] {
        &[]
    }
    /// The water the hero can swim in.
    fn water(&self) -> &[WaterVolume] {
        &[]
    }
    /// The points the hero's attacks turn to: whatever can be hit, at its middle.
    fn targets(&self) -> &[Vec3] {
        &[]
    }
    /// What the Hypershot can swing from or pull him to. A swing or pull names one by its
    /// index here.
    fn swing_targets(&self) -> &[SwingTarget] {
        &[]
    }
}

/// What the Hypershot hooks (`hero-controller.md`, "The Hypershot"): UYA's Versa-Targets,
/// placed by the level, their numbers its pvars. As a component, the scene takes its
/// position from its entity's `Transform`.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(SimId)]
pub struct SwingTarget {
    /// Its middle, where the hook takes hold, in world space.
    pub position: Vec3,
    pub kind: SwingTargetKind,
    /// The rope's length that a swing from it settles to (pvar +0x04), u.
    pub rope: f32,
    /// A swing's top speed (pvar +0x0C), u/s.
    pub top_speed: f32,
    /// How far off it can be hooked (pvar +0x20), if not the profile's.
    pub range: Option<f32>,
    /// Whether it can be hooked or shocked now: a Dynamo platform not while it is up.
    pub ready: bool,
}

impl SwingTarget {
    /// A target with UYA's usual numbers: a 7 u rope, 22 u/s at most.
    pub fn new(position: Vec3, kind: SwingTargetKind) -> Self {
        Self {
            position,
            kind,
            rope: 7.0,
            top_speed: 22.0,
            range: None,
            ready: true,
        }
    }
}

/// What hooking a [`SwingTarget`] does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SwingTargetKind {
    /// He swings from it (UYA's class 0x323).
    Swing,
    /// It pulls him to it (class 0x2F6).
    Pull,
    /// The Hypershot's shock powers it, with nothing to swing from or be pulled to in
    /// sight: UYA's Dynamo platform (class 0x1607) and control node (0x952), the classes
    /// of kind 0x17 (class +0x46).
    Dynamo,
}

/// The shapes [`ParryWorld`] supports.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(SimId)]
pub enum Collider {
    Cuboid { half_extents: Vec3 },
    Ball { radius: f32 },
}

/// One body for [`ParryWorld::set_bodies`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyPlacement {
    pub collider: Collider,
    pub translation: Vec3,
    pub rotation: Quat,
    /// How far it moved this tick.
    pub motion: Vec3,
    /// How it turned this tick, about its origin: its rotation now times the inverse of
    /// its rotation at the tick's start.
    pub turn: Quat,
    pub material: Material,
    pub carry: Carry,
}

impl BodyPlacement {
    /// A body that stays put and is plain solid.
    pub fn fixed(collider: Collider, translation: Vec3, rotation: Quat) -> Self {
        Self {
            collider,
            translation,
            rotation,
            motion: Vec3::ZERO,
            turn: Quat::IDENTITY,
            material: Material::Solid,
            carry: Carry::default(),
        }
    }
}

/// Shapes are shared, so a snapshot of the scene for rollback (`docs/netcode.md`) is cheap.
#[derive(Clone)]
struct Body {
    pose: Pose,
    shape: Arc<dyn Shape>,
    /// A box's half extents, for [`Body::near`].
    half_extents: Option<Vec3>,
    motion: BodyMotion,
    material: Material,
}

/// How far past a query's own reach a box is kept by [`Body::near`].
const NEAR_MARGIN: f32 = 1.0;

impl Body {
    /// The body as a query sees it that stays within `reach` of `centre`: a box is cut down
    /// to its part within that reach, in its own frame, and anything else is as it is;
    /// `None` when the box is out of reach. Parry's GJK, which sweeps and overlaps
    /// capsules and balls against boxes, loses precision against corners hundreds of
    /// units away: against a 1,000 u floor at some sizes a landing sweep stopped 0.045 u
    /// inside it and the hero never found the ground (RE.6's replays,
    /// `rac_hero/tests/feel_trace.rs`). The cut faces lie beyond the reach, so the query's
    /// answer is the whole box's.
    fn near(&self, centre: Vec3, reach: f32) -> Option<(Pose, Option<Cuboid>)> {
        let Some(half) = self.half_extents else {
            return Some((self.pose, None));
        };
        let local = self.pose.inverse_transform_point(centre);
        let reach = reach + NEAR_MARGIN;
        let low = (local - reach).max(-half);
        let high = (local + reach).min(half);
        if low.cmpge(high).any() {
            return None;
        }
        let middle = self.pose.transform_point((low + high) * 0.5);
        Some((
            Pose::from_parts(middle, self.pose.rotation),
            Some(Cuboid::new((high - low) * 0.5)),
        ))
    }
}

/// Brute force over a small list of bodies, which suits test levels of a few hundred
/// pieces. Bodies are checked in order and ties go to the first, so results don't
/// depend on anything but the list.
#[derive(Default, Clone)]
pub struct ParryWorld {
    bodies: Vec<Body>,
    rails: Vec<GrindRail>,
    water: Vec<WaterVolume>,
    targets: Vec<Vec3>,
    swing_targets: Vec<SwingTarget>,
}

impl std::fmt::Debug for ParryWorld {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ParryWorld")
            .field("bodies", &self.bodies.len())
            .field("rails", &self.rails.len())
            .field("water", &self.water.len())
            .field("targets", &self.targets.len())
            .field("swing_targets", &self.swing_targets.len())
            .finish()
    }
}

impl ParryWorld {
    pub fn new(bodies: &[BodyPlacement]) -> Self {
        let mut world = Self::default();
        world.set_bodies(bodies);
        world
    }

    /// Replaces every rail.
    pub fn set_rails(&mut self, rails: Vec<GrindRail>) {
        self.rails = rails;
    }

    pub fn with_rails(mut self, rails: Vec<GrindRail>) -> Self {
        self.rails = rails;
        self
    }

    /// Replaces all the water.
    pub fn set_water(&mut self, water: Vec<WaterVolume>) {
        self.water = water;
    }

    pub fn with_water(mut self, water: Vec<WaterVolume>) -> Self {
        self.water = water;
        self
    }

    /// Replaces every attack target.
    pub fn set_targets(&mut self, targets: Vec<Vec3>) {
        self.targets = targets;
    }

    pub fn with_targets(mut self, targets: Vec<Vec3>) -> Self {
        self.targets = targets;
        self
    }

    /// Replaces every swing target.
    pub fn set_swing_targets(&mut self, targets: Vec<SwingTarget>) {
        self.swing_targets = targets;
    }

    pub fn with_swing_targets(mut self, targets: Vec<SwingTarget>) -> Self {
        self.swing_targets = targets;
        self
    }

    /// Replaces every body. A body's [`BodyId`] is its index in `bodies`.
    pub fn set_bodies(&mut self, bodies: &[BodyPlacement]) {
        self.bodies = bodies
            .iter()
            .map(|body| {
                let shape: Arc<dyn Shape> = match body.collider {
                    Collider::Cuboid { half_extents } => Arc::new(Cuboid::new(half_extents)),
                    Collider::Ball { radius } => Arc::new(Ball::new(radius)),
                };
                Body {
                    pose: Pose::from_parts(body.translation, body.rotation),
                    shape,
                    half_extents: match body.collider {
                        Collider::Cuboid { half_extents } => Some(half_extents),
                        Collider::Ball { .. } => None,
                    },
                    motion: BodyMotion {
                        origin: body.translation,
                        translation: body.motion,
                        turn: body.turn,
                        carry: body.carry,
                    },
                    material: body.material,
                }
            })
            .collect();
    }

    fn cast(&self, shape: &dyn Shape, turn: Quat, centre: Vec3, motion: Vec3) -> Option<SweepHit> {
        let length = motion.length();
        if length <= f32::EPSILON {
            return None;
        }
        let pose = Pose::from_parts(centre, turn);
        let options = ShapeCastOptions {
            // Casting with the full motion as the velocity makes time 1 the end of it.
            max_time_of_impact: 1.0,
            // Exact contact: callers keep their own margins.
            target_distance: 0.0,
            stop_at_penetration: false,
            compute_impact_geometry_on_penetration: true,
        };
        let reach = shape.compute_local_bounding_sphere().radius + length;
        let mut best: Option<SweepHit> = None;
        for (index, body) in self.bodies.iter().enumerate() {
            if body.material == Material::Ghost {
                continue;
            }
            let Some((body_pose, near)) = body.near(centre, reach) else {
                continue;
            };
            let body_shape = near
                .as_ref()
                .map_or(body.shape.as_ref(), |cut| cut as &dyn Shape);
            let Ok(Some(hit)) = cast_shapes(
                &pose,
                motion,
                shape,
                &body_pose,
                Vec3::ZERO,
                body_shape,
                options,
            ) else {
                continue;
            };
            // `normal1` is the swept shape's outward normal in its own frame, turned into
            // the world's; reversed, it points out of the obstacle. (`normal2` would be
            // in the obstacle's frame, wrong for ramps.)
            let outward = if turn == Quat::IDENTITY {
                hit.normal1
            } else {
                turn * hit.normal1
            };
            let normal = (-outward).normalize_or_zero();
            if normal == Vec3::ZERO {
                continue;
            }
            if best.is_none_or(|b| hit.time_of_impact < b.fraction) {
                best = Some(SweepHit {
                    fraction: hit.time_of_impact,
                    normal,
                    body: BodyId(index as u32),
                });
            }
        }
        best
    }
}

impl CollisionWorld for ParryWorld {
    fn cast_capsule(&self, capsule: CapsuleShape, centre: Vec3, motion: Vec3) -> Option<SweepHit> {
        self.cast_turned_capsule(capsule, Quat::IDENTITY, centre, motion)
    }

    fn cast_turned_capsule(
        &self,
        capsule: CapsuleShape,
        turn: Quat,
        centre: Vec3,
        motion: Vec3,
    ) -> Option<SweepHit> {
        self.cast(
            &Capsule::new_y(capsule.half_height, capsule.radius),
            turn,
            centre,
            motion,
        )
    }

    fn cast_sphere(&self, radius: f32, centre: Vec3, motion: Vec3) -> Option<SweepHit> {
        self.cast(&Ball::new(radius), Quat::IDENTITY, centre, motion)
    }

    fn cast_ray(&self, origin: Vec3, motion: Vec3) -> Option<SweepHit> {
        if motion.length_squared() <= f32::EPSILON {
            return None;
        }
        // With the motion as the direction, time 1 is the segment's end.
        let ray = Ray::new(origin, motion);
        let mut best: Option<SweepHit> = None;
        for (index, body) in self.bodies.iter().enumerate() {
            if body.material == Material::Ghost {
                continue;
            }
            let Some(hit) = body
                .shape
                .cast_ray_and_get_normal(&body.pose, &ray, 1.0, true)
            else {
                continue;
            };
            if best.is_none_or(|b| hit.time_of_impact < b.fraction) {
                best = Some(SweepHit {
                    fraction: hit.time_of_impact,
                    normal: hit.normal.normalize_or_zero(),
                    body: BodyId(index as u32),
                });
            }
        }
        best
    }

    fn capsule_penetrations(&self, capsule: CapsuleShape, centre: Vec3) -> Vec<Penetration> {
        self.turned_capsule_penetrations(capsule, Quat::IDENTITY, centre)
    }

    fn turned_capsule_penetrations(
        &self,
        capsule: CapsuleShape,
        turn: Quat,
        centre: Vec3,
    ) -> Vec<Penetration> {
        let shape = Capsule::new_y(capsule.half_height, capsule.radius);
        let pose = Pose::from_parts(centre, turn);
        let reach = capsule.half_height + capsule.radius;
        self.bodies
            .iter()
            .enumerate()
            .filter(|(_, body)| body.material != Material::Ghost)
            .filter_map(|(index, body)| {
                let (body_pose, near) = body.near(centre, reach)?;
                let body_shape = near
                    .as_ref()
                    .map_or(body.shape.as_ref(), |cut| cut as &dyn Shape);
                let found = contact(&pose, &shape, &body_pose, body_shape, 0.0).ok()??;
                (found.dist < 0.0).then(|| Penetration {
                    // `normal2` points out of the body, which is the way to push the hero.
                    normal: found.normal2,
                    depth: -found.dist,
                    body: BodyId(index as u32),
                })
            })
            .collect()
    }

    fn body_motion(&self, body: BodyId) -> BodyMotion {
        self.bodies
            .get(body.0 as usize)
            .map_or(BodyMotion::default(), |body| body.motion)
    }

    fn material(&self, body: BodyId) -> Material {
        self.bodies
            .get(body.0 as usize)
            .map_or(Material::Solid, |body| body.material)
    }

    fn rails(&self) -> &[GrindRail] {
        &self.rails
    }

    fn water(&self) -> &[WaterVolume] {
        &self.water
    }

    fn targets(&self) -> &[Vec3] {
        &self.targets
    }

    fn swing_targets(&self) -> &[SwingTarget] {
        &self.swing_targets
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor_and_wall() -> ParryWorld {
        ParryWorld::new(&[
            BodyPlacement::fixed(
                Collider::Cuboid {
                    half_extents: Vec3::new(10.0, 0.5, 10.0),
                },
                Vec3::new(0.0, -0.5, 0.0),
                Quat::IDENTITY,
            ),
            BodyPlacement {
                motion: Vec3::new(0.0, 0.0, 0.1),
                material: Material::WallJump,
                ..BodyPlacement::fixed(
                    Collider::Cuboid {
                        half_extents: Vec3::new(0.5, 2.0, 10.0),
                    },
                    Vec3::new(3.0, 2.0, 0.0),
                    Quat::IDENTITY,
                )
            },
        ])
    }

    #[test]
    fn a_falling_sphere_hits_the_floor_from_above() {
        let world = floor_and_wall();
        let hit = world
            .cast_sphere(0.5, Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.0, -4.0, 0.0))
            .unwrap();
        assert_eq!(hit.body, BodyId(0));
        // It falls 1.5 of the 4 units before touching.
        assert!((hit.fraction - 1.5 / 4.0).abs() < 0.01, "{}", hit.fraction);
        assert!((hit.normal - Vec3::Y).length() < 1e-3, "{}", hit.normal);
    }

    #[test]
    fn a_capsule_hits_the_wall_side_on() {
        let world = floor_and_wall();
        let capsule = CapsuleShape {
            half_height: 0.5,
            radius: 0.5,
        };
        let hit = world
            .cast_capsule(capsule, Vec3::new(0.0, 1.5, 0.0), Vec3::new(4.0, 0.0, 0.0))
            .unwrap();
        assert_eq!(hit.body, BodyId(1));
        // The wall's face is at x = 2.5, so the capsule's side reaches it after 2 units.
        assert!((hit.fraction - 0.5).abs() < 0.01, "{}", hit.fraction);
        assert!((hit.normal - Vec3::NEG_X).length() < 1e-3);
        assert_eq!(
            world.body_motion(hit.body).carry(Vec3::ZERO),
            Vec3::new(0.0, 0.0, 0.1)
        );
    }

    #[test]
    fn a_point_on_a_turning_body_is_carried_round_its_origin() {
        // A quarter turn about +Y at (2, 0, 0) that also moves it 1 u up.
        let motion = BodyMotion {
            origin: Vec3::new(2.0, 1.0, 0.0),
            translation: Vec3::Y,
            turn: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            carry: Carry::default(),
        };
        // 1 u along +X from the origin goes to 1 u along −Z, and up.
        let carried = motion.carry(Vec3::new(3.0, 0.0, 0.0));
        assert!(
            (carried - Vec3::new(-1.0, 1.0, -1.0)).length() < 1e-5,
            "{carried}"
        );
        // Facing −Z (yaw 0), the turn faces him −X: yaw a quarter turn on.
        let yaw = motion.turned_yaw(0.0);
        assert!((yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-5, "{yaw}");
        assert_eq!(BodyMotion::default().turned_yaw(0.3), 0.3);
        // Far from its origin, a still body carries nothing at all.
        let still = BodyMotion {
            origin: Vec3::new(0.1, -0.5, -40.0),
            ..BodyMotion::default()
        };
        assert_eq!(still.carry(Vec3::new(3.7, 1e-7, -8.85)), Vec3::ZERO);
    }

    #[test]
    fn a_capsule_meets_a_huge_floor_where_it_is() {
        // Sizes at which parry's sweep against the whole box stopped the hero's landing
        // 0.045 u inside it, or overlapped it wrongly (`Body::near`).
        let capsule = CapsuleShape {
            half_height: 0.5,
            radius: 0.45,
        };
        for half in [385.0, 470.0, 500.0, 545.0, 990.0] {
            let world = ParryWorld::new(&[BodyPlacement::fixed(
                Collider::Cuboid {
                    half_extents: Vec3::new(half, 0.5, half),
                },
                Vec3::new(3.0, -0.5, -2.0),
                Quat::IDENTITY,
            )]);
            // Its foot 0.1 u above the floor, falling 0.3 u: a third of the way.
            let hit = world
                .cast_capsule(
                    capsule,
                    Vec3::new(0.0, 1.05, 0.0),
                    Vec3::new(0.0, -0.3, 0.0),
                )
                .unwrap();
            assert!(
                (hit.fraction - 1.0 / 3.0).abs() < 1e-3,
                "{half}: {}",
                hit.fraction
            );
            assert!(
                (hit.normal - Vec3::Y).length() < 1e-3,
                "{half}: {}",
                hit.normal
            );
            // Sunk 0.02 u, it is pushed straight up by that much.
            let sunk = world.capsule_penetrations(capsule, Vec3::new(0.0, 0.93, 0.0));
            assert_eq!(sunk.len(), 1, "{half}");
            assert!(
                (sunk[0].depth - 0.02).abs() < 1e-3,
                "{half}: {}",
                sunk[0].depth
            );
            assert!((sunk[0].normal - Vec3::Y).length() < 1e-3, "{half}");
            // And a box out of reach is no hit.
            let far = Vec3::new(half + 10.0, 1.05, 0.0);
            assert!(
                world
                    .cast_capsule(capsule, far, Vec3::NEG_Y * 0.3)
                    .is_none()
            );
        }
    }

    #[test]
    fn normals_on_a_tilted_ramp_are_in_world_space() {
        let tilt = Quat::from_rotation_x(30f32.to_radians());
        let world = ParryWorld::new(&[BodyPlacement::fixed(
            Collider::Cuboid {
                half_extents: Vec3::new(5.0, 0.2, 5.0),
            },
            Vec3::ZERO,
            tilt,
        )]);
        let hit = world
            .cast_sphere(0.3, Vec3::new(0.0, 3.0, 0.0), Vec3::new(0.0, -6.0, 0.0))
            .unwrap();
        let expected = tilt * Vec3::Y;
        assert!((hit.normal - expected).length() < 1e-3, "{}", hit.normal);
    }

    #[test]
    fn rays_hit_the_nearest_face_and_report_its_material() {
        let world = floor_and_wall();
        let hit = world
            .cast_ray(Vec3::new(0.0, 1.0, 0.0), Vec3::new(5.0, 0.0, 0.0))
            .unwrap();
        // The wall's face is at x = 2.5.
        assert!((hit.fraction - 0.5).abs() < 1e-4, "{}", hit.fraction);
        assert!((hit.normal - Vec3::NEG_X).length() < 1e-4);
        assert_eq!(world.material(hit.body), Material::WallJump);
        assert_eq!(world.material(BodyId(0)), Material::Solid);
        // Too short to reach it.
        assert!(
            world
                .cast_ray(Vec3::new(0.0, 1.0, 0.0), Vec3::new(2.0, 0.0, 0.0))
                .is_none()
        );
        // Starting inside the floor hits it at once.
        let inside = world
            .cast_ray(Vec3::new(0.0, -0.2, 0.0), Vec3::new(1.0, 0.0, 0.0))
            .unwrap();
        assert_eq!(inside.fraction, 0.0);
    }

    #[test]
    fn misses_and_overlaps() {
        let world = floor_and_wall();
        assert!(
            world
                .cast_sphere(0.5, Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.0, 1.0, 0.0))
                .is_none()
        );
        let capsule = CapsuleShape {
            half_height: 0.5,
            radius: 0.5,
        };
        let sunk = world.capsule_penetrations(capsule, Vec3::new(0.0, 0.8, 0.0));
        assert_eq!(sunk.len(), 1);
        assert!((sunk[0].depth - 0.2).abs() < 1e-3, "{}", sunk[0].depth);
        assert!((sunk[0].normal - Vec3::Y).length() < 1e-3);
    }
}
