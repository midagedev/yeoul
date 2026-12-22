/* usage: ghostty speed|memory|compressed ghostty FILE
 *
 * What differential/src/bin/versus.rs does, for libghostty-vt. It has a program of its own because the library brings
 * its own memcpy, which would replace that of the C library for the others too. `compressed` is the memory after the
 * library was asked to compress its scrollback. */
#include <ghostty/vt.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

enum { COLS = 120, ROWS = 40, SCROLLBACK = 10000, CHUNK = 64 << 10 };

static size_t replied;
static void reply(GhosttyTerminal t, void *user, const uint8_t *data, size_t len) {
    (void)t, (void)user, (void)data;
    replied += len;
}
static double now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec + t.tv_nsec / 1e9;
}
static long resident(void) {
    char line[256];
    long kb = -1;
    FILE *f = fopen("/proc/self/status", "r");
    while (f && fgets(line, sizeof line, f)) sscanf(line, "RssAnon: %ld", &kb);
    if (f) fclose(f);
    return kb;
}
static void feed(GhosttyTerminal t, const uint8_t *data, size_t len) {
    for (size_t at = 0; at < len; at += CHUNK) ghostty_terminal_vt_write(t, data + at, len - at < CHUNK ? len - at : CHUNK);
}
int main(int argc, char **argv) {
    if (argc != 4) return 2;
    FILE *f = fopen(argv[3], "rb");
    if (!f) return 1;
    fseek(f, 0, SEEK_END);
    size_t len = ftell(f);
    rewind(f);
    uint8_t *data = malloc(len);
    if (!data || fread(data, 1, len, f) != len) return 1;
    bool simd = false;
    GhosttyOptimizeMode mode = 0;
    ghostty_build_info(GHOSTTY_BUILD_INFO_SIMD, &simd);
    ghostty_build_info(GHOSTTY_BUILD_INFO_OPTIMIZE, &mode);
    if (!simd || mode != GHOSTTY_OPTIMIZE_RELEASE_FAST) return fprintf(stderr, "not its fastest build\n"), 1;
    long before = resident();
    GhosttyTerminal t;
    size_t unlimited = SIZE_MAX, scrollback = SCROLLBACK;
    if (ghostty_terminal_new(NULL, &t, COLS, ROWS) != GHOSTTY_SUCCESS) return 1;
    if (ghostty_terminal_set(t, GHOSTTY_TERMINAL_OPT_WRITE_PTY, reply) != GHOSTTY_SUCCESS) return 1;
    if (ghostty_terminal_set(t, GHOSTTY_TERMINAL_OPT_SCROLLBACK_MAX_BYTES, &unlimited) != GHOSTTY_SUCCESS) return 1;
    if (ghostty_terminal_set(t, GHOSTTY_TERMINAL_OPT_SCROLLBACK_MAX_LINES, &scrollback) != GHOSTTY_SUCCESS) return 1;
    feed(t, data, len);
    if (strcmp(argv[1], "speed")) {
        if (!strcmp(argv[1], "compressed")) {
            GhosttyTerminalCompressionResult result = 0;
            ghostty_terminal_compress(t, GHOSTTY_TERMINAL_COMPRESSION_MODE_FULL, &result);
            if (result != GHOSTTY_TERMINAL_COMPRESSION_RESULT_COMPLETE) return 1;
        }
        size_t rows = 0;
        ghostty_terminal_get(t, GHOSTTY_TERMINAL_DATA_SCROLLBACK_ROWS, &rows);
        fprintf(stderr, "%zu rows of scrollback\n", rows);
        printf("%ld\n", resident() - before);
        return 0;
    }
    double start = now();
    size_t passes = 0;
    while (now() - start < 0.5) feed(t, data, len), passes++;
    printf("%.1f\n", len * passes / 1048576.0 / (now() - start));
    return 0;
}
