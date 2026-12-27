/* SPDX-FileCopyrightText: 2026 Karthik P
 * SPDX-License-Identifier: MIT */

/* Replays the conformance stream (tests/fixtures/conformance.md) through the C
 * ABI and writes the transcript that conformance.py checks. It relies on the
 * compact rows with sorted keys that both stream writers emit, passes their
 * bytes through unchanged and stops on any other shape. */

#define _CRT_SECURE_NO_WARNINGS /* MSVC rejects fopen otherwise */

#include "workclock.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    const char *data;
    size_t len;
} Span;

static size_t line_number;

static void fail(const char *message) {
    fprintf(stderr, "replay: line %lu: %s\n", (unsigned long)line_number, message);
    exit(EXIT_FAILURE);
}

static void literal(const char **p, const char *end, const char *text) {
    size_t len = strlen(text);
    if ((size_t)(end - *p) < len || memcmp(*p, text, len) != 0) {
        fail("unexpected row shape");
    }
    *p += len;
}

/* The string, quotes included, that starts at *p. */
static Span string(const char **p, const char *end) {
    const char *start = *p;
    const char *c = start;
    if (c == end || *c != '"') {
        fail("expected a string");
    }
    for (c++; c < end && *c != '"'; c++) {
        if (*c == '\\') {
            c++;
        }
    }
    if (c >= end) {
        fail("unterminated string");
    }
    *p = c + 1;
    return (Span){start, (size_t)(*p - start)};
}

/* The object that starts at *p. The ABI validates what is inside. */
static Span object(const char **p, const char *end) {
    const char *start = *p;
    size_t depth = 0;
    if (start == end || *start != '{') {
        fail("expected an object");
    }
    do {
        if (*p == end) {
            fail("unterminated object");
        }
        if (**p == '"') {
            string(p, end);
            continue;
        }
        if (**p == '{' || **p == '[') {
            depth++;
        } else if (**p == '}' || **p == ']') {
            depth--;
        }
        ++*p;
    } while (depth > 0);
    return (Span){start, (size_t)(*p - start)};
}

static int digits_like(const char *text, const char *shape) {
    for (; *shape != '\0'; text++, shape++) {
        if (*shape == '0' ? *text < '0' || *text > '9' : *text != *shape) {
            return 0;
        }
    }
    return 1;
}

/* Writes a result with every instant cut or padded to milliseconds, as the
 * stream spells them. */
static void write_result(FILE *out, const char *c) {
    while (*c != '\0') {
        if (digits_like(c, "\"0000-00-00T00:00:00")) {
            const char *rest = c + 20;
            char millis[] = "000";
            if (*rest == '.') {
                size_t n = 0;
                for (rest++; *rest >= '0' && *rest <= '9'; rest++, n++) {
                    if (n < 3) {
                        millis[n] = *rest;
                    }
                }
            }
            if (*rest != 'Z') {
                fail("instant is not in UTC");
            }
            fprintf(out, "%.20s.%s", c, millis);
            c = rest;
        }
        fputc(*c++, out);
    }
}

static void replay(FILE *out, const char *p, const char *end) {
    literal(&p, end, "{\"expected\":");
    object(&p, end);
    literal(&p, end, ",\"id\":");
    Span id = string(&p, end);
    literal(&p, end, ",\"input\":");
    Span input = object(&p, end);
    literal(&p, end, ",\"op\":");
    Span op = string(&p, end);
    literal(&p, end, ",\"schedule\":");
    Span document = {NULL, 0};
    if (p < end && *p == 'n') {
        literal(&p, end, "null");
    } else {
        document = object(&p, end);
    }
    literal(&p, end, "}");
    if (p != end) {
        fail("bytes after the row");
    }

    WorkclockSchedule *schedule = NULL;
    char *result = NULL;
    int build_only = 0;
    if (document.data != NULL) {
        result = workclock_schedule_new((const uint8_t *)document.data, document.len, &schedule);
        if (result == NULL) {
            fail("workclock_schedule_new returned NULL");
        }
        if ((strcmp(result, "{\"built\":true}") == 0) != (schedule != NULL)) {
            fail("handle does not match the build result");
        }
        build_only = schedule == NULL || (op.len == 7 && memcmp(op.data, "\"build\"", 7) == 0);
    }
    if (!build_only) {
        workclock_buffer_free(result);
        size_t size = op.len + input.len + sizeof "{\"op\":,\"input\":}";
        char *request = malloc(size);
        if (request == NULL) {
            fail("out of memory");
        }
        char *c = request;
        memcpy(c, "{\"op\":", 6);
        c += 6;
        memcpy(c, op.data, op.len);
        c += op.len;
        memcpy(c, ",\"input\":", 9);
        c += 9;
        memcpy(c, input.data, input.len);
        c += input.len;
        *c++ = '}';
        result = workclock_call(schedule, (const uint8_t *)request, (size_t)(c - request));
        free(request);
        if (result == NULL) {
            fail("workclock_call returned NULL");
        }
    }

    fputs("{\"id\":", out);
    fwrite(id.data, 1, id.len, out);
    fputs(",\"result\":", out);
    write_result(out, result);
    fputs("}\n", out);
    workclock_buffer_free(result);
    workclock_schedule_free(schedule);
}

static char *read_file(const char *path, size_t *len) {
    FILE *file = fopen(path, "rb");
    if (file == NULL) {
        fail("cannot open the stream");
    }
    char *data = NULL;
    size_t size = 0;
    *len = 0;
    do {
        if (*len == size) {
            size = size == 0 ? 65536 : size * 2;
            char *grown = realloc(data, size);
            if (grown == NULL) {
                fail("out of memory");
            }
            data = grown;
        }
        *len += fread(data + *len, 1, size - *len, file);
    } while (!feof(file) && !ferror(file));
    if (ferror(file) || fclose(file) != 0) {
        fail("cannot read the stream");
    }
    return data;
}

int main(int argc, char **argv) {
    if (argc != 3) {
        fprintf(stderr, "usage: %s STREAM TRANSCRIPT\n", argv[0]);
        return EXIT_FAILURE;
    }
    if (workclock_abi_version() != 1) {
        fail("expected workclock C ABI version 1");
    }
    size_t len;
    char *stream = read_file(argv[1], &len);
    if (len == 0) {
        fail("empty stream");
    }
    FILE *out = fopen(argv[2], "wb");
    if (out == NULL) {
        fail("cannot open the transcript");
    }
    const char *end = stream + len;
    for (const char *line = stream; line < end;) {
        line_number++;
        const char *newline = memchr(line, '\n', (size_t)(end - line));
        if (newline == NULL) {
            fail("row does not end with LF");
        }
        replay(out, line, newline);
        line = newline + 1;
    }
    free(stream);
    if (ferror(out) || fclose(out) != 0) {
        fail("cannot write the transcript");
    }
    return EXIT_SUCCESS;
}
