//! UYA's class 5669 (0x1625), the Crash Site's trooper (PLAN.md P1.22;
//! `docs/research/enemies.md`, "Class 5669"): a rifleman in two halves, on the grunt's
//! brain ([`super::grunt`]) in place of the grunt's notice and states (update 0x34FA90 in
//! the Crash Site's image). The name is ours.
//!
//! Its legs are the enemy itself; its top (class 0x1610) stands on their point 0, plays
//! its own sequences and turns by itself, so it can fire to the side as it runs
//! ([`TopMind`]). Seeing prey, it runs its route, firing bursts of three on the way, and
//! holds the place it reaches; without a route it holds where it started. There it fires
//! bursts of five, standing or crouched, or, with something low before it, ducks behind
//! that and comes up to fire. Prey within 3 u gets its rifle's butt. Losing its prey, it
//! stands alert for about ten seconds, then idles.
//!
//! Some fly instead ([`Jet`]; 24 of the Crash Site's 67): their legs keep to the
//! jetpack's sequence while the top does the rest, they go to their places through the
//! air, and they turn as a whole to their prey, with no cover, crouching or swinging.
//!
//! Stand-ins: what it sees is prey within its sight, not its level areas (pvars +0x370,
//! +0x378), and its shots are the kit's balls, aimed a little over its prey's feet. Left
//! out: its rush at its prey (its goal 1, for the few that hold no place), its cover points
//! (goal 5), its taking off and landing (on the Crash Site its flyers always fly), its
//! jetpack's flames, its walking on walls (+0x3DA), its teleports in, that only one of
//! its group fires at a time (moby +0xBC), its holding fire behind another of its class,
//! its stray shots (one in four without a clear line), its explosion and its sounds.

use bevy::math::ops;
use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};
use std::f32::consts::FRAC_PI_2;

use super::brain::{self, EnemyMotion, Outcome, Surroundings, TICK, flat, yaw_of};
use super::def::ShotDef;
use super::grunt::{self, Grunt, GruntMind, GruntMode, GruntState, MAX_SEQUENCES, Point};
use super::heavy::{go, hold};
use super::shot::ShotMotion;

/// The sequences both halves share by number (its stand, run, hit and swing are the
/// grunt's `sequences`): looking round calm, standing alert and looking round alert.
const LOOK: u8 = 1;
const ALERT: u8 = 2;
const ALERT_LOOK: u8 = 3;
/// Raising the rifle, aiming it, and firing it.
const RAISE: u8 = 7;
const AIMED: u8 = 8;
const SHOOT: u8 = 9;
/// Crouching, aiming and firing crouched, and standing up again.
const CROUCH: u8 = 11;
const CROUCHED: u8 = 12;
const CROUCHED_SHOOT: u8 = 13;
const RISE: u8 = 14;

/// How far ahead and how high it feels for something in its way (`0x3543F0`): low, to
/// duck behind; high, to hold its fire as it runs.
const PROBE: f32 = 3.0;
const LOW: f32 = 0.5;
const HIGH: f32 = 2.0;

/// A trooper's own numbers. Speeds are the game's per frame × 60; ticks into a sequence
/// are its frames × 2.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Trooper {
    /// It is at its place within this (state 10, goal 4).
    pub place_within: f32,
    /// Kept from its place this long, it holds where it is.
    pub stuck_ticks: u32,
    /// It fires as it runs (pvar +0x394): this many shots, its top at `run_rate`.
    pub run_shots: u8,
    pub run_rate: f32,
    /// Aiming (state 0xC) this long, it fires (0xE): `shots`, each its firing sequence at
    /// `shot_rate`, over in `shot_every` ticks, the last at speed 1 to its end.
    pub aim_ticks: u32,
    pub shots: u8,
    pub shot_every: u32,
    pub shot_rate: f32,
    /// Ducked (state 0xD) this long, it comes up to fire.
    pub cover_ticks: u32,
    /// Prey this far off, it may stand to fire with nothing before it; nearer it crouches.
    pub stand_beyond: f32,
    /// Its legs' point 0 standing and crouched, where its top is; and its rifle's muzzle,
    /// its top's point 0, from there.
    pub waist: Point,
    pub waist_crouched: Point,
    pub muzzle: Point,
    /// Class 0x1C33 (`0x3AD6A8`): at its prey's feet, raised this much so that the kit's
    /// ball meets the kit hero's body rather than the ground before him [stand-in].
    pub aim_height: f32,
    pub shot: ShotDef,
    /// Its swing's speed (state 0x10).
    pub swing_rate: f32,
    /// Its top's turn, °/s: to its prey, and back to its legs' way.
    pub top_aim_degrees: f32,
    pub top_back_degrees: f32,
    /// Standing, it looks round one tick in this many.
    pub look_one_in: u32,
    /// Losing its prey, it stands alert this long (state 1, sub-mode 1), then idles.
    pub alert_ticks: (u32, u32),
    /// It flies (pvar +0x3FC).
    #[serde(default)]
    pub jet: Option<Jet>,
    /// Its top's sequences' lengths, in ticks.
    #[serde(with = "grunt::sequence_ticks")]
    pub top_ticks: [u32; MAX_SEQUENCES],
}

/// A flying trooper's own numbers.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Jet {
    /// Its legs' sequence in the air.
    pub sequence: u8,
    /// Along its route, u/s (pvar +0x3BC); back to its place it goes at its walker's.
    pub speed: f32,
    /// Its legs' point 0 in that sequence.
    pub waist: Point,
    /// Its turn, °/s².
    pub turn_accel_degrees: f32,
    /// It faces the point it is going to from farther than this, and nearer the way on
    /// from it, or its prey from the last.
    pub face_beyond: f32,
}

/// What its top turns with (class 0x1610's +0x20, a set of flags).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TopHold {
    /// Its legs' waist, leaning as that does.
    #[default]
    Waist,
    /// Level, its legs' way.
    Level,
    /// Level, to its prey, as far as square to its legs.
    Prey,
}

/// Where a burst fired as it runs is, or its time in cover (pvar +0x3E4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Burst {
    #[default]
    Ready,
    Raising,
    Firing,
    Lowering,
}

/// Its top half: a second set of sequences, and its turn.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TopMind {
    pub sequence: u8,
    pub ticks: u32,
    pub blend_left: u32,
    /// How many it has started, for its looks, as [`GruntMind::plays`].
    pub plays: u32,
    pub rate: f32,
    pub part: f32,
    pub hold: TopHold,
    /// Its turn from its legs' facing, radians.
    pub yaw: f32,
    pub burst: Burst,
    /// Ticks to the next shot of the burst it stands to fire.
    pub next_shot: u32,
    /// Where it was last tick, and how long it has been kept from its place.
    pub was: [f32; 3],
    pub stuck: u32,
}

impl TopMind {
    pub(super) fn new(sequence: u8) -> Self {
        Self {
            sequence,
            ticks: 0,
            blend_left: 0,
            plays: 0,
            rate: 1.0,
            part: 0.0,
            hold: TopHold::Waist,
            yaw: 0.0,
            burst: Burst::Ready,
            next_shot: 0,
            was: [0.0; 3],
            stuck: 0,
        }
    }

    pub(super) fn play(&mut self, sequence: u8, blend: u32) {
        self.sequence = sequence;
        self.ticks = 0;
        self.part = 0.0;
        self.rate = 1.0;
        self.blend_left = blend;
        self.plays += 1;
    }

    fn length(&self, lengths: &[u32; MAX_SEQUENCES]) -> u32 {
        match lengths.get(usize::from(self.sequence)) {
            Some(&ticks) if ticks != 0 => ticks,
            _ => 60,
        }
    }

    /// Whether its sequence ends with this tick, as [`grunt::sequence_ends`].
    fn ends(&self, lengths: &[u32; MAX_SEQUENCES]) -> bool {
        self.blend_left == 0 && self.ticks + (self.part + self.rate) as u32 >= self.length(lengths)
    }

    /// Moves its sequence on a tick, by its class's sequences' `lengths`.
    pub(super) fn tick(&mut self, lengths: &[u32; MAX_SEQUENCES]) {
        if self.blend_left > 0 {
            self.blend_left -= 1;
            return;
        }
        self.part += self.rate;
        let whole = self.part as u32;
        self.part -= whole as f32;
        self.ticks += whole;
        if self.ticks >= self.length(lengths) {
            self.ticks = 0;
        }
    }

    /// Its turn, a tick (`0x352978`).
    fn turn(&mut self, trooper: &Trooper, enemy: &EnemyMotion, prey: Vec3) {
        let (goal, degrees) = match self.hold {
            TopHold::Prey => {
                let way = flat(prey - enemy.position);
                let off = if way.length() > 1e-4 {
                    brain::wrap(yaw_of(way) - enemy.yaw)
                } else {
                    0.0
                };
                (off.clamp(-FRAC_PI_2, FRAC_PI_2), trooper.top_aim_degrees)
            }
            _ => (0.0, trooper.top_back_degrees),
        };
        let most = degrees.to_radians() * TICK;
        self.yaw += (goal - self.yaw).clamp(-most, most);
    }
}

/// As it is set up (`0x353560`): standing at its place.
pub(super) fn start(enemy: &EnemyMotion, mind: &mut GruntMind, rules: &Grunt, rng: &mut SimRng) {
    let jet = rules.trooper.and_then(|trooper| trooper.jet);
    let mut top = TopMind::new(if jet.is_some() {
        ALERT
    } else {
        rules.sequences.stand
    });
    top.was = enemy.position.to_array();
    mind.top = Some(top);
    mind.point = enemy.home.to_array();
    mind.enter(GruntState::Stand);
    mind.play(
        jet.map_or(rules.sequences.stand, |jet| jet.sequence),
        0,
        true,
    );
    mind.notice = brain::between(rng, rules.notice_ticks);
}

/// One tick of what it does, in place of the grunt's notice and states.
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    trooper: &Trooper,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) {
    let mut top = mind
        .top
        .take()
        .unwrap_or_else(|| TopMind::new(rules.sequences.stand));
    let mut its = Its {
        enemy,
        mind,
        top: &mut top,
        rules,
        trooper,
        around,
        rng,
    };
    its.act(outcome);
    let prey = Vec3::from_array(its.mind.last_seen);
    top.turn(trooper, enemy, prey);
    top.tick(&trooper.top_ticks);
    top.was = enemy.position.to_array();
    mind.top = Some(top);
}

/// Both its halves and what is round them, through one tick.
struct Its<'a, 'w> {
    enemy: &'a mut EnemyMotion,
    mind: &'a mut GruntMind,
    top: &'a mut TopMind,
    rules: &'a Grunt,
    trooper: &'a Trooper,
    around: &'a Surroundings<'w>,
    rng: &'a mut SimRng,
}

impl Its<'_, '_> {
    fn act(&mut self, outcome: &mut Outcome) {
        let ended = grunt::sequence_ends(self.mind, self.rules) && self.mind.state_ticks > 0;
        let top_ended = self.top.ends(&self.trooper.top_ticks) && self.mind.state_ticks > 0;
        // A flyer's legs stay in one sequence, so its top's times what it does.
        let over = if self.flies() { top_ended } else { ended };
        let sees = brain::prey(self.enemy, self.around).is_some();
        let on_route = self.mind.state == GruntState::Chase && self.route_left();
        let fighting = !matches!(self.mind.state, GruntState::Stand | GruntState::React);
        if !sees && fighting && !on_route {
            // Sub-mode 2 losing its prey: state 1, sub-mode 1, its rifle still up.
            self.alert();
            return;
        }
        match self.mind.state {
            GruntState::Stand => self.stand(over, sees),
            GruntState::Chase => self.run(top_ended, outcome),
            GruntState::Aim => self.aim(over),
            GruntState::Aimed => self.aimed(outcome),
            GruntState::Fire => {
                self.hold();
                if self.flies() {
                    self.face();
                }
                self.top.next_shot = self.top.next_shot.saturating_sub(1);
                if self.mind.fired < self.trooper.shots {
                    if self.top.next_shot == 0 {
                        self.fire(outcome);
                    }
                } else if over {
                    self.fired();
                }
            }
            // A flyer's 0xF, between its burst and its next aim.
            GruntState::Lower => {
                self.hold();
                self.face();
                if top_ended {
                    self.onward();
                }
            }
            GruntState::Cover => self.cover(ended || top_ended),
            GruntState::Swing => {
                self.hold();
                self.face();
                self.swing(outcome);
                if top_ended {
                    self.onward();
                }
            }
            // A hit: both halves through its sequence, thrown by it (`grunt::fly`).
            GruntState::React => {
                if self.mind.state_ticks == 0 {
                    self.top.play(self.mind.sequence, 3);
                    self.top.hold = TopHold::Waist;
                    self.top.burst = Burst::Ready;
                }
                // A flyer thrown down flies on from wherever it is by then.
                if ended && (!self.mind.flying || self.flies()) {
                    self.mind.flying = false;
                    if !sees {
                        self.alert();
                    } else if !self.flies() && self.near() {
                        self.start_swing();
                    } else {
                        self.onward();
                    }
                }
            }
            _ => self.alert(),
        }
    }

    /// States 1 and 2: standing, now and then looking round, until it notices prey.
    fn stand(&mut self, ended: bool, sees: bool) {
        self.hold();
        let calm = self.mind.mode != GruntMode::Alerted;
        if sees {
            // Calm, it waits out its notice (pvar +0x3D6) first; alert, it goes at once.
            if calm && self.mind.notice > 0 {
                self.mind.notice -= 1;
            } else {
                self.onward();
                return;
            }
        }
        if !calm && self.mind.alert == 0 {
            self.mind.enter_mode(GruntMode::Calm);
            self.mind.notice = brain::between(self.rng, self.rules.notice_ticks);
        }
        let (stand, look) = if calm && !self.flies() {
            (self.rules.sequences.stand, LOOK)
        } else {
            (ALERT, ALERT_LOOK)
        };
        if matches!(self.top.sequence, LOOK | ALERT_LOOK) {
            if ended {
                self.both(stand, 10);
            }
        } else if self.rng.below(self.trooper.look_one_in.max(1)) == 0 {
            self.top.hold = TopHold::Waist;
            self.both(look, 10);
        }
    }

    /// State 10: along its route (goal 2), then to its place (goal 4), firing as it goes.
    fn run(&mut self, top_ended: bool, outcome: &mut Outcome) {
        let to = match self.enemy.patrol.get(self.enemy.next_point).copied() {
            Some(to) => {
                if self.off(to).length() < self.trooper.place_within {
                    self.enemy.next_point += 1;
                    if !self.route_left() {
                        // It holds where its route ends (`0x354790`).
                        self.mind.point = to.to_array();
                    }
                }
                to
            }
            None => Vec3::from_array(self.mind.point),
        };
        if self.at_place() {
            self.onward();
            return;
        }
        if let Some(jet) = self.trooper.jet {
            self.fly_to(&jet, to);
        } else {
            // Its walker doesn't slow for a point it runs on from.
            let walker = grunt::Walker {
                arrive: 0.0,
                ..self.rules.chase
            };
            go(self.enemy, self.mind, &walker, to);
        }
        let moved = self.off(Vec3::from_array(self.top.was)).length();
        if self.mind.state_ticks > 0 && moved < 0.25 * self.mind.speed * TICK {
            self.top.stuck += 1;
            if self.top.stuck > self.trooper.stuck_ticks {
                self.enemy.next_point = self.enemy.patrol.len();
                self.mind.point = self.enemy.position.to_array();
            }
        }
        if top_ended {
            self.run_burst(outcome);
        }
        if !self.flies() && brain::prey(self.enemy, self.around).is_some() && self.near() {
            self.start_swing();
        }
    }

    /// Through the air straight to `to` (state 10, goal 2), facing its way or, firing, its
    /// prey.
    fn fly_to(&mut self, jet: &Jet, to: Vec3) {
        let left = to - self.enemy.position;
        let walker = &self.rules.chase;
        let top = if self.route_left() {
            jet.speed
        } else {
            walker.speed
        };
        let wanted = top.min(ops::sqrt(2.0 * walker.accel * left.length()));
        let step = walker.accel * TICK;
        self.mind.speed += (wanted - self.mind.speed).clamp(-step, step);
        self.enemy.velocity = left.normalize_or_zero() * self.mind.speed;
        if self.top.burst != Burst::Ready {
            self.face();
        } else if left.length() > jet.face_beyond {
            self.turn_to(left);
        } else {
            match self.enemy.patrol.get(self.enemy.next_point + 1) {
                Some(&next) if self.route_left() => self.turn_to(next - to),
                _ => self.turn_to(Vec3::from_array(self.mind.last_seen) - to),
            }
        }
    }

    /// Its burst as it runs, each time its top's sequence ends.
    fn run_burst(&mut self, outcome: &mut Outcome) {
        let rate = self.trooper.run_rate;
        match self.top.burst {
            Burst::Ready => {
                let clear = brain::prey(self.enemy, self.around).is_some()
                    && self.in_front()
                    && (self.flies() || !self.near())
                    && self.clear(HIGH);
                if clear {
                    self.top.hold = self.aiming_hold();
                    self.top.play(RAISE, 5);
                    self.top.rate = rate;
                    self.top.burst = Burst::Raising;
                    self.mind.fired = 0;
                }
            }
            Burst::Raising => {
                self.top.play(AIMED, 0);
                self.top.rate = rate;
                self.top.burst = Burst::Firing;
                self.shoot(outcome);
            }
            Burst::Firing => {
                if self.mind.fired < self.trooper.run_shots {
                    self.shoot(outcome);
                } else {
                    self.top.hold = TopHold::Waist;
                    let run = if self.flies() {
                        ALERT
                    } else {
                        self.rules.sequences.run
                    };
                    self.top.play(run, 15);
                    self.top.burst = Burst::Lowering;
                }
            }
            Burst::Lowering => self.top.burst = Burst::Ready,
        }
    }

    /// State 0xB: raising its rifle, or crouching or standing up with it, turning to its
    /// prey as it does; then it aims.
    fn aim(&mut self, ended: bool) {
        self.hold();
        self.turn_through();
        self.top.hold = if self.flies() || self.turning() {
            TopHold::Level
        } else {
            TopHold::Prey
        };
        if ended {
            self.take_aim();
        }
    }

    /// State 0xC: aiming, until it has aimed long enough or its prey is by or behind it.
    fn aimed(&mut self, outcome: &mut Outcome) {
        self.hold();
        self.top.hold = self.aiming_hold();
        let front = self.in_front();
        if !front || self.flies() {
            self.face();
        }
        if !self.flies() && self.near() {
            self.start_swing();
        } else if self.mind.state_ticks >= self.trooper.aim_ticks {
            self.mind.fired = 0;
            self.fire(outcome);
        } else if !front {
            self.onward();
        }
    }

    /// State 0xD: ducked behind what is before it, then up (or not) to aim.
    fn cover(&mut self, ended: bool) {
        self.hold();
        if self.turning() || !self.in_front() {
            self.face();
        }
        match self.top.burst {
            Burst::Ready if ended => {
                self.top.burst = Burst::Raising;
                self.legs(CROUCHED, 10);
                self.top.play(ALERT, 10);
            }
            Burst::Raising if self.mind.state_ticks > self.trooper.cover_ticks => {
                let far = self.distance() >= self.trooper.stand_beyond;
                let up = !self.clear(LOW) || (far && self.rng.below(3) != 0);
                self.legs(if up { RISE } else { CROUCHED }, 10);
                self.top.play(RAISE, 10);
                self.top.burst = Burst::Lowering;
            }
            Burst::Lowering if ended => self.take_aim(),
            _ => {}
        }
    }

    /// Entering state 0xE, a shot at a time.
    fn fire(&mut self, outcome: &mut Outcome) {
        let sequence = if self.crouched() {
            CROUCHED_SHOOT
        } else {
            SHOOT
        };
        self.mind.enter(GruntState::Fire);
        self.top.next_shot = self.trooper.shot_every;
        self.both(sequence, 0);
        self.shoot(outcome);
        if self.mind.fired < self.trooper.shots {
            self.mind.rate = self.trooper.shot_rate;
            self.top.rate = self.trooper.shot_rate;
        }
    }

    /// Its burst over: it aims again, or ducks again.
    fn fired(&mut self) {
        if self.flies() {
            self.top.play(AIMED, 3);
            self.mind.enter(GruntState::Lower);
            return;
        }
        if self.crouched() {
            self.both(CROUCHED, 3);
        } else {
            self.both(AIMED, 3);
            if !self.clear(LOW) {
                self.duck();
                return;
            }
        }
        self.mind.enter(GruntState::Aimed);
    }

    /// State 0x10's ball, midway along its rifle.
    fn swing(&mut self, outcome: &mut Outcome) {
        let swing = &self.rules.swing;
        let Some(ticks) = self.mind.ticks_in_sequence() else {
            return;
        };
        if (swing.hit_ticks.0..=swing.hit_ticks.1).contains(&ticks) {
            let ball = Point {
                ahead: swing.ahead,
                across: swing.across,
                height: swing.height,
            }
            .on(self.enemy, self.mind.size);
            grunt::strike(
                self.enemy,
                ball,
                swing.radius,
                &swing.hit,
                self.around,
                outcome,
            );
        }
    }

    fn start_swing(&mut self) {
        self.enemy.hit_players = 0;
        self.enemy.hit_foe = false;
        self.top.hold = TopHold::Level;
        self.mind.enter_mode(GruntMode::Fighting);
        self.mind.enter(GruntState::Swing);
        self.both(self.rules.sequences.swing, 3);
        self.mind.rate = self.trooper.swing_rate;
        self.top.rate = self.trooper.swing_rate;
    }

    /// Its next move with prey (state 10): on its way, or at its place, ducking behind what
    /// is before it or taking aim.
    fn onward(&mut self) {
        if self.mind.mode != GruntMode::Fighting {
            self.mind.enter_mode(GruntMode::Fighting);
        }
        self.top.burst = Burst::Ready;
        if !self.at_place() {
            self.top.hold = TopHold::Waist;
            self.top.stuck = 0;
            self.mind.enter(GruntState::Chase);
            let go = if self.flies() {
                self.rules.sequences.walk
            } else {
                self.rules.sequences.run
            };
            self.both(go, 10);
        } else if self.flies() || self.clear(LOW) {
            self.start_aim();
        } else {
            self.duck();
        }
    }

    fn duck(&mut self) {
        self.mind.enter(GruntState::Cover);
        self.top.hold = TopHold::Waist;
        if self.crouched() {
            self.top.burst = Burst::Raising;
            self.legs(CROUCHED, 10);
        } else {
            self.top.burst = Burst::Ready;
            self.legs(CROUCH, 10);
        }
        self.top.play(ALERT, 10);
    }

    /// Entering state 0xB: which way it takes aim.
    fn start_aim(&mut self) {
        self.mind.enter(GruntState::Aim);
        if self.flies() {
            self.both(AIMED, 20);
            return;
        }
        let crouched = self.crouched();
        let aiming = matches!(self.top.sequence, AIMED | CROUCHED);
        if !aiming && !self.in_front() {
            self.both(if crouched { RISE } else { CROUCH }, 10);
            return;
        }
        let far = self.distance() >= self.trooper.stand_beyond;
        let stands = (far && self.rng.below(2) == 0) || !self.clear(LOW);
        match (stands, crouched) {
            (true, true) => self.both(RISE, 10),
            (true, false) if self.top.sequence == AIMED => self.both(AIMED, 10),
            (true, false) => self.both(RAISE, 10),
            (false, true) => {
                self.legs(CROUCHED, 10);
                self.top.play(if aiming { CROUCHED } else { RAISE }, 10);
            }
            (false, false) => self.both(CROUCH, 10),
        }
    }

    /// Entering state 0xC, crouched or standing as it is.
    fn take_aim(&mut self) {
        let sequence = if self.crouched() { CROUCHED } else { AIMED };
        self.mind.enter(GruntState::Aimed);
        self.both(sequence, 0);
    }

    /// State 1, sub-mode 1: standing with its rifle up.
    fn alert(&mut self) {
        self.hold();
        self.mind.enter_mode(GruntMode::Alerted);
        self.mind.alert = brain::between(self.rng, self.trooper.alert_ticks);
        self.mind.enter(GruntState::Stand);
        self.top.hold = TopHold::Waist;
        self.top.burst = Burst::Ready;
        self.both(if self.flies() { ALERT } else { AIMED }, 10);
    }

    /// A shot from its rifle at where its prey was last (`0x354628`).
    fn shoot(&mut self, outcome: &mut Outcome) {
        self.mind.fired += 1;
        let from = self.muzzle();
        let at = Vec3::from_array(self.mind.last_seen) + Vec3::Y * self.trooper.aim_height;
        let ahead = brain::facing(self.enemy.yaw + self.top.yaw);
        let way = (at - from).try_normalize().unwrap_or(ahead);
        let shot = &self.trooper.shot;
        outcome
            .shots
            .push(ShotMotion::new(from, way * shot.speed, shot));
    }

    /// Its rifle's muzzle: on its top, turned as that is, on its legs' waist.
    fn muzzle(&self) -> Vec3 {
        let waist = if let Some(jet) = &self.trooper.jet {
            &jet.waist
        } else if self.crouched() {
            &self.trooper.waist_crouched
        } else {
            &self.trooper.waist
        };
        let muzzle = &self.trooper.muzzle;
        let ahead = brain::facing(self.enemy.yaw + self.top.yaw);
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        waist.on(self.enemy, self.mind.size)
            + (ahead * muzzle.ahead + right * muzzle.across + Vec3::Y * muzzle.height)
                * self.mind.size
    }

    fn both(&mut self, sequence: u8, blend: u32) {
        self.legs(sequence, blend);
        self.top.play(sequence, blend);
    }

    /// Its legs to `sequence`; a flyer's stay in, or go back to, its jetpack's.
    fn legs(&mut self, sequence: u8, blend: u32) {
        match self.trooper.jet {
            Some(jet) => self.mind.play(jet.sequence, blend, false),
            None => self.mind.play(sequence, blend, true),
        }
    }

    fn flies(&self) -> bool {
        self.trooper.jet.is_some()
    }

    /// Its top aims at its prey by itself, or, flying, stays with its legs, which do.
    fn aiming_hold(&self) -> TopHold {
        if self.flies() {
            TopHold::Level
        } else {
            TopHold::Prey
        }
    }

    /// Standing, or, flying, braking to a stop where it is.
    fn hold(&mut self) {
        if self.flies() {
            let slower = self.rules.chase.accel * TICK;
            self.mind.speed = (self.enemy.velocity.length() - slower).max(0.0);
            self.enemy.velocity = self.enemy.velocity.normalize_or_zero() * self.mind.speed;
        } else {
            hold(self.enemy, self.mind);
        }
    }

    /// The way to `to` from where it is: across the ground, or, flying, through the air.
    fn off(&self, to: Vec3) -> Vec3 {
        let off = to - self.enemy.position;
        if self.flies() { off } else { flat(off) }
    }

    /// `0x34F4B0`.
    fn crouched(&self) -> bool {
        matches!(self.mind.sequence, CROUCH | CROUCHED | CROUCHED_SHOOT)
    }

    /// In a sequence its legs turn through (`0x34F548`).
    fn turning(&self) -> bool {
        matches!(self.mind.sequence, CROUCH | RAISE | RISE)
    }

    fn turn_through(&mut self) {
        if self.turning() {
            self.face();
        }
    }

    fn to_prey(&self) -> Vec3 {
        Vec3::from_array(self.mind.last_seen) - self.enemy.position
    }

    fn distance(&self) -> f32 {
        flat(self.to_prey()).length()
    }

    /// `0x34F5A0`.
    fn in_front(&self) -> bool {
        self.to_prey().dot(self.enemy.facing()) > 0.0
    }

    /// Near enough to swing at (`0x34F820`): within its range, and 1.5 u up or down of 1 u
    /// over its feet.
    fn near(&self) -> bool {
        self.distance() < self.rules.swing.range && (self.to_prey().y - 1.0).abs() < 1.5
    }

    /// Nothing `PROBE` u toward its prey at `height` over its feet (`0x3543F0`).
    fn clear(&self, height: f32) -> bool {
        let Some(way) = flat(self.to_prey()).try_normalize() else {
            return true;
        };
        let from = self.enemy.position + Vec3::Y * height;
        self.around.world.cast_ray(from, way * PROBE).is_none()
    }

    fn route_left(&self) -> bool {
        self.enemy.next_point < self.enemy.patrol.len()
    }

    fn at_place(&self) -> bool {
        let off = self.off(Vec3::from_array(self.mind.point));
        !self.route_left() && off.length() < self.trooper.place_within
    }

    /// Its legs turning to its prey where they stand (`0x34F7A0`).
    fn face(&mut self) {
        self.turn_to(self.to_prey());
    }

    fn turn_to(&mut self, way: Vec3) {
        let way = flat(way);
        if way.length() > 1e-4 {
            let walker = &self.rules.chase;
            let accel = self
                .trooper
                .jet
                .map_or(walker.turn_accel_degrees, |jet| jet.turn_accel_degrees);
            let top = walker.turn_degrees;
            grunt::turn(self.enemy, self.mind, yaw_of(way), accel, top);
        }
    }
}
