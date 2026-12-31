# Tests

## Running the tests

```
cargo fmt --all --check                                  # formatting
cargo clippy --workspace --all-targets -- -D warnings    # lints
cargo test --workspace                                   # unit tests
node --test "scripts/*.test.mjs"                         # tests of the scripts
node scripts/check-docs.mjs                              # links, heading links and the docs index
node scripts/check-headers.mjs                           # SPDX lines in source files
```

## What the tests cover

`crates/core/tests/reader.rs`: the sample house, older schemas, unknown fields, newer files, the messages for files that cannot be opened and buildings that are impossible.

`crates/geom/tests/joints.rs`: walls that meet do not overlap, corners are filled, short and thick walls keep a proper shape.

`crates/geom/tests/parity.rs`: the camera, and the meshes of four files, must match the Python program. `crates/geom/tests/plan.rs`: what each level shows on the plan, and door and window symbols, zoom, grid and north arrow against the Python program.

`crates/geom/tests/rooms.rs`: the room cases of the Python tests, and the same rooms as Python on the samples and on 120 random wall layouts.

After the Python geometry, the plan or a sample changes, make the figures again with the Python repository beside this one:

```
PYTHONPATH=../maurer python scripts/python_figures.py             # Linux, macOS, Git Bash
PYTHONPATH=../maurer python scripts/python_plan_figures.py
$env:PYTHONPATH = "../maurer"; python scripts/python_figures.py    # PowerShell
$env:PYTHONPATH = "../maurer"; python scripts/python_plan_figures.py
```

The window is checked by hand: the items under "What both builds must do" in the [spike plan](spike-plan.md). On Linux, a missing driver feature can be imitated with Mesa variables, for example `MESA_GL_VERSION_OVERRIDE=1.4` to force OpenGL ES.

## What CI does

`.github/workflows/ci.yml` runs on every push to `main` and every pull request: the docs and script checks on Ubuntu, and formatting, lints and tests on Windows and Ubuntu.

## Writing a test

- A new rule gets a test in the matching file.
- A change to the data format also gets a migration test.
- A bug fix starts with a test that fails for the bug.
