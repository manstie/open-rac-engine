//! P1.23 against the game: the Hypershot swing traced in UYA on the Crash Site
//! (`uyantsc-crash-swing-2.trace`, `docs/re-setup.md`), replayed through the kit with the
//! same inputs frame by frame. Needs the trace's CSV export, so it is ignored like the disc
//! tests: `OPENRAC_SOURCE_DIR` names the folder of the disc images, where the trace lives.

use bevy::prelude::*;
use rac_hero::{
    BodyPlacement, Collider, HeroMotion, HeroProfile, Material, ParryWorld, SwingTarget,
    SwingTargetKind, controller::step,
};
use rac_input::{Action, Buttons, PlayerInput};

/// The game's axes (x, y, z up) in the kit's, turned so his walk along the game's +y is
/// the kit's −Z: (x, z, −y).
fn kit(game: Vec3) -> Vec3 {
    Vec3::new(game.x, game.z, -game.y)
}

struct Frame {
    pos: Vec3,
    state: u32,
    stick_up: bool,
    circle: bool,
}

fn read(path: &std::path::Path) -> Vec<Frame> {
    let text = std::fs::read_to_string(path).expect("the trace's CSV");
    let mut lines = text.lines();
    let names: Vec<&str> = lines.next().unwrap().split(',').collect();
    let at = |name: &str| names.iter().position(|n| *n == name).unwrap();
    let (x, y, z) = (at("pos.x"), at("pos.y"), at("pos.z"));
    let (state, ly, buttons) = (at("state"), at("pad_ly"), at("pad_buttons"));
    lines
        .map(|line| {
            let v: Vec<&str> = line.split(',').collect();
            let f = |i: usize| v[i].parse::<f32>().unwrap();
            Frame {
                pos: Vec3::new(f(x), f(y), f(z)),
                state: v[state].parse().unwrap(),
                stick_up: v[ly] == "0",
                circle: v[buttons].parse::<u32>().unwrap() & 0x2000 == 0,
            }
        })
        .collect()
}

fn block(centre: Vec3, half_extents: Vec3) -> BodyPlacement {
    BodyPlacement {
        material: Material::Solid,
        ..BodyPlacement::fixed(Collider::Cuboid { half_extents }, centre, Quat::IDENTITY)
    }
}

/// The swing's turning points along `along` (his way off the ledge, the game's +y), by
/// frame, while he swings (frames 150–394).
fn turns(along: &[f32]) -> Vec<(usize, f32)> {
    (150..along.len().min(394))
        .filter(|&i| (along[i] - along[i - 1]) * (along[i + 1] - along[i]) < 0.0)
        .map(|i| (i, along[i]))
        .collect()
}

#[test]
#[ignore = "needs a trace of the game"]
fn the_kits_swing_follows_the_games_on_the_crash_sites_swing_target() {
    let folder = std::env::var("OPENRAC_SOURCE_DIR").expect("set OPENRAC_SOURCE_DIR");
    let frames = read(&std::path::Path::new(&folder).join("uyantsc-crash-swing-2.csv"));
    // The ledge, its top 128.38 (found by dropping the hero onto it), ending where the
    // kit's hero starts to drop off on the frame the game's does (117); and the target
    // (rope 7, top speed 0.3667: its pvars on the disc).
    let ledge = block(
        kit(Vec3::new(473.4, 539.65, 127.38)),
        Vec3::new(15.0, 1.0, 24.65),
    );
    let target = kit(Vec3::new(473.37, 572.84, 133.40));
    let world = ParryWorld::new(&[ledge])
        .with_swing_targets(vec![SwingTarget::new(target, SwingTargetKind::Swing)]);
    let profile = HeroProfile::uya();
    let mut hero = HeroMotion::new(kit(frames[0].pos), 0.0);
    let mut held = false;
    // Each frame's kit and game place, and the frames each first swings and lets go.
    let mut path = vec![(hero.position, kit(frames[0].pos))];
    let (mut swung, mut let_go) = ([None; 2], [None; 2]);
    // Until he dies in the pit (state 125 from frame 524).
    for (index, frame) in frames.iter().enumerate().take(523) {
        let mut pressed = Buttons::NONE;
        let mut down = Buttons::NONE;
        if frame.circle {
            down.insert(Action::Fire);
            if !held {
                pressed.insert(Action::Fire);
            }
        }
        held = frame.circle;
        let input = PlayerInput {
            move_stick: if frame.stick_up { [0, 127] } else { [0, 0] },
            look: [0, 0],
            look_stick: [0, 0],
            held: down | pressed,
            pressed,
        };
        step(&mut hero, &input, 0.0, &profile, &world);
        let next = &frames[index + 1];
        let game = kit(next.pos);
        path.push((hero.position, game));
        for (side, state) in [hero.state.game_number(), next.state]
            .into_iter()
            .enumerate()
        {
            if state == 43 && swung[side].is_none() {
                swung[side] = Some(index + 1);
            }
            if state == 44 && let_go[side].is_none() {
                let_go[side] = Some(index + 1);
            }
        }
        if index % 10 == 0 {
            eprintln!(
                "{:4} game {:>3} {:7.2?}  kit {:>3} {:7.2?}  off {:5.2}",
                index + 1,
                next.state,
                game.to_array(),
                hero.state.game_number(),
                hero.position.to_array(),
                (hero.position - game).length(),
            );
        }
    }
    let off = |from: usize, to: usize| {
        path[from..=to]
            .iter()
            .map(|(kit, game)| (*kit - *game).length())
            .fold(0.0f32, f32::max)
    };
    let (walk, swing, fall) = (off(0, 110), off(142, 394), off(395, 523));
    eprintln!("most off: walking {walk:.2} u, swinging {swing:.2} u, let go {fall:.2} u");
    eprintln!("swung from {swung:?}, let go at {let_go:?}");
    // The walk up to the edge is the game's.
    assert!(walk < 0.05, "{walk}");
    // He swings and lets go on the game's frames.
    let frame_of = |pair: [Option<usize>; 2]| pair.map(|frame| frame.expect("never"));
    let ([kit_swung, game_swung], [kit_let_go, game_let_go]) = (frame_of(swung), frame_of(let_go));
    assert!(
        kit_swung.abs_diff(game_swung) <= 2,
        "{kit_swung} {game_swung}"
    );
    assert!(
        kit_let_go.abs_diff(game_let_go) <= 1,
        "{kit_let_go} {game_let_go}"
    );
    // The pendulum: its turns within 4 frames and 0.3 u of the game's, and the whole swing
    // within 1 u, the fall after it within 2 u.
    let along = |pick: fn(&(Vec3, Vec3)) -> Vec3| -> Vec<f32> {
        path.iter().map(|pair| -pick(pair).z).collect()
    };
    let (kit_turns, game_turns) = (turns(&along(|p| p.0)), turns(&along(|p| p.1)));
    eprintln!("turns: kit {kit_turns:?}, game {game_turns:?}");
    assert_eq!(kit_turns.len(), game_turns.len());
    for ((kit_at, kit_y), (game_at, game_y)) in kit_turns.iter().zip(&game_turns) {
        assert!(kit_at.abs_diff(*game_at) <= 4, "{kit_at} {game_at}");
        assert!((kit_y - game_y).abs() < 0.3, "{kit_y} {game_y}");
    }
    assert!(swing < 1.0, "{swing}");
    assert!(fall < 2.0, "{fall}");
}
