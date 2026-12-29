//! UYA's class 5785 (0x1699), Koros's strider (PLAN.md P1.22; `docs/research/enemies.md`,
//! "Class 5785"): a war machine on two legs under a turret, as its update (0x353D78 in
//! Koros's image) runs it, in place of the grunt's notice and states ([`super::grunt`]). The
//! name is ours.
//!
//! In two halves, as the trooper is ([`super::trooper::TopMind`]). It keeps to a path. Seeing
//! prey, it picks a spot near the path within range of it, walks there and fires its two guns
//! in a burst that walks up over its prey, on the way too; or it sends up missiles that come
//! down on marks round its prey ([`super::shot::Lob`]). A big hit makes it flinch, and then
//! it sends up twice as many, faster.
//!
//! Stand-ins: it notices prey near it, not in its level areas; its spots are picked whatever
//! the camera sees; where it is stuck it takes for its spot; its feet hurt where they are
//! halfway through a stride; and each gun turns to its aim at once. Left out: its path's gaps
//! and its jets over them (one of Koros's five and level 6's cross any), the one hidden until
//! its group's alert, and its sounds.

use std::f32::consts::{PI, TAU};

use bevy::math::ops;
use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{self, EnemyMotion, Outcome, Surroundings, TICK, facing, flat, wrap, yaw_of};
use super::def::{HeroHit, ShotDef};
use super::grunt::{self, Grunt, GruntMind, GruntMode, GruntState, Point, Walker};
use super::heavy::hold;
use super::shot::{Lob, LobPrey, ShotMotion};
use super::trooper::{TopHold, TopMind};

/// A strider's own numbers. Speeds are the game's per frame × 60, accelerations × 3600. With
/// its guns down it walks on the grunt's `chase`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Strider {
    /// Calm, it notices prey this near across the ground (pvar +0x268), and this near once it
    /// has lost some ((+0x314 + +0x31C) ÷ 2).
    pub notice: f32,
    pub wary: f32,
    /// Calm, it walks its path there and back (+0x27C), rather than standing.
    pub patrols: bool,
    /// How far off its path its spots may be (+0x304).
    pub side: f32,
    /// Near and far of its guns' spots from its prey (+0x310, +0x314), and of its missiles'
    /// (+0x318, +0x31C).
    pub gun_range: (f32, f32),
    pub missile_range: (f32, f32),
    /// The chance of its missiles where both would do, with its prey nearer than
    /// `missiles_beyond`; farther, always. At none, only a big hit makes it flinch, and it
    /// doesn't send any after (+0x328).
    pub missile_chance: f32,
    pub missiles_beyond: f32,
    /// Between its missiles, at least this long (+0x324).
    pub missile_wait: u32,
    /// With nothing under way it decides this often (+0x330); without prey this many times
    /// over, it calms down (+0x334).
    pub decide_ticks: u32,
    pub give_up: u32,
    /// Its prey staying this near for this long moves it on (+0x278).
    pub crowd: f32,
    pub crowd_ticks: u32,
    /// Walking with its guns up, forward or backward.
    pub guard: Walker,
    pub forward: u8,
    pub backward: u8,
    /// Its turret's turn, °/s² and °/s, and how near its prey's way it fires, degrees.
    pub turret_accel_degrees: f32,
    pub turret_degrees: f32,
    pub aimed_degrees: f32,
    /// Its other sequences: noticing, calming, looking round at its path's end, fighting, its
    /// guns going up, up, firing and going down.
    pub notices: u8,
    pub calms: u8,
    pub look: u8,
    pub fight: u8,
    pub raise: u8,
    pub raised: u8,
    pub fire: u8,
    pub lower: u8,
    /// A burst: aimed this long, then this many pairs, `fire` from this tick over this blend,
    /// each gun firing at its tick, right and left; the wait after it, and the next one's.
    pub aim_ticks: u32,
    pub pairs: (u32, u32),
    pub fire_from: u32,
    pub fire_blend: u32,
    pub gun_ticks: [u32; 2],
    pub muzzles: [Point; 2],
    pub after_ticks: u32,
    pub pause_ticks: (u32, u32),
    /// Its aim runs from `short` before its prey to `past` beyond it over the burst, never
    /// nearer than its own place + `least`, this far over its prey's feet.
    pub short: f32,
    pub past: f32,
    pub least: f32,
    pub aim_height: f32,
    /// Each gun aims this far to its own side of that.
    pub aside: f32,
    /// How far its arms turn from its turret's way: up and down, outward and inward.
    pub arm_degrees: (f32, f32, f32),
    /// Class 0x1738.
    pub shot: ShotDef,
    /// Its missiles: its tubes opening, open, sending them up and closing; the wait open
    /// before and after.
    pub open: u8,
    pub ready: u8,
    pub launch: u8,
    pub close: u8,
    pub ready_ticks: u32,
    /// How many, and how far apart; and after a flinch, its tubes opening this much faster.
    pub missiles: u32,
    pub missile_every: u32,
    pub fury_missiles: (u32, u32),
    pub fury_every: u32,
    pub fury_rate: f32,
    /// Where they leave, right and left, how far forward of up they go and how fast.
    pub tubes: [Point; 2],
    pub tube_degrees: f32,
    /// Class 0x1747.
    pub missile: Lob,
    /// Its feet as it walks: a ball ahead of each.
    pub feet: [Point; 2],
    pub foot_radius: f32,
    pub foot_hit: HeroHit,
    /// Kept where it is this long, it gives its spot up [stand-in: the game's goes over on its
    /// jets].
    pub stuck_ticks: u32,
}

/// What it is on its way to do (pvar +0x36C).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Errand {
    Guns,
    Missiles,
}

/// What a strider keeps beside its legs' and turret's sequences.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct StriderMind {
    pub errand: Option<Errand>,
    /// Its spot, and how far along its path that is.
    pub spot: [f32; 3],
    pub along: f32,
    pub guns_up: bool,
    /// It has lost prey, and notices the next from farther.
    pub wary: bool,
    /// Its missiles follow a flinch: nothing makes it flinch again until they are up.
    pub fury: bool,
    /// Ticks to its next decision, and how many it has made without prey.
    pub decide: u32,
    pub unseen: u32,
    /// Ticks before it may send missiles, and before its next burst.
    pub missiles_in: u32,
    pub pause: u32,
    /// Shots or missiles left, and how many there were.
    pub left: u32,
    pub of: u32,
    /// Ticks to the next missile.
    pub next: u32,
    /// How long its prey has stayed near.
    pub crowded: u32,
    /// Its turret's turn, radians/s.
    pub turn: f32,
    /// While its guns aim, how far each arm, right and left, is turned to its left and up
    /// from its turret's way, radians.
    pub arms: Option<[[f32; 2]; 2]>,
    /// Where it was last tick, and how long it has stayed there while walking.
    pub was: [f32; 3],
    pub stuck: u32,
}

/// Its path: its patrol, end to end.
struct Path<'a>(&'a [Vec3]);

impl Path<'_> {
    fn length(&self) -> f32 {
        self.0.windows(2).map(|leg| leg[0].distance(leg[1])).sum()
    }

    /// The place `along` it.
    fn at(&self, along: f32) -> Vec3 {
        let mut left = along.max(0.0);
        for leg in self.0.windows(2) {
            let length = leg[0].distance(leg[1]);
            if left <= length {
                return leg[0].lerp(leg[1], left / length.max(f32::EPSILON));
            }
            left -= length;
        }
        self.0.last().copied().unwrap_or_default()
    }

    /// How far along it the place nearest `to` across the ground is, and how far off it `to`
    /// is.
    fn nearest(&self, to: Vec3) -> (f32, f32) {
        let mut best = (0.0, f32::MAX);
        let mut before = 0.0;
        for leg in self.0.windows(2) {
            let (line, off) = (flat(leg[1] - leg[0]), flat(to - leg[0]));
            let share = (off.dot(line) / line.length_squared().max(f32::EPSILON)).clamp(0.0, 1.0);
            let apart = (off - line * share).length();
            let length = leg[0].distance(leg[1]);
            if apart < best.1 {
                best = (before + length * share, apart);
            }
            before += length;
        }
        best
    }
}

/// As its set-up leaves it (0x353E20): calm, standing or on its patrol.
pub(super) fn start(enemy: &EnemyMotion, mind: &mut GruntMind, rules: &Grunt, strider: &Strider) {
    mind.strider = Some(StriderMind::default());
    mind.top = Some(TopMind::new(rules.sequences.stand));
    stroll(enemy, mind, rules, strider);
}

/// Calm: along its path, or standing.
fn stroll(enemy: &EnemyMotion, mind: &mut GruntMind, rules: &Grunt, strider: &Strider) {
    mind.enter_mode(GruntMode::Calm);
    if strider.patrols && enemy.patrol.len() > 1 {
        mind.enter(GruntState::Wander);
    } else {
        mind.enter(GruntState::Stand);
        both(mind, rules.sequences.stand, 0, 10);
    }
}

/// Both halves play `sequence` from `from` ticks into it, unless they already do (0x355088);
/// its turret joins its legs in one they do.
fn both(mind: &mut GruntMind, sequence: u8, from: u32, blend: u32) {
    if mind.sequence != sequence {
        mind.play_from(sequence, from, blend);
        turret(mind, sequence, from, blend);
    } else if mind.top.is_some_and(|top| top.sequence != sequence) {
        turret(mind, sequence, mind.sequence_ticks, blend);
    }
}

/// Its turret alone plays it.
fn turret(mind: &mut GruntMind, sequence: u8, from: u32, blend: u32) {
    if let Some(top) = &mut mind.top {
        top.play(sequence, blend);
        top.ticks = from;
    }
}

/// A hit of `grade` (`strider_pre_update`): it is thrown by none, and doesn't turn to the
/// hitter.
pub(super) fn struck(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    strider: &Strider,
    grade: u8,
) {
    let mut own = mind.strider.unwrap_or_default();
    let flinches = grade >= 3 || grade == 2 && strider.missile_chance > 0.0;
    if flinches && mind.state != GruntState::React && !own.fury {
        own = StriderMind {
            guns_up: false,
            errand: None,
            left: 0,
            arms: None,
            ..own
        };
        hold(enemy, mind);
        mind.grade = grade;
        mind.flying = false;
        mind.enter(GruntState::React);
        mind.enter_mode(GruntMode::Reacting);
        both(mind, rules.sequences.hit, 0, 10);
    } else if mind.mode == GruntMode::Calm {
        notice(enemy, mind, strider);
    }
    mind.strider = Some(own);
}

/// Killed: it falls where it stands, then blows up.
pub(super) fn killed(enemy: &mut EnemyMotion, mind: &mut GruntMind) {
    hold(enemy, mind);
    mind.grade = 4;
    mind.flying = false;
    if let Some(own) = &mut mind.strider {
        own.arms = None;
    }
    let sequence = mind.death_sequence;
    both(mind, sequence, 0, 10);
    mind.enter(GruntState::Dead);
}

/// Sub-mode 1: it has noticed something.
fn notice(enemy: &mut EnemyMotion, mind: &mut GruntMind, strider: &Strider) {
    hold(enemy, mind);
    mind.enter_mode(GruntMode::Alerted);
    mind.enter(GruntState::Stand);
    both(mind, strider.notices, 0, 10);
}

/// One tick of what it does, in place of the grunt's notice and states.
#[allow(clippy::too_many_arguments)]
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    strider: &Strider,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) {
    let mut own = mind.strider.unwrap_or_default();
    let sees = brain::prey(enemy, around).is_some();
    let mut its = Its {
        prey: Vec3::from_array(mind.last_seen),
        enemy,
        mind,
        own: &mut own,
        rules,
        strider,
        around,
        rng,
        sees,
    };
    its.count();
    its.act(outcome);
    let was = its.enemy.position.to_array();
    own.was = was;
    if let Some(top) = &mut mind.top {
        top.hold = TopHold::Waist;
        top.tick(&rules.sequences.ticks);
    }
    mind.strider = Some(own);
}

struct Its<'a, 'b> {
    enemy: &'a mut EnemyMotion,
    mind: &'a mut GruntMind,
    own: &'a mut StriderMind,
    rules: &'a Grunt,
    strider: &'a Strider,
    around: &'a Surroundings<'b>,
    rng: &'a mut SimRng,
    /// Its prey's feet, where it last saw it.
    prey: Vec3,
    sees: bool,
}

impl Its<'_, '_> {
    /// Its timers, a tick (`strider_pre_update`).
    fn count(&mut self) {
        self.own.missiles_in = self.own.missiles_in.saturating_sub(1);
        self.own.pause = self.own.pause.saturating_sub(1);
        self.own.crowded = if self.sees && self.off(self.prey) < self.strider.crowd {
            self.own.crowded + 1
        } else {
            0
        };
    }

    /// How far `at` is across the ground.
    fn off(&self, at: Vec3) -> f32 {
        flat(at - self.enemy.position).length()
    }

    /// Its path, if it has one.
    fn path(&self) -> Option<Path<'_>> {
        (self.enemy.patrol.len() > 1).then_some(Path(&self.enemy.patrol))
    }

    fn act(&mut self, outcome: &mut Outcome) {
        let ended = grunt::sequence_ends(self.mind, self.rules);
        let strider = self.strider;
        match self.mind.state {
            GruntState::Stand | GruntState::Wander if self.mind.mode == GruntMode::Calm => {
                self.calmly(ended);
            }
            // Sub-modes 1 and 2: noticing, or calming.
            GruntState::Stand => {
                hold(self.enemy, self.mind);
                self.rest();
                if ended && self.mind.sequence == strider.calms {
                    stroll(self.enemy, self.mind, self.rules, strider);
                } else if ended {
                    self.stand();
                }
            }
            // States 1, 0x16 and 0x1D, after 0x14's wait.
            GruntState::Hover => {
                hold(self.enemy, self.mind);
                if self.own.guns_up {
                    if self.moves_on() {
                        return;
                    }
                    self.aim();
                } else {
                    self.rest();
                }
                self.own.decide = self.own.decide.saturating_sub(1);
                if self.own.decide == 0 {
                    self.own.decide = strider.decide_ticks;
                    self.decide();
                }
            }
            // States 0xB and 0x11.
            GruntState::Aim => {
                hold(self.enemy, self.mind);
                self.aim_turret();
                if ended {
                    self.own.guns_up = true;
                    both(self.mind, strider.raised, 0, 10);
                    self.set_out();
                }
            }
            // State 0xC.
            GruntState::Lower => {
                hold(self.enemy, self.mind);
                self.rest();
                if ended {
                    self.own.guns_up = false;
                    both(self.mind, strider.fight, 0, 10);
                    self.set_out();
                }
            }
            // States 3 and 4.
            GruntState::Strafe => {
                let on = self.walk(outcome);
                self.fire_walking(on, outcome);
            }
            // State 0x12.
            GruntState::Aimed => {
                hold(self.enemy, self.mind);
                if self.moves_on() {
                    return;
                }
                let on = self.aim();
                if self.firing() {
                    self.mind.enter(GruntState::Fire);
                } else if on && self.own.pause == 0 && self.mind.state_ticks >= strider.aim_ticks {
                    self.burst();
                    self.mind.enter(GruntState::Fire);
                }
            }
            // State 0x13.
            GruntState::Fire => {
                hold(self.enemy, self.mind);
                if self.moves_on() {
                    return;
                }
                self.aim();
                if self.shoot(outcome) {
                    self.mind.enter(GruntState::Hover);
                    both(self.mind, strider.raised, 0, 10);
                    self.own.decide = strider.after_ticks;
                }
            }
            // States 0x17 to 0x19.
            GruntState::Brace => {
                hold(self.enemy, self.mind);
                self.aim_turret();
                if self.mind.sequence == strider.open {
                    if ended {
                        both(self.mind, strider.ready, 0, 10);
                        self.own.next = strider.ready_ticks;
                        if self.own.fury {
                            self.send_up();
                        }
                    }
                } else {
                    self.own.next = self.own.next.saturating_sub(1);
                    if self.own.next == 0 {
                        self.send_up();
                    }
                }
            }
            // State 0x1A.
            GruntState::Launch => {
                hold(self.enemy, self.mind);
                self.launch(outcome);
            }
            // States 0x1B and 0x1C.
            GruntState::Settle => {
                hold(self.enemy, self.mind);
                if self.mind.sequence == strider.close {
                    if ended {
                        self.own.missiles_in = strider.missile_wait;
                        self.own.decide = 0;
                        self.stand();
                    }
                } else if self.mind.state_ticks >= strider.ready_ticks {
                    both(self.mind, strider.close, 0, 10);
                }
            }
            // States 0xD and 0x1E.
            GruntState::React => {
                self.rest();
                if ended {
                    self.mind.enter_mode(GruntMode::Fighting);
                    if self.sees && strider.missile_chance > 0.0 {
                        self.own.fury = true;
                        self.open();
                    } else {
                        self.stand();
                    }
                }
            }
            // A state it hasn't got.
            _ => stroll(self.enemy, self.mind, self.rules, strider),
        }
    }

    /// Sub-modes 0 and 4: standing, or on its patrol, until prey comes near.
    fn calmly(&mut self, ended: bool) {
        let strider = self.strider;
        let near = if self.own.wary {
            strider.wary
        } else {
            strider.notice
        };
        // Calmed by a gun, it drops whatever it was at.
        *self.own = StriderMind {
            wary: self.own.wary,
            missiles_in: self.own.missiles_in,
            turn: self.own.turn,
            ..default()
        };
        self.rest();
        if self.sees && self.off(self.prey) < near {
            notice(self.enemy, self.mind, strider);
            return;
        }
        let patrols = strider.patrols && self.enemy.patrol.len() > 1;
        if self.mind.state == GruntState::Wander && !patrols {
            stroll(self.enemy, self.mind, self.rules, strider);
        }
        let Some(to) = self.path().map(|path| {
            let last = path.0.len() - 1;
            path.0[self.enemy.next_point.min(last)]
        }) else {
            hold(self.enemy, self.mind);
            return;
        };
        if self.mind.state == GruntState::Stand {
            hold(self.enemy, self.mind);
            // Its look round over, back along its path.
            if self.mind.sequence == strider.look && ended {
                self.mind.enter(GruntState::Wander);
            }
            return;
        }
        both(self.mind, strider.forward, 0, 10);
        self.stride(&strider.guard, to, false);
        if self.off(to) > strider.guard.arrive.max(0.5) {
            return;
        }
        let last = if self.mind.back {
            0
        } else {
            self.enemy.patrol.len() - 1
        };
        if self.enemy.next_point != last {
            self.enemy.next_point = if self.mind.back {
                self.enemy.next_point.saturating_sub(1)
            } else {
                self.enemy.next_point + 1
            };
            return;
        }
        self.mind.back = !self.mind.back;
        self.mind.enter(GruntState::Stand);
        both(self.mind, strider.look, 0, 10);
    }

    /// Fighting, with nothing under way.
    fn stand(&mut self) {
        self.mind.enter_mode(GruntMode::Fighting);
        self.mind.enter(GruntState::Hover);
        self.own.errand = None;
        let sequence = if self.own.guns_up {
            self.strider.raised
        } else {
            self.strider.fight
        };
        both(self.mind, sequence, 0, 10);
    }

    /// `strider_decide`: guns or missiles, or calm again.
    fn decide(&mut self) {
        let strider = self.strider;
        let off = self.off(self.prey);
        let from_path = self.path().map_or(off, |path| path.nearest(self.prey).1);
        let far = strider.missile_range.1;
        if !self.sees || from_path > far + strider.side {
            self.own.unseen += 1;
            if self.own.unseen >= strider.give_up {
                self.own.unseen = 0;
                self.own.wary = true;
                self.own.guns_up = false;
                self.own.arms = None;
                self.mind.enter_mode(GruntMode::Alerted);
                self.mind.enter(GruntState::Stand);
                both(self.mind, strider.calms, 0, 10);
            }
            return;
        }
        self.own.unseen = 0;
        let missiles = if off > far {
            from_path >= strider.gun_range.1 + strider.side || self.may_launch(false)
        } else {
            self.may_launch(true)
        };
        self.go_for(if missiles {
            Errand::Missiles
        } else {
            Errand::Guns
        });
    }

    /// `strider_missiles_allowed`: time enough since the last, open sky over its prey, the
    /// chance, and, `ranged`, its prey neither too near nor too far.
    fn may_launch(&mut self, ranged: bool) -> bool {
        let strider = self.strider;
        let off = self.off(self.prey);
        let (near, far) = strider.missile_range;
        if !self.sees || self.own.missiles_in > 0 || ranged && !(near..=far).contains(&off) {
            return false;
        }
        if off < strider.missiles_beyond && self.rng.unit_f32() > strider.missile_chance {
            return false;
        }
        strider.missile.open_sky(self.prey, self.around.world)
    }

    /// Its prey has stayed near while it aims or fires: it goes elsewhere (0x35AEB8).
    fn moves_on(&mut self) -> bool {
        if self.own.crowded < self.strider.crowd_ticks || self.firing() {
            return false;
        }
        self.own.crowded = 0;
        let missiles = self.may_launch(false) && self.rng.unit_f32() < 0.5;
        self.go_for(if missiles {
            Errand::Missiles
        } else {
            Errand::Guns
        });
        true
    }

    /// Off to a spot for `errand`, or at it where it stands, without a path (0x358A48,
    /// 0x358D60).
    fn go_for(&mut self, errand: Errand) {
        self.own.errand = Some(errand);
        self.own.stuck = 0;
        let here = (self.own.along, self.enemy.position);
        let (along, spot) = self.pick_spot(errand).unwrap_or(here);
        self.own.along = along;
        self.own.spot = spot.to_array();
        self.set_out();
    }

    /// Of five random spots near its path within its errand's range of its prey, the best.
    fn pick_spot(&mut self, errand: Errand) -> Option<(f32, Vec3)> {
        let strider = self.strider;
        let ((near, far), apart) = match errand {
            Errand::Guns => (strider.gun_range, 5.0),
            Errand::Missiles => (strider.missile_range, 16.0),
        };
        let prey = self.prey;
        // The part of its path within range, or, with none, the place nearest to it.
        let (length, stretch) = {
            let path = self.path()?;
            let length = path.length();
            let off = |along: f32| {
                let off = flat(path.at(along) - prey).length();
                (near - off).max(off - far).max(0.0)
            };
            let steps = length.ceil() as u32;
            let every = length / steps.max(1) as f32;
            let places: Vec<f32> = (0..=steps).map(|step| step as f32 * every).collect();
            let least = places.iter().map(|at| off(*at)).fold(f32::MAX, f32::min);
            let stretch: Vec<f32> = places
                .into_iter()
                .filter(|at| off(*at) <= least + 1e-3)
                .collect();
            (length, stretch)
        };
        let mut best: Option<(u32, f32, Vec3)> = None;
        for _ in 0..5 {
            let place = stretch[self.rng.below(stretch.len() as u32) as usize];
            let along = (place + self.rng.range_f32(-0.5, 0.5)).clamp(0.0, length);
            let side = self.rng.range_f32(-strider.side, strider.side);
            let path = self.path()?;
            let on = path.at(along);
            let way = flat(path.at(along + 0.5) - path.at(along - 0.5)).normalize_or_zero();
            let mut spot = on + Vec3::new(-way.z, 0.0, way.x) * side;
            // Off its path into its prey's face, or out of range: on its path instead.
            if !(near..=far).contains(&flat(spot - prey).length()) {
                spot = on;
            }
            let mut score = 0;
            if errand == Errand::Guns && self.clear(spot) {
                score += 300;
            }
            if self.off(spot) > apart {
                score += 150;
            }
            if best.is_none_or(|(most, ..)| score > most) {
                best = Some((score, along, spot));
            }
        }
        best.map(|(_, along, spot)| (along, spot))
    }

    /// Whether nothing solid is between 5 u over `spot` and its prey.
    fn clear(&self, spot: Vec3) -> bool {
        let from = spot + Vec3::Y * 5.0;
        let to = self.around.hero_shape.centre(self.prey);
        self.around.world.cast_ray(from, to - from).is_none()
    }

    /// State 3: its guns up for its guns and down for its missiles, then on its way.
    fn set_out(&mut self) {
        let strider = self.strider;
        let there = self.off(Vec3::from_array(self.own.spot)) <= strider.guard.arrive;
        match self.own.errand {
            None => self.stand(),
            Some(Errand::Missiles) if self.own.guns_up => {
                self.own.arms = None;
                self.own.left = 0;
                self.mind.enter(GruntState::Lower);
                both(self.mind, strider.lower, 0, 10);
            }
            Some(Errand::Guns) if !self.own.guns_up => self.raise(),
            Some(_) if there => self.arrive(),
            Some(_) => self.mind.enter(GruntState::Strafe),
        }
    }

    fn raise(&mut self) {
        self.mind.enter(GruntState::Aim);
        both(self.mind, self.strider.raise, 0, 10);
    }

    /// State 0xF: at its spot.
    fn arrive(&mut self) {
        let strider = self.strider;
        hold(self.enemy, self.mind);
        // Its spot is where it is, so that raising its guns doesn't send it off again.
        self.own.spot = self.enemy.position.to_array();
        let errand = self.own.errand.unwrap_or(Errand::Guns);
        if errand == Errand::Missiles && self.off(self.prey) >= strider.missile_range.0 * 0.75 {
            self.own.errand = None;
            self.own.guns_up = false;
            self.own.arms = None;
            self.open();
        } else if self.own.guns_up {
            self.own.errand = None;
            self.mind.enter(GruntState::Aimed);
            let (sequence, ticks) = self
                .mind
                .top
                .filter(|_| self.firing())
                .map_or((strider.raised, 0), |top| (top.sequence, top.ticks));
            // Its legs join in its turret's burst.
            if self.firing() {
                self.mind.play_from(sequence, ticks, 10);
            } else {
                both(self.mind, sequence, 0, 10);
            }
        } else {
            self.own.errand = Some(Errand::Guns);
            self.raise();
        }
    }

    /// State 4: along its path to its spot, hurting underfoot; whether its turret is on its
    /// prey.
    fn walk(&mut self, outcome: &mut Outcome) -> bool {
        let strider = self.strider;
        let spot = Vec3::from_array(self.own.spot);
        let to = match self.path() {
            Some(path) => {
                let here = path.nearest(self.enemy.position).0;
                let left = self.own.along - here;
                let on = path.at(here + left.clamp(-5.0, 5.0));
                spot.lerp(on, ((left.abs() - 10.0) / 10.0).clamp(0.0, 1.0))
            }
            None => spot,
        };
        let (mut back, mut on) = (false, false);
        let walker = if self.own.guns_up {
            // Forward toward its prey and backward from it, easing between.
            let way = flat(to - self.enemy.position).normalize_or_zero();
            let toward = way.dot(flat(self.prey - self.enemy.position).normalize_or_zero());
            back = if self.mind.sequence == strider.backward {
                toward <= 0.1
            } else if self.mind.sequence == strider.forward {
                toward < -0.2
            } else {
                toward < 0.2
            };
            let sequence = if back {
                strider.backward
            } else {
                strider.forward
            };
            // Its legs alone; from one to the other at the same stride.
            if self.mind.sequence != sequence {
                let from = if [strider.forward, strider.backward].contains(&self.mind.sequence) {
                    self.mind.sequence_ticks
                } else {
                    0
                };
                self.mind.play_from(sequence, from, 10);
            }
            on = self.aim();
            strider.guard
        } else {
            both(self.mind, self.rules.sequences.run, 0, 10);
            self.rest();
            self.rules.chase
        };
        self.stride(&walker, to, back);
        self.tread(outcome);

        let moved = self.off(Vec3::from_array(self.own.was));
        self.own.stuck = if moved < 0.01 { self.own.stuck + 1 } else { 0 };
        // Turning on the spot isn't being stuck.
        let stuck = self.own.stuck > strider.stuck_ticks && self.mind.turn == 0.0;
        if self.off(spot) <= walker.arrive.max(0.5) || stuck {
            self.arrive();
        }
        on
    }

    /// A step toward `to` on `walker`: turning to it, or away from it to go `back`, and
    /// moving once it faces that way.
    fn stride(&mut self, walker: &Walker, to: Vec3, back: bool) {
        let way = flat(to - self.enemy.position);
        if way.length() < 1e-4 {
            grunt::brake(self.enemy, self.mind, walker);
            return;
        }
        let turned = if back { PI } else { 0.0 };
        let heading = yaw_of(way);
        let (accel, top) = (walker.turn_accel_degrees, walker.turn_degrees);
        grunt::turn(self.enemy, self.mind, wrap(heading + turned), accel, top);
        let along = wrap(self.enemy.yaw + turned);
        let faces = wrap(heading - along).abs() <= walker.facing_degrees.to_radians();
        let wanted = if faces {
            walker
                .speed
                .min(ops::sqrt(2.0 * walker.accel * way.length()))
        } else {
            0.0
        };
        let step = walker.accel * TICK;
        self.mind.speed += (wanted - self.mind.speed).clamp(-step, step);
        let across = facing(along) * self.mind.speed;
        self.enemy.velocity = Vec3::new(across.x, self.enemy.velocity.y, across.z);
    }

    /// `strider_step_hurts`: its feet, once each time round its walk.
    fn tread(&mut self, outcome: &mut Outcome) {
        if self.mind.sequence_ticks == 0 && self.mind.blend_left == 0 {
            self.enemy.hit_players = 0;
            self.enemy.hit_foe = false;
        }
        for foot in self.strider.feet {
            let ball = foot.on(self.enemy, self.mind.size);
            let (radius, hit) = (self.strider.foot_radius, &self.strider.foot_hit);
            grunt::strike(self.enemy, ball, radius, hit, self.around, outcome);
        }
    }

    /// Its bursts on the way to its guns' spot, its turret alone, once that is `on` its prey.
    fn fire_walking(&mut self, on: bool, outcome: &mut Outcome) {
        if self.mind.state != GruntState::Strafe || !self.own.guns_up {
            return;
        }
        if self.firing() {
            if self.shoot(outcome) {
                turret(self.mind, self.strider.raised, 0, 10);
            }
        } else if on && self.own.pause == 0 && self.sees {
            self.start_burst();
            turret(
                self.mind,
                self.strider.fire,
                self.strider.fire_from,
                self.strider.fire_blend,
            );
        }
    }

    /// Whether its turret is in a burst.
    fn firing(&self) -> bool {
        self.mind
            .top
            .is_some_and(|top| top.sequence == self.strider.fire)
    }

    /// A burst standing, its legs with it.
    fn burst(&mut self) {
        self.start_burst();
        let strider = self.strider;
        both(
            self.mind,
            strider.fire,
            strider.fire_from,
            strider.fire_blend,
        );
    }

    fn start_burst(&mut self) {
        let pairs = brain::between(self.rng, self.strider.pairs);
        self.own.left = pairs * 2;
        self.own.of = pairs * 2;
    }

    /// `strider_burst_frame`: a shot from each gun at its tick; whether the burst is over.
    fn shoot(&mut self, outcome: &mut Outcome) -> bool {
        let strider = self.strider;
        let Some(top) = self.mind.top.filter(|top| top.blend_left == 0) else {
            return false;
        };
        let Some(arm) = strider.gun_ticks.iter().position(|at| *at == top.ticks) else {
            return false;
        };
        if self.own.left == 0 {
            self.own.pause = brain::between(self.rng, strider.pause_ticks);
            return true;
        }
        outcome.shots.push(self.shot(arm));
        self.own.left -= 1;
        false
    }

    /// Where its guns point now: from short of its prey to past it over a burst.
    fn target(&self) -> Vec3 {
        let strider = self.strider;
        let way = flat(self.prey - self.enemy.position);
        let off = way.length();
        let from = (strider.least - off).max(-strider.short);
        let gone = if self.own.left > 0 {
            1.0 - self.own.left as f32 / self.own.of.max(1) as f32
        } else {
            0.0
        };
        let by = from + (strider.past - from) * gone;
        self.prey + way.normalize_or_zero() * by + Vec3::Y * strider.aim_height
    }

    /// Which way its turret faces.
    fn turret_yaw(&self) -> f32 {
        self.enemy.yaw + self.mind.top.map_or(0.0, |top| top.yaw)
    }

    /// Where its right (0) or left (1) gun's muzzle is.
    fn muzzle(&self, arm: usize) -> Vec3 {
        self.strider.muzzles[arm].turned(self.enemy, self.mind.size, self.turret_yaw())
    }

    /// How far its right or left arm turns to its aim (`strider_aim_arm`): to its left and
    /// up, no farther than it goes.
    fn arm(&self, arm: usize) -> [f32; 2] {
        let (up, out, inward) = self.strider.arm_degrees;
        // Outward is to the left for the left arm.
        let (left, right, side) = if arm == 0 {
            (inward, out, 1.0)
        } else {
            (out, inward, -1.0)
        };
        let ahead = facing(self.turret_yaw());
        let aside = Vec3::new(-ahead.z, 0.0, ahead.x) * side * self.strider.aside;
        let way = self.target() + aside - self.muzzle(arm);
        let across = wrap(yaw_of(way) - self.turret_yaw());
        let pitch = ops::atan2(way.y, flat(way).length());
        [
            across.clamp(-right.to_radians(), left.to_radians()),
            pitch.clamp(-up.to_radians(), up.to_radians()),
        ]
    }

    /// A shot from its right or left gun, the way its arm points.
    fn shot(&self, arm: usize) -> ShotMotion {
        let [across, pitch] = self.arm(arm);
        let ahead = facing(self.turret_yaw() + across);
        let way = ahead * ops::cos(pitch) + Vec3::Y * ops::sin(pitch);
        let shot = &self.strider.shot;
        ShotMotion::new(self.muzzle(arm), way * shot.speed, shot)
    }

    /// `strider_aim`: its turret and guns to its prey; whether it is on it.
    fn aim(&mut self) -> bool {
        self.own.arms = Some([self.arm(0), self.arm(1)]);
        self.aim_turret()
    }

    fn aim_turret(&mut self) -> bool {
        let way = flat(self.prey - self.enemy.position);
        let to = if way.length() > 1e-4 {
            wrap(yaw_of(way) - self.enemy.yaw)
        } else {
            0.0
        };
        self.turn_turret(to)
    }

    /// Its turret back to its legs' way, its arms at rest (0x3548B8).
    fn rest(&mut self) {
        self.own.arms = None;
        self.turn_turret(0.0);
    }

    fn turn_turret(&mut self, to: f32) -> bool {
        let Some(top) = &mut self.mind.top else {
            return true;
        };
        let accel = self.strider.turret_accel_degrees.to_radians();
        let most = self.strider.turret_degrees.to_radians();
        let left = wrap(to - top.yaw);
        let wanted = left.signum() * most.min(ops::sqrt(2.0 * accel * left.abs()));
        self.own.turn += (wanted - self.own.turn).clamp(-accel * TICK, accel * TICK);
        let by = self.own.turn * TICK;
        if by.abs() >= left.abs() {
            top.yaw = wrap(to);
            self.own.turn = 0.0;
        } else {
            top.yaw = wrap(top.yaw + by);
        }
        wrap(to - top.yaw).abs() < self.strider.aimed_degrees.to_radians()
    }

    /// States 0x17 and 0x18: its tubes open.
    fn open(&mut self) {
        self.mind.enter(GruntState::Brace);
        both(self.mind, self.strider.open, 0, 10);
        if self.own.fury {
            self.mind.rate = self.strider.fury_rate;
            if let Some(top) = &mut self.mind.top {
                top.rate = self.strider.fury_rate;
            }
        }
    }

    /// State 0x1A's start (0x355D38).
    fn send_up(&mut self) {
        let strider = self.strider;
        self.own.left = if self.own.fury {
            brain::between(self.rng, strider.fury_missiles) * 2
        } else {
            strider.missiles
        };
        self.own.of = self.own.left;
        self.own.next = strider.missile_every;
        self.mind.enter(GruntState::Launch);
        both(self.mind, strider.launch, 0, 10);
    }

    /// A missile from each tube in turn (`strider_launch_missile`).
    fn launch(&mut self, outcome: &mut Outcome) {
        let strider = self.strider;
        if self.own.left == 0 {
            self.own.fury = false;
            self.mind.enter(GruntState::Settle);
            both(self.mind, strider.ready, 0, 10);
            return;
        }
        self.own.next = self.own.next.saturating_sub(1);
        if self.own.next > 0 {
            return;
        }
        self.own.next = if self.own.fury {
            strider.fury_every
        } else {
            strider.missile_every
        };
        let tube = ((self.own.of - self.own.left) % 2) as usize;
        let yaw = self.turret_yaw();
        let from = strider.tubes[tube].turned(self.enemy, self.mind.size, yaw);
        let lean = strider.tube_degrees.to_radians();
        let way = facing(yaw) * ops::sin(lean) + Vec3::Y * ops::cos(lean);
        // Every fourth, counted from the last, comes down on its prey itself.
        let exact = (self.own.left - 1).is_multiple_of(4);
        let turn = self.rng.range_f32(0.0, TAU);
        outcome.shots.push(ShotMotion::lob(
            from,
            way,
            &strider.missile,
            self.around.me,
            LobPrey {
                player: self.enemy.target,
                foe: self.enemy.foe,
            },
            self.prey,
            exact,
            turn,
        ));
        self.own.left -= 1;
    }
}
