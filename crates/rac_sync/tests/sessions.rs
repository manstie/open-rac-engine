//! State-sync sessions on a small simulation: heroes steered by their players, and things
//! that only their owner changes, so a peer that shows the owner's value took it from the
//! network. Peers talk over a memory network that delivers each packet a few steps late.

use bevy::{app::FixedMain, prelude::*};
use rac_input::{PlayerInput, PlayerInputs};
use rac_link::{Answer, Host, Joiner, Link, MemoryNet, Refusal, Terms};
use rac_sim::{RetireExt, SimId, SimPlugin, SimSet, SimTransform};
use rac_sync::{
    Authority, Avatar, Owned, SyncApp, SyncEvent, SyncPlugin, SyncSession, SyncSettings, start_sync,
};
use serde::{Deserialize, Serialize};
use std::{net::SocketAddr, time::Instant};

/// Counts up on its owner's peer only.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Count(u32);

/// Whether owners count this tick.
#[derive(Resource)]
struct Counting(bool);

/// What every player does at each tick, by its slot: set by the test.
#[derive(Resource, Default)]
struct Script(Vec<PlayerInput>);

const LATENCY: u64 = 2;

fn walk(inputs: Res<PlayerInputs>, mut heroes: Query<(&Avatar, &mut SimTransform)>) {
    for (avatar, mut transform) in &mut heroes {
        let input = inputs.get(usize::from(avatar.0));
        transform.translation += input.move_vector().extend(0.0) * 0.1;
    }
}

/// Only the owner counts: a system gated on `Owned`, as simulation code that mustn't run
/// twice for one thing would be.
fn count(counting: Res<Counting>, mut things: Query<&mut Count, With<Owned>>) {
    if counting.0 {
        for mut count in &mut things {
            count.0 += 1;
        }
    }
}

/// A peer's app: `players` heroes ten units apart along x, a thing of the host's, and one
/// of whoever is nearest at x = 2, near the host's hero.
fn app(players: u8) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, SimPlugin, SyncPlugin))
        .init_resource::<PlayerInputs>()
        .init_resource::<Script>()
        .insert_resource(Counting(true))
        .sync_component::<Count>()
        .add_systems(
            FixedUpdate,
            (walk.in_set(SimSet::World), count.in_set(SimSet::World)),
        );
    for slot in 0..players {
        app.world_mut().spawn((
            Avatar(slot),
            Authority::Player(slot),
            SimTransform::from_xyz(f32::from(slot) * 10.0, 0.0, 0.0),
        ));
    }
    app.world_mut().spawn((Authority::Host, Count(0)));
    app.world_mut().spawn((
        Authority::Nearest,
        Count(0),
        SimTransform::from_xyz(2.0, 0.0, 0.0),
    ));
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

fn settings() -> SyncSettings {
    SyncSettings {
        timeout_ticks: 30,
        join_timeout_ticks: 90,
        ..SyncSettings::default()
    }
}

fn session(app: &App) -> &SyncSession {
    app.world().resource::<SyncSession>()
}

/// One tick on every peer in `running`, each with its player's input from the script,
/// then the network moves on a step.
fn step(net: &MemoryNet, peers: &mut [App], running: &[bool]) {
    for (app, _) in peers.iter_mut().zip(running).filter(|(_, run)| **run) {
        let slot = usize::from(session(app).slot());
        let input = app
            .world()
            .resource::<Script>()
            .0
            .get(slot)
            .copied()
            .unwrap_or_default();
        app.world_mut().resource_mut::<PlayerInputs>().0[slot] = input;
        app.world_mut().run_schedule(FixedMain);
    }
    net.advance();
}

fn steps(net: &MemoryNet, peers: &mut [App], count: usize) {
    let running = vec![true; peers.len()];
    for _ in 0..count {
        step(net, peers, &running);
    }
}

/// Sets every peer's script for `slot`.
fn steer(peers: &mut [App], slot: usize, input: PlayerInput) {
    for app in peers {
        let mut script = app.world_mut().resource_mut::<Script>();
        if script.0.len() <= slot {
            script.0.resize(slot + 1, PlayerInput::default());
        }
        script.0[slot] = input;
    }
}

/// A host for `players` on `net`, its session started.
fn hosted(net: &MemoryNet, players: usize) -> App {
    let link = Link::new(net.endpoint(address(7000)));
    let handshake = Host::new(link.clone(), terms(), vec![]).with_players(players);
    let mut host = app(players as u8);
    start_sync(
        host.world_mut(),
        SyncSession::host(link, handshake, &[], settings()),
    );
    host
}

/// A joiner at `port` saying hello to the host while the game runs; its answer.
fn join(net: &MemoryNet, peers: &mut [App], port: u16) -> (Link, Answer) {
    let link = Link::new(net.endpoint(address(port)));
    let mut joiner = Joiner::new(link.clone(), address(7000), terms(), vec![]);
    for _ in 0..100 {
        if let Some(answer) = joiner.poll(Instant::now()) {
            return (link, answer);
        }
        steps(net, peers, 1);
    }
    panic!("no answer from the host");
}

/// Joins a game while it runs, and adds the guest to `peers`.
fn joined(net: &MemoryNet, peers: &mut Vec<App>, port: u16) {
    let (link, answer) = join(net, peers, port);
    let Answer::Welcomed(agreed) = answer else {
        panic!("refused: {answer:?}");
    };
    let mut guest = app(agreed.players as u8);
    start_sync(
        guest.world_mut(),
        SyncSession::guest(link, &agreed, settings()).unwrap(),
    );
    peers.push(guest);
}

fn hero_at(app: &mut App, slot: u8) -> Vec3 {
    app.world_mut()
        .query::<(&Avatar, &SimTransform)>()
        .iter(app.world())
        .find(|(avatar, _)| avatar.0 == slot)
        .map(|(_, transform)| transform.translation)
        .unwrap()
}

/// The thing of `authority`'s count, and whether this peer owns it.
fn thing(app: &mut App, authority: Authority) -> (u32, bool) {
    app.world_mut()
        .query::<(&Authority, &Count, Has<Owned>)>()
        .iter(app.world())
        .find(|(of, ..)| **of == authority)
        .map(|(_, count, owned)| (count.0, owned))
        .unwrap()
}

fn events(app: &App) -> Vec<SyncEvent> {
    app.world()
        .resource::<Messages<SyncEvent>>()
        .iter_current_update_messages()
        .copied()
        .collect()
}

fn walking(x: i8) -> PlayerInput {
    PlayerInput {
        move_stick: [x, 0],
        ..default()
    }
}

#[test]
fn three_players_see_each_others_heroes_through_the_host() {
    let net = MemoryNet::new(LATENCY, 0.0, 1);
    let mut peers = vec![hosted(&net, 3)];
    joined(&net, &mut peers, 7001);
    // The third joins a game already under way.
    steer(&mut peers, 0, walking(127));
    steer(&mut peers, 1, walking(-127));
    steps(&net, &mut peers, 50);
    joined(&net, &mut peers, 7002);
    steer(&mut peers, 2, walking(64));
    steps(&net, &mut peers, 50);
    for slot in 0..3 {
        steer(&mut peers, slot, PlayerInput::default());
    }
    steps(&net, &mut peers, 10);

    for app in &peers {
        assert_eq!(session(app).present_slots(), [0, 1, 2]);
    }
    for slot in 0..3 {
        let own = hero_at(&mut peers[usize::from(slot)], slot);
        assert_ne!(own.x, f32::from(slot) * 10.0, "player {slot} didn't move");
        for app in &mut peers {
            // Guests see each other's heroes by the host's relay alone.
            assert_eq!(hero_at(app, slot), own, "player {slot}'s hero");
        }
    }
    // The host's thing counts on the host alone; the guests show its count a few steps
    // late.
    let (counted, owned) = thing(&mut peers[0], Authority::Host);
    assert!(owned);
    for guest in &mut peers[1..] {
        let (shown, owned) = thing(guest, Authority::Host);
        assert!(!owned);
        assert!(
            (counted - 2 * LATENCY as u32 - 2..=counted).contains(&shown),
            "{shown} of {counted}"
        );
    }
    // A game for three refuses a fourth.
    let (_, answer) = join(&net, &mut peers, 7003);
    assert_eq!(answer, Answer::Refused(Refusal::Full));
}

#[test]
fn the_nearest_player_owns_a_thing_and_it_changes_hands() {
    let net = MemoryNet::new(LATENCY, 0.0, 2);
    let mut peers = vec![hosted(&net, 2)];
    joined(&net, &mut peers, 7001);
    steps(&net, &mut peers, 5);
    // The thing at x = 2 is the host's, whose hero is at 0; the guest's is at 10.
    assert!(thing(&mut peers[0], Authority::Nearest).1);
    assert!(!thing(&mut peers[1], Authority::Nearest).1);

    // The guest walks to x = 2.5, nearer than the host's hero, and stops.
    steer(&mut peers, 1, walking(-127));
    steps(&net, &mut peers, 75);
    steer(&mut peers, 1, PlayerInput::default());
    steps(&net, &mut peers, 10);
    assert!(!thing(&mut peers[0], Authority::Nearest).1);
    assert!(thing(&mut peers[1], Authority::Nearest).1);

    // Now the guest counts it, and the host shows the guest's count.
    let before = thing(&mut peers[1], Authority::Nearest).0;
    steps(&net, &mut peers, 20);
    let (counted, _) = thing(&mut peers[1], Authority::Nearest);
    assert!(counted >= before + 20);
    for app in &mut peers {
        app.insert_resource(Counting(false));
    }
    steps(&net, &mut peers, 10);
    assert_eq!(
        thing(&mut peers[0], Authority::Nearest).0,
        thing(&mut peers[1], Authority::Nearest).0
    );
}

#[test]
fn a_silent_guest_is_dropped_and_its_hero_passes_to_the_host() {
    let net = MemoryNet::new(LATENCY, 0.0, 3);
    let mut peers = vec![hosted(&net, 3)];
    joined(&net, &mut peers, 7001);
    joined(&net, &mut peers, 7002);
    steps(&net, &mut peers, 10);
    // The guest in slot 1 stops.
    for _ in 0..settings().timeout_ticks + 40 {
        step(&net, &mut peers, &[true, false, true]);
    }
    assert!(events(&peers[0]).contains(&SyncEvent::Left(1)));
    assert_eq!(session(&peers[0]).present_slots(), [0, 2]);
    // The other guest hears it from the host's roster.
    assert_eq!(session(&peers[2]).present_slots(), [0, 2]);
    let mut slot_1_owned = peers[0].world_mut().query::<(&Authority, Has<Owned>)>();
    assert!(
        slot_1_owned
            .iter(peers[0].world())
            .any(|(authority, owned)| *authority == Authority::Player(1) && owned)
    );
}

#[test]
fn a_guest_that_loses_the_host_plays_on_alone() {
    let net = MemoryNet::new(LATENCY, 0.0, 4);
    let mut peers = vec![hosted(&net, 2)];
    joined(&net, &mut peers, 7001);
    steps(&net, &mut peers, 10);
    for _ in 0..settings().timeout_ticks + 10 {
        step(&net, &mut peers, &[false, true]);
    }
    let guest = &mut peers[1];
    assert!(events(guest).contains(&SyncEvent::HostLost));
    assert_eq!(session(guest).present_slots(), [1]);
    let mut owned = guest
        .world_mut()
        .query_filtered::<Has<Owned>, With<Authority>>();
    assert!(owned.iter(guest.world()).all(|owned| owned));
}

#[test]
fn more_than_a_packet_of_state_arrives_in_several() {
    let net = MemoryNet::new(LATENCY, 0.0, 5);
    let mut peers = vec![hosted(&net, 2)];
    for count in 0..400 {
        peers[0]
            .world_mut()
            .spawn((Authority::Host, Count(count), SimTransform::default()));
    }
    joined(&net, &mut peers, 7001);
    for _ in 0..400 {
        peers[1]
            .world_mut()
            .spawn((Authority::Host, Count(0), SimTransform::default()));
    }
    steps(&net, &mut peers, 10);
    for app in &mut peers {
        app.insert_resource(Counting(false));
    }
    steps(&net, &mut peers, 10);
    let counts = |app: &mut App| -> Vec<u32> {
        let mut query = app.world_mut().query::<(&rac_sim::SimId, &Count)>();
        let mut counts: Vec<_> = query
            .iter(app.world())
            .map(|(id, count)| (*id, count.0))
            .collect();
        counts.sort();
        counts.into_iter().map(|(_, count)| count).collect()
    };
    let (host, guest) = (counts(&mut peers[0]), counts(&mut peers[1]));
    assert_eq!(host.len(), 402);
    assert_eq!(host, guest);
}

#[test]
fn a_thing_whose_number_names_another_kind_of_thing_here_is_left_alone() {
    let net = MemoryNet::new(LATENCY, 0.0, 6);
    let mut peers = vec![hosted(&net, 2)];
    // The same number on each peer, but the host's thing is its own and the guest's the
    // nearest player's: numbers given during play may differ like this.
    peers[0]
        .world_mut()
        .spawn((Authority::Host, Count(100), SimTransform::default()));
    joined(&net, &mut peers, 7001);
    peers[1].world_mut().spawn((
        Authority::Nearest,
        Count(0),
        SimTransform::from_xyz(-50.0, 0.0, 0.0),
    ));
    steps(&net, &mut peers, 20);
    let [host, guest] = &mut peers[..] else {
        unreachable!()
    };
    assert!(thing_at(host, Authority::Host, 1) > 100);
    // The host's hero is nearest, so the guest's copy is the host's, but the host sends
    // no `Nearest` thing of that number.
    let mut nearest = guest
        .world_mut()
        .query::<(&Authority, &Count, &SimTransform, Has<Owned>)>();
    let (_, count, transform, owned) = nearest
        .iter(guest.world())
        .find(|(authority, _, transform, _)| {
            **authority == Authority::Nearest && transform.translation.x < -10.0
        })
        .unwrap();
    assert!(!owned);
    assert_eq!((count.0, transform.translation.x), (0, -50.0));

    // Nor is it retired when the host's thing of that number is.
    let id = guest_numbered(guest, Authority::Nearest, -10.0);
    let gone = numbered(host, id);
    host.world_mut().commands().entity(gone).retire();
    host.world_mut().flush();
    steps(
        &net,
        &mut peers,
        2 * LATENCY as usize + settings().gone_grace_ticks as usize + 5,
    );
    assert!(things(&mut peers[1], Authority::Nearest) == 2);
}

/// The number of the guest's `authority` thing beyond `x` (to the left).
fn guest_numbered(app: &mut App, authority: Authority, x: f32) -> u32 {
    let mut query = app
        .world_mut()
        .query::<(&SimId, &Authority, &SimTransform)>();
    query
        .iter(app.world())
        .find(|(_, of, transform)| **of == authority && transform.translation.x < x)
        .map(|(id, ..)| id.get())
        .unwrap()
}

/// The entity numbered `id`.
fn numbered(app: &mut App, id: u32) -> Entity {
    let mut query = app.world_mut().query::<(Entity, &SimId)>();
    query
        .iter(app.world())
        .find(|(_, of)| of.get() == id)
        .map(|(entity, _)| entity)
        .unwrap()
}

/// How many things of `authority` stand here.
fn things(app: &mut App, authority: Authority) -> usize {
    let mut query = app.world_mut().query::<&Authority>();
    query
        .iter(app.world())
        .filter(|of| **of == authority)
        .count()
}

/// Retires this peer's first thing of `authority`, as its simulation would.
fn retire(app: &mut App, authority: Authority) {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Authority)>();
    let entity = query
        .iter(world)
        .find(|(_, of)| **of == authority)
        .map(|(entity, _)| entity)
        .unwrap();
    world.commands().entity(entity).retire();
    world.flush();
}

#[test]
fn a_thing_retired_on_any_peer_goes_on_every_peer_and_for_who_joins_later() {
    let net = MemoryNet::new(LATENCY, 0.0, 8);
    let mut peers = vec![hosted(&net, 3)];
    joined(&net, &mut peers, 7001);
    steps(&net, &mut peers, 10);
    let grace = settings().gone_grace_ticks as usize;

    // The host retires its own thing: the guest keeps its copy through the grace, in
    // which its own simulation might have retired it too, then retires it.
    retire(&mut peers[0], Authority::Host);
    steps(&net, &mut peers, LATENCY as usize + 2);
    assert_eq!(things(&mut peers[1], Authority::Host), 1);
    steps(&net, &mut peers, grace);
    assert_eq!(things(&mut peers[1], Authority::Host), 0);

    // The guest retires what the host owns, the thing beside the host's hero: it goes
    // there too, whoever owns it.
    assert!(!thing(&mut peers[1], Authority::Nearest).1);
    retire(&mut peers[1], Authority::Nearest);
    steps(&net, &mut peers, LATENCY as usize + grace + 2);
    assert_eq!(things(&mut peers[0], Authority::Nearest), 0);

    // A player joining now never sees either: the host's list reaches it with the roster.
    joined(&net, &mut peers, 7002);
    steps(
        &net,
        &mut peers,
        settings().roster_every as usize + grace + 2 * LATENCY as usize + 2,
    );
    let joiner = &mut peers[2];
    assert_eq!(things(joiner, Authority::Host), 0);
    assert_eq!(things(joiner, Authority::Nearest), 0);
    for slot in 0..3 {
        assert_eq!(things(joiner, Authority::Player(slot)), 1);
    }
}

/// The count of the `index`th thing of `authority`, in spawn order.
fn thing_at(app: &mut App, authority: Authority, index: usize) -> u32 {
    let mut query = app
        .world_mut()
        .query::<(&rac_sim::SimId, &Authority, &Count)>();
    let mut things: Vec<_> = query
        .iter(app.world())
        .filter(|(_, of, _)| **of == authority)
        .map(|(id, _, count)| (*id, count.0))
        .collect();
    things.sort();
    things[index].1
}

#[test]
fn a_guest_slow_to_start_is_given_the_joins_grace() {
    let net = MemoryNet::new(LATENCY, 0.0, 7);
    let mut peers = vec![hosted(&net, 2)];
    joined(&net, &mut peers, 7001);
    // The guest's first tick comes late, as when its app spawns the level again: longer
    // than a silence is allowed, within the join's grace.
    for _ in 0..settings().timeout_ticks + 30 {
        step(&net, &mut peers, &[true, false]);
    }
    assert_eq!(session(&peers[0]).present_slots(), [0, 1]);
    steps(&net, &mut peers, 10);
    assert!(!events(&peers[0]).contains(&SyncEvent::Left(1)));
    assert_eq!(session(&peers[1]).present_slots(), [0, 1]);
    // Once heard from, the usual silence drops it.
    for _ in 0..settings().timeout_ticks + 10 {
        step(&net, &mut peers, &[true, false]);
    }
    assert!(events(&peers[0]).contains(&SyncEvent::Left(1)));
}

/// A thing far from every hero is sent every `far_every` ticks, one near every tick (the
/// host's thing without a place counts as near).
#[test]
fn a_thing_far_from_every_hero_is_sent_less_often() {
    let net = MemoryNet::new(LATENCY, 0.0, 8);
    let mut peers = vec![hosted(&net, 2)];
    let far = SimTransform::from_xyz(200.0, 0.0, 0.0);
    peers[0].world_mut().spawn((Authority::Host, Count(0), far));
    joined(&net, &mut peers, 7001);
    peers[1].world_mut().spawn((Authority::Host, Count(0), far));
    steps(&net, &mut peers, 20);
    let seen = |app: &mut App| -> (u32, u32) {
        let mut query = app
            .world_mut()
            .query::<(&Authority, &Count, Option<&SimTransform>)>();
        let mut near = 0;
        let mut far = 0;
        for (authority, count, transform) in query.iter(app.world()) {
            if *authority != Authority::Host {
                continue;
            }
            match transform {
                Some(_) => far = count.0,
                None => near = count.0,
            }
        }
        (near, far)
    };
    let every = settings().far_every as u32;
    let mut was = seen(&mut peers[1]);
    let (mut near_changes, mut far_changes) = (0, 0);
    for _ in 0..60 {
        steps(&net, &mut peers, 1);
        let now = seen(&mut peers[1]);
        if now.0 != was.0 {
            assert_eq!(now.0, was.0 + 1);
            near_changes += 1;
        }
        if now.1 != was.1 {
            assert_eq!(now.1, was.1 + every, "{was:?} to {now:?}");
            far_changes += 1;
        }
        was = now;
    }
    assert_eq!(near_changes, 60);
    assert_eq!(far_changes, 60 / every);
}
