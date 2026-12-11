# 09: Loupe and color picker on Windows

**What to build:** During a drag selection on Windows, the Loupe magnifies the area under the cursor only when selectable text is confirmed there. A standalone toggle hotkey turns a fixed 3x Loupe on/off (Escape or the same key turns it off). The color picker reuses the magnified area: click copies the sampled color as HEX.

**Blocked by:** 06: Selection Popup with Actions on Windows.

**Status:** ready-for-agent

- [ ] Dragging over selectable text shows the magnified Loupe following the cursor; dragging files or in a game shows none
- [ ] The standalone hotkey toggles the 3x Loupe; Escape and the same hotkey both turn it off
- [ ] Clicking during color picking copies the exact HEX of the pixel under the cursor
- [ ] The Loupe never magnifies the toolkit's own windows
- [ ] Known limitation (fullscreen-exclusive/protected content may render black) is documented in Settings
