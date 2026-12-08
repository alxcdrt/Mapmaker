# map-files Specification

## Purpose

Lets users keep their maps as files and protects them from losing work.

## Requirements

### Requirement: Empty start
The system SHALL start with an empty map.

#### Scenario: Application starts
- **WHEN** the user starts the application
- **THEN** an empty map is shown, ready to draw on

### Requirement: Save maps
The system SHALL save a map to a file chosen by the user, and save later changes to the same file.

#### Scenario: Map is saved for the first time
- **WHEN** the user saves a map that has no file
- **THEN** the user is asked where to save it

#### Scenario: Map is saved again
- **WHEN** the user saves a map that has a file
- **THEN** that file is updated without asking

#### Scenario: Map is saved elsewhere
- **WHEN** the user chooses Save As and picks a file
- **THEN** the map is saved there and later saves go there

### Requirement: Open maps
The system SHALL open saved maps with every object, ID and note as it was saved.

#### Scenario: Map is reopened
- **WHEN** the user saves a map and opens it again
- **THEN** it looks the same and has the same objects, IDs and notes

### Requirement: Reliable saving
The system SHALL leave the previous file intact when saving fails, report the problem and keep the map open.

#### Scenario: Save fails
- **WHEN** a map cannot be written to its file
- **THEN** an error message explains why, any previous file is unchanged and the map still counts as unsaved

### Requirement: Unreadable files
The system SHALL refuse files it cannot read correctly, explain why and leave the current map open and unchanged.

#### Scenario: File is damaged
- **WHEN** the user opens a damaged file or one that is not a map
- **THEN** an error message is shown and the current map stays open

#### Scenario: File is from a newer version
- **WHEN** the user opens a map saved by a newer, incompatible version
- **THEN** a message says that a newer version is needed and the current map stays open

### Requirement: Unsaved work protection
The system SHALL offer to save, discard or cancel before an action that would lose unsaved changes.

#### Scenario: Work would be lost
- **WHEN** the user creates or opens a map or closes the window with unsaved changes
- **THEN** the user is asked whether to save, discard or cancel

#### Scenario: User cancels
- **WHEN** the user cancels, or chooses to save and saving does not succeed
- **THEN** the map stays open with its changes

#### Scenario: Nothing would be lost
- **WHEN** the user does the same with no unsaved changes
- **THEN** the action happens without asking

### Requirement: Saved state display
The system SHALL show the map's file name and whether it has unsaved changes.

#### Scenario: Map is changed
- **WHEN** the user changes a saved map
- **THEN** its name is marked as having unsaved changes

#### Scenario: Change is undone
- **WHEN** the user undoes back to the last saved state
- **THEN** the mark disappears

### Requirement: Maps from earlier versions
The system SHALL open maps saved by any earlier version with everything they contained.

#### Scenario: Earlier map is opened
- **WHEN** the user opens a map saved before places and labels could be added
- **THEN** it opens with the same objects, IDs and notes, and places and labels can be added to it
