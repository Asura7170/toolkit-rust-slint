# 15: Release packaging and size/latency measurement

**What to build:** The first release ships: Windows MSI built with cargo-wix and Linux AppImage, both with autostart and tray. Before tagging, cargo-deny gates pass (licences/advisories, Apache-2.0 notices for models/runtime), cargo-bloat and installer sizes are recorded, warm Bar latency is measured against the 150 ms target, and the manual hardware matrix (double Ctrl+C in browser/Notepad, elevated-window no-op, Loupe fullscreen note, SAPI vs online voice, GNOME/KDE portal flows) is executed and noted.

**Blocked by:** 11: Speech: SAPI default, online voices, local fallback; 14: Linux: selection Popup, Clipboard, tray and autostart.

**Status:** ready-for-agent

- [ ] MSI installs on a clean Windows account, autostarts, and uninstalls cleanly; AppImage runs on Ubuntu/Fedora/Arch-class systems
- [ ] cargo deny check passes and third-party notices (MIT toolkit, Apache-2.0 models/runtime) ship in both packages
- [ ] Recorded measurements: installer sizes for both platforms and warm Bar open latency vs the 150 ms target
- [ ] Manual matrix results are written down, including every known limitation behaving as documented
- [ ] Release notes list the platform differences (Linux reduced surface) in plain language
