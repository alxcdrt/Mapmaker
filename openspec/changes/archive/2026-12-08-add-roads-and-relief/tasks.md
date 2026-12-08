# Tasks

## 1. Model and files

- [x] 1.1 Before changing the format, save a version 2 map with every current kind of object as a test file; verify that it opens
- [x] 1.2 Add roads, mountains and hills to the document; verify with tests for their kinds, minimum points and lines
- [x] 1.3 Raise the file version to 3; verify with tests that version 1 and 2 files open unchanged, the new objects survive a round trip, and version 4 asks for a newer program

## 2. Appearance

- [x] 2.1 Draw roads and trails; verify with rendered tests that crossing roads join and that a trail has gaps
- [x] 2.2 Find crossings and draw bridges, and interrupt trails at water; verify with tests for perpendicular, shallow, repeated and missing crossings, and that moving the river updates the bridge
- [x] 2.3 Draw mountains and hills, sorted together with trees; verify with rendered tests that lower symbols cover higher ones of another kind, and with a test that enlarging an area keeps existing symbols
- [x] 2.4 Leave out symbols that would cover a road; verify with tests that none cover it, distant ones stay, and all return when it is removed
- [x] 2.5 Add roads, a bridge, mountains and hills to the demo map and show the user it with close-ups; verify they accept the look before continuing

## 3. Editor logic (map-core)

- [x] 3.1 Implement the Road, Mountains and Hills tools; verify with event tests for drawing, cancelling and too small drawings
- [x] 3.2 Select the new objects in the designed order and reshape them; verify with event tests for a road in a forest, a place on a road, mountains on land, and the minimum points
- [x] 3.3 Switch roads between road and trail; verify with a test that it is one undo step and keeps ID, notes and points

## 4. Editor window

- [x] 4.1 Add the tools to the toolbar with shortcuts and the road or trail choice to the panel, and describe them in README.md; verify with simulated input tests for the shortcuts and choice

## 5. Integration

- [x] 5.1 Add the new objects, including overlapping forests and mountains, to the `--objects` test map, and make `--check` also drag a road through a forest; run it in a release build at 1920x1080 and verify 95% of frames take 16.7 ms or less navigating and 33 ms or less editing 200 objects
- [x] 5.2 Let the user draw roads and relief on a map saved before this change, save it and reopen it; verify they confirm that it works
