# 02: Bar query routing and calculator mode

**What to build:** Typing in the Bar routes queries by the researched rules: a first token followed by a space activates that mode and suppresses global results; otherwise Enter runs the selected row, with Ask AI first unless the text starts a program/Favorite name or parses as a color, duration, math or emoji. The calculator mode (1 + space by default) evaluates typed arithmetic end-to-end.

**Blocked by:** 01: Resident shell and Bar window.

**Status:** ready-for-agent

- [ ] Keyword + space enters only that mode; leaving the keyword returns to global results with no mixing
- [ ] Ask AI leads by default, but an exact program/Favorite prefix, a math expression, a color, a duration or an emoji name leads instead; Enter always runs the selected row
- [ ] Typing 2+2 yields 4 as the leading result and Enter copies/opens it without breaking the Bar
- [ ] Routing and ranking rules are covered by unit tests with injected time-free inputs (cargo nextest)
- [ ] Keywords are configurable in Settings and the change applies without restart
