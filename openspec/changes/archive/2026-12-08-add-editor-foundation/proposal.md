# Proposal

## Why

Mapmaker can draw an ink-and-parchment map, but only one that is written into the program. Users need to draw, change and keep their own maps; this foundation is also what cities, names, roads and mountains will build on.

## What Changes

- Start with an empty map instead of the fixed prototype map.
- Add tools to draw landmasses, lakes, rivers and forests by hand.
- Add selecting, reshaping, moving and deleting objects.
- Add undo and redo.
- Give every object a permanent ID and a notes field.
- Add new, open and save, with protection against losing unsaved work.
- Change panning: with the Select tool, dragging pans unless it starts on the selected object; a middle-button or Space drag pans with any tool.
- Keep the rest of a coast or forest unchanged when part of it is edited.

Out of scope: cities, points of interest, creating labels, roads, bridges, mountains, generated worlds, several maps per file, other map sizes, autosave, islands inside lakes.

## Capabilities

### New Capabilities

- `map-editing`: creating, selecting, changing and deleting map objects, including undo and notes.
- `map-files`: creating, opening and saving maps without losing work.

### Modified Capabilities

- `map-rendering`: panning no longer takes every drag; edits must not disturb unrelated details; overlapping land and connected water must look continuous.

## Impact

- `map-core`: new document model, editing logic and file format; `geometry.rs` wobble and scatter change; `scene.rs` is replaced.
- `mapmaker`: new tools, panels and file commands; `mesh.rs` and `gpu.rs` rebuild edited objects instead of one fixed map.
- The prototype map's details will look slightly different. It stays available for checks.
- New dependencies for reading and writing files (see design.md).
