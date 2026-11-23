//! Fonts and Arabic support: Windows fonts that cover Arabic as fallbacks,
//! plus shaping/bidi, since egui draws glyphs one by one, left to right.
//! (Post titles are often Arabic.)

use eframe::egui;
use std::borrow::Cow;
use std::sync::Arc;
use unicode_bidi::BidiInfo;

const SEMIBOLD: &str = "semibold";

/// Segoe UI as the main font, Tahoma / Arial (which cover Arabic) as
/// fallbacks, and Segoe UI Semibold as the `semibold` family.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = std::path::Path::new(r"C:\Windows\Fonts");
    let mut load = |file: &str| -> bool {
        let Ok(bytes) = std::fs::read(dir.join(file)) else { return false };
        fonts.font_data.insert(file.into(), Arc::new(egui::FontData::from_owned(bytes)));
        true
    };
    let main = load("segoeui.ttf");
    let fallbacks: Vec<&str> = ["tahoma.ttf", "arial.ttf", "seguisym.ttf"].into_iter().filter(|f| load(f)).collect();
    let semibold = load("seguisb.ttf");

    let prop = fonts.families.entry(egui::FontFamily::Proportional).or_default();
    if main {
        prop.insert(0, "segoeui.ttf".into());
    }
    prop.extend(fallbacks.iter().map(|f| f.to_string()));
    let mut family = prop.clone();
    if semibold {
        family.insert(0, "seguisb.ttf".into());
    }
    fonts.families.insert(egui::FontFamily::Name(SEMIBOLD.into()), family);
    ctx.set_fonts(fonts);
}

pub fn regular(size: f32) -> egui::FontId {
    egui::FontId::proportional(size)
}

pub fn semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(SEMIBOLD.into()))
}

pub fn has_rtl(s: &str) -> bool {
    s.chars().any(|c| matches!(c, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FEFC}'))
}

/// Joins Arabic letters and puts right-to-left runs in display order.
pub fn display(s: &str) -> Cow<'_, str> {
    if !has_rtl(s) {
        return Cow::Borrowed(s);
    }
    let shaped = ar_reshaper::reshape_line(s);
    let bidi = BidiInfo::new(&shaped, None);
    let visual: String =
        bidi.paragraphs.iter().map(|para| bidi.reorder_line(para, para.range.clone()).into_owned()).collect();
    Cow::Owned(visual)
}

#[cfg(test)]
mod tests {
    #[test]
    fn arabic_is_shaped_and_reversed() {
        let out = super::display("MBC مصر");
        assert!(out.starts_with("MBC "));
        assert!(out.chars().all(|c| !('\u{0600}'..='\u{06FF}').contains(&c)));
        assert_eq!(super::display("Hello"), "Hello");
    }
}
