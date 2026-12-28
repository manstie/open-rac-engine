//! UYA's class 7176 (0x1C08), the Crash Site's heavy (PLAN.md P1.22;
//! `docs/research/enemies.md`, "Class 7176"): a big gunner with a gun on each arm, on the
//! grunt's brain ([`super::grunt`]) in place of the grunt's notice and states (update
//! 0x3AAB60 in the Crash Site's image). The name is ours.
//!
//! Seeing prey, it runs in along its route if it has one, then walks at its prey until it
//! is within 25 u, raises its guns and fires them in turn for 240 frames, a shot every 2
//! frames of its firing sequence, then lowers them and closes in again. The largest on the
//! Crash Site are rooted: they turn where they stand and fire again and again. A hit stops
//! it for its hit sequence; losing its prey, it stands alert for about ten seconds, then
//! idles.
//!
//! Stand-ins: what it sees is prey within its sight, not its level areas (pvars +0x2E0,
//! +0x2E8). Left out: the teleport it arrives by (pvar +0x424), the cover points it moves
//! between (state 6, a level area's points, pvar +0x408), its guns' pitch toward its prey
//! (joints aimed through pvars +0x364 and +0x3E4; the kit aims each shot from the muzzle
//! instead), the call to its group as it is hit (`0x3AC4C8`), its explosion, the count of
//! kills on the Crash Site (40 open something, `0x42FE58(0x13)`) and its sounds.

use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{self, EnemyMotion, Outcome, Surroundings, flat, yaw_of};
use super::def::ShotDef;
use super::grunt::{self, Grunt, GruntMind, GruntMode, GruntState, Point, Walker};
use super::shot::ShotMotion;

/// A heavy's own numbers. Speeds are the game's per frame × 60, accelerations × 3600;
/// ticks into a sequence are its frames × 2.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Heavy {
    /// It never walks, turning where it stands (pvar +0x428).
    #[serde(default)]
    pub rooted: bool,
    /// Running in along its route (state 4; pvar +0x404's speed, its walker then kept as it
    /// closes in).
    pub run_in: Walker,
    /// It closes in (state 5) until its prey is this near, then aims.
    pub range: f32,
    /// Aiming (state 7): this sequence to its end, turning to its prey.
    pub aim: u8,
    pub aim_blend: u32,
    /// Firing (state 8): this sequence, looped, for `fire_ticks`.
    pub fire: u8,
    pub fire_ticks: u32,
    /// A shot each `fire_every` ticks of `fire` from `fire_first` to `fire_last`, from its
    /// right gun and its left in turn: frames 2, 6, … 26 from its point 2 and 4, 8, … 28
    /// from its point 3 (`0x425888`).
    pub fire_first: u32,
    pub fire_last: u32,
    pub fire_every: u32,
    /// Its points 2 and 3 as they fire.
    pub muzzles: [Point; 2],
    /// Class 0xD1B (`0x324878`): straight at its prey's feet (pvar +0x220, a hero's place
    /// with no height added), raised this much so that the kit's ball meets the kit hero's
    /// body rather than the ground before him [stand-in].
    pub aim_height: f32,
    pub shot: ShotDef,
    /// Lowering its guns (state 9): this sequence to its end.
    pub lower: u8,
    /// Its turn to its prey as it aims and fires (`0x431F00`; `0x3AC580` rooted), °/s² and
    /// °/s.
    pub turn_accel_degrees: f32,
    pub turn_degrees: f32,
    /// Losing its prey, it stands alert this long (state 3, sub-mode 1), then idles.
    pub alert_ticks: (u32, u32),
}

/// One tick of what it does, in place of the grunt's notice and states.
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    heavy: &Heavy,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) {
    let ended = grunt::sequence_ends(mind, rules) && mind.state_ticks > 0;
    let prey = brain::prey(enemy, around);
    let fighting = !matches!(mind.state, GruntState::Stand | GruntState::React);
    if prey.is_none() && fighting {
        // Sub-mode 2 losing its prey: state 3, sub-mode 1.
        stand(enemy, mind, rules, heavy, rng, GruntMode::Alerted);
        return;
    }
    match mind.state {
        // State 1 (calm, sub-mode 0) or 3 (alert, sub-mode 1).
        GruntState::Stand => {
            grunt::brake(enemy, mind, &rules.chase);
            if mind.mode == GruntMode::Alerted && mind.alert == 0 {
                mind.enter_mode(GruntMode::Calm);
                mind.notice = brain::between(rng, rules.notice_ticks);
            }
            if prey.is_some() {
                // Calm, it waits out its notice (pvar +0x2F6) first.
                if mind.mode == GruntMode::Calm && mind.notice > 0 {
                    mind.notice -= 1;
                } else {
                    close_in(enemy, mind, rules, heavy);
                }
            }
        }
        // State 4 along its route, then 5.
        GruntState::Chase => {
            let Some(prey) = prey else { return };
            if heavy.rooted {
                aim(enemy, mind, heavy);
                return;
            }
            if let Some(to) = route_point(enemy) {
                go(enemy, mind, &heavy.run_in, to);
                return;
            }
            let walker = if enemy.patrol.is_empty() {
                &rules.chase
            } else {
                &heavy.run_in
            };
            go(enemy, mind, walker, prey.feet);
            if enemy.position.distance(prey.feet) < heavy.range {
                aim(enemy, mind, heavy);
            }
        }
        // State 7.
        GruntState::Aim => {
            hold(enemy, mind);
            face(enemy, mind, heavy);
            if ended {
                mind.enter(GruntState::Fire);
                mind.play(heavy.fire, 10, true);
            }
        }
        // State 8.
        GruntState::Fire => {
            hold(enemy, mind);
            face(enemy, mind, heavy);
            if let Some(tick) = mind.ticks_in_sequence() {
                let every = heavy.fire_every.max(1);
                if (heavy.fire_first..=heavy.fire_last).contains(&tick) && tick % every == 0 {
                    // Its right gun first, then its left.
                    let gun = usize::from((tick / every).is_multiple_of(2));
                    outcome.shots.push(fire(enemy, mind, heavy, gun));
                }
            }
            if mind.state_ticks > heavy.fire_ticks {
                mind.enter(GruntState::Lower);
                mind.play(heavy.lower, 10, true);
            }
        }
        // State 9.
        GruntState::Lower => {
            hold(enemy, mind);
            if ended {
                close_in(enemy, mind, rules, heavy);
            }
        }
        // A hit: it stands through its hit sequence (no launch), then goes on.
        GruntState::React => {
            hold(enemy, mind);
            if ended {
                if prey.is_some() {
                    close_in(enemy, mind, rules, heavy);
                } else {
                    stand(enemy, mind, rules, heavy, rng, GruntMode::Alerted);
                }
            }
        }
        _ => stand(enemy, mind, rules, heavy, rng, GruntMode::Calm),
    }
}

/// Seeing prey (sub-mode 2): along its route (state 4) or at its prey (state 5), playing
/// its walk.
fn close_in(enemy: &mut EnemyMotion, mind: &mut GruntMind, rules: &Grunt, heavy: &Heavy) {
    mind.enter_mode(GruntMode::Fighting);
    if heavy.rooted {
        aim(enemy, mind, heavy);
        return;
    }
    mind.enter(GruntState::Chase);
    mind.play(rules.sequences.walk, 10, false);
}

fn stand(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    heavy: &Heavy,
    rng: &mut SimRng,
    mode: GruntMode,
) {
    hold(enemy, mind);
    mind.enter_mode(mode);
    mind.enter(GruntState::Stand);
    mind.play(rules.sequences.stand, 10, false);
    mind.alert = brain::between(rng, heavy.alert_ticks);
    mind.notice = brain::between(rng, rules.notice_ticks);
}

fn aim(enemy: &mut EnemyMotion, mind: &mut GruntMind, heavy: &Heavy) {
    hold(enemy, mind);
    mind.enter(GruntState::Aim);
    mind.play(heavy.aim, heavy.aim_blend, true);
}

pub(super) fn hold(enemy: &mut EnemyMotion, mind: &mut GruntMind) {
    mind.speed = 0.0;
    enemy.velocity = Vec3::Y * enemy.velocity.y;
}

/// The next point of its route while it runs in, a point at a time to its end (`0x4320A8`).
pub(super) fn route_point(enemy: &mut EnemyMotion) -> Option<Vec3> {
    while let Some(&to) = enemy.patrol.get(enemy.next_point) {
        if flat(to - enemy.position).length() >= 0.5 {
            return Some(to);
        }
        enemy.next_point += 1;
    }
    None
}

/// Toward `to`, turning to it as it goes.
pub(super) fn go(enemy: &mut EnemyMotion, mind: &mut GruntMind, walker: &Walker, to: Vec3) {
    let way = flat(to - enemy.position);
    if way.length() < 1e-4 {
        grunt::brake(enemy, mind, walker);
        return;
    }
    let (accel, top) = (walker.turn_accel_degrees, walker.turn_degrees);
    grunt::turn(enemy, mind, yaw_of(way), accel, top);
    let yaw = enemy.yaw;
    grunt::walk(enemy, mind, walker, yaw, to);
}

/// Turning to where its prey was last (pvar +0x220).
fn face(enemy: &mut EnemyMotion, mind: &mut GruntMind, heavy: &Heavy) {
    let way = flat(Vec3::from_array(mind.last_seen) - enemy.position);
    if way.length() > 1e-4 {
        let (accel, top) = (heavy.turn_accel_degrees, heavy.turn_degrees);
        grunt::turn(enemy, mind, yaw_of(way), accel, top);
    }
}

/// A shot from its right gun (0) or its left (1), straight at where its prey was last
/// (`0x324878`, from the point toward pvar +0x220).
fn fire(enemy: &EnemyMotion, mind: &GruntMind, heavy: &Heavy, gun: usize) -> ShotMotion {
    let from = heavy.muzzles[gun].on(enemy, mind.size);
    let at = Vec3::from_array(mind.last_seen) + Vec3::Y * heavy.aim_height;
    let direction = (at - from).try_normalize().unwrap_or(enemy.facing());
    ShotMotion::new(from, direction * heavy.shot.speed, &heavy.shot)
}
