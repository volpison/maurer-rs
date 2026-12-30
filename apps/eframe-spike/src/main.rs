// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! Spike: the Maurer viewer with its interface in eframe.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;

use std::cell::Cell;
use std::path::PathBuf;

const NO_OPENGL: &str = "Maurer could not start because the graphics driver is not working.\n\n\
                         Restart the computer or update the graphics driver, then try again.";

const STOPPED: &str = "Maurer stopped unexpectedly.\n\nOpen it again.";

/// Why the program ends with an error. The text inside is for a log, not for the user.
#[derive(Debug, PartialEq)]
enum Failure {
    /// The window never opened.
    Graphics(String),
    /// The viewer was open when it failed.
    Stopped(String),
}

/// Try with anti-aliasing, and without it if the window did not open: some graphics
/// chips offer none. `attempt` sets the flag once the viewer is being created.
fn start(mut attempt: impl FnMut(u16, &Cell<bool>) -> Result<(), String>) -> Result<(), Failure> {
    let created = Cell::new(false);
    let mut result = attempt(4, &created);
    if let Err(error) = &result
        && !created.get()
    {
        eprintln!("{error}");
        result = attempt(0, &created);
    }
    result.map_err(|error| {
        if created.get() {
            Failure::Stopped(error)
        } else {
            Failure::Graphics(error)
        }
    })
}

/// One attempt at opening the window, with this level of anti-aliasing.
fn run(file: Option<PathBuf>, samples: u16, created: &Cell<bool>) -> Result<(), String> {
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
            Box::new(|creation| {
                created.set(true);
                Ok(Box::new(app::App::new(creation, file)))
            }),
        )
        .map_err(|error| error.to_string())
    }))
    .unwrap_or_else(|_| Err("the program stopped unexpectedly".to_owned()))
}

fn main() {
    let file = std::env::args_os().nth(1).map(PathBuf::from);
    let Err(failure) = start(|samples, created| run(file.clone(), samples, created)) else {
        return;
    };
    let (error, message) = match failure {
        Failure::Graphics(error) => (error, NO_OPENGL),
        Failure::Stopped(error) => (error, STOPPED),
    };
    eprintln!("{error}");
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Maurer")
        .set_description(message)
        .show();
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_does_not_open_is_tried_without_anti_aliasing() {
        let mut tried = Vec::new();
        let result = start(|samples, _| {
            tried.push(samples);
            Err("no config".to_owned())
        });
        assert_eq!(tried, [4, 0]);
        assert_eq!(result, Err(Failure::Graphics("no config".to_owned())));
    }

    #[test]
    fn a_viewer_that_was_open_is_not_started_again() {
        let mut tried = Vec::new();
        let result = start(|samples, created| {
            tried.push(samples);
            created.set(true);
            Err("boom".to_owned())
        });
        assert_eq!(tried, [4]);
        assert_eq!(result, Err(Failure::Stopped("boom".to_owned())));
    }
}
