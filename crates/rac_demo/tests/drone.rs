//! Koros's drone (PLAN.md P1.22; `docs/research/enemies.md`, "Class 5834"), driven through
//! the pure step on synthetic ground: noticing, its route and its fire on the way, its drift
//! and its fire there, whom its shots hurt, what holds its fire, a hit, and losing its prey;
//! then in an app, one of its group coming in as it dies.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use rac_combat::{CombatPlugin, Hitpoints, Hurtbox};
use rac_demo::enemy::ShotBurst;
use rac_demo::enemy::brain::{
    self, EnemyMotion, EnemyState, EnemyView, HeroShape, HeroView, Outcome, Surroundings,
};
use rac_demo::enemy::def::{Attack, EnemyDef, Grunt};
use rac_demo::enemy::drone::Drone;
use rac_demo::enemy::grunt::{GruntMode, GruntState};
use rac_demo::enemy::shot::{self, ShotEnd, ShotMotion};
use rac_demo::{Bestiary, EnemyBody, EnemyKind, EnemyPlugin, enemy_bundle};
use rac_hero::{BodyPlacement, Collider, HeroPlugin, HeroProfile, ParryWorld, hero_bundle};
use rac_input::{Action, Buttons, PlayerInput, PlayerInputs};
use rac_sim::{SimPlugin, SimRng, TICK_HZ};
use std::f32::consts::PI;
use std::time::Duration;

const SHAPE: HeroShape = HeroShape {
    radius: 0.45,
    bottom: 0.5,
    top: 1.05,
};
const ME: Entity = Entity::from_raw_u32(1).unwrap();
const OTHER: Entity = Entity::from_raw_u32(2).unwrap();
const HERO: Vec3 = Vec3::new(0.0, 0.0, -20.0);

fn ground(walls: &[(Vec3, Vec3)]) -> ParryWorld {
    let mut bodies = vec![(Vec3::new(120.0, 0.5, 120.0), Vec3::new(0.0, -0.5, 0.0))];
    bodies.extend(walls);
    let bodies: Vec<_> = bodies
        .into_iter()
        .map(|(half_extents, at)| {
            BodyPlacement::fixed(Collider::Cuboid { half_extents }, at, Quat::IDENTITY)
        })
        .collect();
    ParryWorld::new(&bodies)
}

struct Run {
    me: EnemyMotion,
    def: EnemyDef,
    world: ParryWorld,
    rng: SimRng,
}

impl Run {
    /// One facing −z at the origin.
    fn new(route: &[Vec3]) -> Self {
        Self {
            me: EnemyMotion::new(Vec3::ZERO, 0.0, route.to_vec()),
            def: Bestiary::default().get(EnemyKind::Drone).clone(),
            world: ground(&[]),
            rng: SimRng::new(7, 0),
        }
    }

    fn rules(&self) -> (Grunt, Drone) {
        let Attack::Grunt(rules) = self.def.attack else {
            panic!("it follows its class's rules");
        };
        (rules, rules.drone.expect("a drone"))
    }

    fn tick(&mut self, heroes: &[HeroView], others: &[EnemyView]) -> Outcome {
        let mut enemies = vec![EnemyView::of(ME, &self.me, &self.def)];
        enemies.extend(others);
        let around = Surroundings {
            heroes,
            hero_shape: SHAPE,
            me: ME,
            enemies: &enemies,
            gravity: 30.0,
            world: &self.world,
        };
        brain::step(&mut self.me, &self.def, &around, &mut self.rng)
    }

    fn state(&self) -> Option<GruntState> {
        self.me.grunt.as_ref().map(|mind| mind.state)
    }

    fn until(&mut self, heroes: &[HeroView], wanted: GruntState) {
        for _ in 0..1000 {
            if self.state() == Some(wanted) {
                return;
            }
            self.tick(heroes, &[]);
        }
        panic!("never {wanted:?}, still {:?}", self.state());
    }

    /// The ticks of the next `ticks` on which it fired, and its shots.
    fn fired(
        &mut self,
        heroes: &[HeroView],
        others: &[EnemyView],
        ticks: u32,
    ) -> Vec<(u32, ShotMotion)> {
        (0..ticks)
            .flat_map(|tick| {
                let shots = self.tick(heroes, others).shots;
                shots.into_iter().map(move |shot| (tick, shot))
            })
            .collect()
    }

    fn other(&self, at: Vec3) -> EnemyView {
        EnemyView::of(OTHER, &EnemyMotion::new(at, 0.0, Vec::new()), &self.def)
    }
}

fn hero_at(position: Vec3) -> [HeroView; 1] {
    [HeroView {
        player: 0,
        position,
        alive: true,
        ..default()
    }]
}

fn gaps(fired: &[(u32, ShotMotion)]) -> Vec<u32> {
    fired.windows(2).map(|two| two[1].0 - two[0].0).collect()
}

fn fly(
    mut shot: ShotMotion,
    heroes: &[HeroView],
    enemies: &[EnemyView],
    world: &ParryWorld,
) -> ShotEnd {
    (0..=shot.ticks_left)
        .find_map(|_| shot::step(&mut shot, heroes, &SHAPE, enemies, world))
        .expect("it ends")
}

#[test]
fn it_stands_until_prey_comes_within_its_sight() {
    let mut run = Run::new(&[]);
    let (rules, _) = run.rules();
    let far = hero_at(Vec3::NEG_Z * (rules.sight + 2.0));
    for _ in 0..120 {
        run.tick(&far, &[]);
    }
    assert_eq!(run.state(), Some(GruntState::Stand));
    assert_eq!(run.me.position.with_y(0.0), Vec3::ZERO);
    let near = hero_at(Vec3::NEG_Z * (rules.sight - 2.0));
    for _ in 0..20 {
        run.tick(&near, &[]);
    }
    assert_eq!(run.state(), Some(GruntState::Hover));
}

#[test]
fn on_its_route_it_goes_sideways_firing_every_fifty_ticks() {
    let end = Vec3::new(24.0, 0.0, 0.0);
    let mut run = Run::new(&[end]);
    let hero = hero_at(HERO);
    run.until(&hero, GruntState::Chase);
    let (mut fired, mut fastest, mut tick) = (Vec::new(), 0.0f32, 0);
    while run.state() == Some(GruntState::Chase) {
        let shots = run.tick(&hero, &[]).shots;
        fired.extend(shots.into_iter().map(|shot| (tick, shot)));
        fastest = fastest.max(run.me.velocity.with_y(0.0).length());
        let to_hero = (HERO - run.me.position).with_y(0.0);
        assert!(run.me.facing().angle_between(to_hero) < 0.2, "at {tick}");
        tick += 1;
        assert!(tick < 1000, "never there");
    }
    assert!((5.5..6.01).contains(&fastest), "{fastest}");
    assert!((run.me.position - end).with_y(0.0).length() < 0.6);
    assert!(fired.len() >= 4, "{}", fired.len());
    assert!(gaps(&fired).iter().all(|&gap| gap == 50), "{fired:?}");
}

#[test]
fn drifting_it_fires_after_a_second_then_every_forty_eight_ticks() {
    let mut run = Run::new(&[]);
    let (_, drone) = run.rules();
    let hero = hero_at(HERO);
    run.until(&hero, GruntState::Hover);
    let from = run.me.position;
    let (mut fired, mut fastest, mut furthest) = (Vec::new(), 0.0f32, 0.0f32);
    for tick in 0..900 {
        let shots = run.tick(&hero, &[]).shots;
        fired.extend(shots.into_iter().map(|shot| (tick, shot)));
        fastest = fastest.max(run.me.velocity.with_y(0.0).length());
        furthest = furthest.max((run.me.position - from).with_y(0.0).length());
    }
    assert!((60..=75).contains(&fired[0].0), "{}", fired[0].0);
    assert!(gaps(&fired).iter().all(|&gap| gap == 48), "{fired:?}");
    assert!((1.4..1.51).contains(&fastest), "{fastest}");
    assert!((1.0..=drone.ring.1).contains(&furthest), "{furthest}");
    let speed = fired[0].1.velocity.length();
    assert!((speed - 15.0).abs() < 1e-3, "{speed}");
}

#[test]
fn its_shots_hurt_whoever_they_meet_but_itself() {
    let mut run = Run::new(&[]);
    let hero = hero_at(HERO);
    run.until(&hero, GruntState::Hover);
    let (_, shot) = run.fired(&hero, &[], 90)[0];
    let me = EnemyView::of(ME, &run.me, &run.def);
    let end = fly(shot, &hero, &[me], &run.world);
    let ShotEnd::Hero(strike) = end else {
        panic!("{end:?}");
    };
    assert_eq!(strike.damage, 40);

    // On its line, 7.5 u out.
    let between = run.other((shot.position + shot.velocity * 0.5).with_y(0.0));
    let end = fly(shot, &hero, &[me, between], &run.world);
    let ShotEnd::Enemy(strike) = end else {
        panic!("{end:?}");
    };
    assert_eq!((strike.target, strike.damage), (OTHER, 40.0));

    // Infected, it fires at its foe, and its shots pass the heroes.
    let foe = run.other(Vec3::new(0.0, 0.0, -10.0));
    run.me.infected = 10_000;
    let fired = run.fired(&hero, &[foe], 200);
    let (_, shot) = fired.last().expect("it fires at its foe");
    assert_eq!(shot.anyone, None);
}

#[test]
fn a_wall_or_another_between_holds_its_first_shot() {
    let hero = hero_at(HERO);
    let mut run = Run::new(&[]);
    run.world = ground(&[(Vec3::new(20.0, 3.0, 0.2), Vec3::new(0.0, 3.0, -10.0))]);
    run.until(&hero, GruntState::Hover);
    assert!(run.fired(&hero, &[], 300).is_empty());
    run.world = ground(&[]);
    let first = run.fired(&hero, &[], 90)[0].0;
    assert!((60..=66).contains(&first), "{first}");

    let mut run = Run::new(&[]);
    run.until(&hero, GruntState::Hover);
    let before = run.other(Vec3::new(0.0, 0.0, -18.8));
    assert!(run.fired(&hero, &[before], 300).is_empty());
}

#[test]
fn losing_its_prey_it_stands_alert_and_looks_round() {
    let mut run = Run::new(&[]);
    let (rules, _) = run.rules();
    run.until(&hero_at(HERO), GruntState::Hover);
    let mut looked = false;
    for tick in 0..1500 {
        run.tick(&[], &[]);
        let mind = run.me.grunt.as_ref().unwrap();
        if tick > 10 {
            assert_eq!(mind.state, GruntState::Stand);
            assert_eq!(mind.mode, GruntMode::Alerted);
        }
        looked |= mind.sequence == rules.sequences.idle[0];
    }
    assert!(looked);
}

#[test]
fn a_hit_throws_it_and_it_fights_on() {
    let mut run = Run::new(&[]);
    let (rules, _) = run.rules();
    let hero = hero_at(HERO);
    run.until(&hero, GruntState::Hover);
    run.fired(&hero, &[], 100);
    brain::struck(&mut run.me, &run.def, 0, 3.0, Vec3::new(0.0, 0.0, 5.0));
    let mind = run.me.grunt.as_ref().unwrap();
    assert_eq!(
        (mind.state, mind.sequence),
        (GruntState::React, rules.sequences.hit)
    );
    run.tick(&hero, &[]);
    assert!(run.me.velocity.y > 2.0, "{}", run.me.velocity);
    run.until(&hero, GruntState::Hover);
    assert!(run.me.position.z > 1.0, "{}", run.me.position);
    assert!(!run.fired(&hero, &[], 300).is_empty());
}

#[test]
fn in_an_app_the_first_waiting_comes_in_as_one_dies() {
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
    app.world_mut()
        .spawn(hero_bundle(0, Vec3::ZERO, 0.0, -20.0, &profile));
    let def = *Bestiary::default().drone;
    let mut spawn = |z: f32, group| {
        app.world_mut()
            .spawn(enemy_bundle(
                EnemyKind::Drone,
                &def,
                Vec3::new(0.0, 0.0, z),
                PI,
                Vec::new(),
                group,
                Some(4),
            ))
            .id()
    };
    let first = spawn(-1.8, None);
    let reserves = [spawn(-60.0, Some(4)), spawn(-70.0, Some(4))];
    app.world_mut().get_mut::<Hitpoints>(first).unwrap().current = 1.0;
    app.update(); // Starts the clock.
    app.update();
    let state = |app: &App, entity| app.world().get::<EnemyBody>(entity).unwrap().0.state;
    let reachable = |app: &App, entity| app.world().get::<Hurtbox>(entity).is_some();
    for reserve in reserves {
        assert_eq!(state(&app, reserve), EnemyState::Waiting);
        assert!(!reachable(&app, reserve));
    }
    let mut buttons = Buttons::NONE;
    buttons.insert(Action::Melee);
    app.world_mut().resource_mut::<PlayerInputs>().0[0] = PlayerInput {
        held: buttons,
        pressed: buttons,
        ..default()
    };
    app.update();
    app.world_mut().resource_mut::<PlayerInputs>().0[0] = PlayerInput::default();
    let mut ticks = 0;
    while state(&app, first) != EnemyState::Dead {
        app.update();
        ticks += 1;
        assert!(ticks < 30, "never hit");
    }
    app.update();
    app.update();
    // It broke up in a burst, and one came in where it waited.
    let bursts = app
        .world_mut()
        .query::<&ShotBurst>()
        .iter(app.world())
        .count();
    assert_eq!(bursts, 1);
    assert_ne!(state(&app, reserves[0]), EnemyState::Waiting);
    assert!(reachable(&app, reserves[0]));
    assert_eq!(state(&app, reserves[1]), EnemyState::Waiting);
}
