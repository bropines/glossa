//! Windows tray host and disposable window client. Only the host owns the
//! instance, API, global shortcuts and provider jobs. Anonymous inherited
//! pipes carry frames in order, including settings saves before new jobs.
use crate::{
    actions::Task,
    app::GlossaApp,
    tray::{Pending, TrayEvent},
    Action, Engine, HotkeyFailure, Launch, Shell,
};
use glossa_platform::idle::IdlePump;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    io::{self, Read, Write},
    process::{Command, Stdio},
    sync::{
        mpsc::{self, Sender},
        OnceLock,
    },
    thread,
    time::Instant,
};

const CHILD: &str = "--internal-window-client";
const LIMIT: usize = 256 * 1024 * 1024;
type Wire = Sender<Frame>;
enum Frame {
    Control(Control),
    Job(Vec<u8>),
}

#[derive(Serialize, Deserialize)]
pub struct Start {
    #[serde(default)]
    first_profile: bool,
    // The host can describe the initial surface without sending credentials
    // or making graphics wait for client-side module discovery.
    appearance: Box<glossa_core::config::Appearance>,
    main: Option<glossa_core::config::WindowGeometry>,
    home: Option<std::path::PathBuf>,
    visible: bool,
    popup: Option<String>,
    server: bool,
    server_error: Option<String>,
    hotkeys: bool,
    warnings: Vec<String>,
}

impl Start {
    pub fn options(&self) -> eframe::NativeOptions {
        let mut cfg = glossa_core::Config { appearance: (*self.appearance).clone(), ..Default::default() };
        if let Some(main) = self.main {
            cfg.windows.insert("main".into(), main);
        }
        crate::native_options(&cfg, self.visible, true)
    }

    pub fn launch(&self) -> Launch {
        Launch {
            first_profile: self.first_profile,
            home: self.home.clone(),
            hidden: !self.visible,
            popup_text: self.popup.clone(),
            ..Default::default()
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
enum Input {
    Action(Action, Option<String>),
    Selection(Action, Option<String>, Option<(i32, i32)>),
    Mouse(String, Option<(i32, i32)>, u64),
    Notice(String, bool),
    Hide,
    About,
    Support,
    ToggleHotkeys,
}

impl Input {
    fn from_pending(p: Pending, engine: &Engine) -> Self {
        match p {
            Pending::Action(a, t) => Self::Action(a, t),
            Pending::Hide => Self::Hide,
            Pending::Tray(e) => match e {
                TrayEvent::ShowMain => Self::Action(Action::ShowMainWindow, None),
                TrayEvent::Action(a) => Self::Action(a, None),
                TrayEvent::ToggleMouseMode => Self::Action(Action::ToggleMouseMode, None),
                TrayEvent::ToggleHotkeys => Self::ToggleHotkeys,
                TrayEvent::Panel(id) => Self::Action(Action::OpenPanel, Some(id)),
                TrayEvent::About => Self::About,
                TrayEvent::Support => Self::Support,
                TrayEvent::Click(..) => unreachable!("the host resolves tray clicks"),
            },
            Pending::Task(t) => match t {
                Task::Selection { error: Some(e), .. } | Task::Failed(e) => {
                    Self::Notice(engine.locale().describe_error(&e), true)
                }
                Task::Selection { action, text, cursor, .. } => Self::Selection(action, text, cursor),
                Task::Mouse { text, cursor, seen } => Self::Mouse(text, cursor, seen.elapsed().as_millis() as u64),
                Task::Done { message, error } => Self::Notice(message, error),
                _ => unreachable!("only captured input can wake the UI"),
            },
        }
    }
    fn pending(self) -> Pending {
        match self {
            Self::Action(a, t) => Pending::Action(a, t),
            Self::Selection(action, text, cursor) => {
                Pending::Task(Task::Selection { action, text, cursor, error: None })
            }
            Self::Mouse(text, cursor, age) => Pending::Task(Task::Mouse {
                text,
                cursor,
                seen: Instant::now().checked_sub(std::time::Duration::from_millis(age)).unwrap_or_else(Instant::now),
            }),
            Self::Notice(message, error) => Pending::Task(Task::Done { message, error }),
            Self::Hide => Pending::Hide,
            Self::About => Pending::Tray(TrayEvent::About),
            Self::Support => Pending::Tray(TrayEvent::Support),
            Self::ToggleHotkeys => Pending::Tray(TrayEvent::ToggleHotkeys),
        }
    }
}

#[derive(Serialize, Deserialize)]
enum Control {
    Start(Start),
    Input(Input),
    Hotkeys(Vec<HotkeyFailure>),
    Changed(String),
    Announce,
    Visible(bool),
    Accepted,
    Ready,
    Exit { quit: bool, restart: bool, elevate: bool },
}

fn write(w: &mut impl Write, frame: Frame) -> io::Result<()> {
    let (tag, data) = match frame {
        Frame::Control(c) => (0, serde_json::to_vec(&c)?),
        Frame::Job(b) => (1, b),
    };
    if data.len() > LIMIT {
        return Err(io::ErrorKind::InvalidData.into());
    }
    w.write_all(&[tag])?;
    w.write_all(&(data.len() as u32).to_le_bytes())?;
    w.write_all(&data)?;
    w.flush()
}

fn read(r: &mut impl Read) -> io::Result<Frame> {
    let mut header = [0; 5];
    r.read_exact(&mut header)?;
    let n = u32::from_le_bytes(header[1..].try_into().unwrap()) as usize;
    if n > LIMIT || header[0] > 1 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; n];
    r.read_exact(&mut bytes)?;
    if header[0] == 1 {
        Ok(Frame::Job(bytes))
    } else {
        Ok(Frame::Control(serde_json::from_slice(&bytes)?))
    }
}

fn writer(mut out: impl Write + Send + 'static, client: bool) -> (Wire, thread::JoinHandle<()>) {
    let (tx, rx) = mpsc::channel();
    let handle = thread::spawn(move || {
        for frame in rx {
            let last = matches!(frame, Frame::Control(Control::Exit { .. }));
            if write(&mut out, frame).is_err() {
                if client {
                    std::process::exit(1)
                }
                break;
            }
            if last {
                break;
            }
        }
    });
    (tx, handle)
}

fn subscribe(engine: &Engine, tx: Wire) {
    engine.set_peer_notifier(move |key| {
        let _ = tx.send(Frame::Control(Control::Changed(key.into())));
    });
}

fn refresh(engine: &Engine, key: &str) {
    let result = match key {
        "config" => engine.refresh_from_peer(),
        "history" => engine.refresh_peer_history(),
        "modules" => return engine.refresh_peer_modules(),
        "updates" => return engine.refresh_peer_updates(),
        _ => return,
    };
    if let Err(e) = result {
        tracing::warn!("desktop state refresh failed: {e}");
    }
}

struct Client {
    tx: Wire,
    writer: Mutex<Option<thread::JoinHandle<()>>>,
    inbox: Mutex<mpsc::Receiver<Control>>,
    server: bool,
    hotkeys: bool,
    visible: std::sync::atomic::AtomicBool,
}
static UI: OnceLock<Client> = OnceLock::new();
pub fn is_ui() -> bool {
    UI.get().is_some()
}
pub fn server_running() -> bool {
    UI.get().is_some_and(|c| c.server)
}
pub fn has_hotkeys() -> bool {
    UI.get().is_some_and(|c| c.hotkeys)
}

pub fn bootstrap() -> Option<Start> {
    if std::env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new(CHILD)) {
        return None;
    }
    match read(&mut io::stdin()) {
        Ok(Frame::Control(Control::Start(start))) => Some(start),
        _ => std::process::exit(1),
    }
}
pub fn connect(shell: &mut Shell, start: Start) {
    let (tx, handle) = writer(io::stdout(), true);
    let (incoming, rx) = mpsc::channel();
    shell.server_error = start.server_error;
    shell.startup_warnings.extend(start.warnings);
    let _ = UI.set(Client {
        tx: tx.clone(),
        inbox: Mutex::new(rx),
        writer: Mutex::new(Some(handle)),
        server: start.server,
        hotkeys: start.hotkeys,
        visible: start.visible.into(),
    });
    let engine = shell.engine.clone();
    let wake = shell.wake.clone();
    subscribe(&engine, tx.clone());
    engine.set_remote_jobs(move |b| {
        let _ = tx.send(Frame::Job(b));
    });
    thread::spawn(move || {
        let mut r = io::stdin().lock();
        while let Ok(f) = read(&mut r) {
            match f {
                Frame::Job(b) => engine.receive_remote_job(b),
                Frame::Control(Control::Changed(key)) => {
                    refresh(&engine, &key);
                    if key == "updates" {
                        let _ = incoming.send(Control::Announce);
                        wake.wake();
                    }
                }
                Frame::Control(c) => {
                    let _ = incoming.send(c);
                    wake.wake();
                }
            }
        }
        // Never leave an orphan waiting for an engine that has exited.
        std::process::exit(1);
    });
}

pub fn poll(app: &mut GlossaApp) {
    let Some(c) = UI.get() else { return };
    static READY: std::sync::Once = std::sync::Once::new();
    READY.call_once(|| {
        let _ = c.tx.send(Frame::Control(Control::Ready));
    });
    for msg in c.inbox.lock().try_iter() {
        match msg {
            Control::Announce => app.announce_update(),
            Control::Input(input) => {
                let _ = c.tx.send(Frame::Control(Control::Accepted));
                match input.pending() {
                    Pending::Action(a, t) => app.perform(a, t),
                    Pending::Hide => app.hide_main(),
                    Pending::Tray(e) => crate::tray::handle(app, e),
                    Pending::Task(t) => crate::actions::on_task(app, t),
                }
            }
            Control::Hotkeys(errors) => app.hotkey_errors = errors,
            _ => {}
        }
    }
}

pub fn visible(show: bool) {
    if let Some(c) = UI.get() {
        if c.visible.swap(show, std::sync::atomic::Ordering::Relaxed) != show {
            let _ = c.tx.send(Frame::Control(Control::Visible(show)));
        }
    }
}

pub fn finish(shell: &Shell) {
    shell.engine.flush_history();
    let exit = Control::Exit { quit: shell.quit, restart: shell.restart, elevate: shell.elevate };
    let c = UI.get().unwrap();
    let _ = c.tx.send(Frame::Control(exit));
    // The writer exits after flushing all earlier invalidations. Only the
    // window loop has finished here, so ordinary destructors can still run.
    if let Some(writer) = c.writer.lock().take() {
        let _ = writer.join();
    }
}

pub fn run(shell: &mut Shell, pump: &IdlePump, launch: &Launch, mut visible: bool) -> io::Result<()> {
    let mut child =
        Command::new(std::env::current_exe()?).arg(CHILD).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    tracing::debug!(pid = child.id(), "starting UI worker");
    let (tx, _writer) = writer(child.stdin.take().unwrap(), false);
    let mut r = child.stdout.take().unwrap();
    let engine = shell.engine.clone();
    let wake = shell.wake.clone();
    let (events, rx) = mpsc::channel();
    let cfg = engine.config();
    let start = Start {
        first_profile: launch.first_profile,
        appearance: Box::new(cfg.appearance),
        main: cfg.windows.get("main").copied(),
        home: launch.home.clone(),
        visible,
        popup: launch.popup_text.clone(),
        server: shell.server.is_some(),
        server_error: shell.server_error.clone(),
        hotkeys: shell.hotkeys.is_some(),
        warnings: shell.startup_warnings.clone(),
    };
    let _ = tx.send(Frame::Control(Control::Start(start)));
    subscribe(&engine, tx.clone());
    let reply = tx.clone();
    let reader = thread::spawn(move || {
        while let Ok(frame) = read(&mut r) {
            match frame {
                Frame::Job(b) => {
                    let reply = reply.clone();
                    engine.serve_remote_job(b, move |data| {
                        let _ = reply.send(Frame::Job(data));
                    });
                }
                Frame::Control(Control::Changed(key)) => refresh(&engine, &key),
                Frame::Control(c) => {
                    let last = matches!(c, Control::Exit { .. });
                    let _ = events.send(Some(c));
                    wake.wake();
                    if last {
                        break;
                    }
                }
            }
        }
        let _ = events.send(None);
        wake.wake();
    });
    // Exactly one watcher sees outside clicks and mouse selections.
    let w = shell.wake.clone();
    shell.mouse = crate::mouse::MouseHub::new(std::sync::Arc::new(move || w.wake()));
    let mut waiting = VecDeque::new();
    let mut ready = false;
    let mut clean = false;
    let mut previous = None;
    let running = pump.run_until(|| {
        for event in rx.try_iter() {
            match event {
                None => return true,
                Some(Control::Ready) => {
                    ready = true;
                    shell.startup_warnings.clear();
                }
                Some(Control::Visible(show)) => visible = show,
                Some(Control::Accepted) => {
                    waiting.pop_front();
                }
                Some(Control::Exit { quit, restart, elevate }) => {
                    shell.quit = quit;
                    shell.restart = restart;
                    shell.elevate = elevate;
                    clean = true;
                    return true;
                }
                _ => {}
            }
        }
        crate::collect_wake_events(shell, Some(visible));
        if previous.as_ref() != Some(&shell.hotkey_errors) {
            previous = Some(shell.hotkey_errors.clone());
            let _ = tx.send(Frame::Control(Control::Hotkeys(shell.hotkey_errors.clone())));
        }
        for p in shell.pending.drain(..) {
            let input = Input::from_pending(p, &shell.engine);
            let _ = tx.send(Frame::Control(Control::Input(input.clone())));
            waiting.push_back(input);
        }
        false
    });
    shell.engine.set_peer_notifier(|_| {});
    if !running || !clean {
        let _ = child.kill();
    }
    let status = child.wait()?;
    let _ = reader.join();
    shell.engine.cancel_remote_jobs();
    crate::sync_mouse_mode(shell);
    crate::refresh_tray_look(shell);
    if !running {
        shell.quit = true;
    }
    tracing::debug!(?status, clean, ready, "UI worker exited");
    // The window may have started closing between a hotkey and its delivery.
    // Never replay an accepted action (it may replace a selection).
    if !shell.quit && (clean || !ready) {
        shell.pending.extend(waiting.into_iter().map(Input::pending));
    }
    if !clean && !ready && running {
        return Err(io::Error::other("window process failed during startup"));
    }
    if !clean {
        tracing::warn!("window process stopped unexpectedly: {status}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn binary_and_control_frames_do_not_consume_the_next_message() {
        let mut bytes = vec![];
        write(&mut bytes, Frame::Job(vec![0, 255, 10])).unwrap();
        write(
            &mut bytes,
            Frame::Control(Control::Input(Input::Selection(Action::ShowPopup, Some("Тест".into()), Some((-500, 20))))),
        )
        .unwrap();
        let mut r = &bytes[..];
        assert!(matches!(read(&mut r),Ok(Frame::Job(b)) if b==[0,255,10]));
        assert!(
            matches!(read(&mut r),Ok(Frame::Control(Control::Input(Input::Selection(Action::ShowPopup,Some(t),Some((-500,20)))))) if t=="Тест")
        );
        assert!(r.is_empty());
    }
    #[test]
    fn reject_truncated_and_oversized_packets() {
        for bytes in [[0, 1, 0, 0, 0], [1, 255, 255, 255, 255], [2, 0, 0, 0, 0]] {
            assert!(read(&mut &bytes[..]).is_err());
        }
    }
}
