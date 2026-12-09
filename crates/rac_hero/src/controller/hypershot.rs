//! The Hypershot, UYA's swingshot (`hero-controller.md`, "The Hypershot"). It comes out on
//! its own while a target is in sight and he is high above the ground, in place of
//! whatever was in his hand, and the fire button hooks the target in sight: a swing target
//! swings him on its rope (UYA's state 43) until the button is let go (44, a fall of its
//! own); a pull target pulls him to it (35 while the hook flies, then 36). The hook's
//! flight and the rope's wave are kept here for the rig to draw.
//!
//! [simplified]: the body's lean along the rope and the targets' own headings (pvar +0x34,
//! 0 on every placed target) are left out; the Hypershot's hit on enemies, the hang on a
//! rope (37) and state 143 aren't read.

use bevy::{math::ops, prelude::*};
use rac_input::{Action, PlayerInput};
use std::f32::consts::PI;

use super::{
    HeroMotion, HeroState, TICK, approach, facing, flat, flat_length, game_spring, turn, wrap,
    yaw_of,
};
use crate::{
    collision::{CollisionWorld, SwingTarget, SwingTargetKind},
    profile::{HeroProfile, HypershotProfile},
    stick::Stick,
};

/// Ticks a fire press over a drop brings it out for (`hero_tick`, 0x4DE5B8), the height
/// and speed he must have then, and how far ahead and down the floor is looked for: 20
/// ticks of his motion ahead, from 1 u above to 1.5 u below.
const OVER_DROP_TICKS: u32 = 20;
const OVER_DROP_ABOVE: f32 = 0.7;
const OVER_DROP_SPEED: f32 = 5.0;
const OVER_DROP_LOOK: (f32, f32) = (1.0, 1.5);

/// The Hypershot's state on a hero.
#[derive(Debug, Clone, PartialEq)]
pub struct Hypershot {
    /// In his hand (UYA's held item 0x0B), in place of the wrench or a gun.
    pub out: bool,
    /// Ticks it has been out.
    pub out_ticks: u32,
    /// Wanted out (0x1A71C7): from when a target comes in reach until he changes state on
    /// the ground.
    wanted: bool,
    /// The state last tick, to see it change.
    seen_state: HeroState,
    /// The best swing and pull targets in sight, by their place in the world's
    /// [`CollisionWorld::swing_targets`], and their scores (lower is better).
    pub swing_in_sight: Option<(usize, f32)>,
    pub pull_in_sight: Option<(usize, f32)>,
    /// The target being hooked, swung from or pulled to.
    pub target: Option<usize>,
    /// The hook, while it is off the Hypershot.
    pub hook: Option<Hook>,
    /// The hook has taken hold of the swing's target (0x1A563C).
    pub hooked: bool,
    /// The swing's rope, its spring's rate and the length it settles to (0x1A5644,
    /// 0x1A5648, 0x1A5640).
    rope: f32,
    rope_rate: f32,
    rope_length: f32,
    /// The swing's heading (0x1A564C).
    heading: f32,
    /// The first swing hasn't passed its bottom (0x1A565E), and the rate of its push
    /// (0x1A5654).
    first_swing: bool,
    first_rate: f32,
    /// The pull's speed (0x1A5600) and whether it brakes (0x1A71A8).
    pull_speed: f32,
    braking: bool,
    /// Ticks left until the pull reaches its target (0x1A560C).
    pub ticks_left: f32,
    /// Ticks before another swing or pull can start (0x1A4DE6).
    again: u32,
    /// A fall's own gravity and released-stick brake, u/s², as the pull's and the
    /// swing's ends set them (0x1A55E0, 0x1A55E4).
    pub fall: Option<(f32, f32)>,
    /// The swing's animation.
    pub beat: SwingBeat,
    /// The nearest Dynamo platform in sight (`FUN_004fc0a0`), and how far off it is.
    pub dynamo_in_sight: Option<(usize, f32)>,
    /// The shock at a Dynamo platform under way (the gadget's states 0x15–0x17).
    pub shock: Option<Shock>,
    /// The Dynamo platform the shock struck this tick, which it powers.
    pub shocked: Option<usize>,
}

/// The Hypershot's shock at a Dynamo platform: aimed as he fires, it strikes a few ticks
/// later (`damage_queue` with flags 0x10000, from the gadget's class 0xD0), holding his
/// animation still a moment, then the gadget recovers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shock {
    /// The platform, by its place in the world's targets, and its middle as he fired.
    pub target: usize,
    pub at: Vec3,
    pub stage: ShockStage,
    /// Ticks left of the stage.
    pub ticks: u32,
}

/// How far a [`Shock`] has got, by the gadget's states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShockStage {
    /// Fired, not yet struck (0x15).
    Aimed,
    /// Struck: its arcs reach the platform while his animation holds still (0x16).
    Struck,
    /// Recovering before it can fire again (0x17).
    Recovering,
}

impl Hypershot {
    /// Whether the shock holds his animation still this tick (the game's
    /// `hero_anim_rate` 0 from the strike).
    pub fn holds_still(&self) -> bool {
        self.shock
            .is_some_and(|shock| shock.stage == ShockStage::Struck)
    }
}

impl Default for Hypershot {
    fn default() -> Self {
        Self {
            out: false,
            out_ticks: 0,
            wanted: false,
            seen_state: HeroState::Idle,
            swing_in_sight: None,
            pull_in_sight: None,
            target: None,
            hook: None,
            hooked: false,
            rope: 0.0,
            rope_rate: 0.0,
            rope_length: 0.0,
            heading: 0.0,
            first_swing: false,
            first_rate: 0.0,
            pull_speed: 0.0,
            braking: false,
            ticks_left: 0.0,
            again: 0,
            fall: None,
            beat: SwingBeat::default(),
            dynamo_in_sight: None,
            shock: None,
            shocked: None,
        }
    }
}

/// The hook on its rope.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hook {
    pub at: Vec3,
    /// The rope's wave: its size, which dies away once the hook lands, and its phase.
    pub wave: f32,
    pub phase: f32,
    /// On its way back to the Hypershot.
    pub back: bool,
    /// Its speed to a swing target, u a tick.
    speed: f32,
    /// How far it has got: the gadget's states, a tick each but the flight and the wave.
    stage: HookStage,
}

/// The hook's way to its target, by the gadget's states (its update 0x2FE9C8 runs after
/// the hero's, the tick he fires included).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HookStage {
    /// Fired this tick: the gadget only sets out (its states 0 and 1).
    Fired,
    /// Flying to the target (2, and 9 to a swing target).
    Flying,
    /// Put on the target this tick (2 and 9 as it arrives; 3 the tick after, to a pull
    /// target).
    Landed,
    /// Its wave dying down until it holds (4, and 0xB to a swing target).
    Settling,
}

/// How the swing's animation goes (UYA's 47 then 48, timed by the pendulum).
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum SwingBeat {
    /// The swing's start, played by its own clock.
    #[default]
    Start,
    /// Half a swing, forward or back, `ticks` into its `over`, set as the swing passes its
    /// bottom.
    Half {
        forward: bool,
        ticks: u32,
        over: f32,
    },
}

impl SwingBeat {
    /// How far through the half swing it is, 0 to 1.
    pub fn progress(self) -> Option<(bool, f32)> {
        match self {
            SwingBeat::Start => None,
            SwingBeat::Half {
                forward,
                ticks,
                over,
            } => Some((forward, (ticks as f32 / over.max(1.0)).min(1.0))),
        }
    }
}

impl HeroState {
    /// The Hypershot's own states, which it moves him in.
    pub fn is_hypershot(self) -> bool {
        matches!(
            self,
            HeroState::HookOut | HeroState::Pulled | HeroState::Swing
        )
    }
}

/// Where the hook leaves from, by the profile's place for the Hypershot.
pub(super) fn hand(hero: &HeroMotion, shot: &HypershotProfile) -> Vec3 {
    let forward = facing(hero.yaw);
    hero.position
        + right_of(hero.yaw) * shot.hand_right
        + Vec3::Y * shot.hand_up
        + forward * shot.hand_forward
}

fn right_of(yaw: f32) -> Vec3 {
    Vec3::new(ops::cos(yaw), 0.0, -ops::sin(yaw))
}

/// Before his state's tick: the searches, bringing it out or putting it away, and the
/// fire button.
pub(super) fn before(
    hero: &mut HeroMotion,
    input: &PlayerInput,
    profile: &HeroProfile,
    world: &dyn CollisionWorld,
) {
    let shot = &profile.hypershot;
    let shot_state = hero.hypershot.target.is_some();
    hero.hypershot.again = hero.hypershot.again.saturating_sub(1);
    // A state change on the ground puts it away (0x4FC5BC).
    if hero.state != hero.hypershot.seen_state && hero.ground.is_some() {
        hero.hypershot.wanted = false;
    }
    hero.hypershot.seen_state = hero.state;
    if !matches!(hero.state, HeroState::Fall | HeroState::LetGo) {
        hero.hypershot.fall = None;
    }
    if !hero.abilities.hypershot {
        hero.hypershot.wanted = false;
        hero.hypershot.out = false;
        hero.hypershot.swing_in_sight = None;
        hero.hypershot.pull_in_sight = None;
        hero.hypershot.dynamo_in_sight = None;
        hero.hypershot.shock = None;
        return;
    }

    let targets = world.swing_targets();
    let letting_go = hero.state == HeroState::LetGo;
    hero.hypershot.swing_in_sight = find(
        hero,
        targets,
        SwingTargetKind::Swing,
        letting_go,
        shot,
        world,
    );
    hero.hypershot.pull_in_sight = find(
        hero,
        targets,
        SwingTargetKind::Pull,
        letting_go,
        shot,
        world,
    );
    hero.hypershot.dynamo_in_sight = find_dynamo(hero, targets, shot, world);
    let in_sight =
        hero.hypershot.swing_in_sight.is_some() || hero.hypershot.pull_in_sight.is_some();
    let high = hero.ground.is_none() && hero.height_above_ground > shot.out_above;
    if in_sight && (high || over_drop(hero, world)) && can_hold(hero.state) {
        hero.hypershot.wanted = true;
    }
    // A fire press brings it out for a Dynamo platform in sight (the game only does so
    // on levels 5 and 17, and on 17 only near its platforms by the pull target).
    if hero.hypershot.dynamo_in_sight.is_some()
        && hero.fire_press.within(shot.shock_out_ticks)
        && can_hold(hero.state)
    {
        hero.hypershot.wanted = true;
    }
    let busy = shot_state || hero.hypershot.shock.is_some();
    let out = (hero.hypershot.wanted || busy) && !hero.state.is_attacking();
    if out && !hero.hypershot.out {
        hero.hypershot.out_ticks = 0;
    }
    hero.hypershot.out = out;
    if out {
        hero.hypershot.out_ticks = hero.hypershot.out_ticks.saturating_add(1);
        try_fire(hero, input, profile, world);
    }
}

/// Whether it can be in his hand in `state`: not while swimming or hanging, nor hit.
fn can_hold(state: HeroState) -> bool {
    !(state.is_swimming()
        || state.is_on_ledge()
        || state.is_grinding()
        || matches!(
            state,
            HeroState::ZipLine | HeroState::Hit | HeroState::Dead | HeroState::FallOut
        ))
}

/// A fire press in the air, fast, with no floor ahead (`hero_tick`, 0x4DE5B8).
fn over_drop(hero: &HeroMotion, world: &dyn CollisionWorld) -> bool {
    if hero.fire_press.ticks >= OVER_DROP_TICKS
        || hero.height_above_ground <= OVER_DROP_ABOVE
        || flat_length(hero.velocity) <= OVER_DROP_SPEED
    {
        return false;
    }
    let ahead = hero.position
        + flat(hero.velocity) * flat_length(hero.velocity) * TICK * OVER_DROP_TICKS as f32;
    let (above, below) = OVER_DROP_LOOK;
    let from = ahead + Vec3::Y * above;
    world
        .cast_ray(from, Vec3::NEG_Y * (above + below))
        .is_none()
}

/// The best target of `kind` in sight (`FUN_004fb8c8`, `FUN_004fbb58`): the lowest of
/// distance × (1 + the turn to face it), within range, the turn and the rise, and in
/// sight from just above his feet.
fn find(
    hero: &HeroMotion,
    targets: &[SwingTarget],
    kind: SwingTargetKind,
    letting_go: bool,
    shot: &HypershotProfile,
    world: &dyn CollisionWorld,
) -> Option<(usize, f32)> {
    let feet = hero.position;
    let (range, turn_most, rise_most) = match kind {
        SwingTargetKind::Swing => (
            shot.swing_range,
            if letting_go {
                shot.swing_turn_letting_go_degrees
            } else {
                shot.swing_turn_degrees
            },
            Some(shot.swing_rise_degrees),
        ),
        SwingTargetKind::Pull => (shot.pull_range, shot.pull_turn_degrees, None),
        // Dynamo platforms are `find_dynamo`'s.
        SwingTargetKind::Dynamo => return None,
    };
    let eye = feet + Vec3::Y * shot.sight_up;
    let mut best: Option<(usize, f32)> = None;
    for (index, target) in targets.iter().enumerate() {
        if target.kind != kind {
            continue;
        }
        let to = target.position - feet;
        let distance = to.length();
        let range = target.range.unwrap_or(range);
        if distance > range {
            continue;
        }
        match kind {
            SwingTargetKind::Swing if -to.y > shot.swing_above_most => continue,
            SwingTargetKind::Pull if flat_length(to) < shot.pull_across_least => continue,
            _ => {}
        }
        let turn = wrap(yaw_of(to) - hero.yaw).abs();
        if turn > turn_most.to_radians() {
            continue;
        }
        if let Some(rise_most) = rise_most {
            let rise = ops::atan2(to.y, flat_length(to)).abs();
            if rise > rise_most.to_radians() {
                continue;
            }
        }
        let score = distance * (1.0 + turn);
        if best.is_some_and(|(_, best)| best <= score) {
            continue;
        }
        if world.cast_ray(eye, target.position - eye).is_some() {
            continue;
        }
        best = Some((index, score));
    }
    best
}

/// The nearest ready Dynamo platform within range (`FUN_004fc0a0`), in sight from just
/// above his feet (the game's line runs from the camera, and it must be drawn).
fn find_dynamo(
    hero: &HeroMotion,
    targets: &[SwingTarget],
    shot: &HypershotProfile,
    world: &dyn CollisionWorld,
) -> Option<(usize, f32)> {
    let eye = hero.position + Vec3::Y * shot.sight_up;
    let mut best: Option<(usize, f32)> = None;
    for (index, target) in targets.iter().enumerate() {
        if target.kind != SwingTargetKind::Dynamo || !target.ready {
            continue;
        }
        let distance = target.position.distance(hero.position);
        if distance > target.range.unwrap_or(shot.shock_range)
            || best.is_some_and(|(_, best)| best <= distance)
        {
            continue;
        }
        if world.cast_ray(eye, target.position - eye).is_some() {
            continue;
        }
        best = Some((index, distance));
    }
    best
}

/// The fire button with it in hand (`hero_attack_start`, 0x501FC0): the better of the
/// targets in sight, a swing target starting the swing and a pull target the hook; with
/// neither (or too soon after a swing), the shock at a Dynamo platform.
fn try_fire(
    hero: &mut HeroMotion,
    input: &PlayerInput,
    profile: &HeroProfile,
    world: &dyn CollisionWorld,
) {
    let shot = &profile.hypershot;
    let can_fire = matches!(
        hero.state,
        HeroState::Idle
            | HeroState::Look
            | HeroState::Walk
            | HeroState::Skid
            | HeroState::Crouch
            | HeroState::Fall
            | HeroState::Jump(_)
            | HeroState::DoubleJump
            | HeroState::Landed(_)
            | HeroState::Glide
            | HeroState::LetGo
    );
    let pressed = hero.fire_press.within(shot.fire_window)
        || (input.held(Action::Fire) && hero.hypershot.out_ticks >= shot.fire_held_ticks);
    if !can_fire || !pressed {
        return;
    }
    let ready = hero.hypershot.again == 0;
    let mut swing = hero.hypershot.swing_in_sight;
    let mut pull = hero.hypershot.pull_in_sight;
    if let (Some((_, swing_score)), Some((_, pull_score))) = (swing, pull) {
        if swing_score < pull_score {
            pull = None;
        } else {
            swing = None;
        }
    }
    let targets = world.swing_targets();
    if let Some((index, _)) = swing.filter(|_| ready) {
        start_swing(hero, index, &targets[index], shot);
    } else if let Some((index, _)) = pull.filter(|_| ready) {
        start_hook(hero, index, shot);
    } else if let Some((index, _)) = hero.hypershot.dynamo_in_sight
        && hero.hypershot.shock.is_none()
    {
        // The gadget takes it up the tick he fires, so it counts down from that tick.
        hero.hypershot.shock = Some(Shock {
            target: index,
            at: targets[index].position,
            stage: ShockStage::Aimed,
            ticks: shot.shock_delay_ticks + 1,
        });
    } else {
        return;
    }
    hero.fire_press.used = true;
}

/// Fires the hook at a pull target (state 35): he turns to face it while it flies.
fn start_hook(hero: &mut HeroMotion, index: usize, shot: &HypershotProfile) {
    let from = hand(hero, shot);
    let state = &mut hero.hypershot;
    state.target = Some(index);
    state.hooked = false;
    state.hook = Some(Hook {
        at: from,
        wave: shot.wave,
        phase: 0.0,
        back: false,
        speed: 0.0,
        stage: HookStage::Fired,
    });
    hero.yaw_rate = 0.0;
    hero.set_state(HeroState::HookOut);
}

/// Starts the swing from a swing target (state 43, `hero_change_state` 0x4FD864): his
/// motion stops, the rope is as long as he is far from it, and the swing heads his way to
/// it.
fn start_swing(hero: &mut HeroMotion, index: usize, target: &SwingTarget, shot: &HypershotProfile) {
    let from = hand(hero, shot);
    let quick = hero.hypershot.out_ticks < shot.quick_out_ticks;
    let ticks = if quick {
        shot.swing_hook_quick_ticks
    } else {
        shot.swing_hook_ticks
    };
    let to = target.position - hero.position;
    let state = &mut hero.hypershot;
    state.target = Some(index);
    state.hooked = false;
    state.again = shot.again_ticks;
    state.rope = to.length();
    state.rope_rate = 0.0;
    state.rope_length = target.rope;
    state.heading = yaw_of(to);
    state.first_swing = true;
    state.first_rate = 0.0;
    state.beat = SwingBeat::Start;
    state.hook = Some(Hook {
        at: from,
        wave: shot.wave,
        phase: 0.0,
        back: false,
        speed: from.distance(target.position) / ticks.max(1.0),
        stage: HookStage::Fired,
    });
    hero.speed = 0.0;
    hero.set_state(HeroState::Swing);
}

/// One tick of the hook (35), the pull (36) or the swing (43).
pub(super) fn state_tick(
    hero: &mut HeroMotion,
    input: &PlayerInput,
    stick: &Stick,
    wish: Vec3,
    profile: &HeroProfile,
    world: &dyn CollisionWorld,
) {
    let Some(target) = hero
        .hypershot
        .target
        .and_then(|index| world.swing_targets().get(index))
        .copied()
    else {
        // The target went: he falls.
        end(hero, None);
        hero.set_state(HeroState::Fall);
        return;
    };
    match hero.state {
        HeroState::HookOut => hook_tick(hero, input, &target, profile, world),
        HeroState::Pulled => pull_tick(hero, input, &target, profile),
        HeroState::Swing => swing_tick(hero, input, stick, wish, &target, profile),
        _ => {}
    }
}

/// The hook flying to a pull target (state 35 and the gadget's states 2–5): he slows to a
/// stop facing it, or falls; once it holds, he is pulled if the fire button is still held.
fn hook_tick(
    hero: &mut HeroMotion,
    input: &PlayerInput,
    target: &SwingTarget,
    profile: &HeroProfile,
    world: &dyn CollisionWorld,
) {
    let shot = &profile.hypershot;
    turn(
        hero,
        yaw_of(target.position - hero.position),
        shot.pull_turn,
    );
    let flat_speed = approach(flat_length(hero.velocity), 0.0, shot.hook_slow * TICK);
    let mut velocity = flat(hero.velocity) * flat_speed;
    velocity.y = if hero.ground.is_some() {
        0.0
    } else {
        hero.velocity.y - shot.hook_gravity * TICK
    };
    hero.velocity = velocity;

    let eye = hero.position + Vec3::Y * shot.sight_up;
    if world.cast_ray(eye, target.position - eye).is_some() {
        end(hero, None);
        stand_or_fall(hero, shot.pull_stand_below + 0.2);
        return;
    }
    // It flies at its speed plus what a platform carries him, but only its own speed
    // high in the air.
    let carried = if hero.height_above_ground > shot.out_above {
        0.0
    } else {
        hero.carry.length()
    };
    let step = shot.hook_speed * TICK + carried;
    let Some(hook) = hero.hypershot.hook.as_mut() else {
        return;
    };
    match hook.stage {
        HookStage::Fired => {
            hook.stage = HookStage::Flying;
            return;
        }
        HookStage::Flying => {
            let to = target.position - hook.at;
            if to.length() > step {
                hook.at += to.normalize_or_zero() * step;
            } else {
                hook.at = target.position;
                hook.stage = HookStage::Landed;
                hero.hypershot.hooked = true;
            }
            return;
        }
        HookStage::Landed => {
            hook.stage = HookStage::Settling;
            return;
        }
        HookStage::Settling => {}
    }
    hook.wave *= shot.pull_wave_keep;
    hook.phase += shot.wave_turn;
    if hook.wave >= shot.wave_held {
        return;
    }
    if hero.position.distance(target.position) <= shot.too_close || !input.held(Action::Fire) {
        end(hero, None);
        stand_or_fall(hero, shot.pull_stand_below + 0.2);
        return;
    }
    let state = &mut hero.hypershot;
    state.pull_speed = 0.0;
    state.braking = false;
    state.ticks_left = 60.0;
    hero.set_state(HeroState::Pulled);
}

/// Idle on the ground, or a fall above `above`.
fn stand_or_fall(hero: &mut HeroMotion, above: f32) {
    if hero.ground.is_some() || hero.height_above_ground < above {
        hero.set_state(HeroState::Idle);
    } else {
        hero.take_off_height = hero.position.y;
        hero.double_jumped = true;
        hero.set_state(HeroState::Fall);
    }
}

/// The pull (state 36): up to speed, then braking so he stops short of the target, until
/// the fire button is let go or he has slowed; then a fall of its own.
fn pull_tick(
    hero: &mut HeroMotion,
    input: &PlayerInput,
    target: &SwingTarget,
    profile: &HeroProfile,
) {
    let shot = &profile.hypershot;
    let to = target.position - hero.position;
    let distance = to.length();
    // Timed by how far he moved last tick (0x1A4D50, the move's, dip and all).
    let moved = hero.velocity.length() * TICK;
    let state = &mut hero.hypershot;
    state.ticks_left = if state.pull_speed > 0.0 && moved > 0.0 {
        distance / moved
    } else {
        60.0
    };
    if state.braking {
        state.pull_speed = approach(state.pull_speed, 0.0, shot.pull_brake * TICK);
    } else {
        state.pull_speed = approach(state.pull_speed, shot.pull_speed, shot.pull_accel * TICK);
        turn(hero, yaw_of(to), shot.pull_turn);
    }
    // Brake once braking would stop him short: s t − a t² reaches the distance left. The
    // time left is then the later root (0x443080's first answer for a < 0), which keeps
    // the dip off until 30 ticks before it.
    let state = &mut hero.hypershot;
    let left = distance - shot.pull_short;
    let a = shot.pull_plan_brake;
    let s = state.pull_speed;
    let discriminant = s * s - 4.0 * a * left;
    if discriminant > 0.0 && a > 0.0 {
        let root = (s + discriminant.sqrt()) / (2.0 * a);
        if root > 0.0 {
            state.braking = true;
            state.ticks_left = root / TICK;
        }
    }
    let left_of = -right_of(hero.yaw) * shot.pull_from_left;
    let mut velocity =
        (target.position - (hero.position + left_of)).normalize_or_zero() * state.pull_speed;
    if state.ticks_left < shot.pull_dip_ticks {
        velocity.y -= (shot.pull_dip_ticks - state.ticks_left) * shot.pull_dip;
    }
    hero.velocity = velocity;

    if !input.held(Action::Fire) || (state.braking && state.pull_speed < shot.pull_done_below) {
        // The tick's pull is kept, at most `pull_keep` across, its rise and all
        // (hero_transitions ends it after the state's update).
        let across = flat_length(velocity).min(shot.pull_keep);
        hero.velocity = flat(velocity) * across + Vec3::Y * velocity.y;
        end(hero, Some((shot.pull_fall_gravity, shot.pull_fall_brake)));
        stand_or_fall(hero, shot.pull_stand_below);
    }
}

/// The swing (state 43, `hero_update_state` 0x4F4500): a pendulum on the target's rope,
/// pumped by the stick, until the fire button is let go.
fn swing_tick(
    hero: &mut HeroMotion,
    input: &PlayerInput,
    stick: &Stick,
    wish: Vec3,
    target: &SwingTarget,
    profile: &HeroProfile,
) {
    let shot = &profile.hypershot;
    let rose = hero.velocity.y;
    let heading = hero.hypershot.heading;
    turn(hero, heading, shot.swing_turn);
    let below = hero.position.y < target.position.y;
    let mut velocity = hero.velocity;
    let state = &mut hero.hypershot;
    if state.hooked {
        if below && hero.ticks > shot.pump_after_ticks && stick.magnitude > shot.pump_stick {
            let push = (stick.magnitude * shot.pump).min(shot.pump_most);
            velocity += wish.normalize_or_zero() * push * TICK;
        }
        let across = flat_length(target.position - hero.position);
        // The game's gravity acts on his whole motion last tick (0x1A4CF0), the rope's
        // pull in included; counting the pull in here put the trace's turns 14 frames
        // late, so it acts on his velocity alone.
        if across < shot.gravity_across * state.rope_length
            || hero.height_above_ground > shot.gravity_above
        {
            velocity.y -= shot.gravity * TICK;
            if state.first_swing && velocity.y > 0.0 {
                velocity.y -= shot.first_rise_gravity * TICK;
            }
        }
        velocity -= velocity * shot.drag;
    }
    let speed = velocity.length();
    if speed > target.top_speed {
        let eased = approach(speed, target.top_speed, shot.top_speed_ease * TICK);
        velocity = velocity.normalize_or_zero() * eased;
    }
    // The rope holds his hand on its sphere round the target, the motion what takes it
    // there; as it shortens it pulls him in.
    let hand = hero.position + right_of(hero.yaw) * shot.rope_hand_right;
    let next = hand + velocity * TICK;
    let out = (next - target.position).normalize_or(Vec3::NEG_Y) * state.rope;
    velocity = (target.position + out - hand) / TICK;
    let before = state.rope;
    state.rope = game_spring(
        state.rope,
        state.rope_length,
        shot.rope,
        shot.rope_cap,
        &mut state.rope_rate,
    );
    if state.rope < before {
        hero.position -= out.normalize_or_zero() * (before - state.rope);
    }
    // The first swing is pushed along its heading to its speed.
    if state.first_swing && below {
        let ground_speed = flat_length(velocity);
        if ground_speed < shot.first_speed {
            let _ = game_spring(
                ground_speed,
                shot.first_speed,
                shot.first_spring,
                0.0,
                &mut state.first_rate,
            );
            velocity += facing(state.heading) * state.first_rate;
        }
    }
    // Each pass through the bottom times the next half swing's animation.
    if state.hooked && hero.ground.is_none() {
        match &mut state.beat {
            SwingBeat::Half { ticks, .. } => *ticks += 1,
            SwingBeat::Start => {}
        }
        if rose < 0.0 && velocity.y > 0.0 {
            state.first_swing = false;
            let over = PI * (state.rope_length / shot.beat_gravity).sqrt() / TICK;
            state.beat = SwingBeat::Half {
                forward: velocity.dot(facing(hero.yaw)) > 0.0,
                ticks: 0,
                over,
            };
        }
    }
    hero.velocity = velocity;

    if !input.held(Action::Fire) && hero.ticks >= shot.hold_ticks {
        end(hero, Some((shot.let_go_gravity, shot.let_go_brake)));
        hero.take_off_height = hero.position.y;
        hero.double_jumped = true;
        hero.fell_far = false;
        hero.set_state(HeroState::LetGo);
    }
}

/// The hook flies to a swing target (the gadget's states 9–11) and takes hold once its
/// wave dies down; any hook off the Hypershot outside its states flies back.
pub(super) fn after(hero: &mut HeroMotion, profile: &HeroProfile, world: &dyn CollisionWorld) {
    let shot = &profile.hypershot;
    step_shock(hero, shot);
    let from = hand(hero, shot);
    let carried = hero.carry.length();
    let swinging = hero.state == HeroState::Swing;
    let target = hero
        .hypershot
        .target
        .and_then(|index| world.swing_targets().get(index))
        .copied();
    let state = &mut hero.hypershot;
    let Some(hook) = state.hook.as_mut() else {
        return;
    };
    if hook.back {
        // Back from a pull target it gains what a platform carries him (the gadget's
        // state 7); from a swing target it doesn't (0xE).
        let to = from - hook.at;
        let step = shot.hook_back_speed * TICK + if hook.speed > 0.0 { 0.0 } else { carried };
        if to.length() <= step {
            state.hook = None;
        } else {
            hook.at += to.normalize_or_zero() * step;
        }
        return;
    }
    if !swinging {
        return;
    }
    let Some(target) = target else {
        return;
    };
    match hook.stage {
        HookStage::Fired => {
            hook.stage = HookStage::Flying;
            return;
        }
        HookStage::Flying => {
            let to = target.position - hook.at;
            if to.length() > hook.speed {
                hook.at += to.normalize_or_zero() * hook.speed;
            } else {
                // Put on the target, its wave dying from the next tick.
                hook.at = target.position;
                hook.stage = HookStage::Settling;
            }
            return;
        }
        HookStage::Landed | HookStage::Settling => {}
    }
    hook.at = target.position;
    hook.phase += shot.wave_turn;
    hook.wave *= shot.swing_wave_keep;
    if hook.wave < shot.wave_held {
        state.hooked = true;
    }
}

/// The shock's stages, as the gadget's update counts them after the hero's.
fn step_shock(hero: &mut HeroMotion, shot: &HypershotProfile) {
    let in_air = hero.ground.is_none();
    let state = &mut hero.hypershot;
    state.shocked = None;
    let Some(shock) = state.shock.as_mut() else {
        return;
    };
    shock.ticks = shock.ticks.saturating_sub(1);
    if shock.ticks > 0 {
        return;
    }
    match shock.stage {
        ShockStage::Aimed => {
            state.shocked = Some(shock.target);
            shock.stage = ShockStage::Struck;
            shock.ticks = if in_air {
                shot.shock_hold_air_ticks
            } else {
                shot.shock_hold_ticks
            };
        }
        ShockStage::Struck => {
            shock.stage = ShockStage::Recovering;
            shock.ticks = shot.shock_recover_ticks;
        }
        ShockStage::Recovering => state.shock = None,
    }
}

/// Lets go of the target: the hook flies back, and any fall after has `fall`'s numbers.
fn end(hero: &mut HeroMotion, fall: Option<(f32, f32)>) {
    let state = &mut hero.hypershot;
    state.target = None;
    state.hooked = false;
    state.braking = false;
    state.beat = SwingBeat::Start;
    state.fall = fall;
    if let Some(hook) = state.hook.as_mut() {
        hook.back = true;
    }
}
