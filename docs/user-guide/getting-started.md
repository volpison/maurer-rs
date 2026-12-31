# Getting started

This is the start of a Rust version of Maurer. What exists is a trial viewer: it shows a project as a plan and in 3D, and cannot change or save it. To draw a building, use the [Python version of Maurer](https://github.com/volpison/maurer).

## Start the viewer

There is no download yet. In the project folder, with [Rust](https://rustup.rs/) installed, run:

```
cargo run --release -p maurer -- samples/house.maurer
```

The first time takes a few minutes. Leave out the file name to start with an empty window.

## Look at a building

**Open…** (or Ctrl+O) chooses a `.maurer` project.

Three buttons choose what the window shows. Each has a key.

| Button | Key | What you see |
|---|---|---|
| **Plan** | 1 | The floor plan of one level |
| **3D** | 2 | The building in 3D |
| **Side by side** | 3 | The plan on the left, 3D on the right. Maurer starts like this |

- On the plan, drag with the middle mouse button to move and use the wheel to zoom about the pointer.
- In 3D, drag with the left mouse button to turn the building and use the wheel to zoom.
- **Level:** chooses the level on the plan. The walls of the level below are shown in faint dashes.
- **Hide upper levels** (or H) makes the 3D view stop at the chosen level.
- The arrow in the corner of the plan points to north, when the project has a location.

Each space that walls close off is a room. The plan shows its area, measured between the faces of the walls, and the name it was given in the Python program. In a small room only the name or the area may fit; zoom in to see both.

The plan opens with the building in the middle. You cannot draw or select on it, or name rooms.

The keys above, Ctrl+O, and Esc to close the level list are all that works from the keyboard; the rest needs the mouse.

The line at the bottom says how many walls are shown in 3D.

## If something goes wrong

- A file that cannot be opened is explained in red at the bottom. A project already open stays open.
- If Maurer says it stopped unexpectedly, open it again.
- If Maurer says the graphics driver is not working, restart the computer or update the driver.
- If the graphics driver stops while Maurer is open, Maurer closes without a message. Start it again.
- On Linux, the file window and the error message need a desktop portal or the `zenity` program.
