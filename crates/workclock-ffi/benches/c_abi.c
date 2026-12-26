/* SPDX-FileCopyrightText: 2026 Karthik P
 * SPDX-License-Identifier: MIT */

#define _POSIX_C_SOURCE 200809L

#include "workclock.h"

#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

enum { BATCHES = 21, CALLS = 10000 };

static const uint8_t between[] = "{\"op\":\"between\",\"input\":{"
    "\"a\":\"2026-01-05T09:00:00Z\",\"b\":\"2026-01-05T10:30:00Z\"}}";

static void call_batch(const WorkclockSchedule *schedule) {
    for (int i = 0; i < CALLS; i++) {
        char *response = workclock_call(schedule, between, sizeof between - 1);
        assert(response != NULL);
        workclock_buffer_free(response);
    }
}

static struct timespec monotonic_now(void) {
    struct timespec now;
    if (clock_gettime(CLOCK_MONOTONIC, &now) != 0) {
        perror("clock_gettime");
        exit(EXIT_FAILURE);
    }
    return now;
}

static int compare_samples(const void *left, const void *right) {
    double a = *(const double *)left;
    double b = *(const double *)right;
    return (a > b) - (a < b);
}

int main(void) {
    static const uint8_t office[] = "{\"spec\":1,\"schedule\":{"
        "\"type\":\"rules\",\"zone\":\"UTC\",\"workdays\":["
        "{\"start\":\"09:00\",\"end\":\"17:00\",\"days\":[\"mon\",\"tue\",\"wed\",\"thu\",\"fri\"]}]}}";
    WorkclockSchedule *schedule = NULL;
    char *built = workclock_schedule_new(office, sizeof office - 1, &schedule);
    assert(built != NULL && strcmp(built, "{\"built\":true}") == 0);
    workclock_buffer_free(built);
    assert(schedule != NULL);

    char *response = workclock_call(schedule, between, sizeof between - 1);
    assert(response != NULL && strcmp(response, "{\"seconds\":5400}") == 0);
    workclock_buffer_free(response);
    call_batch(schedule);

    double samples[BATCHES];
    for (int i = 0; i < BATCHES; i++) {
        struct timespec start = monotonic_now();
        call_batch(schedule);
        struct timespec end = monotonic_now();
        double elapsed_ns = (double)(end.tv_sec - start.tv_sec) * 1e9
            + (double)(end.tv_nsec - start.tv_nsec);
        samples[i] = elapsed_ns / CALLS;
    }
    workclock_schedule_free(schedule);

    qsort(samples, BATCHES, sizeof samples[0], compare_samples);
    int p95 = (95 * BATCHES + 99) / 100 - 1;
    printf("| C ABI + JSON + buffer free | %.1f | %.1f | %.1f |\n",
        samples[0], samples[BATCHES / 2], samples[p95]);
    return EXIT_SUCCESS;
}
