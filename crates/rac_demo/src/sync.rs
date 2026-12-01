//! The demo under state-sync co-op (`rac_sync`; PLAN.md P1.21, `docs/netcode.md`, "State
//! sync"): who owns what, and what is sent of it.
//!
//! Each hero is his player's, and stands for him when choosing who is nearest; enemies
//! are the nearest player's, so whoever fights one sees it act without delay; the dummies
//! and crates are the host's. Heroes and enemies send where they are and what they are
//! doing (the controllers' state keeps their place, so their `SimTransform` alone would be
//! put back), heroes their health and targets their hit points. Heroes of players not
//! playing are hidden, and enemies don't see them ([`Absent`]).

use bevy::prelude::*;
use rac_combat::Hitpoints;
use rac_hero::{Health, Hero, HeroBody, controller::HeroState};
use rac_sync::{Authority, Avatar, SyncApp, SyncPatch, SyncPlugin, SyncSession};
use serde::{Deserialize, Serialize};

use crate::enemy::{Enemy, EnemyBody, brain::EnemyState, grunt::GruntMind};

pub(crate) fn plugin(app: &mut App) {
    if !app.is_plugin_added::<SyncPlugin>() {
        app.add_plugins(SyncPlugin);
    }
    app.sync_component_as::<Health, WireHealth>()
        .sync_component_as::<Hitpoints, WireHitpoints>()
        .sync_part_of::<HeroBody, WireHero>()
        .sync_part_of::<EnemyBody, WireEnemy>()
        // Before `FixedPreUpdate`, where the others' updates are taken.
        .add_systems(
            FixedFirst,
            (claim.run_if(resource_exists::<SyncSession>), mark_absent),
        )
        .add_systems(Update, hide_absent.run_if(resource_exists::<SyncSession>));
}

/// What the others need of a hero's controller: where he is, which way he goes and what
/// he is doing, for his place and his animation.
#[derive(Serialize, Deserialize)]
struct WireHero {
    position: [f32; 3],
    yaw: f32,
    velocity: [f32; 3],
    speed: f32,
    state: HeroState,
    ticks: u32,
    pitch: f32,
    strafing: bool,
}

impl From<&HeroBody> for WireHero {
    fn from(body: &HeroBody) -> Self {
        let motion = &body.0;
        Self {
            position: motion.position.to_array(),
            yaw: motion.yaw,
            velocity: motion.velocity.to_array(),
            speed: motion.speed,
            state: motion.state,
            ticks: motion.ticks,
            pitch: motion.pitch,
            strafing: motion.strafing,
        }
    }
}

impl SyncPatch<HeroBody> for WireHero {
    fn apply(self, to: &mut HeroBody) {
        let motion = &mut to.0;
        motion.position = Vec3::from_array(self.position);
        motion.yaw = self.yaw;
        motion.velocity = Vec3::from_array(self.velocity);
        motion.speed = self.speed;
        motion.state = self.state;
        motion.ticks = self.ticks;
        motion.pitch = self.pitch;
        motion.strafing = self.strafing;
    }
}

/// What the others need of an enemy's brain: where it is, what it is doing and to whom.
#[derive(Serialize, Deserialize)]
struct WireEnemy {
    position: [f32; 3],
    yaw: f32,
    velocity: [f32; 3],
    state: EnemyState,
    ticks: u32,
    target: Option<u8>,
    on_ground: bool,
    /// A UYA class's own state, for those that follow one.
    grunt: Option<GruntMind>,
}

impl From<&EnemyBody> for WireEnemy {
    fn from(body: &EnemyBody) -> Self {
        let motion = &body.0;
        Self {
            position: motion.position.to_array(),
            yaw: motion.yaw,
            velocity: motion.velocity.to_array(),
            state: motion.state,
            ticks: motion.ticks,
            target: motion.target.and_then(|player| u8::try_from(player).ok()),
            on_ground: motion.on_ground,
            grunt: motion.grunt.clone(),
        }
    }
}

impl SyncPatch<EnemyBody> for WireEnemy {
    fn apply(self, to: &mut EnemyBody) {
        let motion = &mut to.0;
        motion.position = Vec3::from_array(self.position);
        motion.yaw = self.yaw;
        motion.velocity = Vec3::from_array(self.velocity);
        motion.state = self.state;
        motion.ticks = self.ticks;
        motion.target = self.target.map(usize::from);
        motion.on_ground = self.on_ground;
        motion.grunt = self.grunt;
    }
}

#[derive(Serialize, Deserialize)]
struct WireHealth {
    current: u32,
    max: u32,
}

impl From<&Health> for WireHealth {
    fn from(health: &Health) -> Self {
        Self {
            current: health.current,
            max: health.max,
        }
    }
}

impl From<WireHealth> for Health {
    fn from(wire: WireHealth) -> Self {
        Self {
            current: wire.current,
            max: wire.max,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct WireHitpoints {
    current: f32,
    max: f32,
}

impl From<&Hitpoints> for WireHitpoints {
    fn from(hitpoints: &Hitpoints) -> Self {
        Self {
            current: hitpoints.current,
            max: hitpoints.max,
        }
    }
}

impl From<WireHitpoints> for Hitpoints {
    fn from(wire: WireHitpoints) -> Self {
        Self {
            current: wire.current,
            max: wire.max,
        }
    }
}

/// Gives the demo's heroes, enemies and targets their owners, as they appear.
fn claim(
    mut commands: Commands,
    heroes: Query<(Entity, &Hero), Without<Authority>>,
    enemies: Query<Entity, (With<Enemy>, Without<Authority>)>,
    targets: Query<Entity, (With<Hitpoints>, Without<Enemy>, Without<Authority>)>,
) {
    for (entity, hero) in &heroes {
        let slot = u8::try_from(hero.player).unwrap_or(u8::MAX);
        commands
            .entity(entity)
            .insert((Authority::Player(slot), Avatar(slot)));
    }
    for entity in &enemies {
        commands.entity(entity).insert(Authority::Nearest);
    }
    for entity in &targets {
        commands.entity(entity).insert(Authority::Host);
    }
}

/// A hero whose player isn't playing a state-sync game, yet or any longer: he stands
/// hidden at his start, and enemies leave him be.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Absent;

/// Marks the heroes of slots no one plays as [`Absent`], and none outside a session.
fn mark_absent(
    session: Option<Res<SyncSession>>,
    heroes: Query<(Entity, &Hero, Has<Absent>)>,
    mut commands: Commands,
) {
    for (entity, hero, marked) in &heroes {
        let absent = session.as_ref().is_some_and(|session| {
            !u8::try_from(hero.player).is_ok_and(|slot| session.present(slot))
        });
        if absent && !marked {
            commands.entity(entity).insert(Absent);
        } else if marked && !absent {
            commands.entity(entity).remove::<Absent>();
        }
    }
}

/// Hides the heroes of slots no one plays yet, or any longer.
fn hide_absent(session: Res<SyncSession>, mut heroes: Query<(&Hero, &mut Visibility)>) {
    for (hero, mut visibility) in &mut heroes {
        let shown = u8::try_from(hero.player).is_ok_and(|slot| session.present(slot));
        let wanted = if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        visibility.set_if_neq(wanted);
    }
}
