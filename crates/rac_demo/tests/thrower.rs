//! Florana's thrower (PLAN.md P1.22; `docs/research/enemies.md`, "Class 5805"), driven
//! through the pure step on synthetic ground: it sits until it sees prey, runs at it,
//! throws its blade, which hurts its prey once and comes back to be caught while the
//! thrower steps aside, holds its throw with a wall between, and swings up close.

use bevy::prelude::*;
use rac_demo::Bestiary;
use rac_demo::enemy::brain::{self, EnemyMotion, HeroShape, HeroStrike, HeroView, Surroundings};
use rac_demo::enemy::def::{Attack, EnemyDef, Grunt};
use rac_demo::enemy::grunt::GruntState;
use rac_demo::enemy::thrower::Throw;
use rac_hero::{BodyPlacement, Collider, ParryWorld};
use rac_sim::SimRng;

const SHAPE: HeroShape = HeroShape {
    radius: 0.45,
    bottom: 0.5,
    top: 1.05,
};
const ME: Entity = Entity::from_raw_u32(1).unwrap();

fn ground(wall: bool) -> ParryWorld {
    let mut bodies = vec![BodyPlacement::fixed(
        Collider::Cuboid {
            half_extents: Vec3::new(80.0, 0.5, 80.0),
        },
        Vec3::new(0.0, -0.5, 0.0),
        Quat::IDENTITY,
    )];
    if wall {
        // Across the way between them, 4 u ahead of it, taller than either.
        bodies.push(BodyPlacement::fixed(
            Collider::Cuboid {
                half_extents: Vec3::new(4.0, 3.0, 0.25),
            },
            Vec3::new(0.0, 3.0, -4.0),
            Quat::IDENTITY,
        ));
    }
    ParryWorld::new(&bodies)
}

fn thrower() -> (EnemyDef, Grunt, Throw) {
    let def = *Bestiary::default().thrower;
    let Attack::Grunt(rules) = def.attack else {
        panic!("it follows its class's rules");
    };
    let throw = rules.throw.expect("it throws");
    (def, rules, throw)
}

/// It at the origin facing −z.
fn body() -> EnemyMotion {
    let enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    assert!(
        enemy.facing().distance(Vec3::NEG_Z) < 1e-5,
        "yaw 0 faces −z"
    );
    enemy
}

fn tick(
    enemy: &mut EnemyMotion,
    def: &EnemyDef,
    heroes: &[HeroView],
    world: &ParryWorld,
    rng: &mut SimRng,
) -> Vec<HeroStrike> {
    let around = Surroundings {
        heroes,
        hero_shape: SHAPE,
        me: ME,
        enemies: &[],
        gravity: 30.0,
        world,
    };
    brain::step(enemy, def, &around, rng).hits
}

fn hero_at(z: f32) -> [HeroView; 1] {
    [HeroView {
        player: 0,
        position: Vec3::new(0.0, 0.0, z),
        alive: true,
        ..default()
    }]
}

fn state(enemy: &EnemyMotion) -> GruntState {
    enemy.grunt.as_ref().expect("its mind").state
}

#[test]
fn it_sits_until_it_sees_prey_then_runs_at_it_at_seven_a_second() {
    let (def, rules, _) = thrower();
    let world = ground(false);
    let mut rng = SimRng::new(1, 0);
    let mut enemy = body();
    for _ in 0..200 {
        tick(&mut enemy, &def, &[], &world, &mut rng);
        assert_eq!(state(&enemy), GruntState::Sit);
        assert!(enemy.position.distance(Vec3::ZERO) < 1e-4);
    }
    assert_eq!(enemy.grunt.as_ref().unwrap().sequence, rules.sits.unwrap());
    // Within its calm sight of 16 u, beyond its throw.
    let heroes = hero_at(-15.0);
    let mut fastest: f32 = 0.0;
    let mut chased = false;
    for _ in 0..90 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
        chased |= state(&enemy) == GruntState::Chase;
        fastest = fastest.max(enemy.velocity.with_y(0.0).length());
    }
    assert!(chased);
    assert!((fastest - rules.chase.speed).abs() < 0.05, "{fastest}");
}

#[test]
fn its_blade_homes_in_hurts_once_and_swings_back_to_be_caught_as_it_steps_aside() {
    let (def, rules, throw) = thrower();
    let world = ground(false);
    let mut rng = SimRng::new(2, 0);
    let mut enemy = body();
    // 8 u ahead: within its throw, beyond its swing.
    let heroes = hero_at(-8.0);
    let mut thrown_at = None;
    let mut hits = Vec::new();
    let mut stepped = Vec3::ZERO;
    let mut caught_at = None;
    let mut furthest: f32 = 0.0;
    for t in 0..600 {
        let was = enemy.position;
        hits.extend(tick(&mut enemy, &def, &heroes, &world, &mut rng));
        let mind = enemy.grunt.as_ref().unwrap();
        if state(&enemy) == GruntState::Throw && thrown_at.is_none() {
            thrown_at = Some(t);
        }
        if let Some(blade) = &mind.blade {
            furthest = furthest.max(blade.position().distance(enemy.position));
            // Out, at its one speed.
            let speed = Vec3::from_array(blade.velocity).length();
            assert!((speed - throw.blade.speed).abs() < 1e-3, "{speed}");
        }
        if state(&enemy) == GruntState::Strafe {
            stepped += enemy.position - was;
            // It keeps its facing as it steps aside.
            assert!(enemy.facing().distance(Vec3::NEG_Z) < 0.2);
        }
        if state(&enemy) == GruntState::Catch && caught_at.is_none() {
            caught_at = Some(t);
            assert!(mind.blade.is_none(), "it catches it once it's back");
        }
        if caught_at.is_some() && state(&enemy) == GruntState::Chase {
            break;
        }
    }
    assert!(thrown_at.is_some(), "it throws");
    assert!(caught_at.is_some(), "it catches its blade");
    // The blade reached the hero, 8 u off, and hurt him once for the thrower's 3.
    assert!(furthest > 6.0, "the blade went {furthest} out");
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].damage, throw.blade.hit.damage);
    assert_eq!(throw.blade.hit.damage, rules.swing.hit.damage);
    // It stepped across, not toward him.
    assert!(stepped.x.abs() > 1.0, "stepped {stepped}");
    assert!(stepped.z.abs() < 0.5, "stepped {stepped}");
}

#[test]
fn it_holds_its_throw_with_a_wall_between() {
    let (def, ..) = thrower();
    let world = ground(true);
    let mut rng = SimRng::new(3, 0);
    let mut enemy = body();
    let heroes = hero_at(-9.0);
    for _ in 0..240 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
        assert_ne!(state(&enemy), GruntState::Throw);
        assert!(enemy.grunt.as_ref().unwrap().blade.is_none());
    }
}

#[test]
fn up_close_it_swings_its_blade_for_three() {
    let (def, rules, _) = thrower();
    let world = ground(false);
    let mut rng = SimRng::new(4, 0);
    let mut enemy = body();
    let heroes = hero_at(-2.0);
    let mut hits = Vec::new();
    let mut swung = false;
    for _ in 0..240 {
        hits.extend(tick(&mut enemy, &def, &heroes, &world, &mut rng));
        swung |= state(&enemy) == GruntState::Swing;
        assert_ne!(state(&enemy), GruntState::Throw, "too near to throw");
    }
    assert!(swung);
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|hit| hit.damage == rules.swing.hit.damage));
}

#[test]
fn two_runs_from_the_same_seed_are_the_same() {
    let (def, ..) = thrower();
    let world = ground(false);
    let run = || {
        let mut rng = SimRng::new(9, 1);
        let mut enemy = body();
        let heroes = hero_at(-8.0);
        for _ in 0..600 {
            tick(&mut enemy, &def, &heroes, &world, &mut rng);
        }
        enemy
    };
    assert_eq!(run(), run());
}
