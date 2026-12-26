# Ephemeral desktop worker experiment (Windows)

This is a measurement harness, separate from the desktop app and installer.
PowerShell plays the role of a supervisor. The disposable worker is the
whole Glossa desktop process, including its engine. There is no persistent
Rust daemon or shared engine in this prototype.

Use a current Windows build that logs `popup first UI pass`. In PowerShell,
from the repository root, run

```powershell
.\experiments\ephemeral-ui\measure.ps1 -Exe .\dist\windows\glossa.exe -Rounds 3 |
    Format-Table -AutoSize
```

Leave the pointer away from the test popup and let it hide itself. Each
round uses a unique temporary `GLOSSA_HOME` and the fixed text
`ephemeral-sample`. The control API, updates, hotkeys and network access
for translation are disabled. The offline result exercises popup layout
without a real translation request. No text is selected, copied or typed.

## Reading the results

- **fresh** starts a new worker with `--hidden --popup ephemeral-sample`.
- **warm** opens another popup in the same worker before the graphics
  unload timer fires. A second invocation forwards the request through
  Glossa's existing single-instance channel.
- **idle-after-warm** samples the worker once graphics are unloaded.
- **reloaded** repeats the handoff with the engine still in the tray.
- **idle-after-reloaded** samples the second unload, then the supervisor
  terminates its test worker and removes the temporary profile. A timeout
  also cleans up only the processes and directory belonging to this round.

The stopwatch starts immediately before process launch and stops when the
first popup UI pass appears in the debug log. It includes process creation,
handoff when applicable, logging and polling (5 ms sleeps, potentially longer
on Windows). It does not measure when the compositor presents pixels or
when a translation finishes. Fresh trials include profile creation and may
benefit from the OS file cache. Use many rounds before comparing medians.

Working set and private committed memory are snapshots of the worker only.
They exclude the PowerShell supervisor, transient sender and GPU allocations
outside the process. A production daemon would still consume memory between
requests. The observed idle bytes are an upper bound on what killing this
worker could reclaim, not a forecast of the daemon's footprint.

## Production constraints

The harness kills its own expendable worker after the final
`graphics unloaded; waiting in the tray` log entry. This would be unsafe for
real session state. Production needs a shutdown acknowledgement with a
generation number, cancellation if another request arrives, one owner of
the instance lock, history, settings, hotkeys and engine, and a bounded
transport for screenshots and streaming replies. The harness must never be
used as an autostart entry or a replacement for the desktop program.
