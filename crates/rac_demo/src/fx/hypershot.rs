//! The Hypershot's glows and sparks (`hero-controller.md`, "The Hypershot"): at the hook
//! and where the rope leaves the gadget while the rope is out (the rope's draw,
//! `FUN_002fe250`, and `FUN_002fe070`), the glow pulsing on the gadget's tip while it shows
//! (`FUN_002fd0a0`), and the domes of light the targets show (`fx_dome`, 0x409A50 in
//! Veldin's build, drawn by the Phoenix's 0x300BF8 and 0x300DA8). `swell`'s `Rings` are
//! the same ball, but with its u running on round it; here it goes 0 and 1 by turns, as
//! the game's does. The rope's strands are [`super::rope`]'s.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::math::ops;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use rac_rig::HeroRig;
use rac_sim::SimTick;
use serde::Deserialize;

use super::rope::{Slots, Strand, drop_undrawn, lay_strands, put_mesh, strand_material};
use super::{Blend, Emit, FxImages, FxRecipes, FxRng, Making, Tex, Trail, eye};

/// The Hypershot's effects besides its rope.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct HypershotFx {
    /// What shows each tick at the hook while the rope is out.
    #[serde(default)]
    pub hook: Vec<Emit>,
    /// What is laid each tick where the rope leaves the gadget while it is out.
    #[serde(default)]
    pub rope_from: Vec<Trail>,
    /// The glow on the gadget's tip while it shows.
    #[serde(default)]
    pub tip: Option<Pulse>,
    /// The swing and pull targets' glows.
    #[serde(default)]
    pub swing_target: Option<TargetDome>,
    #[serde(default)]
    pub pull_target: Option<TargetDome>,
    /// The shock's lightning at a Dynamo platform.
    #[serde(default)]
    pub shock: Option<ShockArcs>,
}

/// The shock's three arcs (`FUN_002fd258` lays them, `FUN_002fd500` moves them on and
/// `FUN_002fd9e0` draws them): each a curve from the gadget's tip to the platform with its
/// `strands` drawn through it, and `end` glowing where it meets the platform once it has
/// reached it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ShockArcs {
    pub strands: Vec<Strand>,
    #[serde(default)]
    pub end: Vec<PulseGlow>,
}

impl HypershotFx {
    pub(crate) fn textures(&self) -> Vec<Tex> {
        let emits = self.hook.iter().flat_map(Emit::textures);
        let trails = self
            .rope_from
            .iter()
            .flat_map(|trail| trail.textures.clone());
        let pulse = self.tip.iter().flat_map(|tip| &tip.glows);
        let shock = self.shock.iter().flat_map(|shock| {
            let strands = shock.strands.iter().map(|strand| strand.texture);
            strands.chain(shock.end.iter().map(|glow| glow.texture))
        });
        emits
            .chain(trails)
            .chain(pulse.map(|glow| glow.texture))
            .chain(shock)
            .chain(self.domes().map(|dome| dome.texture))
            .collect()
    }

    pub(crate) fn domes(&self) -> impl Iterator<Item = &TargetDome> {
        self.swing_target.iter().chain(&self.pull_target)
    }
}

/// Camera-facing glows laid each tick at a point, pulsing: each one's size and colour go
/// from the first of their pair to the second and back as (1 + cos(`rate` × ticks)) / 2
/// does, `below` under the point.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Pulse {
    pub rate: f32,
    #[serde(default)]
    pub below: f32,
    pub glows: Vec<PulseGlow>,
}

/// One of a [`Pulse`]'s glows, `size` across, `nearer` units toward the camera.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PulseGlow {
    pub texture: Tex,
    pub size: (f32, f32),
    pub colour: ([f32; 4], [f32; 4]),
    #[serde(default)]
    pub nearer: f32,
    #[serde(default)]
    pub blend: Blend,
}

impl PulseGlow {
    /// The glow for one tick, `swell` (0 to 1) of the way from its first look to its
    /// second.
    fn at(&self, swell: f32) -> Emit {
        let size = self.size.0 + (self.size.1 - self.size.0) * swell;
        let (from, to) = (
            Vec4::from_array(self.colour.0),
            Vec4::from_array(self.colour.1),
        );
        let colour = from.lerp(to, swell).to_array();
        Emit::Glow {
            texture: self.texture,
            size,
            end_size: size,
            ticks: 1,
            colour,
            end_alpha: colour[3],
            roll: None,
            spin: 0.0,
            ahead: 0.0,
            delay: 0,
            nearer: self.nearer,
            lens: false,
            flash: false,
            blend: self.blend,
        }
    }
}

/// A target's dome of light: `rings` rings a tenth of a turn apart from its pole, each of
/// ten pieces round, 1 u across at most and `length` from its base to its pole, so five
/// make a half sphere and ten a whole one. Its base is `base` out from the target's middle
/// along the model's −X (the game's y), its pole toward the middle; `mirrored`, a second
/// the other way. Its colour fades from the pole to nothing at its last ring, added; its
/// texture lies once along each ring's band and across each piece, back and forth round
/// it, and moves outward `scroll` of a band a tick.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TargetDome {
    pub texture: Tex,
    pub colour: [f32; 4],
    pub rings: u32,
    pub base: f32,
    pub length: f32,
    #[serde(default)]
    pub mirrored: bool,
    pub scroll: f32,
    #[serde(default)]
    pub blend: Blend,
}

/// The pieces round each of a dome's rings, and the turn between its rings.
const AROUND: usize = 10;
const RING_TURN: f32 = PI / 10.0;

impl TargetDome {
    /// Where each of the dome's meshes ([`dome_mesh`]) sits in the target's model: its base
    /// out along the axis, its pole (the mesh's +Z) back toward the middle.
    pub(crate) fn places(&self) -> Vec<Transform> {
        let sides: &[f32] = if self.mirrored { &[1.0, -1.0] } else { &[1.0] };
        sides
            .iter()
            .map(|&side| {
                let out = Vec3::NEG_X * side;
                Transform::from_translation(out * self.base)
                    .with_rotation(Quat::from_rotation_arc(Vec3::Z, -out))
            })
            .collect()
    }
}

/// A dome's mesh, its base ring's middle at the origin and its pole along +Z: as the game
/// lays its strips (`fx_dome`), the pole and each ring of 11 points (the first again at the
/// end), ring i at sin(i π / 10) out and cos(i π / 10) × `length` up; u 0 and 1 by turns
/// round each ring, v 0 at the pole and one less each ring; the colour's brightness
/// falling from 1 at the pole to 0 at the last ring.
pub(crate) fn dome_mesh(dome: &TargetDome) -> Mesh {
    let rings = dome.rings.max(1) as usize;
    let mut positions = Vec::with_capacity((rings + 1) * (AROUND + 1));
    let mut uvs = Vec::with_capacity(positions.capacity());
    let mut colours = Vec::with_capacity(positions.capacity());
    for ring in 0..=rings {
        let turn = ring as f32 * RING_TURN;
        let (out, up) = (ops::sin(turn), ops::cos(turn) * dome.length);
        let shade = 1.0 - ring as f32 / rings as f32;
        for piece in 0..=AROUND {
            let round = piece as f32 * TAU / AROUND as f32;
            positions.push([out * ops::cos(round), out * ops::sin(round), up]);
            uvs.push([(piece % 2) as f32, -(ring as f32)]);
            colours.push([shade, shade, shade, 1.0]);
        }
    }
    let mut indices = Vec::with_capacity(rings * AROUND * 6);
    let row = (AROUND + 1) as u32;
    for ring in 0..rings as u32 {
        for piece in 0..AROUND as u32 {
            let (a, b) = (ring * row + piece, (ring + 1) * row + piece);
            indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
    .with_inserted_indices(Indices::U32(indices))
}

/// How far a dome's texture has moved by `ticks`, in bands: what its v is moved by.
pub(crate) fn dome_scroll(dome_scroll: f32, ticks: f32) -> f32 {
    (ticks * dome_scroll).rem_euclid(1.0)
}

/// Lays each hero's Hypershot glows and sparks for the tick: on the gadget's tip while it
/// shows, and at the hook and where the rope leaves the gadget while the rope is out, where
/// the rig last laid them.
pub(crate) fn emit_hypershot(
    recipes: Res<FxRecipes>,
    rigs: Query<&HeroRig>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    tick: Res<SimTick>,
    mut rng: ResMut<FxRng>,
    mut making: Making,
) {
    let Some(fx) = recipes.hypershot() else {
        return;
    };
    let mut spawner = making.spawner();
    let eye = eye(&cameras);
    for rig in &rigs {
        if let (Some(tip), Some(pulse)) = (rig.hypershot_tip(), &fx.tip) {
            // The game's angle wraps; the tick's count is kept small before it's a float.
            let turn = (tick.0 as f64 * pulse.rate as f64).rem_euclid(std::f64::consts::TAU);
            let swell = (1.0 + ops::cos(turn as f32)) / 2.0;
            let at = tip - Vec3::Y * pulse.below;
            for glow in &pulse.glows {
                spawner.emit(&glow.at(swell), at, None, eye, &mut rng);
            }
        }
        let Some(rope) = rig.hypershot_rope() else {
            continue;
        };
        let (hook, from) = (rope[0], rope[rope.len() - 1]);
        for emit in recipes.expand(&fx.hook) {
            spawner.emit(emit, hook, None, eye, &mut rng);
        }
        for trail in &fx.rope_from {
            for _ in 0..trail.count(0.0, rng.unit()) {
                spawner.trail(trail, from, Vec3::ZERO, 1.0, &mut rng);
            }
        }
    }
}

/// The points of each arc (24, as the game's), the most each is moved off the curve each
/// frame, the ticks it fades over once it has reached, and how fast its control points
/// turn while it reaches out (×100 a tick) and after (×50).
const ARC_POINTS: usize = 24;
const ARC_JITTER: f32 = 0.075;
const ARC_FADE_TICKS: u32 = 15;
const ARC_TURN_REACHING: f32 = 100.0;
const ARC_TURN_AFTER: f32 = 50.0;

/// One lightning arc: its end, how many ticks it has left to reach it and of its fade,
/// and the angles, rates and lengths (in the game's x, y, z) of the offsets of its two
/// control points from its ends.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ShockArc {
    player: usize,
    id: u64,
    end: Vec3,
    reach: u32,
    reach_left: u32,
    fade_left: u32,
    angles: [f32; 6],
    rates: [f32; 6],
    lengths: [f32; 6],
}

impl ShockArc {
    fn new(player: usize, id: u64, end: Vec3, reach: u32, rng: &mut FxRng) -> Self {
        Self {
            player,
            id,
            end,
            reach,
            reach_left: reach,
            fade_left: ARC_FADE_TICKS,
            angles: [0; 6].map(|_| rng.between((-PI, PI))),
            rates: [0; 6].map(|_| {
                let size = rng.between((0.001, 0.005));
                if rng.unit() < 0.5 { -size } else { size }
            }),
            lengths: [0; 6].map(|_| rng.between((3.25, 4.75)) * 0.5),
        }
    }

    /// One tick: its control points turn, then it reaches on or fades. Whether it lasts.
    fn step(&mut self) -> bool {
        let turn = if self.reach_left > 0 {
            ARC_TURN_REACHING
        } else {
            ARC_TURN_AFTER
        };
        for (angle, rate) in self.angles.iter_mut().zip(self.rates) {
            *angle = (*angle + rate * turn + PI).rem_euclid(TAU) - PI;
        }
        if self.reach_left > 0 {
            self.reach_left -= 1;
            true
        } else {
            self.fade_left = self.fade_left.saturating_sub(1);
            self.fade_left > 0
        }
    }

    /// Its control points' offsets from its start and end, in the kit's axes.
    fn offsets(&self) -> (Vec3, Vec3) {
        let [a, b, c, d, e, f] = self.angles;
        let [ra, rb, rc, rd, re, rf] = self.lengths;
        let game = |x: f32, y: f32, z: f32| Vec3::new(x, z, -y);
        (
            game(ops::sin(a) * ra, ops::cos(b) * rb, -ops::cos(c) * rc),
            game(ops::sin(d) * rd, ops::cos(e) * re, -ops::cos(f) * rf),
        )
    }

    /// Its points this frame from `start`: the curve to where it has reached so far, each
    /// point moved up to [`ARC_JITTER`] off it.
    fn points(&self, start: Vec3, rng: &mut FxRng) -> Vec<Vec3> {
        let reached = 1.0 - self.reach_left as f32 / self.reach.max(1) as f32;
        let end = start.lerp(self.end, reached);
        let (out, back) = self.offsets();
        let (one, two) = (start + out, end + back);
        (0..ARC_POINTS)
            .map(|index| {
                let t = index as f32 / (ARC_POINTS - 1) as f32;
                let u = 1.0 - t;
                let point = start * (u * u * u)
                    + one * (3.0 * u * u * t)
                    + two * (3.0 * u * t * t)
                    + end * (t * t * t);
                let jitter = Vec3::new(rng.unit() - 0.5, rng.unit() - 0.5, rng.unit() - 0.5);
                point + jitter.normalize_or_zero() * ARC_JITTER
            })
            .collect()
    }

    /// How bright it is drawn this frame: the game's blend takes a random amount each
    /// frame, under half as it fades its last 7 ticks.
    fn brightness(&self, rng: &mut FxRng) -> f32 {
        if self.reach_left == 0 && self.fade_left < 7 {
            rng.between((0.0, 0.5))
        } else {
            rng.between((0.5, 1.0))
        }
    }
}

/// The arcs alive now, and the next one's number.
#[derive(Resource, Debug, Default)]
pub(crate) struct ShockArcList {
    arcs: Vec<ShockArc>,
    next: u64,
}

/// Lays three arcs from each hero whose shock struck this tick, as long as its hold (3
/// ticks in the air, 4 on the ground), and moves every arc on.
pub(crate) fn step_shock_arcs(
    heroes: Query<(&rac_hero::Hero, &rac_hero::HeroBody)>,
    mut list: ResMut<ShockArcList>,
    mut rng: ResMut<FxRng>,
) {
    list.arcs.retain_mut(ShockArc::step);
    for (hero, body) in &heroes {
        let shot = &body.0.hypershot;
        let (Some(_), Some(shock)) = (shot.shocked, shot.shock) else {
            continue;
        };
        for _ in 0..3 {
            let id = list.next;
            list.next += 1;
            let arc = ShockArc::new(hero.player, id, shock.at, shock.ticks, &mut rng);
            list.arcs.push(arc);
        }
    }
}

/// The arcs' strands drawn now: by arc and the strand's place.
#[derive(Resource, Debug, Default)]
pub(crate) struct ShockStrands(Slots<(u64, usize)>);

/// Draws each arc from its hero's gadget tip, as the rig placed it this frame, and the
/// glows where it has reached.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_shock_arcs(
    recipes: Res<FxRecipes>,
    images: Res<FxImages>,
    time: Res<Time>,
    list: Res<ShockArcList>,
    rigs: Query<&HeroRig>,
    heroes: Query<&rac_hero::Hero>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    tick: Res<SimTick>,
    mut strands: ResMut<ShockStrands>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut places: Query<&mut Transform>,
    shown: Query<&MeshMaterial3d<StandardMaterial>>,
    mut commands: Commands,
) {
    let Some(shock) = recipes.hypershot().and_then(|fx| fx.shock.as_ref()) else {
        return;
    };
    let eye = eye(&cameras);
    let ticks = time.elapsed_secs_wrapped() * 60.0;
    let mut drawn = Vec::new();
    for arc in &list.arcs {
        let start = rigs.iter().find_map(|rig| {
            let hero = heroes.get(rig.hero).ok()?;
            (hero.player == arc.player).then(|| rig.hypershot_tip())?
        });
        let Some(start) = start else {
            continue;
        };
        let mut rng = FxRng::for_tick(tick.0, arc.id);
        let points = arc.points(start, &mut rng);
        let brightness = arc.brightness(&mut rng);
        for (index, mesh, place) in
            lay_strands(&shock.strands, &points, false, eye, ticks, &mut rng)
        {
            let id = (arc.id, index);
            let strand = &shock.strands[index];
            put_mesh(
                &mut strands.0,
                id,
                mesh,
                place,
                &mut meshes,
                &mut places,
                |shown| {
                    let material = strand_material(&mut materials, &images, strand, 0.0);
                    commands
                        .spawn((
                            Name::new("Hypershot shock"),
                            shown,
                            MeshMaterial3d(material),
                        ))
                        .id()
                },
            );
            if let Some((entity, _)) = strands.0.get(&id)
                && let Ok(material) = shown.get(*entity)
                && let Some(mut material) = materials.get_mut(&material.0)
            {
                material.base_color.set_alpha(strand.colour[3] * brightness);
            }
            drawn.push(id);
        }
    }
    drop_undrawn(&mut strands.0, &drawn, &mut commands);
}

/// The glows where each arc has reached its platform, each tick of its fade
/// (`FUN_002fd7e8`).
pub(crate) fn emit_shock_ends(
    recipes: Res<FxRecipes>,
    list: Res<ShockArcList>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut rng: ResMut<FxRng>,
    mut making: Making,
) {
    let Some(shock) = recipes.hypershot().and_then(|fx| fx.shock.as_ref()) else {
        return;
    };
    let mut spawner = making.spawner();
    let eye = eye(&cameras);
    for arc in list.arcs.iter().filter(|arc| arc.reach_left == 0) {
        for glow in &shock.end {
            let swell = rng.unit();
            spawner.emit(&glow.at(swell), arc.end, None, eye, &mut rng);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    fn dome(rings: u32, mirrored: bool) -> TargetDome {
        TargetDome {
            texture: Tex::Effect(23),
            colour: [1.0; 4],
            rings,
            base: 2.5,
            length: 2.5,
            mirrored,
            scroll: 0.1,
            blend: Blend::Add,
        }
    }

    fn positions(mesh: &Mesh) -> Vec<Vec3> {
        match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(VertexAttributeValues::Float32x3(values)) => values
                .iter()
                .map(|&value| Vec3::from_array(value))
                .collect(),
            _ => panic!("no positions"),
        }
    }

    #[test]
    fn five_rings_make_a_half_dome_and_ten_a_whole_one() {
        let half = positions(&dome_mesh(&dome(5, false)));
        assert_eq!(half.len(), 6 * 11);
        // The pole 2.5 up; the last ring 1 out at the base.
        assert!(
            half[..11]
                .iter()
                .all(|p| (*p - Vec3::Z * 2.5).length() < 1e-5)
        );
        assert!(half[55..].iter().all(|p| p.z.abs() < 1e-5));
        assert!(
            half[55..]
                .iter()
                .all(|p| (p.truncate().length() - 1.0).abs() < 1e-5)
        );
        let whole = positions(&dome_mesh(&TargetDome {
            length: 1.0,
            ..dome(10, false)
        }));
        assert!(whole[110..].iter().all(|p| (*p + Vec3::Z).length() < 1e-5));
        // It fades from the pole to nothing at its last ring.
        let mesh = dome_mesh(&dome(5, false));
        let Some(VertexAttributeValues::Float32x4(colours)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("no colours");
        };
        assert_eq!(colours[0][0], 1.0);
        assert_eq!(colours[65][0], 0.0);
    }

    #[test]
    fn a_swing_targets_domes_stand_out_either_way_with_their_poles_at_its_middle() {
        let places = dome(5, true).places();
        assert_eq!(places.len(), 2);
        for place in places {
            // The pole is the mesh's (0, 0, length).
            let pole = place.transform_point(Vec3::Z * 2.5);
            assert!(pole.length() < 1e-5, "{pole}");
            assert!((place.translation.x.abs() - 2.5).abs() < 1e-5);
        }
        assert!((dome_scroll(0.1, 25.0) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn the_kits_recipe_gives_the_hypershot_its_sparks_glows_and_targets_domes() {
        let recipes = FxRecipes::default();
        let fx = recipes.hypershot().expect("the Hypershot's effects");
        assert_eq!(fx.hook.len(), 5);
        assert_eq!(fx.rope_from.len(), 3);
        assert_eq!(fx.tip.as_ref().map(|tip| tip.glows.len()), Some(3));
        assert!(fx.swing_target.as_ref().is_some_and(|dome| dome.mirrored));
        assert_eq!(fx.pull_target.as_ref().map(|dome| dome.rings), Some(10));
        // Its rope's texture moves toward the hook, the first of its points.
        let strands = recipes.rope(super::super::HYPERSHOT, 0);
        assert!(strands.iter().all(|strand| strand.scroll == -0.2));
        assert!(recipes.scrolled().contains(&Tex::Effect(23)));
        assert!(recipes.textures().contains(&Tex::Effect(49)));
    }

    #[test]
    fn an_arc_reaches_out_over_its_hold_then_fades_over_15_ticks() {
        let mut rng = FxRng::for_tick(0, 0);
        let mut arc = ShockArc::new(0, 0, Vec3::new(0.0, 0.0, -10.0), 4, &mut rng);
        let start = Vec3::ZERO;
        let points = arc.points(start, &mut rng);
        assert_eq!(points.len(), ARC_POINTS);
        // Not yet out: it starts and ends at the tip, give or take its jitter.
        assert!(points[ARC_POINTS - 1].length() <= ARC_JITTER + 1e-4);
        let mut lasted = 0;
        while arc.step() {
            lasted += 1;
        }
        assert_eq!(lasted, 4 + ARC_FADE_TICKS - 1);
        let points = arc.points(start, &mut rng);
        assert!(points[ARC_POINTS - 1].distance(arc.end) <= ARC_JITTER + 1e-4);
        assert!(points[0].length() <= ARC_JITTER + 1e-4);
    }

    #[test]
    fn the_tips_glow_pulses_between_its_two_looks() {
        let glow = PulseGlow {
            texture: Tex::Effect(49),
            size: (0.25, 0.5),
            colour: ([0.0, 1.0, 0.0, 0.25], [0.0, 1.0, 0.0, 0.5]),
            nearer: 0.125,
            blend: Blend::Add,
        };
        let Emit::Glow { size, colour, .. } = glow.at(0.5) else {
            panic!("not a glow");
        };
        assert!((size - 0.375).abs() < 1e-6);
        assert!((colour[3] - 0.375).abs() < 1e-6);
    }
}
