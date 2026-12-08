# Spec Delta

## ADDED Requirements

### Requirement: Local edits
The system SHALL keep line irregularities and symbols unchanged away from the part of an object being edited.

#### Scenario: Coast is reshaped
- **WHEN** the user moves one point of a coastline
- **THEN** the coastline changes only near that point

#### Scenario: Forest is reshaped
- **WHEN** the user enlarges part of a forest
- **THEN** trees that were already there stay where they were

#### Scenario: Object is moved
- **WHEN** the user moves a whole object
- **THEN** its irregularities and symbols move with it unchanged

### Requirement: Joined land
The system SHALL draw overlapping landmasses as one, without a coastline between them.

#### Scenario: Landmasses overlap
- **WHEN** two landmasses overlap
- **THEN** one coastline surrounds both

### Requirement: Joined water
The system SHALL draw rivers flowing into lakes or the sea, and overlapping lakes, without a shoreline between them.

#### Scenario: River meets a lake
- **WHEN** a river enters or leaves a lake
- **THEN** their water joins without a line across it

#### Scenario: River meets the sea
- **WHEN** a river crosses a coastline
- **THEN** its water joins the sea and its banks stop at the coast

#### Scenario: Lakes overlap
- **WHEN** two lakes overlap
- **THEN** one shoreline surrounds both

### Requirement: Forest density
The system SHALL fill forests with trees at the same density whatever their size.

#### Scenario: Forests of different sizes
- **WHEN** one forest covers about twice the area of another
- **THEN** it has about twice as many trees of similar size

## MODIFIED Requirements

### Requirement: Pan and zoom
The system SHALL let the user pan by dragging and zoom with the mouse wheel, keeping the map point under the cursor fixed while zooming. With the Select tool, dragging pans unless it starts on the selected object. With any tool, dragging pans with the middle mouse button or while Space is held.

#### Scenario: Panning
- **WHEN** the user drags with the Select tool, starting anywhere except on the selected object
- **THEN** the map moves with the cursor

#### Scenario: Panning with any tool
- **WHEN** the user drags with the middle mouse button, or holds Space and drags
- **THEN** the map moves with the cursor and nothing is drawn or changed

#### Scenario: Zooming
- **WHEN** the user turns the mouse wheel over a point on the map
- **THEN** the map scales and that point stays under the cursor
