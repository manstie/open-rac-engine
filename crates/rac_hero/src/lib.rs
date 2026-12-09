//! The hero kit's player character (PLAN.md P1.5): a kinematic capsule that moves like
//! Ratchet in R&C3/UYA, from numbers read in the games' code
//! (`docs/research/hero-controller.md`).
//!
//! - [`controller::step`] is the whole controller as one pure function; the plugin runs it
//!   for every [`Hero`] each tick in `rac_sim::SimSet::Hero`.
//! - Solid geometry comes from [`Collider`] components, with an optional [`Material`],
//!   gathered into a [`CollisionScene`] each tick, together with [`GrindRail`]s and
//!   [`Water`]. The controller itself only sees the narrow [`CollisionWorld`] interface.
//! - [`HeroTuning`] holds the movement profile, UYA NTSC-U's unless the app sets another,
//!   such as Deadlocked's ([`HeroProfile::dl`]); the games differ only in its numbers.
//! - Health, hits ([`HurtHero`]), death and [`Checkpoint`]s are handled here, around the
//!   controller; [`HeroRespawned`] says when a hero is brought back. UYA's
//!   [`HelpMeasure`] counts the deaths by checkpoint and scales the hits.
//! - The wrench's attacks turn to [`AimTarget`]s, and what they can hit each tick is in
//!   [`HeroMotion::strikes`] for the game's combat code (`rac_combat`) to test.
//! - [`FollowCamera`] is the hero's camera (P1.7): UYA's third-person follow camera, or
//!   the free-look camera behind the lock-strafe and first-person settings
//!   ([`CameraSetting`]), with [`CameraVolume`]s that retune it.
//! - Strafing faces the camera; with a gamepad, [`LockOn`] holds a target that the camera
//!   turns to.
//! - The game's weapons code says what is in his hand and whether it fires through
//!   [`GunHand`] (`HeroMotion::gun`), which changes how he walks, strafes and jumps.

pub mod camera;
pub mod collision;
pub mod controller;
pub mod gun;
pub mod help;
pub mod lock_on;
pub mod motor;
pub mod profile;
pub mod rail;
pub mod stick;
pub mod water;

use bevy::prelude::*;
use rac_input::{LocalPlayer, PadLayout, PlayerInputs};
use rac_sim::{
    PreviousSimTransform, RollbackApp, ShownMessageApp, SimId, SimMessageApp, SimMessageReader,
    SimSet, SimTransform,
};

pub use camera::{CameraSetting, CameraVolume, FollowCamera, UnzoomedFov};
pub use collision::{
    BodyMotion, BodyPlacement, Carry, Collider, CollisionWorld, Material, ParryWorld, SwingTarget,
    SwingTargetKind,
};
pub use controller::{
    Abilities, AttackBlend, Clank, HeroMotion, HeroState, Hook, Hypershot, JumpKind, LandedJump,
    Ledge, Shock, ShockStage, Side, StrafeSide, Strike, StrikeShape, SwingBeat, ThrownWrench,
};
pub use gun::{GunArm, GunHand, GunPose, Hold, Shield, WhipHand, Zoom};
pub use help::HelpMeasure;
pub use lock_on::LockOn;
pub use profile::HeroProfile;
pub use rail::{GrindRail, RailGap, RailKind};
pub use water::Water;

/// A player-controlled hero.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(SimTransform, LockOn, SimId)]
pub struct Hero {
    /// The `PlayerInputs` slot that steers him.
    pub player: usize,
    /// Where he comes back after dying or falling out of the level. Reaching a
    /// [`Checkpoint`] moves it.
    pub spawn: Vec3,
    pub spawn_yaw: f32,
    /// The level's kill height: under it, with air below him, he falls out of the level
    /// and comes back at `spawn` ([`FallOutProfile`](profile::FallOutProfile)).
    pub respawn_below: f32,
}

/// Something the hero's attacks turn to, `height` above the entity's position (its
/// `SimTransform` if it moves in the simulation, otherwise its `Transform`).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(SimId)]
pub struct AimTarget {
    pub height: f32,
}

/// The controller's state for a [`Hero`].
#[derive(Component, Debug, Clone, PartialEq)]
pub struct HeroBody(pub HeroMotion);

/// A hero's health: UYA's nanotech.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Health {
    pub current: u32,
    pub max: u32,
}

impl Health {
    pub fn full(max: u32) -> Self {
        Self { current: max, max }
    }
}

/// Reaching this box makes its position the hero's spawn point. The box is centred on the
/// entity's `Transform`, and the hero comes back standing at that point.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(SimId)]
pub struct Checkpoint {
    pub half_extents: Vec3,
    pub spawn_yaw: f32,
}

/// Hurts the hero of `player`: takes `damage` and knocks him back with `knockback` (u/s).
/// Ignored while he is still safe from the last hit.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct HurtHero {
    pub player: usize,
    pub damage: u32,
    pub knockback: Vec3,
}

/// The hero of `player` was brought back after a death or a fall out of the level, healed,
/// at his spawn. UYA's level fades the screen in from black over the next 8 frames
/// (`hero-controller.md`, "Getting hit and dying").
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeroRespawned {
    pub player: usize,
}

/// The movement profile every hero uses. Replacing it changes how the heroes move from
/// the next tick.
#[derive(Resource, Debug, Clone)]
pub struct HeroTuning(pub HeroProfile);

impl Default for HeroTuning {
    fn default() -> Self {
        Self(HeroProfile::uya())
    }
}

/// Every [`Collider`] in the world, as the controller sees it this tick. The guns read it
/// before the heroes rebuild it, so it carries from one tick to the next and is rolled back.
#[derive(Resource, Debug, Default, Clone)]
pub struct CollisionScene(pub ParryWorld);

/// What a new hero needs: spawn it, then add a model.
pub fn hero_bundle(
    player: usize,
    spawn: Vec3,
    spawn_yaw: f32,
    respawn_below: f32,
    profile: &HeroProfile,
) -> impl Bundle {
    (
        Hero {
            player,
            spawn,
            spawn_yaw,
            respawn_below,
        },
        HeroBody(HeroMotion::new(spawn, spawn_yaw)),
        Health::full(profile.hit.max_health),
        SimTransform::from_translation(spawn).with_rotation(Quat::from_rotation_y(spawn_yaw)),
    )
}

pub struct HeroPlugin;

impl Plugin for HeroPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HeroTuning>()
            .init_resource::<CollisionScene>()
            .init_resource::<HelpMeasure>()
            .add_sim_message::<HurtHero>()
            .add_shown_message::<HeroRespawned>()
            .roll_back_component::<Hero>()
            .roll_back_component::<HeroBody>()
            .roll_back_component_hashed::<Health>(|health, hasher| {
                std::hash::Hash::hash(&(health.current, health.max), hasher);
            })
            .roll_back_component::<LockOn>()
            .roll_back_component::<FollowCamera>()
            // Taken off an enemy while it is down.
            .roll_back_component::<AimTarget>()
            .roll_back_resource::<HelpMeasure>()
            .roll_back_resource::<CollisionScene>()
            .add_systems(
                FixedUpdate,
                (
                    count_level_ticks,
                    gather_colliders,
                    move_heroes,
                    lock_on_targets,
                    reach_checkpoints,
                )
                    .chain()
                    .in_set(SimSet::Hero),
            )
            .add_systems(FixedUpdate, camera::follow.in_set(SimSet::Camera))
            .add_systems(Update, (camera::zoom_projections, lay_out_pad));
    }
}

/// Moves the pad's buttons as UYA does while this machine's player has the lock-strafe or
/// first-person camera ([`PadLayout`]): it follows the setting, not the view in use, as
/// UYA's `pad_button_for` (0x45E3B8) reads the option.
fn lay_out_pad(
    local: Option<Res<LocalPlayer>>,
    tuning: Res<HeroTuning>,
    cameras: Query<&FollowCamera>,
    layout: Option<ResMut<PadLayout>>,
) {
    let (Some(local), Some(mut layout)) = (local, layout) else {
        return;
    };
    let setting = cameras
        .iter()
        .find(|camera| camera.player == local.0)
        .map(|camera| camera.setting_with(&tuning.0.camera));
    layout.set_if_neq(match setting {
        Some(CameraSetting::LockStrafe | CameraSetting::FirstPerson) => PadLayout::GunCameras,
        Some(CameraSetting::ThirdPerson) | None => PadLayout::Standard,
    });
}

/// Rebuilds the [`CollisionScene`] from every [`Collider`], [`GrindRail`] (rails in world
/// space), [`Water`] and [`SwingTarget`] (placed by their `SimTransform`, or else their
/// `Transform`) and [`AimTarget`]. Colliders with a
/// `SimTransform` may move and turn, and the hero rides them as their [`Carry`] says;
/// others are placed by their `Transform`. They are ordered by `SimId` so every peer
/// builds the same list.
fn gather_colliders(
    colliders: Query<(
        &SimId,
        &Collider,
        &Transform,
        Option<&Material>,
        Option<&Carry>,
        Option<(&SimTransform, &PreviousSimTransform)>,
    )>,
    rails: Query<(&SimId, &GrindRail)>,
    water: Query<(&SimId, &Water, &Transform)>,
    swing_targets: Query<(&SimId, &SwingTarget, &Transform, Option<&SimTransform>)>,
    targets: Query<TargetItem>,
    mut scene: ResMut<CollisionScene>,
) {
    scene.0.set_targets(
        aim_targets(&targets)
            .into_iter()
            .map(|(_, at)| at)
            .collect(),
    );
    let mut water_list: Vec<(SimId, water::WaterVolume)> = water
        .iter()
        .map(|(id, water, transform)| {
            (
                *id,
                water::WaterVolume::new(transform.translation, water.half_extents),
            )
        })
        .collect();
    water_list.sort_by_key(|(id, _)| *id);
    scene
        .0
        .set_water(water_list.into_iter().map(|(_, volume)| volume).collect());
    let mut swing_list: Vec<(SimId, SwingTarget)> = swing_targets
        .iter()
        .map(|(id, target, transform, simulated)| {
            // A simulated target (a Dynamo platform) is where the simulation put it, not
            // where it is drawn between ticks.
            let position = simulated.map_or(transform.translation, |at| at.translation);
            (
                *id,
                SwingTarget {
                    position,
                    ..*target
                },
            )
        })
        .collect();
    swing_list.sort_by_key(|(id, _)| *id);
    scene
        .0
        .set_swing_targets(swing_list.into_iter().map(|(_, target)| target).collect());
    let mut rail_list: Vec<(SimId, GrindRail)> =
        rails.iter().map(|(id, rail)| (*id, rail.clone())).collect();
    rail_list.sort_by_key(|(id, _)| *id);
    scene
        .0
        .set_rails(rail_list.into_iter().map(|(_, rail)| rail).collect());
    let mut bodies: Vec<(SimId, BodyPlacement)> = colliders
        .iter()
        .map(|(id, collider, transform, material, carry, simulated)| {
            let material = material.copied().unwrap_or_default();
            let carry = carry.copied().unwrap_or_default();
            let placement = match simulated {
                Some((current, previous)) => BodyPlacement {
                    collider: *collider,
                    translation: current.translation,
                    rotation: current.rotation,
                    motion: current.translation - previous.0.translation,
                    turn: turn_between(previous.0.rotation, current.rotation),
                    material,
                    carry,
                },
                None => BodyPlacement {
                    material,
                    carry,
                    ..BodyPlacement::fixed(*collider, transform.translation, transform.rotation)
                },
            };
            (*id, placement)
        })
        .collect();
    bodies.sort_by_key(|(id, _)| *id);
    let placements: Vec<BodyPlacement> = bodies.into_iter().map(|(_, body)| body).collect();
    scene.0.set_bodies(&placements);
}

/// The turn from `before` to `after`, exactly none when they are the same, so a body that
/// only slides doesn't turn the hero by rounding.
fn turn_between(before: Quat, after: Quat) -> Quat {
    if before == after {
        Quat::IDENTITY
    } else {
        (after * before.inverse()).normalize()
    }
}

fn move_heroes(
    inputs: Res<PlayerInputs>,
    tuning: Res<HeroTuning>,
    scene: Res<CollisionScene>,
    cameras: Query<&FollowCamera>,
    mut help: ResMut<HelpMeasure>,
    mut hurts: SimMessageReader<HurtHero>,
    mut respawned: MessageWriter<HeroRespawned>,
    mut heroes: Query<(
        &Hero,
        &mut HeroBody,
        &mut Health,
        &mut SimTransform,
        &mut PreviousSimTransform,
    )>,
) {
    let profile = &tuning.0;
    let mut heroes: Vec<_> = heroes.iter_mut().collect();
    heroes.sort_by_key(|(hero, ..)| hero.player);

    for hurt in hurts.read() {
        if let Some((_, body, health, ..)) = heroes
            .iter_mut()
            .find(|(hero, ..)| hero.player == hurt.player)
        {
            let factor = help.damage_factor(hurt.player, profile.hit.help.as_ref());
            hurt_hero(
                &mut body.0,
                health,
                hurt.damage,
                Some(hurt.knockback),
                factor,
                profile,
            );
        }
    }

    for (hero, mut body, mut health, mut transform, mut previous) in heroes {
        let camera = cameras.iter().find(|camera| camera.player == hero.player);
        let camera_yaw = camera.map_or(0.0, |camera| camera.yaw);
        // Its yaw is in its frame, which the Gravity Boots may have turned.
        body.0.camera_frame = camera.map_or(Quat::IDENTITY, |camera| camera.frame);
        body.0.look_ready = camera.is_none_or(FollowCamera::look_ready);
        body.0.camera_setting = camera.map_or(CameraSetting::ThirdPerson, |camera| {
            camera.setting_with(&profile.camera)
        });
        body.0.camera_pitch = camera.map_or(0.0, |camera| camera.pitch);
        body.0.kill_height = hero.respawn_below;
        let events = controller::step(
            &mut body.0,
            &inputs.get(hero.player),
            camera_yaw,
            profile,
            &scene.0,
        );
        if events.hazard {
            let damage = health.max / profile.hit.hazard_divisor;
            let factor = help.damage_factor(hero.player, profile.hit.help.as_ref());
            hurt_hero(&mut body.0, &mut health, damage, None, factor, profile);
            body.0.stay_safe_for(profile.hit.hazard_safe_ticks);
        }
        // Both games' levels heal him as they bring him back, after a fall too.
        let teleport = body.0.respawn_due(profile);
        if teleport {
            if let Some(profile) = &profile.hit.help {
                help.died(hero.player, body.0.state == HeroState::FallOut, profile);
            }
            *health = Health::full(health.max);
            body.0 = HeroMotion::new(hero.spawn, hero.spawn_yaw);
            respawned.write(HeroRespawned {
                player: hero.player,
            });
        }
        transform.translation = body.0.position;
        // His frame (upright but on the Gravity Boots), his yaw in it, and nose down a
        // turn about his own x axis.
        transform.rotation =
            body.0.frame * Quat::from_rotation_y(body.0.yaw) * Quat::from_rotation_x(-body.0.pitch);
        if teleport {
            previous.0 = *transform;
        }
    }
}

/// An [`AimTarget`] and where its entity is.
pub(crate) type TargetItem = (
    Entity,
    &'static SimId,
    &'static AimTarget,
    Option<&'static Transform>,
    Option<&'static SimTransform>,
);

/// Every [`AimTarget`]'s middle, in `SimId` order so every peer sees them alike.
pub(crate) fn aim_targets<F: bevy::ecs::query::QueryFilter>(
    targets: &Query<TargetItem, F>,
) -> Vec<(Entity, Vec3)> {
    let mut list: Vec<(SimId, Entity, Vec3)> = targets
        .iter()
        .filter_map(|(entity, id, target, transform, simulated)| {
            let at = match simulated {
                Some(simulated) => simulated.translation,
                None => transform?.translation,
            };
            Some((*id, entity, at + Vec3::Y * target.height))
        })
        .collect();
    list.sort_by_key(|(id, ..)| *id);
    list.into_iter()
        .map(|(_, entity, at)| (entity, at))
        .collect()
}

/// Picks, keeps and drops each hero's [`LockOn`] target among the [`AimTarget`]s.
fn lock_on_targets(
    inputs: Res<PlayerInputs>,
    tuning: Res<HeroTuning>,
    scene: Res<CollisionScene>,
    cameras: Query<&FollowCamera>,
    targets: Query<TargetItem>,
    mut heroes: Query<(&Hero, &HeroBody, &mut LockOn)>,
) {
    let target_list = aim_targets(&targets);
    for (hero, body, mut lock) in &mut heroes {
        let camera = cameras.iter().find(|camera| camera.player == hero.player);
        // The lock-strafe camera doesn't lock on (`hero-controller.md`, "Lock-on").
        if camera.is_some_and(|camera| {
            camera.setting_with(&tuning.0.camera) == CameraSetting::LockStrafe
        }) {
            lock.target = None;
            continue;
        }
        let camera_yaw = camera.map_or(body.0.yaw, FollowCamera::world_yaw);
        lock_on::update(
            &mut lock,
            &body.0,
            &inputs.get(hero.player),
            camera_yaw,
            &target_list,
            &tuning.0.lock_on,
            &scene.0,
        );
    }
}

/// Takes `damage` and knocks him back with `knockback`, or for `None` holds him as a
/// hazard surface does. What gets past a shield is multiplied by `factor`, the help
/// measure's.
fn hurt_hero(
    body: &mut HeroMotion,
    health: &mut Health,
    damage: u32,
    knockback: Option<Vec3>,
    factor: f32,
    profile: &HeroProfile,
) {
    if !body.can_be_hurt() {
        return;
    }
    // A shield takes the hit first (the Shield Charger's, 0x4C57B0), then `hero_damage`
    // scales the rest.
    let damage = help::scale_damage(body.shield.absorb(damage), factor);
    if damage == 0 {
        return;
    }
    health.current = health.current.saturating_sub(damage);
    let fatal = health.current == 0;
    match knockback {
        Some(knockback) => controller::hurt(body, knockback, fatal, profile),
        None => controller::hurt_by_floor(body, fatal, profile),
    }
}

/// Counts the level's ticks for the [`HelpMeasure`] while a hero is in it, and starts it
/// again once none is, as a level's end.
fn count_level_ticks(heroes: Query<(), With<Hero>>, mut help: ResMut<HelpMeasure>) {
    if heroes.is_empty() {
        if *help != HelpMeasure::default() {
            *help = HelpMeasure::default();
        }
    } else {
        help.ticks += 1;
    }
}

/// Moves a hero's spawn point, and his area of the [`HelpMeasure`], to any [`Checkpoint`]
/// he stands in.
fn reach_checkpoints(
    tuning: Res<HeroTuning>,
    checkpoints: Query<(Entity, &SimId, &Checkpoint, &Transform)>,
    mut help: ResMut<HelpMeasure>,
    mut heroes: Query<(&mut Hero, &HeroBody)>,
) {
    let mut checkpoints: Vec<_> = checkpoints.iter().collect();
    checkpoints.sort_by_key(|(_, id, ..)| **id);
    let checkpoints: Vec<_> = checkpoints
        .into_iter()
        .map(|(entity, _, checkpoint, transform)| (entity, checkpoint, transform))
        .collect();
    for (mut hero, body) in &mut heroes {
        if matches!(body.0.state, HeroState::Dead | HeroState::FallOut) {
            continue;
        }
        let feet = body.0.position;
        let reached = checkpoints.iter().find(|(_, checkpoint, transform)| {
            let local = feet - transform.translation;
            local.abs().cmple(checkpoint.half_extents).all()
        });
        if let Some((entity, checkpoint, transform)) = reached {
            hero.spawn = transform.translation;
            hero.spawn_yaw = checkpoint.spawn_yaw;
            help.reach(hero.player, *entity, tuning.0.hit.help.as_ref());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use rac_sim::{SimPlugin, TICK_HZ};
    use std::time::Duration;

    /// One tick per update, with a floor, a hero at the origin and a checkpoint at x = 10.
    fn app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, SimPlugin, HeroPlugin))
            .init_resource::<PlayerInputs>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / TICK_HZ,
            )));
        app.world_mut().spawn((
            Collider::Cuboid {
                half_extents: Vec3::new(50.0, 0.5, 50.0),
            },
            Transform::from_xyz(0.0, -0.5, 0.0),
        ));
        app.world_mut().spawn((
            Checkpoint {
                half_extents: Vec3::new(1.0, 2.0, 1.0),
                spawn_yaw: 1.0,
            },
            Transform::from_xyz(10.0, 0.0, 0.0),
        ));
        let profile = HeroProfile::uya();
        let hero = app
            .world_mut()
            .spawn(hero_bundle(0, Vec3::ZERO, 0.0, -20.0, &profile))
            .id();
        app.update(); // Starts the clock.
        (app, hero)
    }

    fn ticks(app: &mut App, count: usize) {
        for _ in 0..count {
            app.update();
        }
    }

    fn body(app: &App, hero: Entity) -> &HeroMotion {
        &app.world().get::<HeroBody>(hero).unwrap().0
    }

    /// Turns every simulated body by 0.02 rad a tick about +y.
    fn turn_tables(mut tables: Query<&mut SimTransform, With<Collider>>) {
        for mut table in &mut tables {
            table.rotation = Quat::from_rotation_y(0.02) * table.rotation;
        }
    }

    #[test]
    fn a_turning_body_carries_the_hero_round_and_turns_him() {
        let (mut app, hero) = app();
        app.add_systems(FixedUpdate, turn_tables.in_set(SimSet::World));
        app.world_mut().spawn((
            Collider::Cuboid {
                half_extents: Vec3::new(5.0, 0.25, 5.0),
            },
            SimTransform::from_translation(Vec3::new(0.0, 0.25, 0.0)),
        ));
        app.world_mut()
            .get_mut::<HeroBody>(hero)
            .unwrap()
            .0
            .position = Vec3::new(3.0, 0.5, 0.0);
        ticks(&mut app, 5);
        let (start, yaw) = (body(&app, hero).position, body(&app, hero).yaw);
        ticks(&mut app, 30);
        // Each tick's turn, from the body's rotation at the tick's start to its end.
        let angle = 30.0 * 0.02;
        let expected = Quat::from_rotation_y(angle) * start;
        let at = body(&app, hero).position;
        assert!((at - expected).length() < 0.01, "{at} for {expected}");
        assert!((body(&app, hero).yaw - yaw - angle).abs() < 1e-3);
    }

    #[test]
    fn falling_out_of_the_level_brings_the_hero_back_healed() {
        let (mut app, hero) = app();
        // Off the floor's edge, 20 u over the kill height.
        app.world_mut()
            .get_mut::<HeroBody>(hero)
            .unwrap()
            .0
            .position = Vec3::new(60.0, 0.0, 0.0);
        app.world_mut().get_mut::<Health>(hero).unwrap().current = 4;
        let mut fell_out = None;
        for tick in 0..400 {
            ticks(&mut app, 1);
            let state = body(&app, hero).state;
            match fell_out {
                None if state == HeroState::FallOut => fell_out = Some(tick),
                Some(start) if state != HeroState::FallOut => {
                    assert_eq!(tick - start, 121);
                    break;
                }
                _ => {}
            }
        }
        assert_eq!(body(&app, hero).state, HeroState::Idle);
        assert_eq!(body(&app, hero).position, Vec3::ZERO);
        assert_eq!(app.world().get::<Health>(hero).unwrap().current, 10);
    }

    #[test]
    fn a_fatal_hurt_kills_and_the_hero_comes_back_healed() {
        let (mut app, hero) = app();
        ticks(&mut app, 2);
        app.world_mut().write_message(HurtHero {
            player: 0,
            damage: 4,
            knockback: Vec3::new(0.0, 0.0, 5.0),
        });
        ticks(&mut app, 1);
        assert_eq!(body(&app, hero).state, HeroState::Hit);
        // UYA's hits are 1.2× as hard with no deaths: 4.8, rounded.
        assert_eq!(app.world().get::<Health>(hero).unwrap().current, 5);

        // Still safe from the last hit: this one is ignored.
        app.world_mut().write_message(HurtHero {
            player: 0,
            damage: 99,
            knockback: Vec3::ZERO,
        });
        ticks(&mut app, 1);
        assert_eq!(app.world().get::<Health>(hero).unwrap().current, 5);

        ticks(&mut app, 120);
        app.world_mut().write_message(HurtHero {
            player: 0,
            damage: 99,
            knockback: Vec3::new(0.0, 0.0, 5.0),
        });
        ticks(&mut app, 60);
        assert_eq!(body(&app, hero).state, HeroState::Dead);
        let profile = HeroProfile::uya();
        let mut cursor = app
            .world()
            .resource::<Messages<HeroRespawned>>()
            .get_cursor();
        let mut announced = Vec::new();
        for _ in 0..profile.death.ticks {
            ticks(&mut app, 1);
            let messages = app.world().resource::<Messages<HeroRespawned>>();
            announced.extend(cursor.read(messages).copied());
        }
        assert_eq!(body(&app, hero).state, HeroState::Idle);
        assert_eq!(body(&app, hero).position, Vec3::ZERO);
        assert_eq!(app.world().get::<Health>(hero).unwrap().current, 10);
        assert_eq!(announced, [HeroRespawned { player: 0 }]);
    }

    #[test]
    fn deaths_are_counted_by_checkpoint_and_ease_his_hits() {
        let (mut app, hero) = app();
        // Too early in the level to count.
        let kill = |app: &mut App| {
            app.world_mut().write_message(HurtHero {
                player: 0,
                damage: 99,
                knockback: Vec3::ZERO,
            });
            let mut died = false;
            for _ in 0..400 {
                ticks(app, 1);
                let state = body(app, hero).state;
                died |= state == HeroState::Dead;
                if died && state == HeroState::Idle {
                    return;
                }
            }
            panic!("he didn't die and come back");
        };
        kill(&mut app);
        assert_eq!(app.world().resource::<HelpMeasure>().deaths(0), 0);
        app.world_mut().resource_mut::<HelpMeasure>().ticks = 900;
        ticks(&mut app, 80);
        kill(&mut app);
        let help = app.world().resource::<HelpMeasure>();
        assert_eq!((help.area(0), help.deaths(0)), (None, 1));

        // Past 6 deaths a hit of 10 is 7% lighter: 9.3, rounded.
        app.world_mut()
            .resource_mut::<HelpMeasure>()
            .deaths
            .insert(None, 7);
        ticks(&mut app, 80);
        app.world_mut().write_message(HurtHero {
            player: 0,
            damage: 10,
            knockback: Vec3::ZERO,
        });
        ticks(&mut app, 1);
        assert_eq!(app.world().get::<Health>(hero).unwrap().current, 1);

        // The checkpoint becomes his area, which has none.
        app.world_mut().get_mut::<HeroBody>(hero).unwrap().0 =
            HeroMotion::new(Vec3::new(10.0, 0.0, 0.0), 0.0);
        ticks(&mut app, 2);
        let help = app.world().resource::<HelpMeasure>();
        assert!(help.area(0).is_some());
        assert_eq!(help.deaths(0), 0);

        // With no hero left the level is over, and it starts again.
        app.world_mut().despawn(hero);
        ticks(&mut app, 1);
        assert_eq!(
            *app.world().resource::<HelpMeasure>(),
            HelpMeasure::default()
        );
    }

    #[test]
    fn the_lock_strafe_camera_does_not_lock_on() {
        for (setting, locks) in [
            (CameraSetting::ThirdPerson, true),
            (CameraSetting::LockStrafe, false),
        ] {
            let (mut app, hero) = app();
            app.world_mut().spawn((
                FollowCamera::for_player(0, 0.0).with_setting(setting),
                SimTransform::default(),
            ));
            app.world_mut().spawn((
                AimTarget { height: 0.5 },
                Transform::from_xyz(0.0, 0.0, -5.0),
            ));
            let mut input = rac_input::PlayerInput::default();
            input.held.insert(rac_input::Action::LockOn);
            input.pressed.insert(rac_input::Action::LockOn);
            app.world_mut().resource_mut::<PlayerInputs>().0[0] = input;
            ticks(&mut app, 1);
            let lock = app.world().get::<LockOn>(hero).unwrap();
            assert_eq!(lock.target.is_some(), locks, "{setting:?}");
        }
    }

    #[test]
    fn reaching_a_checkpoint_moves_the_spawn_point() {
        let (mut app, hero) = app();
        app.world_mut()
            .get_mut::<HeroBody>(hero)
            .unwrap()
            .0
            .position = Vec3::new(10.5, 0.0, 0.5);
        ticks(&mut app, 2);
        let reached = app.world().get::<Hero>(hero).unwrap();
        assert_eq!(reached.spawn, Vec3::new(10.0, 0.0, 0.0));
        assert_eq!(reached.spawn_yaw, 1.0);
    }

    #[test]
    fn the_pad_follows_the_local_players_camera_setting() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        world.init_resource::<HeroTuning>();
        world.insert_resource(LocalPlayer(1));
        world.init_resource::<PadLayout>();
        let mut other = FollowCamera::for_player(0, 0.0);
        other.setting = Some(CameraSetting::LockStrafe);
        world.spawn(other);
        let mine = world.spawn(FollowCamera::for_player(1, 0.0)).id();
        let layout = |world: &mut World, setting| {
            world.get_mut::<FollowCamera>(mine).unwrap().setting = setting;
            world.run_system_once(lay_out_pad).unwrap();
            *world.resource::<PadLayout>()
        };
        // UYA's profile defaults to third person; the other player's camera doesn't count.
        assert_eq!(layout(&mut world, None), PadLayout::Standard);
        for setting in [CameraSetting::LockStrafe, CameraSetting::FirstPerson] {
            assert_eq!(layout(&mut world, Some(setting)), PadLayout::GunCameras);
        }
        let third = Some(CameraSetting::ThirdPerson);
        assert_eq!(layout(&mut world, third), PadLayout::Standard);
    }
}
