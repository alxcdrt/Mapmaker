# Design

## Context

Forests are areas whose trees come from `scatter`, which depends only on position, so edits are local. All trees are instances of one mesh in one buffer, sorted by height and inserted after `BEHIND_TREES`. Objects' triangles are cached in a `Part`; a river's part also depends on the land near it. Rivers are lines whose width grows along their length.

## Goals / Non-Goals

**Goals:**
- Reuse outlines, scattering, caching and undo.
- Keep crossings correct while anything is edited, with nothing extra to save.

**Non-Goals:**
- A general system of dependencies between objects.

## Decisions

### Objects

```
Shape::Road { style: Road | Trail }
Shape::Mountains
Shape::Hills
```

A road has at least two points and little irregularity. Mountains and hills are areas with no irregular outline, like forests.

| Tool | Key |
|---|---|
| Road | D |
| Mountains | M |
| Hills | H |

The panel switches a road between road and trail, committing at once. There is one Road tool, as there is one Point of Interest tool.

### Bridges are drawn, not stored

A bridge is computed from where the center lines of a road and a river cross. Its span is the river's width there plus the banks, divided by the sine of the crossing angle and limited to three times the width, so that nearly parallel lines do not give huge bridges. Crossings closer than one span become one bridge.

Alternative: a Bridge tool. Bridges would have IDs and notes, but the user would have to place, turn and move each one. A named bridge can have a Marker place instead.

A trail's dashes simply stop at the water.

### Drawing order

River water, road edges, road surfaces, trails, bridges, then trees and relief, places, lettering. Edges and surfaces are separate layers so that crossings join, as for land. A road is a parchment strip with two thin ink edges; on top of water without a bridge, as at a lake, it stays visible.

### Crossings depend on neighbors

A road's part depends on the rivers near it, as a river's does on land. The comparison by pointer that decides whether to rebuild is generalized to a list of neighbors.

### Clearing symbols

A forest or relief part depends on the roads near it. A symbol is left out if the box of its picture, slightly reduced, touches a road's line. Testing the picture rather than its base matters because pictures rise above their base and would hide a road behind them. Symbols are compared only with road segments in nearby grid cells. Positions come from `scatter` as before, so removed symbols return when the road goes.

Alternative: draw roads over symbols. Simpler, but lines across treetops look wrong.

### Relief symbols

Three mountains and two hills are drawn in code: a parchment silhouette that hides what is behind, an ink outline, and shading strokes on the right. Mirroring and size variation come from `scatter`. The shape comes from a second hash, because the first has no bits to spare. Spacing is about 60 units for mountains and 40 for hills, against the trees' own. These values and the hash shape saved maps, so they are settled at the look checkpoint and do not change afterwards.

### One sorted list of symbols

All pictures go into one vertex and index buffer, and all symbols into one instance buffer sorted by height. Each run of the same picture is one draw call over a range of instances. Where kinds do not overlap much, runs are long; the worst case is one call per symbol, which is checked by the speed test.

### Selection order

Labels and names, places, roads, forests, hills, mountains, rivers, lakes, land.

### File version 3

Versions 1 and 2 are read as they are. A version 2 file is saved as a test before the format changes.

## Risks / Trade-offs

- [Symbols drawn in code look crude] → The user checks the look before the tools are built.
- [Roads clear too wide a gap among mountains, whose pictures are tall] → Judge at the checkpoint; reduce the box.
- [Interleaved symbols need many draw calls] → Measure with overlapping forests and mountains; if slow, merge the pictures into one mesh.
- [Dragging a road through a large forest rebuilds it every frame] → Grid lookup; measured by a check that drags a road.
- [Thin outlines hold few mountains] → Accepted; the user can widen the outline.
