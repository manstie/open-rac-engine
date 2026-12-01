//! The Hypershot, UYA's swingshot, on the hero (`hero-controller.md`, "The Hypershot"):
//! the gadget while it is out ([`HeroRig::hypershot_tip`]) and the rope from it to
//! the hook ([`HeroRig::hypershot_rope`]); the effects draw the rope and the glows.
//!
//! - UYA wears the gadget, class 0xD0, on joint 55, his right forearm, while the Hypershot
//!   is his held item; the wrench hides meanwhile. A game's model ([`HypershotData`]) is
//!   worn on the forearm, the open placeholder in the fist as a gun is.
//! - The hook, class 0xD1, is never drawn: its update hides it every frame (moby flags
//!   0x41), so what shows at the rope's end is the sparks and glows the rope's draw puts
//!   there. The rig keeps only where the controller has it.
//! - The rope is laid as `FUN_002fe250` lays it: from the hook to where it leaves the
//!   gadget (class 0xD0's point 1), in pieces of 0.4 u from the hook (the last shorter),
//!   each point s along it moved by the wave's size × sin(π s / length) × sin(π s) ×
//!   cos(its phase), level and square to the rope (the rope crossed with up; not at all
//!   where it hangs straight up or down).

use std::f32::consts::PI;

use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use rac_hero::HeroBody;

use crate::HeroRig;
use crate::guns::{GunData, RigGun, boxed, rig_gun, spawn_gun, tube};
use crate::hull::convex_hull;
use crate::wear::{Paint, Surface};

/// The rope's pieces (`FUN_002fe250`).
const PIECE: f32 = 0.4;
/// Most points the rope is laid with, so a long rope stays cheap.
const MOST_POINTS: usize = 64;

/// The Hypershot's models before they're registered.
#[derive(Debug, Clone, PartialEq)]
pub struct HypershotData {
    /// The gadget, in the gun space of [`GunData`] (grip at the origin, barrel along −Z, top
    /// along +Y) or, `on_forearm`, in the forearm's space: its origin on the joint, the
    /// model's axes (the joint's turn at rest undone).
    pub gadget: GunData,
    pub on_forearm: bool,
    /// Where the rope leaves the gadget, in its space: its point 1.
    pub rope_from: Vec3,
}

/// The Hypershot's models the rig shows: the open placeholders until a game registers its
/// own ([`RigHypershot::set`]).
#[derive(Resource, Debug, Default)]
pub struct RigHypershot {
    looks: Option<Looks>,
    /// Counts the models set, so heroes wearing older ones change them.
    serial: u32,
}

#[derive(Debug)]
struct Looks {
    gadget: RigGun,
    on_forearm: bool,
    rope_from: Vec3,
}

impl RigHypershot {
    /// Sets the Hypershot's models, replacing the ones before.
    pub fn set(
        &mut self,
        data: HypershotData,
        meshes: &mut Assets<Mesh>,
        bindposes: &mut Assets<SkinnedMeshInverseBindposes>,
    ) {
        self.looks = Some(Looks {
            gadget: rig_gun(data.gadget, meshes, bindposes),
            on_forearm: data.on_forearm,
            rope_from: data.rope_from,
        });
        self.serial += 1;
    }

    /// Whether any models are set.
    pub fn is_set(&self) -> bool {
        self.looks.is_some()
    }
}

/// What one hero's rig shows of the Hypershot.
#[derive(Debug, Default)]
pub(crate) struct Shown {
    gadget: Option<(Entity, u32)>,
    /// Where the rope leaves the gadget, in the world, while it shows.
    tip: Option<Vec3>,
    rope: Vec<Vec3>,
}

impl Shown {
    pub(crate) fn tip(&self) -> Option<Vec3> {
        self.tip
    }

    pub(crate) fn rope(&self) -> Option<&[Vec3]> {
        (self.rope.len() >= 2).then_some(&self.rope[..])
    }
}

/// The open placeholder: a dark gadget with a green claw of three prongs, held like a
/// gun.
pub fn open_hypershot(materials: &mut Assets<StandardMaterial>) -> HypershotData {
    let body = materials.add(StandardMaterial {
        base_color: Color::srgb(0.17, 0.18, 0.21),
        metallic: 0.8,
        perceptual_roughness: 0.4,
        ..default()
    });
    let green = Color::srgb(0.35, 0.9, 0.3);
    let trim = materials.add(StandardMaterial {
        base_color: green,
        metallic: 0.6,
        perceptual_roughness: 0.35,
        ..default()
    });
    let glow = materials.add(StandardMaterial {
        base_color: green,
        emissive: green.to_linear() * 3.0,
        ..default()
    });
    let surface = |material: &Handle<StandardMaterial>, blocks: &[Vec<Vec3>]| {
        let mut surface = Surface::new(Paint::Own(material.clone()), false);
        for points in blocks {
            surface.push_rigid(&convex_hull(points), 0);
        }
        surface
    };
    let gun = |surfaces: Vec<Surface>| GunData {
        item: None,
        level: 0,
        surfaces,
        skeleton: None,
        frame: None,
        rope_from: Vec3::ZERO,
    };
    let prongs: Vec<Vec<Vec3>> = [-1.0, 0.0, 1.0]
        .into_iter()
        .map(|side: f32| {
            let (x, y) = (side * 0.03, if side == 0.0 { 0.085 } else { 0.035 });
            tube([x, y, -0.17], [x * 1.6, y + 0.01, -0.25], 0.008, 0.005)
        })
        .collect();
    HypershotData {
        gadget: gun(vec![
            surface(
                &body,
                &[
                    boxed([0.0, 0.055, -0.07], [0.04, 0.04, 0.1]),
                    tube([0.0, 0.03, -0.01], [0.0, -0.08, 0.025], 0.02, 0.018),
                ],
            ),
            surface(&trim, &prongs),
            surface(&glow, &[boxed([0.0, 0.06, -0.172], [0.018, 0.018, 0.004])]),
        ]),
        on_forearm: false,
        rope_from: Vec3::new(0.0, 0.06, -0.18),
    }
}

/// Registers the open placeholders at start-up, unless a game set its own first.
pub(crate) fn register_open_hypershot(
    mut hypershot: ResMut<RigHypershot>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    bindposes: Option<ResMut<Assets<SkinnedMeshInverseBindposes>>>,
) {
    let (Some(mut meshes), Some(mut materials), Some(mut bindposes)) =
        (meshes, materials, bindposes)
    else {
        return;
    };
    if !hypershot.is_set() {
        let open = open_hypershot(&mut materials);
        hypershot.set(open, &mut meshes, &mut bindposes);
    }
}

/// Shows each hero's Hypershot as his controller has it this frame: the gadget while it
/// is out and no gun is, and the rope's points while the hook is out.
pub(crate) fn show(
    hypershot: Res<RigHypershot>,
    heroes: Query<(&HeroBody, &Transform)>,
    mut rigs: Query<(Entity, &mut HeroRig)>,
    mut transforms: Query<&mut Transform, Without<HeroBody>>,
    mut commands: Commands,
) {
    for (root, mut rig) in &mut rigs {
        let rig = &mut *rig;
        rig.hypershot.tip = None;
        rig.hypershot.rope.clear();
        let Some(looks) = hypershot.looks.as_ref() else {
            continue;
        };
        let hero = heroes.get(rig.hero).ok();
        let (hero, placed) = (
            hero.map(|(body, _)| &body.0),
            hero.map(|(_, placed)| placed),
        );
        let wanted_gadget = hero.is_some_and(|hero| hero.hypershot.out && hero.gun.item.is_none());
        let place = if looks.on_forearm {
            rig.forearm
        } else {
            rig.grip
        };
        let gadget = shown(
            &mut rig.hypershot.gadget,
            wanted_gadget,
            hypershot.serial,
            &mut commands,
            |commands| {
                let spawned = spawn_gun(commands, &looks.gadget, place);
                commands.entity(spawned.root).insert(Name::new("Hypershot"));
                commands.entity(root).add_child(spawned.root);
                spawned.root
            },
        );
        if let Some(gadget) = gadget
            && let Ok(mut transform) = transforms.get_mut(gadget)
        {
            *transform = place;
        }
        // The rope leaves from where the gadget is posed, shown or not: in the hero's place
        // as it is drawn this frame, as the whip's does (his global one is last frame's).
        let Some(placed) = placed else {
            continue;
        };
        let from = placed.mul_transform(place).transform_point(looks.rope_from);
        if gadget.is_some() {
            rig.hypershot.tip = Some(from);
        }
        if let Some(hook) = hero.and_then(|hero| hero.hypershot.hook) {
            lay_rope(
                &mut rig.hypershot.rope,
                hook.at,
                from,
                hook.wave,
                hook.phase,
            );
        }
    }
}

/// Spawns or despawns a shown part as `wanted`, respawning it when the models changed.
/// Returns its entity while shown.
fn shown(
    slot: &mut Option<(Entity, u32)>,
    wanted: bool,
    serial: u32,
    commands: &mut Commands,
    spawn: impl FnOnce(&mut Commands) -> Entity,
) -> Option<Entity> {
    if let Some((entity, made)) = *slot
        && (!wanted || made != serial)
    {
        commands.entity(entity).despawn();
        *slot = None;
    }
    if wanted && slot.is_none() {
        *slot = Some((spawn(commands), serial));
    }
    slot.map(|(entity, _)| entity)
}

/// The rope's points from the hook `hook` to `from` on the gadget, as the game lays them
/// (`FUN_002fe250`): pieces of 0.4 u from the hook, each point s along it moved level and
/// square to the rope by `wave` × sin(π s / length) × sin(π s) × cos(`phase`).
fn lay_rope(points: &mut Vec<Vec3>, hook: Vec3, from: Vec3, wave: f32, phase: f32) {
    let run = from - hook;
    let length = run.length();
    if length < 1e-3 {
        return;
    }
    let way = run / length;
    // The game's (rope × (rope − 0.1 up)), which is the rope × up, scaled; nothing where
    // the rope is upright.
    let side = way.cross(Vec3::Y).normalize_or_zero();
    let bend = wave * phase.cos();
    let pieces = ((length / PIECE).ceil() as usize).clamp(1, MOST_POINTS - 1);
    let piece = (length / pieces as f32).max(PIECE);
    points.push(hook);
    // Less a hair, so 4 u is ten pieces and not a last one of nothing.
    let count = (length / piece - 1e-4).ceil().max(1.0) as usize;
    for index in 1..=count {
        let along = (index as f32 * piece).min(length);
        let sway = bend * (PI * along / length).sin() * (PI * along).sin();
        points.push(hook + way * along + side * sway);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn the_rope_runs_from_the_hook_in_pieces_of_04_u_waved_level_and_square_to_it() {
        let mut points = Vec::new();
        let (hook, from) = (Vec3::new(0.0, 0.0, -4.0), Vec3::ZERO);
        lay_rope(&mut points, hook, from, 0.28, 0.0);
        assert_eq!(points.len(), 11);
        assert_eq!(points[0], hook);
        assert!((points[10] - from).length() < 1e-5);
        // 2.4 u from the hook: sin(0.6π) sin(2.4π) of the wave, sideways and level.
        let point = points[6];
        let sway = 0.28 * (0.6 * PI).sin() * (2.4 * PI).sin();
        assert!((point.x.abs() - sway).abs() < 1e-4, "{point}");
        assert!(point.y.abs() < 1e-6);
        // Its phase a quarter turn on, it lies straight; half a turn, bent the other way.
        points.clear();
        lay_rope(&mut points, hook, from, 0.28, FRAC_PI_2);
        assert!(points.iter().all(|point| point.x.abs() < 1e-6));
        points.clear();
        lay_rope(&mut points, hook, from, 0.28, PI);
        assert!((points[6].x + point.x).abs() < 1e-4);
        // The last piece is what is left.
        points.clear();
        lay_rope(&mut points, hook, hook + Vec3::Z, 0.0, 0.0);
        let along: Vec<f32> = points.iter().map(|point| point.z - hook.z).collect();
        assert_eq!(along.len(), 4);
        assert!((along[2] - 0.8).abs() < 1e-5 && (along[3] - 1.0).abs() < 1e-5);
        // Hanging straight down, it doesn't bend.
        points.clear();
        lay_rope(&mut points, Vec3::Y * 4.0, Vec3::ZERO, 0.28, 0.0);
        assert!(points.iter().all(|point| point.x == 0.0 && point.z == 0.0));
    }
}
