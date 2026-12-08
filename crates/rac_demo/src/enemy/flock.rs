//! UYA's flocks (PLAN.md P1.22; `docs/research/enemies.md`, "Classes 6776 and 7303"):
//! small craft that keep to a looped path in the sky, weaving along it and bobbing, and
//! never attack. One hit brings one down. On the grunt's brain ([`super::grunt`]) for its
//! hits, death and looks.
//!
//! The game's leader (`flock_init`, `flock_fly`) moves its whole group, spread evenly
//! along the path; here each member works out its own place from where it started, so
//! the level spreads them. Its path is its spawn's patrol, joined up into a loop. Left
//! out: hiding while the camera is in the level's area, their effects and the trails
//! drawn after them, their explosions and pieces, and their sounds.

use bevy::math::ops;
use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_4, TAU};

use super::brain::{self, EnemyMotion, TICK, flat, yaw_of};
use super::grunt::GruntMind;

/// A flock's numbers (`flock_init`, and the classes' pvars on Veldin).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Flock {
    /// u/s along its loop (pvar +0x08).
    pub speed: f32,
    /// How many share its loop: each weaves along it by up to `weave_share` × the loop's
    /// length ÷ this.
    pub members: u8,
    pub weave_share: f32,
    /// Its weave's rate: the speed × this ÷ the weave's reach, rad/s, times a random
    /// share in this range.
    pub weave_rate: f32,
    pub weave_spread: (f32, f32),
    /// u it bobs up and down, at a random rate in this range of °/s, either way.
    pub bob: f32,
    pub bob_degrees: (f32, f32),
    /// Its bank against its turn: this × the tick's change of yaw, at most 45°, eased at
    /// `bank_degrees` °/s.
    pub bank_per_turn: f32,
    pub bank_degrees: f32,
}

/// Where a member of a flock is (each member's pvars).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct FlockMind {
    /// u along its loop from its first point (+0x10).
    pub along: f32,
    /// Its weave's and its bob's phases (rad) and rates (rad/s): +0x90, +0x94, +0x78, +0x7C.
    pub weave_phase: f32,
    pub weave_rate: f32,
    pub bob_phase: f32,
    pub bob_rate: f32,
    /// Rad, rolled about its facing: positive lifts its left side.
    pub bank: f32,
    /// Set up (on its first tick).
    pub ready: bool,
}

/// One tick of a member of a flock.
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    flock: &Flock,
    rng: &mut SimRng,
) {
    let points = &enemy.patrol;
    let length = loop_length(points);
    if points.len() < 2 || length <= 0.0 {
        enemy.velocity = Vec3::ZERO;
        return;
    }
    let reach = flock.weave_share * length / f32::from(flock.members.max(1));
    let state = &mut mind.flock;
    if !state.ready {
        *state = FlockMind {
            along: nearest_along(points, enemy.home),
            weave_phase: rng.range_f32(0.0, TAU),
            weave_rate: flock.speed * flock.weave_rate / reach.max(1e-3)
                * rng.range_f32(flock.weave_spread.0, flock.weave_spread.1),
            bob_phase: rng.range_f32(0.0, TAU),
            bob_rate: signed(rng, flock.bob_degrees).to_radians(),
            bank: 0.0,
            ready: true,
        };
    }
    let woven = state.along + reach * ops::sin(state.weave_phase);
    let place = point_at(points, woven) + Vec3::Y * (flock.bob * ops::sin(state.bob_phase));
    let way = facing_at(points, woven);
    state.along = (state.along + flock.speed * TICK).rem_euclid(length);
    state.weave_phase = (state.weave_phase + state.weave_rate * TICK).rem_euclid(TAU);
    state.bob_phase = (state.bob_phase + state.bob_rate * TICK).rem_euclid(TAU);

    enemy.velocity = (place - enemy.position) / TICK;
    enemy.position = place;
    let yaw = if flat(way).length() > 1e-4 {
        yaw_of(flat(way))
    } else {
        enemy.yaw
    };
    let turned = brain::wrap(yaw - enemy.yaw);
    enemy.yaw = yaw;
    // Into its turn: a turn to the left lowers its left side.
    let bank = (-flock.bank_per_turn * turned).clamp(-FRAC_PI_4, FRAC_PI_4);
    let most = flock.bank_degrees.to_radians() * TICK;
    state.bank += (bank - state.bank).clamp(-most, most);
}

/// A number in `range`, either way (`rand_range_signed`).
fn signed(rng: &mut SimRng, range: (f32, f32)) -> f32 {
    let value = rng.range_f32(range.0, range.1);
    if rng.below(2) == 0 { value } else { -value }
}

/// Its loop's length: its points in turn and back to the first.
fn loop_length(points: &[Vec3]) -> f32 {
    legs(points).map(|(from, to)| from.distance(to)).sum()
}

fn legs(points: &[Vec3]) -> impl Iterator<Item = (Vec3, Vec3)> + '_ {
    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(from, to)| (*from, *to))
}

/// The place `along` u round the loop from its first point (`point_on_path`: straight
/// between points).
pub fn point_at(points: &[Vec3], along: f32) -> Vec3 {
    let length = loop_length(points);
    if length <= 0.0 {
        return points.first().copied().unwrap_or_default();
    }
    let mut left = along.rem_euclid(length);
    for (from, to) in legs(points) {
        let leg = from.distance(to);
        if left <= leg && leg > 0.0 {
            return from.lerp(to, left / leg);
        }
        left -= leg;
    }
    points[0]
}

/// The way it faces `along` u round the loop: from its leg's way toward the next leg's as
/// it goes along it (`point_on_path`), so it turns smoothly rather than at the corners.
pub fn facing_at(points: &[Vec3], along: f32) -> Vec3 {
    let length = loop_length(points);
    let count = points.len();
    if length <= 0.0 || count < 2 {
        return Vec3::NEG_Z;
    }
    let mut left = along.rem_euclid(length);
    for (i, (from, to)) in legs(points).enumerate() {
        let leg = from.distance(to);
        if left <= leg && leg > 0.0 {
            let next = points[(i + 2) % count] - to;
            return (to - from)
                .normalize_or_zero()
                .lerp(next.normalize_or_zero(), left / leg)
                .normalize_or(to - from);
        }
        left -= leg;
    }
    points[1] - points[0]
}

/// How far round the loop the point nearest `at` is.
fn nearest_along(points: &[Vec3], at: Vec3) -> f32 {
    let mut best = (f32::INFINITY, 0.0);
    let mut start = 0.0;
    for (from, to) in legs(points) {
        let leg = to - from;
        let length = leg.length();
        let share = if length > 0.0 {
            ((at - from).dot(leg) / (length * length)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let distance = at.distance(from + leg * share);
        if distance < best.0 {
            best = (distance, start + share * length);
        }
        start += length;
    }
    best.1
}
