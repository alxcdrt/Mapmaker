# Design

## Context

`toolbar` in `app.rs` shows everything in one wrapping row, with the tools from the flat list `TOOLS`, which also supplies the keys. The map's symbols are drawn in code as `Mesh`es of colored triangles, uploaded to the GPU for the map. The window follows the Windows theme, so it can be dark. See proposal.md for motivation.

## Goals / Non-Goals

**Goals:**
- Icons come from the map's own drawings where they exist, so that the two stay alike.

**Non-Goals:**
- A general set of icons for the rest of the window.

## Decisions

### Icons are meshes drawn by egui

Each icon is a `Mesh`, built once at the start, scaled and centered to fit its tile, and converted to an `egui::Mesh`. Places, trees, mountains, hills and the compass rose reuse the functions that draw them on the map. The rest (Select, areas, lines, Label, Title and Border) are new, simple drawings with the same ink, parchment and water colors. The window is already multisampled, so edges are smooth.

Details of the map's drawings may be too fine at 32 points. If so, that icon gets thicker lines or fewer details, while keeping the symbol's outline.

Alternatives: image files, which would need an image library, blur at other scales and drift from the map; or an icon font, which would not look like the map.

### Parchment tiles

Every icon sits on a small parchment tile, in light and dark windows alike, since ink would vanish against dark gray. The chosen tool has a thick border in the theme's selection color, and a hovered one a thin border.

### Groups

`TOOLS` becomes a list of groups. Keyboard shortcuts go through all groups in order.

### Names

egui delays tooltips by default and waits for the mouse to be still. Both are turned off for the column only, so other tooltips behave as before. Each icon also gives its name to screen readers.

### Layout

A fixed-width panel on the left below the top row, holding a vertical scroll area. With 32-point icons, ten rows and four lines take under 450 points, well within the window's 900.

## Risks / Trade-offs

- [City and Town, or Mountains and Hills, look alike when small] → The icons are shown to the user at their real size before the column is built.
- [Users look for the names they know] → They appear at once on hover, keys are unchanged, and the order within groups follows the README.
