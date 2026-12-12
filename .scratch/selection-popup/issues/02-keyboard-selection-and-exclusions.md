# 02: Keyboard selection completion and exclusions

**What to build:** Keyboard-made selections raise the Popup too: after the selection stops changing for a short settle interval, and immediately for a double-clicked word. The absolute exclusions land here: never for an empty selection, never inside the toolkit's own windows, never in password fields. Selecting something new while the Popup is open re-anchors it to the new selection instead of closing it.

**Blocked by:** 01 (Automatic Popup when a mouse selection ends).

**Status:** ready-for-agent

- [ ] A keyboard selection raises the Popup after the settle interval; a double-clicked word raises it immediately
- [ ] No Popup inside the toolkit's own windows or in password fields
- [ ] A new selection re-anchors an open Popup without closing or flickering
- [ ] Covered by fake-platform tests, plus a manual check in a password field and while typing in the Bar
