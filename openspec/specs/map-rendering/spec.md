# map-rendering Specification

## Purpose

Displays a fictional world map in a hand-drawn ink-and-parchment style and lets the user move around it.

## Requirements

### Requirement: Parchment map display
The system SHALL display land, water, rivers, symbols and labels in ink on a parchment background.

#### Scenario: Map is opened
- **WHEN** the user opens a map containing a coastline, a river, a forest and labels
- **THEN** all of them are visible in ink on a parchment background
- **AND** land and water can be told apart

### Requirement: Hand-drawn lines
The system SHALL draw coastlines and rivers as irregular ink strokes rather than mechanically smooth lines.

#### Scenario: Coastline is drawn
- **WHEN** a map with a coastline is displayed
- **THEN** the coastline varies irregularly along its length and closes without a visible gap or jump

#### Scenario: River is drawn
- **WHEN** a map with a river is displayed
- **THEN** the river widens from its source to its mouth

### Requirement: Stable appearance
The system SHALL draw the same map identically every time, including line irregularities and symbol positions.

#### Scenario: Map is reopened
- **WHEN** the user closes the application and opens the same map again
- **THEN** every line and symbol has the same shape and position as before

#### Scenario: View changes
- **WHEN** the user pans or zooms and then returns to the original view
- **THEN** lines and symbols have not changed shape or position on the map

### Requirement: Symbol overlap
The system SHALL draw symbols lower on the map in front of those higher up, hiding the parts they cover.

#### Scenario: Symbols overlap
- **WHEN** two forest symbols overlap
- **THEN** the one lower on the map covers the one behind it

### Requirement: Curved labels
The system SHALL draw labels along a curved path with evenly spaced letters that follow the curve.

#### Scenario: Label follows a curve
- **WHEN** a label is attached to a curved path long enough to hold it
- **THEN** each letter is rotated to follow the curve, with even spacing and no overlapping letters

#### Scenario: Label is magnified
- **WHEN** the user zooms in on a label
- **THEN** its letter edges stay smooth, without visible pixels or facets

### Requirement: Pan and zoom
The system SHALL let the user pan by dragging and zoom with the mouse wheel, keeping the map point under the cursor fixed while zooming. With the Select tool, dragging pans unless it starts on a selected object that is not locked or Shift is held. With any tool, dragging pans with the middle mouse button or while Space is held.

#### Scenario: Panning
- **WHEN** the user drags with the Select tool, without Shift, starting anywhere except on a selected object that is not locked
- **THEN** the map moves with the cursor

#### Scenario: Panning with any tool
- **WHEN** the user drags with the middle mouse button, or holds Space and drags
- **THEN** the map moves with the cursor and nothing is drawn, selected or changed

#### Scenario: Zooming
- **WHEN** the user turns the mouse wheel over a point on the map
- **THEN** the map scales and that point stays under the cursor

### Requirement: Smooth navigation
The system SHALL sustain 60 frames per second while panning and zooming a map with 2,000 symbols at 1920x1080 on the user's computer.

#### Scenario: Large map is navigated
- **WHEN** the user continuously pans and zooms a map with 2,000 symbols for 10 seconds
- **THEN** at least 95% of frames take 16.7 ms or less to produce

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

### Requirement: Place symbols
The system SHALL draw places as ink symbols in front of land, water and trees, with a distinct symbol for each kind.

#### Scenario: Places are shown
- **WHEN** a map has a city, a town and one of each point of interest
- **THEN** each can be told apart, and the city is larger than the town

#### Scenario: Places overlap
- **WHEN** two place symbols overlap
- **THEN** the one lower on the map covers the one behind it

### Requirement: Readable lettering
The system SHALL draw names and labels in front of everything else except titles and the border, with a parchment edge that separates them from what is behind.

#### Scenario: Name crosses a forest
- **WHEN** a name or label lies over trees or lines
- **THEN** a parchment edge around its letters keeps it readable

#### Scenario: Letters are close together
- **WHEN** the letters of a label nearly touch
- **THEN** the edge of one letter does not cover another letter

#### Scenario: Title covers a label
- **WHEN** a title's panel lies over a name or label
- **THEN** the panel hides the part it covers

### Requirement: Long labels
The system SHALL draw labels that are longer than their line by continuing straight past both ends.

#### Scenario: Text outgrows its line
- **WHEN** a label's text is longer than its line
- **THEN** the whole text is shown, centered on the line and continuing straight past its ends
