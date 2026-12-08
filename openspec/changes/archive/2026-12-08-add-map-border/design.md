# Design

## Context

The sea is one huge rectangle and `MAP_SIZE` (2000 x 1400) only sets the first view. In a wide window users see, and may already have drawn on, areas beyond it. Objects are drawn in layers; exports draw any `View` at any size, in tiles. See proposal.md for motivation.

## Goals / Non-Goals

**Goals:**
- Reuse what objects already have: IDs, notes, undo, files, selection and the side panel.
- Leave every existing map exactly as it is.

**Non-Goals:**
- A page layout: the border is a thing on the map, not a sheet with margins and a paper size.

## Decisions

### The border is an object

```
Shape::Border { style: lines | scale | ornate }   two points: opposite corners
Shape::Compass { size }                           one point: its middle
Shape::Title { text, size }                       one point: the middle of its panel
```

A map has at most one border; files with more are refused. Drawing again changes the existing one, so its ID, style and notes stay.

Alternative: a setting of the map. It would need its own undo, file format and panel.

Alternative: a fixed border at `MAP_SIZE`. It would cut off drawings that are already outside, and worlds differ in shape.

### Resizing

The border shows eight handles, computed from its two corners. Dragging one changes the coordinates it stands for, limited so that sides stay 200 units apart. Points cannot be added or removed.

### Styles

| Style | Looks like |
|---|---|
| Lines | A thick and a thin ink line |
| Scale | Alternating ink and parchment blocks between lines, as on sea charts; fitted to a whole number per side |
| Ornate | Lines with a flourish in each corner |

The two corners mark the inner edge. The band is 50 units wide and lies outside it, so that a border hides none of what was framed.

### Drawing order

The compass rose comes after country colors and before places, so that it is uncolored and behind names. Titles come after lettering. The border comes last: four rectangles of parchment reaching as far as the sea does, then the band.

Alternative: clip the map with the stencil. Covering is simpler and gives the same result.

### Title panel

A parchment scroll with curled ends, sized from the width of its lettering, which uses the existing font. New titles contain "New map", selected for typing, as new labels do.

### Selection

From the front: the band of the border; nothing, if outside it; titles; lettering; places; compass roses; then as before. The selected object's handles still work outside the border.

### View and export

The view that fits the map becomes that of the border plus its band, if there is one. Zooming out is limited to the wider of this and the usual view; zooming in is unchanged. Only opening a map moves the view; drawing a border does not.

Export PNG draws the border's outer rectangle at 8000 pixels along its longer side. While there is a border, Export View appears beside it and does what Export PNG does without one.

### Window

Keys: E for Border (edge), W for Compass Rose (wind rose), I for Title.

### File version 5

Earlier versions are read as they are. A version 4 file is saved as a test before the format changes.

## Risks / Trade-offs

- [The border or ornaments do not suit the style] → The user checks them before the tools are built.
- [Zooming is clamped abruptly when a large border is deleted] → Accepted; the next zoom adjusts it.
- [Objects hidden outside the border are forgotten] → They return when the border is enlarged or deleted.
- [The toolbar now has 16 tools] → It wraps in narrow windows; regrouping it is a separate change.
