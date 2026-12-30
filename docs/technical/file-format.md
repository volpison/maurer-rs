# File format

A `.maurer` file is UTF-8 JSON. Lengths are in metres.

```json
{
  "file_type": "maurer-project",
  "schema_version": 6,
  "min_reader_version": 4,
  "building": {
    "next_id": 6,
    "levels": [{ "id": 1, "name": "Ground floor", "elevation": 0.0 }],
    "walls": [{ "id": 2, "level_id": 1, "start": [0, 0], "end": [4, 0],
                "thickness": 0.15, "height": 2.8 }],
    "openings": [{ "id": 3, "wall_id": 2, "kind": "door", "offset": 1.0,
                   "width": 0.9, "height": 2.1, "sill": 0.0 }],
    "slabs": [{ "id": 4, "level_id": 1, "outline": [[0, 0], [4, 0], [4, 3], [0, 3]],
                "thickness": 0.15 }],
    "room_names": [{ "id": 5, "level_id": 1, "at": [2, 1], "name": "Kitchen" }],
    "site": { "latitude": -10.5, "longitude": -40.25, "utc_offset": -3, "north": 30 }
  }
}
```

## Rules

The format is defined by [the Python program](https://github.com/volpison/maurer/blob/main/docs/technical/file-format.md). This version only reads it.

- A file of another `file_type`, or with a `min_reader_version` above 6, is refused.
- Unknown fields are kept in memory, so that saving can write them back.
- Numbers must be written as numbers and names as text. The Python program also accepts some other types; see [the decision log](decisions.md).
- Lengths are in metres. `offset` is measured from the wall start to the middle of the opening, `sill` from the foot of the wall, and a slab's top is at the elevation of its level.
- A slab with `start` and `end` and no `outline` is read as a rectangle.
- A room name of a level that no longer exists is dropped.
- IDs are unique, and there is at least one level.
- A `schema_version` below 1, or numbers too large to measure with, make the file damaged.

## Versions

| Version | Change |
|---|---|
| 1 | First format: levels and straight walls |
| 2 | Added `openings` (doors and windows). Files with openings need version 2: 0.1 could shrink a wall under them |
| 3 | Added `slabs`. Files with slabs or several levels need version 3 |
| 4 | A slab's `start` and `end` became `outline`, so it can have any shape. Files with slabs need version 4 |
| 5 | Added `room_names` |
| 6 | Added `site` |
