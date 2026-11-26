//! Agreeing to play before the session starts: the joiner says hello with its build and
//! the rules it plays by, and the host welcomes it into a slot or says why not
//! (PLAN.md section 4.2, "Safety nets"). The host is player 0, and welcomes joiners into
//! the next free slots, up to the number of players it was made for.
//!
//! Both sides keep answering: the joiner says hello every [`RESEND`] until it is welcomed,
//! and the host welcomes it again whenever it does, so lost packets only cost time.
//!
//! Through NATs (D8) the joiner says hello at every address in the host's join code at
//! once, and a host given the joiner's code sends it punches as often: each NAT lets the
//! other's packets in once its own side has sent to them.

use bincode::Options;
use serde::{Deserialize, Serialize};
use std::{
    collections::hash_map::RandomState,
    hash::BuildHasher,
    net::SocketAddr,
    time::{Duration, Instant},
};

use crate::link::Link;

/// The handshake's own version; peers with another can't play together.
pub const PROTOCOL: u16 = 2;
/// How often the joiner says hello until it is answered.
pub const RESEND: Duration = Duration::from_millis(250);
/// The most a handshake packet may be, so a stray one can't make us allocate much.
const LIMIT: u64 = 1200;

/// What both peers must agree on to simulate alike.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Terms {
    /// The app and its version: peers simulate alike only on the same build.
    pub build: String,
    /// A digest of every setting that changes the simulation, which the app computes (the
    /// movement profile, the guns, their level).
    pub rules: u64,
}

/// Why a host turned a joiner away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum Refusal {
    #[error("the host speaks handshake version {host}, this game {ours}")]
    Protocol { host: u16, ours: u16 },
    #[error("the host runs {host}, this game {ours}")]
    Build { host: String, ours: String },
    #[error("the host plays with other settings (movement, guns or gun level)")]
    Rules,
    #[error("the host's game is full")]
    Full,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum Packet {
    Hello {
        protocol: u16,
        terms: Terms,
        /// The joiner's own choices for its player, which the app reads (its camera).
        setup: Vec<u8>,
        /// Chosen at random by the joiner, so its hellos reaching the host by two paths
        /// (its network's and its NAT's) are known as one joiner's.
        joiner: u64,
    },
    Welcome {
        slot: u8,
        players: u8,
        setup: Vec<u8>,
    },
    Refused(Refusal),
    /// Nothing to answer: it opens the sender's NAT to the receiver.
    Punch,
}

fn options() -> impl Options {
    bincode::DefaultOptions::new().with_limit(LIMIT)
}

fn send(link: &Link, to: SocketAddr, packet: &Packet) {
    if let Ok(bytes) = options().serialize(packet) {
        link.send_control(to, &bytes);
    }
}

fn received(link: &Link) -> Vec<(SocketAddr, Packet)> {
    link.take_control()
        .into_iter()
        .filter_map(|(from, bytes)| Some((from, options().deserialize(&bytes).ok()?)))
        .collect()
}

/// Who the session is with, once both sides agree: to the host, a guest it welcomed; to a
/// guest, the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agreed {
    pub peer: SocketAddr,
    /// This machine's player slot.
    pub slot: usize,
    /// The other peer's player slot.
    pub peer_slot: usize,
    /// How many players the host's game takes, itself included.
    pub players: usize,
    /// The other peer's choices for its player.
    pub peer_setup: Vec<u8>,
}

/// A guest the host has welcomed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Guest {
    /// Where its first hello came from, which the host answers.
    address: SocketAddr,
    id: u64,
    slot: usize,
}

/// The host's side: waits for joiners and welcomes those whose terms match, each into a
/// slot of its own, until the game is full.
pub struct Host {
    link: Link,
    terms: Terms,
    setup: Vec<u8>,
    /// Players the game takes, the host included.
    players: usize,
    guests: Vec<Guest>,
    /// The slot the next guest is given.
    next_slot: usize,
    /// The addresses in the joiner's code, punched until it arrives.
    punch: Vec<SocketAddr>,
    last_punch: Option<Instant>,
}

impl Host {
    /// A host for two players: itself and one guest.
    pub fn new(link: Link, terms: Terms, setup: Vec<u8>) -> Self {
        Self {
            link,
            terms,
            setup,
            players: 2,
            guests: Vec::new(),
            next_slot: 1,
            punch: Vec::new(),
            last_punch: None,
        }
    }

    /// Takes `players` players, itself included: 2 to 255.
    pub fn with_players(mut self, players: usize) -> Self {
        self.players = players.clamp(2, usize::from(u8::MAX));
        self
    }

    /// Players the game takes, the host included.
    pub fn players(&self) -> usize {
        self.players
    }

    /// Forgets the guest in `slot`, which has left: its slot is not given again, so a
    /// player's slot means the same player all session.
    pub fn forget(&mut self, slot: usize) {
        self.guests.retain(|guest| guest.slot != slot);
    }

    /// Punches through this machine's NAT to the joiner at `addresses`, the ones in its
    /// join code, until it arrives.
    pub fn punch_to(&mut self, addresses: Vec<SocketAddr>) {
        self.punch = addresses;
        self.last_punch = None;
    }

    /// Answers whatever has arrived, and punches if it is time to; returns the first guest
    /// welcomed since the last call, if any. Keep calling it while the game runs, so a
    /// guest whose welcome was lost is welcomed again (and, if the game takes more, so
    /// others can join).
    pub fn poll(&mut self) -> Option<Agreed> {
        self.poll_all().into_iter().next()
    }

    /// Answers whatever has arrived, and punches if it is time to; returns every guest
    /// welcomed since the last call, in the order they were.
    pub fn poll_all(&mut self) -> Vec<Agreed> {
        let now = Instant::now();
        if self.guests.is_empty()
            && self
                .last_punch
                .is_none_or(|last| now.duration_since(last) >= RESEND)
        {
            self.last_punch = Some(now);
            for &address in &self.punch {
                send(&self.link, address, &Packet::Punch);
            }
        }
        let mut welcomed = Vec::new();
        for (from, packet) in received(&self.link) {
            let Packet::Hello {
                protocol,
                terms,
                setup,
                joiner,
            } = packet
            else {
                continue;
            };
            // A guest by another path: answered where it was first heard.
            let known = self.guests.iter().find(|guest| guest.id == joiner).copied();
            let from = known.map_or(from, |guest| guest.address);
            let refusal = if protocol != PROTOCOL {
                Some(Refusal::Protocol {
                    host: PROTOCOL,
                    ours: protocol,
                })
            } else if terms.build != self.terms.build {
                Some(Refusal::Build {
                    host: self.terms.build.clone(),
                    ours: terms.build,
                })
            } else if terms.rules != self.terms.rules {
                Some(Refusal::Rules)
            } else if known.is_none() && self.free_slot().is_none() {
                Some(Refusal::Full)
            } else {
                None
            };
            if let Some(refusal) = refusal {
                send(&self.link, from, &Packet::Refused(refusal));
                continue;
            }
            let guest = known.unwrap_or_else(|| {
                let guest = Guest {
                    address: from,
                    id: joiner,
                    slot: self.next_slot,
                };
                self.next_slot += 1;
                self.guests.push(guest);
                welcomed.push(Agreed {
                    peer: from,
                    slot: 0,
                    peer_slot: guest.slot,
                    players: self.players,
                    peer_setup: setup,
                });
                guest
            });
            send(
                &self.link,
                from,
                &Packet::Welcome {
                    slot: guest.slot as u8,
                    players: self.players as u8,
                    setup: self.setup.clone(),
                },
            );
        }
        welcomed
    }

    /// The next slot no guest has had. Slots of guests who left stay taken (`forget`).
    fn free_slot(&self) -> Option<usize> {
        (self.next_slot < self.players).then_some(self.next_slot)
    }
}

/// What a joiner hears back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Welcomed(Agreed),
    Refused(Refusal),
}

/// The joiner's side: says hello to the host until it answers.
pub struct Joiner {
    link: Link,
    /// Every address the host may be reached at.
    hosts: Vec<SocketAddr>,
    terms: Terms,
    setup: Vec<u8>,
    id: u64,
    last_hello: Option<Instant>,
}

impl Joiner {
    pub fn new(link: Link, host: SocketAddr, terms: Terms, setup: Vec<u8>) -> Self {
        Self::to_any(link, vec![host], terms, setup)
    }

    /// A joiner saying hello at each of `hosts`, the addresses in the host's join code,
    /// which takes the answer from whichever the host is reached at.
    pub fn to_any(link: Link, hosts: Vec<SocketAddr>, terms: Terms, setup: Vec<u8>) -> Self {
        Self {
            link,
            hosts,
            terms,
            setup,
            id: RandomState::new().hash_one(Instant::now()),
            last_hello: None,
        }
    }

    /// Says hello if it is time to, and returns the host's answer once there is one.
    pub fn poll(&mut self, now: Instant) -> Option<Answer> {
        for (from, packet) in received(&self.link) {
            // A NAT may show the host on another port than its code says, so its address
            // is known by its IP.
            if !self.hosts.iter().any(|host| host.ip() == from.ip()) {
                continue;
            }
            match packet {
                Packet::Welcome {
                    slot,
                    players,
                    setup,
                } => {
                    return Some(Answer::Welcomed(Agreed {
                        peer: from,
                        slot: usize::from(slot),
                        peer_slot: 0,
                        players: usize::from(players),
                        peer_setup: setup,
                    }));
                }
                Packet::Refused(refusal) => return Some(Answer::Refused(refusal)),
                Packet::Hello { .. } | Packet::Punch => {}
            }
        }
        if self
            .last_hello
            .is_none_or(|last| now.duration_since(last) >= RESEND)
        {
            self.last_hello = Some(now);
            let hello = Packet::Hello {
                protocol: PROTOCOL,
                terms: self.terms.clone(),
                setup: self.setup.clone(),
                joiner: self.id,
            };
            for &host in &self.hosts {
                send(&self.link, host, &hello);
            }
        }
        None
    }
}
