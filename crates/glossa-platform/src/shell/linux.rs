//! Linux (X11 and Wayland) and other Unix systems: the desktop in
//! pixels, Glossa's own title bar, no system backdrops yet (KWin's blur is
//! applied to the main window only, through `backdrop`).

use super::Shell;

pub const SHELL: Shell = Shell {
    name: "Linux",
    desktop_in_points: false,
    resize_keeps_bottom_left: false,
    own_frame: true,
    transparency_needs_alpha_root: false,
    slow_child_windows: false,
    can_warp_pointer: true,
    backdrops_with_gl: false,
    backdrops_with_gpu: false,
    command_key: "Ctrl",
    command_is_ctrl: true,
    app_menu: false,
    switcher_follows_windows: false,
    portable_beside_exe: true,
    autostart_label: "options.basics.start_with_system_linux",
    autostart_note: "options.basics.autostart_note_linux",
    login_items_url: None,
    backdrop_names: super::WINDOWS_BACKDROP_NAMES,
    modifier_names: super::ModifierNames { ctrl: "Ctrl", alt: "Alt", shift: "Shift", meta: "Super" },
    keyboard: super::LINUX_KEYBOARD,
    window_classes: true,
    program_example: "firefox",
    tray_clicks: false,
};

pub fn open(target: &str) -> std::io::Result<()> {
    std::process::Command::new("xdg-open").arg(target).spawn().map(|_| ())
}

pub fn os_editor_paths(id: &str) -> Vec<std::path::PathBuf> {
    let Some(home) = std::env::var_os("HOME") else {
        return Vec::new();
    };
    let local_bin = std::path::PathBuf::from(home).join(".local").join("bin");
    let names: &[&str] = match id {
        "antigravity" => &["antigravity", "agy"],
        "cursor" => &["cursor"],
        "code" => &["code"],
        "zed" => &["zed"],
        "codium" => &["codium"],
        "windsurf" => &["windsurf"],
        _ => return Vec::new(),
    };
    names.iter().map(|n| local_bin.join(n)).collect()
}

pub fn os_launch_editor(command: &str, dir: &std::path::Path) -> std::io::Result<()> {
    std::process::Command::new(command).arg(dir).spawn().map(|_| ())
}
