# Tasks

## 1. Model and files

- [x] 1.1 Add the property to objects and files; verify with tests that it survives a round trip, that files of versions 1 to 4 open with everything unlocked, and that unlocked objects are saved as before

## 2. Editor logic (map-core)

- [x] 2.1 Lock and unlock the selected object; verify with tests that each is one undo step, separate from typing before it, and keeps ID and notes
- [x] 2.2 Keep locked objects from being moved, reshaped, reversed, deleted and redrawn; verify with event tests on an area, a line, a label, a place, a country's name and a border, and that all work again once unlocked
- [x] 2.3 Verify with tests that locked objects can be selected, and their name, notes, color, style and size changed

## 3. Editor window

- [x] 3.1 Add the checkbox, hide Reverse for locked objects, and describe locking in README.md; verify with simulated input tests
- [x] 3.2 Show locked selections; verify with a simulated drag on locked land that the map pans, and by looking at a screenshot of a locked area and place

## 4. Integration

- [x] 4.1 Let the user lock land on one of their maps, try to move and delete it, save and reopen the map, and unlock it; verify they confirm that it works
