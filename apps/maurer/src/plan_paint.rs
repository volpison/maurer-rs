// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! Draws the plan of a level into a picture of its own, in the colours of the Python program.

use maurer_core::model::{Point, Site};
use maurer_geom::{Detail, NamedRoom, Plan, PlanView, north_arrow};
use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, Stroke, StrokeDash, Transform};

use crate::paint::Painter;
use crate::ui::LINE;

const GRID: [u8; 3] = [227, 230, 234];
const FLOOR: [u8; 3] = [238, 244, 234];
const FLOOR_TEXT: [u8; 3] = [63, 107, 53];
const SLAB: [u8; 3] = [138, 150, 163];
const BELOW: [u8; 3] = [185, 194, 204];
const WALL: [u8; 3] = [74, 85, 96];
const WALL_EDGE: [u8; 3] = [53, 61, 69];
const WHITE: [u8; 3] = [255, 255, 255];

/// What to draw, and where the plan is in the pane.
pub struct Drawing<'a> {
    pub plan: &'a Plan,
    /// In logical pixels from the top left corner of the pane.
    pub view: PlanView,
    pub site: Option<&'a Site>,
    /// The size of the pane in logical pixels.
    pub width: f32,
    pub height: f32,
}

/// Pen and brush on one picture: points are in logical pixels of the pane.
struct Canvas<'a> {
    picture: &'a mut Pixmap,
    /// Physical pixels to a logical one.
    scale: f32,
}

impl Canvas<'_> {
    fn path(&self, points: &[Point], closed: bool) -> Option<Path> {
        let mut path = PathBuilder::new();
        for (i, &[x, y]) in points.iter().enumerate() {
            let (x, y) = (x as f32, y as f32);
            if i == 0 {
                path.move_to(x, y);
            } else {
                path.line_to(x, y);
            }
        }
        if closed {
            path.close();
        }
        path.finish()
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, colour: [u8; 3]) {
        if let Some(rect) = tiny_skia::Rect::from_xywh(x, y, w, h) {
            let transform = Transform::from_scale(self.scale, self.scale);
            self.picture
                .fill_rect(rect, &paint(colour, 255), transform, None);
        }
    }

    fn fill(&mut self, path: &Path, colour: [u8; 3], alpha: u8) {
        self.fill_rule(path, colour, alpha, FillRule::Winding);
    }

    fn fill_rule(&mut self, path: &Path, colour: [u8; 3], alpha: u8, rule: FillRule) {
        let transform = Transform::from_scale(self.scale, self.scale);
        self.picture
            .fill_path(path, &paint(colour, alpha), rule, transform, None);
    }

    fn stroke(&mut self, path: &Path, colour: [u8; 3], width: f32, dashed: bool) {
        let stroke = Stroke {
            width,
            dash: StrokeDash::new(vec![4.0, 2.0], 0.0).filter(|_| dashed),
            ..Stroke::default()
        };
        let transform = Transform::from_scale(self.scale, self.scale);
        let paint = paint(colour, 255);
        self.picture
            .stroke_path(path, &paint, &stroke, transform, None);
    }
}

fn paint(colour: [u8; 3], alpha: u8) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(colour[0], colour[1], colour[2], alpha);
    paint
}

/// Write as much as fits in the room: its name and area, else the name, else the
/// area. When nothing fits, zooming in shows it.
fn label(
    painter: &mut Painter,
    picture: &mut Pixmap,
    scale: f32,
    view: &PlanView,
    named: &NamedRoom,
) {
    let area = format!("{:.2} m²", named.room.area);
    let choices = match &named.name {
        Some(name) => vec![vec![name, &area], vec![name], vec![&area]],
        None => vec![vec![&area]],
    };
    let [x, y] = view.to_screen(named.room.label.into());
    for lines in choices {
        let width = lines
            .iter()
            .map(|line| painter.width(line))
            .fold(0.0, f32::max);
        let height = LINE * lines.len() as f32;
        let metres = |pixels: f32| f64::from(pixels) / view.scale;
        if named.room.fits(metres(width), metres(height)) {
            let top = y as f32 - (height - LINE) / 2.0;
            for (i, line) in lines.iter().enumerate() {
                let at = (x as f32 - painter.width(line) / 2.0, top + LINE * i as f32);
                painter.text(picture, scale, at, line, FLOOR_TEXT);
            }
            return;
        }
    }
}

/// `scale` is the number of physical pixels to a logical one.
pub fn draw(painter: &mut Painter, scale: f32, drawing: &Drawing<'_>) -> Option<Pixmap> {
    let Drawing {
        plan,
        view,
        site,
        width,
        height,
    } = *drawing;
    let side = |length: f32| (length * scale).round() as u32;
    let mut picture = Pixmap::new(side(width), side(height))?;
    picture.fill(Color::WHITE);
    let mut canvas = Canvas {
        picture: &mut picture,
        scale,
    };
    let screen =
        |points: &[Point]| -> Vec<Point> { points.iter().map(|&p| view.to_screen(p)).collect() };

    // Grid lines are thin rectangles, which are much quicker than strokes.
    let grid = view.grid(f64::from(width), f64::from(height));
    for &x in &grid.xs {
        canvas.rect(x as f32 - 0.5, 0.0, 1.0, height, GRID);
    }
    for &y in &grid.ys {
        canvas.rect(0.0, y as f32 - 0.5, width, 1.0, GRID);
    }
    for named in &plan.rooms {
        let mut floor = PathBuilder::new();
        let room = &named.room;
        for ring in std::iter::once(&room.outline).chain(&room.holes) {
            let ring: Vec<Point> = ring.iter().map(|&p| p.into()).collect();
            if let Some(path) = canvas.path(&screen(&ring), true) {
                floor.push_path(&path);
            }
        }
        if let Some(path) = floor.finish() {
            // Every other ring is a hole, as Qt fills paths.
            canvas.fill_rule(&path, FLOOR, 255, FillRule::EvenOdd);
        }
    }
    for slab in &plan.slabs {
        if let Some(path) = canvas.path(&screen(slab), true) {
            canvas.fill(&path, SLAB, 40);
            canvas.stroke(&path, SLAB, 1.5, false);
        }
    }
    for wall in &plan.below {
        if let Some(path) = canvas.path(&screen(wall), true) {
            canvas.stroke(&path, BELOW, 1.0, true);
        }
    }
    for wall in &plan.walls {
        if let Some(path) = canvas.path(&screen(wall), true) {
            canvas.fill(&path, WALL, 255);
            canvas.stroke(&path, WALL_EDGE, 1.0, false);
        }
    }
    for symbol in &plan.openings {
        if let Some(path) = canvas.path(&screen(&symbol.frame), true) {
            canvas.fill(&path, WHITE, 255);
            canvas.stroke(&path, WALL, 1.5, false);
        }
        match &symbol.detail {
            Detail::Window { glass } => {
                if let Some(path) = canvas.path(&screen(glass), false) {
                    canvas.stroke(&path, WALL, 1.5, false);
                }
            }
            Detail::Door { leaf, swing } => {
                if let Some(path) = canvas.path(&screen(leaf), false) {
                    canvas.stroke(&path, WALL, 1.5, false);
                }
                let [from, c1, c2, to] = swing.map(|p| {
                    let [x, y] = view.to_screen(p);
                    (x as f32, y as f32)
                });
                let mut curve = PathBuilder::new();
                curve.move_to(from.0, from.1);
                curve.cubic_to(c1.0, c1.1, c2.0, c2.1, to.0, to.1);
                if let Some(path) = curve.finish() {
                    canvas.stroke(&path, WALL, 1.5, false);
                }
            }
        }
    }
    for named in &plan.rooms {
        label(painter, canvas.picture, scale, &view, named);
    }
    if let Some(site) = site {
        let north = north_arrow(f64::from(width), site.north);
        if let Some(path) = canvas.path(&north.arrow, true) {
            canvas.fill(&path, WALL, 255);
        }
        let [x, y] = north.letter;
        let left = x as f32 - painter.width("N") / 2.0;
        painter.text(&mut picture, scale, (left, y as f32), "N", WALL);
    }
    if plan.walls.is_empty() && plan.slabs.is_empty() {
        let text = "Nothing on this level yet.";
        let at = ((width - painter.width(text)) / 2.0, height / 2.0);
        painter.text(&mut picture, scale, at, text, WALL);
    }
    Some(picture)
}
