//! Words in UYA's own fonts, for screens drawn as the game's (PLAN.md P3.19;
//! `docs/research/weapons.md`, "The vendor's words, font, pictures and icons").
//!
//! An app with the disc gives the fonts ([`GameFont`]) and texts; this lays a text out
//! glyph by glyph as the game's `text_draw` (0x40DBE0) does and paints it into an image.
//! Texts are strings of the game's codes: below 0x80 the bytes as they are (0x01 a line
//! break, 0x08–0x0F colours, 0x10–0x19 the pad's buttons, the rest ASCII), and U+E000 + b
//! for the game's two-byte 0x80 b.

use super::vendor_screen::GsColour;

/// A font: its pages and its glyphs by code (ASCII, then the two-byte codes).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameFont {
    pub pages: Vec<FontPage>,
    pub glyphs: Vec<GameGlyph>,
}

/// One of a font's textures with its palette: RGBA8 rows from the top. The letters' are
/// grey (0x80) with their shape in the alpha, for the text's colour to tint.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontPage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Where a glyph is on its page and how it's placed, in the font's pixels (quarters for
/// the offsets).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GameGlyph {
    pub page: u8,
    pub u: u16,
    pub v: u16,
    pub width: u8,
    pub height: u8,
    /// Down from the line's top, in quarter pixels.
    pub y_offset: i8,
    /// Taken off the pen before the glyph is drawn, but for a text's first.
    pub bearing: u8,
    /// Added to the pen after the glyph, beyond its width.
    pub spacing: u8,
}

/// The game's line break.
pub const LINE_BREAK: char = '\u{1}';
/// The codes that change the colour: 0x08 back to the text's, 0x09–0x0F the table's.
const COLOURS: std::ops::Range<u32> = 8..16;
/// Glyphs below this are the pad's buttons, drawn in their own colours.
const BUTTONS: usize = 0x20;
/// A button glyph's tint: 1.5 times its colours, as the game draws them.
const BUTTON_TINT: u8 = 0xC0;

/// The glyph a character is: its code, the two-byte codes from 0x7F on.
fn glyph_of(character: char) -> Option<usize> {
    let code = u32::from(character);
    match code {
        0..0x80 => Some(code as usize),
        0xE000..0xE100 => Some((code - 0xE000 + 0x7F) as usize),
        _ => None,
    }
}

impl GameFont {
    fn glyph(&self, character: char) -> Option<&GameGlyph> {
        self.glyphs
            .get(glyph_of(character).or(glyph_of('?'))?)
            .filter(|glyph| glyph.width > 0)
    }

    /// How far a space moves the pen.
    fn space(&self) -> f32 {
        self.glyphs.get(0x20).map_or(4.0, |space| {
            f32::from(space.spacing) / 4.0 + f32::from(space.width)
        })
    }

    /// Where each glyph of `line` is drawn (its left edge from the line's start) and where
    /// the pen ends, as `text_draw` moves it: a space by its spacing and width, a glyph
    /// back by its bearing (but the first), then on by its width and spacing. Colour codes
    /// take no room.
    fn pen(&self, line: &str) -> (Vec<(char, f32)>, f32) {
        let mut placed = Vec::new();
        let (mut x, mut first) = (0.0, true);
        for character in line.chars() {
            let code = u32::from(character);
            if character == ' ' {
                x += self.space();
            } else if COLOURS.contains(&code) || code < 8 {
                continue;
            } else if let Some(glyph) = self.glyph(character) {
                if !first {
                    x -= f32::from(glyph.bearing) / 4.0;
                }
                first = false;
                placed.push((character, x));
                x += f32::from(glyph.width) + f32::from(glyph.spacing) / 4.0;
            }
        }
        (placed, x)
    }

    /// How wide `line` is, in the font's pixels.
    pub fn width(&self, line: &str) -> f32 {
        self.pen(line).1
    }

    /// `text` in lines: at its line breaks, and where a line would grow past `wrap` pixels
    /// at its last space.
    pub fn lines(&self, text: &str, wrap: Option<f32>) -> Vec<String> {
        let mut lines = Vec::new();
        for paragraph in text.split(LINE_BREAK) {
            let Some(wrap) = wrap else {
                lines.push(paragraph.to_owned());
                continue;
            };
            let mut line = String::new();
            for word in paragraph.split(' ') {
                let longer = if line.is_empty() {
                    word.to_owned()
                } else {
                    format!("{line} {word}")
                };
                if !line.is_empty() && self.width(&longer) > wrap {
                    lines.push(std::mem::replace(&mut line, word.to_owned()));
                } else {
                    line = longer;
                }
            }
            lines.push(line);
        }
        lines
    }
}

/// How a text is painted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextLook {
    /// The text's colour, and the colours codes 0x09–0x0F switch to.
    pub colour: GsColour,
    pub colours: [GsColour; 7],
    /// Each line's height, in the font's pixels.
    pub line_height: f32,
    /// Where the lines keep to: 0 the left, 0.5 the middle, 1 the right.
    pub align: f32,
    /// A shadow under the words: its offset in the font's pixels and its colour.
    pub shadow: Option<(f32, GsColour)>,
    /// A text window's height in the font's pixels, if the text is in one. The game's
    /// (0x40EE10) stops at the first line starting below its bottom and clips what it
    /// draws to [`WINDOW_SCISSOR`] game pixels below it, so an over-long text is cut off.
    pub window: Option<f32>,
}

/// How far below a text window's bottom the game's scissor ends, in game pixels.
pub const WINDOW_SCISSOR: f32 = 3.0;

/// `lines` painted in `font`: the image's width and height in the font's pixels, and its
/// RGBA8 sRGB bytes with straight alpha. The game modulates a glyph's texel by its tint
/// (0x80 the texel's own colour) and blends it in sRGB.
pub fn paint_text(font: &GameFont, lines: &[String], look: &TextLook) -> (u32, u32, Vec<u8>) {
    let lines = match look.window {
        Some(window) => {
            let shown = lines
                .iter()
                .enumerate()
                .take_while(|&(index, _)| index as f32 * look.line_height <= window)
                .count();
            &lines[..shown]
        }
        None => lines,
    };
    let widths: Vec<f32> = lines.iter().map(|line| font.width(line)).collect();
    let pad = look.shadow.map_or(0.0, |(offset, _)| offset.abs().ceil());
    let width = widths.iter().copied().fold(0.0, f32::max).ceil() + pad + 1.0;
    let mut height = (lines.len() as f32 * look.line_height).ceil() + pad + 4.0;
    if let Some(window) = look.window {
        height = height.min((window + WINDOW_SCISSOR).ceil());
    }
    let (width, height) = (width as u32, height.max(1.0) as u32);
    let mut pixels = vec![[0.0f32; 4]; (width * height) as usize];
    let passes = look
        .shadow
        .map(|(offset, colour)| (offset, Some(colour)))
        .into_iter()
        .chain([(0.0, None)]);
    for (offset, shadow) in passes {
        for (index, line) in lines.iter().enumerate() {
            let left = (width as f32 - pad - 1.0 - widths[index]) * look.align;
            let top = index as f32 * look.line_height;
            let mut colour = look.colour;
            let (placed, _) = font.pen(line);
            let mut placed = placed.into_iter().peekable();
            for character in line.chars() {
                let code = u32::from(character);
                if COLOURS.contains(&code) {
                    colour = match code {
                        8 => look.colour,
                        _ => look.colours[(code - 9) as usize],
                    };
                    continue;
                }
                let Some(&(next, x)) = placed.peek() else {
                    break;
                };
                if next != character {
                    continue;
                }
                placed.next();
                let Some(glyph) = font.glyph(character) else {
                    continue;
                };
                let tint = match shadow {
                    Some(shadow) => shadow,
                    None if glyph_of(character).is_some_and(|code| code < BUTTONS) => {
                        (BUTTON_TINT, BUTTON_TINT, BUTTON_TINT, colour.3)
                    }
                    None => colour,
                };
                let at = (
                    left + x + offset,
                    top + f32::from(glyph.y_offset) / 4.0 + offset,
                );
                draw_glyph(font, glyph, at, tint, shadow.is_some(), &mut pixels, width);
            }
        }
    }
    let rgba = pixels
        .into_iter()
        .flat_map(|[r, g, b, a]| {
            let un = |channel: f32| {
                if a > 0.0 {
                    (channel / a * 255.0).round().clamp(0.0, 255.0) as u8
                } else {
                    0
                }
            };
            [
                un(r),
                un(g),
                un(b),
                (a * 255.0).round().clamp(0.0, 255.0) as u8,
            ]
        })
        .collect();
    (width, height, rgba)
}

/// Blends `glyph`'s texels, tinted, over premultiplied `pixels` with its top left at `at`
/// (whole pixels); a shadow takes only the texels' alpha.
fn draw_glyph(
    font: &GameFont,
    glyph: &GameGlyph,
    at: (f32, f32),
    (r, g, b, a): GsColour,
    shadow: bool,
    pixels: &mut [[f32; 4]],
    width: u32,
) {
    let Some(page) = font.pages.get(usize::from(glyph.page)) else {
        return;
    };
    let height = pixels.len() as u32 / width.max(1);
    let (left, top) = (at.0.round() as i32, at.1.round() as i32);
    for row in 0..u32::from(glyph.height) {
        for column in 0..u32::from(glyph.width) {
            let (u, v) = (u32::from(glyph.u) + column, u32::from(glyph.v) + row);
            let (x, y) = (left + column as i32, top + row as i32);
            if u >= page.width || v >= page.height || x < 0 || y < 0 {
                continue;
            }
            let (x, y) = (x as u32, y as u32);
            if x >= width || y >= height {
                continue;
            }
            let texel = &page.rgba[((v * page.width + u) * 4) as usize..][..4];
            let alpha = f32::from(texel[3]) / 255.0 * (f32::from(a) / 128.0).min(1.0);
            if alpha <= 0.0 {
                continue;
            }
            let tinted = |channel: u8, tint: u8| {
                let texel = if shadow { 128.0 } else { f32::from(channel) };
                (texel * f32::from(tint) / 128.0 / 255.0).min(1.0)
            };
            let colour = [
                tinted(texel[0], r),
                tinted(texel[1], g),
                tinted(texel[2], b),
            ];
            let pixel = &mut pixels[(y * width + x) as usize];
            for (channel, value) in pixel.iter_mut().zip(colour) {
                *channel = value * alpha + *channel * (1.0 - alpha);
            }
            pixel[3] = alpha + pixel[3] * (1.0 - alpha);
        }
    }
}

/// A text with the game's codes as plain words, for a font without them: line breaks as
/// new lines, the buttons named, colours dropped.
pub fn plain(text: &str) -> String {
    const BUTTONS: [&str; 10] = [
        "(X)", "(O)", "(Tri)", "(Sq)", "L1", "R1", "L2", "R2", "L", "R",
    ];
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match u32::from(character) {
            1 => out.push('\n'),
            code @ 0x10..0x1A => out.push_str(BUTTONS[(code - 0x10) as usize]),
            0..0x20 => {}
            0xE003 => out.push('©'),
            0xE03E => out.push('…'),
            0xE000..0xE100 => out.push('?'),
            _ => out.push(character),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A font of one 4 × 4 page, every glyph a 2 × 2 square at (0, 0) with spacing 4
    /// quarters and bearing 4, the space 3 wide.
    fn font() -> GameFont {
        let glyph = GameGlyph {
            width: 2,
            height: 2,
            spacing: 4,
            bearing: 4,
            ..GameGlyph::default()
        };
        let mut glyphs = vec![glyph; 190];
        glyphs[0x20] = GameGlyph {
            width: 3,
            ..GameGlyph::default()
        };
        glyphs[0x10] = GameGlyph { u: 2, ..glyph };
        let mut rgba = vec![0; 4 * 4 * 4];
        for y in 0..2 {
            for x in 0..2 {
                let at = (y * 4 + x) * 4;
                rgba[at..at + 4].copy_from_slice(&[0x80, 0x80, 0x80, 0xFF]);
                let at = (y * 4 + x + 2) * 4;
                rgba[at..at + 4].copy_from_slice(&[0xFF, 0, 0, 0xFF]);
            }
        }
        GameFont {
            pages: vec![FontPage {
                width: 4,
                height: 4,
                rgba,
            }],
            glyphs,
        }
    }

    fn look() -> TextLook {
        TextLook {
            colour: (0xFF, 0xCC, 0x66, 0x80),
            colours: [(0xE0, 0xE0, 0xE0, 0x80); 7],
            line_height: 4.0,
            align: 0.0,
            shadow: None,
            window: None,
        }
    }

    #[test]
    fn the_pen_moves_as_the_games() {
        let font = font();
        // The first glyph keeps its bearing; each after steps back 1 and on 2 + 1.
        assert_eq!(font.width("a"), 3.0);
        assert_eq!(font.width("ab"), 5.0);
        assert_eq!(font.width("a b"), 8.0);
        // Colour codes take no room.
        assert_eq!(font.width("a\u{C}b\u{8}"), 5.0);
        assert_eq!(font.width("\u{E003}"), 3.0);
    }

    #[test]
    fn lines_break_and_wrap() {
        let font = font();
        assert_eq!(font.lines("ab\u{1}cd", None), ["ab", "cd"]);
        // "ab cd" is 12 wide.
        assert_eq!(font.lines("ab cd ef", Some(11.0)), ["ab", "cd", "ef"]);
        assert_eq!(font.lines("ab cd ef", Some(12.0)), ["ab cd", "ef"]);
    }

    #[test]
    fn glyphs_are_tinted_and_buttons_keep_their_colours() {
        let font = font();
        let (width, _, rgba) = paint_text(&font, &["a\u{10}".to_owned()], &look());
        let pixel = |x: u32, y: u32| &rgba[((y * width + x) * 4) as usize..][..4];
        // The letter: grey 0x80 tinted amber.
        assert_eq!(pixel(0, 0), [0xFF, 0xCC, 0x66, 0xFF]);
        // The button, from x 2: its red at 1.5 times, so full red.
        assert_eq!(pixel(2, 0), [0xFF, 0, 0, 0xFF]);
        // A highlighted letter.
        let (width, _, rgba) = paint_text(&font, &["\u{C}a".to_owned()], &look());
        assert_eq!(&rgba[..4], [0xE0, 0xE0, 0xE0, 0xFF]);
        assert!(width >= 3);
    }

    #[test]
    fn a_shadow_lies_under_and_aside() {
        let font = font();
        let look = TextLook {
            shadow: Some((1.0, (0, 0, 0, 0x80))),
            ..look()
        };
        let (width, _, rgba) = paint_text(&font, &["a".to_owned()], &look);
        let pixel = |x: u32, y: u32| &rgba[((y * width + x) * 4) as usize..][..4];
        assert_eq!(pixel(2, 2), [0, 0, 0, 0xFF]);
        assert_eq!(pixel(0, 0), [0xFF, 0xCC, 0x66, 0xFF]);
    }

    #[test]
    fn a_window_drops_the_lines_below_it_and_clips_at_its_scissor() {
        let font = font();
        let lines = ["a", "b", "a", "b"].map(str::to_owned);
        let (_, all, _) = paint_text(&font, &lines, &look());
        assert_eq!(all, 20);
        // Lines start at 0, 4, 8 and 12: within 5, the first two, cut 3 below.
        let look = TextLook {
            window: Some(5.0),
            ..look()
        };
        let (width, height, rgba) = paint_text(&font, &lines, &look);
        assert_eq!(height, 8);
        assert_eq!(rgba.len(), (width * height * 4) as usize);
        // A line starting right on the bottom is still drawn.
        let look = TextLook {
            window: Some(8.0),
            ..look
        };
        let (width, height, rgba) = paint_text(&font, &lines, &look);
        assert_eq!(height, 11);
        let below = rgba.chunks(4).skip(8 * width as usize);
        assert!(below.into_iter().any(|pixel| pixel[3] > 0));
    }

    #[test]
    fn plain_words_name_the_buttons() {
        assert_eq!(plain("\u{10} BUY"), "(X) BUY");
        assert_eq!(plain("a\u{1}\u{C}b\u{8}"), "a\nb");
        assert_eq!(plain("\u{E003} 2004"), "© 2004");
    }
}
