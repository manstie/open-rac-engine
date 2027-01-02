//! The Crash Site's trooper (PLAN.md P1.22; `docs/research/enemies.md`, "Class 5669"),
//! driven through the pure step on synthetic ground: it holds its place, aims and fires
//! bursts of five, standing or crouched; with a low wall before it, it ducks and comes up
//! to fire; it runs its route firing to the side as it goes; it swings at prey that is
//! near; a big hit throws it and it goes back; losing its prey, it stands alert, then
//! idles. Flying, it does the same through the air, but takes no cover and never swings.

use bevy::prelude::*;
use rac_demo::Bestiary;
use rac_demo::enemy::brain::{self, EnemyMotion, HeroShape, HeroView, Outcome, Surroundings};
use rac_demo::enemy::def::{Attack, EnemyDef, Grunt};
use rac_demo::enemy::grunt::{GruntMode, GruntState};
use rac_demo::enemy::shot::{self, ShotEnd, ShotMotion};
use rac_demo::enemy::trooper::{Jet, TopHold, TopMind, Trooper};
use rac_hero::{BodyPlacement, Collider, ParryWorld};
use rac_sim::SimRng;

const SHAPE: HeroShape = HeroShape {
    radius: 0.45,
    bottom: 0.5,
    top: 1.05,
};
const ME: Entity = Entity::from_raw_u32(1).unwrap();

fn block(half_extents: Vec3, centre: Vec3) -> BodyPlacement {
    BodyPlacement::fixed(Collider::Cuboid { half_extents }, centre, Quat::IDENTITY)
}

fn floor() -> BodyPlacement {
    block(Vec3::new(120.0, 0.5, 120.0), Vec3::new(0.0, -0.5, 0.0))
}

fn ground() -> ParryWorld {
    ParryWorld::new(&[floor()])
}

/// A wall 1 u high, 2 u before the origin.
fn low_wall() -> ParryWorld {
    ParryWorld::new(&[
        floor(),
        block(Vec3::new(3.0, 0.5, 0.25), Vec3::new(0.0, 0.5, -2.0)),
    ])
}

fn trooper() -> (EnemyDef, Grunt, Trooper) {
    let def = *Bestiary::default().trooper;
    let Attack::Grunt(rules) = def.attack else {
        panic!("it follows its class's rules");
    };
    (def, rules, rules.trooper.expect("a trooper"))
}

fn hero_at(position: Vec3) -> [HeroView; 1] {
    [HeroView {
        player: 0,
        position,
        alive: true,
        ..default()
    }]
}

struct Run {
    enemy: EnemyMotion,
    def: EnemyDef,
    world: ParryWorld,
    rng: SimRng,
}

impl Run {
    fn new(world: ParryWorld, seed: u64, route: Vec<Vec3>) -> Self {
        Self {
            enemy: EnemyMotion::new(Vec3::ZERO, 0.0, route),
            def: trooper().0,
            world,
            rng: SimRng::new(seed, 0),
        }
    }

    fn tick(&mut self, heroes: &[HeroView]) -> Outcome {
        let around = Surroundings {
            heroes,
            hero_shape: SHAPE,
            me: ME,
            enemies: &[],
            gravity: 30.0,
            world: &self.world,
        };
        brain::step(&mut self.enemy, &self.def, &around, &mut self.rng)
    }

    fn state(&self) -> Option<GruntState> {
        self.enemy.grunt.as_ref().map(|mind| mind.state)
    }

    fn mode(&self) -> Option<GruntMode> {
        self.enemy.grunt.as_ref().map(|mind| mind.mode)
    }

    fn sequence(&self) -> u8 {
        self.enemy.grunt.as_ref().unwrap().sequence
    }

    fn top(&self) -> TopMind {
        self.enemy.grunt.as_ref().unwrap().top.unwrap()
    }

    fn until(&mut self, heroes: &[HeroView], wanted: GruntState, most: u32) -> u32 {
        for ticks in 0..most {
            if self.state() == Some(wanted) {
                return ticks;
            }
            self.tick(heroes);
        }
        panic!("never {wanted:?}, still {:?}", self.state());
    }
}

/// A shot flown out: how it ended.
fn fly(mut shot: ShotMotion, heroes: &[HeroView], world: &ParryWorld) -> ShotEnd {
    for _ in 0..1000 {
        if let Some(end) = shot::step(&mut shot, heroes, &SHAPE, &[], world) {
            return end;
        }
    }
    panic!("it never ended");
}

#[test]
fn it_holds_its_place_and_fires_bursts_of_five_standing_or_crouched() {
    let (_, _, rules) = trooper();
    let heroes = hero_at(Vec3::new(0.0, 0.0, -12.0));
    let (mut stood, mut crouched) = (false, false);
    for seed in 0..8 {
        let mut run = Run::new(ground(), seed, Vec::new());
        run.until(&heroes, GruntState::Aimed, 200);
        let aimed = run.until(&heroes, GruntState::Fire, 200);
        assert!(
            (rules.aim_ticks..=rules.aim_ticks + 1).contains(&aimed),
            "{aimed}"
        );
        match run.sequence() {
            9 => stood = true,
            13 => crouched = true,
            other => panic!("it fires in sequence {other}"),
        }
        // Its first shot came as it entered the state; the rest 5 ticks apart.
        let mut at = Vec::new();
        let mut ticks = 0;
        while run.state() == Some(GruntState::Fire) {
            let shots = run.tick(&heroes).shots;
            ticks += 1;
            for shot in shots {
                assert!((shot.velocity.length() - rules.shot.speed).abs() < 0.01);
                assert!(matches!(fly(shot, &heroes, &run.world), ShotEnd::Hero(_)));
                at.push(ticks);
            }
            assert!(ticks < 200);
        }
        assert_eq!(at, [5, 10, 15, 20], "seed {seed}");
        assert_eq!(run.state(), Some(GruntState::Aimed));
        assert!(run.enemy.position.with_y(0.0).length() < 0.01);
    }
    assert!(stood && crouched, "stood {stood}, crouched {crouched}");
}

#[test]
fn near_prey_makes_it_crouch() {
    let heroes = hero_at(Vec3::new(0.0, 0.0, -6.0));
    for seed in 0..8 {
        let mut run = Run::new(ground(), seed, Vec::new());
        run.until(&heroes, GruntState::Fire, 400);
        assert_eq!(run.sequence(), 13);
    }
}

#[test]
fn behind_a_low_wall_it_ducks_then_stands_to_fire_over_it() {
    let (_, _, rules) = trooper();
    let heroes = hero_at(Vec3::new(0.0, 0.0, -14.0));
    let mut run = Run::new(low_wall(), 3, Vec::new());
    for _ in 0..2 {
        run.until(&heroes, GruntState::Cover, 400);
        let ducked = run.until(&heroes, GruntState::Aimed, 400);
        assert!(ducked > rules.cover_ticks, "{ducked}");
        run.until(&heroes, GruntState::Fire, 200);
        assert_eq!(run.sequence(), 9, "it fires standing");
        let shot = loop {
            if let Some(shot) = run.tick(&heroes).shots.first() {
                break *shot;
            }
        };
        let end = fly(shot, &heroes, &run.world);
        assert!(matches!(end, ShotEnd::Hero(_)), "{end:?}");
    }
}

#[test]
fn it_runs_its_route_firing_to_the_side_and_holds_its_end() {
    let (_, chase, rules) = trooper();
    let route = vec![Vec3::new(14.0, 0.0, 0.0), Vec3::new(28.0, 0.0, 0.0)];
    let mut run = Run::new(ground(), 4, route.clone());
    let heroes = hero_at(Vec3::new(12.0, 0.0, -10.0));
    run.until(&heroes, GruntState::Chase, 60);
    let mut shots = 0;
    let mut widest: f32 = 0.0;
    let mut fastest: f32 = 0.0;
    for ticks in 0.. {
        assert!(ticks < 600, "it never got there");
        let fired = run.tick(&heroes).shots;
        if run.state() != Some(GruntState::Chase) {
            break;
        }
        fastest = fastest.max(run.enemy.velocity.with_y(0.0).length());
        if !fired.is_empty() {
            shots += fired.len();
            assert_eq!(run.top().hold, TopHold::Prey);
            // Its legs still run: only its top turned.
            assert_eq!(run.sequence(), chase.sequences.run);
        }
        widest = widest.max(run.top().yaw.abs());
    }
    assert!(shots >= usize::from(rules.run_shots), "{shots}");
    assert!(widest > 0.5 && widest < 1.6, "{widest}");
    assert!((fastest - chase.chase.speed).abs() < 0.1, "{fastest}");
    let end = run.enemy.position.distance(route[1]);
    assert!(end < rules.place_within + 0.1, "{end}");
    run.until(&heroes, GruntState::Fire, 400);
    let slid = run.enemy.position.distance(route[1]);
    assert!(slid < rules.place_within + 0.3, "{slid}");
}

#[test]
fn it_holds_where_it_is_kept_from_going_on() {
    let wall = ParryWorld::new(&[
        floor(),
        block(Vec3::new(0.5, 4.0, 8.0), Vec3::new(6.0, 4.0, 0.0)),
    ]);
    let mut run = Run::new(wall, 5, vec![Vec3::new(20.0, 0.0, 0.0)]);
    let heroes = hero_at(Vec3::new(0.0, 0.0, -12.0));
    run.until(&heroes, GruntState::Fire, 900);
    assert!(run.enemy.position.x < 6.0);
}

#[test]
fn it_swings_at_near_prey_once_each_swing() {
    let (_, rules, _) = trooper();
    let mut run = Run::new(ground(), 6, Vec::new());
    let heroes = hero_at(Vec3::new(0.0, 0.0, -2.0));
    run.until(&heroes, GruntState::Swing, 300);
    let mut hits = Vec::new();
    let mut ticks = 0;
    while run.state() == Some(GruntState::Swing) {
        hits.extend(run.tick(&heroes).hits);
        ticks += 1;
        assert!(ticks < 100);
    }
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].damage, rules.swing.hit.damage);
    // Its 80 ticks at 2×, after a blend of 3.
    assert!((40..=45).contains(&ticks), "{ticks}");
}

#[test]
fn a_hit_stops_it_and_a_big_one_throws_it_and_it_runs_back_to_its_place() {
    let (_, rules, place) = trooper();
    let mut run = Run::new(ground(), 7, Vec::new());
    let heroes = hero_at(Vec3::new(0.0, 0.0, -12.0));
    let push = Vec3::new(0.0, 2.0, 8.0);
    run.until(&heroes, GruntState::Aimed, 200);
    brain::struck(&mut run.enemy, &run.def, 0, 4.0, push);
    assert_eq!(run.state(), Some(GruntState::Aimed), "a flinch");
    // Its model's own launch for a hit is none: it staggers where it stands.
    brain::struck(&mut run.enemy, &run.def, 0, 12.0, push);
    assert_eq!(run.state(), Some(GruntState::React));
    assert_eq!(run.sequence(), rules.sequences.hit);
    run.tick(&heroes);
    assert_eq!(run.top().sequence, rules.sequences.hit);
    while run.state() == Some(GruntState::React) {
        run.tick(&heroes);
    }
    assert!(run.enemy.position.length() < 0.05, "{}", run.enemy.position);
    // A bigger one's sends it sliding back along the ground.
    let big = rules.sequences.big_hit.expect("a bigger hit's");
    let launch = rules.react.big_hit_launch.expect("its launch");
    brain::struck(&mut run.enemy, &run.def, 0, 40.0, push);
    assert_eq!(run.sequence(), big);
    assert!((run.enemy.velocity.z - launch.across).abs() < 1e-3);
    let mut highest: f32 = 0.0;
    while run.state() == Some(GruntState::React) {
        run.tick(&heroes);
        highest = highest.max(run.enemy.position.y);
    }
    let thrown = run.enemy.position.z;
    assert!((place.place_within..4.0).contains(&thrown), "{thrown}");
    assert!(highest < 0.05, "{highest}");
    assert_eq!(run.state(), Some(GruntState::Chase));
    run.until(&heroes, GruntState::Fire, 600);
    assert!(run.enemy.position.with_y(0.0).length() < place.place_within + 0.3);
}

#[test]
fn losing_its_prey_it_stands_alert_then_idles_calm() {
    let (_, _, rules) = trooper();
    let mut run = Run::new(ground(), 8, Vec::new());
    let heroes = hero_at(Vec3::new(0.0, 0.0, -12.0));
    run.until(&heroes, GruntState::Aimed, 200);
    run.tick(&[]);
    assert_eq!(run.state(), Some(GruntState::Stand));
    assert_eq!(run.mode(), Some(GruntMode::Alerted));
    for _ in 0..rules.alert_ticks.1 + 2 {
        assert!(run.tick(&[]).shots.is_empty());
    }
    assert_eq!(run.mode(), Some(GruntMode::Calm));
}

#[test]
fn two_runs_from_the_same_seed_are_the_same() {
    let once = || {
        let mut run = Run::new(low_wall(), 9, vec![Vec3::new(8.0, 0.0, 3.0), Vec3::ZERO]);
        let heroes = hero_at(Vec3::new(-3.0, 0.0, -13.0));
        let mut shots = Vec::new();
        for _ in 0..1200 {
            shots.extend(run.tick(&heroes).shots);
        }
        (run.enemy, shots)
    };
    let (enemy, shots) = once();
    assert!(!shots.is_empty());
    assert_eq!((enemy, shots), once());
}

/// One that flies, from `at` along `route`.
fn flyer(at: Vec3, seed: u64, route: Vec<Vec3>) -> (Run, Grunt, Trooper, Jet) {
    let def = *Bestiary::default().trooper_flying;
    let Attack::Grunt(rules) = def.attack else {
        panic!("it follows its class's rules");
    };
    let trooper = rules.trooper.expect("a trooper");
    let run = Run {
        enemy: EnemyMotion::new(at, 0.0, route),
        def,
        world: ground(),
        rng: SimRng::new(seed, 0),
    };
    (run, rules, trooper, trooper.jet.expect("it flies"))
}

#[test]
fn flying_it_goes_to_its_place_through_the_air_firing_as_it_goes() {
    let start = Vec3::new(0.0, 5.0, 0.0);
    let end = Vec3::new(12.0, 8.0, -26.0);
    // Away from its prey first, then back past it.
    let route = vec![Vec3::new(0.0, 4.0, 20.0), end];
    let (mut run, _, trooper, jet) = flyer(start, 10, route);
    let heroes = hero_at(Vec3::new(3.0, 0.0, -13.0));
    for _ in 0..60 {
        run.tick(&[]);
        assert_eq!(run.enemy.position, start, "it hovers until it sees prey");
        assert_eq!(run.sequence(), jet.sequence);
    }
    run.until(&heroes, GruntState::Chase, 120);
    let mut fastest: f32 = 0.0;
    let mut shots = 0;
    let mut ticks = 0;
    while run.state() == Some(GruntState::Chase) {
        shots += run.tick(&heroes).shots.len();
        fastest = fastest.max(run.enemy.velocity.length());
        assert_eq!(
            run.sequence(),
            jet.sequence,
            "its legs keep to its jetpack's"
        );
        ticks += 1;
        assert!(ticks < 600);
    }
    assert!((fastest - jet.speed).abs() < 0.1, "{fastest}");
    assert!(shots >= usize::from(trooper.run_shots), "{shots}");
    assert!(run.enemy.position.distance(end) < trooper.place_within);

    // There it hovers, turned to its prey, and fires five at a time with no cover.
    let mut bursts = Vec::new();
    for t in 0..900 {
        let fired = run.tick(&heroes).shots.len();
        bursts.extend(std::iter::repeat_n(t, fired));
        assert!(run.enemy.position.distance(end) < trooper.place_within + 0.3);
        assert!(!matches!(
            run.state(),
            Some(GruntState::Cover | GruntState::Swing)
        ));
    }
    let shots = usize::from(trooper.shots);
    assert!(bursts.len() >= 2 * shots, "{bursts:?}");
    assert_eq!(bursts[shots - 1] - bursts[0], 4 * trooper.shot_every);
    // Its burst's end, state 0xF, taking aim and aiming come between two.
    assert!(bursts[shots] - bursts[shots - 1] > trooper.aim_ticks + 120);
    let to_prey = (heroes[0].position - run.enemy.position).with_y(0.0);
    assert!(run.enemy.facing().dot(to_prey.normalize()) > 0.99);
}

#[test]
fn flying_a_big_hit_drops_it_and_it_flies_back_up() {
    let start = Vec3::new(0.0, 6.0, 0.0);
    let (mut run, _, trooper, jet) = flyer(start, 11, Vec::new());
    let heroes = hero_at(Vec3::new(0.0, 0.0, -14.0));
    let push = Vec3::new(0.0, 2.0, 8.0);
    run.until(&heroes, GruntState::Aimed, 300);
    // A smaller hit leaves it hanging where it is.
    brain::struck(&mut run.enemy, &run.def, 0, 12.0, push);
    while run.state() == Some(GruntState::React) {
        run.tick(&heroes);
    }
    assert!(run.enemy.position.distance(start) < 0.05);
    brain::struck(&mut run.enemy, &run.def, 0, 40.0, push);
    let mut lowest = start.y;
    while run.state() == Some(GruntState::React) {
        run.tick(&heroes);
        lowest = lowest.min(run.enemy.position.y);
    }
    assert!(lowest < start.y - 3.0, "{lowest}");
    assert_eq!(run.state(), Some(GruntState::Chase));
    assert_eq!(run.sequence(), jet.sequence);
    run.until(&heroes, GruntState::Fire, 900);
    assert!(run.enemy.position.distance(start) < trooper.place_within + 0.3);
}

#[test]
fn flying_near_prey_it_fires_rather_than_swings() {
    let (mut run, _, _, _) = flyer(Vec3::new(0.0, 1.0, 0.0), 12, Vec::new());
    let heroes = hero_at(Vec3::new(0.0, 0.0, -2.0));
    run.until(&heroes, GruntState::Fire, 400);
}
