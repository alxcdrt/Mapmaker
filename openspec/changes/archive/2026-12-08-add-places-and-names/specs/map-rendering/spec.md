# Spec Delta

## ADDED Requirements

### Requirement: Place symbols
The system SHALL draw places as ink symbols in front of land, water and trees, with a distinct symbol for each kind.

#### Scenario: Places are shown
- **WHEN** a map has a city, a town and one of each point of interest
- **THEN** each can be told apart, and the city is larger than the town

#### Scenario: Places overlap
- **WHEN** two place symbols overlap
- **THEN** the one lower on the map covers the one behind it

### Requirement: Readable lettering
The system SHALL draw names and labels in front of everything else, with a parchment edge that separates them from what is behind.

#### Scenario: Name crosses a forest
- **WHEN** a name or label lies over trees or lines
- **THEN** a parchment edge around its letters keeps it readable

#### Scenario: Letters are close together
- **WHEN** the letters of a label nearly touch
- **THEN** the edge of one letter does not cover another letter

### Requirement: Long labels
The system SHALL draw labels that are longer than their line by continuing straight past both ends.

#### Scenario: Text outgrows its line
- **WHEN** a label's text is longer than its line
- **THEN** the whole text is shown, centered on the line and continuing straight past its ends
