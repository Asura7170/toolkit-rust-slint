# 14: Linux: selection Popup, Clipboard, tray and autostart

**What to build:** On Linux the Popup works for already-selected text: on GNOME via the copy-first flow (user copies, then the hotkey reads the clipboard), on KDE via data-control where available. Clipboard monitoring follows the same split. The tray uses StatusNotifierItem (native on KDE; detected-missing with a helpful notice on GNOME without the extension), and the AppImage installs its .desktop entry plus autostart so portals can identify the app. Double-press is offered for a dedicated chord only; Ctrl+C is never bound globally.

**Blocked by:** 12: Clipboard and Captures lists in the Bar; 13: Linux: Bar, Capture and OCR on Wayland.

**Status:** ready-for-agent

- [ ] GNOME: copy text, press the hotkey, Popup offers Actions on that text; KDE: same without the prior copy where data-control exists
- [ ] Clipboard list populates on KDE and shows the unavailable notice on GNOME instead of failing silently
- [ ] Tray icon appears on KDE; on GNOME without the AppIndicator extension the toolkit explains the missing watcher
- [ ] Installed AppImage registers its desktop entry and autostarts at login; launching twice reopens instead of duplicating
- [ ] A dedicated hotkey pressed twice within the window fires its double action; Ctrl+C keeps copying everywhere
