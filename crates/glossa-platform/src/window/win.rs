//! Windows and monitors on Windows (Win32).

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Once;

use super::{Monitor, WindowInfo};
use glossa_core::ocr::Rect;
use windows::core::{BOOL, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MapWindowPoints, HDC, HMONITOR, MONITORINFO,
};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumThreadWindows, GetClassNameW, GetCursorPos, GetForegroundWindow, GetGUIThreadInfo, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindow, SetForegroundWindow, SetWindowLongPtrW,
    EVENT_SYSTEM_FOREGROUND, GUITHREADINFO, GWL_EXSTYLE, MONITORINFOF_PRIMARY, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WS_EX_NOACTIVATE,
};

struct TitleSearch {
    title: Vec<u16>,
    found: Option<isize>,
}

unsafe extern "system" fn visit_title(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` is the `TitleSearch` passed by
    // `own_window_by_title`, alive for the whole enumeration.
    let search = unsafe { &mut *(lparam.0 as *mut TitleSearch) };
    // SAFETY: EnumThreadWindows hands us valid top-level window handles.
    let len = unsafe { GetWindowTextLengthW(hwnd) }.max(0) as usize;
    if len != search.title.len() {
        return BOOL(1);
    }
    let mut buf = vec![0u16; len + 1];
    // SAFETY: as above.
    let got = unsafe { GetWindowTextW(hwnd, &mut buf) }.max(0) as usize;
    if got == len && buf[..got] == search.title[..] {
        search.found = Some(hwnd.0 as isize);
        return BOOL(0);
    }
    BOOL(1)
}

pub fn own_window_by_title(title: &str) -> Option<isize> {
    // Reading another thread's window title sends it a synchronous message.
    // GPU helpers can own windows without pumping messages. All our UI
    // windows belong to the calling thread, including the hidden main one.
    let mut search = TitleSearch { title: title.encode_utf16().collect(), found: None };
    // SAFETY: the callback borrows search only during this enumeration.
    let _ = unsafe {
        EnumThreadWindows(GetCurrentThreadId(), Some(visit_title), LPARAM(&mut search as *mut TitleSearch as isize))
    };
    search.found
}

pub fn drag_button_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};
    // SAFETY: both queries take only system constants. GetAsyncKeyState
    // reports the physical buttons even when their roles are swapped.
    unsafe {
        let button = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
        GetAsyncKeyState(button.0.into()) < 0
    }
}

pub fn guard_popup_drag(title: &str) {
    use windows::Win32::Foundation::{LRESULT, WPARAM};
    use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        HTBOTTOMRIGHT, HTCAPTION, HTLEFT, WM_EXITSIZEMOVE, WM_NCDESTROY, WM_NCLBUTTONDOWN,
    };
    const ID: usize = 0x47445247;

    unsafe extern "system" fn guard(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, _: usize) -> LRESULT {
        if msg == WM_NCDESTROY {
            // SAFETY: remove precisely the callback registered on this window.
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(guard), id);
            }
        }
        let hit = wp.0 as u32;
        if msg == WM_NCLBUTTONDOWN && (hit == HTCAPTION || (HTLEFT..=HTBOTTOMRIGHT).contains(&hit)) {
            // winit posts the non-client press after releasing capture. If
            // the real release won the race, entering the modal move loop
            // would leave it waiting for a button-up that already happened.
            if !drag_button_held() {
                tracing::debug!("ignored a stale popup drag");
                // SAFETY: finish winit's pending drag so future moves are
                // accepted. No pointer data accompanies WM_EXITSIZEMOVE.
                return unsafe { DefSubclassProc(hwnd, WM_EXITSIZEMOVE, WPARAM(0), LPARAM(0)) };
            }
        }
        // SAFETY: unchanged arguments on the current subclass chain.
        unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
    }
    if let Some(window) = own_window_by_title(title) {
        // SAFETY: the lookup only returns windows on this UI thread. The
        // callback has static lifetime and no borrowed state.
        if !unsafe { SetWindowSubclass(HWND(window as *mut _), Some(guard), ID, 0) }.as_bool() {
            tracing::warn!("popup drag guard unavailable");
        }
    }
}

pub fn keep_from_activating(hwnd: isize) -> bool {
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    // SAFETY: a stale handle makes both calls fail, which is harmless.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let wanted = style | WS_EX_NOACTIVATE.0 as isize;
        if style == 0 || style == wanted {
            return false;
        }
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, wanted);
        true
    }
}

/// The taskbar's windows, the overflow flyout the tray icons may sit in, and
/// the shell's own surfaces (Start, the notification centre): what the
/// foreground is while the user clicks a tray icon, never a window to give
/// the focus back to.
const SHELL_CLASSES: [&str; 5] = [
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "Windows.UI.Core.CoreWindow",
];

/// The last foreground window that was neither the shell nor this program,
/// kept by the hook [`track_foreground`] installs. 0: none yet.
static LAST_FOREGROUND: AtomicIsize = AtomicIsize::new(0);
static TRACKING: Once = Once::new();

/// A window the focus may be given back to: not the shell, not ours.
fn is_user_window(hwnd: HWND) -> bool {
    if hwnd.is_invalid() {
        return false;
    }
    // SAFETY: the handle comes straight from the OS and may go stale, which
    // the calls tolerate by failing; the class buffer is a sized local.
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == GetCurrentProcessId() {
            return false;
        }
        let mut class = [0u16; 256];
        let n = GetClassNameW(hwnd, &mut class).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        !SHELL_CLASSES.contains(&class.as_str())
    }
}

unsafe extern "system" fn on_foreground(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    if is_user_window(hwnd) {
        LAST_FOREGROUND.store(hwnd.0 as isize, Ordering::Relaxed);
    }
}

pub fn track_foreground() {
    TRACKING.call_once(|| {
        // The window in front now counts as the first one.
        // SAFETY: no preconditions.
        let now = unsafe { GetForegroundWindow() };
        if is_user_window(now) {
            LAST_FOREGROUND.store(now.0 as isize, Ordering::Relaxed);
        }
        // SAFETY: an out-of-context hook calls back on this thread's message
        // loop, which the tray keeps running for as long as the process
        // lives; the hook is never removed.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(on_foreground),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        if hook.is_invalid() {
            tracing::debug!("no foreground hook; tray clicks read the selection from what is in front");
        }
    });
}

pub fn focus_mark() -> Option<isize> {
    // SAFETY: no preconditions.
    let now = unsafe { GetForegroundWindow() };
    if is_user_window(now) {
        return Some(now.0 as isize);
    }
    // The shell is in front (the taskbar after the click, or the overflow
    // flyout): the window the user was in before it, while it still exists.
    let last = LAST_FOREGROUND.load(Ordering::Relaxed);
    // SAFETY: a stale handle makes IsWindow fail, which is the check.
    (last != 0 && unsafe { IsWindow(Some(HWND(last as *mut core::ffi::c_void))) }.as_bool()).then_some(last)
}

pub fn refocus(hwnd: isize) -> bool {
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    // SAFETY: a stale handle makes both calls fail, which is harmless. The
    // shell lets the owner of a clicked tray icon set the foreground window,
    // which is what makes this allowed right after the click.
    unsafe { IsWindow(Some(hwnd)).as_bool() && SetForegroundWindow(hwnd).as_bool() }
}

pub fn double_click_time() -> std::time::Duration {
    // SAFETY: no preconditions.
    let ms = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() };
    std::time::Duration::from_millis(u64::from(ms.clamp(100, 5000)))
}

pub fn foreground_window() -> Option<WindowInfo> {
    // SAFETY: every buffer passed is a live, correctly sized local; the
    // HWND comes straight from the OS and may go stale, which the calls
    // tolerate by failing.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let mut class = [0u16; 256];
        let n = GetClassNameW(hwnd, &mut class).max(0) as usize;
        let class_name = String::from_utf16_lossy(&class[..n]);
        let len = GetWindowTextLengthW(hwnd).max(0) as usize;
        let mut title = vec![0u16; len + 1];
        let n = GetWindowTextW(hwnd, &mut title).max(0) as usize;
        let title = String::from_utf16_lossy(&title[..n.min(len)]);
        Some(WindowInfo {
            process_name: process_name(pid).unwrap_or_default(),
            class_name,
            focus_class: focus_class(hwnd).unwrap_or_default(),
            title,
            pid,
        })
    }
}

/// The class of the focused control in a window's thread: what the
/// exceptions' control rules (list views, hotkey fields…) match on.
fn focus_class(hwnd: windows::Win32::Foundation::HWND) -> Option<String> {
    // SAFETY: GUITHREADINFO is initialised with its size as the API
    // requires; the class buffer is a correctly sized local.
    unsafe {
        let thread = GetWindowThreadProcessId(hwnd, None);
        let mut info = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        GetGUIThreadInfo(thread, &mut info).ok()?;
        if info.hwndFocus.is_invalid() {
            return None;
        }
        let mut class = [0u16; 256];
        let n = GetClassNameW(info.hwndFocus, &mut class).max(0) as usize;
        (n > 0).then(|| String::from_utf16_lossy(&class[..n]))
    }
}

/// The executable's file name for a process id.
fn process_name(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    // SAFETY: the handle is closed on every path after it was opened, and
    // the buffer length passed matches the buffer.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size);
        let _ = CloseHandle(handle);
        ok.ok()?;
        let path = String::from_utf16_lossy(&buf[..size as usize]);
        path.rsplit(['\\', '/']).next().map(str::to_owned)
    }
}

pub fn cursor_position() -> Option<(i32, i32)> {
    let mut p = POINT::default();
    // SAFETY: `p` is a valid out-pointer for the duration of the call.
    unsafe { GetCursorPos(&mut p) }.ok()?;
    Some((p.x, p.y))
}

pub fn caret_rect() -> Option<Rect> {
    // SAFETY: GUITHREADINFO is initialised with its size as the API
    // requires; MapWindowPoints gets a two-element array it may write to.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return None;
        }
        let thread = GetWindowThreadProcessId(hwnd, None);
        let mut info = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        GetGUIThreadInfo(thread, &mut info).ok()?;
        if info.hwndCaret.is_invalid() {
            return None;
        }
        let rc = info.rcCaret;
        if rc.right <= rc.left && rc.bottom <= rc.top {
            return None;
        }
        let mut pts = [POINT { x: rc.left, y: rc.top }, POINT { x: rc.right, y: rc.bottom }];
        MapWindowPoints(Some(info.hwndCaret), None, &mut pts);
        Some(Rect::from_corners(pts[0].x as f32, pts[0].y as f32, pts[1].x as f32, pts[1].y as f32))
    }
}

pub fn monitors() -> Vec<Monitor> {
    let mut out: Vec<Monitor> = Vec::new();
    // SAFETY: the callback only runs during EnumDisplayMonitors, while
    // `out` is alive and exclusively borrowed through the LPARAM.
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(enum_proc), LPARAM(&mut out as *mut _ as isize));
    }
    out
}

unsafe extern "system" fn enum_proc(hmon: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
    // SAFETY: `data` is the `&mut Vec<Monitor>` passed by `monitors`.
    let out = unsafe { &mut *(data.0 as *mut Vec<Monitor>) };
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: `mi` is initialised with its size; the handle is the one
    // the enumeration handed us.
    if !unsafe { GetMonitorInfoW(hmon, &mut mi) }.as_bool() {
        return BOOL(1);
    }
    let (mut dx, mut dy) = (96u32, 96u32);
    // SAFETY: valid out-pointers for the duration of the call.
    let scale = match unsafe { GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) } {
        Ok(()) => dx as f32 / 96.0,
        Err(_) => 1.0,
    };
    let r = mi.rcMonitor;
    let w = mi.rcWork;
    out.push(Monitor {
        x: r.left,
        y: r.top,
        width: (r.right - r.left).max(0) as u32,
        height: (r.bottom - r.top).max(0) as u32,
        scale,
        work_area: Rect::new(w.left as f32, w.top as f32, (w.right - w.left) as f32, (w.bottom - w.top) as f32),
        is_primary: mi.dwFlags & MONITORINFOF_PRIMARY != 0,
    });
    BOOL(1)
}

pub fn show_without_activating(hwnd: isize) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{IsWindow, ShowWindow, SW_SHOWNOACTIVATE};
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    // SAFETY: a stale handle makes both calls fail, which is harmless.
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return false;
        }
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    true
}

/// Inspect the real HWND after winit had a chance to show it. Only correct
/// a hidden window or an inaccessible header. Never take keyboard focus.
pub fn check_popup(title: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, IsWindowVisible, SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    };
    let Some(handle) = own_window_by_title(title) else {
        tracing::debug!("popup has no native window on the UI thread");
        return;
    };
    let hwnd = HWND(handle as *mut core::ffi::c_void);
    let mut rect = RECT::default();
    // SAFETY: hwnd belongs to this UI thread, and rect is a valid out parameter.
    let visible = unsafe {
        if GetWindowRect(hwnd, &mut rect).is_err() {
            return;
        }
        IsWindowVisible(hwnd).as_bool()
    };
    tracing::debug!(
        visible,
        left = rect.left,
        top = rect.top,
        right = rect.right,
        bottom = rect.bottom,
        "popup native geometry"
    );
    let screens = monitors();
    let reachable = screens.iter().any(|m| {
        let r = if m.work_area.is_empty() { m.bounds() } else { m.work_area };
        let overlap = (rect.right as f32).min(r.x + r.width) - (rect.left as f32).max(r.x);
        overlap >= 48.0 && rect.top as f32 >= r.y - 8.0 && rect.top as f32 + 24.0 <= r.y + r.height
    });
    if !reachable && !screens.is_empty() {
        let (cx, cy) = cursor_position().unwrap_or_default();
        let anchor = Rect::new(cx as f32, cy as f32, 0., 0.);
        let size = ((rect.right - rect.left) as f32, (rect.bottom - rect.top) as f32);
        let (x, y) = super::place_popup(anchor, size, &screens);
        // SAFETY: repositions our own window on this thread without activation.
        let moved = unsafe {
            SetWindowPos(
                hwnd,
                None,
                x.round() as i32,
                y.round() as i32,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE,
            )
        };
        tracing::debug!(?moved, x, y, "repositioning inaccessible popup");
    }
    if !visible {
        show_without_activating(handle);
    }
}
