//! The Aquatos sewers' crawlers (PLAN.md P1.22; `docs/research/enemies.md`, "The sewers'
//! crawlers"), driven through the pure step on synthetic ground: idle until they see prey,
//! they chase it and lunge in; the smaller sizes tumble away from a killing hit and burst,
//! hurting the enemies they meet; the largest reacts to a hit and comes on.

use bevy::prelude::*;
use rac_demo::Bestiary;
use rac_demo::enemy::brain::{
    self, EnemyMotion, EnemyState, EnemyView, HeroShape, HeroView, Outcome, Surroundings,
};
use rac_demo::enemy::def::{Attack, EnemyDef, Grunt};
use rac_demo::enemy::grunt::GruntState;
use rac_hero::{BodyPlacement, Collider, ParryWorld};
use rac_sim::SimRng;

const SHAPE: HeroShape = HeroShape {
    radius: 0.45,
    bottom: 0.5,
    top: 1.05,
};
const ME: Entity = Entity::from_raw_u32(1).unwrap();
const OTHER: Entity = Entity::from_raw_u32(2).unwrap();

fn ground() -> ParryWorld {
    ParryWorld::new(&[BodyPlacement::fixed(
        Collider::Cuboid {
            half_extents: Vec3::new(80.0, 0.5, 80.0),
        },
        Vec3::new(0.0, -0.5, 0.0),
        Quat::IDENTITY,
    )])
}

fn crawler(def: EnemyDef) -> (EnemyDef, Grunt) {
    let Attack::Grunt(rules) = def.attack else {
        panic!("it follows its class's rules");
    };
    assert!(rules.crawler.is_some());
    (def, rules)
}

fn small() -> (EnemyDef, Grunt) {
    crawler(*Bestiary::default().crawler_small)
}

fn big() -> (EnemyDef, Grunt) {
    crawler(*Bestiary::default().crawler_big)
}

/// It on the floor at the origin facing −z.
fn body() -> EnemyMotion {
    EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new())
}

fn tick_among(
    enemy: &mut EnemyMotion,
    def: &EnemyDef,
    heroes: &[HeroView],
    enemies: &[EnemyView],
    world: &ParryWorld,
    rng: &mut SimRng,
) -> Outcome {
    let around = Surroundings {
        heroes,
        hero_shape: SHAPE,
        me: ME,
        enemies,
        gravity: 30.0,
        world,
    };
    brain::step(enemy, def, &around, rng)
}

fn tick(
    enemy: &mut EnemyMotion,
    def: &EnemyDef,
    heroes: &[HeroView],
    world: &ParryWorld,
    rng: &mut SimRng,
) -> Outcome {
    tick_among(enemy, def, heroes, &[], world, rng)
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
fn it_idles_then_chases_prey_it_sees_and_lunges_in_hurting_once_a_lunge() {
    let (def, rules) = small();
    let world = ground();
    let mut rng = SimRng::new(1, 0);
    let mut enemy = body();
    for _ in 0..120 {
        tick(&mut enemy, &def, &[], &world, &mut rng);
        assert_eq!(state(&enemy), Some(GruntState::Stand));
    }
    assert!(enemy.position.distance(Vec3::ZERO) < 1e-3);
    let heroes = hero_at(Vec3::new(0.0, 0.0, -10.0));
    let mut hits = Vec::new();
    let mut lunges = 0;
    let mut fastest: f32 = 0.0;
    let mut nearest = f32::MAX;
    for _ in 0..900 {
        let was = state(&enemy);
        let outcome = tick(&mut enemy, &def, &heroes, &world, &mut rng);
        hits.extend(outcome.hits);
        nearest = nearest.min(enemy.position.distance(heroes[0].position));
        let now = state(&enemy);
        if now == Some(GruntState::Swing) {
            fastest = fastest.max(enemy.velocity.with_y(0.0).length());
            if was != now {
                lunges += 1;
            }
        }
    }
    assert!(lunges >= 2, "{lunges} lunges");
    // Up to his body, not into it.
    assert!(nearest > def.radius + SHAPE.radius - 0.05, "{nearest}");
    assert!(!hits.is_empty() && hits.len() <= lunges, "{hits:?}");
    assert!(hits.iter().all(|hit| hit.damage == rules.swing.hit.damage));
    // Its rush, several of its walker's steps a tick, outruns its chase.
    assert!(fastest > 2.0 * rules.chase.speed, "{fastest}");
}

#[test]
fn its_prey_gone_it_wanders_round_home_then_idles() {
    let (def, rules) = small();
    let world = ground();
    let mut rng = SimRng::new(2, 0);
    let mut enemy = body();
    let heroes = hero_at(Vec3::new(0.0, 0.0, -10.0));
    for _ in 0..200 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
    }
    let mut wandered = false;
    let mut furthest: f32 = 0.0;
    for _ in 0..600 {
        tick(&mut enemy, &def, &[], &world, &mut rng);
        wandered |= state(&enemy) == Some(GruntState::Wander);
        if state(&enemy) == Some(GruntState::Wander) {
            furthest = furthest.max(enemy.position.with_y(0.0).length());
        }
    }
    assert!(wandered);
    assert!(furthest < rules.wander.far + 3.0, "{furthest}");
    assert_eq!(state(&enemy), Some(GruntState::Stand));
}

#[test]
fn killed_a_small_one_tumbles_away_from_its_hitter_and_bursts() {
    let (def, _) = small();
    let world = ground();
    let mut rng = SimRng::new(3, 0);
    let mut enemy = body();
    tick(&mut enemy, &def, &[], &world, &mut rng);
    // Struck from the +x side, pushed toward −x.
    brain::struck(&mut enemy, &def, 0, 1.0, Vec3::new(-8.0, 2.0, 0.0));
    assert!(brain::killed(&mut enemy, &def));
    let mut gone = None;
    for at in 0..=def.death_ticks + 2 {
        if tick(&mut enemy, &def, &[], &world, &mut rng).vanished {
            gone = Some(at);
            break;
        }
    }
    assert!(gone.is_some(), "it bursts");
    assert!(enemy.position.x < -0.3, "it went {}", enemy.position);
    assert!(enemy.position.z.abs() < 0.1);
}

#[test]
fn tumbling_into_another_enemy_it_bursts_there_and_hurts_it() {
    let (def, _) = small();
    let world = ground();
    let mut rng = SimRng::new(4, 0);
    let mut enemy = body();
    tick(&mut enemy, &def, &[], &world, &mut rng);
    let other = [EnemyView {
        entity: OTHER,
        position: Vec3::new(-1.0, 0.0, 0.0),
        radius: 0.6,
        height: 1.0,
        alive: true,
        infected: false,
        ally: false,
        waiting: None,
        group: None,
        crowds: true,
        volleying: None,
        squad: None,
        alarmed: false,
        has_turn: false,
    }];
    brain::struck(&mut enemy, &def, 0, 1.0, Vec3::new(-8.0, 2.0, 0.0));
    brain::killed(&mut enemy, &def);
    let mut foe_hits = Vec::new();
    let mut vanished = false;
    for _ in 0..10 {
        let outcome = tick_among(&mut enemy, &def, &[], &other, &world, &mut rng);
        foe_hits.extend(outcome.foe_hits);
        vanished |= outcome.vanished;
    }
    assert_eq!(foe_hits.len(), 1, "{foe_hits:?}");
    assert_eq!(foe_hits[0].target, OTHER);
    assert_eq!(foe_hits[0].damage, 5.0);
    assert!(vanished);
}

#[test]
fn the_large_one_reacts_to_a_hit_comes_on_and_bursts_where_it_dies() {
    let (def, _) = big();
    let world = ground();
    let mut rng = SimRng::new(5, 0);
    let mut enemy = body();
    let heroes = hero_at(Vec3::new(0.0, 0.0, -10.0));
    for _ in 0..100 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
    }
    brain::struck(&mut enemy, &def, 0, 1.0, Vec3::new(0.0, 2.0, 8.0));
    assert_eq!(state(&enemy), Some(GruntState::React));
    let mut back = false;
    for _ in 0..200 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
        back |= matches!(state(&enemy), Some(GruntState::Chase | GruntState::Swing));
    }
    assert!(back);
    brain::struck(&mut enemy, &def, 0, 4.0, Vec3::new(0.0, 2.0, 8.0));
    brain::killed(&mut enemy, &def);
    let at = enemy.position;
    assert!(tick(&mut enemy, &def, &heroes, &world, &mut rng).vanished);
    assert_eq!(enemy.state, EnemyState::Dead);
    assert!(enemy.position.distance(at) < 0.1);
}

#[test]
fn two_runs_from_the_same_seed_are_the_same() {
    let (def, _) = small();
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
