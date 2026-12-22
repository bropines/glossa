//! Windows: the desktop in physical pixels, windows resized from their
//! top-left corner, Glossa's own title bar, DWM backdrops under both
//! renderers (wgpu presents through DirectComposition for them).

use super::Shell;

pub const SHELL: Shell = Shell {
    name: "Windows",
    desktop_in_points: false,
    resize_keeps_bottom_left: false,
    own_frame: true,
    transparency_needs_alpha_root: false,
    slow_child_windows: false,
    can_warp_pointer: true,
    backdrops_with_gl: true,
    backdrops_with_gpu: true,
    command_key: "Ctrl",
    command_is_ctrl: true,
    app_menu: false,
    switcher_follows_windows: false,
    portable_beside_exe: true,
    autostart_label: "options.basics.start_with_system",
    autostart_note: "options.basics.autostart_note",
    login_items_url: None,
    backdrop_names: super::WINDOWS_BACKDROP_NAMES,
    modifier_names: super::ModifierNames { ctrl: "Ctrl", alt: "Alt", shift: "Shift", meta: "Win" },
    keyboard: super::WINDOWS_KEYBOARD,
    window_classes: true,
    program_example: "program.exe",
    tray_clicks: true,
};

pub fn open(target: &str) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", target])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
}

pub fn os_editor_paths(id: &str) -> Vec<std::path::PathBuf> {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else {
        return Vec::new();
    };
    let programs = std::path::PathBuf::from(local).join("Programs");
    let program_files = std::env::var_os("PROGRAMFILES").map(std::path::PathBuf::from);
    match id {
        "antigravity" => vec![
            programs.join("Antigravity").join("bin").join("antigravity.cmd"),
            programs.join("Antigravity").join("Antigravity.exe"),
        ],
        "cursor" => vec![
            programs.join("cursor").join("resources").join("app").join("bin").join("cursor.cmd"),
            programs.join("Cursor").join("Cursor.exe"),
        ],
        "code" => {
            let mut paths = vec![programs.join("Microsoft VS Code").join("bin").join("code.cmd")];
            if let Some(pf) = program_files {
                paths.push(pf.join("Microsoft VS Code").join("bin").join("code.cmd"));
            }
            paths
        }
        "zed" => vec![programs.join("Zed").join("Zed.exe")],
        "codium" => {
            let mut paths = vec![programs.join("VSCodium").join("bin").join("codium.cmd")];
            if let Some(pf) = program_files {
                paths.push(pf.join("VSCodium").join("bin").join("codium.cmd"));
            }
            paths
        }
        "windsurf" => vec![
            programs.join("Windsurf").join("bin").join("windsurf.cmd"),
            programs.join("Windsurf").join("Windsurf.exe"),
        ],
        _ => Vec::new(),
    }
}

pub fn os_launch_editor(command: &str, dir: &std::path::Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let lower = command.to_ascii_lowercase();
    let mut cmd = if lower.ends_with(".cmd") || lower.ends_with(".bat") {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", command]).arg(dir);
        c
    } else {
        let mut c = std::process::Command::new(command);
        c.arg(dir);
        c
    };
    cmd.creation_flags(CREATE_NO_WINDOW).spawn().map(|_| ())
}

pub fn supports_admin_login() -> bool {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let mut buffer = [0u16; 512];
    let mut bytes = std::mem::size_of_val(&buffer) as u32;
    // SAFETY: the registry receives the size in bytes of this UTF-16 buffer.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Glossa"),
            w!("LoginTaskExe"),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    result.is_ok()
        && std::env::current_exe().is_ok_and(|path| {
            let end = buffer.iter().position(|&x| x == 0).unwrap_or(buffer.len());
            path.to_string_lossy().eq_ignore_ascii_case(&String::from_utf16_lossy(&buffer[..end]))
        })
}

pub fn can_elevate() -> bool {
    // SAFETY: the shell checks the caller's effective access token.
    unsafe { !windows::Win32::UI::Shell::IsUserAnAdmin().as_bool() }
}

pub fn restart_elevated() -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{w, PCWSTR};
    use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let exe = std::env::current_exe()?;
    let path: Vec<u16> = exe.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: the path remains terminated and live until the call returns.
    // Never replay launch arguments or clipboard text across the UAC boundary.
    let result = unsafe {
        ShellExecuteW(None, w!("runas"), PCWSTR(path.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL)
    };
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}
