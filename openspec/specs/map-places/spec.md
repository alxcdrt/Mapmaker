# map-places Specification

## Purpose

Lets users mark the cities, towns and points of interest of their world and name them.

## Requirements

### Requirement: Place cities, towns and points of interest
The system SHALL provide City, Town and Point of Interest tools that add a place where the user clicks.

#### Scenario: Place is added
- **WHEN** the user clicks the map with one of these tools
- **THEN** a place of that kind appears there, is selected, and its name can be typed at once

#### Scenario: Mouse moves during the click
- **WHEN** the user presses, drags and releases with one of these tools
- **THEN** one place appears where the button was released

#### Scenario: Placing is cancelled
- **WHEN** the user presses Escape before releasing the button
- **THEN** no place is added

### Requirement: Place names
The system SHALL show a place's name beside its symbol.

#### Scenario: Place is named
- **WHEN** the user types a name for the selected place
- **THEN** the name appears beside the symbol as it is typed

#### Scenario: Place has no name
- **WHEN** a place's name is empty
- **THEN** only its symbol is shown

#### Scenario: Naming is undone
- **WHEN** the user types a name, clicks elsewhere and undoes
- **THEN** the whole name is undone as one change

#### Scenario: Keys are pressed while naming
- **WHEN** the user presses Delete or a tool's shortcut letter while typing a name
- **THEN** only the name is affected

### Requirement: Move place names
The system SHALL let the user move a selected place's name separately from its symbol.

#### Scenario: Name is dragged
- **WHEN** the user drags the name of the selected place
- **THEN** the name moves and the symbol stays

#### Scenario: Symbol is dragged
- **WHEN** the user drags the symbol of the selected place
- **THEN** the symbol and name move together

### Requirement: Change kinds of place
The system SHALL let the user change a place's kind and symbol without losing its ID, name or notes.

#### Scenario: Town becomes a city
- **WHEN** the user changes a town to a city
- **THEN** its symbol changes and its ID, name, notes and position do not

#### Scenario: Symbol is chosen
- **WHEN** the user chooses another symbol for a point of interest
- **THEN** that symbol is shown

### Requirement: Select places
The system SHALL select a place when the user clicks its symbol or its name with the Select tool, in front of land, water and forests.

#### Scenario: Place in a forest is clicked
- **WHEN** the user clicks the symbol or name of a place that lies in a forest
- **THEN** the place is selected
