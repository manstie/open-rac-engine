//! The greybox test level (PLAN.md P1.4), as plain data.
//!
//! Each piece says what it is for, so the hero's collision and abilities (P1.5) can be
//! built from the same list that draws it. Sizes come from the movement figures in
//! `docs/research/hero-controller.md`: a standing jump covers about 5 u and rises 1.4–2.7
//! u, and a long jump from a full run covers about 11 u.
//!
//! Bevy's axes: y is up, and the player starts at the origin looking down −z.

use std::f32::consts::{PI, TAU};

use bevy::{math::ops, prelude::*};
use rac_combat::CrateKind;
use rac_hero::{GrindRail, Material, RailGap, SwingTarget, SwingTargetKind, Water};

use crate::enemy::def::EnemyKind;

/// What a piece is for.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Surface {
    /// Walkable: the floor, slopes, steps and platform tops.
    Ground,
    /// Blocks for ledge grabs: their top edges can be hung from.
    Ledge,
    /// Tall walls facing each other, for wall jumps.
    WallJump,
    /// A platform that moves along a path.
    Moving,
    /// A rail to grind along.
    GrindRail,
    /// A cable to hang from and slide down.
    ZipLine,
    /// A point to swing from with the Hypershot (UYA's swingshot).
    SwingTarget,
    /// A point the Hypershot pulls the hero to.
    PullTarget,
    /// A Dynamo platform (`crate::dynamo`): nothing to stand on until the Hypershot's
    /// shock powers it.
    Dynamo,
    /// Hurts the hero who stands on it.
    Hazard,
    /// A magnetic floor: with the Gravity Boots the hero walks on it whichever way it
    /// faces.
    Magnetic,
    /// A box that makes its centre the hero's new spawn point when he enters it.
    Checkpoint,
    /// Water to swim in, its top the surface.
    Water,
    /// A vendor's pedestal, solid, with the vendor (`rac_combat::Vendor`) at the middle of
    /// its base and its screen above.
    Vendor,
}

impl Surface {
    /// What the hero's collision makes of it.
    pub fn material(self) -> Material {
        match self {
            Surface::WallJump => Material::WallJump,
            Surface::Hazard => Material::Hazard,
            Surface::Magnetic => Material::Magnetic,
            _ => Material::Solid,
        }
    }

    /// Whether the hero collides with it. Rails, zip lines and swing targets wait for
    /// their moves, and checkpoints and water are only volumes.
    pub fn is_solid(self) -> bool {
        !matches!(
            self,
            Surface::GrindRail
                | Surface::ZipLine
                | Surface::SwingTarget
                | Surface::PullTarget
                | Surface::Checkpoint
                | Surface::Water
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// An axis-aligned box before the piece's rotation.
    Box {
        half_extents: Vec3,
    },
    /// A thin tube through `points`, in world space. A grind rail may lead up to a gap,
    /// to jump across (its target given at the top of the rail across).
    Rail {
        points: Vec<Vec3>,
        radius: f32,
        gap: Option<RailGap>,
    },
    Sphere {
        radius: f32,
    },
}

/// Moves a piece back and forth between two points, easing at each end, and may turn it
/// round. Where it is depends only on the tick, so every peer agrees on it.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Mover {
    pub from: Vec3,
    pub to: Vec3,
    /// Ticks for a full trip there and back.
    pub period_ticks: u32,
    /// Ticks for a whole turn about +y, anticlockwise seen from above, if it turns.
    pub turn_ticks: Option<u32>,
}

impl Mover {
    /// Its turn from where it was placed, at `tick`.
    pub fn turn_at(&self, tick: u64) -> Quat {
        match self.turn_ticks {
            Some(ticks) => {
                let ticks = u64::from(ticks.max(1));
                Quat::from_rotation_y(TAU * (tick % ticks) as f32 / ticks as f32)
            }
            None => Quat::IDENTITY,
        }
    }

    pub fn position_at(&self, tick: u64) -> Vec3 {
        let period = u64::from(self.period_ticks.max(2));
        let phase = (tick % period) as f32 / period as f32;
        // 0 → 1 → 0 over the period, smoothed so the platform eases in and out.
        let s = 1.0 - (2.0 * phase - 1.0).abs();
        let eased = s * s * (3.0 - 2.0 * s);
        self.from.lerp(self.to, eased)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub name: String,
    pub surface: Surface,
    pub shape: Shape,
    pub translation: Vec3,
    pub rotation: Quat,
    pub mover: Option<Mover>,
}

impl Piece {
    /// What the hero rides along, for a grind rail (its top, from start to end) or a zip
    /// line (its cable).
    pub fn rail(&self) -> Option<GrindRail> {
        match (self.surface, &self.shape) {
            (
                Surface::GrindRail,
                Shape::Rail {
                    points,
                    radius,
                    gap,
                },
            ) => {
                let rail = GrindRail::new(
                    points
                        .iter()
                        .map(|&point| point + Vec3::Y * *radius)
                        .collect(),
                );
                Some(match *gap {
                    Some(gap) => rail.with_gap(gap),
                    None => rail,
                })
            }
            (Surface::ZipLine, Shape::Rail { points, .. }) => {
                Some(GrindRail::zip_line(points.clone()))
            }
            _ => None,
        }
    }

    /// What the Hypershot hooks, for its targets: the sphere's middle, set by its
    /// `Transform` when spawned.
    pub fn swing_target(&self) -> Option<SwingTarget> {
        let kind = match self.surface {
            Surface::SwingTarget => SwingTargetKind::Swing,
            Surface::PullTarget => SwingTargetKind::Pull,
            _ => return None,
        };
        Some(SwingTarget::new(self.translation, kind))
    }

    /// What the hero swims in, for water: the whole box.
    pub fn water(&self) -> Option<Water> {
        match (self.surface, &self.shape) {
            (Surface::Water, &Shape::Box { half_extents }) => Some(Water { half_extents }),
            _ => None,
        }
    }

    fn new(name: impl Into<String>, surface: Surface, shape: Shape, translation: Vec3) -> Self {
        Self {
            name: name.into(),
            surface,
            shape,
            translation,
            rotation: Quat::IDENTITY,
            mover: None,
        }
    }

    /// A box resting on the floor, its footprint centred at (x, z).
    fn block(name: impl Into<String>, surface: Surface, x: f32, z: f32, size: Vec3) -> Self {
        Self::new(
            name,
            surface,
            Shape::Box {
                half_extents: size / 2.0,
            },
            Vec3::new(x, size.y / 2.0, z),
        )
    }

    /// The world-space height of the top of a box piece.
    pub fn top(&self) -> Option<f32> {
        match self.shape {
            Shape::Box { half_extents } if self.rotation == Quat::IDENTITY => {
                Some(self.translation.y + half_extents.y)
            }
            _ => None,
        }
    }
}

/// A half pipe of magnetic pieces from the floor at (x, 0, z), curving up along −z to a
/// wall and over to a ceiling 12 u up that runs back along +z.
fn magnetic_pipe(pieces: &mut Vec<Piece>, x: f32, z: f32) {
    const RADIUS: f32 = 6.0;
    const STEP_DEGREES: f32 = 7.5;
    const THICKNESS: f32 = 0.5;
    const WIDTH: f32 = 6.0;
    let centre = Vec3::new(x, RADIUS, z);
    let half_length = RADIUS * (STEP_DEGREES.to_radians() / 2.0).sin() + 0.1;
    for piece in 0..(180.0 / STEP_DEGREES) as usize {
        let angle = ((piece as f32 + 0.5) * STEP_DEGREES).to_radians();
        // Its inside face looks at the curve's centre; tilting about +x turns +y to it.
        let normal = Vec3::new(0.0, angle.cos(), angle.sin());
        pieces.push(Piece {
            rotation: Quat::from_rotation_x(angle),
            ..Piece::new(
                format!("magnetic pipe {}", piece + 1),
                Surface::Magnetic,
                Shape::Box {
                    half_extents: Vec3::new(WIDTH / 2.0, THICKNESS / 2.0, half_length),
                },
                centre - normal * (RADIUS + THICKNESS / 2.0),
            )
        });
    }
    pieces.push(Piece::new(
        "magnetic ceiling",
        Surface::Magnetic,
        Shape::Box {
            half_extents: Vec3::new(WIDTH / 2.0, THICKNESS / 2.0, 8.0),
        },
        Vec3::new(x, 2.0 * RADIUS + THICKNESS / 2.0, z + 8.0),
    ));
}

/// A ramp rising `rise` along −z from its foot at (x, 0, z), with a landing block at the
/// top so it leads somewhere.
fn ramp(pieces: &mut Vec<Piece>, x: f32, z: f32, degrees: f32, rise: f32, width: f32) {
    const THICKNESS: f32 = 0.4;
    let angle = degrees.to_radians();
    let run = rise / angle.tan();
    let length = rise / angle.sin();
    // Tilting about +x by a positive angle raises the −z end.
    let rotation = Quat::from_rotation_x(angle);
    let surface_centre = Vec3::new(x, rise / 2.0, z - run / 2.0);
    let centre = surface_centre - rotation * Vec3::Y * (THICKNESS / 2.0);
    pieces.push(Piece {
        rotation,
        ..Piece::new(
            format!("{degrees}° ramp"),
            Surface::Ground,
            Shape::Box {
                half_extents: Vec3::new(width / 2.0, THICKNESS / 2.0, length / 2.0),
            },
            centre,
        )
    });
    pieces.push(Piece::block(
        format!("{degrees}° ramp landing"),
        Surface::Ground,
        x,
        z - run - 2.0,
        Vec3::new(width, rise, 4.0),
    ));
}

/// `count` steps of `rise` × `depth` climbing along −z from (x, z).
fn stairs(pieces: &mut Vec<Piece>, name: &str, x: f32, z: f32, count: u32, rise: f32, depth: f32) {
    for step in 1..=count {
        let height = rise * step as f32;
        pieces.push(Piece::block(
            format!("{name} {step}"),
            Surface::Ground,
            x,
            z - depth * (step as f32 - 0.5),
            Vec3::new(3.0, height, depth),
        ));
    }
}

/// The widths of the gaps on the jump course, from the start, in units. 4 u needs a jump,
/// 7 u a double jump or flip, and 10 u a long jump.
pub const GAP_WIDTHS: [f32; 3] = [4.0, 7.0, 10.0];

/// The middle of the rail circuit, at its rails' height, so their tops are 1 u up: low
/// enough for the games' rail search, which wants ground within 1 u under a rail.
const CIRCUIT_CENTRE: Vec3 = Vec3::new(62.0, 0.92, -40.0);
/// The outer lane's distance from the circuit's middle across its straights, and the gap
/// to the inner lane. A switch jump looks 2–4.25 u to the side, and takes a rail within
/// 0.9 u of that (`hero-controller.md`, "Grinding").
const CIRCUIT_RADIUS: f32 = 13.0;
const CIRCUIT_LANE_GAP: f32 = 3.0;
/// The length of the circuit's straights, and how many segments make each bend.
const CIRCUIT_STRAIGHT: f32 = 40.0;
const CIRCUIT_BEND_SEGMENTS: usize = 16;

/// One lane of the rail circuit: an oval of two straights along z joined by half circles
/// of `radius`, running −z down its west straight, closed on itself. It starts and ends
/// at the middle of its south bend, away from the straights where the lanes are switched.
/// The hero rides on over the seam by DL's rule (`grind.chain`); UYA's own hero would
/// drop off the rail's end there and get back on 8 ticks later.
fn circuit_lane(radius: f32) -> Vec<Vec3> {
    let (centre, half) = (CIRCUIT_CENTRE, CIRCUIT_STRAIGHT / 2.0);
    // Each bend from φ = 0 to π, its far point at π/2: the south one from the west
    // straight's end to the east's start, the north one from the east's end to the west's
    // start.
    let south = |phi: f32| {
        Vec3::new(
            centre.x - radius * ops::cos(phi),
            centre.y,
            centre.z - half - radius * ops::sin(phi),
        )
    };
    let north = |phi: f32| {
        Vec3::new(
            centre.x + radius * ops::cos(phi),
            centre.y,
            centre.z + half + radius * ops::sin(phi),
        )
    };
    let phi = |i: usize| PI * i as f32 / CIRCUIT_BEND_SEGMENTS as f32;
    let middle = CIRCUIT_BEND_SEGMENTS / 2;
    let mut points: Vec<Vec3> = (middle..=CIRCUIT_BEND_SEGMENTS)
        .map(|i| south(phi(i)))
        .collect();
    points.extend((0..=CIRCUIT_BEND_SEGMENTS).map(|i| north(phi(i))));
    points.extend((0..=middle).map(|i| south(phi(i))));
    points
}

/// Points spread evenly along a polyline, about `spacing` apart and the first half that
/// from its start, so a loop's seam stays clear.
fn evenly_along(points: &[Vec3], spacing: f32) -> Vec<Vec3> {
    let lengths: Vec<f32> = points
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .collect();
    let total: f32 = lengths.iter().sum();
    let count = (total / spacing).round().max(1.0) as usize;
    let mut at = Vec::with_capacity(count);
    let (mut segment, mut before) = (0, 0.0);
    for i in 0..count {
        let distance = total * (i as f32 + 0.5) / count as f32;
        while segment + 1 < lengths.len() && before + lengths[segment] < distance {
            before += lengths[segment];
            segment += 1;
        }
        let t = (distance - before) / lengths[segment].max(f32::EPSILON);
        at.push(points[segment].lerp(points[segment + 1], t.min(1.0)));
    }
    at
}

/// Every piece of the greybox level.
pub fn greybox_level() -> Vec<Piece> {
    let mut pieces = Vec::new();

    pieces.push(Piece::new(
        "floor",
        Surface::Ground,
        Shape::Box {
            half_extents: Vec3::new(80.0, 0.5, 80.0),
        },
        Vec3::new(0.0, -0.5, -40.0),
    ));
    // Its own piece: on one floor this long, a hero standing in some spots flips between two
    // heights a rounding apart every tick, and state sync would send him each time.
    pieces.push(Piece::new(
        "south floor",
        Surface::Ground,
        Shape::Box {
            half_extents: Vec3::new(80.0, 0.5, 20.0),
        },
        Vec3::new(0.0, -0.5, -140.0),
    ));

    // Low enough to fire over and high enough to duck behind: a trooper's cover.
    pieces.push(Piece::block(
        "trooper wall",
        Surface::Ground,
        -62.0,
        -89.75,
        Vec3::new(5.0, 1.0, 0.5),
    ));

    // Slopes, from easy to too steep to walk up.
    for (i, degrees) in [15.0, 30.0, 45.0, 60.0].into_iter().enumerate() {
        ramp(
            &mut pieces,
            -34.0 + 6.0 * i as f32,
            -10.0,
            degrees,
            3.0,
            4.0,
        );
    }

    // Steps: low ones to walk up, and high ones that need a step-up limit or a jump.
    stairs(&mut pieces, "low step", 12.0, -10.0, 8, 0.25, 0.6);
    stairs(&mut pieces, "high step", 18.0, -10.0, 4, 0.5, 0.8);

    // Blocks to grab the ledges of, below, at and above jump height.
    for (i, height) in [2.0, 3.0, 4.0].into_iter().enumerate() {
        pieces.push(Piece::block(
            format!("{height} u ledge"),
            Surface::Ledge,
            -30.0 + 6.0 * i as f32,
            -36.0,
            Vec3::new(4.0, height, 4.0),
        ));
    }

    // A wall-jump shaft: two wall-jump surfaces 3 u apart. The right one is the high
    // platform's edge, and the left one stands taller, so the last jump off it carries
    // the hero over onto the platform.
    pieces.push(Piece::block(
        "wall-jump wall left",
        Surface::WallJump,
        20.0,
        -36.0,
        Vec3::new(1.5, 15.0, 6.0),
    ));
    pieces.push(Piece::block(
        "wall-jump wall right",
        Surface::WallJump,
        24.5,
        -36.0,
        Vec3::new(1.5, 12.0, 6.0),
    ));
    pieces.push(Piece::block(
        "high platform",
        Surface::Ground,
        28.25,
        -36.0,
        Vec3::new(6.0, 12.0, 6.0),
    ));
    pieces.push(Piece::new(
        "high platform checkpoint",
        Surface::Checkpoint,
        Shape::Box {
            half_extents: Vec3::new(2.5, 2.0, 2.5),
        },
        Vec3::new(28.5, 12.0, -36.0),
    ));
    // A zip line from the high platform, falling 11.2 u over 50 u along −z: jump under its
    // start to catch it (UYA's state 118, `hero-controller.md`, "Zip lines").
    let zip_start = Vec3::new(28.25, 14.2, -34.0);
    let zip_end = Vec3::new(28.25, 3.0, -84.0);
    pieces.push(Piece::new(
        "zip line",
        Surface::ZipLine,
        Shape::Rail {
            points: vec![zip_start, zip_end],
            radius: 0.05,
            gap: None,
        },
        (zip_start + zip_end) / 2.0,
    ));
    // A lift to the high platform for the way back up.
    pieces.push(Piece {
        mover: Some(Mover {
            from: Vec3::new(33.0, 0.25, -36.0),
            to: Vec3::new(33.0, 12.25, -36.0),
            period_ticks: 8 * 60,
            turn_ticks: None,
        }),
        ..Piece::new(
            "lift",
            Surface::Moving,
            Shape::Box {
                half_extents: Vec3::new(1.5, 0.25, 1.5),
            },
            Vec3::new(33.0, 0.25, -36.0),
        )
    });

    // A vendor beside the melee yard (P1.10): its prompt shows a hero who faces it close
    // by, and quick select opens its menu, where bolts buy guns and rounds. A pedestal 1 u
    // tall, as UYA's is: a hero over 1 u up stands on it ("The vendor moby").
    pieces.push(Piece::new(
        "vendor",
        Surface::Vendor,
        Shape::Box {
            half_extents: Vec3::new(0.7, 0.5, 0.7),
        },
        Vec3::new(-9.0, 0.5, 3.0),
    ));

    // A pad that hurts, to try getting hit.
    pieces.push(Piece::new(
        "hazard pad",
        Surface::Hazard,
        Shape::Box {
            half_extents: Vec3::new(2.0, 0.05, 2.0),
        },
        Vec3::new(6.0, 0.05, -24.0),
    ));

    // The jump course: 2 u platforms separated by wider and wider gaps.
    let mut z = -50.0;
    pieces.push(Piece::block(
        "course start",
        Surface::Ground,
        0.0,
        z - 3.0,
        Vec3::new(4.0, 2.0, 6.0),
    ));
    z -= 6.0;
    for (i, gap) in GAP_WIDTHS.into_iter().enumerate() {
        z -= gap;
        pieces.push(Piece::block(
            format!("course platform {}", i + 1),
            Surface::Ground,
            0.0,
            z - 3.0,
            Vec3::new(4.0, 2.0, 6.0),
        ));
        z -= 6.0;
    }
    pieces.push(Piece::new(
        "course checkpoint",
        Surface::Checkpoint,
        Shape::Box {
            half_extents: Vec3::new(2.0, 2.0, 3.0),
        },
        Vec3::new(0.0, 2.0, z + 3.0),
    ));

    // A shuttle across a gap too wide to jump, between two 3 u towers.
    for (end, z) in [("near", -52.0), ("far", -76.0)] {
        pieces.push(Piece::block(
            format!("shuttle tower {end}"),
            Surface::Ground,
            -24.0,
            z,
            Vec3::new(5.0, 3.0, 5.0),
        ));
    }
    pieces.push(Piece {
        mover: Some(Mover {
            from: Vec3::new(-24.0, 2.75, -56.5),
            to: Vec3::new(-24.0, 2.75, -71.5),
            period_ticks: 10 * 60,
            turn_ticks: None,
        }),
        ..Piece::new(
            "shuttle",
            Surface::Moving,
            Shape::Box {
                half_extents: Vec3::new(2.0, 0.25, 2.0),
            },
            Vec3::new(-24.0, 2.75, -56.5),
        )
    });
    // A turntable, turning once every 12 s: standing on it turns the hero round with it.
    let table = Vec3::new(-12.0, 0.25, -64.0);
    pieces.push(Piece {
        mover: Some(Mover {
            from: table,
            to: table,
            period_ticks: 2,
            turn_ticks: Some(12 * 60),
        }),
        ..Piece::new(
            "turntable",
            Surface::Moving,
            Shape::Box {
                half_extents: Vec3::new(4.0, 0.25, 4.0),
            },
            table,
        )
    });

    // A grind rail on posts, climbing from 1.2 u to 4 u.
    let rail_start = Vec3::new(36.0, 1.2, -4.0);
    let rail_end = Vec3::new(36.0, 4.0, -44.0);
    pieces.push(Piece::new(
        "grind rail",
        Surface::GrindRail,
        Shape::Rail {
            points: vec![rail_start, rail_end],
            radius: 0.08,
            gap: None,
        },
        (rail_start + rail_end) / 2.0,
    ));
    for i in 0..=4 {
        let at = rail_start.lerp(rail_end, i as f32 / 4.0);
        pieces.push(Piece::block(
            format!("rail post {i}"),
            Surface::Ground,
            at.x,
            at.z,
            Vec3::new(0.2, at.y - 0.1, 0.2),
        ));
    }

    // A rail circuit east of the grind rail: two lanes side by side round an oval, to
    // switch between with a grind jump and the stick to the side (state 41).
    for (lane, radius) in [
        ("outer", CIRCUIT_RADIUS),
        ("inner", CIRCUIT_RADIUS - CIRCUIT_LANE_GAP),
    ] {
        let points = circuit_lane(radius);
        let posts = evenly_along(&points, 8.0);
        pieces.push(Piece::new(
            format!("rail circuit {lane} lane"),
            Surface::GrindRail,
            Shape::Rail {
                points,
                radius: 0.08,
                gap: None,
            },
            CIRCUIT_CENTRE,
        ));
        for (i, at) in posts.into_iter().enumerate() {
            pieces.push(Piece::block(
                format!("rail circuit {lane} post {i}"),
                Surface::Ground,
                at.x,
                at.z,
                Vec3::new(0.2, at.y - 0.1, 0.2),
            ));
        }
    }

    // A broken rail south of the grind rail: a 6 u gap partway, too far for a grind jump
    // from just anywhere. A jump pressed in the 6 u before the take-off, 0.5 u short of
    // the break, waits for it and is aimed at the rail across (`RailGap`).
    let rail_radius = 0.08;
    let broken = [
        (Vec3::new(42.0, 1.2, -50.0), Vec3::new(42.0, 1.2, -76.0)),
        (Vec3::new(42.0, 1.2, -82.0), Vec3::new(42.0, 1.2, -110.0)),
    ];
    for (i, (start, end)) in broken.into_iter().enumerate() {
        let gap = (i == 0).then(|| RailGap {
            target: broken[1].0 + Vec3::new(0.0, rail_radius, -1.0),
            take_off: 0.5,
            window: 6.0,
            gravity: None,
        });
        pieces.push(Piece::new(
            format!("broken rail {i}"),
            Surface::GrindRail,
            Shape::Rail {
                points: vec![start, end],
                radius: rail_radius,
                gap,
            },
            (start + end) / 2.0,
        ));
        for (j, at) in evenly_along(&[start, end], 8.0).into_iter().enumerate() {
            pieces.push(Piece::block(
                format!("broken rail {i} post {j}"),
                Surface::Ground,
                at.x,
                at.z,
                Vec3::new(0.2, at.y - 0.1, 0.2),
            ));
        }
    }

    // A raised pool to swim in: water 3.5 u deep inside walls 4 u high, with steps up to
    // the near wall's top. A water jump clears the walls.
    let pool = Vec3::new(-50.0, 0.0, -30.0);
    let (inside, wall) = (12.0, 1.0);
    let span = inside + 2.0 * wall;
    for (side, x, z, size) in [
        (
            "near",
            0.0,
            (inside + wall) / 2.0,
            Vec3::new(span, 4.0, wall),
        ),
        (
            "far",
            0.0,
            -(inside + wall) / 2.0,
            Vec3::new(span, 4.0, wall),
        ),
        (
            "left",
            -(inside + wall) / 2.0,
            0.0,
            Vec3::new(wall, 4.0, inside),
        ),
        (
            "right",
            (inside + wall) / 2.0,
            0.0,
            Vec3::new(wall, 4.0, inside),
        ),
    ] {
        pieces.push(Piece::block(
            format!("pool wall {side}"),
            Surface::Ground,
            pool.x + x,
            pool.z + z,
            size,
        ));
    }
    stairs(
        &mut pieces,
        "pool step",
        pool.x,
        pool.z + span / 2.0 + 4.8,
        16,
        0.25,
        0.3,
    );
    pieces.push(Piece::new(
        "pool water",
        Surface::Water,
        Shape::Box {
            half_extents: Vec3::new(inside / 2.0, 1.75, inside / 2.0),
        },
        Vec3::new(pool.x, 1.75, pool.z),
    ));

    // A Hypershot target high over a gap between two 4 u platforms: jump off the near one
    // and it comes out by itself; hold fire to swing, let go to fly on.
    for (end, z) in [("near", -84.0), ("far", -104.0)] {
        pieces.push(Piece::block(
            format!("swing platform {end}"),
            Surface::Ground,
            14.0,
            z,
            Vec3::new(6.0, 4.0, 6.0),
        ));
    }
    pieces.push(Piece::new(
        "swing target",
        Surface::SwingTarget,
        Shape::Sphere { radius: 0.5 },
        Vec3::new(14.0, 12.0, -94.0),
    ));
    // Past the far platform, a ledge too high to jump to, with a pull target over its
    // near half: walk off the far platform and the Hypershot comes out; fire, hold, and it
    // pulls him up to land on the ledge.
    pieces.push(Piece::block(
        "pull ledge",
        Surface::Ground,
        14.0,
        -116.0,
        Vec3::new(6.0, 8.0, 10.0),
    ));
    pieces.push(Piece::new(
        "pull target",
        Surface::PullTarget,
        Shape::Sphere { radius: 0.5 },
        Vec3::new(14.0, 14.0, -113.0),
    ));
    // Past the pull ledge, a shelf 6 u higher than it, too high to jump to, and two Dynamo
    // platforms over the gap between, folded away: fire the Hypershot at one (it comes out
    // for the press) and it unfolds as a step for 4 s, then the other.
    pieces.push(Piece::block(
        "dynamo shelf",
        Surface::Ground,
        14.0,
        -138.0,
        Vec3::new(6.0, 14.0, 6.0),
    ));
    for (step, (y, z)) in [(9.75, -124.5), (11.75, -129.5)].into_iter().enumerate() {
        pieces.push(Piece::new(
            format!("dynamo platform {}", step + 1),
            Surface::Dynamo,
            Shape::Box {
                half_extents: Vec3::new(1.5, 0.25, 1.5),
            },
            Vec3::new(14.0, y, z),
        ));
    }

    // A magnetic half pipe in the far south-west: with the Gravity Boots, walk on along
    // −z and the curve takes the hero up onto its wall and over onto the ceiling, which
    // runs back over the way in.
    magnetic_pipe(&mut pieces, -60.0, -70.0);

    // The enemy arena beside the melee yard (`enemy_spawns`): cover low enough to jump
    // onto and to shoot over standing on it, which hides a crouching or far hero from the
    // shooters, and a pillar to break the chargers' line.
    for (name, x, z, size) in [
        ("arena cover west", 24.0, 18.0, Vec3::new(3.0, 1.2, 0.8)),
        ("arena cover east", 36.0, 18.0, Vec3::new(3.0, 1.2, 0.8)),
        ("arena cover north", 30.0, 26.0, Vec3::new(0.8, 1.2, 3.0)),
        ("arena pillar", 22.0, 30.0, Vec3::new(1.5, 2.5, 1.5)),
    ] {
        pieces.push(Piece::block(name, Surface::Ground, x, z, size));
    }

    pieces
}

/// Something in the melee yard to hit.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetKind {
    /// Solid, and broken by one hit into what it holds (`rac_combat::Crate`).
    Crate(CrateKind),
    /// Pushed about by hits, and back to full health when knocked out.
    Dummy,
}

/// A target for the hero's wrench (P1.8), standing on the floor at `position`.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub name: String,
    pub kind: TargetKind,
    pub position: Vec3,
}

/// The crate's half size, and the dummy's radius and height.
pub const CRATE_HALF: f32 = 0.45;
pub const DUMMY_RADIUS: f32 = 0.35;
pub const DUMMY_HEIGHT: f32 = 1.6;

/// The melee yard behind the start: a row of bolt crates with two ammo crates, a nanotech
/// crate and a doubler beside it, two explosive crates past it, and a few training
/// dummies, spaced for combos, throws and jump attacks; and crates by the arena, to fill
/// up between fights.
pub fn melee_targets() -> Vec<Target> {
    let mut targets = Vec::new();
    let crate_at = |name: String, kind, x: f32, z: f32| Target {
        name,
        kind: TargetKind::Crate(kind),
        position: Vec3::new(x, 0.0, z),
    };
    for i in 0..5 {
        targets.push(crate_at(
            format!("bolt crate {i}"),
            CrateKind::Bolts,
            -4.0 + 2.0 * i as f32,
            8.0,
        ));
    }
    for (i, z) in [8.0, 10.0].into_iter().enumerate() {
        targets.push(crate_at(
            format!("ammo crate {i}"),
            CrateKind::Ammo,
            -8.0,
            z,
        ));
    }
    // West of the arena, in the first charger's sight.
    for (i, z) in [12.0, 14.0].into_iter().enumerate() {
        targets.push(crate_at(
            format!("arena ammo crate {i}"),
            CrateKind::Ammo,
            15.0,
            z,
        ));
    }
    targets.push(crate_at(
        "arena bolt crate".into(),
        CrateKind::Bolts,
        15.0,
        16.0,
    ));
    // Past the yard's ammo crates, a nanotech crate and a doubler; east of its bolt crates,
    // two explosive crates close enough for one's blast to set off the other, and two
    // more by the arena's crates.
    targets.push(crate_at(
        "nanotech crate".into(),
        CrateKind::Nanotech,
        -8.0,
        12.0,
    ));
    targets.push(crate_at(
        "doubler crate".into(),
        CrateKind::Doubler,
        -8.0,
        14.0,
    ));
    for (i, (x, z)) in [(7.0, 8.0), (8.3, 8.8), (16.0, 20.0), (17.2, 20.8)]
        .into_iter()
        .enumerate()
    {
        targets.push(crate_at(
            format!("explosive crate {i}"),
            CrateKind::Explosive,
            x,
            z,
        ));
    }
    for (i, x) in [-3.0, 0.0, 3.0].into_iter().enumerate() {
        targets.push(Target {
            name: format!("dummy {i}"),
            kind: TargetKind::Dummy,
            position: Vec3::new(x, 0.0, 14.0),
        });
    }
    // Far off, for the throw.
    targets.push(Target {
        name: "far dummy".into(),
        kind: TargetKind::Dummy,
        position: Vec3::new(0.0, 0.0, 22.0),
    });
    targets
}

/// An enemy of the arena (P1.11): where it stands and faces, and the points it walks
/// between.
#[derive(Debug, Clone, PartialEq)]
pub struct EnemySpawn {
    pub name: String,
    pub kind: EnemyKind,
    pub position: Vec3,
    pub yaw: f32,
    pub patrol: Vec<Vec3>,
    /// The group it belongs to, waiting for a dropship or a boss to bring it in; a dropship's
    /// is the group it brings, a boss's its first wave (the next number is its second).
    pub group: Option<u8>,
    /// Its squad: the group one of which comes in for it when it dies (a drone's).
    pub calls: Option<u8>,
}

/// The arena, from x 18 to 42 and z 10 to 34, right of the melee yard: three chargers and
/// two shooters, with three of UYA's grunts, two of its gunners and two of its beamers in
/// the open east of it, two of its flyers, a gunboat and a picket in the open north-west
/// of the start, a dropship with its group west of the pool, and a flock of pods and a
/// fighter circling high over the start: all far enough from the start that none notices
/// the hero there.
pub fn enemy_spawns() -> Vec<EnemySpawn> {
    let at = |x: f32, z: f32| Vec3::new(x, 0.0, z);
    let aloft = |x: f32, z: f32| Vec3::new(x, 5.0, z);
    let spawn = |name: &str, kind, position: Vec3, yaw: f32, patrol: Vec<Vec3>| EnemySpawn {
        name: name.into(),
        kind,
        position,
        yaw: yaw.to_radians(),
        patrol,
        group: None,
        calls: None,
    };
    vec![
        spawn(
            "charger 1",
            EnemyKind::Charger,
            at(26.0, 14.0),
            90.0,
            vec![at(22.0, 14.0), at(34.0, 14.0)],
        ),
        spawn(
            "charger 2",
            EnemyKind::Charger,
            at(34.0, 24.0),
            180.0,
            vec![at(34.0, 30.0), at(40.0, 30.0), at(34.0, 24.0)],
        ),
        spawn(
            "charger 3",
            EnemyKind::Charger,
            at(20.0, 22.0),
            90.0,
            vec![at(20.0, 26.0), at(20.0, 20.0)],
        ),
        spawn(
            "shooter 1",
            EnemyKind::Shooter,
            at(30.0, 32.0),
            0.0,
            vec![at(26.0, 32.0), at(36.0, 32.0)],
        ),
        spawn(
            "shooter 2",
            EnemyKind::Shooter,
            at(40.0, 12.0),
            90.0,
            vec![at(40.0, 20.0), at(40.0, 12.0)],
        ),
        // In the open east of the arena, where their wander keeps clear of its cover and of
        // the floor's edge at z 40.
        uya("grunt 1", EnemyKind::Grunt, at(48.0, 18.0), 90.0, 6.0),
        uya("grunt 2", EnemyKind::Grunt, at(54.0, 24.0), 90.0, 6.0),
        uya("grunt 3", EnemyKind::Grunt, at(48.0, 30.0), 90.0, 6.0),
        // Behind them, two of the gunners that fire at close range.
        uya("gunner 1", EnemyKind::Gunner, at(60.0, 16.0), 90.0, 6.0),
        uya("gunner 2", EnemyKind::Gunner, at(60.0, 30.0), 90.0, 6.0),
        // Behind those, two of the big beamers, wandering up to 9 u.
        uya("beamer 1", EnemyKind::Beamer, at(70.0, 14.0), 90.0, 9.0),
        uya("beamer 2", EnemyKind::Beamer, at(70.0, 28.0), 90.0, 9.0),
        // In the open north-west of the start, two flyers 5 u up, wandering up to 11 u.
        uya("flyer 1", EnemyKind::Flyer, aloft(-50.0, 20.0), 90.0, 11.0),
        uya("flyer 2", EnemyKind::Flyer, aloft(-62.0, 28.0), 90.0, 11.0),
        // East of them, a gunboat on a route of 16 u along the arena's north edge, facing
        // across it toward the start (its route's way reversed, as Veldin's is).
        spawn(
            "gunboat",
            EnemyKind::Gunboat,
            aloft(-22.0, 36.0),
            0.0,
            vec![aloft(-14.0, 36.0), aloft(-30.0, 36.0)],
        ),
        // West of its route, a picket keeping its place and firing the way it faces.
        spawn(
            "picket",
            EnemyKind::Picket,
            aloft(-42.0, 36.0),
            0.0,
            Vec::new(),
        ),
        // Inside the rail circuit's oval, two of Florana's throwers, sitting until they see
        // prey, then wandering up to 4 u: their blades reach a hero grinding round them.
        uya("thrower 1", EnemyKind::Thrower, at(62.0, -34.0), 90.0, 4.0),
        uya("thrower 2", EnemyKind::Thrower, at(62.0, -46.0), 90.0, 4.0),
        // South of the oval, three of Florana's stingers, bobbing 0.5 u over the floor
        // round their homes, up to 3 u.
        uya("stinger 1", EnemyKind::Stinger, at(56.0, -86.0), 90.0, 3.0),
        uya("stinger 2", EnemyKind::Stinger, at(62.0, -90.0), 90.0, 3.0),
        uya("stinger 3", EnemyKind::Stinger, at(68.0, -86.0), 90.0, 3.0),
        // West of them, two of Florana's plants, buried until they see prey within 16 u,
        // then rooted where they rose.
        uya("plant 1", EnemyKind::Plant, at(36.0, -84.0), 90.0, 0.5),
        uya("plant 2", EnemyKind::Plant, at(26.0, -92.0), 90.0, 0.5),
        // In the open south-west, a nest of the sewers' crawlers: a large one, two middling
        // and three small, idle until they see prey, wandering up to 8 u after.
        uya(
            "crawler big",
            EnemyKind::CrawlerBig,
            at(-40.0, -62.0),
            0.0,
            8.0,
        ),
        uya(
            "crawler mid 1",
            EnemyKind::CrawlerMid,
            at(-46.0, -66.0),
            0.0,
            8.0,
        ),
        uya(
            "crawler mid 2",
            EnemyKind::CrawlerMid,
            at(-34.0, -66.0),
            0.0,
            8.0,
        ),
        uya(
            "crawler small 1",
            EnemyKind::CrawlerSmall,
            at(-40.0, -70.0),
            0.0,
            8.0,
        ),
        uya(
            "crawler small 2",
            EnemyKind::CrawlerSmall,
            at(-45.0, -57.0),
            0.0,
            8.0,
        ),
        uya(
            "crawler small 3",
            EnemyKind::CrawlerSmall,
            at(-35.0, -57.0),
            0.0,
            8.0,
        ),
        // North-west of them, a sewer lurker hidden at the east end of its 16 u route north
        // of the magnetic pipe's ceiling, coming out when prey nears; and west of the pool
        // a dropper, without a route, so it swipes.
        spawn(
            "lurker",
            EnemyKind::Lurker,
            at(-58.0, -50.0),
            90.0,
            vec![at(-58.0, -50.0), at(-74.0, -50.0)],
        ),
        spawn(
            "dropper",
            EnemyKind::Dropper,
            at(-76.0, -34.0),
            90.0,
            Vec::new(),
        ),
        // In the open north-west, beyond the crawlers, two of the Crash Site's heavies: one
        // that runs in along its route when it sees prey, then closes in and fires, and a
        // big one rooted where it stands.
        spawn(
            "heavy",
            EnemyKind::Heavy,
            at(-40.0, -112.0),
            180.0,
            vec![at(-40.0, -104.0), at(-32.0, -98.0)],
        ),
        spawn(
            "heavy rooted",
            EnemyKind::HeavyRooted,
            at(-73.0, -113.0),
            180.0,
            Vec::new(),
        ),
        // East of them, two of the Crash Site's sparkers wandering round their homes.
        spawn(
            "sparker",
            EnemyKind::Sparker,
            at(-14.0, -102.0),
            180.0,
            Vec::new(),
        ),
        spawn(
            "sparker 2",
            EnemyKind::Sparker,
            at(-8.0, -110.0),
            180.0,
            Vec::new(),
        ),
        // Before them, two of its troopers: one holding a place behind a low wall, one
        // running along to its own, firing as he goes.
        spawn(
            "trooper",
            EnemyKind::Trooper,
            at(-62.0, -92.0),
            180.0,
            Vec::new(),
        ),
        spawn(
            "trooper 2",
            EnemyKind::Trooper,
            at(-22.0, -112.0),
            180.0,
            vec![at(-22.0, -90.0), at(-42.0, -88.0)],
        ),
        // And one on his jetpack, hovering over the heavies until he sees prey, then
        // flying round to hold a place over the way to them, firing down.
        spawn(
            "trooper flying",
            EnemyKind::TrooperFlying,
            aloft(-52.0, -106.0),
            180.0,
            vec![aloft(-66.0, -98.0), aloft(-52.0, -86.0)],
        ),
        // South of the sparkers, three of the heroes' rangers holding the way to them: two that
        // run at what comes near, and one firing from cover.
        spawn(
            "ranger 1",
            EnemyKind::Ranger,
            at(-14.0, -83.0),
            0.0,
            Vec::new(),
        ),
        spawn(
            "ranger 2",
            EnemyKind::Ranger,
            at(-9.0, -85.0),
            0.0,
            Vec::new(),
        ),
        spawn(
            "ranger cover",
            EnemyKind::RangerCover,
            at(-18.0, -81.0),
            0.0,
            Vec::new(),
        ),
        // South, between the rangers and the boss, two of Marcadia's bruisers, near enough to
        // each other to take turns firing.
        uya("bruiser 1", EnemyKind::Bruiser, at(26.0, -110.0), 0.0, 6.0),
        uya("bruiser 2", EnemyKind::Bruiser, at(33.0, -112.0), 0.0, 6.0),
        // East of the drones' ground, three of Obani Gemini's flying sparkers, hanging in the
        // air until prey comes near.
        spawn(
            "flying sparker 1",
            EnemyKind::SparkerFlying,
            Vec3::new(52.0, 2.0, -147.0),
            180.0,
            Vec::new(),
        ),
        spawn(
            "flying sparker 2",
            EnemyKind::SparkerFlying,
            Vec3::new(58.0, 3.0, -151.0),
            180.0,
            Vec::new(),
        ),
        spawn(
            "flying sparker 3",
            EnemyKind::SparkerFlying,
            Vec3::new(46.0, 2.5, -151.0),
            180.0,
            Vec::new(),
        ),
        // Alone at the south end, out of their long sight of every course, three of Koros's
        // drones, which come out along their routes and drift there; as each dies, one of the
        // two behind them comes in.
        drone("drone 1", at(0.0, -152.0), at(0.0, -143.0), false),
        drone("drone 2", at(7.0, -155.0), at(9.0, -146.0), false),
        drone("drone 3", at(-7.0, -155.0), at(-9.0, -146.0), false),
        drone("drone reserve 1", at(4.0, -157.0), at(4.0, -149.0), true),
        drone("drone reserve 2", at(-4.0, -157.0), at(-4.0, -149.0), true),
        // West of the drones' ground, a marauder hovering over the south edge: seeing a hero it
        // flies in, then goes between the last three of its patrol's points, its places to
        // fire from, until its jetpack is shot off and it runs between them.
        spawn(
            "marauder",
            EnemyKind::Marauder,
            Vec3::new(-55.0, 4.0, -155.0),
            180.0,
            vec![
                Vec3::new(-55.0, 3.0, -150.0),
                Vec3::new(-61.0, 1.0, -142.0),
                Vec3::new(-49.0, 1.0, -142.0),
                Vec3::new(-55.0, 1.0, -148.0),
            ],
        ),
        // Between the drones and the flying sparkers, two of Obani Gemini's arcers: one
        // standing with two places to fight from, the last two points of its patrol, and one
        // walking to and fro along the two before its own.
        spawn(
            "arcer 1",
            EnemyKind::Arcer,
            at(24.0, -152.0),
            180.0,
            vec![at(21.0, -146.0), at(28.0, -149.0)],
        ),
        spawn(
            "arcer 2",
            EnemyKind::Arcer,
            at(34.0, -154.0),
            180.0,
            vec![
                at(32.0, -154.0),
                at(38.0, -152.0),
                at(32.0, -147.0),
                at(37.0, -146.0),
            ],
        ),
        // In the south-east corner, Koros's strider, standing until a hero comes near, then
        // going up and down its path, its patrol's points, and firing.
        spawn(
            "strider",
            EnemyKind::Strider,
            at(62.0, -152.0),
            180.0,
            vec![
                at(50.0, -154.0),
                at(62.0, -152.0),
                at(72.0, -144.0),
                at(74.0, -132.0),
            ],
        ),
        // West of the drones' ground, six of Qwark's Hideout's gnomes, under the ground until
        // a hero comes near one; then all of them spring up.
        gnome("gnome 1", -28.0, -133.0),
        gnome("gnome 2", -25.5, -135.0),
        gnome("gnome 3", -26.5, -138.0),
        gnome("gnome 4", -29.5, -138.0),
        gnome("gnome 5", -30.5, -135.0),
        gnome("gnome 6", -28.0, -136.0),
        // Between Marcadia's bruisers and the arcers, three of Qwark's Hideout's hover guards,
        // taking turns to fire: two go to a place of their own first, the last point of their
        // patrol. Another comes in for one that dies.
        guard("guard 1", at(25.0, -133.0), vec![at(22.0, -127.0)], false),
        guard("guard 2", at(30.0, -131.0), Vec::new(), false),
        guard(
            "guard 3",
            at(35.0, -134.0),
            vec![at(38.0, -130.0), at(37.0, -125.0)],
            false,
        ),
        guard(
            "guard reserve",
            at(30.0, -138.0),
            vec![at(30.0, -126.0)],
            true,
        ),
        // South-east, in the open, Florana's boss before his perch, the first point of his
        // patrol: his first wave (his group) and his second (the next number) wait round it
        // until he calls them, fewer than the game's four and twelve.
        EnemySpawn {
            group: Some(2),
            ..spawn(
                "boss",
                EnemyKind::Boss,
                at(56.0, -110.0),
                90.0,
                vec![at(66.0, -110.0)],
            )
        },
        wave("boss wave 1 thrower 1", EnemyKind::Thrower, 2, 60.0, -115.5),
        wave("boss wave 1 thrower 2", EnemyKind::Thrower, 2, 60.0, -104.5),
        wave("boss wave 2 thrower", EnemyKind::Thrower, 3, 54.0, -116.0),
        wave("boss wave 2 stinger 1", EnemyKind::Stinger, 3, 60.0, -104.0),
        wave("boss wave 2 stinger 2", EnemyKind::Stinger, 3, 54.0, -103.0),
        // West of the pool, a dropship parked out of sight past the floor's west edge. A
        // hero near its stop, 4 u over the open ground, sends it in from the west to drop
        // two grunts and a beamer, waiting out of play at the stop until then.
        EnemySpawn {
            group: Some(1),
            ..spawn(
                "dropship",
                EnemyKind::Dropship,
                Vec3::new(-110.0, 14.0, -10.0),
                -90.0,
                vec![Vec3::new(-90.0, 10.0, -10.0), Vec3::new(-68.0, 4.0, -10.0)],
            )
        },
        cargo("dropship grunt 1", EnemyKind::Grunt),
        cargo("dropship grunt 2", EnemyKind::Grunt),
        cargo("dropship beamer", EnemyKind::Beamer),
    ]
    .into_iter()
    .chain(flock())
    .collect()
}

/// A flock of two pods and a fighter, spread evenly round a loop 25 u round the start
/// and 12 u over it, high above everything under it.
fn flock() -> Vec<EnemySpawn> {
    const POINTS: usize = 20;
    let path: Vec<Vec3> = (0..POINTS)
        .map(|i| {
            let angle = i as f32 / POINTS as f32 * std::f32::consts::TAU;
            Vec3::new(25.0 * angle.cos(), 12.0, 25.0 * angle.sin())
        })
        .collect();
    // Three, not Veldin's five or six: each costs a state-sync game about 78 kB/s of the
    // host's upload with eight players, as it moves every tick.
    let kinds = [EnemyKind::Pod, EnemyKind::Fighter, EnemyKind::Pod];
    let mut counts = [0, 0];
    kinds
        .into_iter()
        .enumerate()
        .map(|(i, kind)| {
            let count = &mut counts[usize::from(kind == EnemyKind::Fighter)];
            *count += 1;
            let name = if kind == EnemyKind::Pod {
                "pod"
            } else {
                "fighter"
            };
            EnemySpawn {
                name: format!("flock {name} {count}"),
                kind,
                position: path[i * POINTS / kinds.len()],
                yaw: 0.0,
                patrol: path.clone(),
                group: None,
                calls: None,
            }
        })
        .collect()
}

/// One of the dropship's group, waiting under its stop.
fn cargo(name: &str, kind: EnemyKind) -> EnemySpawn {
    EnemySpawn {
        name: name.into(),
        kind,
        position: Vec3::new(-68.0, 0.0, -10.0),
        yaw: 0.0,
        patrol: Vec::new(),
        group: Some(1),
        calls: None,
    }
}

/// One of the boss's waves, `group`, waiting at its place until he calls it.
fn wave(name: &str, kind: EnemyKind, group: u8, x: f32, z: f32) -> EnemySpawn {
    EnemySpawn {
        name: name.into(),
        kind,
        position: Vec3::new(x, 0.0, z),
        yaw: std::f32::consts::FRAC_PI_2,
        patrol: Vec::new(),
        group: Some(group),
        calls: None,
    }
}

/// A gnome of squad 5.
fn gnome(name: &str, x: f32, z: f32) -> EnemySpawn {
    EnemySpawn {
        name: name.into(),
        kind: EnemyKind::Gnome,
        position: Vec3::new(x, 0.0, z),
        yaw: PI,
        patrol: Vec::new(),
        group: None,
        calls: Some(5),
    }
}

/// A hover guard of squad 6, in play or waiting to come in for one that dies.
fn guard(name: &str, home: Vec3, patrol: Vec<Vec3>, reserve: bool) -> EnemySpawn {
    EnemySpawn {
        name: name.into(),
        kind: EnemyKind::Guard,
        position: home,
        yaw: PI,
        patrol,
        group: reserve.then_some(6),
        calls: Some(6),
    }
}

/// A drone of group 4, in play or waiting to come in for one that dies.
fn drone(name: &str, home: Vec3, stop: Vec3, reserve: bool) -> EnemySpawn {
    EnemySpawn {
        name: name.into(),
        kind: EnemyKind::Drone,
        position: home,
        yaw: PI,
        patrol: vec![stop],
        group: reserve.then_some(4),
        calls: Some(4),
    }
}

/// One of UYA's grunts, gunners, beamers or flyers (`crate::enemy::grunt`) at `home`. It
/// wanders anywhere up to `reach` from home rather than along a patrol; the four points
/// `reach` round it stand for that area in the layout's checks.
fn uya(name: &str, kind: EnemyKind, home: Vec3, yaw: f32, reach: f32) -> EnemySpawn {
    let around = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z];
    EnemySpawn {
        name: name.into(),
        kind,
        position: home,
        yaw: yaw.to_radians(),
        patrol: around.iter().map(|way| home + *way * reach).collect(),
        group: None,
        calls: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy::def::Attack;

    fn find<'a>(pieces: &'a [Piece], name: &str) -> &'a Piece {
        pieces
            .iter()
            .find(|p| p.name == name)
            .unwrap_or_else(|| panic!("no piece named {name}"))
    }

    fn z_extent(piece: &Piece) -> (f32, f32) {
        let Shape::Box { half_extents } = piece.shape else {
            panic!("{} is not a box", piece.name)
        };
        (
            piece.translation.z - half_extents.z,
            piece.translation.z + half_extents.z,
        )
    }

    #[test]
    fn has_everything_p1_4_asks_for() {
        let pieces = greybox_level();
        for surface in [
            Surface::Ground,
            Surface::Ledge,
            Surface::WallJump,
            Surface::Moving,
            Surface::GrindRail,
            Surface::ZipLine,
            Surface::SwingTarget,
            Surface::PullTarget,
            Surface::Hazard,
            Surface::Checkpoint,
            Surface::Water,
        ] {
            assert!(
                pieces.iter().any(|p| p.surface == surface),
                "no {surface:?} piece"
            );
        }
        assert!(pieces.iter().any(|p| p.name.contains("ramp")));
        assert!(pieces.iter().any(|p| p.name.contains("step")));
        assert!(find(&pieces, "high platform").top().unwrap() >= 10.0);
    }

    #[test]
    fn course_gaps_have_their_widths() {
        let pieces = greybox_level();
        let mut previous = find(&pieces, "course start");
        for (i, gap) in GAP_WIDTHS.into_iter().enumerate() {
            let next = find(&pieces, &format!("course platform {}", i + 1));
            // The course runs along −z, so the gap is from the previous platform's far
            // (low z) edge to the next one's near (high z) edge.
            let width = z_extent(previous).0 - z_extent(next).1;
            assert!((width - gap).abs() < 1e-4, "gap {i} is {width}, not {gap}");
            previous = next;
        }
    }

    #[test]
    fn ramps_rise_at_their_angle_and_meet_their_landings() {
        let pieces = greybox_level();
        for degrees in [15.0f32, 30.0, 45.0, 60.0] {
            let ramp = find(&pieces, &format!("{degrees}° ramp"));
            let Shape::Box { half_extents } = ramp.shape else {
                unreachable!()
            };
            // The top surface's far edge is at the landing's height.
            let far_top =
                ramp.translation + ramp.rotation * Vec3::new(0.0, half_extents.y, -half_extents.z);
            let landing = find(&pieces, &format!("{degrees}° ramp landing"));
            assert!((far_top.y - landing.top().unwrap()).abs() < 1e-4);
            let normal = ramp.rotation * Vec3::Y;
            assert!((normal.angle_between(Vec3::Y).to_degrees() - degrees).abs() < 1e-3);
        }
    }

    #[test]
    fn movers_shuttle_between_their_ends() {
        let mover = Mover {
            from: Vec3::ZERO,
            to: Vec3::new(0.0, 10.0, 0.0),
            period_ticks: 100,
            turn_ticks: None,
        };
        assert_eq!(mover.position_at(0), Vec3::ZERO);
        assert_eq!(mover.position_at(50), Vec3::new(0.0, 10.0, 0.0));
        assert_eq!(mover.position_at(100), Vec3::ZERO);
        assert!(mover.position_at(25).y > 0.0 && mover.position_at(25).y < 10.0);
        assert_eq!(mover.turn_at(25), Quat::IDENTITY);
    }

    #[test]
    fn the_turntable_turns_round_once_a_period() {
        let table = find(&greybox_level(), "turntable").mover.unwrap();
        let ticks = u64::from(table.turn_ticks.unwrap());
        assert_eq!(table.turn_at(0), Quat::IDENTITY);
        assert_eq!(table.turn_at(ticks), Quat::IDENTITY);
        let quarter = table.turn_at(ticks / 4) * Vec3::X;
        assert!((quarter - Vec3::NEG_Z).length() < 1e-4, "{quarter}");
        assert_eq!(table.position_at(ticks / 3), table.from);
    }

    #[test]
    fn fixed_boxes_do_not_overlap() {
        // Touching is fine; intersecting means a layout mistake, like a platform standing
        // in the middle of a jump gap.
        let boxes: Vec<_> = greybox_level()
            .into_iter()
            .filter(|p| {
                p.name != "floor"
                    && p.surface.is_solid()
                    && p.mover.is_none()
                    && p.rotation == Quat::IDENTITY
            })
            .filter_map(|p| match p.shape {
                Shape::Box { half_extents } => Some((p.name, p.translation, half_extents)),
                _ => None,
            })
            .collect();
        for (i, (name_a, centre_a, half_a)) in boxes.iter().enumerate() {
            for (name_b, centre_b, half_b) in &boxes[i + 1..] {
                let gap = (*centre_a - *centre_b).abs() - (*half_a + *half_b);
                assert!(gap.max_element() > -1e-3, "{name_a} overlaps {name_b}");
            }
        }
    }

    #[test]
    fn the_wall_jump_shaft_ends_on_the_high_platform() {
        let pieces = greybox_level();
        let left = find(&pieces, "wall-jump wall left");
        let right = find(&pieces, "wall-jump wall right");
        let platform = find(&pieces, "high platform");
        assert!(left.top().unwrap() > right.top().unwrap());
        assert_eq!(right.top(), platform.top());
        let half_x = |p: &Piece| match p.shape {
            Shape::Box { half_extents } => half_extents.x,
            _ => unreachable!(),
        };
        let gap = (right.translation.x - half_x(right)) - (left.translation.x + half_x(left));
        assert!((gap - 3.0).abs() < 1e-4, "{gap}");
        // The platform starts where the right wall ends.
        let joint =
            (platform.translation.x - half_x(platform)) - (right.translation.x + half_x(right));
        assert!(joint.abs() < 1e-4, "{joint}");
    }

    #[test]
    fn the_rail_circuits_lanes_run_side_by_side_round_closed_loops() {
        let pieces = greybox_level();
        let lane = |name: &str| find(&pieces, name).rail().unwrap();
        let (outer, inner) = (
            lane("rail circuit outer lane"),
            lane("rail circuit inner lane"),
        );
        for rail in [&outer, &inner] {
            assert_eq!(rail.points.first(), rail.points.last());
            assert!(rail.points.iter().all(|point| (point.y - 1.0).abs() < 1e-4));
        }
        // 3 u apart all the way round, both the same way.
        for &point in &inner.points {
            let (on_inner, on_outer) = (inner.nearest(0, point), outer.nearest(1, point));
            let across = outer.position(on_outer).distance(point);
            assert!((across - 3.0).abs() < 0.07, "{across} at {point}");
            assert!(inner.direction(on_inner).dot(outer.direction(on_outer)) > 0.9);
        }
        // Down the west straight, along −z, the inner lane on the right.
        let west = Vec3::new(49.0, 1.0, -40.0);
        let on_outer = outer.nearest(1, west);
        assert!(outer.position(on_outer).distance(west) < 1e-4);
        assert_eq!(outer.direction(on_outer), Vec3::NEG_Z);
        assert!(inner.position(inner.nearest(0, west)).x > west.x);
        // Its posts stand under it.
        let posts = pieces
            .iter()
            .filter(|piece| piece.name.starts_with("rail circuit outer post"))
            .collect::<Vec<_>>();
        assert!(posts.len() > 15);
        for post in posts {
            let top = Vec3::new(post.translation.x, post.top().unwrap(), post.translation.z);
            let rail = outer.position(outer.nearest(1, top));
            assert!(Vec2::new(rail.x - top.x, rail.z - top.z).length() < 1e-3);
            assert!((rail.y - top.y - 0.18).abs() < 1e-4, "{}", rail.y - top.y);
        }
    }

    #[test]
    fn the_melee_yard_is_clear_of_the_level() {
        let pieces = greybox_level();
        for target in melee_targets() {
            for piece in &pieces {
                let Shape::Box { half_extents } = piece.shape else {
                    continue;
                };
                if piece.name == "floor" || !piece.surface.is_solid() {
                    continue;
                }
                let gap = (target.position - piece.translation).abs() - half_extents;
                assert!(
                    gap.max_element() > 1.0,
                    "{} is in {}",
                    target.name,
                    piece.name
                );
            }
        }
    }

    #[test]
    fn the_arenas_enemies_walk_clear_of_the_level_and_out_of_reach_of_the_start() {
        let pieces = greybox_level();
        let bestiary = crate::Bestiary::default();
        for spawn in enemy_spawns() {
            let def = bestiary.get(spawn.kind);
            let mut points = vec![spawn.position];
            points.extend(&spawn.patrol);
            // Every point it stands on, and the way between each and the next.
            let mut route = Vec::new();
            for (i, from) in points.iter().enumerate() {
                let to = points[(i + 1) % points.len()];
                route.extend((0..=10).map(|step| from.lerp(to, step as f32 / 10.0)));
            }
            for at in route {
                assert!(
                    at.length() > def.senses.sight + 5.0,
                    "{} can see the start from {at}",
                    spawn.name
                );
                for piece in &pieces {
                    let Shape::Box { half_extents } = piece.shape else {
                        continue;
                    };
                    if piece.name.ends_with("floor") || !piece.surface.is_solid() {
                        continue;
                    }
                    // A flyer passes over or under it.
                    let (bottom, top) = (
                        piece.translation.y - half_extents.y,
                        piece.translation.y + half_extents.y,
                    );
                    if at.y > top || at.y + def.height < bottom {
                        continue;
                    }
                    let gap = (at - piece.translation).abs() - half_extents;
                    assert!(
                        gap.x.max(gap.z) > def.radius + 0.5,
                        "{} walks into {} at {at}",
                        spawn.name,
                        piece.name
                    );
                }
            }
        }
    }

    #[test]
    fn the_enemies_that_walk_have_the_floor_under_them() {
        let pieces = greybox_level();
        let floors: Vec<_> = ["floor", "south floor"]
            .map(|name| find(&pieces, name))
            .into_iter()
            .map(|floor| match floor.shape {
                Shape::Box { half_extents } => (floor.translation, half_extents),
                _ => panic!("the floors are boxes"),
            })
            .collect();
        let bestiary = crate::Bestiary::default();
        for spawn in enemy_spawns() {
            let def = bestiary.get(spawn.kind);
            let flies = match &def.attack {
                Attack::Grunt(rules) => {
                    rules.flight.is_some()
                        || rules.dropship.is_some()
                        || rules.trooper.is_some_and(|trooper| trooper.jet.is_some())
                }
                _ => false,
            };
            // What a dropship brings waits at its stop until it is let out.
            if flies || spawn.group == Some(1) {
                continue;
            }
            for at in spawn.patrol.iter().chain([&spawn.position]) {
                let on = floors.iter().any(|(centre, half_extents)| {
                    let inside = half_extents - (*at - centre).abs();
                    inside.x.min(inside.z) > 0.5
                });
                assert!(on, "{} has no floor under it at {at}", spawn.name);
            }
        }
    }

    #[test]
    fn the_yard_and_the_arena_have_their_crates_and_the_start_a_vendor() {
        let crates = |kind: CrateKind, near: Vec3| {
            melee_targets()
                .into_iter()
                .filter(|target| {
                    target.kind == TargetKind::Crate(kind) && target.position.distance(near) < 12.0
                })
                .count()
        };
        let yard = Vec3::new(0.0, 0.0, 10.0);
        let arena = Vec3::new(20.0, 0.0, 14.0);
        for near in [yard, arena] {
            assert!(crates(CrateKind::Ammo, near) >= 2, "{near}");
            assert!(crates(CrateKind::Bolts, near) >= 1, "{near}");
            assert!(crates(CrateKind::Explosive, near) >= 2, "{near}");
        }
        assert!(crates(CrateKind::Nanotech, yard) >= 1);
        assert!(crates(CrateKind::Doubler, yard) >= 1);
        let pieces = greybox_level();
        let vendor = find(&pieces, "vendor");
        assert!(vendor.surface.is_solid());
        assert!(vendor.translation.distance(Vec3::ZERO) < 12.0);
    }

    #[test]
    fn names_are_unique() {
        let pieces = greybox_level();
        let mut names: Vec<_> = pieces.iter().map(|p| p.name.as_str()).collect();
        names.sort_unstable();
        let count = names.len();
        names.dedup();
        assert_eq!(names.len(), count);
    }
}
