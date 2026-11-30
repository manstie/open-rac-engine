//! UYA's two fonts, bold and demi, from the boot program's data (PLAN.md P3.19;
//! `docs/research/weapons.md`, "The vendor's words, font, pictures and icons").
//!
//! Read in UYA NTSC-U's code: `text_draw` (0x40DBE0) draws a text glyph by glyph from the
//! font `font_select` (0x40D548) picks, and 0x40D310 sends its textures and palettes to
//! the GS as they are stored. R&C3 PAL keeps both fonts at the same addresses. Each font
//! has a kerning table, but no glyph of either points into it, so it isn't read.

use crate::elf::Program;
use crate::texture::csm1_palette;
use crate::{FormatError, Image};

/// The bold font's and the demi font's header and glyphs in UYA NTSC-U's and R&C3 PAL's
/// boot programs (from the tables at 0x1D55D0 and 0x1D55D8 the game fills).
pub const UYA_FONTS: [(u32, u32); 2] = [(0x14_4440, 0x14_3E44), (0x14_A840, 0x14_A244)];
/// Glyphs in a font: ASCII, then the two-byte codes 0x80 1 to 0x80 0x3E.
pub const GLYPHS: u32 = 190;
/// The GS's pixel formats of the fonts' textures and palettes.
const PSMT8: u8 = 0x13;
const PSMT4: u8 = 0x14;

/// A font: its pages, each a texture drawn with a palette, and its glyphs by code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Font {
    pub pages: Vec<Page>,
    pub glyphs: Vec<Glyph>,
}

/// A texture with its palette, as RGBA8 rows from the top with alpha doubled (the GS's
/// 0x80 opaque). The letters' are grey with the shape in the alpha, for the text's colour
/// to tint; the buttons' have their own colours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Where a glyph is on its page and how it's placed, in the font's pixels (a quarter of
/// one for the offsets).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Glyph {
    pub page: u8,
    pub u: u16,
    pub v: u16,
    pub width: u8,
    pub height: u8,
    /// Down from the line's top, in quarter pixels.
    pub y_offset: i8,
    /// Taken off the pen before it's drawn (but for a text's first), in quarter pixels.
    pub bearing: u8,
    /// Added to the pen after it beyond its width, in quarter pixels.
    pub spacing: u8,
}

impl Glyph {
    /// A glyph's two words: word 0 the page (bits 0–3), its kerning list (4–15), u (16–24)
    /// and the bearing (25–31); word 1 v (0–8), the y offset (9–16, signed), the height
    /// (17–22), the width (23–28) and the spacing (29–31). The game rounds the bearing and
    /// the spacing to whole pixels.
    pub fn from_words(word0: u32, word1: u32) -> Self {
        let whole = |quarters: u32| ((quarters + 2) & !3) as u8;
        Self {
            page: (word0 & 0xF) as u8,
            u: ((word0 >> 16) & 0x1FF) as u16,
            v: (word1 & 0x1FF) as u16,
            width: ((word1 >> 23) & 0x3F) as u8,
            height: ((word1 >> 17) & 0x3F) as u8,
            y_offset: ((word1 >> 9) & 0xFF) as u8 as i8,
            bearing: whole(word0 >> 25),
            spacing: whole(word1 >> 29),
        }
    }
}

impl Font {
    /// The font whose header is at `header` and glyphs at `glyphs` in `image`. The
    /// header: palette and texture counts (+0, +1), sixteen pages of (texture, palette)
    /// bytes from +0x10 (0xFF none), the palettes' and textures' formats (+0x30, +0x40),
    /// the textures' log₂ width and height (16 bits each from +0x50), and the palettes'
    /// and textures' offsets from the header (+0x90, +0xD0).
    pub fn read(image: &Image, header: u32, glyphs: u32) -> Result<Self, FormatError> {
        let invalid = |detail: String| FormatError::Invalid {
            what: "font",
            address: header,
            detail,
        };
        let (palettes, textures) = (image.u8(header)?, image.u8(header + 1)?);
        if palettes > 16 || textures > 16 {
            return Err(invalid(format!("{palettes} palettes, {textures} textures")));
        }
        let mut pages = Vec::new();
        for page in 0..16 {
            let (texture, palette) = (
                image.u8(header + 0x10 + 2 * page)?,
                image.u8(header + 0x11 + 2 * page)?,
            );
            if texture == 0xFF {
                break;
            }
            if texture >= textures || palette >= palettes {
                return Err(invalid(format!("page {page}: {texture}, {palette}")));
            }
            let (texture, palette) = (u32::from(texture), u32::from(palette));
            let format = image.u8(header + 0x40 + texture)?;
            let (log_width, log_height) = (
                image.u16(header + 0x50 + 4 * texture)?,
                image.u16(header + 0x52 + 4 * texture)?,
            );
            if log_width > 10 || log_height > 10 {
                return Err(invalid(format!("log size {log_width} by {log_height}")));
            }
            let (width, height) = (1u32 << log_width, 1u32 << log_height);
            let pixels_at = header.wrapping_add(image.u32(header + 0xD0 + 4 * texture)?);
            let palette_at = header.wrapping_add(image.u32(header + 0x90 + 4 * palette)?);
            let colours: Vec<[u8; 4]> = match image.u8(header + 0x30 + palette)? {
                PSMT8 => csm1_palette(image.bytes(palette_at, 0x400)?),
                PSMT4 => image.bytes(palette_at, 0x40)?.as_chunks::<4>().0.to_vec(),
                other => return Err(invalid(format!("palette format {other:#x}"))),
            };
            let count = (width * height) as usize;
            // A 4-bit texture is sent whole but stored only as far as its glyphs reach, so
            // what lies past the program's data is left clear.
            let indices: Vec<usize> = match format {
                PSMT8 => stored(image, pixels_at, count)
                    .into_iter()
                    .map(usize::from)
                    .collect(),
                PSMT4 => stored(image, pixels_at, count / 2)
                    .into_iter()
                    .flat_map(|byte| [usize::from(byte & 0xF), usize::from(byte >> 4)])
                    .collect(),
                other => return Err(invalid(format!("texture format {other:#x}"))),
            };
            let mut rgba = Vec::with_capacity(count * 4);
            for index in indices.into_iter().chain(std::iter::repeat(0)).take(count) {
                let [r, g, b, a] = colours.get(index).copied().unwrap_or_default();
                rgba.extend([r, g, b, (u16::from(a) * 2).min(255) as u8]);
            }
            pages.push(Page {
                width,
                height,
                rgba,
            });
        }
        let glyphs = (0..GLYPHS)
            .map(|code| {
                let at = glyphs + code * 8;
                let glyph = Glyph::from_words(image.u32(at)?, image.u32(at + 4)?);
                if glyph.width > 0 && usize::from(glyph.page) >= pages.len() {
                    return Err(invalid(format!("glyph {code:#x} on page {}", glyph.page)));
                }
                Ok(glyph)
            })
            .collect::<Result<_, FormatError>>()?;
        Ok(Self { pages, glyphs })
    }

    /// The bold font and the demi font from UYA NTSC-U's or R&C3 PAL's unpacked boot
    /// program.
    pub fn read_uya(program: &Program) -> Result<[Self; 2], FormatError> {
        let read = |(header, glyphs): (u32, u32)| {
            let section = program
                .sections
                .iter()
                .find(|section| {
                    let end = section.address as usize + section.data.len();
                    (section.address..).contains(&header) && (header as usize) < end
                })
                .ok_or(FormatError::OutOfBounds {
                    address: header,
                    len: 1,
                })?;
            Self::read(&Image::new(&section.data, section.address), header, glyphs)
        };
        Ok([read(UYA_FONTS[0])?, read(UYA_FONTS[1])?])
    }
}

/// Up to `len` bytes at `at`, as many as `image` holds.
fn stored(image: &Image, at: u32, len: usize) -> Vec<u8> {
    (0..len)
        .map_while(|offset| image.u8(at.checked_add(offset as u32)?).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyph_words_unpack() {
        // Page 0, u 124, bearing 4; v 46, y offset 12, height 11, width 15, spacing 3: the
        // bold font's A.
        let word0 = 124 << 16 | 4 << 25;
        let word1 = 46 | 12 << 9 | 11 << 17 | 15 << 23 | 3 << 29;
        let glyph = Glyph::from_words(word0, word1);
        assert_eq!(
            glyph,
            Glyph {
                page: 0,
                u: 124,
                v: 46,
                width: 15,
                height: 11,
                y_offset: 12,
                bearing: 4,
                spacing: 4,
            }
        );
        assert_eq!(Glyph::from_words(0, 0xF0 << 9).y_offset, -16);
    }

    /// A font of one 4-bit 2 × 2 page with a 16-colour palette, and glyphs after it.
    fn font_bytes() -> Vec<u8> {
        let mut bytes = vec![0u8; 0x200 + GLYPHS as usize * 8];
        bytes[0] = 1;
        bytes[1] = 1;
        bytes[0x10..0x12].copy_from_slice(&[0, 0]);
        bytes[0x12] = 0xFF;
        bytes[0x30] = PSMT4;
        bytes[0x40] = PSMT4;
        bytes[0x50..0x54].copy_from_slice(&[1, 0, 1, 0]);
        bytes[0x90..0x94].copy_from_slice(&0x100u32.to_le_bytes());
        bytes[0xD0..0xD4].copy_from_slice(&0x140u32.to_le_bytes());
        // Colour 1 grey and opaque, 2 half.
        bytes[0x104..0x108].copy_from_slice(&[0x80, 0x80, 0x80, 0x80]);
        bytes[0x108..0x10C].copy_from_slice(&[0x80, 0x80, 0x80, 0x40]);
        // Pixels 1, 2 / 0, 1, low nibble first.
        bytes[0x140] = 0x21;
        bytes[0x141] = 0x10;
        // Glyph 'A': page 0, 2 wide.
        let at = 0x200 + 0x41 * 8;
        bytes[at + 4..at + 8].copy_from_slice(&(2u32 << 23 | 2 << 17).to_le_bytes());
        bytes
    }

    #[test]
    fn a_font_reads_its_pages_and_glyphs() {
        let bytes = font_bytes();
        let font = Font::read(&Image::new(&bytes, 0x1000), 0x1000, 0x1200).unwrap();
        assert_eq!(font.pages.len(), 1);
        let page = &font.pages[0];
        assert_eq!((page.width, page.height), (2, 2));
        let alphas: Vec<u8> = page.rgba.chunks(4).map(|pixel| pixel[3]).collect();
        assert_eq!(alphas, [255, 128, 0, 255]);
        assert_eq!(font.glyphs.len(), GLYPHS as usize);
        assert_eq!((font.glyphs[0x41].width, font.glyphs[0x41].height), (2, 2));
    }

    #[test]
    fn bad_fonts_are_errors() {
        let mut bytes = font_bytes();
        bytes[0x11] = 3;
        assert!(Font::read(&Image::new(&bytes, 0), 0, 0x200).is_err());
        let mut bytes = font_bytes();
        bytes[0x30] = 0;
        assert!(Font::read(&Image::new(&bytes, 0), 0, 0x200).is_err());
        let mut bytes = font_bytes();
        let at = 0x200 + 0x41 * 8;
        bytes[at] = 1;
        assert!(Font::read(&Image::new(&bytes, 0), 0, 0x200).is_err());
    }
}

/// Reads the real disc: `OPENRAC_SOURCE_DIR` names the folder of the user's disc images.
#[cfg(test)]
mod disc_tests {
    use super::*;

    /// Both releases' fonts, as the game had them in a Veldin savestate: the bold font's
    /// A wider than the demi font's.
    #[test]
    #[ignore = "needs game discs"]
    fn the_fonts_read() {
        for release in [rac_iso::Release::UyaNtsc, rac_iso::Release::Rac3Pal] {
            let mut disc = crate::level::disc_tests::disc(release).0;
            let boot = rac_iso::SystemCnf::read(&mut disc).unwrap().boot;
            let entry = disc.find(&boot).unwrap().unwrap();
            let program = crate::elf::unpack(&disc.read_file(&entry).unwrap()).unwrap();
            let [bold, demi] = Font::read_uya(&program).unwrap();
            assert_eq!(bold.pages.len(), 12, "{release:?}");
            assert_eq!(bold.glyphs[0x41].width, 15);
            assert_eq!(demi.glyphs[0x41].width, 11);
            assert_eq!((demi.pages[0].width, demi.pages[0].height), (256, 128));
        }
    }
}
