# Design

## Context

Every object has an anchor, points relative to it, and a `Shape`. `Shape::Label` and label layout exist, but nothing creates or selects labels, and `layout` refuses text longer than its path. Code that handles lines assumes at least two points (`smooth`, `minimum_points`). Drawing tools act only on drags; the side panel edits only notes.

## Goals / Non-Goals

**Goals:**
- Reuse the existing object model, undo and selection.
- Make further symbols a small addition.

**Non-Goals:**
- Attaching labels to rivers, regions or other objects.
- Moving names automatically to avoid collisions.

## Decisions

### One shape for all places

```
Shape::Place { style, name, name_offset }
style: City | Town | Castle | Ruins | Temple | Tower | Marker
```

A place has exactly one point, at its anchor. Point of Interest is the tool and panel group for the last five styles and starts with Castle. One shape keeps the ID, name and notes when the style changes.

`line()`, reshaping and hit testing handle a single point explicitly; the file check requires exactly one.

Alternative: a label object for each place's name. Moving, deleting and renaming would then have to keep two objects together.

### Where names go

A name is a straight line of text, sized by style. `name_offset` runs from the anchor to the left end of the baseline, and its default puts the name to the right of the symbol. Dragging the name changes only the offset. Straight names reuse `layout` on a two-point path.

### Letters know their place

`layout` continues the path straight at both ends when the text is longer, and no longer fails. It also gives each letter's box, which hit testing uses for names and labels. Layout needs the font, so `map-core` uses its bundled `FONT`. The `--font` option, meant for the prototype, is removed so that drawing and clicking always agree.

### Parchment edge

Each letter's outline is stroked in the land color in a layer below the ink, so one letter's edge never covers another letter. The width is proportional to the text size. The edge is land-colored over the sea too, as on many printed maps.

Alternative: a shader that reads the background. Drawing is currently opaque in one pass, and this would complicate it.

### Symbols

Symbols are drawn in code, like the tree: filled parchment shapes with ink lines of varying width, standing on the anchor. They become part of the place's own mesh. Place meshes are ordered by anchor height within their layer, so lower ones are in front.

Drawing order becomes: trees, places, letter edges, letter ink.

### Placing and drawing

| Tool | Key | Input |
|---|---|---|
| City | C | click |
| Town | T | click |
| Point of Interest | P | click |
| Label | N | drag |

A place tool starts a gesture when the button goes down and adds the place when it is released, so a click that moves still works. Both egui clicks and drags lead to it.

The Label tool shares river drawing. If the line ends left of where it began, its points are reversed. The size is chosen to appear about 36 pixels high, kept between 16 and 160 units.

After placing or drawing, the panel's text field takes the focus with its text selected. Clicking the map returns the keyboard to the map.

### Undo for panel fields

Text, sliders and style choices use the same uncommitted-change mechanism as notes. Text commits when the field loses focus, sliders when released. Choosing a style commits at once.

### Selection order

Front to back: labels and names, place symbols, forests, rivers, lakes, land. As now, clicking the selected object's line or points keeps it selected.

### File version 2

Only `Place` is new, so version 1 files are read as they are and saved as version 2. The version rises because version 1 of the program cannot read places and should say that a newer version is needed. A file saved by the current version is added to the tests.

## Risks / Trade-offs

- [The edge changes lettering the user approved] → They check it, with the symbols, before the tools are built.
- [Symbols drawn in code look crude] → The same checkpoint; add detail, or fewer and better symbols.
- [Land-colored edges look wrong over the sea] → Judge at the checkpoint; a thinner edge is an easy change.
- [Focusing the text field blocks tool keys] → Clicking the map or pressing Escape returns to the map.
- [The font lacks non-Latin letters] → Accepted; it covers French and other common Latin accents.
