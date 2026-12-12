# 01: Loupe centered on the cursor

**What to build:** The Loupe stops floating offset down-right and instead sits centered exactly on the cursor, following it at the existing poll cadence in every mode (selection drag, standalone, color picker). Near screen edges it is clamped fully inside the work area of the monitor containing the point.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [x] The lens center tracks the cursor point in all three modes; the system arrow stays visible at the exact sampled point
- [x] Near edges and corners the lens stays fully on-screen (per-monitor clamp; the cursor leaves the exact center only when clamped)
- [x] Suppression over the toolkit's own windows is retained, with reappearance without a cursor move once allowed
- [x] Position unit tests cover centering, four-edge clamping and a non-primary monitor; existing loupe end-to-end tests stay green
