# map-border Specification

## Purpose

Lets users turn their map into a finished sheet with a decorative border around it.

## Requirements

### Requirement: Draw a border
The system SHALL provide a Border tool that frames the rectangle between the two corners of the user's drag, unless the map has a locked border.

#### Scenario: Border is drawn
- **WHEN** the user drags from one corner to the opposite one with the Border tool
- **THEN** the border is shown as it is dragged, and is selected when the mouse button is released

#### Scenario: Border is drawn again
- **WHEN** the user draws a border on a map that has one
- **THEN** the map's border moves to the new rectangle, and undoing puts it back

#### Scenario: Drawing is cancelled or too small
- **WHEN** the user presses Escape while drawing a border, or drags less than 200 map units in either direction
- **THEN** the map does not change

#### Scenario: Border is locked
- **WHEN** the user draws a border on a map whose border is locked
- **THEN** the border does not change, and is selected so that it can be unlocked

### Requirement: Outside the border
The system SHALL hide everything outside the border behind plain parchment, without changing it.

#### Scenario: Land crosses the border
- **WHEN** land, a label or any other object extends past the border
- **THEN** only the part inside the border is visible

#### Scenario: Border is removed
- **WHEN** the user deletes the border
- **THEN** everything it hid is visible again

#### Scenario: Outside is clicked
- **WHEN** the user clicks outside the border
- **THEN** nothing hidden there is selected

### Requirement: Border styles
The system SHALL draw the border in ink in one of at least three styles that the user can choose from.

#### Scenario: Style is chosen
- **WHEN** the user chooses another style for the border
- **THEN** the border changes to it and undoes as one change

### Requirement: Change the border
The system SHALL let the user select, resize, move and delete the border.

#### Scenario: Border is clicked
- **WHEN** the user clicks the border
- **THEN** it is selected, whatever lies behind it

#### Scenario: Inside is clicked
- **WHEN** the user clicks inside the border, away from the border itself
- **THEN** the border is not selected

#### Scenario: Corner or side is dragged
- **WHEN** the user drags a handle on a corner or side of the selected border
- **THEN** that corner or side follows, the border stays a rectangle of at least 200 map units in each direction, and nothing else on the map moves

#### Scenario: Border is moved
- **WHEN** the user drags the selected border away from its handles
- **THEN** it moves without changing size

### Requirement: See the whole border
The system SHALL let the user zoom out until the whole border is visible, and show all of it when a map is opened.

#### Scenario: Map with a large border is opened
- **WHEN** the user opens a map whose border is larger than the usual view
- **THEN** the whole border is visible
