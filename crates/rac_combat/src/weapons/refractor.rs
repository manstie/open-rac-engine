//! The Refractor, UYA's gadget for beams (`weapons.md`, "The Refractor"; item 0x12, its
//! update 0x365678).
//!
//! In his hand it comes up after a wait, a sphere before him that grows. A beam whose line
//! crosses the sphere ends there and charges it ([`catch_beam`], the beam's side,
//! 0x3662F8 and 0x3666A8), and while it is up beams don't hurt him ([`refractor_up`]).
//! Charged, it spins up, and at full power sends a beam of its own along his aim (in the
//! look, at what the view centres on), which hurts the first thing it meets each tick by
//! the charge. A charge lasts a few ticks after the last beam that gave it. On a ledge it
//! goes down.

use bevy::prelude::*;
use rac_hero::HeroState;
use rac_sim::SimRng;

use super::{
    GunEventKind, Sustain,
    aim::first_target,
    arsenal::{Arsenal, Hand},
    def::{Armory, FireMode, Refractor},
    fire::{Gun, GunInput, Hit, Outcome},
};

/// Where it is in coming up and going down (its moby's state).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    /// Its first tick in his hand (0).
    #[default]
    Start,
    /// Waiting to come up, ticks left (1).
    Wait(u32),
    /// Growing (2).
    Grow,
    /// Up (3).
    Up,
    /// Its rings going (4).
    Shrink,
    /// Down, on a ledge (5).
    Down,
}

/// The Refractor's own state while it is in his hand.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct RefractorState {
    pub(crate) stage: Stage,
    radius: f32,
    rings: f32,
    /// 0 to 1: its beam fires at 1.
    power: f32,
    /// Its dish's turn, radians.
    spin: f32,
    /// Ticks into the look's blend, up to its most.
    look: u32,
    /// The charge held, and the ticks it lasts.
    charge: f32,
    charge_ticks: u32,
    /// A beam charged it since its last tick.
    charged_now: bool,
    /// The sphere, as of its last tick.
    sphere: Option<(Vec3, f32)>,
    /// Its beam, from the muzzle to where it ends, as of its last tick.
    beam: Option<(Vec3, Vec3)>,
    /// What its beam last hit, and the ticks since its sound.
    struck: Option<(Entity, u32)>,
}

impl RefractorState {
    fn up(&self) -> bool {
        !matches!(self.stage, Stage::Wait(_) | Stage::Down)
    }
}

/// The Refractor in a hero's hand, for the game to draw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RefractorView {
    /// It is up: it catches beams.
    pub up: bool,
    pub centre: Vec3,
    pub radius: f32,
    /// Its rings, 0 to its most as it comes up.
    pub rings: f32,
    /// 0 to 1, its beam firing at 1.
    pub power: f32,
    /// Its dish's turn, radians.
    pub spin: f32,
    /// A beam charged it lately.
    pub charged: bool,
    /// Its beam, from the muzzle to where it ends, and its width.
    pub beam: Option<(Vec3, Vec3, f32)>,
}

impl Arsenal {
    /// The Refractor in his hand, once it has had a tick there.
    pub fn refractor(&self, armory: &Armory) -> Option<RefractorView> {
        let def = refractor_def(self, armory)?;
        let state = self.trigger.refractor.as_ref()?;
        let (centre, radius) = state.sphere?;
        Some(RefractorView {
            up: state.up(),
            centre,
            radius,
            rings: state.rings,
            power: state.power,
            spin: state.spin,
            charged: state.charge > 0.0,
            beam: state
                .beam
                .map(|(from, to)| (from, to, width(def, state.charge))),
        })
    }
}

/// The Refractor's definition, while it is in his hand.
fn refractor_def<'a>(arsenal: &Arsenal, armory: &'a Armory) -> Option<&'a Refractor> {
    let Hand::Gun { weapon, .. } = arsenal.hand else {
        return None;
    };
    match &armory.get(weapon)?.fire {
        FireMode::Refractor(def) => Some(def),
        _ => None,
    }
}

/// The Refractor is up in his hand: beams don't hurt him (`refractor_up`, 0x366240).
pub fn refractor_up(arsenal: &Arsenal, armory: &Armory) -> bool {
    refractor_def(arsenal, armory).is_some()
        && arsenal
            .trigger
            .refractor
            .as_ref()
            .is_some_and(RefractorState::up)
}

/// A beam from `from` to `to` meets the Refractor up in his hand: it is cut where it enters
/// the sphere (a little inside it), and gives the Refractor `charge`, if it is more than
/// the charge held or the first since its last tick (0x3662F8, 0x3666A8). Returns where the
/// beam now ends; `None` if it misses.
pub fn catch_beam(
    arsenal: &mut Arsenal,
    armory: &Armory,
    from: Vec3,
    to: Vec3,
    charge: f32,
) -> Option<Vec3> {
    let def = refractor_def(arsenal, armory)?;
    let state = arsenal.trigger.refractor.as_mut()?;
    if !state.up() {
        return None;
    }
    let (centre, radius) = state.sphere?;
    let at = enters_sphere(from, to, centre, radius - def.cut_inside)?;
    if charge > 0.0 && (charge >= state.charge || !state.charged_now) {
        state.charge = charge;
        state.charge_ticks = def.charge_ticks;
        state.charged_now = true;
    }
    Some(at)
}

/// Where the line from `from` to `to` enters the sphere; `None` if it doesn't, or starts
/// inside it.
fn enters_sphere(from: Vec3, to: Vec3, centre: Vec3, radius: f32) -> Option<Vec3> {
    let line = to - from;
    let length = line.length();
    if length <= f32::EPSILON || radius <= 0.0 {
        return None;
    }
    let way = line / length;
    let along = (centre - from).dot(way);
    let off = (from + way * along).distance_squared(centre);
    if off > radius * radius {
        return None;
    }
    let entry = along - (radius * radius - off).sqrt();
    (0.0..=length).contains(&entry).then(|| from + way * entry)
}

/// Its beam's width by the charge (0x3666A8).
fn width(def: &Refractor, charge: f32) -> f32 {
    let (base, from, per, most) = def.width;
    if charge > from {
        (base + (charge - from) * per).min(most)
    } else {
        base
    }
}

/// On a ledge it goes down (hero states 0x17–0x1A).
fn on_ledge(state: HeroState) -> bool {
    matches!(
        state,
        HeroState::LedgeGrab | HeroState::LedgeHang | HeroState::LedgeShimmy(_)
    )
}

/// One tick of the Refractor in his hand (0x365678).
pub(super) fn refractor(
    arsenal: &mut Arsenal,
    gun: &Gun,
    def: &Refractor,
    gun_input: &GunInput,
    rng: &mut SimRng,
    out: &mut Outcome,
) {
    let hero = gun_input.hero;
    let state = arsenal
        .trigger
        .refractor
        .get_or_insert_with(Default::default);
    let ledge = on_ledge(hero.state);
    step_stage(state, def, ledge);

    // Its spin (0x366120), then the look's blend (0x366058).
    let charged = state.charge > 0.0;
    if charged {
        state.power = (state.power + def.power_rise).min(1.0);
    } else if state.power < def.power_rest {
        state.power = (state.power + def.power_up).min(def.power_rest);
    } else {
        state.power = (state.power - def.power_down).max(def.power_rest);
    }
    state.spin = (state.spin + state.power * def.spin).rem_euclid(std::f32::consts::TAU);
    let looking = hero.state == HeroState::Look;
    state.look = if looking {
        (state.look + 1).min(def.look_ticks)
    } else {
        state.look.saturating_sub(1)
    };
    let blend = state.look as f32 / def.look_ticks.max(1) as f32;

    // The sphere (0x365F48), from his facing at the muzzle (0x365E58).
    let muzzle = gun.muzzle;
    let facing = gun.facing;
    let middle = hero.position + hero.up() * def.middle;
    let share = def.share + def.look_share * blend;
    let centre = middle.lerp(muzzle, share) - facing * (def.look_back * blend);
    state.sphere = Some((centre, state.radius));

    // Its beam (0x3669F8): charged and at full power. In the look it aims at what the
    // view's line meets within its reach (0x366900).
    state.beam = None;
    if charged && state.power >= 1.0 {
        let aim = match gun_input.view.filter(|_| looking) {
            Some(view) => {
                let line = view.direction * def.reach;
                let reach = gun_input
                    .world
                    .cast_ray(view.eye, line)
                    .map_or(1.0, |hit| hit.fraction);
                (view.eye + line * reach - muzzle).normalize_or(facing)
            }
            None => facing,
        };
        let line = aim * def.reach;
        let wall = gun_input
            .world
            .cast_ray(muzzle, line)
            .map_or(1.0, |hit| hit.fraction);
        let width = width(def, state.charge);
        let ball = def.ball * width;
        // The game's line meets the target's own shape and then lays a ball there; here
        // the line meets its hurtbox grown by the ball.
        let grown: Vec<_> = gun_input
            .targets
            .iter()
            .map(|target| super::GunTarget {
                radius: target.radius + ball,
                ..*target
            })
            .collect();
        let struck = first_target(&grown, muzzle, muzzle + line * wall, |target| target.alive);
        let end = struck.map_or(wall, |(_, t)| t * wall);
        let to = muzzle + line * end;
        state.beam = Some((muzzle, to));
        out.event(gun.weapon, GunEventKind::Ray { from: muzzle, to });
        arsenal.sustain = Some(Sustain::Beaming);
        let state = arsenal.trigger.refractor.as_mut().expect("set above");
        if let Some((index, _)) = struck {
            let target = &gun_input.targets[index];
            let side = rng.range_f32(def.push.0, def.push.1);
            let side = if rng.below(2) == 0 { side } else { -side };
            out.hits.push(Hit {
                target: target.entity,
                weapon: gun.weapon,
                damage: state.charge,
                push: aim.cross(Vec3::Y).normalize_or_zero() * side,
                shock: false,
                acid: false,
            });
            let again = match state.struck {
                Some((entity, ticks)) => entity != target.entity || ticks > def.sound_again_ticks,
                None => true,
            };
            if again {
                state.struck = Some((target.entity, 0));
                out.event(
                    gun.weapon,
                    GunEventKind::Impact {
                        at: to + aim * (def.ahead * width),
                        surface: None,
                    },
                );
            }
        }
    }
    let state = arsenal.trigger.refractor.as_mut().expect("set above");
    if let Some((_, ticks)) = &mut state.struck {
        *ticks += 1;
    }
    if state.charge_ticks > 0 {
        state.charge_ticks -= 1;
    }
    if state.charge_ticks == 0 {
        state.charge = 0.0;
    }
    state.charged_now = false;
}

/// Its coming up and going down (0x365678's states).
fn step_stage(state: &mut RefractorState, def: &Refractor, ledge: bool) {
    match state.stage {
        Stage::Start => {
            state.radius = def.radius.0;
            state.rings = def.rings.0;
            state.power = 0.0;
            state.stage = Stage::Wait(def.wait_ticks);
        }
        Stage::Wait(left) => {
            let left = left.saturating_sub(1);
            state.stage = if left == 0 {
                Stage::Grow
            } else if ledge {
                Stage::Down
            } else {
                Stage::Wait(left)
            };
        }
        Stage::Grow if ledge => state.stage = Stage::Shrink,
        Stage::Grow => {
            state.radius = (state.radius + def.grow).min(def.radius.1);
            state.rings = (state.rings + def.rings_grow).min(def.rings.1);
            if state.radius >= def.radius.1 && state.rings >= def.rings.1 {
                state.stage = Stage::Up;
            }
        }
        Stage::Up if ledge => {
            state.stage = Stage::Shrink;
            shrink(state, def);
        }
        Stage::Up => {}
        Stage::Shrink => shrink(state, def),
        Stage::Down if ledge => {}
        Stage::Down => state.stage = Stage::Wait(def.wait_ticks),
    }
}

fn shrink(state: &mut RefractorState, def: &Refractor) {
    state.rings -= def.rings_shrink;
    if state.rings < def.rings.0 {
        state.rings = def.rings.0;
        state.radius = def.radius.0;
        state.stage = Stage::Down;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_enters_the_sphere_where_it_first_meets_it() {
        let at = enters_sphere(Vec3::new(0.0, 0.0, 10.0), Vec3::ZERO, Vec3::ZERO, 1.0);
        assert!(at.unwrap().abs_diff_eq(Vec3::new(0.0, 0.0, 1.0), 1e-5));
        // Beside it, short of it, or from inside it: no.
        assert_eq!(
            enters_sphere(
                Vec3::new(2.0, 0.0, 10.0),
                Vec3::new(2.0, 0.0, -10.0),
                Vec3::ZERO,
                1.0
            ),
            None
        );
        assert_eq!(
            enters_sphere(
                Vec3::new(0.0, 0.0, 10.0),
                Vec3::new(0.0, 0.0, 2.0),
                Vec3::ZERO,
                1.0
            ),
            None
        );
        assert_eq!(
            enters_sphere(Vec3::ZERO, Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO, 1.0),
            None
        );
    }
}
