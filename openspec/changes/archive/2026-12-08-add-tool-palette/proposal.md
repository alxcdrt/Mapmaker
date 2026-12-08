# Proposal

## Why

The 16 tools are words in one row with the file commands and Undo and Redo. The row is wider than the window Mapmaker opens with, so it wraps, and finding a tool means reading through it.

## What Changes

- Move the tools from the top into a narrow column on the left, as icons, two to a row.
- Group them: Select; land and water; terrain; people; decoration.
- Show a tool's name and key at once when the mouse is over its icon.

File commands, Undo and Redo stay at the top. The tools, what they do and their keys stay the same.

Out of scope: icons for the commands at the top, names beside the icons, and moving, resizing or hiding the column.

## Capabilities

### New Capabilities

- `tool-palette`: how tools are shown and chosen.

### Modified Capabilities

None.

## Impact

- `mapmaker`: the toolbar, a new column, and drawings for the icons. The map loses about 80 pixels of width.
- `README.md`: the description of the tools.
- `map-core` and map files do not change.
