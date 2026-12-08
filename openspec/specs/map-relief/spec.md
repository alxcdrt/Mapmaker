# map-relief Specification

## Purpose

Lets users show the mountains and hills of their world as areas of hand-drawn symbols.

## Requirements

### Requirement: Draw mountains and hills
The system SHALL provide Mountains and Hills tools that fill an outline the user draws by dragging with symbols of that kind.

#### Scenario: Mountains are drawn
- **WHEN** the user draws an outline with the Mountains or Hills tool and releases the mouse button
- **THEN** the outline closes, fills with symbols of that kind and is selected

#### Scenario: Area is very small
- **WHEN** the user draws an accepted outline too small for several symbols
- **THEN** at least one symbol appears, unless it would cover a road

### Requirement: Relief appearance
The system SHALL draw mountains and hills as ink symbols that can be told apart, with mountains larger than hills and several shapes of mountain.

#### Scenario: Kinds are compared
- **WHEN** a map has mountains and hills
- **THEN** they can be told apart from each other and from trees

#### Scenario: Range is large
- **WHEN** an area holds many mountains
- **THEN** neighboring mountains vary in shape and size

### Requirement: Relief overlap
The system SHALL draw trees, hills and mountains together so that those lower on the map cover those behind, with places and lettering in front of all of them.

#### Scenario: Forest at the foot of mountains
- **WHEN** a forest overlaps mountains
- **THEN** trees lower than a mountain are in front of it and trees higher than it are behind it

#### Scenario: Place in the mountains
- **WHEN** a place stands among mountains
- **THEN** its symbol and name are in front of them

### Requirement: Change relief
The system SHALL let the user select, reshape, move and delete mountains and hills like forests.

#### Scenario: Range is clicked
- **WHEN** the user clicks inside an area of mountains on land
- **THEN** the mountains are selected and the land is not

#### Scenario: Range is extended
- **WHEN** the user enlarges part of an area of mountains
- **THEN** mountains that were already there keep their position and shape
