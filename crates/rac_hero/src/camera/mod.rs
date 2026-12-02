//! The hero's camera (PLAN.md P1.7), after UYA's and Deadlocked's (`docs/research/camera.md`).
//!
//! It runs in the simulation, because the hero reads the stick relative to the camera's
//! yaw, as in the games: what the camera did last tick decides where "forward" is this
//! tick.
//!
//! Each player's [`FollowCamera`] shows one of three cameras, chosen by the player's
//! [`CameraSetting`] and by what the hero does:
//! - **the follow camera** ([`follow`]) in third person: a drag camera that swings round
//!   behind the hero as he runs;
//! - **the look**: in third person, while the hero stands in [`HeroState::Look`], the free
//!   look at his eye;
//! - **the hero camera** for the lock-strafe and first-person settings: the free look
//!   ([`free_look`]), 6 u behind his eye or at it, which only the player turns. The
//!   first-person button gives first person in lock-strafe.
//!
//! Switching between them blends the shown camera from where it was ("Blending between
//! cameras"). [`CameraVolume`]s retune the follow camera while the hero is inside them.

use bevy::{math::ops, prelude::*};
use rac_input::{PlayerInput, PlayerInputs};
use rac_sim::SimTransform;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

mod follow;
mod free_look;
mod obstacles;
mod vertical;
mod volume;

pub use crate::profile::CameraSetting;
pub use volume::CameraVolume;

use crate::{
    CollisionScene, Hero, HeroBody, HeroTuning, LockOn,
    collision::CollisionWorld,
    controller::{
        HeroMotion, HeroState,
        boots::{FramedWorld, Reframe},
    },
    profile::{Blend as BlendProfile, CameraProfile, HeroProfile, Spring},
    stick::read_axes,
};
use follow::{FollowInput, Rig};
use free_look::{Aim, EyeMode, FreeLook};

/// The camera-speed option both games start with (0 to 100).
pub const DEFAULT_SPEED: f32 = 50.0;

/// Follows the hero of the same player slot.
#[derive(Component, Debug, Clone, PartialEq)]
#[require(rac_sim::SimId)]
pub struct FollowCamera {
    pub player: usize,
    /// The direction the camera faces, radians about +y; 0 looks down −z. The hero reads the
    /// stick relative to this.
    pub yaw: f32,
    /// Radians; negative looks down.
    pub pitch: f32,
    /// The player's camera setting; `None` takes the movement profile's default.
    pub setting: Option<CameraSetting>,
    /// The camera-speed option, 0 to 100.
    pub speed: f32,
    /// Its frame, upright unless the Gravity Boots turned the hero: its yaw and pitch are
    /// in it, and it runs in it (`camera.md`, "The camera's up and the Gravity Boots").
    pub frame: Quat,
    /// Its up, springing towards the hero's one component at a time, and the rates.
    up: Vec3,
    up_rate: Vec3,
    state: Option<CameraState>,
}

/// Which camera shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Follow,
    /// The third-person look. It shows the follow camera's view from the eye until its
    /// position blend is half done; then it is ready, and turns and turns the hero.
    Look {
        ready: bool,
    },
    /// The lock-strafe and first-person settings' free look.
    Hero,
}

#[derive(Debug, Clone, PartialEq)]
struct CameraState {
    rig: Rig,
    free: FreeLook,
    view: View,
    /// Ticks the hero has been in [`HeroState::Look`].
    look_ticks: u32,
    blend: Option<Blend>,
    /// What was shown last tick.
    shown: (Vec3, Quat),
    /// The volumes the hero is in, in the order he entered them.
    volumes: Vec<Entity>,
    /// The field of view, radians: the profile's (`unzoomed`), or springing to where a
    /// gun's zoom last asked.
    fov: f32,
    fov_rate: f32,
    fov_target: f32,
    fov_spring: Spring,
    unzoomed: f32,
}

impl FollowCamera {
    /// A camera for `player` that will start behind the hero, facing `yaw`.
    pub fn for_player(player: usize, yaw: f32) -> Self {
        Self {
            player,
            yaw,
            pitch: 0.0,
            setting: None,
            speed: DEFAULT_SPEED,
            frame: Quat::IDENTITY,
            up: Vec3::Y,
            up_rate: Vec3::ZERO,
            state: None,
        }
    }

    /// Its heading in the world, seen from above: [`FollowCamera::yaw`] is in its frame.
    pub fn world_yaw(&self) -> f32 {
        if self.frame == Quat::IDENTITY {
            self.yaw
        } else {
            crate::controller::boots::camera_yaw_in(self.frame, self.yaw)
        }
    }

    /// Springs its up towards the hero's (0x3F2CC8), carrying its frame along; back
    /// upright, the frame's turn about the up goes into its headings, so it ends exactly
    /// upright.
    fn turn_up(&mut self, hero: &HeroMotion, profile: &CameraProfile) {
        let wanted = hero.up();
        if self.frame == Quat::IDENTITY && wanted == Vec3::Y {
            return;
        }
        // Straight across, the springs would pass through nothing: start them round.
        let target = if self.up.dot(wanted) < -0.98 {
            wanted + Vec3::splat(0.2)
        } else {
            wanted
        };
        let gain = profile.up_spring;
        let up = Vec3::new(
            spring(self.up.x, target.x, gain, &mut self.up_rate.x),
            spring(self.up.y, target.y, gain, &mut self.up_rate.y),
            spring(self.up.z, target.z, gain, &mut self.up_rate.z),
        )
        .normalize_or(wanted);
        let was = self.frame * Vec3::Y;
        self.frame = (Quat::from_rotation_arc(was, up) * self.frame).normalize();
        self.up = up;
        if hero.frame == Quat::IDENTITY && up.y > 1.0 - 1e-6 {
            let ahead = self.frame * Vec3::NEG_Z;
            let turn = ops::atan2(-ahead.x, -ahead.z);
            self.frame = Quat::IDENTITY;
            self.up = Vec3::Y;
            self.up_rate = Vec3::ZERO;
            self.yaw = wrap(self.yaw + turn);
            if let Some(state) = &mut self.state {
                state.add_yaw(turn);
            }
        }
    }

    pub fn with_setting(mut self, setting: CameraSetting) -> Self {
        self.setting = Some(setting);
        self
    }

    /// The setting in force with `profile`.
    pub fn setting_with(&self, profile: &CameraProfile) -> CameraSetting {
        self.setting.unwrap_or(profile.default_setting)
    }

    /// Whether the camera is at the hero's eye, so his model is in the way.
    pub fn is_first_person(&self) -> bool {
        self.state.as_ref().is_some_and(|state| match state.view {
            View::Follow => false,
            View::Look { ready } => ready,
            View::Hero => state.free.mode == EyeMode::FirstPerson,
        })
    }

    /// Whether the camera looks where the hero does in [`HeroState::Look`], so the look
    /// turns him with it: in the lock-strafe and first-person settings always, in third
    /// person once the look has blended half way in (UYA's 0x1A71C5).
    pub fn look_ready(&self) -> bool {
        self.state.as_ref().is_none_or(|state| match state.view {
            View::Follow => false,
            View::Look { ready } => ready,
            View::Hero => true,
        })
    }

    /// The free look's target weight (UYA's +0xB0, `weapons.md`, "Aim indicators"): 1 for
    /// a target under the view's ray, falling to 0 at the aim assist's cone, and 0 with
    /// none or outside the free look. Crosshairs turn red by it.
    pub fn target_weight(&self) -> f32 {
        self.state.as_ref().map_or(0.0, |state| match state.view {
            View::Follow => 0.0,
            View::Look { .. } | View::Hero => state.free.weight(),
        })
    }

    /// How far a gun's zoom narrows the view: the tangent of the field of view's half-angle
    /// over the profile's, 1 unzoomed. [`zoom_projections`] narrows the camera's own
    /// field of view by it.
    pub fn zoom(&self) -> f32 {
        self.state.as_ref().map_or(1.0, |state| {
            ops::tan(state.fov / 2.0) / ops::tan(state.unzoomed / 2.0)
        })
    }

    /// Where the camera rests, and how it is turned, for a hero standing at `feet` with
    /// the camera facing `self.yaw`.
    pub fn placement(&self, feet: Vec3, profile: &CameraProfile) -> (Vec3, Quat) {
        let free = &profile.free_look;
        let forward = view_direction(self.yaw, 0.0);
        match self.setting_with(profile) {
            CameraSetting::ThirdPerson => {
                let position =
                    feet + Vec3::Y * profile.height + arm(self.yaw, 0.0, profile.distance);
                let aim = feet + Vec3::Y * profile.look_height;
                (position, look_rotation(aim - position))
            }
            CameraSetting::LockStrafe => (
                feet + Vec3::Y * free.eye_lock_strafe - forward * free.offset,
                look_rotation(forward),
            ),
            CameraSetting::FirstPerson => (
                feet + Vec3::Y * free.eye_first_person,
                look_rotation(forward),
            ),
        }
    }

    /// One tick: picks the camera to show, runs it in its frame and blends to it.
    /// Returns where the camera goes and how it turns.
    #[allow(clippy::too_many_arguments)]
    fn tick(
        &mut self,
        hero: &HeroMotion,
        input: &PlayerInput,
        lock: Option<Vec3>,
        targets: &[(Entity, Vec3)],
        volumes: &[(Entity, &CameraVolume, &Transform)],
        profile: &HeroProfile,
        world: &dyn CollisionWorld,
    ) -> (Vec3, Quat) {
        self.turn_up(hero, &profile.camera);
        if self.frame == Quat::IDENTITY {
            return self.tick_upright(hero, input, lock, targets, volumes, profile, world);
        }
        // Turned: everything goes into its frame about the hero's feet, as his own step
        // does (`crate::controller::boots`), and comes back out.
        let turn = self.frame;
        let pivot = hero.position;
        let into = Reframe::into(turn, pivot);
        let out = Reframe::out_of(turn, pivot);
        let mut local = hero.clone();
        local.reframe(&into);
        local.frame = turn.inverse() * hero.frame;
        if let Some(state) = &mut self.state {
            state.reframe(&into, hero.position.y, local.position.y);
        }
        let lock = lock.map(|at| into.point(at));
        let targets: Vec<_> = targets
            .iter()
            .map(|&(entity, at)| (entity, into.point(at)))
            .collect();
        let placed: Vec<Transform> = volumes
            .iter()
            .map(|(_, _, transform)| Transform {
                translation: into.point(transform.translation),
                rotation: into.turn() * transform.rotation,
                scale: transform.scale,
            })
            .collect();
        let volumes: Vec<_> = volumes
            .iter()
            .zip(&placed)
            .map(|(&(entity, volume, _), transform)| (entity, volume, transform))
            .collect();
        let framed = FramedWorld::new(world, turn, pivot);
        let (position, rotation) =
            self.tick_upright(&local, input, lock, &targets, &volumes, profile, &framed);
        if let Some(state) = &mut self.state {
            state.reframe(&out, local.position.y, hero.position.y);
        }
        (out.point(position), (turn * rotation).normalize())
    }

    /// [`FollowCamera::tick`] in its own frame.
    #[allow(clippy::too_many_arguments)]
    fn tick_upright(
        &mut self,
        hero: &HeroMotion,
        input: &PlayerInput,
        lock: Option<Vec3>,
        targets: &[(Entity, Vec3)],
        volumes: &[(Entity, &CameraVolume, &Transform)],
        profile: &HeroProfile,
        world: &dyn CollisionWorld,
    ) -> (Vec3, Quat) {
        let camera = &profile.camera;
        let setting = self.setting_with(camera);
        let speed = self.speed;
        let start_yaw = self.yaw;
        let state = self
            .state
            .get_or_insert_with(|| CameraState::new(hero, start_yaw, setting, profile));
        let stick = read_axes(input.look_stick, &profile.stick);
        let mouse = input.look_radians();
        let aim = Aim {
            targets,
            velocity: hero.velocity,
            tick: crate::controller::TICK,
            pushed: input.look_stick != [0, 0] || input.move_stick != [0, 0],
            world,
        };
        let looking = hero.state == HeroState::Look;
        state.look_ticks = if looking { state.look_ticks + 1 } else { 0 };
        let blends = &camera.blends;

        // A gun's zoom: the field of view springs to where it last asked.
        if let Some(zoom) = hero.gun.zoom {
            state.fov_target = zoom.fov;
            state.fov_spring = zoom.spring;
        }
        state.fov = spring(
            state.fov,
            state.fov_target,
            state.fov_spring,
            &mut state.fov_rate,
        );
        state.free.zoom = state.fov / state.unzoomed;

        // Which camera shows, and which free-look view.
        let view = match setting {
            CameraSetting::ThirdPerson
                if looking
                    && (matches!(state.view, View::Look { .. })
                        || state.look_ticks >= blends.look_lead_ticks) =>
            {
                match state.view {
                    View::Look { ready } => View::Look { ready },
                    _ => View::Look { ready: false },
                }
            }
            CameraSetting::ThirdPerson => View::Follow,
            _ => View::Hero,
        };
        let eye_mode = match setting {
            CameraSetting::ThirdPerson => EyeMode::Off,
            CameraSetting::LockStrafe
                if looking && state.look_ticks >= camera.free_look.first_person_lead_ticks =>
            {
                EyeMode::FirstPerson
            }
            CameraSetting::LockStrafe => EyeMode::LockStrafe,
            CameraSetting::FirstPerson => EyeMode::FirstPerson,
        };
        state.switch(view, eye_mode, hero, profile);
        if state.view == View::Hero
            && eye_mode == EyeMode::FirstPerson
            && setting == CameraSetting::LockStrafe
            && camera.free_look.hold_resets_limits
        {
            // UYA sets first person afresh every tick the button is held.
            state.free.set_limits(&camera.free_look);
        }

        // Run the camera that shows.
        let target = match state.view {
            View::Follow => {
                let steer = looking.then_some((hero.yaw, blends.look_steer));
                let volume = volume::settings(&mut state.volumes, hero.position, volumes);
                let input = FollowInput {
                    stick,
                    mouse,
                    speed,
                    lock,
                    steer,
                    volume,
                };
                let (position, _) = follow::step(&mut state.rig, hero, &input, profile, world);
                (position, turn(state.rig.view))
            }
            View::Look { ready } => {
                if ready {
                    // Once ready, the position blend ends and the camera is at the eye.
                    if let Some(blend) = &mut state.blend {
                        blend.position = 1.0;
                    }
                    let free = &camera.free_look;
                    let stick =
                        look_stick(stick, read_axes(input.move_stick, &profile.stick), free);
                    state.free.turn(stick, mouse, speed, free, Some(&aim));
                }
                state.free.place(&camera.free_look, world)
            }
            View::Hero => {
                state
                    .free
                    .turn(stick, mouse, speed, &camera.free_look, Some(&aim));
                state.free.place(&camera.free_look, world)
            }
        };
        state.free.update_eye(hero, &camera.free_look, world);

        let shown = match state.blend.as_mut().and_then(|blend| blend.apply(target)) {
            Some(shown) => shown,
            None => {
                state.blend = None;
                target
            }
        };
        if let View::Look { ready: false } = state.view
            && state
                .blend
                .as_ref()
                .is_none_or(|blend| blend.position >= 0.5)
        {
            state.view = View::Look { ready: true };
            state.free.set_mode(EyeMode::FirstPerson, &camera.free_look);
        }
        state.shown = shown;
        let (yaw, pitch) = view_angles(target.1 * Vec3::NEG_Z);
        self.yaw = yaw;
        self.pitch = pitch;
        shown
    }
}

impl CameraState {
    /// Turns what it keeps in world space by `frame`, its heights kept as heights above
    /// the hero, who is at `from_y` before and `to_y` after.
    fn reframe(&mut self, frame: &Reframe, from_y: f32, to_y: f32) {
        self.rig.reframe(frame, from_y, to_y);
        self.free.reframe(frame, from_y, to_y);
        self.shown = (frame.point(self.shown.0), frame.turn() * self.shown.1);
        if let Some(blend) = &mut self.blend {
            blend.from = (frame.point(blend.from.0), frame.turn() * blend.from.1);
        }
    }

    /// Turns its headings by `turn` about the up.
    fn add_yaw(&mut self, turn: f32) {
        self.rig.add_yaw(turn);
        self.free.add_yaw(turn);
    }

    fn new(hero: &HeroMotion, yaw: f32, setting: CameraSetting, profile: &HeroProfile) -> Self {
        let rig = Rig::behind(hero, yaw, &profile.camera);
        let mut free = FreeLook::new(hero, yaw, &profile.camera.free_look);
        let view = match setting {
            CameraSetting::ThirdPerson => View::Follow,
            CameraSetting::LockStrafe => {
                free.set_mode(EyeMode::LockStrafe, &profile.camera.free_look);
                View::Hero
            }
            CameraSetting::FirstPerson => {
                free.set_mode(EyeMode::FirstPerson, &profile.camera.free_look);
                View::Hero
            }
        };
        Self {
            shown: (rig.camera, look_rotation(view_direction(yaw, 0.0))),
            rig,
            free,
            view,
            look_ticks: 0,
            blend: None,
            volumes: Vec::new(),
            fov: profile.camera.fov,
            fov_rate: 0.0,
            fov_target: profile.camera.fov,
            fov_spring: Spring {
                gain: 0.0,
                damping: 0.0,
            },
            unzoomed: profile.camera.fov,
        }
    }

    /// Changes the camera shown to `view`, and the free look to `eye_mode`, starting the
    /// blends the games start (`camera.md`, "Which camera mode shows it").
    fn switch(&mut self, view: View, eye_mode: EyeMode, hero: &HeroMotion, profile: &HeroProfile) {
        let camera = &profile.camera;
        let blends = &camera.blends;
        let free = &camera.free_look;
        let from = self.view;
        let entering_free = from == View::Follow && view != View::Follow;
        if entering_free {
            // The free look starts out looking the way the shown camera does.
            let (yaw, pitch) = view_angles(self.shown.1 * Vec3::NEG_Z);
            self.free.look_along(yaw, pitch, free);
        }
        match (from, view) {
            (View::Follow, View::Look { .. }) => {
                self.free.set_mode(EyeMode::Off, free);
                self.blend = Some(Blend::new(self.shown, blends.into_look));
            }
            (View::Look { .. }, View::Follow) => {
                // Leaving before its own blend is done cuts back.
                self.blend = match self.blend {
                    Some(_) => None,
                    None => Some(Blend::new(self.shown, blends.out_of_look)),
                };
                self.free.set_mode(EyeMode::Off, free);
                let off = wrap(self.rig.arm_yaw - hero.yaw).abs();
                if off >= blends.look_reset_degrees.to_radians() {
                    self.rig = Rig::behind(hero, hero.yaw, camera);
                }
            }
            (View::Follow | View::Look { .. }, View::Hero) => {
                self.free.set_mode(eye_mode, free);
                self.blend = Some(Blend::new(self.shown, blends.into_lock_strafe));
            }
            (View::Hero, View::Follow | View::Look { .. }) => {
                self.free.set_mode(EyeMode::Off, free);
                self.rig = Rig::behind(hero, self.free.yaw, camera);
                self.blend = Some(Blend::new(self.shown, blends.out_of_lock_strafe));
            }
            _ => {}
        }
        if from == View::Hero && view == View::Hero && self.free.mode != eye_mode {
            // First person cuts in; going back to lock-strafe blends.
            self.blend = match eye_mode {
                EyeMode::FirstPerson => None,
                _ => Some(Blend::new(self.shown, blends.out_of_first_person)),
            };
            self.free.set_mode(eye_mode, free);
        }
        self.view = view;
    }
}

/// The free look's stick in the third-person look: each axis the further pushed of the
/// two sticks', and nothing under the threshold (UYA 0x410B08, with free-look flag 0).
fn look_stick(look: Vec2, movement: Vec2, profile: &crate::profile::FreeLookProfile) -> Vec2 {
    let pick = |a: f32, b: f32| if b.abs() > a.abs() { b } else { a };
    let stick = Vec2::new(pick(look.x, movement.x), pick(look.y, movement.y));
    if stick.length() < profile.look_stick_threshold {
        Vec2::ZERO
    } else {
        stick
    }
}

/// A blend of the shown camera from where it was to the camera now running (`camera.md`,
/// "Blending between cameras"): position by `lerp` and rotation by `slerp`, each eased by
/// `(1 − cos πt) / 2`, t moving `rate` a tick.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Blend {
    from: (Vec3, Quat),
    position: f32,
    rotation: f32,
    rate: f32,
}

impl Blend {
    fn new(from: (Vec3, Quat), profile: BlendProfile) -> Self {
        Self {
            from,
            position: profile.start,
            rotation: profile.start,
            rate: profile.rate,
        }
    }

    /// What shows this tick, or `None` once the blend is over: the tick after both
    /// progresses reach 1.
    fn apply(&mut self, to: (Vec3, Quat)) -> Option<(Vec3, Quat)> {
        if self.position >= 1.0 && self.rotation >= 1.0 {
            return None;
        }
        let shown = (
            self.from.0.lerp(to.0, cosine_ease(self.position)),
            self.from.1.slerp(to.1, cosine_ease(self.rotation)),
        );
        self.position = (self.position + self.rate).min(1.0);
        self.rotation = (self.rotation + self.rate).min(1.0);
        Some(shown)
    }
}

fn cosine_ease(t: f32) -> f32 {
    (1.0 - ops::cos(PI * t.clamp(0.0, 1.0))) / 2.0
}

/// The arm with the given yaw, tilt and length.
fn arm(yaw: f32, tilt: f32, length: f32) -> Vec3 {
    let horizontal = ops::cos(tilt) * length;
    Vec3::new(
        ops::sin(yaw) * horizontal,
        ops::sin(tilt) * length,
        ops::cos(yaw) * horizontal,
    )
}

/// The direction a camera with this yaw and pitch looks along.
fn view_direction(yaw: f32, pitch: f32) -> Vec3 {
    -arm(yaw, -pitch, 1.0)
}

fn look_rotation(direction: Vec3) -> Quat {
    turn(view_angles(direction))
}

/// A camera's turn from its yaw and pitch.
fn turn((yaw, pitch): (f32, f32)) -> Quat {
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0)
}

/// The yaw and pitch of a camera looking along `direction`.
fn view_angles(direction: Vec3) -> (f32, f32) {
    let horizontal = Vec2::new(direction.x, direction.z).length();
    (
        ops::atan2(-direction.x, -direction.z),
        ops::atan2(direction.y, horizontal),
    )
}

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// The field of view a [`FollowCamera`]'s projection had unzoomed, which
/// [`zoom_projections`] keeps to zoom from.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct UnzoomedFov(pub f32);

/// Narrows each follow camera's perspective by its [`FollowCamera::zoom`], keeping the
/// projection's own field of view (which needn't be the game's) as the unzoomed one.
pub(crate) fn zoom_projections(
    mut commands: Commands,
    mut cameras: Query<(Entity, &FollowCamera, &mut Projection, Option<&UnzoomedFov>)>,
) {
    for (entity, camera, mut projection, unzoomed) in &mut cameras {
        let Projection::Perspective(perspective) = projection.as_ref() else {
            continue;
        };
        let unzoomed = match unzoomed {
            Some(unzoomed) => unzoomed.0,
            None => {
                commands.entity(entity).insert(UnzoomedFov(perspective.fov));
                perspective.fov
            }
        };
        let fov = 2.0 * ops::atan(ops::tan(unzoomed / 2.0) * camera.zoom());
        if perspective.fov != fov
            && let Projection::Perspective(perspective) = projection.as_mut()
        {
            perspective.fov = fov;
        }
    }
}

fn approach(value: f32, target: f32, step: f32) -> f32 {
    if value < target {
        (value + step).min(target)
    } else {
        (value - step).max(target)
    }
}

/// One tick of the games' spring: the rate gains `gain × error`, loses `damping × rate`,
/// and never carries the value past the target.
fn spring(value: f32, target: f32, spring: Spring, rate: &mut f32) -> f32 {
    let error = target - value;
    *rate += spring.gain * error - spring.damping * *rate;
    *rate = rate.clamp(-error.abs(), error.abs());
    value + *rate
}

/// [`spring`] for an angle, the short way round.
fn angle_spring(value: f32, target: f32, spring: Spring, rate: &mut f32) -> f32 {
    let error = wrap(target - value);
    *rate += spring.gain * error - spring.damping * *rate;
    *rate = rate.clamp(-error.abs(), error.abs());
    wrap(value + *rate)
}

fn lerp_spring(a: Spring, b: Spring, t: f32) -> Spring {
    Spring {
        gain: a.gain + (b.gain - a.gain) * t,
        damping: a.damping + (b.damping - a.damping) * t,
    }
}

/// The games' speed-up-and-brake mover (UYA 0x445300): `speed` heads for the most that
/// still stops in time, speeding up by `accel` a tick up to `max`, and brakes by `brake`
/// to arrive; a speed the wrong way brakes first.
fn ease_to(value: &mut f32, speed: &mut f32, target: f32, accel: f32, brake: f32, max: f32) {
    let error = target - *value;
    if *speed == 0.0 && error == 0.0 {
        return;
    }
    if *speed * error < 0.0 {
        *speed -= brake.copysign(*speed);
        *value += *speed;
        return;
    }
    let distance = error.abs();
    let stopping = *speed * *speed / brake * 0.5;
    if distance < stopping {
        let rate = if stopping < distance + speed.abs() {
            brake
        } else {
            brake * 1.1
        };
        *speed = approach(*speed, 0.0, rate);
    } else {
        let most = ops::sqrt(2.0 * brake * distance).min(max).copysign(error);
        *speed = approach(*speed, most, accel);
    }
    if distance <= speed.abs() {
        *value = target;
    } else {
        *value += *speed;
    }
}

/// How far a locked-on target turns the arm this tick (UYA 0x3E42C0, 0x3E7168): as a
/// right stick pushed by `2x − x²` of the way, where x is the arm's angle off the line
/// behind the hero from the target in right angles, at a speed that ramps up from nothing.
fn lock_turn(
    arm_yaw: f32,
    from: Vec3,
    target: Vec3,
    lock_ticks: u32,
    profile: &CameraProfile,
) -> f32 {
    let to = target - from;
    if Vec2::new(to.x, to.z).length() < 1e-4 || profile.lock_ramp_ticks == 0 {
        return 0.0;
    }
    let speed = profile.lock_turn * lock_ticks as f32 / profile.lock_ramp_ticks as f32;
    // The camera looks along −arm, so behind the hero means the arm points away from it.
    steer_turn(arm_yaw, ops::atan2(-to.x, -to.z), speed)
}

/// The games' steer (`camera_steer_to`, 0x3E7168): turns a view yaw towards `towards` as a
/// stick pushed `2x − x²` of the way would at `speed`, x being the angle left in right
/// angles.
fn steer_turn(yaw: f32, towards: f32, speed: f32) -> f32 {
    let off = wrap(towards - yaw);
    let x = off.abs() / FRAC_PI_2;
    let push = (2.0 * x - x * x).min(1.0);
    off.signum() * push * speed
}

pub(crate) fn follow(
    inputs: Res<PlayerInputs>,
    tuning: Res<HeroTuning>,
    scene: Res<CollisionScene>,
    heroes: Query<(&Hero, &HeroBody, Option<&LockOn>)>,
    // Disjoint from the cameras, whose `SimTransform`s this system writes.
    targets: Query<crate::TargetItem, Without<FollowCamera>>,
    volumes: Query<(Entity, &rac_sim::SimId, &CameraVolume, &Transform)>,
    mut cameras: Query<(&mut FollowCamera, &mut SimTransform)>,
) {
    let profile = &tuning.0;
    let targets = crate::aim_targets(&targets);
    let mut volumes: Vec<_> = volumes.iter().collect();
    volumes.sort_by_key(|(_, id, ..)| **id);
    let volumes: Vec<_> = volumes
        .into_iter()
        .map(|(entity, _, volume, transform)| (entity, volume, transform))
        .collect();
    for (mut camera, mut transform) in &mut cameras {
        let Some((_, body, lock)) = heroes
            .iter()
            .find(|(hero, ..)| hero.player == camera.player)
        else {
            continue;
        };
        let lock = lock.and_then(LockOn::target_point);
        let input = inputs.get(camera.player);
        let (position, rotation) =
            camera.tick(&body.0, &input, lock, &targets, &volumes, profile, &scene.0);
        transform.translation = position;
        transform.rotation = rotation;
    }
}

#[cfg(test)]
mod tests;
