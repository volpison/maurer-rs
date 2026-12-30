// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! Spike: the Maurer viewer with its interface in eframe.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;

use std::path::PathBuf;

const NO_OPENGL: &str = "Maurer could not start because the graphics driver is not working.\n\n\
                         Restart the computer or update the graphics driver, then try again.";

/// One attempt at opening the window, with this level of anti-aliasing.
fn run(file: Option<PathBuf>, samples: u16) -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Maurer")
            .with_inner_size([1000.0, 700.0]),
        depth_buffer: 24,
        multisampling: samples,
        ..Default::default()
    };
    // A broken driver can fail with an error or with a panic.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        eframe::run_native(
            "Maurer",
            options,
            Box::new(|creation| Ok(Box::new(app::App::new(creation, file)))),
        )
        .map_err(|error| error.to_string())
    }))
    .unwrap_or_else(|_| Err("the program stopped unexpectedly".to_owned()))
}

fn main() {
    let file = std::env::args_os().nth(1).map(PathBuf::from);
    // Some graphics chips offer no anti-aliasing: then go without it.
    let first = run(file.clone(), 4).inspect_err(|error| eprintln!("{error}"));
    let Err(failed) = first.or_else(|_| run(file, 0)) else {
        return;
    };
    eprintln!("{failed}");
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Maurer")
        .set_description(NO_OPENGL)
        .show();
    std::process::exit(1);
}
