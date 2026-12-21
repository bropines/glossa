//! Klipper can repopulate X11 PRIMARY after the user clears a selection,
//! even with clipboard synchronisation disabled. Only its replacement carries
//! this MIME marker. Comparing text would also reject genuine selections.

use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, CreateWindowAux, WindowClass};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

const RESTORED: &[u8] = b"application/x-kde-onlyReplaceEmpty";

fn klipper_owner(name: &[u8]) -> bool {
    matches!(name, b"Qt Selection Owner for plasmashell" | b"Qt Selection Owner for klipper")
}

fn primary(conn: &RustConnection) -> Option<u32> {
    Some(conn.get_selection_owner(AtomEnum::PRIMARY.into()).ok()?.reply().ok()?.owner)
}

/// Keep the ordinary PRIMARY path when the desktop has no Klipper. Query
/// the marker alone before reading text and never touch CLIPBOARD here.
pub(super) fn read(allow_clipboard: bool, read_primary: impl FnOnce() -> Option<String>) -> Option<String> {
    if allow_clipboard {
        return read_primary();
    }
    let (conn, screen) = x11rb::connect(None).ok()?;
    let owner = primary(&conn)?;
    if owner == x11rb::NONE {
        return None;
    }
    let root = conn.setup().roots.get(screen)?.root;
    if restored(&conn, root, owner)? {
        return None;
    }
    // A user clearing the selection during the read can hand ownership to
    // Klipper before our clipboard library actually requests the text.
    let text = read_primary()?;
    (primary(&conn) == Some(owner)).then_some(text)
}

fn restored(conn: &RustConnection, root: u32, owner: u32) -> Option<bool> {
    let name = conn.get_property(false, owner, AtomEnum::WM_NAME, AtomEnum::STRING, 0, 32).ok()?.reply().ok()?;
    if !klipper_owner(&name.value) {
        return Some(false);
    }
    let marker = conn.intern_atom(true, RESTORED).ok()?.reply().ok()?.atom;
    if marker == x11rb::NONE {
        return Some(false);
    }
    // The requestor is never mapped. Dropping this private connection
    // destroys the window and its property, including on an early return.
    let window = conn.generate_id().ok()?;
    conn.create_window(0, window, root, 0, 0, 1, 1, 0, WindowClass::INPUT_ONLY, 0, &CreateWindowAux::default()).ok()?;
    conn.convert_selection(window, AtomEnum::PRIMARY.into(), marker, marker, x11rb::CURRENT_TIME).ok()?;
    conn.flush().ok()?;
    let deadline = Instant::now() + Duration::from_millis(250);
    while Instant::now() < deadline {
        match conn.poll_for_event().ok()? {
            Some(Event::SelectionNotify(event)) if event.requestor == window && event.target == marker => {
                if event.property != marker {
                    return Some(false);
                }
                let data = conn.get_property(false, window, marker, AtomEnum::ANY, 0, 1).ok()?.reply().ok()?;
                return Some(data.format == 8 && data.bytes_after == 0 && data.value == b"1");
            }
            Some(_) => {}
            None => std::thread::sleep(Duration::from_millis(2)),
        }
    }
    // A stalled clipboard manager cannot vouch for a real selection.
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_klipper_owner_windows_are_probed() {
        assert!(klipper_owner(b"Qt Selection Owner for plasmashell"));
        assert!(klipper_owner(b"Qt Selection Owner for klipper"));
        assert!(!klipper_owner(b"Qt Selection Owner for kate"));
        assert!(!klipper_owner(b"plasmashell"));
        assert!(!klipper_owner(b"Qt Selection Owner for plasmashell-extra"));
    }

    #[test]
    fn explicit_clipboard_opt_in_preserves_primary() {
        assert_eq!(read(true, || Some("selected".into())).as_deref(), Some("selected"));
    }

    #[test]
    #[ignore = "requires X11 Plasma with Klipper restoring a cleared PRIMARY"]
    fn restored_text_is_never_requested() {
        let (conn, screen) = x11rb::connect(None).unwrap();
        let owner = primary(&conn).unwrap();
        assert_eq!(restored(&conn, conn.setup().roots[screen].root, owner), Some(true));
        assert_eq!(read(false, || panic!("restored clipboard must not be read")), None);
    }

    #[test]
    #[ignore = "requires a genuine non-empty selection in an X11 application"]
    fn genuine_selection_passes_through() {
        assert_eq!(read(false, || Some("selected".into())).as_deref(), Some("selected"));
    }
}
