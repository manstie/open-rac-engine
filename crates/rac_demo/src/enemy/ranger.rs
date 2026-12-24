//! UYA's class 6886 (0x1AE6), the rangers, the heroes' own soldiers (PLAN.md P1.22;
//! `docs/research/enemies.md`, "Class 6886" and "Class 7032"), on the grunt's brain
//! ([`super::grunt`]) in place of the grunt's notice and states: here the ranger (update
//! 0x3C7618) and what drives it, class 0x1B78 (0x3320A0), are one. Each is an ally
//! ([`super::def::EnemyDef::ally`]): the enemies are its prey, and it is theirs.
//!
//! In two halves, as the trooper is ([`super::trooper::TopMind`]). Seeing an enemy it runs
//! to within 5 u of it, round what is in the way, and stands firing a bolt every half
//! second, its top turning to its prey by itself and its legs stepping round only when that
//! is too far to the side. One with [`Cover`] keeps its place instead, ducking, then
//! standing up to fire.
//!
//! Stand-ins: its orders, set by a level's script (class 0x1B77), are one here, to fight
//! round its post, walking back to it once it has nothing to fight; and its bolts are the
//! kit's balls, at one speed. Left out: its other orders (paths, following a hero, scripted
//! scenes), its throw, its jump and its jets out of a dropship, its explosion and its
//! sounds.

use bevy::math::ops;
use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{self, EnemyMotion, Outcome, Surroundings, flat, yaw_of};
use super::def::ShotDef;
use super::grunt::{self, Grunt, GruntMind, GruntMode, GruntState, MAX_SEQUENCES, Point, Walker};
use super::heavy::{go, hold};
use super::shot::ShotMotion;
use super::trooper::{TopHold, TopMind};

/// A ranger's own numbers. Speeds are the game's per frame × 60, accelerations × 3600;
/// ticks into a sequence are its frames × 2.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Ranger {
    /// It runs until its prey is this near, then fires until it is farther than `far`.
    pub near: f32,
    pub far: f32,
    /// It looks with its wider sight for this long after it last had prey.
    pub keen_ticks: (u32, u32),
    /// Its feet's sequence stepping round, and its walk back to its post by `walk`.
    pub walk: Walker,
    /// Its gaits' sequences' speeds: this much of its share of its speed, itself at least
    /// `least_share` (running, then walking).
    pub run_rate: f32,
    pub walk_rate: f32,
    pub least_share: f32,
    /// Standing, it plays its `stand` one time in this many and shifts (`idle`) otherwise,
    /// at a speed in `stand_rate`.
    pub stand_one_in: u32,
    pub stand_rate: (f32, f32),
    /// Firing: this sequence at `fire_rate`, begun again after `fire_ticks` of it over a
    /// blend of `fire_blend`, a bolt each time it begins.
    pub fire: u8,
    pub fire_rate: f32,
    pub fire_ticks: u32,
    pub fire_blend: u32,
    /// Its top turns this far to its prey by itself; beyond, its legs step round until
    /// within `settled_degrees`, turning by these.
    pub twist_degrees: f32,
    pub settled_degrees: f32,
    pub turn_accel_degrees: f32,
    pub turn_degrees: f32,
    /// How much of what is left its top turns in a tick.
    pub top_ease: f32,
    /// This share of its bolts goes to its prey's middle; the others go up to `stray` u off
    /// on each axis and do no damage.
    pub aimed_share: f32,
    pub stray: f32,
    /// Its bolts go at most this far to either side of its top's way.
    pub spread_degrees: f32,
    /// Its legs' point 0, where its top is, and its rifle's muzzle, its top's point 0, from
    /// there, as it fires.
    pub waist: Point,
    pub muzzle: Point,
    pub shot: ShotDef,
    /// It keeps its place, firing from cover.
    #[serde(default)]
    pub cover: Option<Cover>,
    /// Its top's sequences' lengths, in ticks.
    #[serde(with = "grunt::sequence_ticks")]
    pub top_ticks: [u32; MAX_SEQUENCES],
}

/// Firing from cover (its brain's state 0xB).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cover {
    /// Crouching, crouched, and standing up.
    pub crouch: u8,
    pub crouched: u8,
    pub rise: u8,
    pub down_ticks: (u32, u32),
    /// Up, it fires for this long, and to its last bolt's end.
    pub fire_ticks: (u32, u32),
}

/// How long it keeps to a way round something before it looks for another.
const WAY_TICKS: u32 = 8;
/// The most it goes round by, and at a time (`ranger_way_to`), and how far on at least.
const WAY_STEP_DEGREES: f32 = 10.0;
const WAY_STEPS: u32 = 10;
const WAY_LEAST: f32 = 12.0;
/// How high over its feet it looks along its way.
const WAY_HEIGHT: f32 = 1.0;
/// Its post is this near once it is back.
const AT_POST: f32 = 0.75;

/// As its brain shows it (`ranger_brain_init`): standing at its post.
pub(super) fn start(
    enemy: &EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    ranger: &Ranger,
    rng: &mut SimRng,
) {
    mind.top = Some(TopMind::new(rules.sequences.stand));
    mind.point = enemy.home.to_array();
    mind.enter(GruntState::Stand);
    idle(mind, rules, ranger, rng, 0);
}

/// One tick of what it does, in place of the grunt's notice and states.
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    ranger: &Ranger,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) {
    let ended = grunt::sequence_ends(mind, rules) && mind.state_ticks > 0;
    let prey = brain::prey(enemy, around);
    // Its brain waits while it reels (interface +0x6C).
    if mind.state == GruntState::React {
        if mind.state_ticks == 0 {
            let sequence = mind.sequence;
            play_top(mind, sequence, 3);
        }
        if ended && !mind.flying {
            settle_down(enemy, mind, rules, ranger, prey.is_some(), rng);
        }
        tick_top(enemy, mind, ranger, None);
        return;
    }
    if prey.is_some() {
        if mind.mode != GruntMode::Fighting {
            mind.enter_mode(GruntMode::Fighting);
        }
        if mind.alert <= ranger.keen_ticks.0 {
            mind.alert = brain::between(rng, ranger.keen_ticks);
        }
    } else if mind.mode != GruntMode::Calm && mind.alert == 0 {
        mind.enter_mode(GruntMode::Calm);
    }
    match mind.state {
        GruntState::Chase => run(enemy, mind, rules, ranger, prey, around, rng),
        GruntState::Home => {
            let post = enemy.home;
            if prey.is_some() || flat(post - enemy.position).length() < AT_POST {
                settle_down(enemy, mind, rules, ranger, prey.is_some(), rng);
            } else {
                go(enemy, mind, &ranger.walk, post);
                gait(mind, &ranger.walk, ranger.walk_rate, ranger.least_share);
            }
        }
        GruntState::Fire => match prey {
            Some(prey) => {
                let off = enemy.position.distance(prey.feet);
                if ranger.cover.is_none() && off > ranger.far {
                    chase(mind, rules);
                } else {
                    let begun = fire(enemy, mind, rules, ranger, &prey, rng, outcome);
                    // Its time up, it ducks as it would begin its next bolt.
                    if let Some(cover) = ranger.cover.filter(|_| begun && mind.notice == 0) {
                        mind.enter(GruntState::Lower);
                        both(mind, cover.crouch, 10);
                    }
                }
                mind.notice = mind.notice.saturating_sub(1);
            }
            None => settle_down(enemy, mind, rules, ranger, false, rng),
        },
        // Crouching, crouched, and standing up again.
        GruntState::Lower | GruntState::Cover | GruntState::Rise => {
            cover(enemy, mind, rules, ranger, ended, prey.is_some(), rng);
        }
        _ => {
            hold(enemy, mind);
            if prey.is_some() {
                settle_down(enemy, mind, rules, ranger, true, rng);
            } else if mind.mode == GruntMode::Calm
                && flat(enemy.home - enemy.position).length() > AT_POST
            {
                mind.enter(GruntState::Home);
                both(mind, rules.sequences.walk, 10);
            } else if ended {
                idle(mind, rules, ranger, rng, 10);
            }
        }
    }
    let aim = (mind.state == GruntState::Fire)
        .then_some(prey)
        .flatten()
        .map(|prey| prey.feet);
    tick_top(enemy, mind, ranger, aim);
}

/// What it does next where it is: with prey, after it or, one with cover, down behind that;
/// without, it stands.
fn settle_down(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    ranger: &Ranger,
    prey: bool,
    rng: &mut SimRng,
) {
    match (prey, &ranger.cover) {
        (true, Some(cover)) => {
            hold(enemy, mind);
            mind.enter(GruntState::Lower);
            both(mind, cover.crouch, 10);
        }
        (true, None) => chase(mind, rules),
        (false, _) => {
            hold(enemy, mind);
            mind.enter(GruntState::Stand);
            idle(mind, rules, ranger, rng, 10);
        }
    }
}

fn chase(mind: &mut GruntMind, rules: &Grunt) {
    mind.enter(GruntState::Chase);
    both(mind, rules.sequences.run, 10);
}

/// Its brain's state 7: to its prey, or to where that was, until near enough to fire.
fn run(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    ranger: &Ranger,
    prey: Option<brain::Prey>,
    around: &Surroundings,
    rng: &mut SimRng,
) {
    let goal = Vec3::from_array(mind.last_seen);
    if enemy.position.distance(goal) < ranger.near {
        if prey.is_some() {
            mind.enter(GruntState::Fire);
            begin_fire(mind, ranger);
        } else {
            settle_down(enemy, mind, rules, ranger, false, rng);
        }
        return;
    }
    if prey.is_none() && mind.mode == GruntMode::Calm {
        settle_down(enemy, mind, rules, ranger, false, rng);
        return;
    }
    if mind.state_ticks.is_multiple_of(WAY_TICKS) {
        mind.point = way_to(enemy, goal, around).to_array();
    }
    go(enemy, mind, &rules.chase, Vec3::from_array(mind.point));
    gait(mind, &rules.chase, ranger.run_rate, ranger.least_share);
}

/// `ranger_way_to`: `goal` itself, or, with the level between them, the first clear way to
/// either side of it, 10° at a time.
fn way_to(enemy: &EnemyMotion, goal: Vec3, around: &Surroundings) -> Vec3 {
    let up = Vec3::Y * WAY_HEIGHT;
    let from = enemy.position + up;
    let clear = |to: Vec3| around.world.cast_ray(from, to - from).is_none();
    if clear(goal + up) {
        return goal;
    }
    let way = flat(goal - enemy.position);
    let far = way.length().max(WAY_LEAST);
    (1..=WAY_STEPS)
        .flat_map(|step| {
            let turn = (WAY_STEP_DEGREES * step as f32).to_radians();
            [turn, -turn]
        })
        .map(|turn| enemy.position + brain::facing(yaw_of(way) + turn) * far)
        .find(|to| clear(*to + up))
        .unwrap_or(goal)
}

/// Its state 0xE toward `prey`. Gives whether a bolt's sequence is
/// about to begin again.
fn fire(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    ranger: &Ranger,
    prey: &brain::Prey,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) -> bool {
    hold(enemy, mind);
    let way = flat(prey.feet - enemy.position);
    let off = brain::angle_off(enemy.yaw, way);
    let stepping = mind.sequence == rules.sequences.walk;
    if stepping || off > ranger.twist_degrees.to_radians() {
        if !stepping {
            mind.play(rules.sequences.walk, 10, true);
            play_top(mind, rules.sequences.stand, 10);
        }
        grunt::turn(
            enemy,
            mind,
            yaw_of(way),
            ranger.turn_accel_degrees,
            ranger.turn_degrees,
        );
        // Its feet keep pace with its turn (6 × its share of it).
        mind.rate = (6.0 * mind.turn.abs() / ranger.turn_degrees.to_radians()).min(4.0);
        if brain::angle_off(enemy.yaw, way) <= ranger.settled_degrees.to_radians() {
            begin_fire(mind, ranger);
        }
        return false;
    }
    if mind.ticks_in_sequence() == Some(0) && mind.part == 0.0 {
        let shot = bolt(enemy, mind, ranger, prey.centre, rng);
        outcome.shots.push(shot);
    }
    let again = mind
        .ticks_in_sequence()
        .is_some_and(|ticks| ticks >= ranger.fire_ticks);
    if again {
        begin_fire(mind, ranger);
    }
    again
}

fn begin_fire(mind: &mut GruntMind, ranger: &Ranger) {
    mind.turn = 0.0;
    both(mind, ranger.fire, ranger.fire_blend);
    mind.rate = ranger.fire_rate;
    if let Some(top) = &mut mind.top {
        top.rate = ranger.fire_rate;
    }
}

/// `ranger_fire`: at its prey's middle, `at`, or a stray that does no damage.
fn bolt(
    enemy: &EnemyMotion,
    mind: &GruntMind,
    ranger: &Ranger,
    mut at: Vec3,
    rng: &mut SimRng,
) -> ShotMotion {
    let top = mind.top.map_or(0.0, |top| top.yaw);
    let top_yaw = enemy.yaw + top;
    let ahead = brain::facing(top_yaw);
    let right = Vec3::new(-ahead.z, 0.0, ahead.x);
    let muzzle = &ranger.muzzle;
    let from = ranger.waist.on(enemy, mind.size)
        + (ahead * muzzle.ahead + right * muzzle.across + Vec3::Y * muzzle.height) * mind.size;
    let aimed = rng.unit_f32() < ranger.aimed_share;
    let mut def = ranger.shot;
    if !aimed {
        let stray = ranger.stray;
        for axis in 0..3 {
            at[axis] += rng.range_f32(-stray, stray);
        }
        def.hit.damage = 0;
    }
    let way = at - from;
    let most = ranger.spread_degrees.to_radians();
    let yaw = top_yaw + brain::wrap(yaw_of(flat(way)) - top_yaw).clamp(-most, most);
    let pitch = ops::atan2(way.y, flat(way).length().max(1e-3));
    let direction = brain::facing(yaw) * ops::cos(pitch) + Vec3::Y * ops::sin(pitch);
    ShotMotion::new(from, direction * def.speed, &def)
}

/// Its brain's state 0xB: down for a while, then up to fire.
fn cover(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    ranger: &Ranger,
    ended: bool,
    prey: bool,
    rng: &mut SimRng,
) {
    hold(enemy, mind);
    let Some(cover) = &ranger.cover else {
        settle_down(enemy, mind, rules, ranger, prey, rng);
        return;
    };
    match mind.state {
        GruntState::Lower if ended => {
            mind.enter(GruntState::Cover);
            both(mind, cover.crouched, 10);
            mind.notice = brain::between(rng, cover.down_ticks);
        }
        GruntState::Cover => {
            mind.notice = mind.notice.saturating_sub(1);
            if mind.notice == 0 {
                mind.enter(GruntState::Rise);
                both(mind, cover.rise, 3);
            }
        }
        GruntState::Rise if ended => {
            if prey {
                mind.enter(GruntState::Fire);
                begin_fire(mind, ranger);
                mind.notice = brain::between(rng, cover.fire_ticks);
            } else {
                settle_down(enemy, mind, rules, ranger, false, rng);
            }
        }
        _ => {}
    }
}

/// Standing (its brain's state 9): its next sequence.
fn idle(mind: &mut GruntMind, rules: &Grunt, ranger: &Ranger, rng: &mut SimRng, blend: u32) {
    let sequence = if rng.below(ranger.stand_one_in.max(1)) == 0 {
        rules.sequences.stand
    } else {
        rules.sequences.idle[0]
    };
    both(mind, sequence, blend);
    let rate = rng.range_f32(ranger.stand_rate.0, ranger.stand_rate.1);
    mind.rate = rate;
    if let Some(top) = &mut mind.top {
        top.rate = rate;
    }
}

/// Its gait's sequence's speed, by its share of its walker's.
fn gait(mind: &mut GruntMind, walker: &Walker, rate: f32, least: f32) {
    let share = (mind.speed / walker.speed.max(f32::EPSILON)).max(least);
    mind.rate = share * rate;
    if let Some(top) = &mut mind.top {
        top.rate = mind.rate;
    }
}

/// `ranger_play`: a sequence on both its halves.
fn both(mind: &mut GruntMind, sequence: u8, blend: u32) {
    mind.play(sequence, blend, true);
    play_top(mind, sequence, blend);
}

fn play_top(mind: &mut GruntMind, sequence: u8, blend: u32) {
    if let Some(top) = &mut mind.top {
        top.play(sequence, blend);
    }
}

/// Its top's tick: turning to `aim` while it fires, back to its legs' way otherwise.
fn tick_top(enemy: &EnemyMotion, mind: &mut GruntMind, ranger: &Ranger, aim: Option<Vec3>) {
    let Some(top) = &mut mind.top else {
        return;
    };
    let goal = match aim.map(|aim| flat(aim - enemy.position)) {
        Some(way) if way.length() > 1e-4 => brain::wrap(yaw_of(way) - enemy.yaw),
        _ => 0.0,
    };
    top.hold = if aim.is_some() {
        TopHold::Prey
    } else {
        TopHold::Waist
    };
    top.yaw += (goal - top.yaw) * ranger.top_ease;
    top.tick(&ranger.top_ticks);
}
