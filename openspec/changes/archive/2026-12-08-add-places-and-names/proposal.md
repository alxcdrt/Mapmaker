# Proposal

## Why

Users can draw a world's land and water but cannot say what is there. Cities, points of interest and names turn a drawing into a place that stories can happen in.

## What Changes

- Add City, Town and Point of Interest tools that place an ink symbol with a click.
- Offer several point-of-interest symbols: castle, ruins, temple, tower and a plain marker.
- Let each place have a name, shown beside its symbol and movable.
- Add a Label tool for names along a curve, such as regions, seas and rivers.
- Let users select, edit and delete places and labels like other objects, including the labels already in maps.
- Draw a thin parchment edge around lettering so it stays readable over trees and lines.
- Keep drawing a label that is longer than its line, instead of hiding it.
- Save maps in a new file version; existing maps still open.

Out of scope: roads, bridges and mountains; names that follow the object they describe; importing symbols; choosing fonts or colors; avoiding overlaps automatically; searching.

## Capabilities

### New Capabilities

- `map-places`: placing and changing cities, towns and points of interest, with their names.
- `map-labels`: writing and changing names that follow a curve.

### Modified Capabilities

- `map-rendering`: symbols for places, readable lettering, and labels longer than their line.
- `map-files`: maps saved by earlier versions still open.

## Impact

- `map-core`: new kinds of object, tools and file version; label layout changes.
- `mapmaker`: new symbols, tools and side panel fields.
- Lettering already approved by the user gains an edge, so they check the look before the tools are built.
- Maps saved after this change cannot be opened by the version before it.
