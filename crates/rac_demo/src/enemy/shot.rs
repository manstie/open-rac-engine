//! The shooter's shots: balls that fly straight, or fall when lobbed, hurt the first hero
//! they touch and stop at the first wall. One fired at another enemy (`brain`'s foes) hurts
//! the first enemy but its shooter instead, and passes the heroes; a drone's hurts whichever
//! it meets first.
//!
//! A beam (class 6306's, `beamer_beam_update`) is a shot held at the hand it left: its tip
//! moves on and lies where it meets the world, and it hurts what the line from the hand to
//! the tip crosses, each once, until its time is out. A bolt (class 0x1BF4's, the marauder's)
//! is a beam that lets go of its hand: its tail follows its tip ([`Tail`]). An arc (class
//! 0x1C55's, the arcer's) is a line across its way, from one end to the other, that widens
//! as it goes ([`Bar`]), through whatever is in its way. A missile (class 0x1747's, the
//! strider's) goes up out of sight and comes down on a mark beside its prey ([`Lob`]).

use bevy::prelude::*;
use rac_hero::CollisionWorld;
use serde::{Deserialize, Serialize};

use super::brain::{
    EnemyStrike, EnemyView, HeroShape, HeroStrike, HeroView, TICK, facing, flat, knockback,
};
use super::def::{HeroHit, ShotDef};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShotMotion {
    pub position: Vec3,
    /// u/s.
    pub velocity: Vec3,
    pub radius: f32,
    /// u/s² down (`ShotDef::gravity`).
    pub gravity: f32,
    pub ticks_left: u32,
    pub hit: HeroHit,
    /// Fired by this enemy at another.
    pub turned: Option<Entity>,
    /// Fired by this enemy, hurting whoever it meets but that one, heroes and enemies alike
    /// (the drone's).
    pub anyone: Option<Entity>,
    /// A beam's hand, where its line starts; `position` is its tip. An arc's two ends.
    pub anchor: Option<Vec3>,
    /// How a bolt's `anchor` follows its tip; a beam's stays at the hand.
    pub tail: Option<Tail>,
    /// How an arc widens, its ends across its way.
    pub bar: Option<Bar>,
    /// Where a missile is on its way up and down again.
    pub lob: Option<Lobbed>,
    /// The heroes (by player bit) and the foe a beam has hurt.
    pub struck: u32,
    pub struck_foe: bool,
}

/// A bolt's tail: it stays where it left for `wait` ticks, then moves at `velocity` until it
/// is `gap` from the tip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tail {
    pub wait: u32,
    pub velocity: Vec3,
    pub gap: f32,
}

/// How an arc widens: each end moves this fast from its middle, u/s, up to `most` u.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Bar {
    pub widens: f32,
    pub most: f32,
}

/// A missile's numbers: up out of sight, then down on a mark. Speeds in u/s.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Lob {
    /// Up at this speed for this long, then out of sight.
    pub speed: f32,
    pub up_ticks: u32,
    pub gone_ticks: u32,
    /// Its mark is this far from its prey, any way round, and this far short of a wall
    /// between; it tries this many places.
    pub around: f32,
    pub short_of_wall: f32,
    pub tries: u32,
    /// Never this near whoever sent it, nor with anything this far over its prey.
    pub clear_of_sender: f32,
    pub sky: f32,
    /// The mark closes in over the first of these and stays for the second, then the missile
    /// falls to it from this high, for at most this long.
    pub mark_ticks: (u32, u32),
    pub height: f32,
    pub fall_speed: f32,
    pub fall_ticks: u32,
    /// Its body, and the ball its burst hurts in, pushing away from whoever sent it.
    pub radius: f32,
    pub blast: f32,
    pub hit: HeroHit,
}

/// What a missile is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LobStage {
    Up,
    Gone,
    Marked,
    Down,
}

/// Where a missile is: the shot's `ticks_left` are its stage's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lobbed {
    pub rules: Lob,
    pub stage: LobStage,
    /// Whoever sent it, and where from.
    pub by: Entity,
    pub from: Vec3,
    /// Its prey, a hero by player or an enemy, and where that was as it left.
    pub prey: LobPrey,
    pub last_seen: Vec3,
    /// It marks its prey's own place, if it may.
    pub exact: bool,
    /// The way round its prey it tries first, radians.
    pub turn: f32,
    /// Where it comes down, once marked.
    pub mark: Vec3,
}

/// Who a missile is meant for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LobPrey {
    pub player: Option<usize>,
    pub foe: Option<Entity>,
}

impl Lob {
    /// Whether nothing is over `at` as high as its missiles need.
    pub fn open_sky(&self, at: Vec3, world: &dyn CollisionWorld) -> bool {
        world
            .cast_ray(at + Vec3::Y * 0.5, Vec3::Y * self.sky)
            .is_none()
    }
}

impl Lobbed {
    /// Where its prey is now, or was last.
    fn prey(&self, heroes: &[HeroView], enemies: &[EnemyView]) -> Vec3 {
        let LobPrey { player, foe } = self.prey;
        let foe = foe.and_then(|foe| {
            let foe = enemies.iter().find(|enemy| enemy.entity == foe)?;
            foe.alive.then_some(foe.position)
        });
        let hero = || {
            let hero = heroes.iter().find(|hero| Some(hero.player) == player)?;
            hero.alive.then_some(hero.position)
        };
        foe.or_else(hero).unwrap_or(self.last_seen)
    }

    /// Where it comes down (`strider_missile_mark`): on its prey's own place, or round it,
    /// under open sky and clear of whoever sent it; nowhere if none of its tries is.
    fn find_mark(&self, prey: Vec3, world: &dyn CollisionWorld) -> Option<Vec3> {
        /// How high it looks from, over a step or a kerb.
        const KNEE: f32 = 0.5;
        /// Each try is this far round from the one before: three eighths of a turn goes
        /// through all eight.
        const ROUND: f32 = std::f32::consts::TAU * 3.0 / 8.0;
        let rules = &self.rules;
        let lands = |at: Vec3| {
            let clear = flat(at - self.from).length() >= rules.clear_of_sender;
            if !clear || !rules.open_sky(at, world) {
                return None;
            }
            let down = Vec3::NEG_Y * rules.height;
            let ground = world.cast_ray(at + Vec3::Y * KNEE, down)?;
            Some(at + Vec3::Y * KNEE + down * ground.fraction)
        };
        if self.exact
            && let Some(mark) = lands(prey)
        {
            return Some(mark);
        }
        (0..rules.tries).find_map(|attempt| {
            let way = facing(self.turn + ROUND * attempt as f32);
            let far = world
                .cast_ray(prey + Vec3::Y * KNEE, way * rules.around)
                .map_or(rules.around, |wall| {
                    (wall.fraction * rules.around - rules.short_of_wall).max(0.0)
                });
            lands(prey + way * far)
        })
    }
}

impl ShotMotion {
    pub fn new(position: Vec3, velocity: Vec3, def: &ShotDef) -> Self {
        Self {
            position,
            velocity,
            radius: def.radius,
            gravity: def.gravity,
            ticks_left: def.life_ticks,
            hit: def.hit,
            turned: None,
            anyone: None,
            anchor: None,
            tail: None,
            bar: None,
            lob: None,
            struck: 0,
            struck_foe: false,
        }
    }

    /// A beam from `hand`, its tip leaving at `velocity`.
    pub fn beam(hand: Vec3, velocity: Vec3, def: &ShotDef) -> Self {
        Self {
            anchor: Some(hand),
            ..Self::new(hand, velocity, def)
        }
    }

    /// A bolt from `from` at `velocity`, its tail leaving `wait` ticks after its tip and
    /// coming no nearer to it than `gap`.
    pub fn bolt(from: Vec3, velocity: Vec3, def: &ShotDef, wait: u32, gap: f32) -> Self {
        Self {
            tail: Some(Tail {
                wait,
                velocity,
                gap,
            }),
            ..Self::beam(from, velocity, def)
        }
    }

    /// An arc from `from` along the ground at `velocity`, no wider than a point yet.
    pub fn bar(from: Vec3, velocity: Vec3, def: &ShotDef, bar: Bar) -> Self {
        Self {
            bar: Some(bar),
            ..Self::beam(from, velocity, def)
        }
    }

    /// A missile from `from` along `way`, sent by `by` after `prey`, last seen at
    /// `last_seen`: marking that one's own place if `exact`, or `turn` round it.
    #[allow(clippy::too_many_arguments)]
    pub fn lob(
        from: Vec3,
        way: Vec3,
        rules: &Lob,
        by: Entity,
        prey: LobPrey,
        last_seen: Vec3,
        exact: bool,
        turn: f32,
    ) -> Self {
        let def = ShotDef {
            speed: rules.speed,
            radius: rules.radius,
            life_ticks: rules.up_ticks,
            hit: rules.hit,
            gravity: 0.0,
        };
        Self {
            lob: Some(Lobbed {
                rules: *rules,
                stage: LobStage::Up,
                by,
                from,
                prey,
                last_seen,
                exact,
                turn,
                mark: last_seen,
            }),
            ..Self::new(from, way * rules.speed, &def)
        }
    }

    /// The point of the shot nearest `to`: a beam's along its line, a ball's its middle.
    pub fn nearest(&self, to: Vec3) -> Vec3 {
        let Some(hand) = self.anchor else {
            return self.position;
        };
        let line = self.position - hand;
        let along = line.length_squared();
        if along <= f32::EPSILON {
            return hand;
        }
        hand + line * ((to - hand).dot(line) / along).clamp(0.0, 1.0)
    }
}

/// What a beam did in a tick.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BeamStep {
    pub hits: Vec<HeroStrike>,
    pub foe_hits: Vec<EnemyStrike>,
    /// Its time is out.
    pub over: bool,
    /// It burst where it now is (a missile).
    pub burst: bool,
}

/// How a shot ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShotEnd {
    Hero(HeroStrike),
    Enemy(EnemyStrike),
    /// It hit something solid, where it now is.
    Wall,
    /// It flew its time out.
    Fizzled,
}

/// One tick of a shot: `None` while it flies on.
pub fn step(
    shot: &mut ShotMotion,
    heroes: &[HeroView],
    hero_shape: &HeroShape,
    enemies: &[EnemyView],
    world: &dyn CollisionWorld,
) -> Option<ShotEnd> {
    shot.velocity.y -= shot.gravity * TICK;
    let motion = shot.velocity * TICK;
    let wall = world.cast_sphere(shot.radius, shot.position, motion);
    shot.position += motion * wall.map_or(1.0, |hit| hit.fraction);
    // A tick's flight is shorter than a body is wide, so testing where it got to misses no
    // one.
    if let Some(shooter) = shot.turned.or(shot.anyone) {
        let struck = enemies.iter().find(|enemy| {
            enemy.entity != shooter && enemy.alive && enemy.distance(shot.position) <= shot.radius
        });
        if let Some(enemy) = struck {
            return Some(ShotEnd::Enemy(EnemyStrike {
                target: enemy.entity,
                by: shooter,
                damage: shot.hit.damage as f32,
                push: flat(knockback(shot.velocity, &shot.hit)),
            }));
        }
    }
    for hero in heroes
        .iter()
        .filter(|hero| hero.alive && (shot.turned.is_none() || shot.anyone.is_some()))
    {
        if hero_shape.distance(hero.position, shot.position) <= shot.radius {
            return Some(ShotEnd::Hero(HeroStrike {
                player: hero.player,
                damage: shot.hit.damage,
                knockback: knockback(shot.velocity, &shot.hit),
            }));
        }
    }
    if wall.is_some() {
        return Some(ShotEnd::Wall);
    }
    shot.ticks_left = shot.ticks_left.saturating_sub(1);
    (shot.ticks_left == 0).then_some(ShotEnd::Fizzled)
}

/// What a beam gives a Refractor that catches it (`rac_combat::weapons::catch_beam`): its
/// caster's damage record's byte +0x16, 2 for every beamer in Veldin's images (`weapons.md`,
/// "The Refractor"). Only beamers cast beams here.
pub const BEAM_CHARGE: f32 = 2.0;

/// One tick of a beam: its tip moves on to the world, stopping there, and its line hurts
/// each hero it crosses once, or, fired at another enemy, the first enemy but its caster.
/// A Refractor that caught it this tick puts its tip at `cut`, where it entered the
/// Refractor's sphere, and it keeps its velocity, to be cut again next tick.
pub fn step_beam(
    beam: &mut ShotMotion,
    heroes: &[HeroView],
    hero_shape: &HeroShape,
    enemies: &[EnemyView],
    world: &dyn CollisionWorld,
    cut: Option<Vec3>,
) -> BeamStep {
    let mut step = BeamStep::default();
    let motion = beam.velocity * TICK;
    if let Some(at) = cut {
        beam.position = at;
    } else if motion != Vec3::ZERO {
        // The game lays the tip where its line meets the ground; it stays there.
        if let Some(wall) = world.cast_sphere(BEAM_TIP, beam.position, motion) {
            beam.position += motion * wall.fraction;
            beam.velocity = Vec3::ZERO;
        } else {
            beam.position += motion;
        }
    }
    // A bolt lying where it stopped still pushes the way it flew.
    let way = beam.tail.map_or(beam.velocity, |tail| tail.velocity);
    if let (Some(hand), Some(tail)) = (&mut beam.anchor, &mut beam.tail) {
        if tail.wait > 0 {
            tail.wait -= 1;
        } else {
            let left = hand.distance(beam.position) - tail.gap;
            let step = tail.velocity * TICK;
            *hand += step.clamp_length_max(left.max(0.0));
        }
    }
    hurt_along(beam, way, heroes, hero_shape, enemies, &mut step);
    beam.ticks_left = beam.ticks_left.saturating_sub(1);
    step.over = beam.ticks_left == 0;
    step
}

/// One tick of an arc: on, through anything solid, hurting what its line crosses as a beam's
/// does, then wider.
pub fn step_bar(
    arc: &mut ShotMotion,
    heroes: &[HeroView],
    hero_shape: &HeroShape,
    enemies: &[EnemyView],
) -> BeamStep {
    let mut step = BeamStep::default();
    let (Some(end), Some(bar)) = (arc.anchor, arc.bar) else {
        step.over = true;
        return step;
    };
    let motion = arc.velocity * TICK;
    arc.anchor = Some(end + motion);
    arc.position += motion;
    let velocity = arc.velocity;
    hurt_along(arc, velocity, heroes, hero_shape, enemies, &mut step);
    let middle = (end + motion).midpoint(arc.position);
    let half = (end + motion).distance(arc.position) / 2.0;
    let way = flat(arc.velocity).normalize_or_zero();
    let across = Vec3::new(-way.z, 0.0, way.x) * (half + bar.widens * TICK).min(bar.most);
    arc.anchor = Some(middle - across);
    arc.position = middle + across;
    arc.ticks_left = arc.ticks_left.saturating_sub(1);
    step.over = arc.ticks_left == 0;
    step
}

/// One tick of a missile: up, out of sight, over its mark and down on it, bursting on the
/// first thing it meets. It falls straight down, past a holo shield, which stands upright.
pub fn step_lob(
    shot: &mut ShotMotion,
    heroes: &[HeroView],
    hero_shape: &HeroShape,
    enemies: &[EnemyView],
    world: &dyn CollisionWorld,
) -> BeamStep {
    let mut step = BeamStep::default();
    let Some(mut lob) = shot.lob else {
        step.over = true;
        return step;
    };
    let rules = lob.rules;
    let motion = shot.velocity * TICK;
    shot.ticks_left = shot.ticks_left.saturating_sub(1);
    let ends = shot.ticks_left == 0;
    match lob.stage {
        LobStage::Up => {
            shot.position += motion;
            if ends {
                lob.stage = LobStage::Gone;
                shot.velocity = Vec3::ZERO;
                shot.ticks_left = rules.gone_ticks;
            }
        }
        LobStage::Gone if ends => {
            let prey = lob.prey(heroes, enemies);
            match lob.find_mark(prey, world) {
                Some(mark) => {
                    lob.stage = LobStage::Marked;
                    lob.mark = mark;
                    shot.position = mark + Vec3::Y * rules.height;
                    shot.ticks_left = rules.mark_ticks.0 + rules.mark_ticks.1;
                }
                None => step.over = true,
            }
        }
        LobStage::Marked if ends => {
            lob.stage = LobStage::Down;
            shot.velocity = Vec3::NEG_Y * rules.fall_speed;
            shot.ticks_left = rules.fall_ticks;
        }
        LobStage::Gone | LobStage::Marked => {}
        LobStage::Down => {
            let ground = world.cast_ray(shot.position, motion);
            shot.position += motion * ground.map_or(1.0, |hit| hit.fraction);
            let turned = shot.turned;
            let foes = || {
                enemies
                    .iter()
                    .filter(move |enemy| enemy.alive && turned.is_some_and(|by| by != enemy.entity))
            };
            let prey = || {
                heroes
                    .iter()
                    .filter(move |hero| hero.alive && turned.is_none())
            };
            let at = shot.position;
            let met = foes().any(|enemy| enemy.distance(at) <= rules.radius)
                || prey().any(|hero| hero_shape.distance(hero.position, at) <= rules.radius);
            if ground.is_some() || met {
                step.burst = true;
                step.over = true;
                let push = knockback(flat(at - lob.from), &rules.hit);
                for hero in prey() {
                    if hero_shape.distance(hero.position, at) <= rules.blast {
                        step.hits.push(HeroStrike {
                            player: hero.player,
                            damage: rules.hit.damage,
                            knockback: push,
                        });
                    }
                }
                for enemy in foes() {
                    if enemy.distance(at) <= rules.blast {
                        step.foe_hits.push(EnemyStrike {
                            target: enemy.entity,
                            by: lob.by,
                            damage: rules.hit.damage as f32,
                            push: flat(push),
                        });
                    }
                }
            }
            step.over |= ends;
        }
    }
    shot.lob = Some(lob);
    step
}

/// Hurts each hero a shot's line crosses once, or, fired at another enemy, the first enemy
/// but its caster, pushing them along `way`.
fn hurt_along(
    beam: &mut ShotMotion,
    way: Vec3,
    heroes: &[HeroView],
    hero_shape: &HeroShape,
    enemies: &[EnemyView],
    step: &mut BeamStep,
) {
    let push = flat(knockback(way, &beam.hit));
    if let Some(caster) = beam.turned {
        if !beam.struck_foe
            && let Some(enemy) = enemies.iter().find(|enemy| {
                enemy.entity != caster
                    && enemy.alive
                    && enemy.distance(beam.nearest(enemy.centre())) <= beam.radius
            })
        {
            beam.struck_foe = true;
            step.foe_hits.push(EnemyStrike {
                target: enemy.entity,
                by: caster,
                damage: beam.hit.damage as f32,
                push,
            });
        }
    } else {
        for hero in heroes.iter().filter(|hero| hero.alive) {
            let bit = 1u32 << (hero.player % 32);
            let near = beam.nearest(hero_shape.centre(hero.position));
            if beam.struck & bit != 0 || hero_shape.distance(hero.position, near) > beam.radius {
                continue;
            }
            beam.struck |= bit;
            step.hits.push(HeroStrike {
                player: hero.player,
                damage: beam.hit.damage,
                knockback: knockback(way, &beam.hit),
            });
        }
    }
}

/// The ball a beam's tip is tested as against the world.
const BEAM_TIP: f32 = 0.05;

#[cfg(test)]
mod tests {
    use super::*;
    use rac_hero::{BodyPlacement, Collider, ParryWorld};

    const SHAPE: HeroShape = HeroShape {
        radius: 0.45,
        bottom: 0.5,
        top: 1.05,
    };

    fn shot(velocity: Vec3) -> ShotMotion {
        ShotMotion::new(
            Vec3::new(0.0, 1.0, 0.0),
            velocity,
            &ShotDef {
                speed: velocity.length(),
                radius: 0.2,
                life_ticks: 30,
                hit: HeroHit {
                    damage: 1,
                    knockback: 5.0,
                    lift: 3.0,
                },
                gravity: 0.0,
            },
        )
    }

    fn fly(shot: &mut ShotMotion, heroes: &[HeroView], world: &ParryWorld) -> (u32, ShotEnd) {
        for tick in 1..1000 {
            if let Some(end) = step(shot, heroes, &SHAPE, &[], world) {
                return (tick, end);
            }
        }
        panic!("the shot never ended");
    }

    #[test]
    fn a_shot_hits_the_hero_in_its_path_and_knocks_him_along_it() {
        let world = ParryWorld::new(&[]);
        let hero = HeroView {
            player: 1,
            position: Vec3::new(0.0, 0.0, -5.0),
            alive: true,
            ..default()
        };
        let mut shot = shot(Vec3::new(0.0, 0.0, -12.0));
        let (ticks, end) = fly(&mut shot, &[hero], &world);
        // 5 u less his and its radii, at 0.2 u a tick.
        assert!((21..=23).contains(&ticks), "{ticks}");
        let ShotEnd::Hero(strike) = end else {
            panic!("{end:?}")
        };
        assert_eq!(strike.player, 1);
        assert_eq!(strike.knockback, Vec3::new(0.0, 3.0, -5.0));
    }

    #[test]
    fn a_lobbed_shot_falls_on_its_arc_onto_the_hero() {
        let world = ParryWorld::new(&[]);
        let hero = HeroView {
            player: 0,
            position: Vec3::new(0.0, 0.0, -6.0),
            alive: true,
            ..default()
        };
        // Up 6 u/s, along 6 u/s under 12 u/s²: back to its height 1 s later, 6 u on, at
        // the hero's knees.
        let mut shot = shot(Vec3::new(0.0, 6.0, -6.0));
        shot.gravity = 12.0;
        shot.ticks_left = 120;
        let mut highest: f32 = 0.0;
        let mut end = None;
        for _ in 0..120 {
            end = step(&mut shot, &[hero], &SHAPE, &[], &world);
            highest = highest.max(shot.position.y);
            if end.is_some() {
                break;
            }
        }
        assert!(matches!(end, Some(ShotEnd::Hero(_))), "{end:?}");
        // 1 u up, then 6²/(2·12) = 1.5 u higher.
        assert!((2.4..2.6).contains(&highest), "{highest}");
    }

    #[test]
    fn a_shot_passes_a_dead_hero_and_stops_at_a_wall() {
        let world = ParryWorld::new(&[BodyPlacement::fixed(
            Collider::Cuboid {
                half_extents: Vec3::new(2.0, 2.0, 0.5),
            },
            Vec3::new(0.0, 1.0, -5.5),
            Quat::IDENTITY,
        )]);
        let hero = HeroView {
            player: 0,
            position: Vec3::new(0.0, 0.0, -3.0),
            alive: false,
            ..default()
        };
        let mut shot = shot(Vec3::new(0.0, 0.0, -12.0));
        let (_, end) = fly(&mut shot, &[hero], &world);
        assert_eq!(end, ShotEnd::Wall);
        assert!((shot.position.z - -4.8).abs() < 1e-3, "{}", shot.position);
    }

    #[test]
    fn a_shot_at_another_enemy_passes_the_hero_and_its_shooter() {
        let world = ParryWorld::new(&[]);
        let shooter = Entity::from_raw_u32(1).unwrap();
        let foe = Entity::from_raw_u32(2).unwrap();
        let body = |entity, z| EnemyView {
            entity,
            position: Vec3::new(0.0, 0.0, z),
            radius: 0.5,
            height: 1.3,
            alive: true,
            infected: entity == shooter,
            ally: false,
            waiting: None,
            group: None,
            squad: None,
            crowds: true,
            volleying: None,
            alarmed: false,
            has_turn: false,
        };
        let enemies = [body(shooter, 0.0), body(foe, -6.0)];
        let hero = HeroView {
            player: 0,
            position: Vec3::new(0.0, 0.0, -3.0),
            alive: true,
            ..default()
        };
        let mut shot = shot(Vec3::new(0.0, 0.0, -12.0));
        shot.turned = Some(shooter);
        let end = (0..60)
            .find_map(|_| step(&mut shot, &[hero], &SHAPE, &enemies, &world))
            .expect("the shot never ended");
        assert_eq!(
            end,
            ShotEnd::Enemy(EnemyStrike {
                target: foe,
                by: shooter,
                damage: 1.0,
                push: Vec3::new(0.0, 0.0, -5.0),
            })
        );
        assert!((shot.position.z - -5.3).abs() < 0.25, "{}", shot.position);
    }

    #[test]
    fn a_beam_grows_to_the_ground_and_hurts_the_hero_on_its_line_once() {
        let world = ParryWorld::new(&[BodyPlacement::fixed(
            Collider::Cuboid {
                half_extents: Vec3::new(20.0, 0.5, 20.0),
            },
            Vec3::new(0.0, -0.5, 0.0),
            Quat::IDENTITY,
        )]);
        let hero = HeroView {
            player: 0,
            position: Vec3::new(0.0, 0.0, -2.0),
            alive: true,
            ..default()
        };
        // From 2.2 u up toward the ground 6 u ahead, at 15 u/s.
        let hand = Vec3::new(0.0, 2.2, 0.0);
        let way = (Vec3::new(0.0, 0.0, -6.0) - hand).normalize();
        let mut beam = ShotMotion::beam(hand, way * 15.0, &shot(Vec3::ZERO).hit_def());
        let mut hits = 0;
        let mut over = None;
        for tick in 1..=60 {
            let step = step_beam(&mut beam, &[hero], &SHAPE, &[], &world, None);
            hits += step.hits.len();
            if step.over {
                over = Some(tick);
                break;
            }
        }
        assert_eq!(hits, 1);
        assert_eq!(over, Some(30));
        // It lies on the ground where its line meets it, and stays.
        assert!(beam.position.y.abs() < 0.1, "{}", beam.position);
        assert!((beam.position.z - -6.0).abs() < 0.2, "{}", beam.position);
        assert_eq!(beam.velocity, Vec3::ZERO);
    }

    #[test]
    fn a_bolt_lets_go_of_its_gun_and_lies_where_it_stops() {
        let wall = BodyPlacement::fixed(
            Collider::Cuboid {
                half_extents: Vec3::new(5.0, 5.0, 0.5),
            },
            Vec3::new(0.0, 1.0, -20.5),
            Quat::IDENTITY,
        );
        let world = ParryWorld::new(&[wall]);
        let mut def = shot(Vec3::ZERO).hit_def();
        def.life_ticks = 80;
        let from = Vec3::new(0.0, 1.0, 0.0);
        let mut bolt = ShotMotion::bolt(from, Vec3::NEG_Z * 45.0, &def, 10, 2.5);
        let mut tick = |heroes: &[HeroView]| {
            let step = step_beam(&mut bolt, heroes, &SHAPE, &[], &world, None);
            let tail = bolt.anchor.expect("its tail");
            (step, tail, bolt.position)
        };
        for _ in 0..10 {
            let (_, tail, _) = tick(&[]);
            assert_eq!(tail, from, "its tail is still at the gun");
        }
        let (_, tail, tip) = tick(&[]);
        assert!((tip.z - -8.25).abs() < 1e-3, "{tip}");
        assert!((tail.z - -0.75).abs() < 1e-3, "{tail}");
        for _ in 11..60 {
            tick(&[]);
        }
        // Its tip at the wall and its tail 2.5 u behind, it hurts a hero who walks into it,
        // once, pushing him the way it flew.
        let hero = HeroView {
            player: 0,
            position: Vec3::new(0.0, 0.0, -18.5),
            alive: true,
            ..default()
        };
        let mut hits = Vec::new();
        let mut over = None;
        for t in 61..=90 {
            let (step, tail, tip) = tick(&[hero]);
            assert!((tip.z - -19.95).abs() < 0.02, "{tip}");
            assert!((tail.distance(tip) - 2.5).abs() < 1e-3, "{tail}");
            hits.extend(step.hits);
            if step.over {
                over = Some(t);
                break;
            }
        }
        assert_eq!(hits.len(), 1);
        assert!(hits[0].knockback.z < 0.0, "{:?}", hits[0]);
        assert_eq!(over, Some(80));
    }

    #[test]
    fn a_beam_misses_a_hero_beside_its_line() {
        let world = ParryWorld::new(&[]);
        let hero = HeroView {
            player: 0,
            position: Vec3::new(3.0, 0.0, -2.0),
            alive: true,
            ..default()
        };
        let mut beam = ShotMotion::beam(
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0, 0.0, -15.0),
            &shot(Vec3::ZERO).hit_def(),
        );
        let hits: usize = (0..30)
            .map(|_| {
                step_beam(&mut beam, &[hero], &SHAPE, &[], &world, None)
                    .hits
                    .len()
            })
            .sum();
        assert_eq!(hits, 0);
    }

    impl ShotMotion {
        fn hit_def(&self) -> ShotDef {
            ShotDef {
                speed: 0.0,
                radius: self.radius,
                life_ticks: self.ticks_left,
                hit: self.hit,
                gravity: self.gravity,
            }
        }
    }

    #[test]
    fn a_shot_that_hits_nothing_fizzles_out() {
        let world = ParryWorld::new(&[]);
        let mut shot = shot(Vec3::new(12.0, 0.0, 0.0));
        assert_eq!(fly(&mut shot, &[], &world), (30, ShotEnd::Fizzled));
    }
}
