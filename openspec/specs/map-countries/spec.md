# map-countries Specification

## Purpose

Lets users divide the land of their world into countries with borders, colors and names.

## Requirements

### Requirement: Draw countries
The system SHALL provide a Country tool that creates a country from an outline the user draws by dragging, closing it when the drag ends.

#### Scenario: Country is drawn
- **WHEN** the user draws an outline with the Country tool and releases the mouse button
- **THEN** a country appears, is selected, and its name can be typed at once

#### Scenario: Another country is drawn
- **WHEN** the user draws a country while the map has fewer countries than colors
- **THEN** it has a color that no other country has

#### Scenario: Drawing is cancelled
- **WHEN** the user presses Escape while drawing a country
- **THEN** no country is created

### Requirement: Country land
The system SHALL wash the land inside a country's outline in its color, leaving water uncolored and drawings on the land visible.

#### Scenario: Outline passes the coast
- **WHEN** a country's outline extends over the sea
- **THEN** the color stops at the shore

#### Scenario: Country has a lake and a river
- **WHEN** a lake or river lies inside a country
- **THEN** its water keeps its own color

#### Scenario: Country has forests and mountains
- **WHEN** forests, mountains, roads or places lie inside a country
- **THEN** they remain clearly visible

#### Scenario: Land is moved
- **WHEN** the user moves or reshapes land under a country
- **THEN** the color follows the new shore at once

### Requirement: Country borders
The system SHALL draw a border along a country's outline on land, distinct from trails, and none at sea.

#### Scenario: Country ends inland
- **WHEN** a country's outline crosses land
- **THEN** a border is drawn along it there

#### Scenario: Country ends at sea
- **WHEN** a country's outline lies over the sea or a lake
- **THEN** no border is drawn there

### Requirement: Overlapping countries
The system SHALL show land shared by several countries as belonging only to the frontmost, with a single border between them.

#### Scenario: Countries overlap
- **WHEN** two countries overlap on land
- **THEN** the shared land has only the front country's color, and only the front country's border is drawn there

#### Scenario: New country overlaps another
- **WHEN** the user draws a country over part of another
- **THEN** the new country is in front

#### Scenario: Country is brought to the front
- **WHEN** the user brings the selected country to the front
- **THEN** it takes the land it shares with other countries, keeps its ID, and undoing gives the land back

### Requirement: Country names
The system SHALL show a country's name on the map in spaced letters, and let the user change, move and resize it.

#### Scenario: Country is named
- **WHEN** the user types a name for the selected country
- **THEN** the name appears on the map as it is typed and undoes as one change

#### Scenario: Name is dragged
- **WHEN** the user drags the name of the selected country
- **THEN** the name moves and the country's outline stays

#### Scenario: Name is resized
- **WHEN** the user changes the size of the name
- **THEN** it changes as it is adjusted and undoes as one change

#### Scenario: Country has no name
- **WHEN** a country's name is empty
- **THEN** no name is shown

### Requirement: Country colors
The system SHALL let the user choose a country's color from at least eight that can be told apart.

#### Scenario: Color is chosen
- **WHEN** the user chooses another color for the selected country
- **THEN** its land changes to that color and undoes as one change

### Requirement: Select and change countries
The system SHALL let the user select, reshape, move and delete countries like other areas, while keeping what lies on and under them selectable.

#### Scenario: Land of a country is clicked
- **WHEN** the user clicks bare land inside a country, away from the coast
- **THEN** the country is selected

#### Scenario: Something on the land is clicked
- **WHEN** the user clicks a place, road, forest, river or lake inside a country
- **THEN** that object is selected and the country is not

#### Scenario: Coast of a country is clicked
- **WHEN** the user clicks within 6 screen pixels of the coast inside a country
- **THEN** the land is selected

#### Scenario: Border in a forest is clicked
- **WHEN** the user clicks within 6 screen pixels of a border that runs through a forest
- **THEN** the country is selected

#### Scenario: Sea is clicked
- **WHEN** the user clicks the sea inside a country's outline
- **THEN** the country is not selected

#### Scenario: Country is moved
- **WHEN** the user moves a country
- **THEN** its outline and name move, and the land and everything on it stay
