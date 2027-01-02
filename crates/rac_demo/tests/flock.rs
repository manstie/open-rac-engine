//! UYA's flocks (PLAN.md P1.22; `docs/research/enemies.md`, "Classes 6776 and 7303"),
//! driven through the pure step: a member keeps to its loop at the game's speed, weaving
//! along it and bobbing, banks into its turns, shrugs off hits but its last, and comes
//! back on its loop.

use bevy::prelude::*;
use rac_demo::Bestiary;
use rac_demo::enemy::brain::{self, EnemyMotion, EnemyState, HeroShape, Surroundings};
use rac_demo::enemy::def::EnemyDef;
use rac_demo::enemy::flock::{Flock, point_at};
use rac_demo::enemy::grunt::GruntState;
use rac_hero::{BodyPlacement, Collider, ParryWorld};
use rac_sim::SimRng;
use std::f32::consts::{FRAC_PI_4, TAU};

const SHAPE: HeroShape = HeroShape {
    radius: 0.45,
    bottom: 0.5,
    top: 1.05,
};
const ME: Entity = Entity::from_raw_u32(1).unwrap();
const RADIUS: f32 = 25.0;
const HEIGHT: f32 = 12.0;

fn open() -> ParryWorld {
    ParryWorld::new(&[BodyPlacement::fixed(
        Collider::Cuboid {
            half_extents: Vec3::new(80.0, 0.5, 80.0),
        },
        Vec3::new(0.0, -0.5, 0.0),
        Quat::IDENTITY,
    )])
}

/// A loop of 40 points round the origin, counter-clockwise seen from above.
fn path() -> Vec<Vec3> {
    (0..40)
        .map(|i| {
            let angle = i as f32 / 40.0 * TAU;
            Vec3::new(RADIUS * angle.cos(), HEIGHT, -RADIUS * angle.sin())
        })
        .collect()
}

fn pod() -> (EnemyDef, Flock) {
    let def = *Bestiary::default().pod;
    let flock = *def.flock().expect("one of a flock");
    (def, flock)
}

fn member(at: usize) -> EnemyMotion {
    let path = path();
    EnemyMotion::new(path[at], 0.0, path)
}

fn tick(enemy: &mut EnemyMotion, def: &EnemyDef, world: &ParryWorld, rng: &mut SimRng) {
    let around = Surroundings {
        heroes: &[],
        hero_shape: SHAPE,
        me: ME,
        enemies: &[],
        gravity: 30.0,
        world,
    };
    brain::step(enemy, def, &around, rng);
}

fn length() -> f32 {
    let path = path();
    path.iter()
        .zip(path.iter().cycle().skip(1))
        .map(|(a, b)| a.distance(*b))
        .sum()
}

#[test]
fn it_keeps_to_its_loop_at_its_speed_weaving_along_it_and_bobbing() {
    let (def, flock) = pod();
    let world = open();
    let mut rng = SimRng::new(3, 0);
    let mut enemy = member(10);
    let length = length();
    let reach = flock.weave_share * length / f32::from(flock.members);
    let pace = flock.speed * brain::TICK;
    tick(&mut enemy, &def, &world, &mut rng);
    // It starts where it was put on the loop, a quarter of the way round.
    let start = enemy.grunt.as_ref().unwrap().flock.unwrap().along - pace;
    assert!((start - length / 4.0).abs() < 0.01, "{start} along");
    let (mut lowest, mut highest) = (f32::INFINITY, f32::NEG_INFINITY);
    let mut weave: f32 = 0.0;
    for t in 1..=60 * 30 {
        tick(&mut enemy, &def, &world, &mut rng);
        // Never off its loop but for its bob.
        let across = enemy.position.with_y(0.0).length();
        assert!((across - RADIUS).abs() < 0.2, "{across} from the middle");
        lowest = lowest.min(enemy.position.y);
        highest = highest.max(enemy.position.y);
        // Underneath its weave it keeps an even 50 u/s.
        let even = start + pace * t as f32;
        let along = enemy.grunt.as_ref().unwrap().flock.unwrap().along;
        let behind = (even + pace - along).rem_euclid(length);
        assert!(behind.min(length - behind) < 0.01, "{behind} off its pace");
        // How far its weave has put it from there, as a chord of the loop.
        weave = weave.max(point_at(&path(), even).distance(enemy.position.with_y(HEIGHT)));
    }
    // It bobs its whole 1 u each way.
    assert!(lowest < HEIGHT - 0.95 && highest > HEIGHT + 0.95);
    assert!(lowest >= HEIGHT - 1.0 - 1e-4 && highest <= HEIGHT + 1.0 + 1e-4);
    // Its weave takes it as far as its reach from its pace.
    let most = 2.0 * RADIUS * (reach / (2.0 * RADIUS)).sin();
    assert!(
        weave > most * 0.95 && weave < most + 0.2,
        "weaves {weave} against {most}"
    );
}

#[test]
fn it_banks_into_its_turns_at_most_45_degrees_eased_at_30_a_second() {
    let (def, flock) = pod();
    let world = open();
    let mut rng = SimRng::new(4, 0);
    let mut enemy = member(0);
    let mut bank = 0.0;
    let mut most: f32 = 0.0;
    for _ in 0..240 {
        let yaw = enemy.yaw;
        tick(&mut enemy, &def, &world, &mut rng);
        let now = enemy.grunt.as_ref().unwrap().flock.unwrap().bank;
        // Eased: never more than 30°/s.
        let step = (now - bank).abs();
        assert!(step <= flock.bank_degrees.to_radians() * brain::TICK + 1e-6);
        // Counter-clockwise from above, it turns left all the way round: its left side
        // goes down.
        if brain::wrap(enemy.yaw - yaw).abs() > 1e-3 {
            assert!(brain::wrap(enemy.yaw - yaw) > 0.0, "it turns left");
        }
        bank = now;
        most = most.max(-now);
    }
    // Turning at 2 rad/s, it wants far more than 45° and is held there.
    assert!(bank < 0.0);
    assert!((most - FRAC_PI_4).abs() < 1e-5, "{most}");
}

#[test]
fn hits_but_its_last_do_nothing_and_once_down_it_comes_back_on_its_loop() {
    let (def, _) = pod();
    let world = open();
    let mut rng = SimRng::new(5, 0);
    let mut enemy = member(20);
    for _ in 0..30 {
        tick(&mut enemy, &def, &world, &mut rng);
    }
    brain::struck(&mut enemy, &def, 0, 0.005, Vec3::X);
    tick(&mut enemy, &def, &world, &mut rng);
    assert_eq!(enemy.grunt.as_ref().unwrap().state, GruntState::Wander);
    assert!(brain::killed(&mut enemy, &def));
    assert_eq!(enemy.state, EnemyState::Dead);
    for _ in 0..(def.death_ticks + def.respawn_ticks + 2) {
        tick(&mut enemy, &def, &world, &mut rng);
    }
    assert!(enemy.is_alive());
    tick(&mut enemy, &def, &world, &mut rng);
    let across = enemy.position.with_y(0.0).length();
    assert!(
        (across - RADIUS).abs() < 0.2,
        "back {across} from the middle"
    );
}

#[test]
fn two_runs_from_the_same_seed_are_the_same() {
    let (def, _) = pod();
    let world = open();
    let run = || {
        let mut rng = SimRng::new(9, 1);
        let mut enemies = [member(0), member(8), member(16)];
        for _ in 0..600 {
            for enemy in &mut enemies {
                tick(enemy, &def, &world, &mut rng);
            }
        }
        enemies
    };
    assert_eq!(run(), run());
}
