# Loupe Polish

Status: ready-for-agent

## Problem Statement

The **Loupe** — the magnifying window shown while selecting — reads as a game scope instead of a professional tool. It floats offset down-right of the cursor, so the sampled point is never where the eye is looking. A thick dark frame surrounds the magnified image, and two crosshair lines cut through the content. While dragging a selection or picking a color, the user has to mentally correct for the offset and look past the decoration to find the exact pixel.

## Solution

The **Loupe** becomes a lens centered exactly on the cursor and glued to it as it moves. The magnified image fills the window edge to edge, finished with a 1px light-gray border and softly rounded corners; the crosshair lines are gone. The system cursor arrow stays visible at the lens center, marking the exact sampled point. In the color picker, the hex readout remains as a small chip along the bottom edge of the lens, updated on every pixel move. Near screen edges the lens is clamped on-screen; everywhere else the cursor sits at its center.

## User Stories

1. As a user selecting text, I want the **Loupe** centered exactly on the cursor, so that the point I am choosing is the point I see magnified
2. As a user selecting text, I want the **Loupe** to follow the cursor tightly as I move, so that it feels attached rather than trailing
3. As a user selecting text, I want no thick dark frame around the magnified image, so that the lens looks like a lens, not a scope
4. As a user selecting text, I want a 1px light-gray border and rounded corners, so that the lens edge is crisp without dominating the content
5. As a user selecting text, I want no crosshair lines through the magnification, so that the content under the cursor is unobstructed
6. As a user selecting text, I want the system cursor arrow visible at the lens center, so that the exact sampled point is always marked
7. As a user picking a color, I want the hex readout as a chip at the lens bottom, so that the value is readable without covering the pixel
8. As a user picking a color, I want the readout and magnification to refresh on a 1px cursor move, so that every pixel is reachable
9. As a user picking a color, I want clicking to copy the exact center pixel, so that the hex I read is the color I get
10. As a user with the standalone **Loupe**, I want the same centered, clean lens, so that both uses feel like one tool
11. As a user near a screen edge, I want the **Loupe** clamped fully on-screen, so that it never spills off the display
12. As a multi-monitor user, I want the clamp applied against the monitor the cursor is on, so that the lens behaves on every display
13. As a user selecting text, I want the **Loupe** to stay hidden over the toolkit's own windows, so that it never magnifies the **Bar** or Settings
14. As a user selecting text, I want the **Loupe** to reappear without a cursor move once it can show again, so that suppression never eats a position

## Implementation Decisions

- The lens is centered on the sampled point: its position is the point minus half its size, clamped into the work area containing the point (per-monitor, not only the primary display). The magnified frame was already captured around the point; only the window placement changes.
- Chrome is restyled in the **Loupe** surface: the dark padded frame is removed so the image fills the window; a 1px light-gray border and rounded corners finish the edge; both crosshair line elements are deleted.
- The hex readout chip (picker mode only) stays, anchored to the bottom edge of the image area; no other overlay elements exist.
- The system cursor is left untouched: the hardware arrow renders above the lens at its center. No custom cursor work is done (a live magnifying OS cursor is not available through the windowing layer; the glued, centered lens is the viable equivalent).
- Follow cadence and registration rules are unchanged: the lens moves at the existing poll cadence, positions are registered only when the lens actually becomes visible, and the picker compares exact points rather than the standalone movement throttle.
- Magnification factor, frame capture, and **Selection mode** logic (drag probing, text confirmation) are unchanged; this spec covers appearance and placement only.

## Testing Decisions

- Good tests assert placement math and visibility behavior, not pixels: centered positioning, edge clamping per monitor, suppression over own windows with reappearance, and picker refresh on 1px moves.
- Position math is covered at the existing pure-function seam with unit tests extended for centering and per-monitor clamping; visibility and registration rules are covered at the Shell-with-fake-platform seam, extending the regression tests already added for suppression and picker refresh.
- The chrome itself (border weight, corner radius, absence of crosshair) is verified visually with the existing compile-check and screenshot practice, plus a manual pass over the three states (selection drag, standalone, picker).
- Prior art: the existing **Loupe** position unit tests and the end-to-end loupe/picker tests.

## Out of Scope

- Magnification factor and frame-capture behavior.
- **Selection mode** detection, probing throttles, and text-confirmation logic.
- Picker click semantics beyond the readout presentation.
- Custom OS cursor shapes or a live cursor-borne magnifier.
- Linux presentation (the **Loupe** remains explicitly unavailable there).
- Any change to the **Popup** behaviors; that work lives in the companion Selection Popup spec.

## Further Notes

- This spec is independent of the Selection Popup spec and can ship first; the only shared surface is the picker's readout chip, whose presentation this spec owns.
