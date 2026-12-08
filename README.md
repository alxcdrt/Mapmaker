# Mapmaker

A desktop tool for drawing maps of fictional worlds in ink on parchment.

```
cargo run --release -p mapmaker
```

## Drawing

Choose a tool and drag. Areas close by themselves when you let go.

| Tool | Key | Draws |
|---|---|---|
| Select | V | Nothing; selects and changes objects |
| Land | A | An outline |
| Lake | L | An outline |
| River | R | A line from source to mouth |
| Forest | F | An outline, filled with trees |

## Changing objects

With the Select tool, click an object to select it. Then:

| To | Do this |
|---|---|
| Move it | Drag it |
| Reshape it | Drag one of its points |
| Add a point | Double-click its line |
| Remove a point | Right-click the point |
| Delete it | Delete |
| Write notes about it | Use the panel on the right |
| Swap a river's source and mouth | **Reverse** in the panel on the right |

Escape abandons what you are drawing or moving, or else deselects. Undo with Ctrl+Z and redo with Ctrl+Y or Ctrl+Shift+Z.

## Moving around

Turn the mouse wheel to zoom. To pan, drag with the middle mouse button, hold Space and drag, or use the Select tool and drag anywhere except on the selected object.

## Files

| To | Do this |
|---|---|
| Start a new map | **New** or Ctrl+N |
| Open a map | **Open** or Ctrl+O |
| Save | **Save** or Ctrl+S |
| Save to another file | **Save As** or Ctrl+Shift+S |
| Save an image | **Export PNG**: the visible map, at four times its size on screen |

Maps are saved as `.mapmaker` files. A `*` in the window title means that there are unsaved changes.

## Options for testing

| Option | Effect |
|---|---|
| `--demo` | Start with a ready-made map |
| `--objects <count>` | Start with a map of many objects |
| `--font <file>` | Font file for the labels |
| `--check <folder>` | Navigate and edit for about 20 seconds, then save frame times and images to the folder and close |

Labels use IM Fell English Italic, under the [SIL Open Font License](crates/map-core/assets/OFL.txt).
