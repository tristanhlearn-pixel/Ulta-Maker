//! Colours, spacing and small drawing helpers shared by every panel.
use bevy_egui::egui::{self, Color32, CornerRadius, Stroke, Vec2, vec2};

pub const BG: Color32 = Color32::from_rgb(24, 25, 29);
pub const PANEL: Color32 = Color32::from_rgb(32, 33, 38);
pub const DEEP: Color32 = Color32::from_rgb(17, 18, 21);
pub const LINE: Color32 = Color32::from_rgb(48, 50, 57);
pub const TEXT: Color32 = Color32::from_rgb(214, 216, 222);
pub const DIM: Color32 = Color32::from_rgb(136, 140, 151);
pub const ACCENT: Color32 = Color32::from_rgb(255, 138, 61);
pub const GOOD: Color32 = Color32::from_rgb(108, 203, 134);
pub const BAD: Color32 = Color32::from_rgb(255, 112, 100);
pub const WARN: Color32 = Color32::from_rgb(240, 198, 92);

pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals;
        *v = egui::Visuals::dark();
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0, LINE);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(6);
        v.extreme_bg_color = DEEP;
        v.text_edit_bg_color = Some(DEEP);
        v.faint_bg_color = Color32::from_rgb(37, 39, 45);
        v.selection.bg_fill = Color32::from_rgb(120, 66, 32);
        v.selection.stroke = Stroke::new(1.0, Color32::from_rgb(255, 214, 184));
        v.hyperlink_color = ACCENT;
        let w = &mut v.widgets;
        for (x, fill, line, text) in [(&mut w.noninteractive, PANEL, LINE, TEXT), (&mut w.inactive, Color32::from_rgb(50, 52, 60), Color32::TRANSPARENT, TEXT), (&mut w.hovered, Color32::from_rgb(64, 67, 77), Color32::from_rgb(92, 96, 108), Color32::WHITE), (&mut w.active, Color32::from_rgb(120, 66, 32), ACCENT, Color32::WHITE), (&mut w.open, Color32::from_rgb(58, 60, 69), LINE, Color32::WHITE)] {
            x.bg_fill = fill;
            x.weak_bg_fill = fill;
            x.bg_stroke = Stroke::new(1.0, line);
            x.fg_stroke = Stroke::new(1.0, text);
            x.corner_radius = CornerRadius::same(5);
            x.expansion = 0.0;
        }
        s.spacing.item_spacing = vec2(7.0, 6.0);
        s.spacing.button_padding = vec2(9.0, 4.0);
        s.spacing.interact_size.y = 23.0;
        s.spacing.menu_margin = egui::Margin::same(7);
        for (k, z) in [(egui::TextStyle::Body, 13.5), (egui::TextStyle::Button, 13.5), (egui::TextStyle::Small, 11.0), (egui::TextStyle::Heading, 19.0)] { s.text_styles.insert(k, egui::FontId::proportional(z)); }
        s.text_styles.insert(egui::TextStyle::Monospace, egui::FontId::monospace(13.0));
    });
}

/// The one button on a panel that matters most.
pub fn primary(ui: &mut egui::Ui, text: &str, on: bool) -> bool {
    ui.add_enabled(on, egui::Button::new(egui::RichText::new(text).color(Color32::from_rgb(28, 16, 8)).strong()).fill(ACCENT).min_size(vec2(96.0, 30.0))).clicked()
}

pub fn title(ui: &mut egui::Ui, text: &str) {
    ui.add_space(3.0);
    ui.label(egui::RichText::new(text.to_uppercase()).color(DIM).small().strong());
}

/// A picture that fills its space, cropped rather than stretched.
pub fn cover(ui: &egui::Ui, rect: egui::Rect, tex: &egui::TextureHandle, round: u8) {
    let s: Vec2 = tex.size_vec2();
    let k = (rect.width() / s.x).max(rect.height() / s.y);
    let part = vec2(rect.width() / (s.x * k), rect.height() / (s.y * k));
    let uv = egui::Rect::from_center_size(egui::pos2(0.5, 0.5), part);
    ui.painter().add(egui::epaint::RectShape::filled(rect, CornerRadius::same(round), Color32::WHITE).with_texture(tex.id(), uv));
}
