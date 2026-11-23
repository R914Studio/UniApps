//! Arabic support: system fallback fonts plus shaping/bidi, since egui
//! renders glyphs one by one, left to right.

use eframe::egui;
use std::borrow::Cow;
use std::sync::Arc;
use unicode_bidi::BidiInfo;

const SEMIBOLD: &str = "semibold";
const BOLD: &str = "bold";

/// Segoe UI as the main font, Windows fonts that cover Arabic as fallbacks,
/// and Segoe UI Semibold / Bold as the `semibold` and `bold` families.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = std::path::Path::new(r"C:\Windows\Fonts");
    let mut load = |file: &str| -> bool {
        let Ok(bytes) = std::fs::read(dir.join(file)) else { return false };
        fonts.font_data.insert(file.into(), Arc::new(egui::FontData::from_owned(bytes)));
        true
    };
    let main = load("segoeui.ttf");
    let fallbacks: Vec<&str> = ["tahoma.ttf", "arial.ttf"].into_iter().filter(|f| load(f)).collect();
    let weights: Vec<(&str, bool)> =
        [(SEMIBOLD, load("seguisb.ttf")), (BOLD, load("segoeuib.ttf"))].into();

    let prop = fonts.families.entry(egui::FontFamily::Proportional).or_default();
    if main {
        prop.insert(0, "segoeui.ttf".into());
    }
    prop.extend(fallbacks.iter().map(|f| f.to_string()));
    let prop = prop.clone();
    let mono = fonts.families.entry(egui::FontFamily::Monospace).or_default();
    if main {
        mono.push("segoeui.ttf".into());
    }
    mono.extend(fallbacks.iter().map(|f| f.to_string()));

    for (name, loaded) in weights {
        let file = if name == SEMIBOLD { "seguisb.ttf" } else { "segoeuib.ttf" };
        let mut family = prop.clone();
        if loaded {
            family.insert(0, file.into());
        }
        fonts.families.insert(egui::FontFamily::Name(name.into()), family);
    }
    ctx.set_fonts(fonts);
}

pub fn regular(size: f32) -> egui::FontId {
    egui::FontId::proportional(size)
}

pub fn semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(SEMIBOLD.into()))
}

pub fn bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(BOLD.into()))
}

pub fn has_rtl(s: &str) -> bool {
    s.chars().any(|c| matches!(c, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FEFC}'))
}

/// Joins Arabic letters and reorders RTL runs into visual order for display.
pub fn display(s: &str) -> Cow<'_, str> {
    if !has_rtl(s) {
        return Cow::Borrowed(s);
    }
    let shaped = ar_reshaper::reshape_line(s);
    let bidi = BidiInfo::new(&shaped, None);
    let visual: String = bidi
        .paragraphs
        .iter()
        .map(|para| bidi.reorder_line(para, para.range.clone()).into_owned())
        .collect();
    Cow::Owned(visual)
}

#[cfg(test)]
mod tests {
    #[test]
    fn arabic_is_shaped_and_reversed() {
        let out = super::display("MBC مصر");
        assert!(out.starts_with("MBC "));
        assert!(out.chars().all(|c| !('\u{0600}'..='\u{06FF}').contains(&c)));
        assert_eq!(super::display("BBC One"), "BBC One");
    }
}
