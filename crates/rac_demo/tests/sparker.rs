//! The Crash Site's sparker (PLAN.md P1.22; `docs/research/enemies.md`, "Class 7132"),
//! driven through the pure step on synthetic ground: calm, it wanders round its home and
//! idles; seeing prey, it walks up to it, charges, and zaps it from both hands, then backs
//! off home and comes again; a flinch doesn't stop it, a bigger hit does; losing its prey,
//! it stands alert, then idles.

use bevy::prelude::*;
use rac_demo::Bestiary;
use rac_demo::enemy::brain::{self, EnemyMotion, HeroShape, HeroView, Outcome, Surroundings};
use rac_demo::enemy::def::{Attack, EnemyDef, Grunt};
use rac_demo::enemy::grunt::{GruntMode, GruntState};
use rac_demo::enemy::shot::{self, ShotMotion};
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

fn sparker() -> (EnemyDef, Grunt) {
    let def = Bestiary::default().sparker;
    let Attack::Grunt(rules) = def.attack else {
        panic!("it follows its class's rules");
    };
    assert!(rules.sparker.is_some());
    (def, rules)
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

/// Ticks until it is in `wanted`, at most `most`.
fn until(
    enemy: &mut EnemyMotion,
    def: &EnemyDef,
    heroes: &[HeroView],
    world: &ParryWorld,
    rng: &mut SimRng,
    wanted: GruntState,
    most: u32,
) -> u32 {
    let mut ticks = 0;
    while state(enemy) != Some(wanted) {
        tick(enemy, def, heroes, world, rng);
        ticks += 1;
        assert!(ticks < most, "never {wanted:?}, still {:?}", state(enemy));
    }
    ticks
}

#[test]
fn calm_it_wanders_round_its_home_and_idles() {
    let (def, rules) = sparker();
    let sparker = rules.sparker.unwrap();
    let world = ground();
    let mut rng = SimRng::new(1, 0);
    let home = Vec3::new(5.0, 0.0, 5.0);
    let mut enemy = EnemyMotion::new(home, 0.0, Vec::new());
    tick(&mut enemy, &def, &[], &world, &mut rng);
    assert_eq!(state(&enemy), Some(GruntState::Wander));
    let mut farthest: f32 = 0.0;
    let mut idled = 0;
    let mut wandered = 0;
    for _ in 0..3000 {
        let outcome = tick(&mut enemy, &def, &[], &world, &mut rng);
        assert!(outcome.shots.is_empty());
        farthest = farthest.max((enemy.position - home).with_y(0.0).length());
        match state(&enemy) {
            Some(GruntState::Stand) => idled += 1,
            Some(GruntState::Wander) => wandered += 1,
            other => panic!("{other:?}"),
        }
        assert!(enemy.velocity.length() <= sparker.wander.speed + 0.01);
    }
    assert!(farthest > 2.0, "{farthest}");
    assert!(farthest < sparker.far.1 + 4.0, "{farthest}");
    assert!(idled >= rules.sequences.length(rules.sequences.stand) as usize);
    assert!(wandered >= sparker.wander_ticks.0 as usize);
}

#[test]
fn it_walks_up_charges_and_zaps_its_prey_from_both_hands() {
    let (def, rules) = sparker();
    let sparker = rules.sparker.unwrap();
    let world = ground();
    let mut rng = SimRng::new(2, 0);
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let heroes = hero_at(Vec3::new(0.0, 0.0, -10.0));
    until(
        &mut enemy,
        &def,
        &heroes,
        &world,
        &mut rng,
        GruntState::Chase,
        60,
    );
    until(
        &mut enemy,
        &def,
        &heroes,
        &world,
        &mut rng,
        GruntState::Aim,
        300,
    );
    let near = (heroes[0].position - enemy.position).with_y(0.0).length();
    assert!(near < sparker.reach, "{near}");
    let charged = until(
        &mut enemy,
        &def,
        &heroes,
        &world,
        &mut rng,
        GruntState::Fire,
        100,
    );
    assert_eq!(charged, sparker.charge_ticks + 1);
    // Its two zaps come out together, from either side of it, within its reach.
    let mut zaps: Vec<ShotMotion> = Vec::new();
    let mut ticks = 0;
    while zaps.is_empty() {
        zaps = tick(&mut enemy, &def, &heroes, &world, &mut rng).shots;
        ticks += 1;
        assert!(ticks < 60, "it never zapped");
    }
    assert_eq!(zaps.len(), 2);
    let ahead = enemy.facing();
    let right = Vec3::new(-ahead.z, 0.0, ahead.x);
    let hands: Vec<Vec3> = zaps.iter().map(|zap| zap.anchor.unwrap()).collect();
    assert!((hands[0] - enemy.position).dot(right) > 0.2, "{hands:?}");
    assert!((hands[1] - enemy.position).dot(right) < -0.2, "{hands:?}");
    for zap in &zaps {
        let reach = zap.position.distance(zap.anchor.unwrap());
        assert!(reach <= sparker.most + 0.01, "{reach}");
        assert!(zap.position.y >= -0.01, "{}", zap.position);
        assert_eq!(zap.hit.damage, sparker.zap.hit.damage);
    }
    // They hurt it, once each.
    let mut hits = 0;
    for mut zap in zaps {
        loop {
            let step = shot::step_beam(&mut zap, &heroes, &SHAPE, &[], &world, None);
            hits += step.hits.len();
            if step.over {
                break;
            }
        }
    }
    assert!((1..=2).contains(&hits), "{hits}");
}

#[test]
fn after_its_strike_it_backs_off_home_and_comes_again() {
    let (def, rules) = sparker();
    let sparker = rules.sparker.unwrap();
    let world = ground();
    let mut rng = SimRng::new(3, 0);
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let heroes = hero_at(Vec3::new(0.0, 0.0, -8.0));
    until(
        &mut enemy,
        &def,
        &heroes,
        &world,
        &mut rng,
        GruntState::Fire,
        600,
    );
    until(
        &mut enemy,
        &def,
        &heroes,
        &world,
        &mut rng,
        GruntState::Home,
        200,
    );
    until(
        &mut enemy,
        &def,
        &heroes,
        &world,
        &mut rng,
        GruntState::Chase,
        600,
    );
    let off = (enemy.position).with_y(0.0).length();
    assert!(off < sparker.back_within * 2.0 + 0.2, "{off}");
    until(
        &mut enemy,
        &def,
        &heroes,
        &world,
        &mut rng,
        GruntState::Fire,
        600,
    );
}

#[test]
fn a_flinch_doesnt_stop_it_but_a_bigger_hit_does() {
    let (def, rules) = sparker();
    let world = ground();
    let mut rng = SimRng::new(4, 0);
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let heroes = hero_at(Vec3::new(0.0, 0.0, -10.0));
    until(
        &mut enemy,
        &def,
        &heroes,
        &world,
        &mut rng,
        GruntState::Chase,
        60,
    );
    let flinch = def.hitpoints * rules.react.small * 0.5;
    brain::struck(&mut enemy, &def, 0, flinch, Vec3::new(0.0, 2.0, 8.0));
    assert_eq!(state(&enemy), Some(GruntState::Chase));
    brain::struck(&mut enemy, &def, 0, 2.0, Vec3::new(0.0, 2.0, 8.0));
    assert_eq!(state(&enemy), Some(GruntState::React));
    let at = enemy.position;
    let ticks = until(
        &mut enemy,
        &def,
        &heroes,
        &world,
        &mut rng,
        GruntState::Chase,
        200,
    );
    let length = rules.sequences.length(rules.sequences.hit);
    assert!((length..=length + 4).contains(&ticks), "{ticks}");
    // No launch: it stood where it was hit.
    assert!((enemy.position - at).with_y(0.0).length() < 0.5);
}

#[test]
fn losing_its_prey_it_stands_alert_then_idles_calm() {
    let (def, rules) = sparker();
    let sparker = rules.sparker.unwrap();
    let world = ground();
    let mut rng = SimRng::new(5, 0);
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let heroes = hero_at(Vec3::new(0.0, 0.0, -10.0));
    until(
        &mut enemy,
        &def,
        &heroes,
        &world,
        &mut rng,
        GruntState::Chase,
        60,
    );
    tick(&mut enemy, &def, &[], &world, &mut rng);
    assert_eq!(state(&enemy), Some(GruntState::Stand));
    assert_eq!(mode(&enemy), Some(GruntMode::Alerted));
    for _ in 0..sparker.alert_ticks.1 + 2 {
        tick(&mut enemy, &def, &[], &world, &mut rng);
    }
    assert_eq!(mode(&enemy), Some(GruntMode::Calm));
}

#[test]
fn two_runs_from_the_same_seed_are_the_same() {
    let (def, _) = sparker();
    let world = ground();
    let run = || {
        let mut rng = SimRng::new(9, 1);
        let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
        let heroes = hero_at(Vec3::new(-3.0, 0.0, -12.0));
        let mut shots = Vec::new();
        for _ in 0..1200 {
            shots.extend(tick(&mut enemy, &def, &heroes, &world, &mut rng).shots);
        }
        (enemy, shots)
    };
    assert_eq!(run(), run());
}
