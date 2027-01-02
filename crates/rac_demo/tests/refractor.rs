//! The Refractor against the demo's beamer (`weapons.md`, "The Refractor"; `enemies.md`,
//! "The beam"): with it up in his hand the beamer's beams end at its sphere and don't hurt
//! him, and what it catches it sends back at the beamer.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use rac_combat::weapons::Hand;
use rac_combat::{Armory, Arsenal, CombatPlugin, Hitpoints};
use rac_demo::{Bestiary, EnemyKind, EnemyPlugin, EnemyShot, enemy_bundle};
use rac_hero::{Collider, Health, HeroPlugin, HeroProfile, hero_bundle};
use rac_input::PlayerInputs;
use rac_sim::{SimPlugin, TICK_HZ};
use std::f32::consts::PI;
use std::time::Duration;

/// One tick per update: a floor, the hero at the origin facing −z, holding the Refractor
/// if `refractor`, and a beamer `ahead` of him facing him.
fn yard(ahead: f32, refractor: bool) -> (App, Entity, Entity) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        SimPlugin,
        HeroPlugin,
        CombatPlugin,
        EnemyPlugin,
    ))
    .init_resource::<PlayerInputs>()
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / TICK_HZ,
    )));
    app.world_mut().spawn((
        Collider::Cuboid {
            half_extents: Vec3::new(50.0, 0.5, 50.0),
        },
        Transform::from_xyz(0.0, -0.5, 0.0),
    ));
    let armory = app.world().resource::<Armory>().clone();
    let mut arsenal = Arsenal::default();
    if refractor {
        let weapon = armory.find("Refractor").unwrap();
        arsenal.give(weapon, &armory);
        arsenal.hand = Hand::Gun { weapon, ticks: 100 };
    }
    let profile = HeroProfile::uya();
    let hero = app
        .world_mut()
        .spawn((hero_bundle(0, Vec3::ZERO, 0.0, -20.0, &profile), arsenal))
        .id();
    let def = *Bestiary::default().beamer;
    let enemy = app
        .world_mut()
        .spawn(enemy_bundle(
            EnemyKind::Beamer,
            &def,
            Vec3::new(0.0, 0.0, -ahead),
            PI,
            Vec::new(),
            None,
            None,
        ))
        .id();
    app.update(); // Starts the clock.
    (app, hero, enemy)
}

struct Seen {
    hurt: bool,
    /// The nearest a beam's tip came to his feet.
    nearest_tip: f32,
    beamer_hit: bool,
}

fn run(app: &mut App, hero: Entity, enemy: Entity, ticks: usize) -> Seen {
    let health = |app: &App| app.world().get::<Health>(hero).unwrap().current;
    let hitpoints = |app: &App| app.world().get::<Hitpoints>(enemy).unwrap().current;
    let (full, whole) = (health(app), hitpoints(app));
    let mut nearest_tip = f32::MAX;
    for _ in 0..ticks {
        app.update();
        for shot in app.world_mut().query::<&EnemyShot>().iter(app.world()) {
            if shot.0.anchor.is_some() {
                nearest_tip = nearest_tip.min(shot.0.position.length());
            }
        }
    }
    Seen {
        hurt: health(app) < full,
        nearest_tip,
        beamer_hit: hitpoints(app) < whole,
    }
}

#[test]
fn the_refractor_up_takes_the_beamers_beams_and_sends_them_back() {
    // Veldin's beamer aims 4 u low, so its beams land on the ground before him; from its
    // hands (1.6 u to its sides) 4 u away, their lines cross the sphere, but from 5 u or
    // more they land short of it.
    let (mut app, hero, enemy) = yard(4.0, true);
    let seen = run(&mut app, hero, enemy, 600);
    assert!(!seen.hurt);
    // They end at the sphere before him (1.2 round, its middle 0.24 u ahead of him).
    assert!(
        (0.8..1.8).contains(&seen.nearest_tip),
        "{}",
        seen.nearest_tip
    );
    assert!(seen.beamer_hit, "the Refractor never sent a beam back");
}
