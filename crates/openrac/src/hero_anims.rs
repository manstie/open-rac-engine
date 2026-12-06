//! The hero's animations from the user's own UYA disc, as clips for the hero kit's rig
//! (PLAN.md P1.17). Nothing here is stored: it's read from the disc at start-up.
//!
//! - The skeleton and every sequence come from Veldin's core, which has all 127
//!   (`docs/research/disc-layout.md`, "Level data").
//! - Which sequence each move plays, and where it starts, is UYA's own choice, read in its
//!   code (`docs/research/hero-controller.md`, "Animations per state"), and so are the
//!   fidgets' rules and the walk's change of stride.
//! - The rig's joints are UYA's, so [`SkeletonMap`] gives each rig joint its UYA joint's
//!   turn from rest relative to its parent's, its offset from where UYA has it at rest, so
//!   every model the rig wears keeps its own proportions, and its scale: UYA squashes the
//!   hero by scaling his root, and works his face by scaling as much as turning.
//! - Clank and the heli-pack on his back play their own classes' sequences, joint for
//!   joint, chosen by UYA's back table ([`back_animations`]); the models carry them as
//!   attachments on their own skeletons (`hero_model.rs`).
//! - So does the wrench in his hand: each attack plays its own sequence frame for frame
//!   with the hero's, which stretches the wrench out from the fist ([`wrench_animations`]).
//! - With a gun in hand his arms hold it as UYA's hold classes have them, laid over the
//!   body's moves keyframe for keyframe ([`hold_animations`]).

use std::collections::BTreeMap;

use bevy::math::{Affine3A, Mat3, Mat4, Quat, Vec3};
use rac_formats::FormatError;
use rac_formats::level::Core;
use rac_formats::moby::{Joint, Keyframe, MobyClass};
use rac_rig::{
    BackAnimations, BackHold, BackRow, BackSwap, FidgetRule, FlipSide, HoldAnimations, JumpTiming,
    Landing, LineUpError, RigAnimations, RigClip, RigKeyframe, RigMove, SkeletonMap, SourceJoint,
    WrenchAnimations, model,
};

use crate::hero_model::ImportError;

/// Veldin: a new game starts here, and its core holds every one of the hero's sequences.
pub const LEVEL: usize = 1;

/// UYA's sequence for each move, whether it loops, and the keyframe the game starts it at.
/// A landing finishes its jump's own sequence from two keyframes past the one the game
/// lands it on (`hero_change_state` sets it per jump), and a fall's has a sequence of its
/// own, started deeper after a long fall. The guns' firing animations are their own
/// sequence numbers (`weapons.md`, "The hero's side of firing"), played once from the
/// start by each shot (`uyantsc-veldin-fire-2`: the N60's 51 at its own pace).
const MOVES: &[(RigMove, usize, bool, usize)] = &[
    (RigMove::Idle, 0, true, 0),
    (RigMove::IdleHurt, 74, true, 0),
    (RigMove::Fidget(0), 1, false, 0),
    (RigMove::Fidget(1), 2, false, 0),
    (RigMove::Fidget(2), 73, false, 0),
    (RigMove::Fidget(3), 78, false, 0),
    (RigMove::SetOff, 3, true, 15),
    (RigMove::Run, 4, true, 16),
    (RigMove::StrafeBack, 20, true, 0),
    // Wading's own sequence, which Ratchet's class has (`hero-controller.md`, "Wading").
    (RigMove::Wade, 80, true, 0),
    (RigMove::Skid, 6, false, 0),
    (RigMove::RunSkid, 5, false, 0),
    (RigMove::Crouch, 13, false, 2),
    (RigMove::CrouchMove, 14, true, 0),
    (RigMove::FallStart, 10, false, 0),
    (RigMove::Fall, 11, true, 0),
    (RigMove::Land(Landing::Fall), 12, false, 9),
    (RigMove::Land(Landing::LongFall), 12, false, 4),
    (RigMove::Land(Landing::Jump), 7, false, 14),
    (RigMove::Land(Landing::RunJump), 9, false, 13),
    (RigMove::Land(Landing::Flip(FlipSide::Left)), 28, false, 26),
    (RigMove::Land(Landing::Flip(FlipSide::Right)), 29, false, 26),
    (
        RigMove::Land(Landing::Flip(FlipSide::Forward)),
        30,
        false,
        26,
    ),
    (RigMove::Land(Landing::Flip(FlipSide::Back)), 31, false, 26),
    (RigMove::Land(Landing::HeliJump), 21, false, 32),
    (RigMove::Land(Landing::WallJump), 35, false, 12),
    (RigMove::Land(Landing::WaterJump), 89, false, 16),
    (RigMove::Land(Landing::LedgeJump), 34, false, 21),
    (RigMove::Land(Landing::DoubleJump), 22, false, 21),
    (RigMove::Jump, 7, false, 0),
    (RigMove::RunJump, 9, false, 0),
    (RigMove::LongJump, 18, false, 0),
    (RigMove::Flip(FlipSide::Left), 28, false, 0),
    (RigMove::Flip(FlipSide::Right), 29, false, 0),
    (RigMove::Flip(FlipSide::Forward), 30, false, 0),
    (RigMove::Flip(FlipSide::Back), 31, false, 0),
    (RigMove::HeliJump, 21, false, 0),
    (RigMove::WallJump, 35, false, 0),
    (RigMove::WaterJump, 89, false, 0),
    (RigMove::LedgeJump, 34, false, 0),
    (RigMove::GrindJump, 72, false, 0),
    (RigMove::GrindSwitch, 30, false, 0),
    (RigMove::DoubleJump, 22, false, 3),
    (RigMove::Glide, 19, true, 0),
    (RigMove::Combo(0), 23, false, 0),
    (RigMove::Combo(1), 24, false, 0),
    (RigMove::Combo(2), 25, false, 0),
    (RigMove::JumpAttack, 40, false, 0),
    (RigMove::Throw, 26, false, 0),
    (RigMove::Hit, 16, false, 0),
    // State 177's entry (0x4E9828), on a hazard floor; the game blends it in over 12 frames.
    (RigMove::FloorHit, 99, false, 0),
    (RigMove::LedgeGrab, 32, false, 1),
    (RigMove::LedgeHang, 33, true, 0),
    (RigMove::ShimmyLeft, 36, true, 0),
    (RigMove::ShimmyRight, 37, true, 0),
    (RigMove::Grind, 44, true, 0),
    (RigMove::GrindAttack(0), 70, false, 0),
    (RigMove::GrindAttack(1), 71, false, 0),
    (RigMove::ZipLine, 90, true, 0),
    // The Hypershot's (`hero-controller.md`, "The Hypershot"): the hook fired (35), the pull
    // (36) and its arrival, the swing's start and the swing (43), timed by the pendulum.
    (RigMove::HookOut, 42, false, 0),
    (RigMove::Pulled, 43, false, 0),
    (RigMove::PullArriving, 16, false, 0),
    (RigMove::SwingStart, 47, false, 0),
    (RigMove::Swing, 48, false, 0),
    (RigMove::Swim, 54, true, 0),
    (RigMove::SwimIdle, 55, true, 0),
    (RigMove::SwimFast, 56, true, 0),
    (RigMove::SurfaceSwim, 82, true, 0),
    (RigMove::SurfaceIdle, 53, true, 0),
    (RigMove::Dead, 64, false, 0),
    (RigMove::Fire(41), 41, false, 0),
    (RigMove::Fire(46), 46, false, 0),
    (RigMove::Fire(49), 49, false, 0),
    (RigMove::Fire(51), 51, false, 0),
    (RigMove::Fire(103), 103, false, 0),
    (RigMove::GloveThrow, 41, false, 7),
    (RigMove::FireArms(41), 41, false, 0),
    (RigMove::FireArms(52), 52, false, 0),
    (RigMove::FireArms(57), 57, false, 0),
    (RigMove::FireArms(61), 61, false, 0),
    (RigMove::FireArms(65), 65, false, 0),
];

/// The idle's fidgets, by [`RigMove::Fidget`] number: sequences 1 and 2 about every 10 s,
/// 73 every 8 s (where nothing is within 8 u overhead, which the rig can't see, and not
/// with a gun in both hands), and 78 at low health (UYA's table at 0x2F4370 and
/// `hero_fidget_pick`).
const FIDGETS: [FidgetRule; 4] = [
    FidgetRule {
        interval: 10.0,
        cooldown: 5.5,
        low_health: false,
        two_hands: true,
    },
    FidgetRule {
        interval: 10.0,
        cooldown: 5.5,
        low_health: false,
        two_hands: true,
    },
    FidgetRule {
        interval: 8.0,
        cooldown: 5.0,
        low_health: false,
        two_hands: false,
    },
    FidgetRule {
        interval: 4.0,
        cooldown: 2.5,
        low_health: true,
        two_hands: true,
    },
];

/// Keyframes the walk moves on by when it changes to running, and to setting off (UYA
/// 0x1DBE60).
const WALK_PHASE: [usize; 2] = [1, 5];

/// How UYA times each jump's air animation to its arc (`hero_change_state`;
/// `hero-controller.md`, "Landings"): the push-off's ticks (the profile's
/// `pushoff_ticks`), the frames shown at the apex and on landing, and the keyframe its
/// landing plays from two keyframes on. The double jump isn't timed to its apex.
const JUMPS: &[(RigMove, u32, f32, f32, usize)] = &[
    (RigMove::Jump, 1, 18.0, 30.0, 12),
    (RigMove::RunJump, 1, 18.0, 29.0, 11),
    (RigMove::LongJump, 5, 18.0, 29.0, 10),
    (RigMove::Flip(FlipSide::Left), 1, 18.0, 31.0, 24),
    (RigMove::Flip(FlipSide::Right), 1, 18.0, 31.0, 24),
    (RigMove::Flip(FlipSide::Forward), 1, 18.0, 31.0, 24),
    (RigMove::Flip(FlipSide::Back), 1, 18.0, 31.0, 24),
    (RigMove::DoubleJump, 0, 32.0, 43.0, 19),
    (RigMove::HeliJump, 9, 50.0, 64.0, 30),
    (RigMove::WallJump, 9, 12.0, 20.0, 10),
    (RigMove::WaterJump, 5, 18.0, 28.0, 14),
    (RigMove::LedgeJump, 4, 20.0, 29.0, 19),
];
/// UYA counts two frames to a keyframe when it times a jump, and one in the ledge jump
/// (`jump_anim_factor`).
const JUMP_KEYFRAME_FRAMES: f32 = 2.0;
const LEDGE_JUMP_KEYFRAME_FRAMES: f32 = 1.0;

/// The parts on the hero's back, by the names the models and clips give them, and their
/// classes in the core: the heli-pack (Clank's arms and rotors) leads, then Clank
/// (`moby-format.md`, "Clank and the heli-pack on the hero's back").
pub const BACK_PARTS: [(&str, u32); 2] = [("heli-pack", 0x25F), ("clank", 0x259)];
/// UYA's back table for the heli-pack (0x1DBE18): the hero's sequence, then the pack's and
/// Clank's. The idle's rows are Clank's fidgets.
const HELI_PACK_ROWS: [(usize, u8, u8); 5] =
    [(0, 4, 10), (0, 3, 9), (0, 7, 13), (21, 5, 11), (18, 8, 14)];
/// The sequence both rest in.
const BACK_REST: u8 = 1;
/// The pack worn in the heli-pack's place in the water: the Hydro-Pack, item 4's class,
/// in the core with the others (`moby-format.md`, "The Hydro-Pack in the water").
pub const WATER_PACK: (&str, u32) = ("hydro-pack", 0x261);
/// UYA's back table for item 4 (0x1DBE30): the surface swim's sequence with the pack's and
/// Clank's.
const HYDRO_PACK_ROWS: [(usize, u8, u8); 2] = [(82, 3, 15), (82, 4, 16)];
/// The surface swim starts its sequence blended over 17 ticks (`hero_change_state`), and
/// the back follows at the same pace.
const SURFACE_SWIM_BLEND: f32 = 17.0;
/// The moves `hero_in_water` counts, which put the Hydro-Pack on; the water jump keeps it
/// on.
const IN_WATER: [RigMove; 5] = [
    RigMove::Swim,
    RigMove::SwimIdle,
    RigMove::SwimFast,
    RigMove::SurfaceSwim,
    RigMove::SurfaceIdle,
];
/// The wrench, by the name the models and clips give it, and its class in the core.
pub const WRENCH_PART: (&str, u32) = ("wrench", 0x47);
/// The wrench's sequence for each attack, which `hero_change_state` starts with the
/// hero's (`moby-format.md`, "The wrench's own swings"), and the one it stands in.
const WRENCH_ROWS: [(RigMove, u8); 6] = [
    (RigMove::Combo(0), 3),
    (RigMove::Combo(1), 4),
    (RigMove::Combo(2), 5),
    (RigMove::JumpAttack, 10),
    (RigMove::GrindAttack(0), 12),
    (RigMove::GrindAttack(1), 13),
];
const WRENCH_REST: u8 = 1;
/// The wrench's animation runs a tick, half an attack's frame, ahead of the hero's
/// (`hero-controller.md`, "The wrench's line, from the animations").
const WRENCH_LEAD_FRAMES: f32 = 0.5;
/// The heli and long jumps blend their clips in over 5 ticks (`hero_change_state`), and
/// the back follows at the same pace.
const JUMP_BLEND: f32 = 5.0;
/// While he glides the heli-pack spins its rotors, blended in over 10 ticks
/// (`heli_pack_update`).
const GLIDE_ROTOR: (u8, f32) = (6, 10.0);

/// UYA's class axes (x forward, y left, z up) to the hero's local space in Bevy (x right,
/// y up, z back). It's a rotation, so quaternions' vector parts map the same way.
pub fn to_bevy(v: Vec3) -> Vec3 {
    Vec3::new(-v.y, v.z, -v.x)
}

fn quat_to_bevy(q: Quat) -> Quat {
    let v = to_bevy(Vec3::new(q.x, q.y, q.z));
    Quat::from_xyzw(v.x, v.y, v.z, q.w)
}

/// A joint's orientation at rest in the hero's space. Most joints aren't turned at rest,
/// but some are: the hero's legs by 0.7°, Clank's face, the whole wrench
/// (`moby-format.md`, "Skeleton").
pub(crate) fn rest_orientation(joint: &Joint) -> Quat {
    quat_to_bevy(Quat::from_array(joint.rest_rotation()))
}

/// A scale along a joint's own axes, from UYA's axes to Bevy's: `to_bevy` permutes the
/// axes, with signs a scale doesn't have.
fn scale_to_bevy([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(y, z, x)
}

/// Each UYA joint relative to its parent in one keyframe, in UYA's units and axes: its
/// rotation, translation and scale.
fn locals(class: &MobyClass, keyframe: &Keyframe) -> Vec<(Quat, Vec3, Vec3)> {
    let rotations = (0..class.joints.len()).map(|index| Quat::from_array(keyframe.rotation(index)));
    placed(class, rotations, keyframe)
}

/// One keyframe of an arm's hold class as the hero's: its joints are the hero's from
/// `first` on, and its translations name the hero's joints (UYA's hold layers copy it
/// into a keyframe of the hero's, 0x437200). The hero's other joints stay unturned.
fn arm_locals(hero: &MobyClass, first: usize, keyframe: &Keyframe) -> Vec<(Quat, Vec3, Vec3)> {
    let rotations = (0..hero.joints.len()).map(|index| {
        index
            .checked_sub(first)
            .filter(|&own| own < keyframe.rotations.len())
            .map_or(Quat::IDENTITY, |own| {
                Quat::from_array(keyframe.rotation(own))
            })
    });
    placed(hero, rotations, keyframe)
}

/// Each of `class`'s joints with its rotation, at its rest offset and scale unless
/// `keyframe` moves or scales it.
fn placed(
    class: &MobyClass,
    rotations: impl Iterator<Item = Quat>,
    keyframe: &Keyframe,
) -> Vec<(Quat, Vec3, Vec3)> {
    let mut locals: Vec<(Quat, Vec3, Vec3)> = class
        .joints
        .iter()
        .zip(rotations)
        .map(|(joint, rotation)| (rotation, Vec3::from_array(joint.offset), Vec3::ONE))
        .collect();
    for entry in &keyframe.translations {
        if let Some(local) = locals.get_mut(entry.joint as usize) {
            local.1 = Vec3::from_array(entry.offset.map(|v| v as f32));
        }
    }
    for entry in &keyframe.scales {
        if let Some(local) = locals.get_mut(entry.joint as usize) {
            local.2 = Vec3::from_array(entry.scale);
        }
    }
    locals
}

/// Each joint's transform in the model for one keyframe, in its units and axes: its parent's,
/// times its translation, rotation and scale, so a scale carries to its children
/// (`moby-format.md`, "Posing a skeleton").
pub(crate) fn world(class: &MobyClass, keyframe: &Keyframe) -> Vec<Affine3A> {
    let mut world: Vec<Affine3A> = Vec::with_capacity(class.joints.len());
    for ((rotation, translation, scale), joint) in
        locals(class, keyframe).into_iter().zip(&class.joints)
    {
        let local = Affine3A::from_scale_rotation_translation(scale, rotation, translation);
        let parent = joint.parent.and_then(|p| world.get(p)).copied();
        world.push(parent.map_or(local, |parent| parent * local));
    }
    world
}

/// Each joint's skinning transform for one keyframe, in the hero's space (metres, Bevy
/// axes): what takes a vertex bound at rest to where the pose puts it. It's the joint's
/// transform times its inverse bind, as the game skins (`moby-format.md`, "Skeleton").
pub(crate) fn skinning(class: &MobyClass, keyframe: &Keyframe) -> Vec<Affine3A> {
    let into = into_bevy(class);
    world(class, keyframe)
        .into_iter()
        .zip(&class.joints)
        .map(|(posed, joint)| into * posed * inverse_bind(joint) * into.inverse())
        .collect()
}

/// UYA's axes to Bevy's, and class units to metres: conjugating a class's transform by
/// this gives it in the hero's space.
fn into_bevy(class: &MobyClass) -> Affine3A {
    let axes = Mat3::from_cols(to_bevy(Vec3::X), to_bevy(Vec3::Y), to_bevy(Vec3::Z));
    Affine3A::from_mat3(axes) * Affine3A::from_scale(Vec3::splat(class.unit()))
}

/// A joint's inverse bind as the class stores it, rows of a 3×4 matrix.
fn inverse_bind(joint: &Joint) -> Affine3A {
    let [r0, r1, r2] = joint.inverse_bind;
    Affine3A::from_mat3_translation(
        Mat3::from_cols(
            Vec3::new(r0[0], r1[0], r2[0]),
            Vec3::new(r0[1], r1[1], r2[1]),
            Vec3::new(r0[2], r1[2], r2[2]),
        ),
        Vec3::new(r0[3], r1[3], r2[3]),
    )
}

/// Each joint's place, turn and scale at rest in the hero's space, for a class worn as an
/// attachment ([`rac_rig::AttachmentData::binds`]).
pub(crate) fn binds(class: &MobyClass) -> Vec<Mat4> {
    let into = into_bevy(class);
    class
        .joints
        .iter()
        .map(|joint| Mat4::from(into * inverse_bind(joint).inverse() * into.inverse()))
        .collect()
}

/// Every sequence of a class worn as an attachment, by number: each joint's whole
/// transform from its parent in the hero's axes and metres, looping, as a moby's
/// sequences do.
pub(crate) fn part_clips(class: &MobyClass) -> BTreeMap<u8, RigClip> {
    let unit = class.unit();
    class
        .sequences
        .iter()
        .enumerate()
        .filter_map(|(number, sequence)| Some((u8::try_from(number).ok()?, sequence.as_ref()?)))
        .map(|(number, sequence)| {
            let keyframes = sequence
                .keyframes
                .iter()
                .map(|keyframe| {
                    let (rotations, offsets, scales) = locals(class, keyframe)
                        .into_iter()
                        .map(|(rotation, translation, scale)| {
                            (
                                quat_to_bevy(rotation),
                                to_bevy(translation * unit),
                                scale_to_bevy(scale.to_array()),
                            )
                        })
                        .collect();
                    RigKeyframe {
                        ticks: keyframe.ticks(),
                        frame: keyframe.stamp as f32 / 16.0,
                        rotations,
                        offsets,
                        scales,
                    }
                })
                .collect();
            let clip = RigClip {
                keyframes,
                looping: true,
                start: 0,
            };
            (number, clip)
        })
        .collect()
}

/// The clips of the parts on the hero's back ([`BACK_PARTS`], from Veldin's core) and UYA's
/// rules for them: the heli-pack's rows of the back table, his fidgets, the rotor while
/// he glides, and the Hydro-Pack in its place in the water.
pub fn back_animations(core: &Core) -> Result<BackAnimations, FormatError> {
    let mut back = BackAnimations {
        rest: vec![BACK_REST; BACK_PARTS.len()],
        ..Default::default()
    };
    for (name, class) in BACK_PARTS {
        back.parts.push(name.into());
        back.clips.push(part_clips(&core.moby_class(class)?));
    }
    for (hero, pack, clank) in HELI_PACK_ROWS {
        if hero == 0 {
            back.fidgets.push(vec![pack, clank]);
            continue;
        }
        // Every move that plays the hero's sequence, a jump's landing included.
        for &(movement, ..) in MOVES.iter().filter(|m| m.1 == hero) {
            back.follow.push(BackRow {
                movement,
                sequences: vec![pack, clank],
                blend: JUMP_BLEND,
            });
        }
    }
    let (sequence, blend) = GLIDE_ROTOR;
    back.holds.push(BackHold {
        movement: RigMove::Glide,
        part: 0,
        sequence,
        blend,
    });
    let (part, class) = WATER_PACK;
    back.swap = Some(BackSwap {
        part: part.into(),
        clips: part_clips(&core.moby_class(class)?),
        rest: BACK_REST,
        rows: HYDRO_PACK_ROWS
            .iter()
            .flat_map(|&(hero, pack, clank)| {
                MOVES
                    .iter()
                    .filter(move |m| m.1 == hero)
                    .map(move |&(movement, ..)| BackRow {
                        movement,
                        sequences: vec![pack, clank],
                        blend: SURFACE_SWIM_BLEND,
                    })
            })
            .collect(),
        during: IN_WATER.to_vec(),
        keeps: vec![RigMove::WaterJump],
    });
    Ok(back)
}

/// The wrench's clips (class [`WRENCH_PART`], from Veldin's core): its sequence for each
/// attack, frame for frame with the hero's, and its standing pose.
pub fn wrench_animations(core: &Core) -> Result<WrenchAnimations, FormatError> {
    let (part, class) = WRENCH_PART;
    let mut clips = part_clips(&core.moby_class(class)?);
    let follow = WRENCH_ROWS
        .iter()
        .filter_map(|&(movement, sequence)| Some((movement, clips.get(&sequence)?.clone())))
        .collect();
    let rest = clips
        .remove(&WRENCH_REST)
        .ok_or_else(|| FormatError::Invalid {
            what: "the wrench's class",
            address: class,
            detail: format!("no sequence {WRENCH_REST} to stand in"),
        })?;
    Ok(WrenchAnimations {
        part: part.into(),
        follow,
        rest,
        lead: WRENCH_LEAD_FRAMES,
    })
}

/// Where each joint sits in one keyframe, in the hero's space.
pub(crate) fn joint_positions(class: &MobyClass, keyframe: &Keyframe) -> Vec<Vec3> {
    let unit = class.unit();
    world(class, keyframe)
        .into_iter()
        .map(|posed| to_bevy(Vec3::from(posed.translation) * unit))
        .collect()
}

/// How UYA's hero skeleton lines up with the rig's, through the UYA joint each rig joint
/// names.
pub fn skeleton_map(class: &MobyClass) -> Result<SkeletonMap, LineUpError> {
    let rig = model::hero().joints;
    let sources: Vec<Option<usize>> = rig.iter().map(|j| j.uya.map(usize::from)).collect();
    let parents: Vec<Option<usize>> = class.joints.iter().map(|j| j.parent).collect();
    let unit = class.unit();
    let rest: Vec<Vec3> = class
        .joints
        .iter()
        .map(|j| to_bevy(Vec3::from_array(j.rest) * unit))
        .collect();
    let turns: Vec<Quat> = class.joints.iter().map(rest_orientation).collect();
    SkeletonMap::new(&rig, &sources, &parents, &rest, &turns)
}

/// One keyframe as the rig's source pose: each UYA joint relative to its parent, in the
/// hero's axes and metres. A joint with no children whose bind scales (UYA's brows) takes
/// that scale into its own, as it reaches only its vertices.
fn source_pose(class: &MobyClass, keyframe: &Keyframe, leaves: &[bool]) -> Vec<SourceJoint> {
    to_source(class, locals(class, keyframe), leaves)
}

/// [`source_pose`] from each joint's rotation, translation and scale.
fn to_source(
    class: &MobyClass,
    locals: Vec<(Quat, Vec3, Vec3)>,
    leaves: &[bool],
) -> Vec<SourceJoint> {
    let unit = class.unit();
    locals
        .into_iter()
        .zip(&class.joints)
        .zip(leaves)
        .map(|(((rotation, translation, scale), joint), &leaf)| {
            let bound = if leaf {
                Vec3::from_array(joint.rest_scale())
            } else {
                Vec3::ONE
            };
            SourceJoint {
                rotation: quat_to_bevy(rotation),
                translation: to_bevy(translation * unit),
                scale: scale_to_bevy((scale * bound).to_array()),
            }
        })
        .collect()
}

/// The rig's clips for every move UYA animates, from the hero's class.
pub fn rig_animations(class: &MobyClass) -> Result<RigAnimations, LineUpError> {
    let map = skeleton_map(class)?;
    let mut animations = RigAnimations {
        driven: map.driven(),
        fidgets: FIDGETS.to_vec(),
        walk_phase: WALK_PHASE,
        ..Default::default()
    };
    for &(movement, pushoff, peak, landing, landing_keyframe) in JUMPS {
        let keyframe_frames = if movement == RigMove::LedgeJump {
            LEDGE_JUMP_KEYFRAME_FRAMES
        } else {
            JUMP_KEYFRAME_FRAMES
        };
        let timing = JumpTiming {
            pushoff,
            peak,
            landing,
            landing_keyframe,
            keyframe_frames,
        };
        animations.jumps.insert(movement, timing);
    }
    let leaves = leaves(class);
    for &(movement, number, looping, start) in MOVES {
        let Some(Some(sequence)) = class.sequences.get(number) else {
            continue;
        };
        if start >= sequence.keyframes.len() {
            continue;
        }
        let keyframes: Vec<RigKeyframe> = sequence
            .keyframes
            .iter()
            .map(|keyframe| {
                let (rotations, offsets, scales) = map.pose(&source_pose(class, keyframe, &leaves));
                RigKeyframe {
                    ticks: keyframe.ticks(),
                    frame: keyframe.stamp as f32 / 16.0,
                    rotations,
                    offsets,
                    scales,
                }
            })
            .collect();
        animations.clips.insert(
            movement,
            RigClip {
                keyframes,
                looping,
                start,
            },
        );
    }
    Ok(animations)
}

/// Which of a class's joints have no children.
fn leaves(class: &MobyClass) -> Vec<bool> {
    let mut leaves = vec![true; class.joints.len()];
    for parent in class.joints.iter().filter_map(|j| j.parent) {
        leaves[parent] = false;
    }
    leaves
}

/// UYA's hold classes for the arms holding a gun (`weapons.md`, "Holding a gun"), from
/// the core: class 1 the right arm, from the hero's joint 52 (the clavicle) through his
/// fingers to 71, and class 2 the left, from 72 to 91. Each has the hero's sequences 0
/// to 22 for its arm, keyframe for keyframe.
const ARM_CLASSES: [(u32, usize); 2] = [(1, 52), (2, 72)];
const ARM_JOINTS: usize = 20;
const ARM_SEQUENCES: usize = 23;
/// The hero's sequences the held arms don't follow, holding their rest (sequence 0)
/// instead (0x4E55A8): the left, right and back flips, the grind's stances and its jump,
/// wading (80), and others the kit doesn't play.
const ARMS_REST_IN: [usize; 12] = [28, 29, 31, 44, 45, 50, 66, 67, 72, 80, 84, 85];

/// The arms holding a gun, from the hold classes in `core`, as `hero` plays them: for
/// each move whose sequence has one, each arm's clip, timed as the move's own.
pub fn hold_animations(core: &Core, hero: &MobyClass) -> Result<HoldAnimations, ImportError> {
    let map = skeleton_map(hero)?;
    let leaves = leaves(hero);
    let mut hold = HoldAnimations {
        rest_in: MOVES
            .iter()
            .filter(|m| ARMS_REST_IN.contains(&m.1))
            .map(|m| m.0)
            .collect(),
        ..Default::default()
    };
    for (side, (class, first)) in ARM_CLASSES.into_iter().enumerate() {
        let arm = core.moby_class(class)?;
        lines_up(&arm, hero, class, first)?;
        let clip = |number: usize, looping: bool, start: usize| {
            let (Some(Some(body)), Some(Some(own))) =
                (hero.sequences.get(number), arm.sequences.get(number))
            else {
                return None;
            };
            // Each keyframe is the body's own keyframe's, as the game copies the hero's
            // keyframe and its progress into the layer.
            let keyframes: Vec<RigKeyframe> = body
                .keyframes
                .iter()
                .enumerate()
                .map(|(index, timing)| {
                    let keyframe = own.keyframes.get(index).or(own.keyframes.last())?;
                    let pose = to_source(hero, arm_locals(hero, first, keyframe), &leaves);
                    let (rotations, offsets, scales) = map.pose(&pose);
                    Some(RigKeyframe {
                        ticks: timing.ticks(),
                        frame: timing.stamp as f32 / 16.0,
                        rotations,
                        offsets,
                        scales,
                    })
                })
                .collect::<Option<_>>()?;
            (start < keyframes.len()).then_some(RigClip {
                keyframes,
                looping,
                start,
            })
        };
        for &(movement, number, looping, start) in MOVES {
            if number < ARM_SEQUENCES
                && let Some(clip) = clip(number, looping, start)
            {
                hold.follow[side].insert(movement, clip);
            }
        }
        hold.rest[side] = clip(0, true, 0);
    }
    Ok(hold)
}

/// Whether an arm's hold class poses the hero's arm from joint `first`. It has no
/// skeleton of its own, only keyframes (the game maps their joints to the hero's by a list
/// at its +0x1C [data]): each must turn the arm's joints, and move or scale none but them.
fn lines_up(
    arm: &MobyClass,
    hero: &MobyClass,
    class: u32,
    first: usize,
) -> Result<(), ImportError> {
    let arm_joints = first..first + ARM_JOINTS;
    let keyframes = arm.sequences.iter().flatten().flat_map(|s| &s.keyframes);
    let mut joints = keyframes.clone().flat_map(|k| {
        let moved = k.translations.iter().map(|t| t.joint);
        moved.chain(k.scales.iter().map(|s| s.joint))
    });
    let matches = arm_joints.end <= hero.joints.len()
        && keyframes.clone().all(|k| k.rotations.len() == ARM_JOINTS)
        && joints.all(|joint| arm_joints.contains(&usize::from(joint)));
    if matches {
        Ok(())
    } else {
        Err(FormatError::Invalid {
            what: "an arm's hold class",
            address: class,
            detail: format!("its keyframes don't pose the hero's joints {arm_joints:?}"),
        }
        .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rac_formats::moby::{Joint, Sequence};

    /// A class shaped like UYA's hero as far as the rig is concerned: each joint a rig joint
    /// names hangs from its rig parent's, and the rest from the root. Joint 1, the hips, is
    /// 1 unit up and turned a quarter turn about UYA's up axis in the one keyframe.
    fn class() -> MobyClass {
        let rig = model::hero().joints;
        let count = rig.iter().filter_map(|j| j.uya).max().unwrap() as usize + 1;
        let mut parents = vec![Some(0); count];
        parents[0] = None;
        for joint in &rig {
            if let (Some(own), Some(parent)) = (joint.uya, joint.parent) {
                parents[own as usize] = rig[parent].uya.map(usize::from);
            }
        }
        let mut joints: Vec<Joint> = Vec::new();
        for (index, parent) in parents.into_iter().enumerate() {
            let offset = if index == 1 {
                [0.0, 0.0, 1.0]
            } else {
                [0.0; 3]
            };
            let base = parent.map_or([0.0; 3], |p| joints[p].rest);
            let rest = [
                base[0] + offset[0],
                base[1] + offset[1],
                base[2] + offset[2],
            ];
            joints.push(Joint {
                parent,
                offset,
                rest,
                inverse_bind: [
                    [1.0, 0.0, 0.0, -rest[0]],
                    [0.0, 1.0, 0.0, -rest[1]],
                    [0.0, 0.0, 1.0, -rest[2]],
                ],
            });
        }
        // The game stores the inverse rotation: -90° about z for a +90° turn.
        let quarter = (0.5f32.sqrt() * 32768.0) as i16;
        let mut rotations = vec![[0, 0, 0, 0x7FFF]; count];
        rotations[1] = [0, 0, -quarter, quarter];
        let keyframe = Keyframe {
            rate: 0.5,
            stamp: 32,
            rotations,
            scales: Vec::new(),
            translations: Vec::new(),
        };
        MobyClass {
            scale: 1024.0,
            joints,
            points: Vec::new(),
            sequences: vec![Some(Sequence {
                bounds: [0.0; 4],
                keyframes: vec![keyframe],
            })],
            packets: Vec::new(),
        }
    }

    #[test]
    fn uya_axes_become_the_heros_bevy_axes() {
        assert_eq!(to_bevy(Vec3::X), Vec3::NEG_Z, "forward");
        assert_eq!(to_bevy(Vec3::Y), Vec3::NEG_X, "left");
        assert_eq!(to_bevy(Vec3::Z), Vec3::Y, "up");
        // A turn to the left about UYA's up is a turn to the left about Bevy's up.
        let left = quat_to_bevy(Quat::from_rotation_z(0.5));
        assert!(left.angle_between(Quat::from_rotation_y(0.5)) < 1e-5);
    }

    #[test]
    fn keyframes_pose_the_uya_skeleton_in_bevy_space() {
        let class = class();
        let keyframe = &class.sequences[0].as_ref().unwrap().keyframes[0];
        assert!(joint_positions(&class, keyframe)[1].distance(Vec3::Y) < 1e-5);
        let skin = skinning(&class, keyframe);
        let facing = skin[1].transform_vector3(Vec3::NEG_Z);
        assert!(
            facing.distance(Vec3::NEG_X) < 1e-3,
            "forward turned to the left: {facing}"
        );
        // A vertex on the hips turns about them, which stay 1 up.
        let ahead = skin[1].transform_point3(Vec3::new(0.0, 1.0, -0.5));
        assert!(ahead.distance(Vec3::new(-0.5, 1.0, 0.0)) < 1e-4, "{ahead}");
    }

    #[test]
    fn a_joint_turned_at_rest_poses_as_its_turn_from_rest() {
        // The hips turned a quarter turn about UYA's up at rest, as Clank's eyes are: the
        // keyframe's quarter turn is then only the rest orientation, so no turn at all.
        let mut class = class();
        class.joints[1].inverse_bind = [
            [0.0, 1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, -1.0],
        ];
        let keyframe = &class.sequences[0].as_ref().unwrap().keyframes[0];
        let skin = skinning(&class, keyframe);
        let vertex = Vec3::new(0.2, 1.0, -0.5);
        assert!(skin[1].transform_point3(vertex).distance(vertex) < 1e-4);
        assert!(joint_positions(&class, keyframe)[1].distance(Vec3::Y) < 1e-5);
        let animations = rig_animations(&class).unwrap();
        let rotation = animations.clips[&RigMove::Idle].keyframes[0].rotations[1];
        assert!(rotation.angle_between(Quat::IDENTITY) < 1e-3);
        assert!(
            rest_orientation(&class.joints[1])
                .angle_between(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2))
                < 1e-3,
            "a turn to the left about UYA's up is one about Bevy's"
        );
    }

    #[test]
    fn a_class_worn_as_an_attachment_skins_as_the_game_does() {
        // The hips turned a quarter turn at rest, and the root squashed in the keyframe.
        let mut class = class();
        class.joints[1].inverse_bind = [
            [0.0, 1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, -1.0],
        ];
        let keyframe = &mut class.sequences[0].as_mut().unwrap().keyframes[0];
        keyframe.scales = vec![rac_formats::moby::JointScale {
            joint: 0,
            scale: [1.0, 1.2, 0.9],
        }];
        let keyframe = &class.sequences[0].as_ref().unwrap().keyframes[0];
        let clips = part_clips(&class);
        let pose = &clips[&0].keyframes[0];
        assert!(clips[&0].looping, "a moby's sequences loop");
        let binds = binds(&class);
        let mut world: Vec<Mat4> = Vec::new();
        for (index, joint) in class.joints.iter().enumerate() {
            let local = Mat4::from_scale_rotation_translation(
                pose.scales[index],
                pose.rotations[index],
                pose.offsets[index],
            );
            let parent = joint.parent.map_or(Mat4::IDENTITY, |p| world[p]);
            world.push(parent * local);
        }
        for (index, game) in skinning(&class, keyframe).into_iter().enumerate() {
            let ours = world[index] * binds[index].inverse();
            assert!(
                Mat4::from(game).abs_diff_eq(ours, 1e-4),
                "joint {index}: {game:?} against {ours:?}"
            );
        }
    }

    #[test]
    fn every_jumps_landing_plays_on_from_two_keyframes_past_its_landing_keyframe() {
        let start = |movement: RigMove| MOVES.iter().find(|m| m.0 == movement).map(|m| m.3);
        for &(movement, _, peak, landing, keyframe) in JUMPS {
            assert!(peak < landing, "{movement:?}");
            let sequence = MOVES.iter().find(|m| m.0 == movement).unwrap().1;
            if let Some(land) = movement.landing() {
                let landed = MOVES.iter().find(|m| m.0 == RigMove::Land(land)).unwrap();
                assert_eq!(landed.1, sequence, "{movement:?} lands on its own sequence");
                assert_eq!(
                    start(RigMove::Land(land)),
                    Some(keyframe + 2),
                    "{movement:?}"
                );
            }
        }
        let animations = rig_animations(&class()).unwrap();
        assert_eq!(animations.jumps.len(), JUMPS.len());
        assert_eq!(animations.jumps[&RigMove::LedgeJump].keyframe_frames, 1.0);
    }

    #[test]
    fn idle_becomes_a_looping_clip_on_the_rig() {
        let animations = rig_animations(&class()).unwrap();
        let idle = &animations.clips[&RigMove::Idle];
        assert!(idle.looping);
        let keyframe = &idle.keyframes[0];
        assert_eq!(keyframe.frame, 2.0);
        assert_eq!(keyframe.ticks, 2.0);
        assert!(animations.driven[model::joint::ROOT]);
        assert!(animations.driven[model::joint::HEAD]);
        assert!(
            !animations.driven[model::joint::CLANK],
            "Clank isn't UYA's hero"
        );
        let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        assert!(keyframe.rotations[model::joint::HIPS].angle_between(turn) < 1e-3);
        assert!(
            keyframe.rotations[model::joint::SPINE].angle_between(Quat::IDENTITY) < 1e-3,
            "the spine turns with the hips, not on them"
        );
        for offset in &keyframe.offsets {
            assert!(offset.length() < 1e-5, "nothing moves from rest: {offset}");
        }
        assert!(keyframe.scales.iter().all(|s| *s == Vec3::ONE));
        assert_eq!(animations.fidgets.len(), 4);
    }

    #[test]
    fn scales_carry_into_the_clips_and_a_leafs_bind_scale_with_them() {
        // The root squashed to 0.9 tall in UYA's axes (its z), and the last joint, a leaf,
        // bound stretched 2 along UYA's x and scaled back to 0.5.
        let mut class = class();
        let last = class.joints.len() - 1;
        class.joints[last].inverse_bind[0][0] = 2.0;
        let keyframe = &mut class.sequences[0].as_mut().unwrap().keyframes[0];
        keyframe.scales = vec![
            rac_formats::moby::JointScale {
                joint: 0,
                scale: [1.0, 1.0, 0.9],
            },
            rac_formats::moby::JointScale {
                joint: last as u8,
                scale: [0.5, 1.0, 1.0],
            },
        ];
        let animations = rig_animations(&class).unwrap();
        let scales = &animations.clips[&RigMove::Idle].keyframes[0].scales;
        assert!(
            scales[0].distance(Vec3::new(1.0, 0.9, 1.0)) < 1e-6,
            "up is Bevy's y"
        );
        assert!(
            scales[last].distance(Vec3::ONE) < 1e-6,
            "2 × 0.5 along Bevy's z"
        );
    }

    #[test]
    fn a_skeleton_without_the_rigs_joints_doesnt_line_up() {
        let mut small = class();
        small.joints.truncate(2);
        assert!(matches!(
            rig_animations(&small),
            Err(LineUpError::Missing { .. })
        ));
    }
}

/// Reads the real disc: `OPENRAC_SOURCE_DIR` names the folder of the user's disc images.
#[cfg(test)]
mod disc_tests {
    use super::*;
    use crate::discs::{Release, find};

    #[test]
    #[ignore = "needs game discs"]
    fn the_uya_disc_gives_the_hero_and_every_move() {
        let folder = std::env::var("OPENRAC_SOURCE_DIR").expect("set OPENRAC_SOURCE_DIR");
        let (_, mut disc) =
            find(std::path::Path::new(&folder), Release::UyaNtsc).expect("a UYA NTSC-U disc");
        let core = rac_formats::level::Core::read_uya(&mut disc, LEVEL).unwrap();
        let hero = core.hero().unwrap();
        assert_eq!(hero.joints.len(), 111);
        assert_eq!(hero.sequences.iter().flatten().count(), 127);
        let animations = rig_animations(&hero).unwrap();
        assert_eq!(animations.clips.len(), MOVES.len());
        // Swing 1 runs from its start frame, 16, as the melee code expects.
        let swing = &animations.clips[&RigMove::Combo(0)];
        assert_eq!(swing.keyframes[0].frame, 16.0);
        // Each jump's clip runs as far as the frame it lands on.
        for (movement, timing) in &animations.jumps {
            let clip = &animations.clips[movement];
            let last = clip.keyframes.last().unwrap().frame;
            assert!(timing.landing <= last, "{movement:?}: {last}");
            assert!(
                timing.landing_keyframe + 2 < clip.keyframes.len(),
                "{movement:?}"
            );
        }
    }

    #[test]
    #[ignore = "needs game discs"]
    fn the_uya_disc_stretches_the_wrench_through_its_swings() {
        let folder = std::env::var("OPENRAC_SOURCE_DIR").expect("set OPENRAC_SOURCE_DIR");
        let (_, mut disc) =
            find(std::path::Path::new(&folder), Release::UyaNtsc).expect("a UYA NTSC-U disc");
        let core = rac_formats::level::Core::read_uya(&mut disc, LEVEL).unwrap();
        let wrench = wrench_animations(&core).unwrap();
        assert_eq!(wrench.part, "wrench");
        assert_eq!(wrench.follow.len(), WRENCH_ROWS.len());
        // The tip, joint 5 at the end of the chain from the grip, from joint 0.
        let reach = |pose: &rac_rig::Sample| {
            let mut placed = Affine3A::IDENTITY;
            for joint in 0..=5 {
                let (rotation, offset, scale) = (pose.0[joint], pose.1[joint], pose.2[joint]);
                placed *= Affine3A::from_scale_rotation_translation(scale, rotation, offset);
            }
            Vec3::from(placed.translation).length()
        };
        let standing = reach(&wrench.rest.at_time(0.0).unwrap());
        assert!((standing - 0.45).abs() < 0.01, "{standing}");
        // Swing 3 throws the head out furthest at frame 14 and holds it out for ten.
        let third = &wrench.follow[&RigMove::Combo(2)];
        let peak = reach(&third.at_frame(14.0).unwrap());
        assert!((peak - 2.2).abs() < 0.05, "{peak}");
        for frame in 12..=22 {
            let out = reach(&third.at_frame(frame as f32).unwrap());
            assert!(out > 2.0 * standing, "frame {frame}: {out}");
        }
        // Each swing's clip runs as the hero's does, two ticks a frame, so the two reach
        // each frame together (the hero's swing 1 splits one keyframe in two).
        let hero = core.hero().unwrap();
        let animations = rig_animations(&hero).unwrap();
        let ticks_a_frame = |clip: &RigClip| -> Vec<f32> {
            clip.keyframes
                .windows(2)
                .map(|k| k[0].ticks / (k[1].frame - k[0].frame))
                .collect()
        };
        for swing in 0..3 {
            let movement = RigMove::Combo(swing);
            for clip in [&wrench.follow[&movement], &animations.clips[&movement]] {
                assert!(
                    ticks_a_frame(clip).iter().all(|&t| t == 2.0),
                    "{movement:?}"
                );
            }
        }
    }

    #[test]
    #[ignore = "needs game discs"]
    fn the_uya_disc_gives_the_arms_holding_a_gun() {
        let folder = std::env::var("OPENRAC_SOURCE_DIR").expect("set OPENRAC_SOURCE_DIR");
        let (_, mut disc) =
            find(std::path::Path::new(&folder), Release::UyaNtsc).expect("a UYA NTSC-U disc");
        let core = rac_formats::level::Core::read_uya(&mut disc, LEVEL).unwrap();
        let hero = core.hero().unwrap();
        let animations = rig_animations(&hero).unwrap();
        let hold = hold_animations(&core, &hero).unwrap();
        // Every move whose sequence the arms have, timed as the move's own clip.
        let followed: Vec<RigMove> = MOVES
            .iter()
            .filter(|m| m.1 < ARM_SEQUENCES)
            .map(|m| m.0)
            .collect();
        for side in 0..2 {
            assert_eq!(hold.follow[side].keys().copied().collect::<Vec<_>>(), {
                let mut sorted = followed.clone();
                sorted.sort();
                sorted
            });
            for (movement, clip) in &hold.follow[side] {
                let body = &animations.clips[movement];
                assert_eq!(clip.keyframes.len(), body.keyframes.len(), "{movement:?}");
                assert_eq!(clip.start, body.start);
                assert_eq!(clip.cycle(), body.cycle());
            }
            assert!(hold.rest[side].is_some());
        }
        use FlipSide::{Back, Left, Right};
        assert_eq!(
            hold.rest_in,
            [
                RigMove::Wade,
                RigMove::Land(Landing::Flip(Left)),
                RigMove::Land(Landing::Flip(Right)),
                RigMove::Land(Landing::Flip(Back)),
                RigMove::Flip(Left),
                RigMove::Flip(Right),
                RigMove::Flip(Back),
                RigMove::GrindJump,
                RigMove::Grind,
            ]
        );
        // The hold turns each arm away from the body's own in the idle and the run, and
        // touches nothing else.
        for movement in [RigMove::Idle, RigMove::Run] {
            let body = &animations.clips[&movement].keyframes[0];
            for (side, arm) in [model::joint::ARM_R, model::joint::ARM_L]
                .into_iter()
                .enumerate()
            {
                let held = &hold.follow[side][&movement].keyframes[0];
                let most = arm
                    .clone()
                    .map(|j| {
                        held.rotations[j]
                            .angle_between(body.rotations[j])
                            .to_degrees()
                    })
                    .fold(0.0, f32::max);
                println!("{movement:?}, arm {side}: turned up to {most:.1}°");
                assert!(most > 5.0, "{movement:?}, arm {side}: {most}");
            }
        }
    }

    #[test]
    #[ignore = "needs game discs"]
    fn the_uya_disc_gives_the_back_its_clips_and_rules() {
        let folder = std::env::var("OPENRAC_SOURCE_DIR").expect("set OPENRAC_SOURCE_DIR");
        let (_, mut disc) =
            find(std::path::Path::new(&folder), Release::UyaNtsc).expect("a UYA NTSC-U disc");
        let core = rac_formats::level::Core::read_uya(&mut disc, LEVEL).unwrap();
        let back = back_animations(&core).unwrap();
        assert_eq!(back.parts, ["heli-pack", "clank"]);
        assert_eq!(back.clips[0].len(), 9);
        assert_eq!(back.clips[1].len(), 17);
        // Paired sequences are as long as each other, the rotor's 29 ticks among them; the
        // heli jump's aren't (128 and 154 ticks over much the same frames).
        for (pack, clank) in [(1, 1), (3, 9), (4, 10), (6, 12), (7, 13), (8, 14)] {
            let ticks = |part: usize, sequence: u8| back.clips[part][&sequence].cycle();
            assert_eq!(ticks(0, pack), ticks(1, clank), "{pack} and {clank}");
        }
        assert_eq!(back.clips[0][&6].cycle(), 29.0);
        let follows: Vec<RigMove> = back.follow.iter().map(|r| r.movement).collect();
        assert_eq!(
            follows,
            [
                RigMove::Land(Landing::HeliJump),
                RigMove::HeliJump,
                RigMove::LongJump
            ]
        );
        assert_eq!(back.fidgets, [[4, 10], [3, 9], [7, 13]]);
        assert_eq!(back.holds[0].movement, RigMove::Glide);
        // The Hydro-Pack: 5 sequences, its surface-swim pair as long as Clank's 15 and 16.
        let swap = back.swap.as_ref().unwrap();
        assert_eq!(swap.part, "hydro-pack");
        assert_eq!(swap.clips.len(), 5);
        for (pack, clank) in [(3, 15), (4, 16)] {
            assert_eq!(swap.clips[&pack].cycle(), 70.0);
            assert_eq!(back.clips[1][&clank].cycle(), 70.0, "{pack} and {clank}");
        }
        let rows: Vec<(RigMove, &[u8])> = swap
            .rows
            .iter()
            .map(|r| (r.movement, r.sequences.as_slice()))
            .collect();
        assert_eq!(
            rows,
            [
                (RigMove::SurfaceSwim, &[3, 15][..]),
                (RigMove::SurfaceSwim, &[4, 16][..])
            ]
        );
    }
}
