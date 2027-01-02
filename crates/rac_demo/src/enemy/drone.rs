//! UYA's class 5834 (0x16CA), Koros's drone (PLAN.md P1.22; `docs/research/enemies.md`,
//! "Class 5834"): a legless robot hovering over the floor, a gun for one arm, as its update
//! (0x35D120 in Koros's image) runs it, in place of the grunt's notice and states
//! ([`super::grunt`]). The name is ours.
//!
//! Seeing prey, it goes along its route if it has one, sideways to it, firing as it goes,
//! then drifts round where the route left it and, once it has had a clear line for a second,
//! fires again and again until it is hit or loses its prey. Its shots hurt whoever they
//! meet, its own kind included. Dead, it breaks up at once, and one of its group waiting out
//! of play comes in for it ([`EnemyMotion::calls`]).
//!
//! Stand-ins: what it sees is prey within its sight, not its level areas (pvars +0x2C0,
//! +0x2C8), and it leaves a point it hasn't reached in time, where the game's counts the
//! frames it is blocked. Left out: the two that go back and forth on a second path (states 7
//! and 8), those that wait for a trigger (sub-modes 4 and 5) or for another's death (state
//! 10), its group's alert, the look of coming in, its pieces and its sounds. State 0xB, after
//! its shots, is never reached: it waits on a frame its sequence hasn't got.

use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{self, EnemyMotion, Outcome, Prey, Surroundings, facing, flat, yaw_of};
use super::def::ShotDef;
use super::grunt::{self, Grunt, GruntMind, GruntMode, GruntState, Point, Walker};
use super::heavy;
use super::shot::ShotMotion;

/// A drone's own numbers. Speeds are the game's per frame × 60, accelerations × 3600. Its
/// route's walker is the grunt's `chase`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Drone {
    /// It faces its prey and fires on its way (pvar +0x2F0), rather than going the way it
    /// faces with its gun down.
    pub fires_on_way: bool,
    /// Its gun up (sequence 5), and firing (6): a shot as the sequence begins.
    pub ready: u8,
    pub fire: u8,
    pub way_blend: u32,
    pub fire_blend: u32,
    /// Drifting (state 4): from point to point this far from where it began, a new one once
    /// this near or after `leave_ticks`.
    pub ring: (f32, f32),
    pub arrived: f32,
    pub leave_ticks: u32,
    pub drift: Walker,
    /// Drifting, it fires once it has had a clear line for this long (pvar +0x2FC): the
    /// first time, and after it has fired.
    pub first_wait: u32,
    pub next_wait: u32,
    /// Its gun's muzzle, its point 0, as each shot leaves it.
    pub muzzle: Point,
    /// Its shots go this far over its prey's feet (pvar +0x220 [trace]).
    pub aim_height: f32,
    pub shot: ShotDef,
    /// Alert, it looks round (sequence 1) with a chance of one in this a tick.
    pub look_one_in: u32,
}

/// One tick of what it does, in place of the grunt's notice and states.
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    drone: &Drone,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) {
    let ended = grunt::sequence_ends(mind, rules);
    let prey = brain::prey(enemy, around);
    match (mind.state, prey) {
        // Sub-mode 0 (calm) or 1 (alert).
        (GruntState::Stand, Some(_)) => {
            grunt::brake(enemy, mind, &rules.chase);
            let calm = mind.mode == GruntMode::Calm;
            if calm && mind.notice > 0 {
                mind.notice -= 1;
                return;
            }
            if calm {
                mind.notice = drone.first_wait;
            }
            fight(enemy, mind, rules, drone);
        }
        (GruntState::Stand, None) => {
            grunt::brake(enemy, mind, &rules.chase);
            let [look, _] = rules.sequences.idle;
            if mind.sequence == look && ended {
                mind.play(rules.sequences.stand, 10, false);
            } else if mind.mode == GruntMode::Alerted
                && mind.sequence == rules.sequences.stand
                && mind.blend_left == 0
                && rng.below(drone.look_one_in.max(1)) == 0
            {
                mind.play(look, 10, false);
            }
        }
        // State 6.
        (GruntState::Chase, Some(prey)) => {
            let Some(to) = heavy::route_point(enemy) else {
                hover(enemy, mind, drone, rng);
                return;
            };
            if !drone.fires_on_way {
                heavy::go(enemy, mind, &rules.chase, to);
                return;
            }
            face(enemy, mind, &rules.chase, prey.feet);
            let last = enemy.next_point + 1 >= enemy.patrol.len();
            slide(enemy, mind, &rules.chase, to, last);
            if mind.sequence == drone.fire {
                if mind.ticks_in_sequence() == Some(0) {
                    outcome.shots.push(shoot(enemy, mind, drone, &prey, around));
                }
                if ended {
                    mind.play(drone.ready, drone.way_blend, true);
                }
            } else if mind.blend_left <= 1 && clear(enemy, mind, drone, &prey, around) {
                // As its gun is up again, not a tick later: a shot every 50 frames [trace].
                mind.play(drone.fire, drone.way_blend, true);
            }
        }
        // State 4.
        (GruntState::Hover, Some(prey)) => {
            face(enemy, mind, &drone.drift, prey.feet);
            let mut to = Vec3::from_array(mind.point);
            mind.wander_left = mind.wander_left.saturating_sub(1);
            let near = flat(to - enemy.position).length() < drone.arrived;
            if near || mind.wander_left == 0 {
                pick_point(enemy, mind, drone, rng);
                to = Vec3::from_array(mind.point);
            }
            slide(enemy, mind, &drone.drift, to, true);
            if mind.sequence == drone.fire {
                // It fires on whatever is in the way by now.
                if mind.ticks_in_sequence() == Some(0) {
                    outcome.shots.push(shoot(enemy, mind, drone, &prey, around));
                    mind.notice = drone.next_wait;
                }
            } else if clear(enemy, mind, drone, &prey, around) {
                mind.notice = mind.notice.saturating_sub(1);
                if mind.notice == 0 && mind.blend_left == 0 {
                    mind.play(drone.fire, drone.fire_blend, true);
                }
            }
        }
        // Sub-mode 3: thrown by a hit ([`grunt::step`] moves it).
        (GruntState::React, _) => {
            if ended && !mind.flying {
                if prey.is_some() {
                    fight(enemy, mind, rules, drone);
                } else {
                    stand(mind, rules, GruntMode::Alerted);
                }
            }
        }
        // Sub-mode 2 losing its prey: state 2, sub-mode 1.
        (GruntState::Chase | GruntState::Hover, None) => {
            grunt::brake(enemy, mind, &rules.chase);
            stand(mind, rules, GruntMode::Alerted);
        }
        // Calmed by a gun.
        _ => {
            stand(mind, rules, GruntMode::Calm);
            mind.notice = brain::between(rng, rules.notice_ticks);
        }
    }
}

/// Come in for one of its group that died (sub-mode 7): it fights at once.
pub(super) fn relieve(mind: &mut GruntMind, drone: &Drone) {
    mind.enter_mode(GruntMode::Alerted);
    mind.notice = drone.first_wait;
}

fn stand(mind: &mut GruntMind, rules: &Grunt, mode: GruntMode) {
    mind.enter_mode(mode);
    mind.enter(GruntState::Stand);
    mind.play(rules.sequences.stand, 10, false);
}

/// Seeing prey (sub-mode 2): along what is left of its route, or drifting where it is.
fn fight(enemy: &mut EnemyMotion, mind: &mut GruntMind, rules: &Grunt, drone: &Drone) {
    mind.enter_mode(GruntMode::Fighting);
    mind.enter(GruntState::Chase);
    let sequence = if drone.fires_on_way || heavy::route_point(enemy).is_none() {
        drone.ready
    } else {
        rules.sequences.walk
    };
    mind.play(sequence, 7, false);
}

/// State 4 from its first frame, round where it now is (pvar +0x310).
fn hover(enemy: &EnemyMotion, mind: &mut GruntMind, drone: &Drone, rng: &mut SimRng) {
    mind.enter(GruntState::Hover);
    mind.play(drone.ready, 10, false);
    mind.ring = Some(enemy.position.to_array());
    pick_point(enemy, mind, drone, rng);
}

fn pick_point(enemy: &EnemyMotion, mind: &mut GruntMind, drone: &Drone, rng: &mut SimRng) {
    let centre = mind.ring.map_or(enemy.position, Vec3::from_array);
    let way = facing(rng.range_f32(0.0, std::f32::consts::TAU));
    let point = centre + way * rng.range_f32(drone.ring.0, drone.ring.1);
    mind.point = point.to_array();
    mind.wander_left = drone.leave_ticks;
}

/// Turning to `at` (`walker_face`).
fn face(enemy: &mut EnemyMotion, mind: &mut GruntMind, walker: &Walker, at: Vec3) {
    let way = flat(at - enemy.position);
    if way.length() > 1e-4 {
        let (accel, top) = (walker.turn_accel_degrees, walker.turn_degrees);
        grunt::turn(enemy, mind, yaw_of(way), accel, top);
    }
}

/// Toward `to` whichever way it faces (its walker's flag 0x10), stopping there or going on
/// past it.
pub(super) fn slide(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    walker: &Walker,
    to: Vec3,
    stops: bool,
) {
    let way = flat(to - enemy.position);
    if way.length() < 1e-4 {
        return;
    }
    let to = if stops {
        to
    } else {
        enemy.position + way.normalize() * 1000.0
    };
    let any_way = Walker {
        facing_degrees: 180.0,
        ..*walker
    };
    grunt::walk(enemy, mind, &any_way, yaw_of(way), to);
}

/// Where its shots leave and go.
fn line(enemy: &EnemyMotion, mind: &GruntMind, drone: &Drone, prey: &Prey) -> (Vec3, Vec3) {
    let from = drone.muzzle.on(enemy, mind.size);
    (from, prey.feet + Vec3::Y * drone.aim_height)
}

/// Whether nothing stands between its gun and its prey, another enemy neither (0x35E860).
fn clear(
    enemy: &EnemyMotion,
    mind: &GruntMind,
    drone: &Drone,
    prey: &Prey,
    around: &Surroundings,
) -> bool {
    let (from, to) = line(enemy, mind, drone, prey);
    let way = to - from;
    let mut others = around
        .enemies
        .iter()
        .filter(|other| other.entity != around.me && other.alive)
        .filter(|other| !prey.foe || Some(other.entity) != enemy.foe);
    around.world.cast_ray(from, way).is_none()
        && !others.any(|other| {
            let along = (other.centre() - from).dot(way) / way.length_squared().max(1e-6);
            other.distance(from + way * along.clamp(0.0, 1.0)) <= 0.0
        })
}

/// A shot (class 0xF7A, 0x348BC8) at its prey, hurting whoever it meets; an infected one's
/// only its foes.
fn shoot(
    enemy: &EnemyMotion,
    mind: &GruntMind,
    drone: &Drone,
    prey: &Prey,
    around: &Surroundings,
) -> ShotMotion {
    let (from, to) = line(enemy, mind, drone, prey);
    let way = (to - from).try_normalize().unwrap_or(enemy.facing());
    ShotMotion {
        anyone: (enemy.infected == 0).then_some(around.me),
        ..ShotMotion::new(from, way * drone.shot.speed, &drone.shot)
    }
}
