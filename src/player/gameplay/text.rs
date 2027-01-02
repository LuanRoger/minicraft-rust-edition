//! Small Markdown subset, laid out in bitmap-font cells and adaptive input glyphs.
use super::{hud, input};
use image::RgbaImage;

pub(super) const HELP: &[&str] = &[
    include_str!("../../../resources/texts/en/help/getting-started.md"),
    include_str!("../../../resources/texts/en/help/controls.md"),
    include_str!("../../../resources/texts/en/help/survival.md"),
    include_str!("../../../resources/texts/en/help/crafting.md"),
    include_str!("../../../resources/texts/en/help/farming.md"),
    include_str!("../../../resources/texts/en/help/saving.md"),
];
pub(super) const CREDITS: &[&str] = &[include_str!("../../../resources/texts/en/credits.md")];

#[derive(Clone, Debug)]
struct Unit {
    text: String,
    width: u32,
    accent: bool,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Line {
    units: Vec<Unit>,
    width: u32,
}

fn words(text: &str, heading: bool, device: input::Device) -> Vec<Vec<Unit>> {
    let mut words = Vec::new();
    let mut word = Vec::new();
    let mut chars = text.chars().peekable();
    let mut emphasized = false;
    while let Some(c) = chars.next() {
        if c.is_whitespace() {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            continue;
        }
        if matches!(c, '*' | '_') {
            emphasized = !emphasized;
            continue;
        }
        let (text, width) = if c == '[' {
            let mut tag = String::new();
            let mut closed = false;
            for c in chars.by_ref() {
                if c == ']' {
                    closed = true;
                    break;
                }
                tag.push(c);
            }
            if closed && input::known_prompt(&tag) {
                let (label, _) = input::prompt(&tag);
                let width = if device == input::Device::Keyboard {
                    label.len() as u32 * 8
                } else {
                    16
                };
                (format!("[{tag}]"), width)
            } else {
                ("?".to_owned(), 8)
            }
        } else {
            (hud::safe_text(&c.to_string()), 8)
        };
        word.push(Unit {
            text,
            width,
            accent: heading || emphasized,
        });
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

fn push_word(lines: &mut Vec<Line>, line: &mut Line, word: Vec<Unit>, width: u32) {
    let word_width: u32 = word.iter().map(|unit| unit.width).sum();
    if line.width > 0 && line.width + 8 + word_width > width {
        lines.push(std::mem::take(line));
    }
    if line.width > 0 {
        line.units.push(Unit {
            text: " ".into(),
            width: 8,
            accent: false,
        });
        line.width += 8;
    }
    for unit in word {
        if line.width > 0 && line.width + unit.width > width {
            lines.push(std::mem::take(line));
        }
        line.width += unit.width;
        line.units.push(unit);
    }
}

pub(super) fn pages(
    documents: &[&str],
    device: input::Device,
    width: u32,
    rows: usize,
) -> Vec<Vec<Line>> {
    let width = width.max(40);
    let rows = rows.max(1);
    let mut pages = Vec::new();
    for document in documents {
        let mut lines = Vec::new();
        for raw in document.lines() {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                if !lines.is_empty() && lines.last().is_some_and(|line: &Line| line.width != 0) {
                    lines.push(Line::default());
                }
                continue;
            }
            let heading = trimmed.starts_with('#');
            let content = if heading {
                trimmed.trim_start_matches('#').trim_start()
            } else {
                trimmed
            };
            let mut line = Line::default();
            for word in words(content, heading, device) {
                push_word(&mut lines, &mut line, word, width);
            }
            if line.width > 0 {
                lines.push(line);
            }
        }
        for chunk in lines.chunks(rows) {
            pages.push(chunk.to_vec());
        }
    }
    if pages.is_empty() {
        pages.push(Vec::new());
    }
    pages
}

pub(super) fn draw(art: &hud::Art, out: &mut RgbaImage, page: &[Line], x: u32, y: u32) {
    for (row, line) in page.iter().enumerate() {
        let mut x = x;
        for unit in &line.units {
            art.text(
                out,
                x,
                y + row as u32 * 16,
                &unit.text,
                if unit.accent { hud::GOLD } else { hud::TEXT },
            );
            x += unit.width;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_tags_unicode_emphasis_and_long_words_without_overflow() {
        let document = "# Heading\n[Use] *gather* café\n- extraordinarilylongword [Unknown] [";
        for device in [
            input::Device::Keyboard,
            input::Device::Xbox,
            input::Device::PlayStation,
        ] {
            let pages = pages(&[document], device, 64, 2);
            assert!(pages.len() > 1);
            assert!(pages.iter().all(|page| page.len() <= 2));
            assert!(pages.iter().flatten().all(|line| line.width <= 64));
            assert!(
                pages
                    .iter()
                    .flatten()
                    .flat_map(|line| &line.units)
                    .any(|unit| unit.text == "?")
            );
            assert!(
                pages
                    .iter()
                    .flatten()
                    .flat_map(|line| &line.units)
                    .any(|unit| unit.accent)
            );
        }
    }
}
