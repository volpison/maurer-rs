# Getting started

This is the start of a Rust version of Maurer. What exists is a trial viewer, built in two ways while we choose between them: it shows a project in 3D and cannot change or save it. To draw a building, use the [Python version of Maurer](https://github.com/volpison/maurer).

## Start the viewer

There is no download yet. In the project folder, with [Rust](https://rustup.rs/) installed, run:

```
cargo run --release -p eframe-spike -- samples/house.maurer
```

Put `winit-spike` in place of `eframe-spike` to start the other build. Both work the same, except that the `winit-spike` controls can only be used with the mouse (and Ctrl+O).

The first time takes a few minutes. Leave out the file name to start with an empty window.

## Look at a building

- **Open…** (or Ctrl+O) chooses a `.maurer` project.
- Drag with the left mouse button to turn the building; use the mouse wheel to zoom.
- **Show up to:** hides the levels above the one you choose.

The line at the bottom says how many walls are shown.

## If something goes wrong

- A file that cannot be opened is explained in red at the bottom. A project already open stays open.
- If Maurer says it stopped unexpectedly, open it again.
- If Maurer says the graphics driver is not working, restart the computer or update the driver.
- On Linux, the file window and the error message need a desktop portal or the `zenity` program.
