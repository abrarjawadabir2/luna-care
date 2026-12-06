package com.example

import com.example.data.CycleUtils
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Synthetic cross-platform parity vectors for rust/lunacare-core.
 * Android intentionally continues using safe Kotlin logic until JNI libs
 * and binding behavior have been verified on device.
 */
class CycleParityAndRangeTest {
    @Test fun gregorianParityVectors() {
        assertEquals(0L, CycleUtils.getDaysBetween("1970-01-01", "1970-01-01"))
        assertEquals(2L, CycleUtils.getDaysBetween("2028-02-28", "2028-03-01"))
        assertEquals(-1L, CycleUtils.getDaysBetween("2026-12-05", "2026-12-04"))
        assertEquals("2028-02-29", CycleUtils.addDays("2028-02-28", 1))
        assertEquals("2025-12-31", CycleUtils.addDays("2026-01-01", -1))
        assertTrue(CycleUtils.isValidDate("2000-02-29"))
        assertFalse(CycleUtils.isValidDate("1900-02-29"))
        assertFalse(CycleUtils.isValidDate("2026-02-30"))
        assertFalse(CycleUtils.isValidDate("2026-12-1"))
    }

    @Test fun invalidPeriodRangesCannotBeSaved() {
        assertTrue(CycleUtils.isValidPeriodRange("2026-12-01", null))
        assertTrue(CycleUtils.isValidPeriodRange("2026-12-01", "2026-12-01"))
        assertTrue(CycleUtils.isValidPeriodRange("2026-12-01", "2026-12-05"))
        assertFalse(CycleUtils.isValidPeriodRange("2026-12-05", "2026-12-01"))
        assertFalse(CycleUtils.isValidPeriodRange("2026-02-30", null))
        assertFalse(CycleUtils.isValidPeriodRange("2026-12-01", "2026-02-30"))
    }

    @Test fun staleOrFutureHistoryDoesNotSuggestOvulation() {
        assertNull(CycleUtils.getCycleOverviewOrNull("2026-12-05", "2026-12-04", 28, 5))
        assertNull(CycleUtils.getCycleOverviewOrNull("2026-10-01", "2026-12-04", 28, 5))
        assertNull(CycleUtils.getCycleOverviewOrNull("2026-02-30", "2026-12-04", 28, 5))
        assertNull(CycleUtils.getCycleOverviewOrNull("2026-12-01", "2026-12-04", 0, 5))

        val valid = CycleUtils.getCycleOverviewOrNull("2026-11-17", "2026-12-04", 28, 5)
        assertEquals(18, valid?.cycleDay)
        assertEquals("2026-12-15", valid?.predictedNextPeriod)
        assertEquals(11L, valid?.daysUntilNextPeriod)
    }

    @Test fun invalidDateArithmeticFailsRatherThanInventsResults() {
        try {
            CycleUtils.getDaysBetween("2026-02-30", "2026-12-04")
            throw AssertionError("Invalid date should throw")
        } catch (_: IllegalArgumentException) {
            // Expected: invalid input is never silently converted to zero.
        }
    }
}
