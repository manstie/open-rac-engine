//! UYA's class 5821, Veldin's grunt (PLAN.md P1.22; `docs/research/enemies.md`), driven
//! through the pure step on synthetic ground: its wander, its notice and chase at the
//! game's speeds, the swing's timing, the hop back, a hit's grade and the death's flight.

use bevy::prelude::*;
use rac_demo::Bestiary;
use rac_demo::enemy::brain::{self, EnemyMotion, EnemyState, HeroShape, HeroView, Surroundings};
use rac_demo::enemy::def::{Attack, EnemyDef, Grunt};
use rac_demo::enemy::grunt::{GruntMode, GruntState};
use rac_hero::{BodyPlacement, Collider, ParryWorld};
use rac_sim::SimRng;

const SHAPE: HeroShape = HeroShape {
    radius: 0.45,
    bottom: 0.5,
    top: 1.05,
};
const ME: Entity = Entity::from_raw_u32(1).unwrap();

fn open() -> ParryWorld {
    ParryWorld::new(&[BodyPlacement::fixed(
        Collider::Cuboid {
            half_extents: Vec3::new(80.0, 0.5, 80.0),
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

fn grunt() -> (EnemyDef, Grunt) {
    let def = *Bestiary::default().grunt;
    let Attack::Grunt(rules) = def.attack else {
        panic!("the grunt follows its class's rules");
    };
    (def, rules)
}

fn tick(
    enemy: &mut EnemyMotion,
    def: &EnemyDef,
    heroes: &[HeroView],
    world: &ParryWorld,
    rng: &mut SimRng,
) -> brain::Outcome {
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

fn state(enemy: &EnemyMotion) -> GruntState {
    enemy.grunt.as_ref().unwrap().state
}

#[test]
fn alone_it_wanders_near_home_at_a_walk_then_stands_in_an_idle() {
    let (def, rules) = grunt();
    let world = open();
    let mut rng = SimRng::default();
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let mut fastest: f32 = 0.0;
    let mut stood = None;
    for t in 0..700 {
        let before = enemy.position;
        tick(&mut enemy, &def, &[], &world, &mut rng);
        fastest = fastest.max(before.distance(enemy.position) * 60.0);
        assert!(enemy.position.length() < rules.wander.far + 1.0, "{t}");
        if state(&enemy) == GruntState::Stand {
            stood = Some(t);
            break;
        }
    }
    let stood = stood.expect("it stands after its wander");
    assert!((300..=531).contains(&stood), "{stood}");
    assert!(fastest <= rules.wander.walker.speed + 0.01, "{fastest}");
    assert!(fastest > 1.0, "{fastest}");
    let mind = enemy.grunt.as_ref().unwrap();
    assert!(rules.sequences.idle.contains(&mind.sequence));
    assert_eq!(enemy.state, EnemyState::Idle);
}

#[test]
fn calm_it_sees_only_within_its_calm_sight_of_home_and_waits_before_chasing() {
    let (def, rules) = grunt();
    let world = open();
    let mut rng = SimRng::default();
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let far = [hero(0.0, -(rules.calm_sight + 2.0))];
    for _ in 0..200 {
        tick(&mut enemy, &def, &far, &world, &mut rng);
        assert_eq!(enemy.grunt.as_ref().unwrap().mode, GruntMode::Calm);
    }
    let near = [hero(0.0, -10.0)];
    let mut chased = None;
    for t in 0..80 {
        tick(&mut enemy, &def, &near, &world, &mut rng);
        if state(&enemy) == GruntState::Chase {
            chased = Some(t);
            break;
        }
    }
    // A search every 8 ticks, then 0–40 ticks of noticing.
    let chased = chased.expect("it chases");
    assert!(chased <= 8 + 41, "{chased}");
    assert_eq!(enemy.state, EnemyState::Aggro);
    assert_eq!(enemy.target, Some(0));
}

#[test]
fn it_runs_at_the_game_speed_swings_once_on_its_frames_and_hops_back() {
    let (def, rules) = grunt();
    let world = open();
    let mut rng = SimRng::default();
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let heroes = [hero(0.0, -12.0)];
    let mut fastest: f32 = 0.0;
    let mut swung = None;
    for t in 0..600 {
        let before = enemy.position;
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
        fastest = fastest.max(before.distance(enemy.position) * 60.0);
        if state(&enemy) == GruntState::Swing {
            swung = Some(t);
            break;
        }
    }
    swung.expect("it reaches the hero and swings");
    assert!(fastest <= rules.chase.speed + 0.01, "{fastest}");
    assert!(fastest > 3.5, "{fastest}");
    assert!(
        enemy.position.distance(heroes[0].position) < rules.swing.range + 0.05,
        "{}",
        enemy.position
    );

    // The swing's blend, then its hit through ticks 12 to 20 of its sequence.
    let mut hits = Vec::new();
    let mut t = 1;
    while state(&enemy) == GruntState::Swing {
        let outcome = tick(&mut enemy, &def, &heroes, &world, &mut rng);
        if !outcome.hits.is_empty() {
            hits.push(t);
        }
        t += 1;
        assert!(t < 200);
    }
    assert_eq!(hits.len(), 1, "{hits:?}");
    let blend = 10;
    assert!(
        (blend + rules.swing.hit_ticks.0..=blend + rules.swing.hit_ticks.1 + 1).contains(&hits[0]),
        "{hits:?}"
    );
    assert_eq!(state(&enemy), GruntState::Hop);

    // It hops back, away from the hero, and off the ground.
    let start = enemy.position.distance(heroes[0].position);
    let mut highest: f32 = 0.0;
    while state(&enemy) == GruntState::Hop {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
        highest = highest.max(enemy.position.y);
    }
    let gone = enemy.position.distance(heroes[0].position) - start;
    assert!(gone > 1.0, "{gone}");
    assert!((0.5..1.2).contains(&highest), "{highest}");
    assert!(matches!(
        state(&enemy),
        GruntState::Chase | GruntState::Taunt
    ));
}

#[test]
fn a_kill_throws_it_away_from_the_push_in_a_death_sequence_and_it_comes_back() {
    let (def, rules) = grunt();
    let world = open();
    let mut rng = SimRng::default();
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    tick(&mut enemy, &def, &[], &world, &mut rng);
    brain::struck(&mut enemy, &def, 0, 1.0, Vec3::new(4.0, 0.0, 0.0));
    assert!(brain::killed(&mut enemy, &def));
    let mind = enemy.grunt.as_ref().unwrap();
    assert!(rules.sequences.die.contains(&mind.sequence));
    assert_eq!(
        (mind.state, enemy.state),
        (GruntState::Dead, EnemyState::Dead)
    );
    // Each death's sequence carries its own launch.
    let (first, second) = rules.react.die_launches.expect("its model's");
    let launch = if mind.sequence == rules.sequences.die[0] {
        first
    } else {
        second
    };
    assert!((enemy.velocity.x - launch.across).abs() < 1e-4);
    assert!((enemy.velocity.y - launch.up).abs() < 1e-4);
    let mut vanished = false;
    let mut respawned = false;
    for _ in 0..def.death_ticks + def.respawn_ticks + 2 {
        let outcome = tick(&mut enemy, &def, &[], &world, &mut rng);
        vanished |= outcome.vanished;
        if outcome.respawned {
            respawned = true;
            break;
        }
        if !vanished {
            assert!(enemy.position.x > 0.0);
        }
    }
    assert!(vanished && respawned);
    assert_eq!(enemy.position, Vec3::ZERO);
    assert!(enemy.grunt.is_none(), "set up again on its next tick");
}

#[test]
fn a_hit_below_a_kill_throws_it_by_its_models_launch_and_it_brakes_as_it_lands() {
    let def = *Bestiary::default().gunner;
    let Attack::Grunt(rules) = def.attack else {
        panic!("it follows its class's rules");
    };
    let world = open();
    let mut rng = SimRng::default();
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    tick(&mut enemy, &def, &[], &world, &mut rng);
    let launch = rules.react.hit_launch.expect("its model's");
    brain::struck(
        &mut enemy,
        &def,
        0,
        def.hitpoints * 0.5,
        Vec3::new(4.0, 0.0, 0.0),
    );
    assert_eq!(enemy.velocity, Vec3::new(launch.across, launch.up, 0.0));
    let mut highest: f32 = 0.0;
    let mut landed = None;
    let mut stopped = None;
    for t in 0..rules.sequences.length(rules.sequences.hit) {
        tick(&mut enemy, &def, &[], &world, &mut rng);
        highest = highest.max(enemy.position.y);
        if landed.is_none() && enemy.on_ground {
            landed = Some(t);
        }
        if landed.is_some() && stopped.is_none() && enemy.velocity.x < 0.01 {
            stopped = Some(t);
        }
    }
    let rise = launch.up * launch.up / (2.0 * launch.rise_gravity);
    assert!((highest - rise).abs() < 0.1, "{highest} for {rise}");
    let (landed, stopped) = (landed.expect("it lands"), stopped.expect("it stops"));
    assert!((1..20).contains(&(stopped - landed)), "{landed} {stopped}");
}

#[test]
fn a_light_hit_gets_no_reaction_but_it_turns_on_the_hitter() {
    let (def, _) = grunt();
    let world = open();
    let mut rng = SimRng::default();
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    tick(&mut enemy, &def, &[], &world, &mut rng);
    let before = enemy.grunt.as_ref().map(|mind| (mind.state, mind.plays));
    // Under 0.2 of its most health.
    brain::struck(&mut enemy, &def, 0, 0.1, Vec3::new(5.0, 0.0, 0.0));
    let after = enemy.grunt.as_ref().map(|mind| (mind.state, mind.plays));
    assert_eq!(after, before);
    assert_eq!(enemy.target, Some(0));
    let heroes = [hero(0.0, -5.0)];
    let mut chased = false;
    for _ in 0..90 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
        chased |= state(&enemy) == GruntState::Chase;
    }
    assert!(chased);
}

#[test]
fn two_runs_from_the_same_seed_are_the_same() {
    let (def, _) = grunt();
    let world = open();
    let heroes = [hero(3.0, -9.0)];
    let run = || {
        let mut rng = SimRng::default();
        let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
        for _ in 0..900 {
            tick(&mut enemy, &def, &heroes, &world, &mut rng);
        }
        enemy
    };
    assert_eq!(run(), run());
}

fn gunner() -> (EnemyDef, Grunt) {
    let def = *Bestiary::default().gunner;
    let Attack::Grunt(rules) = def.attack else {
        panic!("the gunner follows its class's rules");
    };
    (def, rules)
}

#[test]
fn the_gunner_closes_in_aims_slowly_and_fires_one_shot_at_its_speed() {
    let (def, rules) = gunner();
    let gun = rules.gun.expect("the gunner has its gun");
    let world = open();
    let mut rng = SimRng::default();
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let heroes = [hero(0.0, -14.0)];
    let mut aimed = None;
    for t in 0..600 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
        if state(&enemy) == GruntState::Aim {
            aimed = Some(t);
            break;
        }
    }
    aimed.expect("it closes in and aims");
    let near = enemy.position.distance(heroes[0].position);
    assert!(near < gun.range + 0.1 && near > rules.swing.range, "{near}");

    // The aim's sequence at 0.6 speed, its blend, then the fire's to its shot.
    let mut shots = Vec::new();
    let mut aim_ticks = 0;
    let mut t = 0;
    while !matches!(state(&enemy), GruntState::Chase) {
        if state(&enemy) == GruntState::Aim {
            aim_ticks += 1;
        }
        let outcome = tick(&mut enemy, &def, &heroes, &world, &mut rng);
        shots.extend(outcome.shots.iter().map(|shot| (t, *shot)));
        t += 1;
        assert!(t < 600, "{:?}", state(&enemy));
    }
    let aim_length =
        rules.sequences.length(gun.aim.expect("the gunner aims")) as f32 / gun.aim_rate;
    assert!(
        (aim_ticks as f32 - (10.0 + aim_length)).abs() <= 2.0,
        "{aim_ticks} against {aim_length}"
    );
    assert_eq!(shots.len(), 1, "one shot a volley");
    let (_, shot) = shots[0];
    assert!((shot.velocity.length() - gun.shot.speed).abs() < 1e-3);
    assert_eq!(shot.ticks_left, gun.shot.life_ticks);
    let to_hero = (heroes[0].position - shot.position).normalize();
    assert!(shot.velocity.normalize().dot(to_hero) > 0.95);
    // The shot reaches about as far as it fires from.
    let reach = gun.shot.speed * gun.shot.life_ticks as f32 / 60.0;
    assert!(reach > near - 1.0, "{reach} for {near}");
}

#[test]
fn without_its_gun_the_gunner_lunges_steps_back_and_hops_back() {
    let (mut def, mut rules) = gunner();
    rules.gun = None;
    def.attack = Attack::Grunt(rules);
    let world = open();
    let mut rng = SimRng::default();
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let heroes = [hero(0.0, -10.0)];
    let mut lunged = false;
    for _ in 0..600 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
        if state(&enemy) == GruntState::Swing {
            lunged = true;
            break;
        }
    }
    assert!(lunged, "it closes in and lunges");
    let start = enemy.position.distance(heroes[0].position);
    assert!(start < rules.swing.range + 0.1, "{start}");
    let mut hits = 0;
    let mut nearest = start;
    let mut seen = Vec::new();
    for _ in 0..400 {
        let outcome = tick(&mut enemy, &def, &heroes, &world, &mut rng);
        hits += outcome.hits.len();
        nearest = nearest.min(enemy.position.distance(heroes[0].position));
        if seen.last() != Some(&state(&enemy)) {
            seen.push(state(&enemy));
        }
        if state(&enemy) == GruntState::Chase {
            break;
        }
    }
    assert_eq!(
        seen,
        [
            GruntState::Swing,
            GruntState::StepBack,
            GruntState::Hop,
            GruntState::Chase
        ]
    );
    assert_eq!(hits, 1, "the lunge hits once");
    assert!(
        nearest < start - 0.5,
        "it lunges forward: {nearest} from {start}"
    );
    assert!(enemy.position.distance(heroes[0].position) > nearest + 1.0);
}

fn beamer() -> (EnemyDef, Grunt) {
    let def = *Bestiary::default().beamer;
    let Attack::Grunt(rules) = def.attack else {
        panic!("the beamer follows its class's rules");
    };
    (def, rules)
}

#[test]
fn the_beamer_walks_up_winds_up_and_casts_a_beam_from_each_hand() {
    let (def, rules) = beamer();
    let gun = rules.gun.expect("the beamer casts");
    let world = open();
    let mut rng = SimRng::default();
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let heroes = [hero(0.0, -14.0)];
    let mut wound = false;
    for _ in 0..600 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
        if state(&enemy) == GruntState::Aim {
            wound = true;
            break;
        }
    }
    assert!(wound, "it walks up and winds up");
    let near = enemy.position.distance(heroes[0].position);
    assert!(near < gun.range + 0.1, "{near}");

    let mut beams = Vec::new();
    let mut seen = vec![GruntState::Aim];
    let mut t = 0;
    while state(&enemy) != GruntState::Chase {
        let at = enemy.position;
        let outcome = tick(&mut enemy, &def, &heroes, &world, &mut rng);
        // Once braked, it holds still through the wind-up and the cast.
        if t > 15 && state(&enemy) != GruntState::Chase {
            assert!(enemy.position.distance(at) < 0.01, "moved at {t}");
        }
        beams.extend(outcome.shots.iter().map(|shot| (t, *shot)));
        if seen.last() != Some(&state(&enemy)) {
            seen.push(state(&enemy));
        }
        t += 1;
        assert!(t < 600, "{:?}", state(&enemy));
    }
    // No lowering: from the cast straight back to the chase.
    assert_eq!(seen, [GruntState::Aim, GruntState::Fire, GruntState::Chase]);
    assert_eq!(beams.len(), 2, "a beam from each hand");
    let (first, a) = beams[0];
    let (second, b) = beams[1];
    assert_eq!(second - first, gun.again_tick.unwrap() - gun.fire_tick);
    for beam in [a, b] {
        let hand = beam.anchor.expect("a beam is held at its hand");
        assert_eq!(beam.position, hand, "it starts at the hand");
        assert!((beam.velocity.length() - gun.shot.speed).abs() < 1e-3);
        // Toward the hero across the ground, and down: Veldin's variant aims 4 u under him.
        let across = Vec3::new(beam.velocity.x, 0.0, beam.velocity.z).normalize();
        let to_hero = Vec3::new(
            heroes[0].position.x - hand.x,
            0.0,
            heroes[0].position.z - hand.z,
        )
        .normalize();
        assert!(across.dot(to_hero) > 0.95);
        assert!(beam.velocity.y < 0.0);
    }
    // From its two hands, one each side.
    assert!(a.anchor.unwrap().distance(b.anchor.unwrap()) > 1.0);
}

#[test]
fn the_beamer_hurts_what_is_at_its_feet_once_a_step() {
    let (mut def, mut rules) = beamer();
    rules.gun = None;
    def.attack = Attack::Grunt(rules);
    let stomp = rules.stomp.expect("its body hurts as it walks");
    let world = open();
    let mut rng = SimRng::default();
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let mut heroes = [hero(0.0, -8.0)];
    let mut hits = Vec::new();
    for t in 0..600 {
        // Its feet are at its sides: once it gives chase, the hero stands among them.
        if enemy
            .grunt
            .as_ref()
            .is_some_and(|mind| mind.state == GruntState::Chase)
        {
            heroes[0].position = enemy.position;
        }
        let outcome = tick(&mut enemy, &def, &heroes, &world, &mut rng);
        hits.extend(outcome.hits.iter().map(|hit| (t, hit.damage)));
    }
    assert!(hits.len() >= 4, "{hits:?}");
    assert!(hits.iter().all(|&(_, damage)| damage == stomp.hit.damage));
    // At most one hit each ball's turn: two in a time round its walk. The first can come
    // late in its ball's turn, when the hero came.
    let round = rules.sequences.length(stomp.sequence) as usize;
    for window in hits[1..].windows(3) {
        assert!(window[2].0 - window[0].0 >= round - 1, "{hits:?}");
    }
}

fn flyer() -> (EnemyDef, Grunt) {
    let def = *Bestiary::default().flyer;
    let Attack::Grunt(rules) = def.attack else {
        panic!("the flyer follows its class's rules");
    };
    (def, rules)
}

/// Ticks until it is in `want`, or panics after `most`.
fn until(
    enemy: &mut EnemyMotion,
    def: &EnemyDef,
    heroes: &[HeroView],
    world: &ParryWorld,
    rng: &mut SimRng,
    want: GruntState,
    most: u32,
) {
    for _ in 0..most {
        if state(enemy) == want {
            return;
        }
        tick(enemy, def, heroes, world, rng);
    }
    panic!("not {want:?} but {:?} after {most} ticks", state(enemy));
}

#[test]
fn the_flyer_holds_its_height_closes_in_fires_four_shots_and_hovers() {
    let (def, rules) = flyer();
    let gun = rules.gun.expect("the flyer fires");
    let hover = gun.hover.expect("it hovers after");
    let world = open();
    let mut rng = SimRng::default();
    let mut enemy = EnemyMotion::new(Vec3::Y * 5.0, 0.0, Vec::new());
    let heroes = [hero(0.0, -14.0)];
    tick(&mut enemy, &def, &heroes, &world, &mut rng);
    until(
        &mut enemy,
        &def,
        &heroes,
        &world,
        &mut rng,
        GruntState::Fire,
        600,
    );
    let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
    let near = flat(enemy.position - heroes[0].position).length();
    assert!(near < gun.range + 0.1, "it fires from within 12 u: {near}");

    let mut shots = Vec::new();
    let mut seen = vec![GruntState::Fire];
    let mut hovered = 0;
    let mut t = 0;
    while state(&enemy) != GruntState::Chase {
        let outcome = tick(&mut enemy, &def, &heroes, &world, &mut rng);
        // Which side of it each leaves.
        let ahead = enemy.facing();
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        shots.extend(
            outcome
                .shots
                .iter()
                .map(|shot| (t, *shot, (shot.position - enemy.position).dot(right))),
        );
        if state(&enemy) == GruntState::Hover {
            hovered += 1;
        }
        if seen.last() != Some(&state(&enemy)) {
            seen.push(state(&enemy));
        }
        // No gravity, and Veldin's flyers hold their height.
        assert!(
            (enemy.position.y - 5.0).abs() < 1e-4,
            "{t}: {}",
            enemy.position.y
        );
        t += 1;
        assert!(t < 800, "{:?}", state(&enemy));
    }
    assert_eq!(
        seen,
        [GruntState::Fire, GruntState::Hover, GruntState::Chase]
    );
    assert!(
        (hover.ticks.0..=hover.ticks.1 + 1).contains(&hovered),
        "{hovered}"
    );
    assert_eq!(shots.len(), 4, "four shots");
    // One each time its sequence comes round, the first at once after the blend.
    let round = rules.sequences.length(gun.fire);
    for pair in shots.windows(2) {
        assert_eq!(pair[1].0 - pair[0].0, round);
    }
    assert!(shots[0].0 <= 10, "{}", shots[0].0);
    for (_, shot, _) in &shots {
        assert!((shot.velocity.length() - gun.shot.speed).abs() < 1e-3);
        // At his feet, from above.
        let way = (heroes[0].position - shot.position).normalize();
        assert!(shot.velocity.normalize().dot(way) > 0.999);
        assert!(shot.velocity.y < 0.0);
    }
    // From its two points in turn.
    let sides: Vec<bool> = shots.iter().map(|&(_, _, side)| side > 0.5).collect();
    assert_eq!(sides, [true, false, true, false]);
}

#[test]
fn the_flyer_with_no_prey_flies_home_and_holds() {
    let (def, _) = flyer();
    let world = open();
    let mut rng = SimRng::default();
    let home = Vec3::Y * 5.0;
    let mut enemy = EnemyMotion::new(home, 0.0, Vec::new());
    let heroes = [hero(0.0, -15.0)];
    tick(&mut enemy, &def, &heroes, &world, &mut rng);
    until(
        &mut enemy,
        &def,
        &heroes,
        &world,
        &mut rng,
        GruntState::Fire,
        600,
    );
    let away = enemy.position.distance(home);
    assert!(away > 1.0, "{away}");
    // He is gone: it gives up at once, and goes home.
    until(
        &mut enemy,
        &def,
        &[],
        &world,
        &mut rng,
        GruntState::Home,
        20,
    );
    until(
        &mut enemy,
        &def,
        &[],
        &world,
        &mut rng,
        GruntState::Stand,
        600,
    );
    let left = Vec3::new(enemy.position.x, 0.0, enemy.position.z).length();
    assert!(left < 0.75, "{left}");
    assert!((enemy.position.y - 5.0).abs() < 1e-4);
}

#[test]
fn a_flyer_with_a_hover_height_eases_to_it_over_the_ground() {
    let (mut def, mut rules) = flyer();
    let mut flight = rules.flight.expect("it flies");
    flight.hover = Some(3.0);
    rules.flight = Some(flight);
    def.attack = Attack::Grunt(rules);
    let world = open();
    let mut rng = SimRng::default();
    let mut enemy = EnemyMotion::new(Vec3::Y * 9.0, 0.0, Vec::new());
    let mut fastest: f32 = 0.0;
    for _ in 0..300 {
        let before = enemy.position.y;
        tick(&mut enemy, &def, &[], &world, &mut rng);
        fastest = fastest.max((enemy.position.y - before).abs() * 60.0);
    }
    // Its origin 3 u over the floor: its feet, the body's bottom, `origin` below that.
    let want = 3.0 - flight.origin;
    assert!(
        (enemy.position.y - want).abs() < 0.05,
        "{}",
        enemy.position.y
    );
    assert!(fastest <= flight.climb_speed + 1e-3, "{fastest}");
}

#[test]
fn a_hit_on_the_flyer_leaves_it_in_the_air_and_back_on_the_chase() {
    let (def, _) = flyer();
    let world = open();
    let mut rng = SimRng::default();
    let mut enemy = EnemyMotion::new(Vec3::Y * 5.0, 0.0, Vec::new());
    let heroes = [hero(0.0, -14.0)];
    tick(&mut enemy, &def, &heroes, &world, &mut rng);
    until(
        &mut enemy,
        &def,
        &heroes,
        &world,
        &mut rng,
        GruntState::Chase,
        60,
    );
    brain::struck(&mut enemy, &def, 0, 1.0, Vec3::new(0.0, 2.0, 5.0));
    assert_eq!(state(&enemy), GruntState::React);
    assert!(enemy.is_alive());
    for _ in 0..200 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
        assert!((enemy.position.y - 5.0).abs() < 1e-4);
        if state(&enemy) != GruntState::React {
            break;
        }
    }
    assert!(
        matches!(state(&enemy), GruntState::Chase | GruntState::Fire),
        "{:?}",
        state(&enemy)
    );
}

#[test]
fn the_beamer_giving_up_walks_home_and_stands() {
    let (mut def, mut rules) = beamer();
    rules.gun = None;
    def.attack = Attack::Grunt(rules);
    let world = open();
    let mut rng = SimRng::default();
    let mut enemy = EnemyMotion::new(Vec3::ZERO, 0.0, Vec::new());
    let heroes = [hero(0.0, -14.0)];
    tick(&mut enemy, &def, &heroes, &world, &mut rng);
    until(
        &mut enemy,
        &def,
        &heroes,
        &world,
        &mut rng,
        GruntState::Chase,
        60,
    );
    for _ in 0..90 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
    }
    assert!(enemy.position.length() > 2.0, "{}", enemy.position);
    // He is gone: one chance in 30 a tick, then home.
    until(
        &mut enemy,
        &def,
        &[],
        &world,
        &mut rng,
        GruntState::Home,
        600,
    );
    until(
        &mut enemy,
        &def,
        &[],
        &world,
        &mut rng,
        GruntState::Stand,
        600,
    );
    assert!(
        enemy.position.length() < rules.wander.arrived,
        "{}",
        enemy.position
    );
    assert_eq!(
        enemy.grunt.as_ref().unwrap().sequence,
        rules.sequences.home.unwrap()
    );
}

fn gunboat() -> (EnemyDef, Grunt) {
    let def = *Bestiary::default().gunboat;
    let Attack::Grunt(rules) = def.attack else {
        panic!("the gunboat follows its class's rules");
    };
    (def, rules)
}

#[test]
fn the_gunboat_fires_a_burst_of_eleven_at_prey_within_10_u() {
    let (def, rules) = gunboat();
    let turret = rules.turret.expect("the gunboat has a gun");
    let world = open();
    let mut rng = SimRng::default();
    let mut enemy = EnemyMotion::new(Vec3::Y * 5.0, 0.0, Vec::new());
    let heroes = [hero(0.0, -8.0)];
    tick(&mut enemy, &def, &heroes, &world, &mut rng);
    until(
        &mut enemy,
        &def,
        &heroes,
        &world,
        &mut rng,
        GruntState::Burst,
        60,
    );
    let mut shots = Vec::new();
    let mut t = 0;
    while state(&enemy) == GruntState::Burst {
        let outcome = tick(&mut enemy, &def, &heroes, &world, &mut rng);
        shots.extend(outcome.shots.iter().map(|shot| (t, *shot)));
        assert!((enemy.position.y - 5.0).abs() < 1e-4);
        t += 1;
        assert!(t < 200);
    }
    assert_eq!(shots.len(), 11, "its count of 10, checked after each shot");
    // Its countdown runs on the state's first tick too, before these.
    assert_eq!(shots[0].0 + 2, turret.burst.every);
    for pair in shots.windows(2) {
        assert_eq!(pair[1].0 - pair[0].0, turret.burst.every);
    }
    for (_, shot) in &shots {
        assert!((shot.velocity.length() - turret.shot.speed).abs() < 1e-3);
        let way = (heroes[0].position - shot.position).normalize();
        assert!(shot.velocity.normalize().dot(way) > 0.999, "at his feet");
    }
    // He is still near: another burst follows.
    for _ in 0..3 {
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
    }
    assert_eq!(state(&enemy), GruntState::Burst);
}

#[test]
fn beyond_10_u_the_gunboat_turns_and_sweeps_the_ground_short_of_and_past_him() {
    let (def, rules) = gunboat();
    let turret = rules.turret.expect("the gunboat has a gun");
    let sweep = turret.sweep;
    let world = open();
    let mut rng = SimRng::default();
    let mut enemy = EnemyMotion::new(Vec3::Y * 5.0, 0.0, Vec::new());
    // Noticed near, then he steps back out of its burst's range, still in its wide sight.
    let near = [hero(0.0, -8.0)];
    tick(&mut enemy, &def, &near, &world, &mut rng);
    until(
        &mut enemy,
        &def,
        &near,
        &world,
        &mut rng,
        GruntState::Burst,
        60,
    );
    let far = [hero(14.0, -14.0)];
    until(
        &mut enemy,
        &def,
        &far,
        &world,
        &mut rng,
        GruntState::Turn,
        200,
    );
    until(
        &mut enemy,
        &def,
        &far,
        &world,
        &mut rng,
        GruntState::Sweep,
        300,
    );
    let to_hero = Vec3::new(14.0, 0.0, -14.0).normalize();
    assert!(
        enemy.facing().dot(to_hero) > 0.999,
        "it turned to him first"
    );

    let mut shots = Vec::new();
    let mut t = 0;
    while state(&enemy) == GruntState::Sweep {
        let outcome = tick(&mut enemy, &def, &far, &world, &mut rng);
        shots.extend(outcome.shots.iter().map(|shot| (t, *shot)));
        t += 1;
        assert!(t < 400);
    }
    assert!((sweep.ticks..=sweep.ticks + 1).contains(&t), "{t}");
    // From the turn it starts on the tick after (the game's frame in state 5).
    assert_eq!(shots[0].0 + 1, sweep.first);
    let expected = (sweep.ticks - sweep.first) / sweep.every + 1;
    assert!(
        shots.len().abs_diff(expected as usize) <= 1,
        "{}",
        shots.len()
    );
    let mut reaches = Vec::new();
    for (_, shot) in &shots {
        // Where it meets the ground.
        let down = -shot.position.y / shot.velocity.y;
        let ground = shot.position + shot.velocity * down;
        let across = Vec3::new(ground.x, 0.0, ground.z);
        // At most 10 u along the way to him (he is 19.8 u off), from 2 short to 8 past.
        let reach = across.length();
        assert!(
            (sweep.reach + sweep.near - 0.6..=sweep.reach + sweep.far + 0.6).contains(&reach),
            "{reach}"
        );
        let off = across
            .normalize()
            .dot(to_hero)
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees();
        assert!(off < sweep.swing_degrees + 1.0, "{off}");
        reaches.push(reach);
    }
    // Short of 10 u at its start, past it by its end.
    assert!(
        reaches[0] < 9.0 && *reaches.last().unwrap() > 16.0,
        "{reaches:?}"
    );
}

#[test]
fn on_its_route_the_gunboat_faces_across_it_and_slides_along_it_toward_him() {
    let (def, rules) = gunboat();
    let slide = rules
        .turret
        .and_then(|turret| turret.slide)
        .expect("it slides");
    let world = open();
    let mut rng = SimRng::default();
    // Its route's way reversed: from its last point (+x) to its first (−x), so it faces +z.
    let (first, last) = (Vec3::new(-8.0, 5.0, 0.0), Vec3::new(8.0, 5.0, 0.0));
    let mut enemy = EnemyMotion::new(Vec3::Y * 5.0, 0.0, vec![first, last]);
    // Ahead of it and off toward its route's last point.
    let heroes = [hero(5.0, 8.0)];
    let mut fastest: f32 = 0.0;
    for _ in 0..240 {
        let before = enemy.position;
        tick(&mut enemy, &def, &heroes, &world, &mut rng);
        fastest = fastest.max(before.distance(enemy.position) * 60.0);
        assert!((enemy.position.y - 5.0).abs() < 1e-4);
        assert!(enemy.position.x.abs() <= 8.0 - slide.stop + 0.6);
        assert!(enemy.position.z.abs() < 1e-3);
    }
    // It made for the end he is toward, slowing as he came abreast of it, and settled
    // facing across its route.
    assert!(fastest > 5.0 && fastest <= slide.speed + 0.5, "{fastest}");
    assert!((enemy.position.x - 5.0).abs() < 1.5, "{}", enemy.position);
    assert!(enemy.facing().dot(Vec3::Z) > 0.999);
}

fn picket() -> (EnemyDef, Grunt) {
    let def = *Bestiary::default().picket;
    let Attack::Grunt(rules) = def.attack else {
        panic!("the picket follows its class's rules");
    };
    (def, rules)
}

#[test]
fn the_picket_fires_without_pause_the_way_it_faces_pitched_down_to_him() {
    let (def, rules) = picket();
    let picket = rules.picket.expect("the picket has a gun");
    let world = open();
    let mut rng = SimRng::default();
    // Facing −z; he stands ahead of it and off to one side.
    let mut enemy = EnemyMotion::new(Vec3::Y * 5.0, 0.0, Vec::new());
    let heroes = [hero(4.0, -12.0)];
    tick(&mut enemy, &def, &heroes, &world, &mut rng);
    until(
        &mut enemy,
        &def,
        &heroes,
        &world,
        &mut rng,
        GruntState::Fire,
        60,
    );
    let mut shots = Vec::new();
    for t in 0..600 {
        let outcome = tick(&mut enemy, &def, &heroes, &world, &mut rng);
        shots.extend(outcome.shots.iter().map(|shot| (t, *shot)));
        assert_eq!(state(&enemy), GruntState::Fire, "it never stops");
        assert!(enemy.position.distance(Vec3::Y * 5.0) < 1e-4, "nor moves");
        assert!(enemy.yaw.abs() < 1e-4, "nor turns to him");
    }
    // Its countdown ran on the state's first tick too, before these.
    assert_eq!(shots[0].0 + 2, picket.every);
    assert_eq!(shots.len() as u32, 600 / picket.every);
    for pair in shots.windows(2) {
        assert_eq!(pair[1].0 - pair[0].0, picket.every);
    }
    for (_, shot) in &shots {
        assert!((shot.velocity.length() - picket.shot.speed).abs() < 1e-3);
        // Straight ahead, and down to the ground as far off as he is.
        assert!(shot.velocity.x.abs() < 1e-4);
        let down = -shot.position.y / shot.velocity.y;
        let ground = shot.position + shot.velocity * down;
        let off = |at: Vec3| Vec3::new(at.x - shot.position.x, 0.0, at.z - shot.position.z);
        let (reach, his) = (off(ground).length(), off(heroes[0].position).length());
        assert!((reach - his).abs() < 1e-3, "{reach} {his}");
    }
    // He goes: it stops and calms.
    for _ in 0..20 {
        tick(&mut enemy, &def, &[], &world, &mut rng);
    }
    assert_eq!(state(&enemy), GruntState::Stand);
}
