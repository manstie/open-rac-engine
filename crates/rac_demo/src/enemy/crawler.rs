//! UYA's classes 7005, 7006 and 7007, the Aquatos sewers' crawlers (PLAN.md P1.22;
//! `docs/research/enemies.md`, "The sewers' crawlers"): three sizes of one creature on
//! one code, each with its own numbers (0x1DDE00, 0x1DDF40 and 0x1DE080 in the sewers'
//! image), on the grunt's brain ([`super::grunt`]) in place of the grunt's notice and
//! states. The name is ours. Calm, it idles, or wanders after losing its prey; seeing
//! prey, it chases it and lunges in, its mouth hurting. The two smaller sizes die from any
//! hit by tumbling away from the hitter and bursting, which hurts the enemies they meet;
//! the largest reacts and comes on, and bursts where it dies.
//!
//! Left out: walking on walls and ceilings (it keeps its own up, `+0xE0`; the kit's stay
//! upright), waiting hidden for its spawner and growing in as it appears (states 1 and 2),
//! its group's alert (state 5), the pause after a lunge for one of them (0x1A73E8), the
//! level areas its search keeps to, and its sounds and particles. The game's collision
//! keeps it out of its prey; here it stops at the prey's body [stand-in].

use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{self, EnemyMotion, EnemyStrike, Outcome, Surroundings, TICK, flat, yaw_of};
use super::grunt::{self, Grunt, GruntMind, GruntMode, GruntState, Point, Walker};

/// A crawler's own numbers. Speeds are the game's per frame × 60, accelerations × 3600;
/// ticks into a sequence are its frames × 2.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Crawler {
    /// Idle (state 3) with prey, it chases one time in `notice_one_in` a tick, or once
    /// `notice_ticks` in.
    pub notice_one_in: u32,
    pub notice_ticks: u32,
    /// Wandering (state 4) after losing its prey, it idles again after this long.
    pub wander_ticks: u32,
    /// Chasing, one time in this many a tick it pauses (state 7), playing the grunt's
    /// `taunt` sequence.
    pub pause_one_in: u32,
    /// It lunges at prey within the grunt's `swing.range` and within this cosine of its
    /// facing, playing its swing over `lunge_blend`, on `lunge`'s walker.
    pub facing_cos: f32,
    pub lunge_blend: u32,
    pub lunge: Walker,
    /// Through these ticks of its swing, farther than `lunge_until` from its prey, it
    /// rushes at it `lunge_steps` walker steps a tick, the swing's ball hurting.
    pub lunge_ticks: (u32, u32),
    pub lunge_until: f32,
    pub lunge_steps: u32,
    /// Killed, the smaller sizes tumble away from the hitter before they burst.
    #[serde(default)]
    pub tumble: Option<Tumble>,
}

/// The smaller sizes' death (state 8): away from the hitter, its `sequence` played at
/// `rate`, until it meets something or it ends.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Tumble {
    pub sequence: u8,
    pub rate: f32,
    /// u/s and u/s² away from the hitter.
    pub speed: f32,
    pub accel: f32,
    /// Its test for what it meets: a ball of `radius` this far over its feet.
    pub probe_up: f32,
    pub radius: f32,
    /// Meeting something, it bursts there, hurting the enemies within `radius` for
    /// `damage` (its flags 0x10000: mobies, not the hero).
    pub damage: f32,
    pub push: f32,
    /// Otherwise it bursts one time in this many a tick, or at its sequence's end.
    pub end_one_in: u32,
}

/// One tick of what it does, in place of the grunt's notice and states.
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    radius: f32,
    rules: &Grunt,
    crawler: &Crawler,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) {
    let ended = grunt::sequence_ends(mind, rules) && mind.state_ticks > 0;
    let prey = brain::prey(enemy, around);
    match mind.state {
        // The largest's hit (its state 8, sequence 5): on at its prey when it ends.
        GruntState::React => {
            enemy.velocity = Vec3::new(0.0, enemy.velocity.y, 0.0);
            mind.speed = 0.0;
            if ended {
                chase(mind, rules);
            }
        }
        // State 3.
        GruntState::Stand => {
            grunt::brake(enemy, mind, &rules.chase);
            if prey.is_some()
                && (rng.below(crawler.notice_one_in.max(1)) == 0
                    || mind.state_ticks > crawler.notice_ticks)
            {
                chase(mind, rules);
            }
        }
        // State 4: to points round home, each a new one as it comes near.
        GruntState::Wander => {
            if mind.state_ticks == 0 {
                mind.point = grunt::wander_point(enemy, rules, rng).to_array();
            }
            let mut point = Vec3::from_array(mind.point);
            if flat(point - enemy.position).length() < rules.wander.arrived {
                point = grunt::wander_point(enemy, rules, rng);
                mind.point = point.to_array();
            }
            go(enemy, mind, &rules.wander.walker, point);
            if prey.is_some() || mind.state_ticks > crawler.wander_ticks {
                stand(mind, rules);
            }
        }
        // State 6, before its lunge.
        GruntState::Chase => match prey {
            None => {
                mind.enter_mode(GruntMode::Calm);
                mind.enter(GruntState::Wander);
                mind.play(rules.sequences.walk, 10, false);
            }
            Some(prey) => {
                let way = flat(prey.feet - enemy.position);
                // Up to its prey's body and no further [stand-in: the game's collision
                // keeps the two apart, the kit's crowding only eases them apart].
                if way.length() > radius + around.hero_shape.radius {
                    go(enemy, mind, &rules.chase, prey.feet);
                } else {
                    mind.speed = 0.0;
                    mind.turn = 0.0;
                    enemy.velocity = Vec3::Y * enemy.velocity.y;
                    let yaw = yaw_of(way);
                    grunt::turn(
                        enemy,
                        mind,
                        yaw,
                        rules.chase.turn_accel_degrees,
                        rules.chase.turn_degrees,
                    );
                }
                let facing = way.normalize_or_zero().dot(enemy.facing());
                if rng.below(crawler.pause_one_in.max(1)) == 0 {
                    mind.enter(GruntState::Taunt);
                    mind.play(rules.sequences.taunt, 6, true);
                } else if way.length() < rules.swing.range && facing > crawler.facing_cos {
                    mind.enter(GruntState::Swing);
                    mind.play(rules.sequences.swing, crawler.lunge_blend, true);
                    enemy.hit_players = 0;
                    enemy.hit_foe = false;
                }
            }
        },
        // State 6, lunging.
        GruntState::Swing => {
            let ticks = mind.ticks_in_sequence();
            let rushing =
                ticks.is_some_and(|t| (crawler.lunge_ticks.0..=crawler.lunge_ticks.1).contains(&t));
            match prey {
                Some(prey) if rushing => {
                    let way = flat(prey.feet - enemy.position);
                    if way.length() > crawler.lunge_until {
                        // `lunge_steps` steps toward its prey, each a share of the way left
                        // as long as its walker's step allows: the check is before them, so
                        // the rush can end inside `lunge_until`.
                        mind.speed =
                            (mind.speed + crawler.lunge.accel * TICK).min(crawler.lunge.speed);
                        let steps = crawler.lunge_steps.max(1) as f32;
                        let mut gone = 0.0;
                        for _ in 0..crawler.lunge_steps {
                            gone += ((way.length() - gone) / steps).min(mind.speed * TICK);
                        }
                        let contact = radius + around.hero_shape.radius;
                        let gone = gone.min((way.length() - contact).max(0.0));
                        let step = way.normalize_or_zero() * gone;
                        enemy.velocity =
                            Vec3::new(step.x, 0.0, step.z) / TICK + Vec3::Y * enemy.velocity.y;
                        enemy.yaw = yaw_of(way);
                        let swing = &rules.swing;
                        let point = Point {
                            ahead: swing.ahead,
                            across: swing.across,
                            height: swing.height,
                        };
                        // From where its steps take it this tick, as the game's hurts after
                        // them.
                        let ball = point.on(enemy, mind.size) + step;
                        grunt::strike(enemy, ball, swing.radius, &swing.hit, around, outcome);
                    } else {
                        grunt::brake(enemy, mind, &crawler.lunge);
                    }
                }
                _ => grunt::brake(enemy, mind, &crawler.lunge),
            }
            if ended {
                chase(mind, rules);
            }
        }
        // State 7: a pause, then back to what it was at.
        GruntState::Taunt => {
            grunt::brake(enemy, mind, &rules.chase);
            if ended {
                chase(mind, rules);
            }
        }
        _ => stand(mind, rules),
    }
}

/// Idle (state 3), calm.
fn stand(mind: &mut GruntMind, rules: &Grunt) {
    mind.enter_mode(GruntMode::Calm);
    mind.enter(GruntState::Stand);
    mind.play(rules.sequences.stand, 10, false);
}

/// Chasing (state 6), on its walker.
fn chase(mind: &mut GruntMind, rules: &Grunt) {
    mind.enter_mode(GruntMode::Fighting);
    mind.enter(GruntState::Chase);
    mind.play(rules.sequences.walk, 10, false);
}

/// Toward `to`, turning to it as it goes.
fn go(enemy: &mut EnemyMotion, mind: &mut GruntMind, walker: &Walker, to: Vec3) {
    let way = flat(to - enemy.position);
    if way.length() < 1e-4 {
        grunt::brake(enemy, mind, walker);
        return;
    }
    let goal = yaw_of(way);
    grunt::turn(
        enemy,
        mind,
        goal,
        walker.turn_accel_degrees,
        walker.turn_degrees,
    );
    let yaw = enemy.yaw;
    grunt::walk(enemy, mind, walker, yaw, to);
}

/// Killed, a smaller size turns to face its hitter and starts to tumble away.
pub(super) fn start_tumble(enemy: &mut EnemyMotion, mind: &mut GruntMind, tumble: &Tumble) {
    let push = flat(Vec3::from_array(mind.push));
    if let Some(away) = push.try_normalize() {
        enemy.yaw = yaw_of(-away);
    }
    enemy.velocity = Vec3::new(0.0, enemy.velocity.y, 0.0);
    mind.speed = 0.0;
    mind.flying = false;
    mind.play(tumble.sequence, 3, true);
    mind.rate = tumble.rate;
}

/// A tick of its tumble while it lies dead: true once it bursts. Meeting another enemy or
/// a wall it bursts at once, hurting the enemies near (`0x40D8E8` with flags 0x10000).
pub(super) fn tumble(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    tumble: &Tumble,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) -> bool {
    mind.speed = (mind.speed + tumble.accel * TICK).min(tumble.speed);
    let back = -enemy.facing() * mind.speed;
    enemy.velocity = Vec3::new(back.x, enemy.velocity.y, back.z);
    let probe = enemy.position + Vec3::Y * tumble.probe_up;
    let met_enemy = around.enemies.iter().any(|other| {
        other.entity != around.me && other.alive && other.distance(probe) <= tumble.radius
    });
    let ahead = back.normalize_or_zero() * (tumble.radius + mind.speed * TICK);
    let met_wall = mind.speed > 0.0 && around.world.cast_ray(probe, ahead).is_some();
    if met_enemy || met_wall {
        for other in around.enemies.iter() {
            if other.entity == around.me || !other.alive || other.distance(probe) > tumble.radius {
                continue;
            }
            let away = flat(other.position - probe).normalize_or_zero();
            outcome.foe_hits.push(EnemyStrike {
                target: other.entity,
                by: around.me,
                damage: tumble.damage,
                push: away * tumble.push,
            });
        }
        return true;
    }
    let over = grunt::sequence_ends(mind, rules);
    over || rng.below(tumble.end_one_in.max(1)) == 0
}
