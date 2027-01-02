//! The enemies' models from the user's UYA disc (PLAN.md P3.20): each UYA class the demo's
//! enemies follow, read from Veldin's core, skinned to its own skeleton with its own
//! sequences and textures, and given to the kit ([`EnemyModels`]), which plays the
//! sequences its brain plays. Nothing is stored.

use std::sync::Arc;

use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use rac_demo::enemy::HeldUntil;
use rac_demo::enemy::RiderModel;
use rac_demo::enemy::def::EnemyKind;
use rac_demo::{ArmModel, EnemyModel, EnemyModels, HeldModel, ModelPart};
use rac_formats::level::Core;
use rac_formats::moby::PacketKind;
use rac_rig::{MobySkeleton, Surface};

use crate::hero_anims::{binds, part_clips};
use crate::hero_model::{Builder, ImportError, ImportPaint, add_skinned, material};
use crate::shot_models::{DiscSkeleton, plain_mesh, read_class};

/// Each kind of enemy that follows a UYA class, the level whose core has it (Veldin 1,
/// Florana 2, Marcadia 4, Obani Gemini 11, Koros 14, Metropolis 16, the Crash Site 17,
/// Qwark's Hideout 19, the Aquatos sewers 28), and the class whose model it wears (`docs/research/enemies.md`): the
/// beamer, class 0x18A2, wears 0x1F02's, as Veldin's variant does (`moby_set_class`).
pub const UYA_ENEMY_CLASSES: &[(EnemyKind, usize, u32)] = &[
    (EnemyKind::Grunt, 1, 0x16BD),
    (EnemyKind::Gunner, 1, 0x16E4),
    (EnemyKind::Beamer, 1, 0x1F02),
    (EnemyKind::Flyer, 1, 0x18AD),
    (EnemyKind::Gunboat, 1, 0x19B1),
    (EnemyKind::Picket, 1, 0x1AB4),
    (EnemyKind::Dropship, 1, 0x1A90),
    (EnemyKind::Pod, 1, 0x1A78),
    (EnemyKind::Fighter, 1, 0x1C87),
    (EnemyKind::Thrower, 2, 0x16AD),
    (EnemyKind::Stinger, 2, 0x19DB),
    (EnemyKind::Plant, 2, 0x16FA),
    (EnemyKind::CrawlerSmall, 28, 0x1B5D),
    (EnemyKind::CrawlerMid, 28, 0x1B5E),
    (EnemyKind::CrawlerBig, 28, 0x1B5F),
    (EnemyKind::Lurker, 28, 0x199F),
    (EnemyKind::Dropper, 28, 0x19C2),
    (EnemyKind::Heavy, 17, 0x1C08),
    (EnemyKind::HeavyRooted, 17, 0x1C08),
    (EnemyKind::Sparker, 17, 0x1BDC),
    (EnemyKind::SparkerFlying, 11, 0x1B6C),
    (EnemyKind::Trooper, 17, 0x1625),
    (EnemyKind::TrooperFlying, 17, 0x1625),
    (EnemyKind::Boss, 2, 0x16CB),
    (EnemyKind::Ranger, 1, 0x1AE6),
    (EnemyKind::RangerCover, 1, 0x1AE6),
    (EnemyKind::Bruiser, 4, 0x16E5),
    (EnemyKind::Drone, 14, 0x16CA),
    (EnemyKind::Marauder, 16, 0x1B39),
    (EnemyKind::Arcer, 11, 0x1BF6),
    (EnemyKind::Strider, 14, 0x1699),
    (EnemyKind::Gnome, 19, 0x1C13),
    (EnemyKind::Guard, 19, 0x1AB8),
];

/// The kinds that lose parts of their model, its bangles, as their brain goes on
/// (`hover_guard_lose_piece`).
const IN_PIECES: &[EnemyKind] = &[EnemyKind::Guard];

/// What a kind holds: another class's model on one of its model's points, how many times its
/// size, and until when (Veldin's gunner's gun, class 0x1AA2 on its point 1, `gunner_init`;
/// Florana's thrower's blade, 0x175C on its point 0, `thrower_init`, and its boss's, 0x1743;
/// Marcadia's bruiser's gun, 0x194E on its point 0, `bruiser_init`; the marauder's jetpack,
/// 0x1C8E on its point 4, `marauder_init`).
const HELD: &[(EnemyKind, usize, u32, f32, HeldUntil)] = &[
    (EnemyKind::Gunner, 1, 0x1AA2, 1.0, HeldUntil::Kept),
    (EnemyKind::Thrower, 0, 0x175C, 1.0, HeldUntil::Thrown),
    (EnemyKind::Boss, 0, 0x1743, 1.0, HeldUntil::Thrown),
    (EnemyKind::Bruiser, 0, 0x194E, 1.0, HeldUntil::Kept),
    (EnemyKind::Marauder, 4, 0x1C8E, 1.25, HeldUntil::KnockedOff),
];

/// Which of a kind's points its brain turns it from at the waist (`marauder_twist`).
const WAISTS: &[(EnemyKind, usize)] = &[(EnemyKind::Marauder, 0)];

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

/// Whose top half is a class of its own, and on which of its model's points: the Crash
/// Site's trooper's, set up by `0x353560` and placed by `0x352978`, the rangers'
/// (`ranger_pre_update`), and the strider's turret (`strider_place_turret`).
const TOPS: &[(EnemyKind, usize, u32)] = &[
    (EnemyKind::Trooper, 0, 0x1610),
    (EnemyKind::TrooperFlying, 0, 0x1610),
    (EnemyKind::Ranger, 0, 0x19C1),
    (EnemyKind::RangerCover, 0, 0x19C1),
    (EnemyKind::Strider, 0, 0x169B),
];

/// The arms a kind's top half aims, right and left: which of its points its shoulder and its
/// gun are, and the way the barrel points in the gun's axes (`strider_aim_arm`).
const ARMS: &[(EnemyKind, usize, usize, Vec3)] = &[
    (EnemyKind::Strider, 5, 7, Vec3::X),
    (EnemyKind::Strider, 6, 8, Vec3::NEG_X),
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
    /// Its top half and the joint it is on.
    pub top: Option<(usize, Box<DiscEnemy>)>,
    /// The joint its brain turns it from at the waist.
    pub waist: Option<usize>,
    /// A top half's arms.
    pub arms: Vec<ArmModel>,
    /// The bangles it can lose, by slot.
    pub pieces: Vec<(u8, Vec<Surface>, Vec<ImportPaint>)>,
}

/// A class's model held on a joint of the enemy's, at rest.
#[derive(Debug, Clone, PartialEq)]
pub struct DiscHeld {
    pub joint: usize,
    pub until: HeldUntil,
    pub surfaces: Vec<Surface>,
    pub paints: Vec<ImportPaint>,
}

/// Enemy models read from the disc.
#[derive(Resource, Debug, Default)]
pub struct DiscEnemies(pub Vec<DiscEnemy>);

/// Each of [`UYA_ENEMY_CLASSES`] of `level`, from its `core`.
pub fn import(core: &Core, level: usize) -> Vec<(EnemyKind, u32, Result<DiscEnemy, ImportError>)> {
    UYA_ENEMY_CLASSES
        .iter()
        .filter(|row| row.1 == level)
        .map(|&(kind, _, class)| (kind, class, read_whole(core, kind, class)))
        .collect()
}

/// Class `class` in `core` with its top half, if its kind has one.
fn read_whole(core: &Core, kind: EnemyKind, class: u32) -> Result<DiscEnemy, ImportError> {
    let mut enemy = read_enemy(core, kind, class)?;
    if let Some(&(_, point, top)) = TOPS.iter().find(|(of, ..)| *of == kind) {
        let joint = core.moby_class(class)?.points.get(point).copied().flatten();
        if let Some(joint) = joint {
            let points = &core.moby_class(top)?.points;
            let mut half = read_enemy(core, kind, top)?;
            half.arms = ARMS
                .iter()
                .filter(|(of, ..)| *of == kind)
                .filter_map(|&(_, shoulder, gun, barrel)| {
                    Some(ArmModel {
                        shoulder: points.get(shoulder).copied().flatten()?,
                        gun: points.get(gun).copied().flatten()?,
                        barrel,
                    })
                })
                .collect();
            enemy.top = Some((joint, Box::new(half)));
        }
    }
    Ok(enemy)
}

/// The levels [`UYA_ENEMY_CLASSES`] come from, each once.
pub fn levels() -> Vec<usize> {
    let mut levels: Vec<usize> = UYA_ENEMY_CLASSES.iter().map(|row| row.1).collect();
    levels.sort_unstable();
    levels.dedup();
    levels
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
    let mut pieces = Vec::new();
    if IN_PIECES.contains(&kind) {
        // Its brain's mask has 16 bits.
        for bangle in core.moby_bangles(class)?.iter().filter(|it| it.slot < 16) {
            let mesh = bangle.mesh(PacketKind::High)?;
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
            pieces.push((bangle.slot as u8, surfaces, paints));
        }
    }
    let mut held = Vec::new();
    for &(_, point, class, size, until) in HELD.iter().filter(|(of, ..)| *of == kind) {
        // A class without the point holds nothing there.
        let Some(joint) = moby.points.get(point).copied().flatten() else {
            continue;
        };
        let (surfaces, paints) = read_class(core, class, size)?;
        held.push(DiscHeld {
            joint,
            until,
            surfaces,
            paints,
        });
    }
    let waist = WAISTS
        .iter()
        .find(|(of, _)| *of == kind)
        .and_then(|&(_, point)| moby.points.get(point).copied().flatten());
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
        top: None,
        waist,
        arms: Vec::new(),
        pieces,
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
        info!("the {:?}'s model from the disc", enemy.kind);
        let kind = enemy.kind;
        let model = build(
            enemy,
            &mut meshes,
            &mut bindposes,
            &mut images,
            &mut materials,
        );
        models.0.insert(kind, model);
    }
    commands.remove_resource::<DiscEnemies>();
}

/// One enemy's meshes and materials, and its top half's.
fn build(
    enemy: DiscEnemy,
    meshes: &mut Assets<Mesh>,
    bindposes: &mut Assets<SkinnedMeshInverseBindposes>,
    images: &mut Assets<Image>,
    materials: &mut Assets<StandardMaterial>,
) -> EnemyModel {
    // A class without joints (the flocks' pods) is drawn as one rigid piece: a skin
    // with nothing to bind it to would take the skinned pipeline without its bindings.
    let rigid = enemy.skeleton.parents.is_empty();
    let mut skinned = |surfaces: &[Surface], paints: Vec<ImportPaint>| -> Vec<ModelPart> {
        surfaces
            .iter()
            .zip(paints)
            .map(|(surface, paint)| {
                let paint = material(paint, images);
                let mesh = if rigid {
                    plain_mesh(surface)
                } else {
                    surface.skinned_mesh()
                };
                (meshes.add(mesh), materials.add(paint))
            })
            .collect()
    };
    let parts = skinned(&enemy.surfaces, enemy.paints);
    let pieces = enemy
        .pieces
        .into_iter()
        .map(|(slot, surfaces, paints)| (slot, skinned(&surfaces, paints)))
        .collect();
    let held = enemy
        .held
        .into_iter()
        .map(|held| HeldModel {
            joint: held.joint,
            until: held.until,
            parts: held
                .surfaces
                .iter()
                .zip(held.paints)
                .map(|(surface, paint)| {
                    let paint = material(paint, images);
                    (meshes.add(plain_mesh(surface)), materials.add(paint))
                })
                .collect(),
        })
        .collect::<Vec<HeldModel>>();
    let thrown = held
        .iter()
        .filter(|held| held.until == HeldUntil::Thrown)
        .flat_map(|held| held.parts.iter().cloned())
        .collect();
    let skeleton = enemy.skeleton;
    let moby = MobySkeleton::new(skeleton.parents, &skeleton.binds, skeleton.clips, bindposes);
    let top = enemy.top.map(|(joint, top)| {
        let top = build(*top, meshes, bindposes, images, materials);
        (joint, Box::new(top))
    });
    EnemyModel {
        parts,
        moby: Arc::new(moby),
        held,
        riders: enemy.riders,
        top,
        thrown,
        waist: enemy.waist,
        arms: enemy.arms,
        pieces,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discs;
    use crate::hero_anims::{self, to_bevy};
    use rac_rig::SequencePlayer;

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

    /// Each joint's place from the model's origin in `pose`.
    fn world(moby: &MobySkeleton, pose: Option<&rac_rig::Sample>) -> Vec<Transform> {
        let mut out: Vec<Transform> = Vec::new();
        for (joint, parent) in moby.parents.iter().enumerate() {
            let local = moby.local(pose, joint);
            out.push(match parent {
                Some(parent) => out[*parent].mul_transform(local),
                None => local,
            });
        }
        out
    }

    /// From Bevy's axes to the kit's numbers for a point: ahead, to the right, up.
    fn ahead_right_up(b: Vec3) -> Vec3 {
        Vec3::new(-b.z, b.x, b.y)
    }

    /// A model's point through one round of a sequence, a tick at a time: the frame, and
    /// where the point is from the model's origin.
    fn through(
        core: &Core,
        assets: &mut Assets<SkinnedMeshInverseBindposes>,
        class: u32,
        point: usize,
        sequence: u8,
    ) -> Vec<(f32, Transform)> {
        let model = core.moby_class(class).expect("the class");
        let joint = model.points[point].expect("the point");
        let parents = model.joints.iter().map(|joint| joint.parent).collect();
        let moby = MobySkeleton::new(parents, &binds(&model), part_clips(&model), assets);
        let ticks = moby
            .clips
            .get(&sequence)
            .expect("the sequence")
            .cycle()
            .ceil() as usize;
        let mut player = SequencePlayer::new(sequence);
        (0..ticks)
            .map(|_| {
                let pose = player.pose(&moby.clips);
                let at = (
                    player.frame(&moby.clips),
                    world(&moby, pose.as_ref())[joint],
                );
                player.tick(&moby.clips);
                at
            })
            .collect()
    }

    /// Where the point is at `frame`: at the first tick on or past it.
    fn at_frame(round: &[(f32, Transform)], frame: f32) -> Transform {
        let (reached, at) = round
            .iter()
            .find(|(reached, _)| *reached >= frame)
            .expect("the frame");
        assert!(
            reached - frame < 0.6,
            "it reaches frame {reached}, not {frame}"
        );
        *at
    }

    #[test]
    #[ignore = "needs game discs"]
    fn the_points_in_enemies_ron_are_where_the_models_put_them() {
        use rac_demo::enemy::def::{Attack, Bestiary, ENEMIES_RON};
        use rac_demo::enemy::grunt::Point;

        let folder = std::env::var("OPENRAC_SOURCE_DIR").expect("set OPENRAC_SOURCE_DIR");
        let (_, mut disc) =
            discs::find(std::path::Path::new(&folder), discs::Release::UyaNtsc).expect("the disc");
        let core = Core::read_uya(&mut disc, hero_anims::LEVEL).expect("Veldin");
        let bestiary = Bestiary::from_ron(ENEMIES_RON).expect("enemies.ron");
        let rules = |kind| match &bestiary.get(kind).attack {
            Attack::Grunt(rules) => *rules,
            _ => panic!("{kind:?} is a UYA class"),
        };
        let mut assets = Assets::<SkinnedMeshInverseBindposes>::default();
        let mut point = |class, index, sequence, frame| {
            at_frame(&through(&core, &mut assets, class, index, sequence), frame)
        };
        let check = |name: &str, at: Vec3, kit: Vec3, near: f32| {
            let at = ahead_right_up(at);
            assert!(
                at.distance(kit) < near,
                "{name}: the model's {at}, the kit's {kit}"
            );
        };

        let grunt = rules(EnemyKind::Grunt);
        let at = point(0x16BD, 1, 12, 8.0).translation;
        check(
            "the grunt's swing",
            at,
            Vec3::new(grunt.swing.ahead, 0.0, grunt.swing.height),
            0.05,
        );

        let gunner = rules(EnemyKind::Gunner);
        let at = point(0x16E4, 0, 3, 5.0).translation;
        check(
            "the gunner's lunge",
            at,
            Vec3::new(gunner.swing.ahead, 0.0, gunner.swing.height),
            0.05,
        );
        let gun = gunner.gun.expect("its gun");
        let held = point(0x16E4, 1, 16, 1.0);
        let model = core.moby_class(0x1AA2).expect("the gun");
        let muzzle =
            binds(&model)[model.points[0].expect("its muzzle")].transform_point3(Vec3::ZERO);
        let kit = Vec3::new(gun.muzzle_ahead, gun.muzzle_across, gun.muzzle_height);
        check(
            "the gunner's muzzle",
            held.transform_point(muzzle),
            kit,
            0.05,
        );

        let beamer = rules(EnemyKind::Beamer);
        let stomp = beamer.stomp.expect("its stomp");
        for (ball, (index, frame)) in stomp.balls.iter().zip([(0, 9.5), (1, 16.5)]) {
            let kit = Vec3::new(ball.ahead, ball.across, ball.height);
            check(
                "a beamer's foot",
                point(0x1F02, index, 8, frame).translation,
                kit,
                0.1,
            );
        }
        let gun = beamer.gun.expect("its beams");
        // The first from its point 3 at its left, the other from its point 2 at its right.
        for (index, frame, side) in [(3, 1.0, 1.0), (2, 31.0, -1.0)] {
            let kit = Vec3::new(
                gun.muzzle_ahead,
                gun.muzzle_across * side,
                gun.muzzle_height,
            );
            check(
                "a beamer's hand",
                point(0x1F02, index, 4, frame).translation,
                kit,
                0.1,
            );
        }

        // The flyers' and boats' feet are `flight.origin` under their origins.
        let flyer = rules(EnemyKind::Flyer);
        let (gun, origin) = (
            flyer.gun.expect("its gun"),
            flyer.flight.expect("it flies").origin,
        );
        for (index, side) in [(1, 1.0), (0, -1.0)] {
            let kit = Vec3::new(
                gun.muzzle_ahead,
                gun.muzzle_across * side,
                gun.muzzle_height - origin,
            );
            check(
                "a flyer's gun",
                point(0x18AD, index, 3, 0.0).translation,
                kit,
                0.05,
            );
        }
        let gunboat = rules(EnemyKind::Gunboat);
        let (gun, origin) = (
            gunboat.turret.expect("its gun"),
            gunboat.flight.expect("it flies").origin,
        );
        let kit = Vec3::new(gun.muzzle_ahead, 0.0, gun.muzzle_height - origin);
        check(
            "the gunboat's muzzle",
            point(0x19B1, 0xB, 0, 0.0).translation,
            kit,
            0.05,
        );
        // The picket's gun kicks back and comes forward again through each round of its
        // sequence, and its shots leave at any time in it; the kit's is where it is on the
        // whole.
        let picket = rules(EnemyKind::Picket);
        let (gun, origin) = (
            picket.picket.expect("its gun"),
            picket.flight.expect("it flies").origin,
        );
        let round = through(&core, &mut assets, 0x1AB4, 0xB, 0);
        let mean = round.iter().map(|(_, at)| at.translation).sum::<Vec3>() / round.len() as f32;
        let kit = Vec3::new(gun.muzzle_ahead, 0.0, gun.muzzle_height - origin);
        check("the picket's muzzle", mean, kit, 0.05);
        // The dropship's drop points: its point 8 at rest (its cruising sequence is still)
        // plus its vehicle description's offsets, rotated with it and halved along the
        // ground (`dropship_cargo_drop`, 0x3AC458).
        let dropship = rules(EnemyKind::Dropship);
        let (ship, origin) = (
            dropship.dropship.expect("a dropship"),
            dropship.flight.expect("it flies").origin,
        );
        let model = core.moby_class(0x1A90).expect("the dropship");
        let joint = model.points[8].expect("its point 8");
        let parents = model.joints.iter().map(|joint| joint.parent).collect();
        let moby = MobySkeleton::new(parents, &binds(&model), part_clips(&model), &mut assets);
        let at = world(&moby, None)[joint].translation;
        // Ahead, left and up, as the game's.
        let offsets = [(1.0, 0.0, 0.4), (0.8, 0.4, 0.4), (0.8, -0.4, 0.4)];
        for (drop, (ahead, left, up)) in ship.drop_points.iter().zip(offsets) {
            let model = ahead_right_up(at) + Vec3::new(ahead * 0.5, -left * 0.5, up);
            let kit = Vec3::new(drop.at.ahead, drop.at.across, drop.at.height - origin);
            assert!(
                model.distance(kit) < 0.05,
                "a drop point: the model's {model}, the kit's {kit}"
            );
        }

        // Florana's thrower, from level 2's core: its hand as the throw lets go of the blade
        // (frame 18 of sequence 17), and its swing's ball (frame 25 of 22), both its point 0.
        let florana = Core::read_uya(&mut disc, 2).expect("Florana");
        let thrower = rules(EnemyKind::Thrower);
        let throw = thrower.throw.expect("its throw");
        let at = at_frame(&through(&florana, &mut assets, 0x16AD, 0, 17), 18.0).translation;
        let hand = Vec3::new(throw.hand.ahead, throw.hand.across, throw.hand.height);
        check("the thrower's hand", at, hand, 0.05);
        let at = at_frame(&through(&florana, &mut assets, 0x16AD, 0, 22), 25.0).translation;
        let swing = &thrower.swing;
        let kit = Vec3::new(swing.ahead, swing.across, swing.height);
        check("the thrower's swing", at, kit, 0.05);
        // Florana's stinger's tail, its point 0, as it strikes forward (frame 15 of
        // sequence 3), with its sequences' root scale as the kit draws it.
        let stinger = rules(EnemyKind::Stinger);
        let at = at_frame(&through(&florana, &mut assets, 0x19DB, 0, 3), 15.0).translation;
        let swing = &stinger.swing;
        let kit = Vec3::new(swing.ahead, swing.across, swing.height);
        check("the stinger's tail", at, kit, 0.05);
        // Florana's plant: its head (point 0) as it spits its shot (frame 8 of sequence
        // 10), and its lash's two balls, its points 1 and 2 as its head comes down (frame 7
        // of sequence 9).
        let plant = rules(EnemyKind::Plant);
        let spit = plant.plant.expect("a plant");
        let at = at_frame(&through(&florana, &mut assets, 0x16FA, 0, 10), 8.0).translation;
        let kit = Vec3::new(spit.muzzle.ahead, spit.muzzle.across, spit.muzzle.height);
        check("the plant's head", at, kit, 0.05);
        let at = at_frame(&through(&florana, &mut assets, 0x16FA, 1, 9), 7.0).translation;
        let swing = &plant.swing;
        let kit = Vec3::new(swing.ahead, swing.across, swing.height);
        check("the plant's lash", at, kit, 0.05);
        let at = at_frame(&through(&florana, &mut assets, 0x16FA, 2, 9), 7.0).translation;
        let kit = Vec3::new(spit.second.ahead, spit.second.across, spit.second.height);
        check("the plant's lash's second ball", at, kit, 0.05);
        // Veldin's rangers: their legs' point 0, where their top is, and its, their rifle's
        // muzzle, as they begin to fire.
        for kind in [EnemyKind::Ranger, EnemyKind::RangerCover] {
            let ranger = rules(kind).ranger.expect("a ranger");
            for (what, class, kit) in [
                ("waist", 0x1AE6, ranger.waist),
                ("muzzle", 0x19C1, ranger.muzzle),
            ] {
                let at = at_frame(&through(&core, &mut assets, class, 0, 2), 0.0);
                let kit = Vec3::new(kit.ahead, kit.across, kit.height);
                check(&format!("{kind:?}'s {what}"), at.translation, kit, 0.05);
            }
        }
        // Florana's boss: his hand and his blade, 1 u along his point 0's x axis, through his
        // cut's two swings (sequence 14), and his hand and the blade's way as he lets go
        // (frame 16 of sequence 16).
        let boss = rules(EnemyKind::Boss).boss.expect("a boss");
        let kit = |point: &Point| Vec3::new(point.ahead, point.across, point.height);
        let cut = through(&florana, &mut assets, 0x16CB, 0, 14);
        let frames = [22.5, 24.0, 25.5, 27.5, 44.0, 46.0, 48.0, 49.5];
        for (balls, frame) in boss.cut.balls.iter().zip(frames) {
            let at = at_frame(&cut, frame);
            let what = format!("the boss's hand at {frame}");
            check(&what, at.translation, kit(&balls.hand), 0.05);
            let tip = at.translation + (at.rotation * Vec3::X).normalize();
            check(
                &format!("{what}, along his blade"),
                tip,
                kit(&balls.tip),
                0.1,
            );
        }
        let at = at_frame(&through(&florana, &mut assets, 0x16CB, 0, 16), 16.0);
        let throw = &boss.throw;
        check("the boss's throw", at.translation, kit(&throw.hand), 0.05);
        let way = -(at.rotation * Vec3::X).normalize();
        check("the boss's blade's way", way, kit(&throw.way), 0.05);

        // The Aquatos sewers' crawlers, from level 28's core: the ball of each one's lunge,
        // its point 0 as it rushes in (frame 15 of sequence 4).
        let sewers = Core::read_uya(&mut disc, 28).expect("the sewers");
        for (kind, class) in [
            (EnemyKind::CrawlerSmall, 0x1B5D),
            (EnemyKind::CrawlerMid, 0x1B5E),
            (EnemyKind::CrawlerBig, 0x1B5F),
        ] {
            let at = at_frame(&through(&sewers, &mut assets, class, 0, 4), 15.0).translation;
            let swing = &rules(kind).swing;
            let kit = Vec3::new(swing.ahead, swing.across, swing.height);
            check(&format!("{kind:?}'s lunge"), at, kit, 0.05);
        }
        // The sewers' lurker and dropper: their swipe's balls, point 0 at frame 17 and point
        // 1 at frame 28 of sequence 6, and their blobs' mouth, point 2 at frame 3.5 of
        // sequence 5.
        for (kind, class) in [(EnemyKind::Lurker, 0x199F), (EnemyKind::Dropper, 0x19C2)] {
            let rules = rules(kind);
            let lurker = rules.lurker.expect("a lurker");
            let swing = &rules.swing;
            let first = Vec3::new(swing.ahead, swing.across, swing.height);
            let second = &lurker.second;
            let second = Vec3::new(second.ahead, second.across, second.height);
            let muzzle = &lurker.muzzle;
            let muzzle = Vec3::new(muzzle.ahead, muzzle.across, muzzle.height);
            for (what, point, sequence, frame, kit) in [
                ("swipe", 0, 6, 17.0, first),
                ("second ball", 1, 6, 28.0, second),
                ("mouth", 2, 5, 3.5, muzzle),
            ] {
                let at = at_frame(
                    &through(&sewers, &mut assets, class, point, sequence),
                    frame,
                );
                check(&format!("{kind:?}'s {what}"), at.translation, kit, 0.05);
            }
        }

        // The Crash Site's heavy: its guns, point 2 at frame 2 and point 3 at frame 4 of
        // sequence 4, as each first fires.
        let crash = Core::read_uya(&mut disc, 17).expect("the Crash Site");
        for kind in [EnemyKind::Heavy, EnemyKind::HeavyRooted] {
            let heavy = rules(kind).heavy.expect("a heavy");
            for (gun, (point, frame)) in heavy.muzzles.iter().zip([(2, 2.0), (3, 4.0)]) {
                let at = at_frame(&through(&crash, &mut assets, 0x1C08, point, 4), frame);
                let kit = Vec3::new(gun.ahead, gun.across, gun.height);
                check(
                    &format!("{kind:?}'s gun {point}"),
                    at.translation,
                    kit,
                    0.05,
                );
            }
        }
        // Its sparker: its hands, points 3 and 4 at frame 8 of sequence 4, as it zaps.
        let sparker = rules(EnemyKind::Sparker).sparker.expect("a sparker");
        for (hand, point) in sparker.hands.iter().zip([3, 4]) {
            let at = at_frame(&through(&crash, &mut assets, 0x1BDC, point, 4), 8.0);
            let kit = Vec3::new(hand.ahead, hand.across, hand.height);
            check(
                &format!("the sparker's hand {point}"),
                at.translation,
                kit,
                0.05,
            );
        }

        // Its trooper: its legs' point 0, where its top is, as each aims, and its top's, its
        // rifle's muzzle, as it fires.
        let trooper = rules(EnemyKind::Trooper).trooper.expect("a trooper");
        let flying = rules(EnemyKind::TrooperFlying).trooper.expect("a trooper");
        let jet = flying.jet.expect("it flies");
        for (what, class, sequence, kit) in [
            ("waist", 0x1625, 8, trooper.waist),
            ("waist crouched", 0x1625, 12, trooper.waist_crouched),
            ("waist flying", 0x1625, jet.sequence, jet.waist),
            ("muzzle", 0x1610, 9, trooper.muzzle),
            ("muzzle crouched", 0x1610, 13, trooper.muzzle),
        ] {
            let at = at_frame(&through(&crash, &mut assets, class, 0, sequence), 0.0);
            let kit = Vec3::new(kit.ahead, kit.across, kit.height);
            check(&format!("the trooper's {what}"), at.translation, kit, 0.05);
        }

        // Marcadia's bruiser: its gun, held on its point 0, as each shot leaves it, and that
        // and its hand through its swipe.
        let marcadia = Core::read_uya(&mut disc, 4).expect("Marcadia");
        let model = marcadia.moby_class(0x194E).expect("the gun");
        let gun = Transform::from_matrix(binds(&model)[model.points[0].expect("its muzzle")]);
        let bruiser = rules(EnemyKind::Bruiser).bruiser.expect("a bruiser");
        let mut hand = |sequence, ticks: u32| {
            through(&marcadia, &mut assets, 0x16E5, 0, sequence)[ticks as usize].1
        };
        let point = |at: &Point| Vec3::new(at.ahead, at.across, at.height);
        let strays = bruiser.strays.iter().map(|stray| (5, &stray.gun));
        let volley = bruiser.shots.iter().map(|gun| (6, gun));
        for (sequence, kit) in strays.chain(volley) {
            let held = hand(sequence, kit.ticks) * gun;
            let what = format!("the bruiser's muzzle in {sequence} at {}", kit.ticks);
            check(&what, held.translation, point(&kit.muzzle), 0.05);
            let way = ahead_right_up(held.forward().as_vec3());
            let (right, up) = (kit.right_degrees.to_radians(), kit.up_degrees.to_radians());
            let kit = Vec3::new(right.cos() * up.cos(), right.sin() * up.cos(), up.sin());
            let off = way.angle_between(kit).to_degrees();
            assert!(off < 1.5, "{what} points {off}° off");
        }
        for kit in &bruiser.swipe {
            let at = hand(22, kit.ticks);
            check("the bruiser's hand", at.translation, point(&kit.hand), 0.05);
            check(
                "the bruiser's swiping gun",
                (at * gun).translation,
                point(&kit.gun),
                0.05,
            );
        }

        // Obani Gemini's flying sparker: its hands, as the Crash Site's.
        let gemini = Core::read_uya(&mut disc, 11).expect("Obani Gemini");
        let sparker = rules(EnemyKind::SparkerFlying).sparker.expect("a sparker");
        for (hand, on) in sparker.hands.iter().zip([3, 4]) {
            let at = at_frame(&through(&gemini, &mut assets, 0x1B6C, on, 4), 8.0);
            let what = format!("the flying sparker's hand {on}");
            check(&what, at.translation, point(hand), 0.05);
        }
        // Its arcer: its muzzle, point 0, as its arc leaves it, at frame 3 of sequence 24.
        let arcer = rules(EnemyKind::Arcer).arcer.expect("an arcer");
        let at = &through(&gemini, &mut assets, 0x1BF6, 0, arcer.fire)[arcer.fire_ticks as usize];
        assert_eq!(at.0, 3.0, "the frame its arc leaves on");
        check(
            "the arcer's muzzle",
            at.1.translation,
            point(&arcer.muzzle),
            0.05,
        );

        // Koros's drone: its muzzle, point 0, as it fires, as sequence 6 begins.
        let koros = Core::read_uya(&mut disc, 14).expect("Koros");
        let drone = rules(EnemyKind::Drone).drone.expect("a drone");
        let at = through(&koros, &mut assets, 0x16CA, 0, 6)[0].1;
        check(
            "the drone's muzzle",
            at.translation,
            point(&drone.muzzle),
            0.05,
        );

        // Its strider: its turret on its legs' point 0, each gun's muzzle off points 7 and 8
        // as it fires (0x3542E8), and its tubes off points 0 and 1 as they send its missiles
        // up (`strider_launch_missile`).
        let strider = rules(EnemyKind::Strider).strider.expect("a strider");
        let mut turret = |point, sequence| -> Vec<Transform> {
            let legs = through(&koros, &mut assets, 0x1699, 0, sequence);
            let turret = through(&koros, &mut assets, 0x169B, point, sequence);
            legs.iter()
                .zip(turret)
                .map(|(on, at)| on.1 * at.1)
                .collect()
        };
        for (arm, on, barrel) in [(0, 7, 0.25), (1, 8, -0.25)] {
            let at = turret(on, strider.fire)[strider.gun_ticks[arm] as usize];
            let muzzle = at.translation + at.rotation * Vec3::new(barrel, 0.3875, -0.15);
            let what = format!("the strider's muzzle {arm}");
            check(&what, muzzle, point(&strider.muzzles[arm]), 0.05);
        }
        for (tube, outward) in [(0, 0.175), (1, -0.175)] {
            let at = turret(tube, strider.launch)[0].translation;
            let leaves = at + Vec3::new(outward, 0.15, 0.0);
            let what = format!("the strider's tube {tube}");
            check(&what, leaves, point(&strider.tubes[tube]), 0.05);
        }

        // Metropolis's marauder: its gun's muzzle, point 2, as a bolt leaves it in the air
        // and on foot; its gun's ball, 0.75 u back from there, and its hand, point 3,
        // through its swipe; and the ticks of the keyframes its gun comes up and fires from.
        let metropolis = Core::read_uya(&mut disc, 16).expect("Metropolis");
        let marauder = rules(EnemyKind::Marauder).marauder.expect("a marauder");
        let jetpack = marauder.jetpack.expect("its jetpack");
        for (sequence, kit) in [(jetpack.fire, &jetpack.gun), (marauder.fire, &marauder.gun)] {
            let at = through(&metropolis, &mut assets, 0x1B39, 2, sequence)[kit.ticks as usize].1;
            let what = format!("the marauder's muzzle in {sequence}");
            check(&what, at.translation, point(&kit.muzzle), 0.05);
            let way = ahead_right_up(at.forward().as_vec3());
            let (right, up) = (kit.right_degrees.to_radians(), kit.up_degrees.to_radians());
            let kit = Vec3::new(right.cos() * up.cos(), right.sin() * up.cos(), up.sin());
            let off = way.angle_between(kit).to_degrees();
            assert!(off < 1.5, "{what} points {off}° off");
        }
        let swing = rules(EnemyKind::Marauder).sequences.swing;
        let gun = through(&metropolis, &mut assets, 0x1B39, 2, swing);
        let hand = through(&metropolis, &mut assets, 0x1B39, 3, swing);
        for kit in &marauder.swipe {
            let (gun, hand) = (gun[kit.ticks as usize].1, hand[kit.ticks as usize].1);
            let ball = gun.translation - gun.forward() * 0.75;
            check("the marauder's gun's ball", ball, point(&kit.gun), 0.05);
            check(
                "the marauder's hand",
                hand.translation,
                point(&kit.hand),
                0.05,
            );
        }
        let clips = part_clips(&metropolis.moby_class(0x1B39).expect("the marauder"));
        let reaches = |sequence, key: usize| -> f32 {
            let keyframes = &clips[&sequence].keyframes;
            let last = keyframes.len() - 1;
            keyframes[..key.min(last)].iter().map(|key| key.ticks).sum()
        };
        assert_eq!(reaches(marauder.raise, 3), marauder.raise_from as f32);
        assert_eq!(reaches(marauder.fire, 12), marauder.fire_from as f32);

        // Qwark's Hideout's gnome: each blade's ball midway between two of its points, through
        // its cuts.
        let hideout = Core::read_uya(&mut disc, 19).expect("Qwark's Hideout");
        let gnome = rules(EnemyKind::Gnome).gnome.expect("a gnome");
        for (cut, [a, b]) in gnome.cuts.iter().zip([[3, 4], [1, 2]]) {
            let [a, b] = [a, b].map(|on| through(&hideout, &mut assets, 0x1C13, on, cut.sequence));
            for (ticks, kit) in &cut.path {
                // Past its last key it holds.
                let on = (*ticks as usize).min(a.len() - 1);
                let ball = (a[on].1.translation + b[on].1.translation) / 2.0;
                let what = format!("the gnome's blade in {} at {ticks}", cut.sequence);
                check(&what, ball, point(kit), 0.1);
            }
        }
        // Its hover guard: its guns, points 3 and 2, as each fires; its swipe's ball, 0.6 of
        // the way out to point 3 and 0.3 u up; and its torso's swipe's, 0.7 of the way to
        // point 2.
        let guard = rules(EnemyKind::Guard).guard.expect("a guard");
        for ((ticks, kit), on) in guard.guns.iter().zip([3, 2]) {
            let at = through(&hideout, &mut assets, 0x1AB8, on, guard.fire)[*ticks as usize].1;
            let what = format!("the guard's gun {on}");
            check(&what, at.translation, point(kit), 0.05);
        }
        let swing = rules(EnemyKind::Guard).sequences.swing;
        let swipe = through(&hideout, &mut assets, 0x1AB8, 3, swing);
        for (ticks, kit) in &guard.swipe {
            let ball = swipe[*ticks as usize].1.translation * 0.6 + Vec3::Y * 0.3;
            check(
                &format!("the guard's swipe at {ticks}"),
                ball,
                point(kit),
                0.05,
            );
        }
        let claw = through(&hideout, &mut assets, 0x1AB8, 2, guard.torso.swipe);
        for (ticks, kit) in &guard.torso.path {
            let ball = claw[*ticks as usize].1.translation * 0.7;
            check(
                &format!("the torso's swipe at {ticks}"),
                ball,
                point(kit),
                0.05,
            );
        }
        // Its body is whole with every bangle but the one under its first piece.
        let pieces = read_enemy(&hideout, EnemyKind::Guard, 0x1AB8)
            .expect("the guard")
            .pieces;
        let slots = pieces
            .iter()
            .fold(0u16, |mask, (slot, ..)| mask | 1 << slot);
        assert_eq!(slots, 0x1FFF, "{slots:#x}");
    }
}
