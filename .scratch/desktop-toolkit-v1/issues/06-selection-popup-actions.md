# 06: Selection Popup with Actions on Windows

**What to build:** On Windows, finishing a drag selection in Selection mode shows the Popup row of Actions at the selection. The selected text is read via UI Automation first and classic edit messages second. Shipped Actions (Summarize, Translate) run through the configured LLM and show a result window with Copy, Listen (placeholder until the speech ticket) and Replace when the original selection can be safely replaced. A configurable hotkey opens the Popup for already-selected text.

**Blocked by:** 04: LLM Settings and Ask AI from the Bar.

**Status:** ready-for-agent

- [ ] Dragging over selectable text in a browser/office app shows the Popup only after mouse release, never mid-drag
- [ ] Summarize and Translate return the fake LLM's text in the result window; Copy copies it
- [ ] Replace is offered only when the foreground app still holds the same selection, and applying it replaces that selection
- [ ] Password fields and terminals never yield text to the Popup (password: nothing; terminal: no simulated copy)
- [ ] The already-selected hotkey opens the Popup for text selected before the toolkit was involved
