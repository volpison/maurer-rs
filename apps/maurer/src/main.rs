// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! The Maurer viewer, with its own interface on winit and glow.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod overlay;
mod paint;
mod plan_paint;
mod shown;
mod ui;
mod window;

use std::cell::Cell;
use std::path::PathBuf;

const NO_OPENGL: &str = "Maurer could not start because the graphics driver is not working.\n\n\
                         Restart the computer or update the graphics driver, then try again.";
const STOPPED: &str = "Maurer stopped unexpectedly.\n\nOpen it again.";

fn main() {
    let file = std::env::args_os().nth(1).map(PathBuf::from);
    // Set once the window exists, to tell a driver problem from a later failure.
    let created = Cell::new(false);
    // A broken driver can fail with an error or with a panic.
    let result =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app::run(file, &created)))
            .unwrap_or_else(|_| Err("the program stopped unexpectedly".to_owned()));
    let Err(error) = result else {
        return;
    };
    eprintln!("{error}");
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Maurer")
        .set_description(if created.get() { STOPPED } else { NO_OPENGL })
        .show();
    std::process::exit(1);
}
