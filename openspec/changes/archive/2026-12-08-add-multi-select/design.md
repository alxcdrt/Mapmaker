# Design

## Context

`Editor` has one `selection: Option<ObjectId>`, and the panel, canvas and tests ask for it with `selected()`. `Document` already makes any number of changes one undo step. An object's irregularities depend only on its seed and its points relative to its anchor, so a copy with the same seed and another anchor looks the same. See proposal.md for motivation.

## Goals / Non-Goals

**Goals:**
- Editing one object works exactly as before.
- Copies go through the same checks as map files.

**Non-Goals:**
- Remembering selections in undo or in files.

## Decisions

### The selection is a list

`selection` becomes a `Vec<ObjectId>`. `selected()` returns the object only when exactly one is selected, so everything that works on one object (points, names, styles, notes, reversing) needs no change and is off for several. A new `selection()` gives all of them, for moving, deleting, locking, copying and outlines.

Alternative: the last object clicked stays the "main" one with its panel and points. Dragging near a point would then be ambiguous.

### Moving several

The drag remembers where it began and each unlocked object's anchor then, and sets anchors from the total movement, so errors do not add up. With several selected, names cannot be grabbed separately: dragging a name moves everything.

### Speed of moving several

Each moved object's triangles are rebuilt every frame. With everything on a map of 200 objects this takes about 140 ms, far over the limit. So when an update takes more than 16 ms while several objects are being moved, the picture stays as it is until release, and only outlines follow the cursor (about 21 ms a frame). Smaller selections move as usual.

Alternative: moving finished triangles. Rivers, roads and symbols depend on their neighbors, so it only helps when those all move too.

### Shift

`press` and `click` are told whether Shift is held. With the Select tool, a press with Shift starts a new `Gesture::Boxing`; with other tools Shift means nothing. A Shift+click finds objects as a click does, without preferring the line of one already selected.

### Inside the box

`Object::bounds` is too generous, so a new function gives the actual extent: the drawn line, the letters of a label (its line, if blank), the symbol of a place or ornament, and the outside of a border. Names of places and countries are ignored, since they often overhang.

### On an area

Rivers are drawn past the coast, and countries often are, so requiring all of an object to be on the land would leave most of them behind. More than half counts instead: of the length of a line, of the surface of an area (sampled on a grid), of the letters of a label, or of the symbol box of a place or ornament. The border never counts. What hides in a lake or behind another country is not considered.

Alternative: whatever touches the land. It would take along roads to other islands and countries that span several.

### Copies are text on the system clipboard

Copying writes the objects as a map file's text. Pasting decodes it like a file, with the same checks, then gives every object a new ID in the same order, unlocks it and moves it. A border is skipped, so the text of a whole map file can be pasted too. Anything that cannot be decoded is ignored.

This suits egui, which turns Ctrl+C and Ctrl+V into `Copy` and `Paste` events rather than keys, and gives no `Paste` when the clipboard has no text. It also works between windows. The cost is that pasting into another program shows that text.

Duplicating does not use the clipboard. Copies are offset by 20 screen pixels.

### Panel

With several selected: "*N* objects", and **Locked**, which looks half-ticked when only some are. With one landmass or country: **Select Everything On It**, even if locked.

## Risks / Trade-offs

- [After Ctrl+A, dragging on land moves the map's contents instead of panning] → Undo, Escape, or pan with Space or the middle button.
- [Half of an object is not always what the user means] → Shift+click adjusts the selection before moving it.
- [A wide spread of copies pasted near the edge is partly out of view] → They are selected, and zooming out shows them.
