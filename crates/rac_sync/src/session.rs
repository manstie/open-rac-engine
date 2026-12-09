//! A running state-sync session: what each peer sends, what it takes from the others, and
//! who owns what.

use bevy::prelude::*;
use bincode::Options;
use rac_input::{Buttons, LocalPlayer, PlayerInput, PlayerInputs};
use rac_link::{Agreed, Channel, Host, Link, MAX_PAYLOAD};
use rac_sim::{SimId, SimTransform};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, net::SocketAddr};

use crate::{Authority, Avatar, MAX_PLAYERS, Owned, SyncEvent, SyncRegistry, options};

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("the host put this game in slot {slot}; this build takes {max} players", max = MAX_PLAYERS)]
    Slot { slot: usize },
}

/// How a state-sync session behaves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyncSettings {
    /// Every how many ticks a peer sends its state. 1, as sm64coopdx sends its players,
    /// keeps the others' view of a hero a round trip old at most.
    pub send_every: u64,
    /// Ticks a peer may be silent before the others count it gone.
    pub timeout_ticks: u64,
    /// Ticks a player just welcomed has to be first heard from: longer, as a joining app
    /// may spawn its level again and compile its pipelines before its first tick.
    pub join_timeout_ticks: u64,
    /// Every how many ticks the host tells the guests who is playing.
    pub roster_every: u64,
    /// Every how many ticks a thing whose state hasn't changed is sent all the same: the
    /// rest of the time it is left out, so idle crates and dummies cost nothing, and a
    /// lost packet or a player who joined since costs at most this long. A peer's
    /// retirements are sent this long too, for the same reasons.
    pub refresh_every: u64,
    /// Ticks a peer waits before retiring a thing another peer retired: its own
    /// simulation usually retires it as well, a moment later as the other's input
    /// arrives, and then it breaks as it does here, with its blast and pickups, rather
    /// than vanishing.
    pub gone_grace_ticks: u64,
    /// A thing further than `far` from every player's avatar is sent only every
    /// `far_every` ticks, changed or not: no one is near enough to see its copies drift
    /// between updates, and a level's far enemies, whose counters move every tick, would
    /// otherwise cost as much as the near ones.
    pub far: f32,
    pub far_every: u64,
}

impl Default for SyncSettings {
    fn default() -> Self {
        Self {
            send_every: 1,
            timeout_ticks: 3 * 60,
            join_timeout_ticks: 15 * 60,
            roster_every: 30,
            refresh_every: 30,
            gone_grace_ticks: 20,
            far: 30.0,
            far_every: 6,
        }
    }
}

/// A packet on the sync channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum Packet {
    /// A player's tick: its input, and the state of some of what it owns. What doesn't fit
    /// one packet goes in several, each with the same tick and input.
    State {
        from: u8,
        /// The sender's session tick: of two updates of one thing, the later one wins.
        tick: u64,
        input: PlayerInput,
        entities: Vec<EntityState>,
    },
    /// The host's word on who is playing.
    Roster { present: Vec<u8> },
    /// Things the simulation retired: lately on `from`'s peer, or, from the host, every
    /// one it knows of, for players who joined since or lost a packet.
    Gone { from: u8, things: Vec<Gone> },
}

/// A thing retired, by its number and its authority, which must match the receiver's
/// thing of that number as an update's must.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Gone {
    id: u32,
    authority: Authority,
}

/// One entity's synced components, numbered as [`SyncRegistry`] numbers them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct EntityState {
    id: u32,
    /// Its authority on the sender: a receiver whose entity of that number has another
    /// isn't looking at the same thing (numbers given during play can differ between
    /// peers), and leaves it be.
    authority: Authority,
    parts: Vec<(u8, Vec<u8>)>,
}

/// What a peer knows of a player.
#[derive(Debug, Default, Clone, Copy)]
struct Peer {
    present: bool,
    /// The latest input heard from it, with the presses since it was last used.
    input: PlayerInput,
    presses: Buttons,
    /// The tick of that input, in the player's own count.
    input_tick: Option<u64>,
    /// This peer's session tick when it was last heard from, or welcomed.
    last_heard: u64,
    /// Heard from at all, since it was welcomed: until then it has the join's grace.
    heard: bool,
}

enum Role {
    Host {
        handshake: Host,
        guests: BTreeMap<u8, SocketAddr>,
        /// Who is playing changed since the last roster.
        roster_changed: bool,
    },
    Guest {
        host: SocketAddr,
    },
}

/// A running state-sync session. Start one with [`start_sync`].
#[derive(Resource)]
pub struct SyncSession {
    link: Link,
    role: Role,
    slot: u8,
    players: u8,
    settings: SyncSettings,
    peers: [Peer; MAX_PLAYERS],
    /// This peer's ticks in the session: they stamp what it sends, and time the others'
    /// silence.
    tick: u64,
    /// The newest update taken of each entity from each sender.
    newest: BTreeMap<(u8, u32), u64>,
    /// Entities' updates read this tick, to put in place once ownership is settled.
    pending: Vec<(u8, u64, EntityState)>,
    events: Vec<SyncEvent>,
    /// Entities whose state outgrew one packet, warned about once each.
    oversized: Vec<u32>,
    /// Bytes this peer has sent on the sync channel, relayed ones included.
    sent: u64,
    /// What this peer last sent of each thing it owns, when, and whether it had sent the
    /// same the time before (it has settled).
    last_sent: BTreeMap<u32, (Vec<(u8, Vec<u8>)>, u64, bool)>,
    /// What the simulation retired here lately, and when: sent for
    /// [`SyncSettings::refresh_every`] ticks.
    retired: Vec<(Gone, u64)>,
    /// Every retirement this peer knows of, its own and the others', by number: the host
    /// sends it with the roster.
    gone: BTreeMap<u32, Authority>,
    /// Things others retired that still stand here, and the tick their grace ends.
    doomed: BTreeMap<u32, (Authority, u64)>,
}

impl SyncSession {
    /// The host's session, as player 0. It keeps polling `handshake` to welcome more
    /// guests, up to the handshake's players (at most [`MAX_PLAYERS`]); `welcomed` are
    /// those it has welcomed already.
    pub fn host(link: Link, handshake: Host, welcomed: &[Agreed], settings: SyncSettings) -> Self {
        let players = handshake.players().min(MAX_PLAYERS);
        let mut session = Self::new(link, 0, players as u8, settings, {
            Role::Host {
                handshake: handshake.with_players(players),
                guests: BTreeMap::new(),
                roster_changed: true,
            }
        });
        for agreed in welcomed {
            session.welcome(agreed);
        }
        session
    }

    /// A guest's session, with the host `agreed` names.
    pub fn guest(link: Link, agreed: &Agreed, settings: SyncSettings) -> Result<Self, SyncError> {
        if agreed.slot >= MAX_PLAYERS {
            return Err(SyncError::Slot { slot: agreed.slot });
        }
        let players = agreed.players.min(MAX_PLAYERS) as u8;
        let mut session = Self::new(
            link,
            agreed.slot as u8,
            players,
            settings,
            Role::Guest { host: agreed.peer },
        );
        session.peers[0].present = true;
        Ok(session)
    }

    fn new(link: Link, slot: u8, players: u8, settings: SyncSettings, role: Role) -> Self {
        let mut peers = [Peer::default(); MAX_PLAYERS];
        peers[usize::from(slot)].present = true;
        Self {
            link,
            role,
            slot,
            players,
            settings,
            peers,
            tick: 0,
            newest: BTreeMap::new(),
            pending: Vec::new(),
            events: Vec::new(),
            oversized: Vec::new(),
            sent: 0,
            last_sent: BTreeMap::new(),
            retired: Vec::new(),
            gone: BTreeMap::new(),
            doomed: BTreeMap::new(),
        }
    }

    /// This peer's player slot.
    pub fn slot(&self) -> u8 {
        self.slot
    }

    /// How many players the game takes.
    pub fn players(&self) -> u8 {
        self.players
    }

    pub fn is_host(&self) -> bool {
        matches!(self.role, Role::Host { .. })
    }

    /// The host punches through its NAT to a joiner at `addresses`, those in its join
    /// code, until it arrives. A guest has no one to punch to.
    pub fn punch_to(&mut self, addresses: Vec<SocketAddr>) {
        if let Role::Host { handshake, .. } = &mut self.role {
            handshake.punch_to(addresses);
        }
    }

    /// Bytes this peer has sent on the sync channel since the session began, relayed ones
    /// included: with every guest's state going to every other through it, the host's
    /// upload is what more players cost.
    pub fn bytes_sent(&self) -> u64 {
        self.sent
    }

    /// Whether every slot the game takes is playing.
    pub fn is_full(&self) -> bool {
        self.present_slots().len() >= usize::from(self.players)
    }

    /// Whether the player in `slot` is playing, as far as this peer knows.
    pub fn present(&self, slot: u8) -> bool {
        self.peers
            .get(usize::from(slot))
            .is_some_and(|peer| peer.present)
    }

    /// The slots playing, this peer's included.
    pub fn present_slots(&self) -> Vec<u8> {
        (0..self.players)
            .filter(|&slot| self.present(slot))
            .collect()
    }

    fn welcome(&mut self, agreed: &Agreed) {
        let Ok(slot) = u8::try_from(agreed.peer_slot) else {
            return;
        };
        if usize::from(slot) >= MAX_PLAYERS {
            return;
        }
        let tick = self.tick;
        if let Role::Host {
            guests,
            roster_changed,
            ..
        } = &mut self.role
        {
            info!("player {} joined from {}", slot + 1, agreed.peer);
            guests.insert(slot, agreed.peer);
            *roster_changed = true;
            self.peers[usize::from(slot)] = Peer {
                present: true,
                last_heard: tick,
                ..default()
            };
            self.events.push(SyncEvent::Joined(slot));
        }
    }

    fn leave(&mut self, slot: u8) {
        let peer = &mut self.peers[usize::from(slot)];
        if !peer.present {
            return;
        }
        info!("player {} left", slot + 1);
        *peer = Peer::default();
        if let Role::Host {
            handshake,
            guests,
            roster_changed,
        } = &mut self.role
        {
            guests.remove(&slot);
            handshake.forget(usize::from(slot));
            *roster_changed = true;
        }
        self.events.push(SyncEvent::Left(slot));
    }

    /// Reads what has arrived: relays guests' packets to the others if this is the host,
    /// notes inputs and presence, and keeps entities' updates for [`Self::apply`].
    fn read(&mut self) {
        let welcomed = match &mut self.role {
            Role::Host { handshake, .. } => handshake.poll_all(),
            Role::Guest { .. } => Vec::new(),
        };
        for agreed in &welcomed {
            self.welcome(agreed);
        }
        for (from, bytes) in self.link.take(Channel::Sync) {
            let Ok(packet) = options().deserialize::<Packet>(&bytes) else {
                debug!("dropped a malformed sync packet from {from}");
                continue;
            };
            let sender = match &packet {
                Packet::State { from, .. } | Packet::Gone { from, .. } => Some(*from),
                Packet::Roster { .. } => None,
            };
            match (&self.role, packet, sender) {
                (Role::Host { .. }, Packet::Roster { .. }, _) => {}
                (Role::Host { guests, .. }, _, Some(slot)) if guests.get(&slot) != Some(&from) => {
                    debug!(
                        "dropped a packet from {from}, which isn't player {}",
                        slot + 1
                    );
                }
                (Role::Host { guests, .. }, packet, Some(slot)) => {
                    // Relayed as it came: only the host need be reachable.
                    for (_, &guest) in guests.iter().filter(|(other, _)| **other != slot) {
                        self.link.send(Channel::Sync, guest, &bytes);
                        self.sent += bytes.len() as u64;
                    }
                    self.take(packet);
                }
                (Role::Guest { host }, ..) if *host != from => {
                    debug!("dropped a sync packet from {from}, which isn't the host");
                }
                (Role::Guest { .. }, Packet::Roster { present }, _) => self.take_roster(&present),
                (_, packet, _) => self.take(packet),
            }
        }
        self.time_out();
    }

    fn take(&mut self, packet: Packet) {
        match packet {
            Packet::State {
                from,
                tick,
                input,
                entities,
            } => self.take_state(from, tick, input, entities),
            Packet::Gone { from, things } => self.take_gone(from, &things),
            Packet::Roster { .. } => {}
        }
    }

    fn is_other(&self, from: u8) -> bool {
        from != self.slot && usize::from(from) < MAX_PLAYERS && from < self.players
    }

    fn take_state(&mut self, from: u8, tick: u64, input: PlayerInput, entities: Vec<EntityState>) {
        if !self.is_other(from) {
            return;
        }
        let now = self.tick;
        let peer = &mut self.peers[usize::from(from)];
        peer.last_heard = now;
        peer.heard = true;
        if !peer.present {
            // A guest hears of another this way before the roster says so.
            peer.present = true;
            self.events.push(SyncEvent::Joined(from));
        }
        let peer = &mut self.peers[usize::from(from)];
        if peer.input_tick.is_none_or(|newest| tick > newest) {
            peer.input = input;
            peer.presses |= input.pressed;
            peer.input_tick = Some(tick);
        }
        self.pending
            .extend(entities.into_iter().map(|entity| (from, tick, entity)));
    }

    /// Notes what another peer retired, to retire here once its grace is over.
    fn take_gone(&mut self, from: u8, things: &[Gone]) {
        if !self.is_other(from) {
            return;
        }
        let due = self.tick + self.settings.gone_grace_ticks;
        for thing in things {
            if self.gone.insert(thing.id, thing.authority).is_none() {
                self.doomed.insert(thing.id, (thing.authority, due));
            }
        }
    }

    /// The simulation here retired thing `id`, of `authority`: the others are told.
    pub(crate) fn note_retired(&mut self, id: u32, authority: Authority) {
        self.doomed.remove(&id);
        self.last_sent.remove(&id);
        if self.gone.insert(id, authority).is_none() {
            self.retired.push((Gone { id, authority }, self.tick));
        }
    }

    fn take_roster(&mut self, present: &[u8]) {
        for slot in 0..self.players {
            if slot == self.slot {
                continue;
            }
            let listed = present.contains(&slot);
            if listed && !self.peers[usize::from(slot)].present {
                self.peers[usize::from(slot)] = Peer {
                    present: true,
                    last_heard: self.tick,
                    ..default()
                };
                self.events.push(SyncEvent::Joined(slot));
            } else if !listed && self.peers[usize::from(slot)].present {
                self.leave(slot);
            }
        }
        self.peers[0].last_heard = self.tick;
        self.peers[0].heard = true;
    }

    /// Drops players silent for too long: guests, to the host; the host, to a guest, which
    /// then plays on alone.
    fn time_out(&mut self) {
        let settings = self.settings;
        let silent = |peer: &Peer, tick: u64| {
            let timeout = if peer.heard {
                settings.timeout_ticks
            } else {
                settings.join_timeout_ticks
            };
            peer.present && tick.saturating_sub(peer.last_heard) > timeout
        };
        match &self.role {
            Role::Host { guests, .. } => {
                let gone: Vec<u8> = guests
                    .keys()
                    .copied()
                    .filter(|&slot| silent(&self.peers[usize::from(slot)], self.tick))
                    .collect();
                for slot in gone {
                    self.leave(slot);
                }
            }
            Role::Guest { .. } => {
                if silent(&self.peers[0], self.tick) {
                    warn!("the host has gone quiet; playing on alone");
                    self.events.push(SyncEvent::HostLost);
                    for slot in 0..self.players {
                        if slot != self.slot {
                            self.leave(slot);
                        }
                    }
                }
            }
        }
    }

    /// The slot that owns a thing of `authority` at `at`, given where the players' avatars
    /// are. Every peer works it out alike from what it knows, so they agree but for a
    /// moment while an avatar's update is on its way.
    fn owner(&self, authority: Authority, at: Option<Vec3>, avatars: &[(u8, Vec3)]) -> u8 {
        let host = if self.present(0) {
            0
        } else {
            self.present_slots().first().copied().unwrap_or(self.slot)
        };
        match authority {
            Authority::Player(slot) if self.present(slot) => slot,
            Authority::Player(_) | Authority::Host => host,
            Authority::Nearest => at
                .and_then(|at| {
                    avatars
                        .iter()
                        .filter(|(slot, _)| self.present(*slot))
                        .min_by(|(a, a_at), (b, b_at)| {
                            a_at.distance_squared(at)
                                .total_cmp(&b_at.distance_squared(at))
                                .then(a.cmp(b))
                        })
                        .map(|(slot, _)| *slot)
                })
                .unwrap_or(host),
        }
    }

    /// Settles who owns what, then puts the others' updates on what this peer doesn't own.
    fn apply(&mut self, world: &mut World) {
        let mut avatars: Vec<(u8, Vec3)> = world
            .query::<(&Avatar, &SimTransform)>()
            .iter(world)
            .map(|(avatar, transform)| (avatar.0, transform.translation))
            .collect();
        avatars.sort_by_key(|(slot, _)| *slot);
        let mut things: Vec<(SimId, Entity, Authority, Option<Vec3>, bool)> = world
            .query::<(
                Entity,
                &SimId,
                &Authority,
                Option<&SimTransform>,
                Has<Owned>,
            )>()
            .iter(world)
            .map(|(entity, id, authority, transform, owned)| {
                (
                    *id,
                    entity,
                    *authority,
                    transform.map(|t| t.translation),
                    owned,
                )
            })
            .collect();
        things.sort_by_key(|(id, ..)| *id);
        let mut by_id = BTreeMap::new();
        for (id, entity, authority, at, owned) in things {
            let owner = self.owner(authority, at, &avatars);
            let mine = owner == self.slot;
            if mine != owned {
                let mut entity_mut = world.entity_mut(entity);
                if mine {
                    entity_mut.insert(Owned);
                } else {
                    entity_mut.remove::<Owned>();
                }
            }
            by_id.insert(id.get(), (entity, authority, owner, mine));
        }
        let pending = std::mem::take(&mut self.pending);
        world.resource_scope(|world, registry: Mut<SyncRegistry>| {
            for (from, tick, state) in pending {
                let Some(&(entity, authority, owner, mine)) = by_id.get(&state.id) else {
                    continue;
                };
                // While a thing changes hands, both may send it for a moment.
                let from_owner = from == owner || authority == Authority::Nearest;
                if mine || !from_owner || state.authority != authority {
                    continue;
                }
                let newest = self.newest.entry((from, state.id)).or_default();
                // Ticks count from 1, so the first update of each is taken.
                if tick <= *newest {
                    continue;
                }
                *newest = tick;
                let mut entity = world.entity_mut(entity);
                for (index, bytes) in &state.parts {
                    if !registry.read(*index, &mut entity, bytes) {
                        debug!("couldn't read part {index} of thing {}", state.id);
                    }
                }
            }
        });
        // Last, so no update above lands on a thing retired here.
        let tick = self.tick;
        let due: Vec<(u32, Authority)> = self
            .doomed
            .iter()
            .filter(|(_, (_, at))| *at <= tick)
            .map(|(&id, &(authority, _))| (id, authority))
            .collect();
        for (id, authority) in due {
            self.doomed.remove(&id);
            // A thing retired just before may have taken this one with it, as its child.
            if let Some(&(entity, here, ..)) = by_id.get(&id)
                && here == authority
                && let Ok(entity) = world.get_entity_mut(entity)
            {
                // The session is out of the world meanwhile, so this isn't announced again.
                rac_sim::rollback::retire(entity);
            }
        }
    }

    /// Puts each other player's latest input in its slot, its presses once.
    fn fill_inputs(&mut self, world: &mut World) {
        let Some(mut inputs) = world.get_resource_mut::<PlayerInputs>() else {
            return;
        };
        for (slot, peer) in self.peers.iter_mut().enumerate() {
            if slot == usize::from(self.slot) || slot >= usize::from(self.players) {
                continue;
            }
            inputs.0[slot] = if peer.present {
                PlayerInput {
                    pressed: std::mem::replace(&mut peer.presses, Buttons::NONE),
                    ..peer.input
                }
            } else {
                PlayerInput::default()
            };
        }
    }

    /// Where this peer's packets go: the host to every guest, a guest to the host.
    fn destinations(&self) -> Vec<SocketAddr> {
        match &self.role {
            Role::Host { guests, .. } => guests.values().copied().collect(),
            Role::Guest { host } => vec![*host],
        }
    }

    /// Sends this tick's input and the state of what this peer owns, and the roster if
    /// this is the host and it is due.
    fn write(&mut self, world: &mut World) {
        let destinations = self.destinations();
        if let Role::Host { roster_changed, .. } = &mut self.role
            && (std::mem::take(roster_changed)
                || self.tick.is_multiple_of(self.settings.roster_every.max(1)))
        {
            let roster = Packet::Roster {
                present: self.present_slots(),
            };
            let mut packets: Vec<Vec<u8>> = options().serialize(&roster).into_iter().collect();
            let gone = self
                .gone
                .iter()
                .map(|(&id, &authority)| Gone { id, authority })
                .collect();
            let from = self.slot;
            packets.extend(pack(
                gone,
                |things| Packet::Gone { from, things },
                false,
                |_| {},
            ));
            self.send_all(&destinations, &packets);
        }
        let refresh = self.settings.refresh_every.max(1);
        let tick = self.tick;
        self.retired
            .retain(|(_, when)| tick.saturating_sub(*when) < refresh);
        if !self.retired.is_empty() {
            let from = self.slot;
            let things = self.retired.iter().map(|(gone, _)| *gone).collect();
            let packets = pack(
                things,
                |things| Packet::Gone { from, things },
                false,
                |_| {},
            );
            self.send_all(&destinations, &packets);
        }
        if !self.tick.is_multiple_of(self.settings.send_every.max(1)) {
            return;
        }
        let input = world
            .get_resource::<PlayerInputs>()
            .map_or_else(PlayerInput::default, |inputs| {
                inputs.get(usize::from(self.slot))
            });
        let mut owned: Vec<(SimId, Entity, Authority, Option<Vec3>)> = world
            .query_filtered::<(&SimId, Entity, &Authority, Option<&SimTransform>), With<Owned>>()
            .iter(world)
            .map(|(id, entity, authority, transform)| {
                (*id, entity, *authority, transform.map(|t| t.translation))
            })
            .collect();
        owned.sort_by_key(|(id, ..)| *id);
        let avatars: Vec<Vec3> = world
            .query::<(&Avatar, &SimTransform)>()
            .iter(world)
            .filter(|(avatar, _)| self.present(avatar.0))
            .map(|(_, transform)| transform.translation)
            .collect();
        let far_every = self.settings.far_every.max(1);
        let far = self.settings.far * self.settings.far;
        let registry = world.resource::<SyncRegistry>();
        let mut states = Vec::new();
        for (id, entity, authority, at) in owned {
            let id = id.get();
            // Far things take turns, by their numbers, so their updates spread over the
            // ticks between.
            let is_far = at.is_some_and(|at| {
                !avatars.is_empty() && avatars.iter().all(|a| a.distance_squared(at) > far)
            });
            if is_far && !(tick + u64::from(id)).is_multiple_of(far_every) {
                continue;
            }
            let parts = registry.write(world.entity(entity));
            // A thing that has just stopped changing is sent once more: the others' copies
            // ran on from the last update, and must be told it stopped.
            let repeat = self.last_sent.get(&id).filter(|(sent, ..)| *sent == parts);
            if repeat
                .is_some_and(|(_, when, settled)| *settled && tick.saturating_sub(*when) < refresh)
            {
                continue;
            }
            let settled = repeat.is_some();
            self.last_sent.insert(id, (parts.clone(), tick, settled));
            states.push(EntityState {
                id,
                authority,
                parts,
            });
        }
        let (from, oversized) = (self.slot, &mut self.oversized);
        let packets = pack(
            states,
            |entities| Packet::State {
                from,
                tick,
                input,
                entities,
            },
            // At least one, so the input goes even when this peer owns nothing.
            true,
            |state| {
                if !oversized.contains(&state.id) {
                    warn!("thing {}'s state won't fit a packet; not sent", state.id);
                    oversized.push(state.id);
                }
            },
        );
        self.send_all(&destinations, &packets);
    }

    fn send_all(&mut self, destinations: &[SocketAddr], packets: &[Vec<u8>]) {
        for bytes in packets {
            for &to in destinations {
                self.link.send(Channel::Sync, to, bytes);
                self.sent += bytes.len() as u64;
            }
        }
    }
}

/// `items` in as few packets as hold them, each within [`MAX_PAYLOAD`], and at least one
/// if `at_least_one`. An item too big for a packet of its own is handed to `too_big` and
/// left out.
fn pack<T: Clone>(
    items: Vec<T>,
    packet: impl Fn(Vec<T>) -> Packet,
    at_least_one: bool,
    mut too_big: impl FnMut(&T),
) -> Vec<Vec<u8>> {
    let size = |packet: &Packet| options().serialized_size(packet).unwrap_or(u64::MAX);
    let mut packets = Vec::new();
    let mut current = Vec::new();
    for item in items {
        current.push(item);
        if size(&packet(current.clone())) <= MAX_PAYLOAD as u64 {
            continue;
        }
        let item = current.pop().unwrap_or_else(|| unreachable!());
        if !current.is_empty() {
            packets.push(std::mem::take(&mut current));
        }
        if size(&packet(vec![item.clone()])) <= MAX_PAYLOAD as u64 {
            current.push(item);
        } else {
            too_big(&item);
        }
    }
    if !current.is_empty() || (at_least_one && packets.is_empty()) {
        packets.push(current);
    }
    packets
        .into_iter()
        .filter_map(|items| options().serialize(&packet(items)).ok())
        .collect()
}

pub(crate) fn receive(world: &mut World) {
    world.resource_scope(|world, mut session: Mut<SyncSession>| {
        session.tick += 1;
        session.read();
        session.apply(world);
        session.fill_inputs(world);
        for event in std::mem::take(&mut session.events) {
            world.write_message(event);
        }
    });
}

pub(crate) fn send(world: &mut World) {
    world.resource_scope(|world, mut session: Mut<SyncSession>| session.write(world));
}

/// Starts `session`: this machine plays its slot, and the others' state and input come
/// from the network from the next tick on. Unlike rollback, it can start at any tick, and
/// a guest can join a game already running.
pub fn start_sync(world: &mut World, session: SyncSession) {
    end_sync(world);
    world.insert_resource(LocalPlayer(usize::from(session.slot)));
    world.insert_resource(session);
}

/// Ends the session, if one runs: this machine owns everything again, and the other
/// players' inputs go neutral.
pub fn end_sync(world: &mut World) {
    let Some(session) = world.remove_resource::<SyncSession>() else {
        return;
    };
    let unowned: Vec<Entity> = world
        .query_filtered::<Entity, (With<Authority>, Without<Owned>)>()
        .iter(world)
        .collect();
    for entity in unowned {
        world.entity_mut(entity).insert(Owned);
    }
    if let Some(mut inputs) = world.get_resource_mut::<PlayerInputs>() {
        for (slot, input) in inputs.0.iter_mut().enumerate() {
            if slot != usize::from(session.slot) {
                *input = PlayerInput::default();
            }
        }
    }
}
