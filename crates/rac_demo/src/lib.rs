//! The hero kit's standalone demo (PLAN.md Phase 1): the greybox test level (P1.4) with
//! the hero (P1.5) and his camera, or a spectator camera to look round it with, and a
//! melee yard of crates and dummies to hit with the wrench (P1.8) and his guns (P1.9), and
//! to lock on to; an arena of enemies (P1.11, [`enemy`]) that drop bolts, nanotech and ammo
//! ([`drops`]); bolt and ammo crates and a vendor (P1.10), whose pickups and sales
//! are `rac_combat`'s; the hero's HUD with his guns' quick-select ring (P1.12, [`hud`]);
//! and his guns' effects (P3.18, [`fx`]) and sounds (P1.13, [`sfx`]).
//!
//! The app decides when the demo exists: it runs [`spawn_demo`] when gameplay starts and
//! [`despawn_demo`] when it ends. [`DemoPlugin`] adds the demo's simulation systems, and
//! the hero's if the app hasn't.

pub mod drops;
pub mod dynamo;
pub mod enemy;
pub mod fx;
mod guns;
pub mod hud;
mod hypershot;
mod level;
mod refractor;
pub mod sfx;
mod spectator;
mod sync;

use bevy::prelude::*;
use rac_combat::pickups::{Blast, Fuse, NanoPak, NanotechOrbs};
use rac_combat::{
    Armory, CombatPlugin, Crate, CrateKind, Destroyed, HitReaction, Hitpoints, KillXp, Pushable,
    Vendor, target_bundle,
};
use rac_hero::{
    CameraSetting, Checkpoint, Collider, FollowCamera, Hero, HeroBody, HeroPlugin, HeroTuning,
    hero_bundle,
};
use rac_input::{LocalPlayer, MAX_PLAYERS};
use rac_rig::{RigLook, RigPlugin};
use rac_sim::{RollbackApp, SimMessageReader, SimSet, SimTick, SimTransform, not_resimulating};

pub use drops::PickupLooks;
pub use enemy::def::{Bestiary, EnemyKind};
pub use enemy::{
    ArmModel, Enemy, EnemyBody, EnemyLooks, EnemyModel, EnemyModels, EnemyPlugin, EnemyShot,
    FoeHits, HeldModel, ModelPart, enemy_bundle,
};
pub use guns::{DemoGunLevel, ShotModel, ShotModels, ShotSkeleton, demo_arsenal};
pub use hud::{HudLayout, HudPlugin, PlayerHud, spawn_hud};
pub use hypershot::{HypershotTargetLook, HypershotTargetModels};
pub use level::{
    CRATE_HALF, DUMMY_HEIGHT, DUMMY_RADIUS, EnemySpawn, GAP_WIDTHS, Mover, Piece, Shape, Surface,
    Target, TargetKind, enemy_spawns, greybox_level, melee_targets,
};
/// The pickups, which were the demo's before they moved to `rac_combat` (P1.10); the
/// tuning keeps its old name here.
pub use rac_combat::pickups::{Bolts, Pickup, PickupTuning as DropTuning};
pub use spectator::SpectatorCamera;

/// Marks everything [`spawn_demo`] creates.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct DemoEntity;

/// A target's look, how it looks when hit, and how a lit explosive crate warns.
#[derive(Component, Debug, Clone)]
struct Flash {
    normal: Handle<StandardMaterial>,
    lit: Handle<StandardMaterial>,
    warn: Handle<StandardMaterial>,
}

/// A spark where the wrench clanked off something, shrinking away.
#[derive(Component, Debug, Clone, Copy)]
struct Spark {
    ticks_left: u32,
}

/// How long a clank's spark lasts.
const SPARK_TICKS: u32 = 10;

/// Moves the level's platforms and flies the spectator camera, both in the simulation.
pub struct DemoPlugin;

/// How the demo is set up when it spawns.
#[derive(Resource, Debug, Clone, Copy)]
pub struct DemoSettings {
    /// Fly a free camera instead of playing the hero.
    pub spectator: bool,
    /// The local hero's camera setting; `None` takes the movement profile's default (third
    /// person for UYA, lock-strafe for Deadlocked). Changing it changes the camera.
    pub camera: Option<CameraSetting>,
    /// How many heroes the level has: 2 in co-op (P1.18). The one in `rac_input`'s
    /// `LocalPlayer` slot is this machine's, whose camera shows and whose HUD is drawn.
    pub players: usize,
    /// The other heroes' camera setting in co-op, as their player chose it.
    pub others_camera: Option<CameraSetting>,
}

impl Default for DemoSettings {
    fn default() -> Self {
        Self {
            spectator: false,
            camera: None,
            players: 1,
            others_camera: None,
        }
    }
}

/// Where the hero starts, on the floor facing down the level.
const HERO_SPAWN: Vec3 = Vec3::new(0.0, 0.0, 0.0);
/// How far apart co-op heroes start, side by side [placeholder: DL places player 2 at a
/// spawn point of its own, `coop.md`].
const PLAYER_SPACING: Vec3 = Vec3::new(1.5, 0.0, 0.0);
/// Co-op heroes start in rows of this many, each row this far behind the last.
const PLAYERS_A_ROW: usize = 4;
const ROW_SPACING: Vec3 = Vec3::new(0.0, 0.0, 1.5);

/// Where `player`'s hero starts: players 1 to 4 side by side, 5 to 8 behind them.
pub fn hero_spawn(player: usize) -> Vec3 {
    HERO_SPAWN
        + PLAYER_SPACING * (player % PLAYERS_A_ROW) as f32
        + ROW_SPACING * (player / PLAYERS_A_ROW) as f32
}
/// The level's kill height: falling under it, the hero falls out of the level and comes
/// back at the start (`FallOutProfile`).
const RESPAWN_BELOW: f32 = -20.0;
/// The XP a dummy knocked out gives the gun that did it [placeholder: UYA's per-class XP
/// isn't read].
const DUMMY_XP: u32 = 40;

impl Plugin for DemoPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<HeroPlugin>() {
            app.add_plugins(HeroPlugin);
        }
        if !app.is_plugin_added::<CombatPlugin>() {
            app.add_plugins(CombatPlugin);
        }
        if !app.is_plugin_added::<RigPlugin>() {
            app.add_plugins(RigPlugin);
        }
        app.add_plugins((
            EnemyPlugin,
            HudPlugin,
            fx::FxPlugin,
            sfx::SfxPlugin,
            sync::plugin,
        ))
        .init_resource::<DemoSettings>()
        .init_resource::<LocalPlayer>()
        .init_resource::<ShotModels>()
        .init_resource::<DemoGunLevel>()
        .init_resource::<DemoGround>()
        .roll_back_component::<dynamo::DynamoPlatform>()
        .add_systems(
            FixedUpdate,
            (move_platforms, dynamo::step_platforms)
                .chain()
                .in_set(SimSet::World),
        )
        .add_systems(Update, dynamo::show_platforms)
        .add_systems(FixedUpdate, revive_dummies.in_set(SimSet::Particles))
        .add_systems(
            FixedUpdate,
            show_clanks
                .in_set(SimSet::Particles)
                .run_if(not_resimulating),
        )
        .add_systems(
            FixedUpdate,
            (
                guns::show_shots,
                guns::play_shot_rigs,
                guns::step_shot_layers,
            )
                .chain()
                .in_set(SimSet::Particles)
                .run_if(resource_exists::<guns::GunLooks>)
                .run_if(resource_exists::<fx::FxImages>)
                .run_if(not_resimulating),
        )
        .add_systems(FixedUpdate, spectator::fly.in_set(SimSet::Camera))
        .add_systems(
            Update,
            (
                flash_targets,
                choose_camera.run_if(resource_changed::<DemoSettings>),
                hide_hero_in_first_person,
                fade_vendor_screens,
                hypershot::turn,
                refractor::show,
            ),
        )
        .add_systems(
            Update,
            (
                hypershot::add_turners,
                (
                    hypershot::dress.run_if(resource_exists::<HypershotTargetModels>),
                    hypershot::light.run_if(resource_exists::<fx::FxImages>),
                ),
            )
                .chain(),
        )
        .add_systems(
            Update,
            hypershot::scroll_lights.run_if(resource_exists::<fx::FxImages>),
        )
        .add_systems(
            Update,
            (
                drops::dress,
                drops::blink,
                drops::spin,
                drops::dress_orbs,
                drops::place_orbs,
            )
                .run_if(resource_exists::<PickupLooks>),
        );
    }
}

/// A vendor's screen, a child of its [`Vendor`].
#[derive(Component, Debug, Clone, Copy)]
pub struct VendorScreen;

/// Shows each vendor's screen as faded as its simulation says (`Vendor::screen`).
fn fade_vendor_screens(
    vendors: Query<&Vendor>,
    screens: Query<
        (&ChildOf, &MeshMaterial3d<StandardMaterial>, &mut Visibility),
        With<VendorScreen>,
    >,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (parent, material, mut visibility) in screens {
        let Ok(vendor) = vendors.get(parent.parent()) else {
            continue;
        };
        let shown = vendor.screen.clamp(0.0, 1.0);
        visibility.set_if_neq(if shown > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if let Some(mut material) = materials.get_mut(&material.0) {
            let alpha = 0.6 * shown;
            if material.base_color.alpha() != alpha {
                material.base_color.set_alpha(alpha);
            }
        }
    }
}

/// The colour of the demo level's ground, which a review of effects' colours can darken.
#[derive(Resource, Debug, Clone, Copy)]
pub struct DemoGround(pub (f32, f32, f32));

impl Default for DemoGround {
    fn default() -> Self {
        Self((0.55, 0.57, 0.6))
    }
}

/// Spawns the greybox level, its lights and the spectator camera.
#[allow(clippy::too_many_arguments)]
pub fn spawn_demo(
    settings: Res<DemoSettings>,
    local_player: Res<LocalPlayer>,
    tuning: Res<HeroTuning>,
    armory: Res<Armory>,
    gun_level: Res<DemoGunLevel>,
    ground: Res<DemoGround>,
    bestiary: Res<Bestiary>,
    hud: Res<HudLayout>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    // A sky above, a warm horizon and dark ground for metal (the hero's gold) to reflect.
    let surroundings = EnvironmentMapLight::hemispherical_gradient(
        &mut images,
        Color::srgb(0.55, 0.7, 0.95),
        Color::srgb(0.9, 0.85, 0.75),
        Color::srgb(0.25, 0.22, 0.2),
    )
    .with_intensity(1500.0);
    let mut material_for = |surface: Surface, index: usize| {
        // Neighbouring pieces alternate shades so edges show without textures.
        let shade = if index.is_multiple_of(2) { 1.0 } else { 0.85 };
        let (r, g, b) = match surface {
            Surface::Ground => ground.0,
            Surface::Ledge => (0.85, 0.55, 0.25),
            Surface::WallJump => (0.3, 0.45, 0.8),
            Surface::Moving => (0.9, 0.8, 0.2),
            Surface::GrindRail => (0.75, 0.75, 0.8),
            Surface::ZipLine => (0.95, 0.55, 0.15),
            Surface::SwingTarget => (0.2, 0.85, 0.35),
            Surface::PullTarget => (0.85, 0.85, 0.2),
            Surface::Dynamo => (0.3, 0.95, 0.45),
            Surface::Hazard => (0.85, 0.15, 0.1),
            Surface::Magnetic => (0.55, 0.35, 0.75),
            Surface::Checkpoint => (0.3, 0.9, 0.9),
            Surface::Water => (0.15, 0.4, 0.85),
            Surface::Vendor => (0.85, 0.35, 0.8),
        };
        // Water is see-through, so the hero shows under it.
        let (alpha, alpha_mode) = match surface {
            Surface::Water => (0.45, AlphaMode::Blend),
            _ => (1.0, AlphaMode::Opaque),
        };
        materials.add(StandardMaterial {
            base_color: Color::srgba(r * shade, g * shade, b * shade, alpha),
            alpha_mode,
            perceptual_roughness: 0.9,
            ..default()
        })
    };

    let mut vendor_bases = Vec::new();
    for (index, piece) in greybox_level().into_iter().enumerate() {
        let material = material_for(piece.surface, index);
        let rail = piece.rail();
        let water = piece.water();
        let swing_target = piece.swing_target();
        let (mesh, rotation) = match piece.shape {
            // A checkpoint shows as a pad on the ground at its centre.
            Shape::Box { half_extents } if piece.surface == Surface::Checkpoint => (
                meshes.add(Cuboid::new(
                    half_extents.x * 1.2,
                    0.04,
                    half_extents.z * 1.2,
                )),
                piece.rotation,
            ),
            Shape::Box { half_extents } => (
                meshes.add(Cuboid::from_size(half_extents * 2.0)),
                piece.rotation,
            ),
            Shape::Rail {
                ref points, radius, ..
            } => (
                meshes.add(rail_mesh(points, radius, piece.translation)),
                Quat::IDENTITY,
            ),
            Shape::Sphere { radius } => (meshes.add(Sphere::new(radius)), piece.rotation),
        };
        let mut entity = commands.spawn((Name::new(piece.name), DemoEntity, piece.surface));
        if piece.surface == Surface::Dynamo {
            // Its look folds and unfolds about its middle (`dynamo::show_platforms`).
            entity.with_child((
                dynamo::DynamoLook,
                Mesh3d(mesh),
                MeshMaterial3d(material),
                Transform::default(),
            ));
        } else {
            entity.insert((Mesh3d(mesh), MeshMaterial3d(material)));
        }
        if let Some(rail) = rail {
            entity.insert(rail);
        }
        if let Some(water) = water {
            entity.insert(water);
        }
        if let Some(target) = swing_target {
            entity.insert((target, HypershotTargetLook));
        }
        if let Shape::Box { half_extents } = piece.shape {
            match piece.surface {
                Surface::Checkpoint => {
                    entity.insert(Checkpoint {
                        half_extents,
                        spawn_yaw: 0.0,
                    });
                }
                Surface::Vendor => {
                    entity.insert((Collider::Cuboid { half_extents }, piece.surface.material()));
                    vendor_bases.push(piece.translation - Vec3::Y * half_extents.y);
                }
                surface if surface.is_solid() => {
                    entity.insert((Collider::Cuboid { half_extents }, surface.material()));
                }
                _ => {}
            }
        }
        match piece.mover {
            Some(mover) => {
                entity.insert((
                    mover,
                    SimTransform::from_translation(mover.position_at(0)).with_rotation(rotation),
                ));
            }
            None if piece.surface == Surface::Dynamo => {
                // Visible itself, so its look (a child) inherits it.
                entity.insert((
                    dynamo::dynamo_bundle(piece.translation),
                    Visibility::default(),
                ));
            }
            None => {
                entity
                    .insert(Transform::from_translation(piece.translation).with_rotation(rotation));
            }
        }
    }

    // Each vendor at the middle of its pedestal's base, its screen 1.95 u above it as UYA
    // puts its own (class 0x477, `vendor_update`), shown as it fades.
    let screen_mesh = meshes.add(Cuboid::new(1.3, 0.9, 0.05));
    for base in vendor_bases {
        let screen = materials.add(StandardMaterial {
            base_color: Color::srgba(0.4, 0.8, 1.0, 0.0),
            emissive: LinearRgba::rgb(0.3, 0.8, 1.4),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        commands
            .spawn((
                Name::new("vendor"),
                DemoEntity,
                Vendor::default(),
                Transform::from_translation(base),
                Visibility::default(),
            ))
            .with_child((
                VendorScreen,
                Mesh3d(screen_mesh.clone()),
                MeshMaterial3d(screen),
                Transform::from_xyz(0.0, 1.95, 0.0),
                Visibility::Hidden,
            ));
    }

    let crate_mesh = meshes.add(Cuboid::from_length(2.0 * CRATE_HALF));
    let dummy_mesh = meshes.add(Capsule3d::new(
        DUMMY_RADIUS,
        DUMMY_HEIGHT - 2.0 * DUMMY_RADIUS,
    ));
    let lit = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.95, 0.8),
        emissive: LinearRgba::rgb(2.0, 1.6, 0.8),
        ..default()
    });
    // The explosive crate's tint as it warns: the game's (200, 64, 64) (`crate_update`).
    let warn = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.25, 0.2),
        emissive: LinearRgba::rgb(3.0, 0.4, 0.3),
        ..default()
    });
    let bolt_crate_look = materials.add(Color::srgb(0.75, 0.5, 0.2));
    let ammo_crate_look = materials.add(Color::srgb(0.3, 0.36, 0.5));
    // See-through, with a nanotech glow inside.
    let nanotech_crate_look = materials.add(StandardMaterial {
        base_color: Color::srgba(0.45, 0.7, 0.9, 0.45),
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let explosive_crate_look = materials.add(Color::srgb(0.6, 0.12, 0.08));
    let doubler_crate_look = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.75, 0.25),
        metallic: 0.8,
        perceptual_roughness: 0.35,
        ..default()
    });
    // A hazard band round an explosive crate, and a bright one round a doubler.
    let hazard_band_look = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.8, 0.1),
        emissive: LinearRgba::rgb(1.2, 0.9, 0.1),
        ..default()
    });
    let doubler_band_look = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.95, 0.7),
        emissive: LinearRgba::rgb(3.0, 2.6, 1.2),
        unlit: true,
        ..default()
    });
    let pickup_looks = PickupLooks::new(&mut meshes, &mut materials);
    // A glowing band round an ammo crate in the ammo pickups' colour.
    let band_mesh = meshes.add(Cuboid::new(
        2.0 * CRATE_HALF + 0.02,
        0.14,
        2.0 * CRATE_HALF + 0.02,
    ));
    let band_look = drops::ammo_look(&mut materials);
    let dummy_look = materials.add(Color::srgb(0.6, 0.25, 0.3));
    for target in melee_targets() {
        let (mesh, look) = match target.kind {
            TargetKind::Crate(CrateKind::Bolts) => (crate_mesh.clone(), bolt_crate_look.clone()),
            TargetKind::Crate(CrateKind::Ammo) => (crate_mesh.clone(), ammo_crate_look.clone()),
            TargetKind::Crate(CrateKind::Nanotech) => {
                (crate_mesh.clone(), nanotech_crate_look.clone())
            }
            TargetKind::Crate(CrateKind::Explosive) => {
                (crate_mesh.clone(), explosive_crate_look.clone())
            }
            TargetKind::Crate(CrateKind::Doubler) => {
                (crate_mesh.clone(), doubler_crate_look.clone())
            }
            TargetKind::Dummy => (dummy_mesh.clone(), dummy_look.clone()),
        };
        let flash = Flash {
            normal: look.clone(),
            lit: lit.clone(),
            warn: warn.clone(),
        };
        let mut entity = commands.spawn((
            Name::new(target.name),
            DemoEntity,
            target.kind,
            flash,
            Visibility::default(),
        ));
        match target.kind {
            TargetKind::Crate(kind) => {
                // A collider is centred on its entity. `rac_combat` breaks it.
                entity.insert((
                    target_bundle(CRATE_HALF + 0.1, 0.0, 1.0),
                    Crate(kind),
                    Collider::Cuboid {
                        half_extents: Vec3::splat(CRATE_HALF),
                    },
                    Transform::from_translation(target.position + Vec3::Y * CRATE_HALF),
                ));
                let body = (Mesh3d(mesh), MeshMaterial3d(look), Transform::default());
                match kind {
                    CrateKind::Bolts => {
                        entity.insert(children![body]);
                    }
                    // The band is the body's child, so the hit flash leaves it alone.
                    CrateKind::Ammo | CrateKind::Explosive | CrateKind::Doubler => {
                        let band = match kind {
                            CrateKind::Explosive => hazard_band_look.clone(),
                            CrateKind::Doubler => doubler_band_look.clone(),
                            _ => band_look.clone(),
                        };
                        entity.insert(children![(
                            body,
                            children![(
                                Mesh3d(band_mesh.clone()),
                                MeshMaterial3d(band),
                                Transform::default(),
                            )],
                        )]);
                    }
                    CrateKind::Nanotech => {
                        let glow = pickup_looks.nanotech();
                        entity.insert(children![(
                            body,
                            children![(glow, Transform::from_scale(Vec3::splat(1.6)))],
                        )]);
                    }
                }
            }
            TargetKind::Dummy => {
                entity.insert((
                    target_bundle(DUMMY_RADIUS + 0.1, DUMMY_HEIGHT / 2.0, 5.0),
                    KillXp(DUMMY_XP),
                    Pushable,
                    SimTransform::from_translation(target.position),
                    children![(
                        Mesh3d(mesh),
                        MeshMaterial3d(look),
                        Transform::from_xyz(0.0, DUMMY_HEIGHT / 2.0, 0.0),
                    )],
                ));
            }
        }
    }

    commands.insert_resource(EnemyLooks::new(&mut meshes, &mut materials));
    commands.insert_resource(pickup_looks);
    for spawn in enemy_spawns() {
        let def = bestiary.get(spawn.kind);
        let mut entity = commands.spawn((
            Name::new(spawn.name),
            DemoEntity,
            enemy_bundle(
                spawn.kind,
                def,
                spawn.position,
                spawn.yaw,
                spawn.patrol,
                spawn.group,
                spawn.calls,
            ),
        ));
        if def.ally {
            entity.remove::<enemy::InReach>();
        }
    }

    commands.spawn((
        Name::new("sun"),
        DemoEntity,
        DirectionalLight {
            illuminance: 10_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(30.0, 60.0, 20.0).looking_at(Vec3::new(0.0, 0.0, -40.0), Vec3::Y),
    ));
    if settings.spectator {
        commands.spawn((
            Name::new("spectator camera"),
            DemoEntity,
            Camera3d::default(),
            surroundings,
            SpectatorCamera::default(),
            SimTransform::from_xyz(0.0, 6.0, 12.0),
        ));
        return;
    }

    commands.insert_resource(guns::GunLooks::new(&mut meshes, &mut materials));
    // Every peer spawns every hero and camera, in player order, so the simulation starts
    // the same everywhere; only the local player's camera shows.
    for player in 0..settings.players.clamp(1, MAX_PLAYERS) {
        let local = player == local_player.0;
        let spawn = hero_spawn(player);
        commands.spawn((
            Name::new(format!("hero {}", player + 1)),
            DemoEntity,
            hero_bundle(player, spawn, 0.0, RESPAWN_BELOW, &tuning.0),
            demo_arsenal(&armory, *gun_level),
            Bolts::default(),
            NanoPak::default(),
            // The rig dresses him in the chosen model, in his player's colours.
            RigLook::for_player(player),
            Visibility::default(),
        ));
        if local {
            spawn_hud(&mut commands, player, &hud);
        }
        let mut camera = FollowCamera::for_player(player, 0.0);
        camera.setting = if local {
            settings.camera
        } else {
            settings.others_camera
        };
        let (translation, rotation) = camera.placement(spawn, &tuning.0.camera);
        commands.spawn((
            Name::new(format!("hero {} camera", player + 1)),
            DemoEntity,
            Camera3d::default(),
            Camera {
                is_active: local,
                ..default()
            },
            surroundings.clone(),
            camera,
            SimTransform::from_translation(translation).with_rotation(rotation),
        ));
    }
}

/// A rail's tube: a cylinder along each segment through `points`, placed about `origin`.
fn rail_mesh(points: &[Vec3], radius: f32, origin: Vec3) -> Mesh {
    let mut segments = points.windows(2).map(|pair| {
        let (start, end) = (pair[0], pair[1]);
        // A cylinder's axis is +y; turn it to run from start to end.
        Mesh::from(Cylinder::new(radius, start.distance(end))).transformed_by(
            Transform::from_translation((start + end) / 2.0 - origin)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, (end - start).normalize())),
        )
    });
    let mut tube = segments
        .next()
        .unwrap_or_else(|| Sphere::new(radius).into());
    for segment in segments {
        if let Err(error) = tube.merge(&segment) {
            warn!("a rail segment couldn't join its tube: {error}");
        }
    }
    tube
}

/// Removes everything [`spawn_demo`] created, and the pickups left about.
pub fn despawn_demo(
    mut commands: Commands,
    entities: Query<
        Entity,
        Or<(
            With<DemoEntity>,
            With<Pickup>,
            With<NanotechOrbs>,
            With<Blast>,
        )>,
    >,
) {
    for entity in &entities {
        commands.entity(entity).despawn();
    }
}

/// Spawns the demo again from scratch, its entities numbered from the start
/// (`rac_sim::SimIds`): for a state-sync guest that spawned the level before the host
/// told it its slot and the number of players (`rac_sync`). Run it while the ticks are
/// held at the level's first, with `DemoSettings` and `LocalPlayer` set as they now are.
pub fn respawn_demo(world: &mut World) {
    use bevy::ecs::system::RunSystemOnce;
    if let Err(error) = world.run_system_once(despawn_demo) {
        warn!("couldn't clear the demo to spawn it again: {error}");
    }
    world.insert_resource(rac_sim::SimIds::default());
    if let Err(error) = world.run_system_once(spawn_demo) {
        warn!("couldn't spawn the demo again: {error}");
    }
}

/// A dummy knocked out gets up again. (A crate breaks in `rac_combat`.)
fn revive_dummies(
    mut destroyed: SimMessageReader<Destroyed>,
    mut targets: Query<(&TargetKind, &mut Hitpoints)>,
) {
    for event in destroyed.read() {
        let Ok((kind, mut hitpoints)) = targets.get_mut(event.target) else {
            continue;
        };
        if *kind == TargetKind::Dummy {
            hitpoints.current = hitpoints.max;
        }
    }
}

/// Sparks where the wrench clanks off a wall or the ground, each shrinking away.
fn show_clanks(
    heroes: Query<&HeroBody>,
    mut sparks: Query<(Entity, &mut Spark, &mut Transform)>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (entity, mut spark, mut transform) in &mut sparks {
        spark.ticks_left = spark.ticks_left.saturating_sub(1);
        if spark.ticks_left == 0 {
            commands.entity(entity).despawn();
        } else {
            transform.scale = Vec3::splat(spark.ticks_left as f32 / SPARK_TICKS as f32);
        }
    }
    for body in &heroes {
        let Some(clank) = body.0.clank else {
            continue;
        };
        commands.spawn((
            Name::new("clank"),
            DemoEntity,
            Spark {
                ticks_left: SPARK_TICKS,
            },
            Mesh3d(meshes.add(Sphere::new(0.12))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.9, 0.5),
                unlit: true,
                ..default()
            })),
            Transform::from_translation(clank.point),
        ));
    }
}

/// Lights a target up while it flashes from a hit, and tints a lit explosive crate as it
/// warns.
fn flash_targets(
    targets: Query<(&HitReaction, &Flash, &Children, Option<&Fuse>)>,
    mut looks: Query<&mut MeshMaterial3d<StandardMaterial>>,
) {
    for (reaction, flash, children, fuse) in &targets {
        let wanted = if fuse.is_some_and(Fuse::flashing) {
            &flash.warn
        } else if reaction.flash_ticks > 0 {
            &flash.lit
        } else {
            &flash.normal
        };
        for &child in children {
            if let Ok(mut look) = looks.get_mut(child)
                && look.0 != *wanted
            {
                look.0 = wanted.clone();
            }
        }
    }
}

/// Gives the local hero's camera the chosen setting.
fn choose_camera(
    settings: Res<DemoSettings>,
    local: Res<LocalPlayer>,
    mut cameras: Query<&mut FollowCamera>,
) {
    for mut camera in &mut cameras {
        if camera.player == local.0 && camera.setting != settings.camera {
            camera.setting = settings.camera;
        }
    }
}

/// Hides the hero while his camera looks out of his eyes.
fn hide_hero_in_first_person(
    cameras: Query<&FollowCamera>,
    mut heroes: Query<(&Hero, &mut Visibility)>,
) {
    for (hero, mut visibility) in &mut heroes {
        let first_person = cameras
            .iter()
            .any(|camera| camera.player == hero.player && camera.is_first_person());
        visibility.set_if_neq(if first_person {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

/// Turning pieces are placed unturned, so their turn is their whole rotation.
fn move_platforms(tick: Res<SimTick>, mut platforms: Query<(&Mover, &mut SimTransform)>) {
    for (mover, mut transform) in &mut platforms {
        transform.translation = mover.position_at(tick.0);
        if mover.turn_ticks.is_some() {
            transform.rotation = mover.turn_at(tick.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn a_rails_tube_runs_through_its_points_about_its_origin() {
        // 10 u along −z, then 10 u along +x, drawn about the middle of the two.
        let points = [
            Vec3::ZERO,
            Vec3::new(0.0, 0.0, -10.0),
            Vec3::new(10.0, 0.0, -10.0),
        ];
        let mesh = rail_mesh(&points, 0.1, Vec3::new(5.0, 0.0, -5.0));
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("no positions");
        };
        let (min, max) = positions
            .iter()
            .map(|&p| Vec3::from(p))
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(min, max), p| {
                (min.min(p), max.max(p))
            });
        assert!(min.distance(Vec3::new(-5.1, -0.1, -5.1)) < 1e-4, "{min}");
        assert!(max.distance(Vec3::new(5.0, 0.1, 5.0)) < 1e-4, "{max}");
    }
}
