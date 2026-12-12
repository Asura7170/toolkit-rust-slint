# Toolkit 0.1.0 — release notes (ticket 15)

First release of the resident desktop toolkit: the **Bar** (Alt+Space),
the **Popup** with **Actions** over selected text and **Captures**, OCR
(PP-OCRv6 small model bundled), **Clipboard** and **Capture** lists in the
Bar, **Favorites**/**Recents**, **Timer**, emoji and colour modes, and
speech through the selected voice. The interface is English. The code is
MIT (see LICENSE); the bundled OCR models and ONNX Runtime are Apache-2.0.

## Unsigned builds

v1 ships **unsigned** on Windows. SmartScreen and antivirus products may
warn about the installer and about the keyboard hook behind Ctrl+C C.
Free code signing through SignPath Foundation is a planned future step,
not part of this release.

## Windows

- Installs per user (no administrator rights needed) into
  `%LOCALAPPDATA%\Programs\Toolkit` and registers autostart for the
  signed-in user (the `Run` key). The installer contains the single
  executable; no `onnxruntime.dll` ships beside it — the release exe was
  run from an empty folder for the measurements below and worked,
  including the OCR path.
- Speech defaults to the Microsoft SAPI voices installed on the machine,
  including Online (Natural) voices when Windows provides them.

## Linux — reduced surface, in plain language

Wayland deliberately does not expose what Windows exposes, so on Linux
some things work differently. The toolkit says so in the UI instead of
failing silently:

- Shortcuts and screen Capture go through the desktop’s own permission
  dialogs (the XDG portals); the desktop may ask you to confirm.
- The cursor-following **Loupe** does not exist on Linux in v1; the
  standalone Loupe is a Windows feature too.
- Text you already selected cannot be read before you copy it, so the
  **Popup** works copy-first: copy the text, then act on it.
- There is no background **Clipboard** feed, so the Clipboard list in the
  Bar shows a notice instead of entries on Linux.
- The **Bar** cannot be pinned to an absolute screen position by the app.
- Emoji chosen in the Bar is copied to the Clipboard on Linux (on Windows
  it is inserted into the app you were using).
- **Recents** on Linux lists only what you opened from the Bar, because
  the desktop does not report your other windows.
- The tray icon uses StatusNotifierItem: native on KDE; on GNOME it
  needs the AppIndicator extension, and the toolkit says so when no
  watcher is present.
- Speech uses the online Edge voices (no account needed), falling back to
  a locally installed system voice when one exists.

The Linux package is an AppImage built by CI on an Ubuntu 22.04 baseline.
It has been YAML-validated but not yet executed on a runner or a real
Linux desktop at the time of writing — see packaging/MANUAL_MATRIX.md.

## Measured numbers (this machine, Windows 11 build 26300)

- Release executable: **85,192,192 bytes (81.25 MiB)** — one file; the
  bundled OCR models and ONNX Runtime are inside it. (`target/release`
  also holds an 18,527,776-byte `DirectML.dll` from the ort build; it is
  **not** shipped in the MSI and the exe ran without it.)
- Windows MSI: **46,850,048 bytes (44.68 MiB)** — verified by
  administrative extraction (`msiexec /a`, exit 0): the exe lands in
  `LocalAppData\Programs\Toolkit\toolkit.exe` at the same
  85,192,192 bytes, with no DLLs. A full install/uninstall cycle on a
  clean account was not run (see matrix row 13).
- `cargo bloat --release` (rebuilds with debuginfo for attribution):
  `.text` is 34.4 MiB of the 81.3 MiB file; the largest single symbol
  is ~91 KiB (generated Slint Settings code), followed by oar_ocr and
  font/SVG crates — no single crate dominates.
- Warm **Bar** open latency (hotkey Alt+Space via `SendInput` to the Bar
  window becoming visible and foreground; 2 warm-ups, then 7 timed runs,
  median): **17.3 ms** to foreground (visible median 15.4 ms; fg range
  7.3–23.1 ms) against the 150 ms target.
- `cargo deny check`: **pass** — “advisories ok, bans ok, licenses ok,
  sources ok” (exit 0), with 46 duplicate-version warnings. Seven
  *unmaintained* (not vulnerable) advisories are ignored by RUSTSEC id
  with reasons in deny.toml; no vulnerability advisory is suppressed.
  GPL-3.0-only is not allowed anywhere: the Slint crates are used under
  their royalty-free licence branches.

## Known limitations (see packaging/MANUAL_MATRIX.md for the full matrix)

- Double Ctrl+C needs a physical keyboard; synthetic keystrokes are
  ignored by design.
- Over elevated windows and on the lock screen the toolkit is a silent
  no-op (it is not an elevated process).
- The Loupe may show black over fullscreen-exclusive or protected
  content.
- OCR on one live dark-browser capture returned only fragments
  (“06817”, “versions”, “/ card”) — the path works end to end, quality on
  small light-on-dark text needs improvement.
- Items marked “Not run” in the matrix (physical double Ctrl+C, tray icon
  visibility, GNOME/KDE flows, clean-account install) still need a human
  or a real Linux machine; they are listed there without decoration.
