# Tasks

## 1. Stable appearance

- [x] 1.1 Replace distance-based wobble and ink width with position-based noise; verify with tests that closed lines join, a local change leaves distant points unchanged, and moving the anchor moves the line unchanged
- [x] 1.2 Replace forest scatter with a jittered grid; verify with tests that enlarging an outline keeps existing trees, density is constant, and trees are sorted top to bottom
- [x] 1.3 Show the user the demo map with the new coast and forest; verify they accept the look before continuing

## 2. Document

- [x] 2.1 Replace `Scene` with the document model and rebuild the demo map from it behind `--demo`, with `--check` still working; verify with a test that it contains every kind of object, and that a check run completes
- [x] 2.2 Add never-reused IDs; verify with tests for create, delete and undo
- [x] 2.3 Add undo, redo and saved-revision tracking; verify with tests for 100 steps, a new change after undoing, and undoing back to the saved state

## 3. Drawing objects

- [x] 3.1 Draw lakes, and draw layers in the designed order; verify with rendered tests that overlapping land, overlapping lakes, river to lake and river to sea show no line at sampled points
- [x] 3.2 Cache triangles per object and upload only changed objects; verify with a test that editing one object rebuilds no unrelated object

## 4. Editor logic (map-core)

- [x] 4.1 Implement the drawing tools with line simplification, Escape and the minimum size; verify with event tests for each tool
- [x] 4.2 Implement selection by layer order and pixel tolerance; verify with event tests for forest on land, near a river and empty space
- [x] 4.3 Implement moving, adding and removing points; verify with event tests including the minimum point counts and one undo step per drag
- [x] 4.4 Implement moving, deleting and reversing objects; verify with event tests including that moving land leaves rivers in place

## 5. Editor window

- [x] 5.1 Start with an empty map and connect the mouse, with Select, middle-button and Space panning; verify with tests of input translation that panning never edits
- [x] 5.2 Show the line being drawn and the selection's outline and points; verify by drawing and selecting each kind, and that exports do not contain them
- [x] 5.3 Add the toolbar and shortcuts and describe the controls in README.md; verify each control does what is described
- [x] 5.4 Add the side panel with kind, ID, notes and Reverse; verify that notes survive reselection and undo as one step, and that typing in them triggers no shortcuts

## 6. Files

- [x] 6.1 Implement the file format and its checks; verify with tests for a full round trip and for damaged, invalid and newer files
- [x] 6.2 Implement saving through a temporary file; verify with a test that a failed save leaves the old file unchanged
- [x] 6.3 Add New, Open, Save and Save As with error messages and the window title, and describe them in README.md; verify each, including the unsaved mark disappearing on undo
- [x] 6.4 Ask before losing unsaved work; verify save, discard, cancel and failed save with tests of the decision logic, and by closing the window

## 7. Integration

- [x] 7.1 Add `--objects <count>`, and extend `--check` to drag a point for 10 seconds; verify in a release build at 1920x1080 that 95% of frames take 33 ms or less while editing 200 objects, and 16.7 ms or less while navigating 2,000 trees
- [x] 7.2 Draw a map with every kind of object, save, restart and reopen it; verify the exports from before and after are identical
- [x] 7.3 Let the user draw their own map; verify they confirm that drawing and editing feel right
