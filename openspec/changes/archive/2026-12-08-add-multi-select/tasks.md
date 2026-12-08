# Tasks

## 1. Selecting and changing several (map-core)

- [x] 1.1 Make the selection a list, with Shift+click and select all; verify that existing tests pass unchanged, and with tests of every way to add and take out objects, including locked ones and undo
- [x] 1.2 Move, delete and lock several; verify with event tests that each is one undo step, locked objects stay, Escape puts everything back, and points and names cannot be grabbed
- [x] 1.3 Select with a box; verify with tests of every kind of object inside and partly outside it, overhanging names, locked objects and Escape
- [x] 1.4 Select everything on land or a country; verify with tests of rivers past the coast, a road to another island, a harbor's name, locked objects and a locked island

## 2. Copying (map-core)

- [x] 2.1 Copy to and paste from text; verify with tests that copies keep their look, arrangement and notes, get new IDs, are unlocked, leave out the border and undo as one step, and that unrelated, damaged or newer text changes nothing
- [x] 2.2 Duplicate; verify with a test that copies are offset and selected

## 3. Editor window

- [x] 3.1 Handle Shift+click and Shift+drag, and show the box and every outline; verify with simulated input tests, including that plain drags still pan, and by looking at a screenshot
- [x] 3.2 Add Ctrl+A, Ctrl+C, Ctrl+V and Ctrl+D; verify with simulated input tests, including while typing and with the mouse outside the map
- [x] 3.3 Show several objects in the panel, and the button for land and countries; verify with simulated input tests
- [x] 3.4 Describe all of it in README.md; verify that every key and button named there exists

## 4. Integration

- [x] 4.1 Add moving everything on a map of 200 objects to the performance check, and update the picture only on release if it misses the limit; verify that the check passes on a release build
- [x] 4.2 Let the user move an island with everything on it, select with a box, duplicate a forest, and paste into another map; verify they confirm that it works
