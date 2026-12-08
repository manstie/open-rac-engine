//! UYA's class 6577, Veldin's gunboat (PLAN.md P1.22; `docs/research/enemies.md`, "Class
//! 6577"), as its update (`gunboat_update`, 0x3ADAC0) runs it, on the grunt's brain
//! ([`super::grunt`]): its search, sequences, hit reactions, death and flight are the
//! grunt's and the flyer's; what it does once it notices is its own. It turns to its prey
//! and fires a long sweep of shots over the ground about where its prey stood, or, with its
//! prey near, a quick burst at it; on a route it faces across it and slides along it toward
//! its prey (read in code; not traced).
//!
//! The gunner and grunts it carries on its points are only a look (`looks::RiderModel`):
//! carried, their own update doesn't run in the game either.
//!
//! Left out for now: its drop-in and level guard, its approach routes, the hit of 500 it gives itself with its prey behind it on its
//! route, leading the hero in a burst (the kit's heroes carry no velocity for it), and the
//! gun's aim held within its turret's reach.

use bevy::math::ops;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::brain::{self, EnemyMotion, Outcome, Surroundings, TICK, flat, wrap, yaw_of};
use super::def::ShotDef;
use super::grunt::{self, Grunt, GruntMind, GruntMode, GruntState};
use super::shot::ShotMotion;

/// The gunboat's own numbers. Speeds are the game's per frame × 60, accelerations × 3600.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Turret {
    /// Turning to its prey before a sweep (state 4, `walker_face`), until within
    /// `facing_degrees`.
    pub turn_accel_degrees: f32,
    pub turn_degrees: f32,
    pub facing_degrees: f32,
    pub sweep: Sweep,
    pub burst: Burst,
    /// On a route of two points (its spawn's patrol): sliding along it (sub-mode 2).
    #[serde(default)]
    pub slide: Option<Slide>,
    /// Where its shots leave, from its feet: its model's point 0xB, the gun's muzzle.
    pub muzzle_height: f32,
    pub muzzle_ahead: f32,
    pub shot: ShotDef,
}

/// The sweep (state 6): for `ticks`, its gun aimed over the ground at a point along the way
/// to where its prey stood as it began, at most `reach` away, from `near` past that (−2 u,
/// short of it) to `far` (8 u past) by a cosine ease, swung across ±`swing_degrees` at
/// `swing_speed` radians a second; a shot `first` ticks in, then every `every`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Sweep {
    pub sequence: u8,
    pub ticks: u32,
    pub reach: f32,
    pub near: f32,
    pub far: f32,
    pub swing_degrees: f32,
    pub swing_speed: f32,
    pub first: u32,
    pub every: u32,
}

/// The burst (state 7), with its prey within `range` across the ground: a shot at it every
/// `every` ticks, `shots` in all, turning to it, faster within `near`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Burst {
    pub sequence: u8,
    pub range: f32,
    pub shots: u32,
    pub every: u32,
    pub near: f32,
    /// °/s² and °/s of its turn, near and further.
    pub near_turn: (f32, f32),
    pub far_turn: (f32, f32),
}

/// Sliding along its route toward the end on its prey's side, at a speed eased toward the
/// cosine of its prey's way off its side (`approach_signed`), stopping `stop` short of the
/// end, and turning to face across its route (up × the route's way), its side along it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Slide {
    pub accel: f32,
    pub speed: f32,
    pub stop: f32,
    pub turn_accel_degrees: f32,
    pub turn_degrees: f32,
    /// Its route's way is from its last point to its first (pvar +0x34C), so it faces the
    /// other side of it.
    pub reversed: bool,
}

/// The gunboat's state beside the grunt's mind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct TurretMind {
    /// Ticks left of the sweep, to the next shot, and shots left of the burst.
    pub left: u32,
    pub next_shot: u32,
    pub shots: u32,
    /// The sweep's reach past its prey, its swing (radians) and the swing's way.
    pub reach: f32,
    pub swing: f32,
    pub swing_way: f32,
    /// Where its prey stood as the sweep began.
    pub base: [f32; 3],
    /// Its speed along its route, u/s.
    pub slide: f32,
}

/// One tick of what it does, in place of the grunt's notice and states.
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    turret: &Turret,
    around: &Surroundings,
    outcome: &mut Outcome,
) {
    let ended = grunt::sequence_ends(mind, rules);
    let prey = brain::prey(enemy, around);
    enemy.velocity = Vec3::ZERO;
    if mind.state == GruntState::React {
        // The reaction over, it stands (state 1) and its sub-mode moves it on.
        if ended {
            mind.enter(GruntState::Stand);
        }
        return;
    }
    let route = route(enemy, turret);

    // The sub-mode's rules.
    match (mind.mode, prey) {
        (GruntMode::Fighting, Some(prey)) => {
            if let (Some(slide), Some(route)) = (&turret.slide, route) {
                self::slide(enemy, mind, slide, route, prey.feet);
            }
            if flat(prey.feet - enemy.position).length() < turret.burst.range
                && mind.state != GruntState::Burst
            {
                start_burst(mind, turret);
            }
        }
        (GruntMode::Fighting, None) => {
            if matches!(mind.state, GruntState::Turn | GruntState::Stand) {
                calm(mind, rules);
            }
        }
        (_, Some(prey)) => fight(mind, rules, turret, route.is_some(), prey.feet),
        (_, None) => {
            if mind.state != GruntState::Stand {
                calm(mind, rules);
            }
        }
    }

    // The state's.
    match mind.state {
        GruntState::Turn => {
            if let Some(prey) = prey {
                let goal = yaw_of(flat(prey.feet - enemy.position));
                let (accel, top) = (turret.turn_accel_degrees, turret.turn_degrees);
                grunt::turn(enemy, mind, goal, accel, top);
                if wrap(goal - enemy.yaw).abs() < turret.facing_degrees.to_radians() {
                    start_sweep(mind, turret, prey.feet);
                }
            }
        }
        GruntState::Sweep => {
            let sweep = &turret.sweep;
            let aim = sweep_aim(enemy, mind, sweep, around);
            let gun = mind.gun();
            if gun.left > 0 {
                let t = gun.left as f32 / sweep.ticks as f32;
                gun.reach = cosine_ease(sweep.far, sweep.near, t);
                gun.swing += gun.swing_way * sweep.swing_speed * TICK;
                if gun.swing.abs() > sweep.swing_degrees.to_radians() {
                    gun.swing_way = -gun.swing_way;
                }
                gun.left -= 1;
            } else {
                after(mind, rules, turret, prey.map(|p| p.feet), route.is_some());
                return;
            }
            let gun = mind.gun();
            gun.next_shot = gun.next_shot.saturating_sub(1);
            if gun.next_shot == 0 {
                outcome.shots.push(fire(enemy, turret, aim));
                gun.next_shot = sweep.every;
            }
        }
        GruntState::Burst => {
            let burst = &turret.burst;
            let Some(prey) = prey else {
                after(mind, rules, turret, None, route.is_some());
                return;
            };
            if route.is_none() {
                let near = flat(prey.feet - enemy.position).length() < burst.near;
                let (accel, top) = if near {
                    burst.near_turn
                } else {
                    burst.far_turn
                };
                let goal = yaw_of(flat(prey.feet - enemy.position));
                grunt::turn(enemy, mind, goal, accel, top);
            }
            let gun = mind.gun();
            gun.next_shot = gun.next_shot.saturating_sub(1);
            if gun.next_shot == 0 {
                outcome.shots.push(fire(enemy, turret, prey.feet));
                gun.next_shot = burst.every;
                // The count is checked after the shot, from its start down past 0.
                if gun.shots == 0 {
                    after(mind, rules, turret, Some(prey.feet), route.is_some());
                    return;
                }
                gun.shots -= 1;
            }
        }
        _ => {}
    }
}

/// Its route: two points, as a gunboat with `slide` has.
fn route(enemy: &EnemyMotion, turret: &Turret) -> Option<(Vec3, Vec3)> {
    match (turret.slide, enemy.patrol.as_slice()) {
        (Some(_), &[first, last]) => Some((first, last)),
        _ => None,
    }
}

fn calm(mind: &mut GruntMind, rules: &Grunt) {
    mind.enter_mode(GruntMode::Calm);
    mind.enter(GruntState::Stand);
    mind.play(rules.sequences.idle[0], 10, false);
}

/// Noticing its prey at `at`: on a route straight to the sweep (sub-mode 2), else first
/// turning to it (sub-mode 1, state 4).
fn fight(mind: &mut GruntMind, rules: &Grunt, turret: &Turret, on_route: bool, at: Vec3) {
    mind.enter_mode(GruntMode::Fighting);
    if on_route {
        start_sweep(mind, turret, at);
    } else {
        mind.enter(GruntState::Turn);
        mind.play(rules.sequences.idle[0], 10, false);
    }
}

fn start_sweep(mind: &mut GruntMind, turret: &Turret, at: Vec3) {
    let sweep = &turret.sweep;
    mind.enter(GruntState::Sweep);
    mind.play(sweep.sequence, 10, false);
    let gun = mind.gun();
    *gun = TurretMind {
        left: sweep.ticks,
        next_shot: sweep.first,
        reach: sweep.near,
        swing: -sweep.swing_degrees.to_radians(),
        swing_way: 1.0,
        base: at.to_array(),
        ..*gun
    };
}

fn start_burst(mind: &mut GruntMind, turret: &Turret) {
    mind.enter(GruntState::Burst);
    mind.play(turret.burst.sequence, 10, false);
    mind.gun().next_shot = turret.burst.every;
    mind.gun().shots = turret.burst.shots;
}

/// The attack's end (state 8): calm, and at once fighting again with prey at `prey`.
fn after(mind: &mut GruntMind, rules: &Grunt, turret: &Turret, prey: Option<Vec3>, on_route: bool) {
    calm(mind, rules);
    if let Some(at) = prey {
        fight(mind, rules, turret, on_route, at);
    }
}

/// Where the sweep aims this tick: along the way to its prey's place as the sweep began, at
/// most `reach` away, `mind.reach` past it, on the ground, swung about it by `mind.swing`.
fn sweep_aim(enemy: &EnemyMotion, mind: &GruntMind, sweep: &Sweep, around: &Surroundings) -> Vec3 {
    let gun = mind.turret.unwrap_or_default();
    let base = Vec3::from_array(gun.base);
    let mut way = flat(base - enemy.position);
    let length = way.length();
    if length > sweep.reach {
        way *= sweep.reach / length;
    }
    let length = way.length();
    let way = way.normalize_or(enemy.facing()) * (length + gun.reach).max(0.0);
    let way = Quat::from_rotation_y(gun.swing) * way;
    let mut aim = enemy.position + way;
    const LOOK: f32 = 50.0;
    let from = Vec3::new(aim.x, base.y + 0.5, aim.z);
    aim.y = around
        .world
        .cast_ray(from, Vec3::NEG_Y * LOOK)
        .map_or(base.y, |hit| from.y - hit.fraction * LOOK);
    aim
}

/// A shot from its gun at `aim` (`gunboat_fire`).
fn fire(enemy: &EnemyMotion, turret: &Turret, aim: Vec3) -> ShotMotion {
    let from =
        enemy.position + Vec3::Y * turret.muzzle_height + enemy.facing() * turret.muzzle_ahead;
    let way = (aim - from).try_normalize().unwrap_or(enemy.facing());
    ShotMotion::new(from, way * turret.shot.speed, &turret.shot)
}

/// Sliding along its route toward the end on its prey's side, the faster the more its prey
/// is abeam (along the route, which lies along its side), and turning to face across it.
fn slide(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    slide: &Slide,
    route: (Vec3, Vec3),
    at: Vec3,
) {
    let (first, last) = route;
    let along = if slide.reversed {
        first - last
    } else {
        last - first
    };
    let ahead = enemy.facing();
    // Its left, its matrix's second row (+0xD0): along the route, toward its first point
    // (its last, reversed), so it makes for the end its prey is toward.
    let side = Vec3::new(ahead.z, 0.0, -ahead.x);
    let to = flat(at - enemy.position).normalize_or_zero();
    let across = side.dot(to) * if slide.reversed { -1.0 } else { 1.0 };
    let end = if across > 0.0 { first } else { last };
    let way = flat(end - enemy.position);
    if way.length() > slide.stop {
        // The game eases its speed in u/frame toward the cosine.
        let wanted = across.abs() * 60.0;
        let accel = slide.accel * TICK;
        let speed = &mut mind.gun().slide;
        *speed = (*speed + (wanted - *speed).clamp(-accel, accel)).min(slide.speed);
        enemy.velocity = way.normalize() * *speed;
    }
    // `gunboat_init` faces it across its route (up × along), so the route lies along its side.
    let goal = yaw_of(across_route(along));
    grunt::turn(
        enemy,
        mind,
        goal,
        slide.turn_accel_degrees,
        slide.turn_degrees,
    );
}

/// The way across a route running along `along`, to its left: up × along, as
/// `gunboat_init` and the kin's set-up face it.
fn across_route(along: Vec3) -> Vec3 {
    Vec3::new(along.z, 0.0, -along.x)
}

/// `cosine_ease`: `a` at `t` 0 to `b` at 1.
fn cosine_ease(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * (1.0 - ops::cos(std::f32::consts::PI * t)) / 2.0
}
