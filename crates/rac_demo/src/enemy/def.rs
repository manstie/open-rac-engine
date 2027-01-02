//! The demo's enemies as data: each archetype's numbers, from RON
//! (`assets/enemies.ron`).

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub use super::grunt::Grunt;

/// The bundled definitions.
pub const ENEMIES_RON: &str = include_str!("../../assets/enemies.ron");

/// Which archetype an enemy is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EnemyKind {
    /// Runs at the hero and lunges.
    Charger,
    /// Keeps its distance and shoots.
    Shooter,
    /// UYA's class 5821, Veldin's grunt ([`super::grunt`]).
    Grunt,
    /// UYA's class 5860, Veldin's gunner: the grunt's kin with a gun ([`super::grunt`]).
    Gunner,
    /// UYA's class 6306, Veldin's beamer: big, hurting as it walks, casting beams from its
    /// hands ([`super::grunt`]).
    Beamer,
    /// UYA's class 6317, Veldin's flyer: flying level, firing four slow shots, then hovering
    /// ([`super::grunt`]).
    Flyer,
    /// UYA's class 6577, Veldin's gunboat: hovering on its route, sweeping the ground with
    /// shots ([`super::gunboat`]).
    Gunboat,
    /// UYA's class 6836, the gunboat's kin: keeping its place and firing without pause the
    /// way it faces ([`super::picket`]).
    Picket,
    /// UYA's class 6476 flying class 0x1A90: a dropship, bringing in its group
    /// ([`super::dropship`]).
    Dropship,
    /// UYA's class 6776: a pod, one of a flock keeping to a loop in the sky
    /// ([`super::flock`]).
    Pod,
    /// UYA's class 7303: a fighter, the pods' kin in their flocks ([`super::flock`]).
    Fighter,
    /// UYA's class 5805, Florana's thrower: throwing its blade, which swings back to its
    /// hand ([`super::thrower`]).
    Thrower,
    /// UYA's class 6619, Florana's stinger: flying at its prey on a curve, striking with
    /// its tail and backing off ([`super::stinger`]).
    Stinger,
    /// UYA's class 5882, Florana's plant: rooted, buried until it sees prey, then
    /// shooting at it or lashing down at it ([`super::plant`]).
    Plant,
    /// UYA's classes 7005, 7006 and 7007, the Aquatos sewers' crawlers, small, middling
    /// and large: chasing and lunging, the smaller tumbling as they die
    /// ([`super::crawler`]).
    CrawlerSmall,
    CrawlerMid,
    CrawlerBig,
    /// UYA's classes 6559 and 6594, the Aquatos sewers' lurkers: hidden until prey comes
    /// near, the one bursting out and the other dropping in, then along their routes
    /// lobbing blobs, or swiping without one ([`super::lurker`]).
    Lurker,
    Dropper,
    /// UYA's class 7176, the Crash Site's heavy: closing in, then firing its two guns in
    /// turn ([`super::heavy`]); and the largest, rooted where they stand.
    Heavy,
    HeavyRooted,
    /// UYA's class 7132, the Crash Site's sparker: charging its hands and zapping what is
    /// before it ([`super::sparker`]).
    Sparker,
    /// UYA's class 7020, Obani Gemini's: the sparker flying ([`super::sparker::Hover`]).
    SparkerFlying,
    /// UYA's class 5669, the Crash Site's trooper: a rifleman holding a place, his top half
    /// aiming by itself ([`super::trooper`]).
    Trooper,
    /// The trooper flying on its jetpack ([`super::trooper::Jet`]).
    TrooperFlying,
    /// UYA's class 6886: the heroes' own soldiers, fighting the enemies beside them
    /// ([`super::ranger`]); and one who keeps his place, firing from cover.
    Ranger,
    RangerCover,
    /// UYA's class 5835, Florana's boss: cutting up close, dodging the wrench, throwing its
    /// blade and calling its two waves from its perch ([`super::boss`]).
    Boss,
    /// UYA's class 5861: the gunner's big kin, walking a burst up along the ground before
    /// its volley, and swiping at what comes close ([`super::bruiser`]).
    Bruiser,
    /// UYA's class 5834, Koros's drone: hovering along its route, then drifting and firing
    /// shots that hurt whoever they meet ([`super::drone`]).
    Drone,
    /// UYA's class 6969: the bruiser's big kin, going from place to place on a jetpack until
    /// a hit knocks it off, then on foot, firing long bolts ([`super::marauder`]).
    Marauder,
    /// UYA's class 7158, Obani Gemini's: charging, then sending an electric arc along the
    /// ground, a bar that widens as it goes ([`super::arcer`]).
    Arcer,
    /// UYA's class 5785, Koros's: a war machine on two legs, its turret firing two guns in
    /// bursts or sending up missiles that come down round its prey ([`super::strider`]).
    Strider,
    /// UYA's class 7187, Qwark's Hideout's: a garden gnome, springing out of the ground with
    /// its whole group and cutting with its two blades ([`super::gnome`]).
    Gnome,
    /// UYA's class 6840, Qwark's Hideout's: a robot Captain Qwark on a jet that takes turns with its
    /// group to fire, and may go on as a torso once killed ([`super::guard`]).
    Guard,
}

/// Every archetype's definition, each on the heap: by value they take more of the stack as
/// they are read than Windows gives a main thread (1 MiB).
#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bestiary {
    /// How fast an enemy off the ground falls, u/s².
    pub gravity: f32,
    pub charger: Box<EnemyDef>,
    pub shooter: Box<EnemyDef>,
    pub grunt: Box<EnemyDef>,
    pub gunner: Box<EnemyDef>,
    pub beamer: Box<EnemyDef>,
    pub flyer: Box<EnemyDef>,
    pub gunboat: Box<EnemyDef>,
    pub picket: Box<EnemyDef>,
    pub dropship: Box<EnemyDef>,
    pub pod: Box<EnemyDef>,
    pub fighter: Box<EnemyDef>,
    pub thrower: Box<EnemyDef>,
    pub stinger: Box<EnemyDef>,
    pub plant: Box<EnemyDef>,
    pub crawler_small: Box<EnemyDef>,
    pub crawler_mid: Box<EnemyDef>,
    pub crawler_big: Box<EnemyDef>,
    pub lurker: Box<EnemyDef>,
    pub dropper: Box<EnemyDef>,
    pub heavy: Box<EnemyDef>,
    pub heavy_rooted: Box<EnemyDef>,
    pub sparker: Box<EnemyDef>,
    pub sparker_flying: Box<EnemyDef>,
    pub trooper: Box<EnemyDef>,
    pub trooper_flying: Box<EnemyDef>,
    pub ranger: Box<EnemyDef>,
    pub ranger_cover: Box<EnemyDef>,
    pub boss: Box<EnemyDef>,
    pub bruiser: Box<EnemyDef>,
    pub drone: Box<EnemyDef>,
    pub marauder: Box<EnemyDef>,
    pub arcer: Box<EnemyDef>,
    pub strider: Box<EnemyDef>,
    pub gnome: Box<EnemyDef>,
    pub guard: Box<EnemyDef>,
}

#[derive(Debug, thiserror::Error)]
#[error("enemy definitions: {0}")]
pub struct BestiaryError(#[from] ron::error::SpannedError);

impl Bestiary {
    pub fn from_ron(text: &str) -> Result<Self, BestiaryError> {
        Ok(ron::from_str(text)?)
    }

    pub fn get(&self, kind: EnemyKind) -> &EnemyDef {
        match kind {
            EnemyKind::Charger => &self.charger,
            EnemyKind::Shooter => &self.shooter,
            EnemyKind::Grunt => &self.grunt,
            EnemyKind::Gunner => &self.gunner,
            EnemyKind::Beamer => &self.beamer,
            EnemyKind::Flyer => &self.flyer,
            EnemyKind::Gunboat => &self.gunboat,
            EnemyKind::Picket => &self.picket,
            EnemyKind::Dropship => &self.dropship,
            EnemyKind::Pod => &self.pod,
            EnemyKind::Fighter => &self.fighter,
            EnemyKind::Thrower => &self.thrower,
            EnemyKind::Stinger => &self.stinger,
            EnemyKind::Plant => &self.plant,
            EnemyKind::CrawlerSmall => &self.crawler_small,
            EnemyKind::CrawlerMid => &self.crawler_mid,
            EnemyKind::CrawlerBig => &self.crawler_big,
            EnemyKind::Lurker => &self.lurker,
            EnemyKind::Heavy => &self.heavy,
            EnemyKind::HeavyRooted => &self.heavy_rooted,
            EnemyKind::Sparker => &self.sparker,
            EnemyKind::SparkerFlying => &self.sparker_flying,
            EnemyKind::Trooper => &self.trooper,
            EnemyKind::TrooperFlying => &self.trooper_flying,
            EnemyKind::Ranger => &self.ranger,
            EnemyKind::RangerCover => &self.ranger_cover,
            EnemyKind::Boss => &self.boss,
            EnemyKind::Bruiser => &self.bruiser,
            EnemyKind::Drone => &self.drone,
            EnemyKind::Marauder => &self.marauder,
            EnemyKind::Arcer => &self.arcer,
            EnemyKind::Strider => &self.strider,
            EnemyKind::Gnome => &self.gnome,
            EnemyKind::Guard => &self.guard,
            EnemyKind::Dropper => &self.dropper,
        }
    }
}

impl Default for Bestiary {
    fn default() -> Self {
        Self::from_ron(ENEMIES_RON).expect("the bundled enemies parse")
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnemyDef {
    /// Its body against walls and crowding, an upright cylinder from its feet.
    pub radius: f32,
    pub height: f32,
    pub hitpoints: f32,
    /// It is on the heroes' side: it fights the enemies, which fight it as they do the
    /// heroes, and the heroes can't hit it or aim at it.
    #[serde(default)]
    pub ally: bool,
    /// What killing it gives the gun that did it (`rac_combat::KillXp`).
    pub kill_xp: u32,
    pub senses: Senses,
    pub moves: Moves,
    pub attack: Attack,
    /// Ticks it reels from a hit, unable to attack.
    pub hurt_ticks: u32,
    /// Ticks it lies dead before it vanishes, then before it comes back at home.
    pub death_ticks: u32,
    /// It bursts as it vanishes (its class's explosion and pieces [stand-in]).
    #[serde(default)]
    pub bursts: bool,
    pub respawn_ticks: u32,
    pub drops: DropTable,
}

impl EnemyDef {
    /// Its dropship's numbers, if it is one.
    pub fn dropship(&self) -> Option<&super::dropship::Dropship> {
        match &self.attack {
            Attack::Grunt(grunt) => grunt.dropship.as_ref(),
            _ => None,
        }
    }

    /// Its boss's numbers, if it is one.
    pub fn boss(&self) -> Option<&super::boss::Boss> {
        match &self.attack {
            Attack::Grunt(grunt) => grunt.boss.as_ref(),
            _ => None,
        }
    }

    /// Its numbers as a bruiser, if it is one.
    pub fn bruiser(&self) -> Option<&super::bruiser::Bruiser> {
        match &self.attack {
            Attack::Grunt(grunt) => grunt.bruiser.as_ref(),
            _ => None,
        }
    }

    /// Its numbers as a hover guard, if it is one.
    pub fn guard(&self) -> Option<&super::guard::Guard> {
        match &self.attack {
            Attack::Grunt(grunt) => grunt.guard.as_ref(),
            _ => None,
        }
    }

    /// Its flock's numbers, if it is one of a flock.
    pub fn flock(&self) -> Option<&super::flock::Flock> {
        match &self.attack {
            Attack::Grunt(grunt) => grunt.flock.as_ref(),
            _ => None,
        }
    }
}

/// When it takes notice of a hero, and when it gives up on him.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Senses {
    /// It sees a hero this near, within `sight_degrees` either side of its facing, with
    /// nothing in the way.
    pub sight: f32,
    pub sight_degrees: f32,
    /// It hears a hero this near, whichever way it faces.
    pub hearing: f32,
    /// It gives up on a hero this far away, or once it is `leash` from home.
    pub lose: f32,
    pub leash: f32,
    /// After giving up it ignores heroes for this long, unless hit, so it gets home.
    pub calm_ticks: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Moves {
    /// Patrolling, and the shooter's keeping its distance.
    pub walk_speed: f32,
    /// Chasing.
    pub run_speed: f32,
    /// u/s², speeding up, slowing down and shedding a hit's push.
    pub accel: f32,
    pub turn_degrees_per_second: f32,
    /// How long it waits at each patrol point, a range of ticks.
    pub wait_ticks: (u32, u32),
}

/// How it attacks, which is what sets the archetypes apart.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[expect(
    clippy::large_enum_variant,
    reason = "read once per kind from the bestiary; a box would cost Copy"
)]
pub enum Attack {
    /// Runs at the hero, rears back and lunges: the melee charger.
    Lunge(Lunge),
    /// Keeps its distance, aims and fires: the ranged shooter.
    Shoot(Shoot),
    /// A UYA class's whole behaviour, its own code's: the grunt and its kin, the gunner, the
    /// beamer, the flyer and the gunboat. Of the definition's other numbers it reads its body, health, XP, death
    /// and drops, not `senses` or `moves`.
    Grunt(Grunt),
}

/// An attack's wind-up, its strike (a lunge or the shots) and its recovery, back to back.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Lunge {
    /// It starts the attack with the hero this near, facing within `face_degrees` of him.
    pub range: f32,
    pub face_degrees: f32,
    /// The tell, standing and turning to the hero.
    pub wind_up_ticks: u32,
    /// Straight ahead at `lunge_speed`, hitting a hero whose body comes within `reach`
    /// of its front.
    pub lunge_ticks: u32,
    pub lunge_speed: f32,
    pub reach: f32,
    pub recover_ticks: u32,
    /// After the recovery, before it can start another.
    pub cooldown_ticks: u32,
    pub hit: HeroHit,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Shoot {
    /// It backs off from a hero nearer than `near`, closes in on one beyond `far`, and
    /// strafes between, changing sides every `strafe_ticks`.
    pub near: f32,
    pub far: f32,
    pub strafe_speed: f32,
    pub strafe_ticks: (u32, u32),
    /// It starts the attack with a hero this near that it can see, facing within
    /// `face_degrees` of him.
    pub range: f32,
    pub face_degrees: f32,
    /// The tell: standing and turning to the hero.
    pub aim_ticks: u32,
    /// Shots fired, `shot_every` ticks apart, each along its facing and tilted to the
    /// hero, so a hero who outruns its turn is missed.
    pub shots: u32,
    pub shot_every: u32,
    pub recover_ticks: u32,
    pub cooldown_ticks: (u32, u32),
    /// Where shots leave: above its feet, and ahead of its middle.
    pub muzzle_height: f32,
    pub muzzle_ahead: f32,
    pub shot: ShotDef,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ShotDef {
    pub speed: f32,
    pub radius: f32,
    /// Ticks before it fizzles out.
    pub life_ticks: u32,
    pub hit: HeroHit,
    /// u/s² pulling it down, for one lobbed (the sewers' lurker's, class 0x1A98); 0 flies
    /// straight.
    #[serde(default)]
    pub gravity: f32,
}

/// What hitting a hero does (`rac_hero::HurtHero`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HeroHit {
    pub damage: u32,
    /// u/s along the attack, and up.
    pub knockback: f32,
    pub lift: f32,
}

/// What it leaves when it dies (`crate::drops`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DropTable {
    /// How many bolts, a range, each worth `bolt_value`.
    pub bolts: (u32, u32),
    pub bolt_value: u32,
    /// The chance of a nanotech orb, which heals `nanotech`.
    pub nanotech_chance: f32,
    pub nanotech: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_enemies_parse_with_one_attack_each() {
        let bestiary = Bestiary::default();
        assert!(matches!(bestiary.charger.attack, Attack::Lunge(_)));
        assert!(matches!(bestiary.shooter.attack, Attack::Shoot(_)));
        assert!(matches!(bestiary.grunt.attack, Attack::Grunt(_)));
        assert!(matches!(
            bestiary.gunner.attack,
            Attack::Grunt(Grunt { gun: Some(_), .. })
        ));
        assert!(matches!(
            bestiary.beamer.attack,
            Attack::Grunt(Grunt {
                stomp: Some(_),
                gun: Some(super::super::grunt::Gun { beam: Some(_), .. }),
                ..
            })
        ));
        assert!(matches!(
            bestiary.flyer.attack,
            Attack::Grunt(Grunt {
                flight: Some(_),
                gun: Some(super::super::grunt::Gun {
                    volley: Some(4),
                    ..
                }),
                ..
            })
        ));
    }

    #[test]
    fn the_bundled_enemies_parse_on_a_small_stack() {
        let parse = || Bestiary::from_ron(ENEMIES_RON).map(Box::new);
        let small = std::thread::Builder::new().stack_size(512 * 1024);
        let parsed = small.spawn(parse).expect("a thread").join();
        assert!(parsed.expect("it fits").is_ok());
    }

    #[test]
    fn a_broken_file_is_an_error() {
        assert!(Bestiary::from_ron("(gravity: 30.0)").is_err());
    }
}
