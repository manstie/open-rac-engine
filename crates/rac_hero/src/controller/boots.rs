//! UYA's Gravity Boots (item 0x0D; `hero-controller.md`, "The Gravity Boots"). On a
//! magnetic floor the game does all the hero's movement in his own frame, turned to the
//! floor (its frame mode 1), so the kit does the same: it turns what it keeps of him into
//! that frame, runs the usual step there against a world turned with him, and turns him
//! back. His frame then springs towards the floor's normal; off magnetic floors it rights
//! itself again, which only changes how he is drawn, as in the game.

use bevy::prelude::*;
use rac_input::PlayerInput;
use std::f32::consts::{PI, TAU};

use super::{HeroMotion, HeroState, StepEvents, facing, step_upright, yaw_of};
use crate::{
    HeroProfile,
    collision::{
        BodyId, BodyMotion, CapsuleShape, CollisionWorld, Material, Penetration, SweepHit,
        SwingTarget,
    },
    rail::GrindRail,
    water::WaterVolume,
};

/// A rigid change of frame: points go `turn * (p - from) + to`, directions `turn * v`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reframe {
    turn: Quat,
    from: Vec3,
    to: Vec3,
}

impl Reframe {
    /// Into the frame `turn` takes to the world's, about `pivot`.
    pub(crate) fn into(turn: Quat, pivot: Vec3) -> Self {
        Self {
            turn: turn.inverse(),
            from: pivot,
            to: Vec3::ZERO,
        }
    }

    /// Back out of it.
    pub(crate) fn out_of(turn: Quat, pivot: Vec3) -> Self {
        Self {
            turn,
            from: Vec3::ZERO,
            to: pivot,
        }
    }

    pub(crate) fn turn(&self) -> Quat {
        self.turn
    }

    pub(crate) fn point(&self, p: Vec3) -> Vec3 {
        self.turn * (p - self.from) + self.to
    }

    pub(crate) fn dir(&self, v: Vec3) -> Vec3 {
        self.turn * v
    }
}

/// The world as the hero sees it in his frame: `turn` takes his frame's directions to the
/// world's, about `pivot`, where his feet were as the tick began.
pub(crate) struct FramedWorld<'a> {
    world: &'a dyn CollisionWorld,
    turn: Quat,
    back: Quat,
    pivot: Vec3,
    targets: Vec<Vec3>,
    swing_targets: Vec<SwingTarget>,
}

impl<'a> FramedWorld<'a> {
    pub(crate) fn new(world: &'a dyn CollisionWorld, turn: Quat, pivot: Vec3) -> Self {
        let back = turn.inverse();
        let local = |p: Vec3| back * (p - pivot);
        Self {
            world,
            turn,
            back,
            pivot,
            targets: world.targets().iter().map(|&p| local(p)).collect(),
            swing_targets: world
                .swing_targets()
                .iter()
                .map(|target| SwingTarget {
                    position: local(target.position),
                    ..*target
                })
                .collect(),
        }
    }

    fn to_world(&self, p: Vec3) -> Vec3 {
        self.turn * p + self.pivot
    }

    fn hit_back(&self, hit: SweepHit) -> SweepHit {
        SweepHit {
            normal: self.back * hit.normal,
            ..hit
        }
    }
}

impl CollisionWorld for FramedWorld<'_> {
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
        self.world
            .cast_turned_capsule(
                capsule,
                self.turn * turn,
                self.to_world(centre),
                self.turn * motion,
            )
            .map(|hit| self.hit_back(hit))
    }

    fn cast_sphere(&self, radius: f32, centre: Vec3, motion: Vec3) -> Option<SweepHit> {
        self.world
            .cast_sphere(radius, self.to_world(centre), self.turn * motion)
            .map(|hit| self.hit_back(hit))
    }

    fn cast_ray(&self, origin: Vec3, motion: Vec3) -> Option<SweepHit> {
        self.world
            .cast_ray(self.to_world(origin), self.turn * motion)
            .map(|hit| self.hit_back(hit))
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
        self.world
            .turned_capsule_penetrations(capsule, self.turn * turn, self.to_world(centre))
            .into_iter()
            .map(|found| Penetration {
                normal: self.back * found.normal,
                ..found
            })
            .collect()
    }

    fn body_motion(&self, body: BodyId) -> BodyMotion {
        let motion = self.world.body_motion(body);
        BodyMotion {
            origin: self.back * (motion.origin - self.pivot),
            translation: self.back * motion.translation,
            turn: self.back * motion.turn * self.turn,
            carry: motion.carry,
        }
    }

    fn material(&self, body: BodyId) -> Material {
        self.world.material(body)
    }

    // Rails and water stay the world's way up: the boots let go of him for them.
    fn rails(&self) -> &[GrindRail] {
        &[]
    }

    fn water(&self) -> &[WaterVolume] {
        &[]
    }

    fn targets(&self) -> &[Vec3] {
        &self.targets
    }

    fn swing_targets(&self) -> &[SwingTarget] {
        &self.swing_targets
    }
}

/// His up now.
fn up_of(hero: &HeroMotion) -> Vec3 {
    hero.frame * Vec3::Y
}

/// The floor along his down (`hero_ground_probe`'s cast), as how far below his feet it
/// is and the hit.
fn probe(
    hero: &HeroMotion,
    profile: &HeroProfile,
    world: &dyn CollisionWorld,
) -> Option<(f32, SweepHit)> {
    let boots = &profile.gravity_boots;
    let up = up_of(hero);
    let length = boots.probe_above + boots.probe_below;
    world
        .cast_ray(hero.position + up * boots.probe_above, -up * length)
        .map(|hit| (hit.fraction * length - boots.probe_above, hit))
}

/// Whether the boots hold him this tick (`hero_floor_material`'s flag): a magnetic floor
/// along his down, touched or near enough.
fn holds(hero: &HeroMotion, profile: &HeroProfile, world: &dyn CollisionWorld) -> bool {
    // Rails and water are the world's way up; the boots don't take him onto them.
    let busy = hero.rail.is_some()
        || hero.state.is_grinding()
        || hero.state == HeroState::ZipLine
        || hero.state.is_underwater()
        || hero.state.is_on_surface();
    if !hero.abilities.gravity_boots || busy {
        return false;
    }
    probe(hero, profile, world).is_some_and(|(below, hit)| {
        world.material(hit.body) == Material::Magnetic
            && (hero.ground.is_some() || below < profile.gravity_boots.reach)
    })
}

/// One tick, in his frame while the boots hold him (`step`'s body).
pub(super) fn step(
    hero: &mut HeroMotion,
    input: &PlayerInput,
    camera_yaw: f32,
    profile: &HeroProfile,
    world: &dyn CollisionWorld,
) -> StepEvents {
    let held = holds(hero, profile, world);
    if hero.boots_held && !held {
        let_go(hero);
    }
    hero.boots_held = held;
    let events = if held {
        step_framed(hero, input, camera_yaw, profile, world)
    } else {
        // A camera still turned reads the stick in its own frame.
        let camera_yaw = if hero.camera_frame == Quat::IDENTITY {
            camera_yaw
        } else {
            camera_yaw_in(hero.camera_frame, camera_yaw)
        };
        step_upright(hero, input, camera_yaw, profile, world)
    };
    if held {
        turn_to_floor(hero, profile, world);
    } else {
        right_up(hero, profile);
    }
    events
}

/// The usual step, run in his frame.
fn step_framed(
    hero: &mut HeroMotion,
    input: &PlayerInput,
    camera_yaw: f32,
    profile: &HeroProfile,
    world: &dyn CollisionWorld,
) -> StepEvents {
    let turn = hero.frame;
    let pivot = hero.position;
    let framed = FramedWorld::new(world, turn, pivot);
    let back = turn.inverse();
    hero.reframe(&Reframe::into(turn, pivot));
    // Inside, his frame is the world's; and the level's kill height is the world's, not
    // his, so it waits until the boots let him go.
    hero.frame = Quat::IDENTITY;
    let kill_height = hero.kill_height;
    hero.kill_height = f32::NEG_INFINITY;
    let camera_yaw = camera_yaw_in(back * hero.camera_frame, camera_yaw);
    let events = step_upright(hero, input, camera_yaw, profile, &framed);
    hero.kill_height = kill_height;
    hero.frame = turn;
    hero.reframe(&Reframe::out_of(turn, pivot));
    events
}

/// The camera's heading in his frame, which sets which way the stick moves him: `turn`
/// takes the camera's frame to his, and `camera_yaw` is its heading in its own. The game
/// takes the stick through the camera's matrix into his frame and flattens it there
/// (`hero_stick_move_angle`); the kit's camera keeps a heading in its frame, so that
/// heading is flattened into his frame, with the camera's up making up what that loses
/// when it looks straight at the floor he walks on.
pub(crate) fn camera_yaw_in(turn: Quat, camera_yaw: f32) -> f32 {
    let flatten = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
    let forward = flatten(turn * facing(camera_yaw));
    let up = flatten(turn * Vec3::Y).normalize_or_zero();
    let heading = forward + up * (1.0 - forward.length()).max(0.0);
    if heading.length_squared() < 1e-8 {
        return camera_yaw;
    }
    yaw_of(heading)
}

/// The boots let go: his heading becomes the world's, and his frame takes up the
/// difference so he is drawn as he was, to right itself from there.
fn let_go(hero: &mut HeroMotion) {
    let facing_world = hero.frame * facing(hero.yaw);
    let flat = Vec3::new(facing_world.x, 0.0, facing_world.z);
    if flat.length_squared() < 1e-8 {
        return;
    }
    let yaw = yaw_of(flat);
    hero.frame =
        (hero.frame * Quat::from_rotation_y(hero.yaw) * Quat::from_rotation_y(yaw).inverse())
            .normalize();
    hero.yaw = yaw;
}

/// Turns his frame towards the normal of the floor along his down (`hero_frame_to_ground`):
/// the gap between his up and it is sprung from 0 each tick, the rate kept, and he turns
/// by the rate about the axis across them; about his feet on the ground, and about a
/// point above them in the air.
fn turn_to_floor(hero: &mut HeroMotion, profile: &HeroProfile, world: &dyn CollisionWorld) {
    let boots = &profile.gravity_boots;
    let up = up_of(hero);
    let normal = probe(hero, profile, world).map_or(Vec3::Y, |(_, hit)| hit.normal);
    let gap = up.angle_between(normal);
    let axis = up.cross(normal);
    if gap < 1e-5 || axis.length_squared() < 1e-12 {
        hero.frame_rate = 0.0;
        return;
    }
    let mut rate = hero.frame_rate.clamp(-gap, gap);
    rate += boots.turn.gain * gap - boots.turn.damping * rate;
    rate = rate.clamp(-gap, gap);
    hero.frame_rate = rate;
    let step = Quat::from_axis_angle(axis.normalize(), rate);
    hero.frame = (step * hero.frame).normalize();
    if hero.ground.is_none() {
        // The point `pivot` up stays where it was.
        hero.position += (up - up_of(hero)) * boots.pivot;
    }
}

/// Off magnetic floors his tilt springs back to upright (`hero_frame_update`, mode 0),
/// one spring on the angle he is turned by.
fn right_up(hero: &mut HeroMotion, profile: &HeroProfile) {
    if hero.frame == Quat::IDENTITY {
        hero.upright_rate = 0.0;
        return;
    }
    let boots = &profile.gravity_boots;
    let (axis, mut angle) = hero.frame.to_axis_angle();
    if angle > PI {
        angle -= TAU;
    }
    let angle = super::game_spring(
        angle,
        0.0,
        boots.upright,
        boots.upright_cap,
        &mut hero.upright_rate,
    );
    hero.frame = if angle == 0.0 {
        hero.upright_rate = 0.0;
        Quat::IDENTITY
    } else {
        Quat::from_axis_angle(axis, angle)
    };
}

impl HeroMotion {
    /// Turns everything kept of him in world space by `frame`: points, directions, and
    /// the take-off height, which is kept as a height above his feet.
    pub(crate) fn reframe(&mut self, frame: &Reframe) {
        let was = self.position.y;
        self.position = frame.point(self.position);
        self.take_off_height = self.position.y + (self.take_off_height - was);
        self.velocity = frame.dir(self.velocity);
        self.strafe_heading = frame.dir(self.strafe_heading);
        self.flip_direction = frame.dir(self.flip_direction);
        self.rail_offset = frame.dir(self.rail_offset);
        self.carry = frame.dir(self.carry);
        self.drift = frame.dir(self.drift);
        self.last_wall = self.last_wall.map(|normal| frame.dir(normal));
        if let Some(ground) = &mut self.ground {
            ground.normal = frame.dir(ground.normal);
        }
        if let Some(ledge) = &mut self.ledge {
            ledge.hang = frame.point(ledge.hang);
            ledge.lip = frame.point(ledge.lip);
            ledge.normal = frame.dir(ledge.normal);
        }
        if let Some(wall) = &mut self.wall {
            wall.normal = frame.dir(wall.normal);
        }
        if let Some(thrown) = &mut self.thrown {
            thrown.position = frame.point(thrown.position);
            thrown.direction = frame.dir(thrown.direction);
        }
        for strike in &mut self.strikes {
            strike.reframe(frame);
        }
        if let Some(clank) = &mut self.clank {
            clank.point = frame.point(clank.point);
            clank.normal = frame.dir(clank.normal);
        }
        if let Some(hook) = &mut self.hypershot.hook {
            hook.at = frame.point(hook.at);
        }
        if let Some(shock) = &mut self.hypershot.shock {
            shock.at = frame.point(shock.at);
        }
        self.gun.target = self.gun.target.map(|at| frame.point(at));
        self.attack.reframe(frame);
    }
}
