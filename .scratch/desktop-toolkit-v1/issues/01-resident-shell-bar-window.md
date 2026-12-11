# 01: Resident shell and Bar window

**What to build:** The toolkit runs as a resident tray process on Windows and opens the Bar with Alt+Space at the top centre of the screen; Escape or focus loss hides it. The Bar renders an empty state and the Settings window opens empty. This is the tracer bullet: process lifecycle, tray, one global hotkey, one window, and the end-to-end test seam with fake platform services.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] Starting the app shows a tray icon and no window; Alt+Space opens the Bar at top centre within the 150 ms warm target, and Escape and focus loss hide it
- [ ] The Bar opens empty (no query, no results) without errors on a machine with no Favorites yet
- [ ] Settings opens as a separate window and can be closed without affecting the resident process
- [ ] The end-to-end harness drives hotkey open/hide through the public surface with fake platform adapters, run via cargo nextest
- [ ] Every edited .slint file passes slint-viewer --check
