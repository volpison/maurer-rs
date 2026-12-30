// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! Where the controls are and what is under the mouse. No drawing and no window here.
//! All sizes are in logical pixels: the screen scale is applied when drawing.

pub const TOOLBAR: f32 = 28.0;
pub const LINE: f32 = 20.0;
pub const ITEM: f32 = 22.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Open,
    Levels,
    /// A line of the open level list.
    Choice(usize),
    /// The level list, but no line of it.
    List,
    View,
}

#[derive(Debug, PartialEq)]
pub struct Layout {
    pub open: Rect,
    /// Where the words "Show up to:" start.
    pub label: f32,
    pub levels: Option<Rect>,
    /// The open level list and the first choice shown in it.
    pub list: Option<(Rect, usize)>,
    pub view: Rect,
    pub status: Rect,
}

/// What the layout depends on.
pub struct Contents {
    pub width: f32,
    pub height: f32,
    /// Widths of the texts "Open…", "Show up to:" and the longest level choice.
    pub open_text: f32,
    pub label_text: f32,
    pub choice_text: f32,
    /// How many level choices there are; none while no project is open.
    pub choices: usize,
    pub list_open: bool,
    /// How far the list is scrolled, in lines.
    pub scroll: usize,
    /// Lines in the status bar.
    pub status_lines: usize,
}

pub fn layout(c: &Contents) -> Layout {
    let row = |x, w| Rect {
        x,
        y: 3.0,
        w,
        h: ITEM,
    };
    let open = row(8.0, c.open_text + 16.0);
    let label = open.x + open.w + 8.0;
    let levels = (c.choices > 0).then(|| {
        row(
            label + c.label_text + 8.0,
            (c.choice_text + 32.0).max(100.0),
        )
    });
    let status_height = LINE * c.status_lines as f32 + 4.0;
    let status = Rect {
        x: 0.0,
        y: (c.height - status_height).max(TOOLBAR),
        w: c.width,
        h: status_height,
    };
    let view = Rect {
        x: 0.0,
        y: TOOLBAR,
        w: c.width,
        h: status.y - TOOLBAR,
    };
    let list_fits = c.list_open && view.h >= ITEM;
    let list = levels.filter(|_| list_fits).map(|button| {
        let fitting = ((view.h / ITEM) as usize).min(c.choices);
        let list = Rect {
            x: button.x,
            y: TOOLBAR,
            w: button.w,
            h: ITEM * fitting as f32,
        };
        (list, c.scroll.min(c.choices - fitting))
    });
    Layout {
        open,
        label,
        levels,
        list,
        view,
        status,
    }
}

impl Layout {
    pub fn target(&self, x: f32, y: f32) -> Option<Target> {
        if let Some((list, first)) = self.list
            && list.contains(x, y)
        {
            let line = ((y - list.y) / ITEM) as usize;
            let inside = (line as f32) < list.h / ITEM;
            return Some(if inside {
                Target::Choice(first + line)
            } else {
                Target::List
            });
        }
        if self.open.contains(x, y) {
            Some(Target::Open)
        } else if self.levels.is_some_and(|levels| levels.contains(x, y)) {
            Some(Target::Levels)
        } else if self.view.contains(x, y) {
            Some(Target::View)
        } else {
            None
        }
    }
}

/// Break a text into lines no wider than `width`, keeping its line breaks.
/// A single word wider than that keeps a line of its own.
pub fn wrap(text: &str, width: f32, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let longer = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && measure(&longer) > width {
                lines.push(std::mem::replace(&mut line, word.to_owned()));
            } else {
                line = longer;
            }
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contents() -> Contents {
        Contents {
            width: 1000.0,
            height: 700.0,
            open_text: 40.0,
            label_text: 70.0,
            choice_text: 80.0,
            choices: 3,
            list_open: false,
            scroll: 0,
            status_lines: 1,
        }
    }

    #[test]
    fn controls_and_view_are_found_under_the_mouse() {
        let layout = layout(&contents());
        assert_eq!(layout.target(20.0, 14.0), Some(Target::Open));
        let levels = layout.levels.unwrap();
        assert_eq!(layout.target(levels.x + 1.0, 14.0), Some(Target::Levels));
        assert_eq!(layout.target(500.0, 300.0), Some(Target::View));
        assert_eq!(layout.target(500.0, 690.0), None);
    }

    #[test]
    fn the_open_list_covers_the_view() {
        let mut contents = contents();
        contents.list_open = true;
        let layout = layout(&contents);
        let (list, _) = layout.list.unwrap();
        let second = layout.target(list.x + 5.0, list.y + ITEM * 1.5);
        assert_eq!(second, Some(Target::Choice(1)));
    }

    #[test]
    fn a_long_list_scrolls_and_stays_on_screen() {
        let mut contents = contents();
        contents.list_open = true;
        contents.choices = 100;
        contents.scroll = 500;
        let layout = layout(&contents);
        let (list, first) = layout.list.unwrap();
        assert!(list.y + list.h <= layout.status.y);
        assert_eq!(first + (list.h / ITEM) as usize, 100);
    }

    #[test]
    fn a_window_too_short_for_a_line_shows_no_list() {
        let mut contents = contents();
        contents.list_open = true;
        contents.height = 40.0;
        assert_eq!(layout(&contents).list, None);
    }

    #[test]
    fn there_is_no_level_list_without_a_project() {
        let mut contents = contents();
        contents.choices = 0;
        contents.list_open = true;
        let layout = layout(&contents);
        assert_eq!((layout.levels, layout.list), (None, None));
    }

    #[test]
    fn long_text_is_broken_between_words() {
        let lines = wrap("one two three\n\nfour", 7.0, |s| s.len() as f32);
        assert_eq!(lines, ["one two", "three", "", "four"]);
    }
}
