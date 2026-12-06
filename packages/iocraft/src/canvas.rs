use crate::color::{color_output_disabled, csi, sgr, SgrColor};
use crate::style::{Color, Weight};
use std::{
    env,
    fmt::{self, Display},
    io::{self, Write},
    sync::{Arc, Once},
};
use taffy::{Point, Rect};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Debug, PartialEq)]
struct Character {
    value: String,
    style: CanvasTextStyle,
}

static mut HANDLES_VS16_INCORRECTLY: bool = false;
static INIT_HANDLES_VS16_INCORRECTLY: Once = Once::new();

// Some terminals incorrectly only advance the cursor one space for emoji with VS16, so we need to
// add whitespace to compensate.
//
// https://www.jeffquast.com/post/ucs-detect-test-results/
// https://darrenburns.net/posts/emoji-in-the-terminal/
//
// Windows and iTerm2 seem to do the right thing. We add exceptions below for the ones that don't.
// Hopefully one day we'll be able to remove this hack.
pub(crate) fn handles_vs16_incorrectly() -> bool {
    unsafe {
        INIT_HANDLES_VS16_INCORRECTLY.call_once(|| {
            HANDLES_VS16_INCORRECTLY = env::var("TERM_PROGRAM")
                .map(|s| s == "Apple_Terminal")
                .unwrap_or(false)
                || env::var("GNOME_TERMINAL_SCREEN").is_ok_and(|v| !v.is_empty())
        });
        HANDLES_VS16_INCORRECTLY
    }
}

impl Character {
    fn required_padding(&self, width: usize, compatibility: impl FnOnce() -> bool) -> usize {
        if width > 1 && self.value.contains('\u{fe0f}') && compatibility() {
            width - 1
        } else {
            0
        }
    }
}

/// Describes the style of text to be rendered via a [`Canvas`].
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CanvasTextStyle {
    /// The color of the text.
    pub color: Option<Color>,

    /// The weight of the text.
    pub weight: Weight,

    /// Whether the text is underlined.
    pub underline: bool,

    /// Whether the text is italicized.
    pub italic: bool,

    /// Whether the foreground and background colors should be inverted.
    pub invert: bool,
}

/// A single cell on a [`Canvas`], containing optional text and background color.
#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CanvasCell {
    /// The background color of this cell, if set.
    pub background_color: Option<Color>,
    /// The OSC 8 hyperlink target for this cell, if set.
    pub hyperlink: Option<Arc<str>>,
    character: Option<Character>,
}

impl CanvasCell {
    /// Returns the text content of this cell, or `None` if empty.
    pub fn text(&self) -> Option<&str> {
        self.character.as_ref().map(|ch| ch.value.as_str())
    }

    /// Returns the text style of this cell, or `None` if the cell is empty.
    pub fn text_style(&self) -> Option<&CanvasTextStyle> {
        self.character.as_ref().map(|ch| &ch.style)
    }

    /// Returns `true` if the cell has no content and no background color.
    pub fn is_empty(&self) -> bool {
        self.background_color.is_none() && self.character.is_none()
    }
}

/// `Canvas` is the medium that output is drawn to before being rendered to the terminal or other
/// destinations.
///
/// Typical use of the library doesn't require direct interaction with this struct. It is primarily useful for two cases:
///
/// - When implementing low-level components, you'll need to utilize the `Canvas` drawing methods.
/// - When implementing unit tests for components, you may want to render to a `Canvas` for inspection.
#[derive(Clone, PartialEq)]
pub struct Canvas {
    width: usize,
    cells: Vec<Vec<CanvasCell>>,
}

impl Canvas {
    /// Constructs a new canvas with the given dimensions.
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            cells: vec![vec![CanvasCell::default(); width]; height],
        }
    }

    /// Returns the width of the canvas.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Returns the height of the canvas.
    pub fn height(&self) -> usize {
        self.cells.len()
    }

    /// Returns a reference to the cell at the given position, or `None` if
    /// out of bounds.
    pub fn cell(&self, x: usize, y: usize) -> Option<&CanvasCell> {
        self.cells.get(y).and_then(|row| row.get(x))
    }

    /// Extracts plain text from a rectangular region of the canvas.
    ///
    /// Each row within the region produces one line in the result, separated
    /// by newlines. Trailing whitespace on each line is trimmed. Out-of-bounds
    /// coordinates are clamped silently.
    /// A character that crosses a horizontal edge is not included.
    pub fn get_text(&self, x: usize, y: usize, w: usize, h: usize) -> String {
        let mut lines = Vec::with_capacity(h);
        for offset in 0..h {
            let Some(row) = y.checked_add(offset).and_then(|row| self.cells.get(row)) else {
                lines.push(String::new());
                continue;
            };
            let start = x.min(row.len());
            let end = x.saturating_add(w).min(row.len());
            let slice = &row[start..end];
            let last_non_empty = slice.iter().rposition(|cell| cell.character.is_some());
            let trim_end = match last_non_empty {
                Some(i) => i + 1,
                None => {
                    lines.push(String::new());
                    continue;
                }
            };
            let mut s = String::with_capacity(trim_end);
            let mut col = 0;
            while col < trim_end {
                match slice[col].character.as_ref() {
                    Some(ch) => {
                        let width = ch.value.width().max(1);
                        if width > slice.len() - col {
                            break;
                        }
                        s.push_str(&ch.value);
                        col += width;
                    }
                    None => {
                        s.push(' ');
                        col += 1;
                    }
                }
            }
            s.truncate(s.trim_end().len());
            lines.push(s);
        }
        lines.join(
            "
",
        )
    }

    // Wide characters are only stored in their first cell, so when a cell is overwritten or
    // cleared, any earlier character extending into it must be removed as well.
    fn clear_overlapping_character(row: &mut [CanvasCell], x: usize) {
        if let Some(prev) = row[..x].iter().rposition(|cell| cell.character.is_some()) {
            let end = (prev + row[prev].character.as_ref().unwrap().value.width()).min(row.len());
            if end > x {
                row[prev].character = None;
                for cell in &mut row[prev..end] {
                    cell.hyperlink = None;
                }
            }
        }
    }

    fn clear_partial_glyphs(row: &mut [CanvasCell], start: usize, end: usize) {
        Self::clear_overlapping_character(row, start);
        if end < row.len() {
            Self::clear_overlapping_character(&mut row[start..], end - start);
        }
    }

    fn clear_text(&mut self, x: usize, y: usize, w: usize, h: usize) {
        for y in y..y + h {
            if let Some(row) = self.cells.get_mut(y) {
                let end = (x + w).min(row.len());
                if x >= end {
                    continue;
                }
                Self::clear_partial_glyphs(row, x, end);
                for cell in &mut row[x..end] {
                    cell.character = None;
                    cell.hyperlink = None;
                }
            }
        }
    }

    fn set_background_color(&mut self, x: usize, y: usize, w: usize, h: usize, color: Color) {
        for y in y..y + h {
            if let Some(row) = self.cells.get_mut(y) {
                for x in x..x + w {
                    if x < row.len() {
                        row[x].background_color = Some(color);
                    }
                }
            }
        }
    }

    fn set_hyperlink(&mut self, x: usize, y: usize, w: usize, h: usize, url: Option<Arc<str>>) {
        for y in y..y + h {
            if let Some(row) = self.cells.get_mut(y) {
                for x in x..x + w {
                    if x < row.len() {
                        row[x].hyperlink = url.clone();
                    }
                }
            }
        }
    }

    fn set_text_row(
        &mut self,
        mut x: isize,
        y: usize,
        text: &str,
        style: CanvasTextStyle,
        clip: std::ops::Range<isize>,
        hyperlink: Option<&Arc<str>>,
    ) {
        if x >= clip.end {
            return;
        }
        let row = &mut self.cells[y];
        let mut paint_character = |value: &str, width: usize| {
            if x >= clip.end {
                return false;
            }
            let width = width.max(1) as isize;
            if x >= clip.start && x + width <= clip.end {
                let start = x as usize;
                let end = start + width as usize;
                Self::clear_partial_glyphs(row, start, end);
                row[start].hyperlink = hyperlink.cloned();
                for cell in &mut row[start + 1..end] {
                    cell.character = None;
                    cell.hyperlink = hyperlink.cloned();
                }
                row[start].character = Some(Character {
                    value: value.to_owned(),
                    style,
                });
            }
            x += width;
            true
        };

        let mut graphemes = text.grapheme_indices(true);
        if let Some((mut start, first)) = graphemes.next() {
            let mut width = first.width();
            for (index, grapheme) in graphemes {
                let next_width = grapheme.width();
                if next_width > 0 {
                    if !paint_character(&text[start..index], width) {
                        return;
                    }
                    start = index;
                    width = next_width;
                }
            }
            paint_character(&text[start..], width);
        }
    }

    /// Gets a subview of the canvas for writing.
    pub fn subview_mut(
        &mut self,
        x: isize,
        y: isize,
        clip_x: isize,
        clip_y: isize,
        clip_width: usize,
        clip_height: usize,
    ) -> CanvasSubviewMut<'_> {
        self.subview_mut_with_clip(
            Point {
                x: x as i64,
                y: y as i64,
            },
            Rect {
                left: clip_x as i64,
                right: i64::try_from(clip_x as i128 + clip_width as i128).unwrap_or(i64::MAX),
                top: clip_y as i64,
                bottom: i64::try_from(clip_y as i128 + clip_height as i128).unwrap_or(i64::MAX),
            },
        )
    }

    pub(crate) fn subview_mut_with_clip(
        &mut self,
        origin: Point<i64>,
        clip: Rect<i64>,
    ) -> CanvasSubviewMut<'_> {
        CanvasSubviewMut {
            origin,
            clip,
            canvas: self,
        }
    }

    fn row(&self, y: usize) -> Option<&[CanvasCell]> {
        let row = self.cells.get(y)?;
        let last_non_empty = row.iter().rposition(|cell| !cell.is_empty());
        Some(&row[..last_non_empty.map_or(0, |i| i + 1)])
    }

    // Available to built-in backends for frame diffing. A build may select no
    // built-in backend, in which case this crate-private helper is unused.
    #[allow(dead_code)]
    pub(crate) fn row_eq(&self, other: &Self, y: usize) -> bool {
        self.width == other.width && self.row(y) == other.row(y)
    }

    fn write_hyperlink<W: Write>(w: &mut W, url: &str) -> io::Result<()> {
        w.write_all(b"\x1b]8;;")?;
        let mut start = 0;
        for (index, character) in url.char_indices() {
            if character.is_control() {
                w.write_all(&url.as_bytes()[start..index])?;
                let mut bytes = [0; 4];
                for byte in character.encode_utf8(&mut bytes).as_bytes() {
                    write!(w, "%{byte:02X}")?;
                }
                start = index + character.len_utf8();
            }
        }
        w.write_all(&url.as_bytes()[start..])?;
        w.write_all(b"\x1b\\")
    }

    /// Writes a single row.
    ///
    /// In ANSI mode the caller must ensure that SGR state is reset (e.g. via
    /// `CSI 0 m`) before invoking this method; the function does not emit a
    /// leading reset of its own. It always leaves SGR state reset on return,
    /// so consecutive calls (or any subsequent writer use) start from a clean
    /// state.
    fn write_row_impl<W: Write>(
        &self,
        y: usize,
        mut w: W,
        ansi: bool,
        color: bool,
    ) -> io::Result<()> {
        let row = self.row(y).unwrap_or(&[]);

        let mut background_color = None;
        let mut hyperlink: Option<Arc<str>> = None;
        let mut text_style = CanvasTextStyle::default();
        let mut col = 0;
        let mut did_clear_line = false;
        while col < row.len() {
            let cell = &row[col];
            let character_width = cell.character.as_ref().map_or(1, |c| c.value.width());

            if ansi {
                let mut needs_reset = false;
                if let Some(c) = &cell.character {
                    if c.style.weight != text_style.weight && text_style.weight != Weight::Normal {
                        needs_reset = true;
                    }
                    if !c.style.underline && text_style.underline {
                        needs_reset = true;
                    }
                    if !c.style.italic && text_style.italic {
                        needs_reset = true;
                    }
                    if !c.style.invert && text_style.invert {
                        needs_reset = true;
                    }
                } else if text_style.underline || text_style.invert {
                    needs_reset = true;
                }
                if needs_reset {
                    write!(w, csi!("0m"))?;
                    background_color = None;
                    text_style = CanvasTextStyle::default();
                }

                if let Some(c) = &cell.character {
                    if color && c.style.color != text_style.color {
                        write!(
                            w,
                            csi!("{}m"),
                            SgrColor::Foreground(c.style.color.unwrap_or(Color::Reset))
                        )?;
                    }

                    if c.style.weight != text_style.weight {
                        match c.style.weight {
                            Weight::Bold => write!(w, csi!("{}m"), sgr::BOLD)?,
                            Weight::Normal => {}
                            Weight::Light => write!(w, csi!("{}m"), sgr::DIM)?,
                        }
                    }

                    if c.style.underline && !text_style.underline {
                        write!(w, csi!("{}m"), sgr::UNDERLINED)?;
                    }

                    if c.style.italic && !text_style.italic {
                        write!(w, csi!("{}m"), sgr::ITALIC)?;
                    }

                    if c.style.invert && !text_style.invert {
                        write!(w, csi!("{}m"), sgr::REVERSE)?;
                    }

                    text_style = c.style;
                }
            }

            col += character_width.max(1);

            if ansi && col >= self.width {
                if hyperlink.is_some() {
                    write!(w, "\x1b]8;;\x1b\\")?; // close any open OSC 8 link
                    hyperlink = None;
                }
                if background_color.is_some() {
                    write!(w, csi!("{}m"), SgrColor::Background(Color::Reset))?;
                    background_color = None;
                }

                write!(w, csi!("K"))?;
                did_clear_line = true;
            }

            if color && cell.background_color != background_color {
                write!(
                    w,
                    csi!("{}m"),
                    SgrColor::Background(cell.background_color.unwrap_or(Color::Reset))
                )?;
                background_color = cell.background_color;
            }

            if ansi && cell.hyperlink != hyperlink {
                // OSC 8: close the previous link, then open the new one (if any).
                match &cell.hyperlink {
                    Some(url) => Self::write_hyperlink(&mut w, url)?,
                    None => write!(w, "\x1b]8;;\x1b\\")?,
                }
                hyperlink = cell.hyperlink.clone();
            }

            if let Some(c) = &cell.character {
                if character_width == 0 {
                    w.write_all(b" ")?;
                }
                w.write_all(c.value.as_bytes())?;
                for _ in 0..c.required_padding(character_width, handles_vs16_incorrectly) {
                    w.write_all(b" ")?;
                }
            } else {
                w.write_all(b" ")?;
            }
        }
        if ansi {
            if hyperlink.is_some() {
                write!(w, "\x1b]8;;\x1b\\")?; // close any open OSC 8 link
            }
            if background_color.is_some() {
                write!(w, csi!("{}m"), SgrColor::Background(Color::Reset))?;
            }
            if !did_clear_line {
                write!(w, csi!("K"))?;
            }
            write!(w, csi!("0m"))?;
        }
        Ok(())
    }

    /// Writes a single row's ANSI representation without a trailing newline.
    ///
    /// The caller must ensure SGR state is reset before this is called (the
    /// terminal's default state qualifies). The function leaves SGR state
    /// reset on return, so a sequence of calls — separated only by cursor
    /// movement — will each start from a clean state.
    #[allow(dead_code)]
    pub(crate) fn write_ansi_row_without_newline<W: Write>(
        &self,
        y: usize,
        w: W,
    ) -> io::Result<()> {
        self.write_row_impl(y, w, true, !color_output_disabled())
    }

    fn write_impl<W: Write>(
        &self,
        mut w: W,
        ansi: bool,
        omit_final_newline: bool,
    ) -> io::Result<()> {
        if ansi {
            // Seed clean SGR state for the first row. Subsequent rows rely on
            // the trailing reset of the previous row.
            write!(w, csi!("0m"))?;
        }
        let color = ansi && !color_output_disabled();
        for y in 0..self.cells.len() {
            self.write_row_impl(y, &mut w, ansi, color)?;
            let is_final_line = y == self.cells.len() - 1;
            if !omit_final_newline || !is_final_line {
                if ansi {
                    // add a carriage return in case we're in raw mode
                    w.write_all(b"\r\n")?;
                } else {
                    w.write_all(b"\n")?;
                }
            }
        }
        w.flush()?;
        Ok(())
    }

    /// Writes the canvas to the given writer with ANSI escape codes.
    pub fn write_ansi<W: Write>(&self, w: W) -> io::Result<()> {
        self.write_impl(w, true, false)
    }

    #[allow(dead_code)]
    pub(crate) fn write_ansi_without_final_newline<W: Write>(&self, w: W) -> io::Result<()> {
        self.write_impl(w, true, true)
    }

    /// Writes the canvas to the given writer as unstyled text, without ANSI escape codes.
    pub fn write<W: Write>(&self, w: W) -> io::Result<()> {
        self.write_impl(w, false, false)
    }
}

impl Display for Canvas {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut buf = Vec::with_capacity(self.width * self.cells.len());
        self.write(&mut buf).unwrap();
        f.write_str(&String::from_utf8_lossy(&buf))?;
        Ok(())
    }
}

/// Represents a writeable region of a [`Canvas`]. All coordinates provided to functions of this
/// type are relative to the region's top-left corner.
pub struct CanvasSubviewMut<'a> {
    origin: Point<i64>,
    clip: Rect<i64>,
    canvas: &'a mut Canvas,
}

impl CanvasSubviewMut<'_> {
    // Widen before adding: a valid clipped region need not fit in isize.
    fn clipped_rect(&self, x: isize, y: isize, w: usize, h: usize) -> (usize, usize, usize, usize) {
        let left = i128::from(self.origin.x) + x as i128;
        let top = i128::from(self.origin.y) + y as i128;
        let width = self.canvas.width() as i128;
        let height = self.canvas.height() as i128;
        let start_x = left.max(i128::from(self.clip.left)).clamp(0, width);
        let start_y = top.max(i128::from(self.clip.top)).clamp(0, height);
        let end_x = (left + w as i128)
            .min(i128::from(self.clip.right))
            .clamp(start_x, width);
        let end_y = (top + h as i128)
            .min(i128::from(self.clip.bottom))
            .clamp(start_y, height);
        (
            start_x as usize,
            start_y as usize,
            (end_x - start_x) as usize,
            (end_y - start_y) as usize,
        )
    }

    /// Returns a reference to a cell at the given **relative** subview position.
    ///
    /// Returns `None` if the resulting absolute position is out of bounds or
    /// outside the clip region.
    pub fn cell(&self, x: isize, y: isize) -> Option<&CanvasCell> {
        let (x, y, w, h) = self.clipped_rect(x, y, 1, 1);
        if w == 0 || h == 0 {
            return None;
        }
        self.canvas.cell(x, y)
    }

    /// Extracts plain text from a rectangular region using **relative** subview
    /// coordinates. The region is clamped to the clip bounds.
    pub fn get_text(&self, x: isize, y: isize, w: usize, h: usize) -> String {
        let (x, y, w, h) = self.clipped_rect(x, y, w, h);
        self.canvas.get_text(x, y, w, h)
    }

    /// Fills the region with the given color.
    pub fn set_background_color(&mut self, x: isize, y: isize, w: usize, h: usize, color: Color) {
        let (x, y, w, h) = self.clipped_rect(x, y, w, h);
        self.canvas.set_background_color(x, y, w, h, color);
    }

    /// Sets the OSC 8 hyperlink for a rectangular region.
    /// Control characters in the target are percent-encoded when written as ANSI.
    pub fn set_hyperlink(&mut self, x: isize, y: isize, w: usize, h: usize, url: Option<Arc<str>>) {
        let (x, y, w, h) = self.clipped_rect(x, y, w, h);
        self.canvas.set_hyperlink(x, y, w, h, url);
    }

    /// Removes text and hyperlinks from the region, leaving its background intact.
    pub fn clear_text(&mut self, x: isize, y: isize, w: usize, h: usize) {
        let (x, y, w, h) = self.clipped_rect(x, y, w, h);
        self.canvas.clear_text(x, y, w, h);
    }

    /// Writes text to the region.
    ///
    /// Characters that don't fully fit within the region are not written.
    pub fn set_text(&mut self, x: isize, y: isize, text: &str, style: CanvasTextStyle) {
        self.set_text_with_hyperlink(x, y, text, style, None);
    }

    pub(crate) fn set_text_with_hyperlink(
        &mut self,
        x: isize,
        y: isize,
        text: &str,
        style: CanvasTextStyle,
        hyperlink: Option<&Arc<str>>,
    ) {
        let Ok(x) = isize::try_from(i128::from(self.origin.x) + x as i128) else {
            return;
        };
        let min_x = self.clip.left.max(0);
        let max_x = self.clip.right.min(self.canvas.width() as i64);
        let min_y = i128::from(self.clip.top.max(0));
        let max_y = i128::from(self.clip.bottom).min(self.canvas.height() as i128);
        if max_x <= min_x || max_y <= min_y {
            return;
        }
        let columns = min_x as isize..max_x as isize;
        let start_y = i128::from(self.origin.y) + y as i128;
        for (offset, line) in text.lines().enumerate() {
            let y = start_y + offset as i128;
            if y >= max_y {
                break;
            }
            if y >= min_y {
                self.canvas
                    .set_text_row(x, y as usize, line, style, columns.clone(), hyperlink);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::*;

    #[test]
    fn test_canvas_keeps_extended_graphemes_with_their_following_text() {
        for text in ["👩‍💻x", "👩🏽x"] {
            let mut canvas = Canvas::new(3, 1);
            canvas
                .subview_mut(0, 0, 0, 0, 3, 1)
                .set_text(0, 0, text, CanvasTextStyle::default());
            assert_eq!(canvas.to_string(), format!("{text}\n"));
        }
    }

    #[test]
    fn test_canvas_keeps_zero_width_suffixes_in_their_character_group() {
        for (width, text, expected) in [
            (2, "a\u{200b}b", "a\u{200b}b\n"),
            (1, "a\u{200b}b", "a\u{200b}\n"),
            (2, "界\u{200b}x", "界\u{200b}\n"),
            (2, "a\u{200b}\u{2060}b", "a\u{200b}\u{2060}b\n"),
            (2, "\u{200b}b", " \u{200b}b\n"),
        ] {
            let mut canvas = Canvas::new(width, 1);
            canvas.subview_mut(0, 0, 0, 0, width, 1).set_text(
                0,
                0,
                text,
                CanvasTextStyle::default(),
            );
            assert_eq!(canvas.to_string(), expected, "width {width}, text {text:?}");
        }
    }

    #[test]
    fn test_leading_combining_mark_does_not_join_sibling_text() {
        let canvas = element! {
            View {
                Text(color: Color::Red, content: "e")
                Text(color: Color::Blue, content: "\u{301}x")
            }
        }
        .render(None);
        assert_eq!(canvas.cell(0, 0).unwrap().text(), Some("e"));
        assert_eq!(
            canvas.cell(0, 0).unwrap().text_style().unwrap().color,
            Some(Color::Red),
        );
    }

    #[test]
    fn test_canvas_clips_an_entire_regional_indicator_pair() {
        let mut canvas = Canvas::new(1, 1);
        canvas
            .subview_mut(0, 0, 0, 0, 1, 1)
            .set_text(0, 0, "🇷🇺", CanvasTextStyle::default());
        assert_eq!(canvas.to_string(), "\n");
    }

    #[test]
    fn test_required_padding_zero_width_compatibility() {
        // Force the compatibility branch without mutating cached process environment.
        for (value, compatibility, expected) in [
            ("\u{fe0f}", true, 0),
            ("❤\u{fe0f}", true, 1),
            ("❤\u{fe0f}", false, 0),
            ("界", true, 0),
        ] {
            let character = Character {
                value: value.into(),
                style: CanvasTextStyle::default(),
            };
            assert_eq!(
                character.required_padding(character.value.width(), || compatibility),
                expected,
                "{value:?}, compatibility={compatibility}",
            );
        }
    }

    #[test]
    fn test_canvas_background_color() {
        let mut canvas = Canvas::new(6, 3);
        assert_eq!(canvas.width(), 6);
        assert_eq!(canvas.height(), 3);

        canvas
            .subview_mut(2, 0, 2, 0, 3, 2)
            .set_background_color(0, 0, 5, 5, Color::Red);

        let mut actual = Vec::new();
        canvas.write_ansi(&mut actual).unwrap();

        let mut expected = Vec::new();
        // row 0
        write!(expected, csi!("0m")).unwrap();
        write!(expected, "  ").unwrap();
        write!(expected, csi!("{}m"), SgrColor::Background(Color::Red)).unwrap();
        write!(expected, "   ").unwrap();
        write!(expected, csi!("{}m"), SgrColor::Background(Color::Reset)).unwrap();
        write!(expected, csi!("K")).unwrap();
        write!(expected, csi!("0m")).unwrap();
        write!(expected, "\r\n").unwrap();
        // row 1
        write!(expected, "  ").unwrap();
        write!(expected, csi!("{}m"), SgrColor::Background(Color::Red)).unwrap();
        write!(expected, "   ").unwrap();
        write!(expected, csi!("{}m"), SgrColor::Background(Color::Reset)).unwrap();
        write!(expected, csi!("K")).unwrap();
        write!(expected, csi!("0m")).unwrap();
        write!(expected, "\r\n").unwrap();
        // row 2
        write!(expected, csi!("K")).unwrap();
        write!(expected, csi!("0m")).unwrap();
        write!(expected, "\r\n").unwrap();

        assert_eq!(actual, expected);
    }

    #[test]
    fn test_canvas_hyperlink() {
        let mut canvas = Canvas::new(5, 1);
        let url: Arc<str> = Arc::from("http://x");
        {
            let mut sub = canvas.subview_mut(0, 0, 0, 0, 5, 1);
            sub.set_text(0, 0, "link", CanvasTextStyle::default());
            sub.set_hyperlink(0, 0, 4, 1, Some(url.clone()));
        }

        let mut actual = Vec::new();
        canvas.write_ansi(&mut actual).unwrap();

        let mut expected = Vec::new();
        write!(expected, csi!("0m")).unwrap();
        // OSC 8 open, the linked text, then OSC 8 close before clearing the row.
        write!(expected, "\x1b]8;;{url}\x1b\\").unwrap();
        write!(expected, "link").unwrap();
        write!(expected, "\x1b]8;;\x1b\\").unwrap();
        write!(expected, csi!("K")).unwrap();
        write!(expected, csi!("0m")).unwrap();
        write!(expected, "\r\n").unwrap();

        assert_eq!(actual, expected);
    }

    #[test]
    fn test_canvas_full_background_color() {
        let mut canvas = Canvas::new(6, 3);
        assert_eq!(canvas.width(), 6);
        assert_eq!(canvas.height(), 3);

        canvas
            .subview_mut(0, 0, 0, 0, 6, 6)
            .set_background_color(0, 0, 6, 6, Color::Red);

        let mut actual = Vec::new();
        canvas.write_ansi(&mut actual).unwrap();

        // the important thing here is that the background color is reset before each line is
        // cleared and before each newline
        // see: https://github.com/ccbrown/iocraft/issues/142

        let mut expected = Vec::new();

        // line 1
        write!(expected, csi!("0m")).unwrap();
        write!(expected, csi!("{}m"), SgrColor::Background(Color::Red)).unwrap();
        write!(expected, "     ").unwrap();
        write!(expected, csi!("{}m"), SgrColor::Background(Color::Reset)).unwrap();
        write!(expected, csi!("K")).unwrap();
        write!(expected, csi!("{}m"), SgrColor::Background(Color::Red)).unwrap();
        write!(expected, " ").unwrap();
        write!(expected, csi!("{}m"), SgrColor::Background(Color::Reset)).unwrap();
        write!(expected, csi!("0m")).unwrap();
        write!(expected, "\r\n").unwrap();

        // line 2
        write!(expected, csi!("{}m"), SgrColor::Background(Color::Red)).unwrap();
        write!(expected, "     ").unwrap();
        write!(expected, csi!("{}m"), SgrColor::Background(Color::Reset)).unwrap();
        write!(expected, csi!("K")).unwrap();
        write!(expected, csi!("{}m"), SgrColor::Background(Color::Red)).unwrap();
        write!(expected, " ").unwrap();
        write!(expected, csi!("{}m"), SgrColor::Background(Color::Reset)).unwrap();
        write!(expected, csi!("0m")).unwrap();
        write!(expected, "\r\n").unwrap();

        // line 3
        write!(expected, csi!("{}m"), SgrColor::Background(Color::Red)).unwrap();
        write!(expected, "     ").unwrap();
        write!(expected, csi!("{}m"), SgrColor::Background(Color::Reset)).unwrap();
        write!(expected, csi!("K")).unwrap();
        write!(expected, csi!("{}m"), SgrColor::Background(Color::Red)).unwrap();
        write!(expected, " ").unwrap();
        write!(expected, csi!("{}m"), SgrColor::Background(Color::Reset)).unwrap();
        write!(expected, csi!("0m")).unwrap();
        write!(expected, "\r\n").unwrap();

        assert_eq!(actual, expected);
    }

    #[test]
    fn test_canvas_weight_transitions_clear_previous_intensity() {
        let mut canvas = Canvas::new(3, 1);
        for (x, weight, text) in [
            (0, Weight::Bold, "B"),
            (1, Weight::Light, "L"),
            (2, Weight::Bold, "B"),
        ] {
            canvas.subview_mut(0, 0, 0, 0, 3, 1).set_text(
                x,
                0,
                text,
                CanvasTextStyle {
                    weight,
                    ..Default::default()
                },
            );
        }
        let mut bytes = Vec::new();
        canvas.write_ansi(&mut bytes).unwrap();
        let output = String::from_utf8(bytes).unwrap();
        let tokens = regex::Regex::new(r"\x1b\[([0-9;]*)m|([BL])").unwrap();
        let (mut bold, mut faint) = (false, false);
        let mut cells = Vec::new();
        for token in tokens.captures_iter(&output) {
            if let Some(parameters) = token.get(1) {
                for parameter in parameters.as_str().split(';') {
                    let code = parameter.parse::<u16>().ok();
                    let reset = parameter.is_empty() || matches!(code, Some(0 | 22));
                    bold = !reset && (bold || code == Some(1));
                    faint = !reset && (faint || code == Some(2));
                }
            } else {
                cells.push((token[2].as_bytes()[0], bold, faint));
            }
        }
        assert_eq!(
            cells,
            vec![
                (b'B', true, false),
                (b'L', false, true),
                (b'B', true, false)
            ]
        );
    }

    #[test]
    fn test_canvas_keeps_bold_across_suppressed_color_changes() {
        let mut canvas = Canvas::new(4, 1);
        let mut view = canvas.subview_mut(0, 0, 0, 0, 4, 1);
        let mut style = CanvasTextStyle {
            weight: Weight::Bold,
            color: Some(Color::Red),
            ..Default::default()
        };
        view.set_text(0, 0, "A", style);
        style.color = Some(Color::Green);
        view.set_text(1, 0, "B", style);

        let mut output = Vec::new();
        canvas.write_row_impl(0, &mut output, true, false).unwrap();
        let mut vt = avt::Vt::new(4, 1);
        vt.feed_str(std::str::from_utf8(&output).unwrap());
        let line = vt.line(0);
        assert_eq!(line.text(), "AB  ");
        for cell in &line.cells()[..2] {
            assert!(cell.pen().is_bold());
            assert_eq!(cell.pen().foreground(), None);
        }
    }

    #[test]
    fn test_canvas_text_styles() {
        let mut canvas = Canvas::new(100, 1);

        canvas
            .subview_mut(0, 0, 0, 0, 1, 1)
            .set_text(0, 0, ".", CanvasTextStyle::default());
        canvas.subview_mut(1, 0, 1, 0, 1, 1).set_text(
            0,
            0,
            ".",
            CanvasTextStyle {
                color: Some(Color::Red),
                weight: Weight::Bold,
                underline: true,
                ..Default::default()
            },
        );
        canvas.subview_mut(2, 0, 2, 0, 1, 1).set_text(
            0,
            0,
            ".",
            CanvasTextStyle {
                color: Some(Color::Red),
                weight: Weight::Bold,
                italic: true,
                ..Default::default()
            },
        );
        canvas.subview_mut(3, 0, 3, 0, 1, 1).set_text(
            0,
            0,
            ".",
            CanvasTextStyle {
                color: Some(Color::Red),
                weight: Weight::Bold,
                ..Default::default()
            },
        );
        canvas.subview_mut(4, 0, 4, 0, 1, 1).set_text(
            0,
            0,
            ".",
            CanvasTextStyle {
                color: Some(Color::Red),
                weight: Weight::Light,
                ..Default::default()
            },
        );
        canvas.subview_mut(5, 0, 5, 0, 1, 1).set_text(
            0,
            0,
            ".",
            CanvasTextStyle {
                color: Some(Color::Red),
                ..Default::default()
            },
        );
        canvas.subview_mut(6, 0, 6, 0, 1, 1).set_text(
            0,
            0,
            ".",
            CanvasTextStyle {
                color: Some(Color::Green),
                ..Default::default()
            },
        );
        canvas.subview_mut(7, 0, 7, 0, 1, 1).set_text(
            0,
            0,
            ".",
            CanvasTextStyle {
                color: Some(Color::Green),
                invert: true,
                ..Default::default()
            },
        );
        canvas.subview_mut(8, 0, 8, 0, 1, 1).set_text(
            0,
            0,
            ".",
            CanvasTextStyle {
                color: Some(Color::Green),
                ..Default::default()
            },
        );

        let mut actual = Vec::new();
        canvas.write_ansi(&mut actual).unwrap();

        let mut vt = avt::Vt::new(100, 2);
        vt.feed_str(std::str::from_utf8(&actual).unwrap());
        let line = vt.line(0);
        for (i, (color, weight, underline, italic, invert)) in [
            (None, Weight::Normal, false, false, false),
            (Some(9), Weight::Bold, true, false, false),
            (Some(9), Weight::Bold, false, true, false),
            (Some(9), Weight::Bold, false, false, false),
            (Some(9), Weight::Light, false, false, false),
            (Some(9), Weight::Normal, false, false, false),
            (Some(10), Weight::Normal, false, false, false),
            (Some(10), Weight::Normal, false, false, true),
            (Some(10), Weight::Normal, false, false, false),
        ]
        .into_iter()
        .enumerate()
        {
            let pen = line.cells()[i].pen();
            assert_eq!(pen.foreground(), color.map(avt::Color::Indexed), "{i}");
            assert_eq!(pen.is_bold(), weight == Weight::Bold, "{i}");
            assert_eq!(pen.is_faint(), weight == Weight::Light, "{i}");
            assert_eq!(pen.is_underline(), underline, "{i}");
            assert_eq!(pen.is_italic(), italic, "{i}");
            assert_eq!(pen.is_inverse(), invert, "{i}");
        }
    }

    #[test]
    fn test_canvas_text_clipping() {
        let mut canvas = Canvas::new(10, 5);
        assert_eq!(canvas.width(), 10);
        assert_eq!(canvas.height(), 5);

        canvas.subview_mut(2, 2, 2, 2, 4, 2).set_text(
            -2,
            -1,
            "line 1\nline 2\nline 3\nline 4",
            CanvasTextStyle::default(),
        );

        let actual = canvas.to_string();
        assert_eq!(actual, "\n\n  ne 2\n  ne 3\n\n");
    }

    #[test]
    fn test_canvas_wide_text_clipping_preserves_right_sibling() {
        let mut canvas = Canvas::new(3, 1);
        canvas
            .subview_mut(0, 0, 0, 0, 1, 1)
            .set_text(0, 0, "界", CanvasTextStyle::default());
        canvas
            .subview_mut(1, 0, 1, 0, 1, 1)
            .set_text(0, 0, "R", CanvasTextStyle::default());

        assert_eq!(canvas.to_string(), " R\n");
    }

    #[test]
    fn test_canvas_wide_text_clipping_preserves_left_coordinates() {
        let mut canvas = Canvas::new(3, 1);
        canvas
            .subview_mut(0, 0, 0, 0, 3, 1)
            .set_text(-1, 0, "界R", CanvasTextStyle::default());

        assert_eq!(canvas.to_string(), " R\n");
    }

    #[test]
    fn test_canvas_text_clipping_keeps_combining_suffix() {
        let mut canvas = Canvas::new(1, 1);
        canvas.subview_mut(0, 0, 0, 0, 1, 1).set_text(
            0,
            0,
            "e\u{301}X",
            CanvasTextStyle::default(),
        );

        assert_eq!(canvas.to_string(), "e\u{301}\n");
    }

    #[test]
    fn test_canvas_write_over_partial_character() {
        let mut canvas = Canvas::new(10, 1);

        canvas.subview_mut(0, 0, 0, 0, 10, 1).set_text(
            0,
            0,
            "一二三四五",
            CanvasTextStyle::default(),
        );

        // This "x" should overwrite the "三" character, but leave the others intact.
        canvas
            .subview_mut(5, 0, 5, 0, 5, 1)
            .set_text(0, 0, "x", CanvasTextStyle::default());

        assert_eq!(canvas.to_string(), "一二 x四五\n");
    }

    #[test]
    fn test_canvas_text_clearing() {
        let mut canvas = Canvas::new(10, 1);
        canvas
            .subview_mut(0, 0, 0, 0, 10, 1)
            .set_text(0, 0, "hello!", CanvasTextStyle::default());
        assert_eq!(canvas.to_string(), "hello!\n");

        canvas.subview_mut(0, 0, 0, 0, 10, 1).clear_text(0, 0, 3, 1);
        assert_eq!(canvas.to_string(), "   lo!\n");
    }

    #[test]
    fn test_canvas_clear_partial_character() {
        let mut canvas = Canvas::new(10, 1);

        canvas.subview_mut(0, 0, 0, 0, 10, 1).set_text(
            0,
            0,
            "一二三四五",
            CanvasTextStyle::default(),
        );

        // Clearing the second half of "三" should remove it, but leave the others intact.
        canvas.subview_mut(0, 0, 0, 0, 10, 1).clear_text(5, 0, 1, 1);

        assert_eq!(canvas.to_string(), "一二  四五\n");
    }

    #[test]
    fn test_write_ansi_without_final_newline() {
        let mut canvas = Canvas::new(10, 3);

        canvas
            .subview_mut(0, 0, 0, 0, 10, 3)
            .set_text(0, 0, "hello!", CanvasTextStyle::default());

        let mut actual = Vec::new();
        canvas
            .write_ansi_without_final_newline(&mut actual)
            .unwrap();

        let mut expected = Vec::new();
        // row 0
        write!(expected, csi!("0m")).unwrap();
        write!(expected, "hello!").unwrap();
        write!(expected, csi!("K")).unwrap();
        write!(expected, csi!("0m")).unwrap();
        write!(expected, "\r\n").unwrap();
        // row 1
        write!(expected, csi!("K")).unwrap();
        write!(expected, csi!("0m")).unwrap();
        write!(expected, "\r\n").unwrap();
        // row 2 (final, no newline)
        write!(expected, csi!("K")).unwrap();
        write!(expected, csi!("0m")).unwrap();

        assert_eq!(actual, expected);
    }

    #[test]
    fn test_zero_width_character_reserves_its_column() {
        let mut canvas = Canvas::new(4, 1);
        canvas.subview_mut(0, 0, 0, 0, 4, 1).set_text(
            0,
            0,
            "\u{fe0f}X",
            CanvasTextStyle::default(),
        );
        assert_eq!(canvas.to_string(), " \u{fe0f}X\n");

        let mut output = Vec::new();
        canvas
            .write_ansi_without_final_newline(&mut output)
            .unwrap();
        assert!(std::str::from_utf8(&output).unwrap().contains(" \u{fe0f}X"));
    }

    #[test]
    fn test_ansi_erase_for_full_rows() {
        let mut canvas = Canvas::new(10, 1);

        canvas.subview_mut(0, 0, 0, 0, 10, 1).set_text(
            0,
            0,
            "1234512345",
            CanvasTextStyle::default(),
        );

        let mut actual = Vec::new();
        canvas.write_ansi(&mut actual).unwrap();

        let mut expected = Vec::new();
        write!(expected, csi!("0m")).unwrap();
        write!(expected, "123451234").unwrap();
        write!(expected, csi!("K")).unwrap();
        write!(expected, "5").unwrap();
        write!(expected, csi!("0m")).unwrap();
        write!(expected, "\r\n").unwrap();

        assert_eq!(actual, expected);
    }

    #[test]
    fn test_cell_read() {
        let mut canvas = Canvas::new(10, 3);
        canvas
            .subview_mut(0, 0, 0, 0, 10, 3)
            .set_text(0, 0, "hello", CanvasTextStyle::default());
        assert_eq!(canvas.cell(0, 0).and_then(|c| c.text()), Some("h"));
        assert_eq!(canvas.cell(4, 0).and_then(|c| c.text()), Some("o"));
        assert_eq!(canvas.cell(5, 0).and_then(|c| c.text()), None);
        assert_eq!(canvas.cell(99, 99), None);
    }

    #[test]
    fn test_get_text_single_row() {
        let mut canvas = Canvas::new(10, 3);
        let mut sv = canvas.subview_mut(0, 0, 0, 0, 10, 3);
        sv.set_text(0, 0, "hello", CanvasTextStyle::default());
        sv.set_text(2, 1, "ab", CanvasTextStyle::default());
        assert_eq!(canvas.get_text(0, 0, 10, 1), "hello");
        assert_eq!(canvas.get_text(0, 1, 10, 1), "  ab");
        assert_eq!(canvas.get_text(0, 2, 10, 1), "");
    }

    #[test]
    fn test_get_text_wide_character_columns() {
        let mut canvas = Canvas::new(10, 2);
        let mut sv = canvas.subview_mut(0, 0, 0, 0, 10, 2);
        sv.set_text(0, 0, "界a🙂b", CanvasTextStyle::default());
        sv.set_text(0, 1, "a\u{301}", CanvasTextStyle::default());
        sv.set_text(2, 1, "界b", CanvasTextStyle::default());

        assert_eq!(canvas.get_text(0, 0, 10, 1), "界a🙂b");
        assert_eq!(canvas.get_text(1, 0, 5, 1), " a🙂b");
        assert_eq!(canvas.get_text(2, 0, 2, 1), "a");
        assert_eq!(canvas.get_text(2, 0, 3, 1), "a🙂");
        assert_eq!(canvas.get_text(0, 1, 10, 1), "a\u{301} 界b");

        let sv = canvas.subview_mut(2, 0, 0, 0, 10, 2);
        assert_eq!(sv.get_text(0, 0, 4, 1), "a🙂b");
    }

    #[test]
    fn test_get_text_multi_row() {
        let mut canvas = Canvas::new(10, 3);
        let mut sv = canvas.subview_mut(0, 0, 0, 0, 10, 3);
        sv.set_text(0, 0, "line one", CanvasTextStyle::default());
        sv.set_text(0, 1, "line two", CanvasTextStyle::default());
        assert_eq!(
            canvas.get_text(0, 0, 10, 3),
            "line one
line two
"
        );
    }

    #[test]
    fn test_get_text_partial_row() {
        let mut canvas = Canvas::new(10, 1);
        canvas
            .subview_mut(0, 0, 0, 0, 10, 1)
            .set_text(0, 0, "abcdef", CanvasTextStyle::default());
        assert_eq!(canvas.get_text(2, 0, 3, 1), "cde");
    }

    #[test]
    fn test_cell_text_style() {
        let mut canvas = Canvas::new(10, 1);
        let style = CanvasTextStyle {
            weight: Weight::Bold,
            invert: true,
            ..Default::default()
        };
        canvas
            .subview_mut(0, 0, 0, 0, 10, 1)
            .set_text(0, 0, "hi", style);
        let cell = canvas.cell(0, 0).unwrap();
        let ts = cell.text_style().unwrap();
        assert_eq!(ts.weight, Weight::Bold);
        assert!(ts.invert);
        // Empty cell returns None.
        assert!(canvas.cell(5, 0).unwrap().text_style().is_none());
    }

    #[test]
    fn test_cell_is_empty() {
        let mut canvas = Canvas::new(5, 1);
        assert!(canvas.cell(0, 0).unwrap().is_empty());
        canvas
            .subview_mut(0, 0, 0, 0, 5, 1)
            .set_text(0, 0, "a", CanvasTextStyle::default());
        assert!(!canvas.cell(0, 0).unwrap().is_empty());
    }

    #[test]
    fn test_subview_with_a_wide_origin_and_empty_clip() {
        let mut canvas = Canvas::new(4, 2);
        let origin = Point { x: 0, y: -80_000 };
        canvas
            .subview_mut_with_clip(
                origin,
                Rect {
                    left: 1,
                    right: 3,
                    top: 1,
                    bottom: 2,
                },
            )
            .set_text(0, 80_001, "abcd", CanvasTextStyle::default());
        canvas
            .subview_mut_with_clip(
                origin,
                Rect {
                    left: 3,
                    right: 1,
                    top: 1,
                    bottom: 2,
                },
            )
            .set_text(0, 80_001, "wxyz", CanvasTextStyle::default());
        assert_eq!(canvas.to_string(), "\n bc\n");
    }

    #[test]
    fn test_subview_cell_relative_coords() {
        let mut canvas = Canvas::new(10, 5);
        // Subview at offset (2, 1) with clip matching subview area
        let mut sv = canvas.subview_mut(2, 1, 2, 1, 6, 3);
        sv.set_text(0, 0, "abc", CanvasTextStyle::default());
        // Read back via subview using relative coordinates
        assert_eq!(sv.cell(0, 0).and_then(|c| c.text()), Some("a"));
        assert_eq!(sv.cell(2, 0).and_then(|c| c.text()), Some("c"));
        // Out of clip bounds → None
        assert_eq!(sv.cell(-1, 0), None);
        assert_eq!(sv.cell(6, 0), None);
        assert_eq!(sv.cell(0, -1), None);
        assert_eq!(sv.cell(0, 3), None);
    }

    #[test]
    fn test_subview_get_text_relative_coords() {
        let mut canvas = Canvas::new(10, 5);
        let mut sv = canvas.subview_mut(2, 1, 2, 1, 6, 3);
        sv.set_text(0, 0, "hello", CanvasTextStyle::default());
        sv.set_text(0, 1, "world", CanvasTextStyle::default());
        // Read back relative to subview origin
        assert_eq!(sv.get_text(0, 0, 6, 1), "hello");
        assert_eq!(sv.get_text(0, 0, 6, 2), "hello\nworld");
    }

    #[test]
    fn test_row_eq_same_content() {
        let mut a = Canvas::new(10, 2);
        let mut b = Canvas::new(10, 2);
        a.subview_mut(0, 0, 0, 0, 10, 2)
            .set_text(0, 0, "hello", CanvasTextStyle::default());
        b.subview_mut(0, 0, 0, 0, 10, 2)
            .set_text(0, 0, "hello", CanvasTextStyle::default());

        assert!(a.row_eq(&b, 0));
        assert!(a.row_eq(&b, 1));
    }

    #[test]
    fn test_row_eq_different_content() {
        let mut a = Canvas::new(10, 1);
        let mut b = Canvas::new(10, 1);
        a.subview_mut(0, 0, 0, 0, 10, 1)
            .set_text(0, 0, "hello", CanvasTextStyle::default());
        b.subview_mut(0, 0, 0, 0, 10, 1)
            .set_text(0, 0, "world", CanvasTextStyle::default());

        assert!(!a.row_eq(&b, 0));
    }

    #[test]
    fn test_row_eq_different_widths() {
        let mut a = Canvas::new(10, 1);
        let mut b = Canvas::new(20, 1);
        a.subview_mut(0, 0, 0, 0, 10, 1)
            .set_text(0, 0, "hello", CanvasTextStyle::default());
        b.subview_mut(0, 0, 0, 0, 20, 1)
            .set_text(0, 0, "hello", CanvasTextStyle::default());

        assert!(!a.row_eq(&b, 0));
    }

    #[test]
    fn test_row_eq_out_of_bounds() {
        let a = Canvas::new(10, 1);
        let b = Canvas::new(10, 2);

        // row 1 is out of bounds for a, but exists (empty) in b
        assert!(!a.row_eq(&b, 1));
    }

    #[test]
    fn test_write_ansi_row_without_newline() {
        let mut canvas = Canvas::new(10, 2);
        canvas
            .subview_mut(0, 0, 0, 0, 10, 2)
            .set_text(0, 0, "hello", CanvasTextStyle::default());
        canvas
            .subview_mut(0, 0, 0, 0, 10, 2)
            .set_text(0, 1, "world", CanvasTextStyle::default());

        // Each row renders without a leading reset (caller's contract is to
        // provide clean SGR state) but always leaves SGR state reset on return.
        let mut row0 = Vec::new();
        canvas.write_ansi_row_without_newline(0, &mut row0).unwrap();

        let mut expected0 = Vec::new();
        write!(expected0, "hello").unwrap();
        write!(expected0, csi!("K")).unwrap();
        write!(expected0, csi!("0m")).unwrap();
        assert_eq!(row0, expected0);

        let mut row1 = Vec::new();
        canvas.write_ansi_row_without_newline(1, &mut row1).unwrap();

        let mut expected1 = Vec::new();
        write!(expected1, "world").unwrap();
        write!(expected1, csi!("K")).unwrap();
        write!(expected1, csi!("0m")).unwrap();
        assert_eq!(row1, expected1);
    }
    #[test]
    fn test_extraction_trims_stored_whitespace_without_trimming_the_start() {
        let mut canvas = Canvas::new(12, 2);
        canvas.subview_mut(0, 0, 0, 0, 12, 2).set_text(
            0,
            0,
            " a \u{2003}\n   ",
            CanvasTextStyle::default(),
        );
        assert_eq!(canvas.get_text(0, 0, 12, 2), " a\n");
    }

    #[test]
    fn test_extreme_rectangles_clip_before_narrowing() {
        let mut canvas = Canvas::new(2, 1);
        assert_eq!(canvas.get_text(usize::MAX, 0, 1, 1), "");
        assert_eq!(canvas.get_text(0, usize::MAX, 1, 2), "\n");
        let mut view = canvas.subview_mut(0, 0, 0, 0, usize::MAX, usize::MAX);
        view.set_text(0, 0, "ok", CanvasTextStyle::default());
        view.set_background_color(0, 0, usize::MAX, usize::MAX, Color::Blue);
        assert_eq!(view.get_text(0, 0, usize::MAX, 1), "ok");
        assert_eq!(view.cell(1, 0).unwrap().background_color, Some(Color::Blue));
        view.clear_text(isize::MAX, 0, usize::MAX, 1);
        assert_eq!(view.get_text(0, 0, 2, 1), "ok");
        let mut negative = canvas.subview_mut(isize::MIN, 0, 0, 0, 2, 1);
        negative.set_background_color(isize::MIN, 0, usize::MAX, 1, Color::Red);
        negative.set_text(isize::MIN, 0, "bad", CanvasTextStyle::default());
        assert_eq!(
            canvas.cell(0, 0).unwrap().background_color,
            Some(Color::Blue)
        );
        assert_eq!(canvas.get_text(0, 0, 2, 1), "ok");
        assert_eq!(
            canvas.subview_mut(1, 0, 0, 0, 2, 1).cell(isize::MAX, 0),
            None
        );
    }

    #[test]
    fn test_hyperlink_controls_cannot_terminate_the_osc() {
        let mut canvas = Canvas::new(5, 1);
        let mut view = canvas.subview_mut(0, 0, 0, 0, 5, 1);
        view.set_text(0, 0, "label", CanvasTextStyle::default());
        view.set_hyperlink(
            0,
            0,
            5,
            1,
            Some(Arc::from("https://example.test/\x1b\\\x1b[31m\u{7}\u{9b}")),
        );
        let mut output = Vec::new();
        canvas.write_ansi(&mut output).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(output.contains("\x1b]8;;https://example.test/%1B\\%1B[31m%07%C2%9B\x1b\\"));
        assert!(!output.contains("\x1b[31m"));
        assert!(!output.contains('\u{7}'));
        assert_eq!(canvas.get_text(0, 0, 5, 1), "label");
    }
}
