//! UYA's class 5835 (0x16CB), Florana's boss (PLAN.md P1.22; `docs/research/enemies.md`,
//! "Class 5835"), as its update (0x34BB78 in Florana's image) runs its fight, on the
//! grunt's brain ([`super::grunt`]) in place of the grunt's notice and states.
//!
//! It opens with a throw of its blade, then runs at its prey and cuts twice up close, walks
//! after it between, and sometimes taunts. At two thirds and at one third of its health it
//! runs to its perch, leaps up to hang there by one hand and brings its next wave into play,
//! waiting until the first wave is dead or six seconds are up, then drops back down. From
//! the first of those on it also throws its blade after taking hits as it runs, and dodges
//! the hero's wrench: which way depends on the swing. After the second it throws whenever
//! its prey is in range, and after each dodge.
//!
//! Its group ([`EnemyMotion::group`]) is its first wave and the next number its second:
//! both wait out of play until it calls them. Its perch is the first point of its patrol.
//!
//! Stand-ins: it sees prey within its sights as the others do (the game's fight starts from
//! a cutscene); with no prey it goes home and stands; the game's perch is a level point
//! with a heading of its own, the kit's faces the way its home does; and if something keeps
//! it off its perch it leaps from where it is after ten seconds. Left out: its cutscenes
//! and lines, its health bar, its looking at the hero (joint layers), its group's alert, the
//! blade's trail and copies, and the share of damage two classes do it (0x18BE, 0x184F).

use bevy::math::ops;
use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{
    self, EnemyMotion, HeroAttack, HeroView, Outcome, Surroundings, TICK, angle_off, flat, yaw_of,
};
use super::def::EnemyDef;
use super::grunt::{self, Grunt, GruntMind, GruntMode, GruntState, Point, Walker};
use super::heavy::{go, hold};
use super::thrower::{self, Blade};

/// The boss's own numbers. Speeds are the game's per frame × 60, accelerations × 3600;
/// ticks into a sequence are its frames × 2.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Boss {
    /// After a stagger, it takes hits without another for this long.
    pub steady_ticks: u32,
    /// Shares of its health below which its second and third stages start.
    pub stages: (f32, f32),
    /// Closing in at a walk (state 0xE), in this sequence: nearer than `stalk_near` it only
    /// turns. Prey beyond `stalk_far`, or more than `stalk_hurt` damage since it began, sends
    /// it running (state 0xD, the grunt's `chase`).
    pub stalk: Walker,
    pub stalk_sequence: u8,
    pub stalk_near: f32,
    pub stalk_far: f32,
    pub stalk_hurt: f32,
    pub cut: Cut,
    pub throw: BossThrow,
    pub dodge: Dodge,
    pub perch: Perch,
}

/// Its cut (state 0xF), a swing to and one back.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cut {
    /// It starts it running or walking, its prey nearer than this, within `face_degrees`.
    pub run_range: f32,
    pub stalk_range: f32,
    pub face_degrees: f32,
    /// The sequence, from this many ticks in; through `ticks` it walks straight ahead.
    pub sequence: u8,
    pub from: u32,
    pub ticks: (u32, u32),
    pub speed: f32,
    /// Two balls of the swing's `radius` on its blade, at its hand (point 0) and 1 u along
    /// it, moving as its hand does: where they are through the ticks of each. The swing
    /// back starts at `back_tick`, hurting whom the first has hurt again.
    pub balls: [CutBalls; 8],
    pub back_tick: u32,
    /// At `until` it walks on, or taunts one time in `taunt_one_in`, or with its prey dead.
    pub until: u32,
    pub taunt_one_in: u32,
    /// Until this tick it can break off to dodge.
    pub commits: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CutBalls {
    pub ticks: (u32, u32),
    pub hand: Point,
    pub tip: Point,
}

/// Its throw (states 0x11 to 0x13).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BossThrow {
    /// Running, it throws within `face_degrees` of its prey: in its second stage or third,
    /// having taken more than `hurt` since it last began to walk; in its third within
    /// `range`.
    pub hurt: f32,
    pub range: f32,
    pub face_degrees: f32,
    /// The throw, the wait for the blade and the catch.
    pub sequences: [u8; 3],
    /// Ticks into the throw that the blade leaves, and that it starts to wait.
    pub release_tick: u32,
    pub wait_tick: u32,
    /// Where the blade leaves and comes back to (its point 0 as it lets go), and the way it
    /// leaves, across its body: ahead, to its right and up.
    pub hand: Point,
    pub way: Point,
    /// Its flight; `follow` is the first stage's, `follow_later` the others'.
    pub blade: Blade,
    pub follow_later: f32,
}

/// Its dodges (states 0xA to 0xC), from its second stage on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Dodge {
    /// It minds a hero swinging or jumping this near, or throwing the wrench at any
    /// distance, whose facing is within `face_degrees` of it.
    pub range: f32,
    pub face_degrees: f32,
    /// The combo's second and third swings it dodges only before these frames of theirs, and
    /// the jump and the throw only through these ticks of theirs.
    pub frames: (f32, f32),
    pub ticks: (u32, u32),
    /// The sequences to the hero's left and right, from this many ticks in.
    pub sequences: (u8, u8),
    pub from: u32,
    /// Through these ticks it moves: u/s the way the hero faces, to his left or his right.
    pub moves: (u32, u32),
    pub along: f32,
    pub left: f32,
    pub right: f32,
    /// Ticks into each that it walks on.
    pub until: (u32, u32),
}

/// Its perch (states 5 to 9).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Perch {
    /// It leaps within this of the point; kept off it, after `give_up` ticks.
    pub within: f32,
    pub give_up: u32,
    /// The leap: its sequence, the ticks it rises through and leaves at, how high, its
    /// u/s² and u/s, and its turn to its heading (°/s², °/s).
    pub leap: u8,
    pub rise: (u32, u32),
    pub leaves: u32,
    pub height: f32,
    pub accel: f32,
    pub speed: f32,
    pub turn_accel_degrees: f32,
    pub turn_degrees: f32,
    /// Landed on it: the sequence, from this many ticks in, then the one it waits in for its
    /// first wave to die, or this long.
    pub call: u8,
    pub call_from: u32,
    pub wait: u8,
    pub wait_ticks: u32,
    /// The drop: its sequence, and the fall's u/s² and u/s.
    pub drop: u8,
    pub drop_accel: f32,
    pub drop_speed: f32,
}

/// What the boss keeps beside the grunt's mind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct BossMind {
    /// 0, then 1 below two thirds of its health and 2 below one (pvar +0x920).
    pub stage: u8,
    /// The damage it has taken, and had as it last began to walk (+0x928).
    pub taken: f32,
    pub mark: f32,
    /// Ticks before a hit staggers it again.
    pub steady: u32,
    /// The dodge it is making, or came from (the moby's last state, +0x94).
    pub dodge: Option<Dodging>,
    /// The player of the hero it dodges.
    pub from: u8,
    /// The height it leaps from.
    pub floor: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dodging {
    /// 0xA, to the hero's left.
    Left,
    /// 0xB, to his right.
    Right,
    /// 0xC, to his right, turning to its prey.
    RightTurning,
}

/// One tick of what it does, in place of the grunt's notice and states.
#[allow(clippy::too_many_arguments)]
pub(super) fn think(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    def: &EnemyDef,
    rules: &Grunt,
    boss: &Boss,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) {
    let mut own = mind.boss.unwrap_or_default();
    own.steady = own.steady.saturating_sub(1);
    retreat(mind, rules, boss, &mut own, def.hitpoints);
    act(enemy, mind, rules, boss, &mut own, around, rng, outcome);
    mind.boss = Some(own);

    let throw = &boss.throw;
    let blade = Blade {
        follow: if own.stage == 0 {
            throw.blade.follow
        } else {
            throw.follow_later
        },
        ..throw.blade
    };
    let hand = throw.hand.on(enemy, mind.size);
    thrower::fly_blade(enemy, mind, hand, &blade, around, outcome);
}

/// Into its next stage, once its health is low enough: off to its perch (sub-mode 2). It
/// finishes a cut, and a time on its perch, first.
fn retreat(mind: &mut GruntMind, rules: &Grunt, boss: &Boss, own: &mut BossMind, most: f32) {
    if mind.mode != GruntMode::Fighting
        || matches!(
            mind.state,
            GruntState::Swing
                | GruntState::Retreat
                | GruntState::Leap
                | GruntState::Perch
                | GruntState::Drop
        )
    {
        return;
    }
    let share = match own.stage {
        0 => boss.stages.0,
        1 => boss.stages.1,
        _ => return,
    };
    if most - own.taken < most * share {
        own.stage += 1;
        mind.enter(GruntState::Retreat);
        mind.play(rules.sequences.run, 10, false);
    }
}

#[allow(clippy::too_many_arguments)]
fn act(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    boss: &Boss,
    own: &mut BossMind,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) {
    let ended = grunt::sequence_ends(mind, rules);
    let ticks = mind.ticks_in_sequence();
    let prey = brain::prey(enemy, around);
    let way = prey.map(|prey| flat(prey.feet - enemy.position));
    let near = |range: f32| way.is_some_and(|way| way.length() < range);
    let faces = |enemy: &EnemyMotion, degrees: f32| {
        way.is_some_and(|way| angle_off(enemy.yaw, way) < degrees.to_radians())
    };
    match mind.state {
        // Standing until it notices prey: it opens with a throw (from sub-modes 0 and 6).
        GruntState::Stand => {
            hold(enemy, mind);
            if prey.is_none() || enemy.is_tame() && enemy.foe.is_none() {
                return;
            }
            if mind.notice > 0 {
                mind.notice -= 1;
            } else {
                fight(mind, boss);
            }
        }
        // State 0xD.
        GruntState::Chase => {
            let Some(prey) = prey else {
                return leave(mind, boss);
            };
            go(enemy, mind, &rules.chase, prey.feet);
            let (cut, throw) = (&boss.cut, &boss.throw);
            let hurt = own.stage > 0 && own.taken - own.mark > throw.hurt;
            let ranged = own.stage == 2 && near(throw.range);
            if (hurt || ranged) && faces(enemy, throw.face_degrees) {
                start_throw(mind, boss, 6);
            } else if near(cut.run_range) && faces(enemy, cut.face_degrees) {
                start_cut(enemy, mind, cut);
            }
        }
        // State 0xE.
        GruntState::Stalk => {
            let Some(prey) = prey else {
                return leave(mind, boss);
            };
            if mind.state_ticks == 0 {
                own.mark = own.taken;
                mind.speed = 0.0;
            }
            if near(boss.stalk_near) {
                hold(enemy, mind);
                face(enemy, mind, &boss.stalk, prey.feet);
            } else {
                go(enemy, mind, &boss.stalk, prey.feet);
            }
            let last = own.dodge;
            // Each of these overrides those after it.
            if dodge(enemy, mind, boss, own, last, around) {
            } else if own.stage == 2 && last.is_some() && !swung_at(enemy, boss, around) {
                start_throw(mind, boss, 6);
            } else if own.taken - own.mark > boss.stalk_hurt {
                run(mind, rules, 6);
            } else if !near(boss.stalk_far) {
                run(mind, rules, 10);
            } else if near(boss.cut.stalk_range) && faces(enemy, boss.cut.face_degrees) {
                start_cut(enemy, mind, &boss.cut);
            }
        }
        // States 0xA to 0xC.
        GruntState::Dodge => {
            hold(enemy, mind);
            let Some(ticks) = ticks else { return };
            let rules = &boss.dodge;
            let (until, across) = match own.dodge {
                Some(Dodging::Left) => (rules.until.0, -rules.left),
                _ => (rules.until.1, rules.right),
            };
            let hero = around
                .heroes
                .iter()
                .find(|hero| hero.player == usize::from(own.from));
            if (rules.moves.0..=rules.moves.1).contains(&ticks)
                && let Some(ahead) = hero.and_then(|hero| flat(hero.facing).try_normalize())
            {
                let right = Vec3::new(-ahead.z, 0.0, ahead.x);
                let along = ahead * rules.along + right * across;
                enemy.velocity = Vec3::new(along.x, enemy.velocity.y, along.z);
                if own.dodge == Some(Dodging::RightTurning)
                    && let Some(prey) = prey
                {
                    face(enemy, mind, &boss.stalk, prey.feet);
                }
            }
            if ticks >= until {
                stalk(mind, boss, 10);
            }
        }
        // State 0xF.
        GruntState::Swing => {
            hold(enemy, mind);
            let cut = &boss.cut;
            let early = ticks.is_none_or(|ticks| ticks < cut.commits);
            if early && break_off(enemy, mind, boss, own, around) {
                return;
            }
            let Some(ticks) = ticks else { return };
            if (cut.ticks.0..=cut.ticks.1).contains(&ticks) {
                let along = enemy.facing() * cut.speed;
                enemy.velocity = Vec3::new(along.x, enemy.velocity.y, along.z);
            }
            if ticks == cut.back_tick {
                enemy.hit_players = 0;
                enemy.hit_foe = false;
            }
            for balls in &cut.balls {
                if (balls.ticks.0..=balls.ticks.1).contains(&ticks) {
                    for at in [balls.hand, balls.tip] {
                        let ball = at.on(enemy, mind.size);
                        let swing = &rules.swing;
                        grunt::strike(enemy, ball, swing.radius, &swing.hit, around, outcome);
                    }
                }
            }
            if ticks >= cut.until {
                own.dodge = None;
                if rng.below(cut.taunt_one_in.max(1)) == 0 || prey.is_none() {
                    mind.enter(GruntState::Taunt);
                    mind.play(rules.sequences.taunt, 10, false);
                } else {
                    stalk(mind, boss, 10);
                }
            }
        }
        // States 0x11 and 0x12: the throw, then the wait for the blade.
        GruntState::Throw => {
            hold(enemy, mind);
            let throw = &boss.throw;
            let [throwing, waiting, catching] = throw.sequences;
            if mind.sequence == waiting {
                if mind.blade.is_none() {
                    mind.enter(GruntState::Catch);
                    mind.play(catching, 2, false);
                }
                return;
            }
            if mind.sequence != throwing || ticks.is_some_and(|ticks| ticks >= throw.wait_tick) {
                mind.play(waiting, 10, false);
            } else if ticks == Some(throw.release_tick) {
                let hand = throw.hand.on(enemy, mind.size);
                let way = throw.way.on(enemy, 1.0) - enemy.position;
                let way = way.normalize_or(enemy.facing());
                thrower::let_go(enemy, mind, hand, way, &throw.blade, around);
            }
        }
        // State 0x13.
        GruntState::Catch => {
            hold(enemy, mind);
            if ended {
                own.dodge = None;
                stalk(mind, boss, 8);
            }
        }
        // State 0x15.
        GruntState::Taunt => {
            hold(enemy, mind);
            if ended {
                own.dodge = None;
                stalk(mind, boss, 10);
            }
            dodge(enemy, mind, boss, own, None, around);
        }
        // Its perch: state 5, running there.
        GruntState::Retreat => {
            let perch = &boss.perch;
            let to = enemy.patrol.first().copied().unwrap_or(enemy.home);
            let walker = Walker {
                arrive: 0.0,
                ..rules.chase
            };
            go(enemy, mind, &walker, to);
            if flat(to - enemy.position).length() <= perch.within
                || mind.state_ticks >= perch.give_up
            {
                hold(enemy, mind);
                // Its wave, one for each stage (`0x34EFD0`).
                outcome.wakes = enemy
                    .group
                    .map(|first| first.saturating_add(own.stage.saturating_sub(1)));
                own.floor = enemy.position.y;
                mind.enter(GruntState::Leap);
                mind.play(perch.leap, 10, false);
            }
        }
        // State 6.
        GruntState::Leap => {
            let perch = &boss.perch;
            mind.speed = 0.0;
            let Some(ticks) = ticks else {
                enemy.velocity = Vec3::ZERO;
                return;
            };
            if (perch.rise.0..=perch.rise.1).contains(&ticks) {
                enemy.velocity = ease(enemy, own.floor + perch.height, perch.accel, perch.speed);
                let (accel, top) = (perch.turn_accel_degrees, perch.turn_degrees);
                grunt::turn(enemy, mind, enemy.home_yaw, accel, top);
            } else {
                enemy.velocity = Vec3::ZERO;
            }
            if ticks >= perch.leaves {
                mind.enter(GruntState::Perch);
                mind.play_from(perch.call, perch.call_from, 6);
            }
        }
        // States 7 and 8: calling its wave, then waiting for the first one's end.
        GruntState::Perch => {
            let perch = &boss.perch;
            enemy.velocity = Vec3::ZERO;
            if mind.sequence == perch.call {
                if ended {
                    mind.enter(GruntState::Perch);
                    mind.play(perch.wait, 3, true);
                }
            } else if mind.state_ticks >= perch.wait_ticks || !wave_lives(enemy, around) {
                mind.enter(GruntState::Drop);
                mind.play(perch.drop, 3, true);
            }
        }
        // State 9.
        GruntState::Drop => {
            let perch = &boss.perch;
            enemy.velocity = if ticks.is_some_and(|ticks| ticks > 0) {
                let floor = ground(enemy, around).unwrap_or(own.floor);
                ease(enemy, floor, perch.drop_accel, perch.drop_speed)
            } else {
                Vec3::ZERO
            };
            if ended {
                run(mind, rules, 10);
            }
        }
        // Sub-mode 3: a hit's flight over, it throws.
        GruntState::React => {
            if ended && !mind.flying {
                own.dodge = None;
                if prey.is_some() {
                    fight(mind, boss);
                } else {
                    leave(mind, boss);
                }
            }
        }
        // Home with no prey [stand-in], or made calm by a gun.
        _ => {
            if prey.is_some() {
                fight(mind, boss);
            } else if flat(enemy.home - enemy.position).length() < rules.wander.arrived {
                hold(enemy, mind);
                mind.enter_mode(GruntMode::Calm);
                mind.enter(GruntState::Stand);
                mind.play(rules.sequences.stand, 10, false);
                mind.notice = brain::between(rng, rules.notice_ticks);
            } else {
                go(enemy, mind, &boss.stalk, enemy.home);
            }
        }
    }
}

/// Fighting, from a throw (state 0x11, sub-mode 2).
fn fight(mind: &mut GruntMind, boss: &Boss) {
    mind.enter_mode(GruntMode::Fighting);
    start_throw(mind, boss, 10);
}

fn start_throw(mind: &mut GruntMind, boss: &Boss, blend: u32) {
    mind.enter(GruntState::Throw);
    mind.play(boss.throw.sequences[0], blend, true);
}

fn start_cut(enemy: &mut EnemyMotion, mind: &mut GruntMind, cut: &Cut) {
    enemy.hit_players = 0;
    enemy.hit_foe = false;
    mind.enter(GruntState::Swing);
    mind.play_from(cut.sequence, cut.from, 6);
}

fn run(mind: &mut GruntMind, rules: &Grunt, blend: u32) {
    mind.enter(GruntState::Chase);
    mind.play(rules.sequences.run, blend, false);
}

fn stalk(mind: &mut GruntMind, boss: &Boss, blend: u32) {
    mind.enter(GruntState::Stalk);
    mind.play(boss.stalk_sequence, blend, false);
}

/// Its prey gone: home [stand-in].
fn leave(mind: &mut GruntMind, boss: &Boss) {
    mind.enter_mode(GruntMode::Alerted);
    mind.enter(GruntState::Home);
    mind.play(boss.stalk_sequence, 10, false);
}

/// Turning to `to` by `walker`'s turn (`walker_face`).
fn face(enemy: &mut EnemyMotion, mind: &mut GruntMind, walker: &Walker, to: Vec3) {
    let way = flat(to - enemy.position);
    if way.length() > 1e-4 {
        let (accel, top) = (walker.turn_accel_degrees, walker.turn_degrees);
        grunt::turn(enemy, mind, yaw_of(way), accel, top);
    }
}

/// Whether `hero` faces it, within the dodge's angle.
fn faced_by(enemy: &EnemyMotion, boss: &Boss, hero: &HeroView) -> bool {
    let to = flat(enemy.position - hero.position);
    let facing = flat(hero.facing);
    facing.length_squared() > 1e-6
        && angle_off(yaw_of(facing), to) < boss.dodge.face_degrees.to_radians()
}

/// The dodge of a hero's attack, if he is making one at it that it minds, coming from the
/// dodge `last`.
fn dodge_of(
    enemy: &EnemyMotion,
    boss: &Boss,
    hero: &HeroView,
    last: Option<Dodging>,
) -> Option<Dodging> {
    let rules = &boss.dodge;
    let swing = hero.swing.filter(|_| hero.alive)?;
    let near = flat(enemy.position - hero.position).length() < rules.range;
    let in_time = (rules.ticks.0..=rules.ticks.1).contains(&swing.ticks);
    if !faced_by(enemy, boss, hero) {
        return None;
    }
    match swing.attack {
        // Not twice running from the first swing.
        HeroAttack::Combo(0) if near && last != Some(Dodging::Right) => Some(Dodging::Right),
        HeroAttack::Combo(1) if near && swing.frame < rules.frames.0 => Some(Dodging::Left),
        HeroAttack::Combo(2) if near && swing.frame < rules.frames.1 => Some(Dodging::RightTurning),
        HeroAttack::Jump if near && in_time => Some(Dodging::Right),
        HeroAttack::Throw if in_time => Some(Dodging::Right),
        _ => None,
    }
}

/// Dodging, from its second stage on (states 0xE and 0x15). Whether it did.
fn dodge(
    enemy: &EnemyMotion,
    mind: &mut GruntMind,
    boss: &Boss,
    own: &mut BossMind,
    last: Option<Dodging>,
    around: &Surroundings,
) -> bool {
    if own.stage == 0 {
        return false;
    }
    let found = around
        .heroes
        .iter()
        .find_map(|hero| Some((hero.player, dodge_of(enemy, boss, hero, last)?)));
    let Some((player, way)) = found else {
        return false;
    };
    start_dodge(mind, boss, own, player, way);
    true
}

/// Breaking off a cut's start to dodge: only the first swing, a jump or a throw. (From the
/// first swing the game's starts 2 frames further into its sequence.)
fn break_off(
    enemy: &EnemyMotion,
    mind: &mut GruntMind,
    boss: &Boss,
    own: &mut BossMind,
    around: &Surroundings,
) -> bool {
    if own.stage == 0 {
        return false;
    }
    let found = around
        .heroes
        .iter()
        .find(|hero| dodge_of(enemy, boss, hero, None) == Some(Dodging::Right));
    let Some(hero) = found else { return false };
    start_dodge(mind, boss, own, hero.player, Dodging::Right);
    true
}

fn start_dodge(mind: &mut GruntMind, boss: &Boss, own: &mut BossMind, player: usize, way: Dodging) {
    own.dodge = Some(way);
    own.from = u8::try_from(player).unwrap_or(u8::MAX);
    let (left, right) = boss.dodge.sequences;
    let sequence = if way == Dodging::Left { left } else { right };
    mind.enter(GruntState::Dodge);
    mind.play_from(sequence, boss.dodge.from, 3);
}

/// Whether a hero near it is in his combo, facing it.
fn swung_at(enemy: &EnemyMotion, boss: &Boss, around: &Surroundings) -> bool {
    around.heroes.iter().any(|hero| {
        hero.alive
            && matches!(
                hero.swing.map(|swing| swing.attack),
                Some(HeroAttack::Combo(_))
            )
            && flat(enemy.position - hero.position).length() <= boss.dodge.range
            && faced_by(enemy, boss, hero)
    })
}

/// Whether any of its first wave still lives (`0x41A2F8` on pvar +0x92C, in both stages).
fn wave_lives(enemy: &EnemyMotion, around: &Surroundings) -> bool {
    enemy.group.is_some()
        && around
            .enemies
            .iter()
            .any(|other| other.entity != around.me && other.alive && other.group == enemy.group)
}

/// Its velocity up or down, easing to `height` by `accel` u/s² and `top` u/s
/// (`approach_eased`).
fn ease(enemy: &EnemyMotion, height: f32, accel: f32, top: f32) -> Vec3 {
    let left = height - enemy.position.y;
    let wanted = left.signum() * top.min(ops::sqrt(2.0 * accel * left.abs()));
    let step = accel * TICK;
    let speed = enemy.velocity.y + (wanted - enemy.velocity.y).clamp(-step, step);
    // Not past it.
    let most = left.abs() / TICK;
    Vec3::Y * speed.clamp(-most, most)
}

/// The height of the ground under it.
fn ground(enemy: &EnemyMotion, around: &Surroundings) -> Option<f32> {
    const LOOK_DOWN: f32 = 100.0;
    let from = enemy.position + Vec3::Y * 0.5;
    let hit = around.world.cast_ray(from, Vec3::NEG_Y * LOOK_DOWN)?;
    Some(from.y - hit.fraction * LOOK_DOWN)
}
