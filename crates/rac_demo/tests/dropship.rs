//! UYA's dropship (PLAN.md P1.22; `docs/research/enemies.md`, "Class 6476"), driven
//! through the pure step on synthetic ground with its group: parked until sent, its flight
//! in, its drops' timings and places, the cargo's fall, its flight back, a hit; then in an
//! app, its cargo out of reach until it is let out.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use rac_combat::{CombatPlugin, Hurtbox};
use rac_demo::enemy::brain::{
    self, CargoDrop, EnemyMotion, EnemyState, EnemyView, HeroShape, HeroView, Surroundings,
};
use rac_demo::enemy::def::{Attack, EnemyDef, Grunt};
use rac_demo::enemy::dropship::Dropship;
use rac_demo::enemy::grunt::{self, GruntState};
use rac_demo::{Bestiary, EnemyBody, EnemyKind, EnemyPlugin, enemy_bundle};
use rac_hero::{BodyPlacement, Collider, HeroPlugin, HeroProfile, ParryWorld, hero_bundle};
use rac_input::PlayerInputs;
use rac_sim::{SimPlugin, SimRng, TICK_HZ};
use std::f32::consts::FRAC_PI_2;
use std::time::Duration;

const SHAPE: HeroShape = HeroShape {
    radius: 0.45,
    bottom: 0.5,
    top: 1.05,
};

/// Its home, far off to the west, and its route east to its stop 4 u over the origin.
const HOME: Vec3 = Vec3::new(-80.0, 6.0, 0.0);
const STOP: Vec3 = Vec3::new(0.0, 4.0, 0.0);

fn open() -> ParryWorld {
    ParryWorld::new(&[BodyPlacement::fixed(
        Collider::Cuboid {
            half_extents: Vec3::new(120.0, 0.5, 120.0),
        },
        Vec3::new(0.0, -0.5, 0.0),
        Quat::IDENTITY,
    )])
}

fn hero(x: f32, z: f32) -> HeroView {
    HeroView {
        player: 0,
        position: Vec3::new(x, 0.0, z),
        alive: true,
        ..default()
    }
}

fn rules(def: &EnemyDef) -> &Grunt {
    let Attack::Grunt(rules) = &def.attack else {
        panic!("it follows its class's rules");
    };
    rules
}

fn numbers(def: &EnemyDef) -> Dropship {
    def.dropship().copied().expect("a dropship")
}

/// A dropship and its group (group 1): each with its definition, the dropship first.
struct Scene {
    bodies: Vec<EnemyMotion>,
    defs: Vec<EnemyDef>,
    rng: SimRng,
    world: ParryWorld,
}

impl Scene {
    fn new(cargo: &[EnemyKind]) -> Self {
        let bestiary = Bestiary::default();
        let ship = EnemyMotion::new(HOME, -FRAC_PI_2, vec![Vec3::new(-40.0, 6.0, 0.0), STOP])
            .in_group(Some(1));
        let mut bodies = vec![ship];
        let mut defs = vec![bestiary.get(EnemyKind::Dropship).clone()];
        for kind in cargo {
            bodies.push(EnemyMotion::new(STOP.with_y(0.0), 0.0, Vec::new()).in_group(Some(1)));
            defs.push(bestiary.get(*kind).clone());
        }
        Self {
            bodies,
            defs,
            rng: SimRng::default(),
            world: open(),
        }
    }

    fn ship(&self) -> &EnemyMotion {
        &self.bodies[0]
    }

    fn state(&self) -> GruntState {
        self.ship().grunt.as_ref().unwrap().state
    }

    /// One tick as `run_enemies` runs it: each steps in order, seeing the others as they
    /// were at the tick's start, then the drops let out the first of their group waiting.
    fn tick(&mut self, heroes: &[HeroView]) -> Vec<CargoDrop> {
        let views: Vec<EnemyView> = self
            .bodies
            .iter()
            .zip(&self.defs)
            .enumerate()
            .map(|(i, (body, def))| EnemyView::of(entity(i), body, def))
            .collect();
        let mut drops = Vec::new();
        for (i, (body, def)) in self.bodies.iter_mut().zip(&self.defs).enumerate() {
            let around = Surroundings {
                heroes,
                hero_shape: SHAPE,
                me: entity(i),
                enemies: &views,
                gravity: 30.0,
                world: &self.world,
            };
            drops.extend(brain::step(body, def, &around, &mut self.rng).drops);
        }
        for drop in &drops {
            if let Some(i) = (1..self.bodies.len()).find(|&i| {
                self.bodies[i].group == Some(drop.group)
                    && self.bodies[i].state == EnemyState::Waiting
            }) {
                assert!(grunt::drop_out(
                    &mut self.bodies[i],
                    rules(&self.defs[i]),
                    drop.at,
                    drop.yaw
                ));
            }
        }
        drops
    }

    /// Ticks until `done`, at most `most`; the ticks it took.
    fn until(&mut self, heroes: &[HeroView], most: u32, done: impl Fn(&Self) -> bool) -> u32 {
        for ticks in 1..=most {
            self.tick(heroes);
            if done(self) {
                return ticks;
            }
        }
        panic!("not done in {most} ticks");
    }
}

fn entity(i: usize) -> Entity {
    Entity::from_raw_u32(i as u32 + 1).unwrap()
}

#[test]
fn parked_it_waits_out_of_play_until_a_hero_comes_near_its_stop_with_its_group_waiting() {
    let mut scene = Scene::new(&[EnemyKind::Grunt]);
    // He is far from its stop: it stays parked, and its cargo waits.
    for _ in 0..120 {
        scene.tick(&[hero(60.0, 0.0)]);
    }
    assert_eq!(scene.state(), GruntState::Waiting);
    assert_eq!(scene.ship().position, HOME);
    let def = &scene.defs[0];
    assert!(scene.ship().is_gone(def) && !scene.ship().is_alive());
    let cargo = EnemyView::of(entity(1), &scene.bodies[1], &scene.defs[1]);
    assert_eq!(cargo.waiting, Some(1));
    assert!(!cargo.alive);
    // A parked dropship isn't cargo.
    assert_eq!(EnemyView::of(entity(0), scene.ship(), def).waiting, None);

    // Near it, it goes at once.
    scene.tick(&[hero(5.0, 10.0)]);
    assert_eq!(scene.state(), GruntState::Fly);

    // With nothing to bring, it stays.
    let mut empty = Scene::new(&[]);
    for _ in 0..120 {
        empty.tick(&[hero(0.0, 0.0)]);
    }
    assert_eq!(empty.state(), GruntState::Waiting);
}

#[test]
fn it_flies_in_at_its_speed_and_stops_at_its_stop_facing_along_its_route() {
    let mut scene = Scene::new(&[EnemyKind::Grunt]);
    let numbers = numbers(&scene.defs[0]);
    let near = [hero(0.0, 10.0)];
    scene.until(&near, 5, |scene| scene.state() == GruntState::Fly);
    let mut fastest: f32 = 0.0;
    let mut last = scene.ship().position;
    let ticks = scene.until(&near, 600, |scene| scene.state() == GruntState::Unload);
    // Its speed, measured tick by tick on the way.
    let mut check = Scene::new(&[EnemyKind::Grunt]);
    check.until(&near, 5, |scene| scene.state() == GruntState::Fly);
    for _ in 0..ticks {
        check.tick(&near);
        let at = check.ship().position;
        fastest = fastest.max((at - last).length() / brain::TICK);
        last = at;
    }
    let top = numbers.speed * numbers.scale_in;
    assert!(
        fastest <= top + 0.01 && fastest > top * 0.95,
        "its top speed {fastest} against {top}"
    );
    // 80 u at 24 u/s, gathering and losing speed at about 11 u/s².
    assert!((200..330).contains(&ticks), "{ticks} ticks in");
    assert!(scene.ship().position.distance(STOP) < 0.1);
    assert!(scene.ship().facing().distance(Vec3::X) < 1e-3);
    assert_eq!(scene.ship().velocity, Vec3::ZERO);
}

#[test]
fn at_its_stop_it_lets_its_group_out_on_its_timings_then_flies_back_and_parks() {
    let mut scene = Scene::new(&[EnemyKind::Grunt, EnemyKind::Grunt, EnemyKind::Beamer]);
    let numbers = numbers(&scene.defs[0]);
    let near = [hero(0.0, 12.0)];
    scene.until(&near, 600, |scene| scene.state() == GruntState::Unload);
    let mut drops = Vec::new();
    let mut ticks = 0;
    while scene.state() == GruntState::Unload {
        ticks += 1;
        assert!(ticks < 600, "still at its stop");
        for drop in scene.tick(&near) {
            drops.push((ticks, drop));
        }
    }
    let at: Vec<u32> = drops.iter().map(|(ticks, _)| *ticks).collect();
    let first = numbers.first_drop;
    let between = numbers.between_drops;
    assert_eq!(at, [first, first + between, first + 2 * between]);
    // After the last, it waits before it goes.
    assert_eq!(ticks, first + 2 * between + numbers.after_drops);
    // From its drop points in turn, facing back and to the sides.
    for ((_, drop), point) in drops.iter().zip(&numbers.drop_points) {
        // Facing +x, its right is +z.
        let expected =
            STOP + Vec3::X * point.at.ahead + Vec3::Z * point.at.across + Vec3::Y * point.at.height;
        assert!(
            drop.at.distance(expected) < 1e-3,
            "{} against {expected}",
            drop.at
        );
        let yaw = brain::wrap(-FRAC_PI_2 + point.yaw_degrees.to_radians());
        assert!((brain::wrap(drop.yaw - yaw)).abs() < 1e-4);
    }
    // All three out, it flies back the way it came, slower, and parks at home.
    assert_eq!(scene.state(), GruntState::Fly);
    assert!((1..4).all(|i| scene.bodies[i].state != EnemyState::Waiting));
    scene.until(&near, 900, |scene| scene.state() == GruntState::Waiting);
    assert_eq!(scene.ship().position, HOME);
    assert!((scene.ship().yaw - -FRAC_PI_2).abs() < 1e-6);
    // Rested, it doesn't go again while its group is out.
    for _ in 0..(numbers.rest_ticks + 60) {
        scene.tick(&near);
    }
    assert_eq!(scene.state(), GruntState::Waiting);
}

#[test]
fn the_cargo_falls_from_its_drop_point_growing_then_lands_and_goes_after_the_hero() {
    let mut scene = Scene::new(&[EnemyKind::Grunt]);
    let near = [hero(0.0, 12.0)];
    scene.until(&near, 900, |scene| {
        scene.bodies[1].state != EnemyState::Waiting
    });
    // The grunt: out at its size, 4 u/s along the way it faces and 2 up.
    let grunt = &scene.bodies[1];
    let mind = grunt.grunt.as_ref().unwrap();
    assert_eq!(mind.state, GruntState::Thrown);
    assert_eq!(mind.growth, 1.0);
    let from = grunt.position;
    let way = grunt.facing();
    let landed = scene.until(&near, 240, |scene| scene.bodies[1].on_ground);
    let grunt = &scene.bodies[1];
    let flown = (grunt.position - from).with_y(0.0);
    // 6.4 u up, falling 1.37 s at 9.8 u/s² (82 ticks) with 1% of its speed across lost a
    // frame (3.7 u).
    assert!((78..86).contains(&landed), "{landed} ticks to land");
    assert!(
        (3.4..4.0).contains(&flown.length()) && flown.normalize().dot(way) > 0.99,
        "landed {flown} away"
    );
    assert_eq!(grunt.grunt.as_ref().unwrap().state, GruntState::Land);
    scene.until(&near, 120, |scene| {
        scene.bodies[1].grunt.as_ref().unwrap().state == GruntState::Chase
    });
    // Where it landed is its home now.
    assert!(scene.bodies[1].home.distance(from.with_y(0.0) + flown) < 1e-4);

    // The beamer: out at 0.6 of its size, growing as it falls.
    let mut scene = Scene::new(&[EnemyKind::Beamer]);
    scene.until(&near, 900, |scene| {
        scene.bodies[1].state != EnemyState::Waiting
    });
    let growth = |scene: &Scene| scene.bodies[1].grunt.as_ref().unwrap().growth;
    assert!((growth(&scene) - 0.6).abs() < 1e-6);
    scene.tick(&near);
    let grown = growth(&scene);
    assert!((grown - (0.6 + 0.4 * brain::TICK)).abs() < 1e-5, "{grown}");
    scene.until(&near, 240, |scene| scene.bodies[1].on_ground);
    // Down, it is at its size and fights.
    assert_eq!(growth(&scene), 1.0);
    assert!(scene.bodies[1].is_alive());
}

#[test]
fn a_hit_plays_its_hit_and_it_flies_on() {
    let mut scene = Scene::new(&[EnemyKind::Grunt]);
    let near = [hero(0.0, 12.0)];
    scene.until(&near, 5, |scene| scene.state() == GruntState::Fly);
    for _ in 0..30 {
        scene.tick(&near);
    }
    let numbers = numbers(&scene.defs[0]);
    let def = scene.defs[0].clone();
    // A light one does nothing to it.
    brain::struck(&mut scene.bodies[0], &def, 0, 1.0, Vec3::X);
    assert_eq!(
        scene.ship().grunt.as_ref().unwrap().sequence,
        numbers.fly_sequence
    );
    brain::struck(&mut scene.bodies[0], &def, 0, 10.0, Vec3::X);
    let mind = scene.ship().grunt.as_ref().unwrap();
    assert_eq!(mind.sequence, numbers.hit_sequence);
    assert_eq!(mind.state, GruntState::Fly);
    let before = scene.ship().position;
    scene.tick(&near);
    assert!(scene.ship().position.x > before.x, "it stopped");
    // Played out, it flies on with its own.
    let ticks = rules(&def).sequences.ticks[usize::from(numbers.hit_sequence)];
    for _ in 0..ticks + 5 {
        scene.tick(&near);
    }
    let mind = scene.ship().grunt.as_ref().unwrap();
    assert_eq!(mind.sequence, numbers.fly_sequence);
}

#[test]
fn in_an_app_the_cargo_is_out_of_reach_until_its_dropship_lets_it_out() {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        SimPlugin,
        HeroPlugin,
        CombatPlugin,
        EnemyPlugin,
    ))
    .init_resource::<PlayerInputs>()
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / TICK_HZ,
    )));
    app.world_mut().spawn((
        Collider::Cuboid {
            half_extents: Vec3::new(120.0, 0.5, 120.0),
        },
        Transform::from_xyz(0.0, -0.5, 0.0),
    ));
    let profile = HeroProfile::uya();
    app.world_mut().spawn(hero_bundle(
        0,
        Vec3::new(0.0, 0.0, 12.0),
        0.0,
        -20.0,
        &profile,
    ));
    let bestiary = Bestiary::default();
    let ship = app
        .world_mut()
        .spawn(enemy_bundle(
            EnemyKind::Dropship,
            &bestiary.dropship,
            HOME,
            -FRAC_PI_2,
            vec![Vec3::new(-40.0, 6.0, 0.0), STOP],
            Some(1),
            None,
        ))
        .id();
    let cargo = app
        .world_mut()
        .spawn(enemy_bundle(
            EnemyKind::Grunt,
            &bestiary.grunt,
            STOP.with_y(0.0),
            0.0,
            Vec::new(),
            Some(1),
            None,
        ))
        .id();
    app.update(); // Starts the clock.
    app.update();
    let reachable = |app: &App, entity| app.world().get::<Hurtbox>(entity).is_some();
    let state = |app: &App, entity| app.world().get::<EnemyBody>(entity).unwrap().0.state;
    assert!(!reachable(&app, cargo));
    let mut sent = false;
    let mut ticks = 0;
    while state(&app, cargo) == EnemyState::Waiting {
        app.update();
        ticks += 1;
        assert!(ticks < 900, "never let out");
        // In flight, it can be hit.
        sent |= reachable(&app, ship);
    }
    assert!(sent);
    app.update();
    assert!(reachable(&app, cargo));
    let at = app.world().get::<Transform>(cargo).unwrap().translation;
    assert!(at.y > 1.5, "let out at {at}");
}
