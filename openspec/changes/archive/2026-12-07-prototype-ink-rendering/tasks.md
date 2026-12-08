# Tasks

## 1. Setup

- [x] 1.1 Create a Cargo workspace with the `map-core` library and `mapmaker` application; verify `cargo build` succeeds and `cargo tree -p map-core` shows neither egui nor wgpu
- [x] 1.2 Open an eframe window using the wgpu backend; verify `cargo run -p mapmaker` shows it

## 2. Map geometry (map-core)

- [x] 2.1 Define the hardcoded scene (coastline, river, forest, label paths, seeds); verify with a test that it contains each kind of object
- [x] 2.2 Implement seeded wobble for open and closed lines; verify with tests that the same seed gives identical output and closed outlines join
- [x] 2.3 Implement river strokes that widen downstream; verify with a test that width never decreases from source to mouth
- [x] 2.4 Implement seeded forest scatter sorted top to bottom, with a configurable symbol count; verify with tests for repeatability, order and staying inside the outline

## 3. Map display

- [x] 3.1 Tessellate and draw land, water, coastline and river through a wgpu paint callback; verify the scene appears with land and water distinct
- [x] 3.2 Add the parchment background in map coordinates; verify it moves with the map when the view changes
- [x] 3.3 Draw instanced forest symbols with opaque fills; verify lower symbols cover those behind
- [x] 3.4 Add drag panning and wheel zoom up to 8x; verify with a test that the point under the cursor stays fixed while zooming
- [x] 3.5 Add a `--symbols <count>` option and a frame-time readout, documented in README.md; verify the documented command runs with 2,000 symbols

## 4. Curved labels

- [x] 4.1 Agree on an openly licensed font with the user, ask before downloading it, and bundle it with its license; verify both files are present and the font loads
- [x] 4.2 Implement glyph layout along a path in `map-core`; verify with tests for even spacing and rotation on straight and curved paths
- [x] 4.3 Draw the labels as vector shapes; verify river and coast names look smooth at 8x zoom

## 5. Export

- [x] 5.1 Render the current view offscreen in tiles at 4x; verify with a test that the output has four times the requested width and height
- [x] 5.2 Add an Export button that saves a PNG and reports failures; verify a normal export succeeds and an unwritable path shows an error without closing the app
- [x] 5.3 Compare an export scaled down with the screen; verify content, positions and colors match with no seams or controls

## 6. Go/no-go

- [x] 6.1 Measure 10 seconds of panning and zooming in a release build at 1920x1080 with 2,000 symbols; verify at least 95% of frames take 16.7 ms or less
- [x] 6.2 Restart the app and compare exports of the same view; verify they are identical
- [x] 6.3 Show the prototype to the user for judgment of labels and ink lines, with up to two rounds of improvement; verify by recording the results and the egui or Tauri decision in `docs/prototype-result.md`
