//! Direct-IP co-op in the demo (PLAN.md P1.18, P1.21): hosting, joining, and a local sync
//! test. The host chooses the model ([`HostSettings`]), which the guests take from its
//! welcome:
//!
//! - **Rollback**, for two: the level spawns with both heroes and waits at its first tick
//!   while the peers shake hands (`rac_link::handshake`); then a `rac_net::Session` runs
//!   the ticks. The host is player 1, the guest player 2.
//! - **State sync**, for two to eight: the host plays at once, and guests join while it
//!   does, each into the next slot; a `rac_sync::SyncSession` sends each peer's state
//!   and relays it through the host (`rac_demo`'s `sync` says who owns what). A guest
//!   spawns the level for player 2 of two, and spawns it again if the host's welcome
//!   says otherwise.
//!
//! The guests also play by the host's hero numbers (PLAN.md D7, P1.20), which the welcome
//! names ([`Numbers`]), so players with different discs can play together: a guest whose
//! own differ takes the host's and spawns the level again before it plays.
//!
//! The game clock keeps running behind the pause menu during a session, since the others
//! play on.
//!
//! Meanwhile each side learns where it can be reached, by IPv4 and IPv6, and shows it as a
//! join code (D8), copied to the clipboard: the guest joins by the host's code or address.
//! The host asks its router to forward its port (PCP, NAT-PMP or UPnP); where it won't,
//! the host pastes the guest's code (Ctrl+V) to punch through its NAT to it.

use bevy::{
    app::FixedMainScheduleOrder, clipboard::Clipboard, ecs::schedule::InternedScheduleLabel,
    prelude::*,
};
use rac_demo::DemoSettings;
use rac_hero::{FollowCamera, HeroProfile, HeroTuning};
use rac_input::{LocalPlayer, MAX_PLAYERS, PlayerInput, PlayerInputs};
use rac_net::{
    Answer, Host, Joiner, Link, NetPlugin, Session, SessionEvent, SessionSettings, SessionStatus,
    Terms, UdpLink,
    code::{JoinCode, MOST_ADDRESSES, local_address},
    device_input, end_session,
    portmap::{self, Mapping, Unmapped},
    start_session,
    stun::{self, StunQuery},
};
use rac_sim::{SimSet, StateHasher};
use rac_sync::{SyncEvent, SyncSession, SyncSettings, end_sync, start_sync};
use serde::{Deserialize, Serialize};
use std::{
    net::{SocketAddr, ToSocketAddrs},
    thread::JoinHandle,
    time::Instant,
};

use crate::{
    camera,
    flow::{AppState, Pause},
};

/// The port a host listens on unless told otherwise.
pub const DEFAULT_PORT: u16 = 26450;

/// How co-op keeps the players' games alike: the host's choice (PLAN.md §5, 2026-11-26).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CoopModel {
    /// Every peer simulates everything from everyone's input (`rac_net`): exact, but each
    /// waits on the slowest. Two players so far.
    #[default]
    Rollback,
    /// Each thing's owner sends its state (`rac_sync`): two to eight players, and joining a
    /// game under way.
    StateSync,
}

impl CoopModel {
    pub const ALL: [CoopModel; 2] = [CoopModel::Rollback, CoopModel::StateSync];

    /// Its name on the command line and in the settings file.
    pub fn name(self) -> &'static str {
        match self {
            CoopModel::Rollback => "rollback",
            CoopModel::StateSync => "state-sync",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CoopModel::Rollback => "Rollback",
            CoopModel::StateSync => "State sync",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|model| model.name() == name)
    }

    /// Its byte in the host's welcome.
    fn code(self) -> u8 {
        self as u8
    }

    fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|model| model.code() == code)
    }
}

/// The host's co-op settings, saved in the settings file and chosen on the Co-op page.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HostSettings {
    pub model: CoopModel,
    /// Players the game takes, the host included: 2 to `MAX_PLAYERS`. Rollback takes two
    /// whatever this says, until it relays a guest's input to the others (P1.21).
    pub players: u8,
}

impl Default for HostSettings {
    fn default() -> Self {
        Self {
            model: CoopModel::Rollback,
            players: 2,
        }
    }
}

impl HostSettings {
    /// The most players rollback takes so far.
    pub const ROLLBACK_PLAYERS: usize = 2;

    /// The players a game hosted now takes.
    pub fn players(&self) -> usize {
        match self.model {
            CoopModel::Rollback => Self::ROLLBACK_PLAYERS,
            CoopModel::StateSync => usize::from(self.players).clamp(2, MAX_PLAYERS),
        }
    }
}

/// How this run plays: alone, or with someone.
#[derive(Resource, Debug, Clone, PartialEq, Eq, Default)]
pub enum CoopChoice {
    #[default]
    Alone,
    /// Wait for a guest on this port.
    Host(u16),
    /// Join the host at any of these addresses: one given, or those in its join code.
    Join(Vec<SocketAddr>),
    /// Both heroes on this machine, with every tick rolled back and run again to check
    /// the simulation restores exactly (`rac_net::Session::sync_test`).
    SyncTest,
}

impl CoopChoice {
    /// The player slot this machine plays, and how many heroes the level has. A guest
    /// takes player 2 of two until the host's welcome says otherwise.
    pub fn slots(&self, host: &HostSettings) -> (usize, usize) {
        match self {
            CoopChoice::Alone => (0, 1),
            CoopChoice::Host(_) => (0, host.players()),
            CoopChoice::SyncTest => (0, 2),
            CoopChoice::Join(_) => (1, 2),
        }
    }
}

/// The addresses a host may be reached at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostAddresses(pub Vec<SocketAddr>);

/// Parses a host's join code, or its address as [`parse_address`] does.
pub fn parse_join(text: &str) -> Result<HostAddresses, String> {
    match JoinCode::decode(text) {
        Ok(code) => Ok(HostAddresses(code.0)),
        Err(error) => parse_address(text)
            .map(|address| HostAddresses(vec![address]))
            .map_err(|address| format!("{address}, nor a join code ({error})")),
    }
}

/// Parses `host:port` or `host`, which takes [`DEFAULT_PORT`].
pub fn parse_address(text: &str) -> Result<SocketAddr, String> {
    let with_port = if text
        .rsplit_once(':')
        .is_some_and(|(_, port)| port.parse::<u16>().is_ok())
        && !text.ends_with(']')
    {
        text.to_owned()
    } else {
        format!("{text}:{DEFAULT_PORT}")
    };
    with_port
        .to_socket_addrs()
        .map_err(|error| format!("{text:?}: {error}"))?
        .next()
        .ok_or_else(|| format!("{text:?} has no address"))
}

/// How the session behaves, from the command line.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct CoopSettings(pub SessionSettings);

/// The host doesn't ask its router to forward its port.
#[derive(Resource, Debug, Clone, Copy)]
pub struct NoPortMapping;

/// The handshake under way.
#[derive(Resource)]
enum Connecting {
    Host { host: Host, link: Link },
    Join { joiner: Joiner, link: Link },
}

/// The schedules a tick runs, taken from Bevy's fixed loop while the peers shake hands, so
/// the level waits at its first tick for the session to run it.
#[derive(Resource)]
struct HeldTicks(Vec<InternedScheduleLabel>);

fn hold_ticks(world: &mut World) {
    let labels = std::mem::take(&mut world.resource_mut::<FixedMainScheduleOrder>().labels);
    world.insert_resource(HeldTicks(labels));
}

fn release_ticks(world: &mut World) {
    if let Some(HeldTicks(labels)) = world.remove_resource::<HeldTicks>() {
        world.resource_mut::<FixedMainScheduleOrder>().labels = labels;
    }
}

fn paused(world: &World) -> bool {
    world
        .get_resource::<State<Pause>>()
        .is_some_and(|pause| *pause.get() == Pause::Paused)
}

/// The local player's input, neutral while the pause menu is open: the session plays on
/// behind it, and the menu's keys mustn't move the hero.
fn coop_input(world: &mut World, player: usize) -> PlayerInput {
    let input = device_input(world, player);
    if paused(world) {
        PlayerInput::default()
    } else {
        input
    }
}

/// [`coop_input`]'s rule in a state-sync game, whose local input comes from the devices
/// as when playing alone: neutral behind the pause menu.
fn quiet_while_paused(world: &mut World) {
    if !paused(world) {
        return;
    }
    let local = world.resource::<LocalPlayer>().0;
    if let Some(input) = world.resource_mut::<PlayerInputs>().0.get_mut(local) {
        *input = PlayerInput::default();
    }
}

/// The line shown at the top of the screen while there is something to say.
#[derive(Component)]
struct StatusLine;

pub struct CoopPlugin;

impl Plugin for CoopPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(NetPlugin)
            .init_resource::<CoopChoice>()
            .init_resource::<CoopSettings>()
            .init_resource::<HostSettings>()
            .add_systems(
                FixedUpdate,
                quiet_while_paused
                    .after(SimSet::Input)
                    .before(SimSet::World)
                    .run_if(resource_exists::<SyncSession>),
            )
            .add_systems(
                OnEnter(AppState::InGame),
                (
                    choose_slots.before(rac_demo::spawn_demo),
                    begin.after(rac_demo::spawn_demo),
                ),
            )
            .add_systems(OnExit(AppState::InGame), leave)
            .add_systems(Last, unmap_on_exit.run_if(resource_exists::<PortMapping>))
            // At the frame's start: a guest may spawn the level again as it connects, and
            // no system's commands for the old level's entities may be pending by then.
            .add_systems(First, connect.run_if(in_state(AppState::InGame)))
            .add_systems(
                Update,
                (
                    follow_mapping.run_if(resource_exists::<PortMapping>),
                    (learn_code, swap_codes).run_if(resource_exists::<Reach>),
                    follow_session,
                    show_status,
                )
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// Which hero is this machine's, and how many there are, before the level spawns.
fn choose_slots(
    choice: Res<CoopChoice>,
    host: Res<HostSettings>,
    mut local: ResMut<LocalPlayer>,
    mut demo: ResMut<DemoSettings>,
) {
    let (slot, players) = choice.slots(&host);
    local.0 = slot;
    demo.players = players;
}

/// The hero numbers the app plays by, as the welcome names them: UYA's, or Deadlocked's
/// with UYA's options, by the discs found (`hero_numbers` in `main.rs`). Any others (a
/// profile of the player's own) have no name, and must be the same on both sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Numbers {
    Uya,
    Deadlocked,
}

impl Numbers {
    /// Which these are, if they are one of the app's.
    fn of(profile: &HeroProfile) -> Option<Self> {
        [Self::Uya, Self::Deadlocked]
            .into_iter()
            .find(|numbers| numbers.profile() == *profile)
    }

    fn profile(self) -> HeroProfile {
        match self {
            Self::Uya => HeroProfile::uya(),
            Self::Deadlocked => HeroProfile::dl_numbers(),
        }
    }

    /// The setup's byte for `numbers`; [`NO_NUMBERS`] for none of the app's.
    fn code(numbers: Option<Self>) -> u8 {
        match numbers {
            Some(Self::Uya) => 0,
            Some(Self::Deadlocked) => 1,
            None => NO_NUMBERS,
        }
    }

    fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Uya),
            1 => Some(Self::Deadlocked),
            _ => None,
        }
    }
}

const NO_NUMBERS: u8 = 0xFF;

/// What both peers must agree on: the build, and every setting that changes the
/// simulation. The hero's numbers count only when they aren't one of the app's
/// ([`Numbers`]), which a guest takes from the host instead.
fn terms(tuning: &HeroTuning, armory: &rac_combat::Armory, level: rac_demo::DemoGunLevel) -> Terms {
    let mut hasher = StateHasher::default();
    if Numbers::of(&tuning.0).is_none() {
        let profile = ron::to_string(&tuning.0).unwrap_or_default();
        std::hash::Hasher::write(&mut hasher, profile.as_bytes());
    }
    let guns = ron::to_string(armory).unwrap_or_default();
    std::hash::Hasher::write(&mut hasher, guns.as_bytes());
    std::hash::Hasher::write(&mut hasher, &[level.0]);
    Terms {
        build: format!("openrac {}", env!("CARGO_PKG_VERSION")),
        rules: hasher.finish128() as u64,
    }
}

/// The local player's choices the other peers need: their camera setting, and, from the
/// host, the co-op model and the hero numbers, which the guests take.
fn setup(demo: &DemoSettings, model: CoopModel, tuning: &HeroTuning) -> Vec<u8> {
    vec![
        camera::code(demo.camera),
        model.code(),
        Numbers::code(Numbers::of(&tuning.0)),
    ]
}

/// A guest takes the host's hero numbers, if its welcome names them and they aren't the
/// guest's own; then the level must be spawned again.
fn take_hosts_numbers(world: &mut World, agreed: &rac_net::Agreed) -> bool {
    let Some(numbers) = agreed
        .peer_setup
        .get(2)
        .copied()
        .and_then(Numbers::from_code)
    else {
        return false;
    };
    let profile = numbers.profile();
    if world.resource::<HeroTuning>().0 == profile {
        return false;
    }
    info!("the hero moves by the host's numbers, {}'s", profile.name);
    world.insert_resource(HeroTuning(profile));
    true
}

/// Starts the sync test, or the handshake, once the level has spawned.
fn begin(world: &mut World) {
    let choice = world.resource::<CoopChoice>().clone();
    if choice == CoopChoice::Alone {
        return;
    }
    if choice == CoopChoice::SyncTest {
        match Session::sync_test(2, 7) {
            Ok(session) => {
                info!("sync test: every tick is rolled back 7 ticks and run again");
                start_session(world, session.with_local_input(coop_input));
            }
            Err(error) => error!("couldn't start the sync test: {error}"),
        }
        return;
    }
    let terms = terms(
        world.resource::<HeroTuning>(),
        world.resource::<rac_combat::Armory>(),
        *world.resource::<rac_demo::DemoGunLevel>(),
    );
    let host_settings = *world.resource::<HostSettings>();
    let setup = setup(
        world.resource::<DemoSettings>(),
        host_settings.model,
        world.resource::<HeroTuning>(),
    );
    // IPv6 as well where this machine has a way to the IPv6 internet.
    let ipv6 = local_address(0, true).is_some();
    let port = match choice {
        CoopChoice::Host(port) => port,
        _ => 0,
    };
    let udp = match UdpLink::bind_both(port, ipv6) {
        Ok(udp) => udp,
        Err(error) => {
            error!("couldn't open UDP port {port}: {error}; playing alone");
            return;
        }
    };
    let bound = udp.local_addrs();
    let link = Link::new(udp);
    world.insert_resource(Reach::new(link.clone(), &bound));
    let connecting = match choice {
        CoopChoice::Host(port) => {
            let players = host_settings.players();
            let local =
                local_address(port, false).filter(|_| !world.contains_resource::<NoPortMapping>());
            world.insert_resource(match local {
                Some(local) => {
                    PortMapping::Asking(std::thread::spawn(move || portmap::map_port(local)))
                }
                None => PortMapping::Unmapped,
            });
            let host = Host::new(link.clone(), terms, setup).with_players(players);
            if host_settings.model == CoopModel::StateSync {
                // The host plays at once; guests join while it does.
                info!("hosting {players} players by state sync on UDP port {port}");
                start_sync(
                    world,
                    SyncSession::host(link, host, &[], SyncSettings::default()),
                );
                return;
            }
            info!("hosting on UDP port {port}: waiting for player 2");
            Connecting::Host { host, link }
        }
        CoopChoice::Join(hosts) => {
            // Only the families this machine has a socket for.
            let (hosts, unreachable): (Vec<_>, Vec<_>) = hosts
                .into_iter()
                .partition(|host| bound.iter().any(|bound| bound.is_ipv6() == host.is_ipv6()));
            if !unreachable.is_empty() {
                info!("this machine can't reach {unreachable:?}");
            }
            info!("joining the host at {hosts:?}");
            Connecting::Join {
                joiner: Joiner::to_any(link.clone(), hosts, terms, setup),
                link,
            }
        }
        _ => return,
    };
    world.insert_resource(connecting);
    hold_ticks(world);
}

/// Polls the handshake, and starts the session once both sides agree.
fn connect(world: &mut World) {
    let Some(mut connecting) = world.remove_resource::<Connecting>() else {
        return;
    };
    let agreed = match &mut connecting {
        Connecting::Host { host, .. } => host.poll(),
        Connecting::Join { joiner, .. } => match joiner.poll(Instant::now()) {
            Some(Answer::Welcomed(agreed)) => Some(agreed),
            Some(Answer::Refused(refusal)) => {
                error!("the host refused: {refusal}; playing alone");
                world.insert_resource(Refused(refusal.to_string()));
                world.remove_resource::<Reach>();
                release_ticks(world);
                return;
            }
            None => None,
        },
    };
    let Some(agreed) = agreed else {
        world.insert_resource(connecting);
        return;
    };
    // The host's model, which a guest takes.
    let model = agreed
        .peer_setup
        .get(1)
        .and_then(|&code| CoopModel::from_code(code))
        .unwrap_or_default();
    if model == CoopModel::StateSync
        && let Connecting::Join { link, .. } = connecting
    {
        join_by_state_sync(world, link, &agreed);
        return;
    }
    let expected = world.resource::<LocalPlayer>().0;
    if agreed.slot != expected {
        error!(
            "the session gave this machine slot {}, not {expected}",
            agreed.slot
        );
        return;
    }
    // The other player's camera, as they chose it.
    others_camera(world, &agreed);
    if matches!(connecting, Connecting::Join { .. }) && take_hosts_numbers(world, &agreed) {
        rac_demo::respawn_demo(world);
    }
    let settings = world.resource::<CoopSettings>().0;
    let (link, host) = match connecting {
        Connecting::Host { host, link } => (link, Some(host)),
        Connecting::Join { link, .. } => (link, None),
    };
    // The codes are swapped; they aren't needed again, nor copied over the clipboard.
    world.remove_resource::<Reach>();
    release_ticks(world);
    match Session::p2p(link, &agreed, host, settings) {
        Ok(session) => {
            info!("playing with {} as player {}", agreed.peer, agreed.slot + 1);
            start_session(world, session.with_local_input(coop_input));
        }
        Err(error) => error!("couldn't start the session: {error}; playing alone"),
    }
}

/// The other players' camera, as the host chose it: the guests don't hear each other's.
fn others_camera(world: &mut World, agreed: &rac_net::Agreed) {
    let others = agreed
        .peer_setup
        .first()
        .and_then(|&code| camera::from_code(code))
        .unwrap_or(None);
    world.resource_mut::<DemoSettings>().others_camera = others;
    let local = world.resource::<LocalPlayer>().0;
    let mut cameras = world.query::<&mut FollowCamera>();
    for mut camera in cameras.iter_mut(world) {
        if camera.player != local {
            camera.setting = others;
        }
    }
}

/// A guest welcomed into a state-sync game: it spawns the level again if the host's slot
/// for it or its number of players isn't the two it spawned for, then plays.
fn join_by_state_sync(world: &mut World, link: Link, agreed: &rac_net::Agreed) {
    let players = agreed.players.min(MAX_PLAYERS);
    let spawned = (
        world.resource::<LocalPlayer>().0,
        world.resource::<DemoSettings>().players,
    );
    others_camera(world, agreed);
    let numbers_taken = take_hosts_numbers(world, agreed);
    if spawned != (agreed.slot, players) || numbers_taken {
        world.resource_mut::<LocalPlayer>().0 = agreed.slot;
        world.resource_mut::<DemoSettings>().players = players;
        rac_demo::respawn_demo(world);
    }
    world.remove_resource::<Reach>();
    release_ticks(world);
    match SyncSession::guest(link, agreed, SyncSettings::default()) {
        Ok(session) => {
            info!(
                "playing by state sync as player {} of {players}",
                agreed.slot + 1
            );
            start_sync(world, session);
        }
        Err(error) => error!("couldn't join: {error}; playing alone"),
    }
}

/// The host turned this machine away; the level is played alone.
#[derive(Resource)]
struct Refused(String);

/// Where this machine can be reached, for its join code: its addresses on its own network,
/// and the public ones STUN servers see the session's sockets at (`rac_net::stun`), IPv4's
/// and IPv6's.
#[derive(Resource)]
struct Reach {
    link: Link,
    local: Vec<SocketAddr>,
    /// The STUN servers' addresses, looked up off the frame loop.
    servers: Option<JoinHandle<Vec<SocketAddr>>>,
    query: Option<StunQuery>,
    code: Option<String>,
    /// The router forwards the host's port, so the guest needs only the host's code.
    forwarded: bool,
    /// What became of the last code pasted, for the status line.
    pasted: Option<String>,
}

/// The host's port on its router (`rac_net::portmap`), asked for off the frame loop, and
/// given back on leaving the level. It outlives the handshake, so a mapping made after
/// the guest arrived by another way is still removed.
#[derive(Resource)]
enum PortMapping {
    Asking(JoinHandle<Result<Mapping, Unmapped>>),
    Mapped(Mapping),
    Unmapped,
}

fn follow_mapping(mut mapping: ResMut<PortMapping>) {
    if !matches!(&*mapping, PortMapping::Asking(handle) if handle.is_finished()) {
        return;
    }
    let PortMapping::Asking(handle) = std::mem::replace(&mut *mapping, PortMapping::Unmapped)
    else {
        return;
    };
    match handle.join() {
        Ok(Ok(mapped)) => {
            info!(
                "the router at {} forwards UDP from {} ({})",
                mapped.router(),
                mapped.external(),
                mapped.protocol()
            );
            *mapping = PortMapping::Mapped(mapped);
        }
        Ok(Err(error)) => info!("the port isn't forwarded: {error}"),
        Err(_) => warn!("asking the router to forward the port failed"),
    }
}

/// Gives the router's port back, waiting for the router.
fn unmap(mapping: PortMapping) {
    let mapped = match mapping {
        PortMapping::Asking(handle) => handle.join().ok().and_then(Result::ok),
        PortMapping::Mapped(mapped) => Some(mapped),
        PortMapping::Unmapped => None,
    };
    if let Some(mapped) = mapped
        && let Err(error) = mapped.remove()
    {
        warn!("the router kept forwarding the port: {error}");
    }
}

/// Quitting from the level gives the port back before the process ends, or the router
/// would forward it until its lease ran out.
fn unmap_on_exit(mut exits: MessageReader<AppExit>, mut commands: Commands) {
    if exits.read().next().is_some() {
        commands.queue(|world: &mut World| {
            if let Some(mapping) = world.remove_resource::<PortMapping>() {
                unmap(mapping);
            }
        });
    }
}

impl Reach {
    /// For a link whose sockets are bound at `bound`.
    fn new(link: Link, bound: &[SocketAddr]) -> Self {
        let families: Vec<bool> = bound.iter().map(SocketAddr::is_ipv6).collect();
        Self {
            link,
            local: bound
                .iter()
                .filter_map(|bound| local_address(bound.port(), bound.is_ipv6()))
                .collect(),
            servers: Some(std::thread::spawn(move || {
                let mut servers = stun::resolve(stun::SERVERS);
                servers.retain(|server| families.contains(&server.is_ipv6()));
                servers
            })),
            query: None,
            code: None,
            forwarded: false,
            pasted: None,
        }
    }
}

/// Asks the STUN servers for this machine's public addresses, and waits for the host's
/// port mapping, then makes its join code and copies it to the clipboard: the mapped
/// address first, then the public IPv4 and IPv6 ones, then its own on its network, which
/// is enough on a LAN.
fn learn_code(
    mut reach: ResMut<Reach>,
    mapping: Option<Res<PortMapping>>,
    clipboard: Option<ResMut<Clipboard>>,
) {
    if reach.code.is_some() {
        return;
    }
    if reach.servers.as_ref().is_some_and(JoinHandle::is_finished)
        && let Some(servers) = reach.servers.take()
    {
        reach.query = Some(StunQuery::new(servers.join().unwrap_or_default()));
    }
    let Reach {
        link, query, local, ..
    } = &mut *reach;
    let Some(query) = query.as_mut() else {
        return;
    };
    let now = Instant::now();
    let public = query.poll(link, now).to_vec();
    if !query.done(now) {
        return;
    }
    let mapped = match mapping.as_deref() {
        Some(PortMapping::Asking(_)) => return,
        Some(PortMapping::Mapped(mapped)) => Some(mapped.external()),
        _ => None,
    };
    let mut addresses: Vec<SocketAddr> = Vec::new();
    for address in mapped
        .into_iter()
        .chain(public)
        .chain(local.iter().copied())
    {
        if !addresses.contains(&address) {
            addresses.push(address);
        }
    }
    reach.forwarded = mapped.is_some();
    if addresses.is_empty() {
        warn!("this machine's address isn't known, so it has no join code");
        reach.code = Some(String::new());
        return;
    }
    // The last, a second local address, is the least needed.
    addresses.truncate(MOST_ADDRESSES);
    let code = JoinCode(addresses.clone()).encode();
    info!("your join code is {code}, for {addresses:?}");
    if let Some(mut clipboard) = clipboard
        && let Err(error) = clipboard.set_text(code.clone())
    {
        warn!("couldn't copy the join code: {error}");
    }
    reach.code = Some(code);
}

/// Ctrl+V takes the other player's join code from the clipboard: a host punches through
/// its NAT to the guest's addresses. Ctrl+C copies this machine's code again.
fn swap_codes(
    keys: Res<ButtonInput<KeyCode>>,
    clipboard: Option<ResMut<Clipboard>>,
    mut reach: ResMut<Reach>,
    mut connecting: Option<ResMut<Connecting>>,
    mut sync: Option<ResMut<SyncSession>>,
) {
    // Let go in the same frame still counts: a quick press can come in one frame.
    let ctrls = [KeyCode::ControlLeft, KeyCode::ControlRight];
    let ctrl = keys.any_pressed(ctrls) || keys.any_just_released(ctrls);
    let (Some(mut clipboard), true) = (clipboard, ctrl) else {
        return;
    };
    if keys.just_pressed(KeyCode::KeyC)
        && let Some(code) = reach.code.clone().filter(|code| !code.is_empty())
        && let Err(error) = clipboard.set_text(code)
    {
        warn!("couldn't copy the join code: {error}");
    }
    if !keys.just_pressed(KeyCode::KeyV) {
        return;
    }
    let Some(Ok(text)) = clipboard.fetch_text().poll_result() else {
        reach.pasted = Some("The clipboard holds no text".to_owned());
        return;
    };
    let code = match JoinCode::decode(text.trim()) {
        Ok(code) => code,
        Err(error) => {
            reach.pasted = Some(format!("That isn't a join code: {error}"));
            return;
        }
    };
    if Some(text.trim()) == reach.code.as_deref() {
        reach.pasted = Some("That is your own code: paste the other player's".to_owned());
        return;
    }
    match (connecting.as_deref_mut(), sync.as_deref_mut()) {
        (Some(Connecting::Host { host, .. }), _) => {
            info!("punching through to player 2 at {:?}", code.0);
            host.punch_to(code.0);
            reach.pasted = Some("Reaching player 2...".to_owned());
        }
        (_, Some(session)) if session.is_host() => {
            info!("punching through to a joining player at {:?}", code.0);
            session.punch_to(code.0);
            reach.pasted = Some("Reaching the joining player...".to_owned());
        }
        _ => {
            reach.pasted = Some("Only the host needs the other player's code".to_owned());
        }
    }
}

/// Ends the session when the other player leaves, or a state-sync guest loses the host,
/// so this one plays on alone.
fn follow_session(world: &mut World) {
    let host_lost = world
        .get_resource_mut::<Messages<SyncEvent>>()
        .is_some_and(|mut events| events.drain().any(|event| event == SyncEvent::HostLost));
    if host_lost {
        end_sync(world);
        world.insert_resource(Left);
    }
    let left = world
        .resource_mut::<Messages<SessionEvent>>()
        .drain()
        .any(|event| event == SessionEvent::Disconnected);
    if left {
        info!(
            "player {} left; playing on alone",
            2 - world.resource::<LocalPlayer>().0
        );
        end_session(world);
        world.insert_resource(Left);
    }
}

/// The other player left this session.
#[derive(Resource)]
struct Left;

/// The lines under a waiting game's status saying where this machine can be reached.
fn reach_lines(reach: &Reach, hosting: bool) -> String {
    let mut text = String::new();
    match reach.code.as_deref() {
        // Three dots, as the default font has no ellipsis.
        None => text.push_str("\nFinding your join code..."),
        Some("") => {}
        Some(code) => {
            text.push_str(&format!("\nYour join code: {code} (copied; Ctrl+C again)"));
            text.push_str(match hosting {
                true if reach.forwarded => "\nGive it to the others: your router forwards the port",
                true => "\nGive it to the others, and paste a joiner's here with Ctrl+V",
                false => "\nIf the host can't be reached, give it to them",
            });
        }
    }
    if let Some(pasted) = &reach.pasted {
        text.push_str(&format!("\n{pasted}"));
    }
    text
}

/// A state-sync game's status: who is playing, and, while the host's game has room, its
/// code.
fn sync_status(session: &SyncSession, reach: Option<&Reach>) -> String {
    let playing = session.present_slots();
    let mut text = format!(
        "Player {} of {}: {} playing",
        session.slot() + 1,
        session.players(),
        playing.len()
    );
    if session.is_host()
        && !session.is_full()
        && let Some(reach) = reach
    {
        text.push_str(&reach_lines(reach, true));
    }
    text
}

#[allow(clippy::too_many_arguments)]
fn show_status(
    mut commands: Commands,
    choice: Res<CoopChoice>,
    connecting: Option<Res<Connecting>>,
    status: Option<Res<SessionStatus>>,
    refused: Option<Res<Refused>>,
    left: Option<Res<Left>>,
    session: Option<Res<Session>>,
    sync: Option<Res<SyncSession>>,
    reach: Option<Res<Reach>>,
    mut lines: Query<(Entity, &mut Text), With<StatusLine>>,
) {
    let text = if let Some(refused) = refused {
        Some(format!("The host refused: {}", refused.0))
    } else if left.is_some() {
        Some("The other player left".to_owned())
    } else if let Some(sync) = &sync {
        Some(sync_status(sync, reach.as_deref()))
    } else if connecting.is_some() {
        let mut text = match &*choice {
            CoopChoice::Host(port) => format!("Waiting for player 2 on UDP port {port}..."),
            CoopChoice::Join(_) => "Joining the host...".to_owned(),
            _ => String::new(),
        };
        if let Some(reach) = &reach {
            text.push_str(&reach_lines(reach, matches!(&*choice, CoopChoice::Host(_))));
        }
        Some(text)
    } else {
        match status.as_deref() {
            Some(SessionStatus::Synchronizing { done, of }) => {
                Some(format!("Connecting... {done}/{of}"))
            }
            Some(SessionStatus::Interrupted { in_ms }) => Some(format!(
                "Connection lost: waiting {:.1} s",
                *in_ms as f32 / 1000.0
            )),
            Some(SessionStatus::Desynced { tick }) => Some(format!(
                "Out of step with the other player since tick {tick}"
            )),
            Some(SessionStatus::Running) if *choice == CoopChoice::SyncTest => {
                Some("Sync test".to_owned())
            }
            Some(SessionStatus::Running) => session
                .and_then(|session| session.network_stats())
                .map(|stats| format!("{} ms", stats.ping)),
            _ => None,
        }
    };
    match (text, lines.single_mut()) {
        (Some(text), Ok((_, mut line))) => {
            if line.0 != text {
                line.0 = text;
            }
        }
        (Some(text), Err(_)) => {
            commands.spawn((
                StatusLine,
                rac_demo::DemoEntity,
                Text::new(text),
                TextFont {
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(8.0),
                    right: Val::Px(12.0),
                    ..default()
                },
            ));
        }
        (None, Ok((entity, _))) => commands.entity(entity).despawn(),
        (None, Err(_)) => {}
    }
}

/// Leaving the level ends any session and handshake.
fn leave(world: &mut World) {
    end_session(world);
    end_sync(world);
    release_ticks(world);
    world.remove_resource::<Connecting>();
    world.remove_resource::<Reach>();
    if let Some(mapping) = world.remove_resource::<PortMapping>() {
        std::thread::spawn(move || unmap(mapping));
    }
    world.remove_resource::<Refused>();
    world.remove_resource::<Left>();
    *world.resource_mut::<LocalPlayer>() = LocalPlayer(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms_with(profile: HeroProfile) -> Terms {
        terms(
            &HeroTuning(profile),
            &rac_combat::Armory::uya(),
            rac_demo::DemoGunLevel(1),
        )
    }

    #[test]
    fn the_apps_numbers_are_named_and_left_out_of_the_terms() {
        assert_eq!(Numbers::of(&HeroProfile::uya()), Some(Numbers::Uya));
        assert_eq!(
            Numbers::of(&HeroProfile::dl_numbers()),
            Some(Numbers::Deadlocked)
        );
        // DL's own options aren't one of the app's.
        assert_eq!(Numbers::of(&HeroProfile::dl()), None);
        for numbers in [Numbers::Uya, Numbers::Deadlocked] {
            assert_eq!(
                Numbers::from_code(Numbers::code(Some(numbers))),
                Some(numbers)
            );
        }
        assert_eq!(Numbers::from_code(Numbers::code(None)), None);
        // A UYA disc and a DL disc agree; numbers of the player's own must match.
        let uya = terms_with(HeroProfile::uya());
        assert_eq!(uya, terms_with(HeroProfile::dl_numbers()));
        assert_ne!(uya, terms_with(HeroProfile::dl()));
        assert_eq!(terms_with(HeroProfile::dl()), terms_with(HeroProfile::dl()));
    }

    #[test]
    fn a_guest_takes_the_hosts_numbers_from_its_welcome() {
        let mut world = World::new();
        world.insert_resource(HeroTuning(HeroProfile::uya()));
        let host = setup(
            &DemoSettings::default(),
            CoopModel::default(),
            &HeroTuning(HeroProfile::dl_numbers()),
        );
        let agreed = rac_net::Agreed {
            peer: "127.0.0.1:26450".parse().unwrap(),
            slot: 1,
            peer_slot: 0,
            players: 2,
            peer_setup: host,
        };
        assert!(take_hosts_numbers(&mut world, &agreed));
        assert_eq!(world.resource::<HeroTuning>().0, HeroProfile::dl_numbers());
        // Already the host's, or not named: nothing to take.
        assert!(!take_hosts_numbers(&mut world, &agreed));
        let unnamed = rac_net::Agreed {
            peer_setup: vec![0, 0, NO_NUMBERS],
            ..agreed
        };
        assert!(!take_hosts_numbers(&mut world, &unnamed));
        assert_eq!(world.resource::<HeroTuning>().0, HeroProfile::dl_numbers());
    }
}
