// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! The building model and the `.maurer` file format, without any window or graphics code.

pub mod model;
mod project_file;
mod rules;

pub use project_file::{LoadError, SCHEMA_VERSION, from_slice, from_value, load};
