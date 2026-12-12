# 03: Fullscreen and window-drag silence

**What to build:** The never-disturb rules. While a fullscreen window is in front, the selection layer is totally silent: no Popup and no result window. Dragging a window or a video surface never counts as selecting text — the Popup only ever follows a real, non-empty text selection, with no per-application blocklists.

**Blocked by:** 01 (Automatic Popup when a mouse selection ends).

**Status:** ready-for-agent

- [x] With a fullscreen app in front, no Popup and no result window appear, whatever the selection activity behind it
- [x] Dragging a video player window (or any window) never raises the Popup
- [x] No application or process blocklists are introduced; the two generic rules carry the behavior
- [x] Covered by fake-platform tests; manual check with a dragged video window and a fullscreen video/game deferred to ticket 07 (no video player or fullscreen app was available in the dev session)

Note: the current chord (still opens the Popup until ticket 04) is already silenced in fullscreen through `open_popup_at`, and `run_action` applies the same gate to every Action. The Direct shortcut in ticket 04 must reuse `Shell::foreground_fullscreen()` before running its Action.
