//! `alacritty_terminal` behind the same interface.

use crate::snapshot::{CellShot, RowShot, Snapshot};
use alacritty_terminal::event::{Event as TheirEvent, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::{
    Color as TheirColor, CursorShape as TheirShape, CursorStyle as TheirStyle, Processor, Timeout,
};
use rattle_vt::{Attrs, CellWidth, Color, CursorShape, CursorStyle, Event, Modes, Pen};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// The parser holds back a synchronized update (mode 2026) until a timeout. With none pending it never does.
#[derive(Default)]
struct NoTimeout;

impl Timeout for NoTimeout {
    fn set_timeout(&mut self, _duration: Duration) {}

    fn clear_timeout(&mut self) {}

    fn pending_timeout(&self) -> bool {
        false
    }
}

struct Size {
    cols: usize,
    rows: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.rows
    }

    fn screen_lines(&self) -> usize {
        self.rows
    }

    fn columns(&self) -> usize {
        self.cols
    }
}

#[derive(Default)]
struct Heard {
    title: String,
    events: Vec<Event>,
}

#[derive(Clone, Default)]
struct Listener(Rc<RefCell<Heard>>);

impl EventListener for Listener {
    fn send_event(&self, event: TheirEvent) {
        let mut heard = self.0.borrow_mut();
        let title = match event {
            TheirEvent::Title(title) => title,
            TheirEvent::ResetTitle => String::new(),
            TheirEvent::Bell => return heard.events.push(Event::Bell),
            TheirEvent::PtyWrite(text) => return heard.events.push(Event::Reply(text)),
            _ => return,
        };
        // It also tells of a title that stays the same.
        if title != heard.title {
            heard.title.clone_from(&title);
            heard.events.push(Event::Title(title));
        }
    }
}

pub struct Reference {
    term: Term<Listener>,
    parser: Processor<NoTimeout>,
    heard: Listener,
}

/// Its number for links without an `id` ends like this.
const NO_ID: &str = "_alacritty";

/// The `id`, if the program gave one, and the target.
fn link(cell: &Cell) -> Option<(String, String)> {
    let link = cell.hyperlink()?;
    let id = if link.id().ends_with(NO_ID) {
        String::new()
    } else {
        link.id().to_owned()
    };
    Some((id, link.uri().to_owned()))
}

fn style(style: TheirStyle) -> Option<CursorStyle> {
    let shape = match style.shape {
        TheirShape::Block => CursorShape::Block,
        TheirShape::Underline => CursorShape::Underline,
        TheirShape::Beam => CursorShape::Bar,
        // The default, set below.
        _ => return None,
    };
    Some(CursorStyle {
        shape,
        blinking: style.blinking,
    })
}

fn color(color: TheirColor) -> Color {
    match color {
        TheirColor::Spec(rgb) => Color::Rgb(rgb.r, rgb.g, rgb.b),
        TheirColor::Indexed(index) => Color::Indexed(index),
        TheirColor::Named(named) => match named as usize {
            index @ 0..16 => Color::Indexed(index as u8),
            _ => Color::Default,
        },
    }
}

fn pen(cell: &Cell) -> Pen {
    let mut attrs = Attrs::empty();
    for (flag, attr) in [
        (Flags::BOLD, Attrs::BOLD),
        (Flags::DIM, Attrs::DIM),
        (Flags::ITALIC, Attrs::ITALIC),
        (Flags::UNDERLINE, Attrs::UNDERLINE),
        (Flags::INVERSE, Attrs::INVERSE),
        (Flags::STRIKEOUT, Attrs::STRIKETHROUGH),
        (Flags::HIDDEN, Attrs::HIDDEN),
        (Flags::DOUBLE_UNDERLINE, Attrs::DOUBLE_UNDERLINE),
        (Flags::UNDERCURL, Attrs::CURLY_UNDERLINE),
        (Flags::DOTTED_UNDERLINE, Attrs::DOTTED_UNDERLINE),
        (Flags::DASHED_UNDERLINE, Attrs::DASHED_UNDERLINE),
    ] {
        if cell.flags.contains(flag) {
            attrs.insert(attr);
        }
    }
    Pen {
        fg: color(cell.fg),
        bg: color(cell.bg),
        underline: cell.underline_color().map_or(Color::Default, color),
        attrs,
        ..Pen::default()
    }
}

fn cell(cell: &Cell) -> CellShot {
    CellShot {
        // It keeps a tab in the cell where the tab began. On screen that cell is blank.
        ch: if cell.c == '\t' { ' ' } else { cell.c },
        marks: cell.zerowidth().unwrap_or_default().iter().collect(),
        pen: pen(cell),
        link: link(cell),
        width: if cell.flags.contains(Flags::WIDE_CHAR) {
            CellWidth::Wide
        } else if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
            CellWidth::Continuation
        } else {
            CellWidth::Single
        },
    }
}

impl Reference {
    #[must_use]
    pub fn new(cols: usize, rows: usize, scrollback: usize) -> Reference {
        let config = Config {
            scrolling_history: scrollback,
            kitty_keyboard: true,
            // No program can set this shape, so it stands for the host's own.
            default_cursor_style: TheirStyle {
                shape: TheirShape::HollowBlock,
                blinking: false,
            },
            ..Config::default()
        };
        let heard = Listener::default();
        Reference {
            term: Term::new(config, &Size { cols, rows }, heard.clone()),
            parser: Processor::new(),
            heard,
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.term, bytes);
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        self.term.resize(Size { cols, rows });
    }

    /// The events since the last call.
    pub fn events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.heard.0.borrow_mut().events)
    }

    /// How many cells of `rows` rows of the screen hold `ch`, with `history` rows of the scrollback above them.
    #[must_use]
    pub fn count(&self, history: usize, rows: usize, ch: char) -> usize {
        let grid = self.term.grid();
        (-(history as i32)..rows as i32)
            .map(|line| grid[Line(line)].into_iter().filter(|cell| cell.c == ch))
            .map(Iterator::count)
            .sum()
    }

    /// The text of the same rows, each without spaces at its end and with a line feed.
    #[must_use]
    pub fn text(&self, history: usize, rows: usize) -> String {
        let grid = self.term.grid();
        let mut text = String::new();
        for line in -(history as i32)..rows as i32 {
            for cell in &grid[Line(line)] {
                if !cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                    text.push(cell.c);
                    text.extend(cell.zerowidth().into_iter().flatten());
                }
            }
            text.truncate(text.trim_end_matches(' ').len());
            text.push('\n');
        }
        text
    }

    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        let grid = self.term.grid();
        let history = grid.history_size();
        let mut rows = Vec::new();
        for line in 0..history + grid.screen_lines() {
            let row = &grid[Line(line as i32 - history as i32)];
            let mut cells = Vec::new();
            for col in 0..grid.columns() {
                cells.push(cell(&row[Column(col)]));
            }
            let last = row[Column(grid.columns() - 1)].flags;
            rows.push(RowShot {
                cells,
                wrapped: last.contains(Flags::WRAPLINE),
                pushed_wide: last.contains(Flags::LEADING_WIDE_CHAR_SPACER),
            });
        }
        let mode = *self.term.mode();
        let mut kitty = 0;
        for (flag, bit) in [
            (TermMode::DISAMBIGUATE_ESC_CODES, 1),
            (TermMode::REPORT_EVENT_TYPES, 2),
            (TermMode::REPORT_ALTERNATE_KEYS, 4),
            (TermMode::REPORT_ALL_KEYS_AS_ESC, 8),
            (TermMode::REPORT_ASSOCIATED_TEXT, 16),
        ] {
            if mode.contains(flag) {
                kitty |= bit;
            }
        }
        Snapshot {
            rows,
            history,
            cursor: (
                grid.cursor.point.line.0 as usize,
                grid.cursor.point.column.0,
                grid.cursor.input_needs_wrap,
            ),
            pen: pen(&grid.cursor.template),
            link: link(&grid.cursor.template),
            title: self.heard.0.borrow().title.clone(),
            style: style(self.term.cursor_style()),
            events: Vec::new(),
            kitty,
            modes: Modes {
                bracketed_paste: mode.contains(TermMode::BRACKETED_PASTE),
                alt_screen: mode.contains(TermMode::ALT_SCREEN),
                focus_reporting: mode.contains(TermMode::FOCUS_IN_OUT),
                cursor_visible: mode.contains(TermMode::SHOW_CURSOR),
                mouse_click: mode.contains(TermMode::MOUSE_REPORT_CLICK),
                mouse_drag: mode.contains(TermMode::MOUSE_DRAG),
                mouse_motion: mode.contains(TermMode::MOUSE_MOTION),
                mouse_sgr: mode.contains(TermMode::SGR_MOUSE),
                mouse_utf8: mode.contains(TermMode::UTF8_MOUSE),
                alternate_scroll: mode.contains(TermMode::ALTERNATE_SCROLL),
                application_cursor: mode.contains(TermMode::APP_CURSOR),
                application_keypad: mode.contains(TermMode::APP_KEYPAD),
                origin: mode.contains(TermMode::ORIGIN),
                insert: mode.contains(TermMode::INSERT),
                autowrap: mode.contains(TermMode::LINE_WRAP),
                linefeed_newline: mode.contains(TermMode::LINE_FEED_NEW_LINE),
                ..Modes::default()
            },
        }
    }
}
