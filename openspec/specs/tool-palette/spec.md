# tool-palette Specification

## Purpose

Lets users find and choose the tools they draw and edit their map with.

## Requirements

### Requirement: Tool column
The system SHALL show every tool as an icon in a column to the left of the map, apart from the file commands, Undo and Redo.

#### Scenario: Tool is chosen
- **WHEN** the user clicks a tool's icon
- **THEN** that tool is chosen

#### Scenario: Usual window
- **WHEN** the window has the size it opens with, and the map has a border
- **THEN** every tool is visible without scrolling, and the commands at the top fit in one row

#### Scenario: Short window
- **WHEN** the window is too short to show every tool
- **THEN** the column scrolls

### Requirement: Tool groups
The system SHALL group the tools, in this order and with lines between groups: Select; Land, Lake and River; Forest, Mountains and Hills; Country, Road, City, Town and Point of Interest; Label, Title, Compass Rose and Border.

#### Scenario: Tools are shown
- **WHEN** the user looks at the column
- **THEN** each group's icons are together, two to a row, with a line before the next group

### Requirement: Recognizable icons
The system SHALL give each tool a different icon in the style of the map, resembling what the tool draws, that can be told apart from the others on light and dark windows.

#### Scenario: Tool has a symbol on the map
- **WHEN** a tool draws places, trees, mountains, hills or a compass rose
- **THEN** its icon is drawn like that symbol

#### Scenario: Dark theme
- **WHEN** the window is dark because of the user's Windows settings
- **THEN** the icons are as easy to see as in a light window

### Requirement: Tool names
The system SHALL show a tool's name and key as soon as the mouse is over its icon.

#### Scenario: Icon is hovered
- **WHEN** the user moves the mouse onto the Mountains icon
- **THEN** "Mountains (M)" appears without a delay, even while the mouse is moving

### Requirement: Chosen tool
The system SHALL show which tool is chosen, however it was chosen.

#### Scenario: Tool is chosen with its key
- **WHEN** the user presses a tool's key
- **THEN** its icon is highlighted and no other is

#### Scenario: Tool changes by itself
- **WHEN** pasting objects switches to the Select tool
- **THEN** the Select icon is highlighted
