//! State-sync co-op for the hero kit (PLAN.md P1.21, section 4.2): the other model beside
//! `rac_net`'s rollback, after sm64coopdx's.
//!
//! Every peer runs the whole simulation, as it would alone. Each entity with an
//! [`Authority`] belongs to one player's peer at a time, which marks it [`Owned`]: that
//! peer sends the entity's synced components ([`SyncApp`]) every few ticks, and the others
//! replace theirs with them as they arrive. Each peer sends its player's input with its
//! state, so between updates the others steer its hero as it is steered. Nothing is rolled
//! back and the simulation needn't be deterministic: what drifts is overwritten by the
//! owner's next update. That costs exactness, which rollback has, and buys more players,
//! no input delay, no stalls for the slowest peer, and joining a game already running.
//!
//! - **Topology:** a star. Guests send to the host, which relays each guest's packets to
//!   the others, so only the host must be reachable (D8: its port mapped, or punched to).
//!   The connection is `rac_link`'s, as rollback's is.
//! - **Players:** 2 to [`MAX_PLAYERS`], the host's choice ([`rac_link::Host::with_players`]).
//!   Guests may join while the game runs, and leave; a slot isn't given again.
//! - **Ownership** ([`Authority`]): a player's own things are its peer's, shared ones the
//!   host's, or the nearest player's ([`Avatar`]) for things that change hands as players
//!   move, as sm64coopdx's objects do. A departed player's things pass to the host, or the
//!   lowest slot still playing.
//! - **Synced state:** [`SimTransform`] always, and whatever plugins add with
//!   [`SyncApp::sync_component`]. Peers must register the same components in the same
//!   order, which the handshake's build check ensures.
//! - **Retiring:** a thing with an [`Authority`] the simulation retires on any peer
//!   (`rac_sim`'s `retire`) is retired on every peer, after a grace in which its own
//!   simulation may retire it first ([`SyncSettings::gone_grace_ticks`]). The host keeps
//!   the list, so players who join later don't see what is gone.
//!
//! Not yet (PLAN.md P1.21): spawning entities across peers (only those every peer spawns
//! alike, such as a level's, are matched, by [`SimId`]); smoothing a correction; sending
//! a hit on something another peer owns to its owner.

mod session;

use bevy::{
    ecs::{component::Mutable, world::EntityRef},
    prelude::*,
};
use bincode::Options;
use rac_link::MAX_PAYLOAD;
use rac_sim::{Retiring, SimId, SimTransform};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

pub use rac_input::MAX_PLAYERS;
pub use session::{SyncError, SyncSession, SyncSettings, end_sync, start_sync};

/// Who simulates an entity for everyone: its owner's peer sends its state, and the others
/// take it. The peer that owns it now marks it [`Owned`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[require(SimId, Owned)]
pub enum Authority {
    /// The peer playing this slot: its hero, its shots.
    Player(u8),
    /// The host: what no player has a better claim to.
    Host,
    /// The peer whose player's [`Avatar`] is nearest, so whoever is beside an enemy or a
    /// crate sees it act on time. It needs a [`SimTransform`]; without one it is the
    /// host's.
    Nearest,
}

/// The entity standing for a player, whose place decides [`Authority::Nearest`]: its hero.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Avatar(pub u8);

/// This peer owns the entity now: it sends its state, and takes no one else's. Outside a
/// session every entity with an [`Authority`] has it.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Owned;

/// Something the session did, for the app to show.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncEvent {
    /// A player joined, in this slot.
    Joined(u8),
    /// The player in this slot left or went silent.
    Left(u8),
    /// A guest heard nothing from the host for too long: it plays on alone.
    HostLost,
}

/// The encoding of synced components and packets, with a limit so a stray packet can't
/// make a peer allocate much.
fn options() -> impl Options {
    bincode::DefaultOptions::new().with_limit(MAX_PAYLOAD as u64)
}

type WritePart = Box<dyn Fn(EntityRef) -> Option<Vec<u8>> + Send + Sync>;
type ReadPart = Box<dyn Fn(&mut EntityWorldMut, &[u8]) -> bool + Send + Sync>;

/// A synced component: how to write it from an entity, and put it on one.
struct Part {
    write: WritePart,
    read: ReadPart,
}

/// The synced components, numbered by the order they were registered in.
#[derive(Resource, Default)]
pub struct SyncRegistry {
    parts: Vec<Part>,
}

impl SyncRegistry {
    /// How many components are synced.
    pub fn len(&self) -> usize {
        self.parts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// Every synced component `entity` has, numbered.
    fn write(&self, entity: EntityRef) -> Vec<(u8, Vec<u8>)> {
        self.parts
            .iter()
            .enumerate()
            .filter_map(|(index, part)| Some((index as u8, (part.write)(entity)?)))
            .collect()
    }

    /// Puts component `index`, as `bytes` hold it, on `entity`. False if it can't be read.
    fn read(&self, index: u8, entity: &mut EntityWorldMut, bytes: &[u8]) -> bool {
        self.parts
            .get(usize::from(index))
            .is_some_and(|part| (part.read)(entity, bytes))
    }
}

/// Replaces `entity`'s `C` with `value`, or gives it one. Replacing keeps the component's
/// change history, so a [`SimTransform`] slides to its new place rather than jumping.
fn put<C: Component<Mutability = Mutable>>(entity: &mut EntityWorldMut, value: C) {
    match entity.get_mut::<C>() {
        Some(mut component) => *component = value,
        None => {
            entity.insert(value);
        }
    }
}

/// What a peer sends of a component too big, or too tied to its own peer's world, to send
/// whole (a controller's state, which names entities and caches collision): the parts
/// that matter to the others, put onto their own copy.
pub trait SyncPatch<C>: Serialize + DeserializeOwned + for<'a> From<&'a C> {
    fn apply(self, to: &mut C);
}

/// Registering the components a state-sync session sends.
pub trait SyncApp {
    /// Sends `C` from an entity's owner to the other peers, which replace theirs with it.
    fn sync_component<C>(&mut self) -> &mut Self
    where
        C: Component<Mutability = Mutable> + Serialize + DeserializeOwned;

    /// Sends `C` as `W`, for a component that isn't serialisable itself or has a more
    /// compact form.
    fn sync_component_as<C, W>(&mut self) -> &mut Self
    where
        C: Component<Mutability = Mutable>,
        W: Serialize + DeserializeOwned + for<'a> From<&'a C> + Into<C>;

    /// Sends part of `C`, as `P`, which the others put onto their own `C`. An entity
    /// without one takes nothing.
    fn sync_part_of<C, P>(&mut self) -> &mut Self
    where
        C: Component<Mutability = Mutable>,
        P: SyncPatch<C>;
}

impl SyncApp for App {
    fn sync_component<C>(&mut self) -> &mut Self
    where
        C: Component<Mutability = Mutable> + Serialize + DeserializeOwned,
    {
        register(
            self,
            Part {
                write: Box::new(|entity| options().serialize(entity.get::<C>()?).ok()),
                read: Box::new(|entity, bytes| {
                    options()
                        .deserialize::<C>(bytes)
                        .map(|value| put(entity, value))
                        .is_ok()
                }),
            },
        )
    }

    fn sync_component_as<C, W>(&mut self) -> &mut Self
    where
        C: Component<Mutability = Mutable>,
        W: Serialize + DeserializeOwned + for<'a> From<&'a C> + Into<C>,
    {
        register(
            self,
            Part {
                write: Box::new(|entity| options().serialize(&W::from(entity.get::<C>()?)).ok()),
                read: Box::new(|entity, bytes| {
                    options()
                        .deserialize::<W>(bytes)
                        .map(|value| put(entity, value.into()))
                        .is_ok()
                }),
            },
        )
    }

    fn sync_part_of<C, P>(&mut self) -> &mut Self
    where
        C: Component<Mutability = Mutable>,
        P: SyncPatch<C>,
    {
        register(
            self,
            Part {
                write: Box::new(|entity| options().serialize(&P::from(entity.get::<C>()?)).ok()),
                read: Box::new(|entity, bytes| {
                    let Ok(patch) = options().deserialize::<P>(bytes) else {
                        return false;
                    };
                    if let Some(mut component) = entity.get_mut::<C>() {
                        patch.apply(&mut component);
                    }
                    true
                }),
            },
        )
    }
}

fn register(app: &mut App, part: Part) -> &mut App {
    let mut registry = app.world_mut().get_resource_or_init::<SyncRegistry>();
    assert!(
        registry.parts.len() < usize::from(u8::MAX),
        "too many synced components"
    );
    registry.parts.push(part);
    app
}

/// A [`SimTransform`] on the wire: its place and turn, as they are.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct WireTransform {
    translation: [f32; 3],
    rotation: [f32; 4],
}

impl From<&SimTransform> for WireTransform {
    fn from(transform: &SimTransform) -> Self {
        Self {
            translation: transform.translation.to_array(),
            rotation: transform.rotation.to_array(),
        }
    }
}

impl From<WireTransform> for SimTransform {
    fn from(wire: WireTransform) -> Self {
        SimTransform::from_translation(Vec3::from_array(wire.translation))
            .with_rotation(Quat::from_array(wire.rotation))
    }
}

/// Adds the state-sync machinery and syncs [`SimTransform`]. Sessions start with
/// [`start_sync`]. Add it before plugins that sync components of their own, so every app
/// numbers them alike.
pub struct SyncPlugin;

impl Plugin for SyncPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<SyncEvent>()
            .sync_component_as::<SimTransform, WireTransform>()
            .add_observer(note_retiring)
            // Before the tick, so the others' state and input are in place when it runs,
            // and after `FixedFirst`, so a moved entity slides from where it was.
            .add_systems(
                FixedPreUpdate,
                session::receive.run_if(resource_exists::<SyncSession>),
            )
            // After the tick, so what is sent is its outcome.
            .add_systems(
                FixedPostUpdate,
                session::send.run_if(resource_exists::<SyncSession>),
            );
    }
}

/// Notes a shared thing the simulation retires here, for the others to retire too.
fn note_retiring(
    retiring: On<Retiring>,
    things: Query<(&SimId, &Authority)>,
    session: Option<ResMut<SyncSession>>,
) {
    if let (Some(mut session), Ok((id, authority))) = (session, things.get(retiring.entity))
        && id.get() != 0
    {
        session.note_retired(id.get(), *authority);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
    struct Health(i32);

    #[test]
    fn registered_components_round_trip_onto_another_entity() {
        let mut app = App::new();
        app.add_plugins(SyncPlugin).sync_component::<Health>();
        let transform =
            SimTransform::from_xyz(1.0, 2.0, 3.0).with_rotation(Quat::from_rotation_y(0.5));
        let from = app.world_mut().spawn((transform, Health(7))).id();
        let to = app.world_mut().spawn(SimTransform::default()).id();
        let world = app.world_mut();
        let registry = world.remove_resource::<SyncRegistry>().unwrap();
        let parts = registry.write(world.entity(from));
        assert_eq!(parts.len(), 2);
        let mut entity = world.entity_mut(to);
        for (index, bytes) in &parts {
            assert!(registry.read(*index, &mut entity, bytes));
        }
        // A part this build doesn't know, or bytes that aren't one, are refused.
        assert!(!registry.read(9, &mut entity, &parts[0].1));
        assert!(!registry.read(1, &mut entity, &[0xFF]));
        assert_eq!(world.get::<SimTransform>(to), Some(&transform));
        assert_eq!(world.get::<Health>(to), Some(&Health(7)));
    }
}
