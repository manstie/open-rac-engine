//! Marcadia's bruiser (PLAN.md P1.22; `docs/research/enemies.md`, "Class 5861"), driven
//! through the pure step on synthetic ground: running up and aiming, its shots along the
//! ground and its volley, resting, taking turns with another, its swipe, and giving up.

use bevy::prelude::*;
use rac_demo::Bestiary;
use rac_demo::enemy::brain::{
    self, EnemyMotion, EnemyView, HeroShape, HeroView, Outcome, Surroundings,
};
use rac_demo::enemy::bruiser::Bruiser;
use rac_demo::enemy::def::{Attack, EnemyDef, EnemyKind, Grunt};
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
const OTHER: Entity = Entity::from_raw_u32(2).unwrap();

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
    fn new() -> Self {
        Self::among(&[])
    }

    fn among(walls: &[(Vec3, Vec3)]) -> Self {
        Self {
            me: EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new()),
            def: Bestiary::default().get(EnemyKind::Bruiser).clone(),
            world: ground(walls),
            rng: SimRng::new(5, 0),
        }
    }

    fn rules(&self) -> (Grunt, Bruiser) {
        let Attack::Grunt(rules) = self.def.attack else {
            panic!("it follows its class's rules");
        };
        (rules, rules.bruiser.expect("a bruiser"))
    }

    fn tick(&mut self, hero: Vec3, others: &[EnemyView]) -> Outcome {
        self.tick_with(&[hero_at(hero)], others)
    }

    fn tick_with(&mut self, heroes: &[HeroView], others: &[EnemyView]) -> Outcome {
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

    fn state(&self) -> GruntState {
        self.me.grunt.as_ref().unwrap().state
    }

    /// Ticks until it is in `wanted`, and what it fired on the way.
    fn until(
        &mut self,
        hero: Vec3,
        others: &[EnemyView],
        wanted: GruntState,
    ) -> (u32, Vec<ShotMotion>) {
        let mut shots = Vec::new();
        for ticks in 0..2000 {
            if self.me.grunt.is_some() && self.state() == wanted {
                return (ticks, shots);
            }
            shots.extend(self.tick(hero, others).shots);
        }
        panic!("never {wanted:?}, still {:?}", self.state());
    }

    /// Another of its kind at `at`, firing or not.
    fn mate(&self, at: Vec3, firing: bool) -> EnemyView {
        let motion = EnemyMotion::new(at, 0.0, Vec::new());
        EnemyView {
            volleying: Some(firing),
            ..EnemyView::of(OTHER, &motion, &self.def)
        }
    }
}

fn hero_at(position: Vec3) -> HeroView {
    HeroView {
        player: 0,
        position,
        alive: true,
        ..default()
    }
}

fn across(a: Vec3, b: Vec3) -> f32 {
    (a - b).with_y(0.0).length()
}

/// Where a shot of its comes down, or `None` once it hits the hero.
fn lands(mut shot: ShotMotion, hero: Vec3, world: &ParryWorld) -> Option<Vec3> {
    let end = (0..=shot.ticks_left)
        .find_map(|_| shot::step(&mut shot, &[hero_at(hero)], &SHAPE, &[], world))
        .expect("it ends");
    (end == ShotEnd::Wall).then_some(shot.position)
}

#[test]
fn it_runs_up_and_aims_from_fifteen_away() {
    let mut run = Run::new();
    let hero = Vec3::new(0.0, 0.0, -15.9);
    run.until(hero, &[], GruntState::Chase);
    let mut fastest: f32 = 0.0;
    while run.state() == GruntState::Chase {
        run.tick(hero, &[]);
        fastest = fastest.max(run.me.velocity.with_y(0.0).length());
    }
    assert_eq!(run.state(), GruntState::Aim);
    let off = across(run.me.position, hero);
    assert!((14.8..15.0).contains(&off), "{off}");
    assert!(fastest > 4.0 && fastest <= 6.0, "{fastest}");
}

#[test]
fn it_walks_its_shots_up_the_ground_then_fires_four_at_him() {
    let mut run = Run::new();
    let hero = Vec3::new(0.0, 0.0, -10.0);
    let (_, none) = run.until(hero, &[], GruntState::Aimed);
    assert!(none.is_empty());
    let (_, strays) = run.until(hero, &[], GruntState::Fire);
    assert_eq!(strays.len(), 4);
    let from = run.me.position;
    let reach: Vec<f32> = strays
        .iter()
        .map(|&shot| {
            assert_eq!(shot.hit.damage, 1);
            across(
                lands(shot, Vec3::new(50.0, 0.0, 0.0), &run.world).expect("the ground"),
                from,
            )
        })
        .collect();
    assert!(reach.is_sorted_by(|a, b| a + 0.5 < *b), "{reach:?}");
    assert!(reach[0] < 5.0, "{reach:?}");

    let (_, volley) = run.until(hero, &[], GruntState::Taunt);
    assert_eq!(volley.len(), 4);
    assert!(volley.iter().all(|shot| shot.hit.damage == 3));
    // The first straight at him, each after it further off, up with its gun's kick.
    assert_eq!(lands(volley[0], hero, &run.world), None);
    let off: Vec<f32> = volley
        .iter()
        .map(|shot| {
            let at = SHAPE.centre(hero) - shot.position;
            shot.velocity.angle_between(at)
        })
        .collect();
    assert!(off[0] < 1e-3, "{off:?}");
    assert!(off.is_sorted() && off[3] > 0.1, "{off:?}");
    assert!((volley[0].velocity.length() - 22.0).abs() < 1e-3);
}

#[test]
fn it_rests_then_aims_again_or_runs_after_him() {
    for (back, next) in [(-12.0, GruntState::Aim), (-25.0, GruntState::Chase)] {
        let mut run = Run::new();
        run.until(Vec3::new(0.0, 0.0, -12.0), &[], GruntState::Taunt);
        let hero = Vec3::new(0.0, 0.0, back);
        let mut ticks = 0;
        while run.state() == GruntState::Taunt {
            let outcome = run.tick(hero, &[]);
            assert!(outcome.shots.is_empty());
            ticks += 1;
        }
        assert_eq!(run.state(), next);
        // 100 ticks of its sequence at 0.9 to 1.5 times its speed, and the blend.
        assert!((70..=125).contains(&ticks), "{ticks}");
    }
}

#[test]
fn it_waits_while_another_near_it_fires() {
    let mut run = Run::new();
    let hero = Vec3::new(0.0, 0.0, -10.0);
    let firing = run.mate(Vec3::new(8.0, 0.0, 0.0), true);
    run.until(hero, &[firing], GruntState::Aimed);
    for _ in 0..400 {
        let outcome = run.tick(hero, &[firing]);
        assert!(outcome.shots.is_empty());
        assert_eq!(run.state(), GruntState::Aimed);
    }
    // Its turn once the other is done.
    let done = run.mate(Vec3::new(8.0, 0.0, 0.0), false);
    let (ticks, _) = run.until(hero, &[done], GruntState::Fire);
    assert!(ticks <= 60, "{ticks}");

    // With one near that isn't firing it only waits a second first; with none near, not at
    // all.
    let waits = |mate: EnemyView| {
        let mut run = Run::new();
        run.until(hero, &[mate], GruntState::Aimed);
        run.until(hero, &[mate], GruntState::Fire).0
    };
    let near = waits(done);
    let far = waits(run.mate(Vec3::new(40.0, 0.0, 0.0), true));
    assert!((60..=130).contains(&near), "{near}");
    assert!(far < 50, "{far}");
}

#[test]
fn waiting_it_swipes_at_what_comes_close() {
    let mut run = Run::new();
    let (rules, _) = run.rules();
    let firing = run.mate(Vec3::new(8.0, 0.0, 0.0), true);
    let hero = Vec3::new(0.0, 0.0, -2.0);
    run.until(hero, &[firing], GruntState::Swing);
    let mut hits = Vec::new();
    while run.state() == GruntState::Swing {
        hits.extend(run.tick(hero, &[firing]).hits);
    }
    assert_eq!(hits.len(), 1, "once");
    assert_eq!(hits[0].damage, rules.swing.hit.damage);
    assert_eq!(run.state(), GruntState::Aim);
}

#[test]
fn alone_it_fires_at_what_is_close_rather_than_swipe() {
    let mut run = Run::new();
    let hero = Vec3::new(0.0, 0.0, -2.0);
    run.until(hero, &[], GruntState::Aimed);
    while run.state() == GruntState::Aimed {
        run.tick(hero, &[]);
    }
    assert_eq!(run.state(), GruntState::Fire);
}

#[test]
fn it_does_not_fire_through_a_wall_at_its_gun() {
    // A wall between it and its muzzle, too thin to stop its run up as it stands off.
    let wall = (Vec3::new(3.0, 2.0, 0.05), Vec3::new(0.0, 2.0, -1.5));
    let mut run = Run::among(&[wall]);
    let hero = Vec3::new(0.0, 0.0, -10.0);
    run.until(hero, &[], GruntState::Fire);
    let (_, volley) = run.until(hero, &[], GruntState::Taunt);
    assert!(volley.is_empty(), "{}", volley.len());
}

#[test]
fn losing_him_it_wanders_alert_and_a_big_hit_throws_it() {
    let mut run = Run::new();
    let hero = Vec3::new(0.0, 0.0, -10.0);
    run.until(hero, &[], GruntState::Fire);
    for _ in 0..9 {
        run.tick_with(&[], &[]);
    }
    let mind = run.me.grunt.as_ref().unwrap();
    assert_eq!(mind.state, GruntState::Wander);
    assert_eq!(mind.mode, GruntMode::Alerted);
    assert!((560..=600).contains(&mind.alert), "{}", mind.alert);

    let (rules, _) = run.rules();
    for (damage, sequence) in [(2.0, rules.sequences.hit), (6.0, 17)] {
        brain::struck(&mut run.me, &run.def, 0, damage, Vec3::new(0.0, 0.0, 5.0));
        let mind = run.me.grunt.as_ref().unwrap();
        assert_eq!((mind.state, mind.sequence), (GruntState::React, sequence));
        assert!(run.me.velocity.y > 5.0);
        run.until(hero, &[], GruntState::Chase);
    }
}
