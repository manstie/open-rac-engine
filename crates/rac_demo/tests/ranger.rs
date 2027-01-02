//! UYA's rangers (PLAN.md P1.22; `docs/research/enemies.md`, "Class 6886"), driven through
//! the pure step on synthetic ground: standing at their post; running to an enemy and
//! firing from near it, round what is in the way; firing from cover; their bolts, that
//! hurt enemies and pass the heroes; the enemies going after them as after the heroes; and,
//! in the game, out of reach of the heroes' weapons.

use bevy::prelude::*;
use rac_combat::{Affliction, Hitpoints, Hostile, Hurtbox};
use rac_demo::Bestiary;
use rac_demo::enemy::InReach;
use rac_demo::enemy::brain::{
    self, EnemyMotion, EnemyView, HeroShape, HeroView, Outcome, Surroundings,
};
use rac_demo::enemy::def::{Attack, EnemyDef, EnemyKind, Grunt};
use rac_demo::enemy::enemy_bundle;
use rac_demo::enemy::grunt::GruntState;
use rac_demo::enemy::ranger::Ranger;
use rac_demo::enemy::shot::{self, ShotEnd};
use rac_hero::{AimTarget, BodyPlacement, Collider, ParryWorld};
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

fn rules(def: &EnemyDef) -> (Grunt, Ranger) {
    let Attack::Grunt(rules) = def.attack else {
        panic!("it follows its class's rules");
    };
    (rules, rules.ranger.expect("a ranger"))
}

struct Run {
    me: EnemyMotion,
    def: EnemyDef,
    world: ParryWorld,
    rng: SimRng,
}

impl Run {
    fn new(kind: EnemyKind, world: ParryWorld) -> Self {
        Self {
            me: EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new()),
            def: Bestiary::default().get(kind).clone(),
            world,
            rng: SimRng::new(3, 0),
        }
    }

    /// A tick among the heroes and `others`.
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

    fn state(&self) -> GruntState {
        self.me.grunt.as_ref().unwrap().state
    }

    fn sequence(&self) -> u8 {
        self.me.grunt.as_ref().unwrap().sequence
    }

    fn until(&mut self, others: &[EnemyView], wanted: GruntState, most: u32) -> u32 {
        for ticks in 0..most {
            if self.me.grunt.is_some() && self.state() == wanted {
                return ticks;
            }
            self.tick(&[], others);
        }
        panic!("never {wanted:?}, still {:?}", self.state());
    }
}

/// One of `kind` standing at `at`.
fn other(kind: EnemyKind, at: Vec3) -> EnemyView {
    let motion = EnemyMotion::new(at, 0.0, Vec::new());
    EnemyView::of(OTHER, &motion, Bestiary::default().get(kind))
}

fn hero_at(position: Vec3) -> HeroView {
    HeroView {
        player: 0,
        position,
        alive: true,
        ..default()
    }
}

#[test]
fn it_stands_at_its_post_and_leaves_the_heroes_alone() {
    let mut run = Run::new(EnemyKind::Ranger, ground(&[]));
    let (rules, _) = rules(&run.def);
    let mut seen = [0; 2];
    for _ in 0..60_000 {
        let outcome = run.tick(&[hero_at(Vec3::new(0.0, 0.0, -4.0))], &[]);
        assert!(outcome.shots.is_empty() && outcome.hits.is_empty());
        assert_eq!(run.state(), GruntState::Stand);
        seen[usize::from(run.sequence() == rules.sequences.idle[0])] += 1;
    }
    assert_eq!(run.me.target, None);
    assert!(flat_length(run.me.position) < 0.1, "{}", run.me.position);
    // Mostly shifting, now and then still.
    assert!(seen[1] > 4 * seen[0] && seen[0] > 0, "{seen:?}");
}

fn flat_length(v: Vec3) -> f32 {
    Vec3::new(v.x, 0.0, v.z).length()
}

#[test]
fn it_runs_to_within_five_units_of_an_enemy_and_fires_twice_a_second() {
    let mut run = Run::new(EnemyKind::Ranger, ground(&[]));
    let (_, ranger) = rules(&run.def);
    let grunt = other(EnemyKind::Grunt, Vec3::new(0.0, 0.0, -14.0));
    run.until(&[grunt], GruntState::Chase, 20);
    assert_eq!(run.me.foe, Some(OTHER));
    let mut fastest: f32 = 0.0;
    while run.state() == GruntState::Chase {
        run.tick(&[], &[grunt]);
        fastest = fastest.max(flat_length(run.me.velocity));
        assert!(run.me.ticks < 300);
    }
    assert!((7.0..=7.6).contains(&fastest), "{fastest}");
    let off = run.me.position.distance(grunt.position);
    assert!((4.0..5.0).contains(&off), "{off}");

    let mut fired = Vec::new();
    for tick in 0..300u32 {
        for shot in run.tick(&[], &[grunt]).shots {
            assert_eq!(shot.turned, Some(ME));
            assert_eq!(shot.hit.damage, ranger.shot.hit.damage);
            fired.push(tick);
        }
        assert_eq!(run.state(), GruntState::Fire);
    }
    assert!(fired.len() > 8, "{fired:?}");
    for pair in fired.windows(2) {
        assert!((26..=29).contains(&(pair[1] - pair[0])), "{fired:?}");
    }

    // Beyond 7 u it goes after it again; not before.
    let near = other(EnemyKind::Grunt, run.me.position + Vec3::NEG_Z * 6.5);
    run.tick(&[], &[near]);
    assert_eq!(run.state(), GruntState::Fire);
    let far = other(EnemyKind::Grunt, run.me.position + Vec3::NEG_Z * 7.5);
    run.tick(&[], &[far]);
    assert_eq!(run.state(), GruntState::Chase);
}

#[test]
fn its_bolt_hurts_its_foe_and_passes_a_hero_before_it() {
    let mut run = Run::new(EnemyKind::Ranger, ground(&[]));
    let grunt = other(EnemyKind::Grunt, Vec3::new(0.0, 0.0, -4.5));
    let mut shots = Vec::new();
    for _ in 0..120 {
        shots.extend(run.tick(&[], &[grunt]).shots);
    }
    let hero = hero_at(Vec3::new(0.0, 0.0, -2.5));
    let views = [EnemyView::of(ME, &run.me, &run.def), grunt];
    let mut shot = *shots.first().expect("a bolt");
    let end = (0..200)
        .find_map(|_| shot::step(&mut shot, &[hero], &SHAPE, &views, &run.world))
        .expect("it ends");
    let ShotEnd::Enemy(strike) = end else {
        panic!("{end:?}")
    };
    assert_eq!((strike.target, strike.by, strike.damage), (OTHER, ME, 1.0));
}

#[test]
fn a_stray_bolt_does_no_damage_and_only_draws_its_target() {
    let mut run = Run::new(EnemyKind::Ranger, ground(&[]));
    let Attack::Grunt(rules) = &mut run.def.attack else {
        unreachable!()
    };
    rules.ranger.as_mut().unwrap().aimed_share = 0.0;
    let grunt = other(EnemyKind::Grunt, Vec3::new(0.0, 0.0, -4.5));
    let shots: Vec<_> = (0..200)
        .flat_map(|_| run.tick(&[], &[grunt]).shots)
        .collect();
    assert!(!shots.is_empty() && shots.iter().all(|shot| shot.hit.damage == 0));

    let def = *Bestiary::default().charger;
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let state = enemy.state;
    brain::struck_by(&mut enemy, &def, ME, 0.0, Vec3::ZERO);
    assert_eq!((enemy.foe, enemy.state), (Some(ME), state));
}

#[test]
fn its_top_turns_to_a_foe_at_its_side_and_its_legs_step_round_to_one_behind() {
    let mut run = Run::new(EnemyKind::Ranger, ground(&[]));
    let (rules, _) = rules(&run.def);
    run.until(
        &[other(EnemyKind::Grunt, Vec3::new(0.0, 0.0, -4.0))],
        GruntState::Fire,
        30,
    );
    // 45° to its right: its legs stay as they are.
    let side = other(EnemyKind::Grunt, Vec3::new(3.0, 0.0, -3.0));
    let yaw = run.me.yaw;
    for _ in 0..90 {
        run.tick(&[], &[side]);
    }
    assert_eq!(run.me.yaw, yaw);
    let top = run.me.grunt.as_ref().unwrap().top.unwrap();
    assert!((top.yaw + 45f32.to_radians()).abs() < 0.05, "{}", top.yaw);

    // Behind it: it steps round, firing nothing until it is there.
    let behind = other(EnemyKind::Grunt, Vec3::new(0.5, 0.0, 4.0));
    let mut stepped = 0;
    for _ in 0..240 {
        let outcome = run.tick(&[], &[behind]);
        if run.sequence() == rules.sequences.walk {
            stepped += 1;
            assert!(outcome.shots.is_empty());
        }
    }
    assert!((10..120).contains(&stepped), "{stepped}");
    let off = brain::wrap(run.me.yaw - std::f32::consts::PI).abs();
    assert!(off < 15f32.to_radians(), "{off}");
    assert_eq!(run.sequence(), 2);
}

#[test]
fn it_goes_round_a_wall_between_it_and_its_foe() {
    let wall = (Vec3::new(4.0, 2.0, 0.5), Vec3::new(0.0, 2.0, -7.0));
    let mut run = Run::new(EnemyKind::Ranger, ground(&[wall]));
    let grunt = other(EnemyKind::Grunt, Vec3::new(0.0, 0.0, -13.0));
    let mut widest: f32 = 0.0;
    for _ in 0..600 {
        run.tick(&[], &[grunt]);
        widest = widest.max(run.me.position.x.abs());
        if run.state() == GruntState::Fire {
            break;
        }
    }
    assert_eq!(run.state(), GruntState::Fire, "{}", run.me.position);
    assert!(widest > 4.0, "{widest}");
}

#[test]
fn losing_its_foe_it_stands_alert_then_walks_back_to_its_post() {
    let mut run = Run::new(EnemyKind::Ranger, ground(&[]));
    let grunt = other(EnemyKind::Grunt, Vec3::new(0.0, 0.0, -14.0));
    run.until(&[grunt], GruntState::Fire, 300);
    let there = run.me.position;
    run.until(&[], GruntState::Stand, 20);
    let stood = run.until(&[], GruntState::Home, 600);
    assert!((280..=490).contains(&stood), "{stood}");
    assert!(run.me.position.distance(there) < 1.0);
    let mut fastest: f32 = 0.0;
    while run.state() == GruntState::Home {
        run.tick(&[], &[]);
        fastest = fastest.max(flat_length(run.me.velocity));
        assert!(run.me.ticks < 600);
    }
    assert!((2.3..=2.6).contains(&fastest), "{fastest}");
    assert!(flat_length(run.me.position) < 1.0, "{}", run.me.position);
}

#[test]
fn from_cover_it_keeps_its_place_ducking_and_standing_up_to_fire() {
    let mut run = Run::new(EnemyKind::RangerCover, ground(&[]));
    let (_, ranger) = rules(&run.def);
    let cover = ranger.cover.expect("cover");
    let grunt = other(EnemyKind::Grunt, Vec3::new(0.0, 0.0, -12.0));
    let mut rounds = 0;
    for _ in 0..3 {
        run.until(&[grunt], GruntState::Cover, 400);
        let down = run.until(&[grunt], GruntState::Rise, 300);
        assert!(
            (cover.down_ticks.0 - 2..=cover.down_ticks.1 + 2).contains(&down),
            "{down}"
        );
        run.until(&[grunt], GruntState::Fire, 60);
        let mut up = 0;
        let mut shots = 0;
        while run.state() == GruntState::Fire {
            shots += run.tick(&[], &[grunt]).shots.len();
            up += 1;
        }
        assert!((60..=180).contains(&up), "{up}");
        assert!((2..=7).contains(&shots), "{shots}");
        rounds += 1;
    }
    assert_eq!(rounds, 3);
    assert!(flat_length(run.me.position) < 0.1, "{}", run.me.position);
}

#[test]
fn a_bigger_hit_stops_it_for_its_sequence_and_a_flinch_doesnt() {
    let mut run = Run::new(EnemyKind::Ranger, ground(&[]));
    let grunt = other(EnemyKind::Grunt, Vec3::new(0.0, 0.0, -4.0));
    run.until(&[grunt], GruntState::Fire, 30);
    brain::struck_by(&mut run.me, &run.def, OTHER, 2.0, Vec3::Z * 5.0);
    run.tick(&[], &[grunt]);
    assert_eq!(run.state(), GruntState::Fire);
    brain::struck_by(&mut run.me, &run.def, OTHER, 8.0, Vec3::Z * 5.0);
    let mut reeling = 0;
    loop {
        let outcome = run.tick(&[], &[grunt]);
        if run.state() != GruntState::React {
            break;
        }
        assert!(outcome.shots.is_empty());
        reeling += 1;
    }
    assert!((55..=70).contains(&reeling), "{reeling}");
    assert!(brain::killed(&mut run.me, &run.def));
    assert_eq!(run.state(), GruntState::Dead);
}

#[test]
fn the_enemies_go_after_a_ranger_but_after_a_hero_first() {
    let mut run = Run::new(EnemyKind::Grunt, ground(&[]));
    let ranger = other(EnemyKind::Ranger, Vec3::new(0.0, 0.0, -5.0));
    for _ in 0..200 {
        run.tick(&[], &[ranger]);
    }
    assert_eq!((run.me.foe, run.me.target), (Some(OTHER), None));
    let mut struck = Vec::new();
    for _ in 0..600 {
        struck.extend(run.tick(&[], &[ranger]).foe_hits);
    }
    assert!(
        struck.iter().any(|hit| hit.target == OTHER && hit.by == ME),
        "{struck:?}"
    );
    // A hero farther off draws it away, up to 20 u's worth.
    let hero = hero_at(run.me.position + Vec3::new(0.0, 0.0, -6.0));
    for _ in 0..10 {
        run.tick(&[hero], &[ranger]);
    }
    assert_eq!((run.me.foe, run.me.target), (None, Some(0)));
}

#[test]
fn the_demos_own_enemies_go_after_a_ranger_too() {
    let mut run = Run::new(EnemyKind::Charger, ground(&[]));
    let ranger = other(EnemyKind::Ranger, Vec3::new(0.0, 0.0, -5.0));
    let hits: Vec<_> = (0..600)
        .flat_map(|_| run.tick(&[], &[ranger]).foe_hits)
        .collect();
    assert!(hits.iter().any(|hit| hit.target == OTHER), "{hits:?}");
}

#[test]
fn rangers_and_infected_enemies_leave_each_other_alone() {
    let mut infected = other(EnemyKind::Grunt, Vec3::new(0.0, 0.0, -5.0));
    infected.infected = true;
    let mut run = Run::new(EnemyKind::Ranger, ground(&[]));
    for _ in 0..200 {
        assert!(run.tick(&[], &[infected]).shots.is_empty());
    }
    assert_eq!(run.me.foe, None);

    let mut run = Run::new(EnemyKind::Grunt, ground(&[]));
    run.tick(&[], &[]);
    brain::afflict(&mut run.me, &run.def, Affliction::Infected { ticks: 1000 });
    let ranger = other(EnemyKind::Ranger, Vec3::new(0.0, 0.0, -5.0));
    for _ in 0..200 {
        run.tick(&[], &[ranger]);
    }
    assert_eq!(run.me.foe, None);
}

#[test]
fn what_an_enemy_fires_at_a_ranger_is_meant_for_him() {
    // The heavy's and the trooper's own shots, which know nothing of foes.
    for kind in [EnemyKind::Heavy, EnemyKind::Trooper] {
        let mut run = Run::new(kind, ground(&[]));
        let ranger = other(EnemyKind::Ranger, Vec3::new(0.0, 0.0, -10.0));
        let shots: Vec<_> = (0..900)
            .flat_map(|_| run.tick(&[], &[ranger]).shots)
            .collect();
        assert!(!shots.is_empty(), "{kind:?}");
        assert!(shots.iter().all(|shot| shot.turned == Some(ME)), "{kind:?}");
    }
}

#[test]
fn the_heroes_weapons_cant_reach_one() {
    let bestiary = Bestiary::default();
    let mut world = World::new();
    let def = bestiary.get(EnemyKind::Ranger);
    assert!(def.ally);
    let entity = world
        .spawn(enemy_bundle(
            EnemyKind::Ranger,
            def,
            Vec3::ZERO,
            0.0,
            Vec::new(),
            None,
            None,
        ))
        .remove::<InReach>()
        .id();
    let ranger = world.entity(entity);
    assert!(!ranger.contains::<Hurtbox>());
    assert!(!ranger.contains::<AimTarget>());
    assert!(!ranger.contains::<Hostile>());
    // Still his to lose.
    assert_eq!(
        ranger.get::<Hitpoints>().map(|points| points.current),
        Some(def.hitpoints)
    );
}
