//! The look of the demo's Hypershot targets ([`rac_hero::SwingTarget`]). Without a game's
//! models each is the greybox's sphere; with them ([`HypershotTargetModels`], UYA's classes
//! 0x323 and 0x2F6 from the user's disc) the sphere hides and the model turns 180° a
//! second about the vertical, as UYA's targets' update turns them (0x300930,
//! `hero-controller.md`, "The Hypershot").

use std::f32::consts::PI;

use bevy::prelude::*;
use rac_hero::{SwingTarget, SwingTargetKind};

/// How fast a target's model turns: 0.0524 rad a frame.
const TURN: f32 = PI;

/// Marks a target the demo dresses.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct HypershotTargetLook;

/// A target's model, the turning child of its target.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Turning;

/// The targets' models from a game: each kind's surfaces, in the target's space (its
/// middle at the origin, Y up).
#[derive(Resource, Debug, Clone, Default)]
pub struct HypershotTargetModels {
    pub swing: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
    pub pull: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
}

/// Puts the game's model on each target not yet dressed, hiding its sphere.
pub(crate) fn dress(
    models: Res<HypershotTargetModels>,
    targets: Query<(Entity, &SwingTarget), (With<HypershotTargetLook>, With<Mesh3d>)>,
    mut commands: Commands,
) {
    for (entity, target) in &targets {
        let parts = match target.kind {
            SwingTargetKind::Swing => &models.swing,
            SwingTargetKind::Pull => &models.pull,
        };
        if parts.is_empty() {
            continue;
        }
        let model = commands
            .spawn((
                Name::new("Hypershot target model"),
                Turning,
                Transform::default(),
                Visibility::default(),
            ))
            .with_children(|model| {
                for (mesh, material) in parts {
                    model.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
                }
            })
            .id();
        commands
            .entity(entity)
            .remove::<(Mesh3d, MeshMaterial3d<StandardMaterial>)>()
            .add_child(model);
    }
}

/// Turns the targets' models.
pub(crate) fn turn(time: Res<Time>, mut models: Query<&mut Transform, With<Turning>>) {
    let angle = TURN * time.delta_secs();
    for mut transform in &mut models {
        transform.rotate_y(angle);
    }
}
