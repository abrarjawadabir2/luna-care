/* LunaCare portable Rust calendar ABI. Apache-2.0.
 * Build rust/lunacare-core as cdylib or staticlib.
 * Scalar-only API: no pointers, allocator ownership or user health records.
 * This file documents a future native binding; Android still runs Kotlin.
 */
#ifndef LUNACARE_CORE_H
#define LUNACARE_CORE_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Numeric date YYYYMMDD. Invalid day result is INT32_MIN. */
int32_t lunacare_days_between_yyyymmdd(uint32_t start, uint32_t end);
int32_t lunacare_cycle_day_yyyymmdd(uint32_t start, uint32_t today);

/* Returns YYYYMMDD; returns zero on invalid input or overflow. */
uint32_t lunacare_next_period_yyyymmdd(
    uint32_t start, uint16_t cycle_days, uint16_t period_days
);

/* Returns 1 for valid settings, 0 otherwise. */
int32_t lunacare_valid_cycle_settings(int32_t cycle_days, int32_t period_days);

#ifdef __cplusplus
}
#endif

#endif /* LUNACARE_CORE_H */
