//! Colours, fonts, the shared button, and every layout size of the window in one place.
use eframe::egui::{self, vec2, Color32, FontFamily, FontId, Rounding, Stroke};
use std::path::Path;

// Text colours below reach WCAG AA contrast (4.5:1) on the background they are used on.
/// title bar (white text on it: 5.1:1)
pub const HEADER: Color32 = Color32::from_rgb(0x12, 0x73, 0xB0);
/// light accent: drop overlay, hover ring
pub const SKY: Color32 = Color32::from_rgb(0x2F, 0xB0, 0xF0);
/// main buttons, selection, headings (5.5:1 on white)
pub const SKY_DEEP: Color32 = Color32::from_rgb(0x0B, 0x6E, 0xA8);
pub const SKY_LIGHT: Color32 = Color32::from_rgb(0x9C, 0xD8, 0xF7);
/// picked option of a two-way switch (SKY_DEEP text on it: 4.7:1)
pub const SKY_PALE: Color32 = Color32::from_rgb(0xDC, 0xEF, 0xFB);
pub const INK: Color32 = Color32::from_rgb(0x1E, 0x2A, 0x36);
pub const SUB: Color32 = Color32::from_rgb(0x5B, 0x6B, 0x7A);
pub const PANEL: Color32 = Color32::from_rgb(0xF4, 0xF8, 0xFB);
/// "changed" dot (a shape, with a white tick)
pub const GREEN: Color32 = Color32::from_rgb(0x22, 0xB5, 0x73);
/// "N changed" text (4.6:1 on the panel)
pub const GREEN_TEXT: Color32 = Color32::from_rgb(0x13, 0x80, 0x4F);
pub const RED: Color32 = Color32::from_rgb(0xC0, 0x39, 0x2B);
pub const SLATE: Color32 = Color32::from_rgb(0x3A, 0x41, 0x4B);
/// missing picture: "!" dot and text (4.7:1 on white)
pub const ORANGE: Color32 = Color32::from_rgb(0xB8, 0x5A, 0x00);
pub const BUTTON: Color32 = Color32::from_rgb(0xE8, 0xEE, 0xF3);
pub const BUTTON_OFF: Color32 = Color32::from_rgb(0xDD, 0xE3, 0xE8);
pub const TEXT_OFF: Color32 = Color32::from_rgb(0x5F, 0x6B, 0x77);
/// backgrounds behind the before / after previews
pub const PREVIEW_DARK: Color32 = Color32::from_rgb(0x2B, 0x2F, 0x36);
pub const PREVIEW_LIGHT: Color32 = Color32::from_rgb(0xE9, 0xED, 0xF1);

/// Window layout sizes, in Windows "scaled" pixels.
pub mod layout {
    /// height of the blue title bar
    pub const TOP_BAR_H: f32 = 64.0;
    /// height of the "Mod name / Make mod zip" bar at the bottom
    pub const BOTTOM_BAR_H: f32 = 78.0;
    /// the editor on the right keeps at least this much width; the sticker list gets the rest...
    pub const EDITOR_MIN_W: f32 = 690.0;
    /// ...but stays between these widths
    pub const LIST_MIN_W: f32 = 330.0;
    pub const LIST_MAX_W: f32 = 616.0;
    /// inner margin of the sticker list (left/right, top/bottom)
    pub const LIST_PAD_X: f32 = 12.0;
    pub const LIST_PAD_Y: f32 = 10.0;
    /// width of the "Set 12" label column
    pub const SET_LABEL_W: f32 = 58.0;
    /// gap between thumbnails (egui item spacing)
    pub const ITEM_GAP: f32 = 8.0;
    /// room for the list's scroll bar
    pub const SCROLLBAR_W: f32 = 16.0;
    /// thumbnail width limits
    pub const THUMB_MIN_W: f32 = 36.0;
    pub const THUMB_MAX_W: f32 = 96.0;
    /// inner margin of the editor area
    pub const EDITOR_PAD_X: f32 = 22.0;
    pub const EDITOR_PAD_Y: f32 = 14.0;
    /// dark margin around the sticker frame in the editor, where the cut-off part of the picture shows
    pub const CANVAS_MARGIN_X: f32 = 40.0;
    pub const CANVAS_MARGIN_Y: f32 = 30.0;
    /// the sticker frame is drawn at this many screen pixels per sticker pixel
    pub const CANVAS_MIN_SCALE: f32 = 2.0;
    pub const CANVAS_MAX_SCALE: f32 = 3.0;
    /// space kept free right of the before / after column when choosing the scale
    pub const CANVAS_SPARE_W: f32 = 36.0;
    /// gap between the editor canvas and the before / after column
    pub const COLUMN_GAP: f32 = 28.0;
    /// height of a heading line above a picture
    pub const HEADING_H: f32 = 22.0;
    /// before / after previews are drawn at this scale
    pub const PREVIEW_SCALE: f32 = 2.0;
    /// gap between the "Before" picture and the "After" picture (room for the "After" heading)
    pub const PREVIEW_GAP: f32 = 34.0;
    /// the zoom row sits this far under the editor canvas, and is this high
    pub const ZOOM_ROW_GAP: f32 = 8.0;
    pub const ZOOM_ROW_H: f32 = 24.0;
    /// zoom row plus the two info lines under it
    pub const ZOOM_INFO_H: f32 = 62.0;
    /// the "Real size" row starts at least this far under the "After" picture...
    pub const AFTER_GAP: f32 = 16.0;
    /// ...plus room for its heading
    pub const REAL_HEADING_H: f32 = 30.0;
    /// gap between the real-size pictures
    pub const REAL_GAP: f32 = 22.0;
    /// "How to install" button in the title bar: size and distance of its left edge from the right side
    pub const HELP_BTN_W: f32 = 150.0;
    pub const HELP_BTN_H: f32 = 34.0;
    pub const HELP_BTN_RIGHT: f32 = 168.0;
    /// inner margin of the bottom bar, and width of the mod name box
    pub const BOTTOM_PAD_X: f32 = 18.0;
    pub const BOTTOM_PAD_Y: f32 = 10.0;
    pub const MOD_NAME_W: f32 = 220.0;
}

pub fn f(sz: f32) -> FontId {
    FontId::new(sz, FontFamily::Proportional)
}
pub fn fb(sz: f32) -> FontId {
    FontId::new(sz, FontFamily::Name("bold".into()))
}
pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{} {}", n, if n == 1 { one } else { many })
}

/// one look for every button: `strong` = filled blue (main action), `on` = picked option of a two-way switch
pub fn btn(ui: &mut egui::Ui, text: &str, strong: bool, on: bool, enabled: bool) -> egui::Response {
    let (fill, col, stroke) = match (strong, on, enabled) {
        (true, _, true) => (SKY_DEEP, Color32::WHITE, Stroke::NONE),
        (true, _, false) => (BUTTON_OFF, TEXT_OFF, Stroke::NONE),
        (false, true, _) => (SKY_PALE, SKY_DEEP, Stroke::new(1.5_f32, SKY_DEEP)),
        (false, false, _) => (BUTTON, INK, Stroke::NONE),
    };
    let b = egui::Button::new(
        egui::RichText::new(text)
            .font(if strong || on { fb(14.0) } else { f(14.0) })
            .color(col),
    )
    .fill(fill)
    .rounding(Rounding::same(7.0))
    .min_size(vec2(0.0, 30.0))
    .stroke(stroke)
    // a greyed-out button must not take the keyboard focus (egui would take it and drop it, ending the Tab round)
    .sense(if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    });
    let r = ui.add_enabled(enabled, b);
    if r.hovered() && enabled {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    focus_ring(ui, &r, INK);
    r
}

/// the ring around the widget that has the keyboard focus (after Tab)
pub fn focus_ring(ui: &egui::Ui, r: &egui::Response, col: Color32) {
    if r.has_focus() {
        ui.painter()
            .rect_stroke(r.rect.expand(3.0), Rounding::same(9.0), Stroke::new(2.0_f32, col));
    }
}

/// light look, white panels, the app's spacing and the Windows UI fonts
pub fn apply(ctx: &egui::Context) {
    fonts(ctx);
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::light();
    style.visuals.panel_fill = Color32::WHITE;
    style.visuals.selection.bg_fill = SKY;
    // keyboard focus: a clear dark-blue ring on every widget
    style.visuals.selection.stroke = Stroke::new(2.0_f32, SKY_DEEP);
    style.visuals.widgets.hovered.fg_stroke.color = INK;
    style.spacing.item_spacing = vec2(layout::ITEM_GAP, 6.0);
    style.spacing.button_padding = vec2(10.0, 5.0);
    ctx.set_style(style);
}

/// Segoe UI (and Segoe UI Semibold for "bold") from the Windows fonts folder, egui's own fonts as fallback
fn fonts(ctx: &egui::Context) {
    let mut fd = egui::FontDefinitions::default();
    let win = std::env::var("WINDIR").unwrap_or("C:\\Windows".into());
    let load = |n: &str| std::fs::read(Path::new(&win).join("Fonts").join(n)).ok();
    if let Some(d) = load("segoeui.ttf") {
        fd.font_data.insert("ui".into(), egui::FontData::from_owned(d));
        fd.families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "ui".into());
    }
    let bold = load("seguisb.ttf").or_else(|| load("segoeuib.ttf"));
    let base = fd.families[&FontFamily::Proportional].clone();
    let v = fd.families.entry(FontFamily::Name("bold".into())).or_default();
    if let Some(d) = bold {
        fd.font_data.insert("bold".into(), egui::FontData::from_owned(d));
        v.push("bold".into());
    }
    let v = fd.families.get_mut(&FontFamily::Name("bold".into())).unwrap();
    for b in base {
        if !v.contains(&b) {
            v.push(b);
        }
    }
    ctx.set_fonts(fd);
}
