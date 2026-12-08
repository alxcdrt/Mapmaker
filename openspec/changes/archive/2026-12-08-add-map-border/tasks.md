# Tasks

## 1. Model and files

- [x] 1.1 Before changing the format, save a version 4 map with every current kind of object as a test file; verify that it opens
- [x] 1.2 Add borders, compass roses and titles to the document; verify with tests for their boxes and a title's panel fitting its text
- [x] 1.3 Raise the file version to 5; verify with tests that version 1 to 4 files open unchanged, the new objects survive a round trip, invalid ones and second borders are refused, and version 6 asks for a newer program

## 2. Appearance

- [x] 2.1 Draw the border in three styles and hide what is outside; verify with rendered tests that outside is plain parchment, inside is unchanged, and lettering is cut off
- [x] 2.2 Draw the compass rose; verify with rendered tests that it is uncolored by countries and behind places and lettering
- [x] 2.3 Draw titles; verify with rendered tests that the panel fits short, long and empty texts and hides lettering
- [x] 2.4 Add all three to the demo map and show the user it with each border style; verify they accept the look before continuing

## 3. Editor logic (map-core)

- [x] 3.1 Implement the Border tool; verify with event tests for drawing, drawing again, cancelling and too small drawings
- [x] 3.2 Resize, move, delete and restyle the border; verify with event tests for all eight handles, the smallest size, and one undo step each
- [x] 3.3 Implement the Compass Rose and Title tools, moving and resizing; verify with event tests including naming and one undo step each
- [x] 3.4 Select in the designed order; verify with event tests for the band, inside and outside the border, and places and lettering over ornaments

## 4. Editor window

- [x] 4.1 Add the tools with shortcuts and panel fields, show the handles and describe all of it in README.md; verify with simulated input tests that typing at once names a title and triggers no shortcuts
- [x] 4.2 Fit the view to the border; verify with tests for opening a map and for how far zooming out goes
- [x] 4.3 Export the whole bordered map and add Export View; verify with tests of image sizes and contents while zoomed in

## 5. Integration

- [x] 5.1 Add a border, compass rose and title to the `--objects` test map and run `--check` in a release build at 1920x1080; verify 95% of frames take 16.7 ms or less navigating and 33 ms or less editing 200 objects
- [x] 5.2 Let the user frame and decorate a map saved before this change, export it, save it and reopen it; verify they confirm that it works
