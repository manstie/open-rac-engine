//! The Hypershot, UYA's swingshot, on the hero (`hero-controller.md`, "The Hypershot"):
//! the gadget while it is out ([`rac_hero::Hypershot::out`]), the hook it fires and the
//! rope between them.
//!
//! - UYA wears the gadget, class 0xD0, on joint 55, his right forearm, while the Hypershot
//!   is his held item; the wrench hides meanwhile. A game's model ([`HypershotData`]) is
//!   worn on the forearm, the open placeholder in the fist as a gun is.
//! - The hook, class 0xD1, flies from the gadget to the target and back, its point along
//!   its flight. It is drawn where the controller has it.
//! - The rope runs from where it leaves the gadget (class 0xD0's joint 8) to the hook, in
//!   pieces of 0.4 u, bent by the wave the controller keeps: its size × sin(π s / length)
//!   × sin(its phase), sideways [simplified: the game's bend is read, its plane isn't].
//!   The rig lays its points ([`HeroRig::hypershot_rope`]); the effects draw it.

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
    /// Where the rope leaves the gadget, in its space.
    pub rope_from: Vec3,
    /// The hook, its point along −Z, its top along +Y, its origin where the rope ties on.
    pub hook: GunData,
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
    hook: RigGun,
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
            hook: rig_gun(data.hook, meshes, bindposes),
        });
        self.serial += 1;
    }

    /// Whether any models are set.
    pub fn is_set(&self) -> bool {
        self.looks.is_some()
    }
}

/// The hook, drawn in the world for the rig `rig`, which removes it.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct HypershotHook {
    rig: Entity,
}

/// What one hero's rig shows of the Hypershot.
#[derive(Debug, Default)]
pub(crate) struct Shown {
    gadget: Option<(Entity, u32)>,
    hook: Option<(Entity, u32)>,
    rope: Vec<Vec3>,
}

impl Shown {
    /// Removes the hook, which is drawn in the world, not on the rig.
    pub(crate) fn despawn(&self, commands: &mut Commands) {
        if let Some((hook, _)) = self.hook {
            commands.entity(hook).despawn();
        }
    }

    pub(crate) fn rope(&self) -> Option<&[Vec3]> {
        (self.rope.len() >= 2).then_some(&self.rope[..])
    }
}

/// The open placeholders: a dark gadget with a green claw of three prongs, held like a
/// gun, and a four-clawed hook.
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
    let claws: Vec<Vec<Vec3>> = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
        .into_iter()
        .map(|(x, y): (f32, f32)| {
            tube(
                [x * 0.02, y * 0.02, -0.04],
                [x * 0.07, y * 0.07, -0.1],
                0.008,
                0.004,
            )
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
        hook: gun(vec![
            surface(&body, &[boxed([0.0, 0.0, -0.03], [0.03, 0.03, 0.04])]),
            surface(&trim, &claws),
        ]),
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
/// is out and no gun is, the hook while it flies or holds, and the rope's points.
pub(crate) fn show(
    hypershot: Res<RigHypershot>,
    heroes: Query<&HeroBody>,
    mut rigs: Query<(Entity, &mut HeroRig)>,
    roots: Query<&GlobalTransform>,
    hooks: Query<(Entity, &HypershotHook)>,
    mut transforms: Query<&mut Transform>,
    mut commands: Commands,
) {
    // A hook whose rig went (the hero left, or changed his model) goes with it.
    for (entity, hook) in &hooks {
        if !rigs.contains(hook.rig) {
            commands.entity(entity).despawn();
        }
    }
    for (root, mut rig) in &mut rigs {
        let rig = &mut *rig;
        let Some(looks) = hypershot.looks.as_ref() else {
            continue;
        };
        let hero = heroes.get(rig.hero).ok().map(|body| &body.0);
        let shot = hero.map(|hero| &hero.hypershot);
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

        let hook = shot.and_then(|shot| shot.hook);
        let hook_entity = shown(
            &mut rig.hypershot.hook,
            hook.is_some(),
            hypershot.serial,
            &mut commands,
            |commands| {
                let spawned = spawn_gun(commands, &looks.hook, Transform::default());
                commands
                    .entity(spawned.root)
                    .insert((Name::new("Hypershot hook"), HypershotHook { rig: root }));
                spawned.root
            },
        );

        rig.hypershot.rope.clear();
        let (Some(hook), Ok(placed)) = (hook, roots.get(root)) else {
            continue;
        };
        let from = placed.transform_point(place.transform_point(looks.rope_from));
        let run = hook.at - from;
        if let Some(entity) = hook_entity
            && let Ok(mut transform) = transforms.get_mut(entity)
        {
            let way = if run.length_squared() > 1e-6 {
                run.normalize()
            } else {
                placed.forward().as_vec3()
            };
            *transform = Transform::from_translation(hook.at).looking_to(way, up_beside(way));
        }
        lay_rope(
            &mut rig.hypershot.rope,
            from,
            hook.at,
            hook.wave,
            hook.phase,
        );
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

/// An up for something pointing `way`: the world's, unless it points nearly straight up
/// or down.
fn up_beside(way: Vec3) -> Vec3 {
    if way.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y }
}

/// The rope's points from `from` to `to`, bent sideways by the wave.
fn lay_rope(points: &mut Vec<Vec3>, from: Vec3, to: Vec3, wave: f32, phase: f32) {
    let run = to - from;
    let length = run.length();
    if length < 1e-3 {
        return;
    }
    let way = run / length;
    let side = way.cross(up_beside(way)).normalize_or_zero();
    let pieces = ((length / PIECE).ceil() as usize).clamp(1, MOST_POINTS - 1);
    let bend = wave * phase.sin();
    for index in 0..=pieces {
        let along = index as f32 / pieces as f32;
        let sway = bend * (std::f32::consts::PI * along).sin();
        points.push(from + run * along + side * sway);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rope_runs_in_pieces_of_04_u_and_bends_most_in_its_middle() {
        let mut points = Vec::new();
        let (from, to) = (Vec3::ZERO, Vec3::new(0.0, 0.0, -4.0));
        lay_rope(&mut points, from, to, 0.28, std::f32::consts::FRAC_PI_2);
        assert_eq!(points.len(), 11);
        assert_eq!(points[0], from);
        assert!((points[10] - to).length() < 1e-5);
        let middle = points[5];
        assert!((middle.x.abs() - 0.28).abs() < 1e-5, "{middle}");
        // With no wave it lies straight.
        points.clear();
        lay_rope(&mut points, from, to, 0.0, 1.0);
        assert!(points.iter().all(|point| point.x.abs() < 1e-6));
    }
}
