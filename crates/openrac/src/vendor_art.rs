//! The vendor's screen's art from the user's disc (PLAN.md P3.19; `weapons.md`, "The
//! vendor's words, font, pictures and icons"): UYA's texts and fonts, the vendor's
//! pictures and Veldin's HUD icons, made the HUD's [`VendorScreenArt`].

use std::collections::BTreeMap;

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use rac_demo::hud::{FontPage, GameFont, GameGlyph, VendorScreenArt};
use rac_formats::{font::Font, hud, texture::Texture};

use crate::discs::DiscImage;

/// The level whose HUD icons the screen shows: Veldin, which has a vendor.
const ICON_LEVEL: usize = 1;

/// The art as read, for [`register_vendor_art`] to make images of.
#[derive(Resource, Default)]
pub struct DiscVendorArt {
    texts: BTreeMap<u32, String>,
    fonts: Vec<GameFont>,
    pictures: Vec<Option<Texture>>,
    icons: BTreeMap<u16, Texture>,
}

/// Reads the art from a UYA NTSC-U or R&C3 PAL disc: English texts, both fonts, the
/// pictures and Veldin's icons. A part that can't be read is left out and said why.
pub fn read(disc: &mut DiscImage) -> (DiscVendorArt, Vec<String>) {
    let mut art = DiscVendorArt::default();
    let mut problems = Vec::new();
    match hud::Texts::read_uya(disc, 0) {
        Ok(texts) => {
            art.texts = texts
                .0
                .iter()
                .map(|(&number, text)| (number, hud::decode(text)))
                .collect();
        }
        Err(error) => problems.push(format!("the texts: {error}")),
    }
    match disc
        .boot_program()
        .and_then(|program| Font::read_uya(&program).map_err(|error| error.to_string()))
    {
        Ok(fonts) => art.fonts = fonts.iter().map(game_font).collect(),
        Err(error) => problems.push(format!("the fonts: {error}")),
    }
    match hud::read_vendor_images_uya(disc) {
        Ok(pictures) => art.pictures = pictures,
        Err(error) => problems.push(format!("the vendor's pictures: {error}")),
    }
    match hud::Sprites::read_uya(disc, ICON_LEVEL) {
        Ok(sprites) => {
            art.icons = sprites
                .ids
                .keys()
                .filter_map(|&id| Some((id, sprites.image(id).ok()??)))
                .collect();
        }
        Err(error) => problems.push(format!("the HUD's icons: {error}")),
    }
    (art, problems)
}

/// A font as the HUD's kit has it.
fn game_font(font: &Font) -> GameFont {
    GameFont {
        pages: font
            .pages
            .iter()
            .map(|page| FontPage {
                width: page.width,
                height: page.height,
                rgba: page.rgba.clone(),
            })
            .collect(),
        glyphs: font
            .glyphs
            .iter()
            .map(|glyph| GameGlyph {
                page: glyph.page,
                u: glyph.u,
                v: glyph.v,
                width: glyph.width,
                height: glyph.height,
                y_offset: glyph.y_offset,
                bearing: glyph.bearing,
                spacing: glyph.spacing,
            })
            .collect(),
    }
}

/// An image of `rgba`, `width` × `height`.
fn image(width: u32, height: u32, rgba: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// An icon's colours doubled, so its 0x80 grey is white for the screen's colour to tint as
/// the GS's 0x80 does.
fn brightened(texture: &Texture) -> Vec<u8> {
    texture
        .rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, a]| {
            let double = |channel: u8| channel.saturating_mul(2);
            [double(r), double(g), double(b), a]
        })
        .collect()
}

/// Makes images of the art and gives the HUD its [`VendorScreenArt`].
pub fn register_vendor_art(
    mut commands: Commands,
    read: Option<Res<DiscVendorArt>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(read) = read else {
        return;
    };
    if read.texts.is_empty() && read.pictures.is_empty() && read.icons.is_empty() {
        return;
    }
    let pictures = read
        .pictures
        .iter()
        .map(|picture| {
            picture
                .as_ref()
                .map(|picture| images.add(image(picture.width, picture.height, picture.rgba())))
        })
        .collect();
    let icons = read
        .icons
        .iter()
        .map(|(&id, icon)| {
            (
                id,
                images.add(image(icon.width, icon.height, brightened(icon))),
            )
        })
        .collect();
    commands.insert_resource(VendorScreenArt {
        texts: read.texts.clone(),
        fonts: read.fonts.clone(),
        pictures,
        icons,
    });
    commands.remove_resource::<DiscVendorArt>();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_brightened_for_tinting() {
        let texture = Texture {
            width: 1,
            height: 1,
            pixels: vec![0],
            palette: vec![[0x80, 0x40, 0xC0, 0x40]; 256],
        };
        assert_eq!(brightened(&texture), [0xFF, 0x80, 0xFF, 0x80]);
    }
}
