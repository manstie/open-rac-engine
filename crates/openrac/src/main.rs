//! Open Ratchet & Clank Engine: application entry point.
//!
//! It runs the hero kit's demo. If the user's own UYA or R&C3 disc is in the discs folder,
//! the hero plays Ratchet's animations read from it, holds and hears its guns, and Ratchet's
//! own model can be chosen in the menus. The hero moves by the numbers of the game whose
//! disc is there: DL's with only a DL or Gladiator disc, else UYA's. The roadmap lives in
//! `PLAN.md` at the repository root.

// Release builds are a Windows GUI program, so starting the game opens no console window
// beside it (`attach_parent_console` brings the log back in a terminal). Debug builds keep
// the console. Other platforms ignore it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod camera;
mod coop;
mod discs;
mod enemy_models;
mod flow;
mod fx_textures;
mod gun_models;
mod gun_sounds;
mod hero_anims;
mod hero_model;
mod hypershot_models;
mod menu;
mod options;
mod screen_parts;
mod settings;
mod shot_models;
mod vendor_art;

use anyhow::{Context, Result};
// Named imports: the Bevy prelude's `ContextExt` would clash with anyhow's `Context`.
use bevy::{
    diagnostic::FrameCount,
    prelude::{
        App, AppExit, DefaultPlugins, MessageWriter, PluginGroup, Res, Resource, Update, Window,
        WindowPlugin, default, info, warn,
    },
    render::RenderPlugin,
};
use clap::Parser;
use rac_input::{InputRecording, InputSource, PlayerInputPlugin};
use std::path::PathBuf;

use crate::{
    flow::{FlowOptions, FlowPlugin},
    menu::MenuPlugin,
    options::OptionsPlugin,
    settings::Paths,
};

#[derive(Parser, Debug)]
#[command(version, about)]
struct Args {
    /// Quit with success after this many frames, so CI and smoke tests can check that the
    /// app boots and renders without a human present.
    #[arg(long, value_name = "N")]
    exit_after_frames: Option<u32>,
    /// Go straight into the demo, skipping the main menu.
    #[arg(long)]
    demo: bool,
    /// Record every tick's input to FILE (an `.orin` recording).
    #[arg(long, value_name = "FILE")]
    record_input: Option<PathBuf>,
    /// Replay the input recording in FILE instead of reading the devices. Implies --demo.
    #[arg(long, value_name = "FILE", conflicts_with = "record_input")]
    replay_input: Option<PathBuf>,
    /// Use FILE for settings instead of the platform's config directory.
    #[arg(long, value_name = "FILE")]
    settings: Option<PathBuf>,
    /// Fly a free camera round the demo level instead of playing the hero.
    #[arg(long)]
    spectator: bool,
    /// Where the user's disc images are.
    #[arg(long, value_name = "DIR", default_value = "source")]
    discs: PathBuf,
    /// The hero's model: `open`, or one imported from a disc (`uya` for UYA's first armor,
    /// `uya-snowman` and others for its other suits, `uya-mp-robo` and others for its
    /// multiplayer skins, `dl-ratchet`, `dl-jak` and others for DL's skins). Overrides the
    /// one saved in the settings, which the menus change.
    #[arg(long, value_name = "NAME")]
    model: Option<String>,
    /// Whose guns the hero carries: `uya` (the default) or `dl`, Deadlocked's read so far.
    #[arg(long, value_name = "GAME")]
    guns: Option<String>,
    /// The level the demo gives every gun, 1 (V1) to 8 (V8); without it, 3.
    #[arg(long, value_name = "LEVEL", value_parser = clap::value_parser!(u8).range(1..=8))]
    gun_level: Option<u8>,
    /// The hero's camera: `third-person`, `lock-strafe` or `first-person`. Without it, the
    /// one saved in the settings, which the menus change, or else the game's own (third
    /// person for UYA, lock-strafe for DL).
    #[arg(long, value_name = "SETTING", value_parser = parse_camera)]
    camera: Option<rac_hero::CameraSetting>,
    /// Draw on a sandy floor with a tone mapping that keeps effects' colours, to judge them
    /// against the game's.
    #[arg(long)]
    plain_colours: bool,
    /// Run one simulation tick for each frame drawn, however long drawing it takes, so an
    /// off-screen recording on a slow renderer shows every tick, slowed down.
    #[arg(long)]
    every_tick: bool,
    /// Host a co-op game: wait for player 2 on this UDP port (26450 if none is given).
    /// Implies --demo.
    #[arg(long, value_name = "PORT", num_args = 0..=1, default_missing_value = "26450",
          conflicts_with_all = ["join", "sync_test", "replay_input", "spectator"])]
    host: Option<u16>,
    /// Join a co-op game as player 2, by the host's join code or at HOST[:PORT]. Implies
    /// --demo.
    #[arg(long, value_name = "CODE|HOST[:PORT]", value_parser = coop::parse_join,
          conflicts_with_all = ["sync_test", "replay_input", "spectator"])]
    join: Option<coop::HostAddresses>,
    /// Play both co-op heroes here, rolling every tick back and simulating it again to
    /// check that rollback restores the game exactly. Implies --demo.
    #[arg(long, conflicts_with_all = ["replay_input", "spectator"])]
    sync_test: bool,
    /// In co-op, the ticks each player's input waits before it applies (default 2): more
    /// hides more of the connection's delay, but makes the controls feel later.
    #[arg(long, value_name = "TICKS")]
    input_delay: Option<usize>,
    /// How a game hosted here, from the command line or the menus, keeps the players'
    /// games alike: `rollback` (exact, two players) or `state-sync` (two to eight, and
    /// joining a game under way). Overrides the one saved in the settings, which the Co-op
    /// page changes; guests take the host's.
    #[arg(long, value_name = "MODEL", value_parser = parse_coop_model)]
    coop: Option<coop::CoopModel>,
    /// How many players a state-sync game hosted here takes, the host included: 2 to 8.
    /// Overrides the one saved in the settings.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u8).range(2..=8))]
    players: Option<u8>,
    /// When hosting, here or from the menus, don't ask the router to forward the port
    /// (PCP, NAT-PMP or UPnP): player 2 then reaches this machine by its code's other
    /// addresses, or a port forwarded by hand.
    #[arg(long)]
    no_port_mapping: bool,
}

fn parse_coop_model(name: &str) -> Result<coop::CoopModel, String> {
    coop::CoopModel::parse(name).ok_or_else(|| format!("{name:?} is not rollback or state-sync"))
}

fn parse_camera(name: &str) -> Result<rac_hero::CameraSetting, String> {
    camera::parse(name)
        .ok_or_else(|| format!("{name:?} is not third-person, lock-strafe or first-person"))
}

// Bevy's GPU buffers lay out mesh data with `size_of`, which matches the shaders only while
// `Vec4` is 16-byte aligned. glam's `scalar-math` feature (enabled by parry3d's
// `enhanced-determinism`) drops that alignment, and the renderer then fails validation
// whenever a render phase holds a single mesh, such as the demo's water.
const _: () = assert!(
    align_of::<bevy::math::Vec4>() == 16,
    "glam's `scalar-math` feature is on; Bevy's renderer needs 16-byte-aligned Vec4"
);

fn main() -> Result<AppExit> {
    #[cfg(windows)]
    attach_parent_console();
    let args = Args::parse();
    let paths = Paths::resolve(args.settings.clone())?;
    let settings = settings::load_or_create(&paths.settings_file);
    let replay = args
        .replay_input
        .as_ref()
        .map(|path| -> Result<InputRecording> {
            let bytes =
                std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
            InputRecording::from_bytes(&bytes)
                .with_context(|| format!("loading the input recording {}", path.display()))
        })
        .transpose()?;

    let (wgpu_settings, started_backend) = options::renderer_settings(settings.display.backend);
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Open Ratchet & Clank Engine".into(),
                    mode: settings.display.window_mode(),
                    resolution: settings.display.window_resolution(),
                    present_mode: settings.display.present_mode(),
                    ..default()
                }),
                ..default()
            })
            // Compile pipelines one at a time. With NVIDIA's 595.91.07 Linux driver,
            // Bevy's default parallel compilation makes the driver's shader compiler
            // fail ("NVVM compilation failed: 3"), losing the device and segfaulting
            // within a second of startup. Revisit when the driver or wgpu changes.
            .set(RenderPlugin {
                render_creation: wgpu_settings.into(),
                synchronous_pipeline_compilation: true,
                ..default()
            }),
    )
    // Saved settings go in before the plugins, which would otherwise use defaults.
    .insert_resource(settings.input)
    .insert_resource(settings.display)
    .insert_resource(started_backend)
    .insert_resource(menu::KeyNames::from_saved(&settings.key_names))
    .insert_resource(settings.sound)
    .add_plugins((
        rac_sim::SimPlugin,
        PlayerInputPlugin,
        rac_demo::DemoPlugin,
        FlowPlugin,
        MenuPlugin,
        OptionsPlugin,
    ))
    .insert_resource(rac_demo::DemoSettings {
        spectator: args.spectator,
        camera: args.camera.or_else(|| {
            let saved = settings.hero_camera.as_deref()?;
            let setting = camera::parse(saved);
            if setting.is_none() {
                warn!("the saved camera setting {saved:?} isn't one, so the game's applies");
            }
            setting
        }),
        ..Default::default()
    })
    .insert_resource(
        args.gun_level
            .map_or_else(rac_demo::DemoGunLevel::default, |level| {
                rac_demo::DemoGunLevel(level - 1)
            }),
    )
    .insert_resource(match args.guns.as_deref() {
        None | Some("uya") => rac_combat::Armory::uya(),
        Some("dl") => rac_combat::Armory::dl(),
        Some(other) => anyhow::bail!("{other:?} isn't a game with guns: uya or dl"),
    })
    .insert_resource(FlowOptions {
        skip_menu: args.demo
            || replay.is_some()
            || args.host.is_some()
            || args.join.is_some()
            || args.sync_test,
        record_to: args.record_input,
    })
    .add_plugins(coop::CoopPlugin)
    .insert_resource(match (args.host, args.join, args.sync_test) {
        (Some(port), ..) => coop::CoopChoice::Host(port),
        (_, Some(host), _) => coop::CoopChoice::Join(host.0),
        (.., true) => coop::CoopChoice::SyncTest,
        _ => coop::CoopChoice::Alone,
    });
    if args.no_port_mapping {
        app.insert_resource(coop::NoPortMapping);
    }
    app.insert_resource(coop::HostSettings {
        model: args.coop.unwrap_or(settings.coop.model),
        players: args.players.unwrap_or(settings.coop.players),
    });
    if let Some(delay) = args.input_delay {
        app.insert_resource(coop::CoopSettings(rac_net::SessionSettings {
            input_delay: delay,
            ..rac_net::SessionSettings::default()
        }));
    }
    if let Some(recording) = replay {
        app.insert_resource(InputSource::replay(recording));
    }
    let read = from_disc(&args.discs);
    let numbers = hero_numbers(read.uya_disc, read.dl_disc);
    info!("the hero moves by {}'s numbers", numbers.name);
    app.insert_resource(rac_hero::HeroTuning(numbers));
    if let Some(animations) = read.animations {
        app.insert_resource(animations);
    }
    if let Some(sounds) = read.gun_sounds {
        gun_sounds::add(&mut app, sounds);
    }
    app.insert_resource(hero_model::DiscModels(read.models))
        .insert_resource(gun_models::DiscGuns(read.guns))
        .insert_resource(shot_models::DiscShots(read.shots))
        .insert_resource(shot_models::DiscEffectModels(read.effect_models))
        .insert_resource(shot_models::DiscRopeModels(read.rope_models))
        .insert_resource(enemy_models::DiscEnemies(read.enemies))
        .insert_resource(read.hypershot)
        .insert_resource(read.effect_textures)
        .insert_resource(read.screen_parts)
        .insert_resource(read.vendor_art)
        .add_systems(
            bevy::prelude::Startup,
            (
                vendor_art::register_vendor_art,
                hero_model::register_disc_models,
                gun_models::register_disc_guns,
                shot_models::register_disc_shots,
                shot_models::register_disc_effect_models,
                shot_models::register_disc_rope_models,
                enemy_models::register_disc_enemies,
                hypershot_models::register_disc_hypershot,
            ),
        )
        // After the HUD has painted its placeholders.
        .add_systems(
            bevy::prelude::PostStartup,
            (
                fx_textures::register_disc_sight_images,
                fx_textures::register_disc_fx_images,
            ),
        );
    if let Some(model) = args.model.as_ref().or(settings.hero_model.as_ref()) {
        app.world_mut()
            .resource_mut::<rac_rig::RigModels>()
            .choose(model);
    }
    info!(
        "settings: {}; data: {}",
        paths.settings_file.display(),
        paths.data_dir.display()
    );
    app.insert_resource(paths);

    if let Some(frames) = args.exit_after_frames {
        app.insert_resource(ExitAfterFrames(frames))
            .add_systems(Update, exit_after_frames);
    }
    if args.plain_colours {
        app.add_systems(Update, plain_colours)
            .insert_resource(rac_demo::DemoGround((0.4, 0.31, 0.16)));
    }
    if args.every_tick {
        app.insert_resource(bevy::time::TimeUpdateStrategy::FixedTimesteps(1));
    }

    Ok(app.run())
}

/// Sends the log, `--help` and errors to the terminal the game was started from: a Windows
/// GUI program has no console of its own. Started from Explorer there is none, and debug
/// builds already have one, so it does nothing; it is built in them anyway so CI lints it.
#[cfg(windows)]
fn attach_parent_console() {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // SAFETY: it takes no pointers, and failing (no parent console, or one already
    // attached) leaves the process as it was.
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

/// What the user's discs give the hero.
#[derive(Default)]
struct FromDisc {
    animations: Option<rac_rig::RigAnimations>,
    models: Vec<hero_model::Imported>,
    guns: Vec<gun_models::DiscGun>,
    shots: Vec<shot_models::DiscShot>,
    effect_models: Vec<shot_models::DiscEffectModel>,
    rope_models: Vec<shot_models::DiscEffectModel>,
    enemies: Vec<enemy_models::DiscEnemy>,
    hypershot: hypershot_models::DiscHypershot,
    effect_textures: fx_textures::DiscEffectTextures,
    gun_sounds: Option<gun_sounds::DiscGunSounds>,
    /// The vendor's frame; empty for the demo's own.
    screen_parts: rac_demo::hud::VendorScreenParts,
    /// The vendor's screen's words, fonts, pictures and icons.
    vendor_art: vendor_art::DiscVendorArt,
    /// Whether a UYA or R&C3 disc was found, read or not.
    uya_disc: bool,
    /// Whether a DL or Gladiator disc was found, read or not.
    dl_disc: bool,
}

/// The hero's numbers by the discs found: DL's with only a DL or Gladiator disc, else
/// UYA's, the kit's default and the game the controller is built on. The options are
/// UYA's either way (PLAN.md D7).
fn hero_numbers(uya_disc: bool, dl_disc: bool) -> rac_hero::HeroProfile {
    if dl_disc && !uya_disc {
        rac_hero::HeroProfile::dl_numbers()
    } else {
        rac_hero::HeroProfile::uya()
    }
}

/// The hero's animations, models and guns from the user's discs in `folder`: from UYA his
/// animations, suits, multiplayer skins and guns with their sounds, from DL its skins.
fn from_disc(folder: &std::path::Path) -> FromDisc {
    let mut read = from_uya(folder);
    if let Some(skins) = from_dl(folder) {
        read.models.extend(skins);
        read.dl_disc = true;
    }
    read
}

/// The hero's animations, suits, multiplayer skins and guns, with the guns' sounds, from a
/// UYA NTSC-U or R&C3 PAL disc, if one is in `folder`.
fn from_uya(folder: &std::path::Path) -> FromDisc {
    let Some((path, disc)) = discs::find_any(folder, &discs::UYA) else {
        info!(
            "no UYA NTSC-U or R&C3 PAL disc in {}: the hero's animation is procedural",
            folder.display()
        );
        return FromDisc::default();
    };
    FromDisc {
        uya_disc: true,
        ..read_uya(&path, disc)
    }
}

/// What [`from_uya`] reads, from `disc` at `path`.
fn read_uya(path: &std::path::Path, mut disc: discs::DiscImage) -> FromDisc {
    let read = rac_formats::level::Core::read_uya(&mut disc, hero_anims::LEVEL)
        .and_then(|core| core.hero().map(|hero| (core, hero)));
    let (core, hero) = match read {
        Ok(read) => read,
        Err(error) => {
            warn!("couldn't read the hero from {}: {error}", path.display());
            return FromDisc::default();
        }
    };
    let animations = match hero_anims::rig_animations(&hero) {
        Ok(mut animations) => {
            info!(
                "the hero's animations: {} moves from {}",
                animations.clips.len(),
                path.display()
            );
            match hero_anims::back_animations(&core) {
                Ok(back) => animations.back = Some(back),
                Err(error) => warn!("Clank and the heli-pack in {}: {error}", path.display()),
            }
            match hero_anims::wrench_animations(&core) {
                Ok(wrench) => animations.wrench = Some(wrench),
                Err(error) => warn!("the wrench's swings in {}: {error}", path.display()),
            }
            match hero_anims::hold_animations(&core, &hero) {
                Ok(hold) => animations.hold = Some(hold),
                Err(error) => warn!("the arms holding a gun in {}: {error}", path.display()),
            }
            Some(animations)
        }
        Err(error) => {
            warn!("the hero's skeleton in {}: {error}", path.display());
            None
        }
    };
    let suits = [hero_model::SUITS, hero_model::MP_SKINS].concat();
    let read = hero_model::import(&mut disc, &core, &hero, &suits);
    let models = imported(&suits, read, path);
    let effects = core.fx_textures().unwrap_or_else(|error| {
        warn!(
            "couldn't read the effect textures from {}: {error}",
            path.display()
        );
        Vec::new()
    });
    let particles = core
        .particle_textures()
        .and_then(|textures| Ok((textures, core.header.particle_lists()?)))
        .unwrap_or_else(|error| {
            warn!(
                "couldn't read the particle textures from {}: {error}",
                path.display()
            );
            Default::default()
        });
    let effect_textures = fx_textures::DiscEffectTextures {
        effects,
        particles: particles.0,
        particle_lists: particles.1,
    };
    let screen_parts = match rac_formats::hw3d::Hw3d::read_uya(&mut disc) {
        Ok(hw3d) => screen_parts::screen_parts(&hw3d),
        Err(error) => {
            warn!(
                "couldn't read the screen meshes from {}: {error}",
                path.display()
            );
            Default::default()
        }
    };
    let (vendor_art, problems) = vendor_art::read(&mut disc);
    for problem in problems {
        warn!("couldn't read {problem} from {}", path.display());
    }
    let gun_sounds = match gun_sounds::import(&mut disc, &core, hero_anims::LEVEL) {
        Ok(sounds) => Some(sounds),
        Err(error) => {
            warn!(
                "couldn't read the guns' sounds from {}: {error}",
                path.display()
            );
            None
        }
    };
    let mut shots = Vec::new();
    for (shot, row) in shot_models::import(&core)
        .into_iter()
        .zip(shot_models::UYA_SHOT_CLASSES)
    {
        match shot {
            Ok(shot) => shots.push(shot),
            Err(error) => warn!(
                "couldn't read shot class {:#x} from {}: {error}",
                row.class,
                path.display()
            ),
        }
    }
    let mut effect_models = Vec::new();
    for (model, class) in shot_models::import_effects(&core)
        .into_iter()
        .zip(shot_models::UYA_EFFECT_CLASSES)
    {
        match model {
            Ok(model) => effect_models.push(model),
            Err(error) => warn!(
                "couldn't read effect class {class:#x} from {}: {error}",
                path.display()
            ),
        }
    }
    let mut rope_models = Vec::new();
    for (model, class) in shot_models::import_rope(&core)
        .into_iter()
        .zip(shot_models::UYA_ROPE_CLASSES)
    {
        match model {
            Ok(model) => rope_models.push(model),
            Err(error) => warn!(
                "couldn't read the whip's link class {class:#x} from {}: {error}",
                path.display()
            ),
        }
    }
    let mut enemies = Vec::new();
    for level in enemy_models::levels() {
        // Veldin's core is read already; another level's only for its enemies.
        let other = (level != hero_anims::LEVEL)
            .then(|| rac_formats::level::Core::read_uya(&mut disc, level));
        let core = match &other {
            None => &core,
            Some(Ok(other)) => other,
            Some(Err(error)) => {
                warn!(
                    "couldn't read level {level}'s enemies from {}: {error}",
                    path.display()
                );
                continue;
            }
        };
        for (kind, class, enemy) in enemy_models::import(core, level) {
            match enemy {
                Ok(enemy) => enemies.push(enemy),
                Err(error) => warn!(
                    "couldn't read the {kind:?}'s class {class:#x} from {}: {error}",
                    path.display()
                ),
            }
        }
    }
    let hypershot = hypershot(&mut disc, &core, &hero, path);
    FromDisc {
        animations,
        models,
        hypershot,
        guns: guns(&mut disc, &core, &hero, path),
        shots,
        effect_models,
        rope_models,
        enemies,
        effect_textures,
        gun_sounds,
        screen_parts,
        vendor_art,
        ..FromDisc::default()
    }
}

/// The Hypershot's models from a UYA disc: its gadget from `core` (Veldin's), its
/// targets from the Phoenix's, with a warning for each that wasn't read.
fn hypershot(
    disc: &mut impl rac_formats::DiscReader,
    core: &rac_formats::level::Core,
    hero: &rac_formats::moby::MobyClass,
    path: &std::path::Path,
) -> hypershot_models::DiscHypershot {
    use hypershot_models as h;
    let warned = |what: &str, error: &dyn std::fmt::Display| {
        warn!(
            "couldn't read the Hypershot's {what} from {}: {error}",
            path.display()
        );
    };
    let mut read = h::DiscHypershot {
        gadget: h::import_gadget(core, hero)
            .map_err(|error| warned("gadget", &error))
            .ok(),
        ..Default::default()
    };
    match rac_formats::level::Core::read_uya(disc, h::TARGETS_LEVEL) {
        Ok(phoenix) => {
            read.swing_target = h::import_part(&phoenix, h::SWING_TARGET)
                .map_err(|error| warned("swing target", &error))
                .ok();
            read.pull_target = h::import_part(&phoenix, h::PULL_TARGET)
                .map_err(|error| warned("pull target", &error))
                .ok();
        }
        Err(error) => warned("targets' level", &error),
    }
    read
}

/// The guns' models from a UYA disc, with a warning for each that wasn't read.
fn guns(
    disc: &mut impl rac_formats::DiscReader,
    core: &rac_formats::level::Core,
    hero: &rac_formats::moby::MobyClass,
    path: &std::path::Path,
) -> Vec<gun_models::DiscGun> {
    let read = match gun_models::import(disc, core, hero) {
        Ok(read) => read,
        Err(error) => {
            warn!("couldn't read the guns from {}: {error}", path.display());
            return Vec::new();
        }
    };
    let mut guns = Vec::new();
    for (model, gun) in gun_models::UYA_GUN_MODELS.iter().zip(read) {
        match gun {
            Ok(gun) => guns.push(gun),
            Err(error) => warn!(
                "couldn't read gun {:#x}'s model from V{} from {}: {error}",
                model.item,
                model.level + 1,
                path.display()
            ),
        }
    }
    guns
}

/// The skins from a DL NTSC-U or Gladiator PAL disc, if one is in `folder`. Both hold the
/// same skins, so one is enough.
fn from_dl(folder: &std::path::Path) -> Option<Vec<hero_model::Imported>> {
    let (path, mut disc) = discs::find_any(folder, &discs::DL)?;
    let skins = hero_model::import_dl(&mut disc, hero_model::DL_SUITS);
    Some(imported(hero_model::DL_SUITS, skins, &path))
}

/// The models of `suits` that were read, with a warning for each that wasn't.
fn imported(
    suits: &[hero_model::Suit],
    read: Result<
        Vec<Result<hero_model::Imported, hero_model::ImportError>>,
        hero_model::ImportError,
    >,
    path: &std::path::Path,
) -> Vec<hero_model::Imported> {
    let read = match read {
        Ok(read) => read,
        Err(error) => {
            warn!(
                "couldn't read the hero's models from {}: {error}",
                path.display()
            );
            return Vec::new();
        }
    };
    let mut models = Vec::new();
    for (suit, model) in suits.iter().zip(read) {
        match model {
            Ok(model) => models.push(model),
            Err(error) => warn!(
                "couldn't read the model \"{}\" from {}: {error}",
                suit.name,
                path.display()
            ),
        }
    }
    models
}

#[derive(Resource)]
struct ExitAfterFrames(u32);

fn plain_colours(
    mut cameras: bevy::prelude::Query<
        &mut bevy::core_pipeline::tonemapping::Tonemapping,
        bevy::prelude::Added<bevy::prelude::Camera3d>,
    >,
) {
    for mut tonemapping in &mut cameras {
        *tonemapping = bevy::core_pipeline::tonemapping::Tonemapping::ReinhardLuminance;
    }
}

fn exit_after_frames(
    limit: Res<ExitAfterFrames>,
    frames: Res<FrameCount>,
    mut exit: MessageWriter<AppExit>,
) {
    if frames.0 >= limit.0 {
        exit.write(AppExit::Success);
    }
}

/// Reads the real discs: `OPENRAC_SOURCE_DIR` names the folder of the user's disc images.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hero_takes_deadlockeds_numbers_only_from_a_dl_disc_alone() {
        use rac_hero::HeroProfile;
        assert_eq!(hero_numbers(false, true), HeroProfile::dl_numbers());
        assert_eq!(hero_numbers(true, true), HeroProfile::uya());
        assert_eq!(hero_numbers(true, false), HeroProfile::uya());
        assert_eq!(hero_numbers(false, false), HeroProfile::uya());
    }
}

#[cfg(test)]
mod disc_tests {
    use super::*;

    /// R&C3 PAL gives the hero all that UYA NTSC-U gives, value for value
    /// (`disc-layout.md`, "R&C3 PAL beside UYA"); the guns' sounds are compared in
    /// `gun_sounds`.
    #[test]
    #[ignore = "needs game discs"]
    fn rac3_pal_gives_what_uya_ntsc_gives() {
        let folder = std::env::var("OPENRAC_SOURCE_DIR").expect("set OPENRAC_SOURCE_DIR");
        let read = |release| {
            let (path, disc) =
                discs::find(std::path::Path::new(&folder), release).expect("the disc");
            read_uya(&path, disc)
        };
        let ntsc = read(discs::Release::UyaNtsc);
        let pal = read(discs::Release::Rac3Pal);
        // Everything is read, so nothing passes by being missing from both.
        assert!(ntsc.animations.is_some() && pal.gun_sounds.is_some());
        let suits = hero_model::SUITS.len() + hero_model::MP_SKINS.len();
        assert_eq!(ntsc.models.len(), suits);
        assert_eq!(ntsc.guns.len(), gun_models::UYA_GUN_MODELS.len());
        assert_eq!(ntsc.shots.len(), shot_models::UYA_SHOT_CLASSES.len());
        assert_eq!(
            ntsc.effect_models.len(),
            shot_models::UYA_EFFECT_CLASSES.len()
        );
        assert_eq!(ntsc.rope_models.len(), shot_models::UYA_ROPE_CLASSES.len());
        assert_eq!(ntsc.enemies.len(), enemy_models::UYA_ENEMY_CLASSES.len());
        assert!(ntsc.enemies == pal.enemies, "the enemies' models differ");
        assert!(!ntsc.effect_textures.effects.is_empty());
        // Not `assert_eq!`: a difference would print every vertex of both.
        assert!(ntsc.animations == pal.animations, "the animations differ");
        assert_eq!(ntsc.models.len(), pal.models.len());
        for (ntsc, pal) in ntsc.models.iter().zip(&pal.models) {
            assert!(ntsc == pal, "the model \"{}\" differs", ntsc.data.name);
        }
        assert!(ntsc.guns == pal.guns, "the guns' models differ");
        assert!(ntsc.shots == pal.shots, "the shots' models differ");
        assert!(
            ntsc.effect_models == pal.effect_models,
            "the effects' models differ"
        );
        assert!(
            ntsc.rope_models == pal.rope_models,
            "the whip's links differ"
        );
        let (ntsc, pal) = (&ntsc.effect_textures, &pal.effect_textures);
        assert!(ntsc.effects == pal.effects, "the effect textures differ");
        assert!(
            ntsc.particles == pal.particles,
            "the particle textures differ"
        );
        assert_eq!(ntsc.particle_lists, pal.particle_lists);
    }
}
