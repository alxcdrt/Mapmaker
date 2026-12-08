# Proposal

## Why

Mapmaker will be a Rust desktop editor for drawing fictional worlds in an ink-and-parchment style. egui keeps the whole editor in Rust, but curved lettering and hand-drawn lines are not built into it, so we need to prove it can produce the look before planning the editor on top of it.

## What Changes

- Add a desktop prototype: one window showing a hardcoded parchment scene with a coastline, a river, a forest and labels.
- Draw hand-drawn ink lines that look the same every time the map is opened.
- Draw names along curves.
- Support smooth pan and zoom.
- Export the visible map as a PNG at four times screen resolution.
- End with the user's go/no-go decision: plan the editor in egui, or switch the UI to Tauri.

Out of scope: drawing and editing tools, saving and loading, undo, roads, bridges, cities, mountains, object IDs and notes, importing symbols.

## Capabilities

### New Capabilities

- `map-rendering`: how a map looks on screen (ink lines, symbols, curved labels) and how the user pans and zooms it.
- `image-export`: turning the map into an image file.

### Modified Capabilities

None.

## Impact

- New Rust workspace; the repository has no code yet.
- New dependencies for the window, GPU drawing, path tessellation, fonts and PNG encoding (see design.md).
- One openly licensed font bundled with the application.
