# Mapmaker

A desktop tool for drawing maps of fictional worlds in ink on parchment.

```
cargo run --release -p mapmaker
```

## Drawing

Choose a tool, then drag to draw or click to add a place. Areas close by themselves when you let go.

| Tool | Key | Draws |
|---|---|---|
| Select | V | Nothing; selects and changes objects |
| Land | A | An outline |
| Lake | L | An outline |
| River | R | A line from source to mouth |
| Forest | F | An outline, filled with trees |
| Mountains | M | An outline, filled with mountains |
| Hills | H | An outline, filled with hills |
| Road | D | A line; make it a trail in the panel on the right |
| Country | B | An outline; only land inside it counts, so cross the sea freely |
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
| Swap a river's source and mouth, or turn a label around | **Reverse** in the panel on the right |
| Move the name of a place or country | Select the place or country, then drag its name |
| Resize the border | Click it, then drag one of its points |
| Change a name, symbol, style, color, size or letter spacing | Use the panel on the right |

To keep an object from being moved, reshaped or deleted by mistake, select it and tick **Locked** in the panel on the right. Dragging it then pans the map. Untick it to unlock it.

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
| Save an image | **Export PNG**: the whole map within its border, 8000 pixels along its longer side. Without a border, the visible map at four times its size on screen |
| Save an image of part of a map with a border | **Export View**: the visible map, at four times its size on screen |

Maps are saved as `.mapmaker` files. A `*` in the window title means that there are unsaved changes.

## Options for testing

| Option | Effect |
|---|---|
| `--demo` | Start with a ready-made map |
| `--objects <count>` | Start with a map of many objects |
| `--check <folder>` | Navigate and edit for about 30 seconds, then save frame times and images to the folder and close |

Labels use IM Fell English Italic, under the [SIL Open Font License](crates/map-core/assets/OFL.txt).
