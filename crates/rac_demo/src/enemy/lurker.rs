//! UYA's classes 6559 and 6594, the Aquatos sewers' lurkers (PLAN.md P1.22;
//! `docs/research/enemies.md`, "Classes 6559 and 6594"): two big creatures on one design
//! (updates 0x38E738 and 0x3915C8 in the sewers' image), on the grunt's brain
//! ([`super::grunt`]) in place of the grunt's notice and states. The names are ours.
//!
//! Hidden until prey comes near, the lurker (0x199F) bursts out at the home end of its
//! route, and the dropper (0x19C2) drops in from above. It walks its route toward the far
//! end and stops to lob a volley of blobs at its prey: every 60 frames of walking, at the
//! route's end, with its prey well above or below it, or within 6 u. Without a route it
//! walks straight at its prey and swipes at it within 4 u. A hit stops it for its hit
//! sequence; losing its prey, it walks home and idles until it sees prey again.
//!
//! Stand-ins: what wakes it is prey within the grunt's calm sight (the game's are level
//! areas and watched mobies, pvars +0x2D4–+0x2E4), and losing prey is the grunt's (the
//! game's, its prey leaving a level area). Left out: the covers it bursts through (mobies
//! it removes as it comes out), its trampling of other mobies within 4 u (3 u) as it walks
//! (`0x40D8E8` with flags 0x10000), the pickup and splashes it leaves as it dies, and its
//! sounds.

use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{self, EnemyMotion, Outcome, Prey, Surroundings, TICK, flat, yaw_of};
use super::def::ShotDef;
use super::grunt::{self, Grunt, GruntMind, GruntMode, GruntState, Point, Walker};
use super::shot::ShotMotion;

/// A lurker's own numbers. Speeds are the game's per frame × 60, accelerations × 3600;
/// ticks into a sequence are its frames × 2.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Lurker {
    /// Hidden (state 0xB, sub-mode 3, from its set-up): this sequence, out of sight and
    /// reach.
    pub hidden: u8,
    /// Coming out (state 2): this sequence, at the home end of its route; then it walks
    /// (state 4, the grunt's `walk`).
    pub emerge: u8,
    /// The dropper comes out falling (state 10): from this far over its home, at this
    /// speed, playing `emerge`.
    #[serde(default)]
    pub fall: Option<Fall>,
    /// Walking its route, it stops to shoot once it has walked this long, at the route's
    /// end, with its prey more than `shoot_height` above or below it, or within
    /// `shoot_within` (0x38E738's 60 frames, 3 u and 6 u).
    pub shoot_after: u32,
    pub shoot_height: f32,
    pub shoot_within: f32,
    /// Aiming (state 7): this sequence, turning to its prey; then shooting (state 8).
    pub aim: u8,
    pub aim_blend: u32,
    pub shoot: u8,
    pub shoot_blend: u32,
    /// From this tick of `shoot`, a shot a tick, `volley` of them (`0x1DDC70`), from its
    /// point 2.
    pub fire_from: u32,
    pub volley: u8,
    pub muzzle: Point,
    /// Each shot's speed is `lob` × its prey's distance (`0x1DDC7C`), so each lands in
    /// about the same time; all after the first are aimed off by up to `scatter` × that
    /// distance (`0x1DDC74`).
    pub lob: f32,
    pub scatter: f32,
    pub shot: ShotDef,
    /// The swipe's second ball, on its point 1 through these ticks of the swing; the first
    /// is the grunt's `swing`'s, on its point 0.
    pub second: Point,
    pub second_ticks: (u32, u32),
    /// Going home (state 6): this sequence.
    pub home: u8,
    /// Its turn to its prey as it aims, shoots and swipes (`walker_face`), °/s² and °/s.
    pub turn_accel_degrees: f32,
    pub turn_degrees: f32,
}

/// The dropper's way in (its state 10): from `height` over its home, falling at `speed`
/// (0.5833 u a frame) until it lands.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Fall {
    pub height: f32,
    pub speed: f32,
}

/// Its walk's way: its route's points, or its prey's feet without one.
enum Way {
    Route { to: Vec3, done: bool },
    Prey(Vec3),
}

/// One tick of what it does, in place of the grunt's notice and states.
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    lurker: &Lurker,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) {
    let ended = grunt::sequence_ends(mind, rules) && mind.state_ticks > 0;
    let prey = brain::prey(enemy, around);
    match mind.state {
        GruntState::Buried => {
            hold(enemy, mind);
            if prey.is_some() {
                emerge(enemy, mind, lurker);
            }
        }
        // State 2, or the dropper's 10.
        GruntState::Rise => {
            hold(enemy, mind);
            if let Some(fall) = lurker.fall {
                enemy.velocity.y = if enemy.on_ground {
                    0.0
                } else {
                    // `travel` takes the demo's gravity off; this leaves the fall's speed.
                    -fall.speed + around.gravity * TICK
                };
            }
            if ended {
                walk(mind, rules);
            }
        }
        // State 4.
        GruntState::Chase => {
            let Some(prey) = prey else {
                mind.enter(GruntState::Home);
                mind.play(lurker.home, 10, false);
                return;
            };
            match way(enemy, prey) {
                Way::Route { to, done } => {
                    go(enemy, mind, &rules.chase, to);
                    let rise = (prey.feet.y - enemy.position.y).abs();
                    let near = flat(prey.feet - enemy.position).length() < lurker.shoot_within;
                    if done
                        || mind.state_ticks > lurker.shoot_after
                        || rise > lurker.shoot_height
                        || near
                    {
                        aim(enemy, mind, lurker);
                    }
                }
                Way::Prey(feet) => {
                    go(enemy, mind, &rules.chase, feet);
                    if flat(feet - enemy.position).length() < rules.swing.range {
                        mind.enter(GruntState::Swing);
                        mind.play(rules.sequences.swing, 10, false);
                        enemy.hit_players = 0;
                        enemy.hit_foe = false;
                    }
                }
            }
        }
        // State 6: home, then idle.
        GruntState::Home => {
            let home = enemy.home;
            go(enemy, mind, &rules.chase, home);
            if prey.is_some() {
                walk(mind, rules);
            } else if flat(home - enemy.position).length() < rules.chase.arrive.max(0.5) {
                stand(mind, rules);
            }
        }
        // State 1, idle.
        GruntState::Stand => {
            grunt::brake(enemy, mind, &rules.chase);
            if prey.is_some() {
                walk(mind, rules);
            }
        }
        // State 7.
        GruntState::Aim => {
            hold(enemy, mind);
            face(enemy, mind, lurker);
            if ended {
                mind.enter(GruntState::Fire);
                mind.play(lurker.shoot, lurker.shoot_blend, true);
                mind.fired = 0;
            }
        }
        // State 8.
        GruntState::Fire => {
            hold(enemy, mind);
            face(enemy, mind, lurker);
            let tick = mind.ticks_in_sequence().unwrap_or(0);
            if tick >= lurker.fire_from && mind.fired < lurker.volley {
                outcome.shots.push(fire(enemy, mind, lurker, rng));
                mind.fired += 1;
            }
            if ended {
                walk(mind, rules);
            }
        }
        // State 9: its swipe, a ball at its point 0 and then one at its point 1.
        GruntState::Swing => {
            hold(enemy, mind);
            face(enemy, mind, lurker);
            let tick = mind.ticks_in_sequence().unwrap_or(0);
            let swing = &rules.swing;
            let first = Point {
                ahead: swing.ahead,
                across: swing.across,
                height: swing.height,
            };
            if tick == lurker.second_ticks.0 {
                // Each ball hurts once a swipe.
                enemy.hit_players = 0;
            }
            let ball = if (swing.hit_ticks.0..=swing.hit_ticks.1).contains(&tick) {
                Some(first)
            } else if (lurker.second_ticks.0..=lurker.second_ticks.1).contains(&tick) {
                Some(lurker.second)
            } else {
                None
            };
            if let Some(ball) = ball {
                let at = ball.on(enemy, mind.size);
                grunt::strike(enemy, at, swing.radius, &swing.hit, around, outcome);
            }
            if ended {
                walk(mind, rules);
            }
        }
        // A hit: it stands through its hit sequence (no launch), then goes on.
        GruntState::React => {
            hold(enemy, mind);
            if ended {
                if prey.is_some() {
                    walk(mind, rules);
                } else {
                    stand(mind, rules);
                }
            }
        }
        _ => stand(mind, rules),
    }
}

/// Out of hiding (state 2), at the end of its route nearer home; the dropper over home.
fn emerge(enemy: &mut EnemyMotion, mind: &mut GruntMind, lurker: &Lurker) {
    mind.enter_mode(GruntMode::Fighting);
    mind.enter(GruntState::Rise);
    mind.play(lurker.emerge, 0, true);
    if let Some(near) = route_ends(enemy).map(|(near, _)| near) {
        enemy.position = enemy.patrol[near];
        enemy.next_point = near;
    }
    if let Some(fall) = lurker.fall {
        enemy.position.y += fall.height;
        enemy.on_ground = false;
    }
}

/// Walking (state 4).
fn walk(mind: &mut GruntMind, rules: &Grunt) {
    mind.enter_mode(GruntMode::Fighting);
    mind.enter(GruntState::Chase);
    mind.play(rules.sequences.walk, 10, false);
}

fn stand(mind: &mut GruntMind, rules: &Grunt) {
    mind.enter_mode(GruntMode::Calm);
    mind.enter(GruntState::Stand);
    mind.play(rules.sequences.stand, 10, false);
}

fn aim(enemy: &mut EnemyMotion, mind: &mut GruntMind, lurker: &Lurker) {
    hold(enemy, mind);
    mind.enter(GruntState::Aim);
    mind.play(lurker.aim, lurker.aim_blend, false);
}

fn hold(enemy: &mut EnemyMotion, mind: &mut GruntMind) {
    mind.speed = 0.0;
    enemy.velocity = Vec3::Y * enemy.velocity.y;
}

/// Its route's ends, the one nearer home first (its path, pvar +0x2D0, `0x420AF0`).
fn route_ends(enemy: &EnemyMotion) -> Option<(usize, usize)> {
    let last = enemy.patrol.len().checked_sub(1)?;
    let home = enemy.home;
    let first_far = enemy.patrol[0].distance(home) > enemy.patrol[last].distance(home);
    Some(if first_far { (last, 0) } else { (0, last) })
}

/// Where its walk takes it: along its route to its far end, a point at a time, or at its
/// prey without one.
fn way(enemy: &mut EnemyMotion, prey: Prey) -> Way {
    let Some((near, far)) = route_ends(enemy) else {
        return Way::Prey(prey.feet);
    };
    let at = enemy.next_point.min(enemy.patrol.len() - 1);
    let to = enemy.patrol[at];
    let arrived = flat(to - enemy.position).length() < 0.5;
    if arrived && at != far {
        enemy.next_point = if far > near { at + 1 } else { at - 1 };
    }
    Way::Route {
        to: enemy.patrol[enemy.next_point.min(enemy.patrol.len() - 1)],
        done: arrived && at == far,
    }
}

/// Toward `to`, turning to it as it goes.
fn go(enemy: &mut EnemyMotion, mind: &mut GruntMind, walker: &Walker, to: Vec3) {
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

/// Turning to where its prey was last (pvar +0x220, `walker_face`).
fn face(enemy: &mut EnemyMotion, mind: &mut GruntMind, lurker: &Lurker) {
    let way = flat(Vec3::from_array(mind.last_seen) - enemy.position);
    if way.length() > 1e-4 {
        let (accel, top) = (lurker.turn_accel_degrees, lurker.turn_degrees);
        grunt::turn(enemy, mind, yaw_of(way), accel, top);
    }
}

/// A blob (class 0x1A98, `0x393930`) from its point 2, lobbed to land where its prey was:
/// its speed `lob` × the distance, its rise whatever brings it down there under its
/// gravity (`0x40E9F8`).
fn fire(enemy: &EnemyMotion, mind: &GruntMind, lurker: &Lurker, rng: &mut SimRng) -> ShotMotion {
    let from = lurker.muzzle.on(enemy, mind.size);
    let mut at = Vec3::from_array(mind.last_seen);
    let distance = enemy.position.distance(at);
    if mind.fired > 0 {
        let off = rng.range_f32(0.0, lurker.scatter * distance);
        at += brain::facing(rng.range_f32(0.0, std::f32::consts::TAU)) * off;
    }
    let line = at - from;
    let speed = lurker.lob * distance;
    let across = flat(line);
    let length = line.length();
    if length < 1e-4 || across.length() < 1e-4 {
        return ShotMotion::new(from, enemy.facing() * speed, &lurker.shot);
    }
    // Its speed along the line, then its rise put right for the fall.
    let along = across.length() * speed / length;
    let time = across.length() / along.max(1e-4);
    let rise = line.y / time + 0.5 * lurker.shot.gravity * time;
    let velocity = across.normalize() * along + Vec3::Y * rise;
    ShotMotion::new(from, velocity, &lurker.shot)
}
