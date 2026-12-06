//! A hero's guns, one tick at a time (`weapons.md`, "Switching and firing", "The hero's
//! side of firing" and "Each gun").
//!
//! [`step`] is a plain function of the hero's [`Arsenal`], the [`Armory`], this tick's
//! input and what the guns can see. It brings guns out and puts them away, works the
//! quick-select ring ([`super::ring`]), fires the one in hand by its [`FireMode`], moves
//! the shots in flight, and says what they hit and what the hero's moves should know
//! ([`GunHand`]).

use bevy::math::ops;
use bevy::prelude::*;
use rac_hero::{CameraSetting, CollisionWorld, GunHand, HeroMotion, HeroState, Zoom, controller};
use rac_input::{Action, PlayerInput};
use rac_sim::SimRng;
use std::f32::consts::TAU;

use super::{
    Affliction, GunEventKind, Lancing, Sustain,
    aim::{GunTarget, assist_target, assist_targets, bend, first_target, view_point},
    arsenal::{Arsenal, Hand, Sights},
    def::{
        AimAssist, Armory, Cone, FireMode, Hitscan, Homing, Lance, Lobbed, Mods, Projectile, Scope,
        Stream, Timing, WeaponDef, WeaponId,
    },
    grab, hand, refractor,
    ring::RingInput,
    seekers,
    shots::{self, Shot, ShotKind, TICK},
    thrown,
};

/// One hit a gun did this tick, before the damage queue keeps each target's strongest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub target: Entity,
    pub weapon: WeaponId,
    pub damage: f32,
    /// The push the target is handed: a direction scaled by the gun's push strength.
    pub push: Vec3,
    /// The shock and acid mods' checks follow the hit.
    pub shock: bool,
    pub acid: bool,
}

/// What a tick of a hero's guns did.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Outcome {
    pub hits: Vec<Hit>,
    /// Each event, with the name of the kind of shot that did it (`None`: the gun).
    pub events: Vec<(WeaponId, GunEventKind, Option<&'static str>)>,
    /// What his moves should know this tick.
    pub hand: GunHand,
    /// The gun he would lock on with has its lock-on mod.
    pub lock_on: bool,
    /// What the guns did to targets beyond their damage.
    pub afflictions: Vec<Afflict>,
    /// The Shield Charger raised a shield of these points round him.
    pub shield: Option<f32>,
    /// Health the guns gave him back (the Holo Shield's, from V2).
    pub heal: u32,
    /// XP for things other than kills: a shield's taking a hit.
    pub xp: Vec<(WeaponId, u32)>,
}

/// A gun afflicted a target ([`Affliction`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Afflict {
    pub target: Entity,
    pub weapon: WeaponId,
    pub affliction: Affliction,
}

impl Outcome {
    pub(crate) fn event(&mut self, weapon: WeaponId, kind: GunEventKind) {
        self.events.push((weapon, kind, None));
    }

    /// An event of `shot`'s, by its kind as it is now.
    pub(crate) fn shot_event(&mut self, shot: &Shot, kind: GunEventKind) {
        self.events
            .push((shot.weapon, kind, Some(shot.kind.name())));
    }
}

/// What the hero's camera shows, for the guns that shoot where it looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub setting: CameraSetting,
    /// The camera's field of view unzoomed, radians.
    pub fov: f32,
    pub eye: Vec3,
    /// A unit vector.
    pub direction: Vec3,
}

/// What a hero's guns see this tick.
pub struct GunInput<'a> {
    pub input: &'a PlayerInput,
    pub hero: &'a HeroMotion,
    /// The lock-on target and its middle.
    pub lock: Option<(Entity, Vec3)>,
    pub view: Option<View>,
    pub world: &'a dyn CollisionWorld,
    /// In a fixed order, as every peer builds it.
    pub targets: &'a [GunTarget],
    /// He has less health than he can have.
    pub hurt: bool,
    /// A menu holds his input: the vendor's.
    pub menu: bool,
    /// A button prompt shows him (the vendor's), which takes quick select's button, as
    /// UYA's ring opens only with no prompt up (0x503B68 tests 0x2D1630).
    pub prompted: bool,
}

/// The gun in hand's own state, started afresh each time a gun comes out.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Trigger {
    pub(super) cooldown: u32,
    /// The [`Cone`] tick to test next, while a shot's rows are going out.
    pub(super) cone: Option<usize>,
    /// Ticks to the next shot while the button is held ([`Timing::Repeat`]).
    pub(super) repeat: u32,
    /// Ticks the fire button has been held.
    pub(super) held: u32,
    /// This hold has fired its shot (the Shock Blaster's charging levels).
    pub(super) fired: bool,
    /// The Shock Blaster's shot on its way: ticks to its hit, and its damage scale.
    pub(super) pending: Option<(u32, f32)>,
    /// The Shock Cannon's charged lance, as of this tick.
    pub(super) lancing: Option<Lancing>,
    pub(super) after_hit: u32,
    /// Ticks in the look, which some guns wait out.
    pub(super) look: u32,
    /// The Lava Gun's stream strength, its spring's rate, and ticks to its next round.
    pub(super) strength: f32,
    pub(super) strength_rate: f32,
    pub(super) ammo_ticks: u32,
    pub(super) barrel: usize,
    /// The Annihilator's target, the best candidate, how long that has been best, and how
    /// long another than the target has been.
    pub(super) picked: Option<Entity>,
    pub(super) candidate: Option<Entity>,
    pub(super) candidate_ticks: u32,
    pub(super) other_ticks: u32,
    /// Ticks until what a press started leaves the hand: the Plasma Coil's ball once its
    /// coil has spun up, a glove's throw.
    pub(super) launch: Option<u32>,
    /// The targets the Spitting Hydra has marked, and those the RY3NO marks this tick.
    pub(super) marked: Vec<Entity>,
    /// The Qwack-O-Ray's target, the ticks it has been on it, and its duck meter.
    pub(super) beam: Option<(Entity, u32, f32)>,
    /// The Suck Cannon fires what it holds rather than sucking.
    pub(super) expelling: bool,
    /// A round has gone since the last click of an empty gun, so holding the button on
    /// clicks once more.
    pub(super) dry: bool,
    /// The Refractor's state, once it has had a tick in his hand.
    pub(super) refractor: Option<super::refractor::RefractorState>,
}

/// The states a gun fires in: all but those that set UYA's no-firing flag (0x1A71CD,
/// `weapons.md`, "When a gun may fire"), which `hero_change_state` sets for the ledge
/// states, the hand's update while swimming and the fall out of the level's update; the
/// attacks and death put the gun away. DL's charge and its bounce aren't read.
fn can_fire_in(state: HeroState) -> bool {
    !matches!(
        state,
        HeroState::LedgeGrab
            | HeroState::LedgeHang
            | HeroState::LedgeShimmy(_)
            | HeroState::SurfaceSwim
            | HeroState::SurfaceIdle
            | HeroState::UnderwaterSwim
            | HeroState::UnderwaterIdle
            | HeroState::UnderwaterFast
            | HeroState::FallOut
            | HeroState::Combo(_)
            | HeroState::JumpAttack
            | HeroState::Throw
            | HeroState::GrindAttack(_)
            | HeroState::Dead
            | HeroState::Charge
            | HeroState::Bounce
    )
}

/// One tick of a hero's guns.
pub fn step(
    arsenal: &mut Arsenal,
    armory: &Armory,
    gun_input: &GunInput,
    rng: &mut SimRng,
) -> Outcome {
    let mut out = Outcome::default();
    let hero = gun_input.hero;
    // The Plasma Whip's attacks keep it in his hand. The Hypershot in his hand, out by
    // itself near a target or swinging from one, puts the gun away too, and the fire
    // button fires it instead (`hero-controller.md`, "The Hypershot").
    let busy = (hero.state.is_attacking() && !hero.whip_attack())
        || hero.state == HeroState::Dead
        || hero.hypershot.out
        || hero.state.is_hypershot();
    // The whip's attacks his moves started since last tick, each taking a round.
    let whip_attacks = hero.whip_attacks.wrapping_sub(arsenal.whip_seen);
    arsenal.whip_seen = hero.whip_attacks;
    // The ring reads the pad as it is, unless the vendor's menu holds it. Once either
    // holds the hero's input, his guns see none.
    let still = PlayerInput::default();
    let mut unprompted = *gun_input.input;
    unprompted.held.remove(Action::QuickSelect);
    unprompted.pressed.remove(Action::QuickSelect);
    let pad = if gun_input.menu {
        &still
    } else if gun_input.prompted {
        &unprompted
    } else {
        gun_input.input
    };
    quick_select(arsenal, armory, pad, busy);
    let blocked = gun_input.menu || arsenal.quick.blocks_input();
    let gun_input = &GunInput {
        input: if blocked { &still } else { gun_input.input },
        ..*gun_input
    };
    let input = gun_input.input;

    // A wrench attack puts the gun away: the controller clears his hand as it starts one.
    if (busy || (arsenal.shown_out && !hero.gun.out)) && arsenal.hand != Hand::Wrench {
        arsenal.put_away();
    }
    match &mut arsenal.hand {
        Hand::Drawing { weapon, ticks_left } => {
            *ticks_left = ticks_left.saturating_sub(1);
            if *ticks_left == 0 {
                arsenal.hand = Hand::Gun {
                    weapon: *weapon,
                    ticks: 0,
                };
            }
        }
        Hand::Gun { ticks, .. } => *ticks = ticks.saturating_add(1),
        Hand::Wrench => {}
    }

    buttons(arsenal, armory, input, busy);

    arsenal.trigger.look = if hero.state == HeroState::Look {
        arsenal.trigger.look.saturating_add(1)
    } else {
        0
    };
    // A held gun fires until its button is let go (`hero_gun_update` stops it then, and
    // its animation's end doesn't); any other's firing animation runs out.
    let held_on = input.held(Action::Fire)
        && arsenal
            .hand
            .gun()
            .and_then(|weapon| armory.get(weapon))
            .is_some_and(|def| def.held);
    if !held_on {
        arsenal.fire_ticks = arsenal.fire_ticks.saturating_sub(1);
    }
    let mut ready_now = false;
    let mut landing = None;
    arsenal.sustain = None;
    if let Hand::Gun { weapon, ticks } = arsenal.hand
        && let Some(def) = armory.get(weapon)
    {
        // Setting another animation ends the firing one, unless the gun is held; a glove's
        // throw ends it as it starts (0x500F98).
        if (hero.ticks == 0 && !def.held) || hero.state == HeroState::GloveThrow {
            arsenal.fire_ticks = 0;
        }
        let ready = ticks >= def.ready_ticks
            && can_fire_in(hero.state)
            && (hero.state != HeroState::Look || arsenal.trigger.look >= def.look_wait_ticks);
        let gun = Gun::new(arsenal, armory, weapon, def, ready, gun_input);
        ready_now = ready && arsenal.gun(weapon).is_some_and(|owned| owned.ammo > 0);
        landing = thrown::landing(&gun, gun_input);
        let muzzle = gun.muzzle;
        let before = out.events.len();
        match &def.fire {
            FireMode::Hitscan(fire) => {
                hitscan(arsenal, armory, &gun, fire, gun_input, rng, &mut out)
            }
            FireMode::Cone(fire) => cone(arsenal, armory, &gun, fire, gun_input, &mut out),
            FireMode::Refractor(fire) => {
                refractor::refractor(arsenal, &gun, fire, gun_input, rng, &mut out);
            }
            FireMode::Projectile(fire) => {
                projectile(arsenal, armory, &gun, fire, gun_input, rng, &mut out);
            }
            FireMode::Lobbed(fire) => lobbed(arsenal, armory, &gun, fire, gun_input, &mut out),
            FireMode::Stream(fire) => stream(arsenal, armory, &gun, fire, gun_input, &mut out),
            FireMode::Homing(fire) => homing(arsenal, armory, &gun, fire, gun_input, &mut out),
            FireMode::Coil(fire) => seekers::coil(arsenal, armory, &gun, fire, gun_input, &mut out),
            FireMode::Cluster(fire) => {
                thrown::cluster(arsenal, armory, &gun, fire, gun_input, &mut out);
            }
            FireMode::Infect(fire) => {
                thrown::infect(arsenal, armory, &gun, fire, gun_input, rng, &mut out);
            }
            FireMode::Disc(fire) => seekers::disc(arsenal, armory, &gun, fire, gun_input, &mut out),
            FireMode::Volley(fire) => {
                seekers::volley(arsenal, armory, &gun, fire, gun_input, rng, &mut out);
            }
            FireMode::Hydra(fire) => {
                seekers::hydra(arsenal, armory, &gun, fire, gun_input, rng, &mut out);
            }
            FireMode::Rift(fire) => {
                grab::rift(arsenal, armory, &gun, fire, gun_input, rng, &mut out)
            }
            FireMode::Suck(fire) => {
                grab::suck(arsenal, armory, &gun, fire, gun_input, rng, &mut out)
            }
            FireMode::Beam(fire) => grab::beam(arsenal, armory, &gun, fire, gun_input, &mut out),
            FireMode::Turret(fire) => {
                thrown::turret(arsenal, armory, &gun, fire, gun_input, &mut out);
            }
            FireMode::Barrier(fire) => {
                thrown::barrier(arsenal, armory, &gun, fire, gun_input, &mut out);
            }
            FireMode::Agents(fire) => {
                thrown::agents(arsenal, armory, &gun, fire, gun_input, &mut out);
            }
            FireMode::Shield(fire) => {
                hand::shield(arsenal, armory, &gun, fire, gun_input, &mut out)
            }
            FireMode::Whip(fire) => {
                hand::whip(
                    arsenal,
                    armory,
                    &gun,
                    fire,
                    gun_input,
                    whip_attacks,
                    &mut out,
                );
            }
        }
        // A held gun stops firing when the button is let go, and so does the RY3NO.
        if (def.held || def.let_go_stops) && !input.held(Action::Fire) {
            arsenal.fire_ticks = 0;
        }
        // Each shot, and each of a stream's rounds, starts the firing animation again.
        let fired = out.events[before..]
            .iter()
            .any(|(_, kind, _)| matches!(kind, GunEventKind::Fired { .. }));
        if fired {
            arsenal.shots_fired = arsenal.shots_fired.wrapping_add(1);
            arsenal.trigger.dry = true;
        }
        // An empty gun clicks when the button is pressed, and once when it is held on past
        // the last round (each gun's `no ammo` sound; `effects.md`, "Sounds").
        let empty = arsenal.gun(weapon).is_none_or(|owned| owned.ammo == 0);
        // The Refractor fires nothing by the button.
        let clicks = !matches!(def.fire, FireMode::Refractor(_));
        if ready && empty && clicks && input.held(Action::Fire) && !fired {
            if input.pressed(Action::Fire) || arsenal.trigger.dry {
                out.event(weapon, GunEventKind::Empty { at: muzzle });
            }
            arsenal.trigger.dry = false;
        }
    }

    shots::step(
        &mut arsenal.shots,
        &mut arsenal.shot_serial,
        &mut arsenal.agent_book,
        armory,
        gun_input,
        rng,
        &mut out,
    );
    hand::shield_tick(arsenal, armory, gun_input, rng, &mut out);
    out.xp.append(&mut arsenal.pending_xp);

    let in_hand = arsenal.hand.gun().and_then(|weapon| armory.get(weapon));
    let firing = in_hand.is_some() && arsenal.fire_ticks > 0;
    arsenal.firing_ticks = if firing { arsenal.firing_ticks + 1 } else { 0 };
    let level = arsenal
        .hand
        .gun()
        .and_then(|weapon| arsenal.gun(weapon))
        .map_or(0, |gun| gun.level);
    let assisted = in_hand.and_then(|def| head_target(def, level, firing, gun_input, armory));
    let target = assisted.map(|(_, at)| at);
    let scope = in_hand.and_then(|def| def.sight.scope.as_ref());
    let (zoom, scope_on) =
        look_through_scope(arsenal, scope.map(|scope| (scope, level)), gun_input);
    arsenal.sights = Sights {
        target: match in_hand.map(|def| &def.fire) {
            _ if gun_input.lock.is_some() => None,
            Some(FireMode::Homing(_)) => arsenal.trigger.picked,
            Some(FireMode::Beam(_)) => arsenal.trigger.beam.map(|(entity, ..)| entity),
            _ => assisted.map(|(entity, _)| entity),
        },
        marks: match in_hand.map(|def| &def.fire) {
            Some(FireMode::Hydra(_) | FireMode::Volley(_)) => arsenal.trigger.marked.clone(),
            _ => Vec::new(),
        },
        ready: ready_now,
        scope_on,
        landing,
    };
    out.hand = GunHand {
        out: in_hand.is_some(),
        firing,
        firing_ticks: arsenal.firing_ticks.saturating_sub(1),
        firing_held: firing && in_hand.is_some_and(|def| def.held),
        steady: in_hand.is_some_and(|def| def.steady),
        item: in_hand.map(|def| def.item),
        level,
        pose: in_hand.map(|def| def.pose).unwrap_or_default(),
        shots: arsenal.shots_fired,
        sustaining: in_hand.is_some() && arsenal.sustain.is_some(),
        selecting: blocked,
        whip: in_hand.and_then(|def| hand::whip_hand(arsenal, armory, def, level)),
        target,
        zoom,
    };
    arsenal.shown_out = out.hand.out;
    out.lock_on = arsenal
        .hand
        .gun()
        .or(arsenal.equipped)
        .is_some_and(|weapon| arsenal.mods(weapon, armory).lock_on);
    out
}

/// The scope of the gun in his hand (the Flux Rifle's, 0x3444B0), in the look once its
/// view is ready: the zoom moves a step a tick while a zoom button is held (R1 in and R2
/// out, the pad's pressures at +0x134 and +0x13C, in the third-person setting; the left
/// stick's y in the others), and the camera is asked to spring to it. Returns that ask, and
/// whether the eye's ray meets a live enemy before anything else (the game tests it on 4
/// frames of 8; here every tick [simplified]). As the look ends the camera is asked back
/// out once, and the next look starts a share of the way in.
fn look_through_scope(
    arsenal: &mut Arsenal,
    scope: Option<(&Scope, u8)>,
    gun_input: &GunInput,
) -> (Option<Zoom>, bool) {
    let hero = gun_input.hero;
    let looking = hero.state == HeroState::Look && hero.look_ready;
    let (Some((scope, level)), Some(view), true) = (scope, gun_input.view, looking) else {
        arsenal.zoom = None;
        let back = arsenal.scoped.take().zip(gun_input.view);
        let zoom = back.map(|(spring, view)| Zoom {
            fov: view.fov,
            spring,
        });
        return (zoom, false);
    };
    let widest = view.fov;
    let narrowest = scope
        .narrowest
        .at(level)
        .map_or(widest, |degrees| degrees.to_radians());
    let mut fov = arsenal
        .zoom
        .unwrap_or(widest + (narrowest - widest) * scope.start_share);
    let input = gun_input.input;
    let way = if view.setting == CameraSetting::ThirdPerson {
        if input.held(Action::Crouch) {
            1
        } else if input.held(Action::Strafe) {
            -1
        } else {
            0
        }
    } else {
        input.move_stick[1].signum()
    };
    if way > 0 && fov > narrowest {
        fov -= scope.zoom_step;
        arsenal.sustain = Some(Sustain::ZoomingIn);
    } else if way < 0 && fov < widest {
        fov += scope.zoom_step;
        arsenal.sustain = Some(Sustain::ZoomingOut);
    }
    fov = fov.clamp(narrowest, widest);
    arsenal.zoom = Some(fov);
    arsenal.scoped = Some(scope.zoom_out);

    let line = view.direction * scope.reach;
    let wall = gun_input
        .world
        .cast_ray(view.eye, line)
        .map_or(1.0, |hit| hit.fraction);
    let first = first_target(gun_input.targets, view.eye, view.eye + line, |_| true);
    let on = first.is_some_and(|(index, along)| {
        let target = &gun_input.targets[index];
        along < wall && target.alive && target.enemy
    });
    let zoom = Zoom {
        fov,
        spring: scope.zoom_in,
    };
    (Some(zoom), on)
}

/// The point the gun in hand aims at this tick, for his head and upper body to turn to
/// (`gun_target_now`; `weapons.md`, "The head and upper body turn to the gun's
/// target"): none while he is locked on, whom he faces anyway, or in the lock-strafe
/// camera, where guns aim with the view; else the enemy its own assist picks from the
/// muzzle along his facing. UYA's guns set it as they aim, each in its own update
/// (the Shock Blaster and Lava Gun too, which the kit's give no assist): here every gun
/// with an assist names its pick each tick [simplified].
fn head_target(
    def: &WeaponDef,
    level: u8,
    firing: bool,
    gun_input: &GunInput,
    armory: &Armory,
) -> Option<(Entity, Vec3)> {
    let assist = def.fire.assist(level)?;
    let hero = gun_input.hero;
    let strafing = gun_input
        .view
        .is_some_and(|view| view.setting == CameraSetting::LockStrafe);
    if gun_input.lock.is_some() || strafing {
        return None;
    }
    let muzzle = def.muzzle_at(armory, level, hero, firing);
    let picked = assist_targets(
        gun_input.targets,
        muzzle,
        hero.facing(),
        &assist,
        gun_input.world,
        |target| target.enemy,
        1,
    );
    picked.first().map(|&index| {
        let target = &gun_input.targets[index];
        (target.entity, target.centre)
    })
}

/// The quick-select button (`weapons.md`, "The quick-select ring"): pressed, it opens the
/// ring; let go soon after, it switches guns, but not while he attacks; held, the ring
/// picks a gun, and letting go chooses it there, which comes out unless he is `busy`.
fn quick_select(arsenal: &mut Arsenal, armory: &Armory, input: &PlayerInput, busy: bool) {
    let rules = &armory.rules;
    arsenal.quick_tapped = arsenal.quick_tapped.saturating_sub(1);
    if input.pressed(Action::QuickSelect) {
        arsenal.quick_held = Some(0);
        if !busy && arsenal.quick.open.is_none() && !arsenal.quick.is_empty() {
            let delay = if arsenal.quick_tapped > 0 {
                rules.ring.input_delay_after_tap_ticks
            } else {
                rules.ring.input_delay_ticks
            };
            arsenal.quick.open(delay, &rules.ring);
        }
    } else if input.held(Action::QuickSelect) {
        if let Some(ticks) = &mut arsenal.quick_held {
            *ticks = ticks.saturating_add(1);
        }
    } else if let Some(ticks) = arsenal.quick_held.take()
        && ticks < rules.quick_switch_ticks
        && !busy
    {
        // A tap that switches no gun makes the ring opened soon after hold his input
        // later (`quick_switch_recent`).
        arsenal.quick_tapped = rules.quick_switch_ticks;
        if arsenal.quick_switch(armory) {
            arsenal.quick_tapped = 0;
        }
    }
    let ring = RingInput {
        held: arsenal.quick_held,
        move_stick: input.move_stick,
        ring_two: input.held(Action::Crouch),
        left: input.pressed(Action::PrevWeapon),
        right: input.pressed(Action::NextWeapon),
    };
    if let Some(weapon) = arsenal.quick.update(&ring, &rules.ring) {
        arsenal.pick(weapon, busy, armory);
    }
}

/// The buttons that bring a gun out and change it. While he is `busy` (attacking or dead)
/// they do nothing, and while the ring is open the weapon buttons work it instead.
fn buttons(arsenal: &mut Arsenal, armory: &Armory, input: &PlayerInput, busy: bool) {
    // The fire button, and lock-on with the gun's lock-on mod, bring the gun out.
    if !busy
        && arsenal.hand == Hand::Wrench
        && let Some(equipped) = arsenal.equipped
    {
        let lock = input.pressed(Action::LockOn) && arsenal.mods(equipped, armory).lock_on;
        if input.pressed(Action::Fire) || lock {
            arsenal.draw(equipped, armory);
        }
    }
    if arsenal.quick.open.is_none() && !busy {
        if input.pressed(Action::NextWeapon) {
            arsenal.cycle(true, armory);
        } else if input.pressed(Action::PrevWeapon) {
            arsenal.cycle(false, armory);
        }
    }
}

/// The gun in hand this tick, and where it points.
pub(super) struct Gun<'a> {
    pub(super) weapon: WeaponId,
    pub(super) def: &'a WeaponDef,
    pub(super) level: u8,
    pub(super) damage: f32,
    pub(super) splash: f32,
    pub(super) mods: Mods,
    pub(super) muzzle: Vec3,
    /// His facing, which is the fire direction (`hero_fire_dir`).
    pub(super) facing: Vec3,
    /// It may fire this tick: out long enough, in a state that fires, past any wait.
    pub(super) ready: bool,
    /// The lock-on target's middle, while it lives.
    pub(super) lock: Option<(Entity, Vec3)>,
    /// Where the view centres, while guns shoot there.
    pub(super) view_point: Option<Vec3>,
}

impl<'a> Gun<'a> {
    fn new(
        arsenal: &Arsenal,
        armory: &Armory,
        weapon: WeaponId,
        def: &'a WeaponDef,
        ready: bool,
        gun_input: &GunInput,
    ) -> Self {
        let hero = gun_input.hero;
        let level = arsenal.gun(weapon).map_or(0, |gun| gun.level);
        let stats = def.level(level);
        let muzzle = def.muzzle_at(armory, level, hero, arsenal.fire_ticks > 0);
        let lock = gun_input.lock.filter(|(entity, _)| {
            gun_input
                .targets
                .iter()
                .any(|target| target.entity == *entity && target.alive)
        });
        // The lock-strafe and first-person cameras, and the look, aim where the view
        // centres (`weapons.md`, "How guns aim with it").
        let view_point = gun_input
            .view
            .filter(|view| {
                view.setting != CameraSetting::ThirdPerson || hero.state == HeroState::Look
            })
            .map(|view| {
                view_point(
                    gun_input.world,
                    gun_input.targets,
                    view.eye,
                    view.direction,
                    armory.rules.view_range,
                )
            });
        Self {
            weapon,
            def,
            level,
            damage: stats.damage,
            splash: stats.splash,
            mods: arsenal.mods(weapon, armory),
            muzzle,
            facing: hero.facing(),
            ready,
            lock,
            view_point,
        }
    }

    /// The fire direction bent towards where the view centres (`aim_bend_to_point`), or
    /// the facing.
    pub(super) fn view_aim(&self, from: Vec3, armory: &Armory) -> Vec3 {
        let Some(point) = self.view_point else {
            return self.facing;
        };
        bend_to_point(self.facing, from, point, armory.rules.bend_degrees, armory)
    }

    /// Straight at the lock-on target (`aim_at_target`), else where the view centres.
    fn aim(&self, from: Vec3, armory: &Armory) -> Vec3 {
        match self.lock {
            Some((_, at)) => (at - from).normalize_or(self.facing),
            None => self.view_aim(from, armory),
        }
    }

    /// What a gun that aims for itself shoots at from `from` (`weapons.md`, "Gun aim
    /// assist"): the lock-on target while it lives; with the lock-strafe camera, where the
    /// view centres; otherwise the enemy its assist picks, else where the view centres.
    pub(super) fn seek(
        &self,
        from: Vec3,
        assist: &AimAssist,
        gun_input: &GunInput,
        armory: &Armory,
    ) -> (Option<Entity>, Vec3) {
        if let Some((entity, at)) = self.lock {
            return (Some(entity), (at - from).normalize_or(self.facing));
        }
        let strafing = gun_input
            .view
            .is_some_and(|view| view.setting == CameraSetting::LockStrafe);
        let picked = (!strafing)
            .then(|| {
                assist_targets(
                    gun_input.targets,
                    from,
                    self.facing,
                    assist,
                    gun_input.world,
                    |target| target.enemy,
                    1,
                )
            })
            .and_then(|picked| picked.first().copied());
        match picked {
            Some(index) => {
                let target = &gun_input.targets[index];
                (
                    Some(target.entity),
                    (target.centre - from).normalize_or(self.facing),
                )
            }
            None => (None, self.view_aim(from, armory)),
        }
    }

    pub(super) fn shot(&self, serial: u32, position: Vec3, velocity: Vec3, kind: ShotKind) -> Shot {
        Shot {
            serial,
            weapon: self.weapon,
            level: self.level,
            position,
            velocity,
            ticks: 0,
            damage: self.damage,
            splash: self.splash,
            mods: self.mods,
            kind,
        }
    }

    pub(super) fn hit(&self, target: Entity, damage: f32, push: Vec3) -> Hit {
        Hit {
            target,
            weapon: self.weapon,
            damage,
            push,
            shock: self.mods.shock,
            acid: self.mods.acid,
        }
    }
}

/// `aim_bend_to_point` (0x4C7010): from `from` straight at `point` if that is within
/// `degrees` of the fire direction `along` (a tenth of that when the point is nearer than
/// the rules' `bend_near`), else `along` bent that far towards it.
fn bend_to_point(along: Vec3, from: Vec3, point: Vec3, degrees: f32, armory: &Armory) -> Vec3 {
    let wanted = (point - from).normalize_or(along);
    let mut most = degrees.to_radians();
    if point.distance(from) < armory.rules.bend_near {
        most *= 0.1;
    }
    bend(along, wanted, most)
}

/// Takes a round and starts the firing animation; false if it is out of ammo.
pub(super) fn take_shot(
    arsenal: &mut Arsenal,
    armory: &Armory,
    gun: &Gun,
    out: &mut Outcome,
) -> bool {
    if !arsenal.use_ammo(gun.weapon, 1, armory) {
        return false;
    }
    fire_anim(arsenal, gun, false, out);
    true
}

/// Starts the firing animation (`hero_fire_anim`, 0x4E6A08) without a round; `charged` for
/// a charged shot.
pub(super) fn fire_anim(arsenal: &mut Arsenal, gun: &Gun, charged: bool, out: &mut Outcome) {
    arsenal.fire_ticks = gun.def.fire_ticks;
    out.event(
        gun.weapon,
        GunEventKind::Fired {
            at: gun.muzzle,
            direction: gun.facing,
            charged,
        },
    );
}

/// A held gun out of ammo stops firing at once (`hero_fire_stop`).
pub(super) fn run_dry(arsenal: &mut Arsenal) {
    arsenal.fire_ticks = 0;
}

/// Every target touching a ball of `radius` round `at`.
pub(super) fn ball(
    targets: &[GunTarget],
    at: Vec3,
    radius: f32,
) -> impl Iterator<Item = &GunTarget> {
    targets
        .iter()
        .filter(move |target| target.centre.distance(at) <= radius + target.radius)
}

/// The Shock Blaster (0x36A790): a shot while the button is held, or from its charging
/// level one shot a press and a charged one on letting go; each hits a few ticks later
/// with a ball at the gun and a spray of rays. The Shock Cannon's charged shot is a lance
/// instead, from the tick it is let go.
fn hitscan(
    arsenal: &mut Arsenal,
    armory: &Armory,
    gun: &Gun,
    fire: &Hitscan,
    gun_input: &GunInput,
    rng: &mut SimRng,
    out: &mut Outcome,
) {
    let held = gun_input.input.held(Action::Fire);
    let trigger = &mut arsenal.trigger;
    trigger.cooldown = trigger.cooldown.saturating_sub(1);
    trigger.after_hit = trigger.after_hit.saturating_sub(1);
    let charge = fire.charge.filter(|charge| gun.level >= charge.from_level);
    let lance = fire.lance.filter(|lance| gun.level >= lance.from_level);

    if let Some(lancing) = trigger.lancing.take()
        && let Some(lance) = &lance
        && lancing.tick + 1 < lance.ticks
    {
        lance_tick(
            arsenal,
            armory,
            gun,
            lance,
            lancing.tick + 1,
            gun_input,
            rng,
            out,
        );
    }
    let trigger = &mut arsenal.trigger;

    if let Some((left, scale)) = trigger.pending {
        if left <= 1 {
            trigger.pending = None;
            trigger.after_hit = fire.after_hit_ticks;
            if charge.is_none() {
                trigger.cooldown = Timing::Rate(fire.rate).ticks();
            }
            hitscan_hit(gun, fire, scale, armory, gun_input, rng, out);
        } else {
            trigger.pending = Some((left - 1, scale));
        }
    }

    let free = gun.ready && trigger.pending.is_none() && trigger.after_hit == 0;
    if charge.is_some() && held && gun.ready {
        arsenal.sustain = Some(Sustain::Charging);
    }
    let trigger = &mut arsenal.trigger;
    let mut shoot = None;
    let mut lance_now = None;
    match charge {
        None => {
            if held && free && trigger.cooldown == 0 {
                shoot = Some(1.0);
            }
        }
        Some(charge) => {
            // The hold counts from when the gun can fire, so one held as it comes out
            // still fires.
            if held && gun.ready {
                trigger.held = trigger.held.saturating_add(1);
                if !trigger.fired && trigger.held <= charge.try_ticks && free {
                    trigger.fired = true;
                    shoot = Some(1.0);
                }
            } else if !held {
                if trigger.held > charge.ticks && free {
                    match lance {
                        Some(lance) => lance_now = Some(lance),
                        None => shoot = Some(charge.damage_scale),
                    }
                }
                trigger.held = 0;
                trigger.fired = false;
            }
        }
    }
    // Standing, the whole-body firing animation a shot starts already plays, and that
    // delays its hit too, as does moving.
    let hero = gun_input.hero;
    let standing = matches!(hero.state, HeroState::Idle | HeroState::Look);
    let moving = hero.velocity.length_squared() > 1e-6;
    let delay = if standing || moving {
        fire.busy_hit_ticks
    } else {
        fire.hit_ticks
    };
    if let Some(lance) = lance_now {
        if !arsenal.use_ammo(gun.weapon, 1, armory) {
            return;
        }
        for _ in 1..lance.rounds {
            arsenal.use_ammo(gun.weapon, 1, armory);
        }
        fire_anim(arsenal, gun, true, out);
        // It waits out an uncharged shot's hit and the time after it before the next.
        arsenal.trigger.after_hit = delay + fire.after_hit_ticks;
        lance_tick(arsenal, armory, gun, &lance, 0, gun_input, rng, out);
        return;
    }
    let Some(scale) = shoot else {
        return;
    };
    if !take_shot(arsenal, armory, gun, out) {
        return;
    }
    arsenal.trigger.pending = Some((delay, scale));
}

/// The Shock Cannon's charged lance `tick` ticks after it was let go: its balls along the
/// aim hit what they touch, each target once.
#[allow(clippy::too_many_arguments)]
fn lance_tick(
    arsenal: &mut Arsenal,
    armory: &Armory,
    gun: &Gun,
    lance: &Lance,
    tick: u32,
    gun_input: &GunInput,
    rng: &mut SimRng,
    out: &mut Outcome,
) {
    let way = gun.aim(gun.muzzle, armory);
    arsenal.trigger.lancing = Some(Lancing {
        from: gun.muzzle,
        way,
        tick,
    });
    let damage = gun.damage * lance.damage_scale;
    let mut struck = Vec::new();
    for ball_at in 1..=lance.balls {
        let at = gun.muzzle + way * (ball_at as f32 * lance.spacing);
        for target in ball(gun_input.targets, at, lance.radius) {
            if !target.alive || struck.contains(&target.entity) {
                continue;
            }
            struck.push(target.entity);
            // Pushed a little any way (0x440B30).
            let up = rng.range_f32(-1.0, 1.0);
            let round = rng.unit_f32() * TAU;
            let across = (1.0 - up * up).max(0.0).sqrt();
            let push = Vec3::new(across * ops::cos(round), up, across * ops::sin(round))
                * rng.range_f32(lance.push.0, lance.push.1);
            out.hits.push(Hit {
                shock: false,
                ..gun.hit(target.entity, damage, push)
            });
        }
    }
}

/// The Shock Blaster's hit: the ball at the gun, then the rays.
fn hitscan_hit(
    gun: &Gun,
    fire: &Hitscan,
    scale: f32,
    armory: &Armory,
    gun_input: &GunInput,
    rng: &mut SimRng,
    out: &mut Outcome,
) {
    let damage = gun.damage * scale;
    let aim = gun.aim(gun.muzzle, armory);
    for target in ball(gun_input.targets, gun.muzzle, fire.ball_radius) {
        out.hits
            .push(gun.hit(target.entity, damage, aim * fire.ball_push));
    }
    let mut rays = Vec::new();
    // Rays within the spread of the aim, turned any way round it.
    let side = aim.any_orthonormal_vector();
    for _ in 0..fire.random_rays.at(gun.level).unwrap_or(0) {
        let off = rng.unit_f32() * fire.spread_degrees.to_radians();
        let roll = rng.unit_f32() * TAU;
        let axis = Quat::from_axis_angle(aim, roll) * side;
        rays.push(Quat::from_axis_angle(axis, off) * aim);
    }
    // And a fan below it.
    let flat_right = Vec3::new(-aim.z, 0.0, aim.x).normalize_or(Vec3::X);
    let down = Quat::from_axis_angle(flat_right, -fire.down_degrees.to_radians()) * aim;
    for i in 0..fire.down_rays {
        let centre = (fire.down_rays as f32 - 1.0) / 2.0;
        let yaw = (i as f32 - centre) * fire.down_spread_degrees.to_radians();
        rays.push(Quat::from_rotation_y(yaw) * down);
    }
    for direction in rays {
        let line = direction * fire.ray_length;
        let solid = gun_input
            .world
            .cast_ray(gun.muzzle, line)
            .map_or(1.0, |hit| hit.fraction);
        let target = first_target(gun_input.targets, gun.muzzle, gun.muzzle + line, |_| true)
            .filter(|&(_, t)| t <= solid);
        let reach = match target {
            Some((index, t)) => {
                let struck = &gun_input.targets[index];
                let reached = t * fire.ray_length;
                let share = fire
                    .falloff
                    .iter()
                    .rev()
                    .find(|&&(from, _)| reached >= from)
                    .map_or(1.0, |&(_, share)| share);
                // As read, only the ball's hits get the shock mod's check.
                out.hits.push(Hit {
                    shock: false,
                    ..gun.hit(struck.entity, damage * share, direction * fire.push)
                });
                t
            }
            None => solid,
        };
        out.event(
            gun.weapon,
            GunEventKind::Ray {
                from: gun.muzzle,
                to: gun.muzzle + line * reach,
            },
        );
    }
}

/// DL's Magma Cannon: when it fires, the rows of lines of `fire.rows`, one entry a tick.
fn cone(
    arsenal: &mut Arsenal,
    armory: &Armory,
    gun: &Gun,
    fire: &Cone,
    gun_input: &GunInput,
    out: &mut Outcome,
) {
    let trigger = &mut arsenal.trigger;
    trigger.cooldown = trigger.cooldown.saturating_sub(1);
    let held = gun_input.input.held(Action::Fire);
    if held && gun.ready && trigger.cooldown == 0 && trigger.cone.is_none() {
        if !take_shot(arsenal, armory, gun, out) {
            run_dry(arsenal);
            return;
        }
        let trigger = &mut arsenal.trigger;
        trigger.cooldown = Timing::Rate(fire.rate).ticks();
        trigger.cone = Some(0);
        if let Some((entity, at)) = gun.lock
            && at.distance(gun.muzzle) <= fire.range
        {
            let aim = (at - gun.muzzle).normalize_or(gun.facing);
            out.hits.push(gun.hit(entity, gun.damage, aim * fire.push));
        }
    }
    let trigger = &mut arsenal.trigger;
    let Some(tick) = trigger.cone else {
        return;
    };
    trigger.cone = (tick + 1 < fire.rows.len()).then_some(tick + 1);
    let aim = gun.aim(gun.muzzle, armory);
    let flat_right = Vec3::new(-aim.z, 0.0, aim.x).normalize_or(Vec3::X);
    let step = fire.fan_degrees / fire.per_side.max(1) as f32;
    for row in fire.rows.get(tick).into_iter().flatten() {
        let raised = Quat::from_axis_angle(flat_right, row.up_degrees.to_radians()) * aim;
        let per_side = fire.per_side as i32;
        let lines = if row.middle {
            -per_side..per_side + 1
        } else {
            -per_side..per_side
        };
        for line in lines {
            let degrees = if row.middle {
                line as f32 * step
            } else {
                (line as f32 + 0.5) * step
            };
            let direction = Quat::from_rotation_y(degrees.to_radians()) * raised;
            cone_line(gun, fire, direction, gun_input, out);
        }
    }
}

/// One line of a [`Cone`]: what it reaches first takes a hit.
fn cone_line(gun: &Gun, fire: &Cone, direction: Vec3, gun_input: &GunInput, out: &mut Outcome) {
    let line = direction * fire.range;
    let solid = gun_input
        .world
        .cast_ray(gun.muzzle, line)
        .map_or(1.0, |hit| hit.fraction);
    let target = first_target(gun_input.targets, gun.muzzle, gun.muzzle + line, |_| true)
        .filter(|&(_, t)| t <= solid);
    let reach = match target {
        Some((index, t)) => {
            let struck = &gun_input.targets[index];
            out.hits
                .push(gun.hit(struck.entity, gun.damage, direction * fire.push));
            t
        }
        None => solid,
    };
    out.event(
        gun.weapon,
        GunEventKind::Ray {
            from: gun.muzzle,
            to: gun.muzzle + line * reach,
        },
    );
}

/// The N60 Storm (0x3A5928) and Flux Rifle (0x345350): a shot that flies, on the gun's
/// timing, from each barrel in turn.
fn projectile(
    arsenal: &mut Arsenal,
    armory: &Armory,
    gun: &Gun,
    fire: &Projectile,
    gun_input: &GunInput,
    rng: &mut SimRng,
    out: &mut Outcome,
) {
    let held = gun_input.input.held(Action::Fire);
    let trigger = &mut arsenal.trigger;
    trigger.cooldown = trigger.cooldown.saturating_sub(1);
    let due = match fire.timing {
        Timing::Repeat(_) if !held => {
            trigger.repeat = 0;
            false
        }
        Timing::Repeat(_) => {
            trigger.repeat = trigger.repeat.saturating_sub(1);
            trigger.repeat == 0
        }
        Timing::Rate(_) => held && trigger.cooldown == 0,
    };
    if !due || !gun.ready {
        return;
    }
    if !take_shot(arsenal, armory, gun, out) {
        run_dry(arsenal);
        return;
    }
    let hurricane = fire
        .hurricane
        .filter(|hurricane| gun.level >= hurricane.from_level);
    let trigger = &mut arsenal.trigger;
    match fire.timing {
        Timing::Repeat(ticks) => {
            trigger.repeat = hurricane.map_or(ticks, |hurricane| hurricane.repeat_ticks);
        }
        timing => trigger.cooldown = timing.ticks(),
    }
    let barrel = fire
        .barrels
        .get(trigger.barrel % fire.barrels.len().max(1))
        .copied()
        .unwrap_or_default();
    trigger.barrel = trigger.barrel.wrapping_add(1);
    let rotation = Quat::from_rotation_y(gun_input.hero.yaw);
    let from = gun.muzzle + rotation * Vec3::new(barrel[0], barrel[1], -barrel[2]);

    // The lock-on target wins; in the views that aim, the view's aim; otherwise the gun's
    // own assist, which the lock-strafe camera turns off.
    let assisted = || {
        let assist = fire.assist?;
        if gun_input
            .view
            .is_some_and(|view| view.setting == CameraSetting::LockStrafe)
        {
            return None;
        }
        let index = assist_target(
            gun_input.targets,
            from,
            gun.facing,
            &assist,
            gun_input.world,
        )?;
        Some(gun_input.targets[index].centre)
    };
    // Scoped (the look, once its view is ready), the view is first person, whose fire
    // direction is the camera's (0x50F410), and the shot bends from it to what the scope
    // centres on, before any lock-on target.
    let scoped = gun_input
        .view
        .filter(|_| gun_input.hero.state == HeroState::Look && gun_input.hero.look_ready);
    let direction = match (fire.scope, scoped) {
        (Some((reach, degrees)), Some(view)) => {
            let point = view_point(
                gun_input.world,
                gun_input.targets,
                view.eye,
                view.direction,
                reach,
            );
            bend_to_point(view.direction, from, point, degrees, armory)
        }
        _ => match (gun.lock, gun.view_point) {
            (Some((_, at)), _) => (at - from).normalize_or(gun.facing),
            (None, Some(_)) => gun.view_aim(from, armory),
            (None, None) => {
                assisted().map_or(gun.facing, |at| (at - from).normalize_or(gun.facing))
            }
        },
    };
    // And a beam goes from the eye along the view with the shot.
    if let (Some(beam), Some(view)) = (&fire.scope_beam, scoped) {
        out.event(
            gun.weapon,
            GunEventKind::Ray {
                from: view.eye,
                to: view.eye + view.direction * beam.shown,
            },
        );
        let serial = arsenal.next_serial();
        arsenal.shots.push(gun.shot(
            serial,
            view.eye,
            view.direction * (beam.step / TICK),
            ShotKind::Beam { hit: false },
        ));
    }

    if fire.muzzle_ball > 0.0 {
        for target in ball(gun_input.targets, gun.muzzle, fire.muzzle_ball) {
            out.hits
                .push(gun.hit(target.entity, gun.damage, direction * fire.push));
        }
    }
    let (low, high) = fire.speed;
    let speed = if high > low {
        rng.range_f32(low, high)
    } else {
        low
    };
    let bounces = fire.bounce_from.is_some_and(|from| gun.level >= from);
    let kind = match hurricane {
        Some(hurricane) => ShotKind::Bullet {
            lifetime: (hurricane.reach / (speed * TICK)) as u32 + hurricane.extra_ticks,
            bounces: hurricane.bounces,
            glanced: 0,
        },
        None => ShotKind::Bullet {
            lifetime: fire.lifetime.at(gun.level).unwrap_or(0),
            bounces: if bounces { u32::MAX } else { 0 },
            glanced: 0,
        },
    };
    let serial = arsenal.next_serial();
    arsenal
        .shots
        .push(gun.shot(serial, from, direction * speed, kind));
}

/// The Nitro Launcher (0x36E360): a charge lobbed at the target, or ahead, on an arc
/// solved for the aim's gravity.
fn lobbed(
    arsenal: &mut Arsenal,
    armory: &Armory,
    gun: &Gun,
    fire: &Lobbed,
    gun_input: &GunInput,
    out: &mut Outcome,
) {
    let trigger = &mut arsenal.trigger;
    trigger.cooldown = trigger.cooldown.saturating_sub(1);
    if !gun_input.input.held(Action::Fire) || trigger.cooldown > 0 || !gun.ready {
        return;
    }
    if !take_shot(arsenal, armory, gun, out) {
        return;
    }
    arsenal.trigger.cooldown = Timing::Rate(fire.rate).ticks();
    let hero = gun_input.hero;
    let target = gun
        .lock
        .filter(|(_, at)| at.distance(hero.position) <= fire.lock_range)
        .map(|(_, at)| at)
        .or_else(|| {
            let index = assist_target(
                gun_input.targets,
                gun.muzzle,
                gun.facing,
                &fire.assist,
                gun_input.world,
            )?;
            Some(gun_input.targets[index].centre)
        });
    let aim_point = target.unwrap_or_else(|| {
        let strafing = gun_input.input.held(Action::Strafe);
        let (way, reach) = gun_input
            .view
            .filter(|_| strafing)
            .map_or((gun.facing, fire.reach), |view| {
                lob_from_view(&view, hero.position.y, fire.reach, gun.facing)
            });
        gun.muzzle + way * reach
    });
    let left = Vec3::Y.cross(gun.facing).normalize_or_zero();
    let turn = fire
        .tilt
        .filter(|tilt| gun.level >= tilt.from_level)
        .map_or(Quat::IDENTITY, |tilt| {
            let degrees = if target.is_some() {
                -tilt.aimed_up_degrees
            } else {
                tilt.down_degrees
            };
            Quat::from_axis_angle(left, degrees.to_radians())
        });
    let velocity = lob(gun.muzzle, aim_point, gun.facing, turn, fire);
    let serial = arsenal.next_serial();
    arsenal.shots.push(gun.shot(
        serial,
        gun.muzzle,
        velocity,
        ShotKind::Charge { fuse: None },
    ));
}

/// With the strafe held and nothing to lob at (0x36EA80): the camera's way across the
/// ground and how far off it meets his ground, up to `reach`, eased towards `reach`.
fn lob_from_view(view: &View, ground: f32, reach: f32, facing: Vec3) -> (Vec3, f32) {
    let way = Vec3::new(view.direction.x, 0.0, view.direction.z).normalize_or(facing);
    let mut out = reach;
    if view.direction.y < 0.0 {
        let along = (ground - view.eye.y) / view.direction.y;
        let across = (view.direction * along).with_y(0.0).length();
        out = across.min(reach);
    }
    let left = 1.0 - out / reach;
    (way, reach * (1.0 - left * left))
}

/// The launch that carries a charge from `from` across the ground at the arc's speed and
/// up or down to `to`'s height under the aim's gravity (0x36EA80), turned by `turn` before
/// its speed is cut.
fn lob(from: Vec3, to: Vec3, facing: Vec3, turn: Quat, fire: &Lobbed) -> Vec3 {
    let across = Vec3::new(to.x - from.x, 0.0, to.z - from.z);
    let distance = across.length();
    let way = if distance > 1e-4 {
        across / distance
    } else {
        facing
    };
    // At least a tick's flight, so a point overhead doesn't divide by nothing.
    let seconds = (distance / fire.ground_speed).max(1.0 / 60.0);
    let rise = to.y - from.y;
    let up = (rise + 0.5 * fire.aim_gravity * seconds * seconds) / seconds;
    let mut launch = turn * (way * fire.ground_speed + Vec3::Y * up);
    if launch.length() > fire.max_launch {
        launch = launch.normalize() * fire.cut_launch;
    }
    launch
}

/// The Lava Gun (0x303F88): while the button is held the stream's strength springs up,
/// a round going every few ticks; while it is above 0, a point leaves the nozzle each
/// tick.
fn stream(
    arsenal: &mut Arsenal,
    armory: &Armory,
    gun: &Gun,
    fire: &Stream,
    gun_input: &GunInput,
    out: &mut Outcome,
) {
    let hero = gun_input.hero;
    let mut flowing = gun_input.input.held(Action::Fire) && gun.ready;
    if flowing {
        if arsenal.trigger.ammo_ticks == 0 {
            if arsenal.use_ammo(gun.weapon, 1, armory) {
                arsenal.trigger.ammo_ticks = fire.ammo_ticks;
                out.event(
                    gun.weapon,
                    GunEventKind::Fired {
                        at: gun.muzzle,
                        direction: gun.facing,
                        charged: false,
                    },
                );
            } else {
                flowing = false;
                run_dry(arsenal);
            }
        }
        arsenal.trigger.ammo_ticks = arsenal.trigger.ammo_ticks.saturating_sub(1);
    } else {
        arsenal.trigger.ammo_ticks = 0;
    }
    if flowing {
        arsenal.fire_ticks = gun.def.fire_ticks;
        arsenal.sustain = Some(Sustain::Flowing);
    }
    let trigger = &mut arsenal.trigger;
    let (target, spring) = if flowing {
        (fire.full, fire.rise)
    } else {
        (0.0, fire.fall)
    };
    trigger.strength = controller::game_spring(
        trigger.strength,
        target,
        spring,
        0.0,
        &mut trigger.strength_rate,
    );
    if trigger.strength <= 0.0 {
        return;
    }

    let mut direction = gun.aim(gun.muzzle, armory);
    // Along his facing it leaves along the barrel, which points up a little as he holds
    // the gun; at a lock-on target, or where the view centres, straight there.
    let tilt = |direction: Vec3, degrees: f32| {
        let right = Vec3::new(-direction.z, 0.0, direction.x).normalize_or(Vec3::X);
        Quat::from_axis_angle(right, degrees.to_radians()) * direction
    };
    if gun.lock.is_none() && gun.view_point.is_none() {
        direction = tilt(direction, fire.barrel_degrees);
    }
    direction.y += fire.raise;
    direction = direction.normalize_or(gun.facing);
    if hero.velocity.length_squared() > 1e-6 {
        direction = tilt(direction, -fire.moving_tilt_degrees);
    }
    let speed = trigger.strength * fire.speed_per_strength;
    let points = arsenal
        .shots
        .iter()
        .filter(|shot| shot.weapon == gun.weapon && shot.kind == ShotKind::Stream)
        .count();
    if points >= fire.points
        && let Some(oldest) = arsenal
            .shots
            .iter()
            .position(|shot| shot.weapon == gun.weapon && shot.kind == ShotKind::Stream)
    {
        arsenal.shots.remove(oldest);
    }
    let serial = arsenal.next_serial();
    arsenal
        .shots
        .push(gun.shot(serial, gun.muzzle, direction * speed, ShotKind::Stream));
    for target in ball(gun_input.targets, gun.muzzle, fire.nozzle_radius) {
        out.hits
            .push(gun.hit(target.entity, gun.damage, Vec3::ZERO));
    }
}

/// The Annihilator (0x36D5A0): it picks a target as the assist keeps finding it, and fires
/// a missile that turns after it.
fn homing(
    arsenal: &mut Arsenal,
    armory: &Armory,
    gun: &Gun,
    fire: &Homing,
    gun_input: &GunInput,
    out: &mut Outcome,
) {
    let hero = gun_input.hero;
    let aimed = hero.state == HeroState::Look
        || gun_input
            .view
            .is_some_and(|view| view.setting == CameraSetting::LockStrafe);
    let assist = if aimed {
        &fire.aimed_assist
    } else {
        &fire.assist
    };
    let from = hero.position + Vec3::Y * fire.assist_height;
    let best = assist_target(gun_input.targets, from, gun.facing, assist, gun_input.world)
        .map(|index| gun_input.targets[index].entity);
    pick(&mut arsenal.trigger, best, fire, gun_input.targets);

    let trigger = &mut arsenal.trigger;
    trigger.cooldown = trigger.cooldown.saturating_sub(1);
    if !gun_input.input.held(Action::Fire) || trigger.cooldown > 0 || !gun.ready {
        return;
    }
    if !take_shot(arsenal, armory, gun, out) {
        return;
    }
    arsenal.trigger.cooldown = Timing::Rate(fire.rate).ticks();
    let picked = arsenal.trigger.picked.and_then(|entity| {
        gun_input
            .targets
            .iter()
            .find(|target| target.entity == entity)
            .map(|target| (entity, target.centre))
    });
    let near = || {
        let ahead = gun.muzzle + gun.facing * fire.near_ahead;
        ball(gun_input.targets, ahead, fire.near_radius)
            .find(|target| target.alive)
            .map(|target| (target.entity, target.centre))
    };
    let target = gun.lock.or(picked).or_else(near);
    let direction = match target {
        Some((_, at)) => (at - gun.muzzle).normalize_or(gun.facing),
        None => gun.view_aim(gun.muzzle, armory),
    };
    let serial = arsenal.next_serial();
    arsenal.shots.push(gun.shot(
        serial,
        gun.muzzle,
        direction * fire.speed,
        ShotKind::Missile {
            target: target.map(|(entity, _)| entity),
        },
    ));
}

/// The Annihilator's pick: the best candidate becomes the target once it has been best a
/// while, and another being best a while, or the target dying, drops it.
fn pick(trigger: &mut Trigger, best: Option<Entity>, fire: &Homing, targets: &[GunTarget]) {
    if let Some(picked) = trigger.picked {
        let alive = targets
            .iter()
            .any(|target| target.entity == picked && target.alive);
        if !alive {
            trigger.picked = None;
        } else if best == Some(picked) {
            trigger.other_ticks = 0;
        } else {
            trigger.other_ticks += 1;
            if trigger.other_ticks >= fire.drop_ticks {
                trigger.picked = None;
            }
        }
    }
    if trigger.picked.is_some() {
        return;
    }
    if best.is_some() && best == trigger.candidate {
        trigger.candidate_ticks += 1;
    } else {
        trigger.candidate = best;
        trigger.candidate_ticks = u32::from(best.is_some());
    }
    if trigger.candidate_ticks >= fire.pick_ticks {
        trigger.picked = trigger.candidate;
        trigger.other_ticks = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guns_fire_on_a_zip_line_and_knocked_back_but_not_on_a_ledge_or_swimming() {
        for state in [
            HeroState::ZipLine,
            HeroState::Hit,
            HeroState::Grind,
            HeroState::Glide,
        ] {
            assert!(can_fire_in(state), "{state:?}");
        }
        for state in [
            HeroState::LedgeHang,
            HeroState::SurfaceSwim,
            HeroState::UnderwaterIdle,
            HeroState::FallOut,
        ] {
            assert!(!can_fire_in(state), "{state:?}");
        }
    }

    fn nitro() -> Lobbed {
        match &Armory::uya().weapons[2].fire {
            FireMode::Lobbed(fire) => fire.clone(),
            _ => unreachable!("the third gun is the Nitro Launcher"),
        }
    }

    #[test]
    fn a_lob_reaches_its_point_under_the_aims_gravity() {
        let fire = nitro();
        let from = Vec3::new(0.0, 1.0, 0.0);
        let to = Vec3::new(0.0, 0.0, -8.0);
        let launch = lob(from, to, Vec3::NEG_Z, Quat::IDENTITY, &fire);
        // 12.5 u/s across the ground.
        assert!((Vec2::new(launch.x, launch.z).length() - 12.5).abs() < 1e-4);
        let seconds = 8.0 / 12.5;
        let height = from.y + launch.y * seconds - 0.5 * fire.aim_gravity * seconds * seconds;
        assert!((height - to.y).abs() < 1e-4, "{height}");
    }

    #[test]
    fn a_launch_too_fast_is_cut() {
        let fire = nitro();
        // Far above: the upward speed needed is well past 30 u/s.
        let launch = lob(
            Vec3::ZERO,
            Vec3::new(0.0, 40.0, -1.0),
            Vec3::NEG_Z,
            Quat::IDENTITY,
            &fire,
        );
        assert!((launch.length() - fire.cut_launch).abs() < 1e-4);
    }

    #[test]
    fn with_the_strafe_held_a_lob_goes_where_the_view_meets_the_ground_eased_towards_its_reach() {
        let view = |eye: Vec3, direction: Vec3| View {
            setting: CameraSetting::ThirdPerson,
            fov: 1.0,
            eye,
            direction: direction.normalize(),
        };
        // Looking 45 degrees down from 3 u up: 3 u off, a quarter of the 12 u.
        let (way, reach) = lob_from_view(
            &view(Vec3::new(0.0, 3.0, 0.0), Vec3::new(1.0, -1.0, 0.0)),
            0.0,
            12.0,
            Vec3::NEG_Z,
        );
        assert!(way.distance(Vec3::X) < 1e-5);
        assert!((reach - 12.0 * (1.0 - 0.75 * 0.75)).abs() < 1e-4, "{reach}");
        // Looking up, or far: all of it.
        let (_, reach) = lob_from_view(
            &view(Vec3::new(0.0, 3.0, 0.0), Vec3::new(1.0, 0.2, 0.0)),
            0.0,
            12.0,
            Vec3::NEG_Z,
        );
        assert_eq!(reach, 12.0);
        let (_, reach) = lob_from_view(
            &view(Vec3::new(0.0, 30.0, 0.0), Vec3::new(1.0, -0.5, 0.0)),
            0.0,
            12.0,
            Vec3::NEG_Z,
        );
        assert_eq!(reach, 12.0);
    }

    #[test]
    fn the_pick_waits_for_a_candidate_to_stay_best_and_drops_it_for_another() {
        let fire = match &Armory::uya().weapons[4].fire {
            FireMode::Homing(fire) => fire.clone(),
            _ => unreachable!("the fifth gun is the Annihilator"),
        };
        let a = Entity::from_raw_u32(1).unwrap();
        let b = Entity::from_raw_u32(2).unwrap();
        let targets = [a, b].map(|entity| GunTarget {
            entity,
            centre: Vec3::ZERO,
            radius: 0.5,
            height: 0.0,
            alive: true,
            health: None,
            enemy: true,
        });
        let mut trigger = Trigger::default();
        for _ in 0..4 {
            pick(&mut trigger, Some(a), &fire, &targets);
        }
        assert_eq!(trigger.picked, None);
        pick(&mut trigger, Some(a), &fire, &targets);
        assert_eq!(trigger.picked, Some(a));
        for _ in 0..4 {
            pick(&mut trigger, Some(b), &fire, &targets);
        }
        assert_eq!(trigger.picked, Some(a));
        pick(&mut trigger, Some(b), &fire, &targets);
        assert_eq!(trigger.picked, None);
    }
}
