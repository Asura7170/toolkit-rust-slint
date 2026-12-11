# 13: Linux: Bar, Capture and OCR on Wayland

**What to build:** The Linux build runs the same Bar on Wayland: hotkeys registered through the GlobalShortcuts portal (single chord, user-confirmed dialog), programs/Favorites from .desktop files, the same keyword modes, and Capture through the desktop's own Screenshot portal area selection feeding the same OCR pipeline and Popup. GNOME-unavailable capabilities are shown as such in the UI. The Linux AppImage build environment is decided and recorded in AGENTS.md as the first step of this ticket.

**Blocked by:** 03: Favorites, Recents and downloads in the Bar; 10: Capture with OCR and model downloads on Windows.

**Status:** ready-for-agent

- [ ] GNOME and KDE: the Bar hotkey registration shows the desktop confirmation dialog and then works system-wide
- [ ] Empty Bar lists Linux Favorites/Recents/downloads; typing a program name opens it (Recents learns only Bar-opened items)
- [ ] Capture uses the desktop's area selection and OCRs it with the same bundled small models
- [ ] Swapping an unavailable capability (e.g. Loupe) shows an explicit unavailable notice, never a silent no-op
- [ ] AGENTS.md records the chosen Linux build environment and the AppImage dependencies it bundles
