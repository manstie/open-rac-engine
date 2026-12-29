//! The strider (PLAN.md P1.22; `docs/research/enemies.md`, "Class 5785"), driven through the
//! pure step on synthetic ground: noticing, its spots along its path, its bursts standing and
//! on the move, its missiles and their marks, a flinch, losing its prey, its patrol and its
//! death.

use bevy::prelude::*;
use rac_demo::Bestiary;
use rac_demo::EnemyKind;
use rac_demo::enemy::brain::{
    self, EnemyMotion, EnemyState, EnemyView, HeroShape, HeroView, Outcome, Surroundings, wrap,
};
use rac_demo::enemy::def::{Attack, EnemyDef};
use rac_demo::enemy::grunt::{GruntMind, GruntMode, GruntState};
use rac_demo::enemy::shot::{self, LobPrey, LobStage, ShotMotion};
use rac_demo::enemy::strider::Strider;
use rac_hero::{BodyPlacement, Collider, ParryWorld};
use rac_sim::SimRng;

const SHAPE: HeroShape = HeroShape {
    radius: 0.45,
    bottom: 0.5,
    top: 1.05,
};
const ME: Entity = Entity::from_raw_u32(1).unwrap();

fn world(solids: &[(Vec3, Vec3)]) -> ParryWorld {
    let floor = (Vec3::NEG_Y * 0.5, Vec3::new(200.0, 0.5, 200.0));
    let bodies: Vec<_> = [floor]
        .iter()
        .chain(solids)
        .map(|&(middle, half_extents)| {
            BodyPlacement::fixed(Collider::Cuboid { half_extents }, middle, Quat::IDENTITY)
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
    /// One at the origin facing −z, on `path`, with this chance of missiles.
    fn new(path: &[Vec3], missile_chance: f32) -> Self {
        let mut run = Self {
            me: EnemyMotion::new(Vec3::ZERO, 0.0, path.to_vec()),
            def: Bestiary::default().get(EnemyKind::Strider).clone(),
            world: world(&[]),
            rng: SimRng::new(7, 0),
        };
        run.rules().missile_chance = missile_chance;
        run
    }

    fn rules(&mut self) -> &mut Strider {
        let Attack::Grunt(rules) = &mut self.def.attack else {
            panic!("it follows its class's rules");
        };
        rules.strider.as_mut().expect("a strider")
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

    /// It hasn't left its place.
    fn stayed(&self) -> bool {
        self.me.position.length() < 1e-3
    }

    fn mind(&self) -> &GruntMind {
        self.me.grunt.as_ref().expect("its mind")
    }

    /// Ticks until it is in `wanted`, and what it fired on the way, by tick.
    fn until(&mut self, heroes: &[HeroView], wanted: GruntState) -> (u32, Vec<(u32, ShotMotion)>) {
        let mut shots = Vec::new();
        for tick in 0..4000 {
            if self.me.grunt.is_some() && self.mind().state == wanted {
                return (tick, shots);
            }
            shots.extend(self.tick(heroes).shots.into_iter().map(|shot| (tick, shot)));
        }
        panic!("never {wanted:?}, still {:?}", self.mind().state);
    }

    /// A hit of `damage`, once it is set up.
    fn hit(&mut self, damage: f32) {
        if self.me.grunt.is_none() {
            self.tick(&[]);
        }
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

/// Where a shot comes down to `height`.
fn meets(shot: &ShotMotion, height: f32) -> Vec3 {
    shot.position + shot.velocity * ((height - shot.position.y) / shot.velocity.y)
}

#[test]
fn it_notices_prey_near_it_then_walks_a_burst_over_it_from_where_it_stands() {
    let mut run = Run::new(&[], 0.0);
    for _ in 0..200 {
        run.tick(&hero_at(0.0, -22.0));
    }
    assert_eq!(run.mind().mode, GruntMode::Calm);
    let hero = hero_at(0.0, -18.0);
    let (noticing, _) = run.until(&hero, GruntState::Hover);
    // Its sequence 1, after its blend, within a search.
    assert!((88..=98).contains(&noticing), "{noticing}");
    let (_, early) = run.until(&hero, GruntState::Fire);
    assert!(early.is_empty());
    let (_, burst) = run.until(&hero, GruntState::Hover);
    let shots = burst.len();
    assert!([8, 10, 12].contains(&shots), "{shots}");
    for (i, (tick, shot)) in burst.iter().enumerate() {
        // Its right gun, two ticks later its left, and round again.
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        assert!(shot.position.x * side > 1.5, "{}", shot.position);
        let round = 18 * (i as u32 / 2) + 2 * (i as u32 % 2);
        assert_eq!(tick - burst[0].0, round);
        assert!((shot.velocity.length() - 35.0).abs() < 1e-2);
        // From 5 u short of him to nearly 5 beyond, 0.75 u to each side.
        let at = meets(shot, 0.5);
        let along = -13.0 - 10.0 * i as f32 / shots as f32;
        assert!((at.z - along).abs() < 0.05, "{i}: {at}");
        assert!((at.x - side * 0.75).abs() < 0.05, "{i}: {at}");
    }
    assert!(run.stayed(), "{}", run.me.position);
    // A second and a half to two before the next.
    let (waited, _) = run.until(&hero, GruntState::Fire);
    assert!((90..=125).contains(&waited), "{waited}");
}

#[test]
fn up_close_its_burst_starts_at_its_own_feet_and_its_arms_go_no_farther_than_they_do() {
    let hero = hero_at(0.0, -3.0);
    let mut run = Run::new(&[], 0.0);
    run.rules().crowd = 0.0;
    run.until(&hero, GruntState::Fire);
    let (_, burst) = run.until(&hero, GruntState::Hover);
    for (_, shot) in &burst {
        let way = shot.velocity.normalize();
        assert!(way.y.asin().to_degrees() > -60.1, "{way}");
        let across = way.x.atan2(-way.z).to_degrees().abs();
        assert!(across < 28.1, "inward {across}°");
    }
    // The first steeper than the last.
    let (first, last) = (burst[0].1.velocity, burst[burst.len() - 1].1.velocity);
    assert!(first.y < last.y, "{first} {last}");
}

#[test]
fn it_walks_its_path_to_a_spot_in_range_firing_on_the_way() {
    let path = [
        Vec3::ZERO,
        Vec3::new(0.0, 0.0, -20.0),
        Vec3::new(20.0, 0.0, -20.0),
    ];
    let hero = hero_at(32.0, -20.0);
    let mut run = Run::new(&path, 0.0);
    run.hit(1.0);
    assert_eq!(run.mind().sequence, 1, "a hit wakes it");
    run.until(&hero, GruntState::Strafe);
    let (mut fastest, mut fired, mut turned): (f32, usize, f32) = (0.0, 0, 0.0);
    while run.mind().state == GruntState::Strafe {
        let shots = run.tick(&hero).shots;
        let mind = run.mind();
        fastest = fastest.max(run.me.velocity.length());
        if !shots.is_empty() {
            fired += shots.len();
            assert!([20, 21].contains(&mind.sequence), "its legs walk on");
            let top = mind.top.expect("its turret");
            assert_eq!(top.sequence, 11);
            turned = turned.max(top.yaw.abs());
            // Its turret at him, whichever way its legs go.
            let to = hero[0].position - run.me.position;
            let off = wrap(run.me.yaw + top.yaw - (-to.x).atan2(-to.z));
            assert!(off.abs().to_degrees() < 25.0, "{off}");
        }
        // Never far off its path.
        let at = run.me.position;
        assert!(at.x.abs() < 7.5 || (at.z + 20.0).abs() < 7.5, "{at}");
    }
    assert!((4.9..=5.01).contains(&fastest), "{fastest}");
    assert!(fired >= 8, "{fired}");
    assert!(turned > 0.5, "{turned}");
    let left = run.me.position.distance(hero[0].position);
    assert!((8.0..=31.0).contains(&left), "{left}");
}

#[test]
fn it_backs_off_with_its_guns_up() {
    // Its path runs away from him: near its start is too near.
    let path = [Vec3::ZERO, Vec3::new(0.0, 0.0, 40.0)];
    let hero = hero_at(0.0, -4.0);
    let mut run = Run::new(&path, 0.0);
    run.rules().gun_range = (25.0, 30.0);
    run.rules().side = 0.0;
    run.until(&hero, GruntState::Strafe);
    for _ in 0..60 {
        run.tick(&hero);
    }
    assert_eq!(run.mind().sequence, 21);
    // Still facing him.
    assert!(run.me.yaw.abs() < 0.05, "{}", run.me.yaw);
    assert!(run.me.velocity.z > 4.9, "{}", run.me.velocity);
    run.until(&hero, GruntState::Aimed);
    let left = run.me.position.z + 4.0;
    assert!((24.0..=31.0).contains(&left), "{left}");
}

#[test]
fn its_missiles_go_up_and_come_down_on_marks_round_its_prey() {
    let hero = hero_at(0.0, -30.0);
    let mut run = Run::new(&[], 1.0);
    run.hit(1.0);
    let (_, early) = run.until(&hero, GruntState::Launch);
    assert!(early.is_empty());
    assert_eq!(run.mind().top.expect("its turret").sequence, 15);
    let (_, sent) = run.until(&hero, GruntState::Settle);
    assert_eq!(sent.len(), 8);
    let mut own = 0;
    for (i, (tick, missile)) in sent.iter().enumerate() {
        assert_eq!(tick - sent[0].0, 20 * i as u32);
        let mut missile = *missile;
        assert!((missile.velocity.length() - 30.0).abs() < 1e-3);
        assert!(missile.velocity.y > 29.0 && missile.velocity.z < -5.0);
        let mut stages = Vec::new();
        let mut landed = None;
        for t in 1..400 {
            let step = shot::step_lob(&mut missile, &hero, &SHAPE, &[], &run.world);
            let lob = missile.lob.expect("it is one");
            if stages.last().is_none_or(|&(_, stage)| stage != lob.stage) {
                stages.push((t, lob.stage));
            }
            if step.over {
                assert!(step.burst);
                landed = Some((t, step.hits));
                break;
            }
        }
        let starts = [
            (1, LobStage::Up),
            (100, LobStage::Gone),
            (110, LobStage::Marked),
            (175, LobStage::Down),
        ];
        assert_eq!(stages, starts);
        let (landed, hits) = landed.expect("it comes down");
        let off = missile.lob.expect("it is one").mark - hero[0].position;
        assert!(off.y.abs() < 1e-2, "{off}");
        if off.length() < 0.1 {
            own += 1;
            assert_eq!(i % 4, 3, "every fourth");
            // On his head, a little before the ground.
            assert!((215..=223).contains(&landed), "{landed}");
        } else {
            assert!((off.length() - 1.75).abs() < 1e-2, "{off}");
            assert!((222..=224).contains(&landed), "{landed}");
        }
        // Its burst reaches 1.5 u, and he is 0.45 u wide.
        let [hit] = hits.as_slice() else {
            panic!("{hits:?}");
        };
        assert_eq!(hit.damage, 75);
        assert!(hit.knockback.z < 0.0 && hit.knockback.y > 0.0);
    }
    assert_eq!(own, 2);

    // Its tubes close, and it fires its guns until five seconds are over.
    let (_, shots) = run.until(&hero, GruntState::Launch);
    assert!(shots.iter().all(|(_, shot)| shot.lob.is_none()));
    let (first, last) = (shots[0].0, shots[shots.len() - 1].0);
    assert!(first > 80 && last > 200, "{first} to {last}");
}

#[test]
fn a_missile_marks_where_its_prey_has_gone_and_misses_one_who_moves_on() {
    let mut run = Run::new(&[], 1.0);
    let hero = hero_at(0.0, -30.0);
    run.hit(1.0);
    run.until(&hero, GruntState::Launch);
    let (_, sent) = run.until(&hero, GruntState::Settle);
    let mut missile = sent[3].1;
    let gone = hero_at(12.0, -30.0);
    let mut hits = 0;
    for t in 0..400 {
        // He leaves as it marks him.
        let now = if t < 111 { gone } else { hero_at(9.0, -30.0) };
        let step = shot::step_lob(&mut missile, &now, &SHAPE, &[], &run.world);
        hits += step.hits.len();
        if step.over {
            break;
        }
    }
    let mark = missile.lob.expect("it is one").mark;
    assert!(mark.distance(gone[0].position) < 0.05, "{mark}");
    assert_eq!(hits, 0);
}

/// Where a missile after prey at `prey`, sent from the origin, comes down among `solids`.
fn mark(prey: Vec3, exact: bool, turn: f32, solids: &[(Vec3, Vec3)]) -> Option<Vec3> {
    let mut run = Run::new(&[], 1.0);
    let rules = run.rules().missile;
    let ground = world(solids);
    let who = LobPrey::default();
    let mut missile = ShotMotion::lob(Vec3::ZERO, Vec3::Y, &rules, ME, who, prey, exact, turn);
    for _ in 0..110 {
        if shot::step_lob(&mut missile, &[], &SHAPE, &[], &ground).over {
            return None;
        }
    }
    let lob = missile.lob.expect("it is one");
    assert_eq!(lob.stage, LobStage::Marked);
    Some(lob.mark)
}

#[test]
fn a_mark_keeps_clear_of_walls_roofs_and_the_strider() {
    let prey = Vec3::new(0.0, 0.0, -10.0);
    // Facing −z it lands 1.75 u on.
    let free = mark(prey, false, 0.0, &[]).expect("somewhere");
    assert!(free.distance(Vec3::new(0.0, 0.0, -11.75)) < 1e-2, "{free}");
    // A wall 1.5 u on: 0.8 u short of it.
    let wall = (Vec3::new(0.0, 1.0, -12.0), Vec3::new(5.0, 1.0, 0.5));
    let short = mark(prey, false, 0.0, &[wall]).expect("somewhere");
    assert!(short.distance(Vec3::new(0.0, 0.0, -10.7)) < 1e-2, "{short}");
    // A roof over all but his east side.
    let roof = (Vec3::new(-19.0, 6.0, -10.0), Vec3::new(20.0, 0.2, 20.0));
    for exact in [false, true] {
        let clear = mark(prey, exact, 0.0, &[roof]).expect("somewhere");
        assert!(clear.x > 1.0, "{clear}");
    }
    let whole = (Vec3::new(0.0, 6.0, -10.0), Vec3::new(20.0, 0.2, 20.0));
    assert_eq!(mark(prey, true, 0.0, &[whole]), None);
    // Prey at its feet: only the far side of him.
    let close = Vec3::new(0.0, 0.0, -1.0);
    let far = mark(close, true, std::f32::consts::PI, &[]).expect("somewhere");
    assert!(far.length() >= 2.0, "{far}");
}

#[test]
fn without_open_sky_or_too_near_it_fires_its_guns_instead() {
    let roof = (Vec3::new(0.0, 8.0, -30.0), Vec3::new(10.0, 0.2, 5.0));
    for (hero, solids) in [
        (hero_at(0.0, -30.0), vec![roof]),
        (hero_at(0.0, -18.0), vec![]),
    ] {
        let mut run = Run::new(&[], 1.0);
        run.world = world(&solids);
        run.hit(1.0);
        let (_, shots) = run.until(&hero, GruntState::Fire);
        assert!(shots.is_empty());
        assert_eq!(run.mind().sequence, 11);
    }
}

#[test]
fn a_big_hit_makes_it_flinch_then_send_up_twice_the_missiles() {
    let hero = hero_at(0.0, -12.0);
    let mut run = Run::new(&[], 0.2);
    run.until(&hero, GruntState::Aimed);
    run.hit(29.0);
    assert_eq!(run.mind().state, GruntState::Aimed);
    run.hit(30.0);
    assert_eq!(run.mind().state, GruntState::React);
    assert_eq!(run.mind().sequence, 18);
    let (flinched, _) = run.until(&hero, GruntState::Brace);
    assert!((87..=89).contains(&flinched), "{flinched}");
    assert!(run.stayed(), "it stands through it");
    assert_eq!(run.me.yaw, 0.0);
    let (opened, _) = run.until(&hero, GruntState::Launch);
    // 58 ticks at 1.5 times the speed, after its blend.
    assert!((48..=51).contains(&opened), "{opened}");
    // Nothing makes it flinch now.
    run.hit(60.0);
    assert_eq!(run.mind().state, GruntState::Launch);
    let (_, sent) = run.until(&hero, GruntState::Settle);
    assert!([16, 18, 20].contains(&sent.len()), "{}", sent.len());
    assert!(sent.windows(2).all(|pair| pair[1].0 - pair[0].0 == 12));
    run.hit(60.0);
    assert_eq!(run.mind().state, GruntState::React);
}

#[test]
fn one_without_missiles_flinches_only_at_the_biggest_hits() {
    let hero = hero_at(0.0, -12.0);
    let mut run = Run::new(&[], 0.0);
    run.until(&hero, GruntState::Aimed);
    run.hit(59.0);
    assert_eq!(run.mind().state, GruntState::Aimed);
    run.hit(60.0);
    let (_, sent) = run.until(&hero, GruntState::Hover);
    assert!(sent.is_empty());
}

#[test]
fn losing_its_prey_it_calms_and_notices_the_next_from_farther() {
    let mut run = Run::new(&[], 0.0);
    run.until(&hero_at(0.0, -18.0), GruntState::Hover);
    let (lost, _) = run.until(&[], GruntState::Stand);
    // 15 decisions, 30 ticks apart.
    assert!((14 * 30..=16 * 30).contains(&lost), "{lost}");
    assert_eq!(run.mind().sequence, 4);
    while run.mind().mode != GruntMode::Calm {
        run.tick(&[]);
    }
    assert_eq!(run.mind().sequence, 0);
    for _ in 0..60 {
        run.tick(&hero_at(0.0, -42.0));
    }
    assert_eq!(run.mind().mode, GruntMode::Calm);
    for _ in 0..10 {
        run.tick(&hero_at(0.0, -38.0));
    }
    assert_eq!(run.mind().mode, GruntMode::Alerted);
}

#[test]
fn a_patrolling_one_walks_its_path_there_and_back_looking_round_at_each_end() {
    let path = [
        Vec3::new(2.0, 0.0, 0.0),
        Vec3::new(10.0, 0.0, 0.0),
        Vec3::new(10.0, 0.0, 10.0),
    ];
    let mut run = Run::new(&path, 0.2);
    run.rules().patrols = true;
    for end in [2, 0, 2] {
        run.until(&[], GruntState::Wander);
        let mut fastest: f32 = 0.0;
        while run.mind().state == GruntState::Wander {
            run.tick(&[]);
            fastest = fastest.max(run.me.velocity.length());
        }
        assert!((4.9..=5.01).contains(&fastest), "{fastest}");
        let off = run.me.position.distance(path[end]);
        assert!(off <= 0.6, "{off} from {end}");
        assert_eq!(run.mind().sequence, 3);
    }
}

#[test]
fn its_feet_hurt_as_it_walks() {
    let path = [Vec3::ZERO, Vec3::new(0.0, 0.0, -60.0)];
    let mut run = Run::new(&path, 0.0);
    run.rules().side = 0.0;
    let far = hero_at(0.0, -80.0);
    run.hit(1.0);
    run.until(&far, GruntState::Strafe);
    let mut heroes = far.to_vec();
    // One in its way, whom it doesn't look at, the farther being nearer its facing.
    heroes.push(HeroView {
        player: 1,
        ..hero_at(0.7, -6.0)[0]
    });
    let mut hurt = Vec::new();
    for _ in 0..240 {
        hurt.extend(run.tick(&heroes).hits);
    }
    assert!((1..=2).contains(&hurt.len()), "{hurt:?}");
    assert!(hurt.iter().all(|hit| (hit.player, hit.damage) == (1, 5)));
}

#[test]
fn calmed_by_a_gun_it_stands_and_killed_it_falls_where_it_is() {
    let hero = hero_at(0.0, -12.0);
    let mut run = Run::new(&[], 0.2);
    run.until(&hero, GruntState::Aimed);
    brain::afflict(
        &mut run.me,
        &run.def,
        rac_combat::Affliction::Infected { ticks: 100 },
    );
    for _ in 0..60 {
        run.tick(&hero);
    }
    assert_eq!(run.mind().state, GruntState::Stand);
    assert_eq!(run.mind().sequence, 0);
    run.until(&hero, GruntState::Fire);

    run.hit(300.0);
    assert!(brain::killed(&mut run.me, &run.def));
    assert_eq!(run.me.state, EnemyState::Dead);
    assert_eq!(run.mind().sequence, 19);
    assert_eq!(run.mind().top.expect("its turret").sequence, 19);
    let gone = (0..400).find(|_| run.tick(&hero).vanished);
    assert_eq!(gone, Some(158));
    assert!(run.stayed(), "{}", run.me.position);
}
