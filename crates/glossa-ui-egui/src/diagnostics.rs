//! A short, opt-in support trace independent of the normal log. Only known
//! event names, numeric counters and booleans can cross the file boundary.
//! The process owns the session so unloading the GUI does not stop recording.

use std::fmt::Write as _;
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{
    mpsc::{self, Receiver, SyncSender},
    Mutex,
};
use std::time::{Duration, Instant};
use tracing::{
    field::{Field, Visit},
    Event, Subscriber,
};
use tracing_subscriber::{layer::Context, Layer};

const LIMIT: Duration = Duration::from_secs(600);
const MAX_BYTES: usize = 2 * 1024 * 1024;
static SESSION: Mutex<Session> = Mutex::new(Session { tx: None, busy: false, file: None, error: None });

struct Session {
    tx: Option<SyncSender<String>>,
    busy: bool,
    file: Option<String>,
    error: Option<String>,
}

pub fn recording() -> bool {
    SESSION.lock().is_ok_and(|s| s.busy || s.tx.is_some())
}

pub struct SupportTrace;

impl<S: Subscriber> Layer<S> for SupportTrace {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let meta = event.metadata();
        let Some(component) = meta.target().strip_prefix("glossa") else { return };
        let Ok(session) = SESSION.try_lock() else { return };
        let Some(tx) = &session.tx else { return };
        // Targets are compile-time module names. Never format free-form
        // errors, requests, translated strings, paths or window titles.
        let mut line = SafeLine(format!("{} glossa{}:{}", meta.level(), component, meta.line().unwrap_or_default()));
        event.record(&mut line);
        let _ = tx.try_send(line.0);
    }
}

struct SafeLine(String);
impl Visit for SafeLine {
    fn record_u64(&mut self, field: &Field, value: u64) {
        if matches!(field.name(), "job" | "ms" | "chars" | "total_ms" | "delay" | "width" | "height") {
            let _ = write!(self.0, " {}={value}", field.name());
        }
    }
    fn record_i64(&mut self, field: &Field, value: i64) {
        if matches!(field.name(), "left" | "right" | "top" | "bottom" | "x" | "y") {
            let _ = write!(self.0, " {}={value}", field.name());
        }
    }
    fn record_bool(&mut self, field: &Field, value: bool) {
        if matches!(
            field.name(),
            "visible"
                | "busy"
                | "error"
                | "main_visible"
                | "auto_position"
                | "activate_on_open"
                | "blurred"
                | "with_text"
                | "separate_main"
                | "key_escape"
                | "vp_close"
        ) {
            let _ = write!(self.0, " {}={value}", field.name());
        }
    }
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "action" {
            if let Some(action) = glossa_core::Action::from_id(value) {
                let _ = write!(self.0, " action={}", action.id());
            }
        }
    }
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() != "message" {
            return;
        }
        let label = format!("{value:?}");
        if matches!(
            label.as_str(),
            "action"
                | "selection captured"
                | "selection via UI Automation"
                | "popup requested"
                | "popup first UI pass"
                | "popup native geometry"
                | "popup translation ready"
                | "popup translation failed"
                | "popup closed"
                | "popup closed by auto-hide"
                | "popup closed by a click outside"
                | "popup close requested"
                | "popup adjusted to changed desktop"
                | "popup has no native window on the UI thread"
                | "repositioning inaccessible popup"
                | "show_main"
                | "hide_main"
                | "notice shown"
                | "backdrop applied"
                | "backdrop failed"
                | "graphics unloaded; waiting in the tray"
                | "mouse mode: selection accepted"
                | "mouse mode: handling selection"
                | "translated"
                | "mouse mode: using copy fallback in the original window"
        ) {
            let _ = write!(self.0, " {label}");
        }
    }
}

fn record(dir: PathBuf, rx: Receiver<String>, ready: impl FnOnce()) -> io::Result<()> {
    glossa_core::fsio::create_private_dir(&dir)?;
    let (path, mut file) = glossa_core::fsio::create_temp_in(&dir, "glossa-diagnostic-", ".log")?;
    let platform = glossa_platform::Session::detect();
    writeln!(
        file,
        "Glossa {} {:?} {:?} {} start_unix={}",
        glossa_core::long_version(),
        platform.os,
        platform.display,
        std::env::consts::ARCH,
        glossa_core::now_unix()
    )?;
    for m in glossa_platform::window::monitors() {
        writeln!(
            file,
            "display {}x{} at {},{} scale={} primary={}",
            m.width, m.height, m.x, m.y, m.scale, m.is_primary
        )?;
    }
    {
        let mut s = SESSION.lock().unwrap();
        s.file = path.file_name().map(|n| n.to_string_lossy().into_owned());
        s.busy = false;
    }
    ready();
    let start = Instant::now();
    let mut bytes = 0;
    while start.elapsed() < LIMIT && bytes < MAX_BYTES {
        let Ok(line) = rx.recv_timeout(LIMIT.saturating_sub(start.elapsed())) else { break };
        writeln!(file, "+{}ms {line}", start.elapsed().as_millis())?;
        bytes += line.len() + 20;
    }
    writeln!(file, "+{}ms end", start.elapsed().as_millis())?;
    file.flush()
}

fn finish(error: Option<io::Error>) {
    let mut s = SESSION.lock().unwrap();
    s.tx = None;
    s.busy = false;
    s.error = error.map(|e| e.to_string());
}

fn start(dir: PathBuf, wake: std::sync::Arc<crate::Wake>) {
    let (tx, rx) = mpsc::sync_channel(256);
    {
        let mut s = SESSION.lock().unwrap();
        if s.busy || s.tx.is_some() {
            return;
        }
        *s = Session { tx: Some(tx), busy: true, file: None, error: None };
    }
    if let Err(e) = std::thread::Builder::new().name("glossa-diagnostics".into()).spawn(move || {
        finish(record(dir, rx, || wake.wake()).err());
        wake.wake();
    }) {
        finish(Some(e));
    }
}

pub fn controls(app: &crate::app::GlossaApp, ui: &mut egui::Ui) {
    let dir = app.engine.paths().cache_dir.join("diagnostics");
    let (active, busy, file, error) = {
        let s = SESSION.lock().unwrap();
        (s.tx.is_some(), s.busy, s.file.clone(), s.error.clone())
    };
    ui.horizontal_wrapped(|ui| {
        let caption = if active { app.t("diagnostics.stop") } else { app.t("diagnostics.start") };
        if ui.add_enabled(!busy, egui::Button::new(caption)).clicked() {
            if active {
                let mut s = SESSION.lock().unwrap();
                if s.tx.take().is_some() {
                    s.busy = true;
                }
            } else {
                start(dir.clone(), app.wake.clone());
            }
            ui.ctx().request_repaint();
        }
        if ui.button(app.t("diagnostics.folder")).clicked() {
            let ctx = ui.ctx().clone();
            let _ = std::thread::Builder::new().name("glossa-open-diagnostics".into()).spawn(move || {
                if let Err(e) = glossa_core::fsio::create_private_dir(&dir)
                    .and_then(|_| crate::app::open_with_system(&dir.to_string_lossy()))
                {
                    SESSION.lock().unwrap().error = Some(e.to_string());
                    ctx.request_repaint();
                }
            });
        }
        if busy {
            ui.spinner();
        }
    });
    if let Some(name) = file {
        ui.label(egui::RichText::new(name).color(if active { app.look.accent() } else { app.look.weak_text() }));
    }
    if let Some(error) = error {
        ui.colored_label(app.look.error(), error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracing_subscriber::prelude::*;

    #[test]
    fn support_trace_only_accepts_known_labels_and_counters() {
        let (tx, rx) = mpsc::sync_channel(10);
        SESSION.lock().unwrap().tx = Some(tx);
        tracing::subscriber::with_default(tracing_subscriber::registry().with(SupportTrace), || {
            tracing::debug!(target:"glossa::popup",job=3u64,chars=32u64,visible=true,"popup requested");
            tracing::warn!(target:"glossa::actions",action="show_popup",error="SAMPLE_SECRET",text="SAMPLE_SELECTION","SAMPLE_MESSAGE");
            tracing::warn!(target:"glossa_engine",action="SAMPLE_SECRET",url="SAMPLE_URL","failed for {}", "SAMPLE_CREDENTIAL");
        });
        finish(None);
        let dir =
            std::env::temp_dir().join(format!("glossa-support-{}-{}", std::process::id(), glossa_core::now_unix()));
        record(dir.clone(), rx, || {}).unwrap();
        let name = SESSION.lock().unwrap().file.take().unwrap();
        let path = dir.join(name);
        let lines = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
        assert!(lines.ends_with("ms end\n"));
        for marker in ["job=3", "chars=32", "visible=true", "popup requested"] {
            assert!(lines.contains(marker), "{lines}");
        }
        assert!(lines.contains("action=show_popup"));
        assert!(!lines.contains("SAMPLE"), "{lines}");
    }
}
