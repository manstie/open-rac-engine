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
//! Obani Gemini's class 7020 (0x1B6C, update 0x3A1278 there) is the same creature flying
//! ([`Hover`]): it hangs where it was placed until it sees prey, eases its height to its
//! prey's as it comes, charges for twice as long, and backs off only for a while.
//!
//! Stand-ins: what it sees is prey within its sight, not its level areas (pvars +0x2C0,
//! +0x2C8). Its zap is the kit's beam, still for its 20 frames and hurting along its line
//! through them, pushing only up (the game's hurts on its first frame, pushing along the
//! line, `0x3A4C60`). Left out: its paths (pvar +0x2F0) and class 7132's own flying on
//! other levels (+0x2F4), its call to its group, the sparks as it charges, its explosion,
//! and the count of kills on the Crash Site.

use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{self, EnemyMotion, Outcome, Surroundings, TICK, flat, yaw_of};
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
    /// It flies (class 7020).
    #[serde(default)]
    pub hover: Option<Hover>,
}

/// Flying, as class 7020 does: calm, it stays where it is; fighting, it eases its height to
/// its prey's feet, its reach then measured through the air.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Hover {
    /// Its rise or fall (pvar +0x2DC), u/s: up to the second while its prey is more than
    /// `near` above or below, gaining `quicken` u/s²; down to the first within it, losing
    /// `slow`.
    pub speed: (f32, f32),
    pub near: f32,
    pub quicken: f32,
    pub slow: f32,
    /// It charges only with its prey less than this above or below it.
    pub reach_height: f32,
    /// Striking, it falls to its prey's height at this, u/s.
    pub strike_fall: f32,
    /// It falls no nearer the ground than this, flying and striking. Resting on it, its
    /// body would catch on the floor it slides along.
    pub clear: f32,
    pub strike_clear: f32,
    /// Its way back ends this near its point, or after this long.
    pub back_near: f32,
    pub back_ticks: (u32, u32),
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
    if sparker.hover.is_some() {
        enemy.velocity.y = 0.0;
    }
    let prey = brain::prey(enemy, around);
    let fighting = !matches!(
        mind.state,
        GruntState::Stand | GruntState::Wander | GruntState::React
    );
    if prey.is_none() && fighting {
        // Sub-mode 2 losing its prey: state 4, sub-mode 1; flying, calm at once.
        if sparker.hover.is_some() {
            hold(enemy, mind);
            idle(mind, rules, rng);
        } else {
            alert(enemy, mind, sparker, rng);
        }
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
            } else if ended && sparker.hover.is_none() {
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
            let way = prey.feet - enemy.position;
            let off = brain::wrap(yaw_of(flat(way)) - enemy.yaw).abs();
            let near = if let Some(hover) = &sparker.hover {
                level(enemy, mind, hover, prey.feet.y, around);
                way.length() < sparker.reach && way.y.abs() < hover.reach_height
            } else {
                flat(way).length() < sparker.reach
            };
            if near && off < sparker.face_degrees.to_radians() {
                hold(enemy, mind);
                mind.enter(GruntState::Aim);
                mind.play(sparker.charge, 10, true);
            }
        }
        // State 8.
        GruntState::Aim => {
            hold(enemy, mind);
            face(enemy, mind, rules);
            if let Some(hover) = &sparker.hover {
                level(enemy, mind, hover, mind.last_seen[1], around);
            }
            if mind.state_ticks >= sparker.charge_ticks {
                mind.enter(GruntState::Fire);
                mind.play(sparker.strike, 10, true);
            }
        }
        // State 9.
        GruntState::Fire => {
            hold(enemy, mind);
            if let Some(hover) = &sparker.hover {
                let to = above_ground(enemy, mind.last_seen[1], hover.strike_clear, around);
                let over = (enemy.position.y - to).max(0.0);
                enemy.velocity.y = -hover.strike_fall.min(over / TICK);
            }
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
                if let Some(hover) = &sparker.hover {
                    mind.wander_left = brain::between(rng, hover.back_ticks);
                }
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
            let left = flat(back - enemy.position).length();
            let done = if let Some(hover) = &sparker.hover {
                mind.wander_left = mind.wander_left.saturating_sub(1);
                left < hover.back_near || mind.wander_left == 0
            } else {
                left < sparker.back_within
            };
            if done {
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

/// Flying: its height eased to `height` (`0x425DD0` on Obani Gemini), as its speed up and
/// down allows.
fn level(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    hover: &Hover,
    height: f32,
    around: &Surroundings,
) {
    let left = above_ground(enemy, height, hover.clear, around) - enemy.position.y;
    let mut speed = mind.rise.unwrap_or(0.0);
    enemy.velocity.y = left.signum() * speed.min(left.abs() / TICK);
    let (low, high) = hover.speed;
    if left.abs() < hover.near {
        if speed > low {
            speed -= hover.slow * TICK;
        }
    } else if speed < high {
        speed += hover.quicken * TICK;
    }
    mind.rise = Some(speed);
}

/// `height`, or `clear` over the ground below it if that is higher.
fn above_ground(enemy: &EnemyMotion, height: f32, clear: f32, around: &Surroundings) -> f32 {
    const LOOK_DOWN: f32 = 10.0;
    let from = enemy.position + Vec3::Y * 0.5;
    match around.world.cast_ray(from, Vec3::NEG_Y * LOOK_DOWN) {
        Some(ground) => height.max(from.y - ground.fraction * LOOK_DOWN + clear),
        None => height,
    }
}

/// As it is set up (`0x3A9E60`): wandering, its notice drawn; flying (`0x3A28A8` on Obani
/// Gemini), still where it is.
pub(super) fn start(
    enemy: &EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    sparker: &Sparker,
    rng: &mut SimRng,
) {
    if sparker.hover.is_some() {
        idle(mind, rules, rng);
        return;
    }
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
