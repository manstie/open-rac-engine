//! The demo's HUD (PLAN.md P1.12) and its quick-select ring on screen (P1.9): a hero's
//! nanotech and bolts, with the doubler's x2 while it runs; a help message the first time
//! something calls for one; the gun in his hand with its name at its level, its tier, ammo and
//! XP, and the next two of his recent guns; a flash when ammo goes up, a notice when a gun
//! levels up; the ring while it is open; and the vendor's menu while it is open.
//!
//! The HUD only shows the simulation, so it runs in `Update`. Each frame plain functions
//! work out a [`HudView`] from a hero's components ([`hud_view`]), its [`HudClock`] says
//! which parts show by UYA's timings (`weapons.md`, "The HUD"), and the screen follows.
//! The layout, timings and each gun's icon come from `assets/hud.ron` ([`HudLayout`]); the
//! layout and icons, coloured shapes with letters, are the demo's own.
//!
//! Each player's HUD is a tree of its own under a [`PlayerHud`] root covering the screen
//! ([`spawn_hud`]), so a second player's can be given its share of the screen later. The
//! guns' aim indicators are drawn under it too ([`sights`]).

use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_4, TAU};

pub mod clock;
pub mod sights;

use bevy::{math::ops, prelude::*, transform::TransformSystems, ui::UiSystems};
use rac_combat::{
    Armory, Arsenal, Destroyed, GunEvent, GunEventKind, VendorMenu, WeaponId,
    pickups::{BoltMultiplier, Help, HelpAsked, OpenMenu, Row, Said, Stage, vendor},
    weapons::{
        FireMode, Hand, WeaponDef,
        ring::{RINGS, SLOTS},
    },
};
use rac_hero::{Health, Hero, HeroRespawned};
use serde::{Deserialize, Serialize};

use crate::{Bolts, DemoEntity};
pub use clock::{BoltCount, HelpPhase, HudClock, HudTimings, Seen, Showing};
pub use sights::{SightImages, SightsClock};

/// The bundled layout.
pub const HUD_RON: &str = include_str!("../../assets/hud.ron");

/// The levels' names, V1 to Omega.
const TIERS: [&str; 8] = ["V1", "V2", "V3", "V4", "V5", "Mega", "Giga", "Omega"];
/// DL's ten levels.
const PLAIN_TIERS: [&str; 10] = ["V1", "V2", "V3", "V4", "V5", "V6", "V7", "V8", "V9", "V10"];

/// A notice fades out over its last this many seconds.
const NOTICE_FADE: f32 = 0.5;

/// An sRGB colour, 0 to 1.
pub type Rgb = [f32; 3];
/// An sRGB colour with its alpha.
pub type Rgba = [f32; 4];

/// Where the HUD's parts go, how long its notices last and how each gun is drawn.
#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HudLayout {
    /// From the screen's edges.
    pub margin: f32,
    pub text: Rgb,
    pub text_size: f32,
    pub small_size: f32,
    /// Behind each group of parts.
    pub panel: Rgba,
    /// How bright a gun out of ammo is drawn in the ring, and the gun shown a moment after
    /// it goes away.
    pub dimmed: f32,
    /// When the parts show, UYA's.
    #[serde(default)]
    pub timings: HudTimings,
    pub health: HealthLayout,
    pub bolts: BoltsLayout,
    pub gun: GunLayout,
    /// What low health and low ammo pulse to, and an empty gun's count in the ring.
    pub pulse_colour: Rgb,
    pub empty_colour: Rgb,
    /// Ammo going up lights the count for this long.
    pub ammo_flash_seconds: f32,
    pub ammo_flash_colour: Rgb,
    /// A gun's level up stays on screen this long.
    pub level_up_seconds: f32,
    pub level_up_colour: Rgb,
    /// Brought back after a death or a fall, the view fades in from black over this long,
    /// under the HUD.
    pub respawn_fade_seconds: f32,
    pub help: HelpLayout,
    pub ring: RingLayout,
    /// The icon's shape for each fire mode.
    pub shapes: Shapes,
    /// Each gun's colour and letters, by its V1 name.
    pub icons: BTreeMap<String, Icon>,
}

/// UYA's nanotech, as pips.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HealthLayout {
    /// A pip's width and height.
    pub pip: (f32, f32),
    pub gap: f32,
    /// A pip a point up to this many; past it, each pip stands for a share of the most.
    pub most_pips: u32,
    pub full: Rgb,
    pub lost: Rgb,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoltsLayout {
    pub icon: f32,
    pub colour: Rgb,
    pub size: f32,
    /// The tally of changes not yet rolled in: gains and losses.
    pub gain: Rgb,
    pub loss: Rgb,
    /// The doubler's x2 at rest; it pulses and takes UYA's colours ([`doubler_look`]).
    pub times_size: f32,
}

/// A help message, high in the middle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HelpLayout {
    pub size: f32,
    pub colour: Rgb,
    /// The widest its box grows.
    pub width: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GunLayout {
    pub icon: f32,
    pub name_size: f32,
    pub ammo_size: f32,
    /// The XP bar's width and height.
    pub xp: (f32, f32),
    pub xp_colour: Rgb,
    pub xp_back: Rgb,
    /// The next two recent guns beneath: their icons' size and brightness.
    pub recent: f32,
    pub recent_alpha: f32,
}

/// The quick-select ring round the middle of the screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RingLayout {
    /// From the middle to each slot's.
    pub radius: f32,
    pub slot: f32,
    pub icon: f32,
    pub back: Rgba,
    pub slot_back: Rgba,
    pub edge: Rgb,
    pub highlight: Rgb,
    /// The highlighted slot is drawn this much bigger.
    pub highlight_scale: f32,
}

/// A placeholder icon's shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shape {
    Circle,
    Square,
    Diamond,
    Bar,
    /// A circle's outline.
    Ring,
}

/// An icon's shape for each fire mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shapes {
    pub hitscan: Shape,
    pub projectile: Shape,
    pub lobbed: Shape,
    pub stream: Shape,
    pub homing: Shape,
}

/// How one gun is drawn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Icon {
    pub colour: Rgb,
    /// A few letters over the shape.
    pub mark: String,
    /// Its own shape, rather than its fire mode's.
    #[serde(default)]
    pub shape: Option<Shape>,
}

#[derive(Debug, thiserror::Error)]
#[error("HUD layout: {0}")]
pub struct HudLayoutError(#[from] ron::error::SpannedError);

impl HudLayout {
    pub fn from_ron(text: &str) -> Result<Self, HudLayoutError> {
        Ok(ron::from_str(text)?)
    }

    /// How `def` is drawn: its own colour and letters, in its fire mode's shape. A gun
    /// missing from the layout is grey, with its name's initials.
    pub fn icon(&self, def: &WeaponDef) -> (Shape, Rgb, String) {
        // The other guns take the shape of the archetype nearest how they fire.
        let by_mode = match def.fire {
            FireMode::Hitscan(_) | FireMode::Beam(_) | FireMode::Cone(_) => self.shapes.hitscan,
            FireMode::Projectile(_) | FireMode::Rift(_) => self.shapes.projectile,
            FireMode::Lobbed(_)
            | FireMode::Cluster(_)
            | FireMode::Infect(_)
            | FireMode::Turret(_)
            | FireMode::Barrier(_)
            | FireMode::Agents(_) => self.shapes.lobbed,
            FireMode::Stream(_) | FireMode::Suck(_) | FireMode::Shield(_) | FireMode::Whip(_) => {
                self.shapes.stream
            }
            FireMode::Homing(_)
            | FireMode::Coil(_)
            | FireMode::Disc(_)
            | FireMode::Volley(_)
            | FireMode::Hydra(_) => self.shapes.homing,
        };
        match self.icons.get(&def.name) {
            Some(icon) => (
                icon.shape.unwrap_or(by_mode),
                icon.colour,
                icon.mark.clone(),
            ),
            None => (by_mode, [0.7, 0.7, 0.7], initials(&def.name)),
        }
    }
}

impl Default for HudLayout {
    fn default() -> Self {
        Self::from_ron(HUD_RON).expect("the bundled HUD layout parses")
    }
}

/// The first letters of a name's words, at most three.
fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|word| word.chars().next())
        .take(3)
        .collect()
}

/// A gun's ammo: what it has and its most at its level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ammo {
    pub now: u32,
    pub most: u32,
}

/// What the ammo count warns of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmmoWarning {
    None,
    /// At or below the layout's `low_ammo` share of its most.
    Low,
    Empty,
}

impl Ammo {
    pub fn warning(self, low_share: f32) -> AmmoWarning {
        if self.now == 0 {
            AmmoWarning::Empty
        } else if self.now as f32 <= self.most as f32 * low_share {
            AmmoWarning::Low
        } else {
            AmmoWarning::None
        }
    }
}

/// One gun as the HUD shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct GunView {
    pub weapon: WeaponId,
    /// Its name at its level (`WeaponDef::name_at`).
    pub name: String,
    pub level: u8,
    pub tier: &'static str,
    /// In his hand or coming out; otherwise the wrench is out and this is the gun the fire
    /// button brings out, drawn dimmed.
    pub in_hand: bool,
    /// `None` for a gun without ammo.
    pub ammo: Option<Ammo>,
    /// How far it is to the next level, 0 to 1; `None` at the end of its chain.
    pub xp: Option<f32>,
}

/// The quick-select ring on screen.
#[derive(Debug, Clone, PartialEq)]
pub struct RingView {
    /// Which ring shows, of `rings`.
    pub ring: usize,
    pub rings: usize,
    /// Slot 0 at the top, the rest clockwise.
    pub slots: [Option<GunView>; SLOTS],
    pub highlighted: Option<usize>,
    /// How far open it is, 0 to 1: it fades in as it opens and out as it closes.
    pub shown: f32,
}

/// Everything one player's HUD shows.
#[derive(Debug, Clone, PartialEq)]
pub struct HudView {
    /// Health now and its most.
    pub health: Option<(u32, u32)>,
    pub bolts: Option<u32>,
    /// His bolts and XP are doubled this many times over, with the ticks left.
    pub doubled: Option<BoltMultiplier>,
    /// The gun in his hand or coming out, else the one the fire button brings out.
    pub gun: Option<GunView>,
    /// The next two of his recent guns, after the one shown.
    pub recent: [Option<WeaponId>; 2],
    pub ring: Option<RingView>,
}

/// A level's name: V1 to V5, Mega, Giga and Omega for a gun of UYA's eight levels, else V1
/// on.
pub fn tier(def: &WeaponDef, level: u8) -> &'static str {
    let names: &[&'static str] = if def.levels.len() == TIERS.len() {
        &TIERS
    } else {
        &PLAIN_TIERS
    };
    names.get(usize::from(level)).copied().unwrap_or("")
}

/// How far a gun at `level` with `xp` is through its level: from the XP it reached the
/// level with to the level's threshold. `None` at the end of a chain: V5 before Mega is
/// bought, and Omega.
pub fn xp_progress(def: &WeaponDef, level: u8, xp: u32, bought_level: u8) -> Option<f32> {
    let next = def.level(level).xp;
    if next == 0 || usize::from(level) + 1 >= def.levels.len() {
        return None;
    }
    // XP counts again from 0 at the bought level, Mega.
    let from = if level == 0 || level == bought_level {
        0
    } else {
        def.level(level - 1).xp
    };
    let span = next.saturating_sub(from).max(1);
    Some((xp.saturating_sub(from) as f32 / span as f32).clamp(0.0, 1.0))
}

/// `weapon` as the HUD shows it, if he owns it.
pub fn gun_view(
    arsenal: &Arsenal,
    armory: &Armory,
    weapon: WeaponId,
    in_hand: bool,
) -> Option<GunView> {
    let def = armory.get(weapon)?;
    let gun = arsenal.gun(weapon)?;
    // The Suck Cannon's ammo is what it holds.
    let (now, most) = match &def.fire {
        FireMode::Suck(fire) => (arsenal.sucked, fire.capacity.at(gun.level).unwrap_or(0)),
        _ => (gun.ammo, def.level(gun.level).ammo),
    };
    Some(GunView {
        weapon,
        name: def.name_at(gun.level).to_owned(),
        level: gun.level,
        tier: tier(def, gun.level),
        in_hand,
        ammo: (most > 0).then_some(Ammo { now, most }),
        xp: xp_progress(def, gun.level, gun.xp, armory.rules.bought_level),
    })
}

/// The gun the HUD shows: the one in his hand or coming out; with the wrench out, the one
/// the fire button brings out.
pub fn shown_gun(arsenal: &Arsenal, armory: &Armory) -> Option<GunView> {
    match arsenal.hand {
        Hand::Gun { weapon, .. } | Hand::Drawing { weapon, .. } => {
            gun_view(arsenal, armory, weapon, true)
        }
        Hand::Wrench => gun_view(arsenal, armory, arsenal.equipped?, false),
    }
}

/// The quick-select ring, while it is open.
pub fn ring_view(arsenal: &Arsenal, armory: &Armory) -> Option<RingView> {
    let open = arsenal.quick.open?;
    let ring = arsenal.quick.ring;
    Some(RingView {
        ring,
        rings: RINGS,
        slots: arsenal.quick.rings[ring]
            .map(|slot| slot.and_then(|weapon| gun_view(arsenal, armory, weapon, true))),
        highlighted: open.highlighted,
        shown: f32::from(open.shown) / f32::from(armory.rules.ring.open_ticks.max(1)),
    })
}

/// The next two of his recent guns after the one shown (`recent_guns[1]` and `[2]`).
pub fn recent_view(arsenal: &Arsenal) -> [Option<WeaponId>; 2] {
    [1, 2].map(|index| arsenal.recent.get(index).copied())
}

/// What one hero's HUD shows.
pub fn hud_view(
    arsenal: Option<&Arsenal>,
    armory: &Armory,
    health: Option<&Health>,
    bolts: Option<&Bolts>,
    doubled: Option<&BoltMultiplier>,
) -> HudView {
    HudView {
        health: health.map(|health| (health.current, health.max)),
        bolts: bolts.map(|bolts| bolts.0),
        doubled: doubled.copied().filter(|doubled| doubled.exp > 0),
        gun: arsenal.and_then(|arsenal| shown_gun(arsenal, armory)),
        recent: arsenal.map_or([None; 2], recent_view),
        ring: arsenal.and_then(|arsenal| ring_view(arsenal, armory)),
    }
}

/// A level as the ring labels it: V1 to V8.
pub fn ring_tier(level: u8) -> String {
    format!("V{}", u32::from(level) + 1)
}

/// The health pips to draw and how many are lit: a pip a point up to `most_pips`; past
/// that, `most_pips` pips, each lit while any of its share is left.
pub fn health_pips(current: u32, max: u32, most_pips: u32) -> (u32, u32) {
    let pips = max.min(most_pips);
    if pips == 0 {
        return (0, 0);
    }
    let lit = (u64::from(current.min(max)) * u64::from(pips)).div_ceil(u64::from(max));
    (pips, lit as u32)
}

/// The respawn's fade `seconds` later: it clears evenly from 1 (black) over `over`.
pub fn fade_after(fade: f32, seconds: f32, over: f32) -> f32 {
    (fade - seconds / over.max(1e-3)).max(0.0)
}

/// How strongly an ammo count pulses now: by `pulse` under `low_share` of its most.
pub fn ammo_pulse(ammo: Ammo, low_share: f32, pulse: f32) -> f32 {
    if (ammo.now as f32) < ammo.most as f32 * low_share {
        pulse
    } else {
        0.0
    }
}

/// The tally beside the bolt count: +N or −N, empty for none.
pub fn tally(count: BoltCount) -> String {
    match count.tally {
        0 => String::new(),
        gain if gain > 0 => format!("+{}", grouped(gain as u32)),
        loss => format!(
            "\u{2212}{}",
            grouped(loss.unsigned_abs().min(u64::from(u32::MAX)) as u32)
        ),
    }
}

/// The beeps the doubler's x2 pulses round, by its ticks left (0x476258) [code].
const DOUBLER_BEEPS: [u32; 5] = [300, 240, 180, 120, 60];
/// Its steps through a pulse, from 2 ticks before a beep: 2 up, 6 down, 3 up, then back
/// at rest.
const DOUBLER_STEPS: [i32; 11] = [1, 2, 1, 0, -1, -2, -3, -4, -3, -2, -1];
/// Its scale at rest, and each step's.
pub const DOUBLER_SCALE: f32 = 1.5;
const DOUBLER_STEP_SCALE: f32 = 0.1;
/// Its colour at rest, its green and blue a step's, and its alpha (0x70 of the PS2's
/// 0x80).
const DOUBLER_COLOUR: [i32; 3] = [0xFF, 0xD5, 0x7F];
const DOUBLER_STEP_COLOUR: i32 = 30;
pub const DOUBLER_ALPHA: f32 = 0x70 as f32 / 128.0;

/// How UYA's HUD draws the doubler's x2 with `ticks` of the doubling left (0x476258)
/// [code]: its scale and colour. Round each beep but the last it swells and pales, then
/// shrinks and deepens, then swells back; over its last 4 ticks it shrinks away. Its
/// colour is a tick behind its scale, as the game packs it before stepping, and packed as
/// the game does: at a pulse's top the green's 273 spills into the blue, so for a tick it
/// shows (255, 17, 187).
pub fn doubler_look(ticks: u32) -> (f32, [u8; 3]) {
    let level = |ticks: u32| {
        DOUBLER_BEEPS
            .iter()
            .find_map(|beep| DOUBLER_STEPS.get((beep + 2).checked_sub(ticks)? as usize))
            .copied()
            .unwrap_or(0)
    };
    let scale = match ticks {
        1..5 => DOUBLER_SCALE - 0.3 * (5 - ticks) as f32,
        _ => DOUBLER_SCALE + DOUBLER_STEP_SCALE * level(ticks) as f32,
    };
    let shift = DOUBLER_STEP_COLOUR * level(ticks.saturating_add(1));
    let [r, g, b] = DOUBLER_COLOUR;
    let word = (((b + shift) << 16) | ((g + shift) << 8) | r) as u32;
    (scale, [word as u8, (word >> 8) as u8, (word >> 16) as u8])
}

/// A help message's words: the demo's own, saying what the game's says.
pub fn help_words(help: Help) -> &'static str {
    match help {
        Help::Doubler => {
            "Bolt multiplier! Bolts and weapon XP count double for a while, and each one \
             more doubles them again."
        }
    }
}

/// Whether the ammo shown went up since it was last seen: the same gun, with more.
pub fn ammo_rose(before: Option<(WeaponId, u32)>, now: Option<(WeaponId, u32)>) -> bool {
    matches!((before, now), (Some((was, before)), Some((is, now))) if was == is && now > before)
}

/// The notice for a gun reaching `level`.
pub fn level_up_notice(def: &WeaponDef, level: u8) -> String {
    format!("{} upgraded to {}", def.name_at(level), tier(def, level))
}

/// A said word stays on the vendor's menu this many ticks.
const SAID_TICKS: u32 = 90;

/// The vendor's menu as words: the row picked, what it costs and what the buttons do, and
/// whether he can buy it.
pub fn vendor_text(
    menu: &OpenMenu,
    arsenal: &Arsenal,
    armory: &Armory,
    bolts: u32,
) -> (String, bool) {
    let row = menu.row();
    let name = |weapon: WeaponId, level: u8| {
        armory
            .get(weapon)
            .map_or(String::new(), |def| def.name_at(level).to_owned())
    };
    let price = vendor::price(row, arsenal, armory);
    let what = match row {
        Row::Rounds(weapon) => {
            let gun = arsenal.gun(weapon);
            let level = gun.map_or(0, |gun| gun.level);
            let most = armory.get(weapon).map_or(0, |def| def.level(level).ammo);
            let now = gun.map_or(0, |gun| gun.ammo);
            format!(
                "{} ammo {now}/{most}: {} a round",
                name(weapon, level),
                grouped(price)
            )
        }
        Row::BuyAll => format!("All ammo: {}", grouped(price)),
        Row::Gun(weapon) => format!("{}: {}", name(weapon, 0), grouped(price)),
        Row::Upgrade(weapon) => format!(
            "{} {}: {}",
            name(weapon, armory.rules.bought_level),
            armory
                .get(weapon)
                .map_or("", |def| tier(def, armory.rules.bought_level)),
            grouped(price)
        ),
    };
    let ask = match menu.stage {
        Stage::List => format!(
            "< {} of {} >  {what}\nJump buys, quick select leaves",
            menu.selected + 1,
            menu.rows.len()
        ),
        Stage::Count(count) => format!(
            "Buy < {count} > for {}?\nJump buys, quick select backs out",
            grouped(price * count)
        ),
        Stage::Confirm => format!("Buy {what}?\nJump buys, quick select backs out"),
    };
    let said = match menu.said {
        Some((said, ticks)) if ticks < SAID_TICKS => match said {
            Said::Bought => "\nBought",
            Said::Refused => "\nYou can't buy that",
            Said::Short => "\nNot enough bolts",
            Said::Back => "",
        },
        _ => "",
    };
    let can = vendor::can_buy(row, arsenal, armory, bolts);
    (
        format!("Vendor: {} bolts\n{ask}{said}", grouped(bolts)),
        can,
    )
}

/// A count with its thousands apart: 12,345.
pub fn grouped(count: u32) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// Draws each player's HUD for their hero.
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HudLayout>()
            .add_systems(Startup, sights::paint_sight_images)
            .add_systems(
                Update,
                (
                    note_level_ups,
                    note_kills,
                    note_respawns,
                    note_help,
                    draw_huds,
                    sights::add_sight_sprites,
                )
                    .chain(),
            )
            // After the cameras and targets have moved, so the sights don't trail them.
            .add_systems(
                PostUpdate,
                sights::draw_sights
                    .after(TransformSystems::Propagate)
                    .before(UiSystems::Prepare),
            );
    }
}

/// The root of one player's HUD, and what it remembers between frames.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct PlayerHud {
    pub player: usize,
    /// The gun and ammo last shown, to see the ammo go up.
    seen_ammo: Option<(WeaponId, u32)>,
    /// Seconds left of the ammo count's flash.
    flash: f32,
    /// A level up on screen, and its seconds left.
    notice: Option<(String, f32)>,
    /// When the parts show.
    clock: HudClock,
    /// He killed something since the last frame.
    killed: bool,
    /// The respawn's fade still to clear, from 1 (black) to 0.
    fade: f32,
    /// A help message on screen, and the seconds since it was asked for.
    help: Option<(Help, f32)>,
}

impl PlayerHud {
    pub fn new(player: usize) -> Self {
        Self {
            player,
            seen_ammo: None,
            flash: 0.0,
            notice: None,
            clock: HudClock::default(),
            killed: false,
            fade: 0.0,
            help: None,
        }
    }
}

/// One part of a player's HUD that changes.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct HudPart {
    player: usize,
    part: Part,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Fade,
    Health,
    Pip(u32),
    HealthCount,
    Bolts,
    BoltsCount,
    BoltsTally,
    BoltsTimes,
    Gun,
    GunShape,
    GunMark,
    GunName,
    Ammo,
    XpBar,
    XpFill,
    Recent,
    RecentShape(usize),
    RecentMark(usize),
    Notice,
    Help,
    HelpBox,
    HelpText,
    Ring,
    RingBack,
    RingLabel,
    Vendor,
    VendorText,
    Slot(usize),
    SlotShape(usize),
    SlotMark(usize),
}

fn rgb([r, g, b]: Rgb) -> Color {
    Color::srgb(r, g, b)
}

fn rgba([r, g, b, a]: Rgba) -> Color {
    Color::srgba(r, g, b, a)
}

/// Text that stays readable over the bright sky.
fn label(text: &str, size: f32, colour: Color) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(colour),
        TextShadow {
            offset: Vec2::splat(1.5),
            color: Color::srgba(0.0, 0.0, 0.0, 0.8),
        },
    )
}

/// A box behind a group of parts.
fn panel(layout: &HudLayout) -> (Node, BackgroundColor) {
    (
        Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(10),
            padding: UiRect::axes(px(12), px(8)),
            border_radius: BorderRadius::all(px(10)),
            ..default()
        },
        BackgroundColor(rgba(layout.panel)),
    )
}

/// An icon's box of `size`: its shape, and its letters over it.
fn icon_box(parent: &mut ChildSpawnerCommands, size: f32, shape: HudPart, mark: HudPart) {
    parent
        .spawn(Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|icon| {
            icon.spawn((shape, Node::default()));
            icon.spawn((
                mark,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(size * 0.3),
                    ..default()
                },
            ));
        });
}

/// Spawns `player`'s HUD, covering the screen: health at the top left, bolts and the gun
/// at the top right (clear of the app's controls at the bottom left), the ring round the
/// middle while it is open, the vendor's menu at the top in the middle while it is, and a
/// help message under it while one shows.
pub fn spawn_hud(commands: &mut Commands, player: usize, layout: &HudLayout) -> Entity {
    let part = |part| HudPart { player, part };
    let text = rgb(layout.text);
    commands
        .spawn((
            Name::new(format!("player {player} hud")),
            DemoEntity,
            PlayerHud::new(player),
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
                ..default()
            },
        ))
        .with_children(|root| {
            // First, so everything else draws over it.
            root.spawn((
                part(Part::Fade),
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(Color::BLACK),
                Visibility::Hidden,
            ));
            let health = &layout.health;
            let (mut node, back) = panel(layout);
            node.position_type = PositionType::Absolute;
            node.left = px(layout.margin);
            node.top = px(layout.margin);
            root.spawn((part(Part::Health), node, back))
                .with_children(|panel| {
                    panel
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: px(health.gap),
                            ..default()
                        })
                        .with_children(|pips| {
                            for pip in 0..health.most_pips {
                                pips.spawn((
                                    part(Part::Pip(pip)),
                                    Node {
                                        width: px(health.pip.0),
                                        height: px(health.pip.1),
                                        border_radius: BorderRadius::all(px(3)),
                                        ..default()
                                    },
                                    BackgroundColor(rgb(health.full)),
                                ));
                            }
                        });
                    panel.spawn((part(Part::HealthCount), label("", layout.small_size, text)));
                });

            root.spawn(Node {
                position_type: PositionType::Absolute,
                right: px(layout.margin),
                top: px(layout.margin),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                row_gap: px(8),
                ..default()
            })
            .with_children(|column| {
                column
                    .spawn((part(Part::Bolts), panel(layout)))
                    .with_children(|bolts| {
                        // A bolt: a gold square turned on its corner.
                        let size = layout.bolts.icon;
                        bolts.spawn((
                            Node {
                                width: px(size),
                                height: px(size),
                                border_radius: BorderRadius::all(px(size * 0.15)),
                                ..default()
                            },
                            BackgroundColor(rgb(layout.bolts.colour)),
                            UiTransform::from_rotation(Rot2::radians(FRAC_PI_4)),
                        ));
                        bolts.spawn((
                            part(Part::BoltsCount),
                            label("0", layout.bolts.size, rgb(layout.bolts.colour)),
                        ));
                        bolts.spawn((
                            part(Part::BoltsTally),
                            label("", layout.small_size, rgb(layout.bolts.gain)),
                        ));
                        bolts.spawn((
                            part(Part::BoltsTimes),
                            label("", layout.bolts.times_size, text),
                        ));
                    });

                let gun = &layout.gun;
                let (mut node, back) = panel(layout);
                node.column_gap = px(12);
                column
                    .spawn((part(Part::Gun), node, back))
                    .with_children(|panel| {
                        icon_box(panel, gun.icon, part(Part::GunShape), part(Part::GunMark));
                        panel
                            .spawn(Node {
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::FlexEnd,
                                row_gap: px(3),
                                ..default()
                            })
                            .with_children(|details| {
                                details
                                    .spawn((part(Part::GunName), label("", gun.name_size, text)));
                                details.spawn((part(Part::Ammo), label("", gun.ammo_size, text)));
                                details
                                    .spawn((
                                        part(Part::XpBar),
                                        Node {
                                            width: px(gun.xp.0),
                                            height: px(gun.xp.1),
                                            border_radius: BorderRadius::all(px(gun.xp.1 / 2.0)),
                                            ..default()
                                        },
                                        BackgroundColor(rgb(gun.xp_back)),
                                    ))
                                    .with_children(|bar| {
                                        bar.spawn((
                                            part(Part::XpFill),
                                            Node {
                                                width: percent(0),
                                                height: percent(100),
                                                border_radius: BorderRadius::all(
                                                    px(gun.xp.1 / 2.0),
                                                ),
                                                ..default()
                                            },
                                            BackgroundColor(rgb(gun.xp_colour)),
                                        ));
                                    });
                            });
                    });
                column
                    .spawn((
                        part(Part::Recent),
                        Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: px(6),
                            ..default()
                        },
                    ))
                    .with_children(|row| {
                        for index in 0..2 {
                            icon_box(
                                row,
                                gun.recent,
                                part(Part::RecentShape(index)),
                                part(Part::RecentMark(index)),
                            );
                        }
                    });
                column.spawn((part(Part::Notice), label("", layout.text_size, text)));
            });

            let ring = &layout.ring;
            root.spawn((
                part(Part::Ring),
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(50),
                    top: percent(50),
                    width: px(0),
                    height: px(0),
                    ..default()
                },
                Visibility::Hidden,
            ))
            .with_children(|centre| {
                let reach = ring.radius + ring.slot * 0.8;
                centre.spawn((
                    part(Part::RingBack),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(-reach),
                        top: px(-reach),
                        width: px(2.0 * reach),
                        height: px(2.0 * reach),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(rgba(ring.back)),
                ));
                for slot in 0..SLOTS {
                    // Slot 0 at the top, then clockwise, as the stick points.
                    let angle = TAU * slot as f32 / SLOTS as f32;
                    let x = ring.radius * ops::sin(angle);
                    let y = -ring.radius * ops::cos(angle);
                    centre
                        .spawn((
                            part(Part::Slot(slot)),
                            Node {
                                position_type: PositionType::Absolute,
                                left: px(x - ring.slot / 2.0),
                                top: px(y - ring.slot / 2.0),
                                width: px(ring.slot),
                                height: px(ring.slot),
                                border: UiRect::all(px(3)),
                                border_radius: BorderRadius::all(px(12)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(rgba(ring.slot_back)),
                            BorderColor::all(rgb(ring.edge)),
                        ))
                        .with_children(|slot_box| {
                            icon_box(
                                slot_box,
                                ring.icon,
                                part(Part::SlotShape(slot)),
                                part(Part::SlotMark(slot)),
                            );
                        });
                }
                let width = 2.0 * (ring.radius - ring.slot * 0.6);
                centre.spawn((
                    part(Part::RingLabel),
                    label("", layout.small_size, text),
                    TextLayout::justify(Justify::Center),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(-width / 2.0),
                        top: px(-1.6 * layout.small_size),
                        width: px(width),
                        ..default()
                    },
                ));
            });
            // The vendor's menu, at the top in the middle, clear of the hero and the help.
            root.spawn((
                part(Part::Vendor),
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(0),
                    width: percent(100),
                    top: px(layout.margin),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Visibility::Hidden,
            ))
            .with_children(|row| {
                row.spawn(panel(layout)).with_children(|panel| {
                    panel.spawn((
                        part(Part::VendorText),
                        label("", layout.text_size, text),
                        TextLayout::justify(Justify::Center),
                    ));
                });
            });
            // A help message, high in the middle: UYA's are low, where the app's controls
            // are.
            root.spawn((
                part(Part::Help),
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(0),
                    width: percent(100),
                    top: percent(16),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Visibility::Hidden,
            ))
            .with_children(|row| {
                let (mut node, back) = panel(layout);
                node.max_width = px(layout.help.width);
                row.spawn((part(Part::HelpBox), node, back))
                    .with_children(|panel| {
                        panel.spawn((
                            part(Part::HelpText),
                            label("", layout.help.size, rgb(layout.help.colour)),
                            TextLayout::justify(Justify::Center),
                            Visibility::Hidden,
                        ));
                    });
            });
        })
        .id()
}

/// Puts each gun's level up on its player's HUD.
fn note_level_ups(
    layout: Res<HudLayout>,
    armory: Res<Armory>,
    mut events: rac_sim::ShownReader<GunEvent>,
    mut huds: Query<&mut PlayerHud>,
) {
    for event in events.read() {
        let GunEventKind::LevelUp { level } = event.kind else {
            continue;
        };
        let Some(def) = armory.get(event.weapon) else {
            continue;
        };
        for mut hud in huds.iter_mut().filter(|hud| hud.player == event.player) {
            hud.notice = Some((level_up_notice(def, level), layout.level_up_seconds));
        }
    }
}

/// Marks each player who killed something, which keeps his health up a while.
fn note_kills(mut kills: rac_sim::ShownReader<Destroyed>, mut huds: Query<&mut PlayerHud>) {
    for kill in kills.read() {
        for mut hud in huds.iter_mut().filter(|hud| hud.player == kill.player) {
            hud.killed = true;
        }
    }
}

/// Puts a help message on its player's HUD, unless one is up already: UYA's `help_show`
/// refuses it then, and it is lost.
fn note_help(mut asked: rac_sim::ShownReader<HelpAsked>, mut huds: Query<&mut PlayerHud>) {
    for asked in asked.read() {
        for mut hud in huds.iter_mut().filter(|hud| hud.player == asked.player) {
            if hud.help.is_none() {
                hud.help = Some((asked.help, 0.0));
            }
        }
    }
}

/// Blacks out each player who was just brought back, to fade in.
fn note_respawns(
    mut respawns: rac_sim::ShownReader<HeroRespawned>,
    mut huds: Query<&mut PlayerHud>,
) {
    for respawn in respawns.read() {
        for mut hud in huds.iter_mut().filter(|hud| hud.player == respawn.player) {
            hud.fade = 1.0;
        }
    }
}

/// One player's view this frame, with the HUD's own timers.
struct Shown {
    player: usize,
    /// The respawn's fade, 1 (black) to 0.
    fade: f32,
    view: HudView,
    showing: Showing,
    /// The ammo flash's share left, 1 to 0.
    flash: f32,
    notice: Option<(String, f32)>,
    /// A help message's words and where it is.
    help: Option<(&'static str, HelpPhase)>,
    /// The vendor's menu as words, and whether he can buy the row picked.
    vendor: Option<(String, bool)>,
}

type PartItem<'a> = (
    &'a HudPart,
    &'a mut Node,
    &'a mut Visibility,
    &'a mut BackgroundColor,
    &'a mut BorderColor,
    &'a mut UiTransform,
    Option<&'a mut Text>,
    Option<&'a mut TextColor>,
);

/// Works out each player's view and makes the screen follow it.
fn draw_huds(
    time: Res<Time>,
    layout: Res<HudLayout>,
    armory: Res<Armory>,
    heroes: Query<(
        &Hero,
        Option<&Arsenal>,
        Option<&Health>,
        Option<&Bolts>,
        Option<&BoltMultiplier>,
        Option<&VendorMenu>,
    )>,
    mut huds: Query<&mut PlayerHud>,
    mut parts: Query<PartItem>,
) {
    let seconds = time.delta_secs();
    let mut shown = Vec::new();
    for mut hud in &mut huds {
        let Some((_, arsenal, health, bolts, doubled, menu)) =
            heroes.iter().find(|(hero, ..)| hero.player == hud.player)
        else {
            continue;
        };
        let view = hud_view(arsenal, &armory, health, bolts, doubled);
        let seen = Seen {
            gun_out: arsenal.is_some_and(|arsenal| arsenal.hand != Hand::Wrench),
            health: view.health,
            bolts: view.bolts,
            ring: view.ring.is_some(),
            killed: std::mem::take(&mut hud.killed),
            doubling: view.doubled.is_some(),
        };
        let showing = hud.clock.tick(seen, seconds, &layout.timings);
        let ammo = view
            .gun
            .as_ref()
            .and_then(|gun| Some((gun.weapon, gun.ammo?.now)));
        hud.flash = if ammo_rose(hud.seen_ammo, ammo) {
            layout.ammo_flash_seconds
        } else {
            (hud.flash - seconds).max(0.0)
        };
        hud.seen_ammo = ammo;
        let over = hud.notice.as_mut().is_some_and(|(_, left)| {
            *left -= seconds;
            *left <= 0.0
        });
        if over {
            hud.notice = None;
        }
        let help = hud.help.as_mut().and_then(|(help, since)| {
            *since += seconds;
            let words = help_words(*help);
            let phase = layout.timings.help_phase(*since, words.chars().count())?;
            Some((words, phase))
        });
        if help.is_none() {
            hud.help = None;
        }
        let fade = hud.fade;
        hud.fade = fade_after(hud.fade, seconds, layout.respawn_fade_seconds);
        shown.push(Shown {
            player: hud.player,
            fade,
            view,
            showing,
            flash: hud.flash / layout.ammo_flash_seconds.max(1e-3),
            notice: hud.notice.clone(),
            help,
            vendor: match menu {
                Some(VendorMenu {
                    open: Some(open), ..
                }) => arsenal.map(|arsenal| {
                    vendor_text(open, arsenal, &armory, bolts.map_or(0, |bolts| bolts.0))
                }),
                // UYA's prompt (text 0x856, "△ Activate Vendor"), worded by the demo.
                Some(menu) if menu.prompt => {
                    Some(("Quick select: Activate Vendor".to_string(), true))
                }
                _ => None,
            },
        });
    }

    for (part, mut node, mut visibility, mut background, mut border, mut transform, text, colour) in
        &mut parts
    {
        let Some(shown) = shown.iter().find(|shown| shown.player == part.player) else {
            continue;
        };
        let mut look = Look {
            visibility: &mut visibility,
            text,
            colour,
        };
        let view = &shown.view;
        let showing = &shown.showing;
        let pulsing = |colour: Rgb| {
            let pulse = showing.health_pulse.unwrap_or(0.0);
            rgb(colour).mix(&rgb(layout.pulse_colour), pulse)
        };
        match part.part {
            Part::Fade => {
                look.show(shown.fade > 0.0);
                background.set_if_neq(BackgroundColor(Color::BLACK.with_alpha(shown.fade)));
            }
            Part::Health => look.show(showing.health),
            Part::Pip(pip) => {
                let (current, max) = view.health.unwrap_or((0, 0));
                let health = &layout.health;
                let (pips, lit) = health_pips(current, max, health.most_pips);
                look.show(pip < pips);
                let colour = if pip >= lit {
                    rgb(health.lost)
                } else {
                    pulsing(health.full)
                };
                background.set_if_neq(BackgroundColor(colour));
            }
            Part::HealthCount => {
                let (current, max) = view.health.unwrap_or((0, 0));
                look.text(&format!("{current}/{max}"));
                look.colour(pulsing(layout.text));
            }
            Part::Bolts => look.show(showing.bolts),
            Part::BoltsCount => look.text(&grouped(showing.count.shown)),
            Part::BoltsTally => {
                let count = showing.count;
                look.text(&tally(count));
                let colour = if count.tally < 0 {
                    layout.bolts.loss
                } else {
                    layout.bolts.gain
                };
                look.colour(rgb(colour).with_alpha(count.tally_alpha));
            }
            Part::BoltsTimes => {
                let Some(doubled) = view.doubled else {
                    look.show(false);
                    continue;
                };
                look.show(true);
                look.text(&format!("x{}", doubled.apply(1)));
                let (scale, [r, g, b]) = doubler_look(doubled.ticks);
                look.colour(Color::srgb_u8(r, g, b).with_alpha(DOUBLER_ALPHA));
                let scale = Vec2::splat(scale / DOUBLER_SCALE);
                if transform.scale != scale {
                    transform.scale = scale;
                }
            }
            Part::Gun => look.show(showing.gun && view.gun.is_some()),
            Part::GunShape | Part::GunMark => {
                let Some(gun) = &view.gun else {
                    continue;
                };
                let alpha = if gun.in_hand { 1.0 } else { layout.dimmed };
                let icon = IconLook::of(&layout, &armory, gun.weapon);
                if part.part == Part::GunShape {
                    icon.paint(
                        layout.gun.icon,
                        alpha,
                        &mut node,
                        &mut background,
                        &mut border,
                        &mut transform,
                    );
                } else {
                    look.text(&icon.mark);
                    look.colour(icon.mark_colour().with_alpha(alpha));
                }
            }
            Part::GunName => {
                let Some(gun) = &view.gun else {
                    continue;
                };
                look.text(&format!("{} {}", gun.name, gun.tier));
                let alpha = if gun.in_hand { 1.0 } else { layout.dimmed };
                look.colour(rgb(layout.text).with_alpha(alpha));
            }
            Part::Ammo => {
                let Some((gun, ammo)) = view.gun.as_ref().and_then(|gun| Some((gun, gun.ammo?)))
                else {
                    look.show(false);
                    continue;
                };
                look.show(true);
                look.text(&format!("{}/{}", ammo.now, ammo.most));
                let pulse = ammo_pulse(ammo, layout.timings.low_share, showing.pulse);
                let colour = rgb(layout.text)
                    .mix(&rgb(layout.pulse_colour), pulse)
                    .mix(&rgb(layout.ammo_flash_colour), shown.flash);
                let alpha = if gun.in_hand { 1.0 } else { layout.dimmed };
                look.colour(colour.with_alpha(alpha));
            }
            Part::XpBar => look.show(view.gun.as_ref().is_some_and(|gun| gun.xp.is_some())),
            Part::XpFill => {
                let share = view.gun.as_ref().and_then(|gun| gun.xp).unwrap_or(0.0);
                let width = percent(share * 100.0);
                if node.width != width {
                    node.width = width;
                }
            }
            Part::Recent => look.show(showing.gun && view.gun.is_some()),
            Part::RecentShape(index) | Part::RecentMark(index) => {
                let Some(weapon) = view.recent[index] else {
                    look.show(false);
                    continue;
                };
                look.show(true);
                let icon = IconLook::of(&layout, &armory, weapon);
                let alpha = layout.gun.recent_alpha;
                if matches!(part.part, Part::RecentShape(_)) {
                    icon.paint(
                        layout.gun.recent,
                        alpha,
                        &mut node,
                        &mut background,
                        &mut border,
                        &mut transform,
                    );
                } else {
                    look.text(&icon.mark);
                    look.colour(icon.mark_colour().with_alpha(alpha));
                }
            }
            Part::Notice => match &shown.notice {
                Some((words, left)) => {
                    look.show(true);
                    look.text(words);
                    let fade = (left / NOTICE_FADE).clamp(0.0, 1.0);
                    look.colour(rgb(layout.level_up_colour).with_alpha(fade));
                }
                None => look.show(false),
            },
            Part::Help => look.show(shown.help.is_some()),
            Part::HelpBox => {
                let open = shown.help.map_or(0.0, |(_, phase)| phase.open);
                let scale = Vec2::new(1.0, open);
                if transform.scale != scale {
                    transform.scale = scale;
                }
            }
            Part::HelpText => match shown.help {
                // Laid out while hidden, so the box keeps its size as it opens.
                Some((words, phase)) => {
                    look.text(words);
                    look.show(phase.text);
                }
                None => look.show(false),
            },
            Part::Vendor => look.show(shown.vendor.is_some()),
            Part::VendorText => {
                let Some((words, can)) = &shown.vendor else {
                    continue;
                };
                look.text(words);
                let alpha = if *can { 1.0 } else { layout.dimmed };
                look.colour(rgb(layout.text).with_alpha(alpha));
            }
            Part::Ring => look.show(view.ring.is_some()),
            Part::RingBack => {
                let Some(ring) = &view.ring else {
                    continue;
                };
                let [r, g, b, a] = layout.ring.back;
                background.set_if_neq(BackgroundColor(rgba([r, g, b, a * ring.shown])));
            }
            Part::RingLabel => {
                let Some(ring) = &view.ring else {
                    continue;
                };
                let chosen = ring
                    .highlighted
                    .and_then(|slot| ring.slots[slot].as_ref())
                    .map_or(String::new(), |gun| {
                        let ammo = gun.ammo.map_or(String::new(), |ammo| {
                            format!("\n{}/{}", ammo.now, ammo.most)
                        });
                        format!("\n{} {}{ammo}", gun.name, ring_tier(gun.level))
                    });
                look.text(&format!("Ring {} of {}{chosen}", ring.ring + 1, ring.rings));
                // Red while the gun picked is out of ammo.
                let empty = ring
                    .highlighted
                    .and_then(|slot| ring.slots[slot].as_ref())
                    .and_then(|gun| gun.ammo)
                    .is_some_and(|ammo| ammo.now == 0);
                let colour = if empty {
                    layout.empty_colour
                } else {
                    layout.text
                };
                look.colour(rgb(colour).with_alpha(ring.shown));
            }
            Part::Slot(slot) => {
                let Some(ring) = &view.ring else {
                    continue;
                };
                let lit = ring.highlighted == Some(slot);
                let edge = if lit {
                    layout.ring.highlight
                } else {
                    layout.ring.edge
                };
                border.set_if_neq(BorderColor::all(rgb(edge).with_alpha(ring.shown)));
                let [r, g, b, a] = layout.ring.slot_back;
                background.set_if_neq(BackgroundColor(rgba([r, g, b, a * ring.shown])));
                let scale = if lit {
                    layout.ring.highlight_scale
                } else {
                    1.0
                };
                transform.set_if_neq(UiTransform::from_scale(Vec2::splat(scale)));
            }
            Part::SlotShape(slot) | Part::SlotMark(slot) => {
                let gun = view
                    .ring
                    .as_ref()
                    .and_then(|ring| ring.slots[slot].as_ref());
                let Some(gun) = gun else {
                    look.show(false);
                    continue;
                };
                look.show(true);
                // A gun out of ammo can still be chosen, but shows it.
                let alpha = if gun.ammo.is_some_and(|ammo| ammo.now == 0) {
                    layout.dimmed
                } else {
                    1.0
                } * view.ring.as_ref().map_or(1.0, |ring| ring.shown);
                let icon = IconLook::of(&layout, &armory, gun.weapon);
                if matches!(part.part, Part::SlotShape(_)) {
                    icon.paint(
                        layout.ring.icon,
                        alpha,
                        &mut node,
                        &mut background,
                        &mut border,
                        &mut transform,
                    );
                } else {
                    look.text(&icon.mark);
                    look.colour(icon.mark_colour().with_alpha(alpha));
                }
            }
        }
    }
}

/// A part's visibility and text, changed only when they differ.
struct Look<'a, 'w> {
    visibility: &'a mut Mut<'w, Visibility>,
    text: Option<Mut<'w, Text>>,
    colour: Option<Mut<'w, TextColor>>,
}

impl Look<'_, '_> {
    fn show(&mut self, on: bool) {
        self.visibility.set_if_neq(if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }

    fn text(&mut self, words: &str) {
        if let Some(text) = &mut self.text
            && text.0 != words
        {
            text.0 = words.to_owned();
        }
    }

    fn colour(&mut self, colour: Color) {
        if let Some(text_colour) = &mut self.colour {
            text_colour.set_if_neq(TextColor(colour));
        }
    }
}

/// A gun's icon as drawn.
struct IconLook {
    shape: Shape,
    colour: Color,
    mark: String,
}

impl IconLook {
    fn of(layout: &HudLayout, armory: &Armory, weapon: WeaponId) -> Self {
        let (shape, colour, mark) = match armory.get(weapon) {
            Some(def) => layout.icon(def),
            None => (Shape::Square, [0.7, 0.7, 0.7], String::new()),
        };
        Self {
            shape,
            colour: rgb(colour),
            mark,
        }
    }

    /// Dark letters on a filled shape; an outline's letters take its colour.
    fn mark_colour(&self) -> Color {
        match self.shape {
            Shape::Ring => self.colour,
            _ => Color::srgb(0.06, 0.07, 0.1),
        }
    }

    /// Sizes and colours the shape's node, centred in an icon box of `size`.
    fn paint(
        &self,
        size: f32,
        alpha: f32,
        node: &mut Mut<Node>,
        background: &mut Mut<BackgroundColor>,
        border: &mut Mut<BorderColor>,
        transform: &mut Mut<UiTransform>,
    ) {
        let (width, height, radius, outline, turn) = match self.shape {
            Shape::Circle => (0.8, 0.8, BorderRadius::MAX, 0.0, 0.0),
            Shape::Square => (0.72, 0.72, BorderRadius::all(px(size * 0.1)), 0.0, 0.0),
            Shape::Diamond => (
                0.66,
                0.66,
                BorderRadius::all(px(size * 0.06)),
                0.0,
                FRAC_PI_4,
            ),
            Shape::Bar => (1.0, 0.42, BorderRadius::all(px(size * 0.21)), 0.0, 0.0),
            Shape::Ring => (0.84, 0.84, BorderRadius::MAX, size * 0.14, 0.0),
        };
        let (width, height) = (width * size, height * size);
        node.set_if_neq(Node {
            position_type: PositionType::Absolute,
            left: px((size - width) / 2.0),
            top: px((size - height) / 2.0),
            width: px(width),
            height: px(height),
            border: UiRect::all(px(outline)),
            border_radius: radius,
            ..default()
        });
        let colour = self.colour.with_alpha(alpha);
        let (fill, edge) = if outline > 0.0 {
            (Color::NONE, colour)
        } else {
            (colour, Color::NONE)
        };
        background.set_if_neq(BackgroundColor(fill));
        border.set_if_neq(BorderColor::all(edge));
        transform.set_if_neq(UiTransform::from_rotation(Rot2::radians(turn)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arsenal(armory: &Armory, names: &[&str]) -> Arsenal {
        let mut arsenal = Arsenal::default();
        for name in names {
            arsenal.give(armory.find(name).unwrap(), armory);
        }
        arsenal
    }

    #[test]
    fn the_vendor_s_menu_names_the_row_its_price_and_whether_he_can_buy_it() {
        let armory = Armory::uya();
        let mut owned = arsenal(&armory, &["N60 Storm"]);
        owned.guns[0].ammo = 140;
        let n60 = armory.find("N60 Storm").unwrap();
        let mut menu = OpenMenu {
            rows: vec![Row::Rounds(n60), Row::BuyAll],
            selected: 0,
            stage: Stage::List,
            said: None,
        };
        let (words, can) = vendor_text(&menu, &owned, &armory, 12_345);
        assert_eq!(
            words,
            "Vendor: 12,345 bolts\n< 1 of 2 >  N60 Storm ammo 140/150: 2 a round\n\
             Jump buys, quick select leaves"
        );
        assert!(can);
        menu.stage = Stage::Count(10);
        menu.said = Some((Said::Refused, 3));
        let (words, _) = vendor_text(&menu, &owned, &armory, 1);
        assert!(words.contains("Buy < 10 > for 20?"), "{words}");
        assert!(words.ends_with("You can't buy that"), "{words}");
        // One bolt buys no round.
        assert!(!vendor_text(&menu, &owned, &armory, 1).1);
    }

    #[test]
    fn the_bundled_layout_parses_with_uyas_timings() {
        let layout: HudLayout = ron::from_str(HUD_RON).unwrap();
        let timings = layout.timings;
        let uya = HudTimings::default();
        for (bundled, game) in [
            (timings.gun_after, uya.gun_after),
            (timings.health_after_kill, uya.health_after_kill),
            (timings.health_after_change, uya.health_after_change),
            (timings.bolts_after, uya.bolts_after),
            (timings.pulse, uya.pulse),
            (timings.tally_wait, uya.tally_wait),
        ] {
            assert!((bundled - game).abs() < 1e-3, "{bundled} against {game}");
        }
        assert_eq!(timings.low_share, 0.15);
    }

    #[test]
    fn the_respawn_fade_clears_by_an_eighth_a_frame() {
        let layout: HudLayout = ron::from_str(HUD_RON).unwrap();
        let mut fade = 1.0;
        for frame in 1..=8 {
            fade = fade_after(fade, 1.0 / 60.0, layout.respawn_fade_seconds);
            assert!(
                (fade - (1.0 - frame as f32 / 8.0)).abs() < 1e-4,
                "{frame}: {fade}"
            );
        }
        assert_eq!(fade, 0.0);
    }

    #[test]
    fn the_doubler_pulses_round_each_beep_and_shrinks_away_at_the_end() {
        let look = |ticks| {
            let (scale, colour) = doubler_look(ticks);
            ((scale * 10.0).round() / 10.0, colour)
        };
        let rest = [255, 213, 127];
        assert_eq!(look(1000), (1.5, rest));
        // Round the beep at 300: the colour is a tick behind the scale.
        assert_eq!(look(302), (1.6, rest));
        assert_eq!(look(301), (1.7, [255, 243, 157]));
        // The green's 273 spills into the blue for a tick.
        assert_eq!(look(300), (1.6, [255, 17, 187]));
        assert_eq!(look(299), (1.5, [255, 243, 157]));
        assert_eq!(look(295), (1.1, [255, 123, 37]));
        assert_eq!(look(292), (1.4, [255, 153, 67]));
        assert_eq!(look(291), (1.5, [255, 183, 97]));
        assert_eq!(look(290), (1.5, rest));
        // The same round 60; none round the last beep at 1.
        assert_eq!(look(60), look(300));
        assert_eq!(look(5), (1.5, rest));
        assert_eq!(look(4), (1.2, rest));
        assert_eq!(look(1), (0.3, rest));
        // Shown while doubled, as x2, x4 and on.
        let mut doubled = BoltMultiplier::default();
        let armory = Armory::uya();
        assert_eq!(
            hud_view(None, &armory, None, None, Some(&doubled)).doubled,
            None
        );
        doubled.add(1800);
        doubled.add(1800);
        let view = hud_view(None, &armory, None, None, Some(&doubled));
        assert_eq!(view.doubled.map(|doubled| doubled.apply(1)), Some(4));
    }

    #[test]
    fn the_bolt_tally_reads_plus_or_minus_with_thousands_apart() {
        let count = |tally| BoltCount {
            shown: 0,
            tally,
            tally_alpha: 1.0,
        };
        assert_eq!(tally(count(0)), "");
        assert_eq!(tally(count(1250)), "+1,250");
        assert_eq!(tally(count(-40)), "\u{2212}40");
    }

    #[test]
    fn ammo_pulses_only_under_15_percent_and_the_ring_labels_v1_to_v8() {
        let low = Ammo { now: 2, most: 40 };
        let fine = Ammo { now: 6, most: 40 };
        assert_eq!(ammo_pulse(low, 0.15, 0.7), 0.7);
        assert_eq!(ammo_pulse(fine, 0.15, 0.7), 0.0);
        assert_eq!(ring_tier(0), "V1");
        assert_eq!(ring_tier(7), "V8");
        let uya = Armory::uya();
        assert_eq!(tier(&uya.weapons[0], 7), "Omega");
        assert_eq!(tier(&Armory::dl().weapons[0], 7), "V8");
    }

    #[test]
    fn the_hud_shows_the_next_two_recent_guns_and_the_ring_as_it_opens() {
        let armory = Armory::uya();
        let mut arsenal = arsenal(&armory, &["N60 Storm", "Lava Gun", "Annihilator"]);
        assert_eq!(recent_view(&arsenal), [None, None]);
        let lava = armory.find("Lava Gun").unwrap();
        let annihilator = armory.find("Annihilator").unwrap();
        arsenal.choose(lava, &armory);
        arsenal.choose(annihilator, &armory);
        let n60 = armory.find("N60 Storm").unwrap();
        assert_eq!(recent_view(&arsenal), [Some(lava), Some(n60)]);

        assert_eq!(ring_view(&arsenal, &armory), None);
        let rules = armory.rules.ring;
        arsenal.quick.open = Some(rac_combat::weapons::ring::OpenRing {
            highlighted: Some(1),
            shown: 4,
            ..Default::default()
        });
        let ring = ring_view(&arsenal, &armory).unwrap();
        assert_eq!(ring.shown, 4.0 / f32::from(rules.open_ticks));
        assert_eq!(ring.slots[1].as_ref().map(|gun| gun.weapon), Some(lava));
        assert_eq!(ring.highlighted, Some(1));
    }

    #[test]
    fn health_pips_stand_for_points_then_shares() {
        assert_eq!(health_pips(7, 10, 20), (10, 7));
        assert_eq!(health_pips(0, 10, 20), (10, 0));
        // 40 points on 20 pips: a pip lit while any of its two points is left.
        assert_eq!(health_pips(3, 40, 20), (20, 2));
        assert_eq!(health_pips(5, 0, 20), (0, 0));
    }
}
