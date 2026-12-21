//! An explicit Show Glossa hotkey is a user action, but winit has no
//! timestamp for it. KWin otherwise only marks the window as demanding attention.

use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt as _, CreateWindowAux, EventMask, MapState, PropMode, Window,
    WindowClass,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

/// Called only for an explicit hotkey in a native X11 session.
pub fn activate_main() {
    let _ = std::thread::Builder::new().name("glossa-activate".into()).spawn(|| {
        let _ = request();
    });
}

fn request() -> Option<()> {
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen)?.root;
    // Keep the original timestamp through mapping so that a later user
    // action in another application can take precedence.
    let time = server_time(&conn, root)?;
    let atom = |name: &[u8]| Some(conn.intern_atom(true, name).ok()?.reply().ok()?.atom).filter(|&id| id != 0);
    let list = atom(b"_NET_CLIENT_LIST")?;
    let pid = atom(b"_NET_WM_PID")?;
    let active = atom(b"_NET_ACTIVE_WINDOW")?;
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        let clients = conn.get_property(false, root, list, AtomEnum::WINDOW, 0, 4096).ok()?.reply().ok()?;
        if let Some(win) = clients.value32()?.find(|&w| is_main(&conn, w, pid) == Some(true)) {
            // EWMH source 1 means an application. The WM decides whether
            // to grant the request, exactly once per hotkey.
            let event = ClientMessageEvent::new(32, win, active, [1, time, 0, 0, 0]);
            let mask = EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT;
            conn.send_event(false, root, mask, event).ok()?.check().ok()?;
            return Some(());
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    None
}

fn is_main(conn: &RustConnection, win: Window, pid: u32) -> Option<bool> {
    let owner = conn.get_property(false, win, pid, AtomEnum::CARDINAL, 0, 1).ok()?.reply().ok()?;
    if owner.value32()?.next()? != std::process::id() {
        return Some(false);
    }
    let name = conn.get_property(false, win, AtomEnum::WM_NAME, AtomEnum::ANY, 0, 8).ok()?.reply().ok()?;
    Some(name.value == b"Glossa" && conn.get_window_attributes(win).ok()?.reply().ok()?.map_state == MapState::VIEWABLE)
}

fn server_time(conn: &RustConnection, root: Window) -> Option<u32> {
    // The private connection owns this unmapped window and destroys it
    // on drop. A checked change guarantees PropertyNotify has been queued.
    let win = conn.generate_id().ok()?;
    let attrs = CreateWindowAux::default().event_mask(EventMask::PROPERTY_CHANGE);
    conn.create_window(0, win, root, 0, 0, 1, 1, 0, WindowClass::INPUT_ONLY, 0, &attrs).ok()?;
    conn.change_property8(PropMode::REPLACE, win, AtomEnum::WM_NAME, AtomEnum::STRING, b"").ok()?.check().ok()?;
    while let Some(event) = conn.poll_for_event().ok()? {
        match event {
            Event::PropertyNotify(e) if e.window == win => return Some(e.time),
            _ => {}
        }
    }
    None
}
