//! The vendor's screen while a player's menu is open, laid out as UYA's (PLAN.md P3.19;
//! `docs/research/weapons.md`, "The vendor's screen"): a wash over the view, and on a 4:3
//! screen in the middle the game's frame, panels, words and icons where its widget table
//! puts them ([`VendorScreenLayout`], `assets/vendor_screen.ron`).
//!
//! An app with the disc gives the game's art: the frame's meshes, numbered parts of UYA's
//! "BE_HW3D" resource ([`VendorScreenParts`]), and its texts, fonts, pictures and icons
//! ([`VendorScreenArt`]). The frame and panels never change, so they're painted once into
//! an image ([`paint`]); the words follow the menu, drawn in the game's fonts
//! ([`super::game_text`]) as images painted when they change. The row's picture shows in
//! its panel and the rows' icons run along the strip with the one picked framed in the
//! middle, its icon by the price ([`draw_vendor_icons`]).
//!
//! Without the disc the demo draws its own outlines and words in the UI's font, turns
//! the row's gun in the picture panel, drawn by a camera of the screen's own into an
//! image ([`draw_vendor_pictures`]), and shows the HUD's placeholder icons.

use std::collections::BTreeMap;

use bevy::{
    asset::RenderAssetUsages,
    camera::{RenderTarget, visibility::RenderLayers},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use rac_combat::{
    Armory, Arsenal, VendorMenu, WeaponId,
    pickups::{OpenMenu, Row, Said, Stage, VendorShop, vendor},
};
use rac_hero::Hero;
use rac_rig::RigGuns;
use serde::{Deserialize, Serialize};

use super::game_text::{self, GameFont, TextLook};
use super::{HudLayout, IconLook, Shape, grouped, tier};
use crate::{Bolts, DemoEntity};

/// The bundled layout.
pub const VENDOR_SCREEN_RON: &str = include_str!("../../assets/vendor_screen.ron");

/// The game's screen, whose pixels the parts are measured in.
const GAME_SCREEN: Vec2 = Vec2::new(512.0, 416.0);
/// The painted image's size, 4:3 as the screen it covers.
const PAINTED: (u32, u32) = (1024, 768);
/// A said word stays on the screen this many ticks.
const SAID_TICKS: u32 = 90;

/// A colour as the game gives it: sRGB bytes, and an alpha with 0x80 opaque.
pub type GsColour = (u8, u8, u8, u8);

/// Where the screen's parts go and how they look (`assets/vendor_screen.ron`).
#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VendorScreenLayout {
    /// Over the player's whole view, behind the screen.
    pub wash: GsColour,
    /// The frame, drawn in order over the panels.
    pub sprites: Vec<Sprite>,
    pub panels: Vec<Panel>,
    /// The demo's frame when there are no parts.
    pub placeholder: Vec<Outline>,
    pub text: GsColour,
    /// A price his bolts fall short of.
    pub grey: GsColour,
    /// A font size of 1 as a share of the screen's height.
    pub text_size: f32,
    pub title: Spot,
    pub cost: Spot,
    pub price: Spot,
    pub ammo: Spot,
    pub bolts: Spot,
    pub buy: Spot,
    pub exit: Spot,
    pub details: TextBox,
    /// Where the row's gun is drawn (0x48001E).
    pub picture: Panel,
    pub icons: IconsLayout,
    /// "You're maxed out!", in the price's place when there's nothing to buy.
    pub maxed: Spot,
    /// The game's own words and icons, for an app that gives them.
    pub game: GameWords,
}

/// The game's words, pictures and icons the screen shows when an app gives
/// [`VendorScreenArt`]: text numbers, picture numbers and icon ids.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameWords {
    pub cost: u32,
    pub buy: u32,
    pub exit: u32,
    pub maxed: u32,
    /// What a rounds row's title adds to its gun's name.
    pub ammo: u32,
    pub buy_all: u32,
    pub buy_all_about: u32,
    /// Said after buying, and when his bolts fall short.
    pub thanks: u32,
    pub short: u32,
    pub buy_all_picture: u16,
    pub ammo_icon: u16,
    /// The fonts (0 bold, 1 demi) of the lines and of the description.
    pub line_font: usize,
    pub details_font: usize,
    /// A line's height in the font's pixels.
    pub line_height: f32,
    /// The words' shadow: its offset in the font's pixels and its colour.
    pub shadow: Option<(f32, GsColour)>,
    /// The colours codes 0x09 to 0x0F switch to.
    pub colours: [GsColour; 7],
    /// Icons the screen always shows.
    pub icons: Vec<FixedIcon>,
}

/// An icon in a set place: its id, its middle and size as shares of the screen, and
/// whether it goes with the price (and is hidden with it).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixedIcon {
    pub id: u16,
    pub at: (f32, f32),
    pub size: (f32, f32),
    pub with_price: bool,
}

/// The game's own art, which an app with the disc gives: the texts and fonts the words
/// are drawn in, the vendor's pictures and the HUD's icons. Empty, the screen keeps the
/// demo's words, its turning model and its placeholder icons.
#[derive(Resource, Debug, Clone, Default)]
pub struct VendorScreenArt {
    /// Texts by number, in the game's codes ([`super::game_text`]).
    pub texts: BTreeMap<u32, String>,
    /// The bold font and the demi font.
    pub fonts: Vec<GameFont>,
    /// The vendor's pictures by number (an image id less one).
    pub pictures: Vec<Option<Handle<Image>>>,
    /// The HUD's icons by id, white where the game's are 0x80 grey, for a colour to tint.
    pub icons: BTreeMap<u16, Handle<Image>>,
}

impl VendorScreenArt {
    /// Whether it has the words and fonts to draw the screen's words.
    pub fn has_words(&self) -> bool {
        !self.texts.is_empty() && self.fonts.len() >= 2
    }

    fn text(&self, number: u32) -> String {
        self.texts.get(&number).cloned().unwrap_or_default()
    }

    fn picture(&self, number: u16) -> Option<&Handle<Image>> {
        self.pictures.get(usize::from(number))?.as_ref()
    }
}

/// The rows' icons: the row's by the price, and the strip's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IconsLayout {
    /// The row's icon's middle (0x48001F).
    pub row: (f32, f32),
    /// The strip's middle, where the row picked is, and how far apart its icons are, as
    /// shares of the screen's width.
    pub strip: (f32, f32),
    pub spacing: f32,
    /// An icon's width and height, as a share of the screen's width.
    pub size: f32,
    /// The strip's icons' alphas, from the middle out; there are as many each side as
    /// there are fades after the first.
    pub fades: Vec<f32>,
    /// The frame round the row picked: its size as shares of the screen, its edge's width
    /// as a share of the screen's height.
    pub frame: (f32, f32),
    pub frame_width: f32,
    /// Buy-all's icon.
    pub ammo: AmmoIcon,
}

/// Buy-all's placeholder icon.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AmmoIcon {
    pub shape: Shape,
    pub colour: super::Rgb,
    pub mark: String,
}

impl Default for VendorScreenLayout {
    fn default() -> Self {
        ron::from_str(VENDOR_SCREEN_RON).expect("the bundled vendor screen layout parses")
    }
}

/// A mesh part drawn at `at` (its middle, as a share of the screen), scaled.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sprite {
    pub part: u32,
    pub at: (f32, f32),
    /// A negative scale mirrors it.
    pub scale: (f32, f32),
    pub colour: GsColour,
}

/// A plain box: its middle and size as shares of the screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Panel {
    pub at: (f32, f32),
    pub size: (f32, f32),
    pub colour: GsColour,
}

/// A box's edge, `width` a share of the screen's height.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Outline {
    pub at: (f32, f32),
    pub size: (f32, f32),
    pub width: f32,
    pub colour: GsColour,
}

/// A line of words: where it's anchored, which of its ends is there, its size.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub at: (f32, f32),
    pub align: Align,
    pub scale: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    Left,
    Centre,
    Right,
}

/// Words that wrap: the box's top left and size.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TextBox {
    pub at: (f32, f32),
    pub size: (f32, f32),
    pub scale: f32,
}

/// A mesh part as triangles in the game's screen pixels from its middle, x right and y
/// up, at scale 1. The disc's parts' vertices are all the neutral colour, so a sprite's
/// colour is all there is to it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScreenMesh {
    pub triangles: Vec<[[f32; 2]; 3]>,
}

/// The frame's parts by number, from the disc; empty for the demo's own frame.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct VendorScreenParts(pub BTreeMap<u32, ScreenMesh>);

/// The painted frame and panels.
#[derive(Resource, Debug, Clone, Default)]
pub struct VendorScreenImage(pub Handle<Image>);

/// The screen's words for the menu as it stands.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VendorWords {
    /// The row's name.
    pub title: String,
    /// What the row is, the question being asked, and what the last press did.
    pub details: String,
    pub cost: String,
    pub price: String,
    /// His bolts buy it: the price in the words' colour and BUY shown, or grey and not.
    pub can: bool,
    /// There's nothing to buy (the gun is full, or every gun): "maxed" shows in the
    /// price's place.
    pub maxed: Option<String>,
    /// A rounds row's ammo, now and most.
    pub ammo: String,
    pub bolts: String,
    pub buy: String,
    pub exit: String,
}

/// The words for `menu`, for a hero with `arsenal` and `bolts`: the game's (`art`'s texts,
/// numbered by `game` and the guns' [`rac_combat::weapons::GunArt`]) where the app gives them, as
/// UYA's screen says them (`vendor_screen_update`, 0x4BEED8), or else the demo's.
pub fn vendor_words(
    menu: &OpenMenu,
    arsenal: &Arsenal,
    armory: &Armory,
    shop: &VendorShop,
    bolts: u32,
    art: &VendorScreenArt,
    game: &GameWords,
) -> VendorWords {
    let row = menu.row();
    let name = |weapon: WeaponId, level: u8| {
        armory
            .get(weapon)
            .map_or(String::new(), |def| def.name_at(level).to_owned())
    };
    // A gun's game name and description at a level, when there are texts for it.
    let said = |weapon: WeaponId, level: u8| {
        let gun = armory.get(weapon)?.art.as_ref()?;
        if !art.has_words() {
            return None;
        }
        let at = |numbers: &[u32]| {
            let number = numbers.get(usize::from(level)).or(numbers.first())?;
            Some(art.text(*number))
        };
        Some((at(&gun.names)?, at(&gun.about)?))
    };
    let price = vendor::price(row, arsenal, armory, shop);
    let bought = armory.rules.bought_level;
    let words = art.has_words();
    let (title, what, ammo, full) = match row {
        Row::Rounds(weapon) => {
            let gun = arsenal.gun(weapon);
            let level = gun.map_or(0, |gun| gun.level);
            let most = armory.get(weapon).map_or(0, |def| def.level(level).ammo);
            let now = gun.map_or(0, |gun| gun.ammo);
            let (title, what) = match said(weapon, level) {
                Some((title, what)) => (format!("{title}-{}", art.text(game.ammo)), what),
                None => (
                    name(weapon, level),
                    format!("Ammo, {} bolts a round", grouped(price)),
                ),
            };
            (title, what, format!("{now}/{most}"), now >= most)
        }
        Row::BuyAll if words => (
            art.text(game.buy_all),
            art.text(game.buy_all_about),
            String::new(),
            price == 0,
        ),
        Row::BuyAll => (
            "All Ammo".to_owned(),
            "Fills every gun he has".to_owned(),
            String::new(),
            price == 0,
        ),
        Row::Gun(weapon) | Row::Free(weapon) | Row::Owned(weapon)
            if let Some((title, what)) = said(weapon, 0) =>
        {
            (title, what, String::new(), false)
        }
        Row::Upgrade(weapon) if let Some((title, what)) = said(weapon, bought) => {
            (title, what, String::new(), false)
        }
        Row::Gun(weapon) => (
            name(weapon, 0),
            "A new gun".to_owned(),
            String::new(),
            false,
        ),
        Row::Free(weapon) => (
            name(weapon, 0),
            "Free, for your Going Commando save".to_owned(),
            String::new(),
            false,
        ),
        Row::Owned(weapon) => (
            name(weapon, 0),
            "You have it".to_owned(),
            String::new(),
            false,
        ),
        Row::Upgrade(weapon) => (
            name(weapon, bought),
            format!(
                "An upgrade to {}",
                armory.get(weapon).map_or("", |def| tier(def, bought))
            ),
            String::new(),
            false,
        ),
    };
    let ask = match menu.stage {
        Stage::List => String::new(),
        Stage::Count(count) => format!("\n\nBuy < {count} > for {}?", grouped(price * count)),
        Stage::Confirm => format!("\n\nBuy the {title}?"),
    };
    let break_line = if words { "\u{1}\u{1}" } else { "\n\n" };
    let ask = if words {
        ask.replace('\n', "\u{1}")
    } else {
        ask
    };
    let said = match menu.said {
        Some((said, ticks)) if ticks < SAID_TICKS => match said {
            Said::Bought if words => format!("{break_line}{}", art.text(game.thanks)),
            Said::Short if words => format!("{break_line}{}", art.text(game.short)),
            Said::Bought => "\n\nBought".to_owned(),
            Said::Refused => format!("{break_line}You can't buy that"),
            Said::Short => "\n\nNot enough bolts".to_owned(),
            Said::Back => String::new(),
        },
        _ => String::new(),
    };
    let maxed = full.then(|| {
        if words {
            art.text(game.maxed)
        } else {
            "You're maxed out!".to_owned()
        }
    });
    let (cost, buy, exit) = if words {
        (art.text(game.cost), art.text(game.buy), art.text(game.exit))
    } else {
        (
            "Cost:".to_owned(),
            "Jump: BUY".to_owned(),
            match menu.stage {
                Stage::List => "Quick select: EXIT",
                Stage::Count(_) | Stage::Confirm => "Quick select: BACK",
            }
            .to_owned(),
        )
    };
    VendorWords {
        title,
        details: format!("{what}{ask}{said}"),
        cost,
        price: grouped(price),
        can: vendor::can_buy(row, arsenal, armory, shop, bolts),
        maxed,
        ammo,
        bolts: grouped(bolts),
        buy,
        exit,
    }
}

/// An RGBA image whose colours are premultiplied by their alpha while it's painted.
struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<[f32; 4]>,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![[0.0; 4]; (width * height) as usize],
        }
    }

    /// Lays `colour` over the pixel at `x`, `y` over `cover` of it, as the GS blends
    /// (alpha 0x80 full).
    fn blend(&mut self, x: u32, y: u32, colour: GsColour, cover: f32) {
        let (r, g, b, a) = colour;
        let alpha = (f32::from(a) / 128.0).min(1.0) * cover;
        let pixel = &mut self.pixels[(y * self.width + x) as usize];
        for (channel, value) in pixel.iter_mut().zip([r, g, b]) {
            *channel = f32::from(value) / 255.0 * alpha + *channel * (1.0 - alpha);
        }
        pixel[3] = alpha + pixel[3] * (1.0 - alpha);
    }

    /// Fills the box from `min` to `max` (in pixels), its edges' pixels by how much of
    /// them it covers.
    fn rect(&mut self, min: Vec2, max: Vec2, colour: GsColour) {
        let size = Vec2::new(self.width as f32, self.height as f32);
        let (low, high) = (min.max(Vec2::ZERO), max.min(size));
        if low.x >= high.x || low.y >= high.y {
            return;
        }
        for y in low.y as u32..(high.y.ceil() as u32).min(self.height) {
            let down = (high.y.min(y as f32 + 1.0) - low.y.max(y as f32)).max(0.0);
            for x in low.x as u32..(high.x.ceil() as u32).min(self.width) {
                let across = (high.x.min(x as f32 + 1.0) - low.x.max(x as f32)).max(0.0);
                if across * down > 0.0 {
                    self.blend(x, y, colour, across * down);
                }
            }
        }
    }

    /// Fills a triangle (in pixels), each pixel by how many of four samples in it are in.
    fn triangle(&mut self, [a, b, c]: [Vec2; 3], colour: GsColour) {
        let edge = |p: Vec2, q: Vec2, at: Vec2| (q - p).perp_dot(at - p);
        let area = edge(a, b, c);
        if area.abs() < 1e-6 {
            return;
        }
        let low = a.min(b).min(c).max(Vec2::ZERO);
        let high = a
            .max(b)
            .max(c)
            .min(Vec2::new(self.width as f32, self.height as f32));
        if low.x >= high.x || low.y >= high.y {
            return;
        }
        let inside = |at: Vec2| {
            let (u, v, w) = (edge(b, c, at), edge(c, a, at), edge(a, b, at));
            if area > 0.0 {
                u >= 0.0 && v >= 0.0 && w >= 0.0
            } else {
                u <= 0.0 && v <= 0.0 && w <= 0.0
            }
        };
        const SAMPLES: [Vec2; 4] = [
            Vec2::new(0.25, 0.25),
            Vec2::new(0.75, 0.25),
            Vec2::new(0.25, 0.75),
            Vec2::new(0.75, 0.75),
        ];
        for y in low.y as u32..(high.y.ceil() as u32).min(self.height) {
            for x in low.x as u32..(high.x.ceil() as u32).min(self.width) {
                let corner = Vec2::new(x as f32, y as f32);
                let hits = SAMPLES
                    .iter()
                    .filter(|&&sample| inside(corner + sample))
                    .count();
                if hits > 0 {
                    self.blend(x, y, colour, hits as f32 / 4.0);
                }
            }
        }
    }

    /// sRGB bytes, no longer premultiplied.
    fn into_rgba8(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.pixels.len() * 4);
        for [r, g, b, a] in self.pixels {
            let un = |channel: f32| {
                if a > 0.0 {
                    (channel / a * 255.0).round().clamp(0.0, 255.0) as u8
                } else {
                    0
                }
            };
            out.extend([
                un(r),
                un(g),
                un(b),
                (a * 255.0).round().clamp(0.0, 255.0) as u8,
            ]);
        }
        out
    }
}

/// The screen's frame and panels as RGBA sRGB bytes, `width` × `height` covering the 4:3
/// screen: the panels, then the parts the layout's sprites name (or the demo's outlines
/// when there are none).
pub fn paint(
    layout: &VendorScreenLayout,
    parts: &VendorScreenParts,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let mut canvas = Canvas::new(width, height);
    let size = Vec2::new(width as f32, height as f32);
    let place = |(x, y): (f32, f32)| Vec2::new(x, y) * size;
    for panel in &layout.panels {
        let (middle, half) = (place(panel.at), place(panel.size) / 2.0);
        canvas.rect(middle - half, middle + half, panel.colour);
    }
    if parts.0.is_empty() {
        for outline in &layout.placeholder {
            let (middle, half) = (place(outline.at), place(outline.size) / 2.0);
            let (min, max) = (middle - half, middle + half);
            let band = outline.width * size.y;
            let colour = outline.colour;
            canvas.rect(min, Vec2::new(max.x, min.y + band), colour);
            canvas.rect(Vec2::new(min.x, max.y - band), max, colour);
            canvas.rect(
                Vec2::new(min.x, min.y + band),
                Vec2::new(min.x + band, max.y - band),
                colour,
            );
            canvas.rect(
                Vec2::new(max.x - band, min.y + band),
                Vec2::new(max.x, max.y - band),
                colour,
            );
        }
    }
    for sprite in &layout.sprites {
        let Some(mesh) = parts.0.get(&sprite.part) else {
            continue;
        };
        let (middle, scale) = (place(sprite.at), Vec2::new(sprite.scale.0, sprite.scale.1));
        // The game's pixels as shares of its screen, y down.
        let to_canvas = |[x, y]: [f32; 2]| middle + Vec2::new(x, -y) * scale / GAME_SCREEN * size;
        for triangle in &mesh.triangles {
            canvas.triangle(triangle.map(to_canvas), sprite.colour);
        }
    }
    canvas.into_rgba8()
}

/// Whether the parts or the layout changed (or came) since the screen was painted.
pub(super) fn changed(layout: Res<VendorScreenLayout>, parts: Res<VendorScreenParts>) -> bool {
    layout.is_changed() || parts.is_changed()
}

/// Paints the frame and panels again when the parts or the layout change.
pub(super) fn paint_vendor_screen(
    mut commands: Commands,
    layout: Res<VendorScreenLayout>,
    parts: Res<VendorScreenParts>,
    images: Option<ResMut<Assets<Image>>>,
) {
    let Some(mut images) = images else {
        return;
    };
    let (width, height) = PAINTED;
    let image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        paint(&layout, &parts, width, height)
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, a]| {
                let alpha = linear_alpha(f32::from(a) / 255.0);
                [r, g, b, (alpha * 255.0).round() as u8]
            })
            .collect(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    commands.insert_resource(VendorScreenImage(images.add(image)));
}

/// A player's vendor screen: the wash over their view.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct VendorScreen {
    player: usize,
}

/// The 4:3 screen inside it, with the painted image.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct VendorBox;

/// One of the screen's lines of words.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum VendorWord {
    Title,
    Details,
    Cost,
    Price,
    Ammo,
    Bolts,
    Buy,
    Exit,
}

const WORDS: [VendorWord; 8] = [
    VendorWord::Title,
    VendorWord::Details,
    VendorWord::Cost,
    VendorWord::Price,
    VendorWord::Ammo,
    VendorWord::Bolts,
    VendorWord::Buy,
    VendorWord::Exit,
];

fn gs_colour((r, g, b, a): GsColour) -> Color {
    Color::srgba(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        linear_alpha((f32::from(a) / 128.0).min(1.0)),
    )
}

/// The alpha that, blended in linear light as Bevy's UI is, leaves as much of what's
/// behind as `alpha` does blended in sRGB as the GS does: the game's dark wash and
/// panels would look thin otherwise. Black over anything comes out the same.
pub fn linear_alpha(alpha: f32) -> f32 {
    1.0 - bevy::math::ops::powf(1.0 - alpha.clamp(0.0, 1.0), 2.2)
}

/// Spawns `player`'s screen under their HUD's root, hidden until their menu opens.
pub(super) fn spawn(root: &mut ChildSpawnerCommands, player: usize) {
    root.spawn((
        VendorScreen { player },
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Visibility::Hidden,
    ))
    .with_children(|screen| {
        screen
            .spawn((VendorBox, Node::default(), ImageNode::default()))
            .with_children(|frame| {
                for word in WORDS {
                    frame.spawn((
                        word,
                        Node {
                            position_type: PositionType::Absolute,
                            ..default()
                        },
                        Text::new(""),
                        TextFont::default(),
                        TextColor(Color::WHITE),
                        TextShadow {
                            offset: Vec2::splat(1.5),
                            color: Color::srgba(0.0, 0.0, 0.0, 0.8),
                        },
                        TextLayout::justify(match word {
                            VendorWord::Cost | VendorWord::Bolts => Justify::Right,
                            VendorWord::Details | VendorWord::Price | VendorWord::Ammo => {
                                Justify::Left
                            }
                            _ => Justify::Center,
                        }),
                    ));
                }
                for word in WORDS {
                    frame.spawn((
                        VendorWordArt(word),
                        PaintedWords::default(),
                        Node {
                            position_type: PositionType::Absolute,
                            ..default()
                        },
                        ImageNode::default(),
                        Visibility::Hidden,
                    ));
                }
                for index in 0..FIXED_ICONS {
                    frame.spawn((
                        VendorFixedIcon(index),
                        Node {
                            position_type: PositionType::Absolute,
                            ..default()
                        },
                        ImageNode::default(),
                        Visibility::Hidden,
                    ));
                }
                frame.spawn((
                    VendorPictureNode,
                    Node {
                        position_type: PositionType::Absolute,
                        ..default()
                    },
                    ImageNode::default(),
                    Visibility::Hidden,
                ));
                let slots = (-ICON_SLOTS..=ICON_SLOTS).map(IconSlot::Strip);
                for slot in slots.chain([IconSlot::Row]) {
                    frame
                        .spawn((
                            VendorIcon(slot),
                            Node {
                                position_type: PositionType::Absolute,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            Visibility::Hidden,
                        ))
                        .with_children(|icon| {
                            icon.spawn((
                                VendorIconShape,
                                Node::default(),
                                BackgroundColor::default(),
                                BorderColor::default(),
                                UiTransform::default(),
                            ));
                            icon.spawn((
                                VendorIconMark,
                                Text::new(""),
                                TextFont::default(),
                                TextColor::default(),
                            ));
                            icon.spawn((
                                VendorIconArt,
                                Node {
                                    position_type: PositionType::Absolute,
                                    width: percent(100),
                                    height: percent(100),
                                    ..default()
                                },
                                ImageNode::default(),
                                Visibility::Hidden,
                            ));
                        });
                }
                frame.spawn((
                    VendorIconFrame,
                    Node {
                        position_type: PositionType::Absolute,
                        ..default()
                    },
                    BorderColor::default(),
                ));
            });
    });
}

/// The most strip icons each side of the row picked.
const ICON_SLOTS: i8 = 6;
/// The most icons in set places ([`GameWords::icons`]).
const FIXED_ICONS: usize = 4;

/// One of the screen's lines of words drawn in the game's font, an image.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct VendorWordArt(VendorWord);

/// What a word's image was painted from (the words, font, colour, wrap and alignment),
/// its size in the font's pixels and its widest line's width.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub(super) struct PaintedWords {
    key: Option<(String, usize, GsColour, Option<u32>, Option<u32>, u32)>,
    size: Vec2,
    width: f32,
}

/// One of the icons in set places.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct VendorFixedIcon(usize);

/// A row's icon as the game's image, when the app gives it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct VendorIconArt;

/// The panel the row's gun is drawn in.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct VendorPictureNode;

/// One of the rows' icons: in the strip, so many rows from the one picked, or the row's
/// own by the price.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct VendorIcon(IconSlot);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IconSlot {
    Strip(i8),
    Row,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct VendorIconShape;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct VendorIconMark;

/// The frame round the row picked in the strip.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct VendorIconFrame;

/// The open menu of the player whose screen holds `frame` (the 4:3 box), and the box's size
/// in logical pixels.
fn open_at<'a>(
    frame: (&ChildOf, &ComputedNode),
    screens: &Query<&VendorScreen>,
    heroes: &'a Query<(&Hero, Option<&Arsenal>, Option<&Bolts>, Option<&VendorMenu>)>,
) -> Option<(&'a OpenMenu, Option<&'a Arsenal>, Vec2)> {
    let (parent, computed) = frame;
    let player = screens.get(parent.parent()).ok()?.player;
    let (_, arsenal, _, menu) = heroes.iter().find(|(hero, ..)| hero.player == player)?;
    let open = menu?.open.as_ref()?;
    Some((
        open,
        arsenal,
        computed.size() * computed.inverse_scale_factor(),
    ))
}

/// How a row's icon is drawn: its gun's, or buy-all's.
fn row_icon(row: Row, hud: &HudLayout, armory: &Armory, ammo: &AmmoIcon) -> IconLook {
    match row.weapon() {
        Some(weapon) => IconLook::of(hud, armory, weapon),
        None => IconLook {
            shape: ammo.shape,
            colour: super::rgb(ammo.colour),
            mark: ammo.mark.clone(),
        },
    }
}

/// A row's icon as the game's image id: its gun's, or buy-all's ammo.
fn row_icon_id(row: Row, armory: &Armory, game: &GameWords) -> Option<u16> {
    match row.weapon() {
        Some(weapon) => Some(armory.get(weapon)?.art.as_ref()?.icon),
        None => Some(game.ammo_icon),
    }
}

/// Places and paints the rows' icons and the strip's frame: the game's icons, tinted, when
/// the app gives them, else the HUD's placeholders.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn draw_vendor_icons(
    hud: Res<HudLayout>,
    layout: Res<VendorScreenLayout>,
    art: Res<VendorScreenArt>,
    armory: Res<Armory>,
    heroes: Query<(&Hero, Option<&Arsenal>, Option<&Bolts>, Option<&VendorMenu>)>,
    screens: Query<&VendorScreen>,
    boxes: Query<(Entity, &ChildOf, &ComputedNode), With<VendorBox>>,
    mut icons: Query<
        (&VendorIcon, &ChildOf, &mut Node, &mut Visibility, &Children),
        (
            Without<VendorIconShape>,
            Without<VendorIconFrame>,
            Without<VendorIconArt>,
        ),
    >,
    mut icon_art: Query<
        (&mut ImageNode, &mut Visibility),
        (With<VendorIconArt>, Without<VendorIcon>),
    >,
    mut shapes: Query<
        (
            &mut Node,
            &mut BackgroundColor,
            &mut BorderColor,
            &mut UiTransform,
        ),
        (
            With<VendorIconShape>,
            Without<VendorIcon>,
            Without<VendorIconFrame>,
        ),
    >,
    mut marks: Query<(&mut Text, &mut TextFont, &mut TextColor), With<VendorIconMark>>,
    mut frames: Query<
        (&ChildOf, &mut Node, &mut BorderColor),
        (
            With<VendorIconFrame>,
            Without<VendorIcon>,
            Without<VendorIconShape>,
        ),
    >,
) {
    let icons_layout = &layout.icons;
    for (frame, parent, computed) in &boxes {
        let Some((open, _, size)) = open_at((parent, computed), &screens, &heroes) else {
            continue;
        };
        let side = icons_layout.size * size.x;
        for (icon, parent, mut node, mut seen, children) in &mut icons {
            if parent.parent() != frame {
                continue;
            }
            let (index, alpha, (x, y)) = match icon.0 {
                IconSlot::Row => (Some(open.selected), 1.0, icons_layout.row),
                IconSlot::Strip(slot) => {
                    let fade = icons_layout.fades.get(usize::from(slot.unsigned_abs()));
                    let index = open.selected.checked_add_signed(isize::from(slot));
                    let (sx, sy) = icons_layout.strip;
                    let x = sx + f32::from(slot) * icons_layout.spacing;
                    (
                        index.filter(|&index| index < open.rows.len() && fade.is_some()),
                        fade.copied().unwrap_or(0.0),
                        (x, sy),
                    )
                }
            };
            let Some(index) = index else {
                seen.set_if_neq(Visibility::Hidden);
                continue;
            };
            seen.set_if_neq(Visibility::Inherited);
            node.left = px(x * size.x - side / 2.0);
            node.top = px(y * size.y - side / 2.0);
            node.width = px(side);
            node.height = px(side);
            let row = open.rows[index];
            let look = row_icon(row, &hud, &armory, &icons_layout.ammo);
            // A gun he owns, in the GC list, is greyed.
            let alpha = if matches!(row, Row::Owned(_)) {
                alpha * 0.4
            } else {
                alpha
            };
            let game_icon =
                row_icon_id(row, &armory, &layout.game).and_then(|id| art.icons.get(&id));
            // With the game's icon, the placeholder is painted clear.
            let placeholder = if game_icon.is_some() { 0.0 } else { alpha };
            for &child in children {
                if let Ok((mut node, mut background, mut border, mut transform)) =
                    shapes.get_mut(child)
                {
                    look.paint(
                        side,
                        placeholder,
                        &mut node,
                        &mut background,
                        &mut border,
                        &mut transform,
                    );
                }
                if let Ok((mut text, mut font, mut colour)) = marks.get_mut(child) {
                    set_text(&mut text, &look.mark);
                    font.font_size = FontSize::Px(side * 0.3);
                    colour.set_if_neq(TextColor(look.mark_colour().with_alpha(placeholder)));
                }
                if let Ok((mut image, mut seen)) = icon_art.get_mut(child) {
                    let Some(handle) = game_icon else {
                        seen.set_if_neq(Visibility::Hidden);
                        continue;
                    };
                    if image.image != *handle {
                        image.image = handle.clone();
                    }
                    let tint = gs_colour(layout.text);
                    image.color = tint.with_alpha(tint.alpha() * alpha);
                    seen.set_if_neq(Visibility::Inherited);
                }
            }
        }
        for (parent, mut node, mut border) in &mut frames {
            if parent.parent() != frame {
                continue;
            }
            let (w, h) = icons_layout.frame;
            let (x, y) = icons_layout.strip;
            node.left = px((x - w / 2.0) * size.x);
            node.top = px((y - h / 2.0) * size.y);
            node.width = px(w * size.x);
            node.height = px(h * size.y);
            node.border = UiRect::all(px(icons_layout.frame_width * size.y));
            border.set_if_neq(BorderColor::all(gs_colour(layout.text)));
        }
    }
}

/// A player's picture of the row's gun: a camera of its own drawing into an image the
/// picture panel shows, the gun turning before it on a render layer of its own.
#[derive(Component, Debug, Clone)]
pub(super) struct VendorPicture {
    image: Handle<Image>,
    camera: Entity,
    turn: Entity,
    /// The model shown: its item and level, and its entity.
    model: Option<(u16, u8, Entity)>,
}

/// The pictures' render layers start here, one a player.
const PICTURE_LAYER: usize = 24;
/// The picture's size in pixels, 4:3 as its panel is.
const PICTURE_SIZE: (u32, u32) = (512, 384);
/// How fast the gun turns, in radians a second [the demo's].
const PICTURE_TURN: f32 = 0.6;

/// The gun a row shows: its item and the level whose model it shows.
fn row_gun(row: Row, arsenal: Option<&Arsenal>, armory: &Armory) -> Option<(u16, u8)> {
    let weapon = row.weapon()?;
    let def = armory.get(weapon)?;
    let owned = arsenal
        .and_then(|arsenal| arsenal.gun(weapon))
        .map(|gun| gun.level);
    let level = match row {
        Row::Upgrade(_) => armory.rules.bought_level,
        _ => owned.unwrap_or(0),
    };
    Some((def.item, level))
}

/// The game's picture of a row, when the app gives it: its gun's (its Mega level's for an
/// upgrade, its ammo's for rounds), or buy-all's.
fn row_picture<'a>(
    row: Row,
    armory: &Armory,
    game: &GameWords,
    art: &'a VendorScreenArt,
) -> Option<&'a Handle<Image>> {
    let gun = |weapon: WeaponId| armory.get(weapon)?.art.as_ref();
    let number = match row {
        Row::BuyAll => game.buy_all_picture,
        Row::Rounds(weapon) => gun(weapon)?.ammo_picture,
        Row::Upgrade(weapon) => gun(weapon)?.mega_picture,
        Row::Gun(weapon) | Row::Free(weapon) | Row::Owned(weapon) => gun(weapon)?.picture,
    };
    art.picture(number)
}

/// Gives each player's screen its picture, shows the row's gun in it while the menu is
/// open: the game's picture of it when the app gives one, else its model, turning.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn draw_vendor_pictures(
    mut commands: Commands,
    time: Res<Time>,
    layout: Res<VendorScreenLayout>,
    art: Res<VendorScreenArt>,
    armory: Res<Armory>,
    guns: Option<Res<RigGuns>>,
    meshes: Option<Res<Assets<Mesh>>>,
    images: Option<ResMut<Assets<Image>>>,
    heroes: Query<(&Hero, Option<&Arsenal>, Option<&Bolts>, Option<&VendorMenu>)>,
    mut pictures: Query<(Entity, &VendorScreen, Option<&mut VendorPicture>)>,
    screens: Query<&VendorScreen>,
    boxes: Query<(Entity, &ChildOf, &ComputedNode), With<VendorBox>>,
    mut nodes: Query<
        (&ChildOf, &mut Node, &mut ImageNode, &mut Visibility),
        With<VendorPictureNode>,
    >,
    mut cameras: Query<(&mut Camera, &mut Transform)>,
) {
    let (Some(guns), Some(meshes), Some(mut images)) = (guns, meshes, images) else {
        return;
    };
    for (entity, screen, picture) in &mut pictures {
        let player = screen.player;
        let Some(mut picture) = picture else {
            let (width, height) = PICTURE_SIZE;
            let image = images.add(Image::new_target_texture(
                width,
                height,
                TextureFormat::Rgba8Unorm,
                Some(TextureFormat::Rgba8UnormSrgb),
            ));
            let layer = RenderLayers::layer(PICTURE_LAYER + player);
            // Far from the level, so nothing of it comes near.
            let stand = Vec3::new(0.0, 1000.0 + 20.0 * player as f32, 0.0);
            let turn = commands
                .spawn((
                    Name::new(format!("player {player} vendor picture")),
                    DemoEntity,
                    Transform::from_translation(stand),
                    Visibility::default(),
                ))
                .id();
            let camera = commands
                .spawn((
                    DemoEntity,
                    Camera3d::default(),
                    Camera {
                        order: -10 - player as isize,
                        is_active: false,
                        clear_color: ClearColorConfig::Custom(Color::NONE),
                        ..default()
                    },
                    RenderTarget::Image(image.clone().into()),
                    Transform::from_translation(stand + Vec3::Z * 3.0).looking_at(stand, Vec3::Y),
                    layer.clone(),
                ))
                .id();
            commands.spawn((
                DemoEntity,
                DirectionalLight {
                    illuminance: 6000.0,
                    ..default()
                },
                Transform::from_xyz(1.0, 2.0, 3.0).looking_at(Vec3::ZERO, Vec3::Y),
                layer,
            ));
            commands.entity(entity).insert(VendorPicture {
                image,
                camera,
                turn,
                model: None,
            });
            continue;
        };
        // The row's gun, while the menu is open.
        let menu = heroes
            .iter()
            .find(|(hero, ..)| hero.player == player)
            .and_then(|(_, arsenal, _, menu)| Some((menu?.open.as_ref()?, arsenal)));
        let flat = menu.and_then(|(open, _)| row_picture(open.row(), &armory, &layout.game, &art));
        let wanted = menu
            .filter(|_| flat.is_none())
            .and_then(|(open, arsenal)| row_gun(open.row(), arsenal, &armory));
        if picture.model.map(|(item, level, _)| (item, level)) != wanted {
            if let Some((.., model)) = picture.model.take() {
                commands.entity(model).despawn();
            }
            if let Some((item, level)) = wanted
                && let Some((low, high)) = guns.bounds(item, level, &meshes)
            {
                let middle = (low + high) / 2.0;
                let reach = ((high - low).length() / 2.0).max(0.05);
                let place = Transform::from_translation(-middle);
                if let Some(spawned) = guns.spawn_at_rest(&mut commands, item, level, place) {
                    let layer = RenderLayers::layer(PICTURE_LAYER + player);
                    for &part in &spawned.parts {
                        commands.entity(part).insert(layer.clone());
                    }
                    commands.entity(picture.turn).add_child(spawned.root);
                    picture.model = Some((item, level, spawned.root));
                }
                // Far enough back that the whole gun fits as it turns.
                if let Ok((_, mut transform)) = cameras.get_mut(picture.camera) {
                    let stand = Vec3::new(0.0, 1000.0 + 20.0 * player as f32, 0.0);
                    let eye = stand + Vec3::new(0.0, 0.3, 2.0) * reach;
                    *transform = Transform::from_translation(eye).looking_at(stand, Vec3::Y);
                }
            }
        }
        let turning = picture.model.is_some() && menu.is_some();
        let showing = turning || flat.is_some();
        if let Ok((mut camera, _)) = cameras.get_mut(picture.camera) {
            camera.is_active = turning;
        }
        let shown_image = flat.unwrap_or(&picture.image);
        commands.entity(picture.turn).insert(
            Transform::from_xyz(0.0, 1000.0 + 20.0 * player as f32, 0.0)
                .with_rotation(Quat::from_rotation_y(time.elapsed_secs() * PICTURE_TURN)),
        );
        // The panel, in the screen's box.
        for (frame, parent, computed) in &boxes {
            if parent.parent() != entity {
                continue;
            }
            let size = open_at((parent, computed), &screens, &heroes)
                .map_or(Vec2::ZERO, |(.., size)| size);
            for (parent, mut node, mut image, mut seen) in &mut nodes {
                if parent.parent() != frame {
                    continue;
                }
                let panel = &layout.picture;
                node.left = px((panel.at.0 - panel.size.0 / 2.0) * size.x);
                node.top = px((panel.at.1 - panel.size.1 / 2.0) * size.y);
                node.width = px(panel.size.0 * size.x);
                node.height = px(panel.size.1 * size.y);
                if image.image != *shown_image {
                    image.image = shown_image.clone();
                }
                seen.set_if_neq(if showing {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
        }
    }
}

type WordItem<'a> = (
    &'a VendorWord,
    &'a ChildOf,
    &'a mut Node,
    &'a mut Text,
    &'a mut TextFont,
    &'a mut TextColor,
    &'a mut Visibility,
);

type WordArtItem<'a> = (
    &'a VendorWordArt,
    &'a ChildOf,
    &'a mut Node,
    &'a mut ImageNode,
    &'a mut Visibility,
    &'a mut PaintedWords,
);

type FixedIconItem<'a> = (
    &'a VendorFixedIcon,
    &'a ChildOf,
    &'a mut Node,
    &'a mut ImageNode,
    &'a mut Visibility,
);

/// Where a word goes: a line at a spot, or the description's box.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    Line(Spot),
    Box(TextBox),
}

/// A word's place, its words, its colour and whether it shows.
fn word_place(
    word: VendorWord,
    layout: &VendorScreenLayout,
    shown: &VendorWords,
) -> (Place, String, GsColour, bool) {
    let line = |spot: Spot, words: &str| (Place::Line(spot), words.to_owned(), layout.text, true);
    match word {
        VendorWord::Title => line(layout.title, &shown.title),
        VendorWord::Cost => match &shown.maxed {
            Some(maxed) => line(layout.maxed, maxed),
            None => line(layout.cost, &shown.cost),
        },
        VendorWord::Price => {
            let tint = if shown.can { layout.text } else { layout.grey };
            let show = shown.maxed.is_none();
            (Place::Line(layout.price), shown.price.clone(), tint, show)
        }
        VendorWord::Ammo => line(layout.ammo, &shown.ammo),
        VendorWord::Bolts => line(layout.bolts, &shown.bolts),
        VendorWord::Buy => {
            let (place, words, tint, _) = line(layout.buy, &shown.buy);
            (place, words, tint, shown.can)
        }
        VendorWord::Exit => line(layout.exit, &shown.exit),
        VendorWord::Details => (
            Place::Box(layout.details),
            shown.details.clone(),
            layout.text,
            true,
        ),
    }
}

fn shown_if(show: bool) -> Visibility {
    if show {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

/// Paints `words` in `font` into an image: its handle, its size in the font's pixels and
/// its widest line's width.
fn paint_words(
    font: &GameFont,
    words: &str,
    wrap: Option<f32>,
    look: &TextLook,
    images: &mut Assets<Image>,
) -> (Handle<Image>, Vec2, f32) {
    let lines = font.lines(words, wrap);
    let widest = lines
        .iter()
        .map(|line| font.width(line))
        .fold(0.0, f32::max);
    let (width, height, rgba) = game_text::paint_text(font, &lines, look);
    let image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba.as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, a]| {
                let alpha = linear_alpha(f32::from(a) / 255.0);
                [r, g, b, (alpha * 255.0).round() as u8]
            })
            .collect(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    (
        images.add(image),
        Vec2::new(width as f32, height as f32),
        widest,
    )
}

/// Shows each player's screen while their menu is open, sized to the largest 4:3 that
/// fits their view, with the words for the row picked: in the game's fonts when the app
/// gives them, else in the UI's.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn draw_vendor_screens(
    layout: Res<VendorScreenLayout>,
    armory: Res<Armory>,
    shop: Res<VendorShop>,
    art: Res<VendorScreenArt>,
    painted: Option<Res<VendorScreenImage>>,
    images: Option<ResMut<Assets<Image>>>,
    heroes: Query<(&Hero, Option<&Arsenal>, Option<&Bolts>, Option<&VendorMenu>)>,
    mut screens: Query<
        (
            &VendorScreen,
            &ComputedNode,
            &mut BackgroundColor,
            &mut Visibility,
            &Children,
        ),
        (Without<VendorWord>, Without<VendorWordArt>),
    >,
    mut boxes: Query<
        (&mut Node, &mut ImageNode),
        (With<VendorBox>, Without<VendorWord>, Without<VendorWordArt>),
    >,
    mut words: Query<
        WordItem,
        (
            Without<VendorScreen>,
            Without<VendorBox>,
            Without<VendorWordArt>,
        ),
    >,
    mut word_art: Query<
        WordArtItem,
        (
            Without<VendorScreen>,
            Without<VendorBox>,
            Without<VendorWord>,
            Without<VendorFixedIcon>,
        ),
    >,
    mut fixed_icons: Query<
        FixedIconItem,
        (
            Without<VendorScreen>,
            Without<VendorBox>,
            Without<VendorWord>,
            Without<VendorWordArt>,
        ),
    >,
) {
    let mut images = images;
    let game = &layout.game;
    let in_game_font = art.has_words() && images.is_some();
    for (screen, computed, mut wash, mut visibility, children) in &mut screens {
        let open = heroes
            .iter()
            .find(|(hero, ..)| hero.player == screen.player)
            .and_then(|(_, arsenal, bolts, menu)| {
                let open = menu?.open.as_ref()?;
                Some(vendor_words(
                    open,
                    arsenal?,
                    &armory,
                    &shop,
                    bolts.map_or(0, |bolts| bolts.0),
                    &art,
                    game,
                ))
            });
        let Some(shown) = open else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        wash.set_if_neq(BackgroundColor(gs_colour(layout.wash)));
        // The largest 4:3 in the view, in logical pixels.
        let view = computed.size() * computed.inverse_scale_factor();
        let width = view.x.min(view.y * 4.0 / 3.0);
        let size = Vec2::new(width, width * 0.75);
        let Some(&frame) = children.first() else {
            continue;
        };
        if let Ok((mut node, mut image)) = boxes.get_mut(frame) {
            node.width = px(size.x);
            node.height = px(size.y);
            if let Some(painted) = &painted
                && image.image != painted.0
            {
                image.image = painted.0.clone();
            }
        }
        for (word, parent, mut node, mut text, mut font, mut colour, mut seen) in &mut words {
            if parent.parent() != frame {
                continue;
            }
            if in_game_font {
                seen.set_if_neq(Visibility::Hidden);
                continue;
            }
            let (place, words, tint, show) = word_place(*word, &layout, &shown);
            let words = game_text::plain(&words);
            match place {
                Place::Box(boxed) => {
                    let font_size = layout.text_size * boxed.scale * size.y;
                    font.font_size = FontSize::Px(font_size);
                    node.left = px(boxed.at.0 * size.x);
                    node.top = px(boxed.at.1 * size.y);
                    node.width = px(boxed.size.0 * size.x);
                }
                Place::Line(spot) => {
                    let font_size = layout.text_size * spot.scale * size.y;
                    font.font_size = FontSize::Px(font_size);
                    // A wide box anchored by the end the words keep to.
                    let span = size.x * 0.6;
                    let x = spot.at.0 * size.x;
                    node.left = px(match spot.align {
                        Align::Left => x,
                        Align::Centre => x - span / 2.0,
                        Align::Right => x - span,
                    });
                    node.width = px(span);
                    node.top = px(spot.at.1 * size.y - font_size * 0.6);
                }
            }
            set_text(&mut text, &words);
            colour.set_if_neq(TextColor(gs_colour(tint)));
            seen.set_if_neq(shown_if(show));
        }
        // The game's pixels, in logical pixels.
        let pixel = size / GAME_SCREEN;
        for (word, parent, mut node, mut image, mut seen, mut painted) in &mut word_art {
            if parent.parent() != frame {
                continue;
            }
            let Some(images) = images.as_deref_mut().filter(|_| in_game_font) else {
                seen.set_if_neq(Visibility::Hidden);
                continue;
            };
            let (place, words, tint, show) = word_place(word.0, &layout, &shown);
            let (font_index, scale, wrap, window, align) = match place {
                Place::Line(spot) => {
                    let align = match spot.align {
                        Align::Left => 0.0,
                        Align::Centre => 0.5,
                        Align::Right => 1.0,
                    };
                    (game.line_font, spot.scale, None, None, align)
                }
                Place::Box(boxed) => {
                    let wrap = boxed.size.0 * GAME_SCREEN.x / boxed.scale;
                    let window = boxed.size.1 * GAME_SCREEN.y / boxed.scale;
                    (
                        game.details_font,
                        boxed.scale,
                        Some(wrap),
                        Some(window),
                        0.0,
                    )
                }
            };
            let Some(font) = art.fonts.get(font_index) else {
                seen.set_if_neq(Visibility::Hidden);
                continue;
            };
            let key = (
                words.clone(),
                font_index,
                tint,
                wrap.map(f32::to_bits),
                window.map(f32::to_bits),
                f32::to_bits(align),
            );
            if painted.key.as_ref() != Some(&key) {
                let look = TextLook {
                    colour: tint,
                    colours: game.colours,
                    line_height: game.line_height,
                    align,
                    shadow: game.shadow,
                    window,
                };
                let (handle, image_size, width) = paint_words(font, &words, wrap, &look, images);
                image.image = handle;
                *painted = PaintedWords {
                    key: Some(key),
                    size: image_size,
                    width,
                };
            }
            let scaled = pixel * scale;
            node.width = px(painted.size.x * scaled.x);
            node.height = px(painted.size.y * scaled.y);
            match place {
                Place::Line(spot) => {
                    node.left = px(spot.at.0 * size.x - align * painted.width * scaled.x);
                    node.top = px(spot.at.1 * size.y - game.line_height / 2.0 * scaled.y);
                }
                Place::Box(boxed) => {
                    node.left = px(boxed.at.0 * size.x);
                    node.top = px(boxed.at.1 * size.y);
                }
            }
            seen.set_if_neq(shown_if(show));
        }
        for (icon, parent, mut node, mut image, mut seen) in &mut fixed_icons {
            if parent.parent() != frame {
                continue;
            }
            let found = game
                .icons
                .get(icon.0)
                .and_then(|fixed| Some((fixed, art.icons.get(&fixed.id)?)));
            let Some((fixed, handle)) = found else {
                seen.set_if_neq(Visibility::Hidden);
                continue;
            };
            node.left = px((fixed.at.0 - fixed.size.0 / 2.0) * size.x);
            node.top = px((fixed.at.1 - fixed.size.1 / 2.0) * size.y);
            node.width = px(fixed.size.0 * size.x);
            node.height = px(fixed.size.1 * size.y);
            if image.image != *handle {
                image.image = handle.clone();
            }
            image.color = gs_colour(layout.text);
            seen.set_if_neq(shown_if(!(fixed.with_price && shown.maxed.is_some())));
        }
    }
}

fn set_text(text: &mut Text, words: &str) {
    if text.0 != words {
        text.0 = words.to_owned();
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
    fn linear_alpha_keeps_the_ends_and_thickens_the_middle() {
        assert_eq!(linear_alpha(0.0), 0.0);
        assert_eq!(linear_alpha(1.0), 1.0);
        // Half in sRGB leaves a fifth of the light behind it.
        assert!((linear_alpha(0.5) - (1.0 - 0.5f32.powf(2.2))).abs() < 1e-5);
        assert!(linear_alpha(0.5) > 0.75);
    }

    #[test]
    fn the_picture_shows_the_row_s_gun_at_the_level_it_would_have() {
        let armory = Armory::uya();
        let mut owned = arsenal(&armory, &["N60 Storm"]);
        let n60 = armory.find("N60 Storm").unwrap();
        let item = armory.get(n60).unwrap().item;
        owned.guns[0].level = 2;
        assert_eq!(
            row_gun(Row::Rounds(n60), Some(&owned), &armory),
            Some((item, 2))
        );
        let bought = armory.rules.bought_level;
        assert_eq!(
            row_gun(Row::Upgrade(n60), Some(&owned), &armory),
            Some((item, bought))
        );
        let whip = armory.find("Plasma Whip").unwrap();
        let whip_item = armory.get(whip).unwrap().item;
        assert_eq!(
            row_gun(Row::Gun(whip), Some(&owned), &armory),
            Some((whip_item, 0))
        );
        assert_eq!(row_gun(Row::BuyAll, Some(&owned), &armory), None);
    }

    #[test]
    fn the_bundled_layout_parses() {
        let layout = VendorScreenLayout::default();
        assert_eq!(layout.sprites.len(), 19);
        assert_eq!(layout.wash, (0, 0, 0, 0x70));
    }

    #[test]
    fn the_words_name_the_row_its_price_and_whether_he_can_buy_it() {
        let armory = Armory::uya();
        let mut owned = arsenal(&armory, &["N60 Storm"]);
        owned.guns[0].ammo = 140;
        let n60 = armory.find("N60 Storm").unwrap();
        let mut menu = OpenMenu {
            kind: Default::default(),
            rows: vec![Row::Rounds(n60), Row::BuyAll],
            selected: 0,
            stage: Stage::List,
            said: None,
        };
        let (art, game) = (
            VendorScreenArt::default(),
            VendorScreenLayout::default().game,
        );
        let shop = VendorShop::default();
        let words =
            |menu: &OpenMenu, bolts| vendor_words(menu, &owned, &armory, &shop, bolts, &art, &game);
        let shown = words(&menu, 12_345);
        assert_eq!(shown.title, "N60 Storm");
        assert_eq!(shown.details, "Ammo, 2 bolts a round");
        assert_eq!(
            (shown.price.as_str(), shown.can, shown.ammo.as_str()),
            ("2", true, "140/150")
        );
        assert_eq!(
            (shown.bolts.as_str(), shown.exit.as_str(), shown.maxed),
            ("12,345", "Quick select: EXIT", None)
        );
        menu.stage = Stage::Count(10);
        menu.said = Some((Said::Refused, 3));
        let shown = words(&menu, 1);
        assert!(
            shown.details.contains("Buy < 10 > for 20?"),
            "{}",
            shown.details
        );
        assert!(
            shown.details.ends_with("You can't buy that"),
            "{}",
            shown.details
        );
        assert_eq!(shown.exit, "Quick select: BACK");
        // One bolt buys no round.
        assert!(!shown.can);
        menu.selected = 1;
        assert_eq!(words(&menu, 1).title, "All Ammo");
    }

    /// With the game's texts, the screen says what UYA's does: the row's weapon row's
    /// name and description, "%s-%s" with "Ammo" for rounds, and "maxed" for a full gun.
    #[test]
    fn with_the_games_texts_the_words_are_the_games() {
        let armory = Armory::uya();
        let mut owned = arsenal(&armory, &["N60 Storm"]);
        let n60 = armory.find("N60 Storm").unwrap();
        owned.guns[0].ammo = 150;
        let whip = armory.find("Plasma Whip").unwrap();
        let game = VendorScreenLayout::default().game;
        let art = VendorScreenArt {
            texts: BTreeMap::from([
                (0xB8, "N60 Storm".to_owned()),
                (0xAC8, "An excellent all-purpose weapon".to_owned()),
                (0xAA2, "Plasma Whip".to_owned()),
                (0xAC9, "A devastating melee weapon".to_owned()),
                (0x178, "Ammo".to_owned()),
                (0x8CD, "You're maxed out!".to_owned()),
                (0x8CC, "\u{10} BUY".to_owned()),
            ]),
            fonts: vec![GameFont::default(); 2],
            ..default()
        };
        let menu = |row| OpenMenu {
            kind: Default::default(),
            rows: vec![row],
            selected: 0,
            stage: Stage::List,
            said: None,
        };
        let shop = VendorShop::default();
        let words = |row| vendor_words(&menu(row), &owned, &armory, &shop, 0, &art, &game);
        let rounds = words(Row::Rounds(n60));
        assert_eq!(rounds.title, "N60 Storm-Ammo");
        assert_eq!(rounds.details, "An excellent all-purpose weapon");
        assert_eq!(rounds.maxed.as_deref(), Some("You're maxed out!"));
        assert_eq!(rounds.buy, "\u{10} BUY");
        let gun = words(Row::Gun(whip));
        assert_eq!(
            (gun.title.as_str(), gun.details.as_str(), gun.maxed),
            ("Plasma Whip", "A devastating melee weapon", None)
        );
        // Every UYA gun has the game's numbers.
        assert!(armory.weapons.iter().all(|def| def.art.is_some()));
    }

    #[test]
    fn rows_show_the_games_pictures_and_icons() {
        let armory = Armory::uya();
        let game = VendorScreenLayout::default().game;
        let n60 = armory.find("N60 Storm").unwrap();
        let mut pictures = vec![None; 70];
        for number in [8, 29, 56, 40] {
            pictures[number] = Some(Handle::default());
        }
        let art = VendorScreenArt {
            pictures,
            ..default()
        };
        // The N60's picture 29, its Mega's 56 and its ammo's 8; buy-all's 40.
        for row in [
            Row::Gun(n60),
            Row::Upgrade(n60),
            Row::Rounds(n60),
            Row::BuyAll,
        ] {
            assert!(row_picture(row, &armory, &game, &art).is_some(), "{row:?}");
        }
        let empty = VendorScreenArt::default();
        assert!(row_picture(Row::Gun(n60), &armory, &game, &empty).is_none());
        assert_eq!(row_icon_id(Row::Gun(n60), &armory, &game), Some(0xEAAC));
        assert_eq!(row_icon_id(Row::BuyAll, &armory, &game), Some(0xED41));
    }

    fn layout() -> VendorScreenLayout {
        VendorScreenLayout {
            panels: vec![Panel {
                at: (0.25, 0.5),
                size: (0.5, 1.0),
                colour: (255, 0, 0, 0x40),
            }],
            sprites: vec![Sprite {
                part: 7,
                at: (0.75, 0.5),
                scale: (-1.0, 1.0),
                colour: (0, 0, 255, 0x80),
            }],
            ..VendorScreenLayout::default()
        }
    }

    fn pixel(image: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * width + x) * 4) as usize;
        image[at..at + 4].try_into().unwrap()
    }

    #[test]
    fn panels_and_parts_paint_where_the_layout_puts_them() {
        // A triangle of the game's pixels right of and above its middle: mirrored, it lies
        // to the left of 0.75 and above the middle.
        let mesh = ScreenMesh {
            triangles: vec![[[0.0, 0.0], [128.0, 0.0], [0.0, 104.0]]],
        };
        let parts = VendorScreenParts(BTreeMap::from([(7, mesh)]));
        let image = paint(&layout(), &parts, 64, 48);
        // The panel at half alpha over the left half.
        assert_eq!(pixel(&image, 64, 10, 24), [255, 0, 0, 128]);
        assert_eq!(pixel(&image, 64, 40, 24)[3], 0);
        // The triangle: 128 of 512 pixels is a quarter of the screen, 16 here, leftwards;
        // 104 of 416 a quarter, 12 up.
        assert_eq!(pixel(&image, 64, 46, 22), [0, 0, 255, 255]);
        assert_eq!(pixel(&image, 64, 50, 22)[3], 0);
        assert_eq!(pixel(&image, 64, 46, 26)[3], 0);
    }

    #[test]
    fn without_parts_the_demo_draws_its_outlines() {
        let mut layout = layout();
        layout.panels.clear();
        layout.placeholder = vec![Outline {
            at: (0.5, 0.5),
            size: (0.5, 0.5),
            width: 0.1,
            colour: (0, 255, 0, 0x80),
        }];
        let image = paint(&layout, &VendorScreenParts::default(), 40, 40);
        // The box runs 10 to 30, its edges 4 wide.
        assert_eq!(pixel(&image, 40, 11, 20), [0, 255, 0, 255]);
        assert_eq!(pixel(&image, 40, 20, 11), [0, 255, 0, 255]);
        assert_eq!(pixel(&image, 40, 20, 20)[3], 0);
        assert_eq!(pixel(&image, 40, 5, 5)[3], 0);
    }
}
