# Tasks

## 1. Model and files

- [x] 1.1 Before changing the format, save a version 1 map with every current kind of object as a test file; verify that it opens
- [x] 1.2 Add places to the document and handle single-point objects everywhere; verify with tests for their line, bounds and editing without panics
- [x] 1.3 Raise the file version to 2; verify with tests that the version 1 file opens unchanged, places survive a round trip, invalid places are refused, and version 3 asks for a newer program

## 2. Appearance

- [x] 2.1 Continue labels straight past their line, provide letter boxes and remove `--font`; verify with tests for long text, boxes on curves, and empty text
- [x] 2.2 Draw the parchment edge below all letter ink; verify with a rendered test that a label over ink is separated from it and that ink is not covered by neighboring edges
- [x] 2.3 Draw the seven place symbols and their names in the designed order, and add them to the demo map; verify with rendered tests that a place covers trees and a lower place covers a higher one
- [x] 2.4 Show the user the demo map and close-ups of the symbols; verify they accept the look before continuing

## 3. Editor logic (map-core)

- [x] 3.1 Implement the place tools; verify with event tests for a click, a click that moves, and Escape
- [x] 3.2 Implement the Label tool; verify with event tests for drawing, right-to-left lines and size at different zooms
- [x] 3.3 Select labels, names and symbols in front-to-back order; verify with event tests for each, in a forest, and for empty labels
- [x] 3.4 Move names separately, and reshape and reverse labels; verify with event tests including one undo step per drag and the two-point minimum
- [x] 3.5 Implement changes to names, text, size, spacing and style; verify with tests that each is one undo step and that changing style keeps ID, name and notes

## 4. Editor window

- [x] 4.1 Add the tools to the toolbar with shortcuts, and describe them in README.md; verify with simulated mouse tests that clicks place and drags draw
- [x] 4.2 Add panel fields for places and labels, focusing the text after creation; verify with simulated input tests that typing at once replaces the text and triggers no shortcuts
- [x] 4.3 Show the selection of places and labels and the faint line of empty labels; verify with a test that an empty label draws nothing in exports

## 5. Integration

- [x] 5.1 Add places and labels to the `--objects` test map and run `--check` in a release build at 1920x1080; verify 95% of frames take 16.7 ms or less navigating and 33 ms or less editing 200 objects
- [x] 5.2 Let the user place and name things on a map saved before this change, save it and reopen it; verify they confirm that it works
