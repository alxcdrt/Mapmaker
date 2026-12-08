# Proposal

## Why

Clicking or drawing land leaves it selected, and the next drag inside it moves all of it. It is easy to do this by mistake when meaning to pan, especially with large objects that fill the window.

## What Changes

- Let users lock any object from the side panel, and unlock it there.
- A locked object cannot be moved, reshaped, reversed, redrawn or deleted. Dragging on it pans the map.
- It can still be selected, and its name, notes, color and size can still be changed.
- Show that the selected object is locked.

Out of scope: locking several objects at once, or every object of a kind; clicks that pass through locked objects; a keyboard shortcut.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `map-editing`: objects can be locked, which prevents selecting points, reshaping, moving and deleting.
- `map-rendering`: dragging on a locked object pans.
- `map-border`: a locked border cannot be redrawn.

## Impact

- `map-core`: a new property of objects, and the editor's drags and commands.
- `mapmaker`: the side panel and how the selection is shown.
- Existing maps open with everything unlocked.
