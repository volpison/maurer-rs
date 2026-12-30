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

## What CI does

`.github/workflows/ci.yml` runs on every push to `main` and every pull request: the docs and script checks on Ubuntu, and formatting, lints and tests on Windows and Ubuntu.

## Writing a test

- A new rule gets a test in the matching file.
- A change to the data format also gets a migration test.
- A bug fix starts with a test that fails for the bug.
