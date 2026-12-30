# SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
# SPDX-License-Identifier: MIT
"""Write the mesh figures of the Python program, which the Rust geometry must match.

Run from the root of this repository, with the Python repository on the path:

    PYTHONPATH=../maurer python scripts/python_figures.py             (Linux, Git Bash)
    $env:PYTHONPATH = "../maurer"; python scripts/python_figures.py    (PowerShell)
"""

from pathlib import Path

import numpy as np

from maurer.geom.solids import project_mesh
from maurer.storage.project_file import load

FILES = ["samples/house.maurer", "samples/joints.maurer",
         "crates/core/tests/data/v1-room.maurer", "crates/core/tests/data/v2-room.maurer"]


def figures(path):
    mesh = project_mesh(load(path), dtype=float)
    a, b, c = mesh[0::3, :3], mesh[1::3, :3], mesh[2::3, :3]
    area = np.linalg.norm(np.cross(b - a, c - a), axis=1).sum() / 2
    volume = np.sum(a * np.cross(b, c)) / 6
    values = [area, volume, *mesh[:, :3].min(axis=0), *mesh[:, :3].max(axis=0)]
    return f"{path} {len(a)} " + " ".join(f"{value:.6f}" for value in values)


header = "# file triangles area volume min_x min_y min_z max_x max_y max_z\n"
text = header + "".join(figures(path) + "\n" for path in FILES)
Path("crates/geom/tests/python_figures.txt").write_text(text, encoding="utf-8", newline="\n")
