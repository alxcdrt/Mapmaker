# Tasks

## 1. Model and files

- [x] 1.1 Before changing the format, save a version 3 map with every current kind of object as a test file; verify that it opens
- [x] 1.2 Add countries to the document, with their names, colors and Bring to Front; verify with tests for lettering, the color of new countries, and undoing a change of order
- [x] 1.3 Raise the file version to 4; verify with tests that version 1, 2 and 3 files open unchanged, countries and their order survive a round trip, invalid ones are refused, and version 5 asks for a newer program

## 2. Appearance

- [x] 2.1 Add a stencil buffer to the window and exports without changing any drawing; verify with the existing rendered tests and by comparing exports of the demo map before and after
- [x] 2.2 Draw washes; verify with rendered tests that color stops at the shore, lakes and rivers are uncolored, ink stays dark, and shared land has only the front color
- [x] 2.3 Draw borders; verify with rendered tests that they appear on land, not at sea, and not inside a country in front
- [x] 2.4 Draw names; verify with a rendered test that a name is in front of everything and uncolored by the wash
- [x] 2.5 Add three countries to the demo map and show the user it on screen and exported, with all eight colors; verify they accept the look before continuing

## 3. Editor logic (map-core)

- [x] 3.1 Implement the Country tool; verify with event tests for drawing, cancelling, too small drawings and naming
- [x] 3.2 Select countries in the designed order; verify with event tests for bare land, objects on it, the coast, a border in a forest, the sea and overlapping countries
- [x] 3.3 Move, reshape and delete countries and move their names; verify with event tests including one undo step per drag and the three-point minimum
- [x] 3.4 Implement changes to name, size, color and order; verify with tests that each is one undo step and keeps ID and notes

## 4. Editor window

- [x] 4.1 Add the tool with its shortcut and describe countries in README.md; verify with simulated input tests
- [x] 4.2 Add the panel fields and Bring to Front, focusing the name after drawing; verify with simulated input tests that typing at once names the country and triggers no shortcuts

## 5. Integration

- [x] 5.1 Add overlapping countries to the `--objects` test map and run `--check` in a release build at 1920x1080; verify 95% of frames take 16.7 ms or less navigating and 33 ms or less editing 200 objects
- [x] 5.2 Let the user draw countries on a map saved before this change, save it and reopen it; verify they confirm that it works
