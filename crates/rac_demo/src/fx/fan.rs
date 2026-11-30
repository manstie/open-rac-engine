//! Arcs fanned out from a shot to each of its ends, drawn afresh each frame along the
//! game's curve: the Spitting Hydra's spit (0x321210, drawn by 0x321E98; `effects.md`,
//! "Spitting Hydra").

use bevy::prelude::*;
use rac_combat::weapons::{Shot, ShotKind};
use rac_combat::{Armory, Arsenal};
use rac_hero::{CollisionScene, CollisionWorld, Hero};
use rac_sim::SimTick;
use serde::Deserialize;

use super::rope::{Slots, Strand, drop_undrawn, lay_strands, put_mesh};
use super::{Emit, FxImages, FxRecipes, FxRng, Making, eye, fx_material};

/// Strands from a shot to each of its ends, through `points` points of the game's curve
/// (0x4420D0): it leaves the shot heading away from a point `bow` units off it, below it
/// turned round the way by `roll.0` degrees for the first end and `roll.1` more for each
/// after, and comes into its end heading for a point `past` units beyond it. Each end
/// first shows `stagger.0` ticks after the one before, plus up to `stagger.1`. An arc
/// stops at the first of its pieces past the first that meets the world, showing `wall`
/// there each tick (0x3220F8's `coll_line`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Fan {
    pub points: usize,
    pub bow: f32,
    pub roll: (f32, f32),
    pub past: f32,
    #[serde(default)]
    pub stagger: (u32, u32),
    pub strands: Vec<Strand>,
    #[serde(default)]
    pub wall: Vec<Emit>,
}

impl Fan {
    /// The points of end `index`'s arc from `from` to `to`, both included.
    pub(crate) fn curve(&self, index: usize, from: Vec3, to: Vec3) -> Vec<Vec3> {
        let way = (to - from).normalize_or(Vec3::NEG_Z);
        let roll = (self.roll.0 + self.roll.1 * index as f32).to_radians();
        let control = from + Quat::from_axis_angle(way, roll) * Vec3::NEG_Y * self.bow;
        let beyond = to + way * self.past;
        cubic(self.points, from, to, control, beyond)
    }

    /// The points of end `index`'s arc from `from` to `to`, cut where it meets the world:
    /// with the point it stops at, if it does.
    pub(crate) fn cut_curve(
        &self,
        index: usize,
        from: Vec3,
        to: Vec3,
        world: Option<&dyn CollisionWorld>,
    ) -> (Vec<Vec3>, Option<Vec3>) {
        let mut curve = self.curve(index, from, to);
        let stop = world.and_then(|world| cut(&mut curve, world));
        (curve, stop)
    }

    /// The arcs of `shot` that show now, by end, from the shot to each end.
    fn shown<'a>(&'a self, shot: &'a Shot) -> impl Iterator<Item = (usize, Vec3)> + 'a {
        let ShotKind::Spit { ends, .. } = &shot.kind else {
            return None.into_iter().flatten();
        };
        Some(
            ends.iter()
                .copied()
                .enumerate()
                .filter(|&(end, _)| shot.ticks >= self.shows_at(shot.serial, end)),
        )
        .into_iter()
        .flatten()
    }

    /// When end `index` of shot `serial` first shows, in ticks of the shot's age.
    fn shows_at(&self, serial: u32, index: usize) -> u32 {
        // The game rolls each end's wait once; a hash of the shot and end stands for it.
        let roll = (u64::from(serial) << 8 | index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.stagger.0 * index as u32 + (roll >> 40) as u32 % (self.stagger.1 + 1)
    }
}

/// Ends `curve` at the start of its first piece past the first that meets the world, as
/// the game's draw stops there (0x3220F8 tests each piece but the gun's with `coll_line`):
/// that point, if it does.
fn cut(curve: &mut Vec<Vec3>, world: &dyn CollisionWorld) -> Option<Vec3> {
    let piece = (1..curve.len().saturating_sub(1))
        .find(|&i| world.cast_ray(curve[i], curve[i + 1] - curve[i]).is_some())?;
    curve.truncate(piece + 1);
    Some(curve[piece])
}

/// Shows each fanned shot's `wall` where its arcs meet the world, each tick (the game's
/// draw throws them each frame it is cut, 0x3220F8).
pub(crate) fn emit_fan_walls(
    recipes: Res<FxRecipes>,
    armory: Res<Armory>,
    heroes: Query<&Arsenal, With<Hero>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    scene: Option<Res<CollisionScene>>,
    mut rng: ResMut<FxRng>,
    mut making: Making,
) {
    let Some(scene) = scene else {
        return;
    };
    let eye = eye(&cameras);
    let mut spawner = making.spawner();
    for arsenal in &heroes {
        for shot in &arsenal.shots {
            let key = armory
                .get(shot.weapon)
                .map_or("", |def| def.effects.as_str());
            let Some(fan) = recipes.fan(key, shot.level, Some(shot.kind.name())) else {
                continue;
            };
            if fan.wall.is_empty() {
                continue;
            }
            for (end, to) in fan.shown(shot) {
                let (_, stop) = fan.cut_curve(end, shot.position, to, Some(&scene.0));
                let Some(at) = stop else {
                    continue;
                };
                for emit in recipes.expand(&fan.wall) {
                    spawner.emit(emit, at, None, eye, &mut rng);
                }
            }
        }
    }
}

/// `points` points of the game's curve (0x4420D0) from `from` to `to`, both included: it
/// leaves `from` heading away from `control` and comes into `to` heading on along
/// `beyond − from`. The game steps t by 1 / `points` and puts its last point at the end.
pub(crate) fn cubic(points: usize, from: Vec3, to: Vec3, control: Vec3, beyond: Vec3) -> Vec<Vec3> {
    // p(t) = b t³ + (a − b) t² + (to − control) t + from, with a = control − from and
    // b = beyond − to − a: it heads along to − control at the start and along
    // beyond − from at the end.
    let a = control - from;
    let b = beyond - to - a;
    let last = points.max(2) - 1;
    (0..=last)
        .map(|point| {
            let t = if point == last {
                1.0
            } else {
                point as f32 / points as f32
            };
            b * t * t * t + (a - b) * t * t + (to - control) * t + from
        })
        .collect()
}

/// The fans' strands drawn now: by player, shot, end and the strand's place in its
/// recipe.
#[derive(Resource, Debug, Default)]
pub(crate) struct Fans(Slots<(usize, u32, usize, usize)>);

/// Lays each fanned shot's strands to its ends this frame, making those that start and
/// dropping those whose shots are gone.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_fans(
    recipes: Res<FxRecipes>,
    armory: Res<Armory>,
    images: Res<FxImages>,
    time: Res<Time>,
    heroes: Query<(&Hero, &Arsenal)>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    scene: Option<Res<CollisionScene>>,
    mut fans: ResMut<Fans>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    tick: Res<SimTick>,
    mut places: Query<&mut Transform>,
    mut commands: Commands,
) {
    let eye = eye(&cameras);
    let world = scene
        .as_deref()
        .map(|scene| &scene.0 as &dyn CollisionWorld);
    let ticks = time.elapsed_secs_wrapped() * 60.0;
    let mut drawn = Vec::new();
    for (hero, arsenal) in &heroes {
        for shot in &arsenal.shots {
            let key = armory
                .get(shot.weapon)
                .map_or("", |def| def.effects.as_str());
            let Some(fan) = recipes.fan(key, shot.level, Some(shot.kind.name())) else {
                continue;
            };
            for (end, to) in fan.shown(shot) {
                let (curve, _) = fan.cut_curve(end, shot.position, to, world);
                let which = (hero.player as u64) << 48 | u64::from(shot.serial) << 8 | end as u64;
                let mut rng = FxRng::for_tick(tick.0, which);
                let laid = lay_strands(&fan.strands, &curve, false, eye, ticks, &mut rng);
                for (index, mesh, place) in laid {
                    let id = (hero.player, shot.serial, end, index);
                    let strand = &fan.strands[index];
                    put_mesh(
                        &mut fans.0,
                        id,
                        mesh,
                        place,
                        &mut meshes,
                        &mut places,
                        |shown| {
                            let material = fx_material(
                                &mut materials,
                                &images,
                                strand.texture,
                                strand.colour,
                                strand.blend,
                            );
                            commands
                                .spawn((Name::new("fan strand"), shown, MeshMaterial3d(material)))
                                .id()
                        },
                    );
                    drawn.push(id);
                }
            }
        }
    }
    drop_undrawn(&mut fans.0, &drawn, &mut commands);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fan(roll: (f32, f32)) -> Fan {
        Fan {
            points: 16,
            bow: 15.0,
            roll,
            past: 30.0,
            stagger: (2, 7),
            strands: Vec::new(),
            wall: Vec::new(),
        }
    }

    #[test]
    fn an_arc_runs_from_the_shot_to_its_end_bowing_away_from_its_turn() {
        let (from, to) = (Vec3::ZERO, Vec3::new(0.0, 0.0, -32.0));
        // Turned 0°, the point it heads away from is below: it bows up.
        let curve = fan((0.0, 107.0)).curve(0, from, to);
        assert_eq!(curve.len(), 16);
        assert_eq!(curve[0], from);
        assert!(curve[15].distance(to) < 1e-4);
        assert!(curve[1..15].iter().all(|point| point.y > 0.0));
        // The next end is turned 107° round the way: it bows to the side, as far.
        let side = fan((0.0, 107.0)).curve(1, from, to);
        assert!(side[7].x.abs() > side[7].y.abs());
        assert!((side[7].length() - curve[7].length()).abs() < 1e-3);
    }

    #[test]
    fn an_arc_stops_where_a_piece_past_the_first_meets_a_wall() {
        use rac_hero::{BodyPlacement, Collider, ParryWorld};
        let (from, to) = (Vec3::ZERO, Vec3::new(0.0, 0.0, -32.0));
        let whole = fan((0.0, 107.0)).curve(0, from, to);
        // A wall across the way, 20 u on.
        let wall = ParryWorld::new(&[BodyPlacement::fixed(
            Collider::Cuboid {
                half_extents: Vec3::new(50.0, 50.0, 0.5),
            },
            Vec3::new(0.0, 0.0, -20.0),
            Quat::IDENTITY,
        )]);
        let (cut, stop) = fan((0.0, 107.0)).cut_curve(0, from, to, Some(&wall));
        let stop = stop.expect("cut at the wall");
        assert!(cut.len() < whole.len());
        assert_eq!(cut.last(), Some(&stop));
        assert!(stop.z > -19.5 && cut.iter().all(|point| point.z > -19.5));
        // The piece that met it is the next one on the whole arc.
        let next = whole[cut.len()];
        assert!(next.z < -19.5, "{next}");
        // Nothing in the way, or no world: the whole arc.
        let (uncut, none) = fan((0.0, 107.0)).cut_curve(0, from, to, None);
        assert_eq!((uncut, none), (whole, None));
    }

    #[test]
    fn each_end_shows_after_the_one_before_within_its_stagger() {
        let fan = fan((0.0, 107.0));
        for serial in 0..20 {
            for end in 0..7 {
                let at = fan.shows_at(serial, end);
                assert!((2 * end as u32..=2 * end as u32 + 7).contains(&at), "{at}");
            }
        }
    }
}
