# Manual hardware matrix — toolkit 0.1.0 (ticket 15)

Run on this Windows machine (Windows 11 build 26300, Rust 1.100.1) against
the release build in `target/release/toolkit.exe` (85,192,192 bytes),
launched from a clean folder with no DLLs beside it and a throwaway
`APPDATA`, so nothing on the real profile was touched. Results are
**Done**, **Done (cited)**, or **Not run** with the precise reason. Nothing
below was inferred from unit tests dressed up as hardware proof.

| # | Item | Result | Evidence / reason |
|---|------|--------|-------------------|
| 1 | Physical double Ctrl+C opens the **Popup** over already-selected text; a single Ctrl+C still copies normally | **Not run — needs a human hand** | The Windows double-chord hook ignores injected keystrokes by design (`LLKHF_INJECTED`, src/win_double_chord.rs:56; spec.md:105), so the synthetic `SendInput` strokes used elsewhere in this ticket cannot exercise it. A person must press the real keys in a browser/Notepad. |
| 2 | Elevated-window no-op; lock screen behaviour | **Not run — documented limitation** | A non-elevated process cannot see elevated windows or the secure desktop (spec.md:105). The expected behaviour is a silent no-op; it was not exercised here. |
| 3 | **Loupe** over a fullscreen game | **Not run — documented limitation** | Fullscreen-exclusive and protected content may show black in the Loupe; this is a stated v1 limitation, not a bug (spec.md:96). No fullscreen game was run. |
| 4 | SAPI classic voice speaks; SAPI Online voice speaks | **Done** | Ignored live tests rerun in ticket 15 (see details below): both spoke through the machine’s speakers; this machine does enumerate an Online voice. |
| 5 | Online msedge-tts voice list + synthesis | **Done** | Same rerun: the online provider listed voices and synthesised + spoke a sentence with no account configured. |
| 6 | Emoji insert into the foreground app (Notepad class) | **Done (cited)** | Ticket 05 is resolved with its acceptance line ticked: “Enter inserts it into the active Windows app” (.scratch/desktop-toolkit-v1/issues/05-emoji-color-timer-modes.md). Not rerun in ticket 15. |
| 7 | OCR on a real screen **Capture** | **Done — pipeline live, quality poor on this capture** | One live attempt with the release exe: Ctrl+Alt+X opened the Capture overlay, a synthetic mouse drag (230,162 → 1114,594 on a 1920x1080 screen over a dark browser page) produced the **Popup**, clicking **OCR** opened the Action result window. The OCR text returned was fragmentary — only “06817”, “versions”, “/ card” (tokens matching chips inside the dragged region); most text in the region was not returned. The end-to-end path works on a real capture; read quality on small light-on-dark browser text was weak. Screenshots were taken for verification and kept outside the repo. |
| 8 | Tray icon visible on Windows after affc2bb | **Not run — needs the user’s eyes** | Programmatic partial evidence only: in both latency and OCR runs the release exe owned a window of class `SlintSystemTrayWindow`, but whether the icon is actually visible in the notification area cannot be read through the window APIs used here. A human must confirm the icon is showing. |
| 9 | GNOME/KDE portal dialog, tray and Capture | **Not run — no Linux desktop exists here** | This machine has no WSL2, Docker or Linux desktop (AGENTS.md, Linux section). The CI AppImage job is prepared and YAML-validated but has not executed. Needs a real Linux machine (or a first CI run plus manual checks there). |
| 10 | **Clipboard** listener live (copies appear in the Bar list) | **Done (cited)** | Ticket 12 is resolved (.scratch/desktop-toolkit-v1/issues/12-clipboard-captures-lists.md). Not rerun in ticket 15; its ignored test deliberately clobbers the real clipboard and was left alone. |
| 11 | Ctrl+C C over an elevated window stays silent | **Not run** | Needs an elevated window and a physical double chord (see rows 1–2). Documented out of scope for a non-elevated process (spec.md:105). |
| 12 | Windows MSI extraction installs the right files | **Done** | `msiexec /a` (exit 0) into a temp folder: `LocalAppData\Programs\Toolkit\toolkit.exe` at 85,192,192 bytes, matching the release exe; no DLLs extracted. Temp folder deleted afterwards; no registered install was performed on this machine. |
| 13 | Clean-account MSI install/uninstall; AppImage runs on Ubuntu/Fedora/Arch | **Not run** | Row 12 proves file layout only. A clean-account install cycle and a real AppImage run need machines this ticket does not have. |

**Linux Clipboard (rows 9–10 correction).** Row 10's live listener result
is Windows-only. On Linux nothing monitors the Clipboard: KDE's
data-control protocol and X11 selection monitoring are not implemented,
and ashpd's Clipboard portal needs a RemoteDesktop/InputCapture session
this app does not hold, so monitoring reports unavailable on every Linux
desktop (GNOME, KDE and others alike) and the Bar shows the unavailable
notice instead of a Clipboard list. The copy-first Popup read on Linux is
a one-off Clipboard read, not monitoring. Rows 9–10 must not be read as
claiming Linux Clipboard support.

## Speech rerun details (rows 4–5)

`cargo nextest run --run-ignored only` over the three live speech tests
in src/speech.rs, exit 0, “3 tests run: 3 passed, 296 skipped”:

- `sapi_speaks_a_short_sentence` — PASS (8.117 s)
- `sapi_speaks_an_online_voice` — PASS (4.925 s); requires an “Online” voice in the SAPI list, which this machine has
- `online_lists_voices_and_speaks` — PASS (5.516 s); msedge-tts voice list + synthesis + playback over the network

These play audio through the default output device; “pass” means the
provider calls returned Ok on this machine, consistent with ticket 11’s
recorded proof.

## Method notes for the automated rows

- Latency and OCR runs launched the release exe copied alone into a temp
  folder (no `onnxruntime.dll`, no `DirectML.dll` beside it) with
  `APPDATA` pointed at a throwaway folder; only the launched leaf PID was
  killed afterwards. Warm **Bar** latency (row 7 method, ticket 15 step 4):
  median 17.3 ms hotkey-to-foreground over 7 runs (range 7.3–23.1 ms)
  against the 150 ms target — see packaging/RELEASE_NOTES.md.
