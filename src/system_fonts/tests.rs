use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use super::*;

const INTER: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
const EMOJI: &[u8] = include_bytes!("../../assets/fonts/NotoEmoji-Regular.ttf");
const FACE: char = '😀';
/// A letter in neither.
const KANJI: char = '緑';

static LOOKED: AtomicUsize = AtomicUsize::new(0);

fn emoji(letters: Vec<char>) -> Vec<Found> {
    LOOKED.fetch_add(1, Ordering::Relaxed);
    let files = vec![("emoji".into(), 0)];
    chosen(letters, files, |_| Some(EMOJI.to_vec()))
}

/// A letter on screen that no font has is looked for once, and shows once it is found.
#[test]
fn a_missing_letter_on_screen_is_looked_for_once() {
    let ctx = egui::Context::default();
    let mut fonts = egui::FontDefinitions::empty();
    let inter = std::sync::Arc::new(FontData::from_static(INTER));
    fonts.font_data.insert("Inter".to_owned(), inter);
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts.families.insert(family, vec!["Inter".to_owned()]);
    }
    for family in ["medium", "semibold"] {
        let family = FontFamily::Name(family.into());
        fonts.families.insert(family, vec!["Inter".to_owned()]);
    }
    ctx.set_fonts(fonts);
    ctx.add_plugin(Missing::new(emoji));
    let frame = |text: &str| {
        let mut output = ctx.run_ui(Default::default(), |ui| {
            ui.label(text);
        });
        output.textures_delta.clear();
    };
    frame("plain, naïve");
    frame("plain, naïve");
    assert_eq!(LOOKED.load(Ordering::Relaxed), 0);
    let text = format!("{FACE} {KANJI}");
    let until = Instant::now() + Duration::from_secs(20);
    for family in [
        FontFamily::Proportional,
        FontFamily::Monospace,
        FontFamily::Name("semibold".into()),
    ] {
        let font = FontId::new(13.0, family);
        while !ctx.fonts_mut(|f| f.has_glyph(&font, FACE)) {
            assert!(Instant::now() < until, "not found");
            frame(&text);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!ctx.fonts_mut(|f| f.has_glyph(&font, KANJI)));
    }
    // Others of the font's letters need no second look.
    for _ in 0..3 {
        frame(&format!("{text} 😃🚀"));
    }
    assert_eq!(LOOKED.load(Ordering::Relaxed), 1);
}

#[test]
fn a_file_that_is_no_font_or_lacks_the_letter_is_left_out() {
    let files = ["gone", "text", "inter", "emoji", "again"].map(|name| (name.into(), 0));
    let read = |path: &Path| match path.to_str()? {
        "gone" => None,
        "text" => Some(b"not a font".to_vec()),
        "inter" => Some(INTER.to_vec()),
        _ => Some(EMOJI.to_vec()),
    };
    let found = chosen(vec![FACE, KANJI], files.to_vec(), read);
    assert_eq!(found.len(), 1);
    assert!(has(&found[0].0, 0, FACE) && !has(&found[0].0, 7, FACE));
}

#[test]
fn icons_and_marks_without_a_shape_are_not_looked_for() {
    for c in [
        'a', 'é', '\u{200d}', '\u{fe0f}', '\u{e0a0}', '\u{3000}', '\u{fffd}',
    ] {
        assert!(!looked_for(c), "{c:?}");
    }
    for c in [KANJI, 'ア', '한', 'ก', 'ע', FACE] {
        assert!(looked_for(c), "{c:?}");
    }
}
