# Mapmaker

A desktop app for drawing maps of fictional worlds by hand, in ink on parchment. Sketch a coastline, add rivers, mountains, cities and countries, then export the map as a large image for your novel, game or world-building notes.

![A map of an imaginary island with three countries, mountains, a forest, roads and towns, in an ornate border with a title and a compass rose](docs/example-map.jpg)

## Features

- **Draw the land:** coasts, lakes, rivers, forests, mountains and hills. Your lines become hand-drawn ink strokes.
- **Fill the world:** cities, towns, castles, ruins, temples and towers, joined by roads and trails. Bridges appear where roads cross rivers.
- **Divide it into countries:** their colors and borders stop at the shore by themselves.
- **Name everything:** labels curve along any line you draw.
- **Finish the map:** three styles of border, a title on a scroll and a compass rose.
- **Change your mind:** everything can be moved, reshaped, locked and undone, and every object can have notes.
- **Export it:** PNG images 8000 pixels wide or tall.

## Getting started

Mapmaker is written in Rust, and there is no ready-made download yet. It has only been tried on Windows.

1. Install [Rust](https://www.rust-lang.org/tools/install).
2. Download this repository, and open a terminal in its folder.
3. Start Mapmaker. The first time takes a few minutes.

```
cargo run --release -p mapmaker
```

To start with an example map instead of an empty one:

```
cargo run --release -p mapmaker -- --demo
```

## How to use it

### Drawing

Choose a tool from the column on the left, then drag to draw or click to add a place. Areas close by themselves when you let go. Move the mouse over a tool to see its name and key.

| Tool | Key | Draws |
|---|---|---|
| Select | V | Nothing; selects and changes objects |
| Land | A | An outline |
| Lake | L | An outline |
| River | R | A line from source to mouth |
| Forest | F | An outline, filled with trees |
| Mountains | M | An outline, filled with mountains |
| Hills | H | An outline, filled with hills |
| Country | B | An outline; only land inside it counts, so cross the sea freely |
| Road | D | A line; make it a trail in the panel on the right |
| City | C | A place: click where it is |
| Town | T | A place: click where it is |
| Point of Interest | P | A place: click where it is, then choose its symbol in the panel on the right |
| Label | N | A line that the text follows |
| Title | I | A title on a scroll: click where it is |
| Compass Rose | W | A compass rose: click where it is |
| Border | E | A rectangle around the map, from corner to corner |

Bridges appear by themselves where roads cross rivers. Trees, mountains and hills make way for roads and trails.

Countries share no land: where they overlap, the one in front has it. New countries are in front; use **Bring to Front** in the panel on the right to change that. To select land that a country covers, click its coast.

A map can have one border; drawing again moves it. Everything outside it is hidden, not deleted, so land can run off the edge.

After adding a place, label, title or country, type its name. Press Enter or click the map when you are done.

### Changing objects

With the Select tool, click an object to select it. Then:

| To | Do this |
|---|---|
| Move it | Drag it |
| Reshape it | Drag one of its points |
| Add a point | Double-click its line |
| Remove a point | Right-click the point |
| Delete it | Delete |
| Write notes about it | Use the panel on the right |
| Swap a river's source and mouth, or turn a label around | **Reverse** in the panel on the right |
| Move the name of a place or country | Select the place or country, then drag its name |
| Resize the border | Click it, then drag one of its points |
| Change a name, symbol, style, color, size or letter spacing | Use the panel on the right |

To keep an object from being moved, reshaped or deleted by mistake, select it and tick **Locked** in the panel on the right. Dragging it then pans the map. Untick it to unlock it.

### Several objects at once

| To | Do this |
|---|---|
| Select one more, or one less | Shift+click it |
| Select everything in a box | Hold Shift and drag, with the Select tool |
| Select everything | Ctrl+A |
| Select an island or country and everything on it | Select the land or country, then **Select Everything On It** in the panel on the right |
| Move them | Drag one of them |
| Delete them | Delete |
| Lock or unlock them | **Locked** in the panel on the right |
| Copy them | Ctrl+C, then Ctrl+V with the mouse where you want them, even in another map |
| Duplicate them | Ctrl+D |

A box, Ctrl+A and **Select Everything On It** leave out locked objects. Copying and duplicating work for a single object too, but not for the border.

### Cancelling and undoing

Escape abandons what you are drawing or moving, or else deselects. Undo with Ctrl+Z and redo with Ctrl+Y or Ctrl+Shift+Z.

### Moving around

Turn the mouse wheel to zoom. To pan, drag with the middle mouse button, hold Space and drag, or use the Select tool and drag anywhere except on selected objects.

### Files

| To | Do this |
|---|---|
| Start a new map | **New** or Ctrl+N |
| Open a map | **Open** or Ctrl+O |
| Save | **Save** or Ctrl+S |
| Save to another file | **Save As** or Ctrl+Shift+S |
| Save an image | **Export PNG**: the whole map within its border, 8000 pixels along its longer side. Without a border, the visible map at four times its size on screen |
| Save an image of part of a map with a border | **Export View**: the visible map, at four times its size on screen |

Maps are saved as `.mapmaker` files. A `*` in the window title means that there are unsaved changes.

## Development

| Folder | Contents |
|---|---|
| [crates/map-core](crates/map-core) | Maps, editing and files, without any user interface |
| [crates/mapmaker](crates/mapmaker) | The app: its window, drawing on the GPU and exporting |
| [openspec](openspec) | What the app should do, and the plans behind each feature, in [OpenSpec](https://github.com/Fission-AI/OpenSpec) format |

The window uses [egui](https://github.com/emilk/egui), and maps are drawn with [wgpu](https://wgpu.rs). Run the tests, which need a GPU, with `cargo test`.

Options for testing go after `--`:

| Option | Effect |
|---|---|
| `--demo` | Start with a ready-made map |
| `--objects <count>` | Start with a map of many objects |
| `--check <folder>` | Navigate and edit for about 30 seconds, then save frame times and images to the folder and close |

## Credits

Lettering uses IM Fell English Italic, under the [SIL Open Font License](crates/map-core/assets/OFL.txt).
