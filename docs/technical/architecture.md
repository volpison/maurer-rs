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
| `apps/eframe-spike/src/main.rs` | Opens the window, and explains when it cannot |
| `apps/eframe-spike/src/app.rs` | The toolbar, 3D view and status line |
| `crates/core/tests/` | Tests of the reader, with files of older schemas |
| `samples/` | Projects to open by hand and to compare with the Python program |

The `winit` + `glow` build arrives with a later step of the [spike plan](spike-plan.md), and the losing build is then removed.

The renderer draws inside an interface that uses the same graphics context. It must leave that context as it found it, above all by using its own vertex array wherever the driver has them.

Elements are kept in vectors, in the order of the file, and found by ID. Unknown fields are kept in each element's `extra`, ready for when saving is added.
