# Spec Delta

## MODIFIED Requirements

### Requirement: Pan and zoom
The system SHALL let the user pan by dragging and zoom with the mouse wheel, keeping the map point under the cursor fixed while zooming. With the Select tool, dragging pans unless it starts on a selected object that is not locked or Shift is held. With any tool, dragging pans with the middle mouse button or while Space is held.

#### Scenario: Panning
- **WHEN** the user drags with the Select tool, without Shift, starting anywhere except on a selected object that is not locked
- **THEN** the map moves with the cursor

#### Scenario: Panning with any tool
- **WHEN** the user drags with the middle mouse button, or holds Space and drags
- **THEN** the map moves with the cursor and nothing is drawn, selected or changed

#### Scenario: Zooming
- **WHEN** the user turns the mouse wheel over a point on the map
- **THEN** the map scales and that point stays under the cursor
