//! Florana's plant (PLAN.md P1.22; `docs/research/enemies.md`, "Class 5882"), driven
//! through the pure step on synthetic ground: buried and out of reach until it sees prey,
//! it rises and, rooted, shoots at prey 9 u or more away and lashes down at prey nearer;
//! with none it sways, then rests where it rose.

use bevy::prelude::*;
use rac_demo::Bestiary;
use rac_demo::enemy::brain::{
    self, EnemyMotion, EnemyState, HeroShape, HeroView, Outcome, Surroundings,
};
use rac_demo::enemy::def::{Attack, EnemyDef, Grunt};
use rac_demo::enemy::grunt::{self, GruntState};
use rac_demo::enemy::plant::Plant;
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

fn plant() -> (EnemyDef, Grunt, Plant) {
    let def = *Bestiary::default().plant;
    let Attack::Grunt(rules) = def.attack else {
        panic!("it follows its class's rules");
    };
    let plant = rules.plant.expect("it is a plant");
    (def, rules, plant)
}

/// It on the floor at the origin facing −z.
fn body() -> EnemyMotion {
    EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new())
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

#[test]
fn it_stays_buried_out_of_reach_until_it_sees_prey_then_rises() {
    let (def, rules, _) = plant();
    let world = ground();
    let mut rng = SimRng::new(1, 0);
    let mut enemy = body();
    // Beyond its buried sight of 16 u.
    let far = hero_at(Vec3::new(0.0, 0.0, -20.0));
    let mut hidden = false;
    for _ in 0..300 {
        hidden |= tick(&mut enemy, &def, &far, &world, &mut rng).hidden;
        assert_eq!(state(&enemy), Some(GruntState::Buried));
        assert_eq!(enemy.state, EnemyState::Waiting);
    }
    assert!(hidden, "it goes out of reach");
    // Within it: it rises after its wait, its looks every 8 ticks.
    let near = hero_at(Vec3::new(0.0, 0.0, -12.0));
    let mut rose = None;
    for at in 0..120 {
        let outcome = tick(&mut enemy, &def, &near, &world, &mut rng);
        if outcome.shown {
            rose = Some(at);
            break;
        }
    }
    let rose = rose.expect("it rises");
    assert!(
        rose <= rules.notice_ticks.1 + rules.search_every + 1,
        "{rose}"
    );
    assert_eq!(state(&enemy), Some(GruntState::Rise));
    assert!(enemy.position.distance(Vec3::ZERO) < 1e-3);
}

#[test]
fn it_shoots_at_prey_far_off_again_and_again_and_never_moves() {
    let (def, _, plant) = plant();
    let world = ground();
    let mut rng = SimRng::new(2, 0);
    let mut enemy = body();
    let hero = Vec3::new(6.0, 0.0, -12.0);
    let heroes = hero_at(hero);
    let mut shots = Vec::new();
    for _ in 0..1500 {
        let outcome = tick(&mut enemy, &def, &heroes, &world, &mut rng);
        assert!(outcome.hits.is_empty(), "it doesn't lash so far");
        shots.extend(outcome.shots);
        assert!(enemy.position.distance(Vec3::ZERO) < 1e-3, "it is rooted");
    }
    assert!(shots.len() >= 2, "{} shots", shots.len());
    for shot in &shots {
        // From its head, high over its roots, at the hero's feet at its speed.
        assert!(shot.position.y > 3.0, "from {}", shot.position);
        let way = (hero - shot.position).normalize();
        assert!(shot.velocity.normalize().dot(way) > 0.999);
        assert!((shot.velocity.length() - plant.shot.speed).abs() < 1e-3);
        assert_eq!(shot.hit.damage, plant.shot.hit.damage);
    }
    // Turned to face him.
    let bearing = (hero - enemy.position).with_y(0.0).normalize();
    assert!(enemy.facing().dot(bearing) > 0.99);
}

#[test]
fn it_lashes_down_at_prey_within_9_u_once_a_lash() {
    let (def, rules, _) = plant();
    let world = ground();
    let mut rng = SimRng::new(3, 0);
    let mut enemy = body();
    // Within its lash's reach of 9 u, where its head comes down.
    let heroes = hero_at(Vec3::new(0.0, 0.0, -8.0));
    let mut hits = Vec::new();
    let mut lashes = 0;
    for _ in 0..1200 {
        let was = state(&enemy);
        let outcome = tick(&mut enemy, &def, &heroes, &world, &mut rng);
        assert!(outcome.shots.is_empty(), "it doesn't shoot so near");
        hits.extend(outcome.hits);
        if state(&enemy) == Some(GruntState::Swing) && was != Some(GruntState::Swing) {
            lashes += 1;
        }
    }
    assert!(lashes >= 2, "{lashes} lashes");
    assert_eq!(hits.len(), lashes, "{hits:?}");
    assert!(hits.iter().all(|hit| hit.damage == rules.swing.hit.damage));
}

#[test]
fn its_prey_gone_it_sways_then_rests_and_rises_again_for_more() {
    let (def, rules, _) = plant();
    let world = ground();
    let mut rng = SimRng::new(4, 0);
    let mut enemy = body();
    let heroes = hero_at(Vec3::new(0.0, 0.0, -12.0));
    for _ in 0..200 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
    }
    assert_ne!(enemy.state, EnemyState::Waiting);
    // Gone: it finishes what it was at, then sways, then rests, up and in reach.
    let mut swayed = false;
    let mut rested = None;
    for at in 0..(200 + rules.hit_alert_ticks.1) {
        let outcome = tick(&mut enemy, &def, &[], &world, &mut rng);
        assert!(!outcome.hidden);
        swayed |= state(&enemy) == Some(GruntState::Stand);
        if state(&enemy) == Some(GruntState::Sit) {
            rested = Some(at);
            break;
        }
    }
    assert!(swayed);
    let rested = rested.expect("it rests");
    assert!(rested >= rules.hit_alert_ticks.0, "{rested}");
    assert_ne!(enemy.state, EnemyState::Waiting);
    // Back, he sets it rising again.
    let mut rose = false;
    for _ in 0..120 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
        rose |= state(&enemy) == Some(GruntState::Rise);
    }
    assert!(rose);
}

#[test]
fn a_hit_doesn_t_move_it_and_it_goes_on_at_its_prey() {
    let (def, rules, _) = plant();
    let world = ground();
    let mut rng = SimRng::new(5, 0);
    let mut enemy = body();
    let heroes = hero_at(Vec3::new(0.0, 0.0, -12.0));
    for _ in 0..200 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
    }
    grunt::struck(&mut enemy, &def, &rules, 2.0, Vec3::new(0.0, 5.0, 20.0));
    tick(&mut enemy, &def, &heroes, &world, &mut rng);
    assert!(
        matches!(state(&enemy), Some(GruntState::Aim)),
        "{:?}",
        state(&enemy)
    );
    for _ in 0..60 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
    }
    assert!(enemy.position.distance(Vec3::ZERO) < 1e-3);
}

#[test]
fn two_runs_from_the_same_seed_are_the_same() {
    let (def, ..) = plant();
    let world = ground();
    let run = || {
        let mut rng = SimRng::new(9, 1);
        let mut enemy = body();
        let heroes = hero_at(Vec3::new(3.0, 0.0, -10.0));
        for _ in 0..900 {
            tick(&mut enemy, &def, &heroes, &world, &mut rng);
        }
        enemy
    };
    assert_eq!(run(), run());
}
