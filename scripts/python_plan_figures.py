# SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
# SPDX-License-Identifier: MIT
"""Write the plan figures of the Python program, which the Rust plan must match.

Run like python_figures.py, from the root of this repository. It needs PySide6 and
NumPy, as the Python program does; no window is opened.
"""

import os
import random
from pathlib import Path

os.environ["QT_QPA_PLATFORM"] = "offscreen"

from PySide6.QtCore import QPoint, QPointF, Qt
from PySide6.QtGui import QPainterPath, QTransform, QWheelEvent
from PySide6.QtWidgets import QApplication

from maurer.core import rooms, walls
from maurer.core.history import History
from maurer.core.model import Project, Site
from maurer.storage.project_file import load
from maurer.ui import symbols
from maurer.ui.plan_view import PlanView

FILES = ["samples/house.maurer", "samples/joints.maurer"]
# Pointer x, pointer y, wheel movement: in, out, and past both limits.
WHEELS = [(100, 100, 120), (640, 80, -240), (10, 590, 3000), (400, 300, -6000), (250, 250, 360)]
WIDTH, HEIGHT = 800, 600


class Recorder:
    """Stands in for QPainter and keeps the points it is given."""

    def __init__(self):
        self.points = []
        self.turn = QTransform()

    def save(self):
        pass

    restore = save

    def translate(self, x, y):
        self.turn.translate(x, y)

    def rotate(self, degrees):
        self.turn.rotate(degrees)

    def drawText(self, box, _flags, _text):
        centre = self.turn.map(box.center())
        self.points.append((centre.x(), centre.y()))

    def setPen(self, _pen):
        pass

    def setBrush(self, _brush):
        pass

    def drawPolygon(self, polygon):
        self.points += [(p.x(), p.y()) for p in map(self.turn.map, polygon)]

    def drawLine(self, a, b):
        self.points += [(a.x(), a.y()), (b.x(), b.y())]

    def drawPath(self, path: QPainterPath):
        self.points += [(path.elementAt(i).x, path.elementAt(i).y)
                        for i in range(path.elementCount())]


def line(name, values):
    return name + " " + " ".join(f"{value:.6f}" for value in values) + "\n"


def room_lines(name, found):
    """One line for each room, in an order that does not depend on how they were found."""
    rows = sorted([room.label[0], room.label[1], room.area, room.perimeter, len(room.holes)]
                  for room in found)
    return line(name, [value for row in rows for value in row])


def random_walls(seed):
    """Walls between points of a small grid, so that they often meet, cross and overlap."""
    chance = random.Random(seed)
    project = Project()
    for _ in range(chance.randint(6, 16)):
        x, y = chance.randint(0, 4), chance.randint(0, 4)
        ex, ey = chance.choice([(chance.randint(0, 4), y), (x, chance.randint(0, 4)),
                                (chance.randint(0, 4), chance.randint(0, 4))])
        if (x, y) != (ex, ey):
            walls.add_wall(project, (x * 1.5, y * 1.5), (ex * 1.5, ey * 1.5),
                           chance.choice([0.1, 0.2, 0.4]), 2.8)
    if seed % 2:  # small free-standing enclosures, which become holes in the rooms
        for _ in range(chance.randint(1, 4)):
            x, y = chance.randint(0, 3) * 1.5 + 0.4, chance.randint(0, 3) * 1.5 + 0.4
            size = chance.choice([0.3, 0.6, 0.9])
            corners = [(x, y), (x + size, y), (x + size, y + size), (x, y + size)]
            for a, b in zip(corners, corners[1:] + corners[:1], strict=True):
                walls.add_wall(project, a, b, 0.1, 2.8)
    if seed % 4 == 3:  # and an outer boundary, to hold them
        corners = [(-1, -1), (7, -1), (7, 7), (-1, 7)]
        for a, b in zip(corners, corners[1:] + corners[:1], strict=True):
            walls.add_wall(project, a, b, 0.2, 2.8)
    return list(project.walls.values())


app = QApplication([])
text = "# name, then numbers; see scripts/python_plan_figures.py\n"
for file in FILES:
    project = load(file)
    for opening in project.openings.values():
        painter = Recorder()
        symbols.paint(painter, lambda p: QPointF(float(p[0]), float(p[1])),
                      project.walls[opening.wall_id], opening, "#000000")
        text += line(f"symbol:{file}:{opening.id}", [v for p in painter.points for v in p])

for file in FILES:
    project = load(file)
    for level in project.levels:
        here = [w for w in project.walls.values() if w.level_id == level]
        text += room_lines(f"rooms:{file}:{level}", rooms.find(here))
for seed in range(120):
    here = random_walls(seed)
    text += line(f"walls:{seed}", [v for w in here for v in (*w.start, *w.end, w.thickness)])
    text += room_lines(f"random:{seed}", rooms.find(here))

view = PlanView(History(load(FILES[0])))
view.resize(WIDTH, HEIGHT)
for step, (x, y, wheel) in enumerate(WHEELS):
    event = QWheelEvent(QPointF(x, y), QPointF(x, y), QPoint(), QPoint(0, wheel),
                        Qt.NoButton, Qt.NoModifier, Qt.NoScrollPhase, False)
    view.wheelEvent(event)
    origin = view.origin
    text += line(f"zoom:{step}", [x, y, wheel, view.scale, origin.x(), origin.y()])
    painter = Recorder()
    view._paint_grid(painter)
    ends = list(zip(painter.points[::2], painter.points[1::2]))
    xs = [a[0] for a, b in ends if a[0] == b[0]]
    ys = [a[1] for a, b in ends if a[1] == b[1]]
    text += line(f"grid-x:{step}", xs)
    text += line(f"grid-y:{step}", ys)
for north in (0.0, 37.0, 250.0):
    view.history.project.site = Site(0.0, 0.0, 0.0, north)
    painter = Recorder()
    view._paint_north(painter)  # the letter first, then the arrow
    text += line(f"north:{north:g}", [v for p in painter.points for v in p])
Path("crates/geom/tests/python_plan_figures.txt").write_text(text, encoding="utf-8", newline="\n")
