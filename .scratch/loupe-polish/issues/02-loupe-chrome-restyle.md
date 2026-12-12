# 02: Loupe chrome restyle

**What to build:** The lens stops looking like a scope: the magnified image fills the window edge to edge, finished with a 1px light-gray border and rounded corners. The thick dark padding frame and both crosshair lines are removed. In the color picker, the hex readout remains as a chip along the bottom edge.

**Blocked by:** None (can start immediately; parallel to 01).

**Status:** ready-for-agent

- [x] No dark padding frame and no crosshair lines in any mode; 1px light-gray border with rounded corners
- [x] Picker readout chip sits at the bottom edge, refreshes on 1px moves, and clicking still copies the exact center pixel
- [x] Compile-checks clean and screenshots of the three states (selection drag, standalone, picker) reviewed
