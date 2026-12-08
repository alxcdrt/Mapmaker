# Spec Delta

## MODIFIED Requirements

### Requirement: Draw a border
The system SHALL provide a Border tool that frames the rectangle between the two corners of the user's drag, unless the map has a locked border.

#### Scenario: Border is drawn
- **WHEN** the user drags from one corner to the opposite one with the Border tool
- **THEN** the border is shown as it is dragged, and is selected when the mouse button is released

#### Scenario: Border is drawn again
- **WHEN** the user draws a border on a map that has one
- **THEN** the map's border moves to the new rectangle, and undoing puts it back

#### Scenario: Drawing is cancelled or too small
- **WHEN** the user presses Escape while drawing a border, or drags less than 200 map units in either direction
- **THEN** the map does not change

#### Scenario: Border is locked
- **WHEN** the user draws a border on a map whose border is locked
- **THEN** the border does not change, and is selected so that it can be unlocked
