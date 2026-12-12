# 03: Fullscreen and window-drag silence

**What to build:** The never-disturb rules. While a fullscreen window is in front, the selection layer is totally silent: no Popup and no result window. Dragging a window or a video surface never counts as selecting text — the Popup only ever follows a real, non-empty text selection, with no per-application blocklists.

**Blocked by:** 01 (Automatic Popup when a mouse selection ends).

**Status:** ready-for-agent

- [ ] With a fullscreen app in front, no Popup and no result window appear, whatever the selection activity behind it
- [ ] Dragging a video player window (or any window) never raises the Popup
- [ ] No application or process blocklists are introduced; the two generic rules carry the behavior
- [ ] Covered by fake-platform tests, plus a manual check with a dragged video window and a fullscreen video/game
