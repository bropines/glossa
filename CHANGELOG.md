# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and releases follow
[Semantic Versioning](https://semver.org/). The section for a version becomes
the notes of its GitHub release.

## [Unreleased]

## [0.2.4] - 2027-01-02

### Fixed

- On KDE Wayland, the OCR selector matches each monitor to its part of
  the portal screenshot, even with different scales and a right-hand
  primary monitor. The preview reduces blur on the 100% monitor when
  the portal enlarges it to 125%. Recognition uses the original crop.
- Generated WinGet manifests now link to the privacy policy.

### Changed

- Updated dependencies, including zbus 6.12.0.

## [0.2.3] - 2026-12-27

### Added

- On a new Windows profile, Glossa compares DirectX 11, DirectX 12 and
  OpenGL in hidden windows during onboarding. Review startup time and
  private memory in the guide. Retest manually in Options → Appearance.
  Existing profiles keep their choice.

- On Windows, Options → Appearance now offers DirectX 11 with automatic
  feature level selection and DX10 and DX9 compatibility modes for older
  graphics cards. The existing GPU option is labelled DirectX 12.

- **Screen translation and games.** The welcome guide lets you assign keys for translating a region, the whole screen or changing subtitles. You can select text on a translated picture and change the target language.
- **Diagnostics.** In Options → Advanced, start a local recording, reproduce the issue and stop. A separate support file records event types, timings and display geometry without the text you selected or translated. No automatic uploads.
- **Display changes.** Popups recover from disconnected monitors, respect work areas and fit oversized saved dimensions. Windows checks the actual popup after the first frame without taking focus.
- **Appearance.** Refreshed the built-in Glossa themes, settings cards and contrast. Fixed transparent panels on Wayland and black backgrounds behind floating controls.
- **Idle memory.** The tray and desktop share a single event queue. Windows lowers background priorities while waiting in the tray and releases cached resources under memory pressure.
- Mouse mode now supports falling back to the configured copy shortcut (`[mouse_mode] fallback_to_copy`, off by default, toggleable in Options → Advanced → Mouse mode) when UI Automation reports no selection, helping Electron and browser apps such as Discord and Firefox while still skipping terminals and excluded windows.

### Changed

- The font picker keeps its larger size while loading and filtering.
  Choose System (sans-serif) to follow the platform font.
- All seven built-in themes now use bundled Inter Regular at a 14 px
  interface size at standard scale. An explicit font choice still wins,
  and switching back to the default restores the font immediately.
- On Windows, Glossa normally runs its windows in a separate process.
  Hiding them for the configured idle period releases that process and
  its graphics driver. The tray, hotkeys and control API stay available,
  even if a window crashes.

### Fixed

- Windows popups ignore delayed move and resize requests after the primary
  mouse button has been released.

- On Windows, a second launch could leave a duplicate tray process when
  the first copy received the request but disconnected before its reply
  was read. The launcher now waits for acknowledgement and never starts
  a second desktop while another copy holds the lock.

- A popup passed on the command line is no longer translated again on every graphics wake.
- On native Wayland, opening the main window after starting hidden (`startup_action = "minimize_to_tray"`) now requests a UI pass (`RequestPaintWhileHidden`) while no child viewport is shown, so `ShowMain` and second launches open the `glossa-main` window instead of staying stuck in `update_logic_only`.
- Stopped the welcome guide from sending `ViewportCommand::Minimized(false)` on native Wayland, silencing winit's `Unminimizing is ignored on Wayland.` warning on first run.
- Prevented `--screenshot inplace` from closing on focus loss before the screenshot is captured.

## [0.2.2] - 2026-12-22

### Added

- Options → Updates now includes an in-app **Install** action on Windows and Linux (downloads via the engine HTTP client with proxy support, launches the Windows setup installer, or atomically replaces a running Linux AppImage) and a direct **Download .dmg** button on macOS.

### Fixed

- Upgraded `rquickjs` from `0.14.0` to `0.15.0` to address `RUSTSEC-2026-0709`.
- Fixed a broken intra-doc link in `fonts.rs` and unwrapped soft line breaks in recent release notes for GitHub Releases.

## [0.2.1] - 2026-12-22

### Added

- Basics → Notifications can silence notices for empty selections, clipboard
  or screen captures and matching languages.
- Module creation now supports JavaScript and Python templates, standalone
  project scaffolding (`README.md`, `AGENTS.md`, `jsconfig.json`,
  `glossa.d.ts`, `pyproject.toml`, `.vscode/tasks.json`), `glossa-cli module
  new`, opening modules directly in installed code editors (`[modules]
  editor`), and automatic reload when edited externally.

### Changed

- Unified background, backdrop blur, border and corner-radius styling across
  all popups, detached dropdowns, menus, notices, the OCR toolbar, the
  in-place bar, the floating mouse icon and the shortcut picker.
- Reduced peak memory and per-frame UI work: language list fonts load lazily
  only for visible rows, `lang_combo` is virtualised and cached, Options
  caches draft themes and appearance styles, in-place translation drops its
  CPU copy of the screenshot once uploaded to the GPU, and redundant fills,
  clones and idle polls were removed.

### Fixed

- Screen translation follows smart direction when the detected language
  matches the target and reports translation failures accurately. Floating notices
  use the popup backdrop and an opaque background when blur is unavailable.
- The Windows one-command installer now accepts installed preview versions
  such as `0.1.4-preview.1` when upgrading to a stable release.
- On Windows 10, rounded window corners no longer clip or render unevenly.
- Font rendering is sharper at 100% display scaling.
- On Windows, the GPU renderer now defaults to Direct3D 12 and prefers the
  integrated GPU to reduce memory usage on dual-GPU laptops.
- Reduced CPU overhead for software rendering (WARP) by disabling dithering
  and low-latency frame queuing.
- Wikipedia and Wiktionary now identify Glossa in the HTTP User-Agent
  so Wikimedia can recognise the client when applying request limits.

## [0.2.0] - 2026-12-22

### Changed

- The example `free-dictionary` JavaScript module now uses
  `freedictionaryapi.com` (Wiktionary-backed JSON API, no key) instead of
  `api.dictionaryapi.dev`, which blocked cloud/CI runners with HTTP 403.
- Dependabot now checks monthly instead of weekly and ignores major version
  bumps to reduce pull-request noise.

### Removed

- Removed the bundled `modernmt` module; ModernMT became Lara Translate,
  which is already supported by the bundled `lara` module. Legacy QTranslate
  service id 41 now maps to `lara`.

## [0.1.5] - 2026-12-21

### Added

- Search settings by topic, shortcut action or service. Preview appearance
  changes and set reading colours, popup height and history limits.
- Compose shortcuts on the built-in keyboard, including the Windows key.
- Select and copy text directly on translated regions or the whole screen.
  Change target language without capturing or recognising the screen again.
- On Windows, request a one-off restart as administrator or approve a
  per-user sign-in task during all-users setup and enable it in Basics.
- Open **Aa** from a popup or an in-place translation to select, edit and
  copy the result, compare the original and change text size and colours.
  In-place translation can also outline the translated areas.

### Fixed

- Preview text, icon and keyboard zoom, popup size limits, action buttons,
  shading and borders before applying appearance changes.
- Keep the language list visible above full-screen translations on GNOME.
  Fit the list beside short captures and return focus to the translation
  after choosing a language.
- On Windows, hide dropdown windows before releasing their drawing surfaces
  to avoid a white flash on dismissal.
- Buttons, closed dropdowns and group headings now follow window transparency.

## [0.1.4] - 2026-12-21

### Added

- A standalone GPUI popup experiment for Windows and Linux is available
  under `experiments/gpui`. Desktop releases continue to use egui.
- Install the latest stable release with one command on Windows or Linux.
  Both installers check the download against the release checksums. The
  Linux installer adds menu and command-line entries without root access.

### Changed

- The Windows installer follows the system light or dark theme with Inno
  Setup 6.7 or later. It shows the Glossa icon and explains what an upgrade
  keeps in both English and Russian.

### Fixed

- When opening Glossa from a shortcut on X11, include the X server time
  so KWin can raise the main window.
- When Wayland cannot read PRIMARY, wait for the shortcut release before
  asking the portal to copy, so held modifiers interfere less often.
- On KDE X11, ignore stale clipboard text that Klipper puts back into
  PRIMARY when a selection is cleared. Explicit clipboard actions and
  `advanced.clipboard_as_selection` remain available.
- Show popup no longer translates old clipboard text for an empty selection
  unless `advanced.clipboard_as_selection` is enabled. This also applies
  when a Wayland copy produces no new text.
- On Wayland, Glossa checks the desktop's saved
  shortcuts on startup to avoid reopening Plasma settings and confirms
  bindings on GNOME 48. Screen selection covers the GNOME panel.
  Where Wayland cannot list monitors, whole-screen translation uses the
  desktop image returned by the portal, which can include multiple displays.
  OCR skips its progress window on native Wayland to avoid a crash when
  Plasma switches windows.
- Linux portable archives preserve the executable bit on `install.sh`.
- On native Wayland, closing to the tray and starting hidden allow both
  the main window and translation popup to open again. The Russian popup
  title now uses words for the language direction. Popups resize after a late
  compositor response instead of staying clipped at their initial size
  ([#68](https://github.com/bropines/glossa/issues/68)).
- Windows: the translation popup opens at its own size without flashing a
  large window or briefly showing the main window when waking from the tray.
- Windows: opening the main window after a popup with the GPU renderer
  could hang while looking up the window for Snap Layouts.

### Security

- Updated serde_json to 1.0.157 in the workspace and the two module
  programs to address RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659.

## [0.1.3] - 2026-11-29

### Fixed

- Control API: a server listening beyond loopback (`bind = "0.0.0.0:…"`)
  answers by name too — a LAN or mDNS name (`box.local`) or a tailnet's
  MagicDNS name (`box.tailnet.ts.net`); it took only an IP address.
- Control API: a browser request that carries the right token is answered,
  so your own page or extension can call Glossa. Without the token,
  browser requests are still refused, and a loopback-only server still
  checks the `Host` against DNS rebinding.

## [0.1.2] - 2026-11-28

### Added

- Linux: the AppImage carries its update information, and each release
  publishes a `.AppImage.zsync` beside it, so AppImageUpdate and the
  AppImage managers built on it can update Glossa, downloading only what
  changed. (Suggested by the AppImage catalogue's test.)

### Fixed

- Linux: without an AppIndicator library, Glossa now notes in its log that
  there is no tray icon and why, instead of logging a crash of its tray
  thread. It went on working without the icon either way.

## [0.1.1] - 2026-11-27

### Added

- Windows, macOS: the popup can close when you click elsewhere instead of
  after a delay: *Options → Appearance → Popup → Close on a click
  elsewhere instead* (`appearance.popup.close_on_outside_click`). Mouse
  mode's button goes the same way, and a pinned popup stays. Mouse mode
  need not be on. The click itself still reaches the window it was meant
  for. Idea and first version by
  [@Sergey-git1](https://github.com/Sergey-git1).

### Fixed

- Linux: the AppImage starts on systems without `libxkbcommon-x11` (a plain
  Ubuntu 22.04, for one). Glossa left at once there, with nothing on the
  screen; the image now carries the library and uses it where the system
  has none.
- When no window can be opened (a missing system library, no usable
  graphics), Glossa says so in a message and on the terminal instead of
  leaving silently with the reason only in its log.
- Windows: a control API request refused because too many are being
  answered at once now receives the whole `503`, with its `Retry-After`.
  The connection was closed with the request unread, which made Windows
  reset it, and the client could lose most of the answer.

## [0.1.0] - 2026-11-17

### Security

- **The control API token is no longer accepted in the address.**
  `?token=…` is now a 401; send `Authorization: Bearer …` instead
  (`curl -H "Authorization: Bearer TOKEN" …`). An address ends up in shell
  history, the process list and logs. Key bindings made with `?token=`
  need the header added; the commands shown in *Options* and in
  docs/control-api.md are updated. `glossa-cli serve` no longer prints
  the token.
- A proxy you entered that cannot be used no longer makes Glossa connect
  directly. Nothing is sent past this computer until the proxy is
  corrected, and each request says why. (An unusable *system* proxy is
  still skipped, as before.)
- A module that declares `offline` and also asks to contact any host
  (`permissions.network = ["*"]`) is no longer counted as offline: it is
  refused under "offline only" and is not a local OCR engine for the
  no-fallback rule. Named hosts (a model download site, `127.0.0.1`) keep
  the claim.
- Module approvals are tied to the module's files and a fresh install
  approves nothing. Before, the first start with no settings file (or one
  from before approvals, or after deleting `config.toml`) approved every
  module found in your modules folder without asking, and an approved
  module kept running after its script or program was replaced, as long as
  `module.toml` asked for nothing new. Now only what is inside the build
  runs unasked; anything else in your folders waits until you approve it
  once, the approval records a SHA-256 over the module's files
  (`[modules.granted.<id>] content`), and any change to them asks again
  ("its files changed since you approved it"). Upgrading keeps what you
  had: modules an earlier version had running are approved as they are
  now, and existing approvals are bound to the current files on the next
  start. **A module that writes into its own folder will ask again at
  every start**; module authors, see docs/modules/README.md, *Permissions
  and trust*. `GET /v1/trust` and `glossa-cli module pending` say when
  files are the reason (`changed`).
- `glossa-cli` and a second launch of `glossa` send the control API token
  only to the Glossa that owns their data folder. They used to send it to
  whatever answered `/health` with "glossa" on the port named in
  `config.toml`: another user's Glossa on a shared machine, a Glossa
  running with another data folder (where `preset apply` then failed with
  "missing or wrong token" instead of changing its own settings), or any
  program that took port 60828. A running control API now describes
  itself in `control-api.json` in its data folder (readable by the user
  alone), and a client checks a proof only that process can give before
  it sends anything
  ([control-api.md](docs/control-api.md#how-glossa-cli-finds-glossa)).
  `glossa-cli action` and `module panel --open` send the token in a
  header and the text in the body, no longer in the URL.
- pot-app's routes (`/selection_translate`, `POST /translate`…) need the
  token like every other route. They were open to every program on the
  machine, another user's included, which could put text of its choosing
  into the popup and so send it to your translation services. **If you
  call them from key bindings made for pot-app, which cannot send a
  header, set `[server] pot_routes_without_token = true`** to open them to
  this machine again; your own scripts can send
  `Authorization: Bearer …` instead. The old key, `pot_compat_without_token`,
  is ignored (Glossa says so in its log) and dropped on the next save: it
  was on by default and written into every `config.toml`, so it could not
  tell a choice from the default. `POST /translate` takes at
  most 64 KiB.
- With the control API bound beyond loopback (`bind = "0.0.0.0:…"`), where
  the token crosses the network unencrypted, the routes that change the
  program itself (`/v1/trust`, `/v1/python`, `/v1/modules`, `/v1/presets`,
  `/v1/assets`) are answered to this machine only, token or not: a token
  picked up on the network can no longer approve a module, start a Python
  install or apply a preset. A local connection written as an IPv4-mapped
  IPv6 address is recognised as local. Glossa warns in its log when it
  listens that way, and the documentation shows the SSH tunnel to use
  instead.
- The control API can no longer be made to end the program or exhaust it.
  A request announcing an absurd `Content-Length` (to any route, `/health`
  included, without the token) made the previous listener allocate a
  buffer of that size when it discarded the request, which ends the
  program where the system refuses the allocation. The listener is now Glossa's own: at most 32 connections
  at once (one more gets `503` with `Retry-After`), bodies of 1 MiB
  (32 MiB for a picture to `/v1/ocr`) refused by their announced length
  before anything is read, 16 KiB of headers, timeouts for clients that
  send slowly, and an accept loop that logs a failure and carries on
  instead of ending silently. `tiny_http` and its three dependencies are
  gone.

- On a Wayland desktop with neither the PRIMARY selection nor the
  RemoteDesktop portal, the selection hotkeys no longer take the clipboard
  in place of the selection without being asked: the clipboard may hold
  anything, and what is captured goes to a translation service. They now
  say that the selection cannot be read and to use "Translate clipboard";
  `[advanced] clipboard_as_selection = true` brings the old behaviour
  back. Not tried on real Linux hardware yet.

### Added

- A module can be removed: *Remove* in the module list on *Options →
  Modules* (it asks once more), `glossa-cli module remove ID`, or
  `POST /v1/modules/ID/remove`. The module's folder, its approval, its
  downloaded files and its Python environment go; its settings stay.
  Only modules in your own folder can be removed.
- *Options → Modules → Install module…* takes a `.zip` of a module too,
  asks plainly for a file or a folder (it used to open a second dialog
  when the first was cancelled), copies on a worker thread, and replaces
  an older copy whole instead of writing over it file by file. A copy
  that fails half-way leaves the modules folder as it was.
- Options has controls for two settings that could only be set in
  `config.toml`: *Basics → Detect the language with* (`[general] detect`:
  the built-in detector, a service, or the first and then the second) and
  *Internet → Work offline* (`[network] offline_only`), each with a line
  saying what it does.
- A proxy that cannot be used is reported under the proxy's fields on
  Options → Internet, with the entry marked, and the dialog stays open on
  that page; the line at the bottom says nothing was saved.

- Checking for updates. Options → Updates shows the version, when the last
  check was and what it found, and has "Check now" and a switch for a check
  once a day (off by default); `glossa-cli update` does the same check. A
  newer version is named with a button that opens its release page; nothing
  is downloaded or installed. The check is one request to GitHub's list of
  the project's releases, through your proxy
  ([configuration](docs/configuration.md#updates)).
- With no translation service switched on, the main window and the popup
  say so and offer a button to Options → Services, instead of an empty
  strip.
- The history window says "No translations yet" or "Nothing matches" when
  its list is empty, labels its count, and offers "Undo" for a few seconds
  after an entry is deleted. The dictionary window does the same after
  "Clear history", and says "Type a word and press Enter" before the first
  lookup.
- Themes: `success` (text saying something is in order) and `ai` (the plate
  behind AI endpoints in the service strips), both optional.
- Third-party notices in every download. Each archive, the Windows
  installer, `Glossa.app` and the Linux packages carry
  `THIRD-PARTY-NOTICES.txt`: every library and bundled component in that
  system's programs, with its version, its licence and the licence texts
  its authors ship. *About → Third-party notices* has a link that opens the
  file. It is written from the build's dependency list by
  `scripts/third-party-notices.py`, which also checks every licence against
  an allow-list in CI and before a release is built.
- A release also has a CycloneDX SBOM per platform
  (`glossa-<version>-<target>.cdx.json`) and, in a public repository, a
  build provenance attestation for each file
  (`gh attestation verify <file> --repo bropines/glossa`).
- `glossa-cli.exe` has the icon and version details `glossa.exe` has, and
  the Linux packages install AppStream metadata for software centres.
- `glossa --help` lists the desktop program's flags and `glossa --version`
  prints its version; both answer on the terminal and exit.
- `glossa-cli doctor` says whether the Glossa answering on the control
  API's port is the one running with this data folder, the only one
  `glossa-cli` talks to, or why it could not be verified
  (`control_api.instance` with `--json`).
- Language detection built into Glossa: the language of the text is worked
  out on this computer, and an enabled service is asked only about text the
  built-in detector is unsure of. `[general] detect` (`offline`, `service`,
  `offline_then_service`) and `glossa-cli --detect` choose who detects.
- `[network] offline_only` and `glossa-cli --offline`: nothing leaves this
  computer; only services running here are used.

### Security

- A preset can no longer run a program. Commands and paths in a preset's
  options (the external OCR command above all) are left out when a preset
  is imported, saved or applied; an imported preset cannot select the
  external OCR command unless you set that command up yourself, cannot set
  extra request headers, and cannot make language detection less private.
  Importing lists what was left out.
- The *Private* preset no longer sends the text to Google, Bing,
  LibreTranslate or Yandex to find out its language: it detects on this
  computer only, and no preset asks a service that is not enabled.
- An OCR engine that works on this computer no longer falls back to Google
  Lens when it fails: the picture stays here and the engine's own error is
  shown.

- A double click on the popup's header (the language line or a free spot
  beside the buttons) opens the main window with the popup's text.
- Options → Appearance → Popup → "Open the main window with the popup":
  every popup also shows the main window with the same text, without
  taking the focus from the program you are in.
- The PaddleOCR module's program is released (`paddle-ocr-v0.1.0`), so
  it now installs and downloads its files like any other module.
- Local LLM, an offline translation module (`modules/process/local-llm`):
  a small language model on llama.cpp, with no account and nothing sent
  anywhere. Tencent's Hy-MT2 1.8B translation model (33 languages, 1.1 GB)
  by default, Qwen3 1.7B as the alternative, or your own GGUF file; GPU
  (Metal on Apple silicon), threads and context length on its settings
  page, which also points Ollama users at the AI-endpoint route they
  already have. A small Rust program starts llama-server on the first
  translation and stops it when the module goes idle, so the 1.5 GB a
  loaded model takes is given back. On a Mac a sentence takes 0.2–0.6 s,
  and a start with the model cached 0.3–0.5 s. The program, the official
  llama.cpp build and the model are downloaded as module files; the
  program is built by a separate workflow (`local-llm-v*` tags) and is
  released (`local-llm-v0.1.0`).
- Module approvals. A module you install by hand (a folder, a zip, a
  `.potext`) no longer runs until you approve what it asks for: the hosts it
  reaches, whether it runs a program with your rights or a native library
  inside Glossa, the files it downloads with their sizes and hosts, the
  Python packages it installs, and its actions. *Options → Modules* lists
  waiting modules with Approve and Decline, and marks them "needs
  approval"; calling one says it waits. An update that asks for more waits
  again and says what is new; one that asks for less keeps running.
  Modules shipped with Glossa, a classic installation's services and
  modules you write in the module editor need no approval. Also
  `glossa-cli module pending|approve|revoke|decline` and `/v1/trust` in the
  control API. Approvals are kept as `[modules.granted.<id>]` in
  `config.toml`. When you upgrade, every module already installed is
  approved for what it declares then, so nothing stops working
  (docs/modules/README.md, *Permissions and trust*).
- Module panels: windows of a module's own, described in `module.toml`
  (`[[ui.panels]]`) and drawn by Glossa with its own widgets and colours:
  text fields, selects, language pickers, file fields, buttons, rows,
  groups and tabs, lists whose rows run an action, results drawn like the
  popup's translation or the dictionary's article (or as text, Markdown, a
  table, JSON), images and progress bars. Buttons run the module's actions;
  actions may also call the module's own translation, dictionary, detection
  or speech with no code (`call`), or Glossa's copy, open and speak
  (`builtin`); a handler can stream partial results while it works
  (`host.ui.update` in JavaScript, `host.ui_update` in Python,
  `host.uiUpdate` in Java, the `ui_update` host call for any program).
  Panels open from a *Modules* submenu of the tray, the main window's menu,
  a hotkey (`[hotkeys.panels]`), the control API (`GET /v1/panels`, `POST
  /v1/panel`, the `open_panel` action) and `glossa-cli module panel`, which
  also runs a panel's actions. A panel keeps the state keys it names
  between openings and costs nothing until opened; like the other windows,
  an open panel keeps the graphics loaded. The module editor's preview draws a
  module's panels live, and fixtures test panel actions (`panel = "…"`).
  The new Pocket Glossary example shows it all (docs/modules/panels.md).
- Richer settings pages for modules and built-in services, with no module
  code: options may show or grey out on a condition (`visible_if`,
  `enabled_if`), check their values as you type with a message under the
  field (`pattern`, `min_length`/`max_length`, `min`/`max`, the type
  itself), use a slider, and be of three new types (`multiselect`, `lang`
  with Glossa's language picker, `file` with a file dialog). An optional
  `[ui.settings]` table lays the page out in groups, rows and tabs, and
  `locales/<lang>.toml` translates a module's text into the interface
  language. `min_glossa` keeps a module out of older builds. The services
  list marks a module whose settings fail their checks, and `glossa-cli
  module check` reports mistakes in all of the above. The Google Cloud
  Vision example module shows every part (docs/modules/README.md,
  *Settings pages*).
- Module actions: buttons on a module's settings page that run its code,
  such as "Load models" or "Test the key". A module declares them in
  `[[actions]]`; a button waits, greyed out and naming the field, until the
  settings it `needs` are filled in, runs on a worker with the values on
  screen, shows a spinner while it runs, and shows its answer beside it or
  under the fields it names. A select's choices can come from an action
  (`choices_from`). Modules translate their messages with `host.t` and
  `[strings]` in their locale files. Every runtime supports them: a
  handler function in JavaScript, `@mod.action` in Python, `@Action` in
  Java, `Module::action` in Rust, and the protocol's new optional `action`
  method for any other program. They also work in the module editor's
  preview, from `glossa-cli module action`, and in test fixtures
  (`op = "action"`). The Google Cloud Vision example gains "Test the key"
  and "All languages" (docs/modules/README.md, *Actions*).
- Presets: named sets of services to switch between in one click. A preset
  holds which services are on and in what order, the active one, the
  dictionaries, the voice, the OCR engine, module settings and, if you
  like, the language pair, and never an API key or token (it uses the ones
  already set). Manage them in *Options → Services → Presets* (save the
  current setup, apply, rename, duplicate, delete, export to a `.toml` file
  and import, with a list of services an imported preset needs that are
  not installed), pick one from the main window menu, or bind the new
  `next_preset` action to a hotkey or a tray click; the tray menu has
  *Next preset*. Three built-in presets (*Everyday*, *Private*, *Word
  study*) use only services that need no key. Also `glossa-cli preset`
  and the control API's `/v1/presets`. An imported preset keeps only the
  settings installed modules declare and never sets an address (URL,
  endpoint, host), so a shared file cannot send your stored keys to
  another server.
- A module editor inside Glossa (*Options → Modules → Module editor*). Start
  a module from a template (translator, dictionary, text recognition), or
  edit your own, or copy a bundled or installed one to your modules folder
  and edit the copy. The window has the module's files, editor tabs with
  colours for JavaScript, TOML, JSON and Python, line numbers, find (Ctrl+F),
  go to line (Ctrl+G) and comment toggling (Ctrl+/), a preview of the
  module's settings page, and a drawer with Problems, the module's own log
  and test results. Ctrl+S saves (atomically), checks the manifest and the
  script with line and column, and reloads only that module; F5 runs its
  tests. See [docs/modules/editor.md](docs/modules/editor.md).
- The control API can check, reload and test one module:
  `POST /v1/modules/<id>/check`, `…/reload`, `…/test`.
- Module errors may carry an optional `location` (`file`, `line`, `column`).
  JavaScript modules fill it; the module editor and `glossa-cli module test`
  show the place (`main.js:23:14`), while popups show only the message.
  The protocol is unchanged for running modules, but a Rust native module
  that builds `ModuleError` with a struct literal naming every field must
  now end it with `..Default::default()` or use `ModuleError::new`
  ([native-modules.md](docs/modules/native-modules.md#building-errors)).
- PaddleOCR, an offline text recognition module
  (`modules/process/paddle-ocr`): PP-OCRv5 models on ONNX Runtime, for
  Chinese, Japanese, Korean, Russian and other Cyrillic, and Latin-script
  text, returning line outlines for in-place translation. A small Rust
  program that Glossa starts on the first OCR call and stops when idle;
  the program, ONNX Runtime and the models are downloaded as module files
  (30–45 MB for a typical set), one recogniser per script on request. On a
  Mac it read a six-line English, Russian and Japanese picture exactly in
  0.3 s per recogniser. Its program is built for Windows, Linux and macOS
  on Apple silicon by a separate workflow (`paddle-ocr-v*` tags).
- The interface language switches at once, without a restart: every
  window, the tray menu and the macOS menu bar follow the setting as soon
  as it is applied.
- Your own interface languages: drop a pack (`<code>.json`, the same shape
  as the built-in Russian one) into the `locales` folder of the data folder
  (*Options → Basics → Language folder*). A new language joins the list; a
  file for a built-in one fixes or adds strings key by key, and missing
  strings fall back to English. Files are checked when loaded: unknown keys
  are warnings, strings with mismatched `%s` placeholders are skipped, and
  both are shown in Options and the log. Only the chosen pack is loaded.
- `glossa-cli locale check FILE` validates a pack, and `glossa-cli locale
  template [LANG]` exports every key with its English text and classic id
  for translators to start from.
- Python modules no longer need Python installed. When none is found, or a
  module has dependencies, Glossa downloads a managed CPython 3.13
  (python-build-standalone, about 25 MB, pinned by SHA-256) once and shares
  it between modules. A module lists packages with `requirements = [...]`
  in `module.toml` (or a `requirements.txt` / `pyproject.toml` beside it),
  and Glossa installs them with uv into an environment of that module's own,
  from PyPI (or an index whose host the module declares), name-and-version
  requirements only.
  Nothing is downloaded at start-up: the module's settings offer *Download*
  with progress, or `[modules] auto_download_assets` installs on first use.
  `[modules] python` now takes `auto` (the default), `system`, `managed` or
  a path. New: `glossa-cli python status|install|remove`, `/v1/python` in
  the control API, `module test --download` for Python modules, and the
  `modules/python/example-idna` example. See
  [docs/modules/README.md](docs/modules/README.md#python-dependencies).

- `glossa-cli module test` and `module check`: a test harness for module
  authors. It checks `module.toml` (unknown keys, language codes, options,
  permissions, hard-coded keys), loads the module as the program does, runs
  the cases in its `tests/` folder against recorded HTTP answers, offline,
  and checks every answer against the module protocol (empty results, OCR
  boxes outside the picture, audio that is not what it says, error kinds),
  with timings. `--record` refreshes the recordings from the real service.
  Every bundled and example module now has fixtures, and CI runs them. See
  [docs/modules/testing.md](docs/modules/testing.md).
- What a click, a double click and a middle click on the tray icon (the
  menu-bar icon on macOS) do can be chosen in *Options → Advanced → Tray
  icon* (`[tray]`): any hotkey action, such as text recognition, the
  popup or the dictionary, the menu, or nothing. Actions on the selection
  read it from the program you were in before the click. The defaults keep
  today's behaviour, and the old `tray_click_toggles` switch is carried
  over. Linux indicators report no clicks, so there a click still opens the
  menu.
- `GLOSSA_FRAME_TRACE`: a per-frame trace of the main window, the popup and
  Options to a CSV file, for diagnosing stutter.
- Options: turning "start at login" on or off says right under the checkbox
  that it waits for OK or Apply, then what it did; after turning it on, or
  when it failed, OK keeps Options open on that note (a second OK closes
  it), and the error also shows at the bottom. On macOS 13 and later Glossa
  asks the system whether Login Items lets it run and says so, also when
  Options opens with it switched off there, with a button that opens Login
  Items.
- When the popup's translation came from another service because the first
  one failed (fail-over), the popup says so under the text ("From Bing:
  Google Translate did not answer", the reason on hover), and its title
  names the service that answered. `glossa-cli translate` prints the same
  on stderr.
- Module files: a module can declare the files it needs (ML models,
  dictionaries, helper programs) as `[[assets]]` in `module.toml`, with
  mirror URLs, SHA-256, size, zip / tar.gz / gz unpacking, per-system
  selectors and optional entries. Glossa never downloads them at start-up:
  the module's settings show their state with Download, progress, Cancel,
  Check files and Delete; `glossa-cli assets` and the control API's
  `/v1/assets` do the same, and `[modules] auto_download_assets` fetches
  them on first use. Downloads resume, are checked against their hash
  before use, and go to the local data folder (`models/`). A module whose
  files are missing is listed but not started. Modules find the files
  through the new `assets` host call, `host.assetPath` in JavaScript,
  `asset_path` / `assetPath` in the Python and Java SDKs, and
  `GLOSSA_ASSET_*` / `${ASSETS_DIR}` for process modules.
- `glossa --screenshot WHAT FILE` now saves the picture and exits (it only
  opened the window before), and fails on a blank picture or a string with
  no text. `--screenshot-list` names every window it can draw, and
  `scripts/screenshot-smoke.sh` renders them all in several themes; CI runs
  it on Linux, macOS and Windows and keeps the pictures.
- JavaScript modules can use libraries from npm: bundle them into `main.js`
  with esbuild (see *Using npm packages* in `docs/modules/js-modules.md`).
  Glossa modules get `fetch` (over `host.http`, within the module's network
  permissions), `URL`, `URLSearchParams`, `Headers`, `AbortController` and
  `queueMicrotask`; pot-app plugins get the same except `fetch`, which they
  already had in pot's own form.
- DeepL (web): Options choose the English (American or British) and
  Portuguese (Brazilian or European) variant; it used to be en-US and
  pt-BR with no choice. A refusal by region (451), a block (403) and a
  rate limit (429) are now said in words.
- Every bundled module and the keyed examples (Google Vision OCR,
  OCR.space, Lens OCR) have a README saying how the module gets its
  answers, what leaves the machine, the limits and, where one is needed,
  how to get a key. Russian labels for the modules' options.
- `tests/live.toml` in each bundled module: opt-in smoke cases against the
  real service (`glossa-cli module test --live --case "live:"`); a weekly
  CI job runs them and keeps one issue labelled `modules-live`.

### Changed

- Options: lists and text fields at the right of a row have one width on
  every page, the proxy's fields fill their group, the scroll bar no longer
  sits on the groups' frames, and the mouse mode choices wrap in a narrow
  window.
- "Speech input", which is not built yet, is no longer offered on the
  hotkey page. A binding already in `config.toml` still loads.
- Service tabs cut a long name with an ellipsis, and show the badge alone
  when there is no room for a name, instead of clipping letters.
- The font list leaves out the fonts the system hides (names starting
  with a dot on macOS) and the `@` vertical twins on Windows; its first
  entry reads "Default (theme font)".
- The OCR result window reports a picture with no text once, calmly, with
  one "Select again" button; "Translate in place" and the boxes toggle are
  disabled when the recognition found no places to draw on.
- The dictionary window names the dictionary under an article instead of
  its id, and says "no results" in the interface language whatever the
  dictionary. The history export says "Exported N entries to PATH".
- The about box no longer shows the `-dirty` mark of a development build
  (`glossa-cli --version` and `doctor` still do), and the Appearance
  preview's popup header reads as the real popup's does.
- Errors say what happened in the interface language. Every failure the
  engine can report has its own message that names the service or module
  and, where there is one, the way out ("DeepL needs an API key. Enter it
  in Options → Services."), in English and Russian; before, all but a
  handful came out as the engine's English text. What the service itself
  answered is kept as small print under the message, and the original
  goes to the log. A classic `lang.json` keeps its own wording for the
  messages it has.
- A failed translation or lookup is no longer a dead end. The main
  window's result pane, the popup and the dictionary put buttons under
  the message that fit the failure: "Try again" (no connection, a timeout,
  too many requests, an answer that could not be read, a server error),
  "Service settings" (a missing key, or the service refusing it with HTTP
  401 or 403), "Download files" (a module whose files or Python packages
  are not there yet), "Open Modules" (a module waiting for approval) and
  "Try <the next service>".
- An error message at the bottom of a window stays until it is closed and
  has a Copy button; "Copied" and other notes still go away after four
  seconds. An error shown by the pointer stays for as long as it takes to
  read (eight seconds and up, with its length) and a long one ends in an
  ellipsis after six lines instead of being cut off by the window's edge.
- A message appears in the window that raised it: History, Dictionary,
  Options, the module editor, module panels, the OCR result, Welcome,
  About and the keyboard show their own, where they all used to appear in
  the main window, behind the one being used. One raised by the popup or
  an overlay, or by a window closed before it could show it, appears by
  the pointer.
- Version fields that take numbers only keep the pre-release: a Windows
  file version is `0.1.0.2002` for `0.1.0-beta.2` (it was `0.1.0.0` for
  every beta), and the macOS bundle shows the version in full with a build
  number that grows with every release. The Windows installer shows both
  licences, and the publisher and copyright lines are the same everywhere.

- AI endpoints added in the options sit in their own group at the end of
  the service strips (popup and main window), on a blue plate, so "Google
  Gemini" no longer looks like a second Google. Hovering one says it is an
  AI service.
- JavaScript (Glossa modules, classic QTranslate scripts, pot-app plugins)
  now runs on QuickJS instead of boa. Glossa is about 3 MB smaller, a script
  call is several times faster and uses a fraction of the memory, and every
  call has a 128 MB heap limit and a 10-second limit on the script's own
  work (waiting for the network does not count). Over a limit, the call
  fails with a message saying which. Large scripts (over 16 KB) are compiled
  once and kept as bytecode.
- A module whose `[[assets]]` entry has an all-zero `sha256` (a placeholder
  left for a file not published yet) no longer loads, and `glossa-cli
  module check` and `module test` report it as an error, so a forgotten
  placeholder cannot ship.

### Changed

- Scrolling follows the system. A mouse-wheel notch moves as far as in
  native programs: on Windows the "lines to scroll at a time" setting (100
  points a notch by default, or a page when set to "one screen at a time"),
  53 points on Linux, 40 points on macOS as before. A touchpad swipe keeps to
  the axis it started on, momentum included, so a vertical swipe no longer
  drifts sideways where a view scrolls both ways. `GLOSSA_FRAME_TRACE` also
  records the sideways movement and the delta the scroll areas got.

### Fixed

- With the interface scale other than 100 %, the main window came back
  larger (by 11 % at 0.9) and further down and right at every start. Its
  size and place are now saved as the window is made again.
- Windows: deleting a module's downloaded files or the module itself while
  its program was running (PaddleOCR stays up for two minutes after a
  call) deleted only part of them and broke the module. The module is now
  stopped first, and files still held a moment longer are waited for.
  Reinstalling a module that was running no longer fails on its folder,
  and a freshly unpacked program held by the antivirus is waited for.
- Cancelling a Python environment install now also ends the programs uv
  started, which kept the half-made environment open.
- Windows: "Open the main window with the popup" took the focus from your
  program from the second popup on, so Replace typed into Glossa.
- Windows: a command line Glossa did not understand, given by a shortcut or
  the file manager, made it exit without a word. With no console to say so,
  it now starts and notes the ignored arguments in its log.
- The built-in services' settings (DeepL, Multitran, Lingvo Live, Oxford,
  Academic, Urban Dictionary) show in Russian: their translations are
  compiled in with them.
- The module editor no longer crashes commenting out lines when one starts
  with a no-break or full-width space.
- The curl commands Options copies work in cmd.exe and PowerShell.
- "Offline only" no longer sends a request for an address on this computer
  through a configured proxy, counts only `localhost` and loopback addresses
  as this computer (not names under `.localhost`), and applies to module
  actions and panels too.
- An imported preset sets nothing of a service that runs a program of yours
  (the OCR command above all): not its arguments, and not whether it counts
  as offline.
- A settings file with a faulty entry in a list (a preset, an AI endpoint, a
  rule) is kept as `config.toml.broken-<time>` before it is written over;
  the entry used to be dropped for good after two saves.
- With the data folder pointed at a folder that holds other things, files
  there keep their owner's permissions (a script stays runnable); only
  other users' access is taken away.
- `glossa-cli` reaches a running Glossa whose control API token is kept in
  the system keychain; a connection that trickles bytes can no longer hold
  one of the control API's slots, and `0.0.0.0` is not accepted as its host.
- An undone delete in the history is saved at once, like any other change.
- `glossa` with a flag it does not know (or a stray word, or a flag missing
  its value) says so and exits with 64. It used to ignore the mistake and
  start, so `glossa --help` opened the application.
- Retries are made by one layer, with manners. The wait before a retry is
  scaled by a random 50–100 %, so several requests that failed together do
  not come back together; a `Retry-After` on a 429 or 503 is obeyed when it
  is short (up to 5 s; 30 s for Google Lens) and ends the retries when it
  is longer; and cancelling a translation ends the wait at once instead of
  sleeping it out. Google Lens no longer retries on top of the HTTP
  client's own retries, which could ask a failing Lens six times.
- `config.toml` and `history.json` (API keys, what you translated) are
  written for the user alone (`0600` on Linux and macOS), and files left
  readable by others are tightened at start.
- A proxy that cannot be used (in the settings or in `HTTPS_PROXY`) no
  longer stops the program from starting: it starts and says so (see
  *Security* for what it then does). The proxy's password is no longer printed in the error or the log.
- One value in `config.toml` that cannot be used no longer resets every
  setting: that value takes its default and the rest is kept. A file that
  cannot be read at all falls back to the last good copy
  (`config.toml.bak`) and is kept as `config.toml.broken-<time>`.
- The history is saved a few seconds after it changes, not only at an
  orderly exit, so a crash no longer loses the session's translations.

- A module that runs as a program (Python, Java, `runtime = "process"`) is
  stopped together with the programs it started itself (a model server,
  workers): they used to be left running. It is asked to leave first, by
  closing its input, and what remains a second later is ended; a module
  that overran its time limit is ended at once.
- A request that was superseded by a newer one no longer waits for a slow
  module to finish: the call returns at once, the module's late answer is
  discarded and the network requests it still asks for are refused. The
  module's process is kept; it is restarted only if it has not come back
  three seconds into the next request.
- A module's manifest may set `call_timeout_secs` (1 to 600) when its work
  is slow by nature, instead of the program-wide `[modules]
  call_timeout_ms`.
- A rate limit (429) answered to a module's HTTP request goes straight to
  the module, with the server's `Retry-After` as `retry_after_secs` in the
  response, instead of being retried behind its back.
- A module that reported a rate limit is left alone for the time the
  service asked for (or a growing pause) instead of being called again at
  once, also across a reload of the modules.
- Downloads of module files (models, helper programs, the managed Python
  and `uv`) no longer give up at the first hiccup. A dropped connection, a
  timeout, a busy server (5xx) or a rate limit (429, waiting as long as
  `Retry-After` asks) is retried with growing pauses, and the download
  carries on from the bytes already on disk with a `Range` request; as
  long as bytes keep arriving it keeps going, and after five attempts in
  a row without any the next mirror is tried. A server that cannot resume
  sends the file again from the start, and the progress bar waits rather
  than jumping back. A connection that goes silent (a laptop that slept)
  is noticed after three network timeouts instead of hanging. The SHA-256
  is still checked over the whole file, and a file put together from
  pieces that fails it is fetched once more from nothing before the
  download is reported as damaged. Cancel works during the pauses.
- The popup's copy button no longer shows a "Copied" message, which
  turned up now and then and spoiled the popup's look. A failed copy is
  still reported.
- History: when favourites alone filled the limit, a new translation was
  recorded and dropped in the same moment, and starring it from the window
  did nothing. It is now kept, over the limit as favourites may be.
- macOS: the popup's Replace button did not replace the selected text:
  clicking the popup made Glossa the active application, so the paste went
  to Glossa. The focus now goes back to the program the text was selected
  in before pasting.
- macOS: the main window's tooltips named the shortcuts Ctrl+Enter, Ctrl+N
  and Ctrl+I; on macOS they are Cmd+Enter, Cmd+N and Cmd+I.
- The Google Lens Python example module returned an empty result for a
  picture without text; it now reports that no text was found.
- The on-screen keyboard follows the system: on a Mac it reads Delete and
  Return, and its bottom row is fn, Control, Option, Cmd, the space bar,
  Cmd, Option (it showed Ctrl, Win and Alt); on Linux the Windows key is
  Super. The national layouts are unchanged.
- The font list in Options showed only two rows: a list that grows after it
  opens (the installed fonts arrive a moment later) stayed as short as its
  first frame. Lists inside dropdowns now fill the room they have, about
  fifteen rows, with the search box kept in view, and a dropdown short of
  room in its window opens in a window of its own.
- macOS: shortcuts spelt into the interface say Cmd and Option where they
  said Ctrl and Alt (the main window's tooltips, the keyboard size tip,
  mouse mode's key, the copy keys). Ctrl + Insert, which a Mac has no key
  for, is no longer offered there; kept from an older setting, it says that
  it sends Cmd + C.
- "Google Translate is rate-limiting us" no longer stops Google Translate.
  It now asks three keyless addresses in turn (`clients5.google.com`,
  `translate.googleapis.com`, `translate.google.<domain>`), moving on when
  one answers 429 or shows Google's captcha page, and leaves a refusing
  address alone for 30 s, doubling to 10 minutes, instead of asking it
  again (and again on retry) at every popup. Speech does the same with its
  own three addresses. An address that cannot be reached (blocked by a
  firewall or DNS) is passed over for the next as well. Only when all of
  them refuse is the error shown, at once and with the wait, and fail-over
  moves on to the next service.
- Google Translate translates up to 50 000 characters (it was 5 000, the
  rest cut off): a long text goes in requests of up to 10 000 characters,
  cut at line breaks or between sentences, and the line breaks and spaces
  are kept.
- macOS: with the main window open behind other windows, the popup did not
  show (selection translation, the control API) until Glossa was switched
  to with Cmd+Tab. It now shows at once.
- macOS: the hidden main window was still drawn every frame while it sat
  in the tray, and then throttled, holding back Options and the popup. It no
  longer is. A minimised main window is not drawn either (on Windows it used
  to be).
- macOS: scrolling in Options and the other windows juddered: frames started
  at an uneven 5 ms / 16 ms rhythm, worse with the main window open. Frames
  now come at an even pace matched to the screen (60 frames per second on a
  60 Hz display, 120 on ProMotion).
- Dragging the popup's edge could leave it redrawing without end and using
  a quarter of a CPU core (seen on macOS with the right and top edges): the
  window was resized back to its size of the previous frame, every frame.
- macOS: the screen-region overlay was squeezed below the menu bar, so the
  picture under the selection was shifted and squashed and a different
  area from the one selected was recognised. It now covers the menu bar
  and lines up with the screen.
- macOS: with Stage Manager on, the region overlay switched stages, and the
  popup did not show while another Glossa window (the main window,
  Options) was open. The overlay, popup, notices, the mouse-selection icon
  and the in-place translation are now auxiliary windows that Stage
  Manager leaves alone, and they show on every Space.
- macOS: dragging the popup's edge made the window bigger while its
  content (the separator, the service buttons) kept the old width. macOS
  resizes the borderless popup itself; Glossa now notices and adopts the
  new size, as on Windows.
- macOS: dragging a screen region to the screen's edge brought in the
  Stage Manager strip over the overlay. The overlay now sits above it, as
  screenshot tools' overlays do.
- macOS: scrolling past the end of a page in Options with a trackpad
  stuttered. egui's rubber-band bounce redrew the whole page every frame;
  scrolling now stops at the edge.
- macOS: text selected in a browser or an Electron app lost its line
  breaks between paragraphs and list items, so the translation ran them
  together. Selections in web content are now read with Cmd+C, which keeps
  them.
- Wiktionary: a word capitalised only because it began a sentence no
  longer answers with the surname page ("Lamp": "A surname"); the
  lower-case page's senses come first.
- Youdao showed Chinese explanations whatever target was asked. It now
  declines targets it cannot explain in, so the next dictionary is tried.
- Bundled modules and the JavaScript and Python examples: every request
  has a timeout under the call's budget, and a service that changed its
  answer is reported as "changed its answer" instead of a script error.
- Lens OCR (Python module): Glossa installs chrome-lens-py into the
  module's own environment; the `pip install` step, which Homebrew and
  Debian Pythons refuse, is gone. A failed connection is a network error.

## [0.1.0-beta.2] - 2026-11-02

### Added

- **Support the project**: a link to the author's Boosty page in the About
  window, the main window's menu, the tray menu, the macOS app menu, the
  command-line help and the README.

### Fixed

- macOS: *Options → Exceptions* listed Windows controls (`SysListView32`…)
  and Remote Desktop, with a window-class column and a `program.exe` hint,
  none of which can match on a Mac, where only the app is known. The list
  starts empty there (an untouched Windows list from an earlier build is
  cleared), and the class column, its field and smart detection are hidden.
- The About window no longer leaves an empty band under its last button.

## [0.1.0-beta.1] - 2026-11-01

The first public beta of Glossa, a clean-room successor to QTranslate in
Rust, for Windows, macOS and Linux. Windows is used daily; macOS is in early
testing; the Linux builds have not been run on real hardware yet. The builds
are not code-signed.

### Added

- **Desktop app** (`glossa`, egui): a popup by the pointer for the selected
  text, with favourite, dictionary, listen, copy and replace buttons and a
  service strip; the main window with source and translation panes, a
  direction bar with searchable language pickers, service tabs, a stacked
  multi-service view, back translation and drag and drop of text and images;
  dictionary and history windows; every classic options page plus OCR,
  Modules and Control API; a tray icon with the classic menu. Hotkeys wake a
  hidden app, and a second launch hands over to the running one.
- **Copy and paste on Wayland** through the desktop's RemoteDesktop portal
  (GNOME, KDE Plasma): "replace selection" pastes the translation itself,
  and where the compositor does not share the highlighted text (GNOME)
  Glossa copies it with Ctrl+C. The desktop asks once to allow it; the
  permission is kept in the data folder (`remote-desktop-token`) until
  revoked in the desktop's settings. `glossa-cli doctor` shows the portal's
  RemoteDesktop version. Tested against a fake portal, not yet on a real
  desktop.
- **Snap Layouts** on Windows 11: resting the pointer on the maximise
  button of Glossa's own title bar offers the system's window layouts.
- **Google Lens built in**: Glossa talks to Lens itself (through
  [chrome-lens-rs](https://github.com/bropines/chrome-lens-rs), on Chromium's
  own protocol definitions), so Lens
  recognition and translation need no Python or chrome-lens-py any more. A
  running chrome-lens-py daemon is still used when there is one
  (`ocr.lens.mode = "auto"`); `"native"` uses the built-in client only.
  After a network error or a 429, 500, 502, 503 or 504 answer the request
  is tried again twice, with backoff or after the server's `Retry-After`,
  and at most two Lens requests run at once.
- **Translate the whole screen in place** (Ctrl+Alt+S, Windows: Win+Alt+S):
  the monitor under the pointer is recognised and every text on it is
  translated where it is, over a still of the screen, with no region to
  select.
- **The commit in the version**: About, `glossa-cli --version` and the
  control API's `/health` show the commit Glossa was built from
  (`0.1.0 (1a2b3c4d)`, `-dirty` for uncommitted changes).
- **Welcome guide** on the first start (and from *Options → Basics*): what
  Glossa is, its main hotkeys (changeable there), how to use it, where to
  keep API keys and data (a portable copy beside the program on request),
  and on macOS the permissions it needs. Drawn as an onboarding flow: a
  progress bar over the steps, live previews of the themes to pick from,
  hotkeys as key caps, the two places for keys as cards, and an accent
  Next button, in the colours of whichever theme is chosen.
- **API keys in the system keychain**, if chosen
  (`general.secret_storage = "system"`): Windows Credential Manager, the
  macOS Keychain or the Secret Service on Linux keep the services' keys, the
  proxy password and the Lens token; the settings file holds a placeholder.
- **Text recognition with AI endpoints**: any AI endpoint (OpenAI,
  OpenRouter, a local vLLM, Ollama or LM Studio) reads text from pictures
  with a vision model when chosen as the OCR engine: plain text, or lines
  with their boxes for translating in place and the whole screen, and the
  translation in the same request when asked. A vision model, the answer
  format, the box coordinates and the instructions are in the endpoint's
  settings. Endpoints never serve as a quiet fallback for another engine.
- **Light and dark themes that follow the system**
  (`appearance.follow_system_theme`, with `theme_light` and `theme_dark`;
  on for a new configuration, Fluent on Windows and macOS's own themes on
  macOS, switching as the system does): *Options → Appearance* has a switch
  to follow the system's mode, with a light and a dark theme to
  pick (one theme when it is off, or when the system does not tell); the
  preview shows the one in effect. In the welcome guide, a theme for the
  mode the system is in becomes that mode's theme; one for the other mode
  is taken as the theme to keep, and following stops.
- **Options, grouped**: the pages are listed under General, Translation,
  Recognition and System, each with an icon on a colour of its own, and
  the open page shows its icon and name over its content.
- **Appearance preview**: the top of Options → Appearance shows the main
  window and a popup in the chosen theme, transparency, backdrop, window
  style and scale, over a made-up desktop, before Apply.
- **macOS Dark and macOS Light themes** after AppKit's colours and metrics.
- **Small resident cost**: when nothing has been on screen for a while
  (`appearance.unload_graphics_after_secs`), the GUI shuts down and the
  process waits in a plain message loop, a few MB in the tray. Fonts for CJK,
  Indic, Thai and other scripts load only when such text appears.
- **Renderers and looks**: OpenGL, GPU (wgpu) or software rendering; window
  and popup transparency; themes as plain files, with classic QTranslate
  themes read in place; icons painted in code instead of emoji glyphs.
- **Translation pipeline** (`glossa-engine`): the classic smart direction
  between a first and second language, language detection, fail-over across
  enabled services that stops on configuration faults, per-service input
  limits, back translation, jobs cancelled when superseded.
- **Built-in services**: Google, Google Dictionary, Bing (keyless through the
  translator page session, or the keyed API), DeepL API, DeepLX, Yandex
  Cloud, LibreTranslate, MyMemory, Lingva and any OpenAI-compatible API.
- **Bundled modules**: keyless services written as Glossa JavaScript modules
  (`modules/bundled/`) and compiled into the executable, switched on at first
  start: Yandex (translation, detection and dictionary), DeepL (the iOS app's
  free endpoint), Lara and ModernMT translators; Multitran, ABBYY Lingvo Live,
  Oxford Learner's, Wiktionary, Youdao, Academic (dic and translate),
  Wikipedia and Urban Dictionary dictionaries. A module with the same id in a
  modules folder replaces the bundled one. The keyed built-ins are now named
  "Yandex Cloud (API key)" and "DeepL API (key)".
- **Text recognition**: drag over a screen region to copy or translate its
  text, repeat the last region, or watch a region and re-translate when it
  changes. Google Lens (built in, see above), or any external command.
- **OCR to the clipboard, discoverable**: *Copy text from the screen*
  (Ctrl+Alt+C) closes the overlay at once and copies the text, with a notice
  by the region that takes no focus ("Copied N characters" and a preview).
  Every recognition action is in the tray menu, the main window's camera
  button menu and Options → Hotkeys. *After selecting a region* chooses what
  plain text recognition does: show, copy, translate in place, or ask with a
  Snipping Tool style toolbar (Enter, C, T, I, Esc). *Join lines when
  copying* turns hard-wrapped prose into paragraphs.
- **OCR result window**: a recognised region opens in a tool window of its
  own, framed like the others, as soon as the region is chosen: the picture
  (larger on a click, with the boxes the engine found), what read it, the
  editable text in the panes' font and zoom, the direction with swap and a
  translator picker (Google Lens or any enabled translator), the
  translation, and an action bar (copy text or translation, translate in
  place, to the main window, read aloud, copy or save the picture, select
  again), each with a shortcut. It remembers its size and place
  (`[windows.ocr-result]`). The selection toolbar is drawn as a command bar
  with icons.
- **Translation by Google Lens itself**: Lens's own translation is shown
  without a second request and saved in the history under Google Lens;
  *Translate with* can send the text to the current translator instead, and
  `glossa-cli ocr --translate-with ocr|translator` chooses per run. The
  history window names each entry's translator.
- **Translate the screen in place**: the translation painted over the region
  in a window laid exactly over it, block by block, on the sampled
  background colour, in the text's colour and angle, fitted to each box (Lens
  line by line, as Chromium's overlay does; other engines' lines grouped
  into paragraphs and translated in one request). Also `glossa-cli ocr
  --in-place` and `"in_place": true` on the control API's `/v1/ocr`; see
  [docs/ocr.md](docs/ocr.md).
- **Offline OCR on Windows**: Windows OCR (the recogniser built into Windows
  10 and 11, for the languages whose OCR pack is installed) and OneOCR (the
  Windows 11 Snipping Tool's engine, loaded from the user's own installation;
  nothing of Microsoft's is shipped). Both pick-able in *Options → Text
  recognition* and with `glossa-cli ocr --engine windows-ocr|oneocr`.
- **Offline OCR on macOS and Linux**: Apple Vision (`macos-vision`, the Live
  Text recogniser built into macOS 10.15 and later; accurate or fast,
  language correction, automatic language on macOS 13+) and Tesseract
  (`tesseract`, on every OS where it is installed; lines and words with
  boxes from its TSV output, page segmentation and engine modes, clear
  install instructions for a missing program or language). Both have their
  own section in *Options → Text recognition*.
- **OCR fail-over reaches an offline engine** when the chosen one is not
  installed or cannot be reached (Lens without a network): Windows OCR,
  Apple Vision or Tesseract, in that order of availability. OneOCR and AI
  endpoints are never a fallback.
- **macOS builds** in CI and the release: `Glossa.app` (a menu-bar app) and
  `glossa-cli`, for Apple silicon and for Intel Macs; not notarised
  (the README's macOS section says how to open it the first time).
- **Installers and packages** in every release, beside the archives
  ([docs/install.md](docs/install.md)): a Windows installer (per user
  without admin rights, or for all users; Start menu, optional desktop icon
  and autostart that agrees with Glossa's own option; upgrades in place and
  keeps the settings when uninstalling unless asked), a `.deb` for Debian
  and Ubuntu, an AppImage, macOS disk images, portable archives (with a
  `portable.txt` marker) for Windows and Linux, and winget and Scoop
  manifests for when the repository is public. Windows and Linux come for
  x86-64 and ARM64. The scripts are in `packaging/`.
  Autostart from an AppImage registers the image file, not its temporary
  mount.
- **Mouse mode on macOS**: a listen-only event tap reports drags and double
  clicks outside Glossa's own windows, and the selection is read through
  Accessibility. Options → Permissions has a row for Input Monitoring, which
  the tap needs when Accessibility is not granted.
- **A macOS menu bar** while a Glossa window is open: Glossa (About,
  Settings… Cmd+,, Hide, Hide Others, Show All, Quit Cmd+Q, which saves the
  settings like the tray's Exit), Edit (Undo, Redo, Cut, Copy, Paste, Select
  All, with their shortcuts) and Window (Minimize Cmd+M, Close Window Cmd+W,
  the window list).
- **Apple Vision warms up** while the region overlay is open: the first
  recognition by a newly installed or rebuilt Glossa (about 25 seconds on
  an M4) now overlaps choosing the region.
- **A standard OCR result**: every engine's result is one page of blocks,
  paragraphs, lines and words with boxes, rotation, outlines, confidence,
  baselines, language, writing direction and per-region translations (Lens's
  per-paragraph and per-line translations are kept; OneOCR reports word
  confidence). It exports to hOCR 1.2, ALTO v4, JSON and text
  (`glossa-cli ocr --format hocr|alto|json|text`, `format` on `POST /v1/ocr`),
  and hOCR or ALTO from an engine or module is read back.
- **OCR modules with an image API**: an OCR module may return the layout as
  JSON blocks, hOCR or ALTO, and gets PIL/OpenCV-style preprocessing from
  Glossa as `image.*` host calls in every runtime (crop, resize, rotate,
  deskew, thresholds including Otsu and adaptive, levels, blur, sharpen, pad,
  tiles, PNG/JPEG/WebP encoding…), on handles that carry the transform back to
  the original picture. Guide: `docs/modules/ocr-modules.md`; examples
  `google-vision-ocr` (JS), `ocr-space` (Python), `example-lines` (Rust).
- **Dictionaries**: online (Google) and offline (StarDict with dictzip, DSL,
  XDXF, tab-separated), with articles simplified for display.
- **Text to speech** with the classic slower repeat; MP3, WAV and Ogg Vorbis
  playback.
- **System voice** (`system-tts`): text to speech offline with the voices
  the system already has, chosen by the text's language: the Windows voices
  (WinRT `SpeechSynthesis`), `say` on macOS, `espeak-ng` (or `espeak`) on
  Linux. A language with no installed voice falls over to the next speech
  service; without espeak the service says it is not installed. Pick it in
  *Options → Services → Speech*; Google stays the default.
- **Modules** in JavaScript (on boa), Python (child processes over stdio,
  stopped when idle) and native shared libraries (C ABI in
  `include/glossa_module.h`, `glossa-module-sdk` for Rust), all speaking one
  protocol, with per-module network permissions and options generated into
  the settings. Classic QTranslate service scripts (with a reimplemented
  `Common.js` helper API and WSH-style HTTP objects) and pot-app plugins run
  unchanged. Examples: `free-dictionary` and `google-vision-ocr` (JS),
  `example-reverse`, `lens-ocr` and `ocr-space` (Python), `example-rot13` and
  `example-lines` (Rust) and `example-c` (C).
- **Java and any-language modules**: `runtime = "process"` runs any program
  that speaks the module protocol over stdio (`command`, per-platform
  `command.windows` / `.macos` / `.linux`, `args`, `env`, `cwd`), and
  `runtime = "java"` runs a jar or a main class with Java found through the
  new *Java* setting, `JAVA_HOME`, `PATH` or the usual install folders (a
  missing Java fails the load with install instructions). Python, Java and
  process modules share one stdio transport: same timeouts, idle stop,
  restart and logging, and every host call. A dependency-free Java 17 SDK
  (`sdk/java`, usable from Kotlin) and examples `example-upper` (Java) and
  `example-node` (Node.js, no SDK). `glossa-cli modules` shows each module's
  runtime.
- **Classic QTranslate**: point Glossa at an installation to use its
  services, themes and languages in place, or import its `Options.json` and
  history with `glossa-cli import-classic`. The import maps classic services
  onto the keyless Glossa ones (classic Yandex onto the bundled Yandex rather
  than the keyed API, the DeepL and DeepLX scripts onto DeepL, the Lara copy
  onto Lara), merging classic ids that land on the same service.
- **AI endpoints**: any number of OpenAI-compatible translators made from
  presets (OpenAI, OpenRouter, DeepSeek, Gemini, Groq, Mistral, Ollama, LM
  Studio, custom), each with its model, prompt, temperature or reasoning
  effort, token limit, timeout, extra headers and extra request fields; *Load
  models* and *Test* in the options. Answers stream into the popup, the main
  window and the terminal as they are written.
- **Interface languages**: every label, tooltip, message and window title
  goes through the locale, with English and Russian compiled in. A language
  loads in layers: English, the built-in pack, a classic `lang.json` from the
  QTranslate installation, then a native `<code>.json` of the user's, so a
  classic file no longer leaves Glossa's newer strings in English and a user
  file can reword single strings. *System* follows the Windows display
  language. A test fails when the UI names a key the table lacks or a
  built-in pack misses one.
- **History** with favourites and export to text, CSV, HTML and JSON.
- **Command line** (`glossa-cli`): translate, detect, dict, ocr, speak,
  services, modules, history, import-classic, theme, locale, config, serve
  and action, with `--json` output and input from stdin.
- **Control API**: HTTP on loopback with a token, refusing requests from web
  pages; translate, detect, dictionary, OCR, speech and UI actions, plus
  pot-app's endpoints so its key bindings keep working.
- **Platform integration** (`glossa-platform`): reading the selection
  through UI Automation, else a synthetic copy with the clipboard restored;
  global hotkeys, screen capture, synthetic input, autostart, audio. The
  selection is read before any window opens, so a new window cannot steal it.
- **Portable mode**: a `portable` file or a `data` folder beside the
  executable keeps settings, history and the log there; `GLOSSA_HOME`
  overrides the location.
- **Mouse mode**: select text with the mouse and a button by the pointer (or
  the translation itself) appears, no hotkey; a low-level mouse hook on
  Windows, the PRIMARY selection on Linux; the text is read through UI
  Automation only. A click on the tray icon toggles it, a double click opens
  the window; the tray icon takes the theme's accent colour and another hue
  while mouse mode is on.
- **Popup**: title on the left, actions centred, window buttons (reset size,
  pin, close) on the right, all lighting up on hover; resizable with the
  size remembered, draggable by any empty spot; room for the service strip
  always kept; clear separators, the romanisation and dictionary block
  below a line in the middle of a fixed-size popup; border optional; a shade
  when nothing blurs behind it.
- **Look**: Fluent Dark and Fluent Light (WinUI 3) themes following the
  system accent colour, sized and spaced to Microsoft's WinUI 3 numbers
  (32 px controls, 4 / 8 px corners, Segoe UI Variable on the type ramp,
  thin scroll bars, flyout shadows; `docs/research/fluent.md`), with new
  theme metrics `control_height`, `overlay_radius` and `controls`; Mica,
  Mica Alt, Acrylic and blur backdrops for the windows and the popup
  (Windows 11 with any graphics engine, the GPU one presenting through
  DirectComposition; vibrancy on macOS with OpenGL); the tray menu dark or
  light with the theme (Windows 10 1809+); an icon size setting; changing the graphics engine offers to restart.
- **Spell checking** in the main window's source pane, as in the classic
  program (`general.spell_checking`, in the ⋮ menu): misspelled words get a
  wavy red line a moment after typing stops, and the right-click menu offers
  suggestions, *Ignore* and *Add to dictionary*. The language is the source
  language, else the one the last translation detected. It uses the
  system's checker: the Windows Spell Checking API, `NSSpellChecker` on
  macOS, the installed Hunspell dictionaries on Linux (read in pure Rust by
  spellbook; words added go to `~/.hunspell_<lang>`).
- **Text zoom**: Ctrl+wheel over a text area (the main window's panes, the
  popup, the dictionary article) and Ctrl+plus / minus / 0 zoom the text
  alone (`appearance.text_scale`); the interface scale is set in Options
  only.
- **Dropdowns in their own windows**: language lists, the main window's
  menus and the panes' context menus open in a borderless window under the
  control (above it only when the screen has no room below), no longer cut
  off by a short window or opened off to the side. The window they belong to
  keeps the focus; typing searches, the arrow keys and Enter pick.
- **Options**: the Services page uses the whole window, the list in a
  resizable pane beside the settings.
- **On-screen keyboard** drawn like a real one: staggered ANSI rows with wide
  modifier keys, keycaps that sink when pressed, shifted characters printed
  above, sticky Shift and Caps Lock that light up, key repeat; the English
  and the Russian (ЙЦУКЕН, Latin letters in the corners) layouts. Ctrl+wheel
  or dragging the window's edge scales it on its own
  (`appearance.keyboard_scale`).
- **About** shows what Glossa is, its co-authors and its licences, with the
  license texts and third-party notices readable in the window.
- **One frame for every window**: with window style on, the options,
  dictionary, history, keyboard and About windows draw the same themed
  title bar as the main window (Windows 11 caption buttons, double-click to
  maximise, resizing from every edge and corner, rounded corners and a
  theme-coloured border from DWM on Windows 11); macOS keeps its system
  decorations.
- Opening a window that is already open (toolbar, menu, tray, hotkey)
  brings it to the front and focuses it.
- **Popup target language**: a click on the popup's title ("English →
  Russian") opens a list with the automatic direction, a swap (the
  translation translated back), recent targets and every language; a
  picked target re-translates and stays for later popups in this run.
- **Popup header icon size** (`appearance.popup.icon_scale`); the header
  grows with the icons.
- **Backdrop opacity** for the windows and the popup
  (`appearance.backdrop_opacity`, `appearance.popup.backdrop_opacity`):
  how much of the theme's fills, and of the acrylic tint, covers the
  material, as in Windhawk's Translucent Windows mod.
- **Font picker**: the interface font is chosen from a searchable list of
  the installed families (font folders and `name` tables on Windows and
  macOS, fontconfig on Linux), listed once on a worker.
- A one-line explanation under the Advanced options, the renderer, the
  popup shade and the mouse mode switches.
- Licenses (MIT or Apache-2.0), NOTICE, CI on Linux, macOS and Windows, release
  builds, issue templates, contributing and security guides.
- `glossa-cli doctor` (and `--json`): the session, which desktop features
  work there and its limitations, macOS permissions, installed OCR engines,
  modules that loaded or failed, the files in use, the proxy and
  certificate store, the control API and whether the desktop program runs.
  The limitations are locale keys with English and Russian text, for the
  interface to show later.
- `[advanced] terminals` and `terminal_copy_action`: terminal windows where
  selection capture never sends Ctrl+C.
- **First run**: the main window opens once with a note that Glossa lives
  in the tray (the menu bar on macOS) and which hotkey translates a
  selection, until *Got it* (`general.show_tray_hint`).
- **Text pane menus**: the source pane's context menu has Undo, Redo, Cut,
  Copy, Paste at the cursor (over the selection), Select all, and acts on
  the selection where there is one; the translation pane is selectable and
  has Copy, Copy all, Select all. The dictionary article has Copy,
  Translate, Search (on the dictionary's site) and Listen.
- **Always on top** for the main window, in its ⋮ menu
  (`appearance.main_always_on_top`); **Help** in the same menu opens the
  documentation. A right click on the back and forward arrows lists the
  recent texts and *Show full history*.
- **Language names in the interface language**: pickers and labels show
  them in Russian with the Russian interface (a `languages` table in the
  native locale format, complete for the built-in Russian pack), with each
  language's own name beside it; a search finds any of the names.
- **D-Bus service** on Linux and the BSDs: `io.github.bropines.Glossa` on
  the session bus (`/io/github/bropines/Glossa`, interface
  `io.github.bropines.Glossa1`) with `Action`, `Translate`, `ShowPopup`,
  `ShowMain`, `Recognize` and a `Version` property, no token needed; for
  `gdbus`/`busctl`/`qdbus` and desktop shortcut settings. Also offered by
  `glossa-cli serve`; `[server] dbus = false` switches it off.
- **Global hotkeys on Wayland** through the desktop portal's GlobalShortcuts
  (KDE Plasma 6, GNOME 48 and later, Hyprland): the configured chords are
  suggested to the desktop, which may ask once to confirm them. Elsewhere
  the "bind a desktop shortcut" advice stays, now with the D-Bus command.
- **Screen capture on Wayland** through the Screenshot portal (GNOME, KDE;
  no PipeWire needed) before `grim`, which still goes first on wlroots
  compositors. GNOME asks once for permission.
- `glossa-cli doctor` shows the D-Bus service and, on Wayland, what the
  desktop portal offers; the Wayland limitations say which of the above
  applies.

### Fixed

- **Apple Vision in the Intel build under Rosetta** read nothing: macOS
  fails the accurate recogniser in a translated process (even from a minimal
  Swift program). Under Rosetta, Glossa now drops to the fast recogniser when
  accurate fails and fast works, and says why when fast cannot read the
  language; the native build keeps accurate.

- macOS: the popup and the dropdown menus and lists that open in windows of
  their own had square corners. They are rounded as the theme rounds
  overlays (8 pt in the macOS themes), with their border following, under
  any transparency or backdrop setting.
- A hotkey with Shift and a digit or symbol (Ctrl+Shift+1) could not be
  set: the field took the character Shift makes ("!"), which names no
  key. It now takes the key itself, whatever Shift or the layout makes it
  type. Hotkeys show the system's names for the modifiers (Cmd and Option
  on macOS, Win on Windows, Super on Linux); the settings file is
  unchanged.
- Every open child window redrew its icon and handed it to the system on
  every frame.
- A menu or list with no room for all of it on either side of its button
  (the main window's menu, opened from a window low on the screen) became a
  list scrolling by a few rows. It now slides over the button to fit, as
  native menus do; only one taller than the screen scrolls.
- AI endpoints: a model that does not take the reasoning level set for the
  endpoint (Gemini 3.8 Flash refuses "minimal") failed every request; it
  is now asked again without it, and the model is remembered. The Gemini
  preset's model was retired; it is now gemini-flash-lite-latest, Google's
  alias for the current Flash-Lite, on free and paid keys. Boxes written
  inside another array (`[[ymin, xmin, ymax, xmax]]`) are read.
- Pasting into text fields (the settings, the main window, search boxes)
  took nothing from the system clipboard on any system: eframe was built
  without its clipboard feature, so egui only saw what was copied inside
  Glossa itself. Glossa already shipped arboard for its own copying, so
  this adds nothing on Windows and macOS (smithay-clipboard on Linux, for
  Wayland).
- The welcome guide opened behind the main window on the first start, a
  tip began with a bare dash where its action had no hotkey, and quitting
  Glossa while the guide was open counted as skipping it.
- macOS: a light theme (macOS Light, Glossa Light…) with a backdrop drew the
  window title over the traffic lights: macOS 27 falls back to its old title
  bar layout once the frame view gets a subview while the window is light.
  The window is kept dark for that layout pass. The vibrancy now also covers
  the title bar, which showed what was behind the window sharp, and is
  changed in place on a theme change instead of being made anew.
- macOS: the interface used Helvetica Neue instead of SF where Homebrew's
  fontconfig is installed (it knows SF only by a hidden name), and the
  symbol fallback it picked (Verdana) has no arrows, so the popup title's
  "→" was a box. SF and Apple Symbols are now taken directly.
- macOS: the backdrop choices are named after the vibrancy materials they
  become (Window, Under window, Popover, Full-screen UI) instead of Mica and
  Acrylic, with a hint that fits.
- macOS themes: hints and captions were hard to read over a light material;
  secondary text is darker in macOS Light and lighter in macOS Dark, and no
  longer turns half transparent under a backdrop.
- A dropdown drawn inside its window settled a few points narrower than its
  control; the search box in language lists has its text centred.
- Messages were invisible while the app sat in the tray: a hotkey's "nothing
  to translate", OCR unavailable, a failed copy, replace or layout
  conversion and the speech input stub drew a toast in the hidden main
  window. They now show in a small notice by the pointer that takes no
  focus, errors in the error colour.
- Dropdown lists could close before a click on them counted (where the
  list takes the focus, as on macOS and X11), closed by themselves when
  opened from a window not in the foreground, and dropped a click made
  before the pointer moved over a freshly opened list.
- Mouse mode failing to start was silent: it now says why (a notice, and
  Options → Advanced), the tray's check mark shows whether it really runs,
  and where mouse mode cannot work the tray item and the options are greyed
  out.
- The history window laid out every entry each frame (up to 5000); it now
  lays out only the rows in view, with their heights remembered.
- Dead controls: the microphone button and the speech input language are
  hidden until there is speech input. Unused interface strings were removed
  (`article.print`, `article.select_all`, `lang.edit`, `msg.no_internet`).
- Corners follow the theme: text panes, cards, history rows, notices and the
  popup (where its window can be see-through) use its radii, and dropdown
  windows get the system's rounded corners on Windows 11.
- Classic themes such as Metro left the options window without visible
  labels: their `Window.Text` is the caption's (white on a blue caption)
  and was used on the white body. Labels now take the theme's other text
  colour, text fields without an `Edit` section use the body colours, and
  every loaded theme has unreadable text-on-background pairs repaired.
- The theme reaches every window: egui's light and dark styles both carry
  it, so a window whose system theme differs no longer falls back to egui's
  defaults.
- Window transparency works under the GPU and software engines (a
  DirectComposition swap chain on Windows) and in the other windows, not
  only the main one.
- Windows opened while the main window was hidden (popup, OCR overlay,
  options from a hotkey or the tray) made egui panic; eframe is vendored with
  a fix (`third_party/README.md`).
- A theme's own font (`[fonts] family` / `fallbacks`) was never loaded, so
  the Fluent themes drew in Segoe UI rather than Segoe UI Variable; it is
  now, and again after a theme change.
- Windows that egui resolved to the other system theme (Options with a
  light theme on a dark system) drew with egui's default colours.
- Python installed through pyenv-win, or behind another `.bat`/`.cmd` shim,
  is found.
- The control API token generated on first run is saved, so `glossa-cli
  action` and other clients can use it.
- Popup: *Auto position* keeps it on screen near the edges (or reopens it
  where it was dragged), *Auto size* off gives a fixed box; exception rules
  for controls (list views, hotkey fields, Explorer's file view) match, and
  *Smart detection* works.
- History: the star and delete icons are toolbar-sized and light up on
  hover (the row used to take the hover from them); emoji in entries' text
  draw on Windows instead of boxes.
- Language lists showed boxes for Bengali, Kannada, Khmer, Korean, Lao and
  other scripts: the fonts the language names need now load when a list
  opens, and every script in the language table has a font on Windows and
  through fontconfig. Right-to-left names read the right way round.
- The source and translation panes have the same inner margins.
- While a popup or another window was open with the main window hidden,
  the program redrew about ten times a second, so idle CPU never reached
  zero and a layout settling a frame late kept moving; it now draws only
  when something changes.
- The popup's frame was a couple of pixels larger than its window, cutting
  off its right and bottom edges.
- The action "Show popup window" is called "Translate selection", which is
  what it does.
- *Start with Windows* (*Open at login*, *Start at login*) is kept in
  `general.start_with_system`, the entry follows the program when it moves,
  and the classic import's setting is offered. Settings that did nothing
  (*Read phonetically*, *Check for updates automatically*) are no longer
  shown; proxy mode *Automatic* shows as *System*, which it is.
- Options → Control API said "Running." while the API was turned off.
- On macOS the interface uses the system font (SF), so arrows and symbols
  no longer log "No font has".
- "Open at login" on macOS starts `Glossa.app` by its bundle identifier
  (`open -b`), so it keeps working after the app is moved, and never points
  at the temporary path macOS runs a quarantined download from.
- Arabic, Persian, Urdu and Hebrew text came out backwards with letters
  joined wrongly: a hand-made reversal fought egui's own shaping. The text
  now goes through the Unicode bidi algorithm (`bidi` module): each run is
  shaped in its own direction, rows wrap in logical order and their runs
  are placed in visual order, so mixed Arabic and Latin lines, numbers,
  brackets and wrapped paragraphs read right, in the popup, the main
  window (both panes), the stacked view, history, dictionary articles and
  the language lists. Copying still copies the logical text. Indic, Khmer,
  Myanmar and Sinhala text was already shaped correctly and is unchanged.
- `glossa-cli` accepts `--flag=value` for every option (`--home=DIR` was
  silently ignored), and an unknown flag, or one the command does not take,
  is a usage error (64) naming the closest real flag instead of doing
  nothing.
- An unknown service id (`-s`, `-e`, the API's `service`/`engine`) is an
  error listing similar ids (CLI exit 64, API 400) instead of being skipped
  while another service answered.
- The control API rejects an unknown language code, capability or boolean
  with 400, as the command line does, instead of reading it as `auto` or
  `translate`; `back` and `slow` are read from the query string too.
- Piped `glossa-cli translate` output is the translation alone, as
  documented; romanisation and dictionary senses stay on a terminal or
  with `--full`.
- Google (and Lingva) put the source's pronunciation in `romanization`
  ("hello" into Russian gave `həˈlō`): the translation's romanisation and
  the source's transliteration now have fields of their own
  (`source_romanization`).
- The control API token can no longer end up empty: clearing it makes a new
  one, saved at once, and an empty token never disables the check.
- pot-app key bindings work unchanged: its routes accept requests without
  the token from loopback with no `Origin` header
  (`[server] pot_compat_without_token`, on by default). `Origin: null` is
  refused like any other browser origin.
- `glossa-cli serve` notes that it ignores `[server] enabled`;
  `glossa-cli action` connects to loopback when `bind` is `0.0.0.0` or `::`.
- `[appearance] renderer` also reads `glow`, `opengl`, `gl` and `wgpu`.
- An invalid `first_language` falls back to the default (Russian), not
  English; `recent_pairs` drops every repeat, not only adjacent ones.
- A `history.json` that cannot be parsed is copied to
  `history.json.corrupt-<time>` before a new history starts, and is never
  overwritten when it cannot be copied; switching the history on reads the
  file before anything saves over it.
- The CLI and the API give translations the same JSON shape (with `failed`,
  `alternatives`, `source_romanization`) and can record them in the history
  on request (`--save-history`, `"history": true`); `/v1/services` reports
  `needs_credentials`; `/v1/ocr` takes `engine` and returns `elapsed_ms`; a
  wrong method is 405 with `Allow`; an OCR engine that is not set up is 503.
- Proxy mode `auto` is documented as what it is: an alias of `system`.
- Selection capture no longer sends Ctrl+C into terminals (Windows
  Terminal, the console, mintty, WezTerm, Alacritty, PuTTY, VS Code's
  terminal and other xterm.js terminals…), where it interrupted the running
  command when UI Automation found no selection; built-in terminal rules
  reach existing configs once, through a versioned marker.
- A panic in a module, a built-in service, the image code or an engine job
  fails that one request (`Error::Module` / `Error::Internal`, HTTP 500 on
  the control API) instead of ending the program: release builds unwind
  (about +2.2 MB on `glossa.exe`) and the panic hook still logs the panic
  with its frames.
- Web pages can no longer reach the tokenless pot-app routes with an image
  or a link: requests with `Sec-Fetch-*` or `Referer` headers are refused
  like those with `Origin`, and the `Host` must be a loopback address or
  `localhost` on every route (DNS rebinding).
- Only one copy runs per user, session and data folder even with the
  control API off or its port taken, and a second launch no longer hands
  over to another user's copy: a session-local lock and pipe (Windows) or
  socket (Linux, macOS) carry the hand-over, with the API as a fallback.
- A `config.toml` that does not parse no longer stops the program: it is
  moved to `config.toml.broken-<time>`, the defaults are used, and the
  program says so once (`Engine::startup_warnings`).
- Default hotkeys: no default for "listen" (Ctrl+E is the browser's search
  box and end-of-line in shells and macOS text fields), and on Windows
  Win+Alt instead of Ctrl+Alt, which AltGr sends (Ctrl+Alt+Q swallowed `@`
  on German keyboards). Existing configs keep their bindings.
- Linux checks TLS certificates against the system's store (corporate CAs
  work), falling back to the bundled roots when the store is empty.

### Known gaps

- Linux builds pass the automated tests but have not been tried on a real
  Linux desktop yet: treat Linux support as experimental.
- Speech input and the update check are not implemented yet.
- On Wayland, mouse mode and reading the selection depend on the
  compositor, and global hotkeys need the GlobalShortcuts portal; without
  it (Sway and other wlroots compositors, GNOME before 48) bind keys to the
  D-Bus service or the control API instead. Copying and pasting into other
  programs needs the RemoteDesktop portal (GNOME, KDE); modifier keys still
  held from the hotkey cannot be let go of from the desktop's virtual
  keyboard, so release them promptly. The portal paths were tested
  against a fake portal and, for screenshots, the real
  `xdg-desktop-portal` frontend, not yet on a real KDE or GNOME desktop.
- In a right-to-left row, the caret and a mouse selection that starts or
  ends inside the row are approximate (egui's cursor code expects positions
  to grow with the character index); selecting whole rows and *Copy all*
  work.
