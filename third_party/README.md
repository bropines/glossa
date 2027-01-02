# third_party

Vendored crates with small local fixes. Each is wired in through
`[patch.crates-io]` in the workspace `Cargo.toml`; drop the patch once the fix
is released upstream.

## eframe 0.37.0 (MIT OR Apache-2.0, https://github.com/emilk/egui)

`LICENSE-MIT` and `LICENSE-APACHE` beside it are egui's, from the 0.37.0
tag (the crate on crates.io comes without them); copy the new tag's when
upgrading. Unchanged except for these fixes, marked `Glossa patch` in the
source:

- `src/lib.rs` and `src/native/mod.rs` expose monitor names in winit order
  so the Wayland OCR selector can match KDE connectors to viewport indices.

- `src/epi.rs` and `src/native/wgpu_integration.rs`: the native winit
  viewport loop accepts an application painter. Glossa uses this hook
  for Direct3D 11 and older feature levels, sharing the DX12 window,
  input, clipboard, and screenshot handling without starting wgpu.

- Both native renderers hide taskbar-less Windows viewports before dropping
  their surfaces to prevent a white flash when a dropdown closes.
- `src/epi.rs` and both native renderers expose `App::present_root`.
  On Wayland Glossa keeps the root unmapped and presents immediate windows
  for both the main view and the popup. This keeps the event loop usable
  when a window is closed to the tray. Dropping that window avoids relying
  on a compositor-specific request to restore a minimised surface.
- `src/native/epi_integration.rs`: respect an explicitly hidden root viewport
  after the first paint. Showing it before processing `Visible(false)` flashed
  the main window on Windows when a hotkey woke only the translation popup.
  A later `Visible(true)` still opens the main window.
- `src/native/{epi,glow,wgpu}_integration.rs`: create Windows popups without
  a taskbar entry hidden until their size and position have been applied.
  winit otherwise shows them at the system's default size before resizing.
- `src/native/run.rs` / `src/native/event_loop_context.rs`: on Windows, eframe
  paints invisible windows directly from `check_redraw_requests`, outside the
  event-loop context. An immediate viewport opened during such a pass (the
  popup, OCR overlay, options… opened from a hotkey or the tray while the main
  window is hidden) cannot create its window, and egui then panics with
  "egui backend is implemented incorrectly - the user callback was never
  called". The passes now run with the event loop available.
- `src/native/wgpu_integration.rs`: when wgpu presents through
  DirectComposition (DX12 with `Dx12SwapchainKind::DxgiFromVisual`, which
  Glossa asks for on Windows while a backdrop or window transparency is on),
  a transparent window is created with `WS_EX_NOREDIRECTIONBITMAP`. Without
  it the composition visual sits on top of the window's unpainted, opaque
  redirection surface, and neither the desktop nor Mica / Acrylic shows
  through. egui's `ViewportBuilder` has no setting for it.
- `src/native/glow_integration.rs` and `src/native/wgpu_integration.rs`,
  screenshots of immediate viewports: `ViewportCommand::Screenshot` sent to
  an immediate viewport (Options, the popup, every tool window) was queued
  and never answered, since only the deferred path drains a viewport's
  requested actions. The immediate path now reads the picture back after
  painting and completes the callback. `glossa --screenshot` and its smoke
  test depend on it.
- `src/native/glow_integration.rs`, hidden windows: on macOS
  `ViewportInfo::visible()` stays unknown for a window hidden with
  `ViewportCommand::Visible(false)`, so a hidden root window (Glossa's main
  window while it sits in the tray) was painted and presented every frame,
  then slept 10 ms as an invisible window, and the immediate viewports drawn
  in its pass (the popup, Options…) were held back with it. A window winit
  reports hidden or minimised is no longer painted once it has been painted
  once, since eframe shows a new window only after its first paint. On Windows
  this also skips a minimised main window, which used to be painted. A hidden
  window whose pass paints a visible immediate child does not sleep. Which
  windows run their UI pass is unchanged.
- `src/native/glow_integration.rs` and `src/native/macos.rs`, frame pacing
  (macOS): every window's swap is vsync'd and all of them share one thread
  and GL context, so a pass that painted the main window and Options waited
  for two refreshes, and frames started at an uneven 5 ms / 16 ms cadence that
  made scrolling judder. An immediate viewport painted in the same pass as a
  visible root window now swaps without waiting, the root window's swap sets
  the interval back, and root passes are paced to the refresh rate of the
  fastest screen showing a window (`NSScreen.maximumFramesPerSecond`, which
  needs the `NSScreen` feature of `objc2-app-kit`). A window shown alone keeps
  its vsync'd swap: a translucent window swapping without waiting asked AppKit
  for another frame at once and redrew forever.
- `src/native/glow_integration.rs`, occluded windows (macOS): egui counts a
  window covered by other windows as invisible, so eframe skipped its UI
  pass, and the immediate viewports drawn in it with it: a popup asked for
  while Glossa's main window sat behind other windows did not open until
  the app was activated. An occluded window's UI pass now runs; the window
  itself is not painted until it shows again.
- `src/native/glow_integration.rs`, zero-sample GL config picker: when
  `native_options.multisampling == 0`, prefer the first glutin config with
  `num_samples() == 0` instead of blindly taking the first config returned
  by the driver (falling back to the first config if none reports 0 samples).
  On Windows, WGL drivers can return a multisampled pixel format first,
  blurring 2D text (Issue #92).
- `src/native/wgpu_integration.rs`, software rasteriser mouse throttling:
  cache whether the selected wgpu adapter is `wgpu::DeviceType::Cpu` (e.g.
  Microsoft WARP) and throttle `WindowEvent::CursorMoved` and
  `DeviceEvent::MouseMotion` repaints to ~30 Hz via `EventResult::RepaintAt`
  instead of `RepaintNext`, avoiding a full-window CPU rasterise on every
  mouse poll while leaving clicks, keys, wheel, and resize immediate
  (Issue #92).
