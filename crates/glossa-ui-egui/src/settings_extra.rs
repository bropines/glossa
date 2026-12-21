//! Default appearance of the editable reading window.

use crate::app::GlossaApp;
use crate::style::{c, from32, Look};
use glossa_core::config::ReaderStyle;

pub fn reader(app: &GlossaApp, ui: &mut egui::Ui, look: &Look, style: &mut ReaderStyle) {
    let mut custom = *style != ReaderStyle::default();
    let mut size = style.size.unwrap_or_else(|| look.text_font().size.clamp(10.0, 60.0));
    let mut text = style.text.map(c).unwrap_or_else(|| look.text());
    let mut back = style.back.map(c).unwrap_or(look.overlay_back);
    if ui.checkbox(&mut custom, app.t("options.extra.custom")).changed() {
        *style = if custom {
            ReaderStyle { size: Some(size), text: Some(from32(text)), back: Some(from32(back)) }
        } else {
            ReaderStyle::default()
        };
    }
    if custom {
        ui.horizontal_wrapped(|ui| {
            ui.label(app.t("options.basics.text_size"));
            if ui.add(egui::DragValue::new(&mut size).range(10.0..=60.0).speed(0.25)).changed() {
                style.size = Some(size);
            }
            ui.label(app.t("options.appearance.text_color"));
            if ui.color_edit_button_srgba(&mut text).changed() {
                style.text = Some(from32(text));
            }
            ui.label(app.t("options.appearance.back_color"));
            if ui.color_edit_button_srgba(&mut back).changed() {
                style.back = Some(from32(back));
            }
        });
        egui::Frame::new().fill(back).inner_margin(10).corner_radius(look.theme.metrics.button_radius).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(egui::RichText::new(app.t("options.extra.sample")).size(size).color(text));
        });
    }
}
