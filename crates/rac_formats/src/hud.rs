//! UYA's HUD art: the game's texts and the vendor's pictures from the HUD WAD, and a
//! level's HUD sprites, the icons (PLAN.md P3.19; `docs/research/weapons.md`, "The
//! vendor's words, font, pictures and icons").
//!
//! Read in UYA NTSC-U's data and code (the vendor's screen, 0x4BEED8, and its widgets).
//! The HUD WAD is the eighth global WAD, whose header lists sector ranges from its first
//! sector (Wrench's `UyaHudWadHeader` names them); the texts are eight of them, one a
//! language, and the vendor's pictures seventy more. A level's sprites come with its
//! data: a header and two banks of palettes and 8-bit textures.

use std::collections::BTreeMap;

use crate::level::{DataHeader, LevelHeader, SECTOR, SectorRange, Toc};
use crate::texture::{Texture, csm1_palette};
use crate::{DiscReader, FormatError, Image, wad};

/// The global WAD that is the HUD's, the eighth.
const UYA_HUD_GLOBAL: usize = 7;
/// Where the HUD WAD's header lists the texts, one range a language.
const UYA_TEXTS: u32 = 0x1838;
/// The languages the texts come in.
pub const LANGUAGES: usize = 8;
/// Where it lists the vendor's pictures, and how many.
const UYA_VENDOR_IMAGES: u32 = 0x20E8;
pub const VENDOR_IMAGES: usize = 70;
/// Bytes of a text's entry.
const TEXT_ENTRY: u32 = 0x10;

/// The game's texts by number, each as its bytes (`decode` makes them a string).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Texts(pub BTreeMap<u32, Vec<u8>>);

impl Texts {
    /// A table as the HUD WAD stores it: 16-byte entries (the text's offset from the
    /// table's start, its number, then -1 and 0xFFFF), then the texts, each ending with a
    /// NUL. The entries end where the first text starts.
    pub fn parse(bytes: &[u8]) -> Result<Self, FormatError> {
        let image = Image::new(bytes, 0);
        let mut count = image.u32(0)? / TEXT_ENTRY;
        let mut texts = BTreeMap::new();
        let mut entry = 0;
        while entry < count {
            let at = entry * TEXT_ENTRY;
            let (offset, number) = (image.u32(at)?, image.u32(at + 4)?);
            count = count.min(offset / TEXT_ENTRY);
            let text = bytes
                .get(offset as usize..)
                .ok_or(FormatError::OutOfBounds {
                    address: offset,
                    len: 1,
                })?;
            let end = text
                .iter()
                .position(|&byte| byte == 0)
                .unwrap_or(text.len());
            texts.insert(number, text[..end].to_vec());
            entry += 1;
        }
        Ok(Self(texts))
    }

    pub fn get(&self, number: u32) -> Option<&[u8]> {
        self.0.get(&number).map(Vec::as_slice)
    }

    /// Reads the texts in `language` (0 is English) from a UYA NTSC-U or R&C3 PAL disc.
    pub fn read_uya(disc: &mut impl DiscReader, language: usize) -> Result<Self, FormatError> {
        if language >= LANGUAGES {
            return Err(FormatError::Invalid {
                what: "text language",
                address: 0,
                detail: format!("language {language} of {LANGUAGES}"),
            });
        }
        let hud = HudWad::read_uya(disc)?;
        Self::parse(&hud.read(disc, UYA_TEXTS + 8 * language as u32)?)
    }
}

/// A text's bytes as a string: the game's codes below 0x80 as the characters they are
/// (0x01 a line break, 0x08–0x0F colours, 0x10–0x19 the pad's buttons, the rest ASCII), and
/// the two-byte 0x80 b, glyph 0x7F + b of the font, as U+E000 + b.
pub fn decode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len());
    let mut bytes = bytes.iter();
    while let Some(&byte) = bytes.next() {
        if byte < 0x80 {
            text.push(char::from(byte));
        } else if let Some(&next) = bytes.next() {
            text.push(char::from_u32(0xE000 + u32::from(next)).unwrap_or('?'));
        }
    }
    text
}

/// The HUD WAD's header and first sector.
struct HudWad {
    sector: u32,
    header: Vec<u8>,
}

impl HudWad {
    fn read_uya(disc: &mut impl DiscReader) -> Result<Self, FormatError> {
        let toc = Toc::read_uya_disc(disc)?;
        let global = toc
            .globals
            .get(UYA_HUD_GLOBAL)
            .ok_or_else(|| FormatError::Invalid {
                what: "HUD WAD",
                address: 0,
                detail: "no eighth global header".into(),
            })?;
        Ok(Self {
            sector: global.sector,
            header: global.bytes.clone(),
        })
    }

    fn range(&self, at: u32) -> Result<SectorRange, FormatError> {
        let image = Image::new(&self.header, 0);
        Ok(SectorRange {
            sector: self.sector + image.u32(at)?,
            count: image.u32(at + 4)?,
        })
    }

    /// The range listed at `at`, unpacked if it's a WAD.
    fn read(&self, disc: &mut impl DiscReader, at: u32) -> Result<Vec<u8>, FormatError> {
        let range = self.range(at)?;
        let bytes = disc.read(
            u64::from(range.sector) * SECTOR,
            range.count as usize * SECTOR as usize,
        )?;
        unpacked(bytes)
    }
}

fn unpacked(bytes: Vec<u8>) -> Result<Vec<u8>, FormatError> {
    if wad::wad_size(&bytes).is_some() {
        wad::decompress(&bytes)
    } else {
        Ok(bytes)
    }
}

/// The vendor's pictures (128 × 128, the guns on their backdrop, their ammo, buy-all and
/// the memory-card rows) from a UYA NTSC-U or R&C3 PAL disc, `None` where the list has
/// none (its last five). The screen's image id n is picture n − 1; a gun row's is its
/// +0xD4 plus 1.
pub fn read_vendor_images_uya(
    disc: &mut impl DiscReader,
) -> Result<Vec<Option<Texture>>, FormatError> {
    let hud = HudWad::read_uya(disc)?;
    (0..VENDOR_IMAGES as u32)
        .map(|index| {
            let at = UYA_VENDOR_IMAGES + 8 * index;
            if hud.range(at)?.count == 0 {
                return Ok(None);
            }
            let bytes = hud.read(disc, at)?;
            Texture::read_pif(&Image::new(&bytes, 0), 0).map(Some)
        })
        .collect()
}

/// A level's HUD sprites: images by 16-bit id, each one or more frames, a frame an 8-bit
/// texture and a 256-colour palette.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sprites {
    /// By id: its frames' count and the first's number.
    pub ids: BTreeMap<u16, (u16, u32)>,
    /// A frame's palette and texture.
    pub frames: Vec<(u16, u16)>,
    /// Where each palette is in bank 1.
    pub palettes: Vec<u32>,
    /// Where each texture is, in bank 0 for the first `in_bank0` and bank 1 after, and
    /// its log₂ width and height.
    pub textures: Vec<(u32, u8, u8)>,
    pub in_bank0: u32,
    pub banks: [Vec<u8>; 2],
}

/// Bit 31 of a palette's or texture's place, set in every one.
const PLACE: u32 = 0x7FFF_FFFF;

impl Sprites {
    /// The HUD header: at +0 the ids' count, at +4 to +0x10 the offsets of the ids (8
    /// bytes: id, frames, first frame), the frames (palette, texture, 16 bits each), the
    /// palettes (their place, then a word) and the textures (their place, 16 bits, log₂
    /// width and height), each table running to the next and the last to the header's
    /// end; at +0x34 how many textures are in bank 0.
    pub fn parse(header: &[u8], banks: [Vec<u8>; 2]) -> Result<Self, FormatError> {
        let image = Image::new(header, 0);
        let id_count = u32::from(image.u16(0)?);
        let tables = [
            image.u32(4)?,
            image.u32(8)?,
            image.u32(0xC)?,
            image.u32(0x10)?,
        ];
        let end = header.len() as u32;
        let span = |table: usize, size: u32| -> Result<(u32, u32), FormatError> {
            let start = tables[table];
            let stop = tables.get(table + 1).copied().unwrap_or(end);
            if stop < start || stop > end {
                return Err(FormatError::Invalid {
                    what: "HUD sprite table",
                    address: 4 + 4 * table as u32,
                    detail: format!("{start:#x} to {stop:#x} of {end:#x}"),
                });
            }
            Ok((start, (stop - start) / size))
        };
        let (at, count) = span(0, 8)?;
        let ids = (0..count.min(id_count))
            .map(|index| {
                let entry = at + index * 8;
                Ok((
                    image.u16(entry)?,
                    (image.u16(entry + 2)?, image.u32(entry + 4)?),
                ))
            })
            .collect::<Result<_, FormatError>>()?;
        let (at, count) = span(1, 4)?;
        let frames = (0..count)
            .map(|index| Ok((image.u16(at + index * 4)?, image.u16(at + index * 4 + 2)?)))
            .collect::<Result<_, FormatError>>()?;
        let (at, count) = span(2, 8)?;
        let palettes = (0..count)
            .map(|index| Ok(image.u32(at + index * 8)? & PLACE))
            .collect::<Result<_, FormatError>>()?;
        let (at, count) = span(3, 8)?;
        let textures = (0..count)
            .map(|index| {
                let entry = at + index * 8;
                Ok((
                    image.u32(entry)? & PLACE,
                    image.u8(entry + 6)?,
                    image.u8(entry + 7)?,
                ))
            })
            .collect::<Result<_, FormatError>>()?;
        Ok(Self {
            ids,
            frames,
            palettes,
            textures,
            in_bank0: image.u32(0x34)?,
            banks,
        })
    }

    /// The first frame of image `id`; `None` if the level has no such image.
    pub fn image(&self, id: u16) -> Result<Option<Texture>, FormatError> {
        let Some(&(_, first)) = self.ids.get(&id) else {
            return Ok(None);
        };
        self.frame(first).map(Some)
    }

    /// Frame `number`.
    pub fn frame(&self, number: u32) -> Result<Texture, FormatError> {
        let invalid = |detail: String| FormatError::Invalid {
            what: "HUD sprite",
            address: number,
            detail,
        };
        let &(palette, texture) = self
            .frames
            .get(number as usize)
            .ok_or_else(|| invalid(format!("no frame {number}")))?;
        let &(place, log_width, log_height) = self
            .textures
            .get(usize::from(texture))
            .ok_or_else(|| invalid(format!("no texture {texture}")))?;
        let &palette_at = self
            .palettes
            .get(usize::from(palette))
            .ok_or_else(|| invalid(format!("no palette {palette}")))?;
        if log_width > 10 || log_height > 10 {
            return Err(invalid(format!("log size {log_width} by {log_height}")));
        }
        let (width, height) = (1u32 << log_width, 1u32 << log_height);
        let bank = usize::from(u32::from(texture) >= self.in_bank0);
        let pixels = Image::new(&self.banks[bank], 0)
            .bytes(place, (width * height) as usize)?
            .to_vec();
        let palette = csm1_palette(Image::new(&self.banks[1], 0).bytes(palette_at, 0x400)?);
        Ok(Texture {
            width,
            height,
            pixels,
            palette,
        })
    }

    /// Reads UYA level `level`'s sprites from the disc.
    pub fn read_uya(disc: &mut impl DiscReader, level: usize) -> Result<Self, FormatError> {
        let header = LevelHeader::read_uya_disc(disc, level)?;
        let data = (u64::from(header.sector) + u64::from(header.data.sector)) * SECTOR;
        let parts = DataHeader::read(&disc.read(data, DataHeader::SIZE)?)?;
        let mut read = |(offset, size): (u32, u32)| -> Result<Vec<u8>, FormatError> {
            unpacked(disc.read(data + u64::from(offset), size as usize)?)
        };
        let hud = read(parts.hud)?;
        let banks = [read(parts.hud_banks[0])?, read(parts.hud_banks[1])?];
        Self::parse(&hud, banks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(texts: &[(u32, &[u8])]) -> Vec<u8> {
        let mut bytes = vec![0; texts.len() * 16];
        for (index, (number, text)) in texts.iter().enumerate() {
            let at = index * 16;
            let offset = bytes.len() as u32;
            bytes[at..at + 4].copy_from_slice(&offset.to_le_bytes());
            bytes[at + 4..at + 8].copy_from_slice(&number.to_le_bytes());
            bytes[at + 8..at + 16].copy_from_slice(&[0xFF; 8]);
            bytes.extend_from_slice(text);
            bytes.push(0);
        }
        bytes
    }

    #[test]
    fn texts_parse_by_number() {
        let texts = Texts::parse(&table(&[(0x8F5, b"Cost:"), (0x8CC, b"\x10 BUY")])).unwrap();
        assert_eq!(texts.get(0x8F5), Some(&b"Cost:"[..]));
        assert_eq!(texts.get(0x8CC), Some(&b"\x10 BUY"[..]));
        assert_eq!(texts.get(1), None);
    }

    #[test]
    fn bad_text_tables_are_errors() {
        assert!(Texts::parse(&[0x20, 0, 0, 0]).is_err());
        let mut bytes = table(&[(1, b"a")]);
        bytes[0..4].copy_from_slice(&0x1000u32.to_le_bytes());
        assert!(Texts::parse(&bytes).is_err());
    }

    #[test]
    fn decoding_keeps_codes_and_maps_two_byte_glyphs() {
        assert_eq!(decode(b"\x12 EXIT"), "\u{12} EXIT");
        assert_eq!(decode(b"a\x80\x03b"), "a\u{E003}b");
        assert_eq!(decode(b"\x80"), "");
    }

    /// A header with one image of two frames, the second a 2 × 2 texture in bank 1.
    fn sprites() -> Sprites {
        let mut header = vec![0u8; 0x60];
        let put = |header: &mut Vec<u8>, at: usize, value: u32| {
            header[at..at + 4].copy_from_slice(&value.to_le_bytes());
        };
        put(&mut header, 0, 1);
        put(&mut header, 4, 0x38);
        put(&mut header, 8, 0x40);
        put(&mut header, 0xC, 0x48);
        put(&mut header, 0x10, 0x50);
        put(&mut header, 0x34, 1);
        // Id 0xED26: two frames from frame 0.
        put(&mut header, 0x38, 0x0002_ED26);
        put(&mut header, 0x3C, 0);
        // Frame 0: palette 0, texture 0; frame 1: palette 0, texture 1.
        put(&mut header, 0x40, 0);
        put(&mut header, 0x44, 0x0001_0000);
        // Palette 0 at 0 in bank 1.
        put(&mut header, 0x48, 0x8000_0000);
        // Texture 0 at 0 in bank 0, 1 × 1; texture 1 at 0x400 in bank 1, 2 × 2.
        put(&mut header, 0x50, 0x8000_0000);
        put(&mut header, 0x54, 0);
        put(&mut header, 0x58, 0x8000_0400);
        put(&mut header, 0x5C, 0x0101_0000);
        let mut bank1 = vec![0u8; 0x404];
        // Palette entry 1 (stored at 1, CSM1 leaves it) red.
        bank1[4..8].copy_from_slice(&[0xFF, 0, 0, 0x80]);
        bank1[0x400..0x404].copy_from_slice(&[1, 0, 0, 1]);
        Sprites::parse(&header, [vec![1], bank1]).unwrap()
    }

    #[test]
    fn sprites_find_images_by_id() {
        let sprites = sprites();
        let first = sprites.image(0xED26).unwrap().unwrap();
        assert_eq!((first.width, first.height, first.pixels), (1, 1, vec![1]));
        assert_eq!(first.palette[1], [0xFF, 0, 0, 0x80]);
        let second = sprites.frame(1).unwrap();
        assert_eq!((second.width, second.pixels), (2, vec![1, 0, 0, 1]));
        assert_eq!(sprites.image(0xED41).unwrap(), None);
        assert!(sprites.frame(2).is_err());
    }

    #[test]
    fn bad_sprite_headers_are_errors() {
        let mut header = vec![0u8; 0x40];
        header[4..8].copy_from_slice(&0x100u32.to_le_bytes());
        assert!(Sprites::parse(&header, [vec![], vec![]]).is_err());
        let mut short = sprites();
        short.banks[1].truncate(0x402);
        assert!(short.frame(1).is_err());
    }
}

/// Reads the real disc: `OPENRAC_SOURCE_DIR` names the folder of the user's disc images.
#[cfg(test)]
mod disc_tests {
    use super::*;
    use crate::level::disc_tests::disc;

    /// The vendor's words, its pictures and Veldin's icons, as the game showed them on
    /// Florana (`docs/research/weapons.md`, "The vendor's words, font, pictures and
    /// icons").
    #[test]
    #[ignore = "needs game discs"]
    fn the_vendors_art_reads() {
        for release in [rac_iso::Release::UyaNtsc, rac_iso::Release::Rac3Pal] {
            let mut disc = disc(release);
            let texts = Texts::read_uya(&mut disc, 0).unwrap();
            assert_eq!(texts.get(0x8F5), Some(&b"Cost:"[..]), "{release:?}");
            assert_eq!(texts.get(0x8CC), Some(&b"\x10 BUY"[..]));
            assert_eq!(texts.get(0xBF0), Some(&b"Max out Ammo"[..]));
            let pictures = read_vendor_images_uya(&mut disc).unwrap();
            assert_eq!(pictures.len(), VENDOR_IMAGES);
            let found: Vec<_> = pictures.iter().flatten().collect();
            assert_eq!(found.len(), 65);
            assert!(found.iter().all(|p| (p.width, p.height) == (128, 128)));
            let sprites = Sprites::read_uya(&mut disc, 1).unwrap();
            for icon in [0xEAAF, 0xEAB4, 0xED26, 0xED41] {
                let image = sprites.image(icon).unwrap().unwrap();
                assert_eq!((image.width, image.height), (32, 32), "{icon:#x}");
            }
        }
        let mut disc = disc(rac_iso::Release::UyaNtsc);
        assert_eq!(Texts::read_uya(&mut disc, 0).unwrap().0.len(), 4509);
        let sprites = Sprites::read_uya(&mut disc, 1).unwrap();
        assert_eq!((sprites.ids.len(), sprites.frames.len()), (138, 218));
    }
}
