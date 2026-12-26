//! Glossa — the desktop application.
//!
//! Lives in the tray; a hotkey over selected text in any program opens a
//! popup with the translation, as the classic QTranslate did. Also: a main
//! translation window, screen-region OCR, a dictionary, history, and options.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod about;
mod actions;
mod app;
mod app_menu;
mod bidi;
mod chrome;
mod code_editor;
mod diagnostics;
mod dictionary;
#[cfg(windows)]
mod direct3d;
mod dropdown;
mod errors;
mod fonts;
mod frametrace;
mod graphics_test;
mod history;
mod icons;
mod inplace;
mod keyboard;
mod langs;
mod main_window;
mod module_actions;
mod module_editor;
mod module_panel;
mod module_settings;
mod mouse;
mod notice;
mod ocr;
mod ocr_result;
mod options;
mod popup;
mod presets;
mod preview;
mod reader;
mod resident;
mod rich;
mod screenshot;
mod scroll;
mod settings_extra;
mod spell;
mod style;
mod text_menu;
mod toast;
mod tray;
mod watchdog;
mod welcome;
mod widgets;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use glossa_core::{Action, Paths};
use glossa_engine::Engine;

/// Command-line switches for the GUI binary.
#[derive(Default, Debug, Clone)]
pub struct Launch {
    first_profile: bool,
    /// Start in the tray even if the settings say otherwise.
    pub hidden: bool,
    pub scheduled_login: bool,
    /// Development aid: render the given window, save a screenshot, exit.
    pub screenshot: Option<(String, std::path::PathBuf)>,
    pub home: Option<std::path::PathBuf>,
    /// Text to show in the popup at start (used by screenshots and tests).
    pub popup_text: Option<String>,
}

/// What a flag does. Every variant has exactly one row in [`FLAGS`], and
/// the parser reaches a variant only through that table, so a flag cannot
/// be parsed without also being listed by `--help`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flag {
    Hidden,
    ScheduledLogin,
    Home,
    Popup,
    Screenshot,
    ScreenshotList,
    Version,
    Help,
}

/// One row of `--help`: the spellings, the value's name and what it does.
struct FlagDoc {
    flag: Flag,
    names: &'static [&'static str],
    value: &'static str,
    help: &'static str,
}

/// Every flag the program takes. docs/cli.md ("The desktop program's own
/// flags") describes the same list at more length.
const FLAGS: &[FlagDoc] = &[
    FlagDoc {
        flag: Flag::Hidden,
        names: &["--hidden", "--tray"],
        value: "",
        help: "Start in the tray, whatever the settings say (autostart uses this).",
    },
    FlagDoc {
        flag: Flag::ScheduledLogin,
        names: &["--scheduled-login"],
        value: "",
        help: "Windows sign-in task. Start only when administrator startup is enabled.",
    },
    FlagDoc {
        flag: Flag::Home,
        names: &["--home"],
        value: "DIR",
        help: "Use DIR as the data folder, as GLOSSA_HOME does (--home=DIR works too).",
    },
    FlagDoc {
        flag: Flag::Popup,
        names: &["--popup"],
        value: "TEXT",
        help: "Show TEXT translated in the popup at start.",
    },
    FlagDoc {
        flag: Flag::Screenshot,
        names: &["--screenshot"],
        value: "[WHAT [FILE]]",
        help: "Development aid: draw one window to a PNG and exit.",
    },
    FlagDoc {
        flag: Flag::ScreenshotList,
        names: &["--screenshot-list"],
        value: "",
        help: "Print every window --screenshot can draw and exit.",
    },
    FlagDoc { flag: Flag::Version, names: &["--version", "-V"], value: "", help: "Print the version and exit." },
    FlagDoc { flag: Flag::Help, names: &["--help", "-h"], value: "", help: "Print this help and exit." },
];

/// What the command line asks for.
#[derive(Debug)]
enum Invocation {
    Run(Launch),
    Help,
    Version,
    ScreenshotList,
}

fn help_text() -> String {
    let rows: Vec<(String, &str)> = FLAGS
        .iter()
        .map(|f| {
            let names = f.names.join(", ");
            (if f.value.is_empty() { names } else { format!("{names} {}", f.value) }, f.help)
        })
        .collect();
    let width = rows.iter().map(|(left, _)| left.len()).max().unwrap_or(0);
    let mut out = format!(
        "Glossa {}, the desktop program (glossa-cli is the command-line one).\n\nUsage: glossa [flags]\n\n",
        glossa_core::long_version()
    );
    for (left, help) in rows {
        out.push_str(&format!("  {left:width$}  {help}\n"));
    }
    out.push_str(
        "\nStarted while it is already running, glossa shows the running program's\nmain window instead (its popup, with --popup TEXT).\n",
    );
    out
}

/// Arguments macOS adds to an app's command line on its own: the process
/// serial number of a Finder launch (`-psn_0_12345`) and the defaults it
/// lets be overridden per launch (`-NSQuitAlwaysKeepsWindows NO`,
/// `-AppleLanguages (en)`), each followed by its value.
fn system_argument(arg: &str) -> bool {
    cfg!(target_os = "macos") && (arg.starts_with("-psn_") || arg.starts_with("-NS") || arg.starts_with("-Apple"))
}

/// Read the command line (without the program's name). An argument the
/// program does not know is an error rather than ignored: `glossa --help`
/// used to start the application.
fn parse(args: impl IntoIterator<Item = String>) -> Result<Invocation, String> {
    parse_with(args, &mut None)
}

/// [`parse`]; with `skipped` given, an argument it does not know is left
/// out and listed there instead of being an error.
fn parse_with(args: impl IntoIterator<Item = String>, skipped: &mut Option<Vec<String>>) -> Result<Invocation, String> {
    let mut l = Launch::default();
    let mut it = args.into_iter().peekable();
    while let Some(a) = it.next() {
        if system_argument(&a) {
            if !a.starts_with("-psn_") {
                it.next_if(|value| !value.starts_with('-'));
            }
            continue;
        }
        // --home=DIR, as glossa-cli takes it too.
        let (name, inline) = match a.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value.to_owned())),
            _ => (a.as_str(), None),
        };
        let Some(doc) = FLAGS.iter().find(|f| f.names.contains(&name)) else {
            if let Some(skipped) = skipped {
                skipped.push(a);
                continue;
            }
            return Err(if a.starts_with('-') {
                format!("unknown flag {name}")
            } else {
                format!("unexpected argument {a:?}")
            });
        };
        let takes_value = matches!(doc.flag, Flag::Home | Flag::Popup);
        if inline.is_some() && !takes_value {
            return Err(format!("{name} takes no value"));
        }
        let mut value =
            || inline.clone().or_else(|| it.next()).ok_or_else(|| format!("{name} needs a value ({})", doc.value));
        match doc.flag {
            Flag::Hidden => l.hidden = true,
            Flag::ScheduledLogin => {
                l.scheduled_login = true;
                l.hidden = true;
            }
            Flag::Home => l.home = Some(value()?.into()),
            Flag::Popup => l.popup_text = Some(value()?),
            Flag::Screenshot => {
                let what = it.next().unwrap_or_else(|| "main".into());
                let to = it.next().unwrap_or_else(|| format!("glossa-{what}.png"));
                l.screenshot = Some((what, to.into()));
            }
            Flag::ScreenshotList => return Ok(Invocation::ScreenshotList),
            Flag::Version => return Ok(Invocation::Version),
            Flag::Help => return Ok(Invocation::Help),
        }
    }
    Ok(Invocation::Run(l))
}

/// The exit code for a command line the program does not understand
/// (`EX_USAGE`), clear of the codes `--screenshot` uses.
const USAGE_ERROR: i32 = 64;

/// What the command line held that a launch without a console left out,
/// for the log once it is open.
static SKIPPED_ARGS: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// The options draft can differ from the actual device until restart.
static DIRECT3D_LEVEL: std::sync::OnceLock<Option<&'static str>> = std::sync::OnceLock::new();

/// The launch the command line asks for. `--help`, `--version`,
/// `--screenshot-list` and a mistake answer on the terminal and leave
/// before anything else starts: no window, no tray icon, no data folder.
fn parse_args() -> Launch {
    let invocation = parse(std::env::args().skip(1));
    if !matches!(invocation, Ok(Invocation::Run(_))) {
        // A release build on Windows has no console of its own.
        glossa_platform::console::attach_parent();
    }
    match invocation {
        Ok(Invocation::Run(launch)) => return launch,
        Ok(Invocation::Help) => print!("{}", help_text()),
        Ok(Invocation::Version) => println!("glossa {}", glossa_core::long_version()),
        // For the smoke test: every window --screenshot can draw.
        Ok(Invocation::ScreenshotList) => {
            for t in screenshot::targets() {
                println!("{t}");
            }
        }
        Err(e) if glossa_platform::console::has_console() => {
            eprintln!("glossa: {e}\nTry 'glossa --help'.");
            std::process::exit(USAGE_ERROR);
        }
        // Started from a shortcut or the file manager: there is nowhere to
        // say what was wrong, and leaving at once would look like a program
        // that does not start. Start without what it did not understand.
        Err(e) => {
            let mut skipped = Some(Vec::new());
            let launch = match parse_with(std::env::args().skip(1), &mut skipped) {
                Ok(Invocation::Run(launch)) => launch,
                _ => Launch::default(),
            };
            let _ = SKIPPED_ARGS.set(format!("{e}; ignored: {:?}", skipped.unwrap_or_default()));
            return launch;
        }
    }
    std::process::exit(0);
}

/// What survives while the graphics are unloaded: the engine and everything
/// that must keep working from the tray.
pub struct Shell {
    pub engine: Engine,
    /// There must be only one subscription across the two loops. An idle
    /// listener left behind during a GUI run retains every streaming prefix.
    pub events: std::sync::mpsc::Receiver<glossa_engine::Event>,
    pub hotkeys: Option<glossa_platform::HotkeyService>,
    /// Hotkeys that failed, kept as data and put into words when shown,
    /// so they follow the interface language.
    pub hotkey_errors: Vec<HotkeyFailure>,
    pub tray: Option<tray::Tray>,
    pub server: Option<glossa_engine::server::ServerHandle>,
    pub server_error: Option<String>,
    pub clipboard: Option<glossa_platform::Clipboard>,
    pub audio: glossa_platform::AudioPlayer,
    pub wake: Arc<Wake>,
    /// What woke the GUI up, for it to act on when it starts.
    pub pending: Vec<tray::Pending>,
    pub quit: bool,
    /// Start a fresh copy of the program once this one has shut down (a
    /// setting that only applies at start-up changed).
    pub restart: bool,
    pub elevate: bool,
    /// Mouse mode's watcher; like the hotkeys it outlives the GUI.
    pub mouse: mouse::MouseHub,
    /// Problems met while starting, for the first GUI run to show.
    pub startup_warnings: Vec<String>,
}

/// Wakes whichever loop is running: the egui loop when the GUI is loaded,
/// the bare message loop when it is not.
pub struct Wake {
    pub ctx: parking_lot::Mutex<Option<egui::Context>>,
    pub idle: glossa_platform::idle::Waker,
}

impl Wake {
    pub fn wake(&self) {
        if let Some(ctx) = self.ctx.lock().as_ref() {
            ctx.request_repaint();
        }
        self.idle.wake();
    }
}

fn main_viewport(cfg: &glossa_core::Config) -> egui::ViewportBuilder {
    static ICON: std::sync::OnceLock<std::sync::Arc<egui::IconData>> = std::sync::OnceLock::new();
    let geometry = cfg.windows.get("main").copied();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Glossa")
        .with_app_id("glossa")
        .with_inner_size(geometry.map(|g| [g.width, g.height]).unwrap_or([680.0, 470.0]))
        .with_min_inner_size([420.0, 300.0])
        .with_decorations(!chrome::custom(cfg))
        .with_transparent(style::needs_transparent_root(cfg))
        .with_window_level(if cfg.appearance.main_always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        })
        .with_icon(ICON.get_or_init(|| std::sync::Arc::new(app_icon(64))).clone());
    if let Some(g) = geometry {
        viewport = viewport.with_position([g.x, g.y]);
        if g.maximized {
            viewport = viewport.with_maximized(true);
        }
    }
    viewport
}

#[derive(Debug, PartialEq, Eq)]
enum LoginRoute {
    Start,
    Fallback,
    Skip,
}

fn login_route(task: bool, opted_in: bool, ordinary_token: bool) -> LoginRoute {
    match (task, opted_in, ordinary_token) {
        (true, true, false) => LoginRoute::Start,
        (true, _, _) => LoginRoute::Skip,
        (false, true, true) => LoginRoute::Fallback,
        _ => LoginRoute::Start,
    }
}

fn native_options(cfg: &glossa_core::Config, visible: bool, can_unload: bool) -> eframe::NativeOptions {
    // Fonts for other scripts are loaded lazily by fonts::Fonts.
    let mut options = eframe::NativeOptions {
        viewport: main_viewport(cfg).with_visible(visible),
        run_and_return: can_unload,
        persist_window: false,
        system_font_fallback: false,
        ..Default::default()
    };
    choose_renderer(&mut options, cfg.appearance.renderer, style::needs_transparent_root(cfg));
    options
}

fn desktop_engine(paths: Paths) -> glossa_core::Result<Engine> {
    let engine = Engine::start(paths)?;
    engine.attach_secret_store(glossa_platform::secrets::system_store());
    engine.set_system_dark(glossa_platform::appearance::system_prefers_dark());
    Ok(engine)
}

/// Initialise the local model alongside the graphics driver. This is the
/// Windows window process only. Neither task needs a live event loop.
fn run_client(paths: Paths, start: resident::Start, launch: Launch) -> eframe::Result<()> {
    let began = std::time::Instant::now();
    let model = std::thread::spawn(move || {
        let result = desktop_engine(paths);
        tracing::debug!(ms = began.elapsed().as_millis() as u64, "window model prepared");
        result
    });
    let options = start.options();
    let slot = Rc::new(RefCell::new(None));
    let app_slot = slot.clone();
    eframe::run_native(
        "Glossa",
        options,
        Box::new(move |cc| {
            tracing::debug!(ms = began.elapsed().as_millis() as u64, "window renderer prepared");
            let engine = model.join().map_err(|panic| std::io::Error::other(panic_text(panic.as_ref())))??;
            let pump = glossa_platform::idle::IdlePump::for_current_thread();
            let wake = Arc::new(Wake { ctx: parking_lot::Mutex::new(None), idle: pump.waker() });
            let mut shell = build_shell(engine, wake, true);
            resident::connect(&mut shell, start);
            *app_slot.borrow_mut() = Some(shell);
            Ok(Box::new(app::GlossaApp::new(cc, app_slot, launch)))
        }),
    )?;
    if let Some(shell) = slot.borrow().as_ref() {
        resident::finish(shell);
    }
    Ok(())
}

fn main() -> eframe::Result<()> {
    if std::env::args_os().nth(1).is_some_and(|s| s == "--internal-graphics-test") {
        return graphics_test::probe();
    }
    let worker = resident::bootstrap();
    let mut launch = worker.as_ref().map_or_else(parse_args, resident::Start::launch);
    if launch.screenshot.is_some() {
        screenshot::watchdog();
    }
    let paths = match &launch.home {
        Some(h) => Paths::for_exe_dir(
            std::env::current_exe().ok().and_then(|p| p.parent().map(Into::into)).unwrap_or_default(),
            Some(h.clone()),
        ),
        None => Paths::discover(),
    };
    // The installed task and the ordinary Run entry share the same opt-in.
    // Task Manager can disable both. No module is loaded before this check.
    let login = launch.scheduled_login || (launch.hidden && std::env::args().skip(1).eq(["--hidden"]));
    if login && glossa_platform::shell::supports_admin_login() {
        let eligible = !paths.portable
            && std::env::var_os("GLOSSA_HOME").is_none()
            && glossa_platform::autostart::is_autostart_enabled()
            && glossa_core::Config::load(&paths.config_file())
                .is_ok_and(|cfg| cfg.general.start_with_system && cfg.general.admin_at_login);
        match login_route(launch.scheduled_login, eligible, glossa_platform::shell::can_elevate()) {
            LoginRoute::Skip => return Ok(()),
            LoginRoute::Fallback => {
                // A lower-integrity process may only synchronise with the
                // elevated mutex, whereas acquiring it requests full access.
                for _ in 0..50 {
                    if glossa_platform::instance::is_running(&paths) {
                        return Ok(());
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                if glossa_platform::instance::is_running(&paths) {
                    return Ok(());
                }
            }
            LoginRoute::Start => {}
        }
    } else if launch.scheduled_login {
        return Ok(());
    }
    init_logging(&paths);
    if let Some(skipped) = SKIPPED_ARGS.get() {
        tracing::warn!("command line: {skipped}");
    }
    frametrace::init(&paths.cache_dir);
    glossa_platform::crash::install(&paths.log_file());
    // The desktop portal's permissions to remember (Wayland) live with the data.
    glossa_platform::portal::set_state_dir(&paths.data_dir);
    // Log every panic with its frames. Panics unwind afterwards (release
    // builds too) to the `catch_unwind` around providers, engine jobs and
    // API requests, which fail that one request instead of the program.
    std::panic::set_hook(Box::new(|info| {
        let thread = std::thread::current();
        let thread = thread.name().unwrap_or("unnamed");
        // A stripped build resolves no symbols; then the frames as
        // module+offset are what can be looked up later.
        let resolved = std::backtrace::Backtrace::force_capture().to_string();
        let bt = if resolved.contains("<unknown>") || resolved.trim().is_empty() {
            glossa_platform::crash::stack_trace(0)
        } else {
            format!("\n{resolved}")
        };
        tracing::error!("panic on thread '{thread}': {info}{bt}");
    }));
    crash_test();
    if let Some(start) = worker {
        // The host falls back to local windows if the driver cannot start.
        return run_client(paths, start, launch);
    }

    // One copy per user, session and data folder: a second launch hands its
    // request to the running one over a local pipe or socket (the control
    // API only as a fallback) and leaves.
    let mut instance = None;
    if launch.screenshot.is_none() {
        use glossa_platform::instance::{self, Instance, Message};
        match instance::acquire(&paths) {
            Instance::Primary(guard) => instance = Some(guard),
            // The fallback must not reveal the tray window or send an action.
            Instance::Secondary if login => return Ok(()),
            Instance::Secondary => {
                let message = match &launch.popup_text {
                    Some(text) => Message { action: Action::ShowPopup, text: Some(text.clone()) },
                    None => Message::show(),
                };
                match instance::handoff(&paths, &message, Duration::from_secs(3)) {
                    Ok(()) => {
                        tracing::info!("another Glossa is running; handed over to it");
                        return Ok(());
                    }
                    Err(instance::HandoffError::Unavailable(e)) if hand_over_to_running_instance(&paths, &message) => {
                        tracing::info!("another Glossa is running; handed over through the control API ({e})");
                        return Ok(());
                    }
                    Err(e) => {
                        // The request may have arrived even if its reply was
                        // lost. Never create an unlocked second desktop or
                        // turn a popup into a main-window request.
                        tracing::warn!("another Glossa holds the lock but did not answer: {e:?}");
                        std::process::exit(1);
                    }
                }
            }
        }
    }

    launch.first_profile = cfg!(windows)
        && launch.screenshot.is_none()
        && launch.popup_text.is_none()
        && std::env::var_os("GLOSSA_RENDERER").is_none()
        && !paths.config_file().exists();
    let engine = match desktop_engine(paths.clone()) {
        Ok(e) => e,
        Err(e) => {
            tracing::error!("cannot start: {e}");
            let _ = rfd::MessageDialog::new()
                .set_title("Glossa")
                .set_description(format!("Glossa cannot start:\n\n{e}"))
                .set_level(rfd::MessageLevel::Error)
                .show();
            std::process::exit(1);
        }
    };
    // The daily look for a newer version, when the user switched it on. It
    // lives as long as the process, like the engine, and a run that only
    // renders a screenshot must not touch the network.
    if launch.screenshot.is_none() {
        engine.start_update_schedule();
    }

    if let Some(guard) = &instance {
        let engine = engine.clone();
        guard.set_handler(move |m| engine.request_action(m.action, m.text));
    }

    // macOS: reading and replacing the selection need Accessibility; show
    // the system's prompt rather than failing silently later. Once per
    // build: after a refusal the prompt at every start would only nag, and
    // Options → Permissions can ask again.
    {
        use glossa_platform::permissions::{request, status, Permission, Status};
        if status(Permission::Accessibility) == Status::Missing {
            let marker = paths.cache_dir.join("asked-accessibility");
            let build = std::env::current_exe()
                .and_then(std::fs::metadata)
                .and_then(|m| m.modified())
                .map(|t| format!("{t:?}"))
                .unwrap_or_default();
            if std::fs::read_to_string(&marker).ok().as_deref() != Some(build.as_str()) {
                tracing::info!("asking for the Accessibility permission");
                request(Permission::Accessibility);
                let _ = std::fs::create_dir_all(&paths.cache_dir);
                let _ = std::fs::write(&marker, &build);
            }
        }
    }

    let pump = glossa_platform::idle::IdlePump::for_current_thread();
    let wake = Arc::new(Wake { ctx: parking_lot::Mutex::new(None), idle: pump.waker() });
    let shell = build_shell(engine.clone(), wake.clone(), false);
    let slot: Rc<RefCell<Option<Shell>>> = Rc::new(RefCell::new(Some(shell)));
    // Linux and the BSDs: the same actions on the session bus. Like the
    // instance lock it lives as long as the process, GUI loaded or not;
    // its calls arrive as engine events, as the control API's do.
    let mut dbus = None;
    if cfg_dbus(&engine) {
        match glossa_engine::dbus::start(engine.clone()) {
            Ok(handle) => dbus = Some(handle),
            Err(e) => tracing::warn!("D-Bus service not started: {e}"),
        }
    }

    let cfg = engine.config();
    let can_unload = glossa_platform::idle::IdlePump::supported() && launch.screenshot.is_none();
    // The first run shows the window once, with the note that Glossa lives
    // in the tray (`general.show_tray_hint`).
    let mut start_visible = !launch.hidden
        && (launch.screenshot.is_some()
            || cfg.general.show_tray_hint
            || cfg.general.show_welcome
            || match cfg.general.startup_action {
                glossa_core::config::StartupAction::ShowWindow
                | glossa_core::config::StartupAction::RestorePrevious => true,
                glossa_core::config::StartupAction::MinimizeToTray => {
                    slot.borrow().as_ref().is_some_and(|s| s.tray.is_none())
                }
            });
    let mut split = can_unload
        && !(cfg.history.enabled && cfg.history.clear_on_exit)
        && cfg.appearance.unload_graphics_after_secs > 0
        && slot.borrow().as_ref().is_some_and(|s| s.tray.is_some())
        && std::env::var_os("GLOSSA_SINGLE_PROCESS").is_none();
    let mut first = true;
    let mut window_failed = false;

    loop {
        // Start in the tray with nothing loaded, and come back here whenever
        // the GUI unloads itself.
        if can_unload && !(first && (start_visible || launch.popup_text.is_some())) {
            engine.trim_idle_caches();
            glossa_platform::idle::trim_working_set();
            tracing::debug!("graphics unloaded; waiting in the tray");
            let mut asked_to_quit = false;
            let woke = pump.run_until_with_pressure(
                || {
                    let mut guard = slot.borrow_mut();
                    let Some(shell) = guard.as_mut() else { return true };
                    collect_wake_events(shell, None);
                    asked_to_quit = shell.quit;
                    shell.quit || !shell.pending.is_empty()
                },
                || engine.release_idle_resources(),
            );
            if !woke || asked_to_quit {
                break;
            }
            start_visible =
                slot.borrow().as_ref().is_some_and(|s| s.pending.iter().any(tray::Pending::wants_main_window));
        }
        first = false;
        if split {
            let mut slot = slot.borrow_mut();
            let shell = slot.as_mut().unwrap();
            match resident::run(shell, &pump, &launch, start_visible) {
                Ok(()) if shell.quit => break,
                Ok(()) => {
                    launch.first_profile = false;
                    launch.popup_text = None;
                    start_visible = false;
                    continue;
                }
                Err(e) => {
                    tracing::warn!("UI worker unavailable, using local windows: {e}");
                    split = false;
                }
            }
        }

        let cfg = engine.config();
        let options = native_options(&cfg, start_visible, can_unload);
        // The command-line text belongs to this invocation, not to every
        // later hotkey that wakes the renderer.
        let initial_popup = launch.popup_text.take();
        let mut this_launch = launch.clone();
        launch.first_profile = false;
        this_launch.popup_text = initial_popup;
        this_launch.hidden = !start_visible;
        let app_slot = slot.clone();
        // The window toolkit panics rather than returns when a library it
        // opens at run time is missing (libxkbcommon-x11 on X11). Either
        // way the user is told: with the log in a file, leaving silently
        // looks like a program that does not start.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            eframe::run_native(
                "Glossa",
                options,
                Box::new(move |cc| Ok(Box::new(app::GlossaApp::new(cc, app_slot, this_launch)))),
            )
        }));
        let failure = match result {
            Ok(Ok(())) => None,
            Ok(Err(e)) => Some(e.to_string()),
            Err(panic) => Some(panic_text(panic.as_ref())),
        };
        if let Some(why) = failure {
            tracing::error!("the window system failed: {why}");
            eprintln!("glossa: cannot open a window: {why}");
            if launch.screenshot.is_none() {
                let _ = rfd::MessageDialog::new()
                    .set_title("Glossa")
                    .set_description(format!(
                        "Glossa cannot open a window:\n\n{why}\n\nThe log is {}",
                        paths.log_file().display()
                    ))
                    .set_level(rfd::MessageLevel::Error)
                    .show();
            }
            window_failed = true;
            break;
        }
        let quit = slot.borrow().as_ref().is_none_or(|s| s.quit);
        if quit || !can_unload {
            break;
        }
        launch_once_only(&mut start_visible);
    }

    let mut restart = false;
    let mut elevate = false;
    if let Some(shell) = slot.borrow_mut().take() {
        restart = shell.restart;
        elevate = shell.elevate;
        if let Some(server) = shell.server {
            server.stop();
        }
        shell.engine.shutdown();
        // Dropping the rest releases the hotkeys and the tray icon.
    }
    if restart {
        // Only now, with the lock released: the new copy finds it and the
        // control port free and starts for real instead of handing over to
        // this one.
        drop(instance.take());
        drop(dbus.take());
        if elevate {
            match glossa_platform::shell::restart_elevated() {
                Ok(()) => return Ok(()),
                Err(e) => tracing::warn!("elevation cancelled or failed, restarting normally: {e}"),
            }
        }
        let args: Vec<String> = std::env::args().skip(1).filter(|a| !elevate && a != "--hidden").collect();
        match std::env::current_exe().map(|exe| std::process::Command::new(exe).args(&args).spawn()) {
            Ok(Ok(_)) => tracing::info!("restarting"),
            Ok(Err(e)) | Err(e) => tracing::error!("could not restart: {e}"),
        }
    }
    if window_failed {
        std::process::exit(1);
    }
    Ok(())
}

/// Whether to offer the D-Bus service: the setting, where there is one.
fn cfg_dbus(engine: &Engine) -> bool {
    glossa_engine::dbus::SUPPORTED && engine.config().server.dbus
}

fn launch_once_only(start_visible: &mut bool) {
    *start_visible = false;
}

/// The parts that live as long as the process.
/// The tray icon in the theme's accent colour, changed while mouse mode is
/// on, with the menu's check marks, the menus dark or light as the theme,
/// and what clicks on it do.
pub fn refresh_tray_look(shell: &Shell) {
    let Some(t) = &shell.tray else { return };
    let (accent, dark) = tray::look_of(&shell.engine);
    t.set_look(accent, dark, shell.mouse.running());
    t.set_clicks(&shell.engine.config().tray);
}

/// Mouse mode on or off from the tray, with no GUI needed. A failure to
/// start brings the GUI up to say why.
fn toggle_mouse_mode(shell: &mut Shell) {
    if !mouse::MouseHub::supported() {
        let message = shell.engine.locale().get("mouse.unavailable").to_owned();
        shell.pending.push(tray::Pending::Task(actions::Task::Done { message, error: true }));
        return;
    }
    let on = !shell.engine.config().mouse_mode.enabled;
    let _ = shell.engine.update_config(move |c| c.mouse_mode.enabled = on);
    sync_mouse_mode(shell);
    refresh_tray_look(shell);
}

/// Start or stop mouse mode's watcher; a failure is queued for the GUI to
/// show.
fn sync_mouse_mode(shell: &mut Shell) {
    if let Some(e) = shell.mouse.sync(&shell.engine.config()) {
        let message = shell.engine.locale().fmt("mouse.failed", &e);
        shell.pending.push(tray::Pending::Task(actions::Task::Done { message, error: true }));
    }
}

fn build_shell(engine: Engine, wake: Arc<Wake>, worker: bool) -> Shell {
    let wake_for_mouse = wake.clone();
    {
        let w = wake.clone();
        engine.set_waker(move || w.wake());
    }
    let cfg = engine.config();
    let mut hotkey_errors = Vec::new();
    let hotkeys = if worker {
        None
    } else {
        match glossa_platform::HotkeyService::new() {
            Ok(mut h) => {
                let w = wake.clone();
                h.set_waker(move || w.wake());
                Some(h)
            }
            Err(e) => {
                hotkey_errors.push((None, None, e));
                None
            }
        }
    };
    let tray = if worker {
        None
    } else {
        let w = wake.clone();
        tray::Tray::new(Arc::new(move || w.wake()), &engine.locale(), &cfg.tray)
            .map_err(|e| tracing::warn!("no tray icon: {e}"))
            .ok()
    };
    let mut tray = tray;
    if let Some(t) = tray.as_mut() {
        t.set_panels(tray_panels(&engine));
    }
    if !worker {
        refresh_autostart(&cfg);
    }
    let (server, server_error) = if !worker && cfg.server.enabled {
        match glossa_engine::server::start(engine.clone()) {
            Ok(h) => (Some(h), None),
            Err(e) => {
                tracing::warn!("control API not started: {e}");
                (None, Some(e.to_string()))
            }
        }
    } else {
        (None, None)
    };
    let mut shell = Shell {
        events: engine.subscribe(),
        engine,
        hotkeys,
        hotkey_errors,
        tray,
        server,
        server_error,
        clipboard: glossa_platform::Clipboard::new().map_err(|e| tracing::warn!("no clipboard: {e}")).ok(),
        audio: glossa_platform::AudioPlayer::new(),
        wake,
        pending: Vec::new(),
        quit: false,
        restart: false,
        elevate: false,
        mouse: mouse::MouseHub::new({
            let w = wake_for_mouse.clone();
            Arc::new(move || w.wake())
        }),
        startup_warnings: Vec::new(),
    };
    shell.startup_warnings = engine_startup_warnings(&shell.engine);
    register_hotkeys(&mut shell);
    sync_mouse_mode(&mut shell);
    refresh_tray_look(&shell);
    shell
}

/// Problems the engine met while starting (a configuration it could not
/// read and set aside, say), in the interface language, for the user to see
/// once.
fn engine_startup_warnings(engine: &Engine) -> Vec<String> {
    let locale = engine.locale();
    engine.startup_warnings().iter().map(|w| w.message(&locale)).collect()
}

/// Bind the configured hotkeys; failures are kept for the options page.
pub fn register_hotkeys(shell: &mut Shell) {
    let cfg = shell.engine.config();
    let Some(h) = shell.hotkeys.as_mut() else { return };
    h.unregister_all();
    shell.hotkey_errors.clear();
    if !cfg.hotkeys.enabled {
        return;
    }
    for (action, hotkey) in &cfg.hotkeys.bindings {
        if let Err(e) = h.register(*action, hotkey) {
            tracing::warn!("hotkey {hotkey} for {}: {e}", action.id());
            shell.hotkey_errors.push((Some(*action), None, e));
        }
    }
    register_panel_hotkeys(h, &shell.engine, &cfg, &mut shell.hotkey_errors);
}

/// The `[hotkeys.panels]` bindings: each opens one module panel.
pub fn register_panel_hotkeys(
    h: &mut glossa_platform::HotkeyService,
    engine: &glossa_engine::Engine,
    cfg: &glossa_core::Config,
    errors: &mut Vec<HotkeyFailure>,
) {
    // Only for modules that may run: one waiting for approval (or not
    // loaded) gets no hotkey until it is approved and loaded.
    let registry = engine.registry();
    let allowed = |panel: &str| {
        let module = panel.split_once('/').map(|(m, _)| m).unwrap_or(panel);
        registry.entry(module).is_some_and(|e| !e.pending)
    };
    for (panel, hotkey) in cfg.hotkeys.panels.iter().filter(|(p, _)| allowed(p)) {
        if let Err(e) = h.register_panel(panel, hotkey) {
            tracing::warn!("hotkey {hotkey} for panel {panel}: {e}");
            errors.push((Some(Action::OpenPanel), Some(panel.clone()), e));
        }
    }
}

/// The panels the tray's Modules submenu offers: `(module/panel, title)`.
pub fn tray_panels(engine: &glossa_engine::Engine) -> Vec<(String, String)> {
    engine.panels().into_iter().filter(|p| p.open_from.iter().any(|o| o == "tray")).map(|p| (p.id, p.title)).collect()
}

/// A hotkey that could not be set up, for which action (none when the
/// hotkey service itself failed) and, for `open_panel`, which panel.
pub type HotkeyFailure = (Option<Action>, Option<String>, glossa_platform::HotkeyError);

/// A hotkey failure in the interface language, after the action's name when
/// there is one; the options page lists these.
pub fn hotkey_error_text(
    locale: &glossa_core::Locale,
    action: Option<Action>,
    panel: Option<&str>,
    e: &glossa_platform::HotkeyError,
) -> String {
    use glossa_platform::HotkeyError as E;
    let text = match e {
        E::Unsupported { reason } => locale.fmt("options.hotkeys.unsupported", reason),
        E::UnknownKey(key) => locale.fmt("options.hotkeys.unknown_key", key),
        E::Taken { hotkey } => locale.fmt("options.hotkeys.taken", hotkey),
        E::Failed { hotkey, detail } => locale.fmt_args("options.hotkeys.failed", &[hotkey, detail]),
    };
    match (action, panel) {
        (_, Some(p)) => format!("{} {p}: {text}", locale.get("action.open_panel")),
        (Some(a), None) => format!("{}: {text}", locale.get(&format!("action.{}", a.id()))),
        (None, None) => text,
    }
}

/// Gather what should wake the GUI while it is unloaded.
fn collect_wake_events(shell: &mut Shell, visible: Option<bool>) {
    if let Some(h) = shell.hotkeys.as_mut() {
        while let Some((a, text)) = h.poll_with_text() {
            if text.is_some() || visible.is_some() {
                shell.pending.push(tray::Pending::Action(a, text));
            } else if actions::needs_selection(a) {
                // Read it now, before the windows exist (see `read_selection`).
                if let Some(task) = actions::read_selection(&shell.engine.config(), a) {
                    shell.pending.push(tray::Pending::Task(task));
                }
            } else {
                shell.pending.push(tray::Pending::Action(a, None));
            }
        }
    }
    if let Some(t) = &shell.tray {
        for e in t.poll() {
            match e {
                e @ (tray::TrayEvent::Action(Action::Quit)
                | tray::TrayEvent::ToggleHotkeys
                | tray::TrayEvent::ToggleMouseMode)
                    if visible.is_some() =>
                {
                    shell.pending.push(tray::Pending::Tray(e))
                }
                tray::TrayEvent::Action(Action::Quit) => shell.quit = true,
                tray::TrayEvent::ToggleMouseMode => toggle_mouse_mode(shell),
                tray::TrayEvent::Click(kind, mark) => {
                    use tray::ClickPlan;
                    let cfg = shell.engine.config();

                    match tray::plan_click(&cfg.tray, kind, visible.unwrap_or(false), mouse::MouseHub::supported()) {
                        ClickPlan::Nothing => {}
                        ClickPlan::HideMain => shell.pending.push(tray::Pending::Hide),
                        ClickPlan::Quit if visible.is_some() => {
                            shell.pending.push(tray::Pending::Action(Action::Quit, None))
                        }
                        ClickPlan::ToggleMouseMode if visible.is_some() => {
                            shell.pending.push(tray::Pending::Tray(tray::TrayEvent::ToggleMouseMode))
                        }
                        ClickPlan::Menu => {
                            if let Some(t) = &shell.tray {
                                t.show_menu();
                            }
                        }
                        ClickPlan::Quit => shell.quit = true,
                        ClickPlan::ToggleMouseMode => toggle_mouse_mode(shell),
                        ClickPlan::ShowMain => shell.pending.push(tray::Pending::Tray(tray::TrayEvent::ShowMain)),
                        // Read now, before the windows exist (see `read_selection`).
                        ClickPlan::Selection(a) => {
                            if let Some(task) = actions::read_selection_after_click(&cfg, a, mark) {
                                shell.pending.push(tray::Pending::Task(task));
                            }
                        }
                        ClickPlan::Perform(a) => shell.pending.push(tray::Pending::Action(a, None)),
                    }
                }
                tray::TrayEvent::ToggleHotkeys => {
                    let on = !shell.engine.config().hotkeys.enabled;
                    let _ = shell.engine.update_config(move |c| c.hotkeys.enabled = on);
                    register_hotkeys(shell);
                    if let Some(t) = &shell.tray {
                        t.set_hotkeys_checked(on);
                    }
                }
                other => shell.pending.push(tray::Pending::Tray(other)),
            }
        }
    }
    for (g, seen) in shell.mouse.poll() {
        // Read now, before any window exists (see `read_selection`). A
        // press has no popup to close here; `selection_task` skips it.
        if let Some(task) = mouse::selection_task(&shell.engine.config(), g, seen) {
            shell.pending.push(tray::Pending::Task(task));
        }
    }
    while let Ok(ev) = shell.events.try_recv() {
        match ev {
            glossa_engine::Event::Action { action, text } => {
                if action == Action::Quit && visible.is_none() {
                    shell.quit = true;
                } else {
                    shell.pending.push(tray::Pending::Action(action, text));
                }
            }
            // The tray's menu is up while the windows are not: it follows a
            // language chosen from the command line or the control API.
            glossa_engine::Event::ConfigChanged | glossa_engine::Event::ModulesReloaded => {
                if let Some(t) = shell.tray.as_mut() {
                    t.set_locale(&shell.engine.locale());
                    t.set_panels(tray_panels(&shell.engine));
                }
                if visible.is_some() || matches!(ev, glossa_engine::Event::ModulesReloaded) {
                    // Panel hotkeys follow which modules may run.
                    register_hotkeys(shell);
                }
                if let Some(t) = &shell.tray {
                    let cfg = shell.engine.config();
                    t.set_hotkeys_checked(cfg.hotkeys.enabled);
                    t.set_clicks(&cfg.tray);
                    let (accent, dark) = tray::look_of(&shell.engine);
                    t.set_look(accent, dark, cfg.mouse_mode.enabled);
                }
            }
            _ => {}
        }
    }
}

/// Pick how windows are drawn.
///
/// The settings choose (Appearance → renderer); `GLOSSA_RENDERER` overrides
/// for one run. Measured on Windows with an NVIDIA card, OpenGL was the
/// lightest (~75 MB private), the GPU path through wgpu the heaviest
/// (~385 MB), and WARP software rendering in between in working set but
/// worse in commit (~340 MB) — which is why OpenGL is the default, and why the
/// GUI unloads entirely while it sits in the tray.
///
/// On Windows, `Renderer::Gpu` defaults to DX12 and prefers an integrated GPU
/// so dual-GPU laptops do not load Vulkan/GL drivers or wake the discrete card.
/// `Renderer::Software` disables dithering and low-latency presenting to avoid
/// extra per-pixel and frame-pacing work during CPU rasterisation.
///
/// `transparent` (a backdrop or window transparency is on) matters to wgpu
/// on Windows: a swapchain made for the window's HWND, which Vulkan and
/// wgpu's DX12 default both use, is opaque, so DWM can show nothing behind
/// it. DX12 can instead present to a DirectComposition visual over the
/// window, which supports premultiplied alpha, and that is what lets Mica,
/// Acrylic and the transparency slider through.
fn choose_renderer(options: &mut eframe::NativeOptions, configured: glossa_core::config::Renderer, transparent: bool) {
    use eframe::{egui_wgpu, wgpu};
    let composited = |setup: &mut egui_wgpu::WgpuSetupCreateNew| {
        if cfg!(windows) && transparent {
            setup.instance_descriptor.backends = wgpu::Backends::DX12;
            setup.instance_descriptor.backend_options.dx12.presentation_system =
                wgpu::Dx12SwapchainKind::DxgiFromVisual;
        }
    };
    use glossa_core::config::Renderer;
    // The variable takes every spelling the config file does (`open_gl`,
    // `glow`, `gpu`, `wgpu`, `software`…); an unknown one is ignored.
    let choice = std::env::var("GLOSSA_RENDERER").ok().and_then(|v| Renderer::from_name(&v)).unwrap_or(configured);
    match choice.for_platform(cfg!(windows)) {
        Renderer::Dx11 | Renderer::Dx10 | Renderer::Dx9 => {
            #[cfg(windows)]
            match direct3d::create(choice) {
                Ok(painter) => {
                    options.renderer = eframe::Renderer::Wgpu;
                    options.native_painter = Some(painter);
                    return;
                }
                Err(e) => {
                    let _ = DIRECT3D_LEVEL.set(None);
                    tracing::warn!(?choice, "Direct3D startup failed; using OpenGL: {e}");
                }
            }
            options.renderer = eframe::Renderer::Glow;
        }
        Renderer::OpenGl => options.renderer = eframe::Renderer::Glow,
        Renderer::Gpu => {
            options.renderer = eframe::Renderer::Wgpu;
            if let egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
                if cfg!(windows) {
                    // Default to DX12 on Windows and prefer the integrated GPU so
                    // dual-GPU laptops avoid loading extra backends or waking a
                    // discrete card (which adds hundreds of MB of private memory).
                    setup.instance_descriptor.backends = wgpu::Backends::DX12;
                    setup.power_preference = wgpu::PowerPreference::LowPower;
                    setup.native_adapter_selector = Some(std::sync::Arc::new(
                        |adapters: &[wgpu::Adapter], _surface: Option<&wgpu::Surface<'_>>| {
                            let pick = |t: wgpu::DeviceType| adapters.iter().find(|a| a.get_info().device_type == t);
                            pick(wgpu::DeviceType::IntegratedGpu)
                                .or_else(|| pick(wgpu::DeviceType::DiscreteGpu))
                                .or_else(|| pick(wgpu::DeviceType::Cpu))
                                .or(adapters.first())
                                .cloned()
                                .ok_or_else(|| "no graphics adapter".to_owned())
                        },
                    ));
                }
                composited(setup);
            }
        }
        _ => {
            options.renderer = eframe::Renderer::Wgpu;
            // Skip dithering and low-latency queuing under software rasterisation
            // to cut per-pixel fragment work and frame-pacing churn on the CPU.
            options.dithering = false;
            options.wgpu_options.surface = egui_wgpu::SurfaceConfig {
                present_mode: wgpu::PresentMode::Fifo,
                desired_maximum_frame_latency: Some(2),
            };
            let mut setup = egui_wgpu::WgpuSetupCreateNew::without_display_handle();
            if cfg!(windows) {
                // Enumerating adapters through DXGI does not load the GPU's
                // driver; a Vulkan or GL instance would.
                setup.instance_descriptor.backends = wgpu::Backends::DX12;
            }
            setup.power_preference = wgpu::PowerPreference::LowPower;
            setup.native_adapter_selector =
                Some(std::sync::Arc::new(|adapters: &[wgpu::Adapter], _surface: Option<&wgpu::Surface<'_>>| {
                    let pick = |t: wgpu::DeviceType| adapters.iter().find(|a| a.get_info().device_type == t);
                    pick(wgpu::DeviceType::Cpu)
                        .or_else(|| pick(wgpu::DeviceType::IntegratedGpu))
                        .or(adapters.first())
                        .cloned()
                        .ok_or_else(|| "no graphics adapter".to_owned())
                }));
            composited(&mut setup);
            options.wgpu_options.wgpu_setup = egui_wgpu::WgpuSetup::CreateNew(setup);
        }
    }
}

/// What a caught panic said, for a message to the user.
fn panic_text(panic: &(dyn std::any::Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "an internal error (see the log)".to_owned())
}

/// Development aid: `GLOSSA_CRASH_TEST=panic|native` crashes on purpose, to
/// check what the crash loggers leave in the log.
fn crash_test() {
    match std::env::var("GLOSSA_CRASH_TEST").as_deref() {
        Ok("panic") => {
            let max = std::hint::black_box(2.0f32);
            let _ = std::hint::black_box(1.0f32).clamp(20.0, max);
        }
        Ok("native") => {
            // SAFETY: deliberately not safe; this is the crash being tested.
            unsafe { std::ptr::write_volatile(std::hint::black_box(16usize) as *mut u32, 1) };
        }
        _ => {}
    }
}

fn init_logging(paths: &Paths) {
    let filter =
        tracing_subscriber::EnvFilter::try_from_env("GLOSSA_LOG").unwrap_or_else(|_| "info,glossa=debug".into());
    let _ = std::fs::create_dir_all(&paths.cache_dir);
    use tracing_subscriber::prelude::*;
    let registry = tracing_subscriber::registry().with(diagnostics::SupportTrace.with_filter(
        tracing_subscriber::filter::filter_fn(|m| {
            m.target().starts_with("glossa") && *m.level() <= tracing::Level::DEBUG
        }),
    ));
    let layer = tracing_subscriber::fmt::layer().with_ansi(false);
    match std::fs::OpenOptions::new().create(true).append(true).open(paths.log_file()) {
        Ok(file) => {
            let _ = registry.with(layer.with_writer(std::sync::Mutex::new(file)).with_filter(filter)).try_init();
        }
        Err(_) => {
            let _ = registry.with(layer.with_filter(filter)).try_init();
        }
    }
}

/// With "start with the system" on, point the autostart entry at this copy
/// of the program, so it survives the program being moved or updated in a
/// new folder. An entry the user removed elsewhere is not added back, and a
/// throwaway data folder (`GLOSSA_HOME`) leaves the system alone.
fn refresh_autostart(cfg: &glossa_core::Config) {
    use glossa_platform::autostart;
    if !cfg.general.start_with_system || std::env::var_os("GLOSSA_HOME").is_some() || !autostart::is_autostart_enabled()
    {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Err(e) = autostart::set_autostart(true, &exe, &["--hidden".to_owned()]) {
            tracing::debug!("autostart entry not refreshed: {e}");
        }
    }
}

/// Ask an already running Glossa to show its main window. True if one
/// answered.
fn hand_over_to_running_instance(paths: &Paths, message: &glossa_platform::instance::Message) -> bool {
    // The API interprets an empty body as a request to read the selection.
    if message.text.as_deref() == Some("") {
        return false;
    }
    // Only the Glossa that owns this data folder, and only once it has
    // proved to be that one: the port in the settings may be anybody's, and
    // whoever listens there must not be handed the token.
    let Some(running) =
        glossa_engine::server::find_running(paths, glossa_platform::secrets::system_store().as_deref()).running()
    else {
        return false;
    };
    let url = format!("http://{}/v1/action/{}", running.addr, message.action.id());
    let settings = glossa_core::config::Network {
        timeout_secs: 1,
        max_retries: 0,
        proxy: glossa_core::config::Proxy { mode: glossa_core::config::ProxyMode::None, ..Default::default() },
        ..Default::default()
    };
    let Ok(http) = glossa_net::HttpClient::new(&settings) else { return false };
    let req = glossa_net::HttpRequest::post(url)
        .body(message.text.as_deref().unwrap_or_default().as_bytes())
        .header("Authorization", format!("Bearer {}", running.token))
        .timeout(Duration::from_millis(600));
    matches!(glossa_net::Http::send(&http, req), Ok(r) if r.status == 202)
}

/// The application icon, drawn rather than shipped: two overlapping speech
/// bubbles on a rounded blue square.
pub fn app_icon(size: u32) -> egui::IconData {
    tinted_icon(size, [0.16, 0.55, 0.89])
}

/// The child windows' icon, drawn once. egui tells an icon change by the
/// pointer, so a fresh copy per frame (as `chrome::builder` made) had it
/// redraw the icon and hand it to the system on every frame of every
/// open window.
pub fn window_icon() -> std::sync::Arc<egui::IconData> {
    static ICON: std::sync::OnceLock<std::sync::Arc<egui::IconData>> = std::sync::OnceLock::new();
    ICON.get_or_init(|| std::sync::Arc::new(app_icon(32))).clone()
}

/// The icon with another base colour (the tray follows the theme's accent).
pub fn tinted_icon(size: u32, base: [f32; 3]) -> egui::IconData {
    let n = size as f32;
    let shade = |k: f32| [base[0] * k, base[1] * k, base[2] * k];
    // The back bubble is white with a hint of the base colour.
    let pale = [0.85 + base[0] * 0.15, 0.85 + base[1] * 0.15, 0.85 + base[2] * 0.15];
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let rounded = |x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32| -> f32 {
        // Signed distance to a rounded rectangle (negative inside).
        let cx = x.clamp(x0 + r, x1 - r);
        let cy = y.clamp(y0 + r, y1 - r);
        ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r
    };
    for py in 0..size {
        for px in 0..size {
            let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
            let mut out = [0f32; 4];
            let mut over = |col: [f32; 3], alpha: f32| {
                let a = alpha.clamp(0.0, 1.0);
                for i in 0..3 {
                    out[i] = out[i] * (1.0 - a) + col[i] * a;
                }
                out[3] = out[3] + a * (1.0 - out[3]);
            };
            // Background square, vertical gradient.
            let d = rounded(x, y, 0.0, 0.0, n, n, n * 0.22);
            let t = y / n;
            over(shade(1.0 - 0.18 * t), 0.5 - d);
            // Back bubble (light), offset up-left, with a tail.
            let d1 = rounded(x, y, n * 0.14, n * 0.17, n * 0.62, n * 0.52, n * 0.08).min(tail(
                x,
                y,
                n * 0.22,
                n * 0.50,
                n * 0.32,
                n * 0.50,
                n * 0.20,
                n * 0.62,
            ));
            over(pale, 0.5 - d1);
            // Front bubble (white), offset down-right.
            let d2 = rounded(x, y, n * 0.38, n * 0.42, n * 0.86, n * 0.77, n * 0.08).min(tail(
                x,
                y,
                n * 0.68,
                n * 0.75,
                n * 0.78,
                n * 0.75,
                n * 0.80,
                n * 0.88,
            ));
            over([1.0, 1.0, 1.0], 0.5 - d2);
            // Two "text" bars on each bubble.
            for (bx0, by, bx1) in [(0.22, 0.29, 0.52), (0.22, 0.38, 0.44), (0.46, 0.55, 0.78), (0.46, 0.64, 0.70)] {
                let db = rounded(x, y, n * bx0, n * by - n * 0.025, n * bx1, n * by + n * 0.025, n * 0.025);
                over(shade(0.92), 0.5 - db);
            }
            let i = ((py * size + px) * 4) as usize;
            rgba[i] = (out[0] * 255.0) as u8;
            rgba[i + 1] = (out[1] * 255.0) as u8;
            rgba[i + 2] = (out[2] * 255.0) as u8;
            rgba[i + 3] = (out[3] * 255.0) as u8;
        }
    }
    egui::IconData { rgba, width: size, height: size }
}

/// The menu-bar icon on macOS: the two bubbles as a black mask (the text
/// bars cut out), which macOS paints to suit a light or dark menu bar.
pub fn template_icon(size: u32) -> egui::IconData {
    let n = size as f32;
    let rounded = |x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32| -> f32 {
        let cx = x.clamp(x0 + r, x1 - r);
        let cy = y.clamp(y0 + r, y1 - r);
        ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r
    };
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for py in 0..size {
        for px in 0..size {
            let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
            // The same layout as the app icon, spread over the whole square.
            let back = rounded(x, y, n * 0.02, n * 0.06, n * 0.64, n * 0.52, n * 0.1).min(tail(
                x,
                y,
                n * 0.12,
                n * 0.50,
                n * 0.26,
                n * 0.50,
                n * 0.10,
                n * 0.66,
            ));
            let front = rounded(x, y, n * 0.34, n * 0.38, n * 0.98, n * 0.84, n * 0.1).min(tail(
                x,
                y,
                n * 0.74,
                n * 0.82,
                n * 0.88,
                n * 0.82,
                n * 0.90,
                n * 0.98,
            ));
            let mut a = (0.5 - front).clamp(0.0, 1.0);
            // The back bubble shows only outside the front one, a little lighter.
            a = a.max((0.5 - back).clamp(0.0, 1.0) * 0.6 * (1.0 - (0.5 - front + 1.5).clamp(0.0, 1.0)));
            for (bx0, by, bx1) in [(0.44, 0.55, 0.86), (0.44, 0.67, 0.72)] {
                let bar = rounded(x, y, n * bx0, n * by - n * 0.035, n * bx1, n * by + n * 0.035, n * 0.035);
                a *= 1.0 - (0.5 - bar).clamp(0.0, 1.0);
            }
            rgba[((py * size + px) * 4 + 3) as usize] = (a * 255.0) as u8;
        }
    }
    egui::IconData { rgba, width: size, height: size }
}

/// Signed distance to a triangle (a bubble's tail), approximately.
#[allow(clippy::too_many_arguments)] // three points, spelled out
fn tail(x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32, cx: f32, cy: f32) -> f32 {
    let edge = |px: f32, py: f32, qx: f32, qy: f32| {
        let (ex, ey) = (qx - px, qy - py);
        let len = (ex * ex + ey * ey).sqrt().max(1e-3);
        ((x - px) * ey - (y - py) * ex) / len
    };
    let d = edge(ax, ay, bx, by).max(edge(bx, by, cx, cy)).max(edge(cx, cy, ax, ay));
    // Orientation-agnostic: flip if the triangle winds the other way.
    let area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
    if area < 0.0 {
        -edge(ax, ay, bx, by).min(-edge(bx, by, cx, cy)).min(-edge(cx, cy, ax, ay))
    } else {
        d
    }
}

#[cfg(test)]
mod tests {
    use super::{help_text, parse, Flag, Invocation, FLAGS};

    fn args(list: &[&str]) -> Result<Invocation, String> {
        parse(list.iter().map(|s| (*s).to_owned()))
    }

    #[test]
    fn help_lists_every_flag_the_parser_takes() {
        let help = help_text();
        let cli_md = include_str!("../../../docs/cli.md");
        let section = cli_md.split("## The desktop program's own flags").nth(1).expect("the section in docs/cli.md");
        for doc in FLAGS {
            for name in doc.names {
                assert!(help.contains(name), "--help does not mention {name}");
                assert!(section.contains(&format!("`{name}")), "docs/cli.md does not mention {name}");
                // And the parser takes it, under that spelling.
                let line: Vec<&str> =
                    if doc.value.is_empty() || doc.flag == Flag::Screenshot { vec![name] } else { vec![name, "value"] };
                assert!(args(&line).is_ok(), "{name} is listed but not parsed");
            }
        }
        // One row per flag, so none can be parsed without being listed.
        for (i, doc) in FLAGS.iter().enumerate() {
            assert!(FLAGS[..i].iter().all(|other| other.flag != doc.flag), "{:?} is listed twice", doc.flag);
        }
    }

    #[test]
    fn only_a_consented_elevated_login_can_take_the_scheduled_path() {
        use super::{login_route, LoginRoute::*};
        assert_eq!(login_route(true, true, false), Start);
        assert_eq!(login_route(true, true, true), Skip);
        assert_eq!(login_route(true, false, false), Skip);
        assert_eq!(login_route(false, false, true), Start);
        assert_eq!(login_route(false, true, true), Fallback);
        assert!(matches!(args(&["--scheduled-login"]), Ok(Invocation::Run(l)) if l.scheduled_login && l.hidden));
    }

    #[test]
    fn flags_are_read_and_mistakes_are_errors() {
        let Ok(Invocation::Run(l)) = args(&["--hidden", "--home=/tmp/g", "--popup", "hello"]) else { panic!() };
        assert!(l.hidden && l.home.as_deref() == Some(std::path::Path::new("/tmp/g")));
        assert_eq!(l.popup_text.as_deref(), Some("hello"));
        let Ok(Invocation::Run(l)) = args(&["--tray", "--home", "x", "--screenshot", "about", "a.png"]) else {
            panic!()
        };
        assert_eq!(l.screenshot, Some(("about".to_owned(), "a.png".into())));
        // Autostart's command line, and no arguments at all.
        assert!(matches!(args(&["--hidden"]), Ok(Invocation::Run(l)) if l.hidden));
        assert!(matches!(args(&[]), Ok(Invocation::Run(l)) if !l.hidden));

        assert!(matches!(args(&["--help"]), Ok(Invocation::Help)));
        assert!(matches!(args(&["-h"]), Ok(Invocation::Help)));
        assert!(matches!(args(&["--hidden", "--version"]), Ok(Invocation::Version)));
        assert!(matches!(args(&["--screenshot-list"]), Ok(Invocation::ScreenshotList)));

        assert_eq!(args(&["--hiden"]).unwrap_err(), "unknown flag --hiden");
        assert_eq!(args(&["--frobnicate=1"]).unwrap_err(), "unknown flag --frobnicate");
        assert!(args(&["stray"]).unwrap_err().contains("unexpected argument"));
        assert!(args(&["--home"]).unwrap_err().contains("needs a value"));
        assert!(args(&["--hidden=yes"]).unwrap_err().contains("takes no value"));

        // Without a console the rest of the line still counts.
        let mut skipped = Some(Vec::new());
        let line = ["--frobnicate", "--hidden", "stray"].map(String::from);
        let Ok(Invocation::Run(launch)) = super::parse_with(line, &mut skipped) else { panic!("not a launch") };
        assert!(launch.hidden);
        assert_eq!(skipped.unwrap(), ["--frobnicate", "stray"]);
    }

    /// Finder and LaunchServices add arguments of their own to an app's
    /// command line; they must not stop it from starting.
    #[test]
    #[cfg(target_os = "macos")]
    fn arguments_macos_adds_are_ignored() {
        let Ok(Invocation::Run(l)) =
            args(&["-psn_0_123456", "-NSDocumentRevisionsDebugMode", "YES", "-AppleLanguages", "(en)", "--hidden"])
        else {
            panic!()
        };
        assert!(l.hidden);
        assert!(matches!(args(&["-ApplePersistenceIgnoreState", "--hidden"]), Ok(Invocation::Run(l)) if l.hidden));
    }

    /// Writes the application icon as a PNG when `GLOSSA_ICON_OUT` names a
    /// file, for the README and installers:
    /// `GLOSSA_ICON_OUT=assets/icons/glossa.png cargo test -p glossa-ui-egui export_icon -- --ignored`
    #[test]
    fn template_icon_is_a_mask_with_the_bars_cut_out() {
        let icon = super::template_icon(36);
        let alpha = |x: u32, y: u32| icon.rgba[((y * 36 + x) * 4 + 3) as usize];
        assert!(icon.rgba.chunks(4).all(|p| p[0] == 0 && p[1] == 0 && p[2] == 0), "black only");
        assert_eq!(alpha(0, 35), 0, "corner is clear");
        assert!(alpha(16, 16) > 200, "front bubble is solid");
        assert!(alpha(25, 20) < 60, "text bar is cut out");
        // Written out for a look when GLOSSA_TEMPLATE_OUT names a file.
        if let Some(out) = std::env::var_os("GLOSSA_TEMPLATE_OUT") {
            let big = super::template_icon(256);
            image::RgbaImage::from_raw(256, 256, big.rgba).unwrap().save(out).unwrap();
        }
    }

    #[test]
    #[ignore]
    fn export_icon() {
        let Some(out) = std::env::var_os("GLOSSA_ICON_OUT") else { return };
        let out = std::path::PathBuf::from(out);
        let png = |size: u32| {
            let icon = super::app_icon(size);
            let mut bytes = Vec::new();
            image::RgbaImage::from_raw(icon.width, icon.height, icon.rgba)
                .unwrap()
                .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
                .unwrap();
            bytes
        };
        std::fs::write(&out, png(256)).unwrap();
        // The same as a Windows .ico (PNG frames), for the executable's
        // resources (build.rs).
        let sizes = [16u32, 24, 32, 48, 64, 128, 256];
        let frames: Vec<Vec<u8>> = sizes.iter().map(|&s| png(s)).collect();
        let mut ico = Vec::new();
        ico.extend_from_slice(&[0, 0, 1, 0]);
        ico.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
        let mut offset = 6 + 16 * sizes.len() as u32;
        for (size, frame) in sizes.iter().zip(&frames) {
            let side = if *size >= 256 { 0 } else { *size as u8 };
            ico.extend_from_slice(&[side, side, 0, 0, 1, 0, 32, 0]);
            ico.extend_from_slice(&(frame.len() as u32).to_le_bytes());
            ico.extend_from_slice(&offset.to_le_bytes());
            offset += frame.len() as u32;
        }
        for frame in &frames {
            ico.extend_from_slice(frame);
        }
        std::fs::write(out.with_extension("ico"), ico).unwrap();
    }
}
