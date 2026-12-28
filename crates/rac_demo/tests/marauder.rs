//! The marauder (PLAN.md P1.22; `docs/research/enemies.md`, "Class 6969"), driven through the
//! pure step on synthetic ground: noticing on its jetpack, its way in, its places and its
//! volleys there, what knocks it off, then on foot: running to a place, turning, its three
//! bolts, its body's turn from the waist, how far off its gun's way they go, its swipe,
//! losing its prey, and its death.

use bevy::prelude::*;
use rac_demo::Bestiary;
use rac_demo::EnemyKind;
use rac_demo::enemy::brain::{
    self, EnemyMotion, EnemyState, EnemyView, HeroShape, HeroView, Outcome, Surroundings,
};
use rac_demo::enemy::def::{Attack, EnemyDef, Grunt};
use rac_demo::enemy::grunt::{GruntMind, GruntMode, GruntState};
use rac_demo::enemy::marauder::{Marauder, MarauderMind};
use rac_demo::enemy::shot::ShotMotion;
use rac_hero::{BodyPlacement, Collider, ParryWorld};
use rac_sim::SimRng;

const SHAPE: HeroShape = HeroShape {
    radius: 0.45,
    bottom: 0.5,
    top: 1.05,
};
const ME: Entity = Entity::from_raw_u32(1).unwrap();

/// Three places round (0, −4), and one to fly in by.
const PLACES: [Vec3; 3] = [
    Vec3::new(-6.0, 1.0, -6.0),
    Vec3::new(6.0, 1.0, -6.0),
    Vec3::new(0.0, 1.0, 0.0),
];
const WAY_IN: Vec3 = Vec3::new(0.0, 4.0, 14.0);

struct Run {
    me: EnemyMotion,
    def: EnemyDef,
    world: ParryWorld,
    rng: SimRng,
}

impl Run {
    /// One facing −z at `home`, on its jetpack or on foot.
    fn new(home: Vec3, patrol: &[Vec3], jetpack: bool) -> Self {
        let mut def = Bestiary::default().get(EnemyKind::Marauder).clone();
        let Attack::Grunt(rules) = &mut def.attack else {
            panic!("it follows its class's rules");
        };
        let marauder = rules.marauder.as_mut().expect("a marauder");
        marauder.places = marauder.places.min(patrol.len() as u8);
        if !jetpack {
            marauder.jetpack = None;
        }
        let floor = BodyPlacement::fixed(
            Collider::Cuboid {
                half_extents: Vec3::new(200.0, 0.5, 200.0),
            },
            Vec3::NEG_Y * 0.5,
            Quat::IDENTITY,
        );
        Self {
            me: EnemyMotion::new(home, 0.0, patrol.to_vec()),
            def,
            world: ParryWorld::new(&[floor]),
            rng: SimRng::new(7, 0),
        }
    }

    fn rules(&self) -> (Grunt, Marauder) {
        let Attack::Grunt(rules) = self.def.attack else {
            panic!("it follows its class's rules");
        };
        (rules, rules.marauder.expect("a marauder"))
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

    fn own(&self) -> MarauderMind {
        self.mind().marauder.expect("a marauder's")
    }

    /// Ticks until it is in `wanted`, and what it did on the way.
    fn until(&mut self, heroes: &[HeroView], wanted: GruntState) -> (u32, Vec<Outcome>) {
        let mut done = Vec::new();
        for tick in 0..2000 {
            if self.me.grunt.is_some() && self.mind().state == wanted {
                return (tick, done);
            }
            done.push(self.tick(heroes));
        }
        panic!("never {wanted:?}, still {:?}", self.mind().state);
    }

    /// The ticks on which it fired while it stays in `state`, and its bolts.
    fn volley(&mut self, heroes: &[HeroView], state: GruntState) -> (u32, Vec<(u32, ShotMotion)>) {
        let mut bolts = Vec::new();
        for tick in 0..1000 {
            if self.mind().state != state {
                return (tick, bolts);
            }
            let shots = self.tick(heroes).shots;
            bolts.extend(shots.into_iter().map(|shot| (tick, shot)));
        }
        panic!("still {state:?}");
    }

    fn hit(&mut self, damage: f32) {
        brain::struck(&mut self.me, &self.def, 0, damage, Vec3::X * 5.0);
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

fn degrees(from: Vec3, to: Vec3) -> f32 {
    from.angle_between(to).to_degrees()
}

#[test]
fn it_hangs_bobbing_until_prey_comes_near() {
    let mut run = Run::new(Vec3::Y * 4.0, &[], true);
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for _ in 0..240 {
        run.tick(&hero_at(0.0, -20.0));
        low = low.min(run.me.position.y);
        high = high.max(run.me.position.y);
    }
    assert_eq!(run.mind().state, GruntState::Stand);
    assert!((high - 4.3).abs() < 0.01 && (low - 3.7).abs() < 0.01);
    // Two whole rounds of its bob bring it back to where it was.
    assert!((run.me.position - Vec3::Y * 4.0).length() < 1e-3);
    run.until(&hero_at(0.0, -15.0), GruntState::Fire);
}

#[test]
fn it_flies_in_and_fires_from_place_to_place() {
    let hero = hero_at(0.0, 12.0);
    let mut patrol = vec![WAY_IN];
    patrol.extend(PLACES);
    let mut run = Run::new(Vec3::new(0.0, 6.0, 24.0), &patrol, true);
    let (_, marauder) = run.rules();
    run.until(&hero, GruntState::Chase);
    let mut fastest: f32 = 0.0;
    while run.mind().state == GruntState::Chase {
        run.tick(&hero);
        fastest = fastest.max(run.me.velocity.length());
    }
    assert!(
        run.me.position.distance(WAY_IN) < 1.0,
        "{}",
        run.me.position
    );
    // 10 u at 50 u/s², braking for its end.
    assert!((20.0..25.0).contains(&fastest), "{fastest}");

    // The two far from the hero in turn, never the one before him while there is another.
    let mut been = Vec::new();
    for _ in 0..4 {
        run.until(&hero, GruntState::Fire);
        let at = run.me.position;
        let place = PLACES
            .iter()
            .position(|place| (*place - at).with_y(0.0).length() < 0.6)
            .expect("at a place");
        been.push(place);
        let (ticks, bolts) = run.volley(&hero, GruntState::Fire);
        let gun = marauder.jetpack.expect("its jetpack").gun.ticks;
        // The tick it begins on counts.
        let first = 12 + gun - 1;
        let wanted: Vec<_> = (0..4).map(|round| first + 60 * round).collect();
        let fired: Vec<_> = bolts.iter().map(|(tick, _)| *tick).collect();
        assert_eq!(fired, wanted);
        assert_eq!(ticks, 12 + 240 - 1);
        assert_eq!(run.me.position, at, "it stays still as it fires");
        run.until(&hero, GruntState::Hover);
    }
    assert!(been.windows(2).all(|two| two[0] != two[1]), "{been:?}");
    assert!(been.iter().all(|place| *place != 2), "{been:?}");
}

#[test]
fn only_enough_damage_knocks_its_jetpack_off_and_throws_it_back() {
    let hero = hero_at(0.0, -14.0);
    let mut run = Run::new(Vec3::new(0.0, 1.0, 0.0), &PLACES[2..], true);
    run.until(&hero, GruntState::Fire);
    // 36 health, its jetpack off at 27.
    run.hit(8.0);
    run.tick(&hero);
    assert_eq!(run.mind().state, GruntState::Fire);
    assert!(run.own().flies);
    run.hit(1.0);
    assert_eq!(run.mind().state, GruntState::React);
    assert!(!run.own().flies);
    // Back from its facing, whichever way the hit pushed.
    let was = run.me.position;
    run.tick(&hero);
    assert!(run.me.velocity.z > 9.0, "{}", run.me.velocity);
    run.until(&hero, GruntState::Strafe);
    assert!(run.me.on_ground);
    let thrown = run.me.position - was;
    assert!(thrown.z > 2.0 && thrown.x.abs() < 0.01, "{thrown}");
    // On foot from then on.
    run.until(&hero, GruntState::Aim);
    assert!(run.me.position.y.abs() < 0.01, "{}", run.me.position);
}

#[test]
fn a_kill_with_its_jetpack_on_throws_it_dead() {
    let mut run = Run::new(Vec3::Y * 2.0, &[], true);
    run.tick(&[]);
    run.hit(36.0);
    assert!(brain::killed(&mut run.me, &run.def));
    assert_eq!(run.me.state, EnemyState::Dead);
    assert_eq!(run.mind().sequence, 17);
    let ticks = run.def.death_ticks;
    assert!((0..=ticks).any(|_| run.tick(&[]).vanished));
}

#[test]
fn on_foot_it_runs_to_a_place_turns_and_fires_three_bolts() {
    let hero = hero_at(0.0, 12.0);
    let mut run = Run::new(Vec3::ZERO, &PLACES, false);
    let (_, marauder) = run.rules();
    run.until(&hero, GruntState::Strafe);
    let mut fastest: f32 = 0.0;
    while run.mind().state == GruntState::Strafe {
        run.tick(&hero);
        fastest = fastest.max(run.me.velocity.length());
    }
    // It ran from the hero, so it turns to him before it raises its gun.
    assert!((7.0..=9.0).contains(&fastest), "{fastest}");
    assert_eq!(run.mind().state, GruntState::Turn);
    run.until(&hero, GruntState::Aim);
    let to = (hero[0].position - run.me.position).with_y(0.0);
    assert!(degrees(run.me.facing(), to) < 12.5);

    let (raised, _) = run.until(&hero, GruntState::Aimed);
    assert_eq!(raised, marauder.raise_blend + 32 - marauder.raise_from - 1);
    let (charged, _) = run.until(&hero, GruntState::Fire);
    assert!((35..=42).contains(&charged), "{charged}");
    let (ticks, bolts) = run.volley(&hero, GruntState::Fire);
    let fired: Vec<_> = bolts.iter().map(|(tick, _)| *tick).collect();
    // The tick it begins on, and the round's last, count.
    let first = 60 - marauder.fire_from - 2;
    assert_eq!(fired, [first, first + 60, first + 120]);
    assert_eq!(ticks, first + 181);
    // Straight at the hero, by a line with its tail still at the gun.
    for (_, bolt) in &bolts {
        let at = hero[0].position + Vec3::Y * marauder.aim_height;
        assert!(degrees(bolt.velocity, at - bolt.position) < 0.5);
        assert!((bolt.velocity.length() - 45.0).abs() < 1e-3);
        assert_eq!(bolt.anchor, Some(bolt.position));
        assert_eq!(bolt.hit.damage, 22);
    }
    let from = run.own().place;
    run.until(&hero, GruntState::Strafe);
    assert_ne!(run.own().place, from);
}

#[test]
fn with_its_gun_up_it_turns_from_the_waist_no_farther_than_it_can() {
    let hero = hero_at(0.0, -12.0);
    let mut run = Run::new(Vec3::ZERO, &[], false);
    run.until(&hero, GruntState::Aimed);
    let yaw = run.me.yaw;
    // To its right, 45° round and then behind it: 60° at most.
    let shot = |run: &mut Run, hero: &[HeroView]| {
        run.until(hero, GruntState::Fire);
        run.volley(hero, GruntState::Fire)
            .1
            .pop()
            .expect("a bolt")
            .1
    };
    let hero = hero_at(12.0, -12.0);
    let bolt = shot(&mut run, &hero);
    let twist = run.own().twist.to_degrees();
    assert!((-46.0..-44.0).contains(&twist), "{twist}");
    assert_eq!(run.me.yaw, yaw, "its feet stay as they were");
    let at = hero[0].position + Vec3::Y * 0.5;
    assert!(degrees(bolt.velocity, at - bolt.position) < 0.5);

    // It can't turn to its left, so its bolt goes 30° off its gun's way at most.
    let mut run = Run::new(Vec3::ZERO, &[], false);
    run.until(&hero_at(0.0, -12.0), GruntState::Aimed);
    let hero = hero_at(-12.0, 0.0);
    let bolt = shot(&mut run, &hero);
    let twist = run.own().twist.to_degrees();
    assert!((4.5..5.5).contains(&twist), "{twist}");
    let off = degrees(run.me.facing(), bolt.velocity.with_y(0.0));
    assert!((25.0..45.0).contains(&off), "{off}");
    assert!(bolt.velocity.x < 0.0, "to its left: {}", bolt.velocity);
}

#[test]
fn close_prey_gets_its_swipe_once() {
    let hero = hero_at(0.0, -3.0);
    let mut run = Run::new(Vec3::ZERO, &[], false);
    run.until(&hero, GruntState::Swing);
    let mut hits = Vec::new();
    for tick in 0..200 {
        if run.mind().state != GruntState::Swing {
            break;
        }
        let struck = run.tick(&hero).hits;
        hits.extend(struck.into_iter().map(|hit| (tick, hit)));
    }
    let [(tick, hit)] = hits.as_slice() else {
        panic!("{hits:?}");
    };
    assert_eq!(hit.damage, 22);
    let (from, to) = run.rules().0.swing.hit_ticks;
    assert!((from + 4..=to + 4).contains(tick), "{tick}");
}

#[test]
fn a_hit_on_foot_throws_it_and_a_small_one_does_nothing() {
    let hero = hero_at(0.0, -12.0);
    let mut run = Run::new(Vec3::ZERO, &[], false);
    run.until(&hero, GruntState::Aimed);
    run.hit(7.0);
    assert_eq!(run.mind().state, GruntState::Aimed);
    run.hit(8.0);
    assert_eq!(run.mind().state, GruntState::React);
    assert_eq!(run.mind().sequence, 15);
    run.tick(&hero);
    assert!(
        run.me.velocity.x > 9.0,
        "along the push: {}",
        run.me.velocity
    );
    run.until(&hero, GruntState::Turn);
}

#[test]
fn losing_its_prey_it_stays_alert_then_calms() {
    for jetpack in [true, false] {
        let hero = hero_at(0.0, -12.0);
        let mut run = Run::new(Vec3::ZERO, &PLACES, jetpack);
        run.until(&hero, GruntState::Strafe);
        run.until(&[], GruntState::Stand);
        assert_eq!(run.mind().mode, GruntMode::Alerted);
        let calm = (0..500)
            .find(|_| {
                run.tick(&[]);
                run.mind().mode == GruntMode::Calm
            })
            .expect("it calms");
        assert!((298..=376).contains(&calm), "{calm}");
        assert_eq!(run.own().flies, jetpack);
        // Prey 20 u off is out of its calm sight, and in its alert one.
        for _ in 0..60 {
            run.tick(&hero_at(0.0, -40.0));
        }
        assert_eq!(run.mind().state, GruntState::Stand);
    }
}
