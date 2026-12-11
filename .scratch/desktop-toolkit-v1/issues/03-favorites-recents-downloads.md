# 03: Favorites, Recents and downloads in the Bar

**What to build:** An empty Bar lists Favorites, Recents and recently downloaded files below the input. Programs come from the Windows inventory (Start Menu, App Paths, packaged apps) with icons; Favorites are user-saved websites/programs opened by typing their name; downloads appear from the Downloads folder with partial files ignored; Recents also learn from foreground-window switches, in memory only. Enter or click opens the item and records it in Recents.

**Blocked by:** 02: Bar query routing and calculator mode.

**Status:** ready-for-agent

- [ ] Empty Bar shows Favorites, Recents and fresh downloads newest-first with icons, no typing required
- [ ] Typing a program or Favorite name filters to it and Enter opens it; the item then leads Recents
- [ ] A browser download appears only after its final file is stable; partial artifacts (.crdownload/.part) never show
- [ ] Switching to another app on Windows adds it to Recents without persisting anything to disk
- [ ] Program inventory refresh picks up a newly installed app without manual reload
