//! The selection popup.
//!
//! Built to match what the classic program does (see
//! `docs/research/classic-behaviour.md`): it opens at the mouse pointer offset
//! by 15 px, is 350–600 px wide depending on the text, has a one-line header
//! "`<From>` to `<To>` (`<Service>`)" with favourite / dictionary / listen / copy /
//! replace icons, shows only the translation, shows a strip of service tabs
//! while the pointer is over it, and hides itself a few seconds after the
//! pointer leaves — unless it was dragged, which pins it.
//!
//! Beyond the classic one: the space for the service strip is always kept, so
//! the window does not jump when the pointer enters; it can be dragged by any
//! empty spot and resized from its edges, and a size the user gave it is
//! remembered until reset with the button next to the close one.

use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{vec2, Color32, RichText, Sense};
use glossa_core::{Action, Capabilities, Error, LangId, LangPair};
use glossa_engine::{Slot, TranslateOptions, TranslationOutcome};

use glossa_platform::window::Monitor;

use crate::app::GlossaApp;
use crate::icons::{self, Icon};

/// The smallest the popup window may be, in points.
const MIN_SIZE: egui::Vec2 = egui::vec2(160.0, 48.0);

pub struct PopupState {
    pub source: String,
    pub job: u64,
    pub outcome: Option<Arc<TranslationOutcome>>,
    pub error: Option<crate::errors::ErrorView>,
    pub busy: bool,
    /// While a streaming service writes: the translation so far.
    pub partial: Option<String>,
    pub service: String,
    /// Screen position of the window's top-left, in points.
    pub pos: egui::Pos2,
    screen: Option<Monitor>,
    checked_at: Instant,
    first_frame: bool,
    check_native: Option<Instant>,
    pub size: egui::Vec2,
    /// The size the window is created with. Later sizes go to the window as
    /// commands only: the builder is rebuilt every frame, and egui turns any
    /// change of its size into a resize, so a size that lagged a frame behind
    /// the user's edge drag (macOS) resized the window back to it, the popup
    /// adopted that, and the two fought every frame.
    pub created_size: egui::Vec2,
    /// An initial Wayland configure can restore the creation size after
    /// the first fit. Bound retries when the compositor constrains the size.
    fit_retries: u8,
    pub pinned: bool,
    /// The pointer position it was opened at, in physical pixels, while it is
    /// placed automatically (kept on screen as its size changes). `None` once
    /// it sits where the user put it.
    pub cursor_px: Option<(i32, i32)>,
    /// The user dragged it: remember where it ends up.
    pub moved: bool,
    /// A size the user gave it by dragging an edge; replaces automatic sizing
    /// until reset.
    pub user_size: Option<egui::Vec2>,
    /// An edge drag started: adopt whatever size the window takes.
    pub resizing: bool,
    /// When the program last set the window's size itself (opening it, or
    /// fitting it to the text); a size change long after that is the
    /// user's.
    pub sized_at: Instant,
    /// Last time the pointer was over the popup (or it was opened).
    pub last_hover: Instant,
    pub hovered: bool,
    pub favorite: bool,
    /// A result from the OCR watch, shown without a translation round trip.
    pub from_ocr: bool,
    /// The direction asked for: automatic (smart) unless a target was
    /// picked in the header, or the languages swapped there.
    pub pair: LangPair,
}

const ID: &str = "glossa-popup";

/// The header's language list.
fn target_menu_id() -> egui::Id {
    egui::Id::unique("glossa-popup-target")
}
/// Unique among Glossa's windows: backdrops find the window by its title.
const POPUP_TITLE: &str = "Glossa popup";

pub fn viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of(ID)
}

/// Open (or reuse) the popup for `text`, near the pointer.
pub fn open(app: &mut GlossaApp, text: String, cursor: Option<(i32, i32)>) {
    let text = text.trim().to_owned();
    if text.is_empty() {
        return;
    }
    app.fonts.ensure(&app.ctx, &text);
    let service = popup_service(app);
    let (pos, cursor_px, screen, initial) = anchor(app, cursor, None);
    let min_w = app.cfg.appearance.popup.min_width;
    let pair = popup_pair(app);
    let job = translate(app, &text, &service, pair);
    if app.cfg.appearance.popup.open_main_too {
        app.main.source = text.clone();
        app.translate_main();
        app.show_main_unfocused();
    }
    let now = Instant::now();
    // A language list left open by the last popup goes with it.
    crate::dropdown::close(&app.ctx, target_menu_id());
    tracing::debug!(
        job,
        chars = text.chars().count(),
        ?pos,
        ?cursor_px,
        min_w,
        main_visible = app.main_visible,
        activate_on_open = app.cfg.appearance.popup.activate_on_open,
        auto_position = app.cfg.appearance.popup.auto_position,
        "popup requested"
    );
    app.popup = Some(PopupState {
        source: text,
        job,
        outcome: None,
        error: None,
        busy: true,
        partial: None,
        service,
        pos,
        screen,
        checked_at: now,
        first_frame: true,
        check_native: None,
        size: initial,
        created_size: initial,
        pinned: false,
        cursor_px,
        moved: false,
        user_size: remembered_size(app),
        resizing: false,
        sized_at: now,
        fit_retries: 0,
        last_hover: now,
        hovered: false,
        favorite: false,
        from_ocr: false,
        pair,
    });
    app.ctx.request_repaint();
}

/// Show a ready-made result (from the OCR watch) in the popup.
pub fn show_text(app: &mut GlossaApp, source: String, outcome: Option<Arc<TranslationOutcome>>, near: (i32, i32)) {
    app.fonts.ensure(&app.ctx, &source);
    if let Some(o) = &outcome {
        app.fonts.ensure(&app.ctx, &o.translation.text);
    }
    let now = Instant::now();
    let keep = app.popup.as_ref().filter(|p| p.from_ocr);
    let pinned = keep.is_some_and(|p| p.pinned);
    let (pos, cursor_px, screen, initial) = anchor(app, Some(near), keep.map(|p| p.pos));
    // A language list left open by the last popup goes with it.
    crate::dropdown::close(&app.ctx, target_menu_id());
    app.popup = Some(PopupState {
        source,
        job: 0,
        busy: false,
        partial: None,
        error: None,
        service: outcome.as_ref().map(|o| o.translation.provider_id.clone()).unwrap_or_default(),
        outcome,
        pos,
        screen,
        checked_at: now,
        first_frame: true,
        check_native: None,
        size: initial,
        created_size: initial,
        pinned,
        cursor_px,
        moved: false,
        user_size: remembered_size(app),
        resizing: false,
        sized_at: now,
        fit_retries: 0,
        last_hover: now,
        hovered: false,
        favorite: false,
        from_ocr: true,
        pair: popup_pair(app),
    });
    app.ctx.request_repaint();
}

fn popup_service(app: &GlossaApp) -> String {
    let s = &app.cfg.services;
    if !s.popup_active.is_empty() && s.enabled.contains(&s.popup_active) {
        s.popup_active.clone()
    } else {
        s.active.clone()
    }
}

/// The direction a new popup translates in: the smart direction (first
/// language <-> second), or into the target picked in a popup's header.
fn popup_pair(app: &GlossaApp) -> LangPair {
    LangPair::new(LangId::AUTO, app.popup_target.unwrap_or(LangId::AUTO))
}

fn translate(app: &mut GlossaApp, text: &str, service: &str, pair: LangPair) -> u64 {
    let opts = TranslateOptions { provider: Some(service.to_owned()).filter(|s| !s.is_empty()), ..Default::default() };
    app.engine.translate_async(Slot::Popup, text.to_owned(), pair, opts)
}

/// Where the popup opens, in points, and the pointer position to keep it
/// placed against (see [`PopupState::cursor_px`]).
///
/// With "auto position" on: pointer + 15 px, flipped to the other side of the
/// pointer near the screen's edges once its size is known. Off: where the
/// user last left it, if they ever moved it.
fn anchor(
    app: &GlossaApp,
    cursor: Option<(i32, i32)>,
    keep: Option<egui::Pos2>,
) -> (egui::Pos2, Option<(i32, i32)>, Option<Monitor>, egui::Vec2) {
    let saved = keep.or_else(|| {
        if app.cfg.appearance.popup.auto_position {
            return None;
        }
        app.cfg.windows.get(REMEMBERED).map(|g| egui::pos2(g.x, g.y))
    });
    let cursor = cursor.or_else(glossa_platform::window::cursor_position).unwrap_or((200, 200));
    let initial = remembered_size(app).unwrap_or_else(|| vec2(app.cfg.appearance.popup.min_width, 60.0));
    if app.native_wayland() {
        return (egui::Pos2::ZERO, None, None, initial.max(MIN_SIZE));
    }
    placement(&glossa_platform::window::monitors(), saved, cursor, initial)
}

fn work(m: Monitor) -> egui::Rect {
    let r = if m.work_area.is_empty() { m.bounds() } else { m.work_area };
    let scale = m.desktop_scale();
    egui::Rect::from_min_size(egui::pos2(r.x / scale, r.y / scale), vec2(r.width, r.height) / scale)
}

/// Saved origins use the old window's logical units. An unplugged monitor,
/// a DPI change or a gap in the desktop must never strand the title bar.
fn placement(
    monitors: &[Monitor],
    saved: Option<egui::Pos2>,
    cursor: (i32, i32),
    initial: egui::Vec2,
) -> (egui::Pos2, Option<(i32, i32)>, Option<Monitor>, egui::Vec2) {
    let saved = saved.filter(|p| p.is_finite());
    let restored = saved.and_then(|p| {
        monitors.iter().find(|m| {
            let scale = m.desktop_scale();
            m.contains(p.x * scale, p.y * scale)
        })
    });
    let screen = restored
        .or_else(|| monitors.iter().find(|m| m.contains(cursor.0 as f32, cursor.1 as f32)))
        .or_else(|| monitors.iter().find(|m| m.is_primary))
        .or_else(|| monitors.first())
        .copied();
    let size = initial.min(screen.map_or(egui::Vec2::INFINITY, |m| work(m).size().floor())).max(MIN_SIZE);
    let point = restored.is_none().then_some(cursor);
    let pos = placed(screen, point, saved.unwrap_or_default(), size);
    (pos, point, screen, size)
}

fn placed(screen: Option<Monitor>, cursor: Option<(i32, i32)>, pos: egui::Pos2, size: egui::Vec2) -> egui::Pos2 {
    if let Some((x, y)) = cursor {
        let scale = screen.map_or(1.0, |m| m.desktop_scale());
        let anchor = glossa_core::ocr::Rect::new(x as f32, y as f32, 15.0 * scale, 15.0 * scale);
        // Keep the pointer's monitor even when the offset crosses the seam.
        let (x, y) = glossa_platform::window::place_popup(anchor, (size.x * scale, size.y * scale), screen.as_slice());
        return egui::pos2(x / scale, y / scale);
    }
    let Some(area) = screen.map(work) else { return pos };
    pos.max(area.min).min((area.max - size).max(area.min))
}

/// The key in `config.windows` for where the user last put the popup.
const REMEMBERED: &str = "popup";
/// The key for a size the user gave it.
const REMEMBERED_SIZE: &str = "popup-size";

fn remembered_size(app: &GlossaApp) -> Option<egui::Vec2> {
    app.cfg.windows.get(REMEMBERED_SIZE).map(|g| vec2(g.width, g.height)).filter(|s| s.x >= 120.0 && s.y >= 40.0)
}

impl PopupState {
    pub fn on_result(
        &mut self,
        job: u64,
        result: Result<Arc<TranslationOutcome>, Arc<Error>>,
        message: Option<crate::errors::ErrorView>,
    ) {
        if job != self.job {
            return;
        }
        self.busy = false;
        self.partial = None;
        match result {
            Ok(o) => {
                tracing::debug!(job, chars = o.translation.text.chars().count(), "popup translation ready");
                self.outcome = Some(o);
                self.error = None;
            }
            Err(e) => {
                tracing::debug!(job, error = %e, "popup translation failed");
                self.error = message;
            }
        }
        self.last_hover = Instant::now();
    }

    pub fn on_progress(&mut self, job: u64, text: String) {
        if job == self.job && self.busy {
            self.partial = Some(text);
        }
    }

    pub fn on_detached(&mut self, _job: u64, _result: Result<Arc<TranslationOutcome>, Arc<Error>>) {}

    fn title(&self, app: &GlossaApp) -> String {
        // The service that answered, which is not the one asked when the
        // engine fell back to the next.
        let answered = self.outcome.as_ref().filter(|_| !self.busy).map(|o| o.translation.provider_id.as_str());
        let service_name = answered
            .and_then(|id| service_name(app, id))
            .or_else(|| service_name(app, &self.service))
            .unwrap_or_default();
        match &self.outcome {
            Some(o) => {
                let short = short_service(&service_name);
                app.locale.fmt_args(
                    "popup.title_direction",
                    &[crate::langs::name(o.pair.from).as_str(), crate::langs::name(o.pair.to).as_str(), &short],
                )
            }
            None if self.busy => app.t("msg.translating"),
            None => service_name,
        }
    }
}

fn service_name(app: &GlossaApp, id: &str) -> Option<String> {
    app.engine.registry().get(id).map(|p| p.info().name.clone())
}

/// "From Bing: Google Translate did not answer", when the engine fell back
/// to another service, with each failure's reason for the tooltip.
fn fallback_note(app: &GlossaApp, o: &TranslationOutcome) -> Option<(String, String)> {
    if o.failed.is_empty() {
        return None;
    }
    let name = |id: &str| service_name(app, id).unwrap_or_else(|| id.to_owned());
    let failed: Vec<String> = o.failed.iter().map(|(id, _)| name(id)).collect();
    let note = app.locale.fmt_args("popup.answered_instead", &[&name(&o.translation.provider_id), &failed.join(", ")]);
    let why = o.failed.iter().map(|(id, e)| format!("{}: {e}", name(id))).collect::<Vec<_>>().join("\n");
    Some((note, why))
}

/// "Microsoft Translator" -> "Microsoft": the header has little room.
fn short_service(name: &str) -> String {
    name.trim_end_matches(" Translator").trim_end_matches(" Translate").to_owned()
}

/// Auto-hide. A press outside closes it instead when that is on
/// (`mouse::on_press`).
pub fn tick(app: &mut GlossaApp) {
    let Some(p) = app.popup.as_ref() else { return };
    let delay = app.cfg.appearance.popup.auto_hide_secs;
    let by_click = app.closes_on_outside_click();
    if p.pinned || p.hovered || p.busy || delay == 0 || by_click {
        return;
    }
    let left = Duration::from_secs(delay as u64).saturating_sub(p.last_hover.elapsed());
    if left.is_zero() {
        tracing::debug!(job = p.job, delay, "popup closed by auto-hide");
        app.popup = None;
    } else {
        app.ctx.request_repaint_after(left);
    }
}

pub fn show(app: &mut GlossaApp, ctx: &egui::Context) {
    let Some(mut state) = app.popup.take() else { return };
    if !app.native_wayland() && state.checked_at.elapsed() >= Duration::from_secs(2) {
        state.checked_at = Instant::now();
        let monitors = glossa_platform::window::monitors();
        if !monitors.is_empty() && state.screen.is_none_or(|m| !monitors.contains(&m)) {
            let cursor = glossa_platform::window::cursor_position().unwrap_or_default();
            let (pos, point, screen, size) = placement(&monitors, Some(state.pos), cursor, state.size);
            state.screen = screen;
            state.pos = pos;
            state.cursor_px = point;
            state.moved = false;
            state.resizing = false;
            state.size = size;
            state.created_size = size;
            state.sized_at = Instant::now();
            tracing::debug!(?screen, ?pos, "popup adjusted to changed desktop");
        }
    }
    let cfg = &app.cfg.appearance.popup;
    let builder = egui::ViewportBuilder::default()
        .with_title(POPUP_TITLE)
        .with_decorations(false)
        .with_resizable(true)
        .with_min_inner_size(MIN_SIZE)
        .with_taskbar(false)
        .with_window_level(egui::WindowLevel::AlwaysOnTop)
        // macOS's OpenGL refuses a translucent window unless the main window
        // was made with an alpha channel; it would not open at all.
        .with_transparent(!glossa_platform::shell::SHELL.transparency_needs_alpha_root || app.transparent_root())
        .with_active(cfg.activate_on_open)
        .with_position(state.pos)
        .with_inner_size(state.created_size);
    let mut close = false;
    let mut desired = state.size;
    let mut outer: Option<egui::Rect> = None;
    let mut inner: Option<egui::Rect> = None;
    ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
        let _trace = crate::frametrace::begin(ui.ctx(), "popup");
        let (c, r) = body(app, ui, &mut state);
        close = c;
        desired = r;
        outer = ui.input(|i| i.viewport().outer_rect);
        // Wayland provides a local extent but no desktop coordinates.
        inner = ui.input(|i| i.viewport().inner_rect.or_else(|| app.native_wayland().then(|| i.viewport_rect())));
    });
    if state.first_frame {
        state.first_frame = false;
        glossa_platform::window::guard_popup_drag(POPUP_TITLE);
        if !app.native_wayland() {
            state.check_native = Some(Instant::now() + Duration::from_millis(180));
        }
        tracing::debug!(job = state.job, ?outer, ?inner, screen = ?state.screen, ?desired, "popup first UI pass");
    }
    if let Some(deadline) = state.check_native {
        if Instant::now() >= deadline {
            state.check_native = None;
            if !close && !state.moved && !state.resizing {
                glossa_platform::window::check_popup(POPUP_TITLE);
            }
        } else {
            ctx.request_repaint_after(deadline.saturating_duration_since(Instant::now()));
        }
    }
    // Where the system itself resizes a borderless window by its edges
    // (macOS), our edge strips never see the drag: a size the window takes
    // well after we last set one, with the pointer just over it, is the
    // user's too.
    // A slow Wayland configure can arrive well after 400 ms. Only
    // adopt an explicit edge drag there, or a stale size gets pinned.
    if !app.native_wayland()
        && !state.resizing
        && state.sized_at.elapsed() > Duration::from_millis(400)
        && state.last_hover.elapsed() < Duration::from_secs(2)
        && inner.is_some_and(|r| (r.size() - state.size.max(MIN_SIZE)).length() > 1.0)
    {
        state.resizing = true;
        state.pinned = true;
    }
    // After an edge drag, the size the window has is the user's: keep it
    // (and remember it for the next popup).
    if state.resizing {
        if let Some(r) = inner.filter(|r| (r.size() - state.size).length() > 1.0) {
            let size = r.size();
            state.size = size;
            state.user_size = Some(size);
            desired = size;
            state.cursor_px = None;
            let g =
                glossa_core::config::WindowGeometry { x: 0.0, y: 0.0, width: size.x, height: size.y, maximized: false };
            app.cfg.windows.insert(REMEMBERED_SIZE.into(), g);
        }
    }
    // Once dragged, remember where it went (for "auto position" off), and
    // stop placing it automatically.
    if state.moved {
        state.cursor_px = None;
        if let Some(o) = outer {
            let g = glossa_core::config::WindowGeometry {
                x: o.min.x,
                y: o.min.y,
                width: o.width(),
                height: o.height(),
                maximized: false,
            };
            if app.cfg.windows.get(REMEMBERED) != Some(&g) {
                app.cfg.windows.insert(REMEMBERED.into(), g);
            }
        }
    }
    app.child_backdrop(POPUP_TITLE, true);
    let radius = app.look.overlay_radius();
    app.round_child(POPUP_TITLE, radius);
    app.float_child(POPUP_TITLE);
    if close {
        tracing::debug!(job = state.job, "popup closed");
        return;
    }
    // Fit the window to its content, and keep it on screen at its new size.
    let changed = (desired - state.size).length() > 1.0;
    let actual = inner.map(|r| r.size());
    if changed || retry_fit(&mut state.fit_retries, actual, desired, state.resizing) {
        if changed && app.native_wayland() {
            state.fit_retries = 3;
        }
        tracing::trace!(?desired, old = ?state.size, "popup resized");
        state.size = desired;
        state.sized_at = Instant::now();
        ctx.send_viewport_cmd_to(viewport_id(), egui::ViewportCommand::InnerSize(desired));
        if !state.moved && !state.resizing && !app.native_wayland() {
            let pos = placed(state.screen, state.cursor_px, state.pos, desired);
            if (pos - state.pos).length() > 1.0 {
                state.pos = pos;
                ctx.send_viewport_cmd_to(viewport_id(), egui::ViewportCommand::OuterPosition(pos));
            }
        }
    }
    app.popup = Some(state);
}

/// A compositor may constrain the window. Never keep requesting frames
/// indefinitely, or interfere once the user takes over the resize.
fn retry_fit(retries: &mut u8, actual: Option<egui::Vec2>, desired: egui::Vec2, dragging: bool) -> bool {
    if *retries == 0 || dragging || !actual.is_some_and(|size| (size - desired).length() > 1.0) {
        return false;
    }
    *retries -= 1;
    true
}

/// Draw the popup. Returns (close requested, desired size).
fn body(app: &mut GlossaApp, ui: &mut egui::Ui, st: &mut PopupState) -> (bool, egui::Vec2) {
    // The popup is all text: Ctrl+wheel anywhere over it zooms the text.
    app.text_zoom_keys(ui);
    app.text_zoom_wheel(ui, ui.ctx().content_rect());
    let look = app.look.clone();
    let mut cfg = app.cfg.appearance.popup.clone();
    let limit = st.screen.map_or(egui::Vec2::INFINITY, |m| work(m).size().floor().max(MIN_SIZE));
    cfg.max_width = cfg.max_width.min(limit.x);
    cfg.min_width = cfg.min_width.min(cfg.max_width);
    cfg.max_height = cfg.max_height.min(limit.y);
    let key_escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
    let vp_close = ui.input(|i| i.viewport().close_requested());
    if key_escape || vp_close {
        tracing::debug!(job = st.job, key_escape, vp_close, "popup close requested");
    }
    let mut close = key_escape || vp_close;
    // A screenshot shows the popup as it looks under the pointer, with its
    // service strip.
    let hovered_now = ui.input(|i| i.pointer.has_pointer()) || app.launch.screenshot.is_some();
    if hovered_now {
        st.last_hover = Instant::now();
    }
    st.hovered = hovered_now;

    let blurred = app.child_blurred(POPUP_TITLE);
    let fill = look.floating_surface_fill(&cfg, blurred);
    let border = if cfg.show_border { look.popup_frame_width.max(0.0) } else { 0.0 };
    // Rounded as the theme rounds overlays where the window's corners can
    // be see-through (see `Look::overlay_radius_for`).
    let radius = look.overlay_radius_for(app.child_rounded(POPUP_TITLE), app.transparent_root(), blurred);
    let frame = egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(border, look.popup_frame))
        .corner_radius(radius)
        .inner_margin(egui::Margin::symmetric(6, 4));
    // Base size of the header icons; `sized_button` applies the icon scale,
    // `icon` is what they really take, for measuring.
    let icon_base = 18.0 * cfg.icon_scale.clamp(0.75, 2.5);
    let icon = (icon_base * look.icon_scale).round();
    // The service strip's height, kept free even while it is hidden so the
    // window does not grow when the pointer enters.
    let strip_providers: Vec<_> = if st.from_ocr {
        Vec::new()
    } else {
        let reg = app.engine.registry();
        app.cfg
            .services
            .enabled
            .iter()
            .filter_map(|id| reg.get(id))
            .filter(|p| p.info().capabilities.contains(Capabilities::TRANSLATE))
            .map(|p| crate::widgets::StripService {
                id: p.info().id.clone(),
                name: p.info().name.clone(),
                ai: app.is_ai_endpoint(&p.info().id),
            })
            .collect()
    };
    let strip_h =
        if strip_providers.is_empty() { 0.0 } else { look.theme.metrics.service_tab_height.clamp(20.0, 44.0) + 3.0 };
    let fixed = st.user_size.is_some() || !cfg.auto_size;
    let text_color = look.popup_text;
    let max_w = cfg.max_width;
    let min_w = cfg.min_width;
    // Width follows the content: measure the text wrapped at the maximum, and
    // the header, and take the wider, within the configured bounds.
    let title = st.title(app);
    let font = look.text_font();
    let mut display_block: Option<String> = None;
    let text_w = if fixed {
        0.0
    } else {
        let body_text = if let Some(p) = st.partial.as_deref().filter(|_| st.busy) {
            p
        } else if let Some(o) = st.outcome.as_ref() {
            display_block.insert(display_text(o)).as_str()
        } else if let Some(e) = st.error.as_ref() {
            e.headline.as_str()
        } else {
            ""
        };
        if body_text.is_empty() {
            0.0
        } else {
            let wrap_w = (max_w - 16.0).max(60.0);
            ui.ctx().fonts_mut(|f| f.layout(body_text.to_owned(), font.clone(), Color32::WHITE, wrap_w)).size().x
        }
    };
    let title_w = ui
        .ctx()
        .fonts_mut(|f| {
            f.layout_no_wrap(title.clone(), egui::FontId::proportional(look.text_size * 1.15), Color32::WHITE)
        })
        .size()
        .x
        + 20.0; // and the down arrow after it
                // The actions sit in the middle, so each side needs room for the wider
                // of the title and the window buttons.
    let title_w = 2.0 * title_w.max(3.0 * (icon + 2.0)) + 6.0 * (icon + 1.0) + 24.0;
    // A size the user gave it wins; "Auto size" off is a fixed box at the
    // maximum size; otherwise the width follows the content.
    let desired_w = match st.user_size {
        Some(s) => s.x.min(limit.x),
        None if cfg.auto_size => soft_clamp(text_w.max(title_w) + 16.0, min_w, max_w),
        None => max_w,
    }
    // No narrower than the window can be, so the content fills it.
    .max(MIN_SIZE.x);

    let mut overflow = 0.0f32;
    let resp = egui::CentralPanel::no_frame().show(ui, |ui| {
        frame.show(ui, |ui| {
            // The frame adds its margins and border around this, and the
            // whole must be the window's width: wider, it was cut off.
            ui.set_width((desired_w - 12.0 - 2.0 * border).max(40.0));
            if fixed {
                // A fixed box: the frame fills the window.
                ui.set_min_height(ui.available_height());
            }
            // Any spot not taken by a control drags the window. Registered
            // first, so the controls drawn on top get their clicks.
            let bg = ui.interact(ui.max_rect(), ui.scope_id().with("popup-drag"), Sense::click_and_drag());
            if bg.drag_started_by(egui::PointerButton::Primary) && glossa_platform::window::drag_button_held() {
                st.moved = true;
                if cfg.pin_when_dragging {
                    st.pinned = true;
                }
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            // -- header: title | actions (centred) | window buttons ----------
            let n_actions = 2 + [cfg.icons.replace, cfg.icons.copy, cfg.icons.listen, cfg.icons.dictionary]
                .iter()
                .filter(|on| **on)
                .count();
            let small_base = icon_base * 0.85;
            let small = (small_base * look.icon_scale).round();
            let n_controls = 2 + usize::from(st.user_size.is_some());
            let controls_w = n_controls as f32 * (small + 2.0);
            let actions_w = n_actions as f32 * (icon + 1.0);
            let row_h = icon.max(small) + 2.0;
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::hover());
            let centre = soft_clamp(
                ui.ctx().content_rect().center().x,
                row.left() + actions_w / 2.0,
                row.right() - actions_w / 2.0,
            );
            let actions_rect = egui::Rect::from_center_size(egui::pos2(centre, row.center().y), vec2(actions_w, row_h));
            let controls_rect =
                egui::Rect::from_min_max(egui::pos2(row.right() - controls_w, row.top()), row.right_bottom());
            let title_rect =
                egui::Rect::from_min_max(row.left_top(), egui::pos2(actions_rect.left() - 6.0, row.bottom()));

            // The direction and service, on the left; dragging it moves the window.
            let mut title_ui = ui.new_child(
                egui::UiBuilder::new().max_rect(title_rect).layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            // Where the button's plate goes, under the text: drawn once the
            // text's size and the pointer are known.
            let plate = ui.painter().add(egui::Shape::Noop);
            let menu_button = !st.from_ocr;
            if menu_button {
                // Room on the left for the plate's padding.
                title_ui.add_space(6.0);
            }
            let title_resp = title_ui.add(
                egui::Label::new(
                    RichText::new(title).size(look.text_size * 1.15).color(text_color.gamma_multiply(0.85)),
                )
                .sense(Sense::click_and_drag())
                .selectable(false)
                .truncate(),
            );
            // A double click on the header (the title or a free spot in its
            // row) takes the text to the main window.
            let header_double_click = title_resp.double_clicked()
                || (bg.double_clicked() && bg.interact_pointer_pos().is_some_and(|p| row.contains(p)));
            if header_double_click {
                crate::dropdown::close(ui.ctx(), target_menu_id());
                open_in_main(app, st);
                close = true;
            }
            if title_resp.drag_started_by(egui::PointerButton::Primary) && glossa_platform::window::drag_button_held() {
                st.moved = true;
                if cfg.pin_when_dragging {
                    st.pinned = true;
                }
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            // A click on it offers another target language, a swap, and
            // back to the automatic direction.
            if !st.from_ocr {
                let menu_id = target_menu_id();
                let r = title_resp.rect;
                let arrow = r.right() + 16.0 <= title_rect.right();
                if arrow {
                    // A small down arrow says it opens something.
                    let (c, s) = (egui::pos2(r.right() + 8.0, r.center().y), 3.5);
                    ui.painter().add(egui::Shape::convex_polygon(
                        vec![c + vec2(-s, -s * 0.5), c + vec2(s, -s * 0.5), c + vec2(0.0, s * 0.6)],
                        text_color.gamma_multiply(0.7),
                        egui::Stroke::NONE,
                    ));
                }
                // A button's plate: always faintly there, so it reads as
                // something to press, stronger under the pointer and while
                // the list is open.
                let open = crate::dropdown::is_open(ui.ctx(), menu_id);
                let strength = if open || title_resp.is_pointer_button_down_on() {
                    0.2
                } else if title_resp.hovered() {
                    0.13
                } else {
                    0.06
                };
                let right = if arrow { r.right() + 16.0 } else { r.right() + 4.0 };
                let plate_rect = egui::Rect::from_min_max(
                    egui::pos2(r.left() - 6.0, r.top() - 2.0),
                    egui::pos2(right, r.bottom() + 2.0),
                );
                let radius = egui::CornerRadius::same(look.theme.metrics.button_radius.round().clamp(2.0, 8.0) as u8);
                ui.painter()
                    .set(plate, egui::Shape::rect_filled(plate_rect, radius, text_color.gamma_multiply(strength)));
                if title_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                // The second click of a double click opens the main window
                // instead of closing the list again.
                if title_resp.clicked() && !header_double_click {
                    crate::dropdown::toggle_unfocused(ui.ctx(), menu_id);
                }
                let anchor = title_resp.on_hover_text(app.t("popup.change_target")).rect;
                if crate::dropdown::is_hovered(ui.ctx(), menu_id) {
                    // The pointer is over the list, not the popup: keep it.
                    st.last_hover = Instant::now();
                    st.hovered = true;
                }
                let picked = crate::dropdown::show(ui, menu_id, anchor, 220.0, 460.0, |ui, _| target_menu(app, st, ui))
                    .flatten();
                if let Some(pair) = picked {
                    retarget(app, st, pair);
                }
            }

            // What to do with the translation, in the middle of the window.
            let mut actions_ui = ui.new_child(
                egui::UiBuilder::new().max_rect(actions_rect).layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            {
                let ui = &mut actions_ui;
                ui.spacing_mut().item_spacing.x = 1.0;
                let size = icon_base;
                let translation = st.outcome.as_ref().map(|o| o.translation.text.as_str()).unwrap_or("");
                let has = !translation.is_empty();
                if ui
                    .add_enabled(has, egui::Button::new("Aa").min_size(vec2(size, size)).small())
                    .on_hover_text(app.t("reader.open"))
                    .clicked()
                {
                    crate::reader::open(app, st.source.clone(), translation.to_owned());
                }
                let star = if st.favorite { Icon::StarFilled } else { Icon::Star };
                let tip = if st.favorite { app.t("msg.remove_favorite") } else { app.t("msg.add_favorite") };
                if icons::sized_button(ui, &look, star, &tip, size, has && !st.from_ocr).clicked() {
                    st.favorite = !st.favorite;
                    if let Some(entry) = app.engine.history().into_iter().find(|h| h.source == st.source.trim()) {
                        app.engine.set_favorite(entry.id, st.favorite);
                    }
                }
                if cfg.icons.dictionary
                    && icons::sized_button(ui, &look, Icon::Dictionary, &app.t("popup.dictionary"), size, true)
                        .clicked()
                {
                    crate::dictionary::open(app, Some(st.source.clone()));
                }
                if cfg.icons.listen
                    && icons::sized_button(ui, &look, Icon::Listen, &app.t("popup.listen"), size, true).clicked()
                {
                    // The classic icon read the selected text aloud.
                    let lang = st.outcome.as_ref().map(|o| o.pair.from).unwrap_or(LangId::AUTO);
                    app.speak(&st.source, lang);
                }
                if cfg.icons.copy
                    && icons::sized_button(ui, &look, Icon::Copy, &app.t("popup.copy"), size, has).clicked()
                {
                    app.copy_text_quietly(translation);
                }
                if cfg.icons.replace
                    && icons::sized_button(ui, &look, Icon::Replace, &app.t("popup.replace"), size, has).clicked()
                {
                    app.perform(Action::ReplaceSelection, Some(st.source.clone()));
                    close = true;
                }
            }

            // Window buttons on the right, as Windows puts them.
            let mut controls_ui = ui.new_child(
                egui::UiBuilder::new().max_rect(controls_rect).layout(egui::Layout::right_to_left(egui::Align::Center)),
            );
            {
                let ui = &mut controls_ui;
                ui.spacing_mut().item_spacing.x = 2.0;
                if icons::sized_button(ui, &look, Icon::Close, &app.t("popup.close"), small_base, true).clicked() {
                    close = true;
                }
                let pin_tip = if st.pinned { app.t("popup.unpin") } else { app.t("popup.pin") };
                let pin = icons::sized_button(ui, &look, Icon::Pin, &pin_tip, small_base, true);
                if st.pinned {
                    ui.painter().rect_stroke(
                        pin.rect,
                        3.0,
                        egui::Stroke::new(1.5, look.accent()),
                        egui::StrokeKind::Inside,
                    );
                }
                if pin.clicked() {
                    st.pinned = !st.pinned;
                    st.last_hover = Instant::now();
                }
                if st.user_size.is_some()
                    && icons::sized_button(ui, &look, Icon::Restore, &app.t("popup.reset_size"), small_base, true)
                        .clicked()
                {
                    st.user_size = None;
                    st.resizing = false;
                    app.cfg.windows.remove(REMEMBERED_SIZE);
                }
            }

            // A clear line between the header and the text.
            let separator = egui::Stroke::new(1.0, text_color.gamma_multiply(0.3));
            ui.add_space(3.0);
            let y = ui.cursor().top();
            ui.painter().hline(ui.max_rect().x_range(), y, separator);
            ui.add_space(4.0);

            // -- body ---------------------------------------------------------
            let scroll_h = if fixed {
                (ui.available_height() - strip_h - 2.0 * ui.spacing().item_spacing.y).max(20.0)
            } else {
                (cfg.max_height - 40.0 - icon - strip_h).max(20.0)
            };
            if let Some(partial) = st.partial.as_deref().filter(|_| st.busy) {
                let rtl = glossa_core::text::guessed_direction(partial).is_rtl();
                let out = egui::ScrollArea::vertical().max_height(scroll_h).stick_to_bottom(true).show(ui, |ui| {
                    crate::bidi::label(ui, RichText::new(partial).font(font.clone()).color(text_color), rtl);
                });
                overflow = (out.content_size.y - out.inner_rect.height()).max(0.0);
            } else if st.busy {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(14.0));
                    ui.label(RichText::new(app.t("msg.translating")).color(text_color));
                });
            } else if st.outcome.is_none() && !st.from_ocr && !app.has_translator() {
                // Nothing can translate: say where services are switched on
                // instead of the bare "no provider" error.
                crate::main_window::no_translator_note(app, ui, Some(text_color));
            } else if st.error.is_some() {
                // The message, and under it the ways out as small buttons.
                let ids: Vec<String> = strip_providers.iter().map(|s| s.id.clone()).collect();
                let next = crate::errors::next_service(&ids, &st.service).map(str::to_owned);
                let next_name = next.as_deref().and_then(|id| service_name(app, id)).map(|n| short_service(&n));
                let style =
                    crate::errors::Style { font: font.clone(), weak: text_color.gamma_multiply(0.62), compact: true };
                let fix = {
                    let e = st.error.as_ref().unwrap();
                    crate::errors::show(ui, app, e, &style, next_name.as_deref())
                };
                if let Some(fix) = fix {
                    let asked = st.service.clone();
                    let action = {
                        let e = st.error.as_ref().unwrap();
                        crate::errors::apply(app, e, fix, &asked)
                    };
                    match action {
                        Some(crate::errors::Fix::Retry) => retarget_same(app, st),
                        Some(crate::errors::Fix::NextService) => {
                            if let Some(id) = next {
                                st.error = None;
                                switch_service(app, st, id);
                            }
                        }
                        _ => {}
                    }
                }
            } else if let Some(o) = st.outcome.as_deref() {
                let primary = o.translation.text.as_str();
                let rtl = o.pair.to.is_rtl() || glossa_core::text::guessed_direction(primary).is_rtl();
                let block = display_block.get_or_insert_with(|| display_text(o));
                let secondary = secondary_text(block, primary);
                let note = fallback_note(app, o);
                let primary_label = |ui: &mut egui::Ui| {
                    crate::bidi::label(ui, RichText::new(primary).font(font.clone()).color(text_color), rtl);
                    if let Some((note, why)) = &note {
                        let small = egui::FontId::proportional(font.size * 0.8);
                        ui.label(RichText::new(note).font(small).color(text_color.gamma_multiply(0.62)))
                            .on_hover_text(why);
                    }
                };
                let secondary_font = egui::FontId::proportional(font.size * 0.92);
                let secondary_label = |ui: &mut egui::Ui, text: &str| {
                    let rtl = glossa_core::text::guessed_direction(text).is_rtl();
                    let text = RichText::new(text).font(secondary_font.clone()).color(text_color.gamma_multiply(0.62));
                    crate::bidi::label(ui, text, rtl);
                };
                match (secondary, fixed) {
                    // A fixed window: the translation above, the rest below,
                    // the line between them in the middle of the window.
                    (Some(extra), true) => {
                        let middle = ui.ctx().content_rect().center().y;
                        let top_h = soft_clamp(middle - ui.cursor().top() - 4.0, 20.0, scroll_h - 24.0);
                        egui::ScrollArea::vertical()
                            .id_salt("popup-primary")
                            .max_height(top_h)
                            .min_scrolled_height(top_h)
                            .auto_shrink([false, false])
                            .show(ui, primary_label);
                        ui.add_space(3.0);
                        let y = ui.cursor().top();
                        ui.painter().hline(ui.max_rect().x_range(), y, separator);
                        ui.add_space(4.0);
                        // Less the spacing before this area and before the
                        // strip, so the box ends at the window's edge.
                        let rest = (ui.available_height() - strip_h - 2.0 * ui.spacing().item_spacing.y).max(20.0);
                        egui::ScrollArea::vertical()
                            .id_salt("popup-secondary")
                            .max_height(rest)
                            .auto_shrink([false, false])
                            .show(ui, |ui| secondary_label(ui, extra));
                    }
                    _ => {
                        let out = egui::ScrollArea::vertical()
                            .id_salt("popup-text")
                            .max_height(scroll_h)
                            .auto_shrink([false, !fixed])
                            .show(ui, |ui| {
                                primary_label(ui);
                                if let Some(extra) = secondary {
                                    ui.add_space(4.0);
                                    let y = ui.cursor().top();
                                    ui.painter().hline(ui.max_rect().x_range(), y, separator);
                                    ui.add_space(5.0);
                                    secondary_label(ui, extra);
                                }
                            });
                        // The scroll area is no taller than the window is now,
                        // so a longer text would never make the window grow:
                        // add what is hidden.
                        overflow = (out.content_size.y - out.inner_rect.height()).max(0.0);
                    }
                }
            }

            // -- service strip, while the pointer is over the popup ----------
            if fixed {
                // Keep the strip at the bottom of a fixed box.
                let spare = ui.available_height() - strip_h - ui.spacing().item_spacing.y;
                if spare > 0.0 {
                    ui.add_space(spare);
                }
            }
            if !st.hovered && strip_h > 0.0 {
                ui.allocate_space(vec2(ui.available_width(), strip_h));
            } else if !strip_providers.is_empty() {
                ui.add_space(2.0);
                let tip = app.t("service.ai_tip");
                let switch_to =
                    crate::widgets::service_strip(ui, &look, &strip_providers, &st.service, f32::INFINITY, &tip);
                if let Some(id) = switch_to {
                    switch_service(app, st, id);
                }
            }
        })
    });

    if crate::chrome::resize_edges(ui, "popup") {
        st.resizing = true;
        st.pinned = true;
    }

    let content = resp.inner.response.rect.size();
    let h = match st.user_size {
        Some(s) => s.y.min(limit.y),
        None if cfg.auto_size => soft_clamp(content.y + overflow, 36.0, cfg.max_height),
        None => cfg.max_height,
    };
    // Never ask for less than the window can be: the system would keep it
    // at the minimum, and that difference would read as a user's resize.
    (close, vec2(desired_w.ceil(), h.ceil()).max(MIN_SIZE))
}

/// Take the popup's text to the main window and bring that window up.
fn open_in_main(app: &mut GlossaApp, st: &PopupState) {
    app.main.source = st.source.clone();
    app.translate_main();
    app.show_main();
}

/// Translate the popup's text with another service, and remember it for
/// later popups.
fn switch_service(app: &mut GlossaApp, st: &mut PopupState, id: String) {
    st.busy = true;
    st.partial = None;
    st.job = translate(app, &st.source, &id, st.pair);
    st.service = id.clone();
    let _ = app.engine.update_config(move |c| c.services.popup_active = id);
}

/// The header's language menu: the automatic direction, a swap of the
/// languages just used, recent targets, then every language with a search.
/// Returns the direction picked.
fn target_menu(app: &GlossaApp, st: &PopupState, ui: &mut egui::Ui) -> Option<LangPair> {
    let mut out = None;
    let to = st.pair.to;
    let automatic = st.pair == LangPair::new(LangId::AUTO, LangId::AUTO);
    if ui.selectable_label(automatic, app.t("popup.target_auto")).clicked() {
        out = Some(LangPair::new(LangId::AUTO, LangId::AUTO));
    }
    if let Some(o) = st.outcome.as_ref().filter(|o| o.pair.from.is_language() && o.pair.to.is_language()) {
        if o.pair.from != o.pair.to {
            let label = app.locale.fmt_args(
                "popup.swap",
                &[crate::langs::name(o.pair.to).as_str(), crate::langs::name(o.pair.from).as_str()],
            );
            if ui.button(label).clicked() {
                out = Some(LangPair::new(o.pair.to, o.pair.from));
            }
        }
    }
    ui.separator();
    let g = &app.cfg.general;
    let disabled = &app.cfg.languages.disabled;
    let mut recent: Vec<LangId> = Vec::new();
    for l in g.recent_pairs.iter().map(|p| p.to).chain([g.second_language, g.first_language]) {
        if l.is_language() && !recent.contains(&l) && !disabled.contains(&l) && recent.len() < 6 {
            recent.push(l);
        }
    }
    for l in recent {
        if ui.selectable_label(to == l, crate::langs::name(l)).clicked() {
            out = Some(LangPair::new(LangId::AUTO, l));
        }
    }
    ui.separator();
    let search_id = egui::Id::unique("popup-target-search");
    let mut search: String = ui.ctx().data(|d| d.get_temp(search_id)).unwrap_or_default();
    let r = ui.add(
        egui::TextEdit::singleline(&mut search)
            .hint_text(app.t("lang.search"))
            .desired_width(f32::INFINITY)
            .align(egui::Align2::LEFT_CENTER),
    );
    if !r.has_focus() {
        r.request_focus();
    }
    let needle = search.trim().to_lowercase();
    let mut langs: Vec<LangId> = LangId::all()
        .filter(|l| l.is_language() && !disabled.contains(l))
        .filter(|l| crate::langs::matches(*l, &needle))
        .collect();
    crate::langs::sort(&mut langs);
    if ui.input(|i| i.key_pressed(egui::Key::Enter)) && !needle.is_empty() {
        out = out.or(langs.first().map(|l| LangPair::new(LangId::AUTO, *l)));
    }
    egui::ScrollArea::vertical().id_salt("popup-target-list").max_height(240.0).show(ui, |ui| {
        for l in langs {
            if ui.selectable_label(to == l, crate::langs::name(l)).clicked() {
                out = Some(LangPair::new(LangId::AUTO, l));
            }
        }
    });
    if out.is_some() {
        search.clear();
        ui.close();
    }
    ui.ctx().data_mut(|d| d.insert_temp(search_id, search));
    out
}

/// Translate the popup's text again in `pair`. A picked target stays for
/// later popups (until the automatic direction is picked again). A swap
/// (a pair with a source language) works as the main window's: the
/// translation becomes the text and is translated back, for this popup only.
fn retarget(app: &mut GlossaApp, st: &mut PopupState, pair: LangPair) {
    if pair.from != LangId::AUTO {
        if let Some(o) = st.outcome.as_ref() {
            st.source = o.translation.text.clone();
        }
    } else {
        app.popup_target = Some(pair.to).filter(|l| l.is_language());
        let detected = st.outcome.as_ref().map(|o| o.pair.from).unwrap_or(LangId::AUTO);
        let used = LangPair::new(detected, pair.to);
        if used.from.is_language() && used.to.is_language() && used.from != used.to {
            app.cfg.remember_pair(used);
            let _ = app.engine.update_config(move |c| c.remember_pair(used));
        }
    }
    st.pair = pair;
    st.busy = true;
    st.partial = None;
    st.error = None;
    let (source, service) = (st.source.clone(), st.service.clone());
    st.job = translate(app, &source, &service, pair);
}

/// Ask the same service for the same translation again (after a failure).
fn retarget_same(app: &mut GlossaApp, st: &mut PopupState) {
    st.busy = true;
    st.partial = None;
    st.error = None;
    let (source, service) = (st.source.clone(), st.service.clone());
    st.job = translate(app, &source, &service, st.pair);
}

/// `f32::clamp` that cannot panic. When the window is smaller than the layout
/// wants, the upper bound can fall below the lower one (a popup resized down
/// to a sliver once aborted the whole program through `clamp(20.0, 2.0)`);
/// then the lower bound wins. A NaN value or bound comes out as `lo`.
fn soft_clamp(v: f32, lo: f32, hi: f32) -> f32 {
    if v.is_nan() || hi.is_nan() || hi < lo {
        lo
    } else {
        v.clamp(lo, hi)
    }
}

/// What the popup shows: the translation, then any dictionary block the
/// service returned (the classic popup did the same for single words).
fn display_text(o: &TranslationOutcome) -> String {
    o.translation.as_display_block()
}

/// Everything after the translation itself (romanisation, dictionary
/// block), shown under a line in a quieter colour.
fn secondary_text<'a>(block: &'a str, primary: &str) -> Option<&'a str> {
    let rest = block.strip_prefix(primary)?.trim_start_matches(['\n', '\r']);
    (!rest.trim().is_empty()).then_some(rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_recovers_from_a_late_configure_but_respects_drag_and_constraints() {
        let mut retries = 3;
        let desired = vec2(600.0, 99.0);
        let initial = Some(vec2(350.0, 60.0));
        assert!(!retry_fit(&mut retries, Some(desired), desired, false));
        assert!(!retry_fit(&mut retries, initial, desired, true));
        for _ in 0..3 {
            assert!(retry_fit(&mut retries, initial, desired, false));
        }
        assert!(!retry_fit(&mut retries, initial, desired, false));
    }

    #[test]
    fn popup_recovers_disconnected_monitors_seams_and_taskbars() {
        let display = |x, primary| Monitor {
            x,
            y: 0,
            width: 1200,
            height: 900,
            scale: 1.0,
            work_area: glossa_core::ocr::Rect::new(x as f32, 30.0, 1200.0, 830.0),
            is_primary: primary,
        };
        let left = display(-1200, false);
        let right = display(0, true);
        let screens = [left, right];
        let size = vec2(400., 200.);
        let (pos, _, screen, _) = placement(&screens, None, (-1, 899), size);
        assert_eq!(screen, Some(left));
        assert!(pos.x + size.x <= 0. && pos.y + size.y <= 860.);
        let (p, point, _, _) = placement(&[right], Some(pos), (100, 100), size);
        assert_eq!(point, Some((100, 100)));
        assert_eq!(p, egui::pos2(115., 115.));
        let (p, point, _, _) = placement(&screens, Some(egui::pos2(1199., 10.)), (-500, 100), size);
        assert_eq!(point, None);
        assert_eq!(p, egui::pos2(800., 30.));
        let scaled = Monitor { scale: 1.5, ..right };
        let (p, _, _, actual) = placement(&[scaled], Some(egui::pos2(f32::NAN, 0.)), (900, 600), vec2(5000., 5000.));
        assert!(work(scaled).contains_rect(egui::Rect::from_min_size(p, actual)));
        assert!(actual.x <= 1200.);
    }

    #[test]
    fn soft_clamp_never_panics() {
        assert_eq!(soft_clamp(5.0, 20.0, 2.0), 20.0);
        assert_eq!(soft_clamp(f32::NAN, 1.0, 3.0), 1.0);
        assert_eq!(soft_clamp(2.0, 1.0, f32::NAN), 1.0);
        assert_eq!(soft_clamp(9.0, 1.0, 3.0), 3.0);
        assert_eq!(soft_clamp(2.0, 1.0, 3.0), 2.0);
    }

    #[test]
    fn service_names_are_shortened_for_the_header() {
        assert_eq!(short_service("Microsoft Translator"), "Microsoft");
        assert_eq!(short_service("Google Translate"), "Google");
        assert_eq!(short_service("Yandex"), "Yandex");
    }
}
