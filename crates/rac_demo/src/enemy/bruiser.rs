//! UYA's class 5861 (0x16E5), the bruiser (PLAN.md P1.22; `docs/research/enemies.md`,
//! "Class 5861"): the gunner's big three-eyed kin, met on nine levels, as its update
//! (0x35FD70 in Marcadia's image) runs it. Calm, alerted and hit it follows the grunt's
//! brain ([`super::grunt`]); its fight is its own. The name is ours.
//!
//! It runs at its prey until it is within 15 u, raises its gun and walks four shots up
//! along the ground, then fires four more, the first straight at its prey and each after
//! it swinging further to the way its gun points, and rests before it aims again. While
//! another nearby fires, it holds its own and swipes at what comes close.
//!
//! Stand-ins: the others it takes turns with are those near it, not a level's group, and
//! its gun's places and ways are fixed for each shot, not read from its pose. Left out: its
//! patrol, its way in and the places it fights from (level paths and areas), leaning out of
//! cover, jumping down from ledges, walking on walls, its group's alert, its mirrored half,
//! the other models it wears on later levels and its sounds.

use bevy::math::ops;
use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{self, EnemyMotion, Outcome, Surroundings, angle_off, facing, flat, yaw_of};
use super::def::ShotDef;
use super::grunt::{self, Grunt, GruntMind, GruntState, Point};
use super::heavy::go;
use super::shot::ShotMotion;

/// A bruiser's own numbers. Speeds are the game's per frame × 60, accelerations × 3600.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Bruiser {
    /// It aims (state 0xD) with its prey this near across the ground, within `face_degrees`
    /// of its facing: this sequence to its end, turning to it.
    pub range: f32,
    pub face_degrees: f32,
    pub aim: u8,
    /// Ready (state 0xE): this sequence, looped and turning to its prey, a shot along the
    /// ground at each of `strays`, then its volley at `volley_tick`.
    pub ready: u8,
    pub strays: [Stray; 4],
    pub stray_damage: u32,
    pub volley_tick: u32,
    /// With others of its kind within `mates`, it holds its shots for `wait_ticks`, and for
    /// as long as one of them fires. Waiting, it swipes at prey within `close`.
    pub mates: f32,
    pub wait_ticks: u32,
    pub close: f32,
    /// Its volley (state 0xF): this sequence, its shots each `sweep` of the way from its
    /// prey to its gun's way more than the last; all of them its gun's way with its prey
    /// more than `wide_degrees` off its facing.
    pub volley: u8,
    pub shots: [Aimed; 4],
    pub sweep: f32,
    pub wide_degrees: f32,
    pub shot: ShotDef,
    /// Its swipe (state 0x10), from its right across its front: its balls on the way; the
    /// grunt's `swing` has the rest.
    pub swipe: [Swipe; 4],
    /// Resting (state 0x11): this sequence at a speed in `rest_rate`, to `rest_ticks`; then
    /// it aims again with its prey within `again`, or runs at it.
    pub rest: u8,
    pub rest_rate: (f32, f32),
    pub rest_ticks: u32,
    pub again: f32,
}

/// Its gun as a shot leaves it: `ticks` into the sequence, where its muzzle is and which
/// way it points, to its right and up from its facing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Aimed {
    pub ticks: u32,
    pub muzzle: Point,
    pub right_degrees: f32,
    pub up_degrees: f32,
}

impl Aimed {
    /// Which way it points on `enemy`.
    fn way(&self, enemy: &EnemyMotion) -> Vec3 {
        let up = self.up_degrees.to_radians();
        // A turn to its right is a lesser yaw.
        let ahead = facing(enemy.yaw - self.right_degrees.to_radians());
        ahead * ops::cos(up) + Vec3::Y * ops::sin(up)
    }
}

/// A shot along the ground: the gun's, and how much its velocity is dropped by, u/s.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Stray {
    pub gun: Aimed,
    pub drop: f32,
}

/// Its swipe's balls `ticks` into the sequence: on its gun's muzzle and on its hand.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Swipe {
    pub ticks: u32,
    pub gun: Point,
    pub hand: Point,
}

impl Bruiser {
    /// Its swipe's balls `ticks` into it, straight between the places `swipe` gives.
    fn balls(&self, ticks: u32) -> [Point; 2] {
        let [first, .., last] = &self.swipe;
        let to = self.swipe.iter().find(|at| at.ticks >= ticks);
        let from = self.swipe.iter().rfind(|at| at.ticks <= ticks);
        let (from, to) = (from.unwrap_or(first), to.unwrap_or(last));
        let span = to.ticks.saturating_sub(from.ticks).max(1);
        let share = ticks.saturating_sub(from.ticks).min(span) as f32 / span as f32;
        let between = |from: &Point, to: &Point| Point {
            ahead: from.ahead.lerp(to.ahead, share),
            across: from.across.lerp(to.across, share),
            height: from.height.lerp(to.height, share),
        };
        [between(&from.gun, &to.gun), between(&from.hand, &to.hand)]
    }
}

/// The states the bruiser runs its own way; false for the rest, which the grunt's run.
pub(super) fn act(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    bruiser: &Bruiser,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) -> bool {
    let ended = grunt::sequence_ends(mind, rules);
    let prey = brain::prey(enemy, around);
    // Where its prey is, or was (pvar +0x220).
    let target = prey.map_or(Vec3::from_array(mind.last_seen), |prey| prey.feet);
    let way = flat(target - enemy.position);
    match mind.state {
        // State 0xB.
        GruntState::Chase => {
            go(enemy, mind, &rules.chase, target);
            if prey.is_some()
                && way.length() < bruiser.range
                && angle_off(enemy.yaw, way) < bruiser.face_degrees.to_radians()
            {
                aim(mind, bruiser);
            }
        }
        // State 0xD.
        GruntState::Aim => {
            face(enemy, mind, rules, way);
            if ended {
                mind.enter(GruntState::Aimed);
                mind.play(bruiser.ready, 10, true);
            }
        }
        // State 0xE.
        GruntState::Aimed => {
            face(enemy, mind, rules, way);
            let waiting = waits(enemy, mind, bruiser, around);
            let ticks = mind.ticks_in_sequence();
            if !waiting && ticks == Some(bruiser.volley_tick) {
                mind.enter(GruntState::Fire);
                let blend = brain::between(rng, (4, 10));
                mind.play(bruiser.volley, blend, true);
            } else if waiting && way.length() < bruiser.close {
                mind.enter(GruntState::Swing);
                mind.play(rules.sequences.swing, 6, true);
                enemy.hit_players = 0;
                enemy.hit_foe = false;
            } else if !waiting
                && let Some(stray) = bruiser
                    .strays
                    .iter()
                    .find(|stray| ticks == Some(stray.gun.ticks))
            {
                let velocity = stray.gun.way(enemy) * bruiser.shot.speed - Vec3::Y * stray.drop;
                let mut def = bruiser.shot;
                def.hit.damage = bruiser.stray_damage;
                let from = stray.gun.muzzle.on(enemy, mind.size);
                outcome.shots.push(ShotMotion::new(from, velocity, &def));
            }
        }
        // State 0xF: it no longer turns.
        GruntState::Fire => {
            grunt::brake(enemy, mind, &rules.chase);
            let ticks = mind.ticks_in_sequence();
            for (i, gun) in bruiser.shots.iter().enumerate() {
                if ticks == Some(gun.ticks) {
                    let at = prey.map_or(target, |prey| prey.centre);
                    let sweep = i as f32 * bruiser.sweep;
                    outcome
                        .shots
                        .extend(volley_shot(enemy, mind, bruiser, gun, at, sweep, around));
                }
            }
            if ended {
                mind.enter(GruntState::Taunt);
                let blend = brain::between(rng, (6, 10));
                mind.play(bruiser.rest, blend, true);
                mind.rate = rng.range_f32(bruiser.rest_rate.0, bruiser.rest_rate.1);
            }
        }
        // State 0x10.
        GruntState::Swing => {
            grunt::brake(enemy, mind, &rules.chase);
            let swing = &rules.swing;
            if let Some(ticks) = mind.ticks_in_sequence()
                && (swing.hit_ticks.0..=swing.hit_ticks.1).contains(&ticks)
            {
                for ball in bruiser.balls(ticks) {
                    let ball = ball.on(enemy, mind.size);
                    grunt::strike(enemy, ball, swing.radius, &swing.hit, around, outcome);
                }
            }
            if ended {
                aim(mind, bruiser);
            }
        }
        // State 0x11.
        GruntState::Taunt => {
            grunt::brake(enemy, mind, &rules.chase);
            if mind
                .ticks_in_sequence()
                .is_some_and(|ticks| ticks >= bruiser.rest_ticks)
            {
                if way.length() < bruiser.again {
                    aim(mind, bruiser);
                } else {
                    grunt::chase(mind, rules, 10);
                }
            }
        }
        _ => return false,
    }
    true
}

fn aim(mind: &mut GruntMind, bruiser: &Bruiser) {
    mind.enter(GruntState::Aim);
    mind.play(bruiser.aim, 10, true);
}

/// Standing, turning along `way` (`walker_face`).
fn face(enemy: &mut EnemyMotion, mind: &mut GruntMind, rules: &Grunt, way: Vec3) {
    let walker = &rules.chase;
    let turn = mind.turn;
    grunt::brake(enemy, mind, walker);
    if way.length() > 1e-4 {
        mind.turn = turn;
        let (accel, top) = (walker.turn_accel_degrees, walker.turn_degrees);
        grunt::turn(enemy, mind, yaw_of(way), accel, top);
    }
}

/// Whether it holds its shots for the others near it (its group's flag, +0xBC, and its
/// pvar +0x4AC).
fn waits(enemy: &EnemyMotion, mind: &GruntMind, bruiser: &Bruiser, around: &Surroundings) -> bool {
    let mut mates = around
        .enemies
        .iter()
        .filter(|other| other.entity != around.me && other.alive)
        .filter(|other| other.position.distance(enemy.position) < bruiser.mates)
        .filter_map(|other| other.volleying)
        .peekable();
    mates.peek().is_some()
        && (mind.state_ticks < bruiser.wait_ticks || mates.any(|volleying| volleying))
}

/// A shot of its volley from `gun` at `at`, `sweep` of the way round to the gun's own way
/// (0x360940); none with the level between it and its muzzle.
fn volley_shot(
    enemy: &EnemyMotion,
    mind: &GruntMind,
    bruiser: &Bruiser,
    gun: &Aimed,
    at: Vec3,
    sweep: f32,
    around: &Surroundings,
) -> Option<ShotMotion> {
    let from = gun.muzzle.on(enemy, mind.size);
    let shoulder = enemy.position + Vec3::Y * (gun.muzzle.height * mind.size);
    if around.world.cast_ray(shoulder, from - shoulder).is_some() {
        return None;
    }
    let own = gun.way(enemy);
    let wide = angle_off(enemy.yaw, flat(at - enemy.position)) > bruiser.wide_degrees.to_radians();
    let aimed = if wide {
        own
    } else {
        (at - from).try_normalize().unwrap_or(own)
    };
    // Blended as velocities, so those between are a little slower, as the game's.
    let velocity = aimed.lerp(own, sweep) * bruiser.shot.speed;
    Some(ShotMotion::new(from, velocity, &bruiser.shot))
}
