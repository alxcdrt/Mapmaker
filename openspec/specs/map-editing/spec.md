# map-editing Specification

## Purpose

Lets users draw a fictional world by hand and change any part of it afterwards.

## Requirements

### Requirement: Draw areas
The system SHALL provide Land, Lake and Forest tools that create an area from an outline the user draws by dragging, closing it when the drag ends.

#### Scenario: Area is drawn
- **WHEN** the user draws an outline with the Land, Lake or Forest tool and releases the mouse button
- **THEN** the outline closes and an object of that kind appears and is selected

### Requirement: Draw rivers
The system SHALL provide a River tool that creates a river from a line the user draws by dragging from source to mouth.

#### Scenario: River is drawn
- **WHEN** the user drags a line with the River tool and releases the mouse button
- **THEN** a river appears along it, widening from start to end, and is selected

#### Scenario: River direction is reversed
- **WHEN** the user reverses the selected river
- **THEN** its source and mouth swap places

### Requirement: Drawing feedback
The system SHALL show the line while it is being drawn and let the user abandon it.

#### Scenario: Drawing is cancelled
- **WHEN** the user presses Escape while drawing
- **THEN** the line disappears and no object is created

#### Scenario: Drawing is too small
- **WHEN** the user clicks or draws less than 8 screen pixels across
- **THEN** no object is created

### Requirement: Select objects
The system SHALL provide a Select tool that selects the frontmost object under the cursor and shows its outline, and its points unless it is locked.

#### Scenario: Object is clicked
- **WHEN** the user clicks where a forest lies on land
- **THEN** the forest is selected and the land is not

#### Scenario: Thin object is clicked
- **WHEN** the user clicks within 6 screen pixels of a river
- **THEN** the river is selected

#### Scenario: Empty space is clicked
- **WHEN** the user clicks where there is no object
- **THEN** nothing is selected

#### Scenario: Locked object is clicked
- **WHEN** the user clicks a locked object
- **THEN** it is selected, and its outline is shown in a different color without points

### Requirement: Reshape objects
The system SHALL let the user move, add and remove the points of the selected object, unless it is locked or several objects are selected.

#### Scenario: Point is moved
- **WHEN** the user drags a point of the selected object
- **THEN** the object's shape follows the cursor

#### Scenario: Point is added
- **WHEN** the user double-clicks the outline of the selected object
- **THEN** a point is added there

#### Scenario: Point is removed
- **WHEN** the user right-clicks a point of the selected object
- **THEN** that point is removed

#### Scenario: Too few points would remain
- **WHEN** the user tries to remove a point from an area with three points or a river with two
- **THEN** the object does not change

### Requirement: Move objects
The system SHALL let the user move the selected objects by dragging one of them, except those that are locked.

#### Scenario: Object is dragged
- **WHEN** the user drags the selected object away from its points
- **THEN** the whole object moves with the cursor without changing shape

#### Scenario: Several objects are dragged
- **WHEN** several objects are selected and the user drags one that is not locked, anywhere on it
- **THEN** all of them that are not locked move together, and undoing puts them back as one change

#### Scenario: Moving is cancelled
- **WHEN** the user presses Escape while dragging several objects
- **THEN** they all return to where they were

#### Scenario: Land is moved
- **WHEN** the user moves land that has rivers on it and is selected alone
- **THEN** only the land moves

### Requirement: Delete objects
The system SHALL delete the selected objects when the user presses Delete, except those that are locked.

#### Scenario: Object is deleted
- **WHEN** the user presses Delete with an object selected
- **THEN** that object disappears and nothing is selected

#### Scenario: Several objects are deleted
- **WHEN** the user presses Delete with several objects selected
- **THEN** those that are not locked disappear, those that are locked stay selected, and undoing brings all of them back as one change

### Requirement: Undo and redo
The system SHALL let the user undo and redo at least the last 100 changes, treating each drawing, drag, deletion or notes edit as one change.

#### Scenario: Change is undone and redone
- **WHEN** the user drags a point, then undoes and redoes
- **THEN** undoing returns the point to where the drag began and redoing puts it back

#### Scenario: New change after undoing
- **WHEN** the user undoes a change and makes a different one
- **THEN** the undone change can no longer be redone

#### Scenario: Map is replaced
- **WHEN** the user opens or creates a map
- **THEN** changes to the previous map can no longer be undone

### Requirement: Object identity
The system SHALL give every object an ID that is unique in its map, never changes and is never reused.

#### Scenario: Object is edited
- **WHEN** an object is changed, saved and reopened
- **THEN** it keeps the same ID

#### Scenario: Object is deleted
- **WHEN** an object is deleted and another is created
- **THEN** the new object has a different ID

#### Scenario: Deletion is undone
- **WHEN** the user undoes deleting an object
- **THEN** it returns with its original ID

### Requirement: Object notes
The system SHALL let the user write multi-line notes on the selected object.

#### Scenario: Notes are written
- **WHEN** the user writes notes on an object, selects another object and returns
- **THEN** the notes are shown as written

#### Scenario: Keys are pressed while writing
- **WHEN** the user presses Delete or a tool's shortcut letter while writing notes
- **THEN** only the notes are affected

### Requirement: Responsive editing
The system SHALL keep up with the cursor while reshaping an object, or moving many, on a map with 200 objects at 1920x1080 on the user's computer.

#### Scenario: Large map is edited
- **WHEN** the user continuously drags a point of a landmass for 10 seconds on a map with 200 objects
- **THEN** at least 95% of frames take 33 ms or less to produce

#### Scenario: Whole map is moved
- **WHEN** the user selects everything on a map with 200 objects and drags it for 10 seconds
- **THEN** at least 95% of frames take 33 ms or less to produce

### Requirement: Lock objects
The system SHALL let the user lock and unlock the selected objects, and keep locked objects from being moved, reshaped, reversed or deleted.

#### Scenario: Object is locked
- **WHEN** the user locks the selected object
- **THEN** it stays selected and is shown as locked, and undoing unlocks it

#### Scenario: Several objects are locked or unlocked
- **WHEN** several objects are selected and the user locks or unlocks them
- **THEN** all of them are locked or unlocked as one change, and stay selected

#### Scenario: Only some are locked
- **WHEN** some of the selected objects are locked and others are not
- **THEN** the panel shows this, and using it locks all of them

#### Scenario: Locked object is dragged
- **WHEN** the user drags anywhere on a selected locked object, including its points or name, where no other selected object is
- **THEN** the map pans and the object does not change

#### Scenario: Locked object is reshaped or reversed
- **WHEN** the user double-clicks the outline of a selected locked object or right-clicks where one of its points is
- **THEN** the object does not change, and reversing it is not offered

#### Scenario: Locked object is deleted
- **WHEN** the user presses Delete with a locked object selected
- **THEN** the object stays and remains selected

#### Scenario: Locked object's details are changed
- **WHEN** the user changes the name, notes, color, style or size of a locked object
- **THEN** it changes as it would if it were unlocked

#### Scenario: Object is unlocked
- **WHEN** the user clicks a locked object and unlocks it
- **THEN** it can be moved, reshaped and deleted again

#### Scenario: Map with locked objects is reopened
- **WHEN** the user saves a map and opens it again
- **THEN** the same objects are locked

#### Scenario: Map from before locking is opened
- **WHEN** the user opens a map saved before objects could be locked
- **THEN** every object is unlocked

### Requirement: Select several objects
The system SHALL let the user select several objects at once with the Select tool, and show the outline of each without points. Holding Shift adds to the selection.

#### Scenario: Object is added
- **WHEN** the user holds Shift and clicks an object that is not selected
- **THEN** it is selected along with what already was, even if it is locked

#### Scenario: Object is taken out
- **WHEN** the user holds Shift and clicks an object that is selected
- **THEN** it is no longer selected and the others still are

#### Scenario: Empty space is clicked with Shift
- **WHEN** the user holds Shift and clicks where there is no object
- **THEN** the selection does not change

#### Scenario: Box is dragged
- **WHEN** the user holds Shift and drags with the Select tool, starting anywhere
- **THEN** a box is shown, and on release every unlocked object lying entirely inside it is added to the selection

#### Scenario: Name sticks out of the box
- **WHEN** a place's symbol or a country's outline is inside the box and its name is not
- **THEN** the place or country is added to the selection

#### Scenario: Box is cancelled
- **WHEN** the user presses Escape while dragging a box
- **THEN** the box disappears and the selection does not change

#### Scenario: Everything is selected
- **WHEN** the user presses Ctrl+A while not typing
- **THEN** the Select tool is chosen and every unlocked object is selected, and nothing else

#### Scenario: One of several is clicked
- **WHEN** several objects are selected and the user clicks one without Shift
- **THEN** only the object clicked is selected

#### Scenario: Several are shown in the panel
- **WHEN** several objects are selected
- **THEN** the panel shows how many and whether they are locked, instead of one object's details

#### Scenario: Selected objects disappear
- **WHEN** undoing or redoing removes some of the selected objects
- **THEN** the others stay selected

### Requirement: Select everything on an area
The system SHALL offer, when one landmass or country is selected, to select it together with every object that is more than half on it.

#### Scenario: Island is selected
- **WHEN** the user selects land and chooses Select Everything On It
- **THEN** the land and the rivers, lakes, forests, relief, roads, countries, places and lettering mostly on it are selected

#### Scenario: River reaches the sea
- **WHEN** a river or country on the land continues a little past the coast
- **THEN** it is selected too

#### Scenario: Object is mostly elsewhere
- **WHEN** more than half of a road, name or country is off the land
- **THEN** it is not selected

#### Scenario: Harbor's name is over the sea
- **WHEN** a place's symbol is on the land and its name is not
- **THEN** the place is selected

#### Scenario: Something is locked
- **WHEN** the land or country, or an object on it, is locked
- **THEN** that object is left out of the selection

#### Scenario: Nothing can be selected
- **WHEN** the land or country is locked and has nothing unlocked on it
- **THEN** the selection does not change

### Requirement: Copy and paste objects
The system SHALL let the user copy the selected objects, except the border, and paste them at the mouse as new objects, in the same map or another one.

#### Scenario: Objects are pasted
- **WHEN** the user selects objects, presses Ctrl+C, moves the mouse over the map and presses Ctrl+V
- **THEN** copies appear centered on the mouse, arranged as the originals were, and only they are selected, ready to be dragged

#### Scenario: Mouse is not over the map
- **WHEN** the user pastes while the mouse is not over the map
- **THEN** the copies appear in the middle of the visible part of the map

#### Scenario: Copies look the same
- **WHEN** objects are pasted
- **THEN** they have the shapes, irregularities, symbols, names, styles and notes of the originals, but are unlocked and have new IDs

#### Scenario: Objects are pasted into another map
- **WHEN** the user copies objects, opens another map, in this window or another, and pastes
- **THEN** the copies appear in that map

#### Scenario: Pasting is undone
- **WHEN** the user undoes pasting
- **THEN** all the copies disappear as one change

#### Scenario: Border is selected too
- **WHEN** the user copies a selection that includes the border
- **THEN** everything but the border is copied

#### Scenario: There is nothing to copy
- **WHEN** the user presses Ctrl+C with nothing selected, or only the border
- **THEN** what was copied before can still be pasted

#### Scenario: Something else was copied
- **WHEN** the user pastes after copying something that is not map objects, or is damaged
- **THEN** the map does not change

#### Scenario: Text is being typed
- **WHEN** the user presses Ctrl+A, Ctrl+C, Ctrl+V or Ctrl+D while typing a name or notes
- **THEN** no object is selected, copied, pasted or duplicated

### Requirement: Duplicate objects
The system SHALL duplicate the selected objects, except the border, when the user presses Ctrl+D, leaving what was copied unchanged.

#### Scenario: Objects are duplicated
- **WHEN** the user presses Ctrl+D with objects selected
- **THEN** copies like pasted ones appear a little below and to the right of the originals, only they are selected, and undoing removes them as one change
