//! The greybox level played with the hero controller: each test area can be done with
//! the moves it is built for (PLAN.md P1.4, P1.5).

use bevy::prelude::*;
use rac_demo::dynamo::DynamoPlatform;
use rac_demo::{
    CRATE_HALF, DUMMY_HEIGHT, Shape, Surface, TargetKind, greybox_level, melee_targets,
};
use rac_hero::{
    BodyPlacement, Collider, HeroMotion, HeroProfile, HeroState, JumpKind, LockOn, Material,
    ParryWorld, SwingTarget, SwingTargetKind, controller::step, lock_on, water::WaterVolume,
};
use rac_input::{Action, Buttons, PlayerInput};
use std::f32::consts::{FRAC_PI_2, PI};

/// Every solid box of the level, with moving ones where they start.
fn level_world() -> ParryWorld {
    let rails = greybox_level()
        .iter()
        .filter_map(|piece| piece.rail())
        .collect();
    let water = greybox_level()
        .iter()
        .filter_map(|piece| {
            let water = piece.water()?;
            Some(WaterVolume::new(piece.translation, water.half_extents))
        })
        .collect();
    let targets = greybox_level()
        .iter()
        .filter_map(|piece| piece.swing_target())
        .collect();
    ParryWorld::new(&level_bodies())
        .with_rails(rails)
        .with_water(water)
        .with_swing_targets(targets)
}

fn level_bodies() -> Vec<BodyPlacement> {
    greybox_level()
        .into_iter()
        .filter(|piece| piece.surface.is_solid())
        // Dynamo platforms come and go (`the_dynamo_platforms_step_up_to_the_shelf`).
        .filter(|piece| piece.surface != Surface::Dynamo)
        .filter_map(|piece| match piece.shape {
            Shape::Box { half_extents } => Some(BodyPlacement {
                material: piece.surface.material(),
                ..BodyPlacement::fixed(
                    Collider::Cuboid { half_extents },
                    piece
                        .mover
                        .map_or(piece.translation, |mover| mover.position_at(0)),
                    piece.rotation,
                )
            }),
            _ => None,
        })
        .collect()
}

fn input(stick: Option<[i8; 2]>, held: &[Action], pressed: &[Action]) -> PlayerInput {
    let mut held_buttons = Buttons::NONE;
    let mut pressed_buttons = Buttons::NONE;
    for &action in held.iter().chain(pressed) {
        held_buttons.insert(action);
    }
    for &action in pressed {
        pressed_buttons.insert(action);
    }
    PlayerInput {
        move_stick: stick.unwrap_or([0, 0]),
        look: [0, 0],
        look_stick: [0, 0],
        held: held_buttons,
        pressed: pressed_buttons,
    }
}

#[test]
fn the_wall_jump_shaft_leads_onto_the_high_platform() {
    let world = level_world();
    let profile = HeroProfile::uya();
    // At the foot of the taller left wall (its face is at x = 20.75), facing it.
    let mut hero = HeroMotion::new(Vec3::new(21.25, 0.0, -36.0), FRAC_PI_2);
    let press = input(None, &[], &[Action::Jump]);
    let mut wall_jumps = 0;
    for _ in 0..1500 {
        step(&mut hero, &press, 0.0, &profile, &world);
        if hero.state == HeroState::Jump(JumpKind::Wall) && hero.ticks == 1 {
            wall_jumps += 1;
        }
        if wall_jumps > 0 && hero.ground.is_some() {
            break;
        }
    }
    assert!(
        hero.position.y > 11.9 && hero.position.x > 23.5,
        "ended at {} after {wall_jumps} wall jumps",
        hero.position
    );
}

#[test]
fn the_3_u_block_can_be_grabbed_and_climbed() {
    let world = level_world();
    let profile = HeroProfile::uya();
    // The "3 u ledge" block's front face is at z = −34; stand 0.5 u in front, facing it.
    let mut hero = HeroMotion::new(Vec3::new(-24.0, 0.0, -33.5), 0.0);
    step(
        &mut hero,
        &input(None, &[], &[Action::Jump]),
        0.0,
        &profile,
        &world,
    );
    for _ in 0..60 {
        step(
            &mut hero,
            &input(None, &[Action::Jump], &[]),
            0.0,
            &profile,
            &world,
        );
        if hero.state == HeroState::LedgeGrab {
            break;
        }
    }
    assert_eq!(hero.state, HeroState::LedgeGrab);
    for _ in 0..30 {
        step(&mut hero, &input(None, &[], &[]), 0.0, &profile, &world);
    }
    assert_eq!(hero.state, HeroState::LedgeHang);
    step(
        &mut hero,
        &input(None, &[], &[Action::Jump]),
        0.0,
        &profile,
        &world,
    );
    for _ in 0..120 {
        step(&mut hero, &input(None, &[], &[]), 0.0, &profile, &world);
        if hero.ground.is_some() {
            break;
        }
    }
    assert!(hero.position.y > 2.9, "ended at {}", hero.position);
}

#[test]
fn the_grind_rail_carries_the_hero_up_to_its_end() {
    let world = level_world();
    let profile = HeroProfile::uya();
    // Under the rail near its low end, which runs along -z at x = 36 from 1.2 u up to 4 u.
    let mut hero = HeroMotion::new(Vec3::new(36.0, 0.0, -6.0), 0.0);
    step(&mut hero, &input(None, &[], &[]), 0.0, &profile, &world);
    step(
        &mut hero,
        &input(None, &[], &[Action::Jump]),
        0.0,
        &profile,
        &world,
    );
    let held = input(None, &[Action::Jump], &[]);
    let mut ticks = 0;
    while hero.state != HeroState::Grind {
        step(&mut hero, &held, 0.0, &profile, &world);
        ticks += 1;
        assert!(
            ticks < 120,
            "never got on the rail: {:?} at {}",
            hero.state,
            hero.position
        );
    }
    let mut highest_grinding = 0.0f32;
    while hero.state == HeroState::Grind {
        step(&mut hero, &input(None, &[], &[]), 0.0, &profile, &world);
        if hero.state == HeroState::Grind {
            highest_grinding = highest_grinding.max(hero.position.y);
        }
        ticks += 1;
        assert!(ticks < 600, "still grinding at {}", hero.position);
    }
    // Off the top end, near its 4.08 u.
    assert!(highest_grinding > 3.9, "{highest_grinding}");
    assert!(hero.position.z < -43.0, "{}", hero.position);
    assert_eq!(hero.state, HeroState::Fall);
}

/// A rail's index among the level's rails, as `level_world` and the demo list them.
fn rail_index(name: &str) -> usize {
    greybox_level()
        .iter()
        .filter(|piece| piece.rail().is_some())
        .position(|piece| piece.name == name)
        .unwrap_or_else(|| panic!("no rail named {name}"))
}

/// Jumps from the floor at `from` onto the rail above, facing −z.
fn jump_onto_rail(from: Vec3, profile: &HeroProfile, world: &ParryWorld) -> HeroMotion {
    let mut hero = HeroMotion::new(from, 0.0);
    step(&mut hero, &input(None, &[], &[]), 0.0, profile, world);
    step(
        &mut hero,
        &input(None, &[], &[Action::Jump]),
        0.0,
        profile,
        world,
    );
    let held = input(None, &[Action::Jump], &[]);
    for _ in 0..120 {
        if hero.state == HeroState::Grind {
            return hero;
        }
        step(&mut hero, &held, 0.0, profile, world);
    }
    panic!(
        "never got on the rail: {:?} at {}",
        hero.state, hero.position
    );
}

#[test]
fn the_rail_circuits_lanes_can_be_jumped_between() {
    let world = level_world();
    let outer = rail_index("rail circuit outer lane");
    let inner = rail_index("rail circuit inner lane");
    for profile in [HeroProfile::uya(), HeroProfile::dl()] {
        // Under the outer lane at the top of the west straight, which runs along −z at
        // x = 49 with its top 1 u up; the inner lane is 3 u to its right, at x = 52.
        let mut hero = jump_onto_rail(Vec3::new(49.0, 0.0, -22.0), &profile, &world);
        assert_eq!(hero.rail.map(|at| at.rail), Some(outer));
        // Facing −z with the camera behind, the stick's right is +x.
        for (stick, lane, x) in [([127, 0], inner, 52.0), ([-128, 0], outer, 49.0)] {
            for _ in 0..10 {
                step(&mut hero, &input(None, &[], &[]), 0.0, &profile, &world);
            }
            step(
                &mut hero,
                &input(Some(stick), &[], &[Action::Jump]),
                0.0,
                &profile,
                &world,
            );
            assert_eq!(hero.state, HeroState::Jump(JumpKind::GrindSwitch));
            let mut ticks = 0;
            while hero.state != HeroState::Grind {
                step(&mut hero, &input(None, &[], &[]), 0.0, &profile, &world);
                ticks += 1;
                assert!(
                    ticks < 90,
                    "never landed: {:?} at {}",
                    hero.state,
                    hero.position
                );
            }
            assert_eq!(hero.rail.map(|at| at.rail), Some(lane));
            assert!((hero.position.x - x).abs() < 0.05, "{}", hero.position);
            assert!((hero.position.y - 1.0).abs() < 0.05, "{}", hero.position);
            // Still on the straight.
            assert!(hero.position.z > -60.0, "{}", hero.position);
        }
    }
}

#[test]
fn the_broken_rails_gap_is_jumped_with_a_press_before_it() {
    // UYA's aimed jump gets on the rail across; DL's grind jump never takes another rail
    // (`deadlocked.rs` checks that it misses).
    let world = level_world();
    let (first, second) = (rail_index("broken rail 0"), rail_index("broken rail 1"));
    let profile = HeroProfile::uya();
    // Under its first part, which runs along −z at x = 42 to the break at z = −76.
    let mut hero = jump_onto_rail(Vec3::new(42.0, 0.0, -52.0), &profile, &world);
    assert_eq!(hero.rail.map(|at| at.rail), Some(first));
    let mut ticks = 0;
    while hero.position.z > -72.0 {
        step(&mut hero, &input(None, &[], &[]), 0.0, &profile, &world);
        ticks += 1;
        assert!(ticks < 300, "{:?} at {}", hero.state, hero.position);
    }
    // 4 u short of the break, inside the window: held over to the take-off.
    step(
        &mut hero,
        &input(None, &[], &[Action::Jump]),
        0.0,
        &profile,
        &world,
    );
    assert_eq!(hero.state, HeroState::Grind);
    let mut jumped = false;
    for _ in 0..180 {
        step(&mut hero, &input(None, &[], &[]), 0.0, &profile, &world);
        jumped |= hero.state == HeroState::Jump(JumpKind::Grind);
        if jumped && hero.state == HeroState::Grind {
            break;
        }
    }
    assert!(jumped);
    assert_eq!(hero.state, HeroState::Grind, "{}", hero.position);
    assert_eq!(hero.rail.map(|at| at.rail), Some(second));
}

#[test]
fn the_rail_circuit_goes_round_and_round() {
    let world = level_world();
    let inner = rail_index("rail circuit inner lane");
    // The inner lane is 143 u round; two laps at 12 u/s, and DL's 14.
    for (profile, lap_ticks) in [(HeroProfile::uya(), 715), (HeroProfile::dl(), 615)] {
        let mut hero = jump_onto_rail(Vec3::new(52.0, 0.0, -22.0), &profile, &world);
        assert_eq!(hero.rail.map(|at| at.rail), Some(inner));
        let (mut seams, mut off_rail, mut last_segment) = (0, 0, 0);
        for _ in 0..2 * lap_ticks + 120 {
            // The camera follows behind him, so DL's hero never hops round.
            let camera_yaw = hero.yaw;
            step(
                &mut hero,
                &input(None, &[], &[]),
                camera_yaw,
                &profile,
                &world,
            );
            match hero.rail {
                Some(at) if hero.state == HeroState::Grind => {
                    assert_eq!(at.rail, inner);
                    seams += usize::from(at.segment < last_segment);
                    last_segment = at.segment;
                }
                _ => off_rail += 1,
            }
            assert!(hero.position.y > 0.5, "fell off at {}", hero.position);
        }
        assert_eq!(seams, 2);
        // He rides straight on over the seam, as DL's hero does (UYA's drops off the
        // rail's end and gets back on 8 ticks later).
        assert_eq!(off_rail, 0);
        assert_eq!(hero.state, HeroState::Grind);
    }
}

#[test]
fn the_zip_line_carries_the_hero_down_from_the_high_platform() {
    let world = level_world();
    let profile = HeroProfile::uya();
    // On the high platform (top at 12 u), under the cable's start 2.2 u up, facing along
    // it (-z).
    let mut hero = HeroMotion::new(Vec3::new(28.25, 12.0, -35.0), 0.0);
    step(&mut hero, &input(None, &[], &[]), 0.0, &profile, &world);
    step(
        &mut hero,
        &input(None, &[], &[Action::Jump]),
        0.0,
        &profile,
        &world,
    );
    let held = input(None, &[Action::Jump], &[]);
    let mut ticks = 0;
    while hero.state != HeroState::ZipLine {
        step(&mut hero, &held, 0.0, &profile, &world);
        ticks += 1;
        assert!(
            ticks < 60,
            "never caught the cable: {:?} at {}",
            hero.state,
            hero.position
        );
    }
    while hero.state == HeroState::ZipLine {
        step(&mut hero, &input(None, &[], &[]), 0.0, &profile, &world);
        ticks += 1;
        assert!(ticks < 600, "still on the cable at {}", hero.position);
    }
    // Let go past the cable's end at z = -84, 3 u up, then down to the floor.
    assert!(hero.position.z < -84.0, "{}", hero.position);
    while hero.ground.is_none() {
        step(&mut hero, &input(None, &[], &[]), 0.0, &profile, &world);
        ticks += 1;
        assert!(ticks < 900, "never landed: {}", hero.position);
    }
    assert!(hero.position.y.abs() < 0.01, "{}", hero.position);
}

#[test]
fn the_pool_is_climbed_into_swum_across_and_jumped_out_of() {
    let world = level_world();
    let profile = HeroProfile::uya();
    let forward = input(Some([0, 127]), &[], &[]);
    // At the foot of the pool's steps, which climb along -z to its near wall at x = -50.
    let mut hero = HeroMotion::new(Vec3::new(-50.0, 0.0, -17.0), 0.0);
    let mut ticks = 0;
    while hero.state != HeroState::SurfaceIdle {
        step(&mut hero, &forward, 0.0, &profile, &world);
        ticks += 1;
        assert!(
            ticks < 600,
            "never got in: {:?} at {}",
            hero.state,
            hero.position
        );
    }
    // Swim across to the far wall, whose inside face is at z = -36.
    for _ in 0..600 {
        step(&mut hero, &forward, 0.0, &profile, &world);
    }
    assert_eq!(hero.state, HeroState::SurfaceSwim);
    assert!(hero.position.z < -35.0, "{}", hero.position);
    // The water jump clears the 4 u wall: the feet float at 3.38 and it rises about 1.5.
    step(
        &mut hero,
        &input(Some([0, 127]), &[], &[Action::Jump]),
        0.0,
        &profile,
        &world,
    );
    assert_eq!(hero.state, HeroState::Jump(JumpKind::Water));
    let held = input(Some([0, 127]), &[Action::Jump], &[]);
    let mut ticks = 0;
    while hero.ground.is_none() {
        step(&mut hero, &held, 0.0, &profile, &world);
        ticks += 1;
        assert!(
            ticks < 240,
            "never landed: {:?} at {}",
            hero.state,
            hero.position
        );
    }
    assert!(!hero.state.is_swimming());
    assert!(hero.position.z < -36.0, "{}", hero.position);
}

#[test]
fn the_melee_yard_has_a_dummy_to_lock_on_to() {
    // The yard's crates are solid, as in the demo, and each target is aimed at its middle.
    let mut bodies = level_bodies();
    let mut targets = Vec::new();
    for (index, target) in melee_targets().into_iter().enumerate() {
        let middle = match target.kind {
            TargetKind::Crate(_) => {
                let centre = target.position + Vec3::Y * CRATE_HALF;
                bodies.push(BodyPlacement::fixed(
                    Collider::Cuboid {
                        half_extents: Vec3::splat(CRATE_HALF),
                    },
                    centre,
                    Quat::IDENTITY,
                ));
                centre
            }
            TargetKind::Dummy => target.position + Vec3::Y * DUMMY_HEIGHT / 2.0,
        };
        targets.push((Entity::from_raw_u32(index as u32 + 1).unwrap(), middle));
    }
    let world = ParryWorld::new(&bodies);
    let profile = HeroProfile::uya();
    // Past the crates on the right, facing the dummies with the camera behind him.
    let hero = HeroMotion::new(Vec3::new(6.0, 0.0, 9.0), PI);
    let mut lock = LockOn::default();
    lock_on::update(
        &mut lock,
        &hero,
        &input(None, &[Action::LockOn], &[Action::LockOn]),
        PI,
        &targets,
        &profile.lock_on,
        &world,
    );
    let dummy = melee_targets()
        .iter()
        .position(|target| target.name == "dummy 2")
        .unwrap();
    assert_eq!(lock.target, Some(targets[dummy].0));
}

/// Walks forward off a platform's edge until the Hypershot comes out, then fires it.
fn fire_off_the_edge(hero: &mut HeroMotion, profile: &HeroProfile, world: &ParryWorld) {
    let forward = input(Some([0, 127]), &[], &[]);
    for _ in 0..240 {
        if hero.hypershot.out {
            break;
        }
        step(hero, &forward, 0.0, profile, world);
    }
    assert!(hero.hypershot.out, "never came out, at {}", hero.position);
    step(
        hero,
        &input(None, &[], &[Action::Fire]),
        0.0,
        profile,
        world,
    );
}

#[test]
fn the_swing_target_swings_the_hero_across_the_gap() {
    let world = level_world();
    let profile = HeroProfile::uya();
    let mut hero = HeroMotion::new(Vec3::new(14.0, 4.0, -83.0), 0.0);
    fire_off_the_edge(&mut hero, &profile, &world);
    assert_eq!(hero.state, HeroState::Swing);
    // Held through the bottom, let go rising towards the far platform.
    let hold = input(None, &[Action::Fire], &[]);
    for _ in 0..400 {
        if hero.position.z < -96.0 && hero.velocity.y > 0.0 {
            break;
        }
        step(&mut hero, &hold, 0.0, &profile, &world);
    }
    let forward = input(Some([0, 127]), &[], &[]);
    for _ in 0..300 {
        step(&mut hero, &forward, 0.0, &profile, &world);
        if hero.ground.is_some() {
            break;
        }
    }
    assert!(
        (hero.position.y - 4.0).abs() < 0.1 && hero.position.z < -100.0,
        "landed at {}",
        hero.position
    );
}

#[test]
fn the_pull_target_pulls_the_hero_up_onto_the_ledge() {
    let world = level_world();
    let profile = HeroProfile::uya();
    let mut hero = HeroMotion::new(Vec3::new(14.0, 4.0, -105.0), 0.0);
    fire_off_the_edge(&mut hero, &profile, &world);
    assert_eq!(hero.state, HeroState::HookOut);
    let hold = input(None, &[Action::Fire], &[]);
    let mut pulled = false;
    for _ in 0..400 {
        step(&mut hero, &hold, 0.0, &profile, &world);
        pulled |= hero.state == HeroState::Pulled;
        if pulled && hero.ground.is_some() {
            break;
        }
    }
    assert!(pulled);
    assert!(
        (hero.position.y - 8.0).abs() < 0.1,
        "ended at {} in {:?}",
        hero.position,
        hero.state
    );
}

/// The level with its Dynamo platforms as they are now: solid or not where they stand,
/// their targets after the level's own.
fn dynamo_world(platforms: &[(DynamoPlatform, Vec3)]) -> ParryWorld {
    let mut bodies = level_bodies();
    let mut targets: Vec<SwingTarget> = greybox_level()
        .iter()
        .filter_map(|piece| piece.swing_target())
        .collect();
    for (platform, half_extents) in platforms {
        bodies.push(BodyPlacement {
            material: if platform.solid {
                Material::Solid
            } else {
                Material::Ghost
            },
            ..BodyPlacement::fixed(
                Collider::Cuboid {
                    half_extents: *half_extents,
                },
                platform.position(),
                Quat::IDENTITY,
            )
        });
        let mut target = SwingTarget::new(platform.position(), SwingTargetKind::Dynamo);
        target.ready = platform.ready();
        targets.push(target);
    }
    ParryWorld::new(&bodies).with_swing_targets(targets)
}

#[test]
fn the_dynamo_platforms_step_up_to_the_shelf() {
    let profile = HeroProfile::uya();
    let mut platforms: Vec<(DynamoPlatform, Vec3)> = greybox_level()
        .iter()
        .filter(|piece| piece.surface == Surface::Dynamo)
        .map(|piece| match piece.shape {
            Shape::Box { half_extents } => (DynamoPlatform::new(piece.translation), half_extents),
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(platforms.len(), 2);
    let first_target = greybox_level()
        .iter()
        .filter(|piece| piece.swing_target().is_some())
        .count();
    // On the pull ledge's far end, facing the platforms.
    let mut hero = HeroMotion::new(Vec3::new(14.0, 8.0, -119.0), 0.0);
    let tick = |hero: &mut HeroMotion, input: &PlayerInput, platforms: &mut Vec<_>| {
        let world = dynamo_world(platforms);
        step(hero, input, 0.0, &profile, &world);
        for (index, (platform, _)) in platforms.iter_mut().enumerate() {
            let shocked = hero.hypershot.shocked == Some(first_target + index);
            platform.step(shocked, hero.position.distance(platform.position()));
        }
    };
    let idle = input(None, &[], &[]);
    for _ in 0..10 {
        tick(&mut hero, &idle, &mut platforms);
    }
    // Folded, he can't stand on them: nothing to climb.
    assert!(!platforms[0].0.solid);
    let mut climbed = 8.0f32;
    for (index, top) in [(0, 10.0), (1, 12.0)] {
        // Wait for the Hypershot to be ready, shock the nearer platform, and let it
        // unfold down to its place.
        for _ in 0..20 {
            tick(&mut hero, &idle, &mut platforms);
        }
        tick(
            &mut hero,
            &input(None, &[], &[Action::Fire]),
            &mut platforms,
        );
        for _ in 0..90 {
            tick(&mut hero, &idle, &mut platforms);
            if platforms[index].0.raised < 0.2 {
                break;
            }
        }
        assert!(platforms[index].0.solid, "platform {index} not up");
        // Up to the edge, then a jump onto it, steering until over its middle.
        let centre = platforms[index].0.rest.z;
        let edge = centre + 3.5;
        let forward = input(Some([0, 127]), &[], &[]);
        let steer = input(Some([0, 90]), &[], &[]);
        for _ in 0..120 {
            if hero.position.z < edge {
                break;
            }
            tick(&mut hero, &forward, &mut platforms);
        }
        tick(
            &mut hero,
            &input(Some([0, 90]), &[], &[Action::Jump]),
            &mut platforms,
        );
        for air in 0..90 {
            let over = hero.position.z < centre + 0.5;
            let held = if over { &idle } else { &steer };
            // A double jump near the top of the first.
            let again = input(Some(held.move_stick), &[], &[Action::Jump]);
            tick(
                &mut hero,
                if air == 14 { &again } else { held },
                &mut platforms,
            );
            if hero.ground.is_some() && hero.position.y > climbed + 1.0 {
                break;
            }
        }
        // Stop on it.
        for _ in 0..20 {
            tick(&mut hero, &idle, &mut platforms);
        }
        assert!(
            (hero.position.y - top).abs() < 0.1,
            "platform {index}: at {} in {:?}",
            hero.position,
            hero.state
        );
        climbed = hero.position.y;
    }
}

#[test]
fn the_magnetic_half_pipe_takes_the_hero_onto_its_ceiling() {
    let profile = HeroProfile::uya();
    let world = level_world();
    // Facing −z, the way in.
    let mut hero = HeroMotion::new(Vec3::new(-60.0, 0.0, -62.0), 0.0);
    let forward = input(Some([0, 127]), &[], &[]);
    let mut camera_yaw = 0.0;
    let mut upside_down = false;
    for _ in 0..600 {
        // Over the top, look back the way he goes, as a following camera would.
        if hero.up().y < -0.5 {
            camera_yaw = PI;
        }
        step(&mut hero, &forward, camera_yaw, &profile, &world);
        if hero.up().y < -0.99 && hero.ground.is_some() && hero.position.z > -66.0 {
            upside_down = true;
            break;
        }
    }
    assert!(
        upside_down,
        "at {}, up {}, {:?}",
        hero.position,
        hero.up(),
        hero.state
    );
    assert!(hero.boots_held);
    assert!((hero.position.y - 12.0).abs() < 0.1, "{}", hero.position);
}
