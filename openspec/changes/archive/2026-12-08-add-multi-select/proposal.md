# Proposal

## Why

Only one object can be selected at a time, and nothing can be copied. Moving an island means moving its coast, rivers, forests and towns one by one, and every similar thing must be drawn again.

## What Changes

- Select several objects with Shift+click, by dragging a box with Shift, or all with Ctrl+A.
- Move, delete, lock and unlock them together.
- Select a landmass or country with everything on it, using a button in the panel.
- Copy with Ctrl+C and paste at the mouse with Ctrl+V, also into another map. Duplicate with Ctrl+D.

A plain drag on empty map still pans, and moving only land still leaves what is on it behind.

Out of scope: cutting, groups that stay together, rotating, resizing or mirroring the selection, and changing the style or notes of several objects at once.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `map-editing`: several objects can be selected, moved, deleted and locked at once, and objects can be copied, pasted and duplicated.
- `map-rendering`: with the Select tool, dragging with Shift held draws a box instead of panning.

## Impact

- `map-core`: the editor's selection, drags and commands, and reading and writing copied objects.
- `mapmaker`: mouse and keyboard handling, the panel, how the selection is shown, and the system clipboard.
- The map file format does not change.
