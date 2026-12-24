//! UYA's class 5805, Florana's thrower (PLAN.md P1.22; `docs/research/enemies.md`, "Class
//! 5805"), as its update (0x347610 in Florana's image) runs its fight, on the grunt's brain
//! ([`super::grunt`]): with its prey near and before it, and nothing between, it throws
//! its blade (class 0x175C), which homes in on its prey and swings back round to its hand,
//! and while the blade is out it steps aside; once the blade is back it catches it and
//! runs on. Up close it swings the blade instead, with the grunt's swing.
//!
//! The blade is held in the thrower's mind rather than being a shot of its own, as the
//! thrower waits on it: it is simulated, rolled back and synced with its thrower. It isn't
//! a shot, so a Refractor doesn't stop it.
//!
//! Left out: its waiting for a trigger or a group, its paths, jumps and zip lines, the hops
//! over drops ahead of it, its looking at the blade as it steps aside (two joint layers),
//! the blade's trail and copies, and their sounds.

use bevy::math::ops;
use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{
    self, EnemyMotion, EnemyStrike, HeroStrike, Outcome, Surroundings, TICK, angle_off, between,
    flat,
};
use super::def::HeroHit;
use super::grunt::{self, Grunt, GruntMind, GruntState, Point, Walker};

/// The thrower's own numbers. Speeds are the game's per frame × 60, accelerations × 3600;
/// the blade's turns are shares of its angle a tick, as the game's are a frame's.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Throw {
    /// It throws from its chase (state 8) with its prey this near and within
    /// `face_degrees` of its facing, and nothing between them (state 0xD).
    pub range: f32,
    pub face_degrees: f32,
    /// Its throw: the sequence, blended in over this many ticks at random.
    pub sequence: u8,
    pub blend: (u32, u32),
    /// Ticks into it that the blade leaves, and that it starts to step aside.
    pub release_tick: u32,
    pub step_tick: u32,
    /// Stepping aside while the blade is out (states 0x11 and 0x12): to its left or its
    /// right at random, in these sequences, toward a point this far that way, on this
    /// walker, keeping its facing.
    pub step: [u8; 2],
    pub step_across: f32,
    pub step_walker: Walker,
    /// Catching the blade (state 0x13): the sequence, and ticks into it that it runs on.
    pub catch: u8,
    pub catch_tick: u32,
    /// Where the blade leaves and comes back to: its model's point 0, its hand, as the
    /// throw lets go.
    pub hand: Point,
    pub blade: Blade,
}

/// The blade's numbers (class 0x175C's update, 0x351308).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Blade {
    /// u/s, kept all its flight.
    pub speed: f32,
    /// The share of its angle to its goal it turns each tick, leaving: `throw_turn`, or
    /// `near_turn` with its prey within `near`, easing to `out_turn` by `turn_ease` a tick.
    pub throw_turn: f32,
    pub near_turn: f32,
    pub near: f32,
    pub out_turn: f32,
    pub turn_ease: f32,
    /// Its goal is its prey while beyond `follow` of it; within `turn_back` of its goal, or
    /// meeting the world, it turns back, its turn set to `passed_turn` or `wall_turn`, and
    /// eases to `back_turn`.
    pub follow: f32,
    pub turn_back: f32,
    pub passed_turn: f32,
    pub wall_turn: f32,
    pub back_turn: f32,
    /// Coming back, it is caught within `caught` of the hand, or after `back_ticks`.
    pub caught: f32,
    pub back_ticks: u32,
    /// It turns back too after this long out, or this far from its thrower, and flies
    /// through the world (the boss's).
    #[serde(default)]
    pub out_ticks: Option<u32>,
    #[serde(default)]
    pub leash: Option<f32>,
    #[serde(default)]
    pub through_walls: bool,
    /// It hurts what comes within `radius` of it, meets the world at `body`, and spins at
    /// this rate about its up axis.
    pub radius: f32,
    pub body: f32,
    pub spin_degrees: f32,
    /// How far over a hero's feet it aims: his middle (0x1A4CB0).
    pub aim_height: f32,
    pub hit: HeroHit,
}

/// The blade in flight (its moby's state and pvars).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct BladeMind {
    /// On its way back (its state 1).
    pub back: bool,
    pub position: [f32; 3],
    /// Where it was the tick before, for drawing between ticks.
    pub was: [f32; 3],
    /// u/s.
    pub velocity: [f32; 3],
    /// Its turn's share (pvar +0x14), its goal (+0x30) and its ticks on its way there or
    /// back.
    pub turn: f32,
    pub goal: [f32; 3],
    pub ticks: u32,
    /// Radians about its up axis.
    pub spin: f32,
    /// The heroes (by player bit) it has hurt this throw, and whether its thrower's foe.
    pub struck: u32,
    pub struck_foe: bool,
}

impl BladeMind {
    pub fn position(&self) -> Vec3 {
        Vec3::from_array(self.position)
    }
}

/// Into the throw from the chase, if it would: its prey near, before it and in sight.
pub(super) fn throws(
    enemy: &EnemyMotion,
    mind: &mut GruntMind,
    throw: &Throw,
    around: &Surroundings,
    rng: &mut SimRng,
) -> bool {
    let Some(prey) = brain::prey(enemy, around) else {
        return false;
    };
    let way = flat(prey.feet - enemy.position);
    if mind.blade.is_some()
        || way.length() >= throw.range
        || angle_off(enemy.yaw, way) >= throw.face_degrees.to_radians()
    {
        return false;
    }
    // From its body to where it aims (0x3D1388 from its origin to its target's place),
    // both lifted off the ground.
    let from = enemy.position + Vec3::Y * throw.blade.aim_height;
    if around
        .world
        .cast_ray(from, aim(prey, &throw.blade) - from)
        .is_some()
    {
        return false;
    }
    mind.enter(GruntState::Throw);
    mind.play(throw.sequence, between(rng, throw.blend), true);
    true
}

/// The throw's states: the throw, stepping aside, the catch.
pub(super) fn act(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    throw: &Throw,
    around: &Surroundings,
    rng: &mut SimRng,
) {
    let ticks = mind.ticks_in_sequence();
    match mind.state {
        GruntState::Throw => {
            grunt::brake(enemy, mind, &rules.chase);
            if ticks == Some(throw.release_tick) && mind.part == 0.0 {
                let hand = throw.hand.on(enemy, mind.size);
                let_go(enemy, mind, hand, enemy.facing(), &throw.blade, around);
            }
            if ticks.is_some_and(|ticks| ticks >= throw.step_tick) {
                mind.enter(GruntState::Strafe);
                mind.play(throw.step[rng.below(2) as usize], 10, true);
            }
        }
        GruntState::Strafe => {
            // To its left in the first sequence, its right in the second, as its facing
            // was: the point is always as far on.
            let left = if mind.sequence == throw.step[0] {
                1.0
            } else {
                -1.0
            };
            let ahead = enemy.facing();
            let side = Vec3::new(ahead.z, 0.0, -ahead.x) * left;
            step_aside(enemy, mind, &throw.step_walker, side, throw.step_across);
            if mind.blade.is_none() {
                mind.enter(GruntState::Catch);
                mind.play(throw.catch, 3, true);
            }
        }
        GruntState::Catch => {
            grunt::brake(enemy, mind, &rules.chase);
            if ticks.is_some_and(|ticks| ticks >= throw.catch_tick) {
                grunt::chase(mind, rules, 10);
            }
        }
        _ => {}
    }
}

/// A step toward a point `across` u along `side` from where it is (0x42DDE0): it moves
/// that way without turning, gathering the walker's speed, the point always as far on.
fn step_aside(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    walker: &Walker,
    side: Vec3,
    across: f32,
) {
    let wanted = walker.speed.min(ops::sqrt(
        2.0 * walker.accel * (across - walker.arrive).max(0.0),
    ));
    mind.speed += (wanted - mind.speed).clamp(-walker.accel * TICK, walker.accel * TICK);
    let along = side * mind.speed;
    enemy.velocity = Vec3::new(along.x, enemy.velocity.y, along.z);
}

/// The blade leaves its hand at `from` along `way`, its goal its prey (`thrower` state 0xD
/// at frame 18, along its facing).
pub(super) fn let_go(
    enemy: &EnemyMotion,
    mind: &mut GruntMind,
    from: Vec3,
    way: Vec3,
    blade: &Blade,
    around: &Surroundings,
) {
    let prey = brain::prey(enemy, around);
    let goal = prey.map_or(from + enemy.facing() * blade.follow, |prey| {
        aim(prey, blade)
    });
    let turn = if flat(goal - enemy.position).length() < blade.near {
        blade.near_turn
    } else {
        blade.throw_turn
    };
    mind.blade = Some(BladeMind {
        back: false,
        position: from.to_array(),
        was: from.to_array(),
        velocity: (way * blade.speed).to_array(),
        turn,
        goal: goal.to_array(),
        ticks: 0,
        spin: 0.0,
        struck: 0,
        struck_foe: false,
    });
}

/// Where it aims at its prey: a hero's middle (0x1A4CB0), a foe 1 u over its feet (the
/// thrower's health block's +0x10).
fn aim(prey: brain::Prey, blade: &Blade) -> Vec3 {
    if prey.foe {
        prey.feet + Vec3::Y
    } else {
        prey.feet + Vec3::Y * blade.aim_height
    }
}

/// A tick of the blade's flight while it is out, `hand` where it comes back to (class
/// 0x175C's update, and 0x1743's): it keeps its
/// speed, climbing or falling straight for its goal's height, and turns a share of the way
/// to its goal across the ground.
pub(super) fn fly_blade(
    enemy: &EnemyMotion,
    mind: &mut GruntMind,
    hand: Vec3,
    rules: &Blade,
    around: &Surroundings,
    outcome: &mut Outcome,
) {
    let prey = brain::prey(enemy, around);
    let Some(blade) = &mut mind.blade else {
        return;
    };
    blade.was = blade.position;
    let mut position = Vec3::from_array(blade.position);
    let mut velocity = Vec3::from_array(blade.velocity);
    let mut goal = Vec3::from_array(blade.goal);
    blade.ticks += 1;
    if blade.back {
        blade.turn = toward(blade.turn, rules.back_turn, rules.turn_ease);
        goal = hand;
    } else {
        blade.turn = toward(blade.turn, rules.out_turn, rules.turn_ease);
        if flat(goal - position).length() > rules.follow
            && let Some(prey) = prey
        {
            goal = aim(prey, rules);
        }
    }
    velocity = climb(velocity, position, goal, rules.speed);
    let motion = velocity * TICK;
    let wall = (!rules.through_walls)
        .then(|| around.world.cast_sphere(rules.body, position, motion))
        .flatten();
    position += motion * wall.map_or(1.0, |hit| hit.fraction);
    velocity = turn_toward(velocity, flat(goal - position), blade.turn);
    blade.spin = brain::wrap(blade.spin + rules.spin_degrees.to_radians() * TICK);

    if blade.back {
        if flat(hand - position).length() < rules.caught || blade.ticks >= rules.back_ticks {
            mind.blade = None;
            return;
        }
    } else if wall.is_some()
        || flat(goal - position).length() < rules.turn_back
        || rules.out_ticks.is_some_and(|most| blade.ticks > most)
        || rules
            .leash
            .is_some_and(|most| flat(position - enemy.position).length() > most)
    {
        blade.back = true;
        blade.ticks = 0;
        blade.turn = if wall.is_some() {
            rules.wall_turn
        } else {
            rules.passed_turn
        };
        goal = hand;
    }
    blade.position = position.to_array();
    blade.velocity = velocity.to_array();
    blade.goal = goal.to_array();
    hurt(enemy, blade, rules, position, velocity, around, outcome);
}

/// The blade's hurt, each hero once a throw, or its thrower's foe.
fn hurt(
    enemy: &EnemyMotion,
    blade: &mut BladeMind,
    rules: &Blade,
    at: Vec3,
    velocity: Vec3,
    around: &Surroundings,
    outcome: &mut Outcome,
) {
    let push = flat(velocity).normalize_or_zero() * rules.hit.knockback + Vec3::Y * rules.hit.lift;
    if let Some(foe) = enemy.foe
        && !blade.struck_foe
        && around
            .enemies
            .iter()
            .find(|other| other.entity == foe && other.alive)
            .is_some_and(|other| other.distance(at) <= rules.radius)
    {
        blade.struck_foe = true;
        outcome.foe_hits.push(EnemyStrike {
            target: foe,
            by: around.me,
            damage: rules.hit.damage as f32,
            push,
        });
    }
    if enemy.infected > 0 {
        return;
    }
    for hero in around.heroes.iter().filter(|hero| hero.alive) {
        let bit = 1u32 << (hero.player % 32);
        if blade.struck & bit != 0 || around.hero_shape.distance(hero.position, at) > rules.radius {
            continue;
        }
        blade.struck |= bit;
        outcome.hits.push(HeroStrike {
            player: hero.player,
            damage: rules.hit.damage,
            knockback: push,
        });
    }
}

/// `approach`: `value` moved toward `goal` by at most `step`.
fn toward(value: f32, goal: f32, step: f32) -> f32 {
    value + (goal - value).clamp(-step, step)
}

/// Its velocity at `speed`, rising or falling so as to reach `goal`'s height as it covers
/// the ground to it (`ballistic_launch_speed` without gravity).
fn climb(velocity: Vec3, from: Vec3, goal: Vec3, speed: f32) -> Vec3 {
    let across = flat(goal - from).length();
    let mut velocity = velocity;
    if across > 1e-4 {
        velocity.y = speed * (goal.y - from.y) / across;
    }
    velocity.normalize_or(Vec3::NEG_Z) * speed
}

/// `velocity` turned `share` of the angle between it and `to` (0x420738: about the axis
/// across both, by the share of the angle).
fn turn_toward(velocity: Vec3, to: Vec3, share: f32) -> Vec3 {
    let (Some(from), Some(to)) = (velocity.try_normalize(), to.try_normalize()) else {
        return velocity;
    };
    let Some(axis) = from.cross(to).try_normalize() else {
        return velocity;
    };
    let angle = ops::acos(from.dot(to).clamp(-1.0, 1.0));
    Quat::from_axis_angle(axis, angle * share.clamp(0.0, 1.0)) * velocity
}
