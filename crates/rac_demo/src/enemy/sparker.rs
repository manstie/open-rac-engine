//! UYA's class 7132 (0x1BDC), the Crash Site's sparker (PLAN.md P1.22;
//! `docs/research/enemies.md`, "Class 7132"): a small creature that charges its hands with
//! sparks and zaps what is in front of it, on the grunt's brain ([`super::grunt`]) in
//! place of the grunt's notice and states (update 0x3A8488 in the Crash Site's image). The
//! name is ours.
//!
//! Calm, it idles and wanders round its home. Seeing prey, it walks at it until it is
//! within 1.8 u and facing it, charges for 41 frames, then strikes: at frame 8 of its strike
//! a zap leaves each hand toward where its prey was at frame 4, reaching half as far again
//! but at most 2.75 u, hurting the first thing it meets. Then it walks back to its home and
//! comes again. Losing its prey, it stands alert for about ten seconds, then idles.
//!
//! Stand-ins: what it sees is prey within its sight, not its level areas (pvars +0x2C0,
//! +0x2C8). Its zap is the kit's beam, still for its 20 frames and hurting along its line
//! through them, pushing only up (the game's hurts on its first frame, pushing along the
//! line, `0x3A4C60`). Left out: its paths (pvar +0x2F0) and its flying on other levels
//! (+0x2F4), its call to its group, the sparks as it charges, its explosion, and the count of
//! kills on the Crash Site.

use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{self, EnemyMotion, Outcome, Surroundings, flat, yaw_of};
use super::def::ShotDef;
use super::grunt::{self, Grunt, GruntMind, GruntMode, GruntState, Point, Walker};
use super::heavy::{go, hold};
use super::shot::ShotMotion;

/// A sparker's own numbers. Speeds are the game's per frame × 60, accelerations × 3600;
/// ticks into a sequence are its frames × 2.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Sparker {
    /// Calm, it wanders (state 3) to a point this far from home, then to points `near`
    /// from it as it arrives within `arrive`, for `wander_ticks`, then idles (state 2) for
    /// its stand sequence.
    pub far: (f32, f32),
    pub near: (f32, f32),
    pub arrive: f32,
    pub wander_ticks: (u32, u32),
    /// Its walker as it wanders, turning slowly as it goes along its facing (`0x4200C8`).
    pub wander: Walker,
    /// It strikes with its prey this near and within `face_degrees` of its facing (state 7).
    pub reach: f32,
    pub face_degrees: f32,
    /// Charging (state 8): this sequence, turning to its prey, for `charge_ticks`.
    pub charge: u8,
    pub charge_ticks: u32,
    /// Its strike (state 9): this sequence; at `aim_tick` it marks where its prey is, at
    /// `zap_tick` a zap from each hand (its points 3 and 4).
    pub strike: u8,
    pub aim_tick: u32,
    pub zap_tick: u32,
    pub hands: [Point; 2],
    /// Each zap reaches `stretch` × the way to the mark, at most `most`.
    pub stretch: f32,
    pub most: f32,
    /// Class 0x1B6F: its radius is the ball where it meets something (`0x3D72C8`'s 0.25),
    /// its life the 20 frames it is drawn (0x1DE1D0).
    pub zap: ShotDef,
    /// Back (state 10): to a point within this of its home, then at its prey again.
    pub back_within: f32,
    /// Losing its prey, it stands alert this long (state 4, sub-mode 1), then idles.
    pub alert_ticks: (u32, u32),
}

/// One tick of what it does, in place of the grunt's notice and states.
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    sparker: &Sparker,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) {
    let ended = grunt::sequence_ends(mind, rules) && mind.state_ticks > 0;
    let prey = brain::prey(enemy, around);
    let fighting = !matches!(
        mind.state,
        GruntState::Stand | GruntState::Wander | GruntState::React
    );
    if prey.is_none() && fighting {
        // Sub-mode 2 losing its prey: state 4, sub-mode 1.
        alert(enemy, mind, sparker, rng);
        return;
    }
    // Calm, it waits out its notice (pvar +0x2D6) first; alert, it goes at once.
    let calm = matches!(mind.state, GruntState::Stand | GruntState::Wander);
    if calm && prey.is_some() {
        if mind.mode == GruntMode::Calm && mind.notice > 0 {
            mind.notice -= 1;
        } else {
            at_prey(mind, rules);
            return;
        }
    }
    match mind.state {
        // State 2 idling (calm), or 4 standing alert.
        GruntState::Stand => {
            hold(enemy, mind);
            if mind.mode == GruntMode::Alerted {
                if mind.alert == 0 {
                    idle(mind, rules, rng);
                }
            } else if ended {
                wander(enemy, mind, rules, sparker, rng);
            }
        }
        // State 3.
        GruntState::Wander => {
            let mut to = Vec3::from_array(mind.point);
            if flat(to - enemy.position).length() < sparker.arrive {
                to = point_round(enemy.home, sparker.near, rng);
                mind.point = to.to_array();
            }
            let way = flat(to - enemy.position);
            if way.length() > 1e-4 {
                let walker = &sparker.wander;
                let (accel, top) = (walker.turn_accel_degrees, walker.turn_degrees);
                grunt::turn(enemy, mind, yaw_of(way), accel, top);
                let yaw = enemy.yaw;
                grunt::walk(enemy, mind, walker, yaw, to);
            }
            if mind.wander_left == 0 {
                idle(mind, rules, rng);
            } else {
                mind.wander_left -= 1;
            }
        }
        // State 7.
        GruntState::Chase => {
            let Some(prey) = prey else { return };
            go(enemy, mind, &rules.chase, prey.feet);
            let way = flat(prey.feet - enemy.position);
            let off = brain::wrap(yaw_of(way) - enemy.yaw).abs();
            if way.length() < sparker.reach && off < sparker.face_degrees.to_radians() {
                hold(enemy, mind);
                mind.enter(GruntState::Aim);
                mind.play(sparker.charge, 10, true);
            }
        }
        // State 8.
        GruntState::Aim => {
            hold(enemy, mind);
            face(enemy, mind, rules);
            if mind.state_ticks >= sparker.charge_ticks {
                mind.enter(GruntState::Fire);
                mind.play(sparker.strike, 10, true);
            }
        }
        // State 9.
        GruntState::Fire => {
            hold(enemy, mind);
            match mind.ticks_in_sequence() {
                Some(tick) if tick == sparker.aim_tick => mind.point = mind.last_seen,
                Some(tick) if tick == sparker.zap_tick => {
                    for hand in &sparker.hands {
                        outcome.shots.push(zap(enemy, mind, sparker, hand, around));
                    }
                }
                _ => {}
            }
            if ended {
                let back = point_round(enemy.home, (0.0, sparker.back_within), rng);
                mind.point = back.to_array();
                mind.enter(GruntState::Home);
                mind.play(rules.sequences.walk, 10, false);
            }
        }
        // State 10.
        GruntState::Home => {
            let back = Vec3::from_array(mind.point);
            // Its walker doesn't slow to a stop: it turns round within `back_within`.
            let walker = Walker {
                arrive: 0.0,
                ..rules.chase
            };
            go(enemy, mind, &walker, back);
            if flat(back - enemy.position).length() < sparker.back_within {
                at_prey(mind, rules);
            }
        }
        // A hit: it stands through its hit sequence (no launch), then goes on.
        GruntState::React => {
            hold(enemy, mind);
            if ended {
                if prey.is_some() {
                    at_prey(mind, rules);
                } else {
                    alert(enemy, mind, sparker, rng);
                }
            }
        }
        _ => idle(mind, rules, rng),
    }
}

/// Seeing prey (sub-mode 2): at it (state 7), playing its walk.
fn at_prey(mind: &mut GruntMind, rules: &Grunt) {
    mind.enter_mode(GruntMode::Fighting);
    mind.enter(GruntState::Chase);
    mind.play(rules.sequences.walk, 10, false);
}

/// Idling (state 2, sub-mode 0) through its stand sequence.
fn idle(mind: &mut GruntMind, rules: &Grunt, rng: &mut SimRng) {
    mind.enter_mode(GruntMode::Calm);
    mind.enter(GruntState::Stand);
    mind.play(rules.sequences.stand, 10, true);
    mind.notice = brain::between(rng, rules.notice_ticks);
}

/// Standing alert (state 4, sub-mode 1), where it is, as it was.
fn alert(enemy: &mut EnemyMotion, mind: &mut GruntMind, sparker: &Sparker, rng: &mut SimRng) {
    hold(enemy, mind);
    mind.enter_mode(GruntMode::Alerted);
    mind.enter(GruntState::Stand);
    mind.alert = brain::between(rng, sparker.alert_ticks);
}

/// As it is set up (`0x3A9E60`): wandering, its notice drawn.
pub(super) fn start(
    enemy: &EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    sparker: &Sparker,
    rng: &mut SimRng,
) {
    wander(enemy, mind, rules, sparker, rng);
    mind.notice = brain::between(rng, rules.notice_ticks);
}

/// Wandering (state 3): a point `far` from home, for `wander_ticks`.
fn wander(
    enemy: &EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    sparker: &Sparker,
    rng: &mut SimRng,
) {
    mind.enter(GruntState::Wander);
    mind.play(rules.sequences.walk, 10, false);
    mind.point = point_round(enemy.home, sparker.far, rng).to_array();
    mind.wander_left = brain::between(rng, sparker.wander_ticks);
}

/// A point at a random bearing, `between` from `home`.
fn point_round(home: Vec3, (low, high): (f32, f32), rng: &mut SimRng) -> Vec3 {
    let bearing = rng.range_f32(0.0, std::f32::consts::TAU);
    let distance = rng.range_f32(low, high);
    home + brain::facing(bearing) * distance
}

/// Turning to its prey (`0x431F00`, the walker's turn).
fn face(enemy: &mut EnemyMotion, mind: &mut GruntMind, rules: &Grunt) {
    let way = flat(Vec3::from_array(mind.last_seen) - enemy.position);
    if way.length() > 1e-4 {
        let walker = &rules.chase;
        grunt::turn(
            enemy,
            mind,
            yaw_of(way),
            walker.turn_accel_degrees,
            walker.turn_degrees,
        );
    }
}

/// A zap (class 0x1B6F, `0x3A4AE0`) from `hand` toward its mark, `stretch` × the way there
/// but at most `most`, cut where it meets the world.
fn zap(
    enemy: &EnemyMotion,
    mind: &GruntMind,
    sparker: &Sparker,
    hand: &Point,
    around: &Surroundings,
) -> ShotMotion {
    let from = hand.on(enemy, mind.size);
    let mut way = (Vec3::from_array(mind.point) - from) * sparker.stretch;
    if way.length() > sparker.most {
        way = way.normalize() * sparker.most;
    }
    if way.length() < 1e-4 {
        way = enemy.facing() * sparker.most;
    }
    let tip = match around.world.cast_ray(from, way) {
        Some(wall) => from + way * wall.fraction,
        None => from + way,
    };
    // Still along its line from the hand: it doesn't move.
    let mut zap = ShotMotion::beam(from, Vec3::ZERO, &sparker.zap);
    zap.position = tip;
    zap
}
