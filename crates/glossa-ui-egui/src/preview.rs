//! A small picture of how the appearance settings will look, for the top
//! of Options → Appearance: the main window and a popup drawn with the
//! draft's theme, transparency, backdrop and window style, over a made-up
//! desktop so see-through and blurred windows show as such. It follows the
//! draft, so a change shows before Apply.

use egui::{pos2, vec2, Color32, CornerRadius, FontId, Rect, Sense, Shape, Stroke, StrokeKind};
use glossa_core::config::Backdrop;
use glossa_core::theme::WidgetState;
use glossa_platform::shell::SHELL;

use crate::icons::{self, Icon};
use crate::style::{c, Look};

/// Draw the preview for `cfg` (the draft) in a strip `height` points tall.
pub fn show(ui: &mut egui::Ui, look: &Look, cfg: &glossa_core::Config, height: f32, labels: &Labels) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let p = ui.painter_at(rect);
    desktop(&p, rect);

    let a = &cfg.appearance;
    let scale = a.ui_scale.clamp(0.75, 2.0);
    // Keep the entire layout visible. Scale type and icons independently
    // of the frame so larger settings still change a constrained preview.
    let s = scale.min((height - 24.0) / 150.0);
    let main_w = (width * 0.56).min(410.0 * scale);
    let main_h = (height - 24.0).min(190.0 * scale);
    let main = Rect::from_min_size(rect.min + vec2(12.0, (height - main_h) / 2.0), vec2(main_w, main_h));
    main_window(&p.with_clip_rect(main.expand(5.0)), look, cfg, main, s, labels);

    let popup_cfg = &a.popup;
    let right = rect.right() - 12.0;
    let available = (right - main.right() - 8.0).max(64.0);
    let top = Rect::from_min_size(pos2(right - available, rect.top() + 6.0), vec2(available, height * 0.39));
    let keys = Rect::from_min_size(top.min, vec2(top.width() * 0.49, top.height()));
    crate::keyboard::preview(&p, keys, look, a.keyboard_scale);
    // A short sample need not reach either limit when auto-sizing is on.
    // Always show the actual constraints, including values too large to draw.
    let limits = if popup_cfg.auto_size {
        format!("{:.0}–{:.0} x {:.0}", popup_cfg.min_width, popup_cfg.max_width, popup_cfg.max_height)
    } else {
        format!("{:.0} x {:.0}", popup_cfg.max_width, popup_cfg.max_height)
    };
    let badge = Rect::from_min_max(pos2(keys.right() + 4.0, top.center().y - 12.0), pos2(right, top.center().y + 12.0));
    p.rect_filled(badge, 5, look.window_back().to_opaque());
    p.with_clip_rect(badge).text(
        badge.center(),
        egui::Align2::CENTER_CENTER,
        limits,
        FontId::proportional(11.0),
        look.text(),
    );

    let max_w = (width * 0.58).max(170.0);
    let nominal = if popup_cfg.auto_size {
        let sample_width = p.layout_no_wrap(labels.translation.clone(), look.text_font(), look.popup_text).size().x;
        (sample_width + 48.0).max(popup_cfg.min_width).min(popup_cfg.max_width)
    } else {
        popup_cfg.max_width
    };
    let pop_w = (nominal * 0.84 * scale).clamp(170.0, max_w);
    let max_h = (rect.bottom() - top.bottom() - 16.0).max(48.0);
    let pop_h = if popup_cfg.auto_size {
        (48.0 + look.text_font().size * 1.8).min(popup_cfg.max_height * 0.76)
    } else {
        popup_cfg.max_height * 0.76
    };
    let size = vec2(pop_w, (pop_h * scale).clamp(48.0, max_h));
    let popup_rect = Rect::from_min_size(pos2(right, rect.bottom() - 8.0) - size, size);
    popup(&p, look, cfg, popup_rect, scale, labels);
}

fn sample_text(p: &egui::Painter, rect: Rect, text: &str, size: f32, color: Color32) {
    if !rect.is_positive() {
        return;
    }
    let galley = p.layout(text.to_owned(), FontId::proportional(size), color, rect.width());
    p.with_clip_rect(rect).galley(rect.min, galley, color);
}

/// The texts the preview shows, in the interface language.
pub struct Labels {
    pub source: String,
    pub translation: String,
    pub from: String,
    pub to: String,
    pub translate: String,
    pub popup_title: String,
}

/// A dark desktop with bright diagonal bands, so a see-through window
/// shows them and a blurred one softens them.
fn desktop(p: &egui::Painter, r: Rect) {
    let radius = CornerRadius::same(10);
    p.rect_filled(r, radius, Color32::from_rgb(0x0b, 0x10, 0x24));
    let band = |x0: f32, w: f32, col: Color32| {
        let pts = vec![
            pos2(r.left() + x0 * r.width(), r.bottom()),
            pos2(r.left() + (x0 + w) * r.width(), r.bottom()),
            pos2(r.left() + (x0 + w + 0.35) * r.width(), r.top()),
            pos2(r.left() + (x0 + 0.35) * r.width(), r.top()),
        ];
        p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
    };
    band(0.05, 0.10, Color32::from_rgb(0x1f, 0x4f, 0xc8));
    band(0.22, 0.04, Color32::from_rgb(0x7a, 0xb8, 0xff));
    band(0.48, 0.14, Color32::from_rgb(0x5b, 0x2a, 0xa8));
    band(0.70, 0.05, Color32::from_rgb(0xff, 0x9a, 0x3c));
}

/// What a backdrop does to the desktop behind a window: frosted, tinted
/// light or dark. Nothing without one.
fn frost(p: &egui::Painter, r: Rect, radius: CornerRadius, kind: Backdrop, dark: bool) {
    if !kind.is_some() {
        return;
    }
    let tint = match (kind, dark) {
        (Backdrop::Blur, _) => Color32::from_rgba_unmultiplied(0x30, 0x34, 0x48, 150),
        (Backdrop::Mica | Backdrop::MicaAlt, true) => Color32::from_rgba_unmultiplied(0x24, 0x24, 0x28, 235),
        (Backdrop::Mica | Backdrop::MicaAlt, false) => Color32::from_rgba_unmultiplied(0xe8, 0xe8, 0xec, 235),
        (_, true) => Color32::from_rgba_unmultiplied(0x2a, 0x2a, 0x30, 200),
        (_, false) => Color32::from_rgba_unmultiplied(0xf0, 0xf0, 0xf4, 200),
    };
    p.rect_filled(r, radius, tint);
}

fn main_window(p: &egui::Painter, look: &Look, cfg: &glossa_core::Config, r: Rect, s: f32, labels: &Labels) {
    let t = &look.theme;
    let radius = CornerRadius::same((10.0 * s) as u8);
    // A soft shadow under the window.
    p.rect_filled(r.translate(vec2(0.0, 4.0)).expand(2.0), radius, Color32::from_black_alpha(70));
    frost(p, r, radius, look.window_backdrop, t.dark);
    p.rect(r, radius, look.window_back(), Stroke::new(1.0, c(t.window.border)), StrokeKind::Inside);

    let text = c(t.window.text);
    let weak = look.weak_text();
    let font = |size: f32| FontId::proportional(size * s);
    let pad = 8.0 * s;

    // Title bar: the system's buttons, or Glossa's own caption.
    let bar = Rect::from_min_size(r.min, vec2(r.width(), 22.0 * s));
    let own = cfg.appearance.custom_frame && SHELL.own_frame;
    if own {
        let y = bar.center().y;
        let glyph = Stroke::new(1.0, text);
        let x = bar.right() - 12.0 * s;
        let k = 3.0 * s;
        p.line_segment([pos2(x - k, y - k), pos2(x + k, y + k)], glyph);
        p.line_segment([pos2(x + k, y - k), pos2(x - k, y + k)], glyph);
        p.rect_stroke(
            Rect::from_center_size(pos2(x - 22.0 * s, y), vec2(2.0 * k, 2.0 * k)),
            0.0,
            glyph,
            StrokeKind::Middle,
        );
        p.line_segment([pos2(x - 44.0 * s - k, y), pos2(x - 44.0 * s + k, y)], glyph);
        p.text(pos2(bar.left() + pad, y), egui::Align2::LEFT_CENTER, "Glossa", font(10.0), text);
    } else {
        for (i, v) in [0xff5f57u32, 0xfebc2e, 0x28c840].iter().enumerate() {
            let col = Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, *v as u8);
            p.circle_filled(pos2(bar.left() + (12.0 + i as f32 * 12.0) * s, bar.center().y), 3.5 * s, col);
        }
        p.text(pos2(bar.left() + 52.0 * s, bar.center().y), egui::Align2::LEFT_CENTER, "Glossa", font(10.0), weak);
    }

    // Toolbar icons on the right.
    let icon_size = (10.0 * look.icon_scale * cfg.appearance.ui_scale).min(24.0 * s);
    let icon_y = bar.bottom() + icon_size * 0.5 + 2.0 * s;
    for (i, icon) in [Icon::Menu, Icon::Gear, Icon::Keyboard, Icon::Dictionary, Icon::History].iter().enumerate() {
        let c0 = pos2(r.right() - pad - icon_size * 0.5 - i as f32 * (icon_size + 5.0 * s), icon_y);
        icons::paint(
            p,
            Rect::from_center_size(c0, egui::Vec2::splat(icon_size)),
            *icon,
            look.icon(WidgetState::Normal),
        );
    }

    let inner_l = r.left() + pad;
    let inner_r = r.right() - pad;
    let field = |rect: Rect| {
        p.rect(
            rect,
            CornerRadius::same((5.0 * s) as u8),
            look.edit_back(),
            Stroke::new(1.0, c(t.edit.normal.border)),
            StrokeKind::Inside,
        );
    };

    // Source pane, direction bar, translation pane, service tabs.
    let tabs_h = 16.0 * s;
    let dir_h = 20.0 * s;
    let top = icon_y + icon_size * 0.5 + 3.0 * s;
    let bottom = r.bottom() - pad - tabs_h - 4.0 * s;
    let pane_h = ((bottom - top) - dir_h - 12.0 * s) / 2.0;
    let src = Rect::from_min_max(pos2(inner_l, top), pos2(inner_r, top + pane_h));
    field(src);
    sample_text(
        p,
        src.shrink2(vec2(5.0, 2.0)),
        &labels.source,
        look.text_font().size * cfg.appearance.ui_scale * 0.73,
        text,
    );

    let dir = Rect::from_min_size(pos2(inner_l, src.bottom() + 6.0 * s), vec2(inner_r - inner_l, dir_h));
    let button = t.button.get(WidgetState::Normal);
    let combo_w = (dir.width() - 80.0 * s) / 2.0;
    for (i, label) in [&labels.from, &labels.to].iter().enumerate() {
        let x = dir.left() + i as f32 * (combo_w + 8.0 * s);
        let cr = Rect::from_min_size(pos2(x, dir.top()), vec2(combo_w, dir_h));
        p.rect(
            cr,
            CornerRadius::same((5.0 * s) as u8),
            c(button.back()),
            Stroke::new(1.0, c(button.border)),
            StrokeKind::Inside,
        );
        p.with_clip_rect(cr.shrink2(vec2(12.0 * s, 0.0)).translate(vec2(-8.0 * s, 0.0))).text(
            cr.left_center() + vec2(6.0 * s, 0.0),
            egui::Align2::LEFT_CENTER,
            *label,
            font(9.5),
            c(button.text),
        );
        let a = cr.right_center() - vec2(8.0 * s, 1.0 * s);
        p.add(Shape::convex_polygon(
            vec![a + vec2(-3.0 * s, -2.0 * s), a + vec2(3.0 * s, -2.0 * s), a + vec2(0.0, 2.0 * s)],
            c(button.text),
            Stroke::NONE,
        ));
    }
    let go = Rect::from_min_max(pos2(dir.right() - 64.0 * s, dir.top()), dir.max);
    let accent = look.accent();
    p.rect_filled(go, CornerRadius::same((5.0 * s) as u8), accent);
    p.text(go.center(), egui::Align2::CENTER_CENTER, &labels.translate, font(9.5), crate::style::text_on(accent));

    let out = Rect::from_min_max(pos2(inner_l, dir.bottom() + 6.0 * s), pos2(inner_r, bottom));
    field(out);
    sample_text(
        p,
        out.shrink2(vec2(5.0, 2.0)),
        &labels.translation,
        look.text_font().size * cfg.appearance.ui_scale * 0.73,
        text,
    );

    let tabs_top = r.bottom() - pad - tabs_h;
    let tab_w = ((inner_r - inner_l) - 3.0 * 4.0 * s) / 4.0;
    for (i, (letter, col)) in [("G", 0x4285f4u32), ("M", 0x0078d4), ("Y", 0xb388ff), ("D", 0x4fd1c5)].iter().enumerate()
    {
        let x = inner_l + i as f32 * (tab_w + 4.0 * s);
        let tr = Rect::from_min_size(pos2(x, tabs_top), vec2(tab_w, tabs_h));
        p.rect_filled(tr, CornerRadius::same((4.0 * s) as u8), c(button.back()));
        let dot = Rect::from_min_size(tr.min + vec2(3.0 * s, 3.0 * s), vec2(tabs_h - 6.0 * s, tabs_h - 6.0 * s));
        let colour = Color32::from_rgb((col >> 16) as u8, (col >> 8) as u8, *col as u8);
        p.rect_filled(dot, CornerRadius::same(2), colour);
        p.text(dot.center(), egui::Align2::CENTER_CENTER, *letter, font(7.5), Color32::WHITE);
        if i == 0 {
            p.line_segment([tr.left_bottom(), tr.right_bottom()], Stroke::new(2.0 * s, accent));
        }
    }
}

fn popup(p: &egui::Painter, look: &Look, cfg: &glossa_core::Config, r: Rect, s: f32, labels: &Labels) {
    let t = &look.theme;
    let radius = CornerRadius::same((8.0 * s) as u8);
    let popup = &cfg.appearance.popup;
    p.rect_filled(r.translate(vec2(0.0, 4.0)).expand(2.0), radius, Color32::from_black_alpha(80));
    frost(p, r, radius, look.popup_backdrop, t.dark);
    let back = look.popup_fill(popup, look.popup_backdrop.is_some());
    let border = if popup.show_border { look.popup_frame_width } else { 0.0 };
    p.rect(r, radius, back, Stroke::new(border, look.popup_frame), StrokeKind::Inside);
    let body = r.shrink(border + 4.0);
    let p = &p.with_clip_rect(body);
    let buttons = [
        (true, Icon::Star),
        (popup.icons.dictionary, Icon::Dictionary),
        (popup.icons.listen, Icon::Listen),
        (popup.icons.copy, Icon::Copy),
        (popup.icons.replace, Icon::Replace),
        (true, Icon::Pin),
        (true, Icon::Close),
    ];
    let count = 1 + buttons.iter().filter(|(on, _)| *on).count();
    let step =
        (14.0 * s * look.icon_scale * popup.icon_scale).min(body.width() / count as f32).min(body.height() * 0.5);
    let y = body.top() + step * 0.5;
    let start = body.right() - step * count as f32;
    let title = Rect::from_min_max(body.min, pos2(start - 3.0, body.top() + step));
    if title.is_positive() {
        let color = look.popup_text.gamma_multiply(0.8);
        let mut job =
            egui::text::LayoutJob::simple_singleline(labels.popup_title.clone(), FontId::proportional(9.0 * s), color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(title.width());
        let galley = p.layout_job(job);
        let pos = title.left_center() - vec2(0.0, galley.size().y * 0.5);
        p.with_clip_rect(title).galley(pos, galley, color);
    }
    p.text(
        pos2(start + step * 0.5, y),
        egui::Align2::CENTER_CENTER,
        "Aa",
        FontId::proportional(step * 0.55),
        look.popup_text,
    );
    for (i, (_, icon)) in buttons.into_iter().filter(|(on, _)| *on).enumerate() {
        let center = pos2(start + (i as f32 + 1.5) * step, y);
        icons::paint(
            p,
            Rect::from_center_size(center, egui::Vec2::splat(step * 0.68)),
            icon,
            look.icon(WidgetState::Normal),
        );
    }
    let line = body.top() + step + 1.0;
    p.line_segment([pos2(body.left(), line), pos2(body.right(), line)], Stroke::new(1.0, c(t.window.group_box)));
    sample_text(
        p,
        Rect::from_min_max(pos2(body.left() + 2.0, line + 3.0), body.max),
        &labels.translation,
        look.text_font().size * s * 0.78,
        look.popup_text,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use glossa_core::{
        theme::{builtin::*, Theme},
        Config,
    };

    fn render(cfg: &Config, theme: Theme) -> Vec<egui::epaint::ClippedShape> {
        let look = Look::new(theme, cfg);
        let labels = Labels {
            source: "Hello!".into(),
            translation: "Привет!".into(),
            from: "English".into(),
            to: "Русский".into(),
            translate: "Translate".into(),
            popup_title: "English to Russian".into(),
        };
        let ctx = egui::Context::default();
        let mut frame = ctx.run_ui(Default::default(), |ui| {
            ui.set_width(460.0);
            show(ui, &look, cfg, 164.0, &labels);
        });
        frame.textures_delta.clear();
        frame.shapes
    }

    #[test]
    fn draft_controls_change_the_painted_sample() {
        let mut cfg = Config::default();
        cfg.appearance.popup.backdrop = Backdrop::None;
        let baseline = render(&cfg, fluent_dark());
        let changes: [fn(&mut glossa_core::config::Appearance); 11] = [
            |a| a.text_scale = 1.75,
            |a| a.text_size = 24.0,
            |a| a.ui_scale = 1.35,
            |a| a.icon_scale = 2.0,
            |a| a.keyboard_scale = 1.5,
            |a| a.popup.icon_scale = 1.5,
            |a| a.popup.icons.copy = !a.popup.icons.copy,
            |a| a.popup.shade = 70,
            |a| a.popup.max_height = 80.0,
            |a| a.popup.auto_size = false,
            |a| a.popup.frame_thickness = 0.0,
        ];
        for (i, change) in changes.into_iter().enumerate() {
            let mut draft = cfg.clone();
            change(&mut draft.appearance);
            assert!(render(&draft, fluent_dark()) != baseline, "control {i}");
        }
    }

    #[test]
    fn large_controls_fit_a_short_preview_in_each_theme_family() {
        let classic = Theme::from_classic_value(&serde_json::json!({
            "Window": {"Normal": {"Back": "20", "Text": "bb"}}
        }))
        .unwrap();
        let mut cfg = Config::default();
        cfg.appearance.text_scale = 4.0;
        cfg.appearance.ui_scale = 2.0;
        cfg.appearance.icon_scale = 2.5;
        cfg.appearance.keyboard_scale = 3.0;
        cfg.appearance.popup.icon_scale = 2.5;
        cfg.appearance.popup.frame_thickness = 8.0;
        cfg.appearance.popup.max_height = 80.0;
        for theme in [glossa_dark(), glossa_light(), fluent_dark(), fluent_light(), mac_dark(), mac_light(), classic] {
            let shapes = render(&cfg, theme);
            assert!(shapes.len() > 30);
            assert!(shapes.iter().all(|s| s.clip_rect.is_positive()));
        }
    }
}
