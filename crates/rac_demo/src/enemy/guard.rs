//! UYA's class 6840 (0x1AB8), Qwark's Hideout's hover guard (PLAN.md P1.22;
//! `docs/research/enemies.md`, "Class 6840"): a robot in Captain Qwark's likeness on a jet, a gun for each hand, as
//! its update (0x3AE060 in Qwark's Hideout's image) runs it, in place of the grunt's notice
//! and states ([`super::grunt`]). The name is ours.
//!
//! Seeing prey, or one of its squad ([`EnemyMotion::calls`]) doing so, it goes to its place,
//! aims, and fires six shots once its squad's turn comes round to it. Prey that comes close
//! it goes for and swipes at. It loses a piece of its body for each part of its health, and
//! about one in three killed goes on as a torso, dragging itself at its prey on its arms.
//!
//! Stand-ins: what it sees is prey within its sight, not its level areas (pvars +0x350,
//! +0x358); it goes straight, not round what is in its way; and those waiting for another's
//! death (+0x37C) come in as the drone's reserves do. Left out: the two that go back and
//! forth on a path (states 0xF and 0x10), its laugh when a shot of its own hits, the glass it
//! breaks (class 0x1CB7), its lean, its pieces' flight, its glow and its voice.

use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{self, EnemyMotion, Outcome, Surroundings, TICK, flat, wrap, yaw_of};
use super::def::{HeroHit, ShotDef};
use super::drone::slide;
use super::grunt::{self, Grunt, GruntMind, GruntMode, GruntState, Point, Walker, along};
use super::heavy::{go, hold};
use super::shot::ShotMotion;

/// A hover guard's own numbers. Speeds are the game's per frame × 60, accelerations × 3600.
/// It goes on the grunt's `chase`, whichever way it faces, and swipes with its `swing`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Guard {
    pub starts: Starts,
    /// How many of its patrol's last points are its places to fire from (its area's,
    /// pvar +0x36C); those before them are its way in (+0x364).
    pub places: u8,
    /// Without places, it keeps the one where its way in ended (+0x374), rather than going
    /// at its prey.
    pub keeps: bool,
    /// Idle, it looks round (sequence 1) one time in this many.
    pub look_one_in: u32,
    /// Asleep, this sequence; waking, this one at `wake_rate`.
    pub asleep: u8,
    pub wake: u8,
    pub wake_rate: f32,
    pub pop: Pop,
    /// Its turn to its prey (`spring_angle`), and its quicker one as it aims.
    pub turn: Spring,
    pub quick: Spring,
    /// At its place within this.
    pub arrived: f32,
    /// Aiming (state 0x14): this sequence, or `raised` with something within 3 u ahead of it
    /// at `line` up; from that it lowers itself at `lower_rate` before it fires.
    pub aim: u8,
    pub raised: u8,
    pub line: f32,
    pub lower_rate: f32,
    /// Firing (state 0x17): this sequence `volleys` times at `fire_rate`, a shot at each of
    /// `guns`; then `aim` at the same rate, and `rest` (0x1A), from which on it waits
    /// `cooldown` before its next turn.
    pub fire: u8,
    pub fire_rate: f32,
    pub volleys: u8,
    pub guns: [(u32, Point); 2],
    pub rest: u8,
    pub cooldown: u32,
    pub shot: ShotDef,
    /// A shot starts this far on its way; one in `stray_one_in` goes `stray` off across and
    /// ahead, either way.
    pub muzzle: f32,
    pub stray_one_in: u32,
    pub stray: (f32, f32),
    /// Prey within `near` across the ground, and this far from 1 u over its feet: it goes
    /// for it (0x13) and swipes (0x19), its ball on this way until the last's tick.
    pub near: f32,
    pub near_height: f32,
    pub swipe: [(u32, Point); 6],
    /// Losing its prey, it stays alert this long.
    pub alert_ticks: u32,
    /// The share of its health that takes a piece.
    pub piece: f32,
    pub torso: Torso,
}

/// How it starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Starts {
    Idle,
    /// Pvar +0x3AA.
    Asleep,
    /// Under the ground, out of sight (+0x3A8).
    Under,
}

/// Coming up from under the ground (states 9 to 0xB): from `depth` down, gathering `accel`
/// for `ticks`; then up at `up` and down by `down` to its place (sequence `leap`), and
/// `land`. The game's heights are `accel` × t² and `up` × t − `down` × t².
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Pop {
    pub depth: f32,
    pub accel: f32,
    pub ticks: u32,
    pub up: f32,
    pub down: f32,
    pub leap: u8,
    pub land: u8,
}

/// A turn by a spring (`spring_rate_step`): its rate gains `gain` of what is left and loses
/// `damping` of itself a tick, up to `top_degrees` a second and never past its goal.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Spring {
    pub gain: f32,
    pub damping: f32,
    pub top_degrees: f32,
}

/// What is left of it (sub-mode 5).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Torso {
    /// How many in a hundred of those killed go on as one, with this share of their health.
    pub percent: u32,
    pub health: f32,
    /// How high its middle is, where it is hit and aimed at.
    pub middle: f32,
    /// Falling (0x1E), waiting for prey (0x1F) at `wait_rate`, going at it (0x20) on
    /// `walker`, and swiping with its left hand (0x21).
    pub fall: u8,
    pub wait: u8,
    pub wait_rate: f32,
    pub go: u8,
    pub walker: Walker,
    /// It swipes with its prey this near across the ground, and nothing within 3 u ahead of
    /// it at `line` up.
    pub near: f32,
    pub line: f32,
    pub swipe: u8,
    pub path: [(u32, Point); 6],
    pub radius: f32,
    pub hit: HeroHit,
}

/// Its body whole, and as a torso: which of its model's bangles show (moby +0x7C).
pub(super) const WHOLE: u16 = 0x1EFF;
const TORSO: u16 = 0x0701;
/// What each piece takes with it; without the first, what was under it shows (bit 8).
const PIECES: [u16; 6] = [1 << 1, 1 << 2 | 1 << 3, 1 << 4, 1 << 5, 1 << 6, 1 << 7];
const UNDER_FIRST: u16 = 1 << 8;

/// What a hover guard keeps beside the grunt's mind.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GuardMind {
    /// The damage it has taken, and the order its pieces go in.
    pub taken: f32,
    pub order: [u8; 6],
    /// Pieces gone.
    pub lost: u8,
    /// Once killed it goes on as a torso; and it is one.
    pub lives_on: bool,
    pub torso: bool,
    /// Hit, and not yet woken by it.
    pub hit: bool,
    /// Ticks before it may take its turn again.
    pub cool: u32,
    /// The place it keeps, once it has one, and which of its places that is.
    pub post: Option<[f32; 3]>,
    pub place: Option<u8>,
}

impl GuardMind {
    /// Which of its model's bangles show.
    pub fn shown(&self) -> u16 {
        if self.torso {
            return TORSO;
        }
        let gone = self.order.iter().take(self.lost.into());
        gone.fold(WHOLE, |shown, &piece| {
            let under = if piece == 0 { UNDER_FIRST } else { 0 };
            shown & !PIECES[usize::from(piece) % PIECES.len()] | under
        })
    }
}

/// As its set-up leaves it (0x3AFAE0).
pub(super) fn start(mind: &mut GruntMind, rules: &Grunt, guard: &Guard, rng: &mut SimRng) {
    let mut order = [0, 1, 2, 3, 4, 5];
    for last in (1..order.len()).rev() {
        order.swap(last, rng.below(last as u32 + 1) as usize);
    }
    mind.guard = Some(GuardMind {
        taken: 0.0,
        order,
        lost: 0,
        lives_on: rng.below(100) < guard.torso.percent,
        torso: false,
        hit: false,
        cool: 0,
        post: None,
        place: None,
    });
    let (state, sequence) = match guard.starts {
        Starts::Idle => (GruntState::Stand, rules.sequences.stand),
        Starts::Asleep => (GruntState::Sit, guard.asleep),
        Starts::Under => (GruntState::Buried, guard.wake),
    };
    mind.enter(state);
    mind.play(sequence, 0, true);
}

/// In for one of its squad that died (state 2): up and looking for who did it.
pub(super) fn relieve(mind: &mut GruntMind, rules: &Grunt, guard: &Guard) {
    alert(mind, rules, guard);
}

/// Hit for `damage`, of its `most` health: it wakes, and loses its pieces (0x3B0FB8). True if
/// it takes the hit in its stride.
pub(super) fn struck(own: &mut GuardMind, guard: &Guard, damage: f32, most: f32) -> bool {
    own.hit = true;
    own.taken += damage;
    let lost = (own.taken / (guard.piece * most).max(f32::EPSILON)) as u8;
    own.lost = own.lost.max(lost.min(PIECES.len() as u8));
    own.torso
}

/// Killed, whether it goes on as a torso (0x3B1070), and as what.
pub(super) fn goes_on<'a>(mind: &mut GruntMind, guard: &'a Guard) -> Option<&'a Torso> {
    let own = mind.guard.as_mut()?;
    if own.torso || !own.lives_on {
        return None;
    }
    own.torso = true;
    mind.flying = false;
    mind.enter_mode(GruntMode::Fighting);
    mind.enter(GruntState::TorsoFall);
    mind.play(guard.torso.fall, 10, true);
    mind.speed = 0.0;
    Some(&guard.torso)
}

/// One tick of what it does, in place of the grunt's notice and states.
#[allow(clippy::too_many_arguments)]
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    guard: &Guard,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) {
    let Some(mut own) = mind.guard else {
        start(mind, rules, guard, rng);
        return;
    };
    let ended = grunt::sequence_ends(mind, rules);
    let sees = brain::prey(enemy, around).is_some();
    own.cool = own.cool.saturating_sub(1);
    if own.torso {
        mind.guard = Some(own);
        as_torso(enemy, mind, rules, guard, around, outcome, ended, sees);
        return;
    }
    let called =
        std::mem::take(&mut own.hit) || brain::mates(enemy, around).any(|mate| mate.alarmed);

    // Sub-mode 2's rules: prey close by, and turning to its prey whatever it is doing.
    if mind.mode == GruntMode::Fighting {
        let busy = matches!(
            mind.state,
            GruntState::Chase | GruntState::Swing | GruntState::Rise | GruntState::React
        );
        if !sees {
            // It goes on with what it is at, and is alert after.
            mind.enter_mode(GruntMode::Alerted);
        } else if !busy && near(enemy, mind, guard, guard.near) {
            pursue(mind, rules);
        }
        face(enemy, mind, &guard.turn);
    } else if mind.mode == GruntMode::Alerted && sees {
        mind.enter_mode(GruntMode::Fighting);
        if matches!(mind.state, GruntState::Stand) {
            set_out(enemy, mind, &mut own, rules, guard);
        }
    }

    match mind.state {
        // States 1 and 6.
        GruntState::Stand => {
            slow(enemy, mind);
            let [look, _] = rules.sequences.idle;
            if mind.mode == GruntMode::Alerted {
                if mind.alert == 0 {
                    rest(mind, rules, guard);
                }
            } else if sees {
                mind.enter_mode(GruntMode::Fighting);
                set_out(enemy, mind, &mut own, rules, guard);
            } else if called {
                alert(mind, rules, guard);
            } else if ended {
                let looks = rng.below(guard.look_one_in.max(1)) == 0;
                let next = if looks { look } else { rules.sequences.stand };
                mind.play(next, 0, true);
            }
        }
        // State 4, and waking (8).
        GruntState::Sit => {
            slow(enemy, mind);
            if mind.sequence == guard.wake {
                if ended {
                    up(enemy, mind, &mut own, rules, guard, sees);
                }
            } else if sees || called {
                mind.play(guard.wake, 0, true);
                mind.rate = guard.wake_rate;
            }
        }
        // State 5.
        GruntState::Buried => {
            hold(enemy, mind);
            if sees || called {
                mind.enter(GruntState::Rise);
                pop(enemy, mind, &guard.pop, ended);
            }
        }
        GruntState::Rise => {
            if pop(enemy, mind, &guard.pop, ended) {
                up(enemy, mind, &mut own, rules, guard, sees);
            }
        }
        // States 0xD, 0x11 and 0x12.
        GruntState::Strafe => {
            let to = Vec3::from_array(mind.point);
            slide(enemy, mind, &rules.chase, to, true);
            if flat(to - enemy.position).length() < guard.arrived {
                if enemy.next_point < way_in(enemy, guard) {
                    enemy.next_point += 1;
                    set_out(enemy, mind, &mut own, rules, guard);
                } else {
                    mind.enter(GruntState::Aim);
                    mind.play(guard.aim, 10, true);
                }
            }
        }
        // State 0x13.
        GruntState::Chase => {
            let to = Vec3::from_array(mind.last_seen);
            slide(enemy, mind, &rules.chase, to, true);
            let close = near(enemy, mind, guard, guard.near);
            let lost = !sees && flat(to - enemy.position).length() < guard.arrived;
            if close || lost {
                mind.enter(GruntState::Swing);
                mind.play(rules.sequences.swing, 10, true);
                enemy.hit_players = 0;
                enemy.hit_foe = false;
            }
        }
        // State 0x14.
        GruntState::Aim => {
            slow(enemy, mind);
            if mind.sequence == guard.aim && !clear_ahead(enemy, mind, guard.line, around) {
                mind.play(guard.raised, 10, true);
            }
            face(enemy, mind, &guard.quick);
            let taken = brain::mates(enemy, around).any(|mate| mate.has_turn);
            if ended && own.cool == 0 && !taken {
                mind.fired = 0;
                if mind.sequence == guard.raised {
                    mind.enter(GruntState::Brace);
                    mind.play(guard.aim, 10, true);
                    mind.rate = guard.lower_rate;
                } else {
                    volley(enemy, mind, &mut own, rules, guard, around);
                }
            }
        }
        // State 0x16.
        GruntState::Brace => {
            slow(enemy, mind);
            face(enemy, mind, &guard.quick);
            if yields(enemy, mind, around) {
                mind.enter(GruntState::Aim);
            } else if ended {
                volley(enemy, mind, &mut own, rules, guard, around);
            }
        }
        // State 0x17.
        GruntState::Fire => {
            slow(enemy, mind);
            face(enemy, mind, &guard.turn);
            if mind.fired <= 1 && yields(enemy, mind, around) {
                mind.enter(GruntState::Aim);
                mind.play(guard.aim, 10, true);
            } else if mind.fired <= guard.volleys {
                // Each gun as its tick comes, two ticks going by in one.
                let ticks = mind.ticks_in_sequence().unwrap_or(0);
                let step = mind.rate as u32;
                let now = |at: u32| (at..at + step.max(1)).contains(&ticks);
                let gun = guard.guns.iter().find(|(at, _)| now(*at));
                if let Some((_, muzzle)) = gun {
                    if mates_clear(enemy, mind, guard, around) {
                        outcome
                            .shots
                            .push(shoot(enemy, mind, guard, *muzzle, around, rng));
                    } else {
                        mind.fired = guard.volleys;
                        volley(enemy, mind, &mut own, rules, guard, around);
                        mind.guard = Some(own);
                        return;
                    }
                }
                if ended {
                    volley(enemy, mind, &mut own, rules, guard, around);
                }
            } else if ended {
                mind.enter(GruntState::Lower);
                mind.play(guard.rest, 0, true);
                own.cool = guard.cooldown;
            }
        }
        // State 0x1A, then 0x18.
        GruntState::Lower => {
            slow(enemy, mind);
            if ended {
                again(enemy, mind, &mut own, rules, guard);
            }
        }
        // State 0x19.
        GruntState::Swing => {
            slow(enemy, mind);
            face(enemy, mind, &guard.turn);
            let ticks = mind.ticks_in_sequence().unwrap_or(0);
            if let Some(ball) = through(&guard.swipe, ticks) {
                let at = ball.on(enemy, mind.size);
                let swing = &rules.swing;
                grunt::strike(enemy, at, swing.radius, &swing.hit, around, outcome);
            }
            if ended {
                again(enemy, mind, &mut own, rules, guard);
            }
        }
        // Sub-mode 3, state 0x1D ([`grunt::step`] moves it).
        GruntState::React => {
            if ended && !mind.flying {
                if sees {
                    mind.enter_mode(GruntMode::Fighting);
                    again(enemy, mind, &mut own, rules, guard);
                } else {
                    alert(mind, rules, guard);
                }
            }
        }
        // Calmed by a gun, or a state it hasn't got.
        _ => rest(mind, rules, guard),
    }
    mind.guard = Some(own);
}

/// Sub-mode 5: states 0x1E to 0x21.
#[allow(clippy::too_many_arguments)]
fn as_torso(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    guard: &Guard,
    around: &Surroundings,
    outcome: &mut Outcome,
    ended: bool,
    sees: bool,
) {
    let torso = &guard.torso;
    let wait = |mind: &mut GruntMind| {
        mind.enter(GruntState::TorsoWait);
        mind.play(torso.wait, 10, true);
        mind.rate = torso.wait_rate;
    };
    let set_off = |mind: &mut GruntMind| {
        mind.enter(GruntState::TorsoCrawl);
        mind.play(torso.go, 10, true);
    };
    match mind.state {
        GruntState::TorsoFall => {
            slow(enemy, mind);
            // The first wait goes by at a hundred times its speed.
            if ended && sees {
                set_off(mind);
            } else if ended {
                wait(mind);
            }
        }
        GruntState::TorsoWait => {
            slow(enemy, mind);
            if ended && sees {
                set_off(mind);
            }
        }
        GruntState::TorsoCrawl if !sees => wait(mind),
        GruntState::TorsoCrawl => {
            go(enemy, mind, &torso.walker, Vec3::from_array(mind.last_seen));
            if near(enemy, mind, guard, torso.near) && clear_ahead(enemy, mind, torso.line, around)
            {
                mind.enter(GruntState::Claw);
                mind.play(torso.swipe, 10, true);
                enemy.hit_players = 0;
                enemy.hit_foe = false;
            }
        }
        GruntState::Claw => {
            slow(enemy, mind);
            face(enemy, mind, &guard.turn);
            let ticks = mind.ticks_in_sequence().unwrap_or(0);
            if let Some(ball) = through(&torso.path, ticks) {
                let at = ball.on(enemy, mind.size);
                grunt::strike(enemy, at, torso.radius, &torso.hit, around, outcome);
            }
            if ended {
                wait(mind);
            }
        }
        // Calmed by a gun.
        _ => {
            grunt::brake(enemy, mind, &rules.chase);
            wait(mind);
        }
    }
}

/// A ball on its `path`, from its first tick to its last.
fn through(path: &[(u32, Point)], ticks: u32) -> Option<Point> {
    along(path, ticks).filter(|_| ticks <= path[path.len() - 1].0)
}

/// How many of its patrol's points are its way in.
fn way_in(enemy: &EnemyMotion, guard: &Guard) -> usize {
    enemy.patrol.len().saturating_sub(guard.places.into())
}

/// Up, or awake: at its prey, or alert without any.
fn up(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    own: &mut GuardMind,
    rules: &Grunt,
    guard: &Guard,
    sees: bool,
) {
    if sees {
        mind.enter_mode(GruntMode::Fighting);
        set_out(enemy, mind, own, rules, guard);
    } else {
        alert(mind, rules, guard);
    }
}

/// States 9 to 0xB; true once it has landed.
fn pop(enemy: &mut EnemyMotion, mind: &mut GruntMind, pop: &Pop, ended: bool) -> bool {
    enemy.velocity = Vec3::ZERO;
    mind.speed = 0.0;
    let ground = enemy.home.y;
    if mind.sequence == pop.land {
        enemy.position.y = ground;
        return ended;
    }
    if mind.sequence == pop.leap {
        let time = (mind.state_ticks + 1).saturating_sub(pop.ticks) as f32 * TICK;
        let over = time * (pop.up - pop.down * time);
        enemy.position.y = ground + over.max(0.0);
        if over < 0.0 {
            mind.play(pop.land, 0, true);
        }
        return false;
    }
    let time = (mind.state_ticks + 1) as f32 * TICK;
    enemy.position.y = ground - pop.depth + pop.accel * time * time;
    if mind.state_ticks + 1 >= pop.ticks {
        mind.play(pop.leap, 10, true);
    }
    false
}

/// State 0xC (0x3B0508): its way in, then one of its places, its own, or its prey.
fn set_out(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    own: &mut GuardMind,
    rules: &Grunt,
    guard: &Guard,
) {
    let way_in = way_in(enemy, guard);
    let to = if let Some(&next) = enemy.patrol[..way_in].get(enemy.next_point) {
        next
    } else if let Some((place, to)) = pick_place(mind, own, &enemy.patrol[way_in..]) {
        own.place = Some(place);
        to
    } else if guard.keeps {
        Vec3::from_array(*own.post.get_or_insert(enemy.position.to_array()))
    } else {
        pursue(mind, rules);
        return;
    };
    mind.point = to.to_array();
    mind.enter(GruntState::Strafe);
    mind.play(rules.sequences.walk, 15, false);
}

/// The place farthest from its prey but for the one it is at.
fn pick_place(mind: &GruntMind, own: &GuardMind, places: &[Vec3]) -> Option<(u8, Vec3)> {
    let prey = Vec3::from_array(mind.last_seen);
    let off = |place: Vec3| flat(place - prey).length();
    let others = (0u8..).zip(places.iter().copied());
    others
        .filter(|(place, _)| places.len() == 1 || own.place != Some(*place))
        // The first of two as far.
        .reduce(|best, next| {
            if off(next.1) > off(best.1) {
                next
            } else {
                best
            }
        })
}

/// State 0x18 and what the others end in: on to its next place, or alert with no prey.
fn again(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    own: &mut GuardMind,
    rules: &Grunt,
    guard: &Guard,
) {
    if mind.mode == GruntMode::Alerted {
        alert(mind, rules, guard);
    } else {
        set_out(enemy, mind, own, rules, guard);
    }
}

/// State 0x13.
fn pursue(mind: &mut GruntMind, rules: &Grunt) {
    mind.enter(GruntState::Chase);
    mind.play(rules.sequences.walk, 15, false);
}

/// State 6.
fn alert(mind: &mut GruntMind, rules: &Grunt, guard: &Guard) {
    mind.enter_mode(GruntMode::Alerted);
    mind.alert = guard.alert_ticks;
    mind.enter(GruntState::Stand);
    mind.play(rules.sequences.idle[0], 10, false);
}

/// State 1, or 4.
fn rest(mind: &mut GruntMind, rules: &Grunt, guard: &Guard) {
    mind.enter_mode(GruntMode::Calm);
    if guard.starts == Starts::Asleep {
        mind.enter(GruntState::Sit);
        mind.play(guard.asleep, 30, false);
    } else {
        mind.enter(GruntState::Stand);
        mind.play(rules.sequences.stand, 10, false);
    }
}

/// The next of its volleys (state 0x17 from its first frame), or `aim` after the last; with
/// one of its squad in the way at the start of one, it gives its turn up and cools down.
fn volley(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    own: &mut GuardMind,
    rules: &Grunt,
    guard: &Guard,
    around: &Surroundings,
) {
    if mind.fired < guard.volleys && !mates_clear(enemy, mind, guard, around) {
        own.cool = guard.cooldown;
        again(enemy, mind, own, rules, guard);
        return;
    }
    mind.fired += 1;
    mind.enter(GruntState::Fire);
    if mind.fired <= guard.volleys {
        // Round again from the last, without a tick lost.
        mind.play(guard.fire, 0, false);
    } else {
        mind.play(guard.aim, 10, true);
    }
    mind.rate = guard.fire_rate;
}

/// Whether one of its squad before it took the turn in the same tick.
fn yields(enemy: &EnemyMotion, mind: &GruntMind, around: &Surroundings) -> bool {
    let first = around
        .enemies
        .iter()
        .take_while(|other| other.entity != around.me)
        .any(|other| other.has_turn && enemy.calls.is_some() && other.squad == enemy.calls);
    mind.state_ticks == 0 && first
}

/// Drifting to a stop, 0.9 of its speed a tick (0x3AFE10).
fn slow(enemy: &mut EnemyMotion, mind: &mut GruntMind) {
    mind.speed *= 0.9;
    let across = flat(enemy.velocity).normalize_or_zero() * mind.speed;
    enemy.velocity = Vec3::new(across.x, enemy.velocity.y, across.z);
}

/// Turning to where its prey was last (`spring_angle`).
fn face(enemy: &mut EnemyMotion, mind: &mut GruntMind, spring: &Spring) {
    let way = flat(Vec3::from_array(mind.last_seen) - enemy.position);
    if way.length() < 1e-4 {
        return;
    }
    let goal = yaw_of(way);
    let top = spring.top_degrees.to_radians() * TICK;
    let left = wrap(goal - enemy.yaw);
    let most = left.abs();
    let rate = (mind.turn * TICK).clamp(-most, most);
    let rate = rate + spring.gain * left - spring.damping * rate;
    let rate = rate.clamp(-top, top).clamp(-most, most);
    mind.turn = rate / TICK;
    enemy.yaw = wrap(enemy.yaw + rate);
    if wrap(goal - enemy.yaw).abs() < top * 0.01 {
        enemy.yaw = goal;
    }
}

/// Whether its prey is this near across the ground, and about level with it.
fn near(enemy: &EnemyMotion, mind: &GruntMind, guard: &Guard, within: f32) -> bool {
    let way = Vec3::from_array(mind.last_seen) - enemy.position;
    flat(way).length() <= within && (way.y - 1.0).abs() <= guard.near_height
}

/// Whether nothing solid stands within 3 u ahead of it, `height` up (0x3B0608).
fn clear_ahead(enemy: &EnemyMotion, mind: &GruntMind, height: f32, around: &Surroundings) -> bool {
    let way = flat(Vec3::from_array(mind.last_seen) - enemy.position).normalize_or_zero();
    let from = enemy.position + Vec3::Y * height;
    around.world.cast_ray(from, way * 3.0).is_none()
}

/// Whether none of its squad stands between either gun and its prey (0x3B0BF0).
fn mates_clear(
    enemy: &EnemyMotion,
    mind: &GruntMind,
    guard: &Guard,
    around: &Surroundings,
) -> bool {
    let at = Vec3::from_array(mind.last_seen);
    guard.guns.iter().all(|(_, muzzle)| {
        let from = muzzle.on(enemy, mind.size);
        let way = at - from;
        !brain::mates(enemy, around)
            .filter(|mate| mate.alive)
            .any(|mate| {
                let along = (mate.centre() - from).dot(way) / way.length_squared().max(1e-6);
                mate.distance(from + way * along.clamp(0.0, 1.0)) <= 0.0
            })
    })
}

/// A shot (class 0x1DE0) from `muzzle` at where its prey was last (0x3B08B0).
fn shoot(
    enemy: &EnemyMotion,
    mind: &GruntMind,
    guard: &Guard,
    muzzle: Point,
    around: &Surroundings,
    rng: &mut SimRng,
) -> ShotMotion {
    let from = muzzle.on(enemy, mind.size);
    let mut at = Vec3::from_array(mind.last_seen);
    // The target's place is over its feet, unless they are far below.
    if at.y + 5.0 >= enemy.position.y {
        at = around.hero_shape.centre(at);
    }
    if rng.below(guard.stray_one_in.max(1)) == 0 {
        let mut off = || {
            let off = rng.range_f32(guard.stray.0, guard.stray.1);
            if rng.below(2) == 0 { off } else { -off }
        };
        at += Vec3::new(off(), 0.0, off());
    }
    let way = (at - from).try_normalize().unwrap_or(enemy.facing());
    ShotMotion::new(
        from + way * guard.muzzle,
        way * guard.shot.speed,
        &guard.shot,
    )
}
