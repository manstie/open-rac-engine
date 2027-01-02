//! The gnome (PLAN.md P1.22; `docs/research/enemies.md`, "Class 7187"), driven through the
//! pure step on synthetic ground: buried until prey comes near one of its squad, springing
//! up, its two cuts, its hops back and round, its dance, losing its prey and its death.

use bevy::prelude::*;
use rac_demo::Bestiary;
use rac_demo::EnemyKind;
use rac_demo::enemy::brain::{
    self, EnemyMotion, EnemyState, EnemyView, HeroShape, HeroView, Outcome, Surroundings,
};
use rac_demo::enemy::def::{Attack, EnemyDef};
use rac_demo::enemy::grunt::{GruntMind, GruntMode, GruntState};
use rac_hero::{BodyPlacement, Collider, ParryWorld};
use rac_sim::SimRng;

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
    /// A squad of them at `homes`, facing −z.
    fn new(homes: &[Vec3]) -> Self {
        Self::behind(homes, &[])
    }

    /// The same with walls, by their middles and half sizes.
    fn behind(homes: &[Vec3], walls: &[(Vec3, Vec3)]) -> Self {
        let solid = |(middle, half_extents): (Vec3, Vec3)| {
            BodyPlacement::fixed(Collider::Cuboid { half_extents }, middle, Quat::IDENTITY)
        };
        let floor = (Vec3::NEG_Y * 0.5, Vec3::new(200.0, 0.5, 200.0));
        let bodies: Vec<_> = [floor]
            .into_iter()
            .chain(walls.iter().copied())
            .map(solid)
            .collect();
        let squad = homes
            .iter()
            .map(|home| EnemyMotion::new(*home, 0.0, Vec::new()).calling(Some(5)))
            .collect();
        Self {
            squad,
            def: Bestiary::default().get(EnemyKind::Gnome).clone(),
            world: ParryWorld::new(&bodies),
            rng: SimRng::new(7, 0),
        }
    }

    /// Changes its rules.
    fn with(mut self, change: impl Fn(&mut rac_demo::enemy::gnome::Gnome)) -> Self {
        let Attack::Grunt(rules) = &mut self.def.attack else {
            panic!("it follows its class's rules");
        };
        change(rules.gnome.as_mut().expect("a gnome"));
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
}

fn hero_at(x: f32, z: f32) -> [HeroView; 1] {
    [HeroView {
        player: 0,
        position: Vec3::new(x, 0.0, z),
        alive: true,
        facing: Vec3::NEG_Z,
        ..default()
    }]
}

#[test]
fn buried_out_of_reach_the_whole_squad_springs_up_once_one_sees_prey() {
    let mut run = Run::new(&[Vec3::ZERO, Vec3::new(5.0, 0.0, 9.0)]);
    let far = hero_at(0.0, -8.5);
    assert!(run.tick(&far).iter().all(|outcome| outcome.hidden));
    for _ in 0..300 {
        run.tick(&far);
    }
    for gnome in &run.squad {
        assert_eq!(gnome.state, EnemyState::Waiting);
        assert!(!gnome.is_alive());
    }
    // He steps within the first's 8 u, 17 from the other's.
    let near = hero_at(0.0, -7.9);
    let mut shown = [None; 2];
    let mut highest = [0.0f32; 2];
    for tick in 0..260u32 {
        for (i, outcome) in run.tick(&near).iter().enumerate() {
            if outcome.shown {
                shown[i] = Some(tick);
            }
            if run.squad[i].grunt.as_ref().unwrap().state == GruntState::Rise {
                highest[i] = highest[i].max(run.squad[i].position.y);
            }
        }
    }
    for i in 0..2 {
        let tick = shown[i].expect("it came up");
        assert!((30..=100).contains(&tick), "{tick}");
        // Up 0.13 u a frame at first, easing to none over ten frames.
        assert!((0.9..1.0).contains(&highest[i]), "{}", highest[i]);
    }
    assert!(run.squad.iter().all(|gnome| gnome.is_alive()));
    assert!(run.squad.iter().all(|gnome| gnome.position.y.abs() < 1e-3));
}

#[test]
fn it_runs_at_its_prey_and_stands_short_of_it_to_cut() {
    let hero = hero_at(0.0, -7.0);
    let mut run = Run::new(&[Vec3::ZERO]);
    run.until(&hero, GruntState::Chase);
    let mut fastest: f32 = 0.0;
    while run.mind().state == GruntState::Chase {
        run.tick(&hero);
        fastest = fastest.max(run.squad[0].velocity.length());
    }
    assert!((2.2..=2.26).contains(&fastest), "{fastest}");
    assert_eq!(run.mind().state, GruntState::Swing);
    let left = run.squad[0].position.distance(hero[0].position);
    assert!((0.7..=1.0).contains(&left), "{left}");
}

#[test]
fn a_cut_that_hits_ends_it_and_it_hops_back() {
    let hero = hero_at(0.0, -4.0);
    let mut run = Run::new(&[Vec3::ZERO]);
    run.until(&hero, GruntState::Swing);
    let (ticks, hits) = run.until(&hero, GruntState::Hop);
    assert_eq!(hits, 1);
    // Ready, its blend and the first cut: no second.
    assert!((50..=52).contains(&ticks), "{ticks}");
    let before = run.squad[0].position;
    let (mut highest, mut air): (f32, u32) = (0.0, 0);
    while run.mind().state == GruntState::Hop {
        run.tick(&hero);
        highest = highest.max(run.squad[0].position.y);
        air += u32::from(run.squad[0].position.y > 1e-3);
    }
    let gone = run.squad[0].position - before;
    // 4.5 u/s back for 28 ticks; 4.5 up under 19.6.
    assert!((gone.z - 2.1).abs() < 0.05 && gone.x.abs() < 0.05, "{gone}");
    assert!((0.45..0.56).contains(&highest), "{highest}");
    assert!((26..=29).contains(&air), "{air}");
    // Beyond 2 u by now, it goes at him again.
    assert_eq!(run.mind().state, GruntState::Chase);
}

#[test]
fn near_after_its_hop_back_it_hops_round_toward_his_front() {
    for (facing, toward) in [(Vec3::NEG_X, -1.0), (Vec3::X, 1.0)] {
        let mut hero = [HeroView {
            facing,
            ..hero_at(0.0, -4.0)[0]
        }];
        let mut run = Run::new(&[Vec3::ZERO]);
        run.until(&hero, GruntState::Hop);
        // He follows it.
        while run.mind().state == GruntState::Hop {
            hero[0].position = run.squad[0].position + Vec3::NEG_Z * 0.8;
            run.tick(&hero);
        }
        assert_eq!(run.mind().state, GruntState::Dodge);
        let before = run.squad[0].position;
        run.until(&hero, GruntState::Chase);
        let gone = run.squad[0].position - before;
        // 4.5 u/s for 34 ticks.
        assert!((gone.x * toward - 2.55).abs() < 0.1, "{gone} {facing}");
    }
}

#[test]
fn without_room_it_doesnt_hop_aside() {
    let wall = (Vec3::new(-1.0, 1.0, 0.0), Vec3::new(0.5, 1.0, 20.0));
    let mut hero = [HeroView {
        facing: Vec3::NEG_X,
        ..hero_at(0.0, -4.0)[0]
    }];
    let mut run = Run::behind(&[Vec3::ZERO], &[wall]);
    run.until(&hero, GruntState::Hop);
    while run.mind().state == GruntState::Hop {
        hero[0].position = run.squad[0].position + Vec3::NEG_Z * 0.8;
        run.tick(&hero);
    }
    assert_eq!(run.mind().state, GruntState::Chase);
}

#[test]
fn missing_with_the_first_cut_it_makes_the_second() {
    // Out of its reach by the time it cuts.
    let hero = hero_at(0.0, -4.0);
    let mut run = Run::new(&[Vec3::ZERO]);
    run.until(&hero, GruntState::Swing);
    let gone = hero_at(0.0, -9.0);
    let mut played = Vec::new();
    while run.mind().state == GruntState::Swing {
        played.push(run.mind().sequence);
        assert!(run.tick(&gone)[0].hits.is_empty());
    }
    played.dedup();
    assert_eq!(played, [0, 12, 13]);
    assert_eq!(run.mind().state, GruntState::Chase);
}

#[test]
fn up_against_another_it_hops() {
    let homes = [Vec3::ZERO, Vec3::new(0.0, 0.0, -0.3)];
    let hero = hero_at(0.0, -7.0);
    let mut run = Run::new(&homes);
    let mut hopped = false;
    for _ in 0..400 {
        run.tick(&hero);
        let far = run.squad[0].position.distance(hero[0].position) > 2.0;
        let state = run.mind().state;
        hopped |= far && matches!(state, GruntState::Hop | GruntState::Dodge);
    }
    assert!(hopped);
}

#[test]
fn with_its_prey_dead_it_dances_then_calms() {
    let mut hero = hero_at(0.0, -4.0);
    let mut run = Run::new(&[Vec3::ZERO]);
    let (_, hits) = run.until(&hero, GruntState::Hop);
    assert_eq!(hits, 1);
    hero[0].alive = false;
    run.until(&hero, GruntState::Taunt);
    // It cut him down: at once.
    assert_eq!(run.mind().sequence, 15);
    let (ticks, _) = run.until(&hero, GruntState::Stand);
    assert!((140..=150).contains(&ticks), "{ticks}");
    assert_eq!(run.mind().mode, GruntMode::Calm);
}

#[test]
fn losing_its_prey_it_looks_round_alert_then_calms() {
    let mut run = Run::new(&[Vec3::ZERO]);
    run.until(&hero_at(0.0, -7.0), GruntState::Chase);
    run.until(&[], GruntState::Stand);
    assert_eq!(run.mind().mode, GruntMode::Alerted);
    assert_eq!(run.mind().sequence, 1);
    let mut alert = 0;
    while run.mind().mode == GruntMode::Alerted {
        run.tick(&[]);
        alert += 1;
    }
    assert!((598..=602).contains(&alert), "{alert}");
}

#[test]
fn one_that_walks_goes_round_home() {
    let mut run = Run::new(&[Vec3::ZERO]).with(|gnome| {
        gnome.buried = false;
        gnome.walks = true;
    });
    let (mut farthest, mut fastest): (f32, f32) = (0.0, 0.0);
    for _ in 0..6000 {
        run.tick(&[]);
        farthest = farthest.max(run.squad[0].position.length());
        fastest = fastest.max(run.squad[0].velocity.length());
    }
    assert!((4.0..8.5).contains(&farthest), "{farthest}");
    assert!((0.74..0.76).contains(&fastest), "{fastest}");
}

#[test]
fn any_hit_kills_it_and_throws_it() {
    let mut run = Run::new(&[Vec3::ZERO]);
    run.until(&hero_at(0.0, -7.0), GruntState::Chase);
    brain::struck(&mut run.squad[0], &run.def, 0, 1.0, Vec3::X * 5.0);
    assert!(brain::killed(&mut run.squad[0], &run.def));
    assert_eq!(run.squad[0].state, EnemyState::Dead);
    assert!([17, 18].contains(&run.mind().sequence));
    let ticks = run.def.death_ticks;
    assert!((0..=ticks).any(|_| run.tick(&[])[0].vanished));
    assert!(run.squad[0].position.x > 1.0, "{}", run.squad[0].position);
}

#[test]
fn killing_one_brings_up_the_rest() {
    let mut run = Run::new(&[Vec3::ZERO, Vec3::new(5.0, 0.0, 9.0)]);
    run.tick(&[]);
    // Up by itself, as if brought up by a hit from out of its sight.
    run.squad[0].state = EnemyState::Idle;
    let mind = run.squad[0].grunt.as_mut().unwrap();
    mind.state = GruntState::Stand;
    brain::struck(&mut run.squad[0], &run.def, 0, 1.0, Vec3::X);
    assert!(brain::killed(&mut run.squad[0], &run.def));
    for _ in 0..100 {
        run.tick(&[]);
    }
    let other = run.squad[1].grunt.as_ref().unwrap();
    assert_ne!(other.state, GruntState::Buried);
}
