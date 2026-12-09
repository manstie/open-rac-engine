//! RE.6, the feel harness: UYA's scripted move takes on Veldin
//! (`uyantsc-veldin-moves-{1,2,3}.trace`, `docs/re-setup.md`) replayed through the kit
//! with the same pad, frame by frame, on a flat floor.
//!
//! Each take is cut into episodes at the hero's rests (standing still with the pad let
//! go). Each episode puts the kit's hero where the game's stood and plays the pad from
//! there, so a difference shows in the move it comes from rather than in every move
//! after it. The camera's yaw, which turns the stick, is worked out from the game's move
//! angle while the stick is pushed (`hero-controller.md`, "Input"), and held otherwise.
//!
//! Needs the traces' CSV exports (`pine-probe export --layout re/SCUS-97353/hero.toml`),
//! so it is ignored like the disc tests: `OPENRAC_SOURCE_DIR` names the folder of the
//! disc images, where the traces live. `FEEL_TRACE_FRAMES=1` prints every frame.

use bevy::{math::ops, prelude::*};
use rac_hero::{BodyPlacement, Collider, HeroMotion, HeroProfile, ParryWorld, controller::step};
use rac_input::{Action, Buttons, PlayerInput};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The game's axes (x, y, z up) in the kit's: (x, z, −y). Yaws carry over less a quarter
/// turn, the kit's 0 looking down −Z, the game's +y.
fn kit(game: Vec3) -> Vec3 {
    Vec3::new(game.x, game.z, -game.y)
}

struct Frame {
    pos: Vec3,
    vel: Vec3,
    yaw: f32,
    state: u32,
    /// The buttons as the game's held mask: L2 1, R2 2, L1 4, R1 8, Triangle 0x10, Circle
    /// 0x20, X 0x40, Square 0x80 (see [`read`]).
    held: u32,
    raw: u32,
    lx: u8,
    ly: u8,
    /// The hero's own stick, after the game's dead zone and cut-off.
    stick: Vec2,
    move_angle: f32,
}

impl Frame {
    fn pad_neutral(&self) -> bool {
        self.held == 0 && self.lx == 127 && self.ly == 127
    }
}

fn read(path: &std::path::Path) -> Vec<Frame> {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("the trace's CSV, {}: {error}", path.display()));
    let mut lines = text.lines();
    let names: Vec<&str> = lines.next().unwrap().split(',').collect();
    let at = |name: &str| names.iter().position(|n| *n == name).unwrap();
    let (x, y, z) = (at("pos.x"), at("pos.y"), at("pos.z"));
    let (vx, vy, vz) = (at("vel.x"), at("vel.y"), at("vel.z"));
    let (yaw, state, held) = (at("rot.z"), at("state"), at("pad_held"));
    let (lx, ly, sx, sy) = (at("pad_lx"), at("pad_ly"), at("stick_x"), at("stick_y"));
    let (move_angle, raw) = (at("move_angle"), at("pad_buttons"));
    let mut frames: Vec<Frame> = lines
        .map(|line| {
            let v: Vec<&str> = line.split(',').collect();
            let f = |i: usize| v[i].parse::<f32>().unwrap();
            Frame {
                pos: Vec3::new(f(x), f(y), f(z)),
                vel: Vec3::new(f(vx), f(vy), f(vz)),
                yaw: f(yaw),
                state: v[state].parse().unwrap(),
                held: v[held].parse::<u32>().unwrap() & 0xFF,
                // The raw pad for now (active low, the face and shoulder buttons in its
                // high byte); see below.
                raw: (!v[raw].parse::<u32>().unwrap() >> 8) & 0xFF,
                lx: v[lx].parse().unwrap(),
                ly: v[ly].parse().unwrap(),
                stick: Vec2::new(f(sx), f(sy)),
                move_angle: f(move_angle),
            }
        })
        .collect();
    // The game's held mask is the pad it polled, which the raw pad's capture shows on the
    // same frame or the next. But the game also clears bits of it while they are held
    // (L1 through the look), so a bit the raw pad shows on a frame and the next is held
    // too, and so is L1 while the raw pad still shows it after a frame held: that fills
    // the gaps without moving a press or a release (the look in `uyantsc-veldin-moves-2`
    // ends the frame after the raw pad's last L1; X's release is the game's own).
    const CLEARED: u32 = 0x04;
    for index in 0..frames.len() {
        let next = frames.get(index + 1).map_or(0, |frame| frame.raw);
        let before = index.checked_sub(1).map_or(0, |before| frames[before].held);
        frames[index].held |= frames[index].raw & (next | (before & CLEARED));
    }
    frames
}

/// The game's buttons as the kit's actions.
fn buttons(held: u32) -> Buttons {
    let mut buttons = Buttons::NONE;
    for (bit, action) in [
        (0x40, Action::Jump),
        (0x08, Action::Crouch),
        (0x80, Action::Melee),
        (0x20, Action::Fire),
        (0x10, Action::QuickSelect),
        (0x04, Action::FirstPerson),
        (0x01, Action::Strafe),
        (0x02, Action::Strafe),
    ] {
        if held & bit != 0 {
            buttons.insert(action);
        }
    }
    if held & 3 == 3 {
        buttons.insert(Action::LockOn);
    }
    buttons
}

/// A stick byte (0–255, 127 the centre) as the kit's counts from centre.
fn counts(byte: u8, flip: bool) -> i8 {
    let from_centre = i16::from(byte) - 127;
    let from_centre = if flip { -from_centre } else { from_centre };
    from_centre.clamp(-127, 127) as i8
}

/// The input the game read for `next`: `frame`'s buttons and stick. The capture's stick
/// races the game's poll as its buttons do, so where the game's own stick on `next` shows
/// it pushed or let go and `frame`'s doesn't yet, it read `next`'s (`uyantsc-veldin-moves-1`
/// sets off walking on a row that shows the stick pushed for the first time).
fn input(frame: &Frame, next: &Frame, before: u32) -> PlayerInput {
    let held = buttons(frame.held);
    let centred = |frame: &Frame| frame.lx == 127 && frame.ly == 127;
    let game_centred = next.stick == Vec2::ZERO;
    let read = if centred(frame) != game_centred && centred(next) == game_centred {
        next
    } else {
        frame
    };
    PlayerInput {
        move_stick: [counts(read.lx, false), counts(read.ly, true)],
        look: [0, 0],
        look_stick: [0, 0],
        held,
        pressed: Buttons(held.0 & !buttons(before).0),
    }
}

/// The camera's yaw in the kit's terms, from the game's move angle: while he strafes
/// (L2 or R2, standing or walking) the angle he turns to, which is the camera's; otherwise
/// the stick turned by the camera's yaw (right a quarter turn clockwise).
fn camera_yaw(frame: &Frame) -> Option<f32> {
    if frame.held & 3 != 0 && matches!(frame.state, 0 | 2) {
        return Some(wrap(frame.move_angle - FRAC_PI_2));
    }
    (frame.stick != Vec2::ZERO).then(|| {
        let stick_turn = ops::atan2(-frame.stick.x, frame.stick.y);
        wrap(frame.move_angle - FRAC_PI_2 - stick_turn)
    })
}

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// A run of frames from one rest to the next.
struct Episode {
    from: usize,
    to: usize,
}

/// The take cut at its rests: 10 frames or more idle, still and with the pad let go.
fn episodes(frames: &[Frame]) -> Vec<Episode> {
    let resting =
        |frame: &Frame| frame.state == 0 && frame.vel == Vec3::ZERO && frame.pad_neutral();
    let mut starts = Vec::new();
    let mut rest = 0;
    for (index, frame) in frames.iter().enumerate() {
        if resting(frame) {
            rest += 1;
        } else {
            if rest >= 10 {
                // From the last frame of the rest, so the kit settles on its floor.
                starts.push(index - 1);
            }
            rest = 0;
        }
    }
    let mut episodes: Vec<Episode> = starts
        .windows(2)
        .map(|pair| Episode {
            from: pair[0],
            to: pair[1],
        })
        .collect();
    if let Some(&last) = starts.last() {
        episodes.push(Episode {
            from: last,
            to: frames.len() - 1,
        });
    }
    episodes
}

/// What one episode's replay found.
struct Replay {
    /// The game's states, run-length coded, and the kit's.
    game_states: Vec<(u32, usize)>,
    kit_states: Vec<(u32, usize)>,
    /// The most the kit's height above its floor and its path across it were off the game's.
    height_off: f32,
    path_off: f32,
    /// Each side's highest point above the floor, and the frame it came.
    game_apex: (f32, usize),
    kit_apex: (f32, usize),
    /// Each side's top speed across the floor, u/s.
    game_top_speed: f32,
    kit_top_speed: f32,
}

fn run_length(states: &[u32]) -> Vec<(u32, usize)> {
    let mut runs: Vec<(u32, usize)> = Vec::new();
    for &state in states {
        match runs.last_mut() {
            Some((last, count)) if *last == state => *count += 1,
            _ => runs.push((state, 1)),
        }
    }
    runs
}

fn replay(frames: &[Frame], episode: &Episode, profile: &HeroProfile, print: bool) -> Replay {
    let start = &frames[episode.from];
    let floor_y = kit(start.pos).y;
    let world = ParryWorld::new(&[BodyPlacement::fixed(
        Collider::Cuboid {
            half_extents: Vec3::new(500.0, 0.5, 500.0),
        },
        Vec3::new(kit(start.pos).x, floor_y - 0.5, kit(start.pos).z),
        Quat::IDENTITY,
    )]);
    let mut hero = HeroMotion::new(kit(start.pos), wrap(start.yaw - FRAC_PI_2));
    let mut camera = wrap(start.yaw - FRAC_PI_2);
    let (mut game_states, mut kit_states) = (Vec::new(), Vec::new());
    let (mut height_off, mut path_off) = (0.0f32, 0.0f32);
    let (mut game_apex, mut kit_apex) = ((0.0f32, 0), (0.0f32, 0));
    let (mut game_top_speed, mut kit_top_speed) = (0.0f32, 0.0f32);
    for index in episode.from..episode.to {
        let frame = &frames[index];
        let next = &frames[index + 1];
        // The game turns the stick by the camera it read on that frame; the next frame's
        // move angle is the first to show it.
        if let Some(yaw) = camera_yaw(next) {
            camera = yaw;
        }
        let before = if index == episode.from {
            0
        } else {
            frames[index - 1].held
        };
        step(
            &mut hero,
            &input(frame, next, before),
            camera,
            profile,
            &world,
        );
        let game = kit(next.pos);
        let frame_in = index + 1 - episode.from;
        let (game_height, kit_height) = (game.y - floor_y, hero.position.y - floor_y);
        let across = |v: Vec3| Vec2::new(v.x, v.z);
        height_off = height_off.max((game_height - kit_height).abs());
        path_off = path_off.max(across(game - hero.position).length());
        if game_height > game_apex.0 {
            game_apex = (game_height, frame_in);
        }
        if kit_height > kit_apex.0 {
            kit_apex = (kit_height, frame_in);
        }
        game_top_speed = game_top_speed.max(across(kit(next.vel)).length() * 60.0);
        kit_top_speed = kit_top_speed.max(across(hero.velocity).length());
        game_states.push(next.state);
        kit_states.push(hero.state.game_number());
        if print {
            eprintln!(
                "{:5} game {:>3} h {:6.3} vy {:6.3} v {:6.3} kit {:>3} h {:6.3} vy {:6.3} v {:6.3} \
                 across {:5.3} facing off {:6.2}° camera {:7.4}",
                index + 1,
                next.state,
                game_height,
                next.vel.z * 60.0,
                across(kit(next.vel)).length() * 60.0,
                hero.state.game_number(),
                kit_height,
                hero.velocity.y,
                across(hero.velocity).length(),
                across(game - hero.position).length(),
                wrap(hero.yaw - (next.yaw - FRAC_PI_2)).to_degrees(),
                camera,
            );
        }
    }
    Replay {
        game_states: run_length(&game_states),
        kit_states: run_length(&kit_states),
        height_off,
        path_off,
        game_apex,
        kit_apex,
        game_top_speed,
        kit_top_speed,
    }
}

fn take(name: &str) -> Vec<Frame> {
    let folder = std::env::var("OPENRAC_SOURCE_DIR").expect("set OPENRAC_SOURCE_DIR");
    read(&std::path::Path::new(&folder).join(name))
}

fn report(name: &str) -> Vec<Replay> {
    let frames = take(name);
    let profile = HeroProfile::uya();
    let print = std::env::var_os("FEEL_TRACE_FRAMES").is_some();
    episodes(&frames)
        .iter()
        .enumerate()
        .map(|(number, episode)| {
            let replay = replay(&frames, episode, &profile, print);
            eprintln!(
                "{name} episode {number} (frames {}..{}): height off {:.3} u, path off {:.3} u, \
                 apex game {:.3} at {} kit {:.3} at {}, top speed game {:.2} kit {:.2}",
                episode.from,
                episode.to,
                replay.height_off,
                replay.path_off,
                replay.game_apex.0,
                replay.game_apex.1,
                replay.kit_apex.0,
                replay.kit_apex.1,
                replay.game_top_speed,
                replay.kit_top_speed,
            );
            eprintln!("  game {:?}", replay.game_states);
            eprintln!("  kit  {:?}", replay.kit_states);
            replay
        })
        .collect()
}

/// What one episode must match: the move, how far the kit's apex may be off the game's
/// (height, frames), how far its path across the floor may stray, and whether its states
/// must be the game's frame for frame. `None` leaves a measure unchecked where the game's
/// floor isn't flat (the long jump's slope, take 3's walk round Veldin) and the flat floor
/// can't stand for it.
struct Expect {
    take: &'static str,
    episode: usize,
    what: &'static str,
    apex: Option<(f32, usize)>,
    path: Option<f32>,
    states: bool,
}

const EXPECTED: &[Expect] = &[
    Expect {
        take: "uyantsc-veldin-moves-1.csv",
        episode: 0,
        what: "tapped jump",
        apex: Some((0.002, 0)),
        path: Some(0.01),
        states: true,
    },
    Expect {
        take: "uyantsc-veldin-moves-1.csv",
        episode: 1,
        what: "held jump",
        apex: Some((0.002, 0)),
        path: Some(0.01),
        states: true,
    },
    Expect {
        take: "uyantsc-veldin-moves-1.csv",
        episode: 2,
        what: "double jump",
        apex: Some((0.002, 0)),
        path: Some(0.01),
        states: true,
    },
    Expect {
        take: "uyantsc-veldin-moves-1.csv",
        episode: 3,
        what: "double jump into the glide",
        apex: Some((0.002, 0)),
        path: Some(0.01),
        states: true,
    },
    Expect {
        take: "uyantsc-veldin-moves-1.csv",
        episode: 4,
        what: "running heli jump",
        apex: Some((0.002, 0)),
        path: Some(0.1),
        states: true,
    },
    Expect {
        take: "uyantsc-veldin-moves-1.csv",
        episode: 5,
        what: "run jump",
        apex: Some((0.002, 0)),
        path: Some(0.3),
        states: true,
    },
    Expect {
        take: "uyantsc-veldin-moves-1.csv",
        episode: 6,
        what: "long jump (on a slope)",
        apex: None,
        path: None,
        states: false,
    },
    Expect {
        take: "uyantsc-veldin-moves-2.csv",
        episode: 0,
        what: "wrench combo",
        apex: Some((0.002, 0)),
        path: Some(0.01),
        states: true,
    },
    Expect {
        take: "uyantsc-veldin-moves-2.csv",
        episode: 1,
        what: "jump attack",
        apex: Some((0.002, 0)),
        path: Some(0.01),
        states: true,
    },
    Expect {
        take: "uyantsc-veldin-moves-2.csv",
        episode: 2,
        what: "first-person look",
        apex: Some((0.002, 0)),
        path: Some(0.01),
        states: true,
    },
    Expect {
        take: "uyantsc-veldin-moves-3.csv",
        episode: 0,
        what: "strafe walk and flips (into a wall on a rise)",
        apex: None,
        path: None,
        states: false,
    },
];

#[test]
#[ignore = "needs a trace of the game"]
fn the_kit_plays_uyas_veldin_move_takes_as_the_game_does() {
    let mut failures = Vec::new();
    for name in [
        "uyantsc-veldin-moves-1.csv",
        "uyantsc-veldin-moves-2.csv",
        "uyantsc-veldin-moves-3.csv",
    ] {
        let replays = report(name);
        for expect in EXPECTED.iter().filter(|expect| expect.take == name) {
            let replay = &replays[expect.episode];
            if let Some((height, frames)) = expect.apex {
                let off = (replay.kit_apex.0 - replay.game_apex.0).abs();
                let late = replay.kit_apex.1.abs_diff(replay.game_apex.1);
                if off > height || late > frames {
                    failures.push(format!(
                        "{}: apex {:.3} at {} against the game's {:.3} at {}",
                        expect.what,
                        replay.kit_apex.0,
                        replay.kit_apex.1,
                        replay.game_apex.0,
                        replay.game_apex.1
                    ));
                }
            }
            if let Some(path) = expect.path
                && replay.path_off > path
            {
                failures.push(format!(
                    "{}: path {:.3} u off the game's",
                    expect.what, replay.path_off
                ));
            }
            if expect.states && replay.kit_states != replay.game_states {
                failures.push(format!(
                    "{}: states {:?} against the game's {:?}",
                    expect.what, replay.kit_states, replay.game_states
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
