# Design

## Context

Every way of changing an object's position or shape goes through a few methods of the editor: `grab` starts drags, and double clicks, right clicks, reversing, deleting and drawing the border have one method each. See proposal.md for motivation.

## Goals / Non-Goals

**Goals:**
- One rule that holds for every kind of object, including those added later.

**Non-Goals:**
- Protecting the document itself. Undo and redo still restore earlier states, whatever is locked now.

## Decisions

### A property of objects

`Object` gains `locked`, left out of files when false and false when missing. It does not affect how an object looks, so locking redraws nothing on the map.

Alternative: a set of locked IDs in the editor. It would need its own undo and place in the file.

### The file version stays 5

Files with the new property can be read by the version before it, which ignores it. Raising the version would refuse such maps for no benefit; the cost is that saving with an older version unlocks everything.

### What is blocked

`grab` returns false for a locked object, which already means that the drag pans. Adding and removing points, reversing, deleting and drawing over the border check the property too. Changes made in the panel do not, including a country's Bring to Front.

### Showing it

The selection's outline or box is blue instead of red, and handles are not drawn. Browns would be lost against ink. Without the color, a locked place would look like any other.

### Locking

A Locked checkbox below the object's ID, for every kind. Toggling it ends any typing first, so that it is a step of its own for undo.

## Risks / Trade-offs

- [The user wonders why Delete does nothing] → The panel shows that the object is locked, and the selection's color differs.
