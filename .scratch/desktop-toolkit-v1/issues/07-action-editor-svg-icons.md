# 07: Action editor with built-in and custom SVG icons

**What to build:** Users can create an Action in two steps (choose an icon, write the instruction) from the Popup or Settings, pick from the built-in icon set or upload their own SVG file, and later edit or delete Actions in Settings. Changes reflect in the Popup immediately and persist across restarts.

**Blocked by:** 06: Selection Popup with Actions on Windows.

**Status:** resolved

- [x] Creating an Action from the Popup takes exactly two steps and the new button appears in the Popup
- [x] A user-supplied SVG renders as the Action icon; an invalid file is rejected with a clear message
- [x] Editing an instruction or deleting an Action in Settings takes effect immediately and survives restart
- [x] Built-in Actions (Listen, Summarize, Translate) remain editable/removable like user Actions
- [x] Action changes never require restarting the toolkit
