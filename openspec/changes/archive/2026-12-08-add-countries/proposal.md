# Proposal

## Why

A world's land is divided between powers, and stories depend on who rules where. Users cannot yet show this on a map. Countries as objects, rather than border lines alone, also give a later atlas something to describe.

## What Changes

- Add a Country tool that creates a country from an outline the user draws.
- Wash each country's land in a soft color that stops at the shore, and draw a border where it meets other land.
- Let countries overlap: the one in front sets the shared border, and any country can be brought to the front.
- Let each country have a name, shown on the map, that can be moved and resized.
- Let users choose each country's color from a small palette.
- Save maps in a new file version; existing maps still open.

Out of scope: regions or provinces inside countries; disputed areas; free choice of colors or border styles; names that curve (the Label tool does that); neighbors' outlines that move together; listing a country's cities.

## Capabilities

### New Capabilities

- `map-countries`: drawing and changing countries, and how their land, borders and names are shown.

### Modified Capabilities

None. Existing requirements on editing, readable lettering, exports and files apply to countries as they are.

## Impact

- `map-core`: a new kind of object, its tool and selection, changing which object is in front, and the file version.
- `mapmaker`: drawing on screen and in exports gains a stencil buffer and blending; new toolbar and side panel items.
- Maps without countries look the same.
- Maps saved after this change cannot be opened by the version before it.
