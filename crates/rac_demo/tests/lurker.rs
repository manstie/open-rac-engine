//! The Aquatos sewers' lurkers (PLAN.md P1.22; `docs/research/enemies.md`, "Classes 6559
//! and 6594"), driven through the pure step on synthetic ground: hidden until prey comes
//! near, the lurker comes out at its route's home end and walks it, stopping to lob
//! volleys of blobs; the dropper falls in and, with no route, swipes; a hit stops them;
//! losing their prey, they go home.

use bevy::prelude::*;
use rac_demo::Bestiary;
use rac_demo::enemy::brain::{
    self, EnemyMotion, EnemyState, HeroShape, HeroView, Outcome, Surroundings,
};
use rac_demo::enemy::def::{Attack, EnemyDef, Grunt};
use rac_demo::enemy::grunt::GruntState;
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
            half_extents: Vec3::new(80.0, 0.5, 80.0),
        },
        Vec3::new(0.0, -0.5, 0.0),
        Quat::IDENTITY,
    )])
}

fn rules(def: EnemyDef) -> (EnemyDef, Grunt) {
    let Attack::Grunt(rules) = def.attack else {
        panic!("it follows its class's rules");
    };
    assert!(rules.lurker.is_some());
    (def, rules)
}

fn lurker() -> (EnemyDef, Grunt) {
    rules(*Bestiary::default().lurker)
}

fn dropper() -> (EnemyDef, Grunt) {
    rules(*Bestiary::default().dropper)
}

/// The lurker at the origin, its route 16 u along −z.
fn routed() -> EnemyMotion {
    EnemyMotion::new(
        Vec3::ZERO,
        0.0,
        vec![Vec3::ZERO, Vec3::new(0.0, 0.0, -16.0)],
    )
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
fn hidden_it_waits_out_of_play_until_prey_comes_near() {
    let (def, rules) = lurker();
    let world = ground();
    let mut rng = SimRng::new(1, 0);
    let mut enemy = routed();
    let far = hero_at(Vec3::new(30.0, 0.0, 0.0));
    for _ in 0..200 {
        tick(&mut enemy, &def, &far, &world, &mut rng);
        assert_eq!(state(&enemy), Some(GruntState::Buried));
        assert_eq!(enemy.state, EnemyState::Waiting);
        assert!(!enemy.is_alive(), "out of reach");
    }
    let near = hero_at(Vec3::new(0.0, 0.0, -rules.calm_sight + 2.0));
    let mut out = false;
    for _ in 0..20 {
        tick(&mut enemy, &def, &near, &world, &mut rng);
        out |= state(&enemy) == Some(GruntState::Rise);
    }
    assert!(out);
    assert!(enemy.is_alive());
}

#[test]
fn out_it_walks_its_route_and_lobs_volleys_that_land_on_its_prey() {
    let (def, rules) = lurker();
    let lurker = rules.lurker.unwrap();
    let world = ground();
    let mut rng = SimRng::new(2, 0);
    let mut enemy = routed();
    // Off its route, 8 u to its side, within its waking sight.
    let heroes = hero_at(Vec3::new(8.0, 0.0, -10.0));
    let mut shots = Vec::new();
    let mut volleys = 0;
    let mut walked = false;
    for _ in 0..1500 {
        let was = state(&enemy);
        let outcome = tick(&mut enemy, &def, &heroes, &world, &mut rng);
        if state(&enemy) == Some(GruntState::Fire) && was != Some(GruntState::Fire) {
            volleys += 1;
        }
        walked |= state(&enemy) == Some(GruntState::Chase) && enemy.velocity.length() > 1.0;
        shots.extend(outcome.shots);
    }
    assert!(walked);
    assert!(volleys >= 2, "{volleys} volleys");
    assert_eq!(shots.len(), volleys * usize::from(lurker.volley));
    // Along its route, never off it.
    assert!(enemy.position.x.abs() < 0.5, "{}", enemy.position);
    assert!((-16.5..0.5).contains(&enemy.position.z));
    // Each volley's first lands on its prey; the rest about it.
    let (end, _) = fly(shots[0], &heroes, &world);
    assert!(matches!(end, ShotEnd::Hero(_)), "{end:?}");
    for blob in &shots {
        assert_eq!(blob.gravity, lurker.shot.gravity);
        assert_eq!(blob.hit.damage, lurker.shot.hit.damage);
        let (_, at) = fly(*blob, &[], &world);
        assert!(at.with_y(0.0).distance(heroes[0].position) < 2.5, "{at}");
    }
}

#[test]
fn the_dropper_falls_in_and_without_a_route_swipes_at_its_prey() {
    let (def, rules) = dropper();
    let fall = rules.lurker.unwrap().fall.unwrap();
    let world = ground();
    let mut rng = SimRng::new(3, 0);
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let heroes = hero_at(Vec3::new(0.0, 0.0, -10.0));
    let mut highest: f32 = 0.0;
    let mut landed_at = None;
    let mut hits = Vec::new();
    let mut swipes = 0;
    for t in 0..1200 {
        let was = state(&enemy);
        let outcome = tick(&mut enemy, &def, &heroes, &world, &mut rng);
        highest = highest.max(enemy.position.y);
        if landed_at.is_none() && was == Some(GruntState::Rise) && enemy.on_ground {
            landed_at = Some(t);
        }
        if state(&enemy) == Some(GruntState::Swing) && was != Some(GruntState::Swing) {
            swipes += 1;
        }
        hits.extend(outcome.hits);
    }
    assert!(
        (fall.height - 0.5..=fall.height + 0.01).contains(&highest),
        "{highest}"
    );
    assert!(landed_at.is_some());
    assert!(swipes >= 1);
    // At most each of its two balls once a swipe.
    assert!(!hits.is_empty() && hits.len() <= 2 * swipes, "{hits:?}");
    assert!(hits.iter().all(|hit| hit.damage == rules.swing.hit.damage));
    assert!(enemy.position.distance(heroes[0].position) < rules.swing.range + 1.0);
}

#[test]
fn a_hit_stops_it_for_its_hit_sequence_and_it_goes_on() {
    let (def, rules) = dropper();
    let world = ground();
    let mut rng = SimRng::new(4, 0);
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let heroes = hero_at(Vec3::new(0.0, 0.0, -14.0));
    while state(&enemy) != Some(GruntState::Chase) {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
    }
    for _ in 0..20 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
    }
    let push = Vec3::new(0.0, 2.0, 8.0);
    // A tenth of its health is a flinch, which it takes in its stride.
    brain::struck(&mut enemy, &def, 0, def.hitpoints * 0.1, push);
    assert_eq!(state(&enemy), Some(GruntState::Chase));
    brain::struck(&mut enemy, &def, 0, def.hitpoints * 0.3, push);
    assert_eq!(state(&enemy), Some(GruntState::React));
    let at = enemy.position;
    let mut ticks = 0;
    while state(&enemy) == Some(GruntState::React) {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
        ticks += 1;
        assert!(enemy.position.with_y(0.0).distance(at.with_y(0.0)) < 0.3);
    }
    // Its hit sequence, after a blend of 3.
    let length = rules.sequences.length(rules.sequences.hit);
    assert!((length..=length + 4).contains(&ticks), "{ticks}");
    assert_eq!(state(&enemy), Some(GruntState::Chase));
}

#[test]
fn losing_its_prey_it_walks_home_and_idles() {
    let (def, _) = lurker();
    let world = ground();
    let mut rng = SimRng::new(5, 0);
    let mut enemy = routed();
    let heroes = hero_at(Vec3::new(8.0, 0.0, -8.0));
    for _ in 0..300 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
    }
    assert!(
        enemy.position.distance(Vec3::ZERO) > 1.0,
        "{}",
        enemy.position
    );
    let mut home = false;
    for _ in 0..900 {
        tick(&mut enemy, &def, &[], &world, &mut rng);
        home |= state(&enemy) == Some(GruntState::Home);
    }
    assert!(home);
    assert_eq!(state(&enemy), Some(GruntState::Stand));
    assert!(
        enemy.position.with_y(0.0).distance(Vec3::ZERO) < 0.8,
        "{}",
        enemy.position
    );
}

#[test]
fn two_runs_from_the_same_seed_are_the_same() {
    let (def, _) = lurker();
    let world = ground();
    let run = || {
        let mut rng = SimRng::new(9, 1);
        let mut enemy = routed();
        let heroes = hero_at(Vec3::new(6.0, 0.0, -9.0));
        let mut shots = Vec::new();
        for _ in 0..900 {
            shots.extend(tick(&mut enemy, &def, &heroes, &world, &mut rng).shots);
        }
        (enemy, shots)
    };
    assert_eq!(run(), run());
}
