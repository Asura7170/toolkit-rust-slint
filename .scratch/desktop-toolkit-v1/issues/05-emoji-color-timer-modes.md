# 05: Emoji, color and Timer modes in the Bar

**What to build:** Three typed modes go live in the Bar: emoji/symbol search by English name or keyword (e + space) with Enter inserting into the foreground app on Windows; color lookup by English name or hex with click/Enter copying HEX; Timer (t + space) accepting durations like 5m or 5h plus Enter, alerting on screen when done.

**Blocked by:** 02: Bar query routing and calculator mode.

**Status:** ready-for-agent

- [ ] Typing a word like heart shows the matching emoji first; Enter inserts it into the active Windows app
- [ ] Typing a color name or a hex value shows the swatch; selecting it copies the HEX value
- [ ] Typing 5h + Enter starts a 5-hour Timer; a short test duration alerts on screen at expiry
- [ ] All three modes stop applying global results while active, per the routing rules
- [ ] Emoji/color datasets are English-only in v1 and loaded without network
