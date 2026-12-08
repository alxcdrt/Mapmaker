# map-ornaments Specification

## Purpose

Lets users decorate their map with a title and compass roses, as on old printed maps.

## Requirements

### Requirement: Add compass roses
The system SHALL provide a Compass Rose tool that adds a compass rose where the user clicks.

#### Scenario: Compass rose is added
- **WHEN** the user clicks the map with the Compass Rose tool
- **THEN** a compass rose appears there with north at the top, and is selected

#### Scenario: Compass rose is resized
- **WHEN** the user changes the size of the selected compass rose
- **THEN** it changes as it is adjusted and undoes as one change

### Requirement: Add titles
The system SHALL provide a Title tool that adds a title in a decorated panel where the user clicks.

#### Scenario: Title is added
- **WHEN** the user clicks the map with the Title tool
- **THEN** a title appears there, is selected, and its text can be typed at once

#### Scenario: Title is typed
- **WHEN** the user types the text of the title
- **THEN** the panel grows or shrinks to fit as it is typed, and all of the typing undoes as one change

#### Scenario: Title is resized
- **WHEN** the user changes the size of the selected title
- **THEN** its letters and panel change as it is adjusted and undo as one change

#### Scenario: Title is empty
- **WHEN** a title's text is empty
- **THEN** a small empty panel remains, so that it can be selected

### Requirement: Change ornaments
The system SHALL let the user select, move and delete compass roses and titles like places.

#### Scenario: Ornament is clicked
- **WHEN** the user clicks a compass rose or a title
- **THEN** it is selected, and not the land or sea behind it

#### Scenario: Place on a compass rose is clicked
- **WHEN** the user clicks a place or lettering drawn over a compass rose
- **THEN** the place or lettering is selected

#### Scenario: Ornament is dragged
- **WHEN** the user drags the selected compass rose or title
- **THEN** it moves with the cursor and undoes as one change
