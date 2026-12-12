# 01: Automatic Popup when a mouse selection ends

**What to build:** The tracer bullet for the Selection Popup spec: on Windows, finishing a mouse text selection anywhere raises the Popup by itself — default Actions with icon plus label, anchored at the bottom-right of the selection's end — with no copy made and no shortcut pressed. A new master Settings toggle (on by default) turns the automatic Popup off.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] Finishing a mouse selection in a real application shows the Popup within about 150 ms of button release, anchored at the selection end
- [ ] The Popup never appears while the mouse button is held or mid-drag, and never for an empty selection
- [ ] The master toggle defaults to on and suppresses the Popup when off
- [ ] Covered by fake-platform tests for appearance, anchoring and the toggle, plus a manual check in a browser and an editor
