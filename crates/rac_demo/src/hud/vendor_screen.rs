//! The vendor's screen while a player's menu is open, laid out as UYA's (PLAN.md P3.19;
//! `docs/research/weapons.md`, "The vendor's screen"): a wash over the view, and on a 4:3
//! screen in the middle the game's frame, panels and words where its widget table puts
//! them ([`VendorScreenLayout`], `assets/vendor_screen.ron`).
//!
//! The frame is UYA's own meshes, numbered parts of its "BE_HW3D" resource, which an app
//! with the disc gives as [`VendorScreenParts`]; without them the demo draws its own
//! outlines. The frame and panels never change, so they're painted once into an image
//! ([`paint`]) whenever the parts or layout change, and only the words follow the menu.
//! The words are the demo's, in UYA's places. The row's gun turns in the picture panel, as
//! UYA shows its model there, drawn by a camera of the screen's own into an image
//! ([`draw_vendor_pictures`]); the rows' icons run along the strip with the one picked
//! framed in the middle, and its icon stands by the price ([`draw_vendor_icons`]), in the
//! HUD's placeholder icons, as UYA's images aren't read.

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
    pub price: String,
    /// His bolts buy it: the price in the words' colour and BUY shown, or grey and not.
    pub can: bool,
    /// A rounds row's ammo, now and most.
    pub ammo: String,
    pub bolts: String,
    pub exit: &'static str,
}

/// The words for `menu`, for a hero with `arsenal` and `bolts`.
pub fn vendor_words(
    menu: &OpenMenu,
    arsenal: &Arsenal,
    armory: &Armory,
    shop: &VendorShop,
    bolts: u32,
) -> VendorWords {
    let row = menu.row();
    let name = |weapon: WeaponId, level: u8| {
        armory
            .get(weapon)
            .map_or(String::new(), |def| def.name_at(level).to_owned())
    };
    let price = vendor::price(row, arsenal, armory, shop);
    let bought = armory.rules.bought_level;
    let (title, what, ammo) = match row {
        Row::Rounds(weapon) => {
            let gun = arsenal.gun(weapon);
            let level = gun.map_or(0, |gun| gun.level);
            let most = armory.get(weapon).map_or(0, |def| def.level(level).ammo);
            let now = gun.map_or(0, |gun| gun.ammo);
            (
                name(weapon, level),
                format!("Ammo, {} bolts a round", grouped(price)),
                format!("{now}/{most}"),
            )
        }
        Row::BuyAll => (
            "All Ammo".to_owned(),
            "Fills every gun he has".to_owned(),
            String::new(),
        ),
        Row::Gun(weapon) => (name(weapon, 0), "A new gun".to_owned(), String::new()),
        Row::Free(weapon) => (
            name(weapon, 0),
            "Free, for your Going Commando save".to_owned(),
            String::new(),
        ),
        Row::Owned(weapon) => (name(weapon, 0), "You have it".to_owned(), String::new()),
        Row::Upgrade(weapon) => (
            name(weapon, bought),
            format!(
                "An upgrade to {}",
                armory.get(weapon).map_or("", |def| tier(def, bought))
            ),
            String::new(),
        ),
    };
    let ask = match menu.stage {
        Stage::List => String::new(),
        Stage::Count(count) => format!("\n\nBuy < {count} > for {}?", grouped(price * count)),
        Stage::Confirm => format!("\n\nBuy the {title}?"),
    };
    let said = match menu.said {
        Some((said, ticks)) if ticks < SAID_TICKS => match said {
            Said::Bought => "\n\nBought",
            Said::Refused => "\n\nYou can't buy that",
            Said::Short => "\n\nNot enough bolts",
            Said::Back => "",
        },
        _ => "",
    };
    VendorWords {
        title,
        details: format!("{what}{ask}{said}"),
        price: grouped(price),
        can: vendor::can_buy(row, arsenal, armory, shop, bolts),
        ammo,
        bolts: grouped(bolts),
        exit: match menu.stage {
            Stage::List => "Quick select: EXIT",
            Stage::Count(_) | Stage::Confirm => "Quick select: BACK",
        },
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

/// Places and paints the rows' icons and the strip's frame.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn draw_vendor_icons(
    hud: Res<HudLayout>,
    layout: Res<VendorScreenLayout>,
    armory: Res<Armory>,
    heroes: Query<(&Hero, Option<&Arsenal>, Option<&Bolts>, Option<&VendorMenu>)>,
    screens: Query<&VendorScreen>,
    boxes: Query<(Entity, &ChildOf, &ComputedNode), With<VendorBox>>,
    mut icons: Query<
        (&VendorIcon, &ChildOf, &mut Node, &mut Visibility, &Children),
        (Without<VendorIconShape>, Without<VendorIconFrame>),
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
            for &child in children {
                if let Ok((mut node, mut background, mut border, mut transform)) =
                    shapes.get_mut(child)
                {
                    look.paint(
                        side,
                        alpha,
                        &mut node,
                        &mut background,
                        &mut border,
                        &mut transform,
                    );
                }
                if let Ok((mut text, mut font, mut colour)) = marks.get_mut(child) {
                    set_text(&mut text, &look.mark);
                    font.font_size = FontSize::Px(side * 0.3);
                    colour.set_if_neq(TextColor(look.mark_colour().with_alpha(alpha)));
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

/// Gives each player's screen its picture, shows the row's gun in it while the menu is
/// open, and turns it.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn draw_vendor_pictures(
    mut commands: Commands,
    time: Res<Time>,
    layout: Res<VendorScreenLayout>,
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
        let wanted = menu.and_then(|(open, arsenal)| row_gun(open.row(), arsenal, &armory));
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
        let showing = picture.model.is_some() && menu.is_some();
        if let Ok((mut camera, _)) = cameras.get_mut(picture.camera) {
            camera.is_active = showing;
        }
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
                if image.image != picture.image {
                    image.image = picture.image.clone();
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

/// Shows each player's screen while their menu is open, sized to the largest 4:3 that
/// fits their view, with the words for the row picked.
#[allow(clippy::type_complexity)]
pub(super) fn draw_vendor_screens(
    layout: Res<VendorScreenLayout>,
    armory: Res<Armory>,
    shop: Res<VendorShop>,
    painted: Option<Res<VendorScreenImage>>,
    heroes: Query<(&Hero, Option<&Arsenal>, Option<&Bolts>, Option<&VendorMenu>)>,
    mut screens: Query<
        (
            &VendorScreen,
            &ComputedNode,
            &mut BackgroundColor,
            &mut Visibility,
            &Children,
        ),
        Without<VendorWord>,
    >,
    mut boxes: Query<(&mut Node, &mut ImageNode), (With<VendorBox>, Without<VendorWord>)>,
    mut words: Query<WordItem, (Without<VendorScreen>, Without<VendorBox>)>,
) {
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
            let (spot, words, tint, show) = match word {
                VendorWord::Title => (layout.title, shown.title.as_str(), layout.text, true),
                VendorWord::Cost => (layout.cost, "Cost:", layout.text, true),
                VendorWord::Price => {
                    let tint = if shown.can { layout.text } else { layout.grey };
                    (layout.price, shown.price.as_str(), tint, true)
                }
                VendorWord::Ammo => (layout.ammo, shown.ammo.as_str(), layout.text, true),
                VendorWord::Bolts => (layout.bolts, shown.bolts.as_str(), layout.text, true),
                VendorWord::Buy => (layout.buy, "Jump: BUY", layout.text, shown.can),
                VendorWord::Exit => (layout.exit, shown.exit, layout.text, true),
                VendorWord::Details => {
                    let boxed = layout.details;
                    let font_size = layout.text_size * boxed.scale * size.y;
                    font.font_size = FontSize::Px(font_size);
                    node.left = px(boxed.at.0 * size.x);
                    node.top = px(boxed.at.1 * size.y);
                    node.width = px(boxed.size.0 * size.x);
                    set_text(&mut text, &shown.details);
                    colour.set_if_neq(TextColor(gs_colour(layout.text)));
                    seen.set_if_neq(Visibility::Inherited);
                    continue;
                }
            };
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
            set_text(&mut text, words);
            colour.set_if_neq(TextColor(gs_colour(tint)));
            seen.set_if_neq(if show {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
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
        let words = vendor_words(&menu, &owned, &armory, &VendorShop::default(), 12_345);
        assert_eq!(words.title, "N60 Storm");
        assert_eq!(words.details, "Ammo, 2 bolts a round");
        assert_eq!(
            (words.price.as_str(), words.can, words.ammo.as_str()),
            ("2", true, "140/150")
        );
        assert_eq!(
            (words.bolts.as_str(), words.exit),
            ("12,345", "Quick select: EXIT")
        );
        menu.stage = Stage::Count(10);
        menu.said = Some((Said::Refused, 3));
        let words = vendor_words(&menu, &owned, &armory, &VendorShop::default(), 1);
        assert!(
            words.details.contains("Buy < 10 > for 20?"),
            "{}",
            words.details
        );
        assert!(
            words.details.ends_with("You can't buy that"),
            "{}",
            words.details
        );
        assert_eq!(words.exit, "Quick select: BACK");
        // One bolt buys no round.
        assert!(!words.can);
        menu.selected = 1;
        assert_eq!(
            vendor_words(&menu, &owned, &armory, &VendorShop::default(), 1).title,
            "All Ammo"
        );
    }

    /// A layout of one panel and one sprite on a black-free screen.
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
