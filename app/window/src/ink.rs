//! Measures lettering by its ink, not by its text box.
//!
//! Every margin is counted from where a letter's ink starts, and titles are sized so their ink
//! exactly fills a space. The screens ask here for both numbers, per unit of type size.

use harfrust::{FontRef, ShapeOptions, ShaperData, UnicodeBuffer};
use skrifa::{MetadataProvider, instance::LocationRef, instance::Size};
use std::{cell::RefCell, collections::HashMap};

/// The typefaces in `assets/fonts`: three cuts of Archivo, and Liberation Mono for the names of files. What each is for is in `ui/look.slint`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Poster,
    Label,
    Body,
    Code,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Extent {
    /// From the start of the text box to the first ink.
    pub left: f32,
    pub width: f32,
}

#[derive(Default)]
pub struct Ink {
    known: RefCell<HashMap<Face, HashMap<String, Extent>>>,
}

impl Ink {
    pub fn of(&self, text: &str, face: Face) -> Extent {
        if let Some(extent) = self.known.borrow().get(&face).and_then(|known| known.get(text)) {
            return *extent;
        }
        let extent = measure(text, font(face)).unwrap_or_default();
        let mut known = self.known.borrow_mut();
        let known = known.entry(face).or_default();
        // Counting text such as a percentage would otherwise grow this forever.
        if known.len() > 2000 {
            known.clear();
        }
        known.insert(text.to_owned(), extent);
        extent
    }

    /// Breaks a sentence into lines. A word longer than the line gets one of its own. The first line starts after `taken`,
    /// and stays empty where nothing fits behind that.
    pub fn wrap(&self, text: &str, width: f32, size: f32, taken: f32) -> Vec<String> {
        let mut lines: Vec<String> = if taken > 0.0 { vec![String::new()] } else { Vec::new() };
        for word in text.split_whitespace() {
            let room = if lines.len() == 1 { width - taken } else { width };
            if let Some(line) = lines.last_mut() {
                let longer = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
                if self.of(&longer, Face::Body).width * size <= room {
                    *line = longer;
                    continue;
                }
            }
            lines.push(word.to_owned());
        }
        lines
    }
}

fn font(face: Face) -> &'static [u8] {
    match face {
        Face::Poster => include_bytes!("../assets/fonts/BootyPoster.ttf"),
        Face::Label => include_bytes!("../assets/fonts/BootyLabel.ttf"),
        Face::Body => include_bytes!("../assets/fonts/BootyBody.ttf"),
        Face::Code => include_bytes!("../assets/fonts/LiberationMono-Bold.ttf"),
    }
}

fn measure(text: &str, font: &[u8]) -> Option<Extent> {
    let font = FontRef::new(font).ok()?;
    let per_em = f32::from(font.metrics(Size::unscaled(), LocationRef::default()).units_per_em);
    let glyphs = font.glyph_metrics(Size::unscaled(), LocationRef::default());
    let data = ShaperData::new(&font);
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    let shaped = data.shaper(&font).build().shape(buffer, ShapeOptions::default());
    let (mut pen, mut left, mut right) = (0.0_f32, f32::MAX, f32::MIN);
    for (glyph, place) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
        if let Some(b) = glyphs.bounds(glyph.glyph_id.into()).filter(|b| b.x_max > b.x_min) {
            let x = pen + place.x_offset as f32;
            left = left.min(x + b.x_min);
            right = right.max(x + b.x_max);
        }
        pen += place.x_advance as f32;
    }
    (right > left).then(|| Extent { left: left / per_em, width: (right - left) / per_em })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_fills_its_space() {
        assert!((152.0 / Ink::default().of("PLAY", Face::Poster).width - 82.16).abs() < 0.5);
    }

    #[test]
    fn sentences_break_where_they_must() {
        let ink = Ink::default();
        let lines = ink.wrap("They are on your shelf and ready to play.", 332.0, 28.0, 0.0);
        assert_eq!(lines, ["They are on your shelf and", "ready to play."]);
        let lines = ink.wrap("They are on your shelf and ready to play.", 332.0, 28.0, 200.0);
        assert_eq!(lines, ["They are", "on your shelf and ready to", "play."]);
        assert_eq!(ink.wrap("They are", 332.0, 28.0, 320.0), ["", "They are"]);
        assert!(ink.wrap("  ", 332.0, 28.0, 0.0).is_empty());
        assert_eq!(ink.of("  ", Face::Body), Extent::default());
    }
}
