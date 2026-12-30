# Spike plan

**Finished (2026-12).** `winit` + `glow` was chosen: see [the decision log](decisions.md). The plan below is kept as it was.

The question: should the interface be built with `eframe`, or with `winit` + `glow` and our own small interface?

## What both builds must do

1. Open a `.maurer` file from an **Open** button and a system file dialog.
2. Show walls (joined at corners, with door and window openings) and slabs in 3D.
3. Orbit and zoom with the mouse.
4. Switch the highest level shown, and show a status line with the number of walls.
5. Say plainly why when a file cannot be opened.
6. Say plainly when OpenGL is not working, without crashing.

Items 1, 4 and 5 need buttons and text on purpose: this is where the two options differ. Editing, saving, the plan view, shadows, the sun study and heat are not in the spike.

## Layout

`crates/core` (model and reader), `crates/geom` (joints, openings, meshes, camera) and `crates/render` (draws a mesh with `glow`) are shared. `apps/eframe-spike` and `apps/winit-spike` hold only the window and interface. The losing app is removed.

Option A uses `eframe` with its `glow` backend. Option B uses `winit` 0.30 (0.31 is still beta), `glutin`, `glutin-winit` and `glow`, with `tiny-skia` and `fontdue` for the interface.

## Steps, one pull request each

1. Core: model, reader, samples and checks
2. Geometry
3. The `eframe` build
4. The `winit` + `glow` build
5. Measure, decide and record it in [the decision log](decisions.md)

## Checking against Python

For each sample, record the triangle count, surface area and bounding box of the mesh made by the Python code. The Rust results must match: area and box within 0.001, triangle count exactly for the samples (see [the decision log](decisions.md)).

## What to measure

Release builds on Windows: program size, dependencies (`cargo tree`, `cargo bloat`), clean build time, start time, memory, lines of code, what was hard, and what happens without a working graphics driver.

## How to decide

Choose `eframe` unless `winit` + `glow` is clearly better: less than half the size, and an interface worth keeping up by hand.
