//! Florana's stinger (PLAN.md P1.22; `docs/research/enemies.md`, "Class 6619"), driven
//! through the pure step on synthetic ground: it bobs over the ground round its home, comes
//! at prey it sees on a curve, stops to strike with its tail, backs off and comes again,
//! and fighting it rises to its prey's middle.

use bevy::prelude::*;
use rac_demo::Bestiary;
use rac_demo::enemy::brain::{self, EnemyMotion, HeroShape, HeroStrike, HeroView, Surroundings};
use rac_demo::enemy::def::{Attack, EnemyDef, Grunt};
use rac_demo::enemy::grunt::GruntState;
use rac_demo::enemy::stinger::Sting;
use rac_hero::{BodyPlacement, Collider, ParryWorld};
use rac_sim::SimRng;

const SHAPE: HeroShape = HeroShape {
    radius: 0.45,
    bottom: 0.5,
    top: 1.05,
};
const ME: Entity = Entity::from_raw_u32(1).unwrap();

/// The floor, and with `step` a block 1 u high round (0, 0, −6) for a hero to stand on.
fn ground(step: bool) -> ParryWorld {
    let mut bodies = vec![BodyPlacement::fixed(
        Collider::Cuboid {
            half_extents: Vec3::new(80.0, 0.5, 80.0),
        },
        Vec3::new(0.0, -0.5, 0.0),
        Quat::IDENTITY,
    )];
    if step {
        bodies.push(BodyPlacement::fixed(
            Collider::Cuboid {
                half_extents: Vec3::new(1.0, 0.5, 1.0),
            },
            Vec3::new(0.0, 0.5, -6.0),
            Quat::IDENTITY,
        ));
    }
    ParryWorld::new(&bodies)
}

fn stinger() -> (EnemyDef, Grunt, Sting) {
    let def = *Bestiary::default().stinger;
    let Attack::Grunt(rules) = def.attack else {
        panic!("it follows its class's rules");
    };
    let sting = rules.sting.expect("it stings");
    (def, rules, sting)
}

/// It placed on the floor at the origin facing −z.
fn body() -> EnemyMotion {
    EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new())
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

#[test]
fn it_bobs_half_a_unit_over_the_floor_round_its_home_without_end() {
    let (def, _, sting) = stinger();
    let world = ground(false);
    let mut rng = SimRng::new(1, 0);
    let mut enemy = body();
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    let mut furthest: f32 = 0.0;
    let mut moved = 0.0;
    for _ in 0..1200 {
        let was = enemy.position;
        tick(&mut enemy, &def, &[], &world, &mut rng);
        assert_eq!(state(&enemy), Some(GruntState::Wander));
        low = low.min(enemy.position.y);
        high = high.max(enemy.position.y);
        furthest = furthest.max(enemy.position.with_y(0.0).length());
        moved += (enemy.position - was).with_y(0.0).length();
    }
    assert!(
        (enemy.home.y - sting.hover).abs() < 1e-4,
        "home {}",
        enemy.home
    );
    // Up and down by its bob about its height.
    assert!((high - (sting.hover + sting.bob)).abs() < 0.01, "{high}");
    assert!((low - (sting.hover - sting.bob)).abs() < 0.01, "{low}");
    // Its points are within 3 u of home, but it flies along its facing at 6 u/s and turns
    // to each new point as it goes, swinging wide past them.
    assert!(furthest < 7.0, "{furthest}");
    assert!(moved > 20.0, "it flew {moved} u");
}

#[test]
fn it_comes_at_its_prey_on_a_curve_strikes_once_backs_off_and_comes_again() {
    let (def, rules, sting) = stinger();
    let world = ground(false);
    let mut rng = SimRng::new(2, 0);
    let mut enemy = body();
    // Within its calm sight of 8 u.
    let hero = Vec3::new(0.0, 0.0, -7.0);
    let heroes = hero_at(hero);
    let mut hits = Vec::new();
    let mut struck_from = None;
    let mut backed = 0.0f32;
    let mut again = false;
    let mut off_bearing: f32 = 0.0;
    for _ in 0..900 {
        let was = state(&enemy);
        hits.extend(tick(&mut enemy, &def, &heroes, &world, &mut rng));
        let now = state(&enemy);
        if now == Some(GruntState::Chase) && enemy.velocity.with_y(0.0).length() > 3.0 {
            let way = enemy.velocity.with_y(0.0).normalize();
            let bearing = (hero - enemy.position).with_y(0.0).normalize();
            off_bearing = off_bearing.max(way.angle_between(bearing).to_degrees());
        }
        if now == Some(GruntState::Swing) && was == Some(GruntState::Chase) && struck_from.is_none()
        {
            struck_from = Some(enemy.position);
            let near = (hero - enemy.position).with_y(0.0).length();
            assert!(near < sting.range, "it strikes from {near} u");
        }
        if now == Some(GruntState::BackOff) {
            backed = backed.max((enemy.position - hero).with_y(0.0).length());
        }
        if was == Some(GruntState::BackOff) && now == Some(GruntState::Chase) {
            again = true;
            break;
        }
    }
    assert!(struck_from.is_some(), "it strikes");
    // Its heading off its prey's bearing by its angle of 15° to 35°.
    assert!(off_bearing > 10.0 && off_bearing < 40.0, "{off_bearing}°");
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].damage, rules.swing.hit.damage);
    assert!(backed > 3.5, "it backed off to {backed} u");
    assert!(again, "it comes again");
}

#[test]
fn fighting_it_rises_to_its_prey_s_middle() {
    let (def, _, sting) = stinger();
    let world = ground(true);
    let mut rng = SimRng::new(3, 0);
    let mut enemy = body();
    // On the block, 1 u up: his middle 1.5 u up.
    let heroes = hero_at(Vec3::new(0.0, 1.0, -6.0));
    let mut highest: f32 = 0.0;
    for _ in 0..240 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
        highest = highest.max(enemy.position.y);
    }
    // Held there through its bob, which its easing outruns.
    let middle = 1.0 + sting.fight_height;
    assert!((highest - middle).abs() < 0.02, "{highest}");
    assert!(
        (enemy.position.y - middle).abs() < 0.02,
        "{}",
        enemy.position.y
    );
}

#[test]
fn two_runs_from_the_same_seed_are_the_same() {
    let (def, ..) = stinger();
    let world = ground(false);
    let run = || {
        let mut rng = SimRng::new(9, 1);
        let mut enemy = body();
        let heroes = hero_at(Vec3::new(2.0, 0.0, -7.0));
        for _ in 0..900 {
            tick(&mut enemy, &def, &heroes, &world, &mut rng);
        }
        enemy
    };
    assert_eq!(run(), run());
}
