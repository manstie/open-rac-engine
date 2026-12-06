//! The hero's guns (PLAN.md P1.9), after UYA (`docs/research/weapons.md`).
//!
//! - [`Armory`] holds a game's guns as RON definitions: each one's levels, [`FireMode`]
//!   and mods. [`Armory::uya`] is UYA NTSC-U's twenty, [`Armory::dl`] DL NTSC-U's read so far.
//! - An [`Arsenal`] beside a hero holds what he owns: ammo, XP and levels, the gun the fire
//!   button brings out, the quick-select rings ([`ring`]), and what is in his hand.
//! - Each tick, before the heroes move, [`fire::step`] runs every hero's guns and their
//!   shots, and tells his moves what he holds ([`rac_hero::GunHand`]) and whether lock-on
//!   is allowed. Then the hits go through the damage queue: a target takes only its
//!   strongest hit a tick, and none while it recovers from the last. Kills give their
//!   [`KillXp`] to the gun.
//! - The shock and acid mods follow the hits; [`GunEvent`]s tell the game what to show and
//!   play.

pub mod aim;
pub mod arsenal;
pub mod def;
mod ducks;
pub mod fire;
mod grab;
mod hand;
mod refractor;
pub mod ring;
mod seekers;
pub mod shots;
mod thrown;

use bevy::{
    ecs::entity::{EntityHashMap, MapEntities},
    prelude::*,
};
use rac_hero::{CollisionScene, FollowCamera, Health, Hero, HeroBody, HeroTuning, LockOn};
use rac_input::PlayerInputs;
use rac_sim::{SimId, SimRng, SimTransform};

use crate::{CombatTuning, Destroyed, HitReaction, Hitpoints, Hostile, Hurtbox, Struck, position};

pub use aim::GunTarget;
pub use arsenal::{Arsenal, Hand, Landing, LevelUp, OwnedGun, Sights};
pub use def::{
    Armory, Crosshair, FireMode, GunArt, Mark, Mods, Scope, Showing, Sight, WeaponDef, WeaponId,
};
pub use fire::{Afflict, GunInput, Hit, Outcome, View};
pub use refractor::{RefractorView, catch_beam, refractor_up};
pub use ring::{OpenRing, QuickSelect, RingRules};
pub use shots::{
    AgentMode, AgentState, BarrierState, Drift, DuckMood, DuckState, Hovering, RiftState, Shot,
    ShotKind, ShotPose, TurretState,
};
pub use thrown::block_shot;

/// The XP a target gives the gun that kills it (UYA's per-class table, 0x4412D0).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct KillXp(pub u32);

/// Something a gun did, for the game to show and play (by the gun's
/// [`WeaponDef::effects`]).
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct GunEvent {
    pub player: usize,
    pub weapon: WeaponId,
    pub kind: GunEventKind,
    /// The kind of the gun's shot that did it, by [`ShotKind::name`] (a turret that fires,
    /// a canister's bomblet that bursts); `None` for the gun itself.
    pub shot: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GunEventKind {
    /// A shot left the muzzle, or a stream took a round; `charged` for a charged one.
    Fired {
        at: Vec3,
        direction: Vec3,
        charged: bool,
    },
    /// One of a hitscan's rays, from the muzzle to where it stopped.
    Ray { from: Vec3, to: Vec3 },
    /// The Suck Cannon sucked this tick, along `aim` from the muzzle, its vortex cut short
    /// `reach` from it where it meets the world.
    Sucking { from: Vec3, aim: Vec3, reach: f32 },
    /// A shot hit something, burst or splashed; where it ended on the world, the
    /// `surface`'s normal there, for what it leaves on it (the Lava Gun's pools). Only
    /// bullets and streams give it so far.
    Impact { at: Vec3, surface: Option<Vec3> },
    /// A shot glanced off something and flew on, as the Disc Blade's off walls and, from
    /// V3, off enemies, the N60's bullets off walls and, from V2, what the Suck Cannon
    /// fires; `first` at a bullet's first glance (the others don't count them).
    Bounce { at: Vec3, first: bool },
    /// The shock mod's arc from the target hit to another.
    Arc { from: Vec3, to: Vec3 },
    /// The gun reached a new level.
    LevelUp { level: u8 },
    /// The fire button found the gun in hand out of ammo: pressed, or held on from the
    /// last round (`weapons.md`, "Switching and firing"; `effects.md`, "Sounds").
    Empty { at: Vec3 },
    /// Held, the gun marked another target to strike, at the gun: the Spitting Hydra's.
    Marked { at: Vec3 },
    /// Let go too soon, the gun fizzled, at the gun: the Spitting Hydra's.
    Fizzled { at: Vec3 },
}

/// The Shock Cannon's charged lance this tick ([`Arsenal::lance`]): from the muzzle `from`
/// along `way`, `tick` ticks after it was let go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lancing {
    pub from: Vec3,
    pub way: Vec3,
    pub tick: u32,
}

/// What the gun in hand keeps doing over many ticks, for a game's looping sounds and looks
/// (`effects.md`, "Sounds"): [`Arsenal::sustain`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sustain {
    /// The Shock Blaster held from its charging level, and the Spitting Hydra held.
    Charging,
    /// The Lava Gun's stream flowing.
    Flowing,
    /// The Suck Cannon's vortex pulling.
    Sucking,
    /// The scope zooming in, and out.
    ZoomingIn,
    ZoomingOut,
    /// The Qwack-O-Ray's beam on, held; the Refractor's beam firing.
    Beaming,
}

/// What a gun did to an enemy beyond its damage (`weapons.md`: the Infector, Qwack-O-Ray,
/// Rift Inducer and Suck Cannon). The game decides what each looks like and does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Affliction {
    /// It fights the other enemies for `ticks` (each enemy's own code in UYA).
    Infected { ticks: u32 },
    /// The Qwack-O-Ray made it a duck: it is gone, and the gun's duck stands there.
    Duck,
    /// A rift at `into` swallowed it: it is dead.
    Swallowed { into: Vec3 },
    /// The Suck Cannon took it in: it is dead.
    Sucked,
    /// The Liquid Nitrogen Gun froze it: it is dead, and drops nothing.
    Frozen,
}

/// A gun afflicted a target.
#[derive(Message, MapEntities, Debug, Clone, Copy, PartialEq)]
pub struct Afflicted {
    #[entities]
    pub target: Entity,
    pub player: usize,
    pub weapon: WeaponId,
    pub affliction: Affliction,
}

/// A target burning with acid (`weapon_acid_mod`, 0x31AC38).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Burn {
    pub target: Entity,
    pub player: usize,
    pub weapon: WeaponId,
    /// Health off each tick.
    pub per_tick: f32,
    pub ticks_left: u32,
}

/// The targets burning with acid, at most `acid_slots` of them, each once.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct Burns(pub Vec<Burn>);

/// A shock arc on its way (`shock_arc_add`, 0x34C5F8): it reaches its target over
/// [`ShockRules::reach_ticks`](def::ShockRules) and strikes when it gets there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arc {
    pub player: usize,
    pub hit: Hit,
    pub ticks_left: u32,
}

/// The shock arcs reaching their targets.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct Arcs(pub Vec<Arc>);

/// A hit waiting in the damage queue.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Queued {
    player: usize,
    hit: Hit,
}

/// Adds a hit to the queue as `damage_queue_add` (0x443938) does: one pending hit per
/// target, replaced by one doing at least as much damage; a weaker one only adds its mods.
fn queue(pending: &mut Vec<(Entity, Queued)>, player: usize, hit: Hit) {
    match pending.iter_mut().find(|(target, _)| *target == hit.target) {
        Some((_, queued)) => {
            let shock = queued.hit.shock || hit.shock;
            let acid = queued.hit.acid || hit.acid;
            if hit.damage >= queued.hit.damage {
                *queued = Queued { player, hit };
            }
            queued.hit.shock = shock;
            queued.hit.acid = acid;
        }
        None => pending.push((hit.target, Queued { player, hit })),
    }
}

type TargetItem<'a> = (
    Entity,
    &'a SimId,
    &'a Hurtbox,
    Option<&'a Transform>,
    Option<&'a SimTransform>,
    Option<&'a mut Hitpoints>,
    &'a mut HitReaction,
    Option<&'a KillXp>,
    Has<Hostile>,
);

/// Runs every hero's guns, then puts their hits through the damage queue, the shock and
/// acid mods, and gives kills' XP to the guns.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fire_guns(
    armory: Res<Armory>,
    tuning: Res<CombatTuning>,
    hero_tuning: Res<HeroTuning>,
    inputs: Res<PlayerInputs>,
    scene: Res<CollisionScene>,
    mut rng: ResMut<SimRng>,
    mut burns: ResMut<Burns>,
    mut shock_arcs: ResMut<Arcs>,
    cameras: Query<(&FollowCamera, &SimTransform)>,
    mut heroes: Query<(
        &Hero,
        &mut HeroBody,
        &mut Arsenal,
        &mut LockOn,
        Option<&mut Health>,
        Option<&crate::pickups::BoltMultiplier>,
        Option<&crate::pickups::VendorMenu>,
    )>,
    mut targets: Query<TargetItem>,
    mut events: MessageWriter<GunEvent>,
    mut struck: MessageWriter<Struck>,
    mut destroyed: MessageWriter<Destroyed>,
    mut afflicted: MessageWriter<Afflicted>,
) {
    let mut list: Vec<(SimId, GunTarget)> = targets
        .iter()
        .filter_map(
            |(entity, id, hurtbox, transform, simulated, hitpoints, _, _, hostile)| {
                let at = position(transform, simulated)?;
                Some((
                    *id,
                    GunTarget {
                        entity,
                        centre: at + Vec3::Y * hurtbox.height,
                        radius: hurtbox.radius,
                        height: hurtbox.height,
                        alive: hitpoints.is_none_or(|hitpoints| hitpoints.current > 0.0),
                        health: hitpoints.map(|hitpoints| (hitpoints.current, hitpoints.max)),
                        enemy: hostile,
                    },
                ))
            },
        )
        .collect();
    list.sort_by_key(|(id, _)| *id);
    // The damage queue goes in the same order.
    let ids: EntityHashMap<SimId> = list
        .iter()
        .map(|(id, target)| (target.entity, *id))
        .collect();
    let list: Vec<GunTarget> = list.into_iter().map(|(_, target)| target).collect();

    let mut order: Vec<_> = heroes.iter_mut().collect();
    order.sort_by_key(|(hero, ..)| hero.player);
    let mut pending: Vec<(Entity, Queued)> = Vec::new();
    // Each gun's damage now, which its shock arcs take a share of.
    let mut gun_damage: Vec<((usize, WeaponId), f32)> = Vec::new();
    let mut afflictions: Vec<(usize, fire::Afflict)> = Vec::new();
    for (hero, body, arsenal, lock, health, _, menu) in &mut order {
        let view = cameras
            .iter()
            .find(|(camera, _)| camera.player == hero.player)
            .map(|(camera, transform)| View {
                setting: camera.setting_with(&hero_tuning.0.camera),
                fov: hero_tuning.0.camera.fov,
                eye: transform.translation,
                direction: transform.rotation * Vec3::NEG_Z,
            });
        let input = inputs.get(hero.player);
        let outcome = fire::step(
            arsenal,
            &armory,
            &GunInput {
                input: &input,
                hero: &body.0,
                lock: lock.target.map(|target| (target, lock.at)),
                view,
                world: &scene.0,
                targets: &list,
                hurt: health
                    .as_ref()
                    .is_some_and(|health| health.current < health.max),
                menu: menu.is_some_and(|menu| menu.open.is_some()),
                prompted: menu.is_some_and(|menu| menu.prompt),
            },
            &mut rng,
        );
        body.0.gun = outcome.hand;
        lock.allowed = outcome.lock_on;
        if let Some(points) = outcome.shield {
            body.0.shield.points = points;
        }
        if outcome.heal > 0
            && let Some(health) = health
        {
            health.current = (health.current + outcome.heal).min(health.max);
        }
        afflictions.extend(outcome.afflictions.iter().map(|&a| (hero.player, a)));
        for &(weapon, xp) in &outcome.xp {
            for up in arsenal.add_xp(weapon, xp, &armory) {
                events.write(GunEvent {
                    player: hero.player,
                    weapon,
                    kind: GunEventKind::LevelUp { level: up.level },
                    shot: None,
                });
            }
        }
        for (weapon, kind, shot) in outcome.events {
            events.write(GunEvent {
                player: hero.player,
                weapon,
                kind,
                shot,
            });
        }
        for gun in &arsenal.guns {
            if let Some(def) = armory.get(gun.weapon) {
                gun_damage.push(((hero.player, gun.weapon), def.level(gun.level).damage));
            }
        }
        for hit in outcome.hits {
            queue(&mut pending, hero.player, hit);
        }
    }

    // Arcs reaching their targets strike as they get there, if the target is still about.
    shock_arcs.0.retain_mut(|arc| {
        arc.ticks_left = arc.ticks_left.saturating_sub(1);
        if arc.ticks_left > 0 {
            return true;
        }
        if list.iter().any(|t| t.entity == arc.hit.target && t.alive) {
            queue(&mut pending, arc.player, arc.hit);
        }
        false
    });

    // Each shocked hit arcs to the first other living enemy near it in sight, which it
    // reaches a few ticks later.
    let shock = armory.rules.shock;
    let arcs: Vec<(usize, Hit, Vec3, Vec3)> = pending
        .iter()
        .filter(|(_, queued)| queued.hit.shock)
        .filter_map(|(entity, queued)| {
            let from = list.iter().find(|target| target.entity == *entity)?;
            let to = list.iter().find(|target| {
                target.entity != *entity
                    && target.alive
                    && target.enemy
                    && target.centre.distance(from.centre) <= shock.range
                    && aim::in_sight(&scene.0, from.centre, target.centre)
            })?;
            let damage = gun_damage
                .iter()
                .find(|(key, _)| *key == (queued.player, queued.hit.weapon))
                .map_or(0.0, |(_, damage)| *damage);
            let arc = Hit {
                target: to.entity,
                weapon: queued.hit.weapon,
                damage: damage * shock.share,
                push: Vec3::ZERO,
                shock: false,
                acid: false,
            };
            Some((queued.player, arc, from.centre, to.centre))
        })
        .collect();
    for (player, hit, from, to) in arcs {
        events.write(GunEvent {
            player,
            weapon: hit.weapon,
            kind: GunEventKind::Arc { from, to },
            shot: None,
        });
        shock_arcs.0.push(Arc {
            player,
            hit,
            ticks_left: shock.reach_ticks,
        });
    }
    pending.sort_by_key(|(entity, _)| ids.get(entity).copied());

    let mut kills: Vec<(usize, WeaponId, u32)> = Vec::new();
    // Swallowed, sucked in or made a duck, a target dies past the damage queue (a duck's
    // enemy is removed, 0x436220). An infection gives the gun XP as a kill does
    // (0x3DE4F0); so does a duck, whose spawn calls `moby_killed` (0x39E5D8, for classes
    // with flag 0x1000).
    for (player, afflict) in afflictions {
        let fire::Afflict {
            target,
            weapon,
            affliction,
        } = afflict;
        let Ok((_, _, _, _, _, hitpoints, _, xp, _)) = targets.get_mut(target) else {
            continue;
        };
        let Some(mut hitpoints) = hitpoints.filter(|hitpoints| hitpoints.current > 0.0) else {
            continue;
        };
        afflicted.write(Afflicted {
            target,
            player,
            weapon,
            affliction,
        });
        kills.push((player, weapon, xp.map_or(0, |xp| xp.0)));
        if matches!(
            affliction,
            Affliction::Swallowed { .. }
                | Affliction::Sucked
                | Affliction::Duck
                | Affliction::Frozen
        ) {
            hitpoints.current = 0.0;
            destroyed.write(Destroyed {
                target,
                player,
                weapon: Some(weapon),
            });
        }
    }
    for (entity, Queued { player, hit }) in pending {
        let Ok((_, _, _, _, _, hitpoints, mut reaction, xp, _)) = targets.get_mut(entity) else {
            continue;
        };
        if reaction.gun_recovery > 0 {
            continue;
        }
        reaction.gun_recovery = tuning.gun_recovery_ticks;
        reaction.flash_ticks = tuning.flash_ticks;
        let push = hit.push * tuning.push_speed;
        if push != Vec3::ZERO {
            reaction.push = push;
        }
        struck.write(Struck {
            target: entity,
            player,
            damage: hit.damage,
            push,
            weapon: Some(hit.weapon),
        });
        let xp = xp.map_or(0, |xp| xp.0);
        if let Some(mut hitpoints) = hitpoints {
            let was_alive = hitpoints.current > 0.0;
            hitpoints.current = (hitpoints.current - hit.damage).max(0.0);
            if was_alive && hitpoints.current <= 0.0 {
                destroyed.write(Destroyed {
                    target: entity,
                    player,
                    weapon: Some(hit.weapon),
                });
                kills.push((player, hit.weapon, xp));
                continue;
            }
        }
        // Acid takes hold of a target that lives on, once at a time.
        let level = order
            .iter()
            .find(|(hero, ..)| hero.player == player)
            .and_then(|(_, _, arsenal, ..)| arsenal.gun(hit.weapon))
            .map_or(0, |gun| gun.level);
        let acid = armory
            .get(hit.weapon)
            .and_then(|def| def.acid.at(level))
            .filter(|_| hit.acid);
        if let Some(acid) = acid
            && burns.0.len() < armory.rules.acid_slots
            && !burns.0.iter().any(|burn| burn.target == entity)
        {
            burns.0.push(Burn {
                target: entity,
                player,
                weapon: hit.weapon,
                per_tick: acid.per_second / 60.0,
                ticks_left: (acid.seconds * 60.0).round() as u32,
            });
        }
    }

    // Acid burns past the damage queue; the burn that kills credits the gun.
    burns.0.retain_mut(|burn| {
        let Ok((_, _, _, _, _, Some(mut hitpoints), _, xp, _)) = targets.get_mut(burn.target)
        else {
            return false;
        };
        if hitpoints.current <= 0.0 || burn.ticks_left == 0 {
            return false;
        }
        burn.ticks_left -= 1;
        hitpoints.current = (hitpoints.current - burn.per_tick).max(0.0);
        if hitpoints.current <= 0.0 {
            destroyed.write(Destroyed {
                target: burn.target,
                player: burn.player,
                weapon: Some(burn.weapon),
            });
            kills.push((burn.player, burn.weapon, xp.map_or(0, |xp| xp.0)));
            return false;
        }
        true
    });

    for (player, weapon, xp) in kills {
        let Some((_, _, arsenal, .., doubled, _)) =
            order.iter_mut().find(|(hero, ..)| hero.player == player)
        else {
            continue;
        };
        // The doubler doubles a kill's XP as it does its bolts (`moby_killed`).
        let xp = doubled.map_or(xp, |doubled| doubled.apply(xp));
        for up in arsenal.add_xp(weapon, xp, &armory) {
            events.write(GunEvent {
                player,
                weapon,
                kind: GunEventKind::LevelUp { level: up.level },
                shot: None,
            });
        }
    }
}
