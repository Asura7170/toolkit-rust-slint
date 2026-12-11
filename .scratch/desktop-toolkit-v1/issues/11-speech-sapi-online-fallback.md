# 11: Speech: SAPI default, online voices, local fallback

**What to build:** Listen speaks selected or OCR text. On Windows the default provider is SAPI (classic voices and Online voices when Windows enumerates them). The online provider (msedge-tts, pinned version, centralised constants) supplies Edge Read Aloud voices with no account; long text is split before synthesis and calls are wrapped in an app-level timeout with one retry. If no provider can speak, the user gets a clear notice.

**Blocked by:** 06: Selection Popup with Actions on Windows.

**Status:** ready-for-agent

- [ ] Listen on selected text speaks with the default SAPI voice on Windows, offline
- [ ] An Online (Natural) voice, when present, is selectable and speaks through the same provider
- [ ] The online provider lists voices and synthesizes a short sentence with no account configured
- [ ] Long text is split into chunks and spoken fully; a stalled call times out instead of hanging the UI
- [ ] With all providers unavailable, Listen shows a notice naming what is missing instead of silence
