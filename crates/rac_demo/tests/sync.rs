//! The whole demo under state-sync co-op (PLAN.md P1.21, `docs/netcode.md`, "State
//! sync"): a host for three and two guests on a network 2 steps slow, each guest spawning
//! the level as player 2 of two and spawning it again for the slot the host gives it, as
//! the app does. The demo runs as the app has it, HUD, rig and effects included, without
//! a window or a renderer.

use bevy::{
    asset::AssetPlugin, ecs::system::RunSystemOnce, mesh::skinning::SkinnedMeshInverseBindposes,
    prelude::*, time::TimeUpdateStrategy,
};
use rac_combat::{Armory, Crate, CrateKind, Destroyed, Hitpoints};
use rac_demo::{
    DemoGunLevel, DemoPlugin, DemoSettings, Enemy, EnemyBody, hero_spawn, respawn_demo, spawn_demo,
};
use rac_hero::{Health, Hero, HeroBody, HeroProfile, HeroTuning};
use rac_input::{LocalPlayer, PlayerInput, PlayerInputs};
use rac_link::{Answer, Host, Joiner, Link, MemoryNet, Terms};
use rac_rig::RigLook;
use rac_sim::{SimId, SimPlugin, SimTransform, TICK_HZ};
use rac_sync::{Authority, Owned, SyncSession, SyncSettings, start_sync};
use std::{net::SocketAddr, time::Duration, time::Instant};

/// A peer's demo, spawned for `players` heroes with this machine's in `local`.
fn demo_app(local: usize, players: usize) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default()))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_asset::<Image>()
        .init_asset::<SkinnedMeshInverseBindposes>()
        .init_resource::<UiScale>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / TICK_HZ,
        )))
        .add_plugins((SimPlugin, DemoPlugin))
        .init_resource::<PlayerInputs>()
        .insert_resource(HeroTuning(HeroProfile::uya()))
        .insert_resource(Armory::uya())
        .insert_resource(DemoGunLevel(2))
        .insert_resource(DemoSettings {
            players,
            ..default()
        })
        .insert_resource(LocalPlayer(local));
    app.update(); // Startup, and starts the clock.
    app.world_mut().run_system_once(spawn_demo).unwrap();
    app
}

fn address(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

fn terms() -> Terms {
    Terms {
        build: "test".into(),
        rules: 1,
    }
}

/// What each player does: walks its own way.
fn walk(slot: usize) -> PlayerInput {
    let ways = [
        [0, 127],
        [127, 0],
        [-127, 0],
        [0, -127],
        [90, 90],
        [-90, 90],
        [90, -90],
        [-90, -90],
    ];
    PlayerInput {
        move_stick: ways[slot % ways.len()],
        ..default()
    }
}

/// One update of every peer, each with its player's input, then a step of the network.
fn step(net: &MemoryNet, peers: &mut [App], moving: bool) {
    for app in peers.iter_mut() {
        let slot = app.world().resource::<LocalPlayer>().0;
        let input = if moving {
            walk(slot)
        } else {
            PlayerInput::default()
        };
        app.world_mut().resource_mut::<PlayerInputs>().0[slot] = input;
        app.update();
    }
    net.advance();
}

/// A guest at `port` joins the running game, as `openrac`'s co-op does: spawned as player
/// 2 of two, then again for the host's slot.
fn join(net: &MemoryNet, peers: &mut Vec<App>, port: u16) {
    let link = Link::new(net.endpoint(address(port)));
    let mut joiner = Joiner::new(link.clone(), address(7000), terms(), Vec::new());
    let mut guest = demo_app(1, 2);
    let start = Instant::now();
    let agreed = loop {
        assert!(start.elapsed() < Duration::from_secs(30), "no welcome");
        if let Some(answer) = joiner.poll(Instant::now()) {
            let Answer::Welcomed(agreed) = answer else {
                panic!("refused: {answer:?}");
            };
            break agreed;
        }
        step(net, peers, true);
    };
    if (agreed.slot, agreed.players) != (1, 2) {
        guest.world_mut().resource_mut::<LocalPlayer>().0 = agreed.slot;
        guest.world_mut().resource_mut::<DemoSettings>().players = agreed.players;
        respawn_demo(guest.world_mut());
    }
    let session = SyncSession::guest(link, &agreed, SyncSettings::default()).unwrap();
    start_sync(guest.world_mut(), session);
    peers.push(guest);
}

fn heroes(app: &mut App) -> Vec<(usize, Vec3, u32)> {
    let mut query = app.world_mut().query::<(&Hero, &SimTransform, &Health)>();
    let mut heroes: Vec<_> = query
        .iter(app.world())
        .map(|(hero, transform, health)| (hero.player, transform.translation, health.current))
        .collect();
    heroes.sort_by_key(|(player, ..)| *player);
    heroes
}

#[test]
fn three_players_play_the_demo_by_state_sync() {
    let net = MemoryNet::new(2, 0.0, 31);
    let link = Link::new(net.endpoint(address(7000)));
    let handshake = Host::new(link.clone(), terms(), Vec::new()).with_players(3);
    let mut host = demo_app(0, 3);
    start_sync(
        host.world_mut(),
        SyncSession::host(link, handshake, &[], SyncSettings::default()),
    );
    let mut peers = vec![host];
    for _ in 0..20 {
        step(&net, &mut peers, true);
    }
    // The second joins a game under way, as player 2; the third as player 3, spawning
    // the level again for three.
    join(&net, &mut peers, 7001);
    join(&net, &mut peers, 7002);
    assert_eq!(peers[2].world().resource::<LocalPlayer>().0, 2);
    for _ in 0..60 {
        step(&net, &mut peers, true);
    }
    // The host's hero is hurt on the host alone; the others hear of it.
    let mut query = peers[0].world_mut().query::<(&Hero, &mut Health)>();
    for (hero, mut health) in query.iter_mut(peers[0].world_mut()) {
        if hero.player == 0 {
            health.current = 2;
        }
    }
    for _ in 0..30 {
        step(&net, &mut peers, false);
    }

    let seen: Vec<_> = peers.iter_mut().map(heroes).collect();
    assert_eq!(seen[0].len(), 3);
    for slot in 0..3 {
        let own = seen[slot][slot];
        let start = hero_spawn(slot);
        assert!(own.1.distance(start) > 1.0, "player {slot} didn't move");
        for (peer, heroes) in seen.iter().enumerate() {
            assert_eq!(heroes[slot], own, "player {slot}'s hero on peer {peer}");
        }
    }
    assert_eq!(seen[1][0].2, 2);
    for app in &mut peers {
        assert_eq!(
            app.world().resource::<SyncSession>().present_slots(),
            [0, 1, 2]
        );
        let world = app.world_mut();
        // Every enemy is the nearest player's, and the dummies and crates the host's.
        let mut enemies = world.query_filtered::<&Authority, With<Enemy>>();
        let enemies: Vec<Authority> = enemies.iter(world).copied().collect();
        assert!(!enemies.is_empty());
        assert!(enemies.iter().all(|kind| *kind == Authority::Nearest));
        let mut targets =
            world.query_filtered::<(&Authority, Has<Owned>), (With<Hitpoints>, Without<Enemy>)>();
        let is_host = world.resource::<SyncSession>().is_host();
        assert!(
            targets
                .iter(world)
                .all(|(kind, owned)| *kind == Authority::Host && owned == is_host)
        );
    }
}

/// The numbers of the bolt crates standing on this peer, in order.
fn bolt_crates(app: &mut App) -> Vec<u32> {
    let mut query = app.world_mut().query::<(&SimId, &Crate)>();
    let mut crates: Vec<u32> = query
        .iter(app.world())
        .filter(|(_, kind)| kind.0 == CrateKind::Bolts)
        .map(|(id, _)| id.get())
        .collect();
    crates.sort();
    crates
}

/// Breaks this peer's crate numbered `id`, as its player's wrench would.
fn break_crate(app: &mut App, id: u32) {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &SimId)>();
    let target = query
        .iter(world)
        .find(|(_, of)| of.get() == id)
        .map(|(entity, _)| entity)
        .unwrap();
    let player = world.resource::<LocalPlayer>().0;
    world.write_message(Destroyed {
        target,
        player,
        weapon: None,
    });
}

/// A crate broken on one peer is gone on every peer, and on those who join after.
#[test]
fn a_crate_broken_on_any_peer_is_gone_on_every_peer() {
    let net = MemoryNet::new(2, 0.0, 41);
    let link = Link::new(net.endpoint(address(7000)));
    let handshake = Host::new(link.clone(), terms(), Vec::new()).with_players(3);
    let mut host = demo_app(0, 3);
    start_sync(
        host.world_mut(),
        SyncSession::host(link, handshake, &[], SyncSettings::default()),
    );
    let crates = bolt_crates(&mut host);
    assert!(crates.len() >= 2);
    let mut peers = vec![host];
    for _ in 0..5 {
        step(&net, &mut peers, false);
    }
    // The host breaks one before anyone joins.
    break_crate(&mut peers[0], crates[0]);
    for _ in 0..5 {
        step(&net, &mut peers, false);
    }
    assert_eq!(bolt_crates(&mut peers[0]), crates[1..]);
    join(&net, &mut peers, 7001);
    for _ in 0..60 {
        step(&net, &mut peers, false);
    }
    assert_eq!(bolt_crates(&mut peers[1]), crates[1..]);
    // A guest breaks the host's next: it goes on the host, and the next player to join
    // sees neither.
    break_crate(&mut peers[1], crates[1]);
    for _ in 0..30 {
        step(&net, &mut peers, false);
    }
    join(&net, &mut peers, 7002);
    for _ in 0..60 {
        step(&net, &mut peers, false);
    }
    for (peer, app) in peers.iter_mut().enumerate() {
        assert_eq!(bolt_crates(app), crates[2..], "peer {peer}");
    }
}

/// Enemies leave be the heroes of players not yet playing, who stand hidden at their
/// starts: a hero put beside an enemy is gone for outside a session, and not by a host
/// waiting for his player.
#[test]
fn enemies_leave_absent_players_heroes_be() {
    for hosting in [false, true] {
        let net = MemoryNet::new(2, 0.0, 43);
        let mut app = demo_app(0, 3);
        if hosting {
            let link = Link::new(net.endpoint(address(7000)));
            let handshake = Host::new(link.clone(), terms(), Vec::new()).with_players(3);
            start_sync(
                app.world_mut(),
                SyncSession::host(link, handshake, &[], SyncSettings::default()),
            );
        }
        let mut targets = Vec::new();
        for _ in 0..30 {
            let world = app.world_mut();
            let mut enemies = world.query::<(&SimId, &EnemyBody)>();
            let beside = enemies
                .iter(world)
                .min_by_key(|(id, _)| **id)
                .map(|(_, body)| body.0.position + Vec3::X * 1.5)
                .unwrap();
            let mut heroes = world.query::<(&Hero, &mut HeroBody)>();
            for (hero, mut body) in heroes.iter_mut(world) {
                if hero.player == 1 {
                    body.0.position = beside;
                }
            }
            app.update();
            net.advance();
            let world = app.world_mut();
            let mut enemies = world.query::<&EnemyBody>();
            targets.extend(enemies.iter(world).filter_map(|body| body.0.target));
        }
        assert_eq!(targets.contains(&1), !hosting, "hosting {hosting}");
    }
}

/// A host for eight and seven guests joining one after another, each spawning the level
/// again for eight: every peer sees every hero where his player put him, in his own
/// colours, and the host's upload, which carries every guest's state to the six others,
/// stays within what a home connection sends.
#[test]
fn eight_players_play_the_demo_by_state_sync() {
    let net = MemoryNet::new(2, 0.0, 37);
    let link = Link::new(net.endpoint(address(7000)));
    let handshake = Host::new(link.clone(), terms(), Vec::new()).with_players(8);
    let mut host = demo_app(0, 8);
    start_sync(
        host.world_mut(),
        SyncSession::host(link, handshake, &[], SyncSettings::default()),
    );
    let mut peers = vec![host];
    for guest in 1..8 {
        join(&net, &mut peers, 7000 + guest);
    }
    for _ in 0..30 {
        step(&net, &mut peers, true);
    }
    // A second of everyone walking, as the host's upload.
    let before = peers[0].world().resource::<SyncSession>().bytes_sent();
    for _ in 0..60 {
        step(&net, &mut peers, true);
    }
    let upload = peers[0].world().resource::<SyncSession>().bytes_sent() - before;
    println!("the host for eight sent {} kB in a second", upload / 1000);
    assert!(
        upload < 2_000_000,
        "the host sent {upload} bytes in a second"
    );
    for _ in 0..30 {
        step(&net, &mut peers, false);
    }

    // Each copy has run a tick of its own since the owner's last update, which may round
    // differently in the last bits.
    let seen: Vec<_> = peers.iter_mut().map(heroes).collect();
    for slot in 0..8 {
        let own = seen[slot][slot];
        assert!(
            own.1.distance(hero_spawn(slot)) > 1.0,
            "player {slot} didn't move"
        );
        for (peer, heroes) in seen.iter().enumerate() {
            let (player, at, health) = heroes[slot];
            assert_eq!(
                (player, health),
                (own.0, own.2),
                "player {slot} on peer {peer}"
            );
            assert!(
                at.distance(own.1) < 1e-3,
                "player {slot}'s hero on peer {peer}"
            );
        }
    }
    for app in &mut peers {
        assert_eq!(
            app.world().resource::<SyncSession>().present_slots(),
            (0..8).collect::<Vec<u8>>()
        );
        let mut looks = app.world_mut().query::<(&Hero, &RigLook)>();
        for (hero, look) in looks.iter(app.world()) {
            assert_eq!(*look, RigLook::for_player(hero.player));
        }
    }
}
