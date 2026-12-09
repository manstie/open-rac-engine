//! The vendor (PLAN.md P1.10): UYA's (`weapons.md`, "The vendor moby": `vendor_update`)
//! [code], a pedestal whose screen wakes as a hero comes near and whose prompt opens his
//! menu, where he buys guns, rounds for the guns he owns, all their rounds at once and Mega
//! upgrades, by UYA's weapons menu ("The vendor's menu": `vendor_weapon_list`,
//! `vendor_list_buttons` and `vendor_buy`) [code].
//! - Every 8th tick a sleeping vendor wakes when a living hero is within 16 u across and
//!   8 u up or down, and an awake one sleeps once none is within 18 u and 10 u; one
//!   standing on it (more than 1 u up, within 0.8 u) puts it to sleep at once. Its screen
//!   fades in by 0.1 a tick while it is awake, and out otherwise.
//! - An awake vendor prompts a hero ([`VendorMenu::prompt`]) within 4 u across and 2 u up
//!   or down who faces it, within 90° of the way to it, standing, walking, skidding or
//!   crouching. While the prompt shows, quick select (Triangle) doesn't open the ring
//!   (0x503B68 tests UYA's prompt); pressed after a tick of it, it starts the vendor's
//!   screen fading out, and his menu opens as it reaches 0.
//!
//! UYA stops the world while its vendor is open. The kit runs the menu over the world, so
//! that co-op peers stay in step, as it does the quick-select ring (PLAN.md §5,
//! 2026-10-22): the menu is part of the simulation, worked only by each tick's
//! `PlayerInput`, and the hero takes no other input while it is open
//! ([`rac_hero::GunHand::selecting`]).
//! - The rows, rebuilt each tick from what he owns, in the armory's order: a rounds row
//!   for each gun he owns that has a price a round and isn't full; buy-all; then each gun
//!   with a price he doesn't own and, with [`VendorTuning::upgrades`] on (UYA's challenge
//!   mode), the upgrade of each gun he owns at the level before the bought one. A rebuilt
//!   list keeps the selection on its gun.
//! - Left and Right (the d-pad's, which are the kit's weapon buttons, or the move stick
//!   pushed) step between rows without wrapping, and again on the 21st, 31st… tick held.
//! - Jump (Cross) on a row he can't buy is refused: a gun or upgrade costing more than
//!   his bolts, rounds for a full gun or when he hasn't one's price, or buy-all with
//!   nothing to fill or too few bolts. Rounds then ask how many, starting from as many as
//!   fit and his bolts buy, which Left and Right change (again every 8 ticks held from 16,
//!   and every tick from 48); the other rows ask once more. Jump buys and quick select
//!   (Triangle) backs out; quick select in the list closes the menu.
//!
//! What it sells, and for how much, follows the world's [`VendorShop`]
//! ("What the vendor stocks", "The loyalty rewards") [code]:
//! - A gun goes on sale once a hero has played the level the stock table pairs it with
//!   ([`VendorTuning::stock`]; `item_for_sale`), or always in challenge mode.
//! - A former Gadgetron employee (an R&C1 save) pays 9/10 for guns and upgrades, rounded
//!   down (`vendor_price`).
//! - A Going Commando vendor ([`VendorKind::GoingCommando`]) lists only GC's five guns on
//!   sale, those he owns as owned, and gives free those his GC save earned.
//!
//! The kit's own: in co-op a vendor serves each hero, waking for either; no prompt while
//! his ring is open or he waits on a vendor; the menu closing as he dies. UYA's prompt
//! also waits for any help message to go, which the kit's HUD times [simplified]. The app
//! fills the [`VendorShop`] (UYA reads it from the save and the memory card, whose row the
//! kit hasn't [simplified]), the Holo Shield Glove's early sale by a story flag (0x14271D)
//! included, as [`VendorShop::early`].

use bevy::prelude::*;
use rac_hero::{Hero, HeroBody, HeroMotion, HeroState};
use rac_input::{Action, PlayerInput, PlayerInputs};
use rac_sim::{SimId, SimTick};
use serde::{Deserialize, Serialize};

use super::{Bolts, PickupSound, PickupSoundKind};
use crate::weapons::{Armory, Arsenal, WeaponId};

/// A vendor, its origin on the ground at the entity's `Transform` (UYA's class 0xB). The
/// game spawns its pedestal's collision and model; this is its simulation.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
#[require(SimId)]
pub struct Vendor {
    /// A hero came near (`vendor_update`'s state 2).
    pub awake: bool,
    /// Its screen's fade, 0 hidden to 1 shown (pvar +0x90); left unclamped, as the game
    /// leaves it, so its steps take the game's ticks.
    pub screen: f32,
    /// A hero's menu is open at it, or opening (states 4 and 3).
    pub in_use: bool,
    /// Which list it opens (pvar +0x94).
    pub kind: VendorKind,
}

/// The list a vendor opens. Every vendor placed in UYA's levels is a weapons vendor; the
/// GC list opens from the read-the-memory-card row, or a vendor of kind 3.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VendorKind {
    #[default]
    Weapons,
    /// Going Commando's guns only (`vendor_gc_mode`, 0x244E84).
    GoingCommando,
}

/// What the world's vendors sell and for how much: UYA keeps it in the save. The app sets
/// it; the simulation only reads it.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct VendorShop {
    /// The levels played, a bit each by UYA's level numbers, the current one included
    /// (`level_reached`, 0x1D5570). By default every one, as the demo is none of UYA's.
    pub played: u64,
    /// UYA's challenge mode: everything on sale (0x142692).
    pub challenge: bool,
    /// A former Gadgetron employee's 10% off guns and upgrades (`vendor_discount`,
    /// 0x244EBC, from `loyalty_flags` 0x01).
    pub discount: bool,
    /// Going Commando guns, by item number, that his GC save made free in the GC list
    /// (`loyalty_flags` 0x02–0x20).
    pub free: Vec<u16>,
    /// Items on sale before their level is played, by item number: UYA sells the Holo
    /// Shield Glove (0x67) so while a story flag (0x14271D) is set.
    pub early: Vec<u16>,
}

impl Default for VendorShop {
    fn default() -> Self {
        Self {
            played: u64::MAX,
            challenge: false,
            discount: false,
            free: Vec::new(),
            early: Vec::new(),
        }
    }
}

impl VendorShop {
    /// Only `level` played, as at the start of UYA's story on it.
    pub fn at_level(level: u8) -> Self {
        Self {
            played: 0,
            ..default()
        }
        .with_played(level)
    }

    /// `level` played too.
    pub fn with_played(mut self, level: u8) -> Self {
        if level < 64 {
            self.played |= 1 << level;
        }
        self
    }

    /// Whether `item` is on sale (`item_for_sale`, 0x4175C8): in challenge mode, while it's
    /// sold early, or once its level is played; never for a negative one. An item the
    /// table doesn't name is always on sale [the kit's own, for armories other than
    /// UYA's].
    pub fn sells(&self, item: u16, tuning: &VendorTuning) -> bool {
        if self.challenge || self.early.contains(&item) {
            return true;
        }
        match tuning.stock.iter().find(|&&(listed, _)| listed == item) {
            Some(&(_, level)) => {
                u8::try_from(level).is_ok_and(|level| level < 64 && self.played & (1 << level) != 0)
            }
            None => true,
        }
    }

    /// A gun's or upgrade's price after the discount (`vendor_price`, 0x4B6C98).
    pub fn discounted(&self, price: u32) -> u32 {
        if self.discount {
            (u64::from(price) * 9 / 10) as u32
        } else {
            price
        }
    }
}

/// How the menu is worked, UYA's by default (`weapons.md`, "The vendor's menu").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VendorTuning {
    /// Held Left or Right steps between rows again on each tick held past `row_after`
    /// that is 1 modulo `row_every` (`vendor_list_buttons`: 15 and 10) [code].
    pub row_after: u32,
    pub row_every: u32,
    /// Held, they change the count of rounds again on each tick held past `count_after`
    /// that is a multiple of `count_every`, and on every tick past `count_fast_after`
    /// (`vendor_buy`: 15, 8 and 47) [code].
    pub count_after: u32,
    pub count_every: u32,
    pub count_fast_after: u32,
    /// The move stick pushed this far, in stick counts, is Left or Right [placeholder].
    pub stick: i8,
    /// Sells upgrades to the bought level, as UYA does only in challenge mode [code].
    pub upgrades: bool,
    /// A vendor checks whether to wake or sleep on ticks that are multiples of this
    /// (`vendor_update`: the frame count & 7) [code].
    pub check_every: u64,
    /// It wakes with a hero this near across and up or down, and sleeps once none is
    /// within the sleep pair (16, 8, 18 and 10 u) [code].
    pub wake_reach: f32,
    pub wake_height: f32,
    pub sleep_reach: f32,
    pub sleep_height: f32,
    /// A hero more than `on_top_height` above its origin and within `on_top_reach` across
    /// stands on it (1 and 0.8 u) [code].
    pub on_top_height: f32,
    pub on_top_reach: f32,
    /// It prompts a hero this near across and up or down (4 and 2 u) [code].
    pub reach: f32,
    pub reach_height: f32,
    /// Its screen fades in and out by this each tick (0.1) [code].
    pub fade_step: f32,
    /// The level each item goes on sale at, by item number; never for a negative level
    /// (`vendor_stock_levels`, 0x2D1580, Veldin's copy) [data].
    pub stock: Vec<(u16, i8)>,
    /// Going Commando's guns, by item number: the GC list's (`vendor_gc_lines`) [code].
    pub going_commando: Vec<u16>,
}

/// UYA's stock table: each gun's item and the level it goes on sale at.
const UYA_STOCK: [(u16, i8); 20] = [
    (0x27, 1),  // Shock Blaster, Veldin
    (0x77, 1),  // Nitro Launcher
    (0x2F, 2),  // N60 Storm, Florana
    (0x7F, 2),  // Plasma Whip
    (0x37, 3),  // Infector, Starship Phoenix
    (0x87, 3),  // Suck Cannon
    (0x47, 4),  // Spitting Hydra, Marcadia
    (0x57, 7),  // Agents of Doom, Annihilation Nation
    (0x6F, 8),  // Flux Rifle, Aquatos
    (0x3F, 9),  // Annihilator, Tyhrranosis
    (0x67, 9),  // Holo Shield Glove
    (0x4F, 11), // Disc Blade Gun, Obani Gemini
    (0x5F, 13), // Rift Inducer, Holostar Studios
    (0x8F, 18), // Qwack-O-Ray, Aridia
    (0x97, -2), // RY3NO, never
    (0x15, 8),  // Miniturret Glove, Aquatos
    (0x11, 8),  // Lava Gun
    (0x10, 14), // Plasma Coil, Koros
    (0x13, 19), // Bouncer, Qwark's Hideout
    (0x16, 22), // Shield Charger, Command Center
];

/// Going Commando's five, by item.
const GOING_COMMANDO: [u16; 5] = [0x15, 0x11, 0x13, 0x16, 0x10];

impl Default for VendorTuning {
    fn default() -> Self {
        Self {
            row_after: 15,
            row_every: 10,
            count_after: 15,
            count_every: 8,
            count_fast_after: 47,
            stick: 64,
            upgrades: false,
            check_every: 8,
            wake_reach: 16.0,
            wake_height: 8.0,
            sleep_reach: 18.0,
            sleep_height: 10.0,
            on_top_height: 1.0,
            on_top_reach: 0.8,
            reach: 4.0,
            reach_height: 2.0,
            fade_step: 0.1,
            stock: UYA_STOCK.to_vec(),
            going_commando: GOING_COMMANDO.to_vec(),
        }
    }
}

/// Where a hero stands from a vendor at `at`: how far across, and how far his feet are
/// above its origin.
fn offset(hero: &HeroMotion, at: Vec3) -> (f32, f32) {
    let to = hero.position - at;
    (Vec2::new(to.x, to.z).length(), to.y)
}

fn stands_on(hero: &HeroMotion, at: Vec3, tuning: &VendorTuning) -> bool {
    let (across, up) = offset(hero, at);
    up > tuning.on_top_height && across < tuning.on_top_reach
}

/// Whether a vendor at `at` prompts the hero (`vendor_update`'s state 2) [code].
pub fn prompts(hero: &HeroMotion, at: Vec3, tuning: &VendorTuning) -> bool {
    let (across, up) = offset(hero, at);
    let standing = matches!(
        hero.state,
        HeroState::Idle
            | HeroState::Look
            | HeroState::Walk
            | HeroState::Skid
            | HeroState::Crouch
            | HeroState::Landed(_)
    );
    let to = at - hero.position;
    let facing = hero.facing();
    // Within 90° of the way to it.
    let faces = facing.x * to.x + facing.z * to.z >= 0.0;
    standing && across <= tuning.reach && up.abs() <= tuning.reach_height && faces
}

/// A row of the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// Rounds for a gun he owns.
    Rounds(WeaponId),
    /// Every gun he owns filled.
    BuyAll,
    /// A gun he doesn't own.
    Gun(WeaponId),
    /// A gun's upgrade to the bought level.
    Upgrade(WeaponId),
    /// In the GC list, a gun his Going Commando save made free (row +0x10).
    Free(WeaponId),
    /// In the GC list, a gun he owns (row +0x04): not for sale.
    Owned(WeaponId),
}

impl Row {
    pub fn weapon(self) -> Option<WeaponId> {
        match self {
            Row::Rounds(weapon)
            | Row::Gun(weapon)
            | Row::Upgrade(weapon)
            | Row::Free(weapon)
            | Row::Owned(weapon) => Some(weapon),
            Row::BuyAll => None,
        }
    }
}

/// Where the open menu is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Choosing a row.
    List,
    /// Choosing how many rounds to buy.
    Count(u32),
    /// Asked to buy the row once more.
    Confirm,
}

/// What a press last did, for a HUD's sounds and words (UYA's sounds 7, 2 and 0, and
/// messages 0x17A and 0x17B).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    Bought,
    /// Jump on a row he can't buy.
    Refused,
    /// Too few bolts by the time he confirmed.
    Short,
    /// Backed out of a count or a confirm.
    Back,
}

/// What the menu sounds for (`weapons.md`, "Their sounds": the vendor class's 3, 1, 2,
/// 1, 0, 7 and 5).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, Deserialize,
)]
pub enum VendorSound {
    Opened,
    /// The selection moved to another row.
    Moved,
    /// Jump on a row he can't buy.
    Refused,
    /// The count of rounds changed.
    Counted,
    /// Backed out of a count or a confirm.
    Back,
    /// Too few bolts by the time he confirmed.
    Short,
    Bought,
    Closed,
}

/// The menu on screen.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenMenu {
    /// The vendor's list.
    pub kind: VendorKind,
    pub rows: Vec<Row>,
    pub selected: usize,
    pub stage: Stage,
    /// What a press last did, and the ticks since.
    pub said: Option<(Said, u32)>,
}

impl OpenMenu {
    pub fn row(&self) -> Row {
        self.rows[self.selected]
    }
}

/// A hero's vendor menu. Every hero with [`Bolts`] has one.
#[derive(Component, Debug, Default, Clone, PartialEq)]
pub struct VendorMenu {
    pub open: Option<OpenMenu>,
    /// A vendor's prompt shows him ("Activate Vendor"), as it does while one opens for
    /// him; it holds quick select off.
    pub prompt: bool,
    /// The vendor opening for him, until its screen has faded out.
    waiting: Option<SimId>,
    /// The vendor his menu is open at.
    at: Option<SimId>,
    /// Ticks Left and Right have been held (UYA's 0x1E1008 and 0x1E100C).
    left: u32,
    right: u32,
}

/// The menu's rows for what he owns and what the shop sells (`vendor_weapon_list`,
/// 0x4B6E88; the GC list's `vendor_gc_lines`, 0x4BE2F8). A GC list with none of GC's guns
/// on sale is empty, and doesn't open.
pub fn rows(
    arsenal: &Arsenal,
    armory: &Armory,
    tuning: &VendorTuning,
    shop: &VendorShop,
    kind: VendorKind,
) -> Vec<Row> {
    let weapons = || (0..armory.weapons.len()).map(WeaponId);
    if kind == VendorKind::GoingCommando {
        return weapons()
            .filter_map(|weapon| {
                let def = armory.get(weapon)?;
                (tuning.going_commando.contains(&def.item) && shop.sells(def.item, tuning))
                    .then_some(if arsenal.gun(weapon).is_some() {
                        Row::Owned(weapon)
                    } else if shop.free.contains(&def.item) {
                        Row::Free(weapon)
                    } else {
                        Row::Gun(weapon)
                    })
            })
            .collect();
    }
    let mut rows: Vec<Row> = weapons()
        .filter(|&weapon| round_room(arsenal, armory, weapon).is_some_and(|(room, _)| room > 0))
        .map(Row::Rounds)
        .collect();
    rows.push(Row::BuyAll);
    let bought = armory.rules.bought_level;
    for weapon in weapons() {
        let Some(def) = armory.get(weapon) else {
            continue;
        };
        match arsenal.gun(weapon) {
            None if def.price > 0 && shop.sells(def.item, tuning) => rows.push(Row::Gun(weapon)),
            Some(gun)
                if tuning.upgrades
                    && def.upgrade_price > 0
                    && gun.level + 1 == bought
                    && usize::from(bought) < def.levels.len() =>
            {
                rows.push(Row::Upgrade(weapon));
            }
            _ => {}
        }
    }
    rows
}

/// The room left in a gun he owns and its price a round, if the vendor sells its rounds.
fn round_room(arsenal: &Arsenal, armory: &Armory, weapon: WeaponId) -> Option<(u32, u32)> {
    let (def, gun) = (armory.get(weapon)?, arsenal.gun(weapon)?);
    let level = def.level(gun.level);
    (level.round_price > 0 && level.ammo > 0)
        .then_some((level.ammo.saturating_sub(gun.ammo), level.round_price))
}

/// What filling every gun he owns costs: each one's room × its price a round
/// (`vendor_draw_weapons`, 0x4BEED8).
pub fn buy_all_price(arsenal: &Arsenal, armory: &Armory) -> u32 {
    arsenal
        .guns
        .iter()
        .filter_map(|gun| round_room(arsenal, armory, gun.weapon))
        .fold(0u32, |total, (room, price)| {
            total.saturating_add(room.saturating_mul(price))
        })
}

/// What a row costs: a gun's or upgrade's price (after the shop's discount), one round,
/// or buy-all's total; nothing for a free or owned gun.
pub fn price(row: Row, arsenal: &Arsenal, armory: &Armory, shop: &VendorShop) -> u32 {
    match row {
        Row::Rounds(weapon) => round_room(arsenal, armory, weapon).map_or(0, |(_, price)| price),
        Row::BuyAll => buy_all_price(arsenal, armory),
        Row::Gun(weapon) => shop.discounted(armory.get(weapon).map_or(0, |def| def.price)),
        Row::Upgrade(weapon) => {
            shop.discounted(armory.get(weapon).map_or(0, |def| def.upgrade_price))
        }
        Row::Free(_) | Row::Owned(_) => 0,
    }
}

/// The most rounds of `weapon` he can buy now: as many as fit, or as his bolts buy.
pub fn most_rounds(arsenal: &Arsenal, armory: &Armory, weapon: WeaponId, bolts: u32) -> u32 {
    round_room(arsenal, armory, weapon).map_or(0, |(room, price)| room.min(bolts / price))
}

/// Whether Jump on the row goes on to buy it, rather than being refused
/// (`vendor_list_buttons`, 0x4B9A80).
pub fn can_buy(
    row: Row,
    arsenal: &Arsenal,
    armory: &Armory,
    shop: &VendorShop,
    bolts: u32,
) -> bool {
    match row {
        Row::Rounds(weapon) => most_rounds(arsenal, armory, weapon, bolts) > 0,
        Row::BuyAll => (1..=bolts).contains(&buy_all_price(arsenal, armory)),
        Row::Gun(weapon) | Row::Free(weapon) => {
            arsenal.gun(weapon).is_none() && price(row, arsenal, armory, shop) <= bolts
        }
        Row::Upgrade(_) => price(row, arsenal, armory, shop) <= bolts,
        Row::Owned(_) => false,
    }
}

/// Buys the row, `rounds` of it for a rounds row, returning whether he could
/// (`vendor_buy`, 0x4B8560). His bolts never go below 0.
pub fn buy(
    row: Row,
    rounds: u32,
    arsenal: &mut Arsenal,
    bolts: &mut Bolts,
    armory: &Armory,
    shop: &VendorShop,
) -> bool {
    let unit = price(row, arsenal, armory, shop);
    let cost = match row {
        Row::Rounds(_) => unit.saturating_mul(rounds),
        _ => unit,
    };
    if rounds == 0 || cost > bolts.0 || !can_buy(row, arsenal, armory, shop, bolts.0) {
        return false;
    }
    match row {
        Row::Rounds(weapon) => {
            // Only the rounds that fit are paid for.
            let left = arsenal.add_ammo(weapon, rounds, armory);
            bolts.0 -= unit * (rounds - left);
            return true;
        }
        Row::BuyAll => {
            for weapon in arsenal
                .guns
                .iter()
                .map(|gun| gun.weapon)
                .collect::<Vec<_>>()
            {
                if round_room(arsenal, armory, weapon).is_some() {
                    arsenal.add_ammo(weapon, u32::MAX, armory);
                }
            }
        }
        Row::Gun(weapon) | Row::Free(weapon) => arsenal.give(weapon, armory),
        Row::Owned(_) => return false,
        Row::Upgrade(weapon) => {
            if arsenal.buy_upgrade(weapon, armory).is_none() {
                return false;
            }
        }
    }
    bolts.0 -= cost;
    true
}

/// Left and Right this tick: pressed, or stepping again while held.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Steps {
    left: bool,
    right: bool,
}

impl VendorMenu {
    /// Counts how long Left and Right have been held (`vendor_frame`, 0x4BA3E0).
    fn hold(&mut self, input: &PlayerInput, tuning: &VendorTuning) {
        let stick = input.move_stick[0];
        let left = input.held(Action::PrevWeapon) || stick <= -tuning.stick;
        let right = input.held(Action::NextWeapon) || stick >= tuning.stick;
        self.left = if left { self.left.saturating_add(1) } else { 0 };
        self.right = if right {
            self.right.saturating_add(1)
        } else {
            0
        };
    }

    /// The steps Left and Right take, held this many ticks, by `again`.
    fn steps(&self, input: &PlayerInput, again: impl Fn(u32) -> bool) -> Steps {
        Steps {
            left: input.pressed(Action::PrevWeapon) || self.left == 1 || again(self.left),
            right: input.pressed(Action::NextWeapon) || self.right == 1 || again(self.right),
        }
    }

    /// One tick of the menu, worked by `input`; returns what it sounds for.
    pub fn update(
        &mut self,
        input: &PlayerInput,
        arsenal: &mut Arsenal,
        bolts: &mut Bolts,
        armory: &Armory,
        tuning: &VendorTuning,
        shop: &VendorShop,
    ) -> Vec<VendorSound> {
        let mut sounds = Vec::new();
        self.hold(input, tuning);
        let row_steps = self.steps(input, |held| {
            held > tuning.row_after && held % tuning.row_every.max(1) == 1
        });
        let count_steps = self.steps(input, |held| {
            (held > tuning.count_after && held % tuning.count_every.max(1) == 0)
                || held > tuning.count_fast_after
        });
        // The count ticks only on a press, or on held ticks that are multiples of 4 from
        // 16 (`vendor_buy`).
        let ticks = |held: u32| held < 16 || held.is_multiple_of(4);
        let (left_ticks, right_ticks) = (ticks(self.left), ticks(self.right));
        let Some(open) = &mut self.open else {
            return sounds;
        };
        if let Some((_, ticks)) = &mut open.said {
            *ticks = ticks.saturating_add(1);
        }
        refresh(open, arsenal, armory, tuning, shop, bolts.0);
        let back = input.pressed(Action::QuickSelect);
        let buy_pressed = input.pressed(Action::Jump);
        let row = open.row();
        match open.stage {
            Stage::List => {
                if back {
                    self.open = None;
                    sounds.push(VendorSound::Closed);
                    return sounds;
                }
                if row_steps.right && open.selected + 1 < open.rows.len() {
                    open.selected += 1;
                    sounds.push(VendorSound::Moved);
                }
                if row_steps.left && open.selected > 0 {
                    open.selected -= 1;
                    sounds.push(VendorSound::Moved);
                }
                if buy_pressed {
                    let row = open.row();
                    if !can_buy(row, arsenal, armory, shop, bolts.0) {
                        open.said = Some((Said::Refused, 0));
                        sounds.push(VendorSound::Refused);
                    } else if let Row::Rounds(weapon) = row {
                        open.stage = Stage::Count(most_rounds(arsenal, armory, weapon, bolts.0));
                    } else {
                        open.stage = Stage::Confirm;
                    }
                }
            }
            Stage::Count(count) => {
                let most = row
                    .weapon()
                    .map_or(0, |weapon| most_rounds(arsenal, armory, weapon, bolts.0));
                let mut count = count;
                if count_steps.left && count > 1 {
                    count -= 1;
                    if left_ticks {
                        sounds.push(VendorSound::Counted);
                    }
                }
                if count_steps.right && count < most {
                    count += 1;
                    if right_ticks {
                        sounds.push(VendorSound::Counted);
                    }
                }
                open.stage = Stage::Count(count);
                if back {
                    open.stage = Stage::List;
                    open.said = Some((Said::Back, 0));
                    sounds.push(VendorSound::Back);
                } else if buy_pressed {
                    let bought = buy(row, count, arsenal, bolts, armory, shop);
                    sounds.push(said(open, bought));
                }
            }
            Stage::Confirm => {
                if back {
                    open.stage = Stage::List;
                    open.said = Some((Said::Back, 0));
                    sounds.push(VendorSound::Back);
                } else if buy_pressed {
                    let bought = buy(row, 1, arsenal, bolts, armory, shop);
                    sounds.push(said(open, bought));
                }
            }
        }
        refresh(open, arsenal, armory, tuning, shop, bolts.0);
        sounds
    }
}

/// Back to the list after a purchase, saying how it went.
fn said(open: &mut OpenMenu, bought: bool) -> VendorSound {
    open.stage = Stage::List;
    if bought {
        open.said = Some((Said::Bought, 0));
        VendorSound::Bought
    } else {
        open.said = Some((Said::Short, 0));
        VendorSound::Short
    }
}

/// Rebuilds the rows for what he owns now, keeping the selection on its gun, and leaves a
/// count or confirm whose row has gone; a count stays within what he can buy.
fn refresh(
    open: &mut OpenMenu,
    arsenal: &Arsenal,
    armory: &Armory,
    tuning: &VendorTuning,
    shop: &VendorShop,
    bolts: u32,
) {
    let rows = rows(arsenal, armory, tuning, shop, open.kind);
    if rows.is_empty() {
        return;
    }
    let was = open.rows.get(open.selected).copied();
    if rows != open.rows {
        // UYA keeps the selection on the row with the same item; buy-all has none.
        open.selected = was
            .and_then(|was| rows.iter().position(|row| row.weapon() == was.weapon()))
            .unwrap_or(open.selected)
            .min(rows.len() - 1);
        open.rows = rows;
    }
    if open.stage != Stage::List && Some(open.row()) != was {
        open.stage = Stage::List;
    }
    if let (Stage::Count(count), Row::Rounds(weapon)) = (open.stage, open.row()) {
        let most = most_rounds(arsenal, armory, weapon, bolts);
        open.stage = if most == 0 {
            Stage::List
        } else {
            Stage::Count(count.clamp(1, most))
        };
    }
}

/// Wakes and sleeps the vendors, shows each living hero the prompt of one he stands
/// before, opens his menu at it on quick select, closes it as he dies, and works each open
/// menu by his input, in player order.
#[allow(clippy::type_complexity)]
pub(crate) fn run_vendors(
    tuning: Res<super::PickupTuning>,
    armory: Res<Armory>,
    shop: Res<VendorShop>,
    inputs: Res<PlayerInputs>,
    tick: Res<SimTick>,
    mut vendors: Query<(&SimId, &mut Vendor, &Transform)>,
    mut heroes: Query<(&Hero, &HeroBody, &mut Arsenal, &mut Bolts, &mut VendorMenu)>,
    mut sounds: MessageWriter<PickupSound>,
) {
    let mut sound = |kind| {
        sounds.write(PickupSound {
            kind: PickupSoundKind::Vendor(kind),
            at: None,
            bolts: 0,
        });
    };
    let tuning = &tuning.vendor;
    let mut vendors: Vec<_> = vendors.iter_mut().collect();
    vendors.sort_by_key(|(id, ..)| **id);
    let mut heroes: Vec<_> = heroes.iter_mut().collect();
    heroes.sort_by_key(|(hero, ..)| hero.player);

    for (hero, body, arsenal, bolts, menu) in &mut heroes {
        let motion = &body.0;
        let input = inputs.get(hero.player);
        if motion.state == HeroState::Dead {
            menu.open = None;
            menu.waiting = None;
            menu.at = None;
            menu.prompt = false;
            continue;
        }
        if menu.open.is_some() {
            for kind in menu.update(&input, arsenal, bolts, &armory, tuning, &shop) {
                sound(kind);
            }
            if menu.open.is_none() {
                menu.at = None;
            }
            menu.prompt = false;
            continue;
        }
        if let Some(waiting) = menu.waiting {
            match vendors.iter().find(|(id, ..)| **id == waiting) {
                Some((_, vendor, _)) if vendor.screen <= 0.0 => {
                    // Nothing pressed as it opens counts.
                    menu.hold(&input, tuning);
                    let rows = rows(arsenal, &armory, tuning, &shop, vendor.kind);
                    menu.waiting = None;
                    menu.prompt = false;
                    if rows.is_empty() {
                        continue;
                    }
                    menu.open = Some(OpenMenu {
                        kind: vendor.kind,
                        rows,
                        selected: 0,
                        stage: Stage::List,
                        said: None,
                    });
                    menu.at = Some(waiting);
                    sound(VendorSound::Opened);
                }
                Some(_) => menu.prompt = true,
                None => {
                    menu.waiting = None;
                    menu.prompt = false;
                }
            }
            continue;
        }
        let before = (arsenal.quick.open.is_none())
            .then(|| {
                vendors.iter().find(|(_, vendor, transform)| {
                    vendor.awake && prompts(motion, transform.translation, tuning)
                })
            })
            .flatten()
            .map(|(id, ..)| **id);
        // Quick select opens it only once the prompt has shown a tick, so the ring, which
        // reads the prompt before this runs, never opens with it.
        if menu.prompt
            && let Some(vendor) = before
            && input.pressed(Action::QuickSelect)
        {
            menu.waiting = Some(vendor);
            if let Some((_, vendor, _)) = vendors.iter_mut().find(|(id, ..)| **id == vendor) {
                vendor.in_use = true;
            }
        }
        menu.prompt = before.is_some();
    }

    let check = tick.0.is_multiple_of(tuning.check_every.max(1));
    for (id, vendor, transform) in &mut vendors {
        let at = transform.translation;
        let living = || {
            heroes
                .iter()
                .map(|(_, body, ..)| &body.0)
                .filter(|motion| motion.state != HeroState::Dead)
        };
        let on_top = living().any(|motion| stands_on(motion, at, tuning));
        let within = |reach: f32, height: f32| {
            living().any(|motion| {
                let (across, up) = offset(motion, at);
                across <= reach && up.abs() <= height && !stands_on(motion, at, tuning)
            })
        };
        if vendor.awake {
            if on_top || (check && !within(tuning.sleep_reach, tuning.sleep_height)) {
                vendor.awake = false;
            }
        } else if check && within(tuning.wake_reach, tuning.wake_height) {
            vendor.awake = true;
        }
        vendor.in_use = heroes
            .iter()
            .any(|(.., menu)| menu.waiting == Some(**id) || menu.at == Some(**id));
        // The game steps the fade without clamping it (`vendor_update`).
        if vendor.awake && !vendor.in_use {
            if vendor.screen < 1.0 {
                vendor.screen += tuning.fade_step;
            }
        } else if vendor.screen > 0.0 {
            vendor.screen -= tuning.fade_step;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rac_input::Buttons;

    const BLASTER: WeaponId = WeaponId(0);
    const N60: WeaponId = WeaponId(1);

    fn n60_round() -> u32 {
        Armory::uya().get(N60).unwrap().level(0).round_price
    }

    /// The Shock Blaster and the N60 owned at V1 with these rounds.
    fn owning(blaster: u32, n60: u32) -> Arsenal {
        let armory = Armory::uya();
        let mut arsenal = Arsenal::default();
        arsenal.give(BLASTER, &armory);
        arsenal.give(N60, &armory);
        arsenal.gun_mut(BLASTER).unwrap().ammo = blaster;
        arsenal.gun_mut(N60).unwrap().ammo = n60;
        arsenal
    }

    fn press(actions: &[Action]) -> PlayerInput {
        let mut buttons = Buttons::NONE;
        for &action in actions {
            buttons.insert(action);
        }
        PlayerInput {
            held: buttons,
            pressed: buttons,
            ..default()
        }
    }

    fn hold(actions: &[Action]) -> PlayerInput {
        PlayerInput {
            pressed: Buttons::NONE,
            ..press(actions)
        }
    }

    /// A menu open on its first row.
    fn open(arsenal: &Arsenal, armory: &Armory, tuning: &VendorTuning) -> VendorMenu {
        VendorMenu {
            open: Some(OpenMenu {
                kind: VendorKind::Weapons,
                rows: rows(
                    arsenal,
                    armory,
                    tuning,
                    &VendorShop::default(),
                    VendorKind::Weapons,
                ),
                selected: 0,
                stage: Stage::List,
                said: None,
            }),
            ..default()
        }
    }

    #[test]
    fn the_rows_are_rounds_for_guns_not_full_then_buy_all_then_guns_for_sale() {
        let armory = Armory::uya();
        let tuning = VendorTuning::default();
        let arsenal = owning(30, 100);
        let list = rows(
            &arsenal,
            &armory,
            &tuning,
            &VendorShop::default(),
            VendorKind::Weapons,
        );
        // The Blaster is full; the N60 isn't.
        assert_eq!(&list[..2], &[Row::Rounds(N60), Row::BuyAll]);
        // Every gun with a price he doesn't own, in the armory's order: not the free
        // Nitro Launcher, nor the two he owns, nor RY3NO, which UYA never sells.
        let for_sale: Vec<_> = armory
            .weapons
            .iter()
            .enumerate()
            .filter(|(id, def)| def.price > 0 && *id != N60.0 && def.name != "RY3NO")
            .map(|(id, _)| Row::Gun(WeaponId(id)))
            .collect();
        assert_eq!(&list[2..], &for_sale[..]);
        assert!(!list.iter().any(|row| matches!(row, Row::Upgrade(_))));

        // Upgrades only when sold, and only from the level before the bought one.
        let upgrades = VendorTuning {
            upgrades: true,
            ..tuning
        };
        let mut arsenal = arsenal;
        arsenal.gun_mut(N60).unwrap().level = armory.rules.bought_level - 1;
        let list = rows(
            &arsenal,
            &armory,
            &upgrades,
            &VendorShop::default(),
            VendorKind::Weapons,
        );
        assert_eq!(
            list.iter()
                .filter(|row| matches!(row, Row::Upgrade(_)))
                .collect::<Vec<_>>(),
            [&Row::Upgrade(N60)]
        );
    }

    #[test]
    fn buy_all_costs_every_gun_s_room_at_its_price_a_round() {
        let armory = Armory::uya();
        let blaster_round = armory.get(BLASTER).unwrap().level(0).round_price;
        let arsenal = owning(20, 100);
        let total = 10 * blaster_round + 50 * n60_round();
        assert_eq!(buy_all_price(&arsenal, &armory), total);
        assert!(!can_buy(
            Row::BuyAll,
            &arsenal,
            &armory,
            &VendorShop::default(),
            total - 1
        ));
        let mut arsenal = arsenal;
        let mut bolts = Bolts(total + 7);
        assert!(buy(
            Row::BuyAll,
            1,
            &mut arsenal,
            &mut bolts,
            &armory,
            &VendorShop::default()
        ));
        assert_eq!(bolts.0, 7);
        assert_eq!(arsenal.gun(BLASTER).unwrap().ammo, 30);
        assert_eq!(arsenal.gun(N60).unwrap().ammo, 150);
        // Nothing left to fill: refused.
        assert!(!can_buy(
            Row::BuyAll,
            &arsenal,
            &armory,
            &VendorShop::default(),
            1_000_000
        ));
    }

    #[test]
    fn rounds_start_at_what_fits_and_the_bolts_buy_and_left_and_right_change_them() {
        let armory = Armory::uya();
        let tuning = VendorTuning::default();
        let price = n60_round();
        let mut arsenal = owning(30, 140);
        let mut bolts = Bolts(price * 6);
        let mut menu = open(&arsenal, &armory, &tuning);
        let mut tick = |menu: &mut VendorMenu, input: PlayerInput, arsenal: &mut Arsenal| {
            menu.update(
                &input,
                arsenal,
                &mut bolts,
                &armory,
                &tuning,
                &VendorShop::default(),
            );
        };
        tick(&mut menu, press(&[Action::Jump]), &mut arsenal);
        // The bolts buy 6, the gun has room for 10.
        assert_eq!(menu.open.as_ref().unwrap().stage, Stage::Count(6));
        tick(&mut menu, press(&[Action::NextWeapon]), &mut arsenal);
        assert_eq!(menu.open.as_ref().unwrap().stage, Stage::Count(6));
        tick(&mut menu, PlayerInput::default(), &mut arsenal);
        tick(&mut menu, press(&[Action::PrevWeapon]), &mut arsenal);
        tick(&mut menu, PlayerInput::default(), &mut arsenal);
        tick(&mut menu, press(&[Action::PrevWeapon]), &mut arsenal);
        assert_eq!(menu.open.as_ref().unwrap().stage, Stage::Count(4));
        tick(&mut menu, PlayerInput::default(), &mut arsenal);
        tick(&mut menu, press(&[Action::Jump]), &mut arsenal);
        let open = menu.open.as_ref().unwrap();
        assert_eq!(open.stage, Stage::List);
        assert_eq!(open.said, Some((Said::Bought, 0)));
        assert_eq!(arsenal.gun(N60).unwrap().ammo, 144);
        assert_eq!(bolts.0, price * 2);
    }

    #[test]
    fn held_left_counts_down_on_uya_s_ticks() {
        let armory = Armory::uya();
        let tuning = VendorTuning::default();
        let mut arsenal = owning(30, 0);
        let mut bolts = Bolts(1_000_000);
        let mut menu = open(&arsenal, &armory, &tuning);
        menu.update(
            &press(&[Action::Jump]),
            &mut arsenal,
            &mut bolts,
            &armory,
            &tuning,
            &VendorShop::default(),
        );
        menu.update(
            &PlayerInput::default(),
            &mut arsenal,
            &mut bolts,
            &armory,
            &tuning,
            &VendorShop::default(),
        );
        assert_eq!(menu.open.as_ref().unwrap().stage, Stage::Count(150));
        // Held 60 ticks: the press, then 16, 24, 32 and 40, then every tick from 48.
        let mut counts = Vec::new();
        for held in 1..=60 {
            let input = if held == 1 {
                press(&[Action::PrevWeapon])
            } else {
                hold(&[Action::PrevWeapon])
            };
            menu.update(
                &input,
                &mut arsenal,
                &mut bolts,
                &armory,
                &tuning,
                &VendorShop::default(),
            );
            let Stage::Count(count) = menu.open.as_ref().unwrap().stage else {
                panic!();
            };
            counts.push(count);
        }
        assert_eq!(counts[0], 149);
        assert_eq!(counts[46], 145);
        assert_eq!(counts[59], 145 - 13);
    }

    #[test]
    fn rows_step_without_wrapping_and_again_on_the_21st_tick_held() {
        let armory = Armory::uya();
        let tuning = VendorTuning::default();
        let mut arsenal = owning(30, 150);
        let mut bolts = Bolts(0);
        let mut menu = open(&arsenal, &armory, &tuning);
        let selected = |menu: &VendorMenu| menu.open.as_ref().unwrap().selected;
        menu.update(
            &press(&[Action::PrevWeapon]),
            &mut arsenal,
            &mut bolts,
            &armory,
            &tuning,
            &VendorShop::default(),
        );
        assert_eq!(selected(&menu), 0);
        let mut at = Vec::new();
        for _ in 1..=31 {
            let input = PlayerInput {
                move_stick: [127, 0],
                ..default()
            };
            menu.update(
                &input,
                &mut arsenal,
                &mut bolts,
                &armory,
                &tuning,
                &VendorShop::default(),
            );
            at.push(selected(&menu));
        }
        assert_eq!(at[0], 1);
        assert_eq!(at[19], 1);
        assert_eq!(at[20], 2);
        assert_eq!(at[30], 3);
        // The last row and no further.
        let last = menu.open.as_ref().unwrap().rows.len() - 1;
        for _ in 0..last + 2 {
            menu.update(
                &PlayerInput::default(),
                &mut arsenal,
                &mut bolts,
                &armory,
                &tuning,
                &VendorShop::default(),
            );
            menu.update(
                &press(&[Action::NextWeapon]),
                &mut arsenal,
                &mut bolts,
                &armory,
                &tuning,
                &VendorShop::default(),
            );
        }
        assert_eq!(selected(&menu), last);
    }

    #[test]
    fn a_gun_he_cannot_pay_for_is_refused_and_one_he_can_is_his_after_a_confirm() {
        let armory = Armory::uya();
        let tuning = VendorTuning::default();
        let mut arsenal = owning(30, 150);
        let menu_rows = rows(
            &arsenal,
            &armory,
            &tuning,
            &VendorShop::default(),
            VendorKind::Weapons,
        );
        let at = menu_rows
            .iter()
            .position(|row| matches!(row, Row::Gun(_)))
            .unwrap();
        let Row::Gun(gun) = menu_rows[at] else {
            unreachable!()
        };
        let cost = armory.get(gun).unwrap().price;
        let mut bolts = Bolts(cost - 1);
        let mut menu = open(&arsenal, &armory, &tuning);
        menu.open.as_mut().unwrap().selected = at;
        menu.update(
            &press(&[Action::Jump]),
            &mut arsenal,
            &mut bolts,
            &armory,
            &tuning,
            &VendorShop::default(),
        );
        let open = menu.open.as_ref().unwrap();
        assert_eq!(
            (open.stage, open.said),
            (Stage::List, Some((Said::Refused, 0)))
        );

        bolts.0 = cost + 5;
        menu.update(
            &PlayerInput::default(),
            &mut arsenal,
            &mut bolts,
            &armory,
            &tuning,
            &VendorShop::default(),
        );
        menu.update(
            &press(&[Action::Jump]),
            &mut arsenal,
            &mut bolts,
            &armory,
            &tuning,
            &VendorShop::default(),
        );
        assert_eq!(menu.open.as_ref().unwrap().stage, Stage::Confirm);
        // Backing out buys nothing.
        menu.update(
            &press(&[Action::QuickSelect]),
            &mut arsenal,
            &mut bolts,
            &armory,
            &tuning,
            &VendorShop::default(),
        );
        assert_eq!(menu.open.as_ref().unwrap().stage, Stage::List);
        assert!(arsenal.gun(gun).is_none());
        menu.update(
            &press(&[Action::Jump]),
            &mut arsenal,
            &mut bolts,
            &armory,
            &tuning,
            &VendorShop::default(),
        );
        menu.update(
            &PlayerInput::default(),
            &mut arsenal,
            &mut bolts,
            &armory,
            &tuning,
            &VendorShop::default(),
        );
        menu.update(
            &press(&[Action::Jump]),
            &mut arsenal,
            &mut bolts,
            &armory,
            &tuning,
            &VendorShop::default(),
        );
        assert!(arsenal.gun(gun).is_some());
        assert_eq!(bolts.0, 5);
        // Its row has gone; the selection stays in the list.
        let open = menu.open.as_ref().unwrap();
        assert!(!open.rows.contains(&Row::Gun(gun)));
        assert!(open.selected < open.rows.len());
        // Quick select in the list closes the menu.
        menu.update(
            &press(&[Action::QuickSelect]),
            &mut arsenal,
            &mut bolts,
            &armory,
            &tuning,
            &VendorShop::default(),
        );
        assert!(menu.open.is_none());
    }

    #[test]
    fn the_menu_sounds_as_uya_s_does() {
        let armory = Armory::uya();
        let tuning = VendorTuning::default();
        let mut arsenal = owning(30, 0);
        let mut bolts = Bolts(1_000_000);
        let mut menu = open(&arsenal, &armory, &tuning);
        let mut tick = |menu: &mut VendorMenu, input: PlayerInput| {
            menu.update(
                &input,
                &mut arsenal,
                &mut bolts,
                &armory,
                &tuning,
                &VendorShop::default(),
            )
        };
        use VendorSound::*;
        assert_eq!(tick(&mut menu, press(&[Action::NextWeapon])), [Moved]);
        assert_eq!(tick(&mut menu, PlayerInput::default()), []);
        assert_eq!(tick(&mut menu, press(&[Action::PrevWeapon])), [Moved]);
        assert_eq!(tick(&mut menu, PlayerInput::default()), []);
        // Nowhere to go, nothing to hear.
        assert_eq!(tick(&mut menu, press(&[Action::PrevWeapon])), []);
        assert_eq!(tick(&mut menu, PlayerInput::default()), []);
        // The N60's 150 rounds: Left held ticks on its press, at 16, 24, 32 and 40, then
        // every fourth tick from 48.
        assert_eq!(tick(&mut menu, press(&[Action::Jump])), []);
        let mut counted = Vec::new();
        for held in 1..=60 {
            let input = if held == 1 {
                press(&[Action::PrevWeapon])
            } else {
                hold(&[Action::PrevWeapon])
            };
            if tick(&mut menu, input) == [Counted] {
                counted.push(held);
            }
        }
        assert_eq!(counted, [1, 16, 24, 32, 40, 48, 52, 56, 60]);
        assert_eq!(tick(&mut menu, press(&[Action::QuickSelect])), [Back]);
        assert_eq!(tick(&mut menu, press(&[Action::Jump])), []);
        assert_eq!(tick(&mut menu, PlayerInput::default()), []);
        assert_eq!(tick(&mut menu, press(&[Action::Jump])), [Bought]);
        assert_eq!(tick(&mut menu, PlayerInput::default()), []);
        assert_eq!(tick(&mut menu, press(&[Action::QuickSelect])), [Closed]);
    }

    #[test]
    fn the_prompt_wants_him_near_level_facing_it_and_on_his_feet() {
        let tuning = VendorTuning::default();
        // Facing -z at the origin.
        let mut hero = HeroMotion::new(Vec3::ZERO, 0.0);
        let ahead = |across: f32, up: f32| Vec3::new(0.0, -up, -across);
        assert!(prompts(&hero, ahead(4.0, 0.0), &tuning));
        assert!(!prompts(&hero, ahead(4.01, 0.0), &tuning));
        assert!(prompts(&hero, ahead(1.0, 2.0), &tuning));
        assert!(!prompts(&hero, ahead(1.0, 2.01), &tuning));
        // Square to his facing counts; behind him doesn't.
        assert!(prompts(&hero, Vec3::new(3.0, 0.0, 0.0), &tuning));
        assert!(!prompts(&hero, Vec3::new(1.0, 0.0, 0.5), &tuning));
        for state in [
            HeroState::Look,
            HeroState::Walk,
            HeroState::Skid,
            HeroState::Crouch,
        ] {
            hero.state = state;
            assert!(prompts(&hero, ahead(2.0, 0.0), &tuning), "{state:?}");
        }
        for state in [
            HeroState::Fall,
            HeroState::Glide,
            HeroState::Hit,
            HeroState::Dead,
        ] {
            hero.state = state;
            assert!(!prompts(&hero, ahead(2.0, 0.0), &tuning), "{state:?}");
        }
        // On it: more than 1 u above its origin within 0.8 u.
        hero.position = Vec3::new(0.5, 1.01, 0.0);
        assert!(stands_on(&hero, Vec3::ZERO, &tuning));
        hero.position.y = 1.0;
        assert!(!stands_on(&hero, Vec3::ZERO, &tuning));
    }

    #[test]
    fn an_upgrade_takes_the_gun_to_the_bought_level() {
        let armory = Armory::uya();
        let tuning = VendorTuning {
            upgrades: true,
            ..default()
        };
        let mut arsenal = owning(30, 150);
        arsenal.give_at(N60, armory.rules.bought_level - 1, &armory);
        let cost = armory.get(N60).unwrap().upgrade_price;
        let mut bolts = Bolts(cost);
        assert!(buy(
            Row::Upgrade(N60),
            1,
            &mut arsenal,
            &mut bolts,
            &armory,
            &VendorShop::default()
        ));
        assert_eq!(arsenal.gun(N60).unwrap().level, armory.rules.bought_level);
        assert_eq!(bolts.0, 0);
        assert!(
            !rows(
                &arsenal,
                &armory,
                &tuning,
                &VendorShop::default(),
                VendorKind::Weapons
            )
            .contains(&Row::Upgrade(N60))
        );
    }

    #[test]
    fn rounds_filled_while_counting_leave_the_count() {
        let armory = Armory::uya();
        let tuning = VendorTuning::default();
        let mut arsenal = owning(30, 140);
        let mut bolts = Bolts(10_000);
        let mut menu = open(&arsenal, &armory, &tuning);
        menu.update(
            &press(&[Action::Jump]),
            &mut arsenal,
            &mut bolts,
            &armory,
            &tuning,
            &VendorShop::default(),
        );
        assert_eq!(menu.open.as_ref().unwrap().stage, Stage::Count(10));
        // A pickup tops it up part way, then fills it.
        arsenal.gun_mut(N60).unwrap().ammo = 147;
        menu.update(
            &PlayerInput::default(),
            &mut arsenal,
            &mut bolts,
            &armory,
            &tuning,
            &VendorShop::default(),
        );
        assert_eq!(menu.open.as_ref().unwrap().stage, Stage::Count(3));
        arsenal.gun_mut(N60).unwrap().ammo = 150;
        menu.update(
            &PlayerInput::default(),
            &mut arsenal,
            &mut bolts,
            &armory,
            &tuning,
            &VendorShop::default(),
        );
        let open = menu.open.as_ref().unwrap();
        assert_eq!(open.stage, Stage::List);
        assert_eq!(open.row(), Row::BuyAll);
        assert_eq!(bolts.0, 10_000);
    }

    fn row_names(list: &[Row], armory: &Armory) -> Vec<String> {
        list.iter()
            .map(|row| {
                let name = row
                    .weapon()
                    .map_or("all", |weapon| armory.get(weapon).unwrap().name.as_str());
                match row {
                    Row::Rounds(_) => format!("rounds {name}"),
                    Row::BuyAll => "buy all".to_owned(),
                    Row::Gun(_) => name.to_owned(),
                    Row::Upgrade(_) => format!("upgrade {name}"),
                    Row::Free(_) => format!("free {name}"),
                    Row::Owned(_) => format!("owned {name}"),
                }
            })
            .collect()
    }

    #[test]
    fn guns_go_on_sale_with_the_levels_played_and_all_in_challenge_mode() {
        let armory = Armory::uya();
        let tuning = VendorTuning::default();
        let arsenal = owning(30, 150);
        let guns = |shop: &VendorShop| {
            row_names(
                &rows(&arsenal, &armory, &tuning, shop, VendorKind::Weapons),
                &armory,
            )
        };
        // On Florana: Florana's Plasma Whip; Veldin's two are owned or free.
        assert_eq!(
            guns(&VendorShop::at_level(2).with_played(1)),
            ["buy all", "Plasma Whip"]
        );
        // The Phoenix adds its two, in the armory's order.
        let phoenix = VendorShop::at_level(1).with_played(2).with_played(3);
        assert_eq!(
            guns(&phoenix),
            ["buy all", "Infector", "Plasma Whip", "Suck Cannon"]
        );
        // Aquatos (8) brings the Flux Rifle and two of Going Commando's guns.
        let aquatos = phoenix.clone().with_played(8);
        let names = guns(&aquatos);
        for gun in ["Flux Rifle", "Lava Gun", "Miniturret Glove"] {
            assert!(names.iter().any(|name| name == gun), "{gun}: {names:?}");
        }
        // Challenge mode sells everything, RY3NO too.
        let challenge = VendorShop {
            challenge: true,
            ..VendorShop::at_level(1)
        };
        assert!(guns(&challenge).iter().any(|name| name == "RY3NO"));
        // An item the table doesn't name is always on sale.
        assert!(VendorShop::at_level(1).sells(0x999, &tuning));
        // The Holo Shield Glove, sold early by the story's flag, before Tyhrranosis (9).
        assert!(
            !guns(&phoenix)
                .iter()
                .any(|name| name == "Holo Shield Glove")
        );
        let early = VendorShop {
            early: vec![0x67],
            ..phoenix.clone()
        };
        assert!(guns(&early).iter().any(|name| name == "Holo Shield Glove"));
    }

    #[test]
    fn a_former_gadgetron_employee_pays_nine_tenths_for_guns_and_upgrades_only() {
        let armory = Armory::uya();
        let arsenal = owning(30, 100);
        let shop = VendorShop {
            discount: true,
            ..default()
        };
        let whip = armory.find("Plasma Whip").unwrap();
        // 7,500 at 9/10.
        assert_eq!(price(Row::Gun(whip), &arsenal, &armory, &shop), 6_750);
        let n60 = armory.get(N60).unwrap();
        assert_eq!(
            price(Row::Upgrade(N60), &arsenal, &armory, &shop),
            n60.upgrade_price * 9 / 10
        );
        // Rounds keep their price.
        assert_eq!(
            price(Row::Rounds(N60), &arsenal, &armory, &shop),
            n60_round()
        );
        // Rounded down, as the game's integers are.
        assert_eq!(shop.discounted(15), 13);
    }

    #[test]
    fn the_gc_list_sells_going_commandos_guns_on_sale_owned_free_or_priced() {
        let armory = Armory::uya();
        let tuning = VendorTuning::default();
        let mut arsenal = owning(30, 100);
        let lava = armory.find("Lava Gun").unwrap();
        arsenal.give(lava, &armory);
        let shop = VendorShop {
            free: vec![0x15],
            ..VendorShop::at_level(1).with_played(8).with_played(14)
        };
        let list = rows(&arsenal, &armory, &tuning, &shop, VendorKind::GoingCommando);
        assert_eq!(
            row_names(&list, &armory),
            ["owned Lava Gun", "Plasma Coil", "free Miniturret Glove"]
        );
        let glove = armory.find("Miniturret Glove").unwrap();
        assert_eq!(price(Row::Free(glove), &arsenal, &armory, &shop), 0);
        assert!(can_buy(Row::Free(glove), &arsenal, &armory, &shop, 0));
        assert!(!can_buy(
            Row::Owned(lava),
            &arsenal,
            &armory,
            &shop,
            1_000_000
        ));
        let mut bolts = Bolts(0);
        assert!(buy(
            Row::Free(glove),
            1,
            &mut arsenal,
            &mut bolts,
            &armory,
            &shop
        ));
        assert!(arsenal.gun(glove).is_some());
        // None of GC's guns on sale yet: an empty list, which doesn't open.
        let early = rows(
            &arsenal,
            &armory,
            &tuning,
            &VendorShop::at_level(1),
            VendorKind::GoingCommando,
        );
        assert!(early.is_empty());
    }
}
