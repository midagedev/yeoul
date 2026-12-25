/* What a C program sees: the header fits the library, and its structs have the sizes that the library writes. */
#include "yeoul.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define CHECK(it) \
    if (!(it)) { \
        fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #it); \
        return 1; \
    }
#define IS(text, expected) ((text).length == strlen(expected) && memcmp((text).bytes, expected, (text).length) == 0)

int main(void) {
    CHECK(yeoul_abi_version() == 1);
    CHECK(sizeof(yeoul_run) == 20 && sizeof(yeoul_place) == 76 && sizeof(yeoul_information) == 72);
    yeoul_terminal *terminal = yeoul_new(20, 3, 100);
    const char *hello = "\x1b[1;31mhi\x1b[0m \xec\x97\xac e\xcc\x81\x1b[c\x1b]2;name\x07\a";
    yeoul_feed(terminal, (const uint8_t *)hello, strlen(hello));

    yeoul_text text;
    yeoul_take_replies(terminal, &text);
    CHECK(text.length > 3 && text.bytes[0] == 0x1b);
    CHECK(yeoul_take_title(terminal, &text) == 1 && IS(text, "name"));
    CHECK(yeoul_take_title(terminal, &text) == 0);
    CHECK(yeoul_take_copy(terminal, &text) == 0);

    CHECK(yeoul_look(terminal, 0) == 1);
    yeoul_information info;
    yeoul_info(terminal, &info);
    CHECK(info.cols == 20 && info.rows == 3 && info.history == 0 && info.bells == 1 && info.first_row == 0);
    CHECK(info.cursor_row == 0 && info.cursor_col == 7 && info.cursor_visible == 1 && info.palette_changed == 1);

    yeoul_row_t row;
    CHECK(yeoul_row(terminal, 0, &row) == 1 && row.cell_count == 20 && row.changed == 1);
    CHECK(row.cells[0] == 'h' && row.runs[0].end == 2);
    CHECK(row.runs[0].foreground == (1u << 24 | 1) && row.runs[0].attributes == YEOUL_BOLD);
    CHECK(row.cells[3] == (0xc5ec | YEOUL_WIDE) && (row.cells[4] & YEOUL_CONTINUATION));
    CHECK(row.cells[6] & YEOUL_CLUSTER);
    const uint8_t *cluster = row.clusters + (row.cells[6] & YEOUL_CHARACTER);
    CHECK(cluster[0] == 3 && memcmp(cluster + 1, "e\xcc\x81", 3) == 0);
    CHECK(yeoul_row(terminal, 3, &row) == 0);
    yeoul_terminal *fresh = yeoul_new(20, 3, 0);
    yeoul_set_cell_size(fresh, 9, 18);
    yeoul_feed(fresh, (const uint8_t *)"\x1b[>q\x1b[16t", 9);
    yeoul_take_replies(fresh, &text);
    CHECK(text.length > 12 && memcmp(text.bytes, "\x1bP>|yeoul ", 10) == 0);
    CHECK(memcmp(text.bytes + text.length - 9, "\x1b[6;18;9t", 9) == 0);
    yeoul_free(fresh);
    const yeoul_box_part *parts;
    CHECK(yeoul_box(terminal, 0x2580, 8, 16, 1, &parts) == 1 && parts->right == 8 && parts->bottom == 8 && parts->alpha == 255);
    CHECK(yeoul_box(terminal, 'a', 8, 16, 1, &parts) == 0 && parts == NULL);
    yeoul_drawn(terminal);
    yeoul_look(terminal, 0);
    CHECK(yeoul_row(terminal, 0, &row) == 1 && row.changed == 0);

    yeoul_copy(terminal, 0, 0, 0, 19, 0, &text);
    CHECK(IS(text, "hi \xec\x97\xac e\xcc\x81"));
    CHECK(yeoul_key(terminal, "ArrowUp", "ArrowUp", YEOUL_CTRL, YEOUL_DOWN, 0, &text) == YEOUL_KEY_SENDS && IS(text, "\x1b[1;5A"));
    CHECK(yeoul_key(terminal, "a", "KeyA", 0, YEOUL_DOWN, 0, &text) == YEOUL_KEY_TYPES && text.length == 0);

    /* Words and searching: columns 3 and 4 are one character. */
    yeoul_range range, next;
    CHECK(yeoul_word(terminal, 0, 4, &range) == 1 && range.from_line == 0 && range.from_col == 3 && range.to_col == 4);
    CHECK(yeoul_word(terminal, 99, 0, &range) == 0);
    CHECK(yeoul_line(terminal, 0, &range) == 1 && range.from_col == 0 && range.to_line == 0 && range.to_col == 19);
    CHECK(yeoul_find(terminal, (const uint8_t *)"HI", 2, YEOUL_BACKWARDS, NULL, &range) == 1 && range.from_col == 0 && range.to_col == 1);
    CHECK(yeoul_find(terminal, (const uint8_t *)"hi", 2, 0, &range, &next) == 1 && next.from_col == 0);
    CHECK(yeoul_find(terminal, (const uint8_t *)"HI", 2, YEOUL_MATCH_CASE, NULL, &range) == 0);
    CHECK(yeoul_find(terminal, NULL, 0, 0, NULL, NULL) == 0);
    yeoul_reveal(terminal, 0);

    /* A picture of one pixel, by kitty's protocol. */
    yeoul_set_pictures(terminal, 1 << 20, 8, 16);
    const char *picture = "\x1b_Ga=T,f=24,s=1,v=1;/wAA\x1b\\";
    yeoul_feed(terminal, (const uint8_t *)picture, strlen(picture));
    const yeoul_place *places;
    CHECK(yeoul_pictures(terminal, &places) == 1);
    CHECK(places[0].width == 1 && places[0].height == 1 && places[0].length == 3 && places[0].source_width == 1);
    uint32_t number = places[0].picture;
    CHECK(yeoul_picture(terminal, number, &text) == 1 && text.length == 3 && text.bytes[0] == 255 && text.bytes[1] == 0);
    CHECK(yeoul_picture(terminal, number + 1, &text) == 0);

    /* An empty list is NULL, and no address that nothing can have. But parts that aren't NULL say that the font has nothing to draw. */
    yeoul_reset(terminal);
    CHECK(yeoul_look(terminal, 1) == 1 && yeoul_row(terminal, 0, &row) == 1);
    CHECK(row.cluster_length == 0 && row.clusters == NULL && row.cells != NULL && row.runs != NULL);
    yeoul_take_replies(terminal, &text);
    CHECK(text.length == 0 && text.bytes == NULL);
    const yeoul_box_part *none;
    CHECK(yeoul_box(terminal, 0x2800, 8, 16, 1, &none) == 0 && (uintptr_t)none > 4096);

    /* Nothing, and sizes out of reason. */
    yeoul_feed(terminal, NULL, 0);
    yeoul_resize(terminal, 0, 0);
    yeoul_resize(terminal, 0xffffffff, 0xffffffff);
    yeoul_info(terminal, &info);
    CHECK(info.cols > 0 && info.rows > 0 && info.cols <= 0xffff);
    yeoul_free(terminal);
    yeoul_free(NULL);

    const char *arguments[] = {"/bin/sh", "-c", "echo hello; exit 5", NULL};
    int32_t error = -1;
    yeoul_pty *pty = yeoul_pty_new(arguments, NULL, "/", 80, 24, &error);
    CHECK(pty != NULL && error == 0);
    char out[64];
    size_t length = 0, count;
    while ((count = yeoul_pty_read(pty, (uint8_t *)out + length, sizeof out - length)) > 0) length += count;
    CHECK(length == 7 && memcmp(out, "hello\r\n", 7) == 0);
    CHECK(yeoul_pty_wait(pty) == 5);
    yeoul_pty_free(pty);
    CHECK(yeoul_pty_new((const char *const[]){"/no/such/program", NULL}, NULL, NULL, 80, 24, &error) == NULL && error == 2);
    puts("ok");
    return 0;
}
