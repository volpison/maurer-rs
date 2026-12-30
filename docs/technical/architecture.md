# Architecture

A Cargo workspace. Rules that take data in and give data out stay apart from the window and the graphics card (see [the conventions](../../CONVENTIONS.md)).

| Folder | What it holds |
|---|---|
| `crates/core/src/model.rs` | The building: levels, walls, openings, slabs, room names, location |
| `crates/core/src/rules.rs` | What makes an opening, a slab outline or a location possible |
| `crates/core/src/project_file.rs` | Reading `.maurer` files; the only part that touches the disk |
| `crates/geom/src/joints.rs` | The plan outline of each wall where walls meet |
| `crates/geom/src/solids.rs` | Walls with their openings, and slabs, as triangles |
| `crates/geom/src/camera.rs` | The orbit camera, and how dragging and the wheel move it |
| `scripts/python_figures.py` | Makes the figures the geometry is checked against |
| `crates/render/src/lib.rs` | Draws a mesh with `glow`, on OpenGL 2.1 or OpenGL ES 2.0 and newer |
| `apps/winit-spike/src/main.rs` | Starts the viewer, and explains when it cannot |
| `apps/winit-spike/src/window.rs` | The window and its OpenGL context, with `glutin` |
| `apps/winit-spike/src/app.rs` | Mouse, keyboard and the order of drawing |
| `apps/winit-spike/src/ui.rs` | Where the controls are and what is under the mouse; no drawing |
| `apps/winit-spike/src/paint.rs` | Draws controls and text into a picture, with `tiny-skia` and `fontdue` |
| `apps/winit-spike/src/overlay.rs` | Puts that picture over the window |
| `apps/winit-spike/src/shown.rs` | The open project and the level shown |
| `crates/core/tests/` | Tests of the reader, with files of older schemas |
| `samples/` | Projects to open by hand and to compare with the Python program |

The application keeps the name `winit-spike` for now; renaming it is a change of its own. The [spike](spike-plan.md) that chose this way of building the interface is recorded in the [decision log](decisions.md).

The renderer draws inside an interface that uses the same graphics context. It must leave that context as it found it, above all by using its own vertex array wherever the driver has them.

Elements are kept in vectors, in the order of the file, and found by ID. Unknown fields are kept in each element's `extra`, ready for when saving is added.
