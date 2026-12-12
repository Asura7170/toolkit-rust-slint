# 08: Escape pressed with no Popup open dismisses the next Popup

**What to build:** Fix the stale-Escape defect found by the manual sweep (ticket 07, matrix row 13): pressing Escape while no Popup is open arms a dismissal that fires on the next Popup, so it flashes for a few dozen milliseconds and vanishes on its own. Escape should only dismiss a Popup that was already open when Escape was pressed.

Reproduction (2026-12-12, Notepad and Edge): press Escape with nothing open, then make a mouse or double-click selection. The Popup appears at about 30 ms and disappears by about 60 ms, 3/3 trials; without the preceding Escape it stays open. Suspected cause: src/lib.rs:1487 reads escape_pressed() only when popup_visible() is true, so the GetAsyncKeyState low-bit ("pressed since last call", src/win_selection.rs escape_pressed) is never consumed while the Popup is hidden and dismisses the next one.

**Blocked by:** None (defect found by 07; the fix is independent).

**Status:** ready-for-agent

- [ ] Escape with no Popup open, then a mouse or double-click selection: the Popup stays until the user dismisses it (3/3 trials, no flash-dismiss)
- [x] Escape while the Popup is open still dismisses it, and the existing Escape exits for Selection mode and the color picker keep working
- [x] The stale low-bit is consumed or ignored at the source (poll reads the Escape state unconditionally, or drains it while hidden) rather than patched over in the dismissal path
- [x] Regression coverage at the Shell seam: Escape pressed and consumed while the Popup is hidden, then a selection raises a Popup that remains open
