# Roadmap

## What this is

A Rust version of [Maurer](https://github.com/volpison/maurer), a small BIM program for drawing a building and studying its sun and heat. It aims to be compact and to run on modest computers.

## What it is not

- Not a second file format: it reads the same `.maurer` files as the Python program.
- Not a replacement until it does what the Python program does. New features go there first.
- Not a full BIM or CAD suite.

## Now

The [spike](docs/technical/spike-plan.md) is finished: the interface is built on `winit` + `glow`.

1. ✅ Read `.maurer` files
2. ✅ Geometry: wall joints, openings, meshes and camera
3. ✅ The `eframe` build
4. ✅ The `winit` + `glow` build
5. ✅ Measure, decide, remove the other build

## Next

1. The plan view, read-only: ✅ plan, level list and views; rooms with names and areas still to come.
2. Saving, with autosave. Required before anything can be edited.
3. Drawing walls.

## Later

The rest of editing, shadows, the sun study and the heat estimate.
