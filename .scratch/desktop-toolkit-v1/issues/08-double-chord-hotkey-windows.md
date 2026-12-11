# 08: Double-chord hotkey (Ctrl+C C) on Windows

**What to build:** Double-chord bindings work on Windows via a dedicated-thread low-level keyboard hook: the first chord passes through untouched (plain Ctrl+C still copies), and a second identical chord inside the configurable window (default 300 ms, range 200-500 ms, hold cap 500 ms) is swallowed and fires its Action. Ctrl+C C opens the Popup by default. The hook processes only configured bindings, never logs keystrokes, ignores injected events and auto-repeat, and a watchdog reinstalls it if Windows removes it. Falls back to single-chord registration when sequences are disabled.

**Blocked by:** 06: Selection Popup with Actions on Windows.

**Status:** ready-for-agent

- [ ] Ctrl+C copies normally; a second Ctrl+C within the window opens the Popup and the second copy does not happen
- [ ] Holding Ctrl+C down (auto-repeat) never counts as a double
- [ ] The window is adjustable 200-500 ms in Settings and applies immediately
- [ ] No keystroke content is logged or persisted anywhere (verified by code inspection against the callback)
- [ ] Settings and first use warn that the hook observes keystrokes and that elevated windows/lock screen are out of scope
