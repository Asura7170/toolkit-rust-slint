# 09: Popup resurrects for a selection that already existed

**What to build:** Fix the Popup resurrection found by the manual sweep (ticket 07, matrix row 14): after the user dismisses a Popup or its Action result, or leaves fullscreen, or returns to a window whose old selection is still in place, the Popup reappears for that pre-existing selection with no new selection gesture. A dismissed selection must stay dismissed until the selection actually changes.

Reproduction (2026-12-12): select text in Edge, run Translate, close the Action result with its X; the Popup reappears about 200 ms later (65). Also seen when returning to a window with an old selection and when exiting fullscreen for a word double-clicked during fullscreen (63). Suspected path: while the result window (or fullscreen) has focus, poll_keyboard_selection sees an own-window or unreadable selection and clear_auto_selection forgets auto_shown (src/lib.rs clear_auto_selection, poll_keyboard_selection); when focus returns, the still-selected text is counted as a brand-new candidate and re-raised.

**Blocked by:** None (defect found by 07; the fix is independent).

**Status:** ready-for-agent

- [ ] Closing an Action result does not re-raise the Popup for the same selection (sampled for 2 s, stays hidden)
- [x] Returning focus to a window with an old selection, and exiting fullscreen, do not raise the Popup without a new selection completing
- [x] A genuinely new selection after dismissal still raises and re-anchors the Popup, and the existing appearance tests keep passing
- [x] Regression coverage at the Shell seam: a selection that was shown, then forgotten while an own window had focus, is not raised again until it changes
