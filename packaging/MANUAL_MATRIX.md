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
  against the 150 ms target - see packaging/RELEASE_NOTES.md.
---

## Selection Popup manual sweep (ticket 07) - 2026-12-12

Run against a debug build of feat/selection-popup-loupe at 7526cb0
(target/debug/toolkit.exe from the main checkout), on Windows 11 build
26300, single display DISPLAY1 at 1920x1080, driving real Edge, Notepad,
Windows Terminal and VLC windows with synthetic SendInput and mouse-event
input. Evidence screenshots are numbered files kept outside the repo in
%TEMP%/opencode/popup-07-shots/. Latency is selection settle to Popup
visible. Normal appearances landed within about 110 ms against the
150 ms budget; most mouse releases measured about 30 ms.

| # | Item | Result | Evidence / reason |
|---|------|--------|-------------------|
| 1 | Browser mouse selection (Edge, local test page) | **Pass** | Popup about 33 ms after release, anchored at the end of the selection (780,253,1236,325); Escape closes it, click outside closes it, re-selecting re-anchors it, and keyboard focus stayed in Edge (Ctrl+F opened the Edge find bar while the Popup was open). Clicking Translate opened the Action result anchored at the same rect with the not-configured explanation (02, 03, 05, 06, 07). |
| 2 | Editor mouse, keyboard and double-click selection (Notepad) | **Pass** | Mouse about 32 ms, keyboard Shift+arrows about 109 ms after Shift release, double-click on a word immediate, all anchored at the selection end; while re-selecting with the Popup open, the Popup hid at press-down and re-anchored on release, never mid-drag (09, 10, 11, 12, 13, 14). |
| 3 | Password field (Edge password input) | **Pass** | Drag and Ctrl+A over the password field never raised the Popup; normal text immediately afterwards did (23, 24, 25). |
| 4 | Toolkit own windows (Bar, Settings) | **Pass** | Typing, Ctrl+A and drags in the Bar and in a Settings field never raised the Popup (26-29, 36-38). |
| 5 | Master toggle off/on | **Pass** | Toggle off (auto_popup_enabled=false in settings.conf) suppressed mouse and keyboard Popups in Notepad; toggled back on, the Popup returned; left on at the end (41, 42, 45). |
| 6 | Terminal (Windows Terminal, PowerShell) | **Pass** | SendInput drag selected text and the Popup anchored at the selection end; release-to-Popup measured 32 ms (53, 72). |
| 7 | Dragged video-player window and video surface (VLC) | **Pass** | Moving the VLC window and dragging over its video surface raised no Popup (56, 57). |
| 8 | Fullscreen app in front (Edge F11, 0,0,1920,1080) | **Pass inside fullscreen** | Mouse, keyboard and double-click selections inside fullscreen produced total silence - no Popup, no Action result (60, 61, 62). Exiting fullscreen is covered by row 14. |
| 9 | Loupe in Selection mode (Ctrl+Alt+Q) | **Pass** | Mid-drag the Loupe sat centred on the cursor with a thin border and no stray lines; hovering without dragging showed no Loupe, and on release the Loupe hid and the Popup appeared (66, 67, 68, 69, 70). |
| 10 | Direct shortcut Ctrl+C+C | **Not run - needs a human hand** | The chord hook ignores injected keystrokes by design (LLKHF_INJECTED in src/win_double_chord.rs and the TapMachine guard in src/double_chord.rs), so synthetic strokes cannot exercise it. Synthetic identical double copies copied the text and produced no Action result (46), and different fragments with the toggle off also produced none (43); both are inconclusive by design, not a pass. A person must press the physical keys. |
| 11 | Multi-monitor placement | **Not run - one display** | This machine has a single monitor (DISPLAY1 1920x1080); flip and work-area clamping on a second display were not exercised. |
| 12 | Elevated application and secure desktop | **Not run - documented limitation** | A non-elevated process cannot see elevated windows or the secure desktop; the expected silent no-op was not exercised and no UAC prompt was forced. |
| 13 | Escape with no Popup open, then a new selection | **Fail - ticket 08** | 3/3 trials: Escape while no Popup was open, then a mouse or double-click selection made the Popup appear and self-dismiss within about 45-60 ms; without a preceding Escape it stayed up beyond 1.5 s (15, 16, 17). Cause: src/lib.rs:1487 short-circuits escape_pressed() while the Popup is hidden, so the GetAsyncKeyState low-bit in src/win_selection.rs survives to dismiss the next Popup. |
| 14 | Popup returns for a selection that already existed | **Fail - ticket 09** | Closing an Action result with its X made the Popup reappear about 200 ms later with no new selection (transitions 5 ms hidden, 200 ms visible; 64, 65). The same resurrection was seen on returning to a window with an old selection and on exiting fullscreen for a word double-clicked during fullscreen (63). |
| 15 | Idle cost with the toggle on | **Pass (measured)** | 10 s untouched idle: CPU delta 0.328 s, 3.3% of one core (0.27% of 12 cores total), debug build; working set 84.1 MB, private 20.8 MB (71). No runaway polling; release-build cost may differ. |
| 16 | Tray Quit shutdown | **Pass, with an observation** | The tray icon showed tooltip Toolkit in the overflow (94). Synthetic right-clicks (SendInput and mouse-event, including a held right button) did not open the Slint tray menu (95-99); the Apps key after focusing the icon via UI Automation opened Settings/Quit (113) and Quit terminated the process (114). Observation only: this may be an injected-input artifact of the Slint tray host, so a physical mouse right-click remains unverified. |

Method and cleanup notes:

- Password trials 18-21 hit the wrong Edge tab and were discarded;
  the row above uses the redone trials 23-25.
- Selection detection never simulated a copy: the Clipboard was
  unchanged by selections throughout the sweep. The only Clipboard
  writes were the chord attempts in row 10, which used the user's own
  Ctrl+C; the pre-session value (YouTube Dubbing - Local) was restored
  afterwards.
- Test windows were closed without saving (the Notepad test file on
  disk is untouched), the VLC and test-terminal windows were closed,
  the Edge test window was minimised again, settings.conf was left
  with auto_popup_enabled=true and calculator=1, and the toolkit was
  exited via tray Quit. No slint-viewer process was touched.
