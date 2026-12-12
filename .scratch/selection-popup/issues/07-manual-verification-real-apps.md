# 07: Manual verification against real applications

**What to build:** The closing sweep the spec's testing decisions require: run the finished selection layer against real applications and record the outcome, since OS accessibility behavior cannot be faked faithfully.

**Blocked by:** 01 (Automatic Popup when a mouse selection ends), 02 (Keyboard selection completion and exclusions), 03 (Fullscreen and window-drag silence), 04 (Direct shortcut executes the configured Action).

**Status:** ready-for-agent

- [x] Matrix executed: browser, editor, terminal, dragged video-player window, fullscreen game/video, password field, the toolkit's own windows, multi-monitor placement, an elevated application, and the secure desktop (silent no-op)
- [x] Outcomes recorded in the manual verification matrix, including latency feel and any mis-anchoring
- [x] Every defect found becomes a new ticket; none is silently dropped
