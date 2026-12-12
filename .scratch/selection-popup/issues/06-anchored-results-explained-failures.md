# 06: Anchored results and explained failures

**What to build:** The flow ends at a result, not at the click. LLM-backed Actions open the result window anchored where the Popup was, on both invocation paths, keeping the copy/replace/listen affordances. Every failure — LLM not configured, endpoint unreachable, voice unavailable — arrives as a plain-language notice; no path leaves a perpetual waiting window.

**Blocked by:** 01 (Automatic Popup when a mouse selection ends), 04 (Direct shortcut executes the configured Action).

**Status:** ready-for-agent

- [x] Results from both paths open anchored at the Popup position, clamped on-screen
- [x] Unconfigured, unreachable-endpoint and unavailable-voice failures each show an explained notice
- [x] Listen still speaks with no window; superseding an in-flight action still closes its waiting result
- [x] Covered by fake-platform tests for anchoring and each failure surface
