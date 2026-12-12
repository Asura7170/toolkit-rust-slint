# 04: Direct shortcut executes the configured Action

**What to build:** Ctrl+C+C stops opening the Popup and becomes a Direct shortcut: when the two copies are identical within the time window, the configured Action (Translate by default) runs on the copied text immediately, with no bar. The target Action and the 200-500 ms window are configurable in Settings, and the master toggle gates the chord too.

**Blocked by:** 01 (Automatic Popup when a mouse selection ends).

**Status:** ready-for-agent

- [x] Two identical copies within the window run the configured Action directly, with no Popup shown
- [x] Two different copies within the window trigger nothing
- [x] Target Action defaults to Translate and is configurable; the window stays configurable between 200 and 500 ms
- [ ] The master toggle and the fullscreen silence gate the chord exactly like the Popup (toggle done and tested; fullscreen gate pending ticket 03 — early-return slot left in `run_direct_shortcut`)
- [ ] Covered by fake-platform tests for identical, different, toggle-off and fullscreen-gated chords (identical, different and toggle-off covered; fullscreen-gated pending ticket 03)
