// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! Draws the interface into a picture, which [crate::overlay] puts over the window.

use std::collections::HashMap;

use fontdue::{Font, FontSettings, Metrics};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, PremultipliedColorU8, Transform};

use crate::plan_paint::{self, Drawing};
use crate::ui::{ITEM, LINE, Layout, MODES, Mode, Rect, TOOLBAR, Target};

const TEXT: f32 = 14.0;
const MESSAGE: f32 = 16.0;

/// What is written on the controls.
pub struct Words<'a> {
    pub open: &'a str,
    /// The names of the views, in the order of [MODES].
    pub modes: [&'a str; 3],
    pub mode: Mode,
    pub label: &'a str,
    pub hide: &'a str,
    pub hidden: bool,
    /// The level choices; empty while no project is open.
    pub choices: &'a [String],
    pub chosen: usize,
    /// Why the last file could not be opened.
    pub problem: &'a [String],
    pub status: &'a str,
    /// Text in the middle of a space.
    pub message: Option<(&'a str, Rect)>,
    /// The plan, when it is on screen.
    pub plan: Option<Drawing<'a>>,
}

struct Theme {
    panel: [u8; 3],
    control: [u8; 3],
    hover: [u8; 3],
    selected: [u8; 3],
    text: [u8; 3],
    selected_text: [u8; 3],
    error: [u8; 3],
}

const DARK: Theme = Theme {
    panel: [27, 27, 27],
    control: [60, 60, 60],
    hover: [90, 90, 90],
    selected: [0, 92, 128],
    text: [190, 190, 190],
    selected_text: [220, 240, 255],
    error: [255, 90, 90],
};
const LIGHT: Theme = Theme {
    panel: [248, 248, 248],
    control: [230, 230, 230],
    hover: [208, 208, 208],
    selected: [144, 209, 255],
    text: [70, 70, 70],
    selected_text: [0, 60, 90],
    error: [190, 0, 0],
};

pub struct Painter {
    font: Font,
    /// Letters already drawn, by character and size in pixels.
    letters: HashMap<(char, u32), (Metrics, Vec<u8>)>,
}

impl Painter {
    pub fn new() -> Result<Self, String> {
        let font = Font::from_bytes(epaint_default_fonts::UBUNTU_LIGHT, FontSettings::default())?;
        Ok(Self {
            font,
            letters: HashMap::new(),
        })
    }

    /// Width in logical pixels of a text of the usual size.
    pub fn width(&self, text: &str) -> f32 {
        self.width_at(text, TEXT)
    }

    /// The text, ending in "…" if all of it would not fit.
    fn shortened(&self, text: &str, width: f32) -> String {
        if self.width(text) <= width {
            return text.to_owned();
        }
        let mut short = text.to_owned();
        while short.pop().is_some() && self.width(&short) + self.width("…") > width {}
        short + "…"
    }

    pub fn message_width(&self, text: &str) -> f32 {
        self.width_at(text, MESSAGE)
    }

    fn width_at(&self, text: &str, size: f32) -> f32 {
        text.chars()
            .map(|c| self.font.metrics(c, size).advance_width)
            .sum()
    }

    /// `picture` is in physical pixels, `scale` of them to a logical one.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        picture: &mut Pixmap,
        scale: f32,
        layout: &Layout,
        words: &Words<'_>,
        hover: Option<Target>,
        dark: bool,
    ) {
        let theme = if dark { &DARK } else { &LIGHT };
        picture.fill(Color::TRANSPARENT);
        if let (Some(pane), Some(drawing)) = (layout.plan, &words.plan)
            && let Some(plan) = plan_paint::draw(self, scale, drawing)
        {
            let (x, y) = ((pane.x * scale).round(), (pane.y * scale).round());
            copy(picture, &plan, (x as usize, y as usize));
            if let Some(view) = layout.view {
                let line = Rect {
                    x: view.x - 1.0,
                    w: 1.0,
                    ..view
                };
                fill(picture, scale, line, theme.control);
            }
        }
        let width = layout.status.w;
        let toolbar = Rect {
            x: 0.0,
            y: 0.0,
            w: width,
            h: TOOLBAR,
        };
        fill(picture, scale, toolbar, theme.panel);
        fill(picture, scale, layout.status, theme.panel);

        let control = |target| {
            if hover == Some(target) {
                theme.hover
            } else {
                theme.control
            }
        };
        fill(picture, scale, layout.open, control(Target::Open));
        let middle = |rect: Rect| rect.y + rect.h / 2.0;
        self.text(
            picture,
            scale,
            (layout.open.x + 8.0, middle(layout.open)),
            words.open,
            theme.text,
        );
        for ((button, name), mode) in layout.modes.into_iter().zip(words.modes).zip(MODES) {
            let mut colours = (control(Target::Show(mode)), theme.text);
            if words.mode == mode {
                colours = (theme.selected, theme.selected_text);
            }
            fill(picture, scale, button, colours.0);
            let at = (button.x + 8.0, middle(button));
            self.text(picture, scale, at, name, colours.1);
        }
        if let Some(button) = layout.hide_upper {
            let mut colours = (control(Target::HideUpper), theme.text);
            if words.hidden {
                colours = (theme.selected, theme.selected_text);
            }
            fill(picture, scale, button, colours.0);
            let at = (button.x + 8.0, middle(button));
            self.text(picture, scale, at, words.hide, colours.1);
        }
        if let Some(levels) = layout.levels {
            self.text(
                picture,
                scale,
                (layout.label, middle(levels)),
                words.label,
                theme.text,
            );
            fill(picture, scale, levels, control(Target::Levels));
            if let Some(chosen) = words.choices.get(words.chosen) {
                let at = (levels.x + 8.0, middle(levels));
                // 24 pixels are for the margin and the arrow.
                let chosen = self.shortened(chosen, levels.w - 30.0);
                self.text(picture, scale, at, &chosen, theme.text);
            }
            arrow(picture, scale, levels, theme.text);
        }

        let mut y = layout.status.y + 2.0 + LINE / 2.0;
        for line in words.problem {
            self.text(picture, scale, (8.0, y), line, theme.error);
            y += LINE;
        }
        self.text(picture, scale, (8.0, y), words.status, theme.text);

        if let Some((message, view)) = words.message {
            let lines = crate::ui::wrap(message, view.w * 0.8, |s| self.message_width(s));
            // Centred; in a view too low for all of it, the beginning is what shows.
            let centred = view.y + view.h / 2.0 - LINE * (lines.len() as f32 - 1.0) / 2.0;
            let mut y = centred.max(view.y + LINE / 2.0);
            for line in lines {
                if y + LINE / 2.0 > view.y + view.h {
                    break;
                }
                let x = view.x + (view.w - self.message_width(&line)) / 2.0;
                let grey = [211, 211, 211];
                self.text_at(picture, scale, (x, y), &line, grey, MESSAGE);
                y += LINE;
            }
        }

        if let Some((list, first)) = layout.list {
            fill(picture, scale, list, theme.panel);
            let lines = (list.h / ITEM).round() as usize;
            let choices = words.choices.iter().enumerate().skip(first).take(lines);
            for (line, (i, choice)) in choices.enumerate() {
                let row = Rect {
                    x: list.x,
                    y: list.y + ITEM * line as f32,
                    w: list.w,
                    h: ITEM,
                };
                let mut colour = theme.text;
                if i == words.chosen {
                    fill(picture, scale, row, theme.selected);
                    colour = theme.selected_text;
                } else if hover == Some(Target::Choice(i)) {
                    fill(picture, scale, row, theme.hover);
                }
                let at = (row.x + 8.0, middle(row));
                let choice = self.shortened(choice, row.w - 16.0);
                self.text(picture, scale, at, &choice, colour);
            }
        }
    }

    pub(crate) fn text(
        &mut self,
        picture: &mut Pixmap,
        scale: f32,
        at: (f32, f32),
        text: &str,
        colour: [u8; 3],
    ) {
        self.text_at(picture, scale, at, text, colour, TEXT);
    }

    /// `at` is the left end of the text and the middle of its line, in logical pixels.
    fn text_at(
        &mut self,
        picture: &mut Pixmap,
        scale: f32,
        at: (f32, f32),
        text: &str,
        colour: [u8; 3],
        size: f32,
    ) {
        let pixels = size * scale;
        let mut x = at.0 * scale;
        let baseline = (at.1 * scale + pixels * 0.35).round() as i32;
        for c in text.chars() {
            let (metrics, coverage) = self
                .letters
                .entry((c, pixels.to_bits()))
                .or_insert_with(|| self.font.rasterize(c, pixels));
            let left = x.round() as i32 + metrics.xmin;
            let top = baseline - metrics.height as i32 - metrics.ymin;
            blend(picture, (left, top), metrics.width, coverage, colour);
            x += metrics.advance_width;
        }
    }
}

/// Lay one letter over the picture: `coverage` says how much of each pixel it covers.
fn blend(picture: &mut Pixmap, at: (i32, i32), width: usize, coverage: &[u8], colour: [u8; 3]) {
    if width == 0 {
        return;
    }
    let (w, h) = (picture.width() as i32, picture.height() as i32);
    let pixels = picture.pixels_mut();
    for (row, line) in coverage.chunks(width).enumerate() {
        for (column, &alpha) in line.iter().enumerate() {
            let (x, y) = (at.0 + column as i32, at.1 + row as i32);
            if alpha == 0 || x < 0 || y < 0 || x >= w || y >= h {
                continue;
            }
            let Some(pixel) = pixels.get_mut((y * w + x) as usize) else {
                continue;
            };
            // Colours in the picture are already multiplied by their opacity.
            let mix = |new: u8, old: u8| {
                let sum =
                    u32::from(new) * u32::from(alpha) + u32::from(old) * u32::from(255 - alpha);
                ((sum + 127) / 255) as u8
            };
            let opacity = mix(255, pixel.alpha());
            let mixed = PremultipliedColorU8::from_rgba(
                mix(colour[0], pixel.red()).min(opacity),
                mix(colour[1], pixel.green()).min(opacity),
                mix(colour[2], pixel.blue()).min(opacity),
                opacity,
            );
            if let Some(mixed) = mixed {
                *pixel = mixed;
            }
        }
    }
}

/// Put an opaque picture onto another, row by row: much quicker than blending it.
fn copy(onto: &mut Pixmap, from: &Pixmap, (x, y): (usize, usize)) {
    let (width, from_width) = (onto.width() as usize, from.width() as usize);
    let length = from_width.min(width.saturating_sub(x)) * 4;
    let rows = from.data().chunks_exact(from_width * 4);
    let target = onto.data_mut().chunks_exact_mut(width * 4).skip(y);
    for (from, onto) in rows.zip(target) {
        onto[x * 4..x * 4 + length].copy_from_slice(&from[..length]);
    }
}

fn fill(picture: &mut Pixmap, scale: f32, rect: Rect, colour: [u8; 3]) {
    let scaled = tiny_skia::Rect::from_xywh(
        (rect.x * scale).round(),
        (rect.y * scale).round(),
        (rect.w * scale).round(),
        (rect.h * scale).round(),
    );
    if let Some(rect) = scaled {
        picture.fill_rect(rect, &paint(colour), Transform::identity(), None);
    }
}

/// The small triangle that says a list opens here.
fn arrow(picture: &mut Pixmap, scale: f32, button: Rect, colour: [u8; 3]) {
    let x = (button.x + button.w - 14.0) * scale;
    let y = (button.y + button.h / 2.0) * scale;
    let mut path = PathBuilder::new();
    path.move_to(x - 4.0 * scale, y - 2.0 * scale);
    path.line_to(x + 4.0 * scale, y - 2.0 * scale);
    path.line_to(x, y + 3.0 * scale);
    path.close();
    if let Some(path) = path.finish() {
        let identity = Transform::identity();
        picture.fill_path(&path, &paint(colour), FillRule::Winding, identity, None);
    }
}

fn paint(colour: [u8; 3]) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(colour[0], colour[1], colour[2], 255);
    paint
}
