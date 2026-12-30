# Getting started

This is the start of a Rust version of Maurer. What exists is a trial viewer: it shows a project in 3D and cannot change or save it. To draw a building, use the [Python version of Maurer](https://github.com/volpison/maurer).

## Start the viewer

There is no download yet. In the project folder, with [Rust](https://rustup.rs/) installed, run:

```
cargo run --release -p winit-spike -- samples/house.maurer
```

The first time takes a few minutes. Leave out the file name to start with an empty window.

## Look at a building

- **Open…** (or Ctrl+O) chooses a `.maurer` project.
- Drag with the left mouse button to turn the building; use the mouse wheel to zoom.
- **Show up to:** hides the levels above the one you choose.

Apart from Ctrl+O, and Esc to close the level list, the controls work with the mouse only.

The line at the bottom says how many walls are shown.

## If something goes wrong

- A file that cannot be opened is explained in red at the bottom. A project already open stays open.
- If Maurer says it stopped unexpectedly, open it again.
- If Maurer says the graphics driver is not working, restart the computer or update the driver.
- If the graphics driver stops while Maurer is open, Maurer closes without a message. Start it again.
- On Linux, the file window and the error message need a desktop portal or the `zenity` program.
