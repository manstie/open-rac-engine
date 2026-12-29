//! The arcer (PLAN.md P1.22; `docs/research/enemies.md`, "Class 7158"), driven through the
//! pure step on synthetic ground: standing, patrolling and wandering, walking up to its prey,
//! its places, its charge and its arc, losing its prey, a hit and its death.

use bevy::prelude::*;
use rac_demo::Bestiary;
use rac_demo::EnemyKind;
use rac_demo::enemy::brain::{
    self, EnemyMotion, EnemyState, EnemyView, HeroShape, HeroView, Outcome, Surroundings,
};
use rac_demo::enemy::def::{Attack, EnemyDef};
use rac_demo::enemy::grunt::{GruntMind, GruntMode, GruntState};
use rac_demo::enemy::shot::{self, ShotMotion};
use rac_hero::{BodyPlacement, Collider, ParryWorld};
use rac_sim::SimRng;

const SHAPE: HeroShape = HeroShape {
    radius: 0.45,
    bottom: 0.5,
    top: 1.05,
};
const ME: Entity = Entity::from_raw_u32(1).unwrap();

struct Run {
    me: EnemyMotion,
    def: EnemyDef,
    world: ParryWorld,
    rng: SimRng,
}

impl Run {
    /// One at the origin facing −z, the last `places` of `patrol` its places.
    fn new(patrol: &[Vec3], places: u8) -> Self {
        Self::behind(patrol, places, &[])
    }

    /// The same with walls, by their middles and half sizes.
    fn behind(patrol: &[Vec3], places: u8, walls: &[(Vec3, Vec3)]) -> Self {
        let mut def = Bestiary::default().get(EnemyKind::Arcer).clone();
        let Attack::Grunt(rules) = &mut def.attack else {
            panic!("it follows its class's rules");
        };
        rules.arcer.as_mut().expect("an arcer").places = places;
        let solid = |(middle, half_extents): (Vec3, Vec3)| {
            BodyPlacement::fixed(Collider::Cuboid { half_extents }, middle, Quat::IDENTITY)
        };
        let floor = (Vec3::NEG_Y * 0.5, Vec3::new(200.0, 0.5, 200.0));
        let bodies: Vec<_> = [floor]
            .into_iter()
            .chain(walls.iter().copied())
            .map(solid)
            .collect();
        Self {
            me: EnemyMotion::new(Vec3::ZERO, 0.0, patrol.to_vec()),
            def,
            world: ParryWorld::new(&bodies),
            rng: SimRng::new(7, 0),
        }
    }

    fn wandering(mut self) -> Self {
        let Attack::Grunt(rules) = &mut self.def.attack else {
            panic!("it follows its class's rules");
        };
        rules.arcer.as_mut().expect("an arcer").wanders = true;
        self
    }

    fn tick(&mut self, heroes: &[HeroView]) -> Outcome {
        let enemies = [EnemyView::of(ME, &self.me, &self.def)];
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

    fn mind(&self) -> &GruntMind {
        self.me.grunt.as_ref().expect("its mind")
    }

    /// Ticks until it is in `wanted`, and the arcs it sent on the way.
    fn until(&mut self, heroes: &[HeroView], wanted: GruntState) -> (u32, Vec<ShotMotion>) {
        let mut arcs = Vec::new();
        for tick in 0..2000 {
            if self.me.grunt.is_some() && self.mind().state == wanted {
                return (tick, arcs);
            }
            arcs.extend(self.tick(heroes).shots);
        }
        panic!("never {wanted:?}, still {:?}", self.mind().state);
    }
}

fn hero_at(x: f32, z: f32) -> [HeroView; 1] {
    [HeroView {
        player: 0,
        position: Vec3::new(x, 0.0, z),
        alive: true,
        ..default()
    }]
}

#[test]
fn calm_it_stands_until_prey_comes_near_then_walks_up_and_charges() {
    let mut run = Run::new(&[], 0);
    for _ in 0..120 {
        run.tick(&hero_at(0.0, -20.0));
    }
    assert_eq!(run.mind().state, GruntState::Stand);
    assert_eq!(run.me.position, Vec3::ZERO);
    let hero = hero_at(0.0, -15.0);
    let (noticed, _) = run.until(&hero, GruntState::Chase);
    assert!(noticed <= 8 + 30 + 1, "{noticed}");
    let mut fastest: f32 = 0.0;
    while run.mind().state == GruntState::Chase {
        run.tick(&hero);
        fastest = fastest.max(run.me.velocity.length());
    }
    assert!((5.9..=6.01).contains(&fastest), "{fastest}");
    assert_eq!(run.mind().state, GruntState::Aimed);
    let left = run.me.position.distance(hero[0].position);
    assert!((7.8..8.0).contains(&left), "{left}");

    // A second's charge, its blend, then its arc six ticks in.
    let (charged, arcs) = run.until(&hero, GruntState::Fire);
    assert!((59..=61).contains(&charged), "{charged}");
    assert!(arcs.is_empty());
    let (_, arcs) = run.until(&hero, GruntState::Aimed);
    assert_eq!(arcs.len(), 1);
}

#[test]
fn its_arc_runs_along_the_ground_widening_and_hurts_once() {
    let hero = hero_at(0.0, -7.0);
    let mut run = Run::new(&[], 0);
    run.until(&hero, GruntState::Fire);
    let (_, arcs) = run.until(&hero, GruntState::Aimed);
    assert_eq!(arcs.len(), 1);
    let mut arc = arcs[0];
    assert_eq!(arc.position.y, 0.75);
    assert_eq!(arc.velocity.y, 0.0);
    assert!((arc.velocity.length() - 17.0).abs() < 1e-3);
    let ends = |arc: &ShotMotion| (arc.anchor.expect("its other end"), arc.position);
    let from = arc.position;
    // Toward its prey from its muzzle, which is a little to its right.
    let way = arc.velocity.normalize();
    let to = hero[0].position - from;
    assert!(way.angle_between(to.with_y(0.0)) < 1e-3, "{way}");
    // Heroes off to its side: out of its reach at first, in it once it has widened.
    let beside = |on: f32| {
        let at = from + way * on + way.cross(Vec3::Y) * 1.2;
        hero_at(at.x, at.z)
    };
    let (near, far) = (beside(1.0), beside(14.0));
    let mut hits = Vec::new();
    for tick in 1..=200 {
        let mut heroes = near.to_vec();
        heroes.extend(far.map(|hero| HeroView { player: 1, ..hero }));
        let step = shot::step_bar(&mut arc, &heroes, &SHAPE, &[]);
        hits.extend(step.hits.into_iter().map(|hit| (tick, hit)));
        let (left, right) = ends(&arc);
        let wide = (tick as f32 * 4.0 / 60.0).min(3.0);
        assert!((left.distance(right) - wide).abs() < 1e-2, "{left} {right}");
        assert!((right - left).dot(way).abs() < 1e-2, "across its way");
        let gone = left.midpoint(right) - from;
        assert!(gone.distance(way * gone.dot(way)) < 1e-2, "{gone}");
        assert_eq!(step.over, tick == 200);
    }
    let gone = (ends(&arc).0 - from).dot(way);
    assert!((gone - 17.0 * 200.0 / 60.0).abs() < 0.05, "{gone}");
    let [(_, hit)] = hits.as_slice() else {
        panic!("{hits:?}");
    };
    assert_eq!((hit.player, hit.damage), (1, 12));
    // Straight up.
    assert_eq!(hit.knockback, Vec3::Y * 3.0);
}

#[test]
fn a_wall_between_holds_its_fire() {
    let wall = (Vec3::new(0.0, 1.0, -4.0), Vec3::new(3.0, 1.0, 0.25));
    let hero = hero_at(0.0, -7.0);
    let mut run = Run::behind(&[], 0, &[wall]);
    run.until(&hero, GruntState::Aimed);
    for _ in 0..200 {
        assert!(run.tick(&hero).shots.is_empty());
    }
    assert_eq!(run.mind().state, GruntState::Aimed);
    // He steps out from behind it.
    let (waited, _) = run.until(&hero_at(6.0, -3.0), GruntState::Fire);
    assert!(waited < 30, "{waited}");
}

#[test]
fn with_places_it_charges_from_the_one_far_from_its_prey_and_moves_on() {
    let places = [
        Vec3::new(-6.0, 0.0, -2.0),
        Vec3::new(6.0, 0.0, -2.0),
        Vec3::new(0.0, 0.0, 5.0),
    ];
    let hero = hero_at(-9.0, -9.0);
    let mut run = Run::new(&places, 3);
    let mut been = Vec::new();
    for _ in 0..4 {
        run.until(&hero, GruntState::Aimed);
        let at = run.me.position;
        been.push(places.iter().position(|place| place.distance(at) < 1.0));
        let to = hero[0].position - at;
        assert!(run.me.facing().angle_between(to).to_degrees() < 10.0);
        run.until(&hero, GruntState::Strafe);
    }
    assert!(been.iter().all(Option::is_some), "{been:?}");
    // The two far from him by turns, never the near one.
    assert_eq!(been[0], been[2]);
    assert_eq!(been[1], been[3]);
    assert_ne!(been[0], been[1]);
    assert!(!been.contains(&Some(0)), "{been:?}");
}

#[test]
fn it_walks_its_patrol_there_and_back_looking_round_at_each_end() {
    let route = [
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(4.0, 0.0, 0.0),
        Vec3::new(4.0, 0.0, 4.0),
        // Its one place.
        Vec3::new(-20.0, 0.0, 0.0),
    ];
    let mut run = Run::new(&route, 1);
    for end in [2, 0, 2] {
        run.until(&[], GruntState::Wander);
        let mut fastest: f32 = 0.0;
        while run.mind().state == GruntState::Wander {
            run.tick(&[]);
            fastest = fastest.max(run.me.velocity.length());
        }
        assert!((1.9..=2.01).contains(&fastest), "{fastest}");
        let off = run.me.position.distance(route[end]);
        assert!(off <= 0.51, "{off} from {end}");
        assert_eq!(run.mind().sequence, 1);
    }
}

#[test]
fn a_wandering_one_stays_round_home() {
    let mut run = Run::new(&[], 0).wandering();
    let (mut farthest, mut looked): (f32, u32) = (0.0, 0);
    for _ in 0..3000 {
        let was = run.me.grunt.as_ref().map(|mind| mind.state);
        run.tick(&[]);
        farthest = farthest.max(run.me.position.length());
        let looks = run.mind().state == GruntState::Stand;
        looked += u32::from(looks && was != Some(GruntState::Stand));
    }
    assert!((4.0..9.5).contains(&farthest), "{farthest}");
    // Every 400 to 530 ticks, for 192.
    assert!((4..=5).contains(&looked), "{looked}");
}

#[test]
fn losing_its_prey_it_stays_alert_then_calms() {
    let mut run = Run::new(&[], 0);
    run.until(&hero_at(0.0, -7.0), GruntState::Aimed);
    run.until(&[], GruntState::Stand);
    assert_eq!(run.mind().mode, GruntMode::Alerted);
    let mut alert = 0;
    while run.mind().mode == GruntMode::Alerted {
        run.tick(&[]);
        alert += 1;
    }
    assert!((578..=602).contains(&alert), "{alert}");
}

#[test]
fn a_small_hit_does_nothing_a_bigger_one_throws_it_and_it_fights_on() {
    let hero = hero_at(0.0, -7.0);
    let mut run = Run::new(&[], 0);
    run.until(&hero, GruntState::Aimed);
    brain::struck(&mut run.me, &run.def, 0, 2.0, Vec3::X * 5.0);
    assert_eq!(run.mind().state, GruntState::Aimed);
    brain::struck(&mut run.me, &run.def, 0, 3.0, Vec3::X * 5.0);
    assert_eq!(run.mind().state, GruntState::React);
    assert_eq!(run.mind().sequence, 14);
    run.tick(&hero);
    assert!(run.me.velocity.x > 9.0, "{}", run.me.velocity);
    run.until(&hero, GruntState::Aimed);
}

#[test]
fn killed_it_is_thrown_and_vanishes() {
    let mut run = Run::new(&[], 0);
    run.tick(&[]);
    brain::struck(&mut run.me, &run.def, 0, 15.0, Vec3::X * 5.0);
    assert!(brain::killed(&mut run.me, &run.def));
    assert_eq!(run.me.state, EnemyState::Dead);
    assert!([18, 20].contains(&run.mind().sequence));
    let ticks = run.def.death_ticks;
    assert!((0..=ticks).any(|_| run.tick(&[]).vanished));
    assert!(run.me.position.x > 1.0, "{}", run.me.position);
}
