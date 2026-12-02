//! P1.24, the Gravity Boots, against `docs/research/hero-controller.md`, "The Gravity
//! Boots": on a magnetic floor his frame turns to it and he moves in it, so he walks up a
//! magnetic curve onto a wall and over onto a ceiling, jumps off a wall and comes back to
//! it, and off magnetic floors falls and rights himself. Read in UYA's code, not traced,
//! so the tests check the code's rules on synthetic levels.

use bevy::prelude::*;
use rac_hero::{
    Abilities, BodyPlacement, Collider, HeroMotion, HeroProfile, HeroState, Material, ParryWorld,
    controller::step,
};
use rac_input::{Action, Buttons, PlayerInput};
use std::f32::consts::PI;

/// Where the curve starts, and its radius.
const START_Z: f32 = -5.0;
const RADIUS: f32 = 6.0;
/// Each piece of the curve turns by this much.
const STEP_DEGREES: f32 = 7.5;

fn input(stick: [i8; 2], pressed: &[Action]) -> PlayerInput {
    let mut set = Buttons::NONE;
    for &action in pressed {
        set.insert(action);
    }
    PlayerInput {
        move_stick: stick,
        look: [0, 0],
        look_stick: [0, 0],
        held: set,
        pressed: set,
    }
}

fn idle() -> PlayerInput {
    input([0, 0], &[])
}

fn forward() -> PlayerInput {
    input([0, 127], &[])
}

fn block(centre: Vec3, half_extents: Vec3, rotation: Quat, material: Material) -> BodyPlacement {
    BodyPlacement {
        material,
        ..BodyPlacement::fixed(Collider::Cuboid { half_extents }, centre, rotation)
    }
}

/// A floor running into a curve that rises ahead (−Z) up to a wall facing +Z and over
/// onto a ceiling facing down, its pieces magnetic up to `magnetic_to` degrees round.
fn pipe(magnetic_to: f32) -> Vec<BodyPlacement> {
    let centre = Vec3::new(0.0, RADIUS, START_Z);
    let mut bodies = vec![block(
        Vec3::new(0.0, -0.5, START_Z + 15.0),
        Vec3::new(3.0, 0.5, 15.0),
        Quat::IDENTITY,
        Material::Magnetic,
    )];
    let pieces = (180.0 / STEP_DEGREES) as usize;
    let half_length = RADIUS * (STEP_DEGREES.to_radians() / 2.0).sin() + 0.1;
    for piece in 0..pieces {
        let degrees = (piece as f32 + 0.5) * STEP_DEGREES;
        let angle = degrees.to_radians();
        // Its inside face, facing the curve's centre.
        let normal = Vec3::new(0.0, angle.cos(), angle.sin());
        let surface = centre - normal * RADIUS;
        let material = if degrees < magnetic_to {
            Material::Magnetic
        } else {
            Material::Solid
        };
        bodies.push(block(
            surface - normal * 0.25,
            Vec3::new(3.0, 0.25, half_length),
            Quat::from_rotation_x(angle),
            material,
        ));
    }
    let ceiling = if magnetic_to >= 180.0 {
        Material::Magnetic
    } else {
        Material::Solid
    };
    bodies.push(block(
        Vec3::new(0.0, 2.0 * RADIUS + 0.25, START_Z + 10.0),
        Vec3::new(3.0, 0.25, 10.0),
        Quat::IDENTITY,
        ceiling,
    ));
    bodies
}

struct Rig {
    hero: HeroMotion,
    profile: HeroProfile,
    world: ParryWorld,
    camera_yaw: f32,
}

impl Rig {
    fn new(bodies: &[BodyPlacement]) -> Self {
        let mut rig = Self {
            hero: HeroMotion::new(Vec3::new(0.0, 0.0, 2.0), 0.0),
            profile: HeroProfile::uya(),
            world: ParryWorld::new(bodies),
            camera_yaw: 0.0,
        };
        rig.tick(&idle());
        rig
    }

    fn tick(&mut self, input: &PlayerInput) {
        step(
            &mut self.hero,
            input,
            self.camera_yaw,
            &self.profile,
            &self.world,
        );
    }

    fn until(
        &mut self,
        limit: usize,
        input: &PlayerInput,
        done: impl Fn(&HeroMotion) -> bool,
    ) -> usize {
        for count in 0..limit {
            if done(&self.hero) {
                return count;
            }
            self.tick(input);
        }
        panic!(
            "not done in {limit} ticks: at {}, up {}, {:?}",
            self.hero.position,
            self.hero.up(),
            self.hero.state
        );
    }

    /// Walks him up the curve onto its wall, his up turned to face +Z.
    fn walk_onto_the_wall(&mut self) {
        self.until(400, &forward(), |hero| hero.up().z > 0.97);
    }
}

#[test]
fn he_walks_up_a_magnetic_curve_onto_its_wall_and_over_onto_its_ceiling() {
    let mut rig = Rig::new(&pipe(360.0));
    rig.walk_onto_the_wall();
    let hero = &rig.hero;
    assert!(hero.boots_held && hero.ground.is_some(), "{:?}", hero.state);
    // On the wall: its face is at z = START_Z − RADIUS.
    assert!(
        (hero.position.z - (START_Z - RADIUS)).abs() < 0.3,
        "{}",
        hero.position
    );
    assert!(hero.position.y > 3.0, "{}", hero.position);
    // With the camera still looking along −Z, into the wall, pushing forward goes up it;
    // over the top the camera turns round to look along +Z, as a following camera would.
    rig.until(200, &forward(), |hero| hero.up().y < -0.5);
    rig.camera_yaw = PI;
    rig.until(300, &forward(), |hero| hero.up().y < -0.99);
    for _ in 0..30 {
        rig.tick(&forward());
    }
    let hero = &rig.hero;
    assert!(hero.boots_held && hero.ground.is_some(), "{:?}", hero.state);
    assert!(
        (hero.position.y - 2.0 * RADIUS).abs() < 0.1,
        "upside down on the ceiling: {}",
        hero.position
    );
    assert!(hero.position.z > START_Z + 0.5, "{}", hero.position);
    // Let go of the stick, he stops and stays.
    for _ in 0..60 {
        rig.tick(&idle());
    }
    let at = rig.hero.position;
    for _ in 0..60 {
        rig.tick(&idle());
    }
    assert!(
        rig.hero.position.distance(at) < 0.2,
        "{}",
        rig.hero.position
    );
    assert!(rig.hero.up().y < -0.99);
}

#[test]
fn without_the_boots_the_curve_is_only_a_slope() {
    let mut rig = Rig::new(&pipe(360.0));
    rig.hero = rig.hero.clone().with_abilities(Abilities {
        gravity_boots: false,
        ..Abilities::ALL
    });
    for _ in 0..400 {
        rig.tick(&forward());
    }
    assert_eq!(rig.hero.frame, Quat::IDENTITY);
    assert!(!rig.hero.boots_held);
    assert!(rig.hero.position.y < 3.0, "{}", rig.hero.position);
}

#[test]
fn a_jump_off_the_wall_comes_back_to_it() {
    let mut rig = Rig::new(&pipe(360.0));
    rig.walk_onto_the_wall();
    for _ in 0..20 {
        rig.tick(&idle());
    }
    let wall_z = rig.hero.position.z;
    rig.tick(&input([0, 0], &[Action::Jump]));
    rig.until(30, &idle(), |hero| hero.ground.is_none());
    // Up his own up: away from the wall, along +Z.
    rig.until(30, &idle(), |hero| hero.position.z > wall_z + 0.5);
    assert!(rig.hero.boots_held);
    rig.until(120, &idle(), |hero| hero.ground.is_some());
    let hero = &rig.hero;
    assert!(hero.boots_held && hero.up().z > 0.97, "up {}", hero.up());
    assert!((hero.position.z - wall_z).abs() < 0.1, "{}", hero.position);
}

#[test]
fn off_a_magnetic_floor_he_falls_and_rights_himself() {
    // A magnetic slab tilted 30° to rise ahead, 6 u above an ordinary floor: he walks up
    // it turned to it, off its end, and falls to the floor once it is out of reach.
    let tilt = 30f32.to_radians();
    let bodies = [
        block(
            Vec3::new(0.0, -0.5, 0.0),
            Vec3::new(30.0, 0.5, 30.0),
            Quat::IDENTITY,
            Material::Solid,
        ),
        block(
            Vec3::new(0.0, 6.0, -2.0),
            Vec3::new(3.0, 0.25, 4.0),
            Quat::from_rotation_x(tilt),
            Material::Magnetic,
        ),
    ];
    let mut rig = Rig::new(&bodies);
    rig.hero.position = Vec3::new(0.0, 6.5, 0.0);
    rig.until(120, &idle(), |hero| {
        hero.boots_held && hero.ground.is_some() && (hero.up().z - tilt.sin()).abs() < 0.02
    });
    // The probe along his down passes the end before his feet leave it.
    rig.until(240, &forward(), |hero| !hero.boots_held);
    rig.until(30, &forward(), |hero| hero.ground.is_none());
    assert!(!rig.hero.boots_held && rig.hero.position.y > 6.0);
    rig.until(240, &idle(), |hero| {
        hero.ground.is_some() && hero.frame == Quat::IDENTITY && hero.state == HeroState::Idle
    });
    assert!(rig.hero.position.y.abs() < 0.01, "{}", rig.hero.position);
}
