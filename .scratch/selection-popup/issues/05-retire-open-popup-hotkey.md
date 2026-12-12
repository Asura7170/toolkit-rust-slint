# 05: Retire the open-Popup hotkey and rewrite Settings copy

**What to build:** The selection layer loses its intermediate step for good. The hotkey that used to read the selection (by simulating a copy) and open the Popup is removed entirely — no shortcut opens the Popup anymore. The Settings selection section is rewritten to explain both paths (automatic Popup, Direct shortcut) and the fullscreen silence in plain language.

**Blocked by:** 01 (Automatic Popup when a mouse selection ends), 04 (Direct shortcut executes the configured Action).

**Status:** ready-for-agent

- [x] The read-selection hotkey and its simulated-copy read path are gone; its persisted setting is ignored on load
- [x] No remaining shortcut opens the Popup: shortcuts execute Actions, selections raise the Popup
- [x] Settings copy describes both paths and the fullscreen silence without jargon
- [x] Existing tests updated; full suite green
