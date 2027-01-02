//! UYA's class 5821, Veldin's grunt (PLAN.md P1.22; `docs/research/enemies.md`, "Class
//! 5821"), as its update (`grunt_update`, 0x34FC70) runs it: what it notices (its
//! sub-modes) and what it does (its states), on the game's walker, with its numbers from
//! `assets/enemies.ron`.
//!
//! Its kin follow the same code with rules of their own: class 5860, Veldin's gunner
//! (`gunner_update`, 0x353358; "Class 5860"), lunges where the grunt swings, steps back
//! before its hop, never taunts, and with its gun aims and fires from close range. Class
//! 6306, Veldin's beamer (`beamer_update`, 0x39F150; "Class 6306"), never swings: its body
//! hurts as it walks, and standing it winds up and casts a beam from each hand. Class 6317,
//! Veldin's flyer (`flyer_update`, 0x3A3228; "Class 6317"), flies level, turns on its prey
//! and fires four slow shots, then hovers; giving up, it flies home.
//!
//! Left out for now, as the demo has no level scripts or paths: waiting for a trigger,
//! hiding until spawned and the dropship's drop, the alert of a group when one of it dies,
//! the run to a rally point, the paths and jump links (it runs straight at its prey), and
//! watching a decoy. The game's shared code is followed where it is read: the target search
//! (`enemy_find_target`), the hit's grade (`enemy_take_hit`) and its flight
//! (`enemy_react_update`).

use bevy::math::ops;
use bevy::prelude::*;
use rac_sim::SimRng;
use serde::{Deserialize, Serialize};

use super::brain::{
    self, EnemyMotion, EnemyState, EnemyStrike, HeroStrike, Outcome, Surroundings, TICK, angle_off,
    between, facing, flat, wrap, yaw_of,
};
use super::def::{EnemyDef, HeroHit, ShotDef};
use super::marauder::MarauderMind;
use super::shot::ShotMotion;

/// The grunt's numbers, or its kin's. Speeds are the game's per frame × 60, accelerations
/// × 3600.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Grunt {
    /// How far from home it looks for prey: calm (pvar +0x2D4), and otherwise (+0x2DC).
    pub calm_sight: f32,
    pub sight: f32,
    /// How far above or below it the prey may be (`grunt_pre_update`'s 10).
    pub sight_height: f32,
    /// It looks every this many ticks (`enemy_find_target`'s 8).
    pub search_every: u32,
    /// Calm, it waits this long with prey in sight before it chases (pvar +0x2E6).
    pub notice_ticks: (u32, u32),
    /// Fighting with no prey, it gives up with a chance of one in this a tick (the
    /// gunner's 1: at once).
    pub give_up_one_in: u32,
    /// It doesn't give up while it fires (the beamer's state 0xE).
    #[serde(default)]
    pub fires_through: bool,
    /// Giving up, it goes home (the beamer's state 6, the flyer's 5) rather than wander from
    /// where it is.
    #[serde(default)]
    pub goes_home: bool,
    /// Then it stays alert, looking with the wider sight, for this long.
    pub alerted_ticks: (u32, u32),
    /// After a hit's reaction with no prey, it stands alert for this long.
    pub hit_alert_ticks: (u32, u32),
    pub wander: Wander,
    /// The walker while it chases, runs or hops.
    pub chase: Walker,
    /// Its body's hits as it chases (the beamer's sequence 8).
    #[serde(default)]
    pub stomp: Option<Stomp>,
    pub swing: Swing,
    /// Between the swing and the hop, a step back (the gunner's state 0x12).
    #[serde(default)]
    pub step_back: Option<StepBack>,
    pub hop: Hop,
    /// After the hop it taunts one time in this many; 0 never.
    pub taunt_one_in: u32,
    /// Its gun, aimed and fired from close range (the gunner's states 0xC to 0xE).
    #[serde(default)]
    pub gun: Option<Gun>,
    pub react: React,
    /// It flies (the flyer).
    #[serde(default)]
    pub flight: Option<Flight>,
    /// What it does once it notices is the gunboat's, not the grunt's states.
    #[serde(default)]
    pub turret: Option<super::gunboat::Turret>,
    /// What it does once it notices is the picket's (the gunboat's kin).
    #[serde(default)]
    pub picket: Option<super::picket::Picket>,
    /// It is a dropship: it flies its route, drops its group and goes, rather than fight.
    #[serde(default)]
    pub dropship: Option<super::dropship::Dropship>,
    /// How it comes out of a dropship (its class's interface 2, entry 1).
    #[serde(default)]
    pub drop: Option<DropOut>,
    /// It is one of a flock: it keeps to its loop in the sky and never fights.
    #[serde(default)]
    pub flock: Option<super::flock::Flock>,
    /// It throws its blade from its chase and steps aside while it is out (Florana's
    /// thrower).
    #[serde(default)]
    pub throw: Option<super::thrower::Throw>,
    /// It starts sitting in this sequence, held until it notices prey (the thrower's state
    /// 1, sequence 0x1C, waiting for a trigger), rather than wandering.
    #[serde(default)]
    pub sits: Option<u8>,
    /// It flies at its prey on a curve, strikes with its tail and backs off (Florana's
    /// stinger).
    #[serde(default)]
    pub sting: Option<super::stinger::Sting>,
    /// It is rooted, buried until it sees prey, then shoots or lashes at it (Florana's
    /// plant): what it does is the plant's, not the grunt's states.
    #[serde(default)]
    pub plant: Option<super::plant::Plant>,
    /// It is one of the sewers' crawlers: idling, chasing and lunging, and the smaller
    /// sizes tumbling as they die (what it does is the crawler's, not the grunt's states).
    #[serde(default)]
    pub crawler: Option<super::crawler::Crawler>,
    /// It is one of the sewers' lurkers: hidden until prey comes near, then out along its
    /// route, lobbing blobs (what it does is the lurker's, not the grunt's states).
    #[serde(default)]
    pub lurker: Option<super::lurker::Lurker>,
    /// It is the Crash Site's heavy: closing in, then firing its two guns in turn (what it
    /// does is the heavy's, not the grunt's states).
    #[serde(default)]
    pub heavy: Option<super::heavy::Heavy>,
    /// The Crash Site's sparker: charging its hands and zapping what is before it
    /// ([`super::sparker`]).
    #[serde(default)]
    pub sparker: Option<super::sparker::Sparker>,
    /// The Crash Site's trooper: legs with a top half that aims by itself, holding a place
    /// and firing from it ([`super::trooper`]).
    #[serde(default)]
    pub trooper: Option<super::trooper::Trooper>,
    /// A ranger, fighting the enemies for the heroes ([`super::ranger`]).
    #[serde(default)]
    pub ranger: Option<super::ranger::Ranger>,
    /// Marcadia's bruiser: its fight is its own, the rest the grunt's ([`super::bruiser`]).
    #[serde(default)]
    pub bruiser: Option<super::bruiser::Bruiser>,
    /// Koros's drone: drifting and firing, what it does is the drone's, not the grunt's
    /// states ([`super::drone`]).
    #[serde(default)]
    pub drone: Option<super::drone::Drone>,
    /// The marauder: on its jetpack and on foot, what it does is the marauder's, not the
    /// grunt's states ([`super::marauder`]).
    #[serde(default)]
    pub marauder: Option<super::marauder::Marauder>,
    /// The arcer: charging and firing, what it does is the arcer's, not the grunt's states
    /// ([`super::arcer`]).
    #[serde(default)]
    pub arcer: Option<super::arcer::Arcer>,
    /// The strider: walking to its spots and firing, what it does is the strider's, not the
    /// grunt's states ([`super::strider`]).
    #[serde(default)]
    pub strider: Option<super::strider::Strider>,
    /// Qwark's Hideout's gnome: up out of the ground, cutting and hopping, what it does is
    /// the gnome's, not the grunt's states ([`super::gnome`]).
    #[serde(default)]
    pub gnome: Option<super::gnome::Gnome>,
    /// Qwark's Hideout's hover guard: taking turns to fire, and going on as a torso, what it
    /// does is the guard's, not the grunt's states ([`super::guard`]).
    #[serde(default)]
    pub guard: Option<super::guard::Guard>,
    /// Florana's boss: what it does is the boss's, not the grunt's states
    /// ([`super::boss`]).
    #[serde(default)]
    pub boss: Option<super::boss::Boss>,
    /// Its size, at random, against its class's (`grunt_init`).
    pub size: (f32, f32),
    pub sequences: Sequences,
}

/// The game's walker (`walker_set_params`, `walker_steer`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Walker {
    /// u/s², gathering speed and braking to stop at its point.
    pub accel: f32,
    pub speed: f32,
    /// °/s² and °/s of its turn.
    pub turn_accel_degrees: f32,
    pub turn_degrees: f32,
    /// It moves only once facing its way within this (+0x30).
    pub facing_degrees: f32,
    /// It stops this far short of its point (+0x34).
    pub arrive: f32,
}

/// Flying, as the flyer does: its walker's flag 4 (`flyer_init`) leaves out gravity and the
/// ground, and it steers level, so its height is its own to keep.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Flight {
    /// The height over the ground below it that it eases to as it wanders and chases
    /// (pvar +0x398, `approach_eased`); `None` (the game's −1, Veldin's) holds the height it
    /// has.
    pub hover: Option<f32>,
    /// u/s² and u/s of that easing.
    pub climb_accel: f32,
    pub climb_speed: f32,
    /// Its model's origin above the bottom of its body, which is its feet in the kit.
    pub origin: f32,
}

/// How a dropship's cargo comes out: launched from the drop point, growing to its size as
/// it falls, until it lands (the grunt's states 0x13 and 0x14, the beamer's 0x11).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DropOut {
    /// The sequence it falls with.
    pub sequence: u8,
    /// u/s of its launch along its facing and up.
    pub along: f32,
    pub up: f32,
    /// Its size at the drop, as a share of its own, and how fast it grows to it (a second).
    pub size_from: f32,
    pub grow: f32,
    /// u/s² while it rises and as it falls, and its fastest fall, u/s.
    pub rise_gravity: f32,
    pub fall_gravity: f32,
    pub fall_speed: f32,
    /// The share of its speed across it keeps each tick.
    pub keep: f32,
    /// Landed, the sequence it plays before it fights; without, it stands at once.
    pub land: Option<u8>,
}

/// Walking round home while calm (state 4).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Wander {
    /// Each point it walks to is this far from home, a random way.
    pub near: f32,
    pub far: f32,
    /// This near its point it picks another.
    pub arrived: f32,
    /// How long it wanders before it stands.
    pub ticks: (u32, u32),
    pub walker: Walker,
    /// Its body turns to the point by this, and it walks the way it faces.
    pub body_turn_accel_degrees: f32,
    pub body_turn_degrees: f32,
}

/// The swing (state 10).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Swing {
    /// It swings with its prey this near across the ground, within `face_degrees` of its
    /// facing.
    pub range: f32,
    pub face_degrees: f32,
    /// The ticks of the swing's sequence, after its blend, through which its ball hits.
    pub hit_ticks: (u32, u32),
    /// The ball: its radius, and where it is from the feet at size 1: the game's is on a
    /// point of its model (the grunt's 1, the gunner's 0), which moves through the swing;
    /// the kit's stays where the point is halfway through.
    pub radius: f32,
    pub ahead: f32,
    pub height: f32,
    /// To its right (the thrower's blade swings across it).
    #[serde(default)]
    pub across: f32,
    pub hit: HeroHit,
    /// It moves through the swing: the gunner's lunge.
    #[serde(default)]
    pub lunge: Option<Leap>,
}

/// Balls that hurt through some of its walk's ticks while it chases (the beamer's, on its
/// points 0 and 1 through frames 7–12 and past 15 of sequence 8).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Stomp {
    pub sequence: u8,
    /// The ticks of the sequence through which each ball hurts, once each time round.
    pub ticks: [(u32, u32); 2],
    /// The balls: their radius, and where each is from the feet at size 1: the game's are
    /// on its model's points 0 and 1, moving with its feet; the kit's stay where the points
    /// are halfway through.
    pub radius: f32,
    pub balls: [Point; 2],
    pub hit: HeroHit,
}

/// A place on its body from its feet, along its facing, to its right and up.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub ahead: f32,
    #[serde(default)]
    pub across: f32,
    pub height: f32,
}

impl Point {
    /// Where it is on `enemy`, its model scaled by `size`.
    pub(super) fn on(&self, enemy: &EnemyMotion, size: f32) -> Vec3 {
        self.turned(enemy, size, enemy.yaw)
    }

    /// The same with its body turned to `yaw` from the waist.
    pub(super) fn turned(&self, enemy: &EnemyMotion, size: f32, yaw: f32) -> Vec3 {
        let ahead = facing(yaw);
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        enemy.position + (ahead * self.ahead + right * self.across + Vec3::Y * self.height) * size
    }
}

/// Where a ball on its `path` is, by ticks into its sequence: none before the path's first
/// tick, and where it ends from its last on.
pub(super) fn along(path: &[(u32, Point)], ticks: u32) -> Option<Point> {
    let (first, last) = (path.first()?, path.last()?);
    if ticks < first.0 {
        return None;
    }
    let between = path.windows(2).find(|pair| ticks < pair[1].0);
    Some(between.map_or(last.1, |pair| {
        let [(from, a), (to, b)] = [pair[0], pair[1]];
        let share = (ticks - from) as f32 / (to - from) as f32;
        Point {
            ahead: a.ahead.lerp(b.ahead, share),
            across: a.across.lerp(b.across, share),
            height: a.height.lerp(b.height, share),
        }
    }))
}

/// A move through some of a sequence's ticks (after its blend): along its facing at
/// `speed` u/s (back where negative), springing `height` u up at its start [the game's
/// height curve is approximated by a jump].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Leap {
    pub ticks: (u32, u32),
    pub speed: f32,
    pub height: f32,
}

/// The gunner's step back after its lunge (state 0x12).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StepBack {
    pub sequence: u8,
    /// Back at `speed` u/s through the sequence's first `ticks`; at tick `until`, the hop.
    pub ticks: u32,
    pub speed: f32,
    pub until: u32,
}

/// The gunner's gun: aimed (state 0xC), fired (0xD) and lowered (0xE); the beamer's
/// wind-up (0xC) and cast (0xE), a beam from each hand; and the flyer's attack (0xC), four
/// shots, and its hover (0xD).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Gun {
    /// It aims with its prey this near across the ground, within `face_degrees` of its
    /// facing; this overrides the swing.
    pub range: f32,
    pub face_degrees: f32,
    /// Raising it, turning to the prey by its own walker's turn (°/s², °/s), its sequence
    /// at `aim_rate` speed; without, it fires from the chase.
    pub aim: Option<u8>,
    pub aim_rate: f32,
    pub turn_accel_degrees: f32,
    pub turn_degrees: f32,
    /// Firing: one shot `fire_tick` ticks into the sequence, which then slows to
    /// `fire_rate`, and another at `again_tick` from its other hand.
    pub fire: u8,
    pub fire_tick: u32,
    #[serde(default)]
    pub again_tick: Option<u32>,
    pub fire_rate: f32,
    /// Instead, this many shots, one each time the sequence comes to `fire_tick`, from its
    /// right and left in turn, firing on through the sequence's ends (the flyer's +0x394).
    #[serde(default)]
    pub volley: Option<u8>,
    /// It turns to its prey as it fires, by the aim's turn (the flyer's `walker_face`).
    #[serde(default)]
    pub turns_firing: bool,
    /// Lowering it; without, it hovers or chases from the fire's end.
    pub lower: Option<u8>,
    /// Hovering after it (the flyer's state 0xD).
    #[serde(default)]
    pub hover: Option<Hover>,
    /// Where the shot leaves, from its feet (its classes are all size 1): the first to its
    /// right by `muzzle_across`, the other to its left. The game's are points of its model
    /// as the shot leaves: the gun's point 0 (on the gunner's point 1), the beamer's points
    /// 3 and 2, the flyer's 1 and 0.
    pub muzzle_height: f32,
    pub muzzle_ahead: f32,
    #[serde(default)]
    pub muzzle_across: f32,
    pub shot: ShotDef,
    /// Shots go at its prey's feet (the target's place, pvar +0x220: the flyer's), not its
    /// middle (the gunner's).
    #[serde(default)]
    pub at_feet: bool,
    /// Its shots are beams (`beamer_beam_spawn`).
    #[serde(default)]
    pub beam: Option<Beam>,
}

/// Where a beam is aimed: its prey's feet raised `aim_height`, less `hero_drop` for a hero
/// (Veldin's variant's 4 u), the rise to it capped at `rise_cap`; its speed and the rest are
/// the gun's `shot`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Beam {
    pub aim_height: f32,
    pub hero_drop: f32,
    pub rise_cap: f32,
}

/// Holding still after firing, then the chase in `then`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Hover {
    pub sequence: u8,
    pub blend: u32,
    pub ticks: (u32, u32),
    pub then: u8,
}

/// The hop back after the swing (state 0xC).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Hop {
    /// The ticks of the hop's sequence it moves through.
    pub ticks: (u32, u32),
    /// u/s back.
    pub back_speed: f32,
    /// How high it hops [the game's height curve is approximated by a jump].
    pub height: f32,
}

/// A hit's reaction (`enemy_take_hit`, `enemy_react`, `enemy_react_update`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct React {
    /// Shares of its most health: a hit of at least `big` is grade 3, of at least `small`
    /// grade 2, else a flinch (grade 1), which gets no reaction at all (`enemy_react`).
    pub small: f32,
    pub big: f32,
    /// u/s of launch across and up for a kill (grade 4); grade 2 takes half, grade 3 three
    /// quarters. This and the numbers below are for the hits whose
    /// sequences carry no launch of their own (`hit_launch` and the rest).
    pub across: f32,
    pub up: f32,
    /// u/s² while it rises and as it falls.
    pub rise_gravity: f32,
    pub fall_gravity: f32,
    /// In the air its speed across eases towards `drift` by `drift_ease` u/s²; landed, it
    /// brakes by that and its fall's.
    pub drift: f32,
    pub drift_ease: f32,
    /// The launches its model's own sequences carry, taken whole in place of the numbers
    /// above (0x42A9F0 in the Crash Site's image): `hit`'s (tagged kind 0), `big_hit`'s
    /// (kind 1) and the two of `die` (kind 3).
    #[serde(default)]
    pub hit_launch: Option<Launch>,
    #[serde(default)]
    pub big_hit_launch: Option<Launch>,
    #[serde(default)]
    pub die_launches: Option<(Launch, Launch)>,
}

/// How a hit throws it: u/s across and up, and u/s² as it rises, as it falls and off its
/// speed across. The game draws each but the fall's within 10–15% either way [left out].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Launch {
    pub across: f32,
    pub up: f32,
    pub rise_gravity: f32,
    pub fall_gravity: f32,
    pub drift_ease: f32,
}

/// What landing leaves of a thrown body's speed (0.9 a frame for three frames), and of
/// its fall's rate as it then brakes by that (0.95 a frame for six) (`enemy_react_update`).
const LANDED_SPEED: f32 = 0.729;
const LANDED_BRAKE: f32 = 0.735;

impl Grunt {
    /// The launch of a hit of `grade`, playing `sequence` (`enemy_react`).
    fn launch_of(&self, grade: u8, sequence: u8) -> Launch {
        let react = &self.react;
        let own = match grade {
            2 => react.hit_launch,
            3 => react.big_hit_launch.or(react.hit_launch),
            4 => react.die_launches.map(|(first, second)| {
                if sequence == self.sequences.die[0] {
                    first
                } else {
                    second
                }
            }),
            _ => None,
        };
        let share = match grade {
            2 => 0.5,
            3 => 0.75,
            4 => 1.0,
            _ => 0.0,
        };
        own.unwrap_or(Launch {
            across: react.across * share,
            up: react.up * share,
            rise_gravity: react.rise_gravity,
            fall_gravity: react.fall_gravity,
            drift_ease: react.drift_ease,
        })
    }
}

/// Its class's sequences, and each one's length in ticks (class 0x16BD in Veldin's core).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Sequences {
    pub stand: u8,
    pub idle: [u8; 2],
    pub walk: u8,
    pub run: u8,
    pub land: u8,
    pub hop: u8,
    pub die: [u8; 2],
    pub taunt: u8,
    /// A hit below a kill [placeholder: the class's own reaction table isn't read].
    pub hit: u8,
    /// A grade 3 hit's, where it has one of its own.
    #[serde(default)]
    pub big_hit: Option<u8>,
    /// Standing once home (`goes_home`); without, its first idle.
    #[serde(default)]
    pub home: Option<u8>,
    pub swing: u8,
    /// Each sequence's ticks, by number; one missing lasts 60.
    #[serde(with = "sequence_ticks")]
    pub ticks: [u32; MAX_SEQUENCES],
}

/// The most sequences a class's rules give lengths for.
pub const MAX_SEQUENCES: usize = 32;

/// The lengths as a list of up to [`MAX_SEQUENCES`].
pub(super) mod sequence_ticks {
    use super::MAX_SEQUENCES;
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

    pub fn serialize<S: Serializer>(
        ticks: &[u32; MAX_SEQUENCES],
        to: S,
    ) -> Result<S::Ok, S::Error> {
        let used = ticks
            .iter()
            .rposition(|&t| t != 0)
            .map_or(0, |last| last + 1);
        ticks[..used].serialize(to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        from: D,
    ) -> Result<[u32; MAX_SEQUENCES], D::Error> {
        let list = Vec::<u32>::deserialize(from)?;
        if list.len() > MAX_SEQUENCES {
            return Err(D::Error::custom(format!(
                "{} sequences' ticks, more than {MAX_SEQUENCES}",
                list.len()
            )));
        }
        let mut ticks = [0; MAX_SEQUENCES];
        ticks[..list.len()].copy_from_slice(&list);
        Ok(ticks)
    }
}

impl Sequences {
    /// Sequence `sequence`'s ticks at speed 1.
    pub fn length(&self, sequence: u8) -> u32 {
        self.ticks
            .get(usize::from(sequence))
            .copied()
            .filter(|&ticks| ticks != 0)
            .unwrap_or(60)
    }
}

/// What it does (its +0x20), by the game's numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GruntState {
    /// 2: holds still until its sequence ends.
    Stand,
    /// 4: walks round home.
    Wander,
    /// 8: runs at its prey.
    Chase,
    /// 10; the gunner's lunge, 0x10.
    Swing,
    /// The gunner's 0x12.
    StepBack,
    /// 0xC: hops back; the gunner's 0x14.
    Hop,
    /// The gunner's 0xC, 0xD and 0xE: raising its gun, firing, lowering it; the picket's
    /// 4 is its `Fire`.
    Aim,
    Fire,
    Lower,
    /// The flyer's 0xD, after firing.
    Hover,
    /// The flyer's 5: going home after giving up.
    Home,
    /// The gunboat's 4, 6 and 7: turning to its prey, sweeping, and a burst.
    Turn,
    Sweep,
    Burst,
    /// 0xD.
    Taunt,
    /// 0x10: a hit's reaction.
    React,
    /// Killed: its death's flight, then the demo's respawn.
    Dead,
    /// Hidden until a dropship brings it in (the grunt's 0xFD, the beamer's 0x10); a
    /// dropship parked (its pilot's 1).
    Waiting,
    /// Out of a dropship and falling (the grunt's 0x13, the beamer's 0x11).
    Thrown,
    /// Down from the drop (the grunt's 0x14).
    Land,
    /// The thrower's 0xD, throwing its blade; 0x11 and 0x12, stepping aside while it is
    /// out; 0x13, catching it.
    Throw,
    Strafe,
    Catch,
    /// Sitting until it notices prey (the thrower's 1).
    Sit,
    /// A dropship on its route (its pilot's 3 in, 5 out) and at its stop (4).
    Fly,
    Unload,
    /// The stinger's 5: backing off from its prey after a strike.
    BackOff,
    /// The plant's 1 from its set-up: out of sight and reach under the ground.
    Buried,
    /// The plant's 3: rising out of it.
    Rise,
    /// The trooper's 0xC, aiming before it fires (the bruiser's 0xE), and 0xD, ducked behind
    /// something.
    Aimed,
    Cover,
    /// The boss's 0xE, closing in at a walk; 0xA to 0xC, dodging the wrench; 5, running to
    /// its perch; 6, leaping up to it; 7 and 8, on it; and 9, dropping back down.
    Stalk,
    Dodge,
    Retreat,
    Leap,
    Perch,
    Drop,
    /// The strider's 0x17 to 0x19, its tubes opening; 0x1A, sending up its missiles; 0x1B
    /// and 0x1C, closing them again.
    Brace,
    Launch,
    Settle,
    /// The hover guard's, as a torso: 0x1E, falling; 0x1F, waiting for prey; 0x20, dragging
    /// itself at it; and 0x21, swiping with one hand.
    TorsoFall,
    TorsoWait,
    TorsoCrawl,
    Claw,
}

/// What it has noticed (its +0x95).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GruntMode {
    /// 1.
    Calm,
    /// 2: looks with the wider sight until its alert runs out.
    Alerted,
    /// 3.
    Fighting,
    /// 4 (the gunner's 7): reacting to a hit.
    Reacting,
}

/// The grunt's own state beside the shared [`EnemyMotion`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GruntMind {
    pub state: GruntState,
    pub mode: GruntMode,
    /// Ticks in the state, and in the mode.
    pub state_ticks: u32,
    pub mode_ticks: u32,
    /// Its size against its class's.
    pub size: f32,
    pub death_sequence: u8,
    /// Which tick of `search_every` it looks on, and its ticks alive.
    pub search_phase: u32,
    pub age: u32,
    /// The calm wait before chasing, the alert left, the wander left and the hover left.
    pub notice: u32,
    pub alert: u32,
    pub wander_left: u32,
    #[serde(default)]
    pub hover_left: u32,
    /// The point it wanders to.
    pub point: [f32; 3],
    /// Where it last saw its prey.
    pub last_seen: [f32; 3],
    /// The walker's speed along its way, u/s, and its turn, radians/s.
    pub speed: f32,
    pub turn: f32,
    /// The sequence it plays, ticks into it, the blend's ticks left and how many it has
    /// started, so its looks start a sequence again when it is played again.
    pub sequence: u8,
    pub sequence_ticks: u32,
    pub blend_left: u32,
    pub plays: u32,
    /// The sequence's speed (the moby's +0x48), and the part of a tick it has run beyond
    /// `sequence_ticks`.
    pub rate: f32,
    pub part: f32,
    /// The shots its gun has fired this time.
    pub fired: u8,
    /// The hit's grade it reacts to, and the last hit's push (u/s).
    pub grade: u8,
    pub push: [f32; 3],
    /// Off the ground in a hit's flight.
    pub flying: bool,
    /// The gunboat's gun, and the picket's ([`GruntMind::gun`]). This, the flock's and the
    /// blade's are none for the kinds without them, which keeps the state the others send
    /// in a synced game small.
    #[serde(default)]
    pub turret: Option<super::gunboat::TurretMind>,
    /// Its size against its full size, below 1 while it grows out of a dropship.
    #[serde(default = "full")]
    pub growth: f32,
    /// A dropship's run.
    #[serde(default)]
    pub run: super::dropship::RunMind,
    /// A flock member's place on its loop, from its first tick.
    #[serde(default)]
    pub flock: Option<super::flock::FlockMind>,
    /// The thrower's blade while it is out of its hand: none in its hand.
    #[serde(default)]
    pub blade: Option<super::thrower::BladeMind>,
    /// The stinger's chase angle and bob, drawn as it starts.
    #[serde(default)]
    pub sting: Option<super::stinger::StingMind>,
    /// The trooper's top half, or the ranger's.
    #[serde(default)]
    pub top: Option<super::trooper::TopMind>,
    /// The flying sparker's speed up and down, u/s.
    #[serde(default)]
    pub rise: Option<f32>,
    /// Where the drone began to drift.
    #[serde(default)]
    pub ring: Option<[f32; 3]>,
    /// The boss's stage, and what it has taken.
    #[serde(default)]
    pub boss: Option<super::boss::BossMind>,
    /// The marauder's jetpack, places and turn from the waist.
    #[serde(default)]
    pub marauder: Option<MarauderMind>,
    /// The arcer or the strider goes back along its patrol, from its last point to its
    /// first.
    #[serde(default)]
    pub back: bool,
    /// The strider's errand, spot and guns.
    #[serde(default)]
    pub strider: Option<super::strider::StriderMind>,
    /// The hover guard's pieces, place and turn.
    #[serde(default)]
    pub guard: Option<super::guard::GuardMind>,
}

fn full() -> f32 {
    1.0
}

impl GruntMind {
    /// Set up as `grunt_init` does, wandering.
    pub fn new(rules: &Grunt, enemy: &EnemyMotion, rng: &mut SimRng) -> Self {
        let size = rng.range_f32(rules.size.0, rules.size.1);
        let death_sequence = rules.sequences.die[rng.below(2) as usize];
        let mut mind = Self {
            state: GruntState::Wander,
            mode: GruntMode::Calm,
            state_ticks: 0,
            mode_ticks: 0,
            size,
            death_sequence,
            search_phase: rng.below(rules.search_every.max(1)),
            age: 0,
            notice: 0,
            alert: 0,
            wander_left: 0,
            hover_left: 0,
            point: enemy.home.to_array(),
            last_seen: enemy.home.to_array(),
            speed: 0.0,
            turn: 0.0,
            sequence: rules.sequences.walk,
            sequence_ticks: 0,
            blend_left: 0,
            plays: 0,
            rate: 1.0,
            part: 0.0,
            fired: 0,
            grade: 0,
            push: [0.0; 3],
            flying: false,
            turret: None,
            growth: 1.0,
            run: Default::default(),
            flock: None,
            blade: None,
            sting: rules
                .sting
                .map(|sting| super::stinger::StingMind::new(&sting, rng)),
            top: None,
            rise: None,
            ring: None,
            boss: rules.boss.map(|_| Default::default()),
            marauder: rules.marauder.as_ref().map(MarauderMind::new),
            back: false,
            strider: None,
            guard: None,
        };
        mind.enter_mode(GruntMode::Calm);
        // A dropship, its cargo and a boss's waves start out of play.
        if rules.dropship.is_some() || (enemy.group.is_some() && rules.boss.is_none()) {
            mind.enter(GruntState::Waiting);
        } else {
            mind.start(rules, enemy, rng);
        }
        mind
    }

    /// Its class's own first state in play.
    fn start(&mut self, rules: &Grunt, enemy: &EnemyMotion, rng: &mut SimRng) {
        let mind = self;
        if let Some(sits) = rules.sits {
            mind.enter(GruntState::Sit);
            mind.play(sits, 0, true);
        } else if let Some(plant) = &rules.plant {
            mind.enter(GruntState::Buried);
            mind.play(plant.buried, 0, true);
            mind.notice = between(rng, rules.notice_ticks);
        } else if rules.crawler.is_some() {
            mind.enter(GruntState::Stand);
            mind.play(rules.sequences.stand, 0, true);
        } else if let Some(lurker) = &rules.lurker {
            mind.enter(GruntState::Buried);
            mind.play(lurker.hidden, 0, true);
        } else if rules.heavy.is_some() || rules.drone.is_some() || rules.boss.is_some() {
            mind.enter(GruntState::Stand);
            mind.play(rules.sequences.stand, 0, true);
            mind.notice = between(rng, rules.notice_ticks);
        } else if let Some(sparker) = &rules.sparker {
            super::sparker::start(enemy, mind, rules, sparker, rng);
        } else if rules.trooper.is_some() {
            super::trooper::start(enemy, mind, rules, rng);
        } else if let Some(ranger) = &rules.ranger {
            super::ranger::start(enemy, mind, rules, ranger, rng);
        } else if let Some(marauder) = &rules.marauder {
            super::marauder::start(mind, rules, marauder, rng);
        } else if let Some(arcer) = &rules.arcer {
            super::arcer::start(enemy, mind, rules, arcer, rng);
        } else if let Some(strider) = &rules.strider {
            super::strider::start(enemy, mind, rules, strider);
        } else if let Some(gnome) = &rules.gnome {
            super::gnome::start(mind, rules, gnome, rng);
        } else if let Some(guard) = &rules.guard {
            super::guard::start(mind, rules, guard, rng);
        }
    }

    /// The shared state its looks and the others read.
    pub fn shared_state(&self) -> EnemyState {
        match self.state {
            GruntState::Stand | GruntState::Sit | GruntState::TorsoWait => EnemyState::Idle,
            GruntState::Wander | GruntState::Home | GruntState::Fly | GruntState::Unload => {
                EnemyState::Patrol
            }
            GruntState::Waiting | GruntState::Buried => EnemyState::Waiting,
            GruntState::Thrown | GruntState::Land => EnemyState::Aggro,
            GruntState::Chase
            | GruntState::StepBack
            | GruntState::Hop
            | GruntState::Taunt
            | GruntState::Hover
            | GruntState::Turn
            | GruntState::Strafe
            | GruntState::Catch
            | GruntState::BackOff
            | GruntState::Rise
            | GruntState::Cover
            | GruntState::Stalk
            | GruntState::Dodge
            | GruntState::Retreat
            | GruntState::Leap
            | GruntState::Perch
            | GruntState::Drop
            | GruntState::TorsoFall
            | GruntState::TorsoCrawl => EnemyState::Aggro,
            GruntState::Swing
            | GruntState::Aim
            | GruntState::Aimed
            | GruntState::Fire
            | GruntState::Lower
            | GruntState::Sweep
            | GruntState::Burst
            | GruntState::Throw
            | GruntState::Brace
            | GruntState::Launch
            | GruntState::Settle
            | GruntState::Claw => EnemyState::Attack,
            GruntState::React => EnemyState::Hurt,
            GruntState::Dead => EnemyState::Dead,
        }
    }

    /// The gunboat's or the picket's gun, at rest until first used.
    pub(super) fn gun(&mut self) -> &mut super::gunboat::TurretMind {
        self.turret.get_or_insert_default()
    }

    pub(super) fn enter(&mut self, state: GruntState) {
        self.state = state;
        self.state_ticks = 0;
    }

    pub(super) fn enter_mode(&mut self, mode: GruntMode) {
        self.mode = mode;
        self.mode_ticks = 0;
    }

    /// Plays `sequence` from its start after a blend of `blend` ticks
    /// (`moby_anim_blend`), unless it already plays it and `again` is false.
    pub(super) fn play(&mut self, sequence: u8, blend: u32, again: bool) {
        if self.sequence == sequence && !again {
            return;
        }
        self.sequence = sequence;
        self.sequence_ticks = 0;
        self.part = 0.0;
        self.rate = 1.0;
        self.blend_left = blend;
        self.plays += 1;
    }

    /// The same from `from` ticks into it.
    pub(super) fn play_from(&mut self, sequence: u8, from: u32, blend: u32) {
        self.play(sequence, blend, true);
        self.sequence_ticks = from;
    }

    /// Ticks into the sequence, once its blend is done.
    pub(super) fn ticks_in_sequence(&self) -> Option<u32> {
        (self.blend_left == 0).then_some(self.sequence_ticks)
    }
}

/// A hit of `damage` pushing it at `push` (u/s), graded against its most health.
pub fn struck(enemy: &mut EnemyMotion, def: &EnemyDef, rules: &Grunt, damage: f32, push: Vec3) {
    let Some(mind) = enemy.grunt.as_mut() else {
        return;
    };
    if mind.state == GruntState::Dead {
        return;
    }
    mind.push = push.to_array();
    let most = def.hitpoints.max(f32::EPSILON);
    let grade = if damage >= most * rules.react.big {
        3
    } else if damage >= most * rules.react.small {
        2
    } else {
        1
    };
    if let Some(boss) = &mut mind.boss {
        boss.taken += damage;
    }
    // A hover guard loses its pieces; nothing stops its torso.
    if let (Some(guard), Some(own)) = (&rules.guard, &mut mind.guard)
        && super::guard::struck(own, guard, damage, most)
    {
        return;
    }
    // No hit moves a marauder on its jetpack but the one that knocks it off, straight back.
    if let (Some(rules_of), Some(own)) = (&rules.marauder, &mut mind.marauder)
        && own.flies
    {
        if own.knocked_off(rules_of, damage, most) {
            mind.push = [0.0; 3];
            react(enemy, rules, 3);
        }
        return;
    }
    // A strider stands through every hit, and flinches at the bigger ones.
    if let Some(strider) = &rules.strider {
        if let Some(mut mind) = enemy.grunt.take() {
            super::strider::struck(enemy, &mut mind, rules, strider, grade);
            enemy.grunt = Some(mind);
        }
        return;
    }
    // A lesser hit doesn't cut into a reaction still in the air (`enemy_take_hit`).
    if mind.mode == GruntMode::Reacting && mind.flying && grade <= mind.grade {
        return;
    }
    // A flock's member has no hit but its last (`flock_fly`).
    if rules.flock.is_some() {
        return;
    }
    // A plant stands rooted through a hit, and its next tick goes on from it (its
    // sub-mode 3).
    if let Some(plant) = &rules.plant {
        mind.enter_mode(GruntMode::Reacting);
        mind.enter(GruntState::React);
        mind.play(plant.hurt, 10, true);
        return;
    }
    // A dropship flies on through a hit, playing its own (its pilot's sub-mode 3).
    if let Some(dropship) = &rules.dropship {
        if grade >= 2 {
            super::dropship::flinch(mind, dropship);
        }
        return;
    }
    if grade == 1 {
        return;
    }
    // A boss staggers only so often (its reaction block's +0xBC).
    if let (Some(rules), Some(boss)) = (&rules.boss, &mut mind.boss) {
        if boss.steady > 0 {
            return;
        }
        boss.steady = rules.steady_ticks;
    }
    react(enemy, rules, grade);
}

/// Its health ran out: the death's sequence and flight, from the last hit's push.
pub fn killed(enemy: &mut EnemyMotion, rules: &Grunt) {
    if enemy.grunt.is_none() {
        return;
    }
    if rules.strider.is_some() {
        if let Some(mut mind) = enemy.grunt.take() {
            super::strider::killed(enemy, &mut mind);
            enemy.grunt = Some(mind);
        }
        return;
    }
    react(enemy, rules, 4);
    // A smaller crawler tumbles away from its hitter (its state 8).
    if let Some(tumble) = rules.crawler.and_then(|crawler| crawler.tumble)
        && let Some(mut mind) = enemy.grunt.take()
    {
        super::crawler::start_tumble(enemy, &mut mind, &tumble);
        enemy.grunt = Some(mind);
    }
}

/// Made calm by a gun's affliction (infected, or a duck).
pub fn calm(enemy: &mut EnemyMotion, rules: &Grunt) {
    if let Some(mind) = enemy.grunt.as_mut()
        && mind.state != GruntState::Dead
    {
        mind.enter_mode(GruntMode::Calm);
        mind.enter(GruntState::Wander);
        mind.play(rules.sequences.walk, 10, false);
    }
}

fn react(enemy: &mut EnemyMotion, rules: &Grunt, grade: u8) {
    let yaw = enemy.yaw;
    let Some(mind) = enemy.grunt.as_mut() else {
        return;
    };
    let sequence = if grade == 4 {
        mind.death_sequence
    } else {
        rules
            .sequences
            .big_hit
            .filter(|_| grade == 3)
            .unwrap_or(rules.sequences.hit)
    };
    let push = Vec3::from_array(mind.push);
    // The push's way across, or back from its facing without one (`enemy_take_hit`).
    let away = flat(push).try_normalize().unwrap_or(-facing(yaw));
    let launch = rules.launch_of(grade, sequence);
    let across = away * launch.across;
    enemy.velocity = Vec3::new(across.x, launch.up, across.z);
    enemy.yaw = yaw_of(-away);
    // A flyer has no fall to land from, and some hits don't throw it.
    mind.flying = rules.flight.is_none() && (launch.across > 0.0 || launch.up > 0.0);
    mind.speed = launch.across;
    mind.grade = grade;
    mind.play(sequence, 3, true);
    if grade == 4 {
        mind.enter(GruntState::Dead);
        enemy.state = EnemyState::Dead;
        enemy.ticks = 0;
    } else {
        mind.enter(GruntState::React);
        mind.enter_mode(GruntMode::Reacting);
    }
}

/// One tick of a grunt.
pub fn step(
    enemy: &mut EnemyMotion,
    def: &EnemyDef,
    rules: &Grunt,
    around: &Surroundings,
    rng: &mut SimRng,
) -> Outcome {
    let mut outcome = Outcome::default();
    enemy.infected = enemy.infected.saturating_sub(1);
    let mut mind = match enemy.grunt.take() {
        Some(mind) => mind,
        None => GruntMind::new(rules, enemy, rng),
    };

    if mind.state == GruntState::Dead {
        // Its blade goes with it (0x34B7D8).
        mind.blade = None;
        if enemy.ticks == def.death_ticks {
            outcome.vanished = true;
        }
        if enemy.ticks >= def.death_ticks + def.respawn_ticks {
            brain::respawn(enemy);
            outcome.respawned = true;
            return outcome;
        }
        let tumble = rules.crawler.and_then(|crawler| crawler.tumble);
        if let Some(tumble) = tumble.filter(|_| enemy.ticks < def.death_ticks) {
            let burst =
                super::crawler::tumble(enemy, &mut mind, rules, &tumble, around, rng, &mut outcome);
            brain::travel(enemy, def, None, around);
            // It bursts: gone next tick.
            if burst {
                enemy.ticks = def.death_ticks - 1;
            }
        } else if enemy.ticks < def.death_ticks {
            if rules.flight.is_some() {
                brake(enemy, &mut mind, &rules.chase);
                brain::glide(enemy, def, around);
            } else {
                fly(enemy, &mut mind, def, rules, around);
            }
        }
        tick_sequence(&mut mind, rules);
        enemy.ticks += 1;
        enemy.grunt = Some(mind);
        return outcome;
    }

    let state = mind.state;
    if let Some(dropship) = &rules.dropship {
        super::dropship::think(enemy, &mut mind, def, rules, dropship, around, &mut outcome);
        settle(enemy, mind, rules, state, &mut outcome);
        return outcome;
    }
    if let Some(flock) = &rules.flock {
        if mind.state != GruntState::Wander {
            mind.enter(GruntState::Wander);
            mind.play(rules.sequences.walk, 0, true);
        }
        super::flock::think(enemy, &mut mind, flock, rng);
        settle(enemy, mind, rules, state, &mut outcome);
        return outcome;
    }
    match mind.state {
        // Hidden until a dropship lets it out (`drop_out`).
        GruntState::Waiting => {
            enemy.velocity = Vec3::ZERO;
            settle(enemy, mind, rules, state, &mut outcome);
            return outcome;
        }
        GruntState::Thrown | GruntState::Land => {
            drop_in(enemy, &mut mind, def, rules, around, rng);
            settle(enemy, mind, rules, state, &mut outcome);
            return outcome;
        }
        _ => {}
    }

    if (mind.age + mind.search_phase).is_multiple_of(rules.search_every.max(1)) {
        search(enemy, &mind, def, rules, around);
    }
    let prey = brain::prey(enemy, around);
    if let Some(prey) = prey {
        mind.last_seen = prey.feet.to_array();
    }
    let state = if let Some(turret) = &rules.turret {
        let state = mind.state;
        super::gunboat::think(enemy, &mut mind, rules, turret, around, &mut outcome);
        state
    } else if let Some(picket) = &rules.picket {
        let state = mind.state;
        super::picket::think(enemy, &mut mind, rules, picket, around, &mut outcome);
        state
    } else if let Some(plant) = &rules.plant {
        let state = mind.state;
        super::plant::think(enemy, &mut mind, rules, plant, around, rng, &mut outcome);
        state
    } else if let Some(crawler) = &rules.crawler {
        let state = mind.state;
        super::crawler::think(
            enemy,
            &mut mind,
            def.radius,
            rules,
            crawler,
            around,
            rng,
            &mut outcome,
        );
        state
    } else if let Some(lurker) = &rules.lurker {
        let state = mind.state;
        super::lurker::think(enemy, &mut mind, rules, lurker, around, rng, &mut outcome);
        state
    } else if let Some(heavy) = &rules.heavy {
        let state = mind.state;
        super::heavy::think(enemy, &mut mind, rules, heavy, around, rng, &mut outcome);
        state
    } else if let Some(sparker) = &rules.sparker {
        let state = mind.state;
        super::sparker::think(enemy, &mut mind, rules, sparker, around, rng, &mut outcome);
        state
    } else if let Some(trooper) = &rules.trooper {
        let state = mind.state;
        super::trooper::think(enemy, &mut mind, rules, trooper, around, rng, &mut outcome);
        state
    } else if let Some(ranger) = &rules.ranger {
        let state = mind.state;
        super::ranger::think(enemy, &mut mind, rules, ranger, around, rng, &mut outcome);
        state
    } else if let Some(drone) = &rules.drone {
        let state = mind.state;
        super::drone::think(enemy, &mut mind, rules, drone, around, rng, &mut outcome);
        state
    } else if let Some(marauder) = &rules.marauder {
        let state = mind.state;
        super::marauder::think(enemy, &mut mind, rules, marauder, around, rng, &mut outcome);
        state
    } else if let Some(arcer) = &rules.arcer {
        let state = mind.state;
        super::arcer::think(enemy, &mut mind, rules, arcer, around, rng, &mut outcome);
        state
    } else if let Some(strider) = &rules.strider {
        let state = mind.state;
        super::strider::think(enemy, &mut mind, rules, strider, around, rng, &mut outcome);
        state
    } else if let Some(gnome) = &rules.gnome {
        let state = mind.state;
        super::gnome::think(enemy, &mut mind, rules, gnome, around, rng, &mut outcome);
        state
    } else if let Some(guard) = &rules.guard {
        let state = mind.state;
        super::guard::think(enemy, &mut mind, rules, guard, around, rng, &mut outcome);
        state
    } else if let Some(boss) = &rules.boss {
        let state = mind.state;
        super::boss::think(
            enemy,
            &mut mind,
            def,
            rules,
            boss,
            around,
            rng,
            &mut outcome,
        );
        state
    } else {
        notice(enemy, &mut mind, rules, prey.is_some(), rng);
        let state = mind.state;
        let stung = rules.sting.as_ref().is_some_and(|sting| {
            super::stinger::act(enemy, &mut mind, rules, sting, around, rng, &mut outcome)
        });
        let fought = rules.bruiser.as_ref().is_some_and(|bruiser| {
            super::bruiser::act(enemy, &mut mind, rules, bruiser, around, rng, &mut outcome)
        });
        if !stung && !fought {
            act(enemy, &mut mind, def, rules, around, rng, &mut outcome);
        }
        if let Some(throw) = &rules.throw {
            let hand = throw.hand.on(enemy, mind.size);
            super::thrower::fly_blade(enemy, &mut mind, hand, &throw.blade, around, &mut outcome);
        }
        state
    };
    // Whatever it fired at a foe is meant for that one, not the heroes.
    if prey.is_some_and(|prey| prey.foe) {
        for shot in &mut outcome.shots {
            shot.turned = Some(around.me);
        }
    }

    if let Some(flight) = &rules.flight {
        if mind.state == GruntState::React {
            brake(enemy, &mut mind, &rules.chase);
        }
        let climbing = matches!(mind.state, GruntState::Wander | GruntState::Chase);
        match flight.hover.filter(|_| climbing) {
            Some(hover) => climb(enemy, flight, hover, around),
            // The flying sparker steers its own.
            None if rules.sparker.is_some() => {}
            None => enemy.velocity.y = 0.0,
        }
        brain::glide(enemy, def, around);
        if let Some(sting) = &rules.sting {
            super::stinger::heights(enemy, &mind, sting, around);
        }
    } else if mind.state == GruntState::React {
        fly(enemy, &mut mind, def, rules, around);
    } else if rules.trooper.is_some_and(|trooper| trooper.jet.is_some())
        || ((rules.gnome.is_some() || rules.guard.is_some()) && mind.state == GruntState::Rise)
        || mind.marauder.is_some_and(|own| own.flies)
        || matches!(
            mind.state,
            GruntState::Leap | GruntState::Perch | GruntState::Drop
        )
    {
        brain::glide(enemy, def, around);
    } else {
        brain::travel(enemy, def, None, around);
    }
    settle(enemy, mind, rules, state, &mut outcome);
    outcome
}

/// The end of a tick: its sequence on, its counts, the shared state its looks and the
/// others read; fallen out of the world, it comes back at home.
fn settle(
    enemy: &mut EnemyMotion,
    mut mind: GruntMind,
    rules: &Grunt,
    state: GruntState,
    outcome: &mut Outcome,
) {
    tick_sequence(&mut mind, rules);
    if mind.state == state {
        mind.state_ticks += 1;
    }
    mind.mode_ticks += 1;
    mind.age += 1;
    mind.alert = mind.alert.saturating_sub(1);

    let was = enemy.state;
    let shared = mind.shared_state();
    if shared != enemy.state {
        enemy.state = shared;
        enemy.ticks = 0;
    } else {
        enemy.ticks += 1;
    }
    // Gone to wait: out of reach until it comes back.
    outcome.hidden = shared == EnemyState::Waiting && was != EnemyState::Waiting;
    outcome.shown = shared != EnemyState::Waiting && was == EnemyState::Waiting;
    enemy.grunt = Some(mind);
    if enemy.position.y < enemy.home.y - brain::LOST_BELOW {
        brain::respawn(enemy);
        outcome.respawned = true;
    }
}

/// Put out of a dropship at `at` facing `yaw`, launched by its drop (its class's
/// interface 2, entry 1: `grunt_dropship_drop_out`, `beamer_drop_out`). False unless it
/// was waiting.
pub fn drop_out(enemy: &mut EnemyMotion, rules: &Grunt, at: Vec3, yaw: f32) -> bool {
    let (Some(mind), Some(drop)) = (enemy.grunt.as_mut(), rules.drop) else {
        return false;
    };
    if mind.state != GruntState::Waiting {
        return false;
    }
    enemy.position = at;
    enemy.yaw = yaw;
    enemy.velocity = facing(yaw) * drop.along + Vec3::Y * drop.up;
    enemy.on_ground = false;
    mind.growth = drop.size_from;
    mind.speed = 0.0;
    mind.turn = 0.0;
    mind.enter(GruntState::Thrown);
    mind.enter_mode(GruntMode::Calm);
    mind.play(drop.sequence, 0, true);
    enemy.state = mind.shared_state();
    enemy.ticks = 0;
    true
}

/// Brought into play where it waited, as its class starts (a boss's wave, shown by
/// `0x34EFD0`; a drone in place of one that died). False unless it was waiting.
pub fn wake(enemy: &mut EnemyMotion, rules: &Grunt, rng: &mut SimRng) -> bool {
    if rules.dropship.is_some() || rules.boss.is_some() {
        return false;
    }
    let Some(mut mind) = enemy.grunt.take() else {
        return false;
    };
    let waiting = mind.state == GruntState::Waiting;
    if waiting {
        mind.enter(GruntState::Wander);
        mind.enter_mode(GruntMode::Calm);
        mind.start(rules, enemy, rng);
        if let Some(drone) = &rules.drone {
            super::drone::relieve(&mut mind, drone);
        } else if let Some(guard) = &rules.guard {
            super::guard::relieve(&mut mind, rules, guard);
        }
        enemy.state = mind.shared_state();
        enemy.ticks = 0;
    }
    enemy.grunt = Some(mind);
    waiting
}

/// Falling out of a dropship, growing to its size, then landing (the grunt's states 0x13
/// and 0x14, the beamer's 0x11): it stays put until it lands, and wanders round where it
/// did after.
fn drop_in(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    def: &EnemyDef,
    rules: &Grunt,
    around: &Surroundings,
    rng: &mut SimRng,
) {
    let Some(drop) = rules.drop else {
        landed(enemy, mind, rules, around, rng);
        return;
    };
    mind.growth = (mind.growth + drop.grow * TICK).min(1.0);
    if mind.state == GruntState::Land {
        enemy.velocity = Vec3::new(0.0, enemy.velocity.y, 0.0);
        brain::travel(enemy, def, None, around);
        if sequence_ends(mind, rules) {
            landed(enemy, mind, rules, around, rng);
        }
        return;
    }
    let gravity = if enemy.velocity.y > 0.0 {
        drop.rise_gravity
    } else {
        drop.fall_gravity
    };
    let fall = (enemy.velocity.y - gravity * TICK).max(-drop.fall_speed);
    let across = flat(enemy.velocity) * drop.keep;
    // `travel` takes the demo's gravity off; this leaves the drop's.
    enemy.velocity = Vec3::new(across.x, fall + around.gravity * TICK, across.z);
    brain::travel(enemy, def, None, around);
    if enemy.on_ground {
        enemy.home = enemy.position;
        enemy.home_yaw = enemy.yaw;
        match drop.land {
            Some(sequence) => {
                mind.enter(GruntState::Land);
                mind.play(sequence, 3, true);
            }
            None => landed(enemy, mind, rules, around, rng),
        }
    }
}

/// Down and grown: after its prey if it has one (the grunt's chase from state 0x14), else
/// standing alert (the beamer's state 2).
fn landed(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    rules: &Grunt,
    around: &Surroundings,
    rng: &mut SimRng,
) {
    mind.growth = 1.0;
    if brain::prey(enemy, around).is_some() {
        mind.enter_mode(GruntMode::Fighting);
        mind.enter(GruntState::Chase);
        mind.play(rules.sequences.run, 10, false);
    } else {
        mind.enter_mode(GruntMode::Alerted);
        mind.alert = between(rng, rules.alerted_ticks);
        mind.enter(GruntState::Stand);
        mind.play(rules.sequences.stand, 10, false);
    }
}

/// `enemy_find_target`: the best living prey within its sight of home, by distance plus
/// distance × the angle off its facing, a hero's 20 less (`enemy_target_score`). Its prey
/// is a hero or an ally of theirs; turned, the enemies that aren't; a duck looks for
/// nothing.
fn search(
    enemy: &mut EnemyMotion,
    mind: &GruntMind,
    def: &EnemyDef,
    rules: &Grunt,
    around: &Surroundings,
) {
    let sight = if mind.mode == GruntMode::Calm {
        rules.calm_sight
    } else {
        rules.sight
    };
    let eye = enemy.position + Vec3::Y * (def.height * 0.8);
    let in_reach = |feet: Vec3| {
        flat(feet - enemy.home).length() <= sight
            && (feet.y - enemy.position.y).abs() <= rules.sight_height
    };
    let score = |at: Vec3| {
        let distance = at.distance(eye);
        distance + distance * angle_off(enemy.yaw, flat(at - eye))
    };
    enemy.target = None;
    enemy.foe = None;
    if enemy.duck {
        return;
    }
    let turned = brain::turned(enemy, around);
    let foe = around
        .enemies
        .iter()
        .filter(|other| brain::hunts(turned, other, around) && in_reach(other.position))
        .map(|other| (score(other.centre()), other.entity))
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if turned {
        enemy.foe = foe.map(|(_, entity)| entity);
        return;
    }
    let hero = around
        .heroes
        .iter()
        .filter(|hero| hero.alive && in_reach(hero.position))
        .map(|hero| (score(around.hero_shape.centre(hero.position)), hero.player))
        .min_by(|a, b| a.0.total_cmp(&b.0));
    match (hero, foe) {
        (Some((hero, _)), Some((ally, entity))) if ally < hero - HERO_FIRST => {
            enemy.foe = Some(entity);
        }
        (None, Some((_, entity))) => enemy.foe = Some(entity),
        (hero, _) => enemy.target = hero.map(|(_, player)| player),
    }
}

/// How much farther a hero may be than an ally of his and still be the one it goes after
/// (`enemy_target_score`).
const HERO_FIRST: f32 = 20.0;

/// The sub-mode's rules: when it starts chasing and when it gives up.
fn notice(enemy: &EnemyMotion, mind: &mut GruntMind, rules: &Grunt, prey: bool, rng: &mut SimRng) {
    match mind.mode {
        GruntMode::Calm => {
            if mind.mode_ticks == 0 {
                mind.notice = between(rng, rules.notice_ticks);
            }
            if prey && !enemy.is_tame() {
                if mind.notice == 0 {
                    chase(mind, rules, 10);
                } else {
                    mind.notice -= 1;
                }
            }
        }
        GruntMode::Alerted => {
            if prey {
                chase(mind, rules, 10);
            } else if mind.alert == 0 {
                mind.enter_mode(GruntMode::Calm);
            }
        }
        GruntMode::Fighting => {
            let firing = rules.fires_through && mind.state == GruntState::Fire;
            if !prey && !firing && rng.below(rules.give_up_one_in.max(1)) == 0 {
                mind.enter_mode(GruntMode::Alerted);
                mind.alert = between(rng, rules.alerted_ticks);
                mind.enter(if rules.goes_home {
                    GruntState::Home
                } else {
                    GruntState::Wander
                });
                mind.play(rules.sequences.walk, 10, false);
            }
        }
        GruntMode::Reacting => {}
    }
}

pub(super) fn chase(mind: &mut GruntMind, rules: &Grunt, blend: u32) {
    chase_playing(mind, rules.sequences.run, blend);
}

fn chase_playing(mind: &mut GruntMind, sequence: u8, blend: u32) {
    mind.enter_mode(GruntMode::Fighting);
    mind.enter(GruntState::Chase);
    mind.play(sequence, blend, false);
}

/// The state's rules, setting its velocity across the ground for [`brain::travel`].
#[allow(clippy::too_many_arguments)]
fn act(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    def: &EnemyDef,
    rules: &Grunt,
    around: &Surroundings,
    rng: &mut SimRng,
    outcome: &mut Outcome,
) {
    let ended = sequence_ends(mind, rules);
    match mind.state {
        GruntState::Stand => {
            brake(enemy, mind, &rules.chase);
            if ended {
                wander(mind, rules);
            }
        }
        GruntState::Wander => {
            if mind.state_ticks == 0 {
                mind.wander_left = between(rng, rules.wander.ticks);
                mind.point = wander_point(enemy, rules, rng).to_array();
            }
            let mut point = Vec3::from_array(mind.point);
            if flat(point - enemy.position).length() < rules.wander.arrived {
                point = wander_point(enemy, rules, rng);
                mind.point = point.to_array();
            }
            let wander = &rules.wander;
            let goal = yaw_of(flat(point - enemy.position));
            turn(
                enemy,
                mind,
                goal,
                wander.body_turn_accel_degrees,
                wander.body_turn_degrees,
            );
            let yaw = enemy.yaw;
            walk(enemy, mind, &wander.walker, yaw, point);
            mind.wander_left = mind.wander_left.saturating_sub(1);
            if mind.wander_left == 0 {
                mind.enter(GruntState::Stand);
                let idle = rules.sequences.idle[rng.below(2) as usize];
                mind.play(idle, 10, false);
            }
        }
        GruntState::Chase => {
            let walker = &rules.chase;
            let prey = brain::prey(enemy, around);
            let to = prey.map_or(Vec3::from_array(mind.last_seen), |prey| prey.feet);
            let way = flat(to - enemy.position);
            let goal = if way.length() > 1e-4 {
                yaw_of(way)
            } else {
                enemy.yaw
            };
            turn(
                enemy,
                mind,
                goal,
                walker.turn_accel_degrees,
                walker.turn_degrees,
            );
            walk(enemy, mind, walker, goal, to);
            if let Some(stomp) = &rules.stomp {
                self::stomp(enemy, mind, stomp, around, outcome);
            }
            let swing = &rules.swing;
            if let Some(prey) = prey {
                let near = flat(prey.feet - enemy.position).length() < swing.range;
                let facing = angle_off(enemy.yaw, way) < swing.face_degrees.to_radians();
                // A foe it touches it swings at whichever way it faces.
                let touching = prey.foe
                    && around
                        .enemies
                        .iter()
                        .find(|other| Some(other.entity) == enemy.foe)
                        .is_some_and(|other| {
                            other.distance(enemy.position + Vec3::Y * 0.6)
                                < def.radius.min(0.6) + 0.6
                        });
                if (near && facing) || touching {
                    mind.enter(GruntState::Swing);
                    mind.play(rules.sequences.swing, 10, true);
                    enemy.hit_players = 0;
                    enemy.hit_foe = false;
                } else if let Some(throw) = &rules.throw {
                    // The thrower checks its throw first, then its swing over it (state 8).
                    super::thrower::throws(enemy, mind, throw, around, rng);
                }
                // The gunner checks its gun after, so on Veldin, armed, it never lunges from
                // the chase (`gunner_update`, state 0xB).
                if let Some(gun) = &rules.gun
                    && flat(prey.feet - enemy.position).length() < gun.range
                    && angle_off(enemy.yaw, way) < gun.face_degrees.to_radians()
                {
                    if let Some(aim) = gun.aim {
                        mind.enter(GruntState::Aim);
                        mind.play(aim, 10, true);
                        mind.rate = gun.aim_rate;
                    } else {
                        mind.enter(GruntState::Fire);
                        mind.play(gun.fire, 10, true);
                        mind.fired = 0;
                    }
                }
            }
        }
        GruntState::Swing => {
            let leap = rules.swing.lunge;
            if !leap.is_some_and(|leap| self::leap(enemy, mind, leap, around.gravity)) {
                brake(enemy, mind, &rules.chase);
            }
            if let Some(ticks) = mind.ticks_in_sequence()
                && (rules.swing.hit_ticks.0..=rules.swing.hit_ticks.1).contains(&ticks)
            {
                let swing = &rules.swing;
                let point = Point {
                    ahead: swing.ahead,
                    across: swing.across,
                    height: swing.height,
                };
                let ball = point.on(enemy, mind.size);
                strike(enemy, ball, swing.radius, &swing.hit, around, outcome);
            }
            if ended {
                if let Some(step) = &rules.step_back {
                    mind.enter(GruntState::StepBack);
                    mind.play(step.sequence, 0, true);
                } else {
                    hop(mind, rules);
                }
            }
        }
        GruntState::StepBack => {
            let Some(step) = rules.step_back else {
                hop(mind, rules);
                return;
            };
            let ticks = mind.ticks_in_sequence();
            if ticks.is_some_and(|ticks| ticks < step.ticks) {
                let back = -enemy.facing() * step.speed;
                enemy.velocity = Vec3::new(back.x, enemy.velocity.y, back.z);
                mind.speed = 0.0;
            } else {
                brake(enemy, mind, &rules.chase);
            }
            if ticks.is_some_and(|ticks| ticks >= step.until) || ended {
                hop(mind, rules);
            }
        }
        GruntState::Hop => {
            let hop = &rules.hop;
            let leap = Leap {
                ticks: hop.ticks,
                speed: -hop.back_speed,
                height: hop.height,
            };
            if !self::leap(enemy, mind, leap, around.gravity) {
                brake(enemy, mind, &rules.chase);
            }
            if ended {
                if rules.taunt_one_in > 0 && rng.below(rules.taunt_one_in) == 0 {
                    mind.enter(GruntState::Taunt);
                    mind.play(rules.sequences.taunt, 8, true);
                } else {
                    chase(mind, rules, 6);
                }
            }
        }
        GruntState::Taunt => {
            brake(enemy, mind, &rules.chase);
            if ended {
                chase(mind, rules, 6);
            }
        }
        GruntState::Aim => {
            let Some(gun) = rules.gun else {
                chase(mind, rules, 10);
                return;
            };
            brake(enemy, mind, &rules.chase);
            if let Some(prey) = brain::prey(enemy, around) {
                let way = flat(prey.centre - enemy.position);
                if way.length() > 1e-4 {
                    let (accel, top) = (gun.turn_accel_degrees, gun.turn_degrees);
                    turn(enemy, mind, yaw_of(way), accel, top);
                }
            }
            if ended {
                mind.enter(GruntState::Fire);
                mind.play(gun.fire, 4, true);
                mind.fired = 0;
            }
        }
        GruntState::Fire => {
            let Some(gun) = rules.gun else {
                chase(mind, rules, 10);
                return;
            };
            brake(enemy, mind, &rules.chase);
            if gun.turns_firing
                && let Some(prey) = brain::prey(enemy, around)
            {
                let way = flat(prey.feet - enemy.position);
                if way.length() > 1e-4 {
                    let (accel, top) = (gun.turn_accel_degrees, gun.turn_degrees);
                    turn(enemy, mind, yaw_of(way), accel, top);
                }
            }
            let ticks = mind.ticks_in_sequence();
            if let Some(volley) = gun.volley {
                // `anim_frame_reached`: on arriving at the tick, not while a slowed sequence
                // stays on it.
                if mind.fired < volley && ticks == Some(gun.fire_tick) && mind.part == 0.0 {
                    let side = if mind.fired.is_multiple_of(2) {
                        1.0
                    } else {
                        -1.0
                    };
                    outcome.shots.push(fire(enemy, &gun, side, around));
                    mind.fired += 1;
                }
                if ended && mind.fired >= volley {
                    after_fire(mind, rules, &gun, rng);
                }
            } else if mind.fired == 0 && ticks == Some(gun.fire_tick) {
                outcome.shots.push(fire(enemy, &gun, 1.0, around));
                mind.fired = 1;
                mind.rate = gun.fire_rate;
            } else if mind.fired == 1 && gun.again_tick.is_some() && ticks == gun.again_tick {
                outcome.shots.push(fire(enemy, &gun, -1.0, around));
                mind.fired = 2;
            }
            if gun.volley.is_none() && ended {
                after_fire(mind, rules, &gun, rng);
            }
        }
        GruntState::Lower => {
            brake(enemy, mind, &rules.chase);
            if ended {
                chase(mind, rules, 10);
            }
        }
        GruntState::Hover => {
            brake(enemy, mind, &rules.chase);
            mind.hover_left = mind.hover_left.saturating_sub(1);
            if mind.hover_left == 0 {
                let then = rules.gun.and_then(|gun| gun.hover).map(|hover| hover.then);
                chase_playing(mind, then.unwrap_or(rules.sequences.run), 5);
            }
        }
        GruntState::Home => {
            let walker = &rules.chase;
            let way = flat(enemy.home - enemy.position);
            if way.length() < rules.wander.arrived {
                brake(enemy, mind, walker);
                mind.enter(GruntState::Stand);
                let stand = rules.sequences.home.unwrap_or(rules.sequences.idle[0]);
                mind.play(stand, 10, false);
            } else {
                let goal = yaw_of(way);
                let (accel, top) = (walker.turn_accel_degrees, walker.turn_degrees);
                turn(enemy, mind, goal, accel, top);
                walk(enemy, mind, walker, goal, enemy.home);
            }
        }
        GruntState::React => {
            if ended && !mind.flying {
                let prey = brain::prey(enemy, around).is_some();
                if prey {
                    chase(mind, rules, 10);
                } else {
                    mind.enter_mode(GruntMode::Alerted);
                    mind.alert = between(rng, rules.hit_alert_ticks);
                    mind.enter(GruntState::Stand);
                    mind.play(rules.sequences.stand, 10, true);
                }
            }
        }
        GruntState::Throw | GruntState::Strafe | GruntState::Catch => {
            if let Some(throw) = &rules.throw {
                super::thrower::act(enemy, mind, rules, throw, around, rng);
            } else {
                chase(mind, rules, 10);
            }
        }
        GruntState::Sit => brake(enemy, mind, &rules.chase),
        // The gunboat's, run by `gunboat::think`; the dropship's, by `dropship::think`; and
        // the cargo's, before `act`.
        GruntState::Turn
        | GruntState::Sweep
        | GruntState::Burst
        | GruntState::Dead
        | GruntState::Fly
        | GruntState::Unload
        | GruntState::Waiting
        | GruntState::Thrown
        | GruntState::Land => {}
        // The stinger's, run by `stinger::act`.
        GruntState::BackOff => chase(mind, rules, 10),
        // The plant's, run by `plant::think`.
        GruntState::Buried | GruntState::Rise => {}
        // The trooper's, run by `trooper::think`, and the bruiser's, by `bruiser::act`.
        GruntState::Aimed | GruntState::Cover => {}
        // The boss's, run by `boss::think`.
        GruntState::Stalk
        | GruntState::Dodge
        | GruntState::Retreat
        | GruntState::Leap
        | GruntState::Perch
        | GruntState::Drop
        | GruntState::Brace
        | GruntState::Launch
        | GruntState::Settle
        | GruntState::TorsoFall
        | GruntState::TorsoWait
        | GruntState::TorsoCrawl
        | GruntState::Claw => {}
    }
}

/// From the fire's end: lowering the gun, hovering, or the chase.
fn after_fire(mind: &mut GruntMind, rules: &Grunt, gun: &Gun, rng: &mut SimRng) {
    if let Some(lower) = gun.lower {
        mind.enter(GruntState::Lower);
        mind.play(lower, 10, true);
        // Nothing sets the sequence's speed back before the chase.
        mind.rate = gun.fire_rate;
    } else if let Some(hover) = gun.hover {
        mind.enter(GruntState::Hover);
        mind.play(hover.sequence, hover.blend, true);
        mind.hover_left = between(rng, hover.ticks);
    } else {
        chase(mind, rules, 10);
    }
}

fn hop(mind: &mut GruntMind, rules: &Grunt) {
    mind.enter(GruntState::Hop);
    mind.play(rules.sequences.hop, 4, true);
}

/// A move through some of its sequence's ticks, along its facing; false outside them.
fn leap(enemy: &mut EnemyMotion, mind: &mut GruntMind, leap: Leap, gravity: f32) -> bool {
    let Some(ticks) = mind.ticks_in_sequence() else {
        return false;
    };
    if !(leap.ticks.0..=leap.ticks.1).contains(&ticks) {
        return false;
    }
    let along = enemy.facing() * leap.speed;
    enemy.velocity = Vec3::new(along.x, enemy.velocity.y, along.z);
    mind.speed = 0.0;
    if ticks == leap.ticks.0 && enemy.on_ground && leap.height > 0.0 {
        enemy.velocity.y = ops::sqrt(2.0 * gravity * leap.height);
        enemy.on_ground = false;
    }
    true
}

/// The gun's shot at its prey's middle, or straight ahead with none
/// (`enemy_blaster_shot_spawn`); or a beam at where its `Beam` aims (`beamer_beam_spawn`),
/// from its right hand (`side` 1) or left (−1). One at a foe passes the heroes.
fn fire(enemy: &EnemyMotion, gun: &Gun, side: f32, around: &Surroundings) -> ShotMotion {
    let ahead = enemy.facing();
    let right = Vec3::new(-ahead.z, 0.0, ahead.x);
    let from = enemy.position
        + Vec3::Y * gun.muzzle_height
        + ahead * gun.muzzle_ahead
        + right * (gun.muzzle_across * side);
    let prey = brain::prey(enemy, around);
    let mut shot = if let Some(beam) = &gun.beam {
        let aim = prey.map(|prey| {
            let drop = if prey.foe { 0.0 } else { beam.hero_drop };
            prey.feet + Vec3::Y * (beam.aim_height - drop)
        });
        let direction = aim
            .and_then(|aim| {
                let mut way = aim - from;
                way.y = way.y.min(beam.rise_cap);
                way.try_normalize()
            })
            .unwrap_or(ahead);
        ShotMotion::beam(from, direction * gun.shot.speed, &gun.shot)
    } else {
        let direction = prey
            .and_then(|prey| {
                let at = if gun.at_feet { prey.feet } else { prey.centre };
                (at - from).try_normalize()
            })
            .unwrap_or(ahead);
        ShotMotion::new(from, direction * gun.shot.speed, &gun.shot)
    };
    shot.turned = prey.is_some_and(|prey| prey.foe).then_some(around.me);
    shot
}

fn wander(mind: &mut GruntMind, rules: &Grunt) {
    mind.enter(GruntState::Wander);
    mind.play(rules.sequences.walk, 10, false);
}

/// A point `near`–`far` from home, a random way (state 4's first tick).
pub(super) fn wander_point(enemy: &EnemyMotion, rules: &Grunt, rng: &mut SimRng) -> Vec3 {
    let yaw = rng.range_f32(0.0, std::f32::consts::TAU);
    let far = rng.range_f32(rules.wander.near, rules.wander.far);
    enemy.home + facing(yaw) * far
}

/// Turns its body towards `goal`, speeding up and easing to a stop (`angle_approach`).
pub(super) fn turn(enemy: &mut EnemyMotion, mind: &mut GruntMind, goal: f32, accel: f32, top: f32) {
    let accel = accel.to_radians();
    let top = top.to_radians();
    let left = wrap(goal - enemy.yaw);
    let wanted = left.signum() * top.min(ops::sqrt(2.0 * accel * left.abs()));
    mind.turn += (wanted - mind.turn).clamp(-accel * TICK, accel * TICK);
    let by = mind.turn * TICK;
    if by.abs() >= left.abs() {
        enemy.yaw = goal;
        mind.turn = 0.0;
    } else {
        enemy.yaw = wrap(enemy.yaw + by);
    }
}

/// The walker's step towards `to` along `way` (`walker_steer`): it moves only once facing
/// `way` within its tolerance, at a speed it gathers by its acceleration and holds under
/// what stops it its `arrive` short of the point.
pub(super) fn walk(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    walker: &Walker,
    way: f32,
    to: Vec3,
) {
    let facing_way = wrap(way - enemy.yaw).abs() <= walker.facing_degrees.to_radians();
    let left = (flat(to - enemy.position).length() - walker.arrive).max(0.0);
    let wanted = if facing_way {
        walker.speed.min(ops::sqrt(2.0 * walker.accel * left))
    } else {
        0.0
    };
    mind.speed += (wanted - mind.speed).clamp(-walker.accel * TICK, walker.accel * TICK);
    let across = facing(way) * mind.speed;
    enemy.velocity = Vec3::new(across.x, enemy.velocity.y, across.z);
}

/// Eases its height to `hover` over the ground below it (`approach_eased` toward
/// `ground_height_below`, a line down from 0.5 u above it), setting its rise for
/// [`brain::glide`].
fn climb(enemy: &mut EnemyMotion, flight: &Flight, hover: f32, around: &Surroundings) {
    const LOOK_DOWN: f32 = 100.0;
    let from = enemy.position + Vec3::Y * (flight.origin + 0.5);
    let Some(ground) = around.world.cast_ray(from, Vec3::NEG_Y * LOOK_DOWN) else {
        enemy.velocity.y = 0.0;
        return;
    };
    let ground = from.y - ground.fraction * LOOK_DOWN;
    // The game holds its origin `hover` over the ground; the kit moves its feet.
    let left = ground + hover - flight.origin - enemy.position.y;
    let wanted = left.signum()
        * flight
            .climb_speed
            .min(ops::sqrt(2.0 * flight.climb_accel * left.abs()));
    let step = flight.climb_accel * TICK;
    enemy.velocity.y += (wanted - enemy.velocity.y).clamp(-step, step);
}

/// Stands, braking by the walker's acceleration (`walker_hold`).
pub(super) fn brake(enemy: &mut EnemyMotion, mind: &mut GruntMind, walker: &Walker) {
    mind.speed = (mind.speed - walker.accel * TICK).max(0.0);
    let across = flat(enemy.velocity).normalize_or_zero() * mind.speed;
    enemy.velocity = Vec3::new(across.x, enemy.velocity.y, across.z);
    mind.turn = 0.0;
}

/// Its body's balls through their ticks of its walk, each hurting once each time round.
fn stomp(
    enemy: &mut EnemyMotion,
    mind: &GruntMind,
    stomp: &Stomp,
    around: &Surroundings,
    outcome: &mut Outcome,
) {
    if mind.sequence != stomp.sequence {
        return;
    }
    let Some(ticks) = mind.ticks_in_sequence() else {
        return;
    };
    for (&(from, to), point) in stomp.ticks.iter().zip(&stomp.balls) {
        if ticks == from && mind.part == 0.0 {
            enemy.hit_players = 0;
            enemy.hit_foe = false;
        }
        if (from..=to).contains(&ticks) {
            let ball = point.on(enemy, mind.size);
            strike(enemy, ball, stomp.radius, &stomp.hit, around, outcome);
        }
    }
}

/// A ball that hurts each hero, or its foe, once (a swing, or a stomp's time round).
pub(super) fn strike(
    enemy: &mut EnemyMotion,
    ball: Vec3,
    radius: f32,
    hit: &HeroHit,
    around: &Surroundings,
    outcome: &mut Outcome,
) {
    let knockback = enemy.facing() * hit.knockback + Vec3::Y * hit.lift;
    if enemy.infected > 0 || enemy.foe.is_some() {
        if let Some(foe) = enemy.foe
            && !enemy.hit_foe
            && around
                .enemies
                .iter()
                .find(|other| other.entity == foe && other.alive)
                .is_some_and(|other| other.distance(ball) <= radius)
        {
            enemy.hit_foe = true;
            outcome.foe_hits.push(EnemyStrike {
                target: foe,
                by: around.me,
                damage: hit.damage as f32,
                push: knockback,
            });
        }
        if enemy.infected > 0 {
            return;
        }
    }
    for hero in around.heroes.iter().filter(|hero| hero.alive) {
        let bit = 1u32 << (hero.player % 32);
        if enemy.hit_players & bit != 0 || around.hero_shape.distance(hero.position, ball) > radius
        {
            continue;
        }
        enemy.hit_players |= bit;
        outcome.hits.push(HeroStrike {
            player: hero.player,
            damage: hit.damage,
            knockback,
        });
    }
}

/// A hit's flight (`enemy_react_update`): its own gravity rising and falling, its speed
/// across easing to its drift in the air and to a stop on the ground.
fn fly(
    enemy: &mut EnemyMotion,
    mind: &mut GruntMind,
    def: &EnemyDef,
    rules: &Grunt,
    around: &Surroundings,
) {
    let launch = rules.launch_of(mind.grade, mind.sequence);
    let across = flat(enemy.velocity);
    let landed = enemy.on_ground && !mind.flying;
    let (toward, brake) = if landed {
        (0.0, launch.drift_ease + launch.fall_gravity * LANDED_BRAKE)
    } else {
        (rules.react.drift.min(mind.speed), launch.drift_ease)
    };
    mind.speed = (mind.speed - brake * TICK).max(toward);
    let across = across.normalize_or_zero() * mind.speed;
    let gravity = if enemy.velocity.y > 0.0 {
        launch.rise_gravity
    } else {
        launch.fall_gravity
    };
    // `travel` takes the demo's gravity off; this leaves the game's while it is thrown.
    let ease = if landed {
        0.0
    } else {
        around.gravity - gravity
    };
    let vy = enemy.velocity.y + ease * TICK;
    enemy.velocity = Vec3::new(across.x, vy, across.z);
    let was_flying = mind.flying;
    brain::travel(enemy, def, None, around);
    if was_flying && enemy.on_ground && enemy.velocity.y <= 0.0 {
        mind.flying = false;
        mind.speed *= LANDED_SPEED;
    }
}

/// Moves its sequence on a tick at its rate: a blend holds it at its start until done.
fn tick_sequence(mind: &mut GruntMind, rules: &Grunt) {
    if mind.blend_left > 0 {
        mind.blend_left -= 1;
        return;
    }
    mind.part += mind.rate;
    while mind.part >= 1.0 {
        mind.part -= 1.0;
        mind.sequence_ticks += 1;
        if mind.sequence_ticks >= rules.sequences.length(mind.sequence) {
            mind.sequence_ticks = 0;
        }
    }
}

/// Whether the sequence comes round this tick (the moby's +0x60 & 2).
pub(super) fn sequence_ends(mind: &GruntMind, rules: &Grunt) -> bool {
    mind.blend_left == 0
        && mind.part + mind.rate >= 1.0
        && mind.sequence_ticks + (mind.part + mind.rate) as u32
            >= rules.sequences.length(mind.sequence)
}
