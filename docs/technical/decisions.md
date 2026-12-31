# Decision log

One short paragraph per decision, newest last: what was decided, why, and what was left out. Future you forgets the why.

Template for a new entry:

```
## Short title (YYYY-MM)

Decided: …
Why: …
Left out: … (and when to revisit it, if ever)
```

The first entries below came from Fabulator and apply to every project started from this template. Change them if a project decides otherwise, and say so in a new entry.

## Docs live in the repository (2026-11)

Decided: documentation is Markdown under `docs/`, next to the code, with a short README that links to it.
Why: it changes in the same pull request as the code, it is reviewed with it, and a link check can keep it healthy. A wiki drifts away from the code.
Left out: a hosted documentation site. Add one only when readers need it.

## Every change is a pull request from a branch (2026-11)

Decided: nothing is pushed to `main`; each change is a pull request with one topic and a "Check before merging" list.
Why: small, checked changes are easy to review and easy to undo, and CI judges them before they land.
Left out: direct pushes, even for tiny fixes.

## A new kind of document keeps its data under one key (2026-11)

Decided: when a project learns a new kind of document, all of its data lives under one key named after it (`"game": { ... }`).
Why: kinds do not mix their lists with the shared parts, and an older version that does not know the kind leaves the key untouched.
Left out: moving every kind into a common `world` and `document` layout; it would touch everything without adding a feature, and a minimum reader version makes it safe to do later as its own step.

## Releases are one command and a tag check (2026-11)

Decided: the version is changed everywhere by one command (`node scripts/version.mjs set`), and the release workflow refuses a tag that does not match. It creates a draft release; a person publishes it.
Why: Fabulator keeps its version in five files; they drifted before this existed, and an installer was once named from the wrong one. A draft keeps the last decision with a person.
Left out: publishing automatically, and any particular build: each project adds its own build steps to the workflow.

## Pure moves and behaviour changes are separate pull requests (2026-11)

Decided: a refactor that changes no behaviour is its own pull request.
Why: a pure move is easy to check (the tests do not change); a mixed one hides mistakes.
Left out: "while I am here" fixes in a move.

## Recipes are copy-in, not built in (2026-11)

Decided: stack-specific material (Tauri + Svelte, Python desktop) lives in `docs/recipes/` and inactive workflow files in `recipes/`; the template's active CI only checks docs.
Why: the template stays language-neutral and green on its own, and a project copies only what its stack needs. The older projects' code was not carried over, only their habits.
Left out: a full starter app per stack. Add one only when two projects have needed the same scaffolding.

## MIT by default, with SPDX lines in every source file (2026-11)

Decided: projects use the MIT licence unless they say otherwise, and each source file starts with `SPDX-FileCopyrightText` and `SPDX-License-Identifier`; `scripts/check-headers.mjs` checks this in CI.
Why: a file copied elsewhere still says who owns it and under which licence, and a rule nobody checks drifts.
Left out: a list of contributors in each file (Git history has it) and full REUSE compliance (a `LICENSES/` folder and licensing information for docs, data and images). Revisit if a project mixes licences or must pass the REUSE linter.

## A separate repository for the Rust version (2026-12)

Decided: the Rust version lives in `maurer-rs`; the Python program stays in `maurer` and remains the reference.
Why: each has its own tools, checks and releases.
Left out: renaming the repositories. Revisit when the Rust version can replace the Python one.

## The reader is strict about value types (2026-12)

Decided: an ID must be a whole number, a length a number, a name text, and a list a list. Such a file is reported as damaged.
Why: Maurer always writes these types. The Python reader also accepts some others (such as `2.5` as an ID, cut to 2), which would only hide a mistake made by hand.
Left out: matching the Python reader in every such case. Revisit if a real file is refused.

## Geometry matches Python in shape, not bit for bit (2026-12)

Decided: the Rust geometry repeats the steps of the Python one, and is checked by triangle count, area, volume and bounding box of sample files.
Why: where a door or window ends exactly on the end of a wall, a corner lies on the cut, and rounding decides which side it falls. NumPy rounds differently, which can add or remove a face inside the solid. In random buildings compared during the port, volume and bounding box agreed; with NumPy's matrix products written out as plain sums, area agreed too.
Left out: treating tiny distances as zero. It would have to change both programs.

## Walls and slabs are built around their own start (2026-12)

Decided: cuts and triangles are worked out relative to the wall start, or the first corner of a slab, and moved back at the end.
Why: far from the origin, rounding upset the fixed tolerances, and the volume of a solid could change with where it stood.
Left out: changing the corner calculation in `joints.rs`, which showed no such effect on volume.

## The minimum Rust version is 1.95 (2026-12)

Decided: the workspace asks for Rust 1.95 instead of 1.85.
Why: `eframe` 0.38 needs it.
Left out: an older `eframe`. Revisit when the spike is decided.

## The renderer also works on OpenGL ES (2026-12)

Decided: the shared renderer draws on desktop OpenGL 2.1 or newer and on OpenGL ES 2.0 or newer.
Why: `eframe` falls back to OpenGL ES when it cannot get desktop OpenGL, and refusing it would leave a working computer without a 3D view.
Left out: asking `eframe` for desktop OpenGL only.

## The eframe build retries without anti-aliasing (2026-12)

Decided: the window is asked for with 4x anti-aliasing, and once more without it if that fails.
Why: `eframe` does not start when the graphics chip cannot give the number of samples asked for.
Left out: never using anti-aliasing; edges look clearly better with it.

## The winit build draws its interface into one picture (2026-12)

Decided: controls and text are drawn on the processor with `tiny-skia` and `fontdue`, only when something changes, and laid over the 3D view as one texture. It uses the same Ubuntu Light font as `eframe`, from the `epaint_default_fonts` crate.
Why: it is the least code for a few controls, and the same font keeps the size comparison fair.
Left out: text shaping, keyboard focus on controls and a general widget system. If this build wins, they have to be written or chosen, and the font's licence must ship with the program.

## The interface is built on winit and glow (2026-12)

Decided: the viewer uses `winit`, `glutin` and `glow`, with its own small interface drawn by `tiny-skia` and `fontdue`. The `eframe` build is removed; it stays in the Git history.
Why: the program is less than half the size, the bar set in the [spike plan](spike-plan.md), and its owner prefers it.

| | `eframe` | `winit` + `glow` |
|---|---|---|
| Release size, Windows | 4.37 MB | 1.23 MB |
| Release size, Linux | 5.8 MB | 2.6 MB |
| Crates used | 143 | 99 |
| Lines in the app, tests included, when first built | 362 | 1,322 |

Both showed the driver message when started without a graphics driver, and both crashed with an access violation when the driver was switched off while they were open. Memory, start time and build time were not measured.

What this costs: controls such as text boxes, tables, dialogs and charts have to be written or chosen one by one, and the controls have no keyboard access or screen reader support. The font's licence (Ubuntu Font Licence) must ship with the program once it is distributed.
Left out: `eframe`. Revisit if the interface costs more to keep up than the size is worth.

## What the eframe build leaves behind (2026-12)

Decided: the minimum Rust version stays 1.95, now needed by the font crate `epaint_default_fonts`. The renderer keeps drawing on OpenGL ES, which the viewer falls back to. The entry about retrying without anti-aliasing no longer applies: the viewer picks from the configurations the driver offers.
Why: the earlier entries gave `eframe` as the reason.
Left out: an older font crate, to allow an older Rust.

## No autosave yet, but required before editing (2026-12)

Decided: the Rust version must save its work automatically before it can edit anything.
Why: a driver that stops while the program is open ends it at once, and no message or cleanup can run.
Left out: trying to survive the driver stopping. A context that reports driver resets may be tried later.

## Three views, and a plan drawn by the processor (2026-12)

Decided: the window shows the plan, the 3D view, or both side by side. The plan is drawn with `tiny-skia`, as the controls are. It opens with the building in the middle, zoomed out if it would not fit; the Python program opens with the point (0, 0) near the lower left.
Why: the owner wants all three views, and a building drawn far from (0, 0) must not open off screen. `tiny-skia` is compiled for speed rather than size: on a 1920×1080 window on a Linux machine without a graphics card, a frame of the sample house took about 125 ms built for size, about 39 ms after copying the plan instead of blending it and drawing grid lines as rectangles, and 12 to 20 ms built for speed, for about 90 KB more.
Left out: drawing the plan with `glow`, to try if panning stutters on a real computer. A movable divider.
