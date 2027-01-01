//! Letters that gitcraft's own fonts lack (Chinese, Japanese, Korean, Thai, Arabic…) come from
//! the fonts installed here: a name, a commit message or a file's text would show boxes instead.
//! A font is only read once a letter that needs it is on screen, since one of them can take
//! 20 MB.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Mutex, PoisonError};

use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
use egui::{FontData, FontFamily, FontId, Shape};
use skrifa::{FontRef, MetadataProvider};

/// The letters looked for at once; a screen of a binary file can hold any number of them.
const AT_ONCE: usize = 32;
/// The letters looked for in all.
const IN_ALL: usize = 512;
/// The fonts added at most.
const FONTS: usize = 12;

/// Looks for the letters missing on screen from now on.
pub fn install(ctx: &egui::Context) {
    ctx.add_plugin(Missing::new(find));
}

/// Finds fonts that have letters, as few as it takes.
type Find = fn(Vec<char>) -> Vec<Found>;

/// A font's file, and which of the fonts in it.
type Found = (Vec<u8>, u32);

struct Missing {
    find: Find,
    /// The letters that the fonts of a family have.
    known: HashSet<(FontFamily, char)>,
    /// The letters looked for; a font found for them is added to every family.
    asked: HashSet<char>,
    fonts: usize,
    /// The fonts for the letters asked about last, while they are looked for.
    search: Option<Mutex<Receiver<Vec<Found>>>>,
}

impl Missing {
    fn new(find: Find) -> Self {
        Self {
            find,
            known: HashSet::new(),
            asked: HashSet::new(),
            fonts: 0,
            search: None,
        }
    }

    /// Adds what was found; whether nothing is looked for or being added any more.
    fn settled(&mut self, ctx: &egui::Context) -> bool {
        let Some(search) = &mut self.search else {
            return true;
        };
        let found = match (search.get_mut().unwrap_or_else(PoisonError::into_inner)).try_recv() {
            Ok(found) => found,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Vec::new(),
        };
        self.search = None;
        let none = found.is_empty();
        for font in found {
            if self.fonts < FONTS {
                self.fonts += 1;
                add(ctx, format!("system-{}", self.fonts), font);
                ctx.request_repaint();
            }
        }
        // They are there from the next frame on.
        none
    }
}

impl egui::Plugin for Missing {
    fn debug_name(&self) -> &'static str {
        "system fonts"
    }

    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        if !self.settled(ctx) || self.fonts >= FONTS || self.asked.len() >= IN_ALL {
            return;
        }
        let mut letters = HashSet::new();
        for clipped in &output.shapes {
            foreign(&clipped.shape, &mut letters);
        }
        letters.retain(|letter| !self.asked.contains(&letter.1) && !self.known.contains(letter));
        if letters.is_empty() {
            return;
        }
        let (had, missing): (Vec<_>, Vec<_>) = ctx.fonts_mut(|fonts| {
            (letters.into_iter()).partition(|(family, c)| {
                let drawn = fonts.has_glyph(&FontId::new(13.0, family.clone()), *c);
                // egui also says no for what is in the font of the box it shows instead.
                let all = fonts.definitions();
                let mut names = all.families.get(family).into_iter().flatten();
                drawn
                    || names.any(|name| {
                        let data = all.font_data.get(name);
                        data.is_some_and(|data| has(&data.font, data.index, *c))
                    })
            })
        });
        self.known.extend(had);
        // One missing in several families is looked for once.
        let missing: HashSet<char> = missing.into_iter().map(|(_, c)| c).collect();
        let letters: Vec<char> = missing.into_iter().take(AT_ONCE).collect();
        if letters.is_empty() {
            return;
        }
        self.asked.extend(&letters);
        let (send, receive) = channel();
        let (find, ctx) = (self.find, ctx.clone());
        let search = move || {
            let _ = send.send(find(letters));
            ctx.request_repaint();
        };
        let started = std::thread::Builder::new()
            .name("system fonts".into())
            .spawn(search);
        self.search = started.is_ok().then(|| Mutex::new(receive));
    }
}

/// The letters of `shape` that the fonts that come with gitcraft may lack, each with the family
/// it is drawn in.
fn foreign(shape: &Shape, letters: &mut HashSet<(FontFamily, char)>) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|s| foreign(s, letters)),
        Shape::Text(text) if !text.galley.text().is_ascii() => {
            for section in &text.galley.job.sections {
                let range = section.byte_range.start.0..section.byte_range.end.0;
                let part = text.galley.text().get(range).unwrap_or_default();
                let family = &section.format.font_id.family;
                let letter = |c| (family.clone(), c);
                letters.extend(part.chars().filter(|&c| looked_for(c)).map(letter));
            }
        }
        _ => {}
    }
}

/// Not what stands for no letter: private use (icons), marks that only join or vary others.
fn looked_for(c: char) -> bool {
    c > '\u{24f}'
        && !c.is_control()
        && !c.is_whitespace()
        && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}'
            | '\u{e000}'..='\u{f8ff}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{fff0}'..='\u{ffff}'
            | '\u{e0000}'..)
}

/// Whether the font can draw `c`. egui takes a file that is no font for a fatal error, so each
/// one is looked into first.
fn has(bytes: &[u8], index: u32, c: char) -> bool {
    FontRef::from_index(bytes, index).is_ok_and(|font| {
        let glyph = font.charmap().map(c);
        glyph.is_some_and(|glyph| font.outline_glyphs().get(glyph).is_some())
    })
}

/// Adds the font behind all others, so that what was drawn with them stays as it is.
fn add(ctx: &egui::Context, name: String, (bytes, index): Found) {
    let families = [
        FontFamily::Proportional,
        FontFamily::Monospace,
        FontFamily::Name("medium".into()),
        FontFamily::Name("semibold".into()),
    ];
    let data = FontData {
        index,
        ..FontData::from_owned(bytes)
    };
    let families = families.map(|family| InsertFontFamily {
        family,
        priority: FontPriority::Lowest,
    });
    ctx.add_font(FontInsert::new(&name, data, families.to_vec()));
}

/// Fonts installed here that have `letters`.
fn find(letters: Vec<char>) -> Vec<Found> {
    let files = candidates(&letters);
    chosen(letters, files, |path| std::fs::read(path).ok())
}

/// Those of `files` that have letters which the ones before lack.
fn chosen(
    mut letters: Vec<char>,
    files: Vec<(PathBuf, u32)>,
    read: impl Fn(&Path) -> Option<Vec<u8>>,
) -> Vec<Found> {
    let mut found = Vec::new();
    for (path, index) in files {
        if letters.is_empty() {
            break;
        }
        let Some(bytes) = read(&path) else {
            continue;
        };
        let before = letters.len();
        letters.retain(|&c| !has(&bytes, index, c));
        if letters.len() < before {
            found.push((bytes, index));
        }
    }
    found
}

/// What fontconfig prefers for each letter, in the user's language.
#[cfg(not(any(windows, target_os = "macos")))]
fn candidates(letters: &[char]) -> Vec<(PathBuf, u32)> {
    let mut files = Vec::new();
    for &c in letters {
        if let Some(file) = preferred(c).filter(|file| !files.contains(file)) {
            files.push(file);
        }
    }
    files
}

#[cfg(not(any(windows, target_os = "macos")))]
fn preferred(c: char) -> Option<(PathBuf, u32)> {
    let out = std::process::Command::new("fc-match")
        .args(["-f", "%{file}\n%{index}"])
        .arg(format!("sans:charset={:x}", u32::from(c)))
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    let out = String::from_utf8_lossy(&out.stdout);
    let (file, index) = out.split_once('\n')?;
    // The upper half names a variable font's instance.
    let index = index.trim().parse::<u32>().unwrap_or(0) & 0xffff;
    Some((PathBuf::from(file), index))
}

/// The fonts that come with Windows, for Chinese, Japanese, Korean, then the other scripts.
#[cfg(windows)]
fn candidates(letters: &[char]) -> Vec<(PathBuf, u32)> {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let fonts = Path::new(&root).join("Fonts");
    let japanese = ["YuGothM.ttc", "meiryo.ttc", "msgothic.ttc"];
    let others = [
        "msyh.ttc",
        "msjh.ttc",
        "malgun.ttf",
        "segoeui.ttf",
        "LeelawUI.ttf",
        "Nirmala.ttc",
        "Nirmala.ttf",
        "seguisym.ttf",
    ];
    in_order(letters, &japanese, &others, |name| fonts.join(name))
}

/// The fonts that come with macOS.
#[cfg(target_os = "macos")]
fn candidates(letters: &[char]) -> Vec<(PathBuf, u32)> {
    let japanese = ["ヒラギノ角ゴシック W3.ttc"];
    let others = [
        "Hiragino Sans GB.ttc",
        "AppleSDGothicNeo.ttc",
        "Supplemental/Arial Unicode.ttf",
        "ThonburiUI.ttc",
        "Apple Symbols.ttf",
    ];
    let fonts = Path::new("/System/Library/Fonts");
    in_order(letters, &japanese, &others, |name| fonts.join(name))
}

/// The Japanese fonts first only where its syllables are on screen: other languages write
/// Chinese characters differently.
#[cfg(any(windows, target_os = "macos"))]
fn in_order(
    letters: &[char],
    japanese: &[&str],
    others: &[&str],
    path: impl Fn(&str) -> PathBuf,
) -> Vec<(PathBuf, u32)> {
    let kana = |c: &char| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{31f0}'..='\u{31ff}');
    let (first, then) = if letters.iter().any(kana) {
        (japanese, others)
    } else {
        (others, japanese)
    };
    let names = first.iter().chain(then);
    names.map(|name| (path(name), 0)).collect()
}

#[cfg(test)]
mod tests;
