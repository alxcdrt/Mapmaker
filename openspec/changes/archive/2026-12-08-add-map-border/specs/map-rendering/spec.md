# Spec Delta

## MODIFIED Requirements

### Requirement: Readable lettering
The system SHALL draw names and labels in front of everything else except titles and the border, with a parchment edge that separates them from what is behind.

#### Scenario: Name crosses a forest
- **WHEN** a name or label lies over trees or lines
- **THEN** a parchment edge around its letters keeps it readable

#### Scenario: Letters are close together
- **WHEN** the letters of a label nearly touch
- **THEN** the edge of one letter does not cover another letter

#### Scenario: Title covers a label
- **WHEN** a title's panel lies over a name or label
- **THEN** the panel hides the part it covers
