# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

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
