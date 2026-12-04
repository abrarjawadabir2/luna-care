package com.example.data

import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import java.util.Locale

/**
 * Android adapter for calendar calculations. The portable Rust equivalent is
 * rust/lunacare-core. Do not use JNI until native libraries and parity tests
 * are packaged and verified for every supported ABI.
 */
object CycleUtils {
    private val formatter = DateTimeFormatter.ISO_LOCAL_DATE
    private val isoDatePattern = Regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
    private val displayFormatter = DateTimeFormatter.ofPattern("MMM d, yyyy", Locale.US)
    private val shortDisplayFormatter = DateTimeFormatter.ofPattern("MMM d", Locale.US)

    data class CycleOverview(
        val cycleDay: Int,
        val predictedNextPeriod: String,
        val daysUntilNextPeriod: Long,
        val estimatedPhase: String
    )

    fun parseCycleSettings(cycleText: String, periodText: String): Pair<Int, Int>? {
        val cycleDays = cycleText.trim().toIntOrNull() ?: return null
        val periodDays = periodText.trim().toIntOrNull() ?: return null
        if (cycleDays !in 1..365 || periodDays !in 1..cycleDays) return null
        return cycleDays to periodDays
    }

    fun getTodayString(): String = LocalDate.now().format(formatter)

    /** Invalid dates are not converted to today's date or adjusted silently. */
    fun parseDate(dateStr: String): LocalDate? {
        if (!isoDatePattern.matches(dateStr)) return null
        return runCatching { LocalDate.parse(dateStr, formatter) }
            .getOrNull()
            ?.takeIf { it.year in 1..9999 }
    }

    fun formatDate(date: LocalDate): String = date.format(formatter)

    fun formatDisplayDate(dateStr: String): String =
        parseDate(dateStr)?.format(displayFormatter) ?: dateStr

    fun formatShortDate(dateStr: String): String =
        parseDate(dateStr)?.format(shortDisplayFormatter) ?: dateStr

    fun getDaysBetweenOrNull(startStr: String, endStr: String): Long? {
        val start = parseDate(startStr) ?: return null
        val end = parseDate(endStr) ?: return null
        return ChronoUnit.DAYS.between(start, end)
    }

    /** Maintained for existing verified callers; invalid inputs now fail closed. */
    fun getDaysBetween(startStr: String, endStr: String): Long =
        getDaysBetweenOrNull(startStr, endStr)
            ?: throw IllegalArgumentException("Invalid date used for cycle calculation")

    fun addDays(dateStr: String, days: Int): String {
        val date = parseDate(dateStr)
            ?: throw IllegalArgumentException("Invalid date used for cycle calculation")
        val newDate = date.plusDays(days.toLong())
        require(newDate.year in 1..9999) { "Predicted date is outside supported range" }
        return newDate.format(formatter)
    }

    fun getCurrentCycleDay(lastPeriodStart: String, todayStr: String = getTodayString()): Int {
        val elapsedDays = getDaysBetween(lastPeriodStart, todayStr)
        require(elapsedDays >= 0) { "Period start cannot be after the selected date" }
        return (elapsedDays + 1).toInt()
    }

    fun getPredictedNextPeriod(lastPeriodStart: String, cycleLength: Int): String {
        require(cycleLength in 1..365) { "Cycle length must be 1..365 days" }
        return addDays(lastPeriodStart, cycleLength)
    }

    fun getCyclePhase(cycleDay: Int, cycleLength: Int, periodLength: Int): String {
        require(cycleLength in 1..365 && periodLength in 1..cycleLength)
        require(cycleDay in 1..cycleLength) { "Cycle phase cannot be estimated from stale dates" }
        return when {
            cycleDay in 1..periodLength -> "Menstrual Phase"
            cycleDay in (periodLength + 1)..(cycleLength / 2 - 2) -> "Follicular Phase"
            cycleDay in (cycleLength / 2 - 1)..(cycleLength / 2 + 1) -> "Ovulatory Phase"
            else -> "Luteal Phase"
        }
    }

    fun isValidDate(dateStr: String): Boolean = parseDate(dateStr) != null

    fun isValidPeriodRange(startDate: String, endDate: String?): Boolean {
        val start = parseDate(startDate) ?: return false
        if (endDate.isNullOrBlank()) return true
        val end = parseDate(endDate) ?: return false
        return !end.isBefore(start)
    }

    /**
     * Show an estimate only within the logged cycle. Beyond that, a missing
     * period record is not evidence that ovulation or a phase continued.
     */
    fun getCycleOverviewOrNull(
        lastPeriodStart: String,
        todayStr: String,
        cycleLength: Int,
        periodLength: Int
    ): CycleOverview? {
        if (cycleLength !in 1..365 || periodLength !in 1..cycleLength) return null
        val elapsed = getDaysBetweenOrNull(lastPeriodStart, todayStr) ?: return null
        if (elapsed < 0 || elapsed >= cycleLength) return null
        val cycleDay = elapsed.toInt() + 1
        val predicted = runCatching { getPredictedNextPeriod(lastPeriodStart, cycleLength) }
            .getOrNull() ?: return null
        val daysUntil = getDaysBetweenOrNull(todayStr, predicted) ?: return null
        val phase = getCyclePhase(cycleDay, cycleLength, periodLength)
        return CycleOverview(cycleDay, predicted, daysUntil, phase)
    }

    fun getPhaseDescription(phase: String): String = when (phase) {
        "Menstrual Phase" -> "You may notice bleeding and changes in comfort. Track what you experience."
        "Follicular Phase" -> "This is only a calendar-based estimate; experiences differ between people and cycles."
        "Ovulatory Phase" -> "A mid-cycle estimate is not proof of ovulation and must not be used for contraception."
        "Luteal Phase" -> "Symptoms can vary. Your cycle dates alone cannot confirm hormone levels."
        else -> "Cycle estimates are for personal tracking, not diagnosis."
    }
}
