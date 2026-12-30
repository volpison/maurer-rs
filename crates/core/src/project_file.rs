// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! Reading the `.maurer` file format. See docs/technical/file-format.md.

use std::collections::HashSet;
use std::fmt;
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::model::{
    Extra, Level, Opening, OpeningKind, Point, Project, RoomName, Site, Slab, Wall,
};
use crate::rules::{opening_fits, outline_possible, site_possible};

pub const SCHEMA_VERSION: i64 = 6;
const FILE_TYPE: &str = "maurer-project";

/// Why a project cannot be opened, in words meant for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadError {
    Unreadable,
    NotMaurer,
    Newer,
    Damaged,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unreadable => "The file could not be read. Check that it still exists.",
            Self::NotMaurer => "This is not a Maurer project. Choose a .maurer file.",
            Self::Newer => "This project needs a newer Maurer. Update Maurer and try again.",
            Self::Damaged => "This project file is damaged. Try the .bak file next to it.",
        })
    }
}

impl std::error::Error for LoadError {}

type Result<T> = std::result::Result<T, LoadError>;
use LoadError::Damaged;

pub fn load(path: impl AsRef<Path>) -> Result<Project> {
    let content = std::fs::read(path).map_err(|_| LoadError::Unreadable)?;
    from_slice(&content)
}

pub fn from_slice(content: &[u8]) -> Result<Project> {
    from_value(serde_json::from_slice(content).map_err(|_| Damaged)?)
}

pub fn from_value(data: Value) -> Result<Project> {
    let Value::Object(mut data) = data else {
        return Err(LoadError::NotMaurer);
    };
    if data.get("file_type").and_then(Value::as_str) != Some(FILE_TYPE) {
        return Err(LoadError::NotMaurer);
    }
    if integer(&data, "min_reader_version")? > SCHEMA_VERSION {
        return Err(LoadError::Newer);
    }
    let schema = integer(&data, "schema_version")?;
    if schema < 1 {
        return Err(Damaged);
    }
    let mut building = match data.get("building") {
        Some(Value::Object(building)) => building.clone(),
        _ => return Err(Damaged),
    };
    migrate(&mut building, schema)?;

    let mut ids = HashSet::new();
    let mut claim = |id: i64| if ids.insert(id) { Ok(id) } else { Err(Damaged) };

    let mut levels = Vec::new();
    for item in objects(&building, "levels")? {
        levels.push(Level {
            id: claim(integer(item, "id")?)?,
            name: text(item, "name")?,
            elevation: number(item, "elevation")?,
            extra: unknown(item, &["id", "name", "elevation"]),
        });
    }
    if levels.is_empty() {
        return Err(Damaged);
    }
    let on_a_level = |id: i64| levels.iter().any(|level| level.id == id);

    let mut walls: Vec<Wall> = Vec::new();
    for item in objects(&building, "walls")? {
        let wall = Wall {
            id: claim(integer(item, "id")?)?,
            level_id: integer(item, "level_id")?,
            start: point(item.get("start"))?,
            end: point(item.get("end"))?,
            thickness: number(item, "thickness")?,
            height: number(item, "height")?,
            extra: unknown(
                item,
                &["id", "level_id", "start", "end", "thickness", "height"],
            ),
        };
        if wall.start == wall.end
            || !wall.length().is_finite()
            || !on_a_level(wall.level_id)
            || wall.thickness <= 0.0
            || wall.height <= 0.0
        {
            return Err(Damaged);
        }
        walls.push(wall);
    }

    let mut openings: Vec<Opening> = Vec::new();
    for item in objects(&building, "openings")? {
        let opening = Opening {
            id: claim(integer(item, "id")?)?,
            wall_id: integer(item, "wall_id")?,
            kind: match text(item, "kind")?.as_str() {
                "door" => OpeningKind::Door,
                "window" => OpeningKind::Window,
                _ => return Err(Damaged),
            },
            offset: number(item, "offset")?,
            width: number(item, "width")?,
            height: number(item, "height")?,
            sill: number(item, "sill")?,
            extra: unknown(
                item,
                &["id", "wall_id", "kind", "offset", "width", "height", "sill"],
            ),
        };
        let wall = walls
            .iter()
            .find(|wall| wall.id == opening.wall_id)
            .ok_or(Damaged)?;
        if !opening_fits(wall, &opening, &openings) {
            return Err(Damaged);
        }
        openings.push(opening);
    }

    let mut slabs = Vec::new();
    for item in objects(&building, "slabs")? {
        // 0.3 may edit a version 4 file without slabs, and adds its own kind.
        let item = if item.contains_key("outline") {
            item.clone()
        } else {
            outlined(item)?
        };
        let slab = Slab {
            id: claim(integer(&item, "id")?)?,
            level_id: integer(&item, "level_id")?,
            outline: list(&item, "outline")?
                .iter()
                .map(|corner| point(Some(corner)))
                .collect::<Result<_>>()?,
            thickness: number(&item, "thickness")?,
            extra: unknown(&item, &["id", "level_id", "outline", "thickness"]),
        };
        if !on_a_level(slab.level_id) || slab.thickness <= 0.0 || !outline_possible(&slab.outline) {
            return Err(Damaged);
        }
        slabs.push(slab);
    }

    let mut room_names = Vec::new();
    let mut dropped = Vec::new();
    for item in objects(&building, "room_names")? {
        let tag = RoomName {
            id: integer(item, "id")?,
            level_id: integer(item, "level_id")?,
            at: point(item.get("at"))?,
            name: text(item, "name")?,
            extra: unknown(item, &["id", "level_id", "at", "name"]),
        };
        if tag.name.trim().is_empty() {
            return Err(Damaged);
        }
        // 0.4 deletes a level without knowing about its names
        if on_a_level(tag.level_id) {
            claim(tag.id)?;
            room_names.push(tag);
        } else {
            dropped.push(tag.id);
        }
    }
    if dropped.iter().any(|id| ids.contains(id)) {
        return Err(Damaged);
    }

    let site = match building.get("site") {
        Some(Value::Null) => None,
        Some(Value::Object(item)) => {
            let site = Site {
                latitude: number(item, "latitude")?,
                longitude: number(item, "longitude")?,
                utc_offset: number(item, "utc_offset")?,
                north: number(item, "north")?,
                extra: unknown(item, &["latitude", "longitude", "utc_offset", "north"]),
            };
            if !site_possible(&site) {
                return Err(Damaged);
            }
            Some(site)
        }
        _ => return Err(Damaged),
    };

    let mut next_id = integer(&building, "next_id")?;
    for id in &ids {
        next_id = next_id.max(id.checked_add(1).ok_or(Damaged)?);
    }

    let building_extra = unknown(
        &building,
        &[
            "next_id",
            "levels",
            "walls",
            "openings",
            "slabs",
            "room_names",
            "site",
        ],
    );
    let min_reader = data.get("min_reader_version").cloned();
    data.retain(|key, _| {
        ![
            "file_type",
            "schema_version",
            "min_reader_version",
            "building",
        ]
        .contains(&key.as_str())
    });
    // From a newer file, the two version numbers are kept for saving later.
    if schema > SCHEMA_VERSION {
        data.insert("schema_version".into(), json!(schema));
        data.insert("min_reader_version".into(), min_reader.ok_or(Damaged)?);
    }

    Ok(Project {
        levels,
        walls,
        openings,
        slabs,
        room_names,
        site,
        next_id,
        extra: data,
        building_extra,
    })
}

/// Brings the building of an older schema up to date, one version at a time.
fn migrate(building: &mut Map<String, Value>, from: i64) -> Result<()> {
    let mut version = from;
    while (1..SCHEMA_VERSION).contains(&version) {
        match version {
            // Version 2 added doors and windows.
            1 => add(building, "openings", json!([])),
            // Version 3 added slabs.
            2 => add(building, "slabs", json!([])),
            // Version 4 gave slabs any outline, in place of two opposite corners.
            3 => {
                let slabs = objects(building, "slabs")?
                    .into_iter()
                    .map(|slab| outlined(slab).map(Value::Object))
                    .collect::<Result<Vec<_>>>()?;
                building.insert("slabs".into(), Value::Array(slabs));
            }
            // Version 5 added room names.
            4 => add(building, "room_names", json!([])),
            // Version 6 added the location.
            _ => add(building, "site", Value::Null),
        }
        version += 1;
    }
    Ok(())
}

fn add(building: &mut Map<String, Value>, key: &str, value: Value) {
    building.entry(key).or_insert(value);
}

/// A slab of two opposite corners, as version 3 wrote it, with an outline instead.
fn outlined(slab: &Extra) -> Result<Extra> {
    let [x0, y0] = point(slab.get("start"))?;
    let [x1, y1] = point(slab.get("end"))?;
    let mut kept = unknown(slab, &["start", "end"]);
    kept.insert(
        "outline".into(),
        json!([[x0, y0], [x1, y0], [x1, y1], [x0, y1]]),
    );
    Ok(kept)
}

fn unknown(item: &Extra, known: &[&str]) -> Extra {
    item.iter()
        .filter(|(key, _)| !known.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

fn list<'a>(item: &'a Extra, key: &str) -> Result<&'a Vec<Value>> {
    item.get(key).and_then(Value::as_array).ok_or(Damaged)
}

fn objects<'a>(item: &'a Extra, key: &str) -> Result<Vec<&'a Extra>> {
    list(item, key)?
        .iter()
        .map(|value| value.as_object().ok_or(Damaged))
        .collect()
}

fn number(item: &Extra, key: &str) -> Result<f64> {
    item.get(key).and_then(Value::as_f64).ok_or(Damaged)
}

/// A whole number; 3 and 3.0 are both accepted.
fn integer(item: &Extra, key: &str) -> Result<i64> {
    let value = item.get(key).ok_or(Damaged)?;
    if let Some(whole) = value.as_i64() {
        return Ok(whole);
    }
    match value.as_f64() {
        // Above 2^53 a float no longer holds every whole number.
        Some(x) if x.fract() == 0.0 && x.abs() < 9e15 => Ok(x as i64),
        _ => Err(Damaged),
    }
}

fn text(item: &Extra, key: &str) -> Result<String> {
    let value = item.get(key).and_then(Value::as_str).ok_or(Damaged)?;
    Ok(value.to_owned())
}

fn point(value: Option<&Value>) -> Result<Point> {
    match value.and_then(Value::as_array).map(Vec::as_slice) {
        Some([x, y]) => Ok([x.as_f64().ok_or(Damaged)?, y.as_f64().ok_or(Damaged)?]),
        _ => Err(Damaged),
    }
}
