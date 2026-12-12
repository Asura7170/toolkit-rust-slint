# Selection Popup

Status: ready-for-agent

## Problem Statement

Today, acting on text that is already selected on screen takes an unnecessary intermediate step. The user must either press a hotkey that merely opens the **Popup**, or copy the text twice so the double-copy chord opens the **Popup** for them. The **Popup** is treated as the destination, when in fact it is only a means: the user wants a configured **Action** (translate, summarize, listen) applied to the selected text, in at most two steps, from anywhere.

That friction shows up in daily use. Someone translating a sentence in a browser must leave the flow to summon a bar; someone who copies two different fragments in quick succession gets a **Popup** they did not ask for; a drag that merely moves a window can feel indistinguishable from a text selection; and over a game or a video player, any on-screen interruption is unacceptable. The selection itself — the most basic gesture in the toolkit — should be enough: finish selecting, and the choices are right there; or press the one configured chord and the chosen **Action** runs immediately.

## Solution

The **Popup** becomes automatic and permanent. When a text selection ends — mouse released after dragging, keyboard selection settled, or a word picked by double-click — a horizontal row of **Action** buttons (icon plus short label) appears next to the selection, within about 150 ms, without any copy being made and without stealing keyboard focus. Clicking a button runs that **Action** on the selected text. The **Popup** never appears mid-drag, over the toolkit's own windows, in password fields, or while a fullscreen app is in front.

Alongside the bar, one configured chord — Ctrl+C+C by default — becomes a **Direct shortcut**: copy twice and the configured **Action** (Translate by default) runs immediately, with no bar at all. It only fires when both copies are identical within the time window, so ordinary back-to-back copying never triggers it. Both paths are governed by one Settings toggle, on by default, and neither path ever writes to the **Clipboard**: selection detection is read-only.

The flow ends at a result, not at the click. LLM-backed **Actions** open the result window anchored where the **Popup** was, with the existing copy/replace/listen affordances; every failure (not configured, endpoint unreachable, voice unavailable) is explained in plain language instead of hanging. The old hotkey that only opened the **Popup** for already-selected text is removed: no shortcut in the toolkit opens the **Popup** anymore — shortcuts execute **Actions**, and the **Popup** appears by itself.

## User Stories

1. As a desktop user, I want the **Popup** to appear by itself when I finish selecting text with the mouse, so that my **Actions** are one click away with no extra step
2. As a desktop user, I want the **Popup** to appear when I finish selecting text with the keyboard, so that keyboard-only selection works the same way
3. As a desktop user, I want a double-clicked word to raise the **Popup** immediately, so that single-word lookups are instant
4. As a desktop user, I want the **Popup** visible within about 150 ms of my selection settling, so that it feels like part of the selection gesture
5. As a desktop user, I want the **Popup** to never appear while I am still dragging, so that it never obstructs the selection in progress
6. As a desktop user, I want the **Popup** to appear only for a real, non-empty text selection, so that an empty caret never raises it
7. As a desktop user, I want dragging a window (a video player window included) to never raise the **Popup**, so that moving windows is never mistaken for selecting text
8. As a desktop user, I want no **Popup** ever over a game or a fullscreen video, so that nothing interrupts play or viewing
9. As a desktop user, I want total silence while a fullscreen app is in front — no **Popup**, no result window, no **Direct shortcut** execution — so that fullscreen is never disturbed
10. As a desktop user, want no per-application blocklists, so that the silence rules above protect every present and future app generically
11. As a desktop user, I want no **Popup** while I type in the toolkit's own windows, so that the **Bar** and Settings never fight my own text fields
12. As a desktop user, I want no **Popup** in password fields, so that secrets are never surfaced to a floating bar
13. As a desktop user, I want the **Popup** anchored at the end of my selection (bottom-right of its last line), so that my eyes stay where the text is
14. As a multi-monitor user, I want the **Popup** flipped and clamped inside the correct work area, so that it never lands off-screen or on the wrong display
15. As a desktop user in an app that does not expose the selection rectangle, I want the **Popup** anchored at the cursor instead, so that it still appears sensibly
16. As a desktop user, I want a new selection to re-anchor an already-open **Popup**, so that the bar always belongs to my latest selection
17. As a desktop user, I want the **Popup** dismissed by Escape, by clicking elsewhere, or by running an **Action**, so that dismissal is always one obvious gesture away
18. As a desktop user, I want the **Popup** to never auto-dismiss on a timer, so that it waits for me rather than expiring
19. As a desktop user, I want the **Popup** to never steal keyboard focus, so that whatever I type next still goes to the app I was in
20. As a desktop user, I want each **Popup** button to show an icon and a short label, so that I can read my choices without hovering
21. As a desktop user, I want the default **Actions** (Listen, Summarize, Translate) kept and editable in Settings, so that this phase polishes the flow without redesigning the catalog
22. As a desktop user, I want one Settings toggle (on by default) for the automatic **Popup** and the **Direct shortcut** together, so that the whole selection layer can be switched off in one place
23. As a desktop user, I want Ctrl+C+C to run my configured **Action** directly (Translate by default), so that translating is selection, chord, done — no bar
24. As a desktop user, I want the **Direct shortcut** to fire only when both copies are identical within the time window, so that copying two different fragments in a row never triggers it by accident
25. As a desktop user, I want the chord's time window adjustable (200-500 ms), so that I can tune it to my copying speed
26. As a desktop user, I want the **Direct shortcut** that I copy twice to leave my **Clipboard** contents exactly as I copied them, so that the toolkit never alters what I put there
27. As a desktop user, I want selection detection to never simulate a copy, so that detecting my selection never clobbers the **Clipboard**
28. As a desktop user, I want the old open-the-**Popup** hotkey gone, so that no shortcut in the toolkit is a mere intermediate step
29. As a desktop user, I want Listen to speak the selection with no window at all, so that listening stays interruption-free
30. As a desktop user, I want LLM **Action** results to open anchored where the **Popup** was, so that my attention does not jump across the screen
31. As a desktop user, I want every failure explained in plain language (not configured, endpoint unreachable, voice unavailable), so that I am never left staring at a waiting window
32. As a desktop user, I want the result window's existing copy, replace and listen affordances retained, so that acting on a result stays one step
33. As a desktop user, I want Settings text that explains both paths (automatic **Popup** and **Direct shortcut**) in plain words, so that the flow is discoverable without leaving the app
34. As a desktop user, I want the resident toolkit to stay unnoticeable while idle, so that permanent selection detection never costs me responsiveness

## Implementation Decisions

- The **Popup** for selected text becomes automatic: it appears when a text selection completes, with no preceding copy and no summoning shortcut. The existing double-chord-to-open behavior is replaced, not kept as a fallback.
- Selection completion is detected behind the platform layer through a single query that reports the current selection: its text, the rectangle of its end (last line), and whether it lives in a password field. On Windows this reads the focused element's text selection through UI Automation; the policy that turns readings into appearances lives in the Shell, where it is testable without the OS.
- Appearance policy: mouse selections complete on button release; keyboard selections complete after they stop changing for a short settle interval; double-click completes immediately. The **Popup** never appears while the mouse button is held. Budget: visible within about 150 ms of settle.
- Exclusions are absolute and enforced from selection metadata plus one platform query for "foreground window is fullscreen": empty selection, own toolkit windows, password fields, and fullscreen foreground (which silences the **Popup**, result windows, and the **Direct shortcut** alike). There are no per-application blocklists; a window drag qualifies only if it truly produced a text selection, which window moves and video surfaces do not.
- Placement: anchored at the bottom-right of the last selection line's rectangle, flipped near edges and clamped to the work area of the monitor containing the anchor; the cursor position is the fallback anchor when no rectangle is available.
- Dismissal: Escape, click outside, or running an **Action**. No timeout. The **Popup** never takes keyboard focus; re-selecting re-anchors an open **Popup** to the new selection.
- Buttons carry icon plus short label. The default **Action** catalog (Listen, Summarize, Translate) is unchanged and remains editable in Settings.
- The **Direct shortcut** keeps the existing chord machinery (a configured chord, default Ctrl+C+C, plus a 200-500 ms window, default 300 ms) but gains an identical-content guard and executes the configured target **Action** directly instead of opening the **Popup**. Target **Action** defaults to Translate and is configurable in Settings. The chord itself stays fixed this phase.
- One new Settings toggle (default on) governs both the automatic **Popup** and the **Direct shortcut**. The persisted settings gain the toggle and the direct target; unknown keys stay ignored on load.
- The read-selection hotkey is removed along with its simulated-copy read path. Nothing in the toolkit summons the **Popup** by shortcut anymore.
- **Clipboard** invariant: detection is read-only; the **Direct shortcut** consumes the user's own two copies without modifying them.
- Result windows gain the **Popup**'s anchor point so results open where the bar was. Failure states (unconfigured LLM, unreachable endpoint, unavailable voice) surface as plain-language notices; no path leaves a perpetual waiting window.
- Settings copy for the selection section is rewritten to describe both paths (automatic **Popup**, **Direct shortcut**) and the fullscreen silence.
- Linux is unchanged this phase: the new platform queries report unavailable there and the explicit-degradation behavior stays; parity is a later phase.

## Testing Decisions

- Good tests assert external behavior through the Shell: a selection appears, the **Popup** is shown (or not) with the right entries at the right anchor; the chord fires or does not. No test reaches into detection internals.
- Primary seam: the existing Shell-with-fake-platform end-to-end harness. The platform layer gains small fakeable queries (current selection with end rect and password flag, foreground fullscreen, reusing the existing dragging query); the fake drives every rule deterministically.
- Covered behavior: mouse-release and keyboard-settle appearance, mid-drag suppression, empty/own-window/password exclusions, fullscreen total silence, window-drag non-triggering (reported as no selection), re-anchoring, dismissal rules, no-focus-steal, chord identical-vs-different copies, chord target and window settings, master toggle off, result anchoring, and explained failures.
- The Windows UI Automation reading itself cannot be faked faithfully, so it is verified manually against real applications (browser, editor, terminal, a video player being dragged, a fullscreen game) and recorded in the manual verification matrix; the visual result is checked with the existing check-and-screenshot practice.
- Prior art: the existing **Popup**/**Action**/Listen end-to-end tests, the double-chord tests, and the QA regression tests for stale results and superseded actions.

## Out of Scope

- **Selection mode** (the **Loupe** drag flow) beyond freezing it as-is; its visual redesign lives in the companion Loupe spec.
- **Capture** and its **Popup** entries.
- Redesigning the **Action** catalog or adding new **Actions**.
- Per-**Action** chords or a chord editor; the chord stays fixed this phase.
- Linux parity for automatic selection detection.
- Onboarding tours, toasts, or first-run hints.
- Per-application or per-process blocklists and game detection heuristics.
- Changes to the **Bar**, **Favorites**, **Recents**, **Clipboard** lists, or **Timer**.

## Further Notes

- The glossary already defines **Popup** as the row of buttons that appears when the user finishes selecting text; this spec makes the code finally match that definition. **Direct shortcut** was added to the glossary during design.
- This spec is independent of the companion Loupe spec except that the color picker keeps its readout presentation; either can ship first.
- Removing the read-selection hotkey is user-visible: its persisted setting is ignored on load rather than erroring.
