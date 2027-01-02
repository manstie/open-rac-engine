//! The hover guard (PLAN.md P1.22; `docs/research/enemies.md`, "Class 6840"), driven through
//! the pure step on synthetic ground: its way in and its place, its volleys and its squad's
//! turns, its swipe, its pieces, going on as a torso, waking and coming up from the ground.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use rac_combat::{Afflicted, Affliction, CombatPlugin, Destroyed, Hitpoints, Hurtbox, WeaponId};
use rac_demo::enemy::brain::{
    self, EnemyMotion, EnemyState, EnemyView, HeroShape, HeroView, Outcome, Surroundings,
};
use rac_demo::enemy::def::{Attack, EnemyDef};
use rac_demo::enemy::grunt::{self, GruntMind, GruntMode, GruntState};
use rac_demo::enemy::guard::{Guard, GuardMind, Starts};
use rac_demo::{Bestiary, EnemyBody, EnemyKind, EnemyPlugin, Pickup, enemy_bundle};
use rac_hero::{BodyPlacement, Collider, HeroPlugin, HeroProfile, ParryWorld, hero_bundle};
use rac_input::PlayerInputs;
use rac_sim::{SimPlugin, SimRng, TICK_HZ};
use std::time::Duration;

const SHAPE: HeroShape = HeroShape {
    radius: 0.45,
    bottom: 0.5,
    top: 1.05,
};

struct Run {
    squad: Vec<EnemyMotion>,
    def: EnemyDef,
    world: ParryWorld,
    rng: SimRng,
}

fn entity(i: usize) -> Entity {
    Entity::from_raw_u32(i as u32 + 1).unwrap()
}

impl Run {
    /// A squad of them, each at the first of its points and with the rest its patrol, facing
    /// −z.
    fn new(points: &[&[Vec3]]) -> Self {
        Self::behind(points, &[])
    }

    /// The same with walls, by their middles and half sizes.
    fn behind(points: &[&[Vec3]], walls: &[(Vec3, Vec3)]) -> Self {
        let solid = |(middle, half_extents): (Vec3, Vec3)| {
            BodyPlacement::fixed(Collider::Cuboid { half_extents }, middle, Quat::IDENTITY)
        };
        let floor = (Vec3::NEG_Y * 0.5, Vec3::new(200.0, 0.5, 200.0));
        let bodies: Vec<_> = [floor]
            .into_iter()
            .chain(walls.iter().copied())
            .map(solid)
            .collect();
        let squad = points
            .iter()
            .map(|points| EnemyMotion::new(points[0], 0.0, points[1..].to_vec()).calling(Some(6)))
            .collect();
        Self {
            squad,
            def: Bestiary::default().get(EnemyKind::Guard).clone(),
            world: ParryWorld::new(&bodies),
            rng: SimRng::new(7, 0),
        }
    }

    /// Changes its rules.
    fn with(mut self, change: impl Fn(&mut Guard)) -> Self {
        let Attack::Grunt(rules) = &mut self.def.attack else {
            panic!("it follows its class's rules");
        };
        change(rules.guard.as_mut().expect("a guard"));
        self
    }

    /// A tick of each, and what came of it.
    fn tick(&mut self, heroes: &[HeroView]) -> Vec<Outcome> {
        let views: Vec<_> = self
            .squad
            .iter()
            .enumerate()
            .map(|(i, me)| EnemyView::of(entity(i), me, &self.def))
            .collect();
        self.squad
            .iter_mut()
            .enumerate()
            .map(|(i, me)| {
                let around = Surroundings {
                    heroes,
                    hero_shape: SHAPE,
                    me: entity(i),
                    enemies: &views,
                    gravity: 30.0,
                    world: &self.world,
                };
                brain::step(me, &self.def, &around, &mut self.rng)
            })
            .collect()
    }

    fn mind(&self) -> &GruntMind {
        self.squad[0].grunt.as_ref().expect("its mind")
    }

    fn own(&mut self) -> &mut GuardMind {
        let mind = self.squad[0].grunt.as_mut().expect("its mind");
        mind.guard.as_mut().expect("a guard's")
    }

    /// Ticks until the first is in `wanted`, and the hits it dealt on the way.
    fn until(&mut self, heroes: &[HeroView], wanted: GruntState) -> (u32, usize) {
        let mut hits = 0;
        for tick in 0..2000 {
            if self.squad[0].grunt.is_some() && self.mind().state == wanted {
                return (tick, hits);
            }
            hits += self.tick(heroes)[0].hits.len();
        }
        panic!("never {wanted:?}, still {:?}", self.mind().state);
    }

    /// Hits the first for `damage`.
    fn hit(&mut self, damage: f32) {
        brain::struck(&mut self.squad[0], &self.def, 0, damage, Vec3::X * 5.0);
    }
}

fn hero_at(x: f32, z: f32) -> [HeroView; 1] {
    [HeroView {
        player: 0,
        position: Vec3::new(x, 0.0, z),
        alive: true,
        facing: Vec3::Z,
        ..default()
    }]
}

#[test]
fn it_flies_its_way_in_facing_its_prey_then_keeps_its_place() {
    let way = [
        Vec3::ZERO,
        Vec3::new(8.0, 0.0, 0.0),
        Vec3::new(8.0, 0.0, 6.0),
    ];
    let hero = hero_at(0.0, -14.0);
    let mut run = Run::new(&[&way]);
    run.until(&hero, GruntState::Strafe);
    let (mut fastest, mut widest): (f32, f32) = (0.0, 0.0);
    while run.mind().state == GruntState::Strafe {
        run.tick(&hero);
        let me = &run.squad[0];
        fastest = fastest.max(Vec2::new(me.velocity.x, me.velocity.z).length());
        let to = (hero[0].position - me.position).normalize();
        widest = widest.max(me.facing().angle_between(to));
    }
    assert!((7.0..=7.51).contains(&fastest), "{fastest}");
    assert!(widest < 0.5, "{widest}");
    assert_eq!(run.mind().state, GruntState::Aim);
    let place = run.squad[0].position;
    assert!(place.distance(way[2]) < 1.1, "{place}");
    // Two rounds of firing later it is still about there.
    for _ in 0..1500 {
        run.tick(&hero);
    }
    let after = run.squad[0].position;
    assert!(after.distance(place) < 1.5, "{after}");
}

#[test]
fn it_fires_six_shots_by_turns_from_its_guns_then_cools_down() {
    let hero = hero_at(0.0, -12.0);
    let mut run = Run::new(&[&[Vec3::ZERO]]);
    run.until(&hero, GruntState::Fire);
    let mut shots = Vec::new();
    for tick in 0..900u32 {
        for shot in &run.tick(&hero)[0].shots {
            shots.push((tick, shot.position.x));
            assert!((shot.velocity.length() - 15.0).abs() < 1e-3);
            assert!(shot.velocity.z < -14.0, "{}", shot.velocity);
        }
    }
    let ticks: Vec<u32> = shots.iter().take(7).map(|(tick, _)| *tick).collect();
    // Frames 4 and 12 of a sequence of 20 at twice its speed, three times.
    for (gap, wanted) in ticks.windows(2).zip([8, 12, 8, 12, 8]) {
        assert_eq!(gap[1] - gap[0], wanted, "{ticks:?}");
    }
    for (i, (_, x)) in shots.iter().take(6).enumerate() {
        let right = i % 2 == 0;
        assert!(if right { *x > 1.0 } else { *x < -1.0 }, "{i}: {x}");
    }
    // Then its cool-down, 180, and to the end of its aim.
    let pause = ticks[6] - ticks[5];
    assert!((200..330).contains(&pause), "{pause}");
}

#[test]
fn one_of_a_squad_fires_at_a_time_and_each_gets_its_turn() {
    let hero = hero_at(0.0, -14.0);
    let homes: [&[Vec3]; 3] = [
        &[Vec3::new(-6.0, 0.0, 0.0)],
        &[Vec3::ZERO],
        &[Vec3::new(6.0, 0.0, 0.0)],
    ];
    let mut run = Run::new(&homes);
    let mut fired = [0; 3];
    let mut last = None;
    let mut changes = 0;
    for _ in 0..3000 {
        let firing: Vec<usize> = run
            .tick(&hero)
            .iter()
            .enumerate()
            .filter(|(_, outcome)| !outcome.shots.is_empty())
            .map(|(i, _)| i)
            .collect();
        assert!(firing.len() <= 1, "{firing:?} at once");
        for i in firing {
            fired[i] += 1;
            changes += u32::from(last != Some(i));
            last = Some(i);
        }
    }
    assert!(fired.iter().all(|&shots| shots >= 12), "{fired:?}");
    // A burst of six before another's.
    let bursts: u32 = fired.iter().sum::<u32>().div_ceil(6);
    assert_eq!(changes, bursts, "{fired:?}");
}

#[test]
fn with_one_of_its_squad_in_the_way_it_holds_its_fire() {
    // The second is right before the first's guns, and looks the other way.
    let hero = hero_at(0.0, -14.0);
    let wide = [Vec3::new(0.0, 0.0, -4.0)];
    let mut run = Run::new(&[&[Vec3::ZERO], &wide]).with(|guard| {
        // Both guns in its middle, so that the other is in the way of both.
        for (_, gun) in &mut guard.guns {
            gun.across = 0.0;
        }
    });
    let (mut behind, mut before) = (0, 0);
    for _ in 0..1500 {
        let out = run.tick(&hero);
        behind += out[0].shots.len();
        before += out[1].shots.len();
    }
    assert_eq!(behind, 0);
    assert!(before >= 12, "{before}");
}

#[test]
fn behind_something_low_it_raises_itself_to_aim_and_lowers_before_firing() {
    let hero = hero_at(0.0, -12.0);
    let wall = (Vec3::new(0.0, 0.4, -2.5), Vec3::new(4.0, 0.4, 0.3));
    let mut run = Run::behind(&[&[Vec3::ZERO]], &[wall]);
    run.until(&hero, GruntState::Aim);
    run.tick(&hero);
    assert_eq!(run.mind().sequence, 6);
    let (_, _) = run.until(&hero, GruntState::Brace);
    let (ticks, _) = run.until(&hero, GruntState::Fire);
    // Sequence 8 at ten times its speed, after its blend.
    assert!((15..=17).contains(&ticks), "{ticks}");
}

#[test]
fn prey_close_by_it_goes_for_and_swipes() {
    let hero = hero_at(0.0, -6.0);
    let mut run = Run::new(&[&[Vec3::ZERO]]);
    run.until(&hero, GruntState::Aim);
    let near = hero_at(0.0, -3.6);
    let (ticks, _) = run.until(&near, GruntState::Swing);
    assert!(ticks <= 8, "{ticks}");
    let mut dealt = Vec::new();
    while run.mind().state == GruntState::Swing {
        let ticks = run.mind().sequence_ticks;
        for hit in &run.tick(&near)[0].hits {
            dealt.push((ticks, hit.damage));
        }
    }
    assert_eq!(dealt.len(), 1, "{dealt:?}");
    let (ticks, damage) = dealt[0];
    assert_eq!(damage, 40);
    assert!((26..=31).contains(&ticks), "{ticks}");
}

#[test]
fn each_eighth_or_so_of_its_health_takes_a_piece() {
    let mut run = Run::new(&[&[Vec3::ZERO]]);
    run.tick(&[]);
    assert_eq!(run.own().shown(), 0x1EFF);
    let mut shown = vec![0x1EFF];
    for _ in 0..7 {
        // 0.1333 of 108 is 14.4.
        run.hit(14.5);
        shown.push(run.own().shown());
    }
    for pair in shown.windows(2).take(6) {
        let gone = pair[0] & !pair[1];
        assert!(
            [0x2, 0xC, 0x10, 0x20, 0x40, 0x80].contains(&gone),
            "{gone:#x}"
        );
        // Without the first, what was under it shows.
        assert_eq!(pair[1] & 0x100 != 0, pair[1] & 0x2 == 0);
    }
    assert_eq!(shown[6], 0x1F01);
    assert_eq!(shown[7], 0x1F01);
}

#[test]
fn small_hits_dont_stop_it_and_a_big_one_does() {
    let hero = hero_at(0.0, -12.0);
    let mut run = Run::new(&[&[Vec3::ZERO]]);
    run.until(&hero, GruntState::Fire);
    run.hit(30.0);
    assert_eq!(run.mind().state, GruntState::Fire);
    run.hit(33.0);
    assert_eq!(run.mind().state, GruntState::React);
    assert_eq!(run.mind().sequence, 12);
    let before = run.squad[0].position;
    let (ticks, _) = run.until(&hero, GruntState::Strafe);
    assert!((60..=66).contains(&ticks), "{ticks}");
    assert!(run.squad[0].position.distance(before) < 0.1);
}

#[test]
fn about_one_in_three_killed_goes_on_as_a_torso() {
    let torsos = (0..1000)
        .filter(|seed| {
            let mut run = Run::new(&[&[Vec3::ZERO]]);
            run.rng = SimRng::new(*seed, 0);
            run.tick(&[]);
            run.own().lives_on
        })
        .count();
    assert!((260..=360).contains(&torsos), "{torsos}");
}

#[test]
fn a_torso_drags_itself_at_its_prey_and_swipes_until_it_is_killed_again() {
    let hero = hero_at(0.0, -5.0);
    let mut run = Run::new(&[&[Vec3::ZERO]]);
    run.tick(&hero);
    run.own().lives_on = true;
    run.hit(200.0);
    let torso = brain::goes_on(&mut run.squad[0], &run.def).expect("it goes on");
    assert_eq!(torso.health, 0.1);
    assert!(run.squad[0].is_alive());
    assert_eq!(run.own().shown(), 0x701);
    run.until(&hero, GruntState::TorsoCrawl);
    let (_, hits) = run.until(&hero, GruntState::Claw);
    assert_eq!(hits, 0);
    let left = run.squad[0].position.distance(hero[0].position);
    assert!((2.6..=2.81).contains(&left), "{left}");
    let (_, hits) = run.until(&hero, GruntState::TorsoWait);
    assert_eq!(hits, 1);
    // No hit stops it, and its second death is its last.
    run.hit(5.0);
    assert_eq!(run.mind().state, GruntState::TorsoWait);
    assert_eq!(brain::goes_on(&mut run.squad[0], &run.def), None);
    assert!(brain::killed(&mut run.squad[0], &run.def));
    assert!(run.tick(&hero)[0].vanished);
}

#[test]
fn one_that_doesnt_go_on_blows_up_at_once() {
    let mut run = Run::new(&[&[Vec3::ZERO]]);
    run.tick(&[]);
    run.own().lives_on = false;
    run.hit(200.0);
    assert_eq!(brain::goes_on(&mut run.squad[0], &run.def), None);
    assert!(brain::killed(&mut run.squad[0], &run.def));
    assert_eq!(run.squad[0].state, EnemyState::Dead);
    assert!(run.tick(&[])[0].vanished);
}

#[test]
fn asleep_it_wakes_for_one_of_its_squad_and_sleeps_again() {
    let far = Vec3::new(30.0, 0.0, 0.0);
    let mut run = Run::new(&[&[Vec3::ZERO], &[far]]).with(|guard| guard.starts = Starts::Asleep);
    for _ in 0..200 {
        run.tick(&[]);
    }
    assert_eq!(run.mind().state, GruntState::Sit);
    assert_eq!(run.mind().sequence, 2);
    // 40 u from the first, and 10 from the other.
    let hero = hero_at(40.0, 0.0);
    while run.mind().state == GruntState::Sit {
        run.tick(&hero);
    }
    assert_eq!(run.mind().mode, GruntMode::Alerted);
    assert_eq!(run.mind().state, GruntState::Stand);
    let mut ticks = 0;
    while run.mind().state != GruntState::Sit {
        run.tick(&[]);
        ticks += 1;
    }
    assert!((1195..=1205).contains(&ticks), "{ticks}");
}

#[test]
fn from_under_the_ground_it_pops_up_over_its_place_and_lands() {
    let hero = hero_at(0.0, -12.0);
    let mut run = Run::new(&[&[Vec3::ZERO]]).with(|guard| guard.starts = Starts::Under);
    assert!(run.tick(&[])[0].hidden);
    for _ in 0..100 {
        run.tick(&[]);
    }
    assert!(!run.squad[0].is_alive());
    run.until(&hero, GruntState::Rise);
    let (mut lowest, mut highest): (f32, f32) = (0.0, 0.0);
    let mut air = 0;
    while run.mind().state == GruntState::Rise {
        run.tick(&hero);
        let height = run.squad[0].position.y;
        lowest = lowest.min(height);
        highest = highest.max(height);
        air += u32::from(height > 0.0);
    }
    assert!((-4.0..-3.9).contains(&lowest), "{lowest}");
    // 15t − 25t² at its highest, 0.3 s on; down again at 0.6.
    assert!((2.2..2.26).contains(&highest), "{highest}");
    assert!((34..=36).contains(&air), "{air}");
    assert_eq!(run.mind().state, GruntState::Strafe);
    assert!(run.squad[0].position.y.abs() < 1e-3);
}

#[test]
fn losing_its_prey_it_finishes_its_burst_then_stands_alert() {
    let hero = hero_at(0.0, -12.0);
    let mut run = Run::new(&[&[Vec3::ZERO]]);
    run.until(&hero, GruntState::Fire);
    let mut shots = 0;
    while run.mind().state != GruntState::Stand {
        shots += run.tick(&[])[0].shots.len();
    }
    assert_eq!(shots, 6);
    assert_eq!(run.mind().mode, GruntMode::Alerted);
}

#[test]
fn a_reserve_comes_in_alert() {
    let mut run = Run::new(&[&[Vec3::ZERO]]);
    let waiting = run.squad.remove(0).in_group(Some(6));
    run.squad.push(waiting);
    for _ in 0..100 {
        run.tick(&hero_at(0.0, -12.0));
    }
    assert_eq!(run.squad[0].state, EnemyState::Waiting);
    let Attack::Grunt(rules) = &run.def.attack else {
        panic!("it follows its class's rules");
    };
    assert!(grunt::wake(&mut run.squad[0], rules, &mut run.rng));
    assert_eq!(run.mind().mode, GruntMode::Alerted);
    run.until(&hero_at(0.0, -12.0), GruntState::Fire);
}

#[test]
fn with_places_it_goes_to_the_one_farthest_from_its_prey_each_time() {
    let points = [
        Vec3::ZERO,
        Vec3::new(-6.0, 0.0, 0.0),
        Vec3::new(6.0, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 8.0),
    ];
    let hero = hero_at(4.0, -10.0);
    let mut run = Run::new(&[&points]).with(|guard| guard.places = 3);
    let mut visited = Vec::new();
    for _ in 0..3 {
        run.until(&hero, GruntState::Strafe);
        run.until(&hero, GruntState::Aim);
        visited.push(run.squad[0].position);
        run.until(&hero, GruntState::Lower);
    }
    for (at, place) in visited.iter().zip([points[3], points[1], points[3]]) {
        assert!(at.distance(place) < 1.1, "{visited:?}");
    }
}

/// An app with a guard that goes on once killed and two waiting to come in for it.
fn app() -> (App, [Entity; 3]) {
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
        .spawn(hero_bundle(0, Vec3::Z * 90.0, 0.0, -20.0, &profile));
    let def = *Bestiary::default().guard;
    let squad = [(0.0, None), (-20.0, Some(6)), (-30.0, Some(6))].map(|(z, group)| {
        let home = Vec3::new(0.0, 0.0, z);
        let guard = enemy_bundle(
            EnemyKind::Guard,
            &def,
            home,
            0.0,
            Vec::new(),
            group,
            Some(6),
        );
        app.world_mut().spawn(guard).id()
    });
    app.update(); // Starts the clock.
    app.update();
    let mut body = app.world_mut().get_mut::<EnemyBody>(squad[0]).unwrap();
    let mind = body.0.grunt.as_mut().unwrap();
    mind.guard.as_mut().unwrap().lives_on = true;
    (app, squad)
}

/// Kills it by gun, with `affliction` if any.
fn kill(app: &mut App, target: Entity, affliction: Option<Affliction>) {
    let weapon = WeaponId(3);
    app.world_mut()
        .get_mut::<Hitpoints>(target)
        .unwrap()
        .current = 0.0;
    if let Some(affliction) = affliction {
        app.world_mut().write_message(Afflicted {
            target,
            player: 0,
            weapon,
            affliction,
        });
    }
    app.world_mut().write_message(Destroyed {
        target,
        player: 0,
        weapon: Some(weapon),
    });
    app.update();
}

#[test]
fn in_an_app_it_goes_on_as_a_torso_and_one_comes_in_for_it_once() {
    let (mut app, [first, second, third]) = app();
    let state = |app: &App, entity| app.world().get::<EnemyBody>(entity).unwrap().0.state;
    let pickups = |app: &mut App| app.world_mut().query::<&Pickup>().iter(app.world()).count();
    kill(&mut app, first, None);
    assert_ne!(state(&app, first), EnemyState::Dead);
    let left = app.world().get::<Hitpoints>(first).unwrap().current;
    assert!((left - 10.8).abs() < 1e-3, "{left}");
    // Where the torso lies, not where it hovered.
    assert!(app.world().get::<Hurtbox>(first).unwrap().height < 1.0);
    assert_eq!(pickups(&mut app), 0);
    assert_ne!(state(&app, second), EnemyState::Waiting);
    assert_eq!(state(&app, third), EnemyState::Waiting);
    for _ in 0..100 {
        app.update();
    }
    kill(&mut app, first, None);
    assert_eq!(state(&app, first), EnemyState::Dead);
    assert!(app.world().get::<Hurtbox>(first).is_none());
    assert!(pickups(&mut app) > 0);
    assert_eq!(state(&app, third), EnemyState::Waiting);
}

#[test]
fn in_an_app_a_frozen_one_doesnt_go_on() {
    let (mut app, [first, ..]) = app();
    kill(&mut app, first, Some(Affliction::Frozen));
    let body = app.world().get::<EnemyBody>(first).unwrap();
    assert_eq!(body.0.state, EnemyState::Dead);
}
