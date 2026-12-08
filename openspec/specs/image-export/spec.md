# image-export Specification

## Purpose

Lets the user turn a map into a high-resolution image for use in books, games and other documents.

## Requirements

### Requirement: PNG export
The system SHALL export the visible part of a map as a PNG with four times the width and height, in pixels, of the map area on screen, when the map has no border or the user chooses to export the view.

#### Scenario: Map is exported
- **WHEN** the user exports a map without a border shown in a 1920x1080 pixel map area
- **THEN** a 7680x4320 pixel PNG is saved

### Requirement: Export matches the screen
The system SHALL export the same content, positions and colors as shown on screen, without interface controls.

#### Scenario: Export is compared with the screen
- **WHEN** an exported image of the visible part is scaled down to the size of the map area
- **THEN** it shows the same map content, positions and colors as the screen
- **AND** no buttons or panels appear in it

#### Scenario: Detail is preserved
- **WHEN** the exported image is viewed at full size
- **THEN** lines and letters are sharp rather than enlarged screen pixels, with no visible seams

### Requirement: Export failure is reported
The system SHALL tell the user when an export fails and keep running.

#### Scenario: Destination cannot be written
- **WHEN** the user exports to a location that cannot be written
- **THEN** an error message explains the failure and the map stays open

### Requirement: Export the whole map
The system SHALL export a map that has a border as a PNG of everything within the border and the border itself, 8000 pixels along its longer side, whatever the window shows.

#### Scenario: Bordered map is exported
- **WHEN** the user exports a map with a border while zoomed in on part of it
- **THEN** the image shows the whole border and everything inside it, and is 8000 pixels along its longer side

#### Scenario: Visible part is wanted
- **WHEN** the user chooses to export the view of a map with a border
- **THEN** the visible part of the map is exported instead
