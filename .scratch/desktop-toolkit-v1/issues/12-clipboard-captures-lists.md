# 12: Clipboard and Captures lists in the Bar

**What to build:** The Clipboard mode (p + space) lists recent copies (text and images, 20 by default) and the Capture mode (x + space) lists recent Captures (10 by default), both navigable by keyboard. Selecting a Clipboard entry copies it again; selecting a Capture reoffers its Popup actions. Monitoring skips content its producer marked sensitive, password fields are never captured, and both lists live only in memory with adjustable caps in Settings.

**Blocked by:** 02: Bar query routing and calculator mode; 10: Capture with OCR and model downloads on Windows.

**Status:** ready-for-agent

- [ ] Copying text and images in other apps adds them to the Clipboard list; keyboard navigation reaches them all
- [ ] Selecting an entry re-copies it (text or image) and selecting a Capture reopens its actions
- [ ] Producer-marked sensitive content and password-field text never appear in the list
- [ ] Caps default to 20 copies / 10 Captures, are adjustable in Settings, and evict oldest-first
- [ ] Restarting the toolkit empties both lists; nothing was written to disk
