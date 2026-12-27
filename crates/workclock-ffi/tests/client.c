/* SPDX-FileCopyrightText: 2026 Karthik P
 * SPDX-License-Identifier: MIT */

#include "workclock.h"

#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define OFFICE \
    "{\"type\":\"rules\",\"zone\":\"UTC\",\"workdays\":[" \
    "{\"start\":\"09:00\",\"end\":\"17:00\",\"days\":[\"mon\",\"tue\",\"wed\",\"thu\",\"fri\"]}]}"

static void expect_json(char *result, const char *expected) {
    if (result == NULL || strcmp(result, expected) != 0) {
        fprintf(stderr, "expected %s, got %s\n", expected, result == NULL ? "NULL" : result);
        workclock_buffer_free(result);
        exit(EXIT_FAILURE);
    }
    workclock_buffer_free(result);
}

static void request(const WorkclockSchedule *schedule, const char *input, const char *expected) {
    expect_json(workclock_call(schedule, (const uint8_t *)input, strlen(input)), expected);
}

int main(void) {
    static const uint8_t office[] = "{\"spec\":1,\"schedule\":" OFFICE "}";
    static const uint8_t empty[] = "{\"spec\":1,\"schedule\":{\"type\":\"combined\","
        "\"op\":\"minus\",\"left\":" OFFICE ",\"right\":" OFFICE "}}";
    WorkclockSchedule *schedule;
    WorkclockSchedule *combined;

    assert(workclock_abi_version() == 1);
    expect_json(workclock_schedule_new(office, sizeof office - 1, &schedule), "{\"built\":true}");
    assert(schedule != NULL);
    request(schedule, "{\"op\":\"between\",\"input\":{\"a\":\"2026-01-05T09:00:00Z\","
        "\"b\":\"2026-01-05T10:30:00+00:00\"}}", "{\"seconds\":5400}");
    request(schedule, "{\"op\":\"sub\",\"input\":{\"t\":\"2026-01-05T10:00:00Z\",\"seconds\":3600}}",
        "{\"instant\":\"2026-01-05T09:00:00Z\"}");
    request(schedule, "{\"op\":\"between\",\"input\":{\"a\":\"2026-01-05T09:00:00Z\","
        "\"b\":\"2026-01-05T09:00:01.5Z\"}}", "{\"nanoseconds\":500000000,\"seconds\":1}");
    request(schedule, "{\"op\":\"add\",\"input\":{\"t\":\"2026-01-05T09:00:00Z\",\"seconds\":1,"
        "\"nanoseconds\":500000000}}", "{\"instant\":\"2026-01-05T09:00:01.5Z\"}");
    request(schedule, "{\"op\":\"status\",\"input\":{\"t\":\"2026-01-05T09:00:00Z\"}}",
        "{\"status\":{\"change\":\"2026-01-05T17:00:00Z\",\"is_open\":true}}");
    request(schedule, "{\"op\":\"periods\",\"input\":{\"a\":\"2026-01-05T08:00:00Z\","
        "\"b\":\"2026-01-05T12:00:00Z\"}}",
        "{\"periods\":[[\"2026-01-05T09:00:00Z\",\"2026-01-05T12:00:00Z\"]]}");
    request(schedule, "{\"op\":\"add_business_days\",\"input\":{\"date\":\"2026-01-31\",\"n\":0,"
        "\"roll\":\"modified_following\"}}", "{\"date\":\"2026-01-30\"}");
    request(schedule, "{\"op\":\"business_date_of\",\"input\":{\"t\":\"2026-01-09T16:00:00Z\","
        "\"cutoff\":\"15:00\"}}", "{\"date\":\"2026-01-12\"}");
    request(schedule, "{\"op\":\"is_working\",\"input\":{\"t\":\"2026-01-05T09:00:00Z\","
        "\"t\":\"2026-01-05T10:00:00Z\"}}", "{\"error\":\"invalid_json\"}");
    request(schedule, "{\"op\":\"is_working\",\"input\":{\"t\":\"2026-01-05T09:00:00\"}}",
        "{\"error\":\"invalid_value\"}");

    expect_json(workclock_schedule_new(empty, sizeof empty - 1, &combined), "{\"built\":true}");
    assert(combined != NULL);
    request(combined, "{\"op\":\"hours_on\",\"input\":{\"date\":\"2026-01-05\"}}",
        "{\"error\":\"unsupported_operation\"}");
    request(combined, "{\"op\":\"next_change\",\"input\":{\"t\":\"2026-01-05T09:00:00Z\"}}",
        "{\"change\":null}");
    request(NULL, "{\"op\":\"expand_holidays\",\"input\":{\"years\":[2026,2026],"
        "\"holidays\":[{\"type\":\"fixed\",\"month\":12,\"day\":25}]}}", "{\"dates\":[\"2026-12-25\"]}");

    workclock_schedule_free(schedule);
    expect_json(workclock_schedule_new(office, 0, &schedule), "{\"error\":\"invalid_json\"}");
    assert(schedule == NULL);
    workclock_schedule_free(combined);
    workclock_schedule_free(NULL);
    workclock_buffer_free(NULL);
    return EXIT_SUCCESS;
}
