//! UYA's screen meshes: the "BE_HW3D" resource whose numbered parts the menus and HUD
//! draw as sprites, the vendor's frame among them (PLAN.md P3.19;
//! `docs/research/weapons.md`, "The vendor's screen").
//!
//! Read in UYA NTSC-U's code. A sprite widget (type 1, its class's methods at 0x1DC288)
//! finds its part by number (0x4C9A70) in the resource at `*0x1D67C8 + 0x7090`, and draws it
//! (0x4C7F48, 0x4C7FF0): each vertex goes through its bone's matrix (none, or the part's
//! pose) and then the screen's, and each quad goes to the GS as a four-vertex triangle
//! strip, Gouraud-shaded, alpha-blended and textured or not. The resource is stored
//! uncompressed in the eighth global WAD, which the game loads whole; its offsets count
//! from its start and a part's from the part's, and the game makes them pointers as it
//! loads it and divides each part's scale by 311.37.
//!
//! Not read: the bones' poses (a part's frames), so a vertex on a bone is placed as if
//! the bone were at rest; and the two parts with textures (54 and 64) keep their texture
//! numbers but not their images.

use crate::level::{SECTOR, SectorRange, Toc};
use crate::{DiscReader, FormatError, Image};

/// The resource's tag.
const TAG: &[u8; 8] = b"BE_HW3D\0";
/// The global WAD that holds it, the eighth.
const UYA_HW3D_GLOBAL: usize = 7;
/// Where in that global's header the resource's sectors are, on UYA NTSC-U and R&C3 PAL.
const UYA_HW3D_ENTRY: u32 = 0x1878;
/// Bytes of a part's header.
const PART_HEADER: u32 = 0x2C;

/// The game's screen pixels (of 512 × 416) per part unit times its scale: the screen
/// matrix's 256 / 0.62 × 1.18 (and 208 / 0.36 × 1.126 × 0.75 down, the same to 0.05%)
/// over the 311.37 the scale is divided by at load, over the GS's 16 subpixels. The
/// projection's values are the vendor's mode's, read in a Veldin savestate.
pub const PIXELS_PER_UNIT: f32 = 1.565 / 16.0;

/// The resource: its parts by number.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Hw3d {
    /// The tag's version, 3 on UYA.
    pub version: u32,
    pub parts: Vec<Part>,
}

/// One part, a small 2D mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// What sprites call it by.
    pub number: u32,
    /// Units to the part's own, as stored (before the game's division at load).
    pub scale: f32,
    pub vertices: Vec<Vertex>,
    /// Each quad's four vertices, round its edge: the GS draws them as the strip 0, 1, 3,
    /// 2, which is the triangles 0, 1, 3 and 1, 3, 2.
    pub quads: Vec<Quad>,
    /// Bones a vertex can hang from, and frames of their poses (not read).
    pub bones: u16,
    pub frames: u16,
    /// Textures a quad can name (their images aren't read).
    pub textures: u16,
}

/// A vertex in the part's units, x right and y up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub x: f32,
    pub y: f32,
    /// The bone it hangs from; none for -1.
    pub bone: i16,
    /// RGBA, 0x80 full.
    pub colour: [u8; 4],
    /// Its place on its quad's texture, 0 to 1; 0 on a part without textures.
    pub uv: [f32; 2],
}

/// Four vertices by index, and the texture they're drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quad {
    pub corners: [u8; 4],
    pub texture: Option<u8>,
}

impl Quad {
    /// The two triangles the GS draws, as indices into the part's vertices.
    pub fn triangles(&self) -> [[u8; 3]; 2] {
        let [a, b, c, d] = self.corners;
        [[a, b, d], [b, d, c]]
    }
}

impl Part {
    /// A vertex's place in the game's screen pixels from the sprite's middle, x right and y
    /// up, for a sprite of scale 1.
    pub fn pixels(&self, vertex: &Vertex) -> [f32; 2] {
        let k = self.scale * PIXELS_PER_UNIT;
        [vertex.x * k, vertex.y * k]
    }
}

impl Hw3d {
    /// The part sprites call `number`.
    pub fn part(&self, number: u32) -> Option<&Part> {
        self.parts.iter().find(|part| part.number == number)
    }

    /// Reads the resource from its bytes as stored: the tag, its version, three words, the
    /// part count at +0x18, then `{number, offset}` pairs.
    pub fn parse(bytes: &[u8]) -> Result<Self, FormatError> {
        let image = Image::new(bytes, 0);
        if image.bytes(0, TAG.len())? != TAG {
            return Err(invalid(0, "no BE_HW3D tag".into()));
        }
        let version = image.u32(8)?;
        let count = image.u32(0x18)?;
        if count as usize > bytes.len() / 8 {
            return Err(invalid(0x18, format!("{count} parts")));
        }
        let parts = (0..count)
            .map(|index| {
                let at = 0x1C + index * 8;
                read_part(&image, image.u32(at)?, image.u32(at + 4)?)
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { version, parts })
    }

    /// Where UYA's table of contents says the resource is: a sector range in the eighth
    /// global header, counted from that WAD's first sector.
    pub fn sectors_uya(toc: &Toc) -> Result<SectorRange, FormatError> {
        let global = toc
            .globals
            .get(UYA_HW3D_GLOBAL)
            .ok_or_else(|| invalid(0, "no eighth global header".into()))?;
        let header = Image::new(&global.bytes, 0);
        Ok(SectorRange {
            sector: global.sector + header.u32(UYA_HW3D_ENTRY)?,
            count: header.u32(UYA_HW3D_ENTRY + 4)?,
        })
    }

    /// Reads the resource from a UYA NTSC-U or R&C3 PAL disc.
    pub fn read_uya(disc: &mut impl DiscReader) -> Result<Self, FormatError> {
        let range = Self::sectors_uya(&Toc::read_uya_disc(disc)?)?;
        let bytes = disc.read(
            u64::from(range.sector) * SECTOR,
            range.count as usize * SECTOR as usize,
        )?;
        Self::parse(&bytes)
    }
}

/// A part's header at `at` in the resource: counts of vertices, quads, bones, textures and
/// frames (16 bits each), a frame's bytes, the scale, then offsets from the part of its
/// vertices, quads, textures, the textures' pixels and the frames, whether its vertices
/// are packed, and the colour of packed vertices.
fn read_part(image: &Image, number: u32, at: u32) -> Result<Part, FormatError> {
    image.bytes(at, PART_HEADER as usize)?;
    let count = |field: u32| -> Result<u16, FormatError> {
        let value = image.i16(at + field)?;
        u16::try_from(value).map_err(|_| invalid(at + field, format!("count {value}")))
    };
    let (vertex_count, quad_count) = (count(0)?, count(2)?);
    let (bones, textures, frames) = (count(4)?, count(6)?, count(8)?);
    let scale = image.f32(at + 0x0C)?;
    let offset = |field: u32| -> Result<u32, FormatError> {
        at.checked_add(image.u32(at + field)?)
            .ok_or_else(|| invalid(at + field, "offset past 4 GB".into()))
    };
    let (vertices_at, quads_at) = (offset(0x10)?, offset(0x14)?);
    let packed = image.u32(at + 0x24)? != 0;
    let packed_colour = image.u32(at + 0x28)?.to_le_bytes();

    let vertices = (0..u32::from(vertex_count))
        .map(|index| {
            if packed {
                Ok(unpack(image.u32(vertices_at + index * 4)?, packed_colour))
            } else {
                let base = vertices_at + index * 16;
                Ok(Vertex {
                    x: f32::from(image.i16(base)?),
                    // The meshes lie in x and z; y is unused.
                    y: f32::from(image.i16(base + 4)?),
                    bone: image.i16(base + 6)?,
                    uv: [
                        f32::from(image.i16(base + 8)?) / 4096.0,
                        f32::from(image.i16(base + 10)?) / 4096.0,
                    ],
                    colour: image.u32(base + 12)?.to_le_bytes(),
                })
            }
        })
        .collect::<Result<Vec<_>, FormatError>>()?;

    // Each quad is four bytes; one whose last three are 0xFF picks the texture the next
    // ones use by its first. A part without textures starts with one such, which the
    // game skips.
    let mut quads = Vec::with_capacity(usize::from(quad_count));
    let mut texture = None;
    let mut entry = if textures == 0 {
        quads_at + 4
    } else {
        quads_at
    };
    while quads.len() < usize::from(quad_count) {
        let corners: [u8; 4] = image.bytes(entry, 4)?.try_into().expect("four bytes");
        entry += 4;
        if textures > 0 && corners[1..] == [0xFF; 3] {
            if u16::from(corners[0]) >= textures {
                return Err(invalid(entry - 4, format!("texture {}", corners[0])));
            }
            texture = Some(corners[0]);
            continue;
        }
        if let Some(&bad) = corners.iter().find(|&&c| u16::from(c) >= vertex_count) {
            return Err(invalid(
                entry - 4,
                format!("vertex {bad} of {vertex_count}"),
            ));
        }
        quads.push(Quad { corners, texture });
    }
    Ok(Part {
        number,
        scale,
        vertices,
        quads,
        bones,
        frames,
        textures,
    })
}

/// A packed vertex: x in bits 0–13 and y in bits 12–27, each signed and in quarters of
/// the unpacked units (the two bits they share are y's least), the bone in bits 28–31.
fn unpack(word: u32, colour: [u8; 4]) -> Vertex {
    let word = word as i32;
    Vertex {
        x: f32::from(((word << 18) >> 16) as i16),
        y: f32::from(((word << 4) >> 16) as i16),
        bone: (word >> 28) as i16,
        colour,
        uv: [0.0; 2],
    }
}

fn invalid(address: u32, detail: String) -> FormatError {
    FormatError::Invalid {
        what: "BE_HW3D resource",
        address,
        detail,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A packed vertex word for `x` (a multiple of 4) and `y` on no bone.
    fn packed(x: i32, y: i32) -> u32 {
        (((x >> 2) as u32) & 0x3FFF) | (((y as u32) & 0xFFFF) << 12) | 0xF000_0000
    }

    /// A resource of one packed part, number 0x13, the frame's corner as a square, and one
    /// unpacked part with a texture switch.
    fn resource() -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(TAG);
        for word in [3u32, 0x1B, 0x7D4, 0x2A, 2, 0x13, 0x30, 0x40, 0x90] {
            out.extend(word.to_le_bytes());
        }
        out.resize(0x30, 0);
        // Part 0x13 at 0x30: four vertices, one quad, packed.
        let part = |out: &mut Vec<u8>, counts: [i16; 6], scale: f32, words: [u32; 7]| {
            for count in counts {
                out.extend(count.to_le_bytes());
            }
            out.extend(scale.to_le_bytes());
            for word in words {
                out.extend(word.to_le_bytes());
            }
            out.resize(out.len() + 4, 0);
        };
        part(
            &mut out,
            [4, 1, 0, 0, 0, 32],
            2.0,
            [0x30, 0x40, 0, 0, 0, 1, 0x8040_2010],
        );
        out.resize(0x30 + 0x30, 0);
        for (x, y) in [(-400, 800), (0, 800), (0, -800), (-400, -800)] {
            out.extend(packed(x, y).to_le_bytes());
        }
        out.extend([0xFF; 4]);
        out.extend([0, 1, 2, 3]);
        // Part 0x40 at 0x90: unpacked, a texture switch then one quad.
        out.resize(0x90, 0);
        part(
            &mut out,
            [4, 1, 0, 1, 0, 0],
            0.5,
            [0x30, 0x70, 0, 0, 0, 0, 0],
        );
        out.resize(0x90 + 0x30, 0);
        for (x, z) in [(10i16, 20i16), (30, 20), (30, -20), (10, -20)] {
            for half in [x, 99, z, -1, 4096, 2048] {
                out.extend(half.to_le_bytes());
            }
            out.extend([0x80, 0x40, 0x20, 0x80]);
        }
        out.extend([0, 0xFF, 0xFF, 0xFF]);
        out.extend([3, 2, 1, 0]);
        out
    }

    #[test]
    fn packed_parts_read_as_the_game_unpacks_them() {
        let hw3d = Hw3d::parse(&resource()).unwrap();
        assert_eq!(hw3d.version, 3);
        let part = hw3d.part(0x13).unwrap();
        assert_eq!((part.scale, part.bones, part.textures), (2.0, 0, 0));
        let at: Vec<_> = part.vertices.iter().map(|v| (v.x, v.y, v.bone)).collect();
        // A negative x's top bits are y's least, as the game reads them.
        assert_eq!(
            at,
            [
                (-400.0, 803.0, -1),
                (0.0, 800.0, -1),
                (0.0, -800.0, -1),
                (-400.0, -797.0, -1)
            ]
        );
        assert_eq!(part.vertices[0].colour, [0x10, 0x20, 0x40, 0x80]);
        // The leading texture switch is skipped.
        assert_eq!(
            part.quads,
            [Quad {
                corners: [0, 1, 2, 3],
                texture: None
            }]
        );
        assert_eq!(part.quads[0].triangles(), [[0, 1, 3], [1, 3, 2]]);
        let [x, y] = part.pixels(&part.vertices[0]);
        assert!((x + 400.0 * 2.0 * PIXELS_PER_UNIT).abs() < 1e-4);
        assert!((y - 803.0 * 2.0 * PIXELS_PER_UNIT).abs() < 1e-4);
    }

    #[test]
    fn unpacked_parts_keep_x_and_z_their_colours_and_texture() {
        let hw3d = Hw3d::parse(&resource()).unwrap();
        let part = hw3d.part(0x40).unwrap();
        let first = part.vertices[0];
        assert_eq!((first.x, first.y, first.bone), (10.0, 20.0, -1));
        assert_eq!(first.uv, [1.0, 0.5]);
        assert_eq!(first.colour, [0x80, 0x40, 0x20, 0x80]);
        assert_eq!(
            part.quads,
            [Quad {
                corners: [3, 2, 1, 0],
                texture: Some(0)
            }]
        );
    }

    #[test]
    fn bad_resources_are_errors_not_panics() {
        assert!(Hw3d::parse(b"BE_HW3D").is_err());
        assert!(Hw3d::parse(&[0; 64]).is_err());
        let mut bad = resource();
        // A quad naming a vertex past the part's.
        let quad = 0x30 + 0x30 + 16 + 4;
        bad[quad] = 9;
        assert!(Hw3d::parse(&bad).is_err());
        let mut short = resource();
        short.truncate(0x50);
        assert!(Hw3d::parse(&short).is_err());
        for cut in 0..resource().len() {
            let _ = Hw3d::parse(&resource()[..cut]);
        }
    }
}

#[cfg(test)]
mod disc_tests {
    use super::*;
    use crate::level::disc_tests::disc;

    /// The vendor's frame, read from both discs: part 0x13's bounds in the game's screen
    /// pixels as the prototype that matched the game's screenshot had them (2026-11-27).
    #[test]
    #[ignore = "needs game discs"]
    fn the_vendor_s_frame_parts_read_from_both_discs() {
        for release in [rac_iso::Release::UyaNtsc, rac_iso::Release::Rac3Pal] {
            let hw3d = Hw3d::read_uya(&mut disc(release)).unwrap();
            assert_eq!((hw3d.version, hw3d.parts.len()), (3, 146), "{release:?}");
            let part = hw3d.part(0x13).unwrap();
            assert_eq!((part.vertices.len(), part.quads.len()), (8, 2));
            let xs = part.vertices.iter().map(|v| part.pixels(v)[0]);
            let left = xs.fold(f32::MAX, f32::min);
            // x × scale / 16 is -112.7 at its left, before the 1.565.
            assert!((left - -112.7 * 1.565).abs() < 1.0, "{left}");
            for number in [0x14, 0x15, 0x16, 0x6C, 0x6D, 0x6E] {
                let part = hw3d.part(number).unwrap();
                assert!(part.vertices.iter().all(|v| v.bone == -1), "{number:#x}");
            }
            assert_eq!(hw3d.parts.iter().filter(|p| p.textures > 0).count(), 2);
        }
    }
}
