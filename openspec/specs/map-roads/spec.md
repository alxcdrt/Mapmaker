# map-roads Specification

## Purpose

Lets users connect the places of their world with roads and trails that cross its rivers, forests and mountains.

## Requirements

### Requirement: Draw roads
The system SHALL provide a Road tool that creates a road along a line the user draws by dragging.

#### Scenario: Road is drawn
- **WHEN** the user drags a line with the Road tool and releases the mouse button
- **THEN** a road appears along it and is selected

#### Scenario: Drawing is cancelled
- **WHEN** the user presses Escape while drawing a road
- **THEN** no road is created

### Requirement: Roads and trails
The system SHALL let the user change a road into a trail and back without losing its ID, notes or line, and draw the two differently.

#### Scenario: Road becomes a trail
- **WHEN** the user changes the selected road into a trail
- **THEN** it is drawn as a dashed line and keeps its ID, notes and points

#### Scenario: Change is undone
- **WHEN** the user changes a road into a trail and undoes
- **THEN** it is a road again

### Requirement: Select and reshape roads
The system SHALL let the user select a road by clicking near its line, behind labels and places and in front of everything else, and reshape it like a river.

#### Scenario: Road in a forest is clicked
- **WHEN** the user clicks within 6 screen pixels of a road that runs through a forest
- **THEN** the road is selected

#### Scenario: Place on a road is clicked
- **WHEN** the user clicks the symbol of a place that stands on a road
- **THEN** the place is selected

#### Scenario: Too few points would remain
- **WHEN** the user tries to remove a point from a road with two points
- **THEN** the road does not change

### Requirement: Joined roads
The system SHALL draw crossing roads as joined, without an edge of one running across the other.

#### Scenario: Roads cross
- **WHEN** two roads cross or one ends on another
- **THEN** their surfaces join without a line between them

### Requirement: Bridges
The system SHALL draw a bridge wherever a road crosses a river, without the user placing it.

#### Scenario: Road crosses a river
- **WHEN** a road crosses a river
- **THEN** a bridge spans the river from bank to bank in the direction of the road

#### Scenario: River is moved
- **WHEN** the user reshapes or moves the road or the river
- **THEN** the bridge follows the crossing, or disappears if they no longer cross

#### Scenario: Trail crosses a river
- **WHEN** a trail crosses a river
- **THEN** no bridge is drawn and the trail is interrupted by the water

### Requirement: Clear roads
The system SHALL leave out the trees, mountains and hills that would cover a road or trail.

#### Scenario: Road enters a forest
- **WHEN** a road is drawn through a forest
- **THEN** no tree covers the road, and trees away from it stay where they were

#### Scenario: Road is removed
- **WHEN** the user moves or deletes a road that ran through a forest
- **THEN** the trees it had displaced return where they were
