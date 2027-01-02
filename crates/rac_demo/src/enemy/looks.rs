//! How the enemies and their shots look: placeholder shapes made in code (their drops are
//! shown with every pickup, in `crate::drops`), or a UYA class's own model where the app
//! gives one ([`EnemyModels`]).
//! Each enemy's parts lean and sink with what it is doing, and the parts that give its
//! attack away light up through the wind-up. A class's model plays the sequence its
//! brain plays instead.

use std::collections::HashMap;
use std::sync::Arc;

use bevy::camera::visibility::DynamicSkinnedMeshBounds;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::prelude::*;
use rac_combat::HitReaction;
use rac_rig::{MobySkeleton, Sample, SequencePlayer};
use std::f32::consts::FRAC_PI_2;

use super::brain::{AttackPhase, EnemyMotion, EnemyState, phases};
use super::def::{Attack, Bestiary, EnemyDef, EnemyKind};
use super::shot::LobStage;
use super::trooper::{TopHold, TopMind};
use super::{BURST_TICKS, Enemy, EnemyBody, EnemyShot, ShotBurst};

/// Meshes and materials for everything here, made when the demo spawns.
#[derive(Resource, Debug, Clone)]
pub struct EnemyLooks {
    /// What every part shows while its enemy flashes from a hit.
    lit: Handle<StandardMaterial>,
    /// What every part shows while it is infected.
    infected: Handle<StandardMaterial>,
    charger: Vec<PartLook>,
    shooter: Vec<PartLook>,
    /// The shooter in the heroes' colours.
    ranger: Vec<PartLook>,
    shot: Handle<Mesh>,
    burst: Handle<Mesh>,
    shot_look: Handle<StandardMaterial>,
    /// A beam: a cylinder of radius and height 1 from its base, stretched along it.
    beam: Handle<Mesh>,
    beam_look: Handle<StandardMaterial>,
    /// An arcer's arc, blue as its sparks (0x208040, 0x204080).
    arc_look: Handle<StandardMaterial>,
    /// A strider's missile, nose up, and the ring where it comes down, orange as the game's
    /// (0xF05020) [placeholders for its class's model and its mark's texture].
    missile: Handle<Mesh>,
    mark: Handle<Mesh>,
    mark_look: Handle<StandardMaterial>,
    /// A thrower's blade in flight, without its class's model: a flat disc.
    blade: Handle<Mesh>,
    blade_look: Handle<StandardMaterial>,
}

/// A thrower's blade while it flies, drawn where its thrower's mind has it.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct BladeLook {
    owner: Entity,
}

/// A thrower's blade in its hand, hidden while the blade flies.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct BladeInHand {
    owner: Entity,
}

/// A marauder's jetpack on its back, hidden once it is knocked off.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct JetpackLook {
    owner: Entity,
}

/// A part its enemy can lose, by its bit in the mask of those that show.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct PieceLook {
    owner: Entity,
    slot: u8,
}

/// A beam's cylinder, a child of its [`EnemyShot`].
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct BeamLook;

/// A missile's parts, children of its [`EnemyShot`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LobLook {
    Missile,
    /// Its mark on the ground.
    Mark,
}

/// How big a missile's mark is, how much bigger it starts, and how long it takes to close
/// (0x360000's quads; its first half is blue there).
const MARK_RADIUS: f32 = 0.8;
const MARK_OPEN: f32 = 1.5;
const MARK_CLOSES: f32 = 30.0;

#[derive(Debug, Clone)]
struct PartLook {
    mesh: Handle<Mesh>,
    normal: Handle<StandardMaterial>,
    /// What it shows through the wind-up, for the parts that give the attack away.
    tell: Option<Handle<StandardMaterial>>,
    transform: Transform,
}

/// One piece of an enemy's model.
#[derive(Component, Debug, Clone)]
pub(crate) struct EnemyPart {
    owner: Entity,
    normal: Handle<StandardMaterial>,
    tell: Option<Handle<StandardMaterial>>,
}

/// The pivot at an enemy's feet that its parts lean and sink with.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct EnemyPose {
    owner: Entity,
}

impl EnemyLooks {
    pub fn new(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> Self {
        let mut plain = |r: f32, g: f32, b: f32| materials.add(Color::srgb(r, g, b));
        let rust = plain(0.55, 0.2, 0.12);
        let bone = plain(0.9, 0.85, 0.7);
        let visor = plain(0.95, 0.8, 0.2);
        let violet = plain(0.32, 0.25, 0.55);
        let eye = plain(0.3, 0.9, 0.95);
        let blue = plain(0.15, 0.4, 0.85);
        let gunmetal = plain(0.35, 0.35, 0.4);
        let mut glowing = |base: Color, emissive: LinearRgba| {
            materials.add(StandardMaterial {
                base_color: base,
                emissive,
                ..default()
            })
        };
        let lit = glowing(Color::srgb(1.0, 0.95, 0.8), LinearRgba::rgb(2.0, 1.6, 0.8));
        let tell = glowing(Color::srgb(1.0, 0.2, 0.05), LinearRgba::rgb(8.0, 0.8, 0.1));
        let shot_look = glowing(Color::srgb(1.0, 0.5, 0.1), LinearRgba::rgb(8.0, 2.5, 0.4));
        let infected = glowing(Color::srgb(0.4, 0.9, 0.3), LinearRgba::rgb(0.6, 2.0, 0.4));
        // The Veldin variant's green (0x208020, 0x20DD40) [placeholder: its draw, 0x3A8998,
        // isn't read].
        let beam_look = glowing(Color::srgb(0.25, 1.0, 0.4), LinearRgba::rgb(1.0, 6.0, 1.6));
        let arc_look = glowing(Color::srgb(0.3, 0.55, 1.0), LinearRgba::rgb(0.8, 2.0, 8.0));
        let mark_look = glowing(
            Color::srgb(0.94, 0.31, 0.13),
            LinearRgba::rgb(6.0, 1.4, 0.4),
        );

        // Forward is −z; a cone or cylinder along +y turned this way points forward.
        let forward = Quat::from_rotation_x(-FRAC_PI_2);
        let part = |mesh: Handle<Mesh>, normal: &Handle<StandardMaterial>, at: Vec3| PartLook {
            mesh,
            normal: normal.clone(),
            tell: None,
            transform: Transform::from_translation(at),
        };
        let horn = meshes.add(Cone::new(0.09, 0.45));
        let charger = vec![
            part(
                meshes.add(Capsule3d::new(0.5, 0.3)),
                &rust,
                Vec3::new(0.0, 0.65, 0.0),
            ),
            PartLook {
                transform: Transform::from_xyz(-0.28, 0.95, -0.3).with_rotation(forward),
                ..part(horn.clone(), &bone, Vec3::ZERO)
            },
            PartLook {
                transform: Transform::from_xyz(0.28, 0.95, -0.3).with_rotation(forward),
                ..part(horn, &bone, Vec3::ZERO)
            },
            PartLook {
                tell: Some(tell.clone()),
                ..part(
                    meshes.add(Cuboid::new(0.55, 0.12, 0.1)),
                    &visor,
                    Vec3::new(0.0, 0.85, -0.46),
                )
            },
        ];
        let shooter = vec![
            part(
                meshes.add(Capsule3d::new(0.4, 0.9)),
                &violet,
                Vec3::new(0.0, 0.85, 0.0),
            ),
            PartLook {
                tell: Some(tell.clone()),
                ..part(
                    meshes.add(Sphere::new(0.13)),
                    &eye,
                    Vec3::new(0.0, 1.45, -0.32),
                )
            },
            PartLook {
                transform: Transform::from_xyz(0.0, 1.15, -0.4).with_rotation(forward),
                ..part(meshes.add(Cylinder::new(0.09, 0.7)), &gunmetal, Vec3::ZERO)
            },
            PartLook {
                tell: Some(tell),
                ..part(
                    meshes.add(Sphere::new(0.1)),
                    &gunmetal,
                    Vec3::new(0.0, 1.15, -0.76),
                )
            },
        ];
        let ranger = shooter
            .iter()
            .map(|part| PartLook {
                normal: if part.normal == violet {
                    blue.clone()
                } else {
                    part.normal.clone()
                },
                tell: None,
                ..part.clone()
            })
            .collect();
        Self {
            lit,
            infected,
            charger,
            shooter,
            ranger,
            shot: meshes.add(Sphere::new(0.2)),
            burst: meshes.add(Sphere::new(0.45)),
            shot_look,
            beam: meshes.add(
                Cylinder::new(1.0, 1.0)
                    .mesh()
                    .build()
                    .translated_by(Vec3::Y * 0.5),
            ),
            beam_look,
            arc_look,
            missile: meshes.add(Capsule3d::new(0.12, 0.6)),
            mark: meshes.add(Torus::new(0.88, 1.0)),
            mark_look,
            blade: meshes.add(Cylinder::new(0.35, 0.05)),
            blade_look: gunmetal,
        }
    }
}

/// A UYA class's model for a kind of enemy, read by the app from the user's disc: its
/// skinned parts on the class's skeleton, with the class's sequences, and what it holds.
#[derive(Debug, Clone)]
pub struct EnemyModel {
    pub parts: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
    pub moby: Arc<MobySkeleton>,
    pub held: Vec<HeldModel>,
    pub riders: Vec<RiderModel>,
    /// Its top half, a class of its own on one of its joints, turned and played by its
    /// brain apart from its legs (the Crash Site's trooper's, class 0x1610).
    pub top: Option<(usize, Box<EnemyModel>)>,
    /// What it throws, drawn in flight (Florana's thrower's blade, class 0x175C); it
    /// holds it as one of `held` too, [`HeldUntil::Thrown`].
    pub thrown: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
    /// The joint its brain turns it from at the waist (the marauder's, the joint layer on its
    /// class's point 0).
    pub waist: Option<usize>,
    /// The arms its brain aims, right and left, for a top half that has them (the strider's
    /// turret).
    pub arms: Vec<ArmModel>,
    /// The parts it can lose, by their bit in its brain's mask (the hover guard's bangles,
    /// [`super::guard::GuardMind::shown`]), skinned as `parts`.
    pub pieces: Vec<(u8, Vec<ModelPart>)>,
}

/// A mesh and its material.
pub type ModelPart = (Handle<Mesh>, Handle<StandardMaterial>);

/// An arm aimed from its shoulder.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArmModel {
    pub shoulder: usize,
    /// The gun's joint, and which way its barrel points in that joint's axes.
    pub gun: usize,
    pub barrel: Vec3,
}

/// Another class's model held on one of its joints, in the joint's axes, as the gunner's
/// gun on its point 1 (`moby_hold_on_point`).
#[derive(Debug, Clone)]
pub struct HeldModel {
    pub joint: usize,
    pub parts: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
    pub until: HeldUntil,
}

/// When what an enemy holds is gone from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldUntil {
    /// It never lets go of it.
    Kept,
    /// While it flies: it is what the enemy throws.
    Thrown,
    /// Once it is knocked off: the marauder's jetpack.
    KnockedOff,
}

/// Another kind's model riding on one of its joints, looping one sequence, as Veldin's
/// gunboat carries a gunner and grunts on its points 1 to 5 (`moby_hold_on_point`). Carried,
/// a rider's own update doesn't run (`docs/research/enemies.md`, "The riders"), so it is
/// only a look: it can't notice, fight or be hurt, and goes with its carrier.
#[derive(Debug, Clone, PartialEq)]
pub struct RiderModel {
    pub joint: usize,
    pub kind: EnemyKind,
    pub sequence: u8,
}

/// The classes' models by kind; a kind without one wears the demo's shapes.
#[derive(Resource, Debug, Default, Clone)]
pub struct EnemyModels(pub HashMap<EnemyKind, EnemyModel>);

/// How an enemy in its class's model plays the class's sequences.
#[derive(Component, Debug, Clone)]
pub(crate) struct EnemyRig {
    moby: Arc<MobySkeleton>,
    origin: Entity,
    joints: Vec<Entity>,
    /// The joint its brain turns it from at the waist, if it does.
    waist: Option<usize>,
    player: SequencePlayer,
    /// The brain's count of sequences started when this last followed it.
    plays: Option<u32>,
}

/// An enemy's top half, on its legs' joint `on`.
#[derive(Component, Debug, Clone)]
pub(crate) struct TopRig {
    on: usize,
    rig: EnemyRig,
    arms: Vec<ArmModel>,
    /// How far its arms are turned, as its brain last had them, and how much of that shows.
    turned: [[f32; 2]; 2],
    aimed: f32,
}

/// How much of its arms' aim comes or goes in a tick, as they are raised and lowered.
const ARM_STEP: f32 = 0.1;

/// How far a top half's look turns in a tick between leaning with its legs and standing
/// level, radians [the game eases its up axis 0.1 a frame, `0x352978`].
const TOP_LEVEL_STEP: f32 = 0.1;

/// A rider's model looping its sequence.
#[derive(Component, Debug, Clone)]
pub(crate) struct RiderRig {
    moby: Arc<MobySkeleton>,
    joints: Vec<Entity>,
    player: SequencePlayer,
}

/// Spawns `model` under `parent`: an origin, its joints, its skinned parts and what it
/// holds. Gives the origin and the joints.
fn spawn_model(
    commands: &mut Commands,
    model: &EnemyModel,
    parent: Entity,
    owner: Entity,
) -> (Entity, Vec<Entity>) {
    let origin = commands
        .spawn((Transform::default(), Visibility::default(), ChildOf(parent)))
        .id();
    let joints = model.moby.spawn_joints(commands, origin);
    let kept = model.parts.iter().map(|part| (part, None));
    let pieces = model
        .pieces
        .iter()
        .flat_map(|(slot, parts)| parts.iter().map(|part| (part, Some(*slot))));
    for ((mesh, material), slot) in kept.chain(pieces) {
        let part = commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::default(),
                ChildOf(origin),
            ))
            .id();
        // A class without joints (the flocks' pods) is one rigid piece, at rest as it is,
        // its mesh without a skin.
        if !joints.is_empty() {
            commands.entity(part).insert((
                SkinnedMesh {
                    inverse_bindposes: model.moby.inverse_bindposes.clone(),
                    joints: joints.clone(),
                },
                DynamicSkinnedMeshBounds,
            ));
        }
        if let Some(slot) = slot {
            commands
                .entity(part)
                .insert((PieceLook { owner, slot }, Visibility::default()));
        }
    }
    for held in &model.held {
        let Some(&joint) = joints.get(held.joint) else {
            continue;
        };
        for (mesh, material) in &held.parts {
            let part = commands
                .spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::default(),
                    ChildOf(joint),
                ))
                .id();
            match held.until {
                HeldUntil::Kept => {}
                HeldUntil::Thrown => {
                    commands
                        .entity(part)
                        .insert((BladeInHand { owner }, Visibility::default()));
                }
                HeldUntil::KnockedOff => {
                    commands
                        .entity(part)
                        .insert((JetpackLook { owner }, Visibility::default()));
                }
            }
        }
    }
    (origin, joints)
}

/// Gives new enemies, shots and bursts their looks.
pub(crate) fn dress(
    looks: Res<EnemyLooks>,
    bestiary: Res<Bestiary>,
    models: Option<Res<EnemyModels>>,
    enemies: Query<(Entity, &Enemy), Added<Enemy>>,
    shots: Query<(Entity, &EnemyShot), Added<EnemyShot>>,
    bursts: Query<Entity, Added<ShotBurst>>,
    mut commands: Commands,
) {
    for (owner, enemy) in &enemies {
        commands.entity(owner).insert(Visibility::default());
        let model = models.as_ref().and_then(|models| models.0.get(&enemy.kind));
        if let Attack::Grunt(rules) = &bestiary.get(enemy.kind).attack
            && (rules.throw.is_some() || rules.boss.is_some())
        {
            let blade = commands
                .spawn((
                    BladeLook { owner },
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .id();
            match model.filter(|model| !model.thrown.is_empty()) {
                Some(model) => {
                    for (mesh, material) in &model.thrown {
                        commands.spawn((
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(material.clone()),
                            Transform::default(),
                            ChildOf(blade),
                        ));
                    }
                }
                None => {
                    commands.spawn((
                        Mesh3d(looks.blade.clone()),
                        MeshMaterial3d(looks.blade_look.clone()),
                        Transform::default(),
                        ChildOf(blade),
                    ));
                }
            }
        }
        if let Some(models) = &models
            && let Some(model) = models.0.get(&enemy.kind)
        {
            let (origin, joints) = spawn_model(&mut commands, model, owner, owner);
            for rider in &model.riders {
                let (Some(&joint), Some(carried)) =
                    (joints.get(rider.joint), models.0.get(&rider.kind))
                else {
                    continue;
                };
                let (origin, joints) = spawn_model(&mut commands, carried, joint, owner);
                commands.entity(origin).insert(RiderRig {
                    moby: carried.moby.clone(),
                    joints,
                    player: SequencePlayer::new(rider.sequence),
                });
            }
            if let Some((on, top)) = &model.top {
                let (top_origin, joints) = spawn_model(&mut commands, top, origin, owner);
                commands.entity(owner).insert(TopRig {
                    on: *on,
                    arms: top.arms.clone(),
                    turned: default(),
                    aimed: 0.0,
                    rig: EnemyRig {
                        moby: top.moby.clone(),
                        origin: top_origin,
                        joints,
                        waist: None,
                        player: SequencePlayer::new(0),
                        plays: None,
                    },
                });
            }
            commands.entity(owner).insert(EnemyRig {
                moby: model.moby.clone(),
                origin,
                joints,
                waist: model.waist,
                player: SequencePlayer::new(0),
                plays: None,
            });
            continue;
        }
        let pose = commands
            .spawn((
                EnemyPose { owner },
                Transform::default(),
                Visibility::default(),
                ChildOf(owner),
            ))
            .id();
        let parts = match enemy.kind {
            EnemyKind::Charger
            | EnemyKind::Grunt
            | EnemyKind::Beamer
            | EnemyKind::Thrower
            | EnemyKind::CrawlerSmall
            | EnemyKind::CrawlerMid
            | EnemyKind::CrawlerBig
            | EnemyKind::Lurker
            | EnemyKind::Sparker
            | EnemyKind::SparkerFlying
            | EnemyKind::Gnome
            | EnemyKind::Boss
            | EnemyKind::Dropper => &looks.charger,
            EnemyKind::Shooter
            | EnemyKind::Gunner
            | EnemyKind::Bruiser
            | EnemyKind::Drone
            | EnemyKind::Guard
            | EnemyKind::Marauder
            | EnemyKind::Arcer
            | EnemyKind::Strider
            | EnemyKind::Heavy
            | EnemyKind::Trooper
            | EnemyKind::TrooperFlying
            | EnemyKind::HeavyRooted
            | EnemyKind::Flyer
            | EnemyKind::Gunboat
            | EnemyKind::Dropship
            | EnemyKind::Pod
            | EnemyKind::Fighter
            | EnemyKind::Picket
            | EnemyKind::Stinger
            | EnemyKind::Plant => &looks.shooter,
            EnemyKind::Ranger | EnemyKind::RangerCover => &looks.ranger,
        };
        for part in parts {
            commands.spawn((
                EnemyPart {
                    owner,
                    normal: part.normal.clone(),
                    tell: part.tell.clone(),
                },
                Mesh3d(part.mesh.clone()),
                MeshMaterial3d(part.normal.clone()),
                part.transform,
                ChildOf(pose),
            ));
        }
    }
    for (entity, shot) in &shots {
        if shot.0.anchor.is_some() {
            let look = if shot.0.bar.is_some() {
                &looks.arc_look
            } else {
                &looks.beam_look
            };
            commands.entity(entity).insert(Visibility::default());
            commands.spawn((
                BeamLook,
                Mesh3d(looks.beam.clone()),
                MeshMaterial3d(look.clone()),
                Transform::from_scale(Vec3::ZERO),
                ChildOf(entity),
            ));
            continue;
        }
        if shot.0.lob.is_some() {
            commands.entity(entity).insert(Visibility::default());
            for (look, mesh, material) in [
                (LobLook::Missile, &looks.missile, &looks.blade_look),
                (LobLook::Mark, &looks.mark, &looks.mark_look),
            ] {
                commands.spawn((
                    look,
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_scale(Vec3::ZERO),
                    ChildOf(entity),
                ));
            }
            continue;
        }
        commands.entity(entity).insert((
            Mesh3d(looks.shot.clone()),
            MeshMaterial3d(looks.shot_look.clone()),
            Visibility::default(),
        ));
    }
    for burst in &bursts {
        commands.entity(burst).insert((
            Mesh3d(looks.burst.clone()),
            MeshMaterial3d(looks.shot_look.clone()),
            Visibility::default(),
        ));
    }
}

/// Puts each thrower's blade where it flies, between its last two ticks, spinning, and
/// hides it in the hand meanwhile; a blade whose thrower is gone goes too.
pub(crate) fn place_blades(
    time: Res<Time<Fixed>>,
    bestiary: Res<Bestiary>,
    enemies: Query<(&Enemy, &EnemyBody)>,
    mut flying: Query<(Entity, &BladeLook, &mut Transform, &mut Visibility)>,
    mut held: Query<(&BladeInHand, &mut Visibility), Without<BladeLook>>,
    mut commands: Commands,
) {
    let out = |owner: Entity| {
        enemies.get(owner).ok().and_then(|(enemy, body)| {
            let blade = body.0.grunt.as_ref()?.blade?;
            (!body.0.is_gone(bestiary.get(enemy.kind))).then_some(blade)
        })
    };
    let alpha = time.overstep_fraction();
    for (entity, look, mut transform, mut visibility) in &mut flying {
        if enemies.get(look.owner).is_err() {
            commands.entity(entity).despawn();
            continue;
        }
        match out(look.owner) {
            Some(blade) => {
                let was = Vec3::from_array(blade.was);
                transform.translation = was.lerp(blade.position(), alpha);
                transform.rotation = Quat::from_rotation_y(blade.spin);
                visibility.set_if_neq(Visibility::Inherited);
            }
            None => {
                visibility.set_if_neq(Visibility::Hidden);
            }
        }
    }
    for (hand, mut visibility) in &mut held {
        visibility.set_if_neq(if out(hand.owner).is_some() {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

/// Hides each marauder's jetpack once it is off, until it comes back with it.
pub(crate) fn wear_jetpacks(
    enemies: Query<&EnemyBody>,
    mut worn: Query<(&JetpackLook, &mut Visibility)>,
) {
    for (look, mut visibility) in &mut worn {
        let on = enemies.get(look.owner).ok().is_some_and(|body| {
            let mind = body.0.grunt.as_ref();
            // Before its first tick it is as it starts.
            mind.is_none_or(|mind| mind.marauder.is_some_and(|own| own.flies))
        });
        visibility.set_if_neq(if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Shows each hover guard's pieces while it has them.
pub(crate) fn show_pieces(
    enemies: Query<&EnemyBody>,
    mut pieces: Query<(&PieceLook, &mut Visibility)>,
) {
    for (look, mut visibility) in &mut pieces {
        let shown = enemies.get(look.owner).ok().and_then(|body| {
            let mind = body.0.grunt.as_ref()?;
            Some(mind.guard?.shown())
        });
        // Before its first tick it is whole.
        let shown = shown.unwrap_or(super::guard::WHOLE);
        visibility.set_if_neq(if shown & (1 << look.slot) != 0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Leans, sinks, lights and hides each enemy's parts by what it is doing.
pub(crate) fn pose_enemies(
    looks: Res<EnemyLooks>,
    bestiary: Res<Bestiary>,
    mut enemies: Query<(&Enemy, &EnemyBody, Option<&HitReaction>, &mut Visibility)>,
    mut poses: Query<(&EnemyPose, &mut Transform)>,
    mut parts: Query<(&EnemyPart, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    for (enemy, body, _, mut visibility) in &mut enemies {
        let def = bestiary.get(enemy.kind);
        visibility.set_if_neq(if body.0.is_gone(def) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    for (pose, mut transform) in &mut poses {
        let Ok((enemy, body, ..)) = enemies.get(pose.owner) else {
            continue;
        };
        let (lean, sink) = lean(bestiary.get(enemy.kind), &body.0);
        // About x at the feet: a positive lean tips the top back, away from −z.
        transform.rotation = Quat::from_rotation_x(lean);
        transform.translation = Vec3::NEG_Y * sink;
        // Made a duck, it is gone at once: the gun's duck stands there.
        transform.scale = if body.0.duck { Vec3::ZERO } else { Vec3::ONE };
    }
    for (part, mut material) in &mut parts {
        let Ok((enemy, body, reaction, _)) = enemies.get(part.owner) else {
            continue;
        };
        let def = bestiary.get(enemy.kind);
        let wanted = if reaction.is_some_and(|reaction| reaction.flash_ticks > 0) {
            &looks.lit
        } else if body.0.infected > 0 {
            &looks.infected
        } else if body.0.attack_phase(def) == Some(AttackPhase::WindUp)
            && let Some(tell) = &part.tell
        {
            tell
        } else {
            &part.normal
        };
        if material.0 != *wanted {
            material.0 = wanted.clone();
        }
    }
}

/// How far an enemy leans back (radians; forward is negative) and sinks into the ground.
fn lean(def: &EnemyDef, enemy: &EnemyMotion) -> (f32, f32) {
    let ticks = enemy.ticks as f32;
    let share = |of: u32| (ticks / of.max(1) as f32).min(1.0);
    match enemy.state {
        EnemyState::Hurt => (0.3 * (1.0 - share(def.hurt_ticks)), 0.0),
        // Falls back over a quarter of a second, then sinks.
        EnemyState::Dead => (1.5 * share(15), 0.4 * share(def.death_ticks)),
        EnemyState::Attack => {
            let (wind_up, strike, recover) = phases(def);
            let phase = enemy.attack_phase(def);
            match (def.attack, phase) {
                (Attack::Lunge(_), Some(AttackPhase::WindUp)) => (0.35 * share(wind_up), 0.0),
                (Attack::Lunge(_), Some(AttackPhase::Strike)) => (-0.4, 0.0),
                (Attack::Lunge(_), _) => {
                    let into = (ticks - (wind_up + strike) as f32) / recover.max(1) as f32;
                    (-0.4 * (1.0 - into.clamp(0.0, 1.0)), 0.0)
                }
                (Attack::Shoot(_), Some(AttackPhase::WindUp)) => (0.1 * share(wind_up), 0.0),
                (Attack::Shoot(shoot), Some(AttackPhase::Strike)) => {
                    // Each shot kicks it back.
                    let every = shoot.shot_every.max(1);
                    let since = (enemy.ticks - wind_up) % every;
                    (0.2 * (1.0 - since as f32 / every as f32), 0.0)
                }
                (Attack::Shoot(_), _) => (0.0, 0.0),
                // Leans into its swing's hit, then back.
                (Attack::Grunt(_), Some(AttackPhase::WindUp)) => (0.25 * share(wind_up), 0.0),
                (Attack::Grunt(_), Some(AttackPhase::Strike)) => (-0.35, 0.0),
                (Attack::Grunt(_), _) => (0.0, 0.0),
            }
        }
        _ => (0.0, 0.0),
    }
}

/// Shrinks shot bursts.
pub(crate) fn shrink_bursts(mut bursts: Query<(&ShotBurst, &mut Transform)>) {
    for (burst, mut transform) in &mut bursts {
        transform.scale = Vec3::splat(burst.ticks_left as f32 / BURST_TICKS as f32);
    }
}

/// Stretches each beam's cylinder from its hand to its tip, as wide as it hurts.
pub(crate) fn stretch_beams(
    shots: Query<&EnemyShot>,
    mut beams: Query<(&ChildOf, &mut Transform), With<BeamLook>>,
) {
    for (parent, mut transform) in &mut beams {
        let Ok(shot) = shots.get(parent.parent()) else {
            continue;
        };
        let length = shot
            .0
            .anchor
            .map_or(0.0, |hand| hand.distance(shot.0.position));
        transform.scale = Vec3::new(shot.0.radius, length, shot.0.radius);
    }
}

/// Shows each missile shrinking as it goes up and growing as it falls, and its mark on the
/// ground closing in from when it is out of sight.
pub(crate) fn show_lobs(
    shots: Query<(&EnemyShot, &Transform), Without<LobLook>>,
    mut parts: Query<(&ChildOf, &LobLook, &mut Transform)>,
) {
    for (parent, look, mut transform) in &mut parts {
        let Ok((shot, at)) = shots.get(parent.parent()) else {
            continue;
        };
        let Some(lob) = &shot.0.lob else {
            continue;
        };
        let left = shot.0.ticks_left as f32;
        *transform = match look {
            LobLook::Missile => {
                let size = match lob.stage {
                    LobStage::Up => left / lob.rules.up_ticks.max(1) as f32,
                    LobStage::Gone | LobStage::Marked => 0.0,
                    // 0.06 a frame up to twice its class's size.
                    LobStage::Down => ((lob.rules.fall_ticks as f32 - left) * 0.03).min(1.0),
                };
                let way = shot.0.velocity.try_normalize().unwrap_or(Vec3::Y);
                Transform::from_rotation(Quat::from_rotation_arc(Vec3::Y, way))
                    .with_scale(Vec3::splat(size))
            }
            LobLook::Mark => {
                let (closing, still) = lob.rules.mark_ticks;
                let size = match lob.stage {
                    LobStage::Up | LobStage::Gone => 0.0,
                    LobStage::Marked => {
                        let gone = ((closing + still) as f32 - left) / MARK_CLOSES;
                        MARK_OPEN + (1.0 - MARK_OPEN) * gone.min(1.0)
                    }
                    LobStage::Down => 1.0,
                };
                // Its shot is over it, on its way down.
                Transform::from_translation(lob.mark - at.translation)
                    .with_scale(Vec3::new(1.0, 0.3, 1.0) * size * MARK_RADIUS)
            }
        };
    }
}

/// Plays each enemy's class sequences as its brain does, a tick, and sizes it as its brain
/// drew it, a flyer's origin raised off the bottom of its body.
pub(crate) fn play_enemy_rigs(
    bestiary: Res<Bestiary>,
    mut enemies: Query<(&Enemy, &EnemyBody, &mut EnemyRig, Option<&mut TopRig>)>,
    mut riders: Query<&mut RiderRig>,
    mut joints: Query<&mut Transform>,
) {
    for mut rig in &mut riders {
        let rig = &mut *rig;
        rig.player.tick(&rig.moby.clips);
        let pose = rig.player.pose(&rig.moby.clips);
        for (joint, &entity) in rig.joints.iter().enumerate() {
            if let Ok(mut transform) = joints.get_mut(entity) {
                *transform = rig.moby.local(pose.as_ref(), joint);
            }
        }
    }
    for (enemy, body, mut rig, top) in &mut enemies {
        let rig = &mut *rig;
        let clips = &rig.moby.clips;
        let mut size = 1.0;
        let mut tilt = Quat::IDENTITY;
        let def = bestiary.get(enemy.kind);
        let mut origin = match &def.attack {
            Attack::Grunt(rules) => rules.flight.map_or(0.0, |flight| flight.origin),
            _ => 0.0,
        };
        if let Some(mind) = &body.0.grunt {
            if rig.plays != Some(mind.plays) {
                // Started this tick: its blend has run a tick of its length.
                let blend = if rig.plays.is_some() {
                    mind.blend_left as f32 + 1.0
                } else {
                    0.0
                };
                // Where it started it: some start partway in.
                let from =
                    mind.sequence_ticks - u32::from(mind.blend_left == 0).min(mind.sequence_ticks);
                rig.player.play_at(clips, mind.sequence, from as f32, blend);
                rig.plays = Some(mind.plays);
            }
            rig.player.set_speed(mind.rate);
            // Dropped, it grows to its size as it falls.
            size = mind.size * mind.growth;
            // A dropship rises and falls 0.3 u, a sine at 150°/s (`dropship_pilot_bob`).
            if def.dropship().is_some() {
                let degrees = mind.age as f32 * super::brain::TICK * 150.0;
                origin += 0.3 * degrees.to_radians().sin();
            }
            // A flock's member banks into its turns (`flock_fly`), about its facing.
            if def.flock().is_some() {
                let bank = mind.flock.map_or(0.0, |flock| flock.bank);
                tilt = Quat::from_axis_angle(Vec3::NEG_Z, bank);
            }
        }
        if body.0.duck {
            size = 0.0;
        }
        rig.player.tick(clips);
        let pose = rig.player.pose(clips);
        for (joint, &entity) in rig.joints.iter().enumerate() {
            if let Ok(mut transform) = joints.get_mut(entity) {
                *transform = rig.moby.local(pose.as_ref(), joint);
            }
        }
        let twist = body.0.grunt.as_ref().and_then(|mind| mind.marauder);
        if let (Some(waist), Some(own)) = (rig.waist, twist)
            && own.twist != 0.0
        {
            // About the model's upright through the joint.
            let turn = Quat::from_rotation_y(own.twist);
            turn_joint(rig, pose.as_ref(), waist, turn, &mut joints);
        }
        if let (Some(mut top), Some(mind)) = (top, body.0.grunt.as_ref().and_then(|m| m.top)) {
            let on = place(&rig.moby, pose.as_ref(), top.on);
            let own = body.0.grunt.as_ref().and_then(|mind| mind.strider);
            let arms = own.and_then(|own| own.arms);
            play_top(&mut top, &mind, on, arms, &mut joints);
        }
        if let Ok(mut transform) = joints.get_mut(rig.origin) {
            transform.scale = Vec3::splat(size);
            transform.translation = Vec3::Y * origin;
            transform.rotation = tilt;
        }
    }
}

/// Where `joint` is from its model's origin in `pose`.
fn place(moby: &MobySkeleton, pose: Option<&Sample>, joint: usize) -> Transform {
    let mut at = moby.local(pose, joint);
    let mut next = moby.parents.get(joint).copied().flatten();
    while let Some(parent) = next {
        at = moby.local(pose, parent).mul_transform(at);
        next = moby.parents.get(parent).copied().flatten();
    }
    at
}

/// Turns `joint`, and what hangs from it, by `turn` in its model's axes from `pose`.
fn turn_joint(
    rig: &EnemyRig,
    pose: Option<&Sample>,
    joint: usize,
    turn: Quat,
    joints: &mut Query<&mut Transform>,
) {
    let Some(mut transform) = rig
        .joints
        .get(joint)
        .and_then(|&entity| joints.get_mut(entity).ok())
    else {
        return;
    };
    let parent = rig.moby.parents.get(joint).copied().flatten();
    let within = parent.map_or(Quat::IDENTITY, |parent| {
        place(&rig.moby, pose, parent).rotation
    });
    transform.rotation = within.inverse() * turn * within * transform.rotation;
}

/// A top half's tick: its own sequence, on its legs' joint at `on`, leaning with that or
/// level, turned as its brain turns it, and its `arms` too.
fn play_top(
    top: &mut TopRig,
    mind: &TopMind,
    on: Transform,
    arms: Option<[[f32; 2]; 2]>,
    joints: &mut Query<&mut Transform>,
) {
    let rig = &mut top.rig;
    let clips = &rig.moby.clips;
    if rig.plays != Some(mind.plays) {
        let blend = if rig.plays.is_some() {
            mind.blend_left as f32 + 1.0
        } else {
            0.0
        };
        // Where it started it, as its legs'.
        let from = mind.ticks - u32::from(mind.blend_left == 0).min(mind.ticks);
        rig.player.play_at(clips, mind.sequence, from as f32, blend);
        rig.plays = Some(mind.plays);
    }
    rig.player.set_speed(mind.rate);
    rig.player.tick(clips);
    let pose = rig.player.pose(clips);
    for (joint, &entity) in rig.joints.iter().enumerate() {
        if let Ok(mut transform) = joints.get_mut(entity) {
            *transform = rig.moby.local(pose.as_ref(), joint);
        }
    }
    top.turned = arms.unwrap_or(top.turned);
    let shown = if arms.is_some() { 1.0 } else { 0.0 };
    top.aimed += (shown - top.aimed).clamp(-ARM_STEP, ARM_STEP);
    if top.aimed > 0.0 {
        for (arm, [across, up]) in top.arms.iter().zip(top.turned) {
            let gun = place(&rig.moby, pose.as_ref(), arm.gun).rotation * arm.barrel;
            let way = Quat::from_rotation_y(across) * Quat::from_rotation_x(up) * Vec3::NEG_Z;
            let turn = Quat::IDENTITY.slerp(Quat::from_rotation_arc(gun, way), top.aimed);
            turn_joint(rig, pose.as_ref(), arm.shoulder, turn, joints);
        }
    }
    if let Ok(mut transform) = joints.get_mut(rig.origin) {
        let lean = match mind.hold {
            TopHold::Waist => on.rotation,
            TopHold::Level | TopHold::Prey => Quat::IDENTITY,
        };
        let turned = Quat::from_rotation_y(mind.yaw) * lean;
        transform.translation = on.translation;
        transform.rotation = transform.rotation.rotate_towards(turned, TOP_LEVEL_STEP);
    }
}
