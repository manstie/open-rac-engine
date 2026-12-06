//! The look of the Refractor's sphere while it is in a hero's hand (`weapons.md`, "The
//! Refractor"): a placeholder for the game's fans of rings (0x367D38), a ball at the
//! sphere, as big as it is, its light by how many rings it has, violet while charged and
//! blue at rest, as the game's muzzle glow (0x367158). Its beam and what it lights where it
//! ends are the guns' effects (`effects.ron`, "refractor").

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use rac_combat::{Armory, Arsenal};
use rac_hero::Hero;

use crate::DemoEntity;

/// A hero's Refractor's sphere, by his player.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct RefractorLook {
    player: usize,
}

/// Its colours, at rest and charged: (0x20, 0x20, 0xFF) and (0xFF, 0x20, 0xD0) [code].
const REST: Color = Color::srgb(0.125, 0.125, 1.0);
const CHARGED: Color = Color::srgb(1.0, 0.125, 0.8);
/// How strongly it glows with all its rings, at rest and charged.
const GLOW: (f32, f32) = (0.25, 0.4);

/// Puts each hero's sphere where his Refractor's is, or hides it.
pub(crate) fn show(
    armory: Res<Armory>,
    heroes: Query<(&Hero, &Arsenal)>,
    mut looks: Query<(
        &RefractorLook,
        &mut Transform,
        &mut Visibility,
        &MeshMaterial3d<StandardMaterial>,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    for (hero, arsenal) in &heroes {
        let view = arsenal.refractor(&armory);
        let look = looks
            .iter_mut()
            .find(|(look, ..)| look.player == hero.player);
        let Some((_, mut transform, mut visibility, material)) = look else {
            if view.is_some() {
                let material = materials.add(StandardMaterial {
                    base_color: REST.with_alpha(0.0),
                    alpha_mode: AlphaMode::Add,
                    unlit: true,
                    cull_mode: None,
                    ..default()
                });
                commands.spawn((
                    Name::new("Refractor sphere"),
                    DemoEntity,
                    RefractorLook {
                        player: hero.player,
                    },
                    Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(24, 16))),
                    MeshMaterial3d(material),
                    NotShadowCaster,
                    Transform::default(),
                    Visibility::Hidden,
                ));
            }
            continue;
        };
        let Some(view) = view else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *visibility = Visibility::Inherited;
        transform.translation = view.centre;
        transform.scale = Vec3::splat(view.radius);
        transform.rotation = Quat::from_rotation_y(view.spin);
        let (colour, glow) = if view.charged {
            (CHARGED, GLOW.1)
        } else {
            (REST, GLOW.0)
        };
        let share = if view.up { view.rings / 14.0 } else { 0.0 };
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.base_color = colour.with_alpha(glow * share);
        }
    }
}
