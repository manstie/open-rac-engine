//! The look of the demo's Hypershot targets ([`rac_hero::SwingTarget`]). Without a game's
//! models each is the greybox's sphere; with them ([`HypershotTargetModels`], UYA's classes
//! 0x323 and 0x2F6 from the user's disc) the sphere hides for the model. Either way each
//! shows its glow ([`crate::fx::TargetDome`]), and the model and glow turn 180° a second
//! about the vertical, as UYA's targets' update turns them (0x300930, `hero-controller.md`,
//! "The Hypershot").

use std::f32::consts::PI;

use bevy::light::NotShadowCaster;
use bevy::math::Affine2;
use bevy::prelude::*;
use rac_hero::{SwingTarget, SwingTargetKind};

use crate::fx::{FxImages, FxRecipes, Tex, dome_mesh, dome_scroll, fx_material};

/// How fast a target's model turns: 0.0524 rad a frame.
const TURN: f32 = PI;

/// Marks a target the demo dresses.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct HypershotTargetLook;

/// What turns, a child of its target: its model and glow.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Turning;

/// A target's [`Turning`] child.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Turner(Entity);

/// Marks a target whose glow is made.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Glowing;

/// A target's glow, its texture moving `scroll` of a band a tick.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct DomeLight {
    texture: Tex,
    scroll: f32,
}

/// The targets' models from a game: each kind's surfaces, in the target's space (its
/// middle at the origin, Y up).
#[derive(Resource, Debug, Clone, Default)]
pub struct HypershotTargetModels {
    pub swing: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
    pub pull: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
}

/// Gives each target its turning child.
pub(crate) fn add_turners(
    targets: Query<Entity, (With<HypershotTargetLook>, Without<Turner>)>,
    mut commands: Commands,
) {
    for target in &targets {
        let turning = commands
            .spawn((
                Name::new("Hypershot target look"),
                Turning,
                Transform::default(),
                Visibility::default(),
                ChildOf(target),
            ))
            .id();
        commands.entity(target).insert(Turner(turning));
    }
}

/// Puts the game's model on each target not yet dressed, hiding its sphere.
pub(crate) fn dress(
    models: Res<HypershotTargetModels>,
    targets: Query<(Entity, &SwingTarget, &Turner), (With<HypershotTargetLook>, With<Mesh3d>)>,
    mut commands: Commands,
) {
    for (entity, target, turner) in &targets {
        let parts = match target.kind {
            SwingTargetKind::Swing => &models.swing,
            SwingTargetKind::Pull => &models.pull,
            // Dynamo platforms dress themselves (`crate::dynamo`).
            SwingTargetKind::Dynamo => continue,
        };
        if parts.is_empty() {
            continue;
        }
        for (mesh, material) in parts {
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                ChildOf(turner.0),
            ));
        }
        commands
            .entity(entity)
            .remove::<(Mesh3d, MeshMaterial3d<StandardMaterial>)>();
    }
}

/// Gives each target its kind's glow from the effects.
pub(crate) fn light(
    recipes: Res<FxRecipes>,
    images: Res<FxImages>,
    targets: Query<(Entity, &SwingTarget, &Turner), (With<HypershotTargetLook>, Without<Glowing>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    for (entity, target, turner) in &targets {
        commands.entity(entity).insert(Glowing);
        let Some(fx) = recipes.hypershot() else {
            continue;
        };
        let dome = match target.kind {
            SwingTargetKind::Swing => fx.swing_target.as_ref(),
            SwingTargetKind::Pull => fx.pull_target.as_ref(),
            SwingTargetKind::Dynamo => None,
        };
        let Some(dome) = dome else {
            continue;
        };
        let mesh = meshes.add(dome_mesh(dome));
        for place in dome.places() {
            let material = fx_material(
                &mut materials,
                &images,
                dome.texture,
                dome.colour,
                dome.blend,
            );
            commands.spawn((
                Name::new("Hypershot target glow"),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material),
                DomeLight {
                    texture: dome.texture,
                    scroll: dome.scroll,
                },
                NotShadowCaster,
                place,
                ChildOf(turner.0),
            ));
        }
    }
}

/// Turns the targets' models and glows.
pub(crate) fn turn(time: Res<Time>, mut models: Query<&mut Transform, With<Turning>>) {
    let angle = TURN * time.delta_secs();
    for mut transform in &mut models {
        transform.rotate_y(angle);
    }
}

/// Moves the glows' textures on, in the image the effects have now (a game's may come
/// after the glow is made).
pub(crate) fn scroll_lights(
    time: Res<Time>,
    images: Res<FxImages>,
    lights: Query<(&DomeLight, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let ticks = time.elapsed_secs_wrapped() * 60.0;
    for (light, material) in &lights {
        let Some(mut material) = materials.get_mut(&material.0) else {
            continue;
        };
        let moved = dome_scroll(light.scroll, ticks);
        material.uv_transform = Affine2::from_translation(Vec2::new(0.0, moved));
        let image = images.0.get(&light.texture);
        if material.base_color_texture.as_ref() != image {
            material.base_color_texture = image.cloned();
        }
    }
}
