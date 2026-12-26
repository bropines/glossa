//! Compare cold graphics starts without loading a profile, opening visible windows
//! or leaving the tested drivers mapped into the tray process.
use crate::app::GlossaApp;
use glossa_core::config::Renderer;
use serde::{Deserialize, Serialize};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

const MODES: [Renderer; 3] = [Renderer::Dx11, Renderer::Gpu, Renderer::OpenGl];

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
struct Sample {
    ms: u64,
    mib: u64,
}

type Report = [Option<Sample>; 3];

fn median(mut samples: [Sample; 3]) -> Sample {
    samples.sort_by_key(|s| s.ms);
    let ms = samples[1].ms;
    samples.sort_by_key(|s| s.mib);
    Sample { ms, mib: samples[1].mib }
}

fn best(report: &Report) -> Option<usize> {
    let fastest = report.iter().flatten().map(|s| s.ms).min()?;
    // A small timing difference is easily lost in scheduling noise.
    report
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let s = s.as_ref()?;
            (s.ms <= fastest.saturating_add(fastest / 10)).then_some((s.mib, s.ms, i))
        })
        .min()
        .map(|(_, _, i)| i)
}

struct Probe {
    began: Instant,
    first: Option<u64>,
    requested: bool,
}

impl eframe::App for Probe {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(ms) = self.first {
            if !self.requested {
                self.requested = true;
                let bytes = glossa_platform::idle::private_bytes().unwrap_or_default();
                let sample = Sample { ms, mib: bytes.div_ceil(1024 * 1024) as u64 };
                // Sample before readback allocates a staging texture. Reject blank frames.
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |image| {
                    if bytes == 0 || !image.pixels.iter().any(|p| p != &image.pixels[0]) {
                        std::process::exit(2);
                    }
                    println!("{}", serde_json::to_string(&sample).unwrap());
                    std::process::exit(0);
                })));
            }
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        }
        ctx.request_repaint();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.first.get_or_insert_with(|| self.began.elapsed().as_millis() as u64);
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("Glossa");
            ui.separator();
            ui.label("The quick brown fox jumps over the lazy dog.");
        });
    }
}

pub fn probe() -> eframe::Result<()> {
    let began = Instant::now();
    let mode = std::env::var("GLOSSA_RENDERER").ok().and_then(|s| Renderer::from_name(&s));
    let Some(mode) = mode.filter(|m| MODES.contains(m) && cfg!(windows)) else { std::process::exit(2) };
    let transparent = std::env::args_os().nth(2).is_some_and(|s| s == "alpha");
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([600., 180.])
            .with_visible(false)
            .with_active(false)
            .with_taskbar(false)
            .with_transparent(transparent),
        persist_window: false,
        system_font_fallback: false,
        ..Default::default()
    };
    crate::choose_renderer(&mut options, mode, transparent);
    if mode == Renderer::Dx11 && options.native_painter.is_none() {
        std::process::exit(2)
    }
    eframe::run_native(
        "Glossa graphics test",
        options,
        Box::new(move |_| Ok(Box::new(Probe { began, first: None, requested: false }))),
    )
}

fn measure(mode: Renderer, alpha: bool) -> Option<Sample> {
    let mut child = Command::new(std::env::current_exe().ok()?)
        .arg("--internal-graphics-test")
        .arg(if alpha { "alpha" } else { "opaque" })
        .env("GLOSSA_RENDERER", mode.as_str())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let began = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                return serde_json::from_slice(&child.wait_with_output().ok()?.stdout).ok()
            }
            Ok(Some(_)) => return None,
            Ok(None) if began.elapsed() < Duration::from_secs(8) => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

enum Update {
    Loaded(Report),
    Progress(usize),
    Finished(Report, bool),
}

#[derive(Default)]
pub struct State {
    auto: bool,
    loaded: bool,
    rx: Option<Receiver<Update>>,
    report: Report,
    progress: usize,
    pub failed: bool,
}

impl State {
    pub fn new(auto: bool) -> Self {
        Self { auto, ..Default::default() }
    }

    fn start(&mut self, ctx: &egui::Context, path: std::path::PathBuf, run: bool, alpha: bool) {
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.loaded = true;
        self.progress = 0;
        self.failed = false;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let send = |update| {
                let ok = tx.send(update).is_ok();
                ctx.request_repaint();
                ok
            };
            if !run {
                let cached = std::fs::read(path).ok().and_then(|v| serde_json::from_slice(&v).ok()).unwrap_or_default();
                send(Update::Loaded(cached));
                return;
            }
            let mut samples = [const { Vec::new() }; 3];
            for round in 0..3 {
                for (i, mode) in MODES.into_iter().enumerate() {
                    if !send(Update::Progress(round * 3 + i + 1)) {
                        return;
                    }
                    if samples[i].len() == round {
                        if let Some(s) = measure(mode, alpha) {
                            samples[i].push(s);
                        } else {
                            tracing::warn!(?mode, "graphics test failed");
                        }
                    }
                }
            }
            let report = samples.map(|v| v.try_into().ok().map(median));
            let saved = best(&report).is_some()
                && serde_json::to_vec(&report).is_ok_and(|v| glossa_core::fsio::write_atomic(&path, &v).is_ok());
            tracing::info!(?report, "graphics test finished");
            send(Update::Finished(report, saved));
        });
    }
}

pub fn poll(app: &mut GlossaApp, ctx: &egui::Context) {
    if app.session.os != glossa_platform::Os::Windows {
        return;
    }
    let state = &mut app.graphics_test;
    if !state.loaded && (state.auto || app.welcome.is_some() || app.options.is_some()) {
        state.start(
            ctx,
            app.engine.paths().cache_dir.join("graphics-v1.json"),
            state.auto,
            crate::style::needs_transparent_root(&app.cfg),
        );
    }
    let Some(rx) = &state.rx else { return };
    let mut done = false;
    for update in rx.try_iter() {
        match update {
            Update::Progress(n) => state.progress = n,
            Update::Loaded(report) => {
                state.report = report;
                done = true;
            }
            Update::Finished(report, saved) => {
                done = true;
                state.failed = !saved;
                state.report = report;
                if state.auto && app.options.is_none() {
                    if let Some(i) = best(&report) {
                        let selected = MODES[i];
                        if app
                            .engine
                            .update_config(|cfg| {
                                if cfg.appearance.renderer == Renderer::default() {
                                    cfg.appearance.renderer = selected;
                                }
                            })
                            .is_err()
                        {
                            state.failed = true;
                        }
                    }
                }
                state.auto = false;
            }
        }
    }
    if done {
        state.rx = None;
    }
}

pub fn panel(app: &GlossaApp, ui: &mut egui::Ui, selected: &mut Renderer) {
    ui.scope(|ui| {
        for style in [egui::TextStyle::Body, egui::TextStyle::Button] {
            if let Some(font) = ui.style_mut().text_styles.get_mut(&style) {
                font.size = font.size.max(15.);
            }
        }
        report_panel(app, ui, selected);
    });
}

fn report_panel(app: &GlossaApp, ui: &mut egui::Ui, selected: &mut Renderer) {
    ui.label(app.t("graphics.explain"));
    ui.add_space(8.);
    let state = &app.graphics_test;
    if state.rx.is_some() {
        ui.add(egui::ProgressBar::new(state.progress as f32 / 9.).text(app.t("graphics.running")));
        return;
    }
    if state.failed {
        ui.label(app.t("graphics.error"));
    }
    if let Some(winner) = best(&state.report) {
        let names = ["DirectX 11", "DirectX 12", "OpenGL"];
        ui.label(egui::RichText::new(app.locale.fmt("graphics.best", names[winner])).strong().size(17.));
        ui.add_space(6.);
        let column = ((ui.available_width() - 32.) / 3.).clamp(84., 200.);
        egui::Grid::new("graphics_report").min_col_width(column).spacing([12., 6.]).striped(true).show(ui, |ui| {
            ui.label(app.t("graphics.mode"));
            ui.label(app.t("graphics.time"));
            ui.label(app.t("graphics.memory"));
            ui.end_row();
            for (i, s) in state.report.iter().enumerate() {
                if let Some(s) = s {
                    if ui.selectable_label(*selected == MODES[i], names[i]).clicked() {
                        *selected = MODES[i];
                    }
                    ui.label(s.ms.to_string());
                    ui.label(s.mib.to_string());
                } else {
                    ui.weak(names[i]);
                    ui.weak(app.t("graphics.failed"));
                    ui.label("");
                }
                ui.end_row();
            }
        });
        ui.add_space(8.);
        ui.label(app.t("graphics.rule"));
    } else {
        ui.label(app.t("graphics.empty"));
    }
}

pub fn retest(app: &mut GlossaApp, ui: &mut egui::Ui, alpha: bool) {
    if app.graphics_test.rx.is_none() && ui.button(app.t("graphics.run")).clicked() {
        app.graphics_test.start(ui.ctx(), app.engine.paths().cache_dir.join("graphics-v1.json"), true, alpha);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefer_memory_only_for_close_timings() {
        let a = Some(Sample { ms: 100, mib: 100 });
        let b = Some(Sample { ms: 110, mib: 80 });
        let c = Some(Sample { ms: 111, mib: 50 });
        assert_eq!(best(&[a, b, c]), Some(1));
        assert_eq!(best(&[a, None, c]), Some(0));
        assert_eq!(best(&[None; 3]), None);
    }
    #[test]
    fn independent_medians_reject_outliers() {
        let m = median([Sample { ms: 10, mib: 900 }, Sample { ms: 11, mib: 50 }, Sample { ms: 900, mib: 51 }]);
        assert_eq!(m, Sample { ms: 11, mib: 51 });
    }
}
