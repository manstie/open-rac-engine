//! The Crash Site's heavy (PLAN.md P1.22; `docs/research/enemies.md`, "Class 7176"),
//! driven through the pure step on synthetic ground: it runs in along its route, closes in
//! to its range, aims and fires its two guns in turn for its firing time, then lowers them
//! and closes in again; the rooted one only turns; a hit stops it; losing its prey, it
//! stands alert, then idles.

use bevy::prelude::*;
use rac_demo::Bestiary;
use rac_demo::enemy::brain::{self, EnemyMotion, HeroShape, HeroView, Outcome, Surroundings};
use rac_demo::enemy::def::{Attack, EnemyDef, Grunt};
use rac_demo::enemy::grunt::{GruntMode, GruntState};
use rac_demo::enemy::shot::{self, ShotEnd, ShotMotion};
use rac_hero::{BodyPlacement, Collider, ParryWorld};
use rac_sim::SimRng;

const SHAPE: HeroShape = HeroShape {
    radius: 0.45,
    bottom: 0.5,
    top: 1.05,
};
const ME: Entity = Entity::from_raw_u32(1).unwrap();

fn ground() -> ParryWorld {
    ParryWorld::new(&[BodyPlacement::fixed(
        Collider::Cuboid {
            half_extents: Vec3::new(120.0, 0.5, 120.0),
        },
        Vec3::new(0.0, -0.5, 0.0),
        Quat::IDENTITY,
    )])
}

fn rules(def: EnemyDef) -> (EnemyDef, Grunt) {
    let Attack::Grunt(rules) = def.attack else {
        panic!("it follows its class's rules");
    };
    assert!(rules.heavy.is_some());
    (def, rules)
}

fn heavy() -> (EnemyDef, Grunt) {
    rules(*Bestiary::default().heavy)
}

fn rooted() -> (EnemyDef, Grunt) {
    rules(*Bestiary::default().heavy_rooted)
}

fn tick(
    enemy: &mut EnemyMotion,
    def: &EnemyDef,
    heroes: &[HeroView],
    world: &ParryWorld,
    rng: &mut SimRng,
) -> Outcome {
    let around = Surroundings {
        heroes,
        hero_shape: SHAPE,
        me: ME,
        enemies: &[],
        gravity: 30.0,
        world,
    };
    brain::step(enemy, def, &around, rng)
}

fn hero_at(position: Vec3) -> [HeroView; 1] {
    [HeroView {
        player: 0,
        position,
        alive: true,
        ..default()
    }]
}

fn state(enemy: &EnemyMotion) -> Option<GruntState> {
    enemy.grunt.as_ref().map(|mind| mind.state)
}

fn mode(enemy: &EnemyMotion) -> Option<GruntMode> {
    enemy.grunt.as_ref().map(|mind| mind.mode)
}

/// A shot flown out over the ground: how it ended, and where.
fn fly(mut shot: ShotMotion, heroes: &[HeroView], world: &ParryWorld) -> (ShotEnd, Vec3) {
    for _ in 0..1000 {
        if let Some(end) = shot::step(&mut shot, heroes, &SHAPE, &[], world) {
            return (end, shot.position);
        }
    }
    panic!("it never ended");
}

#[test]
fn it_waits_calm_until_prey_comes_within_its_sight() {
    let (def, rules) = heavy();
    let world = ground();
    let mut rng = SimRng::new(1, 0);
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let far = hero_at(Vec3::new(0.0, 0.0, -rules.calm_sight - 4.0));
    for _ in 0..300 {
        tick(&mut enemy, &def, &far, &world, &mut rng);
        assert_eq!(state(&enemy), Some(GruntState::Stand));
    }
    assert!(enemy.position.length() < 0.01);
    let near = hero_at(Vec3::new(0.0, 0.0, -rules.calm_sight + 2.0));
    let mut ticks = 0;
    while state(&enemy) == Some(GruntState::Stand) {
        tick(&mut enemy, &def, &near, &world, &mut rng);
        ticks += 1;
        assert!(ticks < 80, "it never noticed");
    }
    assert_eq!(state(&enemy), Some(GruntState::Chase));
}

#[test]
fn it_closes_in_to_its_range_and_fires_its_two_guns_in_turn() {
    let (def, rules) = heavy();
    let heavy = rules.heavy.unwrap();
    let world = ground();
    let mut rng = SimRng::new(2, 0);
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let heroes = hero_at(Vec3::new(0.0, 0.0, -30.0));
    let mut aimed_at = None;
    let mut fired_for = 0;
    let mut shots = Vec::new();
    let mut lowered = false;
    for _ in 0..900 {
        let was = state(&enemy);
        let outcome = tick(&mut enemy, &def, &heroes, &world, &mut rng);
        if aimed_at.is_none() && state(&enemy) == Some(GruntState::Aim) {
            aimed_at = Some(enemy.position);
        }
        if state(&enemy) == Some(GruntState::Fire) {
            fired_for += 1;
        }
        lowered |= was == Some(GruntState::Fire) && state(&enemy) == Some(GruntState::Lower);
        if !lowered {
            shots.extend(outcome.shots);
        }
    }
    // It stopped just within its range.
    let at = aimed_at.expect("it aimed");
    let distance = at.distance(heroes[0].position);
    assert!(
        (heavy.range - 2.0..heavy.range).contains(&distance),
        "{distance}"
    );
    assert!(lowered);
    assert!(fired_for >= heavy.fire_ticks as usize);
    // A shot every 4 ticks through 14 of each 29-frame round, about 57 in its 240 frames.
    assert!((50..=62).contains(&shots.len()), "{} shots", shots.len());
    // From its right gun, then its left.
    let ahead = enemy.facing();
    let right = Vec3::new(-ahead.z, 0.0, ahead.x);
    let sides: Vec<f32> = shots
        .iter()
        .map(|shot| (shot.position - enemy.position).dot(right))
        .collect();
    assert!(sides[0] > 2.0 && sides[1] < -2.0, "{sides:?}");
    assert!(sides.windows(2).all(|pair| pair[0] * pair[1] < 0.0));
    // Each flies straight at its prey and hits it.
    for shot in &shots {
        assert_eq!(shot.hit.damage, heavy.shot.hit.damage);
        assert!((shot.velocity.length() - heavy.shot.speed).abs() < 0.01);
    }
    let (end, _) = fly(shots[0], &heroes, &world);
    assert!(matches!(end, ShotEnd::Hero(_)), "{end:?}");
}

#[test]
fn with_a_route_it_runs_in_along_it_first() {
    let (def, rules) = heavy();
    let heavy = rules.heavy.unwrap();
    let world = ground();
    let mut rng = SimRng::new(3, 0);
    let route = vec![Vec3::new(10.0, 0.0, 0.0), Vec3::new(10.0, 0.0, -10.0)];
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, route.clone());
    let heroes = hero_at(Vec3::new(-10.0, 0.0, -30.0));
    let mut fastest: f32 = 0.0;
    let mut passed = [false; 2];
    let mut ticks = 0;
    while state(&enemy) != Some(GruntState::Aim) {
        ticks += 1;
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
        fastest = fastest.max(enemy.velocity.length());
        for (point, passed) in route.iter().zip(&mut passed) {
            *passed |= enemy.position.distance(*point) < 1.0;
        }
        assert!(ticks < 900, "it never aimed");
    }
    assert_eq!(passed, [true, true]);
    // At its route's speed, kept as it closes in.
    assert!(fastest > rules.chase.speed + 1.0, "{fastest}");
    assert!(fastest <= heavy.run_in.speed + 0.01, "{fastest}");
}

#[test]
fn the_rooted_one_turns_where_it_stands_and_fires_again_and_again() {
    let (def, rules) = rooted();
    let heavy = rules.heavy.unwrap();
    let world = ground();
    let mut rng = SimRng::new(4, 0);
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    // Behind it and beyond its walking range.
    let heroes = hero_at(Vec3::new(0.0, 0.0, 30.0));
    let mut volleys = 0;
    for _ in 0..1500 {
        let was = state(&enemy);
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
        if state(&enemy) == Some(GruntState::Fire) && was != Some(GruntState::Fire) {
            volleys += 1;
        }
        assert!(enemy.position.with_y(0.0).length() < 0.01);
    }
    assert!(volleys >= 2, "{volleys}");
    // It turned to face its prey.
    assert!(enemy.facing().dot(Vec3::Z) > 0.99, "{}", enemy.facing());
    assert!(heavy.rooted);
}

#[test]
fn a_hit_stops_it_for_its_hit_sequence_and_it_goes_on() {
    let (def, rules) = heavy();
    let world = ground();
    let mut rng = SimRng::new(5, 0);
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let heroes = hero_at(Vec3::new(0.0, 0.0, -30.0));
    while state(&enemy) != Some(GruntState::Chase) {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
    }
    for _ in 0..20 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
    }
    brain::struck(&mut enemy, &def, 0, 30.0, Vec3::new(0.0, 2.0, 8.0));
    assert_eq!(state(&enemy), Some(GruntState::React));
    let mut ticks = 0;
    while state(&enemy) == Some(GruntState::React) {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
        ticks += 1;
    }
    let length = rules.sequences.length(rules.sequences.hit);
    assert!((length..=length + 4).contains(&ticks), "{ticks}");
    assert_eq!(state(&enemy), Some(GruntState::Chase));
}

#[test]
fn losing_its_prey_it_stands_alert_then_idles_calm() {
    let (def, rules) = heavy();
    let heavy = rules.heavy.unwrap();
    let world = ground();
    let mut rng = SimRng::new(6, 0);
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let heroes = hero_at(Vec3::new(0.0, 0.0, -20.0));
    while state(&enemy) != Some(GruntState::Fire) {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
    }
    tick(&mut enemy, &def, &[], &world, &mut rng);
    assert_eq!(state(&enemy), Some(GruntState::Stand));
    assert_eq!(mode(&enemy), Some(GruntMode::Alerted));
    for _ in 0..heavy.alert_ticks.1 + 2 {
        let outcome = tick(&mut enemy, &def, &[], &world, &mut rng);
        assert!(outcome.shots.is_empty());
    }
    assert_eq!(state(&enemy), Some(GruntState::Stand));
    assert_eq!(mode(&enemy), Some(GruntMode::Calm));
}

#[test]
fn two_runs_from_the_same_seed_are_the_same() {
    let (def, _) = heavy();
    let world = ground();
    let run = || {
        let mut rng = SimRng::new(9, 1);
        let mut enemy = EnemyMotion::new(
            Vec3::ZERO,
            0.0,
            vec![Vec3::new(6.0, 0.0, 0.0), Vec3::new(6.0, 0.0, -8.0)],
        );
        let heroes = hero_at(Vec3::new(-6.0, 0.0, -30.0));
        let mut shots = Vec::new();
        for _ in 0..900 {
            shots.extend(tick(&mut enemy, &def, &heroes, &world, &mut rng).shots);
        }
        (enemy, shots)
    };
    assert_eq!(run(), run());
}
