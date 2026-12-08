//! UYA's dropship (PLAN.md P1.22; `docs/research/enemies.md`, "Class 6476"): the pilot class
//! 0x194C (`dropship_pilot_update`, 0x3A8ED0) flying class 0x1A90's body, on the grunt's
//! brain ([`super::grunt`]) for its hits, death and looks. Parked out of sight, it waits
//! until it is sent; then it flies its route to its stop, lets its group out one by one
//! from the drop points at its back, and flies back the way it came to park again.
//!
//! The kit's route is the spawn's patrol, its last point the stop, and it leaves the way it
//! came; the game's runs up to four paths with a stop each, then a path of its own out.
//! What sends it is a hero near its stop with some of its group waiting, where the game's
//! is a level flag, a group's or a moby's end, or a gunboat's death. Its bob is its looks'
//! (`looks::play_enemy_rigs`). Left out: its pitch and banking in the turns, its guns
//! (Veldin's never fire), and its sounds.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::brain::{self, CargoDrop, EnemyMotion, Outcome, Surroundings, flat, yaw_of};
use super::def::EnemyDef;
use super::grunt::{self, Grunt, GruntMind, GruntState, Point};

/// The dropship's numbers (`dropship_pilot_fly`, the dropship's vehicle description at
/// 0x2BB0F0, and the pilot's pvars on Veldin).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Dropship {
    /// A hero this near its stop across the ground sends it, while some of its group wait
    /// [placeholder: the game's is a level flag, Veldin's 45].
    pub trigger: f32,
    /// u/s along its route (the game's 20), times `scale_in` on the way in (+0xC64) and
    /// `scale_out` on the way out (+0xC68).
    pub speed: f32,
    pub scale_in: f32,
    pub scale_out: f32,
    /// u/s² it gathers speed at, from the first with its way behind it to the second with
    /// it ahead (the cosine × 1.3), times (2 × the scale + 1) / 3.
    pub accel: (f32, f32),
    /// Its yaw's turn, °/s² and °/s (`angle_approach`).
    pub turn_accel_degrees: f32,
    pub turn_degrees: f32,
    /// This near a point of its route it makes for the next.
    pub arrived: f32,
    /// At its stop: ticks before the first drop (+0xCB0), between drops (+0xCC0) and after
    /// the last (+0xCD0).
    pub first_drop: u32,
    pub between_drops: u32,
    pub after_drops: u32,
    /// Where its cargo leaves, from its feet, each facing its yaw (°) against the
    /// dropship's, taken in turn.
    pub drop_points: [DropPoint; 3],
    /// Its sequences while it flies and on a hit (its vehicle's +0x68 and +0x70).
    pub fly_sequence: u8,
    pub hit_sequence: u8,
    /// Parked again, ticks before it can be sent once more [the kit's: the game's goes
    /// once].
    pub rest_ticks: u32,
}

/// A drop point: its point 8 and the vehicle's offset from it (halved along the ground, as
/// `dropship_cargo_drop` does), and the way the cargo faces.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DropPoint {
    pub at: Point,
    pub yaw_degrees: f32,
}

/// Where a dropship is on its run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct RunMind {
    /// The point of its route it makes for: 0 is the first of its patrol.
    pub leg: u8,
    /// On its way back.
    pub back: bool,
    /// How many it has dropped this run, and the ticks before the next drop, or before it
    /// can be sent again while parked.
    pub dropped: u8,
    pub wait: u32,
}

/// A hit's flinch (sub-mode 3): its hit sequence, flying on.
pub(super) fn flinch(mind: &mut GruntMind, dropship: &Dropship) {
    mind.play(dropship.hit_sequence, 3, true);
}

/// One tick of a dropship.
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    def: &EnemyDef,
    rules: &Grunt,
    dropship: &Dropship,
    around: &Surroundings,
    outcome: &mut Outcome,
) {
    // Its hit played out, it flies on with its own sequence.
    if mind.sequence == dropship.hit_sequence && grunt::sequence_ends(mind, rules) {
        mind.play(dropship.fly_sequence, 3, true);
    }
    match mind.state {
        GruntState::Waiting => park(enemy, mind, dropship, around),
        GruntState::Fly => fly(enemy, mind, dropship),
        GruntState::Unload => unload(enemy, mind, dropship, around, outcome),
        // A dropship knows nothing else; whatever put it there, it parks.
        _ => {
            mind.enter(GruntState::Waiting);
            enemy.position = enemy.home;
        }
    }
    if mind.state != GruntState::Waiting {
        brain::glide(enemy, def, around);
    }
}

/// Parked out of sight at home: sent once rested, with a hero near its stop and some of its
/// group waiting.
fn park(enemy: &mut EnemyMotion, mind: &mut GruntMind, dropship: &Dropship, around: &Surroundings) {
    enemy.velocity = Vec3::ZERO;
    mind.speed = 0.0;
    mind.run.wait = mind.run.wait.saturating_sub(1);
    let Some(stop) = enemy.patrol.last().copied() else {
        return;
    };
    let near = around
        .heroes
        .iter()
        .any(|hero| hero.alive && flat(hero.position - stop).length() <= dropship.trigger);
    if mind.run.wait > 0 || !near || !cargo_waiting(enemy, around) {
        return;
    }
    enemy.position = enemy.home;
    enemy.yaw = enemy.home_yaw;
    mind.run = RunMind::default();
    mind.enter(GruntState::Fly);
    mind.play(dropship.fly_sequence, 0, true);
}

/// Whether any of its group waits to be dropped (`dropship_cargo_ready`).
fn cargo_waiting(enemy: &EnemyMotion, around: &Surroundings) -> bool {
    enemy.group.is_some()
        && around
            .enemies
            .iter()
            .any(|other| other.entity != around.me && other.waiting == enemy.group)
}

/// Its route in: its patrol, the stop last. Back: the same the other way, then home.
fn route(enemy: &EnemyMotion, back: bool) -> Vec<Vec3> {
    if back {
        let mut points: Vec<Vec3> = enemy.patrol.iter().rev().skip(1).copied().collect();
        points.push(enemy.home);
        points
    } else {
        enemy.patrol.clone()
    }
}

/// Along its route (`dropship_pilot_fly`): its speed eased to the route's, braking to stop
/// at the stop, its yaw turned to the way it goes.
fn fly(enemy: &mut EnemyMotion, mind: &mut GruntMind, dropship: &Dropship) {
    let points = route(enemy, mind.run.back);
    let Some(&goal) = points.get(usize::from(mind.run.leg)) else {
        arrive(enemy, mind, dropship);
        return;
    };
    let last = usize::from(mind.run.leg) + 1 == points.len();
    // In, it comes right to its stop; anywhere else it turns for the next point short of it.
    let stopping = last && !mind.run.back;
    let to = goal - enemy.position;
    let distance = to.length();
    if distance <= if stopping { 0.05 } else { dropship.arrived } {
        mind.run.leg += 1;
        if stopping {
            enemy.position = goal;
        }
        if last {
            arrive(enemy, mind, dropship);
        }
        return;
    }
    let way = to / distance;
    let scale = if mind.run.back {
        dropship.scale_out
    } else {
        dropship.scale_in
    };
    let ahead = flat(way).normalize_or_zero().dot(enemy.facing());
    let lean = (ahead * 1.3).clamp(0.0, 1.0);
    let accel = (dropship.accel.0 + (dropship.accel.1 - dropship.accel.0) * lean)
        * (2.0 * scale + 1.0)
        / 3.0;
    let mut wanted = dropship.speed * scale;
    // In, it stops at its stop; its route's own easing isn't read, so the walker's
    // braking stands in.
    if stopping {
        wanted = wanted.min(bevy::math::ops::sqrt(2.0 * accel * distance));
    }
    mind.speed += (wanted - mind.speed).clamp(-accel * brain::TICK, accel * brain::TICK);
    // Never past the point in one tick.
    let step = mind.speed.min(distance / brain::TICK);
    enemy.velocity = way * step;
    let across = flat(way);
    if across.length() > 1e-3 {
        let (accel, top) = (dropship.turn_accel_degrees, dropship.turn_degrees);
        grunt::turn(enemy, mind, yaw_of(across), accel, top);
    }
}

/// At the end of its route: in, it stops to unload; back, it parks.
fn arrive(enemy: &mut EnemyMotion, mind: &mut GruntMind, dropship: &Dropship) {
    enemy.velocity = Vec3::ZERO;
    mind.speed = 0.0;
    if mind.run.back {
        enemy.position = enemy.home;
        enemy.yaw = enemy.home_yaw;
        mind.run.wait = dropship.rest_ticks;
        mind.enter(GruntState::Waiting);
    } else {
        mind.run.wait = dropship.first_drop;
        mind.enter(GruntState::Unload);
    }
}

/// At its stop, facing along its route's last leg: one of its group out at a time from
/// its drop points in turn, until none wait; then back.
fn unload(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    dropship: &Dropship,
    around: &Surroundings,
    outcome: &mut Outcome,
) {
    enemy.velocity = Vec3::ZERO;
    let points = &enemy.patrol;
    let leg = match points.len() {
        0 => Vec3::ZERO,
        1 => points[0] - enemy.home,
        n => points[n - 1] - points[n - 2],
    };
    if flat(leg).length() > 1e-3 {
        let (accel, top) = (dropship.turn_accel_degrees, dropship.turn_degrees);
        grunt::turn(enemy, mind, yaw_of(flat(leg)), accel, top);
    }
    mind.run.wait = mind.run.wait.saturating_sub(1);
    if mind.run.wait > 0 {
        return;
    }
    let (Some(group), true) = (enemy.group, cargo_waiting(enemy, around)) else {
        mind.run.back = true;
        mind.run.leg = 0;
        mind.enter(GruntState::Fly);
        return;
    };
    let point = &dropship.drop_points[usize::from(mind.run.dropped) % dropship.drop_points.len()];
    outcome.drops.push(CargoDrop {
        group,
        at: point.at.on(enemy, 1.0),
        yaw: brain::wrap(enemy.yaw + point.yaw_degrees.to_radians()),
    });
    mind.run.dropped = mind.run.dropped.saturating_add(1);
    // The last one out: it waits longer before it goes.
    let more = around
        .enemies
        .iter()
        .filter(|other| other.entity != around.me && other.waiting == enemy.group)
        .count()
        > 1;
    mind.run.wait = if more {
        dropship.between_drops
    } else {
        dropship.after_drops
    };
}
