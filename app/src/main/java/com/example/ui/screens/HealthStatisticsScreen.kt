package com.example.ui.screens

import android.content.Intent
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Share
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.example.data.CycleUtils
import com.example.data.Profile
import com.example.ui.components.LunaDisclaimerBanner
import com.example.ui.components.LunaPillButton
import com.example.ui.components.LunaScreenTopBar
import com.example.ui.components.LunaSectionCard
import com.example.ui.components.LunaTokens
import com.example.viewmodel.LunaViewModel

/**
 * Screen 12 — Health Statistics & Personal Health Report Export.
 * Summarizes on-device cycle history, mood, pain, sleep, hydration, and top symptoms,
 * and allows exporting a plain-text personal summary via the Android share sheet.
 */
@Composable
fun HealthStatisticsScreen(
    profile: Profile,
    viewModel: LunaViewModel,
    onBack: () -> Unit
) {
    val context = LocalContext.current
    val periodLogs by viewModel.periodLogs.collectAsState()
    val behaviourLogs by viewModel.behaviourLogs.collectAsState()
    val medicalEntries by viewModel.medicalJournalEntries.collectAsState()
    val todayStr = CycleUtils.getTodayString()

    val lastPeriod = periodLogs.maxByOrNull { it.startDate }
    val overview = lastPeriod?.let {
        CycleUtils.getCycleOverviewOrNull(
            it.startDate,
            todayStr,
            profile.averageCycleLength,
            profile.averagePeriodLength
        )
    }
    val estimatedOvulationDate = lastPeriod?.let { log ->
        runCatching {
            CycleUtils.addDays(log.startDate, (profile.averageCycleLength - 14).coerceAtLeast(1))
        }.getOrNull()
    }

    val avgPain = if (behaviourLogs.isNotEmpty()) {
        behaviourLogs.map { it.painLevel }.average()
    } else null
    val avgSleep = if (behaviourLogs.isNotEmpty()) {
        behaviourLogs.map { it.sleepHours.toDouble() }.average()
    } else null
    val avgStress = if (behaviourLogs.isNotEmpty()) {
        behaviourLogs.map { it.stressLevel }.average()
    } else null

    val topSymptoms = (periodLogs.flatMap { it.symptoms } + behaviourLogs.flatMap { it.symptoms })
        .groupingBy { it }
        .eachCount()
        .entries
        .sortedByDescending { it.value }
        .take(5)

    val topMoods = behaviourLogs
        .groupingBy { it.mood }
        .eachCount()
        .entries
        .sortedByDescending { it.value }
        .take(4)

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = LunaTokens.ScreenHorizontalPadding),
        verticalArrangement = Arrangement.spacedBy(LunaTokens.SectionSpacing),
        contentPadding = PaddingValues(vertical = 12.dp)
    ) {
        item {
            LunaScreenTopBar(
                title = "Health Statistics",
                subtitle = "On-device cycle, symptom, and wellbeing trends",
                onBack = onBack
            )
        }

        item {
            LunaSectionCard(containerColor = MaterialTheme.colorScheme.primaryContainer) {
                Text(
                    "Cycle Summary (Estimates)",
                    style = MaterialTheme.typography.titleMedium,
                    color = MaterialTheme.colorScheme.primary
                )
                StatRow("Recorded periods", "${periodLogs.size}")
                StatRow("Configured cycle length", "${profile.averageCycleLength} days")
                StatRow("Configured period length", "${profile.averagePeriodLength} days")
                if (overview != null) {
                    StatRow("Estimated cycle day", "Day ${overview.cycleDay}")
                    StatRow("Estimated phase", overview.estimatedPhase)
                    StatRow("Estimated next period", CycleUtils.formatDisplayDate(overview.predictedNextPeriod))
                    estimatedOvulationDate?.let {
                        StatRow("Estimated ovulation", CycleUtils.formatDisplayDate(it))
                    }
                } else {
                    Text(
                        "Record a recent period start date to calculate cycle and ovulation estimates.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }
        }

        item {
            LunaSectionCard(containerColor = MaterialTheme.colorScheme.secondaryContainer) {
                Text(
                    "Daily Check-in Averages",
                    style = MaterialTheme.typography.titleMedium,
                    color = MaterialTheme.colorScheme.secondary
                )
                StatRow("Total check-ins", "${behaviourLogs.size}")
                StatRow("Medical journal entries", "${medicalEntries.size}")
                StatRow("Average pain severity", avgPain?.let { String.format("%.1f / 10", it) } ?: "No entries yet")
                StatRow("Average sleep", avgSleep?.let { String.format("%.1f hrs", it) } ?: "No entries yet")
                StatRow("Average stress", avgStress?.let { String.format("%.1f / 10", it) } ?: "No entries yet")
                val latestHydration = behaviourLogs.firstOrNull()?.hydrationLevel ?: "No entries yet"
                StatRow("Latest hydration", latestHydration)
            }
        }

        item {
            LunaSectionCard {
                Text("Most Frequent Symptoms", style = MaterialTheme.typography.titleMedium)
                if (topSymptoms.isEmpty()) {
                    Text(
                        "No symptoms recorded yet. Log daily check-ins or period entries to see patterns here.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                } else {
                    topSymptoms.forEach { (symptom, count) ->
                        StatRow(symptom, "$count time${if (count == 1) "" else "s"}")
                    }
                }
            }
        }

        item {
            LunaSectionCard {
                Text("Recorded Moods", style = MaterialTheme.typography.titleMedium)
                if (topMoods.isEmpty()) {
                    Text(
                        "No mood entries recorded yet.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                } else {
                    topMoods.forEach { (mood, count) ->
                        StatRow(mood, "$count check-in${if (count == 1) "" else "s"}")
                    }
                }
            }
        }

        item {
            LunaSectionCard(containerColor = MaterialTheme.colorScheme.tertiaryContainer) {
                Text(
                    "Personal Health Report Export",
                    style = MaterialTheme.typography.titleMedium,
                    color = MaterialTheme.colorScheme.onTertiaryContainer
                )
                Text(
                    "Export a concise plain-text summary of your cycle dates, symptom frequencies, and averages to review with a clinician. Data stays on your device until you choose where to share it.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onTertiaryContainer
                )
                Spacer(modifier = Modifier.height(6.dp))
                LunaPillButton(
                    text = "Export Health Summary",
                    onClick = {
                        val report = buildString {
                            appendLine("Luna Care — Personal Health Summary")
                            appendLine("Generated: $todayStr")
                            appendLine("Configured Cycle: ${profile.averageCycleLength} days | Period: ${profile.averagePeriodLength} days")
                            appendLine("Recorded Periods: ${periodLogs.size}")
                            periodLogs.take(6).forEach { log ->
                                appendLine("  - ${log.startDate} to ${log.endDate ?: "ongoing"} (${log.flowLevel})")
                            }
                            if (overview != null) {
                                appendLine("Estimated Next Period: ${overview.predictedNextPeriod} (estimate only)")
                                estimatedOvulationDate?.let {
                                    appendLine("Estimated Ovulation: $it (estimate only)")
                                }
                            }
                            appendLine("Daily Check-ins: ${behaviourLogs.size}")
                            avgPain?.let { appendLine("Average Pain: ${String.format("%.1f/10", it)}") }
                            avgSleep?.let { appendLine("Average Sleep: ${String.format("%.1f hrs", it)}") }
                            if (topSymptoms.isNotEmpty()) {
                                appendLine("Top Symptoms: " + topSymptoms.joinToString { "${it.key} (${it.value})" })
                            }
                            appendLine()
                            appendLine("Disclaimer: Estimates are for personal wellness reference only and are not medical diagnoses or contraception.")
                        }
                        val sendIntent = Intent(Intent.ACTION_SEND).apply {
                            type = "text/plain"
                            putExtra(Intent.EXTRA_SUBJECT, "Luna Care Health Summary ($todayStr)")
                            putExtra(Intent.EXTRA_TEXT, report)
                        }
                        context.startActivity(Intent.createChooser(sendIntent, "Share Health Summary"))
                    }
                )
            }
        }

        item {
            LunaDisclaimerBanner(
                text = "Cycle and ovulation dates are statistical estimates based on your recorded history. They are not medical diagnoses and must not be relied upon as contraception."
            )
        }
    }
}

@Composable
private fun StatRow(label: String, value: String) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 2.dp),
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant
        )
        Text(
            text = value,
            style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.SemiBold),
            color = MaterialTheme.colorScheme.onSurface
        )
    }
}
