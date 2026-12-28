//! UYA's class 6969 (0x1B39), the marauder (PLAN.md P1.22; `docs/research/enemies.md`,
//! "Class 6969"): the bruiser's big four-eyed kin with a gun for its right arm, as its update
//! (0x3CAC60 in the Command Center's image) runs it, in place of the grunt's notice and
//! states ([`super::grunt`]). The name is ours.
//!
//! It begins on a jetpack ([`Jetpack`]), hovering until it notices prey. It flies in along
//! its route, facing its prey, then goes from one to another of its places, far from its
//! prey and near itself, firing four bolts from each. No hit moves it until enough of its
//! health is gone: then the jetpack comes off and throws it back. On foot it runs from place
//! to place, turns to its prey and fires three bolts, turning from the waist as its prey
//! moves, or swipes at what is close. Without a jetpack it fights on foot from the start.
//!
//! Stand-ins: what it sees is prey within its sight, not its level areas (pvars +0x370,
//! +0x378); its places are the last of its patrol's points, the same in the air and on foot
//! as for most of the game's; it stops short of a place it can't reach in time; and its
//! pushes. Left out: the cover the one has to duck behind (states 0x17 to 0x1B), its patrol
//! while calm, those that drop in (0x10 with +0x3AE) or come by a teleport, what some wait
//! for, its group's alert, its mirrored few, its jetpack's flames and its flight once off,
//! its lean as it flies, its antennae's sway and its sounds.

use bevy::math::ops;
use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{
    self, EnemyMotion, Outcome, Surroundings, TICK, angle_off, facing, flat, wrap, yaw_of,
};
use super::bruiser::{Aimed, Swipe, balls};
use super::def::ShotDef;
use super::grunt::{self, Grunt, GruntMind, GruntMode, GruntState, Walker};
use super::heavy::go;
use super::shot::ShotMotion;

/// A marauder's own numbers. Speeds are the game's per frame × 60, accelerations × 3600. On
/// foot it runs on the grunt's `chase`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Marauder {
    /// It begins on its jetpack (pvar +0x3AB), rather than on foot.
    pub jetpack: Option<Jetpack>,
    /// How many of its patrol's last points are its places to fire from; those before them
    /// are its way in.
    pub places: u8,
    /// It is at a place within this, or after `leave_ticks` on the way.
    pub arrived: f32,
    pub leave_ticks: u32,
    /// On foot at a place, it attacks facing its prey within this, or turns until it is
    /// within half of it (state 0x16).
    pub face_degrees: f32,
    /// Prey this near across the ground gets its swipe, through `swing`'s ticks: its balls at
    /// its gun and its other hand, which sweep right round it in a few ticks.
    pub close: f32,
    pub swipe: [Swipe; 8],
    /// Raising its gun (state 0x1C): this sequence from `raise_from` ticks into it.
    pub raise: u8,
    pub raise_from: u32,
    pub raise_blend: u32,
    /// Charging it (0x1D), for as long as `charge_ticks`.
    pub charge: u8,
    pub charge_ticks: (u32, u32),
    /// Firing (0x1E): this sequence from `fire_from` ticks into it, a bolt as each round ends.
    pub fire: u8,
    pub fire_from: u32,
    pub gun: Aimed,
    pub shots: u8,
    /// Lowering it (0x1F), until this many ticks into the sequence.
    pub lower: u8,
    pub lower_ticks: u32,
    /// From raising to lowering its gun it turns from the waist to its prey, this far to its
    /// right and to its left, by a spring's gain and damping a tick.
    pub twist_degrees: (f32, f32),
    pub twist_spring: (f32, f32),
    /// Its bolts (class 0x1BF4) go at this height over its prey's feet, as near as this many
    /// degrees off its gun's way across and up lets them; their tails leave this many ticks
    /// after their tips and stay this far behind.
    pub aim_height: f32,
    pub spread_degrees: f32,
    pub shot: ShotDef,
    pub tail_ticks: u32,
    pub tail_gap: f32,
    /// Losing its prey, it stays alert this long.
    pub alert_ticks: (u32, u32),
    /// Standing on foot, it looks round this often, calm and alert.
    pub look_ticks: (u32, u32),
    pub alert_look_ticks: (u32, u32),
}

/// What it does on its jetpack (sub-mode 0).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Jetpack {
    /// It comes off with this share of its health left (pvar +0x3C4).
    pub off_at: f32,
    /// Hovering, up and down by `bob`, a sine at `bob_degrees` a second.
    pub hover: u8,
    pub bob: f32,
    pub bob_degrees: f32,
    /// Its way in (pvar +0x3A0), and from place to place (+0x3A4): it slides whichever way
    /// it faces, turning to its prey.
    pub way_in: Walker,
    pub hop: Walker,
    /// Firing (state 0xD): this sequence round and round, a bolt `gun.ticks` into each,
    /// `shots` in all, then hovering through its sequence (0xF).
    pub fire: u8,
    pub fire_blend: u32,
    pub gun: Aimed,
    pub shots: u8,
}

/// What a marauder keeps beside the grunt's mind.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MarauderMind {
    /// Its jetpack is on.
    pub flies: bool,
    /// What it has taken, for its jetpack to come off.
    pub taken: f32,
    /// How many ticks it has bobbed.
    pub bobbed: u32,
    /// The place it went to last, among its places.
    pub place: Option<u8>,
    /// How far its body is turned from the waist, radians to its left, and a tick's turn.
    pub twist: f32,
    pub twist_rate: f32,
}

impl MarauderMind {
    pub(super) fn new(marauder: &Marauder) -> Self {
        Self {
            flies: marauder.jetpack.is_some(),
            taken: 0.0,
            bobbed: 0,
            place: None,
            twist: 0.0,
            twist_rate: 0.0,
        }
    }

    /// Takes `damage`, of `most` health: whether its jetpack comes off for it. One that
    /// kills it leaves it on.
    pub(super) fn knocked_off(&mut self, marauder: &Marauder, damage: f32, most: f32) -> bool {
        self.taken += damage;
        let off_at = marauder.jetpack.map_or(1.0, |jetpack| jetpack.off_at);
        let left = most - self.taken;
        let off = self.flies && left > 0.0 && left <= most * off_at;
        self.flies &= !off;
        off
    }
}

/// As its set-up leaves it (0x3CD398): hovering, or standing.
pub(super) fn start(mind: &mut GruntMind, rules: &Grunt, marauder: &Marauder, rng: &mut SimRng) {
    mind.enter(GruntState::Stand);
    let sequence = marauder
        .jetpack
        .map_or(rules.sequences.stand, |jetpack| jetpack.hover);
    mind.play(sequence, 0, true);
    mind.notice = brain::between(rng, rules.notice_ticks);
    mind.wander_left = brain::between(rng, marauder.look_ticks);
}

/// One tick of what it does, in place of the grunt's notice and states.
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    marauder: &Marauder,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) {
    let mut own = mind
        .marauder
        .take()
        .unwrap_or_else(|| MarauderMind::new(marauder));
    let mut its = Its {
        enemy,
        mind,
        own: &mut own,
        rules,
        marauder,
        around,
        rng,
        twist_to: 0.0,
    };
    its.act(outcome);
    its.twist();
    mind.marauder = Some(own);
}

/// It and what is round it, through one tick.
struct Its<'a, 'w> {
    enemy: &'a mut EnemyMotion,
    mind: &'a mut GruntMind,
    own: &'a mut MarauderMind,
    rules: &'a Grunt,
    marauder: &'a Marauder,
    around: &'a Surroundings<'w>,
    rng: &'a mut SimRng,
    /// Where its body turns to from the waist this tick, radians to its left.
    twist_to: f32,
}

impl Its<'_, '_> {
    fn act(&mut self, outcome: &mut Outcome) {
        let ended = grunt::sequence_ends(self.mind, self.rules);
        let sees = brain::prey(self.enemy, self.around).is_some();
        let jetpack = self.marauder.jetpack.filter(|_| self.own.flies);
        match (self.mind.state, jetpack) {
            (GruntState::Stand, _) => self.stand(ended, sees),
            // Its way in: states 8, and on foot 0x13.
            (GruntState::Chase, _) if !sees => self.lose(),
            (GruntState::Chase, Some(jetpack)) => {
                self.face_prey(&jetpack.way_in);
                self.bob(&jetpack);
                match self.next_on_way(jetpack.way_in.speed) {
                    Some((to, left)) => self.fly(&jetpack.way_in, to, left),
                    None => self.next_place(),
                }
            }
            (GruntState::Chase, None) => match self.next_on_way(0.0) {
                Some((to, _)) => {
                    // It doesn't slow for a point it runs on from.
                    let walker = Walker {
                        arrive: 0.0,
                        ..self.rules.chase
                    };
                    go(self.enemy, self.mind, &walker, to);
                }
                None => self.next_place(),
            },
            // To its next place: states 0xA, and on foot 0x15.
            (GruntState::Strafe, _) if !sees => self.lose(),
            (GruntState::Strafe, _) => self.go_to_place(jetpack),
            // State 0xD, still.
            (GruntState::Fire, Some(jetpack)) => {
                self.stop();
                self.face_prey(&jetpack.hop);
                if self.mind.ticks_in_sequence() == Some(jetpack.gun.ticks) {
                    self.shoot(&jetpack.gun, outcome);
                }
                if ended && self.mind.fired >= jetpack.shots {
                    self.mind.enter(GruntState::Hover);
                    self.mind.play(jetpack.hover, 16, false);
                }
            }
            // State 0xF.
            (GruntState::Hover, Some(jetpack)) => {
                self.hover(&jetpack);
                self.face_prey(&jetpack.hop);
                if ended {
                    self.go_on(sees);
                }
            }
            // State 0x16.
            (GruntState::Turn, None) => {
                let walker = self.rules.chase;
                self.slow(&walker);
                self.face_prey(&walker);
                if self.off_prey() < 0.5 * self.marauder.face_degrees.to_radians() {
                    self.attack();
                }
            }
            // State 0x1C.
            (GruntState::Aim, None) => {
                self.aim();
                if ended {
                    self.mind.enter(GruntState::Aimed);
                    self.mind.play(self.marauder.charge, 0, true);
                    self.mind.wander_left = brain::between(self.rng, self.marauder.charge_ticks);
                }
            }
            // 0x1D.
            (GruntState::Aimed, None) => {
                self.aim();
                self.mind.wander_left = self.mind.wander_left.saturating_sub(1);
                if self.mind.wander_left == 0 {
                    let (sequence, from) = (self.marauder.fire, self.marauder.fire_from);
                    self.mind.enter(GruntState::Fire);
                    self.mind.play_from(sequence, from, 0);
                    self.mind.fired = 0;
                }
            }
            // 0x1E.
            (GruntState::Fire, None) => {
                self.aim();
                if ended {
                    if self.mind.fired < self.marauder.shots {
                        self.shoot(&self.marauder.gun, outcome);
                    } else {
                        self.mind.enter(GruntState::Lower);
                        self.mind.play(self.marauder.lower, 0, true);
                    }
                }
            }
            // 0x1F.
            (GruntState::Lower, None) => {
                self.aim();
                if self.mind.ticks_in_sequence() >= Some(self.marauder.lower_ticks) {
                    self.go_on(sees);
                }
            }
            // 0x21.
            (GruntState::Swing, None) => {
                self.stop();
                self.swipe(outcome);
                if ended {
                    self.go_on(sees);
                }
            }
            // 0x22, and 0x10 as its jetpack comes off ([`grunt::step`] moves it).
            (GruntState::React, _) => {
                if ended && !self.mind.flying {
                    self.next_place();
                }
            }
            // Calmed by a gun, or a state it hasn't got.
            _ => self.wait(GruntMode::Calm),
        }
    }

    /// States 1 and 4, calm, and 9 and 0x14, having lost its prey.
    fn stand(&mut self, ended: bool, sees: bool) {
        let jetpack = self.marauder.jetpack.filter(|_| self.own.flies);
        match &jetpack {
            Some(jetpack) => self.hover(jetpack),
            None => self.stop(),
        }
        let calm = self.mind.mode != GruntMode::Alerted;
        if sees {
            if calm && self.mind.notice > 0 {
                self.mind.notice -= 1;
            } else {
                self.set_out();
                return;
            }
        }
        if !calm && self.mind.alert == 0 {
            self.wait(GruntMode::Calm);
            return;
        }
        if jetpack.is_some() {
            return;
        }
        let [look, _] = self.rules.sequences.idle;
        if self.mind.sequence == look {
            if ended {
                self.mind.play(self.rules.sequences.stand, 3, true);
                let often = if calm {
                    self.marauder.look_ticks
                } else {
                    self.marauder.alert_look_ticks
                };
                self.mind.wander_left = brain::between(self.rng, often);
            }
        } else {
            self.mind.wander_left = self.mind.wander_left.saturating_sub(1);
            if self.mind.wander_left == 0 {
                self.mind.play(look, 3, true);
            }
        }
    }

    /// Standing or hovering without prey, in `mode`.
    fn wait(&mut self, mode: GruntMode) {
        self.mind.enter_mode(mode);
        self.mind.enter(GruntState::Stand);
        let [look, _] = self.rules.sequences.idle;
        if let Some(jetpack) = self.marauder.jetpack.filter(|_| self.own.flies) {
            self.mind.play(jetpack.hover, 6, false);
        } else if mode == GruntMode::Alerted {
            self.mind.play(look, 4, false);
        } else {
            self.mind.play(self.rules.sequences.stand, 4, false);
        }
        self.mind.alert = brain::between(self.rng, self.marauder.alert_ticks);
        self.mind.notice = brain::between(self.rng, self.rules.notice_ticks);
        self.mind.wander_left = brain::between(self.rng, self.marauder.look_ticks);
    }

    fn lose(&mut self) {
        self.stop();
        self.wait(GruntMode::Alerted);
    }

    /// Its attack over: its next place, or without prey, alert.
    fn go_on(&mut self, sees: bool) {
        if sees {
            self.next_place();
        } else {
            self.lose();
        }
    }

    /// Noticing prey: along what is left of its way in (0x3CD580, 0x3CD690), or to a place.
    fn set_out(&mut self) {
        if self.enemy.next_point >= self.way_in_len() {
            self.next_place();
            return;
        }
        self.mind.enter_mode(GruntMode::Fighting);
        self.mind.enter(GruntState::Chase);
        match self.marauder.jetpack.filter(|_| self.own.flies) {
            Some(jetpack) => self.mind.play(jetpack.hover, 4, false),
            None => self.mind.play(self.rules.sequences.run, 10, false),
        }
    }

    /// To the next of its places (0x3CD5C8, 0x3CD710), or, without any, firing from where it
    /// is.
    fn next_place(&mut self) {
        // Wherever a hit left it, its way in is behind it.
        self.enemy.next_point = self.way_in_len();
        self.mind.enter_mode(GruntMode::Fighting);
        let jetpack = self.marauder.jetpack.filter(|_| self.own.flies);
        let Some(place) = self.pick_place() else {
            match jetpack {
                Some(jetpack) => self.volley(&jetpack, 9),
                None => self.turn_there(),
            }
            return;
        };
        self.own.place = Some(place as u8);
        self.mind.enter(GruntState::Strafe);
        match jetpack {
            Some(jetpack) => self.mind.play(jetpack.hover, 4, false),
            None => self.mind.play(self.rules.sequences.run, 10, false),
        }
    }

    /// Of its places but the last it was at, the one farthest from its prey for how near it
    /// is to itself (0x3CDDE8).
    fn pick_place(&self) -> Option<usize> {
        let places = self.places();
        let prey = Vec3::from_array(self.mind.last_seen);
        let worth = |at: &Vec3| {
            let (mut far, mut near) = (*at - prey, *at - self.enemy.position);
            if !self.own.flies {
                (far, near) = (flat(far), flat(near));
            }
            far.length_squared() - 0.5 * near.length_squared()
        };
        places
            .iter()
            .enumerate()
            .filter(|(i, _)| places.len() == 1 || self.own.place != Some(*i as u8))
            .max_by(|(_, a), (_, b)| worth(a).total_cmp(&worth(b)))
            .map(|(i, _)| i)
    }

    fn go_to_place(&mut self, jetpack: Option<Jetpack>) {
        let place = self.own.place.map(usize::from);
        let Some(&to) = place.and_then(|place| self.places().get(place)) else {
            self.next_place();
            return;
        };
        let left = flat(to - self.enemy.position).length();
        let there =
            left <= self.marauder.arrived || self.mind.state_ticks >= self.marauder.leave_ticks;
        if let Some(jetpack) = jetpack {
            self.face_prey(&jetpack.hop);
            self.bob(&jetpack);
            if there {
                self.volley(&jetpack, jetpack.fire_blend);
            } else {
                let left = to.distance(self.enemy.position);
                self.fly(&jetpack.hop, to, left);
            }
        } else if !there {
            let walker = self.rules.chase;
            go(self.enemy, self.mind, &walker, to);
        } else if self.off_prey() <= self.marauder.face_degrees.to_radians() {
            self.attack();
        } else {
            self.mind.enter(GruntState::Turn);
        }
    }

    /// State 0xD from its first frame.
    fn volley(&mut self, jetpack: &Jetpack, blend: u32) {
        self.stop();
        self.mind.enter(GruntState::Fire);
        self.mind.play(jetpack.fire, blend, true);
        self.mind.fired = 0;
    }

    /// State 0x16 where it has no places: stepping round to its prey.
    fn turn_there(&mut self) {
        self.mind.enter(GruntState::Turn);
        self.mind.play(self.rules.sequences.walk, 12, false);
    }

    /// 0x3CD798: its swipe, or its gun.
    fn attack(&mut self) {
        self.stop();
        if flat(self.to_prey()).length() < self.marauder.close {
            self.enemy.hit_players = 0;
            self.enemy.hit_foe = false;
            self.mind.enter(GruntState::Swing);
            self.mind.play(self.rules.sequences.swing, 4, true);
        } else {
            let own = self.marauder;
            self.mind.enter(GruntState::Aim);
            self.mind
                .play_from(own.raise, own.raise_from, own.raise_blend);
        }
    }

    fn swipe(&mut self, outcome: &mut Outcome) {
        let swing = &self.rules.swing;
        let Some(ticks) = self.mind.ticks_in_sequence() else {
            return;
        };
        if !(swing.hit_ticks.0..=swing.hit_ticks.1).contains(&ticks) {
            return;
        }
        for ball in balls(&self.marauder.swipe, ticks).into_iter().flatten() {
            let ball = ball.on(self.enemy, self.mind.size);
            let (radius, hit) = (swing.radius, &swing.hit);
            grunt::strike(self.enemy, ball, radius, hit, self.around, outcome);
        }
    }

    /// A bolt at where its prey was last, or as near it as its gun's way lets it (0x3CE0B8).
    fn shoot(&mut self, gun: &Aimed, outcome: &mut Outcome) {
        self.mind.fired += 1;
        let marauder = self.marauder;
        let yaw = self.enemy.yaw + self.own.twist;
        let from = gun.muzzle.turned(self.enemy, self.mind.size, yaw);
        let own = gun.way(yaw);
        let at = Vec3::from_array(self.mind.last_seen) + Vec3::Y * marauder.aim_height;
        let to = (at - from).try_normalize().unwrap_or(own);
        let most = marauder.spread_degrees.to_radians();
        let own_up = ops::asin(own.y.clamp(-1.0, 1.0));
        let up = ops::asin(to.y.clamp(-1.0, 1.0)) - own_up;
        let up = own_up + up.clamp(-most, most);
        let across = wrap(yaw_of(to) - yaw_of(own)).clamp(-most, most);
        let way = facing(yaw_of(own) + across) * ops::cos(up) + Vec3::Y * ops::sin(up);
        outcome.shots.push(ShotMotion::bolt(
            from,
            way * marauder.shot.speed,
            &marauder.shot,
            marauder.tail_ticks,
            marauder.tail_gap,
        ));
    }

    /// Standing with its gun up, its body turning to its prey (0x3CDFF8).
    fn aim(&mut self) {
        self.stop();
        let way = flat(self.to_prey());
        if way.length() < 1e-4 {
            return;
        }
        let (right, left) = self.marauder.twist_degrees;
        let off = wrap(yaw_of(way) - self.enemy.yaw);
        self.twist_to = off.clamp(-right.to_radians(), left.to_radians());
    }

    /// Its body's turn, a tick (`spring_angle`).
    fn twist(&mut self) {
        let (gain, damping) = self.marauder.twist_spring;
        let gap = self.twist_to - self.own.twist;
        let within = |rate: f32| rate.clamp(-gap.abs(), gap.abs());
        let rate = within(self.own.twist_rate);
        self.own.twist_rate = within(rate + gain * gap - damping * rate);
        self.own.twist += self.own.twist_rate;
        // At rest it is let go of.
        if self.twist_to == 0.0 && self.own.twist.abs() < 1e-4 {
            self.own.twist = 0.0;
            self.own.twist_rate = 0.0;
        }
    }

    fn stop(&mut self) {
        self.mind.speed = 0.0;
        self.enemy.velocity = if self.own.flies {
            Vec3::ZERO
        } else {
            Vec3::Y * self.enemy.velocity.y
        };
    }

    /// Coming to a stop across, keeping its turn.
    fn slow(&mut self, walker: &Walker) {
        let turn = self.mind.turn;
        grunt::brake(self.enemy, self.mind, walker);
        self.mind.turn = turn;
    }

    /// Coming to a stop in the air, bobbing (0x3CD948).
    fn hover(&mut self, jetpack: &Jetpack) {
        self.enemy.velocity.y = 0.0;
        self.slow(&jetpack.hop);
        self.bob(jetpack);
    }

    /// Up and down round its height: a tick's difference, so that it comes back to it.
    fn bob(&mut self, jetpack: &Jetpack) {
        let height = |ticks: u32| {
            let degrees = ticks as f32 * TICK * jetpack.bob_degrees;
            jetpack.bob * ops::sin((degrees % 360.0).to_radians())
        };
        let was = height(self.own.bobbed);
        self.own.bobbed += 1;
        self.enemy.velocity.y = (height(self.own.bobbed) - was) / TICK;
    }

    /// Through the air at `to`, `left` u short of where it stops, on top of its bob.
    fn fly(&mut self, walker: &Walker, to: Vec3, left: f32) {
        let step = walker.accel * TICK;
        let left = (left - walker.arrive).max(0.0);
        let wanted = walker.speed.min(ops::sqrt(2.0 * walker.accel * left));
        self.mind.speed += (wanted - self.mind.speed).clamp(-step, step);
        let bob = self.enemy.velocity.y;
        let way = (to - self.enemy.position).normalize_or_zero();
        self.enemy.velocity = way * self.mind.speed + Vec3::Y * bob;
    }

    /// The next point of its way in it isn't at, and how far it is to the way's end; a tick
    /// at `speed` reaches a point.
    fn next_on_way(&mut self, speed: f32) -> Option<(Vec3, f32)> {
        let near = self.marauder.arrived.max(speed * TICK);
        loop {
            let way_in = &self.enemy.patrol[..self.way_in_len()];
            let left = way_in.get(self.enemy.next_point..)?;
            let to = *left.first()?;
            let off = to - self.enemy.position;
            let off = if self.own.flies { off } else { flat(off) };
            if off.length() >= near {
                let on: f32 = left.windows(2).map(|two| two[0].distance(two[1])).sum();
                return Some((to, off.length() + on));
            }
            self.enemy.next_point += 1;
        }
    }

    fn way_in_len(&self) -> usize {
        let places = usize::from(self.marauder.places);
        self.enemy.patrol.len().saturating_sub(places)
    }

    fn places(&self) -> &[Vec3] {
        &self.enemy.patrol[self.way_in_len()..]
    }

    fn to_prey(&self) -> Vec3 {
        Vec3::from_array(self.mind.last_seen) - self.enemy.position
    }

    /// How far off its facing its prey is, radians.
    fn off_prey(&self) -> f32 {
        angle_off(self.enemy.yaw, flat(self.to_prey()))
    }

    /// Turning to its prey (`walker_face`).
    fn face_prey(&mut self, walker: &Walker) {
        let way = flat(self.to_prey());
        if way.length() > 1e-4 {
            let (accel, top) = (walker.turn_accel_degrees, walker.turn_degrees);
            grunt::turn(self.enemy, self.mind, yaw_of(way), accel, top);
        }
    }
}
