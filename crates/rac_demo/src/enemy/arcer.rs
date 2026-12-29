//! UYA's class 7158 (0x1BF6), Obani Gemini's arcer (PLAN.md P1.22;
//! `docs/research/enemies.md`, "Class 7158"): a lean biped in a spiked helmet that sends an
//! electric arc along the ground, as its update (0x3A81C8 in Obani Gemini's image) runs it,
//! in place of the grunt's notice and states ([`super::grunt`]). The name is ours.
//!
//! Calm, it stands, walks its patrol or wanders round home. Seeing prey, it walks up to it,
//! or, with places to fight from, goes from one to another of them, far from its prey. There
//! it charges for a second, then its arc goes straight on along the ground: a bar across its
//! way, wider as it goes ([`super::shot::Bar`]).
//!
//! Stand-ins: what it sees is prey within its sight, not its level areas (pvars +0x2C0,
//! +0x2C8); its places are the last of its patrol's points; its line of fire is from where
//! its arc leaves it, not from its gun as it charges; it gives up on a place it can't reach
//! in time; alert, it stands, where the game's goes on in the sequence it was in; and its
//! first wander goes as far as the others. Left out: the two that come out once a group is
//! gone, its group's alert, its sparks and its sounds.

use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{self, EnemyMotion, Outcome, Surroundings, angle_off, flat, yaw_of};
use super::def::ShotDef;
use super::grunt::{self, Grunt, GruntMind, GruntMode, GruntState, Point, Walker};
use super::heavy::{go, hold};
use super::shot::{Bar, ShotMotion};

/// An arcer's own numbers. Speeds are the game's per frame × 60, accelerations × 3600. It
/// goes after its prey and to its places on the grunt's `chase`, and wanders and patrols on
/// its `wander`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Arcer {
    /// How many of its patrol's last points are its places to fire from; those before them
    /// are its patrol, there and back.
    pub places: u8,
    /// Without a patrol it wanders (pvar +0x2EC unset), rather than standing.
    pub wanders: bool,
    /// Without places, it charges with its prey this near across the ground, facing it
    /// within this (state 4).
    pub near: f32,
    pub face_degrees: f32,
    /// At its place within this (state 7), it charges facing its prey within this; it gives
    /// the place up after `leave_ticks`. It goes only to places farther than `apart` from
    /// itself.
    pub arrived: f32,
    pub place_degrees: f32,
    pub leave_ticks: u32,
    pub apart: f32,
    /// Charging (state 5): this sequence round and round, for this long at least.
    pub charge: u8,
    pub charge_blend: u32,
    pub charge_ticks: u32,
    /// Firing (state 6): its arc leaves `muzzle` this many ticks into the sequence.
    pub fire: u8,
    pub fire_blend: u32,
    pub fire_ticks: u32,
    pub muzzle: Point,
    /// The arc (class 0x1C55), `over` the ground it finds within `seek` under or over its
    /// muzzle.
    pub over: f32,
    pub seek: f32,
    pub shot: ShotDef,
    pub bar: Bar,
    /// Losing its prey, it stays alert this long.
    pub alert_ticks: (u32, u32),
}

/// As its set-up leaves it (0x3A9580).
pub(super) fn start(
    enemy: &EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    arcer: &Arcer,
    rng: &mut SimRng,
) {
    // Drawn once: seeing prey again, it doesn't wait again.
    mind.notice = brain::between(rng, rules.notice_ticks);
    stroll(enemy, mind, rules, arcer, rng);
}

/// One tick of what it does, in place of the grunt's notice and states.
#[allow(clippy::too_many_arguments)]
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    arcer: &Arcer,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) {
    let ended = grunt::sequence_ends(mind, rules);
    let sees = brain::prey(enemy, around).is_some();
    let calm = mind.mode == GruntMode::Calm;
    match mind.state {
        // Sub-modes 0 (calm) and 1 (alert), noticing prey whatever it was doing.
        GruntState::Stand | GruntState::Wander if sees => {
            if calm && mind.notice > 0 {
                mind.notice -= 1;
                calmly(enemy, mind, rules, arcer, rng, ended);
            } else {
                mind.enter_mode(GruntMode::Fighting);
                close_in(enemy, mind, rules, arcer);
            }
        }
        GruntState::Stand | GruntState::Wander => {
            if !calm && mind.alert == 0 {
                mind.enter_mode(GruntMode::Calm);
            }
            calmly(enemy, mind, rules, arcer, rng, ended);
        }
        // Sub-mode 3: thrown by a hit ([`grunt::step`] moves it).
        GruntState::React => {
            if ended && !mind.flying {
                if sees {
                    mind.enter_mode(GruntMode::Fighting);
                    close_in(enemy, mind, rules, arcer);
                } else {
                    lose(enemy, mind, rules, arcer, rng);
                }
            }
        }
        // Sub-mode 2 losing its prey, whatever it was doing.
        _ if !sees => lose(enemy, mind, rules, arcer, rng),
        // State 4.
        GruntState::Chase => {
            let to = Vec3::from_array(mind.last_seen);
            go(enemy, mind, &rules.chase, to);
            let near = flat(to - enemy.position).length() < arcer.near;
            if near && faces(enemy, mind, arcer.face_degrees) {
                charge(enemy, mind, arcer);
            }
        }
        // State 7.
        GruntState::Strafe => {
            let to = Vec3::from_array(mind.point);
            let there = flat(to - enemy.position).length() < arcer.arrived;
            if !there && mind.state_ticks < arcer.leave_ticks {
                go(enemy, mind, &rules.chase, to);
                return;
            }
            face(enemy, mind, &rules.chase);
            if faces(enemy, mind, arcer.place_degrees) {
                charge(enemy, mind, arcer);
            }
        }
        // State 5.
        GruntState::Aimed => {
            face(enemy, mind, &rules.chase);
            if mind.state_ticks >= arcer.charge_ticks && clear(enemy, mind, arcer, around) {
                mind.enter(GruntState::Fire);
                mind.play(arcer.fire, arcer.fire_blend, true);
            }
        }
        // State 6.
        GruntState::Fire => {
            hold(enemy, mind);
            if mind.ticks_in_sequence() == Some(arcer.fire_ticks) {
                outcome.shots.push(arc(enemy, mind, arcer, around));
            }
            if ended {
                close_in(enemy, mind, rules, arcer);
            }
        }
        // Calmed by a gun, or a state it hasn't got.
        _ => {
            mind.enter_mode(GruntMode::Calm);
            stroll(enemy, mind, rules, arcer, rng);
        }
    }
}

/// States 1 to 3, 9 and 10: standing, walking its patrol, wandering, or looking round
/// between.
fn calmly(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    arcer: &Arcer,
    rng: &mut SimRng,
    ended: bool,
) {
    let [look, _] = rules.sequences.idle;
    let route = route(enemy, arcer);
    if mind.state == GruntState::Stand {
        grunt::brake(enemy, mind, &rules.chase);
        // Its look round over, it goes on, from the end of its patrol it is nearer; alert,
        // it stands.
        if mind.mode == GruntMode::Calm && mind.sequence == look && ended {
            if let Some(route) = route {
                let off = |point: usize| flat(enemy.patrol[point] - enemy.position).length();
                mind.back = off(route - 1) < off(0);
                enemy.next_point = if mind.back { route - 1 } else { 0 };
            }
            stroll(enemy, mind, rules, arcer, rng);
        }
        return;
    }
    if route.is_none() && !arcer.wanders {
        stroll(enemy, mind, rules, arcer, rng);
        return;
    }
    let walker = rules.wander.walker;
    let done = if let Some(route) = route {
        // There and back: `back` says which way.
        let to = enemy.patrol[enemy.next_point.min(route - 1)];
        go(enemy, mind, &walker, to);
        let last = if mind.back { 0 } else { route - 1 };
        let there = flat(to - enemy.position).length() <= 0.5;
        if there && enemy.next_point != last {
            enemy.next_point = if mind.back {
                enemy.next_point - 1
            } else {
                enemy.next_point + 1
            };
        }
        there && to == enemy.patrol[last]
    } else {
        let to = Vec3::from_array(mind.point);
        go(enemy, mind, &walker, to);
        if flat(to - enemy.position).length() < rules.wander.arrived {
            mind.point = grunt::wander_point(enemy, rules, rng).to_array();
        }
        mind.wander_left = mind.wander_left.saturating_sub(1);
        mind.wander_left == 0
    };
    if done {
        mind.enter(GruntState::Stand);
        mind.play(look, 10, false);
    }
}

/// Setting out calm: along its patrol, wandering, or standing.
fn stroll(
    enemy: &EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    arcer: &Arcer,
    rng: &mut SimRng,
) {
    let route = route(enemy, arcer);
    if route.is_none() && !arcer.wanders {
        mind.enter(GruntState::Stand);
        mind.play(rules.sequences.stand, 10, false);
        return;
    }
    mind.enter(GruntState::Wander);
    mind.play(rules.sequences.walk, 10, false);
    mind.point = grunt::wander_point(enemy, rules, rng).to_array();
    mind.wander_left = brain::between(rng, rules.wander.ticks);
}

/// How many of its patrol's points are its patrol, if any are.
fn route(enemy: &EnemyMotion, arcer: &Arcer) -> Option<usize> {
    let points = enemy.patrol.len().saturating_sub(arcer.places.into());
    (points > 0).then_some(points)
}

fn lose(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    arcer: &Arcer,
    rng: &mut SimRng,
) {
    hold(enemy, mind);
    mind.enter_mode(GruntMode::Alerted);
    mind.enter(GruntState::Stand);
    mind.play(rules.sequences.stand, 10, false);
    mind.alert = brain::between(rng, arcer.alert_ticks);
}

/// To its next place, or, without any, at its prey.
fn close_in(enemy: &EnemyMotion, mind: &mut GruntMind, rules: &Grunt, arcer: &Arcer) {
    mind.play(rules.sequences.run, 10, false);
    match pick_place(enemy, mind, arcer) {
        Some(place) => {
            mind.point = place.to_array();
            mind.enter(GruntState::Strafe);
        }
        None => mind.enter(GruntState::Chase),
    }
}

/// Over its places in their order: one farther from its prey than the last picked, or any
/// while that is where it already is, but none that near itself (state 7's first frame).
fn pick_place(enemy: &EnemyMotion, mind: &GruntMind, arcer: &Arcer) -> Option<Vec3> {
    let places = &enemy.patrol[route(enemy, arcer).unwrap_or(0)..];
    let prey = Vec3::from_array(mind.last_seen);
    let mut picked = *places.first()?;
    for &place in places {
        let farther = place.distance(prey) > picked.distance(prey);
        let here = picked.distance(enemy.position) < arcer.apart;
        if (farther || here) && place.distance(enemy.position) > arcer.apart {
            picked = place;
        }
    }
    Some(picked)
}

fn charge(enemy: &mut EnemyMotion, mind: &mut GruntMind, arcer: &Arcer) {
    hold(enemy, mind);
    mind.enter(GruntState::Aimed);
    mind.play(arcer.charge, arcer.charge_blend, true);
}

/// Standing, turning to where its prey was last.
fn face(enemy: &mut EnemyMotion, mind: &mut GruntMind, walker: &Walker) {
    let turning = mind.turn;
    grunt::brake(enemy, mind, walker);
    mind.turn = turning;
    let way = flat(Vec3::from_array(mind.last_seen) - enemy.position);
    if way.length() > 1e-4 {
        let (accel, top) = (walker.turn_accel_degrees, walker.turn_degrees);
        grunt::turn(enemy, mind, yaw_of(way), accel, top);
    }
}

fn faces(enemy: &EnemyMotion, mind: &GruntMind, degrees: f32) -> bool {
    let way = flat(Vec3::from_array(mind.last_seen) - enemy.position);
    angle_off(enemy.yaw, way) < degrees.to_radians()
}

/// Whether nothing solid stands between its gun and its prey.
fn clear(enemy: &EnemyMotion, mind: &GruntMind, arcer: &Arcer, around: &Surroundings) -> bool {
    let from = arcer.muzzle.on(enemy, mind.size);
    let at = around.hero_shape.centre(Vec3::from_array(mind.last_seen));
    around.world.cast_ray(from, at - from).is_none()
}

/// Its arc along the ground toward its prey (0x3ACE38).
fn arc(enemy: &EnemyMotion, mind: &GruntMind, arcer: &Arcer, around: &Surroundings) -> ShotMotion {
    let mut from = arcer.muzzle.on(enemy, mind.size);
    let way = flat(Vec3::from_array(mind.last_seen) - from)
        .try_normalize()
        .unwrap_or(enemy.facing());
    let top = from + Vec3::Y * arcer.seek;
    let down = Vec3::NEG_Y * (2.0 * arcer.seek);
    if let Some(ground) = around.world.cast_ray(top, down) {
        from = top + down * ground.fraction + Vec3::Y * arcer.over;
    }
    ShotMotion::bar(from, way * arcer.shot.speed, &arcer.shot, arcer.bar)
}
