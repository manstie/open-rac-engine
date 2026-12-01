//! The Hypershot's models from the user's UYA disc (PLAN.md P1.23, `hero-controller.md`,
//! "The Hypershot"): the gadget (class 0xD0) and its hook (0xD1) for the rig
//! ([`rac_rig::RigHypershot`]), and the targets, swing (0x323) and pull (0x2F6), for the
//! demo ([`rac_demo::HypershotTargetModels`]). Each is its class's mesh at rest; nothing is
//! stored.
//!
//! - The gadget and hook are in every level's core; the targets only where levels place
//!   them, so they come from the Starship Phoenix's ([`TARGETS_LEVEL`]) [data: every UYA
//!   level's core scanned].
//! - UYA wears the gadget on joint 55, his right forearm, with the joint's axes (weapon row
//!   0x0B, attach matrix 1). It is moved once into the rig's forearm space (the model's
//!   axes at the joint) from the joint's turn at rest in UYA's hero, and its rope leaves
//!   from its joint 8 (its point 1).
//! - The hook's claws spread across its class's y and z, its head along its −y [data: its
//!   mesh's extent]; it is turned so that axis lies along the rig's −Z, the way it flies
//!   [simplified: the game's turn of the hook in flight isn't read].

use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use rac_formats::FormatError;
use rac_formats::level::Core;
use rac_formats::moby::MobyClass;
use rac_rig::{GunData, HypershotData, Paint, RigHypershot, Surface, joint};

use crate::hero_anims::{binds, rest_orientation};
use crate::hero_model::{ImportError, ImportPaint, material};
use crate::shot_models::{plain_mesh, read_class};

/// The Hypershot's class, and its hook's.
pub const GADGET: u32 = 0xD0;
pub const HOOK: u32 = 0xD1;
/// The swing and pull targets' classes.
pub const SWING_TARGET: u32 = 0x323;
pub const PULL_TARGET: u32 = 0x2F6;
/// The level whose core has both targets' classes: the Starship Phoenix.
pub const TARGETS_LEVEL: usize = 3;
/// The gadget's joint the rope leaves from.
const ROPE_JOINT: usize = 8;

/// A model read from the disc, waiting for its images.
#[derive(Debug, Clone, PartialEq)]
pub struct DiscPart {
    pub surfaces: Vec<Surface>,
    pub paints: Vec<ImportPaint>,
}

/// The Hypershot read from the disc.
#[derive(Resource, Debug, Default)]
pub struct DiscHypershot {
    pub gadget: Option<(DiscPart, Vec3)>,
    pub hook: Option<DiscPart>,
    pub swing_target: Option<DiscPart>,
    pub pull_target: Option<DiscPart>,
}

/// The gadget from `core` (Veldin's), worn as `hero` (Veldin's) wears it on his forearm,
/// and where its rope leaves it.
pub fn import_gadget(core: &Core, hero: &MobyClass) -> Result<(DiscPart, Vec3), ImportError> {
    let forearm = hero
        .joints
        .get(joint::FOREARM_R)
        .ok_or_else(|| FormatError::Invalid {
            what: "hero",
            address: joint::FOREARM_R as u32,
            detail: format!("the hero has {} joints", hero.joints.len()),
        })?;
    let turn = rest_orientation(forearm);
    let (mut surfaces, paints) = read_class(core, GADGET, 1.0)?;
    for surface in &mut surfaces {
        for position in &mut surface.positions {
            *position = turn * *position;
        }
        for normal in &mut surface.normals {
            *normal = turn * *normal;
        }
    }
    let class = core.moby_class(GADGET)?;
    let rope_from = binds(&class)
        .get(ROPE_JOINT)
        .map_or(Vec3::ZERO, |bind| turn * bind.w_axis.truncate());
    Ok((DiscPart { surfaces, paints }, rope_from))
}

/// The hook from `core`, its head along −Z.
pub fn import_hook(core: &Core) -> Result<DiscPart, ImportError> {
    let mut part = import_part(core, HOOK)?;
    // Bevy's +x (the class's −y) onto −Z.
    let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    for surface in &mut part.surfaces {
        for position in &mut surface.positions {
            *position = turn * *position;
        }
        for normal in &mut surface.normals {
            *normal = turn * *normal;
        }
    }
    Ok(part)
}

/// Class `class` from `core`, at rest.
pub fn import_part(core: &Core, class: u32) -> Result<DiscPart, ImportError> {
    let (surfaces, paints) = read_class(core, class, 1.0)?;
    Ok(DiscPart { surfaces, paints })
}

/// Gives the rig the gadget and hook, and the demo the targets.
pub fn register_disc_hypershot(
    mut commands: Commands,
    pending: Option<ResMut<DiscHypershot>>,
    mut hypershot: ResMut<RigHypershot>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut bindposes: ResMut<Assets<SkinnedMeshInverseBindposes>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(mut pending) = pending else {
        return;
    };
    let mut painted = |part: DiscPart| -> Vec<Surface> {
        part.surfaces
            .into_iter()
            .zip(part.paints)
            .map(|(mut surface, paint)| {
                surface.paint = Paint::Own(materials.add(material(paint, &mut images)));
                surface
            })
            .collect()
    };
    let gun = |surfaces| GunData {
        item: None,
        level: 0,
        surfaces,
        skeleton: None,
        frame: None,
        rope_from: Vec3::ZERO,
    };
    if let (Some((gadget, rope_from)), Some(hook)) = (pending.gadget.take(), pending.hook.take()) {
        let data = HypershotData {
            gadget: gun(painted(gadget)),
            on_forearm: true,
            rope_from,
            hook: gun(painted(hook)),
        };
        hypershot.set(data, &mut meshes, &mut bindposes);
        info!("the Hypershot's models from the disc");
    }
    let mut target = |part: Option<DiscPart>| -> Vec<(Handle<Mesh>, Handle<StandardMaterial>)> {
        part.map(&mut painted)
            .into_iter()
            .flatten()
            .filter_map(|surface| {
                let Paint::Own(material) = &surface.paint else {
                    return None;
                };
                Some((meshes.add(plain_mesh(&surface)), material.clone()))
            })
            .collect()
    };
    let models = rac_demo::HypershotTargetModels {
        swing: target(pending.swing_target.take()),
        pull: target(pending.pull_target.take()),
    };
    if !models.swing.is_empty() || !models.pull.is_empty() {
        commands.insert_resource(models);
    }
    commands.remove_resource::<DiscHypershot>();
}

/// Reads the real disc: `OPENRAC_SOURCE_DIR` names the folder of the user's disc images.
#[cfg(test)]
mod disc_tests {
    use super::*;

    #[test]
    #[ignore = "needs game discs"]
    fn the_hypershot_its_hook_and_its_targets_are_textured_and_of_their_size() {
        let folder = std::env::var("OPENRAC_SOURCE_DIR").expect("set OPENRAC_SOURCE_DIR");
        let (_, mut disc) = crate::discs::find(
            std::path::Path::new(&folder),
            crate::discs::Release::UyaNtsc,
        )
        .expect("a UYA NTSC-U disc");
        let core = Core::read_uya(&mut disc, crate::hero_anims::LEVEL).unwrap();
        let hero = core.hero().unwrap();
        let (gadget, rope_from) = import_gadget(&core, &hero).unwrap();
        let hook = import_hook(&core).unwrap();
        // Its claws spread across its flight, its head ahead of where the rope ties on.
        let ps: Vec<Vec3> = hook
            .surfaces
            .iter()
            .flat_map(|s| s.positions.clone())
            .collect();
        let mean = ps.iter().sum::<Vec3>() / ps.len() as f32;
        assert!(mean.z < 0.0, "{mean}");
        let phoenix = Core::read_uya(&mut disc, TARGETS_LEVEL).unwrap();
        let swing = import_part(&phoenix, SWING_TARGET).unwrap();
        let pull = import_part(&phoenix, PULL_TARGET).unwrap();
        let size = |part: &DiscPart| {
            let (low, high) = part.surfaces.iter().flat_map(|s| &s.positions).fold(
                (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                |(low, high), &p| (low.min(p), high.max(p)),
            );
            high - low
        };
        for (name, part) in [
            ("gadget", &gadget),
            ("hook", &hook),
            ("swing target", &swing),
            ("pull target", &pull),
        ] {
            assert!(!part.surfaces.is_empty(), "{name}");
            assert!(
                part.paints.iter().any(|paint| paint.texture.is_some()),
                "{name}"
            );
            let size = size(part);
            eprintln!("{name}: {size}");
            // Each is a hand's size to a few units across.
            assert!(
                size.max_element() > 0.1 && size.max_element() < 4.0,
                "{name}: {size}"
            );
        }
        // The rope leaves the gadget near the forearm, not off in the level.
        assert!(rope_from.length() < 1.0, "{rope_from}");
    }
}
