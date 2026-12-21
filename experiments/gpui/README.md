# GPUI popup experiment

Glossa ships egui. This separate Cargo workspace builds a preview for
Windows x64 and Linux x86_64. It accepts a source string and its translation
as two arguments. With no arguments it shows fixed multilingual samples.
Copy writes the translation to the clipboard. Close exits the preview.
It does not register shortcuts, contact providers or change Glossa settings.

## Build from the repository root in Debian WSL

```sh
bash experiments/gpui/build.sh linux
bash experiments/gpui/build.sh windows
python3 scripts/third-party-notices.py --check --gpui
```

The Linux build needs the X11 and Wayland development libraries including
libxkbcommon-x11. The GNU Windows build needs MinGW and WSL interop. The
script compiles HLSL using Windows D3DCompiler in a temporary build folder.
Both builds use the shared Rust target. The output goes to `dist/gpui/`
and stays out of the Glossa release archives.

To display a result from your configured translator on Linux, put
`glossa-cli` on PATH and run the following in a graphical session.

```sh
text='Good morning'
result=$(glossa-cli translate -f en -t ru "$text") && dist/gpui/glossa-gpui "$text" "$result"
```

This example uses your selected translation service. Use sample text only
because arguments can be visible in the process list.

## Limitations

This is a fixed-size rendering experiment. It does not replace the tray
popup. Check Arabic joining on Windows and install a CJK fallback font when
testing East Asian scripts. GPUI needs a compatible graphics adapter.
On Debian 13, Mesa software EGL also worked with Vulkan drivers disabled
on both X11 and Wayland. On systems without a usable adapter, including
some WSLg XWayland sessions without
DRI3, use the regular Glossa popup with OpenGL.

The first comparison used 20 process launches per backend, timing the
first readable translation. GPUI showed the rendered window again faster
on Windows. On Debian 13 with Mesa software rendering egui opened faster
and used less resident memory on both X11 and native Wayland. Hardware
and hotkey-to-result timings still need a separate comparison.
