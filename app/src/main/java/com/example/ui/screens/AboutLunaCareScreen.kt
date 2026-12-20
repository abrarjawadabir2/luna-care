package com.example.ui.screens

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.example.BuildConfig
import com.example.ui.components.LunaDisclaimerBanner
import com.example.ui.components.LunaScreenTopBar
import com.example.ui.components.LunaSectionCard
import com.example.ui.components.LunaTokens

/**
 * Screen 20 — Expanded About Luna Care.
 * Covers all required informational, educational, privacy, installation, licensing,
 * and release history details in a calm, high-contrast layout.
 */
@Composable
fun AboutLunaCareScreen(onBack: () -> Unit) {
    val context = LocalContext.current

    fun openExternalUrl(url: String) {
        runCatching {
            context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
        }
    }

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = LunaTokens.ScreenHorizontalPadding),
        verticalArrangement = Arrangement.spacedBy(LunaTokens.SectionSpacing),
        contentPadding = PaddingValues(vertical = 12.dp)
    ) {
        item {
            LunaScreenTopBar(
                title = "About Luna Care",
                subtitle = "Version ${BuildConfig.VERSION_NAME} (Build ${BuildConfig.VERSION_CODE})",
                onBack = onBack
            )
        }

        item {
            LunaSectionCard(containerColor = MaterialTheme.colorScheme.primaryContainer) {
                Text("About Luna Care", style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.primary)
                Text(
                    "Luna Care is a dedicated women's health and menstrual wellness application designed to help you understand your cycle, record symptoms and mood, maintain personal health notes, and read clear educational guidance.",
                    style = MaterialTheme.typography.bodyMedium
                )
            }
        }

        item {
            LunaSectionCard {
                Text("Our Mission", style = MaterialTheme.typography.titleMedium)
                Text(
                    "Provide calm, respectful, and reliable menstrual health tools that put personal wellbeing and privacy first — without ads, dark patterns, or selling intimate health records.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }

        item {
            LunaSectionCard(containerColor = MaterialTheme.colorScheme.secondaryContainer) {
                Text("Who Luna Care Helps", style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.secondary)
                Text(
                    "• Women tracking menstrual cycles, flow, pain, mood, sleep, and hydration\n" +
                    "• People preparing organised symptom histories for doctor appointments\n" +
                    "• Learners exploring evidence-aligned menstrual health, PCOS, PMS, and PMDD topics\n" +
                    "• Supportive partners and family members learning how to help respectfully with consent",
                    style = MaterialTheme.typography.bodyMedium
                )
            }
        }

        item {
            LunaSectionCard {
                Text("How Luna Care Works", style = MaterialTheme.typography.titleMedium)
                BulletItem("Period & Symptom Tracking", "Record period start/end dates, flow intensity, cramps, fatigue, bloating, pain severity, mood, sleep, and hydration. Luna Care calculates statistical estimates for your next period and ovulation window.")
                BulletItem("Personal Health Journaling", "Keep private notes on symptoms, medications, and questions for upcoming appointments, and export a readable summary whenever you need it.")
                BulletItem("Women's Health Education", "Browse plain-language guides covering cycle phases, menstrual cup care, PCOS awareness, PMS/PMDD education, and urgent warning signs.")
            }
        }

        item {
            LunaSectionCard(containerColor = MaterialTheme.colorScheme.tertiaryContainer) {
                Text("Data Protection", style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.onTertiaryContainer)
                Text(
                    "Your cycle logs, check-ins, and journal entries are stored locally on your Android device in an on-device Room database. Sensitive notes are encrypted on-device, Android cloud backup is disabled by default, optional PIN protection is available, and you can delete your local data at any time from Settings.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onTertiaryContainer
                )
            }
        }

        item {
            LunaDisclaimerBanner(
                text = "Medical Disclaimer: Luna Care is for personal wellness tracking and education only. Cycle and fertility predictions are statistical estimates — never a medical diagnosis, treatment plan, or guaranteed form of contraception. Seek a qualified healthcare professional for medical concerns or urgent symptoms."
            )
        }

        item {
            LunaSectionCard {
                Text("Frequently Asked Questions", style = MaterialTheme.typography.titleMedium)
                BulletItem("Does Luna Care work offline?", "Yes. Core cycle tracking, daily check-ins, journal notes, statistics, and educational guides work completely offline on your phone.")
                BulletItem("Are cycle predictions guaranteed?", "No. Menstrual cycles naturally vary due to stress, sleep, illness, and life stages. All dates shown are estimates only.")
                BulletItem("Can I delete my records?", "Yes. You can clear local health records or reset your profile at any time in Settings.")
            }
        }

        item {
            LunaSectionCard {
                Text("Installation Instructions", style = MaterialTheme.typography.titleMedium)
                Text(
                    "1. Open the official Luna Care GitHub Releases page.\n" +
                    "2. Select a verified signed Android release.\n" +
                    "3. Download LunaCare.apk and verify SHA256SUMS.txt if desired.\n" +
                    "4. Open the downloaded file from Downloads and tap Install.\n" +
                    "5. Open Luna Care, complete personal onboarding, and begin tracking.\n" +
                    "Always keep Android security protections enabled.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }

        item {
            LunaSectionCard {
                Text("Version, Release History & Licence", style = MaterialTheme.typography.titleMedium)
                Text("Application version: ${BuildConfig.VERSION_NAME} (Build ${BuildConfig.VERSION_CODE})", style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.SemiBold))
                Text("Open-source licence: Apache License 2.0", style = MaterialTheme.typography.bodyMedium)
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    "Release History:\n" +
                    "• v1.6.0 — Updated Material 3 design system, Health Statistics & export, expanded About/Help/Updates screens, updated Android SDK & dependencies.\n" +
                    "• v1.0.0 — Initial native Android Room database release with cycle tracking, mood check-ins, medical journal, cup care, and educational library.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Spacer(modifier = Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = { openExternalUrl("https://github.com/abrarjawadabir2/luna-care") }) {
                        Text("GitHub Repo")
                    }
                    OutlinedButton(onClick = { openExternalUrl("https://github.com/abrarjawadabir2/luna-care/issues") }) {
                        Text("Contact & Support")
                    }
                }
            }
        }
    }
}

@Composable
private fun BulletItem(title: String, description: String) {
    Column(modifier = Modifier.padding(vertical = 4.dp)) {
        Text(title, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurface)
        Text(description, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
