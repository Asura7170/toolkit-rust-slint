# Desktop Toolkit v1

Status: ready-for-agent

## Problem Statement

Desktop users forget names: program names, file names, where a download landed, what they copied a minute ago. Every tool that makes them type a name, browse a folder tree or take several steps loses them. At the same time, the useful operations on text already on screen (translate this, summarize that, read it aloud, pull the text out of an image) are scattered across apps, and none of them is reachable in two steps from anywhere.

Windows exposes the selection being made, a magnification surface, SAPI voices and a rich shell; Linux/Wayland deliberately exposes almost none of that to a background app. A single first release must therefore be one resident toolkit that behaves the same where the platform allows it, degrades explicitly where it does not, and never asks the user to remember anything.

## Solution

A lightweight, always-resident desktop toolkit for Windows and Linux, written in Rust with Slint, free and non-commercial, installed from a small MSI on Windows and an AppImage on Linux. Everything is reached in at most two steps.

The **Bar** is the search window: it opens with a hotkey at the top centre of the screen, lists **Favorites**, **Recents** and fresh downloads with nothing typed, and accepts typed input for the tools that need it (ask the LLM, calculator, emoji and symbol search, color lookup, **Timer**) and list navigation for **Clipboard** and **Capture** entries. A keyword typed as the first token followed by a space switches it into a single mode with no global mixing.

The **Popup** is a different surface: a row of **Actions** shown when a text selection ends or a **Capture** is delimited. **Actions** carry an icon and an LLM instruction (summarize, translate, and user-defined ones), plus **Listen** for text-to-speech. On Windows the **Loupe** magnifies the area under the cursor during a drag selection, and only when selectable text is actually there; the same **Loupe** can be toggled on its own at fixed 3x. Text that was already selected is handled by a hotkey, including Ctrl+C C double-chord on Windows.

**Capture** grabs a delimited screen area for OCR (PP-OCRv6, small model bundled, tiny and medium downloadable in Settings), translation, image copy or listening. Speech defaults to Microsoft SAPI voices on Windows and to online Edge Read Aloud voices via the msedge-tts crate elsewhere, with a local system voice as fallback. The **Clipboard** keeps the last 20 copies and 10 **Captures** in memory only. All hotkeys are configurable; the interface is English only; the code ships under MIT.

## User Stories

1. As a Windows or Linux user, I want to open and close the Bar with one configurable hotkey (Alt+Space by default), so that every tool is one step away
2. As a user, I want the Bar to appear at the top centre of the screen on Windows and to appear within about 150 ms when warm, so that it feels instant
3. As a user, I want the Bar to hide on Escape or when it loses focus, so that a missed interaction never leaves a window behind
4. As a user, I want an empty Bar to already list my Favorites, Recents and recently downloaded files, so that I can open the last thing without remembering its name
5. As a user, I want to type a program name in the Bar and open it with Enter, so that typing is a fallback rather than a requirement
6. As a user, I want to type a Favorite name such as a saved YouTube entry, so that my saved sites and programs open without hunting through folders
7. As a user, I want downloaded files to appear in Recents without the toolkit moving or copying them, so that a fresh download opens in one click
8. As a user, I want to ask the LLM a question from the Bar and read the answer in place, so that asking is one step and does not break my flow
9. As a user, I want Enter to run the selected row, with Ask AI first unless the text exactly starts a program or Favorite name or is a color, a duration, a math expression or an emoji, so that the obvious result is already selected
10. As a user, I want a keyword followed by a space to switch the Bar into one mode, so that each typed tool stays predictable and unmixed with global results
11. As a user, I want the calculator mode (1 + space by default) to evaluate the expression I type, so that a sum is at most two steps
12. As a user, I want the emoji mode (e + space by default) to find emojis and symbols by their English name or keyword, so that I never browse a grid
13. As a user, I want Enter on an emoji to insert it into the app I was using on Windows and to copy it on Linux, so that the result lands where I need it
14. As a user, I want the color mode (c + space by default) to find colors by English name or by hex value, so that I can look a color up by how I know it
15. As a user, I want the color picker to magnify the screen area near the cursor and copy the picked color as HEX on click, so that sampling a color is one step
16. As a user, I want the timer mode (t + space by default) to accept a duration such as 5m or 5h followed by Enter, so that starting a countdown takes no extra steps
17. As a user, I want a finished timer to alert me on screen, so that I notice it without watching the clock
18. As a user, I want the Clipboard mode (p + space by default) to list recent copies so I can navigate it with the keyboard, so that an older copy is reachable by sight rather than by memory
19. As a user, I want selecting a Clipboard entry to copy it again, so that reusing a copy is one step
20. As a user, I want the Capture mode (x + space by default) to list recent Captures, so that I can reuse the last area I captured
21. As a Windows user, I want a Loupe to follow the cursor and magnify the area while I drag a text selection, so that I can see exactly what I am selecting
22. As a Windows user, I want the Loupe to appear only when selectable text is under the cursor, so that it never appears while dragging files or playing
23. As a Windows user, I want the Popup to appear when I finish selecting text in Selection mode, so that actions are available without a second shortcut
24. As a user, I want the Popup to offer Actions such as Summarize and Translate plus Listen, so that the common operations are visible at the end of a selection
25. As a user, I want to create a new Action in two steps by choosing an icon and writing its instruction, so that custom LLM operations are easy to add
26. As a user, I want Action icons to come from a built-in set or from my own SVG files, so that my actions look the way I want
27. As a user, I want to edit or delete Actions in Settings, so that the Popup stays clean
28. As a user with already-selected text in any app, I want a configurable hotkey to open the Popup for that text, so that selection made outside Selection mode still works
29. As a Windows user, I want Ctrl+C C to open the Popup for the selected text while a single Ctrl+C still copies normally, so that the double chord adds power without breaking copy
30. As a Windows user, I want a second identical chord to count only inside a configurable window (200 to 500 ms, 300 ms by default) with a hold cap, so that a slow deliberate second copy is not stolen
31. As a user, I want a standalone Loupe I can toggle with one hotkey at fixed 3x magnification, turned off by Escape or the same key, so that small on-screen text can be read on demand
32. As a Windows user, I want to delimit a Capture area myself and then choose OCR, Translate, Copy image or Listen, so that the result of a Capture is one step away
33. As a Linux user, I want the desktop's own Capture selection to be used, so that Captures work inside the Wayland security model
34. As a user, I want OCR text to be readable Spanish and English, with the small PP-OCRv6 model bundled as the default, so that accuracy is good without any setup
35. As a user, I want to download the tiny or medium OCR models from Settings and switch between them, so that I can trade size for accuracy without reinstalling
36. As a user, I want a Capture's OCR result to flow into the same Actions and Listen as selected text, so that screen text and selected text behave the same
37. As a user, I want the Listen action to read selected or OCR text aloud, so that reading is available from both the Popup and the Capture result
38. As a Windows user, I want Microsoft SAPI voices (including Online voices when Windows provides them) to be the default speech, so that speech works offline with no account and no extra weight
39. As a Linux user, I want online voices through the Edge Read Aloud protocol with no account, so that good voices work without installing a local engine
40. As a Linux user, I want a local system voice to be used when one is installed and the online service is unavailable, and a clear notice when neither exists, so that failure is never silent
41. As a user, I want to configure the LLM endpoint URL, model and API key once in Settings, so that setup happens a single time
42. As a user, I want a Test button that sends one short hello to the endpoint, so that I can tell a URL problem from a key problem
43. As a user, I want an Action result shown in a small window with Copy, Listen and Replace, where Replace is offered only when replacing the original selection is possible, so that applying a result is safe
44. As a user, I want every global hotkey to be configurable in Settings, so that bindings never fight with my other apps or games
45. As a Linux user, I want to be able to press a dedicated hotkey twice within the window as a double binding, so that double bindings exist where the desktop allows them
46. As a user, I want Clipboard entries (20 by default) and Captures (10 by default), kept only in memory and never written to disk, with both limits adjustable in Settings, so that the toolkit stays light and private
47. As a user, I want sensitive clipboard content and password fields to be skipped, so that passwords are never captured by the toolkit
48. As a user, I want partial browser downloads to be ignored until the real file exists, so that Recents never shows a half-downloaded file
49. As a Windows user, I want Recents to include programs I switched to, tracked only in memory, so that the last app is reachable without opening it from the Bar first
50. As a Linux user, I want Recents to list only items opened from the Bar, because the desktop does not expose my other windows, so that the list is honest about what it knows
51. As a Linux GNOME user, I want unsupported capabilities (cursor-following Loupe, selection read before copying, Clipboard monitoring, absolute Bar placement) to be shown as unavailable instead of failing silently, so that I am never left guessing
52. As a user, I want the toolkit to start with my session and live in the tray, so that hotkeys work from the first moment
53. As a user, I want the whole interface in English, so that every label is consistent
54. As a user, I want the smallest practical installer, with model weight following the bundled OCR model, so that downloading the toolkit stays cheap
55. As a maintainer, I want the environment prepared and verified before any feature code is written, so that implementation starts from proven tools instead of surprises

## Implementation Decisions

- Phase 0, environment gate (before any feature code): install and configure the Slint MCP server for OpenCode and verify it answers; inventory the globally installed Cargo tools, judge which are useful for this project, and record each useful one in the repo agent instructions with version, purpose and when the agent must use it; smoke-test every recorded tool (version output, help, or a minimal run) and note pass or fail; only then start implementation. The Linux build environment (container, CI or local) is decided and recorded in the same phase. No feature code exists until this gate passes.
- One resident process, tray-resident, auto-started at session login, holding all state in memory. The Bar must feel warm-instant (target under 150 ms from hotkey to visible) because the process is already running.
- Glossary discipline: Bar, Popup, Action, Capture, Favorite, Recents, Loupe, Selection mode, Clipboard and Timer are used exactly as defined; synonyms listed as avoid terms are never used for these concepts.
- The Bar and the Popup are separate surfaces and are never conflated. The Bar is for typed input and lists; the Popup is the row of Actions at the end of a selection or a Capture.
- Bar presentation follows the researched reference behaviour: about 580 px wide, five result rows visible then scroll, icon plus title plus subtitle per row, hidden on Escape or focus loss. On Wayland the compositor decides placement; the UI must never promise top-centre there.
- Query routing: the first whitespace-delimited token, matched exactly, followed by a space activates that mode and suppresses global results entirely. Defaults: 1 for calculator, e for emoji, c for color, p for Clipboard, t for Timer, x for Capture. All keywords are configurable.
- Default selection rule: Enter runs the selected row. The Ask-AI row is first unless the query is the start of a program or Favorite name, or parses as a color, a duration, a math expression or an emoji name; those specific results then lead. The Ask-AI row is always present. Ranking otherwise favours the most-used items.
- Empty query shows Favorites, Recents and recent downloads. Downloads are observed in the Downloads folder (ignoring partial-download artifacts until the final file is stable) and are shown, never moved or copied by the toolkit.
- Programs come from the platform inventory (Start Menu, App Paths and packaged apps on Windows; .desktop entries on Linux) with platform icons. Favorites are user-saved websites or programs opened by typing their name.
- Recents on Windows also tracks foreground-window switches in memory only, never persisted. On Linux, Recents contains only items opened from the Bar.
- Actions are data-driven: each has a name, an icon (built-in set or a user-supplied SVG file) and an instruction text. Creating one is two steps (choose icon, write instruction); editing and deleting happen in Settings. Shipped defaults include Listen, Summarize and Translate.
- The LLM client speaks the OpenAI-compatible chat API. Settings holds the endpoint URL, the model name and the API key, configured once; the key lives in the OS credential store, never in a plain settings file. A Test action sends one short greeting and reports success or the failure kind. No provider or model is bundled by default.
- An Action result opens in a small window with Copy, Listen and Replace. Replace is offered only when the original selection can still be safely replaced in the foreground app; otherwise it is absent, not disabled-looking.
- Selection acquisition on Windows, in order: UI Automation TextPattern on the focused or pointed element; classic edit-control messages for legacy controls; simulated Ctrl+C plus clipboard read and restore as a last resort. Password fields are never read. The simulated copy is never attempted in terminals, never when files are the clipboard payload, and it restores the prior clipboard content. Linux: the hotkey reads the selection where the desktop permits it (KDE data-control, X11 primary selection) and on GNOME the documented flow is copy first (Ctrl+C) then the hotkey; no simulated-copy injection is used on GNOME.
- The Popup also appears automatically at the end of a drag in Selection mode on Windows when the toolkit itself is driving the selection. On Linux there is no equivalent automatic Popup in v1.
- The Loupe on Windows uses the Magnification API, follows the cursor during a drag, and appears only when selectable text is confirmed under the cursor; it excludes the toolkit's own windows. The standalone Loupe is a toggle at fixed 3x, dismissed by Escape or the same hotkey. Fullscreen-exclusive and protected content may show black; this is a stated limitation, not a bug to chase in v1. There is no cursor-following Loupe on Linux in v1.
- Capture on Windows uses a toolkit selection surface over a captured desktop image. On Linux the desktop's own interactive area selection (Screenshot portal) is used and its returned image is the Capture. Either way the Capture ends in the Popup with OCR, Translate, Copy image and Listen.
- OCR runs PP-OCRv6 through oar-ocr on a statically linked ONNX Runtime, using the official PaddlePaddle ONNX models. The small pair is bundled (about 84 percent Latin-script accuracy in the published benchmark, versus about 64 percent for tiny and 88 percent for medium). Tiny and medium are downloaded from Settings from the upstream registry into the user cache with SHA-256 verification; the project hosts no model CDN. The installer budget follows from this choice and stays secondary to model weight.
- Speech providers: Windows default is SAPI through the windows crate, covering classic voices and Online voices when Windows enumerates them (verified on the reference machine: an Online voice synthesized through the same SAPI interface). The online provider is msedge-tts (pinned version, constants centralised) for Linux and optionally Windows; it needs no account. Linux local fallback speaks through Speech Dispatcher when a system engine is installed. Provider order is explicit in Settings; if no provider can speak, the user sees a notice. Long texts are split before synthesis and each call is wrapped in an app-level timeout with one retry, because the crate exposes neither.
- The Translator-token route used by the user's browser extension is explicitly not used: it depends on an extracted Microsoft app secret and is unauthorized use, not a grey area.
- Clipboard monitoring uses the platform listener (AddClipboardFormatListener on Windows; data-control on KDE/Wayland and X11 selections where available). Content marked sensitive by its producer, and content the toolkit itself writes temporarily, is skipped. GNOME/Wayland monitoring is unavailable in v1 and is reported as such. Caps default to 20 copies and 10 Captures, in memory only, adjustable in Settings; nothing is persisted.
- Color tools: the picker reuses the magnified area near the cursor and copies HEX only in v1. The Bar color mode finds colors by English name or hex value. RGB output is out of scope for v1.
- Timer durations are parsed from typed input such as 5m and 5h; on expiry the toolkit alerts on screen. Emoji and symbol search uses English names and keywords from a bundled Unicode/CLDR-derived dataset. Calculator evaluates typed arithmetic expressions.
- Insert behaviour: on Windows, emoji and replacement text are inserted into the foreground app (unicode input for short text, clipboard paste for long text). On Linux, Enter copies to the clipboard and the user pastes; no remote-control permission is requested.
- Hotkeys: every global binding is configurable. Windows single chords use RegisterHotKey. Double chords use a dedicated-thread WH_KEYBOARD_LL hook whose callback only runs a pre-allocated tap state machine: a tap is key-down to key-up with no other key in between and a hold under 500 ms; the second matching chord inside the configurable window (default 300 ms, range 200-500 ms) is the only event swallowed. Auto-repeat never counts (no key-up seen). Matching is by virtual key/scan code, injected events are ignored, and nothing about the key stream is logged or stored. A watchdog reinstalls the hook if input stops arriving, because Windows removes timed-out hooks silently. Defaults: Ctrl+C C opens the Popup on the fresh copy, while single Ctrl+C still copies. Elevated windows, the lock screen and secure desktop are out of scope for a non-elevated process. Linux/Wayland binds one chord through the GlobalShortcuts portal with the user-confirmation dialog; double-press is offered only for a dedicated chord by counting two portal activations inside the window, and Ctrl+C is never bound globally.
- The user is warned on first use and in Settings that the double-chord hook observes keystrokes, that some antivirus products may flag it, and that code signing (free SignPath Foundation signing for the open-source release) is the mitigation; v1 may ship unsigned with the platform warning accepted.
- Packaging: Windows ships a minimal MSI with autostart registration. Linux ships an AppImage plus an installed .desktop entry (required so portals can identify the app) and an autostart entry; the tray uses StatusNotifierItem, which works natively on KDE and needs the AppIndicator extension on GNOME, and the toolkit says so when no watcher exists.
- Performance and size are measured, not asserted: Bar open latency and installer size are recorded for each release candidate on the reference machines. The resident set stays small; no telemetry, no update checks in background paths.

## Testing Decisions

- Good tests assert external behaviour through public surfaces: hotkey in, Bar query, Popup action, visible result. Platform specifics sit behind adapters so the same behavioural tests run with fakes on any machine.
- Highest seam (the one main seam): an end-to-end harness that drives the resident process through its real public surface (injected hotkey events, Bar text input, Popup clicks, Settings changes) against fake LLM, fake speech, fake OCR models and a fake clipboard/selection provider. Almost all behaviour is covered here.
- Adapter contract tests per platform, lower and narrower: Windows selection reading across a fixed app matrix (Chromium browsers, Office, classic Notepad/edit controls, a terminal, Firefox as the expected-gap case, a password field that must read nothing), Magnification on/off states, the double-chord state machine, clipboard listener, downloads watcher. Linux: portal registration and activation on GNOME and KDE, .desktop discovery, tray watcher absence handling.
- Pure-logic units with injected time: query routing and the default-selection rule, keyword parsing, calculator expressions, duration parsing, color parsing, tap-state-machine edges (hold cap, window edges, auto-repeat, injected events), Clipboard and Capture caps with eviction, partial-download filtering, provider fallback order.
- Manual hardware matrix per release (cannot be automated honestly in v1): double Ctrl+C in a browser and Notepad, no-op over an elevated window, Loupe over a fullscreen game window, OCR on real Spanish and English captures including accented text, SAPI classic versus Online voice, msedge-tts voice list and synthesis, GNOME portal dialog flow, KDE data-control selection.
- Prior art: none; this is a greenfield repo. The first tests establish the pattern, and every seam above is new by necessity, kept to the single end-to-end seam plus thin adapter contracts.

## Out of Scope

- macOS and any mobile platform.
- On Linux/GNOME in v1: cursor-following Loupe, reading a selection without a prior copy, Clipboard monitoring, a toolkit-drawn Capture selection surface, and absolute Bar placement. On Linux/KDE some of these partially work and are used opportunistically, but GNOME behaviour defines the minimum promise.
- Windows: elevated-window and secure-desktop coverage, guaranteed Loupe over fullscreen-exclusive or protected content, and any UIAccess elevation scheme.
- Guaranteed selection reading in apps that do not expose it (Firefox, Java, Qt toolkits, games, CAD): best effort via the documented fallbacks on Windows, absent Loupe there.
- Triple-tap or multi-chord sequence bindings; two taps per binding at most, and a binding is either single or double, never both.
- Color formats other than HEX; a standalone color eyedropper window beyond the picker behaviour.
- Persisting Clipboard entries, Captures or Recents to disk, and any sync or cloud feature.
- A plugin system, user workflows/automation, window-thumbnail switching, and repeated-text snippet buttons (considered and not selected).
- Non-English interface localisation in v1 (strings are centralised for later) and non-English emoji/color search data.
- Hosting OCR models on project infrastructure; models come from the upstream registry.
- The browser extension's Translator-token speech route.

## Further Notes

- Three researched facts shaped this spec and are worth recording as ADRs separately: (1) Windows and Linux ship together in v1 with an explicitly reduced Linux surface, because Wayland does not permit the Windows interaction model; (2) OCR uses ONNX Runtime with official models bundled small, accepting roughly double the MNN payload for official weights, turnkey downloads and active maintenance; (3) double-chord hotkeys are a Windows-only hook feature, with Linux limited to single chords plus counted double-press of a dedicated chord.
- Known fragilities carried knowingly: the Edge Read Aloud protocol is unofficial and has broken repeatedly (2024, August 2025, October 2026); msedge-tts at the pinned version had live CI evidence after the last break, but a future break is expected and the fallback chain plus centralised constants are the mitigation. oar-ocr is pre-1.0 and pins a release-candidate ort; upgrades are deliberate, never automatic. The statically linked ONNX Runtime prebuilt targets x86-64-v3 CPUs and its Linux libc++ requirement must be confirmed during the Phase 0 build.
- The reference behaviour for the Bar was researched from Flow Launcher (MIT); the toolkit models its behaviour and does not vendor its code.
- Superseded during design, recorded so they are not re-litigated: tiny OCR as the bundled default (replaced by small on published Latin-script accuracy), 50-item Clipboard/Capture caps (replaced by 20/10 memory-only defaults, adjustable), and a single Bar concept covering both surfaces (split into Bar and Popup).
- Success measures for v1: Bar opens warm in under 150 ms, installer is the smallest that still bundles the small OCR models and runtime, OCR reads ordinary Spanish/English screen text well enough that the Popup actions are useful, Ctrl+C C works in mainstream Windows apps without ever breaking plain Ctrl+C, and every Linux limitation is visible in the UI rather than silent.
