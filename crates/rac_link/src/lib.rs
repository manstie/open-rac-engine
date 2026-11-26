//! Connections between co-op peers, whichever model keeps their games alike (PLAN.md
//! section 4.2, D8): `rac_net`'s rollback or `rac_sync`'s state sync.
//!
//! - [`handshake`] agrees the terms before a session: same build, same rules, a slot each.
//!   The host is player 0 and welcomes guests into the next slots, as many as its game
//!   takes.
//! - [`link`] carries the packets, each model's on its own [`Channel`]: UDP, or memory
//!   with chosen delays, losses and NATs for tests.
//! - [`stun`] learns this machine's public addresses, and [`code`] puts a peer's addresses
//!   in a join code the players swap, so each can punch through its NAT to the other, and
//!   [`portmap`] asks the host's router to forward its port, by PCP or NAT-PMP ([`pcp`]) or
//!   UPnP ([`upnp`]).

pub mod code;
pub mod handshake;
pub mod link;
pub mod pcp;
pub mod portmap;
pub mod stun;
pub mod upnp;

pub use handshake::{Agreed, Answer, Host, Joiner, Refusal, Terms};
pub use link::{Channel, Link, MAX_PAYLOAD, MemoryLink, MemoryNet, Transport, UdpLink};
