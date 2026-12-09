//! UYA's class 5882, Florana's plant (PLAN.md P1.22; `docs/research/enemies.md`, "Class
//! 5882"), as its update (0x34F400 in Florana's image) runs it, on the grunt's brain
//! ([`super::grunt`]) in place of the grunt's notice and states. The name is ours: a tall
//! plant rooted to its spot, buried out of sight and reach until it sees prey, when it
//! rises. Prey 9 u or more away it spits a shot at; nearer, it lashes down at it with its
//! head. Between, it recovers and turns to its prey; with none, it sways, then rests.
//!
//! Left out: its group's alert (none of Florana's four has a group), the dirt thrown up
//! as it rises, its death sequence 0x10 (nothing in its update plays it; a kill takes it
//! at once), the shot's burst on its own after 240 frames, and its sounds.

use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{self, EnemyMotion, Outcome, Surroundings, between, flat, yaw_of};
use super::def::ShotDef;
use super::grunt::{self, Grunt, GruntMind, GruntMode, GruntState, Point};
use super::shot::ShotMotion;

/// The plant's own numbers. Speeds are the game's per frame × 60, accelerations × 3600;
/// ticks into a sequence are its frames × 2, as its sequences run two ticks a frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Plant {
    /// Buried (state 1 from its set-up, `plant_init`): this sequence, out of sight and
    /// reach.
    pub buried: u8,
    /// Rising (state 3), after the grunt's `notice_ticks` with prey in sight: one of these
    /// two, the second one time in two, blended over a range.
    pub rise: [u8; 2],
    pub rise_blend: (u32, u32),
    /// Up, it lashes at prey nearer than the grunt's `swing.range` (9 u), winding up
    /// (state 6) then lashing (state 7); prey further off it shoots.
    pub wind_up: u8,
    /// The lash's second ball, on its point 2; the first is the grunt's `swing`'s.
    pub second: Point,
    pub second_radius: f32,
    /// It turns to its prey through the lash but between these ticks.
    pub lash_still: (u32, u32),
    /// Aiming (state 8, blended over `aim_blend`, or `rise_aim_blend` from rising), then
    /// shooting (state 9): its shot at `fire_tick`, from its point 0, to its prey's feet;
    /// done at `shot_done`.
    pub aim: u8,
    pub aim_blend: (u32, u32),
    pub rise_aim_blend: (u32, u32),
    pub shoot: u8,
    pub fire_tick: u32,
    pub shot_done: u32,
    pub muzzle: Point,
    pub shot: ShotDef,
    /// Then it recovers (state 10) playing `recover` at a speed in `recover_rate`, or one
    /// time in `rest_one_in` after a shot `rest`; then turns to its prey (state 4) playing
    /// `ready`, and lashes or aims again at once.
    pub recover: u8,
    pub recover_rate: (f32, f32),
    pub rest: u8,
    pub rest_one_in: u32,
    pub ready: u8,
    /// A hit: this sequence, then at once on at its prey (state 4).
    pub hurt: u8,
    /// With no prey it sways (state 2), playing these two by turns, for the grunt's
    /// `hit_alert_ticks`; then it rests in place (state 1), up, until it sees prey again.
    pub sway: [u8; 2],
    /// Its turn to its prey (`walker_face`), °/s² and °/s.
    pub turn_accel_degrees: f32,
    pub turn_degrees: f32,
}

/// One tick of what it does, in place of the grunt's notice and states.
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    plant: &Plant,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) {
    // Rooted.
    enemy.velocity = Vec3::ZERO;
    mind.speed = 0.0;
    let ended = grunt::sequence_ends(mind, rules);
    let prey = brain::prey(enemy, around).is_some();

    // Its sub-mode's rules (its +0x95).
    match mind.mode {
        // 0: buried or resting, it rises after a wait with prey in sight.
        GruntMode::Calm => {
            if prey && count_down(&mut mind.notice) {
                rise(mind, plant, rng);
            }
        }
        // 1: swaying, it aims at prey it sees, or rests once its time is out.
        GruntMode::Alerted => {
            if prey {
                aim(mind, plant, (20, 20));
            } else if mind.alert == 0 {
                mind.enter_mode(GruntMode::Calm);
                mind.enter(GruntState::Sit);
                mind.notice = between(rng, rules.notice_ticks);
            }
        }
        // 2: it sways with none, unless rising or shooting.
        GruntMode::Fighting => {
            let going = matches!(
                mind.state,
                GruntState::Rise | GruntState::Aim | GruntState::Fire
            );
            if !prey && !going {
                mind.play(plant.sway[1], 25, false);
                sway(mind, rules, rng);
            }
        }
        // 3: hit, it goes on at its prey, or sways with none.
        GruntMode::Reacting => {
            if prey {
                mind.enter_mode(GruntMode::Fighting);
                mind.enter(GruntState::Turn);
            } else {
                sway(mind, rules, rng);
            }
        }
    }

    // Its state's.
    let ended = ended && mind.state_ticks > 0;
    match mind.state {
        GruntState::Stand => {
            if ended {
                let next = if mind.sequence == plant.sway[1] {
                    plant.sway[0]
                } else {
                    plant.sway[1]
                };
                mind.play(next, 25, true);
            }
        }
        GruntState::Rise => {
            face(enemy, mind, plant);
            if ended {
                lash_or_aim(enemy, mind, rules, plant, plant.rise_aim_blend, rng);
            }
        }
        GruntState::Turn => {
            face(enemy, mind, plant);
            lash_or_aim(enemy, mind, rules, plant, plant.aim_blend, rng);
        }
        GruntState::Hop => {
            face(enemy, mind, plant);
            if ended {
                mind.enter(GruntState::Swing);
                mind.play(rules.sequences.swing, 4, true);
                enemy.hit_players = 0;
                enemy.hit_foe = false;
            }
        }
        GruntState::Swing => {
            let ticks = mind.ticks_in_sequence().unwrap_or(0);
            if !(plant.lash_still.0..=plant.lash_still.1).contains(&ticks) {
                face(enemy, mind, plant);
            }
            let swing = &rules.swing;
            if (swing.hit_ticks.0..=swing.hit_ticks.1).contains(&ticks) {
                let first = Point {
                    ahead: swing.ahead,
                    across: swing.across,
                    height: swing.height,
                };
                for (point, radius) in [(first, swing.radius), (plant.second, plant.second_radius)]
                {
                    let ball = point.on(enemy, mind.size);
                    grunt::strike(enemy, ball, radius, &swing.hit, around, outcome);
                }
            }
            if ended {
                mind.enter(GruntState::Lower);
                mind.play(plant.recover, 30, true);
            }
        }
        GruntState::Aim => {
            face(enemy, mind, plant);
            if ended {
                mind.enter(GruntState::Fire);
                mind.play(plant.shoot, 10, true);
            }
        }
        GruntState::Fire => {
            face(enemy, mind, plant);
            let ticks = mind.ticks_in_sequence();
            if ticks == Some(plant.shot_done) {
                mind.enter(GruntState::Lower);
                mind.play(plant.recover, between(rng, (25, 30)), true);
                if rng.below(plant.rest_one_in.max(1)) == 0 {
                    mind.play(plant.rest, 30, false);
                }
            } else if ticks == Some(plant.fire_tick) {
                outcome.shots.push(fire(enemy, mind, plant));
            }
        }
        // State 10, recovering.
        GruntState::Lower => {
            if mind.state_ticks == 0 {
                mind.rate = rng.range_f32(plant.recover_rate.0, plant.recover_rate.1);
            }
            face(enemy, mind, plant);
            if ended {
                mind.enter(GruntState::Turn);
                mind.play(plant.ready, 25, true);
            }
        }
        _ => {}
    }
}

/// A timer of the game's (`timer_tick_short`): true once it is out.
fn count_down(left: &mut u32) -> bool {
    if *left == 0 {
        return true;
    }
    *left -= 1;
    *left == 0
}

/// Up out of the ground (state 3): in sight and in reach from here on.
fn rise(mind: &mut GruntMind, plant: &Plant, rng: &mut SimRng) {
    mind.enter_mode(GruntMode::Fighting);
    mind.enter(GruntState::Rise);
    let which = usize::from(rng.below(2) != 0);
    mind.play(plant.rise[which], between(rng, plant.rise_blend), true);
}

/// Swaying (state 2, sub-mode 1) for its alert's time.
fn sway(mind: &mut GruntMind, rules: &Grunt, rng: &mut SimRng) {
    mind.enter_mode(GruntMode::Alerted);
    mind.enter(GruntState::Stand);
    mind.alert = between(rng, rules.hit_alert_ticks);
}

fn aim(mind: &mut GruntMind, plant: &Plant, blend: (u32, u32)) {
    mind.enter_mode(GruntMode::Fighting);
    mind.enter(GruntState::Aim);
    mind.play(plant.aim, blend.0, false);
}

/// From where its prey was last: a lash within reach, a shot beyond.
fn lash_or_aim(
    enemy: &EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    plant: &Plant,
    aim_blend: (u32, u32),
    rng: &mut SimRng,
) {
    let away = flat(Vec3::from_array(mind.last_seen) - enemy.position).length();
    if away < rules.swing.range {
        mind.enter(GruntState::Hop);
        mind.play(plant.wind_up, 10, false);
    } else {
        let blend = between(rng, aim_blend);
        aim(mind, plant, (blend, blend));
    }
}

/// Turning to where its prey was last (pvar +0x220, `walker_face`).
fn face(enemy: &mut EnemyMotion, mind: &mut GruntMind, plant: &Plant) {
    let way = flat(Vec3::from_array(mind.last_seen) - enemy.position);
    if way.length() > 1e-4 {
        let (accel, top) = (plant.turn_accel_degrees, plant.turn_degrees);
        grunt::turn(enemy, mind, yaw_of(way), accel, top);
    }
}

/// Its shot (class 0x18A5, spawned by 0x39B0D8) from its point 0 to where its prey was.
fn fire(enemy: &EnemyMotion, mind: &GruntMind, plant: &Plant) -> ShotMotion {
    let from = plant.muzzle.on(enemy, mind.size);
    let way = (Vec3::from_array(mind.last_seen) - from)
        .try_normalize()
        .unwrap_or(enemy.facing());
    ShotMotion::new(from, way * plant.shot.speed, &plant.shot)
}
