/* native/include/yeoul.h for Kotlin's Native object. */
#include "yeoul.h"
#include <jni.h>
#include <stdlib.h>

#define FUNCTION(type, name, ...) JNIEXPORT type JNICALL Java_dev_midage_yeoul_Native_##name(JNIEnv *env, jclass self, ##__VA_ARGS__)
#define T(handle) ((yeoul_terminal *)(intptr_t)(handle))

static jbyteArray copy_of(JNIEnv *env, yeoul_text text) {
    jbyteArray all = (*env)->NewByteArray(env, (jsize)text.length);
    if (all != NULL && text.length > 0) (*env)->SetByteArrayRegion(env, all, 0, (jsize)text.length, (const jbyte *)text.bytes);
    return all;
}

FUNCTION(jlong, create, jint cols, jint rows, jint scrollback) {
    return (jlong)(intptr_t)yeoul_new((uint32_t)cols, (uint32_t)rows, (uint32_t)scrollback);
}
FUNCTION(void, free, jlong t) { yeoul_free(T(t)); }
FUNCTION(void, reset, jlong t) { yeoul_reset(T(t)); }
FUNCTION(void, resize, jlong t, jint cols, jint rows) { yeoul_resize(T(t), (uint32_t)cols, (uint32_t)rows); }
FUNCTION(void, scrollTo, jlong t, jint offset) { yeoul_scroll_to(T(t), (uint32_t)offset); }
FUNCTION(jboolean, look, jlong t, jboolean insist) { return yeoul_look(T(t), insist) != 0; }
FUNCTION(void, drawn, jlong t) { yeoul_drawn(T(t)); }

FUNCTION(void, setColors, jlong t, jintArray rgb) {
    jint colors[19];
    if ((*env)->GetArrayLength(env, rgb) != 19) return;
    (*env)->GetIntArrayRegion(env, rgb, 0, 19, colors);
    yeoul_set_colors(T(t), (const uint32_t *)colors);
}

FUNCTION(void, feed, jlong t, jbyteArray data, jint from, jint length) {
    if (from < 0 || length <= 0 || from > (*env)->GetArrayLength(env, data) - length) return;
    jbyte *bytes = (*env)->GetByteArrayElements(env, data, NULL);
    if (bytes == NULL) return;
    yeoul_feed(T(t), (const uint8_t *)bytes + from, (size_t)length);
    (*env)->ReleaseByteArrayElements(env, data, bytes, JNI_ABORT);
}

FUNCTION(jbyteArray, takeReplies, jlong t) {
    yeoul_text text;
    yeoul_take_replies(T(t), &text);
    return text.length == 0 ? NULL : copy_of(env, text);
}
FUNCTION(jbyteArray, takeTitle, jlong t) {
    yeoul_text text;
    return yeoul_take_title(T(t), &text) ? copy_of(env, text) : NULL;
}
FUNCTION(jbyteArray, takeCopy, jlong t) {
    yeoul_text text;
    return yeoul_take_copy(T(t), &text) ? copy_of(env, text) : NULL;
}

/* 16 numbers in the order of the struct. The number of the oldest row is the answer. */
FUNCTION(jlong, info, jlong t, jintArray out) {
    yeoul_information info;
    yeoul_info(T(t), &info);
    (*env)->SetIntArrayRegion(env, out, 0, 16, (const jint *)&info);
    return (jlong)info.first_row;
}
FUNCTION(void, palette, jlong t, jintArray out) { (*env)->SetIntArrayRegion(env, out, 0, 259, (const jint *)yeoul_palette(T(t))); }

/* How large the lists of a row are and whether it changed: cells, runs, bytes of clusters, changed. False if there is no such row. */
FUNCTION(jboolean, measure, jlong t, jint line, jboolean frame, jintArray out) {
    yeoul_row_t row;
    if (!(frame ? yeoul_row(T(t), (uint32_t)line, &row) : yeoul_read(T(t), line, &row))) return JNI_FALSE;
    jint sizes[] = {(jint)row.cell_count, (jint)row.run_count, (jint)row.cluster_length, (jint)row.changed};
    (*env)->SetIntArrayRegion(env, out, 0, 4, sizes);
    return JNI_TRUE;
}
/* The lists, into arrays that have the room. Too small ones throw. */
FUNCTION(void, row, jlong t, jint line, jboolean frame, jintArray cells, jintArray runs, jbyteArray clusters) {
    yeoul_row_t row;
    if (!(frame ? yeoul_row(T(t), (uint32_t)line, &row) : yeoul_read(T(t), line, &row))) return;
    (*env)->SetIntArrayRegion(env, cells, 0, (jsize)row.cell_count, (const jint *)row.cells);
    if ((*env)->ExceptionCheck(env)) return;
    (*env)->SetIntArrayRegion(env, runs, 0, (jsize)row.run_count * 5, (const jint *)row.runs);
    if ((*env)->ExceptionCheck(env) || row.cluster_length == 0) return;
    (*env)->SetByteArrayRegion(env, clusters, 0, (jsize)row.cluster_length, (const jbyte *)row.clusters);
}

/* Of each part the left, top, right, bottom, and how opaque it is. Null if the font has to draw the character. */
FUNCTION(jintArray, box, jlong t, jint character, jint width, jint height, jint line) {
    const yeoul_box_part *parts;
    size_t count = yeoul_box(T(t), (uint32_t)character, (uint32_t)width, (uint32_t)height, (uint32_t)line, &parts);
    if (parts == NULL) return NULL;
    jintArray all = (*env)->NewIntArray(env, (jsize)count * 5);
    if (all == NULL) return NULL;
    for (size_t at = 0; at < count; at++) {
        jint part[] = {parts[at].left, parts[at].top, parts[at].right, parts[at].bottom, (jint)parts[at].alpha};
        (*env)->SetIntArrayRegion(env, all, (jsize)at * 5, 5, part);
    }
    return all;
}

FUNCTION(void, setPictures, jlong t, jint limit, jint width, jint height) {
    yeoul_set_pictures(T(t), (uint32_t)limit, (uint32_t)width, (uint32_t)height);
}
/* 19 numbers for each place, in the order of the struct, with floats as their bits. Null if there is none. */
_Static_assert(sizeof(yeoul_place) == 19 * sizeof(jint), "a place has 19 numbers");
FUNCTION(jintArray, pictures, jlong t) {
    const yeoul_place *places;
    jsize count = (jsize)yeoul_pictures(T(t), &places) * 19;
    if (count == 0) return NULL;
    jintArray all = (*env)->NewIntArray(env, count);
    if (all != NULL) (*env)->SetIntArrayRegion(env, all, 0, count, (const jint *)places);
    return all;
}
FUNCTION(jbyteArray, picture, jlong t, jint number) {
    yeoul_text data;
    return yeoul_picture(T(t), (uint32_t)number, &data) ? copy_of(env, data) : NULL;
}

FUNCTION(jbyteArray, copy, jlong t, jint from_line, jint from_col, jint to_line, jint to_col, jboolean block) {
    yeoul_text text;
    yeoul_copy(T(t), from_line, (uint32_t)from_col, to_line, (uint32_t)to_col, block, &text);
    return copy_of(env, text);
}
FUNCTION(jbyteArray, link, jlong t, jint line, jint col) {
    yeoul_text text;
    yeoul_link(T(t), line, (uint32_t)col, &text);
    return text.length == 0 ? NULL : copy_of(env, text);
}

/* The line and the column of the first and the last cell. */
static jintArray cells_of(JNIEnv *env, uint32_t found, const yeoul_range *range) {
    if (!found) return NULL;
    jint numbers[] = {range->from_line, (jint)range->from_col, range->to_line, (jint)range->to_col};
    jintArray all = (*env)->NewIntArray(env, 4);
    if (all != NULL) (*env)->SetIntArrayRegion(env, all, 0, 4, numbers);
    return all;
}
FUNCTION(jintArray, word, jlong t, jint line, jint col) {
    yeoul_range range;
    return cells_of(env, yeoul_word(T(t), line, (uint32_t)col, &range), &range);
}
FUNCTION(jintArray, line, jlong t, jint line) {
    yeoul_range range;
    return cells_of(env, yeoul_line(T(t), line, &range), &range);
}
FUNCTION(jintArray, find, jlong t, jbyteArray data, jint flags, jintArray now) {
    yeoul_range range, from;
    if (now != NULL) {
        jint numbers[4];
        (*env)->GetIntArrayRegion(env, now, 0, 4, numbers);
        if ((*env)->ExceptionCheck(env)) return NULL;
        from = (yeoul_range){numbers[0], (uint32_t)numbers[1], numbers[2], (uint32_t)numbers[3]};
    }
    jsize length = (*env)->GetArrayLength(env, data);
    jbyte *bytes = (*env)->GetByteArrayElements(env, data, NULL);
    if (bytes == NULL) return NULL;
    uint32_t found = yeoul_find(T(t), (const uint8_t *)bytes, (size_t)length, (uint32_t)flags, now == NULL ? NULL : &from, &range);
    (*env)->ReleaseByteArrayElements(env, data, bytes, JNI_ABORT);
    return cells_of(env, found, &range);
}
FUNCTION(void, reveal, jlong t, jint line) { yeoul_reveal(T(t), line); }

/* Names of keys are ASCII or a character of the first plane or two, for which Java's way to write UTF-8 differs: so they come as bytes. */
static char *text_of(JNIEnv *env, jbyteArray bytes) {
    jsize length = (*env)->GetArrayLength(env, bytes);
    char *text = malloc((size_t)length + 1);
    if (text == NULL) abort();
    (*env)->GetByteArrayRegion(env, bytes, 0, length, (jbyte *)text);
    text[length] = 0;
    return text;
}
/* Null for nothing, an empty list for what types text, else the bytes. */
FUNCTION(jbyteArray, key, jlong t, jbyteArray key, jbyteArray code, jint modifiers, jint event) {
    char *name = text_of(env, key), *place = text_of(env, code);
    yeoul_text text;
    uint32_t answer = yeoul_key(T(t), name, place, (uint32_t)modifiers, (uint32_t)event, 0, &text);
    free(name);
    free(place);
    return answer == YEOUL_KEY_NOTHING ? NULL : copy_of(env, text);
}
FUNCTION(jbyteArray, paste, jlong t, jbyteArray data) {
    jsize length = (*env)->GetArrayLength(env, data);
    jbyte *bytes = (*env)->GetByteArrayElements(env, data, NULL);
    if (bytes == NULL) return NULL;
    yeoul_text text;
    yeoul_paste(T(t), (const uint8_t *)bytes, (size_t)length, &text);
    (*env)->ReleaseByteArrayElements(env, data, bytes, JNI_ABORT);
    return copy_of(env, text);
}
FUNCTION(jbyteArray, mouse, jlong t, jint event, jint button, jint row, jint col, jint modifiers) {
    yeoul_text text;
    yeoul_mouse(T(t), (uint32_t)event, (uint32_t)button, (uint32_t)col, (uint32_t)row, (uint32_t)modifiers, &text);
    return copy_of(env, text);
}
/* Null if it moved the view. */
FUNCTION(jbyteArray, wheel, jlong t, jint rows, jint row, jint col, jint modifiers) {
    yeoul_text text;
    return yeoul_wheel(T(t), rows, (uint32_t)col, (uint32_t)row, (uint32_t)modifiers, &text) ? copy_of(env, text) : NULL;
}
FUNCTION(jbyteArray, focus, jlong t, jboolean focused) {
    yeoul_text text;
    yeoul_focus(T(t), focused, &text);
    return copy_of(env, text);
}
