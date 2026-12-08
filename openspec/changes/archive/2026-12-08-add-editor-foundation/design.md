# Design

## Context

The prototype builds one mesh from a fixed `Scene` at startup (`mesh::build`) and uploads it once (`GpuMap`). Two of its methods do not survive editing:

- `wobble` is noise over distance along the line, so changing the length in one place shifts it everywhere after.
- `scatter` picks random positions inside the whole outline, so any change reshuffles every tree.

## Goals / Non-Goals

**Goals:**
- Keep all editing behavior in `map-core`, testable without a window.
- Make later object kinds (cities, roads, mountains) cheap to add.

**Non-Goals:**
- Groups, multiple selection or locking.
- Geometric merging of shapes. Overlaps only look joined.

## Decisions

### Document model

```
Document
  objects: Vec<Arc<Object>>
Object
  id, notes, seed, anchor (map position), shape
Shape
  Land | Lake | Forest (closed points), River (open points),
  Label (shown, but with no tool yet)
```

Each object also stores its `roughness`, set when it is drawn: zoomed-in drawings get a finer line, so the wobble does not swamp small details.

Points are relative to `anchor`, so moving an object changes only the anchor. `Label` keeps the approved lettering in use through the demo map until the next change adds its tool.

IDs come from a counter stored in the file. It sits outside the undo history, so it never goes back.

Alternative: one list per kind, as in `Scene`. Selection, undo and notes would then be repeated for each kind.

### Undo by snapshots

Each change stores the previous object list. Because objects are shared through `Arc`, a snapshot copies only pointers. A drag commits once, when it ends; a notes edit commits when the field loses focus or before any command runs.

Each state has a revision number; the map is unsaved when it differs from the revision last saved.

Alternative: reversible commands. They use less memory, but every new kind of edit needs its own inverse.

### Editor as a state machine

`map-core::editor` receives pointer and key events in map coordinates, plus the current scale for pixel tolerances, and updates the document, selection and drawing in progress. The egui code only translates input and draws panels. Tests feed events directly.

### Freehand lines become few points

A drawn line is simplified with Ramer-Douglas-Peucker at a tolerance of 3 screen pixels, and the existing `smooth` curve is drawn through the result. This leaves few enough points to edit. Keeping every sample would make reshaping impractical; clicking point by point would feel less like drawing.

### Wobble and trees from position

Both become functions of position relative to the object's anchor and its seed, so they change only where the shape does and travel with the object.

- **Wobble:** 2D value noise at each point of the smoothed line, moving it along the normal. Closed lines join without special handling. Ink width uses the same noise.
- **Trees:** a jittered grid. Each cell always proposes the same tree, shown if its base is inside the outline. Density is constant and no tree depends on another.

`rand_chacha` is replaced by an integer hash defined in the code, which is reproducible and can be evaluated at any position. The scatter loses some of its evenness.

### Joined shapes by drawing order

Edges are drawn for all objects of a layer before any fill, so fills hide the edges inside a union:

1. sea
2. ripples around all land
3. coast ink, then all land fills
4. river banks, within land only
5. lake ink, then all lake fills
6. river water
7. trees of all forests together, sorted top to bottom
8. labels

Ink is drawn at double width because its inner half is hidden. River water tapers from 2 units to 3-16 depending on length.

Alternative: polygon union. It is slower, and fragile with hand-drawn outlines that cross themselves.

### Rebuild only what changed

Each object's triangles are cached, keyed by its `Arc`, and only a changed object is tessellated again. Each object has its own GPU buffers, holding its triangles for every layer it appears in, so nothing else is uploaded again. The trees of all forests share one buffer because they are sorted together. River banks also depend on land and are rebuilt when land changes, using a bounding-box check first.

### File format

JSON with the extension `.mapmaker`: a `version` number, the next ID and the objects. `serde` and `serde_json` are added to `map-core`. Text is easy to inspect and to migrate.

Loading checks the version first, then rejects duplicate IDs, an ID counter that is too low, non-finite numbers and shapes with too few points. Saving writes a temporary file in the same folder and then renames it over the old one.

### Controls

| Action | Input |
|---|---|
| Tools | toolbar, or V Select, A Land, L Lake, R River, F Forest |
| Cancel drawing, or deselect | Escape |
| Undo / redo | Ctrl+Z / Ctrl+Y or Ctrl+Shift+Z |
| New, open, save, save as | Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S |

Shortcuts are ignored while text is being edited, except the file commands. A side panel shows the selected object's kind, ID, notes and, for rivers, Reverse. After drawing, the tool stays active so that several objects can be drawn in a row.

The map stays 2000 x 1400 units, which sets the initial view and zoom limits; drawing outside is allowed.

## Risks / Trade-offs

- [The approved look changes] → Show the new wobble and forests to the user early, before building tools on them.
- [Ripples of a long coast are slow to rebuild while dragging] → Measure; if too slow, leave out ripples on the object being dragged until release.
- [A lake drawn past the coast shows its shoreline in the sea] → Accepted for now; the user can reshape it.
- [Outlines that cross themselves look odd] → Filled with the non-zero rule, so they stay solid; the user can reshape or undo.
- [Moving land leaves its rivers behind] → Accepted and specified; multiple selection can come later.

## Migration Plan

There are no saved maps to convert. The prototype map becomes a document available through `--demo`, which `--check` also uses. `--symbols` is replaced by `--objects <count>`, which fills a map with test objects and lets the checks for 2,000 trees and 200 objects run.
