# Proposal

## Why

A map has no edge: sea continues in every direction, and an export shows whatever the window does. A border makes it a finished sheet, and is the last item on the user's original list of features.

## What Changes

- Add a Border tool that frames part of the world, in one of three styles. Everything outside the border is hidden, so land can run off the edge.
- Let users resize, move and delete the border.
- Export the whole bordered map, whatever the window shows. A separate command still exports the visible part.
- Add a Compass Rose tool and a Title tool for decorating the map.
- Save maps in a new file version; existing maps still open, without a border.

Out of scope: borders that are not rectangles; grids, coordinates and scale bars; legends; custom sheet sizes such as A4; several designs of compass rose or title.

## Capabilities

### New Capabilities

- `map-border`: framing a map, changing its border, and what happens outside it.
- `map-ornaments`: compass roses and titles.

### Modified Capabilities

- `image-export`: maps with a border are exported whole.
- `map-rendering`: a border hides lettering that reaches past it, and a title hides what is behind it.

## Impact

- `map-core`: three new kinds of objects, their tools and selection, and the file version.
- `mapmaker`: drawing, zooming out far enough to see the border, exports of a given area, and new toolbar and side panel items.
- Maps without these objects look and export the same.
- Maps saved after this change cannot be opened by the version before it.
