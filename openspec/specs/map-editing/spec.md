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
The system SHALL let the user move, add and remove the points of the selected object, unless it is locked.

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
The system SHALL let the user move the selected object by dragging it, unless it is locked.

#### Scenario: Object is dragged
- **WHEN** the user drags the selected object away from its points
- **THEN** the whole object moves with the cursor without changing shape

#### Scenario: Land is moved
- **WHEN** the user moves land that has rivers on it
- **THEN** only the land moves

### Requirement: Delete objects
The system SHALL delete the selected object when the user presses Delete, unless it is locked.

#### Scenario: Object is deleted
- **WHEN** the user presses Delete with an object selected
- **THEN** that object disappears and nothing is selected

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
The system SHALL keep up with the cursor while reshaping an object on a map with 200 objects at 1920x1080 on the user's computer.

#### Scenario: Large map is edited
- **WHEN** the user continuously drags a point of a landmass for 10 seconds on a map with 200 objects
- **THEN** at least 95% of frames take 33 ms or less to produce

### Requirement: Lock objects
The system SHALL let the user lock and unlock the selected object, and keep locked objects from being moved, reshaped, reversed or deleted.

#### Scenario: Object is locked
- **WHEN** the user locks the selected object
- **THEN** it stays selected and is shown as locked, and undoing unlocks it

#### Scenario: Locked object is dragged
- **WHEN** the user drags anywhere on a selected locked object, including its points or name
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
