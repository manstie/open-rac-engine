//! UYA's class 7187 (0x1C13), Qwark's Hideout's gnome (PLAN.md P1.22;
//! `docs/research/enemies.md`, "Class 7187"): a garden gnome about a unit tall with a
//! clipper blade on each hand, as its update (0x3BEBB0 in Qwark's Hideout's image) runs it,
//! in place of the grunt's notice and states ([`super::grunt`]). The name is ours.
//!
//! It lies under the ground until it or one of its squad ([`EnemyMotion::calls`]) sees prey;
//! then the whole squad springs up. Each runs at its prey, cuts with one blade and, missing,
//! with the other, hops back and then round toward its prey's front, and does it again. Any
//! hit kills one. With the hero dead, they dance.
//!
//! Stand-ins: what it sees is prey within its sight, not its level areas (pvars +0x420,
//! +0x428), its line to it unchecked; its squad is alerted by seeing one of it fight; and
//! it dances for any hero dead within its sight. Left out: those that come back
//! through a spawner (states 1 and 5), the ones that go for a given moby (+0x410), the one
//! in three mirrored, the earth they throw up and their sounds.

use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{self, EnemyMotion, Outcome, Surroundings, TICK, flat, wrap, yaw_of};
use super::grunt::{self, Grunt, GruntMind, GruntMode, GruntState, Point, along};
use super::heavy::{go, hold};

/// A gnome's own numbers. Speeds are the game's per frame × 60, accelerations × 3600. It
/// goes after its prey on the grunt's `chase`, and walks calm on its `wander`; its blades
/// hit as the grunt's `swing`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Gnome {
    /// It starts under the ground, out of sight (pvar +0x440).
    pub buried: bool,
    /// Calm, it walks its patrol, or round home (pvar +0x434), rather than idling.
    pub walks: bool,
    /// Under the ground (state 2): this sequence, until this long after it is called up
    /// (state 3).
    pub under: u8,
    pub wait_ticks: (u32, u32),
    /// Coming up (state 4): `spring` for this long, rising at `spring_speed` easing to
    /// none; then `fall` at `fall_gravity` to where it was placed; then `land` for
    /// `land_ticks`.
    pub spring: u8,
    pub spring_ticks: u32,
    pub spring_speed: f32,
    pub fall: u8,
    pub fall_gravity: f32,
    pub land: u8,
    pub land_ticks: u32,
    /// Chasing (state 9), its run's speed; it goes to `short` of its prey, there within
    /// `arrived`. Up against another of its squad it hops instead.
    pub run_rate: f32,
    pub short: f32,
    pub arrived: f32,
    /// Cutting (state 10): still for `ready_ticks`, then the first cut, and the second
    /// unless it hit.
    pub ready_ticks: u32,
    pub cuts: [Cut; 2],
    /// Its prey this near after its cuts, it hops back (0xB), then aside, to its left (0xC)
    /// or its right (0xD), with `room` there; its hops fall at `hop_gravity`.
    pub near: f32,
    pub back: Hop,
    pub left: Hop,
    pub right: Hop,
    pub hop_gravity: f32,
    pub room: f32,
    /// A hero dead (state 0xF), it dances for this long: at once if it cut him, else after
    /// this wait.
    pub dance: u8,
    pub dance_ticks: u32,
    pub dance_wait: (u32, u32),
    /// Losing its prey, it stays alert this long; it looks round after standing for
    /// `idle_ticks` calm, `alert_idle_ticks` alert.
    pub alert_ticks: u32,
    pub idle_ticks: (u32, u32),
    pub alert_idle_ticks: (u32, u32),
}

/// A blade's cut: its ball on the way it takes, by ticks into the sequence, hurting from
/// the first to the last; over at `over`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cut {
    pub sequence: u8,
    pub blend: u32,
    pub path: [(u32, Point); 6],
    pub over: u32,
}

/// A hop: off the ground at `off` ticks into its sequence, at `speed` along its way and
/// `up`, still again at `lands`, over at `over`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Hop {
    pub sequence: u8,
    pub off: u32,
    pub lands: u32,
    pub over: u32,
    pub speed: f32,
    pub up: f32,
}

/// As its set-up leaves it (0x3C0500).
pub(super) fn start(mind: &mut GruntMind, rules: &Grunt, gnome: &Gnome, rng: &mut SimRng) {
    // One death in three is the second.
    let [often, seldom] = rules.sequences.die;
    mind.death_sequence = if rng.below(3) == 0 { seldom } else { often };
    if gnome.buried {
        mind.enter(GruntState::Buried);
        mind.play(gnome.under, 0, true);
    } else {
        calm(mind, rules, gnome, rng);
    }
}

/// One tick of what it does, in place of the grunt's notice and states.
#[allow(clippy::too_many_arguments)]
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    gnome: &Gnome,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) {
    let ended = grunt::sequence_ends(mind, rules);
    let sees = brain::prey(enemy, around).is_some();
    let called = brain::mates(enemy, around).any(|mate| mate.alarmed);
    match mind.state {
        GruntState::Buried => {
            hold(enemy, mind);
            if mind.notice > 0 {
                mind.notice -= 1;
                if mind.notice == 0 {
                    mind.enter(GruntState::Rise);
                    mind.play(gnome.spring, 0, true);
                    rise(enemy, mind, gnome);
                }
            } else if sees || called {
                mind.enter_mode(GruntMode::Fighting);
                mind.notice = brain::between(rng, gnome.wait_ticks).max(1);
            }
        }
        GruntState::Rise => {
            if rise(enemy, mind, gnome) {
                chase(mind, rules, gnome);
            }
        }
        // Sub-modes 4 (calm) and 5 (alert).
        GruntState::Stand | GruntState::Wander => {
            if sees {
                chase(mind, rules, gnome);
            } else if called && mind.mode == GruntMode::Calm {
                alert(mind, rules, gnome);
            } else if mind.mode == GruntMode::Alerted && mind.alert == 0 {
                calm(mind, rules, gnome, rng);
            } else {
                idle(enemy, mind, rules, gnome, rng, ended);
            }
        }
        // State 0xF, whoever it sees by now.
        GruntState::Taunt => dance(enemy, mind, rules, gnome, around, rng),
        // Sub-mode 6 losing its prey, whatever it was doing.
        _ if !sees => {
            hold(enemy, mind);
            if fallen(enemy, rules, around).is_some() {
                mind.enter(GruntState::Taunt);
                mind.wander_left = if enemy.hit_players != 0 {
                    0
                } else {
                    brain::between(rng, gnome.dance_wait)
                };
                mind.play(rules.sequences.stand, 6, false);
                dance(enemy, mind, rules, gnome, around, rng);
            } else {
                alert(mind, rules, gnome);
            }
        }
        GruntState::Chase => {
            let prey = Vec3::from_array(mind.last_seen);
            let from = flat(enemy.position - prey).normalize_or_zero();
            let to = prey + from * gnome.short;
            go(enemy, mind, &rules.chase, to);
            if bumps(enemy, rules, around) {
                match rng.below(3) {
                    0 => hop(mind, GruntState::Hop, &gnome.back),
                    1 => aside(enemy, mind, rules, gnome, around, false),
                    _ => aside(enemy, mind, rules, gnome, around, true),
                }
            } else if flat(to - enemy.position).length() < gnome.arrived {
                hold(enemy, mind);
                mind.enter(GruntState::Swing);
                mind.play(rules.sequences.stand, gnome.ready_ticks / 2, false);
            }
        }
        // State 10, without turning.
        GruntState::Swing => cut(enemy, mind, rules, gnome, around, outcome, ended),
        // State 0xB.
        GruntState::Hop => {
            let back = -enemy.facing();
            if spring(enemy, mind, gnome, &gnome.back, back, around) {
                let prey = Vec3::from_array(mind.last_seen);
                let off = flat(enemy.position - prey);
                if off.length() > gnome.near {
                    chase(mind, rules, gnome);
                } else {
                    let facing = around
                        .heroes
                        .iter()
                        .find(|hero| Some(hero.player) == enemy.target)
                        .map_or(-off, |hero| hero.facing);
                    let right = wrap(yaw_of(facing) - yaw_of(off)) >= 0.0;
                    aside(enemy, mind, rules, gnome, around, right);
                }
            }
        }
        // States 0xC and 0xD.
        GruntState::Dodge => {
            let right = mind.sequence == gnome.right.sequence;
            let rules_of = if right { &gnome.right } else { &gnome.left };
            let way = side(enemy, right);
            if spring(enemy, mind, gnome, rules_of, way, around) {
                chase(mind, rules, gnome);
            }
        }
        // Calmed by a gun, or a state it hasn't got.
        _ => calm(mind, rules, gnome, rng),
    }
}

/// State 4: out of the ground, up and back down onto it; true once it has landed.
fn rise(enemy: &mut EnemyMotion, mind: &mut GruntMind, gnome: &Gnome) -> bool {
    let ticks = mind.sequence_ticks;
    mind.speed = 0.0;
    enemy.velocity = Vec3::Y * enemy.velocity.y;
    if mind.sequence == gnome.spring {
        if ticks < gnome.spring_ticks {
            let left = 1.0 - ticks as f32 / gnome.spring_ticks as f32;
            enemy.velocity.y = gnome.spring_speed * left * left;
            return false;
        }
        enemy.velocity.y = 0.0;
        mind.play(gnome.fall, 0, true);
    }
    if mind.sequence == gnome.fall {
        enemy.velocity.y -= gnome.fall_gravity * TICK;
        let next = enemy.position.y + enemy.velocity.y * TICK;
        if next > enemy.home.y {
            return false;
        }
        enemy.position.y = enemy.home.y;
        mind.play(gnome.land, 0, true);
    }
    enemy.velocity.y = 0.0;
    mind.sequence_ticks >= gnome.land_ticks
}

fn calm(mind: &mut GruntMind, rules: &Grunt, gnome: &Gnome, rng: &mut SimRng) {
    mind.enter_mode(GruntMode::Calm);
    if gnome.walks {
        walk(mind, rules, rng);
    } else {
        mind.enter(GruntState::Stand);
        mind.play(rules.sequences.stand, 10, false);
        mind.wander_left = brain::between(rng, gnome.idle_ticks);
    }
}

/// State 8: it looks round first.
fn alert(mind: &mut GruntMind, rules: &Grunt, gnome: &Gnome) {
    mind.enter_mode(GruntMode::Alerted);
    mind.alert = gnome.alert_ticks;
    mind.enter(GruntState::Stand);
    mind.play(rules.sequences.idle[0], 6, false);
}

fn chase(mind: &mut GruntMind, rules: &Grunt, gnome: &Gnome) {
    grunt::chase(mind, rules, 6);
    mind.rate = gnome.run_rate;
}

/// State 7 from its first tick.
fn walk(mind: &mut GruntMind, rules: &Grunt, rng: &mut SimRng) {
    mind.enter(GruntState::Wander);
    mind.play(rules.sequences.walk, 10, false);
    mind.wander_left = brain::between(rng, rules.wander.ticks);
}

/// States 6 to 8: standing or walking, and looking round now and then.
fn idle(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    gnome: &Gnome,
    rng: &mut SimRng,
    ended: bool,
) {
    let [look, _] = rules.sequences.idle;
    mind.wander_left = mind.wander_left.saturating_sub(1);
    if mind.sequence == look {
        grunt::brake(enemy, mind, &rules.wander.walker);
        if !ended {
            return;
        }
        if mind.state == GruntState::Wander {
            walk(mind, rules, rng);
        } else {
            let ticks = if mind.mode == GruntMode::Calm {
                gnome.idle_ticks
            } else {
                gnome.alert_idle_ticks
            };
            mind.play(rules.sequences.stand, 10, false);
            mind.wander_left = brain::between(rng, ticks);
        }
        return;
    }
    if mind.state == GruntState::Wander {
        let to = match enemy.patrol.get(enemy.next_point) {
            Some(&point) => point,
            None => Vec3::from_array(mind.point),
        };
        go(enemy, mind, &rules.wander.walker, to);
        if flat(to - enemy.position).length() < rules.wander.arrived {
            if enemy.patrol.is_empty() {
                mind.point = grunt::wander_point(enemy, rules, rng).to_array();
            } else {
                enemy.next_point = (enemy.next_point + 1) % enemy.patrol.len();
            }
        }
    } else {
        grunt::brake(enemy, mind, &rules.wander.walker);
    }
    if mind.wander_left == 0 {
        mind.play(look, 10, false);
    }
}

/// The cuts of state 10, then back or after its prey again.
fn cut(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    gnome: &Gnome,
    around: &Surroundings,
    outcome: &mut Outcome,
    ended: bool,
) {
    hold(enemy, mind);
    let [first, second] = &gnome.cuts;
    let start = |enemy: &mut EnemyMotion, mind: &mut GruntMind, cut: &Cut| {
        mind.play(cut.sequence, cut.blend, true);
        enemy.hit_players = 0;
        enemy.hit_foe = false;
    };
    let hit = enemy.hit_players != 0 || enemy.hit_foe;
    let over = if mind.sequence == first.sequence {
        if ended && !hit {
            start(enemy, mind, second);
        }
        ended && hit
    } else if mind.sequence == second.sequence {
        mind.sequence_ticks >= second.over
    } else {
        if mind.state_ticks >= gnome.ready_ticks {
            start(enemy, mind, first);
        }
        false
    };
    if over {
        let prey = Vec3::from_array(mind.last_seen);
        if flat(prey - enemy.position).length() < gnome.near {
            hop(mind, GruntState::Hop, &gnome.back);
        } else {
            chase(mind, rules, gnome);
        }
        return;
    }
    let cut = [first, second]
        .into_iter()
        .find(|cut| cut.sequence == mind.sequence);
    let ball = cut.and_then(|cut| along(&cut.path, mind.ticks_in_sequence()?));
    if let Some(ball) = ball {
        let at = ball.on(enemy, mind.size);
        let swing = &rules.swing;
        grunt::strike(enemy, at, swing.radius, &swing.hit, around, outcome);
    }
}

fn hop(mind: &mut GruntMind, state: GruntState, hop: &Hop) {
    mind.enter(state);
    mind.play(hop.sequence, 6, true);
}

/// Aside to its right or left (states 0xD and 0xC), or after its prey without room there.
fn aside(
    enemy: &EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    gnome: &Gnome,
    around: &Surroundings,
    right: bool,
) {
    let from = enemy.position + Vec3::Y * 0.1;
    let way = side(enemy, right) * gnome.room;
    if around.world.cast_ray(from, way).is_some() {
        chase(mind, rules, gnome);
    } else {
        let rules_of = if right { &gnome.right } else { &gnome.left };
        hop(mind, GruntState::Dodge, rules_of);
    }
}

fn side(enemy: &EnemyMotion, right: bool) -> Vec3 {
    let ahead = enemy.facing();
    let way = Vec3::new(-ahead.z, 0.0, ahead.x);
    if right { way } else { -way }
}

/// A tick of a hop along `way`; true once it is over.
fn spring(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    gnome: &Gnome,
    hop: &Hop,
    way: Vec3,
    around: &Surroundings,
) -> bool {
    let ticks = mind.ticks_in_sequence().unwrap_or(0);
    if !(hop.off..hop.lands).contains(&ticks) {
        hold(enemy, mind);
        return ticks >= hop.over;
    }
    if ticks == hop.off {
        enemy.velocity.y = hop.up;
        enemy.on_ground = false;
    }
    let across = way * hop.speed;
    // `travel` takes the demo's gravity off; this leaves the hop's.
    let ease = if enemy.on_ground {
        0.0
    } else {
        (around.gravity - gnome.hop_gravity) * TICK
    };
    enemy.velocity = Vec3::new(across.x, enemy.velocity.y + ease, across.z);
    false
}

/// Whether another of its squad stands in its way (the walker's +0xF4).
fn bumps(enemy: &EnemyMotion, rules: &Grunt, around: &Surroundings) -> bool {
    let me = around.enemies.iter().find(|view| view.entity == around.me);
    let radius = me.map_or(rules.swing.radius, |view| view.radius);
    let mut mates = brain::mates(enemy, around).filter(|mate| mate.alive);
    mates.any(|mate| {
        let to = flat(mate.position - enemy.position);
        let touching = (mate.position.y - enemy.position.y).abs() < mate.height
            && to.length() < (mate.radius + radius) * 1.05;
        touching && to.dot(enemy.facing()) > 0.0
    })
}

/// A dead hero within its sight, where he lies.
fn fallen(enemy: &EnemyMotion, rules: &Grunt, around: &Surroundings) -> Option<Vec3> {
    around
        .heroes
        .iter()
        .filter(|hero| !hero.alive)
        .map(|hero| hero.position)
        .find(|at| flat(*at - enemy.home).length() <= rules.sight)
}

/// State 0xF, facing where its prey was.
fn dance(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    gnome: &Gnome,
    around: &Surroundings,
    rng: &mut SimRng,
) {
    hold(enemy, mind);
    let at = fallen(enemy, rules, around).unwrap_or(Vec3::from_array(mind.last_seen));
    let way = flat(at - enemy.position);
    if way.length() > 1e-4 {
        let walker = &rules.chase;
        let (accel, top) = (walker.turn_accel_degrees, walker.turn_degrees);
        grunt::turn(enemy, mind, yaw_of(way), accel, top);
    }
    if mind.sequence != gnome.dance {
        if mind.wander_left == 0 {
            mind.play(gnome.dance, 6, true);
        }
        mind.wander_left = mind.wander_left.saturating_sub(1);
    } else if mind.sequence_ticks >= gnome.dance_ticks {
        calm(mind, rules, gnome, rng);
    }
}
