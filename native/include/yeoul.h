/* yeoul, a terminal engine: gets the bytes that a program prints, and knows what the screen looks like.
 *
 * What to do: make a terminal, feed it, and when it is time to draw call yeoul_look, draw the rows of yeoul_row that changed,
 * and call yeoul_drawn. After each yeoul_feed send what yeoul_take_replies gives to the program: programs wait for that.
 *
 * One terminal is for one thread at a time. Different terminals don't know of each other. What a function points to belongs
 * to the terminal, and is valid until the next call with it. Texts are UTF-8, and have no zero at the end.
 */
#ifndef YEOUL_H
#define YEOUL_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct yeoul_terminal yeoul_terminal;

typedef struct {
    const uint8_t *bytes;
    size_t length;
} yeoul_text;

/* Changes when a function or a struct here changes so that old callers can't use it. Now 1. */
uint32_t yeoul_abi_version(void);

yeoul_terminal *yeoul_new(uint32_t cols, uint32_t rows, uint32_t scrollback);
void yeoul_free(yeoul_terminal *terminal);
/* Back to a new terminal of the same size. */
void yeoul_reset(yeoul_terminal *terminal);
void yeoul_resize(yeoul_terminal *terminal, uint32_t cols, uint32_t rows);
void yeoul_set_scrollback(yeoul_terminal *terminal, uint32_t rows);
/* The name that programs are told if they ask, with a version after it. Without this it is yeoul's. Ends in a zero. */
void yeoul_set_name(yeoul_terminal *terminal, const char *name);
/* How many pixels a cell has. Programs ask for it to know how large a picture gets. */
void yeoul_set_cell_size(yeoul_terminal *terminal, uint32_t width, uint32_t height);
/* 19 colours 0xRRGGBB: 16 of the palette, foreground, background and cursor. */
void yeoul_set_colors(yeoul_terminal *terminal, const uint32_t *rgb);

/* What the program printed, in pieces of any size. */
void yeoul_feed(yeoul_terminal *terminal, const uint8_t *bytes, size_t length);
/* What goes to the program now. */
void yeoul_take_replies(yeoul_terminal *terminal, yeoul_text *out);
/* 1 and the title, if there is a new one. */
uint32_t yeoul_take_title(yeoul_terminal *terminal, yeoul_text *out);
/* 1 and the text that the program wants on the clipboard, if there is one. */
uint32_t yeoul_take_copy(yeoul_terminal *terminal, yeoul_text *out);

/* Moves the view up into the scrollback, by so many rows from the bottom. It then stays there while output comes. */
void yeoul_scroll_to(yeoul_terminal *terminal, uint32_t offset);

/* Takes a new frame. 0, and the last frame stays, if a program is in the middle of drawing one and `insist` is 0. Insist if
 * that goes on for longer than about a second. */
uint32_t yeoul_look(yeoul_terminal *terminal, uint32_t insist);
/* The frame is drawn: no row has changed since. */
void yeoul_drawn(yeoul_terminal *terminal);

/* Bits of `modes`. */
#define YEOUL_BRACKETED_PASTE (1u << 0)
#define YEOUL_ALTERNATE_SCREEN (1u << 2)
#define YEOUL_FOCUS_REPORTING (1u << 3)
#define YEOUL_MOUSE_CLICK (1u << 4)
#define YEOUL_MOUSE_DRAG (1u << 5)
#define YEOUL_MOUSE_MOTION (1u << 6)

/* What `cursor_shape` is. The default is up to you. */
enum { YEOUL_CURSOR_DEFAULT, YEOUL_CURSOR_BLOCK, YEOUL_CURSOR_UNDERLINE, YEOUL_CURSOR_BAR };

typedef struct {
    /* As it is now. */
    uint32_t cols, rows;
    uint32_t history; /* Rows in the scrollback. */
    uint32_t offset;  /* How far the view is up in it. */
    uint32_t modes;
    /* Of the last frame. The row counts from the top of the view, and can be below it. */
    uint32_t cursor_row, cursor_col, cursor_visible, cursor_shape, cursor_blinks;
    uint32_t frame_offset, alternate, palette_changed;
    /* As it is now. */
    uint32_t live_cursor_row, live_cursor_col;
    uint32_t bells; /* Since the last call. */
    /* The number of the oldest row that is kept. A row keeps its number: a good name for the ends of a selection. */
    uint64_t first_row;
} yeoul_information;

void yeoul_info(yeoul_terminal *terminal, yeoul_information *out);
/* 259 colours 0xRRGGBB of the frame: 256, foreground, background and cursor. */
const uint32_t *yeoul_palette(yeoul_terminal *terminal);

/* A cell is a character with one of these. */
#define YEOUL_WIDE (1u << 21)         /* It takes two columns, */
#define YEOUL_CONTINUATION (1u << 22) /* and this is the second one: draw nothing. */
#define YEOUL_CLUSTER (1u << 23)      /* Not a character, but where in `clusters` its text is: a length and the bytes. */
#define YEOUL_CHARACTER 0x1fffffu

/* A run of columns that look alike. A colour is 0 for the default, 1 << 24 | index, or 2 << 24 | 0xRRGGBB. */
typedef struct {
    uint32_t end; /* The column after the last one. */
    uint32_t foreground, background, underline;
    uint32_t attributes; /* The bits below, and from bit 16 on the number of its hyperlink. */
} yeoul_run;

#define YEOUL_BOLD (1u << 0)
#define YEOUL_DIM (1u << 1)
#define YEOUL_ITALIC (1u << 2)
#define YEOUL_UNDERLINE (1u << 3)
#define YEOUL_INVERSE (1u << 4)
#define YEOUL_STRIKETHROUGH (1u << 5)
#define YEOUL_HIDDEN (1u << 6)
#define YEOUL_DOUBLE_UNDERLINE (1u << 7)
#define YEOUL_CURLY_UNDERLINE (1u << 8)
#define YEOUL_DOTTED_UNDERLINE (1u << 9)
#define YEOUL_DASHED_UNDERLINE (1u << 10)
#define YEOUL_BLINK (1u << 11)
#define YEOUL_OVERLINE (1u << 12)

typedef struct {
    const uint32_t *cells;
    size_t cell_count;
    const yeoul_run *runs;
    size_t run_count;
    const uint8_t *clusters;
    size_t cluster_length;
    uint32_t wrapped; /* The line goes on in the next row. */
    uint32_t changed; /* Since yeoul_drawn. */
} yeoul_row_t;

/* A row of the frame. 0 if there is none. */
uint32_t yeoul_row(yeoul_terminal *terminal, uint32_t at, yeoul_row_t *out);
/* Any row as it is now: from 0 on those of the screen, -1 is the newest of the scrollback. 0 if there is none. */
uint32_t yeoul_read(yeoul_terminal *terminal, int32_t line, yeoul_row_t *out);

/* The text from one cell to another, both included. The lines count as for yeoul_read. */
void yeoul_copy(yeoul_terminal *terminal, int32_t from_line, uint32_t from_col, int32_t to_line, uint32_t to_col,
                uint32_t block, yeoul_text *out);

/* From one cell to another, both included. The lines count as for yeoul_read. */
typedef struct {
    int32_t from_line;
    uint32_t from_col;
    int32_t to_line;
    uint32_t to_col;
} yeoul_range;

/* What a double click on a cell selects: a word as shells and paths have them, or several of the same sign. It can go on in the next
 * row. 0 if there is no such cell. */
uint32_t yeoul_word(yeoul_terminal *terminal, int32_t line, uint32_t col, yeoul_range *out);

/* All rows of the line that a row belongs to: a program wrote it, and the terminal wrapped it. 0 if there is no such row. */
uint32_t yeoul_line(yeoul_terminal *terminal, int32_t line, yeoul_range *out);

/* For yeoul_find: upper and lower case are different, and to look for older ones. */
#define YEOUL_MATCH_CASE 1u
#define YEOUL_BACKWARDS 2u
/* Looks for a text in the screen and the scrollback, and on from the other end after the last place. `now` is what is selected, or NULL.
 * If that is one of the places, the answer is the next one, and else the nearest. Hangul written as jamo is found as well. 0 if there
 * is none. */
uint32_t yeoul_find(yeoul_terminal *terminal, const uint8_t *text, size_t length, uint32_t flags, const yeoul_range *now, yeoul_range *out);
/* Moves the view so that a line is in it, if it isn't. */
void yeoul_reveal(yeoul_terminal *terminal, int32_t line);
/* Where the hyperlink at a cell goes, or nothing. A program chose it: look at it before you open it. */
void yeoul_link(yeoul_terminal *terminal, int32_t line, uint32_t col, yeoul_text *out);

/* Bits of `modifiers`. */
#define YEOUL_SHIFT 1u
#define YEOUL_ALT 2u /* Option on a Mac. */
#define YEOUL_CTRL 4u
#define YEOUL_META 8u /* Command on a Mac. */
#define YEOUL_ALT_GRAPH 16u
#define YEOUL_CAPS_LOCK 32u
#define YEOUL_NUM_LOCK 64u

/* Bits of `keyboard`. */
#define YEOUL_MAC 1u
#define YEOUL_OPTION_IS_META 2u

enum { YEOUL_DOWN, YEOUL_REPEAT, YEOUL_UP };                  /* `event` of a key. */
enum { YEOUL_KEY_NOTHING, YEOUL_KEY_TYPES, YEOUL_KEY_SENDS }; /* What yeoul_key answers. */

/* What a key sends. It has the names that the web has for keys: `key` is what it does ("a", "Enter", "ArrowUp"), and `code`
 * where it is ("KeyA"). If the answer is YEOUL_KEY_TYPES send the text that the platform makes of it, so that dead keys and
 * input methods work. */
uint32_t yeoul_key(yeoul_terminal *terminal, const char *key, const char *code, uint32_t modifiers, uint32_t event,
                   uint32_t keyboard, yeoul_text *out);
/* What a paste sends. */
void yeoul_paste(yeoul_terminal *terminal, const uint8_t *bytes, size_t length, yeoul_text *out);
/* What the mouse sends: nothing if the program didn't ask for it. `event` is 0 for down, 1 for up and 2 for a move, `button` 0
 * to 2, and 3 for none. The cell counts from 0. */
void yeoul_mouse(yeoul_terminal *terminal, uint32_t event, uint32_t button, uint32_t col, uint32_t row, uint32_t modifiers,
                 yeoul_text *out);
/* The wheel, by so many rows, down if positive. 0 if it moved the view, 1 if it was for the program, which gets `out`. */
uint32_t yeoul_wheel(yeoul_terminal *terminal, int32_t rows, uint32_t col, uint32_t row, uint32_t modifiers, yeoul_text *out);
/* What a new focus sends. */
void yeoul_focus(yeoul_terminal *terminal, uint32_t focused, yeoul_text *out);

/* A part of a cell to fill with the colour of the text: pixels from the left upper corner of the cell, and how opaque, up to 255. */
typedef struct {
    uint16_t left, top, right, bottom;
    uint32_t alpha;
} yeoul_box_part;

/* Lines, blocks, braille and the arrows of prompts, which have to meet those in the next cells, as no font's glyphs do. Gives how many
 * parts there are for a character in a cell of so many pixels, where a light line has `line`. `out` gets NULL if the font has to draw
 * it. What yeoul_row gave stays valid. Only U+2500 to U+259F, U+2800 to U+28FF, U+E0B0 to U+E0B3 and U+1FB00 to U+1FB3B are such. */
size_t yeoul_box(yeoul_terminal *terminal, uint32_t character, uint32_t width, uint32_t height, uint32_t line, const yeoul_box_part **out);

/* A place of a picture in view. */
typedef struct {
    uint32_t picture; /* Its number, for yeoul_picture. No other picture gets it. */
    uint32_t format;  /* 0 and 1 are pixels of 3 and 4 bytes, then PNG, JPEG and GIF. */
    uint32_t width, height;
    uint32_t reserved, length;
    int32_t row; /* Counts from the top of the view. */
    uint32_t col, rows, cols;
    float x, y, across, down; /* Where the part shown is, and how large, in cells. */
    uint32_t source_x, source_y, source_width, source_height;
    int32_t z;
} yeoul_place;

/* Has the terminal keep up to `limit` bytes of pictures, with cells of so many pixels. Before that it knows none. */
void yeoul_set_pictures(yeoul_terminal *terminal, uint32_t limit, uint32_t cell_width, uint32_t cell_height);
/* How many places there are, from the back to the front. */
uint32_t yeoul_pictures(yeoul_terminal *terminal, const yeoul_place **out);
/* The bytes of a picture. 0 if the terminal doesn't have it any more. */
uint32_t yeoul_picture(yeoul_terminal *terminal, uint32_t picture, yeoul_text *out);

/* A program on a terminal of this machine. Not for Windows yet, and not for an iOS device, which starts no programs.
 *
 * One thread calls yeoul_pty_read until it gives 0, then yeoul_pty_wait, and then nobody else uses it and yeoul_pty_free is due.
 * To end it before that call yeoul_pty_hang_up. All but yeoul_pty_free can be called from any thread. */
typedef struct yeoul_pty yeoul_pty;

/* `arguments` ends in NULL. NULL itself, or none, is the user's shell. `environment` has texts NAME=VALUE that are added to that of
 * this process, and ends in NULL or is it. `folder` can be NULL for the home folder. NULL, and a number of errno in `error`, if it can't
 * be started. */
yeoul_pty *yeoul_pty_new(const char *const *arguments, const char *const *environment, const char *folder, uint32_t cols,
                         uint32_t rows, int32_t *error);
/* Waits for output, and gives how many bytes there are. 0 after the last. */
size_t yeoul_pty_read(const yeoul_pty *pty, uint8_t *bytes, size_t length);
/* Returns at once. */
void yeoul_pty_write(const yeoul_pty *pty, const uint8_t *bytes, size_t length);
void yeoul_pty_resize(const yeoul_pty *pty, uint32_t cols, uint32_t rows);
/* Tells it that its terminal is gone, as when a window closes. */
void yeoul_pty_hang_up(const yeoul_pty *pty);
/* Its status, or 128 and the number of the signal that ended it. */
int32_t yeoul_pty_wait(const yeoul_pty *pty);
void yeoul_pty_free(yeoul_pty *pty);

#ifdef __cplusplus
}
#endif
#endif
