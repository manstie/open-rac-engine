//! UYA's class 6619, Florana's stinger (PLAN.md P1.22; `docs/research/enemies.md`, "Class
//! 6619"), as its update (0x3A1BA8 in Florana's image) runs it, on the grunt's brain
//! ([`super::grunt`]): a flying creature that bobs over the ground round its home, comes at
//! its prey on a curve (its chase's heading set off its prey's by an angle of its own),
//! stops within reach and strikes with its tail, then backs off from its prey and comes in
//! again. Fighting, it eases its height to its prey's middle. A hit kills it.
//!
//! Left out: its group's alert (hit, it wakes the rest of its group, which hover alert),
//! the level's area that keeps its wander in, the paths its chase follows (it flies
//! straight at its prey, turned by its angle), hiding while a cutscene plays, its lean as
//! it flies (its +0xF0, eased from its speed and turn) and its death's pieces and sound.

use bevy::math::ops;
use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{self, EnemyMotion, Outcome, Surroundings, TICK, flat, wrap, yaw_of};
use super::grunt::{self, Grunt, GruntMind, GruntMode, GruntState, Point, Walker};

/// The stinger's own numbers. Speeds are the game's per frame × 60, accelerations × 3600.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Sting {
    /// Its height over the ground below it, set as it starts (0.5, `stinger_init`).
    pub hover: f32,
    /// Its bob: up and down by `bob` u, `bob_degrees` a second round (0x1DDD64, 0x1DDD68).
    pub bob: f32,
    pub bob_degrees: f32,
    /// Its chase's heading is its prey's bearing turned by an angle in this range of
    /// degrees, either way at random, drawn as it starts (pvar +0x310).
    pub weave_degrees: (f32, f32),
    /// Fighting, it eases its height to its hero's feet plus `fight_height` (his middle,
    /// 0x1A4CB0) at `climb_speed` u/s, or to a foe's feet at `foe_climb_speed`.
    pub fight_height: f32,
    pub climb_speed: f32,
    pub foe_climb_speed: f32,
    /// It strikes (state 4) with its prey this near across the ground, from its chase.
    pub range: f32,
    /// The strike's blend in.
    pub blend: u32,
    /// Its turn to its prey through the strike (`walker_face`).
    pub turn_accel_degrees: f32,
    pub turn_degrees: f32,
    /// Then it backs off (state 5) to a point this far beyond it from its prey, a range,
    /// on `back_walker`, until within `back_arrived` of it or after `back_ticks`, playing
    /// `back` blended in over `blend`.
    pub back_off: (f32, f32),
    pub back_arrived: f32,
    pub back_ticks: u32,
    pub back_walker: Walker,
    pub back: u8,
}

/// What it draws as it starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct StingMind {
    /// Its chase's angle off its prey's bearing, radians (pvar +0x310).
    pub weave: f32,
    /// Its bob's phase as it started, radians (+0x308).
    pub bob: f32,
}

impl StingMind {
    pub(super) fn new(sting: &Sting, rng: &mut SimRng) -> Self {
        let (near, far) = sting.weave_degrees;
        let side = if rng.below(2) == 0 { 1.0 } else { -1.0 };
        Self {
            weave: rng.range_f32(near, far).to_radians() * side,
            bob: rng.range_f32(-std::f32::consts::PI, std::f32::consts::PI),
        }
    }
}

/// The states the stinger runs its own way; false for the rest, which the grunt's run.
#[allow(clippy::too_many_arguments)]
pub(super) fn act(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    sting: &Sting,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) -> bool {
    if mind.age == 0 {
        set_up(enemy, sting, around);
    }
    let ended = grunt::sequence_ends(mind, rules);
    match mind.state {
        // State 1: round home without end, a new point each time it comes near one.
        GruntState::Wander => {
            if mind.state_ticks == 0 {
                mind.point = grunt::wander_point(enemy, rules, rng).to_array();
            }
            let mut point = Vec3::from_array(mind.point);
            if flat(point - enemy.position).length() < rules.wander.arrived {
                point = grunt::wander_point(enemy, rules, rng);
                mind.point = point.to_array();
            }
            let wander = &rules.wander;
            let yaw = enemy.yaw;
            grunt::walk(enemy, mind, &wander.walker, yaw, point);
            let goal = yaw_of(flat(point - enemy.position));
            grunt::turn(
                enemy,
                mind,
                goal,
                wander.body_turn_accel_degrees,
                wander.body_turn_degrees,
            );
        }
        // State 3: at its prey along its bearing turned by its angle (`walker_path_step`).
        GruntState::Chase => {
            let walker = &rules.chase;
            let prey = brain::prey(enemy, around);
            let to = prey.map_or(Vec3::from_array(mind.last_seen), |prey| prey.feet);
            let way = flat(to - enemy.position);
            let weave = mind.sting.map_or(0.0, |sting| sting.weave);
            let goal = if way.length() > 1e-4 {
                wrap(yaw_of(way) + weave)
            } else {
                enemy.yaw
            };
            grunt::turn(
                enemy,
                mind,
                goal,
                walker.turn_accel_degrees,
                walker.turn_degrees,
            );
            grunt::walk(enemy, mind, walker, goal, to);
            if prey.is_some() && way.length() < sting.range {
                mind.enter(GruntState::Swing);
                mind.play(rules.sequences.swing, sting.blend, true);
                enemy.hit_players = 0;
                enemy.hit_foe = false;
            }
        }
        // State 4: stopped, turning to its prey, its tail's ball hurting.
        GruntState::Swing => {
            enemy.velocity = Vec3::new(0.0, enemy.velocity.y, 0.0);
            mind.speed = 0.0;
            let prey = brain::prey(enemy, around);
            if let Some(prey) = prey {
                let way = flat(prey.feet - enemy.position);
                if way.length() > 1e-4 {
                    let (accel, top) = (sting.turn_accel_degrees, sting.turn_degrees);
                    grunt::turn(enemy, mind, yaw_of(way), accel, top);
                }
            }
            let swing = &rules.swing;
            if let Some(ticks) = mind.ticks_in_sequence()
                && (swing.hit_ticks.0..=swing.hit_ticks.1).contains(&ticks)
            {
                let point = Point {
                    ahead: swing.ahead,
                    across: swing.across,
                    height: swing.height,
                };
                let ball = point.on(enemy, mind.size);
                grunt::strike(enemy, ball, swing.radius, &swing.hit, around, outcome);
            }
            if ended {
                mind.play(sting.back, sting.blend, false);
                // A foe it goes straight back at.
                if prey.is_some_and(|prey| prey.foe) {
                    mind.enter(GruntState::Chase);
                } else {
                    mind.enter(GruntState::BackOff);
                }
            }
        }
        // State 5: away from its prey, then at it again.
        GruntState::BackOff => {
            if mind.state_ticks == 0 {
                let from = brain::prey(enemy, around)
                    .map_or(Vec3::from_array(mind.last_seen), |prey| prey.feet);
                let away = flat(enemy.position - from)
                    .try_normalize()
                    .unwrap_or(-enemy.facing());
                let far = rng.range_f32(sting.back_off.0, sting.back_off.1);
                mind.point = (enemy.position + away * far).to_array();
            }
            let point = Vec3::from_array(mind.point);
            let way = flat(point - enemy.position);
            if way.length() < sting.back_arrived || mind.state_ticks >= sting.back_ticks {
                mind.enter(GruntState::Chase);
            } else {
                let walker = &sting.back_walker;
                let goal = yaw_of(way);
                let (accel, top) = (walker.turn_accel_degrees, walker.turn_degrees);
                grunt::turn(enemy, mind, goal, accel, top);
                grunt::walk(enemy, mind, walker, goal, point);
            }
        }
        _ => return false,
    }
    true
}

/// Its height as it starts: `hover` over the ground below it (a line down from 0.5 u
/// above it, as `stinger_init`'s), and its home with it.
fn set_up(enemy: &mut EnemyMotion, sting: &Sting, around: &Surroundings) {
    const LOOK_DOWN: f32 = 100.0;
    let from = enemy.position + Vec3::Y * 0.5;
    if let Some(ground) = around.world.cast_ray(from, Vec3::NEG_Y * LOOK_DOWN) {
        enemy.position.y = from.y - ground.fraction * LOOK_DOWN + sting.hover;
        enemy.home.y = enemy.position.y;
    }
}

/// After it has moved: fighting, its height eased to its prey's; and its bob, which moves
/// it straight up and down through the world as the game's does (`stinger_post_update`).
/// The easing, being faster, holds it at its prey's middle through the bob.
pub(super) fn heights(
    enemy: &mut EnemyMotion,
    mind: &GruntMind,
    sting: &Sting,
    around: &Surroundings,
) {
    if mind.mode == GruntMode::Fighting
        && let Some(prey) = brain::prey(enemy, around)
    {
        // The game eases to its hero's middle only while he is on the ground
        // (0x1A4F40); the kit's eases to it in the air too.
        let (goal, speed) = if prey.foe {
            (prey.feet.y, sting.foe_climb_speed)
        } else {
            (prey.feet.y + sting.fight_height, sting.climb_speed)
        };
        let step = speed * TICK;
        enemy.position.y += (goal - enemy.position.y).clamp(-step, step);
    }
    if let Some(start) = mind.sting {
        let rate = sting.bob_degrees.to_radians() * TICK;
        // Its offset is 0 before its first tick, so it bobs about where it started.
        let offset = |age: u32| {
            if age == 0 {
                0.0
            } else {
                sting.bob * ops::sin(start.bob + rate * age as f32)
            }
        };
        enemy.position.y += offset(mind.age + 1) - offset(mind.age);
    }
}
