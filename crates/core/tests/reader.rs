// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT

use std::path::PathBuf;

use maurer_core::{LoadError, from_slice, from_value, load};
use serde_json::{Value, json};

fn file(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path)
}

/// A small valid project of the current schema: one wall with a door, and a slab.
fn small() -> Value {
    json!({
        "file_type": "maurer-project", "schema_version": 6, "min_reader_version": 4,
        "building": {
            "next_id": 5,
            "levels": [{"id": 1, "name": "Ground floor", "elevation": 0.0}],
            "walls": [{"id": 2, "level_id": 1, "start": [0, 0], "end": [4, 0],
                       "thickness": 0.15, "height": 2.8}],
            "openings": [{"id": 3, "wall_id": 2, "kind": "door", "offset": 1.0,
                          "width": 0.9, "height": 2.1, "sill": 0.0}],
            "slabs": [{"id": 4, "level_id": 1, "outline": [[0, 0], [4, 0], [4, 3], [0, 3]],
                       "thickness": 0.15}],
            "room_names": [],
            "site": null
        }
    })
}

fn changed(pointer: &str, value: Value) -> Result<maurer_core::model::Project, LoadError> {
    let mut data = small();
    *data.pointer_mut(pointer).expect("the pointer exists") = value;
    from_value(data)
}

#[test]
fn opens_the_sample_house() {
    let house = load(file("../../samples/house.maurer")).unwrap();
    assert_eq!(house.levels.len(), 2);
    assert_eq!(house.walls.len(), 11);
    assert_eq!(house.openings.len(), 5);
    assert_eq!(house.slabs.len(), 2);
    assert_eq!(house.room_names.len(), 2);
    assert!(house.site.is_some());
    assert_eq!(house.next_id, 23);
}

#[test]
fn opens_files_of_older_schemas() {
    let first = load(file("tests/data/v1-room.maurer")).unwrap();
    assert_eq!((first.walls.len(), first.openings.len()), (6, 0));
    let second = load(file("tests/data/v2-room.maurer")).unwrap();
    assert_eq!((second.walls.len(), second.openings.len()), (4, 1));
    assert!(second.slabs.is_empty() && second.site.is_none());
}

#[test]
fn gives_a_version_3_slab_an_outline() {
    let mut data = small();
    data["schema_version"] = json!(3);
    data["building"]["slabs"][0] =
        json!({"id": 4, "level_id": 1, "start": [0, 0], "end": [4, 3], "thickness": 0.15});
    let slab = from_value(data).unwrap().slabs.remove(0);
    assert_eq!(
        slab.outline,
        [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]]
    );
    assert!(slab.extra.is_empty());
}

#[test]
fn keeps_unknown_fields() {
    let mut data = small();
    data["colour"] = json!("red");
    data["building"]["author"] = json!("someone");
    data["building"]["walls"][0]["material"] = json!("brick");
    let project = from_value(data).unwrap();
    assert_eq!(project.extra["colour"], "red");
    assert_eq!(project.building_extra["author"], "someone");
    assert_eq!(project.walls[0].extra["material"], "brick");
}

#[test]
fn opens_a_newer_schema_that_allows_it_and_remembers_its_versions() {
    let project = changed("/schema_version", json!(9)).unwrap();
    assert_eq!(project.extra["schema_version"], 9);
    assert_eq!(project.extra["min_reader_version"], 4);
}

#[test]
fn says_why_a_file_cannot_be_opened() {
    assert_eq!(from_slice(b"[1]"), Err(LoadError::NotMaurer));
    assert_eq!(
        from_slice(b"{\"file_type\": \"other\"}"),
        Err(LoadError::NotMaurer)
    );
    assert_eq!(from_slice(b"{\"file_type\": "), Err(LoadError::Damaged));
    assert_eq!(
        changed("/min_reader_version", json!(7)),
        Err(LoadError::Newer)
    );
    assert_eq!(
        load(file("no-such-file.maurer")),
        Err(LoadError::Unreadable)
    );
}

#[test]
fn refuses_impossible_buildings() {
    for (pointer, value) in [
        ("/building/levels", json!([])),
        ("/building/walls/0/id", json!(1)),
        ("/building/walls/0/level_id", json!(9)),
        ("/building/walls/0/end", json!([0, 0])),
        ("/building/walls/0/thickness", json!(0)),
        ("/building/walls/0/height", json!("2.8")),
        ("/building/walls/0/start", json!([0, 0, 0])),
        ("/building/openings/0/wall_id", json!(9)),
        ("/building/openings/0/kind", json!("hatch")),
        ("/building/openings/0/width", json!(5)),
        ("/building/openings/0/height", json!(3)),
        (
            "/building/slabs/0/outline",
            json!([[0, 0], [4, 0], [0, 3], [4, 3]]),
        ),
        ("/building/slabs/0/outline", json!([[0, 0], [4, 0]])),
        ("/building/next_id", json!(2.5)),
        (
            "/building/site",
            json!({"latitude": 91, "longitude": 0, "utc_offset": 0, "north": 0}),
        ),
    ] {
        assert_eq!(
            changed(pointer, value.clone()),
            Err(LoadError::Damaged),
            "{pointer} = {value}"
        );
    }
}

#[test]
fn refuses_overlapping_openings() {
    let mut data = small();
    let mut second = data["building"]["openings"][0].clone();
    second["id"] = json!(9);
    second["offset"] = json!(1.5);
    data["building"]["openings"]
        .as_array_mut()
        .unwrap()
        .push(second);
    assert_eq!(from_value(data), Err(LoadError::Damaged));
}

#[test]
fn drops_names_of_a_level_that_no_longer_exists() {
    let project = changed(
        "/building/room_names",
        json!([{"id": 7, "level_id": 9, "at": [1, 1], "name": "Gone"}]),
    )
    .unwrap();
    assert!(project.room_names.is_empty());
    assert_eq!(project.next_id, 5);
}

#[test]
fn refuses_a_schema_below_the_first() {
    for schema in [0, -1] {
        assert_eq!(
            changed("/schema_version", json!(schema)),
            Err(LoadError::Damaged)
        );
    }
}

#[test]
fn refuses_numbers_too_large_to_measure() {
    // A flat "triangle": all three corners on one line.
    let flat = json!([[1e200, 1e200], [3e200, 3e200], [5e200, 5e200]]);
    assert_eq!(
        changed("/building/slabs/0/outline", flat),
        Err(LoadError::Damaged)
    );

    // A wall longer than a number can hold, with and without an opening.
    let mut data = small();
    data["building"]["walls"][0]["start"] = json!([-1e308, 0]);
    data["building"]["walls"][0]["end"] = json!([1e308, 0]);
    let mut bare = data.clone();
    bare["building"]["openings"] = json!([]);
    assert_eq!(from_value(bare), Err(LoadError::Damaged));
    data["building"]["openings"][0]["offset"] = json!(1.7e308);
    data["building"]["openings"][0]["width"] = json!(1.7e308);
    assert_eq!(from_value(data), Err(LoadError::Damaged));
}
