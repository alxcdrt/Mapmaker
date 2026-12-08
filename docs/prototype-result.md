# Prototype result

**Decision (2026-12-07): build the editor with egui.** The user approved the labels and ink lines without needing a round of improvements.

| Test | Result |
|---|---|
| Curved labels | Accepted by the user; sharp at 8x zoom |
| Ink lines | Accepted by the user; exports from separate runs are identical |
| Speed | 2,000 symbols in a 1920x1080 window: 100% of frames within 16.7 ms to one decimal, median 0.72 ms, 95th percentile 1.17 ms |
| Export | 4x PNG matches the screen; a failed export shows an error and the app keeps running |

Notes:

- Labels use IM Fell English Italic, whose rough edges are part of the font.
- One run with 160 symbols had a single 1.1 second pause. Its cause was not confirmed; windows may have been closed or resized at the time.
- Mouse input and the save dialog were not covered by the automatic checks.
