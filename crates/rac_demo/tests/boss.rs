//! Florana's boss (PLAN.md P1.22; `docs/research/enemies.md`, "Class 5835"), driven through
//! the pure step on synthetic ground: he opens with his blade, cuts twice up close, staggers
//! only so often, dodges the wrench from his second stage on, and at two thirds of his
//! health leaps to his perch and calls his wave; then in an app, his wave out of reach until
//! he does.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use rac_combat::{CombatPlugin, Hurtbox};
use rac_demo::enemy::boss::Boss;
use rac_demo::enemy::brain::{
    self, EnemyMotion, EnemyState, EnemyView, HeroAttack, HeroShape, HeroSwing, HeroView, Outcome,
    Surroundings,
};
use rac_demo::enemy::def::{Attack, EnemyDef, Grunt};
use rac_demo::enemy::grunt::{GruntMind, GruntState};
use rac_demo::{Bestiary, EnemyBody, EnemyKind, EnemyPlugin, enemy_bundle};
use rac_hero::{BodyPlacement, Collider, HeroPlugin, HeroProfile, ParryWorld, hero_bundle};
use rac_input::PlayerInputs;
use rac_sim::{SimPlugin, SimRng, TICK_HZ};
use std::time::Duration;

const SHAPE: HeroShape = HeroShape {
    radius: 0.45,
    bottom: 0.5,
    top: 1.05,
};
const ME: Entity = Entity::from_raw_u32(1).unwrap();
const MINION: Entity = Entity::from_raw_u32(2).unwrap();
const PERCH: Vec3 = Vec3::new(10.0, 0.0, 0.0);

fn boss() -> (EnemyDef, Grunt, Boss) {
    let def = *Bestiary::default().boss;
    let Attack::Grunt(rules) = def.attack else {
        panic!("he follows his class's rules");
    };
    let boss = rules.boss.expect("a boss");
    (def, rules, boss)
}

/// Him at the origin facing −z, his perch to his right, his first wave group 1.
struct Fight {
    def: EnemyDef,
    grunt: EnemyDef,
    enemy: EnemyMotion,
    /// One of his first wave, living.
    minion: bool,
    world: ParryWorld,
    rng: SimRng,
}

impl Fight {
    fn new(seed: u64) -> Self {
        let mut fight = Self {
            def: boss().0,
            grunt: *Bestiary::default().grunt,
            enemy: EnemyMotion::new(Vec3::ZERO, 0.0, vec![PERCH]).in_group(Some(1)),
            minion: false,
            world: ParryWorld::new(&[BodyPlacement::fixed(
                Collider::Cuboid {
                    half_extents: Vec3::new(120.0, 0.5, 120.0),
                },
                Vec3::new(0.0, -0.5, 0.0),
                Quat::IDENTITY,
            )]),
            rng: SimRng::new(seed, 0),
        };
        // His mind starts with his first tick.
        fight.tick(&[]);
        fight
    }

    fn tick(&mut self, heroes: &[HeroView]) -> Outcome {
        let minion = EnemyMotion::new(Vec3::new(0.0, 0.0, 40.0), 0.0, Vec::new());
        let mut others = vec![EnemyView::of(ME, &self.enemy, &self.def)];
        if self.minion {
            others.push(EnemyView::of(
                MINION,
                &minion.in_group(Some(1)),
                &self.grunt,
            ));
        }
        let around = Surroundings {
            heroes,
            hero_shape: SHAPE,
            me: ME,
            enemies: &others,
            gravity: 30.0,
            world: &self.world,
        };
        brain::step(&mut self.enemy, &self.def, &around, &mut self.rng)
    }

    fn mind(&self) -> &GruntMind {
        self.enemy.grunt.as_ref().expect("his mind")
    }

    fn state(&self) -> GruntState {
        self.mind().state
    }

    fn stage(&self) -> u8 {
        self.mind().boss.expect("a boss's").stage
    }

    /// Ticks until `done`, at most `most`.
    fn until(&mut self, heroes: &[HeroView], most: u32, done: impl Fn(&Self) -> bool) -> u32 {
        for ticks in 0..most {
            if done(self) {
                return ticks;
            }
            self.tick(heroes);
        }
        panic!("still {:?} after {most} ticks", self.state());
    }

    /// Hurt by `damage` in hits too light to stagger him.
    fn wear_down(&mut self, damage: f32) {
        for _ in 0..damage as u32 {
            brain::struck(&mut self.enemy, &self.def, 0, 1.0, Vec3::ZERO);
        }
    }

    /// Up to his second stage, back down from his perch and stalking, a hero 6 u ahead of
    /// him.
    fn in_second_stage(seed: u64) -> Self {
        let mut fight = Self::new(seed);
        let far = [hero(Vec3::new(0.0, 0.0, -15.0))];
        fight.until(&far, 60, |fight| fight.state() == GruntState::Throw);
        fight.wear_down(40.0);
        fight.until(&far, 1200, |fight| fight.state() == GruntState::Drop);
        fight.until(&far, 200, |fight| fight.state() == GruntState::Chase);
        for _ in 0..1200 {
            let ahead = fight.enemy.position + fight.enemy.facing() * 3.5;
            let near = [hero(ahead)];
            fight.tick(&near);
            if fight.state() == GruntState::Stalk {
                return fight;
            }
        }
        panic!("he never stalks");
    }
}

fn hero(position: Vec3) -> HeroView {
    HeroView {
        player: 0,
        position,
        alive: true,
        ..default()
    }
}

/// A hero `ahead` u before him, facing him, making `attack`.
fn swinging(
    fight: &Fight,
    ahead: f32,
    attack: HeroAttack,
    frame: f32,
    ticks: u32,
) -> [HeroView; 1] {
    let facing = fight.enemy.facing();
    [HeroView {
        facing: -facing,
        swing: Some(HeroSwing {
            attack,
            frame,
            ticks,
        }),
        ..hero(fight.enemy.position + facing * ahead)
    }]
}

#[test]
fn he_stands_until_he_sees_prey_then_opens_with_his_blade_and_catches_it() {
    let (_, rules, boss) = boss();
    let mut fight = Fight::new(1);
    for _ in 0..200 {
        fight.tick(&[]);
        assert_eq!(fight.state(), GruntState::Stand);
        assert_eq!(fight.mind().sequence, rules.sequences.stand);
        assert!(fight.enemy.is_alive(), "in play, though he has a group");
    }
    let heroes = [hero(Vec3::new(0.0, 0.0, -12.0))];
    fight.until(&heroes, 60, |fight| fight.state() == GruntState::Throw);
    let mut hits = Vec::new();
    let mut furthest: f32 = 0.0;
    let mut out = 0;
    while fight.state() == GruntState::Throw {
        hits.extend(fight.tick(&heroes).hits);
        if let Some(blade) = fight.mind().blade {
            out += 1;
            furthest = furthest.max(blade.position().distance(fight.enemy.position));
            let speed = Vec3::from_array(blade.velocity).length();
            assert!((speed - 35.0).abs() < 1e-2, "{speed}");
        }
        assert!(out < 460, "his blade never came back");
    }
    assert_eq!(fight.state(), GruntState::Catch);
    assert!(fight.mind().blade.is_none());
    assert!(furthest > 9.0, "it went {furthest} out");
    assert_eq!(hits.len(), 1, "once a throw: {hits:?}");
    assert_eq!(hits[0].damage, boss.throw.blade.hit.damage);
    fight.until(&heroes, 60, |fight| fight.state() == GruntState::Stalk);
    // 12 u is beyond his walk: he runs.
    fight.until(&heroes, 5, |fight| fight.state() == GruntState::Chase);
}

#[test]
fn a_wall_doesnt_stop_his_blade() {
    let mut fight = Fight::new(2);
    fight.world = ParryWorld::new(&[
        BodyPlacement::fixed(
            Collider::Cuboid {
                half_extents: Vec3::new(120.0, 0.5, 120.0),
            },
            Vec3::new(0.0, -0.5, 0.0),
            Quat::IDENTITY,
        ),
        BodyPlacement::fixed(
            Collider::Cuboid {
                half_extents: Vec3::new(20.0, 4.0, 0.3),
            },
            Vec3::new(0.0, 4.0, -6.0),
            Quat::IDENTITY,
        ),
    ]);
    let heroes = [hero(Vec3::new(0.0, 0.0, -12.0))];
    let mut hits = 0;
    for _ in 0..300 {
        hits += fight.tick(&heroes).hits.len();
        if fight.state() == GruntState::Catch {
            break;
        }
    }
    assert_eq!(hits, 1);
}

#[test]
fn up_close_he_cuts_there_and_back_for_four_each() {
    let (_, rules, boss) = boss();
    let mut fight = Fight::new(3);
    let heroes = [hero(Vec3::new(0.0, 0.0, -3.0))];
    fight.until(&heroes, 900, |fight| fight.state() == GruntState::Swing);
    let mind = fight.mind();
    assert_eq!(mind.sequence, boss.cut.sequence);
    assert!(mind.sequence_ticks >= boss.cut.from, "partway in");
    let from = fight.enemy.position;
    let mut hits = Vec::new();
    while fight.state() == GruntState::Swing {
        let ticks = fight.mind().sequence_ticks;
        hits.extend(
            fight
                .tick(&heroes)
                .hits
                .iter()
                .map(|hit| (ticks, hit.damage)),
        );
    }
    assert!(!hits.is_empty() && hits.len() <= 2, "{hits:?}");
    for (ticks, damage) in hits {
        assert_eq!(damage, rules.swing.hit.damage);
        assert!((43..=55).contains(&ticks) || (85..=99).contains(&ticks));
    }
    assert!(fight.enemy.position.distance(from) > 1.0, "he steps in");
}

#[test]
fn he_staggers_once_in_two_seconds_and_then_throws() {
    let (_, _, boss) = boss();
    let mut fight = Fight::new(4);
    let heroes = [hero(Vec3::new(0.0, 0.0, -12.0))];
    fight.until(&heroes, 60, |fight| fight.state() == GruntState::Throw);
    let strike = |fight: &mut Fight| {
        let def = fight.def.clone();
        brain::struck(&mut fight.enemy, &def, 0, 2.0, Vec3::Z);
    };
    strike(&mut fight);
    assert_eq!(fight.state(), GruntState::React);
    let since = fight.until(&heroes, 200, |fight| fight.state() != GruntState::React);
    assert_eq!(fight.state(), GruntState::Throw);
    assert!(since < boss.steady_ticks);
    // Still steady: it hurts him, no more.
    strike(&mut fight);
    assert_eq!(fight.state(), GruntState::Throw);
    assert_eq!(fight.mind().boss.unwrap().taken, 4.0);
    for _ in since..boss.steady_ticks {
        fight.tick(&heroes);
    }
    strike(&mut fight);
    assert_eq!(fight.state(), GruntState::React);
}

#[test]
fn at_two_thirds_he_leaps_to_his_perch_calls_his_wave_and_waits_for_its_end() {
    let (_, _, boss) = boss();
    let mut fight = Fight::new(5);
    let heroes = [hero(Vec3::new(0.0, 0.0, -14.0))];
    fight.until(&heroes, 60, |fight| fight.state() == GruntState::Throw);
    fight.wear_down(38.0);
    fight.tick(&heroes);
    assert_eq!((fight.stage(), fight.state()), (0, GruntState::Throw));
    fight.wear_down(2.0);
    fight.tick(&heroes);
    assert_eq!((fight.stage(), fight.state()), (1, GruntState::Retreat));
    // He runs there, and calls his first wave as he gets there.
    let mut woken = None;
    for _ in 0..600 {
        woken = woken.or(fight.tick(&heroes).wakes);
        if fight.state() == GruntState::Leap {
            break;
        }
    }
    assert_eq!(woken, Some(1));
    assert!(fight.enemy.position.distance(PERCH) < 0.2);
    fight.minion = true;
    fight.until(&heroes, 100, |fight| fight.state() == GruntState::Perch);
    let height = fight.enemy.position.y;
    assert!((height - boss.perch.height).abs() < 0.05, "up {height}");
    // He stays while his wave lives, and comes down with its end.
    for _ in 0..200 {
        fight.tick(&heroes);
        assert_eq!(fight.state(), GruntState::Perch);
        assert!((fight.enemy.position.y - height).abs() < 0.05);
    }
    fight.minion = false;
    fight.until(&heroes, 5, |fight| fight.state() == GruntState::Drop);
    fight.until(&heroes, 100, |fight| fight.state() == GruntState::Chase);
    assert!(fight.enemy.position.y.abs() < 0.05, "back down");

    // At a third, his second wave.
    fight.wear_down(40.0);
    let mut woken = None;
    for _ in 0..900 {
        woken = woken.or(fight.tick(&heroes).wakes);
    }
    assert_eq!((fight.stage(), woken), (2, Some(2)));
}

#[test]
fn he_waits_six_seconds_at_most_for_his_wave() {
    let (_, _, boss) = boss();
    let mut fight = Fight::new(6);
    let heroes = [hero(Vec3::new(0.0, 0.0, -14.0))];
    fight.minion = true;
    fight.until(&heroes, 60, |fight| fight.state() == GruntState::Throw);
    fight.wear_down(40.0);
    fight.until(&heroes, 900, |fight| fight.state() == GruntState::Perch);
    fight.until(&heroes, 200, |fight| {
        fight.mind().sequence == boss.perch.wait
    });
    let waited = fight.until(&heroes, 600, |fight| fight.state() == GruntState::Drop);
    assert!(waited.abs_diff(boss.perch.wait_ticks) <= 2, "{waited}");
}

#[test]
fn from_his_second_stage_on_he_dodges_the_wrench_by_the_swing() {
    let fresh = Fight::in_second_stage(7);
    assert_eq!(fresh.stage(), 1);
    // The swing, its frame, its ticks and how near, and which way he goes from the hero:
    // left −1, right 1.
    for (attack, frame, ticks, ahead, goes) in [
        (HeroAttack::Combo(0), 5.0, 8, 3.5, Some(1.0)),
        (HeroAttack::Combo(1), 5.0, 8, 3.5, Some(-1.0)),
        (HeroAttack::Combo(2), 5.0, 8, 3.5, Some(1.0)),
        (HeroAttack::Jump, 5.0, 15, 3.5, Some(1.0)),
        (HeroAttack::Throw, 5.0, 15, 7.0, Some(1.0)),
        // Too late in the swing, too soon in the jump, and too far off.
        (HeroAttack::Combo(1), 13.5, 20, 3.5, None),
        (HeroAttack::Jump, 1.0, 5, 3.5, None),
        (HeroAttack::Combo(0), 5.0, 8, 5.0, None),
    ] {
        let mut fight = Fight {
            def: fresh.def.clone(),
            grunt: fresh.grunt.clone(),
            enemy: fresh.enemy.clone(),
            minion: false,
            world: Fight::new(0).world,
            rng: SimRng::new(7, 0),
        };
        let heroes = swinging(&fight, ahead, attack, frame, ticks);
        fight.tick(&heroes);
        let dodged = fight.state() == GruntState::Dodge;
        assert_eq!(dodged, goes.is_some(), "{attack:?} at {frame}, {ahead} u");
        let Some(goes) = goes else { continue };
        let from = fight.enemy.position;
        let ahead = heroes[0].facing;
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        fight.until(&heroes, 60, |fight| fight.state() != GruntState::Dodge);
        let went = fight.enemy.position - from;
        assert!(went.dot(right) * goes > 1.5, "{attack:?}: {went}");
        assert!(went.dot(ahead) > 1.2, "{attack:?}: back off him, {went}");
    }
    // One looking away doesn't worry him.
    let mut fight = fresh;
    let mut heroes = swinging(&fight, 3.5, HeroAttack::Combo(0), 5.0, 8);
    heroes[0].facing = -heroes[0].facing;
    fight.tick(&heroes);
    assert_ne!(fight.state(), GruntState::Dodge);
}

#[test]
fn in_his_third_stage_he_throws_after_a_dodge_and_whenever_his_prey_is_in_range() {
    let mut fight = Fight::in_second_stage(12);
    fight.wear_down(40.0);
    let far = [hero(fight.enemy.position + fight.enemy.facing() * 12.0)];
    fight.until(&far, 1200, |fight| fight.state() == GruntState::Drop);
    fight.until(&far, 200, |fight| fight.state() == GruntState::Chase);
    // Within 13 u, running, as soon as he faces him.
    fight.until(&far, 60, |fight| fight.state() == GruntState::Throw);
    fight.until(&far, 600, |fight| fight.state() == GruntState::Stalk);
    let heroes = swinging(&fight, 3.5, HeroAttack::Combo(1), 5.0, 8);
    fight.tick(&heroes);
    assert_eq!(fight.state(), GruntState::Dodge);
    // The swing over, the blade.
    let after = [hero(heroes[0].position)];
    fight.until(&after, 60, |fight| fight.state() == GruntState::Stalk);
    fight.tick(&after);
    assert_eq!(fight.state(), GruntState::Throw);
}

#[test]
fn in_his_first_stage_he_doesnt_dodge() {
    let mut fight = Fight::new(8);
    let near = [hero(Vec3::new(0.0, 0.0, -6.0))];
    fight.until(&near, 900, |fight| fight.state() == GruntState::Stalk);
    let heroes = swinging(&fight, 3.5, HeroAttack::Combo(0), 5.0, 8);
    for _ in 0..200 {
        fight.tick(&heroes);
        assert_ne!(fight.state(), GruntState::Dodge);
    }
}

#[test]
fn with_his_prey_gone_he_goes_home() {
    let mut fight = Fight::new(9);
    let heroes = [hero(Vec3::new(0.0, 0.0, -14.0))];
    fight.until(&heroes, 900, |fight| fight.enemy.position.length() > 5.0);
    fight.until(&[], 1200, |fight| fight.state() == GruntState::Stand);
    assert!(fight.enemy.position.length() < 1.0);
}

#[test]
fn killed_he_drops_his_blade_and_comes_back_whole_at_home() {
    let mut fight = Fight::new(10);
    let heroes = [hero(Vec3::new(0.0, 0.0, -14.0))];
    fight.until(&heroes, 200, |fight| fight.mind().blade.is_some());
    let def = fight.def.clone();
    fight.wear_down(115.0);
    assert!(brain::killed(&mut fight.enemy, &def));
    fight.tick(&heroes);
    assert!(fight.mind().blade.is_none());
    let mut back = false;
    for _ in 0..def.death_ticks + def.respawn_ticks + 2 {
        back |= fight.tick(&[]).respawned;
    }
    assert!(back);
    assert_eq!((fight.stage(), fight.state()), (0, GruntState::Stand));
    assert_eq!(fight.mind().boss.unwrap().taken, 0.0);
}

#[test]
fn two_runs_from_the_same_seed_are_the_same() {
    let run = || {
        let mut fight = Fight::new(11);
        let heroes = [hero(Vec3::new(0.0, 0.0, -6.0))];
        for tick in 0..2400 {
            if tick % 40 == 0 {
                fight.wear_down(1.0);
            }
            fight.tick(&heroes);
        }
        fight.enemy
    };
    assert_eq!(run(), run());
}

#[test]
fn in_an_app_his_wave_is_out_of_reach_until_he_calls_it() {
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
    let start = Vec3::new(0.0, 0.0, 14.0);
    app.world_mut()
        .spawn(hero_bundle(0, start, 0.0, -20.0, &profile));
    let bestiary = Bestiary::default();
    let mut spawn = |kind, at: Vec3, patrol, group| {
        app.world_mut()
            .spawn(enemy_bundle(
                kind,
                bestiary.get(kind),
                at,
                0.0,
                patrol,
                Some(group),
                None,
            ))
            .id()
    };
    let boss = spawn(EnemyKind::Boss, Vec3::ZERO, vec![PERCH], 1);
    let first = spawn(
        EnemyKind::Thrower,
        Vec3::new(10.0, 0.0, -8.0),
        Vec::new(),
        1,
    );
    let second = spawn(
        EnemyKind::Stinger,
        Vec3::new(10.0, 0.0, -12.0),
        Vec::new(),
        2,
    );
    for _ in 0..60 {
        app.update();
    }
    let reachable = |app: &App, entity| app.world().get::<Hurtbox>(entity).is_some();
    let state = |app: &App, entity| app.world().get::<EnemyBody>(entity).unwrap().0.state;
    assert!(reachable(&app, boss) && !reachable(&app, first) && !reachable(&app, second));
    // Worn down past his first stage.
    let def = bestiary.boss.clone();
    let mut body = app.world_mut().get_mut::<EnemyBody>(boss).unwrap();
    for _ in 0..40 {
        brain::struck(&mut body.0, &def, 0, 1.0, Vec3::ZERO);
    }
    let mut ticks = 0;
    while state(&app, first) == EnemyState::Waiting {
        app.update();
        ticks += 1;
        assert!(ticks < 900, "never called");
    }
    app.update();
    assert!(reachable(&app, first));
    assert_eq!(state(&app, second), EnemyState::Waiting);
    assert!(!reachable(&app, second));
}
