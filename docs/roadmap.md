# Desktop roadmap

## Translation popup

Keep egui as the shipping interface. Try GPUI in a separate experimental
popup using the same [engine and platform services](architecture.md).
Decide whether to go further from measurements of the popup.

1. **Check the build first.** [Arke](https://github.com/Koimsurai/Arke/blob/main/Cargo.toml)
   uses a pinned GPUI snapshot with [local patches](https://github.com/Koimsurai/Arke/blob/main/third_party/README.md).
   Its [Windows shader build](https://github.com/Koimsurai/Arke/blob/main/third_party/gpui-pre-windows/build.rs)
   runs on a Windows host. Prove a release build for the Windows GNU target
   from Debian WSL before investing in widgets.
2. **Preserve compatibility.** Keep a working OpenGL path and software
   rendering. Retain egui wherever the prototype cannot provide them.
   Check the [supported systems and architectures](install.md), including
   Windows 10 and 11, Intel and Apple silicon Macs, X11 and Wayland.
   Test older graphics drivers, virtual machines and remote desktops.
3. **Compare like for like.** Replay the same local translation results in
   both popups. Measure hotkey to first readable frame on a warm start and
   after graphics unload, idle CPU, tray memory and binary size. Record
   median and 95th percentile latency over repeated runs.
4. **Check real interactions.** Capture the selection before opening a
   window. Check for flashes, focus theft, mixed-DPI positioning, pinning,
   dismissal, copy and replace. Try Cyrillic, CJK and mixed right-to-left
   text, including partial selections.

Keep the experiment optional unless it improves responsiveness or text
handling while preserving the tray footprint and platform coverage.

## Screen translation ideas from Seenly

- Extend [Watch a region](ocr.md#watching-a-region) to wait for moving
  text to settle before sending the next frame to OCR. Measure the effect
  on request count and subtitle delay.
- Combine selected regions into one image for OCR, then map translated
  blocks back to their original positions. Test separate dialogue and
  speaker boxes, including overlapping results.
- Try a click-through overlay bound to the target window. Hide it when
  the target loses focus and exclude it from the next capture. Keep the
  existing still-image view available.
