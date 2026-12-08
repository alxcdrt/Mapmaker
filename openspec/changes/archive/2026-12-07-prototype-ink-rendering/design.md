# Design

## Context

The repository is empty and the prototype may lead to a UI switch (see proposal.md - Why). The design must test egui on its weak points while keeping whatever does not depend on egui reusable.

## Goals / Non-Goals

**Goals:**
- Test the rendering approach the real editor would use, not a throwaway shortcut.
- Keep map geometry independent of the UI.

**Non-Goals:**
- A final object model or file format; the scene is built in code.
- Platforms other than the user's Windows computer.

## Decisions

### Two crates

```
  +----------------------------+        +---------------------------+
  | mapmaker (application)     | -----> | map-core (library)        |
  | window, input, GPU, export |        | scene, wobble, scatter,   |
  |                            |        | label layout              |
  +----------------------------+        +---------------------------+
```

`map-core` turns a scene into plain shapes in map coordinates: filled areas, strokes, symbol placements and glyph outlines. It must not depend on egui or wgpu, so it survives a move to Tauri. A single crate would be simpler but would let UI types leak in unnoticed.

### Draw the map with wgpu inside an egui window

eframe provides the window and controls. The map is tessellated into triangles with `lyon`, uploaded once, and drawn by a wgpu paint callback. Pan and zoom only change a transform. Symbols are instanced: one mesh, many positions.

Alternative: egui's own painter. It is simpler, but it rebuilds geometry on the CPU every frame and does not reliably fill concave shapes such as coastlines.

Use the wgpu version re-exported by eframe to avoid version conflicts.

### Labels as vector outlines

Shape text with `rustybuzz`, read glyph outlines with `ttf-parser`, place each glyph by arc length along the path, rotate it to the tangent and tessellate it like any other shape. This gives sharp letters at any zoom and in exports.

Alternative: egui text. It uses a bitmap atlas, which blurs when magnified and cannot follow a curve.

Curves are flattened finely enough for the maximum zoom, which the prototype caps at 8x.

### Stable randomness from seeds

Each scene object carries a seed. Wobble is seeded noise over distance along the line, computed in map coordinates and periodic on closed outlines so they join cleanly. Forest positions come from the same kind of seed. Use `rand_chacha`, whose output is reproducible; `StdRng` may change between versions.

### Export through the same drawing code

Render the current view offscreen in tiles with the same pipeline, read the pixels back and encode with the `png` crate. Tiles avoid GPU texture size limits. The parchment texture is generated in map coordinates so it matches across tiles and the screen.

Alternative: enlarging a screenshot, which would not add detail.

### Go/no-go rule

The user judges the curved labels and ink lines. If either is rejected, there are up to two rounds of improvement before switching to Tauri. Speed and export are checked against the specs.

## Risks / Trade-offs

- [Triangle edges look jagged] → 4x multisampling; more if the GPU supports it.
- [Letters collide on tight curves] → Smooth the label path and add letter spacing; curvature limits become an editor concern.
- [The font's look dominates the verdict] → Choose a font suited to old maps, such as IM Fell (Open Font License), and ask the user before downloading it.
- [Custom GPU code costs more than egui's painter] → Accepted: the editor needs it, and a prototype without it would prove little.
- [Export colors differ from the screen] → Use matching color formats and compare in a check.
