//! UYA's Dynamo platforms (class 0x1607, its update 0x349C78 in the Phoenix's build;
//! `hero-controller.md`, "The Hypershot", "Dynamo platforms"): folded away 2 u above their
//! place, nothing to stand on, until the Hypershot's shock powers one. It then unfolds
//! (sequence 1) easing down to its place with its collision on, holds there (sequence 2)
//! for its pvars' +0x150 + +0x154 seconds, and folds (sequence 3) easing back up, its
//! collision going as the fold ends, or at once with the hero more than 5 u off.

use bevy::prelude::*;
use rac_hero::{Hero, HeroBody, Material, SwingTarget, SwingTargetKind};
use rac_sim::{SimId, SimTransform};

/// How far above its place a folded platform sits (0x1DD660), and the share of the way
/// there it eases each tick (0x1DD664).
pub const RAISED: f32 = 2.0;
pub const EASE: f32 = 0.05;
/// Its sequences' lengths, which time its stages: unfolding (1) and folding (3).
pub const UNFOLD_TICKS: u32 = 42;
pub const FOLD_TICKS: u32 = 38;
/// Folding, it lets go of a hero further off than this at once.
pub const LETS_GO_BEYOND: f32 = 5.0;

/// A Dynamo platform: `rest` the middle of its box in its place, `hold_ticks` how long it
/// stays up (UYA's are all 2 + 2 seconds).
#[derive(Component, Debug, Clone, PartialEq)]
#[require(SimId)]
pub struct DynamoPlatform {
    pub rest: Vec3,
    pub hold_ticks: u32,
    pub stage: DynamoStage,
    /// Ticks in the stage.
    pub ticks: u32,
    /// How far above its place it is now.
    pub raised: f32,
    /// Its collision is on (moby +0x98).
    pub solid: bool,
}

/// A platform's states: 1, 2, 3 and 4 in the game's numbering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamoStage {
    Folded,
    Unfolding,
    Up,
    Folding,
}

impl DynamoPlatform {
    pub fn new(rest: Vec3) -> Self {
        Self {
            rest,
            hold_ticks: 240,
            stage: DynamoStage::Folded,
            ticks: 0,
            raised: RAISED,
            solid: false,
        }
    }

    /// Where its middle is now.
    pub fn position(&self) -> Vec3 {
        self.rest + Vec3::Y * self.raised
    }

    /// Whether the Hypershot looks for it: not while it unfolds or holds (the search
    /// skips the moby's states 2 and 3). A shock while it folds is lost.
    pub fn ready(&self) -> bool {
        matches!(self.stage, DynamoStage::Folded | DynamoStage::Folding)
    }

    /// One tick: `shocked` if the Hypershot struck it, `nearest` the nearest hero's
    /// distance.
    pub fn step(&mut self, shocked: bool, nearest: f32) {
        self.ticks += 1;
        let low = matches!(self.stage, DynamoStage::Unfolding | DynamoStage::Up);
        let target = if low { 0.0 } else { RAISED };
        self.raised += (target - self.raised) * EASE;
        let next = match self.stage {
            DynamoStage::Folded if shocked => Some(DynamoStage::Unfolding),
            DynamoStage::Unfolding if self.ticks >= UNFOLD_TICKS => Some(DynamoStage::Up),
            DynamoStage::Up if self.ticks > self.hold_ticks => Some(DynamoStage::Folding),
            DynamoStage::Folding => {
                if nearest > LETS_GO_BEYOND {
                    self.solid = false;
                }
                (self.ticks >= FOLD_TICKS).then_some(DynamoStage::Folded)
            }
            _ => None,
        };
        if let Some(stage) = next {
            self.stage = stage;
            self.ticks = 0;
            match stage {
                DynamoStage::Unfolding => self.solid = true,
                DynamoStage::Folded => self.solid = false,
                _ => {}
            }
        }
    }
}

/// Steps each platform, powering those a hero's shock struck last tick, and sets what
/// the hero's collision and Hypershot see of it from its state (so they come back with
/// it after a rollback).
pub(crate) fn step_platforms(
    heroes: Query<&HeroBody, With<Hero>>,
    others: Query<&SimId, (With<SwingTarget>, Without<DynamoPlatform>)>,
    mut platforms: Query<(
        &SimId,
        &mut DynamoPlatform,
        &mut SwingTarget,
        &mut Material,
        &mut SimTransform,
    )>,
) {
    // The hero's shock names its target by its place in the scene's list, which is by
    // `SimId` (`rac_hero`'s `gather_colliders`).
    let mut order: Vec<SimId> = others.iter().copied().collect();
    order.extend(platforms.iter().map(|(id, ..)| *id));
    order.sort();
    let struck: Vec<SimId> = heroes
        .iter()
        .filter_map(|body| body.0.hypershot.shocked)
        .filter_map(|index| order.get(index).copied())
        .collect();
    let feet: Vec<Vec3> = heroes.iter().map(|body| body.0.position).collect();
    for (id, mut platform, mut target, mut material, mut transform) in &mut platforms {
        let nearest = feet
            .iter()
            .map(|at| at.distance(platform.position()))
            .fold(f32::INFINITY, f32::min);
        platform.step(struck.contains(id), nearest);
        transform.translation = platform.position();
        target.ready = platform.ready();
        *material = if platform.solid {
            Material::Solid
        } else {
            Material::Ghost
        };
    }
}

/// What a Dynamo platform is spawned with, in its place.
pub fn dynamo_bundle(rest: Vec3) -> impl Bundle {
    let platform = DynamoPlatform::new(rest);
    (
        SimTransform::from_translation(platform.position()),
        SwingTarget::new(platform.position(), SwingTargetKind::Dynamo),
        Material::Ghost,
        platform,
    )
}

/// The greybox's look of a platform, a child of it: flat and small while folded, growing
/// to the whole box as it unfolds and shrinking as it folds.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct DynamoLook;

/// How unfolded a platform looks, 0 to 1.
fn unfolded(platform: &DynamoPlatform) -> f32 {
    let t = platform.ticks as f32;
    match platform.stage {
        DynamoStage::Folded => 0.0,
        DynamoStage::Unfolding => (t / UNFOLD_TICKS as f32).min(1.0),
        DynamoStage::Up => 1.0,
        DynamoStage::Folding => 1.0 - (t / FOLD_TICKS as f32).min(1.0),
    }
}

pub(crate) fn show_platforms(
    platforms: Query<(&DynamoPlatform, &Children)>,
    mut looks: Query<&mut Transform, With<DynamoLook>>,
) {
    for (platform, children) in &platforms {
        let open = unfolded(platform);
        for child in children {
            if let Ok(mut transform) = looks.get_mut(*child) {
                transform.scale = Vec3::new(0.25 + 0.75 * open, 1.0, 0.25 + 0.75 * open);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shock_unfolds_it_down_to_its_place_holds_then_folds_it_away() {
        let mut platform = DynamoPlatform::new(Vec3::ZERO);
        for _ in 0..100 {
            platform.step(false, 1.0);
        }
        assert_eq!(platform.stage, DynamoStage::Folded);
        assert!(!platform.solid && platform.ready());
        assert!((platform.raised - RAISED).abs() < 1e-4);
        platform.step(true, 1.0);
        assert_eq!(platform.stage, DynamoStage::Unfolding);
        assert!(platform.solid && !platform.ready());
        let mut ticks = 0;
        while platform.stage != DynamoStage::Folding {
            platform.step(false, 1.0);
            ticks += 1;
        }
        assert_eq!(ticks, UNFOLD_TICKS + 240 + 1);
        // Eased nearly to its place: 5% of the way a tick.
        assert!(platform.raised < 0.01, "{}", platform.raised);
        assert!(platform.solid && platform.ready());
        let mut folding = 0;
        while platform.stage == DynamoStage::Folding {
            platform.step(false, 1.0);
            folding += 1;
            assert_eq!(platform.solid, platform.stage == DynamoStage::Folding);
        }
        assert_eq!(folding, FOLD_TICKS);
        assert!(!platform.solid);
    }

    #[test]
    fn folding_it_lets_go_at_once_with_the_hero_far_off() {
        let mut platform = DynamoPlatform::new(Vec3::ZERO);
        platform.step(true, 1.0);
        while platform.stage != DynamoStage::Folding {
            platform.step(false, 9.0);
        }
        assert!(platform.solid);
        platform.step(false, 9.0);
        assert!(!platform.solid);
        assert_eq!(platform.stage, DynamoStage::Folding);
    }

    #[test]
    fn a_shock_while_it_folds_is_lost() {
        let mut platform = DynamoPlatform::new(Vec3::ZERO);
        platform.step(true, 1.0);
        while platform.stage != DynamoStage::Folding {
            platform.step(false, 1.0);
        }
        platform.step(true, 1.0);
        assert_eq!(platform.stage, DynamoStage::Folding);
    }
}
