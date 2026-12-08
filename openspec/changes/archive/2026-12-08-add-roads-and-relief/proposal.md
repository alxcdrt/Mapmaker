# Proposal

## Why

Places on a map are not yet connected, and the land is flat. Roads show how people travel, and mountains and hills explain why they go around. They complete the features first asked for.

## What Changes

- Add a Road tool that draws a line, which can be changed between a road and a trail.
- Draw a bridge by itself wherever a road crosses a river. It follows when either one moves. Trails ford rivers instead.
- Add Mountains and Hills tools that fill a drawn outline with symbols, like Forest does.
- Leave out trees, mountains and hills that would cover a road, so roads pass through them.
- Let users select, reshape, move and delete roads, mountains and hills like other objects.
- Save maps in a new file version; existing maps still open.

Out of scope: bridges as objects of their own with notes; bridges over lakes or sea; tunnels; roads that snap to places or move with them; routes or distances; placing mountains one at a time; heights, contours or shading.

## Capabilities

### New Capabilities

- `map-roads`: drawing and changing roads and trails, and how they cross rivers, forests and relief.
- `map-relief`: drawing and changing mountains and hills.

### Modified Capabilities

None. Existing requirements on editing, overlapping symbols, stable appearance and files apply to the new objects as they are.

## Impact

- `map-core`: new kinds of object, tools and file version.
- `mapmaker`: new symbols and layers; trees and relief drawn together in order of height; toolbar and side panel.
- Forests look the same unless a road crosses them.
- Maps saved after this change cannot be opened by the version before it.
