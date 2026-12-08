# Spec Delta

## Purpose

Displays a fictional world map in a hand-drawn ink-and-parchment style and lets the user move around it.

## ADDED Requirements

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
The system SHALL let the user pan by dragging and zoom with the mouse wheel, keeping the map point under the cursor fixed while zooming.

#### Scenario: Panning
- **WHEN** the user drags the map
- **THEN** the map moves with the cursor

#### Scenario: Zooming
- **WHEN** the user turns the mouse wheel over a point on the map
- **THEN** the map scales and that point stays under the cursor

### Requirement: Smooth navigation
The system SHALL sustain 60 frames per second while panning and zooming a map with 2,000 symbols at 1920x1080 on the user's computer.

#### Scenario: Large map is navigated
- **WHEN** the user continuously pans and zooms a map with 2,000 symbols for 10 seconds
- **THEN** at least 95% of frames take 16.7 ms or less to produce
