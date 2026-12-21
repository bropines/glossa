//! A local, editable copy of a result. Opening the reader never translates
//! again, and changes made here cannot alter history or replace source text.

use crate::app::GlossaApp;
use egui::{vec2, Align, Color32, FontId};

pub const VIEWPORT: &str = "glossa-reader";

pub struct Reader {
    source: String,
    translation: String,
    original: bool,
    size: f32,
    foreground: Color32,
    background: Color32,
    raise: bool,
}

pub fn open(app: &mut GlossaApp, source: String, translation: String) {
    app.fonts.ensure(&app.ctx, &source);
    app.fonts.ensure(&app.ctx, &translation);
    let style = app.cfg.appearance.reader;
    app.reader = Some(Reader {
        source,
        translation,
        original: false,
        size: style.size.unwrap_or_else(|| app.look.text_font().size.clamp(10.0, 60.0)),
        foreground: style.text.map(crate::style::c).unwrap_or_else(|| app.look.text()),
        background: style.back.map(crate::style::c).unwrap_or(app.look.overlay_back),
        raise: true,
    });
    app.ctx.request_repaint();
}

pub fn show(app: &mut GlossaApp, ctx: &egui::Context) {
    let Some(mut st) = app.reader.take() else { return };
    let title = app.t("reader.open");
    let builder =
        crate::chrome::builder(app, &title).with_inner_size(vec2(560.0, 370.0)).with_min_inner_size(vec2(360.0, 260.0));
    let mut keep = true;
    ctx.show_viewport_immediate(crate::chrome::viewport(VIEWPORT), builder, |ui, _| {
        if ui.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)) {
            keep = false;
        }
        if std::mem::take(&mut st.raise) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        crate::chrome::frame(ui, &app.look, crate::chrome::custom(&app.cfg), &crate::chrome::Caption::new(&title));
        let frame = egui::Frame::new().fill(app.look.window_back()).inner_margin(12);
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut st.original, false, app.t("ocr.translation"));
                ui.selectable_value(&mut st.original, true, app.t("ocr.original"));
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(app.t("edit.copy")).clicked() {
                        app.copy_text_quietly(if st.original { &st.source } else { &st.translation });
                    }
                });
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label(app.t("options.basics.text_size"));
                ui.add(egui::DragValue::new(&mut st.size).range(10.0..=60.0).speed(0.25));
                ui.label(app.t("options.appearance.text_color"));
                ui.color_edit_button_srgba(&mut st.foreground);
                ui.label(app.t("options.appearance.back_color"));
                ui.color_edit_button_srgba(&mut st.background);
            });
            ui.label(egui::RichText::new(app.t("reader.note")).small().weak());
            let frame = egui::Frame::new()
                .fill(st.background)
                .inner_margin(10)
                .corner_radius(app.look.theme.metrics.button_radius);
            frame.show(ui, |ui| {
                let height = ui.available_height().max(40.0);
                egui::ScrollArea::vertical().id_salt(("reader", st.original)).show(ui, |ui| {
                    let font = FontId::proportional(st.size);
                    let mut source = st.source.as_str();
                    let text: &mut dyn egui::TextBuffer = if st.original { &mut source } else { &mut st.translation };
                    let align = if glossa_core::text::guessed_direction(text.as_str()).is_rtl() {
                        Align::RIGHT
                    } else {
                        Align::LEFT
                    };
                    let mut layout = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, width: f32| {
                        crate::bidi::editor_layout(ui, buf.as_str(), &font, st.foreground, width, align)
                    };
                    let edit = egui::TextEdit::multiline(text)
                        .id_salt(("reader-text", st.original))
                        .font(font.clone())
                        .text_color(st.foreground)
                        .align(egui::Align2([align, Align::TOP]))
                        .layouter(&mut layout)
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY);
                    if ui.add_sized(vec2(ui.available_width(), height), edit).changed() {
                        app.fonts.ensure(&app.ctx, &st.translation);
                    }
                });
            });
        });
    });
    app.child_backdrop(&title, false);
    if keep {
        app.reader = Some(st);
    }
}
