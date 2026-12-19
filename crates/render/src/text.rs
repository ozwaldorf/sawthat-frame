//! Text rendering onto packed palette-indexed buffers.

use alloc::string::String;
use alloc::vec::Vec;
use skrifa::{
    DrawMemory, FontRef, GlyphId, HintOptions, RasterTarget, ScalerFont,
    raw::{TableProvider, tables::kern::SubtableKind},
};

use crate::palette::{BLACK, WHITE};
use crate::raster::Outline;

static FONT_DATA: &[u8] = include_bytes!("../assets/IBMPlexMono-Bold.ttf");

/// Band name sizes, largest first. With the date and venue sizes, they give the embedded font
/// whole pixel advances wherever one fits.
const BAND_SIZES: &[f32] = &[45.5, 39.0, 32.5, 26.0, 19.5];
/// Venue sizes, largest first
const VENUE_SIZES: &[f32] = &[26.0, 19.5, 16.0];
const DATE_SIZE: f32 = 26.0;

/// A parsed font, hinted by its own instructions when drawn
pub struct Font {
    font: skrifa::Font,
    /// For the tables `font` has no view of
    tables: Option<FontRef<'static>>,
}

impl Font {
    fn new(data: &'static [u8]) -> Option<Self> {
        Some(Self {
            font: skrifa::Font::new(data, 0)?,
            tables: FontRef::from_index(data, 0).ok(),
        })
    }

    fn glyph(&self, c: char) -> GlyphId {
        self.font.charmap().map_unicode(c).unwrap_or_default()
    }

    /// Whole pixels per em that make a line `size` px tall, and the line's ascender in font
    /// units. Hinting needs a whole number.
    fn ppem(&self, size: f32) -> (f32, f32) {
        let upem = self.font.units_per_em() as f32;
        let line = self.font.metrics().h_line().unwrap_or_default();
        let (ascender, descender) = (line.ascender.to_f32(), line.descender.to_f32());
        let height = if ascender > descender {
            ascender - descender
        } else {
            upem
        };
        (libm::roundf(size * upem / height).max(1.0), ascender)
    }

    /// Kerning between two glyphs in font units, from the `kern` table
    fn kern(&self, left: GlyphId, right: GlyphId) -> i32 {
        let Some(kern) = self.tables.as_ref().and_then(|tables| tables.kern().ok()) else {
            return 0;
        };
        kern.subtables()
            .filter_map(Result::ok)
            .filter(|table| table.is_horizontal() && !table.is_cross_stream())
            .filter_map(|table| match table.kind().ok()? {
                SubtableKind::Format0(pairs) => pairs.kerning(left, right),
                _ => None,
            })
            .sum()
    }
}

/// Parse the embedded font; keep the result around rather than calling this per draw
pub fn font() -> Font {
    Font::new(FONT_DATA).expect("embedded font is invalid")
}

/// Parse a TTF/OTF font, or `None` if it is invalid
pub fn parse_font(data: &'static [u8]) -> Option<Font> {
    Font::new(data)
}

/// Concert info shown below the artwork
pub struct ConcertInfo<'a> {
    pub band_name: &'a str,
    pub date: &'a str,
    pub venue: &'a str,
}

/// Packed 4bpp palette-indexed image (high nibble first, rows not padded)
pub struct Canvas<'a> {
    pub data: &'a mut [u8],
    pub width: u32,
    pub height: u32,
}

impl Canvas<'_> {
    /// Bytes needed for a `width` x `height` canvas
    pub const fn len(width: u32, height: u32) -> usize {
        (width as usize * height as usize).div_ceil(2)
    }

    #[inline]
    pub fn set(&mut self, x: u32, y: u32, color: u8) {
        let i = (y * self.width + x) as usize;
        let b = &mut self.data[i / 2];
        *b = if i % 2 == 0 {
            (*b & 0x0F) | (color << 4)
        } else {
            (*b & 0xF0) | color
        };
    }

    #[inline]
    pub fn get(&self, x: u32, y: u32) -> u8 {
        let i = (y * self.width + x) as usize;
        let b = self.data[i / 2];
        if i % 2 == 0 { b >> 4 } else { b & 0x0F }
    }
}

/// Decode a message stored on one line: `\n` is a line break and `\\` a backslash, and any
/// other backslash is kept. Cut to at most `max` characters.
pub fn unescape(value: &str, max: usize) -> String {
    let mut out = String::new();
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        let escaped = match (c, chars.peek()) {
            ('\\', Some('n')) => Some('\n'),
            ('\\', Some('\\')) => Some('\\'),
            _ => None,
        };
        if escaped.is_some() {
            chars.next();
        }
        out.push(escaped.unwrap_or(c));
    }
    out.chars().take(max).collect()
}

/// `text` with `?` in place of characters the font has no glyph for; line breaks are kept
pub fn replace_missing(font: &Font, text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\n' => c,
            _ if font.glyph(c) == GlyphId::NOTDEF => '?',
            _ => c,
        })
        .collect()
}

/// Whole pixels from the top of a line at `size` px down to its baseline
pub fn ascent(font: &Font, size: f32) -> f32 {
    let (ppem, ascender) = font.ppem(size);
    libm::roundf(ascender * ppem / font.font.units_per_em() as f32)
}

/// Call `glyph` with each glyph of `text` at `size` px and its pen offset, returning the width.
/// Advances include kerning and are whole pixels, so a glyph is drawn the same everywhere.
fn layout(font: &Font, text: &str, size: f32, mut glyph: impl FnMut(GlyphId, f32)) -> f32 {
    let (ppem, _) = font.ppem(size);
    let metrics = font.font.glyph_metrics().scaled_f32(ppem);
    let scale = ppem / font.font.units_per_em() as f32;
    let mut pen = 0.0;
    let mut ids = text.chars().map(|c| font.glyph(c)).peekable();
    while let Some(id) = ids.next() {
        glyph(id, pen);
        let kern = ids.peek().map_or(0, |&next| font.kern(id, next));
        pen += libm::roundf(metrics.h_advance(id) + kern as f32 * scale);
    }
    pen
}

/// Width of `text` at `size` px
pub fn text_width(font: &Font, text: &str, size: f32) -> f32 {
    layout(font, text, size, |_, _| {})
}

/// Draw `text` with its top at `y`, starting at `x`; both are snapped to whole pixels
pub fn draw_text(
    canvas: &mut Canvas,
    font: &Font,
    text: &str,
    size: f32,
    (x, y): (f32, f32),
    color: u8,
) {
    let scaler = scaler(font, size);
    let (x, baseline) = (
        libm::roundf(x) as i32,
        (libm::roundf(y) + ascent(font, size)) as i32,
    );
    let mut memory = Vec::new();
    layout(font, text, size, |id, pen| {
        let origin = (x.saturating_add(pen as i32), baseline);
        draw_glyph(canvas, &scaler, &mut memory, id, origin, color);
    });
}

/// Scaler hinting `font` at `size` px. Kept out of line, as is `draw_glyph`, so the stack each
/// needs is not held through the other.
#[inline(never)]
fn scaler(font: &Font, size: f32) -> ScalerFont {
    ScalerFont::hinted(
        font.font.clone(),
        font.ppem(size).0,
        HintOptions::interpreter().with_target(RasterTarget::Mono),
    )
}

/// Draw one glyph with its origin at column `x` and its baseline above row `baseline`.
/// `memory` is the hinting work area, on the heap to keep it off the stack.
#[inline(never)]
fn draw_glyph(
    canvas: &mut Canvas,
    scaler: &ScalerFont,
    memory: &mut Vec<u8>,
    id: GlyphId,
    (x, baseline): (i32, i32),
    color: u8,
) {
    let Some(glyph) = scaler.outline(id) else {
        return;
    };
    memory.clear();
    memory.resize(glyph.required_memory_size(), 0);
    let mut outline = Outline::default();
    let Ok(drawn) = glyph.draw(DrawMemory::Buffer(memory), &mut outline) else {
        return;
    };
    let (width, height) = (canvas.width as i32, canvas.height as i32);
    let clip = (
        x.saturating_neg()..width.saturating_sub(x),
        baseline.saturating_sub(height)..baseline,
    );
    outline.fill(drawn.dropout_control.is_enabled(), clip, |gx, gy| {
        canvas.set((x + gx) as u32, (baseline - 1 - gy) as u32, color);
    });
}

/// Draw `text` horizontally centered with its top at `y`
fn draw_text_centered(canvas: &mut Canvas, font: &Font, text: &str, size: f32, y: f32, color: u8) {
    let x = ((canvas.width as f32 - text_width(font, text, size)) / 2.0).max(0.0);
    draw_text(canvas, font, text, size, (x, y), color);
}

/// Largest size from `sizes` that fits `max_width` at `scale`, scaled, with the vertical offset
/// that centers it on the largest
fn fit(font: &Font, text: &str, max_width: f32, sizes: &[f32], scale: f32) -> (f32, u32) {
    let largest = sizes.first().copied().unwrap_or(20.0);
    let size = sizes
        .iter()
        .copied()
        .find(|&size| text_width(font, text, size * scale) <= max_width)
        .unwrap_or(sizes.last().copied().unwrap_or(largest));
    (size * scale, ((largest - size) / 2.0 * scale) as u32)
}

/// Render band name, date, and venue below `top`; black on light backgrounds, white on dark.
/// `scale` is the size of the text and its spacing relative to the full layouts.
pub fn render_concert_info(
    canvas: &mut Canvas,
    font: &Font,
    info: &ConcertInfo,
    top: u32,
    is_light_bg: bool,
    scale: f32,
) {
    let color = if is_light_bg { BLACK } else { WHITE };
    let max_width = canvas.width as f32 - 16.0 * scale;

    let (band_size, band_offset) = fit(font, info.band_name, max_width, BAND_SIZES, scale);
    let band_y = top + band_offset;
    draw_text_centered(
        canvas,
        font,
        info.band_name,
        band_size,
        band_y as f32,
        color,
    );

    let date_y = band_y + (band_size * 1.1) as u32;
    draw_text_centered(
        canvas,
        font,
        info.date,
        DATE_SIZE * scale,
        date_y as f32,
        color,
    );

    let (venue_size, _) = fit(font, info.venue, max_width, VENUE_SIZES, scale);
    draw_text_centered(
        canvas,
        font,
        info.venue,
        venue_size,
        (date_y + (28.0 * scale) as u32) as f32,
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unescape_breaks_and_backslashes() {
        assert_eq!(unescape("a\\nb", 200), "a\nb");
        assert_eq!(unescape("a\\\\nb", 200), "a\\nb");
        assert_eq!(unescape("a\\tb\\", 200), "a\\tb\\");
        assert_eq!(unescape("", 200), "");
    }

    #[test]
    fn unescape_cuts_after_decoding() {
        assert_eq!(unescape("ab\\ncd", 4), "ab\nc");
        assert_eq!(unescape("\u{e9}\u{e9}\u{e9}", 2), "\u{e9}\u{e9}");
        assert_eq!(unescape(&"x".repeat(300), 200).len(), 200);
    }

    #[test]
    fn replace_missing_keeps_known_glyphs() {
        let font = font();
        assert_eq!(replace_missing(&font, "Hi there!\n2nd"), "Hi there!\n2nd");
        assert_eq!(replace_missing(&font, "a\u{1f600}\tb"), "a??b");
    }
}
