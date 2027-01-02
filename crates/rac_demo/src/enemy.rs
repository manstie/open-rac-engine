//! The demo's enemies (PLAN.md P1.11): a melee charger and a ranged shooter, with numbers
//! of their own (`assets/enemies.ron`), not read from any game.
//!
//! - [`brain::step`] is an enemy's whole behaviour as one pure function. [`EnemyPlugin`]
//!   runs it for every [`Enemy`] each tick after the world moves and before the heroes do,
//!   so its hits ([`rac_hero::HurtHero`]) land that tick, and so it sees the guns' hits of
//!   this tick and the wrench's of the last in a fixed order.
//! - Enemies are targets like the melee yard's (`rac_combat`): the wrench and guns hit
//!   their hurtbox, each hit makes them reel, and the last kills them. Dead, they drop
//!   bolts, nanotech and ammo ([`crate::drops`]), and a while later come back at home.
//! - The shooter's shots, and the beams of UYA's beamer, are [`EnemyShot`]s.
//! - UYA's rangers ([`ranger`]) are enemies on the heroes' side: the others fight them as
//!   they do the heroes, and the heroes' weapons pass them by.
//! - Infected by the Infector, an enemy fights the others, and they fight back: their hits
//!   on each other ([`FoeHits`]) land at the start of the next tick, and an enemy killed so
//!   drops what it would for a hero, without his XP.

pub mod arcer;
pub mod boss;
pub mod brain;
pub mod bruiser;
pub mod crawler;
pub mod def;
pub mod drone;
pub mod dropship;
pub mod flock;
pub mod gnome;
pub mod grunt;
pub mod guard;
pub mod gunboat;
pub mod heavy;
mod looks;
pub mod lurker;
pub mod marauder;
pub mod picket;
pub mod plant;
pub mod ranger;
pub mod shot;
pub mod sparker;
pub mod stinger;
pub mod strider;
pub mod thrower;
pub mod trooper;

use bevy::{ecs::entity::EntityHashMap, prelude::*};
use rac_combat::pickups::{self, BoltBank, BoltMultiplier, PickupTuning};
use rac_combat::{
    Afflicted, Affliction, Armory, Arsenal, Destroyed, Hitpoints, Hostile, Hurtbox, KillXp, Struck,
    target_bundle,
    weapons::{block_shot, catch_beam, refractor_up},
};
use rac_hero::{AimTarget, CollisionScene, Hero, HeroBody, HeroTuning, HurtHero};
use rac_sim::{
    PreviousSimTransform, RetireExt, RollbackApp, SimId, SimMessageReader, SimRng, SimSet,
    SimTransform, not_resimulating,
};

use crate::DemoEntity;
use crate::drops;
use crate::sync::Absent;
use brain::{EnemyMotion, EnemyState, EnemyStrike, EnemyView, HeroShape, HeroView, Surroundings};
use def::{Attack, Bestiary, EnemyDef, EnemyKind};
use shot::{ShotEnd, ShotMotion};

pub use looks::{
    ArmModel, EnemyLooks, EnemyModel, EnemyModels, HeldModel, HeldUntil, ModelPart, RiderModel,
};

/// An enemy of a kind; what it is doing is in its [`EnemyBody`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[require(SimTransform, SimId)]
pub struct Enemy {
    pub kind: EnemyKind,
}

#[derive(Component, Debug, Clone, PartialEq)]
pub struct EnemyBody(pub EnemyMotion);

/// A shot an enemy fired.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(SimTransform, SimId)]
pub struct EnemyShot(pub ShotMotion);

/// Where a shot ended, for the few ticks it shows.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(SimTransform, SimId)]
pub struct ShotBurst {
    pub ticks_left: u32,
}

/// How long a shot's burst shows.
pub const BURST_TICKS: u32 = 10;

/// The enemies' hits on each other, landing at the start of the next tick.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct FoeHits(pub Vec<EnemyStrike>);

/// Runs the enemies and their shots in the simulation, and, once [`EnemyLooks`] exist,
/// shows them. Their drops are `rac_combat`'s pickups, which `rac_combat::CombatPlugin`
/// moves.
pub struct EnemyPlugin;

impl Plugin for EnemyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bestiary>()
            .init_resource::<EnemyModels>()
            .init_resource::<FoeHits>()
            .roll_back_component::<EnemyBody>()
            .roll_back_component::<EnemyShot>()
            .roll_back_component::<ShotBurst>()
            .roll_back_resource::<FoeHits>()
            .add_systems(
                FixedUpdate,
                (run_enemies, fly_shots)
                    .chain()
                    .after(SimSet::World)
                    .before(SimSet::Hero),
            )
            .add_systems(FixedUpdate, fade_bursts.in_set(SimSet::Particles))
            .add_systems(
                FixedUpdate,
                looks::play_enemy_rigs
                    .in_set(SimSet::Particles)
                    .run_if(not_resimulating),
            )
            .add_systems(
                Update,
                (
                    looks::dress,
                    looks::pose_enemies,
                    looks::shrink_bursts,
                    looks::stretch_beams,
                    looks::show_lobs,
                    looks::place_blades,
                    looks::wear_jetpacks,
                    looks::show_pieces,
                )
                    .run_if(resource_exists::<EnemyLooks>),
            );
    }
}

/// What a new enemy needs, standing at `home` facing `yaw`, to walk round `patrol`. In a
/// `group` it waits out of play for a dropship (a dropship's group is its cargo) or a boss
/// (whose group is its first wave, and the next number its second), or for one that `calls`
/// it to die; it, and a dropship, are out of reach from their first tick. Those that `calls`
/// the same group are a squad.
pub fn enemy_bundle(
    kind: EnemyKind,
    def: &EnemyDef,
    home: Vec3,
    yaw: f32,
    patrol: Vec<Vec3>,
    group: Option<u8>,
    calls: Option<u8>,
) -> impl Bundle {
    let motion = EnemyMotion::new(home, yaw, patrol)
        .in_group(group)
        .calling(calls);
    (
        Enemy { kind },
        hurtbox(def),
        Hostile,
        KillXp(def.kill_xp),
        SimTransform::from_translation(home).with_rotation(motion.rotation()),
        EnemyBody(motion),
    )
}

/// What puts an enemy within reach of the heroes' wrench, guns and lock-on. An ally
/// ([`EnemyDef::ally`]) goes without: whoever spawns [`enemy_bundle`] takes them off it.
pub type InReach = (Hurtbox, AimTarget, Hostile);

/// Brings an enemy into play, its hit points full, within the heroes' reach unless it is on
/// their side.
fn bring_in(commands: &mut Commands, entity: Entity, hitpoints: &mut Hitpoints, def: &EnemyDef) {
    *hitpoints = Hitpoints::full(def.hitpoints);
    if !def.ally {
        commands.entity(entity).insert((hurtbox(def), Hostile));
    }
}

/// What the wrench and guns hit and aim at, and its hit points.
fn hurtbox(def: &EnemyDef) -> impl Bundle {
    target_bundle(def.radius + 0.1, def.height / 2.0, def.hitpoints)
}

/// The heroes enemies can see: not those of players away from a state-sync game.
type SeenHeroes<'w, 's> = Query<'w, 's, (&'static Hero, &'static HeroBody), Without<Absent>>;

fn hero_views(heroes: &SeenHeroes) -> Vec<HeroView> {
    let mut views: Vec<HeroView> = heroes
        .iter()
        .map(|(hero, body)| HeroView::of(hero.player, &body.0))
        .collect();
    views.sort_by_key(|view| view.player);
    views
}

/// Every enemy, in `SimId` order.
fn enemy_views(
    bestiary: &Bestiary,
    enemies: &Query<(Entity, &SimId, &Enemy, &EnemyBody)>,
) -> Vec<EnemyView> {
    let mut views: Vec<(SimId, EnemyView)> = enemies
        .iter()
        .map(|(entity, id, enemy, body)| {
            (
                *id,
                EnemyView::of(entity, &body.0, bestiary.get(enemy.kind)),
            )
        })
        .collect();
    views.sort_by_key(|(id, _)| *id);
    views.into_iter().map(|(_, view)| view).collect()
}

type EnemyItem<'a> = (
    Entity,
    &'a SimId,
    &'a Enemy,
    &'a mut EnemyBody,
    &'a mut Hitpoints,
    &'a mut SimTransform,
    &'a mut PreviousSimTransform,
);

/// Takes this tick's hits and kills, the enemies' on each other from the last tick among
/// them, then steps every enemy in `SimId` order, so every peer draws the same random
/// numbers.
#[allow(clippy::too_many_arguments)]
fn run_enemies(
    bestiary: Res<Bestiary>,
    pickup_tuning: Res<PickupTuning>,
    hero_tuning: Res<HeroTuning>,
    scene: Res<CollisionScene>,
    mut rng: ResMut<SimRng>,
    mut bank: ResMut<BoltBank>,
    mut foe_hits: ResMut<FoeHits>,
    mut struck: SimMessageReader<Struck>,
    mut destroyed: SimMessageReader<Destroyed>,
    mut afflicted: SimMessageReader<Afflicted>,
    heroes: SeenHeroes,
    doublers: Query<(&Hero, &BoltMultiplier)>,
    mut enemies: Query<EnemyItem>,
    mut hurt: MessageWriter<HurtHero>,
    mut commands: Commands,
) {
    let views = hero_views(&heroes);
    let shape = HeroShape::from_profile(&hero_tuning.0.body);
    let mut enemies: Vec<_> = enemies.iter_mut().collect();
    enemies.sort_by_key(|(_, id, ..)| **id);
    let order: EntityHashMap<usize> = enemies
        .iter()
        .enumerate()
        .map(|(i, (entity, ..))| (*entity, i))
        .collect();

    for hit in struck.read() {
        if let Some(&i) = order.get(&hit.target) {
            let def = bestiary.get(enemies[i].2.kind);
            brain::struck(&mut enemies[i].3.0, def, hit.player, hit.damage, hit.push);
        }
    }
    // Killed by another enemy, or by a hero below.
    let mut fallen = Vec::new();
    for hit in std::mem::take(&mut foe_hits.0) {
        let Some(&i) = order.get(&hit.target) else {
            continue;
        };
        let (_, _, enemy, body, hitpoints, ..) = &mut enemies[i];
        if !body.0.is_alive() || hitpoints.current <= 0.0 {
            continue;
        }
        let def = bestiary.get(enemy.kind);
        brain::struck_by(&mut body.0, def, hit.by, hit.damage, hit.push);
        hitpoints.current = (hitpoints.current - hit.damage).max(0.0);
        if hitpoints.current <= 0.0 {
            fallen.push((i, None));
        }
    }
    // Frozen, it pays its XP to the gun and no bolts (0x304A18). Those, the swallowed and the
    // sucked in don't go on as a torso.
    let mut frozen = Vec::new();
    let mut taken = Vec::new();
    for afflict in afflicted.read() {
        let Some(&i) = order.get(&afflict.target) else {
            continue;
        };
        let def = bestiary.get(enemies[i].2.kind);
        brain::afflict(&mut enemies[i].3.0, def, afflict.affliction);
        match afflict.affliction {
            Affliction::Frozen => {
                frozen.push(i);
                taken.push(i);
            }
            Affliction::Swallowed { .. } | Affliction::Sucked => taken.push(i),
            Affliction::Infected { .. } | Affliction::Duck => {}
        }
        // A duck is no longer an enemy for the guns that take only enemies.
        if afflict.affliction == Affliction::Duck {
            commands.entity(enemies[i].0).remove::<Hostile>();
        }
    }
    fallen.extend(destroyed.read().filter_map(|kill| {
        let i = *order.get(&kill.target)?;
        Some((i, Some(kill.player)))
    }));
    let mut reliefs = Vec::new();
    for (i, killer) in fallen {
        let (entity, _, enemy, body, hitpoints, ..) = &mut enemies[i];
        let def = bestiary.get(enemy.kind);
        if !taken.contains(&i)
            && let Some(torso) = brain::goes_on(&mut body.0, def)
        {
            // One comes in for it now, not as the torso dies.
            reliefs.extend(body.0.calls);
            hitpoints.current = def.hitpoints * torso.health;
            let height = torso.middle;
            let radius = def.radius + 0.1;
            commands
                .entity(*entity)
                .insert((Hurtbox { radius, height }, AimTarget { height }));
            continue;
        }
        if !brain::killed(&mut body.0, def) {
            continue;
        }
        if !brain::went_on(&body.0) {
            reliefs.extend(body.0.calls);
        }
        // Out of reach of the wrench, guns and lock-on until it comes back.
        commands.entity(*entity).remove::<(Hurtbox, AimTarget)>();
        if frozen.contains(&i) {
            continue;
        }
        let at = body.0.position + Vec3::Y * (def.height / 2.0);
        // A hero's kill pays his doubling (`moby_killed`).
        let doubled = doublers
            .iter()
            .find(|(hero, _)| Some(hero.player) == killer)
            .map(|(_, doubled)| *doubled)
            .unwrap_or_default();
        let kinds = drops::drops(&def.drops, &doubled, &mut bank, &mut rng);
        pickups::spawn(
            &mut commands,
            pickups::scatter(at, kinds, &pickup_tuning, &mut rng),
        );
    }

    let others: Vec<EnemyView> = enemies
        .iter()
        .map(|(entity, _, enemy, body, ..)| {
            EnemyView::of(*entity, &body.0, bestiary.get(enemy.kind))
        })
        .collect();
    let mut drops = Vec::new();
    let mut wakes = Vec::new();
    for (entity, _, enemy, body, hitpoints, transform, previous) in &mut enemies {
        let def = bestiary.get(enemy.kind);
        let around = Surroundings {
            heroes: &views,
            hero_shape: shape,
            me: *entity,
            enemies: &others,
            gravity: bestiary.gravity,
            world: &scene.0,
        };
        let outcome = brain::step(&mut body.0, def, &around, &mut rng);
        foe_hits.0.extend(outcome.foe_hits);
        drops.extend(outcome.drops);
        wakes.extend(outcome.wakes);
        if outcome.vanished && def.bursts {
            burst(
                &mut commands,
                body.0.position + Vec3::Y * (def.height / 2.0),
            );
        }
        if outcome.hidden {
            commands.entity(*entity).remove::<InReach>();
        }
        if outcome.shown {
            bring_in(&mut commands, *entity, hitpoints, def);
        }
        for strike in outcome.hits {
            hurt.write(HurtHero {
                player: strike.player,
                damage: strike.damage,
                knockback: strike.knockback,
            });
        }
        for shot in outcome.shots {
            commands.spawn((
                Name::new("enemy shot"),
                DemoEntity,
                EnemyShot(shot),
                shot_transform(&shot),
            ));
        }
        // Back as cargo, or parked, it stays out of reach until it is let out or sent.
        let waits = body.0.group.is_some() && def.boss().is_none();
        if outcome.respawned && !waits && def.dropship().is_none() {
            bring_in(&mut commands, *entity, hitpoints, def);
        }
        transform.translation = body.0.position;
        transform.rotation = body.0.rotation();
        if outcome.respawned {
            previous.0 = **transform;
        }
    }
    // Each let out of its dropship: the first of its group waiting, in `SimId` order.
    for drop in drops {
        let Some((entity, _, enemy, body, hitpoints, transform, previous)) =
            enemies.iter_mut().find(|(_, _, enemy, body, ..)| {
                body.0.group == Some(drop.group)
                    && body.0.state == EnemyState::Waiting
                    && bestiary.get(enemy.kind).dropship().is_none()
            })
        else {
            continue;
        };
        let def = bestiary.get(enemy.kind);
        let Attack::Grunt(rules) = &def.attack else {
            continue;
        };
        if !grunt::drop_out(&mut body.0, rules, drop.at, drop.yaw) {
            continue;
        }
        bring_in(&mut commands, *entity, hitpoints, def);
        transform.translation = body.0.position;
        transform.rotation = body.0.rotation();
        previous.0 = **transform;
    }
    // Each group a boss called: all of it still waiting, in `SimId` order; and for each that
    // died calling one, the first of it.
    let calls = wakes.into_iter().map(|group| (group, usize::MAX));
    let reliefs = reliefs.into_iter().map(|group| (group, 1));
    for (group, mut left) in calls.chain(reliefs) {
        for (entity, _, enemy, body, hitpoints, transform, previous) in &mut enemies {
            let def = bestiary.get(enemy.kind);
            let Attack::Grunt(rules) = &def.attack else {
                continue;
            };
            if left == 0
                || body.0.group != Some(group)
                || !grunt::wake(&mut body.0, rules, &mut rng)
            {
                continue;
            }
            left -= 1;
            bring_in(&mut commands, *entity, hitpoints, def);
            transform.translation = body.0.position;
            transform.rotation = body.0.rotation();
            previous.0 = **transform;
        }
    }
}

/// Where a shot is: a ball's middle, or a beam's hand, turned so its +y runs along it.
fn shot_transform(shot: &ShotMotion) -> SimTransform {
    match shot.anchor {
        Some(hand) => {
            let way = (shot.position - hand)
                .try_normalize()
                .or_else(|| shot.velocity.try_normalize())
                .unwrap_or(Vec3::Y);
            SimTransform {
                translation: hand,
                rotation: Quat::from_rotation_arc(Vec3::Y, way),
            }
        }
        None => SimTransform::from_translation(shot.position),
    }
}

/// Flies the shots, hurting the heroes they hit, or the enemies for one an enemy fired at
/// another. The heroes' holo shields stop them, and a beam's tip.
#[allow(clippy::too_many_arguments)]
fn fly_shots(
    bestiary: Res<Bestiary>,
    hero_tuning: Res<HeroTuning>,
    armory: Res<Armory>,
    scene: Res<CollisionScene>,
    heroes: SeenHeroes,
    enemies: Query<(Entity, &SimId, &Enemy, &EnemyBody)>,
    mut arsenals: Query<(&Hero, &mut Arsenal)>,
    mut shots: Query<(Entity, &SimId, &mut EnemyShot, &mut SimTransform)>,
    mut hurt: MessageWriter<HurtHero>,
    mut foe_hits: ResMut<FoeHits>,
    mut commands: Commands,
) {
    let views = hero_views(&heroes);
    let others = enemy_views(&bestiary, &enemies);
    let shape = HeroShape::from_profile(&hero_tuning.0.body);
    let mut shots: Vec<_> = shots.iter_mut().collect();
    shots.sort_by_key(|(_, id, ..)| **id);
    let mut arsenals: Vec<_> = arsenals.iter_mut().collect();
    arsenals.sort_by_key(|(hero, _)| hero.player);
    // Beams don't hurt a hero with the Refractor up in his hand (`weapons.md`, "The
    // Refractor").
    let unguarded: Vec<_> = views
        .iter()
        .filter(|view| {
            !arsenals
                .iter()
                .any(|(hero, arsenal)| hero.player == view.player && refractor_up(arsenal, &armory))
        })
        .copied()
        .collect();
    for (entity, _, shot, transform) in &mut shots {
        // Nothing stops an arc: a holo shield neither [not read].
        if shot.0.bar.is_some() {
            let step = shot::step_bar(&mut shot.0, &views, &shape, &others);
            **transform = shot_transform(&shot.0);
            for strike in step.hits {
                hurt.write(HurtHero {
                    player: strike.player,
                    damage: strike.damage,
                    knockback: strike.knockback,
                });
            }
            foe_hits.0.extend(step.foe_hits);
            if step.over {
                commands.entity(*entity).retire();
            }
            continue;
        }
        if shot.0.lob.is_some() {
            let step = shot::step_lob(&mut shot.0, &views, &shape, &others, &scene.0);
            **transform = shot_transform(&shot.0);
            for strike in step.hits {
                hurt.write(HurtHero {
                    player: strike.player,
                    damage: strike.damage,
                    knockback: strike.knockback,
                });
            }
            foe_hits.0.extend(step.foe_hits);
            if step.burst {
                burst(&mut commands, shot.0.position);
            }
            if step.over {
                commands.entity(*entity).retire();
            }
            continue;
        }
        let motion = shot.0.velocity * brain::TICK;
        let blocked = arsenals
            .iter_mut()
            .find_map(|(_, arsenal)| block_shot(arsenal, &armory, shot.0.position, motion));
        if let Some(hand) = shot.0.anchor {
            // A shield stops a beam's tip where it meets it; the beam stays.
            if let Some(t) = blocked {
                shot.0.position += motion * t;
                shot.0.velocity = Vec3::ZERO;
            }
            // A Refractor's sphere cuts its line and takes its charge.
            let tip = shot.0.position + motion;
            // Only a beamer's: a bolt has let go of its hand.
            let cut = arsenals
                .iter_mut()
                .filter(|_| shot.0.tail.is_none())
                .find_map(|(_, arsenal)| {
                    catch_beam(arsenal, &armory, hand, tip, shot::BEAM_CHARGE)
                });
            // Nor does the Refractor keep a bolt off him [its update has nothing of it].
            let hurtable = if shot.0.tail.is_some() {
                &views
            } else {
                &unguarded
            };
            let step = shot::step_beam(&mut shot.0, hurtable, &shape, &others, &scene.0, cut);
            **transform = shot_transform(&shot.0);
            for strike in step.hits {
                hurt.write(HurtHero {
                    player: strike.player,
                    damage: strike.damage,
                    knockback: strike.knockback,
                });
            }
            foe_hits.0.extend(step.foe_hits);
            if step.over {
                commands.entity(*entity).retire();
            }
            continue;
        }
        let end = match blocked {
            Some(t) => {
                shot.0.position += motion * t;
                Some(ShotEnd::Wall)
            }
            None => shot::step(&mut shot.0, &views, &shape, &others, &scene.0),
        };
        transform.translation = shot.0.position;
        let Some(end) = end else {
            continue;
        };
        commands.entity(*entity).retire();
        match end {
            ShotEnd::Hero(strike) => {
                hurt.write(HurtHero {
                    player: strike.player,
                    damage: strike.damage,
                    knockback: strike.knockback,
                });
            }
            ShotEnd::Enemy(strike) => foe_hits.0.push(strike),
            ShotEnd::Wall | ShotEnd::Fizzled => {}
        }
        if end != ShotEnd::Fizzled {
            burst(&mut commands, shot.0.position);
        }
    }
}

fn burst(commands: &mut Commands, at: Vec3) {
    commands.spawn((
        Name::new("shot burst"),
        DemoEntity,
        ShotBurst {
            ticks_left: BURST_TICKS,
        },
        SimTransform::from_translation(at),
    ));
}

fn fade_bursts(mut bursts: Query<(Entity, &mut ShotBurst)>, mut commands: Commands) {
    for (entity, mut burst) in &mut bursts {
        burst.ticks_left = burst.ticks_left.saturating_sub(1);
        if burst.ticks_left == 0 {
            commands.entity(entity).retire();
        }
    }
}
