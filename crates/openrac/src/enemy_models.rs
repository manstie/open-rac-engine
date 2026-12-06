//! The enemies' models from the user's UYA disc (PLAN.md P3.20): each UYA class the demo's
//! enemies follow, read from Veldin's core, skinned to its own skeleton with its own
//! sequences and textures, and given to the kit ([`EnemyModels`]), which plays the
//! sequences its brain plays. Nothing is stored.

use std::sync::Arc;

use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use rac_demo::enemy::RiderModel;
use rac_demo::enemy::def::EnemyKind;
use rac_demo::{EnemyModel, EnemyModels, HeldModel};
use rac_formats::level::Core;
use rac_formats::moby::PacketKind;
use rac_rig::{MobySkeleton, Surface};

use crate::hero_anims::{binds, part_clips};
use crate::hero_model::{Builder, ImportError, ImportPaint, add_skinned, material};
use crate::shot_models::{DiscSkeleton, plain_mesh, read_class};

/// Each kind of enemy that follows a UYA class, and the class in Veldin's core whose model
/// it wears (`docs/research/enemies.md`): the beamer, class 0x18A2, wears 0x1F02's, as
/// Veldin's variant does (`moby_set_class`).
pub const UYA_ENEMY_CLASSES: &[(EnemyKind, u32)] = &[
    (EnemyKind::Grunt, 0x16BD),
    (EnemyKind::Gunner, 0x16E4),
    (EnemyKind::Beamer, 0x1F02),
    (EnemyKind::Flyer, 0x18AD),
    (EnemyKind::Gunboat, 0x19B1),
    (EnemyKind::Picket, 0x1AB4),
];

/// What a kind holds: another class's model on one of its model's points (Veldin's
/// gunner's gun, class 0x1AA2 on its point 1, `gunner_init`).
const HELD: &[(EnemyKind, usize, u32)] = &[(EnemyKind::Gunner, 1, 0x1AA2)];

/// Who rides a kind, on which of its model's points, looping which sequence: Veldin's
/// active gunboat carries a gunner on its point 1 (pvar +0x2E0) and the four grunts of its
/// group on points 2 to 5 (+0x2E4), looping sequences 5 and 0 (`enemies.md`, "The
/// riders").
const RIDERS: &[(EnemyKind, usize, EnemyKind, u8)] = &[
    (EnemyKind::Gunboat, 1, EnemyKind::Gunner, 5),
    (EnemyKind::Gunboat, 2, EnemyKind::Grunt, 0),
    (EnemyKind::Gunboat, 3, EnemyKind::Grunt, 0),
    (EnemyKind::Gunboat, 4, EnemyKind::Grunt, 0),
    (EnemyKind::Gunboat, 5, EnemyKind::Grunt, 0),
];

/// An enemy's model read from the disc, waiting for its materials.
#[derive(Debug, Clone, PartialEq)]
pub struct DiscEnemy {
    pub kind: EnemyKind,
    pub surfaces: Vec<Surface>,
    pub paints: Vec<ImportPaint>,
    pub skeleton: DiscSkeleton,
    pub held: Vec<DiscHeld>,
    pub riders: Vec<RiderModel>,
}

/// A class's model held on a joint of the enemy's, at rest.
#[derive(Debug, Clone, PartialEq)]
pub struct DiscHeld {
    pub joint: usize,
    pub surfaces: Vec<Surface>,
    pub paints: Vec<ImportPaint>,
}

/// Enemy models read from the disc.
#[derive(Resource, Debug, Default)]
pub struct DiscEnemies(pub Vec<DiscEnemy>);

/// Each of [`UYA_ENEMY_CLASSES`] from `core`.
pub fn import(core: &Core) -> Vec<Result<DiscEnemy, ImportError>> {
    UYA_ENEMY_CLASSES
        .iter()
        .map(|&(kind, class)| read_enemy(core, kind, class))
        .collect()
}

/// Class `class` in `core`, its high mesh skinned to its skeleton at its class's scale.
fn read_enemy(core: &Core, kind: EnemyKind, class: u32) -> Result<DiscEnemy, ImportError> {
    let moby = core.moby_class(class)?;
    let textures = core.moby_textures(class)?;
    let mesh = moby.mesh(PacketKind::High)?;
    let metal = moby.mesh(PacketKind::Metal)?;
    let mut builder = Builder::default();
    add_skinned(
        &mut builder,
        &mesh,
        &metal,
        &textures,
        moby.unit(),
        usize::from,
    );
    let (surfaces, paints) = builder.finish();
    let mut held = Vec::new();
    for &(_, point, class) in HELD.iter().filter(|(of, ..)| *of == kind) {
        // A class without the point holds nothing there.
        let Some(joint) = moby.points.get(point).copied().flatten() else {
            continue;
        };
        let (surfaces, paints) = read_class(core, class, 1.0)?;
        held.push(DiscHeld {
            joint,
            surfaces,
            paints,
        });
    }
    // A class without the point carries nothing there.
    let riders = RIDERS
        .iter()
        .filter(|(of, ..)| *of == kind)
        .filter_map(|&(_, point, rider, sequence)| {
            let joint = moby.points.get(point).copied().flatten()?;
            Some(RiderModel {
                joint,
                kind: rider,
                sequence,
            })
        })
        .collect();
    Ok(DiscEnemy {
        kind,
        surfaces,
        paints,
        held,
        riders,
        skeleton: DiscSkeleton {
            parents: moby.joints.iter().map(|joint| joint.parent).collect(),
            binds: binds(&moby),
            clips: part_clips(&moby),
        },
    })
}

/// Makes the meshes and materials of the enemies read from the disc and gives them to the
/// kit by kind.
pub fn register_disc_enemies(
    mut commands: Commands,
    pending: Option<ResMut<DiscEnemies>>,
    mut models: ResMut<EnemyModels>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut bindposes: ResMut<Assets<SkinnedMeshInverseBindposes>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(mut pending) = pending else {
        return;
    };
    for enemy in pending.0.drain(..) {
        let parts = enemy
            .surfaces
            .iter()
            .zip(enemy.paints)
            .map(|(surface, paint)| {
                let paint = material(paint, &mut images);
                (meshes.add(surface.skinned_mesh()), materials.add(paint))
            })
            .collect();
        let held = enemy
            .held
            .into_iter()
            .map(|held| HeldModel {
                joint: held.joint,
                parts: held
                    .surfaces
                    .iter()
                    .zip(held.paints)
                    .map(|(surface, paint)| {
                        let paint = material(paint, &mut images);
                        (meshes.add(plain_mesh(surface)), materials.add(paint))
                    })
                    .collect(),
            })
            .collect();
        let skeleton = enemy.skeleton;
        let moby = MobySkeleton::new(
            skeleton.parents,
            &skeleton.binds,
            skeleton.clips,
            &mut bindposes,
        );
        info!("the {:?}'s model from the disc", enemy.kind);
        models.0.insert(
            enemy.kind,
            EnemyModel {
                parts,
                moby: Arc::new(moby),
                held,
                riders: enemy.riders,
            },
        );
    }
    commands.remove_resource::<DiscEnemies>();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discs;
    use crate::hero_anims::{self, to_bevy};

    #[test]
    #[ignore = "needs game discs"]
    fn the_gunboats_riders_sit_on_its_points_where_the_game_holds_them() {
        let folder = std::env::var("OPENRAC_SOURCE_DIR").expect("set OPENRAC_SOURCE_DIR");
        let (_, mut disc) =
            discs::find(std::path::Path::new(&folder), discs::Release::UyaNtsc).expect("the disc");
        let core = Core::read_uya(&mut disc, hero_anims::LEVEL).expect("Veldin");
        let class = core.moby_class(0x19B1).expect("the gunboat");
        let binds = binds(&class);
        // Each rider's place in the gunboat's axes (x ahead, y left, z up) on Veldin, from
        // the trace in `enemies.md`, "The riders"; the boat's bob and its sequence 0 move
        // them a little from its rest pose.
        let traced = [
            (1, Vec3::new(1.396, 0.012, -0.379)),
            (2, Vec3::new(-0.046, -1.406, -0.794)),
            (3, Vec3::new(-0.938, -1.306, -0.179)),
            (4, Vec3::new(-0.071, 1.405, -0.794)),
            (5, Vec3::new(-0.961, 1.289, -0.179)),
        ];
        for (point, at) in traced {
            let joint = class.points[point].expect("the point");
            let (_, rotation, translation) = binds[joint].to_scale_rotation_translation();
            let off = translation.distance(to_bevy(at));
            assert!(off < 0.2, "point {point} is {off} u off");
            // Held in its axes, the rider faces the boat's way, as the game's do.
            let turned = rotation.angle_between(Quat::IDENTITY).to_degrees();
            assert!(turned < 5.0, "point {point} is turned {turned}°");
        }
    }
}
