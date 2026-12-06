//! UYA's class 6836, the gunboat's kin (PLAN.md P1.22; `docs/research/enemies.md`, "Class
//! 6836"), as its update (0x3BB5B0) runs it, on the grunt's brain ([`super::grunt`]) and
//! the flyer's flight. The name is ours: the gunboat's model with a simpler mind, keeping
//! its place and, while it has prey, firing without pause the way it was set facing, its
//! gun pitched down to where its prey is.
//!
//! Left out for now: its route and the slide along it (Veldin's has none), the riders it
//! carries, its spawner, and its sounds.

use bevy::math::ops;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::brain::{self, EnemyMotion, Outcome, Surroundings, flat};
use super::def::ShotDef;
use super::grunt::{self, Grunt, GruntMind, GruntMode, GruntState};
use super::shot::ShotMotion;

/// The picket's own numbers. Speeds are the game's per frame × 60, accelerations × 3600.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Picket {
    /// Firing (state 4): its sequence, and a shot every `every` ticks, the first `every`
    /// in (+0x32C).
    pub sequence: u8,
    pub every: u32,
    /// Turning back to the yaw it was set at (+0x318, `angle_approach`), °/s² and °/s.
    pub turn_accel_degrees: f32,
    pub turn_degrees: f32,
    /// Its gun pitches down to its prey (+0x2D4) by up to this.
    pub pitch_degrees: f32,
    /// Where its shots leave, from its feet [placeholder: the game's is its point 0xB].
    pub muzzle_height: f32,
    pub muzzle_ahead: f32,
    pub shot: ShotDef,
}

/// One tick of what it does, in place of the grunt's notice and states.
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    picket: &Picket,
    around: &Surroundings,
    outcome: &mut Outcome,
) {
    let ended = grunt::sequence_ends(mind, rules);
    let prey = brain::prey(enemy, around);
    enemy.velocity = Vec3::ZERO;
    if mind.state == GruntState::React {
        // The reaction over (state 8), it stands calm (state 1, sub-mode 0).
        if ended {
            calm(mind, rules);
        }
        return;
    }

    // The sub-mode's rules.
    match (mind.mode, prey) {
        (GruntMode::Fighting, Some(_)) => {
            if mind.state != GruntState::Fire {
                mind.enter(GruntState::Fire);
                mind.play(picket.sequence, 10, false);
                mind.turret.next_shot = picket.every;
            }
        }
        (GruntMode::Fighting, None) => calm(mind, rules),
        // Noticing it stands (state 1) fighting, and fires from the next tick.
        (_, Some(_)) => {
            mind.enter_mode(GruntMode::Fighting);
            mind.enter(GruntState::Stand);
        }
        // State 2, its still sequence 1, and again from 3 at its end: held still.
        (_, None) => {
            if mind.state != GruntState::Stand {
                calm(mind, rules);
            }
        }
    }

    // The state's: only firing is its own.
    if let (GruntState::Fire, Some(prey)) = (mind.state, prey) {
        let (accel, top) = (picket.turn_accel_degrees, picket.turn_degrees);
        grunt::turn(enemy, mind, enemy.home_yaw, accel, top);
        let gun = &mut mind.turret;
        gun.next_shot = gun.next_shot.saturating_sub(1);
        if gun.next_shot == 0 {
            outcome.shots.push(fire(enemy, picket, prey.feet));
            gun.next_shot = picket.every;
        }
    }
}

fn calm(mind: &mut GruntMind, rules: &Grunt) {
    mind.enter_mode(GruntMode::Calm);
    mind.enter(GruntState::Stand);
    mind.play(rules.sequences.idle[0], 10, false);
}

/// A shot from its gun (0x3BCA68) the way it faces, pitched down from level toward `at` as
/// its gun's joint is (+0x2D4: from its point 0 to its prey, 0 to 90°).
fn fire(enemy: &EnemyMotion, picket: &Picket, at: Vec3) -> ShotMotion {
    let ahead = enemy.facing();
    let from = enemy.position + Vec3::Y * picket.muzzle_height + ahead * picket.muzzle_ahead;
    let across = flat(at - from).length();
    let pitch = ops::atan2(from.y - at.y, across).clamp(0.0, picket.pitch_degrees.to_radians());
    let way = ahead * ops::cos(pitch) - Vec3::Y * ops::sin(pitch);
    ShotMotion::new(from, way * picket.shot.speed, &picket.shot)
}
