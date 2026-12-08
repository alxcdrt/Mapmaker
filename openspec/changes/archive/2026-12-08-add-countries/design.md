# Design

## Context

The map is drawn in layers of opaque triangles by one pipeline, into the window's own pass on screen and into a pass of our own for exports, both with 4 samples. Symbols and lettering contain parchment-colored fills that hide what is behind them. Nothing clips one shape to another: land hides ripples only by being drawn later. See proposal.md for motivation.

## Goals / Non-Goals

**Goals:**
- Correct shores and shared borders while land or countries are dragged, without computing intersections of shapes.
- No change to how maps without countries look.

**Non-Goals:**
- Knowing in the model which land belongs to which country; only drawing and clicking do.

## Decisions

### The object

```
Shape::Country { name, name_offset, size, color }
color: one of eight names
```

An area with at least three points. `name_offset` runs from the anchor to the middle of the name's baseline; a new country's name is at the middle of its outline's box. `size` starts in proportion to the outline, within the sizes allowed for labels. Letter spacing is a fixed part of the size. A new country takes the first least-used color. The palette stores names, not numbers, so that shades can be adjusted without changing files.

### The wash is drawn over the ink

The color multiplies what is already drawn, like watercolor over an ink drawing: parchment takes the color and ink stays dark. It comes after trees and relief and before places and lettering.

Alternative: color the land before drawing on it. The parchment inside hills, mountains and bridges would then appear as pale patches.

Alternative: a colored band only along borders, as on some old maps. An island country would have no color at all.

### A stencil marks unclaimed land

| Drawn | Stencil |
|---|---|
| Land fill | becomes 1 |
| Lake and river water | becomes 0 |
| Country border, front country first | drawn only where 1 |
| Country wash, after its border | drawn only where 1, which becomes 2 |

The shore, lakes, shared land and hidden borders all follow from this, per sample and so with smooth edges. The window is created with a stencil buffer, and exports create their own. Layers keep their order; each has a pipeline for its stencil and blending.

Alternative: polygon intersection with a library. It would need a dependency, is fragile for hand-drawn outlines that cross themselves, and would run on every frame of dragging land.

Alternative: a separate image of countries. More memory, and edges would have to be matched at every zoom.

### Borders

A long dash and a dot, heavier than a trail, along the outline. Its line is slightly irregular, like a lake's shore. The whole outline is turned into dashes; the stencil hides what is at sea or claimed. Borders are interrupted by rivers they cross.

### Order

Countries are in front of those earlier in the list of objects. Bring to Front moves one to the end of the list, as one step that can be undone. The order of objects within a file already persists.

### Selection order

Labels and names, places, roads, borders, forests, hills, mountains, rivers, lakes, coasts, countries, land.

A border counts only where it is on land, and a country's inside only on land. Where countries overlap, the frontmost is chosen. A coast comes before countries so that land stays selectable; a country's hidden parts can be edited once it is selected, when its whole outline shows.

### Window

The Country tool has the key B, as in border. The panel has the name, its size, color swatches and a Bring to Front button. Naming after drawing works as for labels.

### File version 4

Earlier versions are read as they are. A version 3 file is saved as a test before the format changes.

## Risks / Trade-offs

- [Colors look garish or too faint on parchment] → The user checks all eight before the tools are built.
- [The window's stencil buffer behaves unexpectedly, as its pass belongs to the toolkit] → Built and tested first; otherwise draw the map to our own image and show that.
- [A mountain standing on a lake's or sea's edge is colored only in part] → Accepted; rarely noticeable.
- [Dragging inside a selected country moves it when the user meant to pan] → As for land; undo, or pan with Space or the middle button.
