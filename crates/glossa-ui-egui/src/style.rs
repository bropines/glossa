//! A [`Theme`] applied to egui.
//!
//! egui draws every widget from one `Visuals` struct with a style per
//! interaction state; a Glossa theme has the same idea with different names.
//! This module maps one onto the other and keeps the theme around for the
//! things egui has no slot for (popup frame, service tabs, custom title bar).

use egui::{Color32, CornerRadius, Margin, Shadow, Stroke, Visuals};
use glossa_core::config::Backdrop;
use glossa_core::theme::Surface;
use glossa_core::theme::{ControlStyle, Theme, WidgetState};
use glossa_core::Color;

pub fn c(color: Color) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r, color.g, color.b, color.a)
}

/// White or black, whichever reads on `fill` (an accent): a theme's own
/// accent text may not suit the system accent it picked up.
pub fn text_on(fill: Color32) -> Color32 {
    let fill = from32(fill);
    if fill.contrast(Color::BLACK) >= fill.contrast(Color::WHITE) {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

pub fn from32(c: Color32) -> Color {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    Color::rgba(r, g, b, a)
}

/// Snap a computed font size to the nearest whole pixel so glyphs stay
/// crisp at 100% scaling.
fn snap_font_size(size: f32) -> f32 {
    size.round()
}

/// The resolved look, cheap to clone into viewports.
#[derive(Clone)]
pub struct Look {
    pub theme: Theme,
    /// The popup's colours after applying the options' overrides.
    pub popup_back: Color32,
    pub popup_text: Color32,
    pub popup_frame: Color32,
    pub popup_frame_width: f32,
    pub popup_opacity: f32,
    pub text_size: f32,
    /// The text areas' own zoom (Ctrl+wheel over them), on top of
    /// `text_size`.
    pub text_scale: f32,
    /// Alpha for window and pane backgrounds (1.0 = opaque).
    pub window_alpha: f32,
    /// Multiplier for icon buttons (Options → Appearance).
    pub icon_scale: f32,
    /// The backdrop in effect for windows and for the popup: what the
    /// settings ask for, where the platform and renderer can show it.
    pub window_backdrop: Backdrop,
    pub popup_backdrop: Backdrop,
    /// The fill of lists, menus and tooltips: the theme's window colour,
    /// opaque. They float over other content and get no backdrop of their
    /// own, so the transparency slider and the backdrops leave them alone.
    pub overlay_back: Color32,
    /// Original surface colours. A clear backdrop has no RGB left after
    /// conversion to premultiplied alpha, so making it opaque gives black.
    pub solid_popup: Color32,
    pub solid_edit: Color32,
    secondary_text: Color32,
}

/// Backdrop state shared with detached overlay surfaces (dropdowns, menus)
/// that read it from egui's temp data during painting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlayBackdropInfo {
    pub backdrop: Backdrop,
    pub dark: bool,
    pub tint: u8,
    pub transparent_root: bool,
}

fn overlay_backdrop_id() -> egui::Id {
    egui::Id::unique("glossa-overlay-backdrop")
}

/// Read the overlay backdrop state last stored by [`Look::apply`].
pub fn overlay_backdrop_info(ctx: &egui::Context) -> Option<OverlayBackdropInfo> {
    ctx.data(|d| d.get_temp::<OverlayBackdropInfo>(overlay_backdrop_id()))
}

/// Whether window backdrops can show at all: on Windows with any renderer
/// (wgpu presents through DirectComposition when one is wanted; see
/// `choose_renderer` in `main.rs`), on macOS with OpenGL (wgpu's Metal layer
/// there is opaque).
pub fn backdrops_supported(cfg: &glossa_core::Config) -> bool {
    let shell = glossa_platform::shell::SHELL;
    if cfg.appearance.renderer == glossa_core::config::Renderer::OpenGl {
        shell.backdrops_with_gl
    } else {
        shell.backdrops_with_gpu
    }
}

/// Whether the main window has to be created with an alpha channel: child
/// windows can only be translucent if it is.
pub fn needs_transparent_root(cfg: &glossa_core::Config) -> bool {
    let a = &cfg.appearance;
    a.window_transparency > 0
        || (backdrops_supported(cfg) && (a.backdrop != Backdrop::None || a.popup.backdrop != Backdrop::None))
}

impl Look {
    pub fn new(theme: Theme, cfg: &glossa_core::Config) -> Look {
        Self::for_window(theme, cfg, true)
    }

    /// The alpha channel is fixed when the renderer starts. A live switch
    /// to glass on an opaque root must keep using solid surfaces until restart.
    pub fn for_window(mut theme: Theme, cfg: &glossa_core::Config, alpha: bool) -> Look {
        let p = &cfg.appearance.popup;
        // `accent = "system"` themes take the system's accent colour now.
        theme.resolve_system_accent(glossa_platform::appearance::system_accent().as_ref());
        let supported = alpha && backdrops_supported(cfg);
        let window_backdrop = if supported { cfg.appearance.backdrop } else { Backdrop::None };
        let popup_backdrop = if supported { p.backdrop } else { Backdrop::None };
        let base = theme.window.back.with_alpha(255);
        let overlay_back = c(base);
        let solid_edit = c(theme.edit.normal.back.with_alpha(255));
        let themed = cfg.appearance.custom_frame;
        let pick = |own: Option<Color>, theme_c: Color| if themed { theme_c } else { own.unwrap_or(theme_c) };
        let solid_popup = c(pick(p.back, theme.popup.back).with_alpha(255));
        // Disabled ink often has too little contrast for explanatory labels.
        let muted = theme.window.text_disabled.with_alpha(255);
        let secondary_text = c(if muted.contrast(base) >= glossa_core::theme::MIN_TEXT_CONTRAST {
            muted
        } else {
            let mixed = base.lerp(theme.window.text, 0.72);
            if mixed.contrast(base) >= glossa_core::theme::MIN_TEXT_CONTRAST {
                mixed
            } else {
                theme.window.text
            }
        });
        // With a backdrop the theme's fills turn translucent, so the material
        // shows through everywhere they are used.
        // The backdrop opacity settings thin them further.
        let fade = |c: Color, percent: u8| c.with_alpha((c.a as f32 * percent.min(100) as f32 / 100.0).round() as u8);
        if window_backdrop != Backdrop::None {
            let k = cfg.appearance.backdrop_opacity;
            theme.window.back = fade(theme.backdrop_fill(Surface::Window, window_backdrop), k);
            theme.window.client_back = fade(theme.backdrop_fill(Surface::Client, window_backdrop), k);
            let edit = fade(theme.backdrop_fill(Surface::Edit, window_backdrop), k);
            theme.edit.normal.back = edit;
        }
        if popup_backdrop != Backdrop::None {
            theme.popup.back = fade(theme.backdrop_fill(Surface::Popup, popup_backdrop), p.backdrop_opacity);
        }
        Look {
            popup_back: c(pick(p.back, theme.popup.back)),
            popup_text: c(pick(p.text, theme.popup.text)),
            popup_frame: c(pick(p.frame, theme.popup.frame)),
            popup_frame_width: p.frame_thickness,
            popup_opacity: p.opacity().min(theme.popup.opacity.max(0.1)).max(0.1),
            text_size: cfg.appearance.text_size,
            text_scale: glossa_core::config::clamp_text_scale(cfg.appearance.text_scale),
            icon_scale: cfg.appearance.icon_scale.clamp(0.75, 3.0),
            // A backdrop replaces the transparency slider for the body.
            window_alpha: if !alpha || window_backdrop != Backdrop::None {
                1.0
            } else {
                1.0 - cfg.appearance.window_transparency.min(90) as f32 / 100.0
            },
            window_backdrop,
            popup_backdrop,
            overlay_back,
            solid_edit,
            solid_popup,
            secondary_text,
            theme,
        }
    }

    pub fn accent(&self) -> Color32 {
        c(self.theme.accent)
    }

    pub fn text(&self) -> Color32 {
        c(self.theme.window.text)
    }

    pub fn weak_text(&self) -> Color32 {
        self.secondary_text
    }

    pub fn icon(&self, state: WidgetState) -> Color32 {
        c(self.theme.icon.get(state).main)
    }

    pub fn error(&self) -> Color32 {
        c(self.theme.error)
    }

    /// The colour of text saying something is in order ("Granted", "up to
    /// date").
    pub fn success(&self) -> Color32 {
        c(self.theme.success)
    }

    /// What marks the AI endpoints among the services.
    pub fn ai_accent(&self) -> Color32 {
        c(self.theme.ai)
    }

    /// Leave enough contrast to distinguish controls on a clear backdrop.
    pub fn control_fill(&self, colour: Color) -> Color32 {
        c(colour).gamma_multiply((f32::from(self.window_back().a()) / 255.0).max(0.45))
    }

    /// Light panels on a light theme stay raised instead of looking like
    /// dimmed fields. Retain the backdrop when the user thins the window.
    pub fn section_fill(&self) -> Color32 {
        if self.theme.dark {
            self.text().gamma_multiply(0.05)
        } else {
            let strength = (f32::from(self.window_back().a()) / 255.0).max(0.28);
            Color32::WHITE.gamma_multiply(0.70 * strength)
        }
    }

    pub fn edit_back(&self) -> Color32 {
        c(self.theme.edit.normal.back).gamma_multiply(self.window_alpha.max(0.3))
    }

    pub fn window_back(&self) -> Color32 {
        c(self.theme.window.back).gamma_multiply(self.window_alpha)
    }

    pub fn border(&self) -> Color32 {
        c(self.theme.window.border)
    }

    /// Corner radius for overlays, popups and dropdown menus.
    pub fn overlay_radius(&self) -> f32 {
        let r = if self.theme.metrics.overlay_radius > 0.0 {
            self.theme.metrics.overlay_radius
        } else {
            self.theme.metrics.button_radius
        };
        r.clamp(0.0, 12.0)
    }

    /// Corner radius to draw for a floating overlay window given the OS's
    /// rounding, root transparency and whether a blur backdrop is active.
    pub fn overlay_radius_for(&self, rounded_by_os: bool, has_transparent_root: bool, blurred: bool) -> f32 {
        if rounded_by_os || (has_transparent_root && !blurred) {
            self.overlay_radius()
        } else {
            0.0
        }
    }

    /// Fill for a floating surface (popup or detached dropdown): translucent
    /// when a blur backdrop is active, opaque otherwise.
    pub fn floating_surface_fill(&self, cfg: &glossa_core::config::PopupConfig, blurred: bool) -> Color32 {
        if blurred {
            self.popup_fill(cfg, blurred)
        } else {
            self.solid_popup
        }
    }

    /// Fill for overlays drawn inside an existing window.
    pub fn in_window_overlay_fill(&self) -> Color32 {
        self.overlay_back
    }

    /// Apply to an egui context: visuals, spacing, rounding.
    pub fn apply(&self, ctx: &egui::Context, ui_scale: f32) {
        let t = &self.theme;
        let mut v = if t.dark { Visuals::dark() } else { Visuals::light() };
        let radius = CornerRadius::same(t.metrics.button_radius.round().clamp(0.0, 20.0) as u8);
        let win_radius = CornerRadius::same(t.metrics.window_radius.round().clamp(0.0, 20.0) as u8);

        v.override_text_color = Some(c(t.window.text));
        // Sub-pixel binning renders each glyph at up to four fractional x
        // offsets, which blurs text and multiplies glyph atlas memory at 1x
        // scaling.
        v.text_options.subpixel_binning = ctx.pixels_per_point() > 1.25;
        v.panel_fill = self.window_back();
        v.weak_text_color = Some(self.weak_text());
        v.window_fill = self.in_window_overlay_fill();
        v.window_stroke = Stroke::new(t.metrics.border_width, c(t.window.border));
        v.window_corner_radius = win_radius;
        v.menu_corner_radius = CornerRadius::same(self.overlay_radius().round() as u8);
        v.extreme_bg_color = self.edit_back();
        v.text_edit_bg_color = Some(self.edit_back());
        v.faint_bg_color = self.control_fill(t.window.client_back);
        v.code_bg_color = v.faint_bg_color;
        v.hyperlink_color = c(t.link);
        v.error_fg_color = c(t.error);
        v.warn_fg_color = c(t.warning);
        v.selection.bg_fill = c(t.selection);
        v.selection.stroke = Stroke::new(1.0, c(t.accent));
        v.window_shadow = Shadow {
            offset: [0, 4],
            blur: 12,
            spread: 0,
            color: Color32::from_black_alpha(if t.dark { 110 } else { 50 }),
        };
        v.popup_shadow = Shadow {
            offset: [0, 3],
            blur: 8,
            spread: 0,
            color: Color32::from_black_alpha(if t.dark { 90 } else { 40 }),
        };

        let set = |w: &mut egui::style::WidgetVisuals, state: WidgetState| {
            let b = t.button.get(state);
            w.bg_fill = self.control_fill(b.back());
            w.weak_bg_fill = w.bg_fill;
            w.bg_stroke = Stroke::new(t.metrics.border_width, c(b.border));
            w.fg_stroke = Stroke::new(1.0, c(b.text));
            w.corner_radius = radius;
        };
        set(&mut v.widgets.inactive, WidgetState::Normal);
        set(&mut v.widgets.hovered, WidgetState::Hover);
        set(&mut v.widgets.active, WidgetState::Pressed);
        set(&mut v.widgets.open, WidgetState::Pressed);
        // egui draws `strong` text (dictionary headwords) in the pressed
        // widget's text colour, on the window body; a classic theme's white
        // pressed text vanished there. The body text reads on both.
        let pressed = t.button.get(WidgetState::Pressed).text;
        if pressed.contrast(t.window.back) < glossa_core::theme::MIN_GLYPH_CONTRAST {
            v.widgets.active.fg_stroke.color = c(t.window.text);
        }
        // Labels, separators and frames.
        v.widgets.noninteractive.bg_fill = self.window_back();
        v.widgets.noninteractive.weak_bg_fill = v.faint_bg_color;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, c(t.window.group_box));
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, c(t.window.text));
        v.widgets.noninteractive.corner_radius = radius;

        let fluent = t.metrics.controls == ControlStyle::Fluent;
        let mac = t.metrics.controls == ControlStyle::Mac;
        if fluent {
            fluent_visuals(&mut v, t, from32(self.overlay_back));
        }
        if mac {
            mac_visuals(&mut v, t, from32(self.overlay_back));
        }
        // egui keeps a dark and a light style and picks one per window by the
        // system theme that window reports; `set_visuals` fills only the one
        // in use at the moment. A window reporting the other theme (a light
        // system under a dark Glossa theme, or the system theme changing)
        // then drew with egui's defaults. Both get the theme, and the choice
        // is pinned to the theme's own darkness.
        ctx.set_theme(if t.dark { egui::Theme::Dark } else { egui::Theme::Light });
        ctx.all_styles_mut(|s| {
            s.visuals = v.clone();
            let sp = t.metrics.spacing.clamp(0.0, 24.0);
            let pad = t.metrics.padding.clamp(0.0, 24.0);
            s.spacing.item_spacing = egui::vec2(sp, sp * 0.75);
            s.spacing.button_padding = egui::vec2(pad + 2.0, pad * 0.5 + 1.0);
            s.spacing.window_margin = Margin::same(8);
            s.spacing.menu_margin = Margin::same(4);
            s.spacing.interact_size.y = (t.fonts.size * 2.0).max(22.0);
            s.interaction.tooltip_delay = 0.35;
            s.text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(snap_font_size(t.fonts.size * 1.33)));
            s.text_styles
                .insert(egui::TextStyle::Button, egui::FontId::proportional(snap_font_size(t.fonts.size * 1.33)));
            s.text_styles
                .insert(egui::TextStyle::Small, egui::FontId::proportional(snap_font_size(t.fonts.size * 1.1)));
            s.text_styles
                .insert(egui::TextStyle::Heading, egui::FontId::proportional(snap_font_size(t.fonts.size * 1.8)));
            s.text_styles
                .insert(egui::TextStyle::Monospace, egui::FontId::monospace(snap_font_size(t.fonts.size * 1.25)));
            if t.metrics.control_height > 0.0 {
                s.spacing.interact_size.y = t.metrics.control_height.clamp(16.0, 64.0);
            }
            if fluent {
                fluent_spacing(s, t);
            }
            if mac {
                mac_spacing(s, t);
            }
            // egui 0.37 rubber-bands trackpad scrolling past the edge. The
            // spring redraws a whole Options page every frame while it
            // settles, which stutters badly there; a mouse wheel (Windows)
            // never triggers it. Stop at the edge as before. After the
            // Fluent and macOS spacing, which replace the whole scroll style.
            s.spacing.scroll.kinetic.rubber_band = false;
        });
        ctx.set_zoom_factor(ui_scale.clamp(0.5, 3.0));
        let info = OverlayBackdropInfo {
            backdrop: if self.popup_backdrop != Backdrop::None { self.popup_backdrop } else { self.window_backdrop },
            dark: t.dark,
            tint: (self.popup_opacity * 100.0).round() as u8,
            transparent_root: self.window_backdrop != Backdrop::None
                || self.popup_backdrop != Backdrop::None
                || self.window_alpha < 1.0,
        };
        ctx.data_mut(|d| d.insert_temp(overlay_backdrop_id(), info));
    }

    /// Apply the theme opacity before shading, just as on the live popup.
    pub fn popup_fill(&self, cfg: &glossa_core::config::PopupConfig, blurred: bool) -> Color32 {
        let back = from32(self.popup_back);
        let back = back.with_alpha((back.a as f32 * self.popup_opacity).round() as u8);
        c(cfg.shaded(back, blurred))
    }

    /// The font for the text areas: the source and translation panes, the
    /// popup's text, the OCR result. Follows the text zoom.
    pub fn text_font(&self) -> egui::FontId {
        egui::FontId::proportional(snap_font_size(self.text_size * 1.33 * self.text_scale))
    }

    /// The text areas' font at its set size, without the zoom: for fields
    /// that sit among the controls (the dictionary's query box).
    pub fn field_font(&self) -> egui::FontId {
        egui::FontId::proportional(snap_font_size(self.text_size * 1.33))
    }
}

/// WinUI 3's conventions on top of the colours [`Look::apply`] mapped; see
/// `docs/research/fluent.md` for where each number comes from.
/// `base` is the theme's window colour before a backdrop made it clear.
fn fluent_visuals(v: &mut Visuals, t: &Theme, base: Color) {
    let w = &mut v.widgets;
    for state in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        // WinUI controls change fill, never size, between states.
        state.expansion = 0.0;
    }
    // Secondary text (hints, captions): TextFillColorSecondary, about
    // three quarters of the way from the base to the primary text.
    // Mixed from the opaque window colour: under Mica `window.back` is
    // clear, and the text came out half transparent.
    v.weak_text_color = Some(c(base.lerp(t.window.text, 0.75)));
    // The caret is a 1 px line in the text colour, not the accent.
    v.text_cursor.stroke = Stroke::new(1.0, c(t.window.text));
    // The part of a slider's track before the thumb is accent-filled.
    v.slider_trailing_fill = true;
    // Flyouts sit at elevation 32, windows and dialogs at 128: Fluent 2's
    // shadow16 and shadow28 key shadows, twice as dark on dark themes.
    let alpha = if t.dark { 71 } else { 36 };
    v.popup_shadow = Shadow { offset: [0, 8], blur: 16, spread: 0, color: Color32::from_black_alpha(alpha) };
    v.window_shadow = Shadow { offset: [0, 14], blur: 28, spread: 0, color: Color32::from_black_alpha(alpha) };
}

/// WinUI 3's sizes; the 32 px control height comes from
/// `metrics.control_height`.
fn fluent_spacing(s: &mut egui::Style, t: &Theme) {
    let body = t.fonts.size * 1.33;
    let sp = &mut s.spacing;
    // ButtonPadding is 11,5,11,6 (ComboBoxPadding 12,5,0,7); 10 across
    // keeps the main window's language row from crowding its Translate
    // button at the default width, and the 32 px height comes from
    // `control_height` either way.
    sp.button_padding = egui::vec2(10.0, 5.0);
    // 8 px between controls side by side; rows of 32 px controls 4 px apart.
    sp.item_spacing = egui::vec2(8.0, 4.0);
    // MenuFlyoutPresenter: items inset 4 px from the flyout's edge.
    sp.menu_margin = Margin::same(4);
    // WinUI's check box is 20 px with a 12 px glyph, 8 px from its label;
    // egui sizes combo box arrows from the same setting, and at 20 they
    // would be twice WinUI's chevron, so 16 / 10.
    sp.icon_width = 16.0;
    sp.icon_width_inner = 10.0;
    sp.icon_spacing = 8.0;
    // SliderTrackThemeHeight 4.
    sp.slider_rail_height = 4.0;
    // ScrollBar: a 2 px indicator that widens to a 6 px thumb under the
    // pointer, 2 px off the edge, the thumb at least 30 px long.
    sp.scroll = egui::style::ScrollStyle {
        bar_width: 6.0,
        floating_width: 2.0,
        bar_inner_margin: 2.0,
        bar_outer_margin: 2.0,
        handle_min_length: 30.0,
        dormant_handle_opacity: 0.35,
        active_handle_opacity: 0.55,
        interact_handle_opacity: 0.7,
        interact_background_opacity: 0.3,
        ..egui::style::ScrollStyle::floating()
    };
    // The type ramp: caption 12, body 14, subtitle 20 (for a 14 px body).
    s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(snap_font_size(body * 12.0 / 14.0)));
    s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(snap_font_size(body * 20.0 / 14.0)));
}

/// AppKit's conventions (Apple's Human Interface Guidelines) on top of the
/// colours [`Look::apply`] mapped.
/// `base` is the theme's window colour before a backdrop made it clear.
fn mac_visuals(v: &mut Visuals, t: &Theme, base: Color) {
    let w = &mut v.widgets;
    for state in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        // AppKit controls never grow under the pointer.
        state.expansion = 0.0;
    }
    // secondaryLabelColor: hints and captions. Mixed from the opaque window
    // colour: under a backdrop `window.back` is clear, and the text came
    // out half transparent.
    v.weak_text_color = Some(c(base.lerp(t.window.text, 0.6)));
    // Since macOS 14 the insertion point takes the accent colour.
    v.text_cursor.stroke = Stroke::new(1.5, c(t.accent));
    // A slider's track is accent-filled up to the knob.
    v.slider_trailing_fill = true;
    // Menus and popovers float on a wide, soft shadow; windows on a deeper one.
    let alpha = if t.dark { 120 } else { 50 };
    v.popup_shadow = Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(alpha) };
    v.window_shadow = Shadow { offset: [0, 12], blur: 32, spread: 0, color: Color32::from_black_alpha(alpha) };
}

/// AppKit's sizes at the regular control size; the 24 pt control height
/// comes from `metrics.control_height`.
fn mac_spacing(s: &mut egui::Style, t: &Theme) {
    let body = t.fonts.size * 1.33;
    let sp = &mut s.spacing;
    sp.button_padding = egui::vec2(10.0, 3.0);
    // 8 pt between controls side by side, 6 pt between rows.
    sp.item_spacing = egui::vec2(8.0, 6.0);
    // Menu items are inset 5 pt from the menu's edge.
    sp.menu_margin = Margin::same(5);
    // A 14 pt check box with its mark, 6 pt from its label.
    sp.icon_width = 14.0;
    sp.icon_width_inner = 8.0;
    sp.icon_spacing = 6.0;
    sp.slider_rail_height = 4.0;
    // Overlay scroll bars: a thin rounded thumb over the content that
    // widens under the pointer.
    sp.scroll = egui::style::ScrollStyle {
        bar_width: 8.0,
        floating_width: 4.0,
        bar_inner_margin: 2.0,
        bar_outer_margin: 2.0,
        handle_min_length: 24.0,
        dormant_handle_opacity: 0.25,
        active_handle_opacity: 0.5,
        interact_handle_opacity: 0.7,
        interact_background_opacity: 0.0,
        ..egui::style::ScrollStyle::floating()
    };
    // The type ramp at a 13 pt body: small 11, title 17.
    s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(snap_font_size(body * 11.0 / 13.0)));
    s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(snap_font_size(body * 17.0 / 13.0)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_convert_both_ways() {
        // Opaque colours are exact; translucent ones go through egui's
        // premultiplied storage and may move by one step.
        let col = Color::rgb(10, 20, 30);
        assert_eq!(from32(c(col)), col);
        let translucent = from32(c(Color::rgba(10, 20, 30, 200)));
        assert_eq!(translucent.a, 200);
        assert!((translucent.b as i32 - 30).abs() <= 1);
    }

    #[test]
    fn transparent_surfaces_keep_the_original_palette_for_opaque_windows() {
        let mut cfg = glossa_core::Config::default();
        cfg.appearance.window_transparency = 70;
        cfg.appearance.backdrop = Backdrop::Acrylic;
        cfg.appearance.backdrop_opacity = 0;
        cfg.appearance.popup.backdrop = Backdrop::Mica;
        cfg.appearance.popup.backdrop_opacity = 0;
        cfg.appearance.custom_frame = true;
        for t in glossa_core::theme::builtin::all() {
            let look = Look::new(t.clone(), &cfg);
            assert_eq!(look.overlay_back, c(t.window.back.with_alpha(255)));
            assert_eq!(look.solid_edit, c(t.edit.normal.back.with_alpha(255)));
            assert_eq!(look.floating_surface_fill(&cfg.appearance.popup, false), c(t.popup.back.with_alpha(255)));
            let solid = Look::for_window(t, &cfg, false);
            assert_eq!(solid.window_back(), solid.overlay_back);
            assert_eq!(solid.edit_back(), solid.solid_edit);
            assert_eq!(solid.window_backdrop, Backdrop::None);
            assert_eq!(solid.popup_backdrop, Backdrop::None);
        }
    }

    #[test]
    fn accent_text_uses_the_more_readable_ink() {
        for accent in [Color::rgb(235, 87, 42), Color::grey(119), Color::rgb(0, 60, 170)] {
            assert!(from32(text_on(c(accent))).contrast(accent) >= glossa_core::theme::MIN_TEXT_CONTRAST);
        }
    }

    #[test]
    fn secondary_text_stays_opaque_under_a_backdrop() {
        let mut cfg = glossa_core::Config::default();
        cfg.appearance.backdrop = Backdrop::Mica;
        for theme in [glossa_core::theme::builtin::fluent_dark(), glossa_core::theme::builtin::mac_light()] {
            let name = theme.name.clone();
            let ctx = egui::Context::default();
            Look::new(theme, &cfg).apply(&ctx, 1.0);
            let weak = ctx.global_style().visuals.weak_text_color.expect("set by the theme");
            assert_eq!(weak.a(), 255, "{name}");
        }
    }

    #[test]
    fn controls_follow_window_transparency_without_fading_text() {
        use glossa_core::theme::builtin::*;
        let classic = Theme::from_classic_value(&serde_json::json!({
            "Window": {"Normal": {"Back": "20", "Text": "bb"}},
            "Button": {"Normal": {"BackTop": "57", "BackBottom": "57", "Text": "bb"}}
        }))
        .unwrap();
        for theme in [glossa_dark(), glossa_light(), fluent_dark(), fluent_light(), mac_dark(), mac_light(), classic] {
            let mut cfg = glossa_core::Config::default();
            cfg.appearance.backdrop = Backdrop::None;
            cfg.appearance.window_transparency = 60;
            let ctx = egui::Context::default();
            let look = Look::new(theme, &cfg);
            look.apply(&ctx, 1.0);
            let style = ctx.global_style();
            let w = &style.visuals.widgets;
            for state in [&w.inactive, &w.hovered, &w.active, &w.open] {
                assert!(state.weak_bg_fill.a() < 255);
                assert_eq!(state.fg_stroke.color.a(), 255);
            }
            assert_eq!(style.visuals.window_fill.a(), 255);
        }
    }

    #[test]
    fn lists_and_menus_stay_opaque_under_transparency_and_backdrops() {
        let mut cfg = glossa_core::Config::default();
        cfg.appearance.window_transparency = 60;
        cfg.appearance.backdrop = Backdrop::Acrylic;
        let look = Look::new(glossa_core::theme::builtin::fluent_dark(), &cfg);
        assert_eq!(look.overlay_back.a(), 255);
        let ctx = egui::Context::default();
        look.apply(&ctx, 1.0);
        assert_eq!(ctx.global_style().visuals.window_fill.a(), 255);
    }

    #[test]
    fn popup_colours_follow_the_theme_while_window_style_is_on() {
        let mut cfg = glossa_core::Config::default();
        cfg.appearance.popup.back = Some(Color::WHITE);
        let theme = glossa_core::theme::builtin::glossa_dark();
        let themed = Look::new(theme.clone(), &cfg);
        assert_eq!(themed.popup_back, c(theme.popup.back));
        cfg.appearance.custom_frame = false;
        let own = Look::new(theme, &cfg);
        assert_eq!(own.popup_back, Color32::WHITE);
    }

    #[test]
    fn font_sizes_snap_to_whole_pixels() {
        assert_eq!(snap_font_size(10.5 * 1.33), 14.0);
        assert_eq!(snap_font_size(10.5 * 1.1), 12.0);
        assert_eq!(snap_font_size(10.5 * 1.8), 19.0);
        assert_eq!(snap_font_size(10.5 * 1.25), 13.0);
    }

    #[test]
    fn overlay_radius_and_floating_surface_fill() {
        let mut cfg = glossa_core::Config::default();
        cfg.appearance.custom_frame = false;
        cfg.appearance.popup.back = Some(Color::rgba(30, 40, 50, 128));
        let look = Look::new(glossa_core::theme::builtin::fluent_dark(), &cfg);
        let r = look.overlay_radius();
        assert!(r > 0.0 && r <= 12.0);
        // Win10 opaque -> 0.
        assert_eq!(look.overlay_radius_for(false, false, false), 0.0);
        // Win10 transparent unblurred -> radius.
        assert_eq!(look.overlay_radius_for(false, true, false), r);
        // Win10/11 blurred without OS rounding -> 0.
        assert_eq!(look.overlay_radius_for(false, true, true), 0.0);
        assert_eq!(look.overlay_radius_for(false, false, true), 0.0);
        // macOS / Win11 rounded by OS -> radius even when blurred.
        assert_eq!(look.overlay_radius_for(true, false, false), r);
        assert_eq!(look.overlay_radius_for(true, true, true), r);
        // Unblurred floating surfaces are opaque.
        assert_eq!(look.floating_surface_fill(&cfg.appearance.popup, false).a(), 255);
    }
}
