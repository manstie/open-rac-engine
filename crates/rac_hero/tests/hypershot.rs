//! P1.23, the Hypershot, against `docs/research/hero-controller.md`, "The Hypershot": it
//! comes out by itself high up near a target, fires at the fire button, swings him from a
//! swing target until he lets go, and pulls him to a pull target. Read in UYA's code, not
//! traced, so the tests check the code's rules on synthetic levels.

use bevy::prelude::*;
use rac_hero::{
    Abilities, BodyPlacement, Collider, HeroMotion, HeroProfile, HeroState, Material, ParryWorld,
    SwingBeat, SwingTarget, SwingTargetKind,
    controller::{StepEvents, step},
};
use rac_input::{Action, Buttons, PlayerInput};

fn input(stick: Option<[i8; 2]>, held: &[Action], pressed: &[Action]) -> PlayerInput {
    let buttons = |actions: &[Action]| {
        let mut set = Buttons::NONE;
        for &action in actions {
            set.insert(action);
        }
        set
    };
    let (held, pressed) = (buttons(held), buttons(pressed));
    PlayerInput {
        move_stick: stick.unwrap_or([0, 0]),
        look: [0, 0],
        look_stick: [0, 0],
        held: held | pressed,
        pressed,
    }
}

fn idle() -> PlayerInput {
    input(None, &[], &[])
}

fn block(centre: Vec3, half_extents: Vec3) -> BodyPlacement {
    BodyPlacement {
        material: Material::Solid,
        ..BodyPlacement::fixed(Collider::Cuboid { half_extents }, centre, Quat::IDENTITY)
    }
}

fn floor() -> BodyPlacement {
    block(Vec3::new(0.0, -0.5, 0.0), Vec3::new(100.0, 0.5, 100.0))
}

struct Rig {
    hero: HeroMotion,
    profile: HeroProfile,
    world: ParryWorld,
}

impl Rig {
    fn new(bodies: &[BodyPlacement], targets: Vec<SwingTarget>, position: Vec3) -> Self {
        let mut rig = Self {
            hero: HeroMotion::new(position, 0.0),
            profile: HeroProfile::uya(),
            world: ParryWorld::new(bodies).with_swing_targets(targets),
        };
        rig.tick(&idle());
        rig
    }

    fn tick(&mut self, input: &PlayerInput) -> StepEvents {
        step(&mut self.hero, input, 0.0, &self.profile, &self.world)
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
            "gave up after {limit} ticks in {:?} at {}",
            self.hero.state, self.hero.position
        );
    }
}

/// A 4 u platform the hero stands on, facing −z, and a swing target 8 u above its top and
/// 10 u ahead, over a drop to the floor.
fn swing_gap() -> (Rig, Vec3) {
    let target = Vec3::new(0.0, 12.0, -10.0);
    let platform = block(Vec3::new(0.0, 2.0, 0.0), Vec3::new(3.0, 2.0, 3.0));
    let rig = Rig::new(
        &[floor(), platform],
        vec![SwingTarget::new(target, SwingTargetKind::Swing)],
        Vec3::new(0.0, 4.0, -2.0),
    );
    (rig, target)
}

/// Walks off the platform's edge until the Hypershot comes out by itself.
fn walk_off(rig: &mut Rig) {
    rig.until(120, &input(Some([0, 127]), &[], &[]), |hero| {
        hero.hypershot.out
    });
    assert!(rig.hero.ground.is_none(), "out on the ground");
}

#[test]
fn it_stays_away_on_the_ground_and_comes_out_by_itself_high_up_near_a_target() {
    let (mut rig, _) = swing_gap();
    for _ in 0..30 {
        rig.tick(&idle());
        assert!(!rig.hero.hypershot.out);
    }
    walk_off(&mut rig);
    // More than 2 u above the ground below.
    assert!(rig.hero.height_above_ground > 2.0);
}

#[test]
fn without_the_item_it_never_comes_out() {
    let (mut rig, _) = swing_gap();
    rig.hero.abilities = Abilities {
        hypershot: false,
        ..Abilities::ALL
    };
    for _ in 0..90 {
        rig.tick(&input(Some([0, 127]), &[Action::Fire], &[]));
        assert!(!rig.hero.hypershot.out);
        assert_ne!(rig.hero.state, HeroState::Swing);
    }
}

#[test]
fn fired_at_a_swing_target_he_swings_past_it_on_the_rope_and_flies_on_when_let_go() {
    let (mut rig, target) = swing_gap();
    walk_off(&mut rig);
    rig.tick(&input(None, &[], &[Action::Fire]));
    assert_eq!(rig.hero.state.game_number(), 43);
    let hold = input(None, &[Action::Fire], &[]);
    // The hook flies out and takes hold.
    rig.until(30, &hold, |hero| {
        hero.hypershot.hook.is_some_and(|hook| hook.at == target)
    });
    // He swings under it and on past it, held on the rope.
    let mut furthest = 0.0f32;
    let mut beats = 0;
    for _ in 0..150 {
        let beat = rig.hero.hypershot.beat;
        rig.tick(&hold);
        assert_eq!(rig.hero.state, HeroState::Swing);
        furthest = furthest.min(rig.hero.position.z - target.z);
        let rope = (target - rig.hero.position).length();
        assert!(rope < 12.0, "off the rope, {rope} u from the target");
        if rig.hero.hypershot.beat != beat
            && matches!(rig.hero.hypershot.beat, SwingBeat::Half { ticks: 0, .. })
        {
            beats += 1;
        }
    }
    assert!(furthest < -2.0, "never swung past the target ({furthest})");
    assert!(
        beats >= 1,
        "the swing's animation never took the pendulum's beat"
    );
    // The rope settles towards the target's length.
    let rope = (target - rig.hero.position).length();
    assert!(rope < 9.0, "{rope}");

    // Let go: the let-go (44), flying on, then landing.
    rig.tick(&idle());
    assert_eq!(rig.hero.state.game_number(), 44);
    assert!(rig.hero.hypershot.hook.is_some_and(|hook| hook.back));
    rig.until(240, &idle(), |hero| hero.ground.is_some());
    rig.until(60, &idle(), |hero| hero.hypershot.hook.is_none());
}

#[test]
fn fired_at_a_pull_target_he_is_pulled_to_it_and_drops_beside_it() {
    let target = Vec3::new(0.0, 9.0, -14.0);
    let mut rig = Rig::new(
        &[floor()],
        vec![SwingTarget::new(target, SwingTargetKind::Pull)],
        Vec3::new(0.0, 6.0, 0.0),
    );
    // Falling, high above the floor, it comes out.
    rig.until(10, &idle(), |hero| hero.hypershot.out);
    rig.tick(&input(None, &[], &[Action::Fire]));
    assert_eq!(rig.hero.state.game_number(), 35);
    let hold = input(None, &[Action::Fire], &[]);
    rig.until(60, &hold, |hero| hero.state == HeroState::Pulled);
    assert_eq!(rig.hero.state.game_number(), 36);
    let start = (target - rig.hero.position).length();
    rig.until(120, &hold, |hero| hero.state != HeroState::Pulled);
    let end = (target - rig.hero.position).length();
    assert!(end < start && end < 5.0, "pulled from {start} u to {end} u");
    assert!(rig.hero.hypershot.target.is_none());
}

// --- The shock at Dynamo platforms ------------------------------------------------------

/// The hero on the floor facing −z, a Dynamo platform's middle `ahead` u in front of him
/// and 2 u up.
fn dynamo(ahead: f32) -> Rig {
    Rig::new(
        &[floor()],
        vec![SwingTarget::new(
            Vec3::new(0.0, 2.0, -ahead),
            SwingTargetKind::Dynamo,
        )],
        Vec3::ZERO,
    )
}

#[test]
fn a_fire_press_shocks_a_dynamo_platform_four_ticks_later_and_recovers() {
    // "The Hypershot", "The shock": the press brings it out and fires; the gadget strikes
    // 4 ticks later, holds his animation 4 ticks on the ground, and is ready 9 after.
    let mut rig = dynamo(20.0);
    assert_eq!(rig.hero.hypershot.dynamo_in_sight.map(|(i, _)| i), Some(0));
    assert!(!rig.hero.hypershot.out);
    rig.tick(&input(None, &[], &[Action::Fire]));
    assert!(rig.hero.hypershot.out);
    assert!(rig.hero.hypershot.shock.is_some());
    // He doesn't leave the ground or change state for it.
    assert_eq!(rig.hero.state, HeroState::Idle);
    let mut struck = None;
    let mut still = 0;
    for tick in 1..40 {
        rig.tick(&idle());
        if rig.hero.hypershot.shocked.is_some() {
            assert!(struck.is_none(), "struck twice");
            struck = Some(tick);
        }
        if rig.hero.hypershot.holds_still() {
            still += 1;
        }
        if rig.hero.hypershot.shock.is_none() {
            assert_eq!(tick, 4 + 4 + 9);
            break;
        }
    }
    assert_eq!(struck, Some(4));
    assert_eq!(still, 4);
    assert!(rig.hero.hypershot.shock.is_none());
}

#[test]
fn a_dynamo_platform_out_of_range_or_up_already_isnt_shocked() {
    let rig = dynamo(33.0);
    assert!(rig.hero.hypershot.dynamo_in_sight.is_none());
    let mut rig = dynamo(10.0);
    let mut targets = vec![SwingTarget::new(
        Vec3::new(0.0, 2.0, -10.0),
        SwingTargetKind::Dynamo,
    )];
    targets[0].ready = false;
    rig.world = ParryWorld::new(&[floor()]).with_swing_targets(targets);
    rig.tick(&input(None, &[], &[Action::Fire]));
    assert!(rig.hero.hypershot.dynamo_in_sight.is_none());
    assert!(rig.hero.hypershot.shock.is_none());
}

#[test]
fn a_wall_between_hides_a_dynamo_platform() {
    let wall = block(Vec3::new(0.0, 2.0, -5.0), Vec3::new(5.0, 2.0, 0.25));
    let rig = Rig::new(
        &[floor(), wall],
        vec![SwingTarget::new(
            Vec3::new(0.0, 2.0, -10.0),
            SwingTargetKind::Dynamo,
        )],
        Vec3::ZERO,
    );
    assert!(rig.hero.hypershot.dynamo_in_sight.is_none());
}
