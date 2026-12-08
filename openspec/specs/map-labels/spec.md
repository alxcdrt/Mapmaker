# map-labels Specification

## Purpose

Lets users write the names of regions, seas, rivers and other features along a curve.

## Requirements

### Requirement: Draw labels
The system SHALL provide a Label tool that creates a label along a line the user draws by dragging.

#### Scenario: Label is drawn
- **WHEN** the user drags a line with the Label tool
- **THEN** a label with placeholder text appears along it, is selected, and typing replaces the text

#### Scenario: Line is drawn from right to left
- **WHEN** the user draws a label's line from right to left
- **THEN** the text still reads from left to right

#### Scenario: Map is zoomed in
- **WHEN** the user draws labels at different zoom levels
- **THEN** each starts at a similar size on screen, within the allowed sizes

### Requirement: Edit labels
The system SHALL let the user change a label's text, size and letter spacing, showing the result at once.

#### Scenario: Text is changed
- **WHEN** the user edits the selected label's text
- **THEN** the label changes as it is typed and undoes as one change

#### Scenario: Size or spacing is changed
- **WHEN** the user adjusts the selected label's size or spacing
- **THEN** the label changes as it is adjusted and undoes as one change

#### Scenario: Label is reversed
- **WHEN** the user reverses the selected label
- **THEN** the text runs along its line in the other direction

#### Scenario: Keys are pressed while typing
- **WHEN** the user presses Delete or a tool's shortcut letter while typing a label's text
- **THEN** only the text is affected

### Requirement: Empty labels
The system SHALL keep labels without text findable on screen without showing them in exports.

#### Scenario: Text is removed
- **WHEN** the user removes all of a label's text
- **THEN** a faint line shows where it is on screen, can be clicked to select it, and does not appear in exports

### Requirement: Select and reshape labels
The system SHALL let the user select a label by clicking its letters, in front of everything else, and reshape its line like a river's.

#### Scenario: Letters are clicked
- **WHEN** the user clicks a label's letters with the Select tool
- **THEN** the label is selected

#### Scenario: Curve is changed
- **WHEN** the user moves, adds or removes a point of the selected label
- **THEN** the letters follow the new curve

#### Scenario: Too few points would remain
- **WHEN** the user tries to remove a point from a label with two points
- **THEN** the label does not change
